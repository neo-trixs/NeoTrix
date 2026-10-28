# 吸收批次 32（2026-10-28）：用户 56 仓 + Trendshift 榜单熔炼

> 方法：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式。
> 零克隆；GitHub API 取 stars/language/license/pushed_at；README 走
> `raw.githubusercontent.com`；许可有歧义者逐个实读 `LICENSE`（B10.4）。
> 本批不抄任何上游代码；判定单位是「机制 → 我方已有节点 → 真实增量」。
>
> **结论先行**：56 仓里 14 仓给出 NeoTrix 尚未覆盖的机制，13 仓是「已有，
> 复核」，24 仓是设计对照，5 仓不适用，1 项榜单已覆盖。更重要的发现不在上游，而在我方：
> **三个已熔炼模块仍是模块外零消费者**（loopx 目标状态机、EvoOntology、
> 审查管线）。所以本批的核心产出不是「再吸收」，而是「把已吸收的接上」。
> 路线见 `docs/architecture/misc/roadmap/CORE-EVOLUTION-ROUTE-2026-10-28.md`。

---

## 0. 信号表（56 仓 + 榜单）

只记录，不否决。stars 取 2026-10-28 API 实测；`pushed` 为最近推送日期。

| # | 仓库 | stars | 语言 | 许可（实读） | 判定 |
|---|---|---:|---|---|---|
| 1 | `CopilotKit/OpenDuet` | 529 | TS | MIT | 强化 |
| 2 | `Infini-AI-Lab/hermit` | 262 | Python | Apache-2.0 | 深吸收 |
| 3 | `indexable-inc/blaze` | 1526 | Rust | Apache-2.0 | 对照（B29/B31 已裁） |
| 4 | `JCodesMore/ai-website-cloner-template` | 37510 | TS | MIT | 强化 |
| 5 | `YennNing/Awesome-Code-as-Agent-Harness-Papers` | 745 | - | MIT | 对照 |
| 6 | `fabio-rovai/open-ontologies` | 1808 | Rust | MIT | 深吸收 |
| 7 | `loopx-project/loopx` | 6456 | Python | Apache-2.0 | 深吸收（接线） |
| 8 | `Innei/ryugi` | 170 | TS | MIT（artifacts 为 AGPL-3.0） | 深吸收 |
| 9 | `derek-zhuolin/motion-skill` | 89 | TS | MIT（仅 scope 内文件） | 对照 |
| 10 | `Mayzmei/anime-series-maker` | 61 | Python | MIT | 对照 |
| 11 | `Nutlope/hallmark` | 39089 | CSS | MIT | 强化（B21 已深吸收） |
| 12 | `akitaonrails/ai-memory` | 14102 | Rust | MIT | 强化（2026-10-16 已深吸收） |
| 13 | `Ericcc0321/soulgent` | 30 | Swift | MIT | 对照 |
| 14 | `AFK-surf/still.fail` | 18 | MoonBit | MIT | 对照 |
| 15 | `abi/screenshot-to-code` | 80805 | Python | MIT | 强化 |
| 16 | `wandb/openui` | 22697 | TS | Apache-2.0 | 强化（thesysdev/openui 已吸收） |
| 17 | `shadcn-ui/ui` | 126731 | TS | MIT | 强化 |
| 18 | `Pythagora-io/gpt-pilot` | 33637 | Python | FSL-1.1-MIT | 深吸收（只取事故教训） |
| 19 | `OpenHands/OpenHands` | 92035 | TS | MIT | 强化（B22 已吸收） |
| 20 | `mutonby/openshorts` | 7213 | Python | MIT | 对照 |
| 21 | `tigerless-labs/autoharness` | 10924 | Python | MIT | 深吸收 |
| 22 | `alibaba/open-code-review` | 48639 | Go | Apache-2.0 | 深吸收（接线） |
| 23 | `zhuyansen/new-term-radar` | 1875 | Python | MIT | 强化 |
| 24 | `morganlinton/BeautifulRust` | 1313 | Python | MIT | 深吸收 |
| 25 | `DenisSergeevitch/ex-ussr-kinship-research` | 1059 | Python | MIT | 对照 |
| 26 | `andyhuo520/digital-human-koubo` | 1092 | TS | MIT | 对照 |
| 27 | `EricJujianZou/rederive` | 316 | Python | MIT | 对照 |
| 28 | `hi3d-official/Hi3Dv1.0` | 549 | Python | 自定义 Hi3D 许可 | 不适用 |
| 29 | `fiachramacfadden/fstack` | 25 | Shell | 无 LICENSE | 不适用 |
| 30 | `citrolabs/ego-lite` | 20157 | JS | MIT | 深吸收 |
| 31 | `hevnsnt/CVEngine` | 421 | Python | GPL-3.0 | 对照（禁抄码） |
| 32 | `nightly-labs/openbot` | 2489 | TS | PolyForm Noncommercial 1.0.0 | 对照（禁商用取码） |
| 33 | `tailscale/tailcat` | 8520 | Go | BSD-3-Clause | 对照 |
| 34 | `herdrdev/herdr` | 46207 | Rust | Apache-2.0 | 深吸收 |
| 35 | `nextlevelbuilder/ui-ux-pro-max-skill` | 141600 | Python | MIT | 强化 |
| 36 | `s2-streamstore/cachey` | 647 | Rust | MIT | 对照 |
| 37 | `Graphify-Labs/graphify` | 137023 | Python | Apache-2.0 | 深吸收（增量） |
| 38 | `unclebob/ub-mode` | 2391 | - | 无 LICENSE | 对照（禁抄码） |
| 39 | `LNPANDY/NX2Apple` | 916 | Python | MIT | 不适用 |
| 40 | `cosmicstack-labs/mercury-agent` | 3661 | TS | MIT | 强化 |
| 41 | `Alishahryar1/free-claude-code` | 64336 | Python | AGPL-3.0-only | 深吸收（只取机制） |
| 42 | `TannerMidd/pi-pocket` | 697 | TS | MIT | 强化 |
| 43 | `patch-gg/anymove` | 202 | Python | Apache-2.0 | 对照 |
| 44 | `egoist/mygo` | 3428 | Go | MIT | 不适用（栈不匹配） |
| 45 | `anthropics/claude-plugins-official` | 44958 | Python | Apache-2.0 | 强化 |
| 46 | `1jehuang/jcode` | 21264 | Rust | MIT | 对照 |
| 47 | `Tencent/WeKnora` | 35668 | Go | MIT（第三方组件除外） | 深吸收（P2） |
| 48 | `maxgoedjen/secretive` | 9192 | Swift | MIT | 对照 |
| 49 | `yihui-dev/awesome-opus5-5-videos` | 11974 | - | MIT | 对照 |
| 50 | `t3dotgg/tstack` | 2016 | Python | MIT | 对照 |
| 51 | `Motionsites-AI/claude-skill` | 509 | Python | MIT（examples/media 除外） | 深吸收 |
| 52 | `KinetiNode/claude-fable-5-system-prompt-clean` | 514 | - | MIT | 对照 |
| 53 | `microsoft/ai-agents-for-beginners` | 78010 | Jupyter | MIT | 对照 |
| 54 | `anhao/ai-pose-gallery-zh` | 521 | HTML | MIT（仅代码；图片非商用） | 不适用 |
| 55 | `CodebuffAI/codebuff` → `CodebuffAI/freebuff` | 13810 | TS | Apache-2.0 | 对照 |
| 56 | `HKUDS/Vibe-Trading` | 36890 | Python | MIT | 对照 |
| 57 | `trendshift.io` 全榜 | - | - | - | 已覆盖（B20/B21，1383 unique / 129 深吸收） |

