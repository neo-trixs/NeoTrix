# 吸收记录：shuttle-hq/shuttle（2026-10-21）

> 入参形态：URL-only（`https://github.com/shuttle-hq/shuttle`）。
> 规则：`docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（许可先核 → 逐条读代码 grounding → 记录真伪是唯一硬停）。
> 结论：**主体不吸收**；只留一个**条件性**应用面（它是 stdio MCP server，我方 MCP 客户端也是 stdio）。

## 1. 许可（raw 核到全文）

| 项 | 值 | 证据 |
|---|---|---|
| LICENSE | **Apache-2.0** | `https://raw.githubusercontent.com/shuttle-hq/shuttle/main/LICENSE` 全文（APPENDIX 段写 `Copyright 2022 Shuttle`） |
| 结论 | 可用（含专利授权、需保留 NOTICE/变更声明） | 同上 |

证据等级：**只读源码 + raw 许可**。未 clone、未构建、未运行、未试装。

## 2. 它是什么（源码面）

- 托管部署平台：Rust 服务的「push 即部署」（workspace 成员含 `admin` / `api-client` / `builder` / `cargo-shuttle` / `codegen` / `common` / `ifc` / `mcp` / `runtime` / `service`）。
- 唯一与我方有交集的成员是 `mcp`。

### 2.1 `mcp` = stdio MCP server（已核）

`mcp/Cargo.toml`（raw 核）：

```toml
name = "shuttle-mcp"
version = "0.57.2"
description = "Shuttle MCP server"
rmcp = { workspace = true, features = ["server", "transport-io", "macros"] }
```

`mcp/src/lib.rs`（raw 核）：

```rust
use rmcp::{transport::stdio, ServiceExt};
pub async fn run_mcp_server() -> Result<(), anyhow::Error> {
    let service = ShuttleMcpServer::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
```

⇒ 传输层是 **stdio**（`transport-io`），不是 HTTP/SSE。

`mcp/src/mcp.rs`（raw 核，读到 80 行）暴露的工具：`deploy` / `deployment_list` / `deployment_status` / `logs` / `project_status` / `project_list` / `project_create`（其余工具在本文件后半段，**未逐条读完** ⇒ 只记已见者）。

## 3. 与我方的对位

| 面 | shuttle | neobot | 判定 |
|---|---|---|---|
| 域 | 托管部署平台（远端 API） | 本机 agent（本机文件/进程） | **不同域 ⇒ 主体不吸收** |
| MCP 传输 | stdio server（rmcp） | stdio client（`nt_mcp_bridge`） | 同构但**方向相反** |
| 工具描述面 | `#[tool(description = "...")]` 宏即契约 | 工具 schema + 策略判级 | 可借「描述即契约」的写法，**已具备** |
| 权限模型 | 平台账号/API key | 档位判级 + 声明式规则（本轮 G2） | 我方更细 |

## 4. 决策

- **不吸收**：它的核心能力（构建/部署/日志）绑定 Shuttle 托管 API，接进来等于把一个外部平台塞进本机 agent 的工具面，收益（少写一个部署脚本）远小于成本（账号、密钥、外部故障域）。
- **条件性条目**：若将来需要「常驻服务 + 外部可见入口」，`shuttle-mcp` 是一个**现成的 stdio MCP server 样本**（可当被测 server，用来验我方 client 的 image/结构化返回路径）。条件：① 用户改口径要托管；② 有 Shuttle 账号与 API key。
- 其 `cargo-shuttle` CLI 是否有 `mcp` 子命令：**未证实**（`cargo-shuttle/src/main.rs` 与 `src/cli.rs` 两处 raw 路径均 404 ⇒ CLI 源码布局未定位，不凭猜写结论）。

## 5. TODO 建议

| id | 优先级 | 内容 |
|---|---|---|
| `neobot-shuttle-mcp-optional` | low（条件性） | 用 `shuttle-mcp` 当**被测 stdio MCP server**，验我方 client 的 image 块与结构化返回（不接它的部署能力）。回访条件见 §4。 |

## 6. 未证实清单（诚实边界）

1. `mcp/src/mcp.rs` 只读到前 80 行 ⇒ 工具全集未枚举完。
2. `cargo-shuttle` 是否内建 MCP 子命令未证实。
3. 未实测其 server 在无账号时的行为（是否需要 token 才能初始化）。
