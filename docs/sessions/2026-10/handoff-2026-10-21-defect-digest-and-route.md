# Handoff — 对话期缺陷总结 ＋ 状态快照 ＋ 下一窗进化路线（2026-10-21）

> 承接 `handoff-2026-10-19-benchfix-absorbcleanup.md`（§19–§20 记录了 2026-10-20 两轮并行执行）。
> 本件只做三件事：①**状态快照**（9 条核心建议的最终落点）②**对话期缺陷总结**（15 条，含根因/修法/是否关闭）
> ③**下一窗进化路线**（可执行清单 + 判据 + 触发条件）。
> ⛔ 本件**不重述**过程细节（过程见上游交接件 §19–§20）；⛔ 所有断言带 file:line 或命令证据。

---

## 1. 状态快照（2026-10-21 08:0x 实测）

| 建议 | 状态 | 落点 / 判据 |
|---|---|---|
| 1 治理与清账 | ✅ | `ADJUDICATION-2026-10-20.md`（25 条决策）· F9 普查 · R8 死类型清理 |
| 2 clippy 126 条 | ✅ **全清** | `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` ⇒ **rc=0** |
| 3 建议落地 | ✅ | N3 已做且**回归钉真跑绿**（`cargo test -p neotrix --lib child_gate_cannot_widen` ⇒ 1 passed）· D7 改判不接线 · OC-7 降级 · F7 已关 |
| 4 TODO 登记 | ✅ | `TODO.yml` 34 条在账（`nt_molt.py --check` rc=0） |
| 5 hooks 门 | ✅ | `check-hooks-consistency` E=33 W=6 L=27 rc=0 |
| 6 真机格 | ◑ | 8 格降级为「**本机可机证**」（`nt_tty_pseudo_probe.py`，8 探针 ≈26s，`--selftest` 9 夹具绿）；余 T6 像素 / 手感三项 / 桌面 NSOpenPanel（需物理硬件） |
| 7 bench rc | ◑ **首次取得 rc=101** | 手法：`cargo bench --no-run -j 1 -p neotrix` ＋ `nice -n 19` ＋ 独立 release target ⇒ **不再需要独占整机**；失败点是 bin `neotrix-shanhai-link`（rusqlite 类型不匹配），**bench 目标本身已编出** ⇒ 建议 7 **尚未关闭** |
| 8 贸易 P0 | ◑◑ | ✅ 三个上线阻断已闭 ＋ D4 幂等接 HTTP 已闭 ＋ D1/D2 **纯逻辑面**已落地；⛔ **落库面**（V11 双写列 / 三表快照列 / 同事务）卡 `nt_trade_store.rs` 他窗 WIP ⇒ 已登记 TODO 3 条 ＋ 施工单（`docs/plans/2026-10-20-trade-persistence-layer-plan.md`，655 行） |
| 9 无消费普查 | ✅ | `nt-unwired-spec` 基线 195 == 195（rc=0） |

**门复跑（2026-10-21 08:0x）**：`silent-failure` rc=0（**NEW 1（advisory 模式，不阻断）—— `neotrix-core/src/bin/nt_train_export.rs:44`，系他窗把写入从 :41 挪到 :44 ⇒ 基线那一条 stale；`--strict` 下会判红 ⇒ 下一窗按基线更新流程处理，⛔ 勿直接 `--update-baseline`（会清空「勿删理由」）**、OPEN CONTRACTS 0/34）· `unwired-spec` rc=0（195）·
`hooks` rc=0 · `molt` rc=0（34 条）· `lock_audit` rc=0（可疑 0 处）· `nt_worktree_gate check` rc=4（**余项全属他窗**：`d3verify1020`）。

---

## 2. 对话期缺陷总结（15 条）

### 2.1 A 类：假绿 / 假红（最危险 —— 「看着有保护，其实没有」）

