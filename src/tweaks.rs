// src/tweaks.rs

use anyhow::{Context as _, Result};
use winreg::RegKey;
use winreg::enums::*;

const CLASSES: &str = "Software\\Classes";

fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

fn open(path: &str) -> Option<RegKey> {
    hkcu().open_subkey_with_flags(path, KEY_READ).ok()
}

fn write(path: &str) -> Result<RegKey> {
    hkcu()
        .create_subkey(path)
        .map(|(key, _)| key)
        .with_context(|| format!("无法写入 {path}"))
}

fn delete_key(path: &str) -> Result<()> {
    let Some((parent, leaf)) = path.rsplit_once('\\') else {
        anyhow::bail!("路径不完整");
    };
    let base = hkcu()
        .open_subkey_with_flags(parent, KEY_ALL_ACCESS)
        .context("打开父键失败")?;
    match base.delete_subkey_all(leaf) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).context("删除注册表键失败"),
    }
}

/// 一条增强项：本质上是在某个场景下新增一个菜单项。
pub struct Enhancement {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    /// 完整注册表路径（HKCU 下）。
    pub path: &'static str,
    pub verb: &'static str,
    pub command: &'static str,
}

impl Enhancement {
    pub fn enabled(&self) -> bool {
        open(self.path).is_some()
    }
}

/// 增强项：由本程序登记、可随时移除的实用菜单项。
pub const ENHANCEMENTS: [Enhancement; 4] = [
    Enhancement {
        id: "take-ownership",
        name: "取得所有权",
        desc: "在所有文件与文件夹上增加「取得所有权」，以管理员身份接管访问权限",
        path: "Software\\Classes\\*\\shell\\ContextMenuManagerTakeOwnership",
        verb: "取得所有权",
        command: "cmd.exe /c takeown /f \"%1\" /r /d y && icacls \"%1\" /grant administrators:F /t",
    },
    Enhancement {
        id: "open-terminal",
        name: "在此处打开终端",
        desc: "在文件夹与目录背景的右键菜单中直接打开 Windows Terminal",
        path: "Software\\Classes\\Directory\\Background\\shell\\ContextMenuManagerTerminal",
        verb: "在此处打开终端",
        command: "wt.exe -d \"%V\"",
    },
    Enhancement {
        id: "open-vscode",
        name: "用 VS Code 打开",
        desc: "在目录背景右键菜单中用 VS Code 打开当前文件夹",
        path: "Software\\Classes\\Directory\\Background\\shell\\ContextMenuManagerCode",
        verb: "用 VS Code 打开",
        command: "code.exe \"%V\"",
    },
    Enhancement {
        id: "copy-path",
        name: "复制完整路径",
        desc: "在文件与文件夹右键菜单中增加复制完整路径，避免按住 Shift 才能看到",
        path: "Software\\Classes\\*\\shell\\ContextMenuManagerCopyPath",
        verb: "复制完整路径",
        command: "cmd.exe /c echo \"%1\"| clip",
    },
];

pub fn set_enhancement(item: &Enhancement, enabled: bool) -> Result<()> {
    if !enabled {
        return delete_key(item.path);
    }
    let key = write(item.path)?;
    key.set_value("MUIVerb", &item.verb)?;
    key.set_value("Icon", &"imageres.dll,-5302")?;
    let command = key.create_subkey("command")?.0;
    command.set_value("", &item.command)?;
    Ok(())
}

/// 一条规则：直接改某个注册表值。
pub struct Rule {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub path: &'static str,
    pub value: &'static str,
    /// 打开时写入的值；None 表示删除该值回到系统默认。
    pub on: Option<&'static str>,
    pub on_label: &'static str,
    pub off_label: &'static str,
}

impl Rule {
    pub fn current(&self) -> String {
        open(self.path)
            .and_then(|key| key.get_value::<String, _>(self.value).ok())
            .unwrap_or_default()
    }

    pub fn enabled(&self) -> bool {
        match self.on {
            Some(expected) => self.current() == expected,
            None => !self.current().is_empty(),
        }
    }
}

/// 细粒度规则，都是系统本来就支持、可随时恢复默认的注册表值。
pub const RULES: [Rule; 3] = [
    Rule {
        id: "menu-delay",
        name: "菜单弹出延迟",
        desc: "把右键菜单的展开延迟从系统默认的 400 毫秒改为即时响应",
        path: "Control Panel\\Desktop",
        value: "MenuShowDelay",
        on: Some("0"),
        on_label: "即时",
        off_label: "默认 400ms",
    },
    Rule {
        id: "pin-to-quick-access",
        name: "文件夹右键「固定到快速访问」",
        desc: "在文件夹右键菜单中显示「固定到快速访问」",
        path: "Software\\Classes\\Folder\\shell\\pintohome",
        value: "LegacyDisable",
        on: None,
        on_label: "显示",
        off_label: "隐藏",
    },
    Rule {
        id: "extended-menu",
        name: "始终显示完整菜单",
        desc: "按住 Shift 才出现的扩展项改为始终显示",
        path: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
        value: "ExtendedUIHoverTime",
        on: Some("0"),
        on_label: "始终显示",
        off_label: "按需显示",
    },
];

pub fn set_rule(rule: &Rule, enabled: bool) -> Result<()> {
    let key = write(rule.path)?;
    match (enabled, rule.on) {
        (true, Some(value)) => key.set_value(rule.value, &value).context("写入规则失败"),
        // 「固定到快速访问」这类规则是删除 LegacyDisable 来恢复显示。
        (true, None) => match key.delete_value(rule.value) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err).context("移除规则值失败"),
        },
        (false, Some(_)) => match key.delete_value(rule.value) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err).context("移除规则值失败"),
        },
        (false, None) => key.set_value(rule.value, &"").context("写入规则失败"),
    }
}

/// 自定义菜单项：由用户在「添加菜单项」里登记。
pub struct CustomItem {
    pub name: String,
    pub command: String,
    pub scope: String,
}

pub fn custom_root(scope: &str) -> &'static str {
    match scope {
        "文件夹" => "Software\\Classes\\Directory\\shell",
        "目录背景" => "Software\\Classes\\Directory\\Background\\shell",
        "桌面背景" => "Software\\Classes\\DesktopBackground\\shell",
        _ => "Software\\Classes\\*\\shell",
    }
}

const MARKER: &str = "ContextMenuManagerCustom";

pub fn add_custom(item: &CustomItem) -> Result<()> {
    let root = custom_root(&item.scope);
    let key = write(&format!("{root}\\{}", item.name))?;
    key.set_value("MUIVerb", &item.name)?;
    key.set_value(MARKER, &"1")?;
    let command = key.create_subkey("command")?.0;
    command.set_value("", &item.command)?;
    Ok(())
}

/// 列出本程序登记的自定义项，返回（场景, 名称）。
pub fn list_custom() -> Vec<(String, String)> {
    let mut items = Vec::new();
    for scope in ["文件", "文件夹", "目录背景", "桌面背景"] {
        let root = custom_root(scope);
        let Some(parent) = open(root) else {
            continue;
        };
        for name in parent.enum_keys().flatten() {
            let Ok(key) = parent.open_subkey_with_flags(&name, KEY_READ) else {
                continue;
            };
            if key.get_value::<String, _>(MARKER).is_ok() {
                items.push((scope.to_string(), name));
            }
        }
    }
    items
}

pub fn remove_custom(scope: &str, name: &str) -> Result<()> {
    delete_key(&format!("{}\\{}", custom_root(scope), name))
}

/// 兼容旧接口：给外部展示用的路径前缀。
pub const CLASSES_PREFIX: &str = CLASSES;
