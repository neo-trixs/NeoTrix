# ITERATION-05 — 采用接线：doctor 认证检查 + 剩余项裁决（2026-10-15）

## 采用落地：provider-certs 进 doctor（R7' → 生产面）

- `entry/nt_doctor.rs::run_doctor` 加 `provider-certs` 检查：过期即 fail（硬红线），
  未登记即 warn（42 条待考证，全 fail 等于天天红——数据齐后升级，注释写明）。
- 层向合法（entry→L1，直引 `capability_router` 同款路径）；chrono 取今天（`wiki.rs` 同款）。
- 诚实注记：`run_doctor` 本身暂无 bin 调用方（`entry/mod.rs` 转出口待命）——
  检查就绪度 100%，调用待命，与 `try_add_rule` 同类（机制落地、采用待命）。

## 采用普查结论（不硬接）

- `route_with_reasons`：引擎 `find_matching` 家族自身亦无生产调用方；再加
  `route_task` 只是 shelfware +1。不加。
- `open_count`：报告消费者仅转出口，无打印/消费点；不加 display 胶水。
- `expired_in_table` 等：单测覆盖；生产面即 doctor 检查（上）。
- R8：删除点散布 10+ 文件且 sysops 非网关 owner；无自然家——立 SIM，不发明模块。

## 缺口归档（机器判定：边际收益 < 上下文成本，停）

R7' 数据填充（42 条）· R8 网关 SIM · R11/R13/R9 设计 · 4 处"采用待命"机制。
全部有精确落点记录在案，无隐藏项。

*落账 2026-10-15 UTC。改 `.rs` 1 文件（nt_doctor.rs）；`check --all-targets` 0 error。*
