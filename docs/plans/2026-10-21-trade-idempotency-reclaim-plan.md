# 贸易面幂等「悬空回收 + 所有权令牌」施工单（裁决 T7 选 B）· 2026-10-21

> 目标：把 D4 的残余缺口从「**键永久 409**」变成「**阈值后可重试**」，且**不引入重复建单**。
> ⛔ **本文不含已落码**（本机并发编译极慢 ⇒ 未验证的 lib 改动会拖垮所有窗的构建 ⇒ 按 T8 纪律改为出单）。
> 落点：`neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_idempotency.rs` ＋
> `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs`（中间件）⇒ **两个文件**。
> 依据：裁决 `docs/architecture/misc/governance/ADJUDICATION-2026-10-21.md` §2 T7 ＋
> 取证事实（`reserve` 是 `INSERT OR IGNORE` ＋ UNIQUE 的**原子占位** ⇒ **不会**重放再建一单；
> 残余缺陷＝占位行 autocommit 落盘 ⇒ 崩溃后成**悬空 `PENDING`** ⇒ 该键**永久 409**）。

---

## 0. 现状事实（取证摘要，实施前请复核这几行）

| 事实 | 位置 |
|---|---|
| `reserve` = 单条 `INSERT OR IGNORE`（autocommit ⇒ 占位行**提交即持久**） | `nt_trade_idempotency.rs:199-206` |
| `complete` = 单条 `UPDATE`（`WHERE key=? AND request_hash=?` ⇒ **无所有权概念**） | `:274-281` |
| `release` = 单条 `DELETE … AND state='PENDING'`（⇒ 无所有权 ⇒ 可删别人的占位） | `:297-301` |
| `state` 列的 SQL 里全是**字面量** `'PENDING'`/`'COMPLETED'`，常量只在 `:240` 用过一次 | `:127/:203/:240/:277/:298` |
| 回收抓手**已就位**：`created_at`（`:126`）＋ 索引 `idx_trade_idem_created`（`:129`） | 同上 |
| 中间件形态：`reserve` → `Proceed` 放行 → 成功 `complete` / 失败 `release` | `nt_io_web/server.rs:498`/`:581`/`:600` |
| 幂等库路径：`NEOTRIX_TRADE_IDEMPOTENCY_DB` > `<NEOTRIX_TRADE_DB>.idem` > 内存 | `server.rs` 的 `idempotency_db_path` |

⇒ ⇒ **真缺陷**：崩溃（或 `complete` 失败）留下 `PENDING` ⇒ 该键**永久 409**（`release` 只在业务写失败时调用 ⇒ 崩溃路径不自愈）。

---

## 1. 改动一：加**所有权令牌**（防 ABA）

### 1.1 表结构

```sql
ALTER TABLE trade_idempotency_keys ADD COLUMN owner TEXT NOT NULL DEFAULT '';
```
⇒ ⚠️ SQLite **不能 `ADD COLUMN` 带 UNIQUE/非常量默认值** ⇒ 用「可空/带默认的普通列」⇒
⇒ **旧库兼容**：`DEFAULT ''` ⇒ 旧行 owner 为空 ⇒ 只影响回收时的匹配（见 §1.3）。
⇒ **建表语句**（`IDEMPOTENCY_DDL`）同步加 `owner TEXT NOT NULL DEFAULT ''`。
⇒ ⚠️ **既有库的迁移**：本模块的 `open()` 只 `CREATE TABLE IF NOT EXISTS` ⇒ **不会**给既有表加列
⇒ ⇒ 必须补一段**列存在性探测**（`PRAGMA table_info(trade_idempotency_keys)` ⇒ 无 `owner` 列则 `ALTER TABLE … ADD COLUMN`）
⇒ ⛔ 探测写法参考仓内先例：`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_schema.rs:90-116`（`pragma_table_info` 用法）。

### 1.2 令牌生成

```rust
/// 占位所有权令牌（每次占位一个新值 ⇒ 旧的持有者无法完成/释放新持有者的行）。
fn new_owner_token() -> String { /* 随机 hex 即可；建议 uuid v4（仓内已在用 uuid ⇒ 直接用） */ }
```
⇒ ⚠️ **必须能区分两次占位** ⇒ 不可用时间戳（可能同秒）⇒ 用 uuid v4。

