# 熔炼总账：宿主装配框架（2026-10-09 · 三轮合流）

> 规则：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1 URL-only / B10.2 熔炼化为已有 /
> B10.3 前置门降级为分流 / **B10.4 记录真伪是唯一硬停**）。
> 取源：**零克隆**（本会话 `git clone` 一次未执行）。全部经 `raw.githubusercontent.com` 实拉。
> 许可核实主路径 = **raw 非 API**（AGENTS.md 硬要求）。
> 本篇 = 本窗两批 + **回炉重挖 2026-10-08 既有 34 源**的合并账。

## 0. 为什么必须回炉重挖既有 34 源（关键判据）

【实测】`docs/architecture/ABSORPTION-BATCH-2026-10-08-NEOBOT-34.md` 的四字段映射里，
**34 源中 22 源被映射到 `NT-*` 能力分支**（MEMORY / ACT / SHIELD / WORLD / IO / MIND / CORE），
只有 `open-design` 一条落在「neobot UI/设计」。

⇒ **那批吸收的是「能力」，不是「应用架构」。** 而本窗的任务是**主体框架**。
同一批源里**至少 6 条含直接的 app 架构机制，当时被降维掉了**：

| 源 | 当时映射 | 被降维掉的架构机制 |
|---|---|---|
| `siddsachar/row-bot` | `NT-CORE（neobot 定位）` | **它有 224 行 `PLUGIN_SYSTEM_V2.md` + 130 行 `CLIENT_PLATFORM.md`**，是全批最密的架构文档 |
| `Tiga001/Captain_Who` | `NT-ACT` | **229 行架构总览，含 6 层组件所有权表** |
| `omnigent-ai/omnigent` | `NT-ACT/orchestrate` | meta-harness + `agent.yaml` 声明式装配 + **harness test bench** |
| `iamlukethedev/Herald-OS` | intake | 「把系统能力作为**正规插件**装进 agent 运行时」的宿主模型 |
| `xmanrui/dsh-im` | `NT-IO/channel` | 「**一个插件、一个设置入口**」+ 设置项 `order` 占位 |
| `nexu-io/open-design` | 「📋 路线图」 | **277 插件 + `open-design.json` 规范（218 行 SPEC）**，被记成「设计工作区」 |

⇒ **元教训（记此档，勿再犯）**：批量吸收若**只按「能力维度」建列**，
「同一语义的应用架构」会被整批降维。⇒ **吸收表的列必须是能力 × 架构两个维度**，
否则第二遍必然重挖。

## 1. 真伪与许可裁决（B10.4，唯一硬停）

| 源 | 可达性（raw 实拉） | 许可 | 熔炼级别 |
|---|---|---|---|
| `liliMozi/openhanako` | ✅ 200 | **Apache-2.0** | 设计级；⛔ 不搬代码 |
| `OrgoAI/bops` | ✅ 200 | **FSL-1.1-ALv2** | **仅思想**（§1.1 从严判） |
| `siddsachar/row-bot` | ✅ 200（3 份 docs） | **Apache-2.0**（README 末段 `Apache 2.0`） | 设计级；⛔ 不搬代码 |
| `Tiga001/Captain_Who` | ✅ 200 | **Apache-2.0** | 设计级；⛔ 不搬代码 |
| `omnigent-ai/omnigent` | ✅ 200 | README 未在头部标（既有批次记 Apache-2.0） | 设计级 |
| `nexu-io/open-design` | ✅ 200（SPEC + agent-adapters） | **Apache-2.0**（README 明写 `licensed under Apache 2.0`） | 设计级 |
| `iamlukethedev/Herald-OS` | ✅ 200 | MIT（既有批次记） | 设计级 |
| `xmanrui/dsh-im` | ✅ 200 | MIT（既有批次记） | 设计级 |
| `omdsh-dev/DSH-better-sidebar` | 既有批次 | MIT | **代码可熔炼**（但本仓自持树零 vendored ⇒ 仍只取设计） |

### 1.1 bops 按从严判（理由必须写清，否则下一个人会当 MIT 用）

README 原文实读：

> The license (FSL) only rules out offering it as a competing product or hosted service,
> and each version becomes Apache 2.0 … two years after its release.

NeoBot 与 Bops 同属「AI agent 桌面应用」。是否构成 FSL 所指
"substantially the same thing" **无第三方裁定**，而违反对价是「整个产品不可用」。
⇒ **按可能构成 competing 处理：只取已实读的架构语义，零代码零视觉。**

