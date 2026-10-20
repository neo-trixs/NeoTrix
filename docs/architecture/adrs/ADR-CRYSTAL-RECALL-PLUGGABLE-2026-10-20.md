# ADR：晶体记忆的「检索可插拔」，而**不是**「存储可插拔」

- 状态：**建议**（2026-10-20 提出；未获主人确认前**不实现存储层改动**）
- 日期：2026-10-20
- 前置实证：`docs/architecture/absorption/BLOCKERS-2026-10-20.md`（阻塞点与熵分析）·
  `docs/architecture/absorption/ABSORPTION-AI-COMPANION-MECHANISMS-2026-10-20.md` §1.1（小智 5 个记忆后端）
- 正典指针：`AGENTS.md`（ponytail Ladder ②「仓内已有吗」/⑤「已装依赖有吗」）·
  `ADR-RUST-PYTHON-SEAM-2026-10-15.md` §3（新 bin 门槛：≥2 生产调用方证据）·
  `RUST-STANDARDS.md §17.11`（取证粒度 R-GRAN）

## 1. 上下文（只写判据，不抄快照）

1. 小智服务端（MIT, 10.9k★）把记忆做成 **provider**，有 **5 个实现**：
   `mem0ai`（外部 Mem0）· `mem_local_short`（本地短期）· `mem_report_only`（只报告不记忆）·
   `nomem`（不记忆）· `powermem`。
2. mem0（Apache-2.0, 67.5k★）/ cognee（Apache-2.0, 32.6k★）/ letta（Apache-2.0, 25.2k★）
   都在把「记忆层」做成可换的实现。
3. 本仓晶体记忆**写死一套**：`CrystalConsciousness.memories`（`HashMap<String, Memory>`）
   + `crystal.json` / `cocoons.json` 持久化。
4. 本轮实测到的真痛点**不是存储**，是**检索**：
   晶体的 `recall(domain, memory_type, limit)` 要求**事先知道域** ⇒ 检索被"域"卡死；
   而外部输入（抖音/浏览器）的领域标签成了寻址前提 ⇒ 这正是 BLOCKERS 文档里 E4「语义熵」的根。
5. 仓内**已有**两个可复用的检索实现：基座 SQLite **FTS5**（`nt_core_kb_primitives.rs` 的 `nodes_fts`）
   与 `cocoons.rs::recall`（子串匹配 + 强度/热度排序）。基座**已有** FTS5 ⇒ Ladder ②命中。

## 2. 决策

**分两层拆开，只把「召回/检索」做成可插拔；「存储」保持单一事实源不动。**

| 层 | 决策 | 理由 |
|---|---|---|
| **存储层** | ❌ **不**可插拔（晶体本地记忆 = 唯一事实源） | ① 改它 ⇒ `crystal.json` / `cocoons.json` 格式变 ⇒ 向后兼容风险（`AGENTS.md` 明列「旧快照缺 default ⇒ 静默空盘」的教训）② 收益（换一种存法）与成本（格式迁移）不成比例 ③ 本仓痛点在检索不在存储 |
| **检索层** | ✅ 可插拔，**先 2 个实现** | ① 检索策略不影响持久化格式 ⇒ 零兼容债 ② Ladder ②：基座已有 FTS5 ② Ladder ⑤：`sqlite-vec`（Apache-2.0, 8.2k★）可装 ③ 一个 trait + 2 个实现 = 可证伪、可对比 |
| **外部服务型后端**（mem0 / powermem / 独立搜索引擎） | ⛔ **暂不接** | ① 会引入**外部依赖**（进程/服务/账号）—— 与本轮「消解 E1/E2/E3 熵」的方向**相反** ② `ADR-RUST-PYTHON-SEAM` §3.2 的门槛精神：没有 ≥2 生产调用方证据不引 |

### 2.1 检索后端 trait（草案，未实现）

```rust
/// 晶体召回后端 —— 「问自己」的检索策略。
pub trait NtRecallBackend {
    /// 自由文本检索：返回按相关度降序的命中。
    fn search(&self, query: &str, limit: usize) -> Vec<NtSearchHit>;
    /// 领域 + 类型过滤召回（保留 `recall()` 的既有语义）。
    fn recall(&self, domain: &str, memory_type: Option<MemoryType>, limit: usize) -> Vec<NtSearchHit>;
}
```

实现规划：

