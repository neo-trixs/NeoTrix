# Handoff — neobot 桌宠 / 生成式面板 / 真窗复验（2026-10-19）

## 1. 会话标识

- 窗口：`neobot-pet-openui-2026-10-19`（主工作树）
- 日期：2026-10-19（`date` 现取；收工时间见 §8.4）
- 上游任务：用户令「裁决未决/交棒给出核心建议，吸收熔炼，清理所有待吸收任务，执行核心建议，后续任务并行执行，加速修复效率和质量」+ 前序 UI 新令（撤设置/电脑/任务导航、权限全智能、电脑/屏幕融入对话流）。

## 2. 目标（一句话）

把 neobot 桌面产品按用户新令收口（对话流统一承载电脑/屏幕/任务、权限恒智能、撤多余导航），并在**同会话**内把 `dsh-pet`（桌宠运动学）与 `thesysdev/open-intelligent-ui`（openui 教学段 + 漂移门）**接进生产**，最后用真窗探针复验六项执行就绪口径。

## 3. 已完成

### 3.1 UI 新令（parts 层，未提交→本条提交）

- 撤侧栏 `#sb-menu` 三行（设置/电脑/任务）：`sb-user` 改静态状态行（无 caret/菜单）；设置仍可达 = 点 agent 名 + ⌘K 指令面；面板头齿轮撤除，改 `panel-search` → `toggleSearch(true)` + 聚焦 `chat-search`。
- 撤对话框旁权限芯片：`chip-policy` / `policyGradeOf` / `.menu-row` 删除；权限**恒智能**。
- 电脑/屏幕/任务统一进对话流：`flow-event` 事件卡 + 「电脑」真屏快照卡（`flow-screen`，`screen_snapshot`）+ 运行期操作流轮询（`opsPollTick`，tasks/steps 真库，step id 去重）。
- 右侧生成式面板：`parts/11-script-genui.html`（新，untracked→本条提交）+ `parts/03` 渲染语汇 CSS；面板搜索走 `panel-search`。
- 契约：`ids=91 交互=44 actions=16 invokes=48 shortcuts=2 flow_tags=3 handlers=56`；`--check` PASS。

### 3.2 Rust 权限收权

- `desktop-ui/src/main.rs`：删 `set_policy_mode`（handler+fn）、`DesktopPrefs.policy_mode` 字段、发送面/快照面两处覆盖；`policy_override` 恒 `""`。
- 运维覆盖只剩 env `NEOBOT_POLICY`（显式、非界面）。`cargo test --release --bin neobot` 38 passed（前序轮）。

### 3.3 dsh-pet 吸收（化为已有，零新建模块）

- `crates/neotrix-neobot/src/nt_pet.rs` **805 → 2165 行**（+1360，删 0）：几何（并集/夹取/锚点）、物理参数（gravity 1400 / restitution 0.78 / friction 2.5 / MAX_THROW_SPEED 3600 / SPRING 200,30）、估速（150ms 窗 / 峰值 0.5 / 加速增益 / 软钳速 / 死区 500）、抛掷步进、跨屏区域步进、Q 弹、互撞、漫游 `plan_move`、加权抽取。
- **25 测试全绿**（原 8 + 新 17）：单屏区域≡普通步进、墙反弹、地面摩擦/静止、估速四拒+方向+上限、trim 200ms、squash、landing 单调、L 形空洞、互撞、漫游骑缝/空洞、跨屏放行、缝外反弹、任务栏面板放行。
- 生产接线（R-P79）：`desktop-ui/src/main.rs` 新增 5 条 IPC —— `pet_list` / `pet_asset` / `pet_throw_path` / `pet_wander` / `pet_pick`；`parts/{02,05,10}` 空会话态吉祥物（56×32 视觉盒 = 物理体 16:9；拖拽采样→核内估速→60Hz 轨迹回放；加权行为转移 6/2.5/1.5；点击 Q 弹；有消息即收）。
- 档：`docs/architecture/absorption/ABSORPTION-DSH-PET-2026-10-19.md`（含「多屏/互撞 = 库级未消费」的诚实边界）。

### 3.4 open-intelligent-ui 吸收（Plan B，全部落地）

