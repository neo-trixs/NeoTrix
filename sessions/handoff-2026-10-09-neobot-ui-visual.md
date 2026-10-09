# handoff — 2026-10-09 删树后遗症 + UI 视觉层架构

> 窗口：`space-bunny-free` · 分支 `feat/multi-agent-absorb-2026-10-08`
> 收工自查三步（AGENTS.md §1）：① worktree 门已跑 ② 本窗**未开** worktree ③ 本文件

---

## 1. 本窗三个提交（全部已入库，无遗留改动）

| 提交 | 内容 |
|---|---|
| `5d0478bc` | 清「删 vendored 树」后遗症：`nt_check_api` 拒绝开工、**已提交的编译失败**、`upstream_total` 我欠的账、`nt_check_trace` 假归因、wiring 措辞、`STATUS.md` 宣传已退役门 |
| `72d9cdd6` | 补视觉交互层：9 个颜色令牌补浅色档 + 新门 `nt_token_themes.mjs` + UI 架构正典 + 外部吸收文档 |
| `f8cfc54c` | 撤回 `72d9cdd6` 里的 JSON 重排噪声（单条登记不该动 1478 行） |

---

## 2. ⭐⭐ 本窗最值得带走的三条

### 2.1 「门从不开工」比「门红」危险

`nt_check_api.mjs` 开头 `if (!existsSync(FRONT)) exit 1` ——
`apps/neobot-desktop/frontend/` 随 `3f4b1d25` 删除后，它**一行没跑过**。
于是它本该抓的账没人抓：**我自己 4 天前删 `get_dsh_theme` 时漏改的 `upstream_total`**（96→95）。

⇒ 判据：**看到门红先问「它是不是从来没跑过」**。
⇒ 副产品判据：**新门/改动门后，必须确认它仍在跑**（本仓已有变异自检传统）。

### 2.2 假阳性比没有门更坏

`nt_token_themes.mjs` 第一版对全部令牌一刀切要求深浅双档 ⇒ 报出 32 个「缺浅色档」。
逐个读现场：**22 个是几何令牌**（`--nb-gap-1` `--nb-r-card` `--nb-side-w` `--nb-fs-lg` …），
它们**本就该主题无关** —— 浅色主题不该把按钮变矮、把侧栏变窄。

⛔ 22 条长期存在的假阳性 ⇒ 人只会学会忽略它 ⇒ **比没有门更坏**
（与本仓已记录的「报 PASS 却结构上不可能失败」同族，方向相反）。
⇒ 改为按**值的字面形态**分类，且**豁免清单必须可见**（`--explain`），
否则又变成「报 PASS 却没在查」。

### 2.3 ⛔ 解析源文件的门，必须先证明它剥注释

同一扇门上我**连犯两次同型缺陷**：

- Rust 侧：`nt_check_api.mjs` 的 `stripRustComments`（「门犯的错和它要抓的错是同一种」）
- CSS 侧（本轮）：`nt_token_themes.mjs` 没剥注释 ⇒ 我注释里**举例说明的旧值**
  被当真值 ⇒ `--nb-btn-border` 被数成两次、`--nb-btn-fill` 反被吞掉
  ⇒ 门报出一个**我早已修好**的缺口

⇒ 已写进 `NEOBOT-UI-ARCHITECTURE-2026-10-09.md` §1.4 作为判据。

---

## 3. 吸收裁决（供下轮免重复开采）

| 对象 | 许可 | 吸收范围 |
|---|---|---|
| `grok-bot-0.18-reconstructed-main` | **无**（`PROVENANCE.md:27-29`） | ⛔ **仅概念**，0 字节代码。概念清单见 `ABSORPTION-UI-INTERACTION-2026-10-09.md` §2 束 C |
| `OpenMausBot-0.1.100` | **Apache-2.0** | ✅ 实现级可吸收（须 NOTICE）。⛔ **排除 `enterprise/`**（`LICENSING.md:5-7` 单独许可）与 **noVNC**（MPL-2.0，`NOTICE:26-30`） |

