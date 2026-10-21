# INGEST-SCHEDULER —— 持续摄入的统一调度面（2026-10-21）

> 对应 TODO：`nt-ingest-scheduler`（持续摄入缺统一调度面 · 心跳/抓取/摘要三套节奏互不统一）。
> 实现：`plugins/scripts/ops/nt_ingest_loop.py`（**新建**，stdlib-only，**不新增 `[[bin]]`**）。
> 依据：`ADR-RUST-PYTHON-SEAM` §3.2（能力脚本走 Python stdlib）· `BLOCKERS-2026-10-20.md` §3 三段式落地图。

---

## 0. 一句话

> **本脚本不重写任何一段，只做调度面**：按固定顺序调用**既有**入口、给每段**独立**的失败退避、
> 把失败抬到**一个**可观测面（退出码 + 状态文件 + JSONL 日志）。

**它自己一行摄入队列都不写** ⇒ 幂等责任仍在既有脚本的内容指纹里，调度面只负责
「调谁、何时调、失败了怎么办」。

---

## 1. 现状证据（为什么要这个面）

TODO 原始证据（2026-10-21）：

| 既有入口 | 节奏归属 | 幂等 | 失败可见性 |
|---|---|---|---|
| `nt-train-export --heartbeat` | 注释写「建议 cron/launchd」，但**没有**统一的调度面 | 只读，不落盘 ⇒ 无需 | 只在自己 stdout |
| `nt_feed_watch.py --watch` | **自带**轮询（自己 sleep、自己定节奏） | `feed_seen.json`（guid/link/title） | 自己 stderr + 退出码 |
| `nt_douyin_capture.py` + `nt_video_digest.py` | **一次性**（谁调用谁决定节奏） | `video_digest_seen.json`（size+mtime_ns） | 自己 stderr + 退出码 |
| `nt-train-export --essence` | 一次性 | 晶体内部内容派生 id | 自己 stderr + 退出码 |

⇒ 三套节奏互不统一、**没有统一退避**、**没有统一幂等契约**、
「某段长期坏了」这件事**没有任何一个地方看得见**。

---

## 2. 四段怎么串（谁调谁 · 顺序 · 幂等键）

```
                      nt_ingest_loop.py（调度面·只调不写队列）
                                     │
        ┌────────────┬───────────────┼───────────────┬────────────────┐
        ▼            ▼               ▼               ▼                ▼
   ① heartbeat   ② feed          ③ digest       ④ essence      （⑤ 可选）
   只读巡检       RSS 拉取        摘要摄入        精华摄入        队列→晶体
   nt-train-      nt_feed_watch   nt_video_       nt-train-       nt-train-
   export         .py             digest.py       export          export
   --heartbeat    --source URL    --from-dir DIR  --essence FILE  --ingest Q
        │            │               │               │                │
     不落盘      feed_seen.json  video_digest_    晶体 cocoons      晶体 cocoons
     （无需）     guid/link/title  seen.json      （内容派生 id）   （id+内容哈希）
                 ⇒ crawl_queue.jsonl（追加行）
```

**顺序固定**：`heartbeat → feed → digest → essence`。
一段失败**不掀翻**后面的段（每段独立执行、独立记状态、独立退避）。

| 段 | 入口 | 幂等键（**内容指纹**） | 落在哪 | 产物 |
|---|---|---|---|---|
| ① 心跳巡检 | `nt-train-export --heartbeat` | 无（**只读**，不落盘 ⇒ 无可重复副作用） | — | 状态 JSON（stdout） |
| ② RSS 拉取 | `nt_feed_watch.py --source <url>` | 条目 `guid` / `link` / `title` | `~/.neotrix/feed_seen.json` | `~/.neotrix/crawl_queue.jsonl` |
| ③ 摘要摄入 | `nt_video_digest.py --from-dir <dir>` | 文件 `size + mtime_ns`（或 `--fingerprint sha256` ⇒ 内容摘要前 8 位） | `~/.neotrix/video_digest_seen.json` | `~/.neotrix/crawl_queue.jsonl` |
| ④ 精华摄入 | `nt-train-export --essence <file>` | 内容派生 id（`sha256(title + mechanism)` ⇒ `E-xxxxxxxxxx`） | 晶体 cocoons 内部 | 晶体记忆 |

