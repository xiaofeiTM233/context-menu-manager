# 右键菜单管理器

Windows 右键菜单管理器，用于扫描、查看并启用或禁用资源管理器各处的右键菜单项。
使用 Rust 与 gpui-kit 构建，界面为 Mica + Fluent 风格。

## ✨ 功能

### 🗂️ 菜单场景

| 场景 | 管理对象 |
| :-- | :-- |
| 文件 | `*`、感知类型与具体格式的 `shell` / `shellex` 注册项，按扩展名叠加展示 |
| 文件夹 | `Directory\shell` 与 `shellex` |
| 目录背景 | `Directory\Background\shell` 与 `shellex` |
| 桌面背景 | `DesktopBackground\shell` 与 `shellex` |
| 驱动器 | `Drive\shell` 与 `shellex` |
| 新建 | 各扩展名的 `ShellNew` 模板 |
| 发送到 | `%APPDATA%\Microsoft\Windows\SendTo` 下的快捷方式 |
| 打开方式 | 每个扩展名的候补程序、ProgID 关联与应用登记（RegisteredApplications、SupportedTypes），同一程序的多处登记合并为一条，另有「所有类型」汇总视图 |
| WinX 菜单 | `%LOCALAPPDATA%\Microsoft\Windows\WinX` 下的快捷方式 |
| Win11 新菜单 | HKLM `PackagedCom` 中打包应用登记的菜单类 |
| 自定义项 | 通过「添加菜单项」由本程序登记在 HKCU 的菜单项 |

### 🔍 浏览、搜索与筛选

- 文件与打开方式场景带格式选择器：枚举已注册的扩展名，按文档、图像、音频、视频、压缩、代码与配置、系统、其他排序，支持搜索与常用格式快捷项。
- 文件场景的类型下拉提供「所有类型」与「所有文件」，默认进入「所有类型」：汇总全局 `*` 层（`Software\Classes\*\shell` 与 `shellex`）与每种格式自身的菜单项，同一处登记只保留一次；「所有文件」只展示全局 `*` 层；选定具体格式后只看该格式的「感知类型 `SystemFileAssociations\<type>`」与「具体格式 `ProgID`」两层，并按层分组、显示每组的注册表位置。
- 列表按名称、启动命令或登记位置实时过滤（输入即过滤，回车重新扫描），搜索词跨页面保留；可按「全部 / 已启用 / 已禁用 / 第三方 / 系统」筛选。
- 列表优先展示从可执行文件或 `Icon` 值提取的真实图标，取不到时退回字母磁贴；右侧详情面板可收起，未选中时展示场景统计、前 7 项菜单预览与注册表根路径，选中后展示来源、状态、登记位置、启动命令、权限信息与备注；权限信息说明当前账户能否写入该登记键，并列出各账户的权限。
- 按住 Shift / Ctrl 多选后，通过右键菜单批量启用或禁用选中项。
- 列表上方的「全部启用」「全部禁用」只作用于当前筛选后可见的条目，跳过受保护项与状态已一致的项。

### 🔁 启停与恢复

