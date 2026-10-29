# OPEN-DEFECTS —— 遗留待修缺陷（单一入口）

## 总账（2026-10-21 逐条复核）

| 真源 | 条目 | 说明 |
|---|---:|---|
| **本文件** | **24 条（已关闭 21 / 仍开 3）**（2026-10-21 对账 + 2026-10-29 新增 N5） | 逐条标`已核实`/`未核实`/`已修`/`已处置`；⚠️ `未核实`项是转述，**别当既成事实动手**。**计数口径**：只数明细表里的**缺陷行**（P0 3 + P1 5 + P2 5 + P1 补充的 #13/#14 2 + 编译与磁盘 C1~C6 6 + 本轮新发现的 N1/N3 2 ＝ 23；2026-10-29 新增 N5「喂料线窗口饿死」1 ＝ 24）；说明行（N4 观察项、M-1 澄清项）与「本窗口已关闭」历史表**不计入**。本轮逐条复核过程见文末「2026-10-21 对账记录」 |
| `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` 批次 A~E | §5 批次表 **17 行 / 31 个 ⬜ 条目**（2026-10-21 逐行数） | **排期真源**（AGENTS.md §6 钦定）；与本文件**有重叠**，见下方去重说明。⚠️ 该表状态列**已陈旧**（A4/B5 实为完成、A5 的注记已失效）⇒ **别照抄 ⬜**，逐项真实状态以该表 + `FEATURE-MAP-TASKS-2026-09-29.md` 为准 |
| 同上 §6 需裁决 | 本轮新增 3 项（文档自述累计 9 项） | ⛔ **需项目所有者/外部信息**，agent 不能自裁（mu 署名链 / Aegis 署名 / Aegis 22 skill） |
| `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` | 特性级 N-x 清单 | 批次 A/B/C/D/E 的完整条目在此（排期 §5 只列本轮新增） |
| `sessions/` 交接文档 | **306 份**（`find docs/sessions -name '*.md'` 计数，2026-10-21 实测） | 索引见 `docs/sessions/README.md`（README 自述 256 份 ⇒ 已滞后，见台账 `sessions-readme-index-stale`） |

### 去重说明（为什么两个数字不能相加）

排期批次与本文件条目**指向同一批工作**，例如：

- 排期 **A5**（`visible_to_user` 零路径）≈ 本文件 **P1-3** 邻域（能力市场无 API/UI）
  —— ⚠️ **2026-10-21 订正**：A5 的注记**已失效**：`visible_to_user` 现在**有生产路径**
  （`neotrix-core/src/skill_loader.rs:1019` `menu_skills()` → `:525` `list_visible_to_user`）
  ⇒ 「用户 `/` 菜单面尚不存在」不成立。
- 排期 **B5**（M-4 只差记 `judged`）≈ 本文件 **P1-4**（`dispatch_by_capability` 计数语义）
- 排期 **A6**（admission 改判）⇒ **已于本日执行并关闭**

⇒ **真实待办量级是「本文件仍开 3 条 + 排期 ⬜ 31 项」的并集，去重后约 31~34 项**
（2026-10-21 实测口径；此前写的「16 条缺陷 + 18 项排期」是 2026-10-08 快照，两数均已过时）。
逐项映射见下表。

### 待处理 3 条（2026-10-21 对账：原 7 条 ⇒ 已闭环 5 / 仍开 2；2026-10-29 新增 N5）

| 缺陷 | 归属 | 可否现在做 |
|---|---|---|
| P2-11 能力市场无 API/UI；KB namespace/sensitivity → `ring_inner` 结果层门未接 | 排期未列 ⇒ **建议新增台账条目** | 🟡 API 与 CLI 两面**齐备**（只剩 UI 一半）；`ring_inner` 那一半**未接线**（零消费者台账判 `design-only`） |
| N1 集成测试被禁用（`.disabled`） | 排期未列；`integration-surface-burndown` **不覆盖**它（该票枚举的是**已编译**的测试面，本文件从不参与编译） | ✅ 可（禁用理由已写进文件头，剩 5 处 `E0432` import 修复 + 签名核对 + 去后缀） |
| N5 喂料线「最后一公里」窗口饿死（队尾永久读不到） | 排期未列；`nt_feedline_liveness.py` **门已开**（verdict=RED rc=1，A+B 两条红可复跑） | 🟡 门可复跑，但**修法未做**：同目录 7 个 `.rs` 是他窗在途脏改 ⇒ 本窗不起 `cargo check`（会把别人的编译错算到本窗头上）；仓内原语已备（`remember_with_key` / `content_fingerprint`），缺的是**游标推进** |

