# 交接：全域审计与统一修复迭代进化方案（2026-10-22）

> 本窗定位：把散在 9 个来源里的待办/缺陷/路线/判据读数，收成**一个可复跑的读数面** ＋
> **三阶段修复次序** ＋ **每轮固定的进化回路**。
> 承接本窗前一段（neobot/neocode 对标批次，见
> `docs/sessions/2026-10/handoff-neobot-neocode-gap-2026-10-22.md`）。
>
> **数字出处**：本件所有读数来自**主工作树（脏树，含他窗未提交 WIP）** ⇒
> 属「主工作树参考数字」，**不是干净检出读数**；权威绿证据看 CI。

---

## 1. 一句话

全域审计 ⇒ 归纳出**六类会自己再生的结构性缺陷** ⇒ 定了**修裁判 → 修机制 → 清存量**的三阶段次序
⇒ 落了**一条命令的读数面**（`plugins/scripts/ops/nt_domain_readout.py`）与**统一清单的源集合扩展**（路线/审计文档进分诊队列）。

## 2. 方案正典

`docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md`（本窗新增）

结构：§0 口径铁律 · §1 全域读数（6 张表）· §2 六类结构性缺陷（A 裁判不可失败 /
B 导出无消费者 / C 产物与源漂移 / D 判据覆盖不足 / E 配置死面 / F 队列碎片化）·
§3 三阶段修复次序（每阶段带可机判的出口判据）· §4 进化回路（五步 + 每轮必附三样东西）·
§5 统一任务面 · §6 本窗落地实例 · §7 落账 · §8 复跑清单 · §9 边界与不承诺。

## 3. 改动清单（已提交 `e09cb0d53`）

| 文件 | 改动 | 关键点 |
|---|---|---|
| `plugins/scripts/ops/nt_topology.py` | ① 写死的文档指针改回真路径；② 写出前**指针自检**（有死链 ⇒ 拒绝落盘，fail-closed）；③ `--selftest` 增死/活两态；④ 入口改 `raise SystemExit(main())` | 见 §4 变异证据 |
| `docs/architecture/misc/misc/CODE-TOPOLOGY.md` | 按修好的生成器重建（此前是过期快照 + 含死链） | 生成物 |
| `plugins/scripts/ops/nt_unified_tasks.py` | 源集合扩展：新增**路线/审计文档层**（`docs/architecture/misc/roadmap` 与 `.../audit` 的待办类小节），口径与交接件层一致；新增 4 条自证夹具 | 只出候选，不自动晋升 |
| `docs/sessions/2026-10/unified-tasks.yml` · `docs/sessions/2026-10/UNIFIED-TASK-LIST.md` | 重建（此前**产物与源不一致 ⇒ 门红**） | 生成物 |
| `plugins/scripts/ops/nt_domain_readout.py`（新） | **一条命令复跑全域读数**；不自立判据，只汇总仓内既有工具；产物带 `meta.tree` 口径标记；`--selftest` 证明「有红 ⇒ 整体红 / 全绿 ⇒ 整体绿」 | 读数面 |
| `docs/sessions/2026-10/domain-readout.json`（新） | 读数产物 | 生成物 |
| `docs/sessions/2026-10/arch-audit.json` · `docs/sessions/2026-10/ARCH-AUDIT.md` | 架构审计器产物刷新 | 生成物 |
| `TODO.yml` | 新增 7 条落账（152 → 159） | 见 §5 |
| `docs/sessions/2026-10/handoff-neobot-neocode-gap-2026-10-22.md`（+ `.attest`） | 被反射门 R5 判红 ⇒ 自查补标「主工作树参考数字」⇒ 重盖章 | 见 §4 |

## 4. 证据（复跑 + 变异）

### 4.1 复跑（主工作树参考数字）

```sh
python3 plugins/scripts/ops/nt_domain_readout.py        # 裁决 FAIL（门 2 红 / 读数 0 红）rc=1
python3 plugins/scripts/ops/nt_domain_readout.py --selftest   # selftest ok（3 态）
python3 plugins/scripts/ops/nt_topology.py --selftest    # L1/L2/L3 三段 ok
python3 plugins/scripts/ops/nt_topology.py               # rc=0，产物 0 死链
python3 plugins/scripts/ops/nt_unified_tasks.py --selftest     # 6 类判据 + 4 条新夹具全绿
python3 plugins/scripts/ops/nt_unified_tasks.py --check  # rc=0（台账 159 / 并集 189 / 分诊 1084）
python3 plugins/scripts/ops/nt_molt.py --check           # rc=0（159 条在账）
python3 plugins/scripts/ops/nt_doc_pointer_gate.py --strict  # hard=0
bash plugins/scripts/check-tool-entrypoints.sh           # rc=0
```

读数表（节选，完整见 `docs/sessions/2026-10/domain-readout.json`）：

