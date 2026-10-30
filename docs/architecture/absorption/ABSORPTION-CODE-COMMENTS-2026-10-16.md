# ABSORPTION-CODE-COMMENTS-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（2★/0 fork/
> 1 commit，小技能仓）+ SKILL.md 全文 raw + LICENSE 缺席双证
> （repo 页 Resources 无许可节 + `raw/.../main/LICENSE` 404）。
> ⛔ 结论：**无 LICENSE ⇒ 只取设计，不取逐字代码**（默认版权所有）。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `smartcmd/code-comments`（TokenRouter 抽出的 agent skill） |
| 内容 | 英文注释的证据纪律：按解释职责覆盖 + 最低字数 + 布局规则 + 全文复核 |
| 核心句 | Verify and explain（对实现/调用方/测试核实每个断言；不确定处用可执行探针；禁编造动机）/ 同问同答只留一处全文（primary home）/ 字数是下限不是目标（padding 即失败） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 先核实再解释；探针证不明行为；禁编造 incidents/数字 | R-GRAN 取证粒度 / R-SCAN 现场证实 / 门记录时间戳 | 强确认 · 零动作 |
| 同一答案只留全文一处，他处只写自己那份 | 判据+指针文档律（AGENTS.md 指针守恒） | 确认 · 零动作 |
| 按职责定覆盖（definition/calling-rule/design 三档） | 无对应物（我方注释靠惯例 + RUST-STANDARDS §17 取证侧） | 观察（字数表基于英文，不可直迁；职责分档思想记账） |
| 新文件全覆盖 / 旧文件按改动域 | R-P16 重读验证（落盘） | 确认 · 零动作 |

## §2 接线

无（3 确认 + 1 观察）。英文最低字数表不可迁移（中文注释无对应度量；
硬造计数器即“为按钮发明后端”同类错误）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
