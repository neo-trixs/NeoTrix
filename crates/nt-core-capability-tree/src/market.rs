//! 能力市场清单 —— **纯数据**，两侧共读。
//!
//! ## 为什么清单在共享 crate 而不在 core 或 neobot
//!
//! `capability_invoke` 长期生产不可达，根因是**播种点在 core、挂载点在
//! neobot，而依赖方向固定 `core → neobot`** ⇒ 工作区里**没有任何 crate
//! 同时依赖两侧** ⇒ 注册表在服务进程里恒空。
//!
//! 而两侧**都能依赖本 crate**（`neotrix-neobot/Cargo.toml:42`）⇒ 把
//! 「这个能力是什么」这份**纯事实**放这里，是唯一能让两侧对上号的位置。
//!
//! ## 字段归属按语义切分（不是按「谁方便」）
//!
//! | 字段 | 语义 | 家 |
//! |---|---|---|
//! | `id` / `category` / `description` | **这个能力是什么** | **本清单**（纯数据） |
//! | `version` | **本仓实现版本** | 调用方（core 用 `env!`，neobot 用自己的） |
//! | `license` | **本仓的许可决策** | 调用方，但**共用本文件的串** |
//!
//! `version` 刻意**不在本清单里**：它是「实现所在 crate 的包版本」。
//! 若把它写成 `env!("CARGO_PKG_VERSION")`，在 core 里解析为 core 的版本、
//! 在 neobot 里解析为neobot 的版本 —— **同一份清单会静默报告不同版本**。
//!
//! ## 版本一致性
//!
//! `neotrix-core` 与 `neotrix-neobot` 都是 `version.workspace = true`
//! ⇒ 当前**天然同步**（同为 `0.23.0`）。
//! 由 `scripts/ops/check_version_sync.py` 持续守护：
//! 一旦有人解开继承而两边版本分叉，**门立即变红**。

use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

/// 市场元数据的**规范键名** —— 本 crate 是唯一定义处。
///
/// `neotrix-neobot::nt_capability_market::meta_keys` 必须**引用本处**，
/// 不得再硬编码字符串：两份键名会分叉，而 `metadata` 是
/// `HashMap<String, serde_json::Value>` ⇒ **键名拼错不会报错**，
/// 只会让值「读不出来」而静默降级。
pub mod keys {
    /// 版本号（市场必需，缺失即不可上架）
    pub const VERSION: &str = "market.version";
    /// 许可（市场必需，缺失即不可上架）
    pub const LICENSE: &str = "market.license";
    /// 市场分组（**架构轴 domain ≠ 市场轴 category**，混用会让目录随重构重排）
    pub const CATEGORY: &str = "market.category";
    /// 描述（缺失不阻断，但市场会显示为空）
    pub const DESCRIPTION: &str = "market.description";
}

/// 本仓自有实现的许可标识。
///
/// 「许可」是关于**本仓实现**的声明，不是关于能力概念的常量
/// ⇒ 但它必须是**同一个串**（core 与 neobot 两侧都写它），故放这里共用。
pub const TRADE_LICENSE: &str = "LicenseRef-NeoTrix-Internal";



/// 能力**是否可执行** —— 「执行器登记制」的记账字段。
///
/// # 为什么要有这个枚举（2026-10-06）
///
/// 本轮实测抓到 4 处「**上架了但不可用/是桩**」：
/// manifest id 与实现错层 · 金丝雀度量「被查过」而非「被执行过」·
/// 安全工具注册失败静默 · 执行器是阶段脚手架。
///
/// ⇒ 光有「清单」不够，**必须同时记账「它到底能不能干活」**，
/// 且这个记账要**可被机器校验**（见 `scripts/check-executor-registry.sh`），
/// 否则又是一条「写着健康、实际不能跑」的说法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Executability {
    /// **无可调用入口**（只有 engine 方法 / 只是知识包工厂）
    ///
    /// ⇒ 派发必然返 `None` ⇒ 调用方 fail-closed。
    /// 上架它**不等于**它能干活；描述里必须写明。
    DeclaredOnly,
    /// **有可调用入口，且已通过非桩证据测试**
    Executable,
    /// **有入口，但是脚手架**（各阶段业务逻辑未实现）
    ///
    /// 最危险的一档：能跑通、有产出、却没做实事
    /// （本轮 `foreign_trade_full_cycle` 即此档）。
    Scaffold,
}

/// 清单里的一条：**只含「这个能力是什么」**，不含版本/许可。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManifestEntry {
    /// 能力树节点 id（**与 `expect()` 登记的 id 逐字一致**）
    pub id: &'static str,
    /// 所属域（**架构轴**）—— 刻意**不含**在此的是 `category`（市场轴）之外的
    /// 任何「市场呈现面」字段。
    pub domain: crate::node::Domain,
    /// 市场分组（`trade/...`）
    pub category: &'static str,
    /// 人读描述
    pub description: &'static str,
    /// 可执行性记账（见 [`Executability`]）
    pub executability: Executability,
    /// 检索标签 —— 投影成 `CapabilityDescriptor::tags`，
    /// 是 `planner::score_descriptor` 里**权重最高的一档（3.0）**。
    /// 不填则该维度整档失效，相关性退化为「只靠 id 与描述」。
    pub tags: &'static [&'static str],
    /// 入参 schema（**JSON 文本**）—— 见 [`Self::input_schema`]。
    ///
    /// **刻意用 `&'static str` 而非 `serde_json::Value`**：
    /// 本结构是 `Copy` 且以 `const` 数组承载，而 `Value` 既非 `Copy`
    /// 也不可在 `const` 上下文构造 ⇒ 存文本、运行时解析。
    /// （改成 `Value` 会连带毁掉 `Copy` 与两个 `const` 清单，属过度改动。）
    pub input_schema_json: Option<&'static str>,
}

impl ManifestEntry {
    /// 解析入参 schema。`None` = 未声明。
    ///
    /// 解析失败**返回 `None` 而非 panic**：清单是 `const`，
    /// 里面写坏 JSON 属编译期就该发现的事，但 `const` 无法校验 ⇒
    /// 这里静默降级为「未声明」，交由调用方的 fail-closed 门拒掉。
    pub fn input_schema(&self) -> Option<serde_json::Value> {
        self.input_schema_json.and_then(|s| serde_json::from_str(s).ok())
    }
}

