# NTH 架构 — NeoTrix Harness Architecture

> **定位**: neobot 框架的自有架构体系。吸收 DSH 的**语义判据**（契约声明 / 缺口显式化 / 权威标注 / 动词纪律），但**不照搬其结构形状**（四层目录 / defineService / genapi / RESTful）——那些形状是由 DSH 的约束（多仓 monorepo + 前后端分离 + HTTP 插件 API）塑成的，neobot 的约束不同（单 crate + 子进程通道 + 本地优先）。
>
> **命名**: NTH = **N**eo**T**rix **H**arness。与 DSH（DeepSeek Harness）对位，但是自有体系。

---

## §1 设计公理（五条，不可协商）

### NTH-A1 契约先于接线 (Contract Before Wiring)

> **导出 ≠ 调用** — 这是本仓踩过 4 次的坑（CapabilityRegistry / SearchResult / decision engines / JEV）。

任何能力（工具 / 插件 / MCP server / 通道 / surface）在被接线之前，必须先声明它的**契约**：
- **入参 schema**（JSON Schema 或等价物）
- **出参边界**（结果在哪一级权威上取得）
- **失败语义**（超时 / 崩溃 / 部分成功时的行为）

未声明契约的能力**可以加载**（不阻断），但必须被审计为 **gap**，而不是被静默接受。

**判据**: `nt_contract_registry::audit_all()` 在启动期产出 gap 报告，gap 数量是可观测指标。

### NTH-A2 单一派遣脊柱 (Single Dispatch Spine)

> 所有能力调用必须流经**一个**派遣点，不允许旁路。

当前 `nt_agent::execute_tool` 里的 `TOOL_ROUTES: OnceLock<HashMap<&'static str, ToolExecFn>>` 是事实上的派遣脊柱，但它：
- 是 `static` 而非运行时可审计的
- 插件 fallback 是旁路（`nt_plugins::lookup` 在路由 miss 后才检查）
- 没有统一的 before/after 钩子（policy / audit / secret_scan / changes 各自散落）

**NTH 要求**: 派遣脊柱必须是**一个可审计的注册表**，所有能力（builtin / plugin / MCP / channel command）在同一张表上，派遣路径唯一。

### NTH-A3 权威传播 (Authority Propagated)

> 每个结果必须携带它的**取得边界**，且这个边界在传播链上不可丢失。

rea 的 `EvidenceAuthority` 格（`Unknown < ShippedArtifact < ControlledReplay < ExternalService`）已经注入 `evidence_ledger`。NTH 要求这个格**贯穿到工具派遣层**：
- 每个工具执行结果携带 `EvidenceAuthority`
- 上层消费者（agent loop / governance / evidence audit）能看到「这个结果是在哪一级边界上取得的」
- `Unknown` 边界的结果**不得**被当作已验证事实使用

### NTH-A4 缺口显式化 (Gap-Visible Assembly)

> 缺覆盖 = unknown ≠ absence。空列表不是「全部齐备」，是「不知道」。

这是 rea 的核心纪律，已落地在 `evidence_ledger` 的 `CompletionSummary`（`complete = total > 0 && verified == total`）。NTH 要求同样的纪律贯穿装配层：
- `nt_surface::AssembledSurfaces` 已有 `contract_warnings`（≠ `rejections`）
- 但 `plugin_surfaces` 硬编码为 0（诚实标注，但也是缺口）
- **NTH 要求**: 装配审计必须覆盖所有能力类型，不只插件

### NTH-A5 有界一切 (Bounded Everything)

> 每个资源有上限，每个循环有出口，每次分配有预算。

已有: lease 600s / renew max 32 / read cap / output cap / visit cap / MEMORY 8KiB / retention sweep。
NTH 补充: 派遣脊柱的注册表大小有上限；契约审计的 gap 报告有条目上限；evidence ledger 的 claim 数有上限。

---

## §2 结构模式（四层，与 DSH 对位但不同）

### 2.1 NTH 分层（neobot 内部，非 neotrix-core 的 L0-L6）