### 已闭环 5 条（2026-10-21 逐条复核，证据见下方明细行）

| 缺陷 | 闭环判据 |
|---|---|
| P1-3 `capability_invoke` 不执行能力本体 | 已修：执行端口已接，**两条真执行臂**（本地派发 + 线 A 晶体代理），成功后计数 |
| P1-13 测试隔离（单跑 PASS / 全量 FAIL） | 已修：失败向量已结构消除；症状不复现（2026-10-20 全量 lib **14322 passed / 0 failed**） |
| P2-10 license 例外条目 `status: void` | 已处置（已失效）：被豁免的 vendored 树已不存在 ⇒ 许可门 **rc=0**（不再需要所有者裁决） |
| P2-12 UI 门既有失败 / 截图权限阻塞 | 已处置（已失效）：老门族 2026-10-15 随 `apps/` 删除退役；权限阻塞 2026-10-18 就地纠正；新门族已接 CI |
| N3 残留装饰星号 | 已修（原 3 文件口径：registry.rs / node.rs 现 0 处，cli.rs 余 2 处恰在棘轮登记数内）＋ 全仓存量已进台账 `decor-noise-r6-stock-debt` |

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
| 3 | `capability_invoke` **不执行能力本体**，只做市场校验+计数+回执 | `crates/neotrix-neobot/src/nt_agent.rs` | **已修**（2026-10-21 复核） | 接法 A/B/C 已裁决为 **B（执行端口 + 注册）**：`docs/architecture/adrs/ADR-capability-port-B-ratification-2026-10-09.md`（O3 可关闭）。实体现在有**两条真执行臂**：① 本进程派发端口 `nt_core_capability_tree::spine::dispatch`（`nt_agent.rs:3456`）→ 驱动 future → **成功后才** `record_dispatch`（`:3499`）；② 本进程无实现时线 A 代理晶体宿主（`:3519`，成功后计数 `:3522`）；两条都拿不到实现才 fail-closed（`:3534` 回 `CAPABILITY_BODY_NOT_EXECUTED`）。端口实现在共享 crate `crates/nt-core-capability-tree/src/dispatch.rs:88`（`register_dispatcher`），生产注册方在 `neotrix-core/src/entry/nt_capabilities.rs:17-22`。市场门已接 CI（`.github/workflows/ci.yml:916`）。⚠️ 残留**已进台账**：清单与编译期清单漂移 ⇒ `capability-tree-market-manifest-drift`；「上架 ≠ 能干活」⇒ `trade-domain-missing-executors` |
| 4 | `dispatch_by_capability` **只解析节点就 `counts += 1`** ⇒ rationale 路径污染 `registered_never_invoked()` | `crates/neotrix-neobot/src/nt_capability_registry.rs` | **✅ 已修**（2026-10-07） | `dispatch_by_capability` 改纯解析不计数，`record_dispatch` 成为唯一成功记账入口；9 单测锁定 |
| 5 | 金丝雀窗口**进程全局**，多会话互相 `reset()` | `crates/neotrix-neobot/src/nt_capability_canary.rs` | **✅ 已修**（2026-10-07，P1-5 落盘 + E0502 修复） | 窗口按会话键化（`windows: BTreeMap<String, SessionWindow>`），`tick/signal/status` 均以 session 为首参；9 单测锁定跨会话不互相重置 |
| 6 | `maybe_compact_context` **只有测试调用**，未接生产 | `neotrix-core/.../nt_io_agent_loop/` | **✅ 已修**（2026-10-08 复核） | 全仓已在 `nt_loop_core.rs:25,75,206` 接生产；摘要经 `record_agent_cost("agent-loop-compaction", …)`（`nt_loop_step.rs:613`）记账，降级走 `record_degraded`（:560）⇒「悄悄加钱」口已封 |
| 7 | core 侧旧 `distill_output` **预算过小时死循环** | `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:156-161` | **✅ 已修**（`bbeabfb8`，2026-10-08 现场重读确认） | 原死循环已换「逐字符裁剪 + `guard` 收敛 + `TAIL_MARK` 早返兜底」新范式（与 neobot `8196dd10` 同口径）。原病：`while … && clipped.len() > 8` 每轮 `truncate(0.7×len)`+固定 15 字符标记在 `len≈50` 不动点 ⇒ 永不退出且兜底不可达 |