/// 贸易能力的市场清单（**8 条**）。
///
/// # 前 6 条是**既有契约**（`7187e0b9`，2026-10-03，早于本轮），不是编造
///
/// 每个 id 都能在对应实现模块里找到**字面同串 + 注册调用**：
///
/// | id | 实现模块 |
/// |---|---|
/// | `NT-MEMORY::trade::trade_product_spec` | `l4_emotion/nt_memory/nt_trade_product_spec.rs` |
/// | `NT-MIND::trade::trade_quote_negotiation` | `l1_action/nt_act/nt_act_trade/quote_negotiation.rs` |
/// | `NT-MIND::trade::trade_production_logistics` | `…/production_logistics.rs` |
/// | `NT-MIND::trade::trade_finance_compliance` | `…/finance_compliance.rs` |
/// | `NT-MIND::trade::foreign_trade_full_cycle` | `…/full_cycle.rs` |
/// | `NT-ACT::nt_act_trade::trade_kb` | `…/nt_trade_kb/` + `…/tree_dispatch.rs::dispatch_trade_kb` |
///
/// # 后 2 条（2026-10-26 补齐）：JSON 有、编译期没有 ⇒ 回退会静默丢能力
///
/// `trade_product_queue` / `trade_product_customers` 自始只存在于
/// `config/market-manifest.json`（`git log -S` 无编译期历史），而
/// [`runtime_manifest_entries`] 在 JSON 缺失/损坏时回退本常量 ⇒ 那两条
/// 能力会**凭空消失**，且回退路径不报错（见 `运行期清单与编译期的id集合相等`）。
/// 两者走跨进程 HTTP（`nt_trade_product_client`），事实源在产品侧，
/// 仓内只做传输与派发（`tree_dispatch.rs` 两个 `dispatch_trade_product_*`）。
///
/// | id | 派发面 |
/// |---|---|
/// | `NT-ACT::nt_act_trade::trade_product_queue` | `…/tree_dispatch.rs::dispatch_trade_product_queue` |
/// | `NT-ACT::nt_act_trade::trade_product_customers` | `…/tree_dispatch.rs::dispatch_trade_product_customers` |
///
/// # 历史注记（2026-10-10）：曾有另一套点号 id 能力
/// （`trade.price_calculator` 等 4 个，随旧 `TradeCapabilityRegistry`
/// 一并删除）——核对清单时勿与之混淆。本段保留仅为解释那段历史，
/// 现已无第二套注册表。
pub const TRADE_MANIFEST: &[ManifestEntry] = &[
    ManifestEntry {
        id: "NT-MEMORY::trade::trade_product_spec",
        domain: crate::node::Domain::Memory,
        category: "trade/product-spec",
        description: "贸易产品规格生成（L4 memory 侧）",
        // 2026-10-21 订正：执行器已就位（`dispatch_trade_product_spec`，
        //   neotrix-core/src/l4_emotion/nt_memory/nt_trade_product_spec.rs:902，
        //   自注册 + 5 处调用点）⇒ 可执行性改 `Executable`，与
        //   config/market-manifest.json 的 `executable` 对齐。
        executability: Executability::Executable,
        // 入参 schema 仍**未声明**（JSON 侧同为 null ⇒ 一致）：
        //    填一个"看起来合理"的 schema 就是臆造（正是 planner 判据要治的病）。
        tags: &["trade", "product", "spec"],
        input_schema_json: None,
    },
    ManifestEntry {
        id: "NT-MIND::trade::trade_quote_negotiation",
        domain: crate::node::Domain::Mind,
        category: "trade/quote",
        description: "报价谈判",
        // 实测：顶层 `execute_quote_negotiation` + serde 三元组 ⇒ 可派发
        executability: Executability::Executable,
        tags: &["trade", "quote", "negotiation"],
        // 取证自 `tree_dispatch.rs:62-67` 的 `Args` 结构：
        //   requirement / product_spec / market_env —— serde **无 Option 无 default**
        //   ⇒ 三者**均为必填**，缺失会在反序列化处 fail-closed。
        // 内层结构未展开：RequirementConfirmation/ProductSpec/MarketEnvironment
        //    字段众多，未逐字段取证前**不臆造**，故留空 object（= any）。
        input_schema_json: Some(
            r#"{"type":"object","properties":{"requirement":{"type":"object"},"product_spec":{"type":"object"},"market_env":{"type":"object"}},"required":["requirement","product_spec","market_env"]}"#,
        ),
    },
    ManifestEntry {
        id: "NT-MIND::trade::trade_production_logistics",
        domain: crate::node::Domain::Mind,
        category: "trade/logistics",
        description: "生产物流",
        // 2026-10-21 订正：执行器已就位（`ensure_production_logistics_dispatcher`，
        //   neotrix-core/src/l1_action/nt_act/nt_act_trade/production_logistics.rs:1424，
        //   内部 register_dispatcher；被 entry/nt_capabilities.rs、nt_crystal_serve.rs ×3、
        //   consciousness_runtime.rs、tree_dispatch.rs 调用）⇒ 可执行性改 `Executable`，
        //   与 config/market-manifest.json 的 `executable` 对齐。
        executability: Executability::Executable,
        tags: &["trade", "logistics", "production"],
        input_schema_json: Some(
            r#"{"type":"object","properties":{"op":{"type":"string","description":"操作名（create_production_order / aql_plan / …）"}},"required":["op"]}"#,
        ),
    },
    ManifestEntry {
        id: "NT-MIND::trade::trade_finance_compliance",
        domain: crate::node::Domain::Mind,
        category: "trade/finance",
        description: "金融合规",
        // 2026-10-21 订正：执行器已就位（`ensure_finance_compliance_dispatcher`，
        //   neotrix-core/src/l1_action/nt_act/nt_act_trade/finance_compliance.rs:943，
        //   内部 register_dispatcher；被 entry/nt_capabilities.rs、nt_crystal_serve.rs ×3、
        //   tree_dispatch.rs 调用）⇒ 可执行性改 `Executable`，
        //   与 config/market-manifest.json 的 `executable` 对齐。
        executability: Executability::Executable,
        tags: &["trade", "finance", "compliance"],
        input_schema_json: Some(
            r#"{"type":"object","properties":{"op":{"type":"string","description":"操作名（review_contract / record_payment / review_lc / process_collection / complete_settlement / apply_tax_refund）"}},"required":["op"]}"#,
        ),
    },
    ManifestEntry {
        id: "NT-MIND::trade::foreign_trade_full_cycle",
        domain: crate::node::Domain::Mind,
        category: "trade/full-cycle",
        // **诚实标注**：该能力的执行器目前是**阶段脚手架**——
        // 17 个阶段的业务逻辑全是注释，函数只推进状态机（实测 2026-10-06）。
        // ⇒ 上架它不等于它能干活。详见 FOLLOWUP-TASKS P0.4。
        description: "外贸全链（⚠️ 当前为阶段脚手架，未含各阶段业务逻辑）",
        // 能跑通、有产出、却**没做实事** ⇒ 最危险的一档
        executability: Executability::Scaffold,
        tags: &["trade", "full-cycle"],
        // 取证自 `tree_dispatch.rs:45`：`input` 整体反序列化为 `TradeContext`。
        // `TradeContext` 字段未逐项取证 ⇒ 只声明"顶层是个 object"，
        //    不编造字段名。该能力是 Scaffold：schema 能过不代表它能干活。
        input_schema_json: Some(r#"{"type":"object"}"#),
    },
    ManifestEntry {
        // 外贸知识库（2026-10-10）。与上面几个「只有知识包/没有执行器」的
        //    trade 能力不同：这条**有真实数据后端**（SQLite KB，26 份已核对
        //    价格表 + 2616 客户 + 778 合同 + 30842 资产）与真实派发器
        //    （`tree_dispatch::dispatch_trade_kb`）。
        id: "NT-ACT::nt_act_trade::trade_kb",
        domain: crate::node::Domain::Act,
        category: "trade/kb",
        description: "外贸知识库确定性查询（价格/报价装配/加价规则/客户/合同/资产；精确 SQL + 溯源，算术在程序不在模型）",
        executability: Executability::Executable,
        tags: &["trade", "kb", "pricing", "quote", "customer", "contract"],
        // 取证自 `nt_trade_kb/tool.rs::TradeKbTool::input_schema()` ——
        // 该 schema 是**跑得通的实现**的一部分，不是先写 schema 再凑实现。
        input_schema_json: Some(
            r#"{"type":"object","properties":{"action":{"type":"string","enum":["stats","price","quote","rules","assets","customers","contracts"]},"model":{"type":"string"},"dn":{"type":"string"},"pn":{"type":"string"},"kind":{"type":"string"},"supplier":{"type":"string"},"subcategory":{"type":"string"},"apply":{"oneOf":[{"type":"string"},{"type":"array","items":{"type":"string"}}]},"keyword":{"type":"string"},"country":{"type":"string"},"customer":{"type":"string"},"grade":{"type":"string"},"salesman":{"type":"string"},"order_no":{"type":"string"},"contract_no":{"type":"string"},"kind_asset":{"type":"string"},"stage":{"type":"string"},"domain":{"type":"string"},"name":{"type":"string"},"include_suspect":{"type":"boolean"},"limit":{"type":"integer"}},"required":["action"]}"#,
        ),
    },
    // 以下 2 条：2026-10-26 从 `config/market-manifest.json` 反向补齐。
    //   schema 与 JSON 逐字等价（含 `"required":[]`）——对账测试按
    //   `serde_json::Value` 语义比较，少写 `required` 会当场红。
    ManifestEntry {
        id: "NT-ACT::nt_act_trade::trade_product_queue",
        domain: crate::node::Domain::Act,
        category: "trade/product-queue",
        description: "贸易产品（独立部署）的统一待办队列：信用证/出运/合同/询盘各下一步",
        executability: Executability::Executable,
        tags: &["trade", "product", "queue"],
        input_schema_json: Some(
            r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200}},"required":[]}"#,
        ),
    },
    ManifestEntry {
        id: "NT-ACT::nt_act_trade::trade_product_customers",
        domain: crate::node::Domain::Act,
        category: "trade/product-customers",
        description: "贸易产品（独立部署）的客户表",
        executability: Executability::Executable,
        tags: &["trade", "product", "customers"],
        input_schema_json: Some(
            r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200}},"required":[]}"#,
        ),
    },
];

