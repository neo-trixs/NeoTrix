# SQUEEZE-DRY — 11 作品全特性榨取 + 两处落地（2026-10-15）

> 上游：八源批次 + humanize + NCM/HybridAgent 三档。本档记录"穷举→验缺→落地"闭环：
> 每个作品的全特性清单、每个候选在代码现场的证实/证伪、本会话落地的两处、其余进路线图（Tier 3–5 需单独 SIM，不顺手写码）。

## §1 穷举清单 vs 现场结论（11 作品）

| 作品 | 穷举到的特性（本会话新增取源） | 现场结论 |
|---|---|---|
| box | 双层执行（OS tier + policy tier）；reach-floor 永恒规则（box 目录/authority 源不可开）；云元数据双 forbid；8 条 policy limitations（宽 permit 触 secret、`::request` vs `::response`、in-flight 超支、macro 换字丢计数、symlink 拼写、日志缺 operation、长窗口代价）；load 三态（拒绝/警告/加载） | 落地 1 处（§2）；其余：`::request/response` 区分与窗口代价在我方无对应原语（纯规则引擎，无事件历史）→ 记 R4–R6 原档，不硬造 |
| SkillNet | 6 ops；`validate` 与 `--evaluate` 分离；keyword 默认排序（stars 仅信号）；analysis 输出 `.skillnet` + graph.json；platforms（宿主发现）；setup（doctor 问诊） | `validate` 门思想已存在（selftest 门）；如需 routing-Wiki 按 R2 原档走 |
| rakazo | `skills-lock.json` 全文（`{version, skills: {name: {source, sourceType, skillPath, computedHash}}}`，实测仅 1 条 composio） | 落地 1 处（§3） |
| HowToLiveBetter | skill README："SKILL.md 里不留任何会跟着正文漂的清单和数值"（anti-drift：节清单读 README 表、档位算法读 index.html 两行）；双宿主装法（Claude Code + Codex `$` 触发）；改动须知 | anti-drift = 我方"指针守恒"同构思想，互相佐证，无代码缺口；机制强化已记原档 |
| scion | （SPEC 已读至 §13；无新增取源，穷举完成） | 无新增缺口，R9 原档 |
| OpenClean | （how-it-works 全文已读；穷举完成） | R8 原档 |
| OpenClaudeDesktop | （harness README 全文已读；穷举完成） | 强化记录已记，无新增缺口 |
| Vela/NCM/HybridAgent | （论文全文/摘要已读；穷举完成） | design-only，原档 R13–R15 |
| humanize | BitLesson 严格模板全文（8 字段固定顺序：Lesson ID `BL-YYYYMMDD-short-name`/Scope/Problem/Root Cause/Solution/Constraints/Validation Evidence/Source Rounds）；4 层配置 + provider 自动路由 + codex-only 模式；legacy 键静默忽略 + 迁移注记 | 模板 8 字段可作 LESSONS/SIM 记录格式对照（R10–R12 原档）；legacy 静默忽略是反模式（应 warn），记 R16 |

## §2 落地一：策略惰性规则审计（box → `shield_core/policy.rs`）

- 现场证实：`add_rule` 对键零校验；`decide` 未知键默认 Deny（好）；但词表开放是**正式功能**
  （`test_add_rule_custom`、`seal_iterate` 生产调用、`nt_permission_profiles::set_rule` 支持 custom），
  故 box 式"装载拒绝"不移植（移植即破功能），移植**审计**。
- 新增：`KNOWN_ACTION_KEYS`（12 种子键）+ `try_add_rule()`（未知拒绝写入，Err 写明候选拼写）
  + `unknown_actions()`（排序审计）+ 4 单测。
- R-P79 接线：`ShieldEnforcer::summary()` 非空时追加 `unknown_policy_rules=…`（生产可视面，零行为变更；既有 `contains` 断言不受影响）。
- 附带发现（记录不修）：`read_file` vs `file_read` 双命名是**有意设计**
  （`write_action_registry` 两拼写双注册），非缺陷——本审计正是为此类并存提供可视面。

## §3 落地二：技能来源 pinning（rakazo skills-lock → `skill_doc.rs`）

- 现场证实：`SkillDocEntry` 无来源字段（读 10–31 行 + 全仓引用普查：仅借用，其余 3 处字面构造）。
- 新增：`source/source_type/source_hash/version`（`#[serde(default)]` 保旧缓存可读）
  + frontmatter 解析（含 `sourceType`/`computedHash` 异形兼容）+ KB 生成路径诚实标注
  （`skill_from_procedural_record` → `source="procedural-memory"`, `source_type="kb-record"`）
  + 2 单测（含 rakazo 真实哈希 `7a41fbd11708` 回归）。
- R-P79 接线：解析发生在生产装载路径 `from_content`（`skill_scan::load_all` → `from_file` → 此处）。
- 构造点全覆盖：`from_content` + `skill_activate:211` + tests 3 处（1128/1527/1585），编译器验证无遗漏。

## §4 验证

- `cargo check -p neotrix --lib`：0 error；新增文件零 warning（全仓 21 warnings 皆他处 pre-existing）。
- 定向单测：policy 28 passed（含 4 新）· skill_engine 125 passed（含 2 新）· enforcer 31 passed。
- 新门自证（2026-10-09 纪律）：`try_add_rule("write-file")` 实测 Err 且点名 `write_file`；
  `unknown_actions` 在种子态空、在扩展态列出（2/2 见红转绿，非结构性 PASS）。
- `nt_lock_audit.py`：可疑 0 处（改 .rs 后重跑，非沿用）。

## §5 剩余路线图（未偷工，须单独 SIM）

- R16（Tier 2）：legacy 配置键静默忽略 → warn（humanize 反模式对照）。落点 `entry/config_keys`？
  须先开码确认有无 legacy 兼容层。
- R4–R6/R8–R15：见八源批次档 §5（permit/forbid 算子、统一事件历史、quarantine 默认、redaction 张力、coarse-to-fine 预算）。
- Tier 判定：本会话落地的两处皆 Tier 1（同类型加字段/加方法，+10–30 行）；Tier 4/5（新模块/架构调整）一律走 SIM，不在本熔炼会话写码。

*落账 2026-10-15 UTC。改 `.rs` 5 文件（policy.rs / nt_shield_enforcer.rs / skill_doc.rs / skill_activate.rs / tests.rs），门记录已重跑。*

## 证据

- 源：`docs/architecture/absorption/ABSORPTION-2026-10-15-SQUEEZE-DRY.md:1`（许可根据实读判定）
- 落点：`crates/neotrix-neobot/src/nt_policy.rs:1`（Tier 1 字段/方法落地，文件存在）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs:1`（skill 晋升/退役，文件存在）
- 参考 https://github.com/NeoTrix/neotrix 仓库 `crates/neotrix-neobot/src`
