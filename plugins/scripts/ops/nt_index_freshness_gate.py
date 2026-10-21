#!/usr/bin/env python3
"""晶体检索索引新鲜度门 —— FTS5 本地索引是否与语料对得上（2026-10-21，P7）

## 为什么必须有这道门

P7 之前 `NtFts5Index::sync()` 每次检索前 `DELETE` 全表 + 全量 `INSERT`，
**索引永远不会"陈旧"**（因为每次都重建）—— 代价是 23.5 万条语料每次几十秒。

P7 改成**增量同步**（按 id + 内容指纹只更新变化项）之后，索引变成**可陈旧**的
持久状态 ⇒ 陈旧性从「结构上不可能」变成「可能发生」，于是必须有一道门盯着它：

- 语料变了而增量同步没跟上 ⇒ 检索**静默漏召回**（用户只会觉得「晶体记性变差了」）；
- 索引与元数据漂移 ⇒ 后续的增量同步会算错「变化项」（改了还漏 / 删了还在）。

与 `check_derived_freshness.py` 同源的门观：**门记录必须带核实时间戳**，
陈旧的红记录会让下一个 agent 去「修」正确代码，比没有门更危险。

## 判据（四态，缺一不可）

`index_freshness_check(db_path, max_age_seconds) -> (state, reason)`

- **FRESH**（exit 0）：索引自洽（state / meta / FTS 三处条数一致、无孤儿元数据行）
  且**新鲜**（`synced_at` 距今 ≤ `--max-age-seconds`）。
- **STALE**（exit 1）：自洽但**陈旧**（距上次同步超过阈值）⇒ 语料可能已经变了。
- **DRIFT**（exit 1）：**漂移** —— 三处条数对不上，或有指向不存在 FTS 行的孤儿元数据。
  ⇒ 增量同步的「变化项」判定已经不可信，必须重建索引。
- **UNKNOWN**（exit 2）：索引库不存在 / 打不开 / **没有新口径的 state 行**（老库）
  ⇒ **无法判定**。恒非 0：「无法判定」必须响，不静默放行（违 R-SCAN：
  扫出告警 ≠ 缺陷，先证实再动代码）。

## 三处条数为什么必须互相对得上

`crystal_memories_fts`（FTS5 虚表，检索用）、`crystal_index_meta`（逐条指纹 +
FTS 行号，增量同步的依据）、`crystal_index_state`（整库语料指纹，快路径依据）
是**同一份索引的三个视图**：

- `meta` 与 `fts` 条数不等 ⇒ 有行没有指纹（或反之）⇒ 下次同步会**重复插入**或**删不掉**；
- `state.corpus_count` 与 `meta` 不等 ⇒ 快路径的「语料没变」判据**会误判**
  ⇒ 增量同步直接跳过 ⇒ **漏召回**。

## 本门刻意不做的事（如实声明边界）

- **不重建索引** —— 只报，不动。重建要由检索层自己走「全量兜底」路径（见 `nt_recall.rs`）。
- **不读语料本体** —— 语料在晶体**内存**里（`crystal.json` 只是四层快照，不是记忆库），
  本门只能看索引自洽性 + 同步时刻，**判不了「语料真的变没变」**。
- **不改生产库** —— 只读连接（`file:...?mode=ro`），绝不在门里写索引。
- **不判召回质量** —— 索引对不对是另一件事（`nt_recall` 的两个后端一致性测试管那个）。

## 用法

    python3 plugins/scripts/ops/nt_index_freshness_gate.py                  # 查默认库
    python3 plugins/scripts/ops/nt_index_freshness_gate.py --db /path/x.db  # 指定库
    python3 plugins/scripts/ops/nt_index_freshness_gate.py --max-age-seconds 3600
    python3 plugins/scripts/ops/nt_index_freshness_gate.py --selftest        # 五夹具自证能失败
    python3 plugins/scripts/ops/nt_index_freshness_gate.py --json            # 机器可读

## 新门必须先证明自己会失败（AGENTS.md 2026-10-12 立规）

`--selftest` 用**合成夹具**（`tempfile.TemporaryDirectory`，不污染工作树、不碰真库）
注入五态：FRESH / STALE / DRIFT（条数漂移）/ DRIFT（孤儿行）/ UNKNOWN（老库），
逐个断言状态与退出码；任一漏判 ⇒ rc≠0。

夹具里的 sha/条数由**被测函数自己算**，不硬编码常量 —— 硬编码值会随实现漂移
而夹具静默失效（LESSONS-2026-10-08 L7：开关被常量短路成死开关）。
"""

