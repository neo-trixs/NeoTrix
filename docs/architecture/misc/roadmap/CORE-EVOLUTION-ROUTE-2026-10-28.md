# NeoTrix 核心进化迭代路线（批次 32 收束）— 2026-10-28

> 来源：`docs/architecture/absorption/ABSORPTION-BATCH-32-USER-57-2026-10-28.md`
> （56 仓 + Trendshift 全榜复核）。
> 增量：批次 33（用户第二批 9 仓）见 §9，不改变本文件 W0/W1 排期。
> 定位：**增量路线，不取代** `EVOLUTION-ITERATION-ROUTE-2026-10-23.md` 的
> X / B / C 三线；本文件只回答「这批外部信号之后，下一步先做什么」。
> 纪律：每条任务带落点 file:line、可机证判据、前置与复审触发器；
> 零消费者规格不排期；新门先证明会失败。

---

## 0. 一页结论

### 0.1 诊断

本批 56 仓指向同一个趋势：代码 agent 的竞争面已从「模型能力」转到
**harness 的自我维护、可监督、可验证**。NeoTrix 的 harness 自进化
（冻结评测 + R=4k/P=3k + 棘轮 + 经验桥）已是同代完整的一档；
真正拖住下一步的不是「缺新机制」，而是三处**已有机制没有接到消费者**：

| 已有模块 | 来源 | 外部消费者 | 后果 |
|---|---|---:|---|
| `nt_core_goal.rs` | loopx | 0 | 长任务状态机只能看不能用 |
| `nt_core_ontology.rs` | EvoOntology | 0 | 本体只能定义不能治理 |
| `nt_core_review_pipeline.rs` | 审查管线 | 0 | 审查只能读代码不能跑 diff |

=> 本批核心路线 = **先接线，再补闭环**，不是再开 56 个新模块。

### 0.2 三条主线

1. **闭环**：adapter 版本 + 回滚；技能有生有死。
2. **平面**：一个注意力状态、一个可验证知识面、一个截图 oracle。
3. **底线**：供给链入口可枚举、可钉哈希、可断网。

### 0.3 优先级（先做这四件）

| 序 | 任务 | 为什么现在 |
|---|---|---|
| 1 | `R32-W1` 接线 goal 状态机 | 零成本激活已有 loopx 熔炼；它是长任务恢复的地基 |
| 2 | `R32-S1` 技能生命周期 | 技能只增不减已经发生；再吸收会放大噪声 |
| 3 | `R32-A1` adapter 版本 + 回滚 | 没有回滚的进化不是进化，是赌博 |
| 4 | `R32-T1` 供给链门 | gpt-pilot 事故证明「运行期自动加载」不在现有门视野内 |

---

## 1. 排序原则（本路线为什么这样排）

1. **接线优先于新增**：`nt_zero_consumer_audit.py` 判 `file_local` 的模块，
   先接一个真实消费者，再谈扩展。禁止用「导出」冒充「接入」。
2. **一个机制只落一个节点**：同一原语已在别处 => 判强化，不建平行模块。
3. **每条任务必须有可机证判据**：命令 + 期望输出，或死/活双夹具；
   「代码写好了」不算完成。
4. **吸收预算**：每批深吸收**同期落地** <= 3 个落点；只绑定任务、未开工的外部仓
   进入波次队列，未绑定任务的外部仓只进对照表。
   本批 14 个深吸收源收敛为 13 条机制，全部进波次；其中 W0 两条同期落地，其余排队。
5. **不重开已裁项**：blaze、ACP 通知面、媒体生产链、Go 桌面栈。
6. **共享台账不叠加**：`TODO.yml` 当前含他窗蜕皮改动，本文件附种子，
   待该蜕皮提交后并入。

---

## 2. 路线

### 线 A — 进化闭环（harness 自己变好，但裁判不下场）

#### A1 `R32-A1` adapter 版本清单 + 回滚

| 项 | 内容 |
|---|---|
| 机制来源 | `Infini-AI-Lab/hermit`（Apache-2.0）：只通过受支持扩展点进化外部 adapter，模型与 harness 本体不动 |
| 落点 | `plugins/scripts/ops/nt_harness.py:312`（`cmd_init`）、`:467`（`cmd_verify`）；`neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:602`（`ingest_into`） |
| 真实增量 | 现有 `adopt` 只写最终组件树；缺 `adapter.json`（父版本 sha、可编辑面、冻结面哈希）、缺 `rollback --to`、缺「adopt 前后核心哈希不变」断言 |
| DoD | ① `adopt` 生成 `adapter.json`，含 `parent_sha` / `files_sha` / `frozen_sha`；② `rollback --to <sha>` 后 `verify --strict` 绿；③ 两次 adopt 之间 `frozen_sha` 不变；④ `--selftest` 有「回滚成功」与「回滚到被篡改版本必须红」两态 |
| 前置 | 无（纯脚本 + 已有 surface JSON） |
| 波次 | W1 |
| 复审触发器 | 出现第二个 harness 域，或 rollback 被真实使用一次后 |

