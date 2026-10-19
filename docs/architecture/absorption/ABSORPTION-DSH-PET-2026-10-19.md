# ABSORPTION-DSH-PET-2026-10-19

> NTS-B10 URL-only 熔炼 · **化为已有**（并入既有 `nt_pet`，零新建模块）· **同会话接生产（R-P79）**。
> 上游：`PC2005-cloud/dsh-pet`（MIT；`git clone --depth 1` 取件 284MB，`LICENSE` 实测
> `MIT License / Copyright (c) 2026 PC2005-cloud`；只读 `src/shared/*.ts` 五件）。
> 落地：`crates/neotrix-neobot/src/nt_pet.rs`（运动学 1360 行 + 17 测试，805→2165 行）
> + `desktop-ui/src/main.rs`（5 条 IPC）+ `parts/{02,05,10}`（空会话态吉祥物）。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `PC2005-cloud/dsh-pet` —— 桌面宠物（Electron/Tauri 宿主 + React 渲染 + 物理拖拽/甩抛） |
| 许可 | **MIT**（raw `LICENSE` 实测：`Copyright (c) 2026 PC2005-cloud`） |
| 关键件（读过全文） | `shared/physics.ts`（523 行：弹簧/拖拽采样/估速/抛掷步进/Q 弹/互撞）· `shared/displays.ts`（工作区**并集**几何，非外接矩形）· `shared/motion.ts`（planMove / anchorPixel）· `shared/pickers.ts`（加权抽取）· `shared/constants.ts`（640×360 参考画布、HIT_BOX） |
| 产品形态 | 窗口级宠物：拖拽跟手、松手甩抛、撞墙/落地反弹、多屏并集放行、角落锚定、按状态切帧（8 列 × 9/11 行） |
| 本仓既有基础 | `nt_pet.rs` 已有**内容面**（清单/导入/精灵图/播种，805 行）但**零消费方**；运动学完全缺失 |
| 熔炼焦点 | 把「宠物的物理与几何」做成核内纯函数，并给既有内容面接上真实消费者（空会话态吉祥物） |

## §1 熔炼映射

| # | Pattern（机制） | NeoTrix 节点 | 判定 |
|---|---|---|---|
| 1 | **弹簧跟手**：`SPRING_K=200 / C=30`，`spring_step(v,x,target,dt,power)` | `nt_pet::pet_spring_step` | **接线 · 落地**（库级；拖拽跟手由指针直接定位，弹簧供后续惯性跟手） |
| 2 | **松手初速估计**：200ms 轨迹、150ms 窗口、端点均值 + 峰值加权 0.5、分段 dt≥8ms 合并、末段加速度增益（/8000 上限 0.6）、软钳速 3600、死区 500 | `pet_trim_trail` / `pet_estimate_release_velocity` | **接线 · 落地**（壳层把拖拽采样原样送核，瞬移/停顿都判 None） |
| 3 | **抛掷步进**：重力 1400、恢复 0.78、地面摩擦 2.5、`MAX_STEP_DT=0.05`、静止判据 `|vy|<40 && |vx|<15` | `pet_throw_bounds(_in)` / `pet_throw_step` | **接线 · 落地**（应用内单栏矩形；前端 rAF 回放批量采样） |
| 4 | **多屏并集几何**：工作区是各显示器矩形的**并集**（不是外接矩形）；越界侧用完整面板探一像素，有邻屏则原样放行 | `pet_throw_space` / `pet_screen_of_box` / `pet_throw_step_region` | **库级 · 落地（应用内暂未消费）** —— 见 §3：独立桌宠窗才用得上；⚠️ 不谎称生产在用 |
| 5 | **Q 弹**：压缩/过冲分段（0.45 分界，上限 1.12），落地压缩随冲击速度 300→1500 映射 | `pet_squash_scale` / `pet_landing_squash` | **接线 · 落地**（前端 CSS 动画承载视觉；曲线与落地映射在核内可测） |
| 6 | **宠物互撞**：质量 ∝ size²、e=0.995、法向一维动量重分配、切向保留 | `pet_collide` | **库级 · 落地**（多宠同屏前无消费；见 §3） |
| 7 | **漫游**：`planMove`（左右最小/最大距离、margin、半宽、sideAllow；并集下两缘都要落在某块屏） | `pet_plan_move` | **接线 · 落地**（每 11s 一次；判不出落点 = 不动） |
| 8 | **角落锚定**：`anchorPixel`（四角 + 边距，`resolveRect` 归一到并集内） | `pet_anchor_pixel` | **库级 · 落地**（当前吉祥物固定左下；四角供后续拖放记忆） |
| 9 | **加权抽取**：`pickWeighted`（总权、顺序命中、r 夹取） | `pet_pick_weighted` | **接线 · 落地**（漫游行为转移：不动/左/右 = 6/2.5/1.5，核内抽） |
| 10 | **宿主渲染与状态机**：React 组件、sprite 行/帧映射（idle/walk/throw…）、webm 转码、配置面 | —— | **不吸收**（宿主技术栈不同；我方渲染面是 Tauri webview + 纯 CSS，帧映射等有宠包多行动画时再说） |
| 11 | **宠包资产**（284MB：webm/png/psd） | —— | **不吸收**（体积 + 美术授权范围需单独核实；MIT 覆盖代码不自动覆盖美术资源） |

## §2 接线（落地细节）

**核内**（`crates/neotrix-neobot/src/nt_pet.rs`，全部 f64 纯函数、无 I/O）：