/// e2e 测试已真跑通（真 spawn 二进制）。
/// Office 原生能力的市场清单（**1 条**，2026-10-14）。
///
/// # 为什么是独立清单而不是并入 TRADE_MANIFEST
///
/// - 域不同：本条是 `Act`（`nt_file_ability` L1 叶子），TRADE 条是 `Memory`/`Mind`；
/// - TRADE 清单是**既有契约**（`7187e0b9`），不动它，只在 `all_manifest_entries` 处并链。
///   调用方一律走 [`manifest_entry`] / [`all_manifest_entries`]，不得再直接
///   `TRADE_MANIFEST.iter()`（那会漏掉本条，重演 2026-10-08「已上架却报未上架」）。
pub const OFFICE_MANIFEST: &[ManifestEntry] = &[
    ManifestEntry {
        id: "NT-ACT::nt_file_ability::office",
        domain: crate::node::Domain::Act,
        category: "file/office",
        description: "Office 原生读写（XLSX/DOCX/CSV 读表/回写/公式求值/占位符替换/审计；单原生后端直通）",
        // 实测依据：`nt_office.rs` 原生后端 10 op 全有真实现（非脚手架），
        // `nt_office_run_chain` 为直通链；派发器由 core 侧 `tree_dispatch`
        // 以同 id 经 `register_dispatcher` 注册（`SpineExecutor` 桥，不手写新执行器类型）。
        executability: Executability::Executable,
        tags: &["office", "xlsx", "docx", "csv", "file"],
        // 取证自 `nt_office.rs:32-43` 的 `OFFICE_OP_TABLE`（10 个真 op 名）与
        // `nt_office_run_chain(op_name, path, kv)` 的签名：`op` 必填且枚举锁死
        // 10 个真名，`path` 必填；其余 Kv 键随 op 而变（xlsx_write 的表头/行、
        // docx_replace 的 find/replace…）⇒ 不逐键臆造，保持开放 object。
        input_schema_json: Some(
            r#"{"type":"object","properties":{"op":{"type":"string","enum":["xlsx_read","xlsx_write","xlsx_edit","xlsx_eval","docx_replace","docx_merge","doc_info","doc_inspect","doc_parse","csv_read"]},"path":{"type":"string"}},"required":["op","path"]}"#,
        ),
    },
];


/// 运行时清单 JSON 的默认相对路径（仓库布局）。
const RUNTIME_MANIFEST_REL: &str = "config/market-manifest.json";

/// 查找运行时清单：env 显式路径 > cwd > 可执行文件旁 > 源码树（测试/开发）。
///
/// 找不到**不是错误**：回退编译期 const（fail-safe）。
fn find_runtime_manifest() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("NT_MARKET_MANIFEST") {
        let p = p.trim();
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    let mut candidates = vec![PathBuf::from(RUNTIME_MANIFEST_REL)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(RUNTIME_MANIFEST_REL));
            candidates.push(dir.join("..").join(RUNTIME_MANIFEST_REL));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(RUNTIME_MANIFEST_REL),
    );
    candidates.into_iter().find(|p| p.is_file())
}

