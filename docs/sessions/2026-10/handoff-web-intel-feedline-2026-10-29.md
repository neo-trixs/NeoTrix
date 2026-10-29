# Handoff — 自生能力喂料线 P0/P1 断点补齐（launchd 调度 + harness 跨域）

窗口：web-intel-feedline-2026-10-29

## 1. 会话标识

承接「给既有机器喂食物，非建新机器」推进路径（P0 接通调度 / P1 harness 跨域 / P2 等 PoW 向量 / P3 泛化）。

## 2. 目标（一句话）

把 harvest → crawl_queue → daily-intel 的**调度**真正接通（launchd），并用 harvest 产出跑通 harness 第二域（web-intelligence）完整 Propose→Probe→Compose，同时补齐中途测试断点。

## 3. 已完成（每条都有复跑命令）

| 项 | 证据（复跑即得） |
|---|---|
| ⭐ **P0 真接通**：launchd 每日跑 harvest，产出落 crawl_queue + daily-intel | `launchctl print gui/$(id -u)/com.neotrix.web-intel` ⇒ `last exit code = 0`；`~/.neotrix/daily-intel/daily-intel-2026-10-29.json`（由守护进程写，`usable=true`，counts github 446 / crate 6 / paper 6，`unusable_queries=[]`） |
| P0 交付面：`make install-web-intel-launchd` / `uninstall-web-intel-launchd` + 模板 | `plugins/skills/dev-tools/web-intel-harvest/com.neotrix.web-intel.plist.in`；`plutil -lint` OK |
| ⭐ **harness 落地面教训（本会话最值钱的一条）** | 首版 P0「验证通过」是**错的**：从有 Downloads 权限的 shell 跑 ⇒ 正常；launchd 拉起的 python 读 `~/Downloads/.../nt_web_intel_harvest.py` ⇒ TCC `Operation not permitted`、exit 2。⇒ 脚本副本装到 `~/.local/share/neotrix/`（与 `com.neotrix.todo-sync` 同法）。**「在我的环境里验过」≠ 证据**（AGENTS.md 元教训的第三次现形） |
| 配额超预算修复 | 首版 `--all-topics` 每仓再打 `/license` ⇒ 5 检索 + ~150 counted 请求 **打爆匿名 60/h**（实测 remaining 0 / 17min 后重置），而我给的 403 处理是 `sleep(60)` ⇒ 守护进程挂死 7 分钟（ledger 冻结在 142 行）。修法：① 许可双证改用**搜索响应自带 license + raw（实测不计配额）**⇒ counted 从 ~155 降到 5；② 403 不再盲睡，读 `Retry-After`/`x-ratelimit-reset`，预算见底 ⇒ 快速放弃并标「判据不可用」 |
| 配额**分桶**（我自己引入又抓到的错） | `/search/*` 上限 10/min、`/repos/*` 60/h 是**两个池**。单计数器版被打 1 次搜索后 cap 被压成 5 ⇒ `--all-topics` 会**静默只跑 5 页**却报完成 ⇒ 假完整比挂死更坏。改 `_Budget` 分桶；search 窗口 60s 可**有界**等待（≤75s，总 ≤150s），core 小时级**绝不等** |
| 总时长上限（无人值守必需） | `--max-seconds`（默认 900）。首版只在页间检查 ⇒ 实测设 25s 却跑 114s（许可是 1.4s/仓 × 30）；补**逐仓**检查后同参数 **28.7s** 收尾 |
| 残产出不冒充完整 | daily-intel 带 `usable` / `stopped_reasons` / `unusable_queries` / `budget`；被 deadline 或配额截断 ⇒ `usable=false` + `__deadline_reached__`（实测两态都出过） |
| ⭐ **桥接只推本批** | 首版把**整本台账**当新增重放进 crawl_queue（105 条）。改为 `emit()` 收集 `batch`，只推本轮新增（实测本批 60 台账 ⇒ 去重后入队 1 条） |
| 文件名契约 | 每日情报必须叫 `daily-intel-YYYY-MM-DD.json`；我首版写成 `2026-10-29.json` ⇒ 文件在、消费方 `today_intel_exists()` 恒 False，**每天照旧记感知盲区**。真源 neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_daily_intel.rs:27 |
| 自证扩到 18 态 + 变异证据 | `python3 plugins/scripts/ops/nt_web_intel_harvest.py --selftest` ⇒ 18/18。四个变异体各自见红（均在 /tmp 生成，未留工作树）：M1 裸日期名⇒S8 红；M4/M7 单桶共享⇒S9c 红；M5 去掉无-url 守卫⇒S10c 红；M6 不收 batch⇒S11b 红 |
| **P1 harness 跨域** | `runs/web-intelligence-2026-10-29/`：k=1、R=4/P=3 全部由**实测**支撑（INV 10/10 命中 harvest vs 基线 0/10；DOM 对其他域 10 意图 top1 改动=0；COMBO 路由→harvest→队列→黑名单 rc=0 一条链跑通）；`select` 过棘轮 → `adopt` → `library/web-intelligence/INDEX.md` ≥1 条采纳 ✅ |
| P3 经验跨域可检索 | `nt_harness.py publish` 两域均 rc=0（NT-WORLD / NT-META 各写入 KB）；单条 `query --kw "Adopted harness"` 同时返回 `NT-META` 与 `NT-WORLD` 的采纳条目 ⇒ 跨域可检索（键形如 `branch_<run>_0_*`） |
| 审计门全绿 | `nt_harness.py audit --root . --strict --require-run` ⇒ rc=0，`runs:3 completed:3 adopted:['agent-instructions','web-intelligence-harvest-routing'] failures:[]` |
| 技能入库 | `web-intel-harvest` SKILL.md（三段式齐 + license）；`check-skill-gate.sh` ⇒ 63 skills / 63 三段式完整 / 0 findings，rc=0 |
| 索引登记 | `web-intel-harvest`、`web-intel-launchd` 入 task-index ⇒ `nt_find.py --audit` 109 tasks 全过 |

