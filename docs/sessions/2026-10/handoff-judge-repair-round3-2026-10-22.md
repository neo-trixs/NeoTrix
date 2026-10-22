# 交接：第三轮并行修复（反向缺口清零 + 红门修绿 + 零消费首批）（2026-10-22）

> 本窗定位：把《统一修复 · 迭代 · 进化实施方案》的**阶段 1 尾巴**（门登记接线、10 道红门）
> 与**阶段 2 入口**（零消费台账首批）并行铺开并落地。
> 4 条并行线（文件线互不重叠、代理只写不提交、主代理统一复核后提交）＋ 主代理线（接线、合并、验证、提交）。
> 承接：`docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md`（上一轮）。
> 方案正典：`docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md`。
>
> **数字出处**：本件读数来自**主工作树（脏树，含他窗未提交 WIP）** ⇒ 属「主工作树参考数字」；
> 干净检出口径的数字单独标注（HEAD sha 一律现取）。

---

## 1. 一句话

阶段 1 的最后一公里拿下来了：**门登记 ⇄ CI 双向缺口 30 → 0**（对账门在**默认判据**下转绿并作为
**阻断腿**接进 CI）＋ **10 道红门修绿 5 道**（4 道接 CI）＋ **零消费台账首批 24 条逐条开码**
（`pending-review` 232 → 208）＋ 落库他窗已完成的 66 文件装饰符号清理（干净检出 123 → 24）。

## 2. 交付物

### 2.1 并行线（4 条）

| 线 | 落点 | 做了什么 | 自证 |
|---|---|---|---|
| A | `docs/architecture/misc/audit/GATE-REGISTRY-REVERSE-30-2026-10-22.md` ＋ `docs/architecture/misc/audit/gate-registry-reverse-30-2026-10-22.tsv` | **反向 30 条逐条判定**：29 条是真门但没登记（给出四件套登记行，含 6 条新设计的真实注入探针）＋ 1 条是已登记门的判据体（⇒ 豁免） | 29/29 探针用元门同样的 `bash -c "<probe>"` 方式实跑通过；6 条新探针干净夹具形态 rc=0；25 条 selftest 后 `git status` md5 前后一致 |
| B | `docs/architecture/misc/audit/GATE-RED-SET-A-2026-10-22.md` | 5 道红门裁决：3 道**修绿**（manifest 快照 / dead-flag 扫描面假红 / arch-rules 锚点指错）＋ 1 道 C 类（需裁决）＋ 1 道 B 类（产品码，他窗在途） | 每条都有变异证据（改回即回红） |
| C | `docs/architecture/misc/audit/GATE-RED-SET-B-2026-10-22.md` | 另 5 道红门裁决：2 道**修绿**（path-rewrite 的 `.tsv` 截断假红 / shfmt 基线漂移 12 件）＋ 3 道不动（B/C/D） | 12 个 `.sh` 用仓内口径 `shfmt -i 2 -ci` 逐字节验证为「HEAD + 格式化」；`bash -n` 12/12 过；`nt_commit_safe.sh --selftest` 等抽样前后逐字相同 |
| D | `docs/architecture/misc/audit/ZERO-CONSUMER-BATCH1-2026-10-22.md` ＋ `docs/architecture/misc/audit/zero-consumer-ledger-batch1-2026-10-22.tsv` | 零消费台账**首批 24 条**逐条开码（记忆 KB 簇）：13 接线候选 / 3 删除候选 / 8 design-only / 0 待复核 | 每条写清读了哪段代码、看到什么事实；引用者用自写只读脚本全仓扫（不只信一次 grep） |

### 2.2 主代理线

