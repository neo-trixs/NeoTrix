# NeoBot 插件化主体框架（宿主装配模型）· 2026-10-09

> 依据：`NEOBOT-UI-REFACTOR-BRIEF-2026-10-08.md`（S1「侧栏 tab 注册表化」尚未落地）
> + 本窗实测（2026-10-09）+ 外部熔炼 `ABSORPTION-HOST-FRAMEWORK-2026-10-09.md`。
> 纪律：吸收的是**设计**，代码自研；许可逐条按 `raw.githubusercontent.com` 实读（B10.4）。

## 0. 一句话结论

**NeoBot 已经有「插件」和「注册表」，但它们各自是死岛。** 本窗要做的不是新建插件系统，
而是**把已有的注册表接成唯一装配点**，让每个功能组件自报槽位、宿主装配。

### 0.1 三个实测缺陷（同型：「有能力没接线」）

| # | 缺陷 | 证据（file:line） | 判据 |
|---|---|---|---|
| **D1** | `TabRegistry::register()` **生产零调用方** | `nt_sidebar.rs:183` 定义；全仓 `.register(` 命中只在 `nt_sidebar.rs:300/311/318`（**全在 `#[cfg(test)]`**）；`nt_agent.rs:1849` 每次调用 `TabRegistry::with_builtins()` **现构造** | 注册表能注册、但没人注册 ⇒ 插件**结构上不可能**加页签 |
| **D2** | `nt_plugins::init()` **生产零调用方** | `nt_plugins.rs:80` 定义；全仓调用点只有自身 `init`→`load_dir`（`:81`）与测试（`:178/:191`）；`nt_mcp_bridge.rs:64` 只调 `register_one` | `data_dir/plugins/*.json` **今天不会被读**。文件头自述「热插拔源」= **谎话**（声明 ≠ 接入，已错过 3 次） |
| **D3** | 决策面板 `neobot:panel` **前端零消费方** | 后端 `commands.rs:920/1043/1062/1074` 四条命令齐备；前端 `neobot-ui/src/**` 与 `frontend/src/**` 对 `neobot:panel`/`panel_answer` **grep rc=1** | 534 行 `nt_panel.rs` + 候选集版本不变量，**界面上一个像素都看不到** |

⇒ 三者指向同一件事：**没有「装配点」**。组件各自实现，谁也不认识谁。

## 1. 主体框架：三层装配

```
┌─────────────────────────────────────────────────────────┐
│ 宿主（Host）= shell.css 的栏族 + 槽位几何 + 令牌          │
│   职责：定几何、定令牌、定「谁有权挂进来」。不自绘业务。   │
└─────────────────────────────────────────────────────────┘
   ▲ 注册（声明式，非自绘）        │ 装配（唯一真源）
┌──┴──────────────────────────┐  ┌────────────────────────┐
│ 组件（Component）             │→ │ SurfaceRegistry         │
│  · 自带槽位契约 slot          │  │  · 唯一装配点           │
│  · 自带 needs（数据依赖）      │  │  · 冲突 fail-closed     │
│  · 自带 min_host（版本下限）   │  │  · 排序确定（order,id） │
└─────────────────────────────┘  └────────────────────────┘
                                        │ 一条 IPC
                                        ▼
                              neobot-ui 自持前端（组装视图）
```

**为什么槽位是「声明」而不是「自绘」**：`omdsh-dev/DSH-better-sidebar`（MIT）的实测做法
——插件不自绘面板，宿主提供注册点。理由是可判据：自绘的插件**无法**保证走 `.nb-band`
栏族，于是「所有栏看起来不统一」这类缺陷**没有任何数字可断言**。

## 2. 装配契约（三条，缺一不可）

| 契约 | 内容 | 不做会怎样 |
|---|---|---|
| **C1 单一装配点** | 组件只能经 `SurfaceRegistry` 进入宿主；DOM 里出现「未经注册的组件」即为缺陷 | 每加一个组件改一次壳 ⇒ N 次漂移 |
| **C2 宿主拥有几何** | 组件**不得**声明 `height`/`padding-block`/`border-bottom`（栏族归 `.nb-band`）；要换栏高只改 `.nb-band` 一处 | 报「靠约定统一必然漂」（douchat 46px 约定已漂 2px） |
| **C3 优雅自禁** | 组件的 `needs` 不满足时显示「不可用 + 原因 + 重试」，**不渲染残缺面板** | 少一个数就白屏 / 静默半残 |

## 3. 组件清单（首批，全部走注册制自举）

内置四个组件改为**经同一注册表挂载** —— 自举验证注册制可用（brief S1）：

