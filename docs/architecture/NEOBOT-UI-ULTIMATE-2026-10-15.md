# Neobot UI 终极设计与构建任务（2026-10-15）：20 源熔炼

> 输入：本会话吸收的全部 UI/桌面/agent 源（eleven、open-claude-ui、OpenClaudeDesktop、
> Herald-OS、massCode、laya、omnigent、SquidAgent、row-bot、deepseek-harness-desktop、
> better-sidebar、douchat、dsh-desktop、OpenGhost、dshfind、dsh-market、awesome registry、
> openbot、openmuse、Maka/DSH 对照）+ 自有路线（GUI-DECISION/GUI-OWN-FRAMEWORK-ROUTE）。
> 方法：同一问题多源收敛的才收（单源孤证标孤证）；与既有决议冲突的以既有为准并写明；
> 数字只收 CODE-ENFORCED 级（有代码或实测出处；README 散文级数字一律降级）。

## 第一部分：熔炼设计决议（D-UI-01 ~ D-UI-12，终局口径）

### D-UI-01 视觉基座：金是品牌，工程学拿 CDS 的
- 色相主权归 Superbody Light Gold（`nt-design-tokens` 已落，不动摇）。
- 工程纪律取 open-claude-ui：4 级表面阶梯、hairline 发丝补偿、圆角矩阵
  （composer 20 / 气泡 18 / 面板 10 / 按钮 6-8-10）、动效时间矩阵
  （70ms 触觉 / 120ms 咬合 / 300ms 滑入）、深色视网膜字重逆补偿。
- Anti-Slop 保持（渐变只许光核三连）。

### D-UI-02 会话流：气泡 + 思考 + 图钉（全部 CODE-ENFORCED）
- user 气泡 18px 有底 vs assistant 零边框透明排版；思考折叠 Grid `0fr→1fr` +
  生成中强制展开互斥；流式防抢夺（150ms 冷却 + 40px 底部容差图钉）；
  turn ETA 条（不到终点不读 100%）；composer 可扩展高写长文。
- 输入法：CJK 双重互锁（`isComposing || keyCode 229`）为铁律，任何输入框无例外。

### D-UI-03 审批卡：三态 + 两决议 + 载荷审查（已落后端，UI 照此画）
- 生命周期 `pending_approval → running → success / error`；
  决议 `allow_once | deny`（无 always_allow —— 无白名单不配按钮）；
  决议前必须可审查 payload；`deny` 与执行失败分立展示；
  审批无处不在（会话/Home/指示器/通道同一队列，不同入口）。
- T-R4b-1 回收判据：审批等待只在“有审批 UI 的表面”有意义，headless 仍按拒继续。

### D-UI-04 权限梯度：五档为终局，后端分期跟上
- Manual / AcceptEdits / Plan / Auto / Bypass（四源收敛：Herald/OpenClaude/douchat/OpenGhost 三态为其子集）。
- 后端现状（Enforce/DryRun + human_has_control + extra_deny）是子集实现；
  全梯度 PolicyMode 扩展另立后端票，UI 先按五档画（不可选的档置灰并写原因，不撒谎）。

### D-UI-05 模型面：注册 + 努力记忆 + 成本可见
- 端点增删改（已落）+ 模型搜索 + 每模型 reasoning-effort 记忆 +
  单会话 token/模型/缓存占比 + 上下文满前自动 compact 指示。
- Key 只出名与在位（已落两门）；preset 可移植包 + 信任警告（dsh-desktop 形态）。

### D-UI-06 记忆面：可读可改可删可关，永不记密码
- 记忆单页诚实展示全部条目；条目带出处（provenance）；mempalace 检索在后；
  开关即全局失忆（关了就是关了，不搞“影子记忆”）。

### D-UI-07 任务面：拓扑 + 后台 + 租约
- 子代理拓扑实时 + 后台任务（退出码/实时输出/强制终止）+ routines 定时；
  错过执行下次启动补跑一次；目标停滞即暂停（10 连败自停已有）；
  SQL 租约恢复中断；不确定写后不重试先复核（openmuse 律）。

