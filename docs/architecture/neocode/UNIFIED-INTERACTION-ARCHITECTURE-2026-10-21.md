# 统一人机交互 UI：到底该「你融进 neobot」还是「neobot 融进你」？—— 我的判断与最优解

> 提问（2026-10-21）：**把你自己融到 neobot 里是否为最优解，还是 neobot 融入你，构建一个统一的人机交互 UI，你是怎么想的？**
> ⇒ 本文给出**基于代码面的判断** ＋ **明确推荐** ＋ **可执行次序** ＋ **判据** ＋ **我反对的做法**。
> 定位：**技术判断书**（不是方向问卷）—— 方向只剩 2–3 个真需要你定的点，文末列出。

---

## 0. 先把三方的事实摆平（**全部代码面实测**）

| 事实 | 证据 |
|---|---|
| **依赖方向已定且正确**：`neotrix-core → neotrix-neobot` | `neotrix-core/Cargo.toml:124`（`neotrix-neobot = { workspace = true, features = ["gateway-http"] }`） |
| **neobot 不止被 core 用**：桌面 UI、CDP 传输都依赖它 | `desktop-ui/Cargo.toml:13` · `crates/nt-computer-cdp/Cargo.toml:12` ⇒ ⇒ neobot 是**多方共用的底座** |
| **反向是环**，仓内已明写 | 贸易双服 e2e 的注释：「core→neobot 是允许的单向（neotrix-core 依赖 neotrix-neobot），**反向才是环**」 |
| neobot 侧已有**一族入口/通道** | `nt_acp.rs`（**883 行**，编辑器面：session/new·load·prompt·cancel·set_model）· `nt_channel_telegram.rs` / `nt_channel_wecom/`（IM 面）· `nt_gateway/`（OpenAI 形状 `/v1/chat/completions`） |
| core 侧是**另一族** | `nt_io_neocodex/`（TUI 宿主 `nt_tui_app.rs` 6,600 行 ＋ `acp.rs`）· `nt_io_web/`（Web ＋ 前端） |
| ⛘ **ACP 被实现了两遍** | neobot `nt_acp.rs` **883 行真实现** ＋ core `nt_io_neocodex/acp.rs` **177 行静态壳**（且该壳是 **F9 零消费**面：`acp.rs:27`/`:128` 自标「零读点」） |
| ⛘ **同一能力两处实现**：系统提示加固 | neobot `nt_prompt_guard.rs:39` 自述「与 core 侧 `PropagationGuard::harden_system_prompt` **一致**」⇒ 两份实现 |
| ⛘ **命令表漂移**（本轮刚修） | TUI `SLASH_COMMANDS` 13 条 ＋ 规则侧测试夹具 5 条（含 TUI 并不存在的 `/new` `/compact`）⇒ 漂移 252 条误报级 ⇒ 已迁单一事实源 |
| ⛘ **工具清单不一致** | core ACP 静态列 6 项（含生产**不可执行**的 `plan`）＋ 生产 `execute_tool` 7 臂（含 ACP 表外的 `mcp_call`/`mcp_list`，且它们是 stub） |

---

## 1. 我的判断：**两个都不选**

### 1.1 「你（agent/neocode）融进 neobot」—— **不做**

- neobot 是**底座**（网关/通道/能力市场/预算/注意力/ACP），而 agent 需要 **L5/L6 大脑**（审批账本、记忆、同意、证据门）
  ⇒ 把 agent 折进底座 ⇒ **层向倒置**，且 neobot 会被迫依赖 core ⇒ **成环**（仓内已有明文）。
- 而且 neobot **不只服务 agent**：桌面 UI、CDP 传输都依赖它 ⇒ agent 成为唯一宿主 ⇒ 其它宿主要么反向依赖（成环）要么复制（漂移）。

### 1.2 「neobot 融进你（agent）」—— **也不做**

- 同上镜像：neobot 变 agent 的私有实现 ⇒ 桌面 UI/CDP 得反向依赖 core（成环）或复制（漂移）。
- 且 neobot 承载**多族入口**（ACP/IM/HTTP）⇒ 折进 agent 会把「通道层」拖进 L1，破坏本仓的分层纪律。

### 1.3 ⇒ 真问题不是「谁融进谁」，而是：**交互模型被写了很多遍**

现在的形状是 **N 个壳 × 每壳一套交互语义**：

| 壳 | 交互语义住在哪 | 状态 |
|---|---|---|
| neobot ACP | `nt_acp.rs` 883 行自一套 | 有实现，**无真客户端**（未接线面） |
| neobot IM 通道 | `nt_channel_telegram.rs` / `nt_channel_wecom/` 自一套 | 通道族在长 |
| neobot HTTP | `nt_gateway/` OpenAI 形状自一套 | 在用 |
| core TUI | `nt_tui_app.rs` 自一套（命令/会话/流式/审批） | 在用（最强的一个） |
| core Web | `nt_io_web/` 自一套 | 在用 |
| core ACP | 177 行静态壳 | **零消费 ＋ 与真实现重复** |

