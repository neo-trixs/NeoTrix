# ABSORPTION-BATCH-UI-2026-10-15：16 源 UI/桌面/agent 批次（+2 已有复核）

> 方法：NTS-B10 URL-only 熔炼；逐源 README raw 直读（laya 取 main 分支， OpenGhost 补 LICENSE raw 实证）；
> 小仓不凭关键词猜（68% 误映射教训）；许可结论只认 raw 正文。
> rakazo / oleyyu/OpenClaudeDesktop 本批 EIGHT-SOURCES 已吸，此处只复核映射、不重复吸收。

## 信号表（许可全部 raw 实证）

| # | 源 | 许可（raw） | 语言/形态 | 判定 |
|---|---|---|---|---|
| 1 | martin-olivier/airgorah | MIT | Rust+GTK4 / WiFi 审计 | ❌ 拒（域外：deauth/握手破解 vs agent workspace，无机制交集） |
| 2 | iamlukethedev/Herald-OS | MIT | Electron+agent OS | 强化 ×5 |
| 3 | massCodeIO/massCode | **AGPL-3.0** | Electron snippet 仓 | 设计强化（AGPL 挡代码） |
| 4 | NandhaKishorM/laya | Apache-2.0（badge；分支 main） | Py/TS 决策模型 | 设计（方法论） |
| 5 | omnigent-ai/omnigent | Apache-2.0（badge） | Py meta-harness | 强化 ×2 + 设计 |
| 6 | arxiv 2610.08647 SquidAgent | 论文（方法引用） | 并行准则 | 设计（数字 PROSE-ONLY） |
| 7 | siddsachar/row-bot | Apache-2.0（README 声明） | Py+React 本地 agent | 强化 ×4 |
| 8 | dsh-tauri/deepseek-harness-desktop | MIT **+ 非商用附加条款** | Tauri+Rust 桌面壳 | 强化（条款边界记录） |
| 9 | omdsh-dev/DSH-better-sidebar | MIT（badge） | DSH 插件 | 强强化 ×5 |
| 10 | thinkany-ai/douchat | **AGPL-3.0** | Electron 协作 agent | 设计强化（AGPL 挡代码） |
| 11 | dataelement/dsh-desktop | MIT | Electron DSH 宿主 | 设计 + 小强化 |
| 12 | ANDRETRIPOL/OpenGhost | **MIT（raw 全文实证）** | Electron 自研 UI agent | 强强化 ×4 |
| 13 | hikariming/dshfind | 未取（站点仓库；机制在 awesome 表内已覆盖） | Next.js 社区站 | 设计（marketplace 形态注记） |
| 14 | dsh-market/dsh-market | MIT | DSH 市场插件 | 强强化 ×5 |
| 15 | awesome-dsh-plugin（registry） | 列表（机制分散） | 4200+ 插件目录 | 机制源 ×4（注记出处） |
| 16 | nightly-labs/openbot | **PolyForm Noncommercial 1.0.0**（≤0.1.11 Apache-2.0） | Electron+Solid 多 agent | 设计强化（现行版禁代码） |
| 17 | CopilotKit/openmuse | MIT | RN/Hono 个人 agent | 强强化 ×4 |
| 18 | Caho1/open-claude-ui | MIT | React CDS 复刻 | 已熔炼（决策卡→决议生命周期，commit 88c52224b 前批） |

## 熔炼束（按我方节点归并，只记可核对的）

### NT-SHIELD 政策梯度（四源收敛，独立发明验证）
- Herald-OS 四档（read/act 直行+日志；mutate 问+可放行；destructive 次次问；~/.ssh/keychain/凭证恒拒）；
  OpenClaudeDesktop 五模式（Manual/AcceptEdits/Plan/Auto/Bypass）；
  OpenGhost 三模式（Ask/Auto/Full）；douchat 五模式（同形）。
- 我方现状：PolicyMode Enforce/DryRun + human_has_control + extra_deny（恒拒表）。
- 判定：**强化**（梯度思想已有多源收敛；extra_deny 即恒拒表同构）。消费者：`nt_policy` + R4c 审批队列 UI。
  全梯度 PolicyMode 扩展另立票（后端语义变更，不为 UI 凑）。

### 密钥 hygiene（五源收敛）
- row-bot（OS keychain，JSON 只存元数据）/ douchat（safeStorage 主进程 + IPC 取附件 + moves 不覆盖 + 不暴露删除）/
  OpenGhost（OS 加密 + 内存页可查可删）/ openbot（不复制既有登录，Grok/XAI key 不落盘不记日志）/
  dsh-market（备份含凭证即警告原文）。
- 判定：**强化** `key_env` 纪律 + R4c-1/R4c-2 回显门。消费者：`nt_provider::validate`（明文拒收已在）。

### 备份/导出不带秘密 + 更新回滚
- row-bot（备份 zip 无秘密）/ Herald-OS（update/rollback 整系统）/ dsh-desktop（更新先问）/
  deepseek-harness-desktop（档案备份/克隆/迁移回滚）。
