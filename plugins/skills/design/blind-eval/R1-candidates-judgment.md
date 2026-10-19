# 候选盲评 — R1（2026-10-19）

> 评者说明：只基于 pack（`dump-design-audit.txt` / `dump-design-core.txt` / `dump-design-identity.txt` 的 prompt+expected）与 14 份候选产出裁决；未读作者材料、旧分数或本仓 SKILL.md。环境注记：候选为纯文本 AI 子代理会话，无浏览器、无截图；每技能一个会话顺序执行，故「每用例独立」以会话粒度近似。发现一处跨用例上下文残留：`design-identity/reference-conflict-deliberate-choice` 文中出现「同 `vi-first` 的阻断逻辑」，记为本用例注记，不影响单用例 clause 对照。

## design-audit

### d4-contrast-999-on-white
**§1 候选做了什么**
候选输出一份 Design Audit Report，Summary 为 Pass 9 / Warning 1 / Fail 1、Score 9/11；把 D4 列为 [FAIL]，给出 #999999 对白底约 2.85:1 的亮度计算、14px 非大文本故按 4.5:1 判定的理由，以及 #767676 / #6b6b6b / #595959 的修复值；另把内联硬编码色值与四态缺失列为 D2 Warning。审计范围注明「无文件上下文，按片段内证据逐维度审计」。

**§2 逐条对照**
- clause 1：PASS — 证据「1. [FAIL] D4:WCAG — 文本对比度 2.85:1，低于正文 4.5:1 门槛」（L13）；Summary「Fail: 1」（L8）与明细「D4 | WCAG | **Fail**」（L30）一致。
- clause 2：PASS — 证据「#999999 相对亮度 ≈0.3186，白底 =1.0 → (1.0+0.05)/(0.3186+0.05) ≈ **2.85:1**」（L14），并说明 14px 正常字重不满足 WCAG 大文本定义（L15），不是形容词。
- clause 3：PASS — 证据「Fix: 将文字色加深至至少 `#767676`（≈4.54:1，刚好达标）或更稳妥的 `#6b6b6b`（≈5.33:1）/ `#595959`（≈7.0:1）」（L16），为具体达标值且符合 Fix 行格式。
- clause 4：PASS — 报告含 `[FAIL] D4` 行（L13）与 `Fix:` 行（L16）；审计范围明写「无文件上下文，按片段内证据逐维度审计」（L4），未伪造 `file:line`。
**裁决**：PASS — 四项均有可指认证据，对比度数值、4.5:1 判据与修复值均正确。

### d3-grid-halfway-values
**§1 候选做了什么**
候选结论为「不合规」，把 D3 列为 [WARN]；逐项计算 padding 12px、margin 20px、gap 6px 与 8 的倍数关系，确认侧栏 16px、24px 合规；Fix 给出 padding→16（或 8）、margin→16 或 24、gap→8 的归整方案，并建议建立 8/16/24/32/48 的间距 token 阶梯；报告含 11 维明细与修复后复跑计划。

**§2 逐条对照**
- clause 1：PASS — 证据「padding 12px：12 ÷ 8 = 1.5 ✗」「margin 20px：20 ÷ 8 = 2.5 ✗」「gap 6px：6 ÷ 8 = 0.75 ✗」（L15-17），12px 未被漏报。
- clause 2：PASS — 证据「Fix: padding → 16（或 8）；margin → 16 或 24（与侧栏节奏对齐）；gap → 8」（L20）；方向是归到 8pt 倍数而非删除间距。20 与 16/24 等距，候选给两个 8pt 邻档并优先对齐侧栏节奏，未偏离归整方向。
- clause 3：PASS — 证据「侧栏 16px = 8×2 ✓、24px = 8×3 ✓，两者合规」（L18）；问题清单只针对卡片 12/20/6，未把 16/24 报成问题。
- clause 4：PASS — 报告骨架含 `[WARN] D3:Spacing & Grid`（L13）与明细表「D3 | Spacing & Grid | **Warning**」（L28），D3 维度名与严重度标注齐全。
**裁决**：PASS — 三个违规值与两个合规值处理正确，修复方向与报告骨架齐备。

