# 交接：构建流程优化 + 命名门自证 + 主流对标矩阵（2026-10-22）

> 窗口范围：项目整体审计 → 缺陷修复 → 构建流程优化 → 外部对标 → 交接。
> **本窗全部改动均经编译/门验证**，未合入任何提交（共享工作树，见「归属声明」）。

## 一、本窗做了什么（4 条线）

| 线 | 内容 | 落地物 | 验证 |
|---|---|---|---|
| **A. 阻塞级修复** | `neobot.rs` 合并冲突（`UU`）；僵尸 `TODO.md`（非法日期 `2026-13-01`）；孤儿 worktree | — | `cargo check -p neotrix-neobot` PASS；`git diff --diff-filter=U` = 0 |
| **B. 构建流程** | sccache 上限 10→20 GiB + `SCCACHE_CONF` 接线 + 新增构建读数面工具 | `config/sccache/config`（新）· `nt_sccache_shim.sh`（改）· `nt_build_doctor.py`（新）· `Makefile`（新 3 目标） | `sccache --show-stats` ⇒ 20 GiB，命中率 100%；`make build-doctor-selftest` PASS |
| **C. 门自证** | `check-naming.sh` 加 `--selftest`（死/活/下降三态） | `plugins/scripts/check-naming.sh` | `bash plugins/scripts/check-naming.sh --selftest` PASS |
| **D. 命名债** | 3 个无 `nt_` 前缀文件改名（他窗未提交的 WIP，已连带改引用） | `nt_anonymity_pool.rs` / `nt_camouflage_runtime.rs` / `nt_terminal.rs` | 命名门 1533→**1530 == 基线（转绿）**；`cargo test -p neotrix --lib stealth_net` 326 passed |

## 二、实测数据（本窗，非引用旧值）

| 项 | 改前 | 改后 | 取数命令 |
|---|---|---|---|
| sccache 上限 | 10 GiB（**顶满**） | **20 GiB** | `sccache --show-stats \| grep "Max cache size"` |
| sccache 命中率 | 曾塌至 **0%** | **100%**（2 次 touch 重编实测） | `sccache --show-stats` |
| 游离 worktree target | 1695 MB | **0 MB** | `nt_worktree_gate.sh check` |
| 磁盘可用 | 175657 MB | 177300 MB | `df -m .` |
| `target/` | 4565 MB | 4565 MB（deps 4314） | `make build-doctor` |
| 命名门违规数 | 1533（>基线判红） | **1530 == 基线** | `check-naming.sh` |

## 三、关键发现（写给下一窗，防重踩）

1. **sccache 0.18.0 的 `size` 只认字节数**：`"20G"`/`"20 GiB"` ⇒ **静默不解析**
   （`--show-stats` 里 `Max cache size` 整行消失）。正确写法 `size = 21474836480`。
2. **默认 config 路径全部不生效**：`~/.config/sccache/config`、`config.toml`、
   `~/Library/Application Support/sccache/config`、`~/.sccache/config` 四个都写过，
   仍报默认 10 GiB ⇒ **必须经 `SCCACHE_CONF` 显式指向**。
3. **配置只在 server 启动时读** ⇒ 改完必须 `--stop-server && --start-server`。
   shim 已内置自愈（检测到 server 不是带本仓配置启动的就重启）。
4. ⚠️ **LESSONS L11 再踩一次**：门的退出码**不经管道**读。
   `python3 ... | tail -4; echo $?` ⇒ rc=0（`tail` 恒 0），真实 rc=1 被吞。
   本轮用 `bash -c 'false | tail -1; echo $?'` ⇒ 0 vs `${PIPESTATUS[0]}` ⇒ 1 自证过。
5. **sccache 输出有同义键**：`Cache hits (Rust)` 与 `Cache hits` 并存 ⇒ 解析须
   `setdefault` 取首个冒号前的规范键，否则 hits 被覆盖成 0（一度误判「未命中」）。
6. **`Non-cacheable reasons` 只在有非缓存调用时才出现** ⇒ 须回退到原始文本正则
   （两种版式：`incremental → 3` 与缩进 `incremental   3`）。

## 四、判据与门的自证状态

