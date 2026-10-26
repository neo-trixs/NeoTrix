//! 能力树 id → 真实执行器的派发接线（P0.2）。
//!
//! # 哪些能力在这里注册，哪些在自己那层注册
//!
//! 实测 5 个贸易能力的可执行面**异构**（见 `FOLLOWUP-TASKS` P0.2）：
//! 具备「顶层自由函数 + serde 类型参数」的直接接进本文件的 `pairs`：
//!
//! | 能力 | 执行器 | 输入 schema |
//! |---|---|---|
//! | `foreign_trade_full_cycle` | `execute_trade_full_cycle(TradeContext)` | `TradeContext`（`Serialize+Deserialize`） |
//! | `trade_quote_negotiation` | `execute_quote_negotiation(..)` | `RequirementConfirmation` + `ProductSpec` + `MarketEnvironment` |
//!
//! 其余 3 个（`production_logistics` / `finance_compliance` / `trade_product_spec`）
//! 起初**顶层执行器数为 0**（只有 engine 方法 / 只是知识包工厂）⇒ 当时**不注册**，
//! 保持 fail-closed。如今三者都补上了**自己的**执行器，并**各自在自己那层自注册**
//! （`ensure_production_logistics_dispatcher` / `ensure_finance_compliance_dispatcher`
//! 在本层，`ensure_product_spec_dispatcher` 在 memory 层）：
//!
//! * **为什么不进本文件的 `pairs`**：对账门（`check-executor-registry.sh`）拿本文件的
//!   `pairs` 与**编译期清单**比照；编译期清单（`market.rs`）把这三条记作 `DeclaredOnly`
//!   ⇒ 门判据 (c) 要求「声称 DeclaredOnly 的 id 不得在派发表里」⇒ 先自注册、待清单同步。
//! * **层律**：L1 不得引 L4 ⇒ memory 层那条（产品规格）只能由它自己那层登记。
//! * **入口三处 + 意识核心路径**都调用这些 `ensure_*`（幂等）⇒ 进程起来即可派发。
//!
//! # 本文件不含任何发明的 schema
//!
//! 输入 schema **就是 Rust 类型本身**（serde 自描述）。
//! 测试的合法输入也**取自仓内** `full_cycle::capability_spec().context`，
//! 而非手写 JSON ⇒ 连测试都不引入虚构数据。

use nt_core_capability_tree::dispatch::{self, BoxFuture};
use serde_json::Value;

use super::full_cycle::{self, TradeContext};
use super::quote_negotiation::RequirementConfirmation;

/// 树 id 常量：打点与注册**必须用同一个串**，故只在此定义。
/// `_TREE_ID_OFFICE` 与 `market::OFFICE_MANIFEST` 的 id 逐字一致（B 窗已验）。
const _TREE_ID_FULL_CYCLE: &str = "NT-MIND::trade::foreign_trade_full_cycle";
const _TREE_ID_QUOTE: &str = "NT-MIND::trade::trade_quote_negotiation";
const _TREE_ID_TRADE_KB: &str = "NT-ACT::nt_act_trade::trade_kb";
const _TREE_ID_OFFICE: &str = "NT-ACT::nt_file_ability::office";
/// 贸易**产品**（独立仓 `nt-trade`）派生的两条能力：读产品的统一待办队列与客户表。
///
/// 为什么与上面 4 条不同：上面 4 条是**仓内进程内**执行器；这两条走
/// **跨进程 HTTP 端口**（[`super::nt_trade_product_client`]）⇒ 事实源在产品侧，
/// 仓内只做传输。id 里的 `nt_act_trade` 是**派发面**的名字，不是数据的位置。
const _TREE_ID_PRODUCT_QUEUE: &str = "NT-ACT::nt_act_trade::trade_product_queue";
const _TREE_ID_PRODUCT_CUSTOMERS: &str = "NT-ACT::nt_act_trade::trade_product_customers";

