# NeoCLI＋核心 完整后续任务清单（2026-10-13，总表 V3）

> **性质**：把 `NEOCLI-EVOLUTION-ROADMAP`、各 handoff、ADR、评审里的任务收敛到一张表。
> 原文档不删（历史证据），本表是唯一"当前真源"，冲突以本表为准。
> **状态图例**：✅ DONE（有验证证据）· 🚫 BLOCKED（环境锁＋解阻条件）·
> ⏸️ DEFERRED（主动延期＋理由）· ▶️ PLANNED（已设计待执行）· ❓ PROPOSED（待裁决）。
> **依据**：NTS-B10 · R-P79 · R-P42 · 新门自证规则（2026-10-12）。

---

---

> ## ⛔ 勘误（2026-10-20 12:1x–14:2x；**原判全部保留**）
>
> 本总表定稿于 2026-10-13，**多行已被 10-16～10-19 的提交关闭**，勿再按旧状态排期。
> 正典：`docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md`；
> 开放项裁决：`docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md`。
>
> | 本表行 | 原文状态 | 今日事实 |
> |---|---|---|
> | E2b（compact 执行器待设计） | ▶️ | ✅ 已落 `26528d0aa`（T3） |
> | E8（keymap bin 接线待树绿） | ▶️ | ✅ 已落 `cd5c30e75`＋`3ceae0614`（B-4） |
> | E9（trajectory 只读视图 DEFERRED） | ⏸️ | ✅ 已落 `8883d75d3`（T6） |
> | E10（多 backend P2 远景） | ❓ | ◑ 部分已落 `4e1101f21`＋`8e69e904e`；**effort 仍 open**（裁决 F4） |
> | N2（skill 消解表 loader 未动） | ▶️ | ✅ 已落 `aa0727e15`（T5） |
> | E1（session resume/manager BLOCKED） | 🚫 | 仍 BLOCKED（待 NeobotStore 稳定）；P1-1 检查点＋`/resume` 已关 `bf87103e7` |
> | §1 引用的 H1–H4 | 引用「§3」 | ⛔ **悬空指针**：§3 无 H 行 ⇒ 本表需补行或撤引用 |
> | E4-map（导入幂等映射表） | ✅ | ✅ 一致（另 `11a173f86` 关了执行段） |
> | 路线图 §2「刻意未吸 Kitty/Sixel 图像管线（零消费者）」 | 理由成立 | ⛔ 理由**已失效**：Kitty 发射 `d436c74f3`＋I4/I6 画廊已落 ⇒ 该「不吸」结论需改写 |


## 1. Claude Code CLI 吸收分析（本轮新增，机制级）

> 取源：`docs.anthropic.com/en/claude-code/hooks`＋`/skills` 全文（零克隆）。
> Claude Code 本体 proprietary，**只取公开文档的机制形状**，零逐字复制。
> 每条：机制→原文锚点→判定（新增/强化/不吸）→落点→消费者→风险。

### N1 —— hooks 生命周期＋matcher 语义 ✅ DONE（本轮落地）

| 上游机制 | 落点 |
|---|---|
| 三节律事件（per session / per turn / per tool call，30+ 事件取 10 代表） | `nt-neocode-rules/src/nt_neocode_hooks.rs`：`HookEvent::cadence` |
| matcher 三分支（全匹配／精确串含 `\|` 列表／非锚定正则） | `Matcher::classify`（判定表逐条锁死） |
| `if` 权限规则过滤（`Bash(git *)` 工具名精确＋参数 glob） | `IfRule::matches`（最小 glob，只认 `*`） |
| exit 0 无输出＝无裁决（沉默≠批准） | `HookDecision::Silent`（`blocks()` 恒 false） |
| 同 handler 多处定义只跑一次 | `dedup_handlers`（保序去重） |

判定：**新增**（neocode 零钩子基础设施，开码核实）。15 测试绿。
边界：只建模匹配与裁决语义；进程派生/HTTP/超时/异步属执行面，不在本模块。
消费者待定（见 §3 H1）。

### N2 —— skill 命名消解优先级 ❓ PROPOSED（只分析，不建模块）