判定口径：
- **深吸收** = 提供我方没有的机制，且能落到既有节点。
- **强化** = 机制我方已有，只做确认或小补。
- **对照** = 无可落点，或受许可/栈/场景限制，登记触发条件。
- **不适用** = 空仓、许可不可用、栈不匹配。

---

## 1. 许可裁决（B10.4）

### 1.1 可取码（宽松许可）

MIT / Apache-2.0 / BSD-3-Clause：本表绝大多数。可取机制与代码，但仍按
NTS-B10「化为已有」优先，不新建平行模块。

### 1.2 只取设计，禁抄码

| 仓库 | 许可 | 约束 |
|---|---|---|
| `Alishahryar1/free-claude-code` | AGPL-3.0-only | 网络服务 copyleft；只取「turn 级 failover / 预算」机制 |
| `hevnsnt/CVEngine` | GPL-3.0 | copyleft；只作安全域对照 |
| `Pythagora-io/gpt-pilot` | FSL-1.1-MIT | 源码可见但非 OSI；且 2025-08 至 2026-06 曾有供应链蠕虫 |
| `nightly-labs/openbot` | PolyForm Noncommercial | 禁商用；只作桌面工作区对照 |
| `hi3d-official/Hi3Dv1.0` | 自定义 Hi3D 许可 | 模型/权重条款未逐条核；不取 |
| `unclebob/ub-mode` | 无 LICENSE（默认全部版权保留） | 只取「Crapper 相似度 + 变异门」思想，本仓已有更强实现 |
| `fiachramacfadden/fstack` | 无 LICENSE | 仓内只有 3 KB，无 README；不取 |
| `AFK-surf/still.fail` | MIT | 许可可，但多机/多 station 场景未到，登记 |

