# neobot 用量/额度对齐点设计稿（2026-10-07）

只写设计，不改生产代码、不 git commit。对标 yetone/magpie 的 quota/usage 对齐点，
依据现状：`crates/neotrix-neobot/src/nt_cost.rs`、`nt_reply_tag.rs`、`nt_store/mod.rs`、
`nt_store/nt_store_ledger.rs`、`nt_routing.rs`、`apps/neobot-desktop/src/commands.rs`。

---

## 1. 现状摸底

### 1.1 计价与「单轮用量」

- `nt_cost.rs`：
  - `CostPolicy`（env 配置两价）> 内置 Claude 价目 `CLAUDE_PRICES` > 引擎自带 > 0 记零；
    未知模型永不猜价（cost 0 + measured=false）。本地引擎默认 0 费未计量。
  - `cost_for(policy, model, in, out) -> (f64, bool)`：纯函数，无状态。
- `nt_reply_tag.rs`：`TurnUsage { input_tokens, output_tokens, cost_usd, cost_micros, measured }`
  —— 单轮快照，随 `EngineTurn.usage` 流动，展示用。

### 1.2 用量账本 UsageLedger（JSON 文件）

- `UsageLedger { version, since, days: BTreeMap<"YYYY-MM-DD", BTreeMap<"provider|model", DayUsage>>, names }`
- `DayUsage { input, cached, written, output, requests }`；`cached ≤ input` 钳制；全零不记；
  按本地日历天切；坏文件 Err 不回默认（静默重置等于銷账）。
- 落点：`apps/neobot-desktop/src/commands.rs:408` `usage_file()` → `<data_dir>/usage.json`；
  `record_send_usage()`（commands.rs:459 区间）best-effort 写入，失败 eprintln 不拦发送；
  `neobot_usage_summary(days)`（命令薄壳 + `summarize_usage` 纯函数，days 钳 3650）。
- 键是 `provider|model` —— provider 名小写归并，可能落 `unknown`；
  **没有 key_env / key 粒度**，同 provider 多 key 全部混在一起。

### 1.3 账本 Ledger（SQLite，append-only）

`nt_store/mod.rs:287` `ledger` 表：
```
id TEXT PK, at TEXT, engine TEXT, model TEXT, actor TEXT DEFAULT 'bot',
purpose TEXT DEFAULT 'agent-turn', in_tokens, out_tokens, cost_usd REAL,
measured INTEGER DEFAULT 0, status TEXT DEFAULT 'ok', latency_ms INTEGER DEFAULT 0, error TEXT
```
- `LedgerEntry` 同列；`LedgerSum = (engine, model, in, out, cost)`、
  `LedgerActorSum = (engine, model, actor, in, out, cost)` 两个聚合口径；
  `record_ledger`（nt_store_ledger.rs:68）**measured=false 时强制 cost=0**；
  写入点 neobot agent 轮（nt_agent.rs:774）。
- 有 engine/model/actor/purpose/status 维度；**没有 provider key、没有 quota 关联列**。

### 1.4 路由组（2026-10-07 已落）

- `route_groups { name PK, members JSON, mode order|rotate|usage, enabled, created_at }`（mod.rs:311）；
- `nt_routing.rs`：`RoutingEngine` 按模式排成员顺序 failover；
  `use_counts`（成功次数）仅进程内、用于 Usage 模式排序，**不计量、不按 key**；
  成员经 `providers` 表的 `key_env` 拿 key，key 值永不落库。

### 1.5 缺口清单（缺哪一档）

| 缺口 | 现状 | Magpie 对齐点 |
|---|---|---|
| 额度窗口 | 无 `quota_windows` 概念 | per-provider 5h/日/周窗口 + 配额上限 |
| 重置/刷新 | 无重置时间、无刷新提醒 | reset 时间、临期提醒 |
| 按 key 聚合 | UsageLedger 只到 `provider\|model`；ledger 只到 engine/model | per-key 用量 |
| 按会话聚合 | UsageLedger 按 `provider\|model`×天；ledger 有 actor(目的侧)，**无会话/conversation id** | 按会话用量 |
| OTLP | 无 | 用量/额度导出到 OTLP |
| 告警 | 无额度告警；仅 `nt_error` 把 "quota"/429 归为 RateLimit | 额度耗尽告警 + 提醒 |

**最值钱的那一档**：`provider|model|day` 之上再加 `key_env|session` 两个维度、
以及「当前窗口内已用/剩余/重置于」三元组 —— 现 state 里没有任何表持有「额度」实体。

---

