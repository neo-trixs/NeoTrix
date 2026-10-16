# Handoff — 熔炼/迭代窗口 2026-10-15~16（收工）

## 本窗交付

- 外部吸收 12 源（7 GitHub + rakazo 跟进 + humanize + NCM 论文/库 + HybridAgent 库/论文 + Vela + DS-Bot + PolyArch/humanize + HybridAgent？——明细见吸收档×5）。
- 代码落地 11 处：policy 审计三件套、技能 provenance 4 字段、config 未知键警告 + prefer_free 缺臂、
  ReviewFinding 处置五态、compact NewPart 全链路、EvolutionReport Delta 门、skill_gym、route_with_reasons、
  provider 认证 sidecar（42 行全播种 + 4 外网考证 note）、doctor provider-certs 检查、白名单 2 域。
- 单测 36 个（逐名复验记录在各 ITERATION 档）；`cargo check --all-targets` 0 error（末次复绿）；
  `nt_lock_audit` 0 可疑（每次改 .rs 后重跑）。
- 方法论档：CORE-VERDICT-LOGIC（六条常驻裁决逻辑，主人已确认后续按此出裁决）。

## ⚠️ 大事故：他窗 reset + 清理吃掉本窗未提交产物（已恢复）

- 取证：reflog `08:07:31 reset: moving to HEAD~1` + 随后重提交；`git clean` 类操作痕迹：
  507 tracked 删除（` D`，集中 scripts//skills/assets/nt-neocli-rules）+ index 被清空 +
  本窗新文件 `skill_gym.rs` 落盘丢失；本窗 18 落账档一度全部"消失"（后证实为我自查文件名笔误，
  实际在盘——教训：先 `ls` 再定损）。
- 恢复：`git fsck` 找到 staged blob（`b1d39351…`，146 行与终版逐行一致，含 Complement 注释修正），
  已落回原路径；其余 tracked 改动经 marker 普查确认在盘（KNOWN_ACTION_KEYS×4 等）；
  恢复后 `cargo check --lib` 0 error。
- 归因：共享工作树并发清理，他窗操作；未删原判（按收工义务④，本条为书面记录）。

## ⚠️ 归属污染（AGENTS.md 预言命中，两次）

1. 本窗早期工作（policy/skill_doc/config/review 等）被他窗 broad-add 卷入其提交
   （`git show HEAD:config.rs` 含 unknown_keys_in×6；提交信息全是他人任务名）。
   自查命令：`git log -S "KNOWN_ACTION_KEYS" --oneline` 等逐符号追。
2. 反向：`git diff --cached` 曾混入 `ABSORPTION-BATCH16-20`、essence 计划等他人 staged 文件——
   本窗 `git add` 始终显式路径，未动他人文件。

## 当前 staged 未提交（10 文件，待主人决策是否提交）

ITERATION-06/07/08/09、SIM-62、nt_doctor、provider_catalog（42 行表+notes+tests）、
policy（白名单 2 域 + 1 测试）、skill_gym（恢复件）、seed.py。
`--only` 在此共享树下无法隔离同文件他人 hunk（AGENTS.md 实测），提交前须 `git diff` 逐文件确认无他人 WIP。

## 遗留（触发条件在案，非隐藏）

- 41 条有效期：无公开来源，不开工。
- SIM-60/62 + R8 迁移：PROPOSED，条件/阶段已写。
- 4 机制采用待命（try_add_rule/route/open_count/doctor 宿主）：触发条件各见 ITERATION-05。
- R11/R13/R9：已关闭（无挂点，证据在档）。

## §8 收工自查（必填）

- [x] `nt_worktree_gate.sh check`（0 worktree；主树未提交告警已知，见上）
- [x] 本窗开 worktree：无（主树工作）
- [x] handoff 已写；他窗归因书面纠正：初期"EIGHT-SOURCES/SQUEEZE 丢失"为本人文件名笔误，
  原判作废（文件一直在盘），不删原判，特此纠正
- [x] 门记录：lock 0（末次跑）、check 0 error（末次复绿）、单测逐名（各档）
- [ ] 提交：未提交（待主人决策；index 现为本窗 10 文件干净态，无他人混入——已核 `git diff --cached --name-only`）
