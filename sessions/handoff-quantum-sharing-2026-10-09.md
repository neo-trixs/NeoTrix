# handoff · 2026-10-09（第二批）· 量子态共享 + CI 影响面映射器

> 承接 `handoff-commit-gate-2026-10-09.md`（第一批：提交步）。
> 本批：用户追加「继续后续未实现的，实现量子态共享」。
> 入库记录：`docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md`（第二批，见 §6–§9）

---

## 1. 收工自查（AGENTS.md §1）

### ① worktree 去向
**本会话未创建任何 worktree。**

### ② 未提交改动去哪 —— 本会话（本批）新增/修改的 7 个文件
```
 M neotrix-core/src/…/seal_core/self_iterating/pipeline/nt_optimize_stages.rs   改写融合 + 端到端测试
 M neotrix-core/src/…/seal_core/self_iterating/pipeline/nt_core_stages.rs       第二读者（EMA 去饱和）
 M neotrix-core/src/…/seal_core/self_iterating/loop_impl/core.rs                brain.quantum 字段
 M neotrix-core/src/…/seal_core/self_iterating/mod.rs                           声明 + 再导出
?? neotrix-core/src/…/seal_core/self_iterating/nt_quantum_register.rs          新增（共享量子态寄存器）
?? scripts/ops/nt_affected_gates.py                                             新增（CI 影响面映射器）
?? docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md                       记录（含第二批）
```
外加**第一批**的 3 个文件（`commit_gate.rs` + `pursue.rs` + `tracker.rs` + `goal_loop/mod.rs`）。

⇒ **未提交**（用户未要求）。收掉时：
```sh
git commit --only \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/nt_quantum_register.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_optimize_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_core_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/loop_impl/core.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/mod.rs \
  scripts/ops/nt_affected_gates.py \
  docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md \
  -m "feat(seal): 共享量子态寄存器 — 同源覆盖 + 冲突检测 + 去饱和 EMA"
```
⛔ **禁 `git add -A`**：主树有他窗改动（`kb_search.rs` / `nt_judge.rs` /
`capability_registry.rs` / `crates/nt-core-capability-tree/{evolution,market}.rs` 等，本会话未碰）。

### ③ 是否弃用
**不弃用。** 编译 RC=0、13,734 测试全绿、三道闸齐。

---

## 2. 门记录（2026-10-09 实测，R-SCAN-3）

| 门 | 结果 |
|---|---|
| `cargo check -p neotrix --lib --tests` | **RC=0**，0 error |
| `cargo test -p neotrix --lib` | **13,734 passed / 0 failed / 38 ignored**（较第一批 13,718 **+16**） |
| `nt_lock_audit.py neotrix-core/src` | **0 处** |
| `check-layer-deps.sh --strict` | **PASS 0 new**，13 known（与基线一致） |
| `nt_affected_gates.py` 4 项自测 | rc=0 / rc=3(strict 漏映射) / rc=0 / rc=4(幻影门) |

**首轮测试 2 条失败 → 是测试写错，不是实现写错**：两条都误以为默认 `ttl=64` 会在
`age=19` 时过期。已改为测试内**显式钉 `ttl=5`**，不再依赖默认值。

---

## 3. 下一窗口的注意事项

1. **⛔ `publish()` 必须保持同源覆盖（latest-wins）。** 改成追加会让话多的源制造
   **虚假共识**，离散度压向 0 ⇒ 冲突检测彻底失效，且共享越久偏差越大。
   两条测试钉着它（`same_source_overwrites_rather_than_accumulates` /
   `repeated_publishes_do_not_inflate_participation`）。
2. **`_SSMUpdateStage` 的 EMA 步长会随 `conflict` 变**（0.1 或 0.05）。
   若新增依赖「固定步长」的测试，先读 `nt_core_stages.rs:66-125`。
3. **`nt_affected_gates.py` 若被 CI 采用，必须带 `--strict`**，否则「漏映射 ⇒ 拒绝结论」
   这条保证结构上不可能失败（LESSONS-2026-10-07 L8）。
4. **「门没进 workflow」不等于死门**：`Makefile` 也是接线面，手动门是既定形态。
   【实测】15 个 `check-*.sh` 既不在 workflow 也不在 Makefile，**不是缺陷**。

---

## 4. 明确留给下一批（**发现但未做**，勿当已完成）

### 4.1 ⭐ 真正的缺口：三个「面向用户的检索面」全部未接线
搜索未命中账本（treg `SearchMiss`）设计已完成，**但无处可挂**。实测：

| 候选接线点 | 状态 |
|---|---|
| `route_entity_aware` | `skill_registry.rs` 与 `consciousness_core/dispatch/nt_dispatch_entity.rs` **两份同名**，且都只有自测调用 |
| `SkillRegistry::match_trigger` | 无外部消费者 |
| `nt_infra_unified_search` | 消费者只有 `l1_action/mod.rs`（声明本身） |
| `evolution_daemon.rs:422` `CodeSearchEngine::search(...)` | ✅ live，但语义是**改写目标存在性校验**，不是用户检索 |

⇒ **先修检索面，账本才有地方挂。** 反过来先做账本 = 零消费者的新模块。

### 4.2 外部源评分信号接入层
评分**形状**已在第一批落进 `CommitPolicy` / `decide`；缺「把候选仓信号喂进去」那层。
需先定输入来源（GitHub API / 抓取 / 人工标注），无消费方指定输入时实现即投机。

### 4.3 磁盘
`nt_worktree_gate.sh` 报 `.worktrees/*` 合计 26.6G（target 占 26.2G）⇒
`clean` 可零风险回收；`prune` 需先确认那两个带改动的不是他窗在用。