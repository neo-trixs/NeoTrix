# 吸收记录：Grok Bot 家族四源逆向 + 审批卡经验熔炼（2026-10-13）

- **记录日期**：2026-10-13
- **用户要求**：利用 NeoTrix 的 REA 逆向分析 mac 本机上的 Grok Bot，吸收其经验；
  后补三份本地源码：`grok-bot-0.18-reconstructed-main`、`lorca-cli-v0.1.11`、`OpenMausBot-0.1.100`
- **方法**：REA 静态解析（`nt_reabin` + `BinaryAnalyzer`，Mach-O 真实解析）+ 安装体动态取证
  （进程/权限/沙盒/用户数据键）+ 三源码逐条读码 grounding，**设计级熔炼，不搬代码**
- **落点**：
  1. `rea_smelt` 收据 ×3（KB `~/.neotrix/knowledge.db`，本会话已写，键见 §6）——生产接线经既有 `nt_reabin` 工具完成；
  2. `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
     （`ApprovalManager` 新增 watching 抑制 / grace / 用户消息解散语义 + 单测）——**待他窗构建退出后实施**（本记录先行，代码随后，见 §7）

---

## 1. 四源取证（每源实际读了什么）

### 源 A — 本机安装体 `Grok Bot.app` 0.70.2（主逆向对象）

| 项 | 值（实测） |
|---|---|
| 路径 | `/Applications/Grok Bot.app` |
| 版本 | `0.70.2`（`Info.plist: CFBundleShortVersionString`） |
| Bundle ID | `com.anysphere.sand`（Anysphere 即 Cursor 出品方 ⇒ Cursor/Sand 分支改名包） |
| URL Schemes | `grokbot` / `sand` |
| 主二进制 | `Contents/MacOS/Grok Bot`：Mach-O arm64 thin，52K，16 cmds（`otool -hv`：NOUNDEFS DYLDLINK TWOLEVEL PIE） |
| Electron | Framework 42.1.0（181MB），`app.asar` 41M（739 条目，`dist/` 占 738） |
| `package.json`（asar 根） | `name: sand` / `productName: Grok Bot` / `homepage: https://cursor.com` / `main: dist/electron-main/main.cjs` / `@anysphere/*: workspace:*`（monorepo 形态铁证） |
| `dist/` 切分 | `electron-main`（main.cjs + main-app/main-core/proto/onepassword-connection-service/chrome-import-worker + 34 locales）/ `electron-preload`（5 个：avatar/mount-panel/vnc/webview/preload）/ `local-exec-daemon`（1）/ `native`（2）/ `node-agent-coordinator`（1）/ `renderer`（596）/ `deps`（26） |
| 原生 `.node` | `cursor_proclist`（导出 `getDescendantPids/getSystemMemoryInfo/getProcessInformation`：进程树自检能力）/ `sand_notification_settings` / `tree-sitter` 系 |
| `native/` 双架构通用二进制 | `sand-op-launcher`（133K：`SecStaticCodeCheckValidity + SecRequirementCreateWithString` 后 `execve`，先验签再执行 + `getuid/getpwuid`）/ `sand-webauthn-signer`（4.8M：`IOHIDManager + CCRandomGenerateBytes`，硬件密钥隔离进程） |
| Computer Use 独立服务 | `Helpers/Grok Bot Computer Use.app`：`co.anysphere.grok-bot-computer-use` v1.0.0，LSMinimum 14.0，LSUIElement 后台；四项 usage 描述（Accessibility/AppleEvents/Contacts/ScreenCapture）；entitlements 仅 2 项（apple-events + addressbook），与主 Helper 的 JIT/unsigned-mem/disable-library-validation 三宽松形成**特权分离对照** |
| 更新 | Squirrel 框架（导出 `SQRLUpdater/SQRLShipItLauncher/SQRLZipArchiver` 全套） |
| 崩溃上报 | crashpad handler 注 `--url=https://f.a.k/e`（上报地址已脱敏占位） |
| 沙盒进程 | Helper 以 `--type=utility --service-sandbox-type=network` 等 seatbelt 参数运行；GPU 独立进程 |
| 网络（`lsof` 实测） | 主进程 `198.18.0.1:60359 → 198.18.0.29:443 ESTABLISHED`（198.18/15 为 BENCHMARK 段，疑经本地 TUN/代理，见 Clash Verge/Shadowrocket 并存；不断言对端身份） |
| 用户数据（仅键名，不读值） | `Preferences: [browser, spellcheck]` / `window-state.json: [version, normalBounds, isMaximized]` / `desktop-status.json: [version, pid, appVersion, startedAtMs, signedIn]` / `sand-statsig-bootstrap.json: [config, userId, fetchedAtMs]` / `sand-client-persistence/` 目录（含 1 blob）/ `sand-secrets.json` 0600（**未读内容**） |