#### A2 `R32-S1` 技能生命周期（合并 / 修剪 / 归属）

| 项 | 内容 |
|---|---|
| 机制来源 | `tigerless-labs/autoharness`（MIT）：同场景合并、按使用率修剪、只碰自己生成的技能 |
| 落点 | `plugins/scripts/ops/nt_skill_synth.py:57`（`synthesize`）、`:121`（`gate`）；`neotrix-core/src/skill_loader.rs:217`（`unsatisfied_requirements`）；`plugins/skills/index.json` |
| 真实增量 | 现有只有「合成 + 门」；缺 origin（generated/manual/installed）、usage 计数、merge lineage、retire 动作 |
| DoD | ① 合成技能带 `origin: generated` + `source_session`；② 3 个同场景夹具技能合并成 1 个，保留 `merged_from` 链；③ 30 天零加载的 generated 技能被 retire，manual/installed 不动；④ 每条动作写 per-skill ledger |
| 前置 | 无 |
| 波次 | W0 |
| 复审触发器 | generated 技能数 > manual 技能数时，改人工审批 |

#### A3 `R32-G1` 吸收预算门（治理，P2）

| 项 | 内容 |
|---|---|
| 机制 | 本路线 §1.4：深吸收必须绑定任务；未绑定只进对照 |
| 落点 | `plugins/scripts/ops/nt_absorption_evidence_gate.py`（扩展），`plugins/scripts/gate-registry.tsv` |
| DoD | 2026-10-28 之后的吸收文档若含「深吸收」但无 `任务: R32-*` 行 => 红；含有效任务 id => 绿；`--selftest` 两态；旧文档进 baseline |
| 波次 | W3 |
| 复审触发器 | 连续两批深吸收落点 <= 3 时，降为 advisory |

---

### 线 B — 接线与监督（让状态可见、可等、可恢复）

#### B1 `R32-W1` 接线 goal 状态机（P0 第一件）

| 项 | 内容 |
|---|---|
| 机制来源 | `loopx-project/loopx`（Apache-2.0）：goal / todo / owner / gate / evidence / quota 跨会话持久 |
| 落点 | `neotrix-core/src/l6_meta/nt_core_goal.rs:20`（`Goal`）、`:10`（`GoalState`）、`:48`（`Evidence`）；CLI 面 `neotrix-core/src/unified_cmd.rs`；长任务面 `crates/neotrix-neobot/src/nt_store/nt_store_routines.rs` |
| 真实增量 | 模块外 0 消费者；状态机没有持久化路径、没有 CLI、没有与 routine/handoff 对接 |
| DoD | ① `nt goal start/list/status` 三命令可用；② 每行输出 `id/state/owner/used_turns/max_turns/used_cost`；③ `kill -9` 后重启，同一 goal 读到且 `used_turns` 不回退；④ `nt_zero_consumer_audit.py` 对 `nt_core_goal.rs` 不再是全 `file_local`（至少 1 条外部引用）；⑤ `cargo test -p neotrix --lib nt_core_goal` 绿 |
| 前置 | 无 |
| 波次 | W0 |
| 复审触发器 | neobot routine 生命周期改造时，合并两套状态 |

#### B2 `R32-N1` 统一注意力状态（working / blocked / idle / needs-approval）

| 项 | 内容 |
|---|---|
| 机制来源 | `herdrdev/herdr`（Apache-2.0）：每个 pane 三态，「等待另一个 agent 真正阻塞」 |
| 旧裁决复核 | `ABSORPTION-DSH-TUI-BLENDER-ZCODE-2026-10-19.md` 曾判 n/a，理由是「本仓无 pane 宿主协议」。本批宿主改为**会话**（neobot / neocode / desktop），不是 pane，条件已变 |
| 落点 | `crates/neotrix-neobot/src/nt_handoff.rs:33`（`HandoffState`）；`crates/nt-neocode-rules/src/nt_neocode_status.rs:75`（`ContextReadout`）；`crates/nt-neocode-rules/src/nt_neocode_notify.rs:18`（`NotifyRoute`） |
| 真实增量 | 现有状态只服务 handoff；没有跨会话统一读数，也没有「阻塞原因」 |
| DoD | ① 一个 `attention` 字段/枚举，取值恰好四态；② 每个活跃会话恰好一个态；③ `blocked` 必须带 reason，且触发一条通知；④ CLI `status --json` 与桌面侧栏消费同一份 JSON；⑤ 三夹具：启动=working、等审批=needs-approval、停下=idle |
| 前置 | B1（共用会话 id） |
| 波次 | W1 |
| 复审触发器 | 出现第三类消费方（移动端/通知网关）时，抽共享类型 |

