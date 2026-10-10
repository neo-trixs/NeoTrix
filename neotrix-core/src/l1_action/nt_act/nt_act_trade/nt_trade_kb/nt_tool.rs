//! 外贸知识库 → `NativeTool` 适配层。
//!
//! **为什么要有这一层**: 知识库原本只是两个独立 CLI (`trade_kb_build` / `trade_kb_query`),
//! agent 在对话里**调不到**。接进 `ToolOrchestrator` (`entry/interactive.rs`) 后,
//! LLM 才能把它当工具用 —— 报价、查客户、找合同都走确定性 SQL 而不是靠记忆编数。
//!
//! **设计约束**:
//! - `NativeTool` 要求 `Send + Sync`, 但 `rusqlite::Connection` 是 `!Sync`。
//!   故本工具**只持路径**, 每次 `execute` 现开库 (25MB 级, 开销可忽略),
//!   而不是把 Connection 塞进结构体。
//! - 返回值一律是 JSON 字符串, 供 LLM 直接读; 失败走 `Err(String)`,
//!   绝不返回「看起来正常但数字是编的」结果。
//! - 报价走 [`TradeKbStore::assemble_quote`]: 算术在程序, 底价种类被钉死,
//!   编造的规则码被静默丢弃 ⇒ 合计里每个数都能溯源。

use crate::l0_substrate::nt_core_traits::{NativeTool, ToolOutput};
use serde_json::{json, Value};
use std::path::PathBuf;

use super::nt_store::{
    ContractQuery, CustomerQuery, SpecQuery, TradeKbStore,
};

/// 知识库工具的稳定 id。
pub const TRADE_KB_TOOL_ID: &str = "neotrix_trade_kb";

/// 外贸知识库工具。
pub struct TradeKbTool {
    db_path: PathBuf,
}

impl TradeKbTool {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self { db_path: db_path.into() }
    }

    /// 默认知识库路径: 优先 `NT_TRADE_KB_DB` (便于测试/多库),
    /// 否则回落到 `~/Downloads/wsd/外贸agent/kb/trade_kb.sqlite3`。
    pub fn default_db_path() -> PathBuf {
        if let Ok(p) = std::env::var("NT_TRADE_KB_DB") {
            if !p.trim().is_empty() {
                return PathBuf::from(p);
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join("Downloads/wsd/外贸agent/kb/trade_kb.sqlite3")
    }

    /// 便捷入口: 指向默认知识库路径。
    pub fn with_default_path() -> Self {
        Self::new(Self::default_db_path())
    }

    /// 库文件是否就位 —— 注册前的 fail-closed 探测。
    /// 缺失时**不注册工具**: 交给模型一个必然失败的工具, 只会逼它转而凭记忆编数。
    pub fn is_available(&self) -> bool {
        self.db_path.is_file()
    }

    pub fn db_path(&self) -> &std::path::Path {
        &self.db_path
    }

    fn open(&self) -> Result<TradeKbStore, String> {
        TradeKbStore::open(&self.db_path).map_err(|e| format!("打开知识库失败: {e}"))
    }

    /// 取可选字符串参数: 缺失/空串/非字符串 一律当作「不过滤」。
    fn opt_str(args: &Value, key: &str) -> Option<String> {
        args.get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }

    fn opt_u32(args: &Value, key: &str) -> Option<u32> {
        args.get(key).and_then(|v| v.as_u64()).map(|n| n as u32)
    }

    fn spec_from(args: &Value) -> SpecQuery {
        SpecQuery {
            model: Self::opt_str(args, "model"),
            subcategory: Self::opt_str(args, "subcategory"),
            dn: Self::opt_str(args, "dn"),
            pn: Self::opt_str(args, "pn"),
            supplier: Self::opt_str(args, "supplier"),
            price_kind: Self::opt_str(args, "kind"),
            as_of: Self::opt_str(args, "as_of"),
            limit: Self::opt_u32(args, "limit"),
        }
    }

    fn dispatch(&self, args: &Value) -> Result<Value, String> {
        let action = args
            .get("action")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or("缺少必填参数 action (stats|price|quote|rules|assets|customers|contracts)")?;
        let store = self.open()?;

        match action {
            "stats" => {
                let stats = store.stats().map_err(|e| e.to_string())?;
                // schema 版本单列, 便于调用方判断缓存是否过期。
                // (它是 "1.2.0" 这样的字符串, 不能塞进 HashMap<String,i64>。)
                let schema_version = store.schema_version().map_err(|e| e.to_string())?;
                Ok(json!({ "schema_version": schema_version, "stats": stats }))
            }
            "price" => {
                let hits = store.lookup_price(&Self::spec_from(args)).map_err(|e| e.to_string())?;
                Ok(json!({ "count": hits.len(), "hits": hits }))
            }
            "quote" => {
                let q = Self::spec_from(args);
                // --apply 可重复: 接受数组或单个字符串。
                let refs: Vec<String> = match args.get("apply") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(str::to_string)
                        .collect(),
                    Some(Value::String(s)) => vec![s.clone()],
                    _ => Vec::new(),
                };
                let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
                let asm = store.assemble_quote(&q, &refs).map_err(|e| e.to_string())?;
                Ok(serde_json::to_value(&asm).map_err(|e| e.to_string())?)
            }
            "rules" => {
                // 规则挂在 variant 上, 故先用规格定位 variant。
                // 响应形状与其它 action 一致 (都带 count), 调用方不必写分支。
                let hits = store.lookup_price(&Self::spec_from(args)).map_err(|e| e.to_string())?;
                let Some(first) = hits.first() else {
                    return Ok(json!({
                        "count": 0, "found": false,
                        "reason": "该规格无价格记录, 无法定位变体", "rules": []
                    }));
                };
                let rules = store.lookup_rules(&first.variant_id).map_err(|e| e.to_string())?;
                Ok(json!({
                    "count": rules.len(), "found": true,
                    "variant_id": first.variant_id, "rules": rules
                }))
            }
            "assets" => {
                // search_assets 收 Option<&str>, 故先落成本地变量再 as_deref()
                // (临时值不能直接借用)。
                let kind = Self::opt_str(args, "kind_asset").or_else(|| Self::opt_str(args, "kind"));
                let stage = Self::opt_str(args, "stage");
                let domain = Self::opt_str(args, "domain");
                let name = Self::opt_str(args, "name");
                let hits = store
                    .search_assets(
                        kind.as_deref(),
                        stage.as_deref(),
                        domain.as_deref(),
                        name.as_deref(),
                        Self::opt_u32(args, "limit").unwrap_or(50),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "count": hits.len(), "hits": hits }))
            }
            "customers" => {
                let q = CustomerQuery {
                    name: Self::opt_str(args, "name"),
                    country: Self::opt_str(args, "country"),
                    grade: Self::opt_str(args, "grade"),
                    salesman: Self::opt_str(args, "salesman"),
                    source: Self::opt_str(args, "source"),
                    keyword: Self::opt_str(args, "keyword"),
                    limit: Self::opt_u32(args, "limit"),
                };
                let hits = store.lookup_customers(&q).map_err(|e| e.to_string())?;
                Ok(json!({ "count": hits.len(), "hits": hits }))
            }
            "contracts" => {
                let q = ContractQuery {
                    country: Self::opt_str(args, "country"),
                    customer: Self::opt_str(args, "customer"),
                    order_no: Self::opt_str(args, "order_no"),
                    contract_no: Self::opt_str(args, "contract_no"),
                    salesperson: Self::opt_str(args, "salesperson"),
                    // 默认排除离群金额; 显式传 false 才放行 (那些是解析串味)。
                    exclude_suspect: args.get("include_suspect")
                        .and_then(|v| v.as_bool())
                        .map(|b| !b)
                        .unwrap_or(true),
                    limit: Self::opt_u32(args, "limit"),
                };
                let hits = store.lookup_contracts(&q).map_err(|e| e.to_string())?;
                Ok(json!({ "count": hits.len(), "hits": hits }))
            }
            other => Err(format!(
                "未知 action `{other}` (可用: stats|price|quote|rules|assets|customers|contracts)"
            )),
        }
    }
}

