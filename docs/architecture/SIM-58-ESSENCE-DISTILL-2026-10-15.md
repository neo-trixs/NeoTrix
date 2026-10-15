# SIM-58：20 源精华压榨执行 P1/P2（GO）

> SIM-ID: SIM-58。号段说明：NT-STD v1.0.12 引用 SIM-57（grounding 取证）但未见归档文件，为避让取 58。
> 输入：`ABSORPTION-BATCH16-20-2026-10-15.md` · 方案：`docs/plans/2026-10-15-essence-distill-execution.md`
> 约束：`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md`。

## 触发（NTS-G01：跨层/新门/新依赖）

外部模式落地既有节点（NTS-B10）：Burp 归一化 → L3 shield；agentplay 脱敏契约 → L3 shield。GO。

## 执行记录

| 项 | 落点 | 验证 |
|---|---|---|
| P1 `nt_normalize_api_path` + `nt_is_uuid_segment` + `matches` 双方归一化 | `shield_core/http_proxy.rs`（零新文件，与 `_strip_internal_patterns` 并列） | `cargo check` 0 error；http_proxy 15 passed（含 3 新增：正例/中性/模板反例）；rustfmt 自有 hunk 全洁 |
| P2 `NtPathMode::{Relative,DirsOnly,Hashed}` + `nt_apply_path_mode` + `nt_fnv1a` + `nt_shell_verb_only` | `shield_core/redaction.rs`（零新文件，旧签名零改） | redaction 11 passed（含 4 新增）；全 shield 系 1285 passed；`nt_lock_audit.py` 0 可疑 |
| 中性证明 | P1：双方同归一化 ⇒ 旧字面前缀规则真值不变（单测 `test_matches_neutral_for_legacy_prefix_rules`）；P2：旧 API 零改，`redact_docker_args` 未接入（语义不匹配，诚实不硬接，见头注） | 见上 |
| 过程阻塞 | 他窗 `nt_capability_hub.rs:799` brace 缺口 10:01–10:13 阻断全树 check/test；只报不碰，10:17 他窗自修后复绿 | 时间戳链完整 |

## 蓝图回写

**无蓝图变更**：两次落地均为叶级纯函数，无新抽象、无新跨层边 ⇒ D-16 最短描述检验通过（调用点描述未变长），不增删图纸。

## 遗留

- P1/P2 helpers 的生产调用：`matches` 已活（`handle_client`→`poc_engine verify`）；`nt_apply_path_mode`/`nt_shell_verb_only` 待 session-map 导出面建成后接入（方向已在头注钉住）。
- P3 见 `ADR-eval-total-score-2026-10-15.md`（NO-GO）。
