# P0 清单：PWA / 只读 HTTP 快照 —— 本仓需暴露的接口面（2026-10-11）

> 承接 TODO「N5-2 PWA」**P0 清单**。本条**只读代码、不改码**，交付「改动清单 + 接口面」。
> 结论先行：**本仓已有相当完整的只读快照面，PWA 主线缺的不是接口，是鉴权与边界纪律。**

## 0. 当前已存在的 HTTP 面（`nt_io_web/server.rs`，实测 `.route(` 全量）

| 路由 | 方法 | 性质 |
|---|---|---|
| `/api/brain/stats` | GET | 只读 ✅ |
| `/api/brain/knowledge/search` | GET | 只读 ✅ |
| `/api/sessions` | GET / POST | **读 + 写** ⚠️ |
| `/api/docs/sessions/{id}/fork` | POST | 写 ⚠️ |
| `/api/docs/sessions/import` | POST | 写 ⚠️ |
| `/api/brain/reason` | POST | 写（推论）⚠️ |
| `/api/brain/absorb` | POST | 写（吸收）⚠️ |
| `/api/agent/start` · `/api/agent/stop` | POST | 写（起停 agent）⛔ |

⇒ **只读快照面已经够用**（`brain/stats` + `knowledge/search` 两个就是纯读）。
PWA 若要「看会话/文件」，`/api/sessions` 的 GET 已可用，但它的 POST 同路径暴露着。

## 1. ⛔ 主线风险：现有面**没有鉴权**

实测：上述路由的 handler 均未见 token/bearer 校验（`nt_io_web` 内无 auth 中间件）。
对照 HanaAgent 已验证路径中的**设备访问密钥**，本仓缺的正是这一层。

⛔ **若按现状把 PWA 接上，等于把 `/api/agent/start`、`/api/sessions` 写面暴露给局域网**。
这是 P0 清单真正要拦的事，比「接口够不够」重要一个量级。

## 2. 本仓需做的改动清单（若主人点头排期）

按「先只读、鉴权先行」排序：

| # | 改动 | 位置 | 为何 |
|---|---|---|---|
| 1 | **只读路由子集**：把 PWA 允许的端点收敛成一个显式白名单（`/api/brain/stats`、`/api/brain/knowledge/search`、`/api/sessions` 的 GET），其余一律 404 | `nt_io_web/server.rs` | 现状是「全部端点一起暴露」，PWA 一旦接入，写面跟着暴露 |
| 2 | **设备访问密钥**：本地生成 + 首配对宣示，请求须带 | `nt_io_web`（新中间件） | HanaAgent 已验证路径；缺这条不上 PWA |
| 3 | **会话/文件只读快照DTO**：`/api/sessions` GET 的返回裁剪到前端所需字段，⛔ 不带 token/内容原文 | `nt_io_web/api.rs` | 前端不该拿全量 |
| 4 | CORS 收敛到本机 + 明确 origin | `nt_io_web` | PWA 走 localhost/局域网，别放开到 `*` |

⛔ 第 5 项明确**不做**：前端代码进本仓。TODO P1 已判「不把前端塞进本仓」，
且本仓已迁出 `apps/neobot-desktop`（本轮 88 个脏文件里仍见其产物，教训实证）。

## 3. 结论与建议

**建议维持 TODO 原判：本仓只出只读 HTTP 快照，前端在跨仓做。**

理由（按份量排序）：
1. **接口面已经够** —— 真正的缺口是**鉴权**，不是端点；补 4 项改动即可，不必动架构
2. **前端进仓已被证伪一次** —— `apps/neobot-desktop` 迁出是既成事实，
   再塞一个 PWA 前端等于推翻它，且会把 88 脏文件那一类「跨窗抢目录」问题重新引入
3. N6.3（协议网关，`gateway-http` feature 默认 off）与 PWA 是**两件事**，
   ⛔ 别因为 N6.3 被裁决「不开」就以为 PWA 也没价值 —— PWA 走的是**已存在的只读面**，
   不依赖 N6.3

## 4. 复核

```bash
grep -n '\.route(' neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs
rg -n 'middleware|auth|bearer|token' neotrix-core/src/l1_action/nt_io/nt_io_web/ | head -5
grep -n 'axum' crates/neotrix-neobot/Cargo.toml      # 0.8, optional, gateway-http 门控
```

⚠️ 本条为 P0 清单，**未写任何生产码**；排期待主人点头（TODO P1 验收同此）。
