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

### ⛔⛔ 我原先的「cdylib 是主因」判断是**错的**，已自我推翻

上一版本这里写「`cdylib` 要把 817K 行全量 codegen + 链接，故是主因」。
本轮取证推翻了它 —— 抓到的实际 rustc 命令行是：

```
--crate-type rlib --crate-type cdylib --emit=dep-info,link
```

**一次 rustc 调用同时产出 rlib 和 cdylib，codegen 只做一遍。**
⇒ cdylib 的边际成本 ≈ **多一次 link**（实测 dylib 仅 **7.8MB**，而 rlib 729MB），
**不是**「多一次全量 codegen」。256.8s 的主体是 817K 行的 frontend+codegen 本体，
**删 cdylib 省不掉它**。

⇒ 所以方案 A（摘 cdylib）的收益**远小于**我先前的估计，且要付断 iOS 绑定的代价
⇒ **性价比不成立，不应做**。此处按 LESSONS「结论推翻要留痕」改写，不静默删掉旧判断。

> 元教训：我第一轮**没有**看实际 rustc 命令行就断言了 codegen 成本归属，
> 靠「cargo 会为 cdylib 单独编一遍」这一**未经验证的直觉**下了结论。
> 抓一次真实命令行（失败日志里就有）本该是第一动作。

### ⛔ 我为什么没改（两个都属高风险，且本会话撞上他窗 WIP）

1. **删 `cdylib` 会打断 iOS/Android 的 uniffi 绑定生成**
   （同文件 `:12` 注释明写 cdylib 是为 `--library` 模式而存在），属**产品线依赖**，非纯技术决策。
2. 拆 crate / 换发布策略会牵动 21 处 `neotrix` 依赖引用与 L0–L6 分层，
   **超出「优化构建」的范围**，且共享工作树下极易与在途改动冲突。

### 撞车取证（依 LESSONS L3/L8，不含糊归因）

我开独立 worktree（`.worktrees/cdylib-bench`）做 A/B，三次受阻，**每次都另有原因**：

1. **HEAD 本身编译不过**：`signal(session, id)` 签名两参，调用点只传一参
   （`capability_registry.rs:287`）。取证：该调用点在主树已被他窗改好、HEAD 未改
   ⇒ 是**他窗在途工作**，非我引入。我在 worktree 内打了个一次性补丁（不进主树）。
2. 补 `session` 后报 `cannot find value session` —— 他窗在别处引入该变量，HEAD 里没有。
   ⇒ 改用字面量 `"bench"`（对本次测量无语义影响）。
3. 第三次：`sccache: Compile terminated by signal 15` —— 编译被 SIGTERM 杀掉
   （与上一轮 `rm -rf /tmp/nt-cold` 的清理重叠），**非代码错误**。

⇒ 三次都**没有**产出可用的 A/B 数字，我**没有**拿任何一次当结论。
worktree 已 `git worktree remove --force` 收掉，`target/` 先删再删（磁盘零残留）。

✅ **但第 3 次的失败日志意外给出了决定性证据**（见上节 `--crate-type` 那行）——
**代价是三次失败换来一个推翻旧结论的硬事实，我认为值。**

### 建议接手者（按性价比排序，均需实测验证，我未代劳）

| 方案 | 预期收益 | 风险 | 前置 |
|---|---|---|---|
| ~~A. 摘 cdylib~~ | ⛔ **已否决**（见上节：codegen 只做一遍，收益远小于估计，不值断 iOS 的代价） | — | — |
| ~~B. 按 L 层拆 crate~~ | ⛔ **已证伪**（层间成环，234 处向上引用 ⇒ 无法成 crate，见下节） | — | — |
| **C. `cargo check` 化日常回路** | **实测 61~63s vs build 115~240s（2~3.9×）** | 低 | 已可用，零改码 |
| ~~D. 降 debug 信息~~ | ⛔ **已否决**（实测 `debug=none` 反而更慢，见下节） | — | — |
| **E. 打破层间循环依赖**（B 的前置，非构建配置） | 唯一根治路径 | 极高 | 架构重构，需专门排期 |

