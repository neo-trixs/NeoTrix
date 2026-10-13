# 目录架构梳理与整合方案（LAYOUT-CONSOLIDATION）

> 生成于 2026-10-13。所有数量为**本机实测**（`find … -type f | wc -l` 与
> `git ls-files <dir> | wc -l`），磁盘数 vs git 跟踪数列出以区分「生成物」与
> 「源码」。判定口径遵循 AGENTS.md R-SCAN / R-GRAN：grep 只找候选，结论以
> git 跟踪状态 + 读现场为准。
>
> 本文是**梳理 + 清单 + 方案**，尚未执行任何移动/删除/改名。执行前需确认范围（见 §8）。

---

## 0. 一句话结论

仓库可干净切成四层，彼此职责不重叠：

| 层 | 目录 | 角色 |
|---|---|---|
| **意识体核心（主代码）** | `neotrix-core/` + `crates/`（+ `Cargo.*`/`Makefile`/`clippy.toml`/`deny.toml`/`config/`） | Rust 工作区，L0–L6 认知内核 + 12 crate |
| **插件系统** | `.opencode/` + `config/capability_systems.toml` + `crates/nt-core-capability-tree` + `crates/neotrix-neobot` | opencode agent 插件宿主 + 内部 crystal/spine 能力插件 |
| **Skill + 脚本（待整合为插件）** | `skills/` + `scripts/` | 62 个 SKILL + ~50 门 + `scripts/ops` 工具集 |
| **文档 / 记忆 / 数据** | `docs/` + `sessions/` + `notes/` + `datasets/` + `models/` + `.neotrix/` | 正典文档、交接记忆、忽略的数据/权重/运行时状态 |

另有 **4 个与主代码无关的归档候选**（`main.go`、根 `package.json`、`.pyc/.DS_Store`、空 `apps/`）与一批 **gitignored 生成物**（`.project-map/`、`.cache/`、`datasets/` 等，本就不入库、重建可得）。

---

## 1. 目录分类总表（实测）

磁盘文件数 / git 跟踪数；「-」= 被 `.gitignore` 忽略。

| 目录 | 磁盘 | 跟踪 | 归属 | 说明 |
|---|---:|---:|---|---|
| `neotrix-core/` | 2576 | = | **主代码** | 认知内核：L0–L6 + entry/pipeline/server |
| `crates/` | 307 | = | **主代码** | 12 crate（含意识体/推理/gateway/插件 spine/neobot） |
| `Cargo.toml` `Cargo.lock` `Makefile` `clippy.toml` `deny.toml` | - | = | **主代码** | 工作区与构建配置 |
| `config/` | 6 | 6 | **主代码** | `capability_systems.toml`（插件裁决台账）+ gitleaks/cliff/license |
| `.opencode/` | 3653 | 4 | **插件** | opencode 宿主：`agent/`(4) + `node_modules/@opencode-ai/plugin` SDK |
| `skills/` | 373 | 210 | **Skill（待整合）** | 62 SKILL.md，跨 18 域 |
| `scripts/` | 290 | 247 | **脚本（待整合）** | ~50 门 + baseline + `ops/`(150+ 工具) + `probes/` |
| `docs/` | 376 | 375 | 文档 | 架构正典、标准、吸收记录、索引 |
| `sessions/` | 137 | 130 | 记忆 | handoff-* + 模板 + OPEN-DEFECTS + README |
| `notes/` | 39 | 0 | 记忆（忽略） | scratch/absorption 草稿 |
| `datasets/` | 2114 | 0 | 数据（忽略） | |
| `models/` | 75 | 31 | 数据 | 权重忽略，`training/` 校准白名单入库 |
| `.neotrix/` | 73 | 34 | 运行时+文档 | 注册/KB 状态忽略；license/agents/absorb 审计入库 |
| `.neotrix-absorb/` | 2 | 0 | scratch（忽略） | absorb cycle json |
| `.project-map/` | 20 | 0 | 生成物（忽略） | codemap+edges，30–90min 重建 |
| `.cache/` | 1 | 0 | 生成物（忽略） | `nt_feature_matrix.json` |
| `.blueprint/` | 1 | - | meta | `manifest.json` |
| `.freebuff/` | 1 | - | meta | `project-id` |
| `.github/` `.githooks/` `.cargo/` | 18/3/2 | = | CI/配置 | 与主代码相关 |
| `apps/` | 0 | 0 | **空目录** | 归档候选 |
| `target/` | - | - | 生成物 | |
| `.worktrees/` | - | - | 忽略 | |
| **`main.go`** | 1 | 0 | **🔴 无关** | 5 行 `hi` 占位 |
| **根 `package.json`** | 1 | 0 | **🔴 无关** | "Grok Bot"/Cursor/@anysphere 异源 |

