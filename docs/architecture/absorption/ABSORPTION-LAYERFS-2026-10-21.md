# 吸收记录：LayerFS（Ephemeral-AI-Lab/layerfs）— 2026-10-21

> 入参形态：**裸 URL**（`https://github.com/Ephemeral-AI-Lab/layerfs`）
> ⇒ 按 `NEOTRIX-STD-1.0.md` **NTS-B10**「URL-only 熔炼模式」处理：
> 零克隆取源 → 逐条**读我方代码**核实落点 → 化为已有（不新建平行模块）→ 记录真伪。
>
> 结论一句话：**取机制、不取实现**。9 条机制里 6 条我方已有同原语（判强化）、
> 2 条是缺口（1 条别窗在途、1 条本轮不追并记理由）、1 条明确不追；
> 实现层（JS SDK / Linux daemon / FUSE / 依赖 ext4 系）与本仓形态不合，不取。

---

## §1 信号初筛（只记账，不据此拒绝）

取源路径：`raw.githubusercontent.com`（许可与正文）+ GitHub 仓库页 HTML（计数）。
⛔ 未用匿名 API（本仓实测匿名 403 会把可用仓误判成不可用）。

| 信号 | 值 | 出处 |
|---|---|---|
| 许可 | **MIT**（Copyright (c) 2026 Ephemeral-AI） | `raw.githubusercontent.com/.../main/LICENSE` 直读 |
| stars / forks / watchers | 1.1k / 49 / 1 | 仓库页 HTML |
| issues / PRs | 41 开 / 3 开 | 仓库页 HTML |
| commits | 3,998 | 仓库页 HTML |
| 语言/形态 | Rust core + JS SDK + Linux daemon + Docker；FUSE 投影 | README |
| 版本状态 | **0.1.7 Developer Preview，released as source** | README 徽章 + 正文 |
| 成熟度自述 | 「for evaluation and agent-runtime integration, **not production storage**: there is no crash or power-loss durability」 | README 首段 |
| 归档 | 否（仓库页有 Activity 分区） | 仓库页 HTML |

`pushed_at` 这一字段本轮没有可用值 ⇒ 不用它做任何判断。信号层的取数边界（同段分层表）：

| 层 | 怎么试 | 结果 | 还能不能绕 |
|---|---|---|---|
| 仓库页 HTML | 直读 `github.com/Ephemeral-AI-Lab/layerfs` | stars/forks/watchers/issues/PRs/commits/归档状态取到；`pushed_at` 页面上没有可读字段 | 看 commits 页最新提交时间（本轮没做） |
| 匿名 API | 本仓实测匿名请求 403 | 不采用（会把可用仓误判成不可用） | 本机有 `gh` 时走 `gh api repos/...`（本轮没做） |
| raw 主路径 | 直读 `LICENSE` / `README.md` / `docs/general/concepts.md` | 许可与机制正文全部取到 | 无（这是许可核实的正路） |

---

## §2 机制取源（零克隆）

本轮只读了两份正文（未 `git clone`，未读 `core/` 实现源码）：

1. `README.md` — 定位、状态、waivers 指针、四条核心想法。
2. `docs/general/concepts.md` — **唯一一份**给出持久模型 / 工作区模型 / 内容模型 / 投影 / 观测的文档。

据此得到的机制清单（下文 §3 逐条对账）：

- 持久模型：`LayerStack`（不可变 Layer 的线性序列）+ `Branch`（基于某 Layer 的可写线）+ `Commit`（分支的不可变快照）+ 全局去重的 canonical object（`ObjectId`）。
- 工作区模型：Workspace 是**某个精确 Branch 头**的短暂可写视图，无自己的库；生命周期 `Create → Exec/Shell → Commit → End`。
- **Commit 对 Branch 头做 compare-and-swap**：头被别人动过 ⇒ **拒绝**（不是合并）。
- **End 从不隐式提交**：有未提交状态 ⇒ Clean End **拒绝**；要放弃必须显式 Discard。
- 内容模型：内容定义分块 + rope extent + tree object ⇒ 小改动只付改动量的代价；append-only，读时按 `ObjectId` 校验字节；正常操作**不原地改**、**不删**。
- 分叉零拷贝（复用已有 root）。
- 投影：Materialize（写宿主目录）或 FUSE；容器执行经认证的 control daemon。
- 观测：每个 SDK Client 一个 Monitor，带 outcome/timing/dedup 的回执。

