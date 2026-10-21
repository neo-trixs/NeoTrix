# 交接件 · 核心建议 R1–R7 并行执行（2026-10-21）

> 前序：批次 23 熔炼的 7 条核心建议（`docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md` §6）。
> 本轮 = 把它们真正落地。分工原则：**按文件分区**（共享工作树下按建议分区必然撞车），
> 共享台账（TODO.yml）由主代理单写。

## 1. 会话标识

- 窗口：opencode 会话 `ses_ea2ba3a2cffeE5KRkQIH2lCwca`（无 tty 编号）
- 分支：`feat/multi-agent-absorb-2026-10-08`（本地分支，⛔ 不推 GitHub）
- 时间：2026-10-21（`date` 实测为准，填表时现取）

## 2. 目标

> 用户指令「执行核心建议」⇒ 「并行执行后续所有任务」⇒ 把 R1–R7 拆成**文件互斥**的并行子代理批次，
> 每条都要有**可验证证据**（含变异见红），本窗统一提交与统一落账。

## 3. 文件分区（互斥，防撞车）

| 建议 | 负责文件（唯一归属） | 状态 |
|---|---|---|
| R1 审批回合级屏障 | `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs`（+ 允许同目录新文件 `nt_loop_barrier.rs`） | 子代理执行中 |
| R3 指纹复核接线 | `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs` | 子代理执行中 |
| R4 浏览器动作空间表内下标 | `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/{nt_snapshot.rs,types.rs}` + 新清单文档 | 子代理执行中 |
| R6 投机解码标 design-only | `neotrix-core/src/l1_action/nt_io/nt_io_inference/speculative_decoding.rs` | 子代理执行中 |
| R7 密钥运行期不可见（第一步） | `crates/neotrix-neobot/src/nt_provider.rs`（+ 允许新文件 `nt_secret_handle.rs`） | 子代理执行中 |
| R2 抓取链逐跳复核重定向 | `crates/neotrix-neobot/src/nt_web.rs` | **降级**（他窗 WIP，约 20h 未提交） |
| R5 记忆索引注入 | 定义文件 `nt_mind/nt_mind/experience_tree/mod.rs` + 注册点 `nt_mind_background_loop/run.rs` | **降级**（四条硬因，见 §5） |

## 4. 降级项的取证（不是「没做」，是「做不了」）

### 4.1 R2 —— `crates/neotrix-neobot/src/nt_web.rs`

- 他窗未提交改动仍在（`git status --porcelain` ⇒ ` M`；mtime 2026-10-20 20:52，约 20h 未提交）。
- 本仓纪律：改别人在途的文件 ⇒ 归属不可判定 ⇒ **不碰**。
- 复用线索（留给下一窗）：core 侧已有可复用实现
  `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_http.rs:140 resolve_redirects_safely`；
  neobot 侧可复用本窗已落地的 `crates/neotrix-neobot/src/nt_base_url_guard.rs::classify_base_url`
  （逐跳对 `Location` 头重判，不必引入 core 依赖）。

### 4.2 R5 —— 记忆索引注入

四条硬因（任一条都足以降级）：

1. **定义文件在他窗 WIP 里**：`neotrix-core/src/l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs`
   未提交改动 **171 insertions / 96 deletions**（他窗在途）⇒ 禁碰。
2. **注册点也在他窗 WIP 里**：`nt_mind_background_loop/run.rs`（` M`，mtime 12:04）⇒ 禁碰。
3. **新类型无处安放**：`SessionStartHook` 在全仓**不存在**（`rg -n "SessionStartHook|struct SessionStart"` 零命中，
   只有 `SessionEndHook`）⇒ 要加新 hook 必须在父模块 `mod.rs` 里加 `mod` 声明 ⇒ 撞 1。
4. **消费端无依赖路径**：`crates/neotrix-neobot/Cargo.toml` **不依赖** `neotrix-core`
   （`grep neotrix-core` 只命中注释行；`rg experience_tree crates/neotrix-neobot/src` 零命中）⇒ neobot 侧接不上。

