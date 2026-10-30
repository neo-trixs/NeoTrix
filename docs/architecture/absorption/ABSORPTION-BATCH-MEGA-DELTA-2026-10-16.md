# ABSORPTION-BATCH-MEGA-DELTA-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。背景：用户一次抛入 500+ URL（巨表）。
> 先查已吸收覆盖（`grep -li` 实测，见 §3），巨表中约九成为：已入库源的重复、
> `github.com/topics/*` 分类页、arxiv/blog/docs 非代码实体、无效入参——全部记名
> 不立案，不逐条 fetch（硬凑即注水）。仅 8 个高信号未覆盖源做 repo 页全文取证。
> 以下为己方表述。

## §0 八源信号（repo 页全文取证）

| # | 源 | 规模/许可 | 信号 |
|---|---|---|---|
| 1 | `bytedance/deer-flow` | 83.9k★/11.7k fork，MIT | SuperAgent harness 2.0（ground-up rewrite）：subagents＋memory＋sandboxes＋skills＋message gateway，分钟到小时级任务；prompt overlays（免改模板扩展提示）；per-model `request_admission` 限流（默认关）；`make doctor`/`support-bundle`（redacted 诊断）；多 tracing 后端；`contracts/` 事件流契约 |
| 2 | `elder-plinius/T3MP3ST` | 6.5k★/1.4k fork，**AGPL-3.0** | 多智能体进攻性安全元 harness（recon→exploit→report，8 operator kill chain）；`verify-claims`（27/27，全部 headline 从 committed JSON 重算）；诚实状态表（Stable/Experimental/roadmap 三档，不掺）；egress-scope containment（默认开，越 scope 拒行）；coordinated-disclosure pipeline（OSV＋live PoC＋refuter）；XBEN 90.1% pass@1（单 agent，非 swarm，明确声明） |
| 3 | `nanobrowser/nanobrowser` | 14.1k★/1.5k fork，Apache-2.0 | 浏览器 agent 扩展：确定性浏览器控制层（无 AI、元素 ID 绑定、真输入、动作收据）；Ask/Auto 双模式＋站点级 Allow/Ask/Block；页面文本只当数据不当指令（prompt-injection 立场）；本地模型（Ollama/LM Studio）+云端；记忆/长任务自动摘要/聊天历史 |
| 4 | `khoj-ai/khoj` | 37.7k★/2.5k fork，**AGPL-3.0** | 个人 AI second brain（自托管，RAG＋agents＋自动化＋deep research，多端：Browser/Obsidian/Emacs/Desktop/Phone/Whatsapp） |
| 5 | `anthropics/skills` | 181k★/21.5k fork，Apache-2.0 为主（docx/pdf/pptx/xlsx 四技能 source-available 非 OSS） | Agent Skills 官方规范：SKILL.md＋YAML frontmatter（仅 `name`＋`description` 两必填）；`spec/` 规范＋`template/` 模板；marketplace 分发（`/plugin marketplace add`） |
| 6 | `tobi/disktree` | 3.0k★/182 fork，MIT，Rust＋GPUI | 磁盘 treemap：dust 式 rayon 并行扫描；clippy all＋pedantic 全当 error（例外逐条书面）；removal 规则逐条测试（只删扫描根下、挂载点拒绝、trash 优先、永不经 shell）；`a` 键给 coding agent 导出清理 prompt（含路径校验要求） |
| 7 | `Tencent/AI-Infra-Guard` | 6.9k★/664 fork，Apache-2.0（朱雀实验室） | AI 红队平台：agent-scan＋skill-scan＋mcp-scan＋AI infra 漏洞扫描（2000+ CVE 规则，146 组件）＋jailbreak 评测；SkillTrustBench T01–T09 九类 taxonomy（skill-scan F1 0.9848）；loss-of-control benchmarks（FORGE-Bench、RogueHandoff-20）；规则 YAML 化可 PR 扩展 |
| 8 | `Aider-AI/aider` | 49.6k★/5.1k fork，Apache-2.0 | 终端 pair programming：repo map（全仓地图）；git 自动提交；lint/test 自动修循环；100+ 语言；leaderboard 方法论 |

## §1 熔炼映射

