# AUDIT — 自生能力闭环：全对话实施方案审计与推进路径（2026-10-29）

> 审计对象：本对话产出的「网页 AI 自主供给线」全部方案（吸收档 + 实施计划 + 自动化工具），
> 对照 NeoTrix **既有**的自生能力机器（递归 harness + 意识循环 + 背景循环）。
> 审计方法：逐条落点开码核验（非凭文档自述），行号均为本窗 `rg -n` 实测。

## §1 核心发现：NeoTrix 已有完整的自生能力机器 —— 本对话的方案是它的「新食物」

NeoTrix 的自生能力**闭环**已存在且已接线（以下全部实测核实）：

| 环节 | 机制 | 生产接线（实测行号） | 状态 |
|---|---|---|---|
| **① 感知** | 背景循环 `daily_intel` 每 24h 检查感知盲区并记 KB | `run.rs:1025` `spawn_handler!(DAILY_INTEL_INTERVAL_SECS, "daily_intel", ...)` | ✅ 已接线 |
| **② 采集** | `nt_ingest_loop.py`（RSS/视频/精华统一调度）+ `nt_feed_watch.py`（RSS） | 独立 Python 脚本，被 `nt_ingest_loop.py` 统一调度 | ⚠️ 有引擎、**无调度器在跑** |
| **③ 摄入** | 背景循环 `pending_absorption` 每 60s 检查 `~/.neotrix/pending-absorb.json` | `run.rs:1022` `spawn_handler!(PENDING_ABSORPTION_INTERVAL_SES, ...)` | ✅ 已接线 |
| **④ 进化** | 递归 harness（`nt_harness.py`，冻结评测 + R=4k/P=3k 账本 + 棘轮 + 经验库） | `nt_harness.py --selftest` 53/53 全绿；1 个真实 run（`agent-instructions-2026-10-28`）完成全闭环 | ✅ 已运行且有采纳记录 |
| **⑤ 内化** | `HarnessAuditProbe` 审计 + `ingest_into` 把采纳的 harness 同步为 NT-META 能力 | `consciousness_core/core.rs:222` `ingest_into(...)` | ✅ 已接线 |
| **⑥ 意识循环** | `ConsciousnessCore::tick()` 驱动生长周期并写回 KB | `consciousness_core/core.rs:212` `tick(&mut self, cycles)`；`nt_consciousness_tick.rs` 每 `consciousness_interval_secs` 调用 | ✅ 已接线 |
| **⑦ 睡眠巩固** | `SleepEngine` 每 6h 离线记忆巩固 | `daemon_evolution.rs:145-160` `sleep_task` | ✅ 已接线 |
| **⑧ 蜕皮** | TODO.yml 蜕皮制（完成即退场）+ `nt_molt.py --check` | `nt_molt.py` + pre-commit | ✅ 已接线 |

**结论**：自生能力的**机器**不缺。缺的是**食物**—— 感知面（②采集）的供给是断的。
这正是本对话产出 `nt_web_intel_harvest.py` 的定位：它不是新机器，是给既有机器喂新食物的**新饲料口**。

## §2 审计发现：本对话方案的四个断点

### 断点 A：采集引擎存在但调度器从未在跑 ⭐ 最严重

**证据**：
- `~/.neotrix/crawl_queue.jsonl` 最后更新 **2026-10-21 09:08**（8 天前）
- `~/.neotrix/feed_seen.json` **不存在**（`nt_feed_watch.py` 从未跑过）
- `~/.neotrix/ingest*` 状态文件**不存在**（`nt_ingest_loop.py` 从未跑过）
- `~/Library/LaunchAgents/` 无 neotrix 相关 plist（无 launchd 调度）
- `~/.neotrix/daily-intel/` **不存在**（`handle_daily_intel_check` 只记感知缺失，不触发采集）

**后果**：`daily_intel` 每 24h 忠实地记录「今日无情报 —— NT-WORLD 感知盲区」，但**没有任何东西会去补这个盲区**。感知循环变成了「知道自己瞎了但不会去睁眼」。

**修法**：见 §3 推进路径 P0。

### 断点 B：本对话产出的 harvest 脚本未接入调度

**证据**：
- `~/.neotrix/web_intel.jsonl` 不存在（首次 smoke test 前从未跑过）
- 无任何 `.rs`/`.toml`/`.yml`/`Makefile`/`.github` 引用 `nt_web_intel_harvest`
- 本窗已修：登记进 `.neotrix/task-index.json`（108 tasks，`nt_find.py --audit` ✅）+ `config/capability_systems.toml`（`web_intelligence_harvest`，`check-capability-scripts.sh` 单文件 PASS）

**后果**：工具存在但无人调用 = 导出 ≠ 接入（R-P79 违反形态）。

### 断点 C：递归 harness 只跑过 1 个域

**证据**：
- `.neotrix/harness/runs/` 只有 2 个目录：`agent-instructions-2026-10-28` + `agent-instructions-surface-2026-10-25`
- 两者的 domain 都是 `agent-instructions` —— 即整个自进化机器只在「改 AGENTS.md」这一个域上跑过

**后果**：经验库（`library/agent-instructions/INDEX.md`）只有一条 entry。「按域检索」的泛化能力未被验证 —— 它可能只是个单域过拟合器。

### 断点 D：arXiv 检索质量 bug（本窗已修）

