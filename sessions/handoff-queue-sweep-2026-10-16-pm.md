# Handoff：全队列清扫（2026-10-16 午后，用户指令：依次执行直到完成）

## 本窗提交（7 个，`git show --name-only` 逐个自查通过）
1. `pin-archive` 会话钉选/归档（R3 survey 缺口关闭）
   schema 2 列（CREATE+ALTER 幂等）→ store（set/filter/sort）→ CLI（pin/unpin/archive/unarchive + list --all）
   → Tauri（convo_pin/convo_archive + 投影）→ spike-ui（📌/归档标 + 双按钮）。
   真机验证：pin 置顶、archive 藏列表/`--all` 见、ghost 诚实 Err。探针 `/tmp/pinarc` 已删。
   附带修复：`nt_agent.rs` 按 id 取会话改走 `get_conversation`（归档≠不许续聊）。
   已知交互（未动他窗文件）：`nt_handoff.rs:311` 按 title 查主列表 —— 归档掉
   `handoff:*` 会话后同 handoff 重跑会建重（罕见 + 可恢复，见下）。
2. `safemode` 隔离启动（F1 剩余 + R4d boot concern）
   `NEOBOT_SAFE_MODE=1/true/yes` → `init` 跳读（文件不动）→ 装配快照 `safe_mode` 置标
   → doctor 显形（safe_mode + live/disabled 计数）→ 诊断页徽标。
   真机验证：normal `safe_mode=false live=1 disabled=1` / safe `=true`。探针已删。
3. 计量链真行验证（零代码改动，证据关闭）
   起 llama-server（4B-Q6，--jinja --reasoning off --ctx-size 4096，临时端口18231），
   `neobot run --engine http` 一轮 → ledger 行
   `(in=2967, out=47, cost=0.00047325, measured=1)`，费用数学精确对上
   （2967/1M×0.15 + 47/1M×0.6）。服务 + `/tmp/meter` + 日志全清。
   结论：计量链完整（engine usage → CostPolicy → measured 行）；echo 无行是按设计
   （无用量即无行）；109 未计量 = 全 echo 轮。F4 第一改门仍由 S2 持有。
4. actor 参数化：核验后延期（`main.rs:156` 早有“编身份即造假”结论 + 两处测试
   钉死 `actor=="human"`；members owner 是渠道成员不是桌面身份，混用更假）。
5. Plan 档：`docs/architecture/PLAN-FLOW-DESIGN-2026-10-16.md`（F2 入口条件交付）。
   核心取证：门无库（`gate` 无 store，决议到不了门）；`allow_once` 词表现成；
   Waiting 复用。`parse("plan")` 保持 None，灰项保持。开工需用户先答 3 问
   （决议有效期 / 批人权重 / plan 显形位置），后按 P1–P4 分期。
6. 狗food/S2（上午）：85 行，零否决，首改门关闭（见旧 handoff）。
7. F2/F3（上午）：梯度落地 + 11 技能包入生产库。

## 跨窗项取证（本窗未碰，证据如下）
- T0-1：`lib.rs:23 allow(dead_code)` 已不在（现 forbid/deny/warn）—— 他窗已动。
- T0-2：`nt_review_runner` 已递归（注释写明 2026-10-07 裁定 5A 修）—— 他窗已修。
- T0-4：`node.rs` L2 已分 `l2orchestrator`/`l2world`（塌缩已解）—— 他窗已修。
- T0-3：`apps/.../neobot-root.tsx` 路径已不在（桌面侧在他窗重构中）；
  Rust 侧 `content_omitted` 原样。两边对不上前 (a)/(b) 都不可判 —— 不动。
- R4d 翻转：需双 UI 可跑 + 录制回放 + 翻转拍板（三者皆跨窗/需决策）。本窗切片
  （SafeMode boot）已交付。
- R5：入口 = R4d + R2，链式后置。签署权不在本窗。
- S3：仓内零 slint 依赖；`GUI-DECISION` Slint 触发器未成立。需购买/许可决策 —— 用户拍板。

## 树状态（共享树，他窗活跃）
- 本窗文件提交后全干净；他窗 WIP（`nt_core/handoff/channel_serve/llama/routine` 等
  + 530 文件级 churn + Cargo.lock 5477 行）一律未碰。
- 两次并行 flake 记录：`decision_counters`（旧）与 `init_and_audit gaps`
  （新，demo_echo 全局表竞态，单跑过 + 31/31×3 稳定）。同族：全局表 + 多线程。
- 探针纪律：`/tmp/pinarc /tmp/meter /tmp/skill-probe /tmp/llama-f4.log` + llama 进程全清；
  `TEMP-DOGFOOD` 测试已删（grep 零残留）；变异探针零停留。

## 待用户拍板（3+1）
1. Plan 三问（见设计档 §4）。
2. S3 Slint 订阅买不买。
3. R4d 翻转何时切（需 DSH 侧就绪确认）。
4.（信息）actor 标记：桌面多身份那天再参数化；agent 驾驶行暂读 "human"，
   出处以 `[dogfood]` 会话标题 + 本系列 handoff 分流。
