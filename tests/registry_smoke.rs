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

fn create_test_item() {
    let shell = classes()
        .open_subkey_with_flags(SHELL_KEY, KEY_ALL_ACCESS)
        .expect("打开 *\\shell 失败");
    let key = shell.create_subkey(TEST_VERB).expect("创建自检项失败").0;
    key.set_value("MUIVerb", &"PI 自检项").unwrap();
    let command = key.create_subkey("command").expect("创建 command 失败").0;
    command.set_value("", &"notepad.exe \"%1\"").unwrap();
}

fn remove_test_item() {
    let shell = classes()
        .open_subkey_with_flags(SHELL_KEY, KEY_ALL_ACCESS)
        .expect("打开 *\\shell 失败");
    let _ = shell.delete_subkey_all(TEST_VERB);
}

fn find_test_item() -> Option<context_menu_manager::model::MenuEntry> {
    registry::scan_scope(Scope::File, None)
        .into_iter()
        .find(|item| item.raw_verb.as_deref() == Some(TEST_VERB))
}

#[test]
fn scan_finds_then_toggles_then_restores() {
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

    registry::set_enabled(&entry, false).expect("禁用失败");
    let disabled = find_test_item().expect("禁用后仍应被扫描到");
    assert!(!disabled.enabled, "禁用后扫描结果应为未启用");

    registry::set_enabled(&disabled, true).expect("恢复失败");
    let restored = find_test_item().expect("恢复后仍应被扫描到");
    assert!(restored.enabled, "恢复后应当重新启用");

    remove_test_item();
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
