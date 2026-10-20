# 交接：LayerFS 1.0.0 机制吸收 — 持久化检查点 + undo（2026-10-22）

窗口：吸收 `Ephemeral-AI-Lab/layerfs` v1.0.0 的核心机制，补上我方「工作区语义空壳」缺陷。

## 1. 做了什么

上游 0.1.7 已于 2026-10-21 记过一次吸收账（`docs/architecture/absorption/ABSORPTION-LAYERFS-2026-10-21.md`），
但**只取了词汇没取行为**：`nt_cas` 是内存 `HashMap`、`nt_layer_stack` 每 turn 重建、
`EphemeralWorkspace::commit` 只存 `format!("{} mutations", n)` 字符串、`record_mutation` 的
old/new hash 槽位永远是 `None`。本轮把这三条真接到生产。

### 新增

| 文件 | 内容 |
|---|---|
| `neotrix-core/src/l0_substrate/nt_checkpoint.rs`（新，约 640 行） | `CheckpointStore`：落盘内容寻址对象（`~/.neotrix/cas/objects/ab/<rest>`，tmp+rename 原子写，读时重算 SHA-256 ⇒ 不符报 `Tampered`）+ `checkpoints`/`branches`/`cas_objects` 三表 + **分支头 compare-and-swap**（`UPDATE ... WHERE head = ?`，`changed==0` ⇒ `Conflict` 且事务回滚）+ `restore`（before 树写回，**带 after 守卫**：当前内容不等于 after ⇒ `skipped_changed` 不覆盖） |
| `neotrix-core/src/entry/undo.rs`（新） | `nt checkpoints [-n N] [--json]` / `nt undo [ID]` |

### 改

| 文件 | 改动 |
|---|---|
| `l0_substrate/nt_cas.rs` | 抽 `pub fn hash_bytes`（完整 SHA-256 64 字符）；`compute_hash` 改调它。**摘要从 16 字符提到 64**（落盘对象十万级，16 字符碰撞面不可接受；CAS 无历史落盘格式 ⇒ 零兼容代价） |
| `l0_substrate/mod.rs` | 注册 `pub mod nt_checkpoint;` |
| `l1_action/nt_io/nt_ephemeral_workspace.rs` | 字段 `stack: LayerStack` → `store: Arc<CheckpointStore>`；`record_mutation(path, new_content)` 记**真实哈希对**（before 懒捕获 = turn 前状态，after = 工具后读文件字节）；`commit` 返回 `Result<String, CheckpointError>` 并写 before/after 两棵树；新增 `undo`、`new_with_cwd`；分支名带 uuid 后缀（并发 CAS 不互顶） |
| `nt_io_agent_loop/nt_loop_types.rs` | 加 `cwd: PathBuf` + `checkpoint_store: OnceLock<Arc<CheckpointStore>>` |
| `nt_io_agent_loop/nt_loop_handle.rs` | `new()` 初始化上述两字段（`cwd` = 进程 cwd） |
| `nt_io_agent_loop/nt_loop_core.rs` | `begin_turn` 懒加载 `CheckpointStore::open_default()`，用 `new_with_cwd(..., self.cwd.clone())`；`finish_turn_workspace` 忽略 commit 错误（失败不阻断 turn） |
| `nt_io_agent_loop/nt_loop_step.rs` | `record_workspace_mutation` 工具成功后读 `self.cwd.join(path)` 取 after 字节 |
| `l6_meta/nt_core_self/evolution_loop/nt_actor.rs` | `experiment_workspace` 用 `CheckpointStore` 替代 `LayerStack::new("main")` |
| `entry/mod.rs` + `main.rs` | 挂 `mod undo;` + `Checkpoints`/`Undo` 子命令与 dispatch |
| `bin/nt_rsi_cycle.rs` | 修既有 format bug：占位符 8 个 vs 参数 9 个（多出的 `n_momentum` 参数），补一个 `{}` |
| `docs/architecture/absorption/ABSORPTION-LAYERFS-2026-10-21.md` | 追加 §8：1.0.0 信号刷新（0.1.7→1.0.0 / 3998→4042 commits / 1.1k→1.7k stars）+ 三条新机制（04 递归 fork、09 `.lww`、10 大文件小改）+ 逐条落点对账 + 与上游差异 |
| `TODO.yml` | 新增 `layerfs-recursive-fork-scoring`、`layerfs-lww-conflict-rules` 两条待办；`total_items` 163→165 订正 |

## 2. 门记录（2026-10-22 19:45 前后）

