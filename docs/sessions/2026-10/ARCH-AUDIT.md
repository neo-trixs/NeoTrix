# 架构审计快照（按仓内既有判据逐门取证）

> 本文件是**生成物**（`plugins/scripts/ops/nt_arch_audit.py`），⛔ 不要手改。
> 判据**不是本工具发明的**：全部来自仓内既有门（层依赖/命名/真值面/能力活体/
> 未接线棘轮/门审计/CI 腿登记/文档 claims/漂移/装饰符号/台账蜕皮）。

## 0. 读数口径

- HEAD：`8d9ad5a6d`
- 工作树脏文件数：**0** ⇒ 干净检出 ⇒ 读数可作权威
- 门数：12；裁决分布：{'PASS': 9, 'FAIL': 3}
- 编译期判据不在本工具口径内 ⇒ 交 CI（test/clippy 腿）

## 1. 逐门裁决

| 门 | 裁决 | 耗时 | 判什么 |
|---|---|---:|---|
| 层依赖 | PASS | 1.1s | 跨层依赖方向（棘轮口径：PASS 0 new） |
| 命名 | PASS | 2.7s | 模块命名与 nt_ 前缀（advisory：PASS 不等于合规） |
| 真值面 | PASS | 7.2s | 声称存在却未编译/未接线的代码面 |
| 台账蜕皮 | PASS | 0.1s | TODO.yml 只留开放项、已完成须退场 |
| 门判据未生效审计 | PASS | 0.1s | 门「判据未生效却报绿」的假保证审计（登记面：gate-noeffect.tsv） |
| 装饰符号 | FAIL | 2.5s | 注释里的装饰符号（R-DECOR-1；只看 .rs，字符串字面量不算） |
| 未接线规格棘轮 | PASS | 0.2s | 规格写了但没接线的增量棘轮 |
| 能力活体 | PASS | 1.8s | 能力注册项是否有真实消费方 |
| CI 腿登记 | FAIL | 0.1s | 新门是否真接进 CI（未接 = 绿色无效） |
| 工具入口 | PASS | 2.0s | 工具/脚本是否有合法入口（不被旁挂） |
| 文档 claims | FAIL | 3.6s | 文档里的「已接线/已实现」等断言是否可证 |
| 文档漂移 | PASS | 57.4s | 文档指针是否漂移（路径/计数对不上） |

## 2. 非绿门的证据（失败时指名，不只报一个红）

### 装饰符号（FAIL，rc=1）

- 命令：`python3 plugins/scripts/ops/nt_decor_noise.py --scan --root .`

```
[decor-noise] FAIL —— 注释里存在装饰符号：
  .github/workflows/ci.yml  (9 处: ⚠⛔❌)
  crates/neotrix-multi-agent/src/coordinator.rs  (8 处: ⚠)
  crates/neotrix-neobot/Cargo.toml  (7 处: ★⚠⛔⭐)
  crates/neotrix-neobot/src/nt_agent.rs  (7 处: ⛔)
  crates/neotrix-neobot/src/nt_capability_canary.rs  (27 处: ⚠⛔✅⭐)
  crates/neotrix-neobot/src/nt_compaction.rs  (4 处: ⛔)
  crates/neotrix-neobot/src/nt_partial_json.rs  (8 处: ⛔)
  crates/neotrix-neobot/src/nt_prompt_guard.rs  (1 处: ⚠)
  crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs  (1 处: ⚠)
  crates/neotrix-neobot/src/nt_web.rs  (6 处: ⛔)
  crates/nt-core-capability-tree/src/dispatch.rs  (34 处: ▶⚠⛔✅⭐)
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

### 文档 claims（FAIL，rc=1）

- 命令：`bash plugins/scripts/check-doc-claims.sh`

```
[doc-claims] ⏭  跳过（同名文件 3 个，basename 无法定位消费者）: nt_agent/presets.rs
[doc-claims] ❌ 断言被代码反驳：docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md
               行：| M5 | **输出语言优先级**：用户设置 > 买家语言 > 短确认消息（OK/谢谢）继承上一条有效语言；最终 lock 覆盖一切；写完再检测语言不符即自修（`background.js:147-181, 272-2
               声称「nt_agent」零消费者；以下 24 个文件引用了 `nt_agent`：
                 crates/neotrix-neobot/src/bin/neobot.rs
                 crates/neotrix-neobot/src/lib.rs
                 crates/neotrix-neobot/src/nt_acp.rs
[doc-claims] ⏭  跳过（同名文件 378 个，basename 无法定位消费者）: mod.rs
[doc-claims] ⏭  跳过（同名文件 2 个，basename 无法定位消费者）: nt_loop_core.rs
[doc-claims] ⏭  跳过（同名文件 2 个，basename 无法定位消费者）: nt_loop_core.rs
[doc-claims] ⏭  跳过（同名文件 11 个，basename 无法定位消费者）: l5_cognition/nt_core/capability/registry.rs
[doc-claims] ⏭  跳过（同名文件 378 个，basename 无法定位消费者）: agent_guardrails/mod.rs
```
