# 零消费者死面台账 · 第一批逐条处置（2026-10-22）

> 范围：`docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv` 中 `disposition=pending-review` 的 **232 条**里，本批逐条开码处置 **24 条**。
> 台账补丁：`docs/architecture/misc/audit/zero-consumer-ledger-batch1-2026-10-22.tsv`（24 行，列与原台账一致）。
> 本轮**不改任何产品代码**，只出判定与接线方案；原台账也未改动（由主代理统一合并）。

## 1. 批次选择：L4 记忆 KB 子树（`nt_memory_kb`）

**选择**：按文件目录聚合后，选 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/` 这一簇的 24 条。

**为什么选它**：

1. **规模落在 20 到 40 的窗口内**：全仓 `pending-review` 按目录聚类后，最大的几簇是 `l0_substrate`(28)、`l4_emotion/nt_memory/nt_memory_kb`(24)、`l6_meta/nt_core_self`(17)、`l6_meta`(14+17+6=38)。选 24 条的那一簇，既是最大簇之一，又不越出「一批」的可审规模。
2. **成簇而非散点**：24 条落在 6 个文件里，其中 `nt_memory_store.rs` 一家 14 条（该文件有 49 个 `pub fn`，其余全是活接口或文件内自用），是典型的「一个存储层 + 一套原语」的簇，不是随机散落。
3. **能判**：这一簇的模块是**活模块**（`nt_memory_kb` 挂在 `l4_emotion/nt_memory` 下，`kb_catalog.rs`/`kb_core.rs`/`kb_search.rs` 是 `impl KnowledgeBase` 的真实门面，检索、吸收、爬取、维护四条生产路径都穿过它）。所以每条都能拿「同族函数有没有接线」当旁证，而不是靠猜。
4. **对照面丰富**：簇内同时存在「已接线」（`list_clusters`、`store_procedural_memory`、`load_all_embeddings`）与「零消费者」两侧，判定有横向参照系，能避免「同族都零引用就一起判死」这种连带误判。

**规模**：24 条 = `nt_memory_store.rs` 14 + `kb_core.rs` 4 + `nt_memory_embed.rs` 2 + `nt_memory_community.rs` 2 + `nt_memory_types.rs` 1 + `nt_memory_galaxy_hygiene.rs` 1。

## 2. 判定分布

| 判定 | 条数 | 占比 |
|---|---|---|
| ① 接线候选（wiring-candidate） | 13 | 54% |
| ② 删除候选（delete-candidate） | 3 | 13% |
| ③ 显式 design-only | 8 | 33% |
| 待复核（本批不做） | 0 | 0% |

合计 24 条。

**本批未出现「待复核」的原因**：24 条都能在仓内找到可复算的旁证（活同族函数、schema 约束、git 历史、TS 侧引用面），没有出现「判据不足以定案」的条目。凡是接线点依赖「尚未存在的策略/决策」的两条（`get_nodes_in_cluster` 的域感知重排策略、`run_crawl_cycle_and_refresh` 的调用链活性），已写进该行的依据栏并在本文件第 5 节标出风险。

## 3. 逐条处置表

判读约定：①接线候选 / ②删除候选 / ③design-only。「依据」列写的是**实际打开读的代码位置**与**看到的事实**。

### 3.1 `nt_memory_store.rs`（14 条）

| # | name | 判定 | 依据（读了哪段、看到什么） | 建议动作 |
|---|---|---|---|---|
| 1 | `count_edges_by_type` | ③ | 定义 `:671`；同族 `count_nodes_by_type_map(:639)` 有 4 个外部消费者、`count_nodes_by_domain(:654)` 有 4 个，唯独边维度这条零引用。而 `KnowledgeStats`（`nt_memory_types.rs:115-124`）只有 `by_type`/`by_domain`/`total_clusters`，**没有 relation_type 维度** | 登记为统计规格面。若要接线，先给 `KnowledgeStats` 加维度（属规格变更），不是纯接线 |
| 2 | `count_nodes_by_domain_and_type` | ③ | 定义 `:688`，返回 domain×type 交叉表；`KnowledgeStats` 只有两个一维分桶，交叉表不在规格内 | 同上：交叉统计规格，删=销毁该维度 |
| 3 | `get_cluster` | ③ | 定义 `:728`；`domain_clusters` 的四动词齐全（insert `:710` / list `:771` / update `:794` / delete `:807`），**缺 get-by-id**。`ensure_domain_cluster(:30)` 返回的 id 在 `handlers_maintenance.rs:1026` 被持有，但没人回读它 | 登记为 cluster 读面 CRUD 规格。若接线：`handle_clustering` 里按 id 回读做校对，或加 HTTP 读端点 |
| 4 | `delete_cluster` | ③ | 定义 `:807`；`ensure_domain_cluster(:30-46)` 只增不删，`domain_clusters` 无任何剪枝策略 | 登记为生命周期规格。接线前提是先定剪枝策略（哪些域集群算废弃） |
| 5 | `get_cluster_children` | ③ | 定义 `:813`，SQL 是 `WHERE parent_cluster_id=?1`；但 `ensure_domain_cluster(:39)` **永远写 `parent_cluster_id: None`**，集群树是平的 ⇒ 该查询结构性恒空。schema 里有 `idx_cluster_parent`（`nt_core_kb_primitives.rs:232`），说明层级是设计内的 | 登记为集群层级规格。**现在接线必成假接线**（恒空），要接线得先有父子簇写入方 |
| 6 | `get_nodes_in_cluster` | ① | 定义 `:840`，SQL `WHERE cluster_id=?1`；而 `cluster_id` 由 `handle_clustering`（`handlers_maintenance.rs:1026-1034`）**真写入** ⇒ 读侧可用。且该函数的 doc（`handlers_maintenance.rs:957`）已承诺「聚类结果供 GWT 注意力路由和知识检索使用（域感知检索）」，但全仓无人兑现 | 接线点：`kb_search.rs` 的 `finalize_search` 做同簇邻居扩展（需先定域感知重排策略，属策略缺口不是接线缺口） |
| 7 | `get_node_children` | ③ | 定义 `:859`，SQL `WHERE parent_id=?1`；全仓 `nodes.parent_id` **从未被写**（所有节点构造都是 `parent_id: None`，没有一条 `SET parent_id` 语句）⇒ 结构性恒空。schema 有 `parent_id`/`depth` 列（`nt_core_kb_primitives.rs:214-215`） | 登记为节点层级规格。写侧没有之前接线即假接线 |
| 8 | `get_node_ancestors` | ③ | 定义 `:878`，沿 `n.parent_id` 上溯（自带上溯 32 层防死循环）；`parent_id` 恒 None ⇒ 返回恒空 | 同 7，登记为层级读取规格 |
| 9 | `get_cluster_stats` | ② | 定义 `:903`，是 `nodes` 按 `cluster_id` 的 GROUP BY；而活接口 `list_clusters(:771)`（`handlers_maintenance.rs:1041/1051` 在用）返回的 `node_count` 列由 `update_cluster_stats(:794)` 维护 ⇒ **同一事实两种算法**。零引用、零测试、零文档 | 删除候选。影响面：`neotrix-core/Cargo.toml` 是 `publish = false`（不发布到 crates.io）⇒ 无外部兼容面；TS/JS 侧无引用；删后 `list_clusters` 仍提供等价信息 |
| 10 | `get_stale_node_count` | ① | 定义 `:921`（`updated_at < cutoff` 计数）；而 `kb_core.rs:309-316` 的 `integrity_check` 第三段「陈旧数据」查的是 `created_at < ?1 AND last_accessed < ?1`，**`nodes` 表没有 `last_accessed` 列**（`nt_core_kb_primitives.rs:187-217` 的建表语句可查证）⇒ prepare 失败被 `if let Ok` 静默吞掉 ⇒ 这项检查从未真正生效 | 接线点：`kb_core.rs` 的 `integrity_check` 用 `get_stale_node_count(&conn, 30)` 替换内联 SQL，顺带修掉那个不存在的列 |
| 11 | `get_edges_page` | ① | 定义 `:949`；活路径 `get_all_edges(:990)` 一次性载入全部边（5 个消费者：`kb_catalog.rs:159`、`nt_memory_graph_cache.rs:17`、`l1_facade.rs:101`、`nt_core_kg_traversal.rs:323`、`handlers_maintenance.rs:978`），无分页；同仓**已有**分页+内存预算范式（`kb_core.rs:548-581` 的 `rebuild_tech_reserve` 用 `get_nodes_page` + `nt_core_memory_budget`） | 接线点：`nt_memory_graph_cache.rs:17` 的 `GraphCache::new` 改分页循环，与 `rebuild_bm25`/`rebuild_tech_reserve` 的范式一致 |
| 12 | `get_procedural_memory` | ① | 定义 `:1043`（按 skill_id 单条读）；程序性记忆的**写侧是活的**（`kb_catalog.rs:97` 的 `KnowledgeBase::store_procedural_memory`、`procedural_memory.rs:86`、`nt_quality_stages.rs:323`），列表读侧也活（`:1072`），唯独按 id 单条读零消费 ⇒ 读写不成对 | 接线点：`seal_core/self_iterating/procedural_memory.rs` 的 `ProceduralMemoryStage::process`（回写闭环，见 13/14） |
| 13 | `update_procedural_memory_success` | ① | 定义 `:1105`，是**唯一**能改 `success_rate`/`execution_count`/`avg_reward` 的函数；而创建时这两个值被写死（`procedural_memory.rs:71-84`：`success_rate: avg_reward`、`execution_count: 1`；`nt_quality_stages.rs:309-322` 同构）⇒ 程序性记忆的「成功率」永远停在创建那一刻，学习闭环缺失 | 接线点：`procedural_memory.rs` 的 `ProceduralMemoryStage::process` 用 `outcomes` 的 reward 回写。注意：`E8Outcome`（`nt_core_policy.rs:464-473`）有 `task`/`mode`/`reward`/`iteration` 但**没有 skill_id**，skill_id 要靠 14 的匹配结果给出 |
| 14 | `find_matching_skills` | ① | 定义 `:1123`（`trigger_pattern LIKE %e8_state%`）；`trigger_pattern` 有写方（`procedural_memory.rs:77` 写 `vec![trigger]`）无读方 ⇒ 「E8 态到技能」的匹配能力建成未接线 | 接线点：同 13，`ProceduralMemoryStage` 用 `outcome.mode.0` 查匹配技能，与 13 组成「匹配→回写」闭环 |

### 3.2 `kb_core.rs`（4 条）

| # | name | 判定 | 依据 | 建议动作 |
|---|---|---|---|---|
| 15 | `embedding_available` | ① | 定义 `:273`（`embedding_config` 是否为 `Some`）；该状态**有写方**（`kb_core.rs:420` 的 `with_embedding`、`nt_memory_api.rs:610`）却只有内联读方：`kb_search.rs:91-96` 与 `:103` 的 `config.is_some()`、`kb_ingest.rs:121`、`nt_memory_api.rs:438` | 接线点：`kb_search.rs:96/103` 改调 `self.embedding_available()`。**语义差要注意**：锁被毒化时内联写法返 `Err`（整个检索失败），本函数返 `false`（降级到 BM25 兜底）——接入时要决定保留哪种语义 |
| 16 | `run_crawl_cycle_and_refresh` | ① | 定义 `:590` 是 `nt_memory_crawl::run_crawl_cycle` + `rebuild_tech_reserve` 的组合；活路径两条腿各自在场：`handlers_maintenance.rs:836-866` 自己做了同一组合（逐条 absorb 后 `kb.rebuild_tech_reserve()`），而 `osint/mod.rs:1561` 只跑 `run_crawl_cycle`、**不刷新储备** ⇒ 走 OSINT 采集后技术储备是陈旧的 | 接线点：`osint/mod.rs:1561` 改调 `self.kb.run_crawl_cycle_and_refresh(10)`（`self.kb` 就是 `KnowledgeBase`，见 `osint/mod.rs:1353`），须先 `drop(conn)` 避免重入自锁。**风险**：该调用链今天只由自测注册表触达（`l6_meta/healing/nt_core_self_test_integration.rs:151`），生产触发面需另行核实 |
| 17 | `query_tech_reserve` | ① | 定义 `:603`；技术储备是**活结构**（每次爬取批次后重建：`handlers_maintenance.rs:864`、`kb_core.rs:523-586`），但读侧只有本函数与 18；`latest_mature_products`（`nt_memory_tech_reserve.rs:308`）的唯一调用点就是本函数 ⇒ 「建成但无人读」 | 接线点：`nt_memory_api.rs` 路由（`:41-56`）加 `/api/kb/tech-reserve/{domain}`，形态照抄同文件 `embeddings_status_handler`（`:429`）。次选：检索侧按域取成熟产品 |
| 18 | `tech_profile` | ① | 定义 `:613`；`full_tech_profile`（`nt_memory_tech_reserve.rs:319`）的唯一调用点就是本函数，四维技术画像无人读 | 接线点：与 17 同批，在 `nt_memory_api.rs` 路由加 `/api/kb/tech-profile/{name}` |

### 3.3 `nt_memory_embed.rs`（2 条）

| # | name | 判定 | 依据 | 建议动作 |
|---|---|---|---|---|
| 19 | `get_embedding` | ① | 定义 `:239`（取 blob → 解 f32）；同文件私有函数 `exact_vector_cosine(:425-445)` **手写了同一套**「取 blob → 手动解 f32」，而 `blob_to_vector(:215)` 已经存在 | 接线点：`exact_vector_cosine` 改调 `get_embedding` + `blob_to_vector`，公私两份合成一份实现（顺带消掉那段手写字节解码） |
| 20 | `load_embeddings_page` | ① | 定义 `:259`；**本文件 `load_all_embeddings(:281)` 的 doc 明写**「Warning: loads entire embedding table into memory — use `load_embeddings_page` for large datasets」，而活路径 `kb_search.rs:533` 的 `semantic_search` 正在用 `load_all_embeddings` 整表载入 ⇒ 自己写的警告指向的替代函数没人用 | 接线点：`semantic_search` 改按页载入 + 逐页打分（与 `kb_core.rs:548-581` 的分页范式一致）。**注意**：这条会动到活检索路径，改完要验召回变化 |

### 3.4 `nt_memory_community.rs`（2 条）

| # | name | 判定 | 依据 | 建议动作 |
|---|---|---|---|---|
| 21 | `WeightedResult` | ② | 定义 `:699`（`community_result` + `weight` + `query_relevance`）；而活的融合实现 `weighted_fusion(:955)` 把归一化后的分数直接写回 `CommunityResult` 返回（`mix_query(:847)`/`hybrid_query(:833)` 在用），**从不构造 `WeightedResult`**。零引用、零测试、零文档；TS/JS 侧检索无命中；`neotrix-core` 是 `publish = false` ⇒ 无外部兼容面。git 历史：该类型与后继类型同一批引入（`git log -S "pub struct WeightedResult"`），属被取代设计 | 删除候选。影响面：只删一个从未被使用的类型 + 其 `Serialize/Deserialize` 派生；无消费者、无测试、无文档承诺；`neotrix-core` 不发布 ⇒ 无 semver 面 |
| 22 | `get_communities` | ③ | 定义 `:924`；doc（`:922`）明写「Alias for `get_communities_leiden()` — kept for backward compatibility」⇒ 是**显式保留的兼容别名**。同族 `get_communities_at_level(:930)` 是活的（`nt_memory_graphrag/nt_store.rs:768` 在用），`get_communities_leiden(:896)` 只被本别名调用 | 保留并登记为兼容面。**不删**：doc 已把兼容承诺写死，删即违背本文件自己的契约 |

### 3.5 `nt_memory_types.rs`（1 条）

| # | name | 判定 | 依据 | 建议动作 |
|---|---|---|---|---|
| 23 | `AdaptiveSearchResult` | ② | 定义 `:214`；已被后继类型 `AdaptiveRagResult`（`nt_memory_adaptive_rag.rs:392`，活于该文件 `:272`/`:339`）取代，字段同源且更全（多 `rewritten_query`/`grounding`/`iteration_count`）。额外证据：它的 `graded` 字段类型 `nt_memory_types::GradedDocument(:225)` 是活 `GradedDocument`（`nt_memory_adaptive_rag.rs:16`）的**第二份拷贝**，且 `relevance` 字段类型还不同（`String` 对 `RelevanceGrade` 枚举）⇒ 同一名字两种类型。零引用、零测试、零文档 | 删除候选。影响面：删 `AdaptiveSearchResult` 后 `nt_memory_types::GradedDocument` 也随之完全无引用（可一并删）；`nt_memory_adaptive_rag.rs:3` 的 `use super::nt_memory_types::*;` 是 glob 导入，删掉同名项不影响编译（该文件自己定义了 `GradedDocument`/`RelevanceGrade`，本地定义优先于 glob 导入）；`publish = false` ⇒ 无外部兼容面 |

### 3.6 `nt_memory_galaxy_hygiene.rs`（1 条）

| # | name | 判定 | 依据 | 建议动作 |
|---|---|---|---|---|
| 24 | `galaxy_hygiene_summary` | ① | 定义 `:376`；星系卫生检查是**活的**（`galaxy_hygiene_check(:221)`，经 `kb_galaxy.rs:12-19` 的 `KnowledgeBase::galaxy_hygiene_check`，调用点 `handlers_consciousness/nt_audit.rs:301-303`）。而 `nt_audit.rs:318-327` **手写了同一份摘要格式**（同样的字段、同样的措辞）⇒ 已有消费者，只是自己重写了一遍 | 接线点：`nt_audit.rs:318-327` 改调 `galaxy_hygiene_summary(&hygiene)`。零行为风险（同格式同数据），并把摘要口径收到一处 |

## 4. 删除候选（3 条）的删除影响面评估

| 条目 | 测试引用 | 文档承诺 | 外部兼容面 | 结论 |
|---|---|---|---|---|
| `get_cluster_stats` | 无（全仓零引用，`nt_memory_store.rs` 的 `mod tests` 只测 `normalize_title`） | 无（`docs/` 检索无命中，只有台账本身提到） | 无（`neotrix-core` `publish = false`） | 可删。活接口 `list_clusters` 提供等价信息 |
| `WeightedResult` | 无 | 无（TS/JS 侧亦无） | 无 | 可删 |
| `AdaptiveSearchResult` | 无 | 无 | 无 | 可删。连带 `nt_memory_types::GradedDocument` 变成孤儿，可一并删 |

三条都**没有**文档或测试承诺它们存在。删除是低风险的，但按仓内既有纪律（禁自动删），本轮**不执行**，交主代理排期；建议删除时同步把代码里 2026-10-21 那行「未接线规格（2026-10-21 处置）」批注一并去掉（批注只挂在被删项上，删后即为悬空注释）。

## 5. 接线方案汇总（按接线点归组，便于排期）

| 接线点（文件:行） | 涉及条目 | 动作 | 风险提示 |
|---|---|---|---|
| `handlers_consciousness/nt_audit.rs:318-327` | `galaxy_hygiene_summary` | 改调摘要函数 | 最低，同格式同数据 |
| `nt_memory_embed.rs:425` `exact_vector_cosine` | `get_embedding` | 改调 `get_embedding` + `blob_to_vector` | 低，但动到 PQ 精确重排路径 |
| `kb_core.rs:309-316` `integrity_check` | `get_stale_node_count` | 替换内联 SQL | 低；顺带修掉 `last_accessed` 这个不存在的列（现在这项检查从未生效） |
| `kb_search.rs:96/103` | `embedding_available` | `config.is_some()` 改调方法 | 中：毒化锁时的错误语义会从「检索失败」变成「BM25 兜底」，要显式决策 |
| `nt_memory_graph_cache.rs:17` `GraphCache::new` | `get_edges_page` | 改分页循环 | 中：大库内存行为改变 |
| `kb_search.rs:533` `semantic_search` | `load_embeddings_page` | 改按页载入 + 逐页打分 | 中高：改的是检索召回路径，改完必须验召回 |
| `seal_core/self_iterating/procedural_memory.rs` `ProceduralMemoryStage::process` | `get_procedural_memory`、`update_procedural_memory_success`、`find_matching_skills` | 组成「E8 态匹配技能 → 回写成功率/执行次数」闭环 | 中：`E8Outcome` 无 skill_id，映射要靠 `find_matching_skills` 的结果 |
| `nt_memory_api.rs` 路由（`:41-56`） | `query_tech_reserve`、`tech_profile` | 加两个只读端点 | 中：新增对外表面，需确认是否要过权限面 |
| `osint/mod.rs:1561` | `run_crawl_cycle_and_refresh` | 改调组合方法 | 中高：须先 `drop(conn)`；且该调用链今天的生产触发面待核实 |
| `kb_search.rs` `finalize_search` | `get_nodes_in_cluster` | 域感知邻居扩展 | 高：**缺域感知重排策略**，不是纯接线；建议先出策略再接线 |

## 6. 读数命令与口径（可复算）

| 目的 | 命令 | 结果 |
|---|---|---|
| 复现总读数 | `python3 plugins/scripts/ops/nt_zero_consumer_audit.py` | 零消费者条目 7601（真死 1286 / 文件内自用 6315，涉 1496 个文件），与任务书给的 1286/6315 一致 |
| 取本批 24 条 | `awk -F'\t' '$5=="pending-review" && $1 ~ /nt_memory_kb/ {print $1"\t"$2"\t"$3"\t"$4}' docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv` | 24 行（store 14 / kb_core 4 / embed 2 / community 2 / types 1 / galaxy_hygiene 1） |
| 目录聚合（选批依据） | `awk -F'\t' '$5=="pending-review" {print $1}' <台账> | `sed 's|/[^/]*$||' \| sort \| uniq -c \| sort -rn` ⇒ 最大簇 `l0_substrate` 28、`nt_memory_kb` 24、`l6_meta/nt_core_self` 17、`l6_meta` 38 |
| 台账处置分布 | `awk -F'\t' 'NR>1{c[$5]++} END{for(k in c) print k, c[k]}' <台账>` | design-only 1052 / pending-review 232 / wiring-candidate 3 |
| 逐条查「文件外引用者」 | 自写只读脚本（扫描全仓 `.rs`，跳过 `target` 与隐藏目录，排除整行注释，按 token 计数并列出引用者文件） | 见第 3 节各行「依据」栏引用的文件与行号 |
| 补查 git 史 | `git log -S "pub struct WeightedResult" --oneline`、`git log -S "pub struct AdaptiveSearchResult" --oneline`、`git log -S "pub struct AdaptiveRagResult" --oneline` | 三个类型同批引入 ⇒ `AdaptiveSearchResult` 属被取代设计 |
| 补查 TS/JS 侧 | `grep -rn "query_relevance\|community_result\|AdaptiveSearchResult" --include="*.ts" --include="*.tsx" --include="*.js" .`（排除 `node_modules`） | 仅命中 `.project-map/codemap.json`（派生产物）⇒ 无 Rust 之外的消费者 |

