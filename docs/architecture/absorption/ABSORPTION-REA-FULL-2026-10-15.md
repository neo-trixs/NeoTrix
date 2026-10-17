# 吸收记录：`morluto/rea` 全仓库综合能力熔炼

- **记录日期**：2026-10-15
- **范围**：https://github.com/morluto/rea/ 全仓库（2794+ 文件）
- **许可**：MIT（`main/LICENSE` 实测 200，1064 字节完整正文）
- **已有聚焦记录**：`ABSORPTION-rea-elf-2026-10-10.md`（ELF layout 专项，含 Rust 落点）

---

## 0. 一句话结论

REA 是一个 **MCP-native 逆向工程平台**，其核心设计模式（Evidence 契约系统、工具形状分类法、不可信内容防御、覆盖率语义）对 NeoTrix 的 agent 工具层设计有直接借鉴价值；但其分析能力严重依赖外部工具链（Hopper/Ghidra/IDA/JADX/pwntools），本仓**只能吸收设计模式与契约范式，不能移植分析器本身**。

---

## 1. 架构分层（rea 仓内 architecture.mermaid 实测）

REA 采用 **六层架构**，每层职责严格分离：

```
入口层    → CLI (src/cli.ts) / MCP stdio (src/main.ts) / Dispatcher (rea 仓内 scripts 目录下的 rea.mjs)
组合层    → composition/（工厂模式，provider 会话绑定）
适配器层  → server/（MCP 翻译）/ bridges（Hopper Python / Ghidra Java / Cutter / JADX / pwntools / mitmproxy / LLDB）
应用层    → application/（共享 CLI+MCP 工作流）/ SessionProviderRouter / AnalysisProviderRegistry / EvidenceLedger
Provider层 → hopper/ ghidra/ ida/ pwntools/ wasm/ evm/ dotnet/ firmware/ android/ browser/ inspector/ objdump/ rizin/ gdb/ native
领域层    → domain/（纯函数，无副作用）
契约层    → contracts/（37+ 工具类别，Zod schema 验证）
配置层    → config/（Zod-validated env parsing）
```

**关键设计决策**（`src/main.ts` 实测）：
- **不可变深度绑定**：每个 target 绑定一个 provider 直到显式关闭，无 failure fallback
- **确定性选择**：AnalysisProviderRegistry 排序候选，无随机 fallback
- **资源预算**：MCP 响应限制 10 MiB（`REA_MCP_MAX_RESPONSE_BYTES`），超出时返回 `resource_constraint` 错误

---

## 2. Evidence 契约系统（本仓最核心的可借鉴模式）

### 2.1 统一 Evidence 记录

每个工具返回**规范化 Evidence 记录**（rea 仓内 mcp-contracts.md 实测）：
```json
{
  "structuredContent": {
    "normalized_result": { /* 操作结果 */ },
    "evidence_id": "ev_<64hex>",
    "analysis_profile": { /* 具体配置或 null */ }
  },
  "content": [{ "type": "text", "text": "JSON 投影" }]
}
```

### 2.2 覆盖率语义（R-GRAN 纪律的上游版本）

REA 对"未知"与"缺席"的严格区分（`mcp-contracts.md` 实测）：
- `coverage.status`: `complete` | `unknown`（独立于诊断措辞）
- `facet_availability`: 每个 facet 声明 `{available: true}` 或 `{available: false, reason: "..."}`
- **"complete" 仅表示该集合在无已知读取限制下返回，不声称覆盖每个可能的运行时边**
- **空 facet 无覆盖声明 = unknown**（生产者实际观察到空集可声明 available）

### 2.3 不可信内容防御（Prompt Injection 防护）

来自分析目标的内容（字符串、符号、反编译代码）被视为**数据而非指令**：
```json
{ "provenance": { "untrusted_content": true, "source": "analysis_target" } }
```
- 每个工具契约声明 `returnsTargetContent`
- 默认标记，仅 `export_evidence_bundle` 和 `record_unknown` 例外
- 错误结果也携带标记（失败可包含目标派生文本）

---

## 3. 工具设计哲学（rea 仓内 tool-design.md 实测）

### 3.1 六种工具形状