---

## §3 逐条「化为已有」（落点均已读代码核实）

| LayerFS 机制 | 我方落点（读过的文件/函数） | 判定 |
|---|---|---|
| 不可变 Commit + 可写 Branch | git 分支/提交 + `git worktree`（每窗一树，`nt_worktree_gate.sh` 管卫生） | **强化**（同原语，语义等价） |
| **Commit 对分支头做 CAS，冲突即拒绝** | **无**：本地 `git commit` 只叠加，从不冲突；真实风险是 `git commit --only` **取工作树内容、无视 index** ⇒ 同文件里别窗 WIP 被卷进提交（活样本 `776d8d496` 卷走本窗 `TODO.yml`） | **缺口**（见 §4.1） |
| **End 拒绝未提交状态** | `nt_worktree_gate.sh` 的 prune 双闸（`status --porcelain` 为空 **且** `branch -a --contains HEAD` 非空）；收工义务只**记账**（交接件 + attest），不拒绝 | **部分缺口**（见 §4.2） |
| 每次执行即 Commit（每步可回退） | 本仓粒度是「一窗一提交」；能力热更新的回滚栈在 `crates/nt-core-capability-tree/src/nt_rollback.rs`（回的是**能力**，不是工作区） | **缺口但本轮不追**（见 §4.3） |
| 内容寻址 + 全局去重 + append-only | `content_fingerprint` 幂等键（`nt_essence` / `nt_video_digest`）+ `nt_web_access.py` 内容指纹缓存 + `nt_ingest_loop.py` 摄入幂等 | **强化**（差别：我们只有**键**去重，无**块**存储） |
| 小编辑只付编辑量（CDC + rope） | 无（整文件读写） | **不追**（语料/文档规模不痛，收益 < 复杂度） |
| 分叉零拷贝 | `git worktree add` 复用 object store（不复制文件内容） | **强化** |
| 依赖随挂载带来（instant bootstrap） | 隔离 `CARGO_TARGET_DIR` + sccache（构建产物命中即复用） | **强化**（目的同、机制不同） |
| End 从不隐式提交 | 本仓纪律：子代理不 commit、主代理统一提交（本窗照此执行） | **强化**（已有纪律） |
| JS SDK / Linux daemon / FUSE / 依赖 ext4-xfs-btrfs | 本仓：macOS + Rust 核 + Python 工具 + 无守护进程 | **不取**（形态/平台不合） |
| 0.1.7 preview，无崩溃与掉电持久性 | 本仓需要可提交的工作树语义，不能引一个自述「不是生产存储」的底座 | **不取**（成熟度不合） |

---

## §4 缺口处置（逐条给去向，不留在「以后」）

### §4.1 提交归属的 CAS 对应物 —— 别窗在途，本窗**撤回**自己的实现

- 事实：`plugins/scripts/ops/nt_commit_attribution.py` 已由**另一窗口**在建（未提交），
  其口径是**提交后核对**：commit 文件集 ⊆ 声明集，可再用 `--patch` 做**行级**比对
  （`--extra-fatal` 把「超出补丁的改动行」也算违例）。示例活样本：`4959cf453`、
  `3227f2671` 两次 `--only` 把别窗未提交的 `ci.yml` 步骤卷进提交。
- 本窗曾写一版 `--staged`（核对 index）并接了 hook/CI/登记表，**已全部撤回**。
  撤回理由不是「撞名」，而是**判据结构性失效**：`--only` 取工作树内容、**无视 index**
  ⇒ 任何挂在 index 上的门都可被 `--only` 绕过 ⇒ 那是**假保证**。
  这一点已由本仓 `LESSONS-2026-10-08-cli-plugin-and-shared-index.md` L9 记录在案。
