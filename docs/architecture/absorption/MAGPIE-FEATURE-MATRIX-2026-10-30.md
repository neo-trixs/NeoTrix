# Magpie 特性矩阵 — 配额面 + 网关面 + 隐私面（2026-10-30）

> 目的：把 magpie 的**全部可观察特性**拆成可判定条目，逐项给出我方落点与状态。
> 口径：状态只有四种 —— 已接线（有生产消费者）· 已有方向（结构存在但未接消费面）· 缺失 · 不取（附理由）。
> 外部真源：`usemagpie.ai` 的 quota 面（技能 `magpie-quota` 记录的命令/JSON 契约）+ `yetone/magpie` 网关面/隐私面（MIT，见吸收记录）。
> 指针守恒：行号会漂移，复核用 `rg_reliable.py`（R-GRAN-1）。

## 0. 三个 magpie 面

| 面 | 形态 | 主要能力 | 我方对应 |
|---|---|---|---|
| 配额面 | 本地 app + `magpie quota` CLI + 网关 `GET /v1/magpie/quotas` | 订阅/计划/余额、窗口、等待、历史 | `nt_magpie_quota.rs` + `neotrix magpie` CLI |
| 网关面 | OpenAI 兼容本地网关（默认 3425） | 路由组、意图路由、中间件、命名密钥、限流、配额感知选模 | `nt_magpie_gateway.rs` + `crates/neotrix-gateway` |
| 隐私面 | 出网前的可逆掩码（Settings → Privacy） | 规则检测、稳定占位符、回复还原、内存 only、fail-closed | `nt_privacy_mask.rs` + `privacy_guard.rs` |

三面的共同点：**凭据、配额、真值只在本地收口**，厂商与 agent 都拿不到不该拿的东西。这是我方吸收的主线（`nt_magpie_gateway.rs` 头注释）。

## 1. 配额面特性拆解

| 编号 | 特性 | 外部契约 | 我方落点 | 状态 |
|---|---|---|---|---|
| Q1 | 全量配额读取 | `magpie quota --json` 返回数组 | `nt_magpie_quota.rs::QuotaSnapshot::fetch` | 已接线（CLI `neotrix magpie quota`） |
| Q2 | 过滤 | `provider` / `name` / `kind` | `QuotaFilter` | 已接线（`--provider/--name/--kind`） |
| Q3 | 三种 kind | `subscription` / `plan` / `balance` | `QuotaEntry::kind_norm` | 已接线 |
| Q4 | 窗口字段 | `name/used/remaining/resetsAt/unlimited/display/amount/limit/unit` | `QuotaWindow` | 已接线 |
| Q5 | 账户字段 | `provider/name/user/plan` | `QuotaEntry` | 已接线 |
| Q6 | 余额字段 | `balance`（货币/credits） | `QuotaEntry::balance_amount` | 已接线 |
| Q7 | 错误语义 | `error` 必须明说，不当空 | `Availability::Unknown` | 已接线 |
| Q8 | 新鲜度 | `asOf`/`readAt`，1 分钟内复用 | `QuotaSnapshot::is_fresh` | 已接线 |
| Q9 | 最近服务 | `last` / `lastServedAt` | `QuotaEntry::{last,last_served_at}` | 已接线（显示） |
| Q10 | 等待 | `magpie quota wait <name> [--timeout]`，退出码 0/1/2/130 | `neotrix magpie wait` + `WaitPlan` | 已接线 |
| Q11 | 历史 | `magpie quota history <name> --days 7`，保留 45 天 | `QuotaHistory` | 已接线 |
| Q12 | 网关回退 | `GET :3425/v1/magpie/quotas` | `QuotaSnapshot::fetch`（数组或 `data`/`quotas` 包装） | 已接线 |
| Q13 | 不碰 reset | `quota reset` 会花掉 Codex 重置额度 | 无该子命令（结构上不可达） | 不取（安全） |
| Q14 | 不碰 credits/auto-reset/alert | 用户设置 | 无该子命令 | 不取（安全） |

## 2. 网关面特性拆解

