# 整体插件架构设计（PLUGIN-ARCH-2026-10-13）

> 设计文档，非实施。基线：目录梳理（`LAYOUT-CONSOLIDATION-2026-10-13.md`）+
> 五族清单（`config/plugin-manifest.toml`）。
> 遵循本仓已验证的两条先例：
> - **`DIR-REMEDY-2026-09-28.md` §四 P0**：「先做 P0 —— **不搬任何文件**，让门看得见」。
> - **`scripts/ops/check_tool_entrypoints.py`**：「反向调用链 + 装载点」判据，解决「接了 ≠ 接入全」。
>
> **⛔ 本设计不提出任何目录搬移。** 理由见 §6 规模实测。

---

## 一、设计目标与非目标

### 目标
1. **统一插件心智模型**：五族插件（已在 `config/plugin-manifest.toml` 盘清）归到一个
   「插件 = 清单声明的能力 + 装载点」模型下。
2. **skill + 脚本插件化**（用户诉求）：让 skills / scripts 成为「可发现、可声明、可审计」
   的一等插件，而非散落目录。
3. **零断链**：不产生第 8 类断链（本仓当前已有 5 个活路径族，盲动必断）。

### 非目标（显式排除）
- ❌ 不搬 `skills/`、`scripts/` 目录（637 引用点，见 §6）。
- ❌ 不新建第二份插件清单（已有 `capability_systems.toml` + `plugin-manifest.toml`）。
- ❌ 不改任何 `.rs` 生产代码的行为。

---

## 二、分层：内核 / 插件 / 制品

用三个正交轴消除「插件到底是什么」的歧义：

| 层 | 定义 | 本仓实例 |
|---|---|---|
| **内核 kernel** | 消费方自己那层的 facade + 装载点 | L0–L6 分层；`skill_loader.rs`/`skill_registry.rs`；`nt_plugins::init_and_audit` |
| **插件 plugin** | 被内核**声明装载**的扩展单元（有清单 + 有装载点） | 晶体插件（31+6）、capability 插件（spine）、外部 CLI descriptor、opencode agent、skill |
| **制品 artifact** | 已装配完成、只消费不装配 | 训练权重、生成 fixture、构建产物 |

> ⛔ 判别口诀：**「有清单 + 被装载」⇒ 插件；「只被消费」⇒ 制品。**
> 这解决了本仓现存的「`nt_jev`/`nt_crystal_core` 导出≠调用」类误判（AGENTS.md 记「错过 3 次」）。

---

## 三、插件族模型（统一声明式）

五族 → 统一的 `PluginRecord`，每个插件必须满足**四要素**：

```
PluginRecord = { id, kind, source_of_truth, loader, gate }
```

| 族 | id 例 | source_of_truth | loader（装载点） | gate |
|---|---|---|---|---|
| 晶体内核插件 | `crystal::nt_ctm` | `nt_crystal_core/plugins/*.rs`（mod.rs 声明） | `pub use plugins::<mod>` 编译期装载 | `check-crystal-plugins.sh`（G1–G3） |
| 能力插件 | `capability::<spine-cap>` | `capability_systems.toml` + `spine.rs` | `nt-capability-tree` spine 发现 + crystal 宿主 | `capability_inventory_gate.py` |
| 外部 CLI 插件 | `cli::<name>` | `~/.config/neotrix/plugins/*.json` | `external_cli_plugins.rs` `read_dir` 装载 | `check-cli-plugin-descriptors.sh` |
| opencode agent | `agent::<nt-core>` | `.opencode/agent/*.md` | opencode SDK 目录扫描 | `check-agent-config.sh` |
| skill | `skill::<external-absorption>` | `skills/index.json` | `skill_loader.rs` 目录扫描 | `check-skill-gate.sh` + `check-capability-manifests.sh` |

### 3.1 统一清单的职责边界（指针守恒）

`config/plugin-manifest.toml` 是**唯一聚合索引**，它**引用**各族的 `source_of_truth`，
**不复制**其正文。五族各自的真源保持唯一——manifest 消失，各族仍自洽（门仍能跑）。

---

## 四、skill + 脚本插件化（用户诉求）

### 4.1 问题：637 引用点

`skills/` 150 + `scripts/` 487 = **637** 个文件引用这两个路径。盲搬必断。

### 4.2 解法：**facade 归位，不搬文件**

沿用本仓已验证模式——「改跨层引用的唯一合法通道是消费方自己那层的 facade」：

- **脚本**：`scripts/` 内每个工具文件加一个极薄的 `manifest` 行（或复用已有 `gate-registry.tsv`），
  声明 `id/kind/source_of_truth/loader/gate` 四要素。**路径零变化** ⇒ 637 引用点全部不破。
- **skill**：`skills/index.json` 已是清单，扩展为 `PluginRecord` 格式（含 `loader` 字段指向
  `skill_loader.rs` 装载函数名），仍是**同一文件**、同一路径。

### 4.3 新增可执行面（可选，锦上添花）

