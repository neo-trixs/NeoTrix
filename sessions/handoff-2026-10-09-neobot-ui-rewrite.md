# handoff — 2026-10-09 UI 重写收尾

> 窗口：`space-bunny-free` · 分支 `feat/multi-agent-absorb-2026-10-08`
> 收工自查：① worktree 门已跑 ② 本窗**未开** worktree ③ 本文件

## 1. 本轮五个提交

| 提交 | 内容 |
|---|---|
| `5d0478bc` | 清「删 vendored 树」后遗症：`nt_check_api` 拒绝开工、**已提交的编译失败**、`upstream_total` 我欠的账、`nt_check_trace` 假归因 |
| `6d561a97` | **UI 重写**：React 组件树 + Superbody Minimal light gold（1462 行，替换 2395 行命令式 DOM） |
| `816f63fb1` | 会话按最近活跃分组 + 可折叠组头 |
| （门解耦） | 5 道「门与旧 DOM 耦合」清零 —— 门里挖出 **8 个真缺陷** + **2 处门自身的假绿** |
| `2b6ce27a8` | UI 正典同步到真实状态 + 修一处字节安全缺陷 |

## 2. 最终状态：**全绿**

```
26 道 UI/契约门  ✅ 全通过 · 0 红
  neobot-ui-smoke / payload-shape / typography / contrast / theme-persist /
  input-defects / markdown / shortcuts / convo-keys / convo-groups / msg-copy /
  layout-scale / selfcontained / a1-recovery / msg-virtual / ipc-keys /
  token_themes / check_layout / visual / interact / trace / api / bytes /
  ui_calls / ship_ui / emergence
3 道 Python 契约门 ✅（api_contract / ui_wiring / feature_viability）
license ✅  map-check ✅
neobot-desktop 80/80 · neotrix-neobot 687/687
cargo tauri build --bundles app → NeoBot.app，实测启动后存活 15s+
```

⭐ `neobot-check-emergence` 由**他窗**（`0fdb47a60` / `5beeb8c66`）把那 4 个
虚标节点改记 overlay 后转绿 —— ⛔ 不是本窗功劳。

## 3. ⭐ 本轮最值钱的三条（都是付了学费的）

### 3.1 门里挖出 8 个真缺陷 —— 不是「改门改到绿」

做法固定：先读门的断言 → 判断是「门指错对象」还是「我漏做的功能」→
后者**照做**，前者**只换抓手、不减判据**。

最典型的四个：
- `Highlight.code is not a function` —— vendored 渲染器**渲染时**调裸全局，
  而我只加载了 `markdown.js` ⇒ **含代码块的消息整块消失**，纯文字却好着
- **双滚动容器** ⇒ 虚拟器看到「视口 = 全部内容」⇒ 1000 条全渲染，
  窗口化等于没做（`.nb-md` 1000 → 10 才算修好）
- `neobot_send` 的**返回值里就带着本轮答复**，我丢弃了 ⇒ 发完只能盯空白
- `neobot_send` 载荷写 `{id}` 而 Rust 形参是 `convo_id`
  ⇒ Tauri **无 snake_case 回退** ⇒ 参数绑不上

### 3.2 ⭐⭐ 门自身也会「报 PASS 却没在查」—— 且必须实测证明

· `ipc-keys` 的标识符正则写成 `[a-z0-9_$]`（**只含小写**）
  ⇒ ES6 简写里的 camelCase 键被静默丢弃。
  **实测：故意把键改成 `convoIdXX`，门仍然全绿。** 修后覆盖 5 → 10 键，
  变异 rc=1 / 还原 rc=0（两个都实测过）。
· 同一门解析 `#[tauri::command]` 时要求函数名后紧跟 `(`，
  ⛔ 而 `neobot_send<R: tauri::Runtime>` **整条从门里消失**。

⇒ **判据（已写进 UI 正典 §5.1）：任何新门都要做一次「故意弄坏」验证它会红，
并把结果写进提交信息。**

### 3.3 重写时保留旧模块的某个引用 = 保留整个旧样式表

为留 `useExternalLinks` 而 import 整个 `shell.tsx`
⇒ **顺带拖进旧 `shell.css`** ⇒ 新旧 `.nb-bar` 打架、旧的 32px 赢走
⇒ 新的 48px 顶栏**从未生效**。CSS 变量明明在产物里、tsc 过、构建过，
只有视觉门量出「顶栏 32px」才暴露。

## 4. 三条编码纪律（本轮各踩一次，已写进注释）

1. ⛔ **模板字符串内不得出现反引号**（含注释里）—— 连踩 3 次语法错。
   事后一律改用「」。
2. ⛔ **`background:` 简写会清掉 `background-image`**
   ⇒ 我用它铺面板底色时把 4 层**溢出渐隐**整个抹掉了。
   一律 `background-color:`。
3. ⛔ **TS 禁止在 `declare module` 里用相对说明符**（TS2436）；
   配 `paths` 别名也不行（解析到真实文件后声明被**遮蔽**）
   ⇒ 唯一正解是**同目录伴生 `.d.ts`**。
4. 附带：⛔ **注释里别写字面相对导入路径** —— 依赖扫描类门会当成悬空引用
   （`selfcontained` 因此报了我的 `highlight.d.ts`）。

## 5. 已知遗留（都不是本窗引入，且都不是本窗该动）

| 项 | 归属 |
|---|---|
| ⛔ **无 CI 打包流水线** | `release.yml` 只发 `neotrix-core` 的 Rust 二进制，**不含 `NeoBot.app`**。本机 `cargo tauri build` 可成，但**没有门守「产物一定打得出来」** ⇒ 建议下一轮补 |
| `app/App.tsx` 单文件 1645 行 | 组件级拆分属独立一轮；**必须在门守住行为之后**才安全做 |
| 与正典的两处偏离（侧栏常驻 / hero 卡未实现） | 已记入 UI 正典 §5.2，**有意为之**，勿"修" |
| `nt_crystal_core_judge` / `nt_docclaims` 等 rc=1 | neotrix-core 既存问题，与 UI 无关 |
| `.worktrees/merge-b` 有他窗未提交改动 | ⛔ 共享树禁碰 |

## 6. 下一步建议（按价值排序）

1. ⭐ **给打包加一道门**（如 `nt_check_bundle`）：跑一次
   `cargo tauri build --bundles app` 并断言 `.app` 产物存在 + 可启动。
   当前「能不能打包」**完全没有判据**。
2. ⭐ **组件级拆分** `app/App.tsx`（1645 行）—— 现在有 23 道门守行为，是安全的时机。
3. 补 **hero 卡**（正典 §3）：前提是 `NtTask` 跨域同 ID 的后端链就位。
4. hero 卡之外，正典 L1 的**审批面板 / 审计**仍未做 —— 与 `docs/plans/2026-09-24-neobot-ui-optimal.md` §4 对照缺口。

## 7. 复核命令

```sh
# UI 全门（26 道）
for g in neobot-ui-smoke neobot-check-markdown neobot-check-shortcuts \
         neobot-check-convo-groups neobot-msg-virtual neobot-check-ipc-keys \
         nt_check_layout nt_check_visual nt_check_interact nt_check_trace; do
  node scripts/ops/$g.mjs >/dev/null 2>&1 || echo "FAIL $g"
done

# 打包 + 启动自检
cd apps/neobot-desktop && cargo tauri build --config tauri.conf.json --bundles app
# 启动后存活 ≥15s 且无早退（本轮实测通过）

# 字节安全（本轮在**我自己**的文件里抓到过 U+FFFD）
node scripts/ops/nt_check_bytes.mjs
```