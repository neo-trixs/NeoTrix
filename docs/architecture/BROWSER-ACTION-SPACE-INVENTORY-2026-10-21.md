# 浏览器动作空间清单（2026-10-21）

> **触发**：批次 23 熔炼报告的 R4（「浏览器动作空间改「表内下标」——先出清单，再分批接」），
> 见 `docs/sessions/2026-10/handoff-batch23-smelt-2026-10-21.md` §5 第 3 条；
> 台账条目 `TODO.yml` 的 `evo04-browser-target-id-wiring`。
> **取证方式**：动作词表逐条读 `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/types.rs`；
> 生产调用方用 `rg` 无截断枚举 + 计数；**否定断言（零消费者/零构造点）一律带对照探针**
> （`plugins/scripts/ops/rg_reliable.py`，复跑命令见 §7）。
> **快照纪律**：本文数字与行号为 2026-10-21 实测；他窗并发改动会使个别行号漂移，判据以复跑为准。

---

## 0. 结论先行

1. **动作总数 27 条**（`types.rs:16-77` 的 `BrowserAction` 枚举），按入参形态分三组：
   **元素目标形态 11 条**（入参含 CSS selector，或已是元素序号）、
   **非元素目标形态 6 条**（URL / 文件路径 / JS 源码）、
   **浏览器级形态 10 条**（截图、正文、滚动、打印、等待、翻页、标签页，无元素目标）。
2. **覆盖判定**：**能 4 条**（Click、Check、Uncheck、SubmitForm）、**部分能 10 条**、
   **不适用 10 条**（本来就没有元素目标）、**不能 3 条**（SaveState、LoadState、ExecuteJs）。
3. **模型输出直接变成 selector 的现场只有一处收敛点**，但是是全仓唯一的：
   `neotrix-core/src/l1_action/nt_io/nt_web_tools.rs:162`（`Click { selector }`）、
   同文件 `:168`（`Type`）、`:179`（`GetText`）——三处都把调用方给的字符串原样塞进动作。
   两个模型面（`entry/nt_mcp_server.rs:200` 的 MCP `web_act` 工具、
   `bin/nt_crystal_serve.rs:2193` 的晶体 `web_act` 算子）都汇到这一个函数。
4. **17 条动作在生产侧零构造点**：只有引擎分发臂（`engine/nt_cdp.rs`、`engine/nt_http.rs`、
   `engine/nt_session.rs`）与单测在用，生产侧没有任何调用方构造它们（枚举与计数见 §2 表格、§7）。
   ⇒ 改这 17 条的动作形状不会破坏任何现存生产行为。
5. **表内下标用「元素 id」而不是 bbox 序号**：本仓快照不含几何信息
   （`types.rs:293-303` 的 `PageSnapshot` 无 bbox 字段），表内 id 是 `L<n>`（链接序号）
   与 `F<fi>#<li>`（表单序号＋字段序号），且必须配 `snapshot_seq` 做新鲜度校验
   （`nt_snapshot.rs:134-143` 的 `SingleOp` + `:156-165` 的 `bind`）。
6. **本轮落地**：只做了「表外 id 明确报错」这一最小一步（`nt_snapshot.rs:17-71`），
   动作本身改下标**留到批次 2**（需要改引擎目录的文件，本轮硬约束禁改），逐条批次建议见 §5。

---

## 1. 现状：入参形态与模型面

### 1.1 三种入参形态

| 形态 | 含义 | 条数 | 危险面 |
|---|---|---|---|
| 元素目标形态 | 入参含 CSS selector，或已是元素序号 | 11 | 模型输出直达页面：CDP 侧 `page.find_element(selector)`（`engine/nt_cdp.rs:491`）、Http 侧 `Selector::parse(selector)`（`engine/nt_http.rs:175`） |
| 非元素目标形态 | URL / 文件路径 / JS 源码 | 6 | 任意 URL、任意本地路径、任意脚本 |
| 浏览器级形态 | 无元素目标（截图、正文、滚动、打印、等待、翻页、标签页） | 10 | 数值可钳制（`Sleep` 已钳 ≤60s，`types.rs:61`）；`SwitchTab { index }` 已是下标形态 |

