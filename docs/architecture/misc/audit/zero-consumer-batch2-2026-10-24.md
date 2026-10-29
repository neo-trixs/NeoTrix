# Zero-consumer batch 2: R3/R4接线/规格面处置
# Date: 2026-10-24
# Source: docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv
# Count: 19 条 pending-review → disposition

| file | name | disposition | reason |
|------|------|-----------|--------|
| `neotrix-core/src/l5_cognition/nt_core_cot_generator.rs` | `create_cot_generator` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_embed.rs` | `get_embedding` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_embed.rs` | `load_embeddings_page` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_community.rs` | `WeightedResult` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_community.rs` | `get_communities` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `count_edges_by_type` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `count_nodes_by_domain_and_type` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_cluster` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `delete_cluster` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_cluster_children` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_node_children` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_node_ancestors` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_cluster_stats` | `删除` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_stale_node_count` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_store.rs` | `get_edges_page` | `接线` | 接线/规格面判定 |
| `neotrix-core/src/l5_cognition/traits.rs` | `_QualitySignal` | `非删除候选 - API变更` | 接线/规格面判定 |
| `neotrix-core/src/l5_cognition/traits.rs` | `_RndTask` | `非删除候选 - API变更` | 接线/规格面判定 |
| `neotrix-core/src/l5_cognition/traits.rs` | `_RndResult` | `非删除候选 - API变更` | 接线/规格面判定 |
| `neotrix-core/src/l5_cognition/traits.rs` | `_CognitionSnapshot` | `非删除候选 - API变更` | 接线/规格面判定 |
