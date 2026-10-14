# Lorca ↔ Neobot UI 一致性决策

> 定于 2026-10-10。问题：lorca 的界面是否要和 neobot 重合？组件标签是否保持一致？
> 依据：lorca `docs/architecture/macos-app.md` + `macos-chat.md` 全文，
> 对照 neobot 现状逐项判定。⛔ 结论先行，理由在后。

---

## 结论（一句话）

**标签 convergence（YES），结构 merge（NO）。**
概念相同的东西叫同一个名；栈不同、后端不同，代码不合并。

⛔ 反例警告：为了"一致"把行为不同的东西叫同名，比不一致更坏
（用户按 lorca 的心智操作 neobot，结果不一样 ⇒ 信任崩）。
**同名必须同行为**，这是底线。

---

## 标签对照表（定稿，实施时照此改）

| 概念 | lorca 叫法 | neobot 现状 | 判定 |
|---|---|---|---|
| 会话列表 | Sidebar chats | 会话栏/会话列表 | ✅ 已一致，无需改 |
| 对话区 | Transcript | 转录流/thread | ✅ 已一致 |
| 输入区 | Composer | 作曲区/输入框 | ✅ 已一致 |
| 右侧详情 | Inspector | 轨迹页/日志弹窗 | ⚠️ **改**：统一叫"检查器"，轨迹/任务/输出是它的 section |
| 设置 | Settings (+General/Providers/…) | 设置（个人信息/通用/模型管理/用量/关于） | ✅ 已一致；**加**设置内搜索（见下） |
| 任务 | Tasks section | 任务卡/进行中的任务 | ✅ 已一致 |
| 输出物 | Outputs section | ⛔ 无 | **新建**（需后端 `outputs.list`，先规格） |
| 技能 | Skills section | ⛔ 设置里无入口 | **新建入口**（后端 `neobot_skill_list` 已有） |
| 限额 | Limits sheet | ⛔ 无 | **规格先行**（需后端 budgets） |
| 例行 | Routines section | ⛔ 无 | **规格先行**（表有、无调度） |
| 注意 | Attention popover | ⛔ 无 | **规格先行** |
| 命令面板 | Command palette ⌘K | Cmd+K 聚焦搜索框 | ⚠️ **升级**：搜索框变 palette 的门（见下） |
| 运行态 | Working row（is working/Thinking…/工具活动/Stop） | 运行态药丸（think/done） | ⚠️ **升级文案与状态**（见下） |
| 未读 | Unread pill + 跨设备清零 | Unread 角标（99+封顶 ✅） | ✅ 角标已对；清零规则保留本地版（读即清） |
| 时间戳 | time/Yesterday/weekday/date；15min 静默分隔线 | dayline（按天） | ⚠️ **加 15 分钟分隔线**（天级已有） |
| 气泡上限 | 580pt 封顶 | 85%/680px 上限 | ✅ 同形，无需改 |
| 附件 | 芯片+缩略+Quick Look | 芯片+缩略 | ✅ 已一致 |
| 停止 | Stop button + 停止语义文档 | 停止键 + 回执 | ✅ 已一致（P1 已做诚实回执） |

---

## 本轮实施（P1，不碰后端）

### 1. 工作行升级（转录体内）
现状：状态药丸在顶栏（think/done），转录体内无"谁在干活"。
改成（抄 lorca `working-state` 的判断，不抄 AppKit 代码）：
- 有轮次在飞 ⇒ 转录体末尾一行：头像 + "正在思考…" / "正在运行：<工具描述>" + Stop 键
- 停了没回 ⇒ "已停止，未回复"（⛔ 不写"已停止"三个字就完 —— 要说明"没回"）
- 文件：`src/main.ts`（跑轮区）、`src/styles.css`。

