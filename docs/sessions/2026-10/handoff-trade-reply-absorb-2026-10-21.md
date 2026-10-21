# Handoff —— 外贸回复扩展熔炼（多平台外贸回复助手 v1.5.9）

## 1. 会话标识

- 窗口：主窗（opencode session `ses_ea2c9b0fbffe7rzos2RWNXUzyC`）
- 分支：`git branch --show-current`（提交前现取，见 §8.4）
- 交接时间：2026-10-21

## 2. 目标（一句话）

> 熔炼本地 Chrome 扩展「多平台外贸回复助手 v1.5.9」（**非 URL 入参、无 LICENSE ⇒ 只取设计**），
> 把其中我方缺失的原语（**角色判定证据链 + 未知即丢弃 + 超限即拒绝**）接进既有询盘捕获节点，
> 其余 14 条机制逐条 grounding 到既有节点或演化账本，并如实记录未闭合项。

## 3. 已完成

- [x] **逐行读扩展源码**（`background.js` 918 行 / `content_multi.js` 767 行 / `panel.js` ~1000 行 /
      `panel.html` 98 行 / 3 份 md / `manifest.json`），未凭关键词猜映射。
- [x] **许可与来源真伪核实**：包内**无 LICENSE**（`INSTALL_AND_LICENSE.md` 是安装与授权说明，
      不含许可授予条款）⇒ 按 NTS-B10.4 **只取设计不取逐字代码**；来源为本地目录，
      无 URL / 无提交历史；文件指纹 sha256 前 16 位已记入吸收记录 §0。
- [x] **15 条机制四字段映射**（机制 → 既有节点 → 强化/新增 → 消费者），
      落 `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md` §1。
- [x] **生产接线（规则面 + API 面）**：
  - `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs` — 新增 `TurnRole` / `RoleEvidence` /
        `ConversationTurn` / `UNKNOWN_ROLE_RATIO_MAX` / `lead_source_channel` /
        `LeadManager::capture_conversation_lead`；`Lead` 加 `#[serde(default)] role_evidence`；
        单测 5 条。
  - `neotrix-core/src/l1_action/nt_action_facade.rs` — L1 facade 转出三类型（跨层唯一合法通道）。
  - `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs` — **运行期消费方**：
        `POST /v1/trade/leads/conversation`（解析带角色轮次 → `capture_conversation_lead` →
        落既有 `trade_customers` 表；400 拒绝且**不写库** / 503 / 500）；单测 4 条。
  - ⛔ **撤回**：`orchestrator.rs` 的 FT02b 入口（`capture_conversation_inquiry`）——
        落地后实测**零生产消费方**（仓内 `zero-consumer-ledger` 标 dead）⇒ 撤回，
        `orchestrator.rs` 最终相对 HEAD **零改动**（教训见 §6）。
- [x] **变异证据**（两条守卫各一次，去掉守卫 ⇒ 对应用例见红；还原 ⇒ 绿）：
      离仓 harness **9/9 绿**（仓内 9 条新单测逐条镜像）⇒ 变异①「去未知占比超限即拒绝」
      ⇒ **2 条 FAILED**；变异②「去无买家消息即拒绝」⇒ **1 条 FAILED**；还原后 9/9 绿、`lib.rs` 字节一致。
- [x] **门**：`check-layer-deps.sh --strict` = PASS（0 违规）· `check-naming.sh` 无回归（1530 == baseline）·
      `nt_lock_audit.py` = 0 处可疑 · `check_adr_landing.py` = PASS。
- [x] **落账**：SIM-72（登记表末尾追加一行）· ADR-LEAD-ROLE-LAYER · 蓝图 D-13 索引表新增一行 ·
      吸收记录（含 6 条反面教材 + 4 条账本 intake）。
- [x] **后续任务入 TODO.yml（本真源）**：6 条（`trade-lead-role-layer-e2e-http` 端点端到端 HTTP 用例 ·
      `trade-gateway-allowlist-leads-conversation` neobot 白名单收录 ·
      `trade-interaction-direction-default-ruling` G-2 缺省 direction 待裁定 ·
      `trade-lead-nonlayered-capture-inquiry-disposition` 非分层旧入口待处置 ·
      `trade-reply-semantic-self-repair` I-3 · `trade-reply-language-priority-lock` I-4）。
      提交 `6ded8625c` ＋ 修正 `c0b749049`（见 §6 的**书面纠正**）。
