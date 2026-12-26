// src/registry.rs

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use winreg::RegKey;
use winreg::enums::*;

use crate::model::{Layer, Location, MenuEntry, Scope, Source, Variant};

const CLASSES: &str = "Software\\Classes";
const SYSTEM_FILE_ASSOC: &str = "SystemFileAssociations";

fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

fn hklm() -> RegKey {
    RegKey::predef(HKEY_LOCAL_MACHINE)
}

fn open_read(machine: bool, path: &str) -> Option<RegKey> {
    let base = if machine { hklm() } else { hkcu() };
    base.open_subkey_with_flags(path, KEY_READ).ok()
}

fn open_write(machine: bool, path: &str) -> Result<RegKey> {
    let base = if machine { hklm() } else { hkcu() };
    let flags = KEY_READ | KEY_WRITE | KEY_WOW64_64KEY;
    base.open_subkey_with_flags(path, flags)
        .with_context(|| format!("无法写入注册表 HK{}", if machine { "LM" } else { "CU" }))
}

fn read_string(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn has_value(key: &RegKey, name: &str) -> bool {
    key.get_raw_value(name).is_ok()
}

/// `@shell32.dll,-8506` 这类资源引用无法在无 Win32 间接字符串加载时解析，退化为键名。
fn display_name(key: &RegKey, key_name: &str) -> String {
    if let Some(verb) = read_string(key, "MUIVerb") {
        if !verb.starts_with('@') {
            return verb;
        }
    }
    if let Some(default) = read_string(key, "") {
        if !default.starts_with('@') {
            return default;
        }
    }
    humanize(key_name)
}

fn humanize(name: &str) -> String {
    let trimmed = name.trim_start_matches('-');
    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
        && trimmed.chars().any(|c| c.is_ascii_uppercase())
    {
        let mut out = String::new();
        for (i, ch) in trimmed.chars().enumerate() {
            if i > 0 && ch.is_ascii_uppercase() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push(ch);
        }
        out.replace('_', " ")
    } else {
        trimmed.to_string()
    }
}

fn classify(machine: bool, command: Option<&str>) -> Source {
    match command {
        Some(cmd) if cmd.to_ascii_lowercase().contains("program files") => Source::ThirdParty,
        _ if machine => Source::System,
        _ => Source::User,
    }
}

fn is_protected(key_name: &str) -> bool {
    matches!(
        key_name,
        "open" | "runas" | "print" | "printto" | "edit" | "find" | "cmd" | "powershell"
    )
}

/// 读取一个 `...\shell` 键下的所有菜单项。
fn read_shell_key(machine: bool, shell_path: &str, scope: Scope, layer: &Layer) -> Vec<MenuEntry> {
    let Some(shell) = open_read(machine, shell_path) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for name in shell.enum_keys().flatten() {
        let child_path = format!("{shell_path}\\{name}");
        let Ok(child) = shell.open_subkey_with_flags(&name, KEY_READ) else {
            continue;
        };

        let command = child
            .open_subkey_with_flags("command", KEY_READ)
            .ok()
            .and_then(|c| read_string(&c, ""));
        let submenu = child
            .enum_keys()
            .flatten()
            .any(|k| !k.eq_ignore_ascii_case("command"));
        let disabled =
            has_value(&child, "LegacyDisable") || has_value(&child, "ProgrammaticAccessOnly");
        let extended = has_value(&child, "Extended");
        let mut note = None;
        if let Some(applies) = read_string(&child, "AppliesTo") {
            note = Some(format!("仅匹配：{applies}"));
        }

        items.push(MenuEntry {
            id: format!(
                "{}::{}::{}::{}",
                scope.label(),
                layer.title(),
                if machine { "m" } else { "u" },
                name
            ),
            scope,
            layer: layer.clone(),
            name: display_name(&child, &name),
            kind: classify(machine, command.as_deref()),
            enabled: !disabled,
            locked: is_protected(&name),
            icon: read_string(&child, "Icon").or_else(|| command.clone()),
            command,
            location: Location::Registry {
                machine,
                path: child_path,
            },
            raw_verb: Some(name.clone()),
            related: Vec::new(),
            extended,
            submenu,
            note,
        });
    }
    items
}

fn resolve_com_handler(machine: bool, clsid: &str) -> (String, Option<String>) {
    let path = format!("{CLASSES}\\CLSID\\{clsid}");
    let base = if machine { hklm() } else { hkcu() };
    let Ok(key) = base.open_subkey_with_flags(&path, KEY_READ) else {
        return (clsid.to_string(), None);
    };
    let name = read_string(&key, "").unwrap_or_else(|| clsid.to_string());
    let dll = key
        .open_subkey_with_flags("InprocServer32", KEY_READ)
        .ok()
        .and_then(|k| read_string(&k, ""));
    (name, dll)
}

/// 读取 `...\shellex\ContextMenuHandlers` 下的 COM 处理程序，本版本只读。
fn read_shellex(machine: bool, base_path: &str, scope: Scope, layer: &Layer) -> Vec<MenuEntry> {
    let path = format!("{base_path}\\shellex\\ContextMenuHandlers");
    let Some(handlers) = open_read(machine, &path) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for name in handlers.enum_keys().flatten() {
        let Ok(child) = handlers.open_subkey_with_flags(&name, KEY_READ) else {
            continue;
        };
        let clsid = read_string(&child, "").unwrap_or_default();
        let (resolved, dll) = resolve_com_handler(machine, &clsid);
        items.push(MenuEntry {
            id: format!(
                "{}::{}::shellex::{}::{}",
                scope.label(),
                layer.title(),
                if machine { "m" } else { "u" },
                name
            ),
            scope,
            layer: layer.clone(),
            name: if resolved == clsid {
                humanize(&name)
            } else {
                resolved
            },
            kind: Source::ThirdParty,
            enabled: true,
            locked: true,
            icon: dll.clone(),
            command: dll,
            location: Location::Registry {
                machine,
                path: format!("{path}\\{name}"),
            },
            raw_verb: Some(name.clone()),
            related: Vec::new(),
            extended: false,
            submenu: false,
            note: Some("COM 处理程序：改写需先备份注册表，本版本只读".to_string()),
        });
    }
    items
}

fn perceived_of(ext: &str) -> String {
    let path = format!("{CLASSES}\\{ext}");
    for machine in [false, true] {
        if let Some(key) = open_read(machine, &path) {
            if let Some(p) = read_string(&key, "PerceivedType") {
                return p;
            }
        }
    }
    String::new()
}

fn progid_of(ext: &str) -> String {
    let path = format!("{CLASSES}\\{ext}");
    for machine in [false, true] {
        if let Some(key) = open_read(machine, &path) {
            if let Some(p) = read_string(&key, "") {
                return p;
            }
        }
    }
    String::new()
}

fn category_of(ext: &str) -> &'static str {
    let e = ext.trim_start_matches('.').to_ascii_lowercase();
    const DOC: &[&str] = &[
        "txt", "rtf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf", "md", "odt", "csv",
        "epub", "one", "tex",
    ];
    const IMAGE: &[&str] = &[
        "jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "ico", "tif", "tiff", "heic", "raw",
        "psd", "ai", "avif",
    ];
    const AUDIO: &[&str] = &[
        "mp3", "wav", "flac", "aac", "ogg", "m4a", "wma", "opus", "mid",
    ];
    const VIDEO: &[&str] = &[
        "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "ts",
    ];
    const ARCHIVE: &[&str] = &[
        "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "cab", "zst",
    ];
    const CODE: &[&str] = &[
        "rs", "js", "ts", "jsx", "tsx", "json", "toml", "yaml", "yml", "xml", "html", "css", "py",
        "go", "java", "c", "h", "cpp", "hpp", "cs", "sh", "ps1", "bat", "cmd", "ini", "conf",
        "log", "db", "sql", "lock",
    ];
    const SYSTEM: &[&str] = &[
        "exe", "dll", "sys", "msi", "msix", "appx", "lnk", "url", "reg", "ttf", "otf", "fon",
    ];

    if DOC.contains(&e.as_str()) {
        "文档"
    } else if IMAGE.contains(&e.as_str()) {
        "图像"
    } else if AUDIO.contains(&e.as_str()) {
        "音频"
    } else if VIDEO.contains(&e.as_str()) {
        "视频"
    } else if ARCHIVE.contains(&e.as_str()) {
        "压缩"
    } else if CODE.contains(&e.as_str()) {
        "代码与配置"
    } else if SYSTEM.contains(&e.as_str()) {
        "系统"
    } else {
        "其他"
    }
}

/// 枚举系统里已注册的扩展名，供格式选择器使用。
pub fn scan_variants() -> Vec<Variant> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for machine in [false, true] {
        let Some(root) = open_read(machine, CLASSES) else {
            continue;
        };
        for name in root.enum_keys().flatten() {
            if !name.starts_with('.') || name.len() < 2 || name.len() > 16 {
                continue;
            }
            if !name[1..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                continue;
            }
            if seen.iter().any(|(e, _)| e == &name) {
                continue;
            }
            let progid = progid_of(&name);
            seen.push((name, progid));
        }
    }

    let mut variants: Vec<Variant> = seen
        .into_iter()
        .map(|(ext, progid)| Variant {
            label: friendly_ext(&ext),
            perceived: perceived_of(&ext),
            category: category_of(&ext),
            progid,
            count: 0,
            ext,
        })
        .collect();

    variants.sort_by(|a, b| {
        let ca = crate::model::CATEGORIES
            .iter()
            .position(|c| *c == a.category);
        let cb = crate::model::CATEGORIES
            .iter()
            .position(|c| *c == b.category);
        ca.cmp(&cb).then_with(|| a.ext.cmp(&b.ext))
    });
    variants
}

fn friendly_ext(ext: &str) -> String {
    const KNOWN: &[(&str, &str)] = &[
        (".txt", "文本文档"),
        (".jpg", "JPEG 图像"),
        (".jpeg", "JPEG 图像"),
        (".png", "PNG 图像"),
        (".pdf", "PDF 文档"),
        (".zip", "ZIP 压缩包"),
        (".rar", "RAR 压缩包"),
        (".7z", "7-Zip 压缩包"),
        (".mp4", "MP4 视频"),
        (".mp3", "MP3 音频"),
        (".psd", "Photoshop 文档"),
        (".docx", "Word 文档"),
        (".xlsx", "Excel 工作表"),
        (".pptx", "PowerPoint 演示文稿"),
        (".exe", "应用程序"),
        (".rs", "Rust 源文件"),
        (".json", "JSON 文件"),
    ];
    let lower = ext.to_ascii_lowercase();
    KNOWN
        .iter()
        .find(|(k, _)| *k == lower)
        .map(|(_, v)| v.to_string())
        .unwrap_or_else(|| format!("{} 文件", ext.trim_start_matches('.').to_ascii_uppercase()))
}

/// 扫描某个场景的全部菜单项；文件场景按扩展名叠加全局、感知类型、ProgID 三层。
pub fn scan_scope(scope: Scope, ext: Option<&str>) -> Vec<MenuEntry> {
    finish_scan(scan_scope_raw(scope, ext), scope, ext, false)
}

/// 文件场景的「所有类型」：全局层加上每种格式自身的菜单项，同一处登记只保留一次。
pub fn scan_file_all() -> Vec<MenuEntry> {
    let mut items = scan_scope_raw(Scope::File, None);
    let mut seen: HashSet<String> = items.iter().map(registry_key).collect();
    for variant in scan_variants() {
        for item in scan_scope_raw(Scope::File, Some(&variant.ext)) {
            if seen.insert(registry_key(&item)) {
                items.push(item);
            }
        }
    }
    finish_scan(items, Scope::File, None, true)
}

// 登记位置加动词名唯一确定一处登记，多个扩展名共用同一 ProgID 时据此去重。
fn registry_key(item: &MenuEntry) -> String {
    format!(
        "{:?}|{}",
        item.location,
        item.raw_verb.as_deref().unwrap_or("")
    )
}

// 停用的条目已不在原位置，从备份补回后按分组归拢，界面才能继续显示与恢复。
fn finish_scan(
    mut items: Vec<MenuEntry>,
    scope: Scope,
    ext: Option<&str>,
    every_type: bool,
) -> Vec<MenuEntry> {
    for entry in backup_hidden_entries(scope, ext, every_type) {
        if !items.iter().any(|item| item.id == entry.id) {
            items.push(entry);
        }
    }

    // 合并后重新按分组归拢，避免同层条目在列表里出现第二个同名分组。
    let mut buckets: Vec<(Layer, Vec<MenuEntry>)> = Vec::new();
    for item in items {
        match buckets.iter_mut().find(|(layer, _)| *layer == item.layer) {
            Some((_, bucket)) => bucket.push(item),
            None => buckets.push((item.layer.clone(), vec![item])),
        }
    }
    buckets.into_iter().flat_map(|(_, bucket)| bucket).collect()
}

