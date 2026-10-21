# SIM-71 —— agent 跨进程驱动贸易产品数据（薄 HTTP 端口）· DONE

> **SIM-ID**：SIM-71（顺序分配；登记表见 `SIM-PROTOCOL.md §5` 末尾一行）
> **任务**：把用户裁定「跨进程接线：agent 直接驱动产品数据」落成**可跑的派发面**，
> 并把「不许平行适配器」「失败不许伪装成空数据」这两条纪律**变成机器可查的门**。
> **认领/时间盒**：本窗（主窗），任务级 ≤ 4h。
> **配套**：`docs/architecture/adrs/ADR-TRADE-PRODUCT-CROSS-PROCESS-2026-10-21.md`

## 探针（只读）

- P-1 读 `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs`：派发函数签名
  `fn(&str, Value, &str) -> BoxFuture<Result<Value, String>>`、注册体 `pairs: [(&str, DispatchFn); N]`、
  工具清单 `trade_tool_manifests()`（当时 4 条，与 4 个派发器并排）。
- P-2 读 `crates/nt-core-capability-tree/src/market.rs`：`TRADE_MANIFEST`（6 条）+ `OFFICE_MANIFEST`
  （独立清单 + `compiled_manifest_entries()` 并链的**既有做法**）。
- P-3 读产品仓契约 `nt-trade/crates/trade-api/assets/openapi.yaml`（104 paths）——
  产品的贸易事实面（客户/合同/出运/信用证/统一队列）。
- P-4 读 `neotrix-core/Cargo.toml`：`reqwest`（async + rustls）**已在依赖里** ⇒ 不必加新 crate
  （crates.io 不可达 ⇒ 加依赖是硬阻塞）。
- P-5 读 `git status`：`market.rs` / `dispatch.rs` **是他窗 WIP**（M）⇒ 本轮**不碰**
  （碰了 `--only` 提交会把他的改动卷进来）。

## 证据

- E-1 **能力面不重叠**（这是「不是平行适配器」的根据）：仓内 4 条 = 报价谈判 / 外贸全链路 /
  贸易知识库 / 文档链（**算与知识**）；产品的 104 个端点 = 业务事实（客户/合同/出运/信用证/队列）。
  ⇒ 新接的两条能力在仓内**本来就不存在** ⇒ 不构成第二套同能力实现。
- E-2 端口实现：`nt_trade_product_client.rs`（`ProductApi`：`from_env` / `new` / `get_json`），
  **只读**（无写方法）、**不缓存**、**无业务规则**（不复制产品的 DTO/状态机/金额口径）。
- E-3 失败语义：未配置 ⇒ `NotConfigured`；不可达 ⇒ `Transport`；非 2xx ⇒ `Status{code, body}`；
  非 JSON ⇒ `Decode`。**任何一条都不是空列表** ⇒ 派发面**明确报错**。
- E-4 派发接线：两条产品派发器（`trade_product_queue` → `GET /v1/queue`、
  `trade_product_customers` → `GET /v1/customers`）进脊柱注册表；入参 `{limit?}`（缺省 50、上限 200，
  **与产品同口径**）⇒ 工具清单 4→**6**、派发器 4→**6**（同增 ⇒ 装载点门 T5 仍绿）。
- E-5 门加了 T6（端口在位 + 只读 + 产品派发器与产品工具清单同数）⇒ `--selftest`
  **7/7 夹具判对**（6 死态各自判红 + 1 活态判绿）⇒ 门仍可失败。
- E-6 真树跑门 ⇒ **PASS**（T1 47 .rs / T5 6==6 / T6 端口只读、产品派发器 2==2）✓。
- E-7 端口自身测试（4 个，`neotrix-core` 内）：缺配置被拒、产品 JSON 原样取回、
  非 2xx 带状态码与响应体、非 JSON 报解码错、连不上报传输错（**不是空列表**）。

## 缺口（按影响排序）