**已核实可安全做的部分**：`hub()` 的签名在 HEAD 与他窗 WIP 中**完全一致**
（`pub fn hub(&self) -> Result<Option<serde_json::Value>, String>`）⇒ 他窗 WIP 收敛后，
消费端接线可按该签名实现而不依赖未提交代码。

**本轮补充取证（第二遍探查，缩小了下一窗的搜索面）**：

5. **模块声明面全在他窗 WIP**：`nt_mind/mod.rs`（` M`）、`nt_mind_background_loop/mod.rs`（` M`）、
   `l1_action/mod.rs`（` M`）、`nt_io_agent_loop/mod.rs`（` M`）⇒ 新增任何模块都要碰其中之一。
6. **唯一干净的面是 `nt_loop_types.rs`**（`AgentLoop` 结构体所在，12:35 未动），
   但 `AgentLoop` **当前没有 KnowledgeBase 句柄** ⇒ 要读 `experience/hub` 就得先给 L1 一个 KB 入口，
   而 L1 的合法通道 `l1_action/nt_action_facade.rs` **本身也在他窗 WIP**（` M`，15:55）。
7. **`ExperienceEngine` 全仓零构造点**（`rg -n "ExperienceEngine::new"` 零命中）⇒
   任何 `hub()` 读者要么自己构造引擎，要么绕开引擎直接读 KB 的 `experience/hub` 键
   （L1 facade 已转发 `KnowledgeBase`，但该 facade 正在被改）。

**下一窗的接线前置条件（按序）**：

- 前置 1：上述 6 个 WIP 面全部回到干净态（他窗提交完成）；
- 前置 2：选**读 KB 键**的路（`kb.kv_get("experience","hub")`）而不是构造 `ExperienceEngine` ——
  后者要解决零构造点问题，成本高一档；
- 前置 3：在 `nt_loop_types.rs` 侧拿到 KB 句柄（facade 干净后从 `nt_action_facade` 转发），
  在 `AgentLoop` 构造时抽出**紧凑索引**（cycle 列表 + route 关键词，控制在几百字内）注入上下文；
- 前置 4：**有用性计量**（回传通道，报告估 150+ 行）**另立一条**，不要和索引注入混做；
- 前置 5：接线后必须证明「不是零读点」——`rg` 出**生产调用方**，并在文档里写明索引内容与体量上限。

## 5. 本轮落地结果（**实测自工作树**，非转述子代理报告）

> 取证方式：`git diff` 逐文件读落地形态 + 无截断 `rg` 复核调用点；
> 编译与测试证据见 §6（由后台 cargo 任务实跑产出）。

