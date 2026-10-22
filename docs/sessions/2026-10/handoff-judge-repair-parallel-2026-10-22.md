# 交接：审计后方案的并行修复轮（阶段 1 修裁判）（2026-10-22）

> 本窗定位：把上一窗《统一修复 · 迭代 · 进化实施方案》的**阶段 1（修裁判）**并行铺开并落地。
> 四条并行线（文件线互不重叠、全部不提交、由主代理复核后统一提交）＋ 主代理线（接线、裁决、清理）。
> 承接：`docs/sessions/2026-10/handoff-domain-audit-unified-plan-2026-10-22.md`（方案正典在
> `docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md`）。
>
> **数字出处**：本件所有读数来自**主工作树（脏树，含他窗未提交 WIP）** ⇒ 属「主工作树参考数字」，
> **不是干净检出读数**；权威绿证据看 CI。凡是干净检出口径的数字，本件都单独标注。

---

## 1. 一句话

阶段 1 的四件事全部落地：① 门登记 ⇄ CI 双向对账门（正向缺口 33 → 0）② 退出码透传门（AST 级，接进 CI）
③ 生成器写出前指针自检推广到 5 个生成器 ④ CI 接线 +10 道零依赖门（顺带把 `plugins/scripts/ops/nt_gate_coverage.py`
的 **rc=1（CI 当时是红的）**修成 rc=0）；另清掉 40 个文件的注释装饰符号（干净检出 123 → 91 个文件）。

## 2. 交付物（按落点）

### 2.1 并行线（4 条，代理只写代码、不提交）

| 线 | 落点 | 做了什么 | 自证 |
|---|---|---|---|
| A | `plugins/scripts/ops/nt_gate_ledger_gate.py`（新，1032 行）＋ `plugins/scripts/ops/gate-ci-exemptions.tsv`（新） | **门登记 ⇄ CI 双向对账门**：正向（登记门须有 CI 腿或豁免）/ 反向（CI 跑的像门脚本须已登记）/ 豁免理由必填 / 死豁免 / 悬空豁免 / 防空转 | `--selftest` 17 态全绿；`--mutation-check` 三条判据摘掉即由红转绿 |
| B | `plugins/scripts/ops/nt_exit_code_gate.py`（新，1062 行） | **退出码透传门**（AST 级）：入口裸调用丢弃**非零**返回 ⇒ 判红；丢弃 `return 0` 只进 advisory（混同会把无害写法判红 ⇒ CI 常红） | `--selftest` 21 夹具（8 死态 ＋ 8 活态 ＋ 3 advisory ＋ 整树 rc 两态 ＋ 语法错误 ＋ 空目录 rc=2）；真仓阳性对照 |
| C | `plugins/scripts/ops/nt_arch_audit.py` / `plugins/scripts/ops/nt_reuse_report.py` / `plugins/scripts/ops/nt_unified_tasks.py` / `plugins/scripts/ops/nt_domain_readout.py` | 生成器**写出前指针自检**（fail-closed）：产物里的仓内相对路径指针有死链 ⇒ **拒绝落盘 ＋ 退出码非 0** | 四个 `--selftest` 各带死/活两态；变异（摘掉自检 ⇒ 产物被写坏）＋ CLI 级 fail-closed（四个 main() 退出码均 1 ＋ 产物不存在） |
| D | `docs/architecture/absorption/ABSORPTION-OPENINTELLIGENTUI-2026-10-21.md` ＋ `docs/sessions/2026-10/handoff-batch22-parallel-2026-10-21.md` | 反射门 **R5 转 PASS**（补数字出处标注，数字一个没改）＋ **R1 红点 2 → 1**（补四列分层表，未核的层如实写「未核」） | 反射门复跑 PASS 5/FAIL 3 → **PASS 6/FAIL 2** |

### 2.2 主代理线（接线、逐条裁决、清理）

