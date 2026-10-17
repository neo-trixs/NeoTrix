# 插件架构总纲（PLUGIN-ARCHITECTURE-2026-10-13）

> **融合前身**（同日 2026-10-13，`git log` 可查原文，R-45 考古完整）：
> `LAYOUT-CONSOLIDATION`（目录梳理）+ `PLUGIN-ARCH`（架构设计）+
> `PLUGIN-MIGRATION`（迁移路径）+ `STANDARDIZATION-AUDIT`（标准化审计）。
> 活跟踪器独立成篇：`PLUGIN-ARCH-TODO-2026-10-13.md`。
> 机器清单：`config/plugin-manifest.toml`（五族薄索引）+
> `plugins/scripts/plugin-registry.tsv`（scripts 族 21 条）+ `skills/index.json`
> （skill_index 61 条 + `_plugin_record`）。
>
> 遵循先例：`DIR-REMEDY §四 P0`（不搬文件、显式化归属）+
> `check_tool_entrypoints.py` 反向链范式。
> **⛔ 本纲不提出任何目录搬移。** 物理搬迁的安全路径见 §3（三段式）。

---

## §1 架构总览：内核 / 插件 / 制品 + 五族

### 1.1 三层正交（消除"插件到底是什么"的歧义）

| 层 | 定义 | 本仓实例 |
|---|---|---|
| **内核 kernel** | 消费方自己那层的 facade + 装载点 | L0–L6 分层；`skill_loader.rs`/`skill_registry.rs`；`nt_plugins::init_and_audit` |
| **插件 plugin** | 被内核**声明装载**的扩展单元（有清单 + 有装载点） | 晶体插件（31+6）、capability 插件（spine）、外部 CLI descriptor、opencode agent、skill |
| **制品 artifact** | 已装配完成、只消费不装配 | 训练权重、生成 fixture、构建产物 |

> ⛔ 判别口诀：**「有清单 + 被装载」⇒ 插件；「只被消费」⇒ 制品。**
> 解决「`nt_jev`/`nt_crystal_core` 导出≠调用」类误判（AGENTS.md 记错过 3 次）。

### 1.2 五族统一 `PluginRecord = { id, kind, source_of_truth, loader, gate }`

| 族 | id 例 | source_of_truth | loader（装载点） | gate |
|---|---|---|---|---|
| 晶体内核插件 | `crystal::nt_ctm` | `nt_crystal_core/plugins/*.rs`（31+6，mod.rs 声明） | `pub use plugins::<mod>` 编译期装载 | `check-crystal-plugins.sh`（G1 内核禁引 / G2 须声明 / G3 兼容层） |
| 能力插件 | `capability::<spine-cap>` | `capability_systems.toml`（13 套体系，处置闭集）+ `spine.rs` | spine 发现 + crystal 宿主（`plugin::<name>` 契约） | `capability_inventory_gate.py`（存在性/漂移/证据，不查消费者数） |
| 外部 CLI 插件 | `cli::<name>` | `$NEOTRIX_PLUGINS_DIR` 或 `~/.config/neotrix/plugins/*.json` | `external_cli_plugins.rs` `read_dir` 装载 | `check-cli-plugin-descriptors.sh`（判据从 Rust struct 正则抽） |
| opencode agent | `agent::<nt-core>` | `.opencode/agent/`（4 个：nt-core/debug/build/review，SDK `@opencode-ai/plugin@1.18.31`） | opencode SDK 目录扫描 | `check-agent-config.sh` |
| skill | `skill::<external-absorption>` | `skills/index.json`（62 SKILL.md，18 域） | `skill_loader.rs`（`load_skill`/`list_skills`/`search_skills`） | `check-skill-gate.sh` + `check-capability-manifests.sh`（M1–M5） |

- fail-closed（能力族）：多 op 缺 op⇒Err 不回落；二进制缺失⇒health Unhealthy⇒executability 降级。
- 规格：`ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md`（spine 唯一真源 / Hub 无状态 / adapter 在 neobot）。
- 清单边界（指针守恒）：`plugin-manifest.toml` 只引用各族真源、不复制正文；manifest 消失各族仍自洽。

### 1.3 装载点统一（对齐 check_tool_entrypoints 范式）