```
┌─────────────────────────────────────────────────────┐
│  NTH-L4  HOST        nt_surface / nt_sidebar /      │
│                       nt_panel / nt_side_chat       │
│  职责: 装配 + 表面注册 + 宿主绑定                       │
├─────────────────────────────────────────────────────┤
│  NTH-L3  CONDUIT     nt_channel_dispatch /          │
│                       nt_channel_serve /            │
│                       nt_channel_cmd /              │
│                       nt_gateway                    │
│  职责: 入站/出站/重投递管线 + 协议适配                   │
├─────────────────────────────────────────────────────┤
│  NTH-L2  SPINE       nt_dispatch_spine (新) /       │
│                       nt_contract_registry (新) /    │
│                       nt_policy / nt_audit          │
│  职责: 单一派遣脊柱 + 契约审计 + 策略门 + 审计          │
├─────────────────────────────────────────────────────┤
│  NTH-L1  CAPABILITY  nt_plugins / nt_mcp_bridge /   │
│                       nt_web / nt_computer /        │
│                       nt_vision / nt_pdf_ground /   │
│                       nt_qwen_mm / nt_skills        │
│  职责: 具体能力实现（builtin / plugin / MCP）          │
├─────────────────────────────────────────────────────┤
│  NTH-L0  SUBSTRATE   nt_store / nt_types /          │
│                       nt_error / nt_config /        │
│                       nt_determinism / nt_cancel    │
│  职责: 持久化 + 类型 + 错误 + 配置 + 确定性 + 取消      │
└─────────────────────────────────────────────────────┘
```

**与 DSH 四层的对位**:

| DSH | NTH | 差异原因 |
|---|---|---|
| `apply.ts` (装配) | NTH-L4 HOST | DSH 是 TS monorepo；NTH 是 Rust 单 crate |
| `routes/` + `tools/` + `events/` + `prompts/` | NTH-L3 CONDUIT + NTH-L1 CAPABILITY | DSH 把入站/工具/事件/提示词分四目录；NTH 合并为「管道」和「能力」两层（零无用中间层） |
| `service/` (defineService) | NTH-L2 SPINE | DSH 用动词白名单约束 service；NTH 用**单一派遣脊柱**约束所有能力调用（Rust trait 无法静态枚举成员，动词白名单不可判定） |
| `storage/` + `utils/` | NTH-L0 SUBSTRATE | DSH 分 storage 和 utils；NTH 合并为 substrate（本地优先 SQLite + 纯函数） |

### 2.2 单一派遣脊柱 (`nt_dispatch_spine`)

**当前问题**: `nt_agent::execute_tool` 里的 `TOOL_ROUTES` 是 static HashMap，插件 fallback 是旁路，policy/audit/secret_scan/changes 散落在调用点。

**NTH 方案**:

```rust
// nt_dispatch_spine.rs — 单一派遣脊柱

/// 能力种类 (closed enum, NTH-A4)
pub enum CapabilityKind {
    Builtin,      // 内置工具 (bash/read/write/...)
    Plugin,       // 子进程插件
    Mcp,          // MCP server
    ChannelCmd,   // 通道斜杠命令
}

/// 能力契约 (NTH-A1)
pub struct CapabilityContract {
    pub name: String,
    pub kind: CapabilityKind,
    pub input_schema: Option<serde_json::Value>,   // None = 未声明 (gap)
    pub authority: ProcessAuthority,                // Undeclared = gap
    pub description: Option<String>,
    pub schema_version: u32,
}

/// 派遣请求
pub struct DispatchRequest {
    pub call: ToolCall,
    pub context: DispatchContext,
}

/// 派遣结果 (携带权威边界, NTH-A3)
pub struct DispatchOutcome {
    pub result: ToolOutcome,
    pub authority: EvidenceAuthority,   // 结果在哪一级边界上取得
    pub contract_gap: Option<String>,   // 契约缺口 (如果有)
}

/// 派遣脊柱 — 所有能力调用的唯一入口
pub struct DispatchSpine {
    registry: CapabilityContract,           // 契约注册表
    routes: HashMap<String, DispatchFn>,    // 派遣路由
    before_hooks: Vec<BeforeHook>,          // policy / audit / secret_scan
    after_hooks: Vec<AfterHook>,            // changes / canary / cost
}

impl DispatchSpine {
    /// 唯一派遣入口
    pub fn dispatch(&self, req: DispatchRequest) -> Result<DispatchOutcome, NtBotError> {
        // ① 契约检查: 未注册 ⇒ default-deny
        // ② before hooks: policy → audit (write-first) → secret_scan
        // ③ 执行: builtin → plugin → MCP (同一张表, 非旁路)
        // ④ after hooks: changes → canary → cost
        // ⑤ 返回: 结果 + 权威边界 + 契约缺口
    }
}
```