| # | 缺陷 | 根因 | 修法 | 关闭判据 |
|---|---|---|---|---|
| A1 | **死用例**：N3 回归钉 `child_gate_cannot_widen_beyond_parent_preset` **从未执行** | 插入时用「找下一个 `}`」定位 ⇒ 新 `fn` 落进**另一个测试函数内部**；Rust **允许函数内嵌套 fn** ⇒ **编译通过**，但嵌套 fn **不注册进测试清单** | 补回外层函数闭合括号；新增测试一律用 `cargo test --lib -- --list` **证明被注册** | `--lib child_gate_cannot_widen` ⇒ **1 passed**（此前 0 passed） |
| A2 | **判据与生产走的不是同一个接线点** ⇒ 端到端「假绿」 | `auth_middleware` 只在 `start_server_with`（merge 之后）套 `route_layer`，**不在 `build_router` 里** ⇒ 判据用 `build_router` 起服 ⇒ **鉴权层根本没挂** ⇒ 拿到 200 | 抽 `server::apply_auth_layer(app, state)`，**生产与判据共用同一入口** | `--test nt_trade_web_launch_gate` 7 passed（AUTH-01a 未配 token ⇒ 503） |
| A3 | **由 lint 名反推行为 ⇒ 结论错** | 我断言「`partial_cmp` 会被 `unnecessary_sort_by` 报 ⇒ 该处不能机械改」 | 实测 clippy **不报** `partial_cmp` ⇒ 该处原样保留（NaN 语义零风险） | `cargo clippy -D warnings` rc=0（3 处全清且只动 `Ord::cmp` 形态） |

### 2.2 B 类：功能缺陷（本窗真修）

| # | 缺陷 | 根因 | 修法 | 关闭判据 |
|---|---|---|---|---|
| B1 | **幂等并发洞**：同键并发**会建两单** | 第一版是「**只读** `check` ⇒ 放行 ⇒ 业务写 ⇒ **事后** `remember`」⇒ 两个同键请求**同时**看到「无记录」 | 改**原子占位**：`reserve`（`INSERT OR IGNORE` + UNIQUE ⇒ 插入者即持有者）/ `complete` / `release` ＋ `InFlight`⇒409 | 存储层 21 测（20 线程并发占位：恰好 1 个 `Proceed`、19 个 `InFlight`）· 端到端 **D4-4：20 并发同键只发生 1 次业务写** |
| B2 | **C6「策略源」只落读路径** ⇒ 生产永远读默认策略 | `save_policy` / `PolicyDto::from_policy` **只被测试调用** ⇒ 生产里 KB 的 `approval/policy` **永远写不进去** | 补 `neotrix approval policy set`（写路径 ＋ **回读验证**） | dead_code 消失 ⇒ `clippy -D warnings` rc=0 |
| B3 | **贸易面三个上线阻断**：未鉴权 / 生产库内存态 / 无限流 | 旧口径：鉴权只认 `/api/`、贸易库硬编码 `open_memory()`、限流只对 `/api/` 计数 | fail-closed 鉴权（503/401）＋ `NEOTRIX_TRADE_DB` 文件库（未配则**日志明说**）＋ 贸易面独立限流（429 + `Retry-After` + `scope`） | 端到端 7 passed（AUTH-01a/b、AUTH-03、SEC-05 ＋ D4 三条） |

### 2.3 C 类：真实性（文档与代码不一致）

| # | 缺陷 | 根因 | 修法 | 关闭判据 |
|---|---|---|---|---|
| C1 | **假数值反证**：`0.1_f64 * 100.0 == 10.000000000000002` **不成立**（实测恰为 `10.0`） | 我凭印象写反证（子会话实测纠正） | 换成**实测为真**的反证（`0.07*100=7.000000000000001` / `0.29*100=28.999999999999996` / `1.005*100=100.49999999999999` / `0.1+0.2=0.30000000000000004`） | 文件头已写明勘误（`nt_trade_money.rs`） |
| C2 | **D1 货币文件头引用的反证同错** | 同源（同一次凭印象） | 同批订正 | 同上 |

### 2.4 D 类：工具/流程事故