| 落点 | 做了什么 |
|---|---|
| `.github/workflows/ci.yml` | 接线：genui-routing ＋ exit-code transparency（自证 + 真跑两步）＋ **10 道零依赖门**（capability-manifests / build-surface / privilege / fanout / state-hygiene / tool-entrypoints / trade-audit-wiring / hooks-consistency / trade-plugin-wiring / capability_inventory）——**逐条 `--strict` 实测 rc=0 才接** |
| `plugins/scripts/ops/gate-ci-exemptions.tsv` | 填 **21 行豁免**，每行写明「为什么不能接腿 ＋ 谁负责」；当前红的门写明「缺口见台账 gate-strict-red-set-2026-10-22」（豁免 ≠ 已修） |
| `plugins/scripts/ops/nt_gate_coverage.py` | 它的 P1 当时是 **rc=1 ⇒ CI 是红的**（3 道 `kind=gate` 未接未豁免）⇒ 逐条裁决：genui-routing-check 接腿 / harness-scan 当前红⇒豁免并落台账 / nightly-status-gate 在 CI 上无 subject（rc=2「没跑过不是过」）⇒ 豁免 ⇒ **复跑 rc=0**（接 30 / 豁免 29） |
| `plugins/scripts/ops/nt_gate_ledger_gate.py` | 补**间接覆盖**一层：CI 跑的聚合器（`plugins/scripts/ops/nt_arch_audit.py`）会跑到 `plugins/scripts/check-naming.sh` / `plugins/scripts/check-doc-drift.sh` 等 12 道门 ⇒ 只看 workflow 直接引用会误报它们「没人跑」 |
| 40 个文件 + `plugins/scripts/decor-noise-baseline.txt` | 注释里的装饰符号清理（R-DECOR-1）＋ 基线收缩到 **0** |
| `Makefile` | 新增 `domain-readout` 目标（读数一条命令） |
| `plugins/scripts/ops/nt_domain_readout.py` | 读数面新增两条读数（门登记⇄CI 对账、退出码透传） |
| `plugins/scripts/gate-registry.tsv` | 登记 `plugins/scripts/ops/nt_exit_code_gate.py`（含探针与变异证据摘要） |
| `TODO.yml` | 退场 1 条（`judge-exit-code-transparency` 已建成接线）＋ 新增 3 条 ＋ 更新 3 条 ⇒ 161 条 |
| 方案正典 | §1.2 读数表、§6 实例表、§7 台账表同步本轮结果 |

## 3. 证据（复跑 + 变异）

### 3.1 门状态（2026-10-22，主工作树参考读数）

| 门 | rc | 说明 |
|---|---:|---|
| `plugins/scripts/ops/nt_gate_coverage.py` | **0** | 裁决前是 1（CI 当时是红的）⇒ 本窗修绿 |
| `plugins/scripts/ops/nt_exit_code_gate.py` | 0 | 新门；已接 CI 腿 |
| `plugins/scripts/ops/nt_ci_wiring.py` | 1 | 唯一红点＝反射门那一步的 `continue-on-error`（R1/R6 未全绿前不能拆，见 §4） |
| `plugins/scripts/ops/nt_gate_ledger_gate.py` | 1 | **正向 0 / 反向 30** ⇒ 定位为分诊工具（反向清零后才升级为阻断腿） |
| `plugins/scripts/ops/nt_reflex_gate.py` | 1 | PASS 6 / FAIL 2（R1 1 条、R6 91 个文件） |
| `plugins/scripts/ops/nt_arch_audit.py` | 1 | PASS 10 / FAIL 2（装饰符号、CI 腿登记） |
| `nt_molt.py --check` | 0 | 161 条在账 |
| `nt_doc_pointer_gate.py --strict` | 0 | hard=0 |
| `plugins/scripts/ops/nt_lock_audit.py` | 0 | 0 处 |
| `nt_unified_tasks.py --check` | 0 | 台账 161 / 并集 191 / 分诊 1084 |

### 3.2 变异证据（各代理自证，均已还原）

| 变异 | 期望 | 实测 |
|---|---|---|
| 摘掉 `plugins/scripts/ops/nt_gate_ledger_gate.py` 的正向判据 | 由红转绿 | 合成夹具上由红转绿；文件级变异另做（sha256 前后一致） |
| 摘掉 `plugins/scripts/ops/nt_exit_code_gate.py` 的「非零」判据 | 5 个死态夹具由红翻绿、整树 rc 1→0 | selftest rc=1（7 项失败）；还原后逐字节一致 |
| 摘掉 4 个生成器的 `dead_doc_pointers` | 产物被写坏（含死链） | 四个 CLI 级 fail-closed 复核：main() rc=1 ＋ 产物不存在；还原后逐字节一致 |
| 摘掉命令牢笼的解释器载荷分支 | 用例见红 | 红：`bash -c 'cat /etc/passwd'` 未判逃逸（上一窗） |

### 3.3 提交

- `86c5608a7` 装饰符号（32 文件 ＋ 基线）→ `50cf8cafa` 装饰符号（基线登记的 6 文件）
- `aeb9fecf2` 本轮主体（23 文件）—— 临时索引提交，共享 index 未被扰动；
  归属门 `SUMMARY rc=0 commit=aeb9fecf2 declared=23 commit_files=23 undeclared=0 missing_lines=0 extra_lines=0`
