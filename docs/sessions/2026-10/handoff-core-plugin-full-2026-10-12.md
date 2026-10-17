# Handoff — Esc 阶梯吸收 + 全仓核心/插件梳理扩展（2026-10-12 第三窗口）

## 0. 触发

用户第三次要求「整体核心和插件梳理，给出核心建议」。
前版只覆盖 `nt_crystal_core/plugins/` ⇒ 本次**扩到全仓**。

## 1. 本次做完的

### 1.1 吸收：Esc 阶梯（最后一条高价值纯规则）

`nt_neocli/nt_neocli_esc.rs`（287 行 / 14 测试）。
上游 `interaction.en.md` 的 `Esc` 行：分层优先级状态机，
一次 Esc 只做一件事，按固定顺序逐级下探（help → preview → command menu →
file menu → mouse selection → input selection → queue selector →
interrupt → clear input → double-tap rewind）。

**UNVERIFIED 已显式记账**：双击阈值上游未给值，取 300ms 并常量化
（`DOUBLE_ESC_MS`），改它等于改 rewind 灵敏度。

### 1.2 全仓梳理（`CORE-PLUGIN-REVIEW-FULL-2026-10-12.md`）

子代理初稿 → 主代理逐条开码复核（5 条关键断言全部 ✅）。

## 2. 最重要发现 🔴

**`nt_crystal_core` 与 `nt_mind` 是两个互不引用的独立 L5 核心。**

- `rg 'nt_mind' nt_crystal_core/` = **0 命中**
- 两者都自称「核心」、都在 L5、都做推理/进化
- `nt_mind` 被 `entry/{daemon,brain,interactive,headless,exec,...}` 重度消费
- `nt_crystal_core` 被 `nt_tui_app`（L1）消费

⇒ 不是重复代码（模块名不重叠），是**两个平行宇宙**。
任何跨核心需求都要两边各实现一遍。**这是全仓最高优先级结构风险。**

## 3. 全仓数字（已核实）

| 维度 | 值 |
|---|---|
| L5 核心 | **2 个**（互不引用） |
| 能力树节点 | 326（运行时注册，`spine::dispatch` 4+ 生产调用点） |
| 并行「插件」机制 | **4 套**（CrystalPlugin / nt_op_plugin / nt_plugins / nt_io_plugin HMR）+ L0 CapabilityRegistry |
| 技能 | 50 条（index 驱动，驻留审计在生产运行） |
| 二进制 | 25 个（6 个偏薄，均非空壳） |
| `dead_modules` | 唯一条目 `l6_meta/memory`（3 个） |

## 4. 核心建议（P0–P2）

- **P0-1** 裁决两核心关系（分工 or 合并）—— **需作者输入**
- **P0-2** 给三个门补 `--selftest`（crystal-plugins / 能力树 / 技能审计）
- **P1-1** 四套插件机制统一命名（加对照表）
- **P1-2** crystal_core 零消费者插件接线或归档（含「觉醒簇」）
- **P2-1** 修 serve 注册点不一致（`NtLocalModel`）
- **P2-2** `MemoryOrchestrator` 同名消歧
- **P2-3** 薄壳 bin 标注

## 5. 健康的部分（不要动）

能力树（真在用）、技能体系（最健康）、`nt_io_plugin/registry`（HMR+事务+回滚）、
L0 `CapabilityRegistry`（16 trait 实现）。**已接线 ≠ 需要改** —— 动了就是回归。

## 6. 验证

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **13404 passed / 0 failed**（含我的 105） |
| `cargo clippy --all-targets` + 三 lint | 我的文件 **0 命中** |
| pre-commit 命名门 | 0 新增违规 |

## 7. 提交

| commit | 内容 |
|---|---|
| `f34370833` | 3 文件 / +532（Esc 模块 + mod.rs + 全仓梳理文档） |

`git show --stat` 自查：**只含我的 3 文件，零他窗文件**。

## 8. 收工自查

- [x] `nt_worktree_gate.sh check` 已跑（`/private/tmp/nt_wt8` 非本会话所开）
- [x] 本会话**未开任何 worktree**（上轮的 `nt-neocli-verify` 已 remove）
- [x] 本 handoff 已写
- [x] 本会话我的文件 **0 未提交**
- [x] 全程未碰他窗活跃文件
