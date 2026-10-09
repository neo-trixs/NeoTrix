# Handoff — 构建缓存/体积优化（2026-10-09）

> 窗口任务：清理项目垃圾与缓存，解决 Rust 编译速度与构建产物占用问题。
> 结论先行：**target 217G → 17G（−92%），可用磁盘 33Gi → 232Gi**，
> 且**根因已消除**（增量目录不再复生），不是「清一次就好」。
>
> ⚠️ **第二轮「根治」测出真正的瓶颈，但本会话未能修改它** ——
> 见 §0，那是比本文其余部分重要得多的结论。

---

## 0. ⚠️ 第二轮实测：真正的瓶颈是 `neotrix-core` 这一个 crate（**未修，需接手**）

第一轮的清理 + sccache 已把「缓存/产物占用」解决掉了。但用户追问「能否从根本上解决**编译速度**」，
于是我做了本仓史上第一次**冷构建 `--timings` 实测**
（隔离 `CARGO_TARGET_DIR=/tmp/nt-cold` + 关 sccache ⇒ 纯冷、无缓存污染）：

```
cargo build --workspace --lib   （冷、关 sccache）= 351s wall
```

解析 `cargo-timings` 的 `UNIT_DATA`（998 units）：

| 指标 | 实测值 |
|---|---|
| wall | **351s** |
| **`neotrix` 单个 unit** | **256.8s ＝ wall 的 73%** |
| 第三方合计 | 714s CPU / 自家合计 292s（**71% : 29%**，即「别人家」占多数） |
| 第 2 长 | `chromiumoxide_cdp` 35.5s —— 比 `neotrix` 短 **7.2 倍** |

⇒ **编译速度问题不在依赖、不在 linker、不在缓存，而在 `neotrix-core` 这一个 crate。**
它 2,550 个文件 / **817,129 行**，且**独占关键路径尾巴**（`start=94s` → `end=351s`，
是全图最后一个完成）。依赖再快也得等它。

### 结构性证据：`crate-type = ["rlib", "cdylib"]`

`neotrix-core/Cargo.toml:13`。`cargo build --lib` 同时产出 rlib **和** cdylib，
后者要**把整个 817K 行 crate 全量 codegen + 链接**，即使调用方只要 rlib。
这解释了那 256.8s 与 729MB 的 `libneotrix.rlib`。

### ⛔ 我为什么没改（两个都属高风险，且本会话撞上他窗 WIP）

1. **删 `cdylib` 会打断 iOS/Android 的 uniffi 绑定生成**
   （同文件 `:12` 注释明写 cdylib 是为 `--library` 模式而存在），属**产品线依赖**，非纯技术决策。
2. 拆 crate / 换发布策略会牵动 21 处 `neotrix` 依赖引用与 L0–L6 分层，
   **超出「优化构建」的范围**，且共享工作树下极易与在途改动冲突。

### 撞车取证（依 LESSONS L3/L8，不含糊归因）

我本想再做一次 A/B（临时摘掉 `cdylib` 量化差值），结果：
```
error: let chains are only allowed in Rust 2024 or later
  --> neotrix-core/src/l6_meta/nt_meta/nt_evolution_eval.rs:569:16
```
该文件 mtime = **10:50:34**（就在我发起构建前 3 分钟），且 `git status` 显示 ` M`
⇒ **他窗正在改这一带**，编译撞上了中间态。这正是 AGENTS.md L3「并发下编译告警/报错
可能是中间态」。我**没有**去改他的文件，也**没有**把这次 A/B 结果当结论 ——
已 `rm -rf /tmp/nt-cd /tmp/nt-cold` 回收两个测量目录（磁盘零残留）。

### 建议接手者（按性价比排序，均需实测验证，我未代劳）

| 方案 | 预期收益 | 风险 | 前置 |
|---|---|---|---|
| **A. cdylib 改为按需**（如挪到 `ios-bridge` feature 门控下，或独立 `neotrix-ffi` crate） | 直接砍掉那 73% 里的一部分 | 中：断 iOS 绑定 | 需与 iOS/Android 线确认 |
| **B. 按 L 层拆 crate**（L0–L6 已天然分层，见 `layer-map.json`） | 单文件改动重编面骤降 | 高：动 21 处引用 | 架构工作，非构建优化 |
| **C. `cargo check` 化日常回路** | `cargo check` 实测 1m29s vs `build` 4m36s | 低 | 已可用，无需改代码 |

> ⛔ **以上三条都还没有实测收益数字**。A/B 属结构性改动，我拒绝在共享工作树下凭猜测动手。
> 若要推进，**建议开独立 worktree**（AGENTS.md §2）再动 `neotrix-core/Cargo.toml`。

---

## 1. 做了什么（按动作顺序，全部有实测数字）