### 2. 命令面板升级（Cmd+K）
现状：Cmd+K 聚焦会话搜索框。
改成（抄 lorca palette 的判断）：
- Cmd+K 开面板：动作（发送/停止/新建/设置…）+ 会话搜索 + 设置项搜索。
- 原搜索框**保留**，变成面板的一道门（点它也开面板，⛔ 不再自己吃键盘）。
- ⛔ 面板内方向键导航 + Esc 关闭（lorca 的键盘契约照搬）。
- 文件：新建 `src/palette.ts` + `src/palette.css`（⛔ 不塞 main.ts，它已够大）。

### 3. 设置内搜索 ✅ 已落地（2026-10-10 复核：`settings.ts:460-475` 早有）
- `#setnav-q` 输入即过滤 + 回车跳第一个；与页面共用拼写（按钮文本即标题）。
- ⛔ 文档此前没打勾，现补记。剩：命中行高亮（面板内）未做。

### 4. 15 分钟分隔线 ✅ 已落地（2026-10-10 复核：`thread.ts:335-342` 早有）
- 同日超 15 分钟插 HH:MM 细线，sys 行不参与计时。⛔ 文档此前没打勾，现补记。

## 明确不做的（本轮）

| 不做 | 为什么 |
|---|---|
| Outputs/Review/Attention/Limits section | 要后端（`outputs.list`/review/budgets），⛔ 先写规格（已在 RUNTIME-ARCH 里），不等后端 |
| 结构合并（把 neobot 改成 AppKit 之类） | 栈不同，无意义 |
| 抄 lorca 的 Swift/Go 代码 | 语言不同，抄不了；⛔ 只取判断 |
| 改已一致的标签 | 没坏别动 |

## 本轮落地（2026-10-10）
- [x] lorca.app 营销站视觉语言（一）：Inter + 深色默认 + 药丸主按钮 + violet（5857951de）
- [x] 视觉语言（二）：分区 tracking 0.18em + 聚焦紫环 + 空态墨色（已提交，待打包）
- [x] 视觉回归门 `plugins/scripts/ops/neobot-check-lorca-visual.mjs`（v1，5/5 PASS；
  证伪过：回退药丸/tracking 能红。⛔ 按现有命名叫 neobot-check-*，不叫 nt_neobot_visual。
  contrast 门因缺 playwright 跑不动；typography 门 1 条 11px 预存告警（非本轮，不动）。）
- [ ] ⛔ 阻塞：`neotrix-core/benches/agent_eval.rs` 被他窗 staged 删除，
  Cargo.toml 第 235 行还声明它 → 所有 cargo 构建失败。
  用户决定等他窗收尾，本轮只做前端（vite 验证），不打包。

## 模块映射（2026-10-10，Go 空壳 ↔ neobot 空壳）
| Go desktop/ | neobot-ui | 说明 |
|---|---|---|
| mainwindow.go（三分栏） | index.html + main.ts（selectConvo/renderPanes/refreshAll） | 结构同；编排留 main |
| sidebar.go（行/搜索/页脚） | main.ts（renderPanes/行/右键/⌘1-9） | ⛔ 未单拆文件（与 500 行交叉引用硬拆风险大于收益；节注释标 Go 对应） |
| chat.go（转录/气泡/空态） | thread.ts | 同名不同姓（thread=历史名；改名 churn 无行为收益，不动） |
| composer.go（输入单元） | **composer.ts（本轮新拆）** | autogrow/drafts/占位/发送态/附件 + initComposer 注入 |
| palette.go（动作/会话/设置） | palette.ts | 三区+评分+searchOnly 对齐 PaletteItems |
| settings*.go（9 页） | settings.html/settings.ts（4 页） | 通用/供应商/机器人/用量；缺五页要后端 |
| cards.go（权限卡） | — | 无后端数据类型，不建死 UI |
| inspector.go | index.html #inspector + main.ts | 检查器已存在（lorca 复刻注） |
| overlay/attention/notifier | toast/ctxmenu/sheet.ts | 轻量对应，不单设模块 |
| marketplace*.go/onboarding.go | — | 无后端/流程，不建 |
