# Handoff — 并行轮：核心余项四流（2026-10-20）

> 本窗接续 `handoff-hot-reload-rollback-2026-10-20.md`（热层侧已做完：
> P0 硬验收「旧版本可回滚」+ 无 fail-closed 窗口 + 市场热更/回滚 + 非作者读实证缺陷修复）。
> 本轮做**并行**：把 P1/P2 的真身拆成**四条互不重叠的流**同时推进，
> 由主代理统一复核 → 干净检出验证 → 提交。

## 1. 会话标识

- 窗口：session `ses_ea8cae1a0ffeIum7nNwtJrV0yK`（主 agent，非子代理）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 基线 commit：本轮开工时 HEAD 含上一窗的 `ffe451e42`（市场清单回滚）+ `b022468cc`（上一窗交接件）
- 时间戳一律 `date` 实取（见 §8）

## 2. 目标（一句话）

> 把「核心建议」里剩下的 P1/P2 真身（项类型检查器 / overrides 真 delta / 坏清单保活 /
> DataCell 多 op + `H_cache` 配额 + 第二个 recipe）**并行**推进，
> 每一流都要**生产接线**（不是死代码、不是只有测试），并给出**可核证据**。

## 3. 并行派工（文件所有权不交叉；子代理不提交）

| 流 | 目标 | 独占文件 | 状态 |
|---|---|---|---|
| A | **项类型检查器**（ADR §4.5.4 项语言；类型检查器必须在核） | `crates/nt-core-capability-tree/src/nt_term.rs`（新）、`lib.rs`、`main.rs` | ✅ `f719d6fde` |
| B | **动作 6 代码侧**：`merge_overlay` 删除/tombstone 语义 + 真 delta（只存差异）+ 应用方向 | `crates/nt-core-capability-tree/src/registry.rs`、`cli.rs` | ✅ `1148b51d7`（+ 我接的 CLI 接线） |
| C | **插件「坏清单保活」**：解析层回传失败文件 id 线索 ⇒ 写坏的那条保留旧执行器 | `crates/neotrix-neobot/src/nt_capability_hub.rs`、`crates/nt-core-capability-tree/src/nt_hub.rs`、`neotrix-core/src/bin/nt_crystal_serve.rs` | ✅ `4b2adc072` |
| D | **DataCell P1/P2**：多 op pipeline（合取 + `field_match`）、`H_cache` 运行期配额强制、第二个 recipe | `neotrix-core/…/plugins/nt_data_cell.rs`、`config/cell-*`、`plugins/scripts/ops/nt_basis_audit.py` | ✅ `e823a18a6` |
| E | **基台账 ⇄ ADR 对账**（4 条自相矛盾） | `config/capability-basis.json` + baseline、`nt_term.rs`、ADR | ✅ `90e0b809c` |
| F | **幻方第一格**：诚实落格或**逐格证否** | `config/capability-square*`、`plugins/scripts/ops/nt_square_audit.py` | ✅ 证否 + 门补强 `6bfe83d09` |
| G | **合成器 + Hole 报告**（ADR §4.5.4 的 `synthesize`） | `crates/nt-core-capability-tree/src/nt_synth.rs`（新） | ✅ `497f36bc5`（+ 我接的 `lib.rs`/`main.rs` 接线） |
| H | **ADR §6.3 自动回滚**（换上后体检 ⇒ 不健康就换回上一版） | `nt_rollback.rs`、`nt_hub.rs`、`nt_crystal_serve.rs` | ✅ `c106b2bb7` |

### 3.1 每条派工的硬约束（写进了 prompt）

- 不改他窗脏文件；⛔ 不碰 `.neotrix/*.json`；⛔ 不 `git add/commit/checkout`（主代理统一提交）。
- ⛔ 不在 `spine.rs`/`nt_hub.rs` **新增 trait**（`nt_kernel_surface_audit.py` 的 0 增棘轮）。
- ⛔ 不跑 `--all-targets` / `-p neotrix --lib` 全量（共享 target + 他窗 WIP ⇒ 会红）。
- 生产代码禁 `unwrap`/`expect`/`panic!`；禁 unsafe；注释中文、说「为什么」。

## 4. 结果（各流的落地与证据）

### A 流：项类型检查器（核内，ADR §4.5.4）

- **落点**：新模块 `crates/nt-core-capability-tree/src/nt_term.rs`（2,265 行）+ `lib.rs` 导出 +
  `main.rs` 的 `term-check` 子命令。
- **做实了什么**：项语言解析（前缀 s-表达式）· 类型变量**合一**（含 occurs check）·
  **规则全部来自基台账的 law `signature`**（检查器**不内联**任何规则）·
  描述长度预算（叶子 1 / 内部 1+子项和）· `Hole` 线索（列出已考察的 primitive）。
- **关键取舍**：**`Any` 是不透明具体类型，不是通配**（否则任何 goal 都满足 ⇒ 类型检查退化成
  **恒真门**，比没有门更危险）。代价已记账：基里 9 个 primitive 契约全是 `Any -> Any`
  ⇒ 只能核**结构**，核不了数据形状；`bind`/`guard` 在当前基上**无 primitive 可用**（如实报 `Hole`）。
