# DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 — 布局与补全四件（complete／launchpad／sidepanel／focus → v2）

- 真源：`docs/architecture/neocode/NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` §4 T9（四件 → v2；对标：分栏、命令板、`@` 补全排序；建议与 T4 同窗＝同动 v2 布局/键位；量级 Tier2–3）。
- 范围：`neotrix-core/src/l1_action/nt_dialogue_tui.rs`（状态机：新键位＋补全菜单）＋`nt_tui_app.rs`（App：命令板模态／侧栏几何／渲染）。rules crate **零改动**（四纯部已是完整 API）；bin `ntcode` 零改动（T4 同律：装配在 `run_tui_session` 内部）。
- 状态：裁决定稿＋落地（验证记录见 §T9-9）。

## §T9-1 侦察八事实（2026-10-18 实测）

1. **四纯部齐备（侦察时消费点尚未建立）**（benchmark「零消费者（16）」列表在册）：`nt_neocode_complete`（223 行）／`nt_neocode_focus`（199）／`nt_neocode_launchpad`（187）／`nt_neocode_sidepanel`（102）；侦察时引用只在 rules 自身＋lib.rs re-export。本裁决＝把消费点建在 v2 —— **已落地（§T9-9）**：`nt_dialogue_tui.rs` 引用 complete，`nt_tui_app.rs` 引用 focus/launchpad/sidepanel ⇒ 四部的生产消费点已建立（本行保留侦察态记录）。
2. **`complete` API**：`classify_query(fragment) -> QueryKind`（含分隔符/`./`/`~/`/盘符 ⇒ `PathScoped`）；`fuzzy_score`（前缀 −10／分隔符边界 −5／短径加分）；`rank`（升序稳定、无分剔除）。数据源归调用方。吸收律：`@` 任意位触发；Esc 只关当前 token；异步刷新保选中。
3. **`focus`**：`FocusRing`（槽固定、`next/prev` 循环、`jump_to` 越界不变）；上游环＝输入框→四 param 段→quick actions→tips；「截断**不改变**槽位数」。
4. **`launchpad`**：`ParamRow{model,effort,mode,permission}`＋`layout_row(row,budget) -> RowOut`（先尾部截断再整段丢；丢弃序＝从尾到头 permission→mode→effort→model；permission 永不截断；`·` 3 列计入预算）。渲染／tips 计时器／entry 行**归宿主**（模块头明记「归 W3」）。
5. **`sidepanel`**：`split(total,divider,zoomed) -> Option<Geom>`（<93 列 ⇒ None＝键无操作，不「挤一挤」；panel clamp `[20, total−40]`；zoomed 忽略 divider 保 chat ≥40）＋三常量（93/40/20）。
6. **v2 现状**：`draw_app` 侧栏＝硬编码 `show_sidebar && width >= 100` ⇒ 68/32（**阈值/比例均非纯部**）；F2 切；无缩放；`render_sidebar_app` 内容在（内需/融合/池）。浮层先例＝选择器（`Alt+P` 开 `NtPicker::with_entries`＋`render_picker_app` = Clear+Block+List+`theme::selected()`＋`picker_window` 窗口化）。
7. **v2 键表（`apply_key` 实测）**：↑↓＝多行光标/历史；Tab＝T4 主 agent 环（运行中＝排队）；Enter＝提交；Esc＝阶梯；Alt 族仅 Alt+P；`(Char(c), false, false)` 臂双守卫 ⇒ **Ctrl+B／Alt+Z／Alt+L 三键原先不可达（空闲）**。而补全菜单要 scope 的键（↑↓/Tab/Enter/Esc）全被占 ⇒ 裁决＝**菜单/模态开时作用域优先**（对齐选择器先例：「picker 开＝全权」）。
8. **两条在册红线**：① E10（`DESIGN-NEOCODE-E10-PROVIDER-2026-10-16.md`）:「**effort 草稿未接：无执行面——接了即假承诺**，待 effort 存档槽位出现」⇒ effort 只可展示，不可给选择位；② T4 的 `active_agent`＋`preset` 已是主 agent 权限真源 ⇒ 权限段只可派生显示，**不得设第二真源**。

## §T9-2 裁决一：sidepanel 接线（几何＋三键）

- **几何单一判据**：`sidebar_geom(state, width) = split(width, divider, zoomed)`，`divider = max(width×32/100, PANEL_MIN_COLS)`（无拖拽 UI 时＝默认 32%；clamp 由纯部做）；`show_sidebar=false` ⇒ `None`。**替换**硬编码 `>=100`＋68/32 ⇒ 阈值随 `SPLIT_MIN_COLS`（93）。窄端行为＝不渲染（纯部语义「键无操作」）。
- **键**：F2（既有）＋**Ctrl+B 别名**（dsh 同名键，对齐吸收）；**Alt+Z**＝缩放开关（`sidebar_zoomed` 入 `NtTuiState`，`#[serde(default)]` 兼容旧检查点）。
- **三态简化（如实注记）**：上游「关→开＋聚焦右列→聚焦右列→关」——v2 无面板内焦点概念（面板无可交互内容）⇒ 实落两态（开/关）＋缩放；「聚焦右列」defer（§T9-7）。
- **拖 divider 改宽**：defer（§T9-7；鼠标契约 T2-2「拖拽一律不动」在册，扩展＝新裁决）。

