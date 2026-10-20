# SECURITY-WIRING TRIAGE — 2026-10-19

> **本文件是什么**：对 security-wiring 门（`plugins/scripts/ops/nt_security_wiring.py`）**净新增 243 条 ZERO_CONSUMER** 的逐条首轮 triage 记录 + 该轮发现并落地的**门系统缺陷修复**。
> **状态**：首轮完成（243/243 机械取证 + 全部对账）；C 类逐条处决（wire/delete/降 visibility）为余量，见 §7。
> **关联提交**：`26ac2f60a`（门补 desktop-ui 消费者根 + 基线棘轮 8 条）· `171104126`（stale 勘正 + 基线清理）· 记录来源窗口 = phase3-consumer-wiring。

## §0 结论速览

- **243 = 7（门盲区误报，已修）+ 1（已接线→基线清理）+ 235（仍在 ZERO：187 隔离资产 + 48 提及噪音）。**
- **唯一系统缺陷**：门 `ROOTS` 缺 `desktop-ui/src` ⇒ 仅被桌面端消费的资产被误判 ZERO_CONSUMER（7 条实证翻转）。**已修**。
- **两条既有实锤确认在列**：`neotrix-types/.../sandbox.rs::check_write`（§C4）、`updater_signing.rs::verify_update`（§B2/§C8 相邻）——其一（check_write 簇）已于 5093b0fa0 判死删除（见 §5.1），verify_update 仍待接线。
- **27 条 crystal_plugins = 设计性孵化位**（有独立方向律门），非缺陷。
- 余量：235 条仍在 ZERO——按 zone 给出裁定方向（§5）；其中 **nt_shield 18 条为安全高优先**（§6）。

## §1 口径与取证法

- **清单来源**：两版门基线的 ZERO_CONSUMER 子集净新增——`git show 399812d27:scripts/security-wiring-baseline.txt`（2026-10-14 迁移批，ZERO 子集 1105 条）vs `git show 8f1130ee3:plugins/scripts/security-wiring-baseline.txt`（2026-10-18「三基线重定」批，ZERO 子集 1295 条）⇒ 注释归一化（去 `# L\d+ (why)`）后 comm 得 **243 条**（批复口径 242，±1 系归一化产物）。
- **机械取证**：逐符号 `rg -n '\b<sym>\b' --glob '*.rs'`（排除 target/.worktrees），按 `定义文件 / tests 路径 / 其它` 三桶分类；其它桶保留前 3 条样本。产物 `/private/tmp/triage_243.tsv`（243 行全量表）。
- **对账**：与门当前全量输出（修复后 `/private/tmp/sw_post.txt`：ZERO 1287 / PATH 699 / TEST 170 / ORPHAN 2）逐键比对 ⇒ 8 条不在当前输出（7 条＝修复翻转，1 条＝is_valid_combo 已接线）。
- **约束**：机械命中 = 候选线索；「定义文件外零出现」这类否定断言由**无截断枚举**支持。门自身会掩码注释/字符串并切出 `#[cfg(test)]`，故「注释里提到」不构成消费者——本 triage 的 B 类正由此而来。

## §2 总账

- 机械分层：**187 条隔离**（定义文件外零出现）· **56 条有其它提及**（其中 7 条＝真消费/盲区，1 条＝已接线，48 条＝注释/字符串/re-export/同名碰撞）。
- 当前状态：7 条已转 WIRED_OK（26ac2f60a）· 1 条基线清理（171104126）· **235 条仍在 ZERO_CONSUMER**（= 1287 条当前 ZERO 中属本批的部分）。

## §3 门系统缺陷与修复（本轮最大发现）

### 3.1 盲区：ROOTS 缺 desktop-ui（`26ac2f60a`）

`ROOTS = ["neotrix-core/src", "neotrix-core/tests", "crates", "apps", "neobot"]` —— **`desktop-ui/` 不在其中**（`apps`/`neobot` 两个目录还不存在）。⇒ `desktop-ui/src/main.rs`（唯一 .rs，~2900 行）里的消费点对门**不可见**。

**对照实验**（/private/tmp/sw_current.txt vs sw_patched.txt，补丁=仅加 `desktop-ui/src` 根）：ZERO 1294→**1287** · WIRED_OK 4185→**4193** · PATH_ONLY 700→**699**，**无任何新增条目**。翻转 7 条全部为真消费：