## P2

| # | 缺陷 | 位置 | 状态 | 判据 / 备注 |
|---|---|---|---|---|
| 8 | 2 处 **U+FFFD 编码损坏**在 core | `neotrix-core/src/l0_substrate/nt_core_event_bus.rs`、`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/kb_search.rs` | **✅ 已修**（2026-10-08 复测：两文件 `grep U+FFFD` 零命中） | 纯文本修复（1 行内）。建议加个门，否则编码损坏会静默传播 |
| 9 | `mod_orphan::scan_tree_sorted_by_lines_desc` 失败 | `neotrix-core/src/l0_substrate/nt_core_platform/mod_orphan.rs:682` | **✅ 已修**（2026-10-06 12:38 复测 `scan_tree_sorted` = **1 passed**）| 他窗于本日修正断言（2→3）并附裁决依据「扫描器是对的，本测试陈旧」⇒ 属**测试陈旧**而非扫描器缺陷。棘轮已正确归零（见排期 §5 A3 裁决） |
| 10 | 商业许可阻断：例外条目 `status: void` | `.neotrix/LICENSE-EXCEPTIONS.md` | **已处置（已失效）**（2026-10-21 复核） | 被豁免的那棵 vendored 树 **`apps/neobot-desktop/frontend` 已不存在**（`apps/` 整树随 `d006aff7d` 于 2026-10-15 删除）⇒ 触发条件消失，**不再需要所有者裁决**。实测 `bash plugins/scripts/check-license.sh` ⇒ **rc=0**「clean: 未发现 vendored 树」；全仓 `LICENSE.details` / `VENDOR.md` 均 0 个。⚠️ 残留（**新缺口**）：文件里 ACKNOWLEDGE-2（`:96-98`）仍指向已删除的树，「商用认定下的处置（A/B）」仍写成待办 ⇒ **记录与事实不符**（许可纪律：记录真伪是唯一硬停） |
| 11 | 能力市场无 API/UI；KB namespace/sensitivity → `ring_inner` 结果层门未接 | 多处 | **仍开**（复核于 2026-10-21） | ① **API/CLI 已修**：`GET /v1/capabilities` + `POST /v1/capabilities/invoke`（真执行证据 `config/capability_systems.toml:165`、`docs/sessions/2026-10/handoff-hot-reload-rollback-2026-10-20.md:238-242`）＋ CLI `neotrix capabilities`（`neotrix-core/src/entry/nt_capabilities.rs`）＋ neobot 侧消费者（`crates/neotrix-neobot/src/nt_core.rs:215`）。② **UI 仍缺**：`desktop-ui/parts/05-main-panel.html` 的 5 个 pmode（computer / routine / tasks / changes / settings）里**没有能力市场面板**（`grep -rc capabilit desktop-ui/parts/*.html` 全为 0）。③ **`ring_inner` 结果层门仍未接线**：`InnerVerification` 全仓零消费者（`docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv:365` 判 `design-only`），`retrieval_allowed` 零读点 ⇒ 「KB namespace/sensitivity → 结果层判定」这条通路**不存在**。⛔ 动手前先复现 |
| 12 | UI 门存在既有失败；macOS 截图受屏幕录制权限阻塞（AX 验证可用） | UI 相关 | **已处置（已失效）**（2026-10-21 复核） | ① 老 UI 门族的失败**已修**：`neobot-ui-smoke` 4 项 / `neobot-check-markdown` 11 项于 2026-10-07 修好并 rc=0（`docs/sessions/2026-10/handoff-2026-10-07-debt-refresh-and-sync-fix.md:59-60`）。② 随后整个 `apps/` 树删除 ⇒ 那 15 道门的 subject 不存在 ⇒ **已退役**并写死复活条件（`plugins/scripts/ops/nt_gate_coverage.py:100-114` 一串 `retired(d006aff7d)`）；新 UI 面在 `desktop-ui/`，新门族 `nt_ui_contract.py --check --strict` / `nt_neobot_realprobe.py --selftest` / `nt_neobot_e2e_run.py --selftest` **已接 CI**（`.github/workflows/ci.yml:877,882,887`）。③ **权限阻塞已就地纠正**：`docs/sessions/2026-10/handoff-cdp-wiring-2026-10-17.md:194` 记 2026-10-18 重试 `screencapture -x -o -l 4090` **成功**且采样像素非黑 ⇒「本机截图不可做」只是当日快照；新 e2e 门改走 **AX 树而非截图**（`plugins/scripts/ops/neobot_gui_e2e.sh:10`）。⚠️ 残留**已进台账**：真窗 e2e 余 4 项功能 ⇒ `neobot-desktop-realwindow-e2e`；夜间真跑与 CI 接线 ⇒ `neobot-realwindow-nightly-window` / `neobot-nightly-launchd-schedule` / `neobot-new-gates-ci-wiring` |