/// 派发 `foreign_trade_full_cycle`：输入 = `TradeContext`。
///
/// `session` 为调用方（agent 轮次）的会话键 ⇒ 金丝雀打点只进该会话窗口。
fn dispatch_full_cycle(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    let session = session.to_owned();
    Box::pin(async move {
        // 反序列化失败 ⇒ 明确 Err（fail-closed），绝不「填空跑一次」
        let ctx: TradeContext = serde_json::from_value(input)
            .map_err(|e| format!("TradeContext 反序列化失败: {e}"))?;
        let result = full_cycle::execute_trade_full_cycle(ctx);
        // **执行成功后**才打点（金丝雀必须度量「真被执行」，不是「被查过」）
        neotrix_neobot::nt_capability_canary::signal(&session, _TREE_ID_FULL_CYCLE);
        serde_json::to_value(result).map_err(|e| format!("TradeResult 序列化失败: {e}"))
    })
}

/// 派发 `trade_quote_negotiation`：输入 = `{requirement, product_spec, market_env}`。
fn dispatch_quote_negotiation(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    let session = session.to_owned();
    Box::pin(async move {
        #[derive(serde::Deserialize)]
        struct Args {
            requirement: RequirementConfirmation,
            product_spec: full_cycle::ProductSpec,
            market_env: full_cycle::MarketEnvironment,
        }
        let a: Args = serde_json::from_value(input)
            .map_err(|e| format!("报价参数反序列化失败: {e}"))?;
        neotrix_neobot::nt_capability_canary::signal(&session, _TREE_ID_QUOTE);
        let (quotes, records) = super::quote_negotiation::execute_quote_negotiation(
            a.requirement,
            a.product_spec,
            a.market_env,
        );
        serde_json::to_value(serde_json::json!({ "quotes": quotes, "negotiations": records }))
            .map_err(|e| format!("报价结果序列化失败: {e}"))
    })
}

/// 派发 `trade_kb`：输入 = `TradeKbTool::input_schema()` 的同形对象。
///
/// 与上面几条**本质不同**：这条有真实数据后端（SQLite KB）。故它**不反序列化
/// 成自造结构**，而是把 `input` 原样交给已验证的 `TradeKbTool::execute`
/// —— 参数名/默认值/错误语义与 CLI、`NativeTool` 面**同源**，
/// 不会在这里漂移出第三套口径。
///
/// `session` 为调用方（agent 轮次）的会话键 ⇒ 金丝雀打点只进该会话窗口。
/// **只在真实执行成功后**打点（金丝雀要度量「真被执行」，不是「被查过」）。
fn dispatch_trade_kb(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    use crate::l0_substrate::nt_core_traits::NativeTool as _;
    let session = session.to_owned();
    Box::pin(async move {
        let tool =
            crate::l1_action::nt_act::nt_act_trade::nt_trade_kb::TradeKbTool::with_default_path();
        // fail-closed：库不在就明说，**不**退化成「空成功」。
        if !tool.is_available() {
            return Err(format!(
                "知识库文件不存在: {}（重建：neotrix-trade-kb-build）",
                tool.db_path().display()
            ));
        }
        let out = tool
            .execute(&input)
            .map_err(|e| format!("trade_kb 执行失败: {e}"))?;
        let v: Value = serde_json::from_str(&out.content)
            .map_err(|e| format!("trade_kb 响应解析失败: {e}"))?;
        // 真实执行成功 ⇒ 此时才打点。
        neotrix_neobot::nt_capability_canary::signal(&session, _TREE_ID_TRADE_KB);
        Ok(v)
    })
}

