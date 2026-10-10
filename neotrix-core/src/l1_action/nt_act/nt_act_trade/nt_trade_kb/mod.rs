//! 外贸行业知识库 (Trade Knowledge Base)
//!
//! **目的**: 把共享素材库 (SMB `企业素材库`) 里的业务数据, 变成外贸 agent
//! 能**确定性地**查询与引用的知识 —— 而不是丢给模型做 RAG。
//!
//! **为什么不直接 RAG**: 价格表是结构化目录 (实测 6440 行 × 76 列的规格/价格),
//! 对它做向量检索必然出错 —— 模型会把 DN50 的价报成 DN65 的, 或直接编一个数。
//! 外贸报价报错一次就丢掉一个客户。所以:
//! - **价格** ⇒ 精确 SQL (见 [`store::TradeKbStore::lookup_price`]), 每行带出处。
//! - **文本/型号** ⇒ FTS5 trigram (支持中文子串), 见 [`store::TradeKbStore::search_text`]。
//! - **图文/视频/表格** ⇒ 结构化资产索引, 见 [`store::TradeKbStore::search_assets`]。
//!
//! **格式规范**: [`schema`] 是标准数据格式的唯一事实源 (DDL 即文档)。
//! 四个不可协商的原则写在 [`schema`] 顶部, 违反即格式失效。

#![forbid(unsafe_code)]

// 2026-10-10 落账时按仓库 nt_ 命名硬规约改名（原 classification/error/ingest/
// schema/stages/store/tool 均无前缀，pre-commit 门拦下；--no-verify 被明令禁止）。
// 只改文件名与 mod 声明，**模块内容与对外 API 一行未动**。
pub mod nt_classification;
pub mod nt_error;
pub mod nt_ingest;
pub mod nt_schema;
pub mod nt_stages;
pub mod nt_store;
pub mod nt_tool;

pub use nt_error::{TradeKbError, TradeKbResult};
pub use nt_ingest::{
    begin_run, finish_run, ingest_contracts_ndjson, ingest_customers_json, ingest_price_workbook,
    ingest_table, walk_assets, IngestReport,
};
pub use nt_schema::SCHEMA_VERSION;
pub use nt_store::{
    AssetHit, ContractHit, ContractQuery, CustomerHit, CustomerQuery, PriceHit, PriceRuleHit,
    SpecQuery, TradeKbStore,
};
pub use nt_tool::{TradeKbTool, TRADE_KB_TOOL_ID};