/// 把 JSON 文本解析为清单条目。
///
/// 所有字符串都 `Box::leak` 成 `'static`：`ManifestEntry` 是 `Copy` 且字段为
/// `&'static str`，而运行时外部化必然产生拥有所有权的 `String`。**一次性、
/// 有界**（清单条数 × 字段数），不是每次调用泄漏 —— 这是保留既有 `Copy`
/// 契约、避免把 `ManifestEntry` 改成 `String` 牵动 `dispatch.rs` 等全部调用方
/// 的最小代价。不得在热路径（每次 invoke）调用本函数。
fn parse_manifest_json(text: &str) -> Result<Vec<ManifestEntry>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let array = value
        .as_array()
        .ok_or_else(|| "清单根必须是数组".to_owned())?;
    if array.is_empty() {
        return Err("清单数组为空（拒绝用空清单覆盖编译期清单）".to_owned());
    }
    let mut out = Vec::with_capacity(array.len());
    for (i, item) in array.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("第 {i} 条不是对象"))?;
        let id = obj
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| format!("第 {i} 条 id 必须是非空字符串"))?;
        let domain_raw = obj
            .get("domain")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("第 {i} 条 domain 必须是字符串"))?;
        let domain = crate::node::Domain::parse(domain_raw)
            .ok_or_else(|| format!("第 {i} 条 domain 未知: {domain_raw:?}"))?;
        let category = obj
            .get("category")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("第 {i} 条 category 必须是字符串"))?;
        let description = obj
            .get("description")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("第 {i} 条 description 必须是字符串"))?;
        let executability_raw = obj
            .get("executability")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("第 {i} 条 executability 必须是字符串"))?;
        let executability = match executability_raw {
            "declared_only" => Executability::DeclaredOnly,
            "executable" => Executability::Executable,
            "scaffold" => Executability::Scaffold,
            other => return Err(format!("第 {i} 条 executability 未知: {other:?}")),
        };
        let tags_raw = obj
            .get("tags")
            .and_then(|v| v.as_array())
            .ok_or_else(|| format!("第 {i} 条 tags 必须是数组"))?;
        let mut tags: Vec<&'static str> = Vec::with_capacity(tags_raw.len());
        for (j, t) in tags_raw.iter().enumerate() {
            let s = t
                .as_str()
                .ok_or_else(|| format!("第 {i} 条 tags[{j}] 必须是字符串"))?;
            tags.push(Box::leak(s.to_owned().into_boxed_str()));
        }
        let input_schema_json = match obj.get("input_schema") {
            Some(serde_json::Value::Null) | None => match obj.get("input_schema_json") {
                None | Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(s)) => {
                    Some(Box::leak(s.clone().into_boxed_str()) as &'static str)
                }
                Some(_) => {
                    return Err(format!("第 {i} 条 input_schema_json 必须是字符串或 null"))
                }
            },
            // 外部化清单优先用**对象**（人读/可 diff），运行时序列化成文本。
            Some(v) => {
                let s = serde_json::to_string(v)
                    .map_err(|e| format!("第 {i} 条 input_schema 序列化失败: {e}"))?;
                Some(Box::leak(s.into_boxed_str()) as &'static str)
            }
        };
        out.push(ManifestEntry {
            id: Box::leak(id.to_owned().into_boxed_str()),
            domain,
            category: Box::leak(category.to_owned().into_boxed_str()),
            description: Box::leak(description.to_owned().into_boxed_str()),
            executability,
            tags: {
                let leaked: &'static [&'static str] = Box::leak(tags.into_boxed_slice());
                leaked
            },
            input_schema_json,
        });
    }
    Ok(out)
}

/// 编译期清单的合并副本（运行时 JSON 缺失/损坏时的回退）。
fn compiled_manifest_entries() -> &'static [ManifestEntry] {
    static FALLBACK: OnceLock<&'static [ManifestEntry]> = OnceLock::new();
    FALLBACK.get_or_init(|| {
        let mut entries = Vec::with_capacity(TRADE_MANIFEST.len() + OFFICE_MANIFEST.len());
        entries.extend_from_slice(TRADE_MANIFEST);
        entries.extend_from_slice(OFFICE_MANIFEST);
        let leaked: &'static [ManifestEntry] = Box::leak(entries.into_boxed_slice());
        leaked
    })
}

/// 运行时清单（JSON 优先，编译期 const 回退）—— 进程内只解析一次。
///
/// 为什么外部化（B5，2026-10-20 P0）：清单是**纯数据**，此前写死在 `const`
/// 里 ⇒ 增删一条能力要改 Rust + 全量重编。外部化后改 JSON 即可，重编只剩
/// 真正的代码变更。
///
/// 本函数是**一次性**解析（`OnceLock`）；热更走
/// [`reload_runtime_manifest`]（覆盖层），两者分工：
/// `OnceLock` = 首次兜底（读一次，永久有效）；覆盖层 = 可替换的当前值。
fn runtime_manifest_entries() -> &'static [ManifestEntry] {
    static RUNTIME: OnceLock<&'static [ManifestEntry]> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        let Some(path) = find_runtime_manifest() else {
            // 不静默（与下面的损坏分支对齐）：JSON 找不到时只跑了编译期清单，
            // 只存在于 JSON 里的能力此刻不存在 ⇒ 必须说清楚，否则改 JSON 的人
            // 会以为它在生效（2026-10-26 补齐：两个 trade_product_* 正因此
            // 在回退路径上凭空消失）。
            eprintln!(
                "[market] 未找到运行时清单 {}（当前目录/可执行文件同级/仓根均无）⇒ 只用编译期 {} 条；JSON 独有条目不生效",
                RUNTIME_MANIFEST_REL,
                compiled_manifest_entries().len()
            );
            return compiled_manifest_entries();
        };
        match std::fs::read_to_string(&path)
            .map_err(|e| format!("读取失败: {e}"))
            .and_then(|text| parse_manifest_json(&text))
        {
            Ok(entries) => {
                let leaked: &'static [ManifestEntry] = Box::leak(entries.into_boxed_slice());
                leaked
            }
            Err(e) => {
                // 不静默：坏清单若静默回退，改 JSON 的人会以为生效了。
                eprintln!(
                    "[market] 运行时清单 {} 不可用（{e}）⇒ 回退编译期清单；本次改动不生效",
                    path.display()
                );
                compiled_manifest_entries()
            }
        }
    })
}

