# ABSORPTION-NSH-UI-2026-10-19

> NTS-B10 URL-only 熔炼 · **化为已有** · **未克隆**（取件走 raw.githubusercontent.com 主路径 + api.github.com 元数据）。
> 取证：`README.md` 全文（raw，首 40 行）、`LICENSE-APACHE` 全文（raw，实拉 OK）、`Cargo.toml`（raw，`license = "Apache-2.0"`）、
> `nsh.dev/llms.txt`（模型可读索引，实拉）、仓库信号（API meta）。
> 落地：**新旗舰件** `plugins/scripts/ops/nt_ui_contract.py`（UI 契约生成器 + 静态门）→ `desktop-ui/ui-contract.json`，
> 同会话接入 CI（`.github/workflows/ci.yml` desktop job）与任务索引（`.neotrix/task-index.json`）；门首跑即抓到 1 处**真缺陷**（任务面 IPC 载荷键，见 §2）；
> 配套 Rust 两条：`nt_plugins` 未知键上桌、`nt_screen_record` 隔离修复（§2）。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `longbridge/nsh`（"Native Shell"，nsh.dev；Longbridge 出品） |
| 许可 | **Apache-2.0**（证据：raw `LICENSE-APACHE` 实拉首行 `Copyright 2026 Longbridge`；`Cargo.toml` 实拉 `license = "Apache-2.0"`。⛔ GitHub API 自动识别为 `Other/NOASSERTION`（API 的 license 字段不可作判据，主路径是 raw，NTS-B10）） |
| 规模/活跃 | ★ **279**（API `stargazers_count=279`，2026-10-19 实测）；`pushed_at` 2026-10-19T06:53Z（当日活跃）；未归档；默认分支 `main`；主语言 Rust |
| 定位 | 「Native UI in Rust and TSX」——Rust 引擎 + TSX（QuickJS）运行时模块**随 App 发布后动态加载**：签名包 + 宿主配置沙箱 capabilities；各平台原生渲染（iOS/Android/macOS/Windows/Linux/GPUI/web） |
| 关键件（本轮核实） | ①模型可读文档：`nsh.dev/llms.txt` 索引 + **每页 URL 加 `.md` 后缀即原文** + 生成式 TypeScript 声明；②框架自带检查：未知键 = 构建错误；③拒绝信息教修法（capabilities 拒绝日志写明该加哪个键）；④`nsh trace` 无头执行 + testID（→ `accessibilityIdentifier`）；⑤HMR（TSX 热更新）；⑥单 `nsh` CLI（init/run/package/build）；⑦沙箱：capabilities 声明+授予、调用级 limits、hardening、签名包 |
| 与 neobot 关系 | 同为「AI 生成 UI / 动态交付」叙事位；但 neobot 桌面壳是 **Rust + Tauri 单壳内嵌 HTML**（无运行时代码交付面）⇒ 机制按「可移植纪律 vs 运行时设施」分拣（§1） |

## §1 熔炼映射

| # | Pattern（机制） | neotrix 节点 | 判定 |
|---|---|---|---|
| 1 | **模型可读文档是框架组件**（llms.txt 索引 + 每页 `.md`；生成式类型声明） | desktop-ui 的界面真源是 11 个 parts（拼接后 158KB），模型/脚本只能全文读或猜 | **落地**（`nt_ui_contract.py --update` 生成 `desktop-ui/ui-contract.json`：id 库存含可及名来源、动作表、39 处 invoke 的命令+载荷键、快捷键、流标签、真源命令清单、findings 含修法；desktop-ui/README.md 讲清「改哪、按什么顺序、门在哪」） |
| 2 | **框架自带静态检查**（未知键 = 构建错误，编译期拦） | 现树 live 静态门只剩 token-drift / capabilities 两个；UI 层无判据（旧 17+ 个 `neobot-check-*.mjs` 全锚已删树 `apps/neobot-desktop/`） | **落地**（判据 J1 `invoke_cmd_not_registered` / J2a `ipc_arg_unknown` / J2b `ipc_arg_missing` / J3 `action_missing_cli·run`（S1 doctrine 机检化）/ J4 `duplicate_id` / J7 `js_ref_missing_id` / J9 `command_not_registered` 为 **blocking**；J5/J6/J8 为 info；`--check` 守生成物漂移；`--selftest` 16 项合成夹具自证能失败） |
| 3 | **拒绝信息教修法**（「告诉我该加哪个键」） | 旧门只报「不对」，使用者要自己反查 Rust | **落地**（每条 finding 带「修法：…」；`ipc_arg_missing` 直接给出期望键名与改法二选一；Rust 侧 `nt_plugins` 未知键缺口带 `nearest_known_key` 的「`authorites` 是否应为 `authority`？」） |
| 4 | **testID → accessibilityIdentifier / 无头 `nsh trace`** | 真窗门 `nt_neobot_realprobe.py` 靠 AX 树找元素；6 个输入只有 placeholder（AX 多按描述暴露，不稳） | **部分落地**（J5 把「无 aria-label/labelledby/关联 label/title/content」与「仅 placeholder 可及」上桌为 info；本窗给 `sidebar-search`/`palette-input` 补 aria-label；无头渲染断言仍缺 ⇒ §3） |
| 5 | **capabilities 声明 + 授予 / 调用级 limits / hardening** | Tauri ACL：`capabilities/*.json` 零权限起步逐一登记，`check-desktop-capabilities.py` 实测非空合法 | **强确认 · 零动作**（机制同构；nsh 的「运行授予」流程对应我们没有的运行时模块面） |
| 6 | **签名包 + QuickJS 运行时加载**（随 App 发布后交付 TSX） | neobot 桌面壳无运行时代码交付面（前端 = 内嵌 HTML 产物） | **拒绝**（触发改判：若引入运行时 UI 模块交付，须先改判 `nt_surface.rs` row-bot 裁决：插件不得加任意面板/自绘 UI，宿主唯一原生入口） |
| 7 | **插件自带运行时 UI 面板** | 与 row-bot 裁决（`crates/neotrix-neobot/src/nt_surface.rs`）直接冲突 | **拒绝**（同上；哲学同向「宿主掌控」，机制不适用） |
| 8 | **HMR（TSX 热更新）** | 开发期已有 `tauri dev` 路径；生产壳无需热更 | **拒绝**（重造一个自建 HMR = 无消费者；触发：若 dev 体验成为瓶颈再议） |
| 9 | **`nsh package --target web`（静态站交付）** | 产品形态是桌面 Tauri 壳，无 web 交付面 | **拒绝**（无消费者） |