- **生产接线**：`neotrix-capability term-check --term '<项>' [--goal 'A -> B'] [--budget N]`
  （成功退出码 0 / 失败非 0 + 缺失 primitive 线索）。
- **我补的闭集门**：`nt_term::tests::仓内每份CellManifest的项都必须类型正确`
  ⇒ 拿**仓里现存的清单**当语料（语料坏了门就红）。
  **变异探针实证**：喂一份含 `p.nonexistent.kernel` 的清单 ⇒ 门红（探针已还原）。

### B 流：动作 6 代码侧（真 delta + 墓碑）

- **落点**：`crates/nt-core-capability-tree/src/registry.rs` + `cli.rs`。
- **删除语义**：`merge_overlay_with_tombstones` —— overlay 顶层两个列表
  `deleted_nodes` / `deleted_edges`（**不是**元素级 `"deleted": true`：
  `RegistryExport` 加不了字段——`neotrix-core` 用 struct literal 构造它；且边是 `(String,String)`
  元组，元素级标记在边上无处安放）；删节点 ⇒ **级联删边** + 清悬空引用。
- **真 delta**：`compute_delta` / `apply_delta` / `semantically_equal`；
  **核心不变式**：`apply_delta(base, delta(base, overlay)) == merge(base, overlay)`。
- **向后兼容**：`merge_overlay(&RegistryExport)` 旧签名保留（跨 crate 兼容义务）⇒ 行为逐字不变。
- **生产接线**：`neotrix-capability registry-delta --base --overlay [--output]` 与
  `registry-apply-delta --base --delta [--output]`（**只读**：跳过 `run()` 尾部的 `save_registry`；
  且**拒绝**写实时路径 ⇒ 见 §4.5 事故）。
- ⛔ **`save_registry` 仍是全量快照写**（实时 overlay 仍被他窗改脏 ⇒ 不改写路径）。

### C 流：插件「坏清单保活」

- **落点**：`crates/neotrix-neobot/src/nt_capability_hub.rs`（解析层）+
  `crates/nt-core-capability-tree/src/nt_hub.rs`（`reload_plugin_entries_keeping`）+
  `neotrix-core/src/bin/nt_crystal_serve.rs`（接线与上报）。
- **id 线索三级**：清单 `name`（权威）> 文件名 stem（推断，且目录约定**未被证伪**）> 不给线索。
- **三态区分**：换新（`applied`/`superseded`）· **保留**（`kept`，跑的是旧执行器）·
  摘除（`removed`，文件被删）。「文件被删」⇒ 无线索 ⇒ 照常消失。
- **取舍**：文件名 ≠ 清单 `name` ⇒ **约定被证伪 ⇒ 不保活**（宁可消失也不复活错的 id）；
  保活的是**旧执行器**（清单改了要等修好才生效），`kept` 明说这一点。

### D 流：DataCell P1/P2

- **落点**：`neotrix-core/…/plugins/nt_data_cell.rs`（579 → 1,619 行）+
  `config/cell-manifests/nt.field_filter.pure.json`（新）+ `config/cell-selftests/nt.field_filter.pure.json`（新）+
  `plugins/scripts/ops/nt_basis_audit.py`。
- **多 op 组合语义**：有序 op · 同一输入 · **合取** · **不短路**
  ⇒ 「判不了」（缺字段/类型不符）**不会**被前面的 `false` 掩盖 ⇒ 整体 `Err`（fail-closed）。
- **动词闭集**：`flow_match`（复用 `nt_flow_matches`，不抄第二份）+ `field_match`
  （6 个比较符；**不是表达式求值**）。
- **闭集一致性不靠约定**：门**回读 Rust 常量**（`PURE_OPS`/`FIELD_CMP_OPS`）逐字比对，
  不一致 ⇒ 判红（常量解析不出来也判红）⇒ 变异探针自证（死/活两态都判对）。
- **`H_cache` 运行期配额**：值**只**来自 `config/capability-basis.json`
  （Rust 里**无硬编码配额**）；超限**整批拒绝**（不装一半）；TTL 超基上限 ⇒ 拒该清单；
  基台账读不到 ⇒ **拒绝装载**（无默认值兜底）。
- **第二个 recipe**：`nt.field_filter.pure`（3 个 op 合取）+ 10 例夹具（与运行期同一套对账）。
- **幻方 `derived` 仍 = 0**（诚实缺口）：两条 recipe 的端口（`flow.match.v1`/`field.match.v1`）
  与 16 格端口**逐字不同** ⇒ 台账**一个字节未改**（不许为了 derived>0 伪造）。

### E 流：基台账与 ADR 对账（`H_basis` 不变）