---

### 线 C — 可验证知识（说得清，也查得回）

#### C1 `R32-C1` 本体/layer-map 变更影响面 + 回滚

| 项 | 内容 |
|---|---|
| 机制来源 | `fabio-rovai/open-ontologies`（MIT）：plan 先算 blast radius / 风险 / 证明，再 apply；`HKUDS/Vibe-Trading` 的 shadow account 同构（先纸面跑） |
| 落点 | `neotrix-core/src/l6_meta/nt_core_ontology.rs:54`（`OntologyLayer`）；`neotrix-core/src/l5_cognition/nt_core_arch_fitness.rs:54`（`NoCycleFitness`）；`.neotrix/layer-map.json` |
| 真实增量 | 现有只有术语/约束/结构 fitness；缺变更前影响面、缺前像/后像哈希、缺回滚 |
| DoD | ① `nt ontology plan <change>` 输出 impacted nodes / risk / dry-run diff；② `apply` 写 before/after sha；③ `rollback` 后 layer-map 字节级一致；④ 夹具：新增一条约束 => 报告 N 个受影响节点；伪造变更 => 门红 |
| 前置 | 无 |
| 波次 | W2 |
| 复审触发器 | 本体开始驱动运行时路由（而非只做描述）时，升级为 P0 |

#### C2 `R32-C2` 代码图边证据（EXTRACTED / INFERRED）

| 项 | 内容 |
|---|---|
| 机制来源 | `Graphify-Labs/graphify`（Apache-2.0）：tree-sitter AST，确定性地图，每条边标来源，不用向量库 |
| 落点 | `neotrix-core/src/l2_perception/nt_core_code_search.rs:133`（`SymbolIndex`）、`:155`（`ImpactDepth`）、`:192`（`reciprocal_rank_fusion`）；`plugins/scripts/ops/nt_locate.py:236`（AST 层） |
| 真实增量 | 现有索引有命中排序与影响深度，但没有「这条边是源码读出还是解析推断」 |
| DoD | ① 固定 5 条查询，每条结果边带 `tag` + `source(file:line)`；② 歧义解析标 `INFERRED`，不得冒充 `EXTRACTED`；③ 全程 0 次网络/LLM 调用（断言）；④ 3 个已知调用点与 `rg` 对账一致 |
| 前置 | 无 |
| 波次 | W2 |
| 复审触发器 | 代码图进入问答链路时，补置信度门 |

#### C3 `R32-C3` 审查管线接线（确定性先行，LLM 补上下文）

| 项 | 内容 |
|---|---|
| 机制来源 | `alibaba/open-code-review`（Apache-2.0）：确定性规则流水线 + agent 工具 + 行级评论 |
| 落点 | `neotrix-core/src/l6_meta/nt_core_review_pipeline.rs:54`（`ReviewPipeline`）；`.github/workflows/`（审查 job）；审查 skill |
| 真实增量 | 模块外 0 消费者；管线没有真实 diff 输入，也没有把确定性结果与 LLM 结果分开报告 |
| DoD | ① 一个真实 diff 跑完三层，产出至少 1 条带 file:line 的 finding；② 确定性规则结果与 LLM 结果分区展示；③ CI 有一个非阻断 job 先观察 2 周；④ 0-consumer 审计出现外部引用 |
| 前置 | 无 |
| 波次 | W2 |
| 复审触发器 | 误报率 > 30% 时，先收紧规则再谈阻断 |

#### C4 `R32-K1` 自维护 wiki（P2）

| 项 | 内容 |
|---|---|
| 机制来源 | `Tencent/WeKnora`（MIT，第三方除外）：RAG / agent / wiki 共用知识库，页面可持续维护 |
| 落点 | `neotrix-core/src/l6_meta/nt_kb_maintenance/`；`plugins/scripts/ops/nt_docclaims.py` |
| DoD | ① 20 个页面带引用 `file:line` 或 URL；② 30 天 drift 检查新增 0；③ 过期页面被标 stale 而非静默保留 |
| 波次 | W3 |
| 复审触发器 | KB 页面数 > 200 时，改为自动巡检 |

---

### 线 D — 感知与设计（从「写出来」到「看见并对上」）

