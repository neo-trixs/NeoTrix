# 死链清零 · 按图索引的正式任务计划（2026-10-15）

> 依据：`check-doc-drift.sh` 实测 9 条账本外新增（`7→8→9` 随他窗写作流动）。
> 方法：每条链 = 路径 → 来源（文件:行） → 性质 → owner → 动作 → 验证门 → 关闭判据。
> **链条缺任一环不开工**（完整性纪律）。

## 索引图

```
                    ┌─ D1..D7 ── ABSORPTION-REA-FULL ── owner: REA吸收窗 ──▶ 动作A（去前缀）
                    │                    │ staged待提交，不碰
死链9条 ─┬─ 外部事实 ┤
         │          └─ D9 ── NEOCLI-MASTER ── owner: neocode窗 ──▶ 动作B（补真身/改表述）
         │                       │ cold+clean，本窗可执行
         └─ 计划性引用 ── D8 ── EXEC-PLAN ── owner: neocode融合窗 ──▶ 动作C（等落盘）
                                    │ HOT，不碰

验证门（统一）: check-doc-drift.sh → 该路径消失 + check-path-rewrite-safety.sh PASS
关闭判据（统一）: drift-count 棘轮值下降且 --strict PASS
```

## 链条明细

### D1..D7（外部事实 · rea 仓）—— owner: REA 吸收窗

| # | 路径 | 来源行 | 动作 |
|---|---|---|---|
| D1 | `docs/architecture.mermaid` | REA-FULL:16,368 | → rea 仓内 architecture.mermaid |
| D2 | `docs/cli.md` | REA-FULL:370 | → rea 仓内 cli.md |
| D3 | `docs/installation.md` | REA-FULL:373 | → rea 仓内 installation.md |
| D4 | `docs/mcp-contracts.md` | REA-FULL:42,369 | → rea 仓内 mcp-contracts.md |
| D5 | `docs/testing.md` | REA-FULL:308,372 | → rea 仓内 testing.md |
| D6 | `docs/tool-design.md` | REA-FULL:74,371 | → rea 仓内 tool-design.md |
| D7 | `scripts/rea.mjs` | REA-FULL:21 | → rea 仓内 scripts/rea.mjs |

- **性质证据**：该文件 §0 声明范围 `https://github.com/morluto/rea/` 全仓库；
  本仓 `[ -e ]` 全 GONE。
- **为什么是去前缀而不是改指**：本仓从未有这些文件，改指是伪造。
- **触发器**：该文件 staged 待提交 + 曾 HOT ⇒ **本窗不碰**，owner 提交后若仍在，
  按本表执行（逐串替换 + 行数守恒自检 + 安全门）。
- **验证**：`bash plugins/scripts/check-doc-drift.sh` → 7 条消失；
  `bash plugins/scripts/check-path-rewrite-safety.sh` → PASS。

### D8（计划性引用）—— owner: neocode 融合窗

- **路径**：`docs/architecture/NEOCODE-TTY-MATRIX.md`
- **来源**：EXEC-PLAN-NEOCODE-FUSION-2026-10-15.md:96,108
  （"真机表**落盘** `docs/architecture/NEOCODE-TTY-MATRIX.md`"）
- **性质证据**："落盘"是将来动作，文件是**计划产物**，不是腐烂引用。
- **动作**：owner 落盘该文件后**自动关闭**；若计划取消，改表述为
  "计划落盘（未发生）"退出 token 空间。
- **触发器**：源文件 HOT ⇒ 本窗不碰。
- **验证**：文件存在（`[ -e ]`）或引用消失。

### D9（子路径引用）—— owner: neocode 窗，本窗可执行

- **路径**：`skills/config/profiles`
- **来源**：NEOCLI-MASTER-TASKLIST-2026-10-13.md:136,196
  （"`doctor_backends/skills/config/profiles`＋bin 内单测"）
- **性质证据**：它是 `doctor_backends/` 下的相对子路径（neocode doctor 后端的
  skills 配置目录），不是本仓 `skills/` 根引用。
- **动作**：改表述为 `doctor_backends` 下的 `skills/config/profiles`
  （补全相对前缀，退出裸 `skills/` 抽取）。
- **触发器**：源文件 cold + clean ⇒ 本窗执行。
- **验证**：同统一验证门。

## 执行顺序

```
现在（本窗）  D9（cold+clean，单行改表述）
     ↓
owner 收敛后  D1..D7（按上表逐串替换）
     ↓
owner 落盘后  D8（自动关闭；取消则改表述）
     ↓
收尾          drift 棘轮收到新实测值（干净检出）+ --strict PASS
```

## 链条完整性自检（本计划）

- [x] 每条有来源文件:行（可复查）
- [x] 每条有性质证据（`[ -e ]` / 范围声明 / 上下文引用）
- [x] 每条有 owner（吸收窗 / 融合窗 / neocode 窗）
- [x] 每条有动作（去前缀 / 落盘 / 改表述）
- [x] 每条有验证门（同一两条门）
- [x] 每条有触发器（HOT/待提交 ⇒ 等；cold+clean ⇒ 做）
- [x] 有统一关闭判据（棘轮下降 + --strict PASS）