REA 静态解析（`nt_reabin --json`，本机实跑，conf 0.92 `runtime_verified`，`structure_resolved=true`）：

| 二进制 | sections | imports | exports | 代表导入 |
|---|---|---|---|---|
| 主启动器 | 4 | 2 | 1 | `ElectronMain/ElectronInitializeICUandStartNode/IsRunAsNodeEnabled` |
| Helper | 18 | 3 | 1 | + `sandbox_init_with_parameters/sandbox_apply/os_log/pthread` |
| CUGrokBotService（fat 切片后） | 37 | 37 | 1 | Swift 符号（`CUMessages.GrantState/ContactCard`：授权态 + 联系人名片） |
| cursor_proclist.node | 12 | 2 | 1 | napi 全套 + `getpid/host_statistics64/mach_host_self` |
| sand-op-launcher（通用，双架构） | 10 | 3 | 1 | `SecStaticCodeCheckValidity/execve/realpath` |
| sand-webauthn-signer | 16 | 4 | 1 | `IOHIDManager*/CFRunLoop*/CCRandomGenerateBytes` |

### 源 B — `grok-bot-0.18-reconstructed-main`（0.18.0 非官方重构，研究项目）

实际读：`README.md` / `PROVENANCE.md` / `NOTICE.md` / `SECURITY.md` / `package.json` / `docs/ARCHITECTURE.md`。

- 上游钉死：`downloads.cursor.com/grokbot/stable/darwin-arm64/0.18.0/Grok_Bot_0.18.0.dmg`（SHA-256 `a253cc…77d203eb`），`app.asar` SHA-256 `666540…d79c1de58`；Windows 安装包亦 LFS 保留。
- Hybrid 形态：可读 `source/` 编译运行时（electron-main/host/coordinator/local-exec/shared/protocol）+ 保留 checksum-pinned 发货 renderer + 窄 transform（Router 设置 UI）+ 独立 bundle ID + ad-hoc 签名；**上游 updater 默认禁用，Sentry/上报默认关闭**（打包边界守卫 + `reconstructed-updater-guard.test.mjs`）。
- 推理路由：Cursor（默认，沿用既有会话）/ Claude Code / Codex（复用本地登录，零新 key）/ OpenRouter（经 secrets bridge 存 key）；跨路由保留 streaming/thinking/reactions/MCP；本地用量记账（声明为 activity record 非发票）；可选本地 Docker 沙盒（仅 loopback、只读 content-addressed 挂载、coordinator 连接前校验）。
- **Evidence-only reconstruction rule**（`PROVENANCE.md` §"Evidence-only"）：不可变发行物即产品规格；恢复源码的每一条行为须有至少一个可检 artifact 锚点；UI 恢复须在 evidence catalog/单测/coverage note 中点名锚点；typecheck/build 通过≠来源证明；推测行为 = release-blocking 缺陷。
- 许可：无上游源码许可断言（`NOTICE.md`）；公开发布前须独立权利审查 ⇒ **只取设计，不搬代码**。

### 源 C — `lorca-cli-v0.1.11`（GPL-3.0-only，Rust CLI + AppKit + Go + Expo）

实际读：`README.md` / `ARCHITECTURE.md` / `docs/architecture/bots.md` / `docs/architecture/runtime.md` / 工作区 `Cargo.toml`。