## §2 接线（本窗落地）

**新增（nsh 三纪律的机器化载体）**
- `plugins/scripts/ops/nt_ui_contract.py`（旗舰件）：解析 `desktop-ui/parts/*.html`（按 **build-prototype.sh 同款拼接**后解析，偏移映射回 `(part, 局部行号)`）；判据见 §1#2 表；模式：默认报告 / `--update` / `--check`（漂移门）/ `--strict`（blocking 判红）/ `--selftest`。
- `desktop-ui/ui-contract.json`：契约产物（生成物，随真源提交；禁手改）。
- `desktop-ui/README.md`：改 UI 正确顺序（改 parts → build-prototype → `--update` → `--check --strict` → 构建/真跑）+ 门分工表（静态 vs 真窗）。
- `.github/workflows/ci.yml` desktop job：+1 步 `python3 plugins/scripts/ops/nt_ui_contract.py --check --strict`（一步守漂移 + blocking 两件事）。
- `.neotrix/task-index.json`：+`nt-ui-contract`（gate，read_only；`when_not` 写明不替代真窗门）。

**门首跑抓到的真缺陷（已修）**
- `desktop-ui/parts/08-script-loaders.html:27`：`invoke("task_steps", { task_id: t.id })` 而 Rust 形参 `task_id: String` 经 Tauri 默认 lowerCamel 映射期望键 **`taskId`** —— 精确匹配、无 snake_case 回退 ⇒ 实测唯一可能结果是 `missing required key taskId`，任务面「详情」从 `dbdb5bf76`（parts 入库）起就只会显示「加载失败：…」（catch 分支，肉眼可见但此前无门可比对）。修：载荷键改 `taskId`；契约重生成后 **0 blocking**。
- 修后实测：`ids=96`（与 `grep -o 'id="…"'` 实数逐一对上）、交互=47、actions=15、invokes=39、shortcuts=2、flow_tags=3（电脑/任务/录屏）、handlers=51、`unparsed=0`（39 处 invoke 的载荷对象全部解析成功）。

**可及名补强（对应 §1#4）**
- `sidebar-search`、`palette-input` 补 `aria-label`（此前仅 placeholder 可及）。J5 对「仅 placeholder」继续报 info（不达无障碍名标准的诚实标注）。

**Rust 两条（同会话接线到生产，R-P79）**
- `crates/neotrix-neobot/src/nt_plugins.rs`：`PluginManifest` 新增 `unknown_keys`（`#[serde(skip)]`）+ `known_keys()`（单源，测试锁 `known_keys_matches_serialized_fields`）+ `parse_manifest()`（解析路径统一：`load_dir`/`install_plugin`/`load_single`）+ `PluginContract::audit` 新增 `unknown_keys` 缺口（**非 blocking**：零迁移成本优先）+ `nearest_known_key()` 建议（Levenshtein ≤ 2 或规范化相等；只在此距离内才猜）。对位 nsh「未知键 = 构建错误」，本产品降级为「未知键 = 必被记录 + 给修法」。
- `crates/neotrix-neobot/src/nt_mcp_bridge.rs` / `nt_self_forge.rs`：结构化构造点补新字段（编译面同步）。
- `crates/neotrix-neobot/src/nt_screen_record.rs`：`default_output_dir()` 此前**硬编码** `$HOME/.neobot/screen_recordings` ⇒ `NEOBOT_DATA_DIR=$TMPD` 的隔离实例录屏写进**人类数据目录**（隔离实例的产物逃出隔离区，实证见交接文档）。修：抽出纯函数 `default_output_dir_from(data_dir, home)`（与 `nt_config::from_env` 同口径：trim 后非空才认）+ 单测 `output_dir_honors_neobot_data_dir`。此条非 nsh 推导，是同会话门作业中发现的相关缺陷，一并修掉并记录。

