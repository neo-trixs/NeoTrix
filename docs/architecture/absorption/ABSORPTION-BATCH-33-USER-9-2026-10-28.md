# 吸收批次 33（2026-10-28）：用户 9 仓（第二批）

> 方法：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式。
> 零克隆；GitHub API 取 stars/language/license/pushed_at；README 走
> `raw.githubusercontent.com`；许可有歧义者逐个实读 `LICENSE`（B10.4）。
> 本批不抄任何上游代码；判定单位是「机制 → 我方已有节点 → 真实增量」。
>
> **结论先行**：9 仓里 2 仓给出我方尚未覆盖的机制（AiSOC、spec-kit），
> 1 仓是已有机制的复核（codeg），5 仓是设计对照，1 仓不适用。
> 与批次 32 的 13 条机制相比，本批只补**两个短口**（审批暂停没有持久化、
> 技能解析没有来源清单）和**一条元门**（门必须自证会失败），不再开新能力面。

---

## 0. 信号表（9 仓）

只记录，不否决。stars 取 2026-10-28 API 实测；`pushed` 为最近推送日期。

| # | 仓库 | stars | 语言 | 许可（实读） | 判定 |
|---|---|---:|---|---|---|
| 1 | `nykooi1/vibe-wise` | 3995 | Python | MIT | 对照 |
| 2 | `beenuar/AiSOC` | 4433 | Python | MIT | 深吸收 |
| 3 | `sandbox-quantum/switch` | 1823 | Python | Apache-2.0 **+ Commons Clause**（NOASSERTION，实读 LICENSE） | 对照（禁售取码） |
| 4 | `spacering-net/codeg` | 4156 | Rust | Apache-2.0 | 强化 |
| 5 | `SubmitGame/awesome-decomp-games` | 2630 | Python | CC0-1.0（榜单数据） | 不适用 |
| 6 | `anthropics/prompt-eng-interactive-tutorial` | 38869 | Jupyter | **无 LICENSE**（`/LICENSE` 404） | 对照（只取思想） |
| 7 | `asorn/qingicon-open` | 14 | - | Apache-2.0 | 对照（资产源） |
| 8 | `scaleapi/agentenv-framework` | 383 | Python | Apache-2.0 | 对照 |
| 9 | `github/spec-kit` | 143362 | Python | MIT | 深吸收 |

判定口径与批次 32 相同：

- **深吸收** = 提供我方没有的机制，且能落到既有节点。
- **强化** = 机制我方已有，只做确认或小补，不新增代码。
- **对照** = 无可落点，或受许可/栈/场景限制，登记触发条件。
- **不适用** = 与本仓问题域无交集。

---

## 1. 许可裁决（逐条实读）

可自由取机制与代码（仍需保留许可与 NOTICE）：MIT / Apache-2.0 / CC0-1.0。

| 仓库 | 许可事实 | 裁决 |
|---|---|---|
| `sandbox-quantum/switch` | Apache-2.0，但附加 **Commons Clause v1.0（已修改：同样约束衍生物）**：不得销售软件或其衍生物，含托管/咨询服务 | **只取机制，不抄码**；不引入依赖；涉及商业化前须重新评估 |
| `anthropics/prompt-eng-interactive-tutorial` | `/LICENSE` 404，API 返回 `license: null` | **只取思想，不复制任何文本/练习/提示词**；不登记为技能来源 |
| `beenuar/AiSOC` | MIT（API 与 README 一致） | 可取机制；若复制代码须保留版权与许可 |
| `spacering-net/codeg` | Apache-2.0 | 可取机制；本批不抄码 |
| `SubmitGame/awesome-decomp-games` | CC0-1.0（榜单本身） | 榜单数据可用；被列游戏各有自己的许可，与本仓无关 |
| 其余 | MIT / Apache-2.0 | 同上 |

`AiSOC` README 自述含 87 个连接器与 7015 条规则库；本批**只取四个机制**，
不引数据、不引检测规则（其规则库另有上游 Sigma 许可链，未在本批核实）。

---

## 2. 深吸收：机制 → 已有节点 → 真实增量

「真实增量」列只写我方**现在没有**的那一段。