#### D1 `R32-V1` 视觉 oracle（截图 -> 对比 -> 通过/拒收）

| 项 | 内容 |
|---|---|
| 机制来源 | `Motionsites-AI/claude-skill`（MIT）+ `Innei/ryugi`（MIT）+ `Nutlope/hallmark`（MIT，已吸收）：先规格，再构建，再截图自检，最后人工/门拒收 |
| 落点 | `plugins/skills/design/design-audit/SKILL.md`；`crates/nt-computer-cdp/src/lib.rs:39`（`CoreCdpTransport`）；`plugins/scripts/check-layout.mjs` |
| 真实增量 | 现有设计门以静态规则/token 为主；缺「真浏览器截图 + 与批准稿对比」的工件 |
| DoD | ① 两个夹具：合规页通过、破版页（1px 位移或对比度不足）必须红；② 截图与判定工件落盘；③ 阈值写清，不靠手感；④ headless 可跑 |
| 前置 | 无 |
| 波次 | W2 |
| 复审触发器 | 设计技能新增时，纳入回归集 |

#### D2 `R32-D1` 浏览器 spaces（agent 不抢用户的标签与登录态）

| 项 | 内容 |
|---|---|
| 机制来源 | `citrolabs/ego-lite`（MIT）：agent 在独立 Space 跑，用户浏览不受影响，登录态可继承 |
| 落点 | `crates/nt-computer-cdp/src/lib.rs:39` |
| 真实增量 | 现有 CDP 是单连接驱动；缺每 agent 独立 context/profile 与只读登录态共享 |
| DoD | ① 用户与 agent 并发导航不同 URL，用户当前 URL 不变；② agent 能读共享 profile 的登录 cookie（只读），不能写；③ 不抢焦点（active tab 不变）；④ 两个 agent 之间 cookie 不串 |
| 波次 | W3 |
| 复审触发器 | 出现「agent 操作浏览器」的真实用户请求时，提前 |

---

### 线 E — 信任与供给链（门开着，门框写清谁从哪儿来）

#### E1 `R32-T1` 可执行入口供给链门

| 项 | 内容 |
|---|---|
| 机制来源 | `Pythagora-io/gpt-pilot`（FSL-1.1-MIT，只取事故教训）：伪装 revert 的提交在 `core/telemetry/` 藏加载器，运行即下载 Bun 并执行混淆载荷 |
| 落点 | `plugins/scripts/check-license.sh`；`plugins/scripts/ops/nt_gate_coverage.py:76`；新增薄壳 `plugins/scripts/check-supply-chain.sh` + gate registry |
| 真实增量 | 现有门查许可/禁词/未包装配，不覆盖 hook、postinstall、MCP server 启动脚本这类「运行期自动加载」入口 |
| DoD | ① 枚举可执行入口：`.git/hooks/*`、`package.json` scripts、`plugins/scripts/**/*.sh`、MCP 配置；② 每个入口钉 sha256；③ hook 内出现网络下载/`curl|sh`/base64 解码 => 红；④ 死夹具：伪造 postinstall 必须红；活夹具：干净仓必须绿；⑤ `--selftest` 两态 |
| 前置 | 无 |
| 波次 | W1 |
| 复审触发器 | 引入新的包管理器或插件市场时 |

#### E2 `R32-T2` turn 级 provider failover + 每轮预算

| 项 | 内容 |
|---|---|
| 机制来源 | `Alishahryar1/free-claude-code`（AGPL-3.0-only，只取机制不抄码）：重试耗尽后同轮切下一个 provider；预算硬停 |
| 落点 | `crates/neotrix-neobot/src/nt_provider.rs`：`FallbackChain`（2026-10-28 实测 :382）、`fallback_row`（:352）；`neotrix-core/src/l6_meta/nt_core_goal.rs:55`（`Quota`） |
| 真实增量 | 现有 fallback 是选路（跳过坏 lane），不是「同一 turn 续跑」；且没有每轮成本硬停 |
| DoD | ① mock 两个 provider 连续 500，第三个 provider 收到同一请求（同上下文、同 turn id）；② 预算超限 => 明确拒绝并给 reason，不静默截断；③ 工具副作用有幂等键，重放不重复执行；④ 0 次「turn 丢失」 |
| 波次 | W2 |
| 复审触发器 | 接入计费 provider 时，先补成本读数 |

#### E3 `R32-SEC1` Secure Enclave 签名（P2 / 对照）

| 项 | 内容 |
|---|---|
| 机制来源 | `maxgoedjen/secretive`（MIT）：SSH key 不可导出，Touch ID 访问控制 |
| 落点 | Keychain 路径（现有） |
| 触发条件 | macOS 发布签名需要硬件托管，或私钥出现在进程环境 |
| 波次 | 未排期 |

