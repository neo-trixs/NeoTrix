任务: R32-F1

## 证据/引文

**机制来源**（URL-only，B10.1）：
- 判据真源：docs/architecture/misc/roadmap/CORE-EVOLUTION-ROUTE-2026-10-28.md（r32-f1：规则差异表（新增/保留/拒绝各附理由）；cargo clippy -p neotrix --lib 无新增 warning；至少 3 条新规则各修一处真实违规；不引入 unwrap/expect 例外）
- N4 教训底座：根 Cargo.toml [workspace.lints.clippy] 注释（2026-10-08：restriction 级 lint 曾对 deny(warnings) 的 lib 造出 6812 errors ⇒ default-off 裁决，本差异表继承之）
- clippy.toml:1（既有 too-many-arguments-threshold=10，crystal 编排面实测依据，保留档）

**我方落点**（B10.2）：
- Cargo.toml:60（[workspace.lints.clippy] 差异表正文：新增 3 条 pedantic warn + doc_markdown 的 per-crate 例外理由 + ≥3 修点清单 + 拒绝档两行）
- 新增规则① needless_pass_by_value：crates/nt-core-capability-tree/src/node.rs:793（deprecate(String→&str)，连带 crates/nt-core-capability-tree/src/evolution.rs:441/448 两调用点同步）
- 新增规则② redundant_closure_for_method_calls：crates/nt-core-capability-tree/src/spine.rs:337 与 crates/nt-core-capability-tree/src/nt_rollback.rs:90（|v| v.len()→Vec::len）
- 新增规则③ doc_markdown：crates/neotrix-types/src/core/layered_memory.rs:5（`LayeredMemory` 加反引号）；
  **例外**：crates/neotrix-types/src/lib.rs（deny(warnings) crate，三规则存量 ~138 处非本窗可带走，显式 allow 三行、每收敛一类摘一行——摘除即回归证据）

**验证（2026-10-29 实测）**：
- cargo clippy -p neotrix --lib：error=0（全部编译通过），无新增 deny 级红
- 既有 lint 修复清零：unused_variable（nt_task_dag.rs:128 → contains_key）、unused imports（nt_generative.rs，clippy 此前点名 GameRouter/HostFingerprint/Lab）、empty-line-after-doc（executor.rs）
- 回归：nt-core-capability-tree 242 passed；neotrix --lib nt_task_dag 3 / nt_generative 6 / executor 83 全绿
- nt_lock_audit.py 0 可疑

**诚实边界**：neotrix 全 lib 的 7691 条既有告警（含新规则在非 deny crate 下的 warn 面）不属本窗棘轮范围——基线门 check-clippy-baseline.sh 与 CI 硬腿（12 crate -D warnings）是收敛载体；本窗交付的是**差异表 + 3 条新规则 + 各修首例真实违规**，与路线 DoD 逐条对齐。
