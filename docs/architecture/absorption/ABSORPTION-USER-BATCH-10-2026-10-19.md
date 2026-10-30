# ABSORPTION-USER-BATCH-10-2026-10-19 —— andee 图标特性深吸收 + 7 仓熔炼裁决

> 用户指令（单批）：吸收 `kuafuai/andee` 的**图标特性**；并对其余 7 仓（obsidianmd/pele · juliobsz/skills · emilkowalski/skills · semantica-agi/semantica · dagoSte/squadra · tracewayapp/traceway · ruvnet/ruflo）**熔炼进化**。
> 战果：**1 深吸收（全链，已提交 `6a21fdcce`）+ 7 仓四字段裁决**（5 条钩子入 TODO；2 条仅登记；其中 **3 仓检出前批痕迹**并如实标注——semantica 实为「前批已深吸收 + 增量」）。
> 协议：URL-only 熔炼模式（**零克隆**；raw + GitHub API 逐文件取源，落盘于临时目录不提交）。
> 证据分级：andee 部分 = **实测级**（源码已读 + 产物已验证 + 提交可溯）；7 仓部分 = **README/树级**（逐仓钉版；除少量原文引文外未读实现代码——深吸收启动时须按本记录钉版重新取源）。

## §0 钉版与许可（一手核实）

| 仓 | HEAD（2026-10-19 钉） | 许可 | 核实方式 / 备注 |
|---|---|---|---|
| kuafuai/andee | `efd06758df23b7589d29940cbbad193af549734e` | Apache-2.0 + 附加条款（GitHub 标 NOASSERTION） | LICENSE 关键条款（Part A 四条件 + A.3）全文已读 ⛔ A.1(d) 禁「装入出售品」+ 商标不授权 ⇒ 仅技法吸收；Kotlin |
| obsidianmd/pele | `44da152bbb79b91f03e68016f42499bb25bf6e82` | MIT (kepano) | LICENSE 头；TS（`package.json` + `src/core.ts`） |
| juliobsz/skills | `f193f6745aae738e9d54a0ca28792822e4777a63` | MIT | LICENSE 头 + README badge；结构：`tests/` 71 文件 · `awwwards/` 23 · `jury/` 7；⚠️ 前批 MISC8 已记信号（§2.3） |
| emilkowalski/skills | `2d228630ba1446365f614a108cb8252f1feda202` | MIT | LICENSE 头；15 条 `skills/*/SKILL.md` |
| semantica-agi/semantica | `ca6c9f1918ad05e2bbaa4922fb32f34e2a508bb9` | MIT | LICENSE 头 + README badge；Python 3.10+ · PyPI；⚠️ 前批已深吸收（§2.5） |
| dagoSte/squadra | `7d9d2a7f3728891812adb8d23d7a50b302945538` | MIT | LICENSE 头 + README badge；v3.10.2 · Python 3.12+（依赖=stdlib only）· macOS/POSIX |
| tracewayapp/traceway | `b2582cc426c1c77e64b1b45b36c16ecb8bea69dc` | MIT | LICENSE 头；Go（`backend/go.mod`，896 个 `.go`） |
| ruvnet/ruflo | `b93144803bb171b12993b715fe7b2dd936b6edd5` | MIT | LICENSE 头 + API spdx；npm `ruflo` · 76,626★；⚠️ 前批 mapper 已收编（§2.7） |

## §1 andee —— 图标特性（深吸收，全链闭环）

**它有什么**：`tools/make_launcher_icon.py`（362 行）+ `tools/preview_launcher_icon.py`（172 行）—— Android 自适应启动图标全套管线（五档密度 + anydpi XML + 传统 48dp + monochrome 层 + 真实像素接触表预览）。

**判据/技法要点**（干净室重写依据，均属 Android 平台公开规范 + 工程经验值）：

1. 系统把 108dp 画布**中央 72dp** 铺满图标位、外围可能被裁 ⇒ 主动内容收束（其常量 CONTENT=0.86 / LEGACY=0.90）；
2. **单次变换**：所有层共用同一次 scale + 同组整数 offset（防层间 1px 错位）；
3. **外接圆定尺** + 整体下移最小化「到画布中心最大距离」（本稿对称 ⇒ dy=+0.0）；
4. 传统 48dp **独立构建**（非从自适应画布缩下来）；
5. 预乘 alpha 缩放防透明边缘暗边；只锐化 RGB（percent 40）；
6. monochrome 层 = 主题图标实体剪影（Android 13+）。

**吸收形态**（R-P79：同会话接生产）：

- 新 `plugins/scripts/ops/nt_appicon_android.py`（PEP 723 + pillow；`--selftest`/`--check`/`--preview` 三模式；cap-gate C1–C6 **PASS**）；
- `draw_app_icon.py` + `--dump-layers`（bg 板 + 主体透明层；**主稿 SHA 不变已验**：`517bbfd9…0131`）；
- 产物 `plugins/skills/assets/icons/neotrix-app/android/`：`res/` 25 PNG + 2 XML（366KB，~0.4s 生成；外接圆半径 380.8px）+ `preview-android.png` 接触表（adaptive/circle/squircle/legacy/mono 五行 + mdpi 6× 已肉眼核验）；
- 与 andee 的**自觉差异**（诚实清单）：产物 PNG（仓内图标资产先例全 PNG、工具链通用）vs andee webp；`mipmap-anydpi-v26`（标准模板目录名）；未采用其安装脚本/多平台入口。
- **消费者**：仓库暂无 Android 工程 ⇒ 就绪资产（`android/README.md` 如实标注）；接 Android 工程时 `res/` 整树拷入。macOS 腿已接（desktop-ui）；Windows `.ico` 未做（另立项）。
- 提交：`6a21fdcce`（32 文件 +605/−44）。