| 符号 | 定义 | 桌面端消费证据 |
|---|---|---|
| `nt_screen_record` | `crates/neotrix-neobot/src/lib.rs` | `desktop-ui/src/main.rs:12` `use neotrix_neobot::nt_screen_record::ScreenRecorder;` |
| `ScreenRecorder` | `.../nt_screen_record.rs` | `main.rs:99` `ScreenRecorder::new_blocking()`；`:1536` Tauri State |
| `delete_recording` | 同上 | `main.rs:1594` `state.delete_recording(&id)` |
| `get_recording` | 同上 | `main.rs:1608` `state.get_recording(&id)` |
| `is_recording` | 同上 | `main.rs:1624` `state.is_recording()` |
| `list_recordings` | 同上 | `main.rs:1569` `state.list_recordings()` |
| `PluginContract` | `.../nt_plugins.rs` | `main.rs:372` `neotrix_neobot::nt_plugins::PluginContract::audit(m)` |

**附带发现（诚实标注）**：加根后还翻转 1 条 `PATH_ONLY crates/nt-design-tokens/src/nt_theme.rs::Theme`——经查系 `tauri::Theme` **同名碰撞**（desktop-ui 里是 Tauri 类型，非 token 库），**非真消费**。转 WIRED_OK 是 name-based 判据的已知边界；基线已同步移除该行（否则成为新 stale）。

### 3.2 stale 勘正：实为 is_valid_combo（`171104126`）

初版注释（26ac2f60a）曾把存量 stale 误记为 `brain_core.rs::_replenish_budget`。**根因**：stdout（发现列表）与 stderr（FAIL 文案）在 `2>&1` 重定向文件里交错，FAIL 文本恰接在 `_replenish_budget` 行尾，被目视误读（该行本身是正常当前 ZERO 条目）。**插桩对账**（import 门模块，直接比对 known/cur/stale 集合）真相：`stale = {crates/nt-neocode-rules/src/nt_neocode_keymap.rs::is_valid_combo}`，已由 `3ceae0614`「B-4 keymap 消费闭环」接线（`neotrix-core/src/bin/nt_neocode.rs:2391` 于 `cmd_config_keymap_set` 生产调用）⇒ 门指成因 (a) 正常演进 ⇒ 清出基线。

**修复后门态**：`--strict` rc=0 · 基线 2158 = 当前 2158 · 新增 0 · **stale 0**；`--self-test` 绿（2026-10-19 实测，见 /private/tmp/sw_strict_final.txt）。

## §4 A 类已在 §3 列（7 条），B 类 48 条如下

B 类 = 有「其它文件提及」但**不构成生产消费者**（门掩码后正确判 ZERO）。三组：

- **B1 re-export-only（11 条）**＝只在 `lib.rs` 的 `pub use`/`use` 行里出现（导出 ≠ 调用）：
  - `routine_daemon_health` — `crates/neotrix-neobot/src/nt_routine.rs`
  - `is_command` — `crates/nt-neocode-rules/src/nt_neocode_gate.rs`
  - `rewind_boundary` — `crates/nt-neocode-rules/src/nt_neocode_gate.rs`
  - `looks_like_image_token` — `crates/nt-neocode-rules/src/nt_neocode_img_stage.rs`
  - `truncate_to_cap` — `crates/nt-neocode-rules/src/nt_neocode_instructions.rs`
  - `path_in_allowed_roots` — `crates/nt-neocode-rules/src/nt_neocode_permission.rs`
  - `path_in_workspace` — `crates/nt-neocode-rules/src/nt_neocode_permission.rs`
  - `resolve_auto` — `crates/nt-neocode-rules/src/nt_neocode_permission.rs`
  - `filter_lines` — `crates/nt-neocode-rules/src/nt_neocode_retention.rs`
  - `filter_sessions` — `crates/nt-neocode-rules/src/nt_neocode_sessions.rs`
  - `valid_theme_name` — `crates/nt-neocode-rules/src/nt_neocode_theme.rs`
- **B2 注释/doc 提及 only（20 条）**＝仅出现在 `///`、`//!` 或注释：
  - `AgentHome` — `crates/neotrix-neobot/src/nt_agent_home.rs`
  - `NoticeBudget` — `crates/neotrix-neobot/src/nt_antibody.rs`
  - `verify_and_decrypt` — `crates/neotrix-neobot/src/nt_channel_wecom/wecom_crypto.rs`
  - `audit_manifest_drift` — `crates/neotrix-neobot/src/nt_mcp_bridge.rs`
  - `audit_registered` — `crates/neotrix-neobot/src/nt_plugins.rs`
  - `nt_neocode_breaker` — `crates/nt-neocode-rules/src/lib.rs`
  - `verify_update` — `neotrix-core/src/l1_action/nt_io/nt_io_desktop/updater_signing.rs`
  - `NtAgentGate` — `neotrix-core/src/l1_action/nt_tui_app.rs`
  - `FetcherBackend` — `neotrix-core/src/l2_perception/nt_web_perception/fetcher.rs`
  - `WebFetcher` — `neotrix-core/src/l2_perception/nt_web_perception/fetcher.rs`
  - `nt_secrets` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/mod.rs`
  - `NtPathMode` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs`
  - `nt_shell_verb_only` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs`
  - `ProofAuthority` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
  - `VerificationRecord` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
  - `AgentOrchestrator` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_agent_orchestrator.rs`
  - `should_summarize` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_conversation_budget.rs`
  - `speculate_gate` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin.rs`
  - `ScoreBinGuard` — `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_verifier.rs`
  - `ScoreContribution` — `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_verifier.rs`
