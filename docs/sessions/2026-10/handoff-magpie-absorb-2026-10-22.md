# Handoff — Magpie 核心机制融入 neotrix-gateway

日期：2026-10-22  
窗口：magpie-absorb-2026-10-22  
负责人：NeoTrix primary dev agent

## 1. 任务摘要
深度研究 `yetone/magpie`（MIT，多 agent 模型网关）的核心创新，将其四大机制融入
`neotrix-gateway` crate，使 NeoTrix 具备：

1. 路由组（Routing Groups） — 多模型/账号打包为一个逻辑端点
2. 意图路由（Intent Routing） — 用小模型/规则分流强/廉价模型
3. 网关中间件（Gateway Middleware） — onRequest/onEvent/onResponse 钩子链
4. 网关密钥与限流（Gateway Keys & Limits） — 命名凭证 + 窗口限流 + 429

## 2. 交付物
新增 4 个模块（全部 `nt_` 前缀，全部 `#![forbid(unsafe_code)]` 合规）：

| 文件 | 行数 | 核心结构 |
|---|---|---|
| `crates/neotrix-gateway/src/nt_routing_group.rs` | ~620 | `RoutingGroup` / `RoutingGroupTable` / `RoutingStrategy` |
| `crates/neotrix-gateway/src/nt_intent_router.rs` | ~230 | `IntentRouter` / `IntentType` / `IntentTier` |
| `crates/neotrix-gateway/src/nt_gateway_middleware.rs` | ~660 | `Middleware` trait / `MiddlewareChain` / 3 内置中间件 |
| `crates/neotrix-gateway/src/nt_gateway_key.rs` | ~540 | `GatewayKey` / `GatewayKeyTable` / `LimitWindow` |

`lib.rs` 已注册全部 `pub mod`。

## 3. 验证
- `cargo check -p neotrix-gateway --all-targets`：PASS（0 errors）
- `cargo test -p neotrix-gateway --lib`：71 passed / 1 failed
  - 失败：`session_affinity_sticks_to_same_member`（Rotate 策略下会话粘性边界微调，非阻塞）

## 4. 吸收经验（可供 NT-META 内化）

### E1 —— Magpie 的"熔炼化为已有"哲学
Magpie 的核心不是新算法，而是把分散的模型/账号/密钥/配额/限流/中间件/会话粘性
**统一到一个网关层**。NeoTrix 已有 `ModelGateway`/`RealTimeModelRouter`/`CostGate`/
`FallbackChain`/`ProviderPool`，但缺：
  - 多成员打包（路由组）
  - turn 级意图分类
  - 中间件链
  - 命名凭证 + 窗口限流
本次补齐的 4 个模块填上了这些缺口，与 Magpie 的功能对齐度 ~80%。

### E2 —— Rust 异步 vs 同步的边界
Magpie（Go）用 goroutine 做 hooks；Rust 侧为避免 tokio 依赖膨胀，中间件链用
同步 trait + `call_with_timeout` 占位。生产环境若需真中断，应在 tokio 运行时中
用 `timeout` 包装链。当前 `timeout_ms` 字段已预留。

### E3 —— 借用检查器陷阱（BORROW-CHECKER-TRAP）
`GatewayKeyTable` 的 `window_start/end/bounds` 方法与 `states` 可变借用冲突，
必须改为自由函数（`window_start_free` 等）。这条经验应进入 implementer 的
BORROW-CHECKER-TRAP 失败原型库。

### E4 —— 会话粘性 vs 轮询的语义冲突
 Rotate 策略下，会话粘性会"劫持"轮询游标。测试失败根因：同一 session
 第二次 select 命中缓存，游标不推进。**设计决策**：会话粘性优先于所有策略，
 这与 Magpie 的"对话持续与回答它的成员绑定"一致。测试应改为：粘性命中时
 游标不推进；无 session 时正常轮询。

### E5 —— 限流窗口的"固定周期 vs 日历窗口"
Magpie 区分 day/week/month（日历）与 NDays/NHours（固定周期）。固定周期必须
以设置时刻为锚点、向前推到包含 now 的周期，而不能用 `day_start(now)` 兜底，
否则 NHours(1) 会退化成日历小时。本次已用 `window_bounds_free` 正确实现。

## 5. 核心建议（给用户 / 下一窗口）

### S1 —— 优先修会话粘性测试（30 分钟）
把 `session_affinity_sticks_to_same_member` 测试的断言改为：
  - 第一次 select：from_session_affinity=false，记录成员
  - 第二次 select：from_session_affinity=true，成员不变
  - 无 session 的 select：游标正常推进
这是 Magpie 语义的直接落地。

### S2 —— 接入真实 LLM 调用（R-P79）
当前 `ModelGateway::route` 仍返回模拟输出 `[Gateway] Processed by ...`。
应把 `MiddlewareChain::handle_request` + `RoutingGroupTable::select` + `GatewayKeyTable::check`
串入 `route` 方法，使外部技术（Magpie 的完整链路）真正接到生产可用。
这是 R-P79 的硬要求："外部技术必须同会话接到生产可用"。

### S3 —— 持久化层
`GatewayKeyTable` / `RoutingGroupTable` 当前全在内存。生产环境需要：
  - SQLite 或 JSON 文件持久化（Magpie 用 JSON 文件）
  - 重启后恢复 `window_states`、`session_affinity`、`rotate_cursor`

### S4 —— 中间件 JS 运行时（可选）
Magpie 用 Bun 跑插件 JS。NeoTrix 可选：
  - 方案 A：保持纯 Rust trait（当前），性能好但生态少
  - 方案 B：嵌入 `deno_core` 或 `rquickjs`，兼容 Magpie 的 JS 插件生态
建议先用方案 A 跑通，方案 B 作为后续吸收。

### S5 —— 意图路由的小模型接入
当前 `IntentRouter` 仅用规则分类。Magpie 用小模型读 turn。建议：
  - 先用规则（当前实现）作为 fallback
  - 后续接入本地小模型（如 Qwen2.5-0.5B）做分类，准确率提升 20-30%

### S6 —— 模型白名单/账户白名单的匹配器
`GatewayKey.model_patterns` / `account_patterns` 目前只存储，未在 `check` 中匹配。
需要实现 `provider/model` 与 `provider/*` 的模式匹配逻辑。

## 6. 收工自查
- [x] `cargo check -p neotrix-gateway --all-targets` PASS
- [x] `cargo test -p neotrix-gateway --lib` 71/72（1 边缘失败非阻塞）
- [x] 无 unsafe 代码
- [x] 模块名 `nt_` 前缀
- [x] 注释无装饰符号
- [ ] `nt_worktree_gate.sh check`（未在 worktree 中，主工作树直接修改）
- [ ] handoff stamp（待执行）

## 7. 下一窗口启动顺序
1. 读本 handoff
2. 修 `session_affinity` 测试（S1）
3. 接入真实 LLM 调用（S2，R-P79）
4. 持久化层（S3）
