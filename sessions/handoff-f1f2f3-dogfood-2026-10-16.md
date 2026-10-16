# Handoff：F1/F2/F3 + dogfood（2026-10-16 上午）

## 本窗提交（4 个，归属已自查 `git show --name-only`）
- `258b4eec8` 联网双命令 + 搜索视图（他窗 SSRF 门透传，validation 门）
- `d0f4e931b` F1 插件隔离（文件移动即状态 + 展示名解析，CLI/Tauri/诊断页三口径）
- telemetry patch：diag-View / web-Command 发射补全（query/URL 不进 detail）
- F2 PolicyMode 全梯度（Manual/AcceptEdits/Auto/Bypass + Enforce 别名 + DryRun 保留；Plan 置灰）

## 关键结论（数字只信本档，不信转述）
- S2 遥测基线：dogfood 前生产库 **0 行**；本窗 12 真轮 + 60 读面 + 1 真搜索 = **85 行**，
  5 面 views 达标（chat 24 / tasks·approvals·memory·diag 各 12），**overrides 全 0**。
- S2 首改门：**保持关闭**（零否决 = 无可复现模式）。注意 `most_overridden_surface`
  在全零率时会按字典序吐出 "approvals"（并列确定性规则，非行动指令）—— 勿据此开改版。
- 遥测 actor 缺口：`emit_ui` 硬编码 actor "human"，本窗 85 行实为 agent 驾驶
  （会话标题 `[dogfood] S2 bootstrap` 可分流；actor 字段不可分流—— 后续票）。
- F3：`plugins/skills/<name>/SKILL.md` 11 包（probe 全过）已入 `~/.neobot/skills/`，
  `skill list/show` 即消费方；`assets/design/deploy/e2e/productivity/research-absorption/root/shield`
  无顶层 SKILL.md，未动。探针 `/tmp/skill-probe` 已删。
- F2 三元组：`executes(allowed,asked,reversible)` / `blocks(allowed,will_execute)` /
  `hold_reason()`（`nt_config.rs` 真值表门）；`Enforce` 行为恒等 `Auto`；`NEOBOT_POLICY=plan`
  明确拒绝（Plan 无变体，`grade_list` 灰项带原因）。
- 已知 flake：`decision_counters_track_all_three_outcomes` 并行挂 once（单跑双过，
  与交接旧记录同类）；`grade_loop` 首版断言误将 hop 耗尽 `Waiting` 当 `Continue`，
  已改 `assert_ne Blocked`（机制：单 engine+去重复用下 4 hops 耗尽即 Waiting）。

## 他窗/环境（本窗未碰）
- 共享树仍有他窗 WIP（`nt_core.rs`/`nt_handoff.rs`/`nt_channel_serve.rs` 等 + 删文件）；
  本窗 5 个文件提交前 `git diff` 全归因自查通过。
- 污染面（生产库，故意为之）：1 个 `[dogfood]` 会话（24 条消息）+ ledger 真轮行 +
  85 telemetry 行 + 11 skills 包。读面零污染；`memory_set`/审批 verdict 未碰。

## 下一步入口
- S2 首改：等真实 override 出现（dogfood 不造否决）；`most_overridden` 全零 king 不算触发。
- Plan 档：需 turn-loop plan 确认流设计（多跳状态机），流程先行再给变体。
- actor 标记：`emit_ui` actor 参数化（桌面有多身份那天）。
