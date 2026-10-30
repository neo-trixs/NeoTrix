# ABSORPTION-BEEFTV-2026-10-15

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：webfetch 零克隆（README + AGENTS.md 原文；未读源码，机制断言限于文档面）。
> 许可：MIT（repo About + README 徽标双源一致）⇒ 可取设计；本批零逐字取码。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| stars | 1.2k（forks 251，issues 10，PR 6，commits 293） |
| 形态 | AI 原生视频工作台：无限画布节点工作流＋Agent 主导创作链＋provider 无关渠道＋本地优先＋plugin-packages |
| 技术栈 | React 19＋Go(Gin/GORM/SQLite)＋Wails；Go 管运行时、React 管轮次（以 `agent-host` 钉选 pi SDK 为准） |

## §1 熔炼映射（Pattern | NeoTrix 节点 | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| 证据纪律：结论回溯代码/配置/测试/日志/文档，不用印象替代现状（AGENTS §头） | NTS-A08＋R-GRAN | 强确认 · 零动作（已是正典） |
| 单向依赖律＋新合同禁反向 import（AGENTS §3） | NTS-A04＋facade 唯一通道 | 强确认 · 零动作 |
| 新增 helper 门槛：消除真实重复或隔离明确协议，不只透传（AGENTS §2） | ponytail Ladder＋"已建+已测+未接线"纪律 | 强化方向 · 未接线（评审人头脑纪律，无活落点） |
| 纯函数分离＋model 层不调外部服务（AGENTS §3） | NTS-B08 管道独立 | 强确认 · 零动作 |
| 密钥卫生＋默认拒绝私网上游＋SSRF 精确放行（AGENTS §4/5） | NTS-C09＋NTS-E02 | 强确认 · 零动作 |
| 验证诚实：不能验证说替代依据，不把静态阅读写成运行验证；健康检查≠业务验证；三连败停手记现象（AGENTS §8） | R-SCAN＋verification-before-completion＋L8 | 强确认 · 零动作 |
| 机器可读 reason（不解析 msg）＋失败双通道表达（AGENTS §4/5） | NTS-C02 结构化错误 | 强确认 · 零动作 |
| Durable 唯一执行运行时＋旧入口不恢复（AGENTS §8） | DIR-REMEDY 第二棵树回流（B 方案） | 强确认 · 零动作（双方独立得出同一结论） |
| Agent 主导链路 生成→组织→加工→迭代＋异步任务＋过程复用（README） | nt_runbook＋NtTaskQueue＋checkpoint/resume＋session_map | 强化方向 · 未接线（方向一致，机制已备齐） |
| provider 无关＋密钥清出 URL（AGENTS §4） | nt_io_provider 网关＋redact | 强确认 · 零动作 |
| 三层 token（Primitive→Semantic→Component）＋唯一源修改（AGENTS §6） | design-language 双层 token | 差异项 · intake（Component 第三层是否需要，待设计语言主裁决） |
| 提交格式＋交叉 review＋AI 默认不合并 PR（AGENTS §9） | `--only` 提交纪律＋E12 证据交接 | 强确认 · 零动作 |
| 素材删除引用检查（有引用保留并返来源） | 孤儿/死代码门 | ledger-intake（待引用计数面） |
| **无兼容层政策**（不为旧字段/API/数据加兼容，AGENTS §1） | G3 兼容层（`pub use plugins::` 全保留） | ⛔ **刻意分歧**：对方快迭代产品 vs 我方零 API 破坏承诺；双方各有依据，不判对错，只记录分歧点 |

## §2 接线

无（本批 13 确认＋1 分歧＋2 intake，无 Tier1 活落点；强行接线即制造零读点）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
