# Handoff：4B 提速定稿 + 9B 质量档 + EfficientThink intake（2026-10-15）

## 1. 本会话交付（提交 `dbfe9d2f8`，4 文件，+410/-10）

- `crates/neotrix-neobot/src/nt_llama.rs`：4B 提速（`--ubatch-size`/`--threads-batch`
  下发、P 核探测 `apple_perf_cores`、KV 分档 q8_0/q4_0、扁平 b512/ub512、
  `parallel==1` 锁、6 条回归锁、9B 实测行入注释）。
  关键转折：M5 本机 `llama-bench` 实测推翻上游引用（大 b/ub 反慢 7~18%，
  DeltaNet per-token 机理）；t4≥t8（+1~6%）；KV 打平按质量选。
- `models/training/eval_full.py`：I3 `--length-aware`（M2 奖励表离线化，
  stdlib-only，PPL 原路零触碰）+ `--selftest`（/tmp 变异探针见红）+ ab 8 样本 smoke。
- `docs/architecture/ABSORPTION-EFFICIENTTHINK-ANTISTALL-2026-10-15.md`（新建）
  + tasklist §B4：I3✅落地 / I1❌spike 否决（生产模式零重推签名）/ I2📋路线图。
  nerkyor Q8_0 出局（27G 装不下 + GPQA 171 最低）；MTP 挂件说已澄清。
- 9B-Q4_K_M：bench（pp507/tg14.64/pp4096=266）+ E1–E3 绿，质量档**有条件转正**；
  E4 长检因服务中断未跑，挂起；默认仍 4B。

## 2. 验证状态（诚实版）

- `cargo check -p neotrix-neobot --all-targets` ✅（仅既有 warnings）
- `cargo test -p neotrix-neobot --lib nt_llama` 17/17 ✅（终版代码；后两次提交仅注释改动）
- `eval_full --selftest` ✅ + smoke ✅；PPL 原路（`--help`/缺参）无损
- bench/服务实验：真机对照矩阵完整（4B 6 组 + 9B 3 组 + 前缀缓存 812→51 + spike 3 探针）
- ⛔ 未跑：`cargo xl` 全量（`cargo test -p neotrix --lib`）—— 他窗 `nt_surface.rs`
  E0716 曾阻塞全 crate test target（他窗自修，我零触碰）；`cargo clean && cargo build`
  双遍未跑（非跨层结构改动，单 crate check+test 已覆盖）。

## 3. 待办（接手即做）

1. E4 补跑：起 9B 服务（shipped flags，ctx 131072）+ `/tmp` 探针已删，需重建
   （700 段文档问 700/699，约 5 分钟），过则 9B 完全转正。
2. 全量 `cargo test -p neotrix --lib` 重跑一次（确认他窗后续改动无交叉影响）。
3. I1 契约层预算守卫、compaction backend TBD：均为另立项 intake，非本批。

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
```

| worktree | 用途 | 去向 |
|---|---|---|
| （无） | 本会话未开 worktree | — |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `nt_llama.rs` 等上述 4 文件 | 本会话全部改动 | ✅ 已提交（`dbfe9d2f8`，`git log -S` 三探针自查归属干净） |
| 其余工作树改动（他窗 WIP，如 `nt_surface.rs` 等） | 非本会话 | ☐ 未碰，留原样（归属他窗；`nt_surface` E0716 他窗自修） |

### 8.3 门状态

- `nt_worktree_gate.sh check`：worktree 0 个；通用 ⛔ 行是模板话术（指未提交改动风险），
  本会话改动已全部提交。
- 提交前 `cargo xl`/`cargo check -p neotrix --lib`：☐ 否（见 §2 诚实版；跑的是
  `cargo check/test -p neotrix-neobot` 子集 + 真机 bench）。
- 他窗归因记录：`nt_surface.rs:854` E0716 取证为他窗 WIP（mtime 晚 223s，
  SurfaceOp 新功能），由他窗自行修复；我未触碰该文件。归因成立，无需纠正。