| 建议 | 落地形态（实测） | 剩余缺口 |
|---|---|---|
| **R1** 审批回合级屏障 | `nt_loop_core.rs`：新增 `const APPROVAL_BARRIER_SKIP_MESSAGE`（占位文案）+ 工具循环内局部 `approval_barrier` 标志；一次拒绝后**后续兄弟 tool 不执行、不再触发审批**，并逐个补 Tool 占位消息保 API 配对；测试 `nt_loop_core.rs:608 test_approval_barrier_skips_sibling_tool_in_same_turn` | 无（验收语义已满足） |
| **R2** 逐跳重定向复核 | 新增 `crates/neotrix-neobot/src/nt_redirect_guard.rs`（14 测试，纯函数：Location 判定 + 跳数 + 相对地址解析）；`nt_http_engine.rs`：**关掉** ureq 自动重定向（`.redirects(0)`）+ 收到 3xx 取 `Location` **重新过 `classify_base_url`** 再跟；跟随时**不带 Authorization**；3 测试 | **`nt_web.rs:63` 的 `agent_for` 那一面仍在**（他窗未提交 WIP，禁碰）⇒ 该条目**不退役**，改为部分完成 |
| **R3** 指纹复核接线 | `nt_loop_step.rs`：`guard.approve(&pending.id)` ⇒ `guard.approve_if_unchanged(pending_id, presented)`（复核「即将执行的那一份」）；失败**一律朝严格方向**（指纹不符 / id 不存在 / 已决策过 = 这次批准不成立）；错误消息**只带 12 位指纹摘要**，不带正文/命令/密钥；3 测试 | 无（`approve_if_unchanged` 有了真实生产调用方） |
| **R4** 浏览器表内下标 | 新增清单 `docs/architecture/BROWSER-ACTION-SPACE-INVENTORY-2026-10-21.md`（231 非空行，逐条动作标本地判据覆盖度 + 批次建议）；`nt_snapshot.rs` 补 `resolve()` **未知 id 明确 Err**（原为回显）；4 测试 | 动作空间**全面下标化**未做（清单已分批）⇒ 条目**不退役** |
| **R6** 投机解码标 design-only | `speculative_decoding.rs` +77 行**全注释**（模块文档含 design-only 理由/接线前置条件/成本/上游出处）+ 4 处入口「当前无生产调用方」提示；`inference_runtime.rs` +2 行标注 `RuntimeConfig.speculative_decoding` 是**死字段**（置 true 不产生行为）；变异证据：剥离标注 ⇒ `rg -c "design-only"` 6→**0**（rc=1 判红）⇒ 还原 sha256 一致 | 无（按纪律「要么接线要么标 design-only」已满足） |
| **R7** 密钥运行期不可见 | `nt_provider.rs` 新增 `SecretHandle`：`Debug` 恒输出 `SecretHandle(***)`；明文只经 `expose_secret()` / `with_secret()` 显式消费；错误消息禁拼明文；4 测试 | **跨 crate 边界未过**：调用方在 `neotrix-core` 的路径本窗未动（另有子代理在改 core）⇒ 条目**不退役**，记剩余缺口 |
| **R2/R5/R4 之外的降级** | **R5** 四条硬因（见 §4.2）⇒ 不接 | — |

### 5.1 门与 CI 的两处补强（据非作者读证伪）

- **G4b 新判据**：G4 原本只搜字面量 `INSERT INTO providers`，**看不见 `INSERT OR IGNORE INTO providers`**
  （今天在内置端点自举处，硬编码回环常量，无实际绕过，但门在它声称守的不变式上有盲区）。
  ⇒ 新增 **G4b**：OR IGNORE 出现点必须在**允许清单**内，且该语句附近必须是**字面回环常量**
  （`http://127.0.0.1`）⇒ 不可被变量/配置替换。门现为 **6/6**。
  **新判据的变异证据（必红）**：夹具3 把种子 URL 换成 `http://10.1.2.3:3000/v1` ⇒ 判红于 G4b；
  夹具4 新增一处不在允许清单的 OR IGNORE 写入 ⇒ 判红于 G4b；夹具1 全绿、夹具2 判红于 G2。
  ⇒ `--selftest` **4/4 通过**（两死两活都在）。
- **CI 接线**：该门此前**未被任何 CI / pre-commit 消费** ⇒ 「绿色≠有效」的第三条缺失。
  ⇒ 已在 `.github/workflows/ci.yml` 的 `security-wiring` job 追加一步（只跑 `--selftest`，不跑 cargo）；
  该文件本窗开工时**干净**（`git status --porcelain` 空），只做**追加**，未改既有 job。

### 5.2 审计对本窗自身的三处证伪（已据证纠正，不删原判）

1. 交接件里的 `git log -S` 证据行**复现不出来**（裸串搜索实跑 4~5 条，含别窗文档的「提及」）⇒ 已改为**路径限定**版（唯一命中 `eded7491d`），并写明两者差异与原因。
2. 批次 23 报告**内部两套数字**（§5.2 13/2/95 vs §8 11/1/94）⇒ §8 已改为 13/2/95 并注明「第一批 11/1 + 第二批 2/1」。
3. 交接件里给接手方的**抽审命令口径错**（`… | grep -v evidence_ledger/mod.rs` 应零命中，实跑 4 条）⇒ 已改写为「按 `.rs` 源文件无截断枚举 + 逐条归类」。

### 5.3 最后审计：本窗**亲自读码**查出的协议面缺陷（已修 4 处）

