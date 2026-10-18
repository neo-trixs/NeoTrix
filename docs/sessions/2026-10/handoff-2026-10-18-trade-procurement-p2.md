# NeoTrix 会话交接 — 贸易采购 P2 收口 + P3-3 审计日志（2026-10-18）

> **指针守恒**：本文只存「判据 + 去哪读」，不存快照正文。引用按章节名，不用行号。

## 1. 会话标识

- 窗口：贸易/采购域（opencode 窗，与 P1/P2 批同窗）
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享；他窗并行推进 HEAD）
- 交接时间：2026-10-18（见 §8.4 `date` 实测戳）

## 2. 目标（一句话）

> P2 批收口提交后，落地 **P3-3 审计日志**（链式哈希不可篡改 + 24 个采购写端点全接线 + 审批动作门面 + 审计查询/校验端点），并全程可验证（E2E）。

## 3. 本轮完成（3 批：A/B 已提交，C 本批）

| 批次 | Commit | 内容 | 关键文件 |
|---|---|---|---|
| A | `10bc0b666` | P2 收口 + P3 起步：收货入库联动 / 成本报表 / 审批队列 / 成本趋势 / 库存→PR 闭环 / 白名单 v9(65) | 8 Rust 文件（+1471/−15） |
| B | `02cdfabcc` | P2/P3 前端四视图（泳道/一键补货/成本报表/待办审批） | `frontend.html`（+147） |
| C | `1fe1c3ddc` | **P3-3 审计日志批**（详见下节）+ 前端审计视图 + 白名单 v10(68) | 9 文件（含 2 新增）+ 路线图/交接（文档批） |
| C1b | `0cce8c814` | associate 端点**防悬挂关联**（store 层 PO 存在性校验 ×2）+ E2E 负路径断言（400 / 链接不改写 / 审计 0 条） | `nt_trade_store.rs` + `nt_trade_audit_e2e.rs`（增量） |

### P3-3 审计批详情（本批）

- **存储**：`TRADE_SCHEMA_VERSION` 9→10，新表 `trade_audit_log` + 2 索引（`nt_trade_store.rs`）。
- **链式哈希**（`nt_trade_audit.rs`，新文件）：`hash = SHA256(prev ‖ ts ‖ actor ‖ action ‖ entity_type ‖ entity_id ‖ detail)`（字段 `\n` 分隔防拼接歧义）；创世 `prev` = 64 个 '0'；`verify_audit_chain` 全链重算可检出**篡改/删除/插入/乱序**并给首断 id。
- **24 个采购写端点全接线**（PO×7 / 询价×8 / PR×2 / auto-pr×1 / 准入×3 / 收款×3）：handler 层 `audit_or_warn`（业务写成功后调用；失败只 `log::warn` + 响应附 `audit_warning`/`audit_warnings`，**绝不影响业务写**）。
- **门面** `POST /v1/trade/approvals`：PR `confirm|reject` / 准入 `approve|reject` / 收款 `verify|paid` 三域统一入口（与各域端点同一 store 方法，状态机全复用）。
- **查询** `GET /v1/trade/audit`（过滤 entity_type/entity_id/actor/limit，新→旧）+ `GET /v1/trade/audit/verify`（全链校验）。
- **前端**：采购页「审计日志」按钮 + `loadAuditLog()`（列表 + 链校验状态 + 诚实空态）。
- **白名单 v10**：65→68（approvals ×1 + audit ×2），冻结计数测试同步。

### ⭐ 本批 E2E 首跑抓出的真实缺陷（已修）

`POST .../associate-shipment` 与 `.../associate-payment` 两 handler **参数反序**：store 签名是 `(shipment_id, po_id)`，handler 实传 `(&id=PO, &shipment_id)` ⇒ **恒 400**「shipment {PO} not found」（store 单测用正确序，所以此前无一测试拦住；dual_e2e 未覆盖这两端点）。修复：两处换正 + `shipment_to_json`/`payment_to_json` 补 `purchase_order_id` 字段（**关联由「写得进读不回」变为可读回**——此前两转换器都不含该字段，鉴 P0-3 关联功能 0 读端点）。

