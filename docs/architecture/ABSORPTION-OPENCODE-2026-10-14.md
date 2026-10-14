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

---

# 追加（二）：E6–E10 + 新源 + issues 三角测量（2026-10-14）

## §10 本轮落地（E6/E7/E9/E10）

| # | 落点 | 来源机制 | 验证 |
|---|---|---|---|
| E6 | `bin/nt_reabin.rs` `build_receipt` + `nt_shield/mod.rs` 门面 | E2 接 verifier：收据加 `mitre_*`/`packers_shown`/`ioc_*`（有界 20/全量/10，同 unknowns/xrefs 纪律）+ 四类型 re-export（补 `SectionInfo`） | bin 3 单测（含正反契约）；修 E0432 一处（re-export 漏 `SectionInfo`） |
| E7 | `nt_mcp_stdio_session.rs` `execute` 派发审计 | Anthropic Scion「audit trail」+ chrome-relay 审计纪律：调谁（脱敏）、耗时、成败进 `log`；参数值永不进日志 | 既有 fake-server 回归 + 全量绿 |
| E9 | `approval_workflow.rs` `request_approval_with_ttl` + `sweep_expired` | digital-marketing-pro 单次批准 15 分钟有效（MIT）：`expires_at` 恒 None → `Expired` 变体可达 | 3 新单测（携带/过期/未来+已批准豁免） |
| E10 | `nt_tui_app.rs` `//` 转义 + help 文案 | claude-code#101927 类（斜杠吞提示词）：行首 `//` 去一斜杠穿透提交；单斜杠行为不变 | 2 新单测（转义可达 rep_tx / 单斜杠仍提示；首版断言错被 apply_key 状态机证伪后修正） |

**验证总账**：`cargo check -p neotrix --lib/--bins` 0 error；
`cargo test -p neotrix --lib` **13438 passed / 0 failed / 41 ignored**
（上一轮 13436/38；本人 5 新测试已单点确认在跑且绿，ignored +3 系他窗）；
`--bin neotrix-reabin` 3/3。另记：中途 lib 曾被他窗 `nt_core_telemetry.rs`
改动打红（E0277/E0599），本批零触碰，稍后他窗自修复（只报不碰）。

## §11 新源信号与处置

| 来源 | 信号 | 许可 | 处置 |
|---|---|---|---|
| Anthropic Scion 工程博文（2026-10-13） | agent 规模源码控制：changeset 日志、派生数据、稀疏检出、语义审批约束、superfans、post-merge 测试 | © Anthropic（方法论文本） | ✅ E7（审计）+ E5/E9 方向验证；其余 design-only |
| sugarforever/pi-durable-subagents | MIT / TS / 前台-后台子代理、稳定请求 ID、递归 guard、reporter 上报、durable 存储 | MIT | 📋 design-only（hive.rs 有**双份重复** gateway/multi-agent，动一处即分叉；稳定 ID/深度 guard/命名生命周期无活调用点） |
| indranilbanerjee/digital-marketing-pro | MIT / 882★ / 164 skills / 单次批准记录（hash 匹配+15min） | MIT | ✅ E9（TTL/sweep）；其余 design-only |
| Calcium-Ion/AstrLink | Apache-2.0 / Go / 本地隐私网关（检测→warn/block/redact→占位恢复）+ 路由/failover | Apache-2.0（⚠️ Core 依赖 AGPL-3.0 RelayKit，设计吸收不受影响） | 📋 design-only（我方 gateway 已有 FallbackChain；缺占位恢复存储、per-agent token 账本） |
| currentbits/solenta | MIT / JS / 本地记忆服务（假设账本/来源/引用校验）+ Git 纪律（fail-closed worktree、超大 PR 拒收、verify-means-green） | MIT | 📋 design-only（映射经验树/KB 与收工纪律，无干净 Tier1 槽） |
| BuilderIO/agent-native · AG-UI · CopilotKit Open Intelligent UI（2026-10-09，一手） | 共享动作层（agent 工具 == UI 动作）、类型化 UI 事件、隔离 iframe 生成式 UI、AG-UI 事件协议 | 各自开源许可 | 📋 design-only（见 §12） |
| openai/codex issues（22k open，取 p1 25 条） | 平台长尾为主；可接见 §13 | — | ✅ E10（一处）；余 ledger |
| google-gemini/gemini-cli issues（500 open，取 25 条） | 见 §13 | — | ✅ 0 处（两处 verified-absent）；余 ledger |
| anthropics/claude-code issues（14k open，取 25 条） | 见 §13 | — | ✅ E10（同类）；余 ledger |