**现象**：`Message::tool` 的签名是 `tool(tool_call_id, content)`（唯一真源
`crates/neotrix-types/src/llm_types.rs:189`；类型链 `nt_io_provider::types` → `common::types` →
`nt_io_llm` → `neotrix_types::llm_types`），但 `nt_loop_core.rs` 既有三处写成了
`Message::tool(&history_content, &call.id)` ⇒ **内容进了 `tool_call_id` 字段、id 进了 `content` 字段**。

**为什么是缺陷（不是风格问题）**：下游 `nt_io_provider/openai/openai.rs:349-350` 直接
`msg["tool_call_id"] = m.tool_call_id` ⇒ 发给上游的 `tool_call_id` 会是**工具输出文本**，
与 assistant 的 tool_call id **配不上** ⇒ 请求被上游拒收。
同仓 `nt_io_neocodex/agent/nt_agent_exec.rs:3` 记过**同类修复**（2026-10-21，两处），
**本文件当时漏了** ⇒ 属「修过一处、漏了另一处」的家族。

**为什么测试没抓到**：R1 子代理的新测试只断言了**被跳过**那条（它自己写的路径，序正确），
**被拒**那条走的正是反序的既有行 ⇒ 无断言覆盖。

**处置**：本窗修三处（`nt_loop_core.rs` 的 231/414/453 行）+ 在 R1 测试里补断言
（被拒那条的 `tool_call_id` 必须是 `call_1`，且 `content` 不得混入 id）⇒ **反序回退即转红**。

**追加（第 4 处，R1 子代理收尾时报告）**：`nt_loop_step.rs:408`（`execute_tools` 回填 Tool 消息处）
也是反序 ⇒ 本窗一并修掉（提交 `abd347ac2`）。**全仓再扫 content-first 形态**：只剩
`nt_agent_exec.rs:1040` 与 `:1091` 两处，**在他窗未提交 WIP 里** ⇒ 按归属约定不碰，已在 TODO 登记
（连同「这两处的断言需要 LLM mock」这一前置条件写清楚 ⇒ 下一窗可直接接）。

> 方法论落点：**「同类修复」不能只按文件记，要按「协议序」记** ——
> `Message::tool` 的参数序是**协议**（进 JSON 的字段名），凡是构造该消息的地方都属于同一个协议面。
> 修一处不修另一处，等于把 bug 挪了位置。

## 6. 收工自查

### 6.1 验证证据（分「已确认」与「待回报」两档，**不混写**）