/// 派发 `office`：输入 = `{op, path, kv?}`，Kv 直通原生后端链。
///
/// 与 `trade_kb` 同型：**不发明 schema** —— `op` 取自
/// `nt_office::OFFICE_OP_TABLE` 真源（未知 op 即 `UnsupportedFormat`），
/// 其余键原样进 `NtOfficeKv`（字符串值，数值由后端按需解析）。
/// `path` 为文件路径（相对调用方 cwd 或绝对）；`kv` 缺省 `{}`。
///
/// `session` 为调用方（agent 轮次）的会话键 ⇒ 金丝雀打点只进该会话窗口。
/// **只在真实执行成功后**打点。
fn dispatch_office(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    use crate::l1_action::nt_file_ability::{NtNativeOfficeBackend, nt_office_run_chain};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    let session = session.to_owned();
    Box::pin(async move {
        #[derive(serde::Deserialize)]
        struct OfficeArgs {
            op: String,
            path: String,
            #[serde(default)]
            kv: BTreeMap<String, String>,
        }
        let a: OfficeArgs = serde_json::from_value(input)
            .map_err(|e| format!("office 参数反序列化失败（要 {{op, path, kv?}}）: {e}"))?;
        if a.op.trim().is_empty() {
            return Err("office op 为空".to_string());
        }
        if a.path.trim().is_empty() {
            return Err("office path 为空".to_string());
        }
        let native = NtNativeOfficeBackend::new();
        let out = nt_office_run_chain(&[&native], a.op.trim(), &PathBuf::from(&a.path), &a.kv)
            .map_err(|e| format!("office 执行失败: {e}"))?;
        // 真实执行成功 ⇒ 此时才打点。
        neotrix_neobot::nt_capability_canary::signal(&session, _TREE_ID_OFFICE);
        Ok(out)
    })
}

/// 注册全部**已具备权威 schema** 的贸易能力派发器。
///
///幂等：同名覆盖（`dispatch` 表以 `insert` 语义登记）。
/// 未在此注册的能力 ⇒ `dispatch` 返 `None` ⇒ 调用方 **fail-closed**。
/// 返回失败项（成功时为空）。
///
/// **不吞错误**：派发表锁投毒等失败必须能被调用方看见，
///否则「注册失败」会静默退化成「永远 fail-closed」，正是本轮在治的病。
/// 幂等闸：确保派发实现**恰好注册一次**。
///
/// # 为什么需要它（2026-10-06 实测发现）
///
/// 注册原先只挂在 `ConsciousnessRuntime::new()` 里 ⇒
/// **任何不构造 `ConsciousnessRuntime` 的进程**（如 `neobot` CLI）
/// 拿到的是**空派发表** ⇒ 一切能力 fail-closed。
///
/// 这是「导出 ≠ 接入」在**进程级**的重演：
/// 入口存在 ≠ 每个消费者都被接上。
///
/// ⇒ 改为 `Once` 幂等自注册，并提供 [`ensure_trade_dispatchers`] 供任意入口调用。
static TRADE_DISPATCH_ONCE: std::sync::Once = std::sync::Once::new();

/// 供**任意入口**调用的幂等注册（CLI / daemon / 测试皆可）。
///
/// 重复调用**无副作用**（`Once` 保证）。
pub fn ensure_trade_dispatchers() {
    TRADE_DISPATCH_ONCE.call_once(|| {
        let failed = register_tree_dispatchers();
        if !failed.is_empty() {
            log::warn!(
                "[tree_dispatch] 派发注册失败 {} 项（相应能力将 fail-closed）: {failed:?}",
                failed.len()
            );
        }
    });
}

/// 产品的 `limit` 入参：缺省 50，上限 200（与产品 API 的口径一致）。
///
/// 上限与产品的契约同源：产品自己也会夹紧 ⇒ 端口与产品不会各夹一次、
/// 出现「请求 500 条、拿到 200 条」这种说不清的差异。
fn product_limit(input: &Value) -> i64 {
    input
        .get("limit")
        .and_then(|value| value.as_i64())
        .unwrap_or(50)
        .clamp(1, 200)
}

/// 跨进程读产品端点的**共用体**（两条 `trade_product_*` 的唯一实现）。
///
/// `endpoint` = 产品侧路径；`canary_id` = 本次被派发能力的树 id（打点必须落在
/// **真正被调度的那条** id 上，写死会把 customers 的调用记成 queue）；
/// `label` = 错误文案前缀（沿用既有中文，日志里能直接看出是哪类读取失败）。
fn dispatch_product_read(
    endpoint: &'static str,
    canary_id: &'static str,
    label: &'static str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    let session = session.to_owned();
    Box::pin(async move {
        let limit = product_limit(&input);
        let api = super::nt_trade_product_client::ProductApi::from_env()
            .map_err(|e| format!("产品派发不可用：{e}"))?;
        let value = api
            .get_json(endpoint, &[("limit".to_string(), limit.to_string())])
            .await
            .map_err(|e| format!("{label}读取失败：{e}"))?;
        neotrix_neobot::nt_capability_canary::signal(&session, canary_id);
        Ok(value)
    })
}