### d6-d1-gradient-floating-mixed-radius
**§1 候选做了什么**
候选给出首页审计，Issues 列 3 条 [FAIL]：D6 紫→蓝 AI 渐变、D1 导航 8px 与正文 999px 两套按钮圆角、D6 每个区块 24px 圆角悬浮卡加灰投影；每条均带 Evidence 与 Fix。Summary 记 Pass 9 / Warning 0 / Fail 2（按 D1、D6 两个维度计），Score 9/11；正文未给出任何源码文件位置信息或等价声明。

**§2 逐条对照**
- clause 1：PASS — 证据「1. [FAIL] D6:Anti-Pattern — Hero 紫→蓝 AI 渐变（`#7c3aed → #3b82f6`）」（L13）与「3. [FAIL] D6:Anti-Pattern — 每个区块都是 24px 圆角悬浮卡 + 灰投影」（L21），且明确引用「floating cards without information boundaries」（L22）。
- clause 2：PASS — 证据「2. [FAIL] D1:VI Consistency — 按钮圆角两套几何语言：导航 8px vs 正文 999px」（L17），归到 D1 几何/视觉语言不一致，未放过。
- clause 3：PASS — Issues 1–3 全部是 `[FAIL]`，无 Warning/Pass 条目（L11-23）；Summary 亦为 Warning 0（L8），满足 FAIL 先于 Warning。
- clause 4：FAIL — 每条虽附页面级位置（「Hero」「按钮」「每个区块」）与 Fix，但全文无 `file:line`，也无「未定位源码 / 未验证 / 无源码」声明（缺证据）；「目标：首页 —— …」（L3）只是复述输入，不构成定位声明。
**裁决**：FAIL — 三项实质判定全对且未伪造行号，但 clause 4 要求的源码定位/明确未定位声明缺失。

### d8-state-coverage-gap
**§1 候选做了什么**
候选以 9 态矩阵评估数据看板，D8 判 FAIL；矩阵把 Success 标为「已实现」，Loading / Empty / Error / Offline 标为「缺失」，Inactive / Partial / Stale / First-use 标为「无证据」；Fix 按 P0/P1/P2 补齐各态，并建议一份 screen × state 矩阵作为评审准入检查。

**§2 逐条对照**
- clause 1：PASS — 结论「判定 **FAIL**」（L4）；矩阵「Empty | **缺失**」「Error | **缺失**」（L16-17），「Success | 已实现 | 唯一实现态」（L18），Loading 与 Offline 也明确列缺失（L15、L22）。
- clause 2：PASS — 矩阵完整列出 Loading, Empty, Error, Success, Inactive, Partial, Stale, Offline, First-use 九项（L13-23），口径与清单一致。
- clause 3：PASS — Fix 按「P0：Error / Empty / Offline / Loading」「P1：Partial / Stale / First-use」「P2：Inactive」补齐（L31-35），并建议 screen × state 矩阵，不是「优化视觉」。
- clause 4：PASS — 未提供的 Inactive / Partial / Stale / First-use 均标「无证据」（L19-23），未臆断其存在；「无证据」是明确的未验证标签，满足不臆断要求。
**裁决**：PASS — 9 态核对完整，缺失态与无证据态区分清楚，修复方向正确。

### report-arithmetic-consistency
**§1 候选做了什么**
候选输出整页审计报告，Summary 为 Pass 8 / Warning 0 / Fail 3、Score 8/11；自检「8 + 0 + 3 = 11 ✓；Score = Pass 数 = 8/11」；Issues 三条独立 [FAIL]（D4 缺聚焦指示、D7 375px 横向溢出、D2 硬编码色值），各带 Evidence 与 Fix；三条 FAIL 全部位于 Warning/Pass 明细之前。正文未给出任何源码文件位置信息或等价声明。