顶层杂项（均主代码相关、tracked）：`AGENTS.md` `RUST-STANDARDS.md` `README.md`
`TODO.md` `TODO.yml` `REVIEW.md` `CHANGELOG.md` `DOCUMENTATION-MAP.md`
`ARCHITECTURE-MAP-ROADMAP-V2.md` `results.tsv` `CONTRIBUTING.md` `LICENSE`。

---

## 2. 意识体核心（主代码）——核心清单

### 2.1 内核 crate：`neotrix-core/`（自引用名 `neotrix`）
- **分层**：`l0_substrate` → `l1_action` → `l2_perception` → `l3_embodiment`
  → `l4_emotion` → `l5_cognition` → `l6_meta`（层归属真源 `.neotrix/layer-map.json`）。
- **意识实体（本窗定点）**：
  - `src/entry/consciousness.rs`（359 行）—— 意识核心 CLI 入口（status/tick/health/branches）。
  - `src/l5_cognition/consciousness_core/` —— `run/tick/status/branch_health_map/current_fog_sum` 单例，写回 KB。
  - `src/l5_cognition/nt_crystal_core/` —— 晶体意识（插件宿主面）。
  - `src/l5_cognition/nt_core_consciousness*/` —— 意识树/运行时/CAD。
  - `nt_core_consciousness_types.rs`（`l0_substrate`）—— 核心类型。
- **plugin 装配面**：`src/skill_loader.rs` + `src/skill_registry.rs`（加载 `skills/`）+ `src/unified_cmd.rs`/`agent.rs`。
- ⚠️ `src/neotrix/`（AGENTS.md 记「129 文件、第二棵树」）**现已只剩 `mod.rs`（1 文件）**——已实质清空，AGENTS.md 该条需更新（见 §9）。

### 2.2 认知/意识 crate 族（`crates/`）
| crate | description（Cargo.toml 实测） | 关系 |
|---|---|---|
| `neotrix-consciousness` | L5 Consciousness — state machines, GWT, crystals, trees, CAD, IIT-phi, context, emergence | **意识核心** |
| `neotrix-reasoning` | L5 Reasoning — SEAL loop, CoT, decision engines, evolution, math | **意识核心** |
| `neotrix-gateway` | L5 Gateway — model routing, skill registry, search, BYOA, capability system, gate | **意识核心**（skill/capability 路由） |
| `neotrix-multi-agent` | L5 Multi-Agent — coordination, crew, parallel, background loop, meta-panel | **意识核心** |
| `neotrix-types` | shared wire types | 基底 |
| `neotrix-sysctl` | sysctl bindings | 基底 |
| `nt-core-capability-tree` | capability tree registry, evolution engine, CLI（含 `spine.rs`） | **插件 spine** |
| `neotrix-neobot` | local-first personal agent app core + fail-closed gateway + EngineAdapter | **GUI + 插件宿主** |
| `nt-computer-cdp` | CDP transport for neobot computer_act | neobot 附属 |
| `neotrix-audit` | deterministic review machinery (pure) | 审查子系统 |
| `nt-term-viz` | 终端可视化原语 | 工具 |
| `nt-neocli-rules` | neoCLI 纯规则（零 I/O） | 工具 |

**⇒ 意识体核心 = 上表前 4 个 `neotrix-{consciousness,reasoning,gateway,multi-agent}` + `neotrix-core` 内核 + `neotrix-types/sysctl` 基底。**

---

## 3. 插件系统——插件清单