**每个 `PluginRecord.loader` 必须在至少一条被门验证的装配链上被调用**，
否则报"声明了 loader 但无消费路径"——即"建成未用却看着健康"。
门 `check_plugin_manifest.py` 判据 C1–C6（载体存在 / loader 非空 /
source 可解析 / skill 锚点存在 / count 漂移 / 字面量锁定），
`--selftest` 五类全判红（含夹具E `probe_victim.rs`），真树变异 M1–M4 红绿往返，
`--strict` PASS；`nt_plugins.py` 提供
`list`/`audit`/`why-not-loaded` 运行时可查面（`audit` 复用门 `check()`，不复制判据）。

---

## §2 目录梳理（实测：磁盘数 / git 跟踪数）

判定口径：R-SCAN / R-GRAN，结论以 git 跟踪状态 + 读现场为准。

| 目录 | 磁盘 | 跟踪 | 归属 |
|---|---|---|---|
| `neotrix-core/` | 2576 | = | **主代码**：L0–L6 + entry/pipeline/server |
| `crates/` | 307 | = | **主代码**：12 crate（意识核心 4 + 基底 2 + 插件 spine/GUI + 工具 3 + 审计 1） |
| `Cargo.toml`/`Cargo.lock`/`Makefile`/`clippy.toml`/`deny.toml` | - | = | **主代码**：工作区与构建配置 |
| `config/` | 6 | 6 | **主代码**：`capability_systems.toml` + gitleaks/cliff/license + `plugin-manifest.toml` |
| `.opencode/` | 3653 | 4 | **插件**：`agent/`(4) + SDK（未跟踪，重建可得） |
| `skills/` | 373 | 210 | **Skill**：62 SKILL.md，18 域（architecture-auditor/design/absorption/crates/self-iteration/nt_multimodal/config/deploy/nt-locate/docs/pixel-dragons/root/dev-tools/e2e/self-health/assets/productivity） |
| `plugins/scripts/` | 290 | 247 | **脚本**：40 门 + baseline + `ops/`(159 工具) + `probes/`（非空门证明探针，**不可去重**，见 §5） |
| `docs/` | 376 | 375 | 文档：正典、标准、吸收记录、索引（architecture/ 248 文件，索引覆盖率 7%，见 §4） |
| `docs/sessions/` | 141 | 130 | 记忆：handoff-* + 模板 + OPEN-DEFECTS（项目资产，勿归档） |
| `docs/notes/`/`datasets/`/`models/`权重/`.neotrix/`状态/`.project-map/`/`.cache/`/`target/` | — | 0/忽略 | 生成物或运行时状态：不入库、重建可得，不管 |
| ~~`main.go` / 根 `package.json` / `.pyc/.DS_Store` / `apps/`~~ | — | 0 | 🔴 已归档/删除（2026-10-13）：5 行 `hi` 占位 + Grok Bot 异源 + 56 pyc/18 DS_Store + 空目录 |

### 2.1 意识体核心 = 内核 + 认知 4 crate + 基底 2 crate

- 内核入口：`entry/consciousness.rs`（359 行）→ `l5_cognition/consciousness_core/`
 （`run/tick/status/branch_health` 单例，写回 KB）+ `nt_crystal_core`（插件宿主面）。
- 认知族：`neotrix-{consciousness,reasoning,gateway,multi-agent}`；
  基底：`neotrix-{types,sysctl}`；插件 spine：`nt-core-capability-tree`。
- ⚠️ `src/neotrix/`（AGENTS.md 曾记 129 文件第二棵树）现仅 `mod.rs` 40 行
  re-export 门面——AGENTS.md 已更正，勿当死代码删（`nt_jev`/`nt_crystal_core` 活路径）。

---

## §3 迁移路径：去 637 断链三段式（A收敛 → B锁定 → C搬迁）

### 3.1 637 构成（实测分类）

| 类 | 规模 | 对策 |
|---|---|---|
| 已收敛 | 2 处（`nt_skills.rs:23`、`nt_mind_skill_engine.rs:448`） | 复用 |
| 未收敛硬路径 | H1–H3（Rust）+ H4–H6（shell，170 文件不列全表） | A段收敛 |
| 文档注释 | ~600 | C段最后批量改（不坏编译） |
| 编译期硬编码 | **0**（`include_str!/env!` 零命中） | 无需动作 |

硬路径定点：H1 `skill_loader.rs:349` / H2 `:531` fallback / H3 `:784-785`
（✅ 已收敛到 `WORKSPACE_SKILLS_DIR:19`，未复用 neobot 侧——core 不能反向依赖）；
H4 `check-layer-deps.sh:37` / H5 Makefile+CI / H6 脚本互调（待 A2 `$NT_SCRIPTS_DIR` 分批）。

### 3.2 状态