**同族第二缺陷（等待期同类扫捕发现，C1b 已修）**：store 两关联方法**不校验 PO 存在** ⇒ 修好反序后，`POST .../PO-NOPE/associate-shipment`（有效 shipment）会**静默写入悬挂关联并返回 200 + 留痕**。修法：store 层入口补 `get_purchase_order(po_id)` 存在性校验（护所有调用路径）；E2E 补负路径断言（PO-NOPE → 400 / 读回链接不改写 / `entity_id=PO-NOPE` 审计 0 条 ——「失败业务操作不留痕」不变式首次有测试锁定）。

## 4. 验收记录（诚实，无掩盖）

- `nt_trade_audit_e2e`（新）：**1/1 过**——种库存夹具 → HTTP 驱动 **24 端点** + 门面×4 → 28 条 `(entity,action,actor)` 元组断言 + 过滤断言 + 链校验 `ok=true` + entries 对账 + id 降序 + **关联读回**（GET shipment / contract payments）。
- C1b 增量验证（**提交态**，`0cce8c814` 后跑）：`nt_trade_audit_e2e` 重跑 **1/1 过**（含负路径：PO-NOPE→400 / 链接不改写 / 审计 0 条；跑毕 markers 复核仍在 ⇒ 编译态=C1b 无疑）；`cargo test -p neotrix --lib -- nt_trade` 重跑 **179/179 过**（14006 filtered out，0.41s，提交态最终证据）。
- `cargo test -p neotrix --lib -- nt_trade`：**179/179 过**（含本批 store 2 测 + 审计模块 5 测）。
- `cargo test -p neotrix-neobot --lib`：**1133/1133 过**（含白名单 v10 冻结计数 + 模板匹配新增断言）。
- `cargo test -p neotrix --test nt_trade_dual_e2e`：**2/2 过**（dual_拒批422且不执行 / dual_全链路建档到批准执行）。
- `cargo check --all-targets -p neotrix`：**RC=0**（29m35s 档；1 条告警 = `entry/update.rs:5` unused imports `err`/`success` —— 他窗 commit `dcf06d568` 的遗留，非本批文件，零敏感）。
- 全量 `cargo test -p neotrix --lib`：**14143 passed / 1 failed / 41 ignored**（RC=101，70.6s）——唯一败者 `l3_embodiment::nt_shield::nt_shield_agentic_scan::tests::test_validate_with_target_confirms_on_poc_reproduction`；**取证定性 = 负载性 flaky**（模块自 10-08 无改动、无 WIP；同一二进制 isolated 直跑 **6/6 绿**，0.2s/次；测试体为真实 TCP「bind 探测端口→释放→重绑」（`interceptor()`，port TOCTOU）+ 真实 upstream ⇒ 全量并行下撞端口类偶发；与贸易批零关联）。
- `nt_molt.py --check`（TODO.yml 三载体）：**OK（6 条在账，advisory 0，收尾 22:31 实测）**。
- 归属自查：提交后 `git log -S` 三符号（`audit_or_warn` / `trade_approval_action` / `trade_verify_audit`）须仅命中本批 commit（§8.4）。

## 5. 剩余任务（建议下一轮）

| 任务 | 判据/原因 |
|---|---|
| 审计写操作追踪扩展 | 当前覆盖 24 个**采购写端点**；其余写域（CRM/合同/报价/Shipment 生命周期/进化反馈）有枚举证据的排除清单，见本批侦察（commit message 或 §9 补充）。 |
| 审计过滤前端 | `loadAuditLog()` 目前只拉最近 100 条；API 已支持 entity_type/entity_id/actor 过滤，UI 未接。 |
| 待办审批前端动作化 | `GET /v1/trade/approvals/pending` 只读；`POST /v1/trade/approvals` 门面已就绪，UI 可加执行按钮。 |
| TODO.yml `unwrap-97-per-owner-triage` 更新 | 该条 evidence 标注的「唯一真实低风险簇 `nt_trade_inquiry.rs:200 partial_cmp(..).unwrap()`」**已被本批修复**（NaN 加固），triage 时可移除该簇。 |
| nt_shield 端口 TOCTOU flake | `nt_shield_agentic_scan` 两测试用「bind 探测→释放→重绑」（`interceptor()`）+ 真实 TCP upstream；全量并行下偶发撞端口（本批全量档 1 败已取证为 flaky，isolated 6/6 绿）。建议：retry-on-bind 或端口池 |
| 真 PG / MCP / 网关真两进程 | 沿 2026-10-17 complete 交接的剩余项，未动。 |

