# ABSORPTION-OPEN-CLAUDE-UI-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（841★/196 fork/
> 34 commits，活跃小仓）+ LICENSE raw 全文（MIT，Caho1 2026，商用可用）+
> README 七大篇章 + 8 大交互物理算法 + 30 组件清单。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 定位 | 基于 REA 深度拆解、高保真还原 Claude 官方桌面端 UI（React/TS + Framer Motion + Tailwind，零黑盒二进制资产） |
| 许可（raw） | **MIT**（`raw/.../main/LICENSE` 全文实证，商用可用；逐字代码零取用，只取设计令牌 + 交互物理算法） |
| 核心资产 | CDS 设计令牌（Surface 0-3、陶土橙 `#d97757`、精密圆角矩阵、发丝细边）+ 8 项交互物理算法 + 30 React 组件 |
| 与 neobot 同域 | 皆为 AI 桌面客户端 UI（Tauri 壳 + 本地会话流 + 模型/端点域 + 审批决策卡 + 流式输出视口） |
| 判定 | **设计强化 ×5 + 接线 P1（spike-ui CDS 令牌 + CJK IME 守卫 + 滚动图钉冷却）** |

## §1 熔炼映射（按 neobot 节点归并）

| open-claude-ui 机制 | NeoTrix 节点 | 判定 |
|---|---|---|
| CDS 令牌：Surface 0-3 表面阶梯、陶土橙 `#d97757`、精密圆角（Composer 20px / 气泡 18px / 面板 10px / 按钮 6/8/10px）、发丝细边 0.5px | `nt-design-tokens` + spike-ui 视觉壳 | **强化（P1）**：spike-ui 目前无设计令牌体系，直接熔炼 CDS 令牌为 `nt-design-tokens` 的首批真值 |
| CJK IME 双重互锁守卫 `!(isComposing || keyCode === 229)` + Escape 接管 | spike-ui `initWeb` / `initChat` 已有 IME 双锁（`e.nativeEvent?.isComposing && e.keyCode !== 229`） | **强确认 · 零动作**（独立发明验证，已对齐） |
| 150ms 滚动图钉冷却 + 40px 底部容差 | spike-ui `chatPinned`（容差 40px，无冷却） | **强化（P1）**：spike-ui 补 150ms 防抢夺冷却 |
| MCP 工具调用决策卡：pending_approval → running → success/error + 三阶决议 | neobot 审批队列（findings + decisions + 三命令 + 卡 UI，R4c/U3 已落） | **强确认 · 零动作**（三态语义已对齐） |
| 模型矩阵切换器 + Token 计量仪表盘（四色显存成本 + 环形 SVG） | neobot U4 模型成本注记 + U6 诊断面（已落，但无环形 SVG 计量可视化） | **观察（P2）**：设计令牌落后考虑计量仪表盘组件 |
| 流式大文本输出 + 150ms 防抢夺图钉 | spike-ui 流式气泡（已落，无冷却） | **强化（P1，同上冷却项合并）** |
| 7 档非线性 Alpha 渐变遮罩 / Web Audio 合成音效 / Shadow DOM 代码差异 | 非 neobot 当前消费领域 | 记账（后续 UI 升级参考，不预建） |

## §2 接线（同会话落地）

### P1（本窗可做，零新建平行模块）

1. **CDS 令牌入 `nt-design-tokens`**：Surface 0-3 明度阶梯（浅 `#f5f5f3`→`#ffffff`，深 `#0b0b0a`→`#20201e`）、陶土橙 `#d97757`、精密圆角矩阵、发丝细边 0.5px；与 `check-token-drift.py` 漂移门同步（允许集扩展，门全绿）。
2. **spike-ui 滚动图钉 150ms 冷却**：流式气泡向上滚动后 150ms 内不被新 Token 强制拉底；40px 容差保留。
3. **spike-ui 审批卡三态文案复核**：与 open-claude-ui `pending_approval → running → success/error` 语义对齐（neobot 已为 awaiting/(denied)/(allow_once)，无需改代码，仅文档注记）。

### P2（P1 后，可选）

- 模型矩阵 + Token 计量仪表盘（环形 SVG）接入 U4/U6；需先确认 Tauri 壳是否承载 SVG 计量组件（spike-ui 当前纯 DOM，可直接加）。

### 非目标

- 不逐字复制 React/TS 组件（spike-ui 是原生 JS 壳，框架不同，逐字复制违背“化为已有”零新建平行模块原则）。
- 不接 REA 逆向框架（分析工具，非产品技术）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
