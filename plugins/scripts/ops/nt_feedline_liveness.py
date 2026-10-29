#!/usr/bin/env python3
"""nt_feedline_liveness.py —— 喂料线是否真被消费：窗口饥饿 + 消费者 + 上游产出（只读巡检 + 门）。

## 为什么需要它（2026-10-29 实测）

P0 已把情报写进 `~/.neotrix/crawl_queue.jsonl`（四键 schema、domain 正确、只推本批），
但「队列里有多少行」**不是**进度：消费方 `nt-crystal-smelter` 的 `ack()` 只记 seen、
**不删源文件**（neotrix-core/src/bin/nt_crystal_smelter.rs:415）。该问的是：
**队列里的 URL 有没有变成 KB 节点**。

实测四件事一起看才成立：
- `crawl_queue.jsonl` 240 个唯一 URL；
- `select count(*) from nodes where url in (那 240 个)` ⇒ **0**；
- KB 里 `crawl_queue` **表** 104 行全 `status='done'` —— 那是 `handle_seed_crawl_queue`
  的 Wikipedia 种子路径，与 jsonl 无关（两回事）；
- `~/.local/bin/neotrix --help` **无** ingest/smelt/crawl 子命令；`crontab` /
  `LaunchAgents` 无任何消费者 job；`target/release/` 无已构建 smelter。

⇒ 「写队列」≠「队列被消费」。此前我在交接件里把前者当成后者，已就地更正
（docs/sessions/2026-10/handoff-web-intel-feedline-2026-10-29.md §6.1）。

## 四查（A 是主判据；D 刻意是「尽力而为」）

| 查 | 判据 | 红/不可信意味着 |
|---|---|---|
| A 窗口饥饿 | 消费方每次只读**队首 100 行**且**不删不轮转** ⇒ 第 101 行起永久饿死 | 队列越写越长，尾部永不被读到 ⇒ 喂料线名存实亡 |
| B 消费者存在 | 有无可执行消费者（`nt-crystal-smelter` / `nt-train-export`）+ 有无被调度（cron / launchd） | 没人跑 ⇒ A 必红且无解 |
| C 上游产出 | 当日 `daily-intel-*.json` 的 `usable` | 上游产残 ⇒ 下游为 0 不记在下游账上 |
| D 落库覆盖 | 尽力探测「队列 URL 是否已进 KB」。**探测不成则判「不可信」，绝不判 0%** | —— |

⭐ **为什么 D 不是主判据（本门自己踩出来的）**：首版拿 `nodes.url` 精确匹配算覆盖率，
实跑 **0/240 = 0%**，看着像「铁证没消费」。但对照实验把它证伪了：
拿 **2026-09-24 已确认被消费过**的批次（`crawl_queue.jsonl.consumed-hfpipe`，2031 个 URL）
去跑同一条 SQL ⇒ **同样 0/2031**。⇒ 「0%」是**观测量错**，不是「没消费」。
真因（读码定论，非猜测）：消费方 `nt_ingestion.rs:142` 写的是
`remember("[<url>] <title>")` —— **URL 进的是记忆正文，从不写 `nodes.url`**。
⇒ 一个「永远不会变绿」的指标当门 = 下一个 agent 会去「修」本来正确的代码。
D 保留为**辅助**，且必须先过对照探针才允许下结论。

⭐ **对照探针的理由（首版踩坑后保留）**：本仓记过「`rg` 在重 I/O 下静默返回 0，据此写的
否定断言后被证伪」（R-GRAN）。sqlite 也会因表/列/模式不对返回 0 行，而 0 行会被读成
「没人消费」。⇒ 探针不可信时，D 的 0 一律记「不可信」，不记「零消费」。
（`--selftest` 的 S6/S6b 双向锁：探针不可信 ⇒ 覆盖 0 **禁止**判红；探针可信 ⇒ 覆盖 0 **必须**判红。）

## 用法

    python3 plugins/scripts/ops/nt_feedline_liveness.py
    python3 plugins/scripts/ops/nt_feedline_liveness.py --min-coverage 0.5 --json
    python3 plugins/scripts/ops/nt_feedline_liveness.py --selftest

退出码：0 全绿 / 1 有红 / 2 用法或输入不可读（判据没生效 ⇒ ⛔ 不许当绿）/ 3 自证未过。
只读：`mode=ro` 开 KB，不写库、不改队列、不建 worktree。
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sqlite3
import subprocess
import sys
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

QUEUE_DEFAULT = Path.home() / ".neotrix" / "crawl_queue.jsonl"
DB_DEFAULT = Path.home() / ".neotrix" / "knowledge.db"
DAILY_DIR_DEFAULT = Path.home() / ".neotrix" / "daily-intel"
JOB_LABEL = "com.neotrix.web-intel"
CONSUMER_BINS = ("nt-crystal-smelter", "nt-train-export")

#: 默认 0.0 = 只观测不判红。首版先量清基线，⛔ 不要造一个天生红的门
#: （陈旧/天生红的门会让下一个 agent 去「修」本来正确的代码）。
MIN_COVERAGE_DEFAULT = 0.0

#: 消费方每轮只读队首 N 行（真源：neotrix-core/src/l5_cognition/nt_crystal_core/
#: nt_ingestion.rs:134 `for line in content.lines().take(100)`），
#: 且该函数**不删文件、不轮转**（同文件 :67 的 remove_file 只服务 pending-absorb）。
#: ⇒ 第 N+1 行起永久读不到。命名成常量是为了让判据可被单测直接调用
#: （`starvation(rows, window)` 收显式参数，死/活两态都喂得进去，不必改文件）。
INGEST_WINDOW_LINES = 100


def read_queue_urls(path: Path) -> Tuple[List[str], int, Optional[str]]:
    """→ (唯一 url, 总行数, 错误)。坏行跳过但如实报数，不静默吞。"""
    if not path.is_file():
        return [], 0, "队列文件不存在: %s" % path
    urls: List[str] = []
    seen: set = set()
    total = 0
    for ln in path.read_text(encoding="utf-8", errors="replace").splitlines():
        ln = ln.strip()
        if not ln:
            continue
        total += 1
        try:
            rec = json.loads(ln)
        except json.JSONDecodeError:
            continue
        u = (rec.get("url") or "").strip() if isinstance(rec, dict) else ""
        if u and u not in seen:
            seen.add(u)
            urls.append(u)
    return urls, total, None


def coverage(conn: sqlite3.Connection, urls: Sequence[str], chunk: int = 400) -> Optional[int]:
    """队列 URL 命中 `nodes.url` 的去重条数。表/列不可用 ⇒ None（判据不可用，**不是 0**）。"""
    hit: set = set()
    for i in range(0, len(urls), chunk):
        part = urls[i:i + chunk]
        if not part:
            continue
        ph = ",".join("?" * len(part))
        try:
            rows = conn.execute("select distinct url from nodes where url in (%s)" % ph, part).fetchall()
        except sqlite3.Error:
            return None
        hit.update(r[0] for r in rows if r and r[0])
    return len(hit)


def control_probe(conn: sqlite3.Connection, urls: Sequence[str]) -> Dict[str, Any]:
    """证明「按 url 匹配」这个动作本身可判定，否则 coverage=0 没有意义。"""
    out: Dict[str, Any] = {"nonnull_url_rows": None, "sample_url": None,
                           "queue_hits_sample": None, "trusted": False, "why": ""}
    try:
        n = conn.execute("select count(*) from nodes where url is not null and url <> ''").fetchone()[0]
    except sqlite3.Error as e:
        out["why"] = "nodes.url 不可查（表/列不存在或库不可读）：%s ⇒ A 的 0 不可用" % e
        return out
    out["nonnull_url_rows"] = int(n)
    if urls:
        out["queue_hits_sample"] = coverage(conn, list(urls[:50]))
    if n > 0:
        try:
            row = conn.execute("select url from nodes where url is not null and url <> '' limit 1").fetchone()
            out["sample_url"] = row[0] if row else None
        except sqlite3.Error:
            out["sample_url"] = None
        out["trusted"] = True
        out["why"] = ("nodes 有 %d 行非空 url ⇒ SQL 形态本身可判定（仅证明没查错列/表，**不**证明语义契约成立：消费方把 URL 写进记忆正文而非 nodes.url）" % n)
    else:
        out["why"] = "nodes 无任何非空 url ⇒ 分不清「没消费」与「url 面本来就没填」，A=0 不作结论"
    return out


def starvation(rows: int, window: int = INGEST_WINDOW_LINES) -> Dict[str, Any]:
    """A：队尾是否已被窗口永久甩在后面（确定性，不碰 7GB 的 KB）。"""
    starved = max(0, rows - window)
    return {"rows": rows, "window": window, "starved_rows": starved,
            "ok": starved == 0,
            "note": ("队首 %d 行之外还有 %d 行读不到（消费方不轮转队列 ⇒ 永久饿死）"
                     % (window, starved)) if starved else "全部在窗口内"}


def consumer_ok(runnable: Sequence[str], scheduled: Dict[str, bool]) -> bool:
    """消费者的「在跑」判据（纯函数 ⇒ 可被 --selftest 打死/打活）。

    ⛔ `launchd_producer` 故意**不在**接受列表里：P0 那条 job 只负责写队列，
       拿它当「消费者被调度」= 本门首版的假绿形态（有二进制 + 只有生产者定时 ⇒ 判 ok）。
    """
    return bool(runnable) and bool(scheduled.get("cron_consumer")
                                   or scheduled.get("launchd_consumer"))


def consumer_presence() -> Dict[str, Any]:
    """有没有**可执行**的消费者 + 有没有**被调度去消费**。

    ⚠️ 生产者与消费者的调度必须分开算（2026-10-29 自查抓到的假绿）：
    首版 `scheduled["launchd"]` 查的是 `com.neotrix.web-intel`（=P0 **生产者**），
    于是「建好了 smelter 二进制但没人跑它」也会被算成 ok=True（生产者调度 = 消费者调度）。
    ⇒ 消费者的调度只看**真的会拉起消费者**的条目：crontab / LaunchAgents 里出现
      `crystal-smelter` / `nt-train-export` / `feed_watch` / `nt_ingest_loop` 才算。
    """
    bins: Dict[str, Optional[str]] = {}
    for cand in CONSUMER_BINS:
        found = shutil.which(cand)
        if not found:
            for rel in ("target/release/%s" % cand, "target/debug/%s" % cand):
                p = Path(rel)
                if p.exists() and os.access(str(p), os.X_OK):
                    found = str(p)
                    break
        bins[cand] = found
    consumer_keys = ("crystal-smelter", "crystal_smelter", "nt-train-export",
                     "feed_watch", "nt_ingest_loop")

    cron_hit = False
    try:
        r = subprocess.run(["crontab", "-l"], capture_output=True, text=True, timeout=15)
        blob = (r.stdout or "") + (r.stderr or "")
        cron_hit = any(k in blob for k in consumer_keys)
    except Exception:
        cron_hit = False

    launchd_consumer = False
    launchd_producer = False
    la = Path.home() / "Library" / "LaunchAgents"
    try:
        if la.is_dir():
            for plist in sorted(la.glob("*.plist")):
                try:
                    txt = plist.read_text(encoding="utf-8", errors="replace")
                except OSError:
                    continue
                if any(k in txt for k in consumer_keys):
                    launchd_consumer = True
                if JOB_LABEL in plist.name or JOB_LABEL in txt:
                    launchd_producer = True
    except OSError:
        pass

    runnable = sorted(k for k, v in bins.items() if v)
    scheduled = {"cron_consumer": cron_hit, "launchd_consumer": launchd_consumer,
                 "launchd_producer": launchd_producer}
    return {"binaries": bins, "runnable_consumers": runnable, "scheduled": scheduled,
            "ok": consumer_ok(runnable, scheduled)}


def daily_intel_state(directory: Path) -> Dict[str, Any]:
    """当日 daily-intel 的 usable / 残产出原因。"""
    from datetime import datetime
    day = datetime.now().strftime("%Y-%m-%d")
    path = directory / ("daily-intel-%s.json" % day)
    if not path.is_file():
        return {"file": str(path), "present": False, "usable": None,
                "note": "今日无 daily-intel（P0 未跑或被跳过）⇒ 下游 0 不怪下游"}
    try:
        d = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as e:
        return {"file": str(path), "present": True, "usable": None, "note": "不可读：%s" % e}
    usable = bool(d.get("usable", True))
    return {"file": str(path), "present": True, "usable": usable,
            "unusable_queries": d.get("unusable_queries", []),
            "counts": d.get("counts", {}),
            "note": "ok" if usable else "上游判据不可用（配额/超时）⇒ 覆盖率低不记在下游账上"}


def assess(starv: Dict[str, Any], coverage_pct: Optional[float], probe: Dict[str, Any],
           consumer: Dict[str, Any], daily: Dict[str, Any], min_coverage: float) -> Dict[str, Any]:
    """合成。⛔ 判据不可用时既不判绿，也不把「测不到」说成「零消费」。"""
    reds: List[str] = []
    untrusted: List[str] = []
    trusted = bool(probe.get("trusted"))

    # A 主判据：窗口饥饿（确定性）
    if not starv.get("ok", True):
        reds.append("A 窗口饥饿：%s" % starv.get("note", ""))

    # B 消费者
    if not consumer.get("ok"):
        reds.append("B 消费者缺位：runnable=%s scheduled=%s ⇒ 队列不会自己排空"
                    % (consumer.get("runnable_consumers"), consumer.get("scheduled")))

    # C 上游
    if daily.get("usable") is False:
        reds.append("C 当日情报为残：unusable=%s" % daily.get("unusable_queries"))
    elif daily.get("usable") is None:
        untrusted.append("C %s" % daily.get("note", ""))

    # D 辅助：只有探针可信才允许下结论
    if min_coverage > 0.0:
        if coverage_pct is None:
            untrusted.append("D 覆盖率查询失败（KB 不可读/表列缺失）⇒ 无结论，不判 0%")
        elif not trusted:
            untrusted.append("D 覆盖率 %.1f%% 但对照探针不可信（%s）⇒ 只记不可信，不记零消费"
                             % (coverage_pct * 100.0, probe.get("why", "")))
        elif coverage_pct < min_coverage:
            reds.append("D 覆盖率 %.1f%% < 门槛 %.1f%%"
                        % (coverage_pct * 100.0, min_coverage * 100.0))
    elif coverage_pct is not None and not trusted:
        untrusted.append("D 探针不可信：%s" % probe.get("why", ""))

    return {"coverage_pct": coverage_pct, "starvation": starv, "reds": reds,
            "untrusted": untrusted, "rc": 1 if reds else 0,
            "verdict": "RED" if reds else ("UNTRUSTED" if untrusted else "GREEN")}


def run(queue: Path, db: Path, daily_dir: Path, min_coverage: float, as_json: bool) -> int:
    urls, rows, err = read_queue_urls(queue)
    if err:
        print("[feedline] %s ⇒ 判据没生效，不判绿" % err, file=sys.stderr)
        return 2
    if not urls:
        print("[feedline] 队列 0 个可用 URL（%d 行全是坏行？）⇒ 判据没生效" % rows, file=sys.stderr)
        return 2
    try:
        conn = sqlite3.connect("file:%s?mode=ro" % db, uri=True)
    except sqlite3.Error as e:
        print("[feedline] KB 只读打开失败 %s: %s ⇒ 判据不可用" % (db, e), file=sys.stderr)
        return 2
    try:
        hits = coverage(conn, urls)
        probe = control_probe(conn, urls)
    finally:
        conn.close()
    pct = None if hits is None else (float(hits) / len(urls))
    starv = starvation(rows)
    consumer = consumer_presence()
    daily = daily_intel_state(daily_dir)
    res = assess(starv, pct, probe, consumer, daily, min_coverage)
    res.update({"queue_rows": rows, "queue_unique_urls": len(urls), "queue_hits": hits,
                "queue_file": str(queue), "db": str(db),
                "probe": probe, "consumer": consumer, "daily": daily})
    if as_json:
        print(json.dumps(res, ensure_ascii=False, indent=1))
        return int(res["rc"])
    print("[feedline] queue=%d 行 / %d 唯一 URL  ← %s" % (rows, len(urls), queue))
    print("  A 窗口饥饿 : %s（窗口 %d 行，队首外 %d 行读不到）"
          % ("OK" if starv["ok"] else "红", starv["window"], starv["starved_rows"]))
    print("  B 消费者   : runnable=%s scheduled=%s（生产者调度单列，不计入）"
          % (consumer["runnable_consumers"] or "无", consumer["scheduled"]))
    print("  C 当日情报 : usable=%s %s" % (daily.get("usable"), daily.get("note", "")))
    print("  D 落库覆盖 : %s（命中 %s / %d，门槛 %.0f%%；探针 trusted=%s）"
          % ("n/a" if pct is None else "%.1f%%" % (pct * 100.0),
             hits if hits is not None else "?", len(urls), min_coverage * 100.0,
             probe["trusted"]))
    print("    └ 探针说明 : %s" % probe["why"])
    for u in res["untrusted"]:
        print("  ⚠️ 不可信 : %s" % u)
    for r in res["reds"]:
        print("  ❌ 红     : %s" % r)
    print("[feedline] verdict=%s rc=%d" % (res["verdict"], res["rc"]))
    return int(res["rc"])


# ── 自证：死/活两态都必须判对（新门先证明自己会失败）────────────────────
def _mkdb(path: Path, urls: List[Optional[str]]) -> None:
    c = sqlite3.connect(str(path))
    c.execute("create table nodes (id text primary key, url text, domain text)")
    for i, u in enumerate(urls):
        c.execute("insert into nodes values (?,?,?)", ("n%d" % i, u, "d"))
    c.commit()
    c.close()


def _selftest() -> int:
    import tempfile
    fails: List[str] = []
    tmp = Path(tempfile.mkdtemp(prefix="ntfl-"))
    all_urls = ["https://github.com/o/%d" % i for i in range(4)]
    ok_consumer = {"ok": True, "runnable_consumers": ["nt-crystal-smelter"],
                   "scheduled": {"cron": True, "launchd": False}}
    bad_consumer = {"ok": False, "runnable_consumers": [],
                    "scheduled": {"cron": False, "launchd": False}}
    good_daily = {"usable": True, "note": "ok", "unusable_queries": []}
    fed = {"ok": True, "window": 100, "starved_rows": 0, "note": ""}
    starved = {"ok": False, "window": 100, "starved_rows": 141, "note": "队首 100 行外还有 141 行读不到"}
    probe_ok = {"trusted": True, "why": "nodes 有 100 行非空 url", "nonnull_url_rows": 100,
                "sample_url": "zim://x", "queue_hits_sample": 0}
    probe_bad = {"trusted": False, "why": "nodes 无任何非空 url ⇒ 分不清没消费与没填",
                 "nonnull_url_rows": 0, "sample_url": None, "queue_hits_sample": None}

    # S1  starvation 数学：窗口边界两侧都必须判对
    if starvation(100)["ok"] is not True or starvation(101)["starved_rows"] != 1:
        fails.append("S1 窗口边界判错（100 应不饿、101 应饿 1 行）")
    if starvation(241)["starved_rows"] != 141:
        fails.append("S1b 241 行应饿死 141 行")

    # S2 活态：队列在窗口内 + 消费者在跑 + 上游可用 ⇒ 全绿 rc=0
    r2 = assess(fed, 1.0, probe_ok, ok_consumer, good_daily, 0.0)
    if r2["rc"] != 0 or r2["reds"]:
        fails.append("S2 健康态被判红：%s" % r2["reds"])

    # S3 ⭐ 死态（本仓真实形态）：队尾饿死必须判红，且与覆盖率无关
    r3 = assess(starved, 0.0, probe_ok, ok_consumer, good_daily, 0.0)
    if r3["rc"] != 1 or not any("窗口饥饿" in x for x in r3["reds"]):
        fails.append("S3 窗口饥饿未判红：rc=%s reds=%s" % (r3["rc"], r3["reds"]))

    # S3c ⭐ 假绿锁：有二进制 + 只有**生产者**定时 ⇒ 不算消费者在跑
    sch_prod_only = {"cron_consumer": False, "launchd_consumer": False, "launchd_producer": True}
    if consumer_ok(["nt-crystal-smelter"], sch_prod_only):
        fails.append("S3c 生产者调度被当成消费者调度（本门首版的假绿形态）")
    if not consumer_ok(["nt-crystal-smelter"],
                       {"cron_consumer": True, "launchd_consumer": False, "launchd_producer": True}):
        fails.append("S3d 真有消费者定时却判不 ok")
    if consumer_ok([], {"cron_consumer": True, "launchd_consumer": True, "launchd_producer": False}):
        fails.append("S3e 无可执行体却判 ok（调度指向不存在的 bin ⇒ 静默失败）")

    # S4 消费者缺位必须判红（哪怕队列健康）
    r4 = assess(fed, 1.0, probe_ok, bad_consumer, good_daily, 0.0)
    if r4["rc"] != 1 or not any("消费者" in x for x in r4["reds"]):
        fails.append("S4 无消费者未判红：%s" % r4["reds"])

    # S5 上游产残必须判红（不把 P0 自己的失败记到下游）
    r5 = assess(fed, 0.9, probe_ok, ok_consumer,
                {"usable": False, "unusable_queries": ["deadline"], "note": "残"}, 0.0)
    if r5["rc"] != 1 or not any("当日情报" in x for x in r5["reds"]):
        fails.append("S5 上游产残未判红：%s" % r5["reds"])

    # S6 ⭐ 变异证据（本门最重要的死态）：
    #    首版拿 nodes.url 算覆盖率，实跑 0%，被当成「铁证没消费」；
    #    但**已知被消费过**的历史批次同样 0% ⇒ 指标错。
    #    ⇒ 探针不可信时，即使覆盖率为 0 也**绝不允许**判红，只能判「不可信」。
    r6 = assess(fed, 0.0, probe_bad, ok_consumer, good_daily, 0.5)
    if r6["rc"] != 0 or r6["reds"] or not r6["untrusted"]:
        fails.append("S6 探针不可信却判红/无标注：rc=%s reds=%s untrusted=%s"
                     % (r6["rc"], r6["reds"], r6["untrusted"]))
    # S6b 反证：探针可信 + 门槛 0.5 + 覆盖 0 ⇒ 这次**才**允许判红
    r6b = assess(fed, 0.0, probe_ok, ok_consumer, good_daily, 0.5)
    if r6b["rc"] != 1:
        fails.append("S6b 探针可信时覆盖 0 应判红（否则 D 永远不生效）")

    # S7 覆盖率查询失败（KB 表/列缺失）⇒ None ⇒ 判「不可信」，⛔ 不当 0%
    r7 = assess(fed, None, probe_ok, ok_consumer, good_daily, 0.5)
    if r7["rc"] != 0 or not any("覆盖率查询失败" in x for x in r7["untrusted"]):
        fails.append("S7 查询失败被判成结论：rc=%s untrusted=%s" % (r7["rc"], r7["untrusted"]))

    # S8 默认门槛 0 ⇒ D 不参与判红（防天生红门）；A/B/C 仍生效
    r8 = assess(starved, 0.0, probe_ok, ok_consumer, good_daily, MIN_COVERAGE_DEFAULT)
    if r8["rc"] != 1 or not any("窗口饥饿" in x for x in r8["reds"]):
        fails.append("S8 默认门槛下 D 仍参与判红或 A 失效")

    # S9 端到端 sqlite 读：活库覆盖 100% 且探针可信；缺表时 coverage 必须是 None
    db_live = tmp / "live.db"
    _mkdb(db_live, all_urls)
    cl = sqlite3.connect(str(db_live))
    hl, pl = coverage(cl, all_urls), control_probe(cl, all_urls)
    cl.close()
    if hl != 4 or not pl["trusted"]:
        fails.append("S9 活库判错 hits=%s trusted=%s" % (hl, pl["trusted"]))
    db_none = tmp / "notable.db"
    cn = sqlite3.connect(str(db_none))
    cn.execute("create table other (x int)")
    cn.commit()
    hn, pn = coverage(cn, all_urls), control_probe(cn, all_urls)
    cn.close()
    if hn is not None or pn["trusted"]:
        fails.append("S9b 缺表被当成可用数据 hits=%s trusted=%s" % (hn, pn["trusted"]))

    # S10 输入不可用 ⇒ rc=2（判据没生效），⛔ 不是「0 覆盖」也不是绿
    qe = tmp / "empty.jsonl"
    qe.write_text("{ broken\n", encoding="utf-8")
    rc10 = run(qe, db_live, tmp, 0.0, False)
    if rc10 != 2:
        fails.append("S10 队列无可用 URL 应 rc=2，得 %s" % rc10)
    rc10b = run(tmp / "missing.jsonl", db_live, tmp, 0.0, False)
    if rc10b != 2:
        fails.append("S10b 缺队列文件应 rc=2，得 %s" % rc10b)

    shutil.rmtree(str(tmp), ignore_errors=True)
    if fails:
        for f in fails:
            print("FAIL:", f)
        return 3
    print("PASS: nt_feedline_liveness 自证 15 态全对（窗口边界 · 健康绿 · 队尾饿死红 · 无消费者红 · "
          "上游产残红 · 探针不可信禁判红 · 探针可信才准判红 · 查询失败转不可信 · 默认门槛不天生红 · "
          "活库/缺库 sqlite 双验 · 坏输入与缺文件皆 rc=2 · 生产者调度冒充消费者调度被抓（含空 bin / 无 bin 两向））")
    return 0


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="喂料线最后一公里巡检（只读）")
    ap.add_argument("--queue", default=str(QUEUE_DEFAULT))
    ap.add_argument("--db", default=str(DB_DEFAULT))
    ap.add_argument("--daily-dir", default=str(DAILY_DIR_DEFAULT))
    ap.add_argument("--min-coverage", type=float, default=MIN_COVERAGE_DEFAULT,
                    help="覆盖率门槛（默认 %s = 只观测不判红）" % MIN_COVERAGE_DEFAULT)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)
    if args.selftest:
        return _selftest()
    try:
        return run(Path(args.queue).expanduser(), Path(args.db).expanduser(),
                   Path(args.daily_dir).expanduser(), args.min_coverage, args.json)
    except SystemExit:
        return 2
    except Exception as e:  # noqa: BLE001
        print("[feedline] 未预期错误 ⇒ 判据不可用：%s: %s" % (type(e).__name__, e), file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