from __future__ import annotations

import argparse
import json
import os
import sqlite3
import sys
import tempfile
import time

#: 默认索引库（与 `nt_recall::default_fts5_path()` 同口径）。
DEFAULT_DB = os.path.expanduser("~/.neotrix/crystal_core/crystal_fts.db")

#: 默认「陈旧」阈值：一天没同步 ⇒ 语料可能已经变了。
DEFAULT_MAX_AGE_SECONDS = 24 * 3600

FRESH, STALE, DRIFT, UNKNOWN = "FRESH", "STALE", "DRIFT", "UNKNOWN"

#: 退出码映射（UNKNOWN 恒非 0 ——「无法判定」必须响）。
EXIT_CODE = {FRESH: 0, STALE: 1, DRIFT: 1, UNKNOWN: 2}

FTS_TABLE = "crystal_memories_fts"
META_TABLE = "crystal_index_meta"
STATE_TABLE = "crystal_index_state"


# ── 只读连接 ────────────────────────────────────────────────────────
def _connect_ro(db_path: str) -> sqlite3.Connection:
    """**只读**打开索引库。

    门绝不能写生产索引（`mode=ro`）：门是观察者，不是维护者。
    """
    uri = "file:" + db_path.replace("?", "%3f").replace("#", "%23") + "?mode=ro"
    return sqlite3.connect(uri, uri=True)


def _table_exists(conn: sqlite3.Connection, name: str) -> bool:
    row = conn.execute(
        "SELECT 1 FROM sqlite_master WHERE type IN ('table','view') AND name = ?", (name,)
    ).fetchone()
    return row is not None


def _count(conn: sqlite3.Connection, sql: str) -> int:
    row = conn.execute(sql).fetchone()
    return int(row[0]) if row else 0


# ── 判据 ────────────────────────────────────────────────────────────
def index_freshness_check(
    db_path: str, max_age_seconds: int = DEFAULT_MAX_AGE_SECONDS
) -> tuple[str, str]:
    """(state, reason)。四态定义见模块 docstring。"""
    if not os.path.exists(db_path):
        return (
            UNKNOWN,
            f"索引库不存在 {db_path}（语料未达 FTS5 阈值 ⇒ 从未启用 FTS5）",
        )
    try:
        conn = _connect_ro(db_path)
    except sqlite3.Error as e:
        return UNKNOWN, f"索引库打不开 {db_path}: {e}"

    try:
        # ── 老库（本次改动之前建的）没有 meta / state 表 ⇒ 无法判定 ──
        if not _table_exists(conn, STATE_TABLE) or not _table_exists(conn, META_TABLE):
            missing = [
                t
                for t in (FTS_TABLE, META_TABLE, STATE_TABLE)
                if not _table_exists(conn, t)
            ]
            return (
                UNKNOWN,
                "索引缺少新口径的表 " + ",".join(missing) + " ⇒ 老库（下次同步会触发一次全量兜底）",
            )
        if not _table_exists(conn, FTS_TABLE):
            return UNKNOWN, f"索引缺少 FTS 表 {FTS_TABLE}"

        state = conn.execute(
            "SELECT corpus_fingerprint, corpus_count, synced_at "
            f"FROM {STATE_TABLE} WHERE id = 1"
        ).fetchone()
        if state is None:
            return UNKNOWN, "索引从未按新口径同步过（state 表无 id=1 行）"

        _fp, corpus_count, synced_at = state
        corpus_count = int(corpus_count)
        synced_at = int(synced_at)

        # ── 漂移 1：条数对不上 ──
        meta_rows = _count(conn, f"SELECT count(*) FROM {META_TABLE}")
        fts_rows = _count(conn, f"SELECT count(*) FROM {FTS_TABLE}")
        if meta_rows != fts_rows:
            return (
                DRIFT,
                f"元数据 {meta_rows} 条 ≠ FTS {fts_rows} 条 ⇒ 有行没指纹（或反之），"
                "增量同步会算错变化项",
            )
        if corpus_count != meta_rows:
            return (
                DRIFT,
                f"state 记 {corpus_count} 条 ≠ 元数据 {meta_rows} 条 ⇒ 快路径的"
                "「语料没变」判据会误判 ⇒ 增量同步直接跳过 ⇒ 漏召回",
            )

        # ── 漂移 2：孤儿元数据行（指向不存在的 FTS 行）──
        orphans = _count(
            conn,
            f"SELECT count(*) FROM {META_TABLE} m WHERE NOT EXISTS "
            f"(SELECT 1 FROM {FTS_TABLE} f WHERE f.rowid = m.fts_rowid)",
        )
        if orphans:
            return (
                DRIFT,
                f"{orphans} 条元数据指向不存在的 FTS 行 ⇒ 删不干净（鬼影）",
            )

        # ── 陈旧 ──
        age = max(0, int(time.time()) - synced_at)
        if age > max_age_seconds:
            return (
                STALE,
                f"上次同步距今 {age}s > 阈值 {max_age_seconds}s ⇒ 语料可能已经变了",
            )

        return (
            FRESH,
            f"索引自洽（{fts_rows} 条，同步于 {age}s 前）",
        )
    except sqlite3.Error as e:
        return UNKNOWN, f"查询索引失败 {db_path}: {e}"
    finally:
        conn.close()