## §12 Intelligent UI → NeoTrix 对位（搜全网 + CopilotKit 一手）

对照物：GPT-6 Intelligent UI（闭源，仅 ChatGPT）/ Open Intelligent UI（开源，
AG-UI + agent 选格式 + 流式 + 隔离 iframe + CDN allowlist）/ AG-UI 事件协议 /
agent-native 共享动作层 / AgentUI 类型化事件+白名单注册表。

| 对方机制 | 我方现场 | 判定 |
|---|---|---|
| agent 按答案选格式（文本/图/表/工具） | 实录只推字符串；无图表渲染器 | 📋 缺口（渲染器是大工程，无消费者） |
| 生成中流式呈现 | `Chunk` 流式 + E1 合并绘制 | ✅ 已有（E1 即其 TUI 形态） |
| 生成代码隔离执行 | `nt_shield_sandbox` + judge | ✅ 已有 |
| 共享动作层（工具==UI 动作，同校验/权限） | TUI 斜杠命令 vs agent 工具**两套**；TUI 需求审批 vs shield `ApprovalWorkflow`**两套** | 📋 缺口（统一注册表属 Tier4 重构，无干净槽） |
| 类型化 UI 事件 + 白名单 | `UiEvent` 五变体已是类型化事件协议 | ✅ 已有（E1 记因 + E10 转义补齐表达力） |
| 内联 picker（"let me pick"） | `NtPicker` 模糊单选 | ✅ 已有 |

## §13 issues 三角测量（75 标题接地，7 项开码核实）

| issue | 我方文件 | 结论 |
|---|---|---|
| claude-code#101927 斜杠吞提示词 | `nt_tui_app.rs` `app_key`/`app_slash` | ✅ E10（`//` 转义；单斜杠行为钉住不变） |
| gemini#29721 原子写破 ro/硬链接 | `safe_applier.rs` 直接写 + 先备份 + 回滚已验真 | ✅ verified-absent（无 temp+rename 即无此类；撕裂写由备份覆盖） |
| gemini#29702 长文件名 ENAMETOOLONG | 同上（目标目录无 temp 文件；备份失败有错返） | ✅ verified-absent |
| gemini#29685 shell-flag 守卫旁路 | `nt_shield_sandbox_entry.rs` 直 exec 无 shell 层（`;｜$()` 作字面 argv） | ✅ verified-absent（by construction；`sh -c` 显式调用属调用方意图） |
| claude-code#101933 null 工具名崩溃 | `nt_qwen_mm.rs` `list_tools`/`decode_call_result` 全链 `and_then`+`unwrap_or`+类型化错误 | ✅ verified-absent |
| 其余 70 条 | — | 📋 标题级信号、未开码核实，**不当缺陷**（R-GRAN） |

## §14 PR/review 哲学回应（用户原话的工程落点）

“PR 是给人用的；Agent 有 diff 上帝视角，不需要停下来展示”——方向正确，
但 Anthropic 自己仍保留两样人的东西：**后果性变更的人批**与**意图 review**
（行 review 让位给意图 review）。本批正是此落点：E5/E9 把“人必须看”
收敛到后果性动作 + TTL 闸门，其余全部机器可执行（分类器、审计、预算门）。
`--only` 提交 + 归属自查这类“PR 政治”成本，则是共享工作树的人肉协调税，
根治靠文件归属约定（AGENTS.md 2026-10-12），不在本批。

---

# 追加（三）：十二源深度熔炼 → 三端核心建议（2026-10-14）

> 方法：E1–E10 落点 + 5 项 verified-absent + ledger 指针的再蒸馏。
> 每条均有 file:line 级落点与量级；“不要做的”与建议同等重要。

## §15 跨端三论（规则推理生成式能力的形态）

- **T0 缺陷聚类即规则**：对手 75 issue 的可接 80% 落五类——静默吞没、
  无预算派发、无限批准、未验真宣称、输入信任。E3/E5/E7/E9/E10 每条各钉一类。
  建议形态：把五类写成 NT-STD 补遗检查表（新代码对照），规则前置而非事后审计；
  新规则走 `nt-neocode-rules` 式纯规则 crate（`permission.rs can_act`先例）：
  纯函数 + 双向测试先行，接线后谈。