### 1.2 模型面在哪（两处，汇到一处）

| 入口 | 判据 | 说明 |
|---|---|---|
| MCP 工具 `web_act` | `entry/nt_mcp_server.rs:64-76`（工具 schema）；`:200-206` 取参 | schema 明写 `"selector": {"type": "string", "description": "CSS 选择器（click/type/text 用）"}`（`:72`）——模型被直接要求产出 CSS 选择器 |
| 晶体薄客 `web_act` 算子 | `bin/nt_crystal_serve.rs:1645-1668`（JSON 解析）；`:2184-2194`（执行） | `selector` 从 JSON 原样取（`:1661`） |
| 收敛点 | `l1_action/nt_io/nt_web_tools.rs:64`（`web_act_blocking`） | 两个模型面都调它；`:162`/`:168`/`:179` 把 selector 塞进 `BrowserAction` |
| 文件驱动面（非模型） | `entry/browse.rs:201`（`browse-act` 读 JSON 动作数组） | 27 条动作里任意一条都能从文件进来（形状不设防，但来源是本地文件而非模型） |

### 1.3 已经存在的本地判据（可复用的原型）

| 判据 | 判据 file:line | 说明 |
|---|---|---|
| selector → 表单字段名 | `engine/nt_session.rs:558-595`（`resolve_fill_key`） | 在会话快照的 HTML 里按 selector 找元素，取其 `name` 属性当待填键；找不到就回退 selector 原文 |
| selector → 链接 href | `engine/nt_http.rs:165-197`（Http 的 `Click`） | 先试 `a[href]{selector}`，再退回裸 selector 且只认 `<a>`，取 `href` 后导航 |
| id → 目标存在性 | `nt_snapshot.rs:63-71`（`resolve`，本轮改为返回 `Result`） | 只做成员判定，不解引用 |

⇒ 这三条说明：**本地判据的原料（快照）已经在手**，缺的是「模型给下标而不是 selector」这一层接线。

---

## 2. 逐条清单（27 条）

判定口径：

- **能**：动作的目标可由快照表内下标唯一确定；模型只需给下标，真实动作由本地代码解引用。
- **部分能**：目标可由下标确定，但动作还有另一个入参仍是自由文本，或表里只覆盖部分元素类别。
- **不适用**：动作本来就没有元素目标（截图、翻页、等待、滚动）。
- **不能**：目标本质不是页面元素，或模型输出直接成为可执行代码。

「生产构造点」= 非引擎目录、非 `policy.rs`、非单测处的 `BrowserAction::<变体>` 出现处；空表示生产侧无人构造该动作。

