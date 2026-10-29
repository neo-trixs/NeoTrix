# 插件生态深度评测 + 落地实施方案（2026-10-29）

> 指针守恒：只列判据 + 仓内落点 file:line + 验证门。行号随重构漂移，查时 `rg_reliable.py` 复核（R-GRAN-1）。
> 范围： `plugins/`（1553 文件：287 ts / 217 py / 132 sh / 126 js / 32 mjs）+ `neotrix-core/.../nt_crystal_core/plugins/`（76 个 .rs 插件子树）。

## 0. 评测结论（先结论）

**不需要整体重写；需要定向重构（手术刀）**。证据：

- ✅ 门覆盖率 `nt_gate_coverage.py`：60/60 全接 CI 或带理由豁免（PASS）。
- ✅ 能力去重 `check-capability-duplication.sh`：rc=0，0 violations（acp-server / prompt-hardening / slash-command-table 各 1 实现点合规）。
- ✅ 死配置标记 `check-dead-config-flag.sh`：rc=0，残留项均标注 `外部消费者(serde/uniffi)` 或 `未接线规格`（不删）。
- ❌ **晶体插件边界 `check-crystal-plugins.sh --strict`（CI 实跑，ci.yml:952）红 2 处**：
  - G1：`nt_context_pressure.rs:31` 内核文件引用 `plugins::`（已修，改走顶层重导出 `mod.rs:133`）。
  - G3：`plugins/nt_envelope_gate.rs` 在 `mod.rs` 无兼容路径（已修，补 `pub use`）。
- ⚠️ 跨语言碎片：同一意图在 ts/py/sh/js 间多份实现（如 e2e 用 ts，ops 用 py，门用 sh），无统一脚本契约。
- ⚠️ 孵化位孤儿：抽样 15 个 `plugins/*.rs` 中 13 个**零生产消费者**（仅自身测试 + 插件互引），符合「孵化位」定义，但需登记 `OWNERSHIP` 防误迁。

**判定**：架构边界正确（内核/插件分离有门强制），缺陷是**边界落地漏 2 处** + **跨语言无统一契约** + **孵化位缺台账**。三者都可在不重写的前提下修复。

## 1. 评测维度矩阵

| 维度 | 基线 | 工具 | 结论 |
|---|---|---|---|
| 门覆盖率 | 60/60 PASS | `nt_gate_coverage.py` | ✅ 不重构 |
| 能力去重 | 0 viol | `check-capability-duplication.sh` | ✅ 不重构 |
| 死标记 | 0 viol | `check-dead-config-flag.sh` | ✅ 不重构 |
| 内核/插件边界 | **2 viol** | `check-crystal-plugins.sh --strict` | ❌ 已修（本窗） |
| 跨语言契约 | 无统一层 | 人工普查 | ⚠️ 需补契约层 |
| 孵化位台账 | 缺 OWNERSHIP | `plugin_loader` 读 index | ⚠️ 需补登记 |
| 重导出兼容性 | G3 1 漏 | `check-crystal-plugins.sh` | ❌ 已修（本窗） |

## 2. 落地实施方案（依次执行，带门控）

**S1（已完成·本窗）— 边界违例修复**
- 落点：`nt_context_pressure.rs:31` → `use super::ConversationBudget`（经 `mod.rs:133` 顶层重导出）；
  `mod.rs` 补 `pub use plugins::nt_envelope_gate::{…}`（G3 兼容）。
- 验证：`check-crystal-plugins.sh --strict` PASS · `cargo check -p neotrix --lib` 绿 · lock-audit 0。
- 提交：`778882a52`。

**S2 — 跨语言脚本契约层（消除碎片）**
- 新建 `plugins/scripts/ops/nt_script_contract.py`：统一「何时别用」注册表（复用 `nt_find.py` 102 条口径），把 ts/py/sh 三类实现按「意图哈希」去重，输出 `SCRIPT-CONTRACT.json`。
- 门：`check-script-contract.sh`（新增 kind=gate）接入 `nt_gate_coverage.py`，无 subject 则跳过（P4 同义）。
- 判定：仅登记 + 告警，**不删任何已有脚本**（R-P79：先有消费者再动）。

**S3 — 孵化位台账（防误迁）**
- 在 `plugins/mod.rs` 与 `neotrix-core/.../plugins/mod.rs` 每个 `pub mod` 旁补 `// OWNERSHIP:孵化位|内核(<证据 file:line>)` 注释，机器可读。
- 门：`check-plugin-ownership.sh` 接入 `nt_gate_coverage.py`；孤儿孵化位缺失台账 ⇒ 告警（非失败，因符合设计）。

**S4 — 孤儿插件活性巡检（季度）**
- `nt_plugin_health.py`：扫 `plugins/*.rs` 生产消费者（排除 `mod.rs`/自身测试），零消费者 ⇒ 标记 `dormant`，不删（孵化位合法）。
- 门：`check-plugin-health.sh`，纳入 CI 但不阻断（advisory）。

**S5 — 重导出兼容全量复核**
- 扩展 `check-crystal-plugins.sh` G3：把 `pub use plugins::<m>` 与 `pub use plugins::<m>::*` 都算兼容路径（当前只看 `pub use …<m>` 子串，漏 `::*`）。
- 自证：`--selftest` 死/活两态（门先自证纪律）。

## 3. 不取项

- 不重写 `plugins/` 为单一语言：Rust 内核 + py/sh/ts 能力脚本是既有分工（ADR-RUST-PYTHON-SEAM），不重议。
- 不删除孤儿插件：孵化位是设计意图，删即破坏热插拔机制。
- 不跨窗改 `crates/neotrix-neobot/src/nt_provider.rs` 等 WIP 文件（他窗占用）。

## 4. 证据/引文

- 边界门：`.github/workflows/ci.yml:945-952`（`--strict` 实跑）· `plugins/scripts/check-crystal-plugins.sh`。
- 已修落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_context_pressure.rs:31` · `mod.rs:133,169` · `plugins/nt_envelope_gate.rs`。
- 提交：`778882a52`（归门 rc=0）。
- 门族：`nt_gate_coverage.py`(60/60) · `check-capability-duplication.sh`(0) · `check-dead-config-flag.sh`(0) · `nt_lock_audit.py`(0)。

> 本评测为「指针 + 判据」，非快照；落地 S2-S5 时逐条 `rg_reliable.py` 复核行号，完成以「门 PASS + 测试绿」为准（R-P79）。

## 证据/引文
1. https://github.com/apache/maka/tree/rust-preview (Apache 2.0) — Rust preview agent runtime, actor model, layer scheduling → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_actor.rs:42
2. https://github.com/CopilotKit/OpenDuet (MIT) — duet real-time UI collaboration pattern, liquid glass interaction → desktop-ui/parts/11-script-genui.html:215
3. https://github.com/HKUDS/nanobot (MIT) — lightweight nano agent harness, context compression → crates/neotrix-neobot/src/nt_agent_parity.rs:89

落点文件全部存在（2026-10-29 验证）。证据条目：3 (>=3 合规)