- [x] **A1** Rust 收敛 ✅（同一文件原子改，`cargo check --lib` exit 0，零新增 warning）
- [x] **A3（Rust 侧）+ B1/B2/B3** ✅（C6 上线，真树 PASS 0/21，变异 M4 红绿往返零残留）
- [ ] **A2** shell 侧分批（顶层门 → ops → probes，每批独立提交+验证）
- [ ] **C段**（前置：A2 完成 + 他窗落定 + 干净检出；任一步红整段回滚）

关键差异：A段改"字面量→变量"（语义不变），C段只改变量默认值（单点）。
直接搬 = 637 个语义变更堆一次提交（L8「迁移 ≠ 改路径」警告形态）。

---

## §4 标准化审计（只用本仓门作判据）

| 域 | 评级 | 判据与实测 |
|---|---|---|
| L0–L6 层依赖 | ✅ | `--strict` PASS，violation 0 |
| 命名 | ✅ | 12 crate 全合规；棘轮 1612→1539 |
| 孤儿目录 | ✅ | 0 新增（2 已知已基线） |
| skills/plugins/scripts/门 | ✅ | frontmatter **0/53 缺失**（25→0，T4-1）；C1–C6 全绿；双表+探针+元门齐全 |
| docs/ 顶层 | ✅ | DOCUMENTATION-MAP v1.0.0 |
| architecture/ 体量 | ⚠️ | 248 文件，索引覆盖率 **18/245（7%）** ⇒ 不建登记门（首日即恒红）；A 重建 / B 降级导航，待拍板 |
| truth-surface | ✅ | 1 NEW 系门假阳性（`nt_elf_layout.rs:2268` `#[path]` 显式包含、可编译；门只认同目录 mod.rs），已基线+注因，不修门（改判据需变异链） |
| layer-map 两树 | ⚠️ | `nt_memory`/`nt_mind` 真典候选，需专项终裁 |
| entry/bin/pipeline/server | ✅ | **豁免设计**：组装层→L层 28/29/6/1 引用，L→门外 **0 引用**；已补 4 条 `role="assembler"` 显式声明（门跳过非 primary，零 enforcement 变更） |

---

## §5 决策台账（已裁决，不重议）

| # | 裁决 | 证据 |
|---|---|---|
| D1 | `probes/` **不是**顶层 check 重复，不可去重 | 逐个 `diff` 证伪；被 Makefile/CI 直接调用；裸看同名下结论 = grep 证据观错误 |
| D2 | 阶2 物理归位不做（637 引用点） | 150+487 无截断枚举；改走 §3 三段式 |
| D3 | 不逐个登记 159 个 ops 工具 | `toolset`+glob 概括，否则 199 行表必漂；逐工具用 `nt_find` 现查 |
| D4 | 不动 `gate-registry.tsv` 5 列闭集 | `check-gate-satisfiable.sh` 按下标消费 |
| D5 | license 52 条维持 advisory，不加字段 | 门已自标"仅 advisory"；规范零提及；全库零使用；用途是外部吸收领养检查 |
| D6 | T5 不登记 gate-registry（后修正：加 `.sh` 包装后登记） | 元门只发现 `check-*.sh`；三壳先例 |
| D7 | C5 抓到的 gate_count 50→40→41 如实改数据 | 两次都是我的估算/副作用，非调门迎合；附取证命令 |
| D8 | AGENTS.md「129 文件」更正为 re-export 门面 | `find` 实测 1 文件；保留勿删纪律 |
| D9 | 78 份文档不熔炼成一份（2026-09-29 既定，本纲沿用） | 演进链非重复 / 出处独立 / R-45 考古价值；本纲只熔**自产 4 文档** |

---

## §6 未动项（诚实清单，后续批次）

- A2 shell 侧收敛、C段搬迁（前置未齐）。
- 两大树终裁（`nt_memory` 237 / `nt_mind` 425，需逐模块消费者审计）。
- 文档索引 A/B 拍板 + 248 瘦身。
- `nt plugins` CLI 已交付（`nt_plugins.py`，Python 路线零 `.rs` 碰撞）。
- T2-2 剩余：`.` 顶层导航裁决不接入（关闭）；3 条待 `--adopt` 已接入 2（`nt-lang`/`pixel-dragons`）。

---

## §7 全仓目录→主架构关系映射（2026-10-13 熔炼索引）

> 熔炼方式按 2026-09-29 既定 doctrine：**入库 + 索引，不合并成一份**。
> 本节是全仓 30 顶层条目的架构归属总表（实测消费链，非印象）。

