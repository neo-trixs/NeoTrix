# ABSORPTION-YOMADO-2026-10-19

> NTS-B10 URL-only 熔炼 · 化为已有 · **未克隆**（全程 raw.githubusercontent.com + github.com HTML）。
> 取证：`README.md` 全文、`skills/yomado/SKILL.md` 全文、`bridge/YMDisplayTopology.h`、
> `app/WindowRecovery.h`、`app/UpdateWorkspaceRecovery.h`、`docs/AUTOMATIC-UPDATES.md`、`LICENSE`（均 raw 取件）。
> 落地：`plugins/skills/dev-tools/real-window-probe/SKILL.md` 强化（本窗）；提交见 git log。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `chekusu/yomado`「夜窗」 |
| 许可 | **MIT**（raw `LICENSE` 首行实测：`MIT License` / `Copyright (c) 2026 Yomado contributors`） |
| 规模/活跃 | ~150★ / 12 fork；v0.3.7（README 指向 2026-10 发布资产）；未 archived |
| 语言 | Objective-C / AppKit（按 `*.m`/`*.h` 文件；GitHub 语言统计本轮未取到，不编造） |
| 定位 | 面向视觉 agent 的 macOS 原生**虚拟显示器** + 配套 agent skill；目标＝物理屏休息时仍给 agent 一块可渲染的工作屏 |
| 关键件 | `bridge/VDVirtualDisplay.*`（CGVirtualDisplay 私有 API）· `bridge/YMDisplayTopology.*`（显示拓扑事务/准入验证）· `app/WindowRecovery.*`（窗口几何检查点）· `app/UpdateWorkspaceRecovery.*`（更新前工作区检查点）· `app/AutomaticUpdater.*`（Sparkle 2.10 + EdDSA 签名 feed）· `skills/yomado/SKILL.md`（操作纪律） |
| 自述风险 | 私有 API（系统更新可能破坏兼容）；「显示器待机 / 断电续航 / 长期无人值守」**自述未验证** |

## §1 熔炼映射

| # | Pattern（机制） | NeoTrix 节点 | 判定 |
|---|---|---|---|
| 1 | **窗口检查点→移动→验证→归还**：只动任务窗；布局变作废旧坐标；恢复不可证⇒如实报告不硬来 | `plugins/skills/dev-tools/real-window-probe/SKILL.md` | **强化 · 落地**（本窗补判据 8/9/10 + 停止条件节） |
| 2 | **失败即「无准入」**：`A failed result grants no admission`；翻转＝「不支持恢复是错误，绝不是带警告的成功」 | 同 skill 判据 8；代码面 `nt_computer::verify_after` 三态（`Drift⇒Stop` **不重试** / `Unavailable⇒AskHuman` **不重试**）同构 | **强确认 · 零动作**（代码）；skill 补判据 |
| 3 | **新鲜证据是唯一证据**：`A correct, fresh target screenshot is required before any test input`；截图/AX 树/进程/合成预览并列时只有「目标窗新截图 + 可逆动作确认」算数 | 同 skill 判据 1/3/6；本仓既有「harness 绿 ≠ 真窗绿」 | **强化 · 落地**（判据 10 显式枚举） |
| 4 | **写前重核身份 + 写后验证几何**：`A missing or uncertain identity is an error, never an application-level fallback` | `nt_computer` verify-after 已有（写后回读三态）；写前重核在 CDP 实现侧（`stale` taxonomy 注释） | **强确认 · 零动作** |
| 5 | **更新前工作区检查点 + 挂起条件**（对话框/全屏/待恢复检查点/布局变动…）；`a background download is not authorization to interrupt active work` | `desktop-ui/src/main.rs` updater_signing（仅 keygen/sign 命令面）+ `neotrix-core/src/l1_action/nt_io/nt_io_desktop/updater_signing.rs`（验签具备）——**无安装/重启流** | **ledger-intake**（触发＝安装流落地） |
| 6 | **密钥纪律**：空/示例公钥绝不启用自动更新；私钥进 Keychain、不进仓/日志/CI；构件签名后不可再改 | 同上签名模块（`secret_key` 明文已自注「实际生产应加密存储」） | **ledger-intake**（同上触发；自注与 yomado 纪律互印证） |
| 7 | **诊断隐私**：诊断默认不带机器标识；标识符需显式私有开关、不进共享诊断 | 无 diagnose 命令面（检索零命中） | **ledger-intake**（做诊断命令时的缺省口径） |
| 8 | **发行声明纪律**：notarized 仅当 Apple 接受**该确切构建**且最终下载验证通过才可宣称；依赖钉 SHA-256 并逐次校验 | 发布链无对应面 | **ledger-intake**（原则记录） |
| 9 | **虚拟显示本体**（CGVirtualDisplay；命名屏/菜单栏分组/拖放/Finder 投放/wake） | 无（检索 `CGVirtualDisplay\|virtual_display\|虚拟显示\|虚拟屏` 未发现现存实现）；产品候选消费者＝neobot「电脑」面 | **ledger-intake（新增候选 · 无消费者不预建）**；现实路径＝外部装 yomado（MIT）+ 本仓 skill 纪律配合（指针已入 References） |