- **B3 同名碰撞（17 条）**＝提及属同名字段/局部变量/字符串（门判对；已抽 3 条微查坐实：`blocking`＝`g.blocking` 字段读、`verdict`＝`d.verdict` 字段读、`read_file`/`write_file`＝工具注册**字符串**且函数外部零真调用）：
  - `advisory` — `crates/neotrix-neobot/src/nt_assembly_audit.rs`
  - `blocking` — `crates/neotrix-neobot/src/nt_assembly_audit.rs`
  - `grant` — `crates/neotrix-neobot/src/nt_computer.rs`
  - `requires_approval` — `crates/neotrix-types/src/write_guard_types.rs`
  - `denies` — `crates/nt-neocode-rules/src/nt_neocode_permission.rs`
  - `pool_stats` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_comm.rs`
  - `sandbox` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/mod.rs`
  - `read_file` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox_entry.rs`
  - `write_file` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox_entry.rs`
  - `inventory` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_secrets.rs`
  - `revoke` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_secrets.rs`
  - `verifications` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
  - `req` — `neotrix-core/src/l5_cognition/nt_core/capability/nt_core_grounded_gate.rs`
  - `verdict` — `neotrix-core/src/l5_cognition/nt_core_gate/nt_provenance.rs`
  - `revisions` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_checkpoint.rs`
  - `assistant` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_conversation_budget.rs`
  - `accuracy` — `neotrix-core/src/l6_meta/nt_meta/nt_core_meta_auditor.rs`

## §5 C 类：187 条隔离资产（定义文件外零出现，按 zone）

### C1 crystal_plugins（`nt_crystal_core/plugins/`，**设计性孵化位**）（27 条）

plugins/mod.rs 明文：「移入此处 = 孵化位，不是删除；一旦拿到生产调用点即迁回顶层」＋ `check-crystal-plugins.sh` 强制方向律 ⇒ 无需动作（门的 ZERO 对它们是信息噪音）。

- `nt_bbox3_valid` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_cad_handoff.rs`
- `nt_handoff_valid` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_cad_handoff.rs`
- `NtCheckpoint` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_checkpoint.rs`
- `NtCheckpointStore` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_checkpoint.rs`
- `NtEnforcePosture` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_enforce_mode.rs`
- `NtPostureAudit` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_enforce_mode.rs`
- `nt_audit_entry` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_enforce_mode.rs`
- `nt_downgrade` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_enforce_mode.rs`
- `nt_effective_enforced` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_enforce_mode.rs`
- `EvalJudge` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_eval_loop.rs`
- `nt_bbox_overlap` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_figure_verify.rs`
- `nt_connector_check` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_figure_verify.rs`
- `nt_density_ok` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_figure_verify.rs`
- `nt_is_orthogonal` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_figure_verify.rs`
- `nt_snap_to_grid` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_figure_verify.rs`
- `NtFlowPredicate` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_flow_filter.rs`
- `nt_flow_matches` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_flow_filter.rs`
- `NtProbeHit` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_health_probes.rs`
- `nt_fix_first_queue` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_health_probes.rs`
- `nt_probe_long_line` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_health_probes.rs`
- `nt_probe_tab_indent` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_health_probes.rs`
- `nt_probe_trailing_ws` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_health_probes.rs`
- `NtIncrementalIndex` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_incremental_index.rs`
- `nt_sequence_scan` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_policy_sequence.rs`
- `nt_shortest_harmful` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_policy_sequence.rs`
- `nt_aggregate_flows` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_traffic_inspect.rs`
- `nt_isolation_ok` — `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_workspace.rs`

### C2 neotrix-gateway crate（被依赖，但符号无消费）（15 条）

库 crate 的 pub API 面；待 owner 裁定「接线 / 降 visibility / 保留为 API」。本批不处决。

- `HiveRouter` — `crates/neotrix-gateway/src/hive.rs`
- `delegate_task` — `crates/neotrix-gateway/src/hive.rs`
- `delegate_to_best` — `crates/neotrix-gateway/src/hive.rs`
- `CommandNativeTool` — `crates/neotrix-gateway/src/mind_modules.rs`
- `GatewayError` — `crates/neotrix-gateway/src/model_gateway.rs`
- `GatewayRequest` — `crates/neotrix-gateway/src/model_gateway.rs`
- `GatewayResponse` — `crates/neotrix-gateway/src/model_gateway.rs`
- `GatewayStats` — `crates/neotrix-gateway/src/model_gateway.rs`
- `ModelGateway` — `crates/neotrix-gateway/src/model_gateway.rs`
- `PoolStats` — `crates/neotrix-gateway/src/model_gateway.rs`
- `RouteLogEntry` — `crates/neotrix-gateway/src/model_gateway.rs`
- `get_chain` — `crates/neotrix-gateway/src/model_gateway.rs`
- `reset_monthly` — `crates/neotrix-gateway/src/model_gateway.rs`
- `with_cost_gate` — `crates/neotrix-gateway/src/model_gateway.rs`
- `with_fallback_chain` — `crates/neotrix-gateway/src/model_gateway.rs`