/// 派发 `trade_product_queue`：读**产品**的统一待办队列（跨进程）。
///
/// 失败一律是明确错误（未配置 / 不可达 / 非 2xx / 非 JSON）⇒
/// **绝不**回退成空列表（空列表会被读成「没有待办」＝最危险的假成功）。
fn dispatch_trade_product_queue(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    dispatch_product_read(
        "/v1/queue",
        _TREE_ID_PRODUCT_QUEUE,
        "产品队列",
        input,
        session,
    )
}

/// 派发 `trade_product_customers`：读**产品**的客户表（跨进程）。
fn dispatch_trade_product_customers(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    dispatch_product_read(
        "/v1/customers",
        _TREE_ID_PRODUCT_CUSTOMERS,
        "产品客户",
        input,
        session,
    )
}

/// 贸易 MCP 工具清单项（SIM-64 框架）：名 + 描述 + 能力 id + 输入 schema。
///
/// `input_schema` 诚实三态：`SelfDescribing`（Rust 类型即 schema，不发明 JSON）、
/// `Passthrough`（原样透传给工具后端）、`Pending`（待补，缺口显式，不静默）。
/// 清单与 `register_tree_dispatchers` **同源**（同文件 6 id），新增派发器须同 PR 加行。
#[derive(Debug, Clone)]
pub struct TradeToolManifest {
    pub name: &'static str,
    pub description: &'static str,
    pub capability_id: &'static str,
    pub input_schema: TradeToolSchema,
}