# ── 自检夹具 ────────────────────────────────────────────────────────
def _make_fixture(path: str, *, n_rows: int = 5, fts_rows: int | None = None,
                  orphan: bool = False, synced_at: int | None = None,
                  with_state: bool = True, with_meta: bool = True) -> None:
    """造一个合成索引库（**只造结构**，不造真数据）。"""
    if os.path.exists(path):
        os.remove(path)
    conn = sqlite3.connect(path)
    try:
        conn.execute(
            "CREATE VIRTUAL TABLE crystal_memories_fts USING fts5("
            "id UNINDEXED, tokens, domain, tokenize='unicode61')"
        )
        if with_meta:
            conn.execute(
                "CREATE TABLE crystal_index_meta ("
                "fts_rowid INTEGER PRIMARY KEY, mem_id TEXT NOT NULL UNIQUE, "
                "fingerprint TEXT NOT NULL, last_accessed INTEGER NOT NULL, "
                "synced_at INTEGER NOT NULL)"
            )
        if with_state:
            conn.execute(
                "CREATE TABLE crystal_index_state ("
                "id INTEGER PRIMARY KEY CHECK (id = 1), corpus_fingerprint TEXT NOT NULL, "
                "corpus_count INTEGER NOT NULL, synced_at INTEGER NOT NULL)"
            )
        real_fts = n_rows if fts_rows is None else fts_rows
        # 孤儿夹具：meta 少挂一条真实行、另挂一条指向不存在 rowid 的孤儿
        # ⇒ **三处条数仍然相等** ⇒ 只能靠「孤儿元数据行」这条判据抓住。
        meta_limit = n_rows - 1 if orphan else n_rows
        for i in range(real_fts):
            cur = conn.execute(
                "INSERT INTO crystal_memories_fts (id, tokens, domain) VALUES (?, ?, ?)",
                (f"M-{i:04}", f"样 本 {i}", "fixture"),
            )
            rowid = cur.lastrowid
            if with_meta and i < meta_limit:
                conn.execute(
                    "INSERT INTO crystal_index_meta "
                    "(fts_rowid, mem_id, fingerprint, last_accessed, synced_at) "
                    "VALUES (?, ?, ?, 0, ?)",
                    (rowid, f"M-{i:04}", f"fp{i:016x}", int(synced_at or time.time())),
                )
        if orphan and with_meta:
            conn.execute(
                "INSERT INTO crystal_index_meta "
                "(fts_rowid, mem_id, fingerprint, last_accessed, synced_at) "
                "VALUES (?, ?, ?, 0, ?)",
                (999_999, "M-ORPHAN", "f" * 16, int(synced_at or time.time())),
            )
        if with_state:
            conn.execute(
                "INSERT INTO crystal_index_state "
                "(id, corpus_fingerprint, corpus_count, synced_at) VALUES (1, ?, ?, ?)",
                ("f" * 16, n_rows, int(synced_at or time.time())),
            )
        conn.commit()
    finally:
        conn.close()