| # | 来源 | 机制 | 我方已有节点 | 真实增量 | 任务 |
|---|---|---|---|---|---|
| M1 | `beenuar/AiSOC` | 审批是**持久暂停**：run 挂起到存储，重启后仍在，批准后恢复，过期带记录结局 | `neotrix-core/src/l6_meta/nt_approval.rs:272`（`ApprovalEngine`）、`:628`（`expire_stale`）、`crates/neotrix-types/src/core/nt_core_approval.rs:209`（`PendingAction`） | **pending 只在内存**：该文件明写「本轮只做进程内审计（明确不做持久化）」；重启后旧 id 永久失配（`:434` 注释已承认）。缺「暂停-恢复-过期」与记录结局 | R33-A1 |
| M2 | `github/spec-kit` | artifact inventory：每条命令/模板/脚本给出**完整合成栈**（layer / sourceId / strategy / active / hidden / sourcePath），并支持逐层覆盖 | `neotrix-core/src/skill_loader.rs:93`（`ResolvedSkill`）、`:543`（`resolve_from_index`）、`plugins/skills/index.json` | **不记录「哪一层赢」**：`skill_dirs` 里第一个存在的路径直接胜出，被谁覆盖、是否隐藏都不可见；无 JSON 清单。2026-09-28 实测 45/58 解析失败，说明这条面脆弱 | R33-B1 |
| M3 | `beenuar/AiSOC` | 「可执行是挣来的」：规则只有被真实形状事件回放并**观察到触发**才进可执行集；`--prove-gate` 摘掉上游后要求整组规则**全部沉默**；只降不升的棘轮 | `plugins/scripts/gate-registry.tsv:1`、`plugins/scripts/ops/nt_gate_coverage.py:146`（`selftest`）、`.github/workflows/` | **规则只在 AGENTS**：本仓要求「新门必须先证明自己会失败」，但没有任何判定强制每条门带红夹具；`nt_gate_coverage.py` 只判 CI 接线与豁免 | R33-G1 |

> `AiSOC` 的第三组机制（签名证据包、逐条引用账本、refuse-rather-than-approximate）
> 经复核归**强化**：本仓已有 Ed25519 身份签名（`crates/neotrix-neobot/src/nt_identity.rs:68`）、
> 证据账本 canonical digest（`neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs:865`）与 fail-closed 聚合，
> 缺的只是「一条命令导出字节一致包」，不足以单列任务。

---

## 3. 强化：已有机制复核（不新增代码）

| 来源 | 我方节点（file:line） | 复核结论 |
|---|---|---|
| `spacering-net/codeg` | `crates/nt-neocode-rules/src/nt_neocode_source.rs:296`（`turns_from_jsonl`）、`crates/nt-neocode-rules/src/nt_neocode_migrate.rs:200`（`decide`）、`crates/nt-neocode-rules/src/nt_neocode_import_map.rs:38`（映射表纪律） | 上游「sessions that travel」= 导入/搜索/恢复其他 agent 的本地会话。本仓 2026-10-12 已从 `ccch1mneyyy/dsh-TUI` 吸收同一机制（只读源、callId 关联、确定性幂等、dry-run），本批不重做。<br>仍缺的两条登记为触发条件：① 导入后**交给另一个 agent 续跑**（现只导入本仓 store）；② 待办队列**在独立 worktree 里无人值守执行**（现有 routine 只有 `due_routines` 与账本，无 worktree 隔离）。 |
| `beenuar/AiSOC` | `crates/neotrix-neobot/src/nt_identity.rs:68`（`sign`）、`neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs:865`（`ledger_digest`） | 签名与摘要两件原语已有；不新增。 |
| `asorn/qingicon-open` | `crates/nt-design-tokens/`、`plugins/skills/design/design-core/SKILL.md` | 统一网格/视觉重量的思路与设计 token 同域，但本仓没有图标资产集；作为**外部资产源**登记，不 vendor。<br>两条可抄的规则：**abstract 兜底类目**（具体图标不匹配时用抽象图标占位）与**光学校正**（缩放后笔画视觉重量一致）。触发条件 = 需要补齐图标集时，按 Apache-2.0 引入并保留 NOTICE。 |

---

## 4. 对照与不适用（登记触发条件）