| 编号 | 特性 | 外部形态 | 我方落点 | 状态 |
|---|---|---|---|---|
| G1 | 统一 base_url / 协议兼容 | OpenAI / Anthropic / Gemini | `nt_magpie_gateway.rs::ProtocolType` | 已有方向（协议枚举，未接真实上游） |
| G2 | 凭据隔离 | key 只在网关 | `SecretHandle` | 已有方向（env 读取，未接真实调用） |
| G3 | 复杂度路由 | 任务类型 -> 模型 | `route_by_complexity` | 已接线（headless 消费） |
| G4 | 路由组 | 多模型/账号打包 | `crates/neotrix-gateway/src/nt_routing_group.rs` | 已有方向（无生产调用方） |
| G5 | 意图路由 | 小模型/规则分流 | `nt_intent_router.rs` | 已有方向 |
| G6 | 中间件链 | onRequest/onEvent/onResponse | `nt_gateway_middleware.rs` | 已有方向 |
| G7 | 命名密钥 + 窗口限流 | key + 429 | `nt_gateway_key.rs` | 已有方向 |
| G8 | 模型/账户白名单 | `provider/model`、`provider/*` | `GatewayKey::allows_model/account` | 本次补齐（S6） |
| G9 | 配额感知选模 | 余额不足降级 | `MagpieQuota` -> `QuotaSnapshot` | 已接线（路由消费） |
| G10 | 会话粘性 | 同一会话固定成员 | `nt_routing_group.rs` | 已完成（测试绿） |
| G11 | 持久化 | 重启恢复窗口/粘性 | 无 | 缺失（S3） |
| G12 | 真实上游调用 | 转发到厂商 | 无（当前返回模拟输出） | 缺失（S2） |
| G13 | JS 插件中间件 | Bun 运行时 | 无（纯 Rust trait） | 不取（先跑通 Rust，S4） |
| G14 | 小模型意图分类 | 模型读 turn | 无（规则 fallback） | 缺失（S5，可选） |

## 3. 本次补齐的边界

补齐 Q1-Q12 + G8 + G9 的完整语义；G11/G12 明确列为未完成（不做假接线）。G13/G14 不取，理由见上表。

判定「已接线」的标准：有生产消费者（CLI 或路由），且有单测覆盖失败态。仅导出不算。

## 3.5 隐私掩码面特性拆解（2026-10-30 落地）

外部契约来自 magpie README 的 "Privacy masking" 段：掩码在**本机**发生，厂商只看到
`{{API_KEY_k3v9x2mq}}` 这类占位符，回复里再换回真值。逐条拆解如下。