fn scan_scope_raw(scope: Scope, ext: Option<&str>) -> Vec<MenuEntry> {
    let mut items = Vec::new();

    match scope {
        Scope::File => {
            // 选定具体格式后只看该格式相关的层，不再混入全局 (*) 的菜单项。
            if ext.is_none() {
                let global = Layer::Global;
                let mut global_items = Vec::new();
                global_items.extend(read_shell_key(
                    false,
                    &format!("{CLASSES}\\*\\shell"),
                    scope,
                    &global,
                ));
                global_items.extend(read_shell_key(
                    true,
                    &format!("{CLASSES}\\*\\shell"),
                    scope,
                    &global,
                ));
                global_items.extend(read_shellex(
                    false,
                    &format!("{CLASSES}\\*"),
                    scope,
                    &global,
                ));
                global_items.extend(read_shellex(true, &format!("{CLASSES}\\*"), scope, &global));
                items.extend(global_items);
            }

            if let Some(ext) = ext {
                let perceived = perceived_of(ext);
                if !perceived.is_empty() {
                    let layer = Layer::Perceived(perceived.clone());
                    let base = format!("{CLASSES}\\{SYSTEM_FILE_ASSOC}\\{perceived}");
                    items.extend(read_shell_key(
                        false,
                        &format!("{base}\\shell"),
                        scope,
                        &layer,
                    ));
                    items.extend(read_shell_key(
                        true,
                        &format!("{base}\\shell"),
                        scope,
                        &layer,
                    ));
                    items.extend(read_shellex(false, &base, scope, &layer));
                    items.extend(read_shellex(true, &base, scope, &layer));
                }
                let progid = progid_of(ext);
                if !progid.is_empty() {
                    let layer = Layer::Format(format!("{ext} → {progid}"));
                    let base = format!("{CLASSES}\\{progid}");
                    items.extend(read_shell_key(
                        false,
                        &format!("{base}\\shell"),
                        scope,
                        &layer,
                    ));
                    items.extend(read_shell_key(
                        true,
                        &format!("{base}\\shell"),
                        scope,
                        &layer,
                    ));
                    items.extend(read_shellex(false, &base, scope, &layer));
                    items.extend(read_shellex(true, &base, scope, &layer));
                }
            }
        }
        Scope::Folder | Scope::FolderBackground | Scope::DesktopBackground | Scope::Drive => {
            let class = match scope {
                Scope::Folder => "Directory",
                Scope::FolderBackground => "Directory\\Background",
                Scope::DesktopBackground => "DesktopBackground",
                _ => "Drive",
            };
            let layer = Layer::Global;
            for machine in [false, true] {
                items.extend(read_shell_key(
                    machine,
                    &format!("{CLASSES}\\{class}\\shell"),
                    scope,
                    &layer,
                ));
                items.extend(read_shellex(
                    machine,
                    &format!("{CLASSES}\\{class}"),
                    scope,
                    &layer,
                ));
            }
        }
        Scope::OpenWith => match ext {
            Some(ext) => items.extend(scan_openwith(ext)),
            None => items.extend(scan_openwith_all()),
        },
        Scope::SendTo => items.extend(scan_shortcut_dir(sendto_dir(), scope)),
        Scope::WinX => items.extend(scan_winx()),
        Scope::New => items.extend(scan_new_menu()),
        Scope::Win11 => items.extend(scan_win11_menu()),
        Scope::Custom => items.extend(scan_custom()),
    }

    items
}

// 从备份记录还原出停用条目的展示形态，分组与正常扫描结果保持一致。
fn backup_hidden_entries(scope: Scope, ext: Option<&str>, every_type: bool) -> Vec<MenuEntry> {
    let label = scope.label();
    let mut items = Vec::new();
    for record in crate::backup::load().entries {
        if record.scope != label {
            continue;
        }
        if scope == Scope::OpenWith {
            // 关联位置的记录随主记录一起恢复，不单独成行
            if record.id.contains("::related::") {
                continue;
            }
            if let Some(ext) = ext {
                let ext = dotted_ext(ext);
                if !open_with_id_ext(&record.id)
                    .is_some_and(|value| value.eq_ignore_ascii_case(&ext))
                {
                    continue;
                }
            }
        }
        if scope == Scope::File {
            match ext {
                Some(ext) => {
                    let perceived = perceived_of(ext);
                    let progid = progid_of(ext);
                    let related = record.path.contains(ext)
                        || (!perceived.is_empty()
                            && record
                                .path
                                .contains(&format!("SystemFileAssociations\\{perceived}")))
                        || (!progid.is_empty() && record.path.contains(&progid));
                    if !related {
                        continue;
                    }
                }
                None if !every_type => {
                    if !record.path.contains("\\*\\") {
                        continue;
                    }
                }
                None => {}
            }
        }
        let location = if record.hive.eq_ignore_ascii_case("FILE") {
            Location::File(PathBuf::from(&record.path))
        } else {
            Location::Registry {
                machine: record.hive.eq_ignore_ascii_case("HKLM"),
                path: record.path.clone(),
            }
        };
        let mut command = match &record.payload {
            crate::backup::Payload::RegistryValue { data, .. } => Some(data.clone()),
            crate::backup::Payload::RegistryKey { tree } => tree_command(tree),
            crate::backup::Payload::File { path } => Some(path.clone()),
        };
        let mut icon = command.clone();
        let mut kind = if scope == Scope::OpenWith {
            open_with_source(&record.path, command.as_deref().unwrap_or_default())
        } else if command
            .as_deref()
            .is_some_and(|value| value.to_ascii_lowercase().contains("program files"))
        {
            Source::ThirdParty
        } else if record.hive.eq_ignore_ascii_case("HKLM") {
            Source::System
        } else {
            Source::User
        };
        // 打开方式备份保存的是登记值的数据而非启动命令，补回时按登记类型重新解析，展示才与启用时一致
        if scope == Scope::OpenWith {
            let machine = record.hive.eq_ignore_ascii_case("HKLM");
            if let Some((resolved, resolved_icon, resolved_kind)) =
                open_with_display(&record.id, machine)
            {
                command = resolved;
                icon = resolved_icon;
                kind = resolved_kind;
            }
        }
        items.push(MenuEntry {
            id: record.id.clone(),
            scope,
            layer: layer_from_backup(scope, &record),
            name: record.name.clone(),
            kind,
            enabled: false,
            locked: false,
            icon,
            command,
            location,
            raw_verb: record.value_name.clone(),
            related: Vec::new(),
            extended: false,
            submenu: false,
            note: None,
        });
    }
    items
}

// 按登记类型从注册表重新解析停用的打开方式条目的启动命令、图标与来源，ProgID 与 Assoc 的值名或数据是 ProgID 而非命令
fn open_with_display(id: &str, machine: bool) -> Option<(Option<String>, Option<String>, Source)> {
    let parts: Vec<&str> = id.split("::").collect();
    let key = parts.get(3).copied()?;
    match parts.get(1).copied()? {
        "ProgID" | "Assoc" => {
            let info = progid_info(key, machine);
            let kind = if info.packaged {
                Source::Packaged
            } else {
                Source::ThirdParty
            };
            Some((info.command, info.icon, kind))
        }
        "Supported" => {
            let base = format!("{CLASSES}\\Applications\\{key}");
            let command = open_read(machine, &format!("{base}\\shell\\open\\command"))
                .and_then(|opened| read_string(&opened, ""))
                .unwrap_or_else(|| key.to_string());
            let icon = open_read(machine, &format!("{base}\\DefaultIcon"))
                .and_then(|opened| read_string(&opened, ""))
                .unwrap_or_else(|| command.clone());
            Some((Some(command.clone()), Some(icon), source_for_exe(&command)))
        }
        _ => None,
    }
}

// 备份记录只保存登记位置，分组信息从 id 与路径里还原成与扫描一致的形态。
fn layer_from_backup(scope: Scope, record: &crate::backup::BackupEntry) -> Layer {
    let parts: Vec<&str> = record.id.split("::").collect();
    if scope == Scope::File && parts.len() >= 2 {
        let title = parts[1];
        if title.starts_with("全局") {
            return Layer::Global;
        }
        if let Some(perceived) = title.strip_prefix("感知类型 · ") {
            return Layer::Perceived(perceived.to_string());
        }
        if let Some(format) = title.strip_prefix("该格式 · ") {
            return Layer::Format(format.to_string());
        }
    }
    if scope == Scope::OpenWith {
        let ext = parts.get(2).copied().unwrap_or_default();
        return open_with_layer(&ext, &record.path);
    }
    match scope {
        Scope::Win11 => Layer::Section {
            title: "打包应用菜单".to_string(),
            hint: "HKLM\\Software\\Classes\\PackagedCom\\Package\\<Package>\\Class\\<CLSID>"
                .to_string(),
        },
        Scope::New => Layer::Section {
            title: "新建模板".to_string(),
            hint: "HKCR\\<ext>\\ShellNew".to_string(),
        },
        _ => Layer::Global,
    }
}

fn tree_command(tree: &crate::backup::RegTree) -> Option<String> {
    tree.children
        .iter()
        .find(|node| node.name.eq_ignore_ascii_case("command"))
        .and_then(|node| node.tree.values.iter().find(|value| value.name.is_empty()))
        .map(|value| value.data.clone())
}

pub fn sendto_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|p| p.join("Microsoft\\Windows\\SendTo"))
}

fn scan_shortcut_dir(dir: Option<PathBuf>, scope: Scope) -> Vec<MenuEntry> {
    let Some(dir) = dir else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        let disabled = file_name.ends_with(".disabled");
        let base = file_name.trim_end_matches(".disabled").to_string();
        let stem = Path::new(&base)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| base.clone());

        items.push(MenuEntry {
            id: format!("{}::{}", scope.label(), base),
            scope,
            layer: Layer::Global,
            name: stem,
            kind: Source::User,
            enabled: !disabled,
            locked: false,
            icon: Some(path.display().to_string()),
            command: Some(path.display().to_string()),
            location: Location::File(path),
            raw_verb: None,
            related: Vec::new(),
            extended: false,
            submenu: false,
            note: None,
        });
    }
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

fn scan_winx() -> Vec<MenuEntry> {
    let Some(local) = dirs::data_local_dir() else {
        return Vec::new();
    };
    let root = local.join("Microsoft\\Windows\\WinX");
    let Ok(groups) = std::fs::read_dir(&root) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for group in groups.flatten() {
        let group_path = group.path();
        if !group_path.is_dir() {
            continue;
        }
        let group_name = group.file_name().to_string_lossy().to_string();
        let layer = match group_name.as_str() {
            "Group1" => Layer::Global,
            "Group2" => Layer::Perceived("Group2".to_string()),
            "Group3" => Layer::Perceived("Group3".to_string()),
            _ => continue,
        };
        for entry in std::fs::read_dir(&group_path)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            let disabled = file_name.ends_with(".disabled");
            let base = file_name.trim_end_matches(".disabled").to_string();
            let stem = Path::new(&base)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| base.clone());
            items.push(MenuEntry {
                id: format!("WinX::{group_name}::{base}"),
                scope: Scope::WinX,
                layer: layer.clone(),
                name: stem,
                kind: Source::System,
                enabled: !disabled,
                locked: false,
                icon: Some(path.display().to_string()),
                command: Some(path.display().to_string()),
                location: Location::File(path),
                raw_verb: None,
                related: Vec::new(),
                extended: false,
                submenu: false,
                note: None,
            });
        }
    }
    items
}

fn count_subkeys(machine: bool, path: &str) -> usize {
    open_read(machine, path)
        .map(|key| key.enum_keys().flatten().count())
        .unwrap_or(0)
}

/// 某个格式下的菜单项数量，与选定该格式后的列表条数一致。
pub fn count_format(ext: &str) -> usize {
    let progid = progid_of(ext);
    let perceived = perceived_of(ext);
    let mut total = 0;
    for machine in [false, true] {
        if !progid.is_empty() {
            let base = format!("{CLASSES}\\{progid}");
            total += count_subkeys(machine, &format!("{base}\\shell"));
            total += count_subkeys(machine, &format!("{base}\\shellex\\ContextMenuHandlers"));
        }
        if !perceived.is_empty() {
            let base = format!("{CLASSES}\\{SYSTEM_FILE_ASSOC}\\{perceived}");
            total += count_subkeys(machine, &format!("{base}\\shell"));
            total += count_subkeys(machine, &format!("{base}\\shellex\\ContextMenuHandlers"));
        }
    }
    total
}

/// 读取某个扩展名登记的「打开方式」候补程序与 ProgID 关联。
pub fn scan_openwith(ext: &str) -> Vec<MenuEntry> {
    scan_openwith_indexed(&dotted_ext(ext), &OpenWithIndex::load())
}

fn dotted_ext(ext: &str) -> String {
    if ext.starts_with('.') {
        ext.to_string()
    } else {
        format!(".{ext}")
    }
}

// 资源管理器列出打开方式时，除 OpenWithList 与 OpenWithProgids 外还会汇总
// RegisteredApplications 与 Applications\\*.exe 下的登记，这两处与具体格式无关，一次读取后按格式索引。
struct OpenWithIndex {
    associations: HashMap<String, Vec<Association>>,
    supported: HashMap<String, Vec<SupportedApp>>,
}

