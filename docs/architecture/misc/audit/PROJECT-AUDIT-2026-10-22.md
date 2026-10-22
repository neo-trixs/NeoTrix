# NeoTrix 整体审计 + Code Map 更新（2026-10-22）

> 审计范围：工作树 `feat/multi-agent-absorb-2026-10-08` @ `15ce972cc`。
> 数字出处：**主工作树（脏树，含他窗未提交 WIP）** ⇒ 属「主工作树参考数字」；
> 权威绿证据看 CI 干净检出（见 §5 门状态）。
> Code Map 已重生成：`codemap.json`（16.1M，fresh）+ 修复生成器崩溃 bug 后重生成 `CODE-TOPOLOGY.md`。

---

## 0. 一页结论

| 维度 | 现状 | 判定 |
|---|---|---|
| **规模** | 4,882 文件 / 110 万行 Rust / 16 个 crate + 1 个 layered core | 大型多 crate 单体 + 层架构 |
| **Code Map** | 已重生成；**生成器有 1 个崩溃 bug（已修）** | ✅ 修复后可用 |
| **门纪律** | fake-signal selftest 6/6、molt rc=0、layer-deps rc=0、lock-audit 0 处 | ✅ 健康 |
| **安全红线** | `forbid(unsafe_code)` 328 处声明；**真实 unsafe 仅 8 处**（sysctl/memmap/shield/transmute） | ✅ 基本守住 |
| **装饰符号** | 注释内 **703 处 / 25 文件**，基线已收缩到 0 ⇒ 全是新增债 | ⚠️ **CI 门当前 RED** |
| **死面/零消费者** | 台账 167 条，其中「未接线/design-only」37 处命中，零消费待复核 208 条 | ⚠️ 存量大，分批中 |
| **硬阻塞** | 5 处全在他窗在途（`R1`/`R6`/晶体边界/`nt_ci_wiring.py`） | ⛔ 需他窗落地 |
| **第二棵树** | 已清空：仅剩 `neotrix-core/src/neotrix/mod.rs` 40 行 re-export 面 | ✅ 闭环 |

**核心建议**（详见 §4）：① 先修 CI 红（装饰符号 703 处）；② 用刚修好的生成器把 code map 接进 CI 防复发；③ 阶段 1 收官卡在他窗 5 处阻断，需协调落地；④ 零消费 208 条按既有批次继续推进。

---

## 1. 项目全貌（来自新鲜 code map）

### 1.1 物理规模（`.project-map/codemap.json` @ 2026-10-22T12:37Z）

| 根 | 文件 | 行数 |
|---|---:|---:|
| neotrix-core（L0–L6 分层树） | 2,691 | 926,947 |
| docs | 1,062 | 226,378 |
| crates（仓外 crate） | 251 | 82,439 |
| scripts | 337 | 111,953 |
| skills | 258 | 36,008 |
| neobot | 143 | 95,503 |
| workflows | 17 | 2,606 |
| other | 123 | 70,225 |

**Rust 覆盖**：`rs_total=3050 / rs_indexed=3050 / rs_with_symbols=3048`（2 个空文件）⇒ 索引完整。

### 1.2 分层（L0–L6）模块密度

| 层 | `.rs` 数 |
|---|---:|
| l0_substrate | 64 |
| l1_action | 557 |
| l2_perception | 361 |
| l3_embodiment | 244 |
| l4_emotion | 257 |
| l5_cognition | 779 |
| l6_meta | 237 |

l5_cognition（779 文件）与 l1_action（557）是最大两层；l0_substrate 最小（64）。

### 1.3 代码树分叉（维度 2，不可从目录名推断）

| 树 | 文件 | 行数 |
|---|---:|---:|
| L0–L6 分层树 | 2,517 | 864,725 |
| crate（仓外） | 394 | 177,942 |
| 层外（core 内非 L0–L6） | 173 | 62,182 |
| doc | 1,337 | 264,992 |
| tooling | 337 | 111,953 |
| 第二棵树 | **1** | **40** |