## 编译与磁盘（本轮专项）

| # | 事项 | 状态 | 判据 / 备注 |
|---|---|---|---|
| C1 | `target/debug/incremental` 曾占 **14G / 22G（67%）**，是本仓最大的「无界增长文件」 | **已处理** | 删掉回收 14.1G，代价仅 **10.17s 且只重编 1 个 crate**（依赖不重编）。⇒ 这是 `cargo clean` 的正确替代品：`rm -rf target/debug/incremental`。⚠️ 上界：`incremental` 随编辑次数累积，需定期清 |
| C2 | 改 profile / rustflags 后**旧产物不删**，实测同 crate 多个哈希并存（`rand` 17 个、500 个 crate 重名） | 机制已记录 | 指纹失效 ≠ 旧产物删除。⚠️ `cargo-sweep` 按天龄**治不了**（超 1 天仅 9 个文件）⇒ 这类要靠 C1 或 `cargo clean` |
| C3 | `cargo-sweep` 未装 | **有意不装** | crates.io 最新 v0.8.0 **无 release 资产** ⇒ 只能源码编译；且当时 `target` 超 7 天仅 4 文件 ⇒ 回收≈0。等真有陈旧件再装 |
| C4 | `cargo-nextest` 已装但**不采用** | 已实测否决 | `group_contracts::*` **13/13 在 nextest 下失败、`cargo test` 下全绿**。定位：`test_sync_group` 单独跑 PASS、与 12 个兄弟同跑 FAIL ⇒ 测试**共用固定临时目录**，nextest 多进程并行互相踩。属测试写法问题，`cargo test` 保持默认 |
| C5 | lld 替代 ld64 | **已接** `df490a75` | 需 `brew upgrade lld`（22.1.7 → 23.1.2 才可用；22.1.7 报 `libSystem.tbd: unknown architecture: arm64e.x1-macos`）。⚠️ mold 走同源 TAPI 解析器，很可能吃同一刀 |
| C6 | `dev` profile 调试信息过重 | **已修** `df490a75` | 9.7G → 6.8G（−30%）。`[profile.dev] debug = "line-tables-only"` + `[profile.dev.package."*"] debug = 0`。⛔ 已撤回「−45% 编译耗时」：四次 clean 构建 2m55s/3m17s/4m31s/5m14s 不随 debug 递减 ⇒ 本机耗时是噪声，只有体积是确定性的 |

## 本轮新发现（登记备查）

