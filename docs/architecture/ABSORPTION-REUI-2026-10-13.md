# 吸收：`keenthemes/reui`（2026-10-13）

> **入参**：一条裸 URL（无其他信息，走 URL-only 熔炼模式）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1–B10.4）· 操作面 `plugins/skills/external-absorption/SKILL.md`。
> **本篇取设计 + 分发形态，⛔ 未取逐字组件代码** —— reui 是 React/TS 组件库，
> 本仓是 Rust；且本仓当前无前端运行时在位（`src-tauri/`、`neocodex-frontend/` 已删），
> 抄组件实现只会造零读点。落地形态是「分发与技能形态」。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 仓 | `keenthemes/reui` | 用户 URL |
| ★ / fork | **3.7k** / 157 | 仓库 HTML 页（`webfetch` 实读） |
| 语言 / 形态 | TypeScript/React：shadcn/ui 生态组件库 + 注册表（`registry/`、`registry-reui/`、`packages/registry/bases`）| 文件树（`app/` `components/` `hooks/` `lib/` `plugins/scripts/` `content/docs/`） |
| pushed_at | **UNKNOWN（未取，非缺席）**：本次只读 HTML，未调 API；⛔ 不写猜测值 | — |
| **许可** | **MIT** | **三路**：`raw.githubusercontent.com/keenthemes/reui/main/LICENSE.md`（"MIT License, Copyright (c) 2025 Keenthemes Inc"）+ 页脚 `MIT license` + README 徽标与 §License |
| 定位 | "Design-forward shadcn kit … 1000+ free patterns" / README "1,241 free components … Copy-and-Own" | README |

⇒ 信号充分。按 NTS-B10.1，只记录、不否决；照常完成吸收。

---

## 1. 这篇吸收的是什么：**不是组件，是「分发形态 + 让 agent 会用的技能」**

reui 的组件本体（Data Grid/Kanban/Gantt 等 27 个自研原语）与本仓域不符 ⇒ 不接（见 §4）。
真正可迁移的是它三处**形态级**设计（全部 README 原话实读）：

| reui 文档原话 | 出处 |
|---|---|
| "Copy-and-Own Model — No npm package, no lock-in. Own the source code in your repo" | README §Key Features |
| "`npx shadcn@latest add @reui/c-button-10`" + "`pnpm registry:build` → public `r/**` JSON" + "`pnpm registry:verify` Validates the generated registry JSON" | README §Getting Started / §Registry build tasks |
| "MCP Server and Agent Skill are free for everyone — they make any AI coding agent genuinely good at building with ReUI" / skill workflow "search, install, read the real API, adapt by reuse" | README §ReUI Pro / §Agent Skill |

⭐ 第三条与 mygo 的 `init` 模板自带 `mygo-maintenance` agent skill（`.agents/skills/`）
**独立同源**：两家互不相干的框架，都把"脚手架顺手给 agent 留一份维护技能"做成了默认项。
⇒ 这不是某家的偏好，是**脚手架形态的收敛结论**，本仓 `nt-desktop init` 必须跟进（见 §3）。

---

## 2. 四字段吸收矩阵