## 6. 阻塞点

- 无。环境竞争（他窗重型构建）只拖慢周期，不阻塞。

## 7. 给接手会话的话

- 恢复命令：先读本文件 → `git status --short` / `git bar` 核对 → 按 §3 表的 commit 看 `git show --stat`。
- 本批涉及文件（10，全部已提交/此处列明去向）：见 §8.2 表。
- ⚠️ 与前端（`frontend.html`）相关：视图函数簇在文件尾部；改前 `git diff <file>` 确认无他窗 WIP（共享工作树纪律）。
- ⚠️ 审计批的 handler 接线**只在业务写成功之后**调用；若要加审计到新端点，沿 `audit_or_warn` + `attach_audit_warning` 模式，别在失败分支调用。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `nt_worktree_gate.sh check` 输出（实测，22:31 收尾跑）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/ntbase_c1 | 39cb6819d | HEAD | 0 | 65M | 0M | no
/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/ntverify_c3 | dc3e79652 | HEAD | 0 | 16687M | 16594M | YES
/Users/neo/Downloads/neotrix/.worktrees/i6-verify-457add3ca | 457add3ca | HEAD | 0 | 2712M | 2647M | YES
[worktree-gate] ℹ️  **主树**：36 处未提交 | target 27305M（**只报告，不影响退出码**）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）
------------------------------------------------------------
[worktree-gate] worktree=3 个 | 合计 19464M | target 占 19241M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 2 个
[worktree-gate] ⚠️  2 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ♻️  target 累计 19241M ≥ 1024M ⇒ 零风险可回收：sh plugins/scripts/ops/nt_worktree_gate.sh clean
[worktree-gate] 💾 兜底 patch 存量：18 个 / 26M（超7天未认领 13 个，认领后自行删除）
```

- 本会话**新建**的 worktree：**0 个**（无需 prune）。现存 3 个 worktree 均**非本窗创建**：`ntbase_c1`（净、无活动）/ `ntverify_c3`（净、近 3h 在建、target 16.6G）/ `.worktrees/i6-verify-457add3ca`（他窗 neocode I6 验证树；22:25 跑时 1 处脏 → 22:31 收尾跑已净 = 他窗自行提交，非本窗操作）——**未动**（⛔ 他人 worktree 禁删）。主树 36 处未提交含他窗 WIP（只报告）。**勘误**：早前记录中的 `b11-verify-da67` 已被他窗自行收掉（非本窗操作），当前为 i6 树。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_web/api.rs` | 24 站点接线 + helpers + 3 新 handler + 关联反序修复 + 2 JSON 加字段 | ☑ 已提交（本批 hash 见 §3） |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs` | 3 路由 + OpenAPI×3 + 测试数组 | ☑ 同上 |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/frontend.html` | 审计视图（按钮 + `loadAuditLog`） | ☑ 同上 |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs` | V10 + 3 方法 + 2 测试 | ☑ C1 + C1b（防悬挂校验增量） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_audit.rs`（新） | 审计模块（链式哈希 + 5 测） | ☑ 同上 |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/mod.rs` | 注册新模块 | ☑ 同上 |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_inquiry.rs` | NaN 加固 | ☑ 同上 |
| `crates/neotrix-neobot/src/nt_trade_routes.rs` | 白名单 v10=68 | ☑ 同上 |
| `neotrix-core/tests/nt_trade_audit_e2e.rs`（新） | E2E（24 端点 + 元组 + 读回 + 负路径） | ☑ C1 + C1b（负路径断言增量） |
| `docs/plans/2026-10-17-trade-procurement-evolution-roadmap.md` | §1.2 增量盘点 | ☑ 文档提交（C2） |
| `docs/sessions/2026-10/handoff-2026-10-18-trade-procurement-p2.md`（新） | 本交接件 | ☑ 文档提交（C2，含 `.attest` sidecar） |
| `docs/sessions/README.md` | 索引行 | ☑ 文档提交（C2） |

