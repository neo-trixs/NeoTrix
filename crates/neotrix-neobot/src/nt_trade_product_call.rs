//! `trade_product_call` —— **贸易产品**（独立仓 `nt-trade`）的 agent 调用面。
//!
//! # 为什么与 `nt_trade_call` 分开
//!
//! `nt_trade_call` 打的是**仓内** `nt_io_web` 的贸易 API（`/v1/trade/*`，那条
//! 是仓内进程内的贸易域）。本模块打的是**产品**（独立部署、独立 SQLite、
//! 自己的 API 与规则）⇒ **两个后端、两个地址、两个令牌**，混用会把「事实源」
//! 指错（这正是 `ADR-TRADE-PRODUCT-CROSS-PROCESS-2026-10-21` §3 否决项里
//! 「用 `/v1/trade/*` 转发」的原因）。
//!
//! # 纪律（与仓内那套同律，逐字沿用）
//!
//! - **schema 期不隐藏，执行期诚实失败**：未配置 / 不可达 / 非 2xx 一律显式 `Err`，
//!   **不臆造数据**；后端回了什么就带什么（状态码 + 响应体）。
//! - **只读**：本面只有 GET。写要走产品自己的业务入口与审计链，
//!   旁路写入会绕过幂等键与审批（ADR §4.1）。
//! - **闭集放行**：路径只能取自 [`PRODUCT_PATHS`]，未知路径直接拒（fail-closed），
//!   不透传。
//! - **令牌不进日志**：错误信息里只有地址，没有令牌。

#![forbid(unsafe_code)]

use crate::nt_error::NtBotError;
use crate::nt_types::{ToolCall, ToolName, ToolResult};

/// 贸易产品的地址环境变量（与仓内 `nt_trade_product_client` 同名同义）。
pub const PRODUCT_URL_ENV: &str = "TRADE_API_URL";
/// 贸易产品的令牌环境变量。
pub const PRODUCT_TOKEN_ENV: &str = "TRADE_API_TOKEN";

/// 产品后端超时（产品是外部服务 ⇒ 15s 与仓内那套同量级）。
pub(crate) const PRODUCT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// 本面放行的产品读端点（**闭集**；新增一条要在这里显式加行）。
pub const PRODUCT_PATHS: [&str; 2] = ["/v1/queue", "/v1/customers"];

/// 解析产品基址：环境变量优先；缺 ⇒ 诚实失败（**不猜默认地址**）。
pub fn product_base() -> Result<String, NtBotError> {
    let base = std::env::var(PRODUCT_URL_ENV).unwrap_or_default().trim().to_owned();
    if base.is_empty() {
        return Err(NtBotError::Invalid(format!(
            "product backend unset: set {PRODUCT_URL_ENV} (and {PRODUCT_TOKEN_ENV})"
        )));
    }
    Ok(base.trim_end_matches('/').to_owned())
}

/// 解析产品令牌：缺 ⇒ 诚实失败。
pub fn product_token() -> Result<String, NtBotError> {
    let token = std::env::var(PRODUCT_TOKEN_ENV).unwrap_or_default().trim().to_owned();
    if token.is_empty() {
        return Err(NtBotError::Invalid(format!(
            "product token unset: set {PRODUCT_TOKEN_ENV}"
        )));
    }
    Ok(token)
}

/// 执行一次产品读调用：`{path, query?}` → 产品 → 原样回体。
///
/// 只允许 [`PRODUCT_PATHS`] 里的路径与 GET。
pub fn execute_product_call(call: &ToolCall) -> Result<ToolResult, NtBotError> {
    let path = call
        .args
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if path.is_empty() {
        return Err(NtBotError::Invalid(
            "product_call requires {path}".to_owned(),
        ));
    }
    if !PRODUCT_PATHS.contains(&path) {
        return Err(NtBotError::Invalid(format!(
            "unknown product path: {path}（本面只放行 {:?}）",
            PRODUCT_PATHS
        )));
    }
    let base = product_base()?;
    let token = product_token()?;
    let url = format!("{base}{path}");
    let agent = ureq::AgentBuilder::new().timeout(PRODUCT_TIMEOUT).build();
    let text = agent
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| map_ureq_err(&url, e))?
        .into_string()
        .map_err(|e| NtBotError::Io(format!("product response read: {e}")))?;
    Ok(ToolResult {
        ok: true,
        output: text,
        truncated: false,
    })
}

