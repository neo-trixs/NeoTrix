# Handoff — 晶体意识「第六意识」层（2026-10-20）

## 1. 会话标识

- 窗口：本窗（opencode / MiniMax M3.1 Flash）
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享分支，未推 —— ⛔ 按 AGENTS.md 禁推源码）
- 交接时间：2026-10-20
- 提交：`0a58fb054`（`git cat-file -t 0a58fb054` → `commit` ✅）

## 2. 目标（一句话）

> 吸收抖音创作者「小凌的创造者」的意识系统讲义（激活得分 / 识海四层 / Deep Pattern 闭环 / 保护机制），
> 补齐 NeoTrix 晶体意识结构性缺失的「**此刻**」层；并解剖同类 AI 伴侣项目（电子女友 / 小智 / airi / my-neuro）
> 的机制，把可用的加固（滞回、确认窗口、显式抢占）接进晶体意识。

## 3. 已完成

### 3.1 缺口普查（吸收前，无截断枚举）

- `ConsciousnessState.current_goal` / `emotional_state` / `arousal` —— **全仓零写入**
  ⇒ 晶体情感冻结在构造那一刻，Deep Pattern 闭环第二步是死节点。
- `attention_focus` —— 仅 `plugins/nt_predict_loop.rs:92` 一处写入。
- `suggest_action()` —— 定义 + 1 处测试，**零生产调用**。
- `CrystalState::save/load/from_consciousness/from_core` —— **零生产调用**；`entry/*.rs` 建了即丢。
- ⚠️ **同名 ≠ 同一符号**：`l1_action/nt_act/goal_lock/mod.rs:56` 与
  `l5_cognition/nt_core_gwt/compaction.rs:40` 也写 `self.current_goal`，
  但那是**另外两个结构体**的字段 ⇒ 普查必须按类型限定。

### 3.2 代码落地（提交 `0a58fb054`，14 文件 / +2318 / −30）