| # | 动作 | 入参形态 | types.rs 行 | 覆盖判定 | 表内下标指向 | 生产构造点 | 批次 |
|---|---|---|---|---|---|---|---|
| 1 | `Navigate { url }` | 自由文本 URL | 18 | 部分能（限定为表内链接时目标确定） | `L<n>`（链接 href 决定目标 URL） | 3：`entry/browse.rs:119`、`nt_web_tools.rs:129`、`:274` | 3 |
| 2 | `Click { selector }` | CSS selector | 20 | **能** | `L<n>`（链接）或 `F<fi>#<li>`（控件） | 1：`nt_web_tools.rs:162` | 2 |
| 3 | `Type { selector, text }` | selector + 自由文本 | 22 | 部分能（目标能，文本自由） | `F<fi>#<li>`（输入框） | 1：`nt_web_tools.rs:168` | 2 |
| 4 | `Screenshot` | 无入参 | 24 | 不适用 | — | 1：`nt_web_tools.rs:170` | 不动 |
| 5 | `GetContent` | 无入参 | 26 | 不适用 | — | 3：`nt_web_tools.rs:142`、`:181`、`:286` | 不动 |
| 6 | `Scroll { direction, amount }` | 方向 + 数值 | 28 | 不适用 | — | 0 | 不动 |
| 7 | `FillField { selector, value }` | selector + 自由文本 | 30 | 部分能（目标能，值自由） | `F<fi>#<li>` | 0 | 2 |
| 8 | `SelectOption { selector, values }` | selector + 值列表 | 32-35 | 部分能（目标能；**选项值无法本地校验** —— `FormField` 只有 name/kind/value，见 `types.rs:276-280`） | `F<fi>#<li>` | 0 | 3 |
| 9 | `Check { selector }` | CSS selector | 37 | **能** | `F<fi>#<li>` | 0 | 2 |
| 10 | `Uncheck { selector }` | CSS selector | 39 | **能** | `F<fi>#<li>` | 0 | 2 |
| 11 | `Press { selector, key }` | selector + 按键名 | 41 | 部分能（目标能；按键名应是闭集） | `F<fi>#<li>` | 0 | 2 |
| 12 | `GetText { selector }` | CSS selector | 43 | 部分能（表里只有链接文本与字段值，一般元素文本不在表内） | `L<n>` / `F<fi>#<li>` | 1：`nt_web_tools.rs:179` | 3 |
| 13 | `PrintPdf` | 无入参 | 45 | 不适用 | — | 0 | 不动 |
| 14 | `SaveState { path }` | 文件路径 | 47 | 不能（不是元素目标；属文件系统面） | — | 0 | 另档 |
| 15 | `LoadState { path }` | 文件路径 | 49 | 不能（同上） | — | 0 | 另档 |
| 16 | `Download { url, path }` | URL + 路径 | 51 | 部分能（URL 可限定表内链接；路径需沙箱） | `L<n>` | 0 | 3 + 另档 |
| 17 | `Upload { selector, files }` | selector + 路径列表 | 53-56 | 部分能（目标能；路径需沙箱，现状已即时校验存在性，见 `types.rs:52`） | `F<fi>#<li>` | 0 | 3 + 另档 |
| 18 | `SubmitForm { selector: Option<String> }` | 序号或 CSS | 58 | **能**（已是下标形态：`None`=首个表单、`#<n>`=按序号，见 `types.rs:57`） | `F<fi>`（表单级） | 0 | 2（低成本） |
| 19 | `WaitForElement { selector, timeout_ms }` | selector + 超时 | 60 | 部分能（目标能；超时需上限） | `L<n>` / `F<fi>#<li>` | 0 | 3 |
| 20 | `Sleep { ms }` | 数值 | 62 | 不适用（已钳 ≤60s，见 `types.rs:61`） | — | 0 | 不动 |
| 21 | `ExecuteJs { script }` | JS 源码 | 64 | **不能**（模型输出直接成为脚本；上游最忌讳的一条） | — | 1：`nt_web_tools.rs:175` | 4 |
| 22 | `GoBack` | 无入参 | 66 | 不适用 | — | 0 | 不动 |
| 23 | `GoForward` | 无入参 | 68 | 不适用 | — | 0 | 不动 |
| 24 | `Reload` | 无入参 | 70 | 不适用 | — | 0 | 不动 |
| 25 | `CloseTab` | 无入参 | 72 | 不适用 | — | 1：`nt_web_tools.rs:157` | 不动 |
| 26 | `NewTab { url }` | URL | 74 | 部分能（可限定表内链接 href） | `L<n>` | 1：`nt_web_tools.rs:144` | 3 |
| 27 | `SwitchTab { index }` | 下标 | 76 | 不适用（已是下标形态，但非元素表下标） | — | 1：`nt_web_tools.rs:155` | 不动 |

### 2.1 覆盖判定的汇总数

| 判定 | 条数 | 动作 |
|---|---|---|
| 能 | 4 | Click、Check、Uncheck、SubmitForm |
| 部分能 | 10 | Navigate、Type、FillField、SelectOption、Press、GetText、Download、Upload、WaitForElement、NewTab |
| 不适用 | 10 | Screenshot、GetContent、Scroll、PrintPdf、Sleep、GoBack、GoForward、Reload、CloseTab、SwitchTab |
| 不能 | 3 | SaveState、LoadState、ExecuteJs |
| 合计 | 27 | 与 `types.rs:16-77` 的枚举变体数一致 |

### 2.2 生产构造点的枚举口径

