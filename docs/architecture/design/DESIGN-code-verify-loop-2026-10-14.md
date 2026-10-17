# 设计 — 晶体代码编写闭环（E3，P0 设计件）

> 状态：设计先行，实现等 shield 评审＋独立窗口（E 组评测结论）。
> 缺口实证：晶体侧代码能力仅身份层一句公理（`identity.rs:93`
> "cargo check + cargo test before claiming success"），无执行回路；
> `dispatch` 的 Reasoning 回答纵使含代码也只当文本 fuse，无语法/编译/测试校验。

## 0. 目标（一句话）

写码→校验→修复回流，**复用** task_fusion/demands/reflux 现有三段式，
不建平行循环，不碰 `NtLlmAsk` 同步语义。

## 1. 机制设计（-mapping 到现货）

```text
goal（含代码意图）──▶ suggest（既有）
  ──▶ dispatch Reasoning → LLM 产码（既有，不动）
  ──▶ NEW NtCodeVerify::check（默认空实现＝纯文本旧语义，零行为变更）
  │      ├─ 通过 → 正常 fuse（既有）
  │      └─ 失败 → 记 failed[(id, 编译器原文)] → follow_ups"重试子任务"→ reflux
  │         （失败词汇已存在，`RetryFailed` 需求单直接复用）
  └─▶ 代码块抽取＝纯函数（围栏解析，无执行，可单测）
```

- `NtCodeVerify` trait：`fn check(&self, lang: &str, code: &str) -> Result<(), String>`，
  默认实现恒 `Ok`（fail-open 回退旧语义？⛔ 不——默认实现应走"跳过校验并标注
  `unverified`"，调用方把未校验答案降权而非当失败，见 §3 威胁模型）。
- 语言识别：围栏 tag（```rust/python/…）→ 未知语言＝跳过校验（标注）。
- 执行面（P2）：bin 侧实现，落隔离目录＋超时 kill，**复用 `agent-sandbox`
  feature（wasmtime）或 `run_with_timeout` 现货**，不自造沙箱。
- 并发：`dispatch_parallel` 内复用既有线程槽＋`max_concurrent`，不另起池。

## 2. 分阶段

- **P0（本文）**：设计＋挂载点＋威胁模型。验收：owner（shield 窗）书面同意执行面方案。
  - 2026-10-16 补验收形态（上条原文不动）：按签字分级制
    （`docs/architecture/GOV-SIGNOFF-TIERS-2026-10-16.md`）定档执行；
    本执行面属 A 档（默认关＋三列齐＋变异自证），已登记
    `.neotrix/signoff-registry.json#verify-exec-20261015`（2026-10-15T16:30+08:00
    起算，72h 无反对自动生效；旧验收无 SLA 会无限 limbo，故补此形态）。
- **P1（纯，可独立合）**：围栏抽取纯函数＋`NtCodeVerify` trait＋默认实现＋
  `dispatch` 接线（失败进 `failed`）＋单测（抽取/路由/回流三组）。
  估算 +120 行。验收：`cargo test nt_crystal_task_fusion` 全绿＋行为零变更
  （默认实现下旧单测一字不动）。
- **P2（执行，需 shield 评审）**：bin 侧沙箱实现＋超时＋语言白名单（rust/python
  先行）＋冒烟（隔离 HOME，坏代码样本必进重试回流）。
- **P3（生产）**：默认校验在 smelter 开启；`unverified` 降权系数入库可配。

## 3. 威胁模型（先行结论，shield 窗复核）

1. LLM 产码不可信输入：执行面只跑白名单语言、隔离目录、超时 kill、无网、
   只读挂载工作区（写产物另目录）。与 `nt_http` SSRF-guard 同级看待。
2. 降级语义：校验器缺席/超时 ⇒ 答案标 `unverified` 降权参与 fuse，
   **不**当失败（缺验证≠证伪，R-SCAN），**不**当成功（`verified_reply` 纪律）。
3. 共享树：校验写隔离 `tempfile` 目录，不碰工作树（`--only` 归属事故家族）。
4. 配额：校验是同步阻塞项，计入 `max_concurrent` 并发账，不另开。

## 4. 非目标

- 多语言全覆盖（P2 只开 rust/python，白名单外一律跳过＋标注）。
- 生成质量评判（只验"能不能跑"，不管"写得好不好"——后者是 reviewer 域）。
- 改 `NtLlmAsk` 签名（冻结，调用方桥接）。
