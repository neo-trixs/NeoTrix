# R3 后续三票 survey（2026-10-16）：storages / presets / skills

> 方法：双活 harness 目录只读实测（`dsh-desktop-dev` + `neobot-dev`），
> 样本拷 /tmp 读，原位零触碰，读完即删。

## storages/
- `session_projcache/docs/sessions/*.json`：派生投影缓存（`{version:7, record:{identity, rows:{title,titleInput,llmRetry,sandboxMode,goal,tokenUsage,contextPressure,...}}}`，
  由会话事件算出，版本耦合）。**裁决：不迁** —— 拷缓存等于把“算出来的”当“存下来的”迁，
  版本一变即错；要的是重算能力，不是缓存文件。
- `workspace.json`：工作区注册表（workspace id→path/title/sessionIds + pinned/archived/default）。
  pinned/archived 在 nth **无对应列**（conversations 有 muted/unread，无钉选/归档）。
  **裁决：注册表现状记缺口“会话钉选/归档”（backlog），不硬塞进 muted 语义**。

## .agent-presets/ 与 skills/
- 双活位皆**空目录**。**裁决：无物可迁，两票关闭**；将来有数据时凭格式重开（本档为 survey 基线）。

## 结论
R3 数据链状态：sessions ✅ / storages（projcache 不迁+registry 缺口记账）/
presets∅ / skills∅ / settings（端点域✅，凭证按律缺席）。
R5 退役前置仅剩：registry 钉选/归档功能（小）+ skills 包导入格式（有数据才开）。
