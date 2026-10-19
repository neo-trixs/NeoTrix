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
- **判定**：**强化候选（对照表级）** —— 逐条映射到 design 家族目标技能后再谈并入。
- **动作**：TODO `motion-taste-merge`。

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
- **动作**：TODO `decision-provenance-map`（窄化为边型/先例检索增量对照）。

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