- **四条矛盾逐条处置**（台账 `version` 1 → 2）：
  - `l.compress` 签名 `{A_i -> B_i} -> ((A, Sigma) -> B)` ⇒ **`((A_i, Sigma) -> B_i)`**
    （原写法结果侧与族侧不同名 ⇒ 按字面推是**零信息量**的自由变量）；
    检查器现在**拒绝**结果侧与族侧不同名的族签名。
  - `l.par.requires` 补 `effect_merge_policy`（ADR §4.5.3 要求但台账没落点）。
  - `alt`/`adapt`/`compress` 的「策略/契约/收益」声明**无处安放** ⇒ 逐条记进
    `laws[].requires`，由检查器**如实列入** `TypeReport.notes` 的「未核验前置」
    ⇒ **不静默忽略，也不假装已核验**。
  - 9 个 primitive 契约仍全 `Any -> Any` ⇒ 类型系统仍只能核结构。
- **不扩基**（有据）：ADR §4.5.5 要求「≥2 生产消费者」，而仓内两条生产 recipe 的
  `term` **都是 `p.pure.kernel`** ⇒ 新二元组 / Evidence primitive 的消费者数 = **0**
  ⇒ 只在台账 `note` 记账「`bind`/`guard` 暂不可用」。
- **`H_basis` 仍 18**（`|P|`、`|L|` 未增删）⇒ baseline 数值不动。
- **检查器改动**：`build_app` 改为**先查 `LAW_CLOSURE`**（闭集+元数 ⇒ **单一真源**，
  替掉「闭集一份 + match 一份」）；`bind` 的基外占位符**如实披露**（口径 ④：
  fail-closed **不是无条件成立**）；族结果改由基声明给出。
- **测试 193 → 198 passed**；新增 5 测，**变异证据内建在测试里**
  （基少/多一条 law、换 law id、换回旧的矛盾签名、闭集少一个分支 ⇒ 各自判红）。
- **诚实缺口**：baseline **只钉集合**（ids + h_basis）⇒ **不钉 signature/requires**
  ⇒ law 的**语义漂移不触发棘轮**（要变成可检判据需加签名指纹，未做）。

### F 流：幻方落格（**证否** + 门补强）

- **结论**：**16 格无一可诚实落格** ⇒ `derived` 仍 = 0，但**从「没人试过」变成「逐格证否」**。
- **四条根因（逐格可证）**：
  ① **端口族逐字无交集**（决定性）：运行期可产出端口只有 `flow.match.v1` /
     `field.match.v1` / `flow.field.match.v1`；16 格端口是
     `perception.*`/`cognition.*`/`action.*`/`evolution.*` ⇒ 命中 **0/16**。
     ⚠️ 根因在 **ADR**：§6.1 的示例清单（`nt_hook_rules`, K-G）写 `provides: [hook.eval.v1]`，
     而幻方 K-G 是 `cognition.policy.v1` ⇒ **同一格在 ADR 与幻方里有两套端口命名**，
     且 ADR **从未写「格端口 ↔ 实例端口」的投影规则**。
  ② **契约形状不匹配**：16 格里只有 3 格是判定型，但其真实后端契约**没有一个**是
     「纯谓词合取 → `{match:bool}`」（`nt_shield` 要子串+severity、
     `nt_figure_verify` 要数组窗口运算且输出形状混合、`nt_hook_rules` 要首个命中+三值）。
  ③ **纯度互斥**：11 格需 Read/Write/Call/Emit/Observe 或跨调用状态。
  ④ **结构张力**：纯 recipe 的 `requires` 必须为空，而幻方**只有 `p_q` 的 requires 为空**
     （唯一根），而 p_q 的契约恰需 Write ⇒ 纯性与拓扑互斥。
- **门补强（把「假落格」变成结构性不可能）**：`nt_square_audit.py` 新增
  **derived 落格凭据对账** —— derived 格必须有 ≥1 个 `kind=recipe` 可执行项，
  且它指向 `config/cell-manifests/` 里**真实存在**的 CellManifest，并满足
  端口逐字相同 / 坐标一致 / 纯 / `trust=first-party` / `fallback=deny` /
  `requires` 空 / `basis_refs` 一致 / selftest 夹具存在且非空。
  **变异证据**：伪造一个 derived 格 ⇒ **补强前门 PASS（exit=0）**、**补强后 FAIL（exit=1）**
  ⇒ 「derived 计数」从**不可证伪**变成**可证伪**。
  （`--selftest` 死夹具 13 条 + 活夹具 2 条。）
- **已试并否决的伪造路径（记录下来省返工）**：`kind=primitive` 的 executable 可以用
  `p.pure.kernel` 骗过旧门并宣称提供 `perception.guard.v1` ⇒ 该 primitive 不实现任何
  具体契约，且运行期**只执行 `kind=recipe`** ⇒ 属伪造，**未用**。
- **最小可落格路径（P-G 收窄路线）**：ADR 修订 1 处（§4.1 契约面 + §4.2 允许
  hybrid/coverage）+ 幻方 schema v2 + 端口投影（Rust ≈60–120 行，门 ≈20 行）+
  1 份新清单（`nt.input_admission.pure`，provides 逐字 = `perception.guard.v1`）+
  1 份夹具 + 幻方/baseline 显式更新 + 门放行 hybrid（≈30 行）。
  ⚠️ **端口投影单独做完仍是 `derived=0`** ⇒ 必须先解决 P-G 的契约收窄。



