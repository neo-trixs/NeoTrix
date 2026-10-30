# 吸收待落地裁决与清理 — 2026-10-20

> **目的**：把「待吸收任务」从**散在 169 份吸收档里的隐式状态**，收成一份**可核对的裁决表**。
> **口径**（指针守恒）：只存判据 + 指针，不复制正文；每条裁决必须能被人按指针复跑复核。
> **范围**：本仓吸收面（`docs/architecture/absorption/**`、`.neotrix/absorption-*.json`、
> `docs/architecture/absorption-sources/**`、`TODO.yml`、`.neotrix/{task-index,capability-blocking,unwired-spec-nondebt}`）。
> **判据规范**：`docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（URL-only 熔炼；B10.2「化为已有」；
> B10.4「记录真伪是唯一硬停」）。

## §0 本批实况（2026-10-20 现查）

| 登记面 | 实况 | 本轮动作 |
|---|---|---|
| `repos.csv` | 1940 数据行；状态以 boards tag 承载（`#wired` 3 · `#analyzed` 51 · `#absorbed`(纯) 2 · `#design-only` 14 …），**无 status 列** | 只读（无 WIP） |
| `docs/architecture/absorption/*.md` | **169 份** | 只读取材 |
| `TODO.yml` | 13 条现行；唯一吸收票 `rea-headless-ghidra-adapter`（pending/low，条件启动） | 只读（无 WIP） |
| `.neotrix/absorption-audited.json` | 「真读过」台账：本会话 3 → **6 条**（见 §1-A6） | **已改**（本会话） |
| `.neotrix/task-index.json` | 96 条工具索引 | 只读 |
| `.neotrix/{capability-blocking.json,unwired-spec-nondebt.tsv}` | 条件账本（4 条 trade 阻塞 / 20 行非欠债） | 只读（**不开第三登记处**） |

## §1 本批已执行（5 件，含文件级锚点）

| # | 项 | 落点（可核对） | 判据 |
|---|---|---|---|
| A1 | **injection-guard 补登记**（AI-AGENT-SKILLS 吸收的延迟项；其阻塞条件「`index.json` 含他窗 WIP」已解除） | `plugins/skills/index.json`：`categories.shield.skills.injection-guard` + `skill_index["shield/injection-guard"]`（照 `bola-check` 形态） | 实跑 `bash plugins/scripts/check-skill-gate.sh` → `0 index-path missing`；三条 shield 路径全部存在 |
| A2 | **skill 审计门接 CI**（CF security-audit 吸收的「未接线」项） | `.github/workflows/ci.yml` → `jobs.security-wiring` 加一步 `python3 plugins/skills/security-audit/scripts/audit_gate.py --selftest` | 门自证 **5/5**（good 绿 + severity/ledger/NT-1/NT-2 四条判据各自可红）；`nt_ci_wiring.py` **PASS** |
| A4 | **双轴 code-review 技能**（mattpocock/skills 缺口：Standards/Spec 分代理**互盲**） | 新建 `plugins/skills/architecture-auditor/code-review-dual-axis/SKILL.md` + `index.json` 双处登记（含 `exclusions`/`output_contract`/`license`，比既有 55 条 backlog 更全） | 死/活判据（Dead = 单代理一份报告自称两视角、无 `file:line`+证据、冲突被静默消解）；`check-skill-gate.sh` → `0 index-path missing` |
| A5 | **design-audit D11 critic 环**（anatomy 吸收的缺口：渲染件必须被作者逐张读） | `plugins/skills/design/design-audit/SKILL.md` D11 段 + Audit Workflow 第 2 步（Render & read） | 与本会话「真窗 ≠ mock」纪律同源（指针 `plugins/skills/dev-tools/real-window-probe/SKILL.md`） |
| A6 | **吸收台账登记三条**（本会话吸收的真读过 + 落地） | `.neotrix/absorption-audited.json`：`PC2005-cloud/dsh-pet` / `thesysdev/open-intelligent-ui` / `amontlabs/lcu` | 实跑 `nt_absorption_audit.py` → **PASS**（台账 10 · 真读过并落地 **6** · 商用禁项 2 单列 · license 与 API 缓存一致 5） |
| A7 | **未接线规约棘轮**（相邻门，确认本批未新增欠债） | —— | 实跑 `check_unwired_spec_ratchet.py` → **190 / 基线 191**（已收紧 1），exit 0 |

