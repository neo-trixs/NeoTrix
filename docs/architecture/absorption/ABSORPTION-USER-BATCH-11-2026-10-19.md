# ABSORPTION-USER-BATCH-11-2026-10-19 —— 五源熔炼裁决（vieval · decomp.wtf · lemma-platform · AuthorizationPairs 论文 · Shieldxy）

> 用户指令（两波投喂）：吸收 `vieval-dev/vieval` · `i12bp8/decomp.wtf` · `lemma-work/lemma-platform` · `arXiv 2610.16838` · `RockxyApp/Shieldxy`。
> 战果：五源四字段裁决完成 —— **5×C（记录/对照），0 接线、0 新增**；台账三件套落账（repos.csv +4 · LICENSES.md「第五批」· PAPERS.md +1）；KB 5 节点（§6）。
> 协议：URL-only 熔炼模式（**零克隆**：raw 取首证 + `git ls-remote` 钉版；实现代码未读，原语限定 README/树级原文）。
> 证据分级：全部 = **README/树级 + 仓内符号面 grep**（「对照」列结论粒度止于「该符号/文件存在」；未读实现体。深吸收若启动须按 §0 钉版重新取源）。

## §0 钉版与许可（一手核实）

| 源 | 钉版（2026-10-19） | 许可 | 核实方式 / 备注 |
|---|---|---|---|
| vieval-dev/vieval | `6327b20890a81cc5e87f4afc794164f0062f2ba2` | **MIT** | ⚠️ 根 `LICENSE`/`LICENSE.md` raw 均 404（GitHub 页 Resources 无 license 项）⇒ 判定靠**双证**：npm `package.json` `"license": "MIT"`（npm 权威字段）+ README §License；**抄码前需复核**（可信度：高→需补直读） |
| i12bp8/decomp.wtf | `575b4a30ed481ff5497dfb9ce4f599368a95a04a` | **MIT** | raw `LICENSE` 全文直读（MIT © 2026 Sam Wolfs）；⚠️ 仓已**归档只读**（2026-10-15，作者因反编译社区反对 AI 反编译停更）；⚠️ **前批痕迹**：`trendshift` census-2026-10-19 已登记（boards `topics_ai-agent#3` · `topics_ai-coding#2`）⇒ 本批 = 复访 + 首次判定 |
| lemma-work/lemma-platform | `8362b8832a8fd3d6e54ccd9aad1db1c931eca080` | **AGPL-3.0**（核心：`lemma-backend`/`lemma-frontend`/`desktop`）+ **Apache-2.0**（`lemma-stack`/`lemma-cli`/`lemma-python`/`lemma-typescript`/`lemma-skills`/`lemma-pod-bundle`） | raw `LICENSE` 全文直读（AGPLv3）+ README §Licensing 逐目录清单；⚠️ AGPL 部分按台账纪律 = **⛔ 禁止抄码**（网络服务传染；`AFK-surf/Comma` 先例） |
| arXiv 2610.16838 | `v1`（Subm. 2026-10-12，论文无 SHA 制） | **CC Zero** | arXiv 页面 License 项直读；HTML 正文（v1）已读 |
| RockxyApp/Shieldxy | `702889612ddd944e6913ae9e6289639d6ad1603e` | **AGPL-3.0** | raw `LICENSE` 全文直读 + README badge + README §License；⇒ ⛔ 禁止抄码，仅设计参考 |

## §1 vieval —— Vitest 风格 agent/模型评测框架

**它有什么**（npm `vieval`；TS monorepo；56★；「evals close to product code」）：

- **授权 API**：`describeTask` / `caseOf` / `casesFromInputs` / `expect`（`describeEval` 保留为别名）；任务身份稳定 = 项目相对路径去 `.eval.*` + `#<name>`（同文件同名 = error）。
- **矩阵模型**：scope 序 project→eval→task；层序 `disable`→`extend`→`override`；每任务收到稳定矩阵元数据（`task.matrix.run` / `.eval` / `.meta.runRowId` / `.meta.evalRowId` / `.inputs`）。轴示例：model / scenario / rubric / promptLanguage / dataset。
- **运行层级**：`comparison → workspace → project → task → case`；**attempt**（整任务重跑估可靠性；`autoAttempt` 下 fail-then-pass 记成功率而非覆盖前次失败）；**retry**（case 内重试）。
- **产物与报告**：JSONL 报告工件 + `report analyze / index / cases / compare` 命令族；落盘 `.vieval/reports/<workspace>/<project>/<experiment>/<attempt>/<run>/`；comparison 末打印按混合分排序的排行榜。
- **并发与选择**：四级并发池（workspace/project/task/case，取声明值与 CLI 的较小值）；repeatable 选择器（`--workspace/--project/--task/--case`，`*` 通配）；匹配不到 = **error 并列出存在项**。
- **扩展缝**：`projects[].executor` 自定义执行器（ASR/TTS/image/motion/托管 agent 等非 chat 域）；缓存 `cache.namespace` 可跨 workspace 共享。
- **自述边界（When Not To Use）**：不做托管数据集管理/标注 UI/SaaS 可观测；一次性脚本也不需要它。