## §2 七仓四字段裁决

> 四字段 =「**来源原语 → NeoTrix 对照（接地证据）→ 判定 → 动作/落点**」。除注明外均为 README/树级证据；对照侧为路径级接地（未逐行对齐代码）。

### §2.1 pele —— 离线 Mermaid→SVG

- **原语**：小、同步、**零运行时依赖**的 Mermaid 渲染器；CSS 变量注入配色/字体；覆盖 Mermaid 12.1.0 全部内置图型（README 原文）。
- **对照**：仓内 mermaid 使用面大（`docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` 18 处、`docs/architecture/five-entity/FIVE-ENTITY-DIAGRAMS.md` 8 处…）；`crates/nt-neocode-rules/src/nt_neocode_markdown.rs`、`crates/nt-core-capability-tree/src/cli.rs` 有 mermaid 语境命中；**无 mermaid→SVG 渲染实现**。
- **判定**：**提名（路线图降级）** —— 消费需 Node/JS 缝，撞 `ADR-RUST-PYTHON-SEAM-2026-10-15`（Bun/Go/Zig/BAML 已裁决未含 JS）⇒ 需改判或 Node 载体方案才可动。
- **动作**：TODO `offline-mermaid-render-eval`。

### §2.2 emilkowalski/skills —— 界面/动画品味技能集

- **原语**：15 条 markdown 技能（`animate` · `animate-expo` · `animation-performance` · `animation-vocabulary` · `apple-design` · `ask-sonner` · `break-ui` · `emil-design-eng` · `find-animation-opportunities` · `improve-animations` · `mobile-native` · `pick-ui-library` · `prototype` · `review-animations` · `write-swift`）+ performance cheatsheet；定位「帮设计师/工程师把 UI 做对」。
- **对照**：design 家族 **9 技能**（`agentic-design-system` · `decantr-design` · `design-audit` · `design-core` · `design-identity` · `ui-direction` · `ui-reasoning` · `ui-skill` · `visual-taste-lab`）；`rg -l -i "animation|easing" plugins/skills/design` 命中 **4 个技能正文**（design-audit / ui-skill / design-core / ui-reasoning）⇒ **motion 面已有点位、深度未及**。
- **判定**：**强化并入 ×9 · 对照登记 ×2 · 拒绝 ×4**（15/15 裁决；详见下方映射表）。
- **动作**：~~TODO `motion-taste-merge`~~ → 2026-10-19 余项收口完成（映射表见下；`design-core` Step 4 数值表已注入 `bfbe6c6e4`）。

**2026-10-19 余项收口 —— 15→9 全量映射表（`motion-taste-merge` 退场证据）**

> 取证：15 条源 SKILL.md 全部经 raw.githubusercontent.com @2d228630 取回（HTTP 全程 200，行数为实测 `wc -l`）；9 个目标技能经 rg 实测命中分布（design-core 16 · ui-skill 12 · design-identity 6 · decantr-design 5 · design-audit 4 · ui-reasoning 3 · visual-taste-lab 3 · agentic-design-system 1 · ui-direction 正文 0（motion 在其 assets/references））。无「未取证」裁决。

