# 吸收：`thesysdev/open-intelligent-ui` —— Gen UI 流式答案开源实现（OpenUI Lang 1.0 + 评测台）（2026-10-19）

> **入参**：用户 URL —— `https://github.com/thesysdev/open-intelligent-ui`
> **钉版**：main @ `03213439358bf3408ad61a46ec9e3230c5572e48`（commits atom 实读；"Add MIT license (#45)"，2026-10-17T18:40:14Z）
> **许可**：MIT（raw LICENSE 实读，Copyright (c) 2026 Thesys Inc.；API `license=mit` 互证）
> **仓库面**：564★ / 46 fork / TypeScript（Next.js）· 建于 2026-10-08 · pushed 2026-10-17 · topics：`generative-ui` `intelligent-ui` `openui` `streaming-ui`（API 实读）· 演示 `openui.com/demo/intelligent-ui`
> **取源**：零克隆（raw README + commits atom + API 元数据）；本篇 ⛔ 未取逐字代码。

## 1 源面（是什么）

ChatGPT「Intelligent UI」（答案 = 可交互界面：地图/照片/图表/绘画/能用的工具）的开源复刻，构建在 **OpenUI**（Thesys 的 Gen UI 开放标准）上：

- 模型**流式输出 OpenUI Lang 1.0**；应用按组件库渲染（~40 原语：布局/文本/输入/媒体/表格/图表/SVG/沙盒 HtmlView；模型自行编排，无固定布局）。
- 状态 = `$variables` 绑定；按钮走 `@Set` / `@Reset` / `@ToAssistant` / `@OpenUrl` / `@CopyToClipboard`；`@Each` 映射列表；**59 个 `@functions`**；「能用的工具」范式：不把表单发回助手，答案本身就是能操作的工具。
- **校验-纠正回路**：OpenUI Cloud（Gateway）对生成 Lang 按本应用组件库**校验并纠正**；本地直连（`LLM_BASE_URL` / Ollama）按原文渲染（无纠正步骤 ⇒ 大模型更稳）。
- Prompt 由代码生成（`npm run generate` / `prompt` → `spec.json` / `system-prompt.txt`，~8k tokens）；**模型面契约冻结**：组件/函数名、参数序、选项值、可用颜色名——改则重生成 prompt 并通知所有方。
- Ollama 本地路径：默认 `qwen3.8:27b`；**上下文窗口默认 4096 会静默截断 ~8k prompt → 输出损坏**，须 `OLLAMA_CONTEXT_LENGTH=32768` 或 `num_ctx` 变体。

## 2 机制清单（可移植判据）

| # | 机制 | 证据口径（README / atom 提交正文） |
|---|---|---|
| O1 | **UI 生成评测台** | `scripts/bench/run.mjs`：16 示例 + 8 仪表盘 prompt → 任意 OpenAI 兼容端点；**1.0 parser 校验**；**未知 `@名`/组件 lint**；390/1280 双宽 × 明暗截图；`--fake`（手写程序冒充模型做基线）/ `--answers` 复检；`report.{json,md}` |
| O2 | **Prompt 改动须实测** | 「教模型画图」：Svg 进需要绘图的答案 **32/32**（原 14/32；KALLAX 0/2→2/2），plain 问题 0 误用，解析错误 0（原 2）；中位延迟 18→25s **如实披露**（31 prompts × 2） |
| O3 | **模型面契约冻结** | 「外观可随便改；模型写的东西必须继续可用」（名/参序/选项/颜色名名单） |
| O4 | **校验-纠正回路** | Gateway 按应用组件库校验纠正生成 Lang（云端）；本地无纠正 = 少一层安全网 |
| O5 | **评测即设计面** | `/gallery`：每组件/示例手写程序展览页（无需 API key）= 设计回归面 + 程序样例库 |
| O6 | **安全硬化清单** | `@OpenUrl` 仅 http(s) 且不带 opener（window.open 面）· `/api/chat` 校验 Origin（防脚本烧 key）· 输出 cap 16k + 截断上报 · 58KB prompt 不随事件重播（省 ~175KB/答）· **缓存只存真答案**（200-带错体不回存「无照片」） |
| O7 | **客户端体验纪律** | 输入 16px（iOS 聚焦不缩放）· 地图协作手势（一指滚、二指移）· 保留模型换行 · `maxDuration=300` |
| O8 | **间距系统** | 一个 4px 尺度三层嵌套：组内 8 / 组间 12 / 区段 24，样式表**最后**应用（组件 margin 重置翻不了案） |
| O9 | **上下文窗口纪律** | Ollama 默认 4096 静默截断 → 损坏输出（与 LOCAL-LLAMA 教训同构） |

## 3 化为已有（NTS-B10.2）

| 上游 | 我方对应 | 判定 |
|---|---|---|
| O1/O2 评测台与实测纪律 | **T2「盲评纪律对照」引用源**（本窗在办：design 家族技能 tests）· `evolve-search`（变异→评估→保留） | **强化（引用源）**：并入 T2 对照文档 |
| O3 契约冻结 | `design-language`（token 单一事实源）· SKILL-SPEC（技能契约） | **对照**（模型面契约冻结 = 设计 token 纪律的生成侧对偶） |
| O4 校验-纠正 | 门族（scanner / schema gate）同律侧写；与 ZCode 篇 M8 能力协商相邻 | **对照** |
| O6 安全硬化 | `nt_shield` 族 + 他窗 OSC/预算纪律（`07adf2ded`） | **对照**（记录） |
| O8 间距系统 | `design-language` 间距 token 族 | **对照**（同族；8/12/24 三层值为可选样例） |
| O9 上下文纪律 | `LOCAL-LLAMA-2026-09-28`（`--ctx-size` 必带） | **同律确认**（外部同症状实例） |
| Gen UI 整体 | des-ui / 嵌入页面宿主（ZCode 篇 §3 记录项） | **记录**（重评：做 Gen UI 面时本件 + ZCode 篇一并启用） |

⛔ 排除：Thesys Gateway 配置与服务端行为（服务绑定）· 组件清单细节（随上游漂移，只留判据）。

## 4 接线账

- **KB 收据**：`absorb-node --url` 写入 `external-absorption` 节点 + smelt 收据（见本批实测输出）。
- **台账**：`repos.csv` / `LICENSES.md` 各一行（随本件同批提交）。
- **T2 引用**：O1/O2 并入本窗 T2 盲评对照文档（集成时落）。
- ⛔ 不新增 TODO。

## 5 未核 / 重评条件

- **未核**：`src/lib` 组件实现逐文件 · benchmark 真跑（未装 Node 依赖）· OpenUI Lang 1.0 规范全文（独立仓 `thesysdev/openui`）· Gateway 纠正行为（黑盒）。
- **重评条件**：做 Gen UI / 流式答案面；或把「prompt 改动实测纪律」落到其他 prompt 面时。
