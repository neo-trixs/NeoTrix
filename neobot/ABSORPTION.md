# 吸收记录

本目录的架构逐条对应下列来源。**先说许可与商标边界**，再说取了什么、没取什么。

## 一、许可与商标（硬约束，先看这张表）

| 来源 | 许可 | 可否取用代码 | 约束 |
|---|---|---|---|
| [deepseek-ai/deepseek-harness](https://github.com/deepseek-ai/deepseek-harness) | MIT | 可 | 商标限制，见下 |
| [anywhere-labs/dsh-desktop](https://github.com/anywhere-labs/dsh-desktop) | MIT | 可 | 同上 |
| [dsh-tauri/deepseek-harness-desktop](https://github.com/dsh-tauri/deepseek-harness-desktop) | MIT | 可 | 同上 |
| [omdsh-dev/DSH-better-sidebar](https://github.com/omdsh-dev/DSH-better-sidebar) | MIT | 可 | 同上 |
| [ccch1mneyyy/dsh-TUI](https://github.com/ccch1mneyyy/dsh-TUI) | MIT | 可 | 同上 |
| [huiliyi37/dsh-tianshu-tui](https://github.com/huiliyi37/dsh-tianshu-tui) | **Apache-2.0** | 可 | ⛔ **不是 MIT**：须保留 NOTICE、标注改动，且**含专利授权**。取用前先读 `LICENSE` |
| [dsh-market/dsh-market](https://github.com/dsh-market/dsh-market) | MIT | 可 | 同上 |
| [awesome-dsh-plugin/awesome-dsh-plugin](https://github.com/awesome-dsh-plugin/awesome-dsh-plugin) | **CC0-1.0** | 清单内容可 | 公共领域贡献，事实性链接可自由取用 |
| [hikariming/dshfind](https://github.com/hikariming/dshfind) | ⛔ **无 LICENSE** | **不可** | **无许可证 = 默认保留一切权利。** 不取其代码，仅作为生态位参考读过 README |

### 商标

DeepSeek 是注册商标，其 `BRAND_GUIDELINES.md` 要求：项目名不得使用该商标，
可用缩写 **DSH** 描述关联，**不得暗示官方背书**。

⇒ 本项目内文件名、目录名、组件名、文案**一律不出现该商标**，仅在本文档
的「来源」一节以链接形式指明出处。

> 另注：早期一版应用图标曾做成「小海豚同款」。那是抄一只注册商标，
> 而且当时被说成「风格参考」，说轻了。已撤，现为原创小章鱼。

---

## 二、逐源：取了什么

### 1. DSH-better-sidebar（MIT）—— 注册契约，贡献最大

读的是 `src/client/service.ts`（1204 行）的类型定义，不是 README。

| 取用 | 落点 |
|---|---|
| `registerTab(d): () => void` 作用域化注册 + 幂等注销 | `CapabilityRegistry.register` |
| `available?: (ctx, state) => boolean` 动态谓词，每次重新求值 | `PluginSelf.available` / `isAvailable` |
| **崩溃隔离**：抛异常的谓词被记日志并跳过，调用方永远拿到合法结果 | `isAvailable` 的 try/catch |
| `single: true` 单例糖 / `dedupeKey` 自定义键 | `PluginSelf.single` / `dedupeKey` / `dedupeOf` |
| `hidden` ≠ 不可用（编辑器页签不在 + 菜单，但点文件能开出来） | `PluginSelf.hidden` / `menuFor` |
| 缺席即启用，只有显式 `false` 才禁用（fail-open） | `PluginRegistration.enabled` |

**为什么值得抄**：原仓把「插件怎么自我注册」做成了契约而不是约定。
最关键的一条是崩溃隔离 —— 一个第三方插件里 `available: () => state.foo.bar`，
而 `state.foo` 某条路径下是 undefined；不隔离的话**整个侧栏白屏**。
一个坏插件不该有能力弄坏宿主。

### 2. dsh-market（MIT）—— 「缺席 ≠ 空」的三态语义

`RegistryPlugin.capabilities` 的注释是本次吸收里信息密度最高的一段：

> `[]` = 扫过，没检出任何敏感面 → 界面显示「未检出」
> `undefined` = **没扫过** → 界面显示「未扫描」
> 只有前者是对**这个插件**的断言，后者是对**扫描器能力**的陈述。
> 混为一谈就会把「我们不知道」说成「它干净」，那是**不实陈述**。

⇒ `PluginRegistration.capabilities` 用**可选字段**而非默认 `[]` 承载这个区分。
用类型来保证「不知道」不会被悄悄变成「干净」。

### 3. dsh-tauri/deepseek-harness-desktop（MIT）—— 壳层 token 形状与原语

| 取用 | 落点 |
|---|---|
| `canvas/panel/panel-2/line/ink/info/ok` 这套 token 形状 | `tokens.css` 的壳层段（**值仍指向本仓 primitive，视觉零变化**） |
| `Item`（left/right/footer/onClick） | `primitives.css` 的 `.nb-item` |
| `Empty` 全仓唯一空态长相 | `.nb-empty` |
| `Panel.Loadable` 三态容器 | `.nb-loadable` / `.nb-error` |
| `Panel.Progress` + `tabular-nums` | `.nb-progress-*` |
| 字体栈**刻意省略裸 `monospace`** | `--nb-font-mono` |

**最值钱的一条不是样式，是他们写在注释里的负向知识**：

> 加载页 token：与主色不同，必须在此注册才会生成对应工具类
> （**漏掉会整条回退 currentColor**，spinner 变成同色整圈、看不出旋转）

这与我当天踩的 `--skype-a12` 是**同一类病**：token 没接上，样式静默失效。
他们写在注释里，我写成了门（`scripts/check-tokens.mjs`）。

另外抄了他们的 flex 纪律：`.nb-item` 的 left `min-width: 0` 与 right `flex: none`
**成对出现** —— 左边可截断、右边永不压缩。少任何一个，长文本就会撑破容器。

### 4. deepseek-harness（MIT）—— 两层 token 与设置表单

- 两层 token：semantic 别名 → primitive（`tokens.css` 的分层依据）
- `SettingsForm` + `PreferenceRow` 两件套 → `frontend/src/sheet.ts` 的弹层表单
- **选择后焦点回到触发器**（`PreferenceRow.selectMode` 里的
  `focus({preventScroll:true})`）：看着琐碎，键盘用户靠它才不「焦点掉进虚空」
- 分阶段超时（`initialize/request/shutdown` 分开）—— **记进待办，本轮未实现**，
  不想塞一个没被真实用例验证过的东西

### 5. anywhere-labs/dsh-desktop（MIT）—— adapter 边界

`settings-adapter.ts` 的 `NextSettingsAdapter` 拆成 `Host` 接口 + `MemoryHost`：
接口是架构，内存实现是**可单测的替身**，真实 Tauri 宿主是接线活不是架构活。

### 6~7. 两个 TUI（Apache-2.0 / MIT）—— 流式渲染模型

- **block-stream-writer**：流式输出是**类型化块的序列**（文本 / 工具调用 / 思考），
  不是扁平字符串。工具调用渲染成可折叠卡（tool-card / tool-family）。
- slash 命令 + 选择器、输入历史、本地偏好持久化、上下文进度 + TPS。

⇒ 只取**模型**（块序列 + 工具卡），未取任何代码（一个是 Apache-2.0，
另一个是终端渲染，与本仓 Web UI 不同构）。

### 8~9. 市场与清单（MIT / CC0 / 无许可）

`dsh-market` 的 `validate-registry.mjs` 思路（清单可校验）；
awesome 清单的**能力域分类**（UI/主题/模型/记忆/工具/Git/安全…）当领域参考。
`hikariming/dshfind` 无许可证 —— 只读过 README，**未取任何代码**。

---

## 三、没取，以及为什么

| 没取 | 原因 |
|---|---|
| React + HeroUI + Tailwind | 本仓前端是 vanilla TS。为一个弹层和一个原语引入 React 不划算。**组件签名保留**（left/right/footer/onClick），将来上框架时调用方不用重写 |
| DSH-Tauri 的 iframe 薄壳 | 它是「壳 + iframe 装 web UI」的启动器，聊天 UI 在 harness web 端。取它的 token 形状与原语，不取它的 iframe 架构 |
| dsh-desktop-next 整个目录结构 | Electron + 多 profile + 社区市场，与 NeoBot 的 Tauri + 本地优先不同构 |
| `_deprecated/` | 官方自己标废弃的代码没有参考价值 |
| 社区市场 / 远程控制 / 浏览器兼容 | DeepSeek 生态特产，与 NeoTrix 定位无关 |
| TUI 的 ANSI 渲染层 | 终端渲染，与 Web UI 无共享面 |

---

## 四、本轮没做、但架构已留位

诚实列出，避免「看起来做完了」：

1. **真实 Tauri `Host` 实现** —— 接口与内存替身都在，真实实现是接线活。
2. **侧栏渲染成插件面板** —— `menuFor()` 已能返回有序可用面板，侧栏还没消费它。
3. **设置界面按 `nb-*` 组件重写** —— 组件层写好，现有 settings 还没换过去。
4. **骨架↔界面的能力上报** —— 能力矩阵目前是静态的，真实情况应由 NeoTrix 报上来。
5. **分阶段超时**（来自 harness）—— 只记待办。
6. **`invoke.ts` 类型表缺口** —— `neobot_agent_run` 只登记入参没登记返回，
   本轮在调用处显式声明了返回形状；应回填类型表。
7. **🟡 三条疑似内部未复核** —— `cost_ledger`（疑为真死孪生）、
   `memory_get` / `memory_set`（有拥有者，桌面无记忆页是产品决策）。
   地图自己写了「勿直接补 UI」，故未动。
