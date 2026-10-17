# OPEN-DEFECTS —— 遗留待修缺陷（单一入口）

## 📊 总账（2026-10-06 12:45 对账）

| 真源 | 条目 | 说明 |
|---|---:|---|
| **本文件** | **22 条（已修/已处置 15 / 待处理 7）**（2026-10-08 对账） | 逐条标`已核实`/`未核实`/`已修`；⚠️ `未核实`项是转述，**别当既成事实动手** |
| `FINAL-ROADMAP-2026-09-29.md` 批次 A~E | 18 项未完成 | **排期真源**（AGENTS.md §6 钦定）；与本文件**有重叠**，见下方去重说明 |
| 同上 §6 需裁决 | 3 项 | ⛔ **需项目所有者/外部信息**，agent 不能自裁（mu 署名链 / Aegis 署名 / Aegis 22 skill） |
| `FEATURE-MAP-TASKS-2026-09-29.md` | 特性级 N-x 清单 | 批次 A/B/C/D/E 的完整条目在此（排期 §5 只列本轮新增） |
| `sessions/` 交接文档 | **73 份** | 索引见 `README.md`（脚本对账零遗漏） |

### ⛔ 去重说明（★ 为什么两个数字不能相加）

排期批次与本文件条目**指向同一批工作**，例如：

- 排期 **A5**（`visible_to_user` 零路径）≈ 本文件 **P1-3** 邻域（能力市场无 API/UI）
- 排期 **B5**（M-4 只差记 `judged`）≈ 本文件 **P1-4**（`dispatch_by_capability` 计数语义）
- 排期 **A6**（admission 改判）⇒ **已于本日执行并关闭**

⇒ **真实待办量级是「16 条缺陷 + 18 项排期」的并集，去重后约 20~24 项**，
不是 34。逐项映射见下表。

### 待处理 7 条 → 映射到排期批次（2026-10-08 对账：P1-4/P1-5/P1-6/P2-8/C1~C5 已关闭 ⇒ #13 · #3 · #10 · #11 · #12 · N1 · N3）

| 缺陷 | 归属 | 可否现在做 |
|---|---|---|
| P1-13 测试隔离（单跑 PASS / 全量 FAIL） | **无排期项** ⇒ 建议新增批次 B（B3 证伪门邻域） | ✅ 可（零依赖，只需定位污染源） |
| P1-3 `capability_invoke` 不执行本体 | 排期未列 ⇒ 建议新增 **批次 A/B 之间**（执行端口 A/B/C 方案裁决） | ⛔ 需先裁决方案（涉及 crate 依赖方向） |
| P1-4 `dispatch_by_capability` 只解析就计数 | ≈ **B5**（M-4 记 `judged`） | ✅ 可（小改，同族） |
| P1-5 金丝雀窗口进程全局 | 排期未列 ⇒ 建议新增 | ✅ 可 |
| P1-6 `maybe_compact_context` 未接生产 | ≈ **D6**（context 装配） | ✅ **已修**（2026-10-08，见下方明细第 6 行：`nt_loop_core.rs:25,75,206` 接生产，摘要消耗经 `record_agent_cost("agent-loop-compaction", …)` 记账）——2026-10-09 订正：本汇总行原写「⛔ 需先接 nt_cost 预算」，而明细行已标已修 |
| P2-8 2 处 U+FFFD | 排期未列（纯文本 1 行内） | ✅ 可（但文件在他窗在途） |
| P2-10 license `status: void` | 排期未列 | ⛔ **需项目所有者裁决**，不可自裁 |
| P2-11 市场无 API/UI；KB→`ring_inner` | ≈ **E组** | 🟡 部分可 |
| P2-12 UI 门既有失败 / 截图权限 | ≈ **E组** | 🟡 需先复现 |
| C1~C5 编译与磁盘 | 已全部处置（机制记录留档） | ✅ 已完成 |
| N1 集成测试被禁用 | 排期未列 | ✅ 可（启用前需确认为何禁用） |
| N3 残留 77 行装饰星号 | 已接门`nt-no-star-noise.sh` | 🟡 需CI/合并时由门拦 |

