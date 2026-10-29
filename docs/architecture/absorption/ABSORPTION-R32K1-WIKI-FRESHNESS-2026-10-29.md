任务: R32-K1

## 证据/引文

**机制来源**（URL-only，B10.1）：
- 判据真源：docs/architecture/misc/roadmap/CORE-EVOLUTION-ROUTE-2026-10-28.md:399（r32-k1：20 个页面带 file:line 或 URL 引用；30 天 drift 检查新增 0；过期页面标 stale 而非静默保留）
- 棘轮先例（同构）：plugins/scripts/check-doc-drift.sh:16（「恒红的门比没有门更坏——账本棘轮：存量进 baseline 文件列表，--strict 只拦新增」）
- stale 对账先例：docs/architecture/retired/DEPRECATED-DOC-INDEX-2026-10-09.md:1（「这层知识落成可检索的文件，而不是留在某一份 handoff 的正文里」——过期页必须可检索，标了废但搜不到=没标）
- 引用精度纪律：AGENTS.md「R-GRAN 否定断言须无截断取证」+「指针守恒：判据+去哪读，不存快照」

**我方落点**（B10.2）：
- plugins/scripts/ops/nt_wiki_freshness_gate.py:1（新门，W1-W4 四判据：池≥20 防空转；引用三类可核形态 file:line/URL/反引号仓内真实文件名；stale 页必须入 retired 索引；真断链台账面不判红——历史文档引用外部 spec/已重构路径，判红即恒红门，收敛动作=修指针或转 retired）
- plugins/scripts/wiki-freshness-baseline.txt:1（棘轮：no_evidence=10 起步，只许收缩；池 70 篇中 60 篇已带可核引用，超路线 20 页下限）
- 消费面：读数面（与 nt_gate_coverage/nt_gate_selftest_gate 同批元门族），非 CI 阻断腿（--accept 人工重记）

**实测（2026-10-29）**：
- 池 70 篇 / stale 未入索引 0 / 真断链 61（台账）/ 无引用棘轮 10（DATAFLOW 图页、EVO-LEDGER 账本、EVAL-OPEN-DESIGN 规格占位等）
- 判据三轮校准（防误报）：裸文件名唯一命中即过（173→62）；`...` 省略路径=作者明示不精确，advisory 不红（62→61）；台账锚 SIM-42/EQ-11 形态补进指针类（31→10）
- --selftest 三臂绿（好池/stale 未入索引红/空池防空转）

**吸收预算绑定**：r32-k1（本任务）。
