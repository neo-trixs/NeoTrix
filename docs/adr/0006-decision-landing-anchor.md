# ADR-0006: 决策落地必须锚在可验产物上（ADR 落地面）

---
status: accepted
date: 2026-10-12
decision-makers: [neo]
consulted: [L5]
informed: [team]
sim-id: SIM-54
quality-attributes: [maintainability, reliability]
requirements: []
supersedes: []
superseded-by: []
commits: []
---

## Context and Problem Statement

审计实测到一处**记录与事实相反**的实例（`SIM-54`）：

- `docs/adr/0004-sdb-fail-closed-flip.md:4` 是 `status: proposed`，
  `:6` `decision-makers: [L5 待签]`（从未签署），日期停在 `2026-09-22`；
- 而 `docs/architecture/ABSORPTION-ROUND11.md:32` 已把
  **「ADR-0004 Stage 门的生产形态」**写成既成事实在用。

一篇 `proposed` 的决策被下游当生产形态引用，**没有任何机制会报红**。

放大这个问题的是同一批审计里的第二处：`plugins/scripts/ops/check_capability_liveness.py`
（当日新立，判「导出≠接入」）**判不出记忆层的任何一条未接线**，
因为它的调用识别 `CALL_RE` 排除前置 `.`，而记忆/梦境层**整体写成 `impl` 方法**
⇒ 门对整类方法型能力结构性隐形 ⇒ **报 PASS 却结构上不可能失败**
（`AGENTS.md` 2026-10-12 立规）。

两处的共同形状：**「落地」是一个自称，没有锚**。ADR 说它落地了；
门说自己覆盖了。两者都没有一个能被第三方验到的产物。

外部仓 `canmi21/rfcs`（CC BY-NC-SA 4.0）的做法是：
`status` 阶梯**绑形态**，且 `landed` 必须命名至少一个 commit、
**每个 commit 都被校验存在于其仓库**；被否决的决定留档为 `declined`；
引用只走 id，不走会变的路径。见 `docs/architecture/ABSORPTION-DREAM-2026-10-12.md`。

## Decision Drivers

- 「落地」不能自称，要有可验产物（NTS-B12「ADRs immutable except status」的必要补丁：
  没有锚，`status` 本身就成了自称）
- 门不得**结构性**看不见一整类代码（否则它给的 PASS 是假的）
- 新门必须先证明自己会失败（`AGENTS.md` 2026-10-12 立规）
- 熔炼进**既有** `docs/adr/`，不新建平行 `rfcs/` 树（NTS-B10 / R-P42）

## Considered Options

- **新建 `rfcs/` 目录照搬 canmi 的布局**（`rfcs/{scope}/{date}-{slug}-{id}.md`）
- **只把 `status` 枚举加上 `declined`，不要求锚**（口头约定）
- **在既有 `docs/adr/` 上加「落地须有可验 commit」+ 一个只读门**
- **不引入任何机制，只在文档里写纪律**

## Decision Outcome

Chosen option: **在既有 `docs/adr/` 上加「落地须有可验 commit」+ 一个只读门**，
because 它是四个里唯一同时满足「有锚」「不新建平行树」「可机判」的；
而 `declined` 单加一项枚举不解决任何问题——它只多一个词。

具体：

1. **`landed` ⇒ 至少一个 `commits:`，且每个 hash 必须在本仓 `git cat-file -e` 验到。**
   `accepted` / `proposed` / `declined` 不要求。落地不能自称。
2. **状态枚举加入 `declined`**——「为什么没做」和「为什么做」同等重要；
   它不是失败，是一条被留档的理由。
3. **每篇 ADR 必须出现在 `docs/adr/README.md` 索引里**——索引缺席 ⇒
   按索引找它的读者读不到它的状态（本次真扫即抓到 5 篇全部缺席，已修）。
4. **引用只走 ADR 号**（`ADR-0004`），不写文件路径——改名/拆分不打断引用。
   与 `AGENTS.md`「按章节名引用，⛔不用行号」同向。
5. **配套修活性门的盲区**：新增方法调用识别，判据从「方法一律跳过」
   改为「按方法调用判**固有**方法」（`impl Trait for T` 放行，避免假阳性淹没真阳性）。

### Consequences

- Good: 「这篇 ADR 落地了吗」从此是可机判的；`SIM-54` 那类漂移在**索引/枚举/hash** 三个机械面上会报红。
- Good: 活性门第一次能看见方法型能力 ⇒ 记忆层的未接线项从此**不许静默增长**（棘轮）。
- Bad: 新增两个门 = 新增维护面。两者都自带 `--selftest` 且**实测各报红过 2 次**（共 4 次自测失败在案）。
- Neutral: ⛔ **两个门都兜不住语义漂移**。ADR-0004「proposed 却被散文称为生产形态」这一层
  需要读散文做语义判定，本 ADR 不假装覆盖 —— 已写进门的「⛔ 不做什么」段与缺口登记 G 表。

## Verification

- [x] Fitness/script gate: `python3 plugins/scripts/ops/check_capability_liveness.py --selftest`（PASS，且构造过 2 次红）
- [x] Fitness/script gate: `python3 plugins/scripts/ops/check_adr_landing.py --selftest`（PASS，且构造过 2 次红）
- [x] Test: `cargo test -p neotrix --lib`（记忆层 0 新增失败）
- [x] Metric: 活性门真扫 `PASS 0 new`；ADR 门真扫 5 篇一致（修前 5 项违反）
- [x] Metric: `run_forgetting_cycle` 从活性门违反清单**消失**（接线前在清单里）= 门机械确认了接线为真

## Links

- SIM: [SIM-54](../architecture/SIM-PROTOCOL.md)
- 吸收落账: [ABSORPTION-DREAM-2026-10-12.md](../architecture/ABSORPTION-DREAM-2026-10-12.md)
- Code: `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_lifecycle.rs`
- Code: `neotrix-core/src/entry/sysops.rs`（`sysops forget`）
- Gate: `plugins/scripts/ops/check_adr_landing.py` · `plugins/scripts/ops/check_capability_liveness.py`
- 外部形状来源: `canmi21/rfcs` `process/2026-1011-{01,10,12}`（CC BY-NC-SA 4.0，**只取设计**）