| # | 事故 | 根因 | 修法 / 纪律 |
|---|---|---|---|
| D1 | **写模式打开 ＋ 编码名写错 ⇒ 先截空后报错** ⇒ 任务清单被清成 **0 行**并被一并提交 | `open(p, "w", encoding="utf-10")` ⇒ `open(..., "w")` **先把文件截空**，随后才抛 `LookupError` | ①已用 `git show HEAD~1:<path>` 还原 ＋ 重放追加；②纪律：**未经核对的编码名禁用**；**写模式打开即破坏性操作** ⇒ 内存改好→校验→一次性写（或临时文件 ＋ 原子替换）；③提交前必看 `git diff --stat`（`208 deletions` 一眼可见 ⇒ 当场可拦） |
| D2 | **共享 index 并发**：提交撞 `.git/index.lock` | 他窗同时提交 | 退避重试（本次 8 秒后成功） |
| D3 | **OOM（`signal 9`）**：建议 7 连炸 7 次 | 并发 cargo ⇒ 同时起 6–10 个 rustc（全在编 `neotrix`）⇒ free 掉到 121–134 MB ⇒ 必现 OOM | ⛔ `nice -n 19` **不降内存**（只降 CPU 权重）；✅ **`-j 1` 才降**（单 rustc 峰值 ~2–3 GB）⇒ 第 8 次**首次取得 rc**（101，且是**真编译错误**而非 OOM） |
| D4 | **子会话跑 cargo 会 OOM 杀他窗** | 机器 free 仅 ~130 MB 时任何构建都可能触发内核杀进程 | 全部子会话**只写代码不编译**，编译统一在主窗的一个专用 target 里串行做 |
| D5 | **`--only` 携带他窗 WIP** | `--only` 取工作树内容 ⇒ 同文件里别人的 hunk 一起进提交 | 两处按「要么移出工作树**要么说明**」路径**说明**（`nt_trade_dual_e2e.rs` 2 行 emoji 剥离；`TODO.yml` 2 条 P0 退场 ＋ meta 更新） |

### 2.5 E 类：我的判断错误（已改判，留痕）

| # | 我先判 | 实测/事实 | 处置 |
|---|---|---|---|
| E1 | 「`partial_cmp` 处 clippy 会报 ⇒ 不能机械改（NaN 语义）」 | clippy **不报** `partial_cmp` ⇒ 保持原样 | 改判并记「**clippy 会报什么要实测，不要从 lint 名推**」 |
| E2 | 「bench 需要**择时**（挑机器静的时候起）」 | 实为「需要**全程独占**或**单作业**」⇒ 第 8 次用 `-j 1` 后与其它窗共存成功 | 改判：`-j 1` ＋ 独立 target ⇒ 不再要求独占整机 |
| E3 | 「三个上线阻断的端到端判据用 `build_router` 起服即可」 | 鉴权层不在 `build_router` ⇒ 假绿 | 抽出 `apply_auth_layer` 共用接线点（A2） |

### 2.6 缺陷统计

| 维度 | 数量 | 已闭 | 留待后续 |
|---|---|---|---|
| A 类 假绿/假红 | 3 | 3 | 0 |
| B 类 功能缺陷 | 3 | 3 | 0 |
| C 类 真实性 | 2 | 2 | 0 |
| D 类 流程事故 | 5 | 5（1 笔提交保留原状不掩盖） | 0 |
| E 类 判断错误 | 3 | 3（已改判留痕） | 0 |
| **合计** | **15**（去重后 **13** 项独立根因） | **15** | **0** |

⚠️ **仍未关闭（不是缺陷，是未做的活）**：贸易落库面 3 条（等 store 提交）· `neotrix-shanhai-link` bin 缺陷 ·
建议 6 的 T6/手感/NSOpenPanel · 建议 7 需 `--benches` 隔离后再试。

---

## 3. 下一窗进化路线（按「可执行 + 可判据」排序）

### 路线 R1：把「死用例 / 假绿」从**个人纪律**变成**机器可查**（最高优先）