`nt plugins list|audit|why-not-loaded` CLI——复用 `check_tool_entrypoints.py` 的反向调用链判据，
让「装了哪些插件 / 为什么没被装载」**在运行时可查**，而非只靠静态门。

---

## 五、装载点统一（对齐 check_tool_entrypoints 范式）

每个插件族必须声明其**装载点**（loader）。门 `check_tool_entrypoints.py` 已给出范式：
**「每个能到达执行点的函数，其反向调用链上必须存在装载点」**。

推广到插件：**每个 `PluginRecord.loader` 必须在至少一条被门验证的装配链上被调用**，
否则报「声明了 loader 但无消费路径」——正是本仓最怕的「建成未用却看着健康」。

---

## 六、⛔ 规模实测（为何不搬目录）

| 目标 | 引用文件数 |
|---|---|
| `skills/` | **150** |
| `scripts/` | **487** |
| 合计 | **637** |

搬目录需：重写 `skill_loader.rs` 发现路径 + 批量改 637 文件 + 全量门绿两遍。
**收益（路径更短）≪ 风险（断链面 + 他窗 WIP 交叉）**。沿用 `DIR-REMEDY` §四 P0：
**不搬文件、显式化归属**。本设计即为该思路在插件域的延伸。

---

## 七、实施路线（按风险递增，每阶可独立验收）

> ➡️ 物理搬迁的详细安全路径见 `PLUGIN-MIGRATION-2026-10-13.md`
> （三段式：A收敛字面量 → B门锁定C6 → C搬迁；H1–H3 硬路径已定点）。

| 阶 | 动作 | 风险 | 验收 |
|---|---|---|---|
| **P0** ✅ | 五族统一为 `PluginRecord` 声明 | **零** | 交付：`scripts/plugin-registry.tsv`（19 条）+ `skills/index.json` 扩 `loader`（50 条）+ `_plugin_record` 元块；既有两门零回归 |
| **P1** ✅ | 新增 `check_plugin_manifest.py` | 低 | 交付：`scripts/ops/check_plugin_manifest.py`；`--selftest` 三类违规全判红；真树 `--strict` PASS 0/19；变异 M1/M2 双双红→绿往返 |
| **P2**（未做） | `nt plugins list/audit` CLI | 中 | 端到端冒烟 |

**⛔ 每阶交付前必跑既有门五族全绿 + `nt_lock_audit.py`（若改 .rs）。**

### 7.1 P0/P1 落地实况（2026-10-13）

- **P0 载体**：`scripts/plugin-registry.tsv` 19 条（门 5 / 顶层工具 6 / ops 工具集 3 / 索引工具 5）。
  ⛔ **不逐个登记 159 个 ops 工具**——用 `toolset` + glob 概括，否则 199 行表必然漂移烂尾
  （指针守恒：逐工具审计用 `nt_find.py` 现查，不在表里存快照）。
- **P0 skill 侧**：`skills/index.json` 的 50 条 `skill_index` 各加 `loader` +
  `_plugin_record` 元块（`kind/source_of_truth/loader/loader_entry/gate`）。
  ⚠️ 存量事实：`skill_index` **50 条** vs 磁盘 **62 个 SKILL.md**，差额属
  `check-skill-gate.sh` 已知存量（advisory），**非本门职责**，见 §7.2。
- **P1 门判据**（四条，均零假阳性）：C1 载体存在 / C2 `loader` 非空 /
  C3 `source_of_truth` 可解析（glob 须命中≥1）/ C4 skill loader 锚点在 `skill_loader.rs` 真实存在。
- **P1 边界（如实声明）**：⛔ **不查「loader 是否真被调用」**——那是
  `check_tool_entrypoints.py` 反向调用链的职责，且需判 `#[cfg(test)]`（文本正则必假阳性）。
  本门只保证「声明的锚点在代码里找得到」，**不保证被消费**。故本门**不可能**代替 P2 的运行时审计。
- **验证纪律落地**：`--selftest` 合成夹具（tempdir，不污染工作树）三类违规全判红；
  变异 M1（抽 loader）/ M2（改锚点）双双红→绿往返 ⇒ 门可失败，非恒绿。

### 7.2 ⛔ 本轮明确**不做**的（防越界）

- ❌ 不修 `check-skill-gate.sh` 的 25 缺 frontmatter / 52 缺 license 存量——属规范补齐议题，
  与插件架构正交，批量改会 churn。
- ❌ 不补 12 条「磁盘有、index 无」的 skill 条目——须先裁决它们是否该接入（`--adopt` 流程）。
- ❌ 不动 `gate-registry.tsv`（5 列闭集 + `check-gate-satisfiable.sh` 按下标消费）。
- ❌ 不改任何 `.rs` ⇒ 未跑 `nt_lock_audit.py`。

---

## 八、与现有决策的关系

- **不重造**：五族真源（`capability_systems.toml` / `skills/index.json` / 各 .rs）保持唯一。
- **沿用先例**：`DIR-REMEDY` P0「不搬文件让门看得见」+ `check_tool_entrypoints` 反向链范式。
- **指针守恒**：`plugin-manifest.toml` 只存判据+路径，不存快照。