### C3 neotrix-neobot crate（同上）（27 条）

同 C2。注意：其中 RecordConfig/RecordStatus/RecordingEntry 属录屏族——门修复（26ac2f60a）后其直接调用族已转 WIRED_OK，这 3 个类型名从未被写全（经类型推导消费）——判「间接消费，无需单独接」。

- `sanitize_display` — `crates/neotrix-neobot/src/nt_antibody.rs`
- `preview_turn` — `crates/neotrix-neobot/src/nt_budget.rs`
- `attest_binding` — `crates/neotrix-neobot/src/nt_chat_crypto.rs`
- `verify_binding` — `crates/neotrix-neobot/src/nt_chat_crypto.rs`
- `ActionLease` — `crates/neotrix-neobot/src/nt_computer.rs`
- `ComputerBackendFactory` — `crates/neotrix-neobot/src/nt_computer.rs`
- `VerifyOutcome` — `crates/neotrix-neobot/src/nt_computer.rs`
- `revoke_lease` — `crates/neotrix-neobot/src/nt_computer.rs`
- `verify_advice` — `crates/neotrix-neobot/src/nt_computer.rs`
- `verify_after` — `crates/neotrix-neobot/src/nt_computer.rs`
- `PolicyGrade` — `crates/neotrix-neobot/src/nt_config.rs`
- `ContractAudit` — `crates/neotrix-neobot/src/nt_contract_registry.rs`
- `MismatchKind` — `crates/neotrix-neobot/src/nt_dsh_verify.rs`
- `Sampled` — `crates/neotrix-neobot/src/nt_dsh_verify.rs`
- `VerifyReport` — `crates/neotrix-neobot/src/nt_dsh_verify.rs`
- `resolve_gateway_bearer` — `crates/neotrix-neobot/src/nt_gateway/mod.rs`
- `verify_delegation` — `crates/neotrix-neobot/src/nt_identity.rs`
- `policy_decision_counts` — `crates/neotrix-neobot/src/nt_policy.rs`
- `ChainPolicy` — `crates/neotrix-neobot/src/nt_provider.rs`
- `RateLimitTranscript` — `crates/neotrix-neobot/src/nt_quota_probe.rs`
- `RecordConfig` — `crates/neotrix-neobot/src/nt_screen_record.rs`
- `RecordStatus` — `crates/neotrix-neobot/src/nt_screen_record.rs`
- `RecordingEntry` — `crates/neotrix-neobot/src/nt_screen_record.rs`
- `load_review_gate` — `crates/neotrix-neobot/src/nt_store/nt_store_antibody.rs`
- `save_review_gate` — `crates/neotrix-neobot/src/nt_store/nt_store_antibody.rs`
- `attempts_under_cap` — `crates/neotrix-neobot/src/nt_store/nt_store_handoff.rs`
- `ProposalVerdict` — `crates/neotrix-neobot/src/nt_ui_patterns.rs`

### C4 neotrix-types（2 条）

`check_write` 簇（ToolSandbox 全型：4 方法 + 错误枚举）已判死删除（5093b0fa0，判据链见 §5.1）；`ContextStrategy` 待查。

- `check_write` — `crates/neotrix-types/src/core/context/sandbox.rs`（已删，见 §5.1 处决）
- `ContextStrategy` — `crates/neotrix-types/src/core/context_strategy.rs`

### C5 其它 crates（nt-neocode-rules）（2 条）

neocode 权限门两件：待查（可能为按需激活）。

- `auto_preset` — `crates/nt-neocode-rules/src/nt_neocode_permission.rs`
- `hidden_from_model` — `crates/nt-neocode-rules/src/nt_neocode_permission.rs`

### C6 nt_shield 安全资产（**高优先**）（18 条）

逐条 wire-or-drop（安全语义最高）。至少 read_file/write_file/exec_via_platform（entry 门面）经微查确认**外部零真调用**（外部仅字符串注册键）——疑似整层未接线。