**口径说明（与工具一致）**：

- `dead` 判据是**按名字**的全仓 token 计数为 0（排除整行注释），**同名符号会被聚合**。因此本批 24 条的「零引用」结论我用「文件外引用者列举 + 语义开码」两条独立路径复核过（不是只信一次 grep），并逐条读了定义体与同族活函数。
- `file_local`（模块级零消费者）本批**未纳入**：任务范围是 `pending-review` 的 232 条，全部是 `dead` 档。
- 计数口径固定为：`file` = 仓根相对路径，`kind` = `dead`，`refs_total` = 0，与原台账逐字段一致（已用脚本比对：24 行的 file/name/kind/refs_total 与原台账**零差异**，且原台账中这 24 行的原处置确为 `pending-review`）。

## 7. 本批没做到的部分（如实写）

1. **未改任何产品代码**：13 条接线候选全部只出方案，代码改动等主代理排期。②类删除也**未执行**（任务书允许「极小且零风险的删除单独列出」，我选择不执行：三条删除都会让 2026-10-21 那行「未接线规格」批注变成悬空注释，需与主代理的注释清理一并做）。
2. **未跑构建/测试**：按任务书禁止全量构建；本批不含代码改动，无需编译验证。判定依据全部是静态读码 + 全仓引用检索。
3. **两条接线点的外部事实未核实到底**：
   - `run_crawl_cycle_and_refresh` 的候选接线点 `osint/mod.rs:1561`，其上游 `UnifiedAbsorber::run_cycle` 今天只由自测注册表触达（`l6_meta/healing/nt_core_self_test_integration.rs:151`），**生产触发面未确认**。
   - `get_nodes_in_cluster` 的域感知重排**策略本身不存在**，属规格缺口。