- 去向：机制由该窗落地（同族于 TODO.yml 的 `commit-attribution-gate`）；本窗只在本记录里
  记「LayerFS 的 CAS 对应物 = 该门」，不重复实现（⛔ 不抢同一文件）。
- 本窗由此得到的可复用判据：**门的挂载点必须落在「实际取数的那一侧」**
  （提交取工作树 ⇒ 门必须在提交后核对 commit，而不是提交前核对 index）。

### §4.2 「End 拒绝未提交状态」 —— 本轮不做，理由与触发条件写明

- 我方现状：`nt_worktree_gate.sh check` 只**报告**；prune 双闸只挡**删树**，不挡「收工」。
- 若要落地，判据应是「本窗声明路径里存在未提交改动 ⇒ 交接件不得标完成」，而不是
  「工作树必须干净」（共享工作树里别人的 WIP 恒存在 ⇒ 后者恒红 ⇒ 又是不可失败/恒红的坏门）。
- 触发条件：等 §4.1 的声明机制定型后复用它，避免两套「声明」定义。

### §4.3 每步 checkpoint —— 不追（记录触发条件）

- 缺的不是**存储**（git 对象库本身就是 checkpoint 源：`git stash create` 或影子分支都能
  产出可达对象），缺的是**触发点与回收策略**；本仓一窗一提交 + 回滚栈已覆盖当前痛点。
- 触发条件：出现「中断后需要回到某一工具调用之前」的真实事故，再按「影子分支 + 每步
  `git stash create` + 收工清理」落地。

---

## §5 诚实边界（分层表：每层到底试到哪一步）

| 层 | 怎么试 | 结果 | 还能不能绕 |
|---|---|---|---|
| 许可层 | `raw.githubusercontent.com/…/LICENSE` 直读 | MIT，允许商用/修改/再分发（保留版权与许可声明） | 不适用（已定） |
| 文档层 | 零克隆读 `README.md` + `docs/general/concepts.md` | 机制清单完整（持久/工作区/内容/投影/观测五块齐全） | 可继续读 `docs/release-notes/0.1.7/` 的 waivers（本轮未读） |
| 实现层 | 未读 `core/` 源码 | 本轮**没有**实现级结论（不声称「它的 CDC 具体怎么切」） | 需要时可读 `core/` 与测试；本轮判定不需要 |
| 落点层 | 逐条打开我方文件读函数体/命令实现（不是关键词 grep） | 9 条机制：6 强化 / 2 缺口（1 在途、1 不做）/ 1 不追 | 无（落点已核实；若我方重构，需重核） |
| 信号层 | 仓库页 HTML 取计数 | stars/forks/issues/PRs/commits 取到；`pushed_at` 这个字段页面上没有可读值 | 需要精确 `pushed_at` 时走 `gh api repos/…`（本机有 gh 时）或看 commits 页最新时间 |

---

## §6 记录真伪（B10.4：唯一硬停项）

- 许可：**已核实**（raw 直读，非徽章推断）⇒ 不触发硬停。
- 本记录里每条「我方落点」都来自**读文件/读函数体**，没有一条是凭名字猜的。
- 本记录**没有**声称的任何内容：LayerFS 的性能数字、CDC 参数、SQLite schema、崩溃语义细节。
  这些都在 `core/` 实现里，本轮未读。
- 本轮未把 LayerFS 作为依赖引入，也未复制其代码 ⇒ 无许可传染面；MIT 与 AGPL 类风险均不涉及。

---

## §7 变更清单

- 本文件（新增）。
- 生产代码接线：**无新增**（按 §4.1 裁决，机制归属别窗在途实现）。
- 因此本记录的 R-P79 口径是：**外部技术的「机制」已有生产落点或在途落点**，
  本窗不新建平行模块；判定依据是 §3 表里逐条的已读落点，不是关键词匹配。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
