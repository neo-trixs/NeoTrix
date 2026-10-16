# SIM-66：全链路阶段注册表框架（PROPOSED→GO(框架)）

> SIM-ID: SIM-66。任务：`full_cycle` 17 段实逻辑 P1（阶段注册表 + 默认空实现）。
> 认领/时间盒：NeoTrix agent，单会话。 appetite：只建注册表，不发明业务逻辑。

## 探针（只读，已跑）

- P-1：读 `full_cycle.rs:709-793`（`execute_trade_full_cycle` 17 段全注释 + 状态机推进；
  文件头已诚实标注脚手架，推进失败由 `.ok()` 改 warn）。
- P-2：读 `TradeStateMachine`（`current_phase/completed_phases/context/partial_result/risk_flags`，
  同模块内全可见；`advance` 线性约束）。
- P-3：Solidus checkout 状态机（BSD，已吸收 Round 5）：条件跳步（`if: payment_required?`）、
  `state_changes` 审计、`finalize!` 锁定、整机可替换（`config.state_machines.order`）。

## 证据

- E-1：17 段零业务逻辑——任何"已实现"宣称皆假（文件头警告为证）。
- E-2：三子引擎真实可用（quote/production/finance 各有 engine 方法），缺的是
  FT01→FT17 的编排装配，不是能力本身。
- E-3：Solidus 整机可替换 precedent：注册表即本仓的替换点（默认空 = 现状）。

## 缺口

- G-1：阶段→处理器的注册表缺失——本 SIM 建 `PhaseRegistry` 关闭。
- G-2：17 段实逻辑（每段 FT 需业务规则 + 测试）——17 个后续 micro-SIM，
  每段独立落地（估 Tier 3/段，不在本轮发明）。
- G-3：条件跳步（如 Solidus 免支付单跳过支付段）——待首个实逻辑段落地后加
  `can_advance_to` 条件扩展， hiện tại 线性约束不动。

## 外部方案

Solidus 可替换状态机（注册表默认空 + 整机覆盖点）；本仓 `orchestrator_v2`
的 `decompose_task` 已是任务分解先例（阶段实现可复用其 Worker 形）；
否决：一次性写完 17 段（NTS-A07 禁 big-bang；且无业务方确认规则细节）。

## 落点

- `full_cycle.rs` 加 `PhaseFn/PhaseRegistry`（`run` 返 `None` = 未实现→维持现状推进；
  `Some` = 已实现段执行）。`execute_trade_full_cycle` 每段经注册表查询，
  默认空注册表 ⇒ 行为与现状逐字节一致。
- 现有 `test_state_machine_linear_advance` 即回归锚；新增空表 17 段 `None` 断言 +
  自注册 handler 生效断言。

## 蓝图回写

D-06 流水线索引：全链路加「阶段注册表 `PhaseRegistry` 为唯一扩展点」。

## 放行判定

GO（框架：默认空表零行为变更；实逻辑零发明）。

## 实施记录（2026-10-16）

- `full_cycle.rs` += `PhaseFn/PhaseRegistry` + 7 处 `run_phase` 调用；
  `execute_trade_full_cycle` 默认空表 ⇒ 现状逐字节一致。
- 验证：`full_cycle` **7/7 绿**（线性推进回归锚 + 空表 17 段 `None` + 自注册生效/错误透传）。

## tripwire

- 首个实逻辑段落地时须带该段 micro-SIM（规则出处 + 单测），无 SIM 的段实现视为违规。
- `run` 返 `None` 的段不得宣称已实现（`capability_spec` 不得虚构输出）。