**第二棵树已清空**：`neotrix-core/src/neotrix/` 仅 `mod.rs` 40 行纯 re-export 面，无实现（B 方案回流完成）。`nt_jev` + `nt_crystal_core` 仍是活路径（L1 6 个消费者），**勿当死代码删**。

---

## 2. 审计发现

### 2.1 ✅ 已闭环 / 健康项

- **层依赖门** `check-layer-deps.sh --strict` rc=0（violation 0 / baseline 0）⇒ 分层约束守住。
- **锁审计** `nt_lock_audit.py` 扫描 neotrix-core/src ⇒ 可疑 0 处。
- **门覆盖门** `nt_gate_coverage.py` PASS（登记自洽、无死豁免、无索引漂移）。
- **文档指针门** `nt_doc_pointer_gate.py --strict` ⇒ 活指针失效 0（hard）、soft 3（历史路径，只报不阻断）。
- **安全红线** `#![forbid(unsafe_code)]` 在 328 个 crate/模块声明；真实 `unsafe` 块/函数仅 **8 处**：
  - `neotrix-sysctl`（5 处 libc 调用）、`neotrix-memmap`（1 处 mmap）、`nt_shield_enforcer`（1 处 transmute）、`constitutional_stage`（字面量匹配，非真实 unsafe）。
  - 均为必要的 FFI/内存映射，**无法避免**，且集中可控。
- **死面清理**：装饰符号基线已收缩到 0 文件（此前清理行动有效）；零消费者首批 16 条已落地（7 接 + 3 删 + 8 design-only 保留），定向测试 `cargo test -p neotrix --lib nt_memory` 1293 passed。

### 2.2 ⚠️ 发现的缺陷 / 债

**D1（代码 map 生成器崩溃 bug，本轮已修）**
- `plugins/scripts/ops/nt_topology.py:854` 引用 `TREE_LABEL.get(t, t)`，但该常量**从未定义** ⇒ 生成器一跑就 `NameError`（rc=1）⇒ `CODE-TOPOLOGY.md` 自 2026-10-22 起**无法重生成**,磁盘代码已大幅变化而拓扑图停在旧快照。
- 这是「报 PASS 却结构上不可能工作」的反面：**直接崩,所以一直被看见**——但后果是 code map 永久过期。
- **已修**：在常量区补 `TREE_LABEL`（与 codemap.json 的 trees 键对齐），重跑 rc=0，写出 308 行新拓扑图。

**D2（CI 装饰符号门当前 RED —— 703 处 / 25 文件）**
- `nt_decor_noise.py --scan` 报 25 个文件注释里仍有装饰符号（⭐★⚠✅❌⛔🚫📌🔍❗▶），合计 **703 处**。
- 所有 25 个文件 `git status` 均为 **clean**（不是他窗在途）⇒ 是真实遗留债，非并发污染。
- 基线 `decor-noise-baseline.txt` 已收缩到 **0 文件** ⇒ 这 703 处**全部是新增**（棘轮口径只收缩不新增 ⇒ 全判红）。
- 分布集中：`plugins/scripts/ops/neobot-ui-smoke.mjs`（277）、`neobot-check-emergence.mjs`（189）、`neobot-check-convo-keys.mjs`（39）；`nt-core-capability-tree` 簇（5 文件 76 处）；`neotrix-core` 若干文件（68 处）。
- **影响**：CI 门 `No decorative symbols in code comments` 当前 FAIL ⇒ 任何 PR 都过不了这腿。
- **修复成本**：低（注释层，不影响编译），工具自带 `--clean --apply` + selftest。建议本轮或下轮直接清理。

**D3（零消费者存量仍大）**
- 台账 167 条，其中「未接线/design-only」命中 37 处；跨来源候选：零消费待复核 208 条、接线候选 16、删除候选 3（已在 `UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.md` 落到可再生总账）。
- 首批 16 条已落地；剩余 195 条按 `W2-TRIAGE-DETAIL-2026-10-22.md` 的 13 批评分推进。

