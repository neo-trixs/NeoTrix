---
name: real-window-probe
description: 真窗操控与取证方法论 — 截图定位、自证点击、原子输入、三面对账；看屏动手、边看边解。用于 macOS 原生窗口（Tauri 桌面 app 等）的自动化操作与验证。
when_to_use: 需要在 macOS 真窗上操作或取证时（点击/输入/截图/原生对话框），尤其是 harness 不可达的 WKWebView 界面与原生弹窗，或需要「截图看屏→定位→动作→再截图确认」的闭环时；或需要窗口检查点与归还（挪动后收工回搬）时
tools:
  - dev-tools/real-window-probe/winlist.swift
  - dev-tools/real-window-probe/raise-click.sh
  - dev-tools/real-window-probe/type-atomic.sh
---

# Real Window Probe — 真窗操控/取证

## Purpose
把「截图看屏 → 定位 → 动作 → 再截图确认」做成**有判据的闭环**：
每个动作自证（返回值命名命中元素），每步动作后做三面对账。
harness 绿 ≠ 真窗绿；真窗才有原生对话框 / occlusion / 焦点争夺这些真实条件。

## ⛔ 浏览器纪律（2026-10-21 用户三次指出，已固化为默认口径）

**别每次新建浏览器窗口；也别每次去索要登录。** 正确模型是**两条路，按需选**：

| 场景 | 正确做法 | ⛔ 不要 |
|---|---|---|
| **自取 URL 信息**（大多数任务） | **agent 自己的浏览器**：`nt_cdp_exec.py --launch --headless` ⇒ **持久 profile**（`~/.neotrix/chrome-profile`）⇒ **无 UI**、**登录态持久**、可自由穿梭各站点 | 每次起**临时 profile**（无书签无登录态 ⇒ 每次都要重扫码） |
| **需要登录/人工验证**（且不能自主注册） | 复用**用户已开着的那个 Chrome**：`nt_chrome_real.py --list` / `--goto` / `--dom`（真窗口 ⇒ 用户的账号与书签都在）⇒ 必要时让用户**验证一次**，之后该站点的登录态在**自己那份**里持久 | 让用户反复扫码 |
| 已在跑且带调试端口 | `nt_cdp_exec.py --attach`（**不新开窗口**） | `--launch` |

⛔ **边界（用户 2026-10-21 明确）**：**agent 不代用户登录第三方账号** ——
不扫码代登、不填密码、不绕验证码 ⇒ 命中需登录的页面 ⇒ 报 `needs_login` 并**停下**，
把选择权交回用户（只读公开内容不受此限）。

**两把钥匙**：
- `plugins/scripts/ops/nt_cdp_exec.py` —— **自己的**浏览器（headless、持久 profile、CDP 求值/任意方法/网络事件）。
- `plugins/scripts/ops/nt_chrome_real.py` —— **用户的**窗口（AppleScript 导航/取 DOM + 真窗截图）。

⚠️ Chrome 136+ 对**默认** profile 会忽略 `--remote-debugging-port` ⇒ 自己的浏览器用
**专用** profile 目录（`~/.neotrix/chrome-profile`）⇒ 登录态持久、无需重启用户的浏览器。
⚠️ `--dom`（AppleScript 取 DOM）需要用户一次性开关
「查看 > 开发者 > 允许 Apple 事件中的 JavaScript」⇒ 只需一次，**不是**每次登录。

## Trigger Words
- 真窗 / 真机取证 / 桌面验证
- 截图点击 / 坐标点击 / osascript / cliclick / winlist
- 边看边解 / 原生对话框自动化
- 窗口检查点 / 归还窗口 / 工作屏

