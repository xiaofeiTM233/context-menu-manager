// src/registry.rs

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
            command,
            location: Location::Registry {
                machine,
                path: child_path,
            },
            raw_verb: Some(name.clone()),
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
            command: dll,
            location: Location::Registry {
                machine,
                path: format!("{path}\\{name}"),
            },
            raw_verb: Some(name.clone()),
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
        Scope::SendTo => items.extend(scan_shortcut_dir(sendto_dir(), scope)),
        Scope::WinX => items.extend(scan_winx()),
        Scope::New | Scope::OpenWith | Scope::Win11 | Scope::Custom => {}
    }

    items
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
            command: Some(path.display().to_string()),
            location: Location::File(path),
            raw_verb: None,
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
                command: Some(path.display().to_string()),
                location: Location::File(path),
                raw_verb: None,
                extended: false,
                submenu: false,
                note: None,
            });
        }
    }
    items
}

/// 各场景的条目数，用于侧栏角标。
pub fn count_scope(scope: Scope) -> usize {
    match scope {
        Scope::New | Scope::OpenWith | Scope::Win11 | Scope::Custom => 0,
        Scope::SendTo => scan_shortcut_dir(sendto_dir(), Scope::SendTo).len(),
        Scope::WinX => scan_winx().len(),
        _ => scan_scope(scope, None).len(),
    }
}

/// 启用或禁用一条菜单项，只做可逆的登记改动。
pub fn set_enabled(entry: &MenuEntry, enabled: bool) -> Result<()> {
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
