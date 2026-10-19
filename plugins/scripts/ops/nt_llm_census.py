#!/usr/bin/env python3
"""nt_llm_census — opencode 会话库 token/缓存体积普查（只读，纯 stdlib）。

动机（2026-10-19 usage-stream 窗口）：实测 665 会话 26.8B tokens 中 ~96.8%
是 cache_read（无状态多轮协议下历史前缀重发的必然形状）。「必要性闸门 /
上下文纪律 / 引擎分档」三阶段的收益与前后对比都依赖一个**固定口径**的
普查工具 —— 本脚本即口径固化，配套 NeoTrix 出口账（~/.neotrix/llm_egress.jsonl，
见 gateway observability `install_egress_observer`）。

数据源：opencode 会话库（默认 ~/.local/share/opencode/opencode.db）。
主表 session_v2 / session_message；老表 session/message 为迁移残留
（同一 id 可能两存，混算虚增体积），本脚本优先主表、仅在主表缺失时退老表。
以 SQLite URI `mode=ro` 打开 —— 绝不写源库。

用法:
  python3 plugins/scripts/ops/nt_llm_census.py
  python3 plugins/scripts/ops/nt_llm_census.py --json
  python3 plugins/scripts/ops/nt_llm_census.py --top 12 --db PATH
  python3 plugins/scripts/ops/nt_llm_census.py --selftest   # 合成夹具（证明算得对）
"""
import argparse
import json
import sqlite3
import sys
from pathlib import Path

DEFAULT_DB = "~/.local/share/opencode/opencode.db"
BUCKETS = [
    (0, 50_000, "<=50K"),
    (50_000, 100_000, "50-100K"),
    (100_000, 200_000, "100-200K"),
    (200_000, 400_000, "200-400K"),
    (400_000, None, "400K+"),
]


def connect_ro(path: str) -> sqlite3.Connection:
    p = Path(path).expanduser()
    if not p.exists():
        raise FileNotFoundError(f"db 不存在: {p}")
    return sqlite3.connect(f"file:{p}?mode=ro", uri=True)


def _table(conn: sqlite3.Connection, name: str) -> bool:
    return conn.execute(
        "select 1 from sqlite_master where type='table' and name=?", (name,)
    ).fetchone() is not None