## 核心判据（先读这个）
1. **动作自证**：点击必须返回「被点中的元素名」；拿不到名字的动作不当作数。失败要报 `FRONTMOST-FAIL`，**绝不瞎点** —— 瞎点会打进用户正在用的别的 app。
2. **焦点是共享资源**：raise 会被用户抢。凡输入类动作（keystroke / 坐标点击），必须使 **raise→verify→动作** 在同一次 osascript 内原子完成；raise 失败要重试、不降级。（实证：一次未确认的击键落进了 Clash Verge。）
3. **截图与 z-order 无关**：窗口可能被别的窗口压住（实证：Chrome 盖住半个窗口）⇒ 用 `screencapture -o -l <windowID>` 抓**窗口内容**；全屏 / 区域截图只用来定位，不当证据。
4. **坐标纪律**：Retina 2×（截图 px ÷ 2 = 逻辑 pt）；屏幕 pt = 图 px/2 + 窗口原点。**窗口一动，旧坐标全废** —— 重截重算。**布局/缩放/排列一变（接拔屏、跑虚拟屏工具、系统重排）＝系统级作废**：旧坐标、旧截图、旧 AX 树一并作废，重新取证。AX 点击与 cliclick 都吃屏幕 pt。
5. **AX press ≠ 真鼠标**：System Events `click at` 只对**带 press 动作**的元素有效（button / radio / link），且返回命中名；`static text` / `<summary>` / `<details>` / 纯热区 div 无 press 动作 —— 会报 `-25208` 或静默无效 ⇒ 换真鼠标事件（cliclick），前面必须 raise+verify。
6. **动作后三面对账**：文件系统（真落盘）+ 遥测 ledger（真事件）+ 窗口截图（真界面）。单面绿不算绿。
7. **探针清理**：临时探针（挂测试 manifest、临时文件）标注「可删」并在收尾删除；共享工作树里不留探针。
8. **先检查点，后动手**：凡本任务要挪动的窗口/面板/布局，动手前记录**原始 bounds + 所属显示器**（`winlist` 即给）。收工**只回搬本任务动过的**；恢复不可证（少收/多收/位置对不上）就**如实报告并留在现场**，⛔ 不硬来。检查点被无关变更污染（期间布局动过）⇒ 该检查点转**只读**，重新取证再谈恢复 ——「不支持恢复」是**错误**，不是「带警告的成功」。
9. **范围最小化 + 共享焦点诚实**：只动任务相关窗口；「整个 app 的全部普通窗」「整屏」级操作只有在范围内**全部**授权时才可用 —— 别为截图方便收集窗口。桌面/虚拟屏**共享焦点与键鼠**，不产生独立输入会话：声称「隔离操作」前先证明，默认不成立。
10. **新鲜证据是唯一视觉证据**：AX 树命中 / 进程存在 / 合成预览 / 窗口清单计数 **都不算**「能看能操作」；唯一算数的是**目标窗的新鲜截图** + 一次**可逆动作**（开→关一个菜单 / 改→还原一个视图）在新截图里得到确认。任何移动/布局变更后，旧截图与旧证据一并作废。

## 配方

### 1. 窗口枚举
```sh
swiftc -O winlist.swift -o winlist   # 一次编译（/tmp 或本目录）
./winlist [owner过滤子串]            # id / owner / title / x,y,w,h（pt，z 序前→后）
```

### 2. 窗口内容截图（与 z-order 无关）
```sh
screencapture -x -o -l <windowID> /tmp/w.png     # -x 静默 -o 去影
# 小字/小按钮必须裁剪放大再读，直接读全图会误判坐标：
python3 - <<'PY'
from PIL import Image
im = Image.open('/tmp/w.png')
c = im.crop((x0, y0, x1, y1))
c = c.resize((c.width*2, c.height*2))
c.save('/tmp/w-zoom.png')
PY
```

### 3. 原子点击（自证，首选）
```sh
./raise-click.sh neobot 1422 149
# → "radio button 插件 of tab group 设置分区 ..."（命中元素名 = 断言通过）
# → "FRONTMOST-FAIL-4x"（未点击，稍后重试）
```