- 三进程：App（仅与本地 CLI 说话，localhost websocket，bundle 内自带 CLI 并拉起）→ CLI（keys + agent loop，`127.0.0.1:4862`，prod/dev 双实例 `~/.lorca`/`~/.lorca-dev` + 端口/应用 ID 隔离）→ Relay（axum + SQLite/Postgres，零知识：opaque blobs + 公钥，签名挑战认证）。
- 身份/设备模型：keypair 身份；Device 记 `os`；桌面 os 即 **Runner**，手机永为 Device 非 Runner；provider 凭证归属账户（DEK 加密 `credentials` blob漫游）；bot 运行于唯一 Runner；跨 Runner turn = 密封 job 信封经 relay，离线等待，5 分钟上限跳过。
- 群聊编排（`run_room`）：mentions 优先轮询 → `room_turn` Job（全 transcript + 临时 cue）→ `PASS` 不成泡；有回复则再轮（仅听过新消息者），静默轮或第 4 轮（winding-down）结束；bot 间 `message_bot` 8 跳熔断；新用户消息等当前 turn 落定后开新 room。
- Routines：bot 自有（`routines` 工具自建/改/停/跑/删）；schedule 间隔或 cron（Runner 本地时区，≥5min）；**check 脚本**（≤8000 字符 codemode，只读工具 + `models.ask()` 小模型 + `store/load`，5min 上限，空返回零 turn）；7 天无交互自动暂停（`paused_reason: away`）。
- Memory（`crates/cli/src/memory.rs`）：`MEMORY.md` 策展（每 turn 预算 200 行/24KB，超量提示压缩；只经 `memory_update` 的 dated entry：append/replace/supersede/remove，防并发覆盖）+ `memory/<topic>.md` + `memory/log/YYYY-MM-DD.md` 日记（`memory_log` 追加，永不进 prompt，`recall` 按词+时间检索）；**写前 credential scrubber**（API/AWS/GitHub/bearer/JWT/私钥块/`password:` → `«redacted N chars»`）；压缩前静默 **memory flush** turn（仅两个记忆工具，失败/2min 超时记日志照常压缩；`LORCA_MEMORY_FLUSH=0` 可关）；**recent-work brief**（他聊近 2 天最新各一，≤10 行/350 tokens，放 transcript 后**不进 system prompt**以保 prompt cache）。
- 自更新：仅 release-ci 构建可自替换（`update::SELF_UPDATING`）；`lorca-cli.json` + Ed25519 签名清单（SHA-256 + size）；归档校验→新二进制自报版本→rename 就位（旧版保留）；turn 空闲才重启（macOS/Linux `exec` 保 pid，Windows exit 75 交 supervisor）；**3 次起不来回滚旧版并拉黑该版本**；`update.json` + machine blob 载 version/update state 供各端展示与远程触发（请求不带下载地址：Runner 只装自己清单里的）。
- 通知：turn 落定/失败/待确认三事件；手机推送 ChaCha20-Poly1305（`nonce||ciphertext`，`push` 作 AAD，iOS CryptoKit 可开）；**watching 抑制**（正看的 chat 不推端、mac 端不弹）+ **3s grace**（读标记/处理决定到达即取消）；重复卡片更新不重报告警； Apple/Google/relay 仅见 "New reply" + 密文。
- 用户消息解散提问：新用户消息到达即解散当前提问（命令卡/权限卡），动作不执行，调用返回"用户写了别的"提示并建议收尾（除非消息本身就是答案）；队列消息 `queued` 态 + `send_now` 立读（后台化运行中命令后 `StepInterrupt` 取消步骤）。
- 许可：`Cargo.toml` workspace `license = "GPL-3.0-only"` ⇒ **设计级 only，零代码移植**。

### 源 D — `OpenMausBot-0.1.100`（Apache-2.0，`enterprise/` 另许可，独立开源项目）

实际读：`README.md`（480 行全）/ `docs/decision-model.md`。

- 双进程：App（React+Tailwind，无自有传输：HTTP 命令 + 单 SSE 流折叠状态）+ Harness（`127.0.0.1:8799`，拥有全部 agent 进程；driver registry + fan-in event bus；permission broker）；transcript/keys/events 落 `~/.openmausbot`。
- Driver SPI 极小：每 provider 一文件 + 一行注册；未知 driver 降级 `unavailable` 永不炸舰队；BYO engines（ACP CLI / OpenAI-compatible endpoint 零代码接入）；自定义 MCP 零代码接入。
- 审批卡：shell/文件编辑/提问全部 inline 卡（Allow/Deny/聊天内回答）；云机与本机一视同仁。
- 密钥写-only：App Settings 粘贴一次即持久化+热重载；UI 永远只见 `configured` 标志；`GET /api/config` 不返值；diagnostics 导出掩码。
- 可移植 team 包：Markdown + YAML frontmatter（一键安装整队：bots/channels/playbooks/连接位/起步 notes）；**包内永无凭证/会话/权限/记忆/算力**；貌似密钥文本主动剥离；导入方新 bot 全 Ask、skills 关、routines 暂停；连接保持关闭待逐个批准。
- Webhook 接收器最小面：`127.0.0.1:8800`（`OMB_PORT+1`），仅 `/health` + 密钥 `/hooks/…`；Bearer 优先（密钥不进 URL/日志）；能力 URL 仅作兼容。
- MCP 出站有界：stdio MCP 只暴露 team 控制平面（查 bots/channels、读 transcript 页、建配/发活/等完/切模/打断）；**不暴露 approval grants、删除、任意设置、凭证、算力生命周期**。
- 本机控制安全门：macOS/Ubuntu-Xorg 显式 opt-in；Wayland 真实席位门未决期间** fail-closed**（永不起 Cua、不留旧 opt-in）；Linux 打包器 tag-pinned 上游归档，验 size/SHA-256/成员 allowlist/内部可执行 hash；已装应用永不下载/自更新原生自动化代码；Cua MIT/SIL OFL 注意 + SBOM + CycloneDX 随运行时发货。
- 决策模型（Jev/TypeSafe）：room `Auto` 时 @无人消息问谁答（0.6 阈值单答/群答/回退 lead）；**fail-open**（无 key/关/超时/网络错/HTTP 错/答案不合法 ⇒ 与没它完全一致；每答案先验后用）；日志 `~/.openmausbot/decider-log/YYYY-MM.ndjson` 0600，**无消息文本/bot 描述/key，只有 16 字符 stateHash**；key 写-only（桌面进 OS 加密 store 经 `OMB_JEV_API_KEY` 注入，server 备 `config.json` 0600；保存前先一次微型试调，被拒不存）；评测 `room-routing.eval.test.ts` 53 标注样本默认跳过（`OMB_JEV_LIVE_EVAL=1` 才跑，约 $0.002/次）。
- 许可：Apache-2.0（`enterprise/` 另许可，本次不碰）⇒ 设计级熔炼，署名链入本记录。

