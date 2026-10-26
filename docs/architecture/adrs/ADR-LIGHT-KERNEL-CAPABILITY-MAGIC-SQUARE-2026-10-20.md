# ADR：轻核基座 × 能力幻方 × 有限生成基（Light Kernel × Capability Magic Square × Finite Generative Basis）

- 状态：**已批准（2026-10-20）· P0 动作 1–5 已实施并验证；动作 6 待独立改造**
- 日期：2026-10-20
- 关联：`ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md` · `ADR-RUST-PYTHON-SEAM-2026-10-15.md` · `ADR-CAPABILITY-SOURCE-OF-TRUTH-2026-10-09.md` · `config/plugin-manifest.toml` · `config/capability_systems.toml`
- 一句话：**能力表达式可以无限，生成基必须有限。** 把「能力」从编译单元里拿出来，变成有限基（primitive 集 `P` + 生成法则 `L` + 16 格契约骨架）上的**项**；具体能力按需合成、缓存、压缩、淘汰。Rust 只保留公理、类型系统与求值器；能力数量增长，核的熵不增长。

---

## 0. 问题不是「编译慢」，是「能力 = 编译单元」

当前每次地基迭代都要全量 Rust 打包，根因不是 cargo 慢，而是：

> 每新增一个能力，就新增一个 Rust 符号、一个注册点、一个测试、一次链接；
> 能力数量与编译面**线性耦合** ⇒ 熵随能力数增长，且不可见。

所以本 ADR 的目标不是「让 cargo 更快」，而是**切断这条耦合**：

| 指标 | 现在 | 目标 |
|---|---|---|
| 新增一个**派生能力**的默认代价 | 改 Rust + 全量链接 | 一条 recipe / 声明 / 脚本；零 Rust |
| 新增 primitive kind / 法则 | 改 Rust | 仍改 Rust，但受 ADR + 基预算限流 |
| 编译面 | 随能力数增长 | 只随**内核端口/法则数**增长 |
| 能力拓扑 | 平铺的 71 个插件 | 有限生成基 + 4×4 派生格；缺口 = 不可推导的契约类型 |
| 能力存储 | 每能力一个模块/注册项 | 只存基 `(P, L)`；派生项是 recipe，缓存可淘汰 |
| 迭代失败代价 | 编译错 / 回归 | 单格/单项回滚，不碰核 |
| 熵 | 不可度量 | 可计算、可设棘轮（主项 = primitive 数 + 法则数） |

> **不是「能力无限扩张 + 16 格装下」**——那只是把无限熵藏进 16 个桶。
> 本 ADR 的答案是：**有限基生成无限表达式**；基是 `(P, L)`（primitive + 生成法则），派生能力是基上的项，不进入注册表。

**「不编译」不是「不构建」**：内核改动仍然编译；本 ADR 保证的是**能力迭代不再触发内核编译**，且内核改动被 ADR + 棘轮双重限流。**能力不能无限扩张；核必须提供「生成能力的能力」，把无限回归收敛到有限基本法则。**

---

## 1. 实测证据（2026-10-20，工作树口径）

> ⚠️ 测量台：主工作树（`git status` 58 项未提交，含他窗 WIP）。数字只用于**量级与分类**；立门/立罚须在 `git worktree add --detach HEAD` 的干净检出复跑（R-GRAN / R-SCAN）。

### 1.1 规模

| 对象 | 实测 |
|---|---|
| `neotrix-core/src` | 2,557 个 `.rs` / ≈864.9k 行（复跑 864,867） |
| `nt_crystal_core`（含 plugins） | 101 个 `.rs` / 36,380 行 |
| 晶体插件目录 | 81 个 `.rs`（73 个顶层插件 + 6 个 modules 插件 + 2 个 `mod.rs`）/ 20,338 行 |
| 其中顶层插件里 `< 150 行` 的薄插件 | **36 个 / 3,881 行**（占插件行数 19%） |
| `#[test]` | ≈14.4k 处（复跑 14,423） |
| `[[bin]]` | 26 个 |
| `target/` | ≈63 GB（含他窗产物） |
| sccache | 命中率 ≈25%（422 hit / 1,251 miss，快照） |
| 文档记录的 clean build | 2m55s–5m14s（同一台共享树，噪声主导，见 `Cargo.toml` 注） |
| skills | 71 个 `SKILL.md`；`plugins/skills` 下全部 Markdown 127 个 / 10,669 行 |
| 能力网 | `capability_registry.json` 326 节点 / 43 边；`capability_overrides.json` 327 节点 |
| 门 / 工具 | `check-*.sh` 63 个（主目录）+ 16 个（probes）= **79**；`plugins/scripts/ops` 197 个（137 py） |
| 能力体系台账 | **21** 个 `[[system]]`（3 spine / 8 active / 1 bridge-only / 3 dormant / 6 deprecated）；2026-10-08 审计记录 13 套并行表示法、仅 1 条活回路 |

### 1.2 已经存在的「热层零件」

这些不是要新建的，是要**接通**的：

- **技能层**：`plugins/skills/**/SKILL.md` 由 `skill_loader.rs` 读盘，`INDEX_CACHE` 以 `(路径, mtime, len)` 失效，改文件即生效（`skill_loader.rs` 的 `ensure_index` 段）。
- **外部 CLI 描述符**：`external_cli_plugins.rs` 以目录内 `*.json` 为源，新增/卸载 = 增删文件。
- **多 op 外部引擎**：`nt_op_plugin.rs` 的 `OpPluginManifest`，一个 JSON = 一个引擎 + 多个具名 op。
- **能力脊柱**：`nt-core-capability-tree` 的 `Spine` 已支持 `register/unregister/replace`、`executability` 派生、健康降级。
- **Hub 发现层**：`nt_capability_hub.rs` 的 `ManifestDirSource` + `discover_into_spine`，把插件清单转成 `plugin::<name>` 能力。
- **KB 数据层**：`nt_core_kb_primitives.rs` 的 `kv_get/kv_set/kv_list` 已是命名空间 KV，天然承载运行时配置与吸收台账。
- **能力网 JSON**：`.neotrix/capability_registry.json` 已有 326 节点，`registry.rs` 支持 overlay 合并。

### 1.3 五个结构断点（这是「每次都要 Rust 打包」的真正原因）

| # | 断点 | 证据（符号锚点） | 后果 |
|---|---|---|---|
| **B1** | 插件契约把元数据钉死为 `&'static str` | `nt_plugin.rs`：`fn plugin_id(&self) -> &'static str`、`fn capabilities(&self) -> Vec<&'static str>` | 数据驱动插件无法实现该 trait（除非 `Box::leak`）；热插件进不了晶体注册表 |
| **B2** | 注册点分叉 | `nt_crystal_serve.rs` 只登 **2** 个（`NtHfBridge`、`NtJevAgentJev`）；`register_all_crystal_plugins()` 登 **71** 个，仅被 `entry/nt_capabilities.rs` 调用 | `/v1/capabilities` 上报 2 个，CLI 上报 71 个；同一进程两套真相 |
| **B3** | 调用准入只认编译期清单 | `nt_crystal_serve.rs` 的 `handle_capability_invoke`：先 `market::manifest_entry(&id)`，否则 404 | 即使 Hub 发现了 `plugin::<name>`，HTTP 入口也会拒绝；热能力「可发现不可调用」 |
| **B4** | Hub 发现无生产调用方 | `discover_into_spine` 只有定义与测试；全仓无生产调用 | 热插件装载在晶体宿主里从未发生（R-P79：导出 ≠ 接入） |
| **B5** | 清单是 Rust const，overlay 是第二份全量 | `market.rs` 的 `TRADE_MANIFEST` / `OFFICE_MANIFEST` 是 `const`；`capability_overrides.json` 有 327 节点、与主表 **30 个同名节点 body 不同**、`experience_targets` 77 vs 14 | 新增能力必须改 Rust；overlay 不是 delta 而是第二真源，合并结果不可预测 |

> 另有两个「口径」佐证（**已按 2026-10-20 复跑修正**，防止把测试夹具当生产漂移）：
> - `grep "CrystalPlugin for"` 得 **77** 处，其中 **6** 处是测试夹具（`FakePlugin`、`ComposedPlugin`、`FullContractPlugin`、`GroupedPlugin`、`QuotaPlugin`、`RefdPlugin`）；生产实现 **71** 个，与 `register_all` 的 **71** 项一一对应。⇒ 计数门必须排除测试夹具，否则会误报「未登记」。
> - `plugins/skills/SKILL.md`（总览页，非可执行 skill）未进 `index.json`：磁盘 71、索引 70。它不是 bug，但说明**热层没有 reconcile 门**。

### 1.4 结论

> **NeoTrix 不缺热层零件，缺的是「热层成为唯一默认路径」的制度与闭环。**
> 五个断点里，B1/B2/B3/B4/B5 都是**有界 Rust 改动**（预计 1–2 天），
> 改完后，新增**派生能力**可以完全不碰 `neotrix-core` 的编译单元；只有新增 primitive kind / 法则才需要内核变更（ADR + 基预算）。

---

## 2. 目标基座：双平面 + 一个绑定层

```
┌──────────────────────────────────────────────────────────────┐
│  能力面（runtime / hot）                                      │
│  4×4 Capability Magic Square                                  │
│  skill │ rule/table │ process(CLI/MCP) │ wasm │ (rare) rust   │
│                                                              │
│  每个 cell：独立 selftest · 契约 · fallback · 本地状态         │
├──────────────────────────────────────────────────────────────┤
│  绑定层（binding / declarative）                              │
│  CellManifest · JSON Schema · trust tier · receipt · ledger   │
│  desired-state reconcile · atomic swap · rollback             │
├──────────────────────────────────────────────────────────────┤
│  核心面（compile-time / stable）                              │
│  K0 公理（unsafe 禁令/类型/不变量/审计口径）                   │
│  K1 端口（9 个稳定 trait，见 §3.2）                            │
│  K2 宿主（存储/事件/模型/进程/追踪/策略/时钟/配置）            │
│  K3 可选引擎（重算法、长驻服务；独立 crate，按需链接）         │
└──────────────────────────────────────────────────────────────┘
```

**关键分离**：`L0–L6` 是**编译期依赖视图**；幻方是**运行时组合视图**。两者不一一对应，靠绑定层对齐。

- 代码层回答「谁可以 use 谁」；
- 幻方回答「谁和谁能拼成一条可执行链」；
- `CellManifest` 回答「这个 cell 用哪些端口、承诺什么契约、失败怎么退」。

> ⛔ 不要把幻方硬塞进 L0–L6：那会把运行时拓扑变成编译期拓扑，正好回到「能力=编译单元」。
> ⛔ 也不要把内核塞进幻方：内核不是 cell，内核是**棋盘**。

---

## 3. 核心面：只保留不可再降的东西

### 3.1 K0 公理（改动 = 重编译 + ADR）

- `#![forbid(unsafe_code)]`（全仓硬规则；`libloading`/dylib 热载因此**结构上不可用**）
- 类型与序列化契约（`neotrix-types`）
- **能力项的类型系统与求值器**（9 条生成法则的 soundness；见 §4.5）
- 存储完整性 / 并发原语 / 加密与密钥 / 审计 schema
- 安全门（`nt_shield` 的 guard / sandbox / approval / compliance）
- 治理常量（`nt_laws`、constitution、quota 上限）
- 层依赖门与命名门本身

### 3.2 K1 端口（9 个稳定 trait；新增端口 = ADR）

| 端口 | 职责 | 现有承接点 |
|---|---|---|
| `Store` | 命名空间 KV / SQLite / 文件 | `nt_core_kb_primitives.rs`、`kb_kv.rs` |
| `Event` | 发布/订阅、审计事件 | `nt_core_event_bus` |
| `Model` | LLM/provider 池、重载 | `nt_io_provider`、`nt_crystal_serve` 的 pool |
| `Tool` | 白名单进程发射、超时、截断 | `nt_tool_runner.rs` |
| `Dispatch` | 能力注册/替换/调用；term 求值 | `nt-core-capability-tree` 的 `Spine` + term evaluator |
| `Trace` | receipt、telemetry、canary | `neotrix-audit`、`nt_observability` |
| `Policy` | 宪法、信任、配额、准入 | `nt_shield`、`nt_approval`、`nt_core_self` |
| `Clock` | 时间/随机/超时 | `std` + `chrono` |
| `Config` | desired state、reload | `config/*.toml` + `~/.neotrix` |

**端口契约的硬约束**：

1. 端口只暴露**值类型**与 `Result`，不暴露实现类型。
2. 端口版本化（`v1`），cell 声明 `requires: ["store.v1"]`。
3. 端口实现可在 K2 替换（SQLite → Postgres），cell 无感。
4. 端口**不反向依赖**任何 cell；`core → neobot` 方向不变。

> **生成器在哪一层**：类型检查器与 term 求值器属于 K0（soundness，不可热替换）；合成器（search）可以在 K1/K2 或热能力层，因为它只产生候选，不决定合法性。
> **端口 vs effect kind**：端口是「cell 如何调用宿主」，effect kind 是「primitive 如何触碰世界」；二者不是同一层，见 §4.5.2。

### 3.3 K2 宿主（可以变，但不该频繁变）

- 存储后端、事件总线、模型网关、进程沙箱、追踪与收据。
- 这一层的改动应走 feature/配置，不走「加能力」。
- 允许独立 crate（`nt-kernel-host`），但**不把重依赖塞进每个 cell**。

### 3.4 K3 可选引擎（独立 crate / 独立进程）

- 重算法、长驻服务、需要 SIMD/大内存/特殊 IO 的能力。
- 例子：本地模型池、OCR、浏览器 CDP、交易引擎。
- 交付形态二选一：
  - 独立 crate，只被**需要它的 assembler/bin** 链接；
  - 独立进程，经 `Tool` 端口调用（热更新友好）。
- ⛔ 不再把这类引擎的依赖塞进 `neotrix-core` 的默认依赖图。

---

## 4. 能力幻方：4×4 自组装矩阵

### 4.1 坐标

- **行 = 运行时域**：`P` 感知 / `K` 认知 / `A` 行动 / `E` 演化
- **列 = 运行时职能**：`Q` 获取 / `T` 转化 / `V` 验证 / `G` 治理