**一个 feed URL = 一段** ⇒ 单个源坏掉时**只有它**退避，别的源照跑。

---

## 3. 幂等口径（内容指纹，**不靠时间戳**）

> ⚠️ **时间戳只出现在「调度」里，不出现在「幂等」里**。
>
> 退避需要墙钟（下次何时可重试），但它决定的是**何时再问一次**，
> 不是**要不要摄入** ⇒ 「这段内容摄入过没有」一律问**内容指纹**。

- **调度面自己**：只写 3 个文件 —— 状态文件（调度元数据）、JSONL 日志、锁文件。
  **一行摄入队列都不写**，也**不改**任何段的 seen 文件 ⇒ 调度面本身不制造重复。
- **各段的幂等**：全部落在既有脚本的 seen 文件 / 晶体内部（见 §2 表）。

**⚠️ 诚实边界**：③ 摘要摄入段的指纹沿用 `nt_video_digest` 的**既有默认**
（`size + mtime_ns`）⇒ **含一个时间戳分量**：文件内容没变、但 mtime 变了（`touch`、
复制覆盖、同步工具改时间戳）⇒ 会被**重新摄入一次**。
纯内容口径是 `--fingerprint sha256`（内容摘要前 8 位，只认内容；代价是慢），
调度面用 `--digest-fingerprint sha256` 切换。
**这一段做不到"零时间戳"而保持既有速度** —— 是取舍，不是 bug（见 §9.1）。

---

## 4. 退避口径

| 项 | 值 | 位置 |
|---|---|---|
| 初始间隔 | **60s** | `--base-delay` |
| 倍率 | **×2** | `--factor` |
| 上限 | **3600s**（1h） | `--max-delay` |
| 单段超时 | 900s（精华段 1800s） | `--timeout` / manifest `timeout` |
| 状态落点 | `~/.neotrix/ingest_scheduler_state.json` | 每段一项 |
| 日志落点 | `~/.neotrix/ingest_scheduler.log`（JSONL，超 2MB 轮转 `.1`） | 每次段结果一行 |
| 锁 | `~/.neotrix/ingest_scheduler.lock`（O_EXCL；持有进程已死或超龄 ⇒ 接管） | 防 cron 叠跑 |

**公式**：`delay = min(max_delay, base × factor^(连续失败次数-1))`
⇒ 第 1 次失败 60s、第 2 次 120s、第 3 次 240s … 封顶 3600s。

**退避期内的段**：本轮**不执行**（省一次网络/风控），但
`status` 记为 `backoff`（**不是** `ok`）⇒ 失败**不被掩盖**。
成功一次即 `consecutive_failures` 归零、`next_retry_at` 清空。

**段状态四态**（互斥）：

| 状态 | 含义 | 算失败？ |
|---|---|---|
| `ok` | 本轮执行成功 | 否 |
| `failed` | 本轮执行失败（非 0 退出码 / 超时 / 起不来） | **是** |
| `backoff` | 本轮**没执行**（上次失败的退避期没到） | **是**（失败仍在） |
| `disabled` | 没配置（找不到二进制 / 没给源列表） | 否（但**记原因**，可见） |

---

## 5. 失败可观测（三个面同时可见）

**① 退出码**（与 `nt_video_digest` / `nt_feed_watch` 同一套口径）

| rc | 含义 |
|---|---|
| `0` | 全部健康（无 `failed`、无 `backoff`） |
| `1` | **全部**不健康（所有已配置段都 `failed`/`backoff`） |
| `2` | **部分**不健康 |
| `3` | 用法错 / 没有可跑的段 |

⇒ cron / launchd 只看 rc 就知道"有事发生"；**退避中的源仍报非 0**（失败不消失）。

**② 状态文件**（`~/.neotrix/ingest_scheduler_state.json`）每段记：
`status` / `last_rc` / `last_error`（子进程 stderr 尾部，截 600 字）/
`consecutive_failures` / `backoff_sec` / `next_retry_at` / `runs` / `ok_runs` / `fail_runs` /
`skipped_by_backoff`。

**③ JSONL 日志**（`~/.neotrix/ingest_scheduler.log`）：
`stage_result`（ok/failed，带 rc/error/退避）/ `stage_backoff` / `run_summary` / `run_skipped_locked`。

