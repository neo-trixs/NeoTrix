# 熔炼结论：neotrix / neobot / neocode 核心建议（2026-10-14）

> 来源：EVOLUTION-ARCH H1–H3 十项工作（T1 13→0、内核插件分离×2、nt-audit 收编、
> OTel、rkyv、fitness）的蒸馏。元模式只有一条：
> **把"存在"变成"被调用且被验证"**。
> 状态与验证细节见 `EVOLUTION-ARCH-2026-10-14.md §13–19`；实施落点见本文件各条。

## neotrix（底座）：守住"裁判有效性"

- **N1** `test_full_seal_algorithm2`（149s）移入 T3 —— T1 墙钟 68% 的离群点。
  落点：`seal_core/self_iterating/mod.rs` `#[ignore]`（已做）。
- **N2** 新门三问强制化（能被触发吗/被消费为门吗/抑制器遮视野吗）
  + 出生证明（`--selftest` 双态 + 变异证据）。
  落点：`plugins/scripts/ops/nt_new_gate_checklist.md`（已做）。
- **N3** R-P1 例外通道冻结为 OUT-OF-LAYER 独立 crate（neotrix-sysctl 先例）。
  依据：memmap2 文件映射构造全 `unsafe fn`（0.9.11 实证），core 内永不开洞。
  落点：`store.rs`/`persist.rs` 注释 + feature 保留声明（已做）。
- **N4** types 5 对不"清理"、要"立真身"（公共位置单点真身）。
  现状：跨 crate 0 对，5 对是 types 内部真依赖。deferred：待干净树独立窗口，
  先动最小片 `offload`，mirror 复扫验收。

## neobot（桌面 + Bops）：把"确定性审计"变成产品功能

- **B1** Bops 审批流直出标准 findings。落点：`ApprovalEngine::record_decision`
  同步转 `AuditFinding`（Denied=Security/High，Approved=Security/Low），
  `audit_findings()`/`audit_findings_json()` 供工单时间线（已做，测试绿）。
  职责分离：放行风险的内容审计归 fn-drift/mirror-scan，不在此加权。
- **B2** 桌面可观测用 `telemetry` feature，不自建上报。落点：`record()` 已同步
  导出 counter×2+histogram（已做）；`init_otel_from_env()` 读
  `OTEL_EXPORTER_OTLP_ENDPOINT` 装 OTLP/gRPC provider（已做，4 测试绿）。
  硬约束（sample 实证）：① 无 Tokio runtime 上下文即 panic ⇒ 先探针后装；
  ② `SdkMeterProvider` 的 Drop 做同步停机握手，单线程 runtime 下死锁、
  进程退出时 global 析构同样挂起 ⇒ 安装后故意泄漏一片 clone（进程级单例，
  成本一 Arc）。调用约定：async main 启动后、首次 `record()` 前调一次。
- **B3** Bops 高危操作配"沙箱关/开"对照冒烟（`nt-evolution-exp` 对照方法论）。
  待做：待 Neobot UI 审计窗口先定高危清单，本窗不等（避免跨窗抢文件）。

## neocode（NeoCodex）：parity 就是产品战略本身

- **C1** `.neotrix/parity/*.vectors.json` 升格为发版门：
  `nt-evolution-exp --parity <p/t>`（已做），对位缺一即拦（先人执行，后 CI 化）。
  现状：levenshtein + response-cache 两套 vectors + reference 均在位。
- **C2** 进化闭环只用 `ExperimentRunner + fitness`（Rust 唯一真源，Python 版已删）。
  先攒 20 条 results.tsv 账本，再谈自动调参（无账本的"进化"全是故事）。
- **C3** 成本硬停已在位：`CostTracker::record()` 超预算 Err（fail-closed，有测试）。
  neobot 侧 ledger/quota JSON 是他窗在途工作，本窗不碰。

## 共通判据（跨三产品）

- **G1** "导出 ≠ 接入"门：外部技术 PR 附生产调用链证据（`grep 消费点` 数 +
  feature 开/关双 `cargo check`）。落点：并入 N2 清单（已做）。
- **G2** 共享工作树提交纪律：精确 `add --` + `DELETION-INTENT` + `git log -S` 自查。
  本会话 `a9a8af268`/`cd6bcf77a` 均零夹带（方法见 EVOLUTION-ARCH §12 尾）。
