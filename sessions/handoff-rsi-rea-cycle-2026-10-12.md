# Handoff — RSI↔REA 正循环进化会话（2026-10-12）

## 1. 会话标识

- 窗口：主工作树
- 交接时间：2026-10-12

## 2. 目标（一句话）

> 让 NeoTrix 进化 RSI（递归自改进）能力与 REA（逆向熔炼万物）能力，
> 并把两者接成「REA 熔炼万物 → 养料喂 RSI → RSI 强化 harness → 更强 REA」的正循环。

## 3. 外部研究融合（方案架构）

| 外部源 | 取什么 | 落点 |
|---|---|---|
| AIDE² (arXiv:2609.26457) | incumbent + visible/hidden 双集评测 + keep/discard | `RsiCycle::run_cycle` 的 visible/hidden 切分与 kept 门 |
| RRSI (arXiv:2609.24972) | 正则化防过拟合：transfer 门限 + pruner | `min_transfer_ratio`（默认 0.8），低于即判过拟合丢弃 |
| MetaRSI (arXiv:2609.06396) | Data/Harness/Model 三算子 | 既有 `MetaRsiStage`（`rsi_operators.rs`）产 `meta_rsi` KV 养料 |
| REA (morluto/rea) | fail-closed 保守账本 | hidden 空 ⇒ kept=false；`nourishment_from_*_kv` 保守打分 |
| Recuris (arXiv:2608.24876) | 结构化证据定位失败 | `NourishmentUnit.source_ref` 溯源 |

## 4. 正循环闭环（代码拓扑）

```
REA 熔炼万物（吸收管线 cmd_absorb 成功）
  → 写 rea_smelt KV 收据（exp_absorb.rs 新增）
  → 后台 3.6 节读 meta_rsi + rea_smelt KV
  → RsiCycle: FNV-1a 确定性切分 visible/hidden
  → transfer 门（fail-closed: hidden 空 / 迁移比 < 0.8 ⇒ discard）
  → kept ⇒ ExperienceEntry + Strengthen(nt_mind::rsi_exam)
  → 能力网更强 → 下一轮 MetaRsiStage / 吸收更深 → 正循环
```

## 5. 已完成（R-P79 同会话生产接线）

- [x] `rsi_exam.rs` 升级 C1（+486 行）：
  - `NourishmentKind` / `NourishmentUnit` / `RsiCycleReport` / `RsiCycle` 四类型
  - `split`（FNV-1a 确定性切分）· `run_cycle`（transfer 门 fail-closed）· `kept_to_experience_payloads`
  - `nourishment_from_meta_rsi_kv`（MetaRsiStage 落盘读取端）
  - `nourishment_from_rea_smelt_kv`（REA 熔炼收据读取端）
  - 15 单测（原 3 + 新增 12，含 C2 defer 门）
- [x] **C2 迭代**（本轮）：
  - `RsiCycle.min_nourishment: usize`（默认 4）—— 养料 < 下限 ⇒ `deferred`（kept=false，reason 含 "deferred"），避免把「没凑齐」误报成「过拟合」
  - `RsiCycleReport` 落 KB `rsi_exam` namespace：`kv_set("rsi_exam", "cycle_{ts}", report_json)`，形成 version_history 链可跨天审计
  - kept 时尝试 `EvolutionAction::Mature(nt_mind::rsi_exam)`：证据门 `promotion_evidence_gate` 自行裁决（C0→C1 需 provides 非空 ✅；C1→C2 需 `metadata.wiring_evidence` 已由本 handler 写入），门不过则记 failed 不伪造晋升
- [x] 生产接线 `handlers_maintenance.rs` 3.6 节（+81 行）：
  读 `meta_rsi` + `rea_smelt` KV → RsiCycle → kept 养料 → `ExperienceRouter` + `Strengthen` + `Mature(nt_mind::rsi_exam)`
- [x] REA→RSI 养料生产端 `exp_absorb.rs`（+26 行）：吸收成功即写 `rea_smelt` KV 收据
- [x] 路由表 `nt_capability_bridge.rs`（+5 行）：`meta_rsi`/`递归自改进`/`rea_smelt`/`熔炼` → NT-MIND

## 6. 验证证据

| 项 | 实测 |
|---|---|
| `cargo check -p neotrix --lib` | RC=0，0 error |
| `cargo test -p neotrix --lib` | **13,271 passed / 0 failed / 38 ignored** |
| `rsi_exam` 模块单测 | **15 passed**（原 3 + 新增 12，含 C2 defer 门） |
| `cargo build -p neotrix --bin neotrix-experience` | RC=0 |
| `nt_lock_audit.py`（改 .rs 后重跑） | 可疑 0 处 |
| `check-naming.sh` | 存量 1541（baseline 1612，-71） |
| `nt_worktree_gate.sh check` | exit 0 |

## 7. 本会话改的文件（6 个，**已提交 `8a8e4c01e`**）

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs` | C1/C2 RSI↔REA 正循环 + trendshift 读取端（+638/-4，20 单测） |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_maintenance.rs` | 3.6 节养料消费 + KB 报告持久化 + Mature 接线（+129） |
| `neotrix-core/src/bin/experience/exp_absorb.rs` | REA→RSI 收据生产端（+26） |
| `neotrix-core/src/l1_action/nt_capability_bridge.rs` | 路由表关键词（+5） |
| `scripts/ops/nt_trendshift_feed.py` | **新增**：四榜抓取 → KB `trendshift` ns（+167） |
| `sessions/handoff-rsi-rea-cycle-2026-10-12.md` | 本文件（+97） |

