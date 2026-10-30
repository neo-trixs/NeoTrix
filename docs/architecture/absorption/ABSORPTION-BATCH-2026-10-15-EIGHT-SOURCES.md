# ABSORPTION — 八源熔炼批次（7 GitHub + 1 论文，2026-10-15）

> 模式：URL-only 熔炼（NTS-B10.1–B10.4）。零克隆：GitHub HTML + `raw.githubusercontent.com`（许可正典路径）+ 关键源文件全文。
> 判定纪律：`absorb_to_capability.py` 已不存在 ⇒ 逐条开码 grounding，禁 keyword 猜（小仓误映射率 68%）。
> 本批 8 源全部 **落账 + 强化记录 / 路线图**，**0 本会话代码改动**（接线裁决见 §4）。

## §0 信号初筛（只记录，不否决）

| # | Source | stars | license（raw 实测） | language/topics | 备注 |
|---|--------|-------|---------------------|-----------------|------|
| 1 | `zjunlp/SkillNet` | 1.4k / 152 forks | **MIT**（raw 全文一致，©2026 ZJUNLP） | Python；ai-agents/ai-skills/knowledge-graph | 216 commits |
| 2 | `oleyyu/OpenClaudeDesktop` | 214 / 19 forks | **MIT**（raw 全文一致，©2026 oleyyu；附 clean-room 声明：未用 Anthropic 原创码、未逆向） | TS/Electron+React；DeepSeek Harness 内核 | 23 commits，新仓 |
| 3 | `strands-agents/box` | 403 / 20 forks | **Apache-2.0**（raw 全文一致） | Rust；sandbox/policy/seatbelt/zero-trust | 9 commits，preview |
| 4 | `eternity4719/HowToLiveBetter` | 63k / 5.3k forks | **内容 CC-BY-4.0 + 代码 MIT**（页面双证 + `LICENSE-CODE` raw=MIT ©2026 eternity4719） | Markdown 书 + skill；765 条 | 444 commits；ROUND9 P2 parked 过 |
| 5 | `elie222/rakazo` | 4.0k / 684 forks | **Apache-2.0**（raw 全文一致，©2026 Rakazo contributors） | TypeScript；monorepo apps/packages/infra | 1245 commits |
| 6 | `leoAnimesh/OpenClean` | 7 / 0 forks | **GPL-3.0**（raw 全文一致，FSF 原文） | Swift/SwiftUI；mac-cleaner | 179 commits；无名小仓，全量人工校正 |
| 7 | `CarterT27/scion` | 59 / 2 forks | **Apache-2.0**（raw 全文一致；`corpus/git` 第三方夹具保留各自声明） | Rust；clean-room SPEC | 194 commits；小仓，SPEC 即证据 |
| 8 | `alphaxiv 2610.vela-user-behavior-supervision`（港理工，20+ 作者） | —（论文，无 stars） | **无 LICENSE（arXiv misc）⇒ 只取设计** | 论文，无代码 | 2026-10-13 提交；数字均为论文自报，未复现 |

## §1 四字段熔炼矩阵（Source | Pattern | NeoTrix 映射 | 判定+消费者）

