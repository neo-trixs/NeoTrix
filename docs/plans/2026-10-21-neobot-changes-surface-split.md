# 方案：`crates/nt-neobot-changes-surface` —— 把「本轮文件」读取面抽成叶子 crate

> 2026-10-21 立。背景：TODO 条目 `neobot-changes-panel-ui` 的完成定义要求
> 「真机/探针实测」＋「变异探针」，而 `desktop-ui` **不是 workspace 成员**
> ⇒ Rust 侧的门无法编译验证 ⇒ 每轮改动都要重建人肉证据、不可持续。
> 本方案给出**可编译验证**的拆面路径（只搬数据形状与判定，不搬渲染）。

## 1. 侦察事实（2026-10-21 实测，file:line 证据）

四个后端入口全在同一个 `impl NeobotStore` 块里：
`crates/neotrix-neobot/src/nt_store/nt_store_changes.rs`

| 入口 | 位置 | 签名 |
|---|---|---|
| `list_changes` | `:66` | `(&self, task_id: Option<&str>, limit: i64) -> Result<Vec<FileChange>, NtBotError>` |
| `get_change` | `:92` | `(&self, id: &str) -> Result<Option<FileChangeView>, NtBotError>` |
| `tally_task_paths` | `:114` | `(&self, task_id: &str) -> Result<Vec<PathTally>, NtBotError>` |
| `tally_recent_task_paths` | `:165` | `(&self, task_limit: i64) -> Result<Vec<PathTally>, NtBotError>` |

三个数据类型在 `crates/neotrix-neobot/src/nt_store/mod.rs`：
`FileChange`（`:93-113`）、`FileChangeView`（`:116-122`）、`PathTally`（`:125-136`）。

**依赖面**：这四个入口的外部依赖**只有 `rusqlite`**（+ std）⇒ **零 Tauri 依赖**。
`crates/neotrix-neobot/Cargo.toml` 里没有 `tauri` 条目；`rg -i tauri crates/neotrix-neobot/`
命中的全是文档注释。

**桌面端消费形态**（Tauri command → `NeobotStore` → 投影成 JSON）：
`desktop-ui/src/main.rs:298-351`（列表）、`:358-386`（详情）、
`:165-173`（invoke_handler 注册）；前端 `desktop-ui/parts/08-script-loaders.html:463-512`。

## 2. 两条硬边界（决定了方案形状）

**边界 A：私有 `conn` 字段。**
`crates/neotrix-neobot/src/nt_store/mod.rs:240-242`：`pub struct NeobotStore { conn: Connection }`
—— `conn` 是**私有**字段，Rust 的字段隐私覆盖「定义模块 + 其后代模块」，
`nt_store_changes` 之所以能写 `self.conn` 正是因为它是 `nt_store` 的子模块。
⇒ **把 `nt_store_changes.rs` 物理搬出 `nt_store` 模块树会立即编译失败。**

**边界 B：依赖环。**
`neotrix-core/Cargo.toml:124` 已有 `neotrix-neobot` 依赖 ⇒
若新 crate 反向依赖 `neotrix-neobot`（为拿 `NeobotStore`/`FileChange`/`NtBotError`），
而 `neotrix-neobot` 又要用新 crate ⇒ **成环**。
⇒ **新 crate 只能依赖 `rusqlite` + std**，且**不能**依赖 `neotrix-neobot` / `neotrix-core`。

⇒ 两条边界合起来 ⇒ **宿主类型 `NeobotStore` 不能跟着走** ⇒ 只能是
**「新 crate 提供自由函数，入参 `&rusqlite::Connection`」**。

## 3. 方案（形状 A，推荐）

新 crate 暴露自由函数，neobot 侧四个方法变成**薄包装**（`self.conn` 仍在
`nt_store` 模块内可见，封装性不破）：

```rust
// crates/nt-neobot-changes-surface/src/lib.rs
pub fn list_changes(conn: &rusqlite::Connection, task_id: Option<&str>, limit: i64)
    -> rusqlite::Result<Vec<FileChange>>;
pub fn get_change(conn: &rusqlite::Connection, id: &str)
    -> rusqlite::Result<Option<FileChangeView>>;
pub fn tally_task_paths(conn: &rusqlite::Connection, task_id: &str)
    -> rusqlite::Result<Vec<PathTally>>;
pub fn tally_recent_task_paths(conn: &rusqlite::Connection, task_limit: i64)
    -> rusqlite::Result<Vec<PathTally>>;
```

neobot 侧：

```rust
// crates/neotrix-neobot/src/nt_store/nt_store_changes.rs（改后）
pub fn list_changes(&self, task_id: Option<&str>, limit: i64) -> Result<Vec<FileChange>, NtBotError> {
    nt_neobot_changes_surface::list_changes(&self.conn, task_id, limit)
        .map_err(NtBotError::from)   // From<rusqlite::Error> 已存在：nt_error.rs:34-38
}
```

**落位与命名**（照仓内既有惯例）：
- crate 名 **`nt-neobot-changes-surface`**（仓内两族命名 `nt-*` / `neotrix-*`；
  `neobot-changes-surface` **不合任一族**）
- 必须进**根 workspace**（`Cargo.toml` 的 `members` 段）：`desktop-ui` 不是根
  workspace 成员（`desktop-ui/Cargo.toml` 自带 `[workspace]`），它用 `path` 依赖
- `Cargo.toml` 形态照 `crates/nt-design-tokens/Cargo.toml`（7 行、零依赖模板）
  与 `crates/nt-jailbreak-detect/Cargo.toml`（带依赖 + `publish = false`）：
  `version.workspace = true` / `edition.workspace = true` / `publish = false` /
  内部 path 依赖必须带显式 `version`（`Cargo.toml:41-56` 的统一口径）