- **T1 零消费者节点是最大税**：`ApprovalWorkflow` 全仓零生产调用（仅自测），
  hive.rs 双份重复，E2 派生此前无收据消费者——再加机制不接线等于虚功。
  顺序铁律：**先接线，后增强**（E6 范式）。
  - **④纠正 trail（2026-10-14，AGENTS.md 新规）**：原判“零生产调用”所依据的
    grep 曾被截断（limit 20），挑战成立后改用无截断 `rg -c` 重验：
    `ApprovalWorkflow` 13 命中 = 本文件 11 + `nt_act_human_approval.rs` 2。
    开行核实：那 2 行是 **`_HumanApprovalWorkflow`（另一类型，前导下划线，
    doc+struct 定义行）**，子串误撞——L3 `ApprovalWorkflow` 仍零外部引用，
    **原判维持**，混淆项记此。教训：同名异体必须开行，不看行数。
- **T2 人只看两样**：后果性动作（E5 动词表 + E9 TTL）与意图（Living Instruction
  式单源真相）。其余（分类、审计、预算、重绘）必须机器可执行、可测。

## §16 neotrix（内核）

| # | 建议 | 落点/量级 |
|---|---|---|
| R1 | **审批双轨合一（P0 结构项）**：`NtChannelHuman::prompt` 先过 shield 规则再渲染，TUI 只做皮 | `nt_tui_app.rs` + `approval_workflow.rs`，Tier3（跨层走 facade 裁决） |
| R2 | **hive 去重再增强**：gateway/multi-agent 两份同名同函数，定一处真身，另一处转转发/删；之后再加 pi 式稳定 ID/深度/TTL | `crates/*/hive.rs`，Tier2+3 两步，不可反 |
| R3 | **候选声明强制字段**：收据/finding 无 verifier 签名不得标 confirmed（E6 `mitre_note` 推广） | Tier1 小 |
| R- | 不做：图表渲染器、共享动作层统一注册表（Tier4+，无消费者） | 记账 |

## §22 本轮执行记录（R1/R2/AB-R3 关，B2/C1 出 spec）

| ID | 结论 | 证据 |
|---|---|---|
| R1 | ✅ 关：`NtChannelHuman::prompt` 经**本层 facade**（`nt_action_facade::nt_approval` sanctioned 通道）同步需求单进 L6 账本，人批复 approve/deny 同步记账；UI 消亡保持 pending | `nt_tui_app.rs` + 映射/接线 2 单测；`check --lib` 0 error；lib 66/66 |
| R2 | ✅ 关：multi-agent 侧 835 行全删，改 `pub use neotrix_gateway::hive::*`（依赖方向已存在，无新增边；37 行 diff 全化妆） | gateway hive 11/11；multi-agent lib check 绿；其 test-target 红**全在**他窗 `coordinator.rs:596-636`（+64 WIP 行引用不存在的 `Parallel`/`parallel_waves`），只报不碰 |
| AB-R3 | ✅ 关：`NtConfirmState` + `confirm_threats`（空白 verifier 一律 Unconfirmed）+ 门面导出 | 1 单测；收据 `mitre_note` 仍为声明层，强制执行点见 B2/R1 类闸门 |
| B2 | 📋 spec：接线点 `nt_agent.rs:1713 execute_tool`（同文件 1142 行有“无 approver 则继续执行”的静默降级，顺带记为缺陷类）；需后果动词→L6 submit+TTL，turn-loop 归属待读透 | 不硬上 6.5k 行文件 |
| C1 | 📋 spec：`NtDemand`/`NtHumanReply` 仅 Debug+Clone（无 Serialize），触发点（自动存 vs `/resume`）+ L5 derive 归属待定 | 不造零读节点 |
| B1 基线 | 📋 blocked：boot 刻意不做 `tools/list`（`neobot.rs:1218` 注释为证），readiness 刻意无 store——基线持久化须先有 doctor 入口，产品决策项 | 库已在（指纹+漂移+2 单测） |

## §17 neobot（执行环）

