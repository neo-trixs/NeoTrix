# 熔炼总账：对话流式能力（2026-10-09 · 三源）

> 规则：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1 URL-only / B10.2 熔炼化为已有 /
> **B10.4 记录真伪是唯一硬停**）。取源**零克隆**，全部 `raw.githubusercontent.com` 实拉。
> 入参：`earendil-works/pi` · `Niko1221/Strata` · `liliMozi/showcard`（裸 URL）。

## 0. 真伪与许可（B10.4）

| 源 | 可达性 | 许可（raw 实读 + API 交叉） | 规模 | 熔炼级别 |
|---|---|---|---|---|
| `earendil-works/pi` | ✅ README + `packages/{tui,ai}/README.md` 均 200 | **MIT** | 113,618★ TypeScript | 设计级；⛔ 不搬代码 |
| `Niko1221/Strata` | ✅ README 200 | **MIT** | 18,764★ C++ | **拒**（见 §2） |
| `liliMozi/showcard` | ✅ README 200 | **MIT**（规范 CC BY 4.0） | 17★ JS | 设计级；⛔ 不搬代码 |

## 1. ⛔ 先说**不能做的**（避免对不存在的能力投机实现）

本仓代码里有一处**已写明的边界**（`neobot-root.tsx` 的 `RunSignal` 注释）：

> ⛔ **刻意没有 `delta`/`token` 字段**……发送路径走的是配对核心的
> `POST /v1/agents/run`，那个端点是否支持 SSE **本仓无法验证**
> ⇒ 凭空造一条 token 流就是「对不存在能力的投机实现」。

⇒ **本批不新增任何 token 流。** 那需要先有可证实的能力，本批三源都提供不了。

## 2. 逐源裁决

### 2.1 `earendil-works/pi`（MIT）—— **采纳一条，且已改码 + 建门**

**来源**：`packages/ai/README.md` §「Important notes about partial tool arguments」，
把流式载荷的契约写成七条。**第 6 条**是本批唯一被采纳为判据的：

> At minimum, `arguments` will be an empty object `{}`, **never `undefined`**.

**含义**：SDK 保证「形状最差也还是个对象」⇒ 消费点不必到处判空。
⛔ **而本仓的 `invokeCmd` 只是 `rawInvoke` 的仪表化包装**（`ipc.ts` 自述
「仪表化是**旁路**，不能改变控制流」）⇒ **它不提供该保证**。

**⭐ 本窗的实际代价（不是设想）**：交付前端一天内连中 **7 处**同型 ——
`setConvos(v)` / `.then(setLease)` / `.then(setReceipts)` / `setRuns(v.runs)` /
`setMem(v)` / `.then(setMembers)` / `setAsset(a)` / `setHasMore(page.hasMore)`。
**共同形态：载荷为 `null` 时抛 `TypeError` ⇒ React 树渲染中断 ⇒ 整页白屏，
且界面无任何错误提示。** 其中 3 处已让 `neobot-ui-smoke` / `neobot-check-theme-persist`
长期红（它们长期红而**原因一直不被看见**，直到本窗修好前两处才暴露下一层）。

**⇒ 落地两件**：
1. 7 处消费点全部做形状归一（`Array.isArray` / `?? 具名缺省` / `?.`）
2. **新门 `scripts/ops/neobot-check-payload-shape.mjs`** —— 把该不变式机械化

**门的判据来源与边界**（写清以免日后被当成「类型门」）：
- 它**不判类型**（跨语言 tsc 抓不到），只判「**消费点是否对该载荷做了归一**」。
- 归一手法白名单：`Array.isArray(v)` / `v ?? X` / `v?.` / `?? []`。
- **守卫必须绑定到载荷变量本身** —— ⛔ `if (!alive) return` 是**存活**守卫，
  守的不是载荷形状，门**不认**它为归一（这是门自己第三版的 bug，靠注入测试抓出）。
- **双向敏感度**：7 处注入（去掉归一）全部 rc=1；还原 rc=0。

**门的自身返工（3 版，每版都是注入测试抓出来的）**：

| 版 | 缺陷 | 抓出方式 |
|---|---|---|
| v1 | 只匹配 `setX(v)` **裸变量** ⇒ 漏 `setRuns(v.runs)` | 注入 `setRuns(v.runs)` 竟然判绿 |
| v2 | 固定 **3 行窗口** ⇒ 归一上方有 5 行注释时落到窗口外 | 注入 `setMem(v)`、`setAsset(a)` 判绿 |
| v3 | 「任意 `if (!x)` 都算守卫」⇒ `if (!alive) return` 被误当归一 | 注入 `setAsset(a)` 判绿 |
| v3′ | 归一扫描**排除**了归一所在行 ⇒ 把**正确写法**判红 | 基线跑出假红 `setCaps(v ?? null)` |
| v3″ | 单行形态 `.then((v) => setX(v))` 不在行尾 ⇒ 漏判 | 注入 `setMembers(v)` 判绿 |

⇒ **这本身就是本批第二条可复用纪律**：**门必须先证明自己会红，再去判别人。**
本仓已记过多例「报 PASS 却结构上不可能失败」，这里是反向的同型：
**判据写窄了同样等于没有判据。**

