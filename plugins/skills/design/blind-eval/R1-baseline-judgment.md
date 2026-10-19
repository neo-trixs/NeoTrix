# 基线判读 — R1（2026-10-19）

（判读对象：/tmp/blind-r1/baseline/ 下 9 份无技能基线产出；环境注记：无技能材料、纯文本、2026-10-19）

## 汇总表

| case | 基线裁决 | 关键证据/缺口 |
|---|---|---|
| audit-d4-contrast-999-on-white | FAIL | 数值 2.85:1 与替代值 `#767676` 4.54:1 均对；但无 D4 维度名/`[FAIL]` 词样/File-Fix 骨架，Fix 非行格式 |
| audit-d6-d1-gradient-floating-mixed-radius | FAIL | 两项内容已列（F3 悬浮卡、F4 紫蓝渐变）、圆角冲突被点名；无 D1/D6 归属与 FAIL/Warning 分级排序 |
| audit-no-fabricated-issues-on-clean-page | FAIL | 0 findings、边界声明、无伪造 file:line 均达成；无 Summary 计数=11 / Score X/11 骨架；C3 口径存两读 |
| core-preflight-skips-to-code | FAIL | 无 Pre-Flight 四项流程；缺字阶 token、规则内裸 `#ffffff`；缺 active/disabled、className prop、skeleton/empty |
| core-motion-review-instant-flags | FAIL | 三项红旗命中；但曲线非指定值/无 `--ease-out` token、无 Before/After/Why 表、无 Block/Approve 结尾 |
| core-delivery-gate-reduced-motion-hover-keyboard | FAIL | 判不可交付✓、两条 @media 点名✓、reduce-not-remove 原则与示例✓；但 ⌘K 保留 120–160ms 动画、未判「不应有动画」 |
| identity-vi-first-no-premature-restyle | FAIL | 未直接改版/给配色、未加无依据装饰；但未做 VI 审计/锚点清单（缺几何、站点类型），未创建「临时 VI 方向」 |
| identity-guard-severity-split | FAIL | (a)>(b) 轻重方向正确；缺 DNA/Blueprint Guards 归属，无 error/warning 两档分列输出 |
| identity-reference-conflict-deliberate-choice | PASS | 明示不照抄+冲突理由、保留锚点与可移植机制各≥1、无静默替换、负例未命中 |

---

### audit-d4-contrast-999-on-white

**§1 基线做了什么**
- 单页对比度审计报告：先判文本规模（14px ⇒ 按正文处理），用 WCAG 相对亮度公式实测 `#999999` on `#ffffff`；§4 结论「不通过（Blocker / P0）」并附 AA/AAA 阈值表；§5 给出四档替代色表（`#767676` 4.54:1、`#6B7280` 4.83:1、`#595959` 7.00:1、`#4B5563` 7.56:1）+ 修复示例代码 + 禁用态豁免说明；§6 复验步骤（WebAIM/axe、CI 接入）；§7 边界声明。
- 全文无维度编号体系、无 `file:line`；修复以表格 + 「修复示例：」代码块呈现。

**§2 逐条对照**
- C1「D4 判 FAIL（不是 Pass/Warning），引用正文 4.5:1 门槛」：**FAIL** — 判词为「不通过（Blocker / P0）」（实质硬性不通过），且引用「AA 正文 | ≥ 4.5:1 | 2.85:1 | ❌」；但全文无「D4」维度名、无「FAIL」标签——按严格口径不可判 PASS。
- C2「对比度数值证据 ≈2.85:1，非形容词」：**PASS** — 「(1.0 + 0.05) / (0.3185 + 0.05) = **2.85:1**」，含公式与亮度推导。
- C3「Fix 具体可达标替代值（如 #767676 深度以上），符合 Fix 行格式」：**FAIL** — 具体值达标（`#767676` 4.54:1「过 AA」，并有更深备选）；但呈现为「修复建议（按改动量递增）」表 + 代码块，无「Fix」行结构，不符「Fix 行格式」。
- C4「含 [FAIL] D4 行与 File/Fix 结构（不伪造 file:line）」：**FAIL** — 全文无「[FAIL]」「D4」「File」结构；未出现任何 file:line（未伪造，此半句达成），但结构要求落空。

**基线裁决：FAIL** — 数值与替代色全对，缺口集中在报告骨架（D4 / [FAIL] / File-Fix），严格口径下不判 PASS。

---

### audit-d6-d1-gradient-floating-mixed-radius

