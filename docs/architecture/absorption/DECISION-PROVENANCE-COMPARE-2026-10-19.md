# DECISION-PROVENANCE-COMPARE-2026-10-19 —— semantica 决策图边型/字段级对照（TODO `decision-provenance-map` 验收）

> **任务**：TODO `decision-provenance-map`（来源 `ABSORPTION-USER-BATCH-10-2026-10-19.md` §2.5，窄化为「边型/先例检索增量对照」）。
> **验收对齐**：边型/字段级对照表；≥1 差异给出采用/拒绝理由（无采用则注明重评条件）。
> **纪律**：零代码改动 · 唯一新增文件（本档；编写时未提交，后经主窗会审入库）；BATCH-10 档 / TODO.yml / 他窗吸收档均未改动。
> **方法**：源侧 = **钉版** raw.githubusercontent.com 逐文件抓取（⛔ 未用匿名 API）；本仓侧 = file:line 实核 + 无截断枚举（命令/退出码见 §7）。
> **并行档说明**：同主题他窗材料（曾以 `ABSORPTION-DECISION-PROVENANCE-XREF-2026-10-19.md` 独立建档于 22:44，随后并入 `ABSORPTION-USER-BATCH-10-2026-10-19.md` §2.5 内嵌收口 `ac66164a2`，无独立存续档）为 README 级对照；本档独立完成**钉版实现级**复核 + 全字段级对照，并对「边型零命中」记载做粒度修正（§3）。两方向一致（无采用项）；本档未改动他档。**入库裁定（主窗，2026-10-19）**：保留为独立实现级伴生档入库；条目 `decision-provenance-map` 已由 `ac66164a2` 退场，本档不重复记账。

## §1 源钉版与取源记录

| 项 | 值 |
|---|---|
| 仓 | `semantica-agi/semantica` |
| 钉版 | `ca6c9f1918ad05e2bbaa4922fb32f34e2a508bb9`（与 BATCH-10 §0 一致；本档全部引文 = 钉版实测，非 main） |
| 许可 | **MIT**（复核：raw `LICENSE` 头 = `MIT License / Copyright (c) 2026 Semantica`，HTTP 200） |

取源文件（raw，全部 HTTP 200；落临时目录不提交）：

| 文件 | 行数 | SHA-256（前 12） | 用途 |
|---|---|---|---|
| `README.md` | 1687 | `cbef0515f3e1` | BATCH-10 两处行号断言的钉版复核 |
| `semantica/context/context_graph.py` | 5927 | `799e0cdb0ac1` | **实现级**复核（边型常量/别名/校验/检索/规则门） |
| `semantica/context/decision_models.py` | 424 | `bf9e12ace163` | `Decision` dataclass 字段全表 |
| `LICENSE` | 21 | `7650ef057660` | MIT 复核 |

### 1.1 README 断言 → 实现复核（两栏对账）

| 断言 | README（钉版） | 实现复核（钉版） |
|---|---|---|
| 边型三选一 `CAUSED/INFLUENCED/PRECEDENT_FOR` | L245-247、L321-322（原文 `# relationship_type must be one of CAUSED, INFLUENCED, or PRECEDENT_FOR`）✓ 实锤 | `_CAUSAL_EDGE_TYPES = ("CAUSED", "INFLUENCED", "PRECEDENT_FOR")`（context_graph.py:544）✓ |
| 别名归一（README 未写，实现在） | — | L551-558 别名表：`CAUSES→CAUSED` / `INFLUENCES→INFLUENCED` / `PRECEDES→PRECEDENT_FOR`；**存储恒为规范形** |
| `find_similar_decisions()` 先例检索 | L146、L208 ✓ | L5761 → `find_precedents_by_scenario`（L4559）：candidate 预筛（category/entity 索引）→ content_sim ×0.7 + structural_sim ×0.3（L4629）→ 阈值过滤（默认 0.5；包装层 min_similarity 默认 0.3） |
| 因果祖先/下游影响 | L145/L147、L209-210 | `trace_decision_chain`（L5817→`trace_decision_causality` L4791，max_depth 默认 5）· `analyze_decision_impact`（L5787→`analyze_decision_influence` L4643，max_depth 默认 3）✓ |
| 规则门 | L203-212 | `check_decision_rules`（L5841→`enforce_decision_policy` L4946）；默认规则 L4967-4970：`min_confidence 0.7` / `required_outcomes [approved, rejected, flagged]` / `required_metadata [decision_maker]` / `max_reasoning_length 10000` ✓ |