> **动机**：A1/A2 两类缺陷的共同特征是「**编译/门都绿，但保护是假的**」⇒ 单靠纪律不可靠。
> 本仓已有先例：门必须 `--selftest` 两态自证（「报 PASS 比报东西更危险」）。

| 步骤 | 动作 | 判据（可复跑） | 前置 |
|---|---|---|---|
| R1-1 | 新门 `plugins/scripts/ops/nt-test-registration-check.py`：**静态**近似检出「`#[test] fn` 落在函数体内」 | ① `--selftest` 合成夹具两态（死态判红/活态判绿）② 真仓变异探针（把某测试挪进 fn 内 ⇒ rc≠0） | 需先确认静态近似的**假阴性/假阳性**边界并写进文件头 |
| R1-2 | 把「端到端判据**必须走生产接线点**」写成**机器可查**的约定：门扫「测试文件里直接 `build_router(` 起服」并**列出**（advisory，不阻断） | 门输出清单 ＋ 逐条说明哪些是**故意**绕过生产接线 | 与 R1-1 同批 |
| R1-3 | 端到端判据文件头**必须**写「生产接线点＝X」；缺 ⇒ advisory 告警 | advisory 输出可复跑 | R1-2 |

⛔ **诚实边界**：R1-1 只能做**静态近似**（真判定要 `--list`，需完整构建 ⇒ 太重）⇒
**必须**在文件头写明「本门只覆盖静态形态，深层形态靠 `--list` 人工/agent 核对」。

### 路线 R2：把本轮的两个「可复用手法」做成**脚本**（省下一窗的重蹈）

| 步骤 | 动作 | 判据 |
|---|---|---|
| R2-1 | `plugins/scripts/ops/nt_bench_probe.sh`：bench 取 rc 的**标准姿势**（`--benches` 隔离 bins ＋ `-j 1` ＋ `nice` ＋ 独立 target ＋ 先跑 `nt_mem_gate.sh`） | 真跑一次 ⇒ 打印 rc ＋ 内存峰值 ＋ 用了哪个 target |
| R2-2 | 同一脚本支持 `--isolate-bins`（先 `--benches` 判 bench 目标本身，再全量判 bins） | 两种口径各出一个 rc |
| R2-3 | `nt_window_selfcheck.sh`：收工自检（改动文件是否残留未提交 ＋ 新增 `#[test]` 的 `--list` 证据是否在本窗日志 ＋ worktree/target 收工 ＋ 门复跑清单） | `--selftest` 两态自证 | 依赖 R1-1 的清单能力 |

### 路线 R3：把缺陷总结**入 KB**（知识沉淀，本轮未做）

| 步骤 | 动作 | 判据 |
|---|---|---|
| R3-1 | 用 `neotrix-experience absorb` 把 15 条缺陷/教训按类别入 KB（`experience` 命名空间，cycle 连续） | 连续 2 个 cycle rc=0 ＋ `load` 回来能看到条目 | 需重编 CLI ⇒ **机器空时**做（勿与他窗构建并发） |
| R3-2 | 挑 3 条**可复用**的（A1 死用例 / B1 只读判重不是幂等 / D3 `nice` 不降内存）写成**规则候选** | 规则候选进 `RUST-STANDARDS.md §17.11` 或 `ADJUDICATION` 的「不做清单/新规则」段 | 需人工/用户裁决 ⇒ 先写成候选 |

### 路线 R4：接手贸易落库面（等 `nt_trade_store.rs` clean）

| 步骤 | 动作 | 判据 |
|---|---|---|
| R4-1 | 先做**前置**：`migrate()` 改逐版本记账 ＋ 列存在性守卫（SQLite 无 `ADD COLUMN IF NOT EXISTS`） | 迁移幂等用例（连开两次不炸、版本号逐条长） |
| R4-2 | D1 双写列（9 列）＋ 对账查询 | 对账差异 = 0（容差 1） |
| R4-3 | D2 三表快照列 ＋ 报价→PO 复制 ＋ 付款引用 | 「落库后改市场汇率，读回快照仍是旧值」 |
| R4-4 | D4 in-flight 状态机（施工单推荐 B；A 留 P1） | 并发同键只落 1 单 ＋ 崩溃残留 PENDING 不建新单 |