## §T9-3 裁决二：launchpad＋focus（命令板模态 `Alt+L`）

- **形态**：模态浮层（对齐 picker 先例：开时全权接管键；Esc 关）。`Alt+L` 开（picker 开时不抢——picker 臂在作用域链更前）。模态臂插在 `app_key` 最前段（Ctrl+Q 之后、双击 Esc 钟之前）⇒ 模态内 Esc 不喂回退钟。
- **内容四行**：param 行（`layout_row` 结果渲染，`·` 连接，整段丢即不画）＋导航提示行＋一次性 `note` 行（激活 effort/权限时）＋tips 行。
- **param 值源（全真，零假造）**：
  - `model` ＝ `pool.pinned()`（None ⇒「轮转中」）；
  - `effort` ＝ pin 条目 `efforts` 连接（无 pin/无条目/空档 ⇒ `-`；**展示用，无选择位**——E10 在册）;
  - `mode` ＝ 主 agent 有效名（`active_agent` 空 ⇒ `primary_next("")` 表首 `build`——fail-closed 同律）；
  - `permission` ＝ 该画像 `preset.key()`（派生显示；⛔ 不设第二真源）。
- **焦点环槽位（5）**：模型／effort／模式／权限／提示。上游 7 槽的两处偏离（如实注记）：不设「输入框」槽（模态外输入即输入——进模态前焦点本就在输入）；不设「quick actions」槽（`/` 命令面在册，不造平行入口）。
- **环键（模态内 scope）**：↑／BackTab＝prev，↓／Tab＝next；Enter＝激活；Esc＝关。
- **激活表**：
  - 模型 ⇒ 关模态＋开选择器（复用 Alt+P 路径 `NtPicker::with_entries`；池空 ⇒ note）；
  - 模式 ⇒ **留模态**＋`primary_next` 循环＋实录留痕（T4 同款文案）＋**生效门幂等同步**（提取 `sync_agent_gate(app)` 供末尾块与激活共用——尾块行为零变更）；
  - effort ⇒ note（E10 在册：无执行面）；
  - 权限 ⇒ note（「权限随主 agent：<agent> → <preset>（Tab 切主）」）；
  - 提示 ⇒ 手动转＋计时重置（吸收律）。
- **tips 轮转**：`tip_index(now) = tips_idx + (now − base)/10_000`（吸收律「~10s、手动转重置计时」；内容＝`help_lines()` 8 条）；主环每 pass `tick_launchpad(now_ms)`——下标变才请求重绘（空闲跳帧纪律不破）。
- **渲染**：`Clear`＋`Block("命令板")`；段聚焦＝`theme::selected()`；截断段照 `layout_row` 显示（「截断不改槽数」上游律）。

## §T9-4 裁决三：complete（`@` 补全菜单）

- **触发**：`apply_key` 收口包裹（原体更名 `apply_key_inner`；外层＝inner＋`refresh_completion(state)`）⇒ 所有编辑/移动路径后单点重算，零散落。
- **重算**：扫描光标前最近 `@` token（词首 ∧ 非 `@@` 转义）；`classify_query(fragment) == PathScoped` ⇒ 不弹（**文件源 defer**：workspace 枚举＋`@file` 语义未立——§T9-7）；候选＝`invocable_profiles()` 名（general/explore/scout——与 `@` 真消费面同源）；`rank` 排序；空结果 ⇒ 关。picker/vim 开时重算一律关（防叠加模态）。
- **菜单开时 scope 键**：↑（clamp——picker 同律）／↓ 移选；Tab／Enter＝接受；Esc＝**只关菜单**（不落 Esc 阶梯）；其余键穿透（继续打字自然收窄；「保选中」＝同 token 起点保留 sel 钳制）。
- **接受律**：**保留 `@`**，替换 `[start+1, end)` 为选中名（不吞 `@`＝不破 T4 行首唤起语义；替换整个 token 而非仅光标前段）。
- **Esc 静默令牌**（落地精化）：Esc 关菜单时记 `completion_muted = Some(token_start)`（`#[serde(skip)]` 瞬态）——同 token 续打**不重开**（「Esc 只关当前 token」的落地形态：用户按 Esc 即宣告「这段是字面文本」）；换 token/无 token 即清。
- **恰配抑制**（落地精化）：token 片段与 rank 首位**完整恰配**（`eq_ignore_ascii_case`）⇒ 不弹（接受后/手打完整名无更多可滤；防「接受后菜单重开 ⇒ Enter 永远被接受臂吃掉」死锁——Enter 直落提交/唤起）。
- **渲染**：输入区上方浮层（`picker_window` 复用窗口化；`Clear`＋`Block("补全")`＋选中标记）。
- **缓存纪律**：`clear_input` 追加 `completion = None`（提交/消费路径防陈旧菜单）；picker/vim 开时重算一律关并清静默令牌。

## §T9-5 键位总表（新增＋冲突裁决）

