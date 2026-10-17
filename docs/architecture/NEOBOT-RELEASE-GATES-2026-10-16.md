# neobot 成熟发布门矩阵（2026-10-16，本窗实测口径）

> 定位：回答“成熟发布怎么实现”——发布 = 下表全部出口关闭 + 通用六门常绿。
> 本表只存判据与指针，不存快照数字（指针守恒；数字只信干净检出）。
> 阶段定义正典：`NTH-DSH-REPLACEMENT-ROADMAP-2026-10-13.md` §4–§7。

## 1. 阶段出口（R0–R6）

| 阶段 | 出口判据 | 状态 2026-10-16 | 余量/归属 |
|---|---|---|---|
| R0 地基 | 未鉴权 401 + 门框架可录制 + DSH_HOME map 落文档 | ✅ 关 | — |
| R1 推理收口 | 审计证 100% 轮经 nth + 等效回放电池 | ✅ 关（7 天窗口依用户令取消） | — |
| R2 能力 | 每能力一扇等价门；缺契约调用 fail-closed | ✅ 脑侧关 + **桥替换关**（2026-10-16：`dsh_file_*` 经 Harness 整条删除，本地直读重建 `NEOBOT_DSH_HOME` + jail/预算同律；`nt_dsh_capability` 模块删，8+2 测试随行为同删，往返/越界/缺件/未设根门新立）；**根治关**（hub `b7717d4a4` + 元门 13/13）；会话真实抽样待 DSH_HOME 料 | 桥 parity 门不再立项（对比对象无生产消费者） |
| R3 迁移 | dry-run 报告 + 会话回放一致；默认 D3-B | ✅ 工具关（`neobot import scan/run/verify`，`nt_dsh_session`/`nt_dsh_import`） | 回放抽样待真实 DSH_HOME 料 |
| R4a 只读伴侣 | UI 等价门 + 真机验收 | ✅ 开工（tasks_recent/task_steps + viewer） | 录屏用例待设备 |
| R4b 聊天 | 同上 | ▶️ 后端齐（wait 端点/跳旋钮/流式取消/Plan P1–P4 本窗落） | 录屏用例待设备 |
| R4c 审批 parity | 队列行内展开 + 三端可批 | ▶️ 后端+Tauri+spike-ui 齐（P3）；**CLI 审批面缺**（`bin/neobot.rs` 无 approvals 子命令）→ 他窗 SIM-68 WIP 落盘后执行（同文件禁并行） | 本窗已定点，待文件干净 |
| R4d 切流 | 零 UI 请求打 Harness（审计为证）+ UI 等价门 + 真机 | ⏸ DSH 侧就绪 + 录屏门 + 设备，三料待齐 | 非本窗 |
| R5 退役 | 连续 1 版本无 Harness 进程 | ⏳ R4d 后 | — |
| R6 收尾 | 无 `dsh-*` + 体积/启动不劣化 + 全量绿 | ⏳ R5 后 | — |

## 2. 通用六门（每阶段出口必备，路线图 §4 通用门）

| 门 | 本窗可执行验证 |
|---|---|
| G-UNIT | `cargo test -p neotrix-neobot --lib`（本窗 1131+0，干净检出口径以 CI 为准，主树有他窗 WIP 时不照抄数字） |
| G-MUT | 新门自带变异叙述（本窗 R2/Plan 门注释内均有“改 X ⇒ 红”；`--selftest` 模板见 AGENTS.md 新门立规） |
| G-LIVE | 传输/鉴权改动才触发；本窗零触碰 |
| G-DOOR | 等价门框架（R0 已交）；R2 脑侧门逐扇落 |
| G-ROLLBACK | `NEOBOT_NTH_DRIVER` / `NEOBOT_CAP_<name>` / `NEOBOT_UI` 开关矩阵（路线图 §7），开合实测随翻转做 |
| G-NO-REGRESS | DSH 全量 + 桌面 targeted —— Tauri 全量曾被他窗 `nt_crystal_dialogue.rs` 拦过（后自愈）；跑前确认他窗文件干净 |

## 3. 关键路径（决定发布日期的三件事，按依赖序）

1. **R2 桥侧录制体**（Harness/DSH 资产，非本窗）→ 桥能力等价门开工前提。
2. **R4d 三料**：DSH 侧就绪（他窗）+ R4c 录屏门（设备）+ 真机验收（设备）。
3. ~~hub 落盘~~ ✅ 关（`b7717d4a4` 已合流，13/13 复验绿）→ R2 根治关闭；market 收口待 parity 门。

## 4. 本窗可独立推进（零外部依赖，已排期）

- [x] Plan P1–P4（批→门→审→显，全链 e2e）
- [x] R2 脑侧：web / computer / pdf / qwen / dsh 缺参（本窗落）
- [x] computer 真后端接线（2026-10-16 夜）：`CdpTransport` 口早有，`nt-computer-cdp` 传输早有，差的只是生产注入——已补工厂注册表（默认 Noop 逐位不变）+ 传输单例（同浏览器复用）+ Tauri 叶子注册（env 双门）；CLI 因包环禁令恒走 Noop（诚实，另见吸收档 §D owner 判据）
- [x] 发布三令：录制契约（`PARITY-RECORDING-CONTRACT`）/ R4c 用例规约（`R4C-SCREEN-CASES`，A1–A4/B1–B3/C1–C3）/ R4d 翻转令（`R4D-FLIP-ORDER`，三查+逃生舱）
- [x] R2 根治改判关闭（hub 13/13 复验）
- [x] F3/F4/F5 复核销账
- [ ] R2 脑侧残：`set_turn_status` 已有；`sidebar` 注册表层已全（薄透传不重复造门）
- [x] CLI 审批面关（`d8b885819`：`approvals list/show/approve/deny` + 同后端 helpers + 2 单测，bin 12/12；同文件 SIM-68 六行系他窗 WIP，原样夹带已在提交说明中声明）
- [ ] Dogfood 续跑（等真实使用信号，不注水）
- [ ] Dogfood 续跑（85 行基线，S2 保持关闭等真实 override 信号）

## 5. 非目标（本表不回答）

- Slint 触发器未到不加依赖；key 到后填 toml（零接线活）；T5 真机/T9 点亮等设备；
  数字口径争议一律回干净检出，不在本表吵。
