# 备份数据模型

## 位置

```
%APPDATA%\ContextMenuManager\backups.json
```

全部停用记录放在这一个文件里，不写注册表。

## 结构

```json
{
  "version": 1,
  "updated": "2026-12-15 21:40",
  "entries": [ BackupEntry, ... ]
}
```

### BackupEntry

| 字段 | 类型 | 说明 |
| :-- | :-- | :-- |
| `id` | string | 与扫描结果一致，用于判断条目当前是否停用 |
| `scope` | string | 场景名，如「打开方式」「Win11 新菜单」 |
| `name` | string | 条目显示名 |
| `disabled_at` | string | 停用时间 |
| `hive` | string | `HKLM` / `HKCU` / 文件路径所在盘符说明 |
| `path` | string | 原登记位置（注册表路径或文件路径） |
| `value_name` | string? | 注册表值名，整键或文件对象时省略 |
| `payload` | object | 原始数据，按 `kind` 区分 |

### Payload 三种形态

```json
{ "kind": "registry-key", "tree": RegTree }
{ "kind": "registry-value", "value_type": "REG_SZ", "data": "notepad.exe" }
{ "kind": "file", "path": "C:\\...\\Foo.lnk" }
```

### RegTree

```json
{
  "values": [ { "name": "", "value_type": "REG_SZ", "data": "..." } ],
  "children": [ { "name": "command", "values": [...], "children": [...] } ]
}
```

- `values` 保存本层的值，`name` 为空串表示默认值；
- `children` 递归保存子键，`name` 是子键名，`values` / `children` 与父层同构；
- `REG_SZ` / `REG_EXPAND_SZ` / `REG_MULTI_SZ` 直接存文本，`REG_DWORD` / `REG_QWORD` 存十进制，`REG_BINARY` 存十六进制串。

## 两套启停策略

| 策略 | 停用 | 恢复 | 数据存哪 |
| :-- | :-- | :-- | :-- |
| 传统 | 注册表项写 `LegacyDisable`；快捷方式加 `.disabled` 后缀；会被删除的注册表数据挪进保留区 | 删掉 `LegacyDisable`、去掉后缀、从保留区写回 | 注册表保留区，不进 JSON |
| 备份 | 原始数据导出到 `backups.json` 的对应条目，再从原位置删除 | 从 `backups.json` 取出并写回，成功后移除该条记录 | `backups.json` |

两种策略都不改动「删除就是删除」的语义：原位置在停用后确实为空，区别只在于数据寄存在注册表保留区还是 JSON 文件。`backups.json` 里的记录只可能来自备份策略，因此不需要字段标记策略。