- 「生产构造点」指 `BrowserAction::<变体>` 出现在**引擎目录之外**且**不在单测里**的位置。
- 引擎目录内的出现是**分发臂**（`engine/nt_cdp.rs`、`engine/nt_http.rs`、`engine/nt_session.rs`），
  `policy.rs:161-187` 的 27 个臂是**动作名映射**（每个变体一臂），都不算构造点。
- `types.rs` 之外的构造点全集只有 13 处，全在两个文件里：
  `entry/browse.rs:119` 与 `l1_action/nt_io/nt_web_tools.rs:129/142/144/155/157/162/168/170/175/179/181/274/286`。
- ⇒ **17 条动作生产侧零构造点**（Scroll、FillField、SelectOption、Check、Uncheck、Press、PrintPdf、
  SaveState、LoadState、Download、Upload、SubmitForm、WaitForElement、Sleep、GoBack、GoForward、Reload）。
  这 17 条改动作形状不会破坏任何现存生产行为。

---

## 3. 表内下标的口径（下一批必须先定死的三件事）

1. **用元素 id，不用 bbox 序号**：本仓快照不含几何信息（`types.rs:293-303` 的 `PageSnapshot`
   无 bbox 字段；`LinkRef`/`FormField`/`FormSpec`（`types.rs:268-290`）也都没有坐标）⇒ 只能给「元素 id」。
2. **id 是「单快照内序号」，不是全局序号**：必须与快照序号成对使用，否则旧 id 会静默命中新页面的另一个元素。
   现成的契约是 `SingleOp { snapshot_seq, operation, target_id }`（`nt_snapshot.rs:134-143`）
   加 `bind()`（`:156-165`）：序号不符报 `Stale`，目标不在表内报 `Occluded`。
3. **id 不能单独当定位用**：`resolve()` 只判存在，不解引用。真实定位要靠浏览器端的元素注册表
   （页面内注入 `__ntRefs` 之类，动作时按下标取 DOM 节点）——上游做法见
   `docs/architecture/absorption/absorption-sources/batch21-reconstructed-2026-10-21/subagent-A.md:22-24`
   （axuse 的 ref 注册表 + 动作时实时解引用 + `state_id` 陈旧守卫）。
   ⇒ 批次 2 的核心不是「把 selector 换成下标」，而是「建注册表 + 让动作按下标取节点」。

---

## 4. 本轮落地（最小一步）

目标：**表外 id 一律明确报错，不再回显**。不碰动作形状，不碰引擎目录。

| 文件 | 改动 | 行号 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/nt_snapshot.rs` | 新增 `ResolveError`（`MalformedId` / `UnknownId`）与 `is_table_id` 形态判定；`resolve` 改返回 `Result<String, ResolveError>` | 17-42、58-71 |
| 同上 | `SingleOp::bind` 的判定改 `is_err()`（错误集合不变：仍是 `Stale` / `Occluded`） | 157-166 |
| 同上 | 模块头注释订正（旧注释称 `resolve` 会「映回 selector 语义」，实际未实现） | 1-10 |
| 同上 | 单测：已知 id 语义不退化、未知 id、越界下标、形态非法、空表、错误信息含 id | 见 §4.2 |
| `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/types.rs` | `BrowserAction` 枚举补一段入参形态说明 + 指向本文档的指针（纯注释） | 8-14 |

### 4.1 行为影响面（为什么不破坏现有行为）

- `resolve` 的**被接受/被拒 id 集合与旧版完全相同**：旧版命中回 `Some(id)`、未命中回 `None`；
  新版命中回 `Ok(id)`、未命中回 `Err`。判定条件仍是同一句成员检查（`nt_snapshot.rs:64`），
  新增的形态判定只用于**区分错误种类**，不改变接受集合。
- `bind` 的错误集合不变：`Stale` / `Occluded`（`nt_snapshot.rs:168-175`）。
- **零生产影响**：`SnapshotTable` 与 `build_table` 在改动前全仓零生产消费者
  （§7 的无截断枚举：命中只在 `nt_snapshot.rs` 自身与文档里）⇒ 现有生产行为零变化。

### 4.2 单测（证明「已知 id 不退化」与「未知 id 明确 Err」）

| 单测名 | 断言 |
|---|---|
| `resolve_known_id_keeps_old_semantics` | `L0`、`L1`、`F0#0` 仍取回同样的 id 字符串 |
| `resolve_unknown_id_errors_instead_of_echoing` | `L9`、`F0#9`（形态合法但表外）⇒ `Err(UnknownId)`；`""`、`Z9`、`L`、`F0#`、`F#0` ⇒ `Err(MalformedId)` |
| `resolve_error_message_names_the_offending_id` | 错误文本含被拒的 id 与原因 |
| `resolve_on_empty_table_always_errors` | 空表下 `L0`、`F0#0` 一律 Err |
| `bind_checks_seq_then_target`（原有） | 序号漂移⇒`Stale`；表外目标⇒`Occluded`；命中⇒`Ok`（语义未变） |

