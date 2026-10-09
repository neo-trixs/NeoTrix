# handoff · 2026-10-09（第三批）· 检索面接通 + 未命中账本

> 承接 `handoff-quantum-sharing-2026-10-09.md`（第二批）。
> 本批：用户「继续后续未实现的」⇒ 先修第二批 §9.1 判定的**前置**（检索面未接线），再挂账本。
> 入库记录：`docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md` 第三节（§10–§13）

---

## 1. 收工自查（AGENTS.md §1）

### ① worktree 去向
**本会话未创建任何 worktree。**

### ② 未提交改动 —— 本批 3 个文件
```
 M neotrix-core/src/entry/headless.rs                 /skills 从桩变真 + 账本接线
 M neotrix-core/src/l5_cognition/mod.rs               声明 nt_core_search_miss
?? neotrix-core/src/l5_cognition/nt_core_search_miss.rs   新增（未命中账本）
```

⇒ **未提交**。连同前三批共 **10 个文件**，收掉时（⛔ 禁 `add -A`，主树有他窗改动）：
```sh
git commit --only \
  neotrix-core/src/entry/headless.rs \
  neotrix-core/src/l5_cognition/mod.rs \
  neotrix-core/src/l5_cognition/nt_core_search_miss.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/nt_quantum_register.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_optimize_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/pipeline/nt_core_stages.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/loop_impl/core.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/mod.rs \
  scripts/ops/nt_affected_gates.py \
  docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md \
  -m "feat(retrieval): 接通 /skills 检索面 + 未命中账本 + 共享量子态 + 提交门"
```

### ③ 是否弃用
**不弃用。** RC=0、13,752 测试全绿、三道闸齐。

---

## 2. 门记录（2026-10-09 实测）

| 门 | 结果 |
|---|---|
| `cargo check -p neotrix --lib --tests` | **RC=0** |
| `cargo test -p neotrix --lib nt_core_search_miss` | **18 / 0** |
| `cargo test -p neotrix --lib`（全量） | **13,752 passed / 0 failed / 38 ignored**（第二批 13,734 **+18**，精确等于新增测试数） |
| `nt_lock_audit.py neotrix-core/src` | **0 处** |
| `check-layer-deps.sh --strict` | **PASS 0 new**（⚠️ 报 12 known；clean-HEAD 基线 13，脏树少算 —— 只取「0 new」） |
| `nt_affected_gates.py` 跑自己改动 | rc=0，产出 12 条门 |

---

## 3. 下一窗口注意事项

1. **⛔ `record()` 对 `NotTask` 必须不落盘。** 首版把它存了，与模块文档「不该记账 —— 那是噪声」打架。
   `classify` 仍要给 `NotTask` 结论（分类完备），`record` 才丢弃（记账有选择）。
   两条测试分别钉住：噪声会让排行被刷满；`Scope` 被当成 `Gap` 会驱动系统去接入**已存在**的能力。
2. **`SearchMissLedger` 声明在 REPL 循环内**，不是命令处理函数内 —— 挪进函数会让
   `/skills gaps` 永远看到空账本。
3. **`QuantumRegister::publish` 必须同源覆盖**，不得改回追加（虚假共识）。
4. **`nt_affected_gates.py` 若被 CI 采用必须带 `--strict`**；「门没进 workflow」不等于死门（Makefile 也是接线面）。

---

## 4. 未做 / 待办

### 4.1 外部源多因子评分信号接入层（唯一剩余项）
评分**形状**已在第一批落进 `CommitPolicy` / `decide`；缺「把候选仓信号喂进去」那层。
**阻塞点**：需先定输入来源 —— GitHub API / 抓取 / 人工标注，三者成本与可靠性差异很大。
无消费方指定输入时实现即投机。

### 4.2 `SearchMiss` 未接 DB 持久化（有意为之）
【实测】`entry/` 无标准 KB 连接获取入口，`value_gate.rs:362` 的「传 `&Connection`」约定在 CLI 侧无 conn 可传。
`persist` / `top_gaps_persisted` 已实现并测试（内存 sqlite + `schema_initialize`），留给有连接的调用方。
⇒ 若日后给 CLI 开 KB 连接，把内存账本换成 kv_store 即可，无需改分类逻辑。

### 4.3 一条**不属于本批**的 flaky 测试（记录在案，未修）
`l1_action::nt_file_ability::tests::test_d4_merge_multi_sheet_dedup`
全量并行跑时偶发失败（`files_processed` 得 1 期望 2）。
【实测】该文件无人改动、上一轮通过、单独跑通过；它向共享临时目录写 xlsx ⇒ **并行下 flaky**。
若反复出现，应改成用独立临时目录（`tempfile::TempDir`）而非共享路径。

### 4.4 磁盘
`.worktrees/*` 合计 26.6G（target 占 26.2G）⇒ `nt_worktree_gate.sh clean` 可零风险回收；
`prune` 前须确认那两个带改动的 worktree 不是他窗在用。