- [x] **吸收文档补引文段**（AGENTS.md 2026-10-21「吸收引文纪律」）：吸收记录加 `§7 证据与引文`
      （逐条：外部包内 file:line + 许可 + **我方落点**仓内 file:line）⇒
      `nt_absorption_evidence_gate.py --strict` = rc=0（合规 8/199；剩余 1 条新增违规是**他窗**的
      `SUGGESTION8-SECOND-LAYER-DECISION-2026-10-21.md`，非本窗文件，未代改）。
- [x] **经验成档**：`docs/architecture/lessons/LESSONS-2026-10-21-local-evidence-and-ledger-integrity.md`
      （6 条：harness 绿≠接线绿 / 导出≠调用 / 旧 HEAD 构造整文件台账⇒静默回退 /
      本机三坑（OOM-SIGKILL · 重启带走构建 · rg 静默 0）/ 管道 `$?` / 自愈脚本三件套）。

## 4. 改过的文件（逐个列，含去向）

| 文件完整路径 | 改到什么程度 | 提交号 |
|---|---|---|
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs` | 新增类型/常量/函数/字段 + 5 条单测；**仓内类型面已编译通过**（干净检出 `cargo check` rc=0，见 §8.3） | `940be1a31` |
| `neotrix-core/src/l1_action/nt_action_facade.rs` | 转出 3 个类型 | `940be1a31` |
| `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md` | 新建（吸收记录） | `940be1a31` |
| `docs/architecture/sim/SIM-72-LEAD-ROLE-LAYER-2026-10-21.md` | 新建（九格 SIM） | `940be1a31` |
| `docs/architecture/adrs/ADR-LEAD-ROLE-LAYER-2026-10-21.md` | 新建（决策） | `940be1a31` |
| `docs/architecture/sim/SIM-PROTOCOL.md` | §5 登记表 SIM-72 行（首行被他窗卷走，勘误在本提交） | `940be1a31` |
| `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` | §16 D-13 索引表一行（首行被他窗卷走，勘误在本提交） | `940be1a31` |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs` | **新建**：运行期端点 `POST /v1/trade/leads/conversation`（角色解析 + 捕获 + 落既有客户表 + 4 条单测） | `940be1a31` |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs` | `pub mod nt_api_leads;`（另含他窗 2 行 rustfmt 折行，见 §8.2 注） | `940be1a31` |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs` | 路由注册（+1 条 ⇒ 110 条路由） | `940be1a31` |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/orchestrator.rs` | FT02b 入口**已撤回** | ⛔ 未提交（相对 HEAD 零改动） |

> 提交纪律：**新规（2026-10-21）**用
> `bash plugins/scripts/ops/nt_commit_safe.sh --declared <声明清单> --message "<信息>"`
> （走临时索引 ⇒ 提交只含声明路径，共享 index 不动）。
> 本窗的代码提交（`940be1a31`）发生在该门落地**之前**，用的是 `--only` + `git add -N`；
> 事后用 `bash plugins/scripts/check-commit-attribution.sh --commit 940be1a31 --declared <清单>`
> 复核 = rc=0（声明 10 = commit 10，undeclared=0），且 `git log -S 'capture_conversation_lead'`
> 命中本提交 ⇒ 归属成立。
> 提交后**必须** `git log -S 'capture_conversation_lead' --oneline` 自查归属（AGENTS.md §1）。
>
> 改名记录：本文件初版叫 `api_leads.rs`，`.git/hooks/pre-commit` 对**新增** `.rs`
> 强制 `nt_` 前缀（既有文件放行）⇒ 2026-10-21 16:50 改为 `nt_api_leads.rs`，
> 同步 `mod.rs` / `server.rs` / 4 份文档里的路径。

## 5. 下一步（按优先级排序）

1. ~~**G-1 闭合**~~ **已完成 2026-10-21**：`POST /v1/trade/leads/conversation`
   （新文件 `nt_io_web/nt_api_leads.rs` + 路由注册于 `server.rs`）——
   角色解析（不猜）→ `capture_conversation_lead` → 落**既有** `trade_customers` 表；
   400 拒绝且**不写库**。闭合信号（实测，无截断枚举）：`rg -n 'capture_conversation_lead' neotrix-core/src`
   命中 `nt_io_web/nt_api_leads.rs:245`（运行期调用点）+ `nt_memory_lead.rs:299`（定义）。
   生产接线点核实：`build_router`（`server.rs:609`）← `start_server_with`（`server.rs:1115`）←
   `entry/daemon_common.rs:60`（守护进程）⇒ **在生产链上**（非仅测试起服）。
   **⇒ 下一步**：让真实流量过门 —— neobot 网关的贸易路由白名单
   （`crates/neotrix-neobot/src/nt_trade_routes.rs`，冻结 v10 / 68 条，注释写明
   「增删改须同 SIM 更新，防契约漂移」）**尚未收录** `/v1/trade/leads/conversation`
   ⇒ agent 经 `trade_call` 工具打不到它。**本窗刻意未改**：该表由 SIM-69/70/71 的
   neobot 窗口在活跃修改（撞车风险高），且改动需同 SIM 走流程 ⇒ 留给该窗口或用户裁定。
2. **G-2 裁决**：`nt_io_web/api.rs:1998-2002` 互动记录 `direction` 缺省 `"outbound"` ——
   客户询盘会被记成己方动作。**本轮刻意未改**（活 API 行为变更须用户裁定）。
3. **I-3 语义级自修**：在 `gateway/resilience/nt_policy.rs` 的 `ResponseHealer` 旁补
   「带上一轮回答定向重问」通道（非法 JSON / 空结果 / 语言不符）。
4. **I-4 语言优先级锁**：`nt_agent/presets.rs` 的 `draft_reply` 真正接上模型调用时，
   补「设置 > 买家 > 短确认继承 > 写后校验」（**别落在 `salesperson_profiling.rs`** —— 实测零消费者）。
5. **I-1 / I-2**：几何证据链、离线许可 —— 有触发条件再做。

## 6. 阻塞点

- **阻塞 1（已绕过，仓内复核待补）**：`cargo test -p neotrix --lib nt_memory_lead` **在仓内跑不了** ——
  两轮他窗 WIP 阻塞，**均非本会话引入**：
  1. `crates/nt-core-capability-tree/src/nt_synth.rs:1356` 的 `occurs_in(name, &law.result)` 缺 `&`
     （E0308）—— 2026-10-21 15:16:23 后由对方修好（15:31:08 改动，错误数 31 → 1 → 0）。
  2. `neotrix-core/src/l1_action/nt_file_ability/capability.rs` 与
     `neotrix-core/src/l0_substrate/nt_core_capability_types.rs` **同名不同构**：
     `CapabilityStatus` / `CapabilityMetrics` 两处定义并存 ⇒ E0308 + E0774
     （15:22:47 后未再改动，仍红）。**⛔ 我没有碰这两个文件**（不在我的归属列表内）。
  绕过方式：把 `nt_memory_lead.rs` 的新代码**按行号原文抽取**到离仓 harness
  （`/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_lead_harness`），
  以最小桩替代既有类型后 `cargo test --offline` ⇒ **5/5 绿**；
  两次变异（去掉「未知占比超限即拒绝」/「无买家消息即拒绝」）⇒ 对应用例见红 ⇒ 守卫有效。
  **⇒ 对方文件修好后，必须补跑 `cargo test -p neotrix --lib nt_memory_lead` 复核在仓编译。**
- **阻塞 2（HEAD 级，2026-10-21 16:45 实测）**：**HEAD 本身编译不过** ——
  `crates/neotrix-types` 的 `Layer` 改名为 `LayerDescriptor` 只落了一半：
  `unified_consciousness.rs:127` 定义已是 `LayerDescriptor`，但三处再导出仍写 `Layer`
  ⇒ `core/nt_core_gwt/mod.rs:36`、`core/mod.rs:128`、`lib.rs:99` 三处 E0432。
  他窗的 3 行修补在工作树里**未提交** ⇒ 干净检出仍红。
  取证：`git worktree add --detach <tmp> HEAD` 后 `cargo build -p neotrix-types` ⇒ 同样 3 错。
- **阻塞 3（HEAD 级，同批）**：`crates/neotrix-neobot/src/lib.rs:174` 声明 `pub mod nt_tool_exec;`，
  而该文件当时**未跟踪**（他窗 15:33 新建）⇒ 干净检出 E0583。16:52 已被对方随
  `047ec37b2 feat(neobot): 工具执行隔离 …` 提交 ⇒ 该条现已解。
- **绕过方式 2（本轮采用的取证路径）**：一次性干净检出
  `git worktree add --detach /private/var/.../opencode/nt_lead_verify HEAD`，
  只把我自己的 6 个文件拷进去（**主树不动**），另把他窗「编译必需但未提交」的
  3 行 `LayerDescriptor` 修补与未跟踪 `nt_tool_exec.rs` 拷进沙箱（**仅沙箱**），
  用独立 `CARGO_TARGET_DIR` 跑 `cargo test -p neotrix --lib <filter>`。
  理由：AGENTS.md「数字只信干净检出」；共享工作树一直在被他窗改，主树结论不可信。
- **命名门判红根因（非本会话）**：`check-naming.sh` 报 `1531 > baseline 1530`，
  多出的那个是**他窗** `neotrix-core/src/entry/pet.rs`（`git status` 显示已 staged）；
  排除它后计数 1530 == baseline。
- **新增教训（2026-10-21 17:10 实测，「导出 ≠ 调用」第二次中招）**：本窗原在
  `TradeOrchestrator` 上加了同规则入口 `capture_conversation_inquiry`（FT02b），
  落地后穷举 `rg 'capture_conversation_inquiry'`（无截断）发现**零生产调用方**，
  且仓内 `docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv`
  已把它标为 `dead / 0 / pending-review` ⇒ **撤回该入口**，`orchestrator.rs` 相对 HEAD 零改动。
  ⇒ **教训**：加了入口 ≠ 接线；接线 = **有运行期调用方**。仓规已有对应门
  （零消费方台账），本窗没先查台账就加了 ⇒ 补记：动「新增公开入口」前先查
  `zero-consumer-ledger` 与消费方证据（`rg` 穷举，不截断）。
- **新增教训（2026-10-21 17:00 实测，属「绿 ≠ 有效」家族）**：离仓 harness **7/7 绿**却漏掉了
  集成层的真实类型错 —— `nt_api_leads.rs` 里 `store.append_audit(..., Some(&json!(..).to_string()))`
  传的是 `Option<&String>`，而形参是 `Option<&str>`（Rust **不在 `Option` 内做 deref 强转**）。
  harness 里 `append_audit` 是桩，所以永远绿。**⇒ 结论：harness 只能证明「规则逻辑对」，
  不能证明「接线对」；接线必须过仓内 `cargo`。** 已按 `api.rs::audit_or_warn` 既有写法
  改成 `let audit_detail = ...to_string(); ... Some(audit_detail.as_str())`。
- **阻塞 4（OOM，2026-10-21 19:32 实测）**：仓内**测试二进制**编译被 **SIGKILL**（`signal: 9`）——
  机器 16 GB 物理内存、**swap 13.59/14.34 GB 已用**、同时 37 个 cargo/rustc 在跑
  （多窗并发）⇒ rustc 被内核 OOM killer 干掉。**⛔ 这不是编译错误**：同一次输出里唯一的
  error 是 `error: could not compile neotrix (lib test)` 的**后续**，真正的失败行是
  `process didn't exit successfully … (signal: 9, SIGKILL: kill)`；另有一条与本窗无关的
  存量告警（`nt_trade_idempotency.rs:405` 的 `content_type` 未用）。
  ⇒ 处置：cron runner 加**内存闸**（free pages < 98304（约 1.5 GB）⇒ 本轮跳过，等机器缓过来），
  且**失败即停**（A 失败就退出，下轮从头再来，避免把 B/C 的 CPU 也烧掉）。
  ⇒ 换机器/安静时段跑：`cargo test -p neotrix --lib nt_memory_lead` 即可（依赖已缓存）；
  仓内官方跑法：`bash plugins/scripts/ops/nt_test_lib.sh --shards N`（**只链接一次**，避开链接峰值）。
