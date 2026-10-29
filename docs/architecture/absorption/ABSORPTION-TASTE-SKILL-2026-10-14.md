# 吸收台账 — `leonxlnx/taste-skill`（2026-10-14，URL-only 熔炼）

> 入参：裸 URL 一条（`https://github.com/leonxlnx/taste-skill`）。
> 零克隆：README（github 页 + raw 双源一致）· `SKILL.md`（raw 全文）·
> `tells.md`（raw 全文）· LICENSE（raw 全文）。未读：`draw/assets/lint/inspect.mjs`
> 实现、`library/` 数据、`research.md`（设计取意已够，代码栈不兼容故不深入）。

## 0. 信号初筛（只记录，不否决）

| 字段 | 值 | 来源 |
|---|---|---|
| stars / forks / watchers | 95.9k / 6.5k / 299 | github 页 About |
| license | **MIT**（正文见下） | 页徽标 + `LICENSE` raw 全文一致 |
| branch | `main`（215 commits） | github 页 |
| topics | agent-(外部 design-taste 仓的) ai-agents/anti-slop/… 技能清单tells.md` 文件头 + 本台账）。
⛔ 许可核实走 raw 主路径，未用 API（匿名 API 403 会误判）。

## 1. 熔炼成束（剔杂后单个上下文工件）

- 树：`.agents/plugins` `.claude-plugin` `.codex-plugin` `assets/` `examples/v2`
  `research/` `skills/`（14 skill：taste 主 + redesign/image-to-code/gpt/soft/
  minimalist/brutalist/stitch/output + imagegen 3 + brandkit + v1/v2-experimental）
  `tests/` `install.sh` `skill.sh` `CHANGELOG.md`。
- README 主张：Agent Skills 给 coding agent 品味（art direction + 真图 + 真机检查），
  反"平均落地页"；v2 六步（brief 盘点→论证→发牌方向→找 idea→写文案→带真图构建→
  门禁→看图修 top3（≤3 轮）→动效→报告）；Node 22+Chrome；找图需联网。
- 依赖：Node 22+、Chrome/Edge/Chromium（外部资源标识，非代码依赖）。

## 2. 化为已有（逐条 grounding，禁关键词猜）

| # | 来源机制 | NeoTrix 映射节点（file:line 实证） | 判定＋消费者 |
|---|---|---|---|
| 1 | 六步 run＋report（论证→方向→证据→评审→交付，不谎报检查） | `plugins/skills/design/ui-direction/SKILL.md:33-77` 五步（探索→结构→证据→独立评审→验证交付） | 强化。taste 增量（copy 两行算法/idea 句/live thing/动效预算）记路线图，未硬塞 |
| 2 | `draw.mjs` 20 方向发牌＋反舒适律 | 同上：方向卡/生成引擎/差异检验（`design-direction.md:3` 起） | 强化。247 站 study 作 design-only 证据引用；不移植 mjs（Node 栈） |
| 3 | `lint.mjs` 禁用模式扫描 | `tool_inspection_stack.rs:460 scan_skill_content`（消费者 `skill_scan.rs:39,71`，入库前 vetting，R-P79 已闭环） | 强化。域不同：我方安全 T01–T12 vs 对方设计品质；设计品质侧由本批 tells 登记册覆盖 |
| 4 | `inspect.mjs` 真机 meter＋三宽截图＋"Do not argue with the meter" | 本仓门文化（新门须自证失败；`check-crystal-plugins.sh` G1–G3）＋ ui-direction §3 真实视口 | 强化（方法论同构，无码改） |
| 5 | `critique.md` 14 遍＋评分封顶＋修 top3（≤3 轮） | `visual-review.md`（隔离评审＋1–3 处＋10 分制）＋ `NtInnerLoop`（max_rounds＋transcript） | 强化（双胞胎机制，无码改） |
| 6 | `tells.md` dated 波次登记册 | **本批落点** `plugins/skills/design/ui-direction/references/tells.md`（新）＋ `SKILL.md` 步骤 4 仿痕核对项（同会话接线） | 强化（ui-direction 节点补齐）。本仓此前零 dated 登记册（`tells` 全仓仅"平均答案"一提， grounded `grep`） |
| 7 | `output-skill` 全量输出、不写占位 | `verified_reply`（`nt_crystal_dialogue.rs`，只答已验证态，LongHorizon 熔炼） | 强化（已覆盖，证据补强，无码改） |
| 8 | `assets.mjs` 许可过滤＋credits 上页 | NTS-B10.4 记录真伪＋crawl 消费键 | 强化（纪律同构，无码改） |
| 9 | imagegen 3 skills（纯生图） | 全仓无生图管线生产调用点 | design-only，不接（强接造零读点，2026-10-09 教训） |
| 10 | v1/v2-experimental dials（旧版兼容） | 无 | 不取（与本仓无关） |
| 11 | `redesign/soft/minimalist/brutalist/stitch/gpt` 各专精 | ui-direction 已声明分工（SKILL.md:27-31 不碰 ui-skill/visual-taste-lab） | 不取（零重叠已被 oil-ui 吸收覆盖，无第二遍） |

## 3. 落账

- 代码：`tells.md`（新，适配改写非逐字搬）＋ `SKILL.md` 步骤 4 一行接线；
  ui-direction 自带 18 单测复跑 18/18 OK（2026-10-14，改动纯文档）。
- 记录真伪：MIT 归属双落（文件头＋本台账 §0）；`install.sh`/`skill.sh` 未取
  （安装器与本仓插件机制无关）；付费推广式内容零容忍（oil-ui `recommend_once.py`
  先例：若后续发现类似植入，同样明确不吸）。
- 误映射自查：`design-taste-frontend` 安装名未引入本仓（避免与现有 skill 发现
  机制命名碰撞）；条目按波次登记、可增补不可改写旧波（防"替代清单变下波仿痕"）。
- ⛔ 接线归属披露：`SKILL.md` 步骤 4 的仿痕核对 2 行位于**他窗未入库文件**
  （`git log --all` 零命中，非本窗创建，本窗仅加 2 行），**本窗不代交**
  （`--only` 按路径取工作树，会把他窗 104 行卷入）。待其入库自然生效；
  在此之前 tells 登记册由本台账直接消费声明（上一条）。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