## §2 建议弃用（降级留痕，**不建文件、不建门**）

> 判据统一：**消费方为 0 或前置条件不满足**（ADR-RUST-PYTHON-SEAM 的「新增 bin 须 ≥2 生产调用方」）。

| # | 项 | 出处 | 弃用理由 | 回访触发 |
|---|---|---|---|---|
| B1 | `nt_shortcut_debt.py` 收割器 | `ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md`（BATCH-20 §2.1） | 全仓 `shortcut:` 仅 10 文件 20 处（生产区 3 处）⇒ grep 可代；文件不存在 | ≥15 处或生产注释 ≥5 处 |
| B2 | ui-ux-pro-max 数据目录（styles.csv/规则表/BM25） | 同上 §2.1（`nt_design_bm25.rs` 实测不存在） | 机器可检索目录消费方 = 0；现全为文本判据 | design 技能需要数据源时 |
| B3 | diagram-design 四旋钮 / geometry 门 | 同上（geometry 门实测不存在） | 本仓无导入重绘管线对应物 | 出现导入→重绘需求时 |
| B4 | design examples/+evals「示例即评估」 | 同上 §2.1（仅 ui-direction 1 例单测） | 既有技能 tests 机制可承载 | design 技能出现回归需求时 |
| B5 | CF 余项：`run_status` / companion 一行索引 | `ABSORPTION-CF-SECURITY-AUDIT-2026-10-19.md` §3 | 语义已被吸收账本状态近似；companion 前置（≥2 生产调用方）不满足 | server 具备 resources 能力 / 出现第二个消费方 |
| B6 | TASKLIST B1/B3（`nt_agent_eval` / `nt_reexplore`） | `ABSORPTION-TASKLIST-2026-10-08.md`；`ADR-longterm-evolution-2026-10-09.md` | 两节点已 deprecated；`benches/agent_eval.rs` 不存在（doc-drift 死引用）；`nt_reexplore` 全仓 0 命中 | 收尾：清 doc-drift 死引用（属既有面，不新开） |
| B7 | TRAILOFBITS/RUSTRAK/BEEFTV 族 + GITHUB-SKILL-FORGE 增量项 | `ABSORPTION-TRAILOFBITS-SKILLS-2026-10-15.md`；`ABSORPTION-GITHUB-SKILL-FORGE-2026-10-07.md` | 批记录自述「无增量项 / 5 条全强化、新增 0」⇒ 无待办可清 | 上游出现新机制时重评 |
| B8 | open-intelligent-ui「不做清单」（O3 交互态 / Gateway / Autofix / gallery） | `ABSORPTION-OPEN-INTELLIGENT-UI-2026-10-19.md` §5–§6（本会话档） | 作者自列不做（云绑定破 fail-closed；渲染器自持已满足） | 需求出现且能保持离线 fail-closed 时 |

## §3 保留（条件账本，**登记处不变**）

⛔ **不新建第三个登记处**：能机器读的进 `.neotrix/unwired-spec-nondebt.tsv` 或
`.neotrix/capability-blocking.json`；条件型票据进 `TODO.yml`。下轮普查**先读这三面**，不重扫 169 份档。

