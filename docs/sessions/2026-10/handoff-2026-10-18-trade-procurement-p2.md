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
| 审计写操作追踪扩展 ✅ 批 IV（§14） | 9 条落库写域（客户×3/订单/物流×3/合同/进化）已接线 ⇒ **wired 25→34 / 豁免 16→7**（余 7 条纯计算/预览，结构上不可能写）；e2e want 30→39 全绿。 |
| 审计过滤前端 | `loadAuditLog()` 目前只拉最近 100 条；API 已支持 entity_type/entity_id/actor 过滤，UI 未接。 |
| 待办审批前端动作化 | `GET /v1/trade/approvals/pending` 只读；`POST /v1/trade/approvals` 门面已就绪，UI 可加执行按钮。 |
| TODO.yml `unwrap-97-per-owner-triage` 更新 | 该条 evidence 标注的「唯一真实低风险簇 `nt_trade_inquiry.rs:200 partial_cmp(..).unwrap()`」**已被本批修复**（NaN 加固），triage 时可移除该簇。 |
| nt_shield 端口 TOCTOU flake | `nt_shield_agentic_scan` 两测试用「bind 探测→释放→重绑」（`interceptor()`）+ 真实 TCP upstream；全量并行下偶发撞端口（本批全量档 1 败已取证为 flaky，isolated 6/6 绿）。建议：retry-on-bind 或端口池 |
| 真 PG / MCP / 网关真两进程 | 沿 2026-10-17 complete 交接的剩余项，未动。 |

> 2026-10-19 状态注：行 1 由批 IV（§14）完成；行 2/3 已由 §13.1/§13.2 落地（过滤控件 + 动作化按钮；探针复跑 rc=0）；行 4 已由 §13.4 核销；行 5（nt_shield TOCTOU flake）与行 6（真两进程）仍为下批候选。
> 2026-10-19 状态注②（批 V，§15）：行 5 **核销**——R12b 已根治端口 TOCTOU（interceptor 绑 `127.0.0.1:0` + `start()` 回读 `local_addr`，代码在位已核实），并有连续两次全量档零红（§11.3 `14169/0/41`、批 V `14198/0/41`）佐证；再现红按 §12.2 升级条款处理。行 6 **两进程已真跑并全绿**（真 `neotrix serve` + `neobot gateway` smoke：A 建→B 读→C 审计→D 直连复核；期间抓出并修复 serve 启动崩溃，根因/修复见 §15.3/§15.4）。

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

## 11. P2 续批：nt_gateway 7 处根治 + R10 门 + R11 往返测试（2026-10-19）

> 承接 §10.4：**R10 ✅ 本批（11.2）· R11 ✅ 本批（11.3）· nt_gateway ✅ 本批（11.1，口径勘误 2→7）· R9 ⏳ 推迟**（设计说明见 11.4，全文落 `docs/plans/2026-10-19-r9-id-newtype-deferred-design.md`）。
> 纪律沿革：三提交均「先提交后长验证」（防他窗扫走，红则 fix-forward）；验证全程 wait-for-cargo 串行（等锁 1245s）；链脚本 `$T/r11_verify.sh`、日志 `$T/r11_verify.log`。

### 11.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

| # | Commit | 内容 | 规模 |
|---|---|---|---|
| 11-A | `3333ecff4` | nt_gateway 测试起服 TOCTOU 同型根治：双 helper（`spawn_test_gateway_at` 配置版 + `spawn_test_gateway` tag 版，换端口重试 ≤3、三败 panic）统一 7 站点 | mod.rs 单文件 +60/−194 |
| 11-B | `677f33830` | R10 贸易写端点审计接线门（核 `ops/nt_trade_audit_wiring.py` 259 行 + 壳 `check-trade-audit-wiring.sh` + registry 登记 1 行） | 3 文件 +277 |
| 11-C | `9af07e717` | R11：converter 两处漏字段补齐 + `mod trade_json_roundtrip_tests`（6 测） | api.rs 单文件 +288 |

- 11-A 提交信息笔误：「统一 walker⇒重试 helper」应为「统一 探端口→释放→重绑 ⇒ 重试 helper」；**不改写历史**，以此勘误。
- 归属自查（08:29 实测）：`git cat-file -t` 三提交 = `commit`；`git log -S` 三符号各**单命中**：`spawn_test_gateway_at`→11-A、`check-trade-audit-wiring`→11-B、`trade_converter_往返_采购订单`→11-C（无他窗卷入）。三提交后他窗提交持续叠加（正常共享链）。

### 11.1 nt_gateway：原「×2」口径勘误为 **7 处**（截断漏报）

- §10.3 表记「`:1725、:1803` ×2」——实为 **7 处**同型（probe→drop→run_server 自绑 TOCTOU）。提交态复核：`git show HEAD:…nt_gateway/mod.rs | grep -n spawn_test_gateway` = 2 定义 + 1 内部调用 + **7 调用点**。
- 成因：当时枚举截断（`| head -N`）⇒ 只见前 N 行测试占位。**教训与 R-GRAN 同族**：截断的 grep 只能支持「存在某调用点」，**不能**支持「共 N 处」这类整体断言。
- 播种类 2 站点（wait 类与 `live_gateway_with_stub`）保留本地 cfg 走 `_at` 形态（store 非 Clone；`temp_dir` 逐次唯一故不可共享同目录）。
- ⚠️ **该模块被 `#[cfg(feature = "gateway-http")]` 门控**（`crates/neotrix-neobot/src/lib.rs`）⇒ 默认构建不含它；真实验证姿势与一次假 PASS 实录见 11.3。

### 11.2 R10 门：判读表与自证

- **口径**：server.rs 路由表 `post/put/delete/patch(api::trade_*)`，按 `trade_` 前缀过滤（不过滤会混入同注册 18 个非贸易写 handler——首轮空 allowlist 实测发现）；判据 = handler 函数体须含 `audit_or_warn` 或带理由豁免；allowlist 只许收窄。
- **实测（rc=0，08:29:08）**：`写端点 41 / 已接线 25 / 未接线 16（豁免 16）`。25 = 审计链 24 + approvals 门面（与 `nt_trade_audit_e2e` 的 24 端点合同吻合）；16 豁免 = 9 落库·域外（客户/订单/物流/合同/进化面）+ 7 纯计算预览（无 State 注入或 `_state` 未用）。**两处「日后补持久化须重判」标记：`trade_evolution_feedback`、`trade_procurement_strategy_feedback`。**
- **自证（新门先证明会失败）**：`--selftest` rc=0「全对」= 五向：活态绿 / 未接线指名红 / 摘审计回归红（变异）/ 空写路由红 / handler 定位失败红；建门当日先**空 allowlist 跑真树得 34 红名单**再逐条判读收窄 ⇒ 非空性有实证。
- **门记录**：`--strict` 真树 rc=0；元门 `--only check-trade-audit-wiring.sh --allow-dirty` rc=0（已登记 1 / 未登记 0 / 恒红 0 / 探针执行失败 0）。
- ⚠️ 同文件他窗动态：08:27 后 registry 另有他窗未提交行（`check-action-contract.sh`），**非本批**；本批行已随 11-B 入链（`git show HEAD:…tsv | grep -c trade-audit` = 1）。

### 11.3 R11：两处真缺口 + 往返测试 + 验证链（含假 PASS 与 flake 两条实录）

**缺口**（程序化逐字段覆盖核对抓出，非猜测）：

1. `purchase_inquiry_to_json` 漏 `SupplierQuote.inquiry_id`（必填 `String` 无 default ⇒ 该 converter 自身输出**无法**反序列化回实体）；
2. `payment_to_json` 漏 `PaymentProof.bank_slip`（Option ⇒ 静默丢值：上传留痕后 API 读不回）。

两处纯增量补齐。`risk_flags` 扁平化（`Vec<RiskFlag>`→code 串列表）是**设计**：测试先钉住映射、再验证其余字段全等。

**测试**：`api.rs` 内 `#[cfg(test)] mod trade_json_roundtrip_tests`（converter 是 api.rs 私有 fn 故同文件落测）；6 测 = converter 输出 → `from_value` 回实体 → `to_value` 与原件全等；覆盖 PO / 货运 / 询价 / PR / 补货 + 付款扁平化钉死版。**编译前静态核验**（免构建）：10 结构体字段集 ×夹具**逐字段零差**、9 枚举所用变体全存在。

**验证链（09:08:32–09:09:50）**：

| 步 | 命令 | 结果 | rc |
|---|---|---|---|
| [1] | `cargo test -p neotrix --lib -- trade_converter_往返` | **6/6 过**（0.01s） | 0 |
| [2] | `cargo test -p neotrix-neobot --lib -- nt_gateway` | ⚠️ **0 测（假 PASS）**见下 | 0 |
| [3] | `cargo test -p neotrix --lib -- nt_trade` | **179/179 过**（0.26s） | 0 |
| [4] | `cargo test -p neotrix --test nt_trade_audit_e2e` | **1/1 过**（0.04s） | 0 |
| [5] | `cargo test -p neotrix --lib`（全量） | **14169 过 / 0 败 / 41 ignored**（68.95s；兼 R12b 复验） | 0 |

**⭐ 假 PASS 实录（步 [2]，方法论增量）**：`-- nt_gateway` **选 0 测且 rc=0**——因为该模块被 `#[cfg(feature = "gateway-http")]` 门控（默认构建根本不编译它），且测试名不含「nt_gateway」字样（模块路径含）。⇒「rc=0 的空跑」= **结构性不可能失败的步骤**。**纪律**：① 跑测试必须断言**选中数 > 0**；② 过滤器用**路径**（`nt_gateway::tests`）不猜词；③ 先 `--list | grep -c` 验证非空。（建议并入 `RUST-STANDARDS.md §17.11`。）

**步 [2′] 正确姿势重跑**（`cargo test -p neotrix-neobot --lib --features gateway-http -- nt_gateway::tests`；脚本 `$T/neobot_gw_verify.sh` 内置「选中 0 即失败」防护）：

- **首跑 32 选中 / 31 过 / 1 红**：`chat_sse_断连桩侧速见掉线`（panicked at `mod.rs:2443`「桩必须观测到掉线或读完: Timeout」；套件走满 15.11s = 该测独占 `recv_timeout`）。
- **定性（R2 零重建）**：isolated `--exact` **×15 全绿**（0.14–0.20s/次）+ 全套件 **4 连绿**（32/32，0.26s/次）⇒ **低概率时序性 flake**（机制假说：取消路径稀有交错 ⇒ 桩写阻塞 ⇒ 15s 超时先到）；非本批 helper 所致（isolated 走的即本批 helper 路径）。
- 该测出自 `90376c273`（gap2-b2c）；CI 矩阵有 `gateway-http:neotrix-neobot` 档（`ci.yml`）覆盖该模块，但**默认本地全量档不含它**（默认与 feature 是两套测试世界）。
- **修复方向（交 B2c 域/下一批）**：加固 stub 信号/超时机制或先复现定位；**本批不修**（非本批改动面，测试先于本批存在）。

### 11.4 R9 推迟设计说明（摘要）

全文：`docs/plans/2026-10-19-r9-id-newtype-deferred-design.md`（宏代码、P0–P5 分阶段、验收与变异验证、备选评估俱全）。

- **动机（实证）**：P3-3 批 associate 参数反序缺陷——store 签名 `(shipment_id, po_id)` 两参同为 `&str` ⇒ 编译器静默通过、运行时恒 400、单测/dual_e2e 均未拦住；ID newtype 后该行**编译不过（E0308）**。
- **规模实测**：store `&str` id 参数 **45**；域内 id 字段 **156 / 27 文件**（购买链 5 文件 46）；api.rs 裸 String Path/Query **57**。
- **设计要点**：`trade_id!` 宏生成 newtype + `#[serde(transparent)]`（JSON/DB 零变化、**无 schema 迁移**）；P1–P4 必须**单提交原子**（中间态 = 全仓 E0308 风暴）；**R11 的 6 个往返测试 = 现成安全网**（透明序列化下必须仍全绿）。
- **改判条件**：① 工作树近净；② 冻结期 ≥1 构建周期；③ 本窗独占原子提交窗口；④ **P0（newtype 定义文件）无依赖、随时可先行**。

### 11.5 环境与收工自查（2026-10-19 08:29–09:17 实测戳）

- **worktree 门**：08:30 首跑 rc=4（他窗 `ntprobe_hooksv2` 脏、3841M）→ **09:17 收工复跑 rc=0**（该 worktree 已被他窗自行清掉；现存 1 个 `ntfmt_c` 干净、**非本窗**；本窗 0 创建 0 删除）。
- 主树未提交：35 处（08:30）→ 22 处（09:17）= 他窗 WIP + 本窗本文档/R9 文件（随本批提交）；target 30401M（只读项）。
- `nt_lock_audit.py`（api.rs 改后重跑）= **可疑 0 处**（08:29）；命名门 rc=0（api.rs 未点名；baseline 1533→1529 为他窗改善）；层门 rc=0（0 violations）；`nt_molt.py --check` rc=0（7 条在账，advisory 0，08:30:45）。
- 他窗活动：`fire_session_end_shared_budget`、`--tests --no-fail-fast` 全量枚举、neocode、release 构建持续起新构建；本批全部构建 wait-for-cargo 串行。
- **重章**：本节追加后 re-stamp（`verify` rc=0；新章 sha 见同名 `.attest`；§10 时代章 sha=3c0588f08f1c）。

## 12. 续批 II：R9-P0 落位 + flake 深定性（2026-10-19 09:20–09:4x）

> 承接 §11.4 改判条件④（「P0 无依赖、随时可先行」）。本批 = R9-P0 单点落位 + flake 定量/静态否证；**R9-P1+ 仍冻结**（等 §11.4 条件①工作树近净/②冻结期/③原子窗）。

### 12.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

| # | Commit | 内容 | 规模 |
|---|---|---|---|
| 12-A | `314eb2f30` | R9-P0：`nt_trade_ids.rs`（宏 + 8 newtype + 5 单测）+ `nt_act_trade/mod.rs` +1 行 | 1 新文件 156 行 + 1 行 |
| 12-B | （本提交） | 本节 + 设计文档 §3.1 勘误注 + attest 重章 | 3 文件 |

- 归属自查（09:35:20）：`git show --stat 12-A` = 只 2 文件；`git log -S "nt_trade_ids"` / `-S "trade_id!"` 各 2 命中且**全为本窗**（= §11 docs〔含设计文档提及〕+ 12-A），无他窗卷入。

### 12.1 P0 实施要记（三条实测）

1. **设计文档 §3.1 草图陷阱（已勘误入库）**：`trade_id!(/// 文档 Name);` **单行不合法**——`///` 是行注释，吞掉同行 `Name);` ⇒ rustfmt 报 8 处 unclosed delimiter。实现改多行形态（`///` 独占一行）。⇒ **「先 fmt 后 build」价值实证**：rustfmt parse 充当语法烟测，构建前一步拦下，省一次全量编译。
2. **验证**：`cargo test -p neotrix --lib -- nt_trade_ids` = **running 5 tests / 5 passed / 0 failed**（`14218 filtered out`，rc=0）——沿 §11.3 假 PASS 纪律，**选中数 5>0 成立**才判绿。
3. **触点纪律**：写前 mod.rs 已静默 15min（mtime 09:13:24 = 他窗 C23 批最后触碰）；插入点在该批 clippy scoped-allow 注释区**上方**，未触碰他窗行；R-P16 复读复核 ✓（mod.rs:23-24、八型调用区、tests 区）。

### 12.2 flake 深定性（`chat_sse_断连桩侧速见掉线`，B2c 守门⑬）

**定量**（免 cargo 直跑二进制 `4770a1c0`〔含本域 nt_gateway 修复〕）：

| 批次 | 轮数 | 红 | 说明 |
|---|---|---|---|
| 本日首测 | 10 | **1**（run#2） | ⚠️ 当时只 grep FAILED 未存全文——**纪律缺口，本批立规「红必存全文」** |
| 同二进制对拍 | 60 | 0 | |
| 猎捕长跑 | 250 | 0 | 逐 50 播报；捕红即存 `$T/flake_hunt_red_*.log` |
| §11.3 首跑（同日 09:08） | ~5 | 1 | 断言行 = `mod.rs:2443` `recv_timeout(15s)`＝连「读完」信号都未到 |

⇒ 当前构建 **1/320 ≈ 0.3%**；本日合计 **2/≈325 ≈ 0.6%**。（另有 85 轮误跑在旧构建 `08c7a161`〔Oct 18，不含本域修复〕⇒ 不计入。）