- `dismiss_on_user_message` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `is_watched` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `mark_consumed` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `resolve_mode` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `set_grace` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `set_watching` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `submit_with_mode` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs`
- `exec_via_platform` — `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox_entry.rs`
- `NtSecrets` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_secrets.rs`
- `scan_workspace` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_secrets.rs`
- `with_vault_path` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_secrets.rs`
- `NtSecretSource` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_shield_secret_collector.rs`
- `redact_preview` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_shield_secret_collector.rs`
- `NtTriggerRule` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_shield_skill_router.rs`
- `nt_route_trigger` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_shield_skill_router.rs`
- `try_add_rule` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/policy.rs`
- `find_secrets` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs`
- `nt_apply_path_mode` — `neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs`

### C8 neotrix-core 其它（96 条）

混合：含 updater_signing 2 条实锤相邻项、evidence_ledger 6 条、nt_commit_gate 8 条等；逐条分批处决。

- `NtAutoApproveHuman` — `neotrix-core/src/bin/nt_crystal_smelter.rs`
- `is_secret_value` — `neotrix-core/src/entry/config_keys.rs`
- `RuntimeLog` — `neotrix-core/src/l0_substrate/nt_core_event_runtime.rs`
- `filter_by_session` — `neotrix-core/src/l0_substrate/nt_core_event_runtime.rs`
- `filter_by_type` — `neotrix-core/src/l0_substrate/nt_core_event_runtime.rs`
- `agent_budget_status` — `neotrix-core/src/l0_substrate/nt_cost_tracker.rs`
- `budget_status` — `neotrix-core/src/l0_substrate/nt_cost_tracker.rs`
- `reset_budget_period` — `neotrix-core/src/l0_substrate/nt_cost_tracker.rs`
- `save_budget_config` — `neotrix-core/src/l0_substrate/nt_cost_tracker.rs`
- `ElfPermissions` — `neotrix-core/src/l0_substrate/nt_elf_layout.rs`
- `CheckpointStatus` — `neotrix-core/src/l1_action/nt_act/actions/core/checkpoint_persistence.rs`
- `delete_checkpoint` — `neotrix-core/src/l1_action/nt_act/actions/core/checkpoint_persistence.rs`
- `register_platform` — `neotrix-core/src/l1_action/nt_act/actions/orchestration/publish_gateway.rs`
- `SupplierOnboardingEngine` — `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_supplier_onboarding.rs`
- `approve_onboarding` — `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_supplier_onboarding.rs`
- `from_lang` — `neotrix-core/src/l1_action/nt_crystal_verifier.rs`
- `sweep_approved` — `neotrix-core/src/l1_action/nt_dialogue_tui.rs`
- `LocalIsolate` — `neotrix-core/src/l1_action/nt_infra/ai/nt_isolate.rs`
- `ExecutionPolicy` — `neotrix-core/src/l1_action/nt_infra/nt_agent_card.rs`
- `McpPermission` — `neotrix-core/src/l1_action/nt_infra/nt_agent_card.rs`
- `UsageProof` — `neotrix-core/src/l1_action/nt_infra/nt_agent_card.rs`
- `breaker_allow` — `neotrix-core/src/l1_action/nt_infra/nt_breaker.rs`
- `breaker_record` — `neotrix-core/src/l1_action/nt_infra/nt_breaker.rs`
- `breaker_states` — `neotrix-core/src/l1_action/nt_infra/nt_breaker.rs`
- `EnhancedRouter` — `neotrix-core/src/l1_action/nt_infra/nt_integration.rs`
- `scatter_gather_gated` — `neotrix-core/src/l1_action/nt_infra/nt_integration.rs`
- `AggregateStrategy` — `neotrix-core/src/l1_action/nt_infra/nt_scatter_gather.rs`
- `CapabilityAggregate` — `neotrix-core/src/l1_action/nt_infra/nt_tracing.rs`
- `TracingCollector` — `neotrix-core/src/l1_action/nt_infra/nt_tracing.rs`
- `all_aggregates` — `neotrix-core/src/l1_action/nt_infra/nt_tracing.rs`
- `trace_aggregate` — `neotrix-core/src/l1_action/nt_infra/nt_tracing.rs`
- `trace_all_aggregates` — `neotrix-core/src/l1_action/nt_infra/nt_tracing.rs`
- `check_conversation_budget` — `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs`
- `verify_bytes` — `neotrix-core/src/l1_action/nt_io/nt_io_desktop/updater_signing.rs`
- `verify_manifest_envelope` — `neotrix-core/src/l1_action/nt_io/nt_io_desktop/updater_signing.rs`
- `validate_plugin_name` — `neotrix-core/src/l1_action/nt_io/nt_io_plugin/nt_desktop_shell.rs`
- `prune_memories_to_budget` — `neotrix-core/src/l1_action/nt_model_cli.rs`
- `NtChannelHuman` — `neotrix-core/src/l1_action/nt_tui_app.rs`
- `NtTuiApp` — `neotrix-core/src/l1_action/nt_tui_app.rs`
- `with_agent_gate` — `neotrix-core/src/l1_action/nt_tui_app.rs`
- `BudgetStats` — `neotrix-core/src/l2_perception/nt_core_e8/thinking_budget.rs`
- `validate_url` — `neotrix-core/src/l2_perception/nt_web_perception/fetcher.rs`
- `sandbox_block` — `neotrix-core/src/l2_perception/nt_world/social_access/nt_payload_guard.rs`
- `ClaimStatus` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
- `accepts_proof` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
- `add_verification` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
- `authenticates` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
- `counts_as_verified` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
- `verify_claim_with` — `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`
- `checkpoint_count` — `neotrix-core/src/l4_emotion/nt_memory/nt_layer_stack.rs`
- `JudgeEntry` — `neotrix-core/src/l5_cognition/nt_core_gate/nt_judge.rs`
- `with_examples` — `neotrix-core/src/l5_cognition/nt_core_gate/nt_judge.rs`
- `NodeSync` — `neotrix-core/src/l5_cognition/nt_crystal_core/nt_cross_node_evolution.rs`
- `demote_to_member` — `neotrix-core/src/l5_cognition/nt_crystal_core/nt_cross_node_evolution.rs`
- `promote_to_leader` — `neotrix-core/src/l5_cognition/nt_crystal_core/nt_cross_node_evolution.rs`
- `verify_seed` — `neotrix-core/src/l5_cognition/nt_crystal_core/nt_star_atlas.rs`
- `DuplicateVerdict` — `neotrix-core/src/l5_cognition/nt_l5_core_bridge.rs`
- `verdict_counts` — `neotrix-core/src/l5_cognition/nt_l5_core_bridge.rs`
- `validate_delta_section` — `neotrix-core/src/l5_cognition/nt_mind/evolution/evolution_loop/nt_loop_types.rs`
- `_with_risk_gate` — `neotrix-core/src/l5_cognition/nt_mind/foundation/cleanup_engine/nt_cleaner.rs`
- `is_whitelisted` — `neotrix-core/src/l5_cognition/nt_mind/foundation/cleanup_engine/nt_cleaner.rs`
- `SentinelVerdict` — `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs`
- `audit_against_sentinel` — `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs`
- `advance_head` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `consume_new` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `consumed_count` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `effective_reward` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `is_consumed` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `receipt_count` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `recent_receipts` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `staleness_penalty` — `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/nt_commit_gate.rs`
- `RuntimeMonitor` — `neotrix-core/src/l6_meta/coordination/nt_meta_cleanup/runtime_monitor.rs`
- `audit_findings` — `neotrix-core/src/l6_meta/nt_approval.rs`
- `audit_findings_json` — `neotrix-core/src/l6_meta/nt_approval.rs`
- `add_gate` — `neotrix-core/src/l6_meta/nt_core_goal.rs`
- `resolve_gate` — `neotrix-core/src/l6_meta/nt_core_goal.rs`
- `OntologyConstraint` — `neotrix-core/src/l6_meta/nt_core_ontology.rs`
- `ReviewPipeline` — `neotrix-core/src/l6_meta/nt_core_review_pipeline.rs`
- `EvolutionVerifier` — `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_verifier.rs`
- `ScoreBin` — `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_verifier.rs`
- `is_improvement` — `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_verifier.rs`
- `nt_human_approval` — `neotrix-core/src/l6_meta/nt_core_self/mod.rs`
- `handle_timeouts` — `neotrix-core/src/l6_meta/nt_core_self/nt_human_approval.rs`
- `requires_manual_approval` — `neotrix-core/src/l6_meta/nt_core_self/nt_human_approval.rs`
- `ToolRecord` — `neotrix-core/src/l6_meta/nt_core_self/self_audit.rs`
- `clear_alerts` — `neotrix-core/src/l6_meta/nt_meta/otel_bridge/health_monitor.rs`
- `ResumeVerdict` — `neotrix-core/src/l6_meta/nt_nexus/checkpoint.rs`
- `checkpoint_tool_hook` — `neotrix-core/src/l6_meta/nt_nexus/checkpoint.rs`
- `resume_verdict` — `neotrix-core/src/l6_meta/nt_nexus/checkpoint.rs`
- `with_parent` — `neotrix-core/src/l6_meta/nt_nexus/checkpoint.rs`
- `reinforced_last_accessed` — `neotrix-core/src/l6_meta/nt_nexus/cross_session_memory.rs`
- `create_profile` — `neotrix-core/src/l6_meta/nt_permission_profiles.rs`
- `mcp_args_within_budget` — `neotrix-core/src/nt_mcp_stdio_session.rs`
- `redacted_mcp_log` — `neotrix-core/src/nt_mcp_stdio_session.rs`
- `route_d1_admit` — `neotrix-core/src/skill_registry.rs`
- `validate_specs` — `neotrix-core/src/unified_cmd.rs`

