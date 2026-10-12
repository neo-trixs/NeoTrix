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

## 7. 本会话改的文件（4 个）

| 文件 | 改动 | 可独立提交 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs` | C1 RSI↔REA 正循环 + C2 defer 门 + 15 单测（+530） | ✅ |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_maintenance.rs` | 3.6 节养料消费 + KB 报告持久化 + Mature 接线（+120） | ✅ |
| `neotrix-core/src/bin/experience/exp_absorb.rs` | REA→RSI 收据生产端（+26） | ✅ |
| `neotrix-core/src/l1_action/nt_capability_bridge.rs` | 路由表关键词（+5） | ✅ |

⚠️ 主树另有他窗改动（`neotrix-neobot/*`、`evidence_ledger`、`experience_tree`、5 个 clone 目录、`main.go`）——**非本会话，未动、未提交、未删**。

## 8. 收工自查

### 8.1 worktree 去向

`nt_worktree_gate.sh check` exit=0；3 个既有 worktree（evo/merge-b/nt-v2）均干净、近 3h 无活动。**本会话未新建 worktree** ⇒ 无需 prune。

### 8.2 未提交改动去向

本会话 4 个文件**尚未提交**（用户未要求提交）。他窗改动不在本会话范围。

### 8.3 门状态

- `cargo check`：☑ RC=0
- `cargo test --lib`：☑ 13,271 passed / 0 failed
- `nt_lock_audit.py`：☑ 可疑 0 处
- 门红归属：**无本会话引入的红**。

## 9. 下一步建议

1. **提交**（若用户要求）：`git add` 本会话 4 个文件 → `git commit --only <同一批>` → `git log -S` 自查归属。
2. **hidden 集扩充**：当前 hidden 靠 FNV hash 25% 切分，养料 4-15 条时 hidden 可能仍偏小。可考虑养料 < N 时用多次 hash 或 reservoir sampling 增强 hidden 代表性。
3. **Mature 门后续**：C0→C1（provides 非空）已过；C1→C2 需 `metadata.wiring_evidence`（本轮已写入）。下次 kept 时 engine 会自动尝试晋升。若门拒（failed），说明 evidence_gated 未过——不需干预，门会自己裁决。
4. **KB `rsi_exam` namespace 审计工具**：已落盘 `cycle_{ts}` 报告链。可加一个小脚本 `rsi_cycle_report.py` 读取该 namespace 做跨天 transfer_ratio 趋势审计（养料质量是否在提升）。