复现一行：`for i in $(seq 1 250); do <bin> nt_gateway::tests | grep -q "0 failed" || echo RED; done`。

**静态否证**（读码）：取消链三大腿全在——`watch_disconnect`（20ms 轮询 `tx.is_closed()`→`stop.cancel()`，mod.rs:120-140）/ 引擎可取消读循环（≤50ms 醒来）/ 引擎 drop ⇒ 上游 FIN；正常路径全链 ≤~150ms（isolated 0.15s 实证）。**未找到任何静态逻辑缺口**。首红指纹（recv_timeout 而非 <3s 断言）= 连「读完」（10s）都未到 ⇒ 桩线程被拖 >15s（均值 sleep >75ms）⇒ **调度饥饿类**，非取消链逻辑漏。

**决定：本批不改**。① 机制未定位 ⇒ 任何 retry/超时加固都是对他窗（B2c）门的猜测性改动；② retry 路径常态不可触发 ⇒ 无法验证（对偶「新门先证明会失败」＝「新机制先证明会执行」）；③ 不动 §11.3 原判（交 B2c 域）。**判读增量（升级条款）**：未来任何红**必须存全文**——`recv_timeout` 红 = 饥饿类（重跑即可）；**`<3s` 断言红 = 取消链真漏（产品缺陷信号，升级排查）**。

> **批 V 增补（2026-10-19 11:1x）**：旁证数据点——neobot 网关侧全套（gateway-http）`32/32` 一次通过（绿），无新红；分母与主判据不变（不并入），升级条款不变（红必存全文；`<3s` 断言红才升级）。

### 12.3 环境与收工自查（2026-10-19 09:2x–09:4x）

- `nt_lock_audit.py`（P0 落位后重跑）= **可疑 0 处**（rc=0）；命名门 rc=0（baseline 他窗改善 1533→1529）；层门 `--strict` rc=0（0 violations）；TODO.yml 无 R9 条目 ⇒ 未动。
- **worktree 门 rc=3**（非本窗债）：他窗 `ntprobe_f7`（近 3h 有 .rs 改动 ⇒ 判定在用，勿删）+ 主树他窗 WIP；worktree「带未提交改动 = 0 个」；本窗 0 创建 0 删除。
- 主树未提交（本批收尾）：= 本窗设计文档 1 处（随 12-B 入链）+ 他窗 3 处。
- ⚠️ 本批踩坑记录：`plugins/scripts/wait-for-cargo.sh` **无执行位**（`permission denied` rc=126；cargo 直接起跑）——**下次用 `bash <路径>` 调用**。
- 他窗动态：本批期间落地 `db9cc5b80`（neocode 断言加严）、`5a65365bc`（F7 重落地）、`7af0857ff`（§9.16 交接）；分支发生一次**仅 docs 段重基**：本窗 §11 三码提交哈希**未变**（`3333ecff4`/`677f33830`/`9af07e717`），§11 docs 被重写（`284014ee5`→`4e19aaf08`，C23 `15cd31879`→`eab5fa55c`）。
- **重章**：本节追加后 re-stamp（`verify` rc=0；新章 sha 见同名 `.attest`；§11 时代章 sha=`b60a7308cf2b`）。

## 13. 续批 III：审计过滤前端 + 审批动作化 + e2e reject（2026-10-19 09:4x–10:2x）

> 承接 §5 表第 2–4 条（审计过滤前端 / 待办审批前端动作化 / TODO.yml unwrap-97 更新）＋ 门面 reject 的 e2e 补证据（此前仅读码）。**R9-P1–P4 继续冻结**（§11.4 改判条件②「冻结期 ≥1 构建周期」未满足——他窗主树全量测试在跑、HEAD 活跃）。

### 13.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

| # | Commit | 内容 | 规模 |
|---|---|---|---|
| 13-A | `2f2730995` | 审计过滤前端 + 审批动作化 + e2e reject 两分支 + TODO 核销 | 3 文件 162+/14− |
| 13-B | （本提交） | 本节 + attest 重章 | 2 文件 |

- 归属自查（10:06）：`git show --stat 13-A` = 恰 3 文件、零夹带；`git log -S "auditFilterRow"` / `-S "rejectWithReason"` 各 1 命中且**全为 13-A**；提交后 `git diff HEAD -- <三文件>` 空。

### 13.1 审计过滤前端（`frontend.html` +86/−9 · 7 hunks）

- `#auditFilterRow`：actor / entity_type（datalist 5 真值：purchase_request·purchase_inquiry·purchase_order·supplier_onboarding·payment）/ entity_id / limit（1..500）+ 查询/重置。
- `loadAuditLog` 重写（URLSearchParams）；筛选行**仅审计视图显示**（loadCostReport/loadApprovals 进入时隐藏）。
- 服务端 filters 回显渲染「筛选（精确）」；空态二分：「无匹配记录」vs「暂无审计记录」；截断标 `N+`。
- **契约取证（读码，非猜）**：审计查询 `entity_type/entity_id/actor/limit` **精确匹配**（SQL `=?1`；默认 50、clamp 1..=500）——`api.rs:5819+`、`nt_trade_store.rs:1518+`。

### 13.2 审批动作化（同文件）

- `doApproval(entity,id,outcome,extra)` 统一提交 + `confirmApproval`（确认框）+ **`rejectWithReason`**（showPrompt **必填原因**；PR→`note`、准入→`reason`）+ 4 组动作按钮。
- **`actor:'ui'` 显式入审计**；成功后 reload + `audit_warning` 回显。
- 门面契约：POST `{entity,id,outcome,actor?,note?,reason?}`（`api.rs:5613+`）。
- 生产接线：`frontend.html` → `include_str!`（`server.rs:14`）→ `handle_frontend`（:224）→ `route("/")`（:604）。

### 13.3 e2e 补门面 reject 两分支（`nt_trade_audit_e2e.rs` +74/−3 · 5 hunks）

- PR-T3：create → reject（boss3, note）→ 断言 `status=Rejected` + `rejection_reason` 回读。
- onb4（"Delta Alloys","buyer3"）→ reject（gm3, reason）→ 同断言。
- want **28→30**；文件头 doc 注释计数同步（PR×3 / 准入×4 / reject×2）。
- **运行证据（run2）**：`cargo test -p neotrix --test nt_trade_audit_e2e` = `running 1 test` → `1 passed; 0 failed`，**RC=0**——**选中数 1>0**（§11.3 假 PASS 纪律）。

### 13.4 TODO unwrap-97 核销

- `nt_trade_inquiry.rs:200` 的 `partial_cmp(..).unwrap()` 已由 `1fe1c3ddc` 修为 `.unwrap_or(Ordering::Equal)`（现 `:205-209` 含「NaN 安全」注释）⇒ 按 §5 行 4 指引改写 TODO.yml 该条为**核销记录** + `updated: 2026-10-19`；`nt_molt.py --check` rc=0（8 条在账）。

### 13.5 诚实边界

- ⚠️ **UI 行为未做浏览器实测**——证据链 = ① `node --check`（提取 script 27,033 chars）rc=0；② 静态绑定审计（26 handler / 61 element id / 8 探针，`$T/check_frontend.py`）rc=0；③ 服务端契约读码取证（§13.1/§13.2）。**DOM 交互逻辑未经真实浏览器/真两进程验证**。
- e2e reject 两分支为**真跑证据**（非读码推断）。

### 13.6 环境并发：signal 9 取证（本批最大环境事件）

- **事件**：e2e run1（09:59:44）rustc 被 **SIGKILL**（`sccache: Compile terminated by signal 9`；RC=101；无任何 rustc 诊断输出 ⇒ 击杀形态、非编译错误形态）。
- **取证链**：① 系统日志 09:55:00–10:00:30 共 27 条 memorystatus 击杀行，**零 rustc、击杀时点（09:59:4x）无任何击杀**（全部为 09:57 时段 idle-exit 小守护进程）⇒ 排除 jetsam；② 本仓 `plugins/scripts/cargo-clean-locks.sh:11` = `pkill -9 -f rustc`（:10 同款 `pkill -9 -f cargo`；入库 `399812d27`）＝标准「清锁」脚本、**无差别击杀全机 rustc**；③ 击杀后 ≈10s 有新 cargo 启动（ps et 反推 ≈09:59:54）。
- ⇒ **最高匹配解释 = 外部清锁动作顺带击毙**；执行者无法证明（多窗作者同为 openhands、git 元数据分不出窗口）——按纪律**只记机制+时点，不点名**。
- **处置**：run2 原样重试（10:02）→ **全绿**（§13.3）⇒ 坐实非代码错误、内容未变。
- ⚠️ **给后续窗口的信号**：多窗并行时 `cargo-clean-locks.sh` 是**破坏性**操作（会杀他窗飞行中的编译）；无证据时优先等锁自解。

### 13.7 环境与收工自查（2026-10-19 09:4x–10:2x）

- 门记录：`nt_lock_audit.py`（e2e `.rs` 改后重跑 + 收工复核）rc=0 可疑 0；`nt_molt.py --check` rc=0（8 条在账 advisory 0）；R10 审计接线门（`check-trade-audit-wiring.sh`）rc=0 PASS；命名门 rc=0（baseline 1533→1529 为他窗改善）；层门 `--strict` rc=0——后两项为批内 09:5x 实测（其间无 .rs 变化）。
- 静态验证：`node --check` rc=0；`check_frontend.py` rc=0（26/61/8）。
- `nt_worktree_gate.sh check` = **rc=3**（非本窗债，同 §12.3 形态）：`ntprobe_f7`（脏 0 / ~5.4G / 近 3h 有活动 ⇒ 勿删）+ 主树未提交 **19 处 → 9 处**（09:4x 首跑 → 10:21 终态复跑；全他窗 WIP，他窗 B 批入链后收敛）；worktree「带未提交改动 = 0」；本窗 0 创建 0 删除。
- 他窗动态：本批期间落地 `566ba416d`（desktop-ui 设置面）、`e44c6657e`（吸收 yomado docs）、`917e8810f`（B 批 12 条整合红收敛——nt_shield/kb_core/pipeline + 8 测试；**经核对零触碰贸易域**：「t4 busy_timeout」实为 `KnowledgeBase::open` ⇒ 本批 e2e 证据对贸易面继续有效）+ `c902d37d8`（todo 台账）；`b_verify2` 主树 8 目标测试 RC=101（2 红全为其 WIP：`memory_pipeline` / `test_stealth_net_e2e`，与本批无关）。
- **下批候选**：R9-P1–P4（等 §11.4 条件①–③）· flake 族（B2c `chat_sse` §12.2 升级条款 + nt_shield 端口 TOCTOU §5 行 5）· §5 剩余（审计写域扩展 / 真 PG·MCP·网关两进程）。
- **重章**：本节追加后 re-stamp（`verify` rc=0；新章 sha 见同名 `.attest`；§12 时代章 sha=`dab7bd237b7b`）。

## 14. 批 IV：审计写域扩展（客户/订单/物流/合同/进化 ⇒ wired 34）

> §5 行 1 完成。提交 `d3c172602`（4 文件 254+/41−）。

### 14.1 接线（api.rs，9 handler）

- 惯例与既有 24+approvals 一致：业务写成功后、同一把 store 锁内 `audit_or_warn(&mut guard, "api", <action>, <entity_id>, <id>, None)`；失败经 `attach_audit_warning` 并入响应。
- 清单：`("customer","create",&profile.id)` · `("customer","add_contact",&customer_id)` · `("customer","record_interaction",&customer_id)` · `("order","create",body.id)` · `("shipment","create",&rec.id)` · `("shipment","add_event",&id)` · `("shipment","cancel",&id)` · `("contract","approve",&review.contract_id)` · `("evolution","execute",&deal.id)`。
- 两处实现细节：① order 的局部 `id` 变量在 uuid 兜底时恒 `""`（生成后未回写）⇒ entity_id 改为从 body 读回；② evolution 的 warning 须循环外 `let mut audit_warning: Option<String> = None` 承接后再 attach。

### 14.2 门（R10）与前端

- `nt_trade_audit_wiring.py`：ALLOWLIST 删 9 条 ⇒ 实测 **写端点 41 / 已接线 34 / 未接线 7（全豁免）→ PASS**；`--selftest` 五向全对。余下 7 条均为纯计算/预览面（无 State 或 `_state` 未用 ⇒ 结构上不可能写）。
- `frontend.html`：审计 `datalist` 5→10（+customer/order/shipment/contract/evolution）。
- 前端证据：`node --check`（提取 script）rc=0；§13 同款 `check_frontend.py` 于本批终态复跑 **rc=0（26 handler / 61 id / 8 探针，missing=[]）**。

### 14.3 e2e 扩展（`nt_trade_audit_e2e.rs`，真跑证据）

- 新增驱动块：客户 create→联系人→互动→订单→货运单→事件→取消→合同审批→进化执行；`want` **30→39**（9 新元组全 `api` actor）+ 客户 `entity_id` 过滤恰 3 条断言；测试名 24→33（33=24 链+9 新；wired 34=33+approvals 门面）。
- **run3（提交前工作树终态）**：`cargo test -p neotrix --test nt_trade_audit_e2e` ⇒ `running 1 test` → `1 passed; 0 failed` **RC=0**（编译 1m39s；命中数 1>0，§11.3 纪律）。
- 合同审批成功路径构造（读码+实测）：`review_contract` 的 `payment_terms` **同键双形态**（契约字段 `as_str` vs policy 字段 `as_array`）⇒ policy 列表恒空 ⇒ 恒挂 +20 Major；`risk=20<50` 仍批；`decide_proposal(0.8,0.9)`=`Approved`（仅 `<0.5` 才 Rejected）。e2e 体「T/T 30% deposit,…」首段含 `%` ⇒ 定金 0.3 ≥ 默认下限 0 ⇒ 无 Critical。
- ⚠️ **观察（非本批修复）**：同键 ⇒ 任何合同评审恒带 +20 Major ⇒ `AutoApproved`（置信≥0.9）实际不可达；应拆两键或统一解析，待产品裁决（e2e 注释已留取证）。

### 14.4 收工自查（2026-10-19 10:3x–10:5x）

- 门记录：R10 门 rc=0 PASS（34/7）；`nt_lock_audit.py` 0 可疑 rc=0（全部 `.rs` 编辑后重跑）；层门 `--strict` rc=0；`node --check` rc=0；`check_frontend.py` rc=0；e2e run3 RC=0；`nt_molt.py --check` rc=0（8 条在账）。
- 提交：`d3c172602`；归属自查 `git log --all -S'"cancel", "shipment"'` = **仅本提交**；提交后 4 文件工作树干净。
- `nt_worktree_gate.sh check` = **rc=0**（worktree 0 个；兜底 patch 存量 18 个/26M）；主树 3 处未提交 = **他窗 WIP**（`.neotrix/capability_registry.json`、`nt_security_wiring.py`、`security-wiring-baseline.txt`），非本窗债、未触碰。
- ⚠️ 前端变更仅为 datalist 静态选项追加，未做浏览器实测（与 §13.5 同口径）；DOM 行为不变。
- 他窗动态：批期 HEAD `62038df83`（trendshift）→ 本窗 `d3c172602`；他窗提交未触碰本批 4 文件。
- **重章**：本节追加后 re-stamp（`verify` rc=0；新章 sha 见同名 `.attest`；§13 时代章 sha=`d0356f604a2d`）。

## 15. 批 V：payment_terms 拆键 + serve 启动崩溃根治（2026-10-19 10:5x–12:0x）

> 承接 §5 行 5/行 6 与 §14.3 观察项。链式续推四条：V-A 拆键修复 · V-B 验证链 · V-C 真两进程 smoke（首跑红）· V-D 崩溃根治。**R9-P1–P4 继续冻结**（§11.4 改判条件未满足）。

### 15.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

| # | Commit | 内容 | 规模 |
|---|---|---|---|
| 15-A | `0ff52987c` | payment_terms 拆键解析 + 空清单不判定（4 文件） | 138+/9− |
| 15-B | `30e3b2f3c` | serve 启动崩溃：pool.refresh 落 spawn_blocking + register 读缓存（2 文件） | 25+/8− |
| 15-C | （本提交） | 本节 + §5 状态注② + §12.2 增补 + attest 重章 | 2 文件 |

- 基线 HEAD `6a21fdcce`（他窗 icons 提交）。归属自查（提交时点）：`git show --stat` 两笔各恰 4/2 文件、零夹带；`git log --all -S "trade_contract_parse_tests"` ⇒ 唯一命中 15-A；`-S "pool_for_scan"` ⇒ 唯一命中 15-B。

