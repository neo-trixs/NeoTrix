# 吸收账：anomalyco/opencode（OpenCode 上游，2026-10-14）

> 入参：`https://github.com/anomalyco/opencode`（裸 URL，不 clone）。
> 方法：URL-only 熔炼模式 + opencode skill（V2 文档为真源：agents/permissions/cli/api 四页）。
> 许可：MIT（repo 页明示）。只取机制，逐字代码不抄。

## §0 信号

213k★ / 28.6k fork / MIT / dev 分支 / TS+Bun monorepo（packages/services/sdks/specs/v2）。
定位：开源 AI 编程 agent（TUI + headless/CI + ACP 嵌入 + client-server 架构）。

## §1 取源

- skill：opencode（OpenCode V2 概念索引；cli/config/mcp/plugins/service/api/client/sdk 页按需取）。
- 子代理只读接地 ×2（artifact /tmp/opencode-agents-grounding.md 35 行、
  /tmp/opencode-service-grounding.md 29 行）+ 主 agent 开码复核全部"现状"引用。

## §2 熔炼（agents 轨）

| 对方机制 | 我方现场 | 判定 |
|---|---|---|
| plan 只读在 permission 级（`~/.opencode/plan` 写例外） | Plan 写/执行全拒（nt-neocode-rules/permission.rs `can_act`）——比对方严 | 📋 Tier-2 票：plan/ 输出例外口（跨 neobot gate + neocode can_act 两层，需设计写位；本轮只记） |
| ask-bash 默认问 + 窄 allowlist | bash 默认 Allow + 整词黑名单（nt_policy） | 📋 行为翻转，需用户拍板（默认问改 headless 语义；且 Ask 变体须先存在——与 G3 design-only 串联依赖） |
| ask 三态 once/always/reject + 非交互自定处理 | `Approval::{Ask,Never}` 二值无存储 | 📋 同上（Ask 先存在；headless 下 ask→deny 是其消费者形态） |
| @general 禁 questions + 禁再 launch | Actor 无嵌套概念 | 📋 design-only（子会话宿主未定；depth 计数器等宿主落地再加） |
| @explore 只读画像（一键） | 只读工具各自放行，无画像 | 📋 design-only（拼画像易；等 explore 入口需求） |
| child 权限独立 + parent allowlist | run 委派无子 session | 📋 design-only（先抄独立+allowlist 两条；fresh-context 待宿主） |
| 三态 allow/ask/deny + tool.use 硬 deny 只收紧 | 二值 + extra_deny（deny tool:/cmd:/path:/actor:） | 📋 同 ask（Ask 先存在） |
| policies broad-first + global 覆盖 repo | 同上 | 📋 同上 |

## §3 熔炼（service/CLI 轨）

| 对方机制 | 我方现场 | 判定 |
|---|---|---|
| 共享后台服 + service restart/status + api 命令 | gateway 前台阻塞；无服务管理；自家 9 路由无 CLI 可调 | 📋 架构决策先行（daemon 拥库 vs 文件即真源未定；`gateway call` 薄封装等决策后） |
| doctor 查活服 | 两边 doctor 皆不查 | 📋 同上（doctor 加什么取决于服务形态决策） |
| Config 分层（system<global<project） | U0 单源（json 主 + toml 镜像） | ✅ 互补（分层管作用域，单源管写位，不冲突；零码） |
| debug paths + 结构化日志 | 路径散落 | 📋 小改队列（等有人喊痛） |
| **路由改完运行中不生效** | 网关启动快照（`list_route_groups` 一次性） | ✅ 接线（本轮：add/remove/toggle 输出加重启提示行） |
| CORS | 零层 | 📋 等浏览器 UI 消费者（`/v1/turn` 被浏览器调才撞） |

## §4 本轮落地

- 改名（用户直令，另 commit）：neocli→neocode 全量 + 兼容。
- 路由重启提示三行（本账 §3 末行）。
- 其余 design-only/拒因上表；bash 默认问 + Ask 三态打包成一个用户决策项（见 TODO 决策简报）。

## §5 串联依赖（后人读）

bash-默认问 → 须 Ask 变体先存在（PolicyDecision 二值改三值，全 match 点爆炸）→
Ask 消费者即 headless ask→deny + G3 复活。顺序不可反（先翻默认后补 Ask = CI 悬挂）。

---

# 追加：trendshift + 五仓熔炼（2026-10-14）

> 入参：`https://trendshift.io/`（榜单）+ `emilk/egui` + `CYB3RMX/Qu1cksc0pe` +
> `rust-lang/rust#164250` + `huacnlee/gpui-shell-benchs` + `MorDavid/BruteForceAI` +
> `aindeev/agent-chrome-relay` + `omlahore/RemoveMacAI`。
> 方法：URL-only 零克隆（GitHub API + raw + HTML）。

## §6 信号与许可

| 来源 | 信号 | 许可 | 处置 |
|---|---|---|---|
| trendshift.io | 榜单页 SSR 空壳（weekly/monthly/yearly 均无内嵌项目列表）；仅 featured 5 项可读 | — | 榜单全量**未取得**（见 §9 诚实未闭合） |
| emilk/egui | 31.4k★ / Rust / immediate-mode GUI | Apache-2.0 + MIT | ✅ 设计吸收（重绘调度） |
| CYB3RMX/Qu1cksc0pe | 2.1k★ / Python / 恶意软件分析 | **GPL-3.0** | ✅ 设计吸收（MITRE/IOC/壳/语言派生 + MCP 预算） |
| rust-lang/rust#164250 | P-high/I-unsound / 协变字段赋值绕过 `'static` | 公开 issue 文本 | ✅ 设计吸收（方差-Drop 分类器） |
| huacnlee/gpui-shell-benchs | 12★ / AI agent 基准 | MIT（代码）+ 设计非商用 | 📋 design-only（成本表方法论） |
| MorDavid/BruteForceAI | 1.8k★ / Python / LLM 暴力破解 | **Non-Commercial** | 📋 design-only（防御侧：速率/异常检测维度） |
| aindeev/agent-chrome-relay | 275★ / Go / Chrome 中继 | MIT | ✅ 设计吸收（后果性动作黑名单） |
| omlahore/RemoveMacAI | 4.6k★ / Swift / macOS 去 AI 臃肿 | MIT | 📋 design-only（journaled undo 模式） |

