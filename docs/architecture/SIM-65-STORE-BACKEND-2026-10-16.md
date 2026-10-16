# SIM-65：存储后端选择器框架（PROPOSED→GO(框架)）

> SIM-ID: SIM-65。任务：Postgres 切换 P1（URL 分派 + 迁移路线冻结）。
> 认领/时间盒：NeoTrix agent，单会话。 appetite：只做纯选择器，不加 sqlx 依赖。

## 探针（只读，已跑）

- P-1：读 `nt_store/mod.rs:234-252`（`NeobotStore{conn: Connection}` rusqlite 同步；
  `open(path)` + 5s busy_timeout + WAL；单文件 `store.sqlite`）。
- P-2：`grep rusqlite::Connection::open nt_store/`（convos/tools/routines 直连散落，
  无统一入口——迁移第一刀位）。
- P-3：外部搜索 rusqlite→Postgres（本会话实测）：正典 = URL-scheme 分派
  （SeaORM `DbBackend::is_prefix_of` 先例：`sqlite:` vs `postgresql://`）+
  先换 async sqlx 再加 Postgres（Torrust 血泪：同步栈上硬套 Postgres 被拒）+
  rauthy 先例（rusqlite 留作 SQLite bootstrap/迁移专用）。

## 证据

- E-1：全仓存储 = rusqlite 同步直调，无 async 抽象层——Postgres 无落点。
- E-2：`open(path)` 语义是路径不是 URL，`postgresql://` 传进去会当成文件名建库
  （静默错库，须 fail-closed 拦截）。
- E-3：加 sqlx 依赖 = 新依赖，按 NTS-G01 本应另 SIM——故本框架**不加依赖**，
  只做纯 URL 分派 + 拒绝 Postgres 并指路（诚实缺口）。

## 缺口

- G-1：URL 分派缺失——本 SIM 建 `NtDbBackend::from_url` 关闭。
- G-2：async 抽象层（sqlx 引入 + 全 store 改异步）——实现 SIM-65b，估 Tier 5。
- G-3：数据迁移（SQLite→PG 行搬运 + 方言 `?`→`$N`）——实现 SIM-65c，rauthy 表驱动为模板。

## 外部方案

SeaORM scheme 分派 + Torrust 两步走（先 async 再 PG）+ rauthy rusqlite 留守；
否决：`postgres` crate 套 tokio（嵌套 runtime，与现有同步栈冲突，Torrust 已踩）；
否决：SQLite/Postgres 双写（双主 drift，本仓无向量时钟，别碰）。

## 落点

- `nt_store/nt_store_backend.rs`（新建，零新依赖）：`NtDbBackend::{SqliteFile,SqliteMemory}` +
  `from_url()`（`sqlite:`/`file:`/裸路径/`:memory:` 收敛；`postgresql://` 显式 Err 指路 SIM-65）。

## 蓝图回写

D-09 数据流存储段加「后端分派 `NtDbBackend::from_url` 为唯一入口（现仅 SQLite）」。

## 放行判定

GO（框架：纯新增；`open()` 行为零变更，本轮不改任何调用方）。

## 实施记录（2026-10-16）

- `nt_store/nt_store_backend.rs`（新建）+ `mod.rs` 登记 + `NtDbBackend` 重导出；
  3 单测全绿（URL 收敛/空与 PG 拒绝指路/open_path 往返）。
- `open()` 零改动：本轮无调用方迁移（SIM-65b/c 事）。

## tripwire

- SIM-65b 开工条件：独立排期 + 产品确认 PG 为必选项（否则 SQLite 即终态，别折腾）。
- 任何新 `Connection::open` 直调出现即违规（分派是唯一入口）。
