# ABSORPTION-DEEPSEEKBOT-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（104★/7 fork/
> 136 issues/1839 commits，活跃小仓）+ LICENSE raw 全文（MIT，BotHarness 2026，
> 商用可用）+ 架构长文 `docs/architecture/botharness-architecture.md`（980 行，
> 取回 219 行截断，机制以读到为准，未读部分不判）。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 定位 | DSH 插件层的开 GrokBot 平替（TS monorepo；与 DSH 退役路线同生态、反向建仓） |
| PersonaBot | 持久身份 + Orchestrator Session + Assignment 会话；Memory/Persona 可选 capability |
| Git 记忆 | 每 Bot 一 Git 仓库 + 演化图 + 检查点恢复 + 多机同步（远端 URL 即漫游） |
| 名册 | pins 置顶 / hidden 可逆隐藏 / topOrder / sectionOrder（单成员不变量，原子提交） |
| 流 | SSE + revision；草稿预览与提交分离（不可逆操作只认已提交） |
| 用量 | 按 (bot,day,role,provider,model) 保留日汇总；缺失标未知；金额查询时估算、1.0 不落总账 |
| 模型计划 | Model Preset 模板 + Per-Bot Plan 快照（含每模型 effort 白名单 + 默认路由）； turn 入口校验 |
| 技能 | `.agents/skills` + `skills-lock.json`（锁文件） |
| 市场/便携 | Bot 市场 + zip 导入导出 + SoulSnapshot/Profile Backup（凭据永不进包） |
| 凭据 | Credentials Service + 版本/tombstone；沙箱读拒绝 + 命令文本拦截（容器方案已删，ADR-0192） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| pins 置顶 / hidden 可逆隐藏 | 会话 pin/archive（本窗已落地：置顶排序 + 主列表隐藏 + `--all` 可见） | 强确认 · 零动作 |
| 用量缺失标未知 | `measured` 旗 + “未知 N 轮”展示律 | 确认 · 零动作 |
| 日汇总保留 + 有界查询 | ledger 无 retention（741KB/211 行，未到触发线） | ledger-intake（触发＝100MB 或 10 万行；不预建） |
| 草稿与提交分离 | 流式气泡过程态 + `loadMessages` 重读为准 | 确认 · 零动作 |
| 凭据版本/tombstone + 撤销跨重启 | provider 只存 key_env 名 + 在位布尔，值永不落盘 | 确认 · 零动作 |
| skills-lock 锁文件 | skills 无版本字段 | 记账（格式变更，先记后议） |
| Model Plan effort 白名单 | providers 无 effort 字段；HTTP wire 无 effort 参数 | 延期（见 §2） |
| 市场/zip/漫游备份 | skill/plugin 本地安装已落地；远端市场属 R6/T3 | 记账（R6 链路已存在） |
| Onboarding tour | `neobot init` 仅建库；spike-ui 无导览 | 记账（小；排队） |

## §2 接线

无。本轮未满足“化为已有”的金线只有一条候选（effort），而它 ambient 缺两件：

- 我方 wire 无 `reasoning_effort` 参数位（`nt_http_engine` 零命中），registry 无字段；
- 对方 effort 机制的源码 grounding 未完成（code search 需登录、API 403，
  按“禁凭关键词猜”律停在架构文档描述层）。
- 无 wire 存 effort = 给按钮造后端（F2 票同律）⇒ 保持 deferred，
  入口：wire 参数位先行（OpenAI/Anthropic 兼容端点实测支持后再存）。

## §3 他窗注意

- 本仓 `nt_trade_routes.rs`（未入库新文件）测试挂（`/v1/trade/customers` 重径）——
  他窗 WIP，本窗未碰（见 handoff）。
- `apps/neobot-desktop` 相关 T0-3 路径已不在 —— 桌面侧在他窗重构中。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
