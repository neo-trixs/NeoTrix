# ABSORPTION-DISKTREE-2026-10-21 —— 磁盘清理能力：补齐落盘占用口径 + 有界删除 + 任意树扫描

> NTS-B10 URL-only 熔炼 · **化为已有**（落在既有 `nt_act_cleanup` 节点，零新建平行模块）· **未克隆**（全程 raw.githubusercontent.com + api.github.com）。
> 取源：`README.md` 全文、`crates/disktree-core/src/{classify,size,space,insights,tree,removal,scan,filter,access,export}.rs` 关键段、`LICENSE`（raw 首 30 行实测）。
> 落地：`neotrix-core/src/l1_action/nt_act/nt_act_cleanup/*`（本窗）＋ `neotrix-core/src/entry/clean.rs`。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `tobi/disktree`（Omarchy 的磁盘 treemap，Rust + GPUI） |
| 许可 | **MIT**（raw `LICENSE` 首行实测：`MIT License` / `Copyright (c) 2026 Tobi Lütke`；全文 21 行读完，standard MIT 文本，**无 carve-out**） |
| 规模/活跃 | 3242★ / 194 fork / 56 open issues；建仓 2026-09-24，最后 push 2026-10-04，默认分支 `main` |
| 语言 | Rust（workspace：`disktree-core` / `disktree-app` / `xtask`；57 个 blob） |
| 定位 | 找出"什么占满了盘"，标出"该删什么"，删掉 —— 树形图 + 回收站优先 + 永久删除必问 |
| 关键件 | `core/src/{scan,removal,classify,space,insights,tree,size}.rs`；`app/src/{views,state,treemap_view}.rs`（GPUI 界面）；`core/src/mft.rs`（Windows NTFS 主文件表直读）、`core/src/macos.rs` |
| 我方取的部分 | **只取 core 的机制**（落盘占用计量 · 可回收原因分类 · 有界删除 · 任意树扫描）。**不取** GPUI 界面层（我方无 GUI 消费方）、**不取** MFT/macOS 专属路径（我方 macOS/Linux 走 `st_dev` 判据已足够） |

## §1 我方现状盘点（开码核实，2026-10-21）

既有节点 = `neotrix-core/src/l1_action/nt_act/nt_act_cleanup/`（**PureMac MIT 吸收，2026-09-26**，10 文件）。
消费者实测：`neotrix-core/src/entry/clean.rs:14`（`neotrix clean` CLI）——**活的**。

| # | 既有事实（带出处） | 缺口 |
|---|---|---|
| F-1 | `shared.rs:187 calculate_directory_size` 用 `std::fs::metadata`（**跟随符号链接**）+ `metadata.len()`（**表观长度**） | 报告的"可回收体积"≠真正回收的体积；且跟随链接会顺着指回祖先的链接递归 |
| F-2 | `cleaning_engine.rs:145` 用 `std::fs::remove_dir_all` | 会一路删进**挂在里面的另一个文件系统**（`~/mnt/外置盘` 进清单 ⇒ 外置盘内容被删、盘还挂着） |
| F-3 | `safety.rs` 的 `can_remove` 查 根路径/符号链接分量/关键根/系统树/凭据/cloud/排除/allow-list | **不查挂载点** |
| F-4 | `catalog.rs` 是**固定目标表**（dev/junk/ai/trash 四类、约 40 条已知路径） | 认不出"任意目录树里的编译产物 / 缓存"；`target/`、`node_modules/` 这类非固定位置的够不着 |
| F-5 | `cleaning_engine.rs` 无"扫描根"概念 | 没有"看着这棵树点头的，是这棵树"的边界 |
| F-6 | `safe_deleter.rs:72` 把路径直接拼进 AppleScript 的 `"{}"` | 路径含一个双引号即可闭合字符串、注入 AppleScript（可 `do shell script` ⇒ 任意命令执行） |

**F-1 的实测证据**（rustc 单文件探针，2026-10-21）：

| 场景 | 既有实现报告 | 真实占用 |
|---|---|---|
| 缓存目录里一个指向树外 64 MiB 文件的链接 | **67108864 字节（64 MiB）** | 0 字节（链接自身不占内容） |
| 目录里一个指回自身祖先的链接（真实文件 1 KiB） | **16384 字节（16×）**，48 次 stat | 1 KiB（且遍历量随深度指数增长） |

## §2 熔炼映射