4. **`nt_memory_kb` 簇外未开码**：本批之外还有 `l4_emotion/nt_memory/` 下别的簇（如 `nt_memory_community.rs` 的 `file_local` 档、`decay_forgetting` 等）不在本批范围，未做判定。
5. **台账未合并**：原台账 `zero-consumer-ledger-2026-10-21.tsv` 未改动；补丁另存 `docs/architecture/misc/audit/zero-consumer-ledger-batch1-2026-10-22.tsv`（24 行数据，无注释行，便于机器合并）。合并时注意本批把 24 条从 `pending-review` 迁出，其中 13 条新计 `wiring-candidate`、3 条新计 `delete-candidate`、8 条新计 `design-only` ⇒ 合并后全局分布应为 design-only 1060 / pending-review 208 / wiring-candidate 16 / delete-candidate 3（**以主代理合并时的实际读数为准**，本表只是本批的增量推算）。

## 8. 附带发现（超出本批范围，只记录不动手）

1. **`kb_core.rs` 的 `integrity_check` 第三项检查从未生效**：`kb_core.rs:309-316` 查 `last_accessed` 列，而 `nodes` 表没有该列（`nt_core_kb_primitives.rs:187-217`）⇒ prepare 失败被 `if let Ok` 静默跳过。接线本批第 10 条时一并修。
2. **程序性记忆的成功率永不更新**：`procedural_memory.rs:71-84` 与 `nt_quality_stages.rs:309-322` 都写死 `success_rate`/`execution_count`，唯一的更新函数 `update_procedural_memory_success` 零消费者 ⇒ 技能库的「成功率」是创建瞬间的快照，不是学习结果。
3. **代码里的「未接线规格（2026-10-21 处置）」批注不是机器可数的账**：本仓代码树里共 **233** 处该批注（`grep -rn "未接线规格（2026-10-21 处置）" --include="*.rs" neotrix-core crates` ⇒ neotrix-core 229 + crates 4；若把 `.worktrees/` 里别的窗口的副本也算进去会变成 699 处，那是重复计数，不算本仓读数），但不带 `nt-unwired-spec` 标记 ⇒ 棘轮门 `check_unwired_spec_ratchet.py` 数不到（本批 24 条里，23 条带该批注、1 条 `galaxy_hygiene_summary` 带的是「待接线（2026-10-21 处置）」）。这与 `docs/sessions/2026-10/handoff-2026-10-19-benchfix-absorbcleanup.md` §30.4 记的教训一致：**人工可读的批注不算账**。本批的台账补丁是机器可数的替代物。
4. **`nodes.parent_id` / `domain_clusters.parent_cluster_id` 两个层级列都是「有列无写」**：这直接决定本批第 5、7、8 条只能判 ③（现在接线即假接线），也提示「节点层级」与「集群树」是两个**未启动的规格**，不是接线遗漏。
