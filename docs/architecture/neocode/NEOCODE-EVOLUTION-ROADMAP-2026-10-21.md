# neocode 进化路线（2026-10-21 梳理）· 后续波次

> 目的：把散在 6 份文档的 neocode 待办，汇成**一条可按波次执行的路线** ⇒ 每条给落点、判据、前置、风险；
> 并显式保留**不做清单**（避免下一窗重复捡起已裁项）。
> 基线：`NEOCODE-MATURITY-REFRESH-2026-10-20.md`（能力面）＋ `NEOCODE-PERMISSION-COVERAGE-2026-10-21.md`
> （权限面）＋ `NEOCODE-TTY-MATRIX.md`（真机面）＋ `docs/sessions/2026-10/handoff-2026-10-21-defect-digest-and-route.md`。
> ⛔ 本路线**只排期与定判据**，不替下一窗落码（架构未决策项必须先裁决，见 §2.1）。
> ✅ **2026-10-21 晚：技术裁决已出** ⇒ `docs/architecture/neocode/NEOCODE-ADJUDICATION-2026-10-21.md`
> （F1–F5 架构形态 · B1–B8 接线 · A1–A4 门体系 ＋ 四支柱长期路线 ＋ 复审触发器总表）。
> ⇒ 本路线中「**待裁决**」的字样**以裁决书为准**（其中两条被推翻，见裁决书附录）。

---

## 0. 现状快照（2026-10-21 08:3x–09:0x 实测）

### 0.1 能力面（REFRESH §1.2 七维 ≈4.0/5）

| 维 | 现状 | 关键证据 |
|---|---|---|
| 架构（daemon / 分支 fork / 子会话权限域） | **未决策** | 零 daemon 符号；fork 只作宿主事实建模（`nt_neocode_trajectory.rs`） |
| 规则与门控 | 持平竞品（hooks 33/33 齐 ClaudeCode） | 事件表齐、27 事件按 D8.7 **明示留表**（⛔ 不假接） |
| 编码器 / 渲染 | Kitty 真发射已落；Sixel 缺；缩略图缺 | `nt_neocode_kitty.rs` |
| 权限 | **两套**（运行时 `PermissionSystem` ＋ 规则层 config `rules`） | `nt_io_neocodex/permissions.rs:40` ＋ `nt_neocode_permission.rs:504` |
| 接线半开 | 本轮闭合 D7；E5b 收敛到 1 站点 | 见 §1.2 |
| 环境（真机格） | 8 格已可机证（伪终端）；T6/手感/桌面面板待真机 | `nt_tty_pseudo_probe.py` |
| 一致性 | 本轮闭合 E 组 8 条；**另发现 4 条新陈旧陈述** | 见 §1.4 |

### 0.2 本轮闭合（可核验）

| 提交 | 内容 | 判据 |
|---|---|---|
| `b7445673e` | **D7 描述过滤接成真接线**（deny 的工具连**描述**都不进模型） | rules 494 passed · TUI 106 passed |
| `c68118397` | **slash 命令表单一事实源**（迁到 `nt_neocode_rules::UI_COMMANDS`，TUI 只引用） | 同上 ＋ 不变量测试 |
| `26b511ef2` | **E 组 8 条一致性订正** ＋ **权限面覆盖审计**（E5b → 1 站点） | 三文档行数 164/259/300 未截空 |
| `b34c2f938` | REFRESH 的 D7/E5b 状态落账 ＋ TODO 登记规则 crate clippy 欠账 | `nt_molt --check` 46 条 rc=0 |

---

## 1. 路线分层（6 条线 ⇒ 3 个波次）

### 1.1 线 A：一致性 ＋ 门（**零风险，先做**，收益＝下一窗不重复劳动）