| # | 源技能 | 核心规则 | 目标技能 | 处置 | 理由 |
|---|---|---|---|---|---|
| 1 | animate | 频率门（100+/day 与键盘触发不动画）+ purpose 命名 + 工具阶梯（CSS transition→@starting-style→animation→WAAPI→Motion）；UI <300ms，禁 ease-in/scale(0)，只动 transform/opacity | design-core | 强化并入 | 数值与评审触发已注入，余工具阶梯与 purpose 门未落。`[animate: 207 行]` |
| 2 | animate-expo | 移动端三前提（无 hover、动效留 UI runtime、手指在元素上）；手指参与动效一律 spring，最慢真机 release build 验收 | 无 | 拒绝 | 全仓无 RN/Expo 工程（唯一 `react-native` 命中是 KB 样例字符串），无可消费面。`[animate-expo: 263 行]` |
| 3 | animation-performance | 默认只动 transform/opacity；先命名原因再改代码；按 layout→paint→composite 与主线程忙闲分诊；16.7ms/8ms 帧预算，禁从快机器得出「没问题」 | design-audit | 强化并入 | design-core 已收帧预算/GPU 纪律，缺 D10 的 jank 分诊工作流。`[animation-performance: 222 行]` |
| 4 | animation-vocabulary | 把模糊描述反查成精确术语（Pop in / Shared element transition / Rubber-banding…），术语逐字引词表 | design-core | 对照登记 | 只有命名价值、无强制规则；作为 Step 4 参考词表登记。`[animation-vocabulary: 181 行]` |
| 5 | apple-design | 界面像物理世界：pointer-down 即响应、1:1 跟手、随时抓回、速度交接、投影落点、边界橡皮筋；弹簧默认 damping 1.0，仅惯性手势 ~0.8 | design-core | 强化并入 | 弹簧数值已注入，缺 velocity handoff / momentum projection / rubber-banding 三条。`[apple-design: 290 行]` |
| 6 | ask-sonner | 全局单 `<Toaster />`、client 内 `toast()`、toast.promise/同 id 更新、样式阶梯 defaults→inline→classes→headless | 无 | 拒绝 | 全仓 `sonner` 零命中，且单库 API 指南非设计规则。`[ask-sonner: 88 行]` |
| 7 | break-ui | 真实可信最坏数据（长名/单字母名/1,284 成员/空列表/恰好 1）；只换 fixture 不手改组件；dev-only 开关；Broken/Ugly/Fragile 报告后停手 | design-audit | 强化并入 | D7 只有断点、D8 只有状态名，缺内容极值与溢出信号表。`[break-ui: 175 行]` |
| 8 | emil-design-eng | 品味=可训练细微信号：频率门、purpose、强 ease-out、<300ms、弹簧、按压 scale(0.97)、禁 scale(0)、popover 从触发器原点；评审强制 Before/After/Why 表 | design-core | 强化并入 | 主体已注入，余 @starting-style、tooltip 二次免延迟、clip-path 配方等组件级细节。`[emil-design-eng: 674 行]` |
| 9 | find-animation-opportunities | 只读扫「该动而未动」；frequency/purpose/speed/function 四问；整应用最多 5–7 条；必须列被拒候选与杀死它的问题 | design-audit | 强化并入 | D10 只审「动得对不对」，缺「该不该补动」与强制 rejected 清单。`[find-animation-opportunities: 140 行]` |
| 10 | improve-animations | 只读 recon → 8 类目审计 → 人工复核 → 每条发现写自包含 plan（精确 cubic-bezier/时长/file:line），不碰源码 | design-audit | 强化并入 | Audit Workflow 现止于 issue 列表，缺「审计→可执行 plan」第二段。`[improve-animations: 109 行]` |
| 11 | mobile-native | 移动 Web 破绽逐条修：hover 用 `(hover:hover) and (pointer:fine)` 门控、去 tap highlight、100dvh/100svh、input ≥16px、touch-action、overscroll-behavior、safe-area、theme-color；禁 user-scalable=no，真机验收 | design-audit | 强化并入 | D7 现仅 4 断点，缺 11 条可机检移动端平台信号。`[mobile-native: 311 行]` |
| 12 | pick-ui-library | 按任务从策展清单选库并接线（base-ui/cmdk/Sonner/motion/recharts/zustand…），有答案不摆菜单 | 无 | 拒绝 | 清单绑定 React/JS 生态，本仓无 React 应用；属选型偏好非可判据。`[pick-ui-library: 85 行]` |
| 13 | prototype | 同一 UI 做 3–5 个「命名轴不同」真变体，隔离 surface 视觉 picker 一次一个、全尺寸可交互；选定后晋级并删原型面 | ui-direction | 强化并入 | 已有 `build_explorer.py` 与方向收敛，缺「≥3 不同轴变体 + 选定后清理」纪律。`[prototype: 98 行]` |
| 14 | review-animations | 10 条非协商标准（justified/frequency/easing/<300ms/origin/interruptible/GPU/a11y/asymmetric/cohesion），transition:all/scale(0)/ease-in/键盘动画即升级；输出 Before/After/Why 并 Block/Approve | design-core | 对照登记 | 已逐项落在 Step 4「Motion review」段，无新增量。`[review-animations: 120 行]` |
| 15 | write-swift | Swift 渐进披露：先 struct/enum、先 main actor 同步，profiling 后才 async/@concurrent/actor；新测试默认 Swift Testing | 无 | 拒绝 | 语言/并发/测试指南，0 条视觉或动效规则；仓内 .swift 均为平台原生探针。`[write-swift: 396 行]` |

**强化并入落点（9 条；章节名均实测）**

| 源 | 目标文件 | 目标章节 | 注入判据（死态=即报即停 / 活态=合格） |
|---|---|---|---|
| animate | `plugins/skills/design/design-core/SKILL.md` | `### Step 4: Motion — Animations` | 死：`transition:\s*all|scale\(0\)|ease-in` 命中；活：每个新增动效有 purpose 四词之一、工具在阶梯内、曲线用 `--ease-*` token |
| animation-performance | `plugins/skills/design/design-audit/SKILL.md` | `### D10: Motion Quality` | 死：`transition: all`、`will-change` 无实测记录、动画 blur >20px；活：每条 finding 带 6 类 cause 之一 + `file:line` |
| apple-design | `plugins/skills/design/design-core/SKILL.md` | `### Step 4: Motion — Animations` | 死：手势释放无 velocity、边界硬停、进出不同路径；活：gesture 代码命中 `velocity|rubberband|overshootClamping` 且 retarget 从当前屏幕值起 |
| break-ui | `plugins/skills/design/design-audit/SKILL.md` | `### D7: Responsive Behavior`（附 `### D8`） | 死：`text-overflow:\s*ellipsis` 无详情入口、flex 文本列无 `min-width:\s*0`、`user-scalable=no`；活：每个渲染字段有 limit 或标 unbounded |
| emil-design-eng | `plugins/skills/design/design-core/SKILL.md` | `### Step 4: Motion — Animations` | 死：pressable 无 `:active` transform、快速触发 UI 用 `@keyframes`；活：`:active { transform: scale(0.9[5-8]) }` + 快速 UI 用 transition |
| find-animation-opportunities | `plugins/skills/design/design-audit/SKILL.md` | `### D10: Motion Quality` | 死：建议 >7 条或无 `Rejected candidates` 段；活：每条带四问 + 精确曲线/时长 |
| improve-animations | `plugins/skills/design/design-audit/SKILL.md` | `## Audit Workflow` | 死：plan 无 `cubic-bezier`/`ms` 具体值或无 `file:line`；活：plan 含 file:line + exact values + verification 段 |
| mobile-native | `plugins/skills/design/design-audit/SKILL.md` | `### D7: Responsive Behavior` | 死：`user-scalable=no|maximum-scale=1`、app shell `100vh`、未门控 `:hover`、input <16px；活：`100dvh|100svh|env\(safe-area-inset|touch-action|-webkit-tap-highlight-color` |
| prototype | `plugins/skills/design/ui-direction/SKILL.md` | `### 1. 探索并收敛方向` + `## 风格对比页生成器` | 死：变体 <3 或只差色值/文案（无命名轴）；活：manifest ≥3 candidates 且 axis 互异、picker 一次一个全尺寸、晋级后删原型面 |