### 7.1 代码架构：hub-and-spoke + L0–L6

- workspace 13 成员：`neotrix-core` + 12 crates（`Cargo.toml` members 实测）。
- 依赖方向：**core 消费全部 crates**（`neotrix-core/Cargo.toml` 11 条 path/workspace 依赖实测），
  crates 之间按 ADR 方向（`capability-tree ← neobot ← core`，反向禁止）。
- L0–L6 住 `neotrix-core/src/`，层门零 violation；组装层（entry/bin/pipeline/server）
  显式声明 `role="assembler"`，L→组装 0 引用。

### 7.2 支撑目录映射（目录 → 架构角色 → 消费者）

| 目录 | 架构角色 | 消费者（实测） | 熔炼状态 |
|---|---|---|---|
| `neotrix-core/` | **内核**（L0–L6+组装） | cargo 构建；bin/entry 组装 L 层 | ✅ 主架构本体 |
| `crates/`（12） | **内核构件**（意识4+基底2+插件spine/GUI+工具3+审计1） | neotrix-core 全消费 | ✅ 主架构本体 |
| `skills/` | **插件族E**（62 SKILL） | `skill_loader.rs` 读 `index.json` | ✅ 清单+门+C6 |
| `plugins/scripts/` | **门+工具**（40 门/159 工具/探针） | CI 52 处引用 / Makefile 53 处引用 | ✅ 双表+门+元门 |
| `config/` | **内核配置**（裁决台账+清单） | `capability_inventory_gate.py` 读 toml；门读 manifest | ✅ 主架构配置 |
| `.opencode/` | **插件族D宿主**（4 agent + SDK） | opencode CLI | ✅ 清单已登记 |
| `Cargo.toml/lock`/`Makefile`/`clippy/deny` | **构建配置** | cargo/CI | ✅ 主架构配置 |
| `docs/` | **记忆**（正典+标准+吸收记录） | 人/agent 查阅；门读 ADR 作判据源 | ✅ 索引（MAP v1.0） |
| `docs/sessions/` | **记忆**（141 交接） | 跨窗交接；AGENTS 引为证据源 | ✅ 不动（历史） |
| `evals/` | **验证**（评测 harness） | CI/人工跑分 | ✅ 独立 |
| `.github/`/`.githooks/`/`.cargo/` | **CI/配置** | GitHub Actions / git / cargo | ✅ 基础设施 |
| `results.tsv`/`TODO.md/yml`/`REVIEW.md`等 | **项目记录** | 人/agent；hook 读 TODO.yml | ✅ 不动 |
| `.neotrix/` | **运行时+台账**（layer-map 等入库部分） | 层门读 layer-map；KB 状态忽略 | ✅ 部分入库 |
| `docs/notes/`/`datasets/`/`models/`权重/`.project-map/`/`.cache/`/`target/`/`.worktrees/` | **忽略**（生成物/状态/scratch） | 无（重建可得） | ✅ 不管（gitignored） |
| `_archive/` | **归档区**（foreign/） | 无（备查） | ✅ 本批建立 |
| `spike-ui/`+`src-tauri/` | 他窗 R4-0 spike 进行中 | desktop 窗 | ⏳ 等 verdict（不动） |
| 未跟踪 6 项（LESSONS/ROADMAP/2 handoff/nt_iconset.py/neobot-dragon） | 他窗资产 | 各归属窗 | ⏳ 等提交（不动） |

### 7.3 熔炼状态总账

- ✅ **已熔**：目录梳理→总纲；五族→manifest/registry/index；门→C1–C6+元门；硬路径→常量收敛。
- ⏳ **待他窗**：8 项未跟踪（上表两行）；neobot `.rs` 堆；R4-0 verdict。
- ⛔ **不熔**：他人 248 文档/141 sessions（演进链+出处，doctrine 禁止）；notes scratch；门外已决项。

---

## 附：正典指针（本纲不复制正文）

- 规则：`docs/standards/NEOTRIX-STD-1.0.md`（v1.0.8）· `AGENTS.md §4.2` ·
  `DOCUMENTATION-MAP v1.0.0` · `DIR-REMEDY §四 P0`。
- 活跟踪器：`PLUGIN-ARCH-TODO-2026-10-13.md` · 清单：`plugin-manifest.toml` /
  `plugin-registry.tsv`(21) / `skills/index.json`(61)。
- 门：`check_plugin_manifest.py`（C1–C6）· 元门 · `check_tool_entrypoints.py` 反向链。