#[derive(Clone)]
struct Association {
    machine: bool,
    // FileAssociations 键的完整路径，停用时从中删除以扩展名为名的值
    path: String,
    app_name: Option<String>,
}

#[derive(Clone)]
struct SupportedApp {
    machine: bool,
    exe: String,
    friendly: Option<String>,
}

impl OpenWithIndex {
    fn load() -> Self {
        let mut index = OpenWithIndex {
            associations: HashMap::new(),
            supported: HashMap::new(),
        };
        index.add_registered(false, "SOFTWARE\\RegisteredApplications");
        index.add_registered(true, "SOFTWARE\\RegisteredApplications");
        // 32 位程序的注册信息写在 WOW6432Node 下
        index.add_registered(true, "SOFTWARE\\WOW6432Node\\RegisteredApplications");
        index.add_applications(false);
        index.add_applications(true);
        index
    }

    fn add_registered(&mut self, machine: bool, root: &str) {
        let Some(key) = open_read(machine, root) else {
            return;
        };
        for (app, _) in key.enum_values().flatten() {
            let Some(caps) = read_string(&key, &app) else {
                continue;
            };
            let caps = caps.trim_end_matches('\\');
            let app_name =
                open_read(machine, caps).and_then(|caps| read_string(&caps, "ApplicationName"));
            let path = format!("{caps}\\FileAssociations");
            let Some(list) = open_read(machine, &path) else {
                continue;
            };
            for (ext, _) in list.enum_values().flatten() {
                self.associations
                    .entry(ext.to_ascii_lowercase())
                    .or_default()
                    .push(Association {
                        machine,
                        path: path.clone(),
                        app_name: app_name.clone(),
                    });
            }
        }
    }

    fn add_applications(&mut self, machine: bool) {
        let Some(root) = open_read(machine, &format!("{CLASSES}\\Applications")) else {
            return;
        };
        for exe in root.enum_keys().flatten() {
            let Ok(app) = root.open_subkey_with_flags(&exe, KEY_READ) else {
                continue;
            };
            let friendly = read_string(&app, "FriendlyAppName");
            // 标记 NoOpenWith 的程序不再按 SupportedTypes 列出，资源管理器同样跳过它
            if !has_value(&app, "NoOpenWith") {
                if let Ok(types) = app.open_subkey_with_flags("SupportedTypes", KEY_READ) {
                    for (ext, _) in types.enum_values().flatten() {
                        self.supported
                            .entry(ext.to_ascii_lowercase())
                            .or_default()
                            .push(SupportedApp {
                                machine,
                                exe: exe.clone(),
                                friendly: friendly.clone(),
                            });
                    }
                }
            }
            let Ok(caps) = app.open_subkey_with_flags("Capabilities", KEY_READ) else {
                continue;
            };
            let app_name = read_string(&caps, "ApplicationName").or(friendly);
            let Ok(list) = caps.open_subkey_with_flags("FileAssociations", KEY_READ) else {
                continue;
            };
            for (ext, _) in list.enum_values().flatten() {
                self.associations
                    .entry(ext.to_ascii_lowercase())
                    .or_default()
                    .push(Association {
                        machine,
                        path: format!(
                            "{CLASSES}\\Applications\\{exe}\\Capabilities\\FileAssociations"
                        ),
                        app_name: app_name.clone(),
                    });
            }
        }
    }
}

fn scan_openwith_indexed(ext_dotted: &str, index: &OpenWithIndex) -> Vec<MenuEntry> {
    let ext_key = ext_dotted.to_ascii_lowercase();
    let list_path = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext_dotted}\\OpenWithList"
    );
    let list_layer = open_with_layer(ext_dotted, &list_path);
    let mut items: Vec<MenuEntry> = Vec::new();
    // 同一程序常在多处登记，按 exe 文件名与 ProgID 合并成一条，其余位置记入 related 以便一并停用
    let mut owners: HashMap<String, usize> = HashMap::new();

    for (index, (value_name, exe)) in open_with_list_path(ext_dotted).into_iter().enumerate() {
        if owners.contains_key(&exe.to_ascii_lowercase()) {
            continue;
        }
        let entry = openwith_entry(ext_dotted, &exe, &value_name, index, &list_layer);
        merge_open_with(&mut items, &mut owners, entry, &[Some(exe)], false);
    }

    for (progid, machine, path) in open_with_progids(ext_dotted) {
        let info = progid_info(&progid, machine);
        merge_open_with(
            &mut items,
            &mut owners,
            MenuEntry {
                id: format!("OpenWith::ProgID::{ext_dotted}::{progid}"),
                scope: Scope::OpenWith,
                layer: open_with_layer(ext_dotted, &path),
                name: info.name.clone(),
                kind: if info.packaged {
                    Source::Packaged
                } else {
                    Source::ThirdParty
                },
                enabled: true,
                locked: false,
                icon: info.icon.clone(),
                command: info.command.clone(),
                location: Location::Registry { machine, path },
                raw_verb: Some(progid.clone()),
                related: Vec::new(),
                extended: false,
                submenu: false,
                note: Some("移除会先写入备份，勾选可恢复".to_string()),
            },
            &[Some(progid), info.exe.clone()],
            false,
        );
    }

    if let Some(associations) = index.associations.get(&ext_key) {
        for assoc in associations {
            let Some(progid) =
                open_read(assoc.machine, &assoc.path).and_then(|key| read_string(&key, ext_dotted))
            else {
                continue;
            };
            let info = progid_info(&progid, assoc.machine);
            merge_open_with(
                &mut items,
                &mut owners,
                MenuEntry {
                    id: format!("OpenWith::Assoc::{ext_dotted}::{progid}"),
                    scope: Scope::OpenWith,
                    layer: open_with_layer(ext_dotted, &assoc.path),
                    name: assoc.app_name.clone().unwrap_or_else(|| info.name.clone()),
                    kind: if info.packaged {
                        Source::Packaged
                    } else {
                        Source::ThirdParty
                    },
                    enabled: true,
                    locked: false,
                    icon: info.icon.clone(),
                    command: info.command.clone(),
                    location: Location::Registry {
                        machine: assoc.machine,
                        path: assoc.path.clone(),
                    },
                    raw_verb: Some(ext_dotted.to_string()),
                    related: Vec::new(),
                    extended: false,
                    submenu: false,
                    note: Some("移除会先写入备份，勾选可恢复".to_string()),
                },
                &[Some(progid.clone()), info.exe.clone()],
                assoc.app_name.is_some(),
            );
        }
    }

    if let Some(apps) = index.supported.get(&ext_key) {
        for app in apps {
            let base = format!("{CLASSES}\\Applications\\{}", app.exe);
            let command = open_read(app.machine, &format!("{base}\\shell\\open\\command"))
                .and_then(|key| read_string(&key, ""))
                .unwrap_or_else(|| app.exe.clone());
            let icon = open_read(app.machine, &format!("{base}\\DefaultIcon"))
                .and_then(|key| read_string(&key, ""))
                .unwrap_or_else(|| command.clone());
            merge_open_with(
                &mut items,
                &mut owners,
                MenuEntry {
                    id: format!("OpenWith::Supported::{ext_dotted}::{}", app.exe),
                    scope: Scope::OpenWith,
                    layer: open_with_layer(ext_dotted, &format!("{base}\\SupportedTypes")),
                    name: app.friendly.clone().unwrap_or_else(|| stem_of(&app.exe)),
                    kind: source_for_exe(&command),
                    enabled: true,
                    locked: false,
                    icon: Some(icon),
                    command: Some(command.clone()),
                    location: Location::Registry {
                        machine: app.machine,
                        path: format!("{base}\\SupportedTypes"),
                    },
                    raw_verb: Some(ext_dotted.to_string()),
                    related: Vec::new(),
                    extended: false,
                    submenu: false,
                    note: Some("移除会先写入备份，勾选可恢复".to_string()),
                },
                &[Some(app.exe.clone()), exe_from_command(&command)],
                app.friendly.is_some(),
            );
        }
    }

    // 主登记仍在列表里时只保留原条目，避免同一 id 出现启用与隐藏两行
    let hidden: Vec<MenuEntry> = hidden_open_with_entries(ext_dotted)
        .into_iter()
        .filter(|hidden| !items.iter().any(|item| item.id == hidden.id))
        .collect();
    items.extend(hidden);

    // 登记位置当前不可写的条目提前在备注里说明：HKLM 需要管理员权限，其余位置改写时会临时取得所有权
    let mut writable: HashMap<(bool, String), bool> = HashMap::new();
    for item in items.iter_mut().filter(|item| item.enabled) {
        if let Some(reason) = open_write_note(item, &mut writable) {
            item.note = Some(reason);
        }
    }
    items
}

// 条目涉及的全部注册表位置：自身的登记位置加上关联登记。
fn registry_sources(entry: &MenuEntry) -> Vec<(bool, String)> {
    let mut sources: Vec<(bool, String)> = entry
        .related
        .iter()
        .map(|(source, _)| decode_source(source))
        .collect();
    if let Location::Registry { machine, path } = &entry.location {
        sources.push((*machine, path.clone()));
    }
    sources
}

// 以写权限试开每处登记，把不可写的原因写进备注，例如打包应用在 AppModel 仓库里的登记。
fn open_write_note(entry: &MenuEntry, cache: &mut HashMap<(bool, String), bool>) -> Option<String> {
    let mut needs_admin = false;
    let mut denied = false;
    for (machine, path) in registry_sources(entry) {
        let writable = *cache
            .entry((machine, path))
            .or_insert_with_key(|(machine, path)| open_write(*machine, path).is_ok());
        if writable {
            continue;
        }
        denied = true;
        needs_admin |= machine;
    }
    if !denied {
        return None;
    }
    Some(
        if needs_admin {
            "登记在 HKLM，需要以管理员身份运行才能改写"
        } else {
            "当前账户对该登记位置只有读取权限，改写时会临时取得所有权，完成后恢复原权限"
        }
        .to_string(),
    )
}

/// 登记位置当前不可写时，改写前需要临时取得所有权。
pub fn needs_ownership(entry: &MenuEntry) -> bool {
    registry_sources(entry)
        .iter()
        .any(|(machine, path)| !open_write(*machine, path).is_ok())
}

// 注册表键的标准访问权限位，与 winreg 的 KEY_* 同属访问掩码
const READ_CONTROL: u32 = 0x2_0000;
const WRITE_DAC: u32 = 0x4_0000;
const WRITE_OWNER: u32 = 0x8_0000;

// 取得所有权期间持有的键句柄与原始安全描述符，恢复时原样写回。
struct KeyAccess {
    key: RegKey,
    original: Vec<u8>,
}

impl KeyAccess {
    fn restore(self) -> Result<()> {
        use windows_sys::Win32::Security::{
            DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
        };
        use windows_sys::Win32::System::Registry::RegSetKeySecurity;

        let code = unsafe {
            RegSetKeySecurity(
                self.key.raw_handle(),
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                self.original.as_ptr() as PSECURITY_DESCRIPTOR,
            )
        };
        os_result(code, "恢复登记位置的原有权限")
    }
}

/// 在 f 执行期间让条目涉及的每个不可写位置临时可写，结束后恢复原有所有者与权限列表。
pub fn with_key_access<T>(entry: &MenuEntry, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let mut guards: Vec<KeyAccess> = Vec::new();
    for (machine, path) in registry_sources(entry) {
        if open_write(machine, &path).is_ok() {
            continue;
        }
        match take_key_access(machine, &path) {
            Ok(guard) => guards.push(guard),
            Err(err) => {
                for guard in guards {
                    let _ = guard.restore();
                }
                return Err(err);
            }
        }
    }
    let result = f();
    let mut restore_error = None;
    for guard in guards {
        if let Err(err) = guard.restore() {
            restore_error = Some(err);
        }
    }
    match (result, restore_error) {
        (Ok(_), Some(err)) => Err(err.context("改写已完成，但未能恢复登记位置的原有权限")),
        (result, _) => result,
    }
}