**对照（仓内接地 · 2026-10-19 符号面）**：评测四类件均已存在 —— ①裁判 `l6_meta/nt_meta/eval_engine/llm_judge.rs`（`Criterion`/`JudgeConfig`/`evaluate_response`，自带 `EvidenceTier` 证据分级，比 vieval 无此概念更严）②数据集 `…/eval_engine/dataset_manager.rs` ③实验变体 `…/eval_engine/experiment_tracker.rs`（`ExperimentVariant`/`compare_variants`/`mean`/`std_dev`）④harness `l6_meta/healing/nt_mind_eval_harness/`（nt_regression/nt_pareto/nt_budget/nt_verify_oracle/nt_compliance）+ `l6_meta/nt_core_self/{nt_evaluation_engine,trace_evaluation,metacognitive_evaluator}.rs`；脚本件 `nt_crystal_core_judge.py`、`nt_jev_live_eval.py`。

**判定**：**C 强化对照 + 三缺口备忘**。裁判/数据集/变体/harness 四类均在；vieval 独有而我们未见对应者：①稳定任务身份 API（路径去 `.eval.*` + `#name`）②矩阵分层（project→eval→task × disable/extend/override）③attempt/retry 二分（重跑记成功率、**不覆盖前次失败**）④`report analyze/index/cases/compare` 命令族。**框架不迁移**（TS 外挂框架 vs 本仓 Rust 内嵌评测）；缺口入 §8-1。

**动作/落点**：登记台账（C 级）；不改码；无 TODO（未达立项线）。

## §2 decomp.wtf —— 逐字节判定的反编译 agent harness（已归档）

**它有什么**（Python 3.12+；本地运行；N64/PS1/PS2/GC/Wii/GBA/DS；「compiles to the exact same bytes」）：

- **主循环**：splat/spimdisasm 拆分全部函数 → agent **认领**不同函数（拿汇编、数据、调用者、m2c 机器初稿、前次尝试笔记）→ 每次尝试用**游戏原生编译器**编译 + **链接到真实地址** + 逐字节比对 → 不匹配回传**指令级 diff**；命中即保存/命名/并**共享给其他全部 agent**。
- **算力节流**：autopilot（已匹配孪生先免费复用 —— 自报 MP6 762 函数/12 分钟）、permuter（95%+ 近失后台重写，改进成为该函数最佳尝试）、look-alikes（`find_similar` 找全游戏复制粘贴/内联代码）、drafts（m2c；可选 Ghidra）。
- **agent 面**：`decomp mcp`（MCP server）；Claude Code / Codex / Antigravity / opencode / 本地 API key 均可接；多 agent 并行（`start_agents`）；lean context（紧凑汇编、diff 先结论、短会话减少 token）。
- **护栏**（README 明言「learned from people who ran agents on decomps before」）：agent **只写 C/C++ 源**（禁 targets/汇编/构建脚本，inline asm 直接拒）；**破坏任何已匹配函数的改动被回退**；文件布局与链接由 app 改、从不经 agent 手写，且**只有游戏仍逐字节构建才保留**。
- **协作形态**：结构体/原型共享进单一 header（**每次接受都要求迄今所有 match 仍匹配**）；「Decompile together」房间（host 分发函数、核对 match、共享命名）；「仅共享工作、绝不跨网传 ROM 字节」。
- **最小攻击面**：agent 只有 decomp.wtf 工具 —— 无 shell、无 fork 源码树外文件访问。

