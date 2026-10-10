# NeoBot 前端架构

> **定位**：NeoTrix 是骨架（能力），NeoBot 是对外沟通界面（消费方）。
> 本目录是**界面侧的统一实现**，不是另一份并行的应用 —— 它被 Tauri 应用直接引用。

## 分层

```
┌─────────────────────────────────────────────────────────┐
│  ui/base.css        基础标签组件（只引用 semantic token） │
├─────────────────────────────────────────────────────────┤
│  shell/（待建）      侧栏 · 命令栏 · 窗口壳                 │
├─────────────────────────────────────────────────────────┤
│  host/host.ts       宿主适配层（界面唯一能看见的世界）      │
├─────────────────────────────────────────────────────────┤
│  plugin/contract.ts 插件契约 · 能力注册表                  │
├─────────────────────────────────────────────────────────┤
│  tokens/tokens.css  两层设计 token                        │
└─────────────────────────────────────────────────────────┘
        ▲ 单向依赖：上层可依赖下层，反之不行
```

依赖方向的**唯一硬规则**：`ui` 不得直接调 `invoke()`、不得读
`navigator.userAgent`、不得引用 primitive token。三条都各有代价：

| 违反 | 后果 |
|---|---|
| 组件直接 `invoke()` | 换宿主要逐个组件改；组件无法单测 |
| 组件读 `navigator` | 同上，且 SSR/预览环境直接坏 |
| 组件引用 `--ink-900` | 语义重新绑死在具体色上，两层 token 白建 |

## 三条主线

### ① 两层 token —— 语义与颜色解耦

primitive（颜色本身）→ semantic（用途）。规则只准引用 semantic。
换主题 = 重映射 semantic 层，primitive 不动。深色模式就是这样实现的。

### ② 能力门控 —— 「界面不把骨架能力写死」

```ts
registry.provide({ id: "tray", label: "托盘", supported: false, reason: "浏览器无系统托盘" });
registry.register({ self: { id: "model-panel", ..., requires: { browser: ["chat"], tauri: ["chat", "local-model"] } }, provides: ["chat"] });

registry.pluginVerdict("model-panel", "browser").visible   // false
registry.pluginVerdict("model-panel", "tauri").missing     // ["local-model"]
```

**为什么要这样，而不是 `if (isMac)`**：
界面里散着平台判断时，「这个开关为什么没出现」没人答得上来。
变成数据之后，答案就是 `verdict.hint`，而且**界面在任意宿主都能算出来**。

两条不变量由注册表强制，违反当场抛：
- `supported: true` 不允许带 `reason`（自相矛盾）
- 插件 `requires` 的每一项都必须有宿主声明过（否则界面出现幽灵开关）

### ③ 基础标签组件 —— 变体名跨窗口统一

```
tone    primary | secondary | ghost | danger
size    sm | md | lg
state   默认 / disabled / busy
```

不提供自定义颜色入参 —— 一旦开放，语义就漏回 primitive 层了。
`busy` 的转圈**替换**图标位而非叠加（叠加会让人以为有两件事在发生）。

## 自测

```sh
cd neobot && node selftest.mjs
```

纯逻辑、零 DOM、零 IO，所以能直接在 node 里跑。四组契约各有多条断言，
且做过变异验证（去掉任一不变量都会被抓到）。

## 与现有应用的关系

本目录**与** `apps/neobot-desktop/frontend/` 并存，逐步迁移：

1. token 层已可被引用（`--nb-*` 全部由旧 token 派生，视觉零变化）
2. 组件层写好但未接线
3. 真实 Tauri `Host` 待实现
4. 侧栏/设置改用 `nb-*` 组件待做

**迁移是增量的**：旧规则继续工作，新组件走语义层，逐个切。
不做大爆炸重写 —— 本仓刚被一次"删元素忘了删写它的代码"的 TypeError
打断过整个模块初始化（`nt_commands.rs` 里有那次事故的记录）。

## 边界与不做的事

- **不使用 DSH / DeepSeek 商标**（对方品牌规范，见 `ABSORPTION.md`）
- 不引入第二套动效刻度、圆角档位、间距档位
- 不做「野生组件」：新组件必须登记进 `ui/base.css` 并用同一套变体名