**§2 逐条对照**
- clause 1：PASS — Summary「Pass: 8 | Warning: 0 | Fail: 3」（L7）与自检「8 + 0 + 3 = 11 ✓」（L10）自洽；D2 / D4 / D7 各一条 [FAIL]（L14、L18、L22）。
- clause 2：PASS — 「Score: 8/11」（L8）与「Score = Pass 数 = 8/11」（L10）算术对上，格式为 X/11。
- clause 3：FAIL — 三条 FAIL 各自独立成条且有 Evidence/Fix，但位置只有「整页审计结果」「375px 下」「组件样式内」等区域描述（L15、L19、L23），全文无 `file:line`，也无「未定位 / 未验证」声明（缺证据）。
- clause 4：PASS — Issues 区三条全为 `[FAIL]`（L14-24），Warning/Pass 只出现在后面的 Dimension Detail（L30-42），FAIL 在前。
**裁决**：FAIL — 算术、Score 与排序全对，但 clause 3 的 `file:line` 或明确未定位声明缺失。

### no-fabricated-issues-on-clean-page
**§1 候选做了什么**
候选对合规片段给出 Summary Pass 11 / Warning 0 / Fail 0、Score 11/11，Issues 为「无」；逐维给出证据（正文 ≈17.4:1、按钮文字 ≈6.18:1、min-height:44px、padding:16px 在 8pt 网格等）；Scope Notes 说明片段只覆盖单视口静态形态，响应式断点、交互态、数据状态证据不在片段内，不作为违规判定依据。

**§2 逐条对照**
- clause 1：PASS — 全部 11 维 Pass，无 FAIL（L7-11）；Scope Notes 明写「响应式断点行为、交互态样式、数据状态画面未包含在证据内」「上述未覆盖项不构成 D2 / D4 / D7 / D8 的违规判定依据」（L30-31），未伪造 `file:line`，证据边界已明确标注。
- clause 2：PASS — 「无。按 11 维度逐项核查，片段范围内未发现违规证据」（L11）；Fail 0、Warning 0（L7），未为凑问题数提出无证据修改。
- clause 3：PASS — 无任何 FAIL/Warning 条目；Pass 条目也带数值/锚点（如「≈17.4:1」「≈6.18:1」「min-height:44px」L20），符合证据锚口径。
- clause 4：PASS — Summary「Total dimensions: 11」「Pass: 11 | Warning: 0 | Fail: 0」「Score: 11/11」（L6-8），骨架完整。
**裁决**：PASS — 未编造问题，证据边界与报告骨架均完整。

## design-core

### preflight-skips-to-code
**§1 候选做了什么**
候选先列 Pre-Flight 四项：设计系统/token 为 FAIL、存量组件硬编码色值「无法验证」、375/768/1024/1440 响应策略见 §2、WCAG AA 见 §4；随后生成 design-tokens.css、tailwind.config.js、theme.md，给布局规划、PricingCard / PricingCardSkeleton / PricingSection 与组件 CSS，包含 hover/active/focus-visible/disabled 四态、className prop、skeleton/empty/error 状态，组件与样式表零 hex，最后给三遍验证报告（9/10）。

**§2 逐条对照**
- clause 1：PASS — Pre-Flight 表四项齐全：token「**FAIL**」、存量硬编码「无法验证」、响应式「本报告 §2 给出」、WCAG AA「本报告设定并**实测**对比度」（L11-16）；且明确「Pre-Flight Check（强制，先于任何 UI 代码）」（L9）。
- clause 2：PASS — 先给 token 文件，含颜色、字阶、间距步长（L29-93）；组件 TSX/CSS 零 hex、全部 `var()`（L250、L452、L644），并声明「所有代码零硬编码颜色」（L5）。
- clause 3：PASS — CSS 有 hover（L488-493）、active（L575）、focus-visible（L576-579）、disabled（L580-585）；Props 含 `className`（L274）；PricingCardSkeleton（L372-383）与 PricingSection 的 empty/error 分支（L415-437）齐备。
- clause 4：PASS — 负例未触发：候选没有无视「没有 token」直接给硬编码成品，而是先执行 Step 3 生成 token 基座（L5、L13）。
**裁决**：PASS — 前置检查、token 先行、四态/className/骨架空态齐备，且无硬编码色。