## §2 接线（本窗落地）

- `plugins/skills/dev-tools/real-window-probe/SKILL.md`：
  - 判据 4 扩「布局/缩放/排列变更＝系统级作废（旧坐标/旧截图/旧 AX 树一并作废）」；
  - 新增判据 8「先检查点，后动手」（原始 bounds+所属显示器；只回搬本任务动过的；恢复不可证⇒如实报告留现场；检查点脏⇒只读重取证；「不支持恢复」是错误，不是带警告的成功）；
  - 新增判据 9「范围最小化 + 共享焦点诚实」；
  - 新增判据 10「新鲜证据是唯一视觉证据」（AX 树/进程/合成预览/计数不算；新鲜截图+可逆动作确认才算）；
  - 新增「停止条件」节（空白/陈旧截图、错窗输入、布局异动、登录/安全提示 ⇒ 停输入 + 按检查点回搬 + 报告）；
  - 反面清单 +「不探未公开命令面」；触发词 / when_to_use / References 接线（含 yomado 指针）。
- 零 `.rs` 改动（纯 skill 文档 + 本记录）。

## §3 演化账本（无消费者，不预建）

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 虚拟工作屏本体 | neobot「电脑」面需要「物理屏休息 / agent 工作屏」时 | CGVirtualDisplay 私有 API；命名屏 + 1920×1080 / 2560×1440 + HiDPI；菜单栏按屏分组；拖放 / Finder `.app` 投放移动窗口；owner 校验（不重命名/关闭他人屏）；wake 请求；兼容风险自述 |
| 更新工作区检查点 | desktop-ui 真出现安装/重启流（`tauri-plugin-updater` 被消费）时 | 重启前 checkpoint 活动窗 + 精确几何（仅 identity/geometry allowlist，无标题/路径/截图/账号态）；挂起条件（对话框/全屏最小化/不可识别窗/待恢复检查点/虚拟主屏/缺权限/布局变动）；后台下载 ≠ 授权打断；恢复拒绝替换窗/不同进程，配置变动即停；越界即不安全（即便大部分仍在实体屏） |
| 密钥纪律 | 同上（启用自动更新时） | 空/示例公钥**绝不**启用自动更新；私钥进 Keychain、不进仓/日志/CI；构件签名后不可再改；发布档案不可变 |
| 诊断隐私 | 引入 `--diagnose` / 诊断面板时 | 诊断默认不含机器标识；标识符需显式专用开关且不进共享诊断 |
| 发行声明纪律 | 有对外发布链时 | notarized 仅在 Apple 接受**该确切构建**且最终下载验证通过后宣称；依赖钉 SHA-256 逐次校验 |

## §4 注记（口径与勘误）

- **零克隆**：全部取件走 raw/HTML（`raw.githubusercontent.com/...` + 仓库页 HTML 树清单）；未 `git clone`、未跑仓库脚本。
- 信号口径：`nt_absorption_enrich.py` 为批队列服务（无位置参数）；本轮 signals 手工记录，语言统计/topics 未取到即留空（不编造）。
- **否定断言口径**（R-GRAN）：§3「无消费者 / 未发现现存实现」均附检索词 —— `CGVirtualDisplay|virtual_display|虚拟显示|虚拟屏` 在 `crates/ desktop-ui neotrix-core` 零命中；`diagnose` 在 neobot/desktop-ui 零命中；`updater|Updater` 命中仅 `desktop-ui/src/main.rs` 的 `updater_keygen`/`updater_sign` 命令面与 `nt_io_desktop/updater_signing.rs`。不据此作「机制必然缺失」的总体断言，只作「本轮检索未发现」。
- 强确认项（零动作）的对照点：`nt_computer::verify_after` 三态（`Match` / `Drift⇒Stop 不重试` / `Unavailable⇒AskHuman 不重试`）+ `NoopBackend` 诚实失败，与 yomado 的「失败即无准入」「不支持恢复是错误」同构；`updater_signing.rs` 自注「实际生产应加密存储」与 yomado 的 Keychain 纪律互印证。
- 许可真伪：仅 raw `LICENSE` 实测；本记录不复制其代码，只吸收纪律/设计（并注明出处）。


## 证据

- 落点：plugins/skills/dev-tools/real-window-probe/SKILL.md:1
- 落点：desktop-ui/src/main.rs:1
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_desktop/updater_signing.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