| Source | Pattern（机制，开码证据） | NeoTrix 映射节点 | 判定（强化/新增/design-only）+ 消费者（R-P79） |
|--------|---------------------------|------------------|-----------------------------------------------|
| SkillNet | skill 全生命周期六操作（search/download/create/evaluate/analyze/route，`SKILL.md` 全文已读）；五维评估 safety/completeness/executability/maintainability/cost_awareness；关系图 `compose_with`（有向）/`similar_to`（无向）+ 场景绑定；Fabric 路由（hybrid search + 图扩展 + agent SDK 在 task Wiki 里比选）；Gym 可执行基准；`skillnet validate` 结构检查与 `--evaluate` 显式分离；"stars 是信号不是证明" | NT-MIND `nt_mind_skill_engine`（`skill_quality.rs:8` 已写 "SkillNet 语义"；`skill_compose.rs` Complement/Handoff/Substitute 已覆盖关系推断） | **强化（已吸收 A5，见 `skill_doc.rs:211-212`/`skill_scan.rs:44`/`tests.rs:1492,1525`）**。本批新增记忆：Gym/Fabric-Wiki/`validate` 分离三条记路线图（§5 R1–R3）。消费者：`SkillQualityScorer`/`SkillComposer`（库内活引用）。MIT ✅ |
| OpenClaudeDesktop | 协议兼容内核（对外 Codex app-server JSON-RPC，对内 DeepSeek Harness，`harness/README.md` 全文已读）；profile 分层组装（后写按 id 覆盖，config 整体替换不深合并）；五权限模式 Manual/AcceptEdits/Plan/Auto/Bypass；extraRoots 提权直放行四条件；线程级内存授权（unsubscribe 保留、delete 丢弃）；子代理审批上浮根线程（childApproval）；`approvalPolicy: never` 拒绝提权、预设应用失败则请求失败（fail-closed）；exit_plan_mode 计划评审 | NT-IO `nt_io_provider`（多 provider/中转切换）+ NT-SHIELD `nt_shield_approval`（`confirmation_gate` default-deny、`human_approval`） | **强化**。fail-closed 提权语义与 NTS-E04 同构，可作门证据引用。消费者：`nt_shield_approval` + `nt_io_provider/gateway`。MIT ✅（+ 上游 clean-room 声明已记录） |
| strands/box | OS 隔离 + Dogwood 默认拒绝三公理（无 permit 即拒；forbid 压 permit；permit 只放宽——budget 必须写 forbid，`policy.md` 全文已读）；跨解释器统一事件历史（Shell/Monty/egress/MCP 共 engine+history，文件读可致后网请求拒绝；`when temporal` + `unless temporal`）；十动作 + MCP 工具动态生成动作；凭证注入（网关持钥/AWS SigV4，agent 不见 secret）；OTLP JSON 决策记录；启动期 inert 规则拒绝（字面量拼写/孤 @id/纯预留动作/写成 permit 的 cap 三态：拒绝/警告/加载） | NT-SHIELD `shield_core/policy`（已有 `test_network_default_deny`）+ `nt_shield_sandbox` + `keyvault` + egress 规则引擎（NTS-E02） | **强化**。差异缺口记路线图（§5 R4–R6：permit/forbid 算子显式分离；budget-as-forbid 启动校验；跨工具统一事件历史）。消费者：`shield_core/policy` + `nt_shield_sandbox_entry`。Apache-2.0 ✅（attribution 要求已满足：出处记此档） |
| HowToLiveBetter | skill `life-decision-guide`（`SKILL.md` 全文已读）：查了再答（先捞条目再答）；指不回去就直说没写（禁补数字/DOI/法条号）；数字照抄不改（HR/RR 原值保留+就地翻）；法条连过程成本一起说（一审 6 个月起/律师费另算）；争议/TODO 标注处理；第 0 步 triage（急症→120/119；自杀念头→12356；进行中法律程序→先指条目+找律师）；四口径不互比；性价比算法以 `index.html`（`COST_W`/`ratio`）为准，禁凭记忆 | 内容域：维持 ROUND9 P2 parked（domain annex，非 core）。机制域：NT-SHIELD verify（NTS-E12 evidence-only handoff：只传 artifact 不传叙述；数字照抄=证据交接）+ NT-MIND `book_to_skill.rs`（已存在） | **内容 parked 不变 + 机制强化**。不批量入库 765 条。消费者：`book_to_skill.rs` + shield verify。许可：内容 CC-BY-4.0（署名可引，不整书抄）；代码 MIT ✅。设计取用 |
| rakazo | 已吸收三处（`nt_effect_key.rs:5` 移植 `approval-effect-key.ts` + 偏离记录；`nt_memory.rs:11` 耐久律；`nt_unify_skills.rs:102,152,158` 沙-重 ×3）。本批新信号：persistent bots（conversations/memory/routines/history）；Team/Private computers；peer bot/subagent 委派；BYO 模型经 Pi；sandbox provider 矩阵（Docker/E2B/Daytona/CreateOS/Box/railway）；`skills-lock.json`；`SETUP_PROMPT.md` agent 辅助安装 | NT-MIND（orchestrate/delegate）+ NT-SHIELD（sandbox）+ NTS-F11 provider 账本 | **强化（已有落点，本批零重复吸收）**。新增记忆：provider 矩阵 + skills-lock 锁定思想记路线图（§5 R7）。消费者：`nt_effect_key`/`nt_memory` + capability registry。Apache-2.0 ✅。附：`nt_unify_skills.rs:102` `elijah222/rakazo` 疑为 `elie222` 笔误（152/158 行为 `elie222-rakazo`），记此档不断言，改名前须开码复核 |
| OpenClean | 可读 YAML rule packs；内置 deny-list（byte 级，Unicode normalization + 大小写感知；symlink 永不跟随，越界即丢）；三档 safety（regenerable 直删 / review+caution 先 quarantine 1–90d 默认 7d）；删除前复检（scan 后变化/被他 app 打开/所属 app 运行中则跳过+log）；**仅两模块可删文件（测试强制）**；管理员删除要求全父目录 root-protected；更新经 `SHA256SUMS` + 同 team 签名；在网请求仅每日版本检查（User-Agent 仅带版本号，可关）。（`docs/how-it-works.md` 全文已读；小仓全量校正，无 keyword 猜） | NT-SHIELD safety/guard + R-DISK 磁盘卫生纪律（`.worktrees/*/target` 占 90%+ 体积） | **强化（design-only 落账，不取码）**。quarantine-默认 + 双模块删除权 + 复检三条件记路线图（§5 R8）。消费者：shield safety（引用，非调用）。**GPL-3.0 ⛔ 只取设计，不取逐字代码**（copyleft 传染；且 Swift 非我方 Rust 栈） |
| scion | server-centric VCS（SPEC.md 已读至 §13，RFC2119 MUST 语言 + 附录 A deferred 显式列）：BLAKE3 内容寻址 + zstd；changeset 存首父 delta + root-tree 指针（delta 唯一由两树决定）；稀疏检出（按 id 取 tree/blob，256 批量）；无锁 landing（rebase + 单行 CAS + jitter 重试）；derived data 框架（eager/lazy，确定性，`ON CONFLICT DO NOTHING`；加类型/升版无需客户端改动）；版本化 `--json`（`schemas/v1`）；redaction 不改写历史（删字节留 id，blocklist 防重引，epoch 传播 bound + daemon 超 `max_staleness` 即 fail-closed 转发） | NT-MEMORY KB（派生索引 eager/lazy；`object_paths` 授权 ≈ 我方 FTS/检索索引）+ NTS-E01 记忆擦洗（redaction）+ NTS-B12（SPEC 先行 ≈ SIM/ADR 先行） | **强化（design-only 落账）**。Redaction-without-rewrite vs NTS-E03 hash 链审计账本的张力记 open question（§5 R9），不强行结论。小仓但 SPEC 即证据，非 keyword 猜。消费者：`nt_memory_kb` + `privacy_guard`（引用）。Apache-2.0 ✅ |
| Vela（论文） | 用户行为作监督：时间线切 visible-past/hidden-future；91 模板 4 题型（28 Objective/22 Open-pred/12 Open/29 Attribution；预测题用观测未来作 ground truth，开放/归因题用 rubric；同一未来事件只进预测或归因其一防泄漏）；难度过滤 `[0.2,0.8]` + best-of-4 trajectory acceptance；75k Vela-Instruct + 9.375k Vela-RFT；自报 Qwen3.6-35B-A3B +11.5 VelaBench / +6.2 user-OOD / +4.0 general / RL-from-Vela +7.7（**未复现**） | NT-MIND `evolution_loop`（经验→任务→轨迹→过滤→训练，与 experience-tree 吸收循环同构）+ NT-MEMORY 检索评估（set-F1/rubric 双评分） | **design-only ledger intake（无代码）**。按 2026-10-12 规则标 **PROSE-ONLY**：引用方法论（时序切分/难度过滤/防泄漏二选一）可以，引用量化声明（11.5/+4.0）须标"论文自报未复现"。**无 LICENSE ⇒ 只取设计**。无消费者，不强接（2026-10-09 教训：无挂载点不强接） |