| 实现 | 形态 | 何时用 | 状态 |
|---|---|---|---|
| `NtInMemoryBm25` | 纯 Rust，BM25 + CJK bigram，**零依赖零外部** | 默认；语料 ≲ 10 万条 | ✅ **本窗已落地**（`CrystalConsciousness::search`） |
| `NtKbFts5` | 委托基座 `nodes_fts`（SQLite FTS5） | 语料 ≫ 10 万条，或需要跨进程共享 | 📋 下窗 |
| `NtSqliteVec` | `sqlite-vec` 扩展，向量检索 | 需要语义召回（近义而非字面） | 📋 ledger（需 ≥2 生产调用方证据） |

### 2.2 检索层的**不变式**（任何后端都必须满足）

1. **不联网**：后端不得发起外部请求（否则把 E1/E2/E3 熵又请回来）。
2. **过期记忆不参与**：保鲜期到期 ⇒ 不在当前意识里 ⇒ 任何后端都不得返回它。
3. **检索即被想起**：命中后刷新 `last_accessed` / `access_count` ⇒ 与 `decay()` 的基准一致。
4. **可观测**：返回空必须能区分「没命中」与「后端不可用」⇒ 后端错误**不得**静默降级成空结果
   （本轮抖音「200 空体」同型病；`BLOCKERS-2026-10-20.md` §2 E2）。

## 3. 被拒选项（各一行 + 改判条件）

| 候选 | 裁决 | 改判条件 |
|---|---|---|
| **存储可插拔**（照搬小智 5 后端） | **不取**：改持久化格式 ⇒ 向后兼容风险；本仓痛点在检索 | ① 出现「晶体记忆需跨进程/跨机共享」② 单进程内存装不下语料（> 10^7 条）③ `crystal.json` 出现有格式版本化机制 —— 三者任一成立即重议 |
| **直接引 Meilisearch / Typesense** | **不取**：独立服务 ⇒ 引入进程/运维/许可（Typesense GPL-3.0） | 出现 ≥2 个真实调用方需要「跨进程共享索引」 |
| **直接引 mem0 / cognee 作为记忆层** | **不取**：它们是**外部服务/重运行时**；与「消解外部依赖熵」方向相反 | 出现必须跨系统共享**可写**记忆的场景（而非只读检索） |
| **向量检索先行**（sqlite-vec / embedding） | **不取（现在）**：需要 embedding 模型 ⇒ 引入重量级依赖与不确定性 | ① 字面检索实测召回不足（需给出漏检样本）② 已有本地 embedding 模型可离线调用 |
| **把 `recall()` 改名为 `search()`** | **不取**：既有 API 语义不同（前者按域+类型，后者自由文本）；改名是纯 churn | 真有混淆发生（给出调用点） |

## 4. 后果

- **正面**：检索面 = 晶体自己知道的全部 ⇒ 外部 app 熵（E1/E2/E3）归零；
  检索策略可换而**持久化格式不动** ⇒ 零向后兼容债；
  新后端 = 1 个 trait 实现 + 1 组对比测试 ⇒ 可证伪。
- **负面**：`CrystalConsciousness::search` 每次现算语料分词（O(总词数)）⇒ 语料大时需要下沉到 FTS5；
  trait 尚未引入（当前是具体方法）⇒ 「可插拔」目前是**规划**不是事实，本 ADR §2.1 明确标注未实现。
- **风险**：把「后端不可用」静默降级成「没命中」⇒ 已列入 §2.2 不变式 4；
  实测时须有「后端挂了 ⇒ 报错而不是空结果」的用例（**报 PASS 却结构上不可能失败**是本仓已记录过的坑）。

## 5. 验证计划（落地时必须满足）

1. `cargo test -p neotrix --lib`：现有 13+8 项晶体测试全绿，且**新增**：
   - 后端不可用 ⇒ **报错**（不是空结果）；
   - 过期记忆在任何后端都不返回；
   - 两个后端对同一查询给出**可解释的**排序差异（不是"都空"）。
2. `nt_video_digest.py --selftest` 保持 3/3（含变异证据：去掉守卫 ⇒ 见红）。
3. `nt_lock_audit.py` 可疑 0；`check-layer-deps.sh --strict` PASS。

## 6. 参考

- `docs/architecture/absorption/BLOCKERS-2026-10-20.md`
- `docs/architecture/absorption/ABSORPTION-AI-COMPANION-MECHANISMS-2026-10-20.md`
- `docs/architecture/absorption/DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md`
- `docs/architecture/adrs/ADR-RUST-PYTHON-SEAM-2026-10-15.md`（分工与接缝契约）
