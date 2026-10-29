# ABSORPTION-R33G1-GATE-NEGATIVE-CONTROL-2026-10-29

任务: R33-G1

## 证据/引文

**机制来源**（URL-only，B10.1）：
- 仓内立规真源：docs/architecture/misc/roadmap/CORE-EVOLUTION-ROUTE-2026-10-28.md:510（r33-g1 判据：登记表标 selftest yes/no；有 selftest 的门 CI 跑一次；3 条死夹具；存量 no 只降不升；元门 selftest 两态）
- 立律底座：AGENTS.md「新门必须先证明自己会失败（2026-10-12 立规）」—— 同日一个新门自身失效三次，其中一次是「摘掉被拦的接线它仍 PASS」
- 报-PASS-危险律同族门：plugins/scripts/ops/nt_gate_coverage.py:1（元门 P1-P5 五判据，本门管的是它不数的「selftest 有无」维）
- 登记表面：plugins/scripts/gate-registry.tsv:1（116 行，94 门，injectable/opaque 两类）
- 变异证据（本仓案例，即本门要拦的形状）：2026-10-12 cmd_print 装载调用被探针注释取代后仍报绿

**我方落点**（B10.2）：
- plugins/scripts/ops/nt_gate_selftest_gate.py:1（新元门，A1-A4 四判据：全表机械抽取 yes/no；负控确定性抽样首/中/尾 3 条实跑 --selftest，假两态判红；棘轮基线 plugins/scripts/gate-selftest-baseline.txt:1 只许收缩；元门 --selftest 5 臂两态）
- plugins/scripts/gate-selftest-baseline.txt:1（no=20 初始棘轮，yes=58 / opaque=16 / missing=0）
- 消费面：读数面同 nt_gate_coverage（非 CI 阻断腿，与本仓「恒红的门=没有门」纪律一致——负控实跑含子进程，CI 每跑成本可控时再接）

**验证（权威证据）**：
- 元门自证 5 臂绿（登记解析/yes 抽取两态/棘轮绿臂/棘轮红臂/负控抽样确定性）
- 实跑负控 3 条全 rc=0：check-capability-duplication.sh、check-trade-plugin-wiring.sh、ops/nt_ui_contract.py
- 全量 --json：yes=58 no=20 opaque=16 missing=0，failed_probes=[]
- nt_gate_coverage.py PASS（未破坏既有元门）；nt_molt.py --check OK