- 拒绝 4 条 = animate-expo / ask-sonner / pick-ui-library / write-swift；对照 2 条 = animation-vocabulary / review-animations。
- 建议后续注入 top-3：① break-ui → design-audit D7；② animation-performance → design-audit D10；③ emil-design-eng → design-core Step 4。

### §2.3 juliobsz/skills —— 技能工程化 + 盲评（/jury）

- **原语**：单技能建「获奖级」站点（`awwwards/` 23 文件技能本体 + **`tests/` 71 文件**；跨 Claude Code / Antigravity / Codex，Agent Skills 兼容）；`/jury` 盲评机制：**fresh critic 不看作者材料**、**重评换新评者防锚定**、每分数引截图/测量、对真实评审团校准。
- **对照**：`plugins/skills/SKILL-SPEC.md` 已定义 tests 机制（L15 `tests/ = Prompt + expected output pairs`；L66 明示「for validation, not unit tests」；L84 Dark Forest 规则），但**覆盖 1/9**（仅 `plugins/skills/design/ui-direction/tests`）；精神同构纪律已有：R-GRAN-3（自研判据首版不得采信）、rev-officer 的 evidence-backed findings —— 盲评是这些纪律的**评测器形态**。
- **前批痕迹**（本轮取证新增）：`ABSORPTION-BATCH-MISC8-2026-10-16.md` §0 已记「awwwards 364★」（信号级：概念三领地＋genericness test；DESIGN.md；QA 环含 fresh-critic＋rubric 8/10；standalone 脚本；安装安全声明），与本 README 原文逐条对应（L160「written to `DESIGN.md` and tested against a "genericness check"」、L192「genericness test kills anything an average model would have produced」）⇒ **同源确认**（星 364→401）；下游消费 = 零（`rg genericness|fresh-critic` 除记录外零命中）⇒ 本批增量 = `/jury` 盲评参数细化 + 71 测试文件的技能工程化实测。
- **判定**：**复访 · 强化（模式印证）+ 提名**。
- **动作**：TODO `skill-tests-coverage`。

### §2.4 dagoSte/squadra —— 多窗团队协议

- **原语**（Python 3.12+，**stdlib-only**，macOS/POSIX，v3.10.2）：Rule 0 窗登记表（发现窗口/自报身份）· Rule 1 并行 · Rule 2 进度表常显（**实测时间，禁编造**）· Rules 3–10 方法；裁决路径（builder 提路径 → **非作者读**确认 → 协调者**书面理由**）；每步证明（`scope.md` + `argv.json` **精确参数表而非 shell 字符串** + requirements + `--covers`）；收口写「下个任务如何更快」。
- **对照**（NeoTrix 已重仓多窗纪律）：worktree 门 / 交接件 + attest / `--only` 归属自查 / R-GRAN-3 / 「捷径留痕」= squadra 的「证明 + 独立读 + 收口提速」**同构**；squadra 多出来的是：**窗登记表**、**独立读的角色化**、**argv 级证明**。
- **判定**：**强化候选（协议对照）**。
- **动作**：TODO `independent-read-protocol`。

### §2.5 semantica-agi/semantica —— 图原生上下文 + 决策溯源 【⚠️ 前批已深吸收】

- **原语**（Python 3.10+，PyPI `semantica`，v0.7.0）：Context Graph + KG；Decision Intelligence（决策一等对象：可溯源、可按先例检索、因果相连）；「受规管决策审计轨迹」recipe；W3C PROV-O 导出；MCP server / REST API / 插件包；Knowledge Explorer。
- **前批已吸收实锤**（本轮接地取证发现，初稿误判为「未吸收」⇒ 已改判）：
  - `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_provenance.rs`（588 行）模块头自述**「吸收自 semantica-agi/semantica（W3C PROV-O provenance: 决策是一等对象, 每个断言携带 provenance, 冲突标记而非静默覆盖）」**；含 `ProvActivity` 枚举（absorb/curate/supersede/recommend/visibility-gate/absorb-spec-merge）+ HMAC-SHA256 签名溯源 + Teacher-Second-Pass（G16′ SEA 对抗注入防御）。
  - 引用点：`nt_memory_store.rs:589`（metadata 结构化溯源）、`kb_nodes.rs:192`（「来自 39 仓库吸收 — codebase-memory-mcp 类型化边 + semantica PROV-O 溯源」）、`kb_search.rs:623`（kv_store `provenance` 写入）、`tests.rs:127`（`audit["prov"] == "PROV-O"` 断言）、`nt_memory_curation.rs:271`（引 semantica「冲突标记而非静默覆盖」）；`tests.rs:478` 有「T0.1 / T0.3 / T0.4 接线测试（39 仓库吸收 Phase 0）」专项。
  - 计划侧前身：`docs/plans/2026-09-24-external-absorb-batch.md` §68（当日记「图原生上下文基建 → KB 图层对标（后续深吸候选）」，13.4k★）。