### 1.2 源侧关键语义（实读函数体）

- `add_causal_relationship(source, target, relationship_type)`（L3931 起）：类型先经别名表归一，非法 → `ValueError`（不静默）；两端必须存在且 `node_type == "decision"`（否则 warning + 返回 False）；重复边按 `(target, type)` 去重；边 `weight=1.0` + `metadata={"recorded_at": ...}`。
- `record_decision(category, scenario, reasoning, outcome, confidence, entities?, decision_maker?, metadata?, valid_from?, valid_until?, **kwargs)`（L4405）：全字段强制校验（category≤100 / scenario≤5000 / reasoning≤10000 / outcome≤1000 字符；confidence∈[0,1]；`id` 为保留字）。
- `find_precedents(decision_id)`（L4089）：按 `PRECEDENT_FOR`（含别名 `PRECEDES`）**边反查**先例。
- `find_precedents_by_scenario`（L4559）：「混合检索」= 内容相似（0.7）+ 图结构相似（0.3）。
- `Decision` dataclass 字段全表（decision_models.py:86-103）：`decision_id, category, scenario, reasoning, outcome, confidence, timestamp, decision_maker, reasoning_embedding?, node2vec_embedding?, valid_from?, valid_until?, metadata`。
- 快捷入口族：`add_decision_simple`（L5723）· `find_similar_decisions`（L5761）· `analyze_decision_impact`（L5787）· `trace_decision_chain`（L5817）· `check_decision_rules`（L5841）。

## §2 本仓现状清单（全部 file:line 实核）

### 2.1 PROV-O 决策溯源（前批深吸收主体；BATCH-10 §2.5 记载逐条复核）

`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_provenance.rs`（588 行）：

- 模块头 L1-2 自述「吸收自 semantica-agi/semantica (W3C PROV-O provenance: 决策是一等对象, 每个断言携带 provenance, 冲突标记而非静默覆盖)」✓
- `ProvActivity` L29-36：`Absorb/Curate/Supersede/Recommend/VisibilityGate/AbsorbSpecMerge`（`as_str` L39-48）
- `ProvenanceRecord` L53-71：`id/agent/activity: String/entity/evidence: Vec<String>/outcome/created_at/signature`
- 签名面（G16′）：`sign` L99 · `verify` L113 · HMAC L132-164 · 常量时间比较 L167 · `InjectionGuard` L185-233
- 写入/查询 API：`record_provenance` L246 · `query_provenance` L254-283（**精确等值过滤** agent/activity/entity L271-273 + 时间倒序；全表扫且有自注「若增长超阈值应迁移到独立表」L261-262）· `record_with_index` L286 · `query_provenance_verified` L304 · `audit_verified` L320 · `to_audit_json` L343
- 生产接线（**写侧**）：`kb_search.rs:625-639`（`KnowledgeBase::record_decision_provenance` 生产入口）· `kb_write.rs:195-208`（curation supersede 消费；evidence 塞 `[newer_id, "sim=…"]`，L204）· `tests.rs:66-129`（链路测试；L127 `assert_eq!(audit["prov"], "PROV-O")`）· `tests.rs:478`（「T0.1 / T0.3 / T0.4 接线测试（39 仓库吸收 Phase 0）」段头）
- **读侧消费点复核**（无截断）：`rg 'query_provenance|to_audit_json|audit_verified|record_provenance_signed'` 于 `*.rs` 全仓 + `crates/`、`src/bin` ⇒ 除模块自身外命中**仅 `tests.rs`**（L91/115/123/126）⇒ 「供审计回查（D14/D20）」现状 = **写侧已接、读侧待接**。

### 2.2 边型面已有物（语义等价层）