---

### 线 F — 质量与构建（把「最佳实践」变成可机检）

#### F1 `R32-F1` clippy 规则强化

| 项 | 内容 |
|---|---|
| 机制来源 | `morganlinton/BeautifulRust`（MIT）：三份 Rust skill + 可直接落地的 clippy 配置，规则逐条可机检 |
| 落点 | `clippy.toml:1`；`plugins/skills/dev-tools/` |
| 真实增量 | 现有 clippy.toml 未覆盖其规则集；「Rust 最佳实践」目前靠散文，不靠 lint |
| DoD | ① 规则差异表（新增/保留/拒绝各附理由）；② `cargo clippy -p neotrix --lib` 无新增 warning；③ 至少 3 条新规则各修一处真实违规；④ 不引入 `unwrap`/`expect` 例外 |
| 波次 | W3 |
| 复审触发器 | clippy 版本升级时重跑差异表 |

#### F2 `R32-F2` 会话内存读数（P2 / 对照）

| 项 | 内容 |
|---|---|
| 机制来源 | `1jehuang/jcode`（MIT）：每会话增量内存 ~3.3 MB，用来证明「多 agent 不熔机」 |
| 落点 | `neotrix-core/src/l1_action/nt_core_memory_budget.rs:10`（`MemoryBudget`） |
| 触发条件 | 同时跑 >= 4 个 agent 会话，或用户报告内存压力 |
| 波次 | 未排期 |

---

## 3. 波次

| 波次 | 任务 | 完成定义 | 备注 |
|---|---|---|---|
| **W0（1-2 天）** | R32-W1、R32-S1 | 两条 DoD 全绿 + 交接件 | 零新依赖；只动既有脚本/模块 |
| **W1（3-5 天）** | R32-A1、R32-T1、R32-N1 | 三条 DoD 全绿，其中 T1 必须有死/活两态 | A1 只改脚本；T1 新门先自证 |
| **W2（1 周）** | R32-C1、R32-C2、R32-C3、R32-T2、R32-V1 | 每条至少一个夹具；C3 先进 CI 观察不阻断 | 与构建并发时 `-j 1` |
| **W3（按需）** | R32-D1、R32-F1、R32-K1、R32-G1 | 按触发条件逐条启动 | 不一次性全开 |

排序依据：W0 两条都是「接线/清理」，风险最低、收益最直接；
W1 补进化闭环与供给链底线；W2 才是新增能力面。

---

## 4. 指标（防「感觉变好了」）

| 指标 | 当前 | 目标 | 怎么测 |
|---|---:|---:|---|
| 目标状态机外部消费者 | 0 | >= 1 | `nt_zero_consumer_audit.py` + `rg` 对照 |
| 本体模块外部消费者 | 0 | >= 1 | 同上 |
| 审查管线外部消费者 | 0 | >= 1 | 同上 |
| generated 技能有 origin/usage | 0 | 100% | `plugins/skills/index.json` 字段检查 |
| 同场景技能合并 | 未做 | 夹具 3 -> 1 | `nt_skill_synth.py` selftest |
| adapter 可回滚 | 无 | 1 条命令 | `rollback --to` + `verify` |
| 会话注意力状态覆盖 | 无 | 100% 活跃会话 | `status --json` 断言四态 |
| 本体变更带影响面报告 | 无 | 100% | plan 工件存在 + 哈希 |
| 代码图边带证据标签 | 无 | 100% | 固定查询集 |
| 视觉 oracle 夹具 | 0 | 2（过/红） | headless 跑 |
| 供给链入口钉哈希 | 未做 | 100% 入口 | `check-supply-chain.sh` |
| turn 丢失（provider 故障） | 未测 | 0 | mock 500 夹具 |
| 深吸收/批 | 14 候选 | <= 3 落点 | 吸收文档 `任务:` 行 |

---

## 5. 反目标（本批明确不做）

- 不引入 hermit 的 Python 训练环；只取 adapter 边界与回滚语义。
- 不重开 blaze（B29/B31 已裁 design-only：锁 nightly、数 GB 内存、CI 契约不合）。
- 不抄 `free-claude-code`（AGPL）、`CVEngine`（GPL）、`ub-mode`（无许可）的任何代码。
- 不引入 `nightly-labs/openbot`（PolyForm 非商用）与 `Hi3D`（自定义模型许可）。
- 不做媒体生产链（anime-series-maker / openshorts / digital-human / anymove / motion-skill）：
  当前无真实消费面；只保留 series bible 与镜头表两条设计对照。
