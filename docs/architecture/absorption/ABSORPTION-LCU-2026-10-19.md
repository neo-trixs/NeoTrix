# ABSORPTION-LCU-2026-10-19

> NTS-B10 URL-only 熔炼 · 化为已有 · **未克隆**（raw.githubusercontent.com 取件：`LICENSE`、`scripts/native/lcu-owner-auth.swift`、`README.md`）。
> 落地：`crates/neotrix-neobot/native/nt_owner_auth.swift` + `src/nt_owner_auth.rs` +
> `lib.rs`（`pub mod`）+ `bin/neobot.rs`（`cmd_approvals_decide` 前置认证）—— **同会话接生产（R-P79）**。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `amontlabs/lcu`「Codex computer use, decoupled from the Codex app」 |
| 许可 | **MIT**（raw `LICENSE` 实测：`MIT License` / `Copyright (c) 2026 Amont Labs`） |
| 定位 | 把 Codex 的 computer-use 运行时解耦给任意 harness（需本机装官方 ChatGPT 桌面 app 供运行时；LCU 负责装配与适配） |
| 关键件 | `scripts/native/lcu-owner-auth.swift`（Touch ID/密码主人认证，退出码协议）· `lcu apps allow/revoke`（Touch ID 管理的常驻批准清单）· `lcu-approve` Claude Code 审批卡适配 |
| 自述边界 | **「A guard against accidents, not a security boundary」** —— 同账号任何进程可改批准文件或传 `--unattended`；自述承认非安全边界 |
| 本仓熔炼焦点 | 审批路径的**人本面证明**（模型可唤起提示、无法代为作答）—— 补 CLI 写口 `approvals approve/deny` 的「模型自批」缺口 |

## §1 熔炼映射

| # | Pattern（机制） | NeoTrix 节点 | 判定 |
|---|---|---|---|
| 1 | **`LAContext.evaluatePolicy(.deviceOwnerAuthentication)` 人本面认证**：Touch ID，回退登录密码；"the model cannot see, press or fake the pane" | `crates/neotrix-neobot/native/nt_owner_auth.swift`（内嵌 `include_str!`）+ `nt_owner_auth::require_owner_auth` | **接线 · 落地**（同会话接生产：CLI `neobot approvals approve/deny` 前置） |
| 2 | **退出码协议**：0 通过 / 1 取消或失败 / 2 不可用（无图形会话或缺认证方式）/ 64 用法 | `nt_owner_auth::classify_exit`（1:1 映射 `Ok`/`Denied`/`Unavailable`/`Setup`；异常码与信号终止同判 `Setup`） | **接线 · 落地**（单测 `classify_exit_maps_protocol_codes`） |
| 3 | **图形会话预检 fail-closed**：`CGSessionCopyCurrentDictionary` 查 `kCGSSessionOnConsoleKey`；SSH/后台启动 ⇒ 提示无法展示 ⇒ 立即 2（不等待） | 同 helper（逐行同构，注明出处）；Rust 侧所有非 `Ok` 均 `Err`（**拿不到 Ok 就不落决议**） | **接线 · 落地** |
| 4 | **读面免费、写面过人**：`lcu apps` 列表免费；`allow`/`revoke` 需在场的人应答（"an agent running them is stopped by the prompt"） | 读面（`approvals list`/桌面任务页）无认证；写面（`approvals approve/deny` CLI）认证在 `open_store` **之前**（认证不过 ⇒ 库都不开） | **接线 · 落地** |
| 5 | **诚实边界声明**：「防误触的护栏，不是安全边界」写进产品文案 | `cmd_approvals_decide` 的 eprintln 与错误文案（"决议必须来自人本面"）；本档 §4 如实列残余向量 | **接线 · 落地**（口径吸收） |
| 6 | **常驻批准清单 + Touch ID 管**（`lcu apps allow/revoke`；高风险应用带警告；Terminal/iTerm2 硬拒） | neobot 审批现为 `allow_once`/`deny` 单次制（`findings` 决议）；**无**常驻允许清单、无风险分级/硬拒清单 | **ledger-intake**（触发=neobot 引入跨会话常驻批准时） |
| 7 | **审批卡 UI 模式**（Allow this conversation / Always allow（运行时允许才给）/ Deny；高风险应用换词警告） | 桌面审批面已有单次批准/拒绝（任务页 + 生成式面板块）；"Always allow" 与风险分级同 #6 | **强确认 · 零动作**（单次制部分已具备；余项归 #6） |
| 8 | **`--unattended` 逃生门的自述风险**（"for disposable sandbox machines"；同账号可传） | 本仓审批**不设** env/flag 逃生门（认证不可用即 fail-closed，宁可不可用不可放行） | **强确认 · 零动作**（有意不吸收该逃生门） |