| 项 | 环境 | 结果 | 证据来源 |
|---|---|---|---|
| **R2** 逐跳重定向 | 隔离 worktree（`git worktree add --detach HEAD`）+ 独立 target dir | **18 passed / 0 failed**（14 纯函数 + 3 引擎级 + 1）；另 `nt_http_engine::tests::` 全档 **45 passed**（无回归） | 子代理 R2 实测；受测副本与主树**逐字节一致**（双向 diff 确认） |
| **R2 变异** | 同上 | 去掉「对 Location 重过 `classify_base_url`」⇒ **8 项转红**；错误串显示引擎**真的去连了** `http://169.254.169.254/latest/meta-data/` ⇒ **洞是真的，守卫就是拦住它的东西** | 同上（探针只在隔离树内，还原后 sha256 一致） |
| **R7** 密钥句柄 | 干净检出 + 独立 target | **16 passed / 0 failed** | 子代理 R7 实测 |
| **R7 变异** | 同上 | 去掉脱敏 ⇒ **3 项转红**，输出打印 `SecretHandle(sk-neobot-secret-sample-0123456789)` ⇒ 泄密被当场抓住 | 同上（探针只在隔离树内） |
| **R6** 投机解码 | 纯注释改动 | 剥离 design-only 标注 ⇒ `rg -c "design-only"` **6→0**（rc=1 判红）⇒ 还原 sha256 一致 | 子代理 R6 实测；按纪律纯注释不跑 cargo |
| **守卫门** | 共享树（只读判据） | **6/6 判据 PASS**；`--selftest` **4/4**（夹具1 绿 / 夹具2 红于 G2 / 夹具3 红于 G4b / 夹具4 红于 G4b） | 本窗实跑 |
| **R3** 指纹复核接线 | 干净检出（HEAD `ecace1fab`，含本窗提交 `717fd06da`） | **3 passed / 0 failed**（`agentloop_approval_fingerprint` 三条：同内容放行 / 指纹不符⇒拒执行且无账本 / 生产路径进账本）；**变异见红**：把生产路径退回 `guard.approve(pending_id)` ⇒ **只有「指纹不符」那条转红**（另两条仍绿 ⇒ 测试确实在测指纹复核，不是泛绿），rc=101 | 子代理 R3 实测；探针只在一次性 worktree，还原后逐字节一致 |
| **R1** 回合级审批屏障 | 共享主树（落地态，含本窗的 `Message::tool` 修复与新断言） | **1 passed / 0 failed**（`approval_barrier` 过滤，rc=0，退出码取 cargo 本身**未接管道**）；**变异见红**：只把 `approval_barrier = true;` 摘成注释 ⇒ **0 passed / 1 failed**（rc=101，连跑 2 次均红 ⇒ 确定性），红点正是「屏障生效时同回合的兄弟工具不得执行」；判别设计：审批回调拒第一个、批兄弟 ⇒ 兄弟没执行只可能由屏障解释 | 子代理 R1 实测；探针只在其临时 worktree，主树 `git grep MUTATION-PROBE` **rc=1**（零命中）；worktree 已 `prune-one --now` 回收 |
| **R1/R4 + 协议序修复** | 同上（整 crate 编译） | **整 crate 编译通过**（HEAD `ecace1fab` 含本窗 6 个 core 文件）⇒ **编译证据成立**；⚠️ **R1/R4 自己的测试未跑**（R3 代理只跑了 R3 的 3 条）⇒ 用 §6.1d 命令或 CI 补跑 | 子代理 R3 的整 crate 编译 + 本窗请求 |
| **R4** `resolve()` 校验（隔离夹具） | 隔离夹具（改动后同 3 文件＋同相对模块路径） | **11 passed / 0 failed**（exit 0）；**变异见红**：把 `resolve` 摘成回显 ⇒ **5 failed / 6 passed**（exit 101），见红的含原单测 `bind_checks_seq_then_target` ⇒ 不是空门；还原后逐字节一致、探针残留 `rg 'let _ = is_table_id'` **rc=1**（零命中） | 子代理 R4 实测 |
| **R4** crate 级 | 干净树（HEAD＋本轮补丁＋2 处仅限干净树的修补） | `cargo check -p neotrix --lib --tests` ⇒ **lib 与 lib-test 目标 0 error**（无一条指向 `nt_io_browser_engine`）；唯一 error 在 `bin "neotrix" test` 的 `entry/wiki.rs:349`（**HEAD 既有破损，本窗未碰**）⇒ EXIT=101 因该条。**运行期未跑成**（主树红在他窗 WIP ＋ 链接期内存被并发 rustc 吃光）⇒ 已在清单文档 §7.1.3 如实标注 | 子代理 R4 实测 |
| **R1/R3/R4 本机全量档** | 本机 | **未取得**：隔离树冷编译 ~55 分钟未完（同机 8+ 窗在构建，load 30+）⇒ **不是红，是没跑完**。复跑命令见 §6.1d | 本窗发起，日志 `/tmp/b23_core_verify3.log` |

> **诚实边界**：本机全量/大档测试由 **CI 承担**（`ci.yml` 的 test job 跑 `cargo test --lib -p neotrix`，
> 2026-10-21 新规明写「本机不必硬扛全量」）；本机大件请用 `bash plugins/scripts/ops/nt_test_lib.sh --shards N`
> （分片只链接一次，避开链接期 SIGKILL 这个本机主要失败点）。
> ⇒ **仍缺**：R1 屏障测试与 R4 `resolve()` 测试的**运行**结果（编译已证）⇒ CI 首跑即可给出，
> 若红优先查本窗声明集内的 6 个 core 文件。
> ⇒ 另记一条机器层教训（子代理实测）：同机 ~13 个并发 cargo 编译同一个 90 万行 crate 时，
> 16GB 内存 + swap 涨到 26GB ⇒ 编译被 `signal 9`（OOM）杀 **6 次**；**拿到干净编译的判据**是
> 「等机器安静再开编」：running rustc ≤ 2 或空闲内存 ≥ 60% ⇒ 之后单次编译约 10 分钟。

