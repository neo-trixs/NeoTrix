# GUI 方案决议（2026-10-15）：Tauri 留任，Slint 待命，Maka 出局，eleven 取设计

> 问：`slint-ui/slint` vs `apache/maka#rust-preview`，哪个做 neotrix 的 GUI？
> 兼答：`Zfinix/eleven`（GPUIX + React）在本问题里的位置。
> 前提：D1 = Tauri（2026-10-13 已落定）；R4a 只读伴侣 + R4c-1 设置读面已落 `src-tauri/`；
> 本仓 MIT（`LICENSE` + workspace `license = "MIT"`）。

## 1. 先纠品类（三个 URL 不是同一个问题）

- **Slint**：Rust 原生声明式 UI 工具包（1.12：WGPU/iOS/Figma tokens）。**唯一的真 GUI 选项**。
- **Maka `rust-preview`**：不是 GUI 技术 —— 是 Maka 原生 CLI 的**非官方实验性 npm 分发**
  （个人 fork `M4n5ter/maka-agent` 分支 `feat/runtime-host-rust`，声明与 ASF 无关）。
  Maka 本体是 TypeScript/Electron agent workspace（与 DSH 同类：**竞品/参照设计**，
  不是工具包）。本分支无任何可吸的 GUI 物料。
- **eleven**：agent 为核心的 macOS 逆向 app；UI = React + TS 经 **GPUIX 在 GPUI 上原生渲染**
  （Apache-2.0）。有 GUI 技术含量，但：macOS-only、第三方桥早期、拖入 Node/Bun 链。

## 2. 决议

- **Tauri 留任**（D1 重申）：R4a/R4c-1 已落、updater 签名（T9-sign）已接、MIT 链干净。
  此时换壳 = 重写已验表面 + 丢签名/补全基建，收益纯属猜想。
- **Slint 待命，不引入**：MIT 仓走 Slint 只有 Royalty-free 一条路（GPLv3 会强制整产品
  GPL，与 MIT 分发冲突；Royalty-free 免费但欠一个署名构件 + SixtyFPS 单点依赖）。
  路是通的，但**没有被证实的问题**值得现在付这笔钱。触发器（任一成立才起 spike）：
  ① webview 冷启动/内存被实测证伪且调优无解；② 离线单文件分发被 webview 挡死；
  ③ 某表面被证明“非原生不可”（如全局悬浮取词条）。触发前不加依赖。
- **Maka 出局**（GUI 维度）：继续当架构参照（单 Runtime Host 权威、log 即运行时、
  SQLite 作战状态——三条与本仓现方向一致，是验证不是新活），`rust-preview` 分支零动作。
- **eleven 取设计，不取桥**：GPUIX 桥不用（macOS-only + 早 + 与 Tauri 路线相斥）；
  取三条工作台设计律进 R4c-2/R4d（见 §3）。

## 3. eleven 设计律（R4c-2/R4d 验收用，不另起活）
1. **agent 可操控窗口**（MCP 工具：打开函数/切换视图/重命名/加注/提补丁）—— 对应本仓：
   workbench 操作必须有机器可调的同语义入口（CLI 已有大半，UI 不得是唯一路）。
2. **控制权在人**：每一次更改带作者 + 可撤销；agent 的字节级改动以**建议**出现，
   由人接受/拒绝 —— 对应本仓：写面操作（R4c-2 设置变更、批注）走确认页，不静默落库
   （与 credentials 显式确认律同源）。
3. **原始文件绝不动**（eleven 写打补丁副本）：对应本仓 copy-out 纪律（R3 已立）与
   导出语义 —— UI 上的“保存”必须能回答“原位动了什么”，答不上来就不许有保存键。

## 4. 与待办关系
- R4c-2（设置写面 + 审批队列 UI，T-R4b-1 回收点） Rahm 不变，验收加 §3 三条。
- Slint 触发器未成立前，任何“换 Slint 重写”提案直接引用本文驳回，不重议。