## §2 许可裁决表（B10.4 记录诚实是唯一硬停）

| Source | 记录值 | 依据（raw/页面） | 取用方式 |
|--------|--------|-----------------|----------|
| SkillNet | MIT | raw 全文 = MIT，©2026 ZJUNLP | 设计+码均可（本批只记录） |
| OpenClaudeDesktop | MIT + clean-room 声明 | raw MIT 全文一致；README 附"未用 Anthropic 原创码、未逆向" | 设计可引；声明原文已转录 |
| strands/box | Apache-2.0 | raw 全文一致 | 设计可引；衍生须保留归属（此档即归属记录） |
| HowToLiveBetter | CC-BY-4.0（内容）+ MIT（代码） | 页面双证 + `LICENSE-CODE` raw MIT | 内容署名引、禁整书抄；skill 机制设计取用 |
| rakazo | Apache-2.0 | raw 全文一致 ©2026 Rakazo contributors | 同 box；既有移植已在 `nt_effect_key.rs:3-8` 写明出处 |
| OpenClean | GPL-3.0 | raw FSF 全文 | **只取设计，不取逐字代码** |
| scion | Apache-2.0（+ corpus 第三方保留各自声明） | raw 全文一致 | 设计可引；夹具若用须保留 `corpus/git` 内声明 |
| Vela | 无 LICENSE（arXiv misc） | abs 页 BibTeX `allsparkteam-vela-2026`，无许可字段 | **只取设计**；数字引用须标未复现 |

## §3 在库查重（按目录形状 + KB 双查，2026-10-12 纪律）

