# ABSORPTION-DSCODE-2026-10-16 — qiz029/dscode 熔炼记录

> URL-only 熔炼（NTS-B10）。零克隆：README + `docs/auto-review.md` 经 raw 取源。
> 无 LICENSE 只取设计 —— 本源 MIT（raw 全文标准文本，无 carve-out），引用合规。

## 段 0 信号初筛（只记录，不否决）

| 字段 | 值 | 来源 |
|---|---|---|
| repo | `qiz029/dscode`（非 fork，公开） | 页面 meta `repository_nwo` |
| 描述 | DeepSeek coding agent harness：persistent shell、Ultra subagents、auto approval、Chrome MCP、session telemetry | OG description |
| stars | 995 | shields 独立源 `img.shields.io/github/stars/qiz029/dscode.json` |
| license | MIT（标准全文，`Copyright (c) 2026 Todd Zheng`，无附加条款） | `raw.githubusercontent.com/.../main/LICENSE` 全文 |
| language | Node/TS（npm 包，自包含发行） | README install/Quick start |
| 基线 | `main` 分支可达；版本 0.7.48（2026-10-16 时点） | raw README |

## 段 1–2 取源与熔炼（机制束，只留与 neocode 交集）

取源：`README.md`（全文）＋ `docs/auto-review.md`（全文）。金的四束：

| # | 机制 | 上游锚点 |
|---|---|---|
| M1 | 独立评审员审批（`dscode-auto-review` 插件：独立 LLM 请求答 allow/deny/hand-to-human；每次 allow 只管一次调用，无永久授权缓存） | `docs/auto-review.md` Usage/Input 章 |
| M2 | 三连拒熔断（consecutive 三次 deny 即取消本轮 agent run） | 同上 Model and cost 末段 |
| M3 | 评审用量账本（`/review-usage`：决策数/尝试数/token/耗时/缺失读数；缺失≠零，且失败/截断/超时转人工） | 同上 Model and cost |
| M4 | 会话桥读锁律（readers never take the session write lock；审计 sidecar `.runtime/auto-review/*.jsonl`，0600） | 同上 Persistence＋`docs/session-bridge.md` 摘要（README 表） |
| M5 | 凭据拦截（参数像凭据即转人工；12k action JSON／8k 用户文本上限转人工；agent 自总结永不算授权） | 同上 Input 章 |
| M6 | 预算帽（每轮 20 普通评审＋100 浏览器评审；超限转人工；非 billing cap） | 同上 Model and cost |

## 段 3 化为已有（逐条开码接地，禁关键词猜）

| # | 我方现状（文件:行实证） | 判定 |
|---|---|---|
| M1 | 我方 D9 `--auto` 是 allowlist 消解（`resolve_auto`：deny 照拦／ask 转自动／无规则仍问），无模型评审员；`ApprovalEngine` 三态＋`decide_as`（`l6_meta/nt_approval.rs:245,611`）有人审无模型审 | 📋 路线图：模型评审员需 LLM 调用点＋预算位，今会话无消费者；差异如实记（上游信模型判断，我方信 allowlist——两种 trade，不互判优劣） |
| M2 | `decision_counts()` 只给总量（`nt_approval.rs:702`），无连击计数、无 run 取消 | 📋 路线图：接线点已定（dialogue drive 轮出口＋TUI drive），需 drive 改动窗，今不强接 |
| M3 | `ApprovalAuditEntry` 无用量字段（`nt_approval.rs:156`：action_id/decision/actor/reason/时间/描述快照） | 📋 路线图：字段易加，填充点（LLM 调用计量）不存在，加字段即造零读点，今不加 |
| M4 | ✅ 已覆盖：`held_by_other`＋`enterable`（`nt_neocode_sessions.rs:47,55`）即同一律的另一面 | 强化（零代码，只认领） |
| M5 | ✅ 已覆盖：`redact_assigned_secrets`＋`read_secrets` Deny（`nt_approval.rs:817,841,1415`） | 强化（零代码，只认领） |
| M6 | 无预算帽 | 📋 路线图（与 M2 同一接线点，打包） |

**CODE-ENFORCED / PROSE-ONLY 标注**：M1–M6 均为上游文档陈述＋测试覆盖声明（`npm test`／`npm run doctor`），我方未跑其测试，采信级别＝文档级（PROSE-ONLY），引用方法论可以，引用其量化声明（如 Jev 96–813ms／$0.000025）不行。

## 段 4 落账

- 本文档即 intake 记录；四元组（branch=NT-SHIELD/verify＋NT-ACT/delegate，evidence=上表文件行，mapped_at=2026-10-16）随能力树下次 bud/strengthen 记入 KB。
- R-P79：今会话零代码落地（4 项路线图皆无同会话消费者，强接违反"零读点"纪律）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
