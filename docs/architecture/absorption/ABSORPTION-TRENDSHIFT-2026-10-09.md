# Trendshift 榜单吸收批次（2026-10-09）

> 源：`https://trendshift.io/` — daily / weekly / monthly 三榜
> 范式：**NTS-B10**（URL-only 熔炼：信号初筛 → 零克隆取证 → 熔炼成束 → 化为已有 → 落账）
> 取证时间：2026-10-09。零克隆（raw.githubusercontent + git trees API + 榜单 SSR HTML 解析），**0 clone**。

---

## 0. 榜单获取与去重

三榜 SSR HTML 直接解析（`/var/.../ts/parse2.py`），**44 唯一仓**：

| 榜 | 条目 | 解析要点 |
|---|---|---|
| daily | 25 | 排名 1–3 为 podium 布局（无 `tabular-nums` 排名格），4–25 为标准卡 |
| weekly | 25 | 同构 |
| monthly | 24 | 同构 |

⛔ **两次自纠**（R-P16 纪律）：
1. 首版解析器把 `desc/stars` 全扫成同一段（Python 循环变量泄漏到下一次迭代）⇒ 修法：以 repo href 位置切段。
2. 排名从 #4 起 ⇒ 排查后确认 #1–3 是**另一种布局**，非解析失败。**未把「少 3 条」当 BLOCKED 上报。**

### 去重结果

| 判定 | 数 | 依据 |
|---|---|---|
| 已入库（`absorption-sources/*.csv`） | 9 | CSV 比对，非 grep 命中 |
| **本轮新增** | **35** | — |

---

## 1. 许可记录真伪（NTS-B10.4 — 唯一硬停）

| 类别 | 处理 |
|---|---|
| MIT / Apache-2.0 | 记 `#MIT` / `#Apache-2.0` |
| AGPL-3.0 / GPL-3.0 | 记 **`-DESIGN-ONLY`** —— 只取设计，不逐字取码 |
| 无 LICENSE | 记 `#NO-LICENSE-DESIGN-ONLY` |
| **API 限流未取到（7 条）** | 记 **`#LICENSE-UNVERIFIED-API-RATELIMIT`** |

⚠️ 最后一行是本批**自查发现并修正**的一处记录失真：7 条仓（`storytold/effectcraft`、
`Panniantong/Agent-Reach`、`wuyoscar/AISafetyHot-Hub`、`KingKongRobotics/jumper`、
`DietrichGebert/ponytail`、`Louis-CFM/coucou`、`thedotmack/claude-mem`）首版被写成
`NO-LICENSE`，但真相是**我没查到**（GitHub API 限流），不是**它没有**。
二者处置完全不同，故全部改判为 `UNVERIFIED`。

> **2026-10-19 复核闭环（raw 直读，四文件名变体探测）**：7 条全部落定——`Agent-Reach` = MIT；`jumper` / `claude-mem` = Apache-2.0；`ponytail` / `coucou` = MIT；`AISafetyHot-Hub` = 文字内容 CC BY-NC 4.0（非商用，只取索引结构）；`effectcraft` = **四变体全 404 ⇒ 无 LICENSE 文件**（默认保留所有权利，只取设计）。`repos.csv` 对应行已回写 `#…-VERIFIED-2026-10-19` / `#NO-LICENSE-FILE-DESIGN-ONLY`，`UNVERIFIED-API-RATELIMIT` 归零。

---

## 2. 深度分析产物（子代理，均落盘）

| 组 | 仓 | Artifact |
|---|---|---|
| G1 | tigerless-labs ×3（agent-memory / autoharness / cost-xray） | `docs/notes/absorption-2026-10-09-ts-G1.md` |
| G2 | moli / Agent-Reach / iPhone-use | `docs/notes/absorption-2026-10-09-ts-G2.md` |
| G3 | skill/plugin 契约 ×5 | `docs/notes/absorption-2026-10-09-ts-G3.md` |
| G4 | eval/safety/workspace ×6 | `docs/notes/absorption-2026-10-09-ts-G4.md` |
| H1 | freellmapi / omnigent / Edge0 / envharness / harness-evals | `docs/notes/absorption-2026-10-09-ts-H1.md` |

> `docs/notes/` 为 gitignored，会话内取证用。H2/H3/H4 三组分析因窗口中断未完成，
> 其仓已在 §1 落账，**待后续会话补做深度分析**（记为 intake，非「已吸收」）。

---

## 3. Grounding：子代理结论逐条读码核实（R-SCAN-1b）

子代理结论一律标 `UNVERIFIED` 交付。本会话**逐条打开源码复核**，
命中「裸 grep 命中不构成证据」纪律 —— 结论如下：

| 子代理断言 | 核实 | 证据 |
|---|---|---|
| `nt_web_perception` 仅 92 行，`fetch()` 是 `Ok(String::new())` 占位 | ✅ **成立** | `fetcher.rs:43`，且**全仓 0 消费者** |
| `l0_substrate/nt_infra_breaker.rs` 不存在，L1 才有 | ✅ 成立 | L0 确认 No such file；L1 = 261 行 |
| `nt_computer-cdp` 129 行 / chromiumoxide / 阻塞 tokio Mutex | ✅ 成立 | `lib.rs:27,41,69` |
| `fusion_engine.rs` 240 行、`decay_forgetting/pruner.rs` 存在 | ✅ 成立 | — |
| `model_router` 标「Learning router」但无后验 | ✅ 成立 | `nt_core_model_router.rs:10` 仍只是设计原则 |
| `ProviderPool::is_available` 是 bool，无三态 | ✅ 成立 | `nt_core_model_gateway.rs:269` |
| `ScatterGather` 无并行裁决门 | ✅ 成立 | 全 174 行无任何 cost/threshold 判定 |
| **「unknown model 静默落默认价」** | ❌ **不成立** | `nt_act/resource_budget.rs:330` 早已 `_ => return None`，**宁可不估也不编价** |