| # | 事项 | 位置 | 判据 |
|---|---|---|---|
| N1 | 集成测试被**禁用**（`.disabled` 后缀，文件有完整文档头 ⇒ 有意为之非垃圾） | `neotrix-core/tests/nt_meta_integration.rs.disabled` | **仍开**（复核于 2026-10-21）：文件**仍在** `.disabled`（`ls` 实测，mtime 2026-10-09）⇒ 47 个 nt_meta ⨯ nt_core 跨模块集成测试**不参与 `cargo test`**。✅ **「为什么禁用」已答**（原待办「启用前需确认为何禁用」已闭环）：2026-10-09 补记的文件头写明理由 = 目录改造前的老架构（改回 `.rs` ⇒ 5 个 `E0432 unresolved import`）＋ 重新启用的 3 条前置（改 import 到现行路径 / 逐个核对签名 / 全绿后再去后缀）。⛔ **缺口在台账**：该文件因从不编译，**不在** `integration-surface-burndown` 的枚举面里 ⇒ 「修 5 处 import + 核对签名 + 去后缀」这条工作**当前无人跟踪** |
| N3 | `nt-core-capability-tree` 3 个文件仍有 48 个装饰性 `⭐`（另一处口径写「77 行」） | `registry.rs` 15 / `node.rs` 27 / `cli.rs` 6 | **已修（原口径）**（2026-10-21 复核）＋ **全仓存量已进台账**：实测 `python3 plugins/scripts/ops/nt_decor_noise.py --scan --root .` ⇒ `registry.rs` **0 处** / `node.rs` **0 处** / `cli.rs` **2 处**（⚠⛔，恰在棘轮清单 `plugins/scripts/decor-noise-baseline.txt` 登记的 2 处之内 ⇒ 未判红，**超过登记数即判红**）；本 crate 现只剩 `market.rs` 27 处（属他窗在途文件）。门已接 **CI + pre-commit**（`.github/workflows/ci.yml:980`、`.githooks/pre-commit:199`）。⚠️ **全仓存量仍开且当前是红的**：本次在工作树实测 **35 个文件**在 FAIL 名单（干净检出 HEAD 的口径见台账：116 个文件）⇒ 台账 `decor-noise-r6-stock-debt`；反射门那一步必须保持 `continue-on-error: true`（台账 `reflex-gate-full-green-then-block`） |
| N5 | **喂料线「最后一公里」窗口饿死**：消费方每轮只读队首 100 行，且**不删不轮转**队列 ⇒ 第 101 行起**永久读不到** | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_ingestion.rs:134`<br>`.../plugins/nt_cross_source.rs:238` | **仍开**（2026-10-29 登记，代码+实跑双证）：两处消费方各写一份 `content.lines().take(100) // 限制每次最多100条`，而**没有任何**把已读行推进/移除的代码 —— 同文件 `:67` 的 `remove_file` 属 `ingest_pending_absorb`（路径 `pending-absorb.json`，:41），**不服务 crawl 队列**（已逐行核对，非推断）。⇒ 实测 `~/.neotrix/crawl_queue.jsonl` 241 行中 **141 行饿死**。门已开：`python3 plugins/scripts/ops/nt_feedline_liveness.py` ⇒ verdict=RED rc=1（A 窗口饥饿 + B 消费者缺位两条红）；自证 15 态含死/活与假绿锁。<br>⚠️ **两处避免的过度声明**（写坏会让下一个 agent 去「修」正确代码）：<br>① **不是**「记忆无界膨胀」——重复读队首确实发生，但 `cocoons.rs:336-348 sync_from_consciousness_counted` 有**按内容的第二道去重闸**（明文「刻意不用 u64 指纹，HashSet<&str> 按 Eq 复核」），且进程内 `memories` 不落 `crystal_state.json`（其字段无 `memories`）⇒ 持久层不累积，**代价是每轮重复解析/重复情感聚合的浪费 + `count` 虚报摄入条数**，不是库爆炸；<br>② **不可**拿 `nodes.url` 覆盖率判「没消费」——首版我这么判过并被自己证伪：消费方 `remember("[url] title")` 写的是**记忆正文**，从不写 `nodes.url`；拿 2026-09-24 **已消费**批次（`crawl_queue.jsonl.consumed-hfpipe`，2031 URL）跑同一 SQL ⇒ **同样 0/2031** ⇒ 「0%」是观测量错。⇒ 门里 D 只作辅助且必须先过对照探针。<br>✅ **修法不在本文件里发明**：仓内已有幂等原语 `remember_with_key`（`consciousness.rs:507`，自述「摄入幂等的唯一入口」，同 key 直接返回既有 id 不覆盖）+ `content_fingerprint`（`nt_essence.rs:223`，纯 FNV-1a，注释明说不用 `DefaultHasher` 因跨进程不稳定）⇒ 缺的只是**游标推进**（记 offset/行数）+ **重复读不重复计 count**。⛔ 本窗未动该 Rust 文件：同目录 7 个 `.rs` 是他窗在途脏改（`git status` 实测），此时起 `cargo check` 会把别人的编译错算到本窗头上 ⇒ 移交时按「定点→最小改→带测」单开 |
| N4 | **clippy 不可当门**：`make clippy`（Makefile:284 `--all-targets --all-features -- -D warnings`）与 CI 同口径 ⇒ neotrix lib **43161 error**（全为既有 pedantic denied 项：must_use ×9102、doc_markdown ×5969、uninlined_format_args ×4574……），结构成因 = `lib.rs` 的 `#![cfg_attr(not(test), deny(warnings))]` + `#![warn(clippy::all, clippy::pedantic)]`（2026-10-08 实测） | 全仓基线 | neobot 侧 `--no-deps --all-targets` **0 error**、本轮文件 0 命中；**neotrix bin 单元因 lib 先败而无法 lint 取证** ⇒「改动行 0 新增」只对 neobot 可证。修法方向：分 crate 收 pedantic deny，不要全仓一把梭。**2026-10-08 P1-4 小切已落**：`lib.rs:21` 支持去掉 `clippy::pedantic` ⇒ clippy error **43161 → 6812**（主余来源：`warn(clippy::all)` 与 workspace `[workspace.lints.clippy]` restriction 桶 `indexing_slicing/string_slice/unwrap_used/expect_used/allow_attributes_without_reason`，被 `lib.rs:22 deny(warnings)` 逐条升级）；**pedantic 只由白名单模块按 `#![warn(clippy::pedantic)]` 开回**，`deny(warnings)` 未放松、`cargo check -p neotrix --bin neotrix` 0 error |