| id | 槽位 | needs | 状态 |
|---|---|---|---|
| `conversations` | `sidebar` | `convos` | 已有 → 注册化 |
| `memory` | `sidebar` | `memory` | 已有 → 注册化 |
| `chat` | `conversation` | `messages` | 已有 → 注册化 |
| `trace` | `conversation` | `runs` | 已有 → 注册化 |

## 4. 里程碑与**实测验收**（本窗完成 S1 + S2）

| Step | 内容 | 验收 | 状态 |
|---|---|---|---|
| **S1** | Rust `nt_surface.rs`：槽位注册表（复用 `SidebarTab` 语义，非重造） | `cargo test -p neotrix-neobot --lib nt_surface` **14/14 绿** | ✅ |
| **S2** | `neobot_surfaces()` IPC + 前端消费 ⇒ **D1/D2/D3 全部收口** | `tsc --noEmit` 0 错 · `vite build` 通过 · 接线门 PASS | ✅ |
| S3 | 内置四组件改注册挂载（brief S1 原文） | 截图无回归 | 📋 下窗 |
| S4 | 组件包独立目录 + `needs` 降级路径（C3 全覆盖） | C3 断言 | 📋 下窗 |

### 4.1 门与实测结果（2026-10-09 本窗）

| 门 | 结果 |
|---|---|
| `cargo test -p neotrix-neobot --lib` | ✅ **684 passed / 0 failed**（含新增 14） |
| `cargo check -p neobot-desktop` | ✅ **0 error**；`nt_surface.rs` **零 warning** |
| `tsc --noEmit`（neobot-ui，strict + noUnused） | ✅ 0 错 |
| `vite build`（neobot-ui） | ✅ 850–960ms，产物纯度不变 |
| `nt_neobot_ui_wiring.py` | ✅ **PASS**（含 4d i18n 键完整性 113 键双语言） |
| `neobot-check-ipc-keys.mjs` | ✅ 26 个载荷键全对齐 |
| `nt_lock_audit.py neotrix-core/src` | ✅ **0 处** |

### 4.2 ⛔ 两个**先前已存在**的门红（**非本窗引入**，已隔离验证）

| 门 | 现象 | 隔离方法与证据 |
|---|---|---|
| `nt_api_contract.py` | **FAIL: 4** — `neobot_computer_lease_grant` / `_status` / `_receipts` / `neobot_stop_all` 已注册但契约表无条目（B 类） | 把 `apps/neobot-desktop/src/{lib,api}.rs` 回退到 `HEAD` 重跑 ⇒ **同样 4 条**；`git show HEAD:api.rs \| rg -c 'neobot_stop_all'` **零命中** ⇒ 与本窗无关。⚠️ 这 4 条是**他窗**在途产物（`neobot_stop_all` 已在前端消费 1 处） |
| `neobot-ui-smoke.mjs` | `page.click('[data-testid="nb-settings-open"]')` 超时 | 把 `neobot-root.tsx` 回退到 `HEAD` 重跑 ⇒ **同样超时** ⇒ 前置已红 |

⇒ **两个门红都不是「我改了才红」**，但也都**不能算绿**。§6 已把它们的修法登记为下一窗第一件事。

## 5. 熔炼取舍

| 外部机制 | 来源 | 裁决 |
|---|---|---|
| 宿主 tab 注册制 | better-sidebar (MIT) | **采纳**（本仓 `TabRegistry` 已有雏形 ⇒ 强化，非新建） |
| `injects()` 依赖驱动 + 判据优先级 | **rutis (MIT)** | **采纳并改码**（`needs` 由装饰字段升为装配期判据；冲突时优先级写成测试） |
| 严格读保留调用点 | **rutis (MIT)** | **采纳并改码**（`SurfaceRejection.stage`） |
| 「诊断快照非原子」这条**限制** | rutis | ⛔ **拒绝抄** —— 我方遍历同一 `Vec`、无并发写 ⇒ 快照原子。抄它等于自造缺陷 |
| 两级权限 restricted/full-access | openhanako (Apache-2.0) | **采纳为形态**：本仓 `nt_plugins` 已有「默认 deny + 显式目录才可见」，语义同构 ⇒ 只补**声明位** |
| `manifest.contributes.{page,widget,settingsTab}` | openhanako | **采纳**为槽位枚举的来源 |
| 插件**不得**加任意面板/自绘 UI/设置页 | **row-bot (Apache-2.0)** | **采纳为禁止项**（`SurfaceKind` 闭合枚举 + 无路径字段 + 前端**不提供** `registerSurface()`） |
| 「装完保持禁用 + 确定性健康检查」 | row-bot | **采纳**（本仓暂无启用开关 ⇒ `full-access` 一律拒并写测试锁住） |
| 组件所有权表（职责 + 不应承担） | **Captain_Who (Apache-2.0)** | **采纳**为 C2 契约 |
| preload 不给通用 escape hatch | Captain_Who | **采纳**（前端只经 `neobot_surfaces` 读清单） |
| 跨语言协议真源单侧 | Captain_Who §8 | **采纳**（Rust 为准 + `nt_neobot_ui_wiring` 门对齐 TS） |
| 「一个插件一个设置入口」+ `order` 占位 | dsh-im (MIT) | **采纳**（`order` 字段；⛔ 不留双入口） |
| fiber / 异步生命周期 / 事件总线 / 跨语言插件 | rutis | ⛔ **不做**（`neobot-ui` 是**同步一次装配**；详见熔炼账 §1B.3） |
| `PageTab = 判别联合` + 标题栏页签行 | bops (FSL-1.1-ALv2) | **仅语义**（`panel-tabs.tsx:17-24` 已实读）。⛔ FSL 非 Apache/MIT，**代码与视觉零搬入** |
| iframe / WebView 插件 UI | openhanako | ⛔ **不做**：与「组件自持组装」冲突；且自持树零 vendored 依赖是硬纪律 |
| `bus.handle` / SKIP 链 / 后台任务 / 官方市场 | openhanako | ⛔ **不做**：本仓已有 `nt_routine`/`nt_capability_market` ⇒ NTS-B10.2 强化即有，不新建平行模块 |