| 键 | 语义 | 作用域/顺序 |
|---|---|---|
| Alt+L | 开命令板 | 常态；picker 臂之后（picker 优先） |
| Ctrl+B | 侧栏开关（F2 别名） | 常态（apply_key） |
| Alt+Z | 侧栏缩放 | 常态（apply_key） |
| ↑/↓/BackTab/Tab | 命令板环行走 | 模态内（全权） |
| ↑/↓/Tab/Enter/Esc | 补全移选/接受/只关 | 菜单开时（先于常态臂） |

冲突核查：三新键在 `Char(c), false, false` 双守卫下原先**结构性不可达**（§T9-1-7），非占位夺键；菜单/模态均插在作用域链前段（模态＞picker＞菜单＞vim＞常态）。

## §T9-6 不变量（本次接线红线）

1. 补全接受**必须保留 `@`**（T4 行首唤起语义不破）。
2. 权限段不设第二真源（派生自主 agent 画像）。
3. effort 无选择位（E10 在册：只展示＋note）。
4. 命令板激活不绕过生效门（模式激活后 `agent_gate` 必须已同步）。
5. 侧栏 <93 列不分栏（`split()` 唯一判据）。
6. tips 轮转不破空闲跳帧（仅下标变化才请求重绘）。
7. Esc 关补全后同 token 不重开（静默令牌）；恰配完整名不重弹（无 Enter 陷阱）。

## §T9-7 defer 清单与改判条件

| 项 | 条件 |
|---|---|
| `@` 路径形补全（PathScoped 数据源） | workspace 文件枚举 or `@file` 附件语义（I2 文本管线）立项时 |
| 侧栏「聚焦右列」三态＋divider 拖拽 | 面板内可交互内容／鼠标拖拽语义立项（T2-2 契约扩展） |
| 命令板 entries 行（quick actions） | 出现非 `/` 命令面的动作需求（防平行入口） |
| effort 选择位 | effort 存档槽位出现（E10 原条件，不变） |

## §T9-8 探针表（验证窗执行，未执行不计 PASS）

| # | 变异 | 预期红 |
|---|---|---|
| P1 | `refresh_completion` 分类门**反向**（`== PathScoped` 改 `!=`） | `test_completion_opens_on_at_and_ranks`（Fuzzy 被误杀） |
| P2 | 摘接受臂的 `@` 保留（`start+1..end` 改 `start..end`） | `test_completion_accept_keeps_at` |
| P3 | 摘 `sidebar_geom` 的 `split()` 阈值（`total` 改 `total.max(93)`） | `test_sidebar_geom_gates`（92 列断言） |
| P4 | 摘 `launchpad_segments` 的 `layout_row`（裸拼接四段 Kept） | `test_launchpad_segments_budget` |
| P5 | 摘模态臂的 `ring.next()`（↓/Tab 不动） | `test_launchpad_open_ring_walk_esc`（Tab 段） |
| P6 | 摘 `completion_muted` 检查（Esc 后任由重算） | `test_completion_esc_closes_only` |

> **P1 诚实注记（2026-10-18 实现期发现）**：初稿写「摘 PathScoped 门 ⇒ 路径形测试红」
> ——**伪**。当前候选集（agent 名）不含 `/`，路径形 fragment 的 `rank` 必然为空 ⇒
> 「有门」与「摘门」在当前候选集下**观察等价**，该测试**不可能因此变异而红**。
> 证据类型分两层：`test_completion_path_scoped_no_menu` 是**行为锁**（防「路径形误弹
> 菜单」这一类缺陷），证明「分类门被消费」须用**反向变异**（Fuzzy 被误杀即红）。
> 反例自审：这正是「报 PASS 却结构上不可能失败」的变体——探针表若不先自审变异的
> **可达红路径**，就会把行为锁记成变异证据。

## §T9-9 验证记录（设计类前置＋落地类收口）

- **提交**：`dcc97d61d`，两文件 +966/−11（`nt_dialogue_tui.rs` +354／`nt_tui_app.rs` +623，合计删 11）；blob 对账 `92937a6f…`／`72f599fc…`＝提交字节（提交字节＝已验证字节）。
- **隔离树终局（提交态 @`dcc97d61d`）**：`cargo test -p neotrix --lib`＝**14100/0/41**（65.87s，EXIT=0）·bin `neocode`＝**69/0** ·rules（`-p nt-neocode-rules`）＝**438/0**＋Doc-tests 3/0 ·bin `ntcode` 编译过。探针期同树 @`dfe6fd774`＝14099，差额 +1＝期间他窗 `1bf8453ad`（trade 测试 ×1），非本轮改动。
- **探针 P1–P6**：逐条变异→测红→还原＝**6/6「红（预期）」、失效 0**；`RESTORED-OK`（`cmp` 两文件＝主树逐字节）；日志 `/tmp/t9_probes.log`（`ALL-PROBES-RED-AS-EXPECTED`、`PROBES_EXIT=0`）。P1 为反向变异（§T9-8 诚实注记）。
- **锁审计**：`nt_lock_audit.py`＝**0 可疑**（2026-10-18 重跑，晚于最后代码改动）。