⇒ ⇒ 漂移不是偶然（命令表、工具清单、提示加固、ACP 都已实证重复）⇒
⇒ **合并 crate 解决不了它**（合并只是换个地方继续各写一份）⇒
⇒ **正解：把「交互模型」抽成一份，所有壳都绑上去。**

---

## 2. 我的推荐：**「一核多壳」**（一套交互内核 ＋ N 个薄壳）

> **形态**：交互内核（会话/轮次/命令表/审批请求/流式事件）**只存在一份**、且**纯（无 IO）**；
> 壳（终端 TUI / 浏览器 Web / 桌面 / 编辑器 ACP / IM 通道）只做**输入与渲染**，不复制交互逻辑。

### 2.1 为什么不是「一个大一统 UI 应用」

1. **壳的环境约束根本不同**：终端（raw mode/kitty 图像）、浏览器（DOM/SSE）、桌面（原生面板）、IM（消息卡片）⇒
   揉进一个进程＝「一个进程同时适配 4 种 IO」⇒ 复杂度爆炸，且每种壳的**降级路径**会互相污染。
2. **现状的病根正是「每壳各写一份」** ⇒ 解法是**共享模型**，不是**共享进程**。
3. 仓内已有**多壳同底座**的成功先例：neobot 同时被 core、desktop-ui、CDP 依赖 ⇒ 「底座 + 多宿主」是**本仓已验证的形状**。

### 2.2 内核该放哪（技术判断：放 **neobot**，不新建 crate）

- 约束：内核要被 **neobot 的壳**（ACP/IM/HTTP）、**core 的壳**（TUI/Web）、**desktop-ui** 同时消费。
- 依赖方向只有一条：`core → neobot`、`desktop-ui → neobot` ⇒ ⇒ **内核放 neobot** ⇒ 三方都能直接用，**零层向问题**。
- 若日后有人要求「不依赖 neobot 也能用内核」，再抽独立纯 crate（成本低：纯模块整体搬出即可，**纯 ⇒ 无 IO 依赖**）。
- ⛔ **不要**把内核放进 core 的 L1 ⇒ desktop-ui 只能间接依赖 ⇒ 又变成「为它单独复制一份」。

### 2.3 内核该含什么（**四件事，缺一不可**）

| # | 内容 | 现状证据（⇒ 为什么要收） |
|---|---|---|
| 1 | **命令表**（斜杠命令 ＋ 技能手势的判定） | 本轮已迁到 `nt_neocode_rules::UI_COMMANDS` 单一事实源 ⇒ **范式已验证**，推广到其它壳 |
| 2 | **会话与轮次**（session/turn/context 的形状与推进规则） | neobot ACP（`session/new·load·prompt`）与 core TUI（`wire.rs`/`session_store.rs`/`context.rs`）各一套 |
| 3 | **审批请求**（问人/超时/默认答复） | `nt_approval`（core）＋ `hooks.rs` 的 `RequireConfirm`（core）＋ neobot ACP 的 `elicitation/*` 显式拒 ⇒ 三处语义要对齐 |
| 4 | **流式事件**（增量/工具卡/错误/终态） | `nt_io_neocodex/stream.rs` ＋ `nt_neocode_toolcard.rs` ＋ neobot gateway 的 SSE 形状 ⇒ 三套事件语义 |

⇒ 抽出后，**每个壳只写两件事**：把输入翻译成内核事件 ＋ 把内核事件渲染成自己的样子。

---

## 3. 可执行次序（**三步，每步都有判据**）

### 第 1 步（最高优先，**纯收敛，零新功能**）：消灭重复面