- 外部依赖：`rusqlite = { version = "0.31", features = ["bundled"] }`（同 neobot 版本）

## 4. 搬运清单

**必须搬**（否则新 crate 无法自洽）：
1. `FileChange`（`nt_store/mod.rs:93-113`）
2. `FileChangeView`（`:116-122`）
3. `PathTally`（`:125-136`）
4. 私有 helper `row_to_change`（`nt_store_changes.rs:25-35`）
5. 常量 `CHANGE_COLS`（`nt_store_changes.rs:37`）
6. 错误类型：**不能沿用 `NtBotError`** ⇒ 用 `rusqlite::Result`，由 neobot 侧
   `From<rusqlite::Error>`（`nt_error.rs:34-38`）映射

**建议一并搬**（否则语义割裂）：
7. `record_change`（写面，`:41-63`）——否则 `file_changes` 表被两个 crate 各写一半
8. `prune_changes`（`:250-276`）——留存律必须与写面同 crate
9. `count_changes`（`:279-283`）
10. 语义常量 `KIND_READ/KIND_WRITE/KIND_EDIT`（`nt_changes.rs:37-41`）、
    `CHANGE_CONTENT_CAP`（`nt_changes.rs:30`，`content_omitted` 的判定阈值）

**不搬**（留在 neobot）：
11. `NeobotStore` 本体 + 私有 `conn`（边界 A/B）
12. `file_changes` 表 DDL（`nt_store/mod.rs:462-471`，留在 `migrate()`；新 crate 只读不建表）
13. `ChangeSink`（`nt_changes.rs:47-124`，持有 `&NeobotStore`）
14. `latest_changed_task`（`nt_store_changes.rs:234-245`，跨表 JOIN `tasks` ⇒ 会拖进 tasks 耦合）

**要同步改的调用点**：
- `crates/neotrix-neobot/src/nt_run_trace.rs:204`（`list_changes`）
- `crates/neotrix-neobot/src/nt_changes.rs:145`（`prune_changes`，若 ⑨ 搬）
- `crates/neotrix-neobot/src/nt_agent.rs:4492`（`ChangeSink` 写路径）
- 桌面端**不需要改**（它调 `neotrix-neobot`，包装层签名不变 ⇒ 行为等价）

**命名撞车预警**：`neotrix-core/src/l2_perception/nt_core_sense/sensory_types.rs:21`
有一个**同名但不相干**的 `FileChange` ⇒ 抽 crate 时不要用 `use` 引入它。

## 5. 先例与反例

- **先例（形状）**：`nt-jailbreak-detect` —— 「独立叶子 crate」的判据已成文
  （`crates/nt-jailbreak-detect/src/lib.rs:3-13`：「本 crate 只依赖 std + regex +
  base64，**一旦引入任何 NeoTrix 内部依赖，谁都能用这个唯一价值就没了**」）
- **先例（接线）**：`nt-computer-cdp` —— 仓内**唯一**被 `desktop-ui` 直接依赖的 crate
  （`desktop-ui/Cargo.toml:16`）⇒ 「新 crate 被 desktop-ui 直连」这条路有先例
- **反例**：`nt-design-tokens` —— 抽出来**零消费者** ⇒ R-P79「导出 ≠ 接入」的现成反例，
  别照它（⇒ 本方案必须保证新 crate **有真实消费者**：neobot 的四个包装 + 契约测试）

## 6. 完成定义（尽量机器可判）

1. `crates/nt-neobot-changes-surface` 进根 workspace，`cargo check -p nt-neobot-changes-surface` rc=0
2. neobot 侧四个方法变成薄包装；`cargo check -p neotrix-neobot` rc=0；
   `cargo test -p neotrix-neobot` 全绿（现有 `nt_changes.rs` 的测试不改动即通过）
3. **契约测试落在新 crate 内**：用内存 SQLite 建 `file_changes` 表，断言
   ① `list_changes` 的 limit 生效 ② `get_change` 对缺库返回 `None`
   ③ `tally_recent_task_paths` 跨任务合并同路径 ④ `content_omitted` 透传
   ⇒ **这一条才是「门可编译验证」的落点**（原来只能在桌面端人肉验）
4. 变异探针：把「省略态判定」改成恒假 ⇒ 契约测试转红（证明它在守）
5. `neobot-changes-panel-ui` 的完成定义 ③（省略态必须显示提示、不得渲染空 diff）
   改由 crate 契约测试 + 桌面端轨迹门**双侧**覆盖

## 7. 风险与本窗未做的理由

- **风险 1**：`file_changes` 的 DDL 留在 neobot、读面在新 crate ⇒ 两处都要知道表结构
  ⇒ 建议在两处各留一条指向对方的注释（表结构变更必须同步两处）
- **风险 2**：`tally_task_paths` **没有桌面端消费方**（只有 neobot 内部测试用）
  ⇒ 抽到公共 crate 后它是「导出了但没人接」⇒ 按 R-P79 要么给它接一个消费者，
  要么明确标注它是内部 API（不进公共 API 面）
- **风险 3**：`desktop-ui` 是独立 workspace、不是根成员 ⇒ **根 workspace 的
  `cargo test` 覆盖不到它** ⇒ 新 crate 必须自带测试（完成定义 ③），否则验证缺口照旧
- **本窗未实施的理由**：新 crate + 改 neobot 调用点 + 桌面端接线 = 独立工作量，
  且 `crates/neotrix-neobot/src/nt_agent.rs` 等调用点**有他窗在途改动**（实测工作树
  362 个脏文件）⇒ 按项目纪律不碰。落地账见 `TODO.yml` 的 `neobot-changes-panel-ui`。