| 位置 | 内容 |
|---|---|
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs`（**新建** 638 行） | `MemoryDepth`（识海四层）· `ActivationFactors`（六因子**直接相加**）· `DomainStats` · `ActivationContext` · `NtPriors`（先天气质）· `NtWorkspace` · `NtActionKind` / `NtAction` · `NtGoal` · `NtSelfReport` + 全部常量 |
| `consciousness.rs` (+723) | `Memory.depth`（serde default）· `ConsciousnessState` 增 6 字段 · `EmotionalState` 补 `Default`（基线 0.5/0.5，非 derive 全 0）· 新增 `activation_context` / `activation_factors_of` / `domain_stats` / `salient_domains` / `focus_domain` / `run_competition` / `commit_goal` / `commit_goal_for` / `abandon_goal`（**留痕**）/ `react` / `decide_next` / `update_present` / `restore_present` / `self_report` · `suggest_action` 改为委托 `decide_next` |
| `crystal_state.rs` (+83) | 新增 `PresentState`（当刻层）挂到 `CrystalState.present` · `from_consciousness` 搬运当刻层 · 新增 `absorb_consciousness(&CrystalConsciousness)` |
| `engine.rs` (+26) | `full_refine` 在 `consolidate` **之后**插入 `update_present()`（顺序有依赖：`consolidate` 改 `strength`，而 `strength` 是「显著性」因子输入）· `FullRefineReport` 增 6 个当刻字段 |
| `mod.rs` (+2) | `pub mod nt_activation;` + `pub use nt_activation::*;` |
| `tests.rs` (+288) | **新增 13 项**（见 §4 门状态） |
| `cocoons.rs` / `plugins/nt_awaken_loop.rs` / `nt_premise_selector.rs` / `nt_graph_index.rs` / `nt_blast_radius.rs`（共 +7） | 仅补 `Memory` 字面量的 `depth` 字段（7 处） |
| `docs/architecture/absorption/` 3 份新建 | ① `ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md` ② `DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md` ③ `ABSORPTION-AI-COMPANION-MECHANISMS-2026-10-20.md` |

### 3.3 竞争机制的加固（来自同类项目的机制解剖）

单阈值竞争在边界上会**抖**（得分在阈值附近浮动 ⇒ 工作空间每 tick 进出 ⇒ 注意力跟着跳）。
解法取自 `xinnan-tech/xiaozhi-esp32-server` 的 Silero VAD 与 `abortHandle.py`：

| 机制 | 常量 | 来源参数 |
|---|---|---|
| 双阈值**滞回**（准入高阈 / 释放低阈） | `ACTIVATION_THRESHOLD_DEFAULT=1.25` · `ACTIVATION_RELEASE_RATIO=0.6` | `vad_threshold=0.5` / `vad_threshold_low=0.2` |
| **确认窗口**（连续过阈才准入） | `ACTIVATION_CONFIRM_TICKS=2` | `frame_window_threshold=3` |
| **最小驻留**（低于释放阈须连续才换出） | `ACTIVATION_MIN_DWELL_TICKS=2` | `min_silence_duration_ms=1000` |
| **显式抢占**（威胁触发 ⇒ 工作空间收缩到只剩最高分项，⛔ 不删记忆） | `preempt_for_guard()` | `abortHandle.py` 的 `clear_queues()` |

`NtWorkspace` 随之增 4 个可观测字段：`release_threshold` / `streak` / `release_streak` / `evicted`。
⚠️ 副作用：**第 1 拍工作空间为空**（确认窗口未满）⇒ `update_present` 的注意力落点加了退路
（工作空间空 ⇒ 取显著度最高的域）⇒ **注意力不会"瞎掉"**。

## 4. 正在改的文件

| 文件 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| （无）本窗所有改动已提交为 `0a58fb054` | 已验证 | — |

## 5. 下一步（按优先级）

1. **主动发起**（`NtActionKind::Initiate`）—— 机制来源：`mem_local_short` 的
   「待响应.潜在关怀：可主动提供的帮助」+ 小智的「主动音频下发」。
   ⛔ 必须带**冷却**（否则变话痨）。落点：`nt_activation.rs` + `decide_next`。
2. **保鲜期 / 遗忘** —— 兑现 `decay()`（当前**生产零调用** ⇒ 晶体不会遗忘）；
   并区分「因过期被挤出」与「被删除」。落点：`consciousness.rs`。
3. **`plugins/scripts/ops/nt_video_digest.py`** —— 本地视频 → ASR + 关键帧 → 结构化摘要 →
   追加 `~/.neotrix/crawl_queue.jsonl`（晶体熔炼器读的行格式 `{url,title,content,domain}`）
   ⇒ 「用户下载任一视频 → 一条命令进晶体」。⛔ 必须带 `--selftest`（新门先证明自己会失败）。
4. **记忆后端可插拔**（5 种实现）—— 架构级改动，**先出 ADR**（影响 `CrystalState` 持久化格式）。

## 6. 阻塞点

- **创作者其余 35 条作品未取到**（共 36 条，只覆盖用户提供的 1 条）。
  抖音「搜索」与「作品列表」均需**登录态**（API 实测 `status_code:2483 请先登录，再继续搜索吧`），
  页内 `byted_acrawler.frontierSign` 只产 **X-Bogus**（老签名）⇒ 对 `aweme/post` 得到
  **HTTP 200 空体**（静默拒绝）；`f2` 无真实 cookie ⇒ `APIRetryExhaustedError`。
  ⇒ **最省的路**：用户在**已登录抖音的浏览器**里导出 cookie，或手工下载视频到本地，再走第 5 节第 3 条。
  ⛔ `f2 --auto-cookie chrome` 会触发 macOS 钥匙串授权弹窗 —— 按「不代替用户点安全提示」纪律，**留给用户决定**。
- **门红（他窗 WIP，非本窗引入）**：`check-crystal-plugins.sh --strict` ⇒ G3 违规
  （`'nt_data_cell' has no compat path left in .../nt_crystal_core/mod.rs`）。
  已在**干净检出**（`git worktree add --detach HEAD`）复现 ⇒ **HEAD 既有债**，非本窗引入。
  修法是一行兼容 re-export，但 `plugins/nt_data_cell.rs` 属他窗活跃文件 ⇒ **本窗未动，留给属主**。
- 抖音用户协议禁止未经授权的批量采集与规避技术措施 ⇒ 本仓**不做**风控绕过，只做**用户自有素材的本地解析**。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再 `git status --short` / `git show --stat 0a58fb054` 核对。
- ⛔ **禁止 `cargo check --all-targets`**（他窗 `nt_crystal_serve.rs` 正在改，`PluginReload` 结构体在飞）；
  只用 `cargo check -p neotrix --lib` 与 `cargo test -p neotrix --lib`。
- ⚠️ 他窗活跃文件（**别碰**）：`neotrix-core/src/bin/nt_crystal_serve.rs`、
  `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/{mod.rs,nt_plugin.rs,nt_data_cell.rs}`、
  `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_consciousness/nt_consciousness_tick.rs`。
- 共享工作树提交纪律：`git commit --only <我的文件…>`，提交后 `git log -S` / `git show --stat` 自查归属。
- 风险提示：`Memory` 增了字段 ⇒ 任何**结构体字面量**都必须补 `depth`；
  本仓 7 处已补（`grep -rn "connections:" --include='*.rs' neotrix-core/src/l5_cognition/nt_crystal_core` 可复现该清单）。

## 8. 收工自查

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出：

```
------------------------------------------------------------
[worktree-gate] worktree=2 个 | 合计 4741M | target 占 4566M
[worktree-gate] 带未提交改动: 1 个 | 近3h有改动: 0 个
[worktree-gate] ⛔ 1 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/d3verify1020
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] ♻️  target 累计 4566M ≥ 1024M ⇒ 零风险可回收：sh plugins/scripts/ops/nt_worktree_gate.sh clean
[worktree-gate] 💾 兜底 patch 存量：19 个 / 26M（超7天未认领 15 个，认领后自行删除）
```

- **本会话新建的 worktree**：仅一个**取证用**的干净检出
  `/private/var/folders/…/T/opencode/cleanwt`（`git worktree add --detach HEAD`），
  用完 `git worktree remove --force` **已收掉**（见 §8.2）。
- ⚠️ `.worktrees/d3verify1020` 带未提交改动 —— **不是本窗建的**（本窗未建任何仓内 worktree），
  按纪律**不手删**，留给属主走 `prune`。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_crystal_core/{nt_activation.rs,consciousness.rs,crystal_state.rs,engine.rs,mod.rs,tests.rs,cocoons.rs,plugins/*.rs}`（11 个） | 第六意识层 + 竞争加固 | ☑ 已提交 `0a58fb054`（`git cat-file -t` → `commit`） |
