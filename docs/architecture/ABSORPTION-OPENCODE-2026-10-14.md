# 吸收账：anomalyco/opencode（OpenCode 上游，2026-10-14）

> 入参：`https://github.com/anomalyco/opencode`（裸 URL，不 clone）。
> 方法：URL-only 熔炼模式 + opencode skill（V2 文档为真源：agents/permissions/cli/api 四页）。
> 许可：MIT（repo 页明示）。只取机制，逐字代码不抄。

## §0 信号

213k★ / 28.6k fork / MIT / dev 分支 / TS+Bun monorepo（packages/services/sdks/specs/v2）。
定位：开源 AI 编程 agent（TUI + headless/CI + ACP 嵌入 + client-server 架构）。

## §1 取源

- skill：opencode（OpenCode V2 概念索引；cli/config/mcp/plugins/service/api/client/sdk 页按需取）。
- 子代理只读接地 ×2（artifact /tmp/opencode-agents-grounding.md 35 行、
  /tmp/opencode-service-grounding.md 29 行）+ 主 agent 开码复核全部"现状"引用。

## §2 熔炼（agents 轨）

| 对方机制 | 我方现场 | 判定 |
|---|---|---|
| plan 只读在 permission 级（`~/.opencode/plan` 写例外） | Plan 写/执行全拒（nt-neocode-rules/permission.rs `can_act`）——比对方严 | 📋 Tier-2 票：plan/ 输出例外口（跨 neobot gate + neocode can_act 两层，需设计写位；本轮只记） |
| ask-bash 默认问 + 窄 allowlist | bash 默认 Allow + 整词黑名单（nt_policy） | 📋 行为翻转，需用户拍板（默认问改 headless 语义；且 Ask 变体须先存在——与 G3 design-only 串联依赖） |
| ask 三态 once/always/reject + 非交互自定处理 | `Approval::{Ask,Never}` 二值无存储 | 📋 同上（Ask 先存在；headless 下 ask→deny 是其消费者形态） |
| @general 禁 questions + 禁再 launch | Actor 无嵌套概念 | 📋 design-only（子会话宿主未定；depth 计数器等宿主落地再加） |
| @explore 只读画像（一键） | 只读工具各自放行，无画像 | 📋 design-only（拼画像易；等 explore 入口需求） |
| child 权限独立 + parent allowlist | run 委派无子 session | 📋 design-only（先抄独立+allowlist 两条；fresh-context 待宿主） |
| 三态 allow/ask/deny + tool.use 硬 deny 只收紧 | 二值 + extra_deny（deny tool:/cmd:/path:/actor:） | 📋 同 ask（Ask 先存在） |
| policies broad-first + global 覆盖 repo | 同上 | 📋 同上 |

## §3 熔炼（service/CLI 轨）

| 对方机制 | 我方现场 | 判定 |
|---|---|---|
| 共享后台服 + service restart/status + api 命令 | gateway 前台阻塞；无服务管理；自家 9 路由无 CLI 可调 | 📋 架构决策先行（daemon 拥库 vs 文件即真源未定；`gateway call` 薄封装等决策后） |
| doctor 查活服 | 两边 doctor 皆不查 | 📋 同上（doctor 加什么取决于服务形态决策） |
| Config 分层（system<global<project） | U0 单源（json 主 + toml 镜像） | ✅ 互补（分层管作用域，单源管写位，不冲突；零码） |
| debug paths + 结构化日志 | 路径散落 | 📋 小改队列（等有人喊痛） |
| **路由改完运行中不生效** | 网关启动快照（`list_route_groups` 一次性） | ✅ 接线（本轮：add/remove/toggle 输出加重启提示行） |
| CORS | 零层 | 📋 等浏览器 UI 消费者（`/v1/turn` 被浏览器调才撞） |

## §4 本轮落地

- 改名（用户直令，另 commit）：neocli→neocode 全量 + 兼容。
- 路由重启提示三行（本账 §3 末行）。
- 其余 design-only/拒因上表；bash 默认问 + Ask 三态打包成一个用户决策项（见 TODO 决策简报）。

## §5 串联依赖（后人读）

bash-默认问 → 须 Ask 变体先存在（PolicyDecision 二值改三值，全 match 点爆炸）→
Ask 消费者即 headless ask→deny + G3 复活。顺序不可反（先翻默认后补 Ask = CI 悬挂）。