## 2. 对照 Magpie：该加 / 不该加

### 该加（本机单机口径）

1. **quota_windows 表**：per-provider / per-key_env 的窗口（5h token 窗口、日窗口、月额度），
   记 `used_tokens`、`used_cost`、`reset_at`、`limit_tokens`/`limit_cost` 软上限。
2. **按 key 聚合**：UsageLedger 的键从 `provider|model` 扩成 `provider|model|key_hint`
   （key_hint = key_env 名 + key 后 4 位 hash 指纹，**不存 key 值**），
   或在 ledger 表加 `key_env` 列（向后兼容加列）。
3. **重置提醒**：窗口临期（reset_at - now < 阈值）时 CLI/桌面角标提示「刷新在 HH:MM」；
   不做推送，展示即可。
4. **OTLP 导出（可选开关）**：把 `ledger` 聚合 + `quota_windows` 快照导出成
   Gen/Exp 指标 JSON，**默认关闭**、运维显式 env 开启 —— 与 CostPolicy 的 env-override 同一纪律。
5. **用量分桶扩 session**：ledger 加 `session_id` 可空列，UsageLedger 的键可选带 session。

### 不该加（单机本地优先，刻意不做）

1. **SaaS 报表/多租户面板**：neobot 是单用户本地 bot，无账户体系 ⇒ 不做。
2. **在线配额申请/充值/支付**：不做金融面。
3. **服务端对齐远端额度 API 的自动同步**：先记本机可观测事实，
   远端「我的订阅剩余」若要做只做只读探针，不做写回。
4. **默认遥测上报**：OTLP 必须 opt-in，暗中出网 = 违反 Dark Forest/本地优先。
5. **按 key 计费的强约束**：本地 Ollama/echo 引擎永远 0 费，额度对它们不适用。

口径：**单机可观测、可提醒、可导出；不碰在线、不碰多租户、不碰强制。**

---

## 3. 表结构草案

### 3.1 `quota_windows`（新表，SQLite，NeobotStore 同库同迁移）

```sql
CREATE TABLE IF NOT EXISTS quota_windows(
  id TEXT PRIMARY KEY,               -- <provider>|<key_env>|<window>
  provider TEXT NOT NULL,            -- providers.name
  key_env TEXT NOT NULL DEFAULT '',  -- key 的环境变量名（不存值）
  window TEXT NOT NULL,              -- '5h' | 'day' | 'month'
  window_start TEXT NOT NULL,        -- ISO8601，窗口起点（本地对齐的 UTC）
  reset_at TEXT NOT NULL,            -- 窗口结束 = 下次重置时刻
  limit_tokens INTEGER,              -- 软上限（NULL = 不设限）
  limit_cost_usd REAL,               -- 软上限（美元；NULL = 不设限）
  used_tokens INTEGER NOT NULL DEFAULT 0,
  used_cost_usd REAL NOT NULL DEFAULT 0.0,
  alerted INTEGER NOT NULL DEFAULT 0,-- 本窗口是否已提醒过（避免每轮刷）
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL);
```

- `window` 枚举：`5h`（provider 订阅常见 5h 窗口）、`day`、`month`；
  一个 provider+一个 key_env 可挂 1~3 行（同时跟踪多窗口）。
- `used_*` **只增**（append-only 语义，重置时开新行或清零并在 `updated_at` 记账）。
- 上限 `NULL` = 无限额（只记用量，不拦截）。拦截是否强制是另一层（§5 协同）。

### 3.2 配平不变量（写侧必须守）

1. **同源**：`quota_windows.used_tokens` 的增量**只能**在 `record_ledger` 同一事务里累加
   （或事件外发：ledger 插一行 ⇒ 对应 window 行 used_* += 该行）。
   禁止「ledger 记了但额度不记」与「额度凭空涨」两条岔路。
2. **窗口闭合**：`window_start <= at < reset_at`；轮询/写入时先判断 `now >= reset_at` →
   开新窗口（旧窗口行保留为历史，`window_start` 作为主键一部分或单独一行，由实现选）。
3. **单调**：`used_tokens >= 0`、reset 后不回退（新窗口从 0 起）；
   `used_cost_usd` 仅当 `measured=true` 才累加（未计量强制 0，同 ledger 纪律）。
4. **钳制**：`used_tokens` 不超过 `limit_tokens` 才报「超额」—— 软上限可超（告警而非拒绝），
   但展示层 `remaining = max(0, limit - used)`。
5. **键一致**：`provider + key_env` 必须能在 `providers` 表找到同名行（FK 软校验：不报错，
   但 `neobot quota doctor` 报 orphan）。