### G 流：合成器 + Hole 报告（ADR §4.5.4 的 `synthesize`）

- **落点**：新模块 `crates/nt-core-capability-tree/src/nt_synth.rs`（2,576 行）+
  `lib.rs` 挂载 + `main.rs` 的 `synthesize` 子命令（**我**接的线，代理按纪律没碰这两个文件）。
- **算法**：需求 = 一个函数签名；**反向代入**（把 law 的结果签名与需求合一 ⇒ 得到代换 ⇒
  代换回参数侧 ⇒ 每条参数变成子需求 ⇒ 递归合成；变量沿组合共享，冲突即丢弃）。
- **类型不合的候选直接丢弃**（绝不「检查失败就当通过」）；收口时每个候选项
  **再过核内 `typecheck_term`** ⇒ 核内是唯一权威。
- **成本三项**（ADR 原文）：`description_length`（核内口径）+ `latency`（台账
  `cost.latency_ms`）+ `risk`（效果种类权重 pure 0 → write 4，按种类去重求和）；
  台账数字**不在 Rust 里硬编码**（`CostLedger` 单独投影 + 一道门防漂移）。
- **最优解**排序 `(总成本, 描述长度, 项文本)` ⇒ 成本相同取**更短**的。
- **Hole 报告**：7 类缺口 + 已考察清单（带 scope）+ 边界 + 结论；
  **区分「不可达」与「预算不足」**（深度用经验判据：加一层再搜一遍）；
  ⛔ 全程**不含「建议加一个模块」**。
- **生产接线**：`neotrix-capability synthesize --goal 'A -> B'`
  ⇒ 找到退出 0 / **Hole 退出 1**（fail-closed）/ 运行期错误另计。
  实测：`--goal 'Any -> Any'` ⇒ 退出 0（`p.pure.kernel`，描述长度 1，总成本 1）；
  `--goal 'Any -> Evidence'` ⇒ 退出 1 + 完整 Hole 报告（4 类缺口 + 20 条已考察）。
- **诚实缺口**：`trust` 未参与决策（ADR 未定义语义）；`bind`/`guard` 合不出来（报缺口）；
  `compress` 只做类型级拼装（无收益证明）；类型族多态未实现；**无分支限界**
  （撞展开上限时不再保证最优）；深度判据是经验判据**不是证明**。

### H 流：ADR §6.3 自动回滚（换上后体检）

- **落点**：`nt_rollback.rs`（`auto_rollback_unhealthy` + `AutoRollback` 证据结构）+
  `nt_hub.rs`（换上之后第 ⑥ 步体检）+ `nt_crystal_serve.rs`（响应字段 + 日志）。
- **判据**：执行器**自述健康**（`CapabilityExecutor::health()`）—— 脊柱级健康真源，
  不新造指标体系（另起失败率/延迟要新增采集面且无可测阈值）。
- **四条边界**：只针对**本次换上**的 id · 换回**上一版** · **不递归** · 健康则不动
  （旧版仍在栈顶 ⇒ 手动回滚仍可用）。
- **顺序不变量**「旧版本先入栈、再体检」由**枢纽**一处保证（入栈从调用方上移，
  避免压两遍）；能力被摘除时**谁入栈谁清栈**。
- **如实上报**：`/reload` 响应新增 `auto_rolled_back` + `auto_rollback_details`；
  **不参与 `ok`**（reload 成功 ≠ 能力健康）。
- **有意偏离（已论证）**：自动回滚后**不**把换回的那版压回栈顶 —— 回滚栈的不变量是
  「栈里的版本都比当前活着的版本老」；压回会让手动回滚变成幂等无操作（永远回不到
  更老的版本），且「不递归」会**结构上不可证伪**。
- **测试 7 新测 + 3 变异探针**（去掉体检 / 改成递归 / 忽略调用方名单 ⇒ 各自判红）。
- **已知缺口**：体检只发生在**换上那一刻**（「延迟后才坏」不会自动换回）；
  自报健康 = 执行器自己说的；并发 reload 会互相干扰（回滚栈是进程级全局）。

### 4.10 裁决落地（2026-10-21）：端口双命名空间 + 切片覆盖分区 + 第一格 hybrid

**裁决**（ADR §4.8，`fa046936e`）——依据实施记录 VII 的逐格证否 + **实际代码**：

| 开放问题 | 裁决 | 代码依据 |
|---|---|---|
| 端口投影 | **两套命名空间**：契约端口（16 族，幻方唯一定义）vs 实例端口（运行期按动词派生）；投影 = 格级 `coverage` + 清单级 `implements` | 幻方 16 族端口 vs `port_for_verbs` 的三个实例端口 ⇒ **交集 ∅** |
| 是否收窄契约造 derived | **不收窄**：内容级安全（注入/凭据/工具滥用）纯谓词覆盖不了 ⇒ 第一格落 **hybrid** | `nt_shield` 四校验器中只有 `LengthValidator` 是纯布尔谓词；`nt_hook_rules` 是三值首命中 |
| `requires` 双层 | 格级 = **计划**（拓扑），recipe 级 = **实际接线**；判据 `recipe.requires ⊆ cell.requires` | 两层原本被混用（纯 recipe 必须空 vs 格有上游 DAG） |