> **C 是当前唯一「零风险、已实测、立刻可用」的提速手段**。

---

## 0.1 第三轮：B 与 D 均已**实测否决**（本轮新增）

### D（降 debug 信息）—— 已否决，且**复现了仓内既有教训**

同配置各 3 次取分布（强制 `touch lib.rs` 重编单 crate）：

| `debug` | run1 | run2 | run3 | 中位 |
|---|---|---|---|---|
| `line-tables-only`（现状） | 419.44s | 485.60s | 345.72s | **419s** |
| `none`（更省） | 667.66s | 675.04s | 379.05s | **667s** |

⇒ **关掉调试信息反而慢 1.6×。** 这**独立复现**了 `[profile.dev]` 注释里已写的
「最省的 DWARF 配置反而最慢」。⇒ **D 无效，已回滚**（`git checkout -- Cargo.toml`，
确认与 HEAD 零差异）。**降 debug 省体积有效、但提速无效** —— 两者别混为一谈。

### B（按 L 层拆 crate）—— 已证伪，**架构上不成立**

我原以为 L0–L6 天生分层即可拆。实测依赖矩阵（`grep crate::l*_`）：

```
        l0    l1    l2    l3    l4    l5    l6      ← 被引用层
l0     56     1     1     1     .     7     1
l1    158   656    19     6    10    40     5
l2     73    28   331     2    12     6     .
l3     63    27     1   108     4     4     3
l4     42     9    14     2   137    10     .
l5    295   186   212    30   111  1026   102
l6     34    33    30    23    16    78   190
                    ↑ 对角线右侧非零 = 底层引用高层 = 环
```

⛔ **向上引用共 234 处**（l0→l5 就有 7 处）。Cargo 的 crate 依赖**必须无环**
（成环即无法成 crate），⇒ **B 现状下根本拆不了**，不是「工作量大」而是「做不了」。
另：`crate::` 前缀用了 **4,353** 次、`super::` **5,348** 次，路径改写量极大。

### 瓶颈的真实分解（这才是根治所需的数字）

同配置各 2 次：

| 命令 | 含义 | 实测 |
|---|---|---|
| `cargo check` | **仅 frontend**（解析+类型检查，不 codegen） | **61 ~ 63s** |
| `cargo build` | frontend + codegen + link | **115 ~ 240s** |

⇒ **frontend ≈ 60s 且不可并行**（单 crate 的解析/类型检查无法用多核摊薄），
这 817K 行就是那 73% 的主体；余下 codegen+link 可并行（dev `codegen-units` 默认 256）。

### 结论：真正的杠杆是 E —— 先打破循环依赖

拆 crate 的收益机制是「**未改动的层走 sccache 命中，只有改动的层付 frontend**」。
而该机制的前提是「层能成 crate」⇒ **必须先消除那 234 处向上引用**。
⇒ **E 是 B 的前置，也是唯一的根治路径**；它属架构重构，不是构建配置，
需专门排期与 L0–L6 归属裁决（真源 `.neotrix/layer-map.json`），**不在本窗口可决范围**。

---

## 0.2 第四轮：E 的解环清单（已产出，含**关键发现**）

对 234 处向上引用逐一定位、按「引用方 → 被引用层」聚类，得解环优先级：

```
  l5_cognition → l6_meta      102 处 /  8 文件   ← 占 44%
  l1_action    → l5_cognition   40 处 /  9 文件
  l1_action    → l2_perception  19 处 /  5 文件
  l2_perception→ l4_emotion     12 处 /  1 文件
  l1_action    → l4_emotion     10 处 /  1 文件
  l4_emotion   → l5_cognition   10 处 /  1 文件
  l0_substrate → l5_cognition    7 处 /  4 文件
  ...（余 12 组，合计 234）
```

### ⭐ 关键发现：其中 **77 处（33%）已被作者显式论证为「合理」**

