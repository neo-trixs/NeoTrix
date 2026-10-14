# 吸收 dg-ai-notes（buchidonggua，2026-10-14，URL-only 熔炼）

> 入参仅一条 URL，未 clone。信号初筛只记录不否决；映射逐条开码 grounding，
> 禁关键词猜（无名小仓误映射率 68% 的教训）。

## 0 信号初筛

| 字段 | 值 |
|---|---|
| stars | 3.4k（165 watcher 3 / fork 268，由页面读取） |
| license | 代码 MIT／文档 CC-BY-SA-4.0（页面声明） |
| 语言 | Python＋TypeScript（topics；源码未拉） |
| 内容 | Pi-Agent 源码解读 10 章＋实战 7 章＋dg-piagent skill（API 核对 v0.83.0） |

许可裁决：只取**设计机制**，不取逐字代码/文档（且实际未取——全程只读了 README＋SKILL.md 两份公开页）。

## 熔炼矩阵（Source｜Pattern｜NeoTrix 映射｜判定＋消费者）

| # | Pattern（机制） | NeoTrix 映射节点 | 判定 |
|---|---|---|---|
| P1 | 版本协议：默认钉基线版不装 latest＋升级前评估＋升级即更新 skill | `nt_find`（任务索引可达性）＋ NTS-F11（provider 账本，已有） | 强化（索引修复）＋路线图（provider 版本钉缺可执行工具，不建条目） |
| P2 | 双层事件：subscribe 与 pi.on 各管 6＋N 事件，错层静默失败；慢 I/O fire-and-forget；agent_settled 替代 agent_end | `l0_substrate/nt_core_event_bus.rs` | **不吸收**：单 broadcast 通道无分层，错层类静默结构上不存在；Lagged 已有 warn 计数（:400/:477）。记录而非接线 |
| P3 | 二开检查清单（默认人设／工具白名单／会话落盘三必改） | task-index 意图覆盖 | 强化：补 `session-abort`＋`context-compact`（86→88） |
| P4 | 意图总表（intent→file 查表） | `.neotrix/task-index.json`＋`nt_find.py` | 强化：修 `dirname×3` 寻址（索引不可达）＋audit 双前缀＋2 条目 |
| P5 | 源码兜底四层（examples→docs→d.ts→js，禁推断） | 方法论层（R-GRAN/R-SCAN 已有） | 不接线：已有等价纪律，不造平行机制 |
| P6 | 工具错误自纠（原因＋办法交还模型） | evolution AutoFixer（未开码核实） | 未验证：不断言缺口，留待专项 |
| P7 | CHANGELOG＋skill-maintenance 六原则 | NTS-G07 experience-tree（已有） | 不接线：同上 |

## 接线证据（R-P79，同会话生产可用）

- `nt_find --list` 复活（修前 `index not found`），`--audit` 双前缀生效。
- `session-abort`／`context-compact` 在自然查询下排名第一；`neocode compact --help` 真跑通过。
- 旧 86 条 `plugins/scripts/` 路径 84 条报缺——全系迁移债（他窗条目），本窗只报不改。