### 15.1 V-A：payment_terms 拆键 + 空清单不判定（修 §14.3 观察项）

- 缺陷（§14.3 已留痕）：policy 以 `as_array` 读 `payment_terms` 键，而该键实际存契约字符串（同键双形态）⇒ 清单恒空 ⇒ 恒 +20 Major、`AutoApproved` 不可达。
- 修复：`api.rs` 解析改读拆键后的 `approved_payment_terms`（as_array）；`finance_compliance.rs` 空清单 = 未配置 ⇒ 该条款不判定（非空才执行原匹配判定）。
- 测试：引擎 +2（空策略 ⇒ 跳过 / 非列清单 ⇒ 标红）、解析 +2（新键驱动 / 缺键空且旧键不串入）、`nt_trade_dual_e2e` 增「5b」块（非匹配清单 ⇒ risk_score==20 + payment_terms 发现；匹配 ⇒ risk 0 无发现）、`nt_trade_audit_e2e` 注释同步。

### 15.2 V-B：验证链（全绿）

- [1] lib 全量 **14198/0/41 rc=0**（66.31s；4 新测被选中：lib_full.log L1146/1149/3049/3050）。
- [2] audit e2e `1/1` rc=0 · [3] dual e2e `2/2` rc=0（含新 5b）· [4] neobot gateway-http `32/32` rc=0。
- 静态门（批 V 链内复跑）：lock audit 0 可疑 rc=0；层门 `--strict` 0 违规 rc=0；命名门 rc=0（advisory）；mem gate OPEN。
- 日志存档：`/tmp/nt_batch5/`（lib_full / smoke / bt2 / lock_audit_vd2 等）。

### 15.3 V-C：真两进程 smoke 首跑红 → 根因（本批最大收获）

- 首跑（core 19310 / gw 19311，真两进程）：**core 启动即崩、从未 bind**（`smoke_rc=2 CORE NOT READY`）；gateway 侧正常（绑 19311 并指 core）。
- panic 精确串：`Cannot drop a runtime in a context where blocking is not allowed`（tokio-1.53.1 `runtime/blocking/shutdown.rs:51`，`try_enter_blocking_region()=None`，线程 `<unnamed>`）。
- **根因（RUST_BACKTRACE=1 全栈实测）**：`daemon_common.rs:57 → server.rs:742 → factory.rs:1107(pool.refresh) → model_pool.rs:439 refresh → :367 discover → :351 probe_endpoint → reqwest ClientBuilder::build → wait::timeout → wait::enter → drop_in_place<tokio Runtime>`。
- 机制：reqwest 0.12.28 **debug 构建**下 `blocking/wait.rs::enter()` 建临时 current-thread Runtime 并 `.enter()`，用作「调用方是否处于 async 上下文」的检测；线程已 entered（本处：multi_thread `block_on` daemon 上下文）时，该临时 Runtime 的 drop 触发 tokio「禁止在异步上下文 drop runtime」panic。⇒ 判据：**在 entered 线程上构建 reqwest::blocking client = 必炸（debug）**；与 llama 是否在线无关（`probe_endpoint` 无条件建 client）。
- 红证据保全：`/tmp/nt_batch5/smoke/core_red_1113.log`（首跑红文）；`/tmp/nt_batch5/bt2/core.log`（含全栈）。

### 15.4 V-D：修复（2 文件）+ 验证

- `factory.rs`：`UnifiedModelPool` refresh 落 `tokio::task::spawn_blocking`（pool Arc 化；join err ⇒ warn + 空 Vec）。
- `selection.rs`：`register_from_unified_pool` 改读缓存 `pool.list()`（原内部 `pool.refresh()` 在 async 线程 ⇒ 同一 panic 链晚一步再炸 + 双重探测白耗；唯一调用方（工厂）刚 refresh 过 ⇒ 语义等价）。
- 机制依据（读码 + 实测）：阻塞池线程仅 `rt.enter()`（`tokio runtime/blocking/pool.rs:471-474`，挂 handle）且**不在** `enter_runtime` 调用点清单（仅 `handle.rs:373` / `current_thread/mod.rs:206` / `worker.rs:548` / `multi_thread/mod.rs:91` 四处）⇒ 阻塞线程 `EnterRuntime` 非 Entered ⇒ reqwest 上下文检测与阻塞 IO 均安全。惯例对照：`reconcile_pool_from_catalog`（`selection.rs:442-469`）早已是同款 spawn_blocking 包裹（本窗抽检证实）——本修对齐既有惯例。
- 验证：`cargo build -p neotrix --bin neotrix` rc=0；`cargo build -p neotrix-neobot --bin neobot --features gateway-http` rc=0；裸 core boot：ready ~2s、`UnifiedModelPool: 13 models discovered`、`9 models registered`、panic=0、`/v1/trade/pipeline`=200；**两进程 smoke 复跑 `SMOKE OK` rc=0**（A 建→B 经网关读→C 审计留痕→D 直连复核）。
- 兼容性：`create_gateway_async` 全调用点均在 runtime 内（factory sync bridge / `server.rs:742` / `gateway/mod.rs:1307+1337` 两测试均 `#[tokio::test] #[ignore]`）⇒ spawn_blocking 无「无 runtime」风险。

### 15.5 同族潜伏点甄别（reqwest::blocking × async 上下文；只读侦察 + 本窗抽检）

| 点 | 判定 | 依据 |
|---|---|---|
| `model_pool.rs:349`（refresh→probe） | **已修**（15-B） | §15.4 |
| `catalog/discovery.rs:203-217`（probe_endpoint / discover_local_endpoints / `ModelDiscovery` / `ModelRegistry`） | 不可达（零消费方，死代码链） | 全仓枚举：`ModelDiscovery` 无外部使用（同名 `image_super_resolution::ModelRegistry` 系不同物） |
| `free_catalog.rs:86`（`reachable_subset` 内建 blocking client） | 现状安全：**内部已 spawn_blocking**；仅 ignored 测试可达 | 本窗读码 74-104 实证 |
| `free_catalog.rs:114/381/472`（discover_*_free） | 现属未接线；即便接线路径亦安全 | 活路径 = `selection.rs:456` reconcile（**已 spawn_blocking**）；其唯一调用点 `ensure_pool_sufficient`（:494）被 `self_heal_reconcile` 门控（:480-484 早退）——全仓**无置 true 点**，`factory.rs:1375` 自注「enable_pool_self_heal 尚未实现」 |
| `ntcode.rs:453`（`pool.refresh()`） | 今日安全（`fn main` 同步链、无 block_on 包裹）；**上下文依赖**——未来被包进 runtime 则同炸 | ntcode.rs:405-458 读码 |

- ⚠️ 未覆盖边界（诚实声明）：`l2_perception`/`l4_emotion` 等其它模块另有约百余处 `reqwest::blocking` 命中（httpx 工厂等），运行时上下文未逐一核验；本批只闭环 provider 域 + 本表 5 点。
- 机制备忘（给下批）：判据 = 调用点线程是否 `EnterRuntime::is_entered()`；`spawn_blocking` / 独立 `std::thread` / 同步 main 链 = 安全；entered 线程（`block_on` 内 / worker 上）= 必炸。

### 15.6 行 5 核销 + §12.2 增补

- **行 5（nt_shield 端口 TOCTOU flake）核销**：R12b 已根治（interceptor 绑 `127.0.0.1:0` + `start()` 回读 `local_addr`，代码在位已核实），并有连续两次全量档零红佐证（§11.3 `14169/0/41`、批 V `14198/0/41`）。§5 状态注②已同步；再现红按 §12.2 升级条款处理。
- **§12.2 增补**：旁证数据点——neobot 网关侧全套（gateway-http）`32/32` 一次通过；主判据与分母不变（不并入），升级条款不变。

### 15.7 下批侦察交付 + 批 IV 补注

- **PG（纯桩确认）**：`nt_trade_store.rs:2113-2143` 7 方法全 Err + serve 用 `open_memory`（`server.rs:735-738`）；本机 brew postgresql@16 在跑（`pg_isready` rc=0）、CI 无 PG service ⇒ 下批第一步 B：DDL 上机 + 「DSN 缺失即 skip」集成测。
- **MCP（默认配置指向不存在 CLI）**：客户端真 stdio、server stub；默认采购配置要 `neobot trade … --stdio`（`nt_mcp_bridge.rs:99-133`），而 `bin/neobot.rs` 无 Trade 枚举 ⇒ 下批修默认配置或落 Trade 子命令。真两进程命令已可用：`neotrix serve --addr` + `NEOTRIX_TRADE_API_BASE=… neobot gateway --addr`。
- **审计 UI 真浏览器实测**（§13.5 未覆盖项）：camofox / cliclick 已装，可作下批候选。
- **批 IV 补注**：批 IV 落章提交（`b5019c09d`）消息括注「attest 基准 = `d3c172602`」与 sidecar head `26ac2f60a` 不齐（他窗 security-wiring 提交 10:47:32 落于码件 `d3c172602` 10:44:59 之后）⇒ 系他窗同期推进（非该批操作失误）；不改写历史，仅此注。

### 15.8 环境与收工自查（2026-10-19 11:0x–12:0x）

- 门记录：lock audit（改 .rs 后重跑）0 可疑 rc=0；层门 `--strict` rc=0；命名门 rc=0 advisory；mem gate OPEN；`nt_worktree_gate.sh check` = **rc=0**（worktree 0 个；主树提交后（12:02 快照）他窗 WIP 15 处（`ci.yml`／`capability_registry.json`／`neobot.rs`／`nt_tui_app.rs` 等，均未触碰）+ 本文档 2 文件（本提交））。
- 构建/运行：两 bin rc=0；裸 boot + smoke 全绿（§15.4）；无孤儿进程；19310/19311/8080 均已释放（llama-server 29641 为 bt 轮自启，已清场）。
- 他窗并发：本批期间主 target ≥3 条编译链（含一条 `--test` 链与 desktop-ui（Tauri）链），本批构建曾排同一 artifact 锁；他窗提交频繁（如 icons `6a21fdcce`）。
- V-D 后 lib 全量复跑（12:01 完；他窗 WIP 同在编译面）：**14190 passed / 1 failed / 41 ignored**（66.2s；编译 2m37s）——唯一红 = 他窗**新增**测试 `l1_action::nt_tui_app::tests::test_slash_vim_keys_reach_machine_and_close_writes_back`（`:3857` 断言 `VIM:NORMAL`）。归因取证：① 11:05 批 V 链无此测；② `git show HEAD:` 版文件无此测；③ 该文件此刻仍 ` M`（WIP +86 行，自含 `status_line`×4）。⇒ 与 15-B 两文件零因果路径；本批 6 文件相关测试全过、他域零红。⚠️ 待他窗 WIP 落定后宜复跑收全绿基线。
- **下批候选**：PG 第一步 B · MCP 默认配置 · 审计 UI 真浏览器实测 · §15.5 未覆盖边界抽查 · R9-P1–P4（冻结）。
- **重章**：本节追加后 re-stamp（`verify` rc=0；新章 sha 见同名 `.attest`；§14 时代章 sha=`ce7ea831c252`）。

## 16. 批 VI：PG 上机（第一步 B）+ MCP 默认配置真宿主（2026-10-19 12:1x–13:4x）

### 16.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

- `19484ee4b` feat(trade): PG 上机生产侧——V10 DDL 双兼容修复 + trade_migration_ddl 存取器 + 003↔V4 parity 补钉（`nt_trade_store.rs` 1 文件 63+/18−）。
- `5943cf2da` test(trade): PG 上机集成测 nt_trade_pg_e2e（`TRADE_PG_DSN` 门控·缺失即 skip）（+`Cargo.toml` [[test]] required-features=["postgres"] + `migrations/README.md` 解封；3 文件 245+/10−）。
- `c9869d6c3` feat(neobot): trade 域 MCP stdio 服务器——P1-4 默认采购配置真宿主（4 文件 931+，含 e2e 门）。

### 16.1 PG：第一步 B 闭环（DDL 上机 + DSN 门控集成测）

- 探针四连（`psql` 直打本机 PG16）：A `AUTOINCREMENT` PG `syntax error`（**V10 真缺陷**）；B `INTEGER PRIMARY KEY` PG 可建但省略 id 违 NOT NULL；C SQLite 侧去 AUTOINCREMENT 仍自增（双兼容成立）；D 001/002/003 彩排全绿（7 表 + 30 索引）。
- 生产修复（`19484ee4b`）：V10 → `id INTEGER PRIMARY KEY`（双兼容注）；`TRADE_SCHEMA_MIGRATIONS` 常量化（migrate() 同源）；`pub fn trade_migration_ddl() -> [&'static str; 11]` 存取器；7 处桩报文去陈旧。⚠️ 他处 `AUTOINCREMENT` 尚有 9 处（非本批范围、未声称双兼容）。
- 集成测（`5943cf2da`）：`neotrix-core/tests/nt_trade_pg_e2e.rs` —— scratch schema `nt_trade_pgtest`（开场重置 + 收尾清理，可重跑）；断言 12 生产表 + 2 事件表 + 版本表 + 002 审计列 + 客户/审计 round-trip + 版本记账（真常量 `TRADE_SCHEMA_VERSION`）。
- 验证链全绿：STEP1 `check --lib` rc=0 · STEP2 `--features postgres --test` rc=0 · T1 **门控证伪**：默认构建直呼该目标 cargo 报 `requires the features: postgres` rc=101 · T2 无 DSN skip rc=0 · T3 真跑绿（首跑单点红：`MAX(version)` i64/INT8 vs INT4 ⇒ `::bigint` 投影后绿；修复外无红）· T3b scratch 清零 · T4/T4b `--lib nt_trade` 185 passed（含新钉 `schema_pg_parity_v3`）· 幂等复跑绿。
- 真跑命令：`TRADE_PG_DSN='postgresql://neo@127.0.0.1:5432/postgres' cargo test -p neotrix --features postgres --test nt_trade_pg_e2e`。

### 16.2 MCP：默认采购配置结构性不可拉起 → 真宿主落位

- 侦察（两条 stub 链）：客户端真 stdio（`McpStdioSession`）而 server 侧全空——`default_procurement_mcp_servers` 三条 `neobot trade … --stdio` 无对应子命令；`neotrix mcp-server`（`main.rs:165` → `entry/consciousness.rs::run_mcp_server`）亦为纯桩（`eprintln!("MCP server not yet implemented")`）。
- 修复选择：修默认配置无门（仓内**无任何可用 stdio MCP server**）⇒ 落 `Trade` 子命令（§15.7 两路之「落 Trade 子命令」）。
- 落地（`c9869d6c3`）：`nt_trade_mcp.rs` NDJSON JSON-RPC 2.0 服务端（initialize/tools/list/tools/call/ping）；三域 12 工具（4/7/1）透传 core `/v1/trade/*`，经 `execute_trade_call` 同 allowlist（`build_trade_call` 路径全部对账 `nt_trade_routes` 冻结表）；CLI 三命令与默认配置**逐字一致**；配置读取 best-effort（env 兜底）。
- 边界（诚实）：未知方法 -32601 / 未知工具 -32602 / 参数缺失与后端失败 = `isError` 内容（**分家**，模型可纠正重试）；⛔ 未动 `neotrix mcp-server` 桩（下批候选）。
- 门与证据：
  - **先红后绿**：e2e 先跑 rc=101（客户端诊断捕获 `error: unrecognized subcommand 'trade'`）→ 实施后 `2 passed`；`nt_trade_mcp_e2e.rs` 用默认配置逐字驱动真二进制（`CARGO_BIN_EXE_neobot`），工具数 4/7/1 钉死。
  - 单元 13 passed：目录计数/帧形状/通知不回/-32601/-32602/参数缺失/路径段拒越界/12 工具路由映射×allowlist 对账/query 编码/桩 core GET+POST 往返/后端拒连 isError。
  - **两进程冒烟**（真 core + 真二进制）：A PR 建单落库（`PR-SMOKE1` Submitted/ProcurementManager）→ API 读回 total:1；B 询价域建单（`INQ-SMK2` Draft）→ 读回；C 库存域空态诚实 `{"items":[],"total":0}`；stderr 零噪音、双向 rc=0。
- 回归：`cargo check -p neotrix-neobot --all-targets` rc=0（含 bin，无 unused 告警）；`cargo check -p neotrix --lib` rc=0（加法性）。

### 16.3 环境与收工自查（2026-10-19 12:1x–13:4x）