// 临时取得某个键的所有权并给管理员组加上写入权限，只作用于该键本身，不继承到子项。
fn take_key_access(machine: bool, path: &str) -> Result<KeyAccess> {
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, InitializeSecurityDescriptor, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR, SetSecurityDescriptorOwner,
    };
    use windows_sys::Win32::System::Registry::RegSetKeySecurity;
    use windows_sys::Win32::System::SystemServices::SECURITY_DESCRIPTOR_REVISION;

    enable_privilege("SeTakeOwnershipPrivilege")?;
    enable_privilege("SeRestorePrivilege")?;
    let base = if machine { hklm() } else { hkcu() };
    let display = format!("HK{}\\{path}", if machine { "LM" } else { "CU" });
    // 先凭「取得所有权」特权换掉所有者，成为所有者后才有更改权限列表的资格
    let key = base
        .open_subkey_with_flags(path, READ_CONTROL | WRITE_OWNER)
        .with_context(|| format!("打开 {display} 的所有权失败"))?;
    let original = read_security(&key)?;
    let admin = AdminSid::acquire()?;
    unsafe {
        let mut descriptor = SECURITY_DESCRIPTOR::default();
        let pointer = descriptor_ptr(&mut descriptor);
        if InitializeSecurityDescriptor(pointer, SECURITY_DESCRIPTOR_REVISION) == 0
            || SetSecurityDescriptorOwner(pointer, admin.0, 0) == 0
        {
            anyhow::bail!("构造所有者信息失败");
        }
        os_result(
            RegSetKeySecurity(key.raw_handle(), OWNER_SECURITY_INFORMATION, pointer),
            "更改登记位置的所有者",
        )?;
    }
    drop(key);
    // 成为所有者后重新打开，此时才有更改权限列表的资格，之后任何失败都要把原有安全描述符写回
    let key = match base.open_subkey_with_flags(path, READ_CONTROL | WRITE_DAC | WRITE_OWNER) {
        Ok(key) => key,
        Err(err) => {
            let _ = restore_security(&base, path, &original);
            return Err(
                anyhow::Error::from(err).context(format!("以所有者身份打开 {display} 失败"))
            );
        }
    };
    if let Err(err) = grant_admin_write(&key, &admin, &original) {
        let code = unsafe {
            RegSetKeySecurity(
                key.raw_handle(),
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                original.as_ptr() as PSECURITY_DESCRIPTOR,
            )
        };
        return Err(if code == windows_sys::Win32::Foundation::ERROR_SUCCESS {
            err
        } else {
            err.context("并且恢复登记位置的原有权限失败")
        });
    }
    Ok(KeyAccess { key, original })
}

// 所有权已更换但还没拿到可写句柄时，凭特权重新打开并把原有安全描述符写回。
fn restore_security(base: &RegKey, path: &str, original: &[u8]) -> Result<()> {
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    };
    use windows_sys::Win32::System::Registry::RegSetKeySecurity;

    let key = base.open_subkey_with_flags(path, READ_CONTROL | WRITE_OWNER)?;
    let code = unsafe {
        RegSetKeySecurity(
            key.raw_handle(),
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            original.as_ptr() as PSECURITY_DESCRIPTOR,
        )
    };
    os_result(code, "恢复登记位置的原有权限")
}

// 在原有权限列表上追加只对本键生效的管理员写入权限，不继承到子项。
fn grant_admin_write(key: &RegKey, admin: &AdminSid, original: &[u8]) -> Result<()> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        EXPLICIT_ACCESS_W, GRANT_ACCESS, SetEntriesInAclW, TRUSTEE_IS_SID,
        TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
    };
    use windows_sys::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, InitializeSecurityDescriptor,
        NO_INHERITANCE, PSECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR, SetSecurityDescriptorDacl,
    };
    use windows_sys::Win32::System::Registry::RegSetKeySecurity;
    use windows_sys::Win32::System::SystemServices::SECURITY_DESCRIPTOR_REVISION;

    unsafe {
        let mut present = 0i32;
        let mut defaulted = 0i32;
        let mut acl: *mut ACL = std::ptr::null_mut();
        if GetSecurityDescriptorDacl(
            original.as_ptr() as PSECURITY_DESCRIPTOR,
            &mut present,
            &mut acl,
            &mut defaulted,
        ) == 0
        {
            anyhow::bail!("读取登记位置的原有权限失败");
        }
        // 与程序写入时申请的权限保持一致，少了任何一位都会在打开时被拒绝
        let access = EXPLICIT_ACCESS_W {
            grfAccessPermissions: KEY_READ | KEY_WRITE | READ_CONTROL | WRITE_DAC | WRITE_OWNER,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: NO_INHERITANCE,
            Trustee: TRUSTEE_W {
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
                ptstrName: admin.0.cast(),
                ..Default::default()
            },
        };
        let mut merged: *mut ACL = std::ptr::null_mut();
        os_result(
            SetEntriesInAclW(1, &access, acl, &mut merged),
            "追加管理员写入权限",
        )?;
        let mut descriptor = SECURITY_DESCRIPTOR::default();
        let pointer = descriptor_ptr(&mut descriptor);
        let written = InitializeSecurityDescriptor(pointer, SECURITY_DESCRIPTOR_REVISION) != 0
            && SetSecurityDescriptorDacl(pointer, 1, merged, 0) != 0;
        let code = RegSetKeySecurity(key.raw_handle(), DACL_SECURITY_INFORMATION, pointer);
        LocalFree(merged.cast());
        if !written {
            anyhow::bail!("构造权限列表失败");
        }
        os_result(code, "授予管理员写入权限")
    }
}

// 把 Win32 错误码转成带操作说明的错误，成功时返回 Ok。
fn os_result(code: u32, action: &str) -> Result<()> {
    if code == windows_sys::Win32::Foundation::ERROR_SUCCESS {
        return Ok(());
    }
    Err(
        anyhow::Error::from(std::io::Error::from_raw_os_error(code as i32))
            .context(format!("{action}失败")),
    )
}

// 读取键当前的所有者与权限列表，保存为可原样写回的自相对安全描述符。
fn read_security(key: &RegKey) -> Result<Vec<u8>> {
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    };
    use windows_sys::Win32::System::Registry::RegGetKeySecurity;

    let info = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let handle = key.raw_handle();
    let mut size = 0u32;
    unsafe {
        RegGetKeySecurity(handle, info, std::ptr::null_mut(), &mut size);
        if size == 0 {
            anyhow::bail!("读取登记位置的权限失败");
        }
        let mut buffer = vec![0u8; size as usize + 64];
        let code = RegGetKeySecurity(
            handle,
            info,
            buffer.as_mut_ptr() as PSECURITY_DESCRIPTOR,
            &mut size,
        );
        os_result(code, "读取登记位置的权限")?;
        Ok(buffer)
    }
}

// 为当前进程启用一项特权，没有该项特权时说明需要管理员身份。
fn enable_privilege(name: &str) -> Result<()> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_NOT_ALL_ASSIGNED, GetLastError, LUID};
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            anyhow::bail!("打开进程令牌失败");
        }
        let mut luid = LUID::default();
        let found = LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid) != 0;
        let mut state = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        if found {
            AdjustTokenPrivileges(
                token,
                0,
                &mut state,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
        }
        let code = GetLastError();
        CloseHandle(token);
        if !found || code == ERROR_NOT_ALL_ASSIGNED {
            anyhow::bail!("当前进程没有「{name}」特权，需要以管理员身份运行");
        }
    }
    Ok(())
}

// 管理员组的 SID，离开作用域时释放。
use windows_sys::Win32::Security::{
    AllocateAndInitializeSid, FreeSid, PSECURITY_DESCRIPTOR, PSID, SECURITY_DESCRIPTOR,
    SECURITY_NT_AUTHORITY,
};

struct AdminSid(PSID);

impl AdminSid {
    fn acquire() -> Result<Self> {
        let mut sid: PSID = std::ptr::null_mut();
        let ok = unsafe {
            AllocateAndInitializeSid(
                &SECURITY_NT_AUTHORITY,
                2,
                32,
                544,
                0,
                0,
                0,
                0,
                0,
                0,
                &mut sid,
            )
        };
        if ok == 0 {
            anyhow::bail!("构造管理员组 SID 失败");
        }
        Ok(Self(sid))
    }
}

impl Drop for AdminSid {
    fn drop(&mut self) {
        unsafe { FreeSid(self.0) };
    }
}

// SECURITY_DESCRIPTOR 的指针形式，Win32 接口按 PSECURITY_DESCRIPTOR 接收。
fn descriptor_ptr(descriptor: &mut SECURITY_DESCRIPTOR) -> PSECURITY_DESCRIPTOR {
    descriptor as *mut SECURITY_DESCRIPTOR as PSECURITY_DESCRIPTOR
}

thread_local! {
    static PERMISSIONS: std::cell::RefCell<HashMap<(bool, String), Option<Vec<AccountPermission>>>> =
        std::cell::RefCell::new(HashMap::new());
}

/// 一个账户对注册表键的访问权限。
#[derive(Clone)]
pub struct AccountPermission {
    pub account: String,
    // false 表示拒绝
    pub allowed: bool,
    pub access: &'static str,
}

/// 一处登记键的权限：当前账户能否写入，以及各账户的权限列表。
#[derive(Clone)]
pub struct KeyPermissions {
    // HKCU 或 HKLM 加键名
    pub title: String,
    pub conclusion: &'static str,
    pub entries: Vec<AccountPermission>,
}

/// 读出注册表键的权限列表，已知账户在前，只有 SID 的未知账户在后，结果按键缓存。
pub fn key_permissions(machine: bool, path: &str) -> Option<Vec<AccountPermission>> {
    let key = (machine, path.to_string());
    if let Some(cached) = PERMISSIONS.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let result = read_key_permissions(machine, path);
    PERMISSIONS.with(|cache| cache.borrow_mut().insert(key, result.clone()));
    result
}

// 重新扫描时清掉权限缓存，用户改过权限后才能看到新结果。
pub fn clear_permission_cache() {
    PERMISSIONS.with(|cache| cache.borrow_mut().clear());
}

/// 汇总条目各处登记键的权限：先说明当前账户能否写入，再按账户列出权限。
pub fn entry_permissions(entry: &MenuEntry) -> Option<Vec<KeyPermissions>> {
    let Location::Registry { machine, path } = &entry.location else {
        return None;
    };
    let mut sources = vec![(*machine, path.clone(), String::new())];
    for (source, _) in &entry.related {
        let (machine, path) = decode_source(source);
        sources.push((machine, path, "关联登记 ".to_string()));
    }
    let mut locations = Vec::new();
    for (machine, path, prefix) in sources {
        // 以写权限试开一次，结论比逐条解读权限列表更直接
        let conclusion = if open_write(machine, &path).is_ok() {
            "当前账户可写入"
        } else if machine {
            "当前账户不可写入，HKLM 需要管理员权限"
        } else {
            "当前账户不可写入"
        };
        locations.push(KeyPermissions {
            title: format!(
                "{prefix}{}\\{}",
                if machine { "HKLM" } else { "HKCU" },
                path.rsplit('\\').next().unwrap_or(&path)
            ),
            conclusion,
            entries: key_permissions(machine, &path).unwrap_or_default(),
        });
    }
    Some(locations)
}

fn read_key_permissions(machine: bool, path: &str) -> Option<Vec<AccountPermission>> {
    use std::ffi::c_void;
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACCESS_DENIED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce,
        GetSecurityDescriptorDacl, PSECURITY_DESCRIPTOR, PSID,
    };
    use windows_sys::Win32::System::Registry::RegGetKeySecurity;
    use windows_sys::Win32::System::SystemServices::{
        ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE,
    };

    let key = open_read(machine, path)?;
    let handle = key.raw_handle();
    unsafe {
        let mut size = 0u32;
        RegGetKeySecurity(
            handle,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            &mut size,
        );
        if size == 0 {
            return None;
        }
        // 权限描述符的长度在两次调用之间可能变化，多留余量避免越界
        let mut buffer = vec![0u8; size as usize + 64];
        let descriptor: PSECURITY_DESCRIPTOR = buffer.as_mut_ptr() as *mut c_void;
        if RegGetKeySecurity(handle, DACL_SECURITY_INFORMATION, descriptor, &mut size) != 0 {
            return None;
        }
        let mut present = 0i32;
        let mut defaulted = 0i32;
        let mut acl: *mut ACL = std::ptr::null_mut();
        if GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted) == 0
            || acl.is_null()
        {
            return None;
        }
        let mut entries = Vec::new();
        for index in 0..(*acl).AceCount as u32 {
            let mut ace: *mut c_void = std::ptr::null_mut();
            if GetAce(acl, index, &mut ace) == 0 || ace.is_null() {
                continue;
            }
            let header = &*(ace as *const ACE_HEADER);
            let (mask, sid): (u32, PSID) = match header.AceType as u32 {
                ACCESS_ALLOWED_ACE_TYPE => {
                    let ace = &*(ace as *const ACCESS_ALLOWED_ACE);
                    (ace.Mask, &ace.SidStart as *const u32 as PSID)
                }
                ACCESS_DENIED_ACE_TYPE => {
                    let ace = &*(ace as *const ACCESS_DENIED_ACE);
                    (ace.Mask, &ace.SidStart as *const u32 as PSID)
                }
                _ => continue,
            };
            entries.push(AccountPermission {
                account: account_name(sid),
                allowed: header.AceType as u32 != ACCESS_DENIED_ACE_TYPE,
                access: access_label(mask),
            });
        }
        // 查不到名称的账户只有 SID，稳定排序把它们放到已知账户之后
        entries.sort_by_key(|entry| entry.account.starts_with("S-1-"));
        (!entries.is_empty()).then_some(entries)
    }
}