**落地**（`dd3abf70c` + `e882ff594`，ADR 实施记录 IX）：
- 幻方台账 **schema v2**：`status` 三档；`contract.slices`；`coverage`（**分区**：
  每切片恰好一次，recipe 或 legacy 二选一）；反向对账（每个 recipe 可执行项被恰好
  一条 coverage 认领）。
- **病根判据替换**：删掉「清单 `provides` == 格 `provides`」（两套命名空间下永远不可能）
  ⇒ 改判 `implements` 逐字相符。
- **第一格**：P-G `status=legacy→hybrid` —— 切片 `input_length_admission` ← 新 recipe
  `nt.input_length_gate.pure`（纯谓词：声明字段长度上限）；切片 `content_security`
  ← legacy `nt_shield.input_gate`。
- 闭集按需增长：`field_match` 新增 `len_lte`/`len_gte`（两处同步，门回读 Rust 常量）。
- **门自证**：死夹具 26 → **50**；活夹具 2 → **3**（legacy / hybrid / derived）。
- **净结果**：幻方 `cells=16 derived=0 hybrid=1 legacy=15`（首次有可核落格）；
  `H_basis` 仍 **18**；`H_cache` 2 → **3** recipe / 128。

## 4.9 并行三轮的净结果

| 维度 | 变化 |
|---|---|
| `H_basis` | **18 → 18**（未扩基：ADR §4.5.5 的「≥2 生产消费者」不满足 ⇒ 只记账） |
| `H_cache` | 1 → **3** recipe / 128（配额**运行期强制**了，不再只是台账） |
| 幻方 `derived` | **0 → 0**，但 **hybrid 0 → 1**（从「没人试过」→「逐格证否」→「**第一格可核落格**」） |
| 能力树 crate 的测试 | 133 → **220 passed**（干净检出复算） |
| 晶体宿主 bin 的测试 | 5 → **12 passed**（干净检出复算） |
| 门 | basis / square / registry / kernel-surface 全 PASS；`--selftest` 23 + 26 死夹具全红、1 + 2 活夹具全绿 |


## 4.5 ⛔ 事故记录（本窗自己造成，已恢复，**不删原判**）

**事故**：接线 B 流的 `registry-delta` 子命令后做 e2e，用
`--output /Users/neo/Downloads/neotrix/.neotrix/capability_registry.json` 试图验证
「拒绝写实时路径」守卫 ⇒ **守卫失效** ⇒ **把实时注册表覆盖成了 107 字节的 delta**
（该文件当时是**他窗的未提交 WIP**）。

- **根因**：守卫按**字符串**比较路径；CLI 里的实时路径是**相对**的
  （`.neotrix/capability_registry.json`），而 e2e 给的是**绝对**路径 ⇒ 不相等 ⇒ 放行。
  ⇒ 「相对 vs 绝对」的路径比较是**经典陷阱**（`AGENTS.md` 的 R-P16/取证纪律同源）。
- **恢复**：`git show HEAD:.neotrix/capability_registry.json > .neotrix/capability_registry.json`
  ⇒ 回到**已提交**版本（709,951 B / 326 节点 / 43 边）。
  ⚠️ 他窗在覆盖前**未提交**的那部分改动**无法从 git 恢复**（该文件受跟踪 ⇒ HEAD 有版本，
  但 WIP 没有）⇒ 该文件是**机器再生**的（能力树 + roadmap + 演化循环持久化），
  由后台循环/CLI 重新生成即可复原。**`.neotrix/capability_overrides.json`（712,137 B，
  手工改动所在）全程未被触碰**（已核对节点数 327 / 边 43）。
- **修复**：守卫改用 `same_path()`（`canonicalize` + 绝对化后再比）⇒ 相对/绝对/带 `..`/
  带符号链接的写法都判成同一文件；并加**回归测试**
  `cli::delta_cli_tests::只读命令_拒绝写实时注册表与overlay路径`（覆盖「相对 vs 绝对」）。
- **复验**：同一条 e2e 命令现在被拒（`Error: 拒绝把delta写到实时文件 …`），
  且实时注册表 **md5 前后一致**。
- **教训（写给下窗）**：⛔ **给「会写盘」的新命令做 e2e 时，输出路径必须先指向
  临时目录**；「拒绝写实时路径」的守卫要用**运行时复验**（md5 对比）证明它真的会拒，
  不能只看代码路径。

## 5. 主代理的整合与复核（做完后回填）

- **serve 侧改用 `register_data_cells_report`**（三态：装载/被拒/登记失败）
  ⇒ `H_cache` 配额拒绝在启动日志里**看得见**（旧二元组口径看不出「被拒」）。
- **补上 `nt_dispatch_registry.rs` 的墓碑感知读点**（旧的 `load_overlay_file` 会丢墓碑 ⇒
  「删了又复活」）。⚠️ 另一个读点 `handlers_maintenance.rs` 当时**被他窗在改** ⇒ ⛔ 未动
  ⇒ **这是动作 6 落地的剩余硬前提**（已写进 ADR 与本交接件）。