def analyze(conn: sqlite3.Connection, top_n: int = 8) -> dict:
    v2 = _table(conn, "session_v2") and _table(conn, "session_message")
    sess_tbl = "session_v2" if v2 else "session"
    msg_tbl = "session_message" if v2 else "message"

    (sessions, t_in, t_out, t_reason, t_cr, t_cw, cost) = conn.execute(
        f"select count(*), coalesce(sum(tokens_input),0), coalesce(sum(tokens_output),0),"
        f" coalesce(sum(tokens_reasoning),0), coalesce(sum(tokens_cache_read),0),"
        f" coalesce(sum(tokens_cache_write),0), coalesce(sum(cost),0.0) from {sess_tbl}"
    ).fetchone()

    if v2:
        call_rows = conn.execute(
            "select json_extract(data,'$.tokens.cache.read') from session_message"
            " where type='assistant'"
        ).fetchall()
        comp = conn.execute(
            "select count(*), count(distinct session_id) from session_message"
            " where type='compaction'"
        ).fetchone()
        msg_pred = "m.type='assistant'"
    else:
        call_rows = conn.execute(
            "select json_extract(data,'$.tokens.cache.read') from message"
            " where json_extract(data,'$.role')='assistant'"
        ).fetchall()
        try:
            comp = conn.execute(
                f"select count(*), count(*) from {sess_tbl} where time_compacting is not null"
            ).fetchone()
        except sqlite3.OperationalError:
            comp = (0, 0)
        msg_pred = "json_extract(m.data,'$.role')='assistant'"

    crs = sorted(int(r[0]) for r in call_rows if r[0] is not None)
    calls = len(crs)
    hist_total = sum(crs)
    denom = t_in + t_cr + t_cw
    cache_share = (t_cr / denom * 100.0) if denom else 0.0

    per_call = {"avg": 0.0, "median": 0.0, "max": 0.0}
    if calls:
        if calls % 2:
            median = float(crs[calls // 2])
        else:
            median = (crs[calls // 2 - 1] + crs[calls // 2]) / 2.0
        per_call = {"avg": hist_total / calls, "median": median, "max": float(crs[-1])}

    histogram = []
    for lo, hi, label in BUCKETS:
        in_bucket = [c for c in crs if c >= lo and (hi is None or c < hi)]
        histogram.append(
            {"bucket": label, "calls": len(in_bucket), "tokens": sum(in_bucket)}
        )

    over200 = [c for c in crs if c >= 200_000]

    top = conn.execute(
        f"""select substr(s.title,1,40) as title, count(*) as calls,
                   avg(json_extract(m.data,'$.tokens.cache.read')) as avg_cr,
                   sum(json_extract(m.data,'$.tokens.cache.read')) as total_cr
            from {sess_tbl} s join {msg_tbl} m on m.session_id = s.id and {msg_pred}
            group by s.id order by total_cr desc limit ?""",
        (top_n,),
    ).fetchall()

    monthly = list(
        reversed(
            conn.execute(
                f"""select strftime('%Y-%m', time_created/1000, 'unixepoch') as m,
                           count(*),
                           coalesce(sum(tokens_input+tokens_cache_read+tokens_output),0)
                    from {sess_tbl} group by m order by m desc limit 12"""
            ).fetchall()
        )
    )

    return {
        "schema": "session_v2" if v2 else "legacy",
        "sessions": sessions,
        "calls": calls,
        "tokens": {
            "input": t_in,
            "output": t_out,
            "reasoning": t_reason,
            "cache_read": t_cr,
            "cache_write": t_cw,
            "total": t_in + t_out + t_reason + t_cr + t_cw,
            "cache_read_pct": round(cache_share, 1),
        },
        "cost_usd": cost,
        "per_call_cache_read": {
            "avg": round(per_call["avg"], 1),
            "median": per_call["median"],
            "max": per_call["max"],
        },
        "fresh_per_call": (t_in + t_cw) / calls if calls else 0.0,
        "histogram": histogram,
        "over200k": {"calls": len(over200), "tokens": sum(over200)},
        "compactions": {"events": comp[0], "sessions": comp[1]},
        "top_sessions": [
            {
                "title": r[0],
                "calls": r[1],
                "avg_cache_read": round(r[2] or 0.0),
                "total_cache_read": r[3] or 0,
            }
            for r in top
        ],
        "monthly": [
            {"month": r[0], "sessions": r[1], "tokens": r[2]} for r in monthly
        ],
    }


def _fmt_b(v: float) -> str:
    return f"{v / 1e9:.3f}B"


def _fmt_m(v: float) -> str:
    return f"{v / 1e6:.1f}M"


def main() -> int:
    ap = argparse.ArgumentParser(description="opencode 会话库 token/缓存体积普查（只读）")
    ap.add_argument("--db", default=DEFAULT_DB, help=f"opencode 会话库路径（默认 {DEFAULT_DB}）")
    ap.add_argument("--top", type=int, default=8, help="top 会话数（默认 8）")
    ap.add_argument("--json", action="store_true", dest="as_json", help="输出 JSON")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    try:
        conn = connect_ro(args.db)
    except FileNotFoundError as exc:
        print(f"[llm-census] {exc}", file=sys.stderr)
        return 2

    try:
        res = analyze(conn, args.top)
    except sqlite3.OperationalError as exc:
        print(
            f"[llm-census] SQL 失败（sqlite 无 JSON1 或库结构不符）: {exc}",
            file=sys.stderr,
        )
        return 2

    if args.as_json:
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    t = res["tokens"]
    pc = res["per_call_cache_read"]
    print(f"[llm-census] db={args.db} schema={res['schema']}")
    print(f"  sessions            {res['sessions']:,}")
    print(f"  calls               {res['calls']:,}")
    print(f"  input(fresh)        {_fmt_b(t['input'])}  ({100 - t['cache_read_pct']:.1f}%)")
    print(f"  cache_read          {_fmt_b(t['cache_read'])}  ({t['cache_read_pct']:.1f}%)")
    print(f"  cache_write         {_fmt_b(t['cache_write'])}")
    print(f"  output              {_fmt_m(t['output'])}")
    print(f"  reasoning           {_fmt_m(t['reasoning'])}")
    print(f"  total               {_fmt_b(t['total'])}")
    print(f"  cost                ${res['cost_usd']:.2f}")
    print(
        f"  per-call cache_read avg {pc['avg'] / 1000:.1f}K | median {pc['median'] / 1000:.1f}K"
        f" | max {pc['max'] / 1000:.1f}K"
    )
    print(f"  fresh per call      {res['fresh_per_call'] / 1000:.1f}K")
    print("\n  histogram (calls / tokens):")
    hist_sum = sum(h["tokens"] for h in res["histogram"]) or 1
    for h in res["histogram"]:
        print(
            f"    {h['bucket']:<10} {h['calls']:>8,}  {_fmt_b(h['tokens']):>9}"
            f"  ({h['tokens'] / hist_sum * 100:.0f}%)"
        )
    o = res["over200k"]
    print(
        f"  >200K 占比           {o['calls']:,} calls ({o['calls'] / max(res['calls'], 1) * 100:.0f}%)"
        f"  {_fmt_b(o['tokens'])} ({o['tokens'] / hist_sum * 100:.0f}%)"
    )
    print(
        f"\n  compactions         {res['compactions']['events']:,} events"
        f" / {res['compactions']['sessions']:,} sessions"
    )
    print(f"\n  top {len(res['top_sessions'])} sessions:")
    for s in res["top_sessions"]:
        print(
            f"    {_fmt_b(s['total_cache_read']):>9}  {s['calls']:>6,} calls"
            f"  avg {s['avg_cache_read'] / 1000:.0f}K  {s['title']}"
        )
    print("\n  monthly:")
    for m in res["monthly"]:
        print(f"    {m['month']}  {m['sessions']:>4,} sessions  {_fmt_b(m['tokens']):>9}")
    return 0


def selftest() -> int:
    conn = sqlite3.connect(":memory:")
    conn.executescript(
        """
        create table session_v2(
            id text primary key, title text, time_created integer,
            tokens_input integer default 0, tokens_output integer default 0,
            tokens_reasoning integer default 0, tokens_cache_read integer default 0,
            tokens_cache_write integer default 0, cost real default 0);
        create table session_message(
            id text primary key, session_id text, type text, data text);
        """
    )
    rows = []
    for mid, typ, cr in [
        ("m1", "assistant", 1_000),
        ("m2", "assistant", 60_000),
        ("m3", "assistant", 150_000),
        ("m4", "assistant", 250_000),
        ("m5", "assistant", 500_000),
        ("m6", "compaction", 0),
        ("m7", "user", 0),
    ]:
        rows.append((mid, "s1", typ, json.dumps({"tokens": {"cache": {"read": cr}}})))
    conn.executemany("insert into session_message values (?,?,?,?)", rows)
    conn.execute(
        "insert into session_v2(id,title,time_created,tokens_input,tokens_output,tokens_cache_read)"
        " values ('s1','t',0,1000,10,961000)"
    )

    res = analyze(conn, 5)
    ok = True

    def chk(name, got, want):
        nonlocal ok
        if got != want:
            ok = False
            print(f"[census-selftest] FAIL {name}: got={got} want={want}")

    chk("calls", res["calls"], 5)
    chk("avg", round(res["per_call_cache_read"]["avg"], 1), round(961_000 / 5, 1))
    chk("median", res["per_call_cache_read"]["median"], 150_000.0)
    chk("max", res["per_call_cache_read"]["max"], 500_000.0)
    chk("hist_counts", [h["calls"] for h in res["histogram"]], [1, 1, 1, 1, 1])
    chk("over200_calls", res["over200k"]["calls"], 2)
    chk("over200_tokens", res["over200k"]["tokens"], 750_000)
    chk("compactions", res["compactions"]["events"], 1)
    print(f"[census-selftest] {'PASS' if ok else 'FAIL'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
