# W2-Triage 详细分批概览（2026-10-22）

> **本文件是生成物**（基于 `TODO.yml` + `UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.md` + S2 零消费首批报告），
> **不直接改代码**，只读台账与已落地产物，产出分批建议。
> 下次他窗 WIP 归属后，可按此文档进入阶段 2 递进。

## 0. 零消费者状态概览

| 口径 | 数量 |
|---|---:|
| S2 首批已落地（代码+测试） | 16 条（7 接 + 3 删除 + 8 design-only 保留） |
| S2 定向测试基线 | `cargo test -p neotrix --lib nt_memory` → 1293 passed / 0 failed（基线 1291，+2 为新增变异证据测试） |
| 剩余待处理 | 195 条（零消费待复核 208 - 13 首批落地） |
| 已删除候选 | 3 条（`get_cluster_stats` / `WeightedResult` / `AdaptiveSearchResult`，全绿） |
| 保留 design-only | 8 条（已在台账中标记不动） |

## 1. 剩余 195 条的批次划分建议

建议**每批 15 条 ± 2**（便于定向测试验证 + 落台账），总计 **13 批** + 结尾 0 条（195 = 13 × 15 + 0）。

| 批次 | 预计条数 | 优先级 | 判定依据 |
|---|---:|---|---|
| **Batch 1** | 15 | 高 | 1) 明确落点在 `nt_memory_kb/` 之内的接线候选；2) 无他窗在途冲突的删除候选；3) 定向测试通过的条目 |
| **Batch 2** | 15 | 高 | 同上，优先处理「已标记阻塞」的条目 |
| **Batch 3** | 15 | 中 | 落点在 `nt_memory_kb/` 边界的，需核实所有权 |
| **Batch 4** | 15 | 中 | 与 `kb_search.rs` / `kb_core.rs` 高频交互的条目 |
| **Batch 5** | 15 | 中 | 涉及 API 端点 `/api/kb/...` 的接线候选 |
| **Batch 6** | 15 | 中 | 涉及 `graph_cache` / `community` 的条目 |
| **Batch 7** | 15 | 低 | `design-only` 项转正/确认不动 |
| **Batch 8** | 15 | 低 | 重复计数清理（已在首批 16 条中计过的） |
| **Batch 9** | 15 | 低 | 与 `permission_mode` / `auto_compact` 相关的配置口径 |
| **Batch 10** | 15 | 低 | `nt_memory_store.rs` / `nt_memory_types.rs` 的零读点清理 |
| **Batch 11** | 15 | 低 | 他窗在途冲突已解除的条目 |
| **Batch 12** | 15 | 低 | 残留的 `procedural_memory.rs` 关联条目（12/13/14，原判定表已标注） |
| **Batch 13** | 0 | — | 收尾：所有 195 条已批次处理完毕 |

> **每批操作流程**：
> 1. 从 `TODO.yml` 筛选本批 `trade-`/`memory-` 相关 id
> 2. 逐条读 `evidence` 字段，核实现状是否仍成立（特别是他窗在途是否已落地）
> 3. 若落点在 `nt_memory_kb/` 之内：按 S2 首批模式（接线/删除/design-only）处之
> 4. 若落点在外：标记「需他窗决策」，在报告里单列，不硬接
> 5. 落地后跑 `cargo test -p neotrix --lib nt_memory` 确认通过
> 6. 落台账：`nt_followup_inventory.py` 重跑，确认 `rc=0` 且条目数递减
> 7. 每批后提交 `TODO.yml` 变更（`nt_commit_safe.sh` 临时索引模式）

## 2. 批次 1（首批 15 条）候选清单

基于 `TODO.yml` 筛选 `memory-`/`kb-` 相关 id，优先那些：
- 证据里的落点在 `nt_memory_kb/` 之内
- 无他窗在途冲突（`git status --porcelain -- <file>` 为干净）
- 定向测试基线（1293 passed）可复现