```
            Q 获取        T 转化        V 验证        G 治理
P 感知   P-Q 摄入      P-T 融合      P-V 图形/事实  P-G 输入安全
K 认知   K-Q 检索      K-T 推理/记忆  K-V JEV/校准   K-G 前提/政策
A 行动   A-Q 工具发现  A-T 编排/交易  A-V 执行回执    A-G 审批/配额
E 演化   E-Q 吸收      E-T 熔炼/训练  E-V 评估闭环    E-G 蜕皮/退役
```

每一格是**契约类型族**（`dom/cod` 骨架），不是代码文件，也不是「每格一个模块」。具体实现是基上的项（§4.5）；下面列的是现有**后端/实例**：

| 格 | 现有承接（示例） |
|---|---|
| P-Q | `nt_ingestion`、`nt_hf_bridge`、`nt_cross_source` |
| P-T | `nt_multi_graph_memory`、`nt_memory_orchestrator` |
| P-V | `nt_figure_verify`、`nt_health_probes` |
| P-G | `nt_shield` 输入门、`nt_jailbreak_detect` |
| K-Q | `nt_graph_index`、向量索引、KB 查询 |
| K-T | `nt_premise_selector`、`nt_crystal_task_fusion`、`nt_ctm` |
| K-V | `nt_jev_calibration`、`nt_arbitrator`、`nt_eval_loop` |
| K-G | `nt_hook_rules`、`nt_policy_sequence`、`nt_core_self` |
| A-Q | `external_cli_plugins`、MCP 发现、`nt_discovery_index` |
| A-T | `nt_orchestrator`、`nt_runbook`、`nt_task_queue`、trade 引擎 |
| A-V | `nt_session_receipt`、`nt_capability_canary`、`nt_tool_runner` 审计 |
| A-G | `nt_approval`、`nt_enforce_mode`、quota |
| E-Q | `nt_crystal_smelter`、`nt_archive_train` |
| E-T | `nt_self_iterate`、`nt_train_export`、`nt_crystal_renew` |
| E-V | `nt_eval_loop`、`nt_meta_metrics`、`nt_crystal_core::self_healing` |
| E-G | `nt_blast_radius`、`nt_coverage_matrix`、退役/回收 |

> 这些落格是**职责投影**，不是新的模块边界，也不是「每格一个模块」。现有文件不搬；先给每个 cell 一个**类型骨架 + 可推导项**，再逐步迁移执行形态。

### 4.2 幻方不变量（可机器校验，不是比喻）

设 `Cells` 为 16 格上的**能力项/后端**集合，`provides(c)` / `requires(c)` 为契约/端口集合。

1. **可执行性**：每格至少 1 个 `executable`（`selftest` 通过 + `health` 健康）。
2. **可验证性**：每格至少 1 个 `verifier`（或显式指定跨格 verifier）。
3. **契约闭合**：`∀c, requires(c) ⊆ ⋃_{c'∈Cells} provides(c')`。
4. **行闭合**：每个域行的必需端口被该行覆盖。
5. **列闭合**：每个职能列的必需端口被该列覆盖。
6. **对角线可解析**：至少两条端到端链可解析：
   - `P-Q → K-T → A-V → E-G`（感知→认知→行动→演化）
   - `P-G → K-V → A-T → E-Q`（治理→验证→编排→吸收）
7. **无环 + 跳数预算**：复用 `PluginRegistry::composition_problems` 的环检测与 `hop_walk` 的 8 跳预算。
8. **生成闭包**：每格的可执行项必须可由有限基 `(P, L)` 推导；格内不得藏「私有 primitive」。
9. **基预算**：`|P| + |L|` 只减不增；新增 primitive/law 必须附证据、复用数与 ADR。
10. **缓存有界**：派生项只进 recipe 缓存（TTL/LRU），不进基、不进注册表。
11. **覆盖分区（2026-10-21 裁决新增）**：格状态为 `derived`/`hybrid` 时，
    `contract.slices` 的**每个**切片必须在 `coverage` 里**恰好出现一次**
    （被某条 recipe 覆盖，或由保留下来的 legacy 可执行项承担）⇒
    **没有切片被遗忘**，也没有切片被重复认领。
12. **端口双命名空间（2026-10-21 裁决新增）**：**契约端口**（16 族，幻方唯一定义）
    与**实例端口**（运行期按动词派生）**必须分离**；`derived`/`hybrid` 格的
    `coverage` 只能引用**契约端口**（= 该格 `provides`）⇒ 新增实现**不得**产生新契约端口。

> **「幻和」的工程含义**：不是每格数字相等，而是**每行/每列/每条对角线的闭合分都达到阈值 τ**。
> 归一化分：`S(cell) = w1*derivability + w2*health + w3*evidence + w4*coverage − w5*cost`。
> `derivability` = 该格存在预算内可推导的项；有私有 primitive 的格 `S=0`，直到它被推导或该 primitive 被正式纳入基。
> 空格 = `S=0`，在 dashboard 上直接可见；空格就是下一轮「推导/压缩/吸收」的任务单。

### 4.3 自组装算法（启动与 reload 共用）

```
scan(manifests)                  # 文件系统 + mtime（复用 skill_loader 的失效判据）
  → validate(schema/selftest/license/trust)
  → build_graph(provides/requires)
  → close(holes/duplicates/cycles/hop_budget)
  → admit(trust/quota/health)
  → wire(spine.register | spine.replace)   # 事务化
  → report(holes, orphans, drift, entropy)
```

- **失败不静默**：单 cell 失败 → quarantine + 报告；其余继续（fail-open 启动，fail-closed 上报）。
- **幂等**：同一 manifest 重复 scan 不重复注册；`replace` 只换内容不换 id。
- **desired vs actual**：每次 scan 对比「文件期望集」与「脊柱实际集」，输出 drift 列表。

### 4.4 「独立自足」与「智能融入」的判据

一个 cell 要同时满足两组判据才准入场：

**A. 独立自足（standalone）**

- `selftest` 可在**不启动基座**的情况下跑通（纯函数/固定夹具）。
- 有 `fallback`（失败时返回什么、是否 fail-open/closed，必须显式）。
- 有本地状态边界（不直接写全局 KB；经 `Store` 端口）。
- 有 `source_refs` / `license` / `evidence`（可追溯）。

**B. 智能融入（integrable）**

- `provides` / `requires` 是端口集合，不是具体类型。
- 输入/输出有 JSON Schema；schema 不匹配 ⇒ 拒绝，不猜。
- 声明 `cost` / `latency` / `trust`，供 conductor 选择。
- 不依赖具体调用方；同一 cell 可被多条链复用。

> **判据一句话**：**能单独跑，才算能力；能被替换，才算模块。**

### 4.5 有限生成基：无限能力表达式，有限基本法则

> 这一节回答本 ADR 的核心问题：**能力不能无限扩张；核必须提供「生成能力的能力」。**
> 不是「少做能力」，而是「不把派生能力存成基」。

#### 4.5.1 三层区分

| 层 | 内容 | 规模 | 是否存储 |
|---|---|---|---|
| **能力空间** `CapabilitySpace` | 所有良类型项（term） | 可无限 | 否；按需生成 |
| **能力基** `CapabilityBasis = (P, L)` | primitive 集 `P` + 生成法则集 `L` | **有限** | 是；注册表只存这个 |
| **配方缓存** `RecipeCache` | 已验证的派生项 | 有界 | 是；TTL/LRU 淘汰 |

- `E` = 8 类**世界接口**（固定字母表，内核 effect handler）；`P` 中每个 primitive 要么属于某个 `E` 类，要么是**纯函数**（无世界副作用）。
- **无限的不是「能力清单」，是「能力表达式」**。清单会熵增，表达式不会——因为表达式由有限字母表和有限语法生成。
- 这就是「从无限回归到有限的基本能力法则」。

#### 4.5.2 世界接口 `E`（8 类，固定）

| kind | 语义 | 例子 |
|---|---|---|
| `Read` | 读外部状态 | 文件、KB、HTTP GET、DB SELECT |
| `Write` | 写外部状态 | 文件、KB、DB UPSERT |
| `Call` | 调用模型/工具 | LLM、MCP、外部 CLI |
| `Emit` | 发事件/消息 | 事件总线、通知 |
| `Observe` | 读遥测/健康 | metrics、health probe |
| `Wait` | 等待/定时 | sleep、timeout、retry backoff |
| `Random` | 随机/采样 | 采样、抖动 |
| `Clock` | 时间 | now、deadline |

- 一个 **primitive** = `(kind, endpoint, contract)`，是**数据**，不是 Rust 代码；纯函数 primitive 的 `kind=pure`。
- 新增 primitive 只要落在已有 kind 内 ⇒ **零 Rust 编译**；新增 kind ⇒ 内核变更（ADR）。
- 内核只实现 8 个 effect handler 的**调度与隔离**，不实现具体 endpoint。
- `E` 与 §3.2 的 9 个端口不是同一层：端口是「cell 如何调用宿主」，effect kind 是「primitive 如何触碰世界」。一个 `Read` primitive 通常经 `Store`/`Tool` 端口实现；一个 `Call` primitive 经 `Model`/`Tool` 端口。

#### 4.5.3 生成法则 `L`（9 条，固定闭集）

| # | 法则 | 类型规则（简写） | 作用 |
|---|---|---|---|
| 1 | `lift` | `A → A`（可细化契约） | 恒等/契约提升 |
| 2 | `seq` | `t1: A→B, t2: B→C ⇒ seq: A→C` | 顺序组合 |
| 3 | `par` | `t1: A→B, t2: C→D ⇒ par: (A,C)→(B,D)`，效果不冲突，**需声明效果合并策略** | 并行积 |
| 4 | `alt` | `t1,t2: A→B ⇒ alt: A→B`，需选择策略 | 回退/路由 |
| 5 | `iter` | `t: A→A`，需终止度量与预算 | 有界迭代 |
| 6 | `bind` | `t: (A,Θ)→B, θ:Θ ⇒ bind: A→B` | 参数化/特化 |
| 7 | `adapt` | `t: A→B, c: B→B' ⇒ adapt: A→B'` | schema/retry/timeout 适配 |
| 8 | `guard` | `t: A→B, v: B→Evidence ⇒ guard: A→B` | 验证/证据包装 |
| 9 | `compress` | `{t_i: A_i→B_i} ⇒ t: (A_i,Σ)→B_i`（结果与族**同名**：族统一后的输入 + 自由压缩轴 Σ → 族统一后的输出） | 反合一/泛化，压缩相似项 |

- **9 条是闭集**：新增法则 = 内核变更 + ADR + 可证明的压缩收益（见 §4.5.5）。
- `9 条法则` 与 §3.2 的 `9 个端口` 不是同一组东西：端口是宿主服务，法则是项的组合规则；数字相同只是巧合。
- `iter` 必须带终止度量；`par` 必须声明效果合并策略；`alt` 必须声明选择策略；`guard` 必须产出可验证 evidence。没有这些，项不合法。
- **这些声明的落点（2026-10-20 修订）**：§4.5.4 的项语法 `par(t,t)` / `alt(t,t)` / `adapt(t,c)` / `compress({t_i})` **没有承载它们的槽位** ⇒ 本 ADR **不改项语法**（改它要改 ADR + 基预算 + 检查器，超出该轮边界）⇒ 改为**在基台账 `laws[].requires` 里逐条记名**（`l.par` 的 `effect_merge_policy`、`l.alt` 的 `selection_policy`、`l.adapt` 的 `adapter_contract`、`l.compress` 的 `description_length_gain`），由核内类型检查器**如实列入** `TypeReport.notes` 的「未核验前置」⇒ **既不静默忽略，也不假装已核验**。
- `compress` 的判据（反合一）：给定 `{t_i}`，求最一般项 `t(θ)` 与替换 `σ_i`，使 `t(σ_i) = t_i`；只有 `|t(θ)| + Σ|σ_i| < Σ|t_i|` 时才接受。这样「相似能力」被压成参数化配方，而不是 N 个新模块。

#### 4.5.4 项语言与合成算法

```
t ::= p | lift | seq(t,t) | par(t,t) | alt(t,t)
    | iter(t,n) | bind(t,θ) | adapt(t,c) | guard(t,v) | compress({t_i})
```

**合成（generative algorithm）**：

```
synthesize(goal G: A→B, budget, trust):
  1. typecheck(G)
  2. backward search from B to A over L, bounded depth
     cost = description_length(t) + latency(t) + risk(t)
  3. if found: return (t, proof/evidence)
  4. if not: return Hole(missing primitive/law)
```

- 搜索是**类型导向**的，不是文本生成；候选必须通过类型规则。
- 成本里必须含 **description length**：优先短项，防止「能跑但臃肿」。
- 找不到 ⇒ 报 `Hole`，不是「加一个模块」。`Hole` 是吸收任务单的输入。
- 合成器可以在 Rust（快）或 Python（热）；**类型检查器必须在核**（soundness）。

**⚠️ 本语法没有承载「策略/契约/收益」的槽位（2026-10-20 修订，如实记账）**：

§4.5.3 要求「`par` 声明效果合并策略」「`alt` 声明选择策略」「`adapt` 声明适配契约」
「`compress` 证明描述长度增益」，但上面的语法里**没有任何位置**放这些声明
（`par(t,t)` / `alt(t,t)` / `adapt(t,c)` / `compress({t_i})` 只有项，没有槽位）。

- **本轮不改本语法**：改它 = 改 ADR + 动基预算（`H_basis` 棘轮）+ 改核内检查器
  ⇒ 超出 2026-10-20 这一轮的任务边界（那一轮只做「台账与 ADR 对账」）。
- **改用记账机制**：这些声明记在基台账 `laws[].requires` 里（见 §4.5.3 的落点说明），
  由核内类型检查器 `crates/nt-core-capability-tree/src/nt_term.rs` **如实列入**
  `TypeReport.notes` 的「未核验前置」⇒ **不静默忽略，也不假装已核验**。
- **后续（未做）**：若要真正「核验」这些声明，必须给项语法加槽位
  （如 `alt(t,t,policy)` / `adapt(t,c)` 的 `c` 携带契约 / `compress({t_i}, proof)`），
  届时需另开 ADR 修订 + 更新基预算 + 同步检查器与门。

#### 4.5.5 准入规则：什么时候允许「加基」

| 动作 | 条件 | 代价 |
|---|---|---|
| **派生项** | 由 `(P,L)` 在预算内合成 | 零；只写 recipe 缓存 |
| **新 primitive** | ① 预算内不可推导；② ≥2 生产消费者；③ 降低总描述长度，或是不可替代的世界接口；④ 过 §5.1 五问；⑤ ADR + 基预算 | 只改数据/描述符，通常零 Rust |
| **新 law** | 能**压缩**现有项，且证明 `|P|+|L|+recipes` 下降；类型/终止性可证 | 内核变更 + ADR（最贵） |
| **新模块** | 不是合法动作；模块只是 primitive 的后端实现 | 不增加能力，只增加实现 |

