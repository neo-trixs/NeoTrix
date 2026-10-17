# DESIGN — T5 skill 消解运行时（2026-10-17）

> 依据：`NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` T5——「同名 shadow 消解正确＋
> 手势/命令→注入；探针红。Tier2–3」。上游机制（CC skills 文档，proprietary 本体只取
> 机制形状）已由 `nt_neocode_skill` 纯表建模（enterprise＞personal＞project；替 bundled
> 不替别名；归一冲突）。
> 前置裁决（EXEC-PLAN-FUSION W3-B4）：「不先定宿主不动码」——本文即宿主裁决。

## §T5-1 侦察（未改码，2026-10-17）

1. **消解纯表零消费**：`resolve_primary`/`bundled_shadowed` 全仓仅定义＋再导出（无截断
   枚举）。`skill_loader` 只接 `normalize_skill_name`（`resolve_skill_name` 内名匹配）。
2. **手势识别零消费**：`gate::is_skill_gesture(input, cmd_table)`——`/名` 手势（非命令表
   成员＋首词 `[A-Za-z0-9_-]+`）；v1 无斜杠层（文件内契约注释写死）；v2 斜杠层 `Unknown`
   只落「未知命令」提示行。
3. **注入缝存在且已设计（关键发现）**：v2 回复通道 `NtHumanReply{demand_id:None, text,
   approved}` → drive 侧 `extra.push(NtScoredAnswer{confidence:0.95, model:"human"})`
   ——「**人的文字＝最高权重选民，直接参与重熔**」（`nt_crystal_dialogue.rs` 现场注释）。
   即：人手输入的文字是**已设计**的引擎注入通道（重熔模型可见）。CC「调用注入」在本
   架构的对应物＝把技能正文作为该通道的文本。
4. **多源同名现状**：`scan_legacy`（无索引回退路径，消费方＝`agent.rs::discover_all`）
   三分源首见即胜（workspace→personal→agents）；且工作区源用 stale 字面量 `"skills"`
   （搬迁后应为 `plugins/skills`＝`WORKSPACE_SKILLS_DIR` 收敛点，现零命中＝断链），
   旧测试 `test_scan_legacy` 断言 vacuous（`!exists ⇒ 条件真`）。索引路径单源（同名
   结构上不可能），跨源同名只存在于 legacy 合并——消解缺口即在此。

## §T5-2 裁决

- **消解宿主＝`skill_loader` 的 legacy 多源合并**（W3-B4「N2-loader 侧」）。两套类型桥：
  `ResolvedSkill + SkillScope`（扫描时按源打标）→ `SkillCandidate`（rules）→
  `resolve_primary` 取胜者。同 rank 首见（与纯表语义一致）；rank=None（Plugin）在
  legacy 三源中结构上不出现。
- **注入宿主＝v2 斜杠层的技能手势臂**（`app_key` Enter 路径，rep_tx 在手）：
  `/名 [补充]`（非命令表）→ 按名消解（注入列表）→ 读 `SKILL.md` → 组文＝
  `技能正文 (+ "\n\n" + 补充)` → `NtHumanReply{demand_id:None, approved:true}` →
  rep_tx。**不新造通道**（零新机制，R-P79 正向）。
- **`/skills` 菜单**＝`list_visible_to_user`（索引路径；`user_invocable` 面）→ 无索引
  回退 legacy 扫描（与 `agent.rs::discover_all` 同律）——消费面从零变二。

## §T5-3 实现点

| # | 文件 | 改动 |
|---|---|---|
| 1 | `neotrix-core/src/skill_loader.rs` | `scan_legacy` 重构：`scan_legacy_from(&[(SkillScope, PathBuf)])` 可注入核（源内去重不变；跨源同名 `resolve_primary`）；stale 字面量修 `WORKSPACE_SKILLS_DIR`；新 `skill_source_label(&Path) -> Option<&'static str>`（project/personal/synced）；新自由函数 `menu_skills()`（索引用户面→legacy 回退） |
| 2 | `neotrix-core/src/l1_action/nt_tui_app.rs` | `NtSlash::Skills`＋`dispatch_slash` 臂；`SLASH_COMMANDS` 表（手势判定用，锁表测试）；`NtSkillBrief{name,description,path,scope}`＋`NtTuiApp.skills`＋`with_skills`；`app_slash_at` Skills 臂＝菜单行；Enter 臂手势分派 `app_slash_skill` |
| 3 | `neotrix-core/src/bin/ntcode.rs` | 构 `Vec<NtSkillBrief>`（`menu_skills()`＋`skill_source_label`）→ `run_tui_session` 新参传入 |
| 4 | `neotrix-core/src/l1_action/nt_tui_app.rs`（测试） | 见 §T5-7 |

