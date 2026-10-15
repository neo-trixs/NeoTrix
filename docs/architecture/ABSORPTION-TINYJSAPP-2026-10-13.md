# 吸收：`tarwin/tinyjsapp`（2026-10-13）

> **入参**：裸 URL + 目的（完善 NeoTrix app 界面开发框架）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10** · `plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式。
> **本篇取契约与形态，⛔ 未取逐字实现** —— tinyjs 是 JS 运行时 + 原生 launcher，
> 本仓是 Rust；txiki/launcher/音频引擎等运行时域无挂载点（见 §4）。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 仓 | `tarwin/tinyjsapp` | 用户 URL |
| ★ / fork | **976** / 32 | 仓库 HTML 页实读 |
| 语言 / 形态 | JS：txiki.js 后端 + 原生 webview 窗口（`native/` `runtime/` `template/` `skill/` `test/` `cli.js`）| 文件树 |
| pushed_at | **UNKNOWN（未取，非缺席）** | — |
| **许可** | **MIT** | **双路**：`raw…/main/LICENSE`（"MIT License, Copyright (c) 2026 Tarwin Stroh-Spijer"）+ 页脚 `MIT license` |
| 定位 | "Build native apps in JS. Backend, frontend. ~5Mb." / "no Electron, no Node, no bundled Chromium" | README |

⇒ 信号充分，只记录、不否决。

---

## 1. 这篇吸收的是什么：**契约三件套（manifest 形态 + 命名操作 + 技能形状）**

tinyjs 与 mygo 同题（快速建桌面应用）但取了另一条路：**JS 单语言 + 约定俗成的项目形状**。
其实读的只有三份东西：README（契约全集）、`template/tinyjs.json`（5 字段最小 manifest 真值）、
`skill/SKILL.md`（技能形状真值）。可迁移的是：

| tinyjs 原话（实读） | 出处 |
|---|---|
| `export const api = {...}` + "Expose named operations rather than a generic `query(sql)` function, so the page can't run arbitrary SQL" | README §Writing the app |
| "Resolution order: **root → OS block → env**" + "`TINYJS_SIGN_IDENTITY` … override the file — and say so when they displace a value" | README §Create and run an app |
| frontmatter `description: Build and modify tinyjs desktop apps … Use when working in a project with a tinyjs.json …` + "Read the reference for the job at hand" 按任务索引表 | `skill/SKILL.md` |
| "frontend edits swap in place; backend edits restart the process"（热重载分裂语义） | `skill/SKILL.md` Commands |
| `test/appsurface.html` 自驱动测试页 + TODO-verify.md "tick a box there only after seeing it work on that OS" | `skill/SKILL.md` + 仓库文件树 |

⭐ `skill/`（SKILL.md + `references/`）是继 mygo（`mygo-maintenance`）、reui（免费 Agent Skill）
之后的**第三独立源**——"脚手架默认带 agent 技能"从双源升级为**三源收敛**，
`nt-desktop init` 产物含技能文件的决策强度再升一档（见 §3）。

---

## 2. 四字段吸收矩阵

| Source | Pattern（机制） | NeoTrix 映射节点 | 判定 | 消费者（R-P79） |
|---|---|---|---|---|
| README "named operations rather than generic query" | **命名操作、无泛查询**：页面只能调具名 op，不能跑任意 SQL/exec | 在建 `NtDesktopAppManifest.commands`：显式名表，拒绝 glob/`'*'` 通配（`validate_manifest`） | **新增（随框架同 session 落地）** | §3 |
| README tinyjs.json 全字段 + "root → OS block → env" + 覆盖必通告 | **manifest 三层归一**：`macos/windows/linux` 块 merge + env 覆盖且通告位移 | 同上 manifest：`[os.macos/windows/linux]` + `resolve()`（root→OS→env）+ 位移报告 | **新增（随框架同 session 落地）** | §3 |
| `template/tinyjs.json` 5 字段真值 + `template/` 形状（src/types/icon/jsconfig/manifest） | **脚手架最小闭合集**：manifest + icon + 前端桩 + 类型产物 | `nt-desktop init` 产物清单：`desktop.toml` + `icon.png` 占位要求 + 前端桩 + `gen-client` 类型产物 + 技能文件 | **新增（随框架同 session 落地）** | §3 |
| `skill/SKILL.md` 全文（frontmatter/任务索引/命令表/布局/跨平台规则/拇指规则） | **技能文件形状**：触发语 + 按任务索引 + 命令表 + 项目布局 + 只写真实能力 | init 发射的 `.agents/skills/nt-desktop/SKILL.md` 章节形状 | **新增（随框架同 session 落地）** | §3 |
| SKILL.md "frontend edits swap in place; backend edits restart" | **热重载分裂语义** | `nt-desktop dev` 编排契约（文档层；本框架无 live runtime，不谎称已实现 HMR） | **降级到契约文档** | — |
| CLAUDE.md "measured fact, not theory" + TODO-verify "only after seeing it work" | **实证粒度纪律** | 本仓 R-GRAN / 变异门（方法论层，已有） | **强化（方法论，无代码）** | — |
| txiki 运行时/`tjs:*`/launcher/bridge/音频引擎/macOS 专属 API/PipeWire 细节/SQLite-in-backend | 运行时与 OS 域实现 | 无（`updater_signing`/rusqlite 各有归属且独立演进；launcher 无对应物） | **拒绝** | 无（硬接 = 零读点平行模块） |

---

## 3. R-P79 接线（并入在建框架，不另起改动面）

四项新增全部落进已立项的框架工作（`NtDesktopAppManifest` + `nt-desktop init`），
**不新增文件、不碰他窗文件**，测试随框架测试跑：

1. manifest 三层归一 + env 位移通告（`resolve()` 返回 `{merged, displaced[]}`，位移必报告）。
2. `commands` 无通配：含 `*` 即错（tinyjs "no generic query" 的 Rust 形态）。
3. init 产物清单对齐 template 形状（manifest + icon 要求 + 前端桩 + 类型产物 + 技能）。
4. 技能文件按 SKILL.md 形状写（触发语/任务索引/命令表/布局/诚实规则），只写真实命令；
   init 测试断言存在 + 命令名接地（删发射即红）。

---

## 4. 未接线项与理由

| 项 | 理由 |
|---|---|
| txiki/`tjs:*`/launcher/socket bridge/音频/QuickLook/AppleScript/OCR 等 | 运行时与 macOS 专属域，无挂载点。**拒绝** |
| `tiny.fetch`/stream/curl 垫片/proxyURL | 我方网络面是 `nt_io_web`/stealth-net CONDITIONS，各自演进。**拒绝**（形态差异大，不降级） |
| dev HMR 运行时语义 | 无 live runtime，写进实现等于撒谎。**降级**到 dev 契约文档 |
| Vite 模板矩阵（react-ts/vue-ts/…） | 我方脚手架模板是 `web`/`service`（运行时无关），框架矩阵不照抄。**拒绝** |

---

## 5. 验证证据

| 项 | 实测 |
|---|---|
| 许可 | raw 全文 + 页脚双路一致 MIT |
| 取数 | 零克隆（页面 + README + CLAUDE.md + template/skill 目录树 + tinyjs.json/SKILL.md raw 全文） |
| 接线测试 | 随框架测试（manifest resolve/无通配/init 产物断言），删即红 |
| 改动面 | 本篇仅文档；代码接线记入框架改动面 |

---

## 6. 元教训

1. **模板 manifest 的"最小真值"比文档全集更可信**：`template/tinyjs.json` 只有 5 个字段，
   说明框架真正依赖的闭合集很小；README 列的全字段是能力上限。脚手架按最小闭合集发射，
   全字段只做校验与归一——顺序反了就会发射出一堆用不上的钥匙。
2. **env 覆盖必须通告位移**：tinyjs 把"谁覆盖了文件值"变成显式输出，这是 ` R-SCAN` 同源的
   纪律（静默覆盖 = 记录撒谎）。`resolve()` 返回 displaced 表即此条的落地。