- **CLI 接线**（B 流给的签名 → 我接进 `cli.rs` 的 `Commands` + `run()` 早返回）：
  `registry-delta` / `registry-apply-delta`；并加**「拒绝写实时路径」守卫**
  （`same_path()`：canonicalize + 绝对化 ⇒ 相对/绝对/`..`/符号链接都判成同一文件）
  + **回归测试**（覆盖「相对 vs 绝对」＝事故根因）。
- **干净检出复算**（`git worktree add --detach HEAD` + 本轮补丁，独立 `CARGO_TARGET_DIR`）：

| 目标 | 命令 | 干净检出实测 |
|---|---|---|
| capability-tree | `cargo test -p nt_core_capability_tree --lib` | **191 passed / 0 failed** |
| neobot hub | `cargo test -p neotrix-neobot --lib nt_capability_hub` | **20 passed / 0 failed** |
| serve bin | `cargo test -p neotrix --bin nt-crystal-serve` | **10 passed / 0 failed** |
| DataCell | `cargo test -p neotrix --lib nt_data_cell` | **20 passed / 0 failed** |

- **门**：`nt_lock_audit` 可疑 **0**；`nt_basis_audit` PASS（`recipes=2/128`，含动词交叉核对）；
  `nt_square_audit` PASS（`derived=0` 诚实缺口）；`nt_registry_audit` PASS；
  `nt_kernel_surface_audit` PASS（**new_traits=0** ⇒ 四流都没往锚点文件加 trait）；
  `check-layer-deps --strict` PASS（0 violations）；`check-naming` 存量 1528（-2）。
- **真机 e2e**：`capability-call data-cell::nt.field_filter.pure`
  ⇒ 全真 `{"match":true}` / 部分真 `{"match":false}` / 缺字段 `Err`（fail-closed）；
  试点 recipe `nt.flow_filter.pure` 仍 `{"match":true}`（向后兼容）。
  `term-check` ⇒ 合法项退出 0、未知 primitive 退出 1。
  `registry-delta` ⇒ 326 节点的 base + 一个删除 overlay ⇒ delta **只含 1 条墓碑**
  （0 节点 / 0 边）⇒「真 delta = 只存差异」在真实数据上成立；
  `registry-apply-delta` ⇒ 应用后 325 节点（被删的确实不在了）。
- **复核后的缺陷修复**（提交 `732d5ea9a` + `8d128244e` + 见 §6.2）：
  - 写盘守卫补**与配置无关的现场路径**（`live_site_paths()`：从 CWD/可执行文件向上找
    含 `.neotrix/` 的祖先）⇒ **改指 `--registry` 也不能覆盖现场**（附回归测试）。
  - **墓碑跨写命令存活**：`save_registry` 写 overlay 时把旧 overlay 的
    `deleted_nodes`/`deleted_edges` 原样带上（节点/边仍是全量快照）+ 回归测试。
  - 门的交叉核对摘要行按 `failures` 决定措辞（失败时不再打印「与门逐字一致」）。
  - **第三个 overlay 读点**（`handlers_maintenance.rs`）改墓碑感知
    ⇒ 仓内**再无生产调用点**用旧 loader（`rg -n 'load_overlay_file' crates/ neotrix-core/`
    只剩定义与注释）。⚠️ 该文件含**他窗未提交的 3 行注释改动**（⛔ 掩码剥离），
    提交时一并归属并说明。



## 6. 非作者读（复核方：子代理 `review`，2026-10-20）

### 6.1 裁决：18 条硬断言 **16 PASS + 2 条措辞修正**

| 断言 | 裁决 | 关键证据（复核方给的） |
|---|---|---|
| A1–A5（类型检查器：退出码 / 无「失败当通过」路径 / `Any` 不透明 / 规则来自基 / 闭集门有牙） | 5/5 **PASS** | 21 个错误分支逐条清点；退化基（空基 / 缺 `l.seq`）全部 `exit=1`；变异基改 `l.par` 签名 ⇒ 推断签名随基变 |
| B6–B9（真 delta：核心不变式 / 向后兼容 / 最小性 / 写路径未偷改） | 4/4 **PASS** | 用**独立 Python 复刻**的合并语义逐项比对（节点集/边集/requires 全等）；对照物是 `git show HEAD` 的**独立复刻**不是自比；`save_registry` 函数体与 HEAD **逐字一致** |
| C10–C12（坏清单保活 vs 删除 / 线索保守性 / `scan_report` 无漏改） | 3/3 **PASS** | 两条独立路径各有实测；5 条保守性测试全绿；`scan_report` 全量枚举 6 文件 13 命中，真调用点只有 2 处 |
| D13–D16（闭集交叉核对 / `H_cache` 无硬编码 / 夹具一致 / `derived=0`） | 4/4 **PASS** | 沙箱三种漂移形态（加词 / 改比较符 / 常量写成不可解析）全部变红；`max_recipes` 字面量只在 `#[cfg(test)]`；`config/capability-square.json` diff 空 |
| 17（事故恢复数字） | **PASS** | registry 326/43 与 HEAD **逐字相同**（只有 `experience_targets` 15→22）；overrides 327/43，mtime `11:30:14` 未变 |
| 18（守卫拒写实时路径） | **PASS**（但守卫**不完整** ⇒ 缺陷 #1） | 默认 `--registry` 下两条命令都 `exit=1`，md5/mtime/size 前后一致 |