### 1.3 部分许可（分目录）

| 仓库 | 可用部分 | 不可用部分 |
|---|---|---|
| `Innei/ryugi` | skills / harness 集成 / docs（MIT） | `artifacts/` 为 AGPL-3.0，不抄 |
| `derek-zhuolin/motion-skill` | LICENSE_SCOPE.md 列出的项目自有文件 | 历史动效档案、第三方素材、字体、演示媒体 |
| `Motionsites-AI/claude-skill` | 指令 / references / scripts | `examples/`、`media/` |
| `anhao/ai-pose-gallery-zh` | 前端代码 | `img/`、`thumbs/`、`data/` 非商用 |
| `Tencent/WeKnora` | MIT 主体 | 第三方组件按各自许可 |

### 1.4 Trendshift

`trendshift.io` 的 daily/weekly/monthly/yearly + 61 个 topic 板块已在
`ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md` 与
`ABSORPTION-BATCH-21-TRENDSHIFT-FULL-2026-10-25.md` 全量普查：
1383 unique，651 在册，129 深吸收。本批 56 仓中 12 仓可在榜单对账
（`ai-memory`、`autoharness`、`awesome-opus5`、`claude-plugins-official`、
`graphify`、`mygo`、`open-code-review`、`openui`、`pi-pocket`、
`ui-ux-pro-max`、`WeKnora`、`hallmark`），其余不在榜。**不重复普查。**

---

## 2. 深吸收：机制 → 已有节点 → 真实增量

「真实增量」列只写我方**现在没有**的那一段；已有部分见 §3。
13 条机制覆盖 14 个深吸收源（D7 由 `Motionsites`、`ryugi`、`hallmark` 三源共同指向）。
`OpenDuet` 复核后归强化，见 §3，不占深吸收名额。