// 把账户 SID 转成名称，查不到名称时显示 SID 字符串。
fn account_name(sid: windows_sys::Win32::Security::PSID) -> String {
    use windows_sys::Win32::Security::{LookupAccountSidW, SID_NAME_USE};
    let mut name = [0u16; 256];
    let mut name_len = name.len() as u32;
    let mut domain = [0u16; 256];
    let mut domain_len = domain.len() as u32;
    let mut usage: SID_NAME_USE = 0;
    let found = unsafe {
        LookupAccountSidW(
            std::ptr::null(),
            sid,
            name.as_mut_ptr(),
            &mut name_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut usage,
        ) != 0
    };
    if !found {
        return sid_string(sid).unwrap_or_else(|| "未知账户".to_string());
    }
    let len = (name_len as usize).min(name.len());
    String::from_utf16_lossy(&name[..len])
        .trim_end_matches('\0')
        .to_string()
}

// 把 SID 转成 S-1-5-… 形式的字符串。
fn sid_string(sid: windows_sys::Win32::Security::PSID) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;

    let mut text: windows_sys::core::PWSTR = std::ptr::null_mut();
    unsafe {
        if ConvertSidToStringSidW(sid, &mut text) == 0 || text.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *text.add(len) != 0 {
            len += 1;
        }
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Some(value)
    }
}

// 键的访问掩码归并为读取、写入与完全控制，删除值只需要写入。
fn access_label(mask: u32) -> &'static str {
    if mask & KEY_ALL_ACCESS == KEY_ALL_ACCESS {
        return "完全控制";
    }
    let read = mask & (KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS) != 0;
    let write = mask & (KEY_SET_VALUE | KEY_CREATE_SUB_KEY | DELETE) != 0;
    match (read, write) {
        (true, true) => "读写",
        (true, false) => "读取",
        (false, true) => "写入",
        (false, false) => "无常规权限",
    }
}

// 打开方式条目的来源按登记位置判断，备份里保存的值数据是 ProgID 或程序名，不能当启动命令用。
fn open_with_source(path: &str, data: &str) -> Source {
    if data.starts_with("AppX") || path.contains("AppModel\\") {
        Source::Packaged
    } else if path.contains("\\Capabilities\\")
        || path.contains("RegisteredApplications")
        || path.contains("OpenWithProgids")
    {
        Source::ThirdParty
    } else {
        Source::User
    }
}

// 宿主进程承载的登记无法区分具体程序，不作为合并键。
const HOST_EXES: [&str; 7] = [
    "rundll32.exe",
    "explorer.exe",
    "cmd.exe",
    "powershell.exe",
    "wscript.exe",
    "dllhost.exe",
    "svchost.exe",
];

// 把一处登记并入列表：exe 文件名或 ProgID 与已有条目相同时记入其 related，否则作为新条目。
fn merge_open_with(
    items: &mut Vec<MenuEntry>,
    owners: &mut HashMap<String, usize>,
    entry: MenuEntry,
    keys: &[Option<String>],
    app_named: bool,
) {
    let keys: Vec<String> = keys
        .iter()
        .flatten()
        .map(|key| key.trim().to_ascii_lowercase())
        .filter(|key| !key.is_empty() && !HOST_EXES.contains(&key.as_str()))
        .collect();
    let source = match (&entry.location, &entry.raw_verb) {
        (Location::Registry { machine, path }, Some(value)) => {
            Some((encode_source(*machine, path), value.clone()))
        }
        _ => None,
    };
    if let Some(&index) = keys.iter().find_map(|key| owners.get(key)) {
        let existing = &mut items[index];
        if let Some(source) = &source {
            let own = match &existing.location {
                Location::Registry { machine, path } => encode_source(*machine, path),
                Location::File(_) => String::new(),
            };
            // RegisteredApplications 与 Applications 可能指向同一处登记，同一键的同一个值只记一次
            let duplicate = (own == source.0
                && existing.raw_verb.as_deref() == Some(source.1.as_str()))
                || existing.related.contains(source);
            if !duplicate {
                existing.related.push(source.clone());
            }
        }
        // 以 exe 登记的条目只有文件名或类型描述，遇到带应用名的登记时改用它
        if app_named
            && (existing.id.starts_with("OpenWith::List::")
                || existing.id.starts_with("OpenWith::Supported::"))
        {
            existing.name = entry.name.clone();
        }
        for key in keys {
            owners.insert(key, index);
        }
        return;
    }
    let index = items.len();
    for key in keys {
        owners.insert(key, index);
    }
    items.push(entry);
}

// 从启动命令里取出可执行文件名，作为合并同一程序多处登记的键。
fn exe_from_command(command: &str) -> Option<String> {
    let command = command.trim();
    if command.is_empty() || command.starts_with('@') {
        return None;
    }
    let head = if let Some(rest) = command.strip_prefix('"') {
        rest.split_once('"')?.0
    } else if let Some(index) = command.to_ascii_lowercase().find(".exe") {
        &command[..index + 4]
    } else {
        command.split_whitespace().next()?
    };
    let name = Path::new(head)
        .file_name()?
        .to_string_lossy()
        .to_ascii_lowercase();
    (!name.is_empty() && !HOST_EXES.contains(&name.as_str())).then_some(name)
}

// 打开方式各登记位置对应的分组，扫描结果与备份记录共用同一套标题。
fn open_with_layer(ext_dotted: &str, path: &str) -> Layer {
    let (title, hint) = if path.contains("OpenWithList") {
        (
            format!("候补程序 · {ext_dotted}"),
            format!(
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext_dotted}\\OpenWithList"
            ),
        )
    } else if path.contains("OpenWithProgids") {
        (
            format!("ProgID 关联 · {ext_dotted}"),
            format!("HKCU|HKLM\\{CLASSES}\\{ext_dotted}\\OpenWithProgids"),
        )
    } else if path.ends_with("SupportedTypes") {
        (
            format!("支持的类型 · {ext_dotted}"),
            format!("HKCU|HKLM\\{CLASSES}\\Applications\\*.exe\\SupportedTypes"),
        )
    } else {
        (
            format!("应用关联 · {ext_dotted}"),
            "HKCU|HKLM\\SOFTWARE\\RegisteredApplications 与 Applications\\*.exe\\Capabilities 下的 FileAssociations"
                .to_string(),
        )
    };
    Layer::Section { title, hint }
}

// 打开方式条目 id 的第三段是扩展名，用它判断记录属于哪种格式。
fn open_with_id_ext(id: &str) -> Option<&str> {
    id.split("::").nth(2)
}

fn stem_of(exe: &str) -> String {
    Path::new(exe)
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| exe.to_string())
}

fn source_for_exe(text: &str) -> Source {
    if text.to_ascii_lowercase().contains("program files") {
        Source::ThirdParty
    } else {
        Source::User
    }
}

pub use crate::backup::Strategy;

const TREE_BACKUP: &str = "Software\\ContextMenuManager\\TreeBackups";

// 读取一个注册表子树，供备份方式保存原始数据。
pub fn dump_registry_tree(machine: bool, path: &str) -> Result<crate::backup::RegTree> {
    let key = open_read(machine, path).context("读取注册表键失败")?;
    Ok(dump_node(&key)?)
}

fn dump_node(key: &RegKey) -> Result<crate::backup::RegTree> {
    let mut tree = crate::backup::RegTree::default();
    for (name, value) in key.enum_values().flatten() {
        let data = match value.vtype {
            REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => value.to_string(),
            _ => value
                .bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        };
        tree.values.push(crate::backup::RegValue {
            name,
            value_type: format!("{:?}", value.vtype),
            data,
        });
    }
    for name in key.enum_keys().flatten() {
        if let Ok(child) = key.open_subkey_with_flags(&name, KEY_READ) {
            tree.children.push(crate::backup::RegNode {
                name,
                tree: dump_node(&child)?,
            });
        }
    }
    Ok(tree)
}

// 把备份里的注册表子树写回目标位置。
pub fn write_registry_tree(machine: bool, path: &str, tree: &crate::backup::RegTree) -> Result<()> {
    let base = if machine { hklm() } else { hkcu() };
    let key = base.create_subkey(path)?.0;
    write_node(&key, tree)
}

fn write_node(key: &RegKey, tree: &crate::backup::RegTree) -> Result<()> {
    for value in &tree.values {
        match value.value_type.as_str() {
            "REG_DWORD" => {
                if let Ok(number) = value.data.parse::<u32>() {
                    key.set_value(&value.name, &number)?;
                }
            }
            "REG_QWORD" => {
                if let Ok(number) = value.data.parse::<u64>() {
                    key.set_value(&value.name, &number)?;
                }
            }
            "REG_BINARY" => {
                let bytes: Vec<u8> = value
                    .data
                    .as_bytes()
                    .chunks(2)
                    .filter_map(|pair| {
                        std::str::from_utf8(pair)
                            .ok()
                            .and_then(|chunk| u8::from_str_radix(chunk, 16).ok())
                    })
                    .collect();
                key.set_raw_value(
                    &value.name,
                    &winreg::RegValue {
                        bytes: bytes.into(),
                        vtype: REG_BINARY,
                    },
                )?;
            }
            _ => key.set_value(&value.name, &value.data)?,
        }
    }
    for child in &tree.children {
        let sub = key.create_subkey(&child.name)?.0;
        write_node(&sub, &child.tree)?;
    }
    Ok(())
}

// 读取单个注册表值，停用前存进备份。
pub fn read_registry_value(machine: bool, path: &str, name: &str) -> Option<(String, String)> {
    let key = open_read(machine, path)?;
    let value = key.get_raw_value(name).ok()?;
    let data = match value.vtype {
        REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => value.to_string(),
        _ => value
            .bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
    };
    Some((format!("{:?}", value.vtype), data))
}

// 把备份里的单个注册表值写回。
pub fn write_registry_value(
    machine: bool,
    path: &str,
    name: &str,
    value_type: &str,
    data: &str,
) -> Result<()> {
    let key = open_write(machine, path)?;
    match value_type {
        "REG_DWORD" => key.set_value(name, &data.parse::<u32>().unwrap_or(0))?,
        "REG_QWORD" => key.set_value(name, &data.parse::<u64>().unwrap_or(0))?,
        "REG_BINARY" => {
            let bytes: Vec<u8> = data
                .as_bytes()
                .chunks(2)
                .filter_map(|pair| {
                    std::str::from_utf8(pair)
                        .ok()
                        .and_then(|chunk| u8::from_str_radix(chunk, 16).ok())
                })
                .collect();
            key.set_raw_value(
                name,
                &winreg::RegValue {
                    bytes: bytes.into(),
                    vtype: REG_BINARY,
                },
            )?;
        }
        _ => key.set_value(name, &data)?,
    }
    Ok(())
}

// 删除注册表里的单个值或整棵子树。
pub fn delete_registry_value(machine: bool, path: &str, name: &str) -> Result<()> {
    open_write(machine, path)?.delete_value(name)?;
    Ok(())
}

pub fn delete_registry_key(machine: bool, path: &str) -> Result<()> {
    let (parent, leaf) = path.rsplit_once('\\').context("注册表路径不完整")?;
    let base = if machine { hklm() } else { hkcu() };
    base.open_subkey_with_flags(parent, KEY_ALL_ACCESS)?
        .delete_subkey_all(leaf)?;
    Ok(())
}

// 递归复制一个注册表子树，用于删除前的完整备份。
fn copy_tree(src: &RegKey, dst: &RegKey) -> Result<()> {
    for (name, value) in src.enum_values().flatten() {
        dst.set_raw_value(&name, &value)?;
    }
    for name in src.enum_keys().flatten() {
        let Ok(child) = src.open_subkey_with_flags(&name, KEY_READ) else {
            continue;
        };
        let target = dst.create_subkey(&name)?.0;
        copy_tree(&child, &target)?;
    }
    Ok(())
}

const TREE_META: &str = "Software\\ContextMenuManager\\TreeBackupMeta";

fn backup_tree(machine: bool, path: &str, id: &str, name: &str) -> Result<()> {
    let source = open_read(machine, path).context("读取待备份的注册表键失败")?;
    let store = hkcu()
        .create_subkey(&format!("{TREE_BACKUP}\\{}", backup_key_name(id)))?
        .0;
    copy_tree(&source, &store)?;
    let meta = hkcu()
        .create_subkey(&format!("{TREE_META}\\{}", backup_key_name(id)))?
        .0;
    meta.set_value("id", &id)?;
    meta.set_value("path", &path)?;
    meta.set_value("name", &name)?;
    meta.set_value("machine", &(machine as u32))?;
    Ok(())
}

// 传统方式停用的 Win11 条目：从元数据里还原出展示用的条目。
fn tree_backed_up_entries() -> Vec<MenuEntry> {
    let Some(root) = open_read(false, TREE_META) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for key_name in root.enum_keys().flatten() {
        let Ok(key) = root.open_subkey_with_flags(&key_name, KEY_READ) else {
            continue;
        };
        let Some(id) = read_string(&key, "id") else {
            continue;
        };
        let Some(path) = read_string(&key, "path") else {
            continue;
        };
        let name = read_string(&key, "name").unwrap_or_default();
        let machine = key.get_value::<u32, _>("machine").unwrap_or(1) == 1;
        items.push(MenuEntry {
            id,
            scope: Scope::Win11,
            layer: Layer::Section {
                title: "打包应用菜单".to_string(),
                hint: "HKLM\\Software\\Classes\\PackagedCom\\Package\\<Package>\\Class\\<CLSID>"
                    .to_string(),
            },
            name,
            kind: Source::Packaged,
            enabled: false,
            locked: false,
            command: None,
            icon: None,
            location: Location::Registry { machine, path },
            raw_verb: None,
            related: Vec::new(),
            extended: false,
            submenu: false,
            note: Some("已通过传统方式停用，勾选即可恢复".to_string()),
        });
    }
    items
}