### 5.1 许可裁决（B10.4，唯一硬停）

| 源 | 许可（raw 实读） | 熔炼级别 |
|---|---|---|
| `arcships/rutis` | **MIT**（`LICENSE` raw=200 + API `spdx_id=MIT` 交叉） | 设计级；⛔ 不搬代码 |
| `liliMozi/openhanako` | **Apache-2.0**（`LICENSE` raw=200 首行 + `package.json` 交叉） | 设计级；⛔ 不搬代码 |
| `siddsachar/row-bot` | **Apache-2.0** | 设计级；⛔ 不搬代码 |
| `Tiga001/Captain_Who` | **Apache-2.0** | 设计级；⛔ 不搬代码 |
| `nexu-io/open-design` | **Apache-2.0**（README 明写） | 设计级 |
| `OrgoAI/bops` | **FSL-1.1-ALv2** | **仅思想**。⛔ NeoBot 与 Bops 同属「AI agent 桌面应用」，是否构成 competing 无第三方裁定 ⇒ **从严判** |

⚠️ **rutis 记录真伪的一处不一致**（B10.4 要求记）：README 写「currently 0.8」，
`Cargo.toml` 写 `version = "0.6.0"`，`development-guide.en.md` 页脚写「Applies to 0.3.0」。
⇒ **三处版本号互不相同**。本窗取机制、**不取版本号**。

## 6. 下一窗第一件事（按优先级）

| # | 事项 | 判据 |
|---|---|---|
| 1 | **补 4 条契约条目**（`neobot_computer_lease_*` / `neobot_stop_all`） | `nt_api_contract.py` 转绿。他窗在途，先确认归属再改 |
| 2 | **修 `neobot-ui-smoke.mjs` 超时** | 需先定位 `nb-settings-open` 为何不可点（与本窗无关，前置已红） |
| 3 | **S3：内置四组件改注册挂载** | brief S1 原文；验收 = 截图无回归 |
| 4 | **给 `nt_surface` 加门** | 断言「`assemble_with_plugins` 必须被 `neobot_surfaces` 调用」—— 否则本框架重蹈 D1/D2 的覆辙 |

## 7. 守门纪律（写给下一个窗口）

- ⛔ `SurfaceRegistry::register` 若只剩测试调用方，**本设计即失效** —— 与 D1 同型。
  ⇒ 门：`assemble_with_plugins` 必须被 `neobot_surfaces` 命令调用（已接线，见 §4.1）。
- ⛔ 前端若对 `neobot_surfaces` 的失败静默，组件会「消失且无解释」。
  ⇒ 已实现 C3：渲染「不可用 + 原因 + 重试」（`nb-surfaces-retry` 钩子）。
- ⛔ **载荷形状必须校验**：IPC 桩对所有命令返 `null` 时，
  `got.data.surfaces` 会抛 `TypeError` 并**白屏整页**。本窗已加 `isAssembled()`。
  ⇒ 这条与 `FRONTEND-REBUILD-2026-10-01.md` §1.5 同源，但方向相反：
  **那条说「桩要按类型建模」，这条说「产品不该因为桩写错而崩」—— 两条都要成立。**
- ⛔ `host_bound_needs()` 是**逐字对齐清单**，改任何一处必须同步
  `commands.rs` 调用点与 `surfaces.ts`；已由
  `host_bound_needs_covers_every_builtin_declaration` 测试兜住「内置声明 ⊆ 宿主绑定」。