**④ stderr 一行一段**：`OK` / `FAIL（退避 60s，下次可重试 …）` / `BACKOFF（退避中，下次可重试 …）` / `SKIP（原因）`。

**运维出口**：`--list`（看每段上次状态）、`--dry-run`（看将要跑什么）、
`--reset-backoff <段名>`（清退避，源修好后立刻重试）。

---

## 6. 用法

### 6.1 最小（只有心跳段）

```sh
python3 plugins/scripts/ops/nt_ingest_loop.py
```

### 6.2 完整四段

```sh
python3 plugins/scripts/ops/nt_ingest_loop.py \
    --feeds ~/.neotrix/feeds.txt \
    --digest-dir ~/资料 \
    --essence-file ~/.neotrix/essence.jsonl
```

* `--feeds` 文件：每行一个 URL，`#` 开头为注释（口径同 `nt_feed_watch --sources`）。
* `--digest-dir`：递归扫描本地媒体（ffmpeg + ASR ⇒ 需 `ffmpeg` 与 ASR 引擎）。
* `--essence-file`：精华 JSONL（`NtEssence` 契约：机制 + 引句 + 出处 + 情感 + S/D）。

### 6.3 其它

```sh
--list                          # 只列段与上次状态
--dry-run                       # 只解析并打印将要执行什么
--only feed:                    # 只跑某段（名字精确或前缀）
--manifest FILE.json            # 自定义段清单（见下）
--digest-fingerprint sha256     # 摘要段换纯内容指纹
--base-delay/--factor/--max-delay/--timeout
--reset-backoff feed:xxx        # 清退避
--selftest                      # 合成夹具自检（死/活两态）
```

**manifest 格式**（JSON；同名段覆盖内置段；`cmd` 支持 `{repo}` / `{home}` / `{state_dir}` 占位符）：

```json
{
  "version": 1,
  "stages": [
    {"name": "ingest:queue", "kind": "custom", "timeout": 1800,
     "cmd": ["{repo}/target/release/nt-train-export", "--ingest", "{home}/.neotrix/crawl_queue.jsonl"]}
  ]
}
```

---

## 7. launchd / crontab 样例（**只写文档，不装到本机**）

### 7.1 crontab（一行）

```cron
*/30 * * * * /usr/bin/python3 /Users/neo/Downloads/neotrix/plugins/scripts/ops/nt_ingest_loop.py --feeds /Users/neo/.neotrix/feeds.txt --digest-dir /Users/neo/资料 --essence-file /Users/neo/.neotrix/essence.jsonl >> /Users/neo/.neotrix/ingest_cron.log 2>&1
```

### 7.2 launchd

launchd **必须**是一个 plist 文件（这是 launchd 的硬性要求，不是偷懒）：

```xml
<!-- ~/Library/LaunchAgents/com.neotrix.ingest.plist（样例，不安装） -->
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.neotrix.ingest</string>
  <key>ProgramArguments</key>
  <array>
    <string>/usr/bin/python3</string>
    <string>/Users/neo/Downloads/neotrix/plugins/scripts/ops/nt_ingest_loop.py</string>
    <string>--feeds</string><string>/Users/neo/.neotrix/feeds.txt</string>
    <string>--digest-dir</string><string>/Users/neo/资料</string>
    <string>--essence-file</string><string>/Users/neo/.neotrix/essence.jsonl</string>
  </array>
  <key>StartInterval</key><integer>1800</integer>
  <key>StandardOutPath</key><string>/Users/neo/.neotrix/ingest_launchd.log</string>
  <key>StandardErrorPath</key><string>/Users/neo/.neotrix/ingest_launchd.log</string>
</dict></plist>
```

安装（**本窗不执行**）：

```sh
cp com.neotrix.ingest.plist ~/Library/LaunchAgents/ && launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.neotrix.ingest.plist
```

### 7.3 间隔怎么选（实测依据）

* `--heartbeat` 要把整份 `~/.neotrix/crystal_core/cocoons.json` 读进内存
  ⇒ **本机实测 4.1s**（220MB 库）⇒ **别每 5 分钟跑**；30 分钟起步。
* 精华段会**重写**整份 cocoons.json（同上量级）⇒ 与心跳段**错开**（或用 manifest 分两个 plist）。
* 退避上限 1h ⇒ 调度间隔 **< 1h** 才能保证"坏源每小时至少重试一次"。

---