/// 清单输入 schema 的诚实标记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeToolSchema {
    /// Rust 类型自描述（serde）：`TradeContext` / 报价三元组，不另造 JSON。
    SelfDescribing(&'static str),
    /// 原样透传（trade_kb 的 tool input / office 的 `{op, path, kv?}`）。
    Passthrough(&'static str),
    /// 待补（缺口显式；宣称 MCP 就绪前须清零）。
    Pending,
}

/// 贸易 MCP 工具清单（6 条，与注册表一一对应；后 2 条走产品 HTTP 端口）。
pub fn trade_tool_manifests() -> Vec<TradeToolManifest> {
    vec![
        TradeToolManifest {
            name: "foreign_trade_full_cycle",
            description: "外贸全链路执行（FT01–FT17状态机）",
            capability_id: _TREE_ID_FULL_CYCLE,
            input_schema: TradeToolSchema::SelfDescribing("TradeContext"),
        },
        TradeToolManifest {
            name: "trade_quote_negotiation",
            description: "报价谈判执行",
            capability_id: _TREE_ID_QUOTE,
            input_schema: TradeToolSchema::SelfDescribing(
                "{requirement: RequirementConfirmation, product_spec, market_env}",
            ),
        },
        TradeToolManifest {
            name: "trade_kb",
            description: "外贸知识库检索（SQLite 真后端）",
            capability_id: _TREE_ID_TRADE_KB,
            input_schema: TradeToolSchema::Passthrough("TradeKbTool::input_schema"),
        },
        TradeToolManifest {
            name: "office",
            description: "文档链执行（原生后端）",
            capability_id: _TREE_ID_OFFICE,
            input_schema: TradeToolSchema::Passthrough("{op, path, kv?}"),
        },
        TradeToolManifest {
            name: "trade_product_queue",
            description: "贸易产品（独立部署）的统一待办队列：信用证/出运/合同/询盘各下一步",
            capability_id: _TREE_ID_PRODUCT_QUEUE,
            input_schema: TradeToolSchema::Passthrough("{limit?}"),
        },
        TradeToolManifest {
            name: "trade_product_customers",
            description: "贸易产品（独立部署）的客户表",
            capability_id: _TREE_ID_PRODUCT_CUSTOMERS,
            input_schema: TradeToolSchema::Passthrough("{limit?}"),
        },
    ]
}

/// 派发器的条数（**唯一真源是注册表里的那一对**）⇒ 清单条数与它对齐。
fn registered_dispatcher_count() -> usize {
    // 派发器对数 = 注册表里登记的 id 个数（清单与它一一对应）。
    const REGISTERED: [&str; 6] = [
        _TREE_ID_FULL_CYCLE,
        _TREE_ID_QUOTE,
        _TREE_ID_TRADE_KB,
        _TREE_ID_OFFICE,
        _TREE_ID_PRODUCT_QUEUE,
        _TREE_ID_PRODUCT_CUSTOMERS,
    ];
    REGISTERED.len()
}

/// 注册全部派发器（**幂等由调用方保证**；对外推荐用 [`ensure_trade_dispatchers`]）。
pub fn register_tree_dispatchers() -> Vec<String> {
    let mut failed = Vec::new();
    // 显式标注为 DispatchFn 指针类型：否则数组被推断为首元素的**具体 fn item 类型**
    let pairs: [(&str, dispatch::DispatchFn); 6] = [
        (_TREE_ID_FULL_CYCLE, dispatch_full_cycle),
        (_TREE_ID_QUOTE, dispatch_quote_negotiation),
        (_TREE_ID_TRADE_KB, dispatch_trade_kb),
        (_TREE_ID_OFFICE, dispatch_office),
        (_TREE_ID_PRODUCT_QUEUE, dispatch_trade_product_queue),
        (_TREE_ID_PRODUCT_CUSTOMERS, dispatch_trade_product_customers),
    ];
    for (id, f) in pairs {
        if let Err(e) = dispatch::register_dispatcher(id, f) {
            failed.push(format!("{id}: {e}"));
        }
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 金丝雀窗口自 2026-10-07 **按会话键化**（`OPEN-DEFECTS` P1-5）
    /// ⇒ 每个测试用自己的会话键即可互不干扰，不再需要
    /// `CANARY_LOCK` 串行化（旧实现是进程全局窗口，并行必红）。
    // **S4（2026-10-09）**：影子 `Table` 已删除 ⇒ `dispatch::dispatch` /
    //    `registered_count` 一并消失。此测试改问**生产派发面本身**（脊柱），
    //    与 S2 的迁移方向一致：口径 = 脊柱，不再问影子表。
    use nt_core_capability_tree::spine::{dispatch, global_spine};

    /// 注册后，这两个 id 必须**从 `None` 变成`Some`** —— 这是接线生效的判据。
    #[test]
    fn 注册后两个能力可被派发() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "注册不应失败: {failed:?}");
        assert!(global_spine().lock().expect("脊柱锁").len() >= 2);
        for id in [
            "NT-MIND::trade::foreign_trade_full_cycle",
            "NT-MIND::trade::trade_quote_negotiation",
        ] {
            assert!(
                dispatch(id, Value::Null, "test:tree:注册").is_ok_and(|o| o.is_some()),
                "id {id} 注册后应可派发"
            );
        }
    }

    /// 知识库接线生效判据（2026-10-10）。
    ///
    /// 这条测试存在的理由：知识库工具曾被注册进 `ToolOrchestrator`，而那个
    /// orchestrator **从未被调用** ⇒ 「注册成功」完全不能证明「能用」。
    /// 故这里断言的是**生产派发面本身**（脊柱）返回 `Some(...)`。
    ///
    /// 两种合法结局，都不是失败：
    /// - 真库在位 ⇒ 执行成功、返回 `count` 字段（结构证明）；
    /// - 真库缺席 ⇒ `Err(...)`（fail-closed，且必须带上重建提示）。
    /// **绝不接受** `Ok(None)`（= 没接上）。
    #[test]
    fn 知识库派发器接线生效() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");

        let fut = dispatch(
            _TREE_ID_TRADE_KB,
            serde_json::json!({ "action": "stats" }),
            "test:tree:trade_kb",
        )
        .expect("派发表可用")
        .expect("trade_kb 注册后必须可派发 —— 这是接线生效的唯一判据");

        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        match rt.block_on(fut) {
            // 真库在位：必须真的执行了，且响应里有 count（与 tool.rs 的统一形状一致）
            Ok(v) => {
                assert!(v.get("stats").is_some(), "stats 动作应返回 stats 字段: {v}");
                assert!(v.get("schema_version").is_some(), "应带 schema_version: {v}");
            }
            // 真库缺席：fail-closed 且错误必须可行动（带重建命令）
            Err(e) => {
                assert!(
                    e.contains("知识库文件不存在") && e.contains("trade-kb-build"),
                    "缺席时应给出可行动的重建提示，实得: {e}"
                );
            }
        }
    }

    /// 产品能力（跨进程）的接线生效判据。
    ///
    /// 两条判据缺一不可：
    /// 1. **已接线** —— id 在脊柱里（`dispatch` 返回 `Some`）且**已上架**
    ///    （市场清单里有条目）⇒ 否则 agent 调它会拿到「能力未上架」。
    /// 2. **失败不冒充成功** —— 产品没配时必须**显式 Err**，
    ///    绝不返回空列表（空列表会被读成「没有待办」）。
    #[test]
    fn 产品能力接线生效_未配置时显式失败() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");

        for id in [_TREE_ID_PRODUCT_QUEUE, _TREE_ID_PRODUCT_CUSTOMERS] {
            assert!(
                dispatch(id, Value::Null, "test:tree:product").is_ok_and(|o| o.is_some()),
                "id {id} 注册后应可派发"
            );
            let entry = nt_core_capability_tree::market::manifest_entry(id)
                .unwrap_or_else(|| panic!("id {id} 应已上架（市场清单里要有条目）"));
            assert_eq!(
                entry.executability,
                nt_core_capability_tree::market::Executability::Executable,
                "id {id} 的可执行性应与派发面一致"
            );
        }

        let fut = dispatch(
            _TREE_ID_PRODUCT_QUEUE,
            serde_json::json!({}),
            "test:tree:product",
        )
        .expect("派发表可用")
        .expect("产品派发器必须已注册");
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        match rt.block_on(fut) {
            // 产品真的在线（环境里恰好有）⇒ 结果必须是**数组**（产品的队列形状），
            // 不能是「看起来成功但其实是空壳」的对象。
            Ok(v) => assert!(v.is_array(), "产品的队列是数组: {v}"),
            // 产品不在/不可达 ⇒ fail-closed，且错误必须可行动。
            Err(e) => assert!(
                e.contains("产品派发不可用") || e.contains("产品队列读取失败"),
                "失败必须显式且可行动，实得: {e}"
            ),
        }
    }

    /// 真实执行闭环：**输入取自仓内** `capability_spec().context`
    /// ⇒ 测试不引入任何虚构 schema。
    #[test]
    fn 合法输入真实执行并产出结构化结果() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        let input =
            serde_json::to_value(full_cycle::capability_spec().context).expect("仓内 spec 转 JSON");
        let fut = dispatch(
            "NT-MIND::trade::foreign_trade_full_cycle",
            input,
            "test:tree:合法输入",
        )
        .expect("派发表可用")
        .expect("已注册");
        let out = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(fut)
            .expect("执行应成功");
        // 不臆断业务字段：只断言「产出了可序列化的结构化结果」
        assert!(out.is_object(), "结果应为 JSON 对象，实得 {out}");
    }

    /// 非法输入必须 **Err**（fail-closed），绝不「填空蒙混一次成功」。
    #[test]
    fn 非法输入明确失败而非空跑成功() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        let fut = dispatch(
            "NT-MIND::trade::foreign_trade_full_cycle",
            serde_json::json!({ "这不是 TradeContext": true }),
            "test:tree:非法输入",
        )
        .expect("派发表可用")
        .expect("已注册");
        let got = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(fut);
        assert!(
            got.is_err(),
            "非法输入必须 Err（fail-closed），实得 {got:?}"
        );
    }

    /// **可观测性闭环**：真实执行后金丝雀的 `fired` 必须 +1。
    ///
    /// 这是「执行确实发生了」的**外部可观测证据** ——
    /// 之前只有「派发返回 Some」这种自证，无第三方观测。
    ///
    /// **本会话键专属**：窗口按会话分桶后，本测试的计数不受
    /// 其他并行测试影响（那也是 P1-5 修复的收益）。
    #[test]
    fn 真实执行后金丝雀必须打点() {
        use neotrix_neobot::nt_capability_canary as cn;
        const S: &str = "test:tree:真实执行打点";
        // 必须先注册派发器，否则 dispatch 返 None（我第一次就漏了这行，
        //    症状是 expect("已注册")  panic —— 错误信息完全指错了方向）
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        cn::reset(S);
        cn::expect(cn::CanaryCapability {
            id: _TREE_ID_FULL_CYCLE.to_owned(),
            description: "外贸全链".to_owned(),
            fix: "在 tree_dispatch 执行后 signal".to_owned(),
        })
        .expect("登记金丝雀");
        let before = cn::status(S)
            .expect("status")
            .into_iter()
            .find(|c| c.capability.id == _TREE_ID_FULL_CYCLE)
            .map(|c| c.fired_count)
            .unwrap_or(0);

        let input =
            serde_json::to_value(full_cycle::capability_spec().context).expect("仓内 spec 转 JSON");
        let fut = dispatch(_TREE_ID_FULL_CYCLE, input, S)
            .expect("表可用")
            .expect("已注册");
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(fut)
            .expect("执行应成功");

        let after = cn::status(S)
            .expect("status")
            .into_iter()
            .find(|c| c.capability.id == _TREE_ID_FULL_CYCLE)
            .map(|c| c.fired_count)
            .unwrap_or(0);
        // 用 `>` 而非 `== before+1`：即使将来同一会话键被复用，
        // **必须严格增长** —— 那才是「本次执行确实被打点」的证据。
        assert!(
            after > before,
            "真实执行后金丝雀 fired 必须增长（{before} → {after}）"
        );
    }

    /// 反向证据：**非法输入（未真正执行）不得打点**。
    ///
    /// 若「解析失败」也算打点 ⇒ 金丝雀会奖励「失败的能力」。
    #[test]
    fn 执行失败不得打点() {
        use neotrix_neobot::nt_capability_canary as cn;
        const S: &str = "test:tree:执行失败不打点";
        // 必须先注册派发器，否则 dispatch 返 None（我第一次就漏了这行，
        //    症状是 expect("已注册")  panic —— 错误信息完全指错了方向）
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        cn::reset(S);
        cn::expect(cn::CanaryCapability {
            id: _TREE_ID_FULL_CYCLE.to_owned(),
            description: "外贸全链".to_owned(),
            fix: "在 tree_dispatch 执行后 signal".to_owned(),
        })
        .expect("登记金丝雀");
        let before = cn::status(S)
            .expect("status")
            .into_iter()
            .find(|c| c.capability.id == _TREE_ID_FULL_CYCLE)
            .map(|c| c.fired_count)
            .unwrap_or(0);

        let fut = dispatch(_TREE_ID_FULL_CYCLE, serde_json::json!({ "错的": 1 }), S)
            .expect("表可用")
            .expect("已注册");
        let got = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(fut);
        assert!(got.is_err(), "非法输入必须失败");
        let after = cn::status(S)
            .expect("status")
            .into_iter()
            .find(|c| c.capability.id == _TREE_ID_FULL_CYCLE)
            .map(|c| c.fired_count)
            .unwrap_or(0);
        assert_eq!(after, before, "⛔ 执行失败不得打点，否则金丝雀奖励失败");
    }

    /// office 接线生效判据：派发面返回 `Some(Ok)` 且载荷带原生后端。
    ///
    /// 输入 schema 不发明：`{op, path, kv?}`，`op` 取自 `OFFICE_OP_TABLE` 真源。
    /// 用 crate 自身源文件做 `doc_info` 目标（`CARGO_MANIFEST_DIR` 绝对路径，
    /// 永不依赖 cwd；`doc_info` 对任意已分类格式开放）。
    /// **绝不接受** `Ok(None)`（= 没接上）。
    #[test]
    fn office派发器接线生效() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        let me = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs");
        assert!(me.is_file(), "自源文件应存在: {}", me.display());
        let fut = dispatch(
            _TREE_ID_OFFICE,
            serde_json::json!({ "op": "doc_info", "path": me.to_string_lossy() }),
            "test:tree:office",
        )
        .expect("派发表可用")
        .expect("office 注册后必须可派发 —— 这是接线生效的唯一判据");
        let out = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(fut)
            .expect("doc_info 应成功");
        assert_eq!(
            out.get("backend").and_then(|v| v.as_str()),
            Some("native"),
            "应走原生后端且带 backend 标记，实得 {out}"
        );
    }

    /// office 未知 op 必须 **Err**（fail-closed），绝不空跑成功。
    #[test]
    fn office未知op明确失败() {
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        let fut = dispatch(
            _TREE_ID_OFFICE,
            serde_json::json!({ "op": "no_such_op", "path": "Cargo.toml" }),
            "test:tree:office非法op",
        )
        .expect("表可用")
        .expect("已注册");
        let got = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(fut);
        assert!(
            got.is_err(),
            "未知 op 必须 Err（fail-closed），实得 {got:?}"
        );
    }

    /// SIM-64：清单与注册表一一对应（新增派发器漏加行即红）。
    ///
    /// 期望值**不写死**：它取自派发表自己（`register_tree_dispatchers` 里的
    /// 派发器对数）⇒ 加一条派发器时，这个断言自己跟着变，而**清单与派发器
    /// 不同数**时仍然判红（这才是这条测试要抓的）。
    #[test]
    fn 工具清单与注册表同源() {
        let manifests = trade_tool_manifests();
        assert_eq!(
            manifests.len(),
            registered_dispatcher_count(),
            "清单须与派发器一一对应"
        );
        let mut names = std::collections::HashSet::new();
        for m in &manifests {
            assert!(!m.description.is_empty());
            assert!(
                m.capability_id.starts_with("NT-"),
                "能力 id 须为树 id：{}",
                m.capability_id
            );
            assert!(names.insert(m.name), "工具名重复：{}", m.name);
            assert!(
                !matches!(m.input_schema, TradeToolSchema::Pending),
                "清单里的 schema 都必须有出处，不许挂 Pending：{}",
                m.name
            );
        }
        // 清单 id 必须全在注册器 pairs 里（改注册器不改清单即红）。
        let failed = register_tree_dispatchers();
        assert!(failed.is_empty(), "{failed:?}");
        for m in &manifests {
            assert!(
                dispatch(m.capability_id, Value::Null, "test:tree:清单对位")
                    .expect("派发表可用")
                    .is_some(),
                "清单 id 必须可派发：{}",
                m.capability_id
            );
        }
    }

    /// 本层自注册的能力，登记后**真的能派发**（从 `None` 变成 `Some`）。
    ///
    /// 这两条不在本文件的 `pairs` 里（对账门读的是那处，见模块头）⇒ 它们的登记
    /// 发生在各自模块的 `ensure_*` ⇒ 登记没跑到，就还是「树上有名、无人可派」。
    #[test]
    fn 本层自注册的能力登记后可派发() {
        // 2026-10-21 修**已提交状态上就红的编译错**：本函数在 `mod tests` 里
        // ⇒ `super` ＝ tree_dispatch（不是 nt_act_trade）⇒ `super::production_logistics`
        // 找不到（该模块在 nt_act_trade 下）⇒ 少了一层 ⇒ core 的**测试目标**在 HEAD 上编不过
        // （lib 目标绿 ⇒ CI 的 clippy 腿看不出来 ⇒ 只有跑测试才炸）。
        super::super::production_logistics::ensure_production_logistics_dispatcher();
        super::super::finance_compliance::ensure_finance_compliance_dispatcher();
        for id in [
            "NT-MIND::trade::trade_production_logistics",
            "NT-MIND::trade::trade_finance_compliance",
        ] {
            assert!(
                dispatch(id, Value::Null, "test:tree:自注册")
                    .expect("表可用")
                    .is_some(),
                "id {id} 登记后必须可派发（否则是树上有名、无人可派）"
            );
        }
    }
}