| Source | Pattern（机制） | NeoTrix 映射节点 | 判定 | 消费者（R-P79） |
|---|---|---|---|---|
| reui README §ReUI Pro + mygo `cli.md#mygo-init`（双源接地） | **脚手架自带 agent 技能**：init 产物含 `.agents/skills/<name>/SKILL.md`（维护纪律：元素寿命/线程/测试） | 在建 `nt-desktop init` 脚手架（`src/bin/nt_desktop.rs`）产物清单 | **新增（随框架同 session 落地）** | §3 |
| reui `registry:build` → `public/r/**` + `registry:verify`（CI） | **注册表 + 验证门分离**：分发物是 JSON，门只验 JSON，不断言源码 | `unified_cmd::tauri_catalog` + `validate_catalog`（本轮已建）+ `nt-desktop validate`（生产门） | **强化** | 既有（`nt-desktop validate` exit 码门；reui 是第二独立证据） |
| reui "Copy-and-Own … Own the source code in your repo" | **化为已有优先于依赖**：能力进来就长成自己的，不留外部包引用 | NTS-B10 熔炼 doctrine（方法论层） | **强化（方法论，无代码）** | —（记账，不接线） |
| reui `components:build` → `registry-reui/_meta/`（分类/计数/搜索） | **目录元数据机读化**：分类、计数、搜索先落盘再消费 | `.neotrix/capability_registry.json` + `skills/index.json`（我方已有） | **强化（已覆盖，不接线）** | —（覆盖依据：索引文件在位） |
| reui 27 自研原语（Data Grid/Kanban/Gantt/Calendar…） | 具体交互组件实现 | 无——`nt_file_ability::table_presenter` 是文件摄入呈現，非交互网格；等价物缺失 | **拒绝（design-only 引用）** | 无（硬接 = 零读点平行模块；且本仓无前端运行时可挂） |

---

## 3. R-P79 接线（同 session 生产消费者）

**接线项唯一**：`nt-desktop init` 脚手架产物含 `.agents/skills/nt-desktop/SKILL.md`。

- **双源证据**：mygo（`cli.md`：双模板皆带 `mygo-maintenance` skill）+ reui（免费 Agent Skill，
  "search, install, read the real API, adapt by reuse"）——同一形态的两家独立实现，
  按 2026-10-12 纪律「命中已有节点先判映射对不对」：此处无既有节点，是新形态，直接新增。
- **技能内容口径**：只写本框架真实提供的命令（`validate` / `gen-client` / `init` / `dev` / `build` / `doctor`）
  与真实不变量（线程约束无——本框架无运行时；目录契约、退出码、"缺工具即 skip-with-note"），
  ⛔ 不写脚手架没有的东西（犯 mygo AGENTS 忌：文档承诺 > 实现）。
- **可证伪**：init 测试断言 SKILL.md 存在且提及真实命令名；删发射即红。

其余矩阵行：强化行不碰代码（证据升级记本篇），拒绝行记 §4。

---

## 4. 未接线项与理由（R-P79 不是「都接」）

| 项 | 理由 |
|---|---|
| 27 自研组件 + 1,241 示例块的具体实现 | TS/React 域；本仓无前端运行时在位，硬接零读点。**拒绝**，design-only 引用 |
| Pro 目录（636 付费 blocks）/ Ultimate 图标 | 付费墙后内容，未读、未取。**拒绝**（连 design 都不取，避免污染） |
| MCP Server 实现 | 我方 MCP 面是 `rmcp` + `nt_mcp_bridge`，各有演进；只取"免费技能让 agent 会用"这一形态。**降级**到形态层 |
| `components.json` / shadcn 注册表协议细节 | 我方注册表是 KB/capability 形态，无 shadcn 消费方。**拒绝** |

---

## 5. 验证证据

| 项 | 实测 |
|---|---|
| 许可 | raw 全文 + 页脚 + README 三路一致 MIT（§0） |
| 取数 | 零克隆 `webfetch`（页面 + README 全文 + LICENSE 全文）；`pushed_at` 未取记 UNKNOWN |
| 接线测试 | `nt-desktop init` 产物断言（含 SKILL.md 存在 + 命令名接地），随框架测试跑（见框架落账） |
| 改动面 | 本篇仅文档；代码接线记入框架改动面，不另起 |

---

## 6. 元教训

1. **双源同形 = 收敛结论**：mygo 与 reui 互不相干，却都在脚手架里默认带 agent 技能。
   单源看到时可记"偏好"，双源同形时应判"形态"——本篇 §3 的接线强度来自双源，不是单源。
2. **无运行时在位时，UI 吸收只能到形态层**：组件实现再好，没有可挂的消费点就是零读点。
   先有 `nt-desktop` 框架（消费点），才有资格谈组件吸收——顺序不可反。