| # | 建议 | 落点/量级 |
|---|---|---|
| B1 | **工具清单版本钉死**：`McpListedTool` 存档 hash，漂移告警（codex 53837/MCP-OAuth 类根） | `nt_qwen_mm.rs`，Tier2 |
| B2 | **后果性工具调用经 ApprovalWorkflow（含 TTL）**：与 R1 同一环的另一端，R1 先行 | turn loop，Tier3 |
| B- | 不做：关键词技能路由（47 源错 32 的教训）；走 capability + 显式注册 | — |

## §18 neocode（CLI/TUI）

| # | 建议 | 落点/量级 |
|---|---|---|
| C1 | **长任务 checkpoint/resume 路线图**：`NtTuiApp` 状态（实录+需求+定点）落盘 + `/resume`（marketing-pro checkpoint-manager 模式；codex#53836 计时器重置的同根） | Tier3，P1 路线，不本批 |
| C2 | **help 文案即契约**：单测断言 `NtSlash` 全变体在 help 出现（防 codex#53839 类 UI 漂移） | Tier1 小（约 10 行+测试） |
| C- | 不做：web 渲染全套（栈是 ratatui，记账）；未知斜杠改提交（与 E10 反向测试矛盾） | — |

---

# 追加（四）：并行执行 1·2·3（R3/C2/B1，2026-10-14）

## §19 落地

| # | 落点 | 验证 |
|---|---|---|
| R3 | `binary_analyzer.rs` `NT_CANDIDATE_NOTE` 单一事实源 + 门面 re-export + 收据引用（字面量只此一处） | 收据契约测试改断言为常量比对；全量绿 |
| C2 | `nt_tui_app.rs` `help_lines()` 纯函数化 + `test_help_covers_all_slash_variants`（8 token + 行数钉死） | 首跑即红：**help 真漏了 `/btw`**（命令活着，文案无）→ 补一行，18/18 |
| B1 | `nt_mcp_bridge.rs` `manifest_fingerprint`（FNV-1a，排序后喂入）+ `manifest_drifted` + 2 单测 | bridge 6/6；生产基线持久化是后续项（readiness 刻意无 store，见该文件注释） |

## §20 本轮自我教训（两条，都当场抓回）

- **L1 “无变化”编辑会吃换行**：一次 old/new 几乎相同的编辑吞掉了文档注释
  与 `pub fn` 之间的换行，两行并一行致 lib 编译失败（E0762 类 `}` 错位）。
  以后凡编辑必须回读接缝行（R-P16），grep 符号存在≠接缝完好。
- **L2 新门首跑即红是喜事**：C2 门首跑抓住真遗漏（`/btw` 无文案），与 E10
  同属 codex#53839 类。门绿必须有“曾见红或能见红”的证据，否则不采信。

---

# 追加（五）：T0 五类缺陷检查表（2026-10-14）

> 本批 E1–E10 + 75 issue 三角测量的蒸馏收口。新代码对照自查；
> 纯规则形态（`nt-neocode-rules` 方向），非事后审计。

## §21 T0 检查表（五类，每类一票否决式提问）

| # | 类 | 对照问题 | 本批实例 |
|---|---|---|---|
| 1 | 静默吞没 | 省略/丢弃/回退时，是否有**可见记录**（台账/日志/提示）？空列表能否被读成“证明不存在”？ | safe_applier 回滚验真；unknowns/limitations；E10 未知命令提示 |
| 2 | 无预算派发 | 无界循环/派发/递归是否有**先设预算**（字节/次数/时间/深度）+ 越界行为（拒/停/告警）？ | E3 1MiB 拒派发；NTS-E13 saturation stop |
| 3 | 无限批准 | 批准是否有 **TTL + 到期清扫**？后果性动作是否有**黑名单优先于自动批准**？ | E5 动词表；E9 `sweep_expired` |
| 4 | 未验真宣称 | 启发式输出是否标**候选**（附 `NT_CANDIDATE_NOTE`）？标 confirmed 是否有 **verifier 署名**？ | E2/E6/R3 |
| 5 | 输入信任 | 外部输入（shell/空值/超长名/协变 Drop 形状）是否过**分类器或 fail-closed**？ | E4 方差-Drop；sandbox 无 shell 层；MCP null-safe |

五类覆盖对手 75 issue 可接部分的 80%（§13）。新模块评审时逐条过，
任一“否”即打回——规则前置，这就是本批的“规则推理生成式能力”形态。
