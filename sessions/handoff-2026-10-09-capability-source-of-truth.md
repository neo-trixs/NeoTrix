# Handoff — 能力真源收敛（S1/S2）+ 外部吸收（openui/showcard）

- **窗口**：2026-10-09 上午–下午
- **分支**：`feat/multi-agent-absorb-2026-10-08`（**共享分支**，多个会话同在此分支）
- **交接对象**：接手「能力真源收敛」后续切片的人

---

## 1. 一句话状态

S1 全链完成、S2 完成 3/6、派发面门���已补但**零生产消费且下游未验证**；
S3（planner 接线）**刻意未开工** —— 前置未满足，接了是返工。

---

## 2. ⛔ 接手第一件事（未验证项）

`d70a64bb`（`spine::dispatch` 门面）**没跑完下游回归** —— 跑测试时被并发
cargo 锁阻塞、被中断。

```sh
cargo test -p neotrix-neobot --lib        # 本轮从未在门后面板之后跑完
```

已验证的只有：`nt_core_capability_tree --lib` **108 绿**（含新增 3 条门面测试）。

⚠️ 该 commit 是**零生产消费的新增函数**，理论不改既有 API，但仍请自行确认。

---

## 3. 本次会话提交清单（13 个）

| commit | 内容 | 备注 |
|---|---|---|
| `7234ebd5` | web_fetch 补 SSRF 私网/回环门 | 吸收 showcard §4.3 |
| `a60bfa2d` | 流式参数截断回收 `nt_partial_json` | 吸收 openui `autoClose` |
| `3c321979` | R-GATE 纪律 + `nt_unwired_check` | ⚠️ 判据后返工一次 |
| `6063c772` | 判据返工（配对+括号平衡） | 三版才收敛 |
| `deed8d10` | ADR 真源收敛裁决 | ⚠️ §2.1 后纠正 |
| `304c6861` | 纠正「planner 读错容器」 | 实为一直读 spine |
| `4317c11c` | 代码级 TODO S1–S4 | 13 处 file:line 已核 |
| `f10e9aab` | TODO.md 入口指针 | |
| `a9a0d184` | LESSONS 取证粒度纪律 | 8 次误判的共同根因 |
| `dcaed30e` | §17.11 + AGENTS 索引 | |
| `46db8ec9` | **S1.1** ManifestEntry 扩字段 | |
| `0cdc6933` | **S1.2** `sync_node_into_spine` | 落点与 TODO 写的不一样 |
| `46458552` | **S1.3** 登记带清单元数据 | 刻意不改签名 |
| `b69afe01` | **S1.4** 播种接入同步 | 打通 S1 全链 |
| `dd1f7f14` | **S2** 上架面口径统一 3/6 | |
| `d70a64bb` | **S2.5** `spine::dispatch` 门面 | ⛔ 零消费·下游未验 |
| `3d3e4524` | TODO 回填进度 | |

---

## 4. 代码改动清单（全部已入库）

| 文件 | 改了什么 |
|---|---|
| `crates/neotrix-neobot/src/nt_partial_json.rs` | **新增**（截断回收，13 测试） |
| `scripts/ops/nt_unwired_check.py` | **新增**（零消费者报告器） |
| `docs/architecture/ADR-CAPABILITY-SOURCE-OF-TRUTH-2026-10-09.md` | **新增** |
| `docs/architecture/LESSONS-2026-10-09-assertion-granularity.md` | **新增** |
| `docs/architecture/CAPABILITY-SOURCE-OF-TRUTH-TODO-2026-10-09.md` | **新增**（活文档） |
| `crates/neotrix-neobot/src/nt_web.rs` | SSRF 门 + `ssrf_host` + 3 测试 |
| `crates/neotrix-neobot/src/nt_http_engine.rs` | `decode_tool_call` 接回收 |
| `crates/nt-core-capability-tree/src/market.rs` | `ManifestEntry` 扩 3 字段 + 7 条填充 + 3 测试 |
| `crates/nt-core-capability-tree/src/dispatch.rs` | `sync_node_into_spine` + 登记带真元数据 + 11 测试 |
| `crates/nt-core-capability-tree/src/spine.rs` | `dispatch` 门面 + 3 测试 |
| `crates/neotrix-neobot/src/nt_capability_registry.rs` | 播种同步 + 2 处口径迁移 + 被拒暴露 + 4 测试 |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | 1 处口径迁移 |
| `RUST-STANDARDS.md` | 新增 §17.10 / §17.11 |
| `AGENTS.md` / `TODO.md` | 索引与指针 |

---

## 5. 环境侧改动（**非代码，需留意**）

### 5.1 `core.hooksPath` 已修复