## 1B. 回炉第四批：`arcships/rutis`（MIT · Rust 插件运行时 · 87★）

【实测】`raw` 实拉：`README.md`(205 行) / rutis 仓内 development-guide.en.md（181 行） /
`core-features.en.md`(61) / `design-philosophy.en.md`(149) /
（rutis 仓）rutis-dsh/README.md（78 行） / Cargo.toml。API 交叉：`license.spdx_id = MIT`。

⚠️ **记录真伪的一处不一致**（B10.4 要求记）：README 正文写「currently 0.8」，
而 `Cargo.toml` 的 `[workspace.package] version = "0.6.0"`；且
rutis 仓内 development-guide.en.md 页脚自述「Applies to Rutis 0.3.0. Behavior is based on
repository commit `015d48c`」⇒ **三处版本号互不相同**。本窗取机制，**不取版本号**。

### 1B.1 为什么这一批比前几批都重

它是**唯一一个与本仓同语言（Rust）、同形态（应用主体框架）、且已被用于跑 DSH 栈**的源
（（rutis 仓）`crates/rutis-dsh` 整段是「在 rutis 宿主里跑完整 dsh web 界面」）。
⇒ 不是对标参考，是**同型可替**。但也正因如此，**采纳必须更克制**。

### 1B.2 熔炼映射（架构维）

| Source | Pattern（机制，实测原文为据） | NeoTrix 映射 | 判定 |
|---|---|---|---|
| rutis §`injects()` | **依赖驱动生命周期**：插件声明 `injects()`，依赖齐了才 `apply`；provider 被替换时消费方**自己**停→起；⛔ 每次 `apply` 都要**重新查找**依赖 | `SurfaceSpec.needs` 从「声明了没人读」升级为**装配期校验项**（本窗已改，见 §3） | **强化**（本窗实际改码） |
| rutis 状态机 | `Pending → Loading → Active → Unloading → Pending/Disposed`，`Loading → Failed`（**rolled back**） | `AssembledSurfaces` 的二态（ok / rejected）**够用**，⛔ 不引入 fiber 状态机 | **不采纳**（见 §1B.3） |
| rutis | 「每个插件在自己的 fiber 里跑；`apply` 注册的服务/监听/子插件**恰好一次、逆序（LIFO）**清理；加载失败**回滚已注册项**」 | `SurfaceSpec` 是**纯声明**、无资源 ⇒ 零清理面 | **不适用**（无资源可清） |
| rutis | 「宿主**拥有** fiber 树；mount **不**创建 Context、**不**接管 signals/exit」 | C2 契约同构：组件不得拥有宿主几何/生命周期 | **强化** |
| rutis §状态留存表 | 三档留存期：**一次加载 / 跨多次加载 / 跨进程** → 分别放 `apply` / 父插件或独立服务 / 持久存储 | 本窗据此**明确拒绝缓存装配清单**（跨进程 ⇒ 该由前端每次现读） | **强化**（本窗决策依据） |
| rutis §`update(cfg)` | 「**干跑失败则一切不动**；成功才卸载旧实例 + 重载新实例」 | 装配期过滤是**纯函数** ⇒ 天然全-or-无 | **强化**（结构性满足） |
| rutis §严格读 | `require/require_as` 区分**四种**失败：**undeclared / unavailable / out-of-scope / inactive**，且**保留调用点**；并规定两种同时成立时的**优先级** | 本窗 `RejectReason` 六变体**不保留调用点** ⇒ 增 `stage` 字段（本窗已改） | **强化**（本窗实际改码） |
| rutis §诊断诚实 | 「诊断读**不是**原子快照：并发生命周期变动下，一次结果里的状态/依赖/绑定**可能来自不同时刻**；`check` 状态**可能滞后于最后一次门结果**」 | ⛔ **刻意不抄这条限制**：本窗 `assemble()` 是对同一 `Vec` 的单遍同步遍历 ⇒ 快照**原子**。记此差异以免日后被误「补」成异步 | **拒绝抄**（记差异） |
| rutis §诊断 | `injects[].status` 区分 missing / out-of-scope / provider not ready / being removed / rejected by check / check panicked | `RejectReason` 已分六类；⛔ 不加 `check`（本仓无 `check` 阶段） | **部分采纳** |
| rutis §panic | `apply` 的同步/异步 panic **变成插件错误**而非崩溃宿主；`check()` panic 让依赖保持 unready | 本仓 `assemble()` 是纯数据函数、**无 `check`/无可 panic 点** ⇒ 无需抄 | **不适用**（但**记为门**：若日后给 `SurfaceSpec` 加用户回调，此条立刻适用） |
| rutis §Cordis 对齐 | 「96 条原始规格逐条审读；58 条语言无关不变量由**自动化 parity 测试**锁住；每处差异**显式声明**（决策表 + non-port 清单 + 审计记录）」 | ⛔ 不搬 parity 测试；**采纳「差异必须显式声明」这条纪律** | **强化**（记录） |
| rutis `rutis-dsh` | mount 复用 dsh-app-boot 的启动步骤，**不**另建 Context、**不**接管 signals/exit | 与本仓「自持树不接管 vendored 入口」同构 | **强化**（外部佐证） |
| rutis | 跨语言插件 / dylib / WebSocket 多机 / 事件总线四派发模式 | ⛔ **全不做**：本仓组件集合**由后端单一真源装配**，无跨语言需求 | **拒**（见 §1B.3） |