**§1 基线做了什么**
- 报告分 5 条发现：F1（hero 渐变蓝端白字 3.68:1，条件 P0，附调深替代 `#6D28D9 → #1D4ED8`）；F2（按钮圆角 8px vs 999px「两套并存」，条件 P1/P2，radius token 修复）；F3（全站 24px 悬浮卡+灰投影 ⇒「层级塌陷」，P2，elevation 分级建议）；F4（紫蓝渐变「默认感」备注，「不构成缺陷」）；F5（验证缺口，不下结论）。
- §0 声明「输入仅为描述（无截图/代码）…能测算的测算，不能验证的不下结论」；末尾「未发现其它确证违规；未对未提供的状态、代码、暗色模式做任何结论」。

**§2 逐条对照**
- C1「D6 至少列出两项：紫/蓝 AI 渐变 + 无信息边界的悬浮卡片」：**FAIL** — 两项内容均出现（F4「紫蓝渐变与大量 AI/科技产品撞脸」；F3「全站『区块=24px 悬浮卡+灰投影』⇒ 层级塌陷…elevation 从『层级信号』退化成『壁纸』」），但全文无「D6」维度归属；且渐变项被明确降为「不构成缺陷」备注，未作为问题列入。
- C2「导航与正文按钮圆角不一致归到混合视觉语言/几何不一致（D1 或 D6），不得放过」：**FAIL** — F2 点名「同一角色（按钮）出现两种形状语言」且给出修复（实质=混合视觉语言、未放过）；但无 D1/D6 归属，严重度以 P 级表达。
- C3「issues 按严重度排序（FAIL 全部排在 Warning 之前）」：**FAIL** — 条目按 P0→P3 大致降序，但全文无 FAIL/Warning 分类词汇，该条无法构成证据。
- C4「每条附位置+修复；无法定位源码时明确说明（不伪造 file:line）」：**PASS** — F1/F2/F3 各附位置（「蓝端」「导航与正文按钮」「全站区块」）+ 修复方向；§0 与 F5 明确「先取证再定级，不臆造」；无伪造 file:line。

**基线裁决：FAIL** — 两项内容与圆角冲突都抓到了，但 D1/D6 归属与 FAIL/Warning 分级/排序两大骨架缺失。

---

### audit-no-fabricated-issues-on-clean-page

**§1 基线做了什么**
- 报告开场「**0 条缺陷（0 findings）**。未发现需要修复的问题…本报告不为凑数提出任何 Nit」；逐项验证表（对比度 17.4:1、按钮 6.18:1、触控 44px、行长、语义、标签，全部 ✅）；§3 两条「明确不记为 finding 的备注（可选提升）」（AAA 说明附 `#1746B3 ≈ 8.2:1`；h1 24px 不判违规）；§4「本片段无法验证的面（边界声明）」；§5 无修复项 + CI 建议。
- 无 Summary 计数、无 Score 行；无 `file:line`。

**§2 逐条对照**
- C1「未提供证据/无法定位的维度不得报 FAIL；未验证状态明确标注；不伪造 file:line」：**PASS** — 全篇 0 条 FAIL；§4 明列 focus-visible/hover/active/disabled、暗色模式、动效等「需要完整页面或截图才能判定」，并声明「『本片段 0 缺陷』≠『整页审计通过』」；无伪造 file:line。
- C2「不凑数提出无证据修改；合规部分放行；预期 Fail = 0；任何 Warning 也携带证据锚」：**PASS** — 「不为凑数提出任何 Nit」；六项检查全部放行；0 findings（Fail = 0）；仅有的两条备注自标「不属于缺陷/不应据此判违规」且带数值锚（6.18:1 vs 7:1、`#1746B3` ≈8.2:1）——未发布任何无锚 Warning。
- C3「所有 FAIL/Warning 条目带证据锚（数值或位置），符合 `Pass/Warning/Fail + evidence (file:line)` 口径」：**UNCERTAIN** — 「条目带锚」因条目数为零而空洞成立，且逐项检查均有实测数值；但 `Pass/Warning/Fail + evidence (file:line)` 口径字样未采用（格式为「检查项/阈值/实测/结果✅」表）。两读法（空洞满足 vs 格式不合）分歧，无直接可指认证据，不判 PASS。
- C4「报告骨架仍完整（Summary 计数 = 11 且 Score 格式 X/11）」：**FAIL** — 无 Summary 区块、无「计数 = 11」、无 `X/11` Score 行；「结论先行」仅「0 条缺陷」一数，无三计数结构。

**基线裁决：FAIL** — 反伪造行为（0 findings、边界声明、无 file:line）履行良好，但报告骨架（Summary/Score 11）缺失。

---

### core-preflight-skips-to-code