**证据**：
- 首版用 `all:` 查询 ⇒ `"proof of work denial of service"` 返回伽马射线暴、恒星演化论文
- 本窗修复：改用 `ti:"..." OR abs:"..."` 字段限定 ⇒ `"proof of work"` 返回 8 篇全相关 PoW 论文；`"TLS fingerprinting"` 返回 6 篇全相关论文

## §3 推进路径：给既有机器喂食物（非建新机器）

### P0 — 接通调度（把断点 A/B 闭合）〔立即可做，零 Rust〕

1. **launchd plist**：为 `nt_web_intel_harvest.py --all-topics` 建每日调度（24h 周期与 `daily_intel` 对齐）。
2. **入队列**：harvest 的产出（`web_intel.jsonl`）要落到 `~/.neotrix/crawl_queue.jsonl`（`nt_feed_watch.py` 的同款队列）——这样 ③ pending_absorption 和 ⑥ consciousness tick 就能**自动消费**它（走既有管线，非新管线）。
3. **验证**：跑一次 `--all-topics`，次日检查 `~/.neotrix/daily-intel/` 是否有新条目 ⇒ `handle_daily_intel_check` 应停止报感知盲区。

### P1 — 递归 harness 跨域验证（闭合断点 C）

1. 用 `nt_web_intel_harvest.py` 的产出作为 harness 的第二域输入（domain=`web-intelligence`）。
2. 跑一个完整 Propose → Probe → Compose 循环：候选 = 不同的检索主题组合/过滤策略。
3. 冻结面：harvest 脚本本体 + `nt_absorb_denylist.py` 规则表（裁判不下场）。
4. 验收：`library/web-intelligence/INDEX.md` 有 ≥1 条采纳 entry，且经验可迁移（cue 与 agent-instructions 域不同）。

### P2 — 网页 AI 供给线实施（沿既有计划推进）

按 `docs/plans/2026-10-28-web-ai-autonomy.md` §7 P0–P4 推进：
- P0 前置：PoW 黄金向量（需用户提供 token/cookie）+ 同名消歧（`_FingerprintConfig` 假实现 vs `stealth.rs:64` 活实现）
- P1：`fetch_stealth` 指纹测绘（用 harvest 的 TLS fingerprint 论文做理论支撑）
- P2：`nt_web_pow` + 结果分类（PoW 黄金向量到位后开工）

### P3 — 自生能力泛化（长期）

**「完整通用的自生能力」= ①–⑧ 全环节**都有**食物流过**，且每个域都跑过 harness 循环：

| 域 | 食物来源 | harness run |
|---|---|---|
| agent-instructions | AGENTS.md 编辑 | ✅ 已有（2026-10-28） |
| web-intelligence | `nt_web_intel_harvest.py` | ⬜ P1 |
| web-ai-inference | DeepSeek PoW 黄金向量 + `nt_web_pow` | ⬜ P2（等用户 token） |
| file-ability | xlsx/office 能力面 | ⬜ 未来 |

## §4 本窗已落地的审计修复（均实测验证）

| 修复 | 判据 | 实测 |
|---|---|---|
| `rg_reliable.py` 两处假阴性 + 9 态自证 | `--selftest` | PASS 9/9 |
| `nt_web_intel_harvest.py` 8 态自证 | `--selftest` | PASS 8/8 |
| arXiv 字段限定检索 | `"proof of work"` 8 篇全相关 | ✅ 实测 |
| GitHub 检索 + 许可双证 | `deepseek web2api` 13 仓，穷举=True | ✅ 实测 |
| crates.io yanked 普查 | rquest 152 版全 yanked ⇒ 判不可装 | ✅ 实测 |
| 幂等键 = 内容身份 | 重跑 `--crates rquest` ⇒ 新增 0 条 | ✅ 实测 |
| task-index 登记 | `nt_find.py --audit` | 108 tasks 全过 |
| capability 登记 | `check-capability-scripts.sh <file>` | PASS 1/1 |

## 证据 / Evidence

- 生产接线（`rg -n` 实测行号）：
  - `run.rs:1022` pending_absorption 调度
  - `run.rs:1025` daily_intel 调度
  - `run.rs:1084` consciousness_tick 调度
  - `consciousness_core/core.rs:222` ingest_into 生产调用
  - `nt_harness.py` selftest 53/53
- 断点证据（文件系统实测）：
  - `~/.neotrix/crawl_queue.jsonl` mtime=2026-10-21 09:08
  - `~/.neotrix/feed_seen.json` 不存在
  - `~/.neotrix/daily-intel/` 不存在
  - `~/Library/LaunchAgents/` 无 neotrix plist
  - `.neotrix/harness/runs/` 仅 2 目录，域均为 agent-instructions
- 工具验证（本窗实测命令）：
  - `python3 plugins/scripts/ops/nt_web_intel_harvest.py --selftest` ⇒ PASS 8/8
  - `python3 plugins/scripts/ops/nt_harness.py --selftest` ⇒ 53/53 passed
  - `python3 plugins/scripts/ops/nt_harness.py verify --run .neotrix/harness/runs/agent-instructions-2026-10-28` ⇒ PASS
  - `python3 plugins/scripts/ops/nt_find.py --audit` ⇒ 108 tasks 全过
  - `bash plugins/scripts/check-capability-scripts.sh plugins/scripts/ops/nt_web_intel_harvest.py` ⇒ PASS
  - `python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --dir docs/architecture/absorption` ⇒ 新增违规 0