## §5.1 处决记录（2026-10-19 首轮）

### 处决 1：`check_write` 簇（ToolSandbox）——判死删除（5093b0fa0）

**判据链**（全部无截断取证）：
1. 全仓零消费者：`ToolSandbox` / `check_read` / `check_write` / `check_command` / `check_network` 的 git-grep 全量命中仅 = re-export 行（lib.rs / core/mod.rs / context/mod.rs）+ 自身测试；门 ZERO 列表含全部 4 个方法。
2. 设计草稿特征：`Default` 全空 allow-list（deny-all），无任何配置装配机具——接线即全盘拒绝，从未具备可用性。
3. 生产沙箱在别处：`nt_shield`（`policy.rs::check_network_access` 已接线 `nt_io_provider/common/factory.rs:553`；另有 sandbox_entry / human_approval / permission_profiles 面）⇒ ToolSandbox 是早期架构遗留的双重门面。
4. 无计划引用：roadmap / TODO 均不引用（仅门与 ci.yml 注释用它当**名称示例**——删后夹具/谓词测试不受影响，--self-test 复验绿）。

**执行**：已删 `crates/neotrix-types/src/core/context/sandbox.rs` + 3 处 re-export + `nt_error.rs` 的 `impl From` + 基线 4 行 + 基线注释追加处决记录；`cargo check -p neotrix-types --all-targets` 通过。
**复验门态**：`--strict` 基线 2154 = 当前 2154 · 新增 0 · stale 0；`--self-test` 绿；`nt_lock_audit` 0 可疑。