| # | 上游机制（出处） | 我方落点 | 判定 |
|---|---|---|---|
| M-1 | **落盘占用 = `st_blocks × 512`**（`core/src/scan.rs:1222-1246` `measure`/`allocated_bytes`）——稀疏文件按实际块算，这才是"删掉真正回来的空间" | `shared.rs::calculate_disk_usage`（新增）＋ `allocated_bytes` | **强化 · 落地** |
| M-2 | **硬链接只算一次**（README "Hardlinks once"；扫描底部聚合时去重） | `shared.rs::calculate_disk_usage` 的 `(dev, ino)` 去重 | **强化 · 落地** |
| M-3 | **符号链接不跟随**（README "Symlinks are not followed"） | 修 `calculate_directory_size` / `count_files`（改 `symlink_metadata`）＋ 新函数同口径 | **强化 · 落地**（修既有缺陷 F-1） |
| M-4 | **`Reclaim` 九类原因**（`core/src/classify.rs:74-110`）＋ **兄弟上下文判据**（`classify.rs:211-212`：`target` 只有同层有 `Cargo.toml` 才算编译产物；`node_modules` 只有同层有 `package.json` 才算可重装） | 新增 `nt_act_cleanup/classify.rs`（`ReclaimReason` + `DataKind` + `reclaim_of` + `classify_dir`） | **强化 · 落地**（补 F-4） |
| M-5 | **`RemovalMode::Permanent` = `rm -rf --one-file-system` 语义，本进程内实现不经 shell**（`core/src/removal.rs:9-11`）；**挂载点被拒**，且**含挂载点的目录整棵被拒**（`removal.rs:413-497 refuse`） | 新增 `nt_act_cleanup/remove_tree.rs`（plan/execute 两段式：规划只读，含挂载点 ⇒ 整棵拒）＋ `safety.rs` 的挂载点拒绝 | **强化 · 落地**（补 F-2/F-3） |
| M-6 | **只有扫描根下的路径可删**（README "What it refuses to do" 第一条） | `CleaningEngine::with_root` + `clean_one` 的根边界检查 | **强化 · 落地**（补 F-5） |
| M-7 | **任意树的 "worth a look"**（`core/src/insights.rs`）：按可回收原因找候选、**候选不嵌套**、大的在前 | `scan_engine.rs::scan_tree`（任意根 + 原因 + 排序 + 不嵌套）＋ CLI `neotrix clean scan <dir>` | **强化 · 落地** |
| M-8 | **回收是垃圾桶优先、永久删除必问**（README "Removing"） | 我方既有：非 TTY 拒绝删除 + `--force` 显式放行 + `--dry-run`；**未取**系统回收站后端（我方 CLI 无 GUI 交互面） | **部分落地 · 记演化账本** |
| M-9 | **Windows MFT 直读**（`core/src/mft.rs`） | 无（我方无 Windows 直读需求；`st_dev` 判据在 NTFS 上同样成立） | **记账本 · 不落地** |
| M-10 | **treemap 渲染 / GPUI 界面** | 无（我方无 GUI 消费方） | **记账本 · 不落地** |

## §3 本窗落地（代码 + 单测）

| 文件 | 改动 |
|---|---|
| `nt_act_cleanup/shared.rs` | ①`calculate_directory_size`/`count_files` 改 `symlink_metadata`（**不再跟随符号链接**）②新增 `allocated_bytes`（`st_blocks×512`，非 Unix 回落 `len()`）③新增 `calculate_disk_usage`（落盘占用 ＋ 硬链接去重 ＋ 不跟随链接）④3 条新单测 |
| `nt_act_cleanup/classify.rs`（新） | `DataKind`（9 类）＋ `ReclaimReason`（9 类，含 `selected_by_default`）＋ `reclaim_of`（**兄弟上下文判据**）＋ `classify_dir` ＋ 7 条单测 |
| `nt_act_cleanup/remove_tree.rs`（新） | `RemovalPlan`/`RemoveOutcome` ＋ `plan_removal`（**含挂载点 ⇒ 整棵拒**）＋ `execute_removal`（倒序 ⇒ 子项先于父目录）＋ `remove_tree` ＋ `is_mount_point` ＋ 4 条单测 |
| `nt_act_cleanup/safety.rs` | `can_remove` 拆成 `can_remove_against(..., mount_check)`（判据可注入 ⇒ 挂载点这条分支**可被测试执行**）＋ 新增"挂载点"拒绝原因 ＋ 1 条单测 |
| `nt_act_cleanup/cleaning_engine.rs` | ①删除动作换 `remove_tree`（不再 `remove_dir_all`）②回收字节改落盘占用口径 ③新增 `with_root` 根边界 ＋ 1 条单测 |
| `nt_act_cleanup/scan_engine.rs` | ①`CleanableItem` 增 `reclaim: Option<ReclaimReason>`（每项带"为什么能拿回来"）②扫描报告改落盘占用口径（过滤仍按表观大小）③新增 `scan_tree`（任意根 ＋ 排序 ＋ 不嵌套）＋ 4 条单测 |
| `nt_act_cleanup/safe_deleter.rs` | ①新增 `applescript_escape`（**修 F-6 注入**）＋ 1 条单测 ②目录删除改有界删除 ③体积改落盘占用 |
| `entry/clean.rs` | 新增 `neotrix clean scan <dir> [--min-bytes N] [--json] [--remove] [--force]` ＋ 默认流水线的每项原因标注 |

