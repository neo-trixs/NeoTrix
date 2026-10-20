# 贸易面 P0 落库面施工单 · D1 金额整数化 / D2 汇率快照 / D4 幂等同事务

> **件型**：**施工单**（可直接照着做），**不是**实现报告、**不是**验收报告。
> **产出窗**：本窗（纯逻辑面已落地：`nt_trade_money.rs` / `nt_trade_fx.rs` / `nt_trade_idempotency.rs`）。
> **施工窗**：下一窗（拿到 `nt_trade_store.rs` 文件所有权后）。
> **日期**：2026-10-20。
> **⛔ 本窗未改任何 `.rs`、未跑任何 cargo、未 `git add`/`commit`**（共享工作树 + 本机内存吃紧，见 §8 R2）。

---

## 0. 一页速查（下一窗从这里动手）

### 0.1 禁区（文件归属）

| 文件 | 状态（2026-10-20 实测 `git status --porcelain`） | 处置 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs` | `M`（他窗 WIP：+248 行，D3 收货单事务） | ⛔ 下一窗动手**前**必须已 clean（见 §2 P1） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_pipeline.rs` | `M`（他窗 WIP：+63 行） | ⛔ 同上 |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_money.rs` | `M`（本窗产出） | ✅ 可改（但**本单不需要改**） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_fx.rs` | `M`（本窗产出） | ✅ 可改（但**本单不需要改**） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_idempotency.rs` | 未列（已提交） | ✅ 可改（D4 主战场） |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/api.rs` | 未列（已提交） | ✅ 可改（契约面） |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs` | `M`（他窗 WIP） | ⚠️ 改动前先 `git diff` 确认无他人 WIP |

> 归属纪律（AGENTS.md「文件归属约定」）：开工前先声明要动的文件列表；⛔ 不碰不在自己列表里、且近 10 分钟内有改动的 `.rs`（判据 `find <file> -mmin -10`）。

### 0.2 三项的最小可交付形态（MVD）

| 项 | MVD（一句话） | 主要落点（file:line） |
|---|---|---|
| **迁移机制**（前置） | 逐版本记账 + 列存在性守卫 ⇒ V11 的 `ALTER TABLE` 可重跑、崩溃可恢复 | `nt_trade_store.rs:321-357`（`migrate`）、`:278-292`（`trade_migration_ddl`）、`:102`（`TRADE_SCHEMA_VERSION`）、`:64-68`（版本表 DDL） |
| **D1 金额整数化** | 8 表 × 9 个 `*_minor INTEGER` 列 + 9 个写点双写 + 1 条对账查询；**结构体与 HTTP 契约零改动** | 写点：`nt_trade_store.rs` 的 `:383/:519/:749/:860/:1007/:1286/:1717/:1830` |
| **D2 汇率快照** | 3 表 × 5 个快照列（+PO 的 `source_quote_id`）；报价快照**复制**进 PO（不重算汇率）；付款**引用** PO 快照 | 写点：`nt_trade_store.rs:1830`（报价）、`:1007`（PO）、`:749`（付款） |
| **D4 幂等** | **in-flight（处理中）状态机**：`PENDING` 占位 ⇒ 并发/重放不再双写；同事务化（方案 A）留 P1 | `nt_trade_idempotency.rs:104-112`（DDL）、`:168-209`（`check`）、`:216-245`（`remember`）；`server.rs:463-589`（中间件） |

### 0.3 施工顺序（严格按序）

1. **§3 迁移机制**（不改行为，只改记账粒度）⇒ 先单独提交，绿了再动 D1/D2。
2. **§4 D1**（8 表 9 列 + 双写 + 对账）。
3. **§5 D2**（3 表 5 列 + 快照复制/引用）。
4. **§6 D4**（幂等状态机；不动 `nt_trade_store.rs`）。
5. **§7 验收总表**逐条跑。

> ⛔ **D4 的方案 A（真同事务）必须等 D1/D2 落地后**（同一文件、同一次 rebase），否则要改两遍 `nt_trade_store.rs`。

---

## 1. 证据基线与勘误

### 1.1 取证口径（⛔ 否定断言一律无截断枚举 + 计数 + 复跑命令）

本单所有「不存在 / 零调用点」类断言的复跑命令：

```sh
cd /Users/neo/Downloads/neotrix
rg -n "<PATTERN>" --type rust -g '!target' .          # 枚举（禁 | head 截断后下结论）
rg -c "<PATTERN>" --type rust -g '!target' .          # 计数
rg -n "<PATTERN>" --type rust -g '!target' . >/dev/null; echo "rc=$?"   # 零命中 ⇒ rc=1（rc=2 是 rg 自身错误）
```

> 本机 `rg -E` 静默返回 0（AGENTS.md 已记）⇒ **一律用 `rg -n`**，且**不得用 `2>/dev/null` 吞 stderr**。

### 1.2 勘误 3 条（本单与任务描述不一致处，以实测为准）

| # | 任务描述里的说法 | 实测 | 证据 |
|---|---|---|---|
| E1 | 「`orders` 的 212–215 行是**数量**不是金额」 | **行号指错了表**：212–215 属 `trade_inventory`（V7 库存水位，数量）；`trade_orders.total_amount` 在 **228** 行 | `nt_trade_store.rs:207-218`（inventory DDL）、`:223-233`（orders DDL，`total_amount REAL` 在 **228**） |
| E2 | 「金额落库点已实测」 | 共 **9 个金额列 / 8 张表**（`deals` 占 2 列），与描述一致；但描述未含 `trade_orders` 的写路径特殊（入参是 JSON，不是结构体） | `nt_trade_store.rs:1274-1283`（`upsert_order_json`，`total_amount` 从 `serde_json::Value` 取，`:1279`） |
| E3 | 「现幂等表在独立连接」 | 准确，且**比描述更严重**：幂等库与贸易库是**两个不同文件**（`<trade.db>.idem`），⇒ **跨库事务在 SQLite 里根本不可用**（WAL 下更不可用） | `server.rs:319-330`（`idempotency_db_path` 派生 `.idem` 兄弟文件）、`nt_trade_idempotency.rs:99-101`（自带 `Arc<Mutex<Connection>>`） |

### 1.3 现状快照（施工窗开工时**必须复跑**一次，数字可能已被贸易窗改动）

```sh
rg -n "REAL" neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs
rg -n "SELECT " neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs
rg -n "TRADE_SCHEMA_VERSION|fn migrate|trade_migration_ddl" neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs
rg -n "upsert_supplier_quote" --type rust -g '!target' .   # 期望：只有定义 1 处（零调用点）
```

---

## 2. 前置条件（**开工前必须全部满足**，否则不要动代码）

| # | 条件 | 判据（可复跑） | 不满足的后果 |
|---|---|---|---|
| **P1** | `nt_trade_store.rs` 与 `nt_trade_pipeline.rs` **已被贸易窗提交且工作树 clean** | `git status --porcelain -- neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_pipeline.rs` ⇒ **输出为空** | 本窗与贸易窗同时改一个文件 ⇒ 提交互相卷走（AGENTS「提交夹带他人 WIP」已实测 3 次） |
| **P2** | 贸易窗的 D3（收货单事务）**已跑绿** | `cargo test -p neotrix --lib nt_act_trade` 全绿 | 在未绿的基线上叠 D1/D2 ⇒ 红了分不清是谁的锅 |
| **P3** | SQLite 连接已设 `busy_timeout`（建议同时 `journal_mode=WAL`） | `rg -n "pragma|journal_mode|busy_timeout" neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs` ⇒ **当前 0 命中**（实测） | ① 并发写 ⇒ `database is locked`；② D4 的 `reserve` 冲突重试无退避基础；③ 同事务方案 A 的 `BEGIN IMMEDIATE` 会与其它连接互撞 |
| **P4** | 构建窗口空闲 | `ps aux | rg -c "cargo\|rustc"` ⇒ 本窗开工时实测有 bench 在飞 | ⛔ AGENTS 并行纪律：同一工作区只留 1 个 watcher；⛔ 禁多窗口同时跑 `--all-targets`/`--test` 全量构建 |
| **P5** | 贸易面**鉴权 fail-closed** 已生效（`/v1/trade/*` 无 token ⇒ 503） | `server.rs:349-350` 注释 + `auth_middleware` | 落库面改动要在**鉴权后**的面上验收，否则测的是「未鉴权裸面」 |
| **P6** | 幂等库路径已确认（生产必须落盘） | `server.rs:1037-1056`：`NEOTRIX_TRADE_IDEMPOTENCY_DB` > `NEOTRIX_TRADE_DB + ".idem"` > **内存库（跨重启失效，仅日志警告）** | 内存幂等库 ⇒ D4 的所有验收都只在单进程内成立 ⇒ 不得据此报「幂等已闭合」 |

---

## 3. 【前置】迁移机制改造：V11 之前必须先把「整段重跑 + 只记一个版本号」改掉

### 3.1 现状（file:line）

- `nt_trade_store.rs:64-68` 版本表 DDL：`schema_migrations(version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL)`。
- `nt_trade_store.rs:102`：`pub const TRADE_SCHEMA_VERSION: i64 = 10;`
- `nt_trade_store.rs:278-292`：`trade_migration_ddl() -> [&'static str; 11]` = `TRADE_SCHEMA_MIGRATIONS` + V1..V10。
- `nt_trade_store.rs:321-357`：`migrate()` 的语义是 **「若 `MAX(version) < TRADE_SCHEMA_VERSION` ⇒ 把 V1..V10 整段重跑一遍（全是 `CREATE TABLE/INDEX IF NOT EXISTS` ⇒ 幂等）⇒ 最后只插一行 `version = 10`」**。
- `nt_trade_store.rs:366-373`：`schema_version_locked()` = `SELECT COALESCE(MAX(version), 0) FROM schema_migrations`。

### 3.2 缺陷（为什么 V11 不能照抄 V1..V10 的写法）

1. **SQLite 没有 `ADD COLUMN IF NOT EXISTS`**（**实测**）：
   ```sh
   sqlite3 :memory: "CREATE TABLE t(a INT); ALTER TABLE t ADD COLUMN b INT; ALTER TABLE t ADD COLUMN b INT;"
   # ⇒ Parse error: duplicate column name: b          (rc=1)
   sqlite3 :memory: "CREATE TABLE t(a INT); ALTER TABLE t ADD COLUMN IF NOT EXISTS b INT;"
   # ⇒ Parse error: near "EXISTS": syntax error       (rc=1)
   ```
   ⇒ **V11 的 `ALTER TABLE` 重复执行必然报 duplicate column**。
2. **崩溃窗口**：`migrate()` 的顺序是「先跑 DDL ⇒ 再记版本」（`:326-354`）。若进程在 DDL 之后、记账之前崩溃 ⇒ 版本号没涨 ⇒ 下次启动**整段重跑** ⇒ 裸 `ALTER` 撞 duplicate column ⇒ **库再也开不起来**。
3. **半应用不可观测**：整段只记一个版本号 ⇒ 「V11 改了 3 张表，第 2 张改到一半」在账本上与「V11 完全没跑」**不可区分** ⇒ 没有任何恢复路径。
4. **PG 侧更早暴露同一个坑**：`neotrix-core/migrations/002_payments_shipments.sql:25-28,39-42` 已经用 `ALTER TABLE ... ADD COLUMN IF NOT EXISTS` ⇒ **那是 PG 专有语法**（SQLite 解析不了）⇒ 该文件**没有**进 `trade_migration_ddl()` ⇒ **SQLite 侧的 `trade_payments`/`trade_shipments` 至今没有 `created_at/updated_at/deleted_at` 三列**（两侧 schema 已存在既有偏差，本单不修，但要知情）。
   ⇒ 反过来，**PG 侧能用 `IF NOT EXISTS`、SQLite 侧不能用** ⇒ 共享的 DDL 数组里**不能**放 `ALTER`（除非 Rust 侧做存在性守卫）。

### 3.3 改法骨架（下一窗照抄）

**(a) 逐版本记账**（`migrate()` 重写为「按版本逐条判定 + 逐条记账」）：

```rust
// nt_trade_store.rs:321 附近，改写骨架（示意，非最终代码）
fn migrate(&self) -> Result<(), String> {
    let conn = self.conn()?;
    conn.execute_batch(TRADE_SCHEMA_MIGRATIONS)?;      // 既有
    for (version, ddl) in Self::migration_steps() {     // [(1,V1),(2,V2),…,(11,V11)]
        if Self::version_applied(&conn, version)? { continue; }
        // 守卫：V11 含 ALTER ⇒ 逐条「列是否已存在」判定（SQLite: PRAGMA table_info）
        if version == 11 && !Self::v11_columns_present(&conn)? {
            for stmt in TRADE_SCHEMA_V11_ALTERS { conn.execute_batch(stmt)?; }
        } else if version != 11 {
            conn.execute_batch(ddl)?;
        }
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![version, now],
        )?;
    }
    Ok(())
}
```

**判定谓词 `version_applied(v)`**（兼容老库单行记账）：

```sql
-- 语义：老库只有一行 (10, ts)，表示「1..10 全已应用」；
-- 新库逐版本记账 ⇒ 行存在即已应用。
-- 取 MAX 与「行存在」的并集：
SELECT COUNT(*) FROM schema_migrations WHERE version = ?1;      -- 行存在
SELECT COALESCE(MAX(version),0) FROM schema_migrations;          -- 老库兼容
```
⇒ **谓词 = `EXISTS(version=v) OR MAX(version) >= v`**。
验证：
- 老库 MAX=10 ⇒ v=1..10 判「已应用」（跳过，且 V1..V10 全是 `IF NOT EXISTS` ⇒ 跳过也安全）⇒ v=11 判「未应用」⇒ 跑 V11。
- 新库逐版本记到 11 ⇒ v=1..11 全「已应用」⇒ v=12 时 MAX=11 < 12 ⇒ 跑 V12。✅
- **崩溃恢复**：V11 的 DDL 与「记 11」之间崩溃 ⇒ 下次 v=11 仍判「未应用」⇒ **重跑** ⇒ 靠 **3.3(b) 的列存在性守卫**使其幂等（否则 duplicate column）。

**(b) 列存在性守卫（让 V11 的 ALTER 幂等）**：

```rust
// SQLite 侧列存在性（PRAGMA table_info 返回 name 列）
fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        if row.get::<_, String>(1)? == column { return Ok(true); }
    }
    Ok(false)
}
```
- SQLite：`PRAGMA table_info(t)`（bundled SQLite 3.46+ 可用；`rusqlite` 0.31 `bundled` ⇒ `neotrix-core/Cargo.toml:237`）。
- PG 侧**不走这条路**（Rust 的 PG 路径目前是桩：`nt_trade_store.rs:2198-2256` 全 `Err`）⇒ PG 侧用 `migrations/004_*.sql` 的 `ADD COLUMN IF NOT EXISTS`（沿用 002 的既有范式）。
- ⛔ 列名/表名是**代码里的常量**（不是用户输入）⇒ 无注入面；⛔ 不要用 `format!` 拼用户输入进 PRAGMA。

**(c) `TRADE_SCHEMA_VERSION` 10 → 11**，并**同步**这 3 处消费点（全仓枚举，实测无遗漏）：

| 消费点 | 位置 | 改法 |
|---|---|---|
| 迁移记账 | `nt_trade_store.rs:352` | 改成逐版本记账（见 3.3(a)） |
| 单测 | `nt_trade_store.rs:2296`、`:2487`、`:2490` | 期望值跟随常量（`TRADE_SCHEMA_VERSION`），**无需改数**；但 `:2481-2493` 的「重开幂等」用例**必须扩**：断连重开 + 中途崩溃模拟 |
| PG e2e | `neotrix-core/tests/nt_trade_pg_e2e.rs:187`、`:196` | 期望值跟随常量，**无需改数** |

**(d) `trade_migration_ddl()` 的数组长度**：⛔ **不要**把 V11 的裸 `ALTER` 塞进 `trade_migration_ddl()`。
理由（实测消费点只有 2 处）：该数组被
- `neotrix-core/tests/nt_trade_pg_e2e.rs:75-80` **整段重跑**（PG 侧），
- `neotrix-core/migrations/README.md:7-8` 声明为「与 `migrate()` 同源」供 **psql 等外部工具**按序应用。
⇒ 一旦含裸 `ALTER`，**重跑即 duplicate column**（PG 也一样：`ALTER TABLE ... ADD COLUMN` 不带 `IF NOT EXISTS` 在 PG 同样报 `column "x" of relation "t" already exists`）。
⇒ **规定**：
- `trade_migration_ddl()` **保持 11 件不变**（对外承诺的「V1..V10 全序列」不动）⇒ 其消费方零改动。
- V11 单独导出：`pub fn trade_migration_v11_ddl() -> [&'static str; N]`（方言中立 ALTER 列表），**仅**供 Rust 侧 `migrate()` 使用（PG 侧不走这条，见下）。
- PG 侧新增 `neotrix-core/migrations/004_amount_minor_fx_snapshot.sql`（`ADD COLUMN IF NOT EXISTS`，幂等可重跑）⇒ **PG 侧的新列由 004 承担，SQLite 侧由 V11 + 列存在性守卫承担，两边职责不重叠**。
- ⛔ **PG e2e 的应用顺序**：`001 → 002 → 003 → 004（PG 专有，`IF NOT EXISTS`）→ trade_migration_ddl()`（V1..V10，幂等 CREATE）**到 V10 止**。
  理由：`004` 已用 `IF NOT EXISTS` 建好列 ⇒ 若随后再跑 V11 的**裸** ALTER ⇒ PG 侧必然报 `column "..." of relation "..." already exists` ⇒ **故 e2e 不跑 V11 的 ALTER 件**。
  ⇒ e2e **新增断言**：`information_schema.columns` 里 8 张表都有 `*_minor` 列、3 张表都有 5 个 `fx_*` 列。

**(e) 三个 PG 对等门（`nt_trade_store.rs` 内）必须一并对齐**：

| 门 | 位置 | 覆盖面 | 本单怎么动 |
|---|---|---|---|
| `schema_pg_parity` | `:2498-2516` | `001_trade_core.sql` ≡ V1+V2+V3 | ⛔ **不改**（V1..V3 不动 ⇒ 逐字相等仍成立） |
| `schema_pg_parity_v3` | `:2522-2535` | `003_purchase_requests.sql` ≡ V4 | ⛔ **不改**（V4 不动） |
| `schema_pg_parity_v2` | `:2660-2695` | `002_payments_shipments.sql` **包含式**断言 | ⛔ 不改；但**新增**一个 v4 门：`004_amount_minor_fx_snapshot.sql` 与 V11 的列名集合**包含式**相等（模仿 v2 的 `normed.contains(...)` 风格） |
| （新）`schema_pg_parity_v4` | 建议放 `:2695` 之后 | 004 文件 ⊇ V11 列名集合 | 见上 |

### 3.4 §3 验收

```sh
# ① 迁移幂等（连开两次不炸、版本号不涨）
cargo test -p neotrix --lib nt_act_trade::nt_trade_store::tests::migration_records_version_and_idempotent
# ② 新增用例（下一窗要写）：
#    - 老库（手工塞 schema_migrations=(10,ts)）升级 ⇒ 新列全在、版本=11
#    - 「DDL 已跑但版本未记账」的模拟库 ⇒ 重开不报 duplicate column（靠列存在性守卫）
#    - 逐版本记账：schema_migrations 里 1..11 各一行
cargo test -p neotrix --lib nt_act_trade
# ③ PG（无 DSN ⇒ skip，不算绿）
TRADE_PG_DSN='postgresql://neo@127.0.0.1:5432/postgres' \
  cargo test -p neotrix --features postgres --test nt_trade_pg_e2e
```

---

## 4. D1 金额整数化落库（REAL 列 → 追加 `*_minor INTEGER`，双写过渡）

### 4.1 列清单与写点（**全部 file:line，2026-10-20 实测**）

| # | 表 | 现有 REAL 列 | DDL 行 | 写路径函数 | INSERT 位置 | 金额入参（f64 来源） | 货币列 |
|---|---|---|---|---|---|---|---|
| 1 | `trade_customers` | `total_revenue` | `:80` | `upsert_customer`（`:376`） | `:383-407` | `profile.total_revenue`（`:401`；类型 `f64`，`nt_trade_crm.rs:259`） | ❌ **无 currency 列** ⚠️ |
| 2 | `trade_deals` | `expected_amount` | `:91` | `upsert_deal`（`:514`） | `:519-541` | `deal.expected_amount`（`:533`；`nt_trade_pipeline.rs:128`） | ✅ `currency`（`:93`，默认 `'USD'`） |
| 3 | `trade_deals` | `actual_amount` | `:92` | 同上 | 同上 | `deal.actual_amount`（`:534`；`Option<f64>`，`nt_trade_pipeline.rs:130`） | 同上 |
| 4 | `trade_payments` | `amount` | `:126` | `record_payment_entry`（`:737`） | `:749-770` | `proof.amount`（`:763`；`finance_compliance.rs:50`） | ✅ `currency`（`:127`，默认 `'USD'`） |
| 5 | `trade_purchase_requests` | `total_amount` | `:142` | `upsert_purchase_request`（`:855`） | `:860-882` | `pr.total_amount`（`:874`；`nt_trade_purchase.rs:150`） | ✅ `currency`（`:143`，默认 `'CNY'`） |
| 6 | `trade_purchase_orders` | `total_amount` | `:160` | `upsert_purchase_order_conn`（`:1003`，**连接级**，被 `:999/:1113/:1135/:1216/:1265` 共用 ⇒ **一个写点覆盖 5 条路径**） | `:1007-1038` | `po.total_amount`（`:1030`；`nt_trade_purchase_order.rs:105`） | ✅ `currency`（`:161`，默认 `'CNY'`） |
| 7 | `trade_purchase_inquiries` | `estimated_amount` | `:177` | `upsert_purchase_inquiry`（`:1712`） | `:1717-1751` | `inv.estimated_amount`（`:1739`；`nt_trade_inquiry.rs:152`） | ✅ `currency`（`:178`，默认 `'CNY'`） |
| 8 | `trade_supplier_quotes` | `total_amount` | `:196` | `upsert_supplier_quote`（`:1826`） | `:1830-1857` | `quote.total_amount`（`:1849`；`nt_trade_inquiry.rs:97`） | ✅ `currency`（`:197`，默认 `'CNY'`） |
| 9 | `trade_orders` | `total_amount` | `:228` | `upsert_order_json`（`:1274`） | `:1286-1310` | `total_amount`（`:1304`，**来源是 `serde_json::Value`**，取自 `:1279`） | ✅ `currency`（`:227`，默认 `'CNY'`） |

**⛔ 不得改的 REAL 列**：`trade_inventory` 的 `current_stock`/`safety_stock`/`reorder_point`/`avg_daily_sales`（`:212-215`）—— **是数量不是金额**（E1 勘误）。全文件 `REAL` 共 **13** 处（`rg -c "REAL" nt_trade_store.rs` = 13）= 金额 **9** + 数量 **4**（212-215）⇒ 差额 0。

**⚠️ 第 1 行特例**：`trade_customers` **没有 currency 列** ⇒ `total_revenue` 的币种语义是「USD」（`nt_trade_crm.rs:514-518` 的分级阈值按 USD 口径）⇒ **约定：`total_revenue_minor` 一律按 **exponent=2** 记（USD 口径）**，并在 V11 DDL 注释里写死这条约定。

### 4.2 换算口径：**f64 → 十进制字符串 → `Money::parse_major`（不走 `f64 * 100`）**

**候选与裁决**：

| 方案 | 做法 | 裁决 |
|---|---|---|
| ❶ `(v * 100.0).round() as i64` | 直接乘 | ⛔ **否决**：`nt_trade_money.rs:17-27` 已实测列出反证（`0.07*100 == 7.000000000000001`、`0.29*100 == 28.999999999999996`、`1.005*100 == 100.49999999999999` ⇒ round 得 100 ≠ half-up 期望 101） |
| ❷ `Money::parse_major(&format!("{v}"), exp)` | f64 → **Rust 最短往返十进制串** → 字符串逐位解析（零 f64） | ✅ **采纳**。理由：① `Display` 对 f64 输出**最短往返**十进制（`0.07_f64` ⇒ `"0.07"`），因而保留的是**人写下的十进制意图**而非二进制近似；② 解析全程 `i64`（`nt_trade_money.rs:198-298`）；③ half-up 口径与 `Money` 单测一致（`:450-466`） |
| ❸ 结构体字段改成 `Money` | 领域模型整数化 | ⛔ **本轮否决**：改 `CustomerProfile`/`Deal`/`PaymentProof`/`PurchaseRequest`/`PurchaseOrder`/`PurchaseInquiry`/`SupplierQuote` 七个结构体 ⇒ `*_json` 整档变 ⇒ **HTTP 响应体全线变**（`purchase_order_to_json` `api.rs:2852-2882`、`payment_to_json` `api.rs:4135-4152`、inquiry JSON `api.rs:3358-3407`）⇒ 属 D1 的**第二阶段**（结构体/契约级），不在 MVD 内 |
| ❹ `Money::parse_major` 直接吃 f64 | 无此 API（`parse_major` 收 `&str`） | — |

**采纳 ❷ 的落地细则**（下一窗照抄）：

```rust
// 建议在 nt_trade_money.rs 增加一个「过渡期适配」小函数（不改既有 API）：
/// f64（过渡期来源）→ 最小单位整数；非有限值 Err。
pub fn minor_from_legacy_f64(value: f64, currency: &MoneyCurrency) -> Result<Option<i64>, String> {
    if !value.is_finite() { return Err("金额非有限值（NaN/inf）".into()); }
    let s = format!("{value}");                    // 最短往返十进制串
    Ok(Some(Money::parse_major(&s, currency.exponent())?.minor))
}
```
- **非有限值**：实测 SQLite 里 `1e999` 会被存成 `Inf`（`REAL NOT NULL` 仍接受），而 `0.0/0.0` 落成 NULL ⇒ 触发 `NOT NULL constraint failed`（实测 rc=1）⇒ **显式 `is_finite()` 守卫能把「静默的 Inf」变成可辨错误**。
- **未知币种**：`MoneyCurrency::from_code(code)` 对未登记代码返回 `Other(code)`（`nt_trade_money.rs:95-106`），`exponent()` 按 2 位（`:126-132`），`try_exponent()` **Err**（`:135-142`）。
  ⇒ **裁决：第一版用宽松口 `exponent()`**（未知币种按 2 位 + `log::warn!`），**不**用 `try_exponent()` 拒写。
  理由：minor 列是**过渡期派生列**（真源仍是 REAL/JSON）⇒ 用它拒写会让**既有合法请求**（币种串乱填）突然 400 ⇒ 属于「未声明的契约收紧」。`try_exponent()` 的严格口留给 D1 第二阶段（结构体整数化时强制）。
- **`actual_amount` 是 `Option<f64>`** ⇒ `None` ⇒ minor 列写 **NULL**（不是 0）⇒ 「未成交」与「成交 0 元」可区分。

### 4.3 写路径改法（8 个写点 / 9 个金额列，逐点指令）

统一形态（以 `:1007` 的 PO 写点为例，其余 8 点同构）：

```sql
INSERT INTO trade_purchase_orders
    (id, purchase_request_id, contract_id, supplier_id, supplier_name,
     status, total_amount, total_amount_minor, currency, created_at, updated_at, note, order_json)
 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
 ON CONFLICT(id) DO UPDATE SET
     ...,
     total_amount=excluded.total_amount,
     total_amount_minor=excluded.total_amount_minor,   -- ← 新增
     ...
```
- 参数量 +1（`:1006` 的 `?1..?12` → `?1..?13`）⇒ ⛔ **注意所有 `?N` 序号都要顺移**（SQLite 的 `?N` 是绝对序号，不是占位符计数）。
- `params![]` 里新增一项：`minor_from_legacy_f64(po.total_amount, &MoneyCurrency::from_code(&po.currency))?`。
- **换算失败的处理**：⛔ **不要**让换算失败吞掉整个写。裁决：换算失败 ⇒ `minor` 写 **NULL** + `log::warn!`（真源 REAL 仍写成功）⇒ **业务写不因派生列失败而失败**（符合「审计失败不改判」的既有律，`server.rs` 的 `audit_or_warn` 语义）。
  ⇒ 但**非有限值**（NaN/inf）是**真源本身坏了** ⇒ 那一档**必须 Err**（否则 Inf 会落进 REAL 列）。⇒ 裁决分两档：
  - `is_finite()` 失败 ⇒ **Err**（真源坏）。
  - 解析失败（未知币种等）⇒ **minor=NULL + warn**（真源好，派生列放弃）。

**逐点清单（下一窗按此顺序改）**：

| 序 | 落点 | 动作 |
|---|---|---|
| 1 | `nt_trade_store.rs:383-407` | `trade_customers`：加 `total_revenue_minor`（`?N` 顺移），值用 **exp=2 固定**（无 currency 列，见 §4.1⚠️） |
| 2 | `:519-541` | `trade_deals`：加 `expected_amount_minor`（必填）+ `actual_amount_minor`（可空） |
| 3 | `:749-770` | `trade_payments`：加 `amount_minor` |
| 4 | `:860-882` | `trade_purchase_requests`：加 `total_amount_minor` |
| 5 | `:1007-1038` | `trade_purchase_orders`：加 `total_amount_minor`（**此点覆盖 5 条业务路径**，改一处即全覆盖） |
| 6 | `:1286-1310` | `trade_orders`：加 `total_amount_minor`（值从 `:1279` 的 `total_amount: f64` 换算；`currency` 从 `:1278`） |
| 7 | `:1717-1751` | `trade_purchase_inquiries`：加 `estimated_amount_minor` |
| 8 | `:1830-1857` | `trade_supplier_quotes`：加 `total_amount_minor` |

> ⇒ **8 个写点覆盖 9 个金额列**（`trade_deals` 的 2 列在同一个写点内一起加）。**不要**按「9 列 ⇒ 9 写点」去改 `*_json` 整档（那是 §4.2 方案❸，本轮否决）。

> ⚠️ `:1286-1310` 的 `upsert_order_json` 入参是 `serde_json::Value` ⇒ 换算要用 `:1279` 取出的 `f64` + `:1278` 取出的 `currency` 串 ⇒ **不要**用 `serde_json::Number` 的原始文本（`as_f64` 已经过一次二进制转换）。

### 4.4 读路径

**实测事实（决定读路径怎么做）**：`nt_trade_store.rs` 的全部 `SELECT`（`:368/:415/:434/:496/:550/:643/:669/:778/:800/:889/:917/:1051/:1079/:1318/:1338/:1363/:1544/:1599/:1625/:1759/:1787/:2093/:2121/:2123`）**没有一条读 `*_amount` / `total_revenue` 这 9 个 REAL 列** ⇒
- 读路径的真源是 `*_json` 整档（`f64` 结构体）；
- 金额 REAL 列在 SQLite 侧是**只写不读**的索引列（只给外部 SQL / PG 侧用）。

⇒ **裁决**：
1. **本轮读路径不动**（`REAL` 与 `*_json` 都不改语义 ⇒ HTTP 契约零变化）。
2. **新增一个只读查询面**（既是读路径也是对账工具）：
   ```rust
   /// 逐表扫描 9 个金额列，返回「REAL 换算值 vs minor」的差异行。
   pub fn list_amount_mismatches(&mut self) -> Result<Vec<AmountMismatch>, String>;
   ```
   ⇒ 实现在 `nt_trade_store.rs` 里用**一条 UNION ALL 的 SQL**（见 §4.5），返回 `(table, id, real_value, minor_value, diff)`。
3. **「REAL 保留只读一版」**的落地口径：
   - V11（本次）⇒ **双写**（REAL 与 minor 都写）。
   - **V12（下一版）⇒ 停写 REAL**（写路径只写 minor + `*_json`）。
   - 停写的前置条件：① 所有读路径已不依赖 REAL（当前已成立）；② PG 侧外部 SQL 不用 REAL 查金额（**需向运维确认**，写进 `migrations/README.md`）。
   - ⛔ 本轮**不做**停写（会让 PG 侧立刻丢数据），只在 README 记下这条演进线。

### 4.5 对账 SQL（差异 > 1 ⇒ 停）

```sql
-- 单表模板（8 表各来一次；把 <tbl>/<col> 换掉）
SELECT '<tbl>' AS tbl, id AS row_id,
       CAST(ROUND(<col> * 100) AS INTEGER) AS real_as_minor,
       <col>_minor AS minor_value,
       CAST(ROUND(<col> * 100) AS INTEGER) - COALESCE(<col>_minor, 0) AS diff
  FROM <tbl>
 WHERE <col>_minor IS NOT NULL
   AND ABS(CAST(ROUND(<col> * 100) AS INTEGER) - <col>_minor) > 1;
```

- **容差 = 1 个最小单位**：因为真源是 f64，`1.005` 存进 REAL 是 `1.00499999999999989` ⇒ `ROUND(REAL*100)` = 100，而按十进制意图的 half-up 应是 **101** ⇒ **差 1 是 f64 表示误差，不是记账错误**。
- **差异 > 1 ⇒ 停**：说明写路径换算与 REAL 不一致（改了写点忘了同步 / 换算函数用错 / 币种 exponent 不一致）⇒ ⛔ 不要自动「修正」minor 列（那会把真源的错误洗成一致）⇒ **人工核对 + 修代码**。
- **老行（`minor IS NULL`）** ⇒ 不计入差异（`WHERE ... IS NOT NULL` 已排除）⇒ 用 §4.6 回填。
- 一次性拼好的 8 表 UNION ALL 版本（**下一窗写进 `nt_trade_store.rs` 的 `list_amount_mismatches`**，不要留成散落的 SQL 文件）：

```sql
SELECT 'trade_customers' AS tbl, id AS row_id,
       CAST(ROUND(total_revenue * 100) AS INTEGER) AS real_as_minor, total_revenue_minor AS minor_value
  FROM trade_customers WHERE total_revenue_minor IS NOT NULL
UNION ALL SELECT 'trade_deals', id, CAST(ROUND(expected_amount*100) AS INTEGER), expected_amount_minor
  FROM trade_deals WHERE expected_amount_minor IS NOT NULL
UNION ALL SELECT 'trade_deals.actual', id, CAST(ROUND(actual_amount*100) AS INTEGER), actual_amount_minor
  FROM trade_deals WHERE actual_amount_minor IS NOT NULL
UNION ALL SELECT 'trade_payments', id, CAST(ROUND(amount*100) AS INTEGER), amount_minor
  FROM trade_payments WHERE amount_minor IS NOT NULL
UNION ALL SELECT 'trade_purchase_requests', id, CAST(ROUND(total_amount*100) AS INTEGER), total_amount_minor
  FROM trade_purchase_requests WHERE total_amount_minor IS NOT NULL
UNION ALL SELECT 'trade_purchase_orders', id, CAST(ROUND(total_amount*100) AS INTEGER), total_amount_minor
  FROM trade_purchase_orders WHERE total_amount_minor IS NOT NULL
UNION ALL SELECT 'trade_purchase_inquiries', id, CAST(ROUND(estimated_amount*100) AS INTEGER), estimated_amount_minor
  FROM trade_purchase_inquiries WHERE estimated_amount_minor IS NOT NULL
UNION ALL SELECT 'trade_supplier_quotes', id, CAST(ROUND(total_amount*100) AS INTEGER), total_amount_minor
  FROM trade_supplier_quotes WHERE total_amount_minor IS NOT NULL
UNION ALL SELECT 'trade_orders', id, CAST(ROUND(total_amount*100) AS INTEGER), total_amount_minor
  FROM trade_orders WHERE total_amount_minor IS NOT NULL;
```

### 4.6 迁移期兼容（老行 `minor IS NULL`）

- **读**：任何未来的 minor 读路径一律 `COALESCE(<col>_minor, CAST(ROUND(<col>*100) AS INTEGER))` ⇒ 老行自动回落 REAL（本轮无读路径 ⇒ 备查）。
- **写**：老行被 upsert 时自动补上 minor（双写）⇒ **不需要**批量回填就能自愈。
- **批量回填（可选，一次性）**：给出 SQL 但**默认不执行**（回填值由 REAL 换算 ⇒ 天然带 ±1 误差）：
  ```sql
  UPDATE trade_customers SET total_revenue_minor = CAST(ROUND(total_revenue*100) AS INTEGER)
   WHERE total_revenue_minor IS NULL;
  -- 其余 7 表同理
  ```
  ⇒ 若执行，须在 §4.5 对账**之后**执行，且执行后差异仍须 ≤ 1。
- **⛔ 不得**把回填当迁移步骤放进 `migrate()`：迁移函数必须**只做结构变更**，不做数据回填（回填 = 业务数据操作，须可人工重跑、可审计）。

### 4.7 `currency_exponent` 列要不要加？（对既有建议书的修正）

`docs/plans/2026-10-20-trade-ecommerce-benchmark-core-recommendations.md:135` 建议「schema 增 `*_minor INTEGER` + `currency_exponent INTEGER`」。
⇒ **本单裁决：不加 `currency_exponent` 列**。理由：① exponent 是 `currency` 列的**纯函数**（`MoneyCurrency::from_code(code).exponent()`，`nt_trade_money.rs:95-132`）⇒ 加冗余列 = **制造第二事实源**（两个值可漂移，且没有任何门会发现漂移）；② 8 张表里 7 张已有 `currency` 列（`trade_customers` 没有 ⇒ 已在 §4.1⚠️ 固定为 exp=2）。
⇒ 若后续要加，只能作为 **`CHECK` 约束式的生成列**（PG 支持 `GENERATED ALWAYS AS`，SQLite 不支持）⇒ 方言不对称 ⇒ 不加。

### 4.8 D1 验收

```sh
cargo test -p neotrix --lib nt_act_trade                    # 全量贸易单测
cargo test -p neotrix --lib nt_act_trade::nt_trade_store    # 迁移 + 写路径
# 新增用例（下一窗要写，见 §7 表）：
#   - 双写一致：写 12_000.00 ⇒ REAL=12000.0 且 minor=1200000
#   - half-up：写 1.005 ⇒ minor=101（不是 100）
#   - JPY（exp=0）：写 1234 ⇒ minor=1234
#   - actual_amount=None ⇒ minor IS NULL（不是 0）
#   - 迁移后老行 minor IS NULL ⇒ 回落 REAL 读路径正确
#   - 对账：写入 1000 条混合金额 ⇒ list_amount_mismatches() 返回空
# 对账（实库）
sqlite3 "$NEOTRIX_TRADE_DB" "<§4.5 的 UNION ALL 查询>"   # 期望：0 行
```

---

## 5. D2 汇率快照落库（3 表 × 5 列）

### 5.1 落哪三表、哪些列

| 表 | DDL 现址 | 新增列（V11） | 语义 |
|---|---|---|---|
| `trade_supplier_quotes` | `:191-204` | `fx_rate_minor INTEGER`、`fx_base_currency TEXT`、`fx_quoted_at INTEGER`、`base_amount_minor INTEGER`、`fx_source TEXT` | 报价当时的汇率快照（本位币金额 = 报价额 × 汇率） |
| `trade_purchase_orders` | `:153-169` | 同上 5 列 **+ `source_quote_id TEXT`** | **复制**报价快照（不重查汇率）；`source_quote_id` 记录快照来源报价 |
| `trade_payments` | `:122-133` | 同上 5 列 | **引用** PO 快照（结算时用成交那一刻的汇率） |

- `fx_rate_minor`：`FxSnapshot.rate_minor`（1e-6 微单位整数，`nt_trade_fx.rs:82`；`1.1` ⇒ `1_100_000`）。
- `fx_quoted_at`：Unix 秒（`nt_trade_fx.rs:86`）。
- `fx_source`：`'Manual'` / `'Api'`（`nt_trade_fx.rs:71-76`），取值口径见 §5.4。
- `base_amount_minor`：**本位币**金额的最小单位整数（由 `convert_minor` 算出，见 §5.3）。
- ⛔ **不加 `fx_rate REAL` 列**：汇率是快照的**内容**，用整数微单位存 ⇒ 不引入新的浮点真相源。

### 5.2 `FxSnapshot::capture` 的调用点

`FxSnapshot::capture(base_currency, rate_str, quoted_at, source)`（`nt_trade_fx.rs:110-124`）—— **签名收 `rate_str: &str`（十进制字符串），不是 f64**。

| 落点 | 调用函数 | 说明 |
|---|---|---|
| 报价 | `nt_trade_store.rs:1826` `upsert_supplier_quote` → INSERT `:1830-1857` | ⛔ **前置阻塞**：`upsert_supplier_quote` **全仓零调用点**（实测 `rg -n "upsert_supplier_quote" --type rust -g '!target' .` 只有定义 1 处，计数=1）⇒ `trade_supplier_quotes` **在生产路径上从不被写**（HTTP 的 `trade_record_supplier_quote`（`api.rs:3663`）走的是 `record_supplier_quote`（`nt_trade_store.rs:1862`），而**它只把报价并进 `inquiry_json`，从不写 `trade_supplier_quotes`**）。⇒ **D2 报价快照的前置修复**：让 `record_supplier_quote`（`:1862-1878`）**同时**调 `upsert_supplier_quote`（或在 HTTP 层改调 `upsert_supplier_quote`）。**不做这一步，D2 的报价快照无处可落。** |
| PO | `nt_trade_store.rs:1003` `upsert_purchase_order_conn` → INSERT `:1007-1038` | **不调用 `capture`**（⇒ 不重查汇率）⇒ **从报价行复制**快照列（§5.5） |
| 付款 | `nt_trade_store.rs:737` `record_payment_entry` → INSERT `:749-770` | **不调用 `capture`** ⇒ **从关联 PO 复制**快照列（§5.6） |

**`capture` 唯一真实调用点是「调用方给了汇率」的场景**：
- HTTP 报价端点 `POST /v1/trade/inquiries/{id}/quotes`（`api.rs:3663-3741`）—— **当前 body 里没有 fx_rate 字段** ⇒ 报价端点要接受可选的 `fx_rate`（十进制**字符串**）+ `fx_base_currency` + 可选 `fx_quoted_at` + 可选 `fx_source`。
  ⇒ ⚠️ **契约面**：新增**可选**入参（只增不改，向后兼容）。
  ⇒ ⚠️ **必须是字符串**：`FxSnapshot::capture` 收 `&str`；若 HTTP 收 f64 再转串，会重演 `1.035_f64 * 1e6 == 1034999.9999999999`（`nt_trade_fx.rs:23-26` 已列此反证）⇒ **HTTP 契约里的 `fx_rate` 应为十进制字符串**（例 `"7.2"`）。
  ⇒ 若为了兼容老客户端允许传 f64 ⇒ 用 `format!("{v}")` 转最短串再 `capture`（与 §4.2 同一口径），并**在文档里标注「传字符串才是精确路径」**。

### 5.3 `convert_minor` 的调用点（结算 / 退款）

`FxSnapshot::convert_minor(amount_minor) -> Result<i64, String>`（`nt_trade_fx.rs:168-185`）：`i128` 中间量 + half-up，**同最小单位粒度**的线性换算。

| 场景 | 现状（file:line） | 本单落点 |
|---|---|---|
| **结算试算**（HTTP） | `api.rs:4363-4417` `trade_settlement_preview`：用**调用方现给的** `fx_rate`（f64，`:4380`）⇒ 三个月前的单今天复算用的是**今天的汇率** | ✅ **本轮改**：若合同下有 PO 且 PO 有 `fx_*` 快照 ⇒ **用 PO 快照的 `rate_minor` 复算**（`convert_minor`），并**同时**返回调用方给的 `fx_rate` 供对照（新增字段，不删旧字段）。⇒ **契约软化**：`fx_rate` 由**必填**（`:4380-4389` 现在缺了就 400）变**可选**（有 PO 快照时可不传）⇒ **向后兼容**（老客户端仍传 ⇒ 行为不变） |
| **结算落库**（`SettlementRecord`） | `finance_compliance.rs:219-234`（结构体）、`:534-569` `complete_settlement`（`net_amount = (received_amount - bank_fees) * fx_rate`，`:541`；`settlement_amount = received_amount * fx_rate`，`:560`） | ⚠️ **无落库面**：`SettlementRecord` **不在 `trade.sqlite` 的 12 张表里**（`rg -n "CREATE TABLE IF NOT EXISTS" nt_trade_store.rs` = 13 处 = 版本表 + 12 业务表，**无 settlements/refunds**）⇒ 本轮**不落**结算快照。⇒ **第二阶段（P1）**：新增 `trade_settlements` 表（承载结算/退款快照引用） |
| **退款**（`TaxRefundClaim`） | `finance_compliance.rs:246-260`（结构体）、`:572-605` `apply_tax_refund`（`claim_amount = export_value * refund_rate`，`:586` —— **`refund_rate` 是税率不是汇率**） | ⚠️ **当前代码里退款路径没有汇率换算** ⇒ 「退款按原快照」在现有代码里**无落点**。⇒ 本轮**不落**；第二阶段随 `trade_settlements`/`trade_refunds` 一起做。**不要**把 `refund_rate` 当汇率塞进 `convert_minor`（`convert_minor` 的缩放固定 1e-6，`nt_trade_fx.rs:64-67`） |
| 其它换算点 | `trade_core.rs:718-721` `settle_amount`（f64 版） | ⛔ 本轮不动（纯函数、无落库面）；第二阶段整数化时改用 `convert_minor` |

### 5.4 `fx_source` 的取值口径

**实测前提**：仓内**无外部汇率源** —— 唯一能拿到汇率的地方是调用方显式给（`api.rs:4361` 注释「汇率无源，调用方显式给，不猜」；`nt_trade_fx.rs:44-51` 同款说明）。`mock_adapters.rs:339` 的 `get_fx_rate` 是**测试替身**（`:840-844` 断言 7.25/7.85）⇒ **不是生产汇率源**。

⇒ **口径（分两层）**：
1. **取值**：落库值 = **调用方的声明**。HTTP body 可选 `fx_source`（`"Manual"` / `"Api"`），缺省 = **`Manual`**。`FxSource` 只有两个变体（`nt_trade_fx.rs:71-76`）⇒ `fx_source` 列的取值域 = `{'Manual','Api'}`。
2. **区分依据**：
   - `Manual` = 汇率由**人 / 调用方**给出（当前**唯一**的生产情形）。
   - `Api` = 汇率由**外部 API** 提供 ⇒ ⛔ **本仓尚未接入任何外部汇率源** ⇒ **仓内没有任何合法路径能产出 `Api`** ⇒ 落库 `Api` 只能来自「调用方自己声明」（即调用方背后有仓外的汇率服务）。
   ⇒ **裁决**：`Api` 保留为**审计可区分位**（将来接入自动汇率源时，审计能回答「这单据的汇率是人填的还是机器取的」），**但第一版不接受 HTTP 传入 `Api`**（只接受 `Manual`）⇒ 理由：仓内无外部源 ⇒ 放行 `Api` 等于**假装有外部源**（`nt_trade_fx.rs:49-51` 明确「不是现在就假装有外部源」）。
   ⇒ 若将来要放行 `Api`：必须同时给出**该汇率提供方的注册名**（否则快照无法回答「哪台机器取的」）。

### 5.5 报价快照 → PO 的复制链路（**不重查汇率**）

**现状的链路缺口**：`PurchaseOrder` 结构体（`nt_trade_purchase_order.rs:91-113`）**没有** `quote_id` / `inquiry_id` 字段 ⇒ PO 与报价之间**没有直接引用**。
可用的间接链路：
`PO.purchase_request_id` → `trade_purchase_requests.request_json`（`inquiry_id`，`nt_trade_purchase.rs:142`；HTTP 建 PR 时可填，`api.rs:4976`）→ `trade_purchase_inquiries.inquiry_json`（`winning_quote_id`，`nt_trade_inquiry.rs:170`；由 `award_to_supplier` 写入，`nt_trade_inquiry.rs:284`）→ `trade_supplier_quotes.id`。

⇒ **裁决（最小可行 + 可追溯）**：
1. **加一列 `source_quote_id TEXT`** 到 `trade_purchase_orders`（V11）—— 记录「这份快照抄自哪条报价」。
2. **加一个结构体字段** `PurchaseOrder.source_quote_id: Option<String>`，**必须带 `#[serde(default)]`**（旧 `order_json` 无此字段仍可解析 —— 既有范式见 `nt_trade_purchase_order.rs:73-75` 的 `product_id`）。
3. **复制逻辑**（在 `upsert_purchase_order_conn`（`:1003`）内、**同一连接**上）：
   ```
   ① 若 po.source_quote_id 有值 ⇒ SELECT fx_rate_minor, fx_base_currency, fx_quoted_at, fx_source FROM trade_supplier_quotes WHERE id = ? （**复制，不重算**）
   ② 否则 ⇒ 回退链：po.purchase_request_id → PR 的 inquiry_id → inquiry 的 winning_quote_id → 同上 SELECT
   ③ 都查不到 ⇒ 5 个 fx 列写 NULL（诚实缺席，不猜汇率）
   ```
   - ① ② 都在**同一连接**上 ⇒ 与 PO 写同事务（`receive_purchase_order` 已用 `BEGIN IMMEDIATE`，`:1161`）⇒ 不会出现「PO 已写、快照还没抄」的中间态。
   - ⚠️ PR / inquiry 的 `inquiry_id` / `winning_quote_id` 都在 **JSON 整档**里（不是列）⇒ 回退链要解 JSON。SQLite 侧可用 `json_extract(request_json, '$.inquiry_id')`（bundled SQLite 3.38+ 内置 JSON 函数）⇒ **方言不对称**（PG 侧要 `->>`）⇒ **裁决：回退链放在 Rust 侧做**（先 `SELECT request_json` 再 `serde_json` 解析）⇒ 两边同源、无方言差。
4. **`base_amount_minor`**（PO 的本位币金额）= `convert_minor(po.total_amount_minor)`，用**复制来的** `rate_minor`（`nt_trade_fx.rs:168`）⇒ 不重查汇率。

### 5.6 付款引用快照

- `PaymentProof` **已有** `purchase_order_id: Option<String>`（`finance_compliance.rs:59`）⇒ 付款 → PO 的引用**现成**。
- ⇒ **裁决**：`record_payment_entry`（`nt_trade_store.rs:737`）在写库时：
  ```
  ① 若 proof.purchase_order_id 有值 ⇒ SELECT fx_* FROM trade_purchase_orders WHERE id = ? （**引用** PO 快照，不重算）
  ② 否则 ⇒ 付款自己带快照（调用方给了 fx_rate ⇒ 调用方显式 capture）⇒ 无则写 NULL
  ```
  ⇒ **结构体零改动**（`PaymentProof` 不加字段）⇒ **HTTP 契约零变化**。
- ⇒ **不调用 `convert_minor` 的落点**：付款行不需要 `base_amount_minor`？—— 裁决：**要**（付款的本位币实收额是结算复算的原料）⇒ `base_amount_minor` = `convert_minor(proof.amount_minor)`（用 PO 快照的 `rate_minor`）。
  ⇒ ⚠️ 精度口径：`convert_minor` 只做**同最小单位粒度**的线性换算（`nt_trade_fx.rs:164-167`）⇒ USD→CNY（都是 exp=2）可直接换；JPY（exp=0）→ USD（exp=2）**跨精度**，需要调用方先按 `MoneyCurrency::exponent` 对齐 ⇒ 落库时若两侧 exponent 不同 ⇒ **`base_amount_minor` 写 NULL + warn**（不猜精度）。

### 5.7 D2 验收

```sh
cargo test -p neotrix --lib nt_act_trade
cargo test -p neotrix --lib nt_act_trade::nt_trade_fx        # 纯逻辑（已绿，本单不应改动它）
# 新增用例（下一窗要写）：
#   - 报价落库 ⇒ trade_supplier_quotes 有 5 个 fx 列 + 报价金额的 minor
#   - PO 落库（带 source_quote_id）⇒ fx_* **等于**报价行的值（逐列相等，**不重算**）
#   - 改汇率后 PO 快照**不变**（快照语义）
#   - 付款引用 PO 快照 ⇒ payment.fx_* == po.fx_*；无 PO ⇒ NULL
#   - fx_source 只能是 'Manual'（第一版）
#   - 结算试算：有 PO 快照时用快照复算，返回体同时带 fx_rate 与 fx_snapshot
TRADE_PG_DSN='postgresql://neo@127.0.0.1:5432/postgres' \
  cargo test -p neotrix --features postgres --test nt_trade_pg_e2e
```

---

## 6. D4 幂等表与业务表同事务

### 6.1 现状（file:line，实测）

| 事实 | 证据 |
|---|---|
| 幂等库与贸易库是**两个不同的 SQLite 文件** | `server.rs:319-330`：`idempotency_db_path` 派生 `<trade.db>.idem` 兄弟文件（显式 `NEOTRIX_TRADE_IDEMPOTENCY_DB` 优先；都没配 ⇒ **内存库**，`:1048-1054` 只 `log::warn!`） |
| 幂等存储**自带独立连接** | `nt_trade_idempotency.rs:99-101`：`conn: Arc<Mutex<Connection>>`；`:130-137` `open(path)` 独立 `Connection::open` |
| 业务表在**贸易库另一条连接** | `nt_trade_store.rs:60-62`：`conn: Arc<Mutex<Connection>>`；`:296-303` `open(path)` |
| ⇒ **跨库事务不可用** | SQLite 无跨文件分布式事务；WAL 模式下**跨库更不原子**（SQLite 官方语义：WAL 的原子性只在单个库文件内）⇒ 方案 A 的「同库不同连接」也**不原子**（且 `BEGIN IMMEDIATE` 会互相 `SQLITE_BUSY`） |
| 幂等表**自建**，不纳入版本化迁移 | `nt_trade_idempotency.rs:104-112` `IDEMPOTENCY_DDL`（`CREATE TABLE IF NOT EXISTS`），**不改** `nt_trade_store.rs` 的任何表（模块头注释 `:42-44` 明确） |
| `remember` 用 `INSERT OR REPLACE` | `nt_trade_idempotency.rs:238` ⇒ **SQLite 专有语法**，PG 不支持 ⇒ 若并入贸易库（PG 对等面）必须改 `ON CONFLICT(key) DO UPDATE` |
| **⛔ 更大的洞（比任务描述更严重）**：`check` 是**纯读**、无占位 | `nt_trade_idempotency.rs:168-209` 只 `SELECT`；`remember` 在业务写**之后**才 `INSERT OR REPLACE`（`server.rs:551` 业务写 → `:567-570` remember）⇒ **两个并发同键请求都能拿到 `Proceed`** ⇒ **两单都建**。这与「崩溃窗口」无关，是**并发双写**，且**当前就存在** |

⇒ **修正 D4 的问题陈述**：不只是「业务写成功、`remember` 之前崩溃 ⇒ 重放会再建一单」，还有「**并发重放 ⇒ 两单都建**」。后者**概率更高**、危害相同 ⇒ **必须一起修**。

### 6.2 方案对比

| 维度 | **A：并入贸易库、同连接同事务** | **B：in-flight（处理中）状态机** | **C：业务表加 `idempotency_key` 唯一列** |
|---|---|---|---|
| 做法 | 幂等表迁进 `trade.sqlite`；`IdempotencyStore` 与 `TradeStore` **共享同一条 `Connection`**；一次事务里：插幂等行 → 业务写 → 回填响应 → COMMIT | 幂等表加 `state`（`PENDING`/`COMPLETED`）+ `lease_expires_at`；业务写**前**原子插 `PENDING` 占位（唯一键冲突 ⇒ 判 `InFlight`）；写成功后改 `COMPLETED`；失败删占位 | 业务表（PO/付款/PR/询价/报价）加 `idempotency_key TEXT` + UNIQUE 索引；写路径 `ON CONFLICT(idempotency_key) DO NOTHING` ⇒ 业务写**自身**幂等 |
| 消除「并发双写」 | ✅ | ✅ | ✅ |
| 消除「崩溃后重放再建一单」 | ✅（事务回滚 ⇒ 无残留占位） | ⚠️ 变成「409/425 而非重复写」，但**崩溃残留的 PENDING 行**需要租约/人工 | ✅（业务行存在 ⇒ 重放命中唯一约束 ⇒ 返回既有行） |
| 改动面 | **大**：`nt_trade_store.rs` 的连接/事务边界 + 幂等模块 + 中间件 + PG 对等 | **小**：1 张表 + 1 列 + 幂等模块 + 中间件 | **中**：5 张业务表 + 写路径签名（要传 key 下去） |
| 与贸易窗 WIP 冲突 | ⛔ 高（同文件、同事务边界） | ✅ 无（不动 `nt_trade_store.rs`） | ⛔ 中（同文件，但改动局部） |
| 主要坑 | ① **`TradeStore::conn()` 的 `std::sync::Mutex` 不可重入**（`nt_trade_store.rs:316-318`）⇒ 「先在连接上开事务、再调 `self.xxx()`」会**死锁**（同线程二次 lock）⇒ 必须像既有 D3 那样补 `_conn` 级业务写变体（`upsert_purchase_order_conn` `:1003` / `get_purchase_order_conn` `:1049` / `add_inventory_stock_conn` `:1999` 是现成范式）② 幂等表的 `INSERT OR REPLACE`（`:238`）在 PG 不合法 ③ 跨库已不可行 ⇒ **必须真的同文件同连接** | ① 进程崩溃 ⇒ 残留 `PENDING` 行 ⇒ 同键请求被 409/425 挡住 ⇒ 需要**租约**（`lease_expires_at`）或人工清理 ② 租约到期后若自动接管 ⇒ **重复写**窗口回归 ⇒ 裁决：租约到期**不自动接管**，返回 409 + 「需人工确认」并告警 ③ 中间件要新增一次 `reserve` 写（多一次 IO） | ① 写路径要传 key ⇒ HTTP 层要一路传到 store 方法（`upsert_purchase_order` 等签名变）② 唯一索引在**老行**上要允许 NULL（SQLite/PG 允许多个 NULL）③ 跨表（PO/付款/…）的 key 冲突语义要统一 |

### 6.3 推荐裁决

> **推荐：先做 B（in-flight 状态机）——它以最小改动消除「并发双写」（当前就在发生的洞）并把「崩溃重放」从「静默重复写」降级为「显式 409/425」；再做 C（业务表唯一键）——它是真正闭合崩溃窗口的那一步，且与 D1/D2 同文件、宜同窗一次做完；方案 A（真同事务）留 P1，因其改动面最大且与贸易窗 WIP 冲突最强。**

**为什么不是 A 当下就做**：
1. A 的核心坑是 `Mutex` 不可重入 ⇒ 必须把「所有会被幂等事务包住的业务写」都补 `_conn` 变体（PO 5 条路径 + 付款 + PR + 询价 + 报价 + 客户 + 商机 ⇒ **≥ 8 个方法族**）⇒ 改动量与回归面远大于 D1/D2 本身。
2. A 要求幂等表**真的同文件同连接** ⇒ 幂等库路径语义（`server.rs:319-330` 的 `.idem` 兄弟文件 + 内存库兜底）要整体重做 ⇒ 运维配置面也变。
3. ⛔ **A 在贸易窗 WIP 之上做 ⇒ 违反文件归属纪律**（`nt_trade_store.rs` 正在被改）。
4. B 已把「重复建单」从**静默数据损坏**变成**显式 409/425** ⇒ 在工程价值上是「止血」；C 才是「根治」；A 是「根治 + 最优雅」但性价比最低。

**B 的具体落点（下一窗照做）**：
1. `nt_trade_idempotency.rs:104-112` `IDEMPOTENCY_DDL`：
   - 加 `state TEXT NOT NULL DEFAULT 'COMPLETED'`（**默认 COMPLETED** ⇒ 旧行语义不变 ⇒ 迁移零摩擦）
   - 加 `lease_expires_at INTEGER`（可空）
   - 加索引 `idx_trade_idem_state`。
2. `nt_trade_idempotency.rs:82-96` `IdempotencyDecision`：加一个变体
   ```rust
   /// 同 key + 同 hash + 处理中（占位未完成）⇒ 调用方回 409/425，**不得**重复写。
   InFlight { retry_after_secs: u64 },
   ```
3. `nt_trade_idempotency.rs:168-209` `check`：`PENDING` 且租约未过期 ⇒ 返回 `InFlight`；`PENDING` 且租约已过期 ⇒ 返回 `InFlight`（**不自动接管**，见坑 ②）+ 告警日志。
4. **新增** `reserve(&self, key, request_hash, lease_secs) -> Result<ReserveOutcome, String>`：
   - `INSERT INTO trade_idempotency_keys (key, request_hash, status, content_type, response_body, created_at, state, lease_expires_at) VALUES (..., 'PENDING', ...)`；
   - 唯一键冲突 ⇒ 重新 `check` 并返回对应决策（`Replay` / `Conflict` / `InFlight`）。
   ⇒ 这一步**原子地**占位 ⇒ 并发同键请求**只有一个**能拿到 `Proceed`。
5. `nt_trade_idempotency.rs:216-245` `remember`：`INSERT OR REPLACE` ⇒ 改成
   `INSERT ... ON CONFLICT(key) DO UPDATE SET ... WHERE state='PENDING'`（**条件更新** ⇒ 不覆盖别人的 COMPLETED 行 ⇒ 顺带修掉「后写者胜」的覆盖语义问题，模块头 `:55-56` 留痕的限制）。
   ⇒ ⚠️ `ON CONFLICT DO UPDATE` 是 SQLite 3.24+ / PG 9.5+ 通用语法 ⇒ **比 `INSERT OR REPLACE` 更可移植**（顺带解掉 §6.2 A 里的 PG 坑 ②）。
6. **新增** `release(&self, key) -> Result<(), String>`：业务写**失败**（非 2xx）⇒ 删掉 PENDING 占位 ⇒ 让客户端能重试。
7. `server.rs:463-589` `trade_idempotency_middleware`：
   - `check` 命中 `Replay` ⇒ 原样回放（现有逻辑，`:499-524` 不动）；命中 `Conflict` ⇒ 409（`:525-534` 不动）；命中 `InFlight` ⇒ **425 Too Early**（或 409 + `Retry-After`）⇒ **不产生业务写**。
   - `check` 命中 `Proceed` ⇒ 调 `reserve`（拿不到占位 ⇒ 按 reserve 返回的决策处理）⇒ 才 `next.run(req)`。
   - 业务写成功（2xx）⇒ `remember`（改 `COMPLETED`）；失败 ⇒ `release`。
8. ⚠️ **模块头注释必须同步更新**（`nt_trade_idempotency.rs:46-56` 的「已知限制」段）——⛔ 文档里写着「本轮不做」的事，做了就要改，否则下一窗读到的就是假信息（AGENTS 纪律：门记录与文档必须跟代码同批更新）。

**C 的落点（P1，与 D1/D2 同窗）**：
- 业务表加 `idempotency_key TEXT`（可空）+ UNIQUE 索引（**5 张写表**：PO / 付款 / PR / 询价 / 报价）；
- 写路径 `ON CONFLICT(idempotency_key) DO NOTHING` + 「未插入 ⇒ 取回既有行返回」；
- HTTP 层把 `Idempotency-Key` 一路传到 store 方法（**签名变** ⇒ 一次性改完，别分两批）。

### 6.4 D4 验收

```sh
cargo test -p neotrix --lib nt_act_trade::nt_trade_idempotency
cargo test -p neotrix --lib nt_act_trade
# 正例（同键同参）：第 1 次 200 + `Idempotent-Replay: false`；第 2 次 200 + `Idempotent-Replay: true` + 响应体逐字节相同 + **库里只有 1 单**
# 反例 A（同键异参）：⇒ 409 + `{"error":"idempotency_key_conflict"}`（现有行为，不得回归）
# 反例 B（并发同键）：20 并发同键 ⇒ **恰好 1 单**入库，其余 425/409（**这是当前会挂的用例**）
# 反例 C（业务写失败）：⇒ 占位被 release ⇒ 同键重试可成功
# 反例 D（崩溃残留）：手工插一行 state='PENDING' 且租约已过期 ⇒ 重放返回 409/425 + 告警，**不建新单**
```

---

## 7. 验收判据总表（可复跑命令）

| # | 判据 | 命令 | 红了算失败 |
|---|---|---|---|
| A1 | 贸易域单测全绿 | `cargo test -p neotrix --lib nt_act_trade` | 任一红 |
| A2 | 迁移单测（幂等/升级/崩溃恢复） | `cargo test -p neotrix --lib nt_act_trade::nt_trade_store::tests::migration` | 任一红 |
| A3 | 纯逻辑单测（本窗已落地，不许回归） | `cargo test -p neotrix --lib nt_act_trade::nt_trade_money`<br>`cargo test -p neotrix --lib nt_act_trade::nt_trade_fx`<br>`cargo test -p neotrix --lib nt_act_trade::nt_trade_idempotency`（**三条分跑**） | 任一红 |
| A4 | PG 上机（**无 DSN ⇒ skip，不算绿**） | `TRADE_PG_DSN='postgresql://neo@127.0.0.1:5432/postgres' cargo test -p neotrix --features postgres --test nt_trade_pg_e2e` | 真跑后红；**skip 不得报绿** |
| A5 | PG 表清单断言已扩列 | 同 A4（`nt_trade_pg_e2e.rs:105-137` 增 `*_minor` / `fx_*` 列断言） | 缺列 |
| A6 | 对账差异 = 0（容差 1） | `sqlite3 "$NEOTRIX_TRADE_DB" "<§4.5 UNION ALL>"` | **返回行数 > 0**（差异 > 1 的行） |
| A7 | 幂等重放只生效一次 | §6.4 正例 + 反例 B（20 并发） | 建了 ≥ 2 单 |
| A8 | 迁移可重跑（不报 duplicate column） | 连开两次同一库文件 + 模拟「DDL 已跑未记账」 | 报 `duplicate column name` |
| A9 | 契约未破坏（HTTP 响应字段只增不减） | 既有 e2e：`cargo test -p neotrix --test nt_trade_dual_e2e`（若含 trade 契约断言） | 任一红 |
| A10 | 路由/文档漂移门 | `cargo test -p neotrix --lib nt_io_web`（含 `openapi_lists_all_trade_routes`，`server.rs:1294`） | 任一红 |

> ⛔ **A3 的 filter 写法**：`cargo test -p neotrix --lib <filter>` 只接受**一个** filter ⇒ 三个模块分三条跑，别写三个 filter（会 0 匹配 ⇒ 假绿）。
> ⛔ **不要用管道取退出码**：`cmd | tail` 的 `$?` 是 `tail` 的（恒 0）⇒ 要门的退出码就**别接管道**（LESSONS-2026-10-08 L11）。

---

## 8. 风险与前置清单

| # | 风险 | 证据 | 缓解 |
|---|---|---|---|
| R1 | **禁编区冲突**：`nt_trade_store.rs` / `nt_trade_pipeline.rs` 正在被贸易窗改 | `git status --porcelain` 实测两者皆 `M` | §2 P1：必须 clean 才动手；开工前 `git diff <file>` 确认无他人 WIP |
| R2 | **本机资源**：内存吃紧 + 有 bench 在飞 | 本窗任务书 + AGENTS 并行纪律 | ⛔ 禁 `--all-targets`/`--test` 全量构建；同一工作区只留 1 个 watcher；用 `cargo xl`（= `cargo test -p neotrix --lib`）当日常档 |
| R3 | **HTTP 契约面**（改动会碰到的） | `api.rs:2852-2882`（`purchase_order_to_json`）、`:4135-4152`（`payment_to_json`）、`:3358-3407`（inquiry/quote JSON）、`:4363-4417`（结算试算） | 只**增**字段不删改（`source_quote_id`、`fx_snapshot`）；结算试算的 `fx_rate` 由必填改**可选**（向后兼容）⇒ 需在 `openapi.yaml`（`server.rs:20` 的 `OPENAPI_YAML` 内嵌件）同步 |
| R4 | **结构体加字段 ⇒ 旧 JSON 反序列化** | `PurchaseOrder` 加 `source_quote_id` ⇒ 旧 `order_json` 无此键 | ⛔ 必须 `#[serde(default)]`（既有范式 `nt_trade_purchase_order.rs:73-75`） |
| R5 | **幂等 SQL 的方言** | `nt_trade_idempotency.rs:238` `INSERT OR REPLACE` 是 SQLite 专有 | 改成 `ON CONFLICT(key) DO UPDATE`（两边通用） |
| R6 | **无 PRAGMA**（`busy_timeout`/`WAL` 都没设） | `rg -n "pragma\|journal_mode\|busy_timeout" nt_trade_store.rs` ⇒ **0 命中** | §2 P3：动手前先补 `busy_timeout`（否则并发写与 D4 冲突重试会撞 `database is locked`） |
| R7 | **`trade_supplier_quotes` 零写点** | `rg -n "upsert_supplier_quote" --type rust -g '!target' .` ⇒ 只有定义 1 处 | D2 报价快照的**硬前置**：先修 `record_supplier_quote`（`:1862-1878`）让它也写该表 |
| R8 | **结算/退款无落库面** | `rg -n "CREATE TABLE IF NOT EXISTS" nt_trade_store.rs` ⇒ 13（版本表 + 12 业务表），**无 settlements/refunds** | D2 第一版只落 3 表；结算/退款落库列为 P1（新增表） |
| R9 | **迁移崩溃窗口** | `migrate()` 先 DDL 后记账（`:326-354`） | §3.3：逐版本记账 + 列存在性守卫 |
| R10 | **Mutex 不可重入** | `nt_trade_store.rs:316-318` | 任何「先开事务再调 `self.xxx()`」的写法会死锁 ⇒ 方案 A 必须走 `_conn` 变体（范式 `:1003/:1049/:1999`） |
| R11 | **minor 是派生列，真源是 f64** | §4.4（无 SELECT 读金额列） | 对账容差 1；差异 > 1 停手不自动修；真源整数化是 D1 第二阶段（结构体/契约级） |
| R12 | **未知币种** | `nt_trade_money.rs:95-142` | 第一版宽松口 + warn，**不**用 `try_exponent()` 拒写（避免未声明的契约收紧） |
| R13 | **幂等库可能是内存库** | `server.rs:1048-1054` 只 `log::warn!` | §2 P6：生产必须配 `NEOTRIX_TRADE_IDEMPOTENCY_DB` 或 `NEOTRIX_TRADE_DB`；**内存库下所有幂等验收只在单进程内成立** |

---

## 9. 读代码时发现的、**三条之外但必须一并改**的点

| # | 发现 | 证据 | 处置 |
|---|---|---|---|
| **X1** | **`trade_supplier_quotes` 在生产路径上从不被写** ⇒ 报价只活在 `inquiry_json` 里 | `upsert_supplier_quote` 全仓零调用点（计数=1，只有定义）；HTTP 走 `record_supplier_quote`（`api.rs:3741`），而它（`nt_trade_store.rs:1862-1878`）**只**并进 inquiry、**不写该表** | **D2 的硬前置**：让 `record_supplier_quote` 同时写 `trade_supplier_quotes`（否则「报价快照落库」无处可落，且 §5.5 的「报价 → PO 复制」也无源） |
| **X2** | **`PurchaseOrder` 没有 `quote_id`/`inquiry_id`** ⇒ PO 与报价之间无直接引用 | `nt_trade_purchase_order.rs:91-113` 字段清单；`PurchaseRequest` 有 `inquiry_id`（`nt_trade_purchase.rs:142`）、`PurchaseInquiry` 有 `winning_quote_id`（`nt_trade_inquiry.rs:170`） | D2 必须新增 `source_quote_id`（列 + `#[serde(default)]` 结构体字段），否则「报价快照复制进 PO」不可追溯（§5.5） |
| **X3** | **幂等存在「并发双写」洞**（比任务书描述的崩溃窗口更严重、更易触发） | `check` 纯读（`nt_trade_idempotency.rs:168-209`）+ `remember` 在业务写之后（`server.rs:551` → `:567-570`）⇒ 两个并发同键请求都能拿到 `Proceed` | D4 的 B 方案必须包含 **reserve（原子占位）** ⇒ 否则只治崩溃窗口、并发照样双写（§6.1/§6.3） |
| **X4** | **SQLite 侧与 PG 侧 schema 已存在既有偏差**：PG 的 `trade_payments`/`trade_shipments` 有 `created_at/updated_at/deleted_at`，SQLite **没有** | `migrations/002_payments_shipments.sql:25-28,39-42` 用 PG 专有 `ADD COLUMN IF NOT EXISTS` ⇒ 该文件**未**进 `trade_migration_ddl()`（`nt_trade_store.rs:278-292` 只有 V1..V10） | 本单**不修**（超范围），但 §3.3(d) 的 V11 设计**不能重复这个错**：PG 侧新件走 `migrations/004_*.sql`（`IF NOT EXISTS`），Rust 侧走列存在性守卫 ⇒ 两边幂等、各自可重跑 |
| **X5** | **结算/退款无落库面** ⇒ 「退款按原快照」在现有代码里无落点 | 12 张业务表无 `settlements`/`refunds`；`finance_compliance.rs:534-569`/`:572-605` 是纯内存计算 | D2 第一版只做 3 表；结算/退款落库列 **P1**（§5.3） |
| **X6** | **`trade_customers` 没有 currency 列** ⇒ `total_revenue` 的币种语义靠约定 | `nt_trade_store.rs:72-84` 的 DDL 无 currency；`nt_trade_crm.rs:514-518` 的分级阈值按 USD 口径 | `total_revenue_minor` **固定 exp=2**（§4.1⚠️）+ V11 DDL 注释写死约定 |
| **X7** | **7 个领域结构体的金额字段全是 f64** ⇒ 结构体整数化会改 **7 个 `*_json` 整档** + **3 个 HTTP JSON 渲染函数** | `nt_trade_crm.rs:259`、`nt_trade_pipeline.rs:128,130`、`finance_compliance.rs:50`、`nt_trade_purchase.rs:150`、`nt_trade_purchase_order.rs:105`、`nt_trade_inquiry.rs:97,152`；渲染：`api.rs:2852/4135/3358` | 本轮**不做**（§4.2 方案❸已否决）⇒ 列为 D1 第二阶段，并**先出一份「哪些 JSON 字段变」的清单**再动 |
| **X8** | **`mock_adapters.rs:339 get_fx_rate` 是测试替身，不是生产汇率源** | `:840-844` 断言 7.25/7.85；`api.rs:4361` 注释「汇率无源，调用方显式给，不猜」 | D2 的 `fx_source` 第一版**只能**是 `Manual`（§5.4）⇒ ⛔ 不要把 mock 汇率接成「生产汇率源」来「证明」D2 闭环 |

---

## 10. 收工义务（下一窗做完本单时）

1. `bash plugins/scripts/ops/nt_worktree_gate.sh check`；自己开的 worktree 走 `prune`。
2. 写 `docs/sessions/2026-10/handoff-<窗口>.md`（模板 §8「收工自查」必填），再 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp`。
3. 改了 `.rs` ⇒ **重跑** `nt_lock_audit.py`（禁沿用旧值）。
4. `git commit --only <我的文件...>`，**提交后** `git log -S` 自查归属（AGENTS「提交夹带他人 WIP」已实测 3 次）。
5. 本单是**施工单**（`docs/plans/`）⇒ 按本仓「文档不推送源码」纪律，⛔ **不要**把 `neotrix-core/` 等源码路径带到任何 `git push`（AGENTS 硬规：GitHub 端只留 `README/docs/assets/profile/CONTRIBUTING/SECURITY/CHANGELOG`）。