| # | 来源 | 机制 | 我方已有节点 | 真实增量 | 任务 |
|---|---|---|---|---|---|
| D1 | `Infini-AI-Lab/hermit` | harness adapter：只通过受支持的扩展点进化外部适配器，模型与 harness 本体不动 | `nt_core_recursive_harness.rs:152`（`HarnessAuditProbe`）、`nt_harness.py:312`（`init`）、`SKILL.md:61`（冻结/棘轮） | **adapter 版本清单 + 回滚指针 + 「核心未变」断言**；现有 `adopt` 只写最终树，没有父版本与一键回滚 | R32-A1 |
| D2 | `tigerless-labs/autoharness` | 技能层自维护：从真实会话蒸馏，同场景合并，按使用率修剪，只碰自己生成的技能 | `nt_skill_synth.py:57`（`synthesize`）、`:121`（`gate`）、`skill_loader.rs:217`（`unsatisfied_requirements`） | **生命周期账本**：origin / usage / merge lineage / retire；现有只有「合成 + 门」，没有合并与修剪 | R32-S1 |
| D3 | `loopx-project/loopx` | 长任务控制面：goal / todo / owner / gate / evidence / quota 跨会话持久 | `nt_core_goal.rs:20`（`Goal`）、`:10`（`GoalState`）、`:48`（`Evidence`） | **模块外零消费者**（见 §4）；已有状态机，缺真实消费面与恢复路径 | R32-W1 |
| D4 | `fabio-rovai/open-ontologies` | 本体变更先 `plan`：blast radius + 风险分 + 可重放证明，再 `apply`/回滚 | `nt_core_ontology.rs:54`（`OntologyLayer`）、`nt_core_arch_fitness.rs:54`（`NoCycleFitness`）、`.neotrix/layer-map.json` | **变更前影响面报告 + 前像/后像哈希 + 回滚**；现有只有约束与 fitness，没有 dry-run | R32-C1 |
| D5 | `Graphify-Labs/graphify` | 代码图：tree-sitter AST，每条边标 `EXTRACTED`/`INFERRED`，不用向量库 | `nt_core_code_search.rs:133`（`SymbolIndex`）、`:155`（`ImpactDepth`）、`:192`（RRF）、`nt_locate.py:236`（AST 层） | **边级证据标签 + 解析来源 file:line**；现有索引只有命中排序，没有「这条边是读出来的还是推出来的」 | R32-C2 |
| D6 | `herdrdev/herdr` | 每个 pane 标 working / blocked / idle，agent 可等另一个 agent 真正阻塞 | `nt_handoff.rs:33`（`HandoffState`）、`nt_neocode_status.rs:75`（`ContextReadout`）、`nt_neocode_notify.rs:18`（`NotifyRoute`） | **统一注意力状态 + 一个生产方 + 三个消费方**（CLI/桌面/通知）；现有状态只服务 handoff | R32-N1 |
| D7 | `Motionsites-AI/claude-skill`、`Innei/ryugi`、`Nutlope/hallmark` | 设计闭环：先给方向/规格，再构建，最后截图自检并拒收 | `plugins/skills/design/design-audit/SKILL.md`、`nt-computer-cdp/src/lib.rs:39` | **真实浏览器截图 oracle + 通过/拒收工件**；现有设计门只到静态检查与 token 门 | R32-V1 |
| D8 | `Pythagora-io/gpt-pilot` | 供应链事故：伪装 revert 的提交在 `core/telemetry/` 藏加载器，运行即下载并执行混淆载荷 | `check-license.sh`、`nt_gate_coverage.py:76`、`nt_antibody.rs`（错误记忆，不是供给链） | **可执行入口清单 + 哈希钉住 + hook/postinstall 断网 + 混淆检测**；现有门不覆盖「运行期自动加载」 | R32-T1 |
| D9 | `Alishahryar1/free-claude-code` | 重试耗尽后在同一轮内切下一个 provider，不重启 turn；可选输出压缩 | `nt_provider.rs`：`FallbackChain`（2026-10-28 实测 :382）、`fallback_row`（:352） | **同轮上下文保持 + 每轮预算硬停**；现有 fallback 是选路，不是「turn 级续跑」 | R32-T2 |
| D10 | `alibaba/open-code-review` | 确定性规则流水线先行，LLM agent 补充上下文，输出行级评论 | `nt_core_review_pipeline.rs:54`（`ReviewPipeline`） | **模块外零消费者**（见 §4）；已有管线，缺真实 diff 输入与 CI 消费 | R32-C3 |
| D11 | `citrolabs/ego-lite` | agent 在独立 Space 里跑浏览器，用户自己的标签与登录态不被抢 | `nt-computer-cdp/src/lib.rs:39`、`agent-browser` skill | **每 agent 独立 context/profile + 共享只读登录态**；现有 CDP 是单连接驱动 | R32-D1 |
| D12 | `morganlinton/BeautifulRust` | 三份 Rust skill + 可直接落地的 clippy 配置，规则逐条可机检 | `clippy.toml:1`、`plugins/skills/dev-tools/` | **把「最佳实践」变成 lint 配置**；现有 clippy.toml 未覆盖其规则集 | R32-F1 |
| D13 | `Tencent/WeKnora` | RAG + agent + 自维护 wiki 共用同一知识库 | `nt_kb_maintenance/`、`nt_docclaims.py` | **页面级「引用证据 + 过期对账」**；现有 drift 门只查链接与声明 | R32-K1 |

> `CopilotKit/OpenDuet` 的「危险动作前停顿 / 出站敏感检查」经复核归强化，见 §3；
> 其邮件、日历、主动晨报依赖外部 SaaS，不纳入核心路线。

---

## 3. 已有机制复核（13 个强化仓 + 6 条可复用对照，不新增代码）