/// 运行时清单的**热更覆盖层**。
///
/// # 为什么需要它（ADR P0 动作 5 的补齐，2026-10-20）
///
/// `runtime_manifest_entries` 是 `OnceLock` ⇒ **进程内只解析一次**
/// ⇒ 改 `config/market-manifest.json` 必须重启进程。
/// 而同一批改造里**插件侧已经热更**（`/v1/capabilities/reload`）
/// ⇒ **两个平面的热更语义不一致**（市场侧仍是「改了要重启」）。
///
/// # 有界性（诚实的代价）
///
/// [`ManifestEntry`] 的字段是 `&'static str`（见其定义处的取舍说明），
/// 而运行时外部化必然产生拥有所有权的 `String` ⇒ 解析一次泄漏一份
/// （`Box::leak`）。热更**每次**都重新解析 ⇒ 每次泄漏一份。
/// ⇒ 用 [`MAX_RUNTIME_RELOADS`] 给热更次数封顶（超出即报错，提示重启进程），
/// 保证**长跑进程的泄漏有界**。
fn runtime_overlay() -> &'static RwLock<RuntimeOverlay> {
    static OVERLAY: OnceLock<RwLock<RuntimeOverlay>> = OnceLock::new();
    OVERLAY.get_or_init(|| RwLock::new(RuntimeOverlay::default()))
}

/// 覆盖层状态：当前清单 + 已热更次数 + 历史版本栈。
#[derive(Debug, Default)]
struct RuntimeOverlay {
    /// 当前生效的运行时清单（`None` = 未热更 ⇒ 走 `OnceLock` 那一份）。
    entries: Option<&'static [ManifestEntry]>,
    /// 已热更次数（封顶用）。
    reloads: usize,
    /// 历史版本栈（栈顶最近）⇒ 市场清单的**回滚**材料。
    history: Vec<&'static [ManifestEntry]>,
}

/// 市场清单回滚栈深度上限（每份都占一份泄漏 ⇒ 必须有界）。
pub const MAX_MARKET_HISTORY: usize = 8;

/// 运行时清单热重载次数上限（每次热更泄漏一份解析产物 ⇒ 必须有界）。
pub const MAX_RUNTIME_RELOADS: usize = 256;

/// **热重载**运行时清单（`config/market-manifest.json` 或 `NT_MARKET_MANIFEST`）。
///
/// 返回生效条目数。
///
/// - `Ok(n)`：`n > 0` = 已装入 n 条运行时清单；**`n == 0` = 没有运行时清单文件**
///   （继续用编译期清单，**不是错误** —— 文件缺失是合法部署形态）。
/// - `Err(..)`：文件在但**读不了 / 解析不了 / 条目非法** ⇒ **保持旧清单不动**。
///
/// # 失败语义（fail-closed）
///
/// 绝不「热更失败 ⇒ 换成编译期清单」—— 那会把「已上架能力」悄悄变成
/// 「没上架」，是比不热更更坏的结果。
///
/// # 有界
///
/// 每次热更都会泄漏一份解析产物（见 [`runtime_overlay`] 的说明）⇒
/// 超过 [`MAX_RUNTIME_RELOADS`] 次即拒绝（提示重启进程）。
pub fn reload_runtime_manifest() -> Result<usize, String> {
    let Some(path) = find_runtime_manifest() else {
        // 没有运行时清单文件 ⇒ 继续用编译期清单（合法部署形态，不是错误）。
        return Ok(0);
    };
    reload_runtime_manifest_from(&path)
}

/// 从**指定路径**热重载运行时清单（[`reload_runtime_manifest`] 的可测内核）。
///
/// 拆开是为了让测试不必改全局环境变量（`NT_MARKET_MANIFEST`）——
/// 环境变量是**进程级全局**，多测并行时会互相踩。
pub fn reload_runtime_manifest_from(path: &std::path::Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("读取失败: {e}"))?;
    let entries = parse_manifest_json(&text)?;
    let leaked: &'static [ManifestEntry] = Box::leak(entries.into_boxed_slice());
    let mut guard = runtime_overlay()
        .write()
        .map_err(|e| format!("运行时清单覆盖层锁中毒: {e}"))?;
    if guard.reloads >= MAX_RUNTIME_RELOADS {
        return Err(format!(
            "运行时清单热重载次数已达上限（{MAX_RUNTIME_RELOADS}）⇒ 请重启进程（每次热更会泄漏一份解析产物）"
        ));
    }
    guard.reloads += 1;
    // 旧版本入历史栈 ⇒ 市场清单也有「一键退版」（与插件侧回滚栈对称）。
    //
    // 覆盖层还没装过时（进程刚启动、当前生效的是 `OnceLock` 那份），
    // **必须把那份也入栈** —— 否则第一次热更就没有「上一版」可退
    // （实测：启动后直接 `/reload` ⇒ `rollback_ready = 0` ⇒ 退不回启动态）。
    let previous = guard.entries.or_else(|| Some(runtime_manifest_entries()));
    if let Some(previous) = previous {
        guard.history.push(previous);
        while guard.history.len() > MAX_MARKET_HISTORY {
            guard.history.remove(0);
        }
    }
    guard.entries = Some(leaked);
    Ok(leaked.len())
}

/// **回滚**市场清单到上一版（与插件侧 `/v1/capabilities/rollback` 对称）。
///
/// 返回回滚后的条目数。
///
/// - `Ok(n)`：已换回上一版（`n` = 该版条目数）。
/// - `Err(..)`：没有可回滚的版本（**如实报错**，不静默）。
///
/// **可逆**：被换下的当前版会压回栈顶 ⇒ 再调一次即前滚。
pub fn rollback_runtime_manifest() -> Result<usize, String> {
    let mut guard = runtime_overlay()
        .write()
        .map_err(|e| format!("运行时清单覆盖层锁中毒: {e}"))?;
    let previous = guard
        .history
        .pop()
        .ok_or_else(|| "市场清单没有可回滚的版本".to_owned())?;
    let current = guard.entries;
    guard.entries = Some(previous);
    if let Some(cur) = current {
        guard.history.push(cur);
    }
    Ok(previous.len())
}

/// 市场清单当前有几版可回滚（上报用）。
pub fn market_rollback_ready() -> usize {
    runtime_overlay()
        .read()
        .map(|g| g.history.len())
        .unwrap_or(0)
}