**关键设计决策**:
1. **closed enum `CapabilityKind`** — 不用 free string（NTH-A4: 开放字符串 = 静默漏洞）
2. **`DispatchOutcome` 携带 `EvidenceAuthority`** — 权威边界在派遣层就绑定，不丢失（NTH-A3）
3. **before/after hooks 是 Vec 而非散落代码** — 可审计、可测试、可替换
4. **插件不是旁路，是同一张表** — `routes` 注册时就包含 builtin + plugin + MCP

### 2.3 契约注册表 (`nt_contract_registry`)

**当前问题**: 契约审计散落在 `nt_plugins::PluginContract::audit`（只覆盖插件），`nt_mcp_bridge` 的 `input_schema = None` 是诚实 gap 但没有统一上报点。

**NTH 方案**:

```rust
// nt_contract_registry.rs — 统一契约注册表

/// 全局契约注册表
pub struct ContractRegistry {
    contracts: Vec<CapabilityContract>,
    gaps: Vec<ContractGap>,
}

impl ContractRegistry {
    /// 注册一个能力契约
    pub fn register(&mut self, contract: CapabilityContract);

    /// 审计全部契约 (NTH-A1: 启动期产出 gap 报告)
    pub fn audit_all(&self) -> AuditReport;

    /// 查询某个能力的契约
    pub fn lookup(&self, name: &str) -> Option<&CapabilityContract>;

    /// gap 数量 (可观测指标)
    pub fn gap_count(&self) -> usize;
}

/// 审计报告
pub struct AuditReport {
    pub total: usize,
    pub complete: usize,
    pub gaps: Vec<ContractGapSummary>,
    pub complete_flag: bool,   // fail-closed: total > 0 && complete == total
}
```

**与现有代码的关系**:
- `nt_plugins::PluginContract::audit` 保留，但结果**上报到** `nt_contract_registry`
- `nt_mcp_bridge::manifest_for_server` 的 `input_schema = None` 变成 registry 里的一个 gap
- `nt_surface::assemble_with_plugins` 的 `contract_warnings` 从 registry 读取，不再直接调 `nt_plugins::audit_registered`

### 2.4 装配审计 (`nt_assembly_audit`)

**当前问题**: `nt_surface::assemble_with_plugins` 只审计插件契约，不审计其他能力类型。`plugin_surfaces` 硬编码为 0。

**NTH 方案**:

```rust
// nt_assembly_audit.rs — 装配审计

/// 装配审计报告
pub struct AssemblyAudit {
    pub surfaces: SurfaceAudit,       // surface 装配
    pub contracts: AuditReport,       // 契约审计
    pub capabilities: CapabilityAudit, // 能力接线审计
    pub channels: ChannelAudit,       // 通道装配
}

impl AssemblyAudit {
    /// 启动期装配审计 (NTH-A4: 缺口显式化)
    pub fn run(data_dir: &Path) -> Self {
        AssemblyAudit {
            surfaces: audit_surfaces(data_dir),
            contracts: audit_contracts(data_dir),
            capabilities: audit_capability_wiring(),   // 关键: 检测「注册但未接线」
            channels: audit_channels(data_dir),
        }
    }

    /// 是否全部齐备 (fail-closed)
    pub fn is_complete(&self) -> bool {
        self.surfaces.complete
            && self.contracts.complete_flag
            && self.capabilities.unwired == 0
            && self.channels.complete
    }
}

/// 能力接线审计 — 检测「注册但未调用」
pub struct CapabilityAudit {
    pub registered: usize,
    pub wired: usize,
    pub unwired: Vec<String>,   // 注册了但零生产调用点的能力
}
```

**与现有代码的关系**:
- `nt_capability_canary` 的 `registered_never_invoked` 是 `CapabilityAudit` 的子集
- `nt_surface::AssembledSurfaces::contract_warnings` 被 `AssemblyAudit` 取代（但保留字段兼容）
- 启动期调用 `AssemblyAudit::run()`，结果写入日志 + 可选写入 store

---

## §3 实施方案（四阶段，每阶段可独立提交）

### Phase 1: 契约注册表 (NTH-A1)

**目标**: 统一契约声明，让 gap 可观测。