- 普通注册表菜单项：写入或移除 `LegacyDisable`；扫描时 `ProgrammaticAccessOnly` 也视为已禁用。
- 发送到与 WinX 快捷方式：文件名加上或去掉 `.disabled` 后缀。
- 打开方式候补程序：移除或写回 `OpenWithList` 等位置中对应的注册表值。
- 登记位置当前账户只有读取权限时（例如打包应用在 `AppModel` 仓库里的登记），单独禁用或恢复会先弹出确认，改写期间临时取得该键的所有权并授予管理员写入权限，完成后恢复原有所有者与权限；这类条目不参与批量启停。
- Win11 新菜单：将 `PackagedCom` 中的类键整树备份后删除，恢复时写回。
- 受保护的系统动词（`open`、`runas`、`print`、`printto`、`edit`、`find`、`cmd`、`powershell`）标记为受保护项，界面上以「受保护」显示且不允许改写。
- 提供传统与备份两套启停策略，在设置页切换：
  - **传统启停**：注册表项写 `LegacyDisable`，快捷方式改后缀；需要整键或整值移除的数据暂存到本程序在注册表中的保留区。
  - **备份启停**：覆盖全部场景，把原始数据导出到 `%APPDATA%\ContextMenuManager\backups.json` 再从原位置删除；文件对象（发送到、WinX 的快捷方式）移动到 `%APPDATA%\ContextMenuManager\files\` 并在 JSON 中记录原路径；恢复时从该文件取回原始数据写回。
- 「待审核」页展示尚未恢复的备份条目，包括名称、场景、停用时间与原登记位置，可逐条恢复或丢弃。
- 详情面板与场景总览提供「打开注册表位置」：写入 Regedit 的 LastKey 后启动注册表编辑器直接定位到对应键；文件对象用资源管理器打开所在目录。
- 场景快照：在场景页点「备份场景」把受支持场景的注册表子树导出为 JSON，在设置页「打开快照」或详情面板的「快照」入口打开快照面板，可还原或删除。

备份文件的结构与两套策略的差异见 [docs-backup-model.md](docs-backup-model.md)。

### 🧩 增强菜单、其他规则与自定义项

- **增强菜单**：一键登记「取得所有权」「在此处打开终端」「用 VS Code 打开」「复制完整路径」。
- **其他规则**：提供「菜单弹出延迟」「文件夹右键『固定到快速访问』」「始终显示完整菜单」三个注册表开关。
- **自定义项**：在对话框中选择作用范围并填写名称与启动命令，登记到 HKCU 对应场景的 `shell` 键，汇总在「自定义项」页管理；选中后可在详情面板移除。

### 💾 数据文件

| 路径 | 用途 |
| :-- | :-- |
| `%APPDATA%\ContextMenuManager\backups.json` | 备份启停保存的全部停用记录与原始数据，恢复时从这里取回 |
| `%APPDATA%\ContextMenuManager\settings.json` | 设置项（当前只有启停策略），重启后保持 |
| `%APPDATA%\ContextMenuManager\files\` | 备份启停移出的快捷方式文件 |
| `%APPDATA%\ContextMenuManager\snapshots\` | 场景快照 JSON 文件 |
| `%TEMP%\context-menu-manager-crash.log` | 崩溃日志（无控制台窗口时记录 panic 信息） |

## 🛠️ 构建与运行

需要 Windows 10/11、支持 Rust 2024 edition 的工具链与 MSVC 环境。
构建脚本会调用 Windows SDK 的 `rc.exe` 把 `assets/icon.ico` 嵌入可执行文件，找不到时只给出警告并跳过。

```sh
cargo run
cargo build --release
cargo test
```

程序启动时会检测当前权限，非管理员时通过 `ShellExecuteW("runas")` 自动请求提权并以管理员身份重新拉起自身，取消 UAC 会给出提示后退出。

`tests/registry_smoke.rs` 会在 `HKCU\Software\Classes\*\shell` 下临时创建并清理测试菜单项，需要对 HKCU 的写权限；其中涉及注册表写入的用例标记为 `#[ignore]`，需要时用 `cargo test -- --ignored` 手动执行。

### 🧪 调试环境变量

| 变量 | 作用 |
| :-- | :-- |
| `CM_NO_ELEVATE` | 存在时跳过自动提权 |
| `CM_DEBUG_SCOPE` | 启动时定位到场景：`openwith` / `sendto` / `winx` / `win11` / `new` / `custom` |
| `CM_DEBUG_PAGE` | 启动时定位到页面：`review` / `enhance` / `rules` / `settings` / `about` |
| `CM_DEBUG_EXT` | 启动时选中指定扩展名，例如 `.jpg` |
| `CM_DEBUG_PICKER` | 存在时启动即展开格式选择器 |

## ⚠️ 已知限制

- 场景快照仅覆盖文件、文件夹、目录背景、桌面背景、驱动器与 Win11 新菜单场景。
- 受保护的系统动词（`open`、`runas` 等）在界面上显示为受保护项，不允许启停。
- 以 `@dll,-id` 形式引用的 MUI 资源名无法解析时，条目名称退化为注册表键名。

## 📚 参考

- 界面原型参考 [BluePointLilac/ContextMenuManager](https://github.com/BluePointLilac/ContextMenuManager) 与 [PLFJY/ContextMenuMgr](https://github.com/PLFJY/ContextMenuMgr)。

## 📚 说明

本 README 文档由 AI 辅助生成。如有问题，请提交 Issue 或[与我联系](https://github.com/xiaofeiTM233)！