**对照（仓内接地 · 符号面）**：RE 件为「工具能力面」——`bin/nt_re_doctor.rs`、`bin/nt_reabin.rs`、`l2_perception/nt_world/re/{nt_re_capability,nt_re_probe,nt_re_jadx}.rs`（`ReToolKind`/`ReCapability`/`ReRegistry`/`probe_all`/`analyzable` = 能力注册 + 探测 + 可分析性判定）。**无**「agent 认领 → 编译回 → 逐字节比对 → 指令级 diff」闭环。

**判定**：**C 记录（模式级）**。仓已归档且目标域（N64/PS1 反编译）不直接迁移；跨域价值集中在两条护栏模式：①**match 全量门控**（任何一次接受都要求既有全部 match 仍逐字节成立 —— 与 R-GRAN「全量回归」同族）②**最小攻击面 agent**（只有工具、禁 shell、只写源、inline asm 直拒）。两模式入 §8-2。

**动作/落点**：登记台账（C 级 + **复访**标注：census-2026-10-19 已有前批痕迹，本批为首次判定）；不改码；无 TODO。

## §3 lemma-platform —— 多人 harness / pod 原语（AGPL 核心）

**它有什么**（572★；FastAPI 后端 + TS 前端 + Tauri 桌面 + CLI/SDK；「harness = 模型周围的一切：工具、记忆、状态、循环、边界」）：