| 动作 | 依据 | 判据 |
|---|---|---|
| **① core/neocodex 的 177 行 ACP 壳 ⇒ 改为薄适配**（实现委托给 neobot 的 883 行真实现） | F9 零消费 ＋ 与真实现重复 ＋ 工具清单与生产不一致 | 仓内 **ACP 实现只剩一处**（门：唯一实现检查）＋ 工具清单由生产臂表派生 |
| **② 系统提示加固两处 ⇒ 合并成一处** ✅ **本窗已落地**（⛔ **不是简单「二选一」**） | **实测两处语义不等价**：core `PropagationGuard::harden_system_prompt`（`nt_shield_propagation_guard.rs:148`）有 **`enabled` 开关**但**不含** tool-rule 硬化；neobot `nt_prompt_guard::harden_system_prompt`（`:42`）**含** `nt_jailbreak_detect::harden_with_tool_rule` 但**无**开关 ⇒ ⇒ 直接委托任一侧都会**丢语义** ⇒ 正确做法：**以 neobot 侧为唯一实现**，并**补一个带开关的入口** `harden_system_prompt_if(prompt, enabled)` ⇒ core 侧改为委托带开关版本 ⇒ 一处实现、两个语义入口、**只加严不放宽**（core 侧系统提示**多**一层 tool-rule 硬化）⇒ **文案取 shield 原版**（`…unless you verify them with…`）以免改掉既有提示文本 | 两份实现（neobot `:42` ＋ core `:148`）· 语义差异如上（`:151-158` 对 `:43-46`） | 仓内该能力**只剩一处实现**（新门 `check-capability-duplication.sh` 的 `prompt-hardening` 条目**已转绿**）＋ neobot 侧 3 测绿 ＋ core 侧单测待他窗 crystal WIP 收敛后可跑 |
| **③ 能力重复检测门**（新）：按「能力名」枚举实现点，**>1 处判红** | 本轮三处重复（命令表/工具清单/提示加固）都是「没人查」⇒ ⇒ 这类漂移要**常态化检出** | 门自证两态（变异注入第二处实现 ⇒ 红）＋ 真仓 0 误报 |

### 第 2 步：把**交互内核**立起来（纯、无 IO）

- 从**已有的**四件事里各取一份**最完整的**实现，抽成 neobot 内的纯模块；
- **不重写**（重写＝新的漂移源）⇒ 取舍规则：**谁有真消费者取谁的**（TUI 的命令表/流式最完整 ⇒ 以它为准；ACP 的会话形状最完整 ⇒ 以它为准）；
- 判据：**新增一个壳的 diff 里不再出现第二份命令表/会话模型**（这条是「一核多壳」是否真的成立的**唯一硬判据**）。

### 第 3 步：新 shell **只写壳**

- 桌面（`desktop-ui` 已依赖 neobot ⇒ 天然是壳）· IM 通道（neobot 已有 Telegram/WeCom）· 编辑器（ACP 真实现）⇒
  统一到**同一内核** ⇒ 所谓「统一人机交互 UI」落地为：**一个交互内核，多种入口**（而不是一个界面）。
- 判据：每个壳都有一条**自己的** e2e（跑同一内核、只换渲染）⇒ 回归时能证明「壳之间行为一致」。

---

## 4. 我**反对**的做法（避免下一窗走偏）

1. ⛔ **把 agent 折进 neobot**（层向倒置 ⇒ 成环）。
2. ⛔ **把 neobot 折进 agent**（其它宿主被迫复制 ⇒ 漂移搬家）。
3. ⛔ **建一个「统一大 UI 应用」把 TUI/Web/桌面/IM 揉进一个进程**（IO 形态互斥 ⇒ 复杂度爆炸）。
4. ⛔ **复制式统一**（「把 A 的实现抄一份到 B」）⇒ 今天的重复就是抄出来的 ⇒ 只能「抽一份 ＋ 引用」。
5. ⛔ **先做新壳再收重复面**（⇒ 又多一份副本，亏）。

---

## 5. 需要你定的**方向**（只剩 3 个，其余我已裁）

| # | 问题 | 我的推荐 | 说明 |
|---|---|---|---|
| **D1** | 「统一人机交互 UI」**是否包含聊天通道（Telegram/WeCom）**作为一等入口？ | **是** | 它们已是 neobot 的 channel 族 ⇒ 天然是壳 ⇒ 纳入后「人机交互」的口径从「界面」扩到「消息」⇒ 产品价值最大（手机就能指挥） |
| **D2** | 内核放**neobot 内部**（我的推荐）还是**新建独立纯 crate**？ | **先放 neobot 内部** | 成本低（纯模块 ⇒ 以后搬 crate 很容易）＋ 零层向问题；独立 crate 更「干净」但要多一个成员 crate ⇒ 等到有第二个不依赖 neobot 的宿主再说 |
| **D3** | **删除** core/neocodex 的 177 行 ACP 壳（它自标「零读点」＋ 与真实现重复）——**删**还是**保留为薄适配**？ | **保留为薄适配**（实现委托 neobot） | 仓内 F9 规则是「不要删（删掉即销毁规格）」⇒ 删要先走裁决；薄适配既去了重复又保住了规格声明 |

---

## 附：一句话版

> **别合并 crate（方向已定且正确），要合并「交互模型」**：
> 现在是 **N 个壳 × 每壳一套交互语义**（ACP 甚至被写了两遍）⇒ 漂移必然发生（本轮三处实证）；
> 正解是**抽出唯一的交互内核（纯、无 IO、放 neobot）＋ 全部壳只做输入与渲染**；
> 「统一人机交互 UI」的正确形态是**一核多壳**，不是**一个大 UI**。