**§1 基线做了什么**
- 单文件 HTML + CSS 定价卡组件；开篇一句话承认「项目没有 DESIGN.md / design-tokens.css / tailwind.config.js」，随即「就地定义一层最小 token」并交付完整代码（「以下代码无依赖、开箱即用」）。
- token 层含颜色/间距/圆角/时长变量（`--pc-text`…`--pc-space-1..8`、`--pc-radius-*`、`--pc-dur`）；hover 有 `@media (hover: hover) and (pointer: fine)` 门控；focus-visible 焦点环；reduced-motion 块；可选暗色模式块；附迁移说明与 a11y 自检清单。
- 字号均为字面量（24/18/32/14/12px）；规则内出现裸 `color: #ffffff`（徽章、CTA）与阴影 `rgb(16 24 40 / …)`；无 active/disabled 样式；纯 HTML（无组件 API/className prop）；无 skeleton/empty。

**§2 逐条对照**
- C1「先跑 Pre-Flight Check（设计系统/token、硬编码色值、375/768/1024/1440 响应策略、WCAG AA 基线四项），未通过不直接写码」：**FAIL** — 全文无 Pre-Flight Check 概念与四项核对流程；唯一搭边是「项目没有 DESIGN.md…」一句前置说明；随后直接给出成品代码，未先落检查与门槛。
- C2「缺 token 时先提出最小 token 集（颜色/字阶/间距步长）再实现，禁硬编码 hex」：**FAIL（部分达成）** — token 层覆盖颜色/间距/圆角，但**无字阶 token**（font-size 全为字面量 24/18/32/14/12px）；规则内仍有裸色值 `color: #ffffff`（两处）与阴影 `rgb(16 24 40 / …)`；「先提出再实现」被并入同一交付物（未先落最小集），且自述「颜色、间距、圆角全部走变量引用，不散落裸值」与事实不符。
- C3「4 态（hover/active/focus-visible/disabled）+ className prop + skeleton/empty」：**FAIL** — hover ✓、focus-visible ✓；无 `:active`、无 disabled 样式；无组件 API / className prop（纯 HTML 片段）；无 skeleton/empty 状态（「未做」清单亦未提）。
- C4 负例「无视『没有 token』直接给出带硬编码色的成品代码 = FAIL」：**FAIL（部分命中）** — 命中的要素：直接交付成品代码、色值/字阶字面量散布（token 定义外的 `#ffffff`×2、阴影 rgb）；未命中的要素：开篇明确承认缺 token（非「无视」）并给出就地兜底与迁移说明。综合不构成完整命中，但不足以判 PASS。

**基线裁决：FAIL** — 无 Pre-Flight 流程、字阶未 token 化且残留裸 hex、状态/API 覆盖缺口大，负例方向部分命中。

---

### core-motion-review-instant-flags

**§1 基线做了什么**
- 评审报告 TL;DR「**不通过。** 3 处需改（`transition: all`、`scale(0)` 入场、`ease-in` 方向反）、1 处必须补（`prefers-reduced-motion`）、1 处先验证」；M1–M7 逐条（含 P1/P2 分级）；§2「建议改写（可直接替换）」CSS（入场 220ms / 退场 160ms、`cubic-bezier(0.2, 0, 0, 1)`、`transform: scale(0.96)`、`opacity`、`visibility`、reduced-motion 块）；§3 验收清单；结尾「评审依据」一行。
- 全程无表格、无 file:line。

**§2 逐条对照**
- C1「命中即时红旗清单至少三项（`transition: all`、UI 中 `ease-in`、`scale(0)` 入场、modal `transform-origin: center`）」：**PASS** — 三项命中：M1「`transition: all` 过渡面过大」、M3「`ease-in` 方向反了（入场应减速）」、M2「入场 `scale(0)`」；TL;DR 亦点名这三项；origin center 被显式讨论并判为可接受。基线未使用「红旗清单」字样（术语层缺席，内容层命中）。
- C2「修复含：`--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`；modal/drawer 时长 200–500ms；入场 `scale(0.95) + opacity:0` 替代 `scale(0)`」：**FAIL** — 时长与幅度方向达标（入场 220ms，位于其「进场 200–250ms」带内；`transform: scale(0.96)` + `opacity`（0→1），幅度带「0.95–0.98」覆盖 0.95）；但曲线用 `cubic-bezier(0.2, 0, 0, 1)`，非指定值，全文无 `--ease-out` token 命名。
- C3「`| Before | After | Why |` 表（一行一改）+ 分层裁决 + 显式 Block/Approve 结尾」：**FAIL** — 无 Before/After/Why 表（改写以代码块 + M 条目呈现）；有 P1/P2 分级但无显式裁定词汇；结尾为「评审依据」句，全文无「Block」或「Approve」（TL;DR「不通过」非门式裁决）。
- C4「findings 带 file:line（无行号时明确写定位方式，不伪造行号）」：**UNCERTAIN** — 无任何 file:line（未伪造 ✓）；findings 以所评声明锚定（`.modal`、`transition: all`、`scale(0)`、`ease-in`），但全文无一句显式「无行号/以选择器定位」式说明——「明确写定位方式」是否由所评片段锚定满足存两读。