**改动文件**:
| 文件 | 改动 | 风险 |
|---|---|---|
| `nt_contract_registry.rs` (新) | `CapabilityContract` / `ContractRegistry` / `AuditReport` | 低 (纯新增) |
| `nt_plugins.rs` | `PluginContract::audit` 结果上报到 registry | 低 (加一个调用点) |
| `nt_mcp_bridge.rs` | `manifest_for_server` 注册到 registry | 低 (加一个调用点) |
| `nt_surface.rs` | `contract_warnings` 从 registry 读取 | 低 (改数据源) |

**验证**:
- `cargo test -p neotrix-neobot --lib` 全绿
- `nt_contract_registry` 新增单测: gap 计数 / fail-closed complete / lookup
- 变异测试: 把 `is_complete()` 改成恒真 ⇒ 测试须红

**预计工作量**: 2-3 小时

### Phase 2: 单一派遣脊柱 (NTH-A2)

**目标**: 把 `TOOL_ROUTES` + 插件旁路合并为可审计的 `DispatchSpine`。

**改动文件**:
| 文件 | 改动 | 风险 |
|---|---|---|
| `nt_dispatch_spine.rs` (新) | `DispatchSpine` / `DispatchRequest` / `DispatchOutcome` | 中 (核心路径) |
| `nt_agent.rs` | `execute_tool` 改为调用 `spine.dispatch()` | **高** (所有工具调用路径) |
| `nt_types.rs` | `ToolOutcome` 加 `authority` 字段 (可选, `#[serde(default)]`) | 低 |

**关键决策**:
1. **渐进迁移**: 先让 `DispatchSpine` 包装现有 `TOOL_ROUTES`，不改变执行语义
2. **权威标注**: 分批给 builtin 工具标注 `EvidenceAuthority`（bash = `ControlledReplay`, web_fetch = `ExternalService`, read_file = `ShippedArtifact`）
3. **hooks 收敛**: 先把 `nt_policy::evaluate_policy` + `nt_audit` 收敛为 before hooks，不改变行为

**验证**:
- `cargo test -p neotrix-neobot --lib` 全绿
- `nt_dispatch_spine` 新增单测: 契约检查 / before-hook 顺序 / 权威传播
- 变异测试: 去掉 policy hook ⇒ 测试须红

**预计工作量**: 4-6 小时（核心路径，需要仔细）

### Phase 3: 装配审计 (NTH-A4)

**目标**: 启动期装配审计覆盖所有能力类型，不只插件。

**改动文件**:
| 文件 | 改动 | 风险 |
|---|---|---|
| `nt_assembly_audit.rs` (新) | `AssemblyAudit` / `CapabilityAudit` / `ChannelAudit` | 低 (纯新增) |
| `nt_surface.rs` | `assemble_with_plugins` 调用 `AssemblyAudit::run()` | 低 (加一个调用点) |
| `nt_capability_registry.rs` | 暴露 `registered_never_invoked` 给 audit | 低 (加一个 pub fn) |

**验证**:
- `cargo test -p neotrix-neobot --lib` 全绿
- `nt_assembly_audit` 新增单测: 能力接线审计 / fail-closed complete
- 变异测试: 把 `unwired` 计数改成 0 ⇒ 测试须红

**预计工作量**: 2-3 小时

### Phase 4: 权威传播 (NTH-A3)

**目标**: `EvidenceAuthority` 贯穿到工具派遣层，上层消费者能看到结果边界。

**改动文件**:
| 文件 | 改动 | 风险 |
|---|---|---|
| `nt_dispatch_spine.rs` | `DispatchOutcome` 携带 `authority` | 低 (Phase 2 已预留) |
| `nt_agent.rs` | agent loop 读取 `outcome.authority`，写入 evidence ledger | 中 (改 agent loop) |
| `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs` | 工具结果自动登记为 evidence，携带 authority | 中 (改核心模块) |

**验证**:
- `cargo test -p neotrix-neobot --lib` 全绿
- `cargo test -p neotrix --lib` 全绿 (evidence_ledger 测试)
- `nt_dispatch_spine` 新增单测: 权威传播 / Unknown 边界不得闭合声明

**预计工作量**: 3-4 小时

---

## §3.5 实施状态与勘误（2026-10-12 实测）

