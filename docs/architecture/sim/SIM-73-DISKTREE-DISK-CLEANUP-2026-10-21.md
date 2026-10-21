# SIM-73 —— 磁盘清理能力补齐：落盘占用口径 + 有界删除 + 任意树扫描 · DONE（附 2 项记账本）

> **SIM-ID**：SIM-73（顺序分配；登记表见 `SIM-PROTOCOL.md §5` 末尾一行）
> **任务**：把 `tobi/disktree` 的 **core 机制**（落盘占用计量 / 可回收原因分类 / 有界删除 / 任意树扫描）
> 熔炼进既有 `nt_act_cleanup` 节点，修掉 6 处已开码证实的缺口。
> **认领/时间盒**：本窗，任务级 ≤ 4h（实际跨两个任务：disktree + 同窗接收 paperclip URL）。
> **配套**：`docs/architecture/absorption/ABSORPTION-DISKTREE-2026-10-21.md` ·
> `docs/architecture/adrs/ADR-DISK-USAGE-ACCOUNTING-2026-10-21.md`

## 探针（只读）

- P-1 逐行读上游 core：`crates/disktree-core/src/{scan,removal,classify,space,insights,tree,size}.rs` +
  `misc` 关键段；`README.md` 全文；`LICENSE` raw 全文（MIT 实证，非 API 字段）。
- P-2 `rg -n 'calculate_directory_size|calculate_disk_usage|allocated_bytes' neotrix-core/src` ⇒
  既有实现在 `l1_action/nt_act/nt_act_cleanup/shared.rs:187`，且被 `l3_embodiment/l1_facade.rs:20`、
  `l6_meta/l1_facade.rs:6` 以 `pub use …shared::*` 转出（**仅导出**；仓内真正调用方全在 cleanup 模块内）。
- P-3 `rg -n 'remove_dir_all' neotrix-core/src` ⇒ `cleaning_engine.rs:145`、`safe_deleter.rs`
  两处直接 `remove_dir_all`（无挂载边界、无根边界）。
- P-4 `rg -n 'fn can_remove' -A 60 safety.rs` ⇒ 判据有根路径/符号链接分量/关键根/系统树/凭据/cloud/排除/allow-list，
  **无挂载点**。
- P-5 `rg -n 'std::fs::metadata' shared.rs` ⇒ 两处跟随符号链接的遍历。
- P-6 `rg -n 'osascript|do shell script' safe_deleter.rs` ⇒ 路径直接拼进 AppleScript 双引号内。
- P-7 实证探针（rustc 单文件，非推测）：见 §证据 E-1/E-2。

## 证据

| # | 场景 | 既有实现报告 | 真实占用 | 判据 |
|---|---|---|---|---|
| E-1 | 缓存目录里一个指向树外 **64 MiB** 文件的链接 | **67108864 字节** | 0 字节 | 链接本身不承载内容；`metadata()` 跟随了它 |
| E-2 | 目录里一个指回**自身祖先**的链接（真实文件 1 KiB） | **16384 字节（16×）**，48 次 stat | 1 KiB | 遍历随深度**指数放大**；`fs::metadata` 跟随 + 无 visited 集 |
| E-3 | 稀疏文件 / 压缩后回写 | `len()` 报**名义长度** | `st_blocks×512` | README「Hardlinks once」「Symlinks are not followed」直指这两个口径 |
| E-4 | 目录内含挂载点 | `remove_dir_all` 一路删进**另一个文件系统** | 外置盘内容被删、盘仍挂着 | 上游 `removal.rs:413-497` 对**含挂载点的目录整棵拒** |
| E-5 | 路径含一个 `"` | 拼进 `"{}"` 闭合字符串 | `do shell script` ⇒ 任意命令执行 | 上游不做 AppleScript（GPUI 原生），故此项是我方**自证缺陷**，非上游机制 |

## 缺口（按影响排序）

- G-1 **计量口径错**（E-1/E-2/E-3）：报出的「可回收 64 MiB」实际回收 0 ⇒ 用户按它决策就是错的。
  且 E-2 的遍历放大可让一次扫描卡死。
