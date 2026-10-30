# ABSORPTION-ANTIBODY-2026-10-13 — 舰队免疫（herd immunity）

> 方式：URL-only，未克隆。来源 `github.com/Shyboy0499/antibody`（296★ MIT；
> 其核心移植自 dsh-errkb，NOTICE 双 MIT，均已核 LICENSE 文件存在）。
> 取机制不取代码（原仓 TS；本仓 Rust 纯层重写）。

## 1. 它解决的真问题（我们同有）

并行舰队里，N 个 agent 在 N 个 worktree 撞**同一堵墙**（缺 .env、Prisma 未生成、
Playwright 无浏览器、端口被占、lockfile 过期）。每个都从零诊断，各烧 800–3000
token。现有编排工具（herdr/vibe-kanban/claude-squad…）没有一个把修复从
“已爬出来的 agent”递给“正在撞的 agent”。

## 2. 吸收机制（七件，全部纯层落地 `nt_antibody`）

| # | 机制 | 原仓位置 | 本仓落点 |
|---|---|---|---|
| 1 | 错误归一 + 12 hex 指纹（端口/路径/UUID/时间戳/长 hex/大数字 → 占位符） | `src/signature.ts` | `normalize_error`/`fingerprint` |
| 2 | 强制脱敏（keys/tokens/emails/paths；入池必过） | `src/redact.ts` | `redact` |
| 3 | 展示消毒（控制/零宽/bidi/不可见 tag 剥离） | `src/review-cli.ts` | `sanitize_display` |
| 4 | 三家 CLI 共用的失败判定（无退出码/管道末段 0 ⇒ 只看错误行；只显示类命令豁免） | `src/failure-hints.ts` | `looks_like_failure` |
| 5 | 认领簿（新错误一人诊；仅认领人记 fix/wontfix；全员可读 fix） | `src/claims.ts` | `ClaimBook` |
| 6 | 通知配额（每工具调用 1 条/每轮 3 条，窗口 10 次重置；“同僚在诊”与“fix 送达”豁免） | `src/fleet.ts` | `NoticeBudget` |
| 7 | 审查门（本地自记即信；外来 allow 前 fix 与 title 皆不可见；导入不覆盖本地；导出只放有 fix 非待审） | `src/trust.ts`/`review.ts`/`exchange.ts` | `ReviewGate` |

## 3. 实测纪律照搬（原仓数字，非我方实测）

- hook 中位延迟 32–61ms（目标 <50ms）；做法：不起 git 进程、不引 crypto 用
  纯 JS 哈希、无流栈。⇒ 本仓接线时同样要求：**接线不走子进程、不读盘**。
- 修复送达 48ms（CI）/65ms（dev container）；跨 CLI 六向 ~50ms。
- 诊断成本从 transcript 量（claim→fix 间新增读写 token，扣除缓存重读）；
  无 transcript 按 800 token 估，并显式报“几条是估的”。⇒ 我方账本已有
  transcript（messages 表）⇒ **成本可真算**，这是比原仓更强的地基。

## 4. 明确不吸（及理由）

- **relay 同步**（HTTP/secret-per-machine/5000 上限/admin 删除）：形态与我方
  移动配对桥重复；首期只做文件导入导出（WIRE-4 票据留HTTP形态），不建第二套。
- **ANTIBODIES.md 为唯一存储**：我方记忆落 SQLite（已有 20 表）＋可导出
  markdown 视图；不把 md 当库。
- **watch TUI**：我方有 nt-term-viz + R4 surfaces；不抄其渲染。
- 其“hook 三秒超时即沉默”：我方可放宽（进程内调用），但**失败仍必须可观测**
  （落 events 表），不学“静默”。

## 5. 我方缺口（本次新发现，进 P0-A 系列）

- **A1**（已补一半）：turn 循环无失败分类 ⇒ bash 结果不判失败，错失免疫入口
  （`looks_like_failure` 已备，接线见 WIRE-1）。
- **A2**：跨 agent 修复递送无通道（turn 内无“注入 user 段”机制；H-A steer
  inbox 正好是同一通道 ⇒ **合并实现**，不建两套）。
- **A3**：诊断成本从未按 agent/指纹聚合（ledger 有 token，无“省了多少”口径）。
- **A4**：多机同步只有 mobile 配对方向，无“舰队记忆”方向（票据，不急）。

## 6. 门禁与回滚

- 纯层 8 单测 + 双变异（指纹不稳定源 / 信任门失守）均见红还原。
- 接线（WIRE-1..4）未做：`nt_antibody` 当前**零生产调用方**，登记为
  WRITTEN-READY（可验未接），R2 与 H-A 合并时一并接，禁止提前接一半。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