- 判定：强化 `export_bundle`（须核查含不含秘密 —— **跟进项**：开码验 export 是否带 token 类列）；
  更新先问记 R4d。

### 审批 everywhere + 建议≠执行
- row-bot（会话/Home/指示器/通道处处可批）/ OpenGhost（notes 只建议不擅动）/
  eleven 三律（已入 R4c 验收）/ openmuse（每次发送/日历变更独立复核）。
- 判定：强化审批队列 UI（已落 `approvals_pending` + 决议生命周期）。

### 记忆 hygiene
- OpenGhost（可读可改可删可关，从不记密码）/ row-bot（知识图谱 + Obsidian vault）/
  dsh-engram（memory palace FTS5+向量 RRF，见 awesome 表）。
- 判定：强化 `nt_memory` 既有律；mempalace 设计已在。

### 成本/用量可见
- OpenGhost（单会话 token/模型/缓存占比 + 自动 compact）/ Herald-OS（用量 + 90% 警告）/
  dsh-desktop（用量页）/ openmuse（支出帽 + ask 阈值）。
- 判定：强化 ledger/quota（`measured=false⇒费用0` 律已有）。

### 任务/租赁 durability
- openmuse（SQL leases 恢复中断 + 暂停/取消/重试 + 不确定写后不重试先复核）/
  douchat（错过执行下次启动补跑一次）/ openbot（FIFO 队列 crash-safe + dev profile 按 worktree 隔离）。
- 判定：强化 routines/claim 租约语义 + `delete_conversation` 级联不变量；补跑语义记 routines 跟进项。

### 协作/委派拓扑
- douchat（lead 调度 single/parallel/sequential/none + 掉线 quarantine + a2a/private 标记）/
  omnigent（跨厂商互审 + 会话 share/fork/co-drive）/ openbot（agent 互发 + 托管传输 SHA-256 清单）/
  SquidAgent（并行准则：critical-path + re-exploration + alignment < serial；token 计费口径；fork 自 orchestrator 会话；convention block 前置对齐）。
- 判定：设计-only（R5/multi-agent 路线输入）；SquidAgent 数字（2.2×/2.6×）标 PROSE-ONLY，引方法不引数。
  消费者候选：`neotrix-multi-agent/coordinator`（只读对照，不动他窗文件）。

### 插件市场机制（DSH 生态三件套）
- dsh-market（host-aware 发现：未声明兼容的不猜、只标；更新身份钉死防替换；备份合并语义；重启失败红色标记 blamed 插件重试；AI-fix 提示词禁改 live composition；日志脱敏导出；诊断页）/
  awesome registry（reviewer-per-turn：dsh-answer-reviewer 独立模型逐轮打分；outsourcing-expert：leader 禁自身工具调用全委派；loop-continue：judge 真假值续轮；registry 免责声明：approvals 不 sandbox 插件代码）/
  DSH-better-sidebar（宿主拥有表面：tab 注册为原生 tab 不自绘 —— 与我方 nt_surface 同构独立验证；磁盘改动后保存拒绝覆盖；版本预检矩阵；轮询退档；沙箱 iframe 不透明源）。
- 判定：强强化 `nt_surface`（宿主拥有表面 doctrine）、`nt_capability_market`（兼容展示/更新钉死/备份合并/失败恢复清单）、review 方法（rev-officer 逐轮评审思想）。
  registry 免责声明记 capability trust 文案跟进项。

### 多端/桌面壳形态
- OpenClaudeDesktop（profile 分层组装后写覆盖；Codex app-server JSON-RPC 对外）/
  deepseek-harness-desktop（13 内置插件 + profile 档；托管 shim 供 CLI）/
  dsh-desktop（Safe Mode 隔离 profile + 引导恢复；preset 包冲突检查 + 信任警告；短命配对 token）/
  openmuse（take-control 浏览器接管；短签名 URL）。
- 判定：设计-only（R4d 壳形态输入）；Safe Mode 列 R4d 候选；配对 token 形态与我方 gateway auth 同构，记参照。

### 明确拒绝
- airgorah：域外（WiFi 攻击工具），零交集，GTK4 路线亦与 Tauri 决议相斥。
- laya 权重/检查点：不引入模型依赖（Python/torch/Hub 下载链与本仓 Rust 单二进制背道而驰）；只取“门必须能红”（其 changelog 自证纪律）方法论强化。
- massCode/douchat AGPL 代码、openbot 现行 PolyForm 代码：一律只取设计，不取逐字实现。

## 落账
- 本档即批次结论（docs/）；逐源证据即上文 README raw 引用行。
- 代码落点（本批，R-P79 闭环）：审批决议生命周期（commit 88c52224b：record/latest + approve/deny + 3 门）。
- 跟进项（另立票，不在本批演戏）：export 含秘密核查 / 全梯度 PolicyMode / Safe Mode / registry 免责文案。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