> **本文件是遗留缺陷的唯一入口。** 逐条标注：
> - `已核实` = 本窗口用命令读过现场/跑过实测
> - `未核实` = 转述自某份 handoff，本窗口**没有**复现 ⇒ ⛔ 别当既成事实直接动手
> - `已修` = 已修掉，附验证判据
>
> ⚠️ 纪律：交接文档里的待修项**不要只写在正文** —— 同步登记到这里，
> 否则缺陷会随窗口关闭而沉底（`handoff-disease-list-20260927.md` 的教训）。

## P0

| # | 缺陷 | 位置 | 状态 | 判据 / 备注 |
|---|---|---|---|---|
| 0 | ⛔ **`neotrix` crate 编译不过**：`unused variable: interp` | `neotrix-core/src/l3_embodiment/nt_shield/guard/agent_guardrails/input_validator.rs:589` | **✅ 已修**（2026-10-06 12:35 复测 `cargo check -p neotrix` = **0 error**）| 来自提交 `0c5b1bc9`（11:01）。**证据**：`cargo check`（**不调用链接器**）同样失败 ⇒ 与构建配置改动无关。该文件仍在被持续编辑 ⇒ 未代改。⚠️ 修法：`let Some(interp)` 那个 `interp` 未使用 ⇒ 改名 `_interp` 或补上使用。**⚠️ author 字段全部是 `openhands`（含我自己）⇒ 不能用 author 区分窗口，归属只能看文件清单。** |

| 1 | 一次写命令把能力注册表从 **318 节点/43 边**覆盖成 **41 节点/0 边**，**退出码 0** | `crates/nt-core-capability-tree/src/{node,cli}.rs` | **已修** `83bc568b` | 三处叠加：`kind` 缺 `#[serde(default)]`（318 节点全无此键）⇒ `from_str` 整体失败；`load_registry` 用 `Err(_)` 吞错误走老 schema 迁移（0 节点）；`save_registry` 在 `run()` 末尾无条件执行。门：`scripts/ops/nt-registry-determinism.sh` |
| 2 | 注册表快照**跨进程不确定**：直接序列化照抄 `metadata: HashMap` 迭代序 | 同上 | **已修** `83bc568b` | 实测同一输入 5 次写盘 ⇒ 5 个不同 md5。改走 `serde_json::Value` 中转。⛔ 单进程测不出（曾写 3 条单测，变异后 8/8 照样绿）⇒ 必须靠跨进程门 |

## P1

| # | 缺陷 | 位置 | 状态 | 判据 / 备注 |
|---|---|---|---|---|
| 3 | `capability_invoke` **不执行能力本体**，只做市场校验+计数+回执 | `crates/neotrix-neobot/src/nt_agent.rs` | 已核实（设计缺口） | trade 执行入口在 core L1，neobot 不依赖 core ⇒ 循环依赖。刻意不编造假结果。接法 A/B/C 见 `handoff-2026-10-06-capability-invoke.md` §3 |
| 4 | `dispatch_by_capability` **只解析节点就 `counts += 1`** ⇒ rationale 路径污染 `registered_never_invoked()` | `crates/neotrix-neobot/src/nt_capability_registry.rs` | **✅ 已修**（2026-10-07） | `dispatch_by_capability` 改纯解析不计数，`record_dispatch` 成为唯一成功记账入口；9 单测锁定 |
| 5 | 金丝雀窗口**进程全局**，多会话互相 `reset()` | `crates/neotrix-neobot/src/nt_capability_canary.rs` | **✅ 已修**（2026-10-07，P1-5 落盘 + E0502 修复） | 窗口按会话键化（`windows: BTreeMap<String, SessionWindow>`），`tick/signal/status` 均以 session 为首参；9 单测锁定跨会话不互相重置 |
| 6 | `maybe_compact_context` **只有测试调用**，未接生产 | `neotrix-core/.../nt_io_agent_loop/` | **✅ 已修**（2026-10-08 复核） | 全仓已在 `nt_loop_core.rs:25,75,206` 接生产；摘要经 `record_agent_cost("agent-loop-compaction", …)`（`nt_loop_step.rs:613`）记账，降级走 `record_degraded`（:560）⇒「悄悄加钱」口已封 |
| 7 | core 侧旧 `distill_output` **预算过小时死循环** | `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:156-161` | **✅ 已修**（`bbeabfb8`，2026-10-08 现场重读确认） | 原死循环已换「逐字符裁剪 + `guard` 收敛 + `TAIL_MARK` 早返兜底」新范式（与 neobot `8196dd10` 同口径）。原病：`while … && clipped.len() > 8` 每轮 `truncate(0.7×len)`+固定 15 字符标记在 `len≈50` 不动点 ⇒ 永不退出且兜底不可达 |