- 门记录：lock audit（两批 .rs 改动后各重跑）**0 可疑 rc=0**；mem gate OPEN（重构建前）；`nt_worktree_gate.sh check` = rc=0。
- 他窗并发（**不碰**）：`desktop-ui/*` ×8、`nt_neocode.rs`、`gateway/execution.rs`/`mod.rs`、`nt_core_code_search.rs`、`consciousness_bridge.rs`、`capability_registry.json` 等 WIP；他窗提交频繁（HEAD 于本批期间由 `639c8ec93` 漂至含 `d6ebc22e9`/`648b0e48b`/`0b6f469e7`，本批三笔间插落于其上，提交后 `-S` 归属自查通过）。主 target 多链竞争常态（build/artifact/file lock 等待多次）。
- 下批候选：**审计 UI 真浏览器实测**（camofox/cliclick 已装）· `neotrix mcp-server` 桩狙击（或并入 trade MCP 复用）· §15.5 未覆盖边界抽查 · R9-P1–P4（冻结）。
- **重章**：本节追加后 re-stamp（新章 sha 见同名 `.attest`）。

## 17. 续批 VII：审计 UI 真浏览器实测（camofox）+ W1/W2 修复（2026-10-19 13:2x–13:5x）

> 承接 §16.3 下批候选①「审计 UI 真浏览器实测」＋ §13.5 诚实边界（「DOM 交互逻辑未经真实浏览器验证」）。R9-P1–P4 继续冻结。

### 17.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

| # | Commit | 内容 | 规模 |
|---|---|---|---|
| 17-A | `88277751c` | 审批对话框统一 DOM modal + 执行回显不再被吞（真浏览器实测发现） | 1 文件 4+/3− |
| 17-B | （本提交） | 本节 + re-stamp | 2 文件 |

- 归属自查（13:43）：`git show --stat 17-A` = 恰 1 文件零夹带；`git log -S "操作确认"` / `-S "先重载再写回显"` 各 1 命中且**全为 17-A**。

### 17.1 工具面：camofox 真浏览器实测三事实（方法论沉淀）

1. **`camofox eval` 与页面脚本隔离 world**——普通 `<script>` 顶层函数在 eval 里全 `undefined`（`closeModal`/`loadAuditLog`/`showModal` 实测）；`window.*` 赋值只在 agent 侧可见、**对 main world 无效**（「装 `window.confirm` shim 后真点击仍被原生 dialog dismiss」实证，同一现象双证据）。⇒ **DOM 断言可用（document 共享），全局状态注入/断言不可用**；真点击（`click`）/真键盘（`type`）与 world 无关 = **唯一可信驱动**。
2. **`click` 走 Playwright**：多匹配 strict 违规**明确报错**（`resolved to 2 elements`，无静默误点）；不可见元素（modal 未开时点 `#modalConfirm`）报 `Element not visible`。选择器二义是真陷阱 ⇒ 锚定用「具体 id + 处理器名」双条件（`button[onclick*="ONB-…"][onclick*="confirmApproval"]`）。
3. **`frontend.html` 经 `include_str!` 编入二进制**（`server.rs:14`）⇒ 前端改动**必须 re-build** 才线上生效；生效判据用「新字符串出现在 `curl /` 供给页」（本批 `操作确认` 计数=1）。

### 17.2 实测矩阵（真点击/真键盘全链，8 项全绿）

| # | 项 | 结果 | 证据 |
|---|---|---|---|
| T1 | 审计视图打开 | 过滤行 `flex`；表 4 条=API 4 条（新→旧序一致）；链校验「通过 · 4 条」 | ui4 / t1.log |
| T2 | 过滤 entity_type | UI 3 条=API 3 条**逐行同序**；回显「筛选（精确）：实体类型=purchase_request」 | ui5 / t2.log |
| T3 | 重置 | 值清空 + 恢复 4 条 + 回显消失 | t3.log |
| T4 | 空态二分 | `entity_id=NO-SUCH-ID` →「无匹配记录（筛选为精确匹配；可点「重置」查看全量）」 | ui6 / t4.log |
| T5 | 视图互斥 | approvals/cost 视图 `display:none` → audit `flex`；成本视图诚实空态「暂无采购成本数据（收货后按 PO 计提）」 | ui8 / t5.log |
| T6 | 审批·批准（修后） | 真点击→DOM modal（标题「操作确认」/正文「批准准入 UI Test Alloys？」）→确认→回显「已执行 supplier_onboarding/approve」**2s 后仍在**→UI 重载待签 1 家→pending 1→audit `ui approve` | ui12/ui13 / green1.log |
| T7 | 审批·驳回 | 真点击→prompt modal→真键盘输入→回显「已执行 …/reject」（持续）→audit `{"via":"approvals","reason":"资质材料不齐，退回补件"}` | ui14/ui15 / green2.log |
| T8 | 控制台 | `console(error)`=0；`errors`=0（新鲜会话；清空前 2 条 NetworkError 的 ts=1792388356.188 **与 core2 启动同秒**=重启窗口暂态，非缺陷） | console_errors.log / errors_retest.log |

- 三面对账口径：UI（DOM 断言+截图）↔ API（curl 同参读回）↔ 服务端状态（pending/audit 持久层）。

### 17.3 发现与修复（先红后绿）

- **W2 原生 confirm（真点击可触发、不可完成）**：`confirmApproval` 原用原生 `confirm()`——**红线**：真点击「准入」→ dialog 被自动化层 dismiss → POST 不发生（两轮：无 shim / 有 shim 均然）；且与页内 `showModal/showPrompt` 半分裂（批准=原生、驳回=DOM modal）。**修**：改 `showModal('操作确认', …)` 统一 DOM modal（17-A）。
- **W1 执行回显被吞（真人亦不可见）**：`doApproval` 先写「已执行/审计告警」再 `await loadApprovals()`，后者首行同步 `status.textContent=''` ⇒ 同一 tick 抹除（渲染前）。**红线**：T6b 驳回成功但 `costOpsStatus` 空。**修**：回显移至 reload 之后（17-A）。
- **同类残留（在册不扩修）**：`frontend.html` :461（会话删除 `confirm`）· :746（`applyAutoPr` `confirm`）。
- 静态门：`node --check` rc=0（script 27,033→27,206 chars）；自写 `check_frontend.py`（语法+绑定+id 三审计，存 `/tmp/nt_batch7/`）：基线 29 handler/35 id → 修后 29/35（稳定）rc=0。前批 `$T/check_frontend.py` **未留档**（勿再寻）。

### 17.4 诚实边界

- core `serve` 的 trade store 为**进程内内存**：重启清零（本批重 seed 2 条准入复测；前批证据均已落盘日志）。
- 「准入 create 忽略入参 id（服务端生成 UUID）」**未判缺陷**（不声称）。
- 本批覆盖=审计过滤 + 审批动作双路径；§15.5 边界抽查、`neotrix mcp-server` 桩狙击仍为下批候选。
- camofox（user `ntui`）与 core:19351 为本批临时环境，收工清理。

### 17.5 收工自查

- 门记录：`nt_lock_audit.py` 0 可疑 rc=0（本批仅改 `.html`，无 `.rs`）· `nt_worktree_gate.sh check` rc=0 · 本文件 re-stamp（新章见同名 `.attest`）。
- 证据卷 `/tmp/nt_batch7/`：截图 ui2–ui16（14 张）· 日志 t1–t8/green1-2/console/diag/baseline/after · 脚本 `check_frontend.py` · 构建 `build_after_fix.log`。
- 他窗并发（不碰）：`desktop-ui/*`、`nt_neocode.rs`、gateway 面、`capability_registry.json` 等 WIP；HEAD 于本批期间由 `0b6f469e7` 漂至 `ded9497da`，本提交落其上后 `-S` 自查通过。

---

## 18. 续批 VIII：confirm 收编（:461/:746）+ 清理旧构建核查（2026-10-19 14:0x–14:3x）

### 18.0 提交台账（本地 `feat/multi-agent-absorb-2026-10-08`）

| 提交 | 面 | 规模 |
|---|---|---|
| `b1f2a6a51` | `fix(web): deleteSession/applyAutoPr 原生 confirm 收编为 DOM modal` | 1 文件 28+/24− |

- 提交后 `-S` 双锚（`删除后不可恢复` / `showModal('生成采购申请单'`）归属自查=仅本提交；diff 自查=纯两函数替换零夹带。

### 18.1 改动（§17.3「同类残留（在册不扩修）」的收编关闭）

- `deleteSession` / `applyAutoPr` 原生 `confirm()` → `showModal(...)`（与 W2 同通道）；业务体逐字保留（移入 async 回调），语义=取消零副作用 / 确认才执行。

### 18.2 门与构建

- `node --check` rc=0（27,424 chars）· `check_frontend.py` handlers 29 / ids 35 `missing=[]` PASS · 页内 `confirm/alert/prompt` grep 归 0。
- `cargo build -p neotrix` rc=0（2m36s，排在他窗构建锁后）；供给页判据：新串 `删除后不可恢复`=1、`showModal('生成采购申请单'`=1、旧 `if (!confirm(`=0。

### 18.3 真浏览器矩阵（camofox user `nt_b8`；真点击=驱动）

| # | 动作 | 断言 |
|---|---|---|
| T1 | `+ 新会话` → modal(新会话名称) → type → 确认 | UI+API 双认出现 `c251dc9a…` |
| T2 | hover 行 → 真点击 🗑️ | **modal 出现**（`删除会话`/`删除后不可恢复…`/`删除`）——旧代码此处=原生 confirm（不可被驱动完成） |
| T2c | 点「取消」 | modal 关、UI n=2、API 仍含 B8（零副作用） |
| T2d | 点「删除」 | UI n=1、API 只剩 default（真删） |
| T3 | 切采购看板 tab | tab active、按钮 110×32 可见、`resultText=''` |
| T4a | 真点击「生成采购申请单」 | modal(生成采购申请单/生成)；`resultText` 仍 `''`（确认前零副作用） |
| T4b | 取消 | `resultText` 仍 `''`（未发 POST） |
| T4c | 确认 | `已生成 0 张采购申请单（跳过 0 条）`（响应派生文本=POST 往返成功） |
| T5 | console / errors | count=0 / count=0 |

- 证据卷 `/tmp/nt_batch8/`：`evidence.log`、`t2_modal_delete.png`、`t4_modal_autopr.png`、`t5_after_confirm.png`、`serve.log`、`nt_batch8_build.log`。

### 18.4 诚实边界

- **applyAutoPr 非空计划在 web 面不可达**：新库存行默认 `reorder_point=0`（`nt_trade_store.rs` `add_inventory_stock`），收货入库（>0）永不满足 `current_stock <= reorder_point`，且无写水位 API ⇒ seed 链止于收货；T4 验证的是空态计划 + 弹窗通道本身，**非**「生成 N>0 张」。
- 前端 `include_str!` 编译内嵌：改前端必 rebuild；生效判据=curl 供给页字符串计数。

### 18.5 清理旧构建核查（R-DISK 口径，实测）

- 主 `target/`（~5G）：`deps` 3,313 文件 **>7天=0 个**（stale=0MB）· `incremental` 0B · `tmp` 0B ⇒ **无陈旧件可清**；且他窗构建持续活跃 + pre-commit 频繁重建（R-DISK-4）⇒ 不碰。
- `.worktrees/ntprobe_p14/target` **2,043M**：门明示「零风险可回收」（`sh plugins/scripts/ops/nt_worktree_gate.sh clean`）；**暂缓**——实测该 worktree 内他窗正跑 `cargo test -p neotrix --bin neocode`（经 `nt_build_lock.sh`），此刻删=击穿其构建。待 idle 由该窗/收工时执行。
- `desktop-ui/target` 3.0G：他窗 `cargo build --release` 进行中（其 release 进程亦在跑）⇒ 不碰。
- 保留（附判据）：sccache 10G（配置必需加速器；70.83% 命中；LRU 自管上限）· `models/` 4.2G（权重；AGENTS 明示勿删）· salvage patch 26M（认领制）· `.backup/…_132414` 46M（他窗快照）。
- **结论：本次实删 0 字节**（无一及格「可删生成物」判据）；唯一现成杠杆=ntprobe_p14 target 2.0G（命令已备，待其 idle）。

### 18.6 收工自查

- 门：`nt_lock_audit.py` 可疑 0 rc=0（本批仅改 `.html`，无 `.rs`）· `nt_worktree_gate.sh check` rc=0（主树 23 处未提交=他窗 WIP，只报告）· 本文件 re-stamp（新章见同名 `.attest`）。
- 环境：camofox tab 关 + server stop；core:19351 停（0 listen、无残留进程）；`/tmp/nt_batch8/` 证据卷保留。
- HEAD 漂移：`2da05936f` → `aadbf8110`（他窗 5 笔：`30b4c11d1`/`70c31653e`/`054e45152`/`ae781ddcc`/`aadbf8110`）→ 本提交 `b1f2a6a51` 落其上；提交前工作树复核无本窗残留。

## 19. 批 IX：`mcp-server` 桩狙击 —— 真 stdio MCP 宿主 + opencode 生产接线（2026-10-19 14:0x–14:3x）· 提交 `ada36d5de`

### 19.1 开面定盘（三条先证事实）

- **桩面**：`main.rs:166` 注册（about="Run as MCP server (stdio JSON-RPC 2.0)"）+ `:1122` 调度 → `entry/consciousness.rs::run_mcp_server()` 纯桩（只有 `eprintln!("MCP server not yet implemented")`）。
- **悬空引用坐实**：`~/.config/opencode/agent/nt-core.md` 声明依赖 MCP 工具 `consciousness_status`/`consciousness_tick`（描述/循环/规则共 4 处引用），而接线前 `opencode mcp list`=「No MCP servers configured」⇒ 该代理声明的工具**无任何宿主提供**。该 md 是 `.opencode/agent/nt-core.md`（仓内跟踪）的符号链接（Aug 13 建立）⇒ 编辑双路径同体。
- **R9 候选出清**：R9-P0 **已入库**（`314eb2f30`，09:29，`nt_trade_ids.rs` 5222B + 宏 + 8 实例 + 5 单测，「零存量改动」）⇒ 该候选关闭，不再列入待办；P1–P4 仍冻结（§11.4 条件①「工作树近净」未满足：本批期间他窗 WIP 23→37 处）。
- rmcp 勘误：`Cargo.toml:166` 确有 `rmcp = 1.4 (server+macros)` 但 **src 零使用**（基线遗留，非预备件）；本批不引入（复用批 VI 已 12 工具三态 e2e 验证过的 NDJSON 协议语义，与 CLI help「stdio JSON-RPC 2.0」自洽）。

### 19.2 实现（5 文件 +364/−8）

- `entry/nt_mcp_server.rs`（新，~230 行）：NDJSON JSON-RPC 2.0 宿主。帧语义**逐帧对齐** neobot `nt_trade_mcp`：`initialize`（protocolVersion=共享常量 `neotrix_neobot::nt_qwen_mm::MCP_PROTOCOL_VERSION`；capabilities.tools；serverInfo `neotrix-core`/CARGO_PKG_VERSION）· `ping` · `tools/list`（2 工具冻结）· `tools/call`（未知工具 -32602）· 未知方法 -32601 · 通知（无 id）零回帧 · EOF 正常收场 rc=0；stdout 只出协议帧、诊断走 stderr。
- 工具 2 个，**零业务逻辑**：`consciousness_status`（只读）与 `consciousness_tick`（`cycles`，默认 1；上限 10 在 `consciousness_core::core` 内核内，本层不重复）均调 `consciousness_view`（CLI/MCP 同源响应构造）。
- `entry/consciousness.rs`：从 `run_consciousness_core` 前半**逐字抽取** `consciousness_view(sub, cycles) -> ConsciousnessView`（response+snap/branches/渲染上下文），CLI 路径改为消费该结果 ⇒ 双面漂移归零（comment 已标「零行为变更」）。
- `entry/mod.rs`：`mod nt_mcp_server;` + `pub(crate) use nt_mcp_server::run_mcp_server;`。**main.rs 全程未碰**（含他窗 WIP：向导 is_terminal 守卫）。
- `.opencode/agent/nt-core.md`：插入工具名对齐注（Code Mode `tools.neotrix.consciousness_status` / 原生 `neotrix_consciousness_status`），4 处旧引用以「plain names refer to these two」统一承接。

### 19.3 验证矩阵（先红后绿口径）