### P1 补充（本轮新发现）
| # | 缺陷 | 位置 | 状态 | 判据 / 备注 |
|---|---|---|---|---|
| 13 | **测试隔离缺陷**：单独跑 PASS、全量跑 FAIL | `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_game.rs::tests::test_constellation_advance` | **已修**（2026-10-21 复核） | 该文件已被重构（改调 `nt_game::evolution::GameEvolutionLoop`），用例改成**每测新建实例 + 看状态不看报告**（`handlers_game.rs:56-71`，`:64` 判 `state().current_constellation - 1`）⇒ 原失败向量（共享实例 + 报告值与状态值不一致）**结构上已消除**；`GameEvolutionLoop` 自身无静态全局（`nt_game/evolution.rs` 内无 `static` / `OnceLock`）。症状不复现的记录证据：2026-10-20 全量 lib 复跑 **14322 passed / 0 failed**（`docs/sessions/2026-10/handoff-jailbreak-taxonomy-2026-10-19.md` §11.7 第二轮）。⚠️ 两点如实说明：① **污染源从未被正式定位**（改的是症状面，不是根因面）；② 本次复核**未跑 cargo**（机器负载高）⇒ 上面的绿证据是**引用**已记录的实跑结果，不是本次复跑；当前 HEAD 的全量绿证据另见台账 `full-lib-green-evidence`（本机被环境挡 5 次） |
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
| 批次 B5 | M-4 影子→active | `fdd17081`：`JudgeLedger` 记 `source`/`outcome` + `record_outcome` 回填。⚠️ **2026-10-21 复核：此依据无法在 HEAD 复核** —— `JudgeLedger` 符号全仓 **0 命中**（`python3 plugins/scripts/ops/rg_reliable.py 'JudgeLedger'` ⇒ hits=1，唯一命中就是本文件这一行）；当前 `neotrix-core/src/l5_cognition/nt_core_gate/nt_judge.rs` 只有 `JudgeRegistry` / `JudgeEntry`（`:528-540`），**没有** `source`/`outcome`/`judged` 字段 ⇒ 本行降级为「**依据不可复核**」，不再充当「已关闭」的硬证据（属「门记录声称已做而实现已不在」的同型问题） |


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

## 2026-10-21 对账记录（本轮）

### 取证口径（先说清「这次是怎么查的」）

- **否定断言一律走可靠探针**：`python3 plugins/scripts/ops/rg_reliable.py '<符号>'`
  （带对照探针 + `git grep` 异源兜底）⇒ 本记录里所有「0 命中」都带 `hits=` 与 `trusted=`。
- **只读命令**：`ls` / `find` / `grep` / `sed` / `git status` /
  `bash plugins/scripts/check-license.sh`（脚本自述只读：`read`/`echo`/`rg`/`awk`/`find`，无写操作）/
  `python3 plugins/scripts/ops/nt_decor_noise.py --scan`（只读扫描）/
  `python3 plugins/scripts/ops/nt_unified_tasks.py` 的**只读解析函数**（用来校验本文件改完后
  清单生成器仍读出 2 条未关闭）。
- **未跑 cargo**（机器负载高）⇒ 凡涉及「测试是否绿」的结论，一律引用**已记录的实跑**
  并注明出处，不写成「本次复跑通过」。
- **不改 Rust 代码、不改 `TODO.yml`**；本轮只改本文件。

### 逐条判定