> **默认拒绝**：「推导不出」不等于「允许加模块」。它只意味着两件事：要么补 primitive（满足上表），要么承认这是一个 `Hole`。
> **压缩优先**：如果 3 个相似 recipe 能压成 1 个参数化 recipe，就不许加 3 个模块。

#### 4.5.6 示例：一个能力如何「不写 Rust」长出来

目标：`enrich_lead: URL → StoredLead`。

已有 primitive：
- `http_get: URL → JSON`（`Read`）
- `extract: (JSON, Schema) → Fields`（`pure`）
- `score: Fields → Score`（`pure`）
- `store: (Key, Value) → Ok`（`Write`）

派生项：

```
seq(http_get,
    seq(bind(extract, schema),
        seq(score,
            bind(store, key))))
```

- 没有新 Rust、没有新模块；只写一条 recipe（可选缓存）。
- 若 `extract` 不存在但已有 `extract_generic`：先试 `bind(extract_generic, schema)`；仍失败 ⇒ `Hole(extract)`。
- 若 `Hole(extract)` 反复出现且 ≥2 消费者 ⇒ 按 §4.5.5 提 primitive，仍通常零 Rust（`kind=Read` 或 `pure` + endpoint + schema）。

#### 4.5.7 与幻方、内核、熵的关系

- **幻方**：16 格是 16 个**契约类型族**，由基生成；不是 16 个桶。同一有限基必须能生成全部 16 格；某格只能靠私有 primitive 存在 ⇒ **基泄漏**。
- **内核**：内核 = 8 个 effect handler + 9 条求值规则 + 类型检查器 +（可选）合成器。内核表面是 8 个 effect kind + 9 条法则 + 16 个契约族，不是能力数。
- **熵**：`H_basis = |P| + |L|` 是主棘轮；`H_cache = |recipes|` 有界；派生项再多也不进 `H_basis`。**熵的上界是基的大小，不是能力数。**

### 4.8 端口、契约与切片（2026-10-21 裁决）

> **为什么现在裁决**：实施记录 VII 的逐格证否把根因钉在**本 ADR 自己** ——
> §6.1 的示例清单用 `provides: [hook.eval.v1]`，而幻方 K-G 是 `cognition.policy.v1`；
> 运行期的实例端口又由 pipeline 动词集合派生（`port_for_verbs`）⇒
> **契约端口与实例端口是两套命名空间，而投影规则从未被定义** ⇒
> 运行期可产出端口 ∩ 幻方 16 格端口 = **∅（0/16）** ⇒ 16 格无一能诚实落格。
> 本节把三条开放问题**正式裁决**，并给出第一格的落法。
>
> **依据（实际代码，不是印象）**：
> - 幻方台账 `config/capability-square.json`：16 格的 `provides` 是 16 个**契约族**
>   （`perception.{ingest,fuse,verify,guard}.v1` / `cognition.*` / `action.*` / `evolution.*`），
>   每格带 `requires`（DAG 计划）与 `migration_target`（`config/cell-manifests/<格 id>.json`）；
>   ⚠️ 16 格的 `contract` 字段**全为 `None`** ⇒ **契约此前根本没有内容**（"实现了吗"不可判）。
> - 运行期 `nt_data_cell.rs::port_for_verbs`：实例端口 = 动词集合的函数
>   （`flow.match.v1` / `field.match.v1` / `flow.field.match.v1`）⇒ **实现属性**，不是契约。
> - K-G 的 legacy `nt_hook_rules::nt_hook_eval`：**同事件规则首个命中** + 三值
>   （`Warn`/`Block`/`Allow`）⇒ 纯合取谓词**表达不了**（首命中 + 分档）。
> - P-G 的 legacy `nt_shield.input_gate::CompositeInputValidator`：4 个校验器
>   （`PromptInjectionDetector` / `CredentialLeakDetector` / `ToolAbuseDetector` /
>   `LengthValidator`）⇒ **只有 `LengthValidator` 是纯布尔谓词**（`max_length`），
>   其余三项要模式表 / 语义判断 / severity 分档 ⇒ **纯 recipe 覆盖不了**。
>
> **裁决一（端口命名空间）**：**两套命名空间，各司其职** ——
> - **契约端口**（16 族）：幻方格**对系统其余部分承诺的契约**，由幻方台账**唯一定义**；
>   **不随实现变**（新增实现**不得**产生新契约端口 ⇒ 幻方不膨胀）。
> - **实例端口**（`field.match.v1` 等）：**一次实现的能力标签**，运行期按动词集合派生 ⇒
>   它是**实现属性**（多个实现可共享同一实例端口 ⇒ 身份靠 recipe id，不靠端口）。
> - ⇒ §6.1 的 `provides: [hook.eval.v1]` 属**实例端口**（写法不误），但 ADR 必须**写明属于哪一套**
>   （此前两套混用且无投影规则 ⇒ 零交集）。
>
> **裁决二（切片与覆盖）**：契约必须**可切** ⇒
> - 每个幻方格的契约声明**具名切片** `contract.slices`：`id` / `input` / `output` / `recipeable`；
> - **覆盖 = 分区**：每个切片在 `coverage` 里**恰好出现一次**，要么被某条 recipe 覆盖
>   （`{"slice":…, "recipe": "<清单 id>"}`），要么由保留下来的 legacy 后端承担
>   （`{"slice":…, "legacy": "<legacy 可执行项 id>"}`）⇒ **不允许切片被遗忘**
>   （遗忘 = 谎报覆盖度）。
> - 格状态三档：`legacy` / `hybrid`（部分切片被 recipe 覆盖）/ `derived`
>   （**全部** recipeable 切片被覆盖且**不留** legacy 可执行项）。
> - recipe 侧新增清单字段 `implements: {contract, slice}` ⇒ 投影**逐字可核**。
>
> **裁决三（`requires` 双层语义）**：**两层都合法，但含义不同** ——
> - **格级 `requires` = 计划**（该格在 4×4 DAG 上的位置与上游依赖）⇒ 拓扑，**不随实现变**；
> - **recipe 级 `requires` = 实际接线**（该 recipe 运行期真正消费的端口）⇒ 纯 recipe 必须为空；
> - 判据：`recipe.requires ⊆ cell.requires`（recipe 不得比计划要得多）；
>   差额（计划了但 recipe 没实接的部分）由 `coverage` 记录（legacy 承担 / 尚未覆盖）。
>
> **裁决四（第一格怎么落）**：**不靠收窄契约来「造」derived** ——
> - 纯谓词**覆盖不了**内容级安全（注入 / 凭据 / 工具滥用 ⇒ 需模式表 + 语义判断 + severity 分档）
>   ⇒ **任何把内容级安全标成 derived 的做法都是谎报覆盖度**；
> - 故第一格落为 **hybrid**：P-G（`perception.guard.v1`）——
>   切片 `input_length_admission`（纯谓词）由新 recipe `nt.input_length_gate.pure` 覆盖；
>   切片 `content_security` 由 legacy `nt_shield.input_gate` 承担；
> - ⛔ **差异必须写在契约里**：「长度切片 ⇔ `LengthValidator`」**不是完全等价** ——
>   后者校验**整段输入**长度并产出 `InputViolation{severity}`；recipe 校验**某个字段**长度
>   并产出 `admitted: bool` ⇒ 该切片只能声称覆盖「声明字段的长度准入」这一子集
>   ⇒ 差异写进切片的 `input`/`output` 契约串（机器可核），**不许含糊成「等价」**。
>
> **裁决五（闭集只按需增长）**：`field_match` 的比较符闭集**新增** `len_lte` / `len_gte`
> （长度准入是纯谓词，而现有比较符**只能比值、不能比长度**）⇒ **两处同步**
> （Rust 常量 + Python 门；门**回读 Rust 常量** ⇒ 漂移即红）⇒ 闭集**只按真实需要增长**。
>
> **长期进化路线（这才是裁决的目的）**：
> ① 幻方格的契约从「未定义」逐步变成「具名切片」⇒ 每落一格就多一个**机器可核**的契约；
> ② 每格的状态沿 `legacy → hybrid → derived` 单向收敛（`coverage` 的分区必须**逐切片**可核）；
> ③ 切片与 recipe **都不进基** ⇒ `H_basis` 不增（幻方 16 族契约端口固定 ⇒ 幻方不膨胀）；
> ④ 契约端口与实例端口**永远分离** ⇒ 新实现只增加**实例**（recipe），
>    不增加契约 ⇒ 幻方的 16 格**始终是 16 格**。
>
> **P1/P2 实施记录 IX（2026-10-21）—— 裁决落地：幻方 schema v2 + 第一格 hybrid**
>
> - **幻方台账 schema v2**（`nt.square/v2`）：格状态三档 `legacy` / `hybrid` / `derived`；
>   格级新增 `contract.slices`（`id`/`input`/`output`/`recipeable`）与 `coverage`。
> - **覆盖 = 分区**（门可机器核）：每个切片在 `coverage` 里**恰好出现一次**
>   （`{"slice":…, "recipe":…}` 或 `{"slice":…, "legacy":…}`）⇒ 不允许切片被遗忘；
>   反向对账：每个 `kind=recipe` 可执行项被**恰好一条** coverage 认领。
> - **病根判据被替换**：旧规则要求「清单 `provides`（实例端口）== 格 `provides`（契约端口）」
>   —— 两套命名空间下**永远不可能** ⇒ 该判据被删（它就是 16 格零交集的机制），
>   改判 `implements` **逐字相符**（`{contract, slice}`）。
> - **第一格落地（hybrid）**：P-G（`perception.guard.v1`）
>   - 切片 `input_length_admission`（`recipeable: true`）← 新 recipe
>     `nt.input_length_gate.pure`（纯谓词：声明字段长度上限）；
>   - 切片 `content_security`（`recipeable: false`）← legacy `nt_shield.input_gate`
>     （内容级安全：注入/凭据/工具滥用 ⇒ **纯谓词覆盖不了**，诚实留在 legacy）；
>   - ⇒ 幻方**首次有机器可核的落格**：`cells=16 derived=0 hybrid=1 legacy=15`。
> - **闭集按需增长**：`field_match` 新增 `len_lte` / `len_gte`（长度准入需要），
>   Rust 常量与 Python 门**两处同步**（门回读 Rust 常量 ⇒ 漂移即红）。
> - **门自证**：死夹具 26 → **50** 条全红；活夹具 2 → **3** 个全绿
>   （legacy / **hybrid** / derived ⇒ 新判据**可满足**，门不是恒红）。
> - **已知缺口（诚实记账）**：
>   ① `p_g` 的 legacy 可执行项 `nt_jailbreak_detect` **未被任何切片认领**
>     （门刻意不强制）⇒ 补齐需要**第三个切片**（契约分解是 ADR owner 的决定，未自创）；
>   ② 「长度切片 ⇔ `LengthValidator`」**不等价**（整段输入 + severity vs 声明字段 + bool）
>     ⇒ 差异已写进切片契约串，**不许含糊成等价**；
>   ③ 门只判**结构对账**（端口/切片/清单/纯度），**判不了语义** ⇒ 语义靠 recipe 的
>     selftest + 单测 + 人读实现。
> - **净结果**：`H_basis` 仍 **18**（切片与 recipe 都不进基）；`H_cache` 2 → **3** recipe / 128；
>   幻方 `derived` 仍 0，但**首次有 `hybrid=1` 的可核落格**（不再是「16 格全 legacy」的空账）。
>
> **P1/P2 实施记录 X（2026-10-21，并行轮 IV）—— 覆盖分区补全 + 策略即数据 + 巡检回滚**
>
> - **幻方第二格 hybrid（K-G，`cognition.policy.v1`）**：切片 `rule_policy_eval`
>   ← 新 recipe `nt.policy_rules.pure`（**策略即数据**：规则组写在清单里，
>   逐事件**首个命中** + 三值 `allow/warn/block`）；切片 `sequence_guard`
>   ← legacy `nt_policy_sequence`（相邻对扫描 + BFS 最短有害路径 ⇒ 纯谓词表达不了）。
>   ⇒ 为此**新增闭集动词 `policy`**（运行期 + 门两处同步，门回读 Rust 常量）。
>   ⇒ **`derived` 仍 0 是诚实值**：K-G 的另一半不可 recipe 化。
> - **契约逐字对账**（新门判据）：recipe 清单的 `contract` 必须与切片的 `contract`
>   **逐字相同** ⇒ 切片不得承诺实现没实现的东西。
>   - 起因（实测）：台账里 P-G 切片写「`max_length: Number` 入参 / `admitted: bool` 出参」，
>     而实现只有「`{text}` 入 / `{match: bool}` 出」⇒ **台账比实现承诺得多 = 谎报覆盖度**
>     ⇒ 已把 P-G 契约**收窄到实现**，门以后自动抓同类漂移。
> - **第三种账目 `supersedes`**：某 legacy 后端的职责**已被 recipe 取代**时
>   （K-G 的 `nt_hook_rules`）由 coverage 条目的 `supersedes` 字段记账
>   ⇒ 不用把已被取代的后端**谎报**成「仍在承担某切片」。
> - **legacy 强制认领**：每个 `kind=legacy` 可执行项必须被恰好一条 coverage 认领
>   （或被 `supersedes` 记账）⇒ 关掉「挂个后端却不记账」的谎报入口；
>   P-G 补第三切片 `jailbreak_family_classification`（契约串逐字取自
>   `crates/nt-jailbreak-detect` 的真实 `ScanReport`/`Verdict`）⇒ 覆盖分区**完整**。
> - **合成器接上落格**（`nt_synth.rs` +1,558 行）：`SquareLedger` 读幻方台账 ⇒
>   切片契约**投影**成目标签名 ⇒ 合成成功即产出**机器生成**的 `implements` 声明
>   （投影不再靠人手写）。投影口径 = **契约串的头部类型名**（名字级）；
>   投影不出来时**如实披露「一致性未核」**，**不臆造**类型名。
> - **自动回滚扩到「换上之后才坏」**（`sweep_unhealthy` + 宿主周期巡检）：
>   判据 = 执行器自报健康的**持续采样**（`health()` 是活探针 ⇒ 能采到）；
>   **明确否决**「失败率」与「延迟 p95」（仓内无可复用信号 ⇒ 都要**新采集面**
>   = ADR 级决定）；阈值 60s + 连续 2 轮确认（均标「待实测校准」，
>   理由：假阳性会**永久丢掉好版本** ⇒ 代价不对称 ⇒ N≥2）。
> - **门自证**：幻方门死夹具 53 → **55**、活夹具 3 全绿；基门死夹具 30 → **41**。
> - **净结果**：幻方 `cells=16 derived=0 hybrid=2 legacy=14`；
>   `H_basis` 仍 **18**；`H_cache` 3 → **4** recipe / 128；
>   能力树 crate 测试 220 → **241**。
>
> **开放问题 4（2026-10-21 新增，由合成器的实测 Hole 逼出来）**：
> 「16 格由基生成」这条不变量**当前不满足** —— 基里 9 个 primitive 的契约**全是**
> `Any -> Any` ⇒ 切片的**有类型**契约（如 `InputAdmission -> MatchVerdict`）
> **在基里不可达**（合成器如实报 Hole：「缺一个能产出 `MatchVerdict` 的 primitive」）。
> ⇒ 两条路（**都要 ADR 级决定**，本窗不擅自选）：
> 1. **基增类型化 primitive**（例如 `p.pure.typed : A -> B` 一族）
>    ⇒ 动 `H_basis`（+N）⇒ 须过 §4.5.5 的准入（≥2 生产消费者 + 降描述长度 +
>    ADR + 基预算）⇒ **基预算要重开**；
> 2. **切片契约一律 `Any -> Any`**（有类型的名字降级为**人读描述**，不再是类型）
>    ⇒ 契约的**信息量下降**，但「由基生成」立刻可满足 ⇒ 与 §4.5.7 的「16 个契约类型族」
>    说法冲突（族 ⇒ 得有类型）。
> ⇒ ⛔ 在这条裁决之前，**不得**把任何格标成 `derived`（当前判据已挡住：derived 要求
>    全部 recipeable 切片被 recipe 覆盖，而覆盖凭据必须**逐字**对上契约 ⇒ 假 derived 进不来）。