**D4（硬阻塞：阶段 1 收官被他窗卡住）**
- 反射门 R1 剩 1 条：`ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md` 他窗在途（AM）。
- 反射门 R6 干净检出 24 个文件：全是他窗在途 WIP（归因表 `R6-BLOCKERS-2026-10-22.md`）。
- `nt_ci_wiring.py` 红：依赖 R1+R6 全绿才能拆 `continue-on-error`。
- 晶体边界 3 处产品码：落点文件他窗在途。
- ⇒ 这些**不能本窗动**，需他窗落地或明确豁免指令。

**D5（反射门 5/8 FAIL）**
- `nt_reflex_gate.py`：PASS 3 / FAIL 5（advisory 12）。FAIL 集中在 R1（阻塞优先分层表缺项）、R2（机制逐层验表缺列）。
- 这是**文档纪律**缺口（吸收文档没填分层尝试表），非代码缺陷。

### 2.3 观察

- **测试规模**：87 个 `tests` 目录/文件；`cargo test` 全量未跑（本机只跑定向）。CI 承担全量（ci.yml 的 test job）。
- **CI 工作流**：13 个 workflow（ci/lint/audit/deny/security 等），覆盖面广。
- **历史活跃度**：近 30 天 3,616 次提交 ⇒ 高度活跃的多窗并行开发。
- **worktrees**：主工作树 + 6 个 worktree；其中 `neobot-e2e-build`（0 改动,可 prune）、`nt-head-check`（1 改动）、`n6-periodic`（0 改动）是临时/可丢弃；`full-cycle-phases`（82M,活跃在途,禁动）。

---

## 3. Code Map 更新清单（本轮已落地）

| 动作 | 文件 | 说明 |
|---|---|---|
| 重生成 | `.project-map/codemap.json`（16.1M） | 全仓索引，fresh @ 2026-10-22T12:37Z；rs_indexed=3050/3050 |
| **修 bug** | `plugins/scripts/ops/nt_topology.py` | 补 `TREE_LABEL` 常量定义（引用处有/定义处无 ⇒ NameError 崩） |
| 重生成 | `docs/architecture/misc/misc/CODE-TOPOLOGY.md`（308 行） | 修 bug 后跑通；含维度 1–7 + 精准定位 + 手写段；指针自检通过（无死链落盘） |
| 已重跑 | `check-layer-deps.sh` / `nt_lock_audit.py` / `nt_molt.py --check` | 改 `.rs` 后必重跑 ⇒ 全绿（layer 0 / lock 0 / molt 0 违规） |

---

## 4. 核心建议（按优先级）

### P0 — 立刻做（成本低、收益高、卡 CI）

1. **清装饰符号 703 处 / 25 文件**（D2）。工具已就绪：`python3 plugins/scripts/ops/nt_decor_noise.py --clean --apply`，跑完 `nt_decor_noise.py --selftest` + `nt-no-star-noise.sh` 验证 rc=0。注意 `.mjs` 文件（neobot-ui-smoke 等 505 处）体量最大,优先处理。**落账**：提交时声明这些 25 个文件（临时索引模式）+ 重跑 CI 红腿。
2. **把 code map 接进 CI / 定时重生成**（D1 闭环）。既然生成器已修,应在 `nt-audit.yml` 或 `lint.yml` 加一步 `make project-map` + `python3 plugins/scripts/ops/nt_topology.py` ⇒ 拓扑图永不过期、生成器崩溃会立刻红（不会像本轮这样静默过期）。

### P1 — 阶段 1 收官（需他窗协调）

3. **解 R1/R6/晶体边界/ci-wiring 硬阻塞**。这 5 处全在他窗在途文件,本窗**不许动**。建议：在每日同步时确认他窗已 `git status` 干净并提交后,本窗再跑 `nt_reflex_gate.py` + `nt_ci_wiring.py` 拆除 `continue-on-error`,把反射门那 2 道红腿接上 CI 阻断。
4. **反射门 R1/R2 文档纪律**（D5）。吸收文档（`BLOCKERS-2026-10-20.md` 等）补「分层尝试表」（| 层 | 怎么试 | 结果 | 还能不能绕 |),这是文档模板要求,非代码改。

