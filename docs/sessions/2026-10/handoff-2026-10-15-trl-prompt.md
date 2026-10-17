# Handoff — DPO prompt 键直达 TRL（2026-10-15 第十窗）

## 判据（用户原话：有用都要想办法实现）

- naming 1533：无用（大 churn 零行为价值），永久封存，只保棘轮。
- CI 全分支：已被 pre-push 加法替代，提案 dormant。
- shield 签字：不可自签（分权即意义），默认关故非阻塞，包维持最新。
- DPO 任务粒度→prompt 键：有用。先修"配得准"（`e9138172d`），本窗修
  "接得上"（本提交）—— 两步都是飞轮转起来必需的。

## 提交

`b401d436f`（4 文件，+47/-14）：四元组末位 prompt（=成功侧 problem，
与失败侧 goal 同源）；`dpo_samples`/去重键/`dpo_row`/`dpo_lines`/模块文档
五处同加；旧三元组断言同步（仅加第 4 元）。

## 验证

- 主树 lib **510/0**（`trl_prompt_key` 点名过）、bin 9+4。
- 变异：去 prompt 键 ⇒ `trl_prompt_key` 红、另 10 绿；恢复即绿。
- lock 0 可疑；两处 `.expect` 经 awk 确认在 `mod tests` 内（生产零 unwrap）。
- 提交后验提交内（`git log -S`＋零残留）。

## 飞轮现状（诚实口径）

挖得出（Lesson 写侧）→配得准（任务优先）→接得上（prompt 键，TRL 可 ingest）
→存得下（增量落盘）→**训：仓外**（无 GPU 无 trainer，runbook 见下）→评测回灌：待训跑起来。

TRL 接线 runbook（GPU 机上，非本仓）：
`nt-train-export --format dpo`（或读 `dpo_pairs.jsonl`）→ `datasets.Dataset.from_json`
→ `trl.DPOTrainer` → 评测 → 分数按 `NtTrainExport` 行格式回写（import 侧待建，
有首个真实训完模型时再做，不预建）。