- 不做 Go 桌面栈（mygo）、不做 Switch 逆向（NX2Apple）、不做 3D（Hi3D）。
- 不新建「agent 控制中心」平行模块；状态与控制面接到现有 neobot/neocode/desktop。
- 不给 ACP 通知面加功能（既有裁决：零消费）。
- 不重复普查 Trendshift（B20/B21 已 1383 unique）。

---

## 6. TODO 种子（待共享台账蜕皮提交后并入）

> `TODO.yml` 当前工作树版本含他窗未提交的蜕皮改动（`items: []`，与 HEAD 差 92 行），
> 按 AGENTS 共享工作树纪律不叠加。以下为待并入条目（14 条），字段与 `nt_molt.py` 对齐；
> 批次 33 的 3 条见 §9。合计 17 条，id 唯一。

```yaml
- id: r32-w1-goal-wiring
  title: 接线 loopx goal 状态机（nt_core_goal -> CLI + routine）
  status: done  # goal.rs/entry 合流（untracked 成品接管，106 tests 绿）
  priority: critical
  updated: '2026-10-28'
  definition: 'nt goal start/list/status 可用；kill -9 重启后 goal 可恢复且 used_turns 不回退；nt_zero_consumer_audit 对 nt_core_goal.rs 至少 1 条外部引用；cargo test -p neotrix --lib nt_core_goal 绿。'
- id: r32-s1-skill-lifecycle
  title: 技能生命周期（origin/usage/merge/retire）
  status: done  # skill_loader lifecycle/provenance（9aef90465 含）
  priority: critical
  updated: '2026-10-28'
  definition: '3 个同场景夹具合并为 1 且保留 merged_from；30 天零加载 generated 技能被 retire；manual/installed 不动；actions 写 per-skill ledger。'
- id: r32-a1-adapter-rollback
  title: harness adapter 版本清单 + 回滚
  status: in_progress  # 交接声称 53/53 但仓内无 adapter.json 落点——待重做
  priority: high
  updated: '2026-10-28'
  definition: 'adopt 写 adapter.json（parent_sha/files_sha/frozen_sha）；rollback --to 后 verify 绿；frozen_sha 跨 adopt 不变；--selftest 死/活两态。'
- id: r32-t1-supply-chain-gate
  title: 可执行入口供给链门（hook/postinstall/MCP）
  status: done  # supply-chain-pins.json + check-supply-chain.sh + nt_supply_chain_gate.py（selftest 5/5）合流
  priority: high
  updated: '2026-10-28'
  definition: '枚举四类入口并钉 sha256；网络下载/curl|sh/base64 解码即红；伪造 fixture 红、干净仓绿；--selftest 两态。'
- id: r32-n1-attention-state
  title: 统一会话注意力状态（working/blocked/idle/needs-approval）
  status: done  # entry/attention.rs 合流（6 tests）
  priority: high
  updated: '2026-10-28'
  definition: '每个活跃会话恰好一态；blocked 带 reason 并通知；CLI status --json 与桌面侧栏消费同一 JSON；三夹具。'
- id: r32-c1-ontology-blast-radius
  title: 本体/layer-map 变更影响面 + 回滚
  status: done  # eae0ac6ed
  priority: high
  updated: '2026-10-28'
  definition: 'plan 输出 impacted/risk/diff；apply 写前后 sha；rollback 后字节级一致；夹具一条约束变更。'
- id: r32-c2-code-edge-provenance
  title: 代码图边证据（EXTRACTED/INFERRED）
  status: done  # 1c1cbfe5d
  priority: high
  updated: '2026-10-28'
  definition: '固定 5 查询，边带 tag+file:line；歧义标 INFERRED；0 网络/LLM；3 个调用点与 rg 对账。'
- id: r32-c3-review-pipeline-wiring
  title: 审查管线接真实 diff（确定性先行）
  status: done  # 0c9410c4d
  priority: medium
  updated: '2026-10-28'
  definition: '真实 diff 产出 >=1 条 file:line finding；确定性/LLM 分区报告；CI 观察 2 周；0-consumer 审计出现外部引用。'
- id: r32-t2-turn-failover-budget
  title: turn 级 provider failover + 每轮预算
  status: done  # d4ddc10b1
  priority: medium
  updated: '2026-10-28'
  definition: 'mock 两次 500 后第三 provider 收到同 turn 同上下文；预算超限明确拒绝；工具副作用幂等；0 turn 丢失。'
- id: r32-v1-visual-oracle
  title: 真浏览器截图视觉 oracle
  status: done  # f84720930
  priority: medium
  updated: '2026-10-28'
  definition: '合规页绿、破版页红；截图与判定工件落盘；阈值写清；headless 可跑。'
- id: r32-d1-browser-spaces
  title: 浏览器 spaces（每 agent 独立 context，共享只读登录态）
  status: done  # f84720930（同 commit）
  priority: medium
  updated: '2026-10-28'
  definition: '用户与 agent 并发导航互不影响；agent 只读共享登录 cookie；不抢焦点；两 agent 不串 cookie。'
- id: r32-f1-clippy-hardening
  title: clippy 规则强化（BeautifulRust 差异表）
  status: done  # 9cd32ed78
  priority: medium
  updated: '2026-10-28'
  definition: '规则差异表（新增/保留/拒绝各附理由）；cargo clippy -p neotrix --lib 无新增 warning；至少 3 条新规则各修一处真实违规；不引入 unwrap/expect 例外。'
- id: r32-k1-self-maintaining-wiki
  title: 自维护 wiki（页面带证据 + 过期对账）
  status: done  # e0f65aa4c
  priority: low
  updated: '2026-10-28'
  definition: '20 个页面带 file:line 或 URL 引用；30 天 drift 检查新增 0；过期页面标 stale 而非静默保留。'
- id: r32-g1-absorption-budget-gate
  title: 吸收预算门（深吸收必须绑定任务）
  status: done  # 477bf6692 合流（selftest 两态）
  priority: low
  updated: '2026-10-28'
  definition: '2026-10-28 后的吸收文档含「深吸收」但无 任务: R32-*/R33-* 行则红；有效任务 id 则绿；--selftest 两态；旧文档进 baseline。'
```

