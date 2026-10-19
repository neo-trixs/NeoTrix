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

前后对比测量包（2026-10-19 扩展）：
  --since/--until  按 UTC 日过滤（含首尾日）。窗口激活时 token 类汇总
                   （tokens.*/cost）与各分解轴同源——按 assistant 消息自身的
                   time_created 求和（会话寿命计数会与窗口错位）；sessions
                   计数与 monthly 仍按会话创建时间，JSON 中以
                   window.tokens_source 明示口径。窗口内 calls 可来自窗口前
                   创建的会话（各自实体各自的时钟）。
  --by-model       按模型（providerID/id，variant 合并）分解调用数 / token /
                   cache_read 及占比；基于 assistant 消息级数据。
  --by-day         按 UTC 天分解调用数 / token；基于 assistant 消息级数据。
                   （by-model/by-day 的 calls 与主摘要同口径：仅计带
                   tokens.cache.read 用量的 assistant 消息。）
  --compaction-detail  压缩事件明细：每会话次数 Top-N + max/avg/median +
                   reason 分布。
无参默认输出与 --json 结构保持不变（新键仅在显式开关 / 过滤时出现）。

用法:
  python3 plugins/scripts/ops/nt_llm_census.py
  python3 plugins/scripts/ops/nt_llm_census.py --json
  python3 plugins/scripts/ops/nt_llm_census.py --top 12 --db PATH
  python3 plugins/scripts/ops/nt_llm_census.py --since 2026-10-18 --by-model --by-day
  python3 plugins/scripts/ops/nt_llm_census.py --compaction-detail
  python3 plugins/scripts/ops/nt_llm_census.py --selftest   # 合成夹具（证明算得对）
