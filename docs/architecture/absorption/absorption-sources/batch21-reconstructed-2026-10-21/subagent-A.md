# 重建版底稿（RECONSTRUCTED 2026-10-21）

> ⚠️ **本文件是重建版，不是原始底稿。**
> 原始文件 `notes/absorption-ts-2026-10-21/subagent-A.md`（221 行，含逐条文件指针与引文）
> 于 2026-10-21 11:2x 在**清理 `notes/` 目录时被误删**（本窗 `rm -rf notes/` 误伤，
> 该目录当时未被 `.gitignore` 覆盖，删除不可回滚；子代理会话未落本机 opencode DB，
> 全文级引文证据**已不可复原**）。
> 本文件保留的是子代理**最终报告里的四字段表**（机制、映射节点、判定与 consumer），
> 可用于裁决追溯；**引文级证据需重跑深读**方可复原（见 TODO `b22-recover-batch21-deepread-artifacts`）。
> 受影响范围仅限「证据粒度」，**不影响**已落库的机制结论与许可结论
> （两者均已写入 `docs/architecture/absorption/ABSORPTION-TRENDSHIFT-2026-10-21.md` §2-B/§3）。

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定 (强化/新增) + consumer |
|---|---|---|---|
| QuorumForge | 有符号加权投票 → `polarity=(S−C)/mass`、`dissent_ratio=min(S,C)/mass`（`src/adjudicate.rs`） | `neotrix-core/src/l5_cognition/nt_core/multi_agent/aggregation.rs`（现仅字符串 plurality，**零生产调用方**） | **新增** — 新建加权裁决层并真正接线；consumer `nt_core/multi_agent/mod.rs` |
| QuorumForge | 四档 `Consensus/Contested/Split/Unsupported` + `Policy{0.66,0.34,1e-9}`（`classify`） | `nt_jev/gate.rs:244 abstain_if_contested` + `nt_jev/primitives.rs:263 CONTESTED_MARGIN` | **新增**(claim 级四档)/**强化**(弃权语义)；consumer `nt_jev/gate.rs` |
| QuorumForge | 弃权零权重 + `confidence.clamp(0,1)`（`model.rs`/`adjudicate.rs`） | `nt_jev/primitives.rs:266 choice_is_contested`、`nt_jev/gate.rs:266 is_abstained` | **强化**；consumer `nt_jev/gate.rs` |
| QuorumForge | 词法归一化 + `cluster_by_normalized`（**拒绝语义归并**，`normalize.rs`） | `l5_cognition/nt_crystal_core/nt_belief.rs`（正文未读 ⇒ 细节未核实） | **新增** — claim 归一化/聚簇层；consumer 新裁决层 |
| QuorumForge | 确定性 bundle：canonical body + `round6` + 排序 + `fnv1a_hex` + `verify()`（`bundle.rs`） | `l4_emotion/nt_memory/nt_memory_kb/nt_field_ledger.rs`（`field_verify_chain`）+ `nt_memory_dual_brain.rs:185 fnv1a_hex` | **强化**；consumer `nt_field_ledger.rs` 邻近落盘路径 |
| QuorumForge | `.qf` 五指令 + JSON 双编码收敛 + `validate()` 拒未知引用（`parse.rs`） | `l1_action/nt_act/tool_contract/mod.rs` + `l0_substrate/nt_tool_contract.rs` | **新增** — 证据输入契约；consumer `gateway/execution.rs` |
| QuorumForge | 质量加权 cohesion 标量（`adjudicate.rs`） | `nt_field_ledger.rs:340 consensus_frame`（quorum=游标最小值，**语义不同**） | **新增**(cohesion)/**强化**(对齐点)；consumer 裁决报告出口 |
| axuse | 元素身份 ref 注册表（`__axuseRefRegistry`，插入不重编号，`serialize.js`） | `l1_action/nt_io/nt_io_browser_engine/nt_snapshot.rs`（现为扁平文本表） | **新增**；consumer `nt_io_browser_engine/engine/nt_cdp.rs` |
| axuse | 动作时实时解引用（`Runtime.evaluate` 取 `__axuseRefs[ref]` objectId，`controller.js:921-926`） | `nt_snapshot.rs` `SingleOp{snapshot_seq,target_id}` + `bind()` | **新增**；consumer `nt_io_browser_engine` 执行路径 |
| axuse | `state_id` 陈旧守卫 → `STALE_STATE{retry:"reobserve"}`（`controller.js:68-74`） | `nt_snapshot.rs:121-126` `SnapshotError::Stale` | **强化**；consumer `nt_io_browser_engine` |
| axuse | 逐 ref 差分 + 文本多重集差分 + **成本决策**回退全量（`diff.js`，`diffLen≥0.8*fullLen`） | `nt_snapshot.rs`（**无 diff**）；`gateway/nt_context_shrink.rs` 是 LLM 出口压缩 | **新增** — 页面级差分；consumer `nt_io_browser_engine` |
| axuse | 动作后自动观察 + `noChangeText` + `diff_suppressed`（`controller.js:213-223`） | `gateway/observability.rs`（正文未读 ⇒ 细节未核实） | **新增**；consumer `gateway/observability.rs` |
| axuse | 冻结 `Contract` 同时生成校验与 MCP schema（`commands.js`+`manifest.js`） | `nt_act/tool_contract/mod.rs` + `entry/nt_mcp_server.rs` | **强化**；consumer `nt_mcp_server.rs` |
| axuse | 类型化错误 `Codes`(24)/`Retry{reobserve,retry,never}`/`ActionSent`/`side_effect`（`errors.js`） | `nt_io_browser_engine/error.rs`（正文未读 ⇒ 细节未核实） | **强化**；consumer `nt_io_browser_engine/error.rs` |
| axuse | AX 状态属性（checked/mixed/pressed/expanded/…）+ 预算(300/24000/160)+截断标记（`serialize.js`） | `nt_io_browser_engine/types.rs:287 PageSnapshot`（只有 text/links/forms/raw_html） | **新增**；consumer `nt_io_browser_engine` 序列化器 |
| axuse | OOPIF `Target.setAutoAttach{flatten:true}` + `f<slot>:` 帧命名空间 ref（`cdp.js`/`controller.js:91-95`） | `nt_io_browser_engine/engine/nt_cdp.rs`（1073 行，细节未核实） | **强化**；consumer `nt_cdp.rs` |
| agentrun | 闭集词汇表（17 node kinds × 允许字段 × 8+1 谓词），验证器/文档共用常量（`vocabulary.ts`） | `nt_act/actions/core/nt_act_workflow.rs`（现 Rust 结构体直建，无文档/schema 层） | **新增**；consumer `nt_act/actions/core/` |
| agentrun | 图=文档本身；`next/branch/route/item/child`；执行路径=JSON Pointer；`MAX_DEPTH=128`（`graph.ts`） | `nt_act_workflow.rs`（有 `TaskEdge`，**无**图/路径/深度上限） | **新增**；consumer `nt_act/nt_act_orchestrator/planner.rs` |
| agentrun | 从运行记录反推 `done/working/failed/not-run` + `partial`（`graph.ts`） | `nt_act_workflow.rs` `TaskState` + `step()` | **强化**；consumer `nt_act_workflow.rs` |
| agentrun | 决策回执 `DecisionReceipt` + `rederiveDecision` **不调模型**重算（`decision-receipts.ts`） | `l5_cognition/nt_jev/gate.rs` `JevGate::evaluate`/`dry_run` + `nt_jev/audit.rs` | **强化**；consumer `nt_jev/gate.rs` |
| agentrun | 恢复日志：owner 独占 + generation + revision + 串行 commit + `admit/complete/called`（`recovery/journal.ts`） | `l5_cognition/nt_crystal_core/plugins/nt_resume_journal.rs`（雏形，正文未读） | **强化**（升级雏形）；consumer `nt_resume_journal.rs` |
| agentrun | 两种规范化哈希并存且**都持久化**（`canonical-hash.ts`） | `nt_field_ledger.rs` 链式 `hash_chain` + `fnv1a_hex` | **强化** — 明确链完整性 vs 单值身份分工；consumer `nt_field_ledger.rs` |
| agentrun | 凭据**形状**脱敏（词切分+相邻词对+`sk-`/`AKIA`/`AIza`/JWT，`handoff-redact.ts`） | `l3_embodiment/nt_shield/shield_core/redaction.rs` `Redactor`/`redact`/`find_secret_spans` | **强化** — 接到交接写入路径（当前接线未核实）；consumer `shield_core/redaction.rs` |
| agentrun | 交接摘要分节预算（`DIGEST_STEP_LIMIT=3KB`/`DIGEST_LIMIT=24KB`）+ 不切片保留收尾指令（`handoff-digest.ts`） | `AGENTS.md` 收工义务③⑤（`handoff-<窗口>.md` + `nt_handoff_attest.py stamp`） | **强化**；consumer `plugins/scripts/ops/nt_handoff_attest.py` |
| agentrun | 代码节点宿主进程内执行 ⇒ 明示「lint 非安全边界，宿主须隔离」（`code-exec.ts`） | `l3_embodiment/nt_shield/nt_shield_sandbox/` | **强化**；consumer `nt_shield_sandbox/` |
| agentrun | 效果失败闭集码(10) + 重试类⇒具名 code 映射（`vocabulary.ts`） | `gateway/resilience/{nt_circuit_breaker,nt_retry_backoff,nt_policy}.rs` | **强化**；consumer `gateway/resilience/` |
| agentrun | 谓词单一路径解析器 + 规范数组下标 + **fail-closed**（`predicates.ts`） | `nt_act/tool_contract/mod.rs` + `l0_substrate/nt_tool_contract.rs` | **强化**；consumer `nt_tool_contract.rs` |

**许可前置结论**：QuorumForge = MIT ｜ agentrun = Apache-2.0（保留 NOTICE+标注变更）｜
**axuse = PolyForm Noncommercial 1.0.0 ⛔ 禁止复制源码，仅 clean-room 复现机制**。

**元数据**：QuorumForge 45★/6 forks/Rust（main，push 2026-09-29；homepage 字段异常指向无关仓、
版权年 2015 与创建年 2026 错位 —— 字面事实，成因未核实）｜ axuse 122★/5 forks/JavaScript
（main，push 2026-10-20）｜ agentrun 254★/20 forks/TypeScript（main，push 2026-10-21，
树 2075 blob 未截断）。