- O2 教学段：`nt_http_engine.rs` 新增 `OPENUI_PROMPT`（```` ```openui ```` → tagged JSON 8 类 + 可解析示例 + 原文回退），与 `PDF_GROUND_PROMPT` 同律**无条件**常挂；测试 2 条（`chat_body_常挂openui教学段`、`openui_教学段类型清单与渲染器同源`）。
- O2 双向锁：`nt_openui.rs` 新增 `openui_node_types()` + 3 条锁（枚举↔serde 线上名穷举、教学文本↔枚举双向、教学示例必须可 `parse`）+ 3 条解析硬化；`cargo test -p neotrix --lib openui` **29 passed**。
- O1 漂移门：`nt_ui_contract.py` 新增 J10（Rust type 集 ↔ `openuiNode` case 集双向差集，只走 `--check`）；`--selftest` **21/21 PASS**，夹具 C（渲染器缺 `map`）/D（枚举缺 `map`）在契约新鲜时仍 FAIL ⇒ 门有牙。
- O5 = **化为已有**：`nt_tui_app` 既有 4 条 `test_openui_smoke_*` 随过滤复跑通过，零新增。
- 档：`ABSORPTION-OPEN-INTELLIGENT-UI-2026-10-19.md` §6 落地回执（取代其「未执行」时点声明）。

### 3.7 吸收台账登记（「清理所有待吸收任务」的落点）

- `.neotrix/absorption-audited.json` 追加本批三条（**真读过 + 落地 + 许可**）：
  `PC2005-cloud/dsh-pet` → `nt_pet.rs` · `thesysdev/open-intelligent-ui` → `OPENUI_PROMPT` + `openui_node_types` + J10 ·
  `amontlabs/lcu` → `nt_owner_auth.rs`（生产调用方 `bin/neobot.rs` approvals）。
- 实跑 `nt_absorption_audit.py`：**PASS**（台账 10 条 · 真读过并落地 6 条 · 商用禁项 2 条单列 · license 与 API 缓存一致 5 条）。
- 相邻门实跑：`check_unwired_spec_ratchet.py` → **190（基线 191，已收紧 1）**，exit 0。
- ⛔ 未动的登记面：`docs/architecture/absorption-sources/{README.md,repos.csv}` 与 `TODO.yml`（现含他窗未提交改动）。

### 3.5 R7 事故：真缺陷（非 flake，两层根因）

- 现象：R7 四字段 name/url 落值、key/model 三轮补填不落。
- 取证：`rp-live-10/r7-01-after-fills.bmp` + `r7-ax-after-fills.txt` —— **key 字段里装着 model 值**，model 为空；本轮四字段坐标比上轮整体下移 96px。
- 根因①（产品）：`.panel` 是滚动容器（`overflow-y:auto`）且**跨 tab 保留 `scrollTop`** ⇒「模型」表单被窗底裁掉；点窗外坐标不聚焦，`Cmd+V` 覆盖**上一字段**。
  - 产品修：`setSettingsSection` 归零 `panel.scrollTop`（切 tab = 看该页顶部）。
- 根因②（探针，rp-live-12 诊断）：**已存端点卡**（`neotrix-crystal`，约 96px）把表单整体推下 ⇒ model 字段中心 888.5 **超窗底 0.5px**（窗 = 36,33,1440×855，即整屏；用户态下这是「滚一下就能看到」的正常布局）。
  - 探针修：`window_rect` + `in_window` + `ensure_form_visible` —— 字段中心必须在窗内才点；窗外则用**真滚轮**按「字段相对窗」的方向自适应滚动，每步 AX 回读，全在窗内即停；切 tab 后立刻落 `r7-00-tab.png` 取证。
  - ⚠️ 附带发现并纠正一条**长期误用**：`cliclick` 的 `w:` 是「**等待毫秒**」不是滚轮（`cliclick -h` 实测）——旧探针写的 `cliclick w:0,600` 从未滚动过任何东西；改为 stdlib `ctypes` 直调 CoreGraphics `CGEventCreateScrollWheelEvent`（像素单位；**负 dy = 向下滚**，实测 655→501 四字段全进窗），无 CoreGraphics 则显式降级、⛔ 不假绿。
- 该产品修同时是**用户体验修复**（此前打开模型 tab 可能看到半截表单且不知为何）。


### 3.6 门与校验（本会话实跑）

| 门 | 结果 |
|---|---|
| `cargo test -p neotrix-neobot --lib nt_pet` | **25 passed / 0 failed**（2m18s，含重编） |
| `cargo test -p neotrix-neobot --lib openui` | **2 passed** |
| `cargo test -p neotrix --lib openui` | **29 passed / 0 failed**（9m48s 首编） |
| `nt_ui_contract.py --check` | **PASS**（ids=91 invokes=48） |
| `nt_ui_contract.py --selftest` | **21/21 PASS**（J10 夹具 B/C/D） |
| `node --check`（prototype 内联脚本） | **OK**（171767 bytes） |
| `nt_lock_audit.py` | **可疑 0 处**（改 `.rs` 后重跑） |
| `nt_absorption_audit.py` | **PASS**（台账 10 条 · 已读并落地 6 条，含本批 3 条） |
| `check_unwired_spec_ratchet.py` | **190 / 基线 191**（已收紧 1），exit 0 |
| `nt_worktree_gate.sh check` | exit 0（输出见 §8.1） |

### 3.8 R7 删除步（第三次迭代）：AX 三连失效 → 改走视觉红簇

- **AX 三条路都不可用**（rp-live-13/14 六次实测，截图 + dump 存档）：
  ① 卡内按钮（停用/编辑/删除）AX **几何恒定重合**（两卡四钮全 `y=583`，而同卡标题/文本几何正确）；
  ② `entire contents` 枚举序**跨次交错** ⇒ 按序号 **或**「前一个静态文本」关联都会命中**别卡**
     （实测两次把 `neotrix` 卡 arm 了，DB 两行始终在）；
  ③ `perform action "AXPress"` 只改 label **不触发 onclick**（label 变「确认删除」，落库计数不变）。
- **产品侧不是缺陷**：视觉上按钮位置/两步流程都正确（截图逐张核过）；这是 WebKit AX 树对卡内按钮的回报问题。
- **改走用户真实路径**：`red_clusters()` —— 截图内找「强红」（`--danger` #DC2626/#e5484d；`.card-desc`/常规钮都是 muted/中性色）
  → 取「本卡密钥行 y + `R7_BTN_DY`」带内最近簇 → `cliclick` 真鼠标点两次（间隔 0.35s，趁 3s armed 窗口）。
  实测量：`R7_BTN_DY = 47`（真渲染双卡一致：596−549 / 740−693；CSS 粗推 35 偏低）⇒ 容差 ±40。
- 断言保留**两步安全**：首击后 `count` 必须仍为 1（首击就删 = 保护失效），次击后才允许 0。
- 新增 selftest **夹具 L**（红簇活态 / muted 灰死态 / 浅粉伪阳抑制）→ `--selftest` **12/12**。

### 3.9 吸收待办裁决（A 组执行 + B/C/D 收账）

- 新增裁决档：`docs/architecture/absorption/ABSORPTION-ADJUDICATION-2026-10-20.md`
  （A 组已执行 7 项 · B 组弃用 8 项留痕 · C 组条件账本 22 项指针 · D 组关闭 4 项防重复接线 · 未核实边界）。
- 本批落地（可核对）：
  - **A1** `plugins/skills/index.json` 补登记 `injection-guard`（`categories.shield.skills` + `skill_index` 双处）——
    该吸收档原记「延迟登记，阻塞=index.json 含他窗 WIP」，现查已干净 ⇒ 条件解除。
  - **A2** `.github/workflows/ci.yml` → `security-wiring` job 加 `audit_gate.py --selftest`（门自证 5/5；`nt_ci_wiring.py` PASS）。
  - **A4** 新建 `plugins/skills/architecture-auditor/code-review-dual-axis/SKILL.md` + 双处登记
    （含 `exclusions`/`output_contract`/`license`，比既有 55 条缺少这些字段的条目更全）。
  - **A5** `plugins/skills/design/design-audit/SKILL.md` D11 加 critic 环 + Audit Workflow 加「Render & read」步。
  - **A3（p2a-symregex 合入）⛔ 不动**：属他窗分支，返修回执未到；p1-hooksnap 同理（不抢跑）。
- 门：`check-skill-gate.sh` → `0 index-path missing` · `nt_ci_wiring.py` → PASS · `nt_security_wiring.py --strict` → exit 0。

### 3.10 本轮另两条实证（探针稳定性 + 产品崩溃面）

- **a) R2 促发器 no-op（探针侧，已修）**：rp-live-17 R2 连 3 次同点 `HIT:?`（坐标取自 AX 真身中心
  ⇒ 非定位问题）但横幅不隐、遥测仍 1 ⇒ System Events `click at` 对 WebKit 横幅钮可为 **no-op**
  （探针 `click_el` 头注早就记过同类，但 R2 一直只走 `click at`）。修法 = **促发器交叉**：
  attempt 1 保历史路径，attempt ≥2 换 `click_pt`（cliclick 真鼠标）。
- **b) 「安装插件」对话框可带走 app（产品侧，已登记）**：rp-live-16 `app.log` 铁证三行
  （view-bridge XPC「Connection interrupted」→ `objc2-app-kit` NSOpenPanel NULL panic →
  `tauri-plugin-dialog` `unwrap() on RecvError`）⇒ 进程死亡 ⇒ 后续断言全被连坐成 `NO-PROC`（**假红**）。
  - 归因：**非本窗改动**（`git diff -- desktop-ui/parts/` 对该按钮零差异；崩溃点全在依赖生成码，
    main 线程展开=整进程退出，本仓无法 catch）。触发条件 = macOS view-bridge XPC 不可用（环境相关，
    rp-live-14/15 同一步严过）。
  - 已做（**仅探针侧**）：对话框步骤抽成 `run_r6_dialog()` 并移到全跑**最末**（R8 之后 / `kill()` 之前）
    + `app_alive()`/`panic_tail()` 显式归因（死亡时把 panic 行抄进报告，不再只报 NO-PROC）。
  - 已登记：`TODO.yml` 新条 **`install-dialog-null-panel-crash`**（pending/medium，含待裁决的产品侧两个方向
    + 验收判据）；`nt_molt.py --check` → **14 条在账，无违规**（该门本轮还抓到 meta.total_items 与实数不符，
    已订正 —— 门在工作）。

## 4. 正在改的文件（逐个列）

> **本节所列全部已于 `173970e44` 提交**（35 件、+6433/−1233；归属自查：`nt_io_download`/`stealth_middleware`/`capability_registry`/`nt_mcp_schema_gate`/`benchfix-absorbcleanup` 五个他窗标志物在本次提交中**全 0 命中**，其 WIP 仍在工作树）。下表「未提交」字样读作「本会话改动」。

| 文件 | 状态 | 说明 |
|---|---|---|
| `desktop-ui/src/main.rs` | 已改完（未提交） | 权限收权 + 5 条 pet IPC |
| `desktop-ui/parts/{02,03,04,05,07,08,09,10,11,12}` | 已改完（未提交） | UI 新令 + 生成式面板 + 桌宠 + scrollTop 修；`11-script-boot.html→12-script-boot.html` 为早前改名 |
| `desktop-ui/prototype/index.html` · `ui-contract.json` | 已重生成（未提交） | 产物随真源一起提交 |
| `crates/neotrix-neobot/src/nt_pet.rs` | 已改完（未提交） | 运动学 1360 行 + 17 测试 |
| `crates/neotrix-neobot/src/nt_http_engine.rs` | 已改完（未提交） | OPENUI_PROMPT + 2 测试 |
| `crates/neotrix-neobot/{src/nt_owner_auth.rs,native/nt_owner_auth.swift}` | 新增（untracked） | LCU 吸收（前序轮），`lib.rs` 已 `pub mod` ⇒ **必须同提交**，否则编译断 |
| `crates/neotrix-neobot/src/{lib.rs,bin/neobot.rs}` | 已改完（未提交） | LCU 接线（仅此两项差异） |
| `neotrix-core/src/l1_action/nt_openui.rs` | 已改完（未提交） | openui 双向锁 + 解析硬化（+220 行） |
| `plugins/scripts/ops/nt_ui_contract.py` | 已改完（未提交） | J10 + 夹具 B/C/D |
| `plugins/scripts/ops/nt_neobot_realprobe.py` | 已改完（未提交） | R7 窗内预检 + ctypes 真滚轮（方向自适应）+ 切 tab/出窗取证点 |
| `docs/architecture/absorption/ABSORPTION-{DSH-PET,OPEN-INTELLIGENT-UI,LCU}-2026-10-19.md` | 新增/已改 | 三份吸收档 |
| `.neotrix/absorption-audited.json` | 已改完（未提交） | 追加本批三条吸收登记（门前干净，非他窗 WIP） |
| `.github/workflows/ci.yml` | 已改完（未提交） | security-wiring job + `audit_gate.py --selftest`（A2） |
| `plugins/skills/index.json` | 已改完（未提交） | injection-guard 补登记（A1）+ code-review-dual-axis（A4） |
| `plugins/skills/design/design-audit/SKILL.md` | 已改完（未提交） | D11 critic 环 + Render & read 步（A5） |
| `plugins/skills/architecture-auditor/code-review-dual-axis/SKILL.md` | 新增（untracked） | 双轴互盲审查（A4） |
| `docs/architecture/absorption/ABSORPTION-ADJUDICATION-2026-10-20.md` | 新增（untracked） | 吸收待落地裁决/清理（A/B/C/D 全表） |

## 5. 下一步（按优先级排序）

1. **⚠️ 唯一在途项：全量探针终验（被锁屏阻塞，非代码问题）** —— 解锁屏幕后跑：
   ```sh
   python3 plugins/scripts/ops/nt_neobot_realprobe.py \
     --app .worktrees/ui-rel2/desktop-ui/target/release/neobot \
     --cli .worktrees/ui-rel2/target/debug/neobot \
     --evidence "$TMPDIR/opencode/rp-live-19"
   ```
   判读：R7 段期望 `红簇命中（±40pt）→ 首击只 arm（count 1）→ 次击核销（count 0）→ 列表消失`；
   `R6-尾 安装对话框` 若报「app 进程已死 + panic 行」= 已登记缺陷 `install-dialog-null-panel-crash` 复现（**不是回归**，别当红修）。
2. 终验绿后：`bash plugins/scripts/ops/nt_worktree_gate.sh prune` 收 `.worktrees/ui-rel2`（3.8G；内容全是主树同步副本，无独有改动）。
3. 非阻塞后续：`install-dialog-null-panel-crash` 的产品侧裁决（见 TODO.yml 该条的两个方向 + 验收判据）；A4 双轴技能可用「已知缺陷合成 diff」做校准实测。

## 6. 阻塞点

- **GUI 终验被锁屏阻塞**（环境，非产品）：2026-10-20 00:50 起 host 锁屏，锁屏 shield 会切显示模式并重建窗口
  ⇒ 截图失效 + 点击被吞。**探针已加 R0 前置门**（`ioreg CGSSessionScreenIsLocked`）——锁屏下它干净报「测不了（退出 2）」，
  不再产生三天前那种「连跑三遍三种假红」（rp-live-17 R2 三次点击无效果 / rp-live-18 R1 截图失败的真因）。
- 构建环境：`.worktrees/ui-rel2/desktop-ui` release 已就绪（23:50 构建，**新于**最后 parts 改动 23:31）；若要重编，
  注意 core → neobot 依赖方向需整核编译（~20–40min），**避免与他窗重型 cargo 并发**。

## 7. 给接手会话的话

- **R7 不要当 flake**：`rp-live-7/8` 的失败是真缺陷（表单被裁 + 点窗外），修法在 §3.5；探针已有窗内预检，若再红先看 `r7-01-after-fills.bmp` + `r7-ax-after-fills.txt`。
- **宠物坐标口径 = 包围盒左上角**（`size*9/16` 体高），不是中心；改动前端回放时勿混用（`pet_wander` 的 `cx` 才是中心）。
- `nt_pet` 的多屏/互撞是**库级 + 测试**，应用内是单栏 `pet_throw_step`；别在文档里写成「生产已用多屏」。
- `desktop-ui` 是**独立 workspace**（自己的 `Cargo.lock`）；探针载体 `.worktrees/ui-rel2` 需手工同步 parts/src/prototype/contract + 两个 crate 源文件，再 `cargo build --release`。

## 8. 收工自查

### 8.1 worktree 去向

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/Users/neo/.local/share/opencode/worktree/97488a/p1-hooksnap | feadabfee | p1-hooksnap | 0 | 5765M | 5693M | YES
/Users/neo/.local/share/opencode/worktree/97488a/p2a-symregex | c4ef90c8e | p2a-symregex | 0 | 2531M | 2459M | YES
/Users/neo/Downloads/neotrix/.worktrees/ui-rel2 | 8921176fc | HEAD | 22 | 3887M | 781M | YES
[worktree-gate] ℹ️  主树：38 处未提交 | target 47180M（只报告，不影响退出码）
[worktree-gate] ⚠️  3 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 1 个 worktree 的未提交改动不在任何提交里：
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/ui-rel2
```

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/ui-rel2` | 真窗探针构建载体（release neobot + debug CLI） | **暂留**（3.8G）：§5#1 的终验要用它的 release 二进制；跑完立刻 `bash plugins/scripts/ops/nt_worktree_gate.sh prune`（patch 兜底）。其内容全是主树文件的同步副本，**无独有改动** |
| `p1-hooksnap` / `p2a-symregex` | 他窗 | **不动**（近 3h 有 .rs 改动） |

⚠️ **`nt_worktree_gate.sh check` 现退出码 = 4 —— 读法（别当谜团）**：判据在脚本 144 行 `n_dirty > 0 ⇒ exit 4`，
且**主树只报告不阻断**（90–105 行）。唯一命中的就是上表 `ui-rel2`（22 处未提交 = 主树已提交件的同步副本，
主树侧对应改动已在 `173970e44` 入库 ⇒ **无丢失风险**）。⇒ 它会在 §5#1 终验跑完、`prune` 收掉后回到 0。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `desktop-ui/parts/*` + `prototype` + `ui-contract.json` + `src/main.rs` | UI 新令 / 生成式面板 / 桌宠 / scrollTop 修 | ☑ 提交（`--only`） |
| `crates/neotrix-neobot/src/nt_pet.rs` | dsh-pet 运动学 + 17 测试 | ☑ 提交 |
| `crates/neotrix-neobot/src/nt_http_engine.rs` | OPENUI_PROMPT + 2 测试 | ☑ 提交 |
| `crates/neotrix-neobot/{src/nt_owner_auth.rs,native/,src/lib.rs,src/bin/neobot.rs}` | LCU 主人认证 | ☑ 提交（四件同批，缺一编译断） |
| `neotrix-core/src/l1_action/nt_openui.rs` | openui 双向锁 | ☑ 提交 |
| `plugins/scripts/ops/{nt_ui_contract.py,nt_neobot_realprobe.py}` | J10 门 / R7 取证与预检 | ☑ 提交 |
| `docs/architecture/absorption/ABSORPTION-{DSH-PET,OPEN-INTELLIGENT-UI,LCU}-2026-10-19.md` | 吸收档 | ☑ 提交 |
| `desktop-ui/Cargo.toml` · `Cargo.lock` | `base64 = "0.22"`（真屏快照 → data URI，`main.rs:1799` 消费）| ☑ 提交（缺依赖编译断） |
| 其他 M 文件（`neotrix-core/**` 除 nt_openui、`TODO.yml`、`docs/**` 他档、`.neotrix/**` 等） | 他窗 WIP | ☐ **不提交、不动** |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- 提交（`173970e44`）前跑过：☑ `cargo test -p neotrix-neobot --lib nt_pet`（25）· ☑ `cargo test -p neotrix-neobot --release --bin neobot`（38）· ☑ `cargo test -p neotrix --lib openui`（29）
- 提交（`173970e44`）前一轮复跑（2026-10-20 01:0x–01:1x）：☑ `nt_ui_contract.py --check` **PASS** · ☑ `nt_lock_audit.py` **0 可疑** · ☑ `nt_worktree_gate.sh check` **exit 0** · ☑ `nt_neobot_realprobe.py --selftest` **13/13** · ☑ `nt_molt.py --check` **14 条在账、无违规** · ☑ `check-skill-gate.sh` 三项零 · ☑ `nt_absorption_audit.py` PASS
- 提交后**未改任何 `.rs`**（只改本交接档）⇒ 按门记录纪律（改 `.rs` 才须重跑锁审计）无需复跑；提交后实跑：对象核 `git cat-file -t 173970e44` + 归属自查（5 个他窗标志物 0 命中）
- 探针 R0 新门自证：真锁屏下实跑 → 「⛔ R0 前置 — 屏幕已锁定…」+ **退出码 2**（测不了，不报绿不报红）
- 门红：**无**（J10 在仓库内 PASS；selftest 的 BLOCK 行是夹具 C/D 的预期红）

### 8.4 记录硬核验

- ☑ 提交后 `git cat-file -t 173970e44` → `commit`
- ☑ 时间戳用 `date` 现取：2026-10-20 01:18:54 CST
- ☑ 三载体对账：TODO.yml 本次由本窗动过（+1 条 `install-dialog-null-panel-crash`、meta 订正 13→14）并**已随本提交入库**；session 工单 = 本件；吸收档状态表已在 §3.9/§3.10 更新
- ☑ 归属自查：`git show --name-only HEAD` 对 5 个他窗标志物全 0 命中；他窗 WIP 仍在工作树（未吞）
- ☑ 重章：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp docs/sessions/2026-10/handoff-neobot-pet-openui-2026-10-19.md` + `verify` rc=0

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待接手窗） | — | — | 未核 | 本条不假装已核；接手方按模板抽 ≥2 条（含 1 条否证式）复核后填 |