上游规则（逐字）：enterprise＞personal＞project；个人 skill 替换同名 bundled
（不同名 alias 不动）；plugin skill 强制命名空间隔离。
我方基线（开码核实）：`skill_loader.rs` **零优先级消解逻辑**（`precedence|priority|override` 全空）——真缺口。
判定：**强化**（落点是既有 `skill_loader`，不是新模块——新模块无消费者即零读点）。
风险：`skill_loader.rs` 1711 行，他窗可能在动；改前先 `find -mmin`＋读调用点。
→ 任务 H2（§3）。

### N3 —— `/doctor` 清单深化 ▶️ PLANNED

上游 `/doctor` 四维：安装健康（重复安装/PATH/坏设置/版本）· 扩展vs上下文成本
（unused skills＋慢 hooks）· CLAUDE.md 审计（重复/可派生/常驻迁移）·
权限预批（auto mode＋只读预批）。
我方基线：`cmd_doctor`（`nt_neocode.rs:1474`；TTY/term/store 起步，四维只读预检已在位，见 §6 N3 注记）。
判定：**强化**（消费者 `cmd_doctor` 已存在，R-P79 天然满足）。
→ 任务 H3（§3，需树绿验 bin）。

### N4 —— `/verify` 食谱模式 ▶️ PLANNED

上游模式：跑一次→记录"什么 worked"→提交成 skill→后 runs 照食谱走
（`run-skill-generator`；失败才改文件，防 merge 冲突）。
判定：**强化**——正好是我方 `reassemble --dry-run`＋handoff 证据链缺的那块：
把"验证跑通了"沉淀为可复跑的记录，而非一次性终端输出。
落点待定（需设计，不宜拍脑袋塞进现有子命令）→ 任务 H4（§3）。

### N5 —— permission modes 映射（收敛证据，无需动作）

上游 auto/plan 双模式 ↔ 我方 E5 `Preset`：auto≈FullAccess＋Never，
plan＝Plan（`can_act` 拒 Write/Execute）。语义同构，E5 已覆盖。
**无新任务**，记一笔防重复造。

### 刻意不吸（Claude Code 部分）

| 能力 | 理由 |
|---|---|
| Subagent 前置 hooks／`context: fork` 执行语义 | 需 subagent 运行时，无挂载点 |
| HTTP/MCP/prompt/agent 五类 handler 执行面 | 需 I/O＋运行时；只取了匹配语义 |
| claude.ai sync／cloud session／Cowork | 无对应账号体系 |
| Agent Teams mailbox | 无 multi-agent 消费点（`neotrix-multi-agent` 另议，不在本表强塞） |

---

## 2. Codex 增量（收敛证据，已有知识＋本轮确认，无需深挖）

| Codex 机制 |  verdict |
|---|---|
| sandbox 默认 workspace-write | 收敛：与 dsh-TUI 一致，E5 `Standard` 已覆盖 |
| approval ask/auto | 收敛：与我方 `Approval::Ask/Never` 同构 |
| `codex exec` 非交互 | 收敛：E3 委派模式已建成（`neocode exec`→`neotrix exec`） |
| skills | 收敛：NeoTrix skills 体系存在（N2 只补消解表，不碰加载） |

**结论**：Codex 方向无新任务项；dsh-TUI＋Claude Code 已覆盖其可吸形状。
Codex app-server 协议深挖记为远景（需 fork/subagent 基础设施先行）。

---

## 2b. Twigpine/zero 吸收分析（本轮新增，1.7k★ MIT Go）

> 取源：仓库页 README 全文（零克隆）。`zero exec` 流式 JSON＋CI 退出码、
> 插件四钩子、AGENTS.md 注入上限、cron 留存——多条与 neocode 同构。