### D-UI-08 文件面：会话隔离 + 冲突拒覆盖 + 沙箱预览
- 按会话隔离布局持久化；磁盘被改后再保存拒绝覆盖（better-sidebar 律）；
  HTML 预览不透明源沙箱；`@文件` 引用进输入框；diff 行内字符级高亮。

### D-UI-09 设置与系统面：声明式卡片 + 安全模式 + 命令面板
- 每 tab/预览器一张卡片独立开关；preset 备份合并语义（后装的保留）；
  Safe Mode（隔离 profile + 引导恢复）；更新先问；日志脱敏导出；
  **命令面板 Cmd+K（S1  doctrine 的 UI 落点：面板里每个动作 = 一条机器调用）**；
  全键盘盲操 + Roving TabIndex；中英双语。

### D-UI-10 协作面：R4d 才做，先定协议
- lead 调度（single/parallel/sequential/none）+ `@` 点名 + 掉线 quarantine +
  share/fork/co-drive + 侧边对话可提升为顶层。只定协议不写码（R4d）。

### D-UI-11 Agent 原生（最高优先级横切）：每个像素都有机器名
- eleven 律：窗口可被 MCP/CLI 操控；Herald 律：每个热键都是一条命令；
  我方 S1：操作说不出等价调用就不许上船。三源同一句话。
- 遥测四动作（view/command/override/undo）是 L2 协议的影子——UI 动，账本必有一行。

### D-UI-12 进化闭环（自有，无对标）：UI 自己改自己，凭证据
- 遥测 → 模式（否决率/样本门）→ 提案（同口径两数+最小增益）→ 灰度对照 →
  Land/Rollback。无对照的“优化”按幻觉处理。别家都没有，这是护城河。

## 第二部分：终极构建任务（U0 ~ U8，每步独立可验）

| 阶段 | 做什么 | 入口 | 出口门 |
|---|---|---|---|
| **U0 设计冻结** | CDS 工程数落 `nt-design-tokens`（动效 70/120/300ms、图钉 150ms/40px、死区 4px、圆角矩阵；金色系不动）+ 漂移门覆盖 | 本档 | tokens 增数 + 门全绿 |
| **U1 壳与导航** | Tauri 壳：sidebar/conversation/statusline 三槽 + 命令面板（调 SurfaceOp 等价调用）+ surfaces 装配接线 | S1 已落 | 任一面板动作说出 CLI 等价（门） |
| **U2 会话流** | 气泡/思考折叠/流式图钉/ETA/composer+IME 双锁 | U1 | CJK 回车误发送零复现门 + 图钉抢夺零复现门 |
| **U3 审批卡** | 决策卡 UI（三态+两决议+载荷审查）接已落后端；审批多入口同一队列 | 决议生命周期已落 | 拒收/缺行/非法全红门 + deny≠失败展示门 |
| **U4 模型与成本** | 努力记忆 + 单会话成本 + compact 指示 + preset 包信任流 | R4c-2 已落 | Key 外泄门（已有）+ 成本数与 ledger 对账门 |
| **U5 记忆与任务** | 记忆单页 + 任务拓扑 + routines 补跑 + 租约恢复演习 | S2 遥测已落 | 停滞暂停门 + 中断恢复门 |
| **U6 设置与系统** | 声明式卡片 + Safe Mode + 诊断页 + 脱敏日志导出 + i18n | U1 | 坏插件进 Safe Mode 可恢复门 |
| **U7 进化第一圈（生产）** | 有机遥测攒够样本 → 第一个模式驱动改版走完提案灰度对照落盘/回滚 | S2-1 已落 | 回滚演习门（生产数据） |
| **U8 切流** | DSH parity 对账 → 迁移 → R5 退役（路线图原序） | U0-U7 | 零 UI 请求打到 Harness |

## 第三部分：明确不做的事（熔炼的另一半）
- Slint/GPUIX 重写（触发器未成立，见 GUI-DECISION）。
- always_allow 白名单按钮（无后端语义，D-UI-03）。
- 协作实时多端（U10 之后，协议先行 D-UI-10）。
- 自研渲染/文本塑形/IME（红线，见 OWN-FRAMEWORK-ROUTE §5）。
- 任何无对照的“AI 自动改版”（L3 红线）。