## §3 演化账本（无消费者，不预建）

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 无头渲染断言（`nsh trace` 对位） | CI 需要「不弹窗也断言渲染」时 | `nsh trace` 在无头环境跑模块并读 testID 树；tap 无更新即非零退出。对位物 = 真窗门的 AX 路径（需真窗 + 键盘执行器），无头化需先在 Tauri 侧造可注入的渲染探针 |
| 运行时 TSX/QuickJS 模块加载 + 签名包 | 需「发布后交付 UI 模块」时 | TSX 模块经 QuickJS 运行；宿主声明+授予 capabilities；调用级 limits（2s 级）；签名包校验。前置：改判 row-bot 裁决（`nt_surface.rs`） |
| 细粒度运行时授权流 | 有运行时模块面之后 | capabilities 拒绝信息写明「该加哪个键」；授权按能力条目而非全有全无 |
| 文档站 `.md` 镜像（llms.txt 对位的服务形态） | docs 站对外发布时 | 每页 URL 加 `.md` 即原文；`llms.txt` 作索引。当前对位物是仓库内契约 JSON（够用） |

## §4 注记（口径与勘误）

- **许可口径**：GitHub API 自动识别 `Other/NOASSERTION` ≠ 不可用。判据 = raw `LICENSE-APACHE` 实拉（OK）+ `Cargo.toml` 声明（`Apache-2.0`），两条独立证据同向 ⇒ 按 Apache-2.0 处理。
- **本窗取证失误与纠正（R-GRAN 再犯，留痕不删）**：枚举 `.panel-x` 接线点时用了 `grep … | head -20`，生产行（`11-script-boot.html:141` 的 `querySelectorAll(".panel-x") → togglePanel()`）被截断 ⇒ 曾下「四处『收起面板』按钮全死」的结论。复核现场后**证伪**：按钮是活的、类选择器接线。⇒ 收进工具侧的教训：新增 `class_refs` 登记（`querySelectorAll`/`querySelector`/`closest` 的 `.类名`），J8「无任何引用」不再误报类接线元素。**截断的 grep 只能支持「存在」，不能支持「不存在」**（AGENTS.md R-GRAN）。
- **工具自身的假阳性迭代（全部已修 + 夹具锁，selftest 16 项）**：
  1. 全局 `//`、`/* */` 注释掩码被 HTML 文本 `data_dir/plugins/*.json`、`https://` 误触发 ⇒ 吞掉整个 script 区（ids 95→77、`wire("sb-close")` 等引用消失）。修：注释剥离**只在 script/style 区内**做 + **字符串感知** `code_view`。
  2. JS 对象字面量 **shorthand 键**（`{ kind, name: … }` 的裸 `kind`）未识别 ⇒ 3 处假 `ipc_arg_missing`。修：成员态状态机（只把成员起始处的标识符当键；值位置的标识符不当键）。
  3. **动态创建 id**（`row.id = "chat-stream"`，10:309）与 **wrapping `<label>` / `for=` 可及名**未识别 ⇒ J7/J5 假阳性。修：`dyn_ids` 登记为 J7 合法排除项；可及名来源含关联 label（空文本 label 不算命名，如纯图标 label）；仅 placeholder 可及另措辞报 info。
  ⇒ 教训：**判据首版不得采信**（R-GRAN-3）；每条修正都要求「修前能复现假阳性、修后有夹具钉住」。
- **与 `nt_surface.rs` row-bot 裁决的关系**：nsh 的「插件自带 UI 面板」与既有裁决（插件不得加任意面板/自绘 UI，宿主唯一原生入口）冲突 ⇒ §1#6/#7 归拒绝（附改判条件）。
- **证据粒度**：本文件所有「无/仅/全」类断言均来自 **无截断** 枚举或门的机器判定（`nt_ui_contract.py` 输出 + `grep -c` 计数），非 `head` 截断视图。


## 证据

- 落点：plugins/scripts/ops/nt_ui_contract.py:1
- 落点：desktop-ui/ui-contract.json:1
- 落点：.github/workflows/ci.yml:1
- 落点：.neotrix/task-index.json:1
- 落点：desktop-ui/README.md:1
- 落点：crates/neotrix-neobot/src/nt_surface.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