> **诚实边界**：共享工作树当前**编译不过**，原因是他窗把 `crates/nt-core-capability-tree/src/market.rs`
> 清成 0 字节（在途重构，7 个 E0432/E0433）⇒ **不是本窗引入**，也不属本窗可碰的文件。
> ⇒ 一切「编译/测试」结论一律走**干净检出**（仓规：数字只信干净检出）。
> 另：`cargo` 的退出码必须**不带管道**取（管道 `$?` 是最后一个命令的 ⇒ `tail` 恒 0 ⇒ 门永远看起来是绿的）。

### 6.1b 已提交破损与**归因更正**（非本窗引入，但**挡住了**本窗验证）

> ⛔ 归因更正（按 AGENTS.md「归因被证伪须书面纠正」）：本窗任务书里写「`resolve()` 只回显 id、**不做校验**」
> **不准确** —— 旧实现**有**成员检查，未命中返回 `None`；R4 这一轮改的是**把 `None` 换成明确 Err 并区分错误种类**
> （`MalformedId` / `UnknownId`），**接受集合与旧版完全相同** ⇒ 原记录（无论在我这轮还是台账里）把差距说大了。
> 另：`bind()` 的判定同步改为 `is_err()`，错误集合仍是 `Stale` / `Occluded`。
> ⇒ 教训同前：**「谁在偷懒」这类判断也要开码复核**，否则会把「返回值形态不同」误写成「没有校验」。

`neotrix` lib 在 **HEAD 本身就编译不过**（CI 在 HEAD 是红的）：