> **开放问题 4 的裁决（2026-10-21，并行轮 V）—— 走路线 2（契约一律 `Any -> Any`），
> 并把「类型」这个词从契约里请出去**
>
> **裁决**：切片契约的类型一律 `Any -> Any`；契约里那些**有类型的名字**
> （`InputAdmission -> MatchVerdict` 之类）**降级为「人读描述」**，
> 并在清单里显式标注它们**不是类型**（例如 `contract_kind = "any"` ＋
> `intent = "InputAdmission -> MatchVerdict"`）⇒ 读者看到的是**意图**，不是类型承诺。
> ⇒ 「16 格由基生成」这条不变量在 `Any -> Any` 口径下**可满足**；
> `derived` 的判定回到「覆盖是否完整 ＋ 契约是否逐字对上」，类型不再是阻塞项。
>
> **为什么路线 1（基增类型化 primitive）现在不收**（三条，按重要性排）：
> 1. **「能产出任意类型」的 primitive 就是穿了戏服的 `Any -> Any`** —— 它宣称类型定向，
>    实际是万能转换 ⇒ 类型检查器会因此**误以为自己有了鉴别力**
>    （这正是 §17.11 家族里最贵的形状：报 PASS 却结构上不可能失败）。
>    ⇒ 只有**真的**类型定向的 primitive（例如 `p.pure.text_len : Text -> Int`、
>    `p.pure.evidence : Evidence -> Any`）才有资格进基。
> 2. 真的类型定向 primitive 要过 §4.5.5（**≥2 个真实生产消费者** ＋ 降描述长度 ＋
>    ADR ＋ 基预算）⇒ **当前没有**满足条件的候选：合成器与回滚巡检消费的都是
>    `Any -> Any` 契约 ⇒ 现在加「类型化」只是给台账换写法，不产生任何新能力。
> 3. 路线 2 的代价（契约类型信息量下降）是**真实的**，但可以**诚实承载**：
>    降级不是丢掉意图，而是把意图从「类型」挪到「描述」并**显式标注**，
>    读者与门都能看见「这里没有类型承诺」。
>
> **代价（如实记账）**：
> - 类型检查器（`crates/nt-core-capability-tree/src/nt_term.rs`）保留**结构**鉴别力
>   （arity / law / 组合律），**类型维度今天的鉴别力 = 0**（基里没有任何真的类型定向
>   primitive）⇒ 这一点在 `nt_term.rs` 的模块文档里已如实记账。
> - §4.5.7 的「16 个契约类型族」改述为「16 个契约**族**（命名的意图族）」，
>   **族**不再蕴含**类型**。
> - 幻方清单里凡出现有类型名字的地方，必须同时写明 `contract_kind = "any"`，
>   否则就是「用一个类型形状骗人」⇒ 属于 §4.8 同类的**表述不实**。
>
> **再开条件（满足任一即重开）**：
> - 出现**真的**类型定向 primitive 且有 **≥2 个真实生产消费者** ⇒ 按 §4.5.5 走基预算；
> - 出现某个切片契约**必须**靠类型来保证正确性（`Any -> Any` 会让它失去鉴别力）⇒
>   此时才值得为那一个切片单独开类型化通道，而不是为全族开口子。


---

## 5. 沉积阶梯：每次吸收先问「最低充分层是哪层」

这是「熔炼万物」的核心算法，不是新流程，是把 Ladder 用到能力吸收上。
**先推导，再压缩，最后才落文件**：

1. **推导**：能否由 `(P, L)` 合成一个项？（零文件，只写 recipe）
2. **压缩**：能否把已有 N 个相似项压成 1 个参数化 recipe/law？
3. 只有以上都失败，才走下面的阶梯。

| 阶 | 落点 | 要编译吗 | 典型 | 准入判据 |
|---|---|---|---|---|
| **-1** | 推导 | 否 | `seq/bind/adapt/guard` 组合 | 预算内有项 ⇒ 只写 recipe，不新增模块 |
| **0** | 去重 | 否 | 现有 registry / `nt_find` | 已存在且可用 ⇒ 不新增 |
| **1** | 知识 | 否 | `SKILL.md`、prompt、playbook | 只需「知道怎么做」 |
| **2** | 声明 | 否 | JSON/TOML 规则、阈值、路由表、模板 | 行为可用有限词汇表表达 |
| **3** | 组合 | 否 | 手写 `composes_from` 配方 | 自动合成失败，但已有 cell 能手工拼出来 |
| **4** | 进程 | 否 | Python stdlib、外部 CLI、MCP | 需要 I/O/状态/独立生命周期 |
| **5** | 沙箱 | 宿主一次 | WASM component | 不可信第三方代码、需强隔离 |
| **6** | 内核 | **是** | Rust 端口/引擎/加密/并发 | 只有 1–3 条内核准入成立 |

> **压缩是收尾动作**：每次新增后跑 `compress`；能把相似项归并的，必须归并，否则 `H_basis` 会缓慢上升。
> **推导是入口动作**：能在基上合成，就不许落任何新文件——只写一条可淘汰的 recipe。

### 5.1 内核准入测试（答不上就不许进 Rust）

> 在问这五问之前，先过 §4.5.5：能推导就不加 primitive；能压缩就不加 recipe；能加 primitive 就不加模块。

1. 是否触及内存/并发/加密/审计口径等**不可降级的不变量**？
2. 是否在 **<1ms** 热路径上，进程/WASM 开销不可接受？
3. 是否需要长期独占 OS 资源或全局单例？
4. 能否用「数据 + 组合」表达而不损失正确性？
5. 是否有 ≥2 个生产消费者 + 实测成本证据？

> **规则**：第 1–3 任一为「是」才考虑第 6 阶；否则**停在最低充分层**。
> 第 4 为「能」⇒ 直接降级，不许用 Rust 图省事。
> 第 5 为「否」⇒ 按 `ADR-RUST-PYTHON-SEAM` §3.2 走 Python。
> **顺序**：先问「能否推导/压缩」（§4.5.5），再问这五问；满足上述组合条件才允许进第 6 阶。

### 5.2 「熔炼」产物不是代码，是提案

每次外部吸收产出 `CapabilityProposal`：

```json
{
  "id": "proposal-2026-10-20-001",
  "source": "owner/repo@commit",
  "target_cell": "K-G",
  "tier": "declarative",
  "kind": "recipe",
  "term": "seq(http_get, seq(bind(extract, schema), score))",
  "basis_refs": ["p.http_get", "p.extract", "p.score", "l.seq", "l.bind"],
  "artifact": "cells/nt_hook_rules/rules.json",
  "provides": ["hook.eval.v1"],
  "requires": ["event.stream.v1"],
  "contract": {"input": "...", "output": "..."},
  "selftest": "cells/nt_hook_rules/selftest.json",
  "evidence": ["read:src/hook.rs", "test:...", "license:MIT"],
  "expected_gain": "覆盖 K-G 的规则求值缺口",
  "compression_gain": "3 个相似 recipe → 1 个参数化 recipe；|P|+|L| 不变，recipes -2",
  "risk": "low",
  "rollback": "restore previous artifact + spine.replace(old)"
}
```

- 提案先落 `.neotrix/proposals/`，**不直接改生产**。
- 验证通过后由 conductor 提升（promote），记录 ledger 与熵 delta。
- `kind=recipe` 的提案**不进注册表**，只进 recipe 缓存；`kind=primitive/law` 才改基。
- 每个提案必须报告 `H_basis` delta；`delta > 0` 需要额外裁决（§4.5.5）。
- 只有 `tier=kernel` 的提案才允许改 Rust，且必须附 §5.1 的五问答案。

---

## 6. 热更新协议（绑定层）

### 6.1 `CellManifest` 最小字段

```yaml
schema: nt.cell/v1
id: nt_hook_rules
version: 1.4.0
row: K            # P|K|A|E
col: G            # Q|T|V|G
tier: declarative # skill|declarative|process|wasm|kernel
kind: recipe      # primitive|recipe（law 属于内核，不是 cell）
trust: first-party
provides: [hook.eval.v1]
requires: [event.stream.v1]
contract:
  input: schema/hook_eval.in.json
  output: schema/hook_eval.out.json
# kind=recipe：
term: "seq(http_get, seq(bind(extract, schema), score))"
basis_refs: [p.http_get, p.extract, p.score, l.seq, l.bind]
# kind=primitive：
# primitive_kind: read   # read|write|call|emit|observe|wait|random|clock|pure
entry: cells/nt_hook_rules/rules.json
selftest: cells/nt_hook_rules/selftest.json
fallback: allow      # allow|deny|degrade（必须显式）
cache: {ttl_s: 3600, evict: lru}   # 只有 recipe 需要
cost: {latency_ms: 1, tokens: 0}
source_refs: [ABSORPTION-...]
license: MIT
```

> **2026-10-21 裁决的字段增补（§4.8）**：
>
> - `provides` 在本清单里是**实例端口**（本次实现的能力标签，运行期按 pipeline 动词集合派生）；
>   **契约端口**（16 族）由幻方台账唯一定义，recipe 通过下面的 `implements` 引用它。
> - **新增可选字段 `implements`**（`kind=recipe` 且该 recipe 要**落进某个幻方格**时必填）：
>   ```yaml
>   implements:
>     contract: perception.guard.v1   # 契约端口（必须逐字等于该格的 provides）
>     slice: input_length_admission   # 该契约下的具名切片（必须存在于该格的 contract.slices）
>   ```
>   ⇒ 投影（哪个实现覆盖了哪个契约的哪个切片）因此**逐字可核**（§4.8 裁决二）。
> - `requires` 在本清单里是**实际接线**（运行期真正消费的端口；纯 recipe 必须为空），
>   与幻方格的**计划级** `requires` 是**两层**（§4.8 裁决三），判据 `recipe.requires ⊆ cell.requires`。
> - 幻方格侧对应新增 `contract.slices`（切片清单）与 `coverage`（**覆盖分区**），
>   格状态新增 `hybrid`（部分切片被 recipe 覆盖）⇒ 见 §4.2 的不变量 11/12。

### 6.2 信任分级（热层的安全边界）

| 级别 | 来源 | 可绑定端口 | 隔离 | 自动提升 |
|---|---|---|---|---|
| **T0** | 内核签名 | 全部 | 无（同进程） | 是 |
| **T1** | 本仓作者 | 只读 + 白名单 | 无（同进程） | 是（需 selftest + review） |
| **T2** | 社区 | 只读 + 网络白名单 | 子进程 / cwd jail | **否**（需人工/评估） |
| **T3** | 不可信 | 无 ambient | WASM 沙箱 + 资源限额 | **否** |

依据：Agent Skills 生态的实证综述报告 **26.1% 的社区 skill 含漏洞**（arXiv 2602.12430，2026）；热层必须默认不信任外部产物。

### 6.3 生命周期与原子替换

```
discovered → verified → admitted → active → draining → retired
                    ↘ quarantined（失败/回滚）
```

- **verify**：schema + standalone selftest + contract test +（可选）shadow eval。
- **admit**：trust/quota/health/许可。
- **swap**：先构造新执行器 → `Spine::replace`（事务化）→ 旧 `Arc` 保留用于回滚 → canary → drain → retire。
- **reconcile**：启动 + `/v1/capabilities/reload`（新增）时对比 desired/actual；只应用通过 verify 的差异。
- **rollback**：保留上一版 artifact 与执行器；回归指标越线自动 `replace(old)`。

> ⛔ 内核**不热更新**。内核改动 = 重新编译 + ADR + 熵预算；这是「轻核」的代价，也是它的边界。

---

## 7. 轻 Rust 构建契约

### 7.1 目标 crate 形态（分阶段，不搞大爆炸）

```
nt-kernel-api      # 9 个端口 trait + term AST + 契约类型；零重依赖
nt-kernel-host     # 存储/事件/模型/进程/追踪/策略/配置 + term 求值器
nt-cell-<family>   # 可选能力 crate（只依赖 kernel-api；独立编译）
nt-assembler       # 只链接「本次发布需要的」cell + host
```

- 日常循环：`cargo check -p nt-kernel-api`（秒级）。
- 能力迭代：不编译；改 manifest / skill / script。
- 内核迭代：`cargo build -p nt-kernel-host`（受控）。
- 发布：`nt-assembler` 一次链接。
- ⛔ 不在本 ADR 立刻拆 crate；先用 feature 门 + 依赖审计把「重依赖」挡在 kernel 外，再逐步抽。