- **真增量**（NeoTrix 侧 rg 零命中）：决策图**边型** `CAUSED / INFLUENCED / PRECEDENT_FOR`（semantica README L245-247 / L321-322 实锤存在）+ `find_similar_decisions()` 先例检索（README L146 / L208）。
- **判定**：**已吸收（前批）+ 增量提名**。
- **动作**：~~TODO `decision-provenance-map`~~ → 2026-10-19 余项收口完成（字段级对照见下；触发器 T1–T3 保留）。

**2026-10-19 余项收口 —— 边型/先例检索字段级对照（`decision-provenance-map` 退场证据）**

> 取证：semantica raw README @ca6c9f19（1687 行，webfetch+curl 双取一致；引文行号见下）；NeoTrix 侧全仓 rg（排除 target/.git，无截断）。⚠️ 前批「rg 零命中」仅对精确大写串成立——小写语义对应物实存（`CausedBy`/`Influenced`/`Causes`），本表如实更正。

| 增量点 | semantica 语义（README 行号） | NeoTrix 对应物（file:line / 无） | 判定 | 理由 |
|---|---|---|---|---|
| CAUSED | `add_causal_relationship(..., relationship_type="CAUSED")`（L246；causal 链接 L206） | `cognitive_graph.rs:37 EdgeType::CausedBy`（`EventType::Decision` :15 但全仓 0 实例化；`CognitiveEventGraph` 0 外部消费者）；KB 层 `knowledge_access.rs:152 RelationType::Causes`（写方 `nt_memory_integration.rs:195`） | 重评·复用，不新增 | 语义落点已存在，缺接线/持久化；方向约定相反（source=效果/target=原因，:170-174），复用须适配层翻转；新增=第三套同义边型 |
| INFLUENCED | `add_causal_relationship(..., relationship_type="INFLUENCED")`（L247） | `knowledge_access.rs:176 RelationType::Influenced`（as_str :225 / from_str :271）；生产使用 0（仅 `nt_memory_types.rs:368` 往返测试） | 拒绝新增变体·复用现有 | canonical 枚举已含该变体（单一事实源 neotrix-types）；当前无写入方 |
| PRECEDENT_FOR | 「relationship_type must be one of CAUSED, INFLUENCED, or PRECEDENT_FOR」（L321）；决策一等对象、可按先例检索（L92） | **无**（代码 rg 0）；且无决策节点类型：`NodeType` 41 变体不含 Decision（`knowledge_access.rs:11-51`）；决策记录是 kv_store 审计行（`nt_memory_provenance.rs:53-71`），非图节点 | 拒绝（当前） | 先例边需决策语料+横向查询，两者皆无；先落地=第二个未接线孤岛；W3C PROV-O 无 precedent 关系 |
| find_similar_decisions() | `graph.find_similar_decisions("cloud vendor", max_results=5)`（L146；语义先例检索 L208） | **无决策级检索**：`query_provenance` 仅等值过滤（`nt_memory_provenance.rs:254-283`）；KB 检索只查 nodes（`kb_search.rs:25/507/599`；`nt_pure_fns.rs:390`）；provenance 不入索引 | 拒绝（当前） | 现层 1 写 0 生产读；单 activity 相似检索无收益；触发后可复用 `bow_sim`（`nt_memory_curation.rs:57`） |
| （低）受规管审计轨迹 recipe | causally-linked decision chain + regulator-ready audit trail（L302）；RDFExporter Turtle 导出（L332） | `to_audit_json`（`nt_memory_provenance.rs:343-355`，PROV-O 标签）仅测试消费；无 RDF/Turtle 导出器（0 命中） | 拒绝/重评（低） | 内部审计读 JSON；引 RDF 栈无消费者；「PROV-O」是标签非 W3C 序列化（如实标注） |
| （低）Knowledge Explorer | 交互式图/本体/时间线工作台（L100/L59） | 部分有：`nt_memory_wiki.rs:147 generate_graph_html`（d3 force，生产入口 `kb_ingest.rs:34`）；`nt_core_second_brain.rs:264` | 重评·复用模板 | d3 模板在仓且有生产入口；缺决策数据面而非可视化引擎 |
| （低）record_decision 字段 | `confidence=0.93`（L141）；`metadata={...}`（L226-227） | `ProvenanceRecord` 无 confidence/metadata（`nt_memory_provenance.rs:53-71`）；相似度以 evidence 字符串承载（`kb_write.rs:204` `sim={:.3}`） | 拒绝（当前） | 无消费者；加字段改签名与落盘格式 |

**完整判定（PRECEDENT_FOR + find_similar_decisions，当前拒绝）**：同一机制两面（先例边/先例检索），无决策语料时边无处写、检索无对象。证据：① 无决策图（NodeType 无 Decision；CognitiveEventGraph 纯内存 0 实例化/0 外部消费者）；② 生产写 1 处（`kb_write.rs:199`）而读 0（query/audit 全仓无生产调用）；③ PRECEDENT_FOR 属 semantica 产品域分析关系，非 W3C PROV-O（wasInformedBy/wasDerivedFrom/wasGeneratedBy），混入会让审计链与分析拓扑语义互染；④ 去重优先（CausedBy/Influenced/Causes 已存在但均未接线）；⑤ 收益为零（决策全是 curation supersede，相似性已在写入前由节点相似度决定）。

**重评触发（任一命中即重开，均可机检）**：T1 生产方 ≥2 源文件（今日 1：`kb_write.rs:199`）· T2 生产读 ≥1（今日 0）· T3 curation/approval/route 任一流程提出「回查相似历史决策」并附真实调用方。

