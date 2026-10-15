# 吸收：`egoist/mygo`（2026-10-13）

> **入参**：一条裸 URL（无其他信息）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1–B10.4）· 操作面 `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **本篇取设计 + 判据语义，⛔ 未取任何逐字代码** —— mygo 是 Go 仓，本仓是 Rust；
> 落地形态是「把它的**闭合纪律**做成 Rust 类型上的不变量」，不是移植实现。
> 熔炼姿势与 `ABSORPTION-REA-2026-10-11.md` §5 同源（REA 即「不知道就不许说知道」）。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 仓 | `egoist/mygo` | 用户 URL |
| ★ / fork | **1.8k** / 88 | 仓库 HTML 页（`webfetch` 实读） |
| 语言 / 形态 | Go 单仓：桌面应用框架（原生 UI 或 web 前端二选一）+ 官方插件目录 | 文件树（`app.go`/`ipc.go`/`channel.go`/`plugin.go`/`modules.go`/`typescript.go`/`ui/`/`plugins/`） |
| pushed_at | **UNKNOWN（未取，非缺席）**：本次只读 HTML，未调 API；⛔ 不写猜测值 | — |
| **许可** | **MIT** | **双路**：`raw.githubusercontent.com/egoist/mygo/main/LICENSE`（"MIT License, Copyright (c) 2026 MyGo contributors"）+ 页脚 `MIT license` + README `## License MIT` |
| 定位 | "Develop desktop apps with native UI or web frontend in Go" | README |

⇒ 信号充分。按 NTS-B10.1，这些字段**只记录、不否决**；本篇照常完成吸收。

---

## 1. 这篇吸收的是什么：**不是桌面原生绑定，是「双半插件 + 可证伪的壳纪律」**

mygo 是个 Go 桌面框架（OS webview / 自绘原生 UI / 打包签名/差分更新）。
它的**原生域知识与本仓域不符** ⇒ 不接（见 §4）。真正可迁移的是它七处**判据形状**
（全部逐文件实读，非凭 README 猜）：

| mygo 文档/源码原话 | 出处（实读） |
|---|---|
| `Use panics when a plugin is invalid, already used, or its Setup fails.` | `plugin.go:41` |
| `Only trusted pages may call them, like every bound method.` | `plugin.go:27` |
| `Calls run on their own goroutine.` / panic 即 log + reject | `ipc.go` `call`（recover 段） |
| `Send waits while the page has more than a MiB of values yet to take` | `channel.go` `channelWindow = 1 << 20` |
| `Names must be unique; those starting with "mygo:" are reserved.` | `ipc.go` `NewEvent` |
| `The file is left untouched when its content did not change, so frontend dev servers do not reload needlessly.` | `typescript.go` `WriteTypeScript` |
| `When the MYGO_GENERATE environment variable is set, Run writes the TypeScript client … and returns without starting the event loop.` | `app.go` `Run` |

⭐ 这七条与本仓 `nt_io_plugin::PluginRegistry` 的**原子批量装载**（`load_batch`
all-or-nothing）同源同构 —— 但本仓此前**没有**「插件名规则 / 受信门 / 背压窗 /
事件保留前缀 / 不变不写 / 生成模式」这些形态。本篇把它做成 `nt_` 模块的不变量。

---

## 2. 四字段吸收矩阵

| Source | Pattern（机制） | NeoTrix 映射节点 | 判定 | 消费者（R-P79） |
|---|---|---|---|---|
| mygo `app.go` `Application`（Run 单次/WhenReady 队列/`prepareQuit` 两阶段否决） | **生命周期门**：运行单次性 + ready 回调排空 + before/will 两阶段可否决退出 | `l1_action/nt_io/nt_io_plugin/nt_desktop_shell.rs` → `NtShellLifecycle` | **新增** | `builtin_desktop_shell_plugins` → `global_registry`（`bin/ntcode.rs:229`） |
| mygo `ipc.go` `bind/newMethod/handleCall` | **绑定即校验**：标识符/重名/保留前缀 + 非受信页拒绝 + panic→Err（本仓禁 panic，panic 点全改 Err） | 同模块 → `NtIpcRegistry::bind/dispatch` | **新增（强化 `unified_cmd::tauri_catalog` 静态清单）** | 同上 |
| mygo `ipc.go` `notBound` | **缺失要分诊**：「插件没装」vs「方法没绑」是两种错误 | 同模块 → `DispatchError::UnknownService/UnknownMethod`（后者附已知方法表） | **新增** | 同上 |
| mygo `channel.go`（`channelWindow`/`maxClosedEarly`/三 close 原因） | **有界流**：1MiB 背压窗 + 半窗 ack + 早关表 1024 + Go/Page/Loss 三因 | 同模块 → `NtStreamChannel/NtChannelTable` | **新增** | 同上 |
| mygo `ipc.go` `NewEvent` + `plugin.go` `isPluginName/pluginPrefix` | **命名空间纪律**：事件名唯一 + `mygo:` 保留；插件名小写连字符 + `"mygo"` 保留 + 服务命名空间 `plugin:<名>` | 同模块 → `NtEventRegistry::declare`（保留 `nt:`）+ `validate_plugin_name` + `service_namespace` | **新增** | 同上 |
| mygo `typescript.go` + `MYGO_GENERATE` | **生成门**：不变不写盘 + 生成模式直接退出不开窗 | 同模块 → `NtClientGen`（`write_if_changed`/`NT_DESKTOP_GENERATE`） | **新增** | 同上 |
| mygo `plugin.go` `Plugin{Service,Setup}` | **双半插件**：Go 服务 + JS 包 + Setup 失败即整批失败 | 同模块 → `NtDesktopPlugin`（`capability="desktop_shell"`，Setup 失败 ⇒ `on_load` Err ⇒ `load_batch` 回滚） | **新增（形态层；领域实现不搬，见 §4）** | 同上（`builtin_capability_plugins` 扩展点） |