## 8. 实测输出（2026-10-21，本机）

> 环境：真实四入口（`nt_feed_watch.py` / `nt_video_digest.py` / `target/debug/nt-train-export`），
> `HOME` 指到沙箱目录，RSS 源用本地 `file://` feed（不联网），
> 摘要段用 ffmpeg 合成 3s 测试片 + 既有 `$NT_ASR_CMD` 注入口喂假转写（**不改任何仓内文件**）。

### 8.1 验收 1：连跑 3 轮 ⇒ 队列不增长

```
############ 验收 1：连跑 3 轮（全部源健康）############
──────── 第 1 轮 ────────
[nt-ingest-loop] OK   heartbeat（0.012s）
[nt-ingest-loop] OK   feed:local-25574f31（0.125s）
[nt-ingest-loop] OK   digest（0.656s）
[nt-ingest-loop] OK   essence（0.011s）
[nt-ingest-loop] 共 4 段｜成功 4｜失败 0｜退避中 0｜未配置 0｜退出码 0
第 1 轮 rc=0｜队列行数=       3
──────── 第 2 轮 ────────
[nt-ingest-loop] OK   heartbeat（0.012s）
[nt-ingest-loop] OK   feed:local-25574f31（0.128s）
[nt-ingest-loop] OK   digest（0.125s）
[nt-ingest-loop] OK   essence（0.015s）
[nt-ingest-loop] 共 4 段｜成功 4｜失败 0｜退避中 0｜未配置 0｜退出码 0
第 2 轮 rc=0｜队列行数=       3
──────── 第 3 轮 ────────
[nt-ingest-loop] OK   heartbeat（0.012s）
[nt-ingest-loop] OK   feed:local-25574f31（0.123s）
[nt-ingest-loop] OK   digest（0.131s）
[nt-ingest-loop] OK   essence（0.014s）
[nt-ingest-loop] 共 4 段｜成功 4｜失败 0｜退避中 0｜未配置 0｜退出码 0
第 3 轮 rc=0｜队列行数=       3
```

队列内容（**3 行、3 个唯一 URL** ⇒ 无重复）：

```
行数: 3
唯一 URL 数: 3
   https://example.com/a
   https://example.com/b
   file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/media/clip.mp4
```

seen 文件（**内容指纹**，不是时间戳）：

```
--- feed_seen.json ---   {"seen": ["urn:acc:1", "urn:acc:2"]}
--- video_digest_seen.json --- {"seen": ["size:42265:mtime:1792553427267806783"], "updated_at": "2026-10-21T03:30:29Z"}
```

### 8.2 验收 2：人为让一个源失败 ⇒ 该源退避、其它源不受影响、失败可观测

失败注入：第二个 feed 段指向**不存在的** feed 文件（`file://…/src/NOPE.xml`）⇒ 拉取必失败。

```
──────── 第 1 轮 ────────
[nt-ingest-loop] OK   heartbeat（0.013s）
[nt-ingest-loop] OK   feed:local-25574f31（0.132s）
[nt-ingest-loop] FAIL feed:local-2495ab28：退出码 1：[nt-feed-watch] FAIL file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: 网络错误 @ file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: [Errno 2] No such file or directory: '/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml'
[nt-feed-watch] sources=1 ok=0 failed=1 new=0 dup=0（退避 60s，下次可重试 2026-10-21T03:31:29Z）
[nt-ingest-loop] OK   digest（0.128s）
[nt-ingest-loop] OK   essence（0.012s）
[nt-ingest-loop] 共 5 段｜成功 4｜失败 1｜退避中 0｜未配置 0｜退出码 2
[nt-ingest-loop] 不健康: feed:local-2495ab28（failed）退出码 1：[nt-feed-watch] FAIL file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: 网络错误 @ file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: [Errno 2] No such file or directory: '/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml'
[nt-feed-watch] sources=1 ok=0 failed=1 new=0 dup=0
第 1 轮 rc=2｜队列行数=       3
──────── 第 2 轮 ────────
[nt-ingest-loop] OK   heartbeat（0.013s）
[nt-ingest-loop] OK   feed:local-25574f31（0.131s）
[nt-ingest-loop] BACKOFF feed:local-2495ab28（退避中，下次可重试: 2026-10-21T03:31:29Z）
[nt-ingest-loop] OK   digest（0.078s）
[nt-ingest-loop] OK   essence（0.012s）
[nt-ingest-loop] 共 5 段｜成功 4｜失败 0｜退避中 1｜未配置 0｜退出码 2
[nt-ingest-loop] 不健康: feed:local-2495ab28（backoff）退出码 1：[nt-feed-watch] FAIL file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: 网络错误 @ file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: [Errno 2] No such file or directory: '/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml'
[nt-feed-watch] sources=1 ok=0 failed=1 new=0 dup=0
第 2 轮 rc=2｜队列行数=       3
```