| 形状 | 用途 | 结果 |
|---|---|---|
| `inspect` | 单目标事实 | 相关字段+facet availability |
| `search`/`list` | 候选发现 | 稳定排序+分页 |
| `trace` | 跨证据关系 | 类型化边+未解析路径 |
| `compare` | 显式配对工件 | 身份+可比覆盖+增量 |
| `workflow` | 组合结果 | 内联答案+贡献证据+部分 facet |
| `observe`/`capture` | 运行时行为 | 权限/启动效果/生命周期 |

### 3.2 设计原则

1. **原语优先，组合工作流**：仅在重复使用证明需要多源结果时才组合
2. **保持目录完整**：报告能力/会话可用性，而非截断 schema
3. **缺失覆盖 = unknown，≠ absence**
4. **区分 observed/derived/inferred 关系**
5. **真实效果声明**：进程/文件系统/网络/UI/变更效果
6. **资源预算**：先测量再选预算，在昂贵步骤前强制执行

### 3.3 契约定义规则

- 严格输入（explicit target identity + required fields）
- 返回内联事实 + artifact/provider 身份 + 源位置 + Evidence 引用 + 覆盖
- 保留对完整源 Evidence 的访问
- 观察/派生/推断关系保持区分

---

## 4. 工具契约系统（`src/contracts/` 实测）

### 4.1 契约注册（`src/contracts/toolContracts.ts`）

37 个工具类别按序注册：
```typescript
export const TOOL_CONTRACTS = [
  ...OFFICIAL_TOOL_CONTRACTS,      // 桥接操作（annotate, inspect, comment, xrefs）
  ...ENHANCED_TOOL_CONTRACTS,      // 增强分析
  ...NATIVE_TOOL_CONTRACTS,        // 原生 macOS（observe_ui, demangle_swift, observe_calls）
  ...BINARY_DIAGNOSTICS_TOOL_CONTRACTS, // 离线诊断（inspect_binary_layout, inspect_pe_resources, inspect_recorded_crash）
  ...ANALYSIS_VIEW_TOOL_CONTRACTS, // Evidence 视图投影
  ...ARTIFACT_TOOL_CONTRACTS,     // 工件清单+安全提取
  ...EVM_TOOL_CONTRACTS,           // EVM 字节码
  ...GO_TOOL_CONTRACTS,           // Go 二进制
  ...RUST_TOOL_CONTRACTS,          // Rust 二进制
  ...WASM_TOOL_CONTRACTS,          // WASM 工件
  ...SQLITE_TOOL_CONTRACTS,        // SQLite 快照
  ...CAPTURE_TOOL_CONTRACTS,       // 进程捕获
  ...SIGNAL_TOOL_CONTRACTS,        // 逻辑信号
  ...MANAGED_TOOL_CONTRACTS,       // .NET 程序集
  ...ANDROID_TOOL_CONTRACTS,       // Android APK
  ...APKTOOL_TOOL_CONTRACTS,       // Apktool 资源
  ...PCAP_TOOL_CONTRACTS,         // 抓包分析
  ...FLUTTER_TOOL_CONTRACTS,       // Flutter 应用
  ...JEB_TOOL_CONTRACTS,           // JEB 工程
  ...ADB_TOOL_CONTRACTS,           // ADB 设备
  ...FIRMWARE_TOOL_CONTRACTS,      // 固件
  ...MANAGED_WORKFLOW_TOOL_CONTRACTS, // .NET 工作流
  ...BROWSER_PROVIDER_TOOL_CONTRACTS, // 浏览器
  ...ELECTRON_TOOL_CONTRACTS,      // Electron
  ...JAVASCRIPT_RUNTIME_OBSERVATION_TOOL_CONTRACTS, // JS 运行时
  ...APPLICATION_TOOL_CONTRACTS,   // 应用工作流
  ...WEB_SCRIPT_TOOL_CONTRACTS,    // Web 脚本
  ...WEB_RUNTIME_TOOL_CONTRACTS,   // Web 运行时
  ...WEB_NETWORK_CAPTURE_TOOL_CONTRACTS, // 网络捕获
  ...JAVASCRIPT_RECOVERY_TOOL_CONTRACTS, // JS 恢复
  ...SESSION_TOOL_CONTRACTS,       // 会话生命周期
  ...CUTTER_TOOL_CONTRACTS,        // Cutter
  ...REVERSE_ENGINEERING_TOOL_CONTRACTS, // objdump/rizin
  ...GDB_TOOL_CONTRACTS,           // GDB
  ...RIZIN_DEBUG_TOOL_CONTRACTS,   // Rizin 调试
  ...FRIDA_TOOL_CONTRACTS,         // Frida 插桩
] as const;
```