| 位置 | 现象 | 状态 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs:738-739` | `E0433 could not find production_logistics / finance_compliance in super`（测试模块里 `super` ＝ `tree_dispatch`，不是 `nt_act_trade`） | **已修**（别窗 `18fe561bb`「修三处 HEAD 已提交损坏（core 编译红）」）⇒ 本窗登记的 `head-compile-broken-tree-dispatch` **已随之退场**（内容上确实解决）；本窗验证树当时搬入的是他窗工作树版修复（仅限验证树，不入本窗提交） |
| `crates/neotrix-neobot/src/nt_store/nt_store_changes.rs:63` | `E0425 cannot find type FileChangeView` | 已被别窗提交修复（当前 HEAD 已有 import）⇒ 无需处理 |

⇒ 教训并入报告 §7：**「已提交破损」会让任何「干净检出」也红** ⇒ 隔离验证时必须把
「HEAD 自身的破损」与「我引入的破损」**分开记账**，否则会把别人的债算到自己头上，
或把自己的错推给环境。本窗两处都做了取证归因（file:line + HEAD/工作树双向对比）。

### 6.1c 逐文件「纯注释 vs 含代码」判定（2026-10-21 新规：同文件含他窗 hunk 时的判据）

| 文件 | 删除行 | 非注释增行 | 判定 |
|---|---|---|---|
| `nt_loop_core.rs` | 4 | 257 | 含代码 —— **本窗**（A 的屏障 + 本窗的协议序修复与断言）；逐 hunk 语义核对无他窗内容 |
| `nt_loop_step.rs` | 6 | 121 | 含代码 —— **本窗**（B 的指纹接线；删除的是 `approve(&id)` 旧调用） |
| `nt_snapshot.rs` | 8 | 94 | 含代码 —— **本窗**（C 的 `resolve()` 校验） |
| `nt_provider.rs` | 11 | 99 | 含代码 —— **本窗**（E 的句柄类型与 `read_key` 改签名） |
| `nt_http_engine.rs` | 28 | 233 | 含代码 —— **本窗**（G 的 `guarded_request` 重构；删除的是 `ureq::get/post` 直调） |
| `types.rs` | 0 | 0 | **纯注释**（C 的动作形态说明） |
| `speculative_decoding.rs` | 0 | 0 | **纯注释**（D 的 design-only 标注） |
| `inference_runtime.rs` | 0 | 0 | **纯注释**（D 的死字段标注） |
| `nt_base_url_guard.rs` | 1 | 0 | **纯注释**（本窗清 ⛔，无行为变化） |
| `nt_redirect_guard.rs` | — | — | **全新文件**（G 的全部内容，580 行含 14 测试） |

> 三处**疑似他窗改动**的文件（`nt_io_inference/mod.rs`、`browser_engine/mod.rs`、`browser_engine/engine.rs`）
> 经 diff 核实是**别窗的 rustfmt 重排**（`use`/`mod` 顺序），⛔ **不在本窗声明清单内** ⇒ 提交工具不会带它们。
> 另：`agent_loop/mod.rs`（他窗 1 行）同样不在清单内。

### 6.1d core 侧复跑命令（下一窗/CI 直接用）

```sh
# 干净树 + 只放本窗 6 个 core 文件 + 1 处环境补丁（他窗的 tree_dispatch 修复，不入库）
git worktree add --detach /tmp/nt_b23_core HEAD
cp neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/{nt_loop_core.rs,nt_loop_step.rs} /tmp/nt_b23_core/neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/
cp neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/{nt_snapshot.rs,types.rs} /tmp/nt_b23_core/neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/
cp neotrix-core/src/l1_action/nt_io/nt_io_inference/{speculative_decoding.rs,inference_runtime.rs} /tmp/nt_b23_core/neotrix-core/src/l1_action/nt_io/nt_io_inference/
cp neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs /tmp/nt_b23_core/neotrix-core/src/l1_action/nt_act/nt_act_trade/   # 环境补丁（HEAD 自身破损，见 §6.1b）
cd /tmp/nt_b23_core && CARGO_TARGET_DIR=<专属目录> \
  cargo test -p neotrix --lib nt_loop -- --test-threads=2 && \
  cargo test -p neotrix --lib nt_snapshot -- --test-threads=2