fn restore_tree(machine: bool, path: &str, id: &str, strategy: Strategy) -> Result<()> {
    if strategy == Strategy::Backup {
        let Some(record) = crate::backup::take(id) else {
            anyhow::bail!("备份文件里没有这条记录");
        };
        let crate::backup::Payload::RegistryKey { tree } = record.payload else {
            anyhow::bail!("备份记录的数据类型不匹配");
        };
        write_registry_tree(machine, path, &tree)?;
        return Ok(());
    }
    let store = open_read(false, &format!("{TREE_BACKUP}\\{}", backup_key_name(id)))
        .context("没有找到备份")?;
    let base = if machine { hklm() } else { hkcu() };
    let target = base.create_subkey(path)?.0;
    copy_tree(&store, &target)?;
    let _ = hkcu().delete_subkey_all(format!("{TREE_BACKUP}\\{id}"));
    let _ = hkcu().delete_subkey_all(format!("{TREE_META}\\{id}"));
    Ok(())
}

fn tree_backed_up(id: &str) -> bool {
    open_read(false, &format!("{TREE_BACKUP}\\{}", backup_key_name(id))).is_some()
}

/// 扫描「新建」子菜单：凡是带 ShellNew 的扩展名都算一条。
pub fn scan_new_menu() -> Vec<MenuEntry> {
    let mut items = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    for machine in [false, true] {
        let Some(root) = open_read(machine, CLASSES) else {
            continue;
        };
        for name in root.enum_keys().flatten() {
            if !name.starts_with('.') || seen.iter().any(|ext| ext == &name) {
                continue;
            }
            let path = format!("{CLASSES}\\{name}\\ShellNew");
            let Some(key) = open_read(machine, &path) else {
                continue;
            };
            seen.push(name.clone());

            let disabled = has_value(&key, "LegacyDisable");
            let template = read_string(&key, "FileName")
                .or_else(|| read_string(&key, "Command"))
                .or_else(|| {
                    if has_value(&key, "NullFile") {
                        Some("空文件".to_string())
                    } else {
                        None
                    }
                });
            let mut note = None;
            if let Some(sub) = read_string(&key, "MenuText") {
                note = Some(format!("菜单显示名：{sub}"));
            }

            let ext = name.to_ascii_lowercase();
            items.push(MenuEntry {
                id: format!("New::{}::{}", if machine { "m" } else { "u" }, name),
                scope: Scope::New,
                layer: Layer::Section {
                    title: "新建模板".to_string(),
                    hint: "HKCR\\<ext>\\ShellNew".to_string(),
                },
                name: friendly_ext(&ext),
                kind: if machine {
                    Source::System
                } else {
                    Source::User
                },
                enabled: !disabled,
                locked: false,
                command: template,
                icon: None,
                location: Location::Registry { machine, path },
                raw_verb: None,
                related: Vec::new(),
                extended: false,
                submenu: false,
                note,
            });
        }
    }

    items.sort_by(|left, right| left.name.cmp(&right.name));
    items
}

/// 扫描 Windows 11 一级菜单：打包应用在 PackagedCom 里登记的 CLSID。
pub fn scan_win11_menu() -> Vec<MenuEntry> {
    let mut items = Vec::new();
    let root_path = "Software\\Classes\\PackagedCom\\Package";
    let Some(root) = open_read(true, root_path) else {
        return items;
    };

    for package in root.enum_keys().flatten() {
        let package_path = format!("{root_path}\\{package}");
        let Some(classes) = open_read(true, &format!("{package_path}\\Class")) else {
            continue;
        };
        let label = package.split('_').next().unwrap_or(&package).to_string();

        for clsid in classes.enum_keys().flatten() {
            let path = format!("{package_path}\\\\Class\\{clsid}");
            let Some(key) = open_read(true, &path) else {
                continue;
            };
            let display = read_string(&key, "DisplayName").unwrap_or_else(|| label.clone());
            let server = read_string(&key, "DllPath")
                .or_else(|| read_string(&key, "ServerName"))
                .or_else(|| read_string(&key, "ModulePath"));

            let id = format!("Win11::{package}::{clsid}");
            items.push(MenuEntry {
                id: id.clone(),
                scope: Scope::Win11,
                layer: Layer::Section {
                    title: "打包应用菜单".to_string(),
                    hint: format!("HKLM\\{root_path}\\<Package>\\Class\\<CLSID>"),
                },
                name: display,
                kind: Source::Packaged,
                enabled: !tree_backed_up(&id),
                locked: false,
                command: server,
                icon: None,
                location: Location::Registry {
                    machine: true,
                    path,
                },
                raw_verb: Some(clsid),
                related: Vec::new(),
                extended: false,
                submenu: false,
                note: Some(format!("所属包：{package}")),
            });
        }
    }

    for entry in tree_backed_up_entries() {
        if !items.iter().any(|item| item.id == entry.id) {
            items.push(entry);
        }
    }

    items.sort_by(|left, right| left.name.cmp(&right.name));
    items
}

/// 汇总所有扩展名的打开方式，不合并同名程序，每条保留自己的格式与路径。
pub fn scan_openwith_all() -> Vec<MenuEntry> {
    let index = OpenWithIndex::load();
    let mut items = Vec::new();
    for variant in scan_variants() {
        items.extend(scan_openwith_indexed(&dotted_ext(&variant.ext), &index));
    }
    items.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.layer.title().cmp(&right.layer.title()))
    });
    items
}

fn open_with_list_path(ext_dotted: &str) -> Vec<(String, String)> {
    let path = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext_dotted}\\OpenWithList"
    );
    let Some(key) = open_read(false, &path) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for name in key.enum_values().flatten().map(|(name, _)| name) {
        if name.eq_ignore_ascii_case("MRUList") {
            continue;
        }
        if let Some(value) = read_string(&key, &name) {
            entries.push((name, value));
        }
    }
    entries
}

// 传统策略停用时每处登记各存一条记录，这里按条目 id 归并成一行，恢复时一并写回。
fn hidden_open_with_entries(ext_dotted: &str) -> Vec<MenuEntry> {
    let Some(root) = open_read(false, BACKUP_ROOT) else {
        return Vec::new();
    };
    let mut items: Vec<MenuEntry> = Vec::new();
    let mut owners: HashMap<String, usize> = HashMap::new();
    for name in root.enum_keys().flatten() {
        let Ok(key) = root.open_subkey_with_flags(&name, KEY_READ) else {
            continue;
        };
        let Some(id) = read_string(&key, "id") else {
            continue;
        };
        if !id.starts_with("OpenWith::")
            || !open_with_id_ext(&id).is_some_and(|value| value.eq_ignore_ascii_case(ext_dotted))
        {
            continue;
        }
        let Some(source) = read_string(&key, "path") else {
            continue;
        };
        let Some(value) = read_string(&key, "value") else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let (machine, path) = decode_source(&source);
        if let Some(&index) = owners.get(&id) {
            let source = (encode_source(machine, &path), value);
            if !items[index].related.contains(&source) {
                items[index].related.push(source);
            }
            continue;
        }
        let data = read_string(&key, "data").unwrap_or_default();
        owners.insert(id.clone(), items.len());
        items.push(MenuEntry {
            id,
            scope: Scope::OpenWith,
            layer: open_with_layer(ext_dotted, &path),
            name: read_string(&key, "name").unwrap_or_default(),
            kind: open_with_source(&path, &data),
            enabled: false,
            locked: false,
            icon: Some(data.clone()),
            command: Some(data),
            location: Location::Registry { machine, path },
            raw_verb: Some(value),
            related: Vec::new(),
            extended: false,
            submenu: false,
            note: Some("已被本程序隐藏，勾选即可恢复".to_string()),
        });
    }
    items
}

// OpenWithProgids 在用户类、系统类与 FileExts 三处登记，返回 ProgID 实际所在的键路径。
fn open_with_progids(ext_dotted: &str) -> Vec<(String, bool, String)> {
    let mut progids: Vec<(String, bool, String)> = Vec::new();
    let paths = [
        (false, format!("{CLASSES}\\{ext_dotted}\\OpenWithProgids")),
        (
            false,
            format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext_dotted}\\OpenWithProgids"
            ),
        ),
        (true, format!("{CLASSES}\\{ext_dotted}\\OpenWithProgids")),
    ];
    for (machine, path) in paths {
        let Some(key) = open_read(machine, &path) else {
            continue;
        };
        for name in key.enum_values().flatten().map(|(name, _)| name) {
            if name.is_empty() || progids.iter().any(|(existing, _, _)| existing == &name) {
                continue;
            }
            progids.push((name, machine, path.clone()));
        }
    }
    progids
}

struct ProgIdInfo {
    name: String,
    command: Option<String>,
    icon: Option<String>,
    exe: Option<String>,
    packaged: bool,
}

// 解析 ProgID 的显示名、启动命令与图标，打包应用的命令只有 DelegateExecute，改用包内可执行文件。
fn progid_info(progid: &str, preferred: bool) -> ProgIdInfo {
    for machine in [preferred, !preferred] {
        let Some(key) = open_read(machine, &format!("{CLASSES}\\{progid}")) else {
            continue;
        };
        let application = key.open_subkey_with_flags("Application", KEY_READ).ok();
        let packaged = progid.starts_with("AppX")
            || application
                .as_ref()
                .is_some_and(|app| has_value(app, "AppUserModelID"));
        let mut name = application
            .as_ref()
            .and_then(|app| read_string(app, "ApplicationName"));
        if name.is_none() {
            name = read_string(&key, "FriendlyTypeName").filter(|value| !value.starts_with('@'));
        }
        if name.is_none() {
            name = read_string(&key, "")
                .filter(|value| !value.starts_with('@') && !value.eq_ignore_ascii_case(progid));
        }
        let mut icon = None;
        let command_key = open_read(
            machine,
            &format!("{CLASSES}\\{progid}\\shell\\open\\command"),
        );
        let command = command_key
            .as_ref()
            .and_then(|key| read_string(key, ""))
            .or_else(|| {
                // 打包应用的 command 键只有 DelegateExecute，启动改走包内可执行文件
                if !command_key
                    .as_ref()
                    .is_some_and(|key| has_value(key, "DelegateExecute"))
                {
                    return None;
                }
                let open = key.open_subkey_with_flags("shell\\open", KEY_READ).ok()?;
                let relative = read_string(&open, "PackageRelativeExecutable")?;
                if let Some(package) = read_string(&open, "PackageId") {
                    let program_files = std::env::var("ProgramFiles")
                        .unwrap_or_else(|_| "C:\\Program Files".to_string());
                    let path = format!("{program_files}\\WindowsApps\\{package}\\{relative}");
                    if Path::new(&path).exists() {
                        icon = Some(path);
                    }
                }
                Some(relative)
            });
        let icon = icon.or_else(|| {
            open_read(machine, &format!("{CLASSES}\\{progid}\\DefaultIcon"))
                .and_then(|key| read_string(&key, ""))
        });
        let exe = command.as_deref().and_then(exe_from_command);
        return ProgIdInfo {
            name: name.unwrap_or_else(|| progid.to_string()),
            command,
            icon,
            exe,
            packaged,
        };
    }
    ProgIdInfo {
        name: progid.to_string(),
        command: None,
        icon: None,
        exe: None,
        packaged: false,
    }
}

fn openwith_entry(
    ext_dotted: &str,
    exe: &str,
    slot: &str,
    index: usize,
    layer: &Layer,
) -> MenuEntry {
    let path = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext_dotted}\\OpenWithList"
    );
    let name = [false, true]
        .into_iter()
        .find_map(|machine| {
            open_read(machine, &format!("{CLASSES}\\Applications\\{exe}"))
                .and_then(|key| read_string(&key, "FriendlyAppName"))
        })
        .unwrap_or_else(|| stem_of(exe));

    MenuEntry {
        id: format!("OpenWith::List::{ext_dotted}::{index}::{exe}"),
        scope: Scope::OpenWith,
        layer: layer.clone(),
        name,
        kind: source_for_exe(exe),
        enabled: true,
        locked: false,
        icon: Some(exe.to_string()),
        command: Some(exe.to_string()),
        location: Location::Registry {
            machine: false,
            path: path.clone(),
        },
        raw_verb: Some(slot.to_string()),
        related: Vec::new(),
        extended: false,
        submenu: false,
        note: Some("移除会先写入备份，勾选可恢复".to_string()),
    }
}