### 4.3 变异证据

把 `resolve` 的新校验摘掉（恢复成旧版回显语义）后重跑同一批单测必须转红；摘录见 §7。

---

## 5. 剩余批次与触发条件

批次编号沿用「先清单后分批接」的口径。**每批都要么真接线，要么显式标 design-only 并写明触发条件**
（本仓纪律：不许既不接线也不标）。

### 批次 1（本轮已完成）：表外 id 硬校验

- 内容：`resolve()` 对表外 id 返回明确 `Err`；`bind()` 走同一判定。
- 触发条件：已满足（零外部依赖）。

### 批次 2：目标寻址主链（动作改下标）

- **触发条件**：允许改引擎目录的文件（`engine/nt_cdp.rs`、`engine/nt_http.rs`、`engine/nt_session.rs`）
  且快照表能进引擎产出路径。本轮硬约束禁改这些文件，故未做。
- 子项：
  1. **快照产出**：抓取后除正文外一并产出元素表文本 + `snapshot_seq`（表文本已有：`nt_snapshot.rs:104-128`
     的 `build_table`；缺的只是把它接进 `GetContent`/新动作的回执）。
  2. **元素注册表**：页面内注入 `__ntRefs` 之类的注册表，抓取时把表内 id 绑到 DOM 节点；
     动作时用**固定模板**的脚本按下标取节点（模型输出永不成为 JS）。
  3. **动作改下标**：`Click`、`Type`、`FillField`、`Check`、`Uncheck`、`Press`、`Upload`、
     `WaitForElement`、`SubmitForm` 共 9 条改为收 `target_id`（形状参照 `SingleOp`）。
- 判定「本地判据能否覆盖」在这 9 条上都是**能**（第 3、7、11、17、19 条为部分能的部分原因在值侧，
  目标侧同样是能）。
- **注意**：这 9 条里只有 `Click`、`Type` 有生产构造点（`nt_web_tools.rs:162`/`:168`）；其余 7 条生产侧零构造点，
  改形状零破坏面。`GetText` 也有生产构造点（`nt_web_tools.rs:179`），但按 §2 的判定它落在批次 3
  （表里只有链接文本与字段值，一般元素文本不在表内）。

### 批次 3：值类入参收紧

- **触发条件**：批次 2 的注册表已落地（否则值侧收紧无参照）。
- 子项：`SelectOption` 的选项值闭集（快照里没有选项列表，需表结构扩字段）；
  `GetText` 覆盖一般元素（需快照扩元素类别）；`Navigate` / `Download` / `NewTab` 的 URL 限定为表内链接 href；
  `WaitForElement` 的超时上限；`Press` 的按键闭集。

### 批次 4：模型面收缩

- **触发条件**：批次 2 落地后（有下标替代方案）。
- 子项：`ExecuteJs` 移出模型工具 schema（`entry/nt_mcp_server.rs:71` 的 action 枚举与
  `nt_web_tools.rs:175` 的构造点；CDP 侧仍可保留为本地/调试专用能力）；
  MCP schema 的 `selector` 字段退役（`entry/nt_mcp_server.rs:72`），
  改成 `target_id` + `snapshot_seq`。

### 另档（不属于 R4 动作空间，属文件系统面）

`SaveState { path }`、`LoadState { path }`、`Download { path }`、`Upload { files }` 的路径沙箱
（允许写/读的目录白名单）。这四条不是「目标寻址」问题，是路径权限问题，
建议另开 TODO，不并进动作空间批次。