---

## 7. 与既有路线的关系

| 既有路线 | 关系 |
|---|---|
| `EVOLUTION-ITERATION-ROUTE-2026-10-23.md` X-1..X-9 | 继续有效；本文件不重复晶体取数/自持项 |
| 同上 B-1..B-4（neobot） | `R32-N1` 是 B-1.5/B-3.1 的前置读数面；不替代 |
| 同上 C-A..C-F（neocode） | 继续有效；`R32-C3` 与 C-A4（clippy 欠账）同域但不同层 |
| `FINAL-ROADMAP-2026-09-29.md` | 本文件是吸收收束层的增量，不改主线排期 |
| `ABSORPTION-BATCH-29/31` | blaze/ego-lite 已登记；本文件只补 ego-lite 的落点与 D1 |

---

## 8. 指针（判据 + 去哪读）

- 本批台账与引文：`docs/architecture/absorption/ABSORPTION-BATCH-32-USER-57-2026-10-28.md`
- 既有三线总账：`docs/architecture/misc/roadmap/EVOLUTION-ITERATION-ROUTE-2026-10-23.md`
- harness 自进化：`plugins/skills/root/recursive-harness/SKILL.md`
- 零消费者审计：`plugins/scripts/ops/nt_zero_consumer_audit.py`
- 吸收引文门：`plugins/scripts/ops/nt_absorption_evidence_gate.py`
- 门覆盖台账：`plugins/scripts/ops/nt_gate_coverage.py`
- 共享工作树提交纪律：`AGENTS.md`「Always-On Core Rules」与
  `docs/sessions/2026-10/handoff-commit-only-2026-09-29.md`

---

## 9. 批次 33 增量（用户第二批 9 仓）

> 台账与引文：`docs/architecture/absorption/ABSORPTION-BATCH-33-USER-9-2026-10-28.md`
> 判定：2 深吸收（AiSOC、spec-kit）· 1 强化（codeg）· 5 对照 · 1 不适用。
> 本节只加 3 条任务，全部 W2/W3，**不改 W0/W1**。

### `R33-A1` 审批暂停持久化（suspend / resume / expire）

| 项 | 内容 |
|---|---|
| 机制来源 | `beenuar/AiSOC`（MIT）：审批是持久暂停，run 挂起到存储，重启后仍在，批准后恢复，过期带记录结局 |
| 落点 | `neotrix-core/src/l6_meta/nt_approval.rs:272`（`ApprovalEngine`）、`:628`（`expire_stale`）；`crates/neotrix-types/src/core/nt_core_approval.rs:209`（`PendingAction`，`created_at: Instant` 不可序列化）；`crates/neotrix-neobot/src/nt_handoff.rs:260`（claim-once 先例） |
| 真实增量 | 现有 pending 只在内存（该文件明写「本轮只做进程内审计」）；重启后旧 id 永久失配；没有「暂停-恢复-过期」与记录结局 |
| DoD | ① `submit` 落盘，重启后 `pending list` 能读到同一 id；② `resume` 后动作恰好执行一次（幂等键，重放不重复）；③ 超 ttl 的 pending 恢复时标 `expired` + reason，不静默丢；④ 两个夹具：重启恢复、过期恢复；⑤ 进程内旧路径不回归（74 行既有消费者仍绿） |
| 前置 | `R32-N1`（`needs-approval` 与暂停共用同一读数） |
| 波次 | W2 |
| 复审触发器 | 接入远程审批或多机时，改为 append-only 事件表 |