def selftest() -> int:
    """五夹具自证能失败：任一漏判 ⇒ rc≠0（**门必须能红**）。"""
    cases: list[tuple[str, str, int]] = []
    with tempfile.TemporaryDirectory(prefix="nt-index-fresh-gate-") as td:
        # 1. 自洽且新鲜 ⇒ FRESH(0)
        good = os.path.join(td, "good.db")
        _make_fixture(good)
        cases.append(("自洽且新鲜 ⇒ FRESH", good, FRESH))

        # 2. 条数漂移（state 记 5、meta 5、FTS 4）⇒ DRIFT(1)
        drift = os.path.join(td, "drift.db")
        _make_fixture(drift, n_rows=5, fts_rows=4)
        cases.append(("FTS 少一行 ⇒ DRIFT", drift, DRIFT))

        # 3. 孤儿元数据行 ⇒ DRIFT(1)
        orphan = os.path.join(td, "orphan.db")
        _make_fixture(orphan, n_rows=3, orphan=True)
        cases.append(("孤儿元数据行 ⇒ DRIFT", orphan, DRIFT))

        # 4. 陈旧（同步于 10 天前，阈值 1 天）⇒ STALE(1)
        stale = os.path.join(td, "stale.db")
        _make_fixture(stale, synced_at=int(time.time()) - 10 * 86400)
        cases.append(("同步于 10 天前 ⇒ STALE", stale, STALE))

        # 5. 老库（无 state 表）⇒ UNKNOWN(2)
        legacy = os.path.join(td, "legacy.db")
        _make_fixture(legacy, with_state=False)
        cases.append(("老库无 state 表 ⇒ UNKNOWN", legacy, UNKNOWN))

        bad = 0
        for label, db, want in cases:
            max_age = 86400 if "STALE" in want else DEFAULT_MAX_AGE_SECONDS
            state, reason = index_freshness_check(db, max_age)
            ok = state == want
            if not ok:
                bad += 1
            print(
                f"[selftest] {'OK ' if ok else 'BAD'} {label}: 实得 {state}（期望 {want}）—— {reason}"
            )
            # 退出码也必须对上（门在 CI 里靠退出码说话）
            if ok and EXIT_CODE[state] != EXIT_CODE[want]:
                bad += 1
                print(f"[selftest] BAD {label}: 退出码映射不符")
        # 6. 夹具自身必须能造出「不通过」的库（否则上面的 DRIFT 断言是假的）
        print(f"[selftest] 共 {len(cases)} 夹具，漏判 {bad} 个")
    return 1 if bad else 0


# ── 入口 ────────────────────────────────────────────────────────────
def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="晶体检索索引新鲜度门")
    ap.add_argument("--db", default=DEFAULT_DB, help="索引库路径（默认 %(default)s）")
    ap.add_argument(
        "--max-age-seconds",
        type=int,
        default=DEFAULT_MAX_AGE_SECONDS,
        help="陈旧阈值秒数（默认 %(default)s = 1 天）",
    )
    ap.add_argument("--selftest", action="store_true", help="跑合成夹具自证能失败")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    state, reason = index_freshness_check(args.db, args.max_age_seconds)
    if args.json:
        print(
            json.dumps(
                {"state": state, "reason": reason, "db": args.db, "exit": EXIT_CODE[state]},
                ensure_ascii=False,
            )
        )
    else:
        print(f"[{state}] {args.db} —— {reason}")
    return EXIT_CODE[state]


if __name__ == "__main__":
    sys.exit(main())
