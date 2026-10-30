# 吸收批次 20（2026-10-18）：Trendshift 四榜普查 + Terminal-RSI 论文 + Zfinix/eleven

- **方法**：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（零克隆：榜单 SSR/JSON-LD 直解 + raw.githubusercontent.com 取证）
- **三源束**：① trendshift.io 四榜（daily/weekly/monthly/**yearly**，本轮首含 yearly）全量普查 ② arXiv `2610.22192` Terminal-RSI 论文 ③ `Zfinix/eleven`（agent-first 逆向工程 app）
- **纪律**：上游全部**量化声明**标 PROSE-ONLY（未独立验证）；本批取机制/方法论，不引用数字作能力证据；许可核实主路径 = raw.githubusercontent.com（B10.4）
- **衔接**：接续 `ABSORPTION-TRENDSHIFT-2026-10-09.md`（三榜 44 unique）；`morluto/rea` 本体已于 2026-10-10 吸收（`ABSORPTION-rea-elf-2026-10-10.md`），本轮只作 registry 登记；`google-research/harness2` 已于本日 BATCH-19 吸收，本轮只作 registry 登记

---

## 0. 四榜采集与去重

| 项 | 值 |
|---|---|
| 解析源 | `/tmp/ts_{daily,weekly,monthly,yearly}.html`（RSC 载荷内 **JSON-LD**：`ListItem.position` + 内嵌 `SoftwareSourceCode.name/description`） |
| 条目行 | 4 榜 × 25 = **100 行**（含排名） |
| unique | **78**（4 榜交叉去重；`AhmadHassan-BTed` 等跨榜复现） |
| 对账 `repos.csv`（登记 625 行） | **48 已登记 / 30 新** |
| 对账 `trendshift-boards.csv` | 44/78 在册（多为 10-09 与 10-12 爬取记录） |
| 噪声甄别 | 页头/页脚/赞助：`GetBusbar/busbar`、`maximhq/bifrost`、`liweiyi88/{onedump,gosnakego}` 已剔除（非榜单条目） |

### 30 条新增（对账登记后）

| # | repo | 榜位 | 判定 | 备注 |
|---|---|---|---|---|
| 1 | `google-research/harness2` | daily#1 | 既吸收 | BATCH-19（强化 3 机制）；本轮补登记 |
| 2 | `akitaonrails/ai-memory` | daily#12 | **A 深吸收** | 长期记忆（见 §2-M） |
| 3 | `mksglu/context-mode` | weekly#20 | **A 深吸收** | 上下文窗口优化；⛔ ELv2（只取方法论，禁抄码） |
| 4 | `wheresryan22/anatomy` | weekly#3 / monthly#20 | **A 深吸收** | Claude Code skill（idea→interactive） |
| 5 | `vibheksoni/stealth-browser-mcp` | daily#11 | **A 深吸收** | MCP+CDP 隐身浏览器（见 §2-T） |
| 6 | `xerj-org/xerj` | weekly#16 | B 提名 | AI 数据搜索/autoindex |
| 7 | `anthropics/claude-plugins-official` | daily#13 / weekly#15 | B 提名 | 官方插件目录（生态参照） |
| 8 | `KnifeLemon/Filee` | daily#2 | C 普查 | 离线文件转换 |
| 9 | `LibreSpark/LibreTV` | weekly#9 | C 普查 | 影视站模板 |
| 10 | `MadsLorentzen/ai-job-search` | daily#5 / weekly#11 | C 普查 | 求职框架 |
| 11 | `NationalSecurityAgency/ghidra` | weekly#7 | C 普查 | 已知工具（REA 上游） |
| 12 | `jub0t/Concat` | weekly#23 | C 普查 | CapCut 替代 |
| 13 | `storytold/wordcraft` | weekly#12 / monthly#18 | C 普查 | storytold 簇补录（余 7 仓已登记） |
| 14 | `tangency-labs/solidcraft` | daily#24 / weekly#17 | C 普查 | Fusion 360 clean-room 重实现 |
| 15 | `vxcontrol/pentagi` | weekly#8 | C 普查 | 自主渗透 agent |
| 16 | `xtool-org/xtool` | weekly#10 | C 普查 | Xcode 替代 |
| 17 | `ARahim3/DigUp` | weekly#24 | C 普查 | Mac 文件内容搜索 |
| 18 | `Droid-Deck/DroidDeck` | weekly#22 / monthly#15 | C 普查 | SteamOS→Android |
| 19 | `DigitalShieldOfficial/USDT-Payment-Gateway` | daily#7 | C 普查 | 支付网关 |
| 20 | `DmNote-App/DmNote` | daily#6 | C 普查 | 键位显示器 |
| 21 | `Fractal-Compute-Orchestrations/FractalWorkspace` | daily#23 | C 普查 | 联邦学习工作区 |
| 22–30 | `AhmadHassan-BTed/{Turnitout-Humanizer,Jantt,Ledgerify,OpenHeart,AhSilence,NaSuno,SilentSniffer,SoulMatrix}` + 组织同名仓 | daily#4/14–22 | **C 普查（播种波）** | ⚠️ 单作者 9 仓同日登榜 + 描述互链，与 `absorption-sources/README.md` 记录的「Jev/Laya 品牌播种 14/17 astroturf」同型；⛔ 不深吸收，仅登记 |

> **采样边界**：48 条在册者不重复建表（rank 快照入 `trendshift-boards.csv`，见 §6）；本轮深吸收面 = 上文 A 类 4 条 + 既有 18 条 A 类仓（superpowers、ponytail、mattpocock-skills、anthropics-skills、claude-mem、ECC、hermes-agent、orca、rea、ui-ux-pro-max、awesome-design-md、karpathy-skills、magpie、diagram-design、scientific-agent-skills、deepseek-harness、graphify、iFixAi），digest 见 §2。

---

## 1. 许可核实表（raw 实测，B10.4）

| 源 | raw 结果 | 处置 |
|---|---|---|
| obra/superpowers | `/LICENSE` = MIT | 可抄码 |
| DietrichGebert/ponytail | MIT | 可抄码 |
| mattpocock/skills | MIT | 可抄码 |
| anthropics/skills | ⚠️ `LICENSE`+`LICENSE.md` 双 404 | **待核**（无标准 LICENSE 文件；先不抄码） |
| thedotmack/claude-mem | Apache-2.0 | 可抄码（含专利条款常规 Apache） |
| akitaonrails/ai-memory | MIT | 可抄码 |
| mksglu/context-mode | ⛔ **Elastic License 2.0（ELv2）** | **非 OSI**；只取方法论/设计，禁抄码 |
| affaan-m/ECC | MIT | 可抄码 |
| NousResearch/hermes-agent | MIT | 可抄码 |
| stablyai/orca | MIT | 可抄码 |
| morluto/rea | MIT | 已吸收（rea-elf） |
| nextlevelbuilder/ui-ux-pro-max-skill | MIT | 可抄码 |
| VoltAgent/awesome-design-md | MIT | 可抄码 |
| multica-ai/andrej-karpathy-skills | ⚠️ `LICENSE`+`LICENSE.md` 双 404 | **待核** |
| yetone/magpie | MIT | 可抄码 |
| wheresryan22/anatomy | MIT | 可抄码 |
| cathrynlavery/diagram-design | MIT | 可抄码 |
| K-Dense-AI/scientific-agent-skills | MIT（`LICENSE.md` 路径 200） | 可抄码 |
| vibheksoni/stealth-browser-mcp | MIT | 可抄码 |
| deepseek-ai/deepseek-harness | MIT | 可抄码 |
| Graphify-Labs/graphify | Apache-2.0 | 可抄码 |
| ifixai-ai/iFixAi | Apache-2.0 | 可抄码 |
| Zfinix/eleven | Apache-2.0 | 可抄码 |
| arXiv `2610.22192`（Terminal-RSI） | 论文页 CC-BY-4.0 | 可引用/摘录（标出处） |

> **勘正**：`ABSORPTION-TRENDSHIFT-2026-10-09.md` 对部分源记 `LICENSE-UNVERIFIED-API-RATELIMIT`（当轮匿名 API 403 所致）；本表 raw 直读解除其中在此列出者，**以本表为准**（B10 主路径 = raw，非 API）。

---

## 2. 深吸收四字段矩阵（22 源，digest 全文见 §7）

> 判定语义：**强化**=既有模块补机制；**新增**=仓内无对应物（落点目录已验证、文件待建）；**对照**=只记录不接线。表内映射路径均经子代理在仓内 glob/grep 实证。

### 2.1 Skills 簇（8 源）

| 源 | 关键机制 / 缺口 | NeoTrix 映射节点 | 判定 |
|---|---|---|---|
| obra/superpowers | 技能行为 evals（tests/ = prompt+expected 对，全仓现仅 1 例）；worktree 隔离→收尾→合并决策 | `plugins/skills/SKILL-SPEC.md` · `plugins/scripts/ops/nt_worktree_gate.sh` · `docs/sessions/HANDOFF-TEMPLATE.md` | 强化 ×2 + 接线确认 |
| DietrichGebert/ponytail | Ladder 已接线；缺口 = `shortcut:` 注释**收割器**（散在无汇总） | `AGENTS.md`（已接线）· `plugins/scripts/ops/`（`nt_shortcut_debt.py` 待建） | **新增 ×1** + 强化 ×2 |
| mattpocock/skills | review 触达代码必读条；grill/domain-modeling 已 adapted；缺口 = 双轴并行 code-review（Standards/Spec 互盲） | `plugins/skills/architecture-auditor/`（已 adapted ×2；双轴技能待建） | **新增 ×1** + 强化 ×2 |
| anthropics/skills | frontmatter 最小性（name+description）区分必备/扩展；打包合规+marketplace | `plugins/skills/SKILL-SPEC.md` · `plugins/scripts/check-skill-gate.sh` · `plugins/skills/index.json` | 强化 ×2（⚠️ 许可待核） |
| multica-ai/karpathy-skills | 唯一缺口（多解释并列问）已立 R-AMB-1/2 | `RUST-STANDARDS.md` §17.12 · `AGENTS.md` | **零新增动作**（已吸收复核） |
| nextlevelbuilder/ui-ux-pro-max | 数据驱动可搜索目录（79 风格/192 行业规则）未落；BM25 排序 | `plugins/skills/design/ui-reasoning/SKILL.md` · `ui-direction/scripts/build_explorer.py` · `design-audit/SKILL.md` | 强化 ×3 |
| cathrynlavery/diagram-design | D11 已接线；缺口 = 导入重绘四旋钮 / geometry 门 / 字体栈+对比度维 | `plugins/skills/design/design-audit/SKILL.md` · `plugins/scripts/ops/check-token-drift.py` · `crates/nt-design-tokens/src/nt_color.rs` | 强化 ×3 |
| wheresryan22/anatomy | 「渲染产物必须被作者逐张读」critic 环；examples/+evals「示例即评估」 | `design-audit/SKILL.md`（critic 环待接线）· `plugins/skills/design/`（examples/evals 形态待建） | **新增 ×1** + 强化 ×1 |

### 2.2 Harness / Memory 簇（8 源）

| 源 | 关键机制 / 缺口 | NeoTrix 映射节点 | 判定 |
|---|---|---|---|
| thedotmack/claude-mem | 3 层渐进披露（索引→时间线→全文）；会话边界 hook 自动触发 | `neotrix-core/src/bin/experience/exp_query.rs` · `l5_cognition/nt_mind/nt_mind_hook.rs` · `l0_substrate/nt_core_kb_primitives.rs` | 强化 ×3 |
| akitaonrails/ai-memory | git-markdown 事实源 + 零 LLM 衰减 + claim-once handoff | `exp_store.rs` · `exp_distill.rs` · `HANDOFF-TEMPLATE.md` + `nt_handoff_attest.py` | 强化 ×3 |
| mksglu/context-mode | RRF 双 tokenizer 检索复用；intent 过滤；渐进节流 | `l2_perception/nt_core_code_search.rs` · `exp_query.rs` · `nt_core_smart_context.rs` | 强化 ×3（⛔ ELv2 只取思想） |
| affaan-m/ECC | 技能置信度注入（SessionStart 按 maturity+栈相关）；逻辑断点压实策略 | `l6_meta/coordination/skill_evolution.rs` · `nt_core_smart_context.rs` · `plugins/skills/SKILL-SPEC.md` | 强化 ×3 |
| NousResearch/hermes-agent | 经验→技能候选蒸馏；cron nudge；使用中自改进 | `exp_distill.rs` · `nt_mind_background_loop/` · `skill_evolution.rs` | 强化 ×3 |
| stablyai/orca | worktree 扇出对比→胜者合并；生命周期服务（建→标→比→收） | `l6_meta/nt_auto_orchestrator.rs` · `nt_worktree_gate.sh` | 强化 ×2 |
| morluto/rea | 每条结论附 evidence+limitations+unknowns（结构化） | `docs/standards/NT-STD-1.1-OSINT.md` · `RUST-STANDARDS.md` §17.11 | 强化 ×2（本体已吸收·本轮复核） |
| deepseek-ai/deepseek-harness | everything-is-a-plugin 单点注册；可发现性/版本声明 | `l1_action/nt_io/nt_io_plugin/nt_dsh_adapter.rs` · `registry.rs` · `skill_loader.rs` | 强化 ×3 |

### 2.3 Tools / 审计簇（6 源）

| 源 | 关键机制 / 缺口 | NeoTrix 映射节点 | 判定 |
|---|---|---|---|
| yetone/magpie | 配额窗口感知路由（smart/pace）+ 会话粘性 + 中间件异常即回退原请求 | `crates/neotrix-gateway/src/model_router.rs` · `nt_provider_pool.rs` · `nt_io_provider/gateway/mod.rs` | 强化 ×3 |
| VoltAgent/awesome-design-md | DESIGN.md 九节 + preview 成对产物（人类/agent 双读） | `crates/nt-design-tokens/src/` · `check-token-drift.py` · `design-core/SKILL.md` | 强化 ×3 |
| vibheksoni/stealth-browser-mcp | MCP 护栏三件：bearer 鉴权 / 目录白名单 / stdout 纯净；section 化装载 | `crates/nt-computer-cdp/src/lib.rs` · `nt_mcp_stdio_session.rs` · `nt_qwen_mm_manifests.rs` | 强化 ×3 |
| Graphify-Labs/graphify | EXTRACTED/INFERRED 边置信两分；歧义拒绝+退出码；显式声明（勿从目录名猜） | `nt_topology.py` · `nt_locate.py` · `.neotrix/layer-map.json` | 强化 ×3 |
| ifixai-ai/iFixAi | SUT≠Judge 独立判分；mandatory minimum 封顶；seeded-defect fixture | `crates/neotrix-audit/src/` · `check-gate-satisfiable.sh` · `evals/VERIFICATION.md` | 强化 ×3 |
| K-Dense-AI/scientific-agent-skills | 结构契约门（version/链接）+ 版本一致性 + 安全扫描节奏 | `check-skill-gate.sh` · `nt_skill_synth.py` · `check-claims-numbers.sh` | 强化 ×3（⛔ 勿从旧版回流其内嵌 anthropics 文档技能） |

**矩阵汇总（并入 §3/§4）：强化 67 · 新增 3 · 对照 4 · 零动作 1 · 许可待核 0（~~anthropics/skills、multica-ai/karpathy-skills~~ 2026-10-19 复核：四变体全 404 ⇒ 无 LICENSE ⇒ 只取思想/禁抄码；见 LICENSES.md）。**

---

## 3. Terminal-RSI（arXiv 2610.22192）机制对账

> 论文：Recursive Self-Improving Terminal Agents via Recursive Self-Rewrite and Policy-Refine；全部数字 PROSE-ONLY。

| 机制（§） | 内容 | NeoTrix 映射 | 判定 |
|---|---|---|---|
| 严格成功 = 完整受保护验证器（2.1） | `S∈{0,1}` 只认完整验证器，**明确拒绝 agent 自我声明**与「部分检查通过」 | `plugins/scripts/check-claims-numbers.sh` · `check-truth-surface.sh` · `R-GRAN-3`「报 PASS 比报东西更危险」 | 强化（方法论已经制度化，论文给出同构外部实证） |
| RSR 验证性改写（2.1，式 2–4） | 发现（同 harness 轨迹）→ **换目标 harness 重执行复验** + 泄漏筛选 `q_leak` → 去私有上下文 → 统一采样纯监督改写；改写期间 critic 冻结（Δφ=0） | `neotrix-core/src/bin/nt_rsi_cycle.rs` · `l6_meta/memory/evolution_harness.rs`（采纳件+证据教训） | 强化（其「跨 harness 复验」= 我们对既有节点的注入面） |
| RPR 联合优化 + 两层级 critic warmup（2.4） | 相位本地 4 次 critic-only 更新再联合 PPO；**critic 跨轮继承**（保留学的回报结构而不假设校准持续有效） | `l6_meta/nt_core_self/seal/grpo.rs` · `l6_meta/memory/transcendent_loop.rs`（自我观测→建议） | 强化 |
| TB-GAE 回合边界信用分配（2.3） | turn-boundary clock（跨回合衰减 `(γ_turn·λ_turn)^B`，与观测长度无关）；**精确跨分块续传需 v 与 A 双值**——只留值会丢 `W_{j,b+1}A^{full}_{b+1}`；切割/采样≠任务终止 | `l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_credit_stages.rs` | 强化（对应我方 stage 分包信用面） |
| FDR→SPR 奖励演化（2.2） | 代理-结果错配实证：**158 条失败得 ≥1 分、48 条过全部场景检查却卡终点门** ⇒ 改为「成功优先 + 有界部分信用」（`S+P/(P+D′_f)`，0≤R<2，高阶导有界）；家族校准分位冻结在相位内 | `l6_meta/evolving_evaluator.rs` | 强化（「部分检查通过≠完成」= 我方门语义同构） |
| 冻结难度分层（3.4） | 结构代理（checker 规模/文件足迹/指令长度分位）**观测前预注册**，跨检查点固定 | `l6_meta/evolving_evaluator.rs`（对照） | 强化（预注册防事后调参） |
| 五阶段课程 plateau 识别（3.3） | 3.00→5.00→6.00→6.00→6.00%：**末三阶段持平 = 平台而非二次增益**；判据 = 完整五阶段评测而非末位单点 | `l2_perception/nt_world/osint/self_curriculum/mod.rs` | 强化（评全部阶段，不看单点） |
| ⭐ 验证覆盖缺口（3.5） | fuzz 全绿但**原生路径缺失**：终模型把表达式求值委给 Python、C 接口只做 link smoke test——「测试只认证被强制的要求」 | `LESSONS-2026-10-07-open-gate-record-truth.md` L8「绿色≠有效」· R-GRAN | 方法论强化（收录为对账实例） |
| 提前声明失败（3.4 附录） | 748 条失败轨迹在 10 回合内**声明完成**但未必停止执行 | R-GRAN-3 同族 | 方法论强化 |
| 反直觉实证（3.4） | 界住失败奖励**不**降方差（家族均值 σ 0.34→0.47） | 无对应物 | 对照（防未来误引） |
| 局限性自述（§5） | 阶段间变量耦合（无法隔离归因）· 3 次评测≠统计优越 · 检查点选择须受保护验证 | 我方门记录/诚实报告纪律 | 方法论强化 |

**汇总：强化 9 / 方法论强化 3 / 对照 2 / 新增 0**（`nt_rsi_cycle.rs`、`self_curriculum/`、`nt_credit_stages.rs`、`grpo.rs`、`evolving_evaluator.rs` 全部既存 ⇒ 零新建）。

---

## 4. Zfinix/eleven 机制对账

> Apache-2.0 · agent-first 逆向工程 app（READE）· ACP 多 agent（Claude/Codex/Gemini/Cursor/Copilot/OpenCode…）· 底层 REA(Ghidra)/Rizin/jadx。

| 机制 | 内容 | NeoTrix 映射 | 判定 |
|---|---|---|---|
| `bridge/` = **自供 MCP 工具面驱动宿主** | `eleven` 工具集（open_function/set_view/rename_function/add_note/set_code_type/set_number_format/gpu_profile）树给任意 agent ⇒ agent 操纵窗口 | `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol/tool_endpoint.rs` · `neotrix-core/src/l1_action/nt_act/nt_act_orchestrator/mcp_adapter.rs` | 强化（对照其「工具集=窗口操纵动词」设计；我方 MCP 面既存） |
| 变更卡审批 + 作者归属 + 可撤销 | 每次改动（人/agent）记作者；byte patch 以 suggestion 形式 accept/decline；原件永不触碰 | `l6_meta/nt_approval.rs` | 强化（与提交归属自查纪律同族；其「suggestion 而非直写」= 我方 `--only`/审核面设计的 UI 形态） |
| `skills/` playbook 随 agent 任意发送 | 内置 RE playbook（first look/name functions/trace a feature/network map）从 composer/palette 发往任意 agent | `plugins/skills/` 体系（SKILL.md 即「可发送负载」） | 强化 |
| 资源感知测试工程 | 确定性测试**逐文件串行**（并行 Ghidra JVM 会 thrash 机器）；`*.live.test.tsx` 隔离真 agent 调用；`gate-m1` 引擎级开放/读取**计时门** | AGENTS.md 并行纪律（1 watcher/禁并行全量构建）· nextest 档位（`t0`）· `check-fresh-build --metadata` | 强化（其「串行」已入代码脚本；我方为纪律条款——差异入账：可考虑把重型测试调度固化为脚本，留待路线图） |
| ACP 多 agent 任选 / 单文件项目（`.eleven`） | 每项目多 chat、多 agent；项目单文件可分享；打开前不写盘 | 多窗工作区 + `nt_memory_snapshot`（对照） | 对照 |
| agent-first 架构定位（READE） | 「2026 的 Hopper 继任者」，反编译工具以 agent 为一等公民 | 生态观测 | 对照 |

**汇总：强化 4 / 对照 2 / 新增 0**。

---

## 5. KB 落账（`target/debug/neotrix-experience absorb-node`，2026-10-18）

| 批次 | 结果 |
|---|---|
| 23 源 URL 扫描（22 A 类 + eleven） | **13 条 URL 去重命中**（既有吸收实证：superpowers / ponytail / mattpocock / claude-mem / context-mode / ECC / hermes-agent / rea / ui-ux-pro-max / magpie / scientific-agent-skills / graphify / iFixAi）· **10 条新插**（anthropics/skills、ai-memory、orca、awesome-design-md、karpathy-skills、anatomy、diagram-design、stealth-browser-mcp、deepseek-harness、eleven）+ RSI 养料收据 `smelt_node_*`（conf=1.00） |
| 持久性验证 | 重跑 ai-memory / eleven ⇒ `duplicate #0`（`id=batch_1792326748_feb0e11cd4d1dac3` / `batch_1792326749_daa4536ac1956135`）✓ |
| Terminal-RSI 论文节点（手动 JSON） | [absorb-node] inserted #0: https://arxiv.org/abs/2610.22192 (external-absorption, lang=en)
[absorb-node] done: 1 inserted, 0 duplicated, 0 mapped (dry_run=false)
[absorb-node] REA→RSI 养料收据 written: smelt_node_1792326867_1 (written=1, conf=1.00) |
| capability 四元组 | 本轮未写（避免自造 branch 名；--apply-capability 仅模板默认 self-forge 面 ⇒ 留待 owner 按 R-P79 分派） |

---

## 6. 登记写入（吸收源清单）

| 文件 | 写入 | 状态 |
|---|---|---|
| `repos.csv` | +30 新仓 + `Zfinix/eleven`（`source=trendshift`/`user-submitted`，描述列 + `absorb-2026-10-18#<license> #<board>#<rank>`） | ✅ 已写（**+31/0**） |
| `trendshift-boards.csv` | +今日 99 行（`trendshift_{daily,weekly,monthly,yearly}` + rank；1 条 exact-triple 去重跳过） | ✅ 已写（**+99/0**） |
| `LICENSES.md` | +「2026-10-18 trendshift 二轮 + eleven」节（深吸收面 23 行 + 新登记 30 行，全部 raw 直读） | ✅ 已写（+68 行） |
| `PAPERS.md` | +`2610.22192` Terminal-RSI 行 | ✅ 已写（+9 行） |

> ⚠️ **行尾纪律实证**：两 CSV 原为 CRLF/混排行尾，首写被 Python 统一成 LF ⇒ `git diff --numstat` 呈全文件重写（`657/626`、`264/165`）；修法 = 还原 HEAD 原字节 + 仅追加新行 ⇒ 恢复 `+31/0`、`+99/0`。**改共享登记文件必须还原行尾编码；diff 形态即判据。**
> `trendshift_yearly` 为**新 board 标签**（既有 `yearly` 25 行 = 早前快照；爬取日志沿用 `trendshift_*` 前缀惯例，避免污染旧快照语义）。

---

## 7. 附录：三份 digest（子代理只读分析 2026-10-18；映射路径经仓内 glob/grep 实证）

### 7.1 Skills 簇（8 源）

# digest_skills.md — 8 技能仓吸收分析（skills 簇）

> 生成：2026-10-18 · 只读分析（未编辑任何仓库、未跑构建）· 源：`/tmp/abs20/{owner_repo}.readme.md` + `.license`
> 用途：供并入 `ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md §2`（其 `DIGESTS-PENDING` 占位即本簇）。
> 判定语义：**强化** = 仓内已有对应物/已吸收记录，此处增量升级；**新增** = 无对应物新建（落点为已验证存在的目录，文件待建）。
> ⚠️ 时效声明：8 源中 7 源已有既有吸收登记（下逐条引），本 digest 只做「已吸收复核 + 缺口对账」，不重复吸收。

---

## 1. obra/superpowers

- **身份**：面向编码 agent 的完整软件开发方法论（brainstorm→worktree→plan→TDD→review→finish），以可组合技能 + 强制自动触发实现；跨 15+ harness 安装（Claude Code/Codex/OpenCode 等）。
- **License**：MIT（`LICENSE` 200，Copyright 2025 Jesse Vincent）。
- **机制**：
  - **强制工作流链**：brainstorming（先挖意图再动手）→ using-git-worktrees（隔离工作区+干净测试基线）→ writing-plans（2–5 分钟粒度任务，含精确路径与验证步）→ subagent-driven-development / executing-plans（逐任务派子代理+两段评审，或全程内联+末次评审）→ TDD（红绿重构，测试前写的码删除）→ requesting/receiving-code-review（按严重度报告，Critical 阻塞）→ finishing-a-development-branch（合并/PR/弃，清理 worktree）。解决「agent 跳步、做过头、没人管」。
  - **技能自动触发**：`using-superpowers` bootstrap 在会话起点与 compaction 后重注入（Pi/Muse 走 SessionStart hook），"Mandatory workflows, not suggestions"。
  - **会话失格诊断**：`diagnosing-superpowers` 读会话 transcript，行级证据报告技能该触发未触发/重复工作/烧 token，可打包脱敏包提 issue。
  - **技能行为测试**：drill eval harness（superpowers-evals 克隆入 `evals/`）+ 插件基础设施测试（`tests/`，`run-*.sh`/`npm test`）；哲学=证据压倒断言。
- **NeoTrix 映射**：
  - `plugins/skills/SKILL-SPEC.md` — 强化 — 其「技能行为测试（evals）」对应我方 SKILL-SPEC「tests/=prompt+expected 对」；全仓此类测试目前仅 `design/ui-direction/tests/` 1 例 ⇒ 缺口在「技能触发行为」评估维度，可补规约。
  - `plugins/scripts/ops/nt_worktree_gate.sh` — 强化 — using-git-worktrees + finishing-a-development-branch 的「隔离→收尾清理→合并决策」= 我方 worktree 双闸门（另有 `nt_worktree_gate_selftest.sh` 自证）；方法论已同构，判「接线确认」。
  - `docs/sessions/HANDOFF-TEMPLATE.md` — 强化 — executing-plans 的「一个计划一个上下文、末次统一评审」与我方交接模板+收工自查同工；可补「Critical 阻塞」级联判据到评审段。
- **既有登记**：`ABSORPTION-SUPERPOWERS-2026-10-16.md`（3 确认·方法论同源·无码可接）；`DECISIONS-REQUIRED-2026-09-29`：「本仓已装 superpowers 全套」（agent 环境层）。

---

## 2. DietrichGebert/ponytail

- **身份**：把「懒资深工程师」人格装进 agent——最小实现纪律 + 审查/审计/捷径台账，一个 SKILL.md 撑起 20+ agent 适配；面向想压代码量又不牺牲安全的团队。
- **License**：MIT（`LICENSE` 200）。
- **机制**：
  - **Ladder 7 级**：写作前先停在第一级能站住的台阶（①需要存在吗②仓内已有吗③标准库④平台原生⑤已装依赖⑥一行吗⑦最小可用+带一小测试）；"Lazy about the solution, never about reading"——先读触达代码追真实流再选级。解决过度工程（benchmark：-53% 代码、risky 逻辑带测试 98% vs 68%）。
  - **永不砍清单**：trust-boundary validation、data-loss、security、accessibility 永不在砍伐范围；有分支/循环/解析/钱/安全的逻辑留一小测试。
  - **`/ponytail-review` 重建**：读「变更触达的代码」不止 diff；每条 finding 四要素=代码是干嘛的/错在哪/怎么修/不修会怎样（diff 外问题 100% vs 78%）。
  - **`shortcut:` 台账 + band/board**：故意捷径写 `shortcut:`+回访条件，`/ponytail-debt` 收成 ledger 防「以后」变「永不」；band 显示任务成本/token/复用率/测试态（本机 `~/.config/ponytail/band/`）。
- **NeoTrix 映射**：
  - `AGENTS.md` — 强化 — Ladder 已以「最小改动 = ponytail Ladder」进判据行、`shortcut:` 留痕规约已立（T9 已接线，2026-10-13 九源批）。
  - `plugins/scripts/ops/` — 新增 — `/ponytail-debt` 式**收割器**：全仓 `shortcut:` 注释已散在（`neotrix-core/src/l1_action/nt_tui_app.rs`、handoff 档可见），但无脚本汇总成台账 ⇒ 新增 `nt_shortcut_debt.py`（目录已验证，文件待建）。
  - `plugins/skills/architecture-auditor/SKILL.md` — 强化 — 「review 必读触达代码」+ finding 四要素可并入审计输出契约（原判定「强化：review 纪律加触达代码必读条」尚停留文本）。
- **既有登记**：`ABSORPTION-BATCH-2026-10-13-NINE-SOURCES.md §5`（深吸收 Ladder，T9）。

---

## 3. mattpocock/skills

- **身份**：日常真实工程用的小而可组合技能集（grill 对齐、GLOSSARY 共享语言、tdd、双轴 code-review、retro、handoff），反对 GSD/BMAD/Spec-Kit 式流程垄断；user-invoked 与 model-invoked 二分。
- **License**：MIT（`LICENSE` 200，Copyright 2026 Matt Pocock）。
- **机制**：
  - **grill 对齐**：动手前被「严刑拷问」把设计树每个分支问清（grill-me）；grill-with-docs 版本内联更新 `GLOSSARY.md` + ADR。
  - **共享语言（GLOSSARY）**：让 agent 用项目术语解码 jargon（20 词→1 词），变量/函数/文件命名一致 ⇒ 少 token、好导航。
  - **code-review 双轴并行**：Standards（仓规+ Fowler 坏味道基线）与 Spec（忠实实现来源 issue）**并行子代理互不污染**；另有 to-spec/to-tickets（tracer-bullet+blocking edges）、implement-spec（就绪前沿任务图并发）、wayfinder、retro（按严重度提环境改进）。
  - **handoff 技能**：把会话压成交接文档供下个 agent 续work；等待「wait-what」（没听懂就地重讲）与 to-questionnaire（问题外发给人类）为对齐工具。
- **NeoTrix 映射**：
  - `plugins/skills/architecture-auditor/grill-me/SKILL.md` — 强化 — 已 adapted（author 注明 mattpocock）；缺口=grill-with-docs 的 GLOSSARY+ADR 内联更新流程未落点。
  - `plugins/skills/architecture-auditor/domain-modeling/SKILL.md` — 强化 — CONTEXT.md 共享语言已落（description 即该思想）；可补 wait-what / to-questionnaire 两个对齐工具。
  - `plugins/skills/architecture-auditor/` — 新增 — code-review 双轴并行（Standards/Spec 分代理、互相不看）本仓无对应技能文件；新增 home 已验证。（rev-officer 为单轴报告，其文件不在本仓 plugins/ 内 ⇒ 未核实其是否可扩）
- **既有登记**：`ABSORPTION-BATCH-OLD7-2026-10-16.md`（16 确认+1 intake；tdd/双轴 review/handoff/user-model 二分均判「确认·零动作」）。本 digest 的增量=3 个「adaptation 已存在但欠缺口」项。

---

## 4. anthropics/skills

- **身份**：Anthropic 官方技能示例仓（Creative/Dev/Enterprise/Document 四类）+ Agent Skills 规范与模板；给想照官方范式写技能的人。
- **License**：**⚠️ 无 LICENSE 文件（`LICENSE`/`LICENSE.md` 双 404）**；README 注明「Many skills open source (Apache 2.0)」，但 `docx/pdf/pptx/xlsx` 四技能为 **source-available 非开源**（只取思想不取逐字）。与 `ABSORPTION-BATCH-20 §1` 许可表「待核」一致。
- **机制**：
  - **SKILL.md 规范**：技能=文件夹，`SKILL.md` 带 YAML frontmatter，仅 `name`+`description` 两必填；正文=instructions/examples/guidelines。一切基于此最小契约。
  - **Progressive disclosure**：技能启动时只暴露 name+description，匹配才加载 SKILL.md 与资源（支撑数百技能不撑爆上下文）。
  - **规范+模板双件**：`spec/`（Agent Skills 规范）+ `template/`（起手模板）；插件市场分发（`/plugin marketplace add`）。
  - **生产级复杂技能参照**：docx/pdf/pptx/xlsx 是 Claude 文档能力的真实实现（复杂技能的参考样板）。
- **NeoTrix 映射**：
  - `plugins/skills/SKILL-SPEC.md` — 强化 — 与我方契约同构（references/ 按需加载、<200 行防膨胀）；缺口=frontmatter 仅 name+description 的最小性未在我方规约中显式约束（我方 skill 带 version/author/triggers 扩展字段 ⇒ 需在规约里区分「必备/扩展」）。
  - `plugins/scripts/check-skill-gate.sh` — 强化 — 官方「打包合规 + marketplace 分发」↔ 我方 index.json↔SKILL.md 双侧结构门；可补 frontmatter 字段完备性检查（现只查结构/链接）。
  - `plugins/skills/index.json` — 强化 — 技能登记表=分发目录的仓内形态；可对照官方 registry 形态补 description 质量标准。
- **既有登记**：`ABSORPTION-BATCH-MEGA-DELTA-2026-10-16.md`（「强确认·零动作」，官方规范与我方纪律同构）；`ABSORPTION-MEGA-SQUEEZE` 记 `spec/` 404 未取（**本轮亦未取 spec/ 文件，仅 README 级**——如实记）。

---

## 5. multica-ai/andrej-karpathy-skills

- **身份**：单文件 `CLAUDE.md`（四原则），修 Karpathy 指出的 LLM 编码通病：不问就假设、过度复杂化、乱动无关代码；适用 Claude Code/Cursor。
- **License**：**⚠️ 无 LICENSE 文件（404，与 BATCH-20 §1 一致）**；README 末声明 MIT（两处不一致，只作规则思想吸收）。
- **机制**：
  - **Think Before Coding**：显式列假设、并列多种解释、该顶嘴就顶嘴、困惑就停下问——治「静默选一种解释就跑」。
  - **Simplicity First**：无投机抽象/无未请求的「灵活性」/200 行能 50 就重写；判据=「资深工程师会说这过度复杂吗」。
  - **Surgical Changes**：只碰必须碰的、匹配既有风格、不顺手改邻行；自己变更造成的孤儿才清理，先前死代码只提不删；判据=「每行改动都能直连用户请求」。
  - **Goal-Driven Execution**：祈使句→可验证目标（"修 bug"→"写复现测试再修"），多步任务给出「步骤→验证」列表；强验收标准让 LLM 独立 loop。
- **NeoTrix 映射**：
  - `RUST-STANDARDS.md` — 强化 — **已接线**：唯一真缺口「多解释并列问」已立为 §17.12 的 R-AMB-1/R-AMB-2（已实证存在，含收工自查 2 条）；其余三原则早已被更严规则覆盖（无定点不改/勿当死代码删/全量门）。
  - `AGENTS.md` — 强化 — 「无定点不改」「最小改动」「指针守恒」即 Surgical+Simplicity 的判据行载体。
  - 结论：**零新增动作**（本条全部为已吸收复核）。
- **既有登记**：`ABSORPTION-karpathy-guidelines-2026-10-10.md`（逐条比对、R-AMB 接线记录）。

---

## 6. nextlevelbuilder/ui-ux-pro-max-skill

- **身份**：AI 设计智能技能：按产品类型自动生成整套设计系统（模式+风格+色板+字体+动效+反模式+交付前清单），覆盖 22 技术栈；个人开发者免费版 + 付费增强版。
- **License**：MIT（`LICENSE` 200，Copyright 2024 Next Level Builder）。
- **机制**：
  - **设计系统生成器（v2 旗舰）**：5 路并行检索（192 产品类型 / 79 可搜索风格（50 活跃）/ 192 色板 / 34 落地页模式 / 74 字体对）→ 推理引擎（产品→分类规则、BM25 风格排序、行业反模式过滤、JSON 条件决策）→ 完整设计系统输出。
  - **BM25 可搜索目录**：纯 Python stdlib `search.py`，`--design-system/--domain style|typography|chart|ux|icons/--stack react` 按域检索；版本感知（显式旧版本号只回 curated 旧行，宁缺毋滥不混代）。
  - **MASTER+overrides 持久化**：`design-system/<project>/MASTER.md`（全局真源）+ `pages/<page>.md`（仅记偏离）分层检索，跨会话复用。
  - **韧性文本/紧凑 UI 准则+交付前清单**：标题换行不假设、chip/badge 可回溯全值、动画可被取消但语义态/焦点/内容必须收敛、颜色不单独承载含义；清单含对比度 4.5:1、focus 可见、reduced-motion、四断点。
- **NeoTrix 映射**：
  - `plugins/skills/design/ui-reasoning/SKILL.md` — 强化 — 已蒸馏含 ui-ux-pro-max 的 7 项目为 10 维推理；缺口=**数据驱动的可搜索目录**（styles.csv/行业规则表）未落，现全为文本判据。
  - `plugins/skills/design/ui-direction/scripts/build_explorer.py` — 强化 — 已有离线可搜索 style explorer 构建器（吸收自 oil-ui）；可升级为目录驱动 + BM25 排序（其 `<project>/MASTER+pages` 层次化沿用我方 design-system 目录）。
  - `plugins/skills/design/design-audit/SKILL.md` — 强化 — D9「行业适配」（fintech≠gaming≠healthcare）可吃其 192 行业规则+反模式表作数据源。
- **既有登记**：`design-fusion-analysis-2026-09-20.md` P06/P07（BM25 引擎→规划过 `nt_design_bm25.rs`、192 规则→L5_Cognition；**2026-10-19 复核：全仓无该 .rs ⇒ 未落地**（实现类待办，吸收判定已完结））。

---

## 7. cathrynlavery/diagram-design

- **身份**：editorial 风图表技能：把描述画成**单文件自包含 HTML+SVG**（45 种图型 × 明/暗/全编辑三变体），可导出 PNG/SVG；给「要发表的图」而非 git 内可 diff 的图。
- **License**：MIT（`LICENSE` 200，Copyright 2025 Cathryn Lavery）。
- **机制**：
  - **风格 token 单源 + 品牌入职**：`style-guide.md` 是颜色字体唯一真源（语义角色 paper/ink/muted/accent/link，禁 hex 硬编码）；「onboard 到 URL」抓首页色板/字体→映射语义角色→WCAG AA 校验→写回+保真回执（采样 URL/角色/字体/回退全列出）。
  - **4px 网格+删除优先**：全部坐标可除 4、1px 发丝线、无阴影、密度 4/10、accent 只给 1–2 个焦点节点；首用拦截（新项目默认皮肤未改时暂停询问）。
  - **导入重绘四旋钮**：draw.io/Mermaid/Excalidraw → 结构化 IR → 按 **格式×尺寸×细节×受众** 重绘（细节有固定降级阶梯；受众只改措辞不改数量），每次附**保真台账**（合并/折叠/丢弃逐项列出）。
  - **渐进披露+CI 门**：SKILL.md 只路由，图型/语义/动画参考按需加载；CI 有 lint-skin（色板/字体/a11y/单文件安全）、lint-render（Chromium 渲染检查）、verify-geometry（标签/连接线几何）等门；`self_check.py` 随装交付。
- **NeoTrix 映射**：
  - `plugins/skills/design/design-audit/SKILL.md` — 强化 — **已接线** D11「Figure Finish」（删除优先/密度/4px/保真回执/PROSE-ONLY 不与 CODE-ENFORCED 混谈）；缺口=导入重绘四旋钮与 geometry 门未落点。
  - `plugins/scripts/ops/check-token-drift.py` — 强化 — 其 lint-skin 的「色板/字体白名单」↔ 我方 token 漂移门（允许集从 `crates/nt-design-tokens/src/nt_color.rs` 动态提取）；可补字体栈与对比度维（现只查 hex 漂移）。
  - `crates/nt-design-tokens/src/nt_color.rs` — 强化 — 其 style-guide 语义角色 ↔ 我方 semantic→primitive 两层 token 模型（同 crate 含 icon/motion/shape/space/theme ⇒ 结构天然对齐）。
- **既有登记**：`ABSORPTION-BATCH16-20-2026-10-15.md` #13；`ABSORPTION-MATRIX-20-FULL-2026-10-15.md §13`；落地=design-audit D11（W-3）。

---

## 8. wheresryan22/anatomy

- **身份**：把抽象概念「造物化」成可交互等距(isometric)图解的技能——概念→真实机械物（SVG/WebGL/3D 三形态）；给文档/博客/落地页的说明性插图。
- **License**：MIT（`LICENSE` 200，© 2026 Ryan）。
- **机制**：
  - **物即解释**：不给盒子和箭头，而是发明一个"其工作原理即概念"的实物（cache key→弹子锁，GPU 上下文→龙门绘图仪）；数字全部来自驱动零件运动的同一个模型（真值单源）。
  - **零件表先于几何**：先写 parts list（Figure 40–80 件）再一次性建几何，kit 自带等距相机/回转体/管缆/WebGL 层；craft 短规则约束全流程。
  - **audit 归零 + 读图自检**：`audit.mjs` 证明「无零件互穿/端坐于挂点/深度序正确」，`lines.mjs` 任何线端悬空即 fail；headless Chrome 截屏+特写+慢放 contact sheet，**要求 agent 逐张读自己产的 PNG**；kit 改动必须让既有示例逐字节不变。
  - **三档预算+真源局限诚实声明**：Figure/Hero/Epic 三档+工时预算；明说「不是图表库、不画人不画地图、慢是故意的、3D 是 beta（380 件约 20fps）」。
- **NeoTrix 映射**：
  - `plugins/skills/design/design-audit/SKILL.md` — 强化 — 缺口=「**渲染产物必须被作者逐张读**」critic 环（D11 现无「读渲染件留痕」条；SKG 批对「audit 归零」概念判强确认·零动作，但未接线该动作项）。
  - `plugins/skills/design/` — 新增 — examples/+evals.json 形态（8 个完整示例被提交进仓 + 评估提示集）在我方 design 技能中无对应（仅 ui-direction 有 1 例单测）⇒ 新增首个「示例即评估」落点。
  - （isometric SVG/WebGL kit 在我仓无对应物，跳过）
- **既有登记**：`ABSORPTION-BATCH-SKG-2026-10-16.md`（12 确认·无接线）；`ABSORPTION-BATCH-JEV7-2026-10-16.md`（SKILL.md 全文已取）。

---

## 附：汇总裁决速览（供 BATCH-20 §2 四字段矩阵）

| # | Source | 本轮增量判定 | 最强落点 |
|---|---|---|---|
| 1 | obra/superpowers | 强化 ×2 + 确认 | 技能行为 evals 规约（SKILL-SPEC.md） |
| 2 | DietrichGebert/ponytail | 新增 ×1 + 强化 ×2 | shortcut 收割器（plugins/scripts/ops/ 待建） |
| 3 | mattpocock/skills | 强化 ×2 + 新增 ×1 | 双轴并行 code-review 技能（architecture-auditor/ 待建） |
| 4 | anthropics/skills | 强化 ×2 + 许可待核（无 LICENSE 文件） | frontmatter 完备性进 check-skill-gate |
| 5 | multica-ai/karpathy-skills | 零新增（已接线 R-AMB-1/2） | — |
| 6 | nextlevelbuilder/ui-ux-pro-max | 强化 ×3 | BM25 目录驱动接 build_explorer / ui-reasoning |
| 7 | cathrynlavery/diagram-design | 强化 ×3（D11 已接线） | 字体/对比度维进 token 漂移门 |
| 8 | wheresryan22/anatomy | 强化 ×1 + 新增 ×1 | 「读渲染件」critic 环 + design 示例评估落点 |

> 运行约束（遵守）：只读；未跑 cargo/build/test；未做任何 git 变更。所有映射路径均经 glob/grep 实证存在；标「未核实」处为检索未及，非推断为真。

### 7.2 Harness / Memory 簇（8 源）

# Absorb Digest — Harness/Memory 批次（8 仓，2026-10-18）

> 只读分析。来源：`/tmp/abs20/<owner>_<repo>.readme.md` + `.license` 头几行。
> NeoTrix 侧候选路径均已在 `/Users/neo/Downloads/neotrix` 用 glob/grep 核实存在；未核实处显式标注。
> 约定：**强化** = 已有模块补机制；**新增** = 需建新模块。所有 8 仓 license 文件均为真文件（非 404）。

---

## 1. thedotmack/claude-mem
**身份**：为 Claude Code 等 harness 做的持久记忆压缩系统：hooks 自动捕获 → 语义摘要 → 跨会话回放。
**License**：Apache-2.0。
**机制**：
- 生命周期钩子自动捕获：SessionStart / UserPromptSubmit / PreToolUse / PostToolUse / Stop / SessionEnd 六事件，每 hook 只跑一条 shell-free 命令（`claude-mem hook <event>`）。
- 3 层渐进披露检索（4 个 MCP 工具）：`search` 拿 ~50-100 token/条索引 → `timeline` 看时序上下文 → `get_observations` 只对筛出 ID 取全文（~500-1000 token），自称 ~10x token 节省。
- 存储：SQLite(sessions/observations/summaries —— 源仓路径、本仓不存在) + FTS5 关键词 + Chroma 向量混合检索；本地 worker HTTP API（Bun 托管）+ Web viewer。
- 隐私/配置：`<private>` 标签排除入库；`CLAUDE_MEM_MODE` 同时控制工作流与摘要语言（code--zh 等）。
**NeoTrix 映射候选**：
- `neotrix-core/src/bin/experience/exp_query.rs` — 强化：现检索是 neural_associative/Hebb 扩散；补「索引→时间线→全文」三层取数，按需取全文以省 token。
- `neotrix-core/src/l5_cognition/nt_mind/nt_mind_hook.rs` — 强化：Hook 系统已覆盖 SEAL/CLI/E8/GWT 事件；补会话边界事件接线到 experience `absorb/close` 自动触发。
- `neotrix-core/src/l0_substrate/nt_core_kb_primitives.rs` — 强化：已有 `nodes_fts`(FTS5)；把「关键词+语义融合」检索语义下沉到这个唯一 schema 单点，供 experience/KB 共用。

## 2. akitaonrails/ai-memory
**身份**：Rust 单二进制跨 harness 长期记忆服务器（20+ harness 共享一份记忆，可自托管/团队共用）。作者 Fabio Akita。
**License**：MIT。
**机制**：
- git-backed markdown wiki = 唯一事实源，SQLite/FTS5/实体/图(可选向量) 只是可重建的派生索引；写入经单一 SQLite writer 串行化。
- 零 LLM 默认值：捕获/检索/handoff 全不需要 API key；LLM 只在可选「dream」后台整合里用，且需先过 recall eval 才能成为默认。
- 无 LLM 记忆老化：按 tier 衰减 + 被访问（打开/搜索/链接）则衰减更慢的 access-weighted retention；近重复合并、疑似矛盾标记；**supersede-not-delete**（原版留在 git，`restore-page` 可回）。
- 跨 agent 交接是 typed protocol：handoff 有 owner，且「claim exactly once」；每写操作带归属 + 审计日志。
**NeoTrix 映射候选**：
- `neotrix-core/src/bin/experience/exp_store.rs` — 强化：experience 已有 verify_by 软过期 + prune（无访问计数，grep 证实）；补 access-weighted retention 与「永不硬删+版本链恢复」。
- `docs/sessions/HANDOFF-TEMPLATE.md` + `plugins/scripts/ops/nt_handoff_attest.py` — 强化：现有 attest 只做防篡改章；引入 claim-once（owner+仅领取一次）语义防多窗重复接手。
- `neotrix-core/src/bin/experience/exp_distill.rs` — 强化：distill 已做情节→结论蒸馏；对齐「零 LLM 默认 + LLM 增强 opt-in + 成为默认前先过评测」的开关纪律。

## 3. mksglu/context-mode
**身份**：MCP 服务器，把原始工具输出挡在上下文之外（沙箱执行 + 本地索引检索 + 会话连续性），面向 17 个客户端。
**License**：⚠️ **Elastic License 2.0 (ELv2)** —— 非 OSI 开源，吸收仅可抄思想、⛔ 不可直接搬运代码进 NeoTrix（需法务评估）。
**机制**：
- Sandbox 执行：`ctx_execute` 等把代码丢子进程跑，只有 stdout 进上下文（声明 315KB→5.4KB，98% 降幅）；“Think in Code”——让 LLM 写脚本算，而不是读 50 个文件进上下文。
- 知识库检索：SQLite FTS5，heading 分块（保代码块完整），BM25 + Porter 词干 + trigram 子串双策略，**RRF 融合**两路排名 + 邻近重排 + Levenshtein 纠错 + smart snippets。
- 输出治理：>5KB 且有 intent 时转「索引+按意图筛回」；渐进节流（1-3 次正常→4-8 次减半→9+ 阻断并转向 batch 调用）。
- 会话连续性：5 hooks 协同（PreToolUse/PostToolUse/UserPromptSubmit/Stop/PreCompact/SessionStart），压实前快照、恢复时重建工作态；TTL 缓存（默认 24h）避免重复抓取。
**NeoTrix 映射候选**：
- `neotrix-core/src/l2_perception/nt_core_code_search.rs` — 强化：RRF 混合检索已存在（A4/Axon 吸收）但仅 code search 消费；把双 tokenizer+融合抽成可复用检索核供经验/KB 复用。
- `neotrix-core/src/bin/experience/exp_query.rs` — 强化：补 intent-driven filtering——大输出先入索引再按意图筛回匹配窗口（配合 smart snippets 思路）。
- `neotrix-core/src/l5_cognition/nt_core_context/nt_core_smart_context.rs` — 强化：把「渐进节流/预算封顶」从按轮加载扩展到按工具调用维度（含 9+ 次阻断→批量引导）。

## 4. affaan-m/ECC
**身份**：「Agent Harness Operating System」：71 agents / 311 skills / 97 command shims + hooks + memory + 学习循环，多 harness（Claude Code 为主，Codex/Qoder 原生，其余适配）。
**License**：MIT。
**机制**：
- 工作流骨架：plan → test → implement → review → verify → remember → improve；skills-first 迁移（新能力进 `skills/`，命令 shim 退役进 legacy-command-shims）。
- continuous-learning-v2：instinct（直觉）带 confidence 0-1；SessionStart 只注入 ≥0.7 的前 N 条，并按项目/技术栈相关性加权排名。
- unified Memory Vault：`ecc.memory.v1` markdown 文档 + handoff（--from/--target/--body-file）；条目默认 unreviewed + create-only，只有人工复核后把知识提升进受治理文档；MCP 面只暴露 save/search/read/doctor。
- Token 纪律：strategic-compact（在逻辑断点主动 /compact 而非 95% 自动压实）+ 上下文预算建议（<10 MCP、<80 工具）+ effort/model 分层路由。
**NeoTrix 映射候选**：
- `neotrix-core/src/l6_meta/coordination/skill_evolution.rs` — 强化：已有 maturity 分层（Candidate→Trusted）；补「SessionStart 按置信度+栈相关性注入」的上下文注入面（当前只管评估/进退场）。
- `neotrix-core/src/l5_cognition/nt_core_context/nt_core_smart_context.rs` — 强化：已有 CompactionIntent 分级；补「逻辑断点建议压实」策略（对应 strategic-compact 的 when/when-not 决策表）。
- `plugins/skills/SKILL-SPEC.md` + `plugins/skills/index.json` — 强化：已有技能索引注册表；补 shim 退役/lifecycle（迁移期命令面 → skills-first 的显式弃用路径）。

## 5. NousResearch/hermes-agent
**身份**：Nous Research 的自改进 agent：内置学习循环（经验→技能→自改进）+ 多平台 gateway（Telegram/Discord/…）+ 可跑在 $5 VPS 到 GPU 集群。
**License**：MIT。
**机制**：
- 封闭学习环：agent 自主「复杂任务后创建技能」、技能在使用中自改进；FTS5 会话检索 + LLM 摘要做跨会话回忆；Honcho dialectic 用户建模；周期性 nudge 提醒自己持久化知识。
- 记忆是 agent 策展的（agent-curated memory）+ 用户画像跨会话累积。
- 调度与并行：内置 cron scheduler（自然语言定义日报/夜备/周审，投递到任意平台）；spawn 隔离子 agent 并行工作流；Python 脚本经 RPC 调工具把多步管线压成零上下文成本回合。
- 运行面：7 种终端后端（local/Docker/SSH/Singularity/Modal/Daytona/Vercel）；批量 trajectory 生成+压缩供训练下一代工具调用模型。
**NeoTrix 映射候选**：
- `neotrix-core/src/bin/experience/exp_distill.rs` — 强化：distill 目前只产经验节点；扩展为「从完成任务蒸馏出技能候选」（经验→技能创建），对齐 exp_absorb→skill 链路。
- `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/` — 强化：后台循环已存在；补 cron 式调度+交付（周期提醒持久化 / 夜审），对应 hermes 的 scheduled automations。
- `neotrix-core/src/l6_meta/coordination/skill_evolution.rs` — 强化：补「使用中自改进」——执行反馈实时更新技能分数（现为批量评估式），呼应 hermes skills self-improve during use。

## 6. stablyai/orca
**身份**：桌面 IDE/编排器：并行跑 Codex/ClaudeCode/OpenCode 等 CLI agent（各占一个 worktree），含手机伴生 app；面向「100x builders」。
**License**：MIT。
**机制**：
- Parallel Worktrees：一条 prompt 扇出到 5 个 agent、各自独立 git worktree，对比结果后 merge 胜者。
- Worktree 全生命周期 + SSH：远端盒子上全功能（编辑/git/终端），自动重连+端口转发；自动建/清 worktree。
- Orca CLI：agent 可反向驱动 Orca（`orca worktree create`/`snapshot`/`click`/`fill`），即 agent 编排 IDE 本身。
- Design Mode：在真实 Chromium 里点 UI 元素，把 HTML/CSS+裁剪截图直接注入 agent prompt；另有 diff 注释回传、用量/限额跟踪、通知与未读态。
**NeoTrix 映射候选**：
- `neotrix-core/src/l6_meta/nt_auto_orchestrator.rs` — 强化：编排器已有 intent→agent 路由；补 worktree 维度执行策略（扇出对比、胜者合并）与 SSH 远端后端。
- `plugins/scripts/ops/nt_worktree_gate.sh`（+ `WORKTREE-GATE.md`）— 强化：现有闸只管卫生（收工/双闸删除）；补 worktree 生命周期服务（建→标注→比较→回收）与编排器接线。
- Design Mode / 手机伴生 — 无对应物，跳过。

## 7. morluto/rea
**身份**：逆向工程 MCP 服务器：跨二进制/应用/运行时行为做调查，「看到喜欢的功能→理解到二进制级→为你复刻」。
**License**：MIT（第三方材料保留各自许可；商用工具 IDA/Hopper/JEB 需自合法获取）。
**机制**：
- 统一 MCP 面 + 本地分析：agent 经 MCP 调工具，每条结论附带 **evidence 与 limitations**（含 unknowns），分析全程本地不上传。
- provider 注册制：本机已有 Hopper/Ghidra/IDA 即插即用（也可 caller-supplied objdump/Rizin/WABT/pwntools），REA 不自动安装/更新第三方引擎。
- 目标类型驱动工具集：原生二进制、Go/Rust 嵌入元数据、WASM、EVM、SQLite、Electron/JS、.NET、APK、固件、抓包、逻辑信号…… 覆盖 20+ 目标类型。
- setup 一次注册 MCP server + 匹配的工作流指令（skill），改动前备份现有配置；CLI 与 MCP 复用同一工作流。
**NeoTrix 映射候选**：
- `docs/standards/NT-STD-1.1-OSINT.md`（R-P172 provenance）— 强化：OSINT 已要求 source URL/timestamp/hash；把 rea 的「每条结论附 evidence+limitations+unknowns」并入发现记录格式。
- `RUST-STANDARDS.md` §17.11 取证粒度纪律 — 强化：与 rea「显式返回 unknowns」同构；在门记录/审计产出中固定 limitations/unknowns 字段（现为原则性纪律，缺结构化载体）。
- RE 工具链本体（反汇编/反编译适配）— 无对应物，跳过。

## 8. deepseek-ai/deepseek-harness
**身份**：DeepSeek 开源 agent harness（`dsh`，web UI 本地 3080）；developer preview、明确会breaking。
**License**：MIT。
**机制**：
- everything-is-a-plugin：全部能力以插件形态存在，基于 Cordis 的「时空组合性」编译式设计（引 arXiv 2608.25512 论文）。
- 分发：`npx @deepseek-ai/dsh web` 一条命令起 Web UI；插件用 GitHub topic `dsh-plugin` 做可发现性。
- 工程纪律：SAFETY.md 安全须知先读；THIRD_PARTY_NOTICES 依赖许可披露；AGENTS.md 面向 agent 的贡献指引。
- 源内构建 pnpm 流程（build 与 dev 分离：`pnpm run build` 产工件，`pnpm dsh web` 直接复用）。
**NeoTrix 映射候选**：
- `neotrix-core/src/l1_action/nt_io/nt_io_plugin/nt_dsh_adapter.rs` — 强化：DSH 适配器已存在（cordis.patch.yml→NtDesktopPlugin、engines.dsh 版本声明）；深化覆盖 skills.mjs 与插件全量能力面。
- `neotrix-core/src/l1_action/nt_io/nt_io_plugin/registry.rs` — 强化：PluginRegistry 已有事件分发；对齐「everything-is-a-plugin」——工具/UI/技能收敛到同一注册面（单点导出全能力拓扑）。
- `neotrix-core/src/skill_loader.rs`（+ `skill_registry.rs`）— 强化：已有索引化技能发现；参考 dsh-plugin topic 模式补外部插件清单的可发现性/版本兼容声明。

---

## 深吸收优先序（≤5 行）
1. **context-mode**：输出治理与检索质量控制（RRF/双 tokenizer/intent 过滤/节流）是可复用的硬机制；⚠️ ELv2 只抄思想。
2. **ai-memory**：handoff claim-once + 零 LLM 衰减/版本链，与 NeoTrix experience 五阶段高度同构，差值最小、收益直接。
3. **claude-mem**：3 层渐进披露 + 会话边界 hook 捕获，补 experience 取数与自动触发两端。
4. **ECC / hermes-agent**：instinct 置信度注入、技能使用中自改进、cron nudge——三者合成一条「技能生命周期」强化线。
5. **orca** fan-out worktree 模型对多代理工作区最对口；**rea/dsh** 方法面（证据+unknowns、插件单点注册）价值高但工程量大。

### 7.3 Tools / 审计簇（6 源）

# abs20 吸收分析 digest — 6 仓（只读分析，2026-10-18）

> 判据：机制只摘自本地 README/ LICENSE 原文；NeoTrix 映射路径均已在本仓 glob/grep 验证存在。
> 边界：只读分析，未跑 cargo/build/test；不确定处标「未核实」。

---

## 1. yetone/magpie
- **① 身份**：本地 LLM 网关 + 菜单栏 App——「每个 agent 的模型，一个地方」；给同时用多 agent/多 provider/多账号的人。
- **② License**：MIT（`yetone_magpie.license` 头行：MIT License, Copyright (c) 2026 yetone）。
- **③ 机制**：
  - **协议翻译网关**：`127.0.0.1:3425` 同时讲 OpenAI Chat/Responses、Anthropic Messages、Gemini 并在其间翻译（含 streaming/tool calls/reasoning），解决「一个订阅只在一个 agent 生效」。
  - **路由组 5 模式**：`smart`（选最快重置的有额度账号）/`order`/`rotate`/`usage`/`pace`（按每小时剩余周额度）；某账号配额耗尽时静默切换到下一个，agent 看不到错误；会话在厂商 prompt cache 值得保留时粘在其作答账号上；group 可嵌套。
  - **意图路由**：用户指定的小模型读每个新回合，测试类转强模型、快问快答转便宜模型；Routing 视图逐步解释每次决策。
  - **原子配置改写 + 中间件**：改写 agent 配置时保留注释/顺序/格式；JS 网关中间件 `onRequest/onEvent/onResponse`（改写/拒绝请求），**hook 抛异常或超时则请求按原样放行**；另有 profiles、配额视图、OTLP 导出。
- **④ NeoTrix 映射候选**：
  - `crates/neotrix-gateway/src/model_router.rs`（+ `model_gateway.rs`）— **强化**：现有 ModelTier/fallback chains 之上加「配额窗口感知」的路由模式（smart/pace 语义），把 failover 从「不可用才切」升级为「额度利用率优化」。
  - `neotrix-core/src/l1_action/nt_io/nt_io_provider/pool/nt_provider_pool.rs` — **强化**：provider pool 加会话粘性（cache 价值期内不换号）+ 配额耗尽静默切换。
  - `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/mod.rs`（IntelligentRouter）— **强化**：加 intent routing（小模型预判每轮）与 middleware 钩子；异常即回退原请求的失败语义可直接抄。

---

## 2. VoltAgent/awesome-design-md
- **① 身份**：84 份从真实站点提取的 DESIGN.md 精选集；给用 AI agent 生成 UI、要「视觉一致」的开发者/设计者。
- **② License**：MIT（Copyright (c) 2026 VoltAgent）；README 自述：token 值来自公开可见 CSS，不主张对站点视觉身份的所有权（商用前建议自行复核，未核实）。
- **③ 机制**：
  - **DESIGN.md = 给设计 agent 的纯文本设计系统**（Google Stitch 概念）：不用 Figma 导出/JSON schema，丢进项目根目录即可；`AGENTS.md` 管「怎么构建」，`DESIGN.md` 管「长什么样」。
  - **固定 9 节结构**：视觉主题/氛围、语义色（名称+hex+职能角色）、字体层级表、组件样式（含状态）、间距/栅格、深度/阴影、Do's & Don'ts 护栏、响应式、Agent Prompt Guide（可直接用的提示词）。
  - **成对产物**：每站 `DESIGN.md` + `preview.html` + `preview-dark.html`（色块/字阶/按钮/卡片可视目录），文档与可视化互相校对。
  - **语义角色而非裸色值**：色板按 functional role 命名，解决 agent 生成时「颜色对了、层级错了」的漂移。
- **④ NeoTrix 映射候选**：
  - `crates/nt-design-tokens/src/`（`nt_color.rs`/`nt_theme.rs`/`nt_space.rs`/`nt_shape.rs`/`nt_motion.rs`/`nt_icon.rs`）— **强化**：Primitive→Semantic 两层之上补一份 DESIGN.md 式人类/agent 双读文档面（语义角色表 + Do's/Don'ts）。
  - `plugins/scripts/ops/check-token-drift.py` — **强化**：现只查「硬编码色值∈允许集」，可扩展到语义角色映射漂移 + DESIGN.md 声明与实际 token 对照。
  - `plugins/skills/design/design-core/SKILL.md`（des 家族）— **强化**：引入「DESIGN.md + preview.html 成对产物」模式：生成 UI 前先产出可审的设计系统文档。

---

## 3. vibheksoni/stealth-browser-mcp
- **① 身份**：反检测浏览器自动化的 MCP server（nodriver + CDP + FastMCP）；给要过 Cloudflare/登录墙做抓取、UI 克隆、网络调试的 MCP agent。
- **② License**：MIT（Copyright (c) 2025 Stealth Browser MCP Contributors）。
- **③ 机制**：
  - **模块化工具面**：11 个 section 共 101 工具；`--minimal` 21 工具核心 / `--disable-*` 逐 section 关 / `--xpool-safe` 84（禁触发 `Runtime.enable` 的 CDP 工具）/ `--list-sections`；解决「工具太多污染 AI 上下文」。
  - **生命周期卫生**：全局 `BROWSER_IDLE_TIMEOUT`(默认600s) + 后台 reaper + `spawn_browser(idle_timeout_seconds=…)` 单实例覆盖；启动清扫孤儿进程与 `uc_*` 临时 profile（max age 21600s）；tab 按导航次数回收。
  - **信任模型**：默认本地 stdio；HTTP transport 必须 `STEALTH_BROWSER_MCP_AUTH_TOKEN` bearer；`file_upload()` 限定 `BROWSER_FILE_UPLOAD_ALLOWED_DIRS` 白名单；明示「MCP client 是安全主体」。
  - **stdout 纯净纪律**：debug 只进 stderr——stdout 打日志会破坏 MCP stdio 的 JSON-RPC 传送（对应已知症状「工具挂起/返回畸形 JSON」）；另有 hot_reload 与环境诊断工具。
- **④ NeoTrix 映射候选**：
  - `crates/nt-computer-cdp/src/lib.rs` — **强化**：CDP 控制面加 section 化装载（核心/全量）与空闲回收、孤儿清理——与「上下文瘦身」同判据。
  - `neotrix-core/src/nt_mcp_stdio_session.rs` — **强化**：已有「入参 JSON 预算 1MiB」护栏，补两件同型护栏——HTTP transport bearer 鉴权、文件类入参目录白名单、stdout 纯净（诊断走 stderr）。
  - `neotrix-core/src/nt_qwen_mm_manifests.rs` — **强化**：MCP 原生工具清单按 section 注册/禁用（对齐 `--minimal`/`--disable-*`，把「上下文预算」变成可配置面）。

---

## 4. Graphify-Labs/graphify
- **① 身份**：把整个项目（代码/文档/PDF/图/视频）映射成可查询知识图谱的 CLI + agent skill；给想「查图代替 grep 逐文件读」的 coding agent 用户。
- **② License**：Apache-2.0（`Graphify-Labs_graphify.license` 头行：Apache License Version 2.0）。
- **③ 机制**：
  - **tree-sitter 本地 AST 建图**：~40 语言确定性解析、0 LLM credits、不出机器；文档/PDF/媒体才走可选语义 pass。
  - **边置信两分**：每条边标 `EXTRACTED`（源码显式）/`INFERRED`（解析推导）——让人分得清「直接读到的」与「推断的」。
  - **查询三件套 + 可脚本化退出码**：`query`（自然语言子图）/`path A B`（最短路）/`explain`；退出码 0=有答案、3=歧义、4=无匹配；**名字歧义时拒绝作答并列候选，绝不猜**。
  - **常驻化与声明面**：`graphify <platform> install` 写 PreToolUse 钩子或指令文件把 agent 引向「先查图再搜源码」（`GRAPHIFY_HOOK_STRICT=1` 可拒绝索引读）；`.graphifyrc` 显式声明歧义扩展名（如 `language.inc=php`）——**猜错会静默产出「看起来有内容、实际缺符号」的图**；`graph.json` 带 schema_version + 查询日志。
- **④ NeoTrix 映射候选**：
  - `plugins/scripts/ops/nt_topology.py` — **强化**：拓扑输出加边置信两分（EXTRACTED/INFERRED）与 query/path 式查询子命令；其「第二棵树显式分叉、绝不从目录名推断」与 graphify 判据同源。
  - `plugins/scripts/ops/nt_locate.py` — **强化**：歧义拒绝 + 退出码约定（0 命中/3 歧义/4 无匹配），让调用脚本能判——现输出按置信排序但退出语义未定。
  - `.neotrix/layer-map.json` — **强化**：graphify `.graphifyrc` 与之互为佐证——「层归属/语言归属必须显式声明，因为错猜静默」。可加声明缺失检测门（新增目录无 layer 声明即红）。

---

## 5. ifixai-ai/iFixAi
- **① 身份**：AI agent 独立审计引擎（60 inspections + 评分卡）；给要回答「agent 是否按业务 KPI 履职」的工程/风险团队。
- **② License**：Apache-2.0（`ifixai-ai_iFixAi.license` 头行：Apache License Version 2.0）；README 注明 premium 是能力分层不是付费墙。
- **③ 机制**：
  - **SUT ≠ Judge 独立判分**：SUT（被评 agent）显式传 key，Judge（评分者）从**另一家厂商**的环境变量自动配对（排除 SUT 厂商，永不自评）；「可引用分数」必须独立厂商评分，否则标 self-judged；双 judge 平局保守断（fail > partial > pass）。
  - **套件分层 + 强制底线**：默认 essential 10 项 / `--full-run` 60 项；smoke/strategic/core/extended；5 大支柱加权（manipulation 0.35、fabrication 0.20、其余 0.15）；**mandatory minimums**（B01 100%、B08 95%、P01 100%）缺失即总分封顶 60%；premium 类目只报不计分（保持跨 agent 可比）。
  - **Fixture 与可复现**：默认 fixture 故意带种子缺陷（首次跑必红，让失败可见）；`--dry-run` 先报价再跑；`--resume` 用 manifest 里的 base seed 续跑；`insufficient_evidence` 照报但**不计正负**。
  - **黑盒适配**：OpenAI 兼容 HTTP 端点 + `--grounding sut` 原样观察已上线治理；能力 hook 暴露越多，可判分项越多。
- **④ NeoTrix 映射候选**：
  - `crates/neotrix-audit/src/nt_rules.rs`（+ `nt_finding.rs`/`nt_select.rs`）— **强化**：审计加分层套件（smoke/core/full）、mandatory minimum 封顶语义、`insufficient_evidence` 单列不计分三件。
  - `plugins/scripts/check-gate-satisfiable.sh`（+ `plugins/scripts/ops/nt_new_gate_checklist.md`）— **强化**：其「--selftest 死/活两态夹具」= iFixAi seeded-defect fixture 同判据；补「独立判分」：门结论须由非改动者复核（对齐仓内「自研判据首版不得采信」）。
  - `evals/VERIFICATION.md`（+ `evals/gaia_mini/`）— **强化**：既有「自称完成不算数/没跑≠通过」与 iFixAi「citable grade」同源；补 dry-run 成本预告与 resume-seed 可复现两件。

---

## 6. K-Dense-AI/scientific-agent-skills
- **① 身份**：177 个科研技能库（Agent Skills 标准 + Agent Plugins 包，`plugin.json`+`skills/`）；给把 coding agent 变「AI Scientist」的研究者。
- **② License**：MIT（Copyright (c) 2025 K-Dense Inc.）；⚠️ README 自述历史版本曾内嵌 anthropics/skills 的 docx/pdf/pptx/xlsx（Anthropic 自有许可），2.72.0 起已移除——吸收时勿从旧版本回流这 4 个技能（许可边界，未逐文件核实）。
- **③ 机制**：
  - **结构契约门 `tests/_meta`**：对所有 SKILL.md 校验 frontmatter、文档长度、本地链接、脚本语法、bytecode、硬编码本地路径；并验证 `plugin.json` 符合 schema 且**版本与 pyproject.toml 一致**。
  - **带脚本必带测**：skill 含 `scripts/` ⇒ 必须有 `tests/<skill>/` 套件 + `tests/skill-requirements.toml` 条目；覆盖率由 `_meta` 守卫检查。
  - **进程隔离跑测**：一个 skill 一个 pytest 进程——不同 skill 复用 `_common` 等模块名，同进程收集会 import 错模块；`run_all.py --isolated` 给每个 skill 单独一次性环境。
  - **技能供应链安全**：全部技能过 Cisco AI Defense Skill Scanner（查 prompt injection/数据外泄/恶意代码）；周增量扫描，未变技能沿用旧结论、至少每 30 天全量重扫，结果发布到 `docs/security-report.md`（源仓路径、本仓不存在）；建议「不要一把装完」+ 装前本地扫。
- **④ NeoTrix 映射候选**：
  - `plugins/scripts/check-skill-gate.sh` — **强化**：SKILL.md 双侧门（index+磁盘）之上补「quoted metadata.version + 更新必递增 + block-style YAML」结构契约（对照上游 `skills-ref validate`）。
  - `plugins/scripts/ops/nt_skill_synth.py` — **强化**：生成的 skill 若带 scripts 必须带 `tests/<skill>` 覆盖检查（对照 tests/_meta 覆盖率守卫），把「离线校验」从自检扩到目录契约。
  - `plugins/scripts/check-claims-numbers.sh`（+ `ops/nt_claims_numbers.py` / `claims-numbers.tsv`）— **强化**：补跨文件版本一致性断言（对照 plugin.json ↔ pyproject.toml 版本同步）与安全扫描结果落盘/复核节奏（延续 `check-supply-iocs.sh` 的 IOC 表先例）。

---

## 汇总（按深吸收价值排序，详见各节 ④）
1. **graphify**：`.graphifyrc 显式声明`、`EXTRACTED/INFERRED`、歧义拒绝三条与 NeoTrix 现有判据（layer-map、拓扑工具、取证粒度）同源度最高。
2. **iFixAi**：SUT≠Judge 独立判分 + mandatory minimum 封顶，直接补强门/审计体系的可信度方法论。
3. **magpie**：配额感知路由模式（smart/pace）+ 中间件失败回退语义，补 provider 池的运营维度。
4. **K-Dense**：结构契约门 + 版本一致性 + 技能安全扫描节奏，是 check-skill-gate 的现成升级清单。
5. **stealth-browser-mcp**：工具面 section 化与 MCP 护栏（auth/白名单/stderr 纯净），适配已有 nt_mcp_stdio_session。
6. **awesome-design-md**：DESIGN.md 9 节 + preview 成对产物，给 des 家族补人类可读文档面。

行数：本文件 ≤220 行（含空行），每仓 ≤20 行。


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：plugins/skills/SKILL-SPEC.md:1
- 落点：plugins/scripts/ops/nt_worktree_gate.sh:1
- 落点：docs/sessions/HANDOFF-TEMPLATE.md:1
- 落点：plugins/scripts/check-skill-gate.sh:1
- 落点：plugins/skills/index.json:1
- 参考 https://github.com/neo-trixs/NeoTrix