| Pattern（出处） | NeoTrix 节点 | 判定 |
|---|---|---|
| subagents＋memory＋sandbox＋skills＋gateway 编排（deer-flow） | `crates/neotrix-multi-agent` 编排＋池/油门＋KB | 确认 · 方法论（长 horizon 任务分解同构；prompt overlays 记 intake） |
| per-model request admission 限流（deer-flow，默认关） | 池推导/油门门/预算守卫 | 强确认 · 零动作（同一 disiplin：超限先降级不烧穿） |
| `verify-claims` 全 headline 从 committed 产物重算（T3MP3ST，AGPL 只取设计） | 新门 `--selftest` 活/死双夹具＋门自证纪律 | 强确认 · 零动作（第二独立源支撑同一纪律） |
| 诚实状态表 Stable/Experimental/roadmap（T3MP3ST） | 门记录带时间戳＋“报 PASS 却不可能失败先修裁判” | 强确认 · 零动作 |
| egress-scope containment 默认开（T3MP3ST） | shield scope＋redaction 边界 | 确认 · 方法论 |
| 确定性控制层（无 AI、元素 ID 绑定、动作收据）（nanobrowser） | typed 契约＋evidence ledger 拉取模型 | 强确认 · 零动作 |
| Ask/Auto＋站点级 Allow/Ask/Block（nanobrowser） | gated 门＋signoff 分级＋owner 拍板 | 确认 · 方法论 |
| 页面文本只当数据不当指令（nanobrowser） | Ă hook 不可信数据边界 | 强确认 · 零动作 |
| second brain 自托管 RAG＋agents（khoj，AGPL 只取设计） | 记忆簇（AI-MEMORY＋BATCH-18 已深吸） | 确认 · 零动作（互证，不重复记） |
| SKILL.md＋两字段 frontmatter＋spec/template（anthropics/skills） | `plugins/skills/`＋check-skill-gate＋SKILL.md 规范 | 强确认 · 零动作（官方规范与我方纪律同构；source-available 四技能只取思想） |
| clippy all＋pedantic 全 error＋removal 逐条测试（disktree，Rust） | `forbid(unsafe)`＋workspace lint＋prune 双闸 | 确认 · 方法论（trash-优先≈fail-soft 同源） |
| SkillTrustBench T01–T09 taxonomy＋F1 0.9848（AI-Infra-Guard） | check-skill-gate＋nt_agents_guard | 强确认 · 强化方向（taxonomy 可借为门判据词汇，记 intake，不改门） |
| MCP-scan＋2000+ CVE 规则 YAML 化（AI-Infra-Guard） | nt_mcp_bridge 缺口表＋ContractRegistry | 确认 · intake（等网关 `/v1/trade/*` 落地自然成 MCP 工具源，见 ERP-CRM §17） |
| loss-of-control benchmarks（AI-Infra-Guard） | EVO eval＋veto 绕过 WARN 审计 | 确认 · 方法论 |
| repo map 全仓地图（aider） | nt_locate＋.project-map＋task-index | 强确认 · 零动作 |
| git 自动提交（aider） | `commit --only`＋归属自查＋收工义务 | 确认 · 方法论（方向相反记差异：aider 全自动，我方半自动归属制——共享树并发下全自动即污染，见 2026-10-12 实测） |
| lint/test 自动修循环（aider） | implementer TDD＋门自证 | 确认 · 零动作 |

## §2 接线

无（17 确认/互证；2 intake：prompt overlays、SkillTrustBench taxonomy 借词，均不改现有门与代码）。
本轮为设计级批量轮，无活落点新增，不碰 `.rs`（R-P79：无消费者不强接）。

## §3 巨表分诊台账（去向总账）

取证方法：`grep -li <名> docs/architecture/ABSORPTION-*.md` 逐名实查（2026-10-16）。
类别定义：**已入库**＝既有落账覆盖，不重熔；**重复**＝巨表内多次出现，只计一次；
**非实体**＝topics 分类页/arxiv/blog/docs/x.com/drive/google-doc/无效串，无项目实体；
**本轮新熔**＝§0 八源。