### 7.2 六道棘轮门（每道都要 `--selftest` + 死/活夹具）

| 门 | 判据 | 失败含义 |
|---|---|---|
| `check-kernel-surface` | 内核公开符号/端口 vs baseline，只减不增 | 有人把能力塞回内核 |
| `check-basis` | `P/L` 台账、闭集、只减不增、每个 primitive 有 contract/selftest/evidence | 基被悄悄扩张 |
| `check-cell-manifest` | schema/selftest/license/trust/source_refs 必填；`kind=recipe` 另需 `term/basis_refs`，`kind=primitive` 另需 `primitive_kind` | 热产物不可追溯 |
| `check-square-closure` | 16 格、无环、无孤儿、无重复 provides、对角线可解析 | 幻方出现空洞/冲突 |
| `check-registry-closure` | 每个 `impl CrystalPlugin` / `ManifestPlugin` 已登记；每个 `SKILL.md` 已索引；每个 market 条目有 JSON 孪生 | 又出现 B2/B5 式分叉 |
| `check-entropy` | `H_basis(t+1) ≤ H_basis(t)` 且 `H_cache ≤ C_max`（首次建 baseline） | 熵增未被发现 |

> 依据 `AGENTS.md`「新门必须先证明自己会失败」：每道门必须有 dead fixture（必须红）与 alive fixture（必须绿），且 `--selftest` 不依赖工作树。
>
> **2026-10-20 P1 实施（数据面）**：`plugins/scripts/ops/nt_basis_audit.py` 已落地 `check-basis` + `check-cell-manifest` + `check-entropy` 的可执行子集：基闭集（8 effect kinds / 9 laws）、primitive 四要素、`H_basis` 集合级棘轮、CellManifest schema/引用闭包、`H_cache` 上限。`p.pure.kernel` recipe 另查**封闭 pipeline 动词**（当前仅 `flow_match`），防止「清单写 op、运行时忽略」的假 recipe。`--selftest` = 14 类死夹具 + 1 活夹具；CI `check` job 显式跑 selftest + `--strict`。
>
> **2026-10-20 P1 首个 DataCell（同一会话）**：`config/cell-manifests/nt.flow_filter.pure.json` + `nt_data_cell.rs` 把 `p.pure.kernel` 的 `flow_match` 接进脊柱（id `data-cell::nt.flow_filter.pure`，输入 `{port,proto,host}` → `{match}`）。执行复用既有纯谓词 `nt_flow_matches`，不新增 primitive/law ⇒ `H_basis` 保持 18。`nt-crystal-serve` 启动与 `capability-call` CLI 均装载；清单坏/未知 op/输入类型错/未知字段一律 fail-closed。生产级完整执行器（多 op、缓存、类型检查）仍未做。
>
> ⛔ **P0 action 6（overrides 真 delta）仍被阻塞，未改写路径**：`crates/nt-core-capability-tree/src/cli.rs::save_registry` 仍把**合并快照**同时写入 base 与 `capability_overrides.json`（代码内已标 shortcut）。安全改法须同时满足三项：① CLI 保留 `merge_overlay` **之前**的 base clone 并传给 `save_registry`（否则只能拿落盘 base 猜 diff）；② `merge_overlay` 增加删除/边删除语义或 tombstone（当前只能加节点/边，delta 无法表达删项）；③ `.neotrix/capability_overrides.json` 的他窗 WIP 清干净。②未做前改 ① 会产生「删了又复活」的静默漂移，故本轮只留判据、不碰 live overlay 与写路径。
>
> **2026-10-20 P1 实施（结构面，同一会话）**：其余三道门已落地并接入 CI：
> - `plugins/scripts/ops/nt_square_audit.py`：16 格坐标/契约闭合/无环/唯一根/可达 sink/两条 ADR 对角线/8 跳预算/legacy 状态棘轮。`--selftest` = 13 类死夹具 + 1 活夹具；当前如实报告 `derived=0 legacy=16`（新增 legacy 会红）。
> - `plugins/scripts/ops/nt_registry_audit.py`：71 个 `impl CrystalPlugin` ↔ `register_all_crystal_plugins()` 唯一登记数组逐项一致；71 个 `SKILL.md` ↔ `skill_index`（顶层导航页为显式例外）；编译期 market 7 条 ↔ JSON 孪生。`--selftest` = 9 类死夹具 + 1 活夹具（2026-10-26 增至 10 类：新增 `market-runtime-only`；同日 `runtime_only` 由「报告数量」改为「非 0 判红」）。
> - `plugins/scripts/ops/nt_kernel_surface_audit.py`：K1 九端口闭集、anchor 真实、声明 trait 存在、anchor 文件 `pub trait` 只减不增。`--selftest` = 11 类死夹具 + 1 活夹具；当前 `materialized=7 module-only=1 external=1`（tool 尚未抽 trait，clock 由宿主承接），缺口显式报告、不伪装成 9/9。
>
> ⛔ 尚未做：生产 cell 全量迁移、DataCell 多 op/缓存/完整 term 类型检查器（首个 `flow_match` 试点已落地）；`config/cell-manifests/` 缺失时门显式报 absent，不伪造 recipe。`check-square-closure` 的 `derived=0` 与 `check-kernel-surface` 的 `materialized<9` 是**已锁定的诚实缺口**，不是通过判据。

### 7.3 熵公式（可计算、可解释）

```
H_basis = |P| + |L|              # 主棘轮：primitive 数 + 法则数；只减不增
H_cache = |recipes|              # 有界：TTL/LRU，不超过 C_max
H_quality = w1·orphans + w2·duplicates + w3·untested_cells
          + w4·drift + w5·unregistered

H = w0·H_basis + w1·H_cache + H_quality
```

- `P`：primitive 集（世界接口 + 纯函数），每个都有 contract/selftest/evidence。
- `L`：生成法则集（9 条闭集；新增 = 内核变更 + ADR）。
- `recipes`：派生项缓存；可淘汰，不进注册表。
- `orphans`：无消费者、无生产调用方的 cell。
- `duplicates`：同一 `provides` 多份实现且无区分证据。
- `untested_cells`：无 standalone selftest / 无契约测试。
- `drift`：desired manifest 集 vs spine 实际集。
- `unregistered`：有实现但未登记（B2 类；primitive/law 未进基账）。

**目标（P2 后）**：`H_basis` 非增（新增 primitive/law 必须净减或持平 + ADR）；`H_cache ≤ C_max`；`H_quality → 0`；`hot_landing_ratio ≥ 80%`。
其中 `hot_landing_ratio` = 以 recipe/数据/进程/技能落地的吸收数 / 总吸收数。

---

## 8. 统筹协调：conductor 的五本账

基座不替 cell 干活，基座只做**协调**。conductor 维护五本账：

| 账 | 内容 | 现有承接 |
|---|---|---|
| **能力账** | cell → provides/requires/health/cost | `Spine` + `HubReport` |
| **基账** | `P`/`L` → 证据/复用/ADR/压缩收益 | `capability_systems.toml` + `absorption-audited.json` |
| **信任账** | cell → trust tier / 许可 / 来源 | `nt_shield` + `nt_approval` + `absorption-audited.json` |
| **预算账** | cell → quota / token / latency | `PluginRegistry.quota_*` + `nt_conversation_budget` |
| **回执账** | 每次调用 → 结果/证据/副作用 | `neotrix-audit` + `nt_session_receipt` |

协调规则：

1. **cell 不写全局状态**：经 `Store` 端口写命名空间；经 `Event` 端口发事件。
2. **重复 provides**：按 `evidence > health > cost` 排序，低分降级为 `DeclaredOnly`。
3. **未知 requires**：不猜，报 `hole`，进入吸收任务单。
4. **版本不匹配**：拒绝绑定，列出兼容版本。
5. **预算耗尽**：`QuotaPressure::Low` → 优雅收尾；`Exhausted` → fail-closed。
6. **冲突不可自动裁决**：升级为 `proposal`，人工/评估决定（不静默覆盖）。
7. **派生项不进注册表**：只进 recipe 缓存；注册表只存 `P` 与 `L`。
8. **合成失败 = Hole**：不自动加模块；`Hole` 进吸收任务单，按 §4.5.5 决定是否补 primitive。

> conductor 还负责 **goal → term** 的合成与 **compress** 的周期调度；合成失败不自动加模块。
> conductor 的策略应是**数据**（JSON/TOML），不是散落在 Rust 里的 `if`。
> 现有 `nt_orchestrator` / `nt_arbitrator` 可以复用，但阈值与权重必须外置。

---

## 9. 自迭代补缺陷：把「熔炼」变成闭环

现有零件已经齐了，缺的是统一的 `CapabilityProposal`、生成器与账本：

```
sense → diagnose → derive → propose → verify → promote → record → compress → rollback
```

| 阶段 | 输入 | 现有承接 | 产物 |
|---|---|---|---|
| sense | telemetry / selftest 失败 / 幻方空格 / drift | `nt_observability`、`nt_meta_metrics`、`nt_health_probes` | 缺口清单 |
| diagnose | 失败样本 | `nt_failure_diagnosis`、`nt_crystal_core::self_healing` | 根因标签 |
| derive | 根因 + 目标契约 | 类型检查器 + 合成器（§4.5） | `term` 或 `Hole` |
| propose | `Hole` + 外部源 | `nt_crystal_smelter`、`nt_core_absorb`、`nt_capability_new.py` | `CapabilityProposal` |
| verify | 提案 | standalone selftest + `nt_eval_loop` + canary | 通过/拒绝 |
| promote | 通过提案 | `Spine::replace` + trust gate | 新 recipe / primitive / law |
| record | 提升结果 | `absorption-audited.json` + `.neotrix/kv` | ledger + 熵 delta |
| compress | 新增/存量 recipe | `compress` 法则 + 反合一 | 参数化 recipe / 新 law 提案 |
| rollback | 回归 | 保留的旧执行器 | 自动回滚 |

**关键纪律**：

- **先推导，推导不出才提案**；提案优先 primitive（数据），不优先模块。
- 吸收**默认不产 Rust**；只有 §5.1 五问通过才升级到 kernel。
- 每次吸收必须回答「落到哪一格、补了什么 `provides`、缺什么 `requires`、`H_basis` 变化多少」；答不出 = 未完成。
- 每次 promote 后跑 `compress`；能归并的必须归并，否则不算闭环。
- 回滚是**一等公民**：没有 rollback 的 hot update 不允许上线。
- 自迭代本身也要有 `selftest`：用固定的失败样本验证「诊断→推导→提案→验证→回滚」链路。

---

## 10. 迁移路线（按风险从低到高）

### P0：解锁热层（1–2 天，有界 Rust）

| 动作 | 文件锚点 | 验收 |
|---|---|---|
| 1. 给注册表加 `register_meta(PluginRecord)`，保留 `register(&dyn CrystalPlugin)` 作为便利层 | `nt_plugin.rs` | 一个 manifest 条目经 `register_meta` 能注册，无需改 71 个 impl |
| 2. serve 改调 `register_all_crystal_plugins()`（单一登记点） | `nt_crystal_serve.rs` | `/v1/capabilities` 的 `crystal_plugins` 从 2 → 71 |
| 3. `/invoke` 准入改为「spine 有则允许；`plugin::` 允许；否则查 market」 | `nt_crystal_serve.rs` | `plugin::echo` 可调用 |
| 4. 启动时 `ManifestDirSource` + `discover_into_spine`；新增 `/v1/capabilities/reload` | `nt_capability_hub.rs`、serve | 加一个 JSON → reload → 可发现；删掉 → 降级 |
| 5. market 清单外置为 `config/market-manifest.json`（运行时 JSON 优先 + 编译期 const 回退） | `market.rs` | 新增能力不改 Rust 数组 |
| 6. `capability_overrides.json` 改为**真 delta**（只存差异）或删除 | registry | merge 后与主表一致，无 30 处 body 分叉 |

**P0 的硬验收**（缺一不算）：

- 新增一个 `plugin::<name>`：只写 manifest + 脚本，**不跑 cargo**，`/capabilities` 可见、`/invoke` 可执行。
- 杀掉脚本：executability 自动降级，不崩服务。
- 替换脚本：`/reload` 后新行为生效，旧版本可回滚。
- `cargo test -p neotrix --lib` 绿；新增测试覆盖「发现→调用→降级→回滚」。

> **硬验收的当前状态（2026-10-20 收口，实施记录 V–VII 之后）**
>
> | 硬验收 | 状态 | 证据 |
> |---|---|---|
> | 新增 `plugin::<name>`：只写 manifest + 脚本 | ✅ | `ManifestDirSource` + `/reload`；HTTP e2e（`/capabilities` 可见 + `/invoke` 返回结果） |
> | 杀掉脚本 ⇒ executability 降级、不崩服务 | ✅ | `EngineExecutor::health()` 复核绝对路径（文件消失/摘执行位 ⇒ 立即降级）；⚠️ 只覆盖**文件级**消失，「文件在但行为坏」由调用失败暴露 |
> | 替换脚本 ⇒ 新行为生效 | ✅ | 事务化热重载（先换后摘）+ HTTP e2e（v1 → v2 行为切换） |
> | 替换脚本 ⇒ **旧版本可回滚** | ✅ | 版本化回滚栈 + `POST /v1/capabilities/rollback`（可逆）；HTTP e2e（回滚后回到 v1） |
> | 测试绿 + 覆盖「发现→调用→降级→回滚」 | ✅（**但全量 `cargo test -p neotrix --lib` 仍红在他窗 WIP**） | 干净检出：capability-tree 198 / neobot hub 20 / serve bin 10 / DataCell 20 全绿；「降级」用例在 neobot 侧，「回滚」在 serve + capability-tree 侧 |
>
> ⇒ **四条硬验收均已落生产接线**（不是只有测试）；唯一未绿的是**全工作区**测试档，
> 原因在他窗在途 WIP（本窗文件不在其报错列表）。