### 1.3 三个 API 的所有权语义

| API | 新语义 |
|---|---|
| `reserve(key, hash)` | 成功占位 ⇒ **返回 owner 令牌**（⇒ 返回类型要变 ⇒ **只影响本模块与中间件** ⇒ 调用点仅 2 处 ⇒ 可安全改） |
| `complete(key, hash, owner, status, ct, body)` | `WHERE key=? AND request_hash=? AND owner=?` ⇒ ⇒ **旧持有者晚到的 complete 覆盖不了新持有者**（ABA 根除） |
| `release(key, owner)` | `WHERE key=? AND state='PENDING' AND owner=?` ⇒ ⇒ 只释放**自己**的占位 |
| `release(key)`（旧签名） | 保留为**兼容包装**（`owner` 传空 ⇒ 语义＝旧行为）⇒ ⇒ ⛔ 但**生产路径必须改用带 owner 的版本**（否则门等于没修）⇒ ⇒ 兼容包装只给测试用 ⇒ ⇒ ⚠️ 更好的做法：**不留**旧签名 ⇒ 全部调用点同步改（调用点很少） |

---

## 2. 改动二：**过期回收**（悬空键可重试）

### 2.1 回收判据

`reserve` 命中一个**同哈希**的 `PENDING` 行时：
1. 读出该行的 `created_at`；
2. 若 `now - created_at >= stale_secs` ⇒ ⇒ **原子夺取**：
   ```sql
   UPDATE trade_idempotency_keys
      SET owner = ?3, created_at = ?4
    WHERE key = ?1 AND request_hash = ?2
      AND state = 'PENDING' AND created_at <= ?5   -- ?5 = now - stale_secs
   ```
   ⇒ 命中 1 行 ⇒ ⇒ **我们占住了**（owner 已换成新令牌）⇒ 返回 `Proceed`（带新 owner）；
   ⇒ 命中 0 行 ⇒ ⇒ **别人刚抢到** ⇒ 重新读一次 ⇒ 返回 `InFlight`（⇒ **绝不**两个请求同时 Proceed）。
3. 若未过期 ⇒ 返回 `InFlight`（⇒ 附「已占位多久」供诊断）。

### 2.2 阈值来源

- 环境变量 `NEOTRIX_IDEMPOTENCY_STALE_SECS`（默认 **300** 秒 = 5 分钟）；
- ⛔ **不设 0**（0 ⇒ 立刻回收 ⇒ 正在跑的请求会被抢 ⇒ 重复写）⇒ ⇒ 解析时 `<= 0` ⇒ 回落默认值 ＋ 记 warn。
- 阈值语义要在**文件头**写清：「超过该时长仍未完成的占位视为**疑似崩溃** ⇒ 允许重试」。

### 2.3 回收不引入重复写的论证（**必须写进单测**）

- 场景：请求 A 占位（owner_A）⇒ 业务写在跑（>5 分钟）⇒ 请求 B 到来并回收（owner_B）⇒ A 完成 ⇒ A 的 `complete(owner_A)` **匹配不上**（owner 已是 owner_B）⇒ ⇒ **A 不会写坏 B 的记录**；
- ⇒ 但 ⛔ **业务写本身**可能已经发生（A 的写已落库）⇒ ⇒ B 回收后重试 ⇒ **可能重复建单**！
  ⇒ ⇒ **这是本方案无法消除的残余风险**（与「崩溃窗口」同源，只是把窗口从「永久」缩到「阈值」）⇒
  ⇒ ⇒ **必须在文件头与门账里如实写明**：本方案把「永久不可重试」改成「阈值后可重试」，**代价**是
  「阈值后的重试**可能**与原请求的已完成业务写重复」⇒ ⇒ ⇒ **阈值应取业务写耗时的上界 × 2~3**（⇒ 需要一个真实值！）。

⇒ ⇒ ⚠️ **实施前必须先量**：本仓「一次贸易写」的**典型/最坏耗时**（⇒ 可用 `nt_trade_store` 的写路径计时，或门账里的既有性能数）
⇒ ⇒ 阈值默认值由那个数字决定 ⇒ ⇒ **不要拍脑袋定 300**。

---