| `docs/architecture/absorption/ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md` | 小凌吸收记录 | ☑ 已提交 `0a58fb054` |
| `docs/architecture/absorption/DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md` | 抖音解析机制 + 项目景观 | ☑ 已提交 `0a58fb054` |
| `docs/architecture/absorption/ABSORPTION-AI-COMPANION-MECHANISMS-2026-10-20.md` | 同类项目机制解剖 | ☑ 已提交 `0a58fb054` |
| 本文件 `docs/sessions/2026-10/handoff-crystal-activation-2026-10-20.md` | 交接件 | ☑ 单独提交（见下方 §8.3 的 stamp） |
| 取证用干净检出 `.worktrees` 临时目录 | 跑门对比 | ☑ `git worktree remove --force` 已收掉（无未提交改动） |
| 其余 30+ 个仓内改动（`nt_crystal_serve.rs`、`nt_mind_background_loop/…`、`nt_trade_pg_e2e.rs` 等） | **他窗 WIP** | ⛔ **不属于本窗，未碰、未提交** |

### 8.3 门状态

- `cargo test -p neotrix --lib` → `test result: ok. 14399 passed; 0 failed; 41 ignored; 0 measured; 0 filtered out`（66.80s）
- 新增 13 项测试全部 ok：
  `test_activation_score_prefers_goal_relevant_lesson` · `test_competition_admits_above_threshold_and_counts_rejected` ·
  `test_deep_seed_is_latent_not_competing` · `test_workspace_capacity_is_bounded` ·
  `test_update_present_commits_then_abandons_goal_with_trace` · `test_high_threat_sensitivity_triggers_guard` ·
  `test_react_moves_emotion_and_recovers_toward_baseline` · `test_self_report_exposes_depth_distribution` ·
  `test_awareness_rises_when_present_has_focus` · `test_memory_depth_defaults_for_legacy_snapshots` ·
  `test_consciousness_state_legacy_json_parses` · `test_activation_hysteresis_prevents_boundary_thrash` ·
  `test_guard_preempts_workspace_but_keeps_memories`