- SkillNet：`skill_quality.rs:8` 自写 "SkillNet 语义" + `skill_doc.rs:211` + `skill_scan.rs:44` + `tests.rs:1492,1525` ⇒ **已吸收**，本批只做强化与缺口对账。
- rakazo：`nt_effect_key.rs`（移植+偏离三条）+ `nt_memory.rs:11` + unify 三行 ⇒ **已吸收**，本批零重复吸收。
- HowToLiveBetter：ROUND9 P2 parked（domain annex）⇒ **内容维持 parked**，机制转强化。
- box/scion/OpenClaudeDesktop/OpenClean/Vela：`grep -rn` 全仓（含 rs/crates）无既有吸收注释 ⇒ **本批首次**，其中 box/scion/OpenClean/OpenClaudeDesktop 判强化（我方有同原语 counterpart），Vela 判 design-only。

## §4 接线裁决（落地/路线图/拒绝三选一，Cycle 1201）

**本批 8 源：0 本会话接线，8 落账（3 强化记录 + 4 强化+路线图 + 1 design-only）。**
理由：① 3 源已有活落点，重复接线制造零读点（2026-10-09：瓶颈是无消费者不是缺机制）；② 5 新源的差异点属 Tier 4/5（需设计讨论：permit/forbid 算子、跨工具事件历史、redaction vs 审计链张力、quarantine 默认），不宜在熔炼会话顺手写码；③ Vela 无代码。符合 B10.2（无活调用点进演化账本不丢弃）与 B10.3（门定落点不定是否）。

## §5 路线图（按 Tier 排，全部 open，不在本会话实现）

- R1（Tier 2）：`skillnet validate`-式结构检查与 `--evaluate` 显式分离 → `nt_mind_skill_engine::skill_scan`（`skill_scan.rs:44` 已有安全门，可加结构门）。
- R2（Tier 3）：SkillNet-Fabric task-Wiki 路由（hybrid 检索 + 图扩展 + SDK 比选）→ `skill_retrieval.rs` + `skill_compose.rs`。
- R3（Tier 3）：SkillNet-Gym 可执行生命周期基准（构造/检索/组合三任务）→ `skill_quality.rs` 门链。
- R4（Tier 4）：permit/forbid 双算子 + budget-as-forbid 启动校验（box `policy.md` §troubleshooting 全套拒载语义）→ `shield_core/policy.rs`（已有 `test_network_default_deny`，缺算子层）。
- R5（Tier 4）：跨工具统一事件历史 + `unless temporal`（文件读→后网请求拒绝；test-before-commit）→ shield policy engine。
- R6（Tier 2）：box 决策记录 OTLP JSON（`<box_dir>/private/telemetry/records.jsonl`）→ 我方 audit ledger（NTS-E03）决策记录格式参考。
- R7（Tier 2）：`skills-lock.json` 依赖锁定思想 → NTS-F11 provider 账本（endpoint+version+eval+expiry）。
- R8（Tier 3）：quarantine-默认删除（review/caution 先隔离 7d）+ 双模块删除权（测试强制）+ 删除前复检三条件 → shield safety + R-DISK 门。
- R9（Open question）：scion redaction-without-rewrite vs NTS-E03 hash 链：删字节留 id 的 blocklist 语义能否用于审计账本的合法擦除（GDPR 类）而不破链？需单独 SIM，不在此下结论。

## §6 方法论沉淀（回写 external-absorption SKILL 候选）

- L1：小仓（OpenClean 7★/scion 59★）全量人工校正零误映射——batch3 "68% 误映射"纪律的又一次正例；且 SPEC/设计文档完整的仓，★数与证据质量无关。
- L2：许可主路径 raw 全 8 源一次取齐（含 GPL 全文），0 条 UNVERIFIED——B10.4 正典路径复用的正例。
- L3：在库查重必须含代码注释 grep（SkillNet 的 "SkillNet 语义"只存在注释里，KB/文件名查不到）——"按目录形状去重"纪律的代码注释版。
- L4：unify 表笔误候选（`elijah222` vs `elie222`）只记录不断言——R-GRAN 下"先验证读取路径"的实例。

## §7 取证清单（复跑命令）

```sh
# 许可（B10 正典路径，8 源）
for r in zjunlp/SkillNet oleyyu/OpenClaudeDesktop strands-agents/box eternity4719/HowToLiveBetter/LICENSE-CODE elie222/rakazo leoAnimesh/OpenClean CarterT27/scion; do curl -fsSL "https://raw.githubusercontent.com/$r/main/LICENSE${r%%LICENSE-CODE*}"; done
# 在库查重
grep -rn "SkillNet" neotrix-core/src --include="*.rs" | head
grep -rn "rakazo\|HowToLiveBetter\|OpenClean\|scion\|Vela" neotrix-core/src crates --include="*.rs" | head
grep -n -i "skillnet\|rakazo\|howtolivebetter" docs/architecture/ABSORPTION-ROUND9.md | head
```

*落账：2026-10-15（UTC）。门：只改非 `.rs`（本档 .md），`nt_lock_audit` 沿用旧值；`cargo` 未跑（无 .rs 改动）。*


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