| 层 | 手段 | 结果 |
|---|---|---|
| 单测 ×6 | `cargo test -p neotrix --bin neotrix nt_mcp_server` | 6 passed / 0 failed rc=0（编译 1m30s，零告警）；纯帧测试**零 KB 副作用** |
| e2e ×1 | `tests/nt_mcp_server_e2e.rs`（assert_cmd 真二进制；HOME=临时目录隔离） | 1 passed rc=0：initialize→notifications/initialized→tools/list(恰 2 工具)→status 真执行(phi/fog 断言)→tick 真执行(cycles_run=1)→-32601→-32602；EOF 收场 rc=0 |
| 零行为变更 | 重构前二进制（14:00 构建）status/branches JSON 基线 vs 新二进制 | 差异**仅活值字段**（`shadow_instance_count`/`weighted_fog_sum`/`current_fog_sum`、NT-CORE constellation 活扫描、HashMap 序）；**相邻双跑互异自证**=本征波动（双跑差异字段与基线差异字段逐一重合）；其余逐字节一致 |
| 手工演练 | `printf 帧 \| HOME=/tmp/nt_mcp_drill neotrix mcp-server` | 4/4 帧应答合乎协议（initialize/serverInfo、tools 表、status 快照帧、-32601） |
| 生产连接 | `opencode mcp add neotrix --global -- …/target/debug/neotrix mcp-server` → `opencode reload` | `opencode mcp list`：**✓ neotrix connected**（opencode v2.0.32）；进程实测 `neotrix mcp-server` ×3（opencode 拉起，空闲 0%CPU） |
| 生产往返 | 本会话 Code Mode 目录被注入 `tools.neotrix.*`（系统更新实证，描述逐字=本模块文案）后真调用 | `status(cycle=18, phi=0.5137)` → `tick(cycles:1)` → `status(**cycle=19, phi=0.6171**)`；**真生长周期写实 KB、真往返** |

### 19.4 生产接线面（用户环境改动，诚实记录）

- `~/.config/opencode/opencode.json` 新增 `mcp.servers.neotrix`（V2 形态；由 `opencode mcp add` CLI 写入，**无关配置全保**——model/models/plugins 原样）；**接线前备份** `/tmp/nt_batch9/opencode.json.prewire.bak`；回退=删 `mcp` 段 + `opencode reload`。
- 二进制路径=dev 路径 `target/debug/neotrix`（**诚实边界**：`cargo clean` 后该连接失效、需重建；`~/.local/bin/neotrix` 为 8-26 旧构建=无 mcp-server 实现，**未动**）。
- ⚠️ **`opencode mcp list` 存在客户端视图滞后**：add 后未 reload 时仍报「No MCP servers configured」，reload 后即 connected ⇒ **接线核实以 reload 后为准**。
- 观测 3 个 mcp-server 实例（opencode 连接管理行为；非本模块缺陷；不擅动其进程）。

### 19.5 诚实边界与遗留

- tick 生产调用 1 次=真实生长（cycle 18→19 写实 KB）：属 R-P79「同会话接到生产可用」的刻意验证；nt-core 规程「cycles ≤3」不变。
- 工具面 2 个冻结；未来扩展=改 `tool_catalog()` + e2e 名字/计数断言（防漂）。
- §15.5 blocking 上下文审计（只读取证子代理，sessionID `ses_ead3263e4ffehUWQ9TGKAbXLpd`）本批并行启动，**截至收工未回收、产物 `/tmp/nt_batch9/blocking_audit.md` 未落盘** ⇒ 本轮**不存在可引用结论**；回收后按其报告再定去向。
- 本批期间他窗 WIP 23→37 处扩增（desktop-ui/neocode 活跃）；本批只动自验的 4+1 文件，`git log -S` 双锚归属自查=仅 `ada36d5de`。

### 19.6 收工自查

- 门：`nt_lock_audit.py` 可疑 0 rc=0（本批含 .rs，已重跑）· 编译零告警（unit/e2e 日志 `warning` 计数=0）· `nt_worktree_gate.sh check` rc=0（主树 29 处未提交=他窗 WIP，只报告；0 worktree）。
- 环境：无本窗残留进程（3 个 mcp-server 为 opencode 托管）；证据卷 `/tmp/nt_batch9/`（unit_test.log / e2e_test.log / status+branches 基线+x2 复跑 JSON / opencode.json.prewire.bak）。
- 提交链：`5b96f38ad`（他窗 desktop-ui）→ 本笔 `ada36d5de`（5 文件，2 新建）；提交前 HEAD 复核、提交后 `--stat`+`-S` 双查通过。
- 下批候选：① §15.5 审计回收（见 19.5）② `ntprobe_p14/target` 2.0G 待 idle 回收 ③ mcp-server 工具面如需扩展（health/branches 已备于 CLI 但**有意未暴露**）。

## 20. 批 X＋XI：库存水位写路径（§18.4 闭合）+ §15.5 blocking 链修复（2026-10-19 14:3x–15:5x）· 提交 `ff8f60bd3`+`1395a9ac2`

### 20.0 提交台账（三笔）

| # | Commit | 内容 | 规模 |
|---|---|---|---|
| 20-A | `ff8f60bd3` | 批 XI：§15.5 blocking 必炸链修复——l2 `run_blocking` 咽喉通道（search×3 + exploration run_cycle 拆分）+ 3 机制测 | 4 文件 +108/−3 |
| 20-B | `1395a9ac2` | 批 X：库存水位写路径——store `set_reorder_point`（2 单测）+ GET/POST 端点（过审计接线门）+ 路由/OPENAPI/漂移门三同步 + 前端水位面板 + 7 段闭环 e2e | 5 文件 +576 |
| 20-C | 本笔 | §20 交接 + 浏览器能力链审计文档（camofox 判定）+ re-stamp | 3 文件 |

- 归属自查：两笔均 `git add`＋`git commit --only` 背靠背；提交后 `git show --stat --name-only` 复核＝仅本窗文件；`git log -S` 抽查（`run_blocking` / `set_reorder_point` / `loadInventoryLevels`）命中均本窗提交，未被他人卷走。

### 20.1 批 XI 设计（§15.5 咽喉点策略）

- **不逐文件改 61 处**，只掐两条活链咽喉：
  - 链① `handle_curiosity`（`tokio::spawn`）→ absorb → `UnifiedSearch::search`/`_search_raw`/`doctor`（`nt_world_search.rs` 891/909/920）⇒ 覆盖其下 12 个 data_source 后端。
  - 链② SEAL `ExternalKnowledgeAbsorbStage` → `ExplorationEngine::run_cycle`（`nt_world_exploration_engine.rs:130` 拆 wrapper=run_blocking + `run_cycle_inner`）。
- 新 `l2_perception/nt_world/nt_world_blocking.rs::run_blocking`：判据与 l4 `nt_http.rs:33-43` 同源（MultiThread → `block_in_place`+`exit_runtime`；无 runtime / current_thread → 直执）。
- 3 机制测：`plain_blocking_request_in_worker_panics`（**判据保真**：裸 reqwest::blocking 在工作线程必 panic，不 panic 即红）＋ wrapped 2 向（request/client 构建均 OK）。

### 20.2 验证波（wave1 → wave2 取证链）

- wave1：`check_lib` 全绿后被**他窗** `neotrix-types` zip 9.x **在途升级**阻断（`xml.rs` 老码撞新 API；⛔ 非本窗文件）⇒ 布防事件驱动 watcher（零 cargo 争用）→ 他窗 15:18:46 自修（`.ok()?.to_string()`）⇒ watcher 基线（15:19:04）晚于修复，**作废撤除**，手动发波2。
- wave2 全绿（`/tmp/nt_batch10/wave2.log`，15:32–15:37）：`check_types`=0 · `test_blocking` **3/3** · `test_reorder` **2/2** · `test_drift` **1/1** · `test_e2e` **1/1**（水位闭环真路由 7 段）· `bin_build`=0。
- 二进制 15:37 重出；`include_str!` 前端串核验：`库存水位`×3 / `saveReorderPoint`×2 / `loadInventoryLevels`×3（页面确为新前端）。

### 20.3 批 X 设计（§18.4 缺口闭合）

- **store**：`set_reorder_point(product_id, value)`——拒负值/NaN/缺行；新收货行默认参数全零。
- **端点**：`GET /v1/trade/inventory` + `POST /v1/trade/inventory/{pid}/reorder-point`（`api.rs:5230/5274`，过审计接线门）；auto-pr 复用 `plan_auto_prs`。
- **路由三同步**：`server.rs` 路由表 469–472 / OPENAPI 183–188 / 漂移门清单 887–888。
- **前端**：`库存水位`按钮@295 → `loadInventoryLevels`@767（空态「暂无库存记录（收货入库后自动建账）」）/ `saveReorderPoint`@799 / `previewAutoPr`@723。
- **e2e**：`neotrix-core/tests/nt_trade_inventory_water_e2e.rs` 7 段闭环（真空态→seed 收货→水位保存→建议翻转→auto-pr 诚实跳→对账）；富参数夹具 qty=20 走**非零计划**真生成。

### 20.4 批 X 验证（静态门）

- 审计接线门 `--selftest` **5/5** ＋ 实跑 42 写端点 / 35 已接线 / 7 豁免 **PASS**。
- 前端静态门（`/tmp/nt_batch10/check_frontend.py` 复跑）：`node --check` rc=0 · 29,970 chars · handlers 25 missing=[] · ids 47 dangling=[] · native-dialogs 0。
- `nt_lock_audit.py` 可疑 0 · `check-layer-deps.sh --strict` PASS 0 violations · naming advisory PASS。
- 漂移门 `openapi_lists_all_trade_routes` **1/1**。

### 20.5 浏览器矩阵 T0–T8（camofox 真机：user `nt_b10`、端口 19362、store 重启清零后 seed）

| # | 动作（真点击/真键盘） | 断言 | 结论 |
|---|---|---|---|
| T0 | 开页→采购看板→`库存水位` | DOM「暂无库存记录（收货入库后自动建账）」 | 诚实空态 ✓ |
| T2 | `补货预览`（写前） | 「无需生成（建议 0 条，跳过 0 条）」 | 基线 0/0 ✓ |
| T1 | HTTP seed：PO-WL send→confirm→receive 4 | inventory `current_stock=4.0` | 建账 ✓ |
| T3 | 再点 `库存水位` | 行 WATER-PROD/水位阀/4台/输入 0/保存 | 行渲染 ✓ |
| T4 | 键盘输 8 → 点 `保存` | 「已保存 WATER-PROD 补货点=8」；重载 value=8；API `reorder_point=8.0` | 写路径 ✓ |
| T6 | `补货预览`（写后） | 「无需生成（建议 **1** 条，跳过 1 条）」 | **§18.4 触发翻转 ✓** |
| T7 | `生成采购申请单`→modal→`生成` | 「已生成 0 张采购申请单（跳过 1 条）」；API `skipped:[no_shortage_quantity]`；PR total=0 | 诚实跳 ✓ |
| T8 | console / errors | count 0 / count 0 | 无 console 错误 ✓ |

- **三面对账**：DOM 文本 ↔ API curl（`reorder_point=8.0`、`suggestions_total=1`、`no_shortage_quantity`、PR 0）↔ 语义（`qty=(0×0+0−4).max(0)=0` ⇒ 计划空＋跳过＝**正确行为**，非缺陷）。截图：`b_t0_empty.png`/`b_t3_row.png`/`b_t4_saved.png`/`b_t7_applied.png`（/tmp/nt_batch10/）。
- **§18.4 边界闭合判定**：写前 0/0 → 写后 1/1 的 UI 级翻转＝「applyAutoPr 非空计划在 web 面不可达」的**前半（水位写路径）已闭合**；后半（非零计划渲染）由 e2e 富参数夹具（qty=20 真生成）覆盖。
- seed 留痕：PO 提交 id 被加 `PO-` 前缀（提交 `PO-WL` 得 `PO-PO-WL` ⇒ 改提交 `WL` 得 `PO-WL`）；send/confirm/receive 均 200。

### 20.6 并行审计线（两线）

- **依赖审计**（只读子代理；`/tmp/nt_batch10/audit_triage.md`）：实测 52 诊断（40 ID＋11 unmaintained＋0 wildcard；TODO 记 22/9/5 不可复现）；判决 升12/等27/受1；P0＝wasmtime 42→49、rustls 0.21→0.23.46。⛔ 本窗未动 `Cargo.toml`/`Cargo.lock`（他窗在途整改），报告直接喂其队列。
- **浏览器能力链审计**（新文档 `docs/architecture/BROWSER-CHAIN-AUDIT-2026-10-19.md`）：8 阶段能力链图＋逐节点 file:line 判据＋camofox 对账表；判定＝代码面替代已毕（`crawl_bridge.rs:421` 棘轮）⇒ **不重建本体**、保留 camofox 作外部独立 oracle；补四节点 P0（晶体 `web_act` 会话续存/动作数组）/P1（`console_errors` 捕获）/P2（MCP 工具面）/P3（多标签/trace）。

### 20.7 诚实边界与遗留

- 新收货行参数三兄弟（avg/lead/safety）**无 web 写路径** ⇒ 浏览器矩阵 auto-pr 必现「已生成 0 张（跳过 1 no_shortage_quantity）」——**系统的正确诚实行为**；参数 web 化＝另立候选。
- serve 的 trade store 硬编码 `open_memory`（`server.rs:748`）⇒ 重启清零（本矩阵两次 seed 取证）。
- `crawl_bridge.rs:135-173` 潜伏项保留；§15.5 **17 未定项**保留（见 19.5 / 审计报告）。

### 20.8 收工自查

- 门：`nt_lock_audit.py` 可疑 0 rc=0 · `check-layer-deps.sh --strict` PASS · naming advisory PASS · 审计接线门 5/5＋42/35/7 · 前端静态门 rc=0 · 漂移门 1/1。
- `nt_worktree_gate.sh check`（收工前）：主树未提交 11 处（本窗在途文件 + 他窗 WIP 混合；本窗面在 20-C 提交后归零）；2 worktree（`ntprobe_b11`/`ui-relbuild`）近 3h 有 .rs 改动 ⇒ **判定他窗在用，未 prune**；worktree target 4419M 走「零风险档」回收留待批量；兜底 patch 18 个/26M。
- 环境：serve（19362）已停（port free）· camofox tab 已关（tabs 空）· 证据卷 `/tmp/nt_batch10/`（wave2.log · serve2.log · check_frontend.py · seed_po.sh · audit_triage.md · b_t0/t3/t4/t7 截图 · myfiles_hashes.txt）。
- 提交链：`ff8f60bd3` → `1395a9ac2` → 本笔（20-C）；提交后 `--stat`＋`-S` 双查通过。
- 下批候选：P0 晶体 `web_act` 会话续存/动作数组 · P1 console 捕获 · P2 MCP 工具面（web_act/web_fetch）· P3 多标签 · §15.5 17 未定项。

## 21. 批 XII：浏览器能力链 P0/P1/P2（`BROWSER-CHAIN-AUDIT-2026-10-19` 核心建议落地）

### 21.1 P0 会话续存（提交 `e025fdf7a`）

- 根因：`browser_runtime` 原为逐 op 新建 runtime ⇒ `block_on` 结束即 drop ⇒ chromiumoxide
  连接任务全灭 ⇒ 每 op 静默重拉 Chrome + 全新空白页（「会话续存」名存实亡）。
- 修复：进程级 `OnceLock<Runtime>`（multi_thread / 2 worker / `nt-web-act`）；`CdpHold`
  （engine+session_id）常驻槽；`reset` 显式丢弃；dead-retry 仅对连接死亡类错误。
- 证据：A2 四 op 同页（js 造 `#out` → js 改写 → `text #out` 读到 clicked:hi）；
  B2 跨 HTTP 请求回读同值；C2 reset 后 `location.href` = about:blank。

### 21.2 P1 CDP 事件计数（提交 `b9788be78`）

- `CdpCounters{console_errors,failed_requests}` 会话级 AtomicU64（engine 持 map，两构造器同建）。
- `cdp_page` 事件泵：显式 `Runtime.enable()` + `Network.enable()`（AddEventListener 不
  自动开域，实测必需）+ `EventConsoleApiCalled` / `EventLoadingFailed` 双流计数。
- 纯判据 `is_console_error`（仅 Error 类）/ `is_net_failure`（canceled=Some(true) 不计 ——
  导航切换的连带取消不是失败）+ 2 单测。
- `dispatch_cdp` 包 `attach_cdp_counts`：快照臂度量保留、无快照臂回读 `session.snapshot`；
  GetContent/cdp_navigate 走 `ok_verified`；晶体回执追加 `[verify] console_errors=N
  failed_requests=M`（仅 Some 时，Http 会话不虚报）。