### 处决 2：`updater_signing::verify_update`（B2）——判「待接线」（安装路径未建成，非缺陷）

**判据链**：
1. 函数语义完整（先验签再防回滚，CVE-2026-95625 重放形态防御）且有测试——不是草稿，是**更新裁决原语**。
2. 现有更新面：`nt_desktop` 只有 `keygen` + `check-update` 两个命令；`cmd_check_update` 注释明示「构件密码学验证在安装时由 verify_update 执行——此处不断言验过签」⇒ **install/apply 路径尚未建成**（全仓无 download→verify→replace 流水线）。
3. `entry/update.rs` 的 `neotrix update` 走第三方 `self_update` crate（github backend，特性门 `self-update`）——独立机制、不经我方签名面；接入需清单+公钥装配，属路线图特性而非 triage 修复。
4. `desktop-ui/src/main.rs:6` 注释声明「更新签名验签 ✅ 已接线」——该文件实无 updater_signing 调用（门全量取证）；属他窗领地（只读），如实记录不径改。

**裁定**：挂起「待接线」（基线条目保留 + 基线注释注明成因）；install/apply 建成时接 `verify_update`。

### 处决 3：`redaction::find_secrets`（C6）——判死删除（2026-10-20 收尾窗）

**判据链**：
1. 已被 `find_secret_spans`（同文件，返回 rule+start+end 超集）取代；`find_secrets` 全仓零引用（无截断枚举：`rg -n 'find_secrets' --type rust` = 2 处，均为定义与旧注释；测试/文档零引用）。
2. 门态与编译：删除后默认 `cargo check -p neotrix --lib` **rc=0**、`--features sandbox --lib` **rc=0**、`cargo test -p neotrix --lib` **14323 passed / 0 failed**（钉版 1.95）。
3. 基线条目同步删除 ⇒ `--strict`：基线 **2152** · 当前 **2167** · 新增 **23**（逐条为他窗今日资产，与本处决无关）。
4. 删除同时移除「不改 find_secrets 签名 (冻结 API)」注释 —— 该注是加 spans 时的保守声明，非外部契约（全仓无消费者、无文档引用）。

**裁定**：删除（`redaction.rs`；`security-wiring-baseline.txt` 同步 −1 行）。

**同类两项改判（不删，改为待接线）**：
- `NtSecrets`（`nt_secrets.rs`，`#[cfg(feature="sandbox")]`）：完整门面（store/retrieve/list/inventory/revoke/scan_workspace + 测试），**非草稿**；先例 `verify_update` = 「完整但未接线 ⇒ 待接线」⇒ 保留，待统一入口接线上游时消费。
- `ApprovalManager` 7 方法（`human_approval.rs:183/201/285/290/295/303/324`）：删除会**级联** —— `PermissionMode`(Ask/Auto/Full) 仅被 `resolve_mode`/`submit_with_mode` 消费（全仓外部零使用；`perm_chain::PermissionMode` 是同名不同符号）⇒ 删方法会使该 pub enum 变成**新 ZERO 条目 ⇒ 门新增判红**；且 `seal/mod.rs:229/242` 仍用同文件 `ApprovalRequest`/`ApprovalRequestBuilder`（生产路径）⇒「整机删除」不成立。
- **遗留裁决**：两套权限模型并存（human_approval 的 Ask/Auto/Full vs perm_chain 的 Plan/AcceptEdits/BypassPermissions）——统一或接线属特性决策，非 triage 删除项。

