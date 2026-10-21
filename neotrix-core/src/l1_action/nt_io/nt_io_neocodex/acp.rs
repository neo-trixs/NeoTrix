// ── ACP Server (Agent Client Protocol for editor integration) ──
//
// 薄适配层（2026-10-21 能力收敛）：ACP 协议面与 stdio 服务器的**唯一实现**
// 在 `neotrix-neobot` 的 `nt_acp` 模块（真实现方：session/new 方法表 ＋
// stdio 入口）。本文件只留两件事：
//
//   1. core 侧对外的数据形状（AcpRequest / AcpResponse / AcpError /
//      AcpNotification / AcpServer）—— 公开面冻结：签名、可见性、类型、
//      导出符号名一个都不改（`nt_io_neocodex` 再导出一次，下游照旧）。
//   2. 形状适配：请求 → JSON-RPC 行 → 真实现 → 响应帧 → 数据形状。
//
// ⇒ 同一能力全仓只有一处实现（能力重复门 acp-server 只记一个文件）。
// 依赖方向：core → neobot（core 本就依赖 neobot；反向不成立，neobot 不依赖 core）。
//
// `AcpServer::agent` 字段：公开面冻结保留（历史构造面），行为不再依赖它 ——
// 真实现的 agent 由 neobot 侧持有（进程级共享，见 `nt_acp::shared_agent`）。

use std::sync::Arc;

use tokio::sync::Mutex;

use super::agent::NeoCodexAgent;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AcpRequest {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AcpResponse {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<AcpError>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
    /// **未接线规格**（nt-unwired-spec）：本结构零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    ///    （2026-10-20 F9 零消费普查登记：ACP 通知面全仓零消费（编辑器接入未挂载，呼应 T7「六候选全不挂」裁决））
pub struct AcpNotification {
    pub method: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AcpError {
    pub code: i32,
    pub message: String,
}

pub struct AcpServer {
    pub agent: Arc<Mutex<NeoCodexAgent>>,
}

impl AcpServer {
    pub fn new(agent: Arc<Mutex<NeoCodexAgent>>) -> Self {
        Self { agent }
    }

    /// 处理一个请求：转调真实现（neobot 侧 ACP），本层只做形状搬运。
    ///
    /// 方法名按真实现的 ACP 方法表（initialize / auth/login / session/* 等），
    /// 错误码按 JSON-RPC 2.0 口径：请求面 -32601，真实现内部面 -32603。
    pub async fn handle_request(&self, req: AcpRequest) -> AcpResponse {
        let AcpRequest { id, method, params } = req;
        let line = serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        })
        .to_string();
        let agent = match neotrix_neobot::nt_acp::shared_agent() {
            Ok(agent) => agent,
            Err(e) => {
                return AcpResponse {
                    id,
                    result: None,
                    error: Some(AcpError {
                        code: -32603,
                        message: e.to_string(),
                    }),
                }
            }
        };
        match agent.handle_line(&line) {
            Ok(frames) => match frames.into_iter().next() {
                Some(frame) => {
                    let result = frame.get("result").cloned();
                    let error = frame.get("error").map(|err| AcpError {
                        code: err
                            .get("code")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(-32603) as i32,
                        message: err
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("unknown error")
                            .to_owned(),
                    });
                    AcpResponse { id, result, error }
                }
                None => AcpResponse {
                    id,
                    result: None,
                    error: Some(AcpError {
                        code: -32603,
                        message: "no response frame".to_owned(),
                    }),
                },
            },
            Err(e) => AcpResponse {
                id,
                result: None,
                error: Some(AcpError {
                    code: -32601,
                    message: e.to_string(),
                }),
            },
        }
    }

    /// Run ACP server over stdio (JSON-RPC 2.0 line protocol)
    /// **未接线规格**（nt-unwired-spec）：本方法零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    ///    （2026-10-20 F9 零消费普查登记：ACP stdio 入口全仓零调用方 ⇒ 编辑器接入通道未挂载（T7 裁决后遗留））
    pub async fn run_stdio(&self) {
        neotrix_neobot::nt_acp::run_stdio();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 转发面：请求交给真实现（neobot 侧 ACP），回的是协议帧而非本地拼的。
    ///
    /// 注意：本用例会装载默认 agent（本地库）⇒ 首次运行会在 `~/.neobot` 建库
    /// （与 `neobot acp` 命令同口径，属预期副作用，不影响断言）。
    #[test]
    fn forwards_request_to_real_acp() {
        let server = AcpServer::new(Arc::new(Mutex::new(NeoCodexAgent::new("acp-test"))));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let resp = server
                .handle_request(AcpRequest {
                    id: 1,
                    method: "initialize".into(),
                    params: serde_json::json!({}),
                })
                .await;
            assert_eq!(resp.id, 1);
            assert!(resp.error.is_none(), "initialize 不得报错：{:?}", resp.error);
            let result = resp.result.expect("initialize 必须回 result");
            assert_eq!(
                result.get("protocolVersion").and_then(|v| v.as_i64()),
                Some(1)
            );
        });
    }

    /// 未知方法由真实现明确拒（-32601）：适配层不编造成功，也不吞错误。
    #[test]
    fn unknown_method_is_rejected_by_real_acp() {
        let server = AcpServer::new(Arc::new(Mutex::new(NeoCodexAgent::new("acp-test"))));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let resp = server
                .handle_request(AcpRequest {
                    id: 2,
                    method: "frobnicate".into(),
                    params: serde_json::json!({}),
                })
                .await;
            assert_eq!(resp.id, 2);
            assert!(resp.result.is_none(), "未知方法不得回 result");
            let err = resp.error.expect("未知方法必须报错");
            assert_eq!(err.code, -32601);
            assert!(err.message.contains("unknown method"), "{}", err.message);
        });
    }
}