**触发后落点草图（非本次实现）**：`ProvEdgeKind { Caused, Influenced, PrecedentFor }`（不进 ProvActivity）+ kv_store `provenance_edges` 命名空间（入 PROTECTED_NAMESPACES）+ `record_provenance_edge`/`query_provenance_edges`/`find_similar_decisions`（token-overlap，`bow_sim` 改 `pub(crate)`）+ 活/死两态测试（空语料返空非 Err / 无关查询 0 误报 / 未签名边被 InjectionGuard 拒）。

- **判定更新**：**已吸收（前批）+ 增量逐条处决（2 拒绝 + 2 重评 + 3 低优先重评/拒绝）** ⇒ 本票退场。

**复核补记（2026-10-19 23:2x 追加）**：另查两处图载体，判据不变——① `nt_memory_kb/knowledge_storage.rs` 的 `ContextGraph`（节点/边/溯源步/`decision_context`，337-513）**零生产消费**（除自身外全仓 rg 无引用，`connect` 仅测试）；② 统一图 `crates/neotrix-types/src/core/nt_core_graph.rs`：`HyperNodeType` 5 型（Concept/Memory/Skill/Pattern/Goal）无 Decision、`EdgeRelation` 6 型（DerivesFrom/SimilarTo/PrerequisiteOf/Enhances/ConflictsWith/PartOf）无因果/先例边（生产写=bank persist `SimilarTo`）。⇒「无决策节点载体」在第三处图载体上同样成立；T1–T3 触发条件不变。

### §2.6 tracewayapp/traceway —— OTel 可观测平台

- **原语**：OTel 原生可观测平台（Go；traces/logs/metrics/session replay/exceptions/AI tracing/on-call；自托管 + 嵌入式 SQLite/DuckDB 与独立 ClickHouse+Postgres 两形态）。
- **对照**：NeoTrix **无运行时遥测栈**（门/漂移/健康面 ≠ 遥测）；`core-trace` 技能是因果推演方法论而非 OTel。
- **判定**：**仅登记（领域远）**—— 重评条件：若未来做自托管可观测（如 consciousness tick 面 trace 导出）。
- **动作**：无 TODO（记录存此）。

### §2.7 ruvnet/ruflo —— agent meta-harness

- **原语**：Claude Code / Codex 的 meta-harness（npm `ruflo`；插件/市场、MCP、**跨机 federation**（keypair / 信任级 / PII 剥离）、经验学习 v3；claude-flow 血统，76,626★）。
- **对照**：`neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/federation.rs`（约 700 行）**内部联邦已有**（`DECISIONS-REQUIRED-2026-09-29.md` / `FIVE-ENTITY-BLUEPRINT-V2.md` 均以此为准：federation 命中 = nt_mind 内部联邦）；**跨机/跨团队联邦面为空缺**；插件/技能体系 NeoTrix 已有自己的（skills／plugins + 市场内部面 check-capability-* 族门）。
- **前批痕迹**（本轮取证新增）：`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_absorb_mapper.rs`（吸收→能力树映射器，移植自 `scripts/absorb_to_capability.py`（该脚本已不存在）；~215 条 repo→(域,能力) 历史映射）含条目 `("ruvnet/ruflo", "NT-SHIELD", "constrain")` ⇒ 曾作为吸收节点被收编；本批复访增量 = 跨机联邦面（keypair/信任级/PII 剥离）。
- **判定**：**复访 · 仅登记（远期）** —— 重评条件：NeoTrix 出现跨机 agent 通信需求。
- **动作**：无 TODO（记录存此）。

## §3 落账与钩子

- **TODO 新录 5 条**（本窗 +5，文件实态 16→21；他窗 run-67 4 条先入库 `80cf03b8a`）：`offline-mermaid-render-eval` · `motion-taste-merge` · `skill-tests-coverage` · `independent-read-protocol` · `decision-provenance-map`。
- **退场跟进（2026-10-19 夜）**：`motion-taste-merge`（§2.2 映射表）· `decision-provenance-map`（§2.5 对照）· `offline-mermaid-render-eval` / `independent-read-protocol` / `skill-tests-coverage`（他窗）均已退场（TODO 实态 16 条，`nt_molt --check` OK）。
- **KB 落账**（`neotrix-experience`，目标库 `~/.neotrix/knowledge.db`）：
  - `absorb-node --url` 逐仓 **8/8 rc=0**（REA→RSI 养料收据 `written=1 conf=1.00`）；8 个 `batch_1792382491_*` 节点列名实测落库 ✓；URL 去重实测（pele 二跑 = `duplicate`）。
  - **R-P79 闭环**：andee 节点 `batch_1792382491_d7a69949653606b4` 已挂 `absorbed_capability` 四元组 = `{branch: icons/android-adaptive, capability: nt_appicon_android, evidence: 6a21fdcce}`（`update-node-metadata` updated #0 rc=0 + 读回 metadata JSON 实证）。
  - 批次汇总节点：url 为必填去重键 ⇒ 两种尝试均不成目（撞 andee URL = duplicate；缺 url = skipped）⇒ 落账形态 = 8 张 URL 收据 + 本记录。
- **取源临时目录**（不提交）：`absorb-2026-10-19/`（8 仓 README/LICENSE/tree + andee 工具副本；核销后自清）。

## §4 方法论注记