- G-1（HIGH）**市场清单未加**（`market.rs` 是他窗 WIP ⇒ 本轮不碰）⇒ 这两条能力当前是
  **「已接线、未上架」**。Owner: 能力树轮次（或他窗提交后立刻补）。
  信号: `manifest_ids()` 里查不到 `trade_product_queue`。日期: 2026-10-22。
  ⇒ 配方（与 `OFFICE_MANIFEST` 同款）：加 `TRADE_PRODUCT_MANIFEST`（2 条，
  `executability: Executable`，`input_schema_json` 照产品的 `{limit?}` 写），
  并在 `compiled_manifest_entries()` 处并链。
- G-2（MEDIUM）**只读**：写端点（建合同/推进信用证/收款）**刻意未接**（ADR §4.1）——
  写要带幂等键 + 审计归因 + 审批，旁路写入会绕过它们。Owner: 触发即办。日期: 触发即办。
- G-3（MEDIUM）**门不查「产品端点还在不在」**：端口调的是产品的 URL 路径，
  若产品改路径，仓里不会红（只在运行时显式报错）。Owner: 观测/契约轮次。
  信号: 调用日志里「产品不可达」变多。日期: 2026-12-01。
- G-4（LOW）**调用方还没有**：端口与派发器已就位，但**当前没有任何 agent 流程真去调它**
  ⇒ 「接线」已完成，「用起来」未完成。Owner: 下一轮业务流。日期: 2026-11-04。

## 外部方案

- **不引外部件**：`reqwest` 已在仓内依赖里（async + rustls）⇒ 零新依赖
  （crates.io 不可达 ⇒ 加依赖是硬阻塞）。
- 否决的备选（理由见 ADR §3）：共享产品的 SQLite 文件 / 把产品域代码搬进 NeoTrix /
  在产品里加 MCP server / 复用仓内 `/v1/trade/*` 转发 / 端口侧缓存。

## 落点（精确到路径）

- `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_product_client.rs`（新，端口 + 4 测试）
- `neotrix-core/src/l1_action/nt_act/nt_act_trade/mod.rs`（注册模块，+1 行）
- `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs`
  （+2 树 id、+2 派发器、+2 工具清单、注册表 4→6）
- `plugins/scripts/ops/nt_trade_plugin_wiring.py`（门加 T6 + 2 个夹具）
- `plugins/scripts/gate-registry.tsv`（门的说明补 T6 与夹具数）
- `docs/architecture/adrs/ADR-TRADE-PRODUCT-CROSS-PROCESS-2026-10-21.md`
- `docs/architecture/sim/SIM-71-TRADE-PRODUCT-CROSS-PROCESS-2026-10-21.md`（本件）

## 蓝图回写

- `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` —— **D-13 索引**追加一行：
  缺口「agent 读不到产品的贸易事实（产品是唯一事实源，仓内只是计算/知识面）」←
  方案「薄 HTTP 端口 + 两条脊柱派发器（ADR-TRADE-PRODUCT-CROSS-PROCESS）」←
  落点「`nt_trade_product_client.rs` + `tree_dispatch.rs` + 门 T6」←
  变硬条件「门 T1–T6 全绿（含 `--selftest` 7/7 可失败）」。

## 放行判定

**GO**（附条件）。条件：
1. 端口必须**只读且无业务规则** ⇒ 门 T6 判红（写方法出现即红）。
2. 失败必须**显式报错**、不得伪装成空数据 ⇒ 端口测试覆盖四条失败路径。
3. **未上架要说清**：市场清单因他窗 WIP 未加 ⇒ 在 ADR §4.2 与 G-1 **显式记录**，不假装已上架。

## tripwire

| 缺口 | 信号 | 日期 | Owner |
|---|---|---|---|
| G-1 市场清单未加 | `manifest_ids()` 查不到 `trade_product_queue` | 2026-10-22 | 能力树轮次 |
| G-2 写端点未接 | 出现「agent 要建合同」的需求 | 触发即办 | 触发即办 |
| G-3 产品路径漂移 | 日志里「产品不可达/404」变多 | 2026-12-01 | 契约轮次 |
| G-4 没有调用方 | 端口的调用计数恒为 0 | 2026-11-04 | 业务流轮次 |