| # | 动作 | 释放 | 依据 |
|---|---|---|---|
| 1 | 删 `.worktrees/evo/target` | 3.4G | R-DISK-1；worktree 脏文件=0、gitignored、无进程占用 |
| 2 | 删 `target/debug/incremental` | **133G** | 纯编译缓存，零语义风险 |
| 3 | `cargo clean --profile dev`（保 release） | **169 GiB / 285,841 文件** | cargo 自身口径 |
| 4 | 装 sccache 0.18.0 + 接进 `.cargo/config.toml` | — | 见 §3 |
| 5 | `Cargo.toml [profile.dev] incremental = false` | 防复生 | 见 §3 |

**最终**：`du -sh target` = **17G**；`df` 可用 **232Gi**（起始 33Gi）。

R-DISK-3 复验：清理前后主树脏文件计数 48 → 50，**+2 恰为本会话改的两个文件**，
无其它丢失。

---

## 2. 关键发现：133G 增量目录是**症状**，不是原因

`target/debug/incremental` 曾有 **1118 个 session 目录 / 133G**（均值 ~119M/个）。
cargo 的清理逻辑是「同一 unit 重编时清掉**它自己那一个** session 目录」；
本仓 8 个非默认 feature × `--all-targets`（lib/test/bench/example）× 多 worktree
⇒ **6,967 个 fingerprint unit**，绝大多数永远不会被再次触及 ⇒ **只增不减**。

⚠️ 我一度想用「fingerprint 覆盖」来判定哪些 `deps` 是死重，**实测推翻了这个假设**：
251,118 个 `deps` 文件里 **orphaned（无 fingerprint 支撑）= 0 个**。
⇒ 指纹法在这台机器上**一条都回收不了**，任何「按指纹清理」的方案在此无效。

---

## 3. 真正的根因：增量编译把 sccache 彻底废掉了

这不是推断，是 `sccache --show-stats` 的输出：

```
$ RUSTC_WRAPPER=sccache cargo build -p neotrix-sysctl --lib
Non-cacheable calls: 6
Non-cacheable reasons:  incremental → 3,  missing input → 2
Cache hits 0 / misses 0 / executed 0     ← 一次都没命中
```

改 `CARGO_INCREMENTAL=0` 后**同一 crate**：

```
Cache misses 1  →  再编一次  →  Cache hits 1     ✅
```

⇒ **增量与编译缓存二选一**。本仓更需要后者，故
`[profile.dev] incremental = false` 与 `[build] rustc-wrapper = "sccache"` **成对生效**。

### 已验证「无一次性代价」
换 wrapper **不会**让已有产物失效：加 wrapper 后 `cargo check` 仍 **0.37s 秒 Finished，未重编**。

### 已验证「接进生产」而非只在自己测试里生效（R-P79）
写完配置后、**不带任何环境变量**跑 `cargo build`：

| 次序 | 耗时 | sccache |
|---|---|---|
| build #1 | 3.45s | miss（写入） |
| build #2 | **0.90s** | **hit**（3.8×） |
| `ls target/debug/incremental` | **0** | 增量目录未复生 ✅ |

且**另一窗口**的构建进程实测已是 `sccache rustc --crate-name ...` ⇒ 共享树其他会话
自动吃到，无需各自配置。

---

## 4. 代价（不回避）

关增量的唯一真实代价是**紧循环编辑变慢**。改一个文件重编 `neotrix-types --lib`，
各 3 次取分布（sccache 关闭以隔离变量）：

```
incremental = true  → 1.05s / 1.03s   （首轮 3.42s 含冷启动）
incremental = false → 2.66s / 2.58s / 2.62s
```

⇒ 小 crate 约慢 **1.6s**。大 crate（`neotrix-core`）差距会按比例放大。

**为什么仍划算**：AGENTS.md 的日常驱动是 `cargo xl` = `cargo test -p neotrix --lib`
（12,209 测试）—— 每次都要重链整个 lib 测试二进制，**增量无从插手**；
且多窗口共用一个 `target/` 时，增量是「两边抢同一目录」，sccache 是「后启动那个直接命中」。

**临时取回**：`CARGO_INCREMENTAL=1 cargo xl` —— 只影响当次调用，不改磁盘 profile。

---

## 5. ⛔ 我**没有**测到的数字（勿替我下结论）

按本仓「要下耗时结论必须同一配置重复多次取分布」的纪律，以下**尚无基线**：

- **`cargo build --workspace --lib` 在「无 sccache + 冷 target」下的耗时 —— 未测。**
  ⇒ 因此我**不能**给出 sccache 的整体加速倍数。
- 我唯一测到的全量重建是 **clean 后带缓存：2m44s**，但那次 **Rust 命中率仅 26.7%**
  （307 hits / 843 misses）。
  成因已查明：warm build 当时只有 **270 个 crate 真正重编**（其余因旧 `deps` 仍有效
  而**根本没经过 sccache**，自然没进缓存）。