---

## 2. 许可状态（如实记录，B10.4 唯一硬停项）

| 源 | 许可 | 取证 | 吸收方式 |
|---|---|---|---|
| 安装体 0.70.2 | 商业闭源（Developer ID 签名，Team `DCNK4UB866`） | `codesign -dv` 实测 | 仅元数据静态分析（头/节/导入/权限/架构），**不反编译、不搬代码** |
| 重构 0.18 | 无上游许可断言，研究项目（`NOTICE.md`） | 已读 | 设计级 only |
| Lorca 0.1.11 | `GPL-3.0-only`（workspace Cargo.toml） | 已读 | 设计级 only，零代码移植 |
| OpenMausBot 0.1.100 | Apache-2.0（`enterprise/` 除外，未碰） | README §License + LICENSING.md 存在（未深读全文，设计级吸收不触发分发义务） | 设计级熔炼 |

---

## 3. 缺口陈述（NeoTrix 侧 grounding，读函数体）

`ApprovalManager`（`nt_shield_approval/human_approval.rs`，GenAI human-in-the-loop 形态：RiskLevel 四档 + `auto_approve_below` + 超时 + 审计）**缺三条 Grok Bot 家族已验证的语义**：

1. **watching 抑制**：Lorca 双端"正看的不打扰"、OpenMausBot"无自有传输、状态折叠"——NeoTrix 无"当前正看 chat"概念，待审动作推送无抑制位，cms/网关层只能全量打扰。
2. **grace 期**：Lorca 3s grace（读标记/决定到达即取消）；NeoTrix `submit_request` 即入 pending，`check_timeouts` 只认超时，无"发出后 N 秒内被消费即静默完成"路径。
3. **用户消息解散提问**：Lorca"新用户消息解散当前提问、动作永不执行"；NeoTrix pending 卡只能等批准/拒绝/超时，无"用户说了别的 ⇒ 自动取消且动作不跑"的 fail-closed 路径。

（`required_approvers` 字段仍为 nt-unwired-spec 声明态——本次不动，免与未知他窗意图冲突。）

---

## 4. 刻意未移植（及其原因）

- Electron 主/Helper/Renderer 多进程实现、asar 内容、preload 脚本逻辑：商业闭源 + 与 Rust 无关。
- Lorca 的 relay/配对/E2E/群聊机、OpenMausBot 的 driver/harness/Boat/Cua/Composio/Jev 调用代码：GPL 约束或 provider 侧逻辑，与 `ApprovalManager` 正交；只取**判据**（阈值/超时/掩码/最小面/fail-open），不取实现。
- `enterprise/`（OpenMausBot）：另许可，未读未碰。
- 任何凭证值、密钥、用户聊天内容：始终不读不记（本次仅记录**键名**）。

---

## 5. 熔炼方案（判据移植，1 行惯用法级之外的最小改动）

在 `ApprovalManager` 内新增（预计 +80 行含单测，零新模块，零新依赖）：

