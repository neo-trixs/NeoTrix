# ADR：P1-3 `capability_invoke` 执行端口追认为 B（端口 + 注册）

- 日期：2026-10-09
- 裁决人：owner 授权（"最大权限完整梳理"）—— 关闭 FOLLOWUP O3。
- 背景：`docs/sessions/2026-10/handoff-2026-10-06-capability-invoke.md` §3.1（A/B/C 三选一）、
  `docs/sessions/OPEN-DEFECTS.md:29`、`:62`。

## 裁决：B（执行端口 + 注册）即现实现，A/C 否决

### 事实（本轮逐行实测，非转述）

1. 端口签名已对齐 async：`crates/nt-core-capability-tree/src/dispatch.rs:93-94`
   `DispatchFn = fn(&str, Value, &str) -> BoxFuture<'static, Result<Value, String>>`。
2. 单存储脊柱：S4 删影子 `Table`；`spine::dispatch`（`spine.rs:427`）
   签名 `→ Result<Option<future>, String>`，None = 未注册（fail-closed）。
3. 3 个真实生产注册方：`nt_act_trade/tree_dispatch.rs:149-153`
  （`dispatch_full_cycle` 调真实 `full_cycle::execute_trade_full_cycle`，
   成功后打金丝雀；quote/genoffice 同理），经 `ensure_trade_dispatchers`
   在 `dialog` 入口与 serve 启动路径统一接线。
4. 端到端可驱动：`nt_crystal_serve.rs` `run_capability_call`
  （`market::manifest_entry` → `ensure_trade_dispatchers` →
   `spine::dispatch` → `block_on_dispatch`），本轮修好其 `dispatch::dispatch`
   旧导入（S4 已迁入 `spine::`）后编译绿；`capability-call NO-SUCH-ID`
   实测 fail-closed（exit 1 + 已知 id 清单）。
5. neobot 侧的 `register_dispatcher` 调用全在 `#[cfg(test)]`
  （`nt_http_engine.rs:1131`、`nt_capability_registry.rs:805,852` 均为 canned
   fixture），生产纪律"实现方注册自己的能力"成立。

### 否决理由

- **A（下沉独立 crate）否决**：trade 本体抽中立 crate 是最重一档，
  与"避免系统愈来愈重"直接冲突；且当前并无循环依赖需要解
  （方向 core→neobot 从未被打破）。
- **C（上移调用）否决**：把 agent 循环语义搬进 core，与既定方向相反；
  `dialog agent` 跨进程 POST 的诚实记账（`dialog.rs:88-92`）已说明边界所在。

### 诚实 caveat（追认 B 不掩盖这些）

- trade 本体多为脚手架：`full_cycle.rs:712` 自述"阶段脚手架，不是贸易引擎"。
  管道通 ≠ 业务真。业务深度缺口仍由 O2（外部权威 schema）守门。
- B 的固有 caveat 接受：core 注册器不运行的进程里能力不可执行；
  回执与 `/v1/capabilities` 必须如实报（`dispatchable_now` / `executability`
  已如此）。
- `TradeCapabilityRegistry`（实例注册表）仍无全局单例 —— 但在单存储脊柱下
  它已不是派发路径，属遗留类型，另行处理，不阻塞本裁决。

## 后续

- O3 可关闭；O2（trade schema）维持 owner-gated。
- 若未来出现 core↔neobot 真循环依赖，重开 A（本裁决不预设永久）。
