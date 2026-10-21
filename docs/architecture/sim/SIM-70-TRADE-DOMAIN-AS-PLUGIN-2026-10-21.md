# SIM-70 —— 贸易域在 NeoTrix 里以插件形式存在（DONE）

> **SIM-ID**：SIM-70（顺序分配；登记表见 `SIM-PROTOCOL.md §5` 末尾一行）
> **任务**：把用户裁定「外贸电商贸易域作为插件的形式存在于 neotrix」**落成机器可查的登记 + 门**，
> 而不是又一句文档里的断言。
> **认领/时间盒**：本窗（主窗），任务级 ≤ 4h；跨进程派发、仓内化依赖等**未决项**拆出并记为
> ADR 的触发条件，不在本窗内做。
> **配套**：`docs/architecture/adrs/ADR-TRADE-DOMAIN-AS-PLUGIN-2026-10-21.md`

## 探针（只读）

- P-1 读 `config/plugin-manifest.toml`（统一插件清单 · 薄索引）——现有 5 族 + scripts 层，
  **无贸易域**。
- P-2 读 `plugins/scripts/plugin-registry.tsv`（插件登记表，四要素列）——28 条数据行，
  **全是 tool/gate/toolset**，无域插件行。
- P-3 读 `plugins/scripts/ops/check_plugin_manifest.py`（插件清单门）——判据 C1–C6：
  **C2 loader 非空 / C3 真源可解析 / C5 count 快照漂移**；C5 用 `COUNT_SPECS` 固定表比对。
- P-4 读 `neotrix-core/src/l1_action/nt_act/nt_act_trade/`（46 个 .rs）、
  `tree_dispatch.rs`（装载点）、`crates/nt-core-capability-tree/src/market.rs`（`TRADE_MANIFEST`）。
- P-5 读 `docs/architecture/adrs/ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md` 与
  `config/capability_systems.toml`（13 套体系裁决台账，贸易域现有条目是 `trade_market_meta`）。

## 证据

- E-1 **裁定落地前的实测**：插件清单 5 族无贸易域、登记表 28 行无贸易域行、
  65 个 `check-*.sh` 无一道看这件事 ⇒ 「贸易域是插件」**没有任何机器可查的凭据**。
- E-2 贸易域四要素的真实位置：真源 `nt_act_trade/`（46 .rs）· 能力面
  `market.rs::TRADE_MANIFEST`（6 条：可执行 2 / 仅声明 3 / 脚手架 1）· 装载点
  `tree_dispatch.rs::ensure_trade_dispatchers` · 派发器 4 个 · 工具清单 4 条（**同文件并排**）。
- E-3 门的**先红后绿**：立门后未登记时 `check-trade-plugin-wiring.sh --strict` ⇒
  **2 finding（T3 家族未登记 / T4 登记表无行），rc=1**；登记两处后 ⇒ **PASS，rc=0**。
- E-4 门**可失败**：`--selftest` 6/6 夹具判对（5 死态各自判红：缺目录 / 缺装载锚点 /
  缺家族声明 / loader 空 / 清单与派发器不同数；1 活态判绿）⇒ 不是恒绿门。
- E-5 清单门连带修复并转绿：`check-plugin-manifest.sh --strict` 落地前 **2 处 C5 快照漂移**
  （`crystal_kernel_plugins.count_top_level` 写 73 实测 74、`scripts.gate_count` 写 63 实测 65，
  均为他窗增量所致）；本轮按实测改正并新增门后 ⇒ **PASS 0 finding（checked 29 records）**。
- E-6 新门进族登记：`plugins/scripts/gate-registry.tsv` 追加一行（injectable，probe =
  `--selftest`，want_rc=0）⇒ 元门 `check-gate-satisfiable.sh` 可发现它。
  ⚠️ 元门**拒在脏树跑**（它要写 tracked 文件再还原，脏树上无法区分他窗 WIP 与探针工件）⇒
  须在**干净检出**上复跑（见 E-7）。
- E-7 干净检出复跑：`git worktree add --detach` 干净树 ⇒ 元门绿（见 §验证）。

## 缺口（按影响排序）

- G-1（HIGH）**门不查「装载点是否真被调用」**：那需要反向调用链 + 判定 `#[cfg(test)]`，
  文本正则必有假阳性 ⇒ 归 `check_tool_entrypoints.py`。Owner: 工具面轮次。信号:
  门始终只报「锚点在」，从不报「被调用过」。日期: 2026-12-01。