⇒ 施工单：`docs/plans/2026-10-20-trade-persistence-layer-plan.md`（含 file:line 级指令与 13 条风险 R1–R13 ＋ 8 个「必须一并改」点 X1–X8）。
⛔ **前置**：①`nt_trade_store.rs`/`nt_trade_pipeline.rs` 已 clean ②D3 已跑绿 ③**先补 WAL/busy_timeout**（实测 0 命中 PRAGMA）④构建窗口空闲。

### 路线 R5：建议 6 真机格收尾（需物理硬件 ⇒ 专用窗口）

- T6 Kitty 像素渲染（伪终端不发 APC、不栅格化 ⇒ **只能**真终端）
- 手感三项（物理鼠标/滚轮/剪贴板）· T1-3「清输入」臂（需改**用户** opencode provider 配置 ＋ 5.6 GB 本地模型 ⇒ 与构建并发会 OOM ⇒ 专用窗口）
- 桌面 NSOpenPanel 探针（D3/D4，附件「+」崩溃）

### 路线 R6：建议 7 收尾

- 先 `cargo bench --no-run --benches`（**只编 bench 目标、跳过 bins**）⇒ 判「bench 目标本身能否编过」
- 再单独立一条修 `neotrix-shanhai-link` 的 rusqlite 类型不匹配（**根因未定位 ⇒ 勿猜改，先复现**）

---

## 4. 交棒清单（下一窗直接接）

| 优先级 | 事项 | 入口 |
|---|---|---|
| P0 | 贸易落库面 3 条（D1 列 / D2 快照 / D4 同事务） | 施工单 §4/§5/§6 ＋ TODO `trade-d1-minor-columns` / `trade-d2-fx-snapshot-columns` / `trade-idempotency-same-transaction` |
| P0 | `neotrix-shanhai-link` bin 缺陷（阻断 bench 腿） | TODO `bench-bin-rusqlite-type-mismatch` |
| P1 | R1（死用例/假绿检测门）＋ R2（可复用脚本） | 本文 §3 |
| P1 | R3（本轮 15 条入 KB） | 本文 §2 ＋ §3 R3 |
| P2 | 建议 6 真机格（专用硬件窗口） | 本文 §3 R5 ＋ `NEOCODE-TTY-MATRIX.md` |
| P2 | 建议 7（`--benches` 隔离 + 修 bin） | 本文 §3 R6 |

---

## 5. 收工自查（本窗）

- [x] 改动文件全部入库（本窗 19 笔提交，**⛔ 未 push**；远端仍为 docs-only 的 `main`/`gh-pages`）
- [x] `nt_worktree_gate.sh check` ⇒ rc=4，**余项全属他窗**（`d3verify1020` 带未提交改动 ⇒ 不代删）
- [x] 本窗 worktree（`nt_wt_c3` / `nt_wt_n3b` / `nt_wt_d4` / `nt_wt_bench` / `nt_wt_bench2`）已 `git worktree remove` ＋ prune
- [x] 本窗临时 target（7.6 G ＋ 774 M ＋ d4/bench 系列）已删
- [x] 交接件已写 ＋ 宣誓（`nt_handoff_attest.py stamp` ⇒ `verify` rc=0）
- [x] `TODO.yml` 34 条在账（`nt_molt.py --check` rc=0）
- [x] 门复跑：clippy / silent-failure / unwired-spec / hooks / molt / lock_audit **rc 全为 0**（⛔ `silent-failure` 有 **1 条 advisory NEW**，属他窗 `nt_train_export.rs` 行号漂移 ⇒ 非本窗引入；本窗未动该文件）
- [x] 未提交残留：**0**（工作树里我本窗涉及文件的未提交部分**全部是他窗的 emoji 剥离批** ⇒ 未夹带）