| 门 | 结果 |
|---|---|
| `cargo check -p neotrix --lib` | **0 errors**（他窗在途文件反复破过一次，已恢复） |
| `cargo test -p neotrix --lib nt_checkpoint` | 10/10 pass |
| `cargo test -p neotrix --lib nt_cas` | 7/7 pass |
| `cargo test -p neotrix --lib nt_ephemeral` | 7/7 pass |
| `cargo test -p neotrix --lib agent_loop` | 29/29 pass（含 `test_turn_commits_ephemeral_workspace_with_file_mutations`） |
| `cargo test -p neotrix --lib` 全量 | 14927 passed / **3 failed**，三条**均非本方改动**：① `nt_game::mcp::test_registry_tool_count`（9≠7，HEAD 版 123d23b26 加了两个工具没改测试）② `nt_crystal_core::test_cross_cocoon_duplicate_ids_are_rekeyed`（重键后仍重号，既存）③ `nt_core_self_test_integration::test_all_have_names`（AGENTS.md 15271 字符 > 帽 14000，已登记 TODO `harness-always-on-cap-exceeded`） |
| `check-layer-deps.sh --strict` | PASS，0 violations |
| `nt_lock_audit.py` | 0 可疑处 |
| `nt-no-star-noise.sh` | 本方改动文件 0 命中 |
| `nt_absorption_evidence_gate.py --strict` | 2 条新增违规，**均不在本方文档**（TRENDSHIFT-MOMENTUM / SUGGESTION8） |
| `nt_molt.py --check` | OK 165 条在账 |

## 3. 未做 / 诚实边界

- **FUSE / Linux daemon / 容器运行时**：不取。macOS + cargo 增量；上游自己测出容器内顺序写只有 0.31×。
- **CDC / rope extent / pack+zstd**：不取。语料/文档规模下收益 < 复杂度。
- **04 递归 fork + 打分留最优**、**09 `.lww`**：设计已写进 TODO（见上），本轮不实现。
- **Commit 粒度**：上游整树快照；我方是本 turn 触碰路径的增量集（两棵 `path -> hash` 树）。不是整仓树，restore 只回退这些路径。
- **GC**：不提供（同上游「Store only grows」）。`~/.neotrix/cas` 会单调增长，需要时按 `cas_objects.ref_count` 清理。
- **`nt undo` 的 cwd 语义**：`AgentLoop.cwd` 在 `new()` 时锁定为进程 cwd；agent 若通过工具 `cd` 到别处，检查点记录的仍是初始 cwd。触发条件：出现「工具切目录后 undo 写错位置」的真实事故，再改成随工具 cwd 走。

## 4. 收工自查（模板 §8 必填）

- [x] `nt_worktree_gate.sh check` 已跑：主树 45 处未提交（含他窗 WIP）；5 个 worktree 合计 2037M；本方未新建 worktree（用过的 `nt-head-check` 是 HEAD 对照临时树，已在 `/private/var/folders/.../opencode/` 下，非仓内）。
- [x] 本方没有需要 prune 的 worktree。
- [x] 交接件已写（本文件）。
- [x] **本轮未提交**：主树混有他窗在途改动（`nt_shield_stealth_net/*`、`nt_memory_embed.rs`、`nt_core_recursive_harness.rs`、`neobot.rs` 冲突态 UU 等），按共享工作树纪律须逐文件确认纯归属后再提交。本方声明清单见 §5。
- [x] 「他窗/环境问题」归因已逐条取证（`git status` 无本方路径 + `stat` mtime + 测试失败点不在本方文件），未凭印象下结论。
- [ ] stamp：见下方命令。

## 5. 本窗声明清单（提交时用）

```
neotrix-core/src/l0_substrate/nt_checkpoint.rs
neotrix-core/src/l0_substrate/nt_cas.rs
neotrix-core/src/l0_substrate/mod.rs
neotrix-core/src/l1_action/nt_io/nt_ephemeral_workspace.rs
neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_types.rs
neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_handle.rs
neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs
neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs
neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_actor.rs
neotrix-core/src/entry/undo.rs
neotrix-core/src/entry/mod.rs
neotrix-core/src/main.rs
neotrix-core/src/bin/nt_rsi_cycle.rs
docs/architecture/absorption/ABSORPTION-LAYERFS-2026-10-21.md
TODO.yml
docs/sessions/2026-10/handoff-layerfs-1.0-checkpoint-2026-10-22.md
```

提交命令（共享 index 安全路径）：

```sh
bash plugins/scripts/ops/nt_commit_safe.sh \
  --declared /tmp/nt-layerfs-declared.txt \
  --message "feat(checkpoint): LayerFS 1.0.0 机制落地 — 落盘 CAS + 分支头 CAS + 每 turn 检查点 + nt undo"
```

⛔ 提交后必须 `git show HEAD:TODO.yml | grep -c 'layerfs-recursive-fork-scoring'` 台账生存检查
（本窗新增条目须仍在 HEAD）。

## 6. 下一窗优先事项

1. `layerfs-recursive-fork-scoring`（04）：检查点库加 `fork/score/prune`，进化实验迁离 git worktree（曾 28G）。
2. `layerfs-lww-conflict-rules`（09）：声明式「永不该冲突」文件表 + 决策落进检查点。
3. 清掉三个既存红测试（game mcp 工具数、crystal 重键、AGENTS.md 超帽）。
4. `nt undo` 的 cwd 语义（见 §3）。