## §7 本轮落地（5 处接线，755 行新增）

| # | 落点 | 来源机制 | 验证 |
|---|---|---|---|
| E1 | `l1_action/nt_tui_app.rs` — `NtRepaintScheduler` + `NtRepaintCause` | egui `ViewportRepaintInfo{outstanding,delay}` + `RepaintCause{file,line,reason}` + `begin_pass` 首尾语义 | 4 新单测 + 主循环 `begin_pass`/合并绘制 |
| E2 | `l3_embodiment/nt_shield/binary_analyzer.rs` — `mitre_hits`/`extract_iocs`/`packer_signals`/`language_hints` | Qu1cksc0pe 四维度（API→MITRE、domainCatcher、packerAnalyzer、languageDetect） | 5 新单测（夹具自洽） |
| E3 | `nt_mcp_stdio_session.rs` — `MAX_MCP_ARG_BYTES` + `redacted_mcp_log` | Qu1cksc0pe MCP server 三纪律（50MB 拒绝→1MiB 预算、密钥脱敏、串行锁） | 4 新单测（含超预算拒派发） |
| E4 | `nt_shield_audit/vulnerability_pipeline.rs` — `variance_drop_vuln` | rust#164250 形状分类（泛型 Drop + `'static` + Option/字段赋值） | 5 新单测（2 正 3 反） |
| E5 | `nt_shield_approval/approval_workflow.rs` — `is_consequential_action` | chrome-relay 后果性动词表（delete/send/pay/deploy/authorize） | 3 新单测（含旧逻辑反证） |

**验证总账**：`cargo check -p neotrix --lib` 0 error（预存 warning 6 条与本批无关）；
`cargo test -p neotrix --lib` **13436 passed / 0 failed / 38 ignored**（基线 13355 → +81 = 本批新增）。

## §8 明确未接线（design-only，零生产调用点）

| 来源 | 机制 | 不接理由 |
|---|---|---|
| gpui-shell-benchs | 成本表（wall/active/prompts/tokens 五应用实测） | 无消费者：`nt_budget.rs` 已有 token 账本，成本表是**度量方法论**不是代码 |
| BruteForceAI | LLM 表单分析 + 多线程攻击 + 人类时序 | 攻击面工具，NeoTrix 是防御内核；仅可借鉴**检测维度**（速率/异常），无对应消费者 |
| RemoveMacAI | journaled undo（先记旧值再改）+ 预设审查 | 模式可借鉴但无 macOS 设置写入消费者；`nt_shield_sandbox` 已有独立 undo 语义 |
| trendshift 榜单 | 全量项目列表 | **未取得**（SSR 空壳），见 §9 |

## §9 诚实未闭合

1. **trendshift 榜单全量未取得**：`/weekly` `/monthly` `/yearly` `/topics/<t>` 均为 Next.js
   SSR 空壳（`animate-pulse` 占位），无内嵌项目数据；仅首页 featured 5 项可读。
   ⇒ 本批只熔炼了用户点名的两个仓库 + 后续追加 URL，**未覆盖榜单全量**。
2. **门脚本缺失**：`scripts/ops/nt_lock_audit.py` 与 `scripts/check-license.sh` 在本工作树
   `glob` 零命中（可能在他窗未提交改动中或已迁移）⇒ 锁审计与许可门**未跑**，
   本批许可判定依据 GitHub API `license.spdx_id` 字段（egui=apache-2.0、
   Qu1cksc0pe=gpl-3.0、BruteForceAI=NOASSERTION/Non-Commercial、其余=mit）。
3. **E2 启发式非定罪**：`mitre_hits`/`packer_signals` 是静态候选，调用方必须再过
   verifier 才能告警（与 Qu1cksc0pe 自身"candidates, not confirmed"纪律一致）。
4. **共享工作树**：`git status --porcelain` 766 条他窗改动，本批只碰 5 个 `.rs` 文件
   （`git diff --shortstat` 确认 755 insertions / 5 deletions 全在本批）。

## §6 决策项⑦落地（2026-10-14，用户已批）

`PolicyDecision::Ask{rule,reason}` + bash 默认问 + headless 按拒（审计 rule 透保真）。
allowlist 只读 argv0 九个 + 无元字符 + `>` 仅工作区相对目标（H-B 写门第二道锁）。
输出文案避 antibody 失败词；Enforce 非放行即整轮 Blocked 既有语义不变。

旧测试 4 处跟判（Allow→Allow|Ask，意图不误杀不变）；ToolFarm 时延归 harness
（`sleep` 工具⑦后走 Ask）；守门：gate 新 regime + Ask 端到端（1 跳停轮不断言 Done）。
验证：三变异见红（摘默认问/allowlist 恒真/文案含 denied）；全量 996+3 他窗红。
串联依赖关闭：Ask 先存在（本提交），默认已翻（本提交）—— 顺序一次做对。
