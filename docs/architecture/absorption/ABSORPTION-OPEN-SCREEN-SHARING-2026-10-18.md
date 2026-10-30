# 吸收记录：`nekohasekai/open-screen-sharing` — Apple VNC/RDP/CoreDevice 栈（user-submitted）

- **记录日期**：2026-10-18 · **入参**：用户直投 URL（B10.1 URL-only 模式）
- **落点**：登记三件 + KB 节点（见 §5）；**无代码落点**（判定见 §4）
- **同批**：`ABSORPTION-AI-AGENT-SKILLS-2026-10-18.md`（同轮另一 user-submitted 源）

## 0. 一句话结论

sing-box 作者的「Apple 系统更好的屏幕共享」：**RFB（Apple VNC 私有扩展）/ RDP / CoreDevice（iOS 调试协议第三方实现）三栈 Go 原生实现 + SwiftUI 客户端**（11 天新仓，当日仍在推）。GPL-3.0 + 名称附加条款 ⇒ **全仓 DESIGN-ONLY、禁抄码**；仓内无 VNC/RDP/远控对物面 ⇒ 判 **对照 ×5 · 强化 0 · 新增 0**，机制全部存档备查。

## 1. 上游取证

| 项 | 值 |
|---|---|
| 仓库 | <https://github.com/nekohasekai/open-screen-sharing> |
| 自述 | "Better Screen Sharing for Apple systems" |
| 语言/体量 | Go（服务端+协议栈）+ Swift（SwiftUI 客户端）；树 427 项 |
| 星/时间 | 226★ · created 2026-10-07 · pushed 2026-10-18（活跃） |
| 许可 | **GPL-3.0**（raw LICENSE 实读）+ **L16 附加条款** `no derivative work may use the name or imply association`；API 报 NOASSERTION 系附加条款所致（以 raw 为准） |

### 1.1 实际读了什么（= absorption-audited 的 read_evidence）

1. `README.md` 全文（平台面 + Roadmap：macOS/iOS App Store 已支持；Homebrew/Android/Windows/Linux 待做）
2. GitHub API 树 427 项（结构：`internal/{rfb,rdp,coredevice,deviceserver,outbox,bgra}` + `libsharing` + `cmd/{sharectl,rdpctl,shareserve}`）
3. `libsharing/session.go`（269 行全）——跨端核心库 API 面
4. `internal/outbox/outbox.go`（全 3.3KB）——出站消息队列
5. `cmd/sharectl/script.go`（读 120 行）——脚本化远控
6. `internal/deviceserver/handler.go`（全）——服务端观察者/事件分发

## 2. 机制表（读码所得，非 README 转述）

| 机制 | 实现要点 | 通用价值 |
|---|---|---|
| **Outbox 高频指针合并** | `pendingMotion` 槽位：新 motion 消息**原位替换**未发出的上一条；非 motion 打断合并（置 -1）；`PushWait` 配 per-message waiter channel；`writeStallLimit=30s`；容量 1 的 `wake` 通道合并唤醒 | 实时 IO「背压 + 合并 + 等待者」三合一的最简样本；未来事件总线/输入采样的参照 |
| **会话回调面** | `SessionHandler` 15+ 回调（状态/帧缓冲/cursor/clipboard/bell/prompt…）；RFB 与 RDP 两实现共用一个 `remote` 接口 | 协议栈↔表现层解耦；「一接口多实现」的边界设计 |
| **带 ID 异步授权提示** | `prompts map[int64]chan int32`：服务器中途要凭证 → 登记 prompt→chan，UI 作答后放行；`nextPrompt` 单调 | HITL 中断通道的并发设计（不阻塞主循环） |
| **协议参数白名单校验** | `rfbOptions`：端口 1–65535、quality/mode 枚举区间、`MaximumFrameRate ∈ {0,30,60}` 三值白名单；`NewSession` 九项前置校验 | 外部入参 fail-closed 范式（与 `scope-guard` 同精神） |
| **远控脚本动词表** | `sharectl` 的 `verb:argument` 行：wait/png/cursor/move/click/scroll/key/keydown/keyup/keycode/type/mode/quality/display… | 若未来做「电脑操控动作面」，此动词分类可直接参照 |
| **观察/控制模式** | `ViewerMode` 为协议一等公民；观察模式收到输入事件 ⇒ 立即 `sessionEnded` | 权限模式做进协议层而非 UI 层 |
| **跨端核心共享** | `libsharing`（gomobile：Go→Swift/Kotlin）+ 薄 SwiftUI 壳 | 与 NeoTrix `uniffi`（Rust→iOS，ios-bridge）同构：两生态同解 |
| **CoreDevice 栈** | lockdown / usbmux / pairing(SRP) / RSD / tunnel + 经 `LocalDevVPN`（或 sing-box `loopback_address`）绕 iOS 调试协议限制 | iOS 设备自动化考古参考（本仓无此面） |

## 3. NeoTrix 对物（grep 实证）

| 检项 | 命中 | 结论 |
|---|---|---|
| `vnc` / `rfb` / `screen sharing` | 仅 2 处子串命中（端口清单 / stealth-net 语境），无 RFB/VNC 语义符号 | **无对物** |
| `mdns` / `bonjour` / `zeroconf` | 仅 stealth-net 字符串级 | 无发现层栈 |
| 远控近邻 | `nt-computer-cdp`（浏览器 CDP）、`nt_act` 动作层 | 面不同（浏览器 vs 整屏协议；动词表可参照） |
| FFI 模式 | `uniffi` 0.28 + ios-bridge | 同构对照（§2 行 7） |

## 4. 判定与红线

- **判定：对照 ×5**（Outbox 合并 / HITL 提示通道 / 参数校验范式 / 脚本动词表 / FFI 同构）**· 强化 0 · 新增 0**。
- ⛔ **红线**：GPL-3.0 + 名称条款 ⇒ **禁抄码**（与 `DroidDeck` / `DmNote`（GPL 档）同处置）。
- **回访条件**（写死，防「以后」变「永不」）：NeoTrix 触及 ① 桌面端远控查看 ② iOS 设备自动化 ③ 高频输入事件总线 任一面时，回读本记录 §2。

## 5. 登记与 KB（实跑收据）

| 项 | 结果 |
|---|---|
| repos.csv | 纯追加 1 行 `user-submitted`（226★/Go/`absorb-2026-10-18#GPL-3.0-DESIGN-ONLY`）；当前 diff `+33/0`（含 batch-20 的 +31） |
| LICENSES.md | 追加「2026-10-18 追加：user-submitted 两源」节（含名称条款原文摘录）；当前 diff `+77/0`（含 batch-20 的 +68） |
| absorption-audited.json | +1 条（`read_level=source`，`landed='-'` + `not_adopted_reason`） |
| KB | `absorb-node --url` → `inserted #0`，id `batch_1792328991_da966bf6b6fe7979`；复跑 `duplicate #0` ✓（持久性）；养料收据 `smelt_node_1792328991_1`（conf=1.00） |


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