| 缺陷 | 2026-10-21 判定 | 关键证据 |
|---|---|---|
| P1-3 `capability_invoke` 不执行本体 | **已修** | `nt_agent.rs:3456/3499/3519/3522/3534`；`dispatch.rs:88`；`nt_capabilities.rs:17-22`；ADR 2026-10-09 追认为 B |
| P1-13 测试隔离（单跑 PASS / 全量 FAIL） | **已修** | `handlers_game.rs:56-71`（每测新建实例 + 看状态）；`nt_game/evolution.rs` 无静态全局；2026-10-20 全量 lib 14322/0（记录出处见明细行） |
| P2-10 license 例外 `status: void` | **已处置（已失效）** | `apps/` 整树 2026-10-15 删除 ⇒ 被豁免树不存在；`check-license.sh` rc=0 |
| P2-11 市场无 API/UI + `ring_inner` | **仍开**（API/CLI 两面已齐备） | API/CLI 已有真执行证据；`desktop-ui/parts` 无能力市场面板；`InnerVerification` 零消费者（零消费者台账 2026-10-21 判 design-only） |
| P2-12 UI 门失败 / 截图权限 | **已处置（已失效）** | 老门族 2026-10-07 修好 ⇒ 2026-10-15 随 `apps/` 退役（`nt_gate_coverage.py:100-114`）；权限阻塞 2026-10-18 就地纠正；新门族已接 CI（`ci.yml:877/882/887`） |
| N1 集成测试被禁用 | **仍开** | 文件仍 `.disabled`（`ls` 实测）；禁用理由已写进文件头（2026-10-09）；**台账无人跟踪** |
| N3 残留装饰星号 | **已修（原口径）** | `nt_decor_noise.py --scan`：`registry.rs` 0 处 / `node.rs` 0 处 / `cli.rs` 2 处（恰在棘轮登记数内）；门已接 CI + pre-commit；**全仓存量已进台账** |

### 应迁进 `TODO.yml` 的真实新缺口（4 条；台账由主代理管）

| 建议 id | 标题 | 证据 |
|---|---|---|
| `integration-test-reenable-nt-meta` | 集成测试重新启用：`nt_meta_integration.rs.disabled` 的 5 处 `E0432` import 修复 + 签名核对 + 去后缀 | 文件仍 `.disabled`；文件头自记复现命令与 5 个 `E0432`；`integration-surface-burndown` 枚举的是**已编译**测试面 ⇒ 不覆盖它 |
| `license-exception-stale-record` | `.neotrix/LICENSE-EXCEPTIONS.md` 记录陈旧：ACKNOWLEDG-2 仍指向已删除的 `apps/neobot-desktop/frontend`，「商用处置 A/B」仍写成待办 | `check-license.sh` rc=0 且全仓 0 个 `VENDOR.md`/`LICENSE.details` ⇒ 被豁免树已不存在，记录仍当活账 |
| `capability-market-ui-panel` | 能力市场**桌面 UI 面板**缺失（API/CLI 已齐备，只差 UI） | `desktop-ui/parts/05-main-panel.html` 的 pmode = computer/routine/tasks/changes/settings，无能力市场面板；`grep -rc capabilit desktop-ui/parts/*.html` 全 0 |
| `roadmap-status-column-stale` | 排期真源的 ⬜ 状态列陈旧（`FINAL-ROADMAP-2026-09-29.md` §5） | A4 行的裁决列写「✅ 本轮完成」但状态列仍 ⬜；B5 已由 `fdd17081` 关闭但仍 ⬜；A5 注记称 `visible_to_user` 生产零路径，而 `skill_loader.rs:1019 menu_skills()` 已给出生产路径 |

> 另两条**已进台账、不重复登记**：本轮对账任务本身 = `open-defects-stale-reconcile`；
> 排期文档路径漂移 = `agents-pointer-drift-roadmap-path`（AGENTS.md 已由他窗修好，
> 本文件已同步为 `docs/architecture/misc/roadmap/`）。

### 仍需人裁决的部分

- **P2-10 的历史决定已经消解**（被豁免的树不存在了）⇒ **不再需要所有者裁决**；
  但若日后**重新引入**任何 vendored 树，许可门会重新变红，那时要人签的是
  「新树」的例外，不是本条。
- 排期 §6 的 **3 项需裁决**（mu 署名链 / Aegis 署名 / Aegis 22 个 skill）**依旧没人裁**，
  本轮未触碰。