---

## 3. R-P79 接线（同 session 生产消费者）

### 3.1 吸收前本模块的洞

`nt_io_plugin` 有注册表 + 原子批量 + provider/source 插件，但**无桌面壳形态**：
无生命周期门、无运行时 IPC 绑定校验（`unified_cmd` 只有静态清单）、无背压原语、
`PluginEvent` 是固定枚举（不可声明式扩展）、无 TS 生成门。`nt_io_desktop` 仅有
更新器签名器（`updater_signing`），`desktop` feature 为空。

### 3.2 落点（零新建平行模块）

全部收敛进既有 `nt_io_plugin` 子树：新文件仅
`nt_io_plugin/nt_desktop_shell.rs`（`nt_` 前缀 ✓，L1 层内引用，无跨层新增），
`mod.rs` 加一行 `pub mod`，`capability_plugins.rs` 加 4 行（`extend` + 注释）。
`nt_io_desktop`（`desktop` feature 门控）**未动** —— 壳纪律是纯逻辑，无 OS 依赖，
不配进 feature 门。

### 3.3 生产消费者（已实证，非推断）

`capability_plugins::builtin_capability_plugins()` 追加
`nt_desktop_shell::builtin_desktop_shell_plugins()` ⇒ 经
`bin/ntcode.rs:229` 的 `global_registry().load_batch(...)` 进入生产注册表。
消费侧按 `capability == "desktop_shell"` 取回（`capabilities_with` 同路径）。
接线判据测试 `builtin_plugins_include_desktop_shell` 常驻（变异实测：摘掉
`extend` 即红，见 §5）。

---

## 4. 未接线项与理由（R-P79 不是「都接」）

| 项 | 理由 |
|---|---|
| mygo `ui` 原生工具包（GPU 自绘/flexbox/虚拟列表/读屏/输入法） | **域不符**：本仓无原生渲染域。硬接只会造零读点平行模块。**拒绝**，记 design-only |
| OS webview 后端（WKWebView/WebKitGTK/WebView2）与窗口/菜单/托盘/对话框原生绑定 | 本仓桌面端已归档（`src-tauri/` 删），无对应工具链。**拒绝** |
| 官方插件领域实现（fetch/websocket/sqlite/updater/terminal/glass/game） | 我方各有归属（`nt_io_web`/tokio-tungstenite/rusqlite/`updater_signing`/self-update）且独立演进；只取「双半 + 名规则 + Setup」形态。**降级**到形态层 |
| `Send` 的阻塞等待语义 | 本模块无线程模型，阻塞等于引入挂起语义 ⇒ 背压时显式返回 `ChannelError::Backpressure`。**差异如实记录在模块头**，不是静默不等价 |
| 窗口级 `OnClose` 否决、`updateBackgrounds` 等运行时投递 | 属 OS 运行时域，无窗口可测 ⇒ **未建模即未知**（`request_quit` 只推进计数，不谎称有关窗否决） |

---

## 5. 验证证据（不是「应该能跑」，是实测）

| 项 | 实测 |
|---|---|
| `cargo check -p neotrix --lib` | **0 error**；新增模块 0 warning（全树 12 warning 皆他处 pre-existing） |
| `cargo test -p neotrix --lib -- l1_action::nt_io::nt_io_plugin` | **38 passed / 0 failed**（新模块 21 + 接线 1 + 既有 16 回归全绿） |
| `plugins/scripts/ops/nt_lock_audit.py`（改 `.rs` 后重跑） | **可疑 0 处** |
| **变异测试**（「门必须先证明自己能红」） | 2 处植入全部实测见红后还原：A `bind` 内部绕行收紧 ⇒ 既有测试红（修实现，非改测试）；B 摘掉 `extend` 接线 ⇒ `builtin_plugins_include_desktop_shell` 红。还原后 38/38 绿 |
| 生产代码 `unsafe`/`expect`/`panic!` | **0 处**（`#![forbid(unsafe_code)]`；`unwrap` 仅测内 + 一处 `unwrap_or` 非 panic 回退） |
| 改动面 | 新文件 1 + 跟踪文件 2（+17 行）；`git status` 确认无他窗文件 |