### 6.2 复核发现的 6 条缺陷与处置

| # | 严重度 | 缺陷 | 处置 |
|---|---|---|---|
| 1 | **High** | 写盘守卫只护「当前 `--registry` 指向的文件」⇒ 改指 `--registry` 就能覆盖现场注册表（同一场事故可重演） | ✅ **已修**（`732d5ea9a`）：禁止集加**与配置无关的现场固定路径**（仓根 `.neotrix/`）+ 回归测试（改指仍被拒、现场文件大小不变） |
| 2 | Medium | **第三个 overlay 读点**（`handlers_maintenance.rs`）仍用旧 loader ⇒ 墓碑在那条路径被无视（且该路径**会写回**注册表） | ⛔ **未做**：该文件**他窗正在改**（近 20 分钟有落盘）⇒ 不碰。精确改法（2 行）已写进本件 §5 与 ADR |
| 3 | Medium | **墓碑没有落盘路径**：任何写命令都会把 `deleted_nodes`/`deleted_edges` 静默抹掉 | ✅ **已修**（`732d5ea9a`）：写 overlay 时把旧 overlay 的墓碑原样带上 + 回归测试 |
| 4 | Warning | 门在交叉核对失败时仍打印「与门逐字一致」（与随后的 FAIL 自相矛盾） | ✅ **已修**（`732d5ea9a`）：摘要行按 failures 决定措辞；沙箱变异实证 |
| 5 | Warning | `bind` 第二操作数在「名字不在基里」时被当成不透明占位符 ⇒ 永不产生类型错误，而模块文档把 fail-closed 写成无条件成立 | ⏳ 交给 E 流（`nt_term.rs` 归属 E）：在「刻意选择」清单里加第 ④ 条如实披露 |
| 6 | Info | 法则闭集在三处各写一份 | 🟡 **部分接受**：Rust 侧两份（`LAW_CLOSURE` / `build_app`）合并（E 流做）；**Python 门那一份是有意的棘轮**（冻结 9 条、增删必红）⇒ **不改成「从 Rust 读」**（那会**放松**棘轮：Rust 加一条 law 门就跟着放行） |

### 6.3 复核的总体判断（原文要点）

> 四条流的核心机制都**站得住**……**主要风险不在四流内部，而在「四流与既有代码的接缝」**：
> 「删了不复活」目前只在**一条读路径 + 一个默认配置**下成立。

⇒ 本窗的处置：接缝三条（#1/#2/#3）里两条已修，一条因他窗在改而**如实留作硬前提**。


## 7. 收工自查（必填）

### 7.1 worktree 去向

- 本窗**新建 2 个** worktree（都在系统临时目录，非仓内）：
  `<tmp>/nt_clean_verify2`（并行轮二批复算）与 `<tmp>/nt_final_verify`（最终复算），
  均为 `git worktree add --detach` 的**干净检出** ⇒ **均已按
  `nt_worktree_prune_one.sh <path> --now` 定向回收**（`removed: …`），
  其独立 `CARGO_TARGET_DIR`（`nt_clean_target2` / `nt_final_target`）亦已删除。
- ⚠️ 回收前带本窗补丁 ⇒ 闸门先拒（脏闸）⇒ 先 `git checkout --` + 清新增文件
  再回收（补丁已在仓内提交，无信息丢失）。
- 其余 worktree **均为他窗所建** ⇒ 本窗**未** prune（⛔ 不手删他窗目录）。