**另两条 pi 机制：记录，本期不采纳**

| 机制 | 出处 | 裁决 |
|---|---|---|
| TUI **差分渲染** + 「在底部时跟随流 / 用户手动滚动后**保持**位置」 | `packages/tui` README 第 3、751 行 | ⛔ **差分**是终端重绘优化，对 React 虚拟 DOM **不适用**；而**跟随/保持**两件**我方 UI 已实现**（`neobot-root.tsx:1199` `pinned` + `chat.backToBottom` 词条）⇒ **强化既有，无缺口** |
| 「Google 不支持 function call streaming ⇒ 仍然发**单个** `toolcall_delta` 携带完整参数」 | `packages/ai` | ⭐ 纪律值得记：**能力降级要保持事件形状统一**，而不是「不发事件」——否则消费端要写能力分支。本仓当前无流式消费端 ⇒ **无消费者，不建**（R-P79） |

### 2.2 `Niko1221/Strata`（MIT）—— **拒**

【实测】README 首段：*"Run a 125-billion-parameter AI model on your own gaming PC"*，
跑 **Qwen3.8-Flash-Next**，NVIDIA/AMD ≥12GB，Windows/Linux，指标是
**tokens/s**（94 / 79 tok/s 写答案、2650 / 2090 tok/s 读提示）。

⇒ 它是**本地 GGUF 推理引擎**，全文与「对话流式能力」无关；
其 tokens/s 是**推理吞吐**，不是流式传输/渲染机制。

⛔ **强行映射就是本仓记过的「关键词误映射」**（无名小仓误映射率 68%，
`ABSORPTION-INDEX-user-urls` 记 47 源错 32）。⇒ **明确拒，不凑数。**

它真正相关的落点是**本地模型档**（`LOCAL-LLAMA-2026-09-28.md` 的 35B@2.5GB 一类），
**不在本批主题内**，且那里已有 `nt_llama.rs` / `Atomic-Chat` / `Edge0` 三源。

### 2.3 `liliMozi/showcard`（MIT）—— **记录，映射到既有资产**

它是**交互卡片规范**（card 即一个网页）+ 参考宿主 + 一致性工具，
**与流式无关**。但它的 `conformance/` 目录形态值得记：

| showcard 机制 | 我方对应 | 判定 |
|---|---|---|
| 卡片文件的**静态检查** | `nt_neobot_ui_wiring.py` 的 4c 工具类守卫 | **强化** |
| **L0 无害性运行**（跑一遍证明无害） | `neobot-ui-smoke.mjs` 的「注入失败仍渲染」用例 | **强化** |
| **注入层（sugar）的等价性矩阵** | ⭐ 直接对应 `nt_partial_json` 的取舍：pi/openui 那套「补齐未闭合字符串」是**渲染用 sugar**，而我方**刻意不补**（消费场景是**执行**工具）—— showcard 用一张**矩阵**把「等价/不等价」显式列出来 ⇒ 值得抄这个**表达方式** | **强化（表达方式）** |
| 探针套件（host probe） | 14 道 UI 门 | **强化** |

## 3. 化为已有的部分（本会话落地）

| # | 内容 | 消费者（R-P79） |
|---|---|---|
| 1 | 7 处 IPC 消费点形状归一 | 交付前端运行时（已实证：修完 smoke/theme 两门转绿） |
| 2 | 新门 `neobot-check-payload-shape.mjs` | CI + 本地；7 处注入双向验证 |
| 3 | 死代码修复（`neobot_core_capabilities` 写在 `return` 之后 ⇒ 从未执行） | 会话头恢复显示「模型 · N 工具」与失败提示 |

## 4. 未做（明示）

| 不做 | 依据 |
|---|---|
| 新增 token/delta 流 | 上游端点是否支持 SSE **本仓无法验证**（`RunSignal` 注释已明写）⇒ 投机实现 |
| 引入 pi 的 TUI 差分渲染 | 对 React 虚拟 DOM 不适用；「跟随/保持」我方已有 |
| 引入 stream 消费端 | 无消费者 ⇒ R-P79 拒绝（事件形状统一那条纪律**只记录**） |
| 搬任一源的代码 | 本仓自持树零 vendored 纪律 |

## 5. 方法论沉淀

1. ⭐⭐ **门必须先证明自己会红**。本窗新门返工 3 版，**每一版都是注入测试抓出来的**
   （漏 `v.runs` / 窗口太窄 / 守卫认错变量 / 排除归一所在行 / 单行形态）。
   ⇒ 「判据写窄了」与「判据写错了」同型，都是**没有判据**。
2. ⭐⭐ **外部 SDK 给的载荷不变式，其价值不在「这条内容」而在「它替谁兜了底」。**
   pi 的 `never undefined` 是因为**它的 SDK 在替所有消费点判空**；
   本仓没有那层 ⇒ 必须把这条**变成消费点的纪律 + 一道门**，否则等于没有。
3. ⭐ **降级也要保持形状统一**（pi 的 Google 案例）：「不支持」应当表现为
   「发一个完整的」，而不是「不发」—— 后者逼消费端写能力分支。
4. ⭐ **拒一个源比凑一个映射更有价值**：Strata 与本主题无关，
   硬凑就是本仓记过的 68% 误映射率那一类。