- e2e（真 Chrome）：`console.error` 同轮回执 0→1；img 127.0.0.1:1 后下一 op 0→1，此后
  稳定 1/1；P0 全套 @P1 二进制全绿。
- 勘误（实测）：example.com 2026 版**无 h1/div**（多语 p 直挂 body）——锚点须用 body
  或 js 造元素；`text` 缺选择器时 chromiumoxide 抛 `Error -32000: Could not find node
  with given id`（nodeId=0 → DescribeNode）——P3 打磨项。

### 21.3 P2 MCP 工具面（web_act / web_fetch / web_search）

- 架构：`entry/` 属主 bin 树、与 `bin/nt_crystal_serve.rs` 互不可调 ⇒ 抽 lib 单一源
  `l1_action/nt_io/nt_web_tools.rs`（300 行）：`WebActHost` / `web_act_blocking` /
  `web_fetch_text_blocking`；晶体 bin 删 5 段（−251 行）改 import，调用点零改动。
- scheme 守卫下沉 lib（MCP 面同享）；MCP 帧语义对齐 neobot `nt_trade_mcp`：**工具级
  失败 = `isError:true` 正常帧**，未知工具 -32602。
- 工具面 2→5：catalog 冻结 + e2e 10 帧 / 9 响应 / 5 工具名断言；单测新增 reset 幂等、
  坏 scheme、空查询（全离线确定性，不碰网络不拉 Chrome）。
- 搜索复用 `l2_perception::nt_world::nt_world_search::WebSearchTool`（与晶体 bin 同源）。
- 回归（新二进制，端口 19516/19517）：A2/B2/C2/D1/E2 五例全绿（判据与 P1 逐条一致；
  D1 四次 op 计数稳定 0/0；E2 console 同轮 0→1、failed_requests 隔 op 0→1 后稳定 1/1）。

### 21.4 证据矩阵

| 门 | 结果 |
|---|---|
| 构建（`--bin nt-crystal-serve --bin neotrix`） | BUILD_RC=0（编译 7m33s；锁排队 30min） |
| `cargo xl`（P1 提交前） | 14294 passed / 0 failed（含 p1_event_predicates 2 测试） |
| lib `nt_web_tools` 4 单测 | 4/4 ok |
| bin `neotrix` `nt_mcp_server` 9 单测 | 9/9 ok（T2_RC=0，20:56:46；含 5 工具冻结/`reset` 工具级真执行/坏 scheme/空查询） |
| e2e `nt_mcp_server_e2e`（真二进制） | 1/1 ok（T3_RC=0，20:58:53；10 帧/9 响应/5 工具名） |
| 晶体回归 5 例（A2/B2/C2/D1/E2） | 全绿 |
| `nt_lock_audit.py` | 可疑 0（rc=0） |
| `check-layer-deps.sh --strict` | PASS 0 violations |
| feature 门控风险 | 新增模块无 cfg；`nt_world` 无门控（已核）；仅有 `desktop` 涉及 mod.rs（非本模块） |

### 21.5 并发与归因（本轮实测）

- T2/T3 首跑 RC=101 真因＝**他窗在途升级** `crates/neotrix-types` lopdf 0.42→0.44
  （20:03 改 Cargo.toml、20:04 改 lock、call site 未跟上 ⇒ pdf.rs 4 处编译错），**非本窗
  代码**；20:06:57 其修复落地，20:14:48 `cargo check -p neotrix-types --lib` 转绿 ⇒ 重跑。
- 教训复用：并发下编译红先查 mtime（他窗 WIP 中间态，`LESSONS-2026-10-08` L3）；
  「本地红 ≠ CI 红」须按文件归属判读。
- 证据卷：`/private/tmp/nt_batch12/`（p2_build.log · p2_tests.log · p2_tests2.log ·
  p2_r1_1..4.json · p2_r2_1.json · nt_web_tools_final.rs · p2_apply.py）。

### 21.6 收工自查

- 提交链：`e025fdf7a`（P0）→ `b9788be78`（P1）→ `be46cb076`（P2）；每笔 `--stat` +
  `git log -S` 归属双查（P2 提交后 `git show --name-only` 复核 = 恰六文件，零夹带）。
- 门：`nt_lock_audit.py` 0 疑似 · `check-layer-deps.sh --strict` PASS · 晶体回归 5 例
  全绿 · 三组单测/e2e 见 21.4。
- 未动他窗面：`Cargo.toml`/`Cargo.lock`/`crates/neotrix-types/*`（其 lopdf 迁移）、
  `nt_tui_app.rs`/`exp_absorb.rs`（其 mutant 循环）均未触碰。
- 遗留候选（P3）：**多标签持久化**（engine 层仅簿记；Cdp 仍单 Page/会话 ⇒ 待接真页）；
  `text` 未命中选择器的迷惑错误映射 → 已由 §21.8 收口；SSRF 缺口（`::ffff:127.0.0.1`
  字面量绕过）→ 已由 §21.8 收口（`lvh.me` 类在本沙箱假 DNS 下不可复现，正路径由 P3c 实证）。

### 21.7 并行吸收（会同批完成，独立提交）

`cloudflare/security-audit-skill`（URL-only 入参 ⇒ NTS-B10 熔炼）：新增 `plugins/skills/security-audit/`
（SKILL.md 蒸馏 + upstream verbatim：schema/双校验器/65 测试/4 阶段契约/10 域 companion/PROVENANCE 逐文件 sha256）
+ 原生 `scripts/audit_gate.py`（双校验 + NT-1 证据路径接地 + NT-2 完成度 + `--selftest`）
+ `index.json` 注册（`skill_loader` 生产可发现）。判定=**新增**（仓内无安全审计能力，非平行模块）。

- 提交：`c5d41f9f1`（skill+index+落账）· `f7ba02fc2`（manifest skills count 66→67 C5 同步）
- 证据：selftest 5/5（good 绿；severity/ledger/NT-1/NT-2 四条各自实测见红）· 上游测试 34/34+31/31
  · `check-skill-gate` 本条目零 FAIL 死链 0 · `check_plugin_manifest` PASS 0 finding
  · `check-capability-manifests`/`check-agent-config` rc=0
- 落账：`docs/architecture/absorption/ABSORPTION-CF-SECURITY-AUDIT-2026-10-19.md`
- 缺口：skill_loader 的 cargo 级冒烟未跑（构建锁排队）；`run_status` 语义未进门（NT-2 用账本状态近似）

### 21.8 P3（SSRF 加固 + 选择器迷惑错误映射）

- 状态：**已应用并验证**（`p3_apply.py` 12/12 锚点命中；P2 提交 `be46cb076` 之后落盘，
  编译面不混）。提交 **`9443fcb28`**（四文件，+203/−29；`--only` 提交后 name-only 复核专属）。
- 验证链（`p3_verify.sh`，21:12:30 完成）：构建 `BIN_RC=0`（增量 1m34s）· 全 lib 套件
  **14336 passed / 0 failed / 41 ignored**（P3 四测试实测在列：`test_ssrf_refused` 扩展 ·
  `test_is_private_ip` · `p3_error_mapping::{selector_not_found_is_actionable,
  other_errors_pass_through}`）。
- e2e（真 Chrome；`p3_assert.py` **14/14 PASS**）：
  · `[::ffff:127.0.0.1]` → `SsrfRefused("[::ffff:7f00:1]")`（**P3 前旧判据仅认点分四段**
    ⇒ 此写法实为绕过面，见 policy.rs diff）；
  · `2130706433` → `SsrfRefused("127.0.0.1")`（旧码经 url crate 归一亦拦；本项为健壮性补强）；
  · **DNS 门正路径实证**＝`localhost.localdomain`（不被字符串规则拦截、解析为 ::1）
    → `SsrfRefused("localhost.localdomain -> ::1")`；
  · `text` 缺选择器 → `selector not found`（含选择器文本；不再泄露 `Could not find node`）。
- 回归：A2/B2/C2/D1/E2 在**独立 serve 实例**复跑全绿（`p3_regress.sh` + 宽容版 `p2_assert_p3.py`）。
- ⚠️ 三条实测勘误（诚实记录）：
  1. 本机 DNS 是**沙箱假 DNS**——所有域名（含 example.com）解析到 `198.18.0.0/15`（RFC2544
     透明代理段）⇒ `lvh.me` 类「公网域名→回环」在本机**不可复现**（改由 P3c 上式实证）。
     ⛔ **不得**把 198.18.0.0/15 加进 denylist——那会在本环境把一切导航拒死。
  2. 同实例串跑污染计数：P3a 的失败加载计入 `failed_requests` 且**跨请求会话续存**
     （P0 语义）⇒ 回归必须独立 serve 实例（首轮曾据此误报 A2「回归」）。
  3. E2「img 添加当轮 failed」原断言**过指定**：同二进制两样本 1/0 各见一态（事件到达 vs
     `[verify]` 快照读取的竞态）；确定性判据=同轮 console 0→1 + failed 单调 + 终态稳定 1/1。
- 内容：`policy.rs` 归一化（inet_aton 短写/整数/0x/`::ffff:` mapped v6）
  + 咽喉点 `polite_wait` 有界 DNS（1500ms；解析失败/超时=放行不 fail-closed）
  + `nt_cdp.rs` 4 处 `find_element` 错误映射 + 纯函数单测。
- 已知残留（诚实）：DNS rebinding 首解析窗口仍在（彻底解法=连接级固定 IP，另立项）。
- e2e 用例：`reqP3a/b/c.json`（SSRF 三连拒 / 选择器报错 / DNS 门正路径）。
- 证据卷：`p3_verify.log` · `p3_assert.py` · `p3_regress/`（含 E2 双样本 s1）· `outP3_1..3.json`。

### 21.9 P4 多标签真页（提交 `ef5dd1417`）

- 内容：`BROWSER-CHAIN-AUDIT-2026-10-19` §4「多标签/常驻会话」遗留项落地（词表与簿记原已存在；缺=Cdp 后端 session→单 Page）：engine `session→页表`（下标=tab index，与簿记对齐）· `nt_cdp` 按 `current_tab` 取页 + `cdp_ensure_page`（缺页真开 + stealth + 事件泵，多页共享会话事件计数）/ `cdp_drop_page`（真关页）· `nt_session` new_tab/close_tab 真页钩子（cfg stealth-net；失败回滚；newtab 落 URL 走礼貌/SSRF 门）· `nt_web_tools` 咽喉点映射 `newtab/switchtab/closetab`（serve ops 与 MCP 同享；switchtab 下标放 text）。5 文件 +228/−55。
- 证据：lib 14307✓（新增 switchtab 解析拒绝 / closetab 离线拒绝 / test_tab_bookkeeping）· e2e 真 Chrome（独立 serve 19524，双请求链）16/16 PASS（双 tab 独立文档互斥 / 跨请求 tab 持久 / 真关页+重排一致 / 末 tab 守卫）· `cargo check --lib/--bins` RC=0 · `nt_lock_audit` 0。卷 `/private/tmp/nt_batch12/p4/`。

### 21.10 Lane B —— WebRTC 泄露防护移植（提交 `d6284bb7d`）

- 裁决（源码逐处侦查）：原样复活 `_StealthBrowser` 零收益 —— 其指纹注入用 `Runtime.evaluate`（导航即失效）且与活 Cdp 后端（UA/stealth/proxy/事件计数）功能重复 ⇒ 结构体维持 **KEEP-DEAD**（头注立判据 + 复活前提），只移植泄露防护增量：`CDP_LAUNCH_ARGS` 常量化 + `--enforce-webrtc-ip-permission-check` + `--force-webrtc-ip-handling-policy=disable_non_proxied_udp`；⛔ 不取 `--disable-webrtc`（RTCPeerConnection 缺席自身即检测面）。2 文件 +50/−13。
- 证据：变异红 `launch_args_tests` FAILED（22:04，注释掉一项即红）→ 全量绿 **14315 passed / 0 failed / 41 ignored**（22:10，`p4b_test.log`）→ e2e 回归 16/16（19525 实例）→ `nt_lock_audit` 0。

### 21.11 裁决批：蜕皮（提交 `f29b8cca6`，20→18）

- qtest-prefix-drift 退场（他窗 `2c24a093f` 前缀修正 + 真仓路径用例×2；本窗 22:10 独立复跑含 6 qtest 用例全绿）· ci-fmt-drift 退场（决策点已由 fmt 棘轮显式裁决入 ci.yml，2098 文件基线豁免；全量清理归 `ci-fmt-drift-sweep`，须冻结窗口）。`nt_molt --check` rc=0。

### 21.12 收口两笔（本窗直接接管）

**（a）pdf 字体盲区修复（提交 `46b999e36`；蜕皮 `0d4edaa54`，15→14）**

- `find_system_font_for_text`：候选表抽 `font_candidates()` + 补 4 条发行版 Noto CJK 路径（opentype/noto · noto-cjk · google-noto-cjk · truetype/noto）；目录回退改 `scan_font_files()` 递归深扫（MAX_DEPTH=6 防符号链接环；扩展名过滤 ttf/otf/ttc/otc 与既有语义一致；TTC 多 face/跳 .notdef 语义不变；父子目录重叠去重）。1 文件 +118/−21。
- 证据：**变异探针 RED**（递归步 no-op ⇒ fixture 深目录用例 FAILED「实际得到 []」；同轮 candidates 用例 PASS）· **全量 GREEN** `cargo test -p neotrix-types --lib` = **431 passed / 0 failed** · 集成 lib 14321✓ / bin 61✓（§21.13 同批）。探针纪律：变异体仅存 `/tmp`（e39e5050…），工作树终态=原件（e82e6220…）；RED 证据 `pdf_red.log`。
- 来源透明：本窗并行车道子代理会话（rate limit 中断）遗留 WIP；本窗接管审读、补齐变异/回归证据链后入库。

**（b）MCP `web_act` 描述补多标签（提交 `f18d4fbe0`，同批快照重 dump）**

- 咽喉点已支持（P4）；发布面缺失 ⇒ 4 处补齐（description / action 枚举 / text / url）。快照只由 `--dump` 重生成并随提交。2 文件 +10/−9。
- 证据：**先红**（dump 前 `--check` rc=1，diff 恰为 4 处描述）→ **后绿**（`--dump` rc=0 → `--check` rc=0「✓ 快照与 live 一致」）· 回归 `cargo build --bin neotrix` rc=0 + lib 14321✓ + bin 61✓（含 `tools_list_matches_committed_snapshot` / `tools_list_has_five_frozen_tools`）· 门口径 `5bb54a910` 扩口（normalize 覆盖 title/outputSchema/annotations/_meta）下重 dump；server 无新字段 ⇒ 快照 3 字段形制不变。
- 互引：他窗 `52c48329d` §16.4 对同一门红（本窗 WIP 描述 vs 旧快照）的现场定性与处置指令（「待该窗提交后同提交 dump」）已由本提交闭合。

### 21.13 收口批全量回归（heavy_batch2，23:44:51–23:55:39）

`cargo test -p neotrix-types --lib` = 431✓/0 · `cargo build -p neotrix --bin neotrix` rc=0（4m22s）· MCP 门先红后绿 · `cargo test -p neotrix --lib --bin neotrix` = lib **14321 passed / 0 failed / 41 ignored**（74.07s）+ bin **61 passed / 0 failed**（12.65s）· 终态三文件（快照+pdf+server）。
**事故与恢复（诚实记录）**：首跑批（23:30 启）完成 PDF RED 后被平台重启杀死于 GREEN 步；trap 生效（探针自动还原，终态 md5=原件），RED 证据无损；23:44 续跑批（heavy_batch2）跳过 RED 从 GREEN 接续，全绿（批脚本前置自检 pdf.rs=原件防探针滞留）。

### 21.14 决策溯源对照档入库（`762ae232e`）+ motion 勘误（`384da06f5`）

- `DECISION-PROVENANCE-COMPARE-2026-10-19.md` 入库（196 行）：实现级对照（钉版 `ca6c9f19` raw 逐文件 + 本仓 file:line 全字段级 + §3 无截断粒度修正 + §5 四条裁决含重评条件与最小切片预案 + §7 复跑附录）。条目已由他窗 `ac66164a2` 退场；本档为主窗会审后保留的实现级伴生档（XREF 独立档已撤档，勘正入头注）。
- motion 勘误：BATCH-10 §2.2 item14 触发条计数 13→**14**（源件 `skills/review-animations/SKILL.md`@`2d228630` 实列 14 + `design-core:71` 实测 14 双证）。