---

## 6. 元教训（回写给 skill 的经验）

1. **先问「挂哪里」再动手**：mygo 体量里与 NeoTrix 域相交的只有判据形状；
   `ntcode.rs:229` 这一行现成的生产批量就是挂载点 —— 新插件零消费者改动即进生产。
   这正是 2026-10-09 教训「瓶颈是已建成但无消费者」的反例：本次先有消费者路径，后写实现。
2. **Go→Rust 熔炼时 panic 点是清单**：mygo 用 panic 做全部不变量（重名/保留名/重复 Use）。
   逐个列出后一一改为 Err，这份「panic→Err 对照」本身就是吸收矩阵的判定列。
3. **README 的机制描述也要开码证**：本篇 7 条判据全部来自 `.go` 源码实读；
   如只读 README，「1MiB 背压」「早关 1024」「不变不写」这些可落地的数字都会漏掉。

---

## 7. 补记（2026-10-13 后续）：目的变更为"快速构建桌面 App 框架"（A+B 全量）

> 用户改判：吸收 mygo 的目的不是只取壳纪律，而是**补齐 NeoTrix 写桌面应用（UI）的能力，
> 生成 mygo 式的快速构建框架**。本 § 记录目的变更后的增量；§4 的"拒绝"两条（原生 UI 工具包、
> OS 绑定）在本轮**维持**——框架先收敛到"authoring 链"（定义→校验→生成→装配），运行时仍未建模。

### 7.1 新增落点（与 §3 同一 R-P79 口径）

| mygo 机制 | 本轮落点 | 生产消费者 |
|---|---|---|
| `mygo generate` + `GenerateTypeScript`（内部服务跳过） | `unified_cmd::validate_specs/validate_catalog/render_ts_client`（`tauri_catalog` 首个真实消费者） | `nt-desktop validate/gen-client`（新 bin） |
| `mygo init/dev/build/doctor` CLI 四件套 | `nt-desktop` bin：`init`（web/service 双模板）/`dev`/`build`（stage + 平台 skip-with-note）/`doctor` | bin 即生产面（退出码门） |
| `mygo.config.ts`（computed config + `mygo.json`） | `NtDesktopAppManifest`（`desktop.toml`）：三层归一（root→`[os.*]`→env，位移必通告）+ 无通配命令 + `deny_unknown_fields` | `init/validate/build/dev` 全链路 |
| tinyjs `tinyjs.json`（并入吸收 `ABSORPTION-TINYJSAPP-2026-10-13.md`） | manifest 字段对位 + "命名操作无泛查询"（`*` 即错）+ 模板最小闭合集 | 同上 |
| mygo/reui/tinyjs 三源收敛"脚手架带技能" | `init` 发射 `.agents/skills/nt-desktop/SKILL.md`（只写真实命令，删发射即红） | `init` 闭环测试（当场 validate + 生成） |

### 7.2 本轮实测证据（端到端，非"应该能跑"）

- `nt-desktop init /tmp/nt_demo` → validate → gen-client（3 条命令）→ build stage → 全通；
  二次 `gen-client` 返回"无变化，未写盘"（幂等）；二次 `init` 同目录拒绝（rc=1）。
- 负例：manifest 引未知命令 ⇒ validate/gen 双双拒绝（drift）；`"*"` ⇒ 通配错 + 漂移错；
  service 模板 0 命令 ⇒ note 不拦（空操作集合法）。
- `cargo test -p neotrix --lib -- unified_cmd nt_io_plugin`：**53 passed / 0 failed**
  （含 manifest 7 条：三层归一位移、错位键 fail-closed、TOML roundtrip 等）。
- `nt_lock_audit.py` **0 处**；`check-layer-deps.sh --strict` **PASS**（统一目录引用 L1 正典口径，
  与 `skill_registry.rs` 跨层先例一致，无新增违规）。
- 变异外证据：端到端连抓两处真 bug（`r#"` 被模板内 `"#` 提前终结；TOML 根键错位被静默吞），
  均为"门先红"后修实现。

### 7.3 仍未做的（诚实记账，不画饼）

- 原生 UI 渲染运行时、OS 窗口/菜单/托盘绑定：无（§4 维持拒绝）。
- 平台安装包（dmg/NSIS/deb）与签名更新流水线：`build` 只 stage + 工具链探测 note；
  `updater_signing` 仍是独立模块，未与 manifest `[updates]` 接线（`keygen` 下轮）。
- `dev` 无 live HMR（无运行时）；只做 validate + 生成 + 跑 `dev_command`。
- `neotrix-experience absorb-node` 收据：网络侧未跑（会话中断），KB 无本次收据——
  本篇落账以文档 + 代码 + 端到端实测为准。