曾被指向 `/var/folders/.../T//nt-delprobe.pnG11W/hooks`（**不存在的目录**）
⇒ git 静默跳过 pre-commit 门 ⇒ **本会话早先 10 个 commit 全部绕过门**。
已 `git config --unset core.hooksPath` 修复，并双向验证（违规名 rc=1 拦截 / 合规名 rc=0 放行）。

⚠️ **该目录名带 `delprobe`，疑为某会话的删除探测实验残留。**
若那个会话仍在跑，**它可能再次设置此配置**。

### 5.2 未处理的相邻风险

1. **共享工作区活跃**：本轮多次撞见其他会话在写
   （`nt_surface.rs`、`nt_act_trade/capability_registry.rs`、`evolution.rs` 均见未提交改动）。
   `.worktrees/` 下另有 6 个 worktree。⇒ **提交一律用 `git commit --only <路径>`**。
2. **`a60bfa2d` 混入了 lib.rs 里他窗的 18 行**（wecom 门控 11 + nt_surface 注册导出 7）。
   `--only` 是**按路径取整文件**，无法只取其中 1 行。已在该 commit message 标注归属。

---

## 6. 后续核心 TODO（优先级排序）

### P0 — 接手即刻

| # | 事项 | 命令 / 判据 |
|---|---|---|
| 1 | **验证 `d70a64bb`** | `cargo test -p neotrix-neobot --lib`（本轮未跑完） |
| 2 | **确认 hooksPath 未被重设** | `git config --get core.hooksPath` 应为空 |
| 3 | 跑三道闸 | `nt_lock_audit` / `cargo check --all-targets` / 命名门 |

### P1 — S2 收尾（派发面 2 处）

| # | 位置 | 改为 |
|---|---|---|
| 4 | `crates/neotrix-neobot/src/nt_agent.rs:2081` | `dispatch::dispatch` → `spine::dispatch` |
| 5 | `neotrix-core/src/bin/nt_crystal_serve.rs:562` | 同上 |

⚠️ **口径差异**：`spine::dispatch` 只查脊柱，`dispatch::dispatch` 查 Table。
登记顺序竞态下会从「找到实现」变 `Ok(None)` ⇒ **调用方必须 fail-closed**
（两处调用点都已检查 `None`，但值得复核）。

### P2 — S4 清理（做完 P1 才做）

| # | 事项 | 判据 |
|---|---|---|
| 6 | 删 `dispatch::sync_spine_into_dispatch` | 收敛后脊柱是超集，反向同步无意义 |
| 7 | 删 `dispatch::Table` + `register_dispatcher`/`is_registered`/`dispatch` | **删前必须**跑 `nt_unwired_check.py` 确认零命中（AGENTS 记过 3 次「导出≠调用」事故） |

### P3 — S3 接线（**行为变更，最后做**）

把 `planner::project_tools` 接进 `nt_http_engine::tool_schemas`。

⚠️ 两个必须先知道的前提：
1. `project_tools` **已经读 spine**（`planner.rs:238`），不是改容器，是**纯接线**。
2. **净收益仅限 3 个可执行能力** —— 另 3 个 `DeclaredOnly` 无 schema
   （无适配器⇒无从取证，`market.rs` 有测试锁死不可填）。
3. 这是**行为变更**：模型每轮看到的工具面从 1 个 `capability_invoke`
   变成 N 个能力工具 ⇒ 弱模型可能**更差**。建议先做 A/B 或至少小样本对比。

---

## 7. 本轮的方法论产出（已入库）

`RUST-STANDARDS.md §17.10`（R-GATE）+ `§17.11`（R-GRAN）+ LESSONS 档。

**若只记一条**：`R-GRAN-1` —— 「X 没人调用」与「X 是缺口」是两个粒度的断言。
本轮据此**推翻了自己两次**：先误判 `sync_spine_into_dispatch` 是缺口（读调用点
没读函数体），又误判 planner 读错容器（没核对签名）。

**两条被实现证伪的计划断言**（已写进文档，避免下一个人重踩）：
- ADR §2.3 的「能力市场消失」风险 —— `executability()` 根本不查 license/version
- TODO S2.0 的「差分测试必然失败」 —— 实测两套口径完全同集

---

## 8. 收尾自查

- [x] 我的改动**全部已提交**，无遗留未提交文件
- [x] 每个新测试都做过**变异验证**（注入缺陷 → 确认变红 → 还原）
- [x] 改过 `.rs` 已重跑 `nt_lock_audit`（0 命中）
- [x] 门记录带核实时间，且**未验证项如实标注**（`d70a64bb`）
- [x] 未删任何活代码；未动 `git config` 以外的共享状态
- [x] 未覆盖他人改动（`a60bfa2d` 的 lib.rs 混改已在 message 声明）
- [ ] ⛔ `d70a64bb` 的 neobot 下游回归 —— **未验证，接手第一件事**