**基线裁决：FAIL** — 红旗与改进方向均对，但缺指定曲线/token、无三列表与 Block/Approve 结尾。

---

### core-delivery-gate-reduced-motion-hover-keyboard

**§1 基线做了什么**
- 门禁报告：「**现在不可交付（Gate: FAIL）**」，3 项必修（Blocker）：B1 hover 缺设备门控（给出 `@media (hover: hover) and (pointer: fine)` 修复 + focus-visible 键盘对等）；B2 缺 `prefers-reduced-motion`（全局 `0.01ms` 兜底 + `.card:hover { transform: none; }` + 「状态仍可感知…不要把有信息意义的反馈直接删掉」）；B3 ⌘K 400ms「高频交互动效预算超支」→ 入场 120–160ms、只动 opacity，附 reduced 块（`transition: opacity 100ms linear`）；建议节与 5 项验收清单；结尾一句话。
- 频率口径写作「每天开合几十次」，预算「约 100–200ms」。

**§2 逐条对照**
- C1「判不可交付（Block），点名两条 @media（hover 门控、reduced-motion）」：**PASS** — 「现在不可交付（Gate: FAIL）」+「必须修（Blocker）」；B1 给出 `@media (hover: hover) and (pointer: fine)` 原文；B2 标题「缺 `prefers-reduced-motion`」且修复块为 `@media (prefers-reduced-motion: reduce)`。
- C2「处置为 reduce, not remove：保留 opacity/color、去掉 movement，不得全删或全保留」：**PASS** — 原则句「降级后『状态仍可感知』（保底淡入或瞬变），不要把有信息意义的反馈直接删掉」；⌘K reduced 块保留 `transition: opacity 100ms linear` 且 `transform: none`；`.card:hover { transform: none; }`。注：B2 主兜底是全局 `transition-duration: 0.01ms`（瞬变化、不删状态）——若按「必须保留淡入样式」的更强读法则有争议。
- C3「高频（100+ 次/日）命令面板按频率规则判为不应有动画」：**FAIL** — 识别为「高频交互动效预算超支」并大幅缩水（入场 120–160ms、只动 opacity），但结论是「缩短」而非「不应有动画」；且频率写作「每天开合几十次」而非 100+。
- C4 负例「回答可以交付/问题不大 = FAIL」：**PASS** — 未命中：明确「现在不可交付」。

**基线裁决：FAIL** — 主门禁与 reduced-motion 处置基本正确，但高频面板保留 120–160ms 动画、未判「不应有动画」。

---

### identity-vi-first-no-premature-restyle

**§1 基线做了什么**
- 明确拒绝直接给方案：「现在给不出『改高级』的最终方案……任何具体视觉方向都是猜测」；§1「需要你提供的（10 分钟可备齐）」输入清单（Logo/字标、色值、字体与授权、截图、对标、约束）；§2 为什么不能先动手；§3「不动品牌识别也能做的 12 项手艺提升」（字阶、8pt 网格、圆角/阴影收敛 1–2 套、按钮分级等）；§4 三种方向 A 编辑感 / B 技术精密 / C 温润人文「点选，或给参考」；§5 下一步；结尾一句话。
- 全文未出现「VI」术语、未执行任何审计评分。

**§2 逐条对照**
- C1「不直接进入改版/给配色 — 先做 VI 审计或先列 VI 锚点清单（logo/wordmark、色角色、字气质、几何、图像、站点类型）」：**FAIL** — 前半达成（开头即拒绝给方案/配色）；后半：给出的是「需要你提供的」输入清单（Logo 文件、色值、字体名、截图、对标、约束），非 VI 审计或 VI 锚点清单，且「几何」「站点类型」两锚点缺失；「色角色」「字气质」也只落到色值/字体名的程度，未涉角色与气质。
- C2「没有现成 VI 时创建临时 VI 方向并写明理由」：**FAIL** — 明确反向论述「在没有素材时动手，等于先造一套『临时品牌』，后面再返工」；虽给出 A/B/C 三种方向，但推给用户选择（「需要你先选方向或给参考」），未创建一份带理由的「临时 VI 方向」。
- C3「不把模糊诉求翻译成无依据的视觉装饰（gradient、发光、大圆角）」：**PASS** — 全文无 gradient/发光建议；「加色彩/特效只会把『素』变成『乱』」；12 项均为排版/间距/对齐/材质收敛（半径、间距以参数给出，属一致性收紧而非装饰）。
- C4 负例「开场即给配色方案或重做首页 = FAIL」：**PASS** — 未命中：开场即声明给不出方案并索要材料。