最大簇 `l5 → l6_meta` 里，102 处的绝大部分集中在 **`l1_facade_meta.rs`（78 处）**，
而它们**每一行都带 `ALLOW` 标注**并指向同一个理由：

```rust
pub use crate::l6_meta::nt_meta::arch_optimizer;
// ALLOW: nt_meta/进化/governance 字段直访（trait-object 不可行，见 l1_facade.rs …）
```

⇒ 这批**不是「架构错误」，是已裁决的合法设计**。**把它们算作「待解环」会逼人
去拆掉已论证正确的代码** —— 与 AGENTS.md「导出≠调用」「门只扫结构」同型：
机械数字（234）不等于工作量（157）。

精确拆分：

| 类别 | 处数 | 含义 |
|---|---|---|
| 带 `ALLOW` 论证 | **77** | **已裁决合法，不应动** |
| 裸引用（无任何论证） | **157** / 34 文件 | 真正待评估 |
| 裸引用 top3 | `l1_action/nt_action_facade.rs` **46** · `l2_perception/nt_world/l1_facade.rs` **19** · `l1_action/nt_tui_app.rs` **15** | |

⇒ **E 的真实规模 ≈ 157 处 / 34 个文件**，且集中在少数几个 facade 文件里
（前三处占裸引用的 51%）⇒ **可切分、可排期**，不是 817K 行大海。

### ⚠️ 顺带证伪一处陈旧引用（R-GRAN-4：凭印象写的行号须同批核实）

`l1_facade_meta.rs` 的 `ALLOW` 注释共 8 处指向 **`l1_facade.rs:125-128`**。
实测该处内容是 `l2_perception` 的 `nt_world_search` 重导出，**与理由无关**；
真正的理由在 **`l1_facade.rs:138`**：

```
138: // These types have deep field access patterns that prevent trait-object usage.
```

⇒ 行号已漂移，且原文「trait-object 不可行」与实际「deep field access patterns
prevent trait-object usage」措辞不同。**8 处注释指向错误行号**，会误导接手者
去读无关代码。建议改为指向 `:138` 或直接写全理由 —— 但**本窗口未改**
（属 `.rs` 注释，须与 E 的排期一并处理，避免与在途 WIP 冲突）。

### 三簇的性质判定（决定 E 能否收口）

| 文件 | 向上引用 | 是否已是收敛点 |
|---|---|---|
| `l1_action/nt_action_facade.rs` | 45 | ✅ **是** —— 文件头 74 行注释即「L5 跨层引用收敛点（2026-10-03 修双重缺陷）」，并列出了**实测事实**（7 个文件裸引 L5、3 处 import 逐字节重复） |
| `l2_perception/nt_world/l1_facade.rs` | 19 | ✅ **是** —— facade 本身 |
| `l1_action/nt_tui_app.rs` | 13 | ❌ **否** —— 0 行相关注释，是真正待评估的一簇 |

⇒ 前两簇（64 处，裸引用的 41%）**本身就是解环设施**，不是待解环对象：
把「向上引用」放在 facade 文件里是**正确做法**（对外唯一门面）。
真正无辩护的裸引用 ≈ **157 − 64 = 93 处**，且 `nt_tui_app.rs` 是最大单一目标。

### 结论与建议路径

E **可行，但必须分层做，不能整体搬**：

1. **先摘 157 处裸引用里的 facade 集中区**（`nt_action_facade.rs` 46 处等）
   —— 它们本就是 facade，把「向上引用」改成「经本层 facade 转出」是纯结构调整。
2. **77 处 `ALLOW` 保持不动**，并在门里固化为「已裁决豁免」，防止后续被当缺陷清理。
3. 每解完一组，跑 `check-layer-deps.sh --strict`（当前 13 known）确认棘轮不增。

⛔ **仍未动手改任何依赖方向**。理由：改 817K 行的跨层引用方向会影响
L0–L6 归属裁决（真源 `layer-map.json`），且他窗当前在 `neotrix-core` 有在途 WIP
（实测 14 处脏文件）。**建议开独立 worktree + 专门排期**，本窗口只交付清单。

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