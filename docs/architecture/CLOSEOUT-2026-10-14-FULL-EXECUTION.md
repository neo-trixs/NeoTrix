# 收口台账 2026-10-14（本窗：前窗遗留 5 项待办全部处置）

> 前窗交接的「本窗不代改」清单在本窗**逐条落地或给出实证判定**。
> 纪律：每条都有可复跑命令与基线对照；「他窗 WIP」不代改但给出定位证据。

## 一、结论速览

| # | 待办 | 判定 | 证据 |
|---|---|---|---|
| 1 | 死链 243 → 修复 | ✅ **249→141（−108）**，根因是**门自身缺陷** | 变异自证：去掉 `plugins` 前缀 ⇒ 回到 249 |
| 2 | neocli 30 文件删除 | ✅ **他窗已完成**（本窗只核实，未代改） | 工作树 crate 目录已空，残留仅一条历史注释 |
| 3 | L5/L1 分域 phase-0 | ✅ **第一刀完成**（`nt_infra` 域，13 文件） | 独立 worktree 13526 测试全绿 |
| 4 | 逆向工程域（9 源） | ✅ **建成并接线**（L2 `re` 域，9 测试） | `cargo test --lib re::` 9/9 |
| 5 | X 源两个 404 | ✅ **如实记录 blocked**（不猜内容） | 两次 fetch 均 404 |

## 二、逐项实录

### 1. 死链：门的缺陷，不是文档的缺陷（−108）

**根因**：`check-doc-drift.sh` 的抽取正则
`\b(docs|scripts|crates|…)/[A-Za-z0-9_./-]+` 里 `scripts` 是独立分支。
文档写 `plugins/scripts/ops/PATCHING.md`（2026-10-13 迁移后的**真路径**），
`\b` 在 `/` 后成立 ⇒ 门抽出**尾部子串** `scripts/ops/PATCHING.md`，
而该文件在仓库真实存在。**门报的死链是它自己截出来的碎片。**

**修法**（两处，缺一不可）：
① 前缀表加 `plugins`（表序即优先级）；② 抽取后剔除「是某个更长已抽 token 的
以 `/` 相接后缀」者（rg 对同一行会出两个匹配）。

**变异自证**（新门/改判据必须证明会红）：
```
去掉 plugins 前缀 ⇒ 249 paths / 2086 mentions
保留修复         ⇒ 141 paths / 1149 mentions
```

**余下 141 条的性质**：`plugins/scripts/*` 那 14 条**逐条验证为真缺失**
（迁移后文件确已不在），其余分布 `neotrix-core 44 / skills 40 / crates 39 /
docs 38 / config 13 / src-tauri 7 / sessions 7 / models 3` —— 属各域 owner
债务，已按 `DEBT-ASSIGN-2026-10-14.md` 分账，本次不代改。

**同时提交**：`e9d5cbae9`（门＋根 docs 路径修正）、
`3550d9987`（docs/architecture 45 文件纯路径迁移；另 4 个混了他窗 WIP 的文件
**主动排除**，未夹带）。

### 2. neocli：核实为已完成，未代改

`crates/nt-neocli-rules/src/` 目录在工作树**已空**，`git ls-files` 追踪的
23 个文件全部标记为已删除 ⇒ 前窗记录的「30 文件悬空」已被他窗执行。
全仓残留引用只有 `l1_action/mod.rs:37` 一条历史沿革注释（39 行已记载
改名 `nt-neocode-rules`），**非缺陷，不动**。

### 3. L5/L1 分域第一刀：`nt_infra` 域

**为什么这一刀安全**（可复跑证据）：
- 8 文件 + `nt_infra_ai/` 5 文件 = 13 文件 3397 行
- 外部消费者最少（`nt_infra_agent_card` 7 个，其余 1–3 个）
- `mod.rs` 声明连续（44–53 行），天然接缝

**执行前置（phase-0 清单第 1 条）**：共享树 608 脏文件 ⇒ **独立 worktree**
（`git worktree add --detach`，`status --porcelain` = 0）。

**踩到并解决的三个真问题**：
1. **pre-commit 命名门拦下改名**（13 新增文件无 `nt_` 前缀）。
   ⛔ **没有 `--no-verify` 绕过**（门注释明令），改为**文件名保留 `nt_` 前缀**
   （`tracing.rs` → `nt_tracing.rs`）。这改变了原设计（我本想用短名），
   但门的判据是对的：子域目录已表达归属，文件名不必重复短名。
2. **perl 批量替换误伤 `super::`**：`super::nt_infra_x` → `super::nt_infra::x`
   （层级不同，29 处）→ 改回 `super::`。
3. **stash 假象**：stash 后测试 0 错、pop 后 18 错，一度指向"我引入的"。
   实际是**增量编译缓存**（`touch lib.rs` 后消失）。教训：`git stash` 对照
   必须配 fresh 编译，否则会把缓存态误读成因果。

**顺带修掉的三个 HEAD 原生缺陷**（均有 stash 基线对照，**非本窗引入**）：