### 21.15 未决裁决（本窗侧，逐条）

| # | 未决项 | 裁决 | 依据 / 复核条件 |
|---|---|---|---|
| 1 | pdf 扫描盲区 | **闭合**（`46b999e36` + 蜕皮） | 变异 RED + 全量 GREEN 双证；Linux 真机面留 CI/下窗复核 |
| 2 | MCP 发布面描述 | **闭合**（`f18d4fbe0`） | 门先红后绿；CI test job 双步下轮复核 |
| 3 | motion 勘误 | **闭合**（`384da06f5`） | 源+本地双证 |
| 4 | provenance 档 | **闭合**（`762ae232e`） | 主窗会审；不重复记账 |
| 5 | `_StealthBrowser` | **KEEP-DEAD 维持** | 头注判据；复活前提=解决 `Runtime.evaluate` 导航失效面（§21.10） |
| 6 | DNS rebinding 首解析窗口 | **另立项**（本批不做） | §21.8 已记；正解=连接级固定 IP |
| 7 | WebRTC flag 端到端行为 | **观察项**（重评=真机 e2e 立项） | 本批仅单测钉 flag 存在；行为验证需真 Chrome WebRTC 探针 |
| 8 | P4 e2e 入 CI | **观察项** | e2e 需真 Chrome + 独立 serve；入 CI 先设计无头 Chrome 步骤 |

### 21.16 核心建议（给下一窗）

1. **先看下轮 CI**（靶标=desktop 锁提交后）：pdf 面双修已闭合；CI ref gate 脚本已入库（`60b1c031c`）；MCP 门双步应回显快照一致。
2. **MCP 面若发布新字段**（title/outputSchema/annotations/_meta 或 resources/list）：Python 门已扩（`5bb54a910`），**Rust 侧 `normalize_tools` 仍 3 字段**（`7f37c8b34` 注）⇒ 须同批扩 Rust 侧 + `--dump` 快照随提交（防「Python 门红而 Rust 绿」双侧口径不一）。
3. **pdf 深扫真机验证**：fixture 测已平台无关；Linux 发行版真布局留 CI 或真机复核。
4. **WebRTC 防护行为级验证**：如需，建真 Chrome WebRTC 探针（e2e 框架已有：独立 serve + CDP）。
5. **动作面同步纪律**：P4 教训——实现先落地、MCP 发布面延迟到本批才补；以后新动作同批补 tools/list 描述 + `--dump`。
6. **吸收/队列面**：队列已清零（`0acd32bef` + §9.22-B 三波普查）；新吸收一律 `neotrix-experience absorb` 直落（不投 pending-absorb.json 槽，§9.22 D-5）。

### 21.17 收工自查（模板 §8）

- 提交链（本窗本轮 8 笔）：`ef5dd1417` → `d6284bb7d` → `f29b8cca6` → `762ae232e` → `384da06f5` → `46b999e36` → `0d4edaa54` → `f18d4fbe0`；每笔 `--only` + `git log -S` 归属自查（各笔只见本笔）。
- 门：`nt_molt.py --check` rc=0（14 条在账）· `nt_lock_audit.py` 0 可疑（neotrix-core/src + crates/neotrix-types/src + crates/neotrix-neobot/src 三面扫）· `check-mcp-schema.sh --check` rc=0（提交后终检）· worktree gate check rc=0（3 worktree 均他窗，未触碰；本窗无新开）。
- 探针纪律：变异探针两次进出（首跑被杀即撤存 /tmp + 还原；续跑批前置自检 pdf.rs=原件）；工作树终态 `rg MUT-PROBE` 空。
- 未动他窗面：`docs/architecture/absorption/` 他窗 untracked/modified · `.worktrees/ui-rel2` · p2a-symregex · desktop-ui/neobot 等 WIP 均未触碰；`TODO.yml` 仅退本窗条目。
- 交接 stamp：本 append 后重 stamp（见 `.attest`）。

---

## 22. 批 XIII：遗留清理 + 核心建议执行 + 收尾（2026-10-20 07:0x–07:3x）

对照指令（清理遗留任务 / 吸收熔炼 / 待吸收队列核查 / 核心建议执行 / 并行加速 / 经验吸收收尾）：本批 = 空模块棘轮整票 burn-down + §21.16-2 核心建议落地（MCP 双侧对齐）+ seal_drive 定策（integration-surface D 闭合）+ TODO 蜕皮（1 条退场）+ windows-leg 证据刷新；CI 依赖项与他窗活跃面明示阻塞（§22.7）。

### 22.1 空模块棘轮 burn-down：9→1（整票退场）

判据链：`EMPTY_MODULE_BASELINE` 15（68edce7ad）→ bd95a98e0 re-export 门面识别修正后实存 9 → 本批 9→1。

| 处置 | 对象 | 依据 |
|---|---|---|
| 删 | `gateway/stealth_middleware.rs` | 零导出（全仓复核无代码消费） |
| 删 | `l1_action/nt_io_download.rs` | 全仓零代码消费 + `neotrix-core publish=false`（find/grep 交叉复核） |
| 收编 | `nt_core_consciousness_tree/selftest.rs` → 模块根（register fn 后） | 逻辑并入，路径不变 |
| 收编 | `seal_core/core/brain_mut_view.rs` trait → `seal_core/core/mod.rs` | 与 seal_done 同族收进 core 根 |
| 收编 | `handlers_consciousness.rs`（+`#[path]` 六连）→ `handlers_consciousness/mod.rs` 规范布局 | 模块树路径 `handlers_consciousness::nt_*` 不变 |
| 重判 | `context_budget.rs` / `nt_world_code_search.rs` / `nt_memory_schema.rs` | rustfmt 多行 `pub use path::{ ... };` 纯门面被误判 stub；`is_reexport_only` 扩口（续行只许路径字符、不得以 `;` 结尾、`{}` 配平归零才计入；防 `}; const X` 夹带） |
| 受认设备注（余 1） | `src/bin/uniffi-bindgen.rs` | uniffi 约定入口（`uniffi::uniffi_bindgen_main()`），无合并/删除空间 |

**构建教训（新）**：`run.rs` 是**文件模块**，裸 `mod handlers_consciousness;` 会查 `run/` 子目录而非同级目录 ⇒ 首轮构建 E0583 + 5×E0599；修法 = 保留显式 `#[path = "handlers_consciousness/mod.rs"]`（同目录 `#[path = "handlers_*.rs"]` 惯例不变）。基线注释已写明演进链（15→9→1），只许继续下调。

### 22.2 MCP 双侧口径对齐（执行 §21.16-2 核心建议）

- Rust `normalize_tools`（`nt_mcp_server.rs`）由 3 字段扩至 name/description/input_schema + title/output_schema（双别名归一）/annotations/_meta（null 跳过，对齐 Python `is not None`）。
- 新单测 `normalize_tools_keeps_official_extended_fields`；**结构性发现**：`entry` 只挂 `src/main.rs` ⇒ 该测试属 **bin 目标**，`cargo test --lib` 覆盖不到（L6 教训复现）——验收命令 = `cargo test -p neotrix --bin neotrix nt_mcp_server`（11 passed）。
- Python 门注记同步（`nt_mcp_schema_gate.py`）；`tools_list_matches_committed_snapshot` 绿（tools/list 输出未变，快照无需重生成）。

### 22.3 seal_drive 定策（integration-surface D 项闭合）

按 `.config/nextest.toml` t3 分层明文约定（需 env/socket/sleep/权重的测试一律 ignore + 文档注明夜跑命令）：`tests/seal_drive.rs` 加 `#[ignore = "重（>7min / 931MB 峰值）：夜跑 t3…"]` + 文件头定策注（夜跑命令在注内）。lib 层 seal_loop 单测 8+ 处覆盖不丢；实测 `--test seal_drive` = 1 ignored / rc=0。

### 22.4 windows-leg 证据刷新（票保留，CI 阻塞）

0620ab115 已修 proxy_control（`#[cfg(unix)]` 收口 + not(unix) 同名签名 stub；cfg 反转探针 + run-69 首验）⇒ 票内「余 proxy_control」文本陈旧，已订正；bins 静态面净（`nt_desktop.rs:787` 已门控）。本地无 windows target（rustup 仅 aarch64-apple-darwin；交叉被 ring/aws-lc-sys 等挡）⇒ 剩余验收唯一路径 = CI windows job。TODO 票 title/evidence 已刷新。

### 22.5 待吸收队列核查

`.neotrix/` 无 pending-absorb 文件（直落制运行中）；absorption-audited.json 5 条为历史记录非队列 ⇒ **无待吸收积压**（承 §21.16-6 / §9.22 结论，本批复核）。

### 22.6 验证矩阵（重型命令全部经 `nt_build_lock.sh --strict`；mem gate OPEN avail=409659）

| 命令 | 结果 |
|---|---|
| `cargo test -p neotrix --test architecture_constraints` | **13 passed / 0 failed** rc=0（含 test_no_empty_modules count=1、test_reexport_only_detection 11 断言） |
| `cargo test -p neotrix --lib` | **14323 passed / 0 failed / 41 ignored** rc=0 |
| `cargo test -p neotrix --bin neotrix nt_mcp_server` | **11 passed** rc=0 |
| `cargo test -p neotrix --test seal_drive` | 1 ignored rc=0（按定策） |
| 变异探针 A（摘除多行支持） | test_no_empty_modules + test_reexport_only_detection **双 FAILED** rc=101 |
| 变异探针 B（注释扩展字段块） | normalize_tools_keeps_official_extended_fields **FAILED**（left Null / right "number"）rc=101 |
| 还原后复跑 A/B | 13 passed + 11 passed rc=0（GREEN）；`grep 变异探针` 零残留 |
| `nt_lock_audit.py` 三面（src / neotrix-types / neotrix-neobot） | 0 可疑 |
| `nt_molt.py --apply` + `--check` | architecture-constraints-ratchet 退场；**13 条在账** rc=0 |

### 22.7 未动面与阻塞（交接给下一窗）

- **CI 阻塞面**（无 gh CLI / 无 CI 访问）：windows-leg 终验 · arch-gates 下轮 run 复核 · windows-ledger run-71 验收 · cli-clippy 1.99 演练 · fmt sweep · perf bake · test-action 发布通道。均「等 CI」类，非源码面待办。
- **他窗活跃面（未触碰）**：security-wiring 删除项（ApprovalManager / NtSecrets / find_secrets —— benchfix 窗在该面迭代，须协调后动）· `crates/neotrix-neobot/src/nt_owner_auth.rs`（untracked WIP）· `neotrix-core/tests/nt_trade_pg_e2e.rs`（MM）· `.neotrix/capability_registry.json`（他窗会话产物）。
- 归属自查：bd8800365（12 文件）/ 12f82ae53（2 文件）各只见本笔路径；`--only` + `git show --stat` 逐笔核。

### 22.8 收工自查（模板 §8）

- 提交链（本批）：`bd8800365`（burn-down+门扩口）→ `12f82ae53`（MCP 双侧对齐）→ 本笔（seal_drive+TODO+§22）。
- 门（改 .rs 后全量重跑）：`nt_lock_audit` 三面 0 · `nt_molt --check` rc=0（13 条）· architecture_constraints 13/13 · lib 14323✓ · bin mcp 11✓ · seal_drive 1 ignored。
- 探针纪律：两探针同批植入 → 双 RED（rc=101）→ 即还原（grep 零残留）→ 复跑双 GREEN；探针未在提交窗口内停留。
- worktree gate（check 实测 rc=4）：worktree=2 个均**他窗活跃**（`/private/tmp/nt_fix75` 脏 1 · `followups-1020` 脏 2，均近 3h 有改动 ⇒ 勿删；target 3.6G 可用 `clean` 回收但两窗在用，暂缓）；主树另有他窗未提交（capreg / nt_trade）不在本批。本窗无新开 worktree ⇒ 无 prune 义务。
- 未动他窗面：见 §22.7 清单；`TODO.yml` 仅退本窗条目。
- 交接 stamp：本 append 后重 stamp（见 `.attest`）。

## 23. 批 XIV：安装对话框崩溃面产品侧收口（选项 a）+ TODO 账目校准（2026-10-20 08:3x–10:0x）

### 23.1 裁决与落地

`install-dialog-null-panel-crash` 票内两选项 ⇒ 采 **(a)**（撤原生面板，彻底消崩溃面）；(b) 不可行（tauri-plugin-dialog 2.8.3 在 main 线程 `unwrap` RecvError，本仓无法 catch；main 线程展开跨 FFI 即整进程退出）。改动 7 文件：

| 文件 | 改动 |
|---|---|
| `desktop-ui/src/main.rs` | `plugin_install(app: AppHandle)` → `fn plugin_install(path)`；空路径守卫（触盘前拒绝）；`plugin_install_file` helper 不动 |
| `desktop-ui/parts/05-main-panel.html` | 输入 `#plugin-install-path` + 按钮（文案「安装插件」） |
| `desktop-ui/parts/03-panel-css.html` | `.mini-actions input` 样式（与 `.field input` 同语汇） |
| `desktop-ui/parts/12-script-boot.html` | `invoke("plugin_install", { path })` + 空值前置拒绝 |
| `desktop-ui/prototype/index.html` | `build-prototype.sh` 重拼产物（172376B） |
| `desktop-ui/ui-contract.json` | `--update` 重生成（`args_keys: ["path"]`） |
| `plugins/scripts/ops/nt_neobot_realprobe.py` | `run_r6_dialog` → `run_r6_install`（空输入=本地拒绝/无 sheet/app 存活；填新 manifest `R6_TAIL_SEED` 走真 invoke）+ selftest H2 |

### 23.2 验证矩阵

| 项 | 结果 |
|---|---|
| `cargo check --all-targets`（desktop-ui 独立 workspace） | rc=0 |
| `cargo test plugin_install` | **2 passed**（含新增 `plugin_install_rejects_blank_path`） |
| 变异探针：删 `is_empty` 守卫 | `plugin_install_rejects_blank_path` **FAILED** rc=101（日志 `mutA.log`） |
| 还原后复跑 | 2 passed rc=0；`cmp` 与预变异副本一致（探针零残留） |
| `nt_ui_contract.py --update/--check` | PASS；`--selftest` 21/21 |
| 探针 `--selftest` | 14 项过（含新增 H2 夹具） |
| `nt_lock_audit.py desktop-ui/src` | 0 可疑 |
| `build-prototype.sh` | 重拼两次（改 CSS 后二次）；内嵌核验待 release 二进制 |
| release 构建（探针二进制） | **未成**：`sccache: Compile terminated by signal 9` ⇒ `release2_rc=101`（环境资源杀进程，非代码错；release 产物仍 10-19 14:13 旧版） |
| 真机探针复跑 | **未跑**（他窗在用机 ⇒ 按 `handoff-neobot-pet-openui-2026-10-19.md` §5 单焦点纪律推迟，不冒充已验） |

### 23.3 关键教训（已落 KB cycle 2061）

- ⭐ `frontendDist=./prototype` 是 `parts/*.html` 的**拼装产物**，而 `tauri-build` 只 `rerun-if-changed tauri.conf.json + capabilities`，**不追踪 prototype 内容** ⇒ 改 parts 不重拼 = 静默发旧 UI（本次险些让探针撞回已修崩溃面）。判据见 `desktop-ui/target/release/build/neobot-*/output`。
- 探针步骤与产品实现**耦合**：产品改后必须同步改探针判据（否则下一跑假红/误判），且新 fixture 要登记进 `--selftest`。
- 后台重型构建被外层超时 `Terminated: 15` 时，先查 `nt_build_lock.sh --status` + 进程现场，再决定续跑；release 构建在共享机并发下不可当同步步骤。

### 23.4 TODO 账目

- `integration-surface-burndown`：B 批 **19/19 收口**（余 7 条 arch 已由 f95c73ad6 + bd8800365/12f82ae53/1f912493f 全转绿；architecture_constraints 13/13）；D 已定策落地；余仅 healing SIGSEGV（环境相关，本地不可定性）。
- `install-dialog-null-panel-crash`：代码面收口（选项 a），余真机探针复跑 ⇒ **留账**。
- 新增 `attachment-native-dialog-same-crash`：`attachment_add` 仍用同一原生调用面（L1932/L1936-1938），未复现，需产品侧裁决。
- `neobot-ownerauth-nonmac-unused-pathbuf`：他窗 50304f276 已按票内修法落地（L30 `use std::path::Path;` + `#[cfg(target_os="macos")] PathBuf`）；交叉检查见 §23.6。

### 23.5 经验吸收（收尾）

