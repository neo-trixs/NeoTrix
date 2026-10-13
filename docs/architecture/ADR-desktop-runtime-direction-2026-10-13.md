# ADR-桌面运行时方向（PROPOSED，待主人裁决，2026-10-13）

> **状态**：草案，非决议。起草依据：mygo/tinyjsapp/reui 三仓熔炼 + Dioxus/Freya/Tauri 现状搜索
> （2026-10-13）+ 本仓桌面现状实测（`src-tauri/`、`neocodex-frontend/` 不在位，`neotrix-tauri`
> 包不在 workspace）。**拍板前不写运行时代码**——方向未定时的任何实现都是 premature。

## 背景

`nt-desktop` 框架已闭环 authoring 链（manifest/校验/客户端生成/stage），但三处明确留白，
全部卡在同一个问题上：**窗口实际跑在哪里**。

- `build` 只 stage，原生打包 skip-with-note（hdiutil/tauri 在位但未接线）。
- `dev` 无 HMR（无 live runtime）。
- reui/tinyjsapp 组件吸收停在形态层（无消费点，硬接 = 零读点）。

## 选项

| 选项 | 内容 | 证据 |
|---|---|---|
| A. Tauri-webview 优先 | 脚手架发射 Tauri 项目（tauri.conf + 生成 handler 接 `tauri_catalog`）；`build` 调外部 `tauri` CLI；更新器走 minisign 既有模块 | house 遗产（`unified_cmd` 即 Tauri 命令面）；生态最大；CVE-2026-95625 修复经验可直接抄（`requireSignedVersion`）；本机 `tauri` CLI 在位（`nt-desktop doctor` 实测 ok） |
| B. Dioxus-desktop | Rust 单语言，<5MB，wry 系（与 Tauri 同系）；`dx` 工具链 | 24.5k★；与"Rust 一门语言走到底"目标最配；但是**新依赖 + 新域**，且其菜单/托盘抽象仍在补齐中（docs.rs 自述） |
| C. 维持运行时无关 | 框架只到 stage 为止，打包/运行永远委托外部 | 零风险；但 `build`/`dev` 永远半成品，组件吸收永远 design-only |

## 起草人建议（非决议）

**A 优先、C 保底**：脚手架加 `--runtime tauri` 模板（默认），`build` 在 `tauri` 在位且
manifest 声明时透传调用（缺失即 skip-with-note，不变）；B 记为备选，不引依赖、
不写代码，只留本 ADR 一节。理由：A 的每一步都有已验证的挂载点（命令面、签名器、
doctor 探测），B 的每一步都是新域。

## 待裁决

- [ ] 选 A/B/C（主人）
- [ ] 若选 A：首个 Tauri 模板的最小 handler 集（建议只含 window_*/clipboard 5 条已验证命令）
- [ ] 若选 B：先立 spike（NTS-G02，≤4h 只读探针），不直接进框架
