# Handoff —— P5 持续摄入的统一调度面（`nt-ingest-scheduler`）

## 1. 会话标识

- 窗口：子代理窗（主代理派单：实现 P5 持续摄入统一调度面）
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享主工作树）
- 交接时间：2026-10-21

## 2. 目标（一句话）

> 把「心跳巡检 + RSS 拉取 + 摘要摄入 + 精华摄入」串成一条**幂等 + 失败退避**的链，
> 做成一个**调度面**（不重写任何既有段，只调它们）。

## 3. 已完成

- [x] **新建** `plugins/scripts/ops/nt_ingest_loop.py`（stdlib-only，**不新增 `[[bin]]`**）
  - `builtin_stages()`（:389）—— 内置四段，**复用**既有入口：`nt-train-export --heartbeat` /
    `nt_feed_watch.py --source` / `nt_video_digest.py --from-dir` / `nt-train-export --essence`。
  - `run_chain()`（:515）—— 按 `heartbeat → feed → digest → essence` 顺序逐段执行，
    **一段失败不掀翻后面的段**（每段独立记状态、独立退避）。
  - `compute_backoff()`（:293）—— 指数退避 `min(max_delay, base × factor^(n-1))`；初始 60s、倍率 ×2、上限 3600s。
  - `stage_is_in_backoff()`（:305）—— **退避闸门**（退避中的段本轮不执行，但状态记 `backoff` ⇒ 失败不被掩盖）。
  - `run_command()`（:321）—— 子进程输出落临时文件再读尾部（防大输出撑爆内存）；超时/起不来都记 `failed`。
  - `acquire_lock()`（:238）/ `release_lock()`（:278）—— O_EXCL 互斥锁 + 陈旧锁接管（防 cron 叠跑）。
  - `load_state()`/`save_state()`（:180/:200）—— 状态文件原子写；`append_log()`（:211）—— JSONL 日志（2MB 轮转）。
  - `main()`（:868）—— `--manifest/--feeds/--digest-dir/--essence-file/--only/--list/--dry-run/
    --reset-backoff/--base-delay/--factor/--max-delay/--timeout/--digest-fingerprint/--selftest`。
  - `_selftest()`（:687）—— 7 条合成夹具用例，含**变异探针**（拆掉退避闸门 ⇒ 坏源必须被再次执行 ⇒ 证明闸门有效）。
- [x] **新建** `docs/architecture/misc/misc/INGEST-SCHEDULER-2026-10-21.md`
  —— 用法 / 幂等口径 / 退避口径 / 失败可观测形态 / **launchd + crontab 样例（只写文档，未安装）** /
    三条验收的实测输出原文 / 12 条已知缺口。
- [x] 三条验收**全部实测通过**（原文见 §9 与设计文档 §8）。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `plugins/scripts/ops/nt_ingest_loop.py` | **新增**，~1000 行，已跑 `--selftest`（7/7）与端到端验收 | **是**（独立新文件，无依赖） |
| `docs/architecture/misc/misc/INGEST-SCHEDULER-2026-10-21.md` | **新增** | **是** |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | **新增**（本件） | **是** |

> ⛔ 本窗**未**改任何既有文件（`neotrix-core/src/**`、`crates/**`、其它 `plugins/scripts/ops/*.py`、
> `config/**`、`.neotrix/**`、`TODO.yml` 全部未碰）；**未** `git add` / `git commit` / `git checkout --`。

## 5. 下一步（按优先级排序）

1. **提交**（由主代理统一做）：`git add plugins/scripts/ops/nt_ingest_loop.py
   docs/architecture/misc/misc/INGEST-SCHEDULER-2026-10-21.md docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md`
   ⇒ `git commit --only <同一批>` ⇒ 提交后 `git log -S` 自查归属（AGENTS.md 收工义务）。
2. **TODO.yml 退场**：条目 `nt-ingest-scheduler`（:619-628）证据已被本窗实测取代
   ⇒ 可由主代理改 `status: done`（**本窗没碰 TODO.yml**，别窗在改）。
3. **索引补行**：`docs/architecture/misc/misc/README.md` 加一行指向本文档
   （**本窗没碰**——共享文件，别窗可能在改）。
4. **（可选）第 5 段**：把 `nt-train-export --ingest ~/.neotrix/crawl_queue.jsonl`（队列→晶体，
   本身幂等）用 manifest 接上；本窗**未默认启用**。
5. **（可选）统一幂等口径**：现各段仍用各自口径（feed: guid/link/title；digest: size+mtime_ns；
   essence: 内容派生 id）⇒ 若要「统一内容指纹」需改那三个既有文件 ⇒ 另立条目。

## 6. 阻塞点

- **无阻塞**（本窗交付完整、可独立提交）。
- 但有 **2 个需上层裁决的缺口**（详见设计文档 §9）：
  ① **抖音抓取段没法无人值守**（要外部浏览器执行器 + 反爬策略 ⇒ ADR 级）；
  ② **精华没有自动生产者**（`--essence` 吃的 jsonl 目前只有人工/SIM 产出 ⇒ 下半段仍缺）。
- 另发现 **1 个 Rust 侧既有缺陷**（本窗**没改**，不在独占清单）：
  `nt-train-export --essence` 在 `~/.neotrix/crystal_core/` 不存在时 **panic（rc=101）**
  —— `CocoonStore::save()` 写 `cocoons.json.tmp` 时**不建父目录**
  （`neotrix-core/src/l5_cognition/nt_crystal_core/cocoons.rs`）。运维绕过：`mkdir -p ~/.neotrix/crystal_core`。