---

## 6. 本轮未做清单（明确留到下一批）

| 未做项 | 原因 | 归属批次 |
|---|---|---|
| `BrowserAction` 动作形状改下标 | 需要改引擎目录文件（`engine/*.rs`），本轮硬约束禁改 | 批次 2 |
| 快照表接进引擎产出路径 | 同上 | 批次 2 |
| 页面内元素注册表 | 同上 | 批次 2 |
| `ExecuteJs` 移出模型面 | 属模型面收缩，需先有下标替代方案 | 批次 4 |
| MCP schema 的 `selector` 字段退役 | 需先有 `target_id` 形态 | 批次 4 |
| `SelectOption` 值闭集、`GetText` 一般元素、URL 限定、超时上限 | 依赖批次 2 的表结构扩展 | 批次 3 |
| 路径沙箱（SaveState/LoadState/Download/Upload） | 不是动作空间问题 | 另档 |
| `TODO.yml` 条目 `evo04-browser-target-id-wiring` 的状态更新 | 本轮硬约束禁改 `TODO.yml` | 下一窗 |

---

## 7. 复跑命令与退出码

以下命令均在本仓根目录执行；输出为 2026-10-21 实测。

### 7.0 验证环境（重要：直接跑 `cargo test -p neotrix --lib` 本轮会红在他窗文件上）

2026-10-21 实测：`neotrix` lib 在 **HEAD 与工作树都编译不过**，都与本轮改动无关：

| 位置 | 现象 | 归因 |
|---|---|---|
| `crates/nt-core-capability-tree/src/{spine.rs,dispatch.rs}` | `E0432 unresolved import crate::market::Executability` ＋ `E0433 could not find keys in market` ＋ `E0425 cannot find function manifest_entry`（共 7 条） | 他窗**在途 WIP**（工作树里该 crate 的 `dispatch.rs`/`market.rs`/`spine.rs` 均已改未提交） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs:738-739` | `E0433 could not find production_logistics in super`（HEAD 已存在，工作树同） | HEAD 遗留破损：测试模块里 `super::` 指向 `tree_dispatch` 而非 `nt_act_trade` |
| `crates/neotrix-neobot/src/nt_store/nt_store_changes.rs:63` | `E0425 cannot find type FileChangeView`（HEAD 已存在，工作树已由他窗补上 import） | HEAD 遗留破损：该文件用了 `FileChangeView` 但 import 行缺它 |

⇒ 本轮的两层验证都**在仓外**做，**仓库工作树零污染**，也未修他窗的代码：

1. **运行期**（绿/红都实测）：隔离夹具小 crate（改动后的 `error.rs` ＋ `types.rs` ＋ `nt_snapshot.rs` 原样拷入，
   相对模块路径与仓内一致）⇒ 同一份源码、同一批测试函数。摘录见 §7.1.1。
2. **crate 级**：`git archive HEAD` 干净树 ＋ 本轮补丁 ＋ 两处**仅限干净树**的修补（上面第 2、3 条），
   独立 `CARGO_TARGET_DIR` 编译。**本机未跑完**（内存/重启阻塞，详见 §7.1.3）⇒ 本轮没有 crate 级绿灯证据。

```sh
# 1. 动作词表（27 条变体逐条读）
#    neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/types.rs:16-77

# 2. 快照表零生产消费者（无截断枚举）
rg -n 'build_table|SnapshotTable|nt_snapshot' . ; echo "rc=$?"
#    实测：命中只在 nt_snapshot.rs 自身、mod.rs:61 的模块声明与 docs/TODO.yml

# 3. 每条动作的全仓出现次数（构造 + 分发 + 单测）
for v in Navigate Click Type Screenshot GetContent Scroll FillField SelectOption \
         Check Uncheck Press GetText PrintPdf SaveState LoadState Download Upload \
         SubmitForm WaitForElement Sleep ExecuteJs GoBack GoForward Reload \
         CloseTab NewTab SwitchTab; do
  echo "$v = $(rg -n --type rust "BrowserAction::$v\b" . | wc -l)"
done

