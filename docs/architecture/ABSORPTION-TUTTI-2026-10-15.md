# ABSORPTION-TUTTI-2026-10-15

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：webfetch 零克隆（官网营销页英文版；未读源码，机制断言限于功能面）。
> 许可：页面内容为营销文案，设计参考；开源主体另在 github.com/tutti-os/tutti（未取）。
> 本质：multi-user/multi-agent 实时协作空间（"agent 的 Google Docs"）。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| 形态 | 持久云工地＋agent 动态进出项目＋文件系统实时协作引擎＋本地/云混合＋agent 出借＋Agent Board |
| 关键机制 | 单一实时工作态；冲突自动避让/消解；敏感留本地、共享上云；room 级可撤销出借 |

## §1 熔炼映射（Pattern | NeoTrix 节点 | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| 持久共享工地＋单活态（所有人同一文件/配置/服务状态） | 共享工作树并发纪律（文件归属＋`--only`＋mtime 检查） | 强确认 · 零动作（对方把产品建在了我们的痛点上） |
| Agent Board（谁干了什么实时可见，无需追问） | handoff/session-log＋不可变审计台账（NTS-E03）＋`/v1/capabilities` 上报 | 强确认 · 零动作 |
| 出借 agent（room 级、可撤销、从出借方上下文继续） | 子代理派发＋session handoff＋`nt_capability_bridge` 委托 | 强化方向 · 未接线（出借语义需运行时，无调用点不硬接） |
| 共享文件冲突自动避让（同文件并行改的消解） | "同文件不同时双改"约定＋文件归属声明 | 强确认 · 零动作（我方用约定实现，对方用引擎实现——路径不同，目标一致） |
| 敏感留本地、共享上云 | agentplay 脱敏契约（verb-only＋path-modes）＋`nt_session_map` 可分享形态 | 强化方向 · 未接线（传输层缺失，builder 已备） |
| 设备即执行节点（本地算力＋云端共享态） | `nt_tool_runner` 本地发射＋sandbox | 强化方向 · 未接线（混合调度需编排器） |
| 免同步即时分享 | 同上（可分享导出面） | 同上 |

## §2 接线

无（6 确认＋1 intake；传输/编排运行时缺失是诚实边界，不硬接）。

## §3 代码层榨干追加（tutti-os/tutti README＋AGENTS级取证）

> 取证：`tutti-os/tutti` README 全文（3.8k★，Apache-2.0，5,362 commits）；
> 未克隆，源码级断言仅对**我方**代码（下表 file:line 均为本仓实测）。

| Pattern（对方） | 我方活代码 | 判定 |
|---|---|---|
| 任务按能力派给最合适的 agent（goals→tasks→assign） | `skill_registry.rs:135-174` 三层实体路由（skill 打分→触发→全文→DirectLlm 兜底）＋`find_best_agent_for` | 强确认 · 零动作（对方价值主张我方已实现） |
| 复用已有订阅零额外成本 | `nt_free_pool.rs`＋`ntcode.rs:425,474` 两处生产调用 | 强确认 · 零动作 |
| 跨 agent 可寻址历史（Big @） | session 日志＋skill 文档级 `[ref#N]` 约定（src 内无代码标记，`rg ref#` 零命中） | 强化方向 · 未接线（文档层已有，代码化需渲染/索引宿主） |
| Room 即边界即绿洲（共享范围＝创建上下文） | `nt_workspace` 作用域键（已接线 W-系） | 强确认 · 零动作 |