"""
import argparse
import datetime
import json
import sqlite3
import sys
from pathlib import Path

DEFAULT_DB = "~/.local/share/opencode/opencode.db"
DAY_MS = 86_400_000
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


def parse_day(s: str) -> int:
    """'YYYY-MM-DD' → 该日 00:00:00 UTC 的毫秒时间戳。非法格式抛 ValueError。"""
    if len(s) != 10:
        raise ValueError(f"非法日期（须 YYYY-MM-DD）: {s!r}")
    try:
        d = datetime.date.fromisoformat(s)
    except ValueError as exc:
        raise ValueError(f"非法日期（须 YYYY-MM-DD）: {s!r}") from exc
    dt = datetime.datetime(d.year, d.month, d.day, tzinfo=datetime.timezone.utc)
    return int(dt.timestamp() * 1000)


def _ms_to_day(ms: int) -> str:
    dt = datetime.datetime.fromtimestamp(ms / 1000, tz=datetime.timezone.utc)
    return dt.strftime("%Y-%m-%d")


def resolve_window(since: str, until: str) -> tuple:
    """CLI 日期串 → (since_ms, until_ms) 半开区间 [since, until+1日)。

    since/until 均可为 None（无限端）。until 含当日 ⇒ 上界取次日 00:00。
    since 晚于 until（或同日之外的空区间）抛 ValueError。
    """
    since_ms = parse_day(since) if since else None
    until_ms = (parse_day(until) + DAY_MS) if until else None
    if since_ms is not None and until_ms is not None and since_ms >= until_ms:
        raise ValueError(f"--since({since}) 不早于 --until({until})，区间为空")
    return since_ms, until_ms


def _window_pred(col: str, since_ms, until_ms) -> tuple:
    """(SQL 谓词或 None, 参数) —— [since_ms, until_ms) 半开区间。"""
    conds, params = [], []
    if since_ms is not None:
        conds.append(f"{col} >= ?")
        params.append(since_ms)
    if until_ms is not None:
        conds.append(f"{col} < ?")
        params.append(until_ms)
    return (" and ".join(conds) if conds else None), params


def _median(xs) -> float:
    """已排序非空数值列表的中位数。"""
    n = len(xs)
    if n % 2:
        return float(xs[n // 2])
    return (xs[n // 2 - 1] + xs[n // 2]) / 2.0


def analyze(
    conn: sqlite3.Connection,
    top_n: int = 8,
    since_ms=None,
    until_ms=None,
    by_model: bool = False,
    by_day: bool = False,
    compaction_detail: bool = False,
) -> dict:
    v2 = _table(conn, "session_v2") and _table(conn, "session_message")
    sess_tbl = "session_v2" if v2 else "session"
    msg_tbl = "session_message" if v2 else "message"

    s_where, s_params = _window_pred("time_created", since_ms, until_ms)
    m_where, m_params = _window_pred("time_created", since_ms, until_ms)
    mq_where, mq_params = _window_pred("m.time_created", since_ms, until_ms)
    s_where_sql = f" where {s_where}" if s_where else ""
    m_where_sql = f" and {m_where}" if m_where else ""
    mq_where_sql = f" and {mq_where}" if mq_where else ""

    (sessions, t_in, t_out, t_reason, t_cr, t_cw, cost) = conn.execute(
        f"select count(*), coalesce(sum(tokens_input),0), coalesce(sum(tokens_output),0),"
        f" coalesce(sum(tokens_reasoning),0), coalesce(sum(tokens_cache_read),0),"
        f" coalesce(sum(tokens_cache_write),0), coalesce(sum(cost),0.0)"
        f" from {sess_tbl}{s_where_sql}",
        s_params,
    ).fetchone()

    msg_pred_raw = "type='assistant'" if v2 else "json_extract(data,'$.role')='assistant'"
    # calls 口径 = 带 cache.read 用量的 assistant 消息（与主摘要 calls 一致）
    usage_pred_raw = (
        msg_pred_raw + " and json_extract(data,'$.tokens.cache.read') is not null"
    )
    windowed = since_ms is not None or until_ms is not None
    if windowed:
        # 窗口口径：token 类汇总与会话寿命计数解耦——按 assistant 消息自身的
        # time_created 求和（与 by-model/by-day/直方图同源）。否则「会话创建于
        # 窗口内、累计计数含窗口外寿命」会让各轴互相矛盾（实测差 5.9 倍）。
        (t_in, t_out, t_reason, t_cr, t_cw, cost) = conn.execute(
            "select coalesce(sum(json_extract(data,'$.tokens.input')),0),"
            " coalesce(sum(json_extract(data,'$.tokens.output')),0),"
            " coalesce(sum(json_extract(data,'$.tokens.reasoning')),0),"
            " coalesce(sum(json_extract(data,'$.tokens.cache.read')),0),"
            " coalesce(sum(json_extract(data,'$.tokens.cache_write')),0),"
            " coalesce(sum(json_extract(data,'$.cost')),0.0)"
            f" from {msg_tbl} where {usage_pred_raw}{m_where_sql}",
            m_params,
        ).fetchone()

    if v2:
        call_rows = conn.execute(
            "select json_extract(data,'$.tokens.cache.read') from session_message"
            f" where {msg_pred_raw}{m_where_sql}",
            m_params,
        ).fetchall()
        comp = conn.execute(
            "select count(*), count(distinct session_id) from session_message"
            f" where type='compaction'{m_where_sql}",
            m_params,
        ).fetchone()
        msg_pred = "m.type='assistant'"
    else:
        call_rows = conn.execute(
            "select json_extract(data,'$.tokens.cache.read') from message"
            f" where {msg_pred_raw}{m_where_sql}",
            m_params,
        ).fetchall()
        tc_where, tc_params = _window_pred("time_compacting", since_ms, until_ms)
        try:
            comp_sql = (
                f"select count(*), count(*) from {sess_tbl}"
                " where time_compacting is not null"
            )
            if tc_where:
                comp_sql += f" and {tc_where}"
            comp = conn.execute(comp_sql, tc_params).fetchone()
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
        per_call = {
            "avg": hist_total / calls,
            "median": _median(crs),
            "max": float(crs[-1]),
        }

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
            from {sess_tbl} s join {msg_tbl} m on m.session_id = s.id and {msg_pred}{mq_where_sql}
            group by s.id order by total_cr desc limit ?""",
        [*mq_params, top_n],
    ).fetchall()

    monthly = list(
        reversed(
            conn.execute(
                f"""select strftime('%Y-%m', time_created/1000, 'unixepoch') as m,
                           count(*),
                           coalesce(sum(tokens_input+tokens_cache_read+tokens_output),0)
                    from {sess_tbl}{s_where_sql} group by m order by m desc limit 12""",
                s_params,
            ).fetchall()
        )
    )

    res = {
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

    if windowed:
        window = {"tz": "UTC", "tokens_source": "assistant_messages"}
        if since_ms is not None:
            window["since"] = _ms_to_day(since_ms)
        if until_ms is not None:
            window["until"] = _ms_to_day(until_ms - DAY_MS)
        res["window"] = window

    if by_model:
        res["by_model"] = _by_model_rows(conn, msg_tbl, v2, m_where, m_params, calls)
    if by_day:
        res["by_day"] = _by_day_rows(conn, msg_tbl, v2, m_where, m_params)
    if compaction_detail:
        res["compaction_detail"] = _compaction_detail(
            conn, sess_tbl, msg_tbl, v2, since_ms, until_ms, top_n
        )
    return res


def _by_model_rows(conn, msg_tbl, v2, m_where, m_params, total_calls) -> list:
    """按 assistant 消息的 model 归并（variant 合并）。

    calls = assistant 消息数；cache_read_pct 口径与主摘要一致
    （cache_read / (input + cache_read + cache_write)）；total_pct 为 token 总量占比。
    """
    if v2:
        pred = "m.type='assistant'"
        prov_x = "json_extract(m.data,'$.model.providerID')"
        id_x = "json_extract(m.data,'$.model.id')"
    else:
        pred = "json_extract(m.data,'$.role')='assistant'"
        prov_x = "json_extract(m.data,'$.providerID')"
        id_x = "json_extract(m.data,'$.modelID')"
    sql = (
        f"select {prov_x} as prov, {id_x} as mid, count(*) as calls,"
        " coalesce(sum(json_extract(m.data,'$.tokens.input')),0),"
        " coalesce(sum(json_extract(m.data,'$.tokens.output')),0),"
        " coalesce(sum(json_extract(m.data,'$.tokens.reasoning')),0),"
        " coalesce(sum(json_extract(m.data,'$.tokens.cache.read')),0),"
        " coalesce(sum(json_extract(m.data,'$.tokens.cache.write')),0)"
        f" from {msg_tbl} m where {pred}"
        " and json_extract(m.data,'$.tokens.cache.read') is not null"
    )
    if m_where:
        sql += f" and {m_where}"
    sql += (
        " group by prov, mid"
        " order by coalesce(sum(json_extract(m.data,'$.tokens.cache.read')),0) desc,"
        " calls desc"
    )

    rows = conn.execute(sql, m_params).fetchall()
    grand = sum(r[3] + r[4] + r[5] + r[6] + r[7] for r in rows) or 1
    out = []
    for prov, mid, n_calls, t_i, t_o, t_r, t_kcr, t_kcw in rows:
        label = f"{prov}/{mid}" if prov and mid else (mid or "(unknown)")
        share_denom = t_i + t_kcr + t_kcw
        total = t_i + t_o + t_r + t_kcr + t_kcw
        out.append(
            {
                "model": label,
                "calls": n_calls,
                "calls_pct": round(n_calls / total_calls * 100, 1) if total_calls else 0.0,
                "tokens": {
                    "input": t_i,
                    "output": t_o,
                    "reasoning": t_r,
                    "cache_read": t_kcr,
                    "cache_write": t_kcw,
                    "total": total,
                },
                "cache_read_pct": round(t_kcr / share_denom * 100, 1) if share_denom else 0.0,
                "total_pct": round(total / grand * 100, 1),
            }
        )
    return out


def _by_day_rows(conn, msg_tbl, v2, m_where, m_params) -> list:
    """按 UTC 天归并 assistant 消息（调用数 / token），按日升序。"""
    pred = "type='assistant'" if v2 else "json_extract(data,'$.role')='assistant'"
    sql = (
        "select strftime('%Y-%m-%d', time_created/1000, 'unixepoch') as day, count(*),"
        " coalesce(sum(json_extract(data,'$.tokens.input')),0),"
        " coalesce(sum(json_extract(data,'$.tokens.output')),0),"
        " coalesce(sum(json_extract(data,'$.tokens.reasoning')),0),"
        " coalesce(sum(json_extract(data,'$.tokens.cache.read')),0),"
        " coalesce(sum(json_extract(data,'$.tokens.cache.write')),0)"
        f" from {msg_tbl} where {pred}"
        " and json_extract(data,'$.tokens.cache.read') is not null"
    )
    if m_where:
        sql += f" and {m_where}"
    sql += " group by day order by day"
    rows = conn.execute(sql, m_params).fetchall()
    out = []
    for day, n_calls, t_i, t_o, t_r, t_kcr, t_kcw in rows:
        share_denom = t_i + t_kcr + t_kcw
        out.append(
            {
                "day": day,
                "calls": n_calls,
                "tokens": {
                    "input": t_i,
                    "output": t_o,
                    "reasoning": t_r,
                    "cache_read": t_kcr,
                    "cache_write": t_kcw,
                    "total": t_i + t_o + t_r + t_kcr + t_kcw,
                },
                "cache_read_pct": round(t_kcr / share_denom * 100, 1) if share_denom else 0.0,
            }
        )
    return out


def _compaction_detail(
    conn, sess_tbl, msg_tbl, v2, since_ms, until_ms, top_n
) -> dict:
    """压缩事件明细：每会话次数 Top-N + max/avg/median + reason 分布。

    v2 从 session_message(type='compaction') 按消息时间窗口过滤；
    legacy 退化为 session.time_compacting 布尔（每会话至多 1 次、无 reason），
    以 note 字段明示缺口。
    """
    note = None
    if v2:
        m_where, m_params = _window_pred("m.time_created", since_ms, until_ms)
        sql = (
            "select m.session_id,"
            " substr(coalesce(nullif(s.title,''), m.session_id),1,40),"
            " count(*), min(m.time_created), max(m.time_created)"
            f" from {msg_tbl} m left join {sess_tbl} s on s.id = m.session_id"
            " where m.type='compaction'"
        )
        if m_where:
            sql += f" and {m_where}"
        sql += (
            " group by m.session_id"
            " order by count(*) desc, max(m.time_created) desc, m.session_id"
        )
        rows = conn.execute(sql, m_params).fetchall()

        r_where, r_params = _window_pred("time_created", since_ms, until_ms)
        r_sql = (
            "select coalesce(json_extract(data,'$.reason'),'(unknown)') as reason,"
            f" count(*) from {msg_tbl} where type='compaction'"
        )
        if r_where:
            r_sql += f" and {r_where}"
        r_sql += " group by reason order by count(*) desc, reason"
        reasons = [
            {"reason": r[0], "events": r[1]}
            for r in conn.execute(r_sql, r_params).fetchall()
        ]
    else:
        tc_where, tc_params = _window_pred("time_compacting", since_ms, until_ms)
        sql = (
            "select id, substr(coalesce(nullif(title,''), id),1,40), 1,"
            f" time_compacting, time_compacting from {sess_tbl}"
            " where time_compacting is not null"
        )
        if tc_where:
            sql += f" and {tc_where}"
        sql += " order by time_compacting desc, id"
        try:
            rows = conn.execute(sql, tc_params).fetchall()
            note = "legacy schema：time_compacting 为布尔值，次数恒为 1、无 reason 分解"
        except sqlite3.OperationalError:
            rows = []
            note = "legacy schema 无 time_compacting 列，压缩明细不可用"
        reasons = []

    counts = sorted(r[2] for r in rows)
    events = sum(counts)
    detail = {
        "events": events,
        "sessions": len(rows),
        "per_session": {
            "max": counts[-1] if counts else 0,
            "avg": round(events / len(counts), 2) if counts else 0.0,
            "median": _median(counts) if counts else 0.0,
        },
        "by_reason": reasons,
        "top_sessions": [
            {
                "session_id": r[0],
                "title": r[1],
                "compactions": r[2],
                "first_ms": r[3],
                "last_ms": r[4],
            }
            for r in rows[:top_n]
        ],
    }
    if note:
        detail["note"] = note
    return detail


def _fmt_b(v: float) -> str:
    return f"{v / 1e9:.3f}B"


def _fmt_m(v: float) -> str:
    return f"{v / 1e6:.1f}M"


def main() -> int:
    ap = argparse.ArgumentParser(description="opencode 会话库 token/缓存体积普查（只读）")
    ap.add_argument("--db", default=DEFAULT_DB, help=f"opencode 会话库路径（默认 {DEFAULT_DB}）")
    ap.add_argument(
        "--top", type=int, default=8, help="top N（top_sessions 与 compaction-detail 共用，默认 8）"
    )
    ap.add_argument("--since", metavar="YYYY-MM-DD", help="只统计该日(UTC)起（含当日）")
    ap.add_argument("--until", metavar="YYYY-MM-DD", help="只统计到该日(UTC)（含当日）")
    ap.add_argument("--by-model", action="store_true", help="按模型分解（调用数/token/cache_read 及占比）")
    ap.add_argument("--by-day", action="store_true", help="按天(UTC)分解（调用数/token）")
    ap.add_argument("--compaction-detail", action="store_true", help="压缩事件明细（每会话 Top-N + 计数统计）")
    ap.add_argument("--json", action="store_true", dest="as_json", help="输出 JSON")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    try:
        since_ms, until_ms = resolve_window(args.since, args.until)
    except ValueError as exc:
        print(f"[llm-census] {exc}", file=sys.stderr)
        return 2

    try:
        conn = connect_ro(args.db)
    except FileNotFoundError as exc:
        print(f"[llm-census] {exc}", file=sys.stderr)
        return 2

    try:
        res = analyze(
            conn,
            args.top,
            since_ms,
            until_ms,
            args.by_model,
            args.by_day,
            args.compaction_detail,
        )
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
    if res.get("window"):
        w = res["window"]
        print(
            f"  window              since={w.get('since', '-')}"
            f" until={w.get('until', '-')} (UTC 含首尾日; tokens.* 为窗口内 assistant 消息)"
        )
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

    if args.by_model:
        print("\n  by-model (assistant 消息级；variant 合并；cache% = cr/(in+cr+cw)):")
        for row in res["by_model"]:
            tk = row["tokens"]
            print(
                f"    {row['model']:<32.32} {row['calls']:>7,} calls ({row['calls_pct']:>4.1f}%)"
                f"  cr {_fmt_b(tk['cache_read']):>9} ({row['cache_read_pct']:>4.1f}%)"
                f"  total {_fmt_b(tk['total']):>9} ({row['total_pct']:>4.1f}%)"
            )
    if args.by_day:
        print("\n  by-day (UTC, assistant 消息级):")
        for row in res["by_day"]:
            tk = row["tokens"]
            print(
                f"    {row['day']}  {row['calls']:>6,} calls  total {_fmt_m(tk['total']):>10}"
                f"  cr {_fmt_m(tk['cache_read']):>10} ({row['cache_read_pct']:>4.1f}%)"
            )
    if args.compaction_detail:
        cd = res["compaction_detail"]
        ps = cd["per_session"]
        print("\n  compaction-detail:")
        print(
            f"    {cd['events']:,} events / {cd['sessions']:,} sessions"
            f"  per-session max {ps['max']} avg {ps['avg']} median {ps['median']}"
        )
        if cd["by_reason"]:
            print(
                "    by reason: "
                + " | ".join(f"{r['reason']} {r['events']:,}" for r in cd["by_reason"])
            )
        if cd.get("note"):
            print(f"    note: {cd['note']}")
        print(f"    top {len(cd['top_sessions'])} sessions by compactions:")
        for s in cd["top_sessions"]:
            last = _ms_to_day(s["last_ms"]) if s["last_ms"] else "-"
            print(f"      {s['compactions']:>3}  last {last}  {s['title']}")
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
            id text primary key, session_id text, type text, data text, time_created integer);
        """
    )

    def amsg(mid, sid, cr, t, model=("prov", "alpha"), inp=0, out=0, reas=0, cw=0, cost=None):
        data = {
            "model": {"providerID": model[0], "id": model[1]},
            "tokens": {
                "input": inp,
                "output": out,
                "reasoning": reas,
                "cache": {"read": cr, "write": cw},
            },
        }
        if cost is not None:
            data["cost"] = cost
        return (mid, sid, "assistant", json.dumps(data), t)

    def comp(mid, sid, t, reason=None):
        d = {"status": "completed"}
        if reason is not None:
            d["reason"] = reason
        return (mid, sid, "compaction", json.dumps(d), t)

    # 固定时刻（UTC）：独立性保证——下面 chk 用字面量而非重算
    DAY0 = 1_791_590_400_000  # 2026-10-10 00:00
    DAY20 = 1_792_454_400_000  # 2026-10-20（窗口 since 边界，含）
    DAY30 = 1_793_318_400_000  # 2026-10-30（窗口 until 日）
    DAY31 = 1_793_404_800_000  # 2026-10-31 00:00（窗口外首个瞬间）

    rows = [
        # s1：1970 老数据，alpha，5 calls（cr 合计 961K），1 次 auto 压缩
        amsg("a1", "s1", 1_000, 0),
        amsg("a2", "s1", 60_000, 0),
        amsg("a3", "s1", 150_000, 0),
        amsg("a4", "s1", 250_000, 0),
        amsg("a5", "s1", 500_000, 0),
        comp("c1", "s1", 0, "auto"),
        # s1 迟到消息：会话生于 1970、消息落在窗口内（钉死窗口 tokens=消息口径）
        amsg("a8", "s1", 7_777, DAY20 + 3_600_000, inp=7, cost=0.25),
        # 无 cache.read 用量的 assistant（空消息）：任何口径都不得计入 calls/token
        (
            "a9",
            "s1",
            "assistant",
            json.dumps(
                {"model": {"providerID": "prov", "id": "alpha"}, "tokens": {"input": 500}}
            ),
            DAY20 + 7_200_000,
        ),
        # s2：DAY0，beta，2 calls，1 auto + 1 manual 压缩，另夹 1 条 user 消息
        amsg("b1", "s2", 200_000, DAY0, model=("prov", "beta"), inp=125_000, out=1_000, reas=2_000, cw=5_000),
        amsg("b2", "s2", 100_000, DAY0 + 1_000, model=("prov", "beta"), inp=75_000),
        comp("c2", "s2", DAY0 + 2_000, "auto"),
        comp("c3", "s2", DAY0 + 3_000, "manual"),
        ("u1", "s2", "user", "{}", DAY0),
        # s3：DAY0+1h，beta，1 call，1 auto + 1 无 reason 压缩
        amsg("b3", "s3", 300_000, DAY0 + 3_600_000, model=("prov", "beta"), inp=300_000),
        comp("c4", "s3", DAY0 + 3_601_000, "auto"),
        comp("c5", "s3", DAY0 + 3_602_000),
        # s4：DAY31（窗口外首个瞬间），alpha，1 call
        amsg("a6", "s4", 12_345, DAY31, inp=100),
        # s5：DAY20 00:00:00 整（since 边界，含），alpha；压缩在 until 日 23:59
        amsg("a7", "s5", 999, DAY20, inp=1),
        comp("c6", "s5", DAY30 + DAY_MS - 60_000, "manual"),
    ]
    conn.executemany("insert into session_message values (?,?,?,?,?)", rows)
    conn.executemany(
        "insert into session_v2(id,title,time_created,tokens_input,tokens_output,"
        "tokens_cache_read,tokens_cache_write,cost) values (?,?,?,?,?,?,?,?)",
        [
            ("s1", "alpha-main", 0, 1_000, 10, 961_000, 0, 0.0),
            ("s2", "beta-1", DAY0, 0, 0, 300_000, 0, 0.0),
            ("s3", "beta-2", DAY0, 0, 0, 300_000, 0, 0.0),
            ("s4", "alpha-late", DAY31, 0, 0, 12_345, 0, 0.0),
            ("s5", "alpha-window", DAY20, 0, 0, 999, 0, 0.0),
        ],
    )

    ok = True

    def chk(name, got, want):
        nonlocal ok
        if got != want:
            ok = False
            print(f"[census-selftest] FAIL {name}: got={got} want={want}")

    # —— 日期解析 / 窗口（对字面量断言，独立于实现）——
    chk("parse_day_day0", parse_day("2026-10-10"), 1_791_590_400_000)
    chk("parse_day_day30", parse_day("2026-10-30"), 1_793_318_400_000)
    chk(
        "resolve_window",
        resolve_window("2026-10-20", "2026-10-30"),
        (1_792_454_400_000, 1_793_404_800_000),
    )
    for bad_call, name in (
        (lambda: parse_day("2026-13-99"), "parse_day_invalid"),
        (lambda: resolve_window("2026-10-31", "2026-10-30"), "window_inverted"),
    ):
        try:
            bad_call()
            ok = False
            print(f"[census-selftest] FAIL {name}: 未抛 ValueError")
        except ValueError:
            pass

    # —— 默认（无窗口）：向后兼容字段 ——
    res = analyze(conn, 5, by_model=True, by_day=True, compaction_detail=True)
    chk("calls", res["calls"], 11)
    chk("avg", round(res["per_call_cache_read"]["avg"], 1), round(1_582_121 / 11, 1))
    chk("median", res["per_call_cache_read"]["median"], 100_000.0)
    chk("max", res["per_call_cache_read"]["max"], 500_000.0)
    chk("hist_counts", [h["calls"] for h in res["histogram"]], [4, 1, 2, 3, 1])
    chk("over200_calls", res["over200k"]["calls"], 4)
    chk("over200_tokens", res["over200k"]["tokens"], 1_250_000)
    chk("compactions", res["compactions"]["events"], 6)
    chk("compaction_sessions", res["compactions"]["sessions"], 4)

    # 默认（零开关）不得出现扩展键 —— 向后兼容的 JSON 结构契约
    res0 = analyze(conn, 5)
    chk(
        "no_extras_in_default",
        [k for k in ("by_model", "by_day", "compaction_detail", "window") if k in res0],
        [],
    )

    # —— by-model（默认）——
    bm = res["by_model"]
    chk("bm_labels", [r["model"] for r in bm], ["prov/alpha", "prov/beta"])
    chk("bm_calls", [r["calls"] for r in bm], [8, 3])
    chk("bm_calls_pct", [r["calls_pct"] for r in bm], [72.7, 27.3])
    chk("bm_alpha_cr", bm[0]["tokens"]["cache_read"], 982_121)
    chk("bm_alpha_total", bm[0]["tokens"]["total"], 982_229)
    chk("bm_alpha_cr_pct", bm[0]["cache_read_pct"], 100.0)
    chk("bm_beta_cr_pct", bm[1]["cache_read_pct"], 54.3)
    chk("bm_beta_total", bm[1]["tokens"]["total"], 1_108_000)
    chk("bm_alpha_total_pct", bm[0]["total_pct"], 47.0)
    chk("bm_beta_total_pct", bm[1]["total_pct"], 53.0)
    chk("bm_calls_sum", sum(r["calls"] for r in bm), res["calls"])

    # —— by-day（默认）——
    bd = res["by_day"]
    chk("bd_days", [d["day"] for d in bd], ["1970-01-01", "2026-10-10", "2026-10-20", "2026-10-31"])
    chk("bd_calls_sum", sum(d["calls"] for d in bd), res["calls"])
    chk("bd_day0_calls", bd[1]["calls"], 3)
    chk("bd_day0_total", bd[1]["tokens"]["total"], 1_108_000)
    chk("bd_day20", (bd[2]["calls"], bd[2]["tokens"]["total"]), (2, 8_784))

    # —— compaction-detail（默认）——
    cd = res["compaction_detail"]
    chk("cd_events", cd["events"], res["compactions"]["events"])
    chk("cd_sessions", cd["sessions"], res["compactions"]["sessions"])
    chk("cd_max", cd["per_session"]["max"], 2)
    chk("cd_avg", cd["per_session"]["avg"], 1.5)
    chk("cd_median", cd["per_session"]["median"], 1.5)
    chk(
        "cd_by_reason",
        [(r["reason"], r["events"]) for r in cd["by_reason"]],
        [("auto", 3), ("manual", 2), ("(unknown)", 1)],
    )
    chk("cd_top_len", len(cd["top_sessions"]), 4)
    chk("cd_top0", (cd["top_sessions"][0]["title"], cd["top_sessions"][0]["compactions"]), ("beta-2", 2))
    chk("cd_top1", (cd["top_sessions"][1]["title"], cd["top_sessions"][1]["compactions"]), ("beta-1", 2))

    # —— 窗口：since=2026-10-20 含边界，until=2026-10-30 含当日、DAY31 整点必须出界 ——
    resw = analyze(conn, 5, DAY20, DAY31, True, True, True)
    chk("w_sessions", resw["sessions"], 1)
    chk("w_calls", resw["calls"], 2)
    chk("w_tokens_in", resw["tokens"]["input"], 8)
    chk("w_cr", resw["tokens"]["cache_read"], 8_776)
    chk("w_cost", resw["cost_usd"], 0.25)
    chk(
        "w_window",
        resw["window"],
        {
            "tz": "UTC",
            "tokens_source": "assistant_messages",
            "since": "2026-10-20",
            "until": "2026-10-30",
        },
    )
    chk("w_bm_len", len(resw["by_model"]), 1)
    chk(
        "w_bm0",
        (
            resw["by_model"][0]["model"],
            resw["by_model"][0]["calls"],
            resw["by_model"][0]["tokens"]["cache_read"],
        ),
        ("prov/alpha", 2, 8_776),
    )
    chk("w_bd", [(d["day"], d["calls"]) for d in resw["by_day"]], [("2026-10-20", 2)])
    chk(
        "w_top0",
        (resw["top_sessions"][0]["title"], resw["top_sessions"][0]["total_cache_read"]),
        ("alpha-main", 7_777),
    )
    chk("w_comp", (resw["compactions"]["events"], resw["compactions"]["sessions"]), (1, 1))
    chk("w_cd_events", resw["compaction_detail"]["events"], 1)
    chk("w_cd_top0", resw["compaction_detail"]["top_sessions"][0]["title"], "alpha-window")

    # —— 缺列优雅降级：main 会捕获 OperationalError 打印说明（此处断言确实抛）——
    broken = sqlite3.connect(":memory:")
    broken.executescript(
        "create table session_v2(id text primary key, title text, time_created integer, cost real);"
        "create table session_message(id text primary key, session_id text, type text, data text, time_created integer);"
    )
    try:
        analyze(broken)
        ok = False
        print("[census-selftest] FAIL degrade_missing_col: 未抛 OperationalError")
    except sqlite3.OperationalError:
        pass

    print(f"[census-selftest] {'PASS' if ok else 'FAIL'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