- G-2（MEDIUM）**跨进程派发未裁决**（SIM-64 的 G-3）：若要求 agent 直接驱动产品仓的贸易数据，
  需另立 ADR 裁决派发面。Owner: 用户/架构轮次。信号: 出现「agent 要读产品仓的贸易数据」的需求。
  日期: 触发即办。
- G-3（MEDIUM）**市场清单里 4 条贸易能力无可用执行器**（3 仅声明 + 1 脚手架）：
  门只如实打印不判红。Owner: 贸易域轮次。信号: `note 贸易能力声明` 那行数字下降。日期: 2026-12-01。
- G-4（LOW）**产品仓与贸易域两码并存**：同源不同码（NeoTrix 侧进程内域 vs 独立仓产品），
  触发条件写在 ADR §4。Owner: 触发即办。日期: 触发即办。
- G-5（LOW）`config/capability_systems.toml` 里贸易域的条目描述的是**市场元数据层**，
  不是整个域 ⇒ 本轮不制造第二处贸易域登记。Owner: 能力树轮次。日期: 2026-12-01。

## 外部方案

- **不引入外部方案**：本仓已有统一的插件模型（`PLUGIN-ARCH-2026-10-13`）与插件清单门 ⇒
  缺的只是**一条登记**与**一道门**，不需要新造机制。
- 否决的备选：
  1. 把贸易域塞进族 1（晶体孵化位）—— 否决：层不对（L5 vs L1）。
  2. 并进族 2 —— 否决：族 2 是**机制**，贸易域是**域**，多域共用机制。
  3. 新起「域插件族」的抽象层 —— 否决：现在只有一个域插件 ⇒ 过早抽象。
  4. 用族 3（外部 CLI 描述符）—— 否决：贸易域是进程内能力，不是被 spawn 的外部进程。

## 落点（精确到路径）

- `config/plugin-manifest.toml` —— 族 6 `[family.trade_domain]`（四要素 + 门 + 判据说明），
  并按实测修正两处 C5 快照（`count_top_level` 74、`gate_count` 66）。
- `plugins/scripts/plugin-registry.tsv` —— `trade_domain` 数据行（四要素）+ 表头说明
  「本表也承载域插件行」。
- `plugins/scripts/ops/nt_trade_plugin_wiring.py` —— 门逻辑（T1–T5 + 缺口如实打印 + `--selftest`）。
- `plugins/scripts/check-trade-plugin-wiring.sh` —— 薄壳（与同族三壳一致：只 exec、传 `"$@"`）。
- `plugins/scripts/gate-registry.tsv` —— 新门登记一行（injectable，probe `--selftest`）。
- `docs/architecture/adrs/ADR-TRADE-DOMAIN-AS-PLUGIN-2026-10-21.md` —— 裁定、落地、否决备选、
  不决定的事、判据、如实缺口。

## 蓝图回写

- `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` —— **D-13 能力补齐矩阵**（§16）索引表
  追加一行：缺口「贸易域在插件生态里没有登记」← 方案「用户裁定（2026-10-21）」←
  落点「族 6 + 登记表行 + `check-trade-plugin-wiring.sh`」← 变硬条件「门 T1–T5 全绿」。

## 放行判定

**GO**（附条件）。条件：
1. 门必须**先红后绿**且**能失败**（自证 6/6）—— 已满足（E-3、E-4）。
2. 登记只存指针不复制正文 —— 已满足（族 6 与登记表行都只指路径与锚）。
3. 门在**干净检出**上被元门发现且可满足 —— 见 E-7。

## tripwire

| 缺口 | 信号 | 日期 | Owner |
|---|---|---|---|
| G-1 门不查「被调用」 | 门输出里永远只有「锚点在」 | 2026-12-01 | 工具面轮次 |
| G-2 跨进程派发未裁决 | 出现「agent 要读产品仓贸易数据」的需求 | 触发即办 | 用户/架构轮次 |
| G-3 贸易能力无执行器 | `note 贸易能力声明` 的「可执行」数下降 | 2026-12-01 | 贸易域轮次 |
| G-4 两码并存 | 同源不同码开始出现行为差异 | 触发即办 | 触发即办 |
| G-5 能力台账描述窄于域 | 台账条目被当成整个域的登记来用 | 2026-12-01 | 能力树轮次 |
