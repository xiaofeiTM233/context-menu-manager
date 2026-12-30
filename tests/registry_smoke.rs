// tests/registry_smoke.rs

use context_menu_manager::model::Scope;
use context_menu_manager::registry;
use winreg::RegKey;
use winreg::enums::*;

const TEST_VERB: &str = "ZPiSelfTest";
const SHELL_KEY: &str = "Software\\Classes\\*\\shell";
const TEST_KEY: &str = "Software\\Classes\\*\\shell\\ZPiSelfTest";

fn classes() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

// 全新系统上 HKCU 的 *\shell 并不存在，先记下缺失的父键，结束时按逆序清理
fn missing_parents() -> Vec<&'static str> {
    [SHELL_KEY, "Software\\Classes\\*"]
        .into_iter()
        .filter(|path| classes().open_subkey(path).is_err())
        .collect()
}

fn create_test_item() {
    let shell = classes()
        .create_subkey(SHELL_KEY)
        .expect("创建 *\\shell 失败")
        .0;
    let key = shell.create_subkey(TEST_VERB).expect("创建自检项失败").0;
    key.set_value("MUIVerb", &"PI 自检项").unwrap();
    let command = key.create_subkey("command").expect("创建 command 失败").0;
    command.set_value("", &"notepad.exe \"%1\"").unwrap();
}

fn remove_test_item(missing: &[&'static str]) {
    if let Ok(shell) = classes().open_subkey_with_flags(SHELL_KEY, KEY_ALL_ACCESS) {
        let _ = shell.delete_subkey_all(TEST_VERB);
    }
    for path in missing {
        let Ok(key) = classes().open_subkey(path) else {
            continue;
        };
        // 父键只在仍为空时删除，避免误删测试期间其他程序写入的内容
        let Ok(info) = key.query_info() else {
            continue;
        };
        if info.sub_keys == 0 && info.values == 0 {
            let _ = classes().delete_subkey(path);
        }
    }
}

fn find_test_item() -> Option<context_menu_manager::model::MenuEntry> {
    registry::scan_scope(Scope::File, None)
        .into_iter()
        .find(|item| item.raw_verb.as_deref() == Some(TEST_VERB))
}

#[test]
fn scan_finds_then_toggles_then_restores() {
    let missing = missing_parents();
    create_test_item();
    let entry = find_test_item().expect("扫描未发现自检项");
    assert_eq!(entry.name, "PI 自检项");
    assert!(entry.enabled, "新建项应当处于启用状态");
    assert!(!entry.locked, "自检项不应被识别为受保护项");
    assert_eq!(
        entry.command.as_deref(),
        Some("notepad.exe \"%1\""),
        "应当读到启动命令"
    );

    registry::set_enabled(&entry, false, registry::Strategy::Traditional).expect("禁用失败");
    let disabled = find_test_item().expect("禁用后仍应被扫描到");
    assert!(!disabled.enabled, "禁用后扫描结果应为未启用");

    registry::set_enabled(&disabled, true, registry::Strategy::Traditional).expect("恢复失败");
    let restored = find_test_item().expect("恢复后仍应被扫描到");
    assert!(restored.enabled, "恢复后应当重新启用");

    remove_test_item(&missing);
    assert!(
        find_test_item().is_none(),
        "自检项应已从注册表移除，避免污染真实菜单"
    );
}

#[test]
fn scan_scope_returns_entries_for_classic_locations() {
    for scope in [Scope::File, Scope::Folder, Scope::Drive] {
        let items = registry::scan_scope(scope, None);
        assert!(
            !items.is_empty(),
            "{} 场景应当扫描到至少一条系统自带菜单项",
            scope.label()
        );
        assert!(
            items.iter().all(|item| !item.name.trim().is_empty()),
            "{} 场景存在无名菜单项",
            scope.label()
        );
    }
}

#[test]
fn variants_are_sorted_by_category() {
    let variants = registry::scan_variants();
    assert!(variants.len() > 20, "真实系统注册的扩展名应当远多于 20 种");

    let order = context_menu_manager::model::CATEGORIES;
    let mut last = 0usize;
    for variant in &variants {
        let index = order
            .iter()
            .position(|c| *c == variant.category)
            .expect("分类必须在目录中");
        assert!(index >= last, "分类顺序应当按目录聚合");
        last = index;
        assert!(variant.ext.starts_with('.'), "扩展名应当以点开头");
    }
}

#[test]
fn test_key_constant_matches_creation_path() {
    assert_eq!(format!("{SHELL_KEY}\\{TEST_VERB}"), TEST_KEY);
}

#[test]
fn file_scope_with_format_skips_global_layer() {
    use context_menu_manager::model::Layer;

    let all = registry::scan_scope(Scope::File, None);
    assert!(
        all.iter().all(|item| matches!(item.layer, Layer::Global)),
        "所有文件视图只应包含全局层"
    );

    let txt = registry::scan_scope(Scope::File, Some(".txt"));
    assert!(
        txt.iter().all(|item| !matches!(item.layer, Layer::Global)),
        "选定格式后不应再出现全局 (*) 的菜单项"
    );
}

#[test]
fn format_counts_match_scan_result() {
    for ext in [".txt", ".pdf", ".zip", ".png"] {
        let counted = registry::count_format(ext);
        let scanned = registry::scan_scope(Scope::File, Some(ext)).len();
        assert_eq!(counted, scanned, "{ext} 的计数应与扫描结果一致");
    }
}

#[test]
#[ignore]
fn bench_count_all_formats() {
    let variants = registry::scan_variants();
    let started = std::time::Instant::now();
    let total: usize = variants
        .iter()
        .map(|variant| registry::count_format(&variant.ext))
        .sum();
    println!(
        "{} 种格式，合计 {} 项，耗时 {:?}",
        variants.len(),
        total,
        started.elapsed()
    );
}

#[test]
fn open_with_entries_carry_their_own_scope() {
    let items = registry::scan_openwith(".txt");
    for item in &items {
        assert_eq!(item.scope, Scope::OpenWith);
        assert!(matches!(
            item.layer,
            context_menu_manager::model::Layer::Section { .. }
        ));
        assert!(item.command.is_some(), "候补程序应当带启动命令或 exe 名");
    }
    let all = registry::scan_scope(Scope::OpenWith, Some(".txt"));
    assert!(all.len() >= items.len());
}

#[test]
#[ignore = "需要写注册表，按需手动执行"]
fn open_with_toggle_removes_and_restores_with_backup() {
    // 每次用独立扩展名，避免上一次残留的键被系统加了保护导致无法复用。
    let ext = format!(".pismoke{}", std::process::id() % 100_000);
    let ext = ext.as_str();

    let explorer = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}"
        ))
        .expect("创建测试扩展名失败")
        .0;
    explorer.delete_subkey_all("OpenWithList").ok();
    let list = explorer
        .create_subkey("OpenWithList")
        .expect("创建 OpenWithList 失败")
        .0;
    list.set_value("a", &"notepad.exe").unwrap();

    let entry = registry::scan_openwith(ext)
        .into_iter()
        .find(|item| item.enabled)
        .expect("应当扫描到刚写入的候补程序");
    assert_eq!(entry.command.as_deref(), Some("notepad.exe"));

    registry::set_enabled(&entry, false, registry::Strategy::Traditional).expect("隐藏失败");
    assert!(
        list.get_value::<String, _>("a").is_err(),
        "隐藏后注册表值应被移除"
    );
    let hidden = registry::scan_openwith(ext)
        .into_iter()
        .find(|item| !item.enabled)
        .expect("隐藏项仍应出现在列表中");
    assert_eq!(hidden.id, entry.id);

    registry::set_enabled(&hidden, true, registry::Strategy::Traditional).expect("恢复失败");
    assert_eq!(
        list.get_value::<String, _>("a").unwrap(),
        "notepad.exe",
        "恢复后值应当回来"
    );
    let restored = registry::scan_openwith(ext);
    assert!(
        restored.iter().all(|item| item.enabled),
        "恢复后不应残留隐藏项"
    );

    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}"
    ));
    remove_test_backups(ext);
}