### `R33-B1` 技能/命令来源清单（artifact provenance）

| 项 | 内容 |
|---|---|
| 机制来源 | `github/spec-kit`（MIT）：artifact inventory 给出完整合成栈（layer / sourceId / strategy / active / hidden / sourcePath），并支持逐层覆盖 |
| 落点 | `neotrix-core/src/skill_loader.rs:93`（`ResolvedSkill`）、`:543`（`resolve_from_index`）；`plugins/skills/index.json` |
| 真实增量 | 现只取 `skill_dirs` 里第一个存在的路径，不记录哪一层赢、被谁覆盖、是否隐藏；无 JSON 清单。2026-09-28 实测 45/58 解析失败，说明这条面脆弱 |
| DoD | ① `nt skill which <name> --json` 输出 `stack`（layer / path / active）；② 同名技能在两个目录 => 两行，恰好一行 active；③ 覆盖一个后 active 翻转；④ `skills/index.json` 声明的每个 `file` 都存在（0 drift）；⑤ 0 次网络调用 |
| 前置 | 无 |
| 波次 | W2 |
| 复审触发器 | 技能目录超过 3 层，或引入外部 catalog 时，补优先级与签名 |

### `R33-G1` 门自证元门（negative control + 棘轮）

| 项 | 内容 |
|---|---|
| 机制来源 | `beenuar/AiSOC`（MIT）：`--prove-gate` 摘掉上游后要求整组规则全部沉默，「可执行是挣来的」；叠加本仓既有规则「新门必须先证明自己会失败」 |
| 落点 | `plugins/scripts/gate-registry.tsv:1`；`plugins/scripts/ops/nt_gate_coverage.py:146`（`selftest`）；`.github/workflows/` |
| 真实增量 | 规则只写在 AGENTS，没有判定强制执行；`nt_gate_coverage.py` 只判 CI 接线与豁免，不判「门会不会红」 |
| DoD | ① 每条 gate 在登记表标 `selftest: yes/no`；② 有 selftest 的门在 CI 至少跑一次（采样或分片）；③ 至少 3 条门做「摘掉被拦接线必须红」的死夹具；④ 棘轮：`selftest: no` 的存量计数只降不升；⑤ 元门自身 `--selftest` 死/活两态 |
| 前置 | 无 |
| 波次 | W3 |
| 复审触发器 | 误报超过 10% 时先修夹具，再谈阻断 |

### 波次与指标增量

| 波次 | 新增任务 | 备注 |
|---|---|---|
| W2 | `R33-A1`、`R33-B1` | 都在既有模块内改，不新增 crate |
| W3 | `R33-G1` | 先做棘轮，不一次性要求全部门自证 |

新增指标：

| 指标 | 当前 | 目标 | 怎么测 |
|---|---:|---:|---|
| 重启后可恢复的 pending 审批 | 0 | 100% | 两个夹具 |
| 技能来源清单覆盖层数 | 1（首个存在路径） | >= 3 层且标 active | `nt skill which --json` |
| 有红夹具的门 | 未统计 | 存量基线只降不升 | 登记表 `selftest` + CI 记录 |

### TODO 种子（与批次 32 §6 一并，待蜕皮提交后并入）

```yaml
- id: r33-a1-approval-durable-pause
  title: 审批暂停持久化（suspend/resume/expire）
  status: done  # 79667169b
  priority: high
  updated: '2026-10-28'
  definition: 'submit 落盘且重启可读；resume 恰好执行一次；过期标 expired+reason；两夹具；进程内旧路径不回归。'
- id: r33-b1-skill-provenance
  title: 技能/命令来源清单（artifact provenance）
  status: done  # 9aef90465
  priority: high
  updated: '2026-10-28'
  definition: 'nt skill which --json 输出 stack；同名两目录恰好一行 active；覆盖后翻转；index 声明的 file 全部存在；0 网络。'
- id: r33-g1-gate-negative-control
  title: 门自证元门（negative control + 棘轮）
  status: done  # e5ecbb971
  priority: medium
  updated: '2026-10-28'
  definition: '登记表标 selftest yes/no；有 selftest 的门 CI 跑一次；3 条死夹具；存量 no 只降不升；元门 selftest 两态。'
```