# 4. 生产构造点（引擎目录与 policy.rs 之外）
rg -n --type rust 'BrowserAction::[A-Za-z]+' . \
  | grep -v 'nt_io_browser_engine/mod.rs' \
  | grep -v '/engine/nt_cdp.rs' \
  | grep -v '/engine/nt_http.rs' \
  | grep -v '/engine/nt_session.rs' \
  | grep -v '/policy.rs' \
  | grep -v 'nt_snapshot.rs'
#    实测：13 处，全在 entry/browse.rs 与 l1_action/nt_io/nt_web_tools.rs

# 5. 否定断言复核（带对照探针；本机 rg 在重 I/O 竞争下会静默返回 0）
#    判据见 AGENTS.md「R-GRAN 否定断言须无截断取证」的 2026-10-21 升级条
python3 plugins/scripts/ops/rg_reliable.py 'build_table'      # hits=17 trusted=True
python3 plugins/scripts/ops/rg_reliable.py 'SnapshotTable'    # hits=7  trusted=True
#    命中位置逐条核过：`build_table` / `SnapshotTable` 只落在
#    `nt_io_browser_engine/nt_snapshot.rs` 自身（定义＋单测）、TODO.yml 的台账文字、
#    以及 `crates/neotrix-types/.../pdf.rs` 里**同名但无关**的 `build_table_grid`
#    ⇒ 快照表零生产消费者（成立）。
#    逐动作生产构造点用同一包装复核（paths 限定在 entry/ nt_web_tools.rs / bin/ crates/ desktop-ui/），
#    27 条计数与 §2 表格**逐条一致**，其中 17 条为 0（对照探针每次 trusted=True）。

# 6. 单测（定向）
cargo test -p neotrix --lib nt_snapshot
```

### 7.1 变异证据摘录

变异方式：把 `resolve()` 的新校验摘掉（恢复旧版回显语义：`ids.iter().any(...)` 命中即 `Ok`，
不命中也 `Ok(id)`），其余不动，重跑同一批单测。

#### 7.1.1 隔离夹具里的变异（已跑，见红）

夹具：把**改动后的三个文件原样拷进**一个独立小 crate（`error.rs` ＋ `types.rs` ＋ `nt_snapshot.rs`，
相对模块路径与仓内一致：crate 根 = 仓内 `nt_io_browser_engine`）⇒ 跑的是**同一份源码、同一批测试函数**。

```
# 探针：resolve() 改成回显
-        if self.ids.iter().any(|i| i == id) {
-            Ok(id.to_owned())
-        } else if is_table_id(id) {
-            Err(ResolveError::UnknownId(id.to_owned()))
-        } else {
-            Err(ResolveError::MalformedId(id.to_owned()))
-        }
+        let _ = is_table_id(id);
+        Ok(id.to_owned())

$ cargo test                       # 退出码 101
test nt_snapshot::tests::bind_checks_seq_then_target ... FAILED
test nt_snapshot::tests::resolve_error_message_names_the_offending_id ... FAILED
test nt_snapshot::tests::resolve_on_empty_table_always_errors ... FAILED
test nt_snapshot::tests::resolve_unknown_id_errors_instead_of_echoing ... FAILED
test nt_snapshot::tests::table_rows_and_ids_stable ... FAILED
test result: FAILED. 6 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out

# 还原（拷回仓内文件，diff -q 逐字节一致）
$ cargo test                       # 退出码 0
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

⇒ 摘掉校验 ⇒ **5 条单测转红**（含原有的 `bind_checks_seq_then_target`：回显后 `bind` 再也返不出 `Occluded`）；
还原 ⇒ 全绿。**这条保证不是空门。**

#### 7.1.2 仓内工作树的探针残留自查

探针**只在隔离夹具与隔离干净树里**施加，**从未进过仓内工作树** ⇒ 仓内无残留可查，
自查命令与结果：

```
$ rg -n 'let _ = is_table_id' neotrix-core/ ; echo "rc=$?"
rc=1                                   # 零命中 ⇒ 仓内无探针
$ git status --porcelain neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/
 M engine.rs                           # 他窗 WIP（rustfmt 重排），非本窗
 M mod.rs                              # 同上
 M nt_snapshot.rs                      # 本窗改动（validate 仍在，见上）
 M types.rs                            # 本窗改动（仅注释）
```