### 8.3 门状态

- `nt_worktree_gate.sh check` 退出码（收尾 22:31 跑）：**3** =「target 体积 ≥1024M 可回收」提示（脚本 L144–146：dirty→4 / 体积→3 / 否则 0；收尾刻 **0 个脏 worktree**）。非本窗问题（本窗 0 worktree）；22:25 跑时为 4（他窗 i6 树当时脏），他窗自行提交后归 3。
- 本批验证链（部分于 C1 提交前发起、结果于提交后落账）：`cargo check -p neotrix --lib`（RC=0）+ `cargo check --test nt_trade_audit_e2e`（RC=0）+ `cargo test -p neotrix --lib -- nt_trade`（179/179）+ neobot（1133/1133）+ `nt_trade_audit_e2e`（1/1）+ `nt_trade_dual_e2e`（2/2）+ `cargo check --all-targets -p neotrix`（RC=0）+ 全量 lib 14143/1(flaky，见 §4)/41 + C1b 提交态 E2E 1/1 + C1b 提交态 trade 179/179。
- 门红归因：无本窗门红。`nt-neocode-rules` 1 告警为他窗 crate，零敏感。

### 8.4 记录硬核验（2026-10-18 增）

- ☑ **关键动作当轮硬验**：`git cat-file -t` → `commit`（C1=`1fe1c3ddc`；C1b=`0cce8c814`）；`git log -S` 归属自查：三符号（`audit_or_warn` / `trade_approval_action` / `trade_verify_audit`）各仅命中 `1fe1c3ddc`、`防悬挂关联` 仅命中 `0cce8c814`（两向均无卷入）；E2E 关联**读回** + 负路径断言（不只信 200）；`ls` 落盘核（本文件 + `.attest`）。

### 8.5 ⚠️ 环境事故：未提交改动被他窗路径级还原（2026-10-18 22:10:55）

- 事件：C1b 编辑落盘后（读回已见标记），两文件在**同一秒 22:10:55** 被改写回 C1 状态（mtime 完全相同；`git diff HEAD` 空；docs/README 未受影响；同刻他窗 WIP `nt_computer.rs` 等仍为 M ⇒ 精确针对本窗两文件，非全局操作）。
- 机理取证：`git stash list` 无新条目；`reflog` 无 HEAD 移动（path-scoped `checkout --`/`restore` 不留 reflog 痕）⇒ 判定为**某窗路径级还原**；⛔ 无法归因到具体窗口（遵守「错归因须书面纠正」纪律，不猜）。
- 对策：本窗改为**先提交后验证**（C1b `0cce8c814` 先行落库——提交后任何 restore 均为 no-op；E2E 验证随后在提交态执行，结果见 §4）。重放前已核实标记（`防悬挂关联`×2 / `PO-NOPE`×3），提交后 `-S` 自查仅命中 C1b。
- 教训：共享工作树下**未提交改动可被任意窗口路径级抹除且不可追责**；⇒ 长验证窗口的任务应**尽早提交**（fix-forward 优于 silent loss），并把「提交前后两态」证据分开记录。
- ☑ **时间戳实测**：`date` 现取 `2026-10-18 22:31:39 +0800`。
- ☑ **三载体对账**：`nt_molt.py --check` OK（6 条在账，advisory 0；收尾 22:31 实测——较会话早前 7 条为他窗蜕皮漂移，无违规）；本交接件状态表 ≡ §8.2 表；session 侧无已完成滞留（本文件即工单）。
- ☑ **重章**：`nt_handoff_attest.py stamp` + `verify` rc=0（sidecar 同提交）。

## 9. 经验吸收（experience-tree 五阶段，2026-10-18 22:44）