/// 当前生效的运行时清单（覆盖层优先 ⇒ `OnceLock` 兜底）。
fn effective_runtime_manifest() -> &'static [ManifestEntry] {
    match runtime_overlay().read() {
        Ok(guard) => match guard.entries {
            Some(entries) => entries,
            None => runtime_manifest_entries(),
        },
        // 锁中毒 ⇒ 退回一次性解析那份（fail-safe：宁可旧清单，不可空清单）。
        Err(_) => runtime_manifest_entries(),
    }
}

/// 按 id 查清单条目（**覆盖两个清单 + 运行时 JSON**）。
///
/// # 为什么需要它（2026-10-08）
///
/// `TRADE_MANIFEST` 原是唯一 id 源，于是**只看贸易清单**的调用方
/// 即「已上架且已接线的真实能力，在晶体 CLI 上被报成『能力未上架』」。
/// ⇒ 需要「这个 id 是什么」的地方必须走本函数，
/// 不得再直接 `TRADE_MANIFEST.iter()`。
pub fn manifest_entry(id: &str) -> Option<&'static ManifestEntry> {
    all_manifest_entries().find(|e| e.id == id)
}

/// **全部清单条目** —— 两侧共读的唯一 id 源（运行时 JSON 优先，const 回退）。
///
/// 热更后取的是**覆盖层**那份（[`reload_runtime_manifest`]）。
pub fn all_manifest_entries() -> impl Iterator<Item = &'static ManifestEntry> {
    effective_runtime_manifest().iter()
}

/// 全部可上架 id（清单顺序稳定）。
pub fn manifest_ids() -> Vec<&'static str> {
    all_manifest_entries().map(|e| e.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 清单id唯一且非空() {
        let mut ids: Vec<&str> = TRADE_MANIFEST.iter().map(|e| e.id).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "清单 id 重复会让反向核对永远红");
        assert!(TRADE_MANIFEST.iter().all(|e| !e.id.trim().is_empty()));
    }

    #[test]
    fn 键名与neobot_门面一致() {
        // 本 crate 是唯一定义处；neobot 的 meta_keys 必须引用这里。
        assert_eq!(keys::VERSION, "market.version");
        assert_eq!(keys::LICENSE, "market.license");
        assert_eq!(keys::CATEGORY, "market.category");
        assert_eq!(keys::DESCRIPTION, "market.description");
    }

    /// 清单 id 必须是**能力树 id 形态**（含两个 `::`），否则反向核对照不上。
    /// 清单 id 必须是**能力树 id** 形态（`域::模块::实例`，`::` 恰 2 次）。
    /// 走 `all_manifest_entries` 而非单清单：单清单迭代会漏掉另一份，形态门即失效。
    #[test]
    fn 清单id是能力树形态() {
        for e in all_manifest_entries() {
            assert_eq!(
                e.id.matches("::").count(),
                2,
                "id 应为 `域::模块::实例` 形态，实得 {:?}",
                e.id
            );
        }
    }

    /// 清单非空。
    #[test]
    fn 清单非空() {
        assert!(!TRADE_MANIFEST.is_empty(), "清单为空 ⇒ 市场无从展示");
    }
}
#[cfg(test)]
mod two_manifest_tests {
    use super::*;

    /// 两个清单的 id 必须全局唯一 —— 否则 `manifest_entry` 只能命中其中一个，
    /// 而播种侧是「先到先得」，会出现「查到 A、跑的是 B」。
    #[test]
    fn 两清单id全局唯一() {
        let ids = manifest_ids();
        let mut d = ids.clone();
        d.sort_unstable();
        d.dedup();
        assert_eq!(d.len(), ids.len(), "两清单之间 id 重复");
    }


    /// `manifest_ids()` 必须覆盖两个编译期清单（防止又有人只迭代贸易清单）。
    /// 不断言具体条数：运行时 JSON 可以**只改 JSON 新增**能力，条数会变；
    /// 锁的是「编译期下界 + office 覆盖」，不是快照相等。
    #[test]
    fn ids覆盖两个清单() {
        assert!(
            manifest_ids().len() >= TRADE_MANIFEST.len() + OFFICE_MANIFEST.len(),
            "运行时清单不得少于编译期回退清单（否则 JSON 漏条）"
        );
        assert!(
            manifest_ids().contains(&"NT-ACT::nt_file_ability::office"),
            "office 条必须在 id 源里，否则又是「已上架却报未上架」"
        );
    }
    /// **S1.1 不变量**：声明了 schema 的条目，其 schema 必须**真能解析**。
    ///
    /// ## 为什么锁这条
    /// `input_schema_json` 是 `&'static str`，`const` 上下文**无法校验 JSON** ⇒
    /// 写错一个逗号要到运行时才炸，而运行时路径是「能力上架后模型调用时才炸」。
    /// ⇒ 必须在单测里把每条都 parse 一遍。
    #[test]
    fn 声明的schema必须能解析() {
        for e in all_manifest_entries() {
            if e.input_schema_json.is_none() {
                continue;
            }
            let v = e
                .input_schema()
                .unwrap_or_else(|| panic!("⭐⭐ {} 的 schema 解析失败：{:?}", e.id, e.input_schema_json));
            assert_eq!(
                v["type"], "object",
                "⭐ {} 的 schema 顶层必须是 object（适配器都整体反序列化）",
                e.id
            );
        }
    }

    /// **S1.1 不变量**：`tags` 不得为空 —— 它是 `score_descriptor` 权重最高的一档（3.0），
    /// 空 tags 会让该维度整档失效。
    #[test]
    fn 每条都必须有检索标签() {
        for e in all_manifest_entries() {
            assert!(
                !e.tags.is_empty(),
                "⭐⭐ {} 的 tags 为空 ⇒ planner 相关性打分丢掉权重最高的一档",
                e.id
            );
            assert!(
                e.tags.contains(&"trade") || e.id.contains("file_ability"),
                "⭐ {} 的 tags 应含领域词（现 {:?}）",
                e.id,
                e.tags
            );
        }
    }

    /// **取证纪律锁**：无执行器的能力**不得**声明 schema。
    ///
    /// 3 个 `DeclaredOnly` 能力没有适配器 ⇒ 入参形状无从取证。
    /// 一旦有人给它们填了 schema，那就是**臆造**（planner 判据明令禁止），
    /// 且模型会照着臆造的 schema 拼参数 ⇒ 必然反序列化失败。
    #[test]
    fn 无执行者的能力不得声明schema() {
        for e in all_manifest_entries() {
            if e.executability == Executability::DeclaredOnly {
                assert!(
                    e.input_schema_json.is_none(),
                    "⭐⭐⭐ {} 是 DeclaredOnly（无适配器⇒无从取证），                     声明 schema 即臆造，模型会照它拼参数然后必然失败",
                    e.id
                );
            }
        }
    }

