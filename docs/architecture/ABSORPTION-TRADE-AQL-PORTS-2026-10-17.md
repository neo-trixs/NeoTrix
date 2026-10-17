# 吸收轮 SIM-70：AQL 抽样＋港口主数据（2026-10-17）

> 方式：URL-only 熔炼（NTS-B10）。许可主路径 `raw.githubusercontent.com`。
> 判定：2 强化，0 新增（零新建平行模块）；FT09/FT11-13 保持诚实缺席（缺真输入）。

## 源与许可（raw 实认）

| 源 | 许可（raw 全文） | 取用 | 判定 |
|---|---|---|---|
| `drmcoder/garment-aql-calculator`（npm/index.js + README + package.json） | MIT（Santosh Rijal / Scan ERP，`LICENSE` raw） | ISO 2859-1 Table A/II-A 表值＋三档 AQL 口径（0.65/2.5/4.0）＋decision 语义 | **强化** `production_logistics`（Rust 重写，非逐字移植） |
| `drmcoder/aql-sample-size`（同作者工具簇，README 提及） | MIT（同工具簇声明；未取代码，只作交叉存在性） | 无代码取用 | 参考 |
| `TheSor55/aql-sampling-dashboard-`（README） | 未见 LICENSE 文件 ⇒ **只取设计**（三档并行＋Accept/Reject 展示），零代码 | 设计对照 | design-only |
| UN/LOCODE（UNECE 发布；networkzone/searates/ship4wd 三源交叉一致） | 事实代码（CNSHA/SGSIN/CNNGB/CNSZX/NLRTM/…），无许可负担 | 14 港事实表 | **强化** `production_logistics` |

## 表值对账（CODE-ENFORCED）

- GII×2400→K/125/Ac7/Re8（上游 README 例，测试钉住）。
- GII×50000→N/500/21/22（标准边界，测试钉住）。
- 档外 AQL（如 3.0）拒绝——上游抛错，本实现 400（语义同源）。
- `decision`：`defects <= accept → ACCEPT`（上游同语义，测试钉住）。

## 化为已有（同会话消费者，R-P79）

- `aql_plan/aql_decide/aql_code_letter` → `POST /v1/trade/inspections/plan`（检验员直调）→ 网关表 v3 → `trade_call` 自动覆盖 → 双服 e2e 断言。
- `lookup_ports/SEA_PORTS` → `GET /v1/trade/logistics/ports` → 网关表 v3 → 双服 e2e 断言 DEHAM。
- 贸易控制台 `/trade` 页含 AQL 计算器＋港口检索区（web-first 消费）。

## 仍缺席（诚实缺口，非遗忘）

- FT09：无测量输入（缺陷数要检验员实测回填）——方案端点已供给，结论端待输入源。
- FT11/12/13：无卖方起运港＋承运人/港口映射数据源（目的自由文本无法诚实映射）——待货代主数据。
- 看板产品/物流分析：无产品主数据＋发货台账——待销售 ledger。
- PG live wire＋docker 首构：无网络/现网（见 migrations/README＋deploy README 记录）。