| 载体 | 定义（file:line） | 消费点 |
|---|---|---|
| `EdgeType::CausedBy` / `InferredFrom` | `nt_memory_kb/cognitive_graph.rs:36-42`（另有 Supersedes/Temporal/RelatedTo） | `trace_causal` L153-181（L176 同时认两型；2026-09-27 修复注 L172-174）· `reasoning_gaps` L184+；外部消费点：`rg CognitiveEventGraph` 命中仅自身 ⇒ 待接层面 |
| `RelationType::Causes` | `crates/neotrix-types/src/knowledge_access.rs:152`（as_str L201 / from_str L247） | `nt_memory_integration.rs:195`（knowledge_engine→KB 映射）· `nt_memory_seed.rs` · examples 多例 |
| `RelationType::Influenced` | 同表 L176（as_str L225 / from_str L271） | **词表级**：生产构造点未见（除 roundtrip 测试 `nt_memory_types.rs:368`） |
| `RelationType::PrerequisiteOf` / `InspiredBy` / `BeforeInTime` / `AfterInTime` | 同表 L153 / L162 / L156-157 | PrerequisiteOf 有 seed 构造点（`nt_memory_seed.rs:167/316/479`）；InspiredBy 有 ingester 构造点（`nt_resource_ingester.rs:509-549`）；时序二型词表级 |
| 单一事实源声明 | `nt_memory_types.rs:6`「D3 架构倒置…单一事实源在 core」re-export | — |
| `EdgeRelation`（含 `SimilarTo`） | `crates/neotrix-types/src/core/nt_core_graph.rs:14-20` | **真消费**：`persist.rs:118-119`（cosine > 0.3 ⇒ `SimilarTo` 边） |
| `knowledge_engine::RelationType`（重复枚举） | `l5_cognition/nt_mind/.../knowledge_engine/types.rs:114-124` | 经 `nt_memory_integration.rs:195-196` 映射进 KB |

### 2.3 决策对象面（第二载体）

- `l6_meta/nt_nexus/checkpoint.rs`：`Decision{id, description, reasoning, confidence, predecessor}` L26-33；`Checkpoint.causal_links`（「which previous checkpoints influenced this one」，L8/L63/L76）；`make_decision` L470 · `with_causal_link` L464 · 决策前驱链测试 L687-695。
- 消费点复核：`rg 'nt_nexus::checkpoint|CheckpointChain|to_experience_refs|with_causal_link'` ⇒ 除自身外零命中（他处命中均为 nt_mind/晶体核的**同名不同物**模块）⇒ **自守状态**。
- 邻近面（防误读）：`constitution_gate.rs:51` `DecisionRecord{ts_nanos, quality, allowed}`（治理自编辑环，cap 64）· `l5_cognition/nt_core_gate/nt_provenance.rs`（声明式溯源门，吸收自 HKUDS/Vibe-Trading）——均与 semantica 决策图无关。

### 2.4 Context Graph P14（前批吸收的 semantica 图面）

`nt_memory_kb/knowledge_storage.rs:337` 段头自述「吸收 semantica Context Graph + KG + 因果推理 + decision provenance」：

- `ContextGraphNode/Edge/ProvenanceStep` L345-370；`ContextGraph` L372；`connect(from,to,relation:&str,weight)` L390（**relation 是自由字符串，无枚举约束**）；`decision_context` L453（1 跳邻域切片）；`provenance_chain` L493（按 node **过滤**，非因果遍历）；`trace` L501；`ContextGraphSelfTest` L516（未注册进 `nt_core_self_test_integration` 清单；单测 L830-836 可跑）；测试段 L706-836。
- 消费点复核：`rg 'ContextGraph'` ⇒ **全部命中该文件自身** ⇒ **零生产外部消费点**。

### 2.5 先例/相似检索类比（`rg -i 'similar|precedent|prior|analog'` 于 `nt_memory_kb/` 及相关面）

| 机制 | 位置 | 与「先例检索」的关系 |
|---|---|---|
| `recall_similar`（cosine，superseded=0 过滤） | `nt_memory_agent_session.rs:146-192`；消费 `kb_agent.rs:183-191` | 机制最接近：相似召回；域 = agent session 条目 |
| `search_similar_nodes` / `search_similar` | `vector_adapter.rs:17` / `kb_vector.rs:19-31` | 向量近邻；域 = 节点 |
| KB 语义/混合检索 | `kb_search.rs:22/L503+`（`hybrid_search` L615 附近） | 域 = 知识节点 |
| `SimilarTo` 超图边 | `nt_core_graph.rs:16` + `persist.rs:110-119` | 域 = bank 记忆 |
| 写后冲突检测（token 预筛 + bow_sim + 极性，T0.3） | `nt_memory_curation.rs:119/274`（L271 引 semantica「冲突标记而非静默覆盖」）+ `apply_supersede` L177/L229（`supersedes` 证据链） | **写路径的「先例对照」**：最接近"查历史同类再行动"；目的 = 冲突标记，非先例咨询 |
| MMR 多样性 / 邻接缓存 | `nt_memory_diversity.rs:45` / `nt_memory_search/nt_cache.rs:20` | 排序/缓存，非先例 |