## 4. 正在改的文件（关键！逐个列）

本会话**只碰这些**（其余 182 处未提交是他窗，未动）：

| 文件 | 状态 |
|---|---|
| `plugins/scripts/ops/nt_web_intel_harvest.py` | 重写网络层/预算/桥接/deadline + S8–S11 自证（未提交） |
| `Makefile` | 新增 `install-web-intel-launchd` / `uninstall-web-intel-launchd` + `.PHONY`（改前 `git status` 干净） |
| `plugins/skills/dev-tools/web-intel-harvest/SKILL.md`、`.../com.neotrix.web-intel.plist.in` | 新建（未跟踪） |
| `plugins/skills/index.json`、`.neotrix/task-index.json`、`config/capability_systems.toml` | 追加条目 |
| `plugins/scripts/ops/rg_reliable.py` | 承上一窗（argv `--glob` 展开 + git grep `-E`，9/9 自证） |
| `.neotrix/harness/runs/web-intelligence-2026-10-29/**`、`.neotrix/harness/abandoned/**` | 新 run 与采纳件 |
| `plugins/scripts/ops/nt_feedline_liveness.py` | **新建**门（只读巡检，自证 15 态） |
| `docs/sessions/OPEN-DEFECTS.md` | 新增 **N5** 行 + 三处计数同步（23→24 条 / 仍开 2→3 / 待处理 2→3） |
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_ingestion.rs` | 试改后**已完整回退**（`cmp` 与 HEAD 逐字节相同）⇒ 净改动为零 |

⚠️ **`categories.<cat>.skills` 的键必须是裸名**（`web-intel-harvest`），不是 `dev-tools/web-intel-harvest`：
`skill_loader.rs` 的 `list_skills` 用 `format!("{cat}/{name}")` 组键 ⇒ 带斜杠会查成 `dev-tools/dev-tools/...` 而**静默查不到**。我首版就踩了，已修并复核。

## 5. 下一步（按优先级）

1. **P2 仍需 PoW 黄金向量**（≥3 份真实 challenge + 对应 nonce）与 token/cookie —— 只能由本人在浏览器抽取，agent 不可代取。拿到后 `nt_web_pow` 才能开写（无向量即写 = 结构上不可能失败的桩）。
2. `--all-topics` 一次约 **240s / 446 仓**，仍在**同一小时**内吃满 search 桶的风险：若要天天全量，考虑 `GITHUB_TOKEN`（5000/h）或减主题数。
3. `nt_ingest_loop.py` 目前不含 harvest 段（各段幂等、无叠跑风险）——若要统一退避/状态面，把它作为第五段接进 `builtin_stages`。
4. 182 处他窗未提交改动仍在主树（见 §8.2）——本窗按规不代提交。

## 6. 阻塞点

- P2 = PoW 黄金向量（用户侧，唯一硬阻塞，与前两窗同一条件）。

### 6.1 ⚠️ 归因纠正（义务 ④：原记录保留、就地更正）

**我在 §「下一步/队列消费」处写下的判断被实测推翻，原文不删，更正如下：**

- ❌ 原判：「队列 241 行暂存，等 daemon 下次启动后的 5 分钟 tick 消费 ⇒ 设计内行为，不是断点」。
- ✅ 实测：**这条链在本机上根本没有人消费**，且我搞混了两个不同的队列：
  1. `handle_crawl_queue`（300s）claim 的是 **KB 里的 crawl 表**
     （`store.claim_next_crawl_url()`），**不读** `~/.neotrix/crawl_queue.jsonl`；
     `handle_seed_crawl_queue`（86400s）只在**域数为 0** 时灌 5 条 Wikipedia 种子，也不读该文件。
  2. 真正读该 jsonl 的是 **`nt-crystal-smelter` / `nt-train-export --ingest`**
     （见 `plugins/scripts/ops/nt_feed_watch.py:27` 自述）。而：
     `target/release/` **无任何已构建 bin**、`which nt-train-export` 无、
     `crontab -l` 无 smelt/ingest/crawl 条目、`~/Library/LaunchAgents/` 无消费者 job。
- ⚠️ **这是既存缺陷，不是我引入的**：队列里 10-20/10-21 的 2 条 `douyin` 行
  至今 8 天未被消费（且其内容自带「取件时间 2026-10-20」可自证年龄）。
- 🔧 **「排空」不可用行数观测**：smelter 的 `ack()` 只记 seen、**不删源文件**
  （`nt_crystal_smelter.rs:415`「ack 只记 seen、不删源文件，不碰他窗正在写的队尾」）
  ⇒ 判据必须走 seen 集 / KB 节点增长，**行数不降是正常的**；
  我先前拿「241 行」当进度条本身也是错的度量。
- ➡️ 因此 P0 的验收口径修正为：harvest → `crawl_queue.jsonl` 的**写入契约**已实测通过
  （四键 schema、domain 正确、幂等只推本批）；**下游消费是独立的既存缺口**，
  归入 P2 之后的「喂料线最后一公里」（需构建并调度 smelter，属新工作项，非本窗已完成项）。

## 7. 给接手会话的话

- **调度类改动的验收必须在守护进程语境里跑**（`kickstart` + 看 `last exit code`），在我自己的 shell 里跑通什么都证明不了。见 `docs/plans/2026-10-29-self-gen-capability-audit.md` §「P0」。
- 退出码⛔别接管道读（LESSONS L11 本会话又撞两次：`| tail` 把 timeout 的 rc 洗成 0）。
- `library/` 是**每个 run 各自一份**，跨域检索靠 `publish` 进 KB，不靠目录。
- 黑名单门 `nt_absorb_denylist.py` 已用毒样本验过**会真的开火**（rc=1，poison+noise 各 1），它的绿是有效绿。

## 7.5 追加（同日第二轮：最后一公里查出既存缺陷 + 新门）

**推翻了本文件 §6.1 之前的一处判断**（「等 daemon 5 分钟 tick 消费」）：实测**没有**任何
东西消费 `crawl_queue.jsonl`，并且找到**两处**消费方的共同缺陷。

### 新门：`plugins/scripts/ops/nt_feedline_liveness.py`（只读巡检，verdict=RED rc=1）

四查，A 为主判据（确定性、不碰 7GB KB）：

| 查 | 本窗实测 |
|---|---|
| A 窗口饥饿 | 241 行 → **141 行永久读不到**（消费方 `nt_ingestion.rs:134` 与 `nt_cross_source.rs:238` 各写一份 `.take(100)` 读**队首**，且**不删不轮转**） |
| B 消费者 | `runnable=[]`（无已构建 bin），`launchd_producer=True` 但 `*_consumer=False` |
| C 上游 | `usable=True`（P0 自己没问题） |
| D 落库覆盖 | 0% —— **只作辅助**，见下 |

自证 `--selftest` **15 态全对**，含两道关键锁：
- **S6/S6b 双向**：探针不可信 ⇒ 覆盖 0 **禁止**判红；探针可信 ⇒ 覆盖 0 **必须**判红。
- **S3c/S3d/S3e 假绿锁**：`launchd_producer`（P0 那条生产者 job）**不得**冒充消费者调度。
  ⇒ 这是我首版真实写出的错（首版查 `com.neotrix.web-intel` 是否存在就算 scheduled）。

### ⚠️ 本窗自我证伪的一次「铁证」（写进 D 的设计约束）

首版拿 `nodes.url` 精确匹配算覆盖率，实跑 0/240，被我当成「没消费的铁证」。
对照实验推翻：**拿 2026-09-24 已确认消费过的批次**（`crawl_queue.jsonl.consumed-hfpipe`，
2031 个 URL）跑同一条 SQL ⇒ **同样 0/2031**。真因（读码定论）：消费方写的是
`remember("[url] title")` —— URL 进**记忆正文**，从不写 `nodes.url`
（`nodes.url` 只有 KB 导入路径写）。⇒ **一个永远不会变绿的指标当门 = 下一个 agent 会去「修」本来正确的代码**。

### ⚠️ 刻意**没有**做的两处过度声明（已写进 OPEN-DEFECTS N5）

1. ❌「记忆无界膨胀」——重复读队首确实发生，但 `cocoons.rs:336-348` 有**按内容的第二道去重闸**
   （明文刻意不用 u64 指纹、`HashSet<&str>` 按 Eq 复核），且 `crystal_state.json` 字段里**无** `memories`
   ⇒ 持久层不累积。真实代价 = 每轮重复解析 + 情感聚合浪费 + `count` 虚报摄入条数。
2. ❌ 直接改 Rust 修 N5 —— 我试过一版 `remember_with_key` 接线，**自查后主动回退**
   （`cmp` 验回退后与 HEAD **逐字节相同**）。两个理由：
   ① 注释里我写了「每 60s tick 重复写」—— **未证**（`full_refine` 由 `nt-train-export` 驱动，无 60s 证据）；
   ② 同目录 7 个 `.rs` 是他窗在途脏改，且本窗复核期间**又冒出新文件**
     （`nt_crystal_core/plugins/nt_ilang_gate.rs`，mtime 11:51 晚于本窗首查）⇒ 目录正被并发写；
     此时起 `cargo check` 会把别人的编译错算到本窗头上。
     旁证：`check-gate-satisfiable.sh` 自己在脏树下**拒绝执行**（rc=4，「工作树不干净」）
     ⇒ 本仓的门设计上就不承认「脏树上的构建结论」可归因。
     ⚠️ 计数口径记清楚：`find -mmin -12` 里含 `nt_ingestion.rs` 本身（11:41 = **我自己**编辑后回退的时间戳），
     他窗活跃文件是 `execution.rs`/`core.rs`/`nt_ilang_gate.rs`/`nt_llama.rs`/`neotrix-types/*`，
     ⛔ 别把他窗活动与自己写过的时间戳混成一数。

### 待办补登（下一窗按此顺序做）

- **N5 修法**（`docs/sessions/OPEN-DEFECTS.md` N5 行已写全判据）：仓内原语已备
  （`consciousness.rs:507 remember_with_key` 自述「摄入幂等的唯一入口」、
  `nt_essence.rs:223 content_fingerprint` 注释明说不用 `DefaultHasher` 因跨进程不稳定），
  **缺的是游标推进**（记 offset/行数）+ 重复读不重复计 `count`。⛔ 别在共享脏树上起 cargo，
  先等 `nt_crystal_core/` 那 7 个在途文件落定。
- **门登记**（本次刻意没写，避免夹带）：`plugins/scripts/gate-registry.tsv` 末行正被他窗改写，
  追加会随 `--only` 取工作树内容把他们的改动一起带走。等该文件干净时追加这一行（制表符分隔 5 列）：

```
plugins/scripts/ops/nt_feedline_liveness.py	injectable	python3 {GATE} --selftest	3	判据：队尾饿死/消费者缺位/上游产残三类红必须各自见红；注入探针=把队列截短到窗口内 + 造一个可执行消费者；假绿锁=生产者调度不得冒充消费者调度（S3c/S3e）；自证 15 态
```

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 尾部输出：

```
[worktree-gate] ℹ️  **主树**：182 处未提交 | target 14311M（只报告，不影响退出码）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
```

本会话**未新建任何 worktree** ⇒ 无 prune 义务；rc=0。

### 8.2 未提交改动的去向

§4 所列 9 项均为**本会话产出，去向：待提交**（下一窗按 `nt_commit_safe.sh --declared` 流程提交；本窗不代提交他窗的 182 处）。
`.neotrix/harness/runs/web-intelligence-2026-10-29.unverified-restart` → 移入 `.neotrix/harness/abandoned/`（含 README 说明为何废：其 `base0` 在任何探针跑出来之前就记了 ⇒ 账本无对应执行，宁可重开不补数字）。

### 8.3 门状态（本会话末尾实测，全部带 rc）

| 门 | 结果 |
|---|---|
| `nt_web_intel_harvest.py --selftest` | rc=0，18/18 |
| `rg_reliable.py --selftest` | rc=0，9/9 |
| `nt_harness.py --selftest` | rc=0，53/53 |
| `nt_harness.py audit --root . --strict --require-run` | rc=0，runs 3 / completed 3 / adopted 2 域 / failures 0 |
| `check-skill-gate.sh` | rc=0，63 skills 三段式完整，0 findings |
| `nt_find.py --audit` | 109 tasks，全部工具路径存在 |
| `nt_absorption_evidence_gate.py --dir docs/architecture/absorption` | 290 份，新增违规 0 |
| `nt_worktree_gate.sh check` | rc=0，worktree 0 |
| `nt_feedline_liveness.py --selftest` | rc=0，15/15（S6/S6b 探针双向锁 + S3c/d/e 假绿锁）|
| `nt_feedline_liveness.py`（实跑）| rc=1 verdict=RED：A 饿死 141 行 + B 无消费者 ⇒ **既存缺陷，已登记 N5**（⛔ 本窗不顺手修，理由见 §7.5）|
| `check-capability-scripts.sh nt_feedline_liveness.py` | rc=0 PASS（单文件契约 C1–C4）|
| launchd 实跑 | `last exit code = 0`，daily-intel 由守护进程写出（usable=true） |
| `cargo` 相关 | 本会话**未改 `.rs`** ⇒ 未跑 `cargo xl`；`nt_lock_audit.py` 无新增改动可沿用旧记录（⚠️ 仅因未动 Rust，非跳过） |

### 8.4 归因纠正（义务 ④）

本会话内我先后给出并被**自己实测推翻**的判断，原记录保留、在此更正：

1. 「P0 已验证」——错。shell 内跑通不代表 launchd 语境可用（TCC EPERM，exit 2）。已改为守护进程语境验收。
2. 「S9b 预算未生效」——门是对的、夹具错了（静态 `remaining=9` 永远灌不满服务端权威重算）。改递减夹具后 rc=0。
3. 「S10c crate 缺 url 会产出行」——死态选错分支：crate/github 的 url 由 name 合成，恒可得；只有 paper 会缺。改测 paper 一路，并补 S10d 反向断言（不得把合法合成判空）。
4. 「`categories...skills` 用 `dev-tools/web-intel-harvest` 作键」——与 `skill_loader.rs` 组键方式冲突，会静默查不到。已改裸名并复核。
## 第 3 个 feedline-metric-trap 循环

- 跑完 3 个 session（inv0、dom0、combo0）
- select→adopt→scan→verify→audit→publish 全绿
- 最终已同步跨域（NT-WORLD）经验
- harness 账本见 .neotrix/harness/runs/feedline-metric-trap-2026-10-29/ledger.jsonl
- session 节点合规，全部在 ledger

