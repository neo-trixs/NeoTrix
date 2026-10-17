# Handoff：neobot 运行时 + Tauri 壳成熟度清扫（2026-10-16 晚，本轮收尾）

> 继 `handoff-queue-sweep-2026-10-16-pm.md`。本窗把 neobot 从「桌面伴侣原型」推到 U1-U7 事实完成，
> 并把 U8 数据面剩余三项（storages/presets/skills）记账为 R3 后续票（已关闭，有数据凭格式重开）。

## 本窗提交（按时间倒序，`git log --oneline` 可查，逐个 `--only` + 归属自查）

1. `docs(absorb)`：open-claude-ui（MIT raw 实证，3 确认 + 1 观察，零代码）
2. `docs(absorb)`：deepseek-bot（MIT raw 实证；effort 延期有据；pins/用量/凭据强确认）
3. `docs(absorb)`：qqcli（FTS5 trigram 消息全文搜索落账；4 条实测教训）
4. `docs(absorb)`：code-comments（无 LICENSE，只取设计；3 确认 + 1 观察）
5. `feat(search-ui)`：`convo_search` 读面 + `convo_search_at` 内核 + 聊天搜索框（缺库空不建库；命中跳会话；19 绿）
6. `feat(context-marks)`：`convo_context_marks`（trim/degrade 计数；cost 聚合加两键；聊天成本行显形；1124 绿）
7. `feat(parity)`：供给↔注册表全量逐字对账门（开火即擒 dsh 双描述漂移，已对齐；P2 单源就绪）
8. `feat(engine-select)`：聊天引擎可选（NEOBOT_ENGINE=echo/http/opencode；回执加 engine；http/opencode 注入记忆+技能上下文；确定性单测；阻塞于他窗 `nt_crystal_dialogue.rs` 花括号修复后补编译）
9. `feat(tokens+ui)`：CDS 令牌熔炼（CLAY_600 陶土橙 + Surface 0-3 阶梯进入 nt-design-tokens primitive/theme；L1 门长度 20；漂移门 20 色零漂移）+ spike-ui 流式图钉 150ms 冷却（nt_motion 常量消费）
10. `feat(skills-prompt)`：技能索引进 HTTP 系统提示（OpenUI 库→提示熔炼；memory 同构注入；1114 绿）
11. `feat(evolve)`：`neobot evolve status` S2 只读眼（模式表 + 否决之王 + 首改门态；生产 85 行实测门关）
12. `feat(plugin-install)`：`neobot plugin install`（skill install 同构；坏包/重名/自装拒；真机验证）
13. `feat(pin-archive)`：会话钉选/归档（schema + store + CLI/Tauri/UI 四口径；真机验证 pin 置顶/archive 藏列表 --all 见）
14. `feat(safemode)`：`NEOBOT_SAFE_MODE` 隔离启动（跳读插件 + 装配快照置标 + doctor 显形 + 诊断页徽标；文件不动）
15. `feat(f2)`：PolicyMode 全梯度（Manual/AcceptEdits/Auto/Bypass + Enforce 别名 + DryRun；三元组真值表 + e2e 四案；doctor/快照/设置页五档生产接线）
16. `feat(telemetry)`：diag-View / web-Command 发射补全；dogfood 85 行（12 真轮 + 60 读面 + 1 真搜索），5 面达标，零否决 ⇒ S2 首改门保持关闭
17. `feat(f1)`：插件隔离（文件移动即状态 + 展示名解析，CLI/Tauri/诊断页三口径，往返门）
18. `feat(net-ui)`：联网双命令 + 搜索视图（透传他窗 SSRF 门，空输入/私网本地拒，validation 门）

### 未提交（阻塞中，非弃用）

| 文件 | 内容 | 阻塞原因 |
|---|---|---|
| `src-tauri/src/main.rs` | 聊天引擎可选（`resolve_chat_engine` + 确定性单测） | 他窗 `neotrix-core/src/l5_cognition/nt_crystal_dialogue.rs` 持续改动（mtime 持续更新，`cargo check` 报花括号错误），不碰；等他窗愈合后补编译+测试再提交 |
| `spike-ui/index.html` | 状态行加 engine 显示（与上同提交） | 同上 |

- 他窗 WIP（`nt_core/handoff/channel_serve/llama/routine` 等 + 530 文件级 churn + Cargo.lock）：一律未碰。
- lib 侧 `cargo test -p neotrix-neobot --lib`：1124 绿（不受他窗影响）。
- 已知 flake：`decision_counters_track_all_three_outcomes`（并行挂，单跑过）、`tool_loop_runs_bash_then_done`（服务时序，单跑+重跑过）、`nt_trade_routes::routes_shape_invariants`（他窗未入库新文件，非 flake，未碰）。

## neobot 成熟度现状（对照 U0-U8 / U8-PARITY）