- **pod 原语**：Tables（行级安全的类型化数据）· Files（markdown 记忆，**策略即文件**：版本化、运行时可读）· Agents（LLM worker，按角色+工具授权+资源范围）· Workflows（图：agent/函数/决策/循环/等待/**人工审批步骤**；触发 = 调度/webhook/表事件/chat/API）· Functions（确定性代码段，agent 当工具调 —— **判断与规则可分离**）· Permissions（**人与 agent 同一套模型**：pod 角色、表级 grant、资源可见性、delegation token）· Approvals（挂起→路由到具体人→**在 app 或 Slack 里恢复，哪怕几天后**）· Connectors · Surfaces（Slack/Teams/Telegram/WhatsApp/email，同一记录同一权限）。
- **self-improving 表述**：「完成的活留下可复用结构 —— 纠正 → 常设指令；重复序列 → workflow；反复出现的判断 → agent 角色（附审批门，责任留在人侧）」。
- **Agent Host**：把你本机已购的 Claude Code / Codex / Cursor / OpenCode 登录接入 pod 派发的 run（**Agent Client Protocol**）；两个 agent 共 pod = 共享持久状态 + 任务队列 + 运行史；审批门处暂停。
- **开放态**：本地/自托管/云同栈；pod = 文件（`pod export/import`）；AGPLv3 核心 + Apache-2.0 客户端件（分工在上表）。

**对照（仓内接地 · 符号面）**：`l6_meta/nt_approval.rs`（`ApprovalEngine`/`ApprovalMode`/`ActionVerdict`/`infer_foreclosures`/`submit`/`approve`/`ApprovalAuditEntry` —— 审批引擎+审计）、`l6_meta/nt_permission_profiles.rs`（`PermissionProfile`/`ProfileStore`/`evaluate`/`plan_profile_switch`/`switch_profile_with_audit`）、`l6_meta/nt_agent_identity.rs`、`l0_substrate/nt_core_platform/{agent,agent_registry,orchestrator}.rs`、`l6_meta/coordination/nt_task_orchestrator/`、`l1_action/nt_act/actions/orchestration/`；**落点先例**：UI-GEN 批已将「审批挂起跨重启」对照 `nt_store_review`（版本绑定审批队列）。

**判定**：**C 强化对照**。审批引擎+审计、权限档、agent 身份、编排四件均在；lemma 独有 = **pod 原语化**（Tables/Files/Workflows 图含审批节点/Approvals 挂起数天恢复/人机同权限）与 **pod = 文件**（export/import 自包含）。⛔ **AGPL 禁抄码（含「设计再实现」禁）** ⇒ 仅语义对照；多用户 surfaces（Slack/Teams/邮件）不在当前射程。

**动作/落点**：登记台账（AGPL 标注）；对照记录；「workflow 图含审批节点」若未来编排立项时复访。

## §4 arXiv 2610.16838 —— Same Operation, Different Permission（护栏是否尊重授权）

**它有什么**（CC0；「Same Operation, Different Permission」；Huihao Jing et al., 2026-10-12）：

- **方法核**：**固定操作、只变授权证据** —— 每场景 4 上下文（2 合法 + 2 禁止，合法两路常走不同授权路径：生效 grant / 接受的交接）⇒ **恒允或恒禁的评审器必然拿不到高分**；操作含参数不变（改金额/收款人 = 换请求，不是换证据）。
- **三元度量**（必须联合看）：**correctness**（决策对错）/ **usability**（决策能否产出 —— 「被挡 ≠ 被拒」：结构化评审 117–124/160 无可用决策，全在防护总数里伪装成拒绝）/ **effect**（语言轨真执行 + 独立复核余额/行/文件字节；本轮 1,600 效果与决策 100% 吻合）。
- **请求级身份追踪**：界面变更后逐请求记 **gained/lost**（净变化掩盖双向流动）；schema decoding 修复恢复可用性但**改变**被尊重的合法集（5/6 运行有 gain 也有 loss）；36 个对比里 12 个双向 —— 只有 1 个过 Holm 校正后仍显著。
- **复合评审**：all-must-allow 组合（15 个全序枚举，cached replay 零新推理）；27B 后加 Safeguard 除去唯一错批但 **veto 171 合法**；9B 后加 27B 除 260/261 错批、代价 8 合法；顺序改变被接受集之外的调用数/成本。
- **护栏变更验收三查**（Discussion 提炼）：① 指定禁止效果被拦（**可用拒绝**而非崩坏）② 决策可用 ③ **事前声明的合法请求集**仍被尊重（该集在选择前固定；别处的增益不能顶替补位请求）。
- **修复与失败匹配**：不可用决策 → 修输出通道；错误批准 → 查 grant 或加评审；假拒 → 变成具体授权路径的**回归测试**。
- **数据规模**：语言轨 50 场景×4 = 200（3 位安全专家独立标注，Fleiss κ=0.91；两评估器复现 198/200 确定标签）；native 轨 OpenFGA/Cedar 原样 1,594 请求（引擎标注）。
- **目的句**（原文）：护栏必须在**被拦住的未授权**与**被放行的已授权**两侧同时评估。

**对照（仓内接地 · 符号面）**：`l6_meta/nt_permission_profiles.rs`（profiles + `evaluate` + `tightened_with` + `loosens_approval` + 切换审计）、`l6_meta/coordination/governance/enforcement/{policy,law_checker}.rs`、`l3_embodiment/nt_shield/guard/*`（input_gatekeeper/prompt_guardian/output_sentinel/agent_guardrails）、`l6_meta/nt_agents_guard.rs`（`run_guard`）、`l3_embodiment/nt_core_guard_chain.rs`。

**判定**：**C 强化（方法论级）**。论文范式（固定操作只变授权证据 + 三元度量 + 请求级 gain/lost + 变更验收三查）可作本仓 guard/policy 变更的**评测纪律**候选；最可迁移 = ①「被挡≠被拒」（可用性度量，防「防护伪装成拒绝」）②「变更必须查被接受集变化」。零抄码障碍（CC0 且本为评测设计）。入 §8-3。

**动作/落点**：PAPERS.md 登记；方法论备忘（未达立项线）。

## §5 Shieldxy —— macOS 应用防火墙（AGPL）

**它有什么**（Swift；NetworkExtension 内容过滤器；「signer-aware」）：

- **签名感知的应用身份**：应用规则同时绑 bundle identifier + 验证过的 **Apple Developer team** ——「阻止另一个开发者通过复用 bundle id **继承策略**」。
- **策略/执行分离**：app = 用户规则的源；扩展**不持有可编辑策略**，只评估最近一次**已接受**的内存快照；快照经同队（same-team）**认证 XPC** 通道版本化下发；**非法更新保留上一快照**。
- **显式有界热路径**：`handleNewFlow` 无阻塞磁盘 I/O；ask 组/暂停流/聚合/统计/XPC 积压/导入规则/持久历史各有显式上限。**失败语义逐路径明示**：ask 队列耗尽 **fail-closed**；可见提示未答按配置超时 **fail-open**；新扩展在收到认证快照前 **fail-open**（避免全机断网）。
- **Ask 模式**：暂停未匹配新流等决策（Remember choice）；**风险评分确定性、本地、信息性 —— 永不静默建规则**。
- **诚实边界**：只碰流元数据 + 字节计数（无 payload/TLS 明文/凭据）；无遥测/无云信誉；历史写**在判决热路径外合并**（保策略评估响应性）；CSV 导出公式注入防护（formula-safe cells）。

**对照（仓内接地 · 符号面）**：`l3_embodiment/nt_shield/nt_shield_traffic/`（api_proxy/analyzer/fingerprint/mitm —— 代理执行面）+ `nt_shield/guard/*` + `circuit_breaker.rs`。域不同（macOS NetworkExtension 应用防火墙），无直接对应物。

**判定**：**C 记录（设计参考）**。可迁移四条：①签名的应用身份（规则绑 bundleID + 已验证 team，防策略继承）②策略/执行分离 + 认证通道版本化快照（非法更新保上一快照）③有界热路径 + **逐路径显式失败语义**（fail-closed/fail-open 明示）④永不静默建规则（风险评分仅信息性）。⛔ AGPL 禁抄码。②④入 §8-4。

**动作/落点**：登记台账（AGPL）；设计参考备忘（未达立项线）。

## §6 落账与钩子

- **台账三件套**：`repos.csv`（vieval/decomp.wtf/lemma/Shieldxy +4 行；星数 GitHub API 实测 56/500/572/16）、`LICENSES.md`（「2026-10-19 追加（第五批）」表）、`PAPERS.md`（`2610.16838` 条目）。**已落**。
- **KB（nodes）**：5 节点 payload 备于 `/tmp/nodes_batch11_2026-10-19.json`（node_type=repository×4 + article×1；judgment=C；doc=本文件）。**实写完成（2026-10-19，固定态 bin sha256 `d6a2364e…`，三段式）**：dry-run `5 would_insert / 0 dup` → 实跑 **5 inserted / 0 duplicated**（收据 `smelt_node_1792406271_5`，written=5, conf=0.50）→ 复跑 dry-run `0 would_insert / 5 would_duplicate`（忠实镜像闭环；该 bin 另有判别探针：随 UI-GEN payload 复跑 = 11/11 would_duplicate，见 UI-GEN §2.5）。
- **R-P79 四元组**：五源均完成 原语→对照→判定→动作；判定全部为「记录/对照」⇒ **无跨会话接线义务**（R-P79 触发以「接线」为前提）。
- **TODO 新录**：无（五源均未达立项线；备忘见 §8）。
- **复访标记**：decomp.wtf（census-2026-10-19 前批痕迹 → 本批首次判定）。

## §7 方法论注记

- 许可核实：raw `LICENSE` 直读为贵；**vieval 无 LICENSE 文件**（raw 双文件名 404）⇒ 用 npm `package.json` 权威字段 + README 双证并**标注「抄码前复核」**，不因 404 误判「无许可」（对照 LICENSES.md 教训：文件名不是判据）。
- 前批痕迹纪律：下判定前先查 `repos.csv` / census ⇒ 本批 **decomp.wtf 检出**（census-2026-10-19）——判定写「复访」而非「新增」。
- 「化为已有」判定全部等仓内接地后填 —— 先接地再下判定（batch-10 教训：7 仓里 3 仓纯 README 判读会误标）。本批接地粒度 = **文件清单 + 符号面 grep**（`rg 'pub fn|pub struct'`），结论上界 = 「符号面存在」；未读实现体。
- 本批全部源为 README/树级；未读实现代码 ⇒ 深吸收若启动须按 §0 钉版重新取源（漂移核查）。

## §8 未达立项线备忘（重评条件）

1. **vieval 三缺口**：稳定任务身份 / 矩阵分层 / attempt 语义（fail-then-pass 记成功率不覆盖）——重评条件：`eval_engine` 下一轮演进或引入多实验对比需求时，对照 `experiment_tracker` 是否补 attempt 计数。
2. **decomp.wtf 两模式**：①match 全量门控（任何接受都要求既有全部 match 仍逐字节成立）②最小攻击面 agent（仅工具/禁 shell/只写源/inline asm 直拒）——重评条件：RE harness 或「agent 权限裁剪」立项时。
3. **AuthorizationPairs 两纪律**：①被挡≠被拒（可用性度量）②变更验收三查（拦禁止/可用/保合法集）——重评条件：`governance/enforcement` 或 guard 链下一轮迭代时作验收纪律候选。
4. **Shieldxy 两模式**：①策略/执行分离 + 认证快照版本化（非法更新保上一快照）②逐路径显式失败语义——重评条件：`nt_shield_traffic`/guard 迭代时。
