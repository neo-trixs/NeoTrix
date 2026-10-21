# ADR-DISK-USAGE-ACCOUNTING —— 磁盘计量用**落盘占用**，删除走**有界两段式**

- **状态**：已接受（Accepted）
- **日期**：2026-10-21
- **来源**：`tobi/disktree`（MIT）熔炼 + 我方 6 处开码证实的缺口
- **配套**：`ABSORPTION-DISKTREE-2026-10-21.md` · `SIM-73-DISKTREE-DISK-CLEANUP-2026-10-21.md`

## 1. 触发

清理工具对用户唯一的承诺是「删掉这些，能拿回多少空间」。这句话里有两个可独立错的判断：

1. **拿回来的量**：既有实现用 `std::fs::metadata(...).len()`（表观长度）且**跟随符号链接**。
   实测（rustc 单文件探针，2026-10-21）：
   - 缓存目录内一个指向树外 64 MiB 文件的链接 ⇒ 报 **67108864 字节**，真实占用 0；
   - 目录内一个指回自身祖先的链接（真实文件 1 KiB）⇒ 报 **16384 字节（16×）**，48 次 stat，遍历随深度指数放大。
2. **删掉的范围**：既有实现用 `std::fs::remove_dir_all`，它**不知道挂载点的存在** ⇒ 目录里挂着的
   外置盘会被一路删进去（数据销毁级）。

两者都不是「精度问题」，是**承诺与事实不符**。

## 2. 事实盘点（2026-10-21 实测）

| 项 | 既有 | 消费者 |
|---|---|---|
| 体积计量 | `shared.rs:187 calculate_directory_size`（`fs::metadata` + `len()`） | `cleaning_engine` / `scan_engine` / `safe_deleter` |
| 目录删除 | `cleaning_engine.rs:145`、`safe_deleter.rs` 的 `remove_dir_all` | `neotrix clean` CLI |
| 挂载点判据 | **无**（`safety.rs` 有根路径/关键根/凭据/cloud/排除/allow-list，独缺挂载） | — |
| 扫描根边界 | **无** | — |
| 可回收原因 | **无**（只有大小） | — |

## 3. 决策

### 3.1 计量口径：落盘占用，且不跟随符号链接

- `allocated_bytes(path)` = `st_blocks × 512`（Unix）；非 Unix 回落 `len()` 并**在文档里注明退化**。
- `calculate_disk_usage(root)` = 逐条 `symlink_metadata`（**不跟随**）+ 硬链接按 `(dev, ino)` **去重**。
- 既有 `calculate_directory_size` / `count_files` 一并改为 `symlink_metadata` —— 跟随链接在这两个函数里
  同样会放大遍历（E-2）。

**为什么不是「保留表观大小、另加一个口径」**：用户决策看的是「删了能拿回多少」，
表观大小在这个用途上**没有正确的读法**；两个数字并存只会让调用方挑错那个。

### 3.2 删除：先规划，后执行；含挂载点整棵拒

- `plan_removal(root)`：只读遍历，产出（a）可删清单（子项在前、目录在后）（b）**拒绝原因**。
  树内任一挂载点 ⇒ **整棵拒**，不做「删到边界为止」。
- `execute_removal(plan)`：按规划顺序执行，逐条记 `failed`，**不回滚已完成的删除**。
- 引擎层（`CleaningEngine`）新增 `root: Option<PathBuf>`：任何不在扫描根内的路径一律拒。

**为什么整棵拒而不是删一半**：半截删除产生一个「既不是原样、也不是清理完」的中间态，
而用户看到的报告只会说「失败」。整棵拒把决定权交回人，且状态可解释。

### 3.3 报告里必须带「为什么能删」

`CleanableItem.reclaim: Option<ReclaimReason>`；`ReclaimReason` 采用**兄弟上下文判据**：
`target/` 只有同层存在 `Cargo.toml` 才算编译产物；`node_modules/` 只有同层存在 `package.json`
才算可重装。**只有名字对不算数** —— 否则一个叫 `target` 的普通数据目录会被当成垃圾。

### 3.4 拒绝 ≠ 失败 ≠ 删掉了

`RemovalPlan.refused` / `RemoveOutcome.failed` / `RemoveOutcome.removed_*` 是**三个独立事实**。
不可从「终态」推断「资源已安全销毁」。

## 4. 后果

- **正面**：报告数字与真实回收量一致；删除有了两条硬边界（挂载点 / 扫描根）；用户能复核「为什么能删」。
- **代价**：`st_blocks` 在部分文件系统（网络盘、某些 FUSE）可能为 0 或不精确 ⇒ 会**低估**；
  低估方向可接受（宁可少报，不可虚报）。非 Unix 平台退化到 `len()`，需在文档注明。
- **兼容**：`calculate_directory_size` 的语义**变了**（不再跟随链接）——这是修缺陷，不是改 API；
  仓内调用方全在 cleanup 模块内，两个 `l1_facade` 只是转出。

## 5. 验证

- `cargo test -p neotrix --lib nt_act_cleanup` ⇒ **56 passed / 0 failed**（隔离干净检出，2026-10-21）。
- 变异证据（每条都能红）：
  - 把 `calculate_disk_usage` 改回 `metadata().len()` ⇒ 落盘占用用例红；
  - 去掉 `reclaim_of` 的 `target` 兄弟判据 ⇒ 同名普通目录被误判用例红；
  - 去掉 `plan_removal` 的挂载检查 ⇒ 含挂载点整棵拒用例红。
- 全量 `--lib`：14748 passed / 2 failed，两条红均与本改动无关且 **HEAD 即红**（见 SIM-73）。

## 6. 变更记录

| 日期 | 变更 |
|---|---|
| 2026-10-21 | 建档：计量口径改为落盘占用 + 硬链接去重 + 不跟随链接；删除改两段式（挂载点/扫描根双边界） |