```

### 6.2 门状态

- `check-base-url-guard.py` → **6/6 PASS**（含新增 G4b）；`--selftest` → **4/4 见红**；`--strict` rc=0
- `nt_molt.py --check` → 退场/更新后复跑（见 §6.4）
- `nt-no-star-noise.sh` → **我方文件零命中**（全仓红在别窗文件：ci.yml 存量 18、nt_agent.rs、nt_compaction.rs、nt_prompt_guard.rs、nt_store_ledger.rs、nt_train_export.rs 等）
- `check-doc-claims.sh` → **FAIL 1 处，归属别窗**（`docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md` 的「nt_agent 零消费者」断言被 24 个文件反驳）⇒ 只报不碰
- `nt_isolated_verify.py --selftest` → **9 态全过**（别窗刚建，本轮用上）
- `nt_commit_safe.sh --selftest` → **ok**（提交只含声明文件 / 他窗暂存原样保留）

### 6.3 提交记录

- **代码与文档：`717fd06da`**（走 `nt_commit_safe.sh` 的临时索引 ⇒ 共享 index 未被扰动）
  · 17 条声明路径：6 个 core 文件（R1/R3/R4/R6 ＋ 本窗协议序修复）· 3 个 neobot 文件（R2/R7 ＋ 出网守卫注释清理）·
  1 个门脚本（G4b 新判据）· `.github/workflows/ci.yml`（门接进 CI）· 1 份动作清单文档 ·
  1 份批次报告（含新增「证据与引文」段，吸收引文门从「存量豁免」升为**合规**）· 3 份交接/审阅文档。
- **台账（TODO.yml）**：内容最终在 HEAD（113 条：退场 3 条已不在，我保留/新增 7 条都在，4 段 evidence 都在），
  但**提交归属被别窗的 `--only TODO.yml` 带走**（`274362b04` / `c0b749049`）⇒ 内容对、归属混。
  ⚠️ 共享台账是**活文件**，本窗两次实测到别窗的整文件写回把本窗内容覆盖（详见 §6.4b）。
- **归属自查**（路径限定版；裸串搜索会命中别窗文档里的「提及」）：
  `git log -S 'nt_base_url_guard' --oneline --all -- crates/neotrix-neobot/src/nt_base_url_guard.rs` → **只有 `717fd06da`**（该文件的历史仅一条）⇒ 本窗代码改动只出现在本窗提交。
- ⛔ **未推 GitHub**（AGENTS.md 硬规：源码不推，本分支仅本地开发）。

### 6.4 台账（最终态，逐条复验过）

| 处置 | 条目 | 复验 |
|---|---|---|
| 退场 | `approval-not-a-barrier`（R1）· `approve-if-unchanged-zero-consumer`（R3）· `speculative-decoding-zero-consumer`（R6） | HEAD 中计数 **0**（已不在）✔ |
| 保留 ＋ 补 evidence | `nt-web-redirect-not-rechecked` · `evo04-browser-target-id-wiring` · `secret-vault-key-not-agent-visible` · `experience-hub-zero-consumer` | HEAD 中各 **1**，且 4 段「并行执行轮」evidence 都在 ✔ |
| 新登记 | `tool-message-protocol-order-other-sites`（协议序反序点 3 处）· `fmt-gate-missing`（HEAD 非 rustfmt 干净且无 fmt 门） | HEAD 中各 **1** ✔ |
| 新登记后**已退场** | `head-compile-broken-tree-dispatch`（HEAD 自身 E0433 ×2）—— 别窗 `18fe561bb` 已修「三处 HEAD 已提交损坏」⇒ 该债**内容上解决**，条目随之退场 | HEAD 中计数 **0** ✔（符合 molt「完成即退场」纪律） |

`nt_molt.py --check` → **OK（113 条，0 违规）**。

### 6.4b 共享台账的两次实测事故（可复用教训）

1. **写入中途被读到**：`nt_molt.py --check` 报 YAML 解析失败（line 98 col 860）⇒ 数十秒后复跑即 OK，
   而同一时刻 `yaml.safe_load` 已能解析 ⇒ 是**别窗正在写**的瞬态，不是坏数据。
   ⇒ 并发下共享台账报错**先复跑再定责**（本会话早前已记过同类，这是第二次）。
2. **基于旧内容的整文件写回把本窗内容覆盖**：本窗的 3 条退场被别窗的整文件写回**恢复过三次**，
   4 段 evidence 也被覆盖过一次（条目 id 仍在、说明没了）⇒ 每次都靠
   「在**当前**内容上重施 ＋ 提交后**逐条复验**」挽回（末次：退场 3 条 HEAD 计数 0、保留/新增 6 条各 1）。
   ⇒ 对整文件台账，**「提交成功」不等于「你的内容还在」**：必须 `git show HEAD:TODO.yml | rg -c '<id>'` 逐条验。
   ⇒ 更根本的解法是**台账分文件**（每人一个文件），而不是所有人共用一个整文件 YAML。

### 6.5 worktree 去向

- 本窗新建过 **2 棵验证树**（`nt_b23_verify`、`nt_b23_core`），**均已按 `nt_worktree_gate.sh prune-one --now` 回收**（⛔ 未手删目录）；
- 隔离 target 目录（`nt_b23_target2`，1.7G）已删；
- 门报的其余 8 棵带改动 worktree **全属他窗** ⇒ ⛔ 不得 prune；
- 本窗**未在共享树里留下任何验证残留**（探针全程只在隔离树内，还原后逐字节比对）。

（子代理回报后补齐；提交时用 `git commit --only` + 新立的归属门
`bash plugins/scripts/check-commit-attribution.sh --commit <sha> --declared <声明清单文件> --strict`，
⛔ 退出码 2（判据未生效）不许当绿。）
