# SIM-60：shield 策略引擎 permit/forbid 算子 + 事件历史（PROPOSED，待 GO，需先 spike）

> SIM-ID: SIM-60。来源：strands/box `policy.md` + `security.md` 吸收（R4/R5）。
> 状态：**SPIKE-DONE → PARTIAL**（2026-10-15）。
> spike 结论（只读取证）：`EventBus` 具备有序水位 + 可选 JSONL 持久 + 文件回放
> （`nt_core_event_bus.rs:90-251`），L3→总线方向向下（L0）合法；但 (1) `CoreEvent`
> 加变体触 R-P84（总线注记"enum schema untouched"），(2) enforcer 无 bus 句柄
> （`check_all` 多早返点，RAII 探针或单出口包装皆涉构造变更），(3) L4 侧订阅写
> journal 需新契约（NTS-B07 跨层边）。故 emit 侧与消费侧一起仍是 Tier-4，
> **本轮不写码**；设计待上游 bus  owner 合议。误接线（无消费者的发射）比不接更坏。

## 触发

- R4：box 的 permit/forbid 双算子 + budget-as-forbid 装载校验；我方 `ActionPolicy`
  是单表三态 + 单调收紧（已读验 `policy.rs:1-200`），无算子层。
- R5：box 跨工具统一事件历史 + `unless temporal`；我方无事件历史原语。
- R6' 已证实硬约束：shield 决策入 field_journal 将致 L3→L4 依赖倒置（NTS-A04 违例），
  故任何"记录/历史"设计必须走事件总线或接口反转，不许直连。

## 方案方向（spike 回答后再定）

1. spike（只读，≤4h）：`nt_event_bus` 能否承载决策事件（有序？持久？回放？）；
   `shield_core/policy` 调用点普查（谁 decide/evaluate，频率多少）。
2. 若总线可行：Tier 4 实现 = 决策事件 schema（v1）+ L4 侧 journal writer + permit/forbid
   语义文档（先文档后代码）。
3. 若不可行：降级为 R6' backlog（维持现状：log + report，不进哈希链），诚实记录。

## 非目标

- 不做 Dogwood 式规则语言（新语言 = Tier 5，不在本 SIM）。
- 不改现有三态判定语义（单调收紧不变量不动）。

## Tripwire

owner：本窗口；signal：spike 结论（可行/不可行）落盘；date：2026-10-22。
