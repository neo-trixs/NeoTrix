# ABSORPTION-PI-AGENT-DESKTOP-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（731★/85 fork，
> 根目录 MIT）。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| fork 归属 | `fork-ownership.json`＋边界规则：上游同步先求交（空→自动发版；高/中风险→PR 不发版；冲突停；无冲突但语义错由边界文件兜底） |
| 发版原子 | 完整签名构建（禁局部替换）；manifest job 依赖全矩阵；失败建 issue（不静默堆积） |
| 更新 | 周检＋完整构建＋EdDSA/公证双门 |
| 网络 | loopback 默认；超 loopback 必须密码＋告警 |
| 任务 | 调度默认只读＋单次追赶＋成败通知 |
| 会话 | 任消息分支/分叉；worktree 侧栏 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| fork-ownership 归属清单＋同步交集门 | 文件归属约定（2026-10-12：开工声明＋近 10 分钟禁碰） | 强确认＋**intake**：机器可读归属 manifest＋gate 告警（消费者 `nt_worktree_gate.sh` 活着；需先出 DESIGN，跨窗协议不动代码先行） |
| 发版原子＋失败建 issue | `--only` 提交＋`git log -S` 自查＋收工义务 | 强确认 · 零动作 |
| 周检＋完整构建＋双门 | update 检查＋clean+build 双遍 | 确认 · 方法论 |
| loopback 默认＋超界告警 | 本地服务 loopback（llama/serve） | 确认 · 零动作 |
| 调度默认只读 | fail-open＋contract budget | 确认 · 零动作 |
| 任消息分支 | worktree＋checkpoint/resume | 确认 · 零动作 |

## §2 接线

无（5 确认＋1 intake；intake＝归属 manifest，需 DESIGN 先行）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
