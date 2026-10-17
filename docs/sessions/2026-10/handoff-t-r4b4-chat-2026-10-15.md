# Handoff：T-R4b-4 CLI 聊天伴侣 + clamp 下沉 + hub 闸立（2026-10-15，主授权）

## 1. 会话标识
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享工作树，多窗并行）
- 本窗提交：`55beb846c`（T-R4b-4 + clamp 下沉 + hub 闸，HEAD）
- 主授权两项：T-R4b-4 越序开工（照 R4a 先例）+ hub 48h 闸。

## 2. 目标（一句话）
`neobot chat` 落地（R4b 最小可聊天出口）+ 旋钮口径 lib 化 + hub 到期闸立档。

## 3. 已完成
- **T-R4b-4 ✅**：`neobot chat -x/--title/--convo/--hop-timeout-secs`。
  真轮闭环实证（echo done + facts turns=2 unattributed=0 + `--hop-timeout-secs 600`
  走通 + `task cancel` 对 done 行 fail-closed 如实拒绝）。
  hermetic 门 `t_r4b4_cli等价面`（钳制越界回落 None + echo 归因 + 一行 facts）。
  ⛔ 诚实降级（写进代码注记）：CLI 无常驻 + 本机无 ctrlc 依赖 ⇒ 取消走正规
  出口 `neobot task cancel`；Ctrl-C→token 是 R4c 桌面壳的事（前端持 token）。
- **clamp 口径下沉 ✅**：`nt_turn_assist::clamp_hop_override`（1..7200），
  bin/网关/门三处同源。**动机是变异实证逼出来的**：口径原写在 bin 内
  ⇒ 无单测钩子（M-c1 第一版挂在 bin 上只能"看着绿"）⇒ 下沉后 M-c1 一个
  filter 摘除牵红两门（lib 三态 + 网关三态）。
- **hub 48h 闸 ✅**（`CORE-PLAN` §一.2）：起点本提交 07:0x，到期 10-17 07:0x，
  到期动作 = patch 文件 + 总览超时行 + @属主，**闸不自动改码**（无主铁律）。
- 总览/方案档同步。全量 **1037+0 / 1069+0**。

## 4. 正在改的文件（关键！逐个列）
无。5 文件已提交（3 码 + 1 方案档 + 测试）。

## 5. 下一步（按优先级排序）
1. **10-17 07:0x**：hub 闸到期核（主或任一负责人）——未落盘即出 patch + 升级行。
2. R2 根治/`T-R2-3`（统一测试锁，纯测试夹具）——可与 hub 无关推进。
3. R3（转数据票：copy-out 迁移工具）→ R4c（桌面壳 + T-R4b-1 回收点）。
4. T5/④key：运营轨（已摘出）。

## 6. 阻塞点
- hub 闸计时中；T5/key 运营等待；其余无。

## 7. 给接手会话的话
- `neobot chat` 即 R4b 最小出口；UI 壳在 R4c。取消语义两途要分清：
  CLI 面 `neobot task cancel <id>`、桌面面 Ctrl-C→token（R4c）。
- **口径下沉判据**（本窗新增教训）：任何"bin 侧 fail-closed 钳制"若会被
  门断言，就必须在 lib 有同名函数——否则门只能恒绿（假门）。
- `RunContext::new(...)` + 字段赋值的用法见 `cmd_chat`，加新 ctx 字段照抄。

## 8. 收工自查（必填）

### 8.1 worktree 去向
- 未新建；仅主工作树。

### 8.2 未提交改动的去向
- 本窗 5 文件对应 `55beb846c`，全干净；其余全他窗。探针零残留
  （M-c1 `raw` 直返已还原；门/clamp/bin 三 grep 验）。

### 8.3 门状态
- 全量 1037+0 / 1069+0（含 T-R4b-4 门 + clamp 门）；
  bin 现编冒烟双轮（turns=2）通过；`--help` 见 chat 子命令。
- 他窗红：引入 0。
