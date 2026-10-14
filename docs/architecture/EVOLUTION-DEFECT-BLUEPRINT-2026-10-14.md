# 进化/缺陷蓝图 2026-10-14 — 晶体核心 × neobot × neocode

> 方法：本窗 6 源吸收（stealthprint/proplog/RustSAT-设计/CMU/LH-harness/Toulmin/Pearl）
> 的深度熔炼 + 逐条开码接地（R-GRAN）。凡"已核实"均带 file:line 与复现 grep；
> "提议"与"已核实"分开写，禁止混排。
> 配套吸收台账：`ABSORPTION-CRYSTAL-INFERENCE-2026-10-14.md`。

## A · 深度熔炼出的 5 条核心建议（跨三域通用）

1. **已验证态才配当状态**（LH 主循环实测）：管理者自证完成一律打回；终局回复只答已验证态。
   落点：晶体 `is_clean_complete`+`verified_reply`（已落）；neobot/neocode 同理（见 E-B1/E-N1）。
2. **证据不足如实报未知，不报否定**（stealthprint 不确证 + proplog v2 假阴性自白）：
   `Saturated`≠不蕴含；撞界≠不蕴含；`skipped_inconclusive` 独立计数。
3. **口径分离再融合**（noisy-OR vs 投票权重）：链内演绎用 min（保真），链间独立支撑用
   noisy-OR，共识排序用求和。三者混用即错，本窗已在注释里立约（`nt_fuse_confidences`）。
4. **建成≠接线**（2026-10-09 血泪）：每个新能力必须点名生产消费者，否则记 design-only。
   本轮偿还：`nt_contradiction_hits`→蒸馏、`verified_reply`→待 TUI/CLI（E-C2 未还）。
5. **慢层只收无抗辩知识**（Toulmin）：L2 知识层/千条 retention/压缩检查点三处，
   涉争内容暂缓或降级，本轮晶体已落（`skipped_contested`），neocode 未落（F-N1）。

## B · 晶体核心

### 进化（按序）

* **E-C1 关闭蒸馏开环（HIGH）**：`suggest()`（`nt_crystal_task_fusion.rs:292-340`）
  只读 successes/theories/episodes，**从不读 `knowledge.patterns`**
  （`grep patterns task_fusion.rs` 零命中，已核实）⇒ 对话蒸馏写-only。
  改动：高置信 distilled pattern（`theory_origin=distill:*`, conf≥0.8）进入候选，
  provenance 记 `Pattern:<id>`。验收：种子一条 distilled pattern，断言 subtask 列表受影响。
* **E-C2 `verified_reply` 接调用点（HIGH）**：现零调用（`grep verified_reply` 仅定义+测试）。
  接 `ntcode` 对话渲染与 `nt-crystal-serve` 回复面。验收：Stalled/MaxRounds 输出含"未完成"。
* **E-C3 `premise_necessity` 等价重构（LOW）**：`nt_awaken_loop.rs:315` 逐条剔除重验，
  其 delta 即 `nt_intervention_effect`；3 行改动，需树绿测试护航。待树绿。
* **E-C4 反事实生成器去模板化（MED）**：`nt_cross_source.rs:405-436` 逐行读后定级
  （本次只列到函数级，未逐行验 → 记提议不记缺陷）。

### 缺陷（已核实）

* **F-C1 蒸馏开环**（同 E-C1，HIGH）。
* **F-C2 `reason()` 五型仍是模板字符串**（`consciousness.rs:671-781`，已读）：
  deduce/induce 无有效性校验；缓解项是新的 `nt_forward_chain`，但 `reason()` 未路由过去。
  改动面大（调用方众多），记提议：演绎型经前向链重跑，不一致则降置信。

## C · neobot（crate 全量 grep 接地）

* **F-B1 全 crate 零 `confidence` 字面（HIGH，已核实）**：操作员看不到模型置信/校准，
  与晶体 `[src:]` 标注体系断裂（HTTP 边界丢provenance）。
  改动：`nt_core.rs` 响应透传 `confidence/calibration/model`；通道输出保留 `[src:]` 前缀。
* **E-B1 终态词汇跨边界（MED）**：`nt_core.rs:58/1040` 的 `status` 是传输层
  （`status:"done"`=HTTP 做完），无 Converged/Stalled/follow_ups 概念（grep 已核实）。
  改动：终态字段 + 非 Converged 时 neobot 侧明示未完成（调用 `verified_reply` 语义）。
* 提议（未逐行验，不记缺陷）：`nt_engine.rs` 正施工（E0407），其稳定后再对 `EngineAdapter`
  做置信透传审计。

## D · neocode（模块头吸收体例下继续）

* **F-N1 retention 状态盲（HIGH，已核实）**：`nt_neocode_retention.rs` 零
  verified/status/success 字面 ⇒ 失败 run 与已验证 run 同等保留，违背 LH checkpoint 纪律。
  改动：run 记录加 `verified:bool`（schema 演进，老行默认 false），`retain_tail`
  优先 verified；脏行/超大行纪律保持（已有 `should_skip_line`/`accept_record`）。
* **E-N1 compact 留已验证摘要（MED，已核实缺口）**：`nt_neocode_compact.rs` +
  `nt_neocode_replay.rs` 零 verif/audit/calibrat 命中 ⇒ 折叠丢弃"哪些是已验证的"。
  改动：`CompactPlan` 加 `verified_summary` 槽位，replay 恢复时优先回放它。
* 体例：沿用 `nt_neocode_gate.rs` 的吸收表头（上游机制|原文锚点|本模块符号 + CODE-ENFORCED 标注）。

## E · 本轮已偿还 / 未偿还对照

| 项 | 状态 | 证据 |
|---|---|---|
| 前向链/noisy-OR/归结/干预量 | 已还 | 知识层 15/15 绿（2026-10-14） |
| 蒸馏 v2 + 审计门 + 涉争暂缓 | 已还 | 对话层 355/355 全树绿（含本窗 18） |
| format! 96 阻塞 | 已还（他窗物） | 32 文件 commit `11f4284a4` |
| E-C2/E-C3/E-C4/F-C2/E-B1/F-B1/F-N1/E-N1 | 未还 | 待排期；E-C3 需树绿 |