### 4.2 契约结构（`src/contracts/toolContractTypes.ts`）

每个契约包含：
- `name`: 工具名
- `description`: 详细行为契约（含限制、前置条件、效果声明）
- `kind`: `official-proxy` | `native-provider` | `session` | `artifact-provider` | `application`
- `inputSchema`: Zod strict schema
- `outputSchema`: Zod output schema
- `examples`: 调用示例
- `returnsTargetContent`: 是否返回目标内容（安全标记）

### 4.3 关键工具契约示例

**`inspect_binary_layout`**（`binaryDiagnosticsToolContracts.ts`）：
- 输入：ELF 路径 + `detail: complete | summary`
- 输出：section/segment 布局、符号/重定位、缓解措施推断
- 前置：caller-supplied pwntools on Linux x64
- 限制：运行时地址/库路径未知，重定位清单完整性恒为 unknown

**`open_binary`**（`sessionToolContracts.ts`）：
- 输入：路径 + `provider_id` + `format`（自动/dos-com/raw-binary）+ 可选 snapshot
- 行为：验证后绑定 provider，不可变直到关闭
- 限制：重新打开保留活跃数据库和元数据编辑

**`trace_application_feature`**（`applicationToolContracts.ts`）：
- 输入：JavaScript 应用图 + 类型化字面量种子
- 输出：跨所有可达部分的跟踪
- 限制：native addon 交接不打开 provider 或执行应用

---

## 5. 桥接系统（`bridge/` 实测）

### 5.1 Hopper Bridge（`bridge/hopper_bridge.py`）

**认证模型**：Unix socket + HMAC token
- 启动时注入 `REA_SOCKET` 和随机 `REA_TOKEN`
- 所有 Hopper API 访问在专用 Python 线程（避免死锁）
- 会话绑定：`_rea_session_document` 保持绑定，wrapper 身份稳定

**关键模式**：
- `HopperApiFacade`：注入边界，支持独立测试
- `require_analysis_complete`：后台分析未完成时抛出 `CapabilityUnavailableError`
- 缓存：`_search_inventory_cache` / `_pseudocode_cache`

### 5.2 Ghidra Bridge（`bridge/ghidra/ReaGhidraBridge.java`）

**HeadlessScript 扩展**：
- 继承 `ghidra.app.util.headless.HeadlessScript`
- Unix domain socket 通信（`StandardProtocolFamily.UNIX`）
- 原子文件操作（`AtomicMoveNotSupportedException` 处理）
- SHA-256 摘要验证
- PDB 属性 UTF-16 预算：24 KiB（最坏情况 JSON 转义）

**关键类**：
- `ReaGhidraBridge`：主桥接
- `ReaGhidraBundleActivator`：Ghidra 插件激活器
- `ReaGhidraExtensions`：分析扩展
- `ReaGhidraApplySeeds`：种子应用
- `ReaGhidraAnalysisOptions`：分析选项
- `ReaGhidraNoReturnFix`：无返回修复
- `ReaGhidraMipsSoftFloat`：MIPS 软浮点
- `ReaGhidraPrepareCom` / `ReaGhidraPrepareRaw`：格式准备

### 5.3 pwntools Bridge（`bridge/pwntools/`）

- `layout.py` / `layout_impl.py`：ELF 布局适配器（委托 pyelftools）
- `recorded_crash.py` / `recorded_crash_impl.py`：崩溃取证
- `decoder_runtime.py`：解码运行时

### 5.4 其他桥接

- `bridge/pwndbg/`：GDB/pwndbg 启动与核心上下文
- `bridge/mitmproxy/capture.py`：网络捕获
- `bridge/native/rea_lldb_tracer.py`：LLDB 调用跟踪
- `bridge/native/ReaNativeUI.swift`：macOS 原生 UI 观察
- `bridge/android/ReaJadxBridge.java`：JADX 桥接
- `bridge/cutter/rea_bridge.py`：Cutter 桥接
- `bridge/process/ProcessRunTokenReader.swift`：进程运行令牌读取

---

## 6. Provider 体系（`src/` 各 provider 目录）

### 6.1 离线 Provider（无外部依赖）

