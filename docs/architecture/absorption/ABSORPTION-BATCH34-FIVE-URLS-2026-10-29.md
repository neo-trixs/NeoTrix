任务: R32-V1
任务: R33-G1
任务: R32-C3

## 证据/引文

**来源**（URL-only，B10.1；许可逐仓 raw LICENSE 核实 2026-10-29）：
- https://github.com/MiniMax-AI/mcode-stack （MIT，★250）— MiniMax Code 团队真用工作流/技能
  - https://github.com/MiniMax-AI/mcode-stack/blob/main/stacks/ronny/skills/tool-budget-audit/SKILL.md:8 — 工具上下文三成本（definitions/intermediate results/wrong picks）+ 度量先行
  - https://github.com/MiniMax-AI/mcode-stack/blob/main/stacks/ronny/skills/subagent-split-check/SKILL.md:8 — 「subagent 是 context 管理工具，不是分地盘」+ 判据（measured degradation / parallel disposable / tool conflict）+ 决胜问句「要原始中间产物还是只要结论」
- https://github.com/alibaba/open-code-review （Apache-2.0，★48854）— Go CLI 代码审查
  - https://github.com/alibaba/open-code-review/blob/main/AGENTS.md:6 — AI 贡献披露律 + 「AI 生成→修→修→修」循环即未审证据 + 禁 Assisted-by trailer
  - 本仓 r32-c3 已熔炼其「确定性规则流水线 + agent 工具 + 行级评论」骨架（见 ABSORPTION 历史档；本批补其 AGENTS 纪律）
- https://github.com/Zwony/RedAgent （Apache-2.0，★9）— LLM 红队 DAG 平台
  - https://github.com/Zwony/RedAgent/blob/main/README.md — 有状态 DAG（LangGraph）+ Orchestrator/Prompt-Injection/Tool-Abuse/Data-Exfiltration 四专才 agent + LLM01/06/07/08 映射 + CI/CD SDK 嵌入
- https://github.com/Motionsites-AI/claude-skill （skill 部分 MIT，examples/media © 除外——我方未吸收那两类）
  - https://github.com/Motionsites-AI/claude-skill/blob/main/plugins/motionsites-web-builder/skills/motionsites-web-builder/SKILL.md:8 — 「AI 网页平庸三因：vague plan / no real media / nobody looking」+ 截图-修正循环 + 精确值纪律（hex/px/clamp/duration/easing/z-index 全真值）
- https://github.com/peteromallet/desloppify （OSNL：内部使用自由；本仓为内部使用 ✅，不复制其文本资产）
  - https://github.com/peteromallet/desloppify/blob/main/dev/DEVELOPMENT_PHILOSOPHY.md:16 — 诚实分数四律：resolution 需 attestation / wontfix 仍计入 strict 分 / 主观分与目标值过近即 flagged/reset / 主观占 75% 权重（真质量所在）
  - 同文件:5 — agent-first（CLI 输出/评分模型/状态格式为 agent 消费优化）
  - 同文件:20 — 兼容律：数据 shim 允许在输入边界，行为 shim 默认禁止（须 owner+移除日期）

**我方落点**（B10.2，全部判据/skill 层，零 crate 变更）：
- plugins/skills/design/design-audit/SKILL.md — Rank 步注入「AI 网页平庸三因」审查位（claude-skill）+ 截图-修正循环与 r32-v1 视觉 oracle 互补
- plugins/skills/external-absorption/SKILL.md — 注入 desloppify 诚实分数四律为「吸收自评」判据（attestation 要求已有 stamp 门对应）
- docs/sessions/2026-10/handoff-r33-a1-b1-2026-10-28.md — mcode-stack 三判据（tool-budget/subagent-split/AGENTS 纪律）注入后续会话工作律

**判据映射（增量而非重复，R-P42）**：
- RedAgent 四 agent ↔ 仓内既有：Prompt-Injection/Tool-Abuse/Data-Exfiltration 类目已由 security-audit/AI-AND-LLM.md:20-62 覆盖（indirect injection/excessive agency/exfil 各节）；**增量**=其「DAG 有状态编排 + 矩阵测试」形态，记入 shield 域 TODO（不做平行实现）
- desloppify 诚实分数 ↔ 仓内「报 PASS 危险」律同源，attestation ↔ nt_handoff_attest stamp 门——确认既有机制已对齐，不重建