- `neotrix-experience absorb` cycle **2061**：10 条（list 核对 10；`route-verify` 0 ghost / 151 routes）。
- 自动蒸馏 **0 组**：所用二进制建于 07:22，**早于**他窗 50304f276（07:42，CJK 二元字修复）⇒ 该结果来自旧实现，不能用于判定修复效果；重编 `neotrix-experience` 后复验（已立 TODO）。

### 23.6 `neobot-ownerauth-nonmac-unused-pathbuf` 退场（交叉检查实证）

- 他窗 50304f276（07:42）已入 HEAD，内容与票内修法逐字一致：`crates/neotrix-neobot/src/nt_owner_auth.rs` L30 `use std::path::Path;` + `#[cfg(target_os = "macos")] use std::path::PathBuf;`。
- 判别检查（票面验收的「非 macOS 平台 -D warnings」）：`RUSTFLAGS="-D warnings" CARGO_BUILD_JOBS=2 cargo check -p neotrix-neobot --target x86_64-pc-windows-gnu` ⇒ **rc=0**（1m19s；日志 `/private/tmp/nt_batch13/win_check2.log`）。
- ⚠️ 前提坑：本机 PATH 默认 `/opt/homebrew/bin/rustc 1.94.0`（无 windows target std ⇒ 首次尝试 `E0463 can't find crate for 'core'`）；仓库 `rust-toolchain.toml` 钉 **1.95.0**（`~/.cargo/bin` rustup 代理），其 windows-gnu std 已装（59 件）⇒ 交叉检查必须 `PATH="$HOME/.cargo/bin:$PATH"`。
- 非 macOS 分支在 linux/windows 共用同一 cfg 谓词 ⇒ windows 面覆盖 linux 面；本机无 linux target（rustup 仅 aarch64-apple-darwin + x86_64-pc-windows-gnu）⇒ linux 终验归 CI。
- 退场：TODO 14 条在账（13 − 本票 + `attachment-native-dialog-same-crash` + `exp-distill-cjk-verify`），`nt_molt.py --check` OK。

### 23.7 收工自查

| 项 | 结果 |
|---|---|
| `nt_worktree_gate.sh check` | rc=4（主树未提交=本批，提交后复跑；他窗 worktree 2 个活跃 `nt_fix75`/`verify1020` ⇒ 勿删） |
| `nt_lock_audit.py desktop-ui/src` | 0 可疑（改 `.rs` 后已重跑） |
| `nt_molt.py --check` | OK —— 14 条在账 |
| `nt_ui_contract.py --check` / `--selftest` | PASS / 21/21 |
| 探针 `--selftest` | 14 项过 |
| 经验吸收 | cycle 2061 = 10 条；route-verify 0 ghost / 151 routes |
| 未跑项 | 真机探针（单焦点纪律）· release 二进制（signal 9 环境杀）· linux 交叉检查（target 未装）⇒ 均已在 TODO/本节写明触发条件 |

---

## §24 批 XV：外部成熟产品对标 + 迭代缺陷修复核心建议（2026-10-20）

### 24.1 交付物

- 新文档 `docs/plans/2026-10-20-trade-ecommerce-benchmark-core-recommendations.md`（220 行）
  - §2 商业成熟产品对标 12 项（其中 4 条**已抓全文**：Shopify Managed Markets / Odoo 三单匹配 / WCO HS / EU IOSS；其余为检索摘要，证据等级已逐条标注）。
  - §4 进化 E1–E6；§5 缺陷 D1–D8（每条带 `file:line` + 修法 + 验收）；§7 排期批 A–F。
- 与旧路线图（`2026-10-17-trade-procurement-evolution-roadmap.md`）的关系：旧件是**功能路线**（P0–P4），本件补「商业对标 + 地基缺陷 + 可验收判据」，不替代旧件。

### 24.2 本窗最硬的代码取证（D3 收货非原子）

- `nt_trade_store.rs:1190` `self.upsert_purchase_order(&po)?;` 之后 `:1192-1200` 才 `self.add_inventory_stock(...)?`，**两次写之间无事务**。
- 失败面：库存写入失败 ⇒ 函数返回 Err，但 PO 已按 `received_qty` 落库；注释写「调用方可重试」，而重试会再次收货 ⇒ **重复入库**。
- 建议（票面草稿见建议文档 §5 D3）：单事务包 PO 更新 + 库存（审计在 handler 层 `audit_or_warn`，按 P3-3「审计失败不改判」不入本事务）；失败回滚；`BEGIN IMMEDIATE` + `busy_timeout`。
- → 2026-10-20 本窗已按此实现（单事务 + 回滚测试），**验证状态见 §24.4/§24.5**（未跑绿前不结账）。
- 反证（防误报，R-SCAN）：审计**不是**缺失 —— `api.rs` `audit_or_warn` **39** 处接线（P3-3，24 个采购写端点）；core HTTP 有 Bearer（`nt_io_web/server.rs:261`）；事件总线有 `idempotency_key`（`event_bus.rs:285`）但 HTTP 层未接（D4 成立）。

### 24.3 其余缺陷摘要（全文见建议文档 §5）

| ID | 一句话 | 关键证据 |
|---|---|---|
| D1 | 金额 `f64` / SQLite `REAL` | `nt_trade_store.rs:80/91/126/142/213`；`data_model.rs:265/331` |
| D2 | 无汇率快照/本位币 | `currency: String`（inquiry 78/99/154；PO 86/107）；全仓 trade 无 `fx_rate` 生产字段 |
| D3 | 收货非原子 | 见 24.2 |
| D4 | HTTP 写接口无幂等 | `api.rs` 无 `Idempotency`；event_bus `idempotency_key` 未接 |
| D5 | 无发票实体/三单匹配 | schema V1–V10 无 `vendor_invoice` |
| D6 | 审计失败不阻断 | `audit_or_warn` 注释（`api.rs:2895`）「失败只告警不改判」 |
| D7 | 库存仅余额、无流水/预留 | `trade_inventory`（`nt_trade_store.rs:207+`）；`InventoryEngine` 自注「内存台账」（`nt_trade_inventory.rs:71`） |
| D8 | 分析口径缺时间 | `days_in_stage: 0 // TODO`（`nt_trade_pipeline.rs:443`） |

### 24.4 全链条审计（本窗，2026-10-20）

权威门清单由 `nt_affected_gates.py`（stdin 喂 5 条变更路径）给出 **11 门**：

| 门 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | ⛔ 共享树**无法通过**：他窗未跟踪 WIP `nt_core_recursive_harness.rs`（mtime 10:22，仍在写）在测试态硬编译错误 **E0603**（`nt_core_consciousness_tree::types::BranchKind` 私有；`pub mod nt_core_recursive_harness;` 声明在其改的 `l5_cognition/mod.rs`）⇒ 改用**干净 worktree** 验证，结果回填 |
| `check-claims-numbers.sh` | rc=0 advisory（预存：AGENTS.md 97 vs task-index 99，**非本窗**） |
| `check-doc-claims.sh` | rc=0 PASS |
| `check-doc-drift.sh` | rc=0（5 条 known deadlink，均 src-tauri 预存） |
| `check-forbid-coverage.sh` | rc=0 OK |
| `check-layer-deps.sh --strict` | rc=0 PASS（0 violation） |
| `check-layout.sh` | rc=0 advisory |
| `check-orphan-dirs.sh` | rc=0 advisory，但报 **NEW** `handlers_consciousness`（7 .rs）「从未编译」= **假阳性**：`run.rs:16-17` 用 `#[path = "handlers_consciousness/mod.rs"] mod handlers_consciousness;` 收编（commit `bd8800365`，他窗 2026-10-20 结构重构）⇒ 门不识别 `#[path]`，按 R-SCAN 记门缺陷、**不动他窗脚本** |
| `check-silent-failure.sh` | rc=0 PASS（0 NEW） |
| `check-unwrap.sh` | rc=0 PASS（0 new；486 known） |
| `nt_lock_audit.py` | 0 可疑（改 `.rs` 后重跑） |

补充：`check-naming.sh` rc=0（baseline 1530→1526，-4；advisory）；`nt_molt.py --check` OK（15 条）。

结论：**10/11 绿 + 1 门假阳性**；`cargo test --lib` 走干净沙箱，结果回填。⛔ 共享工作树含他窗未提交变更（`git status --porcelain` 22 项 + 他窗未跟踪 harness WIP），数字只信干净检出。

**干净检出验证沙箱**：主树那次 `cargo test --lib`（10:26–10:29）的 E0603 失败**不计入本窗证据**（他窗 WIP 阻塞整个 lib 测试态）。沙箱做法——`git worktree add --detach .worktrees/d3verify1020 542bc53de`（HEAD）→ 拷入 `nt_trade_store.rs`（sha256 前缀 `7118e21dbf08`，两树一致）与 `nt_trade_pipeline.rs` → `CARGO_TARGET_DIR=主 target` 复用依赖跑 `cargo test -p neotrix --lib`。结果：**（待回填）**。

### 24.5 D3/D8 实现（代码已落，验证状态见 §24.4）

**D3 收货原子性**：
- `receive_purchase_order` 改 `BEGIN IMMEDIATE` + 闭包 + COMMIT/ROLLBACK；读-改-写全在事务内（`nt_trade_store.rs`）。
- 新增连接级 helper `*_conn`（upsert/get PO、`add_inventory_stock`、upsert/get inventory），公开方法加锁后委托 ⇒ 事务内**不重复加锁**。
- 新测试 `receive_purchase_order_rolls_back_po_when_inventory_write_fails`：`DROP TABLE trade_inventory` 制造第二写失败；断言 Err + 状态仍 `Confirmed` + `received=0`。判别力：旧实现会留下 `PartiallyReceived/3.0`。
- ⛔ 未跑绿前不得报 PASS；变异探针（把 `BEGIN` 换成 `SELECT 1`）待在绿后执行并回填。

**D8 `days_in_stage`**：
- `pipeline_view` 委托 `pipeline_view_at(now)`；`days_in_stage` = 最近一次进入当前阶段的 `stage_history.changed_at`（无历史用 `created_at`）/ 86400。
- 新测试 `test_pipeline_view_days_in_stage`（进入 3 天 / 无历史 5 天）。
- 语义：`pipeline_view()` 从恒 0 变为真实天数（API 不变）。

### 24.6 自我循环接线（能力融入）

- **会话吸收**：`target/debug/neotrix-experience absorb /private/tmp/nt_batch13/absorb-trade-d3-d8.json`（session `trade-d3-d8-audit-2026-10-20`, cycle 2062）。
  - **8/8 条落库**（按 session_id 精确计数 8）；KB `experience` 命名空间 **25,295 → 25,504**。
  - 自动触发蒸馏：**2 组 / 6 条原始经验标记 distilled**；3 条高信号提升；**4 条迭代目标写入 `.neotrix/capability_registry.json`**。
  - ⚠️ `.neotrix/capability_registry.json` 同时含他窗未提交 WIP（496 行新增含 NT-REPAIR 等）⇒ **本窗不提交该文件**；4 条目标的 rationale 可在该文件 diff 中查到。
  - 旧 bin 的 CJK 修复只覆盖 `exp_distill::high_signal_words`（`git show 50304f276` 已证），absorb 路径不受影响；本次 2 组**不作为 CJK 修复已验**的证据（组内可能靠 ASCII token），新 bin 复验见 §24.7。
- **意识 tick**：`consciousness_tick(cycles=1)` 后 cycle **21→22**，phi **0.618→0.641**，coherence **0.782→0.785**，fruits **214→225**；status 同步为 cycle 22。接线依据：`handlers_consciousness/nt_consciousness_tick.rs:55-82` 每 tick 读 `kv_list("experience")` 作为 `soil.experience_branch_count` 再 `run_growth_cycle()` ⇒ 新经验被下一 tick 消费。
- ⚠️ 该目录正是 §24.4 假阳性所指的 `#[path]` 收编目录 —— **它确实在编译**，tick 工具实测生效，反证门告警。

### 24.7 exp-distill CJK 复验（新 bin 待跑）

- 现状：旧 bin（07:22，早于 50304f276/07:42）absorb 后自动蒸馏出 2 组（CJK 条目），但组内可能由 ASCII token（git/commit/hunk/WIP）驱动 ⇒ **不能证明 CJK 二元字修复生效**。
- 待跑：`cargo build -p neotrix --bin neotrix-experience`（root 锁释放后）→ `target/debug/neotrix-experience distill --domain NT-META`（或全库）→ 期望 ≥1 组；记录组数/条目数，与 Python 复刻预测（9 组/56 条）对照。

### 24.8 探针二进制与真机

（待填：本窗已杀 30min 未完成的 desktop-ui debug 构建以让位审计测试；未声称验证）

### 24.9 TODO 账目与收工

| 项 | 结果 |
|---|---|
| 本窗文件 | `nt_trade_store.rs`、`nt_trade_pipeline.rs`（D3/D8）· 建议文档 · 上线测试规划 · 本交接 · `TODO.yml` |
| `nt_molt.py --check` | 新增 `trade-web-launch-blockers` 后待跑（见 §24.10） |
| `nt_lock_audit.py` | 改 `.rs` 后已重跑，0 可疑（§24.4） |
| 干净沙箱 | `.worktrees/d3verify1020` 测试进行中；完成后 `prune` 收掉 |
| 未跑项 | D3 变异探针（待绿）· 新 exp bin CJK 复验（root 锁）· 真机探针（单焦点）· P0 修复（本轮只规划） |
| 提交 | 规划稿已提交 `1e102898f`（初版 2 文件 / 583 行）+ `fb801b467`（§12 执行清单 + 绑定策略，+91/−2）；代码两 `.rs` 待 D3/D8 验证后再提交；`capability_registry.json` / `desktop-ui/src/main.rs` / 他窗 WIP 不提交；每次 `--only` 后 `git show --stat` + `git log -S` 自查 |

### 24.10 Web 上线测试规划设计（2026-10-20，本窗新增）

**交付**：`docs/plans/2026-10-20-trade-web-launch-test-plan.md`（S0–S6 排期、AUTH/E2E/RECV/MONEY/DUR/PERF/SEC/UI/OBS/MIG 用例表、Go/No-Go、回滚演练）。

**执行清单**：同文件 **§12**（L-01..L-07 上线阻断 / C-01..C-04 契约 / D1–D8 数据地基 / E1–E6 进化 / O-01..O-05 运营 + 关键路径 + S0 命令）。

**结论：当前不具备上线条件。** 代码级取证 3 个 P0：

1. **P0-1 贸易面未鉴权**：`auth_middleware` 只匹配 `/api/`（`server.rs:265`）；贸易面 62 条唯一路径 / 77 条 `.route`（`server.rs:392–612`）；设置 `NEOTRIX_API_TOKEN` 后绑定 `0.0.0.0`（`server.rs:717–719`）⇒ 公网可写客户/合同/收款/PO。控制台 `get/post` 不带 Authorization（`api.rs:1060–1061`）。
2. **P0-2 生产库内存态**：`TradeStore::open_memory()`（`server.rs:747–748`）⇒ 重启丢全部贸易数据；文件库 `open(path)` + `migrate` 已存在（`nt_trade_store.rs:296–303`）。
3. **P0-3 无限流**：限流只 `/api/`（`server.rs:291`），默认 300/min。

**P1**：业务链 E2E 缺失（PG e2e 只测 DDL，`#![cfg(feature="postgres")]` 无 DSN 即 skip；`api.rs` 仅 8 个 test）；无 `/health`；`cors_headers` 定义未挂载（死代码）；`/v1/chat/completions`、`/v1/models`、`/ws` 同样不在 token 范围；OpenAPI 门只验字符串（`server.rs:850+`）。

**修法顺序（S0→S1）**：先证明失败（AUTH-01 无 token 访问 `/v1/trade/dashboard` 期望 401 / 现状预计 200；DUR-01 重启持久化；SEC-05 429；OBS-04 `/healthz`），再改 `server.rs` + `api.rs` 内嵌 HTML；控制台加 token 输入（sessionStorage）；`auth`/`rate_limit` 匹配集合扩到 `/v1/trade/`；`NEOTRIX_TRADE_DB` 默认 `~/.neotrix/trade.db` 且 fail-closed；反代 allowlist 只放 `/trade`、`/v1/trade/*`、`/api/*`。

**边界**：本轮只做规划与取证，未改 `server.rs`；D3/D8 干净沙箱测试仍在构建锁队列（§24.4 待回填）；P0 修复需单独构建窗口 + 变异探针。TODO 已新增 `trade-web-launch-blockers`（high）。
