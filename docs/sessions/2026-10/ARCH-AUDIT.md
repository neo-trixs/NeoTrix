# 架构审计快照（按仓内既有判据逐门取证）

> 本文件是**生成物**（`plugins/scripts/ops/nt_arch_audit.py`），禁止 不要手改。
> 判据**不是本工具发明的**：全部来自仓内既有门（层依赖/命名/真值面/能力活体/
> 未接线棘轮/门审计/CI 腿登记/文档 claims/漂移/装饰符号/台账蜕皮）。

## 0. 读数口径

- HEAD：`c2f54e10f`
- 工作树脏文件数：**311** ⇒ **脏树读数只用于定位，不用于宣称**（AGENTS.md：数字只信干净检出）
- 门数：12；裁决分布：{'PASS': 10, 'FAIL': 2}
- 编译期判据不在本工具口径内 ⇒ 交 CI（test/clippy 腿）

## 1. 逐门裁决

| 门 | 裁决 | 耗时 | 判什么 |
|---|---|---:|---|
| 层依赖 | PASS | 1.1s | 跨层依赖方向（棘轮口径：PASS 0 new） |
| 命名 | PASS | 3.0s | 模块命名与 nt_ 前缀（advisory：PASS 不等于合规） |
| 真值面 | PASS | 14.9s | 声称存在却未编译/未接线的代码面 |
| 台账蜕皮 | PASS | 0.1s | TODO.yml 只留开放项、已完成须退场 |
| 门判据未生效审计 | PASS | 0.3s | 门「判据未生效却报绿」的假保证审计（登记面：gate-noeffect.tsv） |
| 装饰符号 | FAIL | 2.7s | 注释里的装饰符号（R-DECOR-1；只看 .rs，字符串字面量不算） |
| 未接线规格棘轮 | PASS | 0.2s | 规格写了但没接线的增量棘轮 |
| 能力活体 | PASS | 1.9s | 能力注册项是否有真实消费方 |
| CI 腿登记 | FAIL | 0.1s | 新门是否真接进 CI（未接 = 绿色无效） |
| 工具入口 | PASS | 2.0s | 工具/脚本是否有合法入口（不被旁挂） |
| 文档 claims | PASS | 4.5s | 文档里的「已接线/已实现」等断言是否可证 |
| 文档漂移 | PASS | 58.8s | 文档指针是否漂移（路径/计数对不上） |

## 2. 非绿门的证据（失败时指名，不只报一个红）

### 装饰符号（FAIL，rc=1）

- 命令：`python3 plugins/scripts/ops/nt_decor_noise.py --scan --root .`

```
[decor-noise] FAIL —— 注释里存在装饰符号：
  .github/workflows/ci.yml  (10 处: ⚠⛔❌)
  crates/neotrix-multi-agent/src/coordinator.rs  (8 处: ⚠)
  crates/neotrix-neobot/src/nt_agent.rs  (7 处: ⛔)
  crates/neotrix-neobot/src/nt_compaction.rs  (4 处: ⛔)
  crates/neotrix-neobot/src/nt_prompt_guard.rs  (1 处: ⚠)
  crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs  (1 处: ⚠)
  crates/nt-core-capability-tree/src/market.rs  (27 处: ⚠⛔⭐)
  docs/notes/absorption-ts-2026-10-21/w4-backup/nt_agent_exec.rs  (2 处: ⚠⛔)
  docs/notes/absorption-ts-2026-10-21/w4-backup/nt_agent_types.rs  (1 处: ⛔)
  neotrix-core/src/bin/nt_train_export.rs  (1 处: ⛔)
  neotrix-core/src/l1_action/nt_file_ability/capability.rs  (1 处: ⛔)
```

### CI 腿登记（FAIL，rc=1）

- 命令：`python3 plugins/scripts/ops/nt_ci_wiring.py`

```
=== CI 步骤接线结构检查 ===
── (O) 依赖排序：读 dist 必须在 build 之后 ──
  ✅ 通过
── (U) 不可达/静默放行检测 ──
  ❌ ci.yml /「Reflex-mechanism gate (8 reflection crit」是门但设了 continue-on-error ⇒ 失败不红，等于删了这道门。
── (L) 本地门 ↔ CI 双向对账（不判红，只报告覆盖缺口）──
  ⓘ  scripts/ops/capability_inventory_gate.py 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖
  ⓘ  scripts/ops/check-discarded-inputs.py 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖
  ⓘ  scripts/ops/check-token-drift.py 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖
  ⓘ  scripts/ops/check_derived_freshness.py 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖
  ⓘ  scripts/ops/check_layer_map_consumers.py 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖
  ⓘ  scripts/ops/check_office_op_table.py 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖
```