## 7. 给接手会话的话

- 恢复命令：先读本件 → 再读 `docs/architecture/misc/misc/INGEST-SCHEDULER-2026-10-21.md`
  ⇒ 跑 `python3 plugins/scripts/ops/nt_ingest_loop.py --selftest`（应 7/7）
  ⇒ 跑 `python3 plugins/scripts/ops/nt_ingest_loop.py --list` 看解析到的段。
- 禁止事项：**不要**同时开 `nt_feed_watch.py --watch` 与本调度面（seen 文件是读-改-写 ⇒ 并发会丢条目）。
- 风险提示：与其它窗口**没有**同文件冲突（我全是新增文件）。
- 提交注意：共享主工作树有 **139 处他窗未提交改动** ⇒ ⛔ 禁 `git add -A`；用 `--only` + 提交后 `git log -S` 自查。

## 8. 收工自查（**必填**）

### 8.1 worktree 去向

- `bash plugins/scripts/ops/nt_worktree_gate.sh check` 的 exit code：**0**（末行 `[worktree-gate] gate rc=0`）。
- 本会话**新建**的 worktree：**无**（本窗只在共享主工作树写两个新文件，**没建 worktree**）。
  ⇒ §8.1 的 worktree 表为空；**未**执行 `prune`（那 7 个带未提交改动的 worktree 是**他窗**的，禁手删）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `plugins/scripts/ops/nt_ingest_loop.py` | 新增（调度面，~1000 行） | ☐ 提交 ☐ patch ☐ 弃用 —— **待主代理统一提交**（本窗按派单要求不提交） |
| `docs/architecture/misc/misc/INGEST-SCHEDULER-2026-10-21.md` | 新增（设计+用法+验收原文） | 同上（待主代理统一提交） |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | 新增（本件） | 同上（待主代理统一提交） |

> 「留给下一个 agent」不算合法去向 —— 但**派单明确要求本窗不提交**（主代理统一提交），
> 故按派单执行；三个文件均为**独立新增**，`git add <显式路径> && git commit --only <同一批>` 即可，
> 不会夹带他窗 WIP。

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**。
- `cargo xl` / `cargo check -p neotrix --lib`：**☐ 否** —— **本窗未改任何 `.rs`**
  ⇒ Rust 侧门与本窗无关（跑了只会撞他窗正在构建的 target）。
- 本窗自带的门：`python3 plugins/scripts/ops/nt_ingest_loop.py --selftest` ⇒ **7/7 通过**（rc=0）。
- 无 Rust 分层门红 ⇒ 无「他窗 WIP vs 本窗引入」的归因问题。

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验**：`ls -la plugins/scripts/ops/nt_ingest_loop.py` ⇒ 46702 B、mode `-rwxr-xr-x`；
  `git status --porcelain -- <两个文件>` ⇒ 两个 `??`（新增，未被跟踪 ⇒ **本窗没提交，符合派单**）。
  队列行数用 `wc -l` **前后计数对照**（3 → 3 → 3）。
- ☑ **时间戳实测**：文档里的 HH:MM/日期取自 `date`/程序输出，未凭印象写。
  ⚠️ 教训自查：本窗写文档时**混进过半角 `)`**（`digest（0.075s)`）⇒ 已用
  `rg -n '[0-9]s\)'` 复核并清零（与 LESSONS-2026-09-24「全角标点吃字节」同族）。
- ☑ **三载体对账**：TODO.yml 条目 `nt-ingest-scheduler` 仍 `pending`（**本窗没碰 TODO.yml**，
  派单明令禁改 ⇒ 退场由主代理做，见 §5.2）；session 工单 = 派单本身；交接件 = 本件。
- ☑ **重章**：本件写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>`（sidecar=`.attest`）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | ≥2 条硬断言抽复核，其中 ≥1 条否证式 | | |

> 本件由**主代理**（非本窗作者）开工前请抽复核：例如
> ① `python3 plugins/scripts/ops/nt_ingest_loop.py --selftest` ⇒ 7/7（否证式：去掉退避闸门后
> 坏源**仍**被执行 ⇒ 该自检失效 ⇒ 应转红）；
> ② 队列 3 行不增 ⇒ `wc -l ~/.neotrix/crawl_queue.jsonl` 三轮对照。

## 9. 本窗的实测证据（三条验收，原文见设计文档 §8）

1. **连跑 3 轮队列不重复增长**：每轮 `rc=0`，`队列行数= 3`（3 行 / 3 个唯一 URL）。
2. **一个源失败 ⇒ 该源退避、其它源不受影响、失败可观测**：
   `FAIL feed:local-2495ab28 …（退避 60s，下次可重试 2026-10-21T03:31:29Z）` ⇒ `rc=2`；
   下一轮 `BACKOFF feed:local-2495ab28（退避中…）` ⇒ 仍 `rc=2`；
   同期 `heartbeat` / 好 feed / `digest` / `essence` 四段**全部 OK**、队列仍 3 行。
   只有坏源时 `rc=1`。
3. **launchd / crontab 一行样例**：在设计文档 §7（**只写文档，本机未安装**）。

## 10. 边界声明

- **不新增 `[[bin]]`**（ADR-RUST-PYTHON-SEAM §3.2）⇒ 只加了一个 Python 能力脚本。
- 未碰：`neotrix-core/src/**`、`crates/**`、其它 `plugins/scripts/ops/*.py`、`config/**`、`.neotrix/**`、`TODO.yml`。
- 未 `git add` / `git commit` / `git checkout --`（派单要求由主代理统一提交）。
- 未在本机安装 launchd / crontab。