### 1B.3 为什么只采纳两条（克制理由，逐条）

| 拒 | 实体依据 |
|---|---|
| fiber / fiber 树 / 异步生命周期 | `neobot-ui` 是**同步装配**（一次 IPC 拿快照）。引入 fiber = 引入 tokio 依赖 + 一套并发状态机，而本仓当前**零个**组件需要「provider 被替换时自动重载」 |
| 跨语言 / dylib / 多机 | 本仓插件 = `data_dir/plugins/*.json` 里的**子进程工具**（`nt_plugins.rs:139` 已是 std::process 通道）。⛔ 换插件通道会动到 `nt_agent.rs:1433` 的分发路径，风险远大于收益 |
| 事件总线 | `nt_surface` 是**装配期一次性**求值，不是运行时分发。⛔ 引入总线等于把「装配」变成「运行」，与「不缓存、单次快照」的核心决策冲突 |
| 「诊断非原子快照」的限制 | 我方 `assemble()` 遍历的是**同一个 `Vec`**、无并发写 ⇒ 快照原子。**抄这条限制等于自造缺陷** |

### 1B.4 本窗据 rutis 实际改的两处码（不是只写文档）

1. `SurfaceSpec.needs` 由「声明即通过」改为**装配期逐项校验 + 未绑定项进 rejects**。
2. `SurfaceRejection` 增 `stage: &'static str`（**保留调用点**，rutis §严格读）。
   ⛔ 保留了「两种原因同时成立时的优先级」：`stage` 先判，再判具体 reason。
   理由：`plugin_dir` 坏掉时 `needs` 校验根本没跑，界面必须能区分这两者。

## 2. 熔炼映射（能力 × 架构 双维四字段）

### 2.1 架构维（宿主框架 —— 本窗主体）

