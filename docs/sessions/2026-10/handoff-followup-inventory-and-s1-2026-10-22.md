# 交接：第四轮并行（S1 落地 + 3 线在飞）（2026-10-22）

> 本窗定位：把「完整后续任务清单」落成可再生视图，并按清单并行推进。
> 承接：`docs/sessions/2026-10/handoff-judge-repair-round3-2026-10-22.md`。
>
> **数字出处**：本件读数来自**主工作树（脏树，含他窗未提交 WIP）** ⇒ 属「主工作树参考数字」；
> 权威绿证据看 CI 干净检出。

---

## 1. 本窗完成

### 1.1 完整后续任务清单（可再生产物）

| 落点 | 内容 |
|---|---|
| `plugins/scripts/ops/nt_followup_inventory.py`（新） | 把「台账 163 条 + 方案阶段 + 跨来源候选」合成**一份总账**：每条给**工作流 / 阶段 / 阻塞 / 下一步**四列，按工作流分组、按阶段排序 |
| `docs/architecture/misc/roadmap/UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.md`（新） | 人读总账：总量、按工作流（7 组）、按阶段（3 阶段）、逐条明细、边界声明 |
| `docs/architecture/misc/roadmap/UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.tsv`（新） | 机读总账（id / 优先级 / 状态 / 工作流 / 阶段 / 阻塞 / 下一步 / 标题） |

**读数**：台账 163 条，其中**带阻塞标注 47 条**；跨来源候选（只计数不逐条入账）：
分诊队列 1102、零消费待复核 208、零消费接线候选 16、零消费删除候选 3。

**分类口径**（确定性，可复算）：
- 工作流：关键词命中，首个命中即定（W1 裁判与门 / W2 死面与配置面 / W3 产品差距 / W4 贸易域 / W5 能力与晶体 / W6 平台与工程基建 / W7 文档与治理 / W8 其它）；
- 阶段：阶段 1 修裁判 / 阶段 2 修机制 / 阶段 3 清存量（启发式，不是裁决）；
- 阻塞：`他窗在途|别窗|阻塞|需裁决|需产品裁决|需用户|待裁决|需属主|归属|不归本窗` 等关键词；
- 门：`--check` / `--selftest` 两态自证（产物新鲜 ⇒ rc=0；产物被篡改 ⇒ rc=1）。

### 1.2 S1：`check-fake-signal` R4 口径裁决 + 落地（选项 A）

**根因（本窗定位）**：R4 的「有真实赋值」判据只剥行尾 `;` 与 `,`；而单行结构体字面量
`Self { f: true } }` 的 RHS 是 `true } }` ⇒ 被判成「有真实赋值」⇒ **R4 被自己的守卫吃掉**
（死态不报 = 结构性假绿）。这正是台账 `fake-signal-r4-guard-awareness` 记的那条。

**两处修**：
1. 尾部 `; , }` **循环**剥净（一次 `rstrip` 只去一个 `}`，嵌套字面量有多个）；
2. 补**守卫感知**（台账里的选项 A）：`let mut f = false;` … `if <带函数调用的条件> { f = true }`
   形态 ⇒ 取值由真实探测驱动 ⇒ 豁免。判据要求「至少一处赋值被带函数调用的守卫守着」，
   守卫行须含 `if/while/match/&&/||/?` 之一且含函数调用（`name(`）。

**证据**：
- `--selftest` **6/6 判对**：R4 死态报 / R1 活态不报 / R3 死态报 / R2 死态报 / R2 活态不报 / **R4 变异承重**
  （把 `MEAS` 收紧成永不匹配 ⇒ 死态不报 ⇒ 证明判据承重）；
- 真仓 `--strict`：修复后**先**跑出 3 条原先漏报的 find（`nt_world/osint/mod.rs` 的
  `dns_ok` / `http_ok` / `fofa_ok`）⇒ 开码核实是**守卫驱动的真探测**
  （`if router.probe_and_select(...).is_ok() { dns_ok = true }`）⇒ 守卫感知豁免后回到 **0 新增**；
- 顺带把 R4 的两次 `add`（同一字段报两条）合并成**单一判据点**，消息按「零读点 / 有读点」分两种。

## 2. 在飞（本轮并行派出，尚未合并）

