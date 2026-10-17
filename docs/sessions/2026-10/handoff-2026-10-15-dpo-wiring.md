# Handoff — P0-DPO 四环接通（2026-10-15 第五窗）

## 提交

`fde135c09`（4 文件，+242/-41）：写侧 Lesson＋词表单源＋读侧收敛＋增量落盘。
诊断见上窗问答（四环断裂表）；本件只记执行与验证。

## 改动清单

| 文件 | 改动 |
|---|---|
| `nt_crystal_dialogue.rs` | `record_outcome` 终态失败记 `Lesson`；`NT_DIALOGUE_DOMAIN` 常量三处同源；`dpo_eligible` 谓词抽取（与旧严格版逐条一致）；`test_production_written_lesson_joins…` |
| `nt_crystal_smelter.rs` | `dpo_samples` 增量字段＋`seen_dpo` 跨轮去重；`dpo_pairs` 总数口径不动；`reported_per_cycle` 扩展（内容＋第二轮增量为 0） |
| `plugins/nt_train_export.rs` | `dpo_lines` 改吃 `dpo_eligible`（删跨域兜底）；`dpo_row` 行格式；seeded 改同域足长；`test_dpo_rejects_cross_domain_no_fallback` |
| `bin/nt_crystal_smelter.rs` | 结算 `dpo_samples` append 到 `crystal_root/dpo_pairs.jsonl` |

## 验证（隔离 worktree，HEAD＋本窗 4 文件）

- `cargo test -p neotrix --lib nt_crystal`：**401/0**（396 基线＋P0-1 三条＋本窗两条）。
- bins：smelter 6/0、verifier 4/0。
- 变异三杀各红其一（杀 Lesson 写入／谓词恒真／去重关闭），恢复即绿。
- 主树当时不可验：他窗未提交 WIP（hub 活跃编辑＋traffic 未跟踪文件测试错）
  ＋ HEAD 提交态 E0609/format! 旧错。scratch 另借他窗 `nt_core` WIP 与两行
  format 同类修正**仅为编过 neobot 依赖**（不提交、不影响 crystal 断言）。
- 门：lock 0 可疑；新增代码零 unwrap/expect；layer/naming 沿用本窗早前 PASS
 （本提交零层间引用变更）。

## 遗留（顺延）

- R1 真机拦码：仍待主树转绿（属主：neobot 窗；语料 `/tmp/nt-intercept-sample/`；
  配方见 `handoff-2026-10-15-full-plan.md` §三 R1）。
- P0-shield 书面确认：需 shield 窗签字（合规债）。
- P1-molt 删除执行面／P1 注入测试：未做（本窗只做 P0-DPO，要我继续就说）。
- `dpo_lines` 全量格式 vs `dpo_row` 增量格式：键相同（chosen/rejected/domain），
  上下文丰度不同（全量含 problem/result/takeaway），有意为之，注记在函数文档。

## 收工自查

- [x] 4 文件动手前 `mmin -10` 全 0；他窗活跃文件零触碰
- [x] 变异探针在 scratch，与主树无关；scratch worktree 已 `remove --force`
- [x] 提交后重验：符号在树里、行数吻合、`git log -S` 归属唯一、工作树零残留
- [x] 改 `.rs` 后 `nt_lock_audit.py` 重跑（0 可疑，非沿用）
