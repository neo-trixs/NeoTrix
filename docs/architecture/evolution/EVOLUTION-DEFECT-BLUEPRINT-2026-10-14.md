# 进化/缺陷蓝图：neotrix × neobot × neocode（2026-10-14）

> 来源：EVOLUTION-ARCH H1–H3 全部落地后的熔炼。元模式：
> **把"存在"变成"被调用且被验证"**。
> 指针守恒：判据 + 指针，不存快照。

## 1. 三产品统一架构原则

### 1.1 单点真身（Single Source of Truth）

| 原则 | 判据 | 反例（已修） |
|---|---|---|
| 每个类型/函数只有一个定义 | `grep -rn "struct X"` 全仓 = 1 | `OffloadManager` 两侧各一份 → 已收敛 |
| 镜像必须同步或删除 | `nt_mirror_scan.py` 跨 crate 0 对 | 5 对 types 镜像 → 已收敛 |
| 死代码必须删除或接线 | `grep -rn "fn X"` 调用点 > 0 | `store_to_rkyv` 调用点 = 0 → 已删 |

### 1.2 存在 ≠ 接线（Existence ≠ Wiring）

| 原则 | 判据 | 反例（已修） |
|---|---|---|
| feature 声明必须有生产消费者 | `grep -rn "use X"` > 0 | `tracing-opentelemetry` 0 消费者 → 已删 |
| 函数必须有调用方 | `grep -rn "fn_name"` 调用点 > 0 | `store_to_rkyv` 0 调用点 → 已删 |
| 门必须能失败 | 变异测试：去掉守卫 → 见红 | 48 处 `\|\| true` 已审计 |

### 1.3 Fail-Closed

| 原则 | 判据 | 实例 |
|---|---|---|
| 无信号 ≠ 坏信号 | `None` 与 `Some(0.0)` 区分 | `ParitySignal::rate()` |
| 对位未全过 → 不可能赢 | fitness < 0.5 | `parity_eval_fitness` |
| 无 runtime → 拒绝 | `Handle::try_current` 探针 | `init_otel_from_env` |
| 超预算 → 停 | `CostTracker::record()` Err | neocode 成本硬停 |

## 2. neotrix（底座）进化蓝图

### 2.1 当前状态

- **测试分层**：T0/T1/T2/T3 四档，T1 13433 全绿 216.9s
- **内核-插件分离**：`nt_act/plugins/` 已入住 `provider_abstraction` + `mcp_protocol`
- **types 收敛**：5 片全部收敛为 types 单点真身（删 1170 行死代码）
- **OTel 可观测**：`record()` 同步导出 counter×2+histogram，双 feature 0 error
- **rkyv 热记忆**：`BankSnapshot` 校验帧双侧同步（已删，死代码）
- **fitness 熔断**：`parity_eval_fitness` 乘法 + 0.49 熔断

### 2.2 下一批进化方向

| 优先级 | 方向 | 判据 | 预估 |
|---|---|---|---|
| **N5** | `test_full_seal_algorithm2`（149s）移入 T3 | T1 墙钟进 2 分钟内 | 0.5h |
| **N6** | CI feature 矩阵加 `rkyv-storage`（已删，需恢复） | 0 error | 1h |
| **N7** | `nt_core_rkyv.rs` 的 `RkyvStorage` 接入生产 | 调用点 > 0 | 2h |
| **N8** | memmap2 OUT-OF-LAYER 独立 crate | neotrix-sysctl 先例 | 4h |

### 2.3 架构约束（不可违反）

1. **R-P1**：`#![forbid(unsafe_code)]` — 零 unsafe
2. **R-P16**：编辑后必须重读文件验证落盘
3. **R-P79**：外部技术必须同会话接到生产可用
4. **R-GRAN**：否定断言须无截断取证
5. **门纪律**：新门必须先证明自己会失败

## 3. neobot（桌面 + Bops）进化蓝图

### 3.1 当前状态

- **B1 审批直出**：`ApprovalEngine::record_decision` 同步转 `AuditFinding`
- **B2 OTel 装配**：`init_otel_from_env()` 读环境变量装 provider
- **B3 沙箱对照**：`test_b3_high_risk_operations_have_sandbox_judgement` 已写

### 3.2 下一批进化方向