impl NativeTool for TradeKbTool {
    fn id(&self) -> &str {
        TRADE_KB_TOOL_ID
    }

    fn description(&self) -> &str {
        "外贸知识库确定性查询 (WEIZIDOM 阀门/水表出口)。\
         报价/查价/加价规则/客户/合同/资产一律走精确 SQL 并带溯源, \
         **不要让模型估价** —— 查不到就如实说无记录。\
         action: stats|price|quote|rules|assets|customers|contracts。\
         报价务必用 action=quote (算术在程序, 底价种类已钉死, 编造规则会被丢弃)。"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["stats", "price", "quote", "rules", "assets", "customers", "contracts"],
                    "description": "要执行的查询类型"
                },
                "model":  { "type": "string", "description": "产品型号, 如 英标暗杆闸阀" },
                "dn":     { "type": "string", "description": "口径, 如 DN50 (报价必填)" },
                "pn":     { "type": "string", "description": "压力, 如 PN10/16" },
                "kind":   { "type": "string", "description": "价格种类; 底价仅 cny_incl_tax|usd" },
                "supplier": { "type": "string" },
                "subcategory": { "type": "string", "description": "产品小类, 如 闸阀" },
                "apply":  {
                    "description": "报价要叠加的加价规则码 (可重复)。必须先用 action=rules 取真实码, 猜的会被静默丢弃。",
                    "oneOf": [
                        { "type": "string" },
                        { "type": "array", "items": { "type": "string" } }
                    ]
                },
                "keyword":  { "type": "string", "description": "客户子串检索 (匹配名称与询盘/RFQ 原文)" },
                "country":  { "type": "string" },
                "customer": { "type": "string" },
                "grade":    { "type": "string", "description": "客户等级 D/C/B/A/S" },
                "salesman": { "type": "string" },
                "order_no": { "type": "string" },
                "contract_no": { "type": "string" },
                "kind_asset": { "type": "string", "description": "(assets) 类型 cad|image|pdf|table|doc|video|slide" },
                "stage":    { "type": "string", "description": "(assets) 流程节点 quoting|inquiry|..." },
                "domain":   { "type": "string", "description": "(assets) 二级目录" },
                "name":     { "type": "string", "description": "(assets) 文件名关键字 / (customers) 客户名" },
                "include_suspect": { "type": "boolean", "description": "(contracts) true=包含金额离群行 (默认 false)" },
                "limit":    { "type": "integer", "description": "返回条数上限" }
            },
            "required": ["action"]
        })
    }

    fn capability_tags(&self) -> Vec<&'static str> {
        vec!["trade_kb", "foreign_trade", "pricing"]
    }

    fn execute(&self, args: &Value) -> Result<ToolOutput, String> {
        let value = self.dispatch(args)?;
        let content = serde_json::to_string(&value).map_err(|e| format!("序列化失败: {e}"))?;
        Ok(ToolOutput { success: true, content })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 空库上动作必须能跑通 (不 panic), 且「查不到」返回空而非错误。
    #[test]
    fn empty_db_returns_empty_not_error() {
        let dir = std::env::temp_dir().join(format!("nt_trade_kb_tool_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("t.sqlite3");
        let tool = TradeKbTool::new(&db);

        for action in ["price", "rules", "assets", "customers", "contracts"] {
            let out = tool
                .execute(&json!({ "action": action, "dn": "DN50", "model": "不存在的型号" }))
                .unwrap_or_else(|e| panic!("{action} 不该报错: {e}"));
            assert!(out.success, "{action} 应 success");
            let v: Value = serde_json::from_str(&out.content).unwrap();
            assert_eq!(v["count"], 0, "{action} 空库应 count=0");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_action_is_error_not_silent() {
        let dir = std::env::temp_dir().join(format!("nt_trade_kb_tool_ua_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tool = TradeKbTool::new(dir.join("t.sqlite3"));
        let err = tool.execute(&json!({ "action": "编造的动作" })).unwrap_err();
        assert!(err.contains("未知 action"), "应明确报未知 action, 实际: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 缺 action 必须报错, 不能默默返回「正常但无意义」的结果。
    #[test]
    fn missing_action_is_error() {
        let dir = std::env::temp_dir().join(format!("nt_trade_kb_tool_ma_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tool = TradeKbTool::new(dir.join("t.sqlite3"));
        assert!(tool.execute(&json!({ "dn": "DN50" })).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// quote 的 found=false 必须如实返回, 且不得给出 total (否则模型会把 None 当 0)。
    #[test]
    fn quote_miss_has_no_total() {
        let dir = std::env::temp_dir().join(format!("nt_trade_kb_tool_qm_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tool = TradeKbTool::new(dir.join("t.sqlite3"));
        let out = tool
            .execute(&json!({ "action": "quote", "dn": "DN50", "model": "没有这个型号" }))
            .unwrap();
        let v: Value = serde_json::from_str(&out.content).unwrap();
        assert_eq!(v["found"], false);
        assert!(v["total"].is_null(), "未命中时 total 必须为 null, 不能是 0");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 真库冒烟: 仅当默认路径存在时才跑 (CI 上不存在 ⇒ 自动跳过, 不算失败)。
    /// 目的: 保证**工具**在生产数据上的行为与 **CLI** 一致 —— 两者共用 store,
    /// 但参数名 (`kind_asset`) 与默认值可能漂移, 只有用真库才抓得到。
    #[test]
    fn real_db_smoke_when_present() {
        let path = TradeKbTool::default_db_path();
        if !path.is_file() {
            eprintln!("skip: 真库不存在 {:?}", path);
            return;
        }
        let tool = TradeKbTool::new(&path);
        assert!(tool.is_available(), "{path:?} 应可用");

        // 报价: 与 CLI 实测一致 (165 底价, 无加价 ⇒ total=165)
        let out = tool
            .execute(&json!({ "action": "quote", "dn": "DN50", "model": "英标暗杆闸阀" }))
            .expect("quote 应成功");
        let v: Value = serde_json::from_str(&out.content).unwrap();
        assert_eq!(v["found"], true, "{v}");
        assert_eq!(v["total"], 165.0, "真库底价应为 165: {v}");

        // 客户: 印尼必有记录 (CLI 实测 ≥2)
        let out = tool
            .execute(&json!({ "action": "customers", "country": "印尼", "limit": 2 }))
            .expect("customers 应成功");
        let v: Value = serde_json::from_str(&out.content).unwrap();
        assert!(v["count"].as_u64().unwrap_or(0) >= 1, "印尼客户不应为 0: {v}");

        // 合同默认必须挡掉离群金额 (放行后总额会是 201 万亿量级)
        let out = tool
            .execute(&json!({ "action": "contracts", "limit": 2000 }))
            .expect("contracts 应成功");
        let v: Value = serde_json::from_str(&out.content).unwrap();
        assert_eq!(v["count"], 776, "默认应排除 2 条离群行: {v}");
    }
}