/// 自定义项：本程序在四个场景下登记的菜单项。
pub fn scan_custom() -> Vec<MenuEntry> {
    let mut items = Vec::new();
    for (scope_name, root) in [
        ("文件", "Software\\Classes\\*\\shell"),
        ("文件夹", "Software\\Classes\\Directory\\shell"),
        (
            "目录背景",
            "Software\\Classes\\Directory\\Background\\shell",
        ),
        ("桌面背景", "Software\\Classes\\DesktopBackground\\shell"),
    ] {
        let Some(parent) = open_read(false, root) else {
            continue;
        };
        for name in parent.enum_keys().flatten() {
            let path = format!("{root}\\{name}");
            let Some(key) = open_read(false, &path) else {
                continue;
            };
            if key
                .get_value::<String, _>("ContextMenuManagerCustom")
                .is_err()
            {
                continue;
            }
            let command = key
                .open_subkey_with_flags("command", KEY_READ)
                .ok()
                .and_then(|key| read_string(&key, ""));
            items.push(MenuEntry {
                id: format!("Custom::{scope_name}::{name}"),
                scope: Scope::Custom,
                layer: Layer::Section {
                    title: format!("自定义项 · {scope_name}"),
                    hint: format!("HKCU\\{root}"),
                },
                name: read_string(&key, "MUIVerb").unwrap_or_else(|| name.clone()),
                kind: Source::User,
                enabled: !has_value(&key, "LegacyDisable"),
                locked: false,
                icon: read_string(&key, "Icon").or_else(|| command.clone()),
                command,
                location: Location::Registry {
                    machine: false,
                    path,
                },
                raw_verb: Some(name),
                related: Vec::new(),
                extended: false,
                submenu: false,
                note: None,
            });
        }
    }
    items.sort_by(|left, right| left.name.cmp(&right.name));
    items
}

/// 在注册表编辑器中定位到指定键；文件对象用资源管理器打开所在目录。
pub fn reveal_location(location: &Location) -> Result<()> {
    match location {
        Location::Registry { machine, path } => {
            let hive = if *machine {
                "HKEY_LOCAL_MACHINE"
            } else {
                "HKEY_CURRENT_USER"
            };
            let prefix = regedit_root_name();
            let last_key = format!("{prefix}\\{hive}\\{path}");
            if let Ok(key) = hkcu()
                .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit")
            {
                let _ = key.0.set_value("LastKey", &last_key);
            }
            std::process::Command::new("regedit.exe")
                .spawn()
                .context("启动注册表编辑器失败")?;
            Ok(())
        }
        Location::File(path) => {
            let target = path.parent().unwrap_or(path);
            std::process::Command::new("explorer.exe")
                .arg(target)
                .spawn()
                .context("启动资源管理器失败")?;
            Ok(())
        }
    }
}

// 注册表编辑器根节点的显示名随系统语言变化，先读已有 LastKey 的前缀，取不到时按中文系统处理。
fn regedit_root_name() -> String {
    if let Some(key) = open_read(
        false,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit",
    ) {
        if let Some(last) = read_string(&key, "LastKey") {
            if let Some((prefix, _)) = last.split_once('\\') {
                if !prefix.is_empty() {
                    return prefix.to_string();
                }
            }
        }
    }
    "计算机".to_string()
}

/// 各场景的条目数，用于侧栏角标。
pub fn count_scope(scope: Scope) -> usize {
    match scope {
        Scope::New => scan_new_menu().len(),
        Scope::Win11 => scan_win11_menu().len(),
        Scope::OpenWith => 0,
        Scope::Custom => scan_custom().len(),
        Scope::SendTo => scan_shortcut_dir(sendto_dir(), Scope::SendTo).len(),
        Scope::WinX => scan_winx().len(),
        _ => scan_scope(scope, None).len(),
    }
}

const BACKUP_ROOT: &str = "Software\\ContextMenuManager\\Backups";
/// 一次场景备份的描述，用于列表展示与还原。
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: String,
    pub scope: String,
    pub label: String,
    pub created: String,
    pub entries: usize,
    pub file: String,
}

fn snapshot_scope_path(scope: Scope) -> Option<&'static str> {
    match scope {
        Scope::File => Some("Software\\Classes\\*\\shell"),
        Scope::Folder => Some("Software\\Classes\\Directory\\shell"),
        Scope::FolderBackground => Some("Software\\Classes\\Directory\\Background\\shell"),
        Scope::DesktopBackground => Some("Software\\Classes\\DesktopBackground\\shell"),
        Scope::Drive => Some("Software\\Classes\\Drive\\shell"),
        Scope::New => Some("Software\\Classes\\*\\ShellNew"),
        Scope::Win11 => Some("Software\\Classes\\PackagedCom"),
        _ => None,
    }
}

fn backup_key_name(id: &str) -> String {
    id.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

pub fn timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    // 不引入时间库，按本地偏移粗略换算成可读日期。
    let offset = 8 * 3600;
    let total = seconds + offset;
    let days = total / 86_400;
    let remain = total % 86_400;
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        remain / 3600,
        (remain % 3600) / 60
    )
}

// Howard Hinnant 的 civil_from_days，把 Unix 天数换成公历日期。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 快照目录：%APPDATA%\ContextMenuManager\snapshots
fn snapshot_dir() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|dir| dir.join("ContextMenuManager").join("snapshots"))
}

/// 把场景涉及的注册表内容导出成 JSON 文件，放在 APPDATA 下。
pub fn create_snapshot(scope: Scope, machine: bool, label: &str) -> Result<Snapshot> {
    let Some(path) = snapshot_scope_path(scope) else {
        anyhow::bail!("该场景暂不支持整树备份");
    };
    let source = open_read(machine, path).context("该场景在本机没有可备份的注册表内容")?;
    let dir = snapshot_dir().context("找不到 APPDATA 目录")?;
    std::fs::create_dir_all(&dir).context("创建快照目录失败")?;

    let created = timestamp();
    let id = format!("{}_{}", scope.label(), created.replace([':', ' ', '-'], ""));
    let tree = dump_tree(&source)?;
    let entries = count_children(&tree);

    let payload = serde_json::json!({
        "id": id,
        "scope": scope.label(),
        "label": label,
        "created": created,
        "machine": machine,
        "path": path,
        "entries": entries,
        "tree": tree,
    });
    let file = dir.join(format!("{}.json", backup_key_name(&id)));
    std::fs::write(&file, serde_json::to_vec_pretty(&payload)?).context("写入快照文件失败")?;

    Ok(Snapshot {
        id,
        scope: scope.label().to_string(),
        label: label.to_string(),
        created,
        entries,
        file: file.display().to_string(),
    })
}

// 递归把一个注册表子树读成 JSON，供快照文件保存。
fn dump_tree(key: &RegKey) -> Result<serde_json::Value> {
    let mut values = serde_json::Map::new();
    for (name, value) in key.enum_values().flatten() {
        let text = match value.vtype {
            REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ => value.to_string(),
            _ => value
                .bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        };
        values.insert(
            name,
            serde_json::json!({
                "type": format!("{:?}", value.vtype),
                "value": text,
            }),
        );
    }

    let mut children = serde_json::Map::new();
    for name in key.enum_keys().flatten() {
        if let Ok(child) = key.open_subkey_with_flags(&name, KEY_READ) {
            children.insert(name, dump_tree(&child)?);
        }
    }

    Ok(serde_json::json!({ "values": values, "children": children }))
}

fn count_children(tree: &serde_json::Value) -> usize {
    tree.get("children")
        .and_then(|value| value.as_object())
        .map(|children| children.len())
        .unwrap_or(0)
}

/// 列出快照目录里的文件，最新在前。
pub fn list_snapshots() -> Vec<Snapshot> {
    let Some(dir) = snapshot_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut snapshots = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        snapshots.push(Snapshot {
            id: value["id"].as_str().unwrap_or_default().to_string(),
            scope: value["scope"].as_str().unwrap_or_default().to_string(),
            label: value["label"].as_str().unwrap_or_default().to_string(),
            created: value["created"].as_str().unwrap_or_default().to_string(),
            entries: value["entries"].as_u64().unwrap_or(0) as usize,
            file: path.display().to_string(),
        });
    }
    snapshots.sort_by(|left, right| right.created.cmp(&left.created));
    snapshots
}

/// 从快照文件把内容写回注册表。
pub fn restore_snapshot(id: &str) -> Result<()> {
    let dir = snapshot_dir().context("找不到快照目录")?;
    let file = dir.join(format!("{}.json", backup_key_name(id)));
    let text = std::fs::read_to_string(&file).context("快照文件不存在")?;
    let value: serde_json::Value = serde_json::from_str(&text).context("快照文件格式错误")?;

    let path = value["path"].as_str().context("快照缺少目标路径")?;
    let machine = value["machine"].as_bool().unwrap_or(false);
    let tree = value.get("tree").context("快照缺少数据")?;

    let base = if machine { hklm() } else { hkcu() };
    let target = base.create_subkey(path)?.0;
    write_tree(&target, tree)?;
    Ok(())
}

fn write_tree(key: &RegKey, tree: &serde_json::Value) -> Result<()> {
    if let Some(values) = tree.get("values").and_then(|value| value.as_object()) {
        for (name, item) in values {
            let text = item["value"].as_str().unwrap_or_default();
            let kind = item["type"].as_str().unwrap_or("REG_SZ");
            match kind {
                "REG_DWORD" => {
                    if let Ok(number) = text.parse::<u32>() {
                        key.set_value(name, &number)?;
                    }
                }
                "REG_QWORD" => {
                    if let Ok(number) = text.parse::<u64>() {
                        key.set_value(name, &number)?;
                    }
                }
                "REG_EXPAND_SZ" => key.set_value(name, &text)?,
                "REG_BINARY" => {
                    let bytes: Vec<u8> = text
                        .as_bytes()
                        .chunks(2)
                        .filter_map(|pair| {
                            std::str::from_utf8(pair)
                                .ok()
                                .and_then(|chunk| u8::from_str_radix(chunk, 16).ok())
                        })
                        .collect();
                    key.set_raw_value(
                        name,
                        &winreg::RegValue {
                            bytes: bytes.into(),
                            vtype: REG_BINARY,
                        },
                    )?;
                }
                _ => key.set_value(name, &text)?,
            }
        }
    }

    if let Some(children) = tree.get("children").and_then(|value| value.as_object()) {
        for (name, child) in children {
            let sub = key.create_subkey(name)?.0;
            write_tree(&sub, child)?;
        }
    }
    Ok(())
}

pub fn delete_snapshot(id: &str) -> Result<()> {
    let dir = snapshot_dir().context("找不到快照目录")?;
    let file = dir.join(format!("{}.json", backup_key_name(id)));
    if file.exists() {
        std::fs::remove_file(&file).context("删除快照文件失败")?;
    }
    Ok(())
}

fn encode_source(machine: bool, path: &str) -> String {
    if machine {
        format!("HKLM|{path}")
    } else {
        path.to_string()
    }
}

fn decode_source(source: &str) -> (bool, String) {
    match source.strip_prefix("HKLM|") {
        Some(path) => (true, path.to_string()),
        None => (false, source.to_string()),
    }
}

fn backup_name(id: &str, index: usize) -> String {
    let base = backup_key_name(id);
    if index == 0 {
        base
    } else {
        format!("{base}_{index}")
    }
}

fn find_backup(path: &str, value: &str) -> Option<String> {
    let root = open_read(false, BACKUP_ROOT)?;
    for name in root.enum_keys().flatten() {
        let key = root.open_subkey_with_flags(&name, KEY_READ).ok()?;
        let stored_path = read_string(&key, "path")?;
        let stored_value = read_string(&key, "value")?;
        if stored_path == path && stored_value == value {
            return Some(name);
        }
    }
    None
}