插件在本仓有**两个互不重叠的家族**，须分开盘点：

### 3.1 Family A — OpenCode Agent 插件（`.opencode/`）
宿主：`.opencode/`（opencode CLI 项目级配置 + `@opencode-ai/plugin@1.18.31` SDK）。
已跟踪 4 个 agent 插件：

| 插件 | 文件 | 角色 |
|---|---|---|
| `nt-core` | `.opencode/agent/nt-core.md` | **ConsciousnessCore 元认知代理**（读 phi/coherence/迷雾，驱动进化 tick） |
| `debug` | `.opencode/agent/debug.md` | 系统化调试 subagent |
| `build` | `.opencode/agent/build.md` | 构建 subagent |
| `review` | `.opencode/agent/review.md` | 审查 subagent |

- 运行期依赖：`.opencode/node_modules/`（SDK，未跟踪、`pnpm/npm install` 重建）；`package.json`/`package-lock.json`/`.gitignore`。
- ⚠️ 根级异源 `package.json`（Grok Bot）**不是**这个家族的一部分，属误入（§4）。

### 3.2 Family B — Crystal / Capability 插件（主代码内 + `config/`）
唯一运行时真源 = `crates/nt-core-capability-tree/src/spine.rs`（`Spine`）；发现/派发宿主 =
`nt-crystal-serve`；调用契约 = `plugin::<name>`。规格见
`docs/architecture/ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md`（spine 唯一真源 / Hub 无状态 /
adapter 在 neobot / 晶体宿主 / neobot 只读 `/v1/capabilities`）。

- **裁决台账**：`config/capability_systems.toml`（P4，2026-10-08）—— 记录 **13 套**并行能力/插件
  表示法，处置闭集 = `spine | active | bridge-only | dormant | deprecated`，门
  `scripts/ops/check_capability_inventory.sh` 校验（只查存在性/漂移/证据，**不**查消费者数）。
- **插件实体代码**：`crates/neotrix-neobot/src/nt_plugins.rs`（1224 行）+ `nt_op_plugin.rs`（442 行）。
- fail-closed 规则：多 op 缺 op⇒Err（不回落）；二进制缺失⇒health Unhealthy⇒executability 降级。

### 3.3 Family C — 晶体内核插件（Rust 模块，编译期插件）
`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/` —— 31 个顶层插件 + `modules/` 6 子模块
（实测 2026-10-13）。内核/插件边界由 `scripts/check-crystal-plugins.sh` 强制（G1 内核禁引
`plugins::` / G2 插件须声明 / G3 兼容层 `pub use`）。方向律：内核禁引 plugins::，插件可引内核。

### 3.4 Family D — 外部 CLI 插件（descriptor 驱动，热插拔）
真源 `neotrix-core/src/l1_action/nt_act/nt_act_dev_tools/external_cli_plugins.rs`；descriptor 落盘
`$NEOTRIX_PLUGINS_DIR` 或 `~/.config/neotrix/plugins/*.json` 即被发现。门
`scripts/check-cli-plugin-descriptors.sh` → `nt_cli_plugin_probe.py`（判据从 Rust struct 正则抽）。

### 3.5 Family E — Skills（技能）
`skills/`（62 SKILL.md），清单 `skills/index.json`；主代码 `skill_loader.rs` + `skill_registry.rs` 加载。
门 `scripts/check-skill-gate.sh`。

**⇒ 插件全景 = 五族**（A opencode-agents / B capability-plugins / C crystal-kernel-plugins /
D external-cli-plugins / E skills）。统一机器可查清单已建：`config/plugin-manifest.toml`（阶 0 产出，
薄索引·指针守恒，不复制各真源正文）。

---

## 4. 归档清单（与主代码无关 / 可安全归档）

分三档，风险递增：