| Provider | 能力 | 前置 |
|---|---|---|
| `pwntools-elf` | ELF 布局/崩溃取证 | caller-supplied pwntools |
| `wasm` | WASM 工件检查 | caller-supplied WABT |
| `evm` | EVM 字节码 | 自带 WASM worker |
| `go` | Go 二进制元数据 | 无 |
| `rust` | Rust 二进制依赖 | 无 |
| `objdump` | GNU objdump 命令 | 系统 objdump |
| `rizin` | Rizin 命令 | 系统 rizin |
| `dotnet` | .NET 程序集元数据 | 无 |
| `sqlite` | SQLite 快照 | Node.js 24+ |
| `native-mach` | Mach-O 检查 | macOS |

### 6.2 外部工具 Provider

| Provider | 能力 | 前置 |
|---|---|---|
| `hopper` | 反编译/反汇编 | Hopper 商业许可 |
| `ghidra` | 反编译/反汇编 | Ghidra 安装 |
| `ida` | 反编译/反汇编 | IDA Pro + ida-pro-mcp |
| `jadx` | Android 反编译 | JADX 安装 |
| `jeb` | Android 反编译 | JEB 客户端 |
| `cutter` | 反编译 | Cutter 安装 |
| `gdb` | 调试会话 | GDB 安装 |

---

## 7. 关键设计模式（对 NeoTrix 的直接借鉴价值）

### 7.1 Evidence 保留与摘要视图

**模式**：完整 Evidence 保留在会话中，返回摘要视图 + `parent_evidence_id`
- 大结果（334 MB）→ 摘要（10 KB）
- 后续查询通过 `inspect_analysis_view` 分页读取
- 避免大内容通过单帧 MCP 传输

**NeoTrix 借鉴**：agent 工具层对大输出应采用相同模式

### 7.2 原子导出

**模式**：完整 Evidence 流写入原子发布文件
- 取消时停止序列化并删除暂存文件
- 目标仅在完整导出原子发布时更改
- 导出失败话会话保持打开

### 7.3 快照缓存

**模式**：目标字节+操作+参数+ provider 匹配时重用
- 突变和光标相关调用排除在缓存外
- 快照文件本地，所有者权限
- 元数据写入使活跃会话快照缓存无效

### 7.4 进程管理

**模式**（`src/process/`）：
- 自有进程组
- 私有根目录
- 截止时间（deadlines）
- 有界文件读取和诊断
- 清理保证

### 7.5 配置验证

**模式**（`src/config/`）：
- Zod-validated 环境解析
- Provider 设置和来源
- MCP 响应预算配置
- 分析配置文件

---

## 8. 测试策略（rea 仓内 testing.md 实测）

### 8.1 多验证通道

| 命令 | 范围 |
|---|---|
| `test:local` | 脏源码测试（通过导入图） |
| `test:focused` | 精确测试文件 |
| `test:changed` | 合并基础后受影响的源码测试 |
| `test:fast` | 所有 domain/service/adapter/composition/conformance/evaluation 测试 |
| `test:boundary` | 边界/CLI/MCP/进程边界项目 |
| `test:mcp` | MCP 边界项目 |
| `test:acceptance` | 完整编译 CLI 和 MCP 验收 |
| `test:python` | LLDB/mitmproxy producer 契约 |

### 8.2 真实工具链验证

`verify:*` 命令族（`package.json` 实测 60+ 条）：
- `verify:hopper` / `verify:ghidra` / `verify:ida` / `verify:cutter`
- `verify:apple-dispatch` / `verify:native-ui` / `verify:keyed-archive`
- `verify:real-browser` / `verify:electron` / `verify:frida`
- `verify:ghidra:mips` / `verify:ghidra:ppc` / `verify:ghidra:riscv` / `verify:ghidra:dos`

### 8.3 变异测试

`test:mutation:reverse-tools`（Stryker）：
- 语义变异配置（`stryker.semantics.config.mjs`）
- 验证测试能捕获实现变异

---

## 9. 对 NeoTrix 的落点建议

### 9.1 可直接吸收（设计模式层面）

1. **Evidence 契约系统**：为 NeoTrix 工具层引入统一 Evidence 记录格式
2. **覆盖率语义**：区分 unknown/absent，避免"未见即无"的推理错误
3. **工具形状分类法**：6 种形状作为工具设计检查表
4. **不可信内容标记**：工具结果中标记目标派生内容
5. **原子导出模式**：大输出流式写入 + 摘要返回
6. **严格输入验证**：Zod schema 作为工具契约基础