| Source | Pattern（机制） | NeoTrix 映射 | 判定 | 消费者（R-P79） |
|---|---|---|---|---|
| **row-bot** `PLUGIN_SYSTEM_V2.md` | **插件不得添加任意面板 / 自定义 UI 代码 / JavaScript / provider 运行时 / 设置页**；加载器**拒绝** import `nicegui`/`streamlit`/`gradio`/`webview`；宿主拥有唯一原生 Plugin Center 渲染元数据/权限/设置/密钥/健康检查 | `nt_surface.rs` 的 `SurfaceSpec` **只允许注册宿主已有的渲染器 id**，⛔ 无「插件自绘」这一类 | **强化**（`SidebarTab` 已有雏形） | `assemble()` |
| **row-bot** | `provides` 是**闭合白名单**（`native_tools`/`mcp_servers`/`channels`/`skills`）；`min_row_bot_version` **必填** | `SurfaceSpec::min_host` + `SurfaceKind` 闭合枚举 | **强化** | 同上 |
| **row-bot** | 「装完**保持禁用**，用户审权限 → 配密钥 → 跑健康检查 → 才启用」 | `enabled` 默认 false；`assemble()` 只装配 `enabled` 的 | **强化** | 同上 |
| **row-bot** | 禁用插件 ⇒ 其工具 / 技能 / 渠道**从运行时清单移除**（不是标个 flag 就完） | `assemble()` 返回**有效清单**，前端只渲染清单内的 | **强化** | 同上 |
| **row-bot** | 「Webhook handler 在插件**禁用/卸载/加载失败**时一律关闭」 | 同上，装配期一次判完 | **强化** | 同上 |
| **row-bot** | **健康检查是确定性的**：不得依赖活 provider / 活网络；需真探活的检查「声明但不阻塞确定性测试道」 | 装配诊断**不得**发网络请求；`nt_neobot_ui_wiring` 门同理 | **强化** | 门脚本 |
| **Captain_Who** §2 | **组件所有权表**：每层写「当前职责」+「⛔ 不应承担的职责」。六层（renderer / host-api+preload / main / core-server / core / mcp-client） | `nt_surface.rs` 的 `SurfaceSpec` 写明「宿主拥有几何，组件只排内容」 | **强化** | C2 契约 |
| **Captain_Who** §3 | 「**preload 只暴露固定域和固定方法，不提供通用 IPC escape hatch**」 | ⛔ 本仓**不**给插件通用 IPC 出口；组件只能经 `neobot_surfaces` 读清单 | **强化** | 同上 |
| **Captain_Who** §3 | 「展示用 DTO 是**脱权投影**，不能反向构造执行授权或本机绝对路径」 | `SurfaceSpec` **不含路径字段** ⇒ 前端拿不到工作区绝对路径 | **强化** | 同上 |
| **Captain_Who** §8 | 「跨语言协议的代码真源在 Rust 侧 `methods.rs` + 对应 TS DTO/parsers/fixtures；⛔ 不得只在 Main 复制字符串常量后宣称协议已统一」 | `nt_surface.rs` 是 Rust 真源；前端 TS 类型**手写对齐 + 门校验字段集** | **强化** | `neobot-check-ipc-keys.mjs` |
| **Captain_Who** §4 | 「内存 store 只用于**降延迟或失效通知**；间隙/重启/丢通知必须从 SQLite snapshot/event log 恢复」 | 组件清单**每次 `neobot_surfaces` 现装配**，不缓存 ⇒ 无「缓存漂移」这一类缺陷 | **强化** | 同上 |
| **open-design** SPEC §6 | `specVersion`（规范版本）与 `version`（插件版本）**两个独立字段** | `SurfaceSpec` 的 `spec_version` / `version` 分开 | **强化** | 同上 |
| **open-design** SPEC §6 | 「`od.capabilities` **从最小开始**；受限安装默认只给 `prompt:inject`」 | 默认最小权限；⛔ 不给「万能组件」 | **强化** | 同上 |
| **open-design** SPEC §3 | **工作流分类法**（import/create/export/share/deploy/refine/extend）—— 一条主泳道 | 组件 `kind` 闭合枚举，⛔ 不许含糊 | **强化** | 同上 |
| **open-design** §pipeline | `pipeline.stages[].atoms[]` + `repeat` + **`until`**（重复阶段**必须**给终止条件） | ⛔ 本期不做阶段编排；但**采纳「循环必须带终止条件」这条判据** | 记录 | — |
| **open-design** §6 | 「重复阶段必须含 `until`」→ 同上 | 同上 | 记录 | — |
| **omnigent** | **meta-harness 声明式装配**：`agent.yaml` 一份文件声明 executor/tools/子代理，`tools[].type: function\|mcp\|agent` | 组件清单的**声明式来源**同构；本期只做**内置组件的清单声明** | **强化** | `builtin_specs()` |
| **omnigent** | 「新增/改动 harness 支持 ⇒ 跑 **harness test bench** 核对能力矩阵与实测行为」 | ⛔ 本期零外部 harness ⇒ **本条是给未来的门**：组件清单每加一类，须加对应断言 | 记录 | 门 |
| **Herald-OS** | 「**不 fork** 上游 agent；跑标准安装，把系统能力作为**正规插件** `herald-os-bridge` 装进去」 | 与本仓 `FRONTEND-REBUILD` 路径 B 同构 ⇒ **强化既有裁决**（自研 ≠ 抄上游代码） | **强化** | 既有决策 |
| **dsh-im** | 「**一个插件、一个设置入口**」；设置项 `order: 21` 占位；「插件页面**不再保留旧入口**」 | 组件的设置入口**宿主唯一拥有**，插件只报 `order`；⛔ 双入口 | **强化** | C2 契约 |
| **dsh-im** | 「发送结果**不确定时保留记录并停止自动重试**，避免重复消息」；「明确失败最多尝试 3 次」 | 组件装配失败**不重试**（幂等装配） | **强化** | `assemble()` |
| **better-sidebar**（MIT） | 宿主提供 `registerTab`/`registerFileViewer`，**插件不自绘面板** | 本仓 `TabRegistry` 雏形已在此 | **强化** | 同上 |
| **bops** | 页签 = **判别联合**（`panel-tabs.tsx:17-24` 实读），非字符串数组；首签恒为 CHAT 且**跟随聊天**；`needsYou` / `working` 双状态点 | 页签判别联合 + 状态点 | **仅语义** | 前端装配视图 |
| **openhanako** | `contributes.{page,widget,settingsTab,configuration}`；两级 trust；`minAppVersion` → `incompatible`；**错误隔离**（单插件失败不阻塞启动，标 `failed` 并显示）；**诊断面板**归因 | 槽位枚举 / trust 声明位 / min_host / 逐条 reject 不整体失败 / 诊断可见 | **强化** | 同上 |
| **openhanako** | iframe/WebView 插件 UI、`bus.handle`/SKIP 链、后台任务、官方市场 | ⛔ **不做**（见 §4） | **拒**（有实体依据） | — |

