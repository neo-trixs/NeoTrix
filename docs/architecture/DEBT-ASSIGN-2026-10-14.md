# 债务分账台账（2026-10-14 实测，非印象）

> 口径：`check-doc-drift.sh` 现行输出（已除 `_superseded/` 归档引用、
> 已修后缀误判）。多引用路径按域各计一次，下方计数含重复；
> 去重唯一死链 243 ＋ 无文档 0（2026-10-14 晚：死链 241→243 为 TODO 他窗两行
> `~/.config` 新引用＋本表样例自引 2 条；无文档 7→0 见下节销账）。
> git 作者归因不可用
> （近期提交作者全为 `openhands`，分不出窗口），故按归属域分账。

## 死链 241（去重）归属域

| 域 | 命中（计数含多引用） | 例 | 归谁 |
|---|---|---|---|
| root-docs（TODO/AGENTS 引用 config/* 等） | 206 | `config/manicode/*`、`config/mcp/*` | 主树 owner：多为历史设计引用，需逐条判"删引用"或"恢复文件" |
| absorption-batch（各吸收纪要） | 79 | `mcp/plugins/service/api/client/sdk`、`（xai 仓）workspace 根 `codegen/`` | 各批次作者：吸收时记下的外部/规划路径多已漂移 |
| arch-other | 16 | 旧 `plugins/scripts/*` 门路径、`neotrix-core/src/l0…l6` 层目录截断 | 迁移 owner：门路径改指 `plugins/scripts/` 即可消大半 |
| dsh-window（NTH-DSH 系列） | 13 | `config/runtime.ts`、`crates/agent/Cargo.toml` | DSH 窗口：对照 NTH 现状更新或删引用 |
| neobot-window | 11 | `config/db/`、`macos-app.md` | neobot 窗口 |
| lessons | 8 | `crates/neotrix-core/`（已改名旧径） | 主树 owner：lessons 是必读件，引用须准 |
| 悬空（引用源已删/未跟踪） | 1 | `plugins/scripts/ops/nt_sidecar.sh` | 主树 owner：确认文件去向后删引用 |

## 无文档 7（`//!` 缺失）—— ✅ 已销账（2026-10-14 晚）

| 文件 | 域 | 处置 |
|---|---|---|
| `neotrix-core/src/l0_substrate/nt_cost_tracker.rs` | L0 基座 | 代补一行 `//!`（按文件实读：预算周期＋全局账本） |
| `nt_crystal_core/plugins/modules/` 6 个（action/emotion/memory/meta/perception/safety） | 晶体插件孵化位作者 | 各代补一行 `//!`（按结构体实读：VAD／桥／计数等） |

> 归属：7 文件当时 clean＋cold＋已入库，代补提交 `0dc7bcfdb`（每文件 +1 行，
> diff 自证无夹带）；请原作者复核一句话准确性。门复测 NEW 归零，账本跟进 243/0。

## 本窗修法记录（已落地）

- `_superseded/` 归档引用不再计入（门默认排除，G14 对齐）。
- 后缀误判修复：`crates/agent/Cargo.toml` 等 3 条真死链找回（判据加后缀相接条件）。
- 账本 265/7 → 241/7（下降通道，无需 force）。
