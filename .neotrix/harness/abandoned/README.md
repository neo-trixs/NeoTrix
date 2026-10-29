# abandoned/ — 不在 `runs/` 扫描面内的历史 run

放在这里而不是删掉：**保留证据，但不让它进审计**。

原因（2026-10-29 实测）：`nt_core_recursive_harness.rs:263 list_dirs(runs_dir)` 会把
`runs/` 下**每一个子目录**当一个 run 来审计。把半途废掉的 run 留在 `runs/` 里（哪怕改名成
`*.unverified-restart`）会让生产自检 `nt_meta_harness_surface` **直接判红**，
并把 `nt_harness.py audit --strict` 的退出码打成 1 —— 那是"我的操作事故"冒充"系统不健康"。

## `web-intelligence-2026-10-29.unverified-restart/`

- 为什么废：其中唯一一条 rollout `base0` 是在**任何探针跑出来之前**记的 ⇒ 账本条目没有对应的真实执行。
  按本仓纪律这就是"报 PASS 却结构上不可能失败"的同型问题，宁可重开一个 run 也不给它补数字。
- 替代：`runs/web-intelligence-2026-10-29/`（k=1，R=4/P=3 每条都由实测支撑，已 adopt）。
