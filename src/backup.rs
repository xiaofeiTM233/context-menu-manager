// src/backup.rs

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

/// 停用一条菜单项时使用的方式，只在操作时选择，不写进备份数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    /// 传统方式：注册表项写 LegacyDisable，快捷方式加 .disabled 后缀，
    /// 会被删掉的注册表数据挪到本程序自己的注册表保留区。
    Traditional,
    /// 备份方式：把原始数据完整导出到统一的 JSON 备份文件，再从原位置删除。
    Backup,
}

impl Strategy {
    pub fn label(self) -> &'static str {
        match self {
            Strategy::Traditional => "传统",
            Strategy::Backup => "备份",
        }
    }
}

/// 被停用条目的原始形态，决定恢复时怎么写回。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Payload {
    /// 一整棵注册表子树（Win11 新菜单这类整键删除的条目）。
    RegistryKey { tree: RegTree },
    /// 注册表里的单个值（打开方式的候补程序与 ProgID 关联）。
    RegistryValue { value_type: String, data: String },
    /// 文件系统里的对象（发送到、WinX 的快捷方式）。
    File { path: String },
}

/// 递归保存的注册表子树。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RegTree {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<RegValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<RegNode>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegValue {
    pub name: String,
    /// 注册表类型名，例如 REG_SZ、REG_DWORD、REG_BINARY。
    pub value_type: String,
    /// 文本形式；二进制按十六进制字符串保存。
    pub data: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegNode {
    pub name: String,
    #[serde(flatten)]
    pub tree: RegTree,
}

/// 一条被停用的记录。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupEntry {
    /// 与扫描结果的 id 一致，用于判断条目当前是否处于停用状态。
    pub id: String,
    pub scope: String,
    pub name: String,
    pub disabled_at: String,
    /// 原登记位置：HKLM 或 HKCU 加路径；文件对象则为文件路径。
    pub hive: String,
    pub path: String,
    /// 注册表值的名字，整键或文件对象时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_name: Option<String>,
    pub payload: Payload,
}

/// 统一备份文件的结构，全部停用记录都放在这一个文件里。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupFile {
    /// 结构版本，后续改动模型时用来迁移。
    pub version: u32,
    pub updated: String,
    #[serde(default)]
    pub entries: Vec<BackupEntry>,
}

impl Default for BackupFile {
    fn default() -> Self {
        Self {
            version: 1,
            updated: String::new(),
            entries: Vec::new(),
        }
    }
}

/// 备份文件位置：%APPDATA%\ContextMenuManager\backups.json
pub fn backup_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("ContextMenuManager").join("backups.json"))
}

/// 设置文件位置：%APPDATA%\ContextMenuManager\settings.json
pub fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("ContextMenuManager").join("settings.json"))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_strategy")]
    pub strategy: Strategy,
}

fn default_strategy() -> Strategy {
    Strategy::Traditional
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            strategy: default_strategy(),
        }
    }
}

pub fn load_settings() -> Settings {
    let Some(path) = settings_path() else {
        return Settings::default();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Settings::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_settings(settings: &Settings) -> Result<()> {
    let path = settings_path().context("找不到 APPDATA 目录")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context("创建配置目录失败")?;
    }
    let text = serde_json::to_vec_pretty(settings).context("序列化设置失败")?;
    std::fs::write(&path, text).context("写入设置文件失败")
}

pub fn save_strategy(strategy: Strategy) -> Result<()> {
    let mut settings = load_settings();
    settings.strategy = strategy;
    save_settings(&settings)
}

pub fn load() -> BackupFile {
    let Some(path) = backup_path() else {
        return BackupFile::default();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return BackupFile::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(file: &BackupFile) -> Result<()> {
    let path = backup_path().context("找不到 APPDATA 目录")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context("创建配置目录失败")?;
    }
    let text = serde_json::to_vec_pretty(file).context("序列化备份失败")?;
    std::fs::write(&path, text).context("写入备份文件失败")
}

pub fn find(id: &str) -> Option<BackupEntry> {
    load().entries.into_iter().find(|entry| entry.id == id)
}

pub fn is_disabled(id: &str) -> bool {
    find(id).is_some()
}

// 打开方式条目的关联登记随主记录一起恢复，审核页只列主记录。
pub fn pending_entries() -> Vec<BackupEntry> {
    load()
        .entries
        .into_iter()
        .filter(|entry| !entry.id.contains("::related::"))
        .collect()
}

/// 写入或更新一条记录，并刷新时间戳。
pub fn record(entry: BackupEntry) -> Result<()> {
    let mut file = load();
    file.entries.retain(|existing| existing.id != entry.id);
    file.entries.push(entry);
    file.entries.sort_by(|left, right| left.id.cmp(&right.id));
    file.updated = super::registry::timestamp();
    save(&file)
}

/// 移除记录，返回被移除的那条。
pub fn take(id: &str) -> Option<BackupEntry> {
    let mut file = load();
    let index = file.entries.iter().position(|entry| entry.id == id)?;
    let entry = file.entries.remove(index);
    file.updated = super::registry::timestamp();
    let _ = save(&file);
    Some(entry)
}