### 2.2 能力维（本批**未新增**，只复核）

回炉结论：那 34 源的能力维映射（22 强化 / 2 intake / 10 设计对照）**本窗复核后维持**。
本窗主题是架构维 ⇒ **能力维零新增**，符合 R-P79（无消费不新增）。

## 3. 化为已有的部分（本会话落地）

见 `NEOBOT-HOST-FRAMEWORK-2026-10-09.md` §4：S1（`nt_surface.rs`）+ S2（IPC 接线）。

**本窗顺带收口的三个实测缺陷**（同型「有能力没接线」，证据见该文 §0.1）：

| 缺陷 | 收口方式 | 吸收自 |
|---|---|---|
| `TabRegistry::register()` 生产零调用方 | 生产改走 `SurfaceRegistry` 单一装配点 | better-sidebar + row-bot |
| `nt_plugins::init()` 生产零调用方 | `neobot_surfaces` 内实调 | openhanako（安装/启用生命周期） |
| `neobot:panel` 前端零消费方 | 装配诊断**显式报出**「已注册命令 / 已装配槽位」 | openhanako 诊断面板 |

## 4. 明确不做（逐条给实体依据）

| 不做 | 依据 |
|---|---|
| openhanako 的 iframe/WebView 插件 UI | 与「组件自持组装」冲突；且自持树**零 vendored 依赖**是硬纪律（`PROVENANCE.md`） |
| openhanako `bus.handle` / SKIP 链 | 本仓零插件间通信需求 ⇒ YAGNI |
| openhanako 后台任务 / 官方市场 | 本仓已有 `nt_routine`（routine）与 `nt_capability_market` ⇒ **已有即强化，不新建平行模块**（NTS-B10.2） |
| bops 的视觉与代码 | FSL-1.1-ALv2 从严判（§1.1） |
| 任一源的逐字代码行 | 自持树零 vendored 纪律 |
| open-design 的 `pipeline.stages` 编排 | 本期无阶段编排需求；**只采纳「重复必须带 `until`」这条判据** |

## 5. 方法论沉淀

1. ⭐⭐ **批量吸收必须建「能力 × 架构」双维列**（§0）：只建能力列会把 app 架构整批降维，
   第二遍必然重挖。**这是本窗最贵的教训**（34 源里 6 条含架构机制，全部被降维）。
2. ⭐ **「禁止项」比「允许项」更值得抄**：row-bot 明确写下**插件不得做什么**
   （不得加任意面板/自绘 UI/设置页），openhanako 明确写下 full-access 开关关着时
   **完全不加载**（不部分加载）。允许清单会随实现漂，**禁止清单是判据**。
3. ⭐ **「保持禁用 + 确定性健康检查」是插件系统的默认态**，不是可选项：
   安装即禁用、健康检查不许发网络请求 —— 这两条让插件系统**可测**。
4. ⭐ **协议真源必须单侧**（Captain_Who §8）：跨语言协议若两侧各写一份
   字符串常量，「已统一」这句话本身就是假的。本仓用 `nt_neobot_ui_wiring` 门兜。
5. ⭐ **同仓自研 ≠ fork 上游**（Herald-OS）：它跑标准 Hermes 安装、把系统能力做成
   正规插件，与本仓路径 B 裁决同构 —— 这是**外部佐证**，可用来对冲内部质疑。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
