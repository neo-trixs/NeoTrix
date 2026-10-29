# Handoff — Codex @-mention 吸收 / composer 缺陷修复（2026-10-27）

## 窗口声明（开工前声明，AGENTS.md「同文件不并行改」约定）

本会话**只动**这两个文件：

- `desktop-ui/parts/15-composer-css.html`
- `desktop-ui/parts/16-script-composer.html`

未触碰 `02-main-css.html` / `05-main-panel.html`（他窗 WIP），未改任何 `.rs`。

## 做了什么

**1. `@` 引用附件面板（吸收 Codex composer 的 @-mention 形态）**

- 触发：光标前最后一个 `@` 到光标之间无空格 ⇒ 引用模式（与 `/` 命令模式互斥）。
- 数据源：`attachment_list`（真实 Tauri 命令，已在 `desktop-ui/src/main.rs` 接线）。
- 交互：`↑`/`↓` 选择、`Tab`/`Enter` 完成、`Esc` 关闭、鼠标悬停同步高亮。
- 完成动作：把光标前那个未闭合的 `@token` 替换为真实附件名，光标落到文件名之后。
- ⛔ **不伪造目录树**：后端没有 `list_dir` 的 Tauri 命令（已核实 `desktop-ui/src/main.rs` 的
  `generate_handler!` 列表，76 个命令无 `list_dir`）⇒ 面板只列本会话已有附件，
  不装「可遍历任意路径」的 omnipotent 面板。这是有意的降级，不是漏做。

**2. 修一个真缺陷：静态预览下 @ 面板撒谎（AGENTS.md「报 PASS 比报东西更危险」）**

原实现把三种失败都渲染成「本会话暂无附件」：
- 无 Tauri 桥（静态预览必然如此）
- 没选会话
- 附件接口报错

⇒ 用户看到「没有附件」而真实原因可能是「接口根本没通」。已改成四态分报：

| state | 面板文案 |
|---|---|
| `no-bridge` | 静态预览无附件接口（发送走 Tauri 桥） |
| `no-convo` | 先开始一段对话，再 @ 引用附件 |
| `error` | 附件列表读取失败 |
| `ok` 且空 | 本会话暂无附件（+ 号添加后可用 @ 引用） |
| `ok` 有项但不匹配 | 无匹配附件 |

**3. 修一个静默 bug：拖拽投递后托盘不刷新**

`16-script-composer.html:394` 原来调 `refreshAttachments()`，而真实函数名是
`refreshAttachTray`（定义在 `10-script-chat.html:99`）⇒ `typeof` 守卫静默跳过，
拖进来的文件托盘不显示。已改为优先 `refreshAttachTray()`，保留旧名兜底。

**4. 提示行补 `@ 引用`**（`16-script-composer.html` 的 `composerEnsureHint`）。

## 验证（真窗探针，非手推）

用 Playwright + Chromium 实开 `desktop-ui/prototype/index.html`（登录后）：

- `node --check` 拼装后 JS：PASS。
- CASE 1 无桥：`@` ⇒ 面板出「静态预览无附件接口（发送走 Tauri 桥）」✅（修复前是假的「暂无附件」）
- CASE 2 有数据：`@re` ⇒ 过滤出 `report.pdf`；`Tab` ⇒ 输入框变 `@report.pdf`、面板关闭 ✅
- `/sea` ⇒ slash 面板过滤出 `/search`，`↑`/`↓`/`Tab` 通（原有功能未回归）✅
- 提示行文案含 `@ 引用` 与字符计数 ✅
- 无 `pageerror`。

## ⛔ 未提交 + 阻塞项（交接给下一窗）

**契约门 `nt_ui_contract.py --check` 红，但不是我的改动造成的。**

`ui-contract.json` 的 stale 文件集 = `00-login-script.html` / `01-head.html` /
`02-main-css.html` / `04-avatar-css-sidebar.html` / `08-script-loaders.html` /
`10-script-chat.html` —— **6 个全是他窗 WIP，我一个都不在集合里**。

⛔ **不要替我重生成并提交 `ui-contract.json`**：那会把别人未提交的字节哈希
合进我的提交（AGENTS.md：共享 index 下「提交夹带他人 WIP」无法可靠自动化）。
正解 = 等 02/08/10 等文件归属窗口先提交，再由**同一批窗口**或收口者统一 `--update`。

**本会话文件未提交**（`15-composer-css.html` M、`16-script-composer.html` ??）。
按 AGENTS.md 收工义务，用：

```bash
bash plugins/scripts/ops/nt_commit_safe.sh \
  --declared <仅含上述两个文件的清单> \
  --message "feat(neobot): @ 引用附件面板 + 静态预览三态诚实化 + 托盘刷新修复"
```

提交后跑 `bash plugins/scripts/check-commit-attribution.sh --commit HEAD --declared <清单>` 自查归属。

## 下一窗可做（按价值排序）

1. **`@` 引用接后端上下文**：现在 `@name` 只把名字写进输入框，后端 `nt_attachment_context`
   （`crates/neotrix-neobot/src/nt_attachment_context.rs`）已经会把**本会话附件**编进
   提示块 —— 所以 `@name` 已经「碰巧可用」，但更该做的是让 `@` 写入时**触发**一次
   `attachment_add_path`（把路径注册为附件），这样引用 = 真正可见。
   ⚠️ 前端没有路径输入以外的文件选择器，需要后端加一个 `fs_pick` / `list_dir` 命令
   （`nt_workspace::list_dir` 已存在，只是没暴露成 Tauri command）。
2. **`@` 高亮**：输入框里 `@name` 目前是纯文本，可做一层 `contenteditable` 高亮 chip
   （Codex 同形）。⚠️ 会改变 `#chat-input` 的 DOM 结构，可能撞 `10-script-chat.html`
   的 `growInput`/`syncSendBtn`，需与 10 号文件窗口协调。
3. **上下文窗口指示器**：Codex composer 显示 token 用量百分比。后端有 `convo_cost`
   （已在 `generate_handler!`），前端可挂到 composer 右侧。

## 收工自查（模板 §8）

- [x] 未碰他窗文件（仅 15/16）
- [x] 未改 `.rs` ⇒ 不触发 `nt_lock_audit.py` 重跑义务
- [x] `build-prototype.sh` PASS（361385 bytes）
- [x] 拼装 JS `node --check` PASS
- [x] 真窗探针验证 4 项（见上）
- [x] 无 `unsafe` / `unwrap` / `expect` 新增（纯前端）
- [ ] ⛔ 未提交（契约门被他人 WIP 阻塞，见上）