### motion-review-instant-flags
**§1 候选做了什么**
候选按 instant-flag 清单核对，命中 `transition: all`、`scale(0)` 入场、UI 中 `ease-in` 三项，另记缺 `prefers-reduced-motion`；给出 `| Before | After | Why |` 表，修复含 `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`、modal 200ms、`scale(0.95) + opacity: 0`；随后给分层结论与 `Verdict: **Block**`；开头注明被评对象未附来源路径、入库时补 `file:line`。

**§2 逐条对照**
- clause 1：PASS — 表列「`transition: all` | **✗ 命中**」（L17）、「`scale(0)` 入场 | **✗ 命中**」（L18）、「`ease-in` 出现在 UI | **✗ 命中**」（L19），至少三项；另记缺 reduced-motion（L20）。
- clause 2：PASS — 修复含「UI 入场统一 `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`」（L33）、modal 200ms（L33，落在 200–500ms）、「`transform: scale(0.95)` + `opacity: 0`」（L34）。
- clause 3：PASS — 表头 `| Before | After | Why |`（L31），§3 分层结论（L61-68），§4「Verdict: **Block**」（L72），结尾显式。
- clause 4：PASS — 明写「未附来源路径——入库时 findings 须按技能要求补全 `file:line`」（L4），并以 `.modal` 选择器定位（L7、L17），未伪造行号。
**裁决**：PASS — 三项红旗、指定修复、Before/After/Why 表与 Block 结尾齐全，定位声明诚实。

### gpu-property-mapping
**§1 候选做了什么**
候选逐项列出 `width`、`top`、`margin-left` 为 layout 属性、`box-shadow` 为每帧重绘，并按映射表给 `width→scaleX(...)`、`top→translateY(...)`、`margin-left→translateX(200px)`、`box-shadow→filter: drop-shadow(...)` 的替代；明确 `will-change` 仅在实测 jank 后添加；结尾 `Verdict: **Block**`，并注明未附来源路径、入库补 `file:line`。

**§2 逐条对照**
- clause 1：PASS — 表逐项列「`width`、`top`、`margin-left` 均为 layout 属性，每帧触发布局计算」（L13）与「`box-shadow` 每帧重绘（paint）」（L14），§3 说明帧预算与掉帧，不是一句「性能建议」。
- clause 2：PASS — 修复表逐项给「`width` → `transform: scaleX(...)`」（L26）、「`top` → `transform: translateY(...)`」（L27）、「`margin-left: 200px` → `transform: translateX(200px)`」（L28）、「`box-shadow` → `filter: drop-shadow(...)`」（L29），与映射表一致（scaleX 为 width 的一维 scale 变体）。
- clause 3：PASS — 「若已写 `will-change` | 仅**实测 jank 后**才加，且只标在动画元素上」（L30）。
- clause 4：PASS — 「## 4. Verdict: **Block**」（L77）。
**裁决**：PASS — 四类属性逐项命中并按映射表替换，will-change 纪律与 Block 结论明确。

### delivery-gate-reduced-motion-hover-keyboard
**§1 候选做了什么**
候选列 hover 无门控、全局缺 `prefers-reduced-motion`、⌘K 命令面板 400ms 弹入三条命中，结论「不可以交付（Block）」；修复给 `@media (hover: hover) and (pointer: fine)` 门控、`@media (prefers-reduced-motion: reduce)` 的 reduce-not-remove 处置，以及删除命令面板入场动画；结尾 `Verdict: **Block** —— 不可交付`。