#### 7.1.3 crate 级跑法：类型检查已过，运行期仍被环境挡住（如实记录）

`cargo test -p neotrix --lib nt_snapshot`（本仓标准档）在本机**跑不出绿灯**，原因与本轮改动无关：

| 阻塞 | 证据 |
|---|---|
| 主工作树编译红在他窗在途 WIP | `crates/nt-core-capability-tree/src/{spine.rs,dispatch.rs}` 的 `E0432/E0433/E0425` 共 7 条（`market::Executability`、`market::keys`、`market::manifest_entry` 缺失） |
| HEAD 自身两处编译破损 | `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs:738`（`super::production_logistics` 找不到）、`crates/neotrix-neobot/src/nt_store/nt_store_changes.rs:63`（`FileChangeView` 未 import） |
| bin 测试目标一处 HEAD 破损 | `neotrix-core/src/entry/wiki.rs:349`：`E0433 cannot find l0_substrate in crate`（该文件工作树未改 ⇒ HEAD 同款） |
| 链接期内存不足 | 本机总内存 **16 GB**，并发 rustc 20+ 时 `Pages free` 仅 ~138 MB；`neotrix` lib 的测试二进制 ~287 MB ⇒ 链接阶段易被 SIGKILL（与 AGENTS.md「链接阶段被 SIGKILL」记录同型） |
| 会话重启带走后台构建 | 后台 `cargo` 连续多次随 harness 重启被杀（`launchctl submit` 起的作业也被 SIGTERM） |

**已拿到的 crate 级证据（类型检查口径，不链接）**：

```
# 干净树 = git archive HEAD + 本轮补丁(nt_snapshot.rs/types.rs) + 两处仅限干净树的修补
$ CARGO_TARGET_DIR=<独立目录> cargo check -p neotrix --lib --tests
...
error: could not compile `neotrix` (bin "neotrix" test) due to 1 previous error
EXIT=101
```

- **lib 目标与 lib-test 目标（= 含本轮新增单测的那份）零 error**：日志里没有任何
  `could not compile neotrix (lib ...)`，也没有一条 error 指向 `nt_io_browser_engine`。
- 唯一的 error 在 **`bin "neotrix" test`** 目标、文件 `neotrix-core/src/entry/wiki.rs:349`——
  本轮没碰这个文件，且它是 HEAD 既有破损（bin 目标里 `neotrix::` 解析到自身 crate 根）。
- ⇒ **crate 级结论**：带本轮补丁的 lib 与 lib-test 目标类型检查通过；**本轮没有 crate 级运行期绿灯**
  （运行期绿灯来自 §7.1.1 的同源夹具）。

**下一窗补跑口径**（择一）：
```sh
bash plugins/scripts/ops/nt_test_lib.sh --quick              # 分片档，只链接一次
CARGO_BUILD_JOBS=1 cargo test -p neotrix --lib nt_snapshot  # 链接峰值低时直接跑
```
（必须带过滤串；⛔ 不要 `--all-targets`。）

---

## 8. 与既有台账的关系

| 台账 | 位置 | 关系 |
|---|---|---|
| `evo04-browser-target-id-wiring` | `TODO.yml`（2026-10-21 建） | 本文档是该条的清单部分；其「验收」口径（动作可只接元素表下标并经 `bind()` 复核；未在表内的目标被拒）由批次 2 收口。本轮只完成其中「未在表内的目标被拒」的数据侧一半 |
| `ABSORPTION-BATCH-23-2026-10-21.md` §jev-ultrafast 行 | `docs/architecture/absorption/` | 该行记「`resolve()` 只回显 id（文档所称「映回 selector 语义」未实现）」——本轮已订正模块头注释的不实表述；「映回 selector 语义」仍未做，见 §3 第 3 条 |
| `BROWSER-CHAIN-AUDIT-2026-10-19.md` §阶段 2 | `docs/architecture/` | 该表把 `nt_snapshot.rs` 记为「活（step2 未做）」，与本文一致 |