## P2

| # | 缺陷 | 位置 | 状态 | 判据 / 备注 |
|---|---|---|---|---|
| 8 | 2 处 **U+FFFD 编码损坏**在 core | `neotrix-core/src/l0_substrate/nt_core_event_bus.rs`、`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/kb_search.rs` | **✅ 已修**（2026-10-08 复测：两文件 `grep U+FFFD` 零命中） | 纯文本修复（1 行内）。建议加个门，否则编码损坏会静默传播 |
| 9 | `mod_orphan::scan_tree_sorted_by_lines_desc` 失败 | `neotrix-core/src/l0_substrate/nt_core_platform/mod_orphan.rs:682` | **✅ 已修**（2026-10-06 12:38 复测 `scan_tree_sorted` = **1 passed**）| 他窗于本日修正断言（2→3）并附裁决依据「扫描器是对的，本测试陈旧」⇒ 属**测试陈旧**而非扫描器缺陷。棘轮已正确归零（见排期 §5 A3 裁决） |
| 10 | 商业许可阻断：例外条目 `status: void` | `.neotrix/LICENSE-EXCEPTIONS.md` | 未核实（本轮未读该文件现状） | ⛔ 不得改门规避 |
| 11 | 能力市场无 API/UI；KB namespace/sensitivity → `ring_inner` 结果层门未接 | 多处 | 未核实 | 承接自 `handoff-2026-10-05-tui-wiring-and-six-defects.md` 等，⛔ 动手前先复现 |
| 12 | UI 门存在既有失败；macOS 截图受屏幕录制权限阻塞（AX 验证可用） | UI 相关 | 未核实 | ⛔ 复现前不要改门 |

## 编译与磁盘（本轮专项）

| # | 事项 | 状态 | 判据 / 备注 |
|---|---|---|---|
| C1 | `target/debug/incremental` 曾占 **14G / 22G（67%）**，是本仓最大的「无界增长文件」 | **已处理** | 删掉回收 14.1G，代价仅 **10.17s 且只重编 1 个 crate**（依赖不重编）。⇒ 这是 `cargo clean` 的正确替代品：`rm -rf target/debug/incremental`。⚠️ 上界：`incremental` 随编辑次数累积，需定期清 |
| C2 | 改 profile / rustflags 后**旧产物不删**，实测同 crate 多个哈希并存（`rand` 17 个、500 个 crate 重名） | 机制已记录 | 指纹失效 ≠ 旧产物删除。⚠️ `cargo-sweep` 按天龄**治不了**（超 1 天仅 9 个文件）⇒ 这类要靠 C1 或 `cargo clean` |
| C3 | `cargo-sweep` 未装 | **有意不装** | crates.io 最新 v0.8.0 **无 release 资产** ⇒ 只能源码编译；且当时 `target` 超 7 天仅 4 文件 ⇒ 回收≈0。等真有陈旧件再装 |
| C4 | `cargo-nextest` 已装但**不采用** | 已实测否决 | `group_contracts::*` **13/13 在 nextest 下失败、`cargo test` 下全绿**。定位：`test_sync_group` 单独跑 PASS、与 12 个兄弟同跑 FAIL ⇒ 测试**共用固定临时目录**，nextest 多进程并行互相踩。属测试写法问题，`cargo test` 保持默认 |
| C5 | lld 替代 ld64 | **已接** `df490a75` | 需 `brew upgrade lld`（22.1.7 → 23.1.2 才可用；22.1.7 报 `libSystem.tbd: unknown architecture: arm64e.x1-macos`）。⚠️ mold 走同源 TAPI 解析器，很可能吃同一刀 |
| C6 | `dev` profile 调试信息过重 | **已修** `df490a75` | 9.7G → 6.8G（−30%）。`[profile.dev] debug = "line-tables-only"` + `[profile.dev.package."*"] debug = 0`。⛔ 已撤回「−45% 编译耗时」：四次 clean 构建 2m55s/3m17s/4m31s/5m14s 不随 debug 递减 ⇒ 本机耗时是噪声，只有体积是确定性的 |

