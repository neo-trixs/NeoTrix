# 评测：后续任务调整 + 交接合理性 + 修订todo（2026-10-13）

> **触发**：用户要求「评测后续任务是否需要调整」「评测交接任务是否合理」「重新给出todo」。
> **结论先行**：后续任务需大调（4 项 DEFERRED）；交接写法需修正一处；
> todo 已修订（见本会话 todowrite）。

---

## 1. 后续任务调整评测

### 1.1 现状（开码核实，非印象）

| 事实 | 证据 |
|---|---|
| 他窗 neobot 断裂 | `nt_agent.rs:1792 dsh_api_base` 未提交 WIP，`cargo check -p neotrix-neobot` 红 |
| 他窗 8+ neobot 文件活跃 | `lib.rs, nt_agent.rs, nt_budget.rs, nt_capability_hub.rs, ...` 全 M |
| 他窗实时改我依赖 | `binary_analyzer.rs` 10 分钟内有改动 |
| 他窗改 capability-tree | `evolution.rs, cli.rs` 30 分钟内有改动 |
| 他窗改 nt_crystal_serve.rs | 30 分钟内有改动 |
| 我的 rea 依赖面 | `BinaryAnalyzer::new/parse` 公开 API 当前完整，但所属文件正被改 |
| 我的 lib 回归 | `cargo test --lib nt_neocli` **141 passed**（缓存 neobot，无回归） |
| 我的 bin 验证 | **不可能**（neotrix-core 依赖 neobot，bin 目标必连带编译 neobot） |

### 1.2 调整裁决

| 任务 | 原计划 | 调整后 | 理由 |
|---|---|---|---|
| neocli rea 验证 | 本会话完成 | 🚫 **BLOCKED** | neobot 红 + 依赖被实时改。解阻：他窗提交修复且 10min 无人碰 |
| merge 3b-remainder | 留给所属窗口 | ⏸️ **DEFERRED**（维持） | 文件归属约定，原判断正确 |
| merge 3c | 改代码 | ▶️ **已转 DESIGN-ONLY** | 无法验证时只给方案不动代码（本会话已产出 DESIGN-L5-PHASE3C） |
| merge Phase 4 删死代码 | 待做 | ⏸️ **DEFERRED** | 删代码必须全树绿时验证（需 all-targets 确认零影响） |
| P0-2 remainder | 待做 | ⏸️ **DEFERRED** | capability-tree 文件他窗活跃中 |
| migrate 执行段 | 待做 | ⏸️ **DEFERRED** | neobot（会话存储所在 crate）正被重构，此时接线属高风险 |

**核心原则**：验证通道断裂时，**只产出不依赖验证的交付物**（纯文档/设计），
不动任何需编译验证的代码。这是诚实，不是消极。

### 1.3 本会话实际交付（均不依赖断裂通道）

| 交付 | 验证方式 | 状态 |
|---|---|---|
| Phase 3c 设计文档 | 纯文档，零代码风险 | ✅ |
| neocli rea 代码（写+暂存） | rustfmt 解析通过（仅格式差异，零语法错误） | ✅ WRITTEN-BLOCKED |
| lib 141 测试无回归 | 缓存 neobot 跑通 | ✅ |

---

## 2. 交接任务合理性评测

### 2.1 合理的部分

- 落账文档链（ABSORPTION + REVIEW + ADR + DESIGN）完整，证据可追溯。
- 已验证代码的提交都有测试证据（bridge 12 passed，门 selftest PASS）。
- todowrite 状态与实际一致（DONE 都有证据）。

### 2.2 ⛔ 必须修正的一处：rea 不得记为"完成"

**问题**：若交接表写「neocli rea 接线完成」，即构成 **假勾选**。

**依据**：SKILL.md 2026-10-12 教训「写文档时先把『我做了但没做的事』写准，
别让交接表出现假勾选」+「动作必须与实际执行过的命令一致」。

**事实**：
- ✅ 做了：子命令定义 + match arm + `cmd_rea` 实现 + import（9 处命中）
- ✅ 做了：`git add` 暂存（防 `git clean` 吃掉）
- ✅ 做了：rustfmt 解析确认（零语法错误）
- ❌ **没做**：`cargo check --bin neocli` 类型检查（被 neobot 断裂阻断）
- ❌ **没做**：`cargo test --bin neocli`（同上）
- ❌ **没做**：真机跑 `neocli rea <binary>`（同上）

**正确记法**：`WRITTEN-BLOCKED` —— 代码写完已暂存，验证被阻断，
解阻条件明确（他窗提交 neobot 修复 + binary_analyzer 10min 无人碰）。

**本评测即修正**：此后任何 handoff 不得将 rea 记入"完成"列，
直到上述三条验证命令逐条跑通。

### 2.3 交接任务本身合理

文档化 + 暂存保护 + 诚实标记，三者都做了。交接任务合理，
**不合理的是把未验证记为完成** —— 已在本节修正。

---

## 3. 修订后 todo（已同步到 todowrite）

- ✅ DONE：10 纯模块 + bridge/gate/replay/esc/truncate/focus/undo + 门 selftest + merge Phase 0-3b（部分）+ Phase 3c 设计
- 🚫 BLOCKED：neocli rea 类型检查（解阻条件见 1.1）
- ▶️ 隐含：他窗提交后第一时间跑 `cargo check --bin neocli` + `cargo test --bin neocli`
- ⏸️ DEFERRED ×4：migrate 执行段 / capability-tree selftest / nt_crystal_serve 切换 / Phase 4 删除

---

## 4. 给下一窗口的三条指令（优先级排序）

1. **先看 neobot 是否已绿**：`cargo check -p neotrix-neobot --lib`。
   绿了 → 立刻验证 rea（`cargo check --bin neocli` + 真机跑）。
   还红 → 什么都别动，继续等。
2. **验证 binary_analyzer 公开 API 未变**：`rg 'pub fn (new|parse)'`。
   变了 → rea 代码要跟着改（`cmd_rea` 的调用点）。
3. **不要提交 rea 为 feat**：验证通过前，它只能是 WIP 状态。
   暂存（已做）+ 本评测（已写）就是它的全部归属。