- G-2 **删除越界**（E-4）：`remove_dir_all` 会穿过挂载点；这是**数据销毁级**风险。
- G-3 **无扫描根边界**：没有「看着这棵树点头的，是这棵树」的约束 ⇒ 引擎可以删到扫描范围外。
- G-4 **认不出编译产物**：`catalog.rs` 是约 40 条固定路径表；`target/`、`node_modules/` 这类
  位置不固定的够不着 ⇒ 「清理」只在少数已知位置有效。
- G-5 **无可回收原因**：用户看到的是「xx MB」，看不到「为什么这个文件夹能删」，也就无从复核。
- G-6 **AppleScript 注入**（E-5）：路径可控 ⇒ 命令执行。

## 外部方案（先搜后造）

- 上游 `tobi/disktree`（MIT，3242★）提供 4 条可移植机制：`st_blocks` 计量 + 硬链接去重、
  符号链接不跟随、**兄弟上下文判据**（`target` 需同层 `Cargo.toml`；`node_modules` 需同层 `package.json`）、
  含挂载点整棵拒。
- **否定结果**：上游的 GPUI treemap 界面、Windows MFT 直读、macOS 专属路径 **一概不取** ——
  我方无对应消费方（无 GUI、无 Windows 整盘扫描需求），按 NTS-B10.3 落演化账本，不预建平行模块。

## 落点

`neotrix-core/src/l1_action/nt_act/nt_act_cleanup/`（既有节点，零新建模块）：

| 文件 | 关键改动 |
|---|---|
| `shared.rs` | `symlink_metadata` 不跟随；新增 `allocated_bytes` / `calculate_disk_usage`（硬链接 `(dev,ino)` 去重） |
| `classify.rs`（新） | `ReclaimReason`（9 类 + `selected_by_default`）/ `DataKind` / `reclaim_of`（兄弟上下文）/ `classify_dir` |
| `remove_tree.rs`（新） | `plan_removal`（含挂载点 ⇒ 整棵拒）+ `execute_removal`（倒序）+ `is_mount_point` |
| `safety.rs` | 挂载点拒绝；`can_remove_against(..., mount_check)` 让该分支**可被测试执行** |
| `cleaning_engine.rs` | 换 `plan_removal`/`execute_removal`；`with_root` 根边界；freed_bytes 走落盘占用 |
| `scan_engine.rs` | `CleanableItem.reclaim`；`scan_tree`（任意根 + 降序 + 不嵌套） |
| `safe_deleter.rs` | `applescript_escape` 修注入；目录删除改有界；体积走落盘占用 |
| `entry/clean.rs` | 新 CLI `neotrix clean scan <dir> [--min-bytes] [--json] [--remove] [--force]` |

## 蓝图回写

D-13 意识/拓扑面 —— 「行动层」条目下补：磁盘清理的**计量口径**（落盘占用）与**删除边界**
（挂载点/扫描根）已显式化；`neotrix clean scan` 是「任意树」的入口。

## 放行判定

**DONE**：G-1~G-6 全部落地并有单测；`cargo test -p neotrix --lib nt_act_cleanup` ⇒ **56 passed / 0 failed**
（隔离干净检出，2026-10-21）。全量 `--lib` ⇒ 14748 passed / 2 failed，**两条红均与本窗无关且 HEAD 即红**
（`nt_agent_exec::shell_switch_tests::缺省权限下工具表不变` —— 该文件在他窗 WIP 中；
`nt_crystal_core::tests::test_cross_cocoon_duplicate_ids_are_rekeyed`）。

## tripwire

| 触发条件 | 必须重看的地方 |
|---|---|
| 任何人再写「可回收大小」 | 必须走 `calculate_disk_usage`（落盘占用），**不许**用 `metadata().len()` |
| 新增任何 `remove_dir_all` | 必须先过 `plan_removal`（挂载边界 + 根边界）—— 裸 `remove_dir_all` 视为缺陷 |
| 在 `clean` 里加新删除路径 | `applescript_escape` 的 NUL/换行拒收必须保留 |
| 非 Unix 平台编译 | `allocated_bytes` 回落 `len()` ⇒ 口径退化，需在文档里显式说明 |
| 目录内出现挂载点 | 语义是**整棵拒**（不做半截删除）；改语义前先读 ADR |
