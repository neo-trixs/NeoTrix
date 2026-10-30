# 桌面壳 1:1 重写路线（2026-10-13，用户拍板"壳要做"）

## 0. 许可红线（B10.4，先于一切代码）

| 源 | 许可实测 | 1:1 边界 |
|---|---|---|
| dataelement/dsh-desktop（Electron） | MIT（LICENSE 文件实读） | 结构/行为可 1:1（Safe Mode/`.dshpreset`/配对桥/诊断恢复） |
| dsh-tauri/deepseek-harness-desktop（Tauri，18 packages/） | **MIT + 非商用附加**（`LICENSE.details` 在仓库根） | 只取设计（13 插件分工/运行时管理/档案模型），**UI 文案视觉与代码零搬运** |
| mygo / tinyjsapp / reui（已吸收） | MIT | 形态层已落（nt_desktop_shell/IPC/背压/契约三件套）；mygo 原生 UI 与 txiki 运行时**拒绝**（无挂载点） |

## 1. 正典继承（不辩论，直接用）

- **D1=Tauri**（R4 前置落定）；**§11 自有 13 包 T0–T3 + 退役 3**；密钥 per-neobot 身份制。
- nt-desktop 框架：manifest/校验/TS 客户端生成/stage 已闭环；缺的只是运行时发射。

## 2. 本窗交付（`nt_desktop.rs`，单文件）

- **P0 `--template tauri`**（已入库 `bd59ce3ba`）：tauri.conf/Cargo/build.rs/main.rs
  （3 命令与 manifest 逐一对应，剪贴板诚实报未接线）/capabilities；2 单测；
  真二进制 e2e（init→13 文件→validate 过）。
- **E1.1 真编译缺口修复**：`generate_context!` 硬要 `icons/icon.png` ⇒
  68 字节占位 PNG（CRC 机算）+ 单测断言存在；脚手架 `cargo check` EXIT 0。
- **`--icon <png>`**（写完待验）：PNG 签名门 → 原样拷入覆盖占位；非 tauri 用它
  直接拒绝；4 单测。**被他窗 `nt_secrets.rs` 编译红阻断，未跑**。
- **`neobot-spiral/` 品牌槽**：`draw_spiral_icon.py`（改编 pixel-dragons，
  原文件不动）→ `master-1024.png`（程序化，目检贴参考图第二版）→
  `spiral.iconset/` 10 件 + `icon.icns`（尺寸/类型已验）。

## 3. 1:1 映射（DSH 壳面 → neobot 挂载）

| DSH 壳面 | 落点 | 状态 |
|---|---|---|
| 13 内置插件 | §11 T0–T3 | 待排期 |
| 运行时/内核管理 | provider + 降级链 | ✅ 有 |
| 档案/数据目录 | data_dir + SQLite + 原子 rename | 形态有 |
| Safe Mode/诊断恢复 | P2-2 回退记账 + Adjust 语义 | 设计就绪 |
| 配对桥/手机 | booth 已入库，路由待贴 | 见 P1 |
| 更新器 | minisign + CVE 经验 | ✅ 有 |
| `.dshpreset` | `assess_import` 已入库，导入 CLI 待接 | 半块 |
| 桌宠/主题 | S3 无底洞，R4a 后 | 延后 |

## 4. 待办（按序）

1. `--icon` 单测跑绿（等 `nt_secrets.rs` 修好）→ 与图标资产一起提交。
2. 脚手架 src-tauri 真 `tauri build`（要网，另立项；`doctor` 探针已确认 CLI 在位）。
3. 占位图标换品牌主稿时给 validate 加门（当前仅注释，无检查）。
4. P1 neobot-shell 脚手架 → P2 T0–T1 → P3 市场安装器 → P4（见 ROADMAP-EMITTER）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