// 只清理本次自检扩展名产生的备份记录，避免误删用户真实的停用备份。
fn remove_test_backups(ext: &str) {
    let root = "Software\\ContextMenuManager\\Backups";
    let Ok(backups) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(root, KEY_READ)
    else {
        return;
    };
    for name in backups.enum_keys().flatten() {
        let is_test = backups
            .open_subkey_with_flags(&name, KEY_READ)
            .ok()
            .and_then(|key| key.get_value::<String, _>("id").ok())
            .is_some_and(|id| id.contains(ext));
        if is_test {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(format!("{root}\\{name}"));
        }
    }
}

#[test]
#[ignore = "需要写注册表与备份文件，按需手动执行"]
fn open_with_toggle_covers_related_registrations() {
    let ext = format!(".pismoke{}r", std::process::id() % 100_000);
    let exe = "ZPiSelfTestApp.exe";
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let file_exts =
        format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}");
    let list = hkcu
        .create_subkey(format!("{file_exts}\\OpenWithList"))
        .expect("创建 OpenWithList 失败")
        .0;
    list.set_value("a", &exe).unwrap();
    let application = format!("Software\\Classes\\Applications\\{exe}");
    let supported = hkcu
        .create_subkey(format!("{application}\\SupportedTypes"))
        .expect("创建 SupportedTypes 失败")
        .0;
    supported.set_value(ext.as_str(), &"").unwrap();
    hkcu.create_subkey(&application)
        .unwrap()
        .0
        .set_value("FriendlyAppName", &"PI 自检应用")
        .unwrap();

    for strategy in [registry::Strategy::Traditional, registry::Strategy::Backup] {
        let entry = registry::scan_openwith(&ext)
            .into_iter()
            .find(|item| item.enabled && item.id.starts_with("OpenWith::List::"))
            .expect("应当扫描到候补程序");
        assert_eq!(entry.name, "PI 自检应用");
        assert_eq!(entry.related.len(), 1, "SupportedTypes 登记应并入候补程序");

        registry::set_enabled(&entry, false, strategy).expect("隐藏失败");
        assert!(
            list.get_value::<String, _>("a").is_err(),
            "隐藏后 OpenWithList 的值应被移除"
        );
        assert!(
            supported.get_value::<String, _>(ext.as_str()).is_err(),
            "隐藏后 SupportedTypes 的值应被移除"
        );
        let hidden: Vec<_> = registry::scan_scope(Scope::OpenWith, Some(&ext))
            .into_iter()
            .filter(|item| !item.enabled)
            .collect();
        assert_eq!(hidden.len(), 1, "关联登记不应单独成行");
        assert_eq!(hidden[0].id, entry.id);

        registry::set_enabled(&hidden[0], true, strategy).expect("恢复失败");
        assert_eq!(list.get_value::<String, _>("a").unwrap(), exe);
        assert!(
            supported.get_value::<String, _>(ext.as_str()).is_ok(),
            "恢复后 SupportedTypes 的值应当回来"
        );
        assert!(
            registry::scan_scope(Scope::OpenWith, Some(&ext))
                .iter()
                .all(|item| item.enabled),
            "恢复后不应残留隐藏项"
        );
    }

    let _ = hkcu.delete_subkey_all(&file_exts);
    let _ = hkcu.delete_subkey_all(&application);
    remove_test_backups(&ext);
}
