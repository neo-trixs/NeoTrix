# 核心与插件梳理 + 核心建议（2026-10-12）

> **触发**：用户粘贴裸 URL `https://github.com/ccch1mneyyy/dsh-TUI` 并要求
> 「整体核心和插件梳理，给出核心建议」。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10.1**（裸 URL 是完整入参）。
> **证据门槛**：本篇每条断言都经开码核实（`file:line`）；子代理产出逐条复核，
> 未核实的一律标 UNVERIFIED。**⛔ 不以文件名印象冒充证据**（本仓铁律）。

---

## 0. 核实方法

子代理（explore, very thorough）产出初稿 → 主代理逐条开码复核。复核结果：

| 断言 | 复核方式 | 结论 |
|---|---|---|
| trait 无 `invoke` | 读 `nt_plugin.rs:28-44` | ✅ 只有 4 个方法，纯描述符 |
| 只有 3 个真实实现 | `rg 'impl CrystalPlugin for'` | ✅ 3 真实 + 1 测试 `FakePlugin` |
| 注册点 3 vs 2 | 读 `nt_capabilities.rs:24-27` / `nt_crystal_serve.rs:2131-2133` | ✅ `NtLocalModel` 只在 CLI |
| 门无 selftest | `rg 'selftest' plugins/scripts/check-crystal-plugins.sh` | ✅ 只有 `--strict` |
| 零消费者插件 | 无截断 `rg` 各主符号 | ✅ 每符号仅命中自身文件 |
| 同名冲突 | 读两处定义 | ✅ 不同类型同名 |

---

## 1. 核心现状（`nt_crystal_core/`，排除 `plugins/`）

| 模块 | 职责（文件头自述） | 外部消费者 |
|---|---|---|
| `identity.rs` | L1 公理/价值 | `mod.rs:31` |
| `knowledge.rs` | L2 理论/因果模式/矛盾 | `mod.rs:32`, `nt_cross_source.rs:5` |
| `experience.rs` | L3 事件/教训/解法 | `mod.rs:33` |
| `evolution.rs` | L4 生长周期/能力分 | `mod.rs:34` |
| `engine.rs` | 吸收→精炼→进化→输出引擎 | `mod.rs:35`, `nt_orchestrator.rs:13` |
| `consciousness.rs` | 统一记忆+推理+进化 | `mod.rs:36` + 多插件 |
| `cocoons.rs` | 持久记忆茧 | `mod.rs:39`, `nt_orchestrator.rs:14` |
| `retention_policy.rs` | 自优化记忆保留 | `mod.rs:40` |
| `crystal_state.rs` | 统一状态空间 | serve bin |
| `self_healing.rs` | 自愈引擎 | **UNVERIFIED**（未在 mod.rs 再导出） |
| `nt_db_awakening.rs` | knowledge.db → 晶体觉醒 | `mod.rs:50` |
| `nt_crystal_task_fusion.rs` | 任务分解 + LLM 派发 + JEV 融合 | `mod.rs:61-64` |
| `nt_shared_mind.rs` | 并行子任务共享上下文 | `mod.rs:65` |
| `nt_crystal_dialogue.rs` | 对话窗口 + 内需循环 | `mod.rs:66-69` |

**核心是活的**：`nt_crystal_core` 在 `layer-map.json` 登记为 L5，`nt_tui_app`
是它的 L1 消费者之一（`live_consumers` 实测）。

---

## 2. 插件机制现状

### 2.1 trait 是**纯描述符，不可执行**

```rust
// nt_plugin.rs:28-44
pub trait CrystalPlugin: Send + Sync {
    fn plugin_id(&self) -> &'static str;        // 必填
    fn plugin_version(&self) -> &'static str;   // 必填
    fn capabilities(&self) -> Vec<&'static str>; // 必填
    fn summary(&self) -> String { ... }         // 默认实现
}
```

**没有 `invoke` / `dispatch` / `handle`。** 文件头自述：
> 此前"插件"是没有机制的词：30 个插件形模块只有"被顶层 `pub use` 导出"
> 这一种存在形态 —— **导出 ≠ 可插拔**（"导出 ≠ 调用"已错过 4 次）。

设计文档（`DESIGN-crystal-capability-plugin-hotplug-2026-10-10.md:82`）：
> ⇒ 登记一个插件**不会**让它变成可调用能力。**名录与电网之间的适配器不存在。**

⇒ **这是本次梳理最重要的发现**：`CrystalPlugin` 回答「本进程插了哪些晶体插件」，
不承载执行。它与 `nt-core-capability-tree` 是「名录」与「电网」的关系。

### 2.2 注册表存字符串快照

`PluginRegistry`（`nt_plugin.rs:61-124`）= `HashMap<String, PluginRecord>`
+ 顺序表。`register()` 时快照成 `PluginRecord{id, version, caps, summary}`，
**不存 `Box<dyn CrystalPlugin>`** ⇒ 核心对插件**零类型知识**，无环。

### 2.3 注册点不一致 ⚠️

| 注册点 | 插件数 | 缺 |
|---|---|---|
| CLI `neotrix capabilities`（`nt_capabilities.rs:27`） | 3 | — |
| serve `nt-crystal-serve`（`nt_crystal_serve.rs:2133`） | **2** | `NtLocalModel` |