| ID | 任务 | 落点 | 判据 | 状态 |
|---|---|---|---|---|
| A-1 | E 组 8 条陈旧陈述订正 | 审计/计划/REFRESH 三文档 | 逐条带 commit 依据 ＋ 留痕 | **已关**（`26b511ef2`） |
| A-2 | 另发现的 4 条新陈旧陈述（审计 §2「确定性导入」差列 ＋ REFRESH 两处失效指针 ＋ 计划 §2 评分卡） | 同上三文档 | 同上 | 待做（证据已备） |
| A-3 | 基准文档 `NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` 的过期行（REFRESH §5 波次 1 要求「审计/计划/**基准**三文档」同时勘误，基准不在上轮范围） | 基准文档 | 同上 | 待做 |
| A-4 | **`nt-neocode-rules` crate 的 20 条 clippy 欠账**（该 crate **整体从未**进过 CI lint 范围：清账腿带 `--no-deps` ⇒ 依赖 crate 不被 lint） | 15 个文件 | `cargo clippy --no-deps -p nt-neocode-rules --lib`（`-D warnings`）rc=0 ＋ 494 测试仍绿 | 待做（TODO `neocode-rules-clippy-debt`） |
| A-4b | **CI 两条 clippy 腿口径不一致**（`lint.yml:11` 有 workflow 级 `-D warnings` ⇒ 判红；`ci.yml:859` 没有 ⇒ 不判红）＋ target 扩 `--all-targets` | `.github/workflows/lint.yml`、`ci.yml` ＋ 新门 `nt_clippy_baseline.py` | 两条腿口径一致 ＋ `nt-neocode-rules` 进腿 ＋ 棘轮门能判红 | 待做（TODO `ci-clippy-leg-not-gating`） |
| A-5 | **死用例/假绿检测门**（把「`#[test]` 落在 fn 内」「端到端判据未走生产接线点」变成机器可查） | 新门 `nt_test_registration_check.py` ＋ advisory 清单 | `--selftest` 两态自证 ＋ 真仓变异探针 | 已完成（2026-10-27 订正：初版文件 `nt-test-registration-check.py` 在 `6f9134b98` 后已被下划线版取代并删除；真实现是 `nt_test_registration_check.py`，CI 经 `check-test-registration.sh --strict` 接线，10 夹具自证 + 真仓 3079 文件 0 findings） |

### 1.2 线 B：接线闭合（**表已有、缺消费** ⇒ 小改动）

| ID | 任务 | 落点 | 判据 | 状态 |
|---|---|---|---|---|
| B-1 | **D7 描述过滤** | `nt_neocode_agent.rs::visible_tool_schemas` ＋ `nt_agent_exec.rs::visible_request_tools()` | deny ⇒ 名与描述都不进请求；`Ask` 仍暴露 | **已关**（`b7445673e`） |
| B-2 | **E5b 子会话 spawn 权限门** | `nt_agent_subagents.rs::dispatch_subagents` → `subagent.rs::run_parallel_with_context`（链上 **0 次**权限 consult） | Plan 档派 `Coder` ⇒ 被拒 ＋ 拒绝原因可见；Standard 档放行 | **已裁决**（裁决书 B2）⇒ ⛔ **不单独落门**：派发链本身 **0 生产调用方** ⇒ 门须与「接真实消费者」**同批**（否则＝给零消费面加功能） |
| B-3 | **两套 deny 源合并**（运行时 `PermissionSystem` ＋ config `rules` 的 deny）⇒ 现在的暴露面只按运行时表过滤 ⇒ **config deny 的工具其描述仍可能进模型** | `nt_agent_exec.rs::visible_request_tools` ＋ `nt_neocode_permission::evaluate_file` | config deny 的工具**不出现**在请求 tools 里（正反两例） | 待做 |
| B-4 | **slash 命令表单一事实源** | `nt_neocode_rules::UI_COMMANDS` | TUI 与分类器共用一份；不变量测试 | **已关**（`c68118397`） |
| B-5 | **CC-H7 bundled `/doctor` 四区**（只读预检） | 四区**已落纸在代码里**（N3 四维：安装健康／技能成本／配置审计／权限预批，`nt_neocode.rs:2338`）⇒ 剩**加固**三件：工具清单单一事实源（ACP 静态 6 vs 生产 7 臂不一致）· 命名撞车裁决（另有 `entry/nt_doctor.rs` 等）· 9 项有副作用探针显式排除 | **已闭**（裁决书 B4） |
| B-6 | **N4/CC-H8 `/verify` ＋ `/run` 食谱闭环** | 落点待设计 | 同上 | **待规格** |
| B-7 | **B11 残留 keymap 改键接线余项** | 设计文档余项表 | 逐项落码 ＋ 键位回归钉 | 待做（余项表待读） |
| B-8 | **hooks 留表 27/33 的「不得增长」** | **已由现门覆盖**（`check-hooks-consistency.py` 的 C1 `E==W+L` ＋ C6 白名单新增 ⇒ 红；实测 `rc=0 E=33 W=6 T=6 L=27`）⇒ ⛔ **不新造同型门** | 引用现门即可 | **已闭**（裁决 B7） |

### 1.3 线 C：渲染 / 编码器（体量 L，⛔ 触发条件受限）

| ID | 任务 | 触发条件 | 状态 |
|---|---|---|---|
| C-1 | **D-3 Sixel 编码器** | **仅当 Foot/mlterm 真用户出现** | 条件未达 ⇒ 不做 |
| C-2 | **W1-I3 vision 缩略图**（I2 附件表/I4 预览卡已落） | 需要时可做 | 待做 |
| C-3 | **W2 侧栏 image viewer → TUI 图行** | — | 待做 |
| C-4 | **F8-残留 `mathRendering:image` 像素排版** | 需先有 I3 探针 | 依赖 C-2 |
| C-5 | **D-4 光子级像素渲染** | 环境项（真终端） | 环境受限 |

### 1.4 线 D：环境（真机格 ⇒ **专用窗口**，不可与构建并发）

| ID | 任务 | 依赖 | 状态 |
|---|---|---|---|
| D-1 | 桌面 **NSOpenPanel** 探针（D3/D4 附件「+」崩溃） | macOS 物理会话 | 待真机（**推荐序位 1**：仓内**已登记该面崩溃** ⇒ 已知缺陷优先） |
| D-2 | **T6 Kitty 真实像素渲染** | 真终端（Kitty/WezTerm/Ghostty）发 APC ＋ 字形栅格化 | 待真机（**推荐序位 2**：决定图片/图表能不能显示 ⇒ 用户可见卖点） |
| D-3 | 手感三项（鼠标/滚轮/剪贴板） | 物理鼠标 | 待真机（**推荐序位 3**：纯体感 ⇒ 影响面小） |
| D-4 | **T1-3「清输入」臂** | 需改**用户** opencode provider 配置 ＋ 5.6 GB 本地模型（与构建并发会 OOM） | 待专用窗口（**推荐序位 4**：改用户配置 ＋ 占内存 ⇒ 放最后） |
| D-5 | T1-2 真实厂商流式 | 网络 ＋ 厂商 key | 待环境 |

⇒ 已由 `nt_tty_pseudo_probe.py` **降级为「本机可机证」**的 8 格：T1-2(渲染层) / T1-3 三臂 / T1-4 / T1-5 契约 / T2-3。

### 1.5 线 E：上游吸收（⛔ R-P79：同会话接到生产可用才算做完）

| ID | 任务 | 落点 | 状态 |
|---|---|---|---|
| E-1 | **dsh-TUI interaction 剩余 ~240 行**续取 | 融合任务清单 §6 | 待做（需先取上游源） |
| E-2 | **Z-props ×3**（指令上限 / SSRF / scheduling） | 未拍板 | **待裁决** |
| E-3 | **Phase 3c `nt_tui_app` ALLOW** | DESIGN-ONLY（不可验证 ⇒ 不动码） | 条件未达 |
| E-4 | **Phase 4 删死代码** | 需全树绿 ＋ all-targets | 阻塞于 A-4 |

### 1.6 线 F：架构决策（**先裁决，后排期**；⛔ 不要先写码）

| ID | 决策 | 备选 | 状态 |
|---|---|---|---|
| F-1 | **daemon / 服务形态** | OpenCode daemon＋API ／ Pi loopback 默认 | **未决策** |
| F-2 | **消息分支 fork** | 计划判「drive 重放/fork **不建**」；要建须新裁决 | 默认不建 |
| F-3 | **子会话权限域隔离** | design-only（权限面已接，域隔离未接） | 未决策 |
| F-4 | **W8 审批 parity ②–⑥**（⑤待拍板） | 开放 | 部分待裁决 |

---

## 2. 需要裁决的项（**落码前必须先出裁决文档**）

### 2.1 C-3（= 线 B-2 的前置）：子会话 spawn 受不受 preset 约束？ ✅ **已裁决**（裁决书 B2）

**缺口形状**：`dispatch_subagents` → `SubagentDispatch::run_parallel_with_context` 链上 **0 次**权限 consult
⇒ Plan 档下仍可派 `SubagentKind::Coder`（会写代码）⇒ 与 `gate_write`/`gate_exec` 的「Plan 只许读」**不一致**。

**裁决要答的两问**（不答就不能落码）：
1. **映射**：`SubagentKind{Coder, Explorer, Planner}` ↔ 权限风险（`Risk` 枚举）—— Coder ⇒ `Risk::Execute`？Explorer/Planner ⇒ `Risk::Read`？
2. **门层**：用**运行时 tool 级门**（`PermissionSystem`，键是 tool 名）还是**规则层 preset 级门**（`can_act(Risk, preset)`）？
   ⇒ 现状：**规则层只接 tool 调用**，子会话是「派发一个 agent」⇒ 更贴近 preset 级 ⇒ 属**设计新增**（不是复用）。

**落码后的判据**：Plan 档派 Coder ⇒ 被拒 ＋ **拒绝原因可见**（不许静默丢弃）；Standard 档 ⇒ 放行。

### 2.2 B-5（`/doctor` 四区）：**规格缺失，勿猜** ✅ **已裁决**（裁决书 B4：四区已落纸在代码里 ⇒ CC-H7 已闭）

现状：审计把 doctor 记为竞品能力（「doctor 只读预检」＋「doctor OSC11」查询），但**「四区」具体是哪四区没有落纸**。
⇒ 需先出「四区 = 哪四个诊断面」的裁决（建议从 neocode 已有的四个诊断面取：环境/终端能力 · 模型/网关连通 · 权限/预设 · hooks/插件）
⇒ **本路线不代定**（自造规格＝造假接线）。

### 2.3 E-2（Z-props ×3）：指令上限 / SSRF / scheduling —— **未拍板** ⇒ 需用户或产品裁决。
> ⚠️ 2026-10-21 晚：其中「指令上限」已由裁决书 **B5** 给出技术口径（`steps`＝兜底默认 ＋ L5 动态 cap 取 min）
> ⇒ 剩「SSRF」与「scheduling」两项仍待方向决策。

---

## 3. 波次排期与完成定义（DoD）

### 波次 0（零风险·防重复，**任何窗都能做**）
**内容**：A-2 ＋ A-3（另 4 条陈旧陈述 ＋ 基准文档过期行）
**DoD**：三文档逐条订正 ＋ 行数核对未截空 ＋ 每条带 commit 依据 ＋ `nt_molt --check` rc=0。

### 波次 1（小改动·真接线，**不需裁决**）
**内容**：A-4（规则 crate 20 条 clippy）＋ B-3（两套 deny 源合并）＋ B-7（keymap 余项）
**DoD**：
- A-4：`cargo clippy --no-deps -p nt-neocode-rules --lib`（`-D warnings`）**rc=0** ＋ 494 测试仍绿；
- B-3：config deny 的工具**不出现**在请求 tools 里（正反两例单测）＋ 暴露面与执行期门控**恒一致**（同源判定）；
- B-7：余项逐条落码 ＋ 键位回归钉。

### 波次 2（**需裁决** ⇒ 先出裁决文档，再落码） ✅ 裁决已出（`NEOCODE-ADJUDICATION-2026-10-21.md`）
**内容**：F-1/F-2/F-3/F-4 ＋ C-3（子会话权限门）＋ B-5（`/doctor` 四区）＋ B-6（`/verify`/`/run`）
**DoD**：每条都有裁决条目（决策 ＋ 依据 ＋ 复审触发器）⇒ **裁决先行**；裁决落地后才有波次 3 的落码。
⇒ **2026-10-21 晚状态**：F1–F5 / B1–B8 / A1–A4 **已裁**（17 条）⇒ 波次 2 的「出裁决」这一步**已完成**；
剩余「落码」部分按裁决书的波次表执行（F4 的 parity 矩阵门 ＋ B6 的 `/verify`/`/run` 食谱 ＋ 门入 CI 那一组）。

### 波次 3（环境 ⇒ **专用窗口**，机器独占）
**内容**：D-1（Kitty 像素）＋ D-2（手感）＋ D-3（T1-3 清输入臂）＋ D-4（NSOpenPanel）＋ C-4/C-5
**DoD**：每格贴**命令 + 期望 + 实际**三段式输出（截图不算）⇒ 落进 `NEOCODE-TTY-MATRIX.md` 的格位。

### 波次 4（上游吸收 ⇒ ⛔ R-P79）
**内容**：E-1（dsh-TUI 余量）＋ E-2 拍板后的 Z-props
**DoD**：吸收的每条**同会话接到生产可用**（导出 ≠ 接入）＋ 记入落账表。

---

## 4. 不做清单（**已裁，勿捡起**）

- **W5** `neobot:panel`（书面不做）· **CC-H7/H8 之外的 skill 家族扩张** · **React/Ink 渲染器** ·
  **跨端动作层**（Tier4 已裁）· **plan 输出例外口**（宿主定后再排期）· **`effort` 草稿**（E10：无执行面不接＝接了即假承诺）
- **D8.7 hooks 27/33 事件**：设计**明示留表** ＋ 装载期注记 ⇒ ⛔ 不假接（R-P79 反向）
- **OC-7 主会话 steps 接线**：降级为**记账**（主会话需 L5 动态 cap ⇒ 静态画像字段接了就是假承诺）
- **Phase 3c** `nt_tui_app` ALLOW（DESIGN-ONLY，不可验证 ⇒ 不动码）· **D-3 Sixel**（触发条件未达）
- ⛔ **不给零消费规格加功能**：ACP 通知面（F9 零消费）· `mcp_call`/`mcp_list`（MCP registry removed 后的 stub）

---

## 5. 与本仓既有机制的对接（**别另起炉灶**）

| 本路线的东西 | 落在哪 |
|---|---|
| 每个可动手项 | `TODO.yml`（唯一任务数据源；`nt_molt.py --check` 校验） |
| 每个裁决项 | `docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md`（决策 ＋ 依据 ＋ 复审触发器） |
| 每轮的证据与交接 | `docs/sessions/<YYYY-MM>/handoff-<窗口>.md` ＋ `nt_handoff_attest.py stamp` |
| 每个新门 | `plugins/scripts/gate-registry.tsv`（只消费 `check-*.sh` ⇒ py 门要配薄壳）＋ `--selftest` 两态自证 |
| 能力面读数 | `NEOCODE-MATURITY-REFRESH-2026-10-20.md`（本文件是它的**路线侧** companion，不改其读数） |

⚠️ **路线纪律**：
1. **裁决先行**（线 F ＋ §2 的三项）⇒ 不先写码。
2. **每条都要判据**（可复跑命令或可贴输出）⇒ 「做完」＝判据绿。
3. **不假接**：零消费面/stub 面/无执行面的项一律不接线（§4）。
4. **波次 1 不与构建并发**（本机 16 GB：并发 cargo ⇒ OOM `signal 9`；`-j 1` 才降峰值）。