**验证（2026-10-21，隔离干净检出 `git worktree add --detach HEAD` + 只拷本窗文件）**：

- `cargo test -p neotrix --lib nt_act_cleanup` ⇒ **56 passed / 0 failed**。
- `cargo test -p neotrix --lib`（全量）⇒ **14748 passed / 2 failed / 42 ignored**。
  两条红**与本窗无关**（本窗在干净检出上只改了 `nt_act_cleanup/*` ＋ `entry/clean.rs`）：
  ① `nt_io_neocodex::agent::nt_agent_exec::shell_switch_tests::缺省权限下工具表不变`（工具表多了 `code_context`，**该文件在他窗 WIP 中**，mtime 15:37）；
  ② `nt_crystal_core::tests::test_cross_cocoon_duplicate_ids_are_rekeyed`（重键后仍有重号，HEAD 即红）。
- 未跑 `--all-targets`（他窗 cargo 在飞；本窗用 `nt_build_lock.sh` 串行）。

## §4 演化账本（无消费者，不预建）

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 回收站优先删除 | 我方出现 GUI/交互面且需要"可撤销的删除" | macOS 走 `NSFileManager` 系统回收站；Windows 走 Recycle Bin；Linux 依次 `trash-put` → `gio trash` → 内置 XDG；后端探测一次并在 UI 里**指名**实际发生了什么；不可撤销的永久删除**总是先问** |
| 挂载点拒绝的"只报不断"变体 | 需要"清理到边界即止"的半截语义 | 上游是**整棵拒**（本窗取此语义）；另一形态是删到边界为止并把越界项列出来 —— 取舍在"半截状态"与"整棵交人决定"之间 |
| 卷归属投影 | 需要"清完能拿回多少空间"的面板 | 上游只把**回到被扫描卷**的字节计入该卷的可用空间预估；落在别的卷的标"未计入"；卷归属说不清的**不claim**（宁少报不虚报） |
| Windows MFT 直读 | 我方要在 Windows 上做整盘扫描且性能不可接受 | NTFS 主文件表直读（一遍大块读）；只用于整盘、不跟随链接时；需管理员权限 |

## §5 注记（口径与勘误）

- **零克隆**：全部取件走 `raw.githubusercontent.com` ＋ `api.github.com`；未 `git clone`、未跑上游脚本。
- **许可真伪**：只认 raw `LICENSE` 正文（MIT 全文读完，standard 文本无 carve-out）。本窗按**设计重写**我方 Rust 实现，未逐字复制上游代码；上游机制出处逐条标在 §2。
- **README 声明同样按待验证断言处理**：本窗落地的每条机制都**开码读过上游源码**（`classify.rs` / `removal.rs` / `scan.rs` / `space.rs` / `insights.rs`），未只抄 README。
- **否定断言口径（R-GRAN）**：§1 表中的"缺口"全部是**开码核实**后的**存在性**判断（读到了有问题的代码），不是"我没搜到"式断言；§2 M-9/M-10 的"不落地"是**范围取舍**（我方无对应消费方），不是"上游没有"。
- **并发取证**：本窗验证期间主工作树被另一窗口的 `crates/nt-core-capability-tree` WIP 打断（`TermError::TypeMismatch` 装箱重构未完成，实测编译红）⇒ 改用 `git worktree add --detach HEAD` 的干净检出验证，避免照抄他窗 WIP 的数字。
- **未落地即记账**：M-8/M-9/M-10 三个机制我方**没有**同 session 消费者 ⇒ 按 NTS-B10.2/B10.3 落 §4 演化账本，不预建平行模块。