⛔ **明确没做**（每条都写了「为什么现在做是错的」，见吸收文档 §5）：
多皮肤 / 移植 `ConfirmDialog`·`CommandPalette`·`MenuMotion` / 接 `touch-actions` 门 /
新建组件预览夹具。其中「**无消费方时建门 = 永远 PASS 且永不被消费**」是本仓已记录的同型陷阱。

---

## 4. 已知遗留（都不是本窗引入）

| 项 | 事实 | 本窗为何不动 |
|---|---|---|
| `neobot-check-emergence` rc=1 | 4 节点声称 `c2integrationtest` 但只有 `c1unittest` 证据；来自 `4da41072`（作者 openhands） | **他窗 WIP**。⛔ 不代改。那道反虚标门正在正常工作 |
| `nt_check_bytes` rc=1 | 他窗 session handoff 文档里的 U+FFFD + 已删除的 `l6_meta/lib.rs` 死影子 | 与本主题无关（0 处 frontend 引用） |
| `nt_crystal_core_judge` / `nt_docclaims` 等 rc=1 | neotrix-core 既存问题 | 与本主题无关 |
| `.worktrees/merge-b` 有未提交改动 | 他窗 worktree | ⛔ 共享树禁碰。本窗**未开**任何 worktree |
| `docs/architecture/CODE-TOPOLOGY.md` 脏 | 他窗 WIP 混入 | 刻意不提交 |
| `neobot-root.tsx` 单文件 2395 行 | UI 层最大文件 | 拆分属独立一轮；**且须在门守住行为之后**才安全拆 |

---

## 5. 复核命令（本窗跑过的，可直接复用）

```sh
# 新门 + 它「能红」的端到端实证
node scripts/ops/nt_token_themes.mjs
node scripts/ops/nt_token_themes.mjs --explain      # 列出被豁免的几何令牌

# 删树后遗症相关
node scripts/ops/nt_check_api.mjs
node scripts/ops/nt_check_trace.mjs
node scripts/ops/nt_check_ui_calls.mjs
node scripts/ops/nt_check_layout.mjs

# 全量（⛔ 别照抄我第一版的扫法：会把 CLI 工具当门）
#   nt_shot_state 是工具（用法提示）· nt_find/nt_calledges 等 rc=2 是需要参数的 CLI
for f in scripts/ops/neobot-*.mjs scripts/ops/nt_check_{layout,visual,interact,trace,api,ui_calls}.mjs; do
  node "$f" >/dev/null 2>&1 || echo "FAIL $f"
done

# 索引自审（新增 task-index 条目后必跑）
python3 scripts/ops/nt_find.py --audit

# 收工
sh scripts/ops/nt_worktree_gate.sh check
```

**实测结果**：17 道 UI/契约门全绿 · `neobot-desktop` 80/80 · `neotrix-neobot` 687/687
· `nt_find --audit` 86 条全通过。

---

## 6. 下一个窗口建议从这里开始

1. **束 C 里最可能落地的两条概念**（现在落地即为「为不存在的问题建机制」）：
   「扁平布尔 → 相位投影 → 字面量联合文案」与「子浮层向上申报 ⇒ 父浮层挂起关闭能力」。
   等**出现对应需求**（多浮层 / 多相位按钮）再落。
2. **UI 视觉层**若要继续，入口是 `NEOBOT-UI-ARCHITECTURE-2026-10-09.md` §5 的门网
   —— 本仓的核心原则是「**视觉设计不是文档里的形容词，而是门里的断言**」。
3. ⛔ 别再犯 §2.3：**解析源文件的门先证明它剥注释**。
4. ⛔ 结构化文件（JSON/YAML）**禁止整文件重写来加一条** —— 看原缩进档位，或用文本级插入。