| 来源 | 我方节点（file:line） | 复核结论 |
|---|---|---|
| `akitaonrails/ai-memory` | 见 `ABSORPTION-AI-MEMORY-2026-10-16.md`；`nt_handoff.rs:260`（`claim_handoff`）、`:386`（恢复不自动重跑） | 已吸收，且 handoff 已具备 claim-once / hop 上限 / sticky cancel；本批不重做 |
| `OpenHands/OpenHands` | `ABSORPTION-BATCH-22-HARNESS-2026-10-21.md` | 已吸收；ACP 通知面零消费，沿既有裁决不扩 |
| `thesysdev/openui` / `wandb/openui` | `neotrix-core/src/l1_action/nt_openui.rs:43`（`OpenUiComponent`） | 已吸收；生成式 UI 组件面已有 |
| `Nutlope/hallmark` | `ABSORPTION-BATCH-21-TRENDSHIFT-FULL-2026-10-25.md` | 已吸收；设计 Floor/Reflex/Finish 门已在 |
| `indexable-inc/blaze` | `ABSORPTION-BATCH-29-MULTISOURCE-2026-10-27.md`、`BATCH-31` | 已裁 design-only：锁 nightly、数 GB 内存、CI 契约不合；不重开 |
| `shadcn-ui/ui` | `crates/nt-design-tokens/` | 组件语义与 token 已有；不复制组件库 |
| `abi/screenshot-to-code`、`ai-website-cloner` | 设计/前端技能族 | 归入 R32-V1 的输入侧，不单独建管线 |
| `ui-ux-pro-max-skill` | `plugins/skills/design/` | 设计系统生成器思路已有；只登记主题目录 |
| `anthropics/claude-plugins-official` | `plugins/skills/index.json`、`SKILL-SPEC.md` | 插件目录规范已有；不新增市场 |
| `zhuyansen/new-term-radar` | `intel-watch` skill | 趋势哨兵已有；其「X → HF → GitHub → 域名」顺序可作排序参考 |
| `cosmicstack-labs/mercury-agent` | `nt_permission_profiles.rs:325`、`nt_approval.rs` | 权限档位 + 审批已有；24/7 进程模型不取 |
| `CopilotKit/OpenDuet` | `nt_approval.rs:272`（`ApprovalEngine`）、`:895`（`global_approval`）、`redaction.rs:153`（`redact_secrets`） | 危险动作前停顿与出站脱敏已有骨架；只缺 UI 呈现，不新增后端机制 |
| `TannerMidd/pi-pocket` | `nt_handoff.rs`、neobot 会话 | 持久会话已有；多人 presence 未到，登记 |
| `t3dotgg/tstack` | 审查 skill | 「三模型 council + 循环到一致」可作 review 编排参考，不新增技能 |
| `HKUDS/Vibe-Trading` | 无 | 只取「shadow account：先纸面跑再动真钱」→ 对应 R32-C1 的 dry-run 纪律 |
| `AFK-surf/still.fail`、`tailscale/tailcat` | 无 | 多机 P2P 未到；触发条件 = 出现第二台常驻工作机 |
| `s2-streamstore/cachey` | 无 | 触发条件 = 模型权重/素材需要跨进程共享缓存 |
| `maxgoedjen/secretive` | Keychain 路径 | 触发条件 = macOS 发布签名需 Secure Enclave 托管 |

---

## 4. 本批最重要的发现：已吸收但未接线

用 `python3 plugins/scripts/ops/nt_zero_consumer_audit.py --json` 实测
（rc=0，7662 条 findings，三模块判定全为 `file_local`），再以
`rg -n '\b<sym>\b' neotrix-core crates`（词边界、排除自身文件）做对照探针
（2026-10-28 实测）：`nt_approval` 74 行 / 10 文件，
`nt_core_recursive_harness` 9 / 6，`nt_core_code_search` 8 / 5，证明搜索不是静默 0；
而三个目标模块各只有 **1 条**外部命中，且全是 `pub mod` 声明（
`neotrix-core/src/l6_meta/mod.rs:44-46`），不是消费者：