    /// 外部化清单（B5）必须**至少覆盖**编译期回退清单，且共有条目逐字段一致。
    ///
    /// 这是**单向**断言（JSON ⊇ 编译期）。反方向由
    /// [`运行期清单与编译期的id集合相等`] 负责 —— 那条是 2026-10-26 补的，
    /// 因为只断言单向会允许「JSON 有、编译期没有」的条目存在，
    /// 而它们正好是回退时凭空消失的那批。
    #[test]
    fn json清单是编译期清单的超集() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config/market-manifest.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("缺少 {}（B5 外部化真源）: {e}", path.display()));
        let parsed = parse_manifest_json(&text).expect("运行时清单必须可解析");
        for compiled in TRADE_MANIFEST.iter().chain(OFFICE_MANIFEST.iter()) {
            let hit = parsed
                .iter()
                .find(|e| e.id == compiled.id)
                .unwrap_or_else(|| panic!("JSON 漏掉编译期条目 {}", compiled.id));
            assert_eq!(hit.domain, compiled.domain, "{} domain 漂移", compiled.id);
            assert_eq!(hit.category, compiled.category, "{} category 漂移", compiled.id);
            assert_eq!(
                hit.description, compiled.description,
                "{} description 漂移",
                compiled.id
            );
            assert_eq!(
                hit.executability, compiled.executability,
                "{} executability 漂移",
                compiled.id
            );
            assert_eq!(hit.tags, compiled.tags, "{} tags 漂移", compiled.id);
            assert_eq!(
                hit.input_schema(),
                compiled.input_schema(),
                "{} input_schema 语义漂移",
                compiled.id
            );
        }
    }

    /// 双向对账（2026-10-26 补）：JSON 与编译期的 **id 集合必须相等**。
    ///
    /// # 为什么反方向必须断言
    ///
    /// 运行期清单是**服务面**（`all_manifest_entries` 读它），编译期常量是
    /// **回退面**（JSON 缺失/损坏时用）。只断言一个方向（见上一条）就允许
    /// 「JSON 有、编译期没有」的条目存在 ⇒ 回退时这些能力凭空消失且不告警。
    /// 实测代价：`trade_product_queue` / `trade_product_customers` 这样活了
    /// 5 天（2026-10-21 记录 → 2026-10-26 补齐，见 `ce9eaf03a`）。
    ///
    /// # 为什么是「相等」而不是「允许 JSON 领先」（本轮裁决）
    ///
    /// 一条能力要能被派发，必须有 Rust 侧 `register_dispatcher` / `pairs` 登记；
    /// 一个只在 JSON 里出现的 id **事实上不可执行** ⇒ 它是「编译期落后」，
    /// 不是「新能力」。B5 的收益不受影响：description / tags / input_schema /
    /// executability 仍可只在 JSON 里改，只有 **id 增删**要求两侧同时动。
    ///
    /// 这里刻意**直接读文件并解析**，不走 [`runtime_manifest_entries`]：
    /// 那条在文件缺失时会回退编译期清单 ⇒ 两侧恒等，断言变成空转。
    #[test]
    fn 运行期清单与编译期的id集合相等() {
        use std::collections::BTreeSet;

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config/market-manifest.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("缺少 {}（B5 外部化真源）: {e}", path.display()));
        let runtime = parse_manifest_json(&text).expect("运行时清单必须可解析");

        let compiled: BTreeSet<&str> = TRADE_MANIFEST
            .iter()
            .chain(OFFICE_MANIFEST.iter())
            .map(|e| e.id)
            .collect();
        let served: BTreeSet<&str> = runtime.iter().map(|e| e.id).collect();

        let only_runtime: Vec<&&str> = served.difference(&compiled).collect();
        assert!(
            only_runtime.is_empty(),
            "运行期清单有编译期没有的 id（JSON 缺失走回退时这些能力凭空消失）: {only_runtime:?}"
        );
        let only_compiled: Vec<&&str> = compiled.difference(&served).collect();
        assert!(
            only_compiled.is_empty(),
            "编译期清单有运行期没有的 id（JSON 漏项，服务面会少能力）: {only_compiled:?}"
        );
    }

    /// 坏清单必须**整份拒绝**（返回 Err 让调用方回退），不得半解析。
    #[test]
    fn json清单解析器拒绝空数组与未知域() {
        assert!(parse_manifest_json("[]").is_err(), "空数组必须拒绝");
        assert!(parse_manifest_json("{}").is_err(), "根不是数组必须拒绝");
        let unknown_domain = r#"[{"id":"X::y::z","domain":"nope","category":"c","description":"d","executability":"executable","tags":[]}]"#;
        let err = parse_manifest_json(unknown_domain).expect_err("未知域必须拒绝");
        assert!(err.contains("domain"), "{err}");
    }
}

#[cfg(test)]
mod hot_reload_tests {
    use super::*;
    use crate::dispatch::test_guard;

    /// 哨兵 id（形态合规：`域::模块::实例`；tags 含领域词 ⇒ 不破「每条都要有检索标签」）。
    const SENTINEL_ID: &str = "NT-TRADE::nt_market_hot_reload::probe";