- `watching: Option<String>`（当前正被用户注视的 chat；`set_watching/clear_watching`）+ `is_watched(chat)` 查询位，供推送层"正看的不打扰"。
- `grace: Duration`（默认 3s，对标 Lorca）+ `drain_grace()`：发出后 grace 内被"已读/已处理"标记的 pending 请求静默完成（`Cancelled`，动作不执行），不记打扰。
- `dismiss_on_user_message(chat)`：用户在某 chat 发了新消息 ⇒ 该 chat 全部 pending 请求转 `Cancelled`（fail-closed：动作永不执行），返回被解散 id 列表；调用方按 Lorca 语义向 agent 回"用户写了别的"提示。
- `ApprovalStatus::Cancelled` 变体（`Pending/Approved/Rejected/Expired` 之外的新终态；`stats()` 单列计数，不混入 approved/rejected）。
- 单测（先红后绿，R-GRAN-3）：watching 抑制查询、grace 内消费静默完成、grace 外仍 pending、用户消息解散 pending 且已完成不受影响、Cancelled 计入 stats。

---

## 6. 真实验证（本会话已完成部分）

| 判据 | 命令/位置 | 结果 |
|---|---|---|
| REA 静态解析 | `./target/debug/neotrix-reabin --json <6 二进制>` | 6/6 `runtime_verified` conf 0.92 |
| KB 生产接线 | `./target/debug/neotrix-reabin <3 主二进制>`（不带 `--json`） | 3 收据已写：`bin_1791855608_Grok Bot_4` / `bin_1791855608_Grok Bot Helper_18` / `bin_1791855608_CUGrokBotService_37`（`kv_store.namespace='rea_smelt'`，已用 sqlite 复核） |
| 安装体动态 | `ps/lsof/codesign/plutil/otool` | §1 表格全体有命令出处 |
| 三源码 grounding | 逐文件 `Read`（见 §1 实际读清单） | 许可 + 机制双落实，无关键词猜 |
| 代码熔炼 | `human_approval.rs`（干净文件，他窗未碰，mtime 远超 10min） | **待实施**（他窗 `cargo test … binary_analyzer` 编译中，禁并行构建/编辑期编译，见 §7） |
| 锁审计 | `python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src` | 改 `.rs` 后重跑（待实施后） |

---

## 7. 并发纪律备注（本会话实测）

- 主工作树含他窗 WIP（`git status` 约 30+ 项含 `nt_reabin.rs`/`binary_analyzer.rs` 等 4 个 30min 内改动 `.rs` + untracked `package.json` 即 Grok Bot 0.70.2 内容，`git log` 显示其不在 HEAD）。
- 他窗 `cargo test -p neotrix --lib nt_shield::binary_analyzer`（PID 38580，rustc 100%）与本会话**全程并行** ⇒ 本会话**零 `cargo` 调用**（AGENTS.md：禁多窗口同时跑全量构建；LESSONS L3：并发编译告警可能是中间态）。
- 故 §5 的 `.rs` 改动**故意延后**：先落本记录（新文件，零编译影响）+ KB 收据（repo 外），待他窗构建退出、`find … -mmin -10` 干净后，另起小步实施 + `cargo test -p neotrix --lib nt_shield_approval`（输出落文件，不接管道）+ `nt_lock_audit.py` 重跑。
- **不提交**：共享 index 下 `--only` 取工作树内容，无法排除同文件他人 hunk（2026-10-12 实测）；且近 10min 内 4 个 `.rs` 有他窗改动 ⇒ 本会话结束时仅留工作树改动 + handoff，不执行 `git commit`。

---

## 8. 可复用经验清单（指针，不存快照）

- 特权分离：Computer Use 独立应用 + 2 项最小 entitlements vs Helper 三宽松（JIT/unsigned-mem/disable-validation）⇒ agent 动作面与渲染面永不同权。
- 先验签再执行：`sand-op-launcher`（SecStaticCodeCheckValidity → execve）；WebAuthn/HID 隔离进程。
- Harness 本地环回：Lor `127.0.0.1:4862` / Maus `127.0.0.1:8799+8800`；relay/Webhook 最小面；密钥写-only + 0600/0700（Lorca 0600/0700 实测行，keychain 为 open 点已声明）。
- 编排有界：8 跳熔断 / 4 轮封顶 / 5min 跨机等待 / PASS 不成泡 / 未知 driver 不炸舰队 / Wayland fail-closed。
- 记忆卫生：预算封顶 + 原子写 + 先 scrub 后落盘 + 压缩前 flush + recent-brief 不进 system prompt（保 cache）。
- 自更新可信：Ed25519 清单 → 版本自报 → 空闲重启 → 3 振回滚 → 清单外不装。
- 决策有界：fail-open + 先验后用 + 无文本日志（stateHash）+ 保存前试调。
- 取证纪律：evidence-only（无锚点不立论，推测 = release-blocking）——与本仓 R-GRAN 同构，已在 §5 落为审批语义而非空话。