⛔ **共同缺口**：以上全部**不覆盖 `provenance` 决策记录**——`query_provenance` 仅精确等值过滤 + 时间倒序（§2.1），逐条全表读。

## §3「CAUSED/INFLUENCED/PRECEDENT_FOR 本仓零命中」记载的无截断复核

| # | 命令（无截断、未吞 stderr） | 实测 | 退出码 |
|---|---|---|---|
| 1 | `rg -n -g '!target' 'CAUSED\|INFLUENCED\|PRECEDENT_FOR' .` | 命中 **2 行 / 2 文件**：`TODO.yml:287`、`ABSORPTION-USER-BATCH-10-2026-10-19.md:83`——均为**文档自指**；`.rs` 面 **0** | 0 |
| 2 | `rg -n -i -g '!target' 'caused\|influenced\|precedent_for' .` | **55 行 / 19 文件**（含 JSON 语料与文档）；`*.rs` 面 **14 行**，含语义等价标识符 `CausedBy`（cognitive_graph.rs:37）、`Influenced`（knowledge_access.rs:176）等 | 0 |
| 3 | `rg -n -i -g '*.rs' -g '!target' 'precedent' .` | **0 命中** | 1 |

**结论（粒度化修正）**：BATCH-10 与并行 XREF 档的「零命中 / 未取证到」在**全大写 token 粒度**成立（代码面 0，唯 2 处文档自指）；但**语义粒度不成立**——CAUSED/INFLUENCED 已有等价物（§2.2 三载体）；**PRECEDENT_FOR/先例语义在代码面大小写均真缺失**（命令 3，此点两档一致）。⚠️ 本条为书面细化，BATCH-10 原档未改动。

## §4 对照表（TODO 验收物）

### 4.1 边型级

| # | semantica 侧（钉版） | 本仓侧（file:line） | 判定 |
|---|---|---|---|
| E1 | `CAUSED`（L544；L246 用例） | `EdgeType::CausedBy`（cognitive_graph.rs:37，消费 L176）+ `RelationType::Causes`（knowledge_access.rs:152；消费 integration:195 等） | **已有**（双载体：事件级 + 知识级；命名/载体不同） |
| E2 | `INFLUENCED`（L544；L247） | `RelationType::Influenced`（knowledge_access.rs:176；as_str L225 / from_str L271；roundtrip 测试 nt_memory_types.rs:368） | **已有（词表级）**——无生产构造实例 |
| E3 | `PRECEDENT_FOR`（L544、L322；别名 `PRECEDES` L556） | 无。最近邻均≠：`PrerequisiteOf`（先决条件，L153）· `SimilarTo`（相似，nt_core_graph.rs:16）· `BeforeInTime/AfterInTime`（时序，L156-157） | **缺失** |
| E4 | 边载体 = 决策节点（`node_type=="decision"` 强校验；重复边去重） | 决策间**无边层**：ProvenanceRecord 间无指针，`evidence` 为裸 `Vec<String>`（L63）；P14 `connect` 自由串但零消费（knowledge_storage.rs:390）；KB edges 只连知识节点 | **缺失（结构前置）** |
| E5 | `find_precedents`（按 PRECEDENT_FOR 边反查，L4089） | 无对应查询 | **缺失** |
| E6 | `find_similar_decisions`（L5761→L4559，0.7 content + 0.3 structural） | 相似检索机制已具备（§2.5 六处），但**决策域零覆盖** | **缺失（机制可复用）** |

### 4.2 字段级（semantica `Decision`（decision_models.py:90-102）vs 本仓两载体）

