# Rust 构建流程优化与耗时/磁盘读数面 — 2026-10-22

> **一句话**：本仓的编译缓存**一直在跑，但一直不生效**（sccache 上限撞顶 ⇒ 命中率塌陷）；
> 且**全仓没有任何工具能读出「当前这一刻」的耗时与磁盘占用** ⇒ 优化成了盲调。
> 本文档记录：实测数据、根因、修复、以及新增的读数面工具。

## 一、实测基线（2026-10-22，本机 macOS / 10C / 16G）

| 项 | 实测值 | 取数命令 |
|---|---|---|
| `target/` 总体积 | **4565 MB** | `du -sm target` |
| └ `target/debug/deps` | 4314 MB | `du -sm target/debug/deps` |
| └ `target/debug/build` | 208 MB | 同上 |
| └ `target/debug/incremental` | **0 MB**（0 个 session） | `ls target/debug/incremental \| wc -l` |
| sccache 缓存目录 | **10269 MB** | `du -sm ~/Library/Caches/Mozilla.sccache` |
| sccache 上限 | **10 GiB（= 上限，已顶满）** | `sccache --show-stats \| grep "Max cache size"` |
| sccache 命中率 | 曾塌到 **0%**（requests>20 而 hits=0） | 同上 |
| 磁盘可用 | 175 GiB | `df -m .` |
| 游离 worktree target | **1695 MB** | `nt_worktree_gate.sh check` |

## 二、根因（不是推理，是实测）

### 根因 1：sccache 上限顶满 ⇒ 缓存形同虚设

sccache 0.18.0 默认磁盘上限 **10 GiB**。本仓依赖图巨大（`neotrix-core` 2691 个
`.rs`、16 个 workspace 成员、6 个非默认 feature），单个 debug 产物集合就逼近上限。
⇒ 缓存目录稳态占满 10G ⇒ **之后每次编译都是 miss** ⇒
「缓存开着」与「缓存没开」在命中率上等价（实测 hits rate 一度 0%）。

**修复**：上限提到 20 GiB（磁盘尚余 175 GiB）。

⚠️ **格式坑（实测踩过）**：`size` **只认字节数**，不认 `"20G"` / `"20 GiB"`：
| 写法 | 实际生效值 |
|---|---|
| `size = 20` | 20 bytes |
| `size = 20480` | 20 KiB |
| `size = 21474836480` | **20 GiB** ✅ |
| `size = 20G` | **静默不解析**（`--show-stats` 里 `Max cache size` 整行消失） |

⚠️ **路径坑（实测踩过）**：0.18.0 **默认路径全部不生效** ——
`~/.config/sccache/config`、`~/.config/sccache/config.toml`、
`~/Library/Application Support/sccache/config`、`~/.sccache/config`
四个都写过，`--show-stats` 仍报默认 10 GiB。
⇒ **必须经 `SCCACHE_CONF` 显式指向**。本仓由
`plugins/scripts/ops/nt_sccache_shim.sh` 自动接线到 `config/sccache/config`。

⚠️ **生效方式**：配置只在 **server 启动时**读 ⇒ 改完必须
`sccache --stop-server && sccache --start-server`。shim 已内置「server 不是带这份
配置启动的就重启一次」的自愈逻辑。

### 根因 2：全仓无构建读数面 ⇒ 优化是盲调

`.cargo/config.toml` 与 `Cargo.toml [profile.dev]` 里有**大量带实测数字的注释**
（sccache 2.1×、`incremental=false` 省 133G、`debug=line-tables-only` 让 target
从 9.7G→6.8G、「体积 −30%」），但**没有任何工具**能测出「现在」的值
—— 那些数字全是某次手工 `du`/`time` 的快照。

这正是 AGENTS.md R-SCAN-3 警告的形态：**一条过期的「target 只有 6.8G」注释，
会让下一个 agent 以为无需关注磁盘。**

### 根因 3：游离 worktree target 泄漏 1695 MB

`/private/.../opencode/nt-head-check` 的 `target/` 占 1695 MB。
⚠️ 该 worktree **有 1 处未提交改动** ⇒ 按 R-DISK 双闸**不能删 worktree 本体**，
但 `target/` 是**生成物**（已 gitignore）⇒ 零风险可回收。

