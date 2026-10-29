# 吸收记录：replica-skill（Jakeschincariol/replica-skill）—— 技能自带工具 / 功能对等分 口径对标

> 日期：2026-10-21　窗口：neobot 真窗窗（子窗 · 只写本记录，未改任何代码）
> 依据：`docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（URL-only 入参 / 熔炼化为已有 / 记录真伪是唯一硬停）
> 关系：与同目录 `ABSORPTION-COPILOTKIT-2026-10-21.md`（治理面 / MCP 逐工具授权）**不重叠** —— 那份管插件与 MCP 的治理，本份管「技能是什么」与「就绪度怎么量」。

## 0. 来源与许可（核法：raw.githubusercontent.com 主路径，⛔ 不用 API）

| 仓 | 许可 | 核验路径 | 结论 |
|---|---|---|---|
| Jakeschincariol/replica-skill | **MIT**（"Copyright (c) 2026 Jake Schincariol"） | `raw.githubusercontent.com/Jakeschincariol/replica-skill/main/LICENSE`（200，MIT 全文） | 可吸收 |

**义务**（MIT 原文的 "The above copyright notice ... shall be included in all copies or substantial portions"）：

- 保留版权声明与许可文本 ⇒ 若将来**逐字搬运**它的代码（如 `replica-diff/parity.py`、`replica-diff/imgdiff.py`），必须附 MIT 版权声明与许可全文。
- 本记录只取**方法口径**（矩阵列名、权重、排除规则、输出形态），**不取逐字代码** ⇒ 触发义务与否取决于是否复制代码；**一旦复制即须署名**（署名写法建议：源文件头加 "Derived from Jakeschincariol/replica-skill (MIT), Copyright (c) 2026 Jake Schincariol"）。
- 同作者姊妹仓（README 末尾 "Credit" 段自述）：`arena-skill` / `x-agent-skill` / `linkedin-agent-skill` / `instagram-agent-skill` —— 本记录不展开，未逐个核许可。

### 0.1 证据等级声明（诚实边界）

本记录的每一条判断分两类，**不混写**：

- **我方实测** —— 读了我方代码，结论带**文件路径 + 函数名/段名**，可当判据。涉及
  `crates/neotrix-neobot/src/nt_skills.rs`、`crates/neotrix-neobot/src/nt_plugins.rs`、
  `crates/neotrix-neobot/src/nt_assembly_audit.rs`、`crates/neotrix-neobot/src/bin/neobot.rs`、
  `crates/neotrix-types/src/nt_skill_frontmatter.rs`、`crates/neotrix-gateway/src/skill_registry.rs`、
  `neotrix-core/src/l5_cognition/consciousness_core/dispatch/nt_dispatch_entity.rs`。
- **对方自述** —— 对方 README / SKILL.md / 源码 docstring 的原文，引用时**标出处章节**，不当既成事实。
  本轮读到的对方原文只有三处：`README.md`、`replica-diff/SKILL.md`、`replica-diff/parity.py`（模块 docstring 与实现）。
  **其余十份 SKILL.md、其余五个工具、`tests/` 均未逐个读**（见 §6 未证实清单）。

我方实测里还有一类**中间档**：**静态读码推导**（读代码推出结论，但未跑 Rust 单测复现）—— 本记录用
「我方实测（静态读码推导）」标出，并在 §5 给出使其可证伪的夹具判据。

## 1. 它是什么

**一句话（对方自述，README 首段）**：「Eleven Claude skills that clone any app. Free, MIT, no signup, no API key, nothing to connect.」

**形态**：一个**克隆工厂**流水线 —— 十一个技能按固定顺序接力，每个技能读上一个技能写在项目 `replica/` 目录里的文件：

```
recon -> architect -> design -> build -> backend -> test -> diff -> entrepreneur -> brand -> launch -> deploy
```

**十一件（对方自述，README "The eleven" 表）**：

| 技能 | 做什么 |
|---|---|
| `/replica-recon` | 逆向拆解目标应用：界面、流程、组件、数据模型（来源限公开页/截图/商店页/你自己的账号） |
| `/replica-architect` | 规划技术栈、库表结构与 API |
| `/replica-design` | 重建设计系统（颜色、字阶、间距、组件），以 token 形式落盘 |
| `/replica-build` | 按 recon map 逐屏重建应用 |
| `/replica-backend` | 认证、数据库、支付与集成 |
| `/replica-test` | 逐流程走查并测缺陷 |
| `/replica-diff` | 对比克隆品与原版：给**对等分**与缺失清单 |
| `/replica-entrepreneur` | 读真实差评（App Store / G2 / Capterra / Reddit）并转成改进点与定位角度 |
| `/replica-brand` | 改名换品牌（附商标与域名待办清单） |
| `/replica-launch` | 落地页、定价、应用商店上架文案 |
| `/replica-deploy` | 上线到自有域名（跑完 preflight 才发） |

**工具与依赖（对方自述，README "The tools" 段）**：六个**标准库 Python** 工具，"None touch the network"；
要求 **Python 3.8+**，**无需 pip install 任何东西**：

| 工具 | 作用 |
|---|---|
| `replica-diff/imgdiff.py` | 截图布局差异（边缘图，**故意忽略颜色**）；`--json` 出机读结果 |
| `replica-diff/parity.py` | 功能对等分 + 缺失清单；`--visual` 吃 imgdiff 的 json；`--markdown`；`--fail-under <阈值>` 出退出码 |
| `replica-entrepreneur/reviews.py` | 差评聚类排序（每条保留链接） |
| `replica-design/contrast.py` | token 的 WCAG 对比度检查 |
| `replica-brand/sweep.py` | 扫出原品牌残留（名字、域名、颜色，含 `OriginalAppEmbed` 这类标识符内嵌） |
| `replica-launch/listing.py` | 应用商店字数限制、标题排名关键词、copycat 检查 |

**文件布局（对方自述，README "Files" 段）**：每个技能目录一个 `SKILL.md` + 产物
（`replica-recon/` 有 `recon-map.md`、`features.csv`；`replica-design/` 有 `tokens.json`、`contrast.py`；
`replica-test/` 有 `test-plan.md`、`bug-report.md`、`e2e.example.spec.ts`；`replica-diff/` 有 `imgdiff.py`、`parity.py`；
`replica-entrepreneur/` 有 `reviews.py`、`themes.json`；`replica-brand/` 有 `sweep.py`；
`replica-launch/` 有 `listing.py`、`listing.example.json`；`replica-deploy/` 有 `preflight.md`；另有 `tests/`）。

**三条贯穿全篇的纪律（对方自述，README "Fine print" 段）**：

1. 只重建**功能与流程**，clean-room —— 不复制对方源码、logo、商标、文案、私有 API；只读**允许读**的东西（公开页 + 你自己的账号），不绕登录、不越付费墙；条款禁止做竞品就照办并只用公开信息。
2. 上线前**必先改名换色换标** —— `/replica-deploy` 的清扫不干净就不发。
3. **不编造** —— Entrepreneur 每条主张带链接与样本量；差评少于三条或单一来源标为"薄样本"；对等分给真数字不靠感觉，不保证"完美克隆"。

## 2. 对标表（逐项：对方做法 ｜ 我方现状 ｜ 差距/已有）

| # | replica-skill 的做法 | neobot 现状（我方实测，带文件路径） | 差距 / 已有 |
|---|---|---|---|
| 1 | **技能 = 说明书 + 自带可执行工具 + 产物**，三者同目录 | `crates/neotrix-neobot/src/nt_skills.rs` 段头自述：技能**只给模型提供指令参考（prompt 上下文）**，**不扩展能力面** —— 模型能调的依然只有网关后的 6 个工具 | **真差距（本记录的一句话结论）**：我方技能是「纯说明书」，装不上自己带的可执行工具 |
| 2 | 技能包 = 一个目录（`SKILL.md` + 工具 + 产物） | `nt_skills.rs` 的 `install_skill`：目录校验 → `copy_dir` → 索引行；`copy_dir` **递归拷贝全部文件**（符号链接跳过） | **文件面已有**：`.py` 工具会**被原样拷进** `data_dir/skills/<name>/`（缺的只是"能不能跑"） |
| 3 | 产物落在项目 `replica/`，**技能之间互相读对方的文件** | `nt_skills.rs` **不建模产物**：技能解析只取 `name` + `description`；`skills_context_line` 只列"名（一句话）"；无任何产物路径概念 | **真差距**：我方技能之间**没有**交接面 |
| 4 | 功能对等度量：**功能矩阵 → 加权就绪度分 → 缺失清单 → 退出码阈值** | `crates/neotrix-neobot/src/nt_assembly_audit.rs`：启动期四维审计（surfaces / contracts / capabilities / channels），每维是**布尔 `complete`** + 缺口列表（含反向缺口 `configured_absent`） | **部分已有**：布尔"齐不齐"已有；**缺「加权分 + 最弱区域 + 建造顺序」这一层**（详见 §4） |
| 5 | 视觉对等：同视口（1440x900 / 390x844）+ 同状态截图 → 结构分（**故意忽略颜色**） | 我方无"像素/布局对等"产品面（我方产物是本机 agent，不是克隆品） | **不追**（详见 §3.3） |
| 6 | 验收门：`--fail-under <阈值>` ⇒ 退出码；**must 未完成即"不可发布"** | 本仓门纪律已有等价机制（退出码 0/1/2 + `--selftest` 死/活两态，见 `AGENTS.md`「新门必须先证明自己会失败」；`plugins/scripts/ops/nt_neobot_e2e_run.py` 的退出码表 0/1/2/3 与 `--json` 摘要行） | **门机制已有**；缺的是"就绪度分 ⇒ 阈值"这一层（§4） |
| 7 | 矩阵诚实语义：`skip` 行与 `original=no` 行（自己加的功能）**不计入分**，单列 | 我方无对等机制 | **可抄的方法**（§4 采纳为口径） |
| 8 | 品牌清扫：上线前扫原品牌残留（含标识符内嵌），**不干净就阻止发布** | `nt_plugins.rs` 的 quarantine（`plugins/<stem>.json` ⇄ `plugins/disabled/<stem>.json`）＝「坏插件隔离」；无"发布前清扫" | **形态已有**（隔离），**语义不同**（隔离 ≠ 发布闸） |
| 9 | 合规护栏内置：只读公开页/自有账号；条款禁止则停；上线前查商标/条款/必要时问律师 | 我方无此类（我方不做竞品拆解/上架） | **不追**（主体域不同） |
| 10 | 评价不编造：每条主张带链接与样本量，薄样本标注 | 我方证据纪律同向（`AGENTS.md`「裸 grep 命中不构成证据」、NTS-B10「记录真伪是唯一硬停」） | **已有（同向）**，无需搬 |
| 11 | 技能用 **Claude 式 frontmatter**（`name:` + `description:`，且 `description: >-` 折叠标量多行） | 我方**两套** frontmatter 解析：`nt_skills.rs` 的 `parse_frontmatter`（缩进行跳过）与 `crates/neotrix-types/src/nt_skill_frontmatter.rs` 的 `parse_skill_md`（续行被当未知键塞进 `metadata`）—— **两者都只取同一行的值** | **真差距**：我方实测（静态读码推导）—— `description: >-` 会被读成字面量 `">-"`，即**Claude 格式技能的描述静默退化**（详见 §3.2 G-4） |
| 12 | 安装形态三选一：Claude 内「install skill」/ Claude Code 插件市场（装后带命名空间前缀）/ 直接复制 `replica-*` 目录 | `nt_skills.rs` 的 `install_skill`（本地目录 → skills 根；拒无 `SKILL.md`、拒重名、拒自装自）；`crates/neotrix-neobot/src/bin/neobot.rs` 的 `neobot skill list/install/show` | **已有**：我方安装面**能吃下**它的目录形态（`replica-diff` 这类名字可过 `read_skill` 的名字校验）；差的是"装完能不能用"（行 1/3/11） |
| 13 | 技能间"互读文件"的文件级真源即项目目录 | `crates/neotrix-gateway/src/skill_registry.rs`：另一套技能面（发现 + 激活），`Skill` **带 `content`（正文 markdown）与 `supporting_files`**；存在调用点：`neotrix-core/src/l5_cognition/consciousness_core/dispatch/nt_dispatch_entity.rs` 的 `skill_registry.match_trigger(query)` | **已有（另一域）**：仓库里**已经有**「技能 = 说明书 + 附件文件 + 触发激活」这套面（意识/网关域）；**未证实**其生产链是否贯通，且它**不执行**技能自带代码 |

### 2.1 两条我方实测里最硬的事实（值得协调者单独知道）

**（甲）我方技能正文没有出口。** `nt_skills.rs` 的 `read_skill` 只抽 `name`/`description`；
`skills_context_line` 只输出"名（一句话）"；`bin/neobot.rs` 的 `cmd_skill_show` 只打印 `name` / `path` / `desc`
—— **没有一处把 `SKILL.md` 正文交给模型**。而 `nt_skills.rs` 段头与 `skills_for_config` 的文案都写着
「细则用 bash 跑 `neobot skill show <名>` 取，不要臆造用法」—— **该文案与实现对不上**（它不吐正文）。
⇒ 一句话：**我方的"说明书"目前只有说明书的一行摘要**。

**（乙）技能目录里的 `.py` 不会被执行，但也不会被读。** `nt_skills.rs` 段头明写"模型能调的依然只有网关后的 6 个工具"，
`nt_http_engine.rs` 的系统提示同样写着"技能只是指令参考，不扩展能力" ⇒ 执行面被**有意封住**（这是设计，不是缺陷）。
但 `nt_skills.rs` 段头同时说明"模型读不到 `data_dir`（workspace jail）"，而 skills 根是 `data_dir/skills/`，
生产默认下工作区是 `data_dir/workspace/`（`crates/neotrix-neobot/src/nt_config.rs` 的 `data_dir` / `workspace_dir` 默认值）
⇒ skills 根是工作区的**兄弟目录** ⇒ 技能目录里的正文与工具**都在 jail 外**。
⇒ 结论：**"装得上"与"用得上"之间隔了两道**：① 没有执行授权（设计如此）；② 没有正文/工具的受控读点（**真差距**）。

## 3. 决策（三档）

**主体结论：主体不吸收。** 主体域不同 —— 它是**克隆工厂**（竞品拆解 → 重建 → 品牌 → 上架 → 部署），
我方是**本机 agent**（助手 + 工具网关 + 桌面）。十一个技能里没有一个能落在 neobot 的产品形态上。
按 NTS-B10「化为已有」：**方法口径落到已有节点（就绪度自评 + 插件治理面），主体形态不追。**

### 3.1 ① 直接可熔炼且本轮已落地

**本轮无代码落地，只有文档化。** 本子窗的约束是只写这一份记录、不碰任何 `.rs`/`.py`/`.yml`，
且 §3.2 的四项治理口径（G-1 技能自带工具的授权 · G-2 正文出口 · G-3 产物工作区 · G-4 折叠标量）
**必须先有人裁决**，未裁决就接线等于把"已装技能可执行任意代码"这条口子先开了再补规则 ⇒ 本轮刻意**不落代码**。
下列三项属于「口径已可直接落到已有节点」，落地动作留给协调者登记 TODO 后由实施窗做：

- `features.csv` 的**列口径与计分口径**（§4）⇒ 落点 `nt_assembly_audit.rs` 旁的就绪度自评，不另起树。
- 「技能自带工具 ⇒ 走插件 manifest 通道」这一**方向** ⇒ 落点 `nt_plugins.rs` 已有的 `PluginManifest` / 默认 deny / `ProcessAuthority` / `input_schema` 强制 / quarantine 五件套。
- 「clone 只重建功能与流程、不重建内容」⇒ 我方技能面天然如此（纯说明书），**已是**。

### 3.2 ② 值得抄机制，但需要治理决策（先裁决，再接线）

| # | 待裁决项 | 为什么必须先裁决 | 我方已有的落点（不新造） |
|---|---|---|---|
| **G-1** | **已安装技能能否执行随包代码？** | 对方模型的技能 = 说明书 + 可执行工具 ⇒ 照搬即等于**允许任意已装技能在宿主机上跑任意代码**。我方现状是**有意封死**的（"技能只是指令参考，不扩展能力"）⇒ 这不是加功能，是**改一条安全边界** | `nt_plugins.rs`：manifest 驱动 + **默认 deny** + `ProcessAuthority` 声明（未声明 = fail-closed）+ `input_schema` 校验**在起子进程之前** + `plugins/disabled/` 隔离区 ⇒ 建议口径：**技能目录里的 `.py`/`.sh` 不自动获得执行权**；要用就逐个登记成 plugin manifest，走既有五件套 |
| **G-2** | **技能正文要不要进模型上下文？** | 现况：正文没有出口（§2.1 甲）⇒ 技能只能当"一行摘要"，装了等于没装（除了占位）。两条路：① 正文按需注入 prompt（受上下文预算约束，且引入注入面）② 给模型一个**受限读命令**（只读 skills 根内文件、有长度上限） | `nt_skills.rs` + `bin/neobot.rs` 的 `cmd_skill_show`（现只印 name/path/desc）⇒ 要么给它加"读正文"形态，要么换别的形状 |
| **G-3** | **产物落在哪、技能怎么互读？** | 对方靠项目里的 `replica/` 目录让技能接力；我方 workspace 是 `data_dir/workspace/`，skills 在 `data_dir/skills/` ⇒ 产物工作区的位置、读写边界、是否允许技能写产物，都要定 | `nt_tool_exec.rs` 的 `jail_ok`（工作区 jail）+ `nt_policy`（词法级路径判定）⇒ 边界机制已有，缺的是"产物区"这个概念 |
| **G-4** | **frontmatter 折叠标量怎么办？** | `description: >-` 在我方两套解析器下都读成字面量 `">-"` ⇒ **静默退化**（装得上、描述是垃圾）。要么加 `>-`/`|` 支持，要么**在安装期就明确报错**——不许静默装成半残 | `crates/neotrix-types/src/nt_skill_frontmatter.rs`（唯一实现收口点，模块头已写"两套手写解析器应收至一处"）⇒ 建议 neobot 改调它，并在安装期对"描述读不出"显式拒 |

### 3.3 ③ 明确不追（写清理由，免得下一窗当成缺陷去追）

- **十一个技能的主体内容**（recon / architect / design / build / backend / test / entrepreneur / brand / launch / deploy）——
  理由：产品形态不同（克隆工厂 vs 本机 agent），且其中多数带**外部数据源依赖**（商店页/差评站/商标库），我方无此需求。
- **`imgdiff.py` 视觉对等（截图布局分）** —— 理由：我方没有"与原版做像素/布局对等"的产品需求；且它的对等定义高度耦合"两个同功能应用"。
- **`reviews.py` 差评聚合 / `listing.py` 上架检查 / `sweep.py` 品牌清扫** 作为**产品功能** ——
  理由：我方不做应用分发与品牌化；`sweep.py` 的"发布闸"语义若日后要留，落点是我方自己的发布/交付面（§4 的就绪度门），不是照搬。
- **Claude Code 插件市场安装路径**（`/plugin marketplace add` + 命名空间前缀）——
  理由：那是 Claude Code 的宿主能力，我方不需要兼容它的市场协议；我方 `neobot skill install` 已能吃目录形态（对标表行 12）。
- **把对方的 `parity.py` 代码直接搬过来** —— 理由：方法口径已足够（§4），逐字搬运会引入 MIT 署名义务与一份**平行实现**（本仓纪律：宁可强化已有节点，不造第二套判据）。

## 4. 可复用的方法：拿它的矩阵口径给 **neobot 自己**打就绪度分（方案，本轮不实现）

**来源**（对方自述 + 我方实测）：`replica-diff/parity.py` 的模块 docstring 与 `score()` 实现。
**采纳方式**：只取**口径**（列、权重、排除规则、输出形态、阈值语义），**不取代码** ⇒ 无 MIT 署名义务（若将来复制代码则必须署名，见 §0）。

### 4.1 口径映射（对方列 → 我方语义）

| 对方列 / 规则 | 我方语义（自评 neobot 桌面就绪度） |
|---|---|
| `feature` | 一条能力/一个可交付项（如"审批面板能显示待批项"） |
| `area` | 区域（我方建议：对话 / 审批 / 本轮文件 / 设置 / 工具网关 / 技能面 / 插件面 / 桌面壳） |
| `priority`（must 3 / should 2 / could 1；P0/P1/P2 等价） | 同左：must＝承诺范围内不可缺；should＝重要；could＝锦上添花 |
| `original`（yes/no） | **复用为「该项是否属于本产品承诺范围」**：yes＝承诺内（计入分）；no＝超出范围（**不计入分**，单列"你额外做的"） |
| `clone`（yes/partial/no/skip） | **复用为「我方实现状态」**：yes＝已达成且有证据；partial＝部分达成（**必须带 notes 写清差在哪**）；no＝未做；skip＝**有意排除**（须写理由） |
| `notes` | 证据指针（哪道门 / 哪个提交 / 哪条 e2e 断言） |
| 计分：yes=1.0、done=1.0、partial=**0.5**、no=0.0、空=0.0、todo=0.0 | 同左（`parity.py` 的 `CREDIT` 表原文） |
| 权重：must 3 / should 2 / could 1 | 同左（`WEIGHT` 表原文） |
| **排除**：`skip` 行与 `original=no` 行**不计入分**，单独列出 | 同左 —— 这是口径里最值钱的一条：**"我有意不做的"与"我额外做的"都不该拉低就绪度分** |
| 非法值 | 对方把非法 `priority` 当 could、非法 `clone` 当 no，并**单列 problems 清单**（"Fix in the matrix"）⇒ 我方照抄：**矩阵自身的错误要显形，不能被默认值悄悄吞掉** |

### 4.2 数据源（我方现有，**不新建采集机制**）

- `TODO.yml` —— 唯一任务数据源（蜕皮制）⇒ 每个**未完成项**天然是一行矩阵（`feature`＝标题、`area`＝领域、`priority`＝条目的 priority、`clone`＝pending/in_progress ⇒ no/partial）。
- 桌面 e2e 现状 —— `plugins/scripts/ops/nt_neobot_e2e_run.py`（退出码 0/1/2/3 + `--json` 摘要行 `NT_E2E_JSON`）与 `plugins/scripts/ops/neobot_gui_e2e.sh`（逐项 ok/bad，**用 AX 树而非截图**，且"测不了"必须显式报错）⇒ 提供 `clone` 列的**证据**。
- 装配审计 —— `crates/neotrix-neobot/src/nt_assembly_audit.rs` 的四维（surfaces / contracts / capabilities / channels）⇒ 提供 `area` 切分与 `clone` 列的机器判据。

### 4.3 建议做法（**不实现**，只写清做法与判据）

1. **矩阵文件**：一版 CSV（沿用对方列名，便于对照），放 `docs/architecture/` 下或 data_dir 内（裁决时定）。
2. **生成器**：Python stdlib（遵 `ADR-RUST-PYTHON-SEAM` §3：`nt_` 前缀 + `--selftest` + 退出码 0/1/2），
   输出：总分（0–100）、各区域**从最弱开始**、缺失清单**按建造顺序**（权重降序 → partial 先于 no）、skip/extras 单列、problems 清单。
3. **阈值 ⇒ 退出码**：`--fail-under <N>` 等价；且 **must 未完成 ⇒ 判"不可交付"**（不是"平均分还行"）。
4. **与既有门的关系**：与 `nt_assembly_audit` 的**布尔 complete 并存不替代**（布尔＝"齐不齐"，加权＝"多齐、差在哪、先修哪个"）。
5. **纪律**（本仓硬规，抄机制时一并抄）：门必须**能失败** ⇒ 配 `--selftest` 死/活两态；门记录必须带**核实时间戳**；数字只信干净检出。

### 4.4 判据（机证口径，供实施窗用）

- 死态：矩阵里有一行 `must` + `clone=no` ⇒ 门 **rc≠0** 且输出**点名该行**。
- 活态：全 `yes` ⇒ **rc=0**。
- 排除语义变异探针：把一行 `skip` 改成计入分 ⇒ 分数**必须变化** ⇒ 若不变，说明排除规则没生效（探针转红）。
- 排序语义：构造两个分不同的 area ⇒ 输出顺序**从最弱开始**（断言顺序，不只断言集合）。

### 4.5 与「能力清单/canary」的关系（**不越界**）

我方仓里已有能力清单与 canary 语义，与 `parity.py` 的"矩阵 → 分 → 清单"**可对位**，
但 **`nt_capability_canary.rs` 与 `crates/nt-core-capability-tree/` 此刻是别的窗口在途 WIP** ——
本轮**未读、未改、不下结论**；该自评面的具体落点（挂在 `nt_assembly_audit` 旁、还是挂能力树）**待该窗口收口后再核**，
避免造第二套判据。

## 5. TODO 登记建议（供协调者登记进 `TODO.yml`；本轮⛔ 未改 `TODO.yml`）

> 字段沿用本仓现状：`id` / `title` / `status` / `priority` / `created` / `updated` / `evidence`（完成定义与判据写在 `evidence` 内，与现有条目同形）。

### 5.1 `neobot-skill-bundled-tools`

- **title**：技能自带工具的治理口径 —— 裁决「已装技能能否执行随包代码」并定落点（建议：技能目录里的脚本不自动获得执行权，要用则逐个登记为 plugin manifest）
- **status**：pending　**priority**：medium　**created/updated**：'2026-10-21'
- **evidence**：本记录 `docs/architecture/absorption/ABSORPTION-REPLICA-SKILL-2026-10-21.md` §3.2 G-1。
  **我方实测**：对方（`replica-skill`）的技能 = 说明书 + 自带标准库 Python 工具（`replica-diff/parity.py` 等六件，`README.md` "The tools" 段自述）；
  我方 `crates/neotrix-neobot/src/nt_skills.rs` 段头明写技能"**不扩展能力面**"，`crates/neotrix-neobot/src/nt_plugins.rs` 才是扩展能力面的那套（manifest 驱动、默认 deny）。
  ⇒ 差距不是"缺功能"，是**安全边界待裁决**：照搬即等于允许任意已装技能在宿主机跑任意代码。
  **完成定义**：① 裁决落成 ADR/文档：技能包内脚本**不自动获得执行权**，执行须逐个登记为 `PluginManifest`（`nt_plugins.rs`），沿用默认 deny + `ProcessAuthority` 声明 + `input_schema` 强制 + `plugins/disabled/` 隔离四件套；
  ② **判据（机证）**：装一个含 `evil.py` 的技能目录 ⇒ `neobot skill list` 可见该技能，但 (a) 模型工具面**没有**指向该 `.py` 的工具；(b) 一次完整 agent run 后审计行里该脚本**零执行痕迹**；
  ③ **变异探针**：把对应 manifest 从 plugins 目录移出 ⇒ ②(b) 的判据必须**变红**（证明该判据不是恒绿）；
  ④ 裁决文本进 `docs/standards/` 或 ADR 索引。**勿删理由**：这是"技能"与"插件"两条边界唯一的成文裁决点。

### 5.2 `neobot-skill-body-readout`

- **title**：技能正文出口 —— 让模型能按需读到 `SKILL.md` 正文（现况：neobot 技能面只给"名 + 一句话"，正文无出口）
- **status**：pending　**priority**：medium　**created/updated**：'2026-10-21'
- **evidence**：本记录 §2.1（甲）。
  **我方实测**：`crates/neotrix-neobot/src/nt_skills.rs` 的 `read_skill` 只抽 `name`/`description`；`skills_context_line` 只输出"名（一句话）"；
  `crates/neotrix-neobot/src/bin/neobot.rs` 的 `cmd_skill_show` 只打印 `name` / `path` / `desc` ⇒ **`SKILL.md` 正文没有任何出口**；
  而 `nt_skills.rs` 段头与 `skills_for_config` 的文案都写着"细则用 bash 跑 `neobot skill show <名>` 取" ⇒ **文案与实现对不上**。
  ⇒ 技能目前只能占一行摘要，等于"装了但没用"。
  **完成定义**：① 裁决正文形态：按需注入 prompt（受预算约束）**或** 受限读命令（只读 skills 根内文件 + 长度上限）；
  ② 若走命令：越界路径（`../`、绝对路径）必须被拒，且长度超限要显式截断标注（不许静默截）；
  ③ **判据（机证）**：装一个正文含独特标记串的技能 ⇒ 一轮 agent run 内模型能引用该标记串（轨迹可查）；越界路径被拒且有可读原因；
  ④ **变异探针**：把正文出口摘掉 ⇒ ③ 必须变红。**附带**：同时修掉"文案承诺有出口、实际没有"的落差（文案要么改、要么实现跟上，二选一）。

### 5.3 `neobot-skill-frontmatter-blockscalar`

- **title**：SKILL.md frontmatter 折叠标量 —— 两套解析器都不认 `description: >-`，Claude 格式技能的描述会静默退化成字面量 `">-"`
- **status**：pending　**priority**：medium　**created/updated**：'2026-10-21'
- **evidence**：本记录对标表行 11 与 §3.2 G-4。
  **我方实测（静态读码推导，未跑 Rust 单测）**：`crates/neotrix-neobot/src/nt_skills.rs` 的 `parse_frontmatter`（缩进行被跳过）与
  `crates/neotrix-types/src/nt_skill_frontmatter.rs` 的 `parse_skill_md`（续行被当未知键塞进 `metadata`）**都只取同一行的值** ⇒
  对方 `replica-diff/SKILL.md` 那种 `description: >-` 写法会读成 `">-"` ⇒ **装得上、描述是垃圾（静默退化）**。
  **完成定义**：① 唯一实现收口到 `crates/neotrix-types/src/nt_skill_frontmatter.rs`（其模块头已写明"两套手写解析器应收至一处"），neobot 侧改调它；
  ② 支持 `>-` / `|` 折叠标量，**或**在安装期对"描述读不出"**显式拒**（不许静默装成半残）；
  ③ **判据（机证）**：夹具 `SKILL.md` 用 `description: >-` + 多行正文 ⇒ 读出的 description 含多行正文且**不含** `">-"`；
  ④ `--selftest` 死/活两态（一个折叠标量夹具 + 一个普通 `key: value` 夹具）。

### 5.4 `neobot-readiness-parity-gate`

- **title**：桌面就绪度自评门 —— 用功能矩阵口径（加权分 + 最弱区域 + 建造顺序缺失清单 + must 未完成即红）给 neobot 自己打分
- **status**：pending　**priority**：low　**created/updated**：'2026-10-21'
- **evidence**：本记录 §4。
  方法口径来源：`replica-diff/parity.py`（MIT，**只取口径不取代码**；若将来复制代码必须署名，见 §0）。
  我方已有：`crates/neotrix-neobot/src/nt_assembly_audit.rs`（四维布尔 complete + 缺口列表）、`TODO.yml`（未完成项天然是矩阵行）、
  `plugins/scripts/ops/nt_neobot_e2e_run.py` / `neobot_gui_e2e.sh`（桌面 e2e 现状，提供 `clone` 列证据）。
  **完成定义**：① 矩阵 CSV + 生成器（Python stdlib，`nt_` 前缀 + `--selftest` + 退出码 0/1/2，遵 `ADR-RUST-PYTHON-SEAM` §3）；
  ② 输出：总分 + 各区域从最弱开始 + 缺失按建造顺序 + skip/extras 单列 + problems（矩阵自身错误）清单；
  ③ **判据（机证）**：死态（一行 must=no ⇒ rc≠0 且点名该行）／活态（全 yes ⇒ rc=0）／**变异探针**（skip 行改计入分 ⇒ 分数必须变化，否则门红）；
  ④ 与 `nt_assembly_audit` 的布尔 complete **并存不替代**；
  ⑤ **落点待定**：不与 `nt_capability_canary.rs` / `crates/nt-core-capability-tree/`（此刻为他窗在途 WIP）重复建树 ⇒ 该窗口收口后再定挂点。

> **可裁剪**：若协调者认为条目偏多，可把 5.3 并入 5.2（都是"技能面读不出东西"），把 5.4 的优先级提到 medium。

## 6. 未证实清单（本轮**没有**核实，不得当事实引用）

| # | 未证实的点 | 现状 |
|---|---|---|
| 1 | **是否依赖付费或外部服务** | 对方自述 "Free, MIT, no signup, no API key, nothing to connect" 且"六个工具全标准库、不碰网络"（README 首段与 "The tools" 段）。**我方实测只覆盖 `parity.py` 一个工具**（`import argparse, csv, json, sys`，纯标准库、无网络调用）；`imgdiff.py` / `reviews.py` / `contrast.py` / `sweep.py` / `listing.py` **未逐个读** ⇒ 其余五个工具与十个 SKILL.md 内是否引用外部服务，**未证实** |
| 2 | **`tests/` 覆盖强度** | README 只给了 `python3 -m unittest discover -s tests -v` 一行命令；**我未逐个读测试文件、未运行** ⇒ 覆盖强度与「测试是否真能失败」**未证实** |
| 3 | **Claude Code 插件市场的具体行为**（`/plugin marketplace add`、装后命令带命名空间前缀 `/replica-skill:replica-recon`） | 仅 README "Install" 段**自述**，我**未实测**（我方不依赖 Claude Code） |
| 4 | **上游 README 自身不一致**：`replica-recon` 的产物名，"Files" 段写 `recon-map.md`，"How to use it" 段写 `replica/recon.md` | 两者**以哪个为准未证实** ⇒ 引用其产物名时只写"README 两处不一致" |
| 5 | **十个 SKILL.md 的正文** | 本轮只读了 `replica-diff/SKILL.md` 一份；其余十份未读 ⇒ 其"产物/工具"描述仅来自 README 的 "Files" 段 |
| 6 | **我方技能正文的其它可能出口** | §2.1（甲）的结论限于「neobot 技能面内无正文出口」；模型是否能经别的路径（工具越界读绝对路径等）读到正文，**未实测**（`nt_skills.rs` 段头自述模型读不到 data_dir，`nt_tool_exec.rs` 有工作区 jail，但我未逐行复核全部读路径） |
| 7 | **我方 gateway 技能面的生产链是否贯通** | 只证实**存在调用点**（`neotrix-core/src/l5_cognition/consciousness_core/dispatch/nt_dispatch_entity.rs` 的 `match_trigger`）；其上游是否真被生产调用，**未证实**（按 R-GRAN：不以单条 grep 命中支撑"已接线"这类整体断言） |

## 7. 收尾

- **本轮落地**：**无代码落地，只有文档化**（本子窗只写本记录，未改任何 `.rs`/`.py`/`.yml`，未 `git add`/`git commit`）。
- **主体结论**：主体域不同 ⇒ **主体不吸收**；方法口径（矩阵计分 + 排除语义 + 阈值退出码）落到已有节点（`nt_assembly_audit` 旁就绪度自评、`nt_plugins.rs` 插件通道）；四个待办建议见 §5。
- **待协调者裁决**（本记录不能替人定）：G-1 技能自带工具的授权口径、G-2 正文出口形态、G-3 产物工作区位置与边界、G-4 折叠标量是支持还是拒绝安装。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