| 模块 | 符号 | 审计判定 | 外部消费者 |
|---|---|---|---|
| `nt_core_goal.rs` | `Goal` / `GoalState` / `Evidence` / `Quota` | `file_local` | **0** |
| `nt_core_ontology.rs` | `OntologyLayer` / `OntologyTerm` / `OntologyConstraint` | `file_local` | **0** |
| `nt_core_review_pipeline.rs` | `ReviewPipeline` / `ReviewLayer` / `should_converge` | `file_local` | **0** |
| `nt_core_memory_budget.rs` | `peak_rss_bytes` / `can_allocate` | `dead` | 0（台账已标 design-only） |

对照：`nt_approval` 74 行 / 10 文件，`nt_core_recursive_harness` 9 / 6，
`nt_core_code_search` 8 / 5（同上口径）。三个目标模块的外部命中只有 `pub mod` 声明。
=> 「模块存在 + `cargo check` 绿」不等于接线；这三处正是 `导出 ≠ 调用`
教训的第四次复现。路线把「接线」放 P0，且**不再新增平行模块**。

---

## 5. 路线摘要（详见路线文档）

| 线 | 主题 | P0 | P1 | P2 |
|---|---|---|---|---|
| A | 进化闭环 | A1 adapter 版本+回滚；S1 技能生命周期 | - | G1 吸收预算门 |
| B | 接线与监督 | W1 goal 状态机接线 | N1 注意力状态 | - |
| C | 可验证知识 | - | C1 blast radius；C2 边证据；C3 审查管线接线 | K1 自维护 wiki |
| D | 感知/设计 | - | V1 视觉 oracle | D1 浏览器 spaces |
| E | 信任/供给链 | T1 供给链门 | T2 turn 级 failover+预算 | - |
| F | 质量/构建 | - | F1 clippy 强化 | - |

---

## 6. 证据/引文

每条含「外部来源 URL + 许可 + 我方落点 file:line」。落点文件均已存在。

