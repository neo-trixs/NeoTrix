# ITERATION-04 — R7' 认证机制 + R8/R11/R13/R9 收敛（2026-10-15）

## R7' 落地：认证 sidecar（F11 机制，不编数据）

- 活节点确认：`ProviderInfo`（42 条目，`capability_router` 活消费）已有 endpoint（base_url）；
  退役重复类型（`nt_core_llm::ProviderMetadata`，头注"重复债待退役"）碰不得——开码避坑。
- 43 种子行不动（爆破面 + 他窗高频改此表）：sidecar 按 name join；
  `CertStatus{CertifiedUntil,Unevaluated}` + `certification_for`/`expired_in_table`/
  `uncertified_providers` + 3 单测（固定 today；生产实现直测，非副本——返工记录）。
- 种子仅 ollama 一条（版本号同文件 base_url 可验）；未收录 = unrecorded（F11 原话）。
- 数据填充（42 条考证）是数据任务，非本轮；CI 过期门待数据齐后立。
- 验证：cert 3 passed；`check --lib` 0 error。

## R8 裁决：不写码（Tier-4 真身）

删除调用散布 L0/bins/entries（`remove_file` 普查 10+ 文件），无统一删除网关。
OpenClean"仅两模块可删（测试强制）"的移植 = 先建网关 + quarantine 存储 + 恢复路径 +
保留策略——跨层重构，立 SIM，不顺手写。

## R11/R13/R9：封存（设计记录，非代码）

- R11 quiz：出题与判分需模型法官；零 I/O 纪律下无落点 → backlog。
- R13 coarse-to-fine：规划链 Tier-5 → backlog。
- R9 redaction 张力：开放问题 → backlog（见八源批次 §5）。

## 本轮阻塞（只报不碰）

他窗 `nt_reading_session.rs`（签名搬家）、neobot 整簇重构、`nt_tool_runner.rs` 未闭合、
`nt_neocode_complete.rs` E0277、`nt_dsh_import.rs` 未闭合、多窗全量构建致 600s/1200s 超时各一。
错峰复绿；归属计数：我 0，他窗全。

*落账 2026-10-15 UTC。*