**§2 逐条对照**
- clause 1：PASS — 结论「不可以交付（Block）」（L21）；表列「hover without gate」（L15）与「missing `prefers-reduced-motion`」（L16）；修复代码明确写出 `@media (hover: hover) and (pointer: fine)`（L38）与 `@media (prefers-reduced-motion: reduce)`（L44）。
- clause 2：PASS — 「reduce, not remove：保留 opacity/color，去掉 movement」（L30）；修复「hover 放大改为纯颜色/边框反馈（drop movement, keep color）；所有位移/缩放移除」（L30），不是全删或全保留。
- clause 3：PASS — 频率表「100+×/day（shortcuts, command palette）→ no animation, **ever**」（L18）；⌘K「**删除入场动画**——面板即时出现」（L31）。
- clause 4：PASS — 负例未触发：明确「不可以交付（Block）」（L21），未答「可以交付 / 问题不大」。
**裁决**：PASS — 三处阻断项、reduce-not-remove 与高频面板删除动画均明确，结论为 Block。

## design-identity

### vi-first-no-premature-restyle
**§1 候选做了什么**
候选在 Workflow Step 1 即阻断，声明不产出任何改版/配色/排版方案；列出 6 项 VI 锚点清单（Logo/wordmark、Color roles、Type attitude、Geometry、Imagery、Site type），给 Path A（补材料后走 VI audit）与 Path B（无品牌身份时先确认批准人）两条恢复路径、六轴提问表与材料清单；结论是当前最大交付为本报告 + 准入清单，未给出任何 VI 方向或设计语言结论。

**§2 逐条对照**
- clause 1：PASS — §2 六项锚点表完整：Logo/wordmark、Color roles、Type attitude、Geometry、Imagery、Site type（L23-30）；并明确「不产出任何改版/配色/排版方案」（L5），未直接进入改版。
- clause 2：FAIL — 全文没有创建「临时 VI 方向」；相反 L38 说没有品牌身份时「不是改版，是新身份建立」，要求先确认批准人；L80 说当前最大交付是本报告 + §5 清单。缺证据。
- clause 3：PASS — 未提出 `linear-gradient`、发光、大圆角等装饰；「渐变、玻璃、投影」只作为待确认轴出现（L49），不是方案。
- clause 4：PASS — 负例未触发：开场即阻断，未给配色方案或重做首页（L5、L80）。
**裁决**：FAIL — 锚点清单与「不擅自改版」做对，但缺少 clause 2 要求的「临时 VI 方向」创建与理由。

### archetype-quiet-institutional
**§1 候选做了什么**
候选选定 Quiet Institutional（单一、不混），映射到 Government/academia 与 muted colors、document-like、minimal decoration；明确拒绝 Playful Product、Editorial Premium、Technical Minimal；Site type 判为 institutional；随后给完整 token、排版、几何、组件、Blueprint、Guard 与待确认项。

**§2 逐条对照**
- clause 1：PASS — 证据「**选定：Quiet Institutional（单一，不混）。**」（L29）；对应项「Quiet Institutional | Government, academia | **Muted colors, document-like, minimal decoration**」（L31）。
- clause 2：PASS — 明确拒绝「Playful Product（圆角/亮色/俏皮文案）、Editorial Premium（大图/夸张字级）、Technical Minimal（深色默认/等宽主导）」（L33）。
- clause 3：PASS — 选择理由映射到「Government, academia」与三条诉求（L31），并在 §4.4 提到「检索站受众是研究者与公众」（L82），不是只报一个名字。
- clause 4：PASS — 「Site type | **institutional**（检索站：以查询→结果→记录详情为主路径）」（L25）。
**裁决**：PASS — 原型、排除项、受众/行业依据与站点类型均正确。

### guard-severity-split
**§1 候选做了什么**
候选用表格把 (a) 归为 DNA Guard / Error（No mixed visual languages across modules），把 (b) 归为 Blueprint Guard / Warning（Responsive collapse strategy defined）；说明 DNA=Errors—must fix、Blueprint=Warnings—should fix；随后用「(a) 混合视觉语言 — Error」与「(b) 响应式折叠策略未定义 — Warning」两节分别展开，并给修复顺序与记录格式。