## 三、修复清单

| # | 动作 | 落地物 | 验证 |
|---|---|---|---|
| 1 | sccache 上限 10→20 GiB | `config/sccache/config`（新建，仓内可版本化） | `sccache --show-stats \| grep "Max cache size"` ⇒ 20 GiB |
| 2 | shim 自动接线 `SCCACHE_CONF` + 自愈重启 | `plugins/scripts/ops/nt_sccache_shim.sh` | 杀 server 后跑一次 cargo ⇒ 自动回 20 GiB |
| 3 | 新增构建读数面工具 | `plugins/scripts/ops/nt_build_doctor.py`（新建，含 `--selftest`） | `make build-doctor-selftest` |
| 4 | 回收游离 worktree target 1695 MB | `nt_worktree_gate.sh clean`（只删生成物，脏文件保留） | `nt_worktree_gate.sh check` ⇒ target 0M |
| 5 | 接入 Makefile | `make build-doctor` / `-measure` / `-selftest` | — |

## 四、新增读数面工具：`nt_build_doctor.py`

**判据**（只度量，不裁决架构）：

- **磁盘**：`target/` 及子目录（`deps`/`build`/`incremental`/`examples`）、游离
  worktree 的 `target/`、文件系统可用量。
- **缓存**：sccache requests/hits/misses/errors，以及
  **`incremental` 是否偷偷回来**（sccache 拒绝缓存增量编译 ⇒ 一旦回来缓存必失效）。
- **耗时**：`--measure` 才跑一次定向 `cargo check -p neotrix-sysctl --lib`，
  报 wall clock，并**明确标注本机耗时不作结论**（共享树 + 并发 ⇒ 噪声主导；
  Cargo.toml 原注：同一份代码四次 clean 构建 2m55s~5m14s）。

**自证**（`--selftest`，AGENTS.md「新门必须先证明自己会失败」）：
活态判绿 + **4 类死态各自判红**（target 超阈 / 游离 worktree target /
磁盘不足 / incremental 回来）。另以变异方式实测：把阈值调到 100 MB ⇒ 必须判红。

**踩过的坑（写在这里防重犯）**：
- ⚠️ **LESSONS L11：管道的 `$?` 是最后一个命令的** ⇒ `python3 ... | tail -4; echo $?`
  会把 `rc=1` 变成 `rc=0`（`tail` 恒 0）⇒ 门的退出码必须**不经管道**读。
  本轮实测：`bash -c 'false | tail -1; echo $?'` ⇒ 0，而 `${PIPESTATUS[0]}` ⇒ 1。
- ⚠️ **sccache 0.18 输出有同义键**：`Cache hits (Rust)` 与 `Cache hits` 并存 ⇒
  解析必须 `setdefault` 取**首个冒号前的规范键**，否则 hits 被覆盖成 0。
- ⚠️ **`Non-cacheable reasons` 只在有非缓存调用时才出现** ⇒ 必须回退到原始文本
  正则匹配（两种版式：`incremental → 3` 与缩进的 `incremental   3`）。

## 五、后续（未做，留给下一窗）

1. **耗时基线化**：现有 profile 注释明确拒绝给耗时结论（噪声主导）。要做须
   **同一配置重复 ≥5 次取分布**（不是单次），并把结果落成机器可读基线文件。
2. **sccache 命中率接入门**：`nt_build_doctor.py` 已有 hits/misses 读数，
   可再加「命中率跌破 X% ⇒ 判红」判据，让缓存塌陷**当场可见**而不是事后发现。
3. **`target/` 分层保留策略**：本仓 `deps` 4.3G 逼近阈值；可考虑按 profile
   分目录（dev/test/release 各自 target），避免互相挤占。
4. **CI 侧对齐**：`.github/workflows/` 有 8 个 workflow 跑 cargo；
   CI runner 无 sccache 时的行为已由 shim 兜底（裸调 rustc），
   但 CI 侧**无构建耗时读数** ⇒ 可加 `--json` 输出接 artifact。