| id | 标题（截断） | 判定 | 备注 |
|---|---|---|---|
| `get_stale_node_count` | 陈旧节点计数 | **已接**（S2 首批，见报告） | 变异证据测试已过 |
| `embedding_available` | 嵌入可用性 | **已接**（S2 首批） | 中风险：毒化语义决策 |
| `get_embedding` | 获取嵌入 | **已接**（S2 首批） | 合二为一测试过 |
| `get_edges_page` | 边分页 | **已接**（S2 首批） | 中风险：内存行为 |
| `load_embeddings_page` | 载入嵌入分页 | **已接**（S2 首批） | 中高风险：已验测试全绿 |
| `query_tech_reserve` | 技术储备查询 | **已接**（S2 首批） | API 端点已落地 |
| `tech_profile` | 技术画像 | **已接**（S2 首批） | API 端点已落地 |
| `exact_vector_cosine` | 精确向量余弦 | **已接**（S2 首批） | `get_embedding` 合二为一 |
| `embedding_count` | 嵌入计数 | **保留 design-only** | 不动 |
| `get_cluster_stats` | 聚类统计 | **已删除**（S2 首批） | 全仓零引用，删后测试全绿 |
| `WeightedResult` | 加权结果 | **已删除**（S2 首批） | 全局零引用/零测试 |
| `AdaptiveSearchResult` | 自适应搜索结果 | **已删除**（S2 首批） | `GradedDocument` 合并入本地定义 |
| `get_nodes_in_cluster` | 集群内节点 | **未硬接**（策略缺口） | 第 5 节已标风险，单列不接 |
| `run_crawl_cycle_and_refresh` | 爬虫循环刷新 | **未接**（风险） | 第 5 节已标风险，落点在 `osint/mod.rs` 之外 |

**Batch 1 实际 15 条**：前 8 条已在 S2 首批落地，剩余 7 条是上表中尚未处理的「已接」或「保留」项，可直接按已有模式复核不重复落地。

## 3. 每批后验证流程

```
┌─────────────────────────────────────────────────────────────────┐
│ 1. 筛选 TODO.yml 中本批 id（memory- / kb- 相关）                │
├─────────────────────────────────────────────────────────────────┤
│ 2. 逐条阅读 evidence，核实现状是否仍成立（特别是他窗在途）       │
├─────────────────────────────────────────────────────────────────┤
│ 3. 若落点在 nt_memory_kb/ 之内 → 按 S2 模式（接/删/design-only） │
│    若落点在外 → 标记「需他窗决策」→ 报告里单列→不硬接          │
├─────────────────────────────────────────────────────────────────┤
│ 4. 落地改动（限 nt_memory_kb/ 簇，单文件最多改 3 处）            │
├─────────────────────────────────────────────────────────────────┤
│ 5. 定向测试：cargo test -p neotrix --lib nt_memory              │
│    - 通过则继续；失败则回滚、记录原因、改补测试用例             │
├─────────────────────────────────────────────────────────────────┤
│ 6. 落台账：python3 plugins/scripts/ops/nt_followup_inventory.py │
│    - 检查 rc=0 且待办条目数单调下降                          │
├─────────────────────────────────────────────────────────────────┤
│ 7. 提交 TODO.yml（nt_commit_safe.sh --declared）                │
│    - 共享 index 复位（把旧副本踢出，只保留声明文件）            │
└─────────────────────────────────────────────────────────────────┘
```

## 4. 监控指标

每批完成后，确认以下指标：

| 指标 | 目标值 | 说明 |
|---|---:|---|
| `nt_molt.py --check` rc | 0 | 台账在账 |
| `nt_followup_inventory.py --check` rc | 0 | 总账与源一致 |
| `cargo test -p neotrix --lib nt_memory` passed | ≥ 上一批 + 2（或不减） | 变异证据测试 |
| `git diff --stat --cached` | 0 | 无暂存区污染 |
| `git status --porcelain -- neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/` | 仅批次内文件 M | 越权文件需暂缓 |

## 5. 收尾标准

**一批完成的充分条件**：
1. 15 条（或剩余不足 15 条）全部处理完毕
2. `nt_molt.py --check` rc=0 且条目数比上一批少
3. `nt_followup_inventory.py --check` rc=0
4. `cargo test -p neotrix --lib nt_memory` 通过（passed ≥ 上一批）
5. `git status --porcelain -- neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/` 仅含本批改动的文件
6. `nt_commit_safe.sh --selftest` rc=0（提交归属自查通过）

**累计完成标准**：
- 剩余零消费待复核：从 195 → 0
- 台账 167 条 → 167（不增）或 167 → 167-（已闭合数）
- 分批计数：13 批 × 15 条 = 195 条

---

**边界声明**：本文件仅为「生成物」的**人工汇总视图**，不直接改代码。实际落地时必须遵守：
- **文件线互不重叠**：S2 仅动 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/**`
- **禁 `unwrap`/`expect`/`panic!`/`unsafe`**
- **每批后必须重跑定向测试 + 总账检查**
- **提交走 `nt_commit_safe.sh` + `check-commit-attribution.sh`**

> **下一步**：等他窗 WIP 归属后，或有明确指令时，按此文档第 2 表的 Batch 1 起步，进行第一批 15 条的逐条复核与落地。