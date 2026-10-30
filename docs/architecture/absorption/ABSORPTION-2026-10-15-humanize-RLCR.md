# ABSORPTION — PolyArch/humanize（RLCR 开发循环，2026-10-15 补源）

> URL-only 熔炼（NTS-B10）。零克隆：GitHub HTML + raw + `docs/usage.md`/`docs/bitlesson.md` 全文。
> 本源为八源批次（`ABSORPTION-BATCH-2026-10-15-EIGHT-SOURCES.md`）之后的同日补源，独立落账，不改已暂存批次文件。

## §0 信号初筛（只记录，不否决）

`PolyArch/humanize`｜1.5k★ / 132 forks / 269 commits｜topics: agentic-workflow/llm/spec-coding｜v1.16.0｜derived from `SihaoLiu/gaac`｜后继 `humanfia/humanize2` 在研（README 置顶声明）。

## §1 许可裁决（B10.4）

README §License 写 "MIT"，但**树内无 LICENSE 文件**（根文件列表确认；Resources 栏无 license 链接；`raw/.../main/LICENSE` 实测 **404**）。
⇒ 记录值：`LICENSE-CLAIMED-MIT-NO-FILE`（README 自称 MIT，无文件佐证；区分"未测量"与"测得为无"，2026-10-09 纪律）。
⇒ 取用方式：**只取设计，不取逐字代码**（与无 LICENSE 同处置）。

## §2 四字段矩阵

| Pattern（机制，开码证据） | NeoTrix 映射 | 判定 + 消费者 |
|---|---|---|
| RLCR 双相循环：Implementation（Claude 做、Codex 审摘要至 COMPLETE）+ Review（`codex review --base <branch>`，`[P0-9]` severity）；Full Alignment Check 每 N 轮（默认 5）；`--max 42` 上限（`docs/usage.md` 全文已读） | NT-META `evolution_loop/loop_runner.rs`（observe→orient→decide→act→verify + `enable_verification`）+ NTS-F12 | **强化**。消费者：`loop_runner`/`verifier`（引用）。差异：我方缺"双相（实现/评审）分离 + 对齐检查节律"，记 R10 |
| Plan Understanding Quiz：开工前独立 agent 出 2 道选择题（改了什么/ pieces 怎么连）；答错则解释并给"仍继续/停下看"；quiz 是 advisory 不是门；`--skip-quiz`/`--yolo`；`gen-plan` 收敛后自动跳过（"wishful coding" 立论，`usage.md`） | NTS-G01 SIM-first（执行前检查）精神 + override 窄范围思想 | **强化（设计参考）**。消费者：SIM 登记（引用）。差异：quiz-式"执行前理解度摩擦"无对应物，记 R11 |
| BitLesson：项目 KB `.humanize/bitlesson.md`（由 `templates/bitlesson.md` 初始化）；`bitlesson-select.sh` 按模型名前缀路由（`gpt-*`/`oN-*`→Codex，`claude-*`/haiku/sonnet/opus→Claude，缺二进制回退默认）；**stop-gate 校验每轮摘要必须含 `## BitLesson Delta` 段**（Action none/add/update + `BL-YYYYMMDD-short-name` ID 严格规则；`--require-bitlesson-entry-for-none`）；4 层配置（defaults→user→project→CLI，`docs/bitlesson.md` 全文已读） | experience-tree/KB + NTS-E13（启动前声明停止规则）+ `entry/config_keys` | **强化**。stop-gate = 可验证输出契约，与 E13 同构。消费者：evolution_loop + experience-tree（引用）。差异：轮摘要强制 Delta 段，记 R10 |
| QA ledger：`refine-plan` 把评审注释放进 Comment Ledger（逐 `CMT-N` 行：classification/location/excerpt/disposition=`answered/applied/researched/deferred/resolved`）+ Remaining Decisions + Refinement Metadata；三种注释格式可混写，围栏代码块内标记忽略（`usage.md` refine-plan 节） | NTS-E12 evidence-only handoff + ADR | **强化**。消费者：review/ADR（引用）。disposition 五态可作 finding 状态机参考，记 R12 |
| Monitor + 调用账本：`humanize monitor rlcr/skill/codex/gemini`；每会话目录（`.humanize/rlcr/<ts>/`，skill 存 input/output/metadata 三件套） | NTS-F08（每步留痕 trace） | **强化（参考）**。三件套落盘 ≈ artifact 交接，记 R12 |
| `HUMANIZE_CODEX_BYPASS_SANDBOX`：旁路沙箱做成显式环境变量 + 大写危险警告 + when/when-NOT 清单 | NTS-E04（sandbox fail-closed）**对照**：上游把 bypass 显式化+留痕，我方 fail-closed 立场不变，引为"旁路必须显式+留痕"的对照例 | **记录**，不引入 bypass |

## §3 同名消歧（⛔ 不得映射）

我方 `neotrix-core/src/l2_perception/nt_world/crawl/humanize.rs`（`_Humanizer`，`typing_speed`）是**爬虫反检测打字机**，
与 PolyArch/humanize（RLCR 开发循环）**同名不同物**。按"同名 ≠ 同一符号"纪律：零映射，互不引用。

## §4 接线裁决

**落账 + 路线图，0 本会话代码改动。** 在库查重：`grep -rni "ralph\|bitlesson\|polyarch"` 全仓（rs/crates/吸收档/skills）仅命中 crawl 同名文件，**本源首次吸收**，且 counterpart（evolution_loop/verifier/config）均为有消费者的活代码 ⇒ 判强化不判新增。

## §5 路线图

- R10（Tier 3）：轮摘要强制 Delta 段式 stop-gate + 双相循环节律 → `evolution_loop`（round summary 契约）。
- R11（Tier 4）：quiz-式执行前理解度摩擦（advisory 非门）→ SIM 登记前检查。需先回答"谁出题、谁判分"（上游用独立 agent；我方零 I/O 纯规则，阈值须代码化，NTS-F12）。
- R12（Tier 2）：QA ledger disposition 五态 + 调用三件套落盘 → review finding 状态机 + trace。

*落账 2026-10-15 UTC。只改 .md，`nt_lock_audit` 沿用；`cargo` 未跑。*

## 证据

- 源：`docs/architecture/absorption/ABSORPTION-2026-10-15-humanize-RLCR.md:29`（许可根据实读判定）
- 落点：`neotrix-core/src/l2_perception/nt_world/crawl/humanize.rs:1`（`_Humanizer`/`typing_speed`，文件存在）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs:1`（强化不新增，文件存在）
- 参考 https://github.com/NeoTrix/neotrix 仓库 `neotrix-core/src/l2_perception/nt_world/crawl`