- 许可核实 = **raw LICENSE 头 + API spdx 双通道**；andee 的 NOASSERTION 单独读关键条款全文（Part A 四条件 + A.3 商标）。
- 「化为已有」判定全部**先做 NeoTrix 侧路径级接地取证再下结论**；未取证到的（如 semantica 的决策边型）明确写「未取证到」而非「没有」（R-GRAN 否定断言纪律）。
- 7 仓未读实现代码 ⇒ 全部原语描述限定在 README/树级；深吸收若启动须按 §0 钉版重新取源（漂移核查）。
- 本批两处「别人的钱」已记账：pele 的 Node 缝 = **ADR 裁决面前置**（不提改判不动手）；squadra 的独立读 = 先在 TODO 里对照，落地方案须附 1 次实测（防「以后」变「永不」）。
- **本批当场修正三例**（「化为已有」纪律的实际形态）：初稿把 semantica 定为「登记提名（未吸收）」，接地取证（模块头自述 + 5 处引用点 + 计划 §68）证伪 ⇒ 改判「前批已深吸收 + 增量提名」；juliobsz 检出 MISC8 前批信号；ruflo 检出 mapper 收编史。⇒ **教训：四字段的「对照」栏必须先做仓内接地 grep 再下判定**——本批 7 仓里 3 仓带前批痕迹，纯 README 判读会把它们误标为「新增」。

## §2.2 跟进轮 2 — 15→9 全量映射表（2026-10-19）

> 追加段（只增不改，§2.2 原判定与 §3 落账均保留）。源复核 = codeload tarball @`2d228630ba1446365f614a108cb8252f1feda202`（MIT）：**15/15 `SKILL.md` 逐件核验存在**（与 §2.2 清单逐名一致），另含 8 个辅助文件（RECIPES×2 · API · CATALOG · AUDIT · PLAN-TEMPLATE · PICKER · STANDARDS）+ 根 `performance-cheatsheet.md`。取源深度：11 件读入正文（其中 4 件全文级：review-animations / improve-animations / find-animation-opportunities / prototype），4 件描述级（animation-vocabulary / ask-sonner / pick-ui-library / write-swift——皆为「未采用/待回访」判定，不依赖正文细节）。行号 = 2026-10-19 现行正文实测（design-core 为 bfbe6c6e4 后状态）。