- C1 `rea-headless-ghidra-adapter`（`TODO.yml`）— pending/low，触发=REA 需反编译级能力。
- C2 **p1-hooksnap 已合入** — `68e4b79e8`（特性）+ `8fc739e67`（审查 F1–F5 返修）+ `c6f843edf`（接线级双锁，变异两红）；`nt_hook_exec` 38 tests 绿。原「等他窗回执」已由本窗接手完成（origin 已推）。
- C3 **p2a-symregex 已合入** — `880cd4a06`（词法状态机 + OnceLock）；验收补齐：`c6f843edf` harness（`--ignored`；2,900 文件 / **76,300** 符号；三实锤 110/50/74 = AST 参考值，旧正则 2/8/0）。分支旧 tip `c4ef90c8e` 仅作历史记录。
- C4–C5 TASKLIST B2（L1 loop checkpoint）/ B4-I2 — 结构性待做，随所在层改造同批。
- C6 mcp `resources` 面扩口 — 触发=server 具备 resources 能力。
- C7 `capability-blocking.json` 4 条 trade — 触发=对应 trade 需求。
- C8 `absorption-audited.json` 未落地入口 — 其中 injection-guard 已转 A1 执行；其余按各自条件。
- C9 `verify_update` — 零生产调用，前置=更新器安装面落地。
- C10 JAILBREAK §5A/B · §6 · §10.5 — 条件项（档已随 `f35094fe0` 入库）。
- C11 open-intelligent-ui apply_patch 路线图 — 本会话未执行（Plan B 已落地渲染教学段 + 漂移门）；触发=需要模型改页时。
- C12 VALUE-TASKS §5 回访点（T1–T7 已全闭环）。
- C13 DSH-PET 库级未消费面（多屏/互撞）— 触发=PET 类 UI 需求。
- C14 LCU #6 ledger-intake — 条件项。
- C15 decision-provenance 重评 — 触发=T1/T2/T3 任一命中。
- C16 motion 后续 top-3 注入（break-ui→D7 / animation-performance→D10 / emil-design-eng→design-core Step 4）— 需另开窗口。
- C17 openui-f9 余项组（bench-name-drift / blueprint-animation / vieval / prime-agent）— 各自前置（1 周观察 / 商用授权 / 无 LICENSE / 归属核查）。
- C18 OSAURUS 对照余项（主接线已落地 `nt_provider.rs`）— 未核实项：neobot skills 面对照；fork 数/版本**未取**（不编造）。
- C19 anthropics/skills 打包合规 + marketplace — 前置=许可核实（**主路径 raw**，⛔ 不走匿名 API）。
- C20 mattpocock 辅助缺口（grill GLOSSARY+ADR 内联 / domain-modeling 2 对齐工具）— 非阻塞。
- C21 历史 26 项（AGENT-ARCH 14 + ARCH2 12）— ⛔ **未逐条对账 ⇒ 不得整体判完成/未完成**。
- C22 BinaryAnalyzer 小副本 `nt_shield_audit` — 头注自认零生产消费者、删需 ADR（大实现有消费者：`nt_reabin.rs` / `nt_neocode.rs`）。⚠️ 勿与大实现混谈。

## §4 复核后关闭（**防重复接线**）

| 项 | 判据 | 处置 |
|---|---|---|
| decay/retention 维护 | `nt_kb_maintenance/mod.rs`（`compute_retention`）+ `entry/daemon.rs`（`run_maintenance`，E2E `3b55a3cd7`） | **已化为已有** ⇒ 关闭，勿再接线 |
| karpathy-skills 多解释并列 | R-AMB-1/2 已立（`RUST-STANDARDS.md §17.12`） | 关闭（零新增动作） |
| ponytail Ladder T9 | 2026-10-13 九源批已接线 | 关闭 |
| diagram-design D11 | 本会话再强化（critic 环，见 §1-A5） | 已接线，余项见 B3 |

> 依据「报 PASS 比报东西更危险」的反面：**重复接线比漏接线更难发现** —— 关闭标记是为了让下一个人不去重造。

## §5 未核实 / 诚实边界

- 169 份吸收档**未逐份读**（本轮取证约 20 份）；B7/B8 沿用同日记录，未复读全文。
- 历史 26 项未逐条对账（见 C21）。
- `repos.csv` 1940 行为**聚合计数**（`#absorbed` 计数含 `#absorbed-partial` 子串重叠，纯值 2）⇒ 未逐行审计。
- `capability_registry.json`（+216 行）为**他窗 WIP**，未审计。
- `.worktrees/ui-rel2`（detached `8921176fc`）本轮未查（探针载体）。


## 证据

- 落点：docs/standards/NEOTRIX-STD-1.0.md:1
- 落点：.neotrix/absorption-audited.json:1
- 落点：.neotrix/task-index.json:1
- 落点：plugins/skills/index.json:1
- 落点：plugins/scripts/check-skill-gate.sh:1
- 落点：.github/workflows/ci.yml:1
- 参考 https://github.com/neo-trixs/NeoTrix