    /// 仓内市场清单 JSON（编译期清单的超集）—— 测试的基底。
    fn repo_manifest_json() -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config/market-manifest.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("缺少 {}: {e}", path.display()));
        serde_json::from_str(&text).expect("市场清单 JSON 必须可解析")
    }

    /// 写一份「基底 + 哨兵」的清单到临时文件，返回路径。
    fn write_manifest_with_sentinel(tag: &str) -> std::path::PathBuf {
        write_manifest_with_id(tag, SENTINEL_ID)
    }

    /// 写一份「基底 + 指定 id 哨兵」的清单到临时文件，返回路径。
    fn write_manifest_with_id(tag: &str, sentinel_id: &str) -> std::path::PathBuf {
        let mut array = repo_manifest_json();
        let items = array.as_array_mut().expect("市场清单根必须是数组");
        items.push(serde_json::json!({
            "id": sentinel_id,
            "domain": "mind",
            "category": "trade/hot-reload",
            "description": "热重载哨兵",
            "executability": "declared_only",
            "tags": ["trade", "hot-reload"]
        }));
        let path = std::env::temp_dir().join(format!(
            "nt_market_hot_reload_{tag}_{}.json",
            std::process::id()
        ));
        std::fs::write(&path, serde_json::to_string_pretty(&array).expect("序列化"))
            .expect("写临时清单");
        path
    }

    /// 覆盖层当前值（用于还原）。
    fn snapshot() -> (Option<&'static [ManifestEntry]>, Vec<&'static [ManifestEntry]>) {
        runtime_overlay()
            .read()
            .map(|g| (g.entries, g.history.clone()))
            .unwrap_or((None, Vec::new()))
    }

    /// 还原覆盖层（测试必须清理 ⇒ 不留悬挂状态给同进程其他用例）。
    fn restore(prev: (Option<&'static [ManifestEntry]>, Vec<&'static [ManifestEntry]>)) {
        if let Ok(mut guard) = runtime_overlay().write() {
            guard.entries = prev.0;
            guard.history = prev.1;
        }
    }

    /// 热重载后新条目**立即可见**（不用重启进程）。
    #[test]
    fn 热重载后新条目可见() {
        let _g = test_guard();
        let prev = snapshot();
        let path = write_manifest_with_sentinel("ok");
        let n = reload_runtime_manifest_from(&path).expect("热重载应成功");
        assert!(n >= 7, "条目数应至少覆盖编译期清单，实得 {n}");
        assert!(
            manifest_entry(SENTINEL_ID).is_some(),
            "⛔ 热重载后新条目必须立即可见（否则改了 JSON 仍要重启 = 没热更）"
        );
        // 旧的编译期条目仍在（JSON 是超集 ⇒ 不许把老能力弄丢）。
        assert!(
            manifest_entry("NT-ACT::nt_file_ability::office").is_some(),
            "⛔ 热重载不许弄丢编译期条目"
        );
        restore(prev);
        let _ = std::fs::remove_file(&path);
        assert!(
            manifest_entry(SENTINEL_ID).is_none(),
            "还原后哨兵应消失（测试必须清理全局状态）"
        );
    }

    /// 热重载**失败** ⇒ 旧清单**原封不动**（fail-closed：不得把「已上架」变成「没上架」）。
    #[test]
    fn 热重载失败保持旧清单() {
        let _g = test_guard();
        let prev = snapshot();
        let good = write_manifest_with_sentinel("keep");
        reload_runtime_manifest_from(&good).expect("先装一份可用的");

        let broken = std::env::temp_dir().join(format!(
            "nt_market_hot_reload_broken_{}.json",
            std::process::id()
        ));
        std::fs::write(&broken, "{ 这不是 JSON").expect("写坏清单");
        let err = reload_runtime_manifest_from(&broken).expect_err("坏清单必须报错");
        assert!(!err.is_empty(), "错误必须带原因");

        assert!(
            manifest_entry(SENTINEL_ID).is_some(),
            "⛔ 热更失败必须保持旧清单（不得悄悄换成编译期清单）"
        );
        restore(prev);
        let _ = std::fs::remove_file(&good);
        let _ = std::fs::remove_file(&broken);
    }

    /// 市场清单**可回滚**（与插件侧回滚栈对称）：换回上一版，且**可逆**。
    #[test]
    fn 市场清单热重载可回滚() {        let _g = test_guard();
        let prev = snapshot();
        let id_a = "NT-TRADE::nt_market_rb::probe_a";
        let id_b = "NT-TRADE::nt_market_rb::probe_b";

        // v1（含 A）→ v2（含 B，替掉 A）
        let v1 = write_manifest_with_id("rb_v1", id_a);
        reload_runtime_manifest_from(&v1).expect("装 v1");
        assert!(manifest_entry(id_a).is_some(), "v1 应含 A");
        let v2 = write_manifest_with_id("rb_v2", id_b);
        reload_runtime_manifest_from(&v2).expect("装 v2");
        assert!(manifest_entry(id_b).is_some(), "v2 应含 B");
        assert!(manifest_entry(id_a).is_none(), "v2 不该含 A");

        // 回滚 ⇒ 换回 v1（A 回来，B 消失）
        let n = rollback_runtime_manifest().expect("回滚应有版本可退");
        assert!(n >= 7, "回滚后条目数应覆盖编译期清单，实得 {n}");
        assert!(manifest_entry(id_a).is_some(), "⛔ 回滚后应换回 v1");
        assert!(manifest_entry(id_b).is_none(), "⛔ 回滚后不该还有 v2");

        // 可逆：再回滚一次 ⇒ 前滚回 v2。
        rollback_runtime_manifest().expect("再退一次");
        assert!(manifest_entry(id_b).is_some(), "⛔ 回滚应可逆（再退一次即前滚）");

        restore(prev);
        let _ = std::fs::remove_file(&v1);
        let _ = std::fs::remove_file(&v2);
    }

    /// 没有历史版本时**如实报错**（不静默成功）。
    #[test]
    fn 市场清单无版本可退时如实报错() {
        let _g = test_guard();
        // 清空历史（仅本测试期间）。
        {
            let mut guard = runtime_overlay().write().expect("锁");
            guard.history.clear();
        }
        let err = rollback_runtime_manifest().expect_err("无版本必须报错");
        assert!(err.contains("可回滚"), "{err}");
    }

    /// **首次**热更也必须有「上一版」可退（否则退不回启动态）。
    ///
    /// 缺陷（实测 2026-10-20 HTTP e2e）：进程刚启动时覆盖层是空的
    /// （当前生效的是 `OnceLock` 那份）⇒ 第一次 `/reload` 若只把**覆盖层里的**
    /// 旧值入栈 ⇒ 栈是空的 ⇒ `rollback_ready = 0` ⇒ **退不回启动态**。
    #[test]
    fn 首次热更也有上一版可退() {
        let _g = test_guard();
        let prev = snapshot();
        // 模拟「进程刚启动、还没热更过」。
        {
            let mut guard = runtime_overlay().write().expect("锁");
            guard.entries = None;
            guard.history.clear();
        }
        let path = write_manifest_with_sentinel("first");
        reload_runtime_manifest_from(&path).expect("首次热更");
        assert!(
            market_rollback_ready() >= 1,
            "⛔ 首次热更也必须有上一版可退（否则退不回启动态）"
        );
        // 退一次 ⇒ 换回启动态（`OnceLock` 那份 ⇒ 哨兵不在其中）。
        rollback_runtime_manifest().expect("应能退一次");
        assert!(
            manifest_entry(SENTINEL_ID).is_none(),
            "⛔ 退回应换回启动态（哨兵不该还在）"
        );
        restore(prev);
        let _ = std::fs::remove_file(&path);
    }
}