> **P0 实施记录（2026-10-20，本窗）**
>
> - **动作 1–5 已完成**。验证命令与结果：
>   - `cargo check -p neotrix --bin nt-crystal-serve` 通过；
>   - `cargo test -p nt_core_capability_tree --lib` 133 测通过（含 JSON 清单与编译期 const 逐字段一致）；
>   - `cargo test -p neotrix-neobot --lib nt_capability_hub` 14 测通过（含「清单→脊柱→子进程」端到端、二进制消失立即降级）；
>   - `cargo test -p neotrix --lib plugin_registry_tests` 28 测通过（含 71 个插件全登记）；
>   - `cargo test -p neotrix --bin nt-crystal-serve` 5 测通过，其中 `reload_manifest_plugins_wires_spine_and_registry` 覆盖「加 manifest → 脊柱/名录/ids 可见 → 二次 reload → 删 manifest → 脊柱/名录降级」。
> - **动作 6 未做**：`.neotrix/capability_overrides.json` 被他窗改脏；写入侧真 delta 化需先加载「无 overlay 基础」再 diff，不能只改读侧（按 `updated_at` 跳过旧 overlay 会破坏「基础重生成后手动变更仍生效」的既有承诺）。已按仓规在 `cli.rs::save_registry` 留 `shortcut:`，回访点 P1 `H_basis` 记账。
> - **硬验收**：
>   - 「杀脚本/删脚本 → executability 降级」已做：`EngineExecutor::health()` 复核构造时解析到的绝对路径，文件消失/摘执行位后下一次 `/capabilities` 立即降级（`neotrix-neobot` 新测 `二进制消失后健康检查立即降级`），无需 reload。⚠️ 只覆盖文件级消失，不检测「文件在但行为坏」；后者由调用失败暴露。
>   - 「替换脚本」：执行器每次调用都重新解析并启动该路径，**脚本内容替换即时生效**；manifest（命令/参数）变更需 `/reload`；版本化回滚未做（P1）。
>   - HTTP `/invoke` 与 hub 层共用 `spine::dispatch`，hub 层子进程调用已由 `neotrix-neobot` 端到端测试覆盖；HTTP 层本次以编译 + serve 组合测试为准。
>
> **P0 实施记录 II（2026-10-20，接续窗）—— 「旧版本可回滚」+「无 fail-closed 窗口」**
>
> - **热重载语义改写：先摘后登 → 先换后摘（事务化）**。
>   - 旧语义（`unregister_namespace(0)` + `register`）因 `register` 不覆盖，
>     只能在重登前先摘 ⇒ **摘与登之间是 fail-closed 窗口**（`Ok(None)`），
>     且**清单写坏的那一次 reload 会把整层插件打趴下**。
>   - 新语义（`CapabilityHub::reload_plugin_entries`，`nt_hub.rs`）：逐条
>     `Spine::replace`（单次 `BTreeMap::insert`，不可能中途失败）⇒ 清单没变的 id
>     **全程有执行器**；只摘「新集合里已不存在」的 `plugin::` id ⇒ 只有**真被删掉**
>     的能力才消失。旧执行器由 `ReloadOutcome::superseded` 交出。
>   - **变异证据**（探针已还原，`rg MUTATION-PROBE` 零命中）：把实现改回「先摘后登」
>     后，新测 `热替换_未变能力全程有执行器_不产生空窗` 与 `热替换_不误伤非插件能力`
>     **双双见红**（`removed` 里出现了本该留下的 id）⇒ 该测不是空转。
> - **版本化回滚栈**（新模块 `crates/nt-core-capability-tree/src/nt_rollback.rs`）：
>   热替换时把旧执行器压栈（每 id 上限 8 版 ⇒ 长跑进程内存有界）；
>   `rollback(id)` 走 `Spine::replace` 换回上一版，**被换下的当前版压回栈顶**
>   ⇒ 回滚**可逆**（再调一次即前滚）。锁中毒 / 换回失败一律 `Err`（fail-closed）。
> - **HTTP 面**：`POST /v1/capabilities/rollback`（`{"id":…}` 或 `{"all":true}` 或空 body）
>   新端点；`/v1/capabilities` 上报 `rollback_path` 与 `rollback_ready`；
>   `/reload` 的响应改为如实字段（`applied/removed/superseded/failures/
>   registry_failures/bad_manifests`）—— **解析不了的清单文件也进 `bad_manifests`**，
>   不再只落日志。
> - **验证（2026-10-20 实测）**：
>   - `cargo test -p nt_core_capability_tree --lib` → **140 passed / 0 failed**
>     （新增 7 测：3 测事务化热替换 + 4 测回滚栈）；
>   - `cargo test -p neotrix --bin nt-crystal-serve` → **7 passed / 0 failed**
>     （新增 2 测：`reload_then_rollback_restores_previous_version`、
>     `reload_reports_broken_manifest_without_killing_others`）；
>   - **HTTP 端到端**（真起 `nt-crystal-serve`，独立 `CRYSTAL_CONFIG` 免 token）：
>     `/v1/capabilities` 可见热插件 → `/invoke` 返回 `{"k":"v"}`（v1 行为）
>     → 改清单 → `/reload`（`applied=1, removed=0, superseded=1, rollback_ready=1`）
>     → `/invoke` 返回 `{"v":2}`（v2 行为）→ `/rollback`
>     （`rolled_back=["plugin::e2e_echo"]`）→ `/invoke` **回到** `{"k":"v"}`
>     → 塞一个坏 JSON → `/reload` 如实报 `bad_manifests` 且**好能力仍可调**。
>     ⇒ HTTP `/invoke` 层首次有真机证据（此前只有 hub 层端到端）。
> - **诚实缺口（未做）**：
>   - 动作 6（`capability_overrides.json` 真 delta）**仍未做** —— 三个前提
>     （预合并基础副本、`merge_overlay` 的删除/tombstone 语义、干净的实时 overlay）
>     未同时满足；`merge_overlay` 至今只支持**增**节点/边，**删不掉**。
>     ⏩ **2026-10-20 并行轮进展**：删除/tombstone 语义 + 真 delta **代码侧已做**
>     （实施记录 V 的 B 流）；**写路径仍不动**（实时 overlay 仍脏）+ 剩两个读点要切。
>   - 插件「清单写坏 ⇒ 该条能力消失」仍在（解析层跳过坏文件 ⇒ 该 id 不在新集合里
>     ⇒ 被摘）。**同层其他能力不受牵连**（已由新测固定），但**该条**不会像旧执行器那样
>     继续服役 —— 要「坏清单保活」需解析层回传失败文件的 id 线索（未做）。
>     ⏩ **2026-10-20 并行轮进展**：该项**已做**（实施记录 V 的 C 流：写坏 ⇒ 保活旧执行器
>     + 如实上报 `kept`；文件被删 ⇒ 照常消失）。
>
> **P0 实施记录 III（2026-10-20，接续窗）—— 市场清单热重载（两个平面语义对齐）**
>
> - **问题**：市场清单的运行时 JSON 是 `OnceLock`（进程内只解析一次）
>   ⇒ 改 `config/market-manifest.json` **必须重启进程**；而同一批改造里
>   **插件侧已热更** ⇒ **两个平面的热更语义不一致**（ADR 实施记录 II 的诚实缺口之一）。
> - **做法**（`crates/nt-core-capability-tree/src/market.rs`）：
>   - 新增**覆盖层** `runtime_overlay()`（`RwLock<Option<&'static [ManifestEntry]>>`）
>     ⇒ `all_manifest_entries()` 读「覆盖层优先、`OnceLock` 兜底」；
>   - `reload_runtime_manifest()` / `reload_runtime_manifest_from(path)`：
>     解析 → 装入覆盖层 ⇒ **改 JSON 即生效，不用重启**；
>   - **fail-closed**：文件在但读不了/解析不了/条目非法 ⇒ `Err` 且**旧清单原封不动**
>     （⛔ 绝不「热更失败 ⇒ 换回编译期清单」—— 那会把「已上架能力」悄悄变成「没上架」）；
>   - **有界**：`ManifestEntry` 字段是 `&'static str`（运行时外部化靠 `Box::leak`）
>     ⇒ 每次热更泄漏一份解析产物 ⇒ 用 `MAX_RUNTIME_RELOADS = 256` 封顶
>     （超出即报错并提示重启进程）⇒ **长跑进程的泄漏有界**；
>   - **无运行时清单文件** ⇒ `Ok(0)`（合法部署形态，继续用编译期清单，**不是错误**）。
> - **接线**：`POST /v1/capabilities/reload` 现在**同时**热更插件清单与市场清单
>   （同一端点 ⇒ 两平面语义一致），响应新增 `market: {reloaded, entries, error}`；
>   插件侧失败与市场侧失败**分别如实上报**（`ok` 要求两者都干净）。
> - **验证（2026-10-20 实测）**：
>   - `cargo test -p nt_core_capability_tree --lib` → **142 passed / 0 failed**
>     （新增 2 测：热重载后新条目可见 / 热重载失败保持旧清单）；
>   - `cargo test -p neotrix --bin nt-crystal-serve` → **7 passed / 0 failed**；
>   - **HTTP 端到端**（真起服务，`NT_MARKET_MANIFEST` 指向临时清单）：
>     启动即见 JSON 里的哨兵 → 改 JSON → `/reload`
>     （`market:{reloaded:true, entries:8, error:null}`）→ **新哨兵可见、旧哨兵消失**
>     ⇒ 不用重启；→ 写坏 JSON → `/reload`（`ok:false`，`market.error` 有原因）
>     → **旧清单仍在生效**（未被换回编译期清单）⇒ fail-closed 成立；
>     → 插件侧 `/rollback` 仍可用 ⇒ **两平面互不干扰**。
> - **市场清单回滚**（实施记录 III 的补齐，同批接上）：
>   - 覆盖层加**历史栈**（深度上限 `MAX_MARKET_HISTORY = 8`）
>     ⇒ `rollback_runtime_manifest()` 换回上一版；被换下的当前版压回栈顶
>     ⇒ **回滚可逆**（再退一次即前滚）；无版本可退 ⇒ **如实报错**。
>   - **首次热更也必须有「上一版」**：进程刚启动时覆盖层是空的（当前生效的是
>     `OnceLock` 那份）⇒ 第一次热更必须**把启动态也入栈**，否则
>     `rollback_ready = 0` ⇒ **退不回启动态**（该缺陷由 HTTP e2e 实测发现并修）。
>   - HTTP：`POST /v1/capabilities/rollback` 加 `scope` 字段 ——
>     `{"scope":"market"}` 回滚市场清单（与插件侧是**两套独立的版本栈**）；
>     响应新增 `market: {rolled_back, entries, error, rollback_ready}`。
> - **仍然未做**：市场清单的**回滚栈不跨进程**（与插件侧同，重启即丢）；
>   插件侧回滚的是**执行器**，市场侧回滚的是**清单**（两者不可互换）。
>
> **P1/P2 实施记录 V（2026-10-20，并行轮）—— 四个余项并行推进**
>
> > 上一窗（接续窗）把「热层」侧的余项做完（P0 硬验收 + 无 fail-closed 窗口 +
> > 市场热更/回滚 + 非作者读实证的复活缺陷修复）后，剩下的是 **P1/P2 的真身**。
> > 本轮**并行**派 4 条互不重叠的流（**文件所有权不交叉**，子代理**不提交**，
> > 统一由主代理复核 → 干净检出验证 → 提交）：
> >
> > | 流 | 目标 | 独占文件 |
> > |---|---|---|
> > | A | **项类型检查器**（§4.5.4 的项语言；§4.5.4 明写「类型检查器必须在核」）—— 解析 + 合一 + 描述长度预算 + `Hole` 线索 | `crates/nt-core-capability-tree/src/nt_term.rs`（新）、`lib.rs`、`main.rs` |
> > | B | **动作 6 的代码侧**：`merge_overlay` 的**删除/tombstone 语义** + **真 delta**（只存差异）+ 应用方向 | `crates/nt-core-capability-tree/src/registry.rs`、`cli.rs` |
> > | C | **插件「坏清单保活」**：解析层回传失败文件的 **id 线索** ⇒ 写坏的那条**保留旧执行器**（与「文件被删 ⇒ 能力消失」严格区分） | `crates/neotrix-neobot/src/nt_capability_hub.rs`、`crates/nt-core-capability-tree/src/nt_hub.rs`、`neotrix-core/src/bin/nt_crystal_serve.rs` |
> > | D | **DataCell P1/P2**：多 op pipeline（合取组合 + `field_match` 谓词）、**`H_cache` 运行期配额强制**（值来自基台账）、**第二个 recipe** | `neotrix-core/…/plugins/nt_data_cell.rs`、`config/cell-*`、`plugins/scripts/ops/nt_basis_audit.py` |
> >
> > **约束（写进每条派工）**：不改他窗脏文件；⛔ 不碰 `.neotrix/*.json`；
> > ⛔ 不 `git add/commit`；⛔ 不在 `spine.rs`/`nt_hub.rs` 新增 trait（kernel-surface 门 0 增棘轮）；
> > ⛔ 不跑 `--all-targets` 全量（共享 target 目录 + 他窗 WIP）。
> >
> > **诚实边界**：幻方 `derived` 仍**大概率是 0** —— 迁移一格的前提是
> > 「recipe 的 `provides` 与该格端口**逐字相同**且 recipe 真的实现了那个契约」，
> > 当前试点 recipe 的端口（`flow.match.v1`）与 16 格端口不同族 ⇒
> > **不许为了 `derived>0` 把语义不对的格改成 derived**（那是伪造）。
>
> **P1/P2 实施记录 V（2026-10-20，并行轮）—— 四流落地（结果）**
>
> - **A 流：项类型检查器（核内）** —— 新模块
>   `crates/nt-core-capability-tree/src/nt_term.rs`（2,265 行）：
>   项语言解析（前缀 s-表达式）+ 类型变量**合一**（含 occurs check）+
>   **规则全部来自基台账的 law `signature`**（检查器**不内联**任何规则）+
>   描述长度预算（叶子 1 / 内部 1+子项和）+ `Hole` 线索（列出已考察的 primitive）。
>   - 关键取舍：**`Any` 是不透明具体类型，不是通配**（否则任何 goal 都满足 ⇒
>     类型检查退化成恒真门，比没有门更危险）。
>   - **生产接线**：`neotrix-capability term-check --term '<项>' [--goal] [--budget]`
>     （成功退出码 0 / 失败非 0，失败原因含缺失 primitive 线索）。
>   - **闭集门（我补的）**：`nt_term::tests::仓内每份CellManifest的项都必须类型正确`
>     ⇒ 拿**仓里现存的清单**当语料跑一遍（语料坏了门就红）；
>     **变异探针实证**：喂一份含 `p.nonexistent.kernel` 的清单 ⇒ 门红（已还原）。
> - **B 流：动作 6 代码侧（真 delta）** ——
>   `merge_overlay` 保留旧签名（跨 crate 兼容）⇒ 新增 `merge_overlay_with_tombstones`
>   （**删除语义**：顶层 `deleted_nodes` / `deleted_edges` 墓碑；删节点 ⇒ **级联删边**）；
>   新增 `compute_delta` / `apply_delta` / `semantically_equal`
>   ⇒ **核心不变式**：`apply_delta(base, delta(base, overlay)) == merge(base, overlay)`。
>   - **生产接线**：`neotrix-capability registry-delta --base --overlay [--output]` 与
>     `registry-apply-delta --base --delta [--output]`（**只读**：绝不写回注册表，
>     且**拒绝**写实时路径）。
>   - ⛔ **`save_registry` 仍是全量快照写**（实时 overlay 仍被他窗改脏 ⇒ 不改写路径）。
> - **C 流：插件「坏清单保活」** —— 解析层回传**失败文件的 id 线索**
>   （三级：清单 `name` 权威 > 文件名 stem 推断（且目录约定未被证伪）> 不给线索）；
>   枢纽新增 `reload_plugin_entries_keeping` ⇒ 写坏的那条**保留旧执行器**，
>   而**文件被删** ⇒ 照常消失（两者严格区分）。
>   - 响应新增 `kept`（本次保活的 id）+ `bad_manifests[].id_hint`；
>     变异探针 3 条（去掉 keep 过滤 / 线索恒 None / 宿主不传保留清单 ⇒ 各自见红）。
>   - ⚠️ 取舍：保活的是**旧执行器**（清单改了要等修好才生效），且
>     **文件名 ≠ 清单 `name` ⇒ 约定被证伪 ⇒ 不保活**（宁可消失也不复活错的 id）。
> - **D 流：DataCell P1/P2** ——
>   **多 op pipeline**（有序 op、同一输入、**合取**、**不短路**
>   ⇒ 「判不了」不会被前面的 `false` 掩盖）+ 新动词 `field_match`
>   （6 个比较符，**不是表达式求值**）+ **`H_cache` 运行期配额强制**
>   （值来自 `config/capability-basis.json`，Rust 里**无硬编码配额**；
>   超限**整批拒绝**；基台账读不到 ⇒ 拒绝装载）+ **第二个 recipe**
>   `nt.field_filter.pure`（3 个 op 合取）+ 10 例可执行夹具。
>   - **闭集一致性不是靠约定**：门 `nt_basis_audit.py` **回读 Rust 常量**
>     （`PURE_OPS` / `FIELD_CMP_OPS`）逐字比对，不一致 ⇒ 判红（解析不出来也判红）。
>   - **幻方 `derived` 仍 = 0**（诚实缺口）：两条 recipe 的端口
>     （`flow.match.v1` / `field.match.v1`）与 16 格端口**逐字不同**
>     ⇒ 台账**一个字节未改**（不许为了 derived>0 伪造）。
> - **主代理整合**：serve 侧改用 `register_data_cells_report`（三态：装载/被拒/登记失败）
>   ⇒ `H_cache` 配额拒绝在启动日志里**看得见**；并补上
>   `nt_dispatch_registry.rs` 的**墓碑感知读点**（旧的 `load_overlay_file` 会丢墓碑 ⇒
>   「删了又复活」）—— ⚠️ 另一个读点 `handlers_maintenance.rs` 当时**被他窗在改**
>   ⇒ ⛔ 未动（**这是动作 6 落地的剩余硬前提**）。
> - **本轮暴露的台账矛盾（诚实记账，未悄悄改语义）**：
>   ① `l.compress` 的签名 `{A_i -> B_i} -> ((A, Sigma) -> B)` **自相矛盾**
>   （结果侧的 `A`/`B` 与族侧不同名 ⇒ 零信息量）⇒ 建议台账改成
>   `{A_i -> B_i} -> ((A_i, Sigma) -> B_i)`；
>   ② ADR §4.5.3 要求 `alt`/`adapt`/`compress` 声明策略/契约/收益，
>   但 §4.5.4 的语法**没有承载它们的槽位**；
>   ③ `l.par` 的 `requires` 缺「效果合并策略」；
>   ④ 基里 9 个 primitive 契约全是 `Any -> Any` ⇒ 类型系统只能核**结构**，
>   核不了数据形状，且 `bind`/`guard` 在当前基上**无 primitive 可用**（如实报 `Hole`）。
>
> **实施记录 VI（2026-10-20，本窗）—— 台账与 ADR 对账：四条矛盾逐条落账**
>
> > 上一条记录列了 4 条「台账自身的矛盾」。本轮**只做台账 ⇄ ADR 对账**
> > （台账 + 核内类型检查器 + 本 ADR 的修订记录），**不改项语法、不扩基**。
> >
> > | 矛盾 | 处置 | 落点 |
> > |---|---|---|
> > | ① `l.compress` 签名自相矛盾 | **改台账**：`{A_i -> B_i} -> ((A, Sigma) -> B)` ⇒ `{A_i -> B_i} -> ((A_i, Sigma) -> B_i)`（族统一后的输入 + 自由压缩轴 ⇒ 族统一后的输出）；**检查器加形状门**：结果侧不引用族变量 ⇒ 拒（旧的「按语义手工构造结果」的偏离写法删除） | `config/capability-basis.json` 的 `laws[l.compress].signature`；`nt_term.rs::check_family_result` |
> > | ② `par` 缺效果合并策略 | **改台账**：`l.par.requires` 补 `effect_merge_policy`；检查器**如实列入未核验前置**（`TypeReport.notes`），不静默忽略 | `config/capability-basis.json` 的 `laws[l.par].requires` |
> > | ③ §4.5.3 的声明要求 vs §4.5.4 的语法无槽位 | **只记账**：在台账 `laws[].requires` 里记成**未核验前置**（`l.alt`/`l.adapt`/`l.compress` 三条已在台账里，本轮补齐 `l.par` 一条）；**⛔ 不改 §4.5.4 的项语法**（改它要改 ADR + 动基预算 + 改检查器，超出本轮边界 ⇒ 见 §4.5.4 新增的「语法没有承载槽位」说明） | 本 ADR §4.5.3（落点说明）+ §4.5.4（诚实缺口） |
> > | ④ 9 个 primitive 契约全是 `Any -> Any` | **只记账，不扩基**：ADR §4.5.5 要求新 primitive「≥2 个生产消费者」，而仓内仅有的两个生产 recipe 的 `term` 都是 `p.pure.kernel`（**没有用 `bind`/`guard`** ⇒ 新 primitive 的生产消费者数 = 0）⇒ **不满足准入条件 ⇒ 不新增**，在台账 `note` 写明「`bind`/`guard` 暂不可用（缺二元组 / 产出 Evidence 的 primitive）」 | `config/capability-basis.json` 的 `note` |
> >
> > - **熵影响**：`H_basis = |P| + |L| = 9 + 9 = 18`（**未变** ⇒ 棘轮 baseline 只需改 `note`，`h_basis`/`primitive_ids`/`law_ids` 原样）。
> >   ⚠️ 已知缺口（如实记账）：baseline 只钉**集合**（ids + h_basis），**不钉每条 law 的
> >   `signature`/`requires`** ⇒ 本轮改签名与 requires **不触发棘轮**（只能靠检查器与
> >   本 ADR 复核发现）；要变成可检判据需另加签名指纹（未做）。
> > - **检查器改动**（`crates/nt-core-capability-tree/src/nt_term.rs`，唯一改动文件）：
> >   ① 族参数的结果类型改由**基里声明的结果**给出（不再手工构造）⇒ 删掉原来的
> >      「偏离说明」；② 新增 `check_family_result`：结果必须是
> >      `(族元素的输入, 自由轴) -> 族元素的输出`（比的是 **alpha-改名后的变量身份**，
> >      不是合一后的类型 ⇒ 否则会把自相矛盾的签名放过）；
> >   ③ **闭集单一真源**：`LAW_CLOSURE` 改为 `(算子名, 元数)` 表并成为 `build_app`
> >      的**唯一分派依据**（原先 `LAW_CLOSURE` 与 `build_app` 的 `match` 各写一份 ⇒
> >      改一处忘另一处 ⇒ 闭集漂移且无人会红）；
> >   ④ 模块文档补**口径 ④**：`bind` 的第二操作数若是**基外名字** ⇒ 被当成不透明
> >      占位符 ⇒ **该处不产生类型错误** ⇒ 纪律 1 的「fail-closed」**不是无条件成立**
> >      （如实披露，不包装成无条件成立）；且该放宽现在**运行时可见**（进
> >      `TypeReport::notes`）；
> >   ⑤ `unenforced_requires` 的措辞补「台账只记了名字，没有可机械核验的声明」。
> > - **新增测试（5 个）**：`闭集与基里的law集合逐项一致`（含变异证据：基少一条 /
> >   多一条 / 换元都判红）、`par的效果合并策略前置必须如实列出`、
> >   `compress的结果必须由族参数决定`（含变异证据：旧签名必须被拒）、
> >   `台账里每条requires要么被核验要么被如实列出`、
> >   `bind的基外占位符必须如实披露`。
> > - **验证（2026-10-20 实测）**：`cargo test -p nt_core_capability_tree --lib`
> >   → **198 passed / 0 failed**（改前 193 ⇒ +5）；`python3
> >   plugins/scripts/ops/nt_basis_audit.py` → **PASS**（`H_basis=18 baseline=18`）；
> >   `python3 plugins/scripts/ops/nt_basis_audit.py --selftest` → **PASS: 23 dead
> >   fixtures red, 1 alive green**；`nt_lock_audit.py` → **可疑 0 处**。
> > - ⚠️ **格式债（如实记账，非本轮引入）**：`nt_term.rs` 在 **HEAD（`f719d6fde`）**
> >   就有 **48 处** `rustfmt --check` 违规（CI 的 `cargo fmt --all -- --check`
> >   job 因此**在我改之前就是红的**）⇒ 本轮**只把新增代码修到 fmt 干净**
> >   （改后仍是 **48 处** ⇒ **本轮未新增任何格式违规**）；那 48 处是上一窗的债，
> >   建议由主代理在收尾时统一跑一次 `cargo fmt`（不要由本窗顺手动 ⇒ 免得
> >   把无关文件的格式变更卷进本轮 diff）。
> > - **⛔ 诚实缺口（本轮未做）**：① §4.5.4 的项语法仍无策略/契约/收益槽位（只记账，
> >   未核验）；② `bind`/`guard` 仍无 primitive 可用（只记账，未扩基）；
> >   ③ baseline 仍不钉 law 的签名/requires（语义漂移不触发棘轮）；
> >   ④ `l.par` 的 `effect_merge_policy` 只记名、未核验（台账没给可机械核验的声明）；
> >   ⑤ 9 个 primitive 的契约仍是 `Any -> Any`（类型系统仍只能核结构）。
>
> **P1/P2 实施记录 VII（2026-10-20，并行轮 II）—— 非作者读复核 + 幻方落格证否**
>
> > **非作者读复核**（子代理 `review`，只读 + 沙箱变异）：18 条硬断言 **16 PASS**；
> > 复核方**额外实证 6 条缺陷**（1 High / 2 Medium / 2 Warning / 1 Info）。处置：
> >
> > - #1（High，写盘守卫只护「当前 `--registry` 指向的文件」⇒ 改指就能覆盖现场注册表）
> >   **已修**：禁止集加**与配置无关的现场固定路径**（从 CWD/可执行文件向上找含
> >   `.neotrix/` 的祖先目录），同样按「同一个文件」判；补回归测试（改指仍被拒 +
> >   现场文件大小不变）。
> > - #3（Medium，**墓碑没有落盘路径**：任何写命令都会把 `deleted_nodes`/`deleted_edges`
> >   静默抹掉）**已修**：写 overlay 时把旧 overlay 的墓碑原样带上（节点/边仍是全量快照）+
> >   回归测试。
> > - #2（Medium，**第三个 overlay 读点**仍用旧 loader ⇒ 墓碑在那条路径被无视，
> >   而该路径**会写回**注册表）**已修**（他窗在该文件的改动 settle 后补上）；
> >   改后仓内**再无生产调用点**用旧 loader。
> > - #4（Warning，门在交叉核对失败时仍打印「与门逐字一致」）**已修**（摘要行按 failures 措辞）。
> > - #5（Warning，`bind` 第二操作数在「名字不在基里」时被当成不透明占位符 ⇒ 永不产生
> >   类型错误，而模块文档把 fail-closed 写成无条件成立）⇒ **已如实披露**（实施记录 VI）。
> > - #6（Info，法则闭集在三处各写一份）**部分接受**：Rust 侧两份合并为一处；
> >   ⚠️ **Python 门那一份是有意的棘轮**（冻结 9 条、增删必红）⇒ **不改成「从 Rust 读」**
> >   ——那会**放松**棘轮（Rust 加一条 law，门就跟着放行）。
> >
> > **幻方落格：16 格逐格证否 ⇒ `derived` 仍 = 0**（但从「没人试过」变成「有据可查」）。
> > 四条根因（逐格可证）：
> > ① **端口族逐字无交集**（决定性）：运行期可产出端口只有 `flow.match.v1` /
> >   `field.match.v1` / `flow.field.match.v1`；16 格端口是 `perception.*`/`cognition.*`/
> >   `action.*`/`evolution.*` ⇒ 命中 **0/16**；
> > ② **契约形状不匹配**：16 格里只有 3 格是判定型，但真实后端契约**没有一个**是
> >   「纯谓词合取 → `{match:bool}`」；
> > ③ **纯度互斥**：11 格需 Read/Write/Call/Emit/Observe 或跨调用状态；
> > ④ **结构张力**：纯 recipe 的 `requires` 必须为空，而幻方**只有 `p_q` 的 requires 为空**
> >   （唯一根），而 p_q 的契约恰需 Write ⇒ 纯性与拓扑互斥。
> >
> > **门补强（把「假落格」变成结构性不可能）**：`nt_square_audit.py` 新增 derived 落格凭据对账
> > （真实存在的 CellManifest + 端口逐字相同 + 坐标一致 + 纯 + selftest 夹具非空）。
> > **变异证据**：伪造 derived 格 ⇒ 补强前门 PASS、**补强后 FAIL**（exit=1）。
>
> **开放问题（待 ADR 所有者裁决；本窗不擅自决定）**
>
> 1. **格端口 ↔ recipe 端口的投影规则**（ADR §4.1/§6.1 需增补）：
>    recipe 的 `provides` 到底是「格端口」还是「实例端口」？若两者同一套命名，
>    §6.1 的示例（`nt_hook_rules`, K-G, `provides: [hook.eval.v1]`）需改成
>    `cognition.policy.v1`；若是两套，需给出**投影规则**。
>    ⇒ **这是 16 格无一可落格的根因**（端口族零交集）。
> 2. **P-G 契约收窄**（落第一格的前置）：把 P-G 从「内容级安全（注入/凭据/jailbreak）」
>    收窄为「声明式准入策略（policy-as-data）」，并允许幻方格 **hybrid**
>    （derived + 保留 legacy 可执行项 + `coverage` 字段）⇒ 需 ADR §4.1/§4.2 修订 +
>    幻方 schema v2。⚠️ 不收窄就落格 ⇒「derived ⇒ 不得保留 legacy executable」
>    会把内容安全**从台账上抹掉** = **谎报覆盖度**。
> 3. **格级 `requires` vs recipe 级 `requires`**：格级是**计划**（拓扑），
>    recipe 级是**实际接线**（纯 recipe 必须为空）⇒ 二者语义需在 ADR 里写清。
>
> **P1/P2 实施记录 VIII（2026-10-20，并行轮 III）—— 合成器 + 自动回滚**
>
> - **合成器（ADR §4.5.4 的 `synthesize`）** —— 新模块
>   `crates/nt-core-capability-tree/src/nt_synth.rs`（2,576 行）：
>   需求 = 一个函数签名；**反向代入**（把 law 的结果签名与需求合一 ⇒ 得到代换 ⇒
>   代换回参数侧 ⇒ 每条参数变成子需求 ⇒ 递归合成，变量沿组合共享、冲突即丢弃）；
>   **类型不合的候选直接丢弃**（绝不「检查失败就当通过」），收口时每个候选项
>   **再过核内 `typecheck_term`** ⇒ 核内是唯一权威。
>   - **成本**（ADR 原文三项）：`description_length`（核内口径）+ `latency`
>     （台账 `cost.latency_ms`）+ `risk`（效果种类权重：pure 0 → write 4，按种类去重）；
>     台账数字**不在 Rust 里硬编码**（`CostLedger` 单独投影 + 一道门防漂移）。
>   - **最优解**排序 `(总成本, 描述长度, 项文本)` ⇒ 成本相同时取**更短**的
>     （ADR：优先短项，防「能跑但臃肿」）。
>   - **Hole 报告**：7 类缺口 + 已考察清单（带 scope）+ 边界 + 结论；
>     **区分「不可达」与「预算不足」**（深度用经验判据：加一层再搜一遍）；
>     ⛔ 全程**不含「建议加一个模块」**。
>   - **生产接线**：`neotrix-capability synthesize --goal 'A -> B' [--budget] [--max-depth]`
>     ⇒ 找到退出 0 / **Hole 退出 1**（fail-closed）/ 运行期错误另计（≠ Hole）。
>   - **诚实缺口**：`trust` 未参与决策（ADR 未定义语义 ⇒ 只记账）；`bind`/`guard`
>     合不出来（报缺口，不假装）；`compress` 只做类型级拼装（无收益证明）；
>     类型族多态未实现；**无分支限界**（撞展开上限时不再保证最优）；深度判据是
>     经验判据**不是证明**（报告里已如实写明）。
> - **自动回滚（ADR §6.3「回归指标越线自动 `replace(old)`」）** ——
>   此前只落了**手动**回滚（旧版本留着，但没有任何东西会在新版本变坏时自动换回）。
>   - 判据 = 执行器**自述健康**（`CapabilityExecutor::health()`，脊柱级健康真源）——
>     不新造指标体系（另起失败率/延迟要新增采集面且无可测阈值）。
>   - 边界：只针对**本次换上**的 id · 换回的是**上一版** · **不递归** · 健康则不动
>     （旧版仍在栈顶 ⇒ 手动回滚仍可用）。
>   - **顺序不变量**「旧版本先入栈、再体检」由**枢纽**一处保证（入栈从调用方上移）。
>   - 宿主：`/reload` 响应新增 `auto_rolled_back` + `auto_rollback_details`（如实；
>     **不参与 `ok`** —— reload 成功 ≠ 能力健康）。
>   - ⚠️ **有意偏离**（已论证）：自动回滚后**不**把换回的那版压回栈顶 —— 回滚栈的
>     不变量是「栈里的版本都比当前活着的版本老」；压回会让手动回滚变成幂等无操作
>     （永远回不到更老的版本），且「不递归」会**结构上不可证伪**。
>   - **已知缺口**：体检只发生在**换上那一刻**（「延迟后才坏」不会被自动换回）；
>     自报健康 = 执行器自己说的（第三方执行器可谎报）；并发 reload 会互相干扰
>     （回滚栈是进程级全局，本轮未加串行化）。
>
> **本轮（并行三轮）净结果**
>
> | 维度 | 变化 |
> |---|---|
> | `H_basis` | **18 → 18**（未扩基：ADR §4.5.5 的「≥2 生产消费者」不满足） |
> | `H_cache` | 2 recipe / 128（配额**运行期强制**了，不再只是台账） |
> | 幻方 `derived` | **0 → 0**（但从「没人试过」变成「**逐格证否**」，且门被补强成假落格结构性不可能） |
> | 能力树 crate 的测试 | 133 → **220 passed**（干净检出复算） |
> | 晶体宿主 bin 的测试 | 5 → **12 passed**（干净检出复算） |
> | 门 | basis / square / registry / kernel-surface 全 PASS；`--selftest` 23 + 26 死夹具全红、1 + 2 活夹具全绿 |
>
>
> **P0 实施记录 IV（2026-10-20，接续窗）—— 非作者读实证的缺陷与修复**
>
> > 非作者读（复核方：子代理 `review`，基线 `bd147f86c`）对交接件的 4+1 条硬断言
> > **全部 PASS**（提交归属 / 干净检出下 140 与 7 测 / 变异探针零残留 / HTTP 端点行号 /
> > `MAX_VERSIONS_PER_ID=8`），但**额外实证出一条真缺陷** —— 本记录即其修复。
>
> - **缺陷（Severity::Error）**：`nt_rollback::forget` **生产路径零调用**
>   ⇒ ① 已从清单删除的能力，其旧版本仍留在回滚栈；② 运维一次
>   `POST /v1/capabilities/rollback`（`all`）⇒ `Spine::replace` 是**无条件 insert**
>   ⇒ 该能力被**重新登记** ⇒ **复活**；③ `/invoke` 准入是「脊柱已登记即允许」
>   ⇒ **复活即可被调用**。④ 回滚栈 id 表**无上界且从不清理** ⇒ 长跑进程内存无界
>   （此前交接件「内存有界」是**过度断言**：只有「每 id 8 版」这一层有界）。
> - **修复（三处）**：
>   1. `nt_crystal_serve.rs::reload_manifest_plugins`：对 `outcome.removed` 里的每个 id
>      调 `nt_rollback::forget(id)` ⇒ **摘除即回收**（上报数与内存同时有界）；
>   2. `nt_rollback::rollback`：**回滚前先问脊柱** —— id 已不在脊柱 ⇒
>      `forget(id)` + 如实 `Ok(false)` ⇒ **绝不复活**（纵深防御，覆盖修复前已入栈的 id）；
>   3. 文档纠偏：`nt_hub.rs` 与 `nt_crystal_serve.rs` 里「**清单写坏不会打趴整层**」
>      那句注释**与自家测试相反**（坏清单那条**本身会被摘**，只是**同层其他能力不受牵连**）
>      ⇒ 已改成与行为一致的措辞，并指向本 ADR 的诚实缺口。
> - **回归覆盖**：`nt_rollback::tests::已摘除的能力不被回滚复活`（crate 级）+
>   `nt_crystal_serve::tests::删除能力后回滚不得复活`（宿主级）。
> - **真机 e2e（修复后）**：删 manifest → `/reload`（`removed:1, rollback_ready:0`）
>   → `/invoke` 报「能力未上架」→ `/rollback {"all":true}`（`rolled_back:[]`）
>   → **仍不可调用**（修复前此处会复活并可调用）。