| 缺陷 | 症状 | 修法 | 提交 |
|---|---|---|---|
| `provider_abstraction` 僵尸副本 | check-orphan-dirs 报新增孤儿 | 删旧路径 6 文件（真身在 `plugins/` 下并已声明） | `c727346f0` |
| `nt_core_capability_tree::hub` 不存在 | E0432/E0433 × 4，**HEAD 原生就编译不过** | `pub use nt_hub as hub;`（别名而非改他窗 WIP 文件） | `c727346f0` |
| 18 处 `format!` 漏 `{}` 占位符 | `argument never used`，**`cargo test --lib` 全红** | 补占位符（worktree 内 `6c940b10a`） | 待他窗收敛后合 |

**门验证**（worktree，全绿）：`check-layer-deps` / `check-orphan-dirs` /
`check-naming` / `check-crystal-plugins` / `check-doc-drift` /
`check-drift-count` 六门 PASS ＋ `cargo test -p neotrix --lib` 13526/13526。

### 4. 逆向工程域（L2 感知层 `re`）

**先做 ponytail Ladder ②**：查仓内是否已有 ⇒ `function_recovery.rs` 存在
但**是纯 DTO、零消费者**（grep 全仓只有 `mod.rs` 一行声明）⇒ 不重复造，
新域只做它没做的：**工具在不在 → 能不能可信分析**。

**建了什么**（582 行，含 9 测试）：
- `ReToolKind` 5 类 / `ReTarget` 6 形态 —— **类别而非产品名**，
  「装了哪些工具」因此是运行时事实，加后端不改编判定逻辑
- `ReRegistry`：注册表 ＋ `applicable_to` / `probe_all` / `analyzable`
- `ReProbeFn` 注入式探测器 ⇒ **本层零 I/O 零进程派生**，可单测

**核心纪律（写进测试反向钉住）**：
`test_hex_viewer_does_not_satisfy_decompiler_requirement` ——
只装 hex 工具时 AndroidApk **必须**判不可分析。
理由：让上层拿字节视图冒充反编译结论，比不做更糟（人会以为分析过了）。

**9 源逐条判定**（NTS-B10 URL-only，只取机制）：

| 源 | 机制 | 判定 |
|---|---|---|
| Ghidra / GhidraMCP | 多语言 SRE 框架；工具经 MCP 暴露 | 采纳（Disassembler；MCP 暴露属上层） |
| ImHex | 十六进制作为通用底材 | 采纳（`ReToolKind::HexViewer`） |
| jadx / ILSpy / Cpp2IL | 各生态字节码→源码 | 采纳（`Decompiler` 维度） |
| frida / mitmproxy | 运行时插桩与流量观察 | 采纳（静态之外的第二条腿） |
| morluto/rea | 「一个 MCP 打通多类目标」＝工具清单是**数据** | 采纳（`ReToolKind` 表 + `probe_all`） |
| universal-modder | 领域经验库 | ❌ 不采纳：已有 `experience` 子树，造第二套即平行机制 |
| x.com article / jpg | —— | ⛔ 404，不猜内容 |

外部量化声明（星标数/倍数）按 NTS-B10.4 **不复述为事实**。

### 5. X 源：404 如实记 blocked

`x.com/i/article/2109583646684315648` 与配套图床 URL 两次 fetch 均
**HTTP 404**，无独立源可核 ⇒ 按 NTS-B10.4「记录真伪是唯一硬停」，
**不猜内容、不复述该帖主张**。

## 三、遗留（本窗未做，附原因与定位）

| 项 | 原因 | 定位 |
|---|---|---|
| 死链余 141 | 各域 owner 债，改引用即改他人内容 | `DEBT-ASSIGN-2026-10-14.md` 七域分账 |
| `plugins/scripts/*` 14 条真缺失 | 同上（迁移后文件确已不在） | 同上 |
| 18 处 `format!` 合主树 | 3 个文件是他窗 M 状态（`nt_mind`） | worktree 内已修并提交 `6c940b10a`，待其收敛 |
| `plugins_dispatchable` 字段合主树 | `nt_core.rs` / `nt_crystal_serve.rs` 他窗 M | worktree 内 `0824eff99` 已修并提交 |
| DPO 测试 2 红 | `nt_crystal_smelter.rs` / `dialogue.rs` 他窗进行中 | `test_dpo_pairs_*`，非本窗引入 |
| 84 条 stale `scripts/` tool 路径 | 同死链类 | 待分账落地 |

## 四、门态（提交时实测）

- `cargo check -p neotrix --lib`：**0 error**
- `cargo test -p neotrix --lib`：13546 过 / 2 红（DPO，他窗）
- 六门（layer/orphan/naming/crystal-plugins/doc-drift/drift-count）：主树 PASS

## 五、提交链

```
e9d5cbae9  fix(doc-drift门): 正则前缀补plugins+剔除尾部截断token(249→141)
3550d9987  docs(path-migration): 45文件scripts/→plugins/scripts/
ab9a74f16  refactor(L1分域第一刀): nt_infra 子域
df70dc9e6  refactor(L1分域): 8消费文件引用跟随
c727346f0  fix(分域收尾): 僵尸副本6文件+hub别名模块
30f707e8e  feat(re-能力面): L2感知层re域
```