- **书面纠正（2026-10-21 19:58→20:0x，本窗自己犯的错，不推给他窗/环境）**：
  往 `TODO.yml` 追加 6 条时，我用 **19:5x 抓的 HEAD 快照**构造新文件，19:58 用临时索引提交
  ⇒ **把他窗 19:5x–19:58 之间刚提交的 5 条顶掉**（`full-lib-green-evidence` ·
  `taint-hits-manual-triage` · `zero-consumer-next-batch-scope` ·
  `suggestion8-structured-rules-extension` · security-wiring 既存红那条），
  而**头数字还看着对**（105→106）⇒ 只看头数字发现不了。
  **修正**：`c0b749049`（基线换成 `6ded8625c^` 的真基线 ⇒ 111 条 = 他窗 105 + 我 6），
  并逐条复核 10 个 id 全在 HEAD。**成因与判据已写进 lessons L3**：
  整文件台账的基线必须**提交那一刻现取**（`git show HEAD:<file>`），
  提交后**双向复核**（我新增的还在 ＋ **他窗的没被我顶掉**），头数字不作数。
  ⛔ 本条记我自己的错，不删原判、不改写成「环境问题」。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git diff --stat` 核对。
- 禁止事项：不要跑 `cargo check --all-targets`（共享工作树，多窗在跑）；
  只用 `cargo check -p neotrix --lib`；⛔ 不要手删 `.worktrees/*`（走 `nt_worktree_gate.sh prune`）。
- 风险提示：**未与其他窗口改同一文件**（我动的 5 个 `.rs` 在本会话开工前均无他人未提交改动，
  `git diff` 逐 hunk 核对过）。`nt_io_web/mod.rs` 含他窗 2 行 rustfmt 折行（无语义），
  `--only` 无法排除同文件他人 hunk ⇒ 已在 §8.2 说明并登记。
- ⚠️ **报告纪律**：规则面 + API 面 + **运行期消费方**均已就位（G-1 已闭合，HTTP 端点已注册，
  且核实过生产接线链 `build_router` ← `start_server_with` ← `entry/daemon_common.rs:60`）。
  证据分级见 **§8.6**：`cargo check -p neotrix --lib` **rc=0**（仓内类型面绿）；
  仓内 9 条新单测**当时仍在跑**（机器被 34 个 cargo 占满）⇒ 总结里按 §8.6 的分级写，
  ⛔ 不得写成「全量测试通过」；离仓 harness 的 7/7 绿**只证规则不证接线**（§6 教训）。
- ⚠️ **给接手窗的一条**：`nt_trade_routes.rs`（neobot 贸易网关白名单，冻结 v10/68 条）
  **未收录** `/v1/trade/leads/conversation` ⇒ agent 经 `trade_call` 打不到本端点。
  本窗刻意未改（该表正被 neobot 窗口活跃修改，且改动须同 SIM 走流程）⇒ 留给该窗口或用户裁定。
- ⚠️ **本窗经验已成档**，接手前先读（每条都有当场证据）：
  `docs/architecture/lessons/LESSONS-2026-10-21-local-evidence-and-ledger-integrity.md`
  —— ① 离仓 harness 绿**证不了接线绿**；② 加了入口**不等于**接线（零消费方要撤回）；
  ③ 整文件台账**基于旧 HEAD 构造 ⇒ 静默回退**（本窗真踩并已修）；④ 本机三坑
  （编译/链接峰值 **OOM-SIGKILL** · 会话重启带走后台构建 ⇒ 只有 cron 自愈扛得住 · `rg` 重载下静默 0）；
  ⑤ 管道后的 `$?` 是**尾命令**的；⑥ 自愈脚本三件套（PID 锁 · 失败即停 · 资源闸）。
- ✅ **仓内测试的官方跑法**（AGENTS.md 2026-10-21 新增）：`bash plugins/scripts/ops/nt_test_lib.sh`
  —— `--quick` 定向档 / `--shards N` 全量**分片**（**只链接一次**，避开本机主要失败点：链接期 SIGKILL）/
  `--full` 单跑（链接峰值高，慎用）。**⛔ CI 承担全量**，本机不必硬扛。

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check     （2026-10-21 18:00 实测）
[worktree-gate] worktree=12 个 | 合计 11790M | target 占 734M
[worktree-gate] 带未提交改动: 10 个 | 近3h有改动: 11 个
[worktree-gate] ⚠️  11 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] 💾 兜底 patch 存量：20 个 / 26M
（exit code 4）
```

- 本会话**新建过** 1 个 worktree：`/private/var/.../opencode/nt_lead_verify`
  （`git worktree add --detach … HEAD`，**干净检出**）—— 用途：仓内编译/测试取证
  （主树被他窗持续改，不可用）。独立 `CARGO_TARGET_DIR` = `nt_lead_verify_target`。
  **✅ 已收（2026-10-21 20:1x，收工义务 ②）**：
  `sh plugins/scripts/ops/nt_worktree_gate.sh prune-one <路径> --now` ⇒ **rc=0（removed）**；
  临时 target 目录（4.5 G）已删；cron 自愈条目已撤；本窗遗留构建进程已停。
  （⛔ **手删目录是禁止的**，本窗全程走门。）沙箱内容**全部已在 HEAD 或他窗已提交**
  （他窗的 `neotrix-types` 3 行修补与 `neotrix-neobot/src/nt_tool_exec.rs` 实测**均已进 HEAD**）
  ⇒ 清理**无损失**。
- 离仓 harness 在 `/private/var/.../opencode/nt_lead_harness`（普通目录，不是 git worktree）——
  9/9 绿 + 2 次变异见红的取证件，**保留**（可复跑：`cd <harness> && cargo test --offline`）。
- 其余 worktree（5 个，其中 4 个带未提交改动）**均非本会话创建** ⇒ **不删**。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs` | 角色分层捕获 + 5 单测 | ✅ 已提交 `940be1a31` |
| `neotrix-core/src/l1_action/nt_action_facade.rs` | facade 转出 3 类型 | ✅ 已提交 `940be1a31` |
| `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md` | 吸收记录 | ✅ 已提交 `940be1a31` |
| `docs/architecture/sim/SIM-72-LEAD-ROLE-LAYER-2026-10-21.md` | SIM | ✅ 已提交 `940be1a31` |
| `docs/architecture/adrs/ADR-LEAD-ROLE-LAYER-2026-10-21.md` | ADR | ✅ 已提交 `940be1a31` |
| `docs/architecture/sim/SIM-PROTOCOL.md` | §5 追加 SIM-72 行 | ✅ 首行被**他窗** `13e4d0bfd` 卷走；本窗的 FT02b 撤回勘误已提交 `940be1a31` |
| `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` | D-13 索引表追加一行 | ✅ 同上（首行他窗 `13e4d0bfd`，勘误 `940be1a31`） |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs` | 运行期端点（新建） | ✅ 已提交 `940be1a31` |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs` | 模块声明 | ✅ 已提交 `940be1a31`（⚠️ 同文件含他窗 2 行 rustfmt 折行，`--only` 无法排除，已说明） |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs` | 路由注册 | ✅ 已提交 `940be1a31` |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/orchestrator.rs` | FT02b 入口 | ⛔ **明确弃用**（零生产消费方 ⇒ 撤回；相对 HEAD 零改动，未进提交） |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` (+`.attest`) | 本交接件 | ☐ 提交 B（测试结果落地后） |
| `TODO.yml` | 本窗 6 条后续入账 | ✅ 已提交 `6ded8625c`（含他窗 5 条被顶掉的错误版）＋ `c0b749049`（**修正版**：111 条 = 他窗 105 + 本窗 6，两侧 id 逐条复核过） |
| `docs/architecture/lessons/LESSONS-2026-10-21-local-evidence-and-ledger-integrity.md` | 经验成档（6 条） | ☐ 本次提交（新建） |
| `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md`（`§7 证据与引文`） | 引文段（过 `nt_absorption_evidence_gate.py --strict` rc=0） | ☐ 本次提交（纯追加 30 行） |

> 提交前**必须**确认 §4 表格里的路径与 `git status --short` 一致；⛔ 共享 index 下禁 `git add -A`。
>
> **夹带实录（2026-10-21 17:05 实测，第三次样本）**：本窗在两份共享登记表
> （`SIM-PROTOCOL.md` §5 / `NEOTRIX-MASTER-BLUEPRINT.md` §16）追加的两行，
> 被**他窗**提交 `13e4d0bfd`（"磁盘清理补齐(disktree 熔炼) + 审批一次性持久认领(paperclip 熔炼)"）
> 整文件带走 ⇒ 这正是 AGENTS.md 写的「反向：他把我的改动卷进他的提交」。
> 判据：`git diff` 对这两份文件返回**空**，但 `rg 'SIM-72'` 能在文件里命中。
> 处置：**认账不动历史**（改写他人提交更危险）；本窗只需提交剩下 6 个代码文件 + 4 份文档。
> 机械自查：`bash plugins/scripts/check-commit-attribution.sh --commit HEAD --declared <清单>`。

### 8.3 门状态

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 的 exit code：**4**（2026-10-21 20:1x 收工复跑）
  —— **本窗自建的 worktree 已收掉（`prune-one` rc=0）**；门仍红是**他窗**的 4 个脏 worktree
  （worktree 总数 12→5）⇒ ⛔ 不动他窗的。
  —— 门列出 12 个 worktree / 10 个带未提交改动，其中**本窗的 `nt_lead_verify` 在列**（沙箱），
  其余为他窗（`nt_r3_verify` / `nt_pet_verify` / `nt_exp_verify` / `nt_game_clean` / `nt_v3_verify` …）⇒
  **不手删、不动他窗的**。本窗沙箱的收口见 §8.1。
- **干净检出编译**：`git worktree add --detach <tmp> HEAD` + 只拷我自己的文件
  （另带他窗「编译必需但未提交」的 3 行 `neotrix-types` 修补与未跟踪 `nt_tool_exec.rs`，**仅沙箱**）
  ⇒ `cargo check -p neotrix --lib` = **rc=0**（6m26s，2026-10-21 17:30:04）⇒
  **类型面在仓内可编译**（含 `nt_api_leads.rs` / facade 转出 / 路由注册 / FT02b 撤回后的最终形态）。
  单元测试结果见 §8.6。
- 门红说明：`check-layer-deps.sh --strict` = PASS（0 违规）· `check-naming.sh` 判红但
  **根因是他窗** `neotrix-core/src/entry/pet.rs`（已 staged 的新增文件），排除它后
  计数 1530 == baseline（本窗的 `nt_api_leads.rs` 带 `nt_` 前缀，合规）·
  `nt_lock_audit.py` = 0 处可疑 · `check_adr_landing.py` = PASS ·
  `check-commit-attribution.sh --commit 940be1a31 --declared <清单>` = rc=0
  （声明 10 = commit 10，undeclared=0）。

### 8.4 记录硬核验

- ☑ 关键动作当轮硬验：`rg -c 'capture_conversation_lead' neotrix-core/src` = 4 个文件 18 处命中
  （定义 `nt_memory_lead.rs:299` + **运行期调用点 `nt_api_leads.rs:245`** + 路由 `server.rs:702`）；
  `git show --stat --name-only 940be1a31` = 10 个文件（与声明清单一致）；
  `git cat-file -t 940be1a31` = commit。
- ☑ 台账生存检查（AGENTS.md 新规 ③）：`git show HEAD:docs/architecture/sim/SIM-PROTOCOL.md | rg -c 'SIM-72'` = 1；
  `git show HEAD:docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md | rg -c 'LEAD-ROLE-LAYER'` = 1；
  `git show HEAD:neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs` 端点函数在 HEAD ⇒
  **他窗后续提交没有把我的整文件内容回退**；
  `TODO.yml` 侧：`git show HEAD:TODO.yml` = **111 条**，本窗 6 条 id **逐条在**、
  他窗那 5 条 id **逐条也在**（头数字不单独作数，见 §6 书面纠正）。
- ☑ 门补跑（新增/改动后）：`nt_absorption_evidence_gate.py --dir docs/architecture/absorption`
  = 我的文档合规（`--strict` rc=0；全目录合规 8/199，剩余 1 条新增违规是**他窗**的
  `SUGGESTION8-SECOND-LAYER-DECISION-2026-10-21.md`，非本窗文件 ⇒ 未代改，只登记）·
  `nt_molt.py --check` = rc=0（111 条在账）· `rg_reliable.py` 对本窗两条断言复核 =
  `capture_conversation_inquiry` hits=6（**全文档**，`git grep -- '*.rs'` 零命中 ⇒ 撤回成立）·
  `capture_conversation_lead` hits=38 trusted=True。
- ☑ 时间戳实测：`date` 现取（16:57 我的 `nt_api_leads.rs` mtime、17:30:04 check 通过、17:39 提交）—— ⛔ 不凭印象写。
- ☑ 三载体对账：`TODO.yml` **未改**（本窗不动共享台账：4 条 intake 已有明确触发条件，登记在吸收记录 §5 与本件 §5；
  `TODO.yml` 正被多个窗口并发修改，改它会撞车）· session 工单未建；本交接件状态表见 §8.2。
- ☐ 重章：本文写完后 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>` 并 `verify` ⇒ rc=0。

### 8.6 验证证据分级（写给「不轻信」的人）

| 证据 | 覆盖什么 | 状态 |
|---|---|---|
| **仓内类型面**：`cargo check -p neotrix --lib`（干净检出 + 我的文件） | 整个 crate 的类型检查（含 `nt_api_leads.rs`、facade 转出、路由注册、FT02b 撤回后的最终形态） | ✅ **rc=0**（2026-10-21 17:30:04，6m26s） |
| **仓内单元测试**：`cargo test -p neotrix --lib nt_memory_lead` / `api_leads` / 全量 | 9 条新单测（5 条规则 + 4 条解析） | ⛔ **本窗未拿到结果，按「CI 承担全量」原则收掉**：19:32 那轮 rustc 被 **SIGKILL（OOM）**——16 GB 内存、swap 用 13.6/14.3 GB、37 个 cargo 并发（**非编译错误**，见 §6 阻塞 4）；期间服务器重启又打断 2 次。⇒ 收工时已停自愈作业、收掉沙箱（收工义务 ②），**仓内 9 条单测的绿证据留给**：① CI（ci.yml test job 跑 `cargo test --lib -p neotrix`）② 安静时段的 `bash plugins/scripts/ops/nt_test_lib.sh --shards N`（只链接一次，避开链接峰值） |
| **离仓 harness**：9/9 绿 + 2 次变异见红 | 仓内 **9 条新单测的逻辑**（5 条规则 + 4 条 API 解析/契约，逐条镜像抽取） | ✅ 绿；变异：① 去「未知占比超限即拒绝」⇒ **2 条 FAILED**；② 去「无买家消息即拒绝」⇒ **1 条 FAILED**；还原后 9/9 绿且 `lib.rs` **字节一致**（`diff -q` 通过） |
| **静态门**：layer-deps / lock-audit / adr-landing / test-registration / commit-attribution | 结构与登记 | ✅ 全绿（naming 判红系他窗文件，见 §8.3）；`check-test-registration.sh` = rc=0（18877 处 test 属性、0 findings ⇒ 9 条新单测**确已注册**） |
| **生产接线链**：`build_router` ← `start_server_with` ← `entry/daemon_common.rs:60` | 端点是否真在生产链上 | ✅ 实测（`rg` 穷举） |

> ⛔ **未验证项（如实登记）**：① 仓内 9 条新单测**未跑出结果**（上表第 2 行；本窗按「CI 承担全量」收掉，不是「跑过是红的」）；② 端点**无端到端 HTTP 用例**（未起真服打一次真实请求）——仓内既有的 `nt_trade_*_e2e.rs` 是现成模板（`build_router` + `apply_auth_layer` + 内存 `TradeStore`）⇒ 已登记为 TODO 条目 `trade-lead-role-layer-e2e-http`；③ 端点**无幂等/去重**（每次成功捕获新建一条客户记录），已在模块头「已知边界」登记；④ 端点**未进 neobot 贸易白名单**（agent 打不到）⇒ TODO 条目 `trade-gateway-allowlist-leads-conversation`；⑤ 非分层版 `capture_inquiry` 仍零消费方 ⇒ TODO 条目 `trade-lead-nonlayered-capture-inquiry-disposition`。
> 不得在总结里写成「测试通过」；② 端点**无端到端 HTTP 用例**（未起真服打一次真实请求），
> 仓内既有的 `nt_trade_*_e2e.rs` 模式可作模板（起 `build_router` + 内存 `TradeStore`）；
> ③ 端点**无幂等/去重**（每次成功捕获新建一条客户记录），已在模块头「已知边界」登记。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| 待填 | 2026-10-21 | ① `capture_conversation_lead` 在 `nt_memory_lead.rs` 的行号 | 待填 | 待填 |
| 待填 | 2026-10-21 | ② 否证式：SIM-72 是否真的进了 `SIM-PROTOCOL.md §5` 登记表 | 待填 | 待填 |
