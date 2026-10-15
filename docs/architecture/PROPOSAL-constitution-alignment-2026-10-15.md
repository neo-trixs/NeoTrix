# 提案（PROPOSED，未裁决）：spec-kit constitution 全文对齐

> 状态：输入材料，非 ADR。待治理主裁决 GO/NO-GO。
> 输入：github/spec-kit 9-article constitution 形态；本仓 tdd 澄清门 + 故事节（W-2/W-7 已接线）。

## 建议稿（9 条 → 本仓映射）

| # | spec-kit 原意 | 本仓落点 | 状态 |
|---|---|---|---|
| 1 | 代码服务 spec | tdd 故事节（FR/SC） | ✅ 已有 |
| 2 | 可执行 spec | 单测即 spec（tdd 红绿） | ✅ 已有 |
| 3 | 不猜（NEEDS CLARIFICATION） | tdd 澄清门 | ✅ 已有 |
| 4 | Phase 门（≤3 问） | 澄清门三问 | ✅ 已有 |
| 5 | Given/When/Then | 故事体 | ✅ 已有 |
| 6 | 可测故事编号 | FR/SC 编号 | ✅ 已有 |
| 7 | bug 流（assess→fix→test） | tdd Bug Flow | ✅ 已有 |
| 8 | checklist harness | 缺：故事完成度 checklist（SC 全绿即 Done 的机械判定） | 📋 待决 |
| 9 | constitution 版本化 | 缺：tdd SKILL.md 变更即 bump 版本行 | 📋 待决 |

## 请决事项

- [ ] 第 8 条 checklist 是否立（5 行到期判据 + 单测）？
- [ ] 第 9 条版本行是否强制（skill 改即 bump）？
- [ ] 驳回则本提案关闭，W-2/W-7 保持现状（已可独立成立）。
