# GARBAGE-LEDGER-2026-10-16 — 垃圾分布台账（首版基线）

> 目的：让下次清理不必重勘。结论先行：**本轮可安全删除 0 字节**——可见垃圾
> 皆有主（在途）或动不得（cargo 运行中／untracked 删除不可恢复）。
> 硬删任何一项都会制造事故（删在途＝339 行事故重演；删 target＝打断构建）。
> 本台账只定归属＋清理规则，不动手。

## §0 分布表（2026-10-16 实测，`du -sh`＋`git status --porcelain`）

| 路径 | 体积 | 归属判定 | 清理规则 |
|---|---|---|---|
| `target/` | 41G | 全窗共享构建缓存 | cargo 运行中**禁碰**（R-DISK-1）；无 cargo 时按 R-DISK-4 清 |
| `mutants.out/`＋`.old/` | 103M | 昨日变异测试输出（19:55／21:40），无进程，归属不明 | 创建窗认领；超 7 天无主则删（需复测本行） |
| `plugins/skills/*` 系 | 5.9M | 某窗 skill 树投放，待入库 | 由投放窗 `git add` 入库；不代劳 |
| `.project-map/` | 28M | 需要品（codemap＋增量缓存＋txt），gitignored，可再生 | `make project-map` 重建；不删 |
| `src-tauri/gen/` | 312K | Tauri 生成物 | 随构建再生；不动 |
| `plugins/scripts/probes/` | 104K | 门探针投放 | 同 skills 行 |
| `crates/.../nt_trade_call.rs`＋`migrations/`＋`nt_trade_dual_e2e.rs` | KB 级 | 他窗 TradeCall 在途工作（活跃施工中） | **禁碰** |
| `docs/sessions/handoff-neocode-*.md` ×3 | KB 级 | 他窗交接，待其自提交 | **禁碰** |
| `if`（76B，10-15 14:58） | 76B | 疑似 shell 调试重定向事故，创建者不明 | 创建者自删；他人禁碰（untracked 删除不可恢复） |
| `/tmp` 本窗残留 | 0 | 已清 | — |

## §1 清理纪律（本轮确立）

1. 先分类再动手：**在途／生成物／不明／我的**四类， misc 全部默认归“他窗在途”。
2. untracked 删除不可恢复 ⇒ 非己创建一律不动，哪怕只有 76B。
3. 体积大≠可删：`target/` 41G 但有 cargo 在跑，`mutants.out` 103M 但归属不明——
   两个都不动。**删错的代价永远大于占的空间**。
4. 本台账即“下次清理的基线”：复测时逐行更新归属／体积，超期无主项升级为可删。