| semantica 字段 | `ProvenanceRecord`（nt_memory_provenance.rs:53-71） | `checkpoint::Decision`（checkpoint.rs:26-33） | 判定 |
|---|---|---|---|
| decision_id | `id` ✓ | `id` ✓ | 已有 |
| category | ✗（`activity` 枚举近义） | ✗ | 缺失 |
| scenario | ✗ | 半（`description`） | 缺失（可映射） |
| reasoning | 半（`evidence: Vec<String>` 依据列表，非自由文本） | ✓ `reasoning: String` | 分载体 |
| outcome | ✓ `outcome` | ✗（`description` 近义） | 分载体 |
| confidence（0..1 强制） | ✗（supersede 场景塞 `"sim=…"` 字符串进 evidence，kb_write.rs:204） | ✓ `confidence: f64` | 分载体（⚠️ 无机器可读门） |
| decision_maker | ✓ `agent` | 半（`Checkpoint.agent_id`） | 已有 |
| timestamp | ✓ `created_at` | 半（`Checkpoint.timestamp`） | 已有 |
| entities | 半（单数 `entity`） | ✗ | 可映射 |
| metadata | ✗（平铺字段） | ✗ | 缺失 |
| valid_from / valid_until | ✗ | ✗ | 缺失 |
| reasoning_embedding / node2vec | ✗ | ✗ | 缺失（先例检索前置） |
| predecessor / 因果边 | ✗ | ✓ `predecessor` L31 + `causal_links` L63（测试 L687） | checkpoint 独有 |
| 签名（本仓独有） | ✓ `signature`（HMAC，G16′） | ✗ | **超集——本仓增量** |
| 规则门（enforce_decision_policy L4967-4970） | ✗（他域类比：curation 冲突标记 / admission gate / nt_jev） | ✗ | 缺失 |

## §5 差异裁决（验收核心）

### 裁决 1（E1/E2，已有 → 不动作）
**CAUSED/INFLUENCED 不新增枚举、不改名。**
理由：① 语义已覆盖且是活路径（`CausedBy` 有 2026-09-27 修复史；`Causes` 有集成映射与多处构造点）；② 本仓载体（事件/知识节点）≠ semantica 载体（决策节点），照搬大写 token 只会新增第四套命名而无新语义（仓内已有重复类型教训，`DIR-AUDIT-2026-09-27.md` 记 8 类）；③ `RelationType` 的 as_str/from_str 是序列化 **wire format**（roundtrip 测试 + DB 存量），改名 = 数据迁移 + 全量测试改动，零行为收益。
**重评条件**：出现决策级图消费者（见裁决 2 条件 a/b）时，在**既有枚举内映射**（Causes/Influenced），不新建 token。

### 裁决 2（E3+E5+E6，缺失 → 拒绝（暂缓实现）；主裁决）
**PRECEDENT_FOR 边型与 `find_similar_decisions` 先例检索：暂不实现（合并立项）。**
理由：① **结构前置缺失**：决策间无边层——ProvenanceRecord 无跨记录指针、P14 `connect` 虽可承载自由字符串但零生产消费、KB edges 无「决策节点」概念；② **零消费者**：全仓无 trace/impact/先例咨询调用点（§2.1 读侧仅测试；§2.3/§2.4 两图面自守）——再造先例检索 = 复制一个同样无消费方的层（教训：零读点≠能力已建成；防「以后变永不」）；③ **机制原料已备**（cosine recall/向量面/`SimilarTo`/写路径冲突对照，§2.5），缺的只是「决策记录进检索域」——先建机制不如先到场景；④ 最小改动原则（需要存在吗——当前证据答「无」）。
**重评条件（任一触发即回访，写死）**：(a) 首个真实消费场景出现——如 curation supersede 前「查同类历史 supersede 决策防重蹈覆辙」被需要；(b) 审计面（D14/D20）要求决策间因果链（`trace_decision_chain` / `analyze_decision_impact` 类比）；(c) provenance 记录数逼近 `query_provenance` 自注阈值、必须迁独立表/检索面（nt_memory_provenance.rs:261-262）。
**届时最小切片预案（钉版）**：边型落 P14 `connect()` **自由 relation 字符串**（零枚举改动）；先例检索复用 kb 向量面给决策记录加 embedding；边型名采用 semantica 规范形三值（含别名归一）。触发时按钉版 `ca6c9f19` 重取源（NTS-B10 逐条熔炼）。

### 裁决 3（4.2 confidence 行，缺失 → 拒绝（暂缓））
**ProvenanceRecord 暂不加 `confidence` 字段。**
理由：无消费方——本仓无决策规则门（`check_decision_rules` 类比不存在），`min_confidence 0.7` 这类门无对象；且现有 `"sim=…"` 字符串被测试依赖（tests.rs 断言 evidence 内容），字段化需先有机器消费方。
**重评条件**：随裁决 2 切片一并引入（serde 兼容：`Option<f64>` + `#[serde(default)]`）；或审计门首次要求机器可读置信度时。

