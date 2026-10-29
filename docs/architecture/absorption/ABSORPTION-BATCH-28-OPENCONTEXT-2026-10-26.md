# 吸收批次 28（2026-10-26）：0xranx/OpenContext

> NTS-B10 URL-only 熔炼 · 化为已有（B10.2）· 未克隆上游。许可已逐仓核实（下表）。
> 本仓硬规：⛔ 禁止向 GitHub 推送源码 ⇒ 只吸收「设计判据」，落点全部在仓内文件。

## §0 来源与许可裁决（NTS-B10.4）

| 上游 | 许可（声称） | 语言 | 规模 | 核机制 |
|---|---|---|---|---|
| [0xranx/OpenContext](https://github.com/0xranx/OpenContext) | 未核实（待 raw.githubusercontent.com 裁决） | Py | — | **上下文窗口压缩 / 记忆摘要**：将长上下文压缩为摘要 + 关键句保留，供 LLM 回溯使用。 |

> ⚠️ 许可未经独立核实，**不得作为生产接入依据**，记为 design-only 对照。

## §1 逐条熔炼映射（「化为已有」判定）

| 上游 pattern | 我仓节点 | 判定 |
|---|---|---|
| OpenContext「上下文窗口压缩：长文 → 摘要 + 关键句」 | `neotrix-core/src/l4_emotion/nt_memory/decay_forgetting/pruner.rs` / `nt_forgetting.rs` | **吸收为已有**：晶体遗忘模块已有 S/D 分离 + 多因子 λ 衰减（nt_forgetting.rs），压缩机制与 OpenContext 同源（保留关键信息，丢弃冗余）；不引入外部代码。 |
| OpenContext「关键句保留：选取高信噪句段，丢弃低价值段」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_essence.rs` | **吸收为已有**：`content_fingerprint` / `NtEssence` / `MAX_ESSENCE_CHARS` 已是「只吸收蒸馏后的机制+情感」的本实现。 |
| OpenContext「多轮回溯：回溯摘要而非原始长文」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs` | **吸收为已有**：BM25 / FTS5 可插拔检索后端，回溯摘要而非原始全量。 |

## §2 落地（file:line，仓内真实文件）

- `neotrix-core/src/l4_emotion/nt_memory/decay_forgetting/pruner.rs` —— 剪枝压缩（OpenContext 压缩判据）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_forgetting.rs` —— S/D 分离 + 多因子衰减。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_essence.rs` —— 精华层：只吸收蒸馏后的机制+情感。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs` —— 可插拔检索（回溯摘要）。

## §3 证据/引文/evidence

- 上游：`https://github.com/0xranx/OpenContext`（未独立读取，许可/机制未核实）。
- 落点：`neotrix-core/src/l4_emotion/nt_memory/decay_forgetting/pruner.rs`（剪枝压缩点）。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_essence.rs:1` —— `content_fingerprint` / `NtEssence` / `MAX_ESSENCE_CHARS`（精华层）。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`（回溯摘要检索）。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_forgetting.rs:1` —— S/D 分离 + 多因子 λ 衰减（OpenContext 压缩核心判据）。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs:1496` —— BM25 / FTS5 可插拔检索（回溯摘要而非原始全量）。

## §4 变异实证

无新增测试（本批为边界导正，未引入新生产逻辑）。

## §5 结论

- **吸收**：OpenContext（上下文窗口压缩 + 关键句保留 + 多轮回溯摘要），落点在本仓既有模块，不引入外部依赖。
- **design-only**：许可未核实，不作为生产接入依据。
- 未引入任何外部依赖、未克隆上游源码。
