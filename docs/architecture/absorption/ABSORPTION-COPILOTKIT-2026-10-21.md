# 吸收记录：CopilotKit 系三仓（OpenBot / OpenDots / OpenMuse）对标

> 日期：2026-10-21　窗口：neobot 真窗窗（续）
> 依据：`docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（URL-only 入参 / 熔炼化为已有 / 记录真伪是唯一硬停）

## 0. 来源与许可（核法：raw.githubusercontent.com 主路径，⛔ 不用 API）

| 仓 | 许可 | 核验路径 | 结论 |
|---|---|---|---|
| CopilotKit/OpenBot | **MIT**（© 2026 CopilotKit） | `raw.githubusercontent.com/CopilotKit/OpenBot/main/LICENSE` | 可吸收 |
| CopilotKit/OpenDots | **MIT**（© Atai Barkai） | `raw.githubusercontent.com/CopilotKit/OpenDots/main/LICENSE` | 可吸收 |
| CopilotKit/openmuse | **MIT**（© 2026 OpenMuse contributors） | `raw.githubusercontent.com/CopilotKit/openmuse/main/LICENSE` | 可吸收 |

三仓自述均为 **alpha / template**（"A template, not a product"）⇒ **不是**成品对标物。

**证据等级声明（诚实边界）**：本记录对三仓的描述取自它们各自的 `README.md`（写得相当细，含架构表与限制清单），
**未逐文件读它们的源码**；对 neobot 侧的每一条判断都是**读我方代码实测**（带文件:行）。
⇒ 结论分两类：**我方实测**（可当判据）与**对方自述**（引用时标出处，不当事实）。

## 1. 三仓各自是什么（一句话）

- **OpenBot**：自托管的**企业级 agent 平台**。每个 agent 有**自己的一台容器**（独立 Chromium 登录态 + 工作区卷），
  所有动作过**同一个网关**：解析目标 → 判策略（CEL，fail-closed）→ **先写审计行** → 才执行。
- **OpenDots**：在 OpenBot 的 computer 服务之上的**工作区**：Spaces（文档家园）+ Dots（专职 agent）+ 聊天内
  「先审后存」的审核卡 + Slack + **语音通话（WebRTC + 委派计算）**。
- **OpenMuse**：**个人 agent**（React Native iOS/Android + web）：持久浏览器 + 可选 Linux 容器、
  **任务计划/进度/暂停恢复/审批/回执**、目标追踪、文档工作流、Gmail/Calendar 适配器。

## 2. 本轮**吸收进生产**的一件事（不是只写报告）

**governed MCP：逐工具授权 + 关停真生效**（提交 `9590a6713`）。

- 缺口（**我方实测**）：`nt_agent.rs` 的 MCP 分支在 `is_disabled` 判定**之前**就 return
  ⇒ 被管理员关停的 MCP 工具**仍能被调用**（面板显示「已停用」，模型照样调）。
- 熔炼形态：
  - `nt_mcp_bridge::tool_disabled`：逐工具键 `mcp__<server>__<tool>` 与整台键 `mcp__<server>` **两级都生效**；
  - 调用路先过该门，拒绝姿态说「**在禁用名单里**」而非「不存在」（两者的修复动作不同）；
  - `nt_http_engine`：被关停的 MCP 工具**不进模型面**（`with_disabled_mcp_tools`）⇒ 模型不必反复试一个注定被拒的工具；
  - 桌面 MCP 面板：**逐工具开关** + 新命令 `mcp_set_tool_disabled`（顺带让「整台 server 停用」**从此真生效**）。
- **判据（进程级，`nt_neobot_mcp_e2e.py` 新增两格）**：
  - E5a 关停后请求体 `tools[]` 里没有该工具（**PASS**）
  - E5b 关停后真 MCP server 的 `tools/call` 次数**没涨**（**PASS**）
  - 单测：逐工具键 / 整台键两态的拒绝；模型面剔除的**纯函数**判定
    （⛔ 进程级工具面缓存是 `static`，并行测试写它会互相污染 ⇒ 单测不写缓存，进程级证明交给 e2e 门）。

## 3. 对标差距（neobot 缺什么；按「本机自用」口径排序）

> 口径：**本机自用**（用户已明确不做官方发布/公证/更新）⇒ 多租户/SSO 这类**企业级**项**不追**。

### 3.1 已经在的（⇒ 不重复造，本轮逐条核过代码）

| 能力 | 三仓做法 | neobot 现状（我方实测） |
|---|---|---|
| 定时任务闸门 | OpenBot：15 分钟下限 / 20 条上限 / 连续 10 次失败自停 | **已有**：`MIN_INTERVAL_SECS=900`、`MAX_ENABLED_ROUTINES=20`、连续失败降级（`nt_routine.rs`） |
| 密钥不落库 | OpenBot：加密凭据库、只写 API、审计脱敏 | **已有**：环境变量优先 → macOS 钥匙串；DB 只存变量名；审计 `redact_detail` |
| 组件化结果 | OpenBot：受治理的 React 组件（沙箱 + 发布 + 逐 agent 授权） | **已有**：OpenUI 渲染面（`11-script-genui.html`） |
| 可读审计 | OpenBot：`/admin/audit` 列放行/拒绝/失败，每条拒绝带规则 | **已有**：审计行 + 审批 ledger（`allow_once`）+ UI 事件表 |
| MCP 真调用 | OpenBot/OpenDots：受治理的 MCP 目录 | **已有**：真 JSON-RPC `tools/call`（`nt_mcp_bridge`）+ e2e 门 |

### 3.2 真差距（本机自用口径下的「正式使用」缺口）

| # | 差距 | 三仓做法 | neobot 现状 | 判据（可机证） |
|---|---|---|---|---|
| **G1** | **执行隔离**（最大缺口） | 每个 agent 一台容器：独立 Chromium 登录态 + 工作区卷 + loopback + 每容器 token（可选 gVisor） | 工具在**进程内**跑，靠策略判级，**无 OS 级隔离** | 装一个会乱删文件的工具 ⇒ 宿主机受影响 ⇒ 隔离层必须挡住（当前**挡不住**） |
| **G2** | **声明式策略 + 默认拒绝** | CEL 规则；deny 先于 allow；**缺策略 ⇒ 一律不许**；坏规则 ⇒ 拒绝而非放行 | 有策略判级（bash 默认 Ask、headless 的 Ask 按拒），但**无声明式规则面**、无「缺策略即禁」 | 写一条坏规则 ⇒ 动作**被拒**（当前：坏规则=没有规则=落到默认档） |
| **G3** | **人在环的接管** | OpenBot：人接管浏览器（`computer.control_taken/released` 留痕），人驾驶时 bot 动作**被拒而非排队**；OpenMuse：takeover console | 有**审批**（allow_once）但**无接管**；且审批面**两套并存**（ledger findings vs `review_queue`） | 人接管中 ⇒ bot 动作被拒；审批面只剩一套（TODO `neobot-approval-two-surfaces`） |
| **G4** | **后台工作的租约与恢复** | OpenMuse：SQL 租约 + 中断标记 + 「review 后重试」；OpenBot：worker 跑定时任务 | 有 routine 守护与健康降级，**无租约式可恢复** | worker 崩溃后重跑 ⇒ 同一任务**不重复执行**（当前无此保证） |
| **G5** | **形态与入口** | OpenMuse：iOS/Android/web + 语音通话；OpenDots：Slack/Teams + 呼叫 | 只有**本机桌面 + CLI**；无移动端、无语音、无渠道（`nt_channel` 有骨架但未成产品面） | 目标形态确定后再列（本机自用 ⇒ 移动/语音**可不做**） |
| **G6** | **协议互通** | 三仓统一 **AG-UI**：任何 AG-UI agent 都能当 bot 接进来 | 自有 IPC/CLI ⇒ **接不了现成 agent 生态** | 接一个外部 AG-UI agent ⇒ 能在桌面里驱动（当前不能） |

### 3.3 明确**不追**的（避免把企业级需求背回本机自用）

多租户与组织 SSO（SAML/OIDC/用户管理）、Helm/K8s 多副本、托管 CopilotKit Intelligence（可自托管但要许可）、
Composio 应用市场、gVisor 规模化 ⇒ 这些是**平台化**诉求，与「本机自用」冲突 ⇒ 记为「有意不做」，不是缺陷。

## 4. 结论

- **对标结论**：neobot 在**治理面**（审计、审批、密钥、定时闸门、组件化、MCP 真调用）已与三仓同一量级，
  本轮又补上了**逐工具授权 + 关停真生效**（三仓的 governed MCP 核心）。
- **离「正式使用」的主线差距**是 **G1 执行隔离** 与 **G2 声明式策略/默认拒绝**；
  次线是 **G3 接管 + 审批面合并**、**G4 后台租约恢复**；
  **G5/G6 属形态与生态**，本机自用可不做（⇒ 明确写「有意不做」，免得下一窗当成缺陷去追）。
- 本轮吸收已**接到生产**（不是报告）：`9590a6713`（逐工具授权 + 关停真生效 + 面板开关 + e2e 两格）。