⚠️ 主树另有他窗改动（`neobot.rs`/`nt_gateway/mod.rs`/`nt_routine.rs`、`dialog.rs`、`check_capability_liveness.py`、5 个 clone 目录、`main.go`）——**非本会话，未动、未提交、未删**。

## 8. 收工自查

### 8.1 worktree 去向

`nt_worktree_gate.sh check` exit=0；3 个既有 worktree（evo/merge-b/nt-v2）均干净、近 3h 无活动。**本会话未新建 worktree** ⇒ 无需 prune。

### 8.2 未提交改动去向

本会话 6 个文件**已全部提交**（`8a8e4c01e`）。工作树残留仅他窗改动。

### 8.3 门状态（提交时实测）

- `cargo check`：☑ RC=0
- `cargo test --lib`：☑ **13,274 passed / 0 failed / 38 ignored**
- `nt_lock_audit.py`：☑ 可疑 0 处
- `nt_worktree_gate.sh check`：☑ exit 0
- 门红归属：**无本会话引入的红**。

### 8.4 ⚠️ 共享工作树完整性事故（已发生，留证）

施加 `split` 的 `hidden_fraction > 0.0` 守卫时，编辑工具**返回「成功」但守卫未落盘**：
紧接的 `rg -n "hidden_fraction > 0.0"` 返回**退出码 1（零匹配）**。当时无 cargo 在跑、
文件内仅一个 `split` 定义 ⇒ 排除编译中间态，判定为**他窗并发覆盖**。

影响面：若无 `cargo test` 兜底，这次「报告成功但实际未改」会直接流进提交。
本仓纪律「报 PASS 比报东西更危险」在此再次应验。

⇒ 已重新施加 + 立即 `rg` 验证落盘（R-P16），并补 2 个回归测试钉住该语义边界。

## 9. 下一步建议

### 9.1 ✅ 正闭环已端到端验证（2026-10-12 里程碑）

```
105 条养料 → 预测筛选后 5 条 → visible 4 + hidden 1
transfer_ratio = 1.077 ≥ 0.8 → ✅ kept!
报告已落盘: rsi_exam/cycle_1791795321
```

**熔炼的 3 个仓**（均 MIT，收据 confidence=0.70 Analyzed 档）：
- `affaan-m/ECC` — instinct 系统（置信度门槛 0.7 + 数量上限 6 + SessionStart 主动注入）
- `obra/superpowers` — 可组合 skills 方法论
- `deepseek-ai/deepseek-harness` — Everything-is-a-Plugin 架构

### 9.2 二进制 REA 完整闭环（2026-10-12 第二轮）

```
真实二进制 /bin/ls
  → BinaryAnalyzer (Mach-O: 12 sections, 3 imports, 273 import fns)
  → nourishment_from_binary_analysis (import_functions=273 ⇒ conf=0.92)
  → rea_smelt 收据 (structure_resolved=true)
  → RSI cycle: transfer_ratio=1.0089 → ✅ kept!
```

**conf 递进被验证**：0.70(只读魔数) → 0.90(sections+imports+exports)
→ **0.92**(+import_functions 符号名, RuntimeVerified 上限)。

KB 状态: rea_smelt 20 条 (4@0.92, 11@0.90, 4@0.70, 1@0.50)。

### 9.3 Mature 证据门双向验证（b035234c7）

9fe601179 把 Mature 接进 RSI kept 路径, 但 Mature 本身从未被验证。
本轮补 5 个测试覆盖**双向**:

| 路径 | 测试 | 验证内容 |
|---|---|---|
| 晋升 | `mature_c0_to_c1_passes_with_provides` | provides 非空 ⇒ C0→C1 通过 |
| 晋升 | `mature_c1_to_c2_passes_with_wiring_evidence` | 写入 wiring_evidence ⇒ C1→C2 通过 |
| 拒绝 | `mature_c0_rejected_when_provides_empty` | provides 空 ⇒ 拒绝, constellation 不变 |
| 拒绝 | `mature_c1_to_c2_rejected_without_wiring_evidence` | 缺 wiring_evidence ⇒ 拒绝 |

⚠️ **首轮是假门**: 只测「通过」路径时, 把 C0→C1 门改成永远通过
⇒ 测试仍全绿 (变异存活 RC=0)。补「拒绝」路径后:
- 变异1 (忽略 provides) ⇒ `mature_c0_rejected_when_provides_empty` 红
- 变异2 (忽略 wiring_evidence) ⇒ `mature_c1_to_c2_rejected_without_wiring_evidence` 红

实现要点: `EvolutionEngine::new(&mut reg)` 持有可变借用,
C0→C1 与 C1→C2 须分两阶段独立作用域, 中间释放借用才能写 metadata
(否则 E0499 双重可变借用)。

### 9.4 关键发现：trendshift 养料永远无法单独触发 cycle

100 条 trendshift 全部 confidence ≤ 0.35（Observed 档），预测筛选（min_confidence=0.5）后只剩 0 条。
这是**正确行为**（榜单排名不该有 0.5+ 置信度），但意味着：
> 正闭环需要真实熔炼的 `rea_smelt` 收据驱动，trendshift 只能作候选来源。

### 9.3 下一步建议

1. **ECC instinct 主动注入**：ECC 的 SessionStart 自动注入 top-6 instincts 到 context；
   我们的 kept 经验停在 KB，**不会主动回流到 harness context**。
   这是 RSI 闭环的关键缺口——经验不回流 = 下一轮提案质量不提升。
2. **KB `rsi_exam` 审计工具**：报告链已落盘。可加 `rsi_cycle_report.py` 做跨天趋势审计。
3. **并发风险未解除**：`rsi_exam.rs` 已发生一次他窗覆盖。若后续仍需并行改同一模块，
   应先开独立 worktree 隔离。