| 线 | 任务 | 落点 |
|---|---|---|
| S3 | 贸易域 22 条逐条分诊（可立即做 / 需裁决 / 已闭环） | `docs/architecture/misc/audit/TRADE-22-TRIAGE-2026-10-22.md`（产出中；只出裁决，不改代码） |
| S4 | neocode/neobot 剩余 8 条中可安全落地者 | `desktop-ui/ui-contract.json` 判据收紧 + `docs/architecture/misc/audit/NEOBOT-NEOCODE-NEXT-2026-10-22.md`（产出中；方案） |
| S2 | 零消费首批 16 条落地（13 接线 + 3 删除） | `neotrix-core/.../nt_memory_kb/**` |

> 三条线均在子代理内跑，**不提交**；主代理复核后统一提交。

## 3. 门状态（主工作树参考读数）

| 门 | rc | 说明 |
|---|---:|---|
| `check-fake-signal.sh --selftest` | 0 | 6/6 判对（本窗新增） |
| `check-fake-signal.sh --strict` | 0 | 0 新增（修复后真仓无新增；3 条误报经守卫感知豁免） |
| `nt_molt.py --check` | 0 | 163 条在账 |
| `nt_followup_inventory.py --check` | 0 | 总账与源一致 |
| `nt_followup_inventory.py --selftest` | 0 | 分类/阻塞/新鲜度各自判对 |

## 4. 仍开（阶段 1 收官前的硬阻塞，均需他窗先落地）

| 阻塞 | 归因 |
|---|---|
| 反射门 R1 剩 1 条 | `ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md`（在 `docs/architecture/absorption/` 下）他窗在途（`git status` = AM） |
| 反射门 R6（干净检出 24 个文件） | 全部他窗在途 WIP（归因表 `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md`） |
| `plugins/scripts/ops/nt_ci_wiring.py` 红 | 反射门那步 `continue-on-error`（依赖 R1+R6） |
| 剩 5 道红门 | skill-gate（B+C）/ crystal-plugins（B）/ merge-ready（B+D）/ commit-deletions（D）/ fake-signal（**本窗已修**） |
| 晶体边界 3 处产品码 | 落点文件他窗在途 |

## 5. 收工自查

### 5.1 worktree 去向

- 本会话未新建 worktree；存量 3 个（`neobot-e2e-build` / `exit-code-verify` / `full-cycle-phases`）均为他窗产物。
- `full-cycle-phases` 近 3h 有活动 ⇒ 他窗在用，⛔ 不动。

### 5.2 未提交改动的去向

| 文件 | 改动 | 去向 |
|---|---|---|
| `plugins/scripts/check-fake-signal.sh` | S1 全部改动（`--selftest` / `analyze_source` / R4 修复 + 守卫感知） | 本窗提交 |
| `plugins/scripts/ops/nt_followup_inventory.py`（新） | 总账生成器 | 本窗提交 |
| `docs/architecture/misc/roadmap/UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.{md,tsv}`（新） | 总账产物 | 本窗提交 |
| `TODO.yml` | `fake-signal-r4-guard-awareness` 追加落地记录 | 本窗提交 |
| S2/S3/S4 三条线的产物 | 见各自报告 | 待主代理复核后提交 |

### 5.3 门状态

- `check-fake-signal.sh --selftest` rc=0；`--strict` rc=0（真仓 0 新增）。
- `nt_molt.py --check` rc=0；`nt_followup_inventory.py --check` rc=0。
- `nt_worktree_gate.sh check` rc=4（存量，非本窗引入）。

### 5.4 记录硬核验

- ☑ `--selftest` 6/6 与变异承重当轮实跑（输出已贴）。
- ☑ 修复后真仓 `--strict` 从「3 条新增」到「0 新增」，中间态（3 条误报）已开码核实为守卫驱动。
- ☑ 台账追加后 `nt_molt.py --check` rc=0。
- ☑ 重章：本文写完即 stamp。

### 5.5 非作者读

| 读件人 | 日期 | 复核条目 | 裁决 | 证据 |
|---|---|---|---|---|
| （待填） | | | | |

### 5.6 破损归属

- 本窗**修掉**一条既有缺陷（R4 被自己的守卫吃掉 ⇒ 死态不报 = 假绿）。该缺陷自 2026-10-07
  建门起就存在，本窗在「加 selftest」时才暴露 ⇒ 记「既有缺陷，本窗修复」。
- 本窗**未触碰**他窗在途文件。
