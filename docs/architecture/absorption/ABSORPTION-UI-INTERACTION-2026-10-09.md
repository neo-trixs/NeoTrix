# 外部吸收：grok-bot-0.18-reconstructed-main / OpenMausBot-0.1.100 — 视觉交互 UI 层

> 记于 2026-10-09。对象：`/Users/neo/Downloads/grok-bot-0.18-reconstructed-main`、
> `/Users/neo/Downloads/OpenMausBot-0.1.100`。来源：**本地路径**（用户提供）。
> 依据 `docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（五段：信号初筛→零克隆取源→熔炼成束→化为已有→落账）。

---

## 0. ⭐ 许可裁决（先于一切，且决定了能吸收什么）

| 对象 | 许可 | 证据 | **可吸收范围** |
|---|---|---|---|
| grok-bot-0.18-reconstructed | **无**（默认著作权） | `PROVENANCE.md:27-29`「No upstream source-code license is implied.」· `NOTICE.md:7-8`「No upstream source-code license is asserted or granted here.」 | ⛔ **仅概念**。⛔ 不复制代码/CSS/文案/视觉令牌/类名。 |
| OpenMausBot-0.1.100 | **Apache-2.0** | `LICENSE`（Apache 2.0 全文）· `package.json` `"license": "Apache-2.0"` | ✅ 可吸收**实现**，须带 NOTICE 署名。 |

### 0.1 ⛔ OpenMausBot 的两处**豁免区**（实测才发现，不是照抄 README）

- **`enterprise/` 不是 Apache-2.0** —— `LICENSING.md:5-7` 单独许可（source-available）。
  ⇒ ⛔ **不吸收 `enterprise/` 任何代码**。
- **noVNC 查阅器是 MPL-2.0** —— `NOTICE:26-30` · `public/novnc-NOTICE.txt`。
  ⇒ ⛔ 不吸收 noVNC 相关代码（MPL-2.0 的文件级 copyleft 与本仓分发形态不合）。

### 0.2 grok-bot 的「重建」性质本身也是限制

`PROVENANCE.md:22-25` 说明其 `frontend/` 是**从生产 bundle 部分反推**的
（`frontend/src/recovered/**`，带 `@evidence byteOffset=` 锚点），
部分叶子节点是 `exact-placeholder` 桩。
⇒ 它是**结构真实、内容部分占位**的重建 ⇒ 即便只看结构，也要按「无许可」处理。

---

## 1. 信号初筛（为什么是这两个）

用户诉求是「**完善界面 UI 交互 + 补齐视觉交互层架构**」，而本仓当时的形状是：
后端分层（`l0_substrate`→`l6_meta`）与文档**完备**，**视觉交互层几乎没有真源**——
`NEOBOT-HOST-FRAMEWORK-2026-10-09.md` 通篇讲 `SurfaceKind`/注册表/装配，**没讲视觉**。

⇒ 选样标准：**Electron/Tauri 桌面 + React + TS + Tailwind + 对话/Agent 主界面**。
两仓恰好命中，且 grok-bot 提供了「大型对话产品的交互概念全景」，OpenMausBot 提供了
**可落地的工程化做法**。

---

## 2. 熔炼成束（按「可吸收类型」分三束，⛔ 不按文件组织）

### 束 A — 设计令牌分层（本轮已接入生产）

**来源**：OpenMausBot `src/styles.css:56-76` 的三层令牌法
（`@theme` 给默认值 → 每个 `[data-skin]` 块完整重声明 → 组件层只消费不新增）；
`:174-177` 明确「Midnight 被**逐字重复**而非靠 `@theme` 默认」，
以便 `[data-skin]` 子树能切回；`:1` 用 `[data-skin=…]` 而**非** `:root[data-skin=…]`，
从而**任何元素**都能为自己的子树开一个皮肤上下文。

**⭐ 真正被吸收的判断**（不是抄结构，是抄**判断**）：
「一个令牌只有深色档」是**结构性缺陷**，不是「某个组件忘了覆写」。
本仓有两处真实证据：
1. `--nb-danger` 只有深色定义 ⇒ `nt_check_layout` 报「暗色未翻色 light=dark=rgb(248,113,113)」
2. **按钮整组 9 个颜色令牌**（`--nb-btn-*` / `--nb-nav-active` / `--nb-info-hover`）同样只有深色档
   ⇒ `--nb-btn-border: rgba(255,255,255,0.14)` 在白底上 = **按钮隐形**，
     `--nb-btn-ink: #f9fafb` 若底变浅 = **白字白底**

**⇒ 已接到生产**（见 §4 落账）：9 个令牌补浅色档 + 新增静态审计门 `nt_token_themes.mjs`。

### 束 B — ⭐「颜色 vs 几何」的令牌分类判据（本轮最值钱的一条）

**这是本轮真正的方法论收获，且是踩出来的**：
`nt_token_themes.mjs` 第一版对 theme.css 全部令牌一刀切要求双档 ⇒ 报出 **32 个**「缺浅色档」。
逐个读现场后发现 **22 个是几何令牌**（`--nb-gap-1` `--nb-r-card` `--nb-side-w`
`--nb-fs-lg` `--nb-ctl-h` `--nb-row-h` `--nb-col-w` `--nb-bar-h` …）
—— 它们**本就应该主题无关**：浅色主题不该把按钮变矮、把侧栏变窄。

⛔ 若不分类就一刀切，本门将变成 **22 条结构性假阳性**，
而长期存在的假阳性只会训练人忽略它 ⇒ **比没有门更坏**（与 `ROADMAP-REDUNDANCY` 里
「报 PASS 却结构上不可能失败」同族，只是方向相反：报红却不可能失败）。

⇒ 判据定为「**这个令牌的值是不是颜色**」，按值字面形态判
（hex / rgb() / hsl() / 具名色 / 渐变含色 ⇒ 颜色；长度/尺寸/字号/圆角 ⇒ 豁免），
且豁免清单**必须可见**（`--explain` 全文列出）——否则又变成「报 PASS 却没在查」。

### 束 C — grok-bot 的**概念**（⛔ 一个字节都不取）

以下只作为**概念清单**记录，⛔ 不落任何代码/CSS/文案/视觉：

| 概念 | 概念出处 | 为什么值得知道 |
|---|---|---|
| **可关闭层（dismissable layer）的归属令牌** | `overlay-primitives.tsx:23-30,43-61` | 每个浮层领一个 owner id，同时挂在 React context 与 DOM `data-*` 上；「要不要处理 Escape / 要不要被点掉 / 要不要抢焦点」抽成**纯谓词函数**。⇒ 嵌套浮层的仲裁靠**归属**而非 z-index 记账。 |
| **「子浮层向上申报 ⇒ 父浮层自行挂起关闭能力」** | `panels.tsx:303-308` → `desktop-surface.tsx:305-307` | 父对话框在子对话框期间**主动关掉自己的**背景点击/Esc/焦点陷阱。 |
| **状态用「扁平布尔 → 纯函数投影 → 字面量联合」** | `computer.ts:5-16,30-47` | 内部是 ~10 个独立布尔，**对外**投影成 5 相位；按钮文案是**字面量联合** ⇒ 渲染不出枚举外的文案。 |
| **按钮按「正交轴」而非 variant 枚举** | `sand-kit-primitives.tsx:45-52` | `variant`(强调) × `sentiment`(中性/强调/危险) × `shape`。危险按钮 = `sentiment=danger`，不是第四个 variant。 |
| **`pending` 是一等按钮属性** | `sand-kit-primitives.tsx:84,109` | 一个 prop 同时管 `aria-busy` / 禁用 / spinner 槽，替掉 `disabled+isLoading+spinner` 三件套。 |
| **「上限不可达但可见」** | `panels.tsx:45-48,67-71,210,217` | 权限有管理员设的 ceiling：超限选项**列出但禁用**，并单独一行写出上限 ⇒ 用户看得见约束，而不是选项凭空消失。 |
| **孤儿值注入** | `panels.tsx:232-253` | 持久化的值若不在平台支持列表里，**注入回选项列表** ⇒ 陈旧值仍可见可选。 |
| **陈旧但在场 > 空白** | `desktop-surface.tsx:74-82`、`panels.tsx:273-276,425-430` | 刷新失败时保留上次值并附「显示的是上次已知值」条；`UsageLoadState` 把 `summary` 与 `loading/failed` **并存**于同一个变体里。 |
| **队列语义：每会话至多一条在飞** | `submission.ts:74-99,116-134` | 其余排队；**只有 `queued` 可取消**（注释明说这是契约限制，不是遗漏）；成功后冲刷下一条。 |
| **「已接收但未见回声」作为显式相位** | `acknowledgement.ts:12` | 5 相位乐观确认机；`accepted-awaiting-echo` 单列 —— 对可能丢帧的流是诚实的。 |
| **菜单的三种特殊行是契约的一部分** | `sand-status-primitives.tsx:51-77` | loading / empty / separator 作为原语，而非各处临时拼的 JSX。 |
| **键帽是一等原语** | `sand-kit-primitives.tsx:213-226` | 存在 `SandKeycap` 本身即是信号：快捷键展示被当成设计系统令牌，而不是随手一个 `<kbd>`。 |

⛔ 以上**未落任何代码**。列出是为了让下一窗口知道「这批概念已被看过、判为不值得/不适合现在落地」，
避免重复开采。

---

## 3. 化为已有（不重复造）

| 外部做法 | 本仓既有物 | 结论 |
|---|---|---|
| OpenMausBot 9 套皮肤 | `theme.css` 的 `:root` + `html[data-theme='light']` | ⛔ 不引入多皮肤。**本仓只需深浅两档**，且门与既有 `--nb-*` 命名一致。 |
| OpenMausBot `ConfirmDialog` / `useModalDialog` | 本仓 `neobot-root.tsx` 自有对话框 + `nt_check_interact` 覆盖 | ⛔ 不换。「取消项默认聚焦」这一条**概念**已记入束 C，未落地。 |
| OpenMausBot `touch-actions.test.ts` 门 | 无 | ⛔ **暂不接**。本仓当前无窄窗/触屏交付面，接到无消费方 ⇒ 属「零读点≠能力建成」的反面：**无对象的能力**。已登记为将来窄窗支持的前置。 |
| OpenMausBot 预览夹具（`mountPreview`） | 本仓 `nt_check_layout/interact/trace/visual` 等 20+ 道 headless 门 | ⛔ **不新建**。本仓的门已覆盖生产包渲染，且更强（跑的是 `dist`）。⭐ 但**记下一条**：其「门必须能红」的纪律我已抄进束 B 门的变异自检。 |
| grok-bot 浮层归属令牌 | 本仓目前无浮层栈（无 overlay/portal 层） | ⛔ **不需要**。本仓无嵌套浮层 ⇒ 引入归属机制是「为不存在的问题建机制」。 |
| grok-bot 状态相位投影 | 本仓 `RunSignal` 三态 | ⛔ 已有等价物，不重复。 |

---

## 4. 落账（本会话真正接到生产的部分）

### 4.1 令牌补档 —— 9 个浅色档

`apps/neobot-desktop/neobot-ui/src/theme.css` 的 `html[data-theme='light']` 新增：

```
--nb-btn-fill / -fill-hover / -hover / -active / -ink / -border
--nb-btn-danger-hover / --nb-nav-active / --nb-info-hover
```

取值口径：对白面板 `#ffffff`/`#f9fafb` 反推，正文档 ≥4.5:1，
非文本（边框/悬停）按 WCAG 3:1。`--nb-btn-border` 由 `rgba(255,255,255,0.14)`
翻为 `rgba(0,0,0,0.14)`——**白底上的白边会隐形**。

### 4.2 ⭐ 新门 `plugins/scripts/ops/nt_token_themes.mjs`（静态全量令牌审计）

判据：**每个颜色令牌都必须有浅色档；几何令牌豁免且豁免可见**。

⛔ **实现期撞到的真缺陷（值得单列，因为它是我自己在上一轮写过判据的地方重犯）**：
第一版**直接解析 theme.css 而不剥 CSS 注释** ⇒ 我自己的说明注释里
`--nb-btn-active/fill: #2c2c2e`、`--nb-btn-border: rgba(255,255,255,0.14)`（**举例说明旧值**）
被当成真值 ⇒ `--nb-btn-border` 被数成两次、`--nb-btn-fill` 反被吞掉
⇒ 门报出一个**我早已修好**的「缺浅色档」。
与 `nt_check_api.mjs` 里 `stripRustComments` 的记载**完全同型**：
「门犯的错和它要抓的错是同一种」。上一轮我在 Rust 侧写下这条判据，这一轮在 CSS 侧又犯了一遍。

⇒ 门已带**变异自检**：真删一个浅色覆盖看门是否转红，门不能红则 exit 4。
⇒ 已做**端到端实证**：往真文件注入缺口 → `rc=1`；还原 → `rc=0`。
⇒ 已接 CI（`ui-gates` job，紧随 `nt_check_layout`）与 `.neotrix/task-index.json`（第 86 条，
  `nt_find --audit` 实测「全部工具路径存在 ✅」）。

---

## 5. ⛔ 本轮明确**没做**的（以及为什么）

| 没做 | 理由 |
|---|---|
| 引入多皮肤 / `SkinPicker` | 本仓只需深浅两档；引入 9 套皮肤是**为不需要的能力建机制**。 |
| 移植 OpenMausBot 的 `ConfirmDialog`/`CommandPalette`/`MenuMotion` | ⛔ Apache-2.0 允许，但本仓**当前无对应消费面**（无命令面板、无浮层栈）。先有需求再移植。 |
| 接 `touch-actions` 门 | 无触屏/窄窗交付面 ⇒ 门会永远 PASS 且永不被消费。 |
| 落任何 grok-bot 的代码/样式/文案 | ⛔ 无许可。只取了概念。 |
| 吸收 `enterprise/` 或 noVNC 代码 | ⛔ 许可不适用。 |
| 新建组件预览夹具 | 本仓 20+ 道 headless 门已覆盖且更强；重复建设。 |

## 6. 留给下一窗口的线索

- **UI 层架构正典**已补：见 `NEOBOT-UI-ARCHITECTURE-2026-10-09.md`（视觉/交互层的真源）。
- 束 C 的概念里，**最可能在将来落地**的两条是
  「扁平布尔 → 相位投影 → 字面量联合文案」与「子浮层向上申报 ⇒ 父浮层挂起关闭能力」——
  两者都等**出现对应需求**（多浮层 / 多相位按钮）再落地，现在落地就是为不存在的问题建机制。


## 证据

- 落点：docs/standards/NEOTRIX-STD-1.0.md:1
- 落点：plugins/scripts/ops/nt_token_themes.mjs:1
- 落点：.neotrix/task-index.json:1
- 参考 https://github.com/neo-trixs/NeoTrix
