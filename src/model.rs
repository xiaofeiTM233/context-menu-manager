// src/model.rs

/// 右键菜单的触发场景，与资源管理器实际注册位置一一对应。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    File,
    Folder,
    FolderBackground,
    DesktopBackground,
    Drive,
    New,
    SendTo,
    OpenWith,
    WinX,
    Win11,
    Custom,
}

impl Scope {
    pub const MENU: [Scope; 11] = [
        Scope::File,
        Scope::Folder,
        Scope::FolderBackground,
        Scope::DesktopBackground,
        Scope::Drive,
        Scope::New,
        Scope::SendTo,
        Scope::OpenWith,
        Scope::WinX,
        Scope::Win11,
        Scope::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Scope::File => "文件",
            Scope::Folder => "文件夹",
            Scope::FolderBackground => "目录背景",
            Scope::DesktopBackground => "桌面背景",
            Scope::Drive => "驱动器",
            Scope::New => "新建",
            Scope::SendTo => "发送到",
            Scope::OpenWith => "打开方式",
            Scope::WinX => "WinX 菜单",
            Scope::Win11 => "Win11 新菜单",
            Scope::Custom => "自定义项",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Scope::File => "管理右键点击任意文件时出现的菜单项",
            Scope::Folder => "管理右键点击文件夹时出现的菜单项",
            Scope::FolderBackground => "管理在文件夹空白处右键出现的菜单项",
            Scope::DesktopBackground => "管理桌面空白处右键出现的菜单项",
            Scope::Drive => "管理右键点击磁盘驱动器时出现的菜单项",
            Scope::New => "管理「新建」子菜单中列出的文件类型",
            Scope::SendTo => "管理「发送到」子菜单里的目标程序",
            Scope::OpenWith => "管理「打开方式」列表中登记的程序",
            Scope::WinX => "管理 Win+X 与桌面右键的高级用户菜单",
            Scope::Win11 => "管理 Windows 11 一级精简菜单中的注册项",
            Scope::Custom => "由本程序自行登记、可随时移除的菜单项",
        }
    }

    /// 文件与打开方式按扩展名分别注册，需要格式选择器。
    pub fn has_types(self) -> bool {
        matches!(self, Scope::File | Scope::OpenWith)
    }

    pub fn root_path(self) -> &'static str {
        match self {
            Scope::File => "HKCU\\Software\\Classes\\*\\shell",
            Scope::Folder => "HKCR\\Directory\\shell",
            Scope::FolderBackground => "HKCR\\Directory\\Background\\shell",
            Scope::DesktopBackground => "HKCR\\DesktopBackground\\shell",
            Scope::Drive => "HKCR\\Drive\\shell",
            Scope::New => "HKCR\\.<ext>\\ShellNew",
            Scope::SendTo => "%APPDATA%\\Microsoft\\Windows\\SendTo",
            Scope::OpenWith => "HKCR\\.<ext>\\OpenWithList",
            Scope::WinX => "%LOCALAPPDATA%\\Microsoft\\Windows\\WinX",
            Scope::Win11 => "HKCR\\PackagedCom\\Catalog",
            Scope::Custom => "HKCU\\Software\\Classes\\*\\shell",
        }
    }

    /// 尚未接入真实数据源的场景给出明确说明，不留空白页。
    pub fn pending_note(self) -> Option<&'static str> {
        match self {
            Scope::New => Some("「新建」子菜单需要按 ShellNew 模板逐个登记，本版本暂未扫描"),
            Scope::OpenWith => None,
            Scope::Win11 => {
                Some("Windows 11 精简菜单由打包应用注册，需要读取 PackagedCom 目录，本版本暂未扫描")
            }
            Scope::Custom => Some("自定义项需要先在「添加菜单项」里登记，当前为空"),
            _ => None,
        }
    }
}

/// 菜单项来源，决定列表中的来源标签与配色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    System,
    ThirdParty,
    User,
    #[allow(dead_code)]
    Packaged,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::System => "系统",
            Source::ThirdParty => "第三方",
            Source::User => "用户",
            Source::Packaged => "打包应用",
        }
    }
}

/// 文件视图下菜单项的注册层级，决定分组。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Global,
    Perceived(String),
    Format(String),
    /// 自带标题与注册表提示的分组，用于打开方式这类不规则登记位置。
    Section {
        title: String,
        hint: String,
    },
}

impl Layer {
    pub fn title(&self) -> String {
        match self {
            Layer::Global => "全局 (*)".to_string(),
            Layer::Perceived(p) => format!("感知类型 · {p}"),
            Layer::Format(p) => format!("该格式 · {p}"),
            Layer::Section { title, .. } => title.clone(),
        }
    }

    pub fn registry_hint(&self) -> String {
        match self {
            Layer::Global => "HKCU\\Software\\Classes\\*\\shell".to_string(),
            Layer::Perceived(p) => {
                format!("HKCU\\Software\\Classes\\SystemFileAssociations\\{p}\\shell")
            }
            Layer::Format(p) => format!("HKCU\\Software\\Classes\\{p}\\shell"),
            Layer::Section { hint, .. } => hint.clone(),
        }
    }
}

/// 可写回的登记位置：注册表键或文件系统对象（发送到 / WinX 是快捷方式目录）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Registry { machine: bool, path: String },
    File(std::path::PathBuf),
}

impl Location {
    pub fn display(&self) -> String {
        match self {
            Location::Registry { machine, path } => {
                let hive = if *machine { "HKLM" } else { "HKCU" };
                format!("{hive}\\{path}")
            }
            Location::File(path) => path.display().to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub id: String,
    #[allow(dead_code)]
    pub scope: Scope,
    pub layer: Layer,
    pub name: String,
    pub kind: Source,
    pub enabled: bool,
    /// 系统保护项或只读来源（COM 处理程序）不允许改写。
    pub locked: bool,
    pub command: Option<String>,
    /// 图标来源：注册表 Icon 值或可执行文件路径。
    pub icon: Option<String>,
    pub location: Location,
    #[allow(dead_code)]
    pub raw_verb: Option<String>,
    /// 汇总视图里同一条目对应的其余登记位置（路径，值名），用于批量启停。
    pub related: Vec<(String, String)>,
    pub extended: bool,
    pub submenu: bool,
    pub note: Option<String>,
}

impl MenuEntry {
    #[allow(dead_code)]
    pub fn status_text(&self) -> &'static str {
        if self.locked && !self.enabled {
            "禁用"
        } else if self.enabled {
            "已启用"
        } else {
            "已禁用"
        }
    }
}

/// 文件视图的格式维度。
#[derive(Clone, Debug)]
pub struct Variant {
    pub ext: String,
    pub label: String,
    pub progid: String,
    #[allow(dead_code)]
    pub perceived: String,
    pub category: &'static str,
    #[allow(dead_code)]
    pub count: usize,
}

pub const CATEGORIES: [&str; 8] = [
    "文档",
    "图像",
    "音频",
    "视频",
    "压缩",
    "代码与配置",
    "系统",
    "其他",
];