| # | 上游机制 | 判定 | 落点／状态 |
|---|---|---|---|
| Z11 | cron 留存（最新 1000＋原子尾替换＋≥1MiB 脏行跳过＋新超大拒绝） | **新增** | ✅ `nt_neocode_retention.rs`，10 测试绿（本轮） |
| — | 指令注入上限（AGENTS.md 8KiB/件，32KiB 总） | ❓ PROPOSED | 技能加载预算相关；落点待设计（先别塞进现有模块） |
| — | web_fetch SSRF 防护（拒环回/私网＋解析后拨同一地址＋代理 caveat） | ❓ PROPOSED | 属 nt_shield 域，不归 neocode；记项不建模块 |
| — | `/loop` 定时复述 | ❓ PROPOSED | 需调度器挂载点；先记项 |
| — | `zero sessions`（inspect/resume/fork/rewind/prune） | 收敛 | E1 会话管理需求侧证据＋1 |
| — | `zero verify`（探测并跑本地校验） | 收敛 | N4 食谱模式需求侧证据＋1 |
| — | `zero usage`（token＋估算成本） | 收敛 | E6 已覆盖 |
| — | `zero context`（上下文预算报告） | 收敛 | ctx 条已覆盖；"预算报告"形态记入 N3 doctor 加维 |
| — | Ctrl+X leader 键 | 收敛 | OpenCode 同形（双源确认 leader-key UX），E8 默认表已含精神 |
| — | 插件四钩子（beforeTool/afterTool/sessionStart/sessionEnd） | 收敛 | N1 的 10 事件模型已覆盖其语义；全 30+ 事件不展开 |

**结论**：Zero 方向 1 落地（Z11）＋ 3 提案（指令上限/SSRF/scheduling）＋其余收敛。
Go 实现不可直接复用，只取规则形状（NTS-B10 熔炼）。

---

## 3. 完整任务总表

### 3.1 neocode 进化（E 系列）

| # | 任务 | 状态 | 证据／解阻 |
|---|---|---|---|
| E2 | compact 规划层 | ✅ DONE（lib＋bin 规划态） | `nt_neocode_compact.rs` 10 测试绿；bin `Compact` 已建（规划态，执行器待设计，见 E2b） |
| E2b | `compact` bin 子命令 | ✅ DONE（规划态） | `Compact` 子命令接 `plan_compact` 三分支（`nt_neocode.rs:224-243,1297-1314`）；执行器待设计（输出已明示） |
| E3 | `exec` 委派 | ✅ DONE | 真机委派＋退出码透传验证，已提交 |
| E5 | permission 规则层 | ✅ DONE | `nt_neocode_permission.rs`，15 测试绿 |
| E5b | permission bin 接线 | ▶️ 部分（展示 ✅，强制 ⏳） | `permission` 子命令三档照显已在位（2026-10-15 真机验证 rc=0，且自述"只展示不执行"）；强制门待 D10 裁决后定点 |
| E6 | cost 进 status/live | ✅ DONE | 真机双路径验证，已提交 |
| E7 | `/btw` | ✅ DONE（分发＋arm） | 模型旁路显式缺席；TUI 行为待 TTY 验 |
| E8 | keymap 规则层 | ✅ DONE（lib） | 14 测试（更正：前称 15）；bin 接线待树绿 |
| E9 | trajectory | ⏸️ DEFERRED | 体量大需拆；先时间线后查询；无他窗冲突但缺排期 |
| E1/E4 | session manager＋migrate 执行 | 🚫 BLOCKED（E4 映射表部分 ✅ DONE，见下） | 待 NeobotStore 稳定（neobot crate 他窗活跃） |
| E4-map | 导入幂等映射表（first-wins＋确定性序列化） | ✅ DONE | `nt_neocode_import_map.rs`，8 测试绿；`imported_sources()` 直喂 `plan_batch` |
| E10-13 | 多 backend／插件缝／orchestrator／vim | ❓ P2 远景 | 见路线图 §P2，不排期 |

### 3.2 本轮新增（N 系列，Claude Code）

| # | 任务 | 状态 | 落点／消费者 |
|---|---|---|---|
| N1 | hooks 纯规则 | ✅ DONE | `nt_neocode_hooks.rs`，15 测试绿 |
| N2 | skill 消解表 | ▶️ 部分落地（消解纯表 ✅，loader 侧未动） | 纯消解 `nt_neocode_skill` 已建（CC-H6）；强化 `skill_loader` 侧改前仍先查他窗占用 |
| N3 | doctor 深化 | ✅ DONE（四维在位＋维度单测） | `cmd_doctor` 四维只读预检（`nt_neocode.rs`，doctor_backends 的 skills 配置 profiles 目录 算印分离＋4 维度单测＋闭环）；`2fad3a38c` |
| N4 | verify 食谱 | ▶️ PLANNED | 落点待设计；先从 reassemble/doctor 沉淀格式开始 |
| N5 | modes 映射 | ✅ 收敛（无动作） | E5 已覆盖 |

