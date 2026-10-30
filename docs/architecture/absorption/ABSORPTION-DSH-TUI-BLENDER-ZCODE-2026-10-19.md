# 吸收（三源批次）：`dsh-TUI` 增量 · `dsh-blender-plugin` · `zcode visualize` —— 熔炼入 neocode（2026-10-19）

> **入参**：用户三条 URL —— `ccch1mneyyy/dsh-TUI`（指令「里面使用 `sixtysevenlf/dsh-blender-plugin` 熔炼吸收迭代 neocode」）· `zai-org/ZCode`…`visualize-plugin/skills/visualize`。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1 URL-only 入参 / B10.2 熔炼化为已有 / B10.4 记录真伪是唯一硬停）· 操作面 `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **取源方式**：零克隆（`webfetch` 读 raw / 仓库页），全程 **0 clone**。
> **本篇 ⛔ 未取任何逐字代码** —— 三源许可皆宽松（MIT / BSD-3 / Apache-2.0，见 §0），但按本仓纪律全文重写并以合成夹具重新取证，见 §5–§6。

---

## 0 信号初筛

| 项 | dsh-TUI | dsh-blender-plugin | zcode visualize |
|---|---|---|---|
| 仓 | `ccch1mneyyy/dsh-TUI` | `sixtysevenlf/dsh-blender-plugin` | `zai-org/ZCode`（`apps/zcode-cli/packages/visualize-plugin/skills/visualize`） |
| 许可 | ✅ MIT（LICENSE 1079B，Copyright (c) 2026, chimney） | ✅ BSD-3-Clause（LICENSE 1520B，Copyright (c) 2026, sixtyseven67） | ✅ Apache-2.0（LICENSE.md 452B；`assets/vendor` 内 Floating UI MIT、Lucide/D3 ISC —— 均为宽松） |
| 形态 | DeepSeek Harness 的插件式 TUI 主机（TypeScript + React/Ink） | DSH 宿主插件 + Blender addon 桥（16 工具 / 28 家族 186 ops） | 宿主内联可视化技能（SKILL.md 35734B + tweak.md 4944B） |
| 与我们的关系 | **已于 2026-10-12 吸收**（输入重组/迁移/状态计量）⇒ 本篇为**差量** | 新源 | 新源 |

⭐ 按 NTS-B10.1，信号只记录、不否决。两新源的落点判定在 §3/§4。

---

## 1 差量口径：为什么 dsh-TUI 篇是「增量」

`docs/architecture/absorption/ABSORPTION-DSH-TUI-2026-10-12.md` 已吸收三条机制，且后继波次继续扩面：

| 机制（10-12 篇） | 现役落点（旧 `nt_neocli` 族已退役 → 现役 `nt-neocode`） |
|---|---|
| 碎片输入重组 + 证据门 | `crates/nt-neocode-rules/src/nt_neocode_input.rs`（旧篇 §4.1 六分支判据） |
| 跨 agent 确定性幂等导入 | `nt_neocode_migrate.rs`（UUIDv5 派生 + `\u{1f}` 分隔符专测） |
| ctx 条 + TPS 表 | `nt_neocode_status.rs`（复用 `nt_term_viz` 8 档块） |
| Esc 阶梯 | `nt_neocode_esc.rs`（模块头自证 10-12 取源） |
| 通知（形状+路由三档骨架） | `nt_neocode_notify.rs`（cmux 波次；模块头自述「OSC 探测/CLI/壳接线在**后两件**」） |

⇒ 本篇 dsh-TUI 部分**只补增量**：**通知 OSC 直写的兑现**（§2），其余机制逐条对照、防重复吸收。

### 1.1 已化对照（逐条，防重造）

| 上游机制（2026-10 README） | 上游原文锚点 | 我方现役对应 | 判定 |
|---|---|---|---|
| 迁移：只读源 / 确定性幂等 / 结构保留 / 机器文本不开启新轮 / dry-run | 「one deterministic UUID per source conversation」「harness-injected machine text opens no turn」 | `nt_neocode_migrate.rs` 头部映射表（同四条机制）；CLI `migrate` / `migrate-list`（`nt_neocode.rs:140/150`，含 dry_run） | **已化（10-12 波闭环）** |
| 恢复纪律：裸 `--resume` 绝不静默冷启动；跨后端拒绝；exit 1 清晰报错 | 「never a silent cold start, never another backend's session, never a new session」 | `cmd_run` 续跑段（`nt_neocode.rs:739-770`）：「读不到（无会话/坏 id）显式失败，**不跑一个『假装续上』的空轮**」；库空 ⇒ `Err("无可续会话（库空）…")`（→ 退出码 1 阶，NTS-C02） | **已化（同律）**，差异注明：上游按「后端 × cwd」组织 `--resume` 浏览面，我方单库最近活跃（store 契约倒序）——有意保留 |
| `/settings` 的 `taskNotifications` = unfocused/always/off | README:32 | n/a（该开关属于宿主 TUI 的注意力面；neocode 通知是显式 CLI 来路，不是自动事件） | **记录** |
| 侧栏 / LaTeX / 时间线轨 / 会话管理 UI | README 各节 | 他窗所有（`nt_tui_app` 族）；侧栏另有 `ABSORPTION-DSH-SIDEBAR-IM.md` | **n/a（他窗面）** |
| Herdr pane 状态上报（idle/working/blocked） | README Herdr 段 | n/a（本仓无 pane 宿主协议） | **记录** |

---

## 2 增量落点：通知 OSC 直写（本轮唯一代码落点）

### 2.1 机制 → 符号映射

| 上游机制（锚点原文，README:32） | 我方符号（`crates/nt-neocode-rules/src/nt_neocode_notify.rs`） |
|---|---|
| 「OSC 777/9 apply an additional **2048-byte** sequence budget, **including title and protocol bytes**」 | [`OSC_NOTIFY_BUDGET_BYTES`] = 2048；[`osc_sequence`] 整条（协议头+标题+正文+定界符）封在预算内 |
| 「**preserving whole graphemes**」 | [`truncate_to_bytes`] 字符边界截断（⛔ 差异注明见 §7：char boundary ≠ 完整 grapheme cluster） |
| 「separate title/body fields on **Ghostty/WezTerm (OSC 777)**」 | `OscNotifyKind::Osc777` 定帧：`ESC ]777;notify;标题;正文 BEL` |
| 「iTerm2/Warp and explicit **osc9** use a **title prefix**」 | `OscNotifyKind::Osc9`：`标题：正文` 前缀（正文空 ⇒ 只发标题，「No reply shows only the title」同律） |
| 「**other terminals ring the bell**」 | `OscNotifyKind::Bel`：只发 BEL 让终端响铃（无载荷，与上游原句同义） |
| 「Kitty (**OSC 99**)」 | ⛔ 后件（Kitty 多段协议；`from_env("99")` 显式回退 777 + warning，见专测） |
| 「Replay, cancellation and failures do not notify」 | **记录**：我方 osc 是显式 CLI 来路（不会重放）；**未来 hooks→notify 自动来路必须带 settle 门**，不得直接照发 |
| tmux：「requires `set -g allow-passthrough on` for OSC notifications」 | **记录**：运维注记（tmux 内 OSC 需 passthrough；本仓不代设） |

### 2.2 超出上游明说的一条：帧卫生（注入防御）

上游未提、我方按 OSC 帧结构自证需要：**控制字符（Cc 类：C0+C1+DEL）先替空格再嵌**。
依据是帧语义：BEL（0x07）与 ESC（0x1B）是 OSC 的**定界符** —— 标题/正文里出现即
提前结帧 / 错帧注入（例如通知正文含 `\x07` 会让终端把后半截当普通文本吐出）。
专测 `osc_sequence_sanitizes_control_chars` 守门。

### 2.3 TTY 门（bin 层）

`emit_osc_notice`（`nt_neocode.rs`）：**仅 stdout 是 TTY** 才直写序列；
非 TTY（管道/重定向/CI）**绝不写转义字节** —— 回退 stderr 单行（可观测）+ 状态行注明。
方言选择 `NEOCODE_NOTIFY_OSC_KIND`=`777`（默认）/`9`/`bel`；未知名回退 777 + warning（同路由档「不得静默容错」律）。

---

## 3 `dsh-blender-plugin` 熔炼（无代码落点，机制全量入账）

上游形态 = 宿主插件 + Blender addon 双端桥（16 工具、28 家族 186 ops、写租约、job 层、doctor 验收）。
逐条熔炼（NTS-B10.2「化为已有」）：

| # | 上游机制 | 上游锚点原文 | 我方对照节点 | 判定 |
|---|---|---|---|---|
| 1 | 验收唯一判据：`doctor` 返回 `kind=ok` | 「the ONLY acceptance criterion: doctor returns kind=ok (otherwise it is NOT installed; walk §9)」 | `neocode doctor/env`（`nt_neocode.rs` Commands::Doctor @283 附近；只读预检）——同律：**单命令、结构化结论、不可含糊** | **已化（同律确认）** |
| 2 | 写租约：holder+TTL(600s)、409 leased、`force=true` 抢、崩溃者由 liveness 探针回收（不等 TTL）、只在持有时续期 | 「A crashed session's lease is reclaimed by a liveness probe instead of blocking everyone until the TTL expires」 | `plugins/scripts/ops/nt_build_lock.sh`：原子 `mkdir` 锁 + PID + `kill -0` 探活**立即回收死者** + 超龄回收（`STALE_SEC=1800` 防 pid 复用）+ trap 释放 + 超时非 strict（**绝不把仓库卡死**） | **已化（同构）**；差异注：我方无显式 `force` 抢锁口（有意：抢锁=调度事故面，宁等） |
| 3 | Job 层：`op=start` 即返 `jobId`；**client 超时 ≠ 任务失败**；`op=wait` 一次阻塞拿结构化结果（默认 120s/上限 600s）；「don't hammer status」 | 「A client timeout is not a task failure — the server-side child keeps running」 | 机制宝贵，**但本仓 hooks 命令超时语义受上游（claude-code 兼容面）约束，不得自创 promotion 语义** ⇒ 记录 | **记录（后件候选：hooks 长任务语义须等上游定义）** |
| 4 | 出处时效自检：`/health` 报 `provenance.stale`（盘上运行时已变、进程仍是旧世代 ⇒ 重启） | 「the disk runtime has changed but this process is still the old generation: restart the backend」 | 本仓 attest 体系（`nt_handoff_attest.py stamp/verify`）+ 版本/指纹核对纪律（R-P16 重读、门记录时间戳） | **已化（同律：陈旧须显式暴露，不得代际混用）** |
| 5 | 能力锁：`npm test` 钉工具数 + 工具名；丢一个即构建红 | 「The model-facing surface is frozen at 16 tools」 | 本仓证据门把**测试结果计数**钉进期望（b12/b13 变异环：24/24、22p/2f、1f、RESTORED_OK×6——**数目即锁**） | **已化（临床形态的同构）** |
| 6 | 三级诊断阶梯：TCP 不可达 → 进程没起；TCP 通但 bpy 超时 → 主线程忙；TCP 通但 ping 也失败 → 客户端线程卡死 | §9 troubleshooting 表 | hooks 执行面已按步裁决（exec 决策面 verdicts：Exit2/Deny/Failed/Silent+注记）；`nt_lock_audit` 区分真死锁/误报 | **已化（分层面存在的同律）** |
| 7 | 描述预算 + 三级披露 + `did_you_mean` + 本地 catalog（「Don't know which op?」） | §7 配方 10 · §6 catalog | clap 内建 did-you-mean（子命令建议）；`nt_find.py` 97 条任务索引 + 每条「何时别用」 | **已化（轻映射）** |
| 8 | 双名回退 + 协议自适应（flat vs category/action；`detected_protocol` 报给调用方）+ **失败要响**（五类资产「fail loudly instead of pretending」） | 「addon-protocol.mjs # flat vs category/action adapter」「fail loudly instead of pretending」 | C1/C2 决策解析**多形状容错**（`hookSpecificOutput` / 顶层 `decision` / 四类上游形状）＋假承诺律（不支持 ⇒ Silent+Failed 注记，不得假允诺） | **谐振（cross-validation）**：我方 C2 与本条同律——兼容面要宽、语义面要严、未知要响 |
| 9 | 15s watchdog 重启后端；`op=stop` 暂停 | §6 `blender_viewport` | n/a（宿主进程形态；他窗 TUI 面若有需要另行吸收） | **n/a** |
| 10 | txn 快照/回溯、preset 库、headless 热会话、内环搜索（零模型轮次） | §6/§7 各节 | 我方近邻=变异环快循环（零模型轮次的自证内环）+ 构建锁串行；Blender 专属面不搬 | **记录** |

---

## 4 `zcode visualize` 熔炼（无代码落点，宿主契约 n/a ＋ 纪律已覆盖）

上游是**宿主内联可视化**技能（ZCode 的 `::visualize` 渲染协议、`window.zcode.*` API、CSP allowlist、sandbox）。

### 4.1 宿主耦合面 ⇒ n/a（本仓无此宿主）

| 机制 | 锚点 | 判定 |
|---|---|---|
| `::visualize{"path":…,"mode":"wide"}` 内容引用协议 / 只在最终回复出现一次 | §Content and response | n/a（宿主协议） |
| `window.zcode.widgetState` / `setWidgetState`（≤16KiB、replace-snapshot、**never save on load**、modelContent 可达模型、best-effort） | §Remembering inline interaction state | n/a（宿主 API）；**语义记录**：若未来做可视化交互持久面，抄「快照替换 + 上限 + 载入不写」三条 |
| 1MB 体积预算 + 聚合/降采样纪律 | §Fragment | **记录**（口径可移植：可视化产物体积预算） |
| CDN allowlist（cdnjs/esm/jsdelivr/unpkg/fonts）| §External resources | n/a（宿主 CSP） |
| `python3 scripts/render.py` 导出通路 | §Exporting | n/a（宿主脚本） |
| 宿主兼容门：仅当 Desktop 广告 Gen UI 且给会话目录才发内联引用；帧高 240px 起 / 10,000px 上限 / 5px 涂布槽；`window.zcode` API 面 | §ZCode host compatibility | n/a（宿主）；**记录**备用 |

### 4.2 设计纪律面 ⇒ 本仓 design 族已覆盖（对照确认）

| 机制 | 锚点 | 我方对照 | 判定 |
|---|---|---|---|
| theme-aware tokens（surface/`-foreground` 配对；**never hardcode** light/dark 调色板） | §Color | `plugins/skills/design/design-core/SKILL.md:41`「Use only design tokens — **no hardcoded values**」（:46 Token System）/ `ui-reasoning/SKILL.md:35`「All components must use tokens, not hardcoded values」/ :41「No hardcoded hex values」+ `design-identity`（tag: design-language） | **已化（同律确认，原句对锚）** |
| series 色纪律：稳定映射、配标签/形状双编码、不给每个同伴一个色 | §Color | `visual-taste-lab`（design-language 工作流）＋ anti-slop 纪律 | **已化（同律确认）** |
| 类型阶：仅 400/500 权重、禁自定义字号、`tabular-nums` 只给数字列 | §Typography | design 族排版纪律（同上命中） | **已化（同律确认）** |
| 组合最小化：smallest composition、无叙事性段落混入可视化、控件只在需要时 | §Composition | ppt-design 族「图为主文字辅助」同律 | **已化（同律确认）** |
| mockup 铁律：**NEVER 用可视化 CSS 变量/工具类**（产品面自定 token）；`light-dark()` 跟随宿主外观 | §UI mockups | n/a（宿主 mockup 面）；纪律记录 | **记录** |
| 图表 a11y：每图给屏读摘要、轴/单位/直接标注、color+shape 双编码、`prefers-reduced-motion` | §Charts | 本仓 data-viz 族既有纪律面 | **已化（同律确认）** |

⇒ zcode 篇**无代码落点**：可化部分（设计纪律）本仓已有覆盖；宿主协议面不适用。诚实口径：**本篇 zcode 部分 = 对照确认 + 四条「记录」**。

---

## 5 落地产物（R-P79 接线证据）

| 文件 | 面 | 生产消费者 |
|---|---|---|
| `crates/nt-neocode-rules/src/nt_neocode_notify.rs` | `NotifyRoute::Osc` + `OscNotifyKind`（777/9/bel）+ `OSC_NOTIFY_BUDGET_BYTES` + `osc_sequence` + 卫生/截断私有件 | `cmd_notify` → `emit_osc_notice`（`neotrix-core/src/bin/nt_neocode.rs`） |
| `crates/nt-neocode-rules/src/lib.rs` | re-export（`osc_sequence` / `OscNotifyKind` / `OSC_NOTIFY_BUDGET_BYTES`） | 同上 |
| `neotrix-core/src/bin/nt_neocode.rs` | `NotifyRoute::Osc` 臂 + `emit_osc_notice`（TTY 门 + 方言解析 + 状态行） | 直接 CLI 面 |

接线判据：`neocode notify` 在 `NEOCODE_NOTIFY_ROUTE=osc` 下：TTY ⇒ 直写序列；非 TTY ⇒ 回退 stderr 行 + 状态行注明（见 §6.3 实跑）。

---

## 6 实测记录

### 6.1 rules 测试（全 crate）

```
cargo test -p nt-neocode-rules --lib    → 488 passed / 0 failed（2026-10-19 21:13 实测，osc_mut2 ps1；ps0 同）
```

### 6.2 变异探针（新判据必须先证明会失败）

| 变异 | 期望（恰 1 红） | 实测 |
|---|---|---|
| M1 `sanitize_control` 摘除（恒等） | `osc_sequence_sanitizes_control_chars` | ✅ 恰 1 红 ＋ RESTORED_OK |
| M2 字节预算截断摘除（恒真短路） | `osc_sequence_respects_byte_budget_and_keeps_title_identity` | ✅ 恰 1 红 ＋ RESTORED_OK |
| M3 Osc9 标题前缀整式改写（直取正文） | `osc_9_sequence_uses_title_prefix_and_title_fallback` | ✅ 恰 1 红 ＋ RESTORED_OK |
| M4 `bel` 方言映射摘除 | `osc_kind_env_defaults_to_777_and_rejects_unknown` | ✅ 恰 1 红 ＋ RESTORED_OK |

PS0/PS1：488p/0f 全绿（各变异相 RC=101）。各相还原后 sha256 逐字节核对
（`RESTORED_OK`×4，sha=214311d34627d933；探针不留驻工作树）。

### 6.3 bin 面实跑（TTY 门两路）

```
build RC=0（2026-10-19 21:16 实测；cargo build -p neotrix --bin neocode → target/debug/neocode）
① 非 TTY（stdout 进文件）：stdout `osc-非TTY（已回退 stderr 行）` ／ stderr `[nt_notify] smoke-t：smoke-b` ／ stdout 无 ESC —— ✅
② TTY 模拟（script -q /dev/null pty）：`\x1b]777;notify;smoke-t;smoke-b\x07` 字节级 grep —— ✅
③ TTY + KIND=9：`\x1b]9;smoke-t：smoke-b\x07`（全角「：」标题前缀帧）字节级 grep —— ✅
```

---

## 7 已知边界与后件

1. **grapheme 完整性**：上游说「preserving whole graphemes」；我方截断走 **char 边界**（中文/常规 emoji 不断裂；ZWJ 组合 emoji 理论上可裂）。后件：引 `unicode-segmentation` 时升级为 grapheme 边界。
2. **OSC 99（Kitty）**：未实现（多段协议）；`from_env("99")` 显式回退 777+warning（不许静默假装支持）。
3. **settle 门**：属未来 hooks→notify 自动来路的前置；显式 CLI 来路不受影响。
4. **tmux passthrough**：运维注记（`set -g allow-passthrough on`），本仓不代设。
5. **blender 篇全部为对照/记录**（无代码落点）；job 层语义等上游 hooks 超时定义出台再评估。
6. **zcode 篇宿主面不搬**；其「状态快照替换 + 载入不写」语义已在 §4.1 记录备用。


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：docs/architecture/absorption/ABSORPTION-DSH-TUI-2026-10-12.md:1
- 落点：crates/nt-neocode-rules/src/nt_neocode_input.rs:1
- 落点：crates/nt-neocode-rules/src/nt_neocode_notify.rs:1
- 落点：plugins/scripts/ops/nt_build_lock.sh:1
- 落点：plugins/skills/design/design-core/SKILL.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