| 读数 | 裁决 |
|---|---|
| 架构审计 12 道门 | PASS 10 / FAIL 2（装饰符号、CI 腿登记） |
| 反射门 8 条机器判据 | PASS 5 / FAIL 3（R1 / R5 / R6） |
| 门登记 ⇄ CI | 登记 63 / CI 引用 84 / 直接跑 30 / 经 nt_arch_audit.py 传递跑 2 / **真没人跑 31** / 跑未登记 52 / 无腿无豁免 196 |
| 零消费者 | dead 1286~1287、file_local 6313（台账：design-only 1052 / 待复核 232 / 接线候选 3） |
| 统一清单 | 修后 rc=0（修前 rc=1，产物停在 2026-10-21 23:52） |
| 拓扑产物指针 | 修后 0 死链（修前 1 处 ⇒ 重建即产出死链） |

### 4.2 变异证据（三处，均已还原）

| 变异 | 期望 | 实测 | 还原核验 |
|---|---|---|---|
| 拓扑生成器写回一条死链（改产物里的指针） | 拒绝落盘且 rc=1 | rc=**1**，产物文件与探针前逐字节一致（fail-closed 成立） | 还原后 rc=0，产物 0 死链 |
| 拓扑生成器入口不传 `main()` 返回值 | 报 FAIL 而 rc=0（自造的最坏形状） | 已修为 `raise SystemExit(main())` ⇒ rc 从 0 变 1 | 已在 HEAD |
| 统一清单删掉「路线文档待办小节被抽出」夹具 | 自证须判红 | 夹具缺失时 selftest 判红（自证本身有效） | 已还原，`--selftest` 全绿 |

> 三个探针**当场**摘、当场还原、当场复跑，不在工作树停留。

### 4.3 提交

- `e09cb0d53`（13 个文件）—— 临时索引提交，共享 index 未被扰动。
- 归属门：`SUMMARY rc=0 commit=e09cb0d53 declared=13 commit_files=13 undeclared=0 missing_lines=0 extra_lines=0`。
- 台账生存检查：提交后 `git show HEAD:TODO.yml` 复核 7 条新 id 全部在 HEAD、`meta.total_items=159`。

## 5. 仍开项（7 条，已落 `TODO.yml`）

| id | 级别 | 主题 |
|---|---|---|
| `judge-registry-ci-two-way-ledger` | high | 门登记 ⇄ CI 双向对账（31 没人跑 / 52 跑未登记 / 196 无腿无豁免；**数字须分层**） |
| `judge-exit-code-transparency` | high | 门/生成器退出码必须透传（仓级判据尚未写） |
| `judge-generator-pointer-selfcheck` | medium | 生成器写出前自检指针存活（类未清，只清了拓扑一个实例） |
| `judge-reflex-r1-r5-r6-close` | high | 反射门 R1/R5/R6 收口 ⇒ 才能去掉 CI 的 `continue-on-error` |
| `unified-tasks-triage-backlog` | medium | 分诊队列 1084 条的主题化裁决 |
| `zero-consumer-pending-review-232` | medium | 零消费台账 232 条待复核 + 3 条接线候选 |
| `domain-readout-single-command` | low | 读数命令已落地；剩「Makefile 目标 + CI 腿 + 覆盖缺口进表」 |

## 6. 风险与注意事项

- **共享工作树**：本窗新增/改动的 13 个文件均经 `git status --porcelain -- <file>` 确认属本窗
  （或为生成物）；他窗在途文件未动（清单见前一份交接件 §6.3）。
- **生成的产物是快照**：`docs/sessions/2026-10/arch-audit.json` / `docs/sessions/2026-10/domain-readout.json` 带 `meta.tree` 与 HEAD sha，
  别窗一提交它们就会过期 ⇒ 读数只作参考，权威值看 CI。
- **`plugins/scripts/ops/nt_topology.py` 改的是生成器**：按仓内纪律「改判据改生成器」，产物随生成器重建；
  以后若再搬动 `docs/architecture/` 下的目录，须同步生成器里的路径并重跑（自检会拦住死链）。
- **反射门 R5 抓到了本窗自己**：前一份交接件因数字无出处被判红 ⇒ 已补标并重盖章。
  后续交接件请在数字段直接写「主工作树参考数字 / 干净检出」。

## 7. 下一窗建议（按方案 §3 阶段 1 顺序）

1. `judge-registry-ci-two-way-ledger`：先做「登记但 CI 不跑 33 条」的逐条裁决（补腿 or 豁免），
   这是**阶段 1 修裁判**里唯一能一次性把 196 这个数压下来的动作。
2. `judge-reflex-r1-r5-r6-close`：R6（装饰符号 123 文件）体量最大但最机械；
   R1/R5 落在别窗文档上 ⇒ 只报不改，等对方窗收口。
3. `judge-exit-code-transparency`：写仓级判据（AST/文本级：入口调用 main() 却没 SystemExit ⇒ 红），
   先 `--selftest` 证明会失败再接 CI。
