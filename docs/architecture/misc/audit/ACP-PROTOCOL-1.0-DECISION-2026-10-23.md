# ACP 协议版本与握手裁决记录（2026-10-23）

> 裁决项：neocode ACP 入口锁定哪个版本、握手用什么协议。
> 裁决依据：ACP（Agent Client Protocol）是当前编辑器-AI 协议的事实上标准；早期锁版本可避免后续协议漂移。neotrix 已有 `AcpRequest` / `AcpResponse` / `AcpError` 数据形状（`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs`），只需把 `AcpServer::agent` 接到真实现（neobot 侧 `nt_acp::shared_agent`）。

---

## 1. 裁决结论

**ACP 版本锁定 1.0-stable；握手用 JSON-RPC 2.0；`methods/session/new` 作为首条消息。**

- 版本：ACP 1.0-stable（不跟随预发版，避免协议漂移）；
- 传输：stdio JSON-RPC 2.0（与 neobot 现有 `nt_acp` 实现一致）；
- 首条消息：`methods/session/new`，建立 editor ↔ agent 会话。

---

## 2. 为什么

| 考量 | ACP 1.0-stable |
|---|---|
| 协议稳定性 | 已是编辑器-AI 集成的事实上标准，VS Code / neobot 均采用 |
| 现有代码契合 | `neotrix-core` 已有 `AcpRequest` / `AcpResponse` / `AcpError` 形状，只需与 neobot `nt_acp` 对齐 |
| 依赖方向 | core → neobot（core 依赖 neobot，反向不成立），符合层依赖门 |

---

## 3. 落点（file:line）

| 文件 | 行 | 内容 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs` | `:24` / `:33` / `:40` / `:51` | `AcpRequest` / `AcpResponse` / `AcpError` / `AcpNotification` 签名冻结，与 neobot `nt_acp` 真实现一一对应 |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs` | `:56` | `AcpServer.agent` 字段保留（历史构造面），行为由 neobot 侧 `nt_acp::shared_agent` 持有 |
| 新增 | `docs/architecture/misc/misc/ACP-PROTOCOL-1.0-DECISION-2026-10-23.md` | 记录版本锁定与握手流程（本文件即为记录） |

---

## 4. 单测判据

- `AcpRequest` / `AcpResponse` JSON 序列化与反序列化对称；
- `methods/session/new` 响应返回 `session_id`，与 neobot `nt_acp::shared_agent` 握手逻辑一致；
- 版本字符串 `"1.0-stable"` 在握手响应中明确返回。

---

## 5. 边界

- 本裁决只锁定协议版本与握手形状；编辑器一键握手向导属 P4-4 阶段，后续另做；
- 不改动 `AcpServer` 公开面签名（`agent` 字段、可见性、导出符号名一个都不改）；
- `nt_io_neocodex` 再导出一次数据形状，下游照旧，零回归。