四阶段全部落地。以下勘误是**动手时才暴露的前提错误**，照原文做会撞结构墙或改错文件。

### 勘误（设计原文 vs 实际落地）

| # | 设计原文 | 实测事实 | 落地修正 |
|---|---|---|---|
| E1 | Phase 4: `nt_agent.rs` **直接写** `evidence_ledger`；改 `neotrix-core/.../evidence_ledger` | 依赖方向是 **core → neobot**（`neotrix-core/Cargo.toml:88`），neobot 反向调 core = 循环依赖，结构上不可能 | **pull 模型**: neobot `nt_tool_evidence` 有界缓冲（`CAPACITY=256`，drain 语义）← core `build_session_end_ledger` 会话结束时 `take_recent()` 拉取登记 |
| E2 | Phase 2 表: `nt_types.rs` 的 `ToolOutcome` 加 `authority` 字段 | `ToolOutcome` 不在 `nt_types`，是 **`nt_agent.rs` 私有结构** | 字段加在 `nt_agent::ToolOutcome`；跨层权威由 `DispatchOutcome<T>` 泛型承载（spine 标注 → execute_tool 回填）。`nt_types.rs` 零改动 |
| E3 | Phase 3 表: `assemble_with_plugins` 调用 `AssemblyAudit::run()` | 循环依赖（`run` 内部就调 `assemble_with_plugins`） | 生产接线点改在 **`bin/neobot.rs::cmd_run`**（`open_store` 之后；已有 `init_and_audit` 先例同律打日志、不杀 run） |
| E4 | Phase 2 关键决策 3: policy/audit 收敛为脊柱 before hooks | `nt_agent` loop 里 `gate() → 审计行 → 执行` **本就是单点顺序**，收敛不减任何缺口 | **不做**（见 §5 追加行），改记刻意空白 |

### 阶段状态

| 阶段 | 状态 | 测试（新增） | 生产接线 |
|---|---|---|---|
| Phase 1 契约注册表 | ✅ | `nt_contract_registry` 14（含变异 2） | `nt_plugins::register_one/init`、`nt_mcp_bridge`、`nt_surface::contract_warnings` |
| Phase 2 派遣脊柱 | ✅ | `nt_dispatch_spine` 10（含变异 2）+ `nt_agent` 权威证据 2 | `nt_agent::execute_tool` 全量走 `DispatchSpine::dispatch` |
| Phase 3 装配审计 | ✅（含 E3 修正 + ChannelAudit 补齐） | `nt_assembly_audit` 11（含变异 3） | `bin/neobot.rs::cmd_run` 四维缺口启动期报告 |
| Phase 4 权威传播 | ✅（含 E1 pull 模型） | `nt_tool_evidence` 7（含变异 2）+ core `test_tool_evidence_pulled_and_graded` 1 | loop `record_tool_evidence`（Ok/Err 双臂）→ core `build_session_end_ledger` 拉取 |

### 语义决策（读代码前先读这段）

- **ChannelAudit 的刻意非对称**: 渠道零配置 = 健康（可选能力）；契约零注册 = 缺口（必须申报）。两者判据不同不是漏洞，写在 `nt_assembly_audit` 模块头。
- **`ChannelRow.enabled` 首个生产读点**: 此前是 `nt-unwired-spec`（声明无读者），`ChannelAudit` 把它变成「启用却接不上」的可观测缺口 —— 规格从 B 类（功能没做）部分转入已接线。
- **drain 语义**: `take_recent()` 取走即清空。多个会话钩子只有一个拿到证据 —— 重复登记 = 虚增证据量 = 虚增闭合度，比丢失更糟。
- **权威格映射唯一收窄**: `ProcessAuthority::Undeclared → (EvidenceAuthority::Unknown, EvidenceConfidence::Inferred)` —— 边界未知的记录不得自称 Observed，且 `Unknown` 不被任何 `ProofAuthority::accepts_evidence` 接受 ⇒ 结构上无法闭合声明。

### 门记录（2026-10-12 08:0x，主工作树快照）

