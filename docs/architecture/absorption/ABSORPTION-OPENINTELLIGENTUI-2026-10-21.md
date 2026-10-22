# 吸收记录：CopilotKit/OpenIntelligentUI（2026-10-21）

> 入参形态：URL-only（`https://github.com/CopilotKit/OpenIntelligentUI`）。
> 规则：NTS-B10。结论：**吸收一条机制（可视化路由）**，不吸收其工程栈。

## 1. 许可（raw 核到全文）

| 项 | 值 | 证据 |
|---|---|---|
| LICENSE | **MIT** | `https://raw.githubusercontent.com/CopilotKit/OpenIntelligentUI/main/LICENSE` 全文（`Copyright (c) Atai Barkai`） |
| 备注 | 与已吸收的 OpenDots 同作者 | 同源，无新增许可风险 |

证据等级：**只读源码/文档 + raw 许可**。未 clone、未构建、未运行。

## 2. 结构（API 核到目录名）

- 顶层：`.chalk`（`plans`/`reviews`）/ `apps` / `docker` / `docs` / `packages` / `Makefile` / `render.yaml` / `turbo.json`（pnpm + turbo monorepo）。
- `docs/` 实测 13 篇：`README.md` · `agent-state.md` · `agent-tools.md` · `architecture.md` · `bring-to-your-app.md` · `deployment.md` · `generative-ui.md` · `getting-started.md` · `human-in-the-loop.md` · `interactive-answers.md` · `mcp-integration.md` · `telemetry.md` · `visualization-routing.md`。

（前窗记「apps/{agent,app,mcp}」与「docs 15 篇」；本次复验 docs 是 **13 篇**，以前者为准的旧数字作废。）

## 3. 核心机制：可视化路由（`docs/visualization-routing.md`，raw 核）

1. **每个新用户消息做一次「类型化呈现决策」**（Jev 模型，TypeSafe System One API）。
   - 输入：最近 ≤4 条 user/assistant **文本**，每条 ≤6,000 字符；
   - **不给**：API key、系统指令、原始工具输出、生成的工具代码。
2. **决策 → 渲染器是一张固定映射表**（不是让模型自由挑组件）：

   | 选中的可视化 | 渲染器 |
   |---|---|
   | Text | 普通聊天答案 |
   | Table | A2UI Table catalog |
   | 柱/线/散点/分布/占比图 | Open Generative UI |
   | 流程图 / 静态或交互图 | Open Generative UI |
   | 计算器 | Open Generative UI |
   | 地图 / 动画行程 | Open Generative UI |

3. **渲染器由校验过的选择派生** ⇒ 结构上排除「矛盾对」（例如选了 Table 却走图表渲染器）。
4. **选择随 user message id 存进 thread state**，工具续跑时复用；新消息重新分类。
5. **中间件在 CopilotKit 注入后过滤渲染工具**；无关的数据/状态工具仍可用。
6. **失败语义（关键）**：Jev 鉴权失败 / 非法选择 / 超时 ⇒ **本回合失败并给可重试错误**，
   **不静默兜底假装「Jev 做过决策」**。
7. **诚实边界写进文档**：路由是模型判断，「不保证客观上最优」；缺数据仍要澄清或显式标注假设。
8. A2UI 表格目录的硬约束：语义 HTML 表 + 列头 + caption + 键盘可聚焦横向滚动 + **必需的 provenance 标签**；
   最多 12 列 / 200 行；**拒绝列宽不一致的行**。
