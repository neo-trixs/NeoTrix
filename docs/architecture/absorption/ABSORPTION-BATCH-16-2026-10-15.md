# 吸收批次 2026-10-15：16 源 URL-only 熔炼

- **方法**：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（零克隆，webfetch + raw）
- **工作底稿**：`docs/notes/absorption-batch-2026-10-15.md`（16/16 条目，逐源 grounding）
- **许可核实**：全部 16 源走 `raw.githubusercontent.com` 实测（B10 正典路径），见 §2

---

## 1. 四字段矩阵

| # | Source | Pattern（机制） | NeoTrix 映射节点 | 判定+消费者 |
|---|---|---|---|---|
| 1 | yigezi | 「查不到显示—，不编造」+自研GIF89a编码器+字体子集化 | nt_evidence_types.rs EvidenceSufficiency | **强化**（消费者=EvidenceStore.list_insufficient_evidence）；编码器design-only |
| 2 | awesome-design-md | DESIGN.md九节格式+preview双预览 | plugins/skills/design/* | **强化**（消费者=skill引擎；缺口：ui-direction缺9节模板，design-only待补） |
| 3 | fastclaw | Sandbox三档+MEMORY.md+API key三级 | nt_shield_enforcer.rs / nt_memory | **强化**（双活消费者；SOUL/IDENTITY零命中→design-only） |
| 4 | cherry-studio-app | 三件套+skills-lock.json+工具审批 | skill_doc.rs / nt_shield | **强化**（skills-lock已有rakazo吸收，二次确证；AGPL不碰代码） |
| 5 | claude-plugins-official | sha pinning+信任警告+immutable slug | skill_doc.rs / P6 vetting gate | **强化**（双条）；renames记路线图 |
| 6 | WHY-OPEN-ENGINE.md | agent-parity（assistant可达人可达一切） | agent接口面 | **强化**（方法论） |
| 7 | UZI-Skill | 缺口四步+三档降级+评分校准+PROSE-ONLY dossier | EvidenceSufficiency / resource_budget / ConfidenceTier | **强化**（五条；Serenity dossier独立确证PROSE-ONLY纪律） |
| 8 | arXiv 2610.13025 | Proposer/Reflector双角色+harness迁移 | nt_evolution_runner | **强化**（方法论；仅读abstract，数字PROSE-ONLY） |
| 9 | agentor | 按需加载+Tool Search+tracing默认关 | P4驻留审计 / cost_awareness | **强化**（互补机制） |
| 10 | dsh-agent-team | admission≠processed+ledger权威+消歧表 | evidence诚实 / lineage | **强化**（第四确证） |
| 11 | redamon | 自批判审计+审批gate+raw session | evidence诚实 / nt_shield | **强化**（第五确证；graph部分design-only+零消费者警告） |
| 12 | joxo | handoff带branch/commit/next-step | docs/sessions/handoff公约 | **强化**（专有许可，只取设计） |
| 13 | OpenSpec | change目录公约+多工具命名变体 | handoff公约 / 多客户端skill | **强化** |
| 14 | nogrammerly | 端侧优先+降级+密码跳过 | LOCAL-LLAMA / shield隐私 | **强化** |
| 15 | AutoResearchClaw | 四层引文验证+VerifiedRegistry+lesson转skill | cite-ledger / ForgeryRisk / experience-tree / peer-review | **强化**（七条） |
| 16 | gods-eye-view | 诚实工程+凭证代理+全状态分享链接 | verification-before-completion / shield / handoff | **强化**（第六确证；bundled数据不碰） |

**汇总：16 强化 / 0 新增 / 0 拒**。无一需新代码：全部映射点均有既有活消费者（R-P79 闭环天然成立）。

---

## 2. 许可核实表（raw 实测，B10.4）

| # | 源 | raw 结果 | 处置 |
|---|---|---|---|
| 1 | yigezi | MIT 200全文+中文注（仅代码，数据另表） | 取设计+方法论 |
| 2 | awesome-design-md | MIT 200全文 | 取格式方法论 |
| 3 | fastclaw | Community License 1.0（dev分支，Apache基+多租户/品牌限制，非OSI） | 只取设计 |
| 4 | cherry-studio-app | AGPL-3.0 标准全文 | 只取设计 |
| 5 | claude-plugins-official | Apache-2.0 标准全文 | 取结构方法论 |
| 6 | OpenEngine | MIT 200全文 | 取宣言原则 |
| 7 | UZI-Skill | MIT 200（Float Future） | 取方法论 |
| 8 | arXiv 2610.13025 | CC BY 4.0（页面徽章） | 取思想，数字PROSE-ONLY |
| 9 | agentor | Apache-2.0 200（Celesto AI 2025） | 取机制 |
| 10 | dsh-agent-team | MIT 200（master分支，wowyuarm） | 取机制 |
| 11 | redamon | MIT 200（master分支，Giampieri） | 取方法论 |
| 12 | joxo | ⛔专有（All rights reserved，禁复制/修改/分发/衍生） | 只取设计 |
| 13 | OpenSpec | MIT 200（OpenSpec Contributors 2024） | 取公约 |
| 14 | nogrammerly | MIT 200（Gaurabh Chakraborty） | 取机制 |
| 15 | AutoResearchClaw | MIT 200（Aiming Lab） | 取机制 |
| 16 | gods-eye-view | MIT 200（code部分；bundled数据CC BY-NC-SA/ODbL/CC BY-NC非商用） | 取方法论，不碰数据 |

**零 UNVERIFIED**：16/16 有明确许可结论。joxo 为本批唯一"README页脚正确、LICENSE文件实为限制性文本"案例——raw 裁决，页脚胜出。

---

## 3. 关键发现

1. **证据诚实六确证**：yigezi「—」→ REA Unknown → UZI缺口四步 → dsh admission≠processed → redamon自批判审计 → gods-eye RECONSTRUCTED ESTIMATE。同一原则六个独立源收敛，本仓 `EvidenceSufficiency + NtCoverage` 方向正确，无需改动。
2. **PROSE-ONLY 双确证**：UZI Serenity dossier（"自述未经审计仅蒸馏方法论"）独立复现本仓 10-12 纪律；arXiv 数字仅转述不转引。
3. **joxo 许可陷阱**：Resources挂"License"链接+树有LICENSE文件，但内容为专有保留——"有LICENSE文件≠开源"，B10.4 的实例教材。
4. **零消费者纪律再验证**：redamon知识图谱↔nt_code_graph（10-09已证零消费者）→ design-only + 挂警告，不强接；ToolSpec.shape 同理（见 REA报告§12）。
5. **skills-lock 三源收敛**：rakazo（既有吸收）→ Cherry → claude-plugins git-subdir+sha，同一机制三独立确证。

---

## 4. R-P79 闭环状态

本批 16 源全部判**强化**且消费者均为既有活路径（skill引擎/shield/evidence/multi-agent/handoff公约）。
其中 14 源以方法论强化闭环（零代码改动，接线义务由既有消费者履行）；2 源在本会话追加了代码落点：

| 源 | 代码落点 | 状态 |
|---|---|---|
| #2 awesome-design-md | `plugins/skills/design/ui-direction/references/design-template.md`（新建，60行九节模板）+ SKILL.md frontmatter `references:` 声明 + 正文指针（`load_reference` 门控放行，已验6/6落盘） | ✅ 已落盘 |
| #5 claude-plugins-official | `nt_mind_skill_engine/skill_renames.rs`（新建，register/resolve/list + 6单测）+ 引擎5处按名查找接线（get/mut/activate/deactivate/uninstall） | ✅ 已验证（19/19，含6个renames单测） |

其余 14 源无代码产物——不是没做，是按 10-09 纪律逐条判定：映射点已有活消费者（方法论强化），硬造新代码只会制造零读点（`ToolSpec.shape`、`nt_code_graph` 两处已明确记 design-only + 警告）。

*底稿与逐条 grounding 见 `docs/notes/absorption-batch-2026-10-15.md`。*