## §6 安全高优先清单（跨 zone）

- **C6 nt_shield 18 条**（§5 C6 全列）：human_approval 7 条 · nt_secrets 3 条 · secret_collector 2 条 · skill_router 2 条 · policy/redaction/sandbox_entry 4 条。
- `nt_neocode_rules` 之外：`check_write`（C4，实锤→已删 §5.1）· `updater_signing::{verify_bytes,verify_manifest_envelope}`（C8，与实锤 verify_update 同文件）· `nt_payload_guard::sandbox_block` · `nt_web_perception/fetcher.rs::validate_url` · `config_keys.rs::is_secret_value` · `nt_mcp_stdio_session::redacted_mcp_log` · `nt_permission_profiles::create_profile` · `nt_approval::{audit_findings,audit_findings_json}`。
- 处置建议：**wire（接上消费者）/ drop（删）/ 降 visibility**——门自身只度量「有没有消费」，不判「该不该接线」；逐条需人判。

## §7 余量计划

1. C 类逐条处决按 zone 分批：C6/C4（安全）优先 → C2/C3（crate API 面，owner 裁）→ C8 分批。
2. 门侧后续可议：`apps`/`neobot` 两个不存在的根（死配置）清理；字段消费（`g.blocking` 形态）与类型推导消费（`RecordingEntry`）是 name-based 判据的已知边界，如要覆盖需换判据。
3. 本 triage 结论回填 TODO 票 `security-wiring-zero-consumer-triage`。

## §8 复现

```sh
# 1) 净新增清单（两版基线 comm）
git show 8f1130ee3:plugins/scripts/security-wiring-baseline.txt | sed 's/  # L[0-9]* .*//' | grep '^ZERO_CONSUMER' | sort > /tmp/new.txt
git show 399812d27:scripts/security-wiring-baseline.txt | sed 's/  # L[0-9]* .*//' | grep '^ZERO_CONSUMER' | sort > /tmp/old.txt
comm -13 /tmp/old.txt /tmp/new.txt   # ⇒ 243 条
# 2) 机械取证（逐符号全仓枚举）
rg -n '\b<符号>\b' --glob '*.rs' --glob '!target/**' --glob '!.worktrees/**' .
# 3) 门态对账
python3 plugins/scripts/ops/nt_security_wiring.py --strict      # 基线=当前=2158 · 新增 0 · stale 0
python3 plugins/scripts/ops/nt_security_wiring.py --self-test   # 绿
```

## §9 勘正记录（原地不改旧判，只追加）

- 勘正 1（171104126）：stale 误记 `_replenish_budget` → 实为 `is_valid_combo`（stdout/stderr 交错误读）。
- 勘正 2（本文件）：全量清单机械产物存于 `/private/tmp/triage_243.tsv`（临时目录，随环境清理）；上文 zone 清单为当轮快照，文件路径/行号以门与 `rg` 现查为准。
- 勘正 3（2026-10-19 同日）：本文件已从旧址 `docs/architecture/SECURITY-WIRING-TRIAGE-2026-10-19.md`（已失效）迁至 `docs/architecture/misc/audit/`（重排后记录落子目录惯例；同目录类比 = `DEADCODE-ADJUDICATION-2026-10-09.md`）；对应引用已同步（门注释 / 基线注释 / TODO）。首例处决（check_write 簇删除，5093b0fa0）记于 §5.1。
- 勘正 4（2026-10-20 收尾窗）：C6「7 删 / 3 留 / 8 设计」中 **`NtSecrets` 与 `ApprovalManager` 7 方法由「删」改判「待接线」**（理由见 §5.1 处决 3 末段；**旧判不删**）。已执行删除 = `find_secrets`（处决 3）。sandbox 窗口实测：**必须钉版 1.95**（`export PATH="$HOME/.cargo/bin:$PATH"`）——用 PATH 的 brew rustc 1.94 会因 `wasmtime-internal-wit-bindgen@48.0.6 requires rustc 1.95.0` 直接 rc=101（与 fmt 的 brew/钉版陷阱同族）。
- 勘正 5（2026-10-20 收尾窗·第二轮）：**「两套权限模型」改判 = 正交两层，非重复**（自我纠正 §5.1 处决 3 末段「遗留裁决」的措辞）——`human_approval::PermissionMode`(Ask/Auto/Full) 回答「要不要问人」（审批策略，OpenGhost 熔炼；同文件注释即写「与 RiskLevel 正交」）；`perm_chain::PermissionMode`(Plan/AcceptEdits/BypassPermissions) 回答「执行面允不允许」（权限链三档）。二者同名不同问题 ⇒ **不统一、不删除**；真实缺口 = 审批层（`ApprovalManager`）尚未挂到执行链之上（接线缺口，非命名冗余）。