| 来源 | 机制摘要 | 为什么不落 | 触发条件 |
|---|---|---|---|
| `sandbox-quantum/switch` | 频道即房间：人 + 多 agent 共享上下文，按房间隔离，任意 agent/模型接入；角色/工具绑定；成本报告 | 许可为 Apache-2.0 + Commons Clause（禁售，含衍生物）；本仓 `crates/neotrix-neobot/src/nt_channel_serve.rs:137`（`route_bot`）/:192（`run_once`）是「每频道一个 bot」的轮询面，没有多人多 agent 同房模型 | 出现「多人 + 多 agent 同房协作」的真实需求，且许可问题已解决 |
| `scaleapi/agentenv-framework` | 环境即版本化镜像 + 网关 + 每个任务一个 verifier 分数；协议版本写进 URI；插件扩展点 | 需要 Docker 与容器镜像仓库；本仓 eval 是 LLM 判分（`neotrix-core/src/l6_meta/healing/nt_mind_eval_harness/nt_harness.rs:24`），无环境级任务 | harness 需要「环境级任务 + 可复现 verifier 分数」时；先评估镜像体积与 CI 成本 |
| `nykooi1/vibe-wise` | 三类检查点（Build / Design / Implementation），**确认设计不等于授权实现**；学习笔记跨会话恢复 | 交互教学模式，与核心 harness 不同域；本仓审批是逐动作（`neotrix-core/src/l6_meta/nt_approval.rs:272`），没有分层授权语义 | 需要「教学模式」或「分层授权（设计/实现分开授权）」时 |
| `anthropics/prompt-eng-interactive-tutorial` | 9 章提示工程课程：结构、角色、数据与指令分离、逐步推理、示例、避免幻觉 | 无 LICENSE，只能取思想；其中「数据与指令分离」已在本仓输入校验/提示模板纪律中 | 不主动触发；作为教学材料引用时须自行撰写，不复制原文 |
| `SubmitGame/awesome-decomp-games` | 反编译/重编译游戏榜单 | 与本仓问题域无交集；NX2Apple 已判不适用 | 无 |
| `asorn/qingicon-open` | 3900+ 图标、统网格、线/填充、双语关键词检索、abstract 兜底、光学校正 | 无现成消费面；资产体积大 | 设计层需要图标资产时（见 §3） |

---

## 5. 路线摘要（任务详见 `CORE-EVOLUTION-ROUTE-2026-10-28.md` §9）

| 任务 | 主题 | 来源 | 波次 |
|---|---|---|---|
| `R33-A1` | 审批暂停持久化（suspend / resume / expire 记录） | AiSOC | W2 |
| `R33-B1` | 技能/命令来源清单（artifact provenance + 覆盖优先级） | spec-kit | W2 |
| `R33-G1` | 门自证元门（negative control + 棘轮） | AiSOC + 本仓既有规则 | W3 |

三条都不改批次 32 的 W0/W1 排期：先让 goal 状态机与技能生命周期落地，
再补持久化与来源面，最后才把「门必须能失败」变成机检。

---

## 6. 证据/引文

每条含「外部来源 URL + 许可 + 我方落点 file:line」。落点文件均已存在。