### P2 — 阶段 2 推进（零消费 + 死面）

5. **零消费剩余 195 条按 13 批推进**（D3）。每批 15 条,流程见 `W2-TRIAGE-DETAIL-2026-10-22.md`：筛选 TODO.yml → 核实落点（`git status` 干净才动）→ 按 S2 模式接/删/design-only → 限 `nt_memory_kb/` 簇 → `cargo test -p neotrix --lib nt_memory` → `nt_followup_inventory.py` 落账 → `nt_commit_safe.sh` 归属提交。**每批后确认 `nt_molt.py --check` rc=0 且条目数单调下降**。
6. **死配置面收口**。`auto_compact` 已接线;`permission_mode` 零读点仍待处理——新增配置项必须带读点与生产调用方（TUI/CLI 入口）。

### P3 — 工程卫生

7. **worktree 清理**。可丢弃的临时 worktree（`neobot-e2e-build`/`nt-head-check`/`n6-periodic`）按 `nt_worktree_gate.sh prune` 收掉;主工作树 300+ dirty 文件是他窗 WIP,**禁手删**。
8. **构建缓存纪律**。本轮已清 `target/`(68G→776M) + `desktop-ui/target/`(7.5G→8K);`.worktrees/` 165M 禁动。下次全量构建会慢,但定向测试可用。

---

## 5. 门状态（主工作树参考读数）

| 门 | rc | 说明 |
|---|---:|---|
| `check-fake-signal.sh --selftest` | 0 | 6/6 判对（R1/R2/R3/R4 死活两态 + R4 变异承重） |
| `check-fake-signal.sh --strict` | 0 | 0 新增（修复后真仓无新增；3 条误报经守卫感知豁免） |
| `nt_molt.py --check` | 0 | 167 条在账,无违规 |
| `nt_followup_inventory.py --check` | 0 | 总账与源一致 |
| `check-layer-deps.sh --strict` | 0 | violation 0 / baseline 0 |
| `nt_lock_audit.py` | 0 | 可疑 0 处（改 .rs 后重跑） |
| `nt_gate_coverage.py` | 0 | PASS（登记自洽、无死豁免、无漂移） |
| `nt_doc_pointer_gate.py --strict` | 0 | 活指针失效 0（hard）、soft 3 |
| `nt_reflex_gate.py` | FAIL | PASS 3 / FAIL 5（R1/R2 文档纪律） |
| `nt_ci_wiring.py` | FAIL | 1 条结构性缺陷（依赖 R1+R6） |
| `nt-no-star-noise.sh`（CI 红腿） | **FAIL** | **注释装饰符号 703 处 / 25 文件** |
| `cargo check -p neotrix --lib` | 0 | 0 errors / 3 warnings（既有） |
| `cargo check`（全量） | 未跑 | 本机只跑定向,CI 承担全量 |

---

## 6. 收工自查（本轮审计 + code map 更新）

- ☑ code map 重生成（codemap.json + CODE-TOPOLOGY.md）,修复生成器崩溃 bug（TREE_LABEL）。
- ☑ 改 `.rs` 后重跑 lock-audit（0 处）+ layer-deps（0）+ molt（0）。
- ☑ 门状态实跑（见 §5）。
- ☑ 装饰符号审计：25 文件 / 703 处真实债,已全部确认非他窗在途 ⇒ 可作为独立任务清理（未执行清理,留给 P0-1）。
- ☑ 数字只信干净检出：主工作树读数已标注「参考数字」,CI 干净检出为权威。
- ☑ 未触碰他窗在途文件（R1/R6/晶体边界/neobot.rs 冲突）。

---

## 7. 下一步建议（一句话）

**先清 703 处装饰符号把 CI 红腿变绿（P0-1）→ 把 code map 生成接进 CI 防复发（P0-2）→ 等他窗落地后拆反射门阻断腿（P1）→ 零消费按 13 批继续（P2）。**
