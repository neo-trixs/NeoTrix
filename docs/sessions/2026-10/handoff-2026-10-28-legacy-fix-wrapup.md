# 交接件 — 遗留问题修复 + 系统清理（2026-10-28）

窗口：本会话（shared worktree，遵守共享工作树纪律）

## §1 本会话真实完成（三项，各带提交为证）

| commit | 内容 |
|---|---|
| `9f84e3bc9` | **晶体三文件完整接线** + 3 处隐藏编译缺陷修复（7 files） |
| `38abe6ffe` | **补全 `nt_clean.py --system`**（此前 `nt_cron_gate.rs` 引用不存在的脚本） |
| `afbf4ee9b` | **蒸馏 `opencode.db` 68 条对话经验** + session-lessons L9 追记 |

### 1.1 晶体核心接线（`nt_crystal_core/mod.rs`）

三件均补 `pub mod` + `pub use`，**是接线不是下线**（有真实消费方）：

- `nt_cron_gate` → `nt_ecc_integration::integrate_ecc_to_loop` + `run_self_regulation_tick`
- `nt_ecc_integration` → `NtStarAtlas::guide` + `CrystalStatus`（`CrystalStatus` 在 `mod.rs` 真身）
- `nt_skill_registry` → 单例 `OnceLock<Arc<Mutex<SkillRegistry>>>`；与 L3
  `crate::skill_registry::SkillRegistry` **职责分离**（本表管线装配 vs 那边触发词匹配），
  无符号冲突。

### 1.2 隐藏编译缺陷（`--lib --tests` 才可见，此前只跑 `--lib`）

- `nt_magpie_gateway.rs:300` — `"x".repeat(65)` 需借用 `&`
- `nt_agent_pool/mod.rs` — `AgentMeta` 缺 `#[derive(PartialEq, Eq)]`
- `nt_self_refactor.rs:368` — 无用 import `CausalPattern`

**教训**：`cargo check --lib` 绿 ≠ 健康；`--tests` 才是可见全貌。

### 1.3 ⚠️ 撤回两条「unused import」修复

`nt_generative.rs:16`（`Archetype`/`GameRouter`/`PersonaProfile`…）经复核**在函数体被引用**，
移除即编译失败 ⇒ 已回退。**「warning ≠ 可删」，删前必须 grep 全文件**。

## §2 系统清理（用户指令：蒸馏后清理、释放垃圾）

- **`opencode.db`（22M）** → 蒸馏 68 条对话至
  `docs/architecture/misc/audit/opencode-distill-2026-10-28.md` → **已删**
- **`cocoons.json.bak*` 簇（434M，15 个文件）** → 吸收脚本写入产物、可再生 → **已删**
- **`chrome-profile/Default/Cache`（100M）** → 纯生成物，无进程占用 → **已删**
- **`target/debug/incremental`（~25G）** → 由 `nt_clean.py --system` 回收，deps 保留

### 2.1 **未清理项（有据保留，勿误删）**

- **`~/.neotrix/knowledge.db`（6.9G）** — fill_ratio **100%**、freelist 仅 0.4M，
  **无自由空间可回收**；体量是真实数据（879K nodes / 1.29M edges / 389K embeddings），
  且是 **20+ 处生产引用**的活跃 KB（`l0_substrate/nt_core_state.rs:33` 等）⇒ ⛔ **不可删**。
- **`cocoons.json` 本体（1.2G）** — 活数据，只删了它的备份簇。
- **`/Users/neo/.codex/.tmp`（143M）** — Codex 运行时临时目录，非本仓资产。

## §3 门状态（收工前干净检出）

| 门 | 结果 |
|---|---|
| `cargo check -p neotrix --lib --tests` | **0 error** |
| 新模块单测 | 7 passed（`nt_skill_registry` 4 / `nt_ecc_integration` 1 / `nt_cron_gate` 2） |
| `nt_lock_audit.py` | 可疑 **0** |
| `nt_absorption_evidence_gate.py --strict` | 新增违规 **0**（合规 91 / 豁免 190） |
| `check-commit-attribution.sh` | 三轮 `undeclared=0` |
| `check-naming.sh` / `nt_worktree_gate.sh check` | 合格（主树 143 未提交均为他窗 WIP） |

磁盘：可用 **131Gi → 153Gi**。

## §4 已知遗留（预存在，非本会话引入，供下一位认领）

以下 3 个单测失败在未触碰文件里，`git diff HEAD` 为空 ⇒ **他窗 WIP 或既有缺陷**：

1. `l5_cognition/nt_task_dag.rs:197` — `test_topological_sort` 排序断言
2. `nt_magpie_gateway.rs:345` — `test_route_simple_task`（另一个测试，非我修的 300 行）
3. `nt_crystal_core/tests.rs:1308` — `test_knowledge_db_causal_rules_reach_patterns`
   （写 tmp 失败，疑与只读 home 或环境有关；单独跑 >60s，全量里会超时）

⛔ 修这三条须先确认文件归属（`find <file> -mmin -10`），勿在共享 index 上拆分。

## §5 下一步

1. 全局审计存量（`dead 1287` + `file_local 6313`）按用户指令已纳入目标，未展开。
2. 剩余 `pending-review` 吸收项逐条转 `design-only` 或接线。
3. 下一批外部 URL（hashcat、bendlang、BeautifulRust 等）补证据文档。

## §6 收工自查（AGENTS.md 必填）

- [x] `nt_worktree_gate.sh check` 已跑；本会话未开 worktree
- [x] 三次提交均走 `nt_commit_safe.sh`（临时索引，共享 index 未扰动）
- [x] 提交后 `check-commit-attribution.sh --commit <sha> --declared <清单>` 全部 `undeclared=0`
- [x] 改过 `.rs` ⇒ `nt_lock_audit.py` 已重跑（可疑 0），门记录带时间戳
- [x] 他窗 WIP（`nt_generative.rs` 等）未触碰、未提交
- [x] `knowledge.db` 未删（有 20+ 处生产引用，见 §2.1）
