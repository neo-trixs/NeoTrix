# 提案（PROPOSED，未裁决）：agent 身份文件语义

> 状态：输入材料，非 ADR。待 neobot 身份域主裁决 GO/NO-GO。
> 输入：fastclaw SOUL/IDENTITY/MEMORY.md 三件套；本仓 `nt_identity_set`（缺件校验已接线）。

## 建议稿（三件套语义）

| 文件 | 建议语义 | 强制性 |
|---|---|---|
| `SOUL.md` | agent 人格/使命（一句话 + 三原则上限） | 必需（缺 ⇒ 身份不明，拒生产） |
| `IDENTITY.md` | 可验证身份（名称/版本/归属 + 公钥指纹位，格式待定） | 必需 |
| `MEMORY.md` | 跨会话记忆指针（索引，非正文；正文在记忆库） | 可选（缺 ⇒ 新生儿态，不拒） |

## 与现有件的关系

- `AgentHome` 的 `AGENTS.md` 必需校验保持不变（不替、不并——同名≠同物，T1-3 教训）。
- `nt_identity_set` 的缺件表即执行件（校验逻辑已绿，语义由本提案赋予）。

## 请决事项

- [ ] 三件套语义是否如此？
- [ ] `IDENTITY.md` 指纹格式谁定？
- [ ] 驳回则 `nt_identity_set` 保持"纯集合校验"（无语义不断言）。