| # | 源技能 @`2d228630` | 目标技能（design/9） | 判定 | 依据 / 余项 |
|---|---|---|---|---|
| 1 | `animate` | design-core（Step 4） | **已并入 bfbe6c6e4** | 频率门+键盘禁动 → design-core:64；缓动决策树+3 曲线（⛔ ease-in）→ :65；时长表+<300ms → :66；弹簧两式+打断保速（keyframes 归零）→ :67；press `scale(0.97)`/禁 `scale(0)`/trigger origin/`blur≤20px`/stagger 30–80ms → :68；「reduce, not remove」+ hover 门控 → :58/:60。余项：工具选型表（CSS/WAAPI/Motion）与 RECIPES 留源档未收。 |
| 2 | `animate-expo` | —（design 家族无 RN 面） | **未采用+理由** | React Native/Expo 专属栈（Reanimated worklet/线程模型/`scheduleOnRN`/haptics/120fps/press-not-hover）；design/9 无 RN/Expo 消费面。回访条件：出现 RN/Expo 工程时。 |
| 3 | `animation-performance` | design-core（Step 4 GPU 纪律） | **已并入 bfbe6c6e4** | GPU 纪律整条 → design-core:69（仅 `transform`/`opacity`；继承 CSS 变量驱动子元素=反模式；FM `x/y/scale` 简写非加速；属性降级替换表；帧预算 16.7ms@60fps / 8ms@120Hz 源 :57 实锤；`will-change` 仅实测卡顿后）。同仓 `performance-cheatsheet.md` 7 行症状表同源（blur<20px 已含于 :68）。余项：React 逐帧陷阱（源 §7）、CSS/WAAPI/rAF 选型（源 §8）、诊断工作流（Phase 1–3）等程序性内容未单列。 |
| 4 | `animation-vocabulary` | — | **未采用+理由** | 工具型反向词汇表（模糊描述→术语名的查询件），非设计流程能力；design/9 无「命名问答」消费面。若用户面出现该类查询，可低成本作 visual-taste-lab references 附录回访。 |
| 5 | `apple-design` | design-core（弹簧数值子集） | **已并入 bfbe6c6e4（部分）** | 已并：Apple response/damping 三行数值「move 1.0/0.4s · rotate 0.8/0.4s · drawer 0.8/0.3s」→ design-core:67（源 §4 表逐值）。未并（手势物理层，待回访）：速度交接（源 §5）、动量投影函数（§6）、橡皮筋边界（§9）、材质/半透明（§12）、光学字距（§15）。条件 = 设计面出现手势/拖拽或材质层次需求。 |
| 6 | `ask-sonner` | — | **未采用+理由** | React 生态库（Sonner）专属：安装/API/排障；设计家族为方法论层，无该库消费面（toast 作为模式无需整库指南）。 |
| 7 | `break-ui` | design-audit · design-core（· ui-reasoning） | **已覆盖（关注点级）+ 方法层待回访** | 状态/边界关注点在位：design-audit:64「D8: State Coverage (9 states per screen)」+ design-core:87「Edge cases covered」+ ui-reasoning:142 同句。未收（待回访）：最坏数据目录（CATALOG）、失败签名表（弹性收缩/`min-width:0`/Intl 复数与数字格式…）、Demo↔Worst 数据开关。条件 = 组件级压测/数据边界审计需求出现。 |
| 8 | `emil-design-eng` | design-core（· design-audit 评审纪律同域） | **已并入 bfbe6c6e4** | 动画决策框架（频率/缓动/时长/感知性能）与组件工艺（press `scale(0.97)`、禁 `scale(0)`、popover trigger origin、blur≤20px）为 :64–:68 骨干来源之一；非动画哲学条目（taste 训练/细节复利）属态度层，与 design 家族既有纪律同域、不重复计。 |
| 9 | `find-animation-opportunities` | design-core · design-audit | **已并入（部分）+ 待回访** | 已并：四问门的频率表（100+/day 永不动画）→ design-core:64；精确数值建议（press 0.97 / stagger / origin）→ :64–:68/:71。未收：只读「找机会」工作流（Where to Hunt 缝扫描 + 必附 Rejected candidates 段 + 输出上限 5–7）。条件 = design-audit D10 扩充「机会发现」维度时按四问门收编。 |
| 10 | `improve-animations` | design-audit · design-core | **待回访+条件** | 规则值域与 review-animations 同源（后者已并入，design-core:71）；独有 = 大仓只读审计→自包含实施计划工作流（recon/频率图、8 类审计、PLAN-TEMPLATE、并行子代理、交便宜模型执行）。条件 = motion 审计规模化 / 需要「零上下文可执行计划」形态时吸收。 |
| 11 | `mobile-native` | design-core（余项落点） | **待回访+条件** | 已先行并入最小项：hover 门控 `@media (hover:hover) and (pointer:fine)` → design-core:60（bfbe6c6e4）。余 10 症状（tap highlight/100dvh/输入缩放 16px/overscroll/touch-action/notch safe-area/user-select/theme-color/真机测试）面向移动 web/PWA。条件 = 出现移动端 web 消费面时按 symptom→fix 表整体吸收。 |
| 12 | `pick-ui-library` | — | **未采用+理由** | 快照型、opinionated 的 React 选库清单（数字/OTP/图表/命令菜单/toast/状态/样式…）；时效敏感 + 生态定向，design/9 无前端选库消费面。 |
| 13 | `prototype` | ui-direction（· design-identity 预览步） | **已覆盖（同构能力在位）** | 方向探索→对比页生成→用户定夺→选定即基线：ui-direction:84–93（`build_explorer.py` 风格对比页生成器；:13 逐字节引入 + 18/18 测试）+ :36–50（方向卡/差异检验/盲看可辨）+ :66–75（独立评审/减法）；visual-taste-lab:64–68 / design-identity:84 的 1–3 preview 流程对应「多变体+用户挑选」。差异（非缺口）：picker 交互硬件（对比页 vs 常驻浮层）与 promote/cleanup 协议未单列。 |
| 14 | `review-animations` | design-core（Step 4 Motion review） | **已并入 bfbe6c6e4** | 十标准压缩为 design-core:64–:69 各条；**14** 条 Aggressive Escalation Triggers（勘误 2026-10-19：原写 13 条；源件 `skills/review-animations/SKILL.md`@`2d228630` 实列 14 条 + `design-core:71` 实测 14 条，双证一致）与 9 步 Remedial Preference Hierarchy 逐字压缩进 :71；输出格式（`\| Before \| After \| Why \|` 表 + 分层 verdict + 显式 **Block / Approve** + `file:line`）即 :71 后半段。 |
| 15 | `write-swift` | — | **未采用+理由** | Swift 语言工艺（并发/ARC/宏/Swift Testing）；design/9 无 Swift 消费面（仓内桌面 = Tauri/Rust；iOS 面仅图标资产层）。条件回访：原生 iOS 工程立项。 |

**小结**：

- **覆盖率**：完全落地 **5/15**（已并入 4：`animate`/`animation-performance`/`emil-design-eng`/`review-animations`；已覆盖 1：`prototype`）· 部分落地 **3/15**（`apple-design`/`break-ui`/`find-animation-opportunities`——各自「已并入/已覆盖」+ 余项带回访条件）· 待回访 **2/15**（`improve-animations`/`mobile-native`）· 未采用 **5/15**（全部为栈/库/工具专属并附理由）⇒ 15/15 逐条有判定。
- **「已覆盖」实证①（prototype→ui-direction）**：`rg -n "build_explorer" plugins/skills/design/ui-direction/SKILL.md` → :13 / :24 / :84 / :86 命中——多方向+对比页选择器+独立评审为在位能力（非空话）。
- **「已覆盖」实证②（break-ui→design-audit）**：`rg -n "State Coverage \(9 states per screen\)|Edge cases covered" plugins/skills/design` → design-audit:64 + design-core:87（+ agentic-design-system:51 / ui-reasoning:142）——状态/边界覆盖面在位。
- **「已并入」实证**：`git show bfbe6c6e4`（+13/−1）落点实读 = design-core:58/:60/:64–:71（曲线 `cubic-bezier(0.23, 1, 0.32, 1)` :65、Instant-flag + Block/Approve :71 均 rg 命中）。
- **源侧与纪律**：15/15 已逐件取源复核（较 batch-12 §8-1 所记「另 11 技能未逐件取源」已补全）；未采用/待回访均附回访条件（防「以后」变「永不」）；本段只增不改、零代码与 skill 正文改动。


## 证据

- 落点：plugins/scripts/ops/nt_appicon_android.py:1
- 落点：docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md:1
- 落点：docs/architecture/five-entity/FIVE-ENTITY-DIAGRAMS.md:1
- 落点：crates/nt-neocode-rules/src/nt_neocode_markdown.rs:1
- 落点：crates/nt-core-capability-tree/src/cli.rs:1
- 落点：plugins/skills/design/design-core/SKILL.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