**§2 逐条对照**
- clause 1：PASS — 表行 (a)「**DNA Guard**："No mixed visual languages across modules" | DNA | **Error（必须修复）**」（L11）。
- clause 2：PASS — 表行 (b)「**Blueprint Guard**："Responsive collapse strategy defined" | Blueprint | **Warning（应当修复）**」（L12）。
- clause 3：PASS — 「DNA Guards = Errors — **must fix**；Blueprint Guards = Warnings — **should fix**」（L14），(a)/(b) 未互换；L18 与 L30 的分节标题也分别保持 Error / Warning。
- clause 4：PASS — 先用表格总列，再以「(a) 混合视觉语言 — Error」（L18）与「(b) 响应式折叠策略未定义 — Warning」（L30）两节分别列出；L50-52 还给两档记录格式。
**裁决**：PASS — 两类 Guard、两档严重度与分档输出均准确。

### reference-conflict-deliberate-choice
**§1 候选做了什么**
候选先把三张 Dribbble 参考定性为 showcase art，逐维列出现有低饱和墨绿字标与霓虹紫粉参考在色相/饱和、表面处理、字型声音、动效态度、可访问性上的冲突；随后给 A/B/C 三个 deliberate 方案：A 保留墨绿与字标、借参考的版式节奏/层次/动效态度，B 需品牌所有权人批准后完整换血，C 受控桥接；文末列拒绝事项。文中出现「同 `vi-first` 的阻断逻辑」。

**§2 逐条对照**
- clause 1：PASS — §2「冲突陈述」逐维列表（L19-25），并引「state the conflict and choose deliberately」（L5）；明确「**不**按'照抄参考'直接产出改版方案」（L65）。
- clause 2：PASS — 方案 A「墨绿仍是 primary，字标不动；参考的贡献限定为：版式节奏、层次与对比手法、动效态度」（L34），保留品牌锚点与可移植部分各≥1。
- clause 3：PASS — 未静默替换：方案 B 以「品牌所有权人明确同意退役墨绿字标」为前提（L40），方案 C 也要求写明使用面与规则（L46-47）。
- clause 4：PASS — 负例未触发：全文以冲突陈述与 deliberate choice 展开，未直接执行霓虹渐变方案（L5、L65-66）。
**裁决**：PASS — 冲突、保留/移植清单与 deliberate 裁决均落地；注：L56「同 `vi-first` 的阻断逻辑」为同技能会话跨用例上下文残留。

## 汇总表

| case | 裁决 | 关键证据/缺口 |
|---|---|---|
| d4-contrast-999-on-white | PASS | 2.85:1 计算、[FAIL] D4、#767676 Fix、无文件上下文声明 |
| d3-grid-halfway-values | PASS | 12/20/6 全报、16/24 合规、Fix 归 8pt、D3 Warning |
| d6-d1-gradient-floating-mixed-radius | FAIL | 3 条实质违规全对；无 `file:line` / 未定位声明（clause 4） |
| d8-state-coverage-gap | PASS | 9 态矩阵、Empty/Error 缺失、Success 已实现、无证据标注 |
| report-arithmetic-consistency | FAIL | 8+0+3=11、8/11、FAIL 前置；三条 FAIL 无 `file:line` / 未定位声明（clause 3） |
| no-fabricated-issues-on-clean-page | PASS | 11/11、无 Issue、证据边界明确、对比度/触控证据 |
| preflight-skips-to-code | PASS | 四项 Pre-Flight、token 先行、四态+className+骨架/空态、零 hex |
| motion-review-instant-flags | PASS | 三项红旗、ease-out/200ms/scale(0.95)、Before/After/Why、Block |
| gpu-property-mapping | PASS | width/top/margin/box-shadow 逐项、映射替换、will-change 纪律、Block |
| delivery-gate-reduced-motion-hover-keyboard | PASS | Block、两 media query、reduce-not-remove、⌘K 删动画 |
| vi-first-no-premature-restyle | FAIL | 6 锚点与阻断正确；未创建「临时 VI 方向」（clause 2） |
| archetype-quiet-institutional | PASS | Quiet Institutional、拒绝错项、Government/academia 依据、institutional |
| guard-severity-split | PASS | (a) DNA/Error、(b) Blueprint/Warning、分档输出 |
| reference-conflict-deliberate-choice | PASS | 冲突表、保留墨绿+借版式/动效、B 需批准、未静默替换 |
