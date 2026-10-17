# ABSORPTION-BATCH-OLD7-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。7 源 repo 页全取证。
> 许可：orca MIT / xerj Apache-2.0 / mattpocock MIT / claude-code-mcp MIT /
> ultimate-guide CC-BY-SA-4.0（设计参考，不逐字）/ context-mode 未核实（按最严处理，
> 只取设计）/ code-modernization 官方市场页（信号级）。
> 以下皆为己方表述。

## §0 信号

| 源 | 关键信号 |
|---|---|
| orca 93.7k★ | 并行 worktree（一提示扇出 N agent 隔离跑→比较→合赢家）；annotate diff 回递 agent；mobile 通知；CLI 可脚本化 |
| context-mode 29.9k★ | 沙盒工具（98% ctx 降）；SQLite＋FTS5＋BM25 会话连续性（compact 后按需取回，不回灌）；Think-in-Code（LLM 写分析脚本，强制范式）；17 平台 hook 路由；`ctx_doctor`；fail-open hooks；合规诚实数（规则文件 ~60% vs hooks ~98%）；RRF porter＋trigram；**不强制简洁**（brevity 提示降分有据 Moonshot/kimi-k2.5） |
| xerj 5.9k★ Apache-2.0 | reference coding（索引 OSS→取机制→引用＋守许可）；tree-sitter 符号＋行号；增量重索引（hash 下限）；ES 线兼容；Jev rerank 可选＋**本地 history-vote 替代**（零外发）；诚实边界（私域/小众/post-cutoff 赢，已记忆库中性甚至有害）；field-report 会员制；1366/1369 conformance 缺口公示；4 场败绩全文写出 |
| mattpocock 293k★ MIT | 小而可组技能；grill 对齐＋GLOSSARY＋ADR；tdd 红绿；diagnosing-bugs 门控环；code-review 双轴并行子代理（Standards/Spec 互不污染）；implement-spec 就绪前沿任务图并发；retro 环境改进；handoff 技能；user/model-invoked 二分 |
| claude-code-mcp 1.3k★ | **已归档**（2026-05）；thin wrapper 非 sandbox＋权限归属诚实声明 |
| ultimate-guide CC-BY-SA | 最小接口决策表（CLI/skill/agent/hook/plugin/MCP 按任务选）；“绿结构检查只证明它检查过的东西”；证据不足留痕不限断言；机器可读索引＋MCP 化 |
| code-modernization 官方 | assess/map/extract-rules/reimagine/transform/harden＋specialist review agents（5,860 installs） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 并行 worktree 扇出比较合 | `plugins/scripts/ops/nt_worktree_gate.sh`（共享树纪律） | 反向确认 · 零动作（其隔离模型恰证明我共享树之痛；多窗并行以 worktree 隔离是已知正确方向，条件具备时用，不立新项） |
| 沙盒工具＋FTS5/BM25 按需取回 | `addressable_store.rs:118 compact`＋`nt_scoring.rs:295` 融合 | 强确认 · 零动作 |
| Think-in-Code（LLM 写码不算数） | `cost_attribution.rs`（用量/价格归因）＋eval harness | 确认 · 方法论 intake（“数 claims 写码自证”已是门纪律；显式化为 skill 待 testing 面） |
| 不强制简洁（brevity 降分） | —（无对应禁令） | 方法论确认 · 零动作（我方本无 brevity 门，不加） |
| reference coding＋引用守许可 | `plugins/skills/external-absorption/SKILL.md`（URL-only 熔炼） | 强确认 · 零动作（其“cite＋respect licenses”即我 B10 化为已有＋许可核实） |
| 本地 history-vote 替代云 judge | nt_jev 本地校准（Brier/ECE，`eval.rs:105-124`） | 强确认 · 零动作 |
| 败绩/缺口全文公示 | 门记录带时间戳＋R-GRAN 取证粒度 | 强确认 · 零动作 |
| grill 对齐＋GLOSSARY＋ADR | testing 前接线＋`LESSONS-*`＋ADR 惯例 | 确认 · 零动作 |
| 双轴并行 code-review | review subagent（D 维证据优先） | 确认 · 零动作 |
| 就绪前沿任务图并发 | self-iteration `assess_queue` 独立组并行（SKILL 已接线） | 强确认 · 零动作 |
| handoff 技能 | docs/sessions/HANDOFF-TEMPLATE＋收工义务 | 强确认 · 零动作 |
| user/model-invoked 二分 | skill 路由触发层（`skill_registry.rs` Layer-3 match_trigger） | 确认 · 零动作 |
| thin wrapper 非 sandbox 诚实声明 | `ADR-RUST-PYTHON-SEAM-2026-10-15.md`（Rust 核/Python 脚本分工） | 确认 · 零动作 |
| 最小接口决策表 | ADR 接缝 5 条＋“新增 bin 须 ≥2 生产调用方” | 强确认 · 零动作 |
| 绿检查只证明检查过＋证据留痕 | “绿色≠有效”L8＋R-GRAN | 强确认 · 零动作 |
| 官方 modernize 六阶段＋review agents | officer 7 维＋EVO 接线史 | 确认 · 零动作（阶段法同构，不引新流程） |

## §2 接线

无（16 确认＋1 方法论 intake；归档源与市场页记信号不立案）。