4. 阶段 2 的两项（分诊队列 1084、零消费 232）体量大且噪声高，**不要**在阶段 1 未做完时开工
   （顺序反了就是在不可信的绿上清仓）。

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出与前一份交接件同批（2026-10-22 08:29 实测）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
[worktree-gate] worktree=3 个 | 合计 9268M | target 占 0M
[worktree-gate] 带未提交改动: 3 个 | 近3h有改动: 1 个
[worktree-gate] ⚠️  1 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 3 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/neobot-e2e-build
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/exit-code-verify
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/full-cycle-phases
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] 💾 兜底 patch 存量：22 个 / 26M（超7天未认领 17 个，认领后自行删除）
```

- 本会话**未新建** worktree ⇒ 无需 prune；上面 3 个均为他窗产物（`full-cycle-phases` 近 3h 有活动 ⇒ 他窗在用）。
- 主树 300+ 处未提交 = 共享树里他窗的 WIP，⛔ 不代管。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `plugins/scripts/ops/nt_topology.py` | 指针修 + 指针自检 + 退出码透传 + 自证 | 已提交 `e09cb0d53` |
| `docs/architecture/misc/misc/CODE-TOPOLOGY.md` | 重建产物 | 已提交 `e09cb0d53` |
| `plugins/scripts/ops/nt_unified_tasks.py` | 源集合扩展 + 自证夹具 | 已提交 `e09cb0d53` |
| `docs/sessions/2026-10/unified-tasks.yml` · `docs/sessions/2026-10/UNIFIED-TASK-LIST.md` | 重建产物 | 已提交 `e09cb0d53` |
| `plugins/scripts/ops/nt_domain_readout.py` | 读数面（新） | 已提交 `e09cb0d53` |
| `docs/sessions/2026-10/domain-readout.json` | 读数产物（新） | 已提交 `e09cb0d53` |
| `docs/sessions/2026-10/arch-audit.json` · `docs/sessions/2026-10/ARCH-AUDIT.md` | 审计产物刷新 | 已提交 `e09cb0d53` |
| `docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md` | 方案正典（新） | 已提交 `e09cb0d53` |
| `TODO.yml` | 7 条落账 + meta 159 | 已提交 `e09cb0d53` |
| `docs/sessions/2026-10/handoff-neobot-neocode-gap-2026-10-22.md`（+`.attest`） | R5 标注修正 + 重盖章 | 已提交 `e09cb0d53` |
| `docs/sessions/2026-10/handoff-domain-audit-unified-plan-2026-10-22.md`（+`.attest`） | 本交接件 | 本件（随本窗收尾提交） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（存量 3 个 worktree + 主树他窗 WIP；⛔ 非本窗引入）。
- 提交前跑过：`python3 plugins/scripts/ops/nt_domain_readout.py`（含 12 道门 + 4 项读数）、
  `nt_unified_tasks.py --selftest`/`--check`、`nt_topology.py --selftest`、`nt_molt.py --check`、
  `nt_doc_pointer_gate.py --strict`、`plugins/scripts/check-tool-entrypoints.sh` ⇒ 全绿（除已登记的 2 道红门）。
- 装饰符号门：全树 FAIL（存量 123 文件 + 他窗 WIP）；**本窗三个改动文件 0 命中**（逐文件核过）。
- `plugins/scripts/ops/nt_lock_audit.py` ⇒ 0 处，rc=0。

### 8.4 记录硬核验

- ☑ 关键动作当轮硬验：提交号 `git show --stat e09cb0d53`（13 个文件）与 `git cat-file -t` 核过；
  台账用 `git show HEAD:TODO.yml | grep -c` 逐条核 7 条新 id。
- ☑ 时间戳实测：2026-10-22（本窗读数均现取 `date`）。
- ☑ 三载体对账：`TODO.yml`（159 条，`nt_molt.py --check` rc=0）／本件 §5（7 条 id 逐一对应）／
  方案 §7（同样 7 条）⇒ 零已完成滞留。
- ☑ 重章：本文写完即 stamp，改后重 stamp 并 `verify` 得 rc=0。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | | | |

> 建议抽两条：① 方案 §1.2 的「登记 63 / CI 85 / 交集 30」三数（否证式：交集必须 < 两者）；
> ② 拓扑生成器的 fail-closed（把一条指针改死 ⇒ 产物必须不变）。

### 8.6 破损归属

- 本窗改动**未引入**编译/测试失败（本窗无 `.rs` 改动；Python 侧三处自证与两道 `--check` 全绿）。
- 本窗**未触碰**他窗在途文件。
- 观测到但**不代改**的 HEAD 既有项：反射门 R1 的红点落在别窗在途文档上；装饰符号存量；
  CI 腿登记的 31/52/196 缺口 ⇒ 全部记入 §5 台账，不代改。
- **数字勘误（2026-10-22 本窗自查）**：本件初版写的「登记但不跑 33 / 跑未登记 55」是**按全路径字面比对**的
  结果，漏了「同名不同路径的别名」与「经 `nt_arch_audit.py` 的传递覆盖」⇒ 正确分层是
  **直接跑 30 / 传递跑 2 / 真没人跑 31**，跑未登记 **52**。方案文档与台账已同步订正。
