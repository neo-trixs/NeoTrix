# P0-4 对齐包：桌面壳会师（2026-10-13，我方发起）

> 收件：nt-desktop 线 owner（`5da25f3ae/14a0c7405/04f7e6b4c/bd59ce3ba` 作者窗）。
> 目标：四个会师点一次对齐，半小时会或异步回复均可；每项已给“现状/选项/我方建议”，
> 你方只需勾选或改判。**在我回复前，请勿重命名以下文件中我方已落字的符号**
> （`NtPluginSurface*`、`nt_identity::*`、`GATEWAY_AUTH_FILE_ENV`），否则交叉改名。
> 我方对称承诺：不对以下你方文件动结构（`nt_desktop.rs`、`unified_cmd.rs`、
> `updater_signing.rs`、`nt_neocli*`），只读。

## 1. 我方已落定（供你方引用，不用重验）

- D-b：`NtDesktopAppManifest.plugin_surfaces` + 结构门（`2cee81571`，30 单测 + 变异）。
  加法 only，你方既有 manifest 照旧解析（`#[serde(default)]` + `deny_unknown_fields` 保留）。
- D-c：`nt_identity` 身份确权（`79f6d5476`，我方 crate，无交叉）。
- R0-1：网关 Bearer（代码在我方工作树、你方 `nt_gateway` 文件里，未提交——见 §5）。
- 正典：`NTH-DSH-REPLACEMENT-ROADMAP` §11（自有市场）/ §12（P0-2 裁决）/ §8 台账加注。

## 2. 待对齐四项（每项：现状 → 选项 → 我方建议 → 请你拍板）

### T1. 表面字段会师点（`plugin_surfaces`）
- 现状：我方已加类型 + 校验 + resolve 透传；你方 `NtClientGen`（gen-client）**尚未**为它生成 TS 类型；`nt-desktop build` 的 stage 未收录表面清单。
- 选项：A. 你方在 gen-client/stage 接上去（推荐：字段已定，只剩消费）；B. 字段打回重议。
- 请拍板：A 是否接？若接，`--template tauri`（`bd59ce3ba`）的模板是否同步收表面槽位？期望：3 天内答复，R4-0 spike 要用。

### T2. catalog 命名空间（67 命令多为 `neocodex_*`）
- 现状：neobot UI 要调的是会话/表面/市场命令；直连 neocodex 名等于把别家产品名写进我方 UI。
- 选项：A. 另起 `neobot_*` catalog（映射层转调，neocodex 原样保留）；B. 就地改名（破环别家引用，禁）；C. 前端调时加前缀适配（脏）。
- 我方建议 A，映射表我方可写（新文件，零碰你方代码）。
- 请拍板：A 是否可？映射表放谁家（我方 `nt_desktop` 侧或你方 `unified_cmd` 侧）？

### T3. events 复核（台账 §2.1“不做” vs `NtEventRegistry` 已存在）
- 现状：注册表有单测 + 生产接线；台账字面“不做”。我方正典 §8 已记“待复核不断言”。
- 选项：A. 留（改台账 §2.1 为“已实现”，你方改一行字）；B. 删（你方删代码 + 测试，我方不动）。
- 请拍板：A/B 二选一。**在我收到答复前，我方新代码不注册新事件**（已自律）。

### T4. `src-tauri` 重建归属（R4-0 spike 前置）
- 现状：`5c02e738e` 已归档删除；`nt-desktop build` 只到 stage（“原生打包尚未接线”自述）；R4-0 spike 需要一个 Tauri 工程家。
- 选项：A. 重建 `src-tauri/`（本仓，spike 用完即转正）；B. 另起目录（如 `desktop-tauri/`）；C. 你方已有计划（请指路）。
- 请拍板：A/B/C。若 A/B，我方 spike 自带脚手架，你方 review 即可。

## 3. 共享文件拆分提交协议（本次提议，长期有效）

以下文件两窗各有未提交 hunk，**任何一方 `--only` 都扫不干净**，提议按此序收敛：

| 文件 | 你方 hunk | 我方 hunk（已验证） | 提议 |
|---|---|---|---|
| `nt_gateway/mod.rs` | pairing 主体 + `dsh_api_url` 回填 | R0-1 Bearer 整块 | 你方先提交 → 我方 rebase 式跟进（或你扫走我方块，`log -S` 可查） |
| `nt_http_engine.rs` | hotplug（@542）+ 回填（@1767） | dsh schemas + 单测 | 同上 |
| `bin/neobot.rs` | 近 3 分钟有保存（内容待认） | 1 行 `bearer_token: None`（编译必需） | **我方这 1 行请你方顺手带入**（无它 bin 编不过）；或告诉我你何时静，我来拆 |
| `nt_desktop_shell.rs` | 无（我方 D-b 后你方未动） | D-b 整块（已提交 `2cee81571`） | ✅ 已结 |

## 4. 我方下周输入（供你方排期参考）

- R4-0 spike（Tauri 点亮）待 T4 + D1（D1 已批 Tauri）→ spike 动工会提前 1 天打招呼，不搞突袭构建。
- 投票流水线索引器（R2-2）只读 npm + 本地 registry，不碰你方文件。
- 中继传输（D-c2）复用 R0 Bearer 通道，动我方 crate 为主。

## 5. 落盘与回执

- 本文件 `docs/sessions/2026-10/handoff-p04-desktop-alignment-2026-10-13.md`（白名单，可入库）。
- 请回复格式（跟帖或口头转我窗都行）：`T1-A/T2-A(映射放X)/T3-A/T4-A + §3 表确认`。
- 我方联系上下文：本窗持有 M4/R0-1/P0 全链证据，`git log -S` 可自查任一符号归属。