**退避间隔怎么体现**（状态文件，坏源那一项）：

```json
{
  "feed:local-2495ab28": {
    "status": "backoff",
    "last_rc": 1,
    "last_failed_at": "2026-10-21T03:30:29Z",
    "last_duration_sec": 0.132,
    "consecutive_failures": 1,
    "backoff_sec": 60.0,
    "next_retry_at": "2026-10-21T03:31:29Z",
    "next_retry_epoch": 1792553489.256906,
    "last_error": "退出码 1：[nt-feed-watch] FAIL file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: 网络错误 @ file:///private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml: [Errno 2] No such file or directory: '/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/ingest-acc.epWo/src/NOPE.xml'\n[nt-feed-watch] sources=1 ok=0 failed=1 new=0 dup=0",
    "runs": 1,
    "ok_runs": 0,
    "fail_runs": 1,
    "last_seen_at": "2026-10-21T03:30:29Z",
    "skipped_by_backoff": 1
  }
}
```

**失败可观测的形态**：① 退出码 `2`（部分不健康）；② 状态文件 `status/backoff` +
`last_error` + `next_retry_at`；③ 日志两行 ——
`stage_result(status=failed, rc=1, backoff_sec=60.0, next_retry_at=…)` 与
`stage_backoff(next_retry_at=…)`；④ stderr 的 `FAIL` / `BACKOFF` 行。

**其它源不受影响**：`heartbeat` / 好 feed / `digest` / `essence` 四段在两轮里**全部 `OK`**，
`runs` 计数逐轮递增（1→2→3→4→5），队列行数**恒为 3**。

**只有坏源时**（退出码 1 = 全不健康；注意退避已**跨轮次**升到 120s）：

```
[nt-ingest-loop] FAIL feed:local-2495ab28：退出码 1：[nt-feed-watch] FAIL file:///…/src/NOPE.xml: 网络错误 @ file:///…/src/NOPE.xml: [Errno 2] No such file or directory: '/…/src/NOPE.xml'
（退避 120s，下次可重试 2026-10-21T03:36:14Z）
[nt-ingest-loop] 共 1 段｜成功 0｜失败 1｜退避中 0｜未配置 0｜退出码 1
rc=1
```

### 8.3 自检（合成夹具；死/活两态 + 变异探针）

```
=== nt_ingest_loop --selftest ===
  [PASS] 活态：两段都成功 ⇒ rc=0 且连续失败归零
  [PASS] 失败态：一成一败 ⇒ rc=2，退避与错误都落盘，好源不受影响
  [PASS] 退避态：坏源被跳过不执行，好源照跑，退出码仍非 0
  [PASS] 恢复态：源恢复后状态回 ok、连续失败归零、rc 回 0
  [PASS] 幂等态：连跑 3 轮 ⇒ 队列行数不增（内容指纹口径）
  [PASS] 锁：同一时刻只允许一个调度面在跑
  [PASS] 变异探针：拆掉退避闸门 ⇒ 坏源被再次执行（证明闸门有效）
=== 7/7 通过 ===
```

> **变异探针**是关键的一条：把 `stage_is_in_backoff` 置空（拆掉退避闸门）后，
> 坏源**必须**被再次执行（`runs` 递增）⇒ 证明退避判据**真的在起作用**，
> 本自检不是"报 PASS 却结构上不可能失败"的假绿（守 `AGENTS.md`「新门必须先证明自己会失败」）。
> 探针在进程内做、**不落工作树**。

### 8.4 退避倍率的实测（自检 stderr 原文）

同一段连续失败 ⇒ 退避 60s ⇒ 120s（×2）；成功一次即归零：