- **通道判定**：launchctl 无 Rust daemon（pending 消费者未常驻；ps 仅见他窗 cargo）⇒ 走 CLI 直落（协议 MUST 步骤 `neotrix-experience absorb`），**不投** `pending-absorb.json` 槽（防双吸重试回路）。
- **落盘**：`session_id=sess_1792334481_04ae5126` · `cycle=trade-p3-audit-2026-10-18` · **6/6 写入**；自动蒸馏触发（未蒸馏 772 ≥ 阈值 60 ⇒ 2 蒸馏组 / 6 条标记 distilled / 2 能力模式 + 1 意识体维度 insight）；3 条提升 signal=0.76（consciousness_tree / meta_cognition）+ 4 条迭代目标写入 `.neotrix/capability_registry.json`；observation chunk 0（849 tokens / 6 sources）；field v327→v329。原始输出存证 `/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/absorb_trade.out`。
- **6 条目**（均带 file:line 级 evidence）：E1 共享树未提交改动被他窗路径级抹除·取证三件套（NT-META）｜E2 反脆弱收尾纪律「先提交后验证」+ 编译态 marker 协议（NT-META）｜E3 flaky 零重建定性法（`deps` 测试二进制 `--exact` ×N + 读测试体，NT-META）｜E4 门 rc 语义只信脚本源码取证（NT-META）｜E5 关联写操作防悬挂纪律 + 负路径断言（NT-ACT）｜E6 E2E 抓真 bug 链（反序→读回→防悬挂，NT-ACT）。
- **反馈**：6 条 route 登记——⚠️ 首次用 `list --cycle` 显示的 key **末位被截** ⇒ ghost 门正确拒绝 6/6（**门有效性活证据**）；改从 `knowledge.db` 直取真实 key 后 6/6 登记成功。`route-verify` = **0 幽灵 / 127 条**。检索回放三证：`悬挂外键` → E5（μ=25.0）+[关联]E6；`路径级 restore` → E1（μ=45.6）+[关联]E2；`先提交后验证` → E2（μ=18.8）+[关联]`branch_2059`（2026-10-12「工作树产出被抹」同族 ⇒ **本事故为已知问题类再现，非新病**）。
- **核心建议（给下一轮/下一窗）**：
  - **R1** 长验证窗口（≥10min）一律**先提交后验证**：提交后任何 restore/checkout 成 no-op；验证仍必须先于任何文档声明完成，若红 fix-forward。
  - **R2** flaky 定性用**零重建法**（`deps` 二进制 `--exact` ×N + 读测试体找环境依赖），先定性再决定改不改，勿盲改。
  - **R3** 门 rc/数字漂移**先读脚本源码**取证（rc 4→3 实证），再解读现场。
  - **R4** 共享树归属双查（`-S` 双向）+ ⛔ 不在 index 上做拆分（`--only` 取工作树内容）。
  - **R5** 域内推进序：审计过滤 UI + 审批动作化（§5 前两条·前端缺口）→ PG/MCP 真两进程（按路线图）。
  - **R6** `neotrix-experience` 务实坑：`list` 显示 key 不可直接复制（末位截断）；机器取真 key 走 `knowledge.db` `branch_%` 直查（`route` 门会拒截断 key，见上）。
- **重章**：本节追加后 re-stamp，`verify` rc=0，sidecar 随 C2b 同步提交。

## 10. R7–R15 执行留痕（小批直改主树，2026-10-18 23:00–23:47）

> 承接 §9 第二批核心建议（R7–R15，交付于对话）；修复提交 `54b6d5996`（5 文件 +38/-27）。
> R7 边界：本批为小批 ⇒ 主树直改（批树留给长批）；R8 实践：构建前 `nt_mem_gate.sh`=OPEN + 目标锁排队（见 10.5）。

### 10.1 修复台账（逐条证据）

