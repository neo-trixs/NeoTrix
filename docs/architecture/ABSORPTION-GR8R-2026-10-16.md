# ABSORPTION-GR8R — gr8r-studio 熔炼（2026-10-16）

> 入参：裸 URL `https://github.com/gr8rstudio/gr8r-studio/`（URL-only 熔炼模式）。
> 取源：零克隆（页面 HTML + raw 主路径），未 `git clone`。

## 1. 信号初筛（只记录，不否决）

| 字段 | 值（2026-10-16 实测） |
|---|---|
| stars / forks / watchers | 757 / 173 / 5（仓库页实时数；第三方曾报 613~697，取页面值为准） |
| 创建 / 提交 | 2026-10-07，3 commits，单作者 |
| 语言 / 分支 | JavaScript，`main` |
| issues | 3 open |
| 部署 | Vercel（`vercel.json` + Vite `dist/`），demo 站在线 |
| 后端/数据库 | 无（纯前端 SPA，FAQ 实证） |

## 2. 许可裁决（raw 主路径，B10.4）

- `raw/.../main/LICENSE` → **404**；`package.json` 无 `license` 字段且 `"private": true`
  （raw 全文已验）。
- ⇒ **无 LICENSE ⇒ 只取设计，不取逐字代码**（默认版权所有；第三方复核结论一致，
  仅作旁证，不替代本次实测）。

## 3. 熔炼矩阵（Source | Pattern | NeoTrix 映射 | 判定）

取源 grounding（均为 raw 实测原文）：

| 源机制（文件） | NeoTrix 映射 | 判定 |
|---|---|---|
| 五分发表 `A/IN/KEY/DBL/BLUR` + `data-a` 委托（`src/actions/actions.js`） | `DispatchSpine` + SIM-63 路由表（按交互种类分派） | 强化（设计对位；本仓已有，缺口登记：路由表尚无交互种类维，记 SIM-63 tripwire） |
| `applyPatch` 逐键变更 + 逐键 `logAct`（同上） | `InteractionRecord` / evidence ledger（整条记录级审计） | 强化方向（字段级 diff 为缺口，记路线图；不改现有签名） |
| `snapshot()/restore()` + Undo toast（同上） | review 队列 / handoff 永不自动重跑 | 设计对位（破坏性操作已有快照语义处：`delete_instance` 终态守卫） |
| 视图注册 `viewOf(key)` + mode/filter/sort/group + saved views（同上） | SIM-63 看板/管道路由 + `TradeDashboardEngine`（只有聚合，无视图态） | 设计参考（视图态是前端域，还缺 DSH 壳，不起 Rust 模块） |
| `colDoneAll`/`colArchive` 列级批量 + `bulkSet`（同上） | `TradePipelineEngine::bulk_advance`（本轮新建） | **新增接线**（见 §4） |
| Lambda `batch_update_documents` per-item best-effort + 200 上限（Apache-2.0，Round 5 已验） | 同上之 `Ok((ok, failed))` 双桶 + 超限整批拒 | 强化（同源语义，跨仓一致） |
| 设计 token 全套 + 深色重定义非反转 + 密度模式（`src/styles/tokens.css`） | DSH 前端主题 / `neobot-check-contrast` 门 | 设计参考（前端域；token 名不照抄） |
| CI 三件套 lint + format:check + build（`.github/workflows/ci.yml`） | pre-commit 双门 + CI 八门 | 设计对位（本仓更严，无缺口） |
| `makeKey` 项目键 + 序列号（`actions.js`） | 全仓 UUID id | 设计参考（可读键需迁移全 id 体系，Tier 5，记路线图） |
| 离线旗 `S.ui.offline`（同上） | 网关无离线模式 | 设计参考（壳阶段事） |

## 4. 本轮落地（R-P79 同会话接线）

`nt_trade_pipeline.rs` += `TradePipelineEngine::bulk_advance`（+3 单测）：
逐单调既有 `advance_stage`（审计链自动延续），单失败不 rollback，
超 200 整批 `Err`，空批 `Ok(([], []))`。零既有签名改动。

## 5. 验证（实跑）

- `cargo test -p neotrix --lib nt_trade_pipeline` = **9 passed / 0 failed**
  （6 既有 + 3 新：全过/部分失败/超限+空批）。
- `rustfmt --check`：本轮行零 diff（2 处长行已按建议换行；余量历史不动）。
- `nt_lock_audit.py` 同树此前 0 可疑；本方法无锁无共享可变（`&mut self` 独占），
  逐行已读，判无死锁面（R-SCAN：先读现场再下结论，现场即上）。

## 6. 明确不做的事

- 不抄任何 JS 实现（无 LICENSE 硬约束）；token/键名/文案一律不移植。
- 不给 Deal 加 `archived` 字段（`colArchive` 对位需 schema 变更，Tier 3，另立项）。
- 不碰视图态/离线模式（前端域，等 DSH 壳阶段）。