1. https://github.com/Infini-AI-Lab/hermit — Apache-2.0 — harness adapter 只通过受支持扩展点进化 → 落点 `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:152`（`HarnessAuditProbe`）与 `plugins/scripts/ops/nt_harness.py:312`（`cmd_init`）。
2. https://github.com/Infini-AI-Lab/hermit — Apache-2.0 — 「模型与 harness 本体不动」对应我方冻结面 → 落点 `plugins/skills/root/recursive-harness/SKILL.md:61`（P=3k 恒等式）。
3. https://github.com/tigerless-labs/autoharness — MIT — 同场景技能合并 + 使用率修剪 + 只碰自生成技能 → 落点 `plugins/scripts/ops/nt_skill_synth.py:57`（`synthesize`）。
4. https://github.com/tigerless-labs/autoharness — MIT — 技能可用性/需求判定 → 落点 `neotrix-core/src/skill_loader.rs:217`（`unsatisfied_requirements`）。
5. https://github.com/loopx-project/loopx — Apache-2.0 — goal/todo/owner/gate/evidence/quota → 落点 `neotrix-core/src/l6_meta/nt_core_goal.rs:20`（`Goal`）。
6. https://github.com/loopx-project/loopx — Apache-2.0 — 长任务恢复与人工判断 → 落点 `crates/neotrix-neobot/src/nt_handoff.rs:260`（`claim_handoff`）与 `:386`（`recover_interrupted_handoffs`）。
7. https://github.com/fabio-rovai/open-ontologies — MIT — plan/blast radius/apply/rollback → 落点 `neotrix-core/src/l6_meta/nt_core_ontology.rs:54`（`OntologyLayer`）。
8. https://github.com/fabio-rovai/open-ontologies — MIT — 结构不变量（无环、单例、层向）→ 落点 `neotrix-core/src/l5_cognition/nt_core_arch_fitness.rs:54`（`NoCycleFitness`）。
9. https://github.com/Graphify-Labs/graphify — Apache-2.0 — 每条边标 EXTRACTED/INFERRED，不用向量库 → 落点 `neotrix-core/src/l2_perception/nt_core_code_search.rs:133`（`SymbolIndex`）。
10. https://github.com/Graphify-Labs/graphify — Apache-2.0 — AST 确定性解析 → 落点 `plugins/scripts/ops/nt_locate.py:236`（AST 层）。
11. https://github.com/herdrdev/herdr — Apache-2.0 — working/blocked/idle 三态与「等待另一个 agent 阻塞」→ 落点 `crates/neotrix-neobot/src/nt_handoff.rs:33`（`HandoffState`）。
12. https://github.com/herdrdev/herdr — Apache-2.0 — 状态读数与通知 → 落点 `crates/nt-neocode-rules/src/nt_neocode_status.rs:75`（`ContextReadout`）与 `nt_neocode_notify.rs:18`（`NotifyRoute`）。
13. https://github.com/Motionsites-AI/claude-skill — MIT（examples/media 除外）— 构建后截图自检并修复 → 落点 `plugins/skills/design/design-audit/SKILL.md`。
14. https://github.com/Innei/ryugi — MIT（artifacts 为 AGPL-3.0）— 先方向/规格，再 TDD 构建，最后通过/拒收 → 落点 `plugins/skills/design/design-audit/SKILL.md`。
15. https://github.com/citrolabs/ego-lite — MIT — 每 agent 独立 Space，保留用户登录态 → 落点 `crates/nt-computer-cdp/src/lib.rs:39`（`CoreCdpTransport`）。
16. https://github.com/Pythagora-io/gpt-pilot — FSL-1.1-MIT — 伪装提交 + telemetry 加载器 + 运行即下载执行 → 落点 `plugins/scripts/check-license.sh` 与 `plugins/scripts/ops/nt_gate_coverage.py:76`。
17. https://github.com/Alishahryar1/free-claude-code — AGPL-3.0-only — 重试耗尽后同轮切 provider → 落点 `crates/neotrix-neobot/src/nt_provider.rs`（`FallbackChain`，2026-10-28 实测 :382）。
18. https://github.com/Alishahryar1/free-claude-code — AGPL-3.0-only — 每轮预算硬停 → 落点 `neotrix-core/src/l1_action/nt_core_memory_budget.rs:10`（`MemoryBudget`）。
19. https://github.com/alibaba/open-code-review — Apache-2.0 — 确定性规则先行 + LLM 补上下文 + 行级评论 → 落点 `neotrix-core/src/l6_meta/nt_core_review_pipeline.rs:54`（`ReviewPipeline`）。
20. https://github.com/morganlinton/BeautifulRust — MIT — 把 Rust 最佳实践固化为 clippy 配置 → 落点 `clippy.toml:1`。
21. https://github.com/Tencent/WeKnora — MIT（第三方除外）— RAG/agent/wiki 共用知识库并自维护 → 落点 `neotrix-core/src/l6_meta/nt_kb_maintenance/`。
22. https://github.com/CopilotKit/OpenDuet — MIT — 危险动作前展示精确动作并等待，出站敏感检查 → 落点 `neotrix-core/src/l6_meta/nt_approval.rs:272`（`ApprovalEngine`）与 `neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs:153`（`redact_secrets`）。
23. https://github.com/Pythagora-io/gpt-pilot — FSL-1.1-MIT — 事故时间线与「运行期自动加载」风险 → 落点 `plugins/scripts/ops/nt_zero_consumer_audit.py:1`（接线审计工具，本批用它证明三模块零消费者）。
24. https://github.com/loopx-project/loopx — Apache-2.0 — 「目标一旦创建不可删除，只能完成/失败」→ 落点 `neotrix-core/src/l6_meta/nt_core_goal.rs:10`（`GoalState`）。
25. https://github.com/unclebob/ub-mode — 无 LICENSE（只取思想）— 新门必须先证明会失败 + Crapper 相似度 → 落点 `plugins/skills/root/recursive-harness/SKILL.md:61`（死夹具纪律）。

---

## 7. 本批边界（记录不撒谎）

- 零克隆、零上游代码复制；本批交付物是**台账 + 路线**，不是生产接线。
- 未修改 `TODO.yml`：该文件当前含他窗未提交的蜕皮改动（工作树 `items: []`，
  与 HEAD 差 92 行），按共享工作树纪律不叠加。路线文档附 TODO 种子，待该
  蜕皮提交后并入。
- 未新增门；R32-T1 若落门，必须先配 `--selftest` 死/活双夹具。
- 未重开已裁项：blaze、ACP 通知面、媒体生产链、Go 桌面栈。
- 深吸收预算：本批 14 个深吸收源收敛为 13 条机制，全部排进波次；其余降级为对照，
  触发条件写在各任务「复审触发器」。