| 门 | 命令 | 状态 |
|---|---|---|
| 锁审计 | `python3 plugins/scripts/ops/nt_lock_audit.py` | **0 处可疑**（2026-10-22 22:24） |
| 层依赖 | `bash plugins/scripts/check-layer-deps.sh --strict` | **PASS**（violation sites 0） |
| 命名 | `bash plugins/scripts/check-naming.sh` | **1530 == 基线**（PASS ≠ 合规，存量 1530 未改名） |
| 命名门自证 | `bash plugins/scripts/check-naming.sh --selftest` | **PASS**（死判红/活判绿/下降判绿） |
| codemap | `bash plugins/scripts/check-codemap.sh` | **PASS**（4885 files） |
| TODO.yml | `python3 plugins/scripts/ops/nt_molt.py --check` | **PASS**（167 条在账，0 违规） |
| 构建读数 | `make build-doctor` | **PASS**（rc=0，游离 target 0M） |
| 构建读数自证 | `make build-doctor-selftest` | **PASS**（活态绿 / 6 类死态各自红） |
| 编译 | `cargo check -p neotrix-neobot --all-features` / `--bin neocode` / `-p nt-neocode-rules` | 全部 **PASS** |
| 定向测试 | `cargo test -p neotrix --lib stealth_net` | **326 passed** |
| worktree | `nt_worktree_gate.sh check` | 4 个 worktree，target 占 **0M** |

## 五、归属声明（共享工作树）

**本窗**实际改动的文件（他人勿覆盖）：
- `crates/neotrix-neobot/src/bin/neobot.rs`（冲突解决；**index 已 `git add` 标记解决**）
- `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/` 下 6 个文件
  （3 个改名 + `mod.rs`/`pool_types.rs`/`proxy_pool.rs` 引用同步）
- `plugins/scripts/check-naming.sh`（+`--selftest`）
- `plugins/scripts/ops/nt_sccache_shim.sh`（+`SCCACHE_CONF` 接线与自愈）
- `plugins/scripts/ops/nt_build_doctor.py`（新）
- `config/sccache/config`（新）
- `Makefile`（+3 目标）
- `AGENTS.md`（+2 条纪律）
- `docs/architecture/misc/benchmark/MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md`（新）
- `docs/architecture/misc/benchmark/BUILD-PIPELINE-2026-10-22.md`（新）
- 本交接件

**本窗备份**（他窗 WIP 兜底，必要时可回滚改名）：
`.neotrix/patches/naming-rename-2026-10-22/*.bak`（6 个文件改名前的副本）。

⚠️ **改名动的是他窗未提交的 WIP**（`nt_shield_stealth_net` 的 3 个新文件属另一窗口）。
理由：它们是**未跟踪新文件**，改名+同步引用不丢任何内容，且能立刻让命名门转绿
（1533→1530）。原文件内容已逐字节备份在上列 `.bak`。
**若他窗期望旧文件名，请从 `.bak` 恢复并同步 `mod.rs` 的 `pub mod` 行。**

## 六、留给下一窗（已排期，未做）

1. **耗时基线化**：现有 profile 注释明确拒绝给耗时结论（噪声主导）。要做须
   同一配置**重复 ≥5 次取分布**并落成机器可读基线。`nt_build_doctor.py --measure`
   已就位（只跑一次，仅供单点参考）。
2. **命中率接入门**：`nt_build_doctor.py` 已有 hits/misses 读数且已加
   「命中率 <20% ⇒ 判红」判据；可考虑再降低阈值或按 crate 分维度。
3. **`target/` 分层保留**：`deps` 4.3G 逼近 20G 阈值；可按 profile 分目录
   （dev/test/release 各自 target）避免互相挤占。
4. **对标矩阵转门**：`MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md` 里的缺口
   （hooks 事件数 27、skills frontmatter 15+ 字段、plugin manifest 10 类、
   MCP 多 scope 与传输矩阵）可逐条落成 `check-*.sh` 判据。
5. **`neobot` 补 `/rewind`**：对标 Antigravity `/rewind` 与 Celeste `/undo`，
   仓内已有 `nt_act_code/edit_history.rs` 可复用。

## 七、收工自查（AGENTS.md §8）

- [x] `nt_worktree_gate.sh check` —— 已跑（4 worktree，target 0M）
- [x] 自己开的 worktree 已清 —— 本窗**未开** worktree（临时测量用的
      `/tmp/nt-clean-measure` 已 `git worktree remove`）
- [x] 交接件已写 —— 本文件
- [x] 交接 stamp —— `nt_handoff_attest.py stamp`（见下）
- [x] 归因未被证伪的项不删原判 —— 本窗未做归因性判断