| # | 内容 | 落点 | 证据 |
|---|---|---|---|
| R12a | dual e2e 网关起服「探端口→drop→重绑」TOCTOU ⇒ 换端口重试 ≤3；`wait_ready` 改 `bool`（调用方持重试语义） | `tests/nt_trade_dual_e2e.rs` | Round B（3m45s）audit 1/1 + dual 2/2 绿；零重建直跑 ×5 全绿（0.04–0.08s/次；重试分支为兜底、本批未被触发） |
| R12b | nt_shield flake **根因根治**（升级于原建议的 retry）：`start()` 回读实际绑定地址 + 测试改绑 `:0` ⇒ 探端口竞态窗口结构性消失 | `shield_core/http_proxy.rs`、`nt_shield_agentic_scan.rs` | Round A（8m14s）模块 11/11（含原 flaky）；原 flaky 零重建 isolated ×5 全绿（0.21–0.25s）。概率性病单跑不构成证明——窗口已消除，待下次全量档复验 |
| R14 | `list` 去 key 40 字符截断（截断致复制即被 route ghost 门拒） | `bin/experience/exp_query.rs` | A/B 对照：旧件 44 字符（40 截断）vs 新件 45 字符（41 全 key），6/6 一一对应（`_0_f3501f`…`_5_4d69e9`）；重装件 `cmp` ≡ 23:40 干净重建件；query 输出不受影响 |
| R15 | `entry/update.rs` `success/err` 导入按 `self-update` 门控（他窗 `dcf06d568` 遗留默认构建告警） | `neotrix-core/src/entry/update.rs` | 默认腿（Round A）零告警；self-update 腿（touch 强制重播）WARN_COUNT=0、update.rs 0 命中 |

### 10.2 R13 验收口令（本域，后续照跑）

- 窄口令：`cargo test -p neotrix --test nt_trade_dual_e2e --test nt_trade_audit_e2e`（本批全绿：Round B + 零重建直跑 ×5）
- 域内过滤：`cargo test -p neotrix --lib -- nt_trade`（C1b 时 179/179）
- CI 口径：`.config/nextest.toml` `profile.t2`（tests/ 分片）↔ `ci.yml` nextest `--test '*'` —— 本批再次核对 ✓

### 10.3 「探端口→释放→重绑」全仓甄别（R12 取证交付）

判据：`TcpListener::bind("127.0.0.1:0")` 命中 **14 文件**；`drop(probe)` 子模式 = **3 文件 4 处**：

| 处（文件:行） | 处置 |
|---|---|
| `tests/nt_trade_dual_e2e.rs` ×1 | ✅ 本批修（R12a） |
| `nt_shield_agentic_scan.rs::interceptor` ×1 | ✅ 本批根治（R12b） |
| `crates/neotrix-neobot/src/nt_gateway/mod.rs` :1725、:1803（内置测试 ×2） | ⏳ 下一批（同型：换端口重试 ≤3） |
| 余 11 文件 | bind-and-use（不释放端口），留档不修 |

### 10.4 未执行项（明示下批）

- **R9**（ID newtype）／**R11**（converter 往返测试）：P2，需独立批次（避免在刚封的审计域上叠加扩散面改动）；
- **R10**（审计接线门）：新门须先证明会失败（合成夹具 + 变异证据），单独立项；
- 10.3 表末 nt_gateway ×2 处。

### 10.5 环境纪事（他窗活动与责任区分）

- 他窗 `ntverify_c3` 全程 `--all-targets/--lib --tests` 在跑：cargo 目标锁自动串行，本批 3 轮构建 = 8m14s / 3m45s / 1m27s；
- 他窗 neocode WIP（`crates/nt-neocode-rules`，23:37 仍在编辑）于 23:2x–23:3x 引入瞬时 E0432 ⇒ Round C 首跑受阻，第二次即通过（**中间态，非本批缺陷**）；
- 他窗 nt_shield_stealth_net 活动于 22:53（`proxy_heartbeat.rs`/`ip_rotator.rs`）与本批改的 `nt_shield_agentic_scan.rs` 非同文件，按文件级约定避让；
- 门记录：`nt_lock_audit.py` 重跑（.rs 已改）= **可疑 0 处**（23:45 实测）；内存门 OPEN（构建前）。
- 重章：本节追加后 re-stamp，`verify` rc=0；新章 sha 见同名 `.attest`（§9 时代章 sha=2078af965587…）。