serve 的 `/v1/capabilities` 读 `crystal_plugin_ids()` 并报告
`hot_reload_capabilities: !crystal_plugins.is_empty()` ⇒ **永远报 true**，
但静默少报一个插件。无注释解释这是有意还是遗漏（UNVERIFIED）。

---

## 3. 插件清单与消费者

32 个文件，**只有 3 个实现 `CrystalPlugin`**。按消费者分三类：

### A. 有生产消费者（11 个）

`nt_plugin`, `nt_hf_bridge`, `nt_jev_agentjev`, `nt_local_model`,
`nt_orchestrator`, `nt_awaken_loop`, `nt_predict_loop`, `nt_eval_loop`,
`nt_premise_selector`, `nt_graph_index`, `nt_knowledge_graph`, `nt_train_export`

### B. 只有测试消费者（10 个）⚠️

`nt_self_iterate`, `nt_jev_calibration`, `nt_cross_source`, `nt_archive_train`,
`nt_ingestion`, `nt_link_graph_active`, `nt_memory_architecture`,
`nt_meta_cognitive`, `nt_developmental_training`, `nt_failure_diagnosis`

### C. 零消费者（8+ 个）⛔

`nt_meta_metrics`（`PerformanceTracker`）, `nt_multi_graph_memory`,
`nt_observability`, `nt_cosmo_frames`, `nt_huangji_atlas`,
`nt_agent_orchestrator`, `nt_arbitrator`, `modules/`（6 个 +
`create_all_modules` 仅测试调用）

### D. 「觉醒簇」：连通子图但零生产入口 ⚠️

```
nt_self_iterate → nt_orchestrator → nt_awaken_loop → nt_premise_selector → nt_graph_index
                                   → nt_predict_loop
               → nt_eval_loop
```

**没有任何 bin 或核心模块调用入这条链**（无截断 rg 证实）。

---

## 4. 门与命名

| 项 | 现状 | 问题 |
|---|---|---|
| `check-crystal-plugins.sh` | G1 方向 / G2 声明 / G3 陈旧 mod | **无 `--selftest`**，违反本仓 2026-10-12 自定规则 |
| 默认模式 | advisory（exit 0） | 需 `--strict` 才判红 |
| 零消费者检查 | **不存在** | 门查结构接线，不查活性 |

### 同名冲突

`plugins/nt_memory_orchestrator.rs:78` 的 `MemoryOrchestrator`（死）
vs `nt_mind/foundation/memory_bank.rs:164` 的 `MemoryOrchestrator`（活）。
不同类型同名，`cargo check` 不报错 ⇒ 符合 `AGENTS.md §4.2`「同名 ≠ 同一符号」陷阱。

---

## 5. 核心建议（按优先级）

### P0-1　给插件机制一个明确的语义定位

**问题**：`CrystalPlugin` 是纯描述符，但名字与「热插拔能力端口」的措辞
暗示可执行。设计文档已承认「适配器不存在」，代码里却没有对应的实现计划。

**建议**：二选一，**不要停在中间态**：
- (a) 加执行语义：`fn dispatch(&self, cmd: &str, args: &str) -> Option<String>`，
  让「登记即可调用」成立；
- (b) 明确它只是名录：把 trait 改名 `CrystalPluginDescriptor`，
  并在 `nt_plugin.rs` 头补一句「执行走各插件自己的 API / spine」。

### P0-2　修注册点不一致

serve 补 `NtLocalModel`，或写明省略理由。当前 serve 永远报
`hot_reload_capabilities: true` 却少报一个 ⇒ **门在报绿而实际不完整**，
正是本仓最怕的「报 PASS 比报东西更危险」。

### P1-1　零消费者插件：接线或删除

8 个零消费者 + 10 个仅测试。按 `NTS-B10.2`「无活调用点不丢弃，降级进演化账本」
与 `R-P79`「无消费者的能力宁可记 design-only 也不要强接」：

- 逐个判「该接还是该归档」；
- 接线的给同 session 消费者；
- 不接的写明 `design-only` 理由，**不留「导出即存在」的假象**。

### P1-2　给 `check-crystal-plugins.sh` 加 `--selftest`

合成夹具（故意在核心文件写 `plugins::` / 在 mod.rs 留 `pub mod` 陈旧项）
证明 G1–G3 各自能红。本仓 2026-10-12 立规「新门必须先证明自己会失败」，
此门是**既有的**且**没有**自证 ⇒ 补上。

### P2-1　同名冲突消歧

`MemoryOrchestrator` 两者择一改名（建议改插件侧，因为它已死）。

### P2-2　觉醒簇处置

`nt_self_iterate` 链是连通的但无入口。要么接一个生产入口
（如 `ntcode` 启动时跑一轮自迭代），要么整体归档并写明理由。

---

## 6. 与 neoCLI 吸收的关系

本会话从 dsh-TUI 吸收的三条机制（输入重组/导入幂等/计量语义）**与核心/插件层
无冲突**——它们全落在 `l1_action::nt_neocli`，不碰 `nt_crystal_core`。
但上面 P0-1 若选 (a) 加执行语义，会影响 `neocli` 的插件清单展示方式
（当前只读 id/version/caps 字符串）。**⇒ P0-1 落地前应同步评估 neocli 的消费面。**

---

## 7. 遗留

- [ ] `self_healing.rs` 的消费者未核实（UNVERIFIED）
- [ ] serve 省略 `NtLocalModel` 是否有意 —— 无注释，待作者确认
- [ ] 零消费者插件的逐个处置（接线/归档）