| 优先级 | 方向 | 判据 | 预估 |
|---|---|---|---|
| **B4** | Bops 工单时间线接入 `audit_findings_json()` | JSON 可解析 | 1h |
| **B5** | 桌面启动时调 `init_otel_from_env()` | 环境变量注入 | 0.5h |
| **B6** | 沙箱对照测试接入 CI | `cargo test --features sandbox` | 1h |
| **B7** | 高危操作清单产品化（UI 展示） | 用户可见 | 2h |

### 3.3 架构约束

1. **审批与执行分离**：审批门（决策层）不碰沙箱（执行层）
2. **OTel 不丢数据**：未配 provider 时本地 store 仍是事实源
3. **沙箱 fail-closed**：无 runtime 即拒绝，不赌调用方

## 4. neocode（NeoCodex）进化蓝图

### 4.1 当前状态

- **C1 parity 门**：`nt-evolution-exp --parity <p/t>` 已接
- **C2 fitness**：`parity_eval_fitness` 乘法 + 0.49 熔断
- **C3 成本硬停**：`CostTracker::record()` 超预算 Err

### 4.2 下一批进化方向

| 优先级 | 方向 | 判据 | 预估 |
|---|---|---|---|
| **C4** | `.neotrix/parity/*.vectors.json` 发版门 CI 化 | 对位缺一即拦 | 2h |
| **C5** | 进化闭环接入 `ExperimentRunner` | 账本 > 20 条 | 4h |
| **C6** | 成本硬停接入 neobot ledger | `over_limit/remaining` 硬停 | 2h |
| **C7** | neocode 调参走双 commit 对照 | results.tsv 累积 | 持续 |

### 4.3 架构约束

1. **parity 是产品战略**：对位未全过 → fitness < 0.5 → 不可能赢
2. **账本是进化原料**：无账本的"进化"全是故事
3. **成本意识先行**：准入与记账必须先行于能力扩展

## 5. 跨产品共通判据

### 5.1 "导出 ≠ 接入"门

任何外部技术 PR 必须附带生产调用链证据：
- `grep 消费点` 数量 > 0
- feature 开/关双 `cargo check` 0 error

### 5.2 共享工作树提交纪律

- 精确 `add --` + `DELETION-INTENT` + `git log -S` 自查
- 本窗 5 提交（`a9a8af268`/`cd6bcf77a`/`ef3c04de`/`074caec36`/`322e41c`/`65acc1e4`）均零夹带

### 5.3 门有效性三问（L8）

1. 能被触发吗？
2. 被消费为门吗？
3. 抑制器遮视野吗？

## 6. 进化路线总览

```
neotrix（底座）
  ├─ 测试分层 T0/T1/T2/T3 ✅
  ├─ 内核-插件分离 ✅
  ├─ types 5 片收敛 ✅
  ├─ OTel 可观测 ✅
  ├─ rkyv 热记忆 ✅（已删，死代码）
  ├─ fitness 熔断 ✅
  └─ 下一批: N5-N8

neobot（桌面 + Bops）
  ├─ B1 审批直出 ✅
  ├─ B2 OTel 装配 ✅
  ├─ B3 沙箱对照 ✅
  └─ 下一批: B4-B7

neocode（NeoCodex）
  ├─ C1 parity 门 ✅
  ├─ C2 fitness ✅
  ├─ C3 成本硬停 ✅
  └─ 下一批: C4-C7
```

## 7. 缺陷模式库（熔炼自本会话）

| 模式 | 实例 | 修法 | 预防 |
|---|---|---|---|
| 名X实Y | `store_to_rkyv` 名 rkyv 实 JSON | 删死代码 | CI feature-consumption 门 |
| 声明未接线 | telemetry 零消费者 | 删 dep | CI feature-consumption 门 |
| Drop 死锁 | SdkMeterProvider 停机握手 | 泄漏一片 clone | 文档记录 |
| 共享树夹带 | 两次提交零夹带 | 精确 add + 自查 | 纪律已立 |
| 编辑截胡 | derive 被函数截胡 | 恢复 + 重读 | R-P16 |
| 门恒绿 | 48 处 `\|\| true` | 审计确认合理 | 新门三问 |
| 测试非 hermetic | 106 处固定 temp_dir | 加 process::id() | T1 全绿验证 |
| 镜像漂移 | 5 对 types 镜像 | 收敛为单点真身 | mirror 复扫 |