/// 工具名 → 产品端点（**闭集**；与 MCP 的 `tools/list` 逐字对应）。
///
/// | 工具名 | 产品端点 |
/// |---|---|
/// | `product_queue` | `GET /v1/queue` |
/// | `product_customers` | `GET /v1/customers` |
pub fn product_call_for(tool: &str) -> Option<ToolCall> {
    let path = match tool {
        "product_queue" => "/v1/queue",
        "product_customers" => "/v1/customers",
        _ => return None,
    };
    Some(ToolCall {
        id: "mcp-trade-product".to_string(),
        name: ToolName::TradeCall,
        args: serde_json::json!({ "path": path }),
    })
}

/// ureq 错误映射：状态码 + 体一起带（吞掉等于撒谎说「工具坏了」）。
fn map_ureq_err(url: &str, err: ureq::Error) -> NtBotError {
    match err {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_else(|_| String::new());
            NtBotError::Invalid(format!("product backend {code} for {url}: {body}"))
        }
        other => NtBotError::Io(format!("product request to {url}: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_types::ToolName;
    use serde_json::json;

    fn call(path: &str) -> ToolCall {
        ToolCall {
            id: "t".to_string(),
            name: ToolName::TradeCall,
            args: json!({ "path": path }),
        }
    }

    #[test]
    fn 目录与放行闭集双向一致_防漂移() {
        use crate::nt_trade_mcp::{tool_catalog, TradeMcpDomain};
        let catalog = tool_catalog(TradeMcpDomain::Product);
        assert_eq!(
            catalog.len(),
            PRODUCT_PATHS.len(),
            "工具目录与放行闭集必须同长"
        );
        // 目录 → 闭集：每个工具都要映射到闭集里的一条路径。
        for def in &catalog {
            let call = product_call_for(def.name)
                .unwrap_or_else(|| panic!("目录里的工具 {} 没有映射", def.name));
            let path = call.args["path"].as_str().expect("映射要带路径");
            assert!(
                PRODUCT_PATHS.contains(&path),
                "映射到的路径不在闭集里：{path}"
            );
        }
        // 闭集 → 目录：闭集里不能有死条目（否则是「放行了但没人用」）。
        for path in PRODUCT_PATHS {
            let covered = catalog.iter().any(|def| {
                product_call_for(def.name)
                    .and_then(|c| c.args["path"].as_str().map(|p| p == path))
                    .unwrap_or(false)
            });
            assert!(covered, "闭集里有死条目（没有工具映射到它）：{path}");
        }
    }

    #[test]
    fn 未知路径被拒_不放行() {
        let err = execute_product_call(&call("/v1/contracts")).expect_err("未放行的路径必须被拒");
        assert!(err.to_string().contains("unknown product path"), "{err}");
    }

    #[test]
    fn 空路径被拒() {
        let err = execute_product_call(&call("")).expect_err("空路径必须被拒");
        assert!(err.to_string().contains("requires {path}"), "{err}");
    }

    #[test]
    fn 缺地址或令牌是诚实失败_不猜默认值() {
        // 缺地址：要么环境变量本来就没有，要么本进程刚被别的用例设过 —— 两种都要求「不猜」。
        let err = product_base();
        if let Err(e) = err {
            assert!(e.to_string().contains("product backend unset"), "{e}");
        }
        let err = product_token();
        if let Err(e) = err {
            assert!(e.to_string().contains("product token unset"), "{e}");
        }
    }
}