### 4. 真鼠标（AX 无 press 动作的元素：details/summary/静态热区）
```sh
# 先 raise 且确认（输出 RAISED 才继续）：
osascript -e 'tell application "System Events"' \
  -e 'set frontmost of process "neobot" to true' \
  -e 'delay 0.5' \
  -e 'if frontmost of process "neobot" then return "RAISED"' \
  -e 'end tell'
cliclick c:<x>,<y>    # ⛔ 未确认 frontmost 就 cliclick = 可能点进别的 app
```

### 5. 原子键盘（防 stovepipe）
```sh
./type-atomic.sh neobot 700 838 "自检消息"
# raise→verify→click 输入区→keystroke→Return，全在一个 osascript 内
```

### 6. 原生文件对话框（Open/Save Panel）
`Cmd+Shift+G` → 输路径 → `Return`（接受路径建议）→ `Return`（打开）。
对话框是 app 的**新窗口**：`./winlist` 可见（owner 同 app），`screencapture -l <其ID>` 可截。

### 7. 遥测对账（本仓 neobot）
```sh
sqlite3 ~/.neobot/neobot.db "SELECT at,status,error FROM ledger WHERE purpose='ui-telemetry' ORDER BY rowid DESC LIMIT 8;"
# 列位：surface→session_id / detail→error / view|command→status
```

## Failure Modes
| 现象 | 原因 | 处置 |
|---|---|---|
| `-25208` | AX 命中无 press 动作的元素 | 换 cliclick（先 raise+verify） |
| `FRONTMOST-FAIL` | 用户抢焦点 | 重试环；持续失败就稍后再来，⛔ 别降级成盲点 |
| 点击成功但界面没变 | 可能点在不可交互热区 | 裁剪放大重定坐标；details 类换真鼠标 |
| 截图里是别的 app | 窗口被覆盖 / 坐标抓错 | `-l <id>` 抓内容；重查 winlist bounds |

## 停止条件（何时必须停手）
出现任一情形 ⇒ **立刻停输入**，按检查点回搬（只回搬本任务动过的窗），报告遗留；⛔ 不重试、不硬来：
- 截图空白/陈旧，或目标窗内容与预期不符；
- 输入疑似落进别的窗口/app（焦点被抢）；
- 布局异动（显示器增删/排列变、窗口被系统或他方挪动）；
- 登录/安全/权限提示弹出 —— 交还用户处置，⛔ 不代替用户点安全提示、不反复重试登录。

## ⛔ 反面清单（实测）
- AX `entire contents` 时灵时不灵、循环挂死（90s+）；`AXEnhancedUserInterface` 毒化窗口树 —— 禁用。
- 未 raise 确认就坐标点击/击键 = 打进用户别的 app（高风险，禁止）。
- 盲信旧坐标：多 app 并存时窗口移动是常态，旧坐标全错。
- 探未公开的命令面：未知子命令/参数可能开 UI 或有副作用（外部实测：连 `--help` 都会弹出正常界面）—— 只走已验证的命令面。
- `rg -E` 本机静默零命中 —— 别用（见 AGENTS.md）。

## References
- 真窗取证实录（源码级案例 · 插件 tab 安装/隔离/恢复 + telemetry 对账）：`docs/sessions/2026-10/handoff-cdp-wiring-2026-10-17.md`「补充四」
- 电脑控制能力（agent 侧 action 表，同一「截图-动作」闭环的产品面）：`crates/neotrix-neobot/src/nt_computer.rs`
- 桌面端构建：`../build-desktop/`
- 虚拟工作屏（外部 · MIT）：chekusu/yomado「夜窗」—— macOS 虚拟显示器 + 配套 agent skill；本 skill 的「检查点/归还/停止条件/新鲜证据」纪律吸收自其 `skills/yomado/SKILL.md`（吸收记录：`docs/architecture/absorption/ABSORPTION-YOMADO-2026-10-19.md`）。