- 几何：`PetRect` + `pet_rect_right/bottom`、`pet_point_in_rect`、`pet_index_at_point`、`pet_nearest_index`、`pet_resolve_rect`、`pet_clamp_point_in_rect/to_region`、`pet_bounding_rect`、`pet_region_hole_ratio`；
- 物理：`PetPhysicsParams::default()`（1400 / 0.78 / 2.5 / ceiling_bounce=true / throw_power=1.0）+ 20 个 `PET_*` 常量（含 `PET_MAX_THROW_SPEED=3600`、`PET_REST_VY=40`、`PET_REST_VX=15`）；
- 运动：`pet_spring_step`、`pet_soft_clamp_speed`、`pet_throw_velocity`；
- 估速/步进/区域：`PetDragSample` → `pet_estimate_release_velocity`；`PetThrowState/Bounds/Step` → `pet_throw_step`；`PetThrowSpace` → `pet_throw_step_region`（逐屏 AABB、面板探测、锁定屏、越界索引退回不锁定）；
- 表现/交互：`pet_squash_scale`、`pet_landing_squash`、`PetCollider` + `pet_collide`；
- 漫游/选择：`PetCorner` + `pet_anchor_pixel`、`pet_plan_move`、`pet_pick_weighted`。

**壳层 IPC**（`desktop-ui/src/main.rs`；`pet_root(data_dir)` = `<data_dir>/pets/<source>`）：

| 命令 | 作用 | 消费方 |
|---|---|---|
| `pet_list` | 列宠包（codex 面；空目录 = 空列） | 启动时探测「有没有宠包」 |
| `pet_asset` | 读精灵图 data URL + 列/行 | 有宠包 ⇒ 换掉内置海豚 |
| `pet_throw_path` | 拖拽采样 → 核内估速 → 60Hz 批量轨迹（≤6s，含反弹/落地/静止） | 松手回放（一次 IPC，前端 rAF 消费） |
| `pet_wander` | 核内 `plan_move` → 目标中心 x | 漫游落点 |
| `pet_pick` | 核内 `pick_weighted` | 漫游行为转移 |

**产品面**（`parts/05` + `parts/02` + `parts/10`）：空会话态左下角 56px 吉祥物（内置 🐬，有宠包则用其精灵）——
拖拽跟手、松手甩抛（撞边/落地按核内物理）、点击 Q 弹、每 11s 按权重决定是否漫游。
**有消息/事件卡立即收起**（`loadMessages` / `appendFlowEvent` / 线程空态互斥），不占对话正文。

**测试**：`nt_pet` 25 测试全绿（原 8 + 新 17），覆盖：单屏区域步进 ≡ 普通步进、左右墙恢复系数、
地面摩擦/静止、`ceiling_bounce=false`、估速四类拒绝 + 方向 + 速度上限、trim 200ms、
squash 两端/过冲、landing 单调、L 形空洞最近屏、互撞速度交换/分离 None、漫游单屏越界/骑缝/并集空洞、
加权首末段、跨屏放行（相邻两屏过缝不反弹）、缝外反弹、任务栏面板放行。

**本次顺带修的真缺陷**（R7 探针取证时发现）：设置面板跨 tab 保留 `scrollTop`，
「模型」表单可停在窗底外（点字段落窗外 ⇒ 焦点留在上一格、粘贴覆盖上一格的值）。
产品面修 `setSettingsSection` 归零滚动；探针面加「窗内预检」（窗外不点）+ 兜底滚到顶。

## §3 演化账本（ledger-intake）

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 独立置顶桌宠窗（多屏并集/跨屏甩抛/角落记忆） | neobot 做窗口外宠物时 | `pet_throw_space` + `pet_throw_step_region` 已实现并测过：边界取身体中心所在屏；越界侧用完整面板探一像素，有邻屏原样放行；锁定屏两轴都不探测；`pet_anchor_pixel` 四角锚定 |
| 精灵帧动画（8 列 × 9/11 行；idle/walk/throw 行映射） | 宠包带多行动画且前端要按状态切帧时 | 上游 `client/pet.ts` 的 `decideAnim` 与行映射未移植（宿主渲染面不同）；`pet_asset` 已返回 `columns/rows`，前端当前只画首帧 |
| 宠包导入 UI | 用户要从界面装宠包时 | 内容面 `import_pet`（base64 zip、32MB/512 条目/128MB 解后、zip-slip 与链接条目拒绝）已在库内，CLI 可达；桌面 UI 未开入口 |
| 多宠互撞 | 同屏多只宠物时 | `pet_collide` 已实现（质量 ∝ size²、e=0.995） |
| 惯性跟手（弹簧） | 拖拽改为「目标点 + 弹簧追」而非直接定位时 | `pet_spring_step` 已实现；当前壳层用指针直接定位（更省 IPC） |

## §4 注记（口径与勘误）

- **克隆口径**：`git clone --depth 1`（284MB），只读 `src/shared` 五件；未跑上游构建、未装其依赖。
  284MB 主要来自 `assets/`（webm/png/psd）——**未入库**。
- **诚实边界**：应用内物理走 `pet_throw_step`（单栏矩形）；多屏 `throw_step_region` 目前**只有库级 + 测试**，
  不是「生产在用」。本档不把库级实现记成已消费。
- **数值照抄不照改**：1400 / 0.78 / 2.5 / 3600 / 200 / 30 / 500 / 40,15 / 0.55 与上游一致；
  单位是「px 与秒」（上游参考画布 640×360、参考宽 462）。
- **资产授权**：代码 MIT；美术资产（角色形象/webm）**未随代码入库**，将来若要引入需单独核实授权范围。
- **与内容面的关系**：内容面（清单/导入/资产/播种）是上一轮已吸收的 `dsh-harness-desktop 0.19.1` 协议；
  本次不重写，只补运动学 + 给内容面接上消费者（`pet_list`/`pet_asset`）。