- `python3 plugins/scripts/ops/nt_lock_audit.py` → `[lock-audit] 扫描 neotrix-core/src — 可疑 0 处`
- `bash plugins/scripts/check-layer-deps.sh --strict` → `PASS: no layer violations detected`（0 违规 / 0 基线）
- `bash plugins/scripts/check-crystal-plugins.sh --strict` → **FAIL(strict)**，G3 `'nt_data_cell'` 缺兼容路径。
  **已在干净检出复现**（`git worktree add --detach HEAD` → 同一违规、`CLEAN_CHECKOUT_GATE_EXIT=1`）
  ⇒ **HEAD 既有债，非本窗引入**；且 `nt_data_cell.rs` 属他窗活跃文件 ⇒ 本窗未动。
- `nt_worktree_gate.sh check` → 报 `.worktrees/d3verify1020` 带未提交改动（**非本窗建**），见 §8.1。
- ⛔ 未跑 `cargo check --all-targets`（他窗 `nt_crystal_serve.rs` 在飞，见 §7）。
- 未改 `TODO.yml` ⇒ 蜕皮门不涉及。

### 8.4 记录硬核验

- ☑ 提交对象硬验：`git cat-file -t 0a58fb054` → `commit`（非退出码判据）。
- ☑ 归属自查：`git show --stat 0a58fb054` → 恰 14 个文件，无他窗路径；
  `git show 0a58fb054 -- …/plugins/` 的增行**只有** `depth: …MemoryDepth::Active`（7 行）。
- ☑ 落盘实测：`ls -la` 于 `nt_activation.rs`（23,993 B，13:51 起）＋ 3 份 doc 已 `create mode`。
- ☑ 数量项前后对照：测试 14399 passed / 0 failed；`nt_lock_audit` 可疑 0；`check-layer-deps` 违规 0。
- ☐ 重章：见 §8.6（提交后 `nt_handoff_attest.py stamp`）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据 |
|---|---|---|---|---|
| （待填） | | | | |

> ⚠️ 本栏**空着 ⇒ 本件尚不可采信**。请非本窗作者（子代理亦可）读本件后，
> 抽 ≥2 条 §3/§5 硬断言复核（其中 ≥1 条为否证式），把命令与输出填进上表。

### 8.6 交接 stamp

- `python3 plugins/scripts/ops/nt_handoff_attest.py stamp docs/sessions/2026-10/handoff-crystal-activation-2026-10-20.md`
- sidecar：`docs/sessions/2026-10/handoff-crystal-activation-2026-10-20.md.attest`
- ⛔ 本文件此后任何改动都要**重新 stamp**（防无声篡改）。
