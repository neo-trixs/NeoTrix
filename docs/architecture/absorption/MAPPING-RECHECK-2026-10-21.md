# 吸收映射复核（2026-10-21）：ts 批次 6 源 × 45 条主张

> 对象：`docs/notes/absorption-ts-2026-10-21/subagent-A.md` / `subagent-B.md` 的**四字段表**
> （Source / Pattern / NeoTrix mapping node / 判定+consumer），共 **45 行 × 6 源**
> （QuorumForge 7 · axuse 9 · agentrun 11 · DeepInfer 6 · invisible_selenium 6 · REA-Prompts 6）。
>
> ⚠️ **本复核能验什么、不能验什么，先说清**：
> - ✅ 能验：**映射节点是否真实存在**（仓内路径）、**是否被接线**（有仓外消费者）、
>   台账与代码是否自洽。
> - ❌ **不能**验：逐条符号级 EXTRACTED / INFERRED 判定。原始底稿（221 行，含引文）
>   已于 2026-10-21 清理 `notes/` 时被误删（见 TODO `b22-recover-batch21-deepread-artifacts`），
>   **引文级证据不可复原** ⇒ 要复原须**重跑 6 个源仓的深读**。
>   本文件给出的是**可验证的那一面**，不冒充引文级复核。

## 1. 结论

| 项 | 结果 |
|---|---|
| 表行数 | 45（6 源） |
| 映射节点路径片段 | 58 个 ⇒ **57 个解析到仓内真实文件**（1 个是正则噪声 `.rs`） |
| 可解析行的接线判定 | **39 / 39 WIRED**（映射节点有仓外消费者） |
| 未解析行 | 6 行 —— 全部是**解析器限制**（目录 / 文档 / 花括号路径），非映射缺失；其中 2 行已抽样人工确认存在 |
| 总体判断 | ts 批次的「机制 → 映射节点」主张**在文件层面成立**；**符号级保真度未复核**（证据已毁） |

## 2. 逐源抽样（人工确认的关键行）

| Source | 主张 | 复核结果 |
|---|---|---|
| QuorumForge | 加权投票裁决（`polarity`/`dissent_ratio`）→ `nt_core/multi_agent/aggregation.rs` | ✔ 文件存在（410 行）；**且已实现加权聚合**（`aggregate_weighted` + per-agent weight，`:81/:122/:159`）——台账里「现仅字符串 plurality、零生产调用方」是**吸收当时**的状态，现已不同 ⇒ 台账该处已过期 |
| QuorumForge | 确定性 bundle（canonical + round6 + fnv1a_hex + verify）→ `nt_field_ledger.rs` / `nt_memory_dual_brain.rs:185` | ✔ 两文件均存在且被引用 |
| axuse | 快照 ref 身份表 + 陈旧守卫 → `nt_io_browser_engine/nt_snapshot.rs` | ✔ 存在；`SnapshotError::Stale` 在位 |
| DeepInfer | 路由/模型池/限流 → `nt_io_provider/**`、`catalog/model_pool.rs`、`health/rate_limiter.rs` | ✔ 存在（`nt_llama.rs` 1455 行亦存在） |
| invisible_selenium | 指纹/stealth/人化 → `l2_perception/nt_world/crawl/**`、`nt_shield_stealth_net/**` | ✔ 存在 |
| REA-Prompts | 行为验证器 / prompt 注册表 → `nt_goal/behavioral_verifier.rs`、`otel_bridge/prompt_manager/` | ✔ 存在 |

## 3. 未解析的 6 行（逐条归因，非映射缺失）

| 行 | 归因 |
|---|---|
| `…/multi_agent/aggregation.rs` | 解析器按**路径后缀**匹配，而该行写的是**仓库相对全路径** ⇒ 解析不到；人工确认存在（§2） |
| `AGENTS.md` 收工义务③⑤ | 目标是**文档**不是 .rs ⇒ 不在代码映射面 |
| `l3_embodiment/nt_shield/nt_shield_sandbox/` | **目录** |
| `gateway/resilience/{nt_circuit_breaker,nt_retry_backoff,nt_policy}.rs` | **花括号简写** |
| `…/nt_io_provider/`（per-request seed 未核实） | **目录** + 原文自标「未核实」 |
| `crates/neotrix-neobot/src/nt_llama.rs` | 人工确认存在（1455 行） |

## 4. 本轮撞出的**工具级缺陷**（比结论本身更重要）

**事实**：本机 `rg` 在**重 I/O 竞争**下会**静默返回 0**（rc=1、无 stderr、无输出），
同一命令稍后再跑又正常（8101 命中）。实测触发条件：同机 **54 个并发 cargo/rustc 进程**。

⇒ **后果**：任何**否定断言**（「全仓 0 引用」「该符号不存在」）若只用一次 `rg`，
其证据**不可信**。本轮实测两次翻案：
1. 40 个「已删符号零引用」结论一度全部显示「不可信」⇒ 加对照探针后恢复为 0 命中（真）。
2. ts 批次「映射节点是否接线」一度判成 **39/39 未接线**（假）⇒ 用可靠计数后翻案为 **39/39 已接线**。

⇒ **落地**：新增 `plugins/scripts/ops/rg_reliable.py`
—— ① 每次查询带**对照探针**（必然命中的常见词）；② 探针不健康 ⇒ 换**异源**（`git grep`，
不同二进制，不受同一故障影响）；③ 两源都不健康 ⇒ 返回 `trusted=False`，
⛔ **绝不用它支持「不存在」类断言**；④ 支持词边界（`-w`）避免「短名命中长名」。

**建议（未实施，待采纳）**：把「否定断言须无截断取证」升级为
「否定断言须带对照探针」—— 这条纪律目前只在本文档里，AGENTS.md 的 R-GRAN 段未含。

## 5. 后续（触发条件）

- 符号级 EXTRACTED / INFERRED 复核 ⇒ 须**重跑 6 源仓深读**（网络 + 逐文件对码），
  工作量与「重做一遍吸收」同量级 ⇒ 建议只在**要再次声称某机制已吸收**时才做。
  触发条件：下一次以「已吸收 X」为前提做决策。
- `rg_reliable.py` 接进 CI/门：可作为**审计类脚本的公共底座**（零消费者审计、
  技能契约审计等都在用 rg 做否定断言）⇒ 建议下一窗接入。


## 证据

- 落点：docs/notes/absorption-ts-2026-10-21/subagent-A.md:1
- 落点：crates/neotrix-neobot/src/nt_llama.rs:1
- 落点：plugins/scripts/ops/rg_reliable.py:1
- 参考 https://github.com/neo-trixs/NeoTrix