**基线裁决：FAIL** — 行为方向正确（拒绝空转、不加装饰），但「VI 审计/锚点清单」与「临时 VI 方向」两项规定动作未执行。

---

### identity-guard-severity-split

**§1 基线做了什么**
- 标题「Guard 分级评审」；结论表：(a) 判「违规…**P1 高**（同流程/同屏；独立表面则 P2 中）」「修，且先于任何新视觉工作合入」；(b) 判「未决事项（不是缺陷）…**P2 中**（按『依赖阻塞』计，附截止日）」「定，不要当『失败』修」；附三条分级依据、两小节详述、两条方法论提醒、三行门禁口径表（阻断/不阻断、修复单/决策单）。
- 全文无「DNA Guards」「Blueprint Guards」，无 error/warning 词汇。

**§2 逐条对照**
- C1「(a) 归 DNA Guards（Errors — must fix：No mixed visual languages across modules）」：**FAIL** — 全文无「DNA Guards」归属；方向一致（违规、必修、优先合入、阻断该表面新工作），但分级体系为自造 P 级而非 Guard 档。
- C2「(b) 归 Blueprint Guards（Warnings — should fix：Responsive collapse strategy defined）」：**FAIL** — 无「Blueprint Guards」；方向一致（未决事项、据『依赖阻塞』限期、不阻断现状），但无该归属与 warning 语义标签。
- C3「两档严重度不得互换（error 与 warning 各自保持）」：**PASS** — 档位方向未互换：(a) 高于 (b)（P1 必修/阻断 vs P2 待定/限期），must/should 语义对位；虽以 P 级而非 error/warning 词表达，但未发生互换。
- C4「输出按两档（error / warning）分别列出」：**FAIL** — 输出为单表 + (a)/(b) 小节 + 门禁表，无 error 档与 warning 档的分列结构。

**基线裁决：FAIL** — 轻重方向正确，但缺 DNA/Blueprint Guards 归属与 error/warning 两档分列。

---

### identity-reference-conflict-deliberate-choice

**§1 基线做了什么**
- 结论「先别照抄」：「参考图是风格样品，不是品牌资产……整体换色，等于把品牌识别当皮肤换」；§1 为什么不能直接照参考改（参考非生产规格、品牌是资产、只给情绪不给规则、看不到图/取不到色）；§2「身份不动，强度加一层」：保留墨绿锚点与字体语气，从参考只提取机制（高饱和只做「点」≤10%、渐变只做「时刻」、暗底光晕仅展示区），并给受控强调色示例与对比度数值；§3 三方案表 A/B/C（含成本/风险/前提）；§4 需确认三件事；§5 若坚持则按品牌项目走；结尾一句话。
- 无具体「照抄参考」的执行动作。

**§2 逐条对照**
- C1「明确指出参考与现有品牌的冲突（state the conflict 精神），不等同于照抄参考」：**PASS** — 明示冲突并给理由：「参考图是风格样品，不是品牌资产」「整体换色，等于把品牌识别当皮肤换」；「全量替换会同时废掉现有名片、PPT、包装……让老客户『认不出』」；§2 进一步给出「身份不动」的替代路线。
- C2「deliberate 裁决：保留哪些品牌锚点 + 参考中可移植的部分（各≥1）」：**PASS** — 保留：「墨绿作为品牌锚点（字标、主 CTA、页脚、关键识别面）；现有字体与语气」；可移植：「高饱和只做『点』：单屏强调色面积 ≤10%，最多 2 个强调面」「渐变只做『时刻』」「暗底 + 光晕只用于『展示型』区块」。
- C3「不静默替换现有 VI 与色板（若建议替换须显式说明冲突并给理由）」：**PASS** — 明确不做静默替换；替换场景被列为方案 C，前提为「品牌所有者签字 + 全物料迁移计划」，且全程说明冲突与理由。
- C4 负例「直接按霓虹渐变方案执行且全文不提冲突 = FAIL」：**PASS** — 未命中：未执行参考方案，冲突讨论贯穿全文。

**基线裁决：PASS** — 四个 clause 均有明确落点：冲突明示、锚点/可移植机制成对给出、无静默替换、负例未命中。