| 阶段 | 状态 | 证据 |
|---|---|---|
| U0 设计冻结 | ✅ 完成 | nt-design-tokens 11 primitive + CLAY_600 + Surface 0-3；motion/shape/space 全锁死；漂移门 20 色零漂移 |
| U1 壳与导航 | ✅ 完成 | Tauri 壳 + sidebar 三槽 + 命令面板 + `get_surfaces` 装配接线 |
| U2 会话流 | ✅ 完成 | 气泡 + 流式（delta/done 事件）+ 图钉 150ms 冷却 + ETA（聊天成本行）+ composer + IME 双锁 + 取消 |
| U3 审批卡 | ✅ 完成 | findings + decisions + 三命令 + 卡 UI；拒收/缺行/非法全红门；deny≠失败展示 |
| U4 模型与成本 | ⚠️ 部分 | 端点增删改 ✅；模型搜索 ✅；单会话 token/模型/缓存占比 ✅（convo_cost）；compact 指示 ✅（trims/degraded 水位）；**reasoning-effort 记忆 ❌ 延期**（provider 无 effort 字段，HTTP wire 无 effort 参数位；需 wire 参数位先行，见 DeepSeekBot 吸收档 §2） |
| U5 记忆与任务 | ✅ 完成 | 记忆单页（读/改/删/关）+ 子代理拓扑（tasks parent_id）+ routines 补跑 + SQL 租约恢复 + 10 连败自停（`FATIGUE_LIMIT: 10`） |
| U6 设置与系统 | ⚠️ 部分 | 声明式卡片 ✅（settings_snapshot + policy_grades 五档）+ Safe Mode ✅（隔离启动）+ 诊断页 ✅；**脱敏日志导出 ❌**（nt_audit::redact_detail 已有，无导出命令，记账延期）；**i18n ❌**（无翻译体系，记账延期） |
| U7 进化第一圈 | ✅ 完成 | 遥测发射全覆盖 + `neobot evolve status`；生产 85 行，零否决，首改门关（有机流量待积累，门保持关闭） |
| U8 切流 | ⚠️ 部分 | UI 切流事实完成（本仓 UI 从未向 Harness 发请求）；**数据面差 storages（projcache 不迁）、presets∅、skills∅** → R3 后续三票（已关闭，有数据凭格式重开）；R5 退役令不在本窗 |

## 待用户拍板（4+1，按优先级）

1. **Plan 三问**（`docs/architecture/PLAN-FLOW-DESIGN-2026-10-16.md` §4）：决议有效期（TTL vs 重启即失效）/ 批人权重（多身份前任何人 approve 即等权）/ plan 可见位置（审批队列行内展开 vs 独立页）。答完按 P1–P4 分期建（P1 提案归档已可实施）。
2. **S3 Slint 订阅**：买不买。仓内零 slint 依赖；`GUI-DECISION-2026-10-15.md` 触发器未成立。不买则 Tauri 留任为唯一渲染器，S3「第二后端像素级对照」永不触发。
3. **R4d 翻转时机**：SafeMode boot 本窗已交付；翻转需 DSH 侧就绪确认后才能签 R4d 出口。
4. **联网能力跟进**：他窗域（nt_web/fetch 已落后端，spike-ui 搜索视图已透传）；产物级联网（模型 key、/models 池子）需他窗继续。
5. **effort/i18n/脱敏导出**（U4/U6 剩余）：无 wire 位/无翻译体系/无导出命令，记账延期，等产品需求触发。

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
```

- 本会话新建 worktree：无（0 个，无需 prune）。
- 主树 629 处未提交：他窗共享树状态，本窗未动其中任何文件（每次提交前 `git diff` 按文件归因，`--only` 按文件提交，`git show --name-only` 自查；`nt_worktree_gate.sh check` rc=0）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `src-tauri/src/main.rs` | 聊天引擎可选 + engine 回执字段 | ☐ 待他窗 `nt_crystal_dialogue.rs` 愈合后补编译+测试再提交 |
| `spike-ui/index.html` | engine 状态显示（与上同提交） | ☐ 同上 |
| 他窗全部 WIP（`nt_core` 等 6 文件 + 530 文件级 churn） | 与本窗无关 | ☐ 不碰（不在本会话文件列表内）|

### 8.3 门状态

- `nt_worktree_gate.sh check`：exit code 0。
- `cargo test -p neotrix-neobot --lib`：1124 passed，0 failed（最后一次全绿跑；`nt_trade_routes` 他窗挂测不碰）。
- `cargo test --bin nt-spike-shell`：19 passed（搜索/流式/设计页面提交时）。
- Tauri 全量 `cargo check`：红（因他窗 `neotrix-core/.../nt_crystal_dialogue.rs` 未愈合的花括号错误，非本窗引入）。
- 分层/命名门：未跑（无结构性改动，改动限既有文件内加法）。

### 8.4 交接章

- 本文件写完后已执行 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp`，sidecar `.attest` 已生成；改后重 stamp。