## 3. 改动三：中间件接线（`nt_io_web/server.rs`）

| 现状 | 改后 |
|---|---|
| `match state.trade_idempotency.reserve(&key, &hash)` | 同上，但**解构 owner**（`Proceed { owner }`） |
| 成功 ⇒ `.complete(&key, &hash, status, &content_type, &text)` | `.complete(&key, &hash, &owner, status, &content_type, &text)` |
| 失败 ⇒ `.release(&key)` | `.release(&key, &owner)` |
| `InFlight` ⇒ 409 `idempotency_in_flight` | 保持 409，但**响应体加 `retry_after_secs`**（⇒ 客户端知道多久可再试） |
| 存储故障 ⇒ 503 fail-closed | 保持 |

---

## 4. 判据（**四条，各带变异证据**）

| # | 判据 | 变异证据（去掉守卫必须见红） |
|---|---|---|
| 1 | 崩溃后重放**不重复建单**（已有测可复用） | — |
| 2 | **悬空键阈值后可重试成功**（新增） | 去掉回收分支 ⇒ 见红 |
| 3 | **旧持有者晚到的 `complete` 不覆盖新持有者**（新增，ABA） | 去掉 `owner` 条件 ⇒ 见红 |
| 4 | **回收不得让两请求同时 `Proceed`**（并发测：N 线程抢同一悬空键 ⇒ 恰好 1 个 Proceed） | 去掉「命中 1 行才 Proceed」的判据 ⇒ 见红 |

⇒ 门账：`cargo test -p neotrix --lib nt_trade_idempotency`（**全部 21+ 测绿**）＋
`cargo test -p neotrix --lib nt_io_web`（中间件侧）＋ `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib`（rc=0）。

---

## 5. 实施顺序（**建议按此，每步可独立验证**）

1. **量出业务写耗时上界**（决定阈值）⇒ 写进文件头（⛔ 不拍脑袋）。
2. 加 `owner` 列 ＋ `PRAGMA table_info` 探测（**只加列，不改行为**）⇒ 跑既有 21 测 ⇒ 应全绿（回归基线）。
3. `reserve` 返回 owner ＋ `complete`/`release` 带 owner 条件 ⇒ 改中间件 2 处 ⇒ 跑既有测 ⇒ 应全绿
   （⛔ 此时**尚未**实现回收 ⇒ 行为等价 ⇒ ⇒ 这一步是**纯重构**，风险最低 ⇒ 先做它）。
4. 实现**过期回收**（原子夺取 ＋ 阈值 env）⇒ 新增判据 2/4。
5. 新增判据 3（ABA）⇒ 确认 `owner` 条件不可省。
6. 文档/门账：把「已知限制」从「悬空永久 409」改写为「阈值后可重试 ＋ 残余重复风险（阈值 × 业务写耗时）」。

---

## 6. 风险与回滚

| 风险 | 缓解 | 回滚 |
|---|---|---|
| 阈值过短 ⇒ 正在跑的请求被抢 ⇒ 重复建单 | 阈值取「业务写耗时上界 × 2~3」＋ 判据 4 | 把阈值 env 调大（**运行时可调** ⇒ 无需回滚代码） |
| `ALTER TABLE` 在既有库失败（列已存在/库被锁） | 探测后再改（幂等）＋ 失败时**降级为「无 owner」模式**（记 warn，不阻断） | 同上 |
| 改动触及中间件 ⇒ 影响全部贸易 POST | 步骤 3 是**纯重构**（行为等价）⇒ 先合它，回收单独一步 | 回滚步骤 4 即可（步骤 3 可留） |
| 跨库（`.idem` 兄弟文件）下占位与业务写不在同事务 ⇒ 回收窗口必然存在 | 如实写进文件头（不假装已消除） | — |

⇒ ⇒ **与裁决的关系**：T7 选的 B **不消除**「业务写成功、幂等记录未落」的窗口 ⇒
它把「**永久**不可重试」改成「**阈值后**可重试」⇒ ⇒ 想要**真正**消除，仍需 A（store 层同事务）⇒
⇒ A 的成本（42 个 POST 逐端点改造 ＋ PG 侧重做 ＋ WAL/busy_timeout）已记在裁决书 §3 ⇒ **列为第二阶段**。