9. 地图：Leaflet + USGS 地形瓦片；行程照片来自 Wikipedia 并校验 Wikimedia Commons 署名，
   取不到就保留文字卡（不留空图）；动画 6 秒、支持暂停/重放/手动选点/**reduced-motion**，且播放时聊天不自动滚动。

本节的 1–9 条断言按本节声明**全部出自同一篇文档**（单来源）。逐层列出来，让读者看到「试到哪一层、哪一层还没试」：

| 层 | 怎么试 | 结果 | 还能不能绕 |
|---|---|---|---|
| 文档层（`docs/visualization-routing.md`） | raw 直读该篇全文，逐条抄录决策输入上限、固定映射表、失败语义、表格硬约束、地图降级条款 | 取到：决策输入上限、固定映射表、失败语义、表格硬约束、地图降级条款（**单来源**） | 能绕：可再取同仓第二篇文档交叉印证（本轮未取）⇒ 单来源风险仍在 |
| 同仓文档层（`docs/` 其余 12 篇） | 只核了目录名，未读全文 | 未核（§7.1 已记） | 能绕：读 `generative-ui.md` / `mcp-integration.md` 全文交叉印证（本轮未读） |
| 源码层（`packages/` 内路由决策与中间件过滤实现） | 未 clone，未读实现 | 未核 | 能绕：clone 仓后把 1–9 条逐条对回实现（本轮未做）⇒ 「文档这么写」不等于「实现如此」 |
| 构建层（pnpm install / turbo build） | 未安装，未构建 | 未核 | 能绕：但本轮不吸收其依赖链（§5）⇒ 构建层不阻塞本轮结论 |
| 运行层（demo 实跑：一条消息是否按映射表选中渲染器） | 未运行 demo | 未核（§7.3 已记「不静默兜底」只是文档声明，未做行为级验证） | 能绕：起 demo 发一条消息，核对选中渲染器 id 与映射表一致（本轮未做） |

⇒ 本节能证实的只有**文档层**；其余四层都是「未核」，不得当作已实现。

## 4. 与我方的对位

| 面 | OpenIntelligentUI | neobot 现状 | 差距 |
|---|---|---|---|
| 生成式 UI 渲染面 | A2UI + Open Generative UI（沙箱） | 有：`desktop-ui/parts/11-script-genui.html`（GenUI 渲染） | 渲染面在 |
| **选面路由** | Jev 做类型化决策 → 固定映射 | **没有**：渲染面由模型/工具直接产出 | **缺一条路由层** |
| 失败语义 | 决策失败 ⇒ 回合失败（可重试），不假装 | 无此概念 | 可借判据 |
| 表格硬约束 | ≤12 列 / ≤200 行 / 拒列宽不一致 / 必须 provenance | 未见 | 可借为门 |
| 可访问性 | 键盘可聚焦横向滚动 / reduced-motion | 部分（未系统化） | 可借 |

## 5. 决策

- **吸收**：「呈现决策与渲染器分离 + 固定映射表 + 决策失败不静默」这一条判据。
  落点候选：`nt_genui`（若有）或桌面侧 `parts/11-script-genui.html` 的前置分流；
  **接入方式必须可机证**：给定答案类型 ⇒ 选中渲染器 id 固定；非法类型 ⇒ 回合失败而非兜底。
- **不吸收**：CopilotKit / AG-UI / TypeSafe 依赖链（我方无 React 运行时，且引入外部模型做路由＝新增外部故障域）。
- **不吸收**：它的地图/行程实现（Leaflet + USGS 是它的产品面）。

## 6. TODO 建议

| id | 优先级 | 内容 | 完成定义（可机证） |
|---|---|---|---|
| `neobot-genui-render-routing` | medium | GenUI 的「选面」从模型自由发挥改为**固定映射表**（text/table/chart/diagram/calculator），决策失败 ⇒ 回合失败 | ① 给定 5 类答案各一条 ⇒ 选中渲染器 id 唯一且固定（单测）② 非法类型 ⇒ 返回可重试错误，**不得**静默用默认渲染器 ③ 路由表是数据（一处定义），改表即改行为 |
| `neobot-genui-table-limits` | low | A2UI 式表格硬约束进渲染器 | 12 列 / 200 行上限 + 列宽不一致拒渲染 + provenance 必填（各自一条断言） |

## 7. 未证实清单

1. 未读 `generative-ui.md` / `mcp-integration.md` 全文（只核了目录名与路由篇）。
2. `apps/` 三个子应用的具体职责未逐条核实（前窗观察，本次未复验）。
3. 未运行其 demo ⇒ 「不静默兜底」是从文档读到的**声明**，未做行为级验证。