| 落点 | 做了什么 |
|---|---|
| `plugins/scripts/gate-registry.tsv` | 合并 29 条登记行（四件套齐）⇒ 登记表 63 → **94** 条 |
| `plugins/scripts/ops/gate-ci-exemptions.tsv` | 21 → 18 条（4 条已接腿 ⇒ 删行）＋ 新增 1 条（已登记门的判据体）＋ 2 条理由改写（更准：本地纪律门 / 真空通过） |
| `plugins/scripts/ops/nt_gate_ledger_gate.py` | 加**棘轮模式**（`--ratchet`：缺口数 ≤ 基线即过，超即红；基线只许降不许升）＋ 补**间接覆盖**层（CI 跑的聚合器 `plugins/scripts/ops/nt_arch_audit.py` 引用的门也算接线）＋ 定位改写为「分诊工具」 | 
| `plugins/scripts/ops/gate-ledger-baseline.txt`（新） | 棘轮基线（当前 forward 0 / reverse 0） |
| `.github/workflows/ci.yml` | 接线：门登记对账门（**默认判据 = 阻断**）＋ 4 道刚修绿的门（plugin-manifest / dead-config-flag / arch-rules / shfmt） |
| `plugins/scripts/ops/nt_domain_readout.py` | 读数面与 CI 腿对齐（棘轮模式）＋ 新增两条读数 |
| `docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv` | 台账就地更新 24 行（总行数 1287 不变）⇒ 分布 design-only 1060 / pending 208 / wiring 16 / delete 3 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md`（新） | **R6 归因表**：24 个阻塞文件逐条归因到具体窗口 |
| `TODO.yml` | 退场 1 条（`gate-registry-reverse-backlog` 已清零）＋ 新增 2 条 ＋ 更新 2 条 ⇒ **163** 条 |
| 方案正典 | §6 增第三轮实例（15-18 行） |

## 3. 证据（复跑 + 变异）

### 3.1 门状态（2026-10-22，主工作树参考读数）

| 门 | rc | 说明 |
|---|---:|---|
| `plugins/scripts/ops/nt_gate_ledger_gate.py`（默认判据） | **0** | 反向 30 → 0，正向 0 ⇒ **PASS**（已作阻断腿接 CI） |
| `nt_gate_ledger_gate.py --ratchet` | 0 | 基线 0/0 ⇒ 缺口回潮即红 |
| `plugins/scripts/ops/nt_gate_coverage.py` | 0 | 接 30 / 豁免 29 |
| `plugins/scripts/ops/nt_exit_code_gate.py` | 0 | 上一轮交付，本轮复跑仍绿 |
| `plugins/scripts/ops/nt_ci_wiring.py` | 1 | **唯一红点**＝反射门那步的 `continue-on-error`（依赖 R1/R6，见 §4） |
| `plugins/scripts/ops/nt_reflex_gate.py` | 1 | PASS 6 / FAIL 2（R1 1 条、R6 24 个文件） |
| `plugins/scripts/ops/nt_arch_audit.py` | 1 | PASS 10 / FAIL 2（装饰符号、CI 腿登记） |
| `nt_molt.py --check` | 0 | 163 条在账 |
| `nt_doc_pointer_gate.py --strict` | 0 | hard=0 |
| `plugins/scripts/ops/nt_lock_audit.py` | 0 | 0 处 |
| `plugins/scripts/ops/nt_gate_noeffect_audit.py` | 0 | 登记的门都能证明「判据未生效 ⇒ 非 0」 |
| 装饰符号（干净检出 HEAD） | 1 | **123 → 24 个文件**（余下 24 个全部是他窗在途 WIP ⇒ 归因表见 `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md`） |

### 3.2 变异证据

| 变异 | 期望 | 实测 |
|---|---|---|
| 摘掉对账门的正向判据 | 由红转绿 | 合成夹具上由红转绿；文件级变异 sha256 前后一致 |
| 摘掉对账门的反向判据 | 由红转绿 | 同上（`--mutation-check` 三条判据均承重） |
| 摘掉对账门的豁免完整性判据 | 由红转绿 | 同上 |
| 摘掉退出码门的「非零」判据 | 5 个死态夹具由红翻绿、整树 rc 1→0 | selftest rc=1（7 项失败）；还原后逐字节一致 |
| 4 个生成器的 `dead_doc_pointers` | 产物被写坏 | CLI 级 fail-closed：main() rc=1 ＋ 产物不存在 |
| manifest 快照改回旧值 / arch-rules 锚点改坏 / path-rewrite 正则改回 | 对应用例回红 | 逐条红 |
| 12 个 `.sh` 的格式化 | 语义等价 | `bash -n` 12/12；与 `HEAD + shfmt -i 2 -ci` **逐字节一致**（12/12）；关键脚本 selftest 前后逐字相同 |

### 3.3 提交

- `da852cd4e` 落库他窗已完成的装饰符号清理（66 个文件，纯注释、逐文件字节校验）
- `3e13469c5` 本轮主体（**39 个文件**）—— 临时索引提交，共享 index 未被扰动；
  归属门 `SUMMARY rc=0 commit=3e13469c5 declared=39 commit_files=39 undeclared=0 missing_lines=0 extra_lines=0`
- 台账生存检查：`git show HEAD:TODO.yml` 逐条核新 id 全部在 HEAD；`meta.total_items=163`。

## 4. 仍开项与阻塞（如实声明）

| 阻塞 | 归因 | 下一步 |
|---|---|---|
| 反射门 R1 剩 1 条 | 该文件（`docs/architecture/absorption/ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md`）是他窗在途（`git status` = AM）⇒ 本窗不碰 | 他窗提交后补一张分层表即转绿 |
| 反射门 R6 仍红（干净检出 24 个文件） | **全部**是他窗在途 WIP（`market.rs` / `dispatch.rs` / `nt_neocode.rs` 等）⇒ 本窗不碰 | 各窗收尾时跑一次 `nt_decor_noise.py --clean --apply` 并提交；归因表见 `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` |
| `plugins/scripts/ops/nt_ci_wiring.py` 仍红（反射门那步 continue-on-error） | 依赖上面两条 | R1+R6 全绿后去掉 `continue-on-error` ⇒ 该元门转绿 ⇒ **阶段 1 收官** |
| 剩 5 道红门 | skill-gate（B+C）/ crystal-plugins（B）/ merge-ready（B+D）/ commit-deletions（D）/ fake-signal（C） | 台账 `gate-strict-red-set-2026-10-22`；本窗已修 5 条、剩 5 条 |
| 晶体边界真缺陷（3 处产品码） | `nt_ingestion` 该提升为内核 / `nt_data_cell` 漏 re-export / `purity_passed` DTO 未接线；落点文件他窗在途 | 台账 `crystal-plugins-boundary-real-defect` |
| fake-signal R4 口径 | 判据对书写格式敏感（同行不报、三行报）⇒ 需裁决 | 台账 `fake-signal-r4-guard-awareness` |
| 零消费剩余 | pending 208 条 ＋ 首批 16 条待落地（13 接线 / 3 删除） | 台账 `zero-consumer-pending-review-232`、`zero-consumer-wiring-batch1-16` |
| 统一清单分诊队列 1102 条 | 抽样判读：绝大多数含规范性词（需要/待/缺/应…）⇒ 不是纯噪声，是**未裁决的真实候选** | 按主题分批裁决，每批落台账后队列单调下降 |

## 5. 风险与注意事项

- **两处夹带他窗改动**（按 AGENTS「要么移出工作树要么说明」取「说明」路径）：
  ① `plugins/scripts/gate-registry.tsv` 的 diff 含**他窗对 `plugins/scripts/check-doc-claims.sh` 一行 note 的勘误**；
  ② 提交 `da852cd4e` 是**他窗已完成但未提交**的装饰符号清理（66 个文件，纯注释、逐文件字节校验、
  该批 16 小时内无新改动 ⇒ 非在途）。
- **别窗归因被证伪一条**：`docs/sessions/2026-10/handoff-pet-presence-2026-10-21.md` 称「G1 在干净 HEAD 上 clean ⇒ 是他窗 WIP」
  —— 实测 HEAD（含 `fe22e1119`）就有该行 ⇒ 该窗应自行书面纠正（本窗未改他窗文档）。
- **门语义 ≠ 现在绿**（并行线实测发现）：共享工作树里 `nt_security_wiring --strict` rc=1、
  `nt_reflex_gate` rc=1、`nt_ci_wiring` rc=1、`nt_arch_audit` rc=1、`plugins/scripts/check-untracked-assets.sh` rc=1
  （他窗 5 个未入库资产）⇒ 补登记的 29 条里，**接进 CI 的是那 22 条已在 CI 跑的**；
  新登记里若含当前红的门，接腿前必须先修绿（否则恒红）。
- **数字分层纪律**（本窗再次用到）：「没人跑」必须分层（直接跑 / 传递跑 / 没人跑），
  且别名按 basename 归一 —— 本窗的对账门因此补了「间接覆盖」层。
- **共享 index 里有一条他窗的暂存删除**（`plugins/scripts/ops/nt_readiness_parity.py`）⇒
  `plugins/scripts/check-commit-deletions.sh` 因此判红；属他窗在途状态，本窗不代改。

## 6. 下一窗建议

1. **盯 R1/R6 的归属落地**（本窗已把 R6 的 24 个阻塞文件逐条归因）⇒ 一旦他窗提交，去掉 ci.yml 的
   `continue-on-error` ⇒ `plugins/scripts/ops/nt_ci_wiring.py` 转绿 ⇒ 阶段 1 收官、阶段 2 全面开工。
2. **阶段 2 第一批**：零消费 16 条（13 接线 ＋ 3 删除）—— 删除候选要等同簇接线落地后再删，
   避免同族连带误判。
3. **分诊队列 1102 条按主题分批**：建议先做「单文件/单模块成簇」的簇（噪声比散文小）。
4. 剩 5 道红门逐条：先修最轻的（fake-signal 是 C 类裁决，一句话就能定；commit-deletions 属本地纪律门，
   可考虑永久豁免并写清理由）。

## 7. 收工自查

### 7.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check`（2026-10-22 实测，输出与前两份交接件同批）：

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
- 主树 270+ 处未提交 = 共享树里他窗的 WIP，⛔ 不代管。