## §T5-4 伪码

```text
// skill_loader
scan_legacy_from(sources):
    all = []
    for (scope, dir) in sources:            # 源内首见即胜不变（scan_dir_legacy）
        all += [(scope, s) for s in scan_dir_legacy(dir)]
    cands = [SkillCandidate{scope, name: &s.name} for (scope, s) in all]
    winners = 按首见顺序对每唯名（normalize）取 resolve_primary(cands, name)
    return [all[i].1 for i in winners]      # 序＝扫描序（确定性）

// nt_tui_app（Enter 且行首 `/`，rep_tx 在手）
if is_skill_gesture(line, SLASH_COMMANDS):  # 命令表成员 ⇒ false ⇒ 落原臂
    input.clear()
    skill = 按 normalize 匹配 app.skills 中 name（首个）
    if skill is None: 实录「未找到技能…」; return true
    content = read_to_string(skill.path)?
    text = content (+ "\n\n" + args)
    rep_tx.send([NtHumanReply{demand_id:None, text, approved:true}])
    实录「已注入技能…」; return true
else: 落回 app_slash（既有命令/未知命令臂零变更）
```

## §T5-5 语义与不变量

- **`approved: true` 判据**：通道语义「None＝对整轮的总体意见」；且整轮零批准连 3 熔断
  ——注入若投驳回票会误伤熔断计数。改判条件：通道加「中性注入」变体时改走中性。
- **不互吞**：手势仅「非命令表的 `/名`」触发；命令表成员（含 `/skills`）逐字节落回既有
  臂；`//` 转义臂在上游（行首 `//`）已先分流，零影响。非手势形（如 `/名 有空格 …`
  首词含非法字符）落回「未知命令」提示——**行为零变更**。
- **不进 T2 镜像**：手势注入不经 `collected`/`messages`/`undo`（非批次呈递；回退语义
  只覆盖呈递批次，T2 §T2-3）；不落 checkpoint（瞬态）。
- **文本保真**：注入正文＝`SKILL.md` 原文＋补充（`\n\n` 分隔）；实录行经
  `fold_long_line`（T1 同律，防长技能爆屏）；**不发截断版给引擎**（引擎收原文）。
- **层界**：l1_action 不引 `skill_loader` 类型——TUI 只消费 `NtSkillBrief`（bin 侧
  转换＋`skill_source_label` 打标）。

## §T5-6 defer（如实记，含改判条件）

- `bundled_shadowed` 纯表**不接**：loader 无 alias 模型（`ResolvedSkill` 无别名域）；
  硬接＝发明字段。改判条件：清单引入 alias 域时重评。
- 索引路径**单索引边界**：`ensure_index` 取首个存在的 `index.json`（workspace 优先），
  personal 目录的索引在有 workspace 索引时不被读取——跨源遮挡在此路径不合成（记边界，
  不扩改）。改判条件：多源索引合并需求出现时另裁。
- **模型侧传出**：注入文本经 drive 重熔进入后续模型调用（0.95 权重答案）；但**不**直插
  当轮已发出的 prompt（本架构一轮一经运行不可改）。CC 的「skill 正文进当轮上下文」在
  demand 制架构下无逐字对应物——本实现为语义最近可行解。
- 手势列表**不含** Plugin 命名空间形式（`/plugin:name`）：`is_skill_gesture` 的字符集
  不含 `:`（表判定如实），随列表面扩展再裁。

## §T5-7 验收（探针与验证计划）

- 探针 ①（消解）：`scan_legacy_from` 摘 scope 取胜（改回首见即胜）⇒ shadow 测试红
  （personal 同名不再胜 project）。
- 探针 ②（注入）：摘 `rep_tx.send` ⇒ 注入测试红（通道空）。
- 测试：loader 4（shadow 胜/同 rank 首见＋归一/异名并存+序/label）；TUI 6（表锁＋
  Skills 分派、手势注入通道内容、未命中提示、菜单列出/空菜单、归一匹配、非手势落回）。
- 全量：隔离树 `--lib`（含本轮）。动手前记录基线数字。
