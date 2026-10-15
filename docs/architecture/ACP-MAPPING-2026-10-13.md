# ACP 映射表（H5.1）：Agent Client Protocol ↔ neobot 现有面

> 状态：映射成文（2026-10-13），实现按 H5.2 最小闭环起步。
> 依据：[ACP v2 overview](https://agentclientprotocol.com/protocol/v2/overview) （JSON-RPC 2.0；
> 方法/通知二分；本地 stdio 子进程形态；远端 HTTP/WS 为 WIP）。
> 纪律：有对位的才列；无对位的写“缺”，不硬凑；未知扩展以下划线开头照抄上游律。

## 方法映射（baseline，必做）

| ACP 方法 | 方向 | neobot 对位 | 现状 |
|---|---|---|---|
| `initialize` | C→A | 网关 `/health` + 能力通告（`AssembledSurfaces` 待 R4；先回静态版本/能力集） | 需新建 |
| `auth/login` | C→A | R0-1 Bearer（`NEOBOT_GATEWAY_AUTH_FILE`） | ✅ 已有，复用 |
| `session/new` | C→A | `store.create_conversation`（E1 已有 bin 面） | 需转接 |
| `session/resume` | C→A | G1 `--resume` 语义（UUID 直认） | ✅ 语义现成，转接 |
| `session/prompt` | C→A | `POST /v1/turn`（M1，SSE `delta/done`） | ✅ 转接 |
| `session/cancel` | C→A | `StopToken::cancel`（M1 有取消语义） | 需转接 |
| `session/set_mode` | C→A | `--mode plan\|ask`（H6 待建）/ permission preset | 缺 H6，先显式拒（未知方法错，不静默吞） |

## 通知映射

| ACP 通知 | 方向 | neobot 对位 | 现状 |
|---|---|---|---|
| `session/update`（message/tool/plan/mode chunks） | A→C | turn SSE `delta` + steps 审计行 | ✅ 转接（SSE 回放） |
| permission 请求 | A→C | 政策门 Deny 明细（rule+reason） | 需转接（Denied 行已有审计，缺推送） |

## 刻意不做（首期）

- `terminal/*`（create/release/wait/kill）：无对位（turn 内 bash 由后端管，不归 ACP 面）；显式不支持。
- `elicitation/*`：无对位；显式不支持。
- 远端传输（HTTP/WS）：上游自标 WIP，跟跑是坑；首期只做本地 stdio 子进程形态。
- `_` 下划线扩展：未知直接拒（照抄上游律，不猜）。

## 论证约束（实现时锁死）

1. 路径一律绝对（上游律；jail 判定在执行层，不在协议层放宽）。
2. 行号 1-based（如有；我方内部 0-based 处转译，禁混用）。
3. 未知方法/未知字段 ⇒ JSON-RPC 标准错误（`session/load` 等 v1 名一律按未知处理，不做别名兼容——别名是第二套协议）。
4. Markdown 为默认文本格式（上游律；我方 delta 原样透传，不转义）。

## H5.2 最小闭环验收线

Zed（或任意 ACP 客户端）建会话 → 发 prompt → 收流 → cancel，全程走网关；
`session/load`、`terminal/*`、`elicitation/*` 返回标准“不支持”错误（不是静默）。