### 9.2 不可吸收（依赖外部工具）

- 所有反汇编/反编译 provider（Hopper/Ghidra/IDA/JEB/Cutter）
- Android 工具链（JADX/adb/Apktool）
- 网络抓包（mitmproxy/TShark）
- 调试器集成（GDB/pwndbg/LLDB）
- 固件工具（Binwalk/Unblob）

### 9.3 已有落点

- ELF layout：`ABSORPTION-rea-elf-2026-10-10.md`（Rust 重写，已落 `nt_elf_layout.rs`）

---

## 10. 取证索引

| 主题 | 文件路径 |
|---|---|
| 架构图 | rea 仓内 architecture.mermaid |
| MCP 契约 | rea 仓内 mcp-contracts.md |
| CLI 指南 | rea 仓内 cli.md |
| 工具设计 | rea 仓内 tool-design.md |
| 测试策略 | rea 仓内 testing.md |
| 安装 | rea 仓内 installation.md |
| 包清单 | `package.json`（394 行脚本命令） |
| 工具契约注册 | `src/contracts/toolContracts.ts` |
| 会话契约 | `src/contracts/sessionToolContracts.ts` |
| 原生工具契约 | `src/contracts/native/nativeToolContracts.ts` |
| 二进制诊断契约 | `src/contracts/native/binaryDiagnosticsToolContracts.ts` |
| 应用工作流契约 | `src/contracts/applicationToolContracts.ts` |
| 官方工具契约 | `src/contracts/officialToolContracts.ts` |
| 逆向工程契约 | `src/contracts/reverseEngineeringToolContracts.ts` |
| 主入口 | `src/main.ts` |
| 配置 | `src/config/` |
| Hopper 桥接 | `bridge/hopper_bridge.py` |
| Ghidra 桥接 | `bridge/ghidra/ReaGhidraBridge.java` |
| pwntools 桥接 | `bridge/pwntools/` |
| plist 解析器 | `src/native/parsers/plist.ts` |

---

## 11. 许可与合规

- **MIT 许可**：`main/LICENSE` 实测 200，允许带署名复制
- **本仓未复制任何上游代码**：仅吸收设计模式与契约范式
- **第三方依赖**：上游代码中包含 pwntools/WABT/EVMole/pwndbg 的第三方声明，本仓未引入

---

*本记录基于 2026-10-15 对 `morluto/rea` 仓库的完整源码阅读。所有断言均 grounding 到具体文件路径。*

---

## 12. 接线记录（2026-10-15 同会话，R-P79）

此前状态是「导出 ≠ 调用」：`nt_tool_contract.rs` 落盘但无消费者。本次补上最小诚实接线：

| 接线 | 落点 | 说明 |
|---|---|---|
| `NtCoverage::default() = Unknown` | `l0_substrate/nt_tool_contract.rs` | 覆盖率必须被观察、不能被假设；`#[serde(default)]` 兼容需要 |
| `CallEvidence.coverage: NtCoverage` | `l5_cognition/nt_core/capability/native_bus.rs` (`CallEvidence`) | `#[serde(default)]`，旧 JSON 读回 Unknown（诚实值） |
| `dispatch()` 置 `Unknown` | 同上 (`NativeBus::dispatch`) | bus 不观察结果完整性，绝不谎称 Complete；`output_ok=true` 不再隐含"结果完整" |

定点依据（无截断全枚举）：`CallEvidence` 全仓仅 1 定义 + 1 构造点 + 2 读取点（`rg CallEvidence` 6 命中全在 `native_bus.rs`）。
测试：`test_dispatch_evidence_coverage_is_unknown_not_complete` + `test_call_evidence_coverage_serde_backward_compat`。
刻意未做：`ToolSpec.shape` 字段——shield 注册表现有 10 个全是写动作，REA 六形状无"变更"形，硬映射属编造，按 R-GRAN-3 不予采信。

**验证（2026-10-15 实测）**：`cargo test -p neotrix --lib -- native_bus nt_tool_contract` → 13/13 通过
（`nt_tool_contract` 6 + `native_bus` 7，含 2 个新接线测试）。
注：同批一次后台运行曾报 E0063/E0433，复核为他窗 `skill_engine` 重构中的瞬态（`evolution_integration.rs` 的 `SkillDocEntry` 字面量，非本改动文件），重跑即绿；`cargo test --lib --no-run` Finished 零错。