## 本轮新发现（未修，登记备查）

| # | 事项 | 位置 | 判据 |
|---|---|---|---|
| N1 | 集成测试被**禁用**（`.disabled` 后缀，文件有完整文档头 ⇒ 有意为之非垃圾） | `neotrix-core/tests/nt_meta_integration.rs.disabled` | nt_meta ⨯ nt_core 跨模块集成测试全部不参与 `cargo test` |
| N3 | `nt-core-capability-tree` 3 个文件仍有 48 个装饰性 `⭐` | `registry.rs` 15 / `node.rs` 27 / `cli.rs` 6 | ⏸ **本轮有意跳过**：`registry.rs` 的 mtime 比当前时间还晚 54 分钟 ⇒ 疑似他窗带偏时钟在写，按并发纪律不撞车 |
| N4 | **clippy 不可当门**：`make clippy`（Makefile:284 `--all-targets --all-features -- -D warnings`）与 CI 同口径 ⇒ neotrix lib **43161 error**（全为既有 pedantic denied 项：must_use ×9102、doc_markdown ×5969、uninlined_format_args ×4574……），结构成因 = `lib.rs` 的 `#![cfg_attr(not(test), deny(warnings))]` + `#![warn(clippy::all, clippy::pedantic)]`（2026-10-08 实测） | 全仓基线 | neobot 侧 `--no-deps --all-targets` **0 error**、本轮文件 0 命中；**neotrix bin 单元因 lib 先败而无法 lint 取证** ⇒「改动行 0 新增」只对 neobot 可证。修法方向：分 crate 收 pedantic deny，不要全仓一把梭。**2026-10-08 P1-4 小切已落**：`lib.rs:21` 支持去掉 `clippy::pedantic` ⇒ clippy error **43161 → 6812**（主余来源：`warn(clippy::all)` 与 workspace `[workspace.lints.clippy]` restriction 桶 `indexing_slicing/string_slice/unwrap_used/expect_used/allow_attributes_without_reason`，被 `lib.rs:22 deny(warnings)` 逐条升级）；**pedantic 只由白名单模块按 `#![warn(clippy::pedantic)]` 开回**，`deny(warnings)` 未放松、`cargo check -p neotrix --bin neotrix` 0 error |

### P1 补充（本轮新发现）
| # | 缺陷 | 位置 | 状态 | 判据 / 备注 |
|---|---|---|---|---|
| 13 | **测试隔离缺陷**：单独跑 PASS、全量跑 FAIL | `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_game.rs::tests::test_constellation_advance` | **已核实**（2026-10-06） | 同一测试 `cargo test -p neotrix --lib test_constellation_advance` **2 passed**，而全量 `cargo test -p neotrix --lib` 记录它 FAILED ⇒ **跨测试状态污染**，不是断言错。⚠️ 该文件当时有 **-317 行未提交改动**（他窗在途重构）⇒ 尚未定位污染源，⛔ **不要**先改断言。查污染源的方向：全量与单测的差异在「谁先跑了什么」⇒ 需按测试序逐段二分，或用 `--test-threads=1` 缩小范围。⚠️ 同型问题在 nextest 上更早暴露（`group_contracts` 13/13，见「编译与磁盘」C4）⇒ 两者可能是同一类根因。 |
| 14 | **自治梯度 L3 结构上不可达**：`_LoopReadyScore` 降权后满分 65（40+25），而 `_autonomy_tier` 阈值仍是降权前的 80/50 ⇒ L3（自主进化档）永远到不了；5 个测试仍按旧权重断言 100/80/85（全量跑必红，2026-10-08 后台全量实测 4 failed 实证） | `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/run.rs` | **✅ 已修**（2026-10-08）：阈值重标定 65/40（保留「无 KB 不得 L3」「无 handlers 不得 L2」语义），5 测试同步修正，定向复测全绿 | T0-2 同族「结构上不可能」；发现途径：吸收对照（openbot per-agent 健康→自治梯度） |