### 7.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 66 个文件（他窗已完成的装饰符号清理） | 只删注释里的装饰符号 | 已提交 `da852cd4e` |
| `.github/workflows/ci.yml` | 门登记对账门（阻断）＋ 4 道修绿的门 | 已提交 `3e13469c5` |
| `plugins/scripts/gate-registry.tsv` | ＋29 条登记行（夹带他窗一行 note 勘误，见 §5） | 已提交 `3e13469c5` |
| `plugins/scripts/ops/gate-ci-exemptions.tsv` | 删 4 条（已接腿）＋ 新增 1 条 ＋ 改 2 条理由 | 已提交 `3e13469c5` |
| `plugins/scripts/ops/nt_gate_ledger_gate.py` ＋ `plugins/scripts/ops/gate-ledger-baseline.txt` | 棘轮模式 ＋ 间接覆盖层 ＋ 基线 | 已提交 `3e13469c5` |
| `config/plugin-manifest.toml` ＋ `plugins/scripts/ops/nt_dead_flag.py` ＋ `plugins/scripts/dead-flag-baseline.txt` ＋ `plugins/scripts/check-arch-rules.sh` ＋ `plugins/scripts/check-path-rewrite-safety.sh` ＋ 12 个 `.sh` ＋ `docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md` | 5 道红门修绿（快照/口径类，不动产品语义） | 已提交 `3e13469c5` |
| `docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv` | 台账 24 行更新 | 已提交 `3e13469c5` |
| `TODO.yml` ＋ 方案正典 ＋ 7 份审计文档 ＋ 5 份生成物 | 落账与视图同步 | 已提交 `3e13469c5` |
| `docs/sessions/2026-10/handoff-judge-repair-round3-2026-10-22.md`（+`.attest`） | 本交接件 | 本件（随本窗收尾提交） |