### 3.3 与 UsageLedger（JSON）的关系

- SQLite `ledger` 是审计真源（append-only）；`usage.json` 是展示聚合。
  `quota_windows` 挂在 SQLite 同库 —— 同源同事务配平才成立。
- `usage.json` 可增列：`key_hint`（key 后 4 位），展示层不放 key 值；
  额度告警**不**依赖 usage.json，只读 SQLite。

---

## 4. CLI 草案

### 4.1 `neobot usage`（展示，读 usage.json + ledger）

```
neobot usage                       # 默认：今日 + 7 天 + 本月三行汇总（tokens/cost/requests）
neobot usage --days 30             # 近 30 天按 provider|model 表
neobot usage --by provider         # 按 provider 归并
neobot usage --by key              # 按 key_env 归并（需 §3.2 的 key_hint 落列）
neobot usage --by session <id>     # 按会话归并（ledger 加 session_id 列后可用）
neobot usage --json                # 机器可读输出（给桌面/OTLP 导出复用）
```

### 4.2 `neobot quota`（额度：读 quota_windows）

```
neobot quota                       # 列出所有窗口：provider/key/window/已用/剩余/reset 倒计时
neobot quota set <provider> <window> --limit-tokens N --limit-cost X
neobot quota reset <provider> [<key_env>]   # 手动开新窗口（重置提醒对齐用）
neobot quota doctor                # 配平检查：ledger 总量 vs 各窗口 used 之和、orphan key_env
neobot quota export-otlp --out x.json       # 一次性导出（或 --loop 定时）
```

- `neobot quota` 默认**只读展示**；`set/reset` 才写。
- 刷新提醒：`neobot quota` 输出里对将在 1h 内 reset 的窗口标 `⟳ soon`；
  桌面角标接同一查询。不做系统级推送。

---

## 5. 与 nt_routing（路由组）协同

### 5.1 per-member 计量

- 路由组成员按 provider 名解析（`build_engine_by_name`）；ledger 的 `engine` 列当前记
  `engine_id`（如 http/route），**不记成员名** ⇒ 成员级用量不可分。
- 方案：ledger 增 `member`/`provider` 列（可空，向后兼容）；`RoutingEngine::run_turn*`
  在成功成员处把成员名传回（或 `EngineTurn` 加 `provider: Option<String>`）。
  UsageLedger（JSON）的 `provider|model` 键天然能按成员聚合——只需成员名落库。

### 5.2 per-member quota 计入

- 成员各自的 `providers.key_env` 命中各自的 `quota_windows` 行 ⇒
  **同一请求计入「该成员自己的窗口」**，与组无关。配平不变量 §3.2 在该行累加。

### 5.3 per-member quota 驱动切换（消费方 = RoutingEngine）

- `RoutingEngine::attempt_order` 在现有 mode 排序之上叠加一层过滤：
  某成员的相关窗口 `used >= limit`（硬顶，仅当用户配置过）⇒ 本轮把该成员**移到末位**
  （不硬删，failover 最后手段仍可用，避免「全组耗尽时零可用」）。
- `RouteMode::Usage` 的比较键可降级为「剩余配额多者优先」——窗口剩余 > use_counts 更贴近
  Magpie 的用量均衡，但**默认保持 use_counts**，新增 `RouteMode::Quota` 需拍板（见最后）。
- 失败分类不变：`RateLimit/Transport` 才 failover；额度耗尽由**本地过滤**提前规避，
  不靠远端 429 才换 —— 这是与现有 `classify_engine_failure` 的分工：本地软规划 + 远端硬失败。

### 5.4 降级路径

- 无 quota_windows 行 / limit 为 NULL ⇒ 成员一视同仁，行为与今天完全等价（棘轮：
  新表空 = 旧行为）。

---

需主人拍板的点：RouteMode 是否新增 `Quota`（剩余额多者优先），还是只在 order/rotate/usage 上叠加「超额成员末位」过滤；以及 ledger 是否新增 `session_id`/`key_env` 列（向后兼容加列 vs 只靠 usage.json 展示侧补）。

## 拍板（2026-10-08，按长期演化最优解裁决）

- **`RouteMode` 新增 `Quota`**（最少剩余额度优先，与 order/rotate/usage 并列）。
- **ledger 加 `session_id` 与 `key_env` 列**（出表口径：按会话/按 key 聚合；nullable 存量回填空）。
- 协议翻译网关/OTLP 导出/移动端不列入本轮，记入 TODO。
