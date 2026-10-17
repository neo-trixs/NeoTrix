# SIM-61：技能检索 Wiki 路由 + 生命周期基准（PROPOSED，待 GO）

> SIM-ID: SIM-61。来源：SkillNet Fabric（task-Wiki 路由）+ Gym（构造/检索/组合三任务）吸收（R2/R3）。
> 状态：**IMPLEMENTED 2026-10-15**（AI 自主实施）。
> R3：`skill_gym.rs` 新文件（construct/retrieve/compose 三任务固定 fixture，
> 5 单测）；R2：`skill_retrieval.rs` 加 `route_with_reasons`（触发播种 + Composer
> 一跳扩展 + machine-checkable 理由 + 源路径，7 单测含关系双臂）；向量检索路径不动。

## 触发

- R2：我方检索 = trigger/E8 索引 + `SkillComposer` 四关系（已读验）；缺"任务 Wiki"
  （候选画像 + 关系 + 源文并列比选）一层。
- R3：我方质量门是静态评分（`SkillQualityScorer` 五维 + `passes_gate`），缺"构造/
  检索/组合"可执行基准（跑起来才算数）。

## 方案方向（Tier 3，分两步）

1. R3 先行：`skill_quality` 旁立 `skill_gym.rs`（零新依赖）：三任务各一固定 fixture
   集（构造：给 prompt 产出结构检查；检索：给任务取回命中率；组合：给双技能判关系），
   输出三分数 + 门槛，常驻 `cargo test`（纯函数，无网络）。
2. R2 后行：`skill_retrieval` 加 `route_with_reasons()`（候选 + 理由 + 源文指针），
   复用既有索引，不引入 embedding 依赖（无 I/O 纪律）。

## 非目标

- 不引入模型评测（model-based evaluation 需外部 LLM，违零 I/O 纯规则）。
- 不改现有四关系判定语义（Composer 已有单测锁定）。

## Tripwire

owner：本窗口；signal：GO 或方向否决；date：2026-10-22。
另：R7'（provider endpoint/expiry + CI 门）、R8（quarantine 默认）、R11（quiz 摩擦）、
R13（coarse-to-fine 预算）、R9（redaction 张力）记 backlog，另立 SIM（本轮不展开）。