### 7.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（存量 3 个 worktree ＋ 主树他窗 WIP；⛔ 非本窗引入）。
- 提交前跑过：`plugins/scripts/ops/nt_domain_readout.py`（12 门 ＋ 6 读数）、`plugins/scripts/ops/nt_gate_ledger_gate.py`（默认 ＋ 棘轮）、
  `plugins/scripts/ops/nt_gate_coverage.py`、`plugins/scripts/ops/nt_exit_code_gate.py`、`plugins/scripts/ops/nt_reflex_gate.py`、`nt_molt.py --check`、
  `nt_doc_pointer_gate.py --strict`、`plugins/scripts/ops/nt_lock_audit.py`、`plugins/scripts/ops/nt_gate_noeffect_audit.py`、
  4 个生成器 `--selftest`、装饰符号扫描（主工作树 ＋ 干净检出两口径）。
- 装饰符号门：全树仍红（干净检出 24 个文件，**全部**他窗在途）⇒ 本窗**不再碰**。

### 7.4 记录硬核验

- ☑ 关键动作当轮硬验：提交号用 `git show --stat` ＋ `git cat-file -t` 核过；台账用
  `git show HEAD:TODO.yml | grep -c` 逐条核新 id；登记表 94 行、豁免表 18 行、零消费台账 1287 行逐行核过。
- ☑ 时间戳实测：2026-10-22（读数均现取 `date`；HEAD sha 现取）。
- ☑ 三载体对账：`TODO.yml`（163 条，rc=0）／本件 §4（8 个仍开项，对应台账 id）／方案 §7 ⇒ 零已完成滞留。
- ☑ 重章：本文写完即 stamp，改后重 stamp 并 `verify` 得 rc=0。

### 7.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | | | |

> 建议抽两条：① 「反向 30 → 0」是否成立（复跑 `plugins/scripts/ops/nt_gate_ledger_gate.py` 须 PASS）；
> ② 12 个 `.sh` 是否真是纯格式化（对任一文件比对「HEAD + `shfmt -i 2 -ci`」== 提交内容）。

### 7.6 破损归属

- 本窗改动**未引入**失败：新增/改动的门与脚本在提交前全部自证通过（§3.1/§3.2）。
- 本窗**未触碰**他窗在途文件（R1 那个文件、24 个带装饰符号的文件、共享 index 里那条暂存删除）。
- 夹带他窗改动 2 处，已在 §5 说明。
