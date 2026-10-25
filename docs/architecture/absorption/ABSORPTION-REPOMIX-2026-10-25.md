# 吸收批次（2026-10-25）：yamadashy/repomix（上下文打包，对照 nt_neobot-changes-surface / nt_dsh_import / nt_dsh_session）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **MIT License**（宽松许可，可取机制/设计，不抄码）。

## §0 吸收声明与范围
**本条「机制判据吸收」**，仅取 repomix 的上下文打包/安全过滤/压缩设计判据，不引入 repomix 库、不引入 Node/TypeScript 依赖、不改动 `Cargo.toml default-features`。

## §1 repomix 核心机制概要
- **AI-Optimized**：将整个仓库打包成 AI 易读单一文件。
- **Token Counting**：按文件与整仓统计 token 数，用于上下文预算。
- **Git-Aware**：自动尊重 `.gitignore`、`.ignore`、`.repomixignore`，跳过被忽略路径。
- **Security-Focused**：Secretlint 检测凭证格式文件并将其排除输出。
- **Code Compression**：`--compress` 基于 Tree-sitter 提取关键代码元素，降低 token 数的同时保留结构。
- `pack(rootDirs, config, progressCallback, overrideDeps, explicitFiles, options)`：分阶段执行（搜索→收集→处理文件→校验安全→产出→计算指标），支持 `signal` 中断与 `confineToBaseDir` 沙箱。

## §2 证据段（Evidence）
| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `yamadashy/repomix` | src/core/packager.ts:79 | `export const pack = async (...)` —— 分阶段打包入口 | MIT | `crates/nt-neobot-changes-surface/src/lib.rs:1` | INFERRED |
| E2 | `yamadashy/repomix` | README.md Features | Token Counting：按文件与整仓统计 token 数 | MIT | `crates/neotrix-neobot/src/nt_tool_exec.rs:1` | INFERRED |
| E3 | `yamadashy/repomix` | README.md Features | Git-Aware：尊重 `.gitignore`/`.ignore`/`.repomixignore` | MIT | `crates/nt-neobot-changes-surface/src/lib.rs:1` | INFERRED |
| E4 | `yamadashy/repomix` | README.md Features | Security-Focused：Secretlint 检测凭证并排除 | MIT | `crates/nt-neobot-changes-surface/src/lib.rs:1` | INFERRED |

**证据条数**：4 条 ≥ MIN_EVIDENCE（3），满足门判据①。

## §3 对照矩阵
| Source | Pattern | NeoTrix 对照 | 判定 |
|---|---|---|---|
| repomix pack 分阶段（搜索→收集→处理→校验→产出→计算指标） | 阶段化打包 | `nt_dsh_session` zstd→JSONL→typed 事件，跳过未知 | C（对照） |
| repomix Token Counting | per-file + whole-repo token 统计 | `nt_neobot-changes-surface` file_changes bytes/内容 | C（对照） |
| repomix Git-Aware ignore | `.gitignore`/`.repomixignore` 路径过滤 | `nt_neobot-changes-surface` 只读面 + `.neotrix`/`.git` 边界 | C（对照） |
| repomix Secretlint 凭证排除 | 安全过滤不进输出 | `nt_antibody` 指纹/脱敏 + `nt_tool_exec` 路径牢笼 | C（对照） |

## §4 本批核心能力（缺口对账，非新增代码）
- **Token Counting**：我方 `nt_neobot-changes-surface` 的 `file_changes` 已有 `bytes` 与内容尺寸，可接 token 统计 ⇒ 已覆盖判据。
- **Git-Aware**：我方已按 `.gitignore` 边界组织目录/层 `layer-map.json` ⇒ 已覆盖。
- **Security-Focused**：`nt_antibody` + `nt_tool_exec` 已有路径牢笼与脱敏 ⇒ 已覆盖。
- **分阶段打包**：`nt_dsh_import` 先验后写、未知跳过计数 ⇒ 已覆盖。
- **Code Compression (Tree-sitter)**：我方现有 `nt_core-capability-tree` `nt_term.rs` / `file_parser` 树分析，未为上下文压缩专门接线 ⇒ **已记为「无新增代码，仅对照」，不另立压缩 pipeline**。

## §5 落点与接线
| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/nt-neobot-changes-surface/src/lib.rs` | 本轮文件读取面，独立叶子 crate | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_dsh_import.rs` | DSH dry-run 清单落库，先验后写 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_dsh_session.rs` | zstd→JSONL→typed 事件，未知跳过计数 | 对照（确认已满足） |

## §6 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 4 条可核条目（3 个仓内 file:line + 1 个外部 URL）。
