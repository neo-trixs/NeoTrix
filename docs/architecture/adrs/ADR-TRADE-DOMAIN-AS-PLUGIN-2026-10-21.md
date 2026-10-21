# ADR：外贸电商贸易域在 NeoTrix 里**以插件的形式存在**

- 状态：**已批准（2026-10-21，用户裁定）· 族 6 登记 + 装载点门已落地并验证**
- 日期：2026-10-21
- 关联：`ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md` · `config/plugin-manifest.toml` ·
  `plugins/scripts/plugin-registry.tsv` · `plugins/scripts/check-trade-plugin-wiring.sh` ·
  `docs/architecture/sim/SIM-70-TRADE-DOMAIN-AS-PLUGIN-2026-10-21.md`
- 一句话：**贸易域不是一个「碰巧住在 L1 的模块」，它是一个插件** —— 它的真源、它的能力面、
  它的装载点、校验它的门，四要素齐全并在插件生态里登记；「它是插件」这句话从此可被机器查证。

---

## 0. 问题：这句话当时没有任何机器可查的凭据

2026-10-21 用户裁定：「外贸电商贸易域作为插件的形式存在于 neotrix」。落地前实测：

| 组成 | 实际在哪 | 状态 |
|---|---|---|
| 真源（代码） | `neotrix-core/src/l1_action/nt_act/nt_act_trade/`（L1，46 个 .rs） | 在位 |
| 能力面（清单） | `crates/nt-core-capability-tree/src/market.rs` 的 `TRADE_MANIFEST`（6 条贸易条目） | 在位 |
| 装载点 | 同目录 `tree_dispatch.rs` 的 `ensure_trade_dispatchers` / `register_tree_dispatchers`（4 个派发器） | 在位 |
| **插件清单登记** | `config/plugin-manifest.toml` 的 5 个族 | **没有贸易域** |
| **插件登记表登记** | `plugins/scripts/plugin-registry.tsv` | **没有贸易域行** |
| **校验它的门** | 全仓 65 个 `check-*.sh` | **没有一道路贸易域插件的** |

⇒ **删掉整个贸易域目录，`check-plugin-manifest.sh` 仍然全绿。** 这正是本仓最怕的形态：
「建成未用却看着健康」。声明与现实之间没有任何机器可查的连接。

## 1. 裁定

贸易域在 NeoTrix 里**以插件的形式存在**。模型仍是既有的统一四要素
（`PLUGIN-ARCH-2026-10-13` §三）：

```
PluginRecord = {id, kind, source_of_truth, loader, gate}
```

## 2. 落地形式

| 要素 | 值 | 谁看守 |
|---|---|---|
| `id` | `trade_domain` | 门 T3/T4 |
| `kind` | `rust-module`（进程内域插件） | 门 T4 |
| `source_of_truth` | `neotrix-core/src/l1_action/nt_act/nt_act_trade/`（目录即真源） | 门 T1 + 清单门 C3 |
| `loader` | `neotrix-core::l1_action::nt_act::nt_act_trade::tree_dispatch::ensure_trade_dispatchers` | 门 T2 + 清单门 C2 |
| `gate` | `plugins/scripts/check-trade-plugin-wiring.sh` | 门本身 |

配套两处登记（**指针守恒：只存指针，不复制正文**）：

- `config/plugin-manifest.toml` 新增**族 6** `[family.trade_domain]`（聚合索引），
  含真源、能力面清单路径、装载点、门与判据说明；
- `plugins/scripts/plugin-registry.tsv` 新增 `trade_domain` 数据行（登记表的四要素行）。

## 3. 为什么不是别的形式（否决备选）

| 备选 | 否决理由 |
|---|---|
| 放进族 1（晶体孵化位插件） | **层不对**：族 1 在 L5 `nt_crystal_core/plugins/`，贸易域在 L1 ⇒ 方向律与分层门都不允许 |
| 并进族 2（`capability_plugins`） | 族 2 描述的是**机制**（脊柱派发面），不是**域**；贸易、office、memory 等多个域共用同一机制 ⇒ 机制与域混在一族会让「哪个域声明了什么能力」查不出来 |
| 当成 scripts 族的一行 | 贸易域不是脚本（无命令、无 probe 参数、无 CI 直跑形态）⇒ 塞进脚本族会让 `loader` 列的语义（命令）被扭曲 |
| 当成族 3（外部 CLI 描述符） | 族 3 是**被 spawn 的外部 agent/进程**（stdin JSON → stdout）；贸易域是**进程内能力**（经脊柱派发）⇒ 形态不符 |
| 新起一个「域插件族」的抽象层 | 现在只有一个域插件 ⇒ **为一家开一族**是过早抽象（NTS-B10 精神：不为不存在的需求建结构） |

## 4. 这条 ADR **不决定**的事（边界）

1. **不决定产品仓 `nt-trade` 的部署形态**：它仍是独立仓、独立部署（产品侧 ADR-0001/0003/0005），
   本 ADR 不动那套。
2. **不决定贸易域与产品仓的代码关系**：当前 NeoTrix 侧是**进程内域**，产品仓是**独立实现**；
   两者同源但不同码。**触发条件**（命中即另立 ADR，不在本 ADR 内顺手做）：
   - 要求「同一个部署里，NeoTrix 的 agent 直接驱动产品仓的贸易数据」⇒ 需要**跨进程派发**（SIM-64 的 G-3）
     ⇒ 另立 ADR 裁决派发面；
   - 要求「贸易域的代码只有一份，两边共用」⇒ 需要**仓内化/依赖化**决策（跨仓依赖的版本与发布纪律）。
3. **不改脊柱派发机制**：贸易域的派发面仍是 `tree_dispatch` + `ensure_trade_dispatchers`，
   本 ADR 只把它**登记为插件**并加门，不改机制。

## 5. 判据（怎么知道这条 ADR 被遵守）

1. `bash plugins/scripts/check-trade-plugin-wiring.sh --strict` 绿，且 `--selftest` 6/6 夹具判对
   （5 死态各自判红 + 1 活态判绿 ⇒ 门可失败，不是恒绿门）。
2. **删掉贸易域目录** ⇒ 门 T1 红（真源不在位）。
3. **把 `[family.trade_domain]` 从插件清单里删掉** ⇒ 门 T3 红（贸易域不再是插件）。
4. **把登记表行的 loader 清空** ⇒ 门 T4 红（模型的定义：loader 必填）。
5. **只加工具清单不加工发器（或反之）** ⇒ 门 T5 红（能力面虚标）。
6. `config/plugin-manifest.toml` 的 `scripts.gate_count` 与实测 `ls plugins/scripts/check-*.sh | wc -l` 一致
   （清单门 C5 守着 ⇒ 新门进族必须同步快照）。

## 6. 如实记录的缺口（不判红，也不静默）

- 能力市场清单里 6 条贸易条目中：**可执行 2 / 仅声明 3 / 脚手架 1** ⇒
  「上架」不等于「能干活」，缺执行器的条目由门**打印出来**（`note` 行），不判红 ——
  判红会让「如实标缺口」变成「不敢标缺口」。
- 门**不查**「装载点是否真被调用」：那需要反向调用链 + 判定 `#[cfg(test)]`，
  文本正则必有假阳性（AGENTS.md R-SCAN-1）⇒ 归 `check_tool_entrypoints.py` 的职责。
- 族 2 的裁决台账 `config/capability_systems.toml` 里贸易域的条目
  （`trade_market_meta`）描述的是**市场元数据层**，不是整个域 ⇒ 本 ADR 不改它，
  也不制造第二处贸易域登记。
