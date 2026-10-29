# Dynamic Context Window — 2026-10-29 交接

## 目标与背景
- 核心目标：实现动态上下文窗口（底线 = 最大极限制），让对话永不因 `context_length_exceeded` 中断；同时完善晶体核心对模型能力的吸收、调度，并无缝融入 NeoTrix 智能管线（`nt_crystal_router → UnifiedModelPool → GatewayV2 → nt_compaction → ConversationBudget`）。
- 涅槃熔炼：所有外部吸收能力（iLang, colibri, heretic, jina, sovereign 等）已熔炼为原生 NeoTrix `nt_` 能力，移除所有外部命名。

## 已完成内容
| 任务 | 文件 | 状态 | 备注 |
|-------|------|------|------|
| 动态 ctx 机制 | `crates/neotrix-neobot/src/nt_llama.rs` | ✅ | `dynamic_ctx`, `current_ctx`, `max_ctx`, `min_ctx`, `adjust_ctx()`, `live_ctx_tokens()`, `live_max_ctx()`, `CTX_FLOOR=8192`, OOM 阶梯, GGUF 解析 |
| 晶体吸收 | `plugins/nt_local_model.rs` | ✅ | `max_context_tokens: Vec<u32>` (GGUF), capability `"nt_local_model::dynamic_context"` |
| 管线接线 | `catalog/model_pool.rs`, `gateway/routing/selection.rs`, `gateway/nt_ctx_overflow.rs` | ✅ | `select_with_context`, `order_chain_by_context`, `recover()`, `take_required_ctx` |
| 出口压缩 | `gateway/nt_context_shrink.rs` | ✅ | `FitLimits{last_section_bytes, max_pair_bytes, keep_recent}`, `shrink_request_to_fit` 严格保底 |
| 晶体闭环 | `nt_context_pressure.rs`, `nt_self_regulation.rs`, `nt_db_awakening.rs` | ✅ | `context_pressure()` → `CrystalState`, `regulation_directive`, `trim_reason_passes`, `compact_period` |
| 涅槃熔炼 | `nt_intent_envelope.rs`, `nt_envelope_gate.rs` | ✅ | 移除所有外部命名，原生 NeoTrix 类型 |

## 门检测结果
- `nt_lock_audit.py` → 0 suspicious
- `check-layer-deps.sh --strict` → PASS 0 new
- `check-naming.sh` → baseline 1530, no regression
- `nt_absorption_evidence_gate.py` → 0 new violations
- `cargo check -p neotrix --lib` → 0 errors, 3 warnings
- `cargo test -p neotrix-neobot --lib` → 1615 passed, 1 ignored

## 交接验证步骤
1. `bash plugins/scripts/ops/nt_mem_gate.sh` → OPEN
2. `python3 plugins/scripts/ops/nt_lock_audit.py` → 0 suspicious
3. `bash plugins/scripts/check-layer-deps.sh --strict` → PASS
4. `python3 plugins/scripts/ops/nt_absorption_evidence_gate.py` → 0 new violations
5. `CARGO_INCREMENTAL=0 cargo check -p neotrix --lib` → 0 errors
6. `CARGO_INCREMENTAL=0 cargo test -p neotrix-neobot --lib` → 1615 passed

## 备注
- 所有外部吸收能力已熔炼为原生 NeoTrix 能力，无外部命名残留。
- 动态上下文窗口底线 8192，天花板 hybrid 262144 / dense 32768。
- 管线已全链路接通，晶体闭环已闭合。EOF
python3 plugins/scripts/ops/nt_handoff_attest.py stamp 2>&1 | tail -10