## §2 接线（落地细节）

- `crates/neotrix-neobot/native/nt_owner_auth.swift`：与 `lcu-owner-auth.swift` 同构（头部注明出处与 MIT），仅改名（`nt-owner-auth`）；swiftc 实测编译通过。
- `crates/neotrix-neobot/src/nt_owner_auth.rs`：
  - `require_owner_auth(reason, cache_dir)`：`ensure_helper` 取（必要时 `swiftc -O` 编译一次到 `<cache_dir>/bin/nt_owner_auth`，之后复用）→ 执行 `--reason` → `classify_exit`；
  - 非 macOS ⇒ `Unavailable`（LCU 同款边界）；
  - 单测：协议码映射 + `ensure_helper` 真编译出可执行文件（⛔ 不跑需人应答的认证流程）。
- `crates/neotrix-neobot/src/lib.rs`：`pub mod nt_owner_auth;`（`lib.rs:105`）。
- `crates/neotrix-neobot/src/bin/neobot.rs` `cmd_approvals_decide`：认证在 `open_store(&cfg)` **之前**；失败文案含「可改用桌面界面点击或重试」（桌面点面 = 人本面，无需重复认证）。
- 效果：**模型自己调 CLI 也批准不了自己的 finding** —— 提示只能由在场的人在 Touch ID/密码框上应答。

## §3 演化账本（ledger-intake）

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 常驻批准清单（跨会话，Touch ID 管理） | neobot 需要「Always allow」类记忆批准时 | `lcu apps allow/revoke`：列表免费，改面 Touch ID；可传 app 名/bundle id/路径；运行中的会话立即拾取变更；高风险应用带运行时自己的警告；Terminal/iTerm2 等直接拒 |
| 应用风险分级 + 硬拒清单 | neobot 管理第三方应用（computer 控制面）时 | 高风险（浏览器/密码管理器）转词+警告；硬拒清单独立裁决 |
| 审批即问卡（question card 触发"needs input"标记） | neobot 引入「审批未决 ⇒ 会话标记待输入」时 | Claude app 的 question card + 终端 approval pane 双面；本仓桌面任务页 + 生成式面板 `approvals` 块已是同类物的简化形 |

## §4 注记（口径与勘误）

- **零克隆**：`LICENSE` / `scripts/native/lcu-owner-auth.swift` / `README.md` 均 raw 直取；未跑仓库脚本、未装其依赖。
- **残余向量（如实列，不粉饰）**：认证加的是「CLI 写口」这一向量；**仍存**：① 同账号进程直接 sqlite 写 `findings` 表；② bash `osascript` 点桌面窗按钮（合成输入）。identity/OS 沙箱 = 未来工作。**LCU 与我们都不是安全边界**（其 README 原话与本档口径一致）。
- 有意**不吸收** `--unattended` 式逃生门：本仓口径是「认证不可用 ⇒ fail-closed」，宁可功能不可用也不放行（与 LCU 的沙箱机用途不同）。
- 与 #1 的差异点：LCU 由 `lcu apps` 子命令组织认证；本仓把认证接到审批决议路径（`approvals approve/deny`），并把「不可用」与「拒绝」分成两类错误（`Unavailable` vs `Denied`），便于上层文案区分「换个路子」与「你刚拒绝了」。


## 证据

- 落点：crates/neotrix-neobot/native/nt_owner_auth.swift:1
- 落点：crates/neotrix-neobot/src/nt_owner_auth.rs:1
- 落点：crates/neotrix-neobot/src/lib.rs:1
- 落点：crates/neotrix-neobot/src/bin/neobot.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