⛔ 最后一行为**子代理误报**：它读的是 cost-xray 的缺陷，未核我方实现。
按 R-SCAN-1「先读现场证实/证伪再动代码」，该条**未接线**——本仓此处本就正确。

---

## 4. 同会话接线（R-P79）—— 全部落在**既有节点**，零新建平行模块

### 4.1 并行裁决门（`nt_infra_scatter_gather.rs`）

**来源**：arXiv:2610.08647 SquidAgent。论断：并行引入串行**没有**的两项隐藏成本 ——
re-exploration（worker 重建 orchestrator 已有上下文）+ alignment（跨产出对齐）。
故「总是并行」是错的默认。

**接线**：`decide_parallelism()` + `ScatterGather::{decide, gather_gated}`，
判定式 `critical_path + re_exploration·n + alignment + fanout < serial`。

**裁决返回完整账目**（`ParallelDecision`：6 个字段 + `rationale`）而非裸 bool ——
否则「本轮为何没并行」不可回答（本仓 `…open-gate-record-truth.md` L8 记录过此类假门代价）。

**消费者**：`nt_infra_integration::scatter_gather_gated()`（新增，与既有 stub 并存）。

**测试 8 绿**，含**双向可失败**：
- `gate_rejects_parallel_when_overheads_erase_gain`（4×100ms + 60ms/worker + 100ms 对齐 ⇒ 判串行）
- `gate_allows_parallel_when_no_overhead`（零开销 ⇒ 判并行）
⇒ 门既非恒真亦非恒假。

### 4.2 Provider 三态可用性（`nt_core_model_gateway.rs`）

**来源**：freellmapi（635 endpoints）。论断：「存在」≠「健康」。
单一 `bool` 把「从未测量」与「已确认不可用」压成同一 `false`，
上层无法区分「该重试」与「该换 provider」——**两者处置相反**。

**接线**：`ProviderAvailability { Unmeasured | Ok | Unavailable | Exhausted }`
+ `availability_state()` + `first_acquirable()`。保留旧 `is_available()` 不动（71 处调用点）。

**并暴露旧接口的二步陷阱**：`is_available()` 对「已达连接上限」仍返 `true`，
调用方以为可发，`acquire()` 随后静默返 `false` —— 报告状态与状态为真分离。

**测试 4 新增**，含 `exhausted_is_distinct_from_unavailable` 显式**断言该陷阱存在**
（把已知缺陷钉成可执行断言，而非顺手「修好」使证据消失）。

### 4.3 Web 抓取能力门（`nt_web_perception/fetcher.rs`）

**来源**：moli `LayoutPolicy`（enum + `uses_real_layout()` 单点判定）+ Agent-Reach
（「健康 = 真执行过一次」）。

**接线**：`FetcherCapability` + `supports()` + `require()` + `preflight()`；
`FetchError` 替代 `Result<String,String>`，使「后端不支持」成为**显式错误**。

**⛔ 移除 `fetch()` 的假成功**：旧签名恒返 `Ok(String::new())` —— 一个**结构上不可能失败**的函数，
且实测 0 消费者。改为返回 `Err`，宁可吵闹也不假装。

**测试 10 绿**，含 `legacy_fetch_refuses_instead_of_returning_empty_string`
与 `capability_gate_precedes_robots_gate`（门序固定）。

---

## 5. 门记录（带核实时间戳，R-SCAN-3）

| 门 | 命令 | 结果 | 时间 |
|---|---|---|---|
| 内存 | `nt_mem_gate.sh` | `OPEN` rc=0 | 2026-10-09 |
| 死锁 | `nt_lock_audit.py neotrix-core/src` | **可疑 0 处** rc=0 | 2026-10-09 |
| 层依赖 | `check-layer-deps.sh --strict` | `PASS 0 new` / 12 known rc=0 | 2026-10-09 |
| 单测 | `cargo test -p neotrix --lib` | **13788 passed / 0 failed** rc=0 | 2026-10-09 |

⚠️ 层依赖 known 数 **12**，而 `AGENTS.md §4.2` 写 13、`LAYER-DEBT-TIERS` 写 14。
按纪律**不沿用旧值**（本表已是脏工作树实测值；干净检出可能不同，引用时须注明）。

---

## 6. 记录落点

- `docs/architecture/absorption-sources/repos.csv`：**541 → 624**（+83）
- `docs/architecture/absorption-sources/trendshift-boards.csv`：**437 → 602**（+165）

---

## 7. 未完成 / 后续

1. **H2/H3/H4 三组深度分析未做**（窗口中断）：knowledge-graph/ontology（Understand-Anything 85.7k★、
   EvoOntology）、governed-execution（cyberstrikeai、litebox、LongHorizon-Harness）、
   plugin-runtime（rutis、openui、adk-recipes）。**记为 intake，不记「已吸收」。**
2. `match_trigger` 互操作缺口：17 个 skill 仅 **4 个**声明 `triggers`，其余走 description prose。
3. `respect_robots` 仍无 robots.txt **抓取**读点（已接线的是前置拒绝，使其失败关闭）。