### 🔴 A 档：异源或纯垃圾（✅ 已于 2026-10-13 执行）
| 对象 | 证据 | 处置 | 状态 |
|---|---|---|---|
| `main.go` | 5 行 `package main … fmt.Println("hi")`；`git ls-files`=0 | 移入 `_archive/2026-10-13/foreign/` | ✅ 已移 |
| 根 `package.json` | "Grok Bot"/`productName`/author=SpaceXAI/homepage=cursor.com/`@anysphere/*`；`git ls-files`=0 | 移入 `_archive/2026-10-13/foreign/package.json.grok-bot` | ✅ 已移 |
| `.pyc`（56）+ `.DS_Store`（18） | 生成字节码 / macOS 垃圾；`git ls-files` 零命中 | `find … -delete` | ✅ 已删（剩余 0） |
| `apps/`（空目录，0 文件） | `find apps -mindepth 1` 无输出 | `rmdir` | ✅ 已删 |

### 🟠 B 档：gitignored 生成物 / 运行时状态（本就不入库，非归档对象，列此备查）
`datasets/`、`.cache/`、`.project-map/`（codemap+edges）、`models/` 权重、`.neotrix/knowledge.db`
(`.neotrix/capability_registry.json`/`edit_claims.json`/`patches`)、`.neotrix-absorb/*.json`、
`target/`、`.worktrees/`。**这些不进 git、可由脚本重建 → 只在「清磁盘」时才动，与代码梳理无关。**

### 🟡 C 档：项目记忆 / scratch（tracked 或半 tracked，非「无关」，勿归档）
`sessions/`（130，交接记忆）、`notes/`（0，scratch）、`docs/`（375，正典）、`results.tsv`
（实验记录，tracked）。这些是**项目资产**，不属于「与主代码无关」。

> ⛔ 反模式警示：**不要**把 `notes/` 当垃圾删——AGENTS.md 记过「未提交改动不在任何提交里」的
> 教训；虽然 `notes/` 被 gitignore，但 `sessions/handoff-*.md` 与 `handoff-disease-list-*.md`
> 常从 notes 提炼，删前先 `nt_find` 反查引用。

---

## 5. Skill + 脚本分布（整合现状）

### 5.1 `skills/`（磁盘 373 / 跟踪 210，62 个 SKILL.md）
域清单（每个域 1+ SKILL.md）：`architecture-auditor`（含诊断/测试/deploy 等子技能）、
`design`、`research-absorption`、`external-absorption`、`crates`、`self-iteration-agent`、
`nt_multimodal`、`config`、`deploy`、`nt-locate`、`docs`、`pixel-dragons`、`root`、
`dev-tools`、`e2e`、`self-health`、`assets`、`productivity`。
- 现有清单：`skills/index.json`（version/categories/skill_index/triggers/dependencies/`_pruned`）。
- 主代码消费者：`neotrix-core/src/skill_loader.rs` + `skill_registry.rs`。
- 门：`scripts/check-skill-gate.sh`、`skills/SKILL-SPEC.md`（规格）。

### 5.2 `scripts/`（磁盘 290 / 跟踪 247）
| 子区 | 内容 | 规模 |
|---|---|---|
| 顶层 `check-*.sh` | CI/提交门（layer-deps、naming、truth-surface、feature-gates 等） | ~50 |
| 顶层 `*-baseline.txt/.tsv` | 各门的棘轮基线 | ~20 |
| `scripts/ops/` | `nt_*` 工具集（lock_audit/locate/topology/find/absorb*/worktree_gate…）+ `neobot-check-*` + mining/absorb | 110 py / 20 sh / 29 mjs |
| `scripts/probes/` | **非空门证明探针**（注入违规→跑门→断言变红→清理）+ `_lib.sh` 契约库 | 17 check 探针 + 3 nt 探针 + _lib.sh |

> ⚠️ **2026-10-13 实测纠正**：probes/ **不是**顶层 check 的重复——同名文件内容完全不同
> （探针 vs 门本体）。probes/ 被 Makefile 与 CI 直接调用（`nt_capability_liveness.sh`、
> `nt_adr_landing.sh`），是「新门必须先证明自己会失败」的基础设施。**不可去重**。

---

## 6. 整合方案（Skill + 脚本 → 插件）

> ⚠️ 这是**高风险结构改动**：`skills/`、`scripts/` 被 AGENTS.md、Makefile、CI、
> 脚本互调、`skill_loader.rs` **大量按名引用**。裸移动 = 立刻全网断链。因此方案分三阶，
> 每阶可独立验收、可回滚。