```
[nt-ingest-loop] FAIL bad：退出码 3：boom（退避 60s，下次可重试 2026-10-21T03:35:23Z）
[nt-ingest-loop] FAIL bad：退出码 3：boom（退避 120s，下次可重试 2026-10-21T03:36:23Z）
```

（第一行 = 失败态场景；第二行 = 变异探针那一轮——闸门被拆掉 ⇒ 段被再次执行 ⇒
失败计数 +1 ⇒ 退避从 60s 涨到 120s。**这同时证明了两件事**：闸门有效、且退避随连续失败增长。）

---

## 9. 已知缺口与取舍（诚实清单）

1. **摘要段的指纹含 mtime**（既有 `nt_video_digest` 默认）⇒ 纯内容不变但 mtime 变 ⇒ 会重摄入一次。
   纯内容口径 = `--digest-fingerprint sha256`（慢）。
   **「既零时间戳又保持既有速度」做不到** —— 这是取舍，不是缺陷。
2. **抖音抓取段（`nt_douyin_capture.py`）没有接进链**：
   它要一个**外部浏览器执行器**（`--exec-cmd` + 真 Chrome + CDP），无人值守 cron 不可靠
   （反爬挑战、预热+重试、账号态）⇒ **这一段做不到"无人值守调度"**，
   要么人工触发、要么另立 ADR 级策略（浏览器自动化政策/账号隔离）。
   本窗**没有**把它硬塞进链里冒充"已覆盖"。
3. **精华没有自动生产者**：`--essence` 吃的 `essence.jsonl` 目前只有**人工/SIM 产出**
   （仓内无自动蒸馏器）⇒ 调度面只能**消费**已存在的文件，"自动摄入"的下半段仍缺。
4. **`nt_feed_watch.py --watch` 与本调度面不能同时开**：seen 文件是"读-改-写"，
   两个进程同时动 ⇒ 可能丢一条 seen ⇒ 重复摄入。**要用调度面就停掉 `--watch`**（或反过来）。
5. **`nt-train-export --essence` 在 `~/.neotrix/crystal_core/` 不存在时会 panic（rc=101）**：
   `CocoonStore::save()` 直接写 `cocoons.json.tmp` 而**不建父目录**（`neotrix-core/src/l5_cognition/nt_crystal_core/cocoons.rs`）
   ⇒ 调度面会把它记成 `failed` 并退避（可见），但**根因在 Rust 侧**，本窗**没改**（不在独占文件清单里）。
   运维绕过：先 `mkdir -p ~/.neotrix/crystal_core`。
6. **队列→晶体那一跳不在四段里**：`nt-train-export --ingest crawl_queue.jsonl`
   （本身幂等：id sync + 内容哈希）可用 manifest 作为**第 5 段**接上，本窗**未默认启用**。
7. **退避没有抖动**（jitter）⇒ 多个源同时坏 ⇒ 同时重试。刻意为之（确定性 ⇒ 可测），
   但真实环境里值得后续加。
8. **一轮只试一次**：重试发生在下一次 cron 触发（受退避门限），不是轮内重试。
9. **状态文件损坏 ⇒ 退避记忆全丢**（会告警）：失败的源会被立刻多试一次 ⇒ 不掩盖失败，但多打一次源。
10. **`--heartbeat` / 精华段都读整份 cocoons.json**（本机实测 4.1s / 220MB）⇒ 调度间隔别太密。
11. **本窗没改任何既有文件** ⇒ 各段的幂等口径**仍是它们各自的口径**（feed: guid/link/title；
    digest: size+mtime_ns；essence: 内容派生 id）。**统一口径**（例如全部内容哈希）需要动那三个既有文件
    ⇒ 超出独占清单，另行决定。
12. **索引未登记**：本文档**未**加进 `docs/architecture/misc/misc/README.md`（那是共享文件，别窗可能正在改）
    ⇒ 需要主代理在合适时机补一行。

---

## 10. 边界声明

- **不新增 `[[bin]]`**（ADR-RUST-PYTHON-SEAM §3.2）：本窗只加了一个 Python 能力脚本。
- **不碰**：`neotrix-core/src/**`、`crates/**`、其它 `plugins/scripts/ops/*.py`、`config/**`、`.neotrix/**`、`TODO.yml`。
- 本窗**未** `git add` / `git commit` / `git checkout --`（提交由主代理统一做）。
- 本窗**未**在本机安装 launchd / crontab（§7 只进文档）。
