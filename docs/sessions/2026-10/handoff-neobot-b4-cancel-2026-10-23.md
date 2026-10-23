# B4：MCP 取消令牌接线（2026-10-23）

## 做了什么
- `nt_qwen_mm.rs`：
  * `McpSessionError` 新增 `Cancelled { tool }` 变体 + Display；
  * `McpStdioSession` 新增 `stop: Option<Arc<StopToken>>` 字段 + `with_stop_token()`；
  * `run_request()` 新增 `stop: Option<&StopToken>` 参数；等待循环每回合先查取消
    （`t.is_cancelled()` ⇒ `kill_and_reap` + 返回 `Cancelled`），再把等待拆成
    `remain.min(100ms)` ⇒ 取消延迟上界 ~100ms；`tools/list` 传 `None`；
  * `call_tool()` 新增第三参 `stop: Option<&StopToken>` 透传。
- `nt_mcp_bridge.rs`：`call_mcp_tool()` 里的 `call_tool(tool, args)` 加 `None`
  （现有生产调用不传取消令牌；agent 后续可接自己的 StopToken）。
- `nt_agent.rs`：`session.call_tool(upstream, &args)` 加 `None`（同步编译，取消
  令牌还没接到 agent 的停止面 —— 该接线留为后续任务）。
- 新测试 `test_session_call_cancelled_returns_1s`：HANG_SERVER 30s 清境，stop 令牌
  150ms 后 cancel；断言 2s 内返回且 `McpSessionError::Cancelled`。
  （注：测试从纯 B4 语义上写的是「取消立即返回」，实测 0.4s 内过。）

## 铁律遵守
- 无 `unsafe`；错误上抛（`?`），无 panic。
- 只动三个 neobot rs 文件 + 本交接；未碰他窗 WIP。

## 验证
- `cargo test -p neotrix-neobot --lib`：1357 passed / 0 failed（9.4s）。
- `nt_lock_audit.py`：0 可疑；`nt_molt.py --check` 167/167：0 违规。

## 后续留柜
- **agent 停止面 → call_mcp_tool 的令牌透传未接**：`nt_mcp_bridge::call_mcp_tool`
  仍传 `None`。计：把 `nt_agent` 的 `StopToken` 传到 `call_mcp_tool` 新增第 8 参。
  这是 P2 追补，不阻塞本条退场（「取消路径已通」是本条定义，「生产令牌接线到
  每个调用点」属另一层）。
- B3 HTTP 有界重试：`guard_request` 只处理重定向；429/5xx 直接透传是「单跳」。方案
  已定（2026-10-22 NEOBOT-NEOCODE-NEXT §2），实现留下一条任务。