### P1：声明层（1 周）

- 定义 `CellManifest` schema（含 `kind/term/basis_refs/cache`）+ `DataCell` 通用执行器（闭集动词：filter/score/state/template）。
- 迁移 10–15 个 `<150 行` 薄插件（`nt_hook_rules`、`nt_policy_sequence`、`nt_threshold_calibrate`、`nt_flow_filter`、`nt_coverage_matrix`、`nt_playbook`、`nt_session_map`、`nt_reading_overlay`、`nt_dashboard_cards`、`nt_identity_set`、`nt_payload_taxonomy`、`nt_bof_surface`、`nt_suite_select`、`nt_cost_estimate`、`nt_op_state`）；**能写成 recipe 的，不新增模块**。
- 加 `check-cell-manifest` / `check-registry-closure` 两道门。

### P2：幻方 + 有限基（2 周）

- 实现 `P/L` 项 schema、类型检查器、有界合成器、recipe 缓存。
- 4×4 落格 + resolver + hole report；16 格由基生成，`Hole` = 预算内无项的类型族。
- conductor 策略外置为数据；dashboard 显示 16 格分数、`H_basis`、`H_cache`、`Hole` 列表。
- 加 `check-basis`（P/L 台账、闭集、只减不增）/ `check-square-closure` / `check-entropy`。