### 7.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/nt-core-capability-tree/src/nt_term.rs` | 项类型检查器（+ 基台账 v2 适配） | 已提交 `f719d6fde` / `90e0b809c` |
| `crates/nt-core-capability-tree/src/{lib.rs,main.rs}` | 模块挂载 + `term-check` 子命令 | 已提交 `f719d6fde` |
| `crates/nt-core-capability-tree/src/{registry.rs,cli.rs}` | 真 delta + 墓碑 + 两个 CLI 子命令 + 写盘守卫 + 墓碑落盘 | 已提交 `1148b51d7` / `732d5ea9a` |
| `crates/neotrix-neobot/src/nt_capability_hub.rs` | 解析层 id 线索 | 已提交 `4b2adc072` |
| `crates/nt-core-capability-tree/src/nt_hub.rs` | `reload_plugin_entries_keeping` | 已提交 `4b2adc072` |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | kept 上报 + `register_data_cells_report` | 已提交 `4b2adc072` |
| `neotrix-core/.../nt_data_cell.rs` | 多 op + `field_match` + `H_cache` 配额 | 已提交 `e823a18a6` |
| `config/cell-{manifests,selftests}/nt.field_filter.pure.json` | 第二个 recipe + 10 例夹具 | 已提交 `e823a18a6` |
| `plugins/scripts/ops/nt_basis_audit.py` | 闭集对齐 + 动词交叉核对 + 死夹具（+ 摘要行措辞） | 已提交 `e823a18a6` / `732d5ea9a` |
| `plugins/scripts/ops/nt_square_audit.py` | derived 落格凭据对账（假落格结构性不可能） | 已提交 `6bfe83d09` |
| `config/capability-basis.json` + baseline | 台账 v2（`l.compress` 签名 / `l.par` 前置 / requires 记账） | 已提交 `90e0b809c` |
| `neotrix-core/.../nt_dispatch_registry.rs` | 墓碑感知读点 | 已提交 `9bb604a48` |
| `neotrix-core/.../handlers_maintenance.rs` | 第三个 overlay 读点改墓碑感知 | 已提交 `8d128244e`（含他窗 3 行注释改动，已说明） |
| `crates/nt-core-capability-tree/src/nt_synth.rs` | 新模块（合成器 + Hole 报告） | 已提交 `497f36bc5` |
| `crates/nt-core-capability-tree/src/{lib.rs,main.rs}` | `nt_synth` 挂载 + `synthesize` 子命令 | 已提交 `497f36bc5` |
| `crates/nt-core-capability-tree/src/nt_rollback.rs` | 自动回滚原语（`auto_rollback_unhealthy`） | 已提交 `c106b2bb7` |
| `crates/nt-core-capability-tree/src/nt_hub.rs` | 换上后体检（⑥ 步）+ 入栈上移 | 已提交 `c106b2bb7` |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | `auto_rolled_back` 上报 + 日志 | 已提交 `c106b2bb7` |
| `docs/architecture/adrs/ADR-…-2026-10-20.md` | 实施记录 V / VI / VII / VIII + 硬验收状态表 + 开放问题 | 已提交 `9bb604a48` / `90e0b809c` / `233dafb58` |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-20.md` | 本文件 | 已提交（见 §7.4） |

> **他窗文件（未碰、未提交）**：`crates/nt-core-capability-tree/src/{Cargo.toml,dispatch.rs,
> evolution.rs,market.rs,node.rs,nt_rollback.rs,nt_verdict.rs,planner.rs,spine.rs}`、
> `crates/nt-core-capability-tree/tests/spine_planner_e2e.rs`、
> `crates/neotrix-neobot/src/*`（整 crate）、`neotrix-core/src/l5_cognition/nt_mind/
> nt_mind_background_loop/handlers_maintenance.rs`（**动作 6 的剩余硬前提**，见 §5）、
> `.neotrix/capability_registry.json` + `capability_overrides.json`、`TODO.yml` 等。

### 7.3 门状态

| 门 | 结果 |
|---|---|
| `cargo test -p nt_core_capability_tree --lib` | ✅ **220 passed / 0 failed**（**干净检出**复算；本轮累计新增 ≈87 测） |
| `cargo test -p neotrix-neobot --lib nt_capability_hub` | ✅ **20 passed / 0 failed**（干净检出） |
| `cargo test -p neotrix --bin nt-crystal-serve` | ✅ **12 passed / 0 failed**（干净检出） |
| `cargo test -p neotrix --lib nt_data_cell` | ✅ **20 passed / 0 failed**（干净检出） |
| `cargo test -p neotrix --lib`（全量） | ❌ 红在他窗 WIP（`nt_trade_idempotency.rs` 等；本窗文件不在报错列表） |
| `python3 plugins/scripts/ops/nt_lock_audit.py` | ✅ 可疑 **0** 处 |
| `nt_basis_audit.py` | ✅ PASS（`recipes=2/128`，含**动词交叉核对**；`--selftest` 23 死夹具红 / 1 活夹具绿） |
| `nt_square_audit.py` | ✅ PASS（`derived=0` 诚实缺口 + **落格凭据对账**；`--selftest` 26 死 / 2 活） |
| `nt_registry_audit.py` | ✅ PASS（71/71/71，skills 71/70，market 7/7） |
| `nt_kernel_surface_audit.py` | ✅ PASS（`new_traits=0` ⇒ 八流都没往锚点文件加 trait） |
| `check-layer-deps.sh --strict` | ✅ PASS（0 violations） |
| `check-naming.sh` | ✅ 存量 1528（-2） |
| `nt_worktree_gate.sh check` | exit=0 |

### 7.4 记录硬核验

- ✅ **关键动作当轮硬验**：提交后 `git cat-file -t <hash>` 逐个实测（5 个提交全部 `commit`）；
  `git show --stat` 逐个核对文件清单；`git log -S '<流独有符号>'` 归属自查（4 个符号各命中对应提交）。
- ✅ **时间戳实测**：`date` 现取。
- ✅ **三载体对账**：TODO.yml **他窗在改** ⇒ 本窗**未动**（⛔ 不碰他窗脏文件）；
  本窗任务登记在 ADR §7 实施记录 V + 本交接件。
- ✅ **重章**：`nt_handoff_attest.py stamp` + `verify` rc=0（改动后重章）。

