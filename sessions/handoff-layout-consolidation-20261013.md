# Handoff: 目录架构梳理与整合（layout-consolidation-20261013）

## 1. 会话标识

- 窗口：layout-consolidation-20261013
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-13

## 2. 目标（一句话）

对仓库目录架构做全量梳理，归档与主代码无关的文件，建统一插件清单，更正过时文档。

## 3. 已完成

- [x] **A 档清理**（全部未跟踪、零引用，执行前逐一验证）：
  - `main.go`（5 行 `hi` 占位）→ `_archive/2026-10-13/foreign/main.go`
  - 根 `package.json`（"Grok Bot"/Cursor/@anysphere 异源）→ `_archive/2026-10-13/foreign/package.json.grok-bot`
  - 删除 56 个 `.pyc`（`models/training/__pycache__/` 14 + `scripts/ops/__pycache__/` 42）
  - 删除 18 个 `.DS_Store`
  - 删除空目录 `apps/`（`find apps -mindepth 1` 无输出）
- [x] **建统一插件清单** `config/plugin-manifest.toml`：五族薄索引（指针守恒，不复制真源正文）
  - 族 1 crystal_kernel_plugins（31+6 模块，门 check-crystal-plugins.sh）
  - 族 2 capability_plugins（spine 真源，门 capability_inventory_gate.py）
  - 族 3 external_cli_plugins（descriptor JSON，门 check-cli-plugin-descriptors.sh）
  - 族 4 opencode_agents（4 个 .md，门 check-agent-config.sh）
  - 族 5 skills（62 SKILL.md，门 check-skill-gate.sh）
  - 附 scripts 层索引（gate-registry.tsv + ops/ + probes/）
  - 11 项指针全部 `test -f/-d` 通过；TOML `tomllib` 解析通过
- [x] **更正 AGENTS.md 两处过时表述**（第 29 行 §4.2 + 第 74 行血泪教训）：
  - 「129 文件、第二棵树」→「曾 129，2026-09-30 回流后仅剩 1 个 re-export 门面（mod.rs 40 行）」
  - 保留「nt_jev/nt_crystal_core 是活路径，勿当死代码删」纪律
- [x] **写梳理文档** `docs/architecture/LAYOUT-CONSOLIDATION-2026-10-13.md`（241 行）：
  - 目录分类总表（实测磁盘/跟踪双口径）
  - 意识体核心清单（neotrix-core L0–L6 + 4 认知 crate）
  - 插件五族清单 + 整合三阶方案
  - 归档清单（A/B/C 三档）
  - 执行状态追踪

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `AGENTS.md` | 两处「129 文件」→「曾 129，现 1 个门面」 | ✅ 是（纯文档更正） |
| `config/plugin-manifest.toml` | 新建，五族薄索引 | ✅ 是（纯新增，零断链） |
| `docs/architecture/LAYOUT-CONSOLIDATION-2026-10-13.md` | 新建，梳理全文 | ✅ 是（纯新增） |
| `_archive/2026-10-13/foreign/` | 归档 main.go + package.json（gitignored） | 不需提交（_archive/ 被 ignore） |

## 5. 下一步（按优先级排序）

1. ~~**阶 1：probes/ 去重**~~ → ❌ **已评估取消**（2026-10-13 `diff` 证伪：probes/ 是门探针基础设施，非重复；被 Makefile/CI 直接调用）
2. ~~**阶 2：物理归位 skills+scripts**~~ → ❌ **已评估不建议**（实测 637 引用点：skills/ 150 + scripts/ 487，风险远大于收益；阶 0 manifest 已覆盖需求）
3. **可选下一步**：给 `config/plugin-manifest.toml` 配一个存在性校验门（类似 `check-capability-manifests.sh` 模式），守指针不漂
4. **可选下一步**：给五族插件补 `nt_locate --component` 支持，让 `nt_locate` 能定位到插件族真源

## 6. 阻塞点

- 无。他窗 WIP 集中在 `crates/neotrix-neobot/*` 与 `neotrix-core/src/bin/*`，与本会话文件零重叠。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --porcelain` 核对
- 本会话**未提交任何改动**（用户未要求提交）；如需提交，用 `git add -- config/plugin-manifest.toml docs/architecture/LAYOUT-CONSOLIDATION-2026-10-13.md AGENTS.md && git commit --only <同三文件>`
- `_archive/` 被 `.gitignore` 忽略（`_archive/` 规则），归档文件不入库是有意为之
- 风险提示：`scripts/probes/` 去重前必须 `diff` 证实——probes/ 可能有顶层 check 脚本没有的额外逻辑

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/Users/neo/Downloads/neotrix/.worktrees/evo | d524e2786 | HEAD | 0 | 83M | 0M | no
/Users/neo/Downloads/neotrix/.worktrees/merge-b | a15fe15cf | HEAD | 0 | 66M | 0M | no
/Users/neo/Downloads/neotrix/.worktrees/nt-v2 | 6b57fe08b | HEAD | 0 | 81M | 0M | no
[worktree-gate] ℹ️  **主树**：120 处未提交 | target 19588M（**只报告，不影响退出码**）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）
[worktree-gate] worktree=3 个 | 合计 230M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
EXIT:0
```

本会话**未新建**任何 worktree。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `AGENTS.md` | 两处「129 文件」→「曾 129，现 1 个门面」 | ☐ 未提交（等用户决定是否 commit） |
| `config/plugin-manifest.toml` | 新建，五族薄索引 | ☐ 未提交（等用户决定是否 commit） |
| `docs/architecture/LAYOUT-CONSOLIDATION-2026-10-13.md` | 新建，梳理全文 | ☐ 未提交（等用户决定是否 commit） |
| `_archive/2026-10-13/foreign/main.go` | 归档占位文件 | ✅ gitignored（_archive/ 不入库） |
| `_archive/2026-10-13/foreign/package.json.grok-bot` | 归档异源 package.json | ✅ gitignored（_archive/ 不入库） |
| 56 个 `.pyc` + 18 个 `.DS_Store` | 删除生成物 | ✅ 已删（未跟踪，不可恢复但可重建） |
| `apps/`（空目录） | 删除 | ✅ 已删（git 不跟踪空目录） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- 本会话**未改任何 `.rs`** ⇒ 无需 `nt_lock_audit.py` 重跑；未跑 `cargo xl`（无 Rust 改动）
- 无门红。他窗 WIP 120 处未提交（neobot/bin 等），与本会话零重叠