### P3：沉积（2 周）

- 吸收流水线先 `derive`，再 `propose`；提案产物是 `term`/recipe，不是模块。
- `compress` 周期运行；能归并的归并，降低 `H_basis` 或 `H_cache`。
- `H_basis` delta 与 `hot_landing_ratio` 进 CI 报告（先 advisory，后棘轮）。

### P4：沙箱（可选）

- WASM component（WIT）作为 T3 执行层；只在「不可信第三方代码」成为真实需求时启用。
- 宿主集成一次，之后新增 WASM cell 零 Rust 编译。

---

## 11. 外部依据（只取判据，不抄实现）

| 依据 | 结论 | 对本 ADR 的影响 |
|---|---|---|
| Rust 无稳定 ABI；dylib 热载要求同一编译器 + C ABI；`libloading` 需 `unsafe` | dylib 热插拔与 `#![forbid(unsafe_code)]` 冲突 | **排除**动态库方案；热代码走进程/WASM |
| Wasmtime 49.0.3（2026-10-14）；Component Model 已可用（WASI 版本状态以官方为准） | 强隔离、类型化 WIT、可组合 | T3 沙箱的默认候选；不在 P0–P2 引入 |
| Agent Skills 规范（agentskills.io；2025 年末开放），progressive disclosure；skill 是过程知识，MCP 是连接 | 技能层是**知识吸收**的天然落点 | 幻方第 1 阶；`skill_loader` 已有 mtime 热失效 |
| arXiv 2602.12430（2026）综述：26.1% 社区 skill 含漏洞 | 热层默认不可信 | T2/T3 不自动提升；必须 sandbox + receipt |
| 本仓 `ADR-RUST-PYTHON-SEAM`：Rust 核 / Python stdlib 能力脚本 / Shell 30 行门 | 能力脚本层已确权 | 第 4 阶走 Python，不新增运行时 |

> ⚠️ 外部数字是**引用**，不是本仓实测；引用只用于设计判据，不写进门的断言。

---

## 12. 风险与非目标

### 风险

1. **热层安全**：脚本拥有用户权限；必须 allowlist + cwd jail + env 清洗 + timeout + 输出截断（`nt_tool_runner` 已有），T2/T3 不自动提升。
2. **数据漂移**：`capability_overrides.json` 目前是第二份全量；P0 必须收敛，否则「合并后是什么」不可预测。
3. **幻方过度抽象**：不是所有模块都适合做 cell；内核、重引擎、长驻服务留在 K2/K3，不强行入格。
4. **「不编译」被误读**：内核改动仍要编译；本 ADR 只保证**能力迭代**不触发内核编译。
5. **热更新掩盖编译错**：`recipe` 有 term 类型检查，但数据/脚本本身没有 Rust 类型检查；必须用 JSON Schema + selftest + contract test 补回，且失败必须可见。
6. **多窗口共享工作树**：P0 改的是 `nt_plugin.rs`、`nt_crystal_serve.rs`、`market.rs` 等热点文件；开工前必须 `git diff` 确认无他窗 WIP，提交用 `--only` 并 `git log -S` 自查归属。
7. **基扩张**：每个 primitive 都像小能力，容易悄悄膨胀；必须用 `H_basis` 棘轮 + ADR + 压缩收益挡住。主项不降，就不算迭代成功。

### 非目标

- ⛔ 不是把 NeoTrix 改成微服务；热路径仍在进程内。
- ⛔ 不是删除 L0–L6；分层仍是编译期依赖的裁决面。
- ⛔ 不是让所有能力都变 Python；重引擎仍可 Rust，只是**独立 crate/进程**。
- ⛔ 不是立刻拆 `neotrix-core`；先修五个断点、再谈 crate 边界。
- ⛔ 不是引入新语言/新运行时；Python/CLI/WASM 都在既有 ADR 或明确的可选层内。

---

## 13. 裁决请求（四条）

1. **是否接受「双平面」**：L0–L6 只做编译期内核；运行时能力全部走幻方 + 绑定层？
2. **是否接受「有限基原则」**：能力基 `(P, L)` 有限；派生能力是项/recipe，不进注册表；`H_basis = |P| + |L|` 只减不增；新增 primitive/law 须 ADR + 证据 + 复用/压缩收益？
3. **是否批准 P0 五个断点的有界 Rust 改动**（trait 注册便利层、serve 单一登记、`/invoke` 准入、Hub 接线、market JSON 化）？
4. **是否接受熵棘轮**：`H_basis(t+1) ≤ H_basis(t)`，内核公开符号只减不增，新增 Rust 能力必须附 §5.1 五问？

> 四条都接受 ⇒ 进入 P0；任一条不接受 ⇒ 本 ADR 保持「提议」，不改共享 `.rs`。

---

## 14. 一句话总结

> **NeoTrix 的最优基座不是「更快的 Rust 构建」，也不是「更多的能力」，而是「用有限基生成能力」。**
> 内核 = 8 类世界接口 + 9 条生成法则 + 16 格契约骨架 + 类型检查器/求值器；
> 具体能力 = 基上的项，按需合成、缓存、压缩、淘汰；
> 吸收 = 先推导，再压缩，最后才提案；只有不可推导且满足五问的才进基。
> **能力表达式可以无限，生成基必须有限；熵的上界不是能力数，而是 |P| + |L|。**