| 类别 | 代表（原文照录，抽样） | 去向 |
|---|---|---|
| 已入库·记忆簇 | `mem0ai/mem0`、`topoteretes/cognee`、`getzep/graphiti`、`letta-ai/letta`、`mem0ai/openmemory`、`vectorize-io/hindsight`、`volcengine/OpenViking`、`NevaMind-AI/memU`、`memvid/memvid`、`khoj-ai/khoj`（本轮互证） | BATCH-18-MEMORY＋AI-MEMORY，不重熔 |
| 已入库·技能/harness | `obra/superpowers`、`github/spec-kit`、`Fission-AI/OpenSpec`、`Devin-AXIS/jev-dsh-decision`、`qybaihe/mu` | SUPERPOWERS＋HARNESS2＋MATRIX-20 等 |
| 已入库·浏览器/计算机操作 | `browser-use/browser-use`、`trycua/cua`、`browser-use/macos-harness`、`browser-use/browser-harness` | COMPUTER-USE-2026-10-08，不重熔 |
| 已入库·安全 | `Teycir/BurpAPISecuritySuite`、`mukul975/Anthropic-Cybersecurity-Skills`、`NationalSecurityAgency/ghidra`、`frida/frida`、`mitmproxy/mitmproxy`、`skylot/jadx` | BATCH16-20＋MATRIX-20＋REA 系列 |
| 已入库·研究/交易 | `jordan-gibbs/hyperresearch`、`TauricResearch/TradingAgents`、`dsh-market/dsh-market`、`hikariming/dshfind`、`yetone/magpie`、`noahdunnagan/fsearch` | HYPERRESEARCH＋BATCH-18＋UI 系列 |
| 已入库·杂项 | `openai/skills`、`deepseek-ai/deepseek-harness`、`openclaw/*`、`ollama/ollama`、`langgenius/dify`、`OpenHands/OpenHands`、`anomalyco/opencode` 等 | 各归属档，不重熔 |
| 重复（巨表内多发，抽样） | `browser-use/jev-ultrafast`（10+ 次）、`yibie/awesome-autoresearch`、`mem0ai/mem0` 系（4×）、`Panniantong/Agent-Reach`（8+ 次）、`msitarzewski/agency-agents`（8+ 次）、`diegosouzapw/OmniRoute`（8+ 次）、`zhaoxuya520/reverse-skill`（8+ 次）、`yetone/magpie`（4×）、`jordan-gibbs/hyperresearch`（5×）、`Tencent/AI-Infra-Guard`（2×）、`DreDabe/auto-reply`（2×，已熔 b81ef628a） | 只计一次，多发不加权（注水禁令） |
| 非实体·分类页 | `github.com/topics/ai-agents`、`…/game-engine`、`…/dsh`、`…/awesome-list` 等全部 `/topics/*` | 记名剔除（分类页无项目实体） |
| 非实体·论文/博客/文档 | 全部 `arxiv.org/*`、`alphaxiv.org/*`、`*.md` 博客站、`trendshift.io`、`cue.im`、twitter/x、drive.google、docs.google、youtube 类 | 记名剔除（无代码实体；论文思想已由各簇设计吸收覆盖） |
| 非实体·无效串 | `utm_source=opensourceprojects.dev&ref=opensourceprojects.dev`（裸 query）、`conversation_id:2083519855203078320 github`、`https://github. com/miqdadbadjuber/anti-slop`（空格断裂）、`arxiv. org/abs/…`（空格断裂）、`http://` 空串 | 无法取证，剔除 |
| 记名（未覆盖但无活落点，不取证） | `microsoft/markitdown`（文档转换，nt_file_ability 域无缺口）、`Aider-AI/aider`（本轮已取证见 §0-§1）、`langflow`/`n8n`（工作流 UI，非 Rust 核）、`milvus`（向量 DB 基建）、`crawl4ai`（爬虫库）、`qwen-code`（代码 agent）、`claude-code-templates`/`codebuff`/`opencodex`（模板/包装器）、`MemTensor`/`SimpleMem`/`ownmem`/`anton`（记忆小件，簇已深吸）、`DeepSeek-V4*`（模型权重非代码）、`aigclink/geolook` 等单工具 | 记名不立案（硬凑即注水；有活落点时再立项） |
| 本轮新熔 | §0 八源（deer-flow / T3MP3ST / nanobrowser / khoj / anthropics/skills / disktree / AI-Infra-Guard / aider） | 本档 §1–§2 |

## 附：许可边界

- MIT：deer-flow、disktree（可取设计）。
- Apache-2.0：nanobrowser、AI-Infra-Guard、aider、anthropics/skills 主体（可取设计；其 docx/pdf/pptx/xlsx 四技能 source-available 只取思想不取逐字）。
- AGPL-3.0：T3MP3ST、khoj（⛔ 只取设计，不取码）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