### 3.2b 本轮新增（Z 系列，Twigpine/zero）

| # | 任务 | 状态 | 落点 |
|---|---|---|---|
| Z11 | cron 留存纯规则 | ✅ DONE | `nt_neocode_retention.rs`，10 测试绿（本轮） |
| Z-props | 指令上限／SSRF／scheduling | ❓ PROPOSED×3 | 见 §2b；落点待定，不建模块 |

### 3.3 L5 合并（Phase 系列）

| Phase | 状态 |
|---|---|
| 0 边界＋16 项登记 | ✅ DONE |
| 1 Graph 比较 | ✅ DONE（均 KeepSeparate） |
| 2 MemoryOrchestrator 可归档 | ✅ DONE（登记，未删） |
| 3a crystal_state 入口 | ✅ DONE |
| 3b 插件注册面 | ✅ DONE 1/2（serve 未碰：他窗占用） |
| 3c nt_tui_app ALLOW | ▶️ DESIGN-ONLY（设计文档已写，不可验证故不动代码） |
| 4 删死代码 | ⏸️ DEFERRED（需全树绿＋all-targets 确认） |

### 3.4 门与审计（P 系列）

| 项 | 状态 |
|---|---|
| crystal-plugins `--selftest` | ✅ DONE（G1=1 G2=1 G3=1） |
| 能力树／技能审计 selftest | ⏸️ DEFERRED（文件他窗占用） |
| serve 注册点不一致（P2-1） | ⏸️ OPEN（`rg` 空，仍缺；改属他窗文件） |
| MemoryOrchestrator 同名 | ✅ 判可归档（未删，Phase 4 一并） |

### 3.5 诚实清单（WRITTEN-BLOCKED，无）

本轮结束时**无悬空未验证 bin 代码**—— E8/N1 均为 lib 侧（已绿），
bin 改动（E2b/E5b/N3）尚未写，故无 BLOCKED 项。
上一轮的 rea BLOCKED 已随验证解除（`fd66cd20b`）。

---

## 4. 本轮不做的（＋理由）

- skill_loader 改动（N2）：文件大＋他窗可能在动＋需先读全调用点——只分析不定案。
- 任何 bin 新子命令：树红时写 bin 代码＝制造新的 WRITTEN-BLOCKED，不增值。
- 第三版评审全文：格局无变化证据时不重写（本节 §1 Delta 即记录）。
- Codex 协议深挖：收敛已足，深挖需运行时先行，列远景。

---

## 5. 下一窗口第一动作（按序）

1. 跑 `cargo check -p neotrix --bin neocode`：绿 → 依次做 E2b（compact 子命令，最小）→ N3（doctor 加维复核绿）→ E5b；红 → 读错误归属，他窗的即停。
2. N2 开工前：`find skill_loader.rs -mmin -30`＋`rg` 调用点普查，两者干净才动。
3. 任何提交前：`git status` 确认无他人 WIP 混入 `--only` 路径（共享 index 教训）。

---

## 6. 审计校准（2026-10-15，只改可证伪处，语义与状态未动）

- 改名：`neocli→neocode`（`d538588fe`，2026-10-14，本篇之后）⇒ 路径/文件名/二进制名批量更正（`nt-neocode-rules/`、`nt_neocode_*`、`--bin neocode`）。
- N3 实质漂移：`cmd_doctor` 已含四维只读预检（`nt_neocode.rs:1474-1493`，doctor_backends 的 skills 配置 profiles 目录＋bin 内单测，均已提交，非 WIP）⇒ 状态改为"收尾待复核绿"，`cmd_doctor` 行号 `811-824` 作废（改 `1474`）。
- N2 判据已过时半条："不新建模块"被上游 skills 消解表倒逼为纯消解表 `nt_neocode_skill`（有单测有提交，见 EXEC-PLAN §5 CC-H6；解析仍在 `skill_loader`，不违"强化既有"本意）⇒ N2 改"部分落地"，`skill_loader` 改造前仍先查占用。