- `cargo test -p neotrix-neobot --lib`: **773 passed / 0 failed** / 1 ignored
- `cargo test -p neotrix --lib`: **13267 passed / 0 failed** / 38 ignored
- `nt_lock_audit.py`: core 路径 + `crates/neotrix-neobot/src` 路径均 **0 可疑**（真退出码 0，未接管道）
- `check-layer-deps.sh --strict`: **PASS**（`violation sites: 0`；line 231 有既有 bash 整数告警，与本次改动无关）
- `cargo check --all-targets -p neotrix` 与 `-p neotrix-neobot`: 无 error
- ⚠️ 本窗口期间**他窗在并行编辑** `neotrix-core/.../rsi_exam.rs`（08:01 mtime 实测）⇒ 上述数字是**主工作树快照**，按 R-DISK 纪律，权威数值只信干净检出。

---

## §4 与 DSH 的差异总结

| 维度 | DSH | NTH | 原因 |
|---|---|---|---|
| **语言** | TypeScript | Rust | 本仓约束 |
| **结构** | 四层目录 (apply/routes/tools/service/storage) | 四层职责 (HOST/CONDUIT/SPINE/CAPABILITY/SUBSTRATE) | DSH 的目录形状由 monorepo + HTTP 塑成；NTH 由单 crate + 子进程塑成 |
| **服务约束** | defineService 动词白名单 | 单一派遣脊柱 | Rust trait 无法静态枚举成员，动词白名单不可判定 |
| **API** | RESTful + genapi | 无 HTTP 插件面 (子进程 stdin/stdout) | neobot 插件通道不是 HTTP |
| **契约** | tools/ 单文件 (声明+Schema+execute) | nt_contract_registry 统一注册表 | neobot 有 builtin + plugin + MCP 三种能力，需要统一审计 |
| **权威** | 无显式建模 | EvidenceAuthority 贯穿派遣层 | 吸收 rea 的权威格，本地优先场景需要知道「结果在哪取得」 |
| **装配** | apply.ts 手工组装 | nt_assembly_audit 启动期审计 | 「能力存在但未接线」是本仓 10+ 次踩的坑，需要门 |

---

## §5 不做的事（刻意空白，非遗漏）

| DSH 项 | 不做的原因 |
|---|---|
| 四层目录结构 | neobot 是单 crate，强行分层会制造空层（违反 DSH 自己的「零无用中间层」） |
| defineService 动词白名单 | Rust trait 无法静态枚举成员，白名单不可判定 |
| genapi 客户端生成 | neobot 无 HTTP 插件面，无可生成之物 |
| RESTful 路由 | neobot 插件通道是子进程 stdin/stdout，非 HTTP |
| 前端 controller (defineRegister) | neobot 桌面壳已独立仓库，前端约束不同 |
| policy/audit 收敛为脊柱 before hooks（原 Phase 2 关键决策 3） | loop 里 `gate() → 审计行 → 执行` 本就是单点顺序（`nt_agent.rs` 工具调用段），收敛不减任何缺口，只给热路径加一层间接 —— 需求出现时再做，不预支（2026-10-12 实测后追加） |

---

## §6 验收判据

NTH 架构落地完成的判据（fail-closed）:

1. **契约注册表**: `nt_contract_registry::audit_all()` 在启动期产出 gap 报告，gap 数量可观测
2. **单一派遣脊柱**: `nt_dispatch_spine::dispatch()` 是所有能力调用的唯一入口，无旁路
3. **装配审计**: `nt_assembly_audit::run()` 覆盖 surfaces + contracts + capabilities + channels
4. **权威传播**: `DispatchOutcome.authority` 被 agent loop 消费，写入 evidence ledger
5. **测试**: `cargo test -p neotrix-neobot --lib` 全绿，`cargo test -p neotrix --lib` 全绿
6. **变异测试**: 每个新模块至少一个变异测试（把关键判断改成恒真/恒假，测试须红）

---

## §7 参考

- DSH 权威架构契约: `dsh-tauri/deepseek-harness-desktop/docs/specs/plugin.host.md` + `plugin.host.service.md`（本地 vendored 副本在 `.worktrees/*/apps/neobot-desktop/frontend/docs/specs/`）
- REA 吸收记录: `docs/architecture/ABSORPTION-REA-2026-10-11.md`
- DSH 逆向笔记: `notes/rea-dogfood-neobot-recon-2026-10-11.md`（gitignored，只在磁盘）
- neobot 现状: `crates/neotrix-neobot/src/lib.rs` 模块声明 + 设计要点
- 能力树接线: `crates/neotrix-neobot/src/nt_capability_registry.rs`（10+ 处「存在但未接线」实录）