- 台账生存检查：`git show HEAD:TODO.yml` 逐条核 3 条新 id 全部在 HEAD；`meta.total_items=161`。

## 4. 仍开项与阻塞（如实声明）

| 阻塞 | 归因 | 下一步 |
|---|---|---|
| 反射门 R1 剩 1 条红点 | 该文件（`docs/architecture/absorption/ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md`）是**他窗在途**（`git status` = AM）⇒ 本窗不碰 | 他窗提交后补一张分层表即转绿 |
| 反射门 R6 仍红（干净检出 91 个文件带装饰符号） | 绝大多数是他窗**已清但未提交**的工作树改动；另有 3 个是他窗在途文件（`market.rs` / `plugins/scripts/ops/nt_feed_watch.py` / `plugins/scripts/check-doc-claims.sh`）⇒ 本窗不碰（`--only` 会连带提交他窗 WIP） | 他窗提交后 HEAD 降到 3 个文件 ⇒ 再清 3 个即转绿 ⇒ 方可去掉 CI 的 `continue-on-error` |
| `plugins/scripts/ops/nt_ci_wiring.py` 仍红（反射门那步 continue-on-error） | 依赖上面两条 | R1+R6 全绿后去掉 `continue-on-error` ⇒ 该元门转绿 |
| 门登记反向缺口 30 条 | CI 在跑但未登记进门登记表 | 台账 `gate-registry-reverse-backlog` |
| 10 道登记门 `--strict` 下是红的 | 各自是快照漂移/真缺陷/需裁决 | 台账 `gate-strict-red-set-2026-10-22`（豁免只防 CI 常红，不等于已修） |
| harness always-on 15271 > 帽 14000 | 门当前红 ⇒ 已在覆盖率元门豁免 | 台账 `harness-always-on-cap-exceeded`（收窄 or 提帽，需裁决） |
| 统一清单分诊队列 1084 条、零消费待复核 232 条 | 体量大、噪声高 | 按方案 §3 阶段 2，**阶段 1 未做完前不开工** |

## 5. 风险与注意事项

- **共享工作树两处夹带**（按 AGENTS「要么移出工作树要么说明」取「说明」路径）：
  ① `plugins/scripts/ops/nt_gate_coverage.py` 的 diff 里含**他窗的装饰符号清理**（注释里的 ⭐ 删除，
  纯注释、语义不变）；② `plugins/scripts/gate-registry.tsv` 的 diff 里含**他窗对
  `plugins/scripts/check-doc-claims.sh` 一行 note 的勘误**。两者都不是本窗所写，但同文件提交 ⇒ 已在此说明。
- **交接件被自己的门抓到**：反射门 R5 判本窗前一份交接件的「数字无出处」⇒ 已补标「主工作树参考数字」
  并重盖章。以后写数字段请直接写明来自哪棵树。
- **两套门清单并存**是反向缺口的根因：`.neotrix/task-index.json`（59 条 `kind=gate`，检索宇宙）
  与 `plugins/scripts/gate-registry.tsv`（63 条，注入证据登记）覆盖面不同 ⇒ 本窗给登记表的 28 条
  做了裁决，但**两张清单的并集**仍未对账（下一批）。
- **数字分层纪律**：本窗两次踩到「按字面比对」的坑（别名 ＋ 传递覆盖）⇒ 任何「没人跑 / 没接线」
  的数字都必须**分层**（直接跑 / 传递跑 / 没人跑），且别名要按 basename 归一。

## 6. 下一窗建议（阶段 1 收尾 → 阶段 2）

1. **盯 R1/R6 的他窗提交**：一旦那 3 个在途文件与 86 个已清未提交的文件落地，R6 即转绿 ⇒ 去掉
   ci.yml 的 `continue-on-error` ⇒ `plugins/scripts/ops/nt_ci_wiring.py` 转绿 ⇒ 阶段 1 收官。
2. **反向 30 条补登记**（`gate-registry-reverse-backlog`）：每条判「是不是门」（探针脚本不算）⇒
   补登记或剔除 ⇒ `plugins/scripts/ops/nt_gate_ledger_gate.py` 才能从分诊工具升级为阻断腿。
3. **10 道红门逐条修**（`gate-strict-red-set-2026-10-22`）：先修最轻的快照漂移类
   （`check-plugin-manifest`：manifest 写 70、实测 73）。
4. 阶段 1 全绿之后，再按方案 §3 阶段 2 开分诊队列（1084）与零消费（232）—— **顺序不可反**。

## 7. 收工自查

### 7.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check`（2026-10-22 实测，输出与前一份交接件同批）：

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