### 裁决 4（E4 边载体，缺失 → 拒绝（暂缓））
**不建「决策节点 + 决策间边」图结构。**
理由：三类比（cognitive_graph 事件因果 / checkpoint 前驱链 / P14 provenance_chain 平过滤）中前二为自守层、后者非遍历；裁决 2(a)(b) 触发前该结构无消费者。
**重评条件**：同裁决 2 (a)(b)。

### 注记 N1（语义漂移警告）
⛔ **`PrerequisiteOf` ≠ `PRECEDENT_FOR`**：先决条件（前置依赖，已被 seed 用于知识前置关系，`nt_memory_seed.rs:167/316/479`）与"可援引的同类先例"是两种事实；同理 `BeforeInTime`（通用时序）≠ semantica 把 `PRECEDES` 收编后的决策先例语义。未来对接若为省事拿这两个旧词表成员代填 ⇒ 语义污染。**异名同物要映射，近名异物必须拒绝。**

### 注记 N2（防误读）
`rg -i 'provenance'` 面另有：`nt_core_gate/nt_provenance.rs`（声明式溯源门，Vibe-Trading 血统）、`constitution_gate.rs:51` `DecisionRecord`（治理环）、`nt_memory_historian` 的 `provenance_gap`（史料缺口）——**同名/近名不同物**，勿并入本对照。

## §6 结论

- **真增量裁决**：3 边型中 2 个（CAUSED/INFLUENCED）**已有语义等价物（不动作）**；PRECEDENT_FOR + 先例检索（连带 confidence 字段、决策间边层）在「结构前置缺失 + 零消费者」下**全部拒绝（暂缓）**，以裁决 2 的三个重评条件钉住回访点，并附零枚举改动的最小切片预案。
- **对记载的书面细化**：§3——「rg 零命中」应陈述为「全大写 token 粒度成立；语义粒度已有等价物（§4.1 E1/E2）」，唯 PRECEDENT_FOR 真缺失。建议 TODO 条目备注引用本档（TODO.yml 本窗未动）。
- **不做清单**（防漂移）：不新增枚举变体 / 不改名 / 不动 provenance 读写路径 / 不建决策图与先例检索 / 不把 `PrerequisiteOf`、`BeforeInTime` 当 `PRECEDENT_FOR` 用。

## §7 取证附录（复跑命令与退出码，2026-10-19 本窗实跑）

源侧抓取（临时目录，不提交；URL 前缀 `https://raw.githubusercontent.com/semantica-agi/semantica/ca6c9f1918ad05e2bbaa4922fb32f34e2a508bb9/`）：

```
README.md · semantica/context/context_graph.py · semantica/context/decision_models.py · LICENSE   （均 curl -f，HTTP 200）
```

本仓侧（工作目录 `/Users/neo/Downloads/neotrix`）：

```
§3 命令 1/2/3                                          → 2行/2文件（rc=0）· 55行/19文件（rc=0）· 0行（rc=1）
rg -n 'CausedBy' -g '*.rs' .                           → 3 命中（cognitive_graph.rs:37/173/176）
rg -n 'RelationType::Influenced' -g '*.rs' .           → 3 命中（knowledge_access.rs:225/271 + nt_memory_types.rs:368）
rg -n 'ContextGraph' -g '*.rs' .                       → 全部命中 knowledge_storage.rs 自身（零外部消费）
rg -n 'nt_nexus::checkpoint|CheckpointChain|to_experience_refs|with_causal_link' -g '*.rs' .
                                                       → 除 checkpoint.rs 自身外零命中
rg -n 'query_provenance|to_audit_json|audit_verified' -g '*.rs' .
                                                       → 模块自身 + tests.rs（L91/115/123/126）
```

**局限/不确定点**：① `find_precedents_by_scenario` 的相似度内部实现（embedding 生成 / `use_semantic_search` 降级路径）未逐行展开，仅核到合成公式（0.7/0.3）与阈值（0.5/0.3）；② 本仓行号基于 2026-10-19 工作树实读，共享树他窗改动相关文件后需重跑附录命令；③ TODO.yml 状态更新由主窗执行，本档未动。


## 证据

- 落点：neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_provenance.rs:1
- 落点：crates/neotrix-types/src/knowledge_access.rs:1
- 落点：crates/neotrix-types/src/core/nt_core_graph.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
