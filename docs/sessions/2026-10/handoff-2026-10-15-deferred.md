# Handoff — 顺延执行（AI 方式）：注入测试＋molt 执行面＋hooks 旧径＋shield 包（2026-10-15 第六窗）

## 提交（本窗，顺序）

| 提交 | 内容 |
|---|---|
| `563c72fe8` | P1-molt 删除执行面＋P1 注入测试去 ignore＋bin 接线（3 文件） |
| 本窗待提交 | hooks 旧径 5 处＋pre-push 接 merge-ready＋shield 审批包＋本件 |

## 一、P1-molt 删除执行面（缺口关闭）

- 内核 `MoltApply::apply`（纯函数）：空批准 no-op／超 32 整批拒／按值 id 删。
  测试 3 条（只删批准／超限整批拒／过期 id 记 kept）。
- bin `--molt-apply`/`--molt-max`（默认关，缺省 8）：重扫同 floor、取最弱前 N、
  删后落盘。parse 测试 2 条。
- 验证：隔离 worktree 452/0（molt 3 条点名）＋ bin 7/0。

## 二、P1 注入测试（去 ignore）

- `TrainingCycleConfig.fail_test_stage` 开关（默认 false 零变更）；
  `test_failure_skips_absorb` 重写三断言（absorb.is_none＋skip_reason＋success false）。
- 主树实测 6/0（当时的树）。

## 三、R1 真机结果（模型端连续两次故障，诚实记录）

- `--verify` 全链路无崩；Lesson 生产写入活着（2 条，category=dialogue ✓）；
  DPO对0 如实（无成功可配）；Episode 置信 0.00 如实落盘。
- **附带发现（P1 诚实缺口，未修）**：模型全炸＋空文自动批准 ⇒ 状态记 Converged
  （0.00 置信）。数据诚实但标签慷慨；改 `resolved` 语义影响全窗行为，
  交 owner 定（配方：空文批准不计 audited）。
- 拦截实证与 DPO 配对仍待模型恢复（语料＋配方就绪）。

## 四、hooks 旧径（第 5 次搬迁遗留，同类）

- `pre-push` 3 处执行径＋1 处注释＋`prepare-commit-msg` 2 处：`scripts/`→`plugins/scripts/`。
  未激活 hooks 的机器无感；激活了的机器推送会被误拦（127→fail-closed）。
- 另：`pre-push` 接入 `merge-ready --light`（推送级执行本窗 P0-2 门；cargo 重活仍走手动全量）。
- 副产品验证：接入后 --light 即红 —— **命名门抓到他窗 staged 新文件 `skill_renames.rs`
  无 nt_ 前缀（1534>1533）**。门活着，债主是 `451e438fc` refactor 系（ staged 未提交，
  不能碰，只能报）。修法：改名＋改引用，交该系属主。

## 五、P0-shield 审批包

`docs/architecture/SHIELD-REVIEW-REQUEST-code-verify-2026-10-15.md`：
威胁×处置×测试三列对照＋4 条残余风险＋二选一结论栏。shield 回填即生效。

## 六、验证与归属

- 本窗改动：`training_cycle.rs`/`renew.rs`/`bin smelter`（已提交 `563c72fe8`）＋
  hooks 2 文件＋shield 包＋本件。`dialogue.rs` 的 ralph-loop WIP 未碰；
  `nt_dsh_verify.rs`/`skill_renames.rs` 等他窗文件未碰。
- 变异：molt 三测试天然覆盖（空/超限/过期三分支）；training 注入开关关时旧行为不变
  （默认 false，`run_full_cycle` 原断言仍绿）。
- 主树当时对话文件被他窗 brace 错挡住 ⇒ 全量验证走隔离 worktree
  （HEAD＋本窗文件＋他窗 nt_core WIP＋format 同类修正，均记账，零提交）。

## 七、收工自查

- [x] 动手前 6 文件 `mmin -10` 全 0（dialogue 例外 ⇒ 未碰，改走隔离验证）
- [x] 中途发现 dialogue 被覆盖先取证（diff 归属＋HEAD 对照），未误报"我的代码丢了"
  —— 后证实 A-D 早提交，我的未提交文件全在
- [x] 变异探针在 scratch；scratch 已收；管道 `$?` 一律直读文件
- [x] 改 `.rs` 后 lock 重跑（0 可疑）；新增生产代码零 unwrap/expect（测试内沿用既有风格）