- 本会话**未新建** worktree ⇒ 无需 prune；3 个均为他窗产物（`full-cycle-phases` 近 3h 有活动 ⇒ 他窗在用）。
- 主树 300+ 处未提交 = 共享树里他窗的 WIP，⛔ 不代管。

### 7.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 32 个文件（装饰符号违规） | 只删注释里的装饰符号 | 已提交 `86c5608a7` |
| 6 个基线登记文件 ＋ `decor-noise-baseline.txt` | 同上 ＋ 基线收缩到 0 | 已提交 `50cf8cafa`（基线在上一提交） |
| `.github/workflows/ci.yml` | 接线 12 条新腿（genui ＋ exit-code ×2 ＋ 10 道零依赖门） | 已提交 `aeb9fecf2` |
| `plugins/scripts/ops/nt_gate_ledger_gate.py` ＋ `plugins/scripts/ops/gate-ci-exemptions.tsv` | 双向对账门 ＋ 21 行豁免 | 已提交 `aeb9fecf2` |
| `plugins/scripts/ops/nt_exit_code_gate.py` | 退出码透传门 | 已提交 `aeb9fecf2` |
| `plugins/scripts/ops/nt_arch_audit.py` / `plugins/scripts/ops/nt_reuse_report.py` / `plugins/scripts/ops/nt_unified_tasks.py` / `plugins/scripts/ops/nt_domain_readout.py` | 生成器指针自检 ＋ 读数面新读数 | 已提交 `aeb9fecf2` |
| `plugins/scripts/ops/nt_gate_coverage.py` | 2 条豁免 ＋ 删 1 条死豁免（夹带他窗的注释清理，见 §5） | 已提交 `aeb9fecf2` |
| `plugins/scripts/gate-registry.tsv` | 登记 nt_exit_code_gate.py（夹带他窗一行 note 勘误，见 §5） | 已提交 `aeb9fecf2` |
| `Makefile` | `domain-readout` 目标 | 已提交 `aeb9fecf2` |
| `TODO.yml` | 退场 1 ＋ 新增 3 ＋ 更新 3 ⇒ 161 | 已提交 `aeb9fecf2` |
| 方案正典 ＋ 2 份文档 ＋ 4 份生成物 ＋ 前一份交接件（+ 重章） | 本轮进展与产物 | 已提交 `aeb9fecf2` |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md`（+`.attest`） | 本交接件 | 本件（随本窗收尾提交） |

### 7.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（存量 3 个 worktree ＋ 主树他窗 WIP；⛔ 非本窗引入）。
- 提交前跑过：`plugins/scripts/ops/nt_domain_readout.py`（12 门 ＋ 6 读数）、`nt_molt.py --check`、`plugins/scripts/ops/nt_gate_coverage.py`、
  `plugins/scripts/ops/nt_exit_code_gate.py`、`plugins/scripts/ops/nt_reflex_gate.py`、`nt_unified_tasks.py --check`、
  `nt_doc_pointer_gate.py --strict`、`plugins/scripts/ops/nt_lock_audit.py`、四个生成器的 `--selftest`、装饰符号扫描。
- 装饰符号门：全树仍红（干净检出 91 个文件；他窗在途 3 个 ＋ 他窗已清未提交 88 个）⇒ 本窗**不再碰**。

### 7.4 记录硬核验

- ☑ 关键动作当轮硬验：提交号用 `git show --stat` ＋ `git cat-file -t` 核过；台账用
  `git show HEAD:TODO.yml | grep -c` 逐条核 3 条新 id；豁免表 21 行逐行写了理由。
- ☑ 时间戳实测：2026-10-22（本窗读数均现取 `date`）。
- ☑ 三载体对账：`TODO.yml`（161 条，rc=0）／本件 §4（6 个仍开项，对应 6 条台账 id）／
  方案 §7（同样 6 条）⇒ 零已完成滞留。
- ☑ 重章：本文写完即 stamp，改后重 stamp 并 `verify` 得 rc=0。

### 7.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | | | |

> 建议抽两条：① 「正向 33 → 0」是否成立（复跑 `plugins/scripts/ops/nt_gate_ledger_gate.py`，正向须为 0）；
> ② 装饰符号清理是否只动注释（对任一已提交文件，比对「HEAD 内容经工具清理后 == 提交内容」）。

### 7.6 破损归属

- 本窗改动**未引入**失败：新增/改动的门与生成器在提交前全部自证通过（§3.1/§3.2）。
- 本窗**未触碰**他窗在途文件（R1 那个文件、3 个带装饰符号的文件、2 个 worktree）。
- 夹带他窗改动 2 处，已在 §5 说明（纯注释 ＋ 一行 note 勘误）。