fn set_open_with_enabled(entry: &MenuEntry, enabled: bool, strategy: Strategy) -> Result<()> {
    if strategy == Strategy::Backup {
        return set_open_with_enabled_backup(entry, enabled);
    }
    let Location::Registry { path, .. } = &entry.location else {
        anyhow::bail!("打开方式条目必须登记在注册表");
    };
    let value = entry.raw_verb.clone().context("打开方式条目缺少值名")?;
    let machine = matches!(&entry.location, Location::Registry { machine: true, .. });
    let mut sources: Vec<(String, String)> = vec![(encode_source(machine, path), value)];
    sources.extend(entry.related.iter().cloned());

    if enabled {
        for (source, source_value) in &sources {
            let Some(name) = find_backup(source, source_value) else {
                continue;
            };
            let (source_machine, source_path) = decode_source(source);
            let backup_path = format!("{BACKUP_ROOT}\\{name}");
            let backup = open_read(false, &backup_path).context("读取备份失败")?;
            let data = read_string(&backup, "data").unwrap_or_default();
            open_write(source_machine, &source_path)?
                .set_value(source_value, &data)
                .context("恢复候补程序失败")?;
            let _ = hkcu().delete_subkey_all(backup_path);
        }
        return Ok(());
    }

    let mut changed = 0usize;
    let mut failed = 0usize;
    let mut needs_admin = false;
    let mut denied = false;
    for (index, (source, source_value)) in sources.iter().enumerate() {
        let (source_machine, source_path) = decode_source(source);
        let Ok(target) = open_write(source_machine, &source_path) else {
            failed += 1;
            needs_admin |= source_machine;
            continue;
        };
        let data = read_string(&target, source_value).unwrap_or_default();
        if let Err(err) = target.delete_value(source_value) {
            // 值已不存在与被拒绝写入是两种情况，后者多来自安全软件的注册表防护
            denied |= err.kind() == std::io::ErrorKind::PermissionDenied;
            failed += 1;
            needs_admin |= source_machine;
            continue;
        }
        changed += 1;
        let backup_path = format!("{BACKUP_ROOT}\\{}", backup_name(&entry.id, index));
        let backup = hkcu()
            .create_subkey(&backup_path)
            .context("写入备份失败")?
            .0;
        backup.set_value("path", source)?;
        backup.set_value("value", source_value)?;
        backup.set_value("data", &data)?;
        backup.set_value("id", &entry.id)?;
        backup.set_value("name", &entry.name)?;
    }

    if changed == 0 {
        if needs_admin {
            anyhow::bail!("条目登记在 HKLM，需要以管理员身份运行才能改写");
        }
        if denied {
            anyhow::bail!("删除登记值被拒绝，未能移除");
        }
        anyhow::bail!("没有可改写的登记位置，可能已被移除或受系统保护");
    }
    if failed > 0 {
        let reason = if needs_admin {
            "需要管理员权限"
        } else if denied {
            "删除登记值被拒绝"
        } else {
            "没有写入权限"
        };
        anyhow::bail!(
            "已移除 {changed} 处登记，另有 {failed} 处{reason}，该程序仍会出现在打开方式中"
        );
    }
    Ok(())
}

fn set_tree_enabled(entry: &MenuEntry, enabled: bool, strategy: Strategy) -> Result<()> {
    let Location::Registry { machine, path } = &entry.location else {
        anyhow::bail!("该条目不在注册表中");
    };
    if enabled {
        restore_tree(*machine, path, &entry.id, strategy)?;
        return Ok(());
    }

    match strategy {
        Strategy::Traditional => backup_tree(*machine, path, &entry.id, &entry.name)?,
        Strategy::Backup => {
            let tree = dump_registry_tree(*machine, path)?;
            crate::backup::record(crate::backup::BackupEntry {
                id: entry.id.clone(),
                scope: entry.scope.label().to_string(),
                name: entry.name.clone(),
                disabled_at: timestamp(),
                hive: if *machine {
                    "HKLM".into()
                } else {
                    "HKCU".into()
                },
                path: path.clone(),
                value_name: None,
                payload: crate::backup::Payload::RegistryKey { tree },
            })?;
        }
    }

    delete_registry_key(*machine, path)?;
    Ok(())
}

// 备份策略下的打开方式启停：原值写进 JSON，恢复时从 JSON 写回。
fn set_open_with_enabled_backup(entry: &MenuEntry, enabled: bool) -> Result<()> {
    let Location::Registry { machine, path } = &entry.location else {
        anyhow::bail!("打开方式条目必须登记在注册表");
    };
    let value = entry.raw_verb.clone().context("打开方式条目缺少值名")?;

    if enabled {
        let Some(record) = crate::backup::take(&entry.id) else {
            anyhow::bail!("备份文件里没有这条记录");
        };
        let crate::backup::Payload::RegistryValue { value_type, data } = record.payload else {
            anyhow::bail!("备份记录的数据类型不匹配");
        };
        write_registry_value(*machine, path, &value, &value_type, &data)?;
        return restore_related_values(&entry.id);
    }

    let primary = read_registry_value(*machine, path, &value).context("读取候补程序的值失败")?;
    // 各处登记逐一处理：无写入权限的位置不应让其余位置一起失败
    let mut changed = 0usize;
    let mut failed: Vec<RemoveFailure> = Vec::new();
    let mut related_index = 0usize;
    let primary_failure = remove_open_with_value(*machine, path, &value);
    let primary_removed = primary_failure.is_none();
    if let Some(failure) = primary_failure {
        failed.push(failure);
    }
    for (source, related_value) in &entry.related {
        let (machine, path) = decode_source(source);
        let Some((value_type, data)) = read_registry_value(machine, &path, related_value) else {
            continue;
        };
        if let Some(failure) = remove_open_with_value(machine, &path, related_value) {
            failed.push(failure);
            continue;
        }
        record_open_with_value(
            entry,
            related_backup_id(&entry.id, related_index),
            machine,
            &path,
            related_value,
            &value_type,
            &data,
        )?;
        related_index += 1;
        changed += 1;
    }
    if primary_removed {
        changed += 1;
    }
    // 主登记未能删除时只要关联登记已移除，也要保留主记录，关联登记才有恢复入口
    if primary_removed || changed > 0 {
        let (value_type, data) = primary;
        record_open_with_value(
            entry,
            entry.id.clone(),
            *machine,
            path,
            &value,
            &value_type,
            &data,
        )?;
    }
    if failed.is_empty() {
        return Ok(());
    }
    Err(anyhow::anyhow!(open_with_failure(
        &entry.name,
        changed,
        &failed
    )))
}

// 登记位置改写失败的原因：键无法以写权限打开，或删除值被拒绝。
#[derive(Clone, Copy)]
enum RemoveFailure {
    Open(bool),
    Delete(bool),
}

// 删除一处登记的值，失败时区分是打不开写权限还是删除被拒绝。
fn remove_open_with_value(machine: bool, path: &str, value: &str) -> Option<RemoveFailure> {
    let key = match open_write(machine, path) {
        Ok(key) => key,
        Err(_) => return Some(RemoveFailure::Open(machine)),
    };
    key.delete_value(value)
        .err()
        .map(|_| RemoveFailure::Delete(machine))
}

// 汇总打开方式的改写结果：全部失败时说明原因，部分失败时提醒该程序仍会出现在打开方式中。
fn open_with_failure(name: &str, changed: usize, failed: &[RemoveFailure]) -> String {
    let mut reasons: Vec<&str> = Vec::new();
    if failed.iter().any(|failure| {
        matches!(
            failure,
            RemoveFailure::Open(true) | RemoveFailure::Delete(true)
        )
    }) {
        reasons.push("登记在 HKLM，需要以管理员身份运行才能改写");
    }
    if failed
        .iter()
        .any(|failure| matches!(failure, RemoveFailure::Open(false)))
    {
        reasons.push("登记位置的写权限被拒绝");
    }
    if failed
        .iter()
        .any(|failure| matches!(failure, RemoveFailure::Delete(false)))
    {
        reasons.push("删除登记值被拒绝");
    }
    let reason = reasons.join("，");
    if changed == 0 {
        return format!("未能移除「{name}」的登记：{reason}");
    }
    format!(
        "已移除 {changed} 处登记，另有 {} 处{reason}，「{name}」仍会出现在打开方式中",
        failed.len()
    )
}

// 打开方式条目的关联登记以主记录 id 加序号存入备份文件，随主记录一起恢复。
fn related_backup_id(id: &str, index: usize) -> String {
    format!("{id}::related::{index}")
}

fn record_open_with_value(
    entry: &MenuEntry,
    id: String,
    machine: bool,
    path: &str,
    value: &str,
    value_type: &str,
    data: &str,
) -> Result<()> {
    crate::backup::record(crate::backup::BackupEntry {
        id,
        scope: entry.scope.label().to_string(),
        name: entry.name.clone(),
        disabled_at: timestamp(),
        hive: if machine {
            "HKLM".into()
        } else {
            "HKCU".into()
        },
        path: path.to_string(),
        value_name: Some(value.to_string()),
        payload: crate::backup::Payload::RegistryValue {
            value_type: value_type.to_string(),
            data: data.to_string(),
        },
    })
}

fn restore_related_values(id: &str) -> Result<()> {
    let mut index = 0;
    while let Some(record) = crate::backup::take(&related_backup_id(id, index)) {
        let crate::backup::Payload::RegistryValue { value_type, data } = record.payload else {
            anyhow::bail!("备份记录的数据类型不匹配");
        };
        let name = record.value_name.context("备份记录缺少值名")?;
        write_registry_value(
            record.hive.eq_ignore_ascii_case("HKLM"),
            &record.path,
            &name,
            &value_type,
            &data,
        )?;
        index += 1;
    }
    Ok(())
}

// 只凭备份记录恢复，不依赖当前扫描结果。
pub fn restore_backup_entry(id: &str) -> Result<()> {
    let record = crate::backup::take(id).context("备份文件里没有这条记录")?;
    let machine = record.hive.eq_ignore_ascii_case("HKLM");
    let result = match record.payload {
        crate::backup::Payload::RegistryKey { tree } => {
            write_registry_tree(machine, &record.path, &tree)
        }
        crate::backup::Payload::RegistryValue { value_type, data } => {
            let name = record.value_name.context("备份记录缺少值名")?;
            write_registry_value(machine, &record.path, &name, &value_type, &data)
        }
        crate::backup::Payload::File { path } => {
            if let Some(stored) = backup_file_location(&record.id) {
                if stored.exists() {
                    return std::fs::rename(&stored, &path).context("恢复文件失败");
                }
            }
            std::fs::rename(format!("{path}.disabled"), &path).context("恢复文件失败")
        }
    };
    restore_related_values(id)?;
    result
}

fn backup_file_location(id: &str) -> Option<PathBuf> {
    dirs::config_dir().map(|dir| {
        dir.join("ContextMenuManager")
            .join("files")
            .join(backup_key_name(id))
    })
}

// 备份策略下的停用：把原始数据导出到 backups.json，再从原位置删除。
fn disable_with_backup(entry: &MenuEntry) -> Result<()> {
    if entry.scope == Scope::OpenWith {
        return set_open_with_enabled_backup(entry, false);
    }

    match &entry.location {
        Location::Registry { machine, path } => {
            let tree = dump_registry_tree(*machine, path)?;
            crate::backup::record(crate::backup::BackupEntry {
                id: entry.id.clone(),
                scope: entry.scope.label().to_string(),
                name: entry.name.clone(),
                disabled_at: timestamp(),
                hive: if *machine {
                    "HKLM".into()
                } else {
                    "HKCU".into()
                },
                path: path.clone(),
                value_name: None,
                payload: crate::backup::Payload::RegistryKey { tree },
            })?;
            delete_registry_key(*machine, path)
        }
        Location::File(path) => {
            let stored = backup_file_location(&entry.id).context("找不到 APPDATA 目录")?;
            if let Some(parent) = stored.parent() {
                std::fs::create_dir_all(parent).context("创建备份目录失败")?;
            }
            std::fs::rename(path, &stored).context("移动文件到备份目录失败")?;
            crate::backup::record(crate::backup::BackupEntry {
                id: entry.id.clone(),
                scope: entry.scope.label().to_string(),
                name: entry.name.clone(),
                disabled_at: timestamp(),
                hive: "FILE".into(),
                path: path.display().to_string(),
                value_name: None,
                payload: crate::backup::Payload::File {
                    path: path.display().to_string(),
                },
            })
        }
    }
}

/// 启用或禁用一条菜单项，只做可逆的登记改动。
pub fn set_enabled(entry: &MenuEntry, enabled: bool, strategy: Strategy) -> Result<()> {
    // 打开方式的登记可能位于当前账户不可写的位置，改写期间临时取得所有权
    if entry.scope == Scope::OpenWith && needs_ownership(entry) {
        return with_key_access(entry, || set_enabled_inner(entry, enabled, strategy));
    }
    set_enabled_inner(entry, enabled, strategy)
}

fn set_enabled_inner(entry: &MenuEntry, enabled: bool, strategy: Strategy) -> Result<()> {
    if enabled && crate::backup::find(&entry.id).is_some() {
        return restore_backup_entry(&entry.id);
    }
    // 没有备份记录（比如用传统方式停用的），启用时一律退回传统逻辑。
    let strategy = if enabled {
        Strategy::Traditional
    } else {
        strategy
    };
    if strategy == Strategy::Backup {
        return disable_with_backup(entry);
    }
    if entry.scope == Scope::OpenWith {
        return set_open_with_enabled(entry, enabled, strategy);
    }
    if entry.scope == Scope::Win11 {
        return set_tree_enabled(entry, enabled, strategy);
    }
    match &entry.location {
        Location::Registry { machine, path } => {
            let key = open_write(*machine, path)?;
            if enabled {
                match key.delete_value("LegacyDisable") {
                    Ok(()) => Ok(()),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(err) => Err(err).context("移除 LegacyDisable 失败"),
                }
            } else {
                key.set_value("LegacyDisable", &"")
                    .context("写入 LegacyDisable 失败")
            }
        }
        Location::File(path) => {
            let display = path.display().to_string();
            if enabled {
                let target = display.trim_end_matches(".disabled").to_string();
                std::fs::rename(path, &target).context("恢复快捷方式失败")?;
            } else {
                std::fs::rename(path, format!("{display}.disabled")).context("停用快捷方式失败")?;
            }
            Ok(())
        }
    }
}
