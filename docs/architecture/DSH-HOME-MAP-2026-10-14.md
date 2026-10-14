# DSH_HOME 只读 map（R0 出口三件套之三，2026-10-14）

> R0 出口要求之一。只读：描述布局与读侧现状，不迁、不写、不碰原位。
> R3 迁移（copy-out）以此为源清单；源清单变了先改本文档。

## 根与顶层（`neobot-dsh` 仓，`src/main/index.ts:760`）

`<userData>/harness`（`join(app.getPath('userData'), 'harness')`）。

## 文件与目录（`src/main/state/web-home-import.ts:20-41`）

| 类 | 名 | 说明 |
|---|---|---|
| HOME_FILES | `settings.yaml`、`.credentials.yaml` | 设置与凭证（R3 需显式确认才导入） |
| HOME_DIRECTORIES | `sessions`、`storages`、`.agent-presets`、`skills`、`attachments`、`plugins` | 会话/存储/预设/技能/附件/插件 |
| WORKSPACE_REGISTRY | `workspace.json` | 工作区注册表 |
| PROFILE_FILES | `package.json`、`cordis.patch.yml`、`.npmrc`、`pnpm-workspace.yaml` | profile 侧文件（非 Harness 家，迁移不动） |
| KEEP_IN_SHARED_TREE | `dshmarket`、`@deepseek-ai/dsh-base`、`@deepseek-ai/dsh-web-app` | 共享树保留（core bundles，见同文件 `:860` 与 `plugin-recovery.ts:77`） |

## 读侧现状

读 map 已清（同文件 `WebImportDecision`：`imported | skipped` 逐项裁决）。
写侧迁移是 R3 主体；桌面私有文件（agent-presets/desktop-storage/control-ledger 等）
不在此表、不动。

## 不变量

1. 永不动 `DSH_HOME` 原位（R3 copy-out 纪律；原样即回滚）。
2. 含 token 的文件（`.credentials.yaml`、启动 token）只读不同步，
   落盘 0600、日志永不出现 token（与 M4 连接文件同律）。
