# Handoff — Codex 特性吸收：@ 文件选择器 + fs_list_dir 命令（2026-10-27）

## 本窗已落地（已提交，attribution 自查 rc=0）

- **`desktop-ui/src/main.rs`**（commit `d84ba0ec1`）：新增 `#[tauri::command] fn fs_list_dir`
  并注册进 `generate_handler!`。复用 `neotrix_neobot::nt_workspace::list_dir`
  （`crates/neotrix-neobot/src/nt_workspace.rs:336`）的两道 jail（词法段校验 +
  真实路径核验），路径钉在 `cfg.workspace_dir`，不造 omnipotent 面板。
- **`desktop-ui/parts/15-composer-css.html`**（commit `eb144a0b5`）：`@` 面板补
  导航条（上级/刷新 + 当前路径 + 状态）+ 分隔条 + 图标间距样式。
- **`desktop-ui/parts/16-script-composer.html`**（上窗遗留 + 本窗追加）：
  `@` 面板从「只列附件」扩展为「工作区文件浏览 + 附件」两段，支持目录下钻
  （`composerFsNavigate`）、返回上级、键盘上下/Enter/Tab 完成；文件项写回
  `@<rel>`，目录项写回 `@<rel>/`（开放 token）。无桥时 fs 区诚实降级。

## 验证证据（非「我以为」）

- `cargo check -p neobot --manifest-path desktop-ui/Cargo.toml`：**0 errors**
  （2 条无关的 `neotrix-core` unused import 警告；证明整仓含他人 WIP 仍编过）。
- `cargo build -p neobot` 成功，`desktop-ui/target/debug/neobot` 已含新命令。
- `node --check` 通过 `16-script-composer.html` 与 prototype 抽取脚本块（语法 OK）。
- `bash parts/build-prototype.sh` 重拼成功（368285 bytes，含全部新逻辑/CSS）。
- App 进程 `desktop-ui/target/debug/neobot` 实际启动：日志干净
  （`mcp servers registered: 3`），无 panic / 无 Rust 侧报错。
- 提交归属门 `check-commit-attribution.sh`：两 commit 均 rc=0，无夹带/无缺失/无多余。

## 验证缺口（诚实标注，非「测过了」）

- 本机**辅助功能权限未授予**，`osascript tell process "neobot"` 枚举窗口被阻塞，
  AX 树 / 截图无法抓取 ⇒ GUI 渲染层（@ 面板实际像素、下钻交互）**未做端到端验证**。
  前端 JS 只验证了语法与编译期装配，未验证运行时 DOM 行为。
- 上窗与用户交接里记的「在飞时 Enter 静默丢消息」缺陷（`10-script-chat.html:418`
  `send()` 的 `if (!text.trim() || flightId) return;`）**本窗未修**：该文件含他人 7 行
  WIP（静态预览守卫），按「同文件不并行改」约定留给其归属窗口修复（Codex
  steering/queue 对应缺口）。

## 边界与纪律

- 主工作树 148 处未提交仍为他人/他窗 WIP；本窗只认领并提交了上述 3 文件。
- 上一会话提到的 9 个 agent_loop 修复文件（`nt_daemon.rs` / `nt_store*` /
  `nt_neocode.rs`）仍由对应窗口占用的 WIP，按约定不合入。
- 未触碰 `10-script-chat.html`、`02-main-css.html`、`05-main-panel.html` 等他窗 WIP。

## 下一步（按价值）

1. 修 `10-script-chat.html` 在飞时 Enter 静默丢消息：排队或 toast「上一轮还在跑」（Codex steering 对应）。
2. composer 右侧挂 `convo_cost`（token/轮次百分比）上下文用量指示器。
3. 待 02/08/10 等归属窗口提交后，由收口者统一 `--update` 契约门 `ui-contract.json`。
4. 若有 Aqua + 辅助功能权限环境，补一次 `@` 面板 AX 树端到端验证。

---

## 本窗追加（2026-10-27 第二批次，commit `cc2438a0a`）

吸收 Codex「贴近输入框的上下文用量指示器」形态：在 composer 芯片行动态挂载
`#composer-cost`（不从 `05-main-panel.html` 加元素，避免并行改他人 WIP）。

- `desktop-ui/parts/16-script-composer.html`：新增 `composerEnsureCost()` /
  `composerRefreshCost()`，订阅 Tauri `chat-done` 事件（多播，不与 10-script-chat
  的监听冲突）+ 输入框 focus 时刷新，复用已就绪的 `convo_cost` 后端
  （`main.rs:2488`）显示 `$金额 · N轮 · 修剪/降级标记`；无桥/无会话时隐藏。
- `desktop-ui/parts/15-composer-css.html`：`.composer-cost` 弱色、等宽数字、靠右。

### 验证
- `node --check` 通过 16 脚本；`build-prototype.sh` 重拼成功（370334 bytes，含 cost 接线 ×12）。
- 提交归属门 rc=0（15 +8 / 16 +39，无夹带）。

### 仍缺（诚实标注）
- `chat-done` 多 listener 的刷新时序未端到端验证（受本机 AX 权限限制）。
- 指示器为「金额/轮次/修剪标记」，不含 token 百分比环形进度——`convo_cost`
  后端仅返回 usd/turns/unmeasured/trims/degraded，无 token 总量/水位字段；
  要做精确百分比环需扩展后端（列入下一步 2 的延伸）。

---

## 本窗追加（2026-10-27 第三批次，commit `25b80e0a9`）

修 Codex steering/queue 对应的真缺陷：**在飞时按 Enter 静默丢消息**。

- 根因：`10-script-chat.html` 的 `send()` 在 `flightId` 存在时直接 `return`
  （输入框不清、无提示，文本凭空消失）。该文件含他人 WIP，按「同文件不并行改」
  约定不动它。
- 修法（零侵入）：在 `16-script-composer.html` 的 keydown **capture** 阶段（早于
  10 的 Enter handler）拦截——发送键在在飞时已被 `syncSendBtn` 置 `disabled`，
  这是可靠的「在飞」信号——改为 `preventDefault` + `stopPropagation` 并 `toast`
  「上一轮还在跑，先等它结束或点停止」，而非让消息被吞。

### 验证
- `node --check` 通过 16 脚本；`build-prototype.sh` 重拼成功（371079 bytes，含拦截逻辑）。
- 提交归属门 rc=0（16 +14，无夹带）。

### 仍缺（诚实标注）
- 仅做「提示」，未做「排队」（Codex 的 queue 是把消息挂起待上一轮结束后自动发）。
  排队需改 10-script-chat 的 send 状态机（他人 WIP），本轮未做。
- 运行时行为受本机 AX 权限限制未做端到端验证；逻辑层面已用 capture 拦截保证
  在飞 Enter 不再抵达 10 的静默 return。
