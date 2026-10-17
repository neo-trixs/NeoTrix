# handoff · 2026-10-09（四批收尾）· 外部吸收

> 用户指令：「停止测试，梳理后续 TODO，交接，吸收经验，结束对话」。
> 本篇是**最终交接**。测试已按指令停止 —— 第 4 批的验证状态见 §2，**未完成**。

---

## 1. 本次会话做了什么（一段话）

从 4 个外部仓（`wanvfx/ProxyNodeHub` / `Human-Agent-Society/reef` /
`superdesigndev/treg` / `google/adk-recipes`）做 NTS-B10 吸收，**交付 4 个子系统**：
① 目标循环提交门 ② 共享量子态寄存器 ③ 检索面接通 + 未命中账本 ④ 外部源多因子评分。
另有两个工具：`nt_affected_gates.py`（CI 影响面映射）、`nt_absorption_ranked.py`（信号采集）。

**但本轮最有价值的产出是 4 次「差点交了错的东西」** ——
已单独归档：`docs/architecture/LESSONS-2026-10-09-refusing-delivery.md`（L1–L7）。

**后续建议清单**：`docs/architecture/ROADMAP-ABSORPTION-NEXT-2026-10-09.md`（P0–P3 + 元建议）

---

## 2. ⚠️ 验证状态（**第 4 批未验证，不要当已完成**）

| 批 | check | 全量 lib 测试 |
|---|---|---|
| 1 提交门 | RC=0 | **13,718 绿** |
| 2 量子态共享 + 影响面映射 | RC=0 | **13,734 绿**（+16） |
| 3 检索面 + 未命中账本 | RC=0 | **13,752 绿**（+18）· 本模块 18/18 |
| 4 **源评分** | **`--lib --bins --tests` RC=0** | ⛔ **未观测到结果（按指令停止）** |

⛔ 第 4 批的 `source_score.rs` **库测试一次都没跑过**。它有 19 条测试。

⛔ 第 4 批**改了 `neotrix-core/Cargo.toml`**（新增 `[[bin]] nt-source-score`）——
这是四批里**唯一触及构建清单**的 ⇒ **`check-feature-gates.sh` 必须重跑，不能沿用前三批记录**
（AGENTS.md §4.1：改了什么就重跑什么）。

### 接手后的第一条命令
```sh
cd /Users/neo/Downloads/neotrix
cargo test -p neotrix --lib                       # 补第 4 批的 19 条测试
bash scripts/check-feature-gates.sh               # 因为改了 Cargo.toml
cargo run -p neotrix --bin nt-source-score -- --explain - < signals.json
```

---

## 3. 收工自查（AGENTS.md §1）

### ① worktree 去向
**本会话全程未创建任何 worktree。**

### ② 未提交改动 —— 本会话 17 个文件
```sh
git commit --only \
  neotrix-core/src/l6_meta/nt_core_absorb/source_score.rs \
  neotrix-core/src/l6_meta/nt_core_absorb/mod.rs \
  neotrix-core/src/bin/nt_source_score.rs \
  scripts/ops/nt_absorption_ranked.py \
  neotrix-core/src/l5_cognition/nt_core_search_miss.rs \
  neotrix-core/src/l5_cognition/mod.rs \
  neotrix-core/src/entry/headless.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/nt_quantum_register.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_optimize_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_core_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/loop_impl/core.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/mod.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/commit_gate.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/loop_impl/pursue.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/mod.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/tracker.rs \
  scripts/ops/nt_affected_gates.py \
  neotrix-core/Cargo.toml \
  docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md \
  -m "feat(absorption): 提交门 + 共享量子态 + 检索未命中账本 + 源评分 + CI 影响面映射"
```
⛔ **禁 `git add -A`**：主树有他窗改动（`kb_search.rs` / `nt_judge.rs` /
`capability_registry.rs` / `crates/nt-core-capability-tree/{evolution,market}.rs` 等）。
提交后**必须** `git show --stat HEAD` 逐条核对文件清单，并 `git log -S` 查归属
（`LESSONS-2026-10-08` L9：`--only` 挡不住别人把你扫进他的 commit）。

**未提交**（用户未要求提交）。⚠️ 主树 68+ 处未提交，本会话占 17 个。

### ③ 是否弃用
**不弃用**，但**第 4 批处于「已编译、已过 check、测试未跑」状态** —— 补完 §2 即可收掉。

---

## 4. 门记录（2026-10-09 实测，R-SCAN-3）

| 门 | 结果 | 备注 |
|---|---|---|
| `cargo check -p neotrix --lib --bins --tests` | **RC=0** | 第 4 批修复了 3 条编译错误（`Default` derive、`negative_components` 归属、match 分支类型） |
| `cargo test -p neotrix --lib` | 13,752 绿（第 4 批前） | ⛔ 第 4 批后未跑 |
| `nt_lock_audit.py neotrix-core/src` | **0 处** | |
| `check-layer-deps.sh --strict` | **PASS 0 new** | ⚠️ 报 12 known（clean-HEAD 基线 13，脏树少算）—— 只取「0 new」 |
| `check-feature-gates.sh` | ⛔ **未跑** | 因第 4 批改了 `Cargo.toml` —— **接手后必跑** |
| `nt_affected_gates.py` 自测 | rc=0 / 3 / 0 / 4 四项 | 含 `--strict` 漏映射必红的反身检查 |

### 本会话出现的失败（全部已定性，非遗留缺陷）
1. **12 条测试失败 = 断言写错**，非实现错（3 类，见 LESSONS L3）。
2. `test_d4_merge_multi_sheet_dedup` 偶发失败 —— **不是本会话引入**：
   该文件无人改动、单独跑通过（RC=0）、向共享临时目录写 xlsx ⇒ **并行下 flaky**。
   修法（未做）：改用 `tempfile::TempDir` 而非共享路径。
3. 4 条编译错误：3 条在第 4 批（已修），1 条 `MissReason` 缺 `Hash`（已修）。

---

## 5. 下一窗口的注意事项

1. **⛔ 第 4 批先补验证再提交**（§2）。
2. **⛔ 被接线的类型，先确认哪个同名类型在生产跑** —— 本轮 4 次，仓库已记 3 次（LESSONS L2）。
3. **⛔ `QuantumRegister::publish` 必须同源覆盖** —— 改回追加会制造虚假共识、杀死冲突检测（L6）。
4. **⛔ `CommitGate::commit` 不能拿 `score_before` 当 CAS 基准** —— 会把门楔死（L7）。
5. **⛔ `SearchMissLedger::record` 对 `NotTask` 必须不落盘** —— 首版存了，与自身文档打架（L4）。
6. **`nt_affected_gates.py` 若接 CI 必须带 `--strict`**；「门没进 workflow」≠ 死门（Makefile 也是接线面，L5）。
7. **磁盘**：`.worktrees/*` 26.6G（target 26.2G）⇒ `nt_worktree_gate.sh clean` 零风险；
   `prune` 前确认那 2 个带改动的 worktree 不是他窗在用。

---

## 6. 相关文件索引

| 用途 | 路径 |
|---|---|
| 吸收台账（四批全记录） | `docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md` |
| **后续建议 TODO（P0–P3）** | `docs/architecture/ROADMAP-ABSORPTION-NEXT-2026-10-09.md` |
| **经验归档（L1–L7）** | `docs/architecture/LESSONS-2026-10-09-refusing-delivery.md` |
| 前批交接 | `docs/sessions/2026-10/handoff-search-miss-2026-10-09.md`、`…-quantum-sharing-…`、`…-commit-gate-…` |