1. https://github.com/beenuar/AiSOC — MIT — 审批是持久暂停（suspend to Postgres / survives restart / resumes / expires with recorded outcome）→ 落点 `neotrix-core/src/l6_meta/nt_approval.rs:272`（`ApprovalEngine`）与 `:628`（`expire_stale`）。
2. https://github.com/beenuar/AiSOC — MIT — 审批暂停需要跨进程表示，而 `PendingAction.created_at` 是 `Instant` → 落点 `crates/neotrix-types/src/core/nt_core_approval.rs:209`（`PendingAction`）。
3. https://github.com/beenuar/AiSOC — MIT — 「executable is earned, not declared」：回放真实事件并观察到触发才算可执行 → 落点 `plugins/scripts/gate-registry.tsv:1`（门登记表）。
4. https://github.com/beenuar/AiSOC — MIT — `--prove-gate` 摘掉上游后要求整组规则沉默 → 落点 `plugins/scripts/ops/nt_gate_coverage.py:146`（`selftest`）。
5. https://github.com/github/spec-kit — MIT — artifact inventory 的 `stack` 字段（layer / sourceId / strategy / active / hidden / sourcePath）→ 落点 `neotrix-core/src/skill_loader.rs:93`（`ResolvedSkill`）。
6. https://github.com/github/spec-kit — MIT — 多层覆盖与优先级（preset / extension / project-local override）→ 落点 `neotrix-core/src/skill_loader.rs:543`（`resolve_from_index`）。
7. https://github.com/github/spec-kit — MIT — 只读内省面要求 `--json`，文本渲染延后，JSON 形状即契约 → 落点 `neotrix-core/src/skill_loader.rs`（解析面）与 `plugins/skills/index.json`。
8. https://github.com/spacering-net/codeg — Apache-2.0 — 会话可跨 agent 导入/搜索/恢复，并可交给另一个 agent 续跑 → 落点 `crates/nt-neocode-rules/src/nt_neocode_source.rs:296`（`turns_from_jsonl`）。
9. https://github.com/spacering-net/codeg — Apache-2.0 — 待办队列在独立 worktree 无人值守执行 → 落点 `crates/neotrix-neobot/src/nt_store/nt_store_routines.rs:109`（`due_routines`）。
10. https://github.com/spacering-net/codeg — Apache-2.0 — 幂等导入映射（重导不堆重复）→ 落点 `crates/nt-neocode-rules/src/nt_neocode_import_map.rs:38`（映射表）。
11. https://github.com/sandbox-quantum/switch — Apache-2.0 + Commons Clause — 频道即房间，多 agent 共享上下文并按房间隔离 → 落点 `crates/neotrix-neobot/src/nt_channel_serve.rs:137`（`route_bot`）。
12. https://github.com/sandbox-quantum/switch — Commons Clause（已修改，含衍生物）— 不得销售 → 落点 `plugins/scripts/check-license.sh`（许可门口径）。
13. https://github.com/scaleapi/agentenv-framework — Apache-2.0 — 环境版本化镜像 + 每任务 verifier 分数作 reward → 落点 `neotrix-core/src/l6_meta/healing/nt_mind_eval_harness/nt_harness.rs:24`（`EvalHarness`）。
14. https://github.com/scaleapi/agentenv-framework — Apache-2.0 — 协议版本写进 URI，能力按版本协商 → 落点 `.neotrix/capability_registry.json`（能力登记）。
15. https://github.com/nykooi1/vibe-wise — MIT — 三类检查点，确认设计不等于授权实现 → 落点 `neotrix-core/src/l6_meta/nt_approval.rs:272`（逐动作审批）。
16. https://github.com/anthropics/prompt-eng-interactive-tutorial — **无 LICENSE**（只取思想）— 数据与指令分离、逐步推理、避免幻觉 → 落点 `neotrix-core/src/l3_embodiment/nt_shield/guard/agent_guardrails/input_validator.rs`（输入校验）。
17. https://github.com/asorn/qingicon-open — Apache-2.0 — 统一网格、光学校正、abstract 兜底类目 → 落点 `crates/nt-design-tokens/`（设计 token）与 `plugins/skills/design/design-core/SKILL.md`。
18. https://github.com/SubmitGame/awesome-decomp-games — CC0-1.0（榜单）— 反编译游戏索引 → 落点：无（不适用）。
19. https://github.com/beenuar/AiSOC — MIT — 签名证据包 + 逐条引用 + uncited 标注 → 落点 `crates/neotrix-neobot/src/nt_identity.rs:68`（`sign`）与 `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs:865`（`ledger_digest`）。

---

## 7. 本批边界（记录不撒谎）

- 零克隆、零上游代码复制；本批交付物是**台账 + 路线增量**，不是生产接线。
- 未修改 `TODO.yml`：该文件当前含他窗未提交的蜕皮改动，按共享工作树纪律不叠加；
  路线 §9 附任务种子，待该蜕皮提交后并入。
- 未新增门；`R33-G1` 若落门，必须先配 `--selftest` 死/活双夹具（这正是它要机检的规则）。
- 未重开已裁项：blaze、ACP 通知面、媒体生产链、Go 桌面栈。
- 深吸收预算：本批 2 个深吸收源收敛为 3 条机制；同期落地 0 条，全部进波次队列。
- 未核实 `AiSOC` 规则库的上游许可链（Sigma 等）；本批不引其规则数据。