| 编号 | 特性 | 外部契约（README 原文语义） | 我方落点 | 状态 |
|---|---|---|---|---|
| P1 | 规则检测 | API keys、private keys、tokens、emails、卡号/证件号须过校验和 | `nt_privacy_mask.rs::build_rules`（8 条规则） | 已接线（opt-in） |
| P2 | 本地模型检测 | 姓名/地址/密码交给本机 1.6GB 模型 | 无 | 不取（成本 >> 规则收益；规则漏网值走 Never-mask 之外的显式规则扩展） |
| P3 | 稳定占位符 | 同一个值每次得到同一个占位符 | `nt_privacy_mask.rs::Vault::intern`（FNV-1a 派生） | 已接线 |
| P4 | 回复还原 | 回复里的占位符换回真值 | `privacy_guard.rs::ingress_privacy_guard` + `execution.rs::call_provider` | 已接线（文本） |
| P5 | 流式还原 | 流式文本与 tool-call 参数都要还原 | `execution.rs::restore_stream` + `StreamRestorer` | 部分接线：流式文本已接；tool-call 参数当前 `LlmResponse` 无该字段 ⇒ 缺口 |
| P6 | 不落盘 | 真值只在内存，记录只留 kind/长度/首字符 | `Vault`（进程内）+ `MaskFinding.preview` | 已接线 |
| P7 | fail-closed | 掩码开启但跑不了时扣住请求（503），不原样发出 | `MaskError::VaultFull` + `privacy_guard` 返回 `Err` | 已接线（vault 满即阻断，不淘汰） |
| P8 | Mask / Warn / Block | 每条规则可掩码、仅告警、或阻断 | `MaskAction` 三态 | 已接线（规则表当前全 Mask） |
| P9 | Never mask | 用户指定永不掩码的值 | `NEOTRIX_PRIVACY_NEVER_MASK` | 已接线 |
| P10 | 示例邮箱不掩 | `example.com` / `.test` / `.invalid` 保持原样 | `is_example_email` | 已接线 |
| P11 | 可检查 | 列出每个请求厂商实际看到了什么 | `MaskFinding.placeholder`（数据面） | 已有方向：无 CLI/UI 展示面 |
| P12 | 自定义词/模式 | 用户自己的词与正则 | `NEOTRIX_PRIVACY_NEVER_MASK` 只覆盖「不掩」 | 缺失（自定义掩码词未接） |
| P13 | 默认关闭 | 用户显式在 Settings 打开 | `privacy_mask` 配置默认 `None` → 关闭 | 已接线 |
| P14 | 敏感词双向过滤 | word-guard 中间件：请求与回复都可拦/掩 | 无 | 不取（与本面的 PII 掩码不同问题；另立中间件项） |
| P15 | 按 kind 细粒度开关 | secrets 与 personal data 各自开关，还有护照/IBAN/MAC/公网 IP | 统一开关 | 缺失（规则已分 kind，开关未分） |
| P16 | 7 天计数 | 每个值被挡了几次 | 无 | 缺失（无持久统计，且 P6 要求不落盘 ⇒ 只可进程内计数） |

**边界**：P5 的 tool-call 参数、P11/P12/P15/P16 是**已知缺口**，不是已完成。
把它们当完成证据引用是错的。

## 4. 证据/引文

外部契约（技能 `magpie-quota` 记录的 CLI/JSON 面，2026-10-30 核对）：

1. `magpie quota --json` / `magpie quota <provider|name|kind> --json` — 全量与过滤读取。
2. `curl -s http://127.0.0.1:3425/v1/magpie/quotas` — 网关回退端点。
3. `magpie quota wait <name> --timeout 6h` — 退出码 0/1/2/130。
4. `magpie quota history codex --json --days 7` — 45 天保留。
5. https://github.com/yetone/magpie (MIT) — 网关面：路由组/意图路由/中间件/密钥限流。
6. https://github.com/yetone/magpie#privacy-masking (MIT) — 隐私面：本机掩码、稳定占位符 `{{API_KEY_k3v9x2mq}}`、流式与 tool-call 参数还原、真值只在内存、掩码跑不了就扣住请求（fail-closed）。

仓内落点（落点文件均存在）：

- 落点：`neotrix-core/src/l1_action/nt_io/nt_io_provider/common/nt_privacy_mask.rs:404` — 规则表 + 可逆掩码 + 流式还原器。
- 落点：`neotrix-core/src/l1_action/nt_io/nt_io_provider/common/privacy_guard.rs:341` — 出网接入点（`mask_outbound_pii`）。
- 落点：`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/execution.rs:42` — 流式还原泵。
- 落点：`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/execution.rs:474` — 非流式回复还原。
- 落点：`neotrix-core/src/config.rs:22` — `privacy_mask` 持久化开关。

- 落点：`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_magpie_quota.rs:1` — 配额完整模型与客户端。
- 落点：`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_magpie_gateway.rs:1` — 配额感知路由。
- 落点：`neotrix-core/src/entry/nt_magpie.rs:1` — CLI `quota|wait|history`。
- 落点：`crates/neotrix-gateway/src/nt_gateway_key.rs:1` — 命名密钥与白名单匹配。
- 落点：`crates/neotrix-gateway/src/nt_routing_group.rs:1` — 路由组与会话粘性。
- 落点：`docs/sessions/2026-10/handoff-magpie-absorb-2026-10-22.md:1` — 网关面吸收记录（S1-S6）。

> 状态边界：G11/G12 是「已知缺口」，不是「已完成」。任何把矩阵当完成证明的引用都错。