| # | 事项 | 状态 | 判据 / 备注 |
|---|---|---|---|
| M-1 | `CODE-TOPOLOGY.md` 的「其他」分类从169 文件涨到 **1328 文件** | **✅ 已澄清，非分层问题** | 逐文件统计后：**1143 个来自 `apps/neobot-desktop`**（864 `.ts` + 114 `.tsx` = Tauri 前端源码，本就不属 L0–L6 层树）+ 103 `scripts/ops`。**other 里的 `.rs` 只有 13 个**，且多为 Tauri 壳（`build.rs` 3 行 / `commands.rs` 1407 行 / `core.rs` 455 行等）。⇒ **不是「八成代码在层外」**，而是「层树只管 Rust 分层，前端与脚本被归入兜底类」。⚠️ 若要让它可判别，需给 `nt_topology.py` 增加 `frontend`/`tooling` 两个 tree —— 但那是**分类法变更**，须走 OWNERSHIP 裁决，不在缺陷台账里擅自改 |


## ✅ 本窗口已关闭（2026-10-06 晚）

| 原编号 | 事项 | 关闭依据 |
|---|---|---|
| 审计 **D1** | 5 处静默失败 | `4247b260`：`check-silent-failure --strict` **RC=1 → RC=0**，NEW=0；`cargo check -p neotrix` RC=0 |
| 审计 **D2** | 19 处能力清单描述漂移 | `4247b260`：M3 逐字判据降为 warn（依据：Agent Skills 官方规范 + Mintlify/better-i18n/Cloudflare RFC 三套实现均**从 frontmatter 派生** index 描述，且本仓该字段**零消费者**）⇒ `--strict` RC=1→0；真正的 M1/M2/M4 防护保持不变 |
| 审计 **§4** | 4 处「门会骗人」 | `4247b260`：`map-check` 加前置检查（traceback 1→0、`--strict` 正确判红）；2 个门输出明示是否阻断；基线 45→43 |
| 批次 A3 | 测试账本 | 账本 1 行 → **0 字节**（全量套件实测全绿 + `handlers_game` 6 passed ⇒ 原条目对应已修复的测试） |
| 批次 A6 | admission 改判 | `ad3309ea`：`handoff-evo-20260926.md` 的 M-02 从 `P0` → `**P2 观察项**` |
| 批次 B5 | M-4 影子→active | `fdd17081`：`JudgeLedger` 记 `source`/`outcome` + `record_outcome` 回填 |


## ⛔ 不要重复踩的坑（本轮实测得到）

1. **「序列化两次比对」抓不到跨进程缺陷** —— 同一进程内 `HashMap` 迭代序稳定。
   我为此写过 3 条单测，变异验证**全部照样绿**。唯一判据是起多个真进程比对字节。
2. **测试里重写一遍生产逻辑 = 零区分力** —— 我第一版 legacy 判别测试在测试里
   重抄了判别式，把生产代码改成恒真后测试仍全绿。⇒ 判别逻辑必须抽成**唯一**函数供测试调用。
3. **`$var` 后紧跟全角标点**会被 bash 并进变量名 ⇒ `unbound variable`。
   本轮在自写门脚本里踩到（`$first_md5）`）。⇒ 写 `${var}`。
4. **门必须双向验证** —— 我自写的门在二进制陈旧时 `FAIL`，修好后 `PASS`；
   若只跑一次「看起来绿」，无法区分「修好了」与「测的根本不是新代码」。
5. **裸 grep 命中不构成证据**（R-SCAN-1b）—— 本轮查 U+FFFD 时，
   `grep -c` 给出的是**文件级计数**，必须再 `grep -n` 看那一行本身。