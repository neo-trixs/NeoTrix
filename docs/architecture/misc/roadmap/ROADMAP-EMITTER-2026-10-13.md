# Emitter 架构路线图（2026-10-13，用户拍板方向）

> 总纲：nt-desktop 永恒层只出 manifest/校验/客户端；Tauri/TUI/IM 全是 emitter。
> 业务逻辑碰 Tauri API 即架构事故。D1=Tauri 是"挂载点最多"的局部最优，
> 每年重跑判据表（触发器见 E5）。

## E0 · 收尾（等他窗）
- 配对桥路由待贴（工作树已备 ~92 行；等 `nt_gateway/mod.rs` 那 +6 行先入库）
- 加密三接口确认（X25519 并置钥 / 委托 `chat` scope / lock 版本）→ 实施信封

## E1 · emitter 地基（不依赖他窗）
- E1.1 Tauri 模板真编译验证（有网）：脚手架内 src-tauri `cargo check` 过
- E1.2 反 Tauri 直调门：模板生成物之外 `rg "tauri::"` 零命中（业务逻辑只走 `unified_cmd`）
- E1.3 TUI emitter spike（R4a 只读伴侣，NTS-G02 ≤4h 封顶）

## E2 · 壳表面（消费已入库后端）
- manifest surfaces：settings / plugins / market / scheduler / archive
- 市场页 ← `listable/blocked` + `assess_import`（Block 禁/Warn 显式确认）
- 用量页 ← `render_usage`（禁费用口径混入）
- 配对页 ← booth（扫码+倒计时+锁定提示）
- 审批页 ← Comparison 面板 + 三档横幅
- 门：空态诚实（无数据说无数据，不印 0）

## E3 · T0–T3 包重写（§11 分级，逐个独立门）
- T0：neobot-dsh-capabilities / neobot-control / log-bridge（M4 已同形）
- T1：preset-transfer / onboarding（喂 R4a）
- T2：workbenches / office / image-generation / ppt-runtime
- T3：市场安装器（拱心石，Rust+generations+Ed25519 → pnpm 可删，删前全量回归）
- 退役 client-ui / hmr-fallback / gis（R4d 后）

## E4 · 硬化（穿插）
- 插件二进制 sha256 pin · RTK 统计落账 · CHAIN2 主循环（高风险单独立项）
- 备份原子 rename 推广 · provider 扩表（76 家形态）· telemetry 默认关 + 0600/0700

## E5 · 年度复议机器
- D1 判据表版本化（判据比结论长寿）· TODO/日历立项 · 触发器：
  Dioxus 1.0 / webview 政策变动 / 第二个生产级 Rust 原生应用

## 通用执行纪律
T0（槽+归属+静默）→ 最小改 → 单测先红后绿 → 变异 → lock audit →
`--only` 显式提交 → `show --name-only` 自查。跨他窗文件先 design-only。

---

## 附：执行状态快照（2026-10-13 本窗末，7 提交已入库）

已入库：P0 模板（`bd59ce3ba`）· E1.1 真编译（占位 PNG）· 审批三件套 / patch 热禁用 /
禁用门接线 / 降级链 / RTK 五规则+接线 / 用量看板 / 信任评估 / 配对 booth /
聊天加密信封（`4a4c8d130→db7584343→72a4ce58b` 链）。

### T-A 在手待提交（本窗，门全绿可提）
- T-A1 `--icon <png>` 模板参数（PNG 签名门 + 原样拷入 + 4 单测；被他窗 lib 红阻断过，已随 vault 修复解阻，待复跑）。
- T-A2 `neobot-spiral/` 品牌资产（程序化主稿 + iconset 10 + icns，已验尺寸类型）。
- T-A3 vault 去门修复（`mod vault` 移出 sandbox 门，+3/−1；**等原主认领**，本窗不主动提）。

### T-B P1 壳脚手架（下个可动手块，无他窗依赖）
- manifest surfaces 声明：settings / plugins / market / scheduler / archive。
- 四页接已入库后端：市场页（`listable/blocked` + `assess_import`）/ 用量页
  （`render_usage`）/ 配对页（booth 扫码+倒计时；路由待贴见 T-D）/ 审批页
  （Comparison + 三档横幅）。
- 门：空态诚实；占位图标换主稿时 validate 加门（P1 待办已记）。

### T-C T0–T3 包重写（§11 分级，逐个独立门）
- T0：neobot-dsh-capabilities / neobot-control / log-bridge（M4 已同形，只补壳面挂载）。
- T1：preset-transfer（导出走 `PresetPackage`，导入走信任门）/ onboarding。
- T2：workbenches / office / image-generation / ppt-runtime。
- T3：市场安装器（拱心石：Rust + generations + Ed25519 → pnpm 可删，删前全量回归）。
- 退役 client-ui / hmr-fallback / gis（R4d 后）。

### T-D 阻塞项（归属他窗，定时探，不硬等）
- 配对桥路由待贴（工作树已备 ~92 行；等 `nt_gateway/mod.rs` 那 +6 行先入库）。
- 加密三接口：`nt_identity` 已入库（`79f6d5476`），X25519 并置/委托 `chat`
  scope/lock 版本三问**现已可读码自答**，下窗开工前先读后定（不预设答案）。
- SafeMode 重试（等树静 + 构造点协调；回退记录即施工图）。
- preset 导入 CLI（`bin/neobot.rs` 干净，可随时做）。

### T-E 硬化穿插（见缝插针，单项半小时级）
- 反 Tauri 直调门（模板生成物外 `rg "tauri::"` 零命中）。
- 插件二进制 sha256 pin · RTK 统计落账（`_rtk` 接用量账本，先定 schema）。
- CHAIN2 主循环逐 lane 试错（高风险单独立项，先读 `run_agent_loop` 全貌）。
- 备份原子 rename 推广 · provider 扩表（76 家形态）· telemetry 默认关 + 0600/0700。
- 记忆/自更新勘查（Lorca MEMORY.md 对位，本窗未读，如实标记待勘查）。
- 脚手架 `tauri build` 真打包（要网 + 签名，另立项）。

### T-F 年度复议机器
- D1 判据表版本化 · TODO/日历立项 · 触发器：Dioxus 1.0 / webview 政策变动 /
  第二个生产级 Rust 原生应用。任一命中即开 ≤4h spike。