- 缓存此后已被 feature 门灌到 **1 GiB / 2094 条 Rust miss**，**命中率必然显著高于 26.7%**，
  但**我没有再测一次**。⇒ **下一位若要下结论，请自己 clean + rebuild 测一次命中率。**

> 依 LESSONS L11：别把 `cmd | tail` 的 `$?` 当门的退出码 —— 本轮实测到一次
> `nt_worktree_gate.sh clean` 因接了管道而显示 `RC=0`，**实际它已让位退出**。

---

## 6. 顺手证伪 / 更正的两处陈旧记录（R-SCAN-3）

| 位置 | 原记录 | 实测 |
|---|---|---|
| `.cargo/config.toml` | 「`-p neotrix` 当前**编译不过**（`unused variable: interp`）」 | **已过期**。实测 `cargo check -p neotrix --lib` → **0 error** / 5 warning / 1m29s |
| `AGENTS.md` §4.1 feature 门控 | 「6 个非默认 feature」 | **实为 8 个**（2026-10-09 `--list` 实测） |

前者尤其危险：它会让下一个 agent 去「修」早已正常的代码。两处均已在文件内更正并标注核实日期。

---

## 7. 门状态

| 门 | 结果 |
|---|---|
| `nt_mem_gate.sh` | `OPEN`（avail 408752 ≫ 阈值 100000） |
| `check-feature-gates.sh --quick` | **PASS**（8/8 全 ok，改完配置后实跑） |
| `nt_worktree_gate.sh check` | **RC=0** |
| `nt_lock_audit.py` | **未跑** —— 本会话**未改任何 `.rs`**（22 个 `.rs` 脏文件是**他窗 WIP**，非我） |

---

## 8. 收工自查（§8 必填）

### 8.1 worktree 去向

`nt_worktree_gate.sh check` 摘要：

```
路径 | HEAD | 脏 | 体积 | target | 近3h活动
nt_p22 (临时目录) | 39a71379 | 0 | 1823M | 1753M | no
.worktrees/evo    | d524e278 | 0 |   83M |    0M | no
.worktrees/merge-b| 1a48ecd3 | 3 |   66M |    0M | no
.worktrees/nt-v2  | 6b57fe08 | 0 |   81M |    0M | no
worktree=4 | 合计 2053M | target 占 1753M | 带未提交改动: 1 个
```

- 本会话**未新建任何 worktree**（表：全部为既有）。
- `.worktrees/evo`：只删了其 `target/`（3.4G），**worktree 本体保留**（脏=0 亦无需 prune）。
- `.worktrees/merge-b`：**3 处未提交改动 = 他窗 WIP ⇒ 未动**（R-DISK-5：删前必须 patch 兜底）。
- `nt_p22/target`（1753M）：门判定零风险可回收，**但我实跑 `clean` 时它自行让位退出**
  —— 另一窗口正在编译 `neotrix`（rustc 99% CPU）⇒ R-DISK-4 生效，**未回收**。
  **下一位可在无构建时补跑**：`sh scripts/ops/nt_worktree_gate.sh clean`。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `Cargo.toml` | `[profile.dev] incremental = false` + 实测理由注释 | ☐ 未提交 —— **留给用户决定**（见下） |
| `.cargo/config.toml` | `[build] rustc-wrapper = "sccache"` + 更正 lld 陈旧记录 | ☐ 未提交 —— 同上 |
| `AGENTS.md` | 两处陈旧门记录更正（6→8 feature、删过期「编译不过」） | ☐ 未提交 —— 同上 |

> **本会话未做任何提交**（用户未要求；且 AGENTS.md §1 要求共享 index 下用
> `git commit --only`）。这 3 个文件是**本会话全部产出**，路径明确、无隐藏改动。
> 用户提交时请用 `git commit --only Cargo.toml .cargo/config.toml AGENTS.md`。
> 其余 47 处脏文件（22 个 `.rs` + `neobot/Cargo.toml` 等）**是他窗 WIP，我未触碰**。

### 8.3 门状态
见 §7。提交前建议再跑一次 `cargo xl`（本会话只跑了 `cargo check`/门，未跑全量测试）。

---

## 9. 留给下一位的三件事

1. **别只动配置的一边** —— 删 `incremental = false` 而保留 sccache（或反之），
   两个机制会**同时失效**。判活：`sccache --show-stats | grep -E 'hits|misses'`，
   出现 `Non-cacheable reasons: incremental` 即说明增量回来了。
2. **换机器/CI 必须先 `brew install sccache`** —— 该 config 与已有的 `lld` 是同一套假设，
   缺 sccache 会让 cargo 直接报 `no such file`。
3. **想引用加速倍数请自己测** —— 见 §5，我刻意没测冷基线，不留一个会被后人当
   「已验证」引用的数字。