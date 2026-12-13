# 右键菜单管理器

Windows 右键菜单管理器，逐步把 `prototype/` 里的界面原型实现成 Rust 桌面应用。

```
prototype/            纯 HTML / CSS / JS 的界面原型，双击 index.html 即可查看
src/main.rs           程序入口：初始化 gpui-kit、设置窗口与字体
src/lib.rs            库入口，供测试复用
src/model.rs          场景、菜单项、格式、登记位置等数据模型
src/registry.rs       注册表与快捷方式目录的扫描、启用与禁用
src/ui/mod.rs         界面：标题栏、侧栏、列表、详情面板、格式选择器
tests/registry_smoke.rs 注册表读写与扫描的自动化自检
```

## 构建与运行

```sh
cargo run
cargo test
```

依赖只在 Windows 上验证：注册表走 `winreg`，界面用 `gpui-kit 0.13`。

## 已实现

- 场景扫描：文件、文件夹、目录背景、桌面背景、驱动器读取 `shell` 与 `shellex\ContextMenuHandlers`，
  发送到与 WinX 读取对应的快捷方式目录；文件场景按 `全局 (*) → 感知类型 → ProgID` 三层叠加并分组。
- 启用与禁用：注册表项写入或移除 `LegacyDisable`，快捷方式重命名为 `.disabled` 后缀，均为可逆操作。
- 搜索、来源筛选、详情面板与注册表路径展示。
- 格式选择器：枚举系统已注册扩展名，按类别分组，可搜索。

## 尚未实现

- 「新建」「打开方式」「Win11 新菜单」「自定义项」四个场景只占位，未接入扫描。
- COM 处理程序只读，需要先做注册表备份才能安全改写。
- 增强菜单、其他规则、待审核、设置、关于五页未接入功能。