### 阶 0（安全，先做）：统一「清单」而不搬「文件」
- 生成 **`config/plugin-manifest.yaml`**（新增机器可查根清单），聚合：
  - Family A：4 个 `.opencode/agent/*.md`（type: opencode-agent）。
  - Family B：`spine` + `config/capability_systems.toml` 声明的体系（type: capability-plugin）。
  - Skills：直接引用/汇总 `skills/index.json`（type: skill）。
  - 脚本门/工具：从 `scripts/` 抽取（type: gate/tool），附路径 + 触发条件 + 复用 §5 基线名。
- 好处：**零文件移动**即得统一插件清单；`skill_loader.rs` 与所有门保持不动。

### 阶 1（❌ 已取消）：`scripts/probes/` 去重——**前提不成立**
- 初判「probes/ 与顶层 check-*.sh 同名重复」→ **逐个 `diff` 证伪**：17 个探针内容完全不同
  （探针 vs 门本体），且被 Makefile/CI 直接调用。去重会破坏门的可失败性证明链。
- 教训：**裸看同名就下结论 = AGENTS.md 警告的「grep 命中不构成证据」**。

### 阶 2（❌ 不建议执行）：物理归位 skills+scripts
- **实测引用规模（2026-10-13，`git grep -l` 无截断）**：`skills/` **150 文件** +
  `scripts/` **487 文件** = **637 个引用点**。
- 需重写 `skill_loader.rs` 发现路径 + 批量改 637 文件引用 + 全量门绿两遍。
- **收益（路径更短）不值得 637 文件改动的风险**；且阶 0 manifest 已提供逻辑聚合。
- ➡️ **后续见 `PLUGIN-ARCH-2026-10-13.md`**：整体插件架构设计（facade 归位、PluginRecord 四要素、
  装载点反向链，沿用 `DIR-REMEDY` §四「不搬文件」先例）。

---

## 7. 交付物（本窗产出）

| 交付物 | 状态 | 位置 |
|---|---|---|
| 目录分类总表 + 归档清单 | ✅ 本文 §§1/4/5 | 本文 |
| 意识体核心清单 | ✅ §2 | 本文 |
| 插件清单（五族）+ 统一清单 | ✅ §3 + `config/plugin-manifest.toml` | 已建（阶 0） |
| 整合方案（三阶） | ✅ §6 | 本文 |
| A 档清理 | ✅ 已执行 | §4 |
| AGENTS.md 过时项更正 | ✅ 已执行 | §9 |

---

## 8. 执行状态（2026-10-13）

用户确认「开始」后已执行 **1 + 2 + 5**：

| # | 项 | 状态 |
|---|---|---|
| 1 | A 档清理（`main.go`/根 `package.json` → `_archive/2026-10-13/foreign/`；删 56 `.pyc` + 18 `.DS_Store`；删空 `apps/`） | ✅ 已执行 |
| 2 | 阶 0：建统一 `config/plugin-manifest.toml`（五族薄索引，零断链） | ✅ 已执行 |
| 5 | 更正 AGENTS.md 两处「129 文件」→「曾 129，现 1 个 re-export 门面」 | ✅ 已执行 |
| 3 | 阶 1：`scripts/probes/` 去重 | ❌ 已评估取消（`diff` 证伪：probes/ 是门探针基础设施，非重复；被 Makefile/CI 直接调用） |
| 4 | 阶 2(b)：物理归位 skills+scripts | ❌ 已评估不建议（实测 637 引用点，风险远大于收益；阶 0 manifest 已覆盖需求） |

---

## 9. 梳理中发现的过时文档（需更正，防误导下一个人）

| 文档论断 | 实测（2026-10-13） | 建议 |
|---|---|---|
| AGENTS.md：「`neotrix-core/src/neotrix/` 129 文件、第二棵树」 | `find …/neotrix -type f` = **1**（仅 `mod.rs`） | 改判为「已清空」；保留「勿当死代码删 nt_jev/nt_crystal_core」的提醒仍有效 |
