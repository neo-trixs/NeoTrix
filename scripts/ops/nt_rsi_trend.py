#!/usr/bin/env python3
"""nt_rsi_trend.py — RSI cycle 跨天趋势审计: 读 KB rsi_exam 的 cycle_* 报告。

输出 transfer_ratio 序列、keep_rate、同类养料配比与漂移告警。
成分判定用精确 join (kept_id 回查 rea_smelt/trendshift 是否存在), 不猜 key 前缀。

用法:
  python3 scripts/ops/nt_rsi_trend.py             # 人读报告, exit 0
  python3 scripts/ops/nt_rsi_trend.py --strict    # 有 WARNING 即 exit 1 (可当门)
  python3 scripts/ops/nt_rsi_trend.py --json      # 机器输出

bootstrap 线: cycle < 5 时趋势无统计意义, 脚本会明示 (但仍输出原始序列)。
"""
import argparse
import json
import os
import sqlite3
import sys

KB = os.path.expanduser("~/.neotrix/knowledge.db")
BOOTSTRAP_MIN = 5


def load():
    db = sqlite3.connect(KB)
    reps = []
    for k, v in db.execute(
        "SELECT key, value FROM kv_store WHERE namespace='rsi_exam' AND key LIKE 'cycle_%' ORDER BY key"
    ).fetchall():
        try:
            d = json.loads(v)
        except Exception:
            continue
        ts_raw = k[len("cycle_"):]
        try:
            ts = int(ts_raw.split("_")[0])
        except ValueError:
            ts = 0
        reps.append((ts, k, d))
    rea_keys = {r[0] for r in db.execute("SELECT key FROM kv_store WHERE namespace='rea_smelt'").fetchall()}
    trend_keys = {r[0] for r in db.execute("SELECT key FROM kv_store WHERE namespace='trendshift'").fetchall()}
    return reps, rea_keys, trend_keys


def build_rows(reps, rea_keys, trend_keys):
    rows = []
    for ts, key, d in reps:
        kept_ids = d.get("kept_ids") or []
        n_bin = sum(1 for i in kept_ids if i in rea_keys)
        n_trend = sum(1 for i in kept_ids if i in trend_keys)
        n_unknown = len(kept_ids) - n_bin - n_trend
        rows.append({
            "key": key, "ts": ts,
            "kept": bool(d.get("kept")),
            "transfer": d.get("transfer_ratio"),
            "visible_n": d.get("visible_count"), "hidden_n": d.get("hidden_count"),
            "visible_score": d.get("visible_score"), "hidden_score": d.get("hidden_score"),
            "discard": d.get("discard_reason"),
            "seed_mix": d.get("seed_mix"),
            "kept_n": len(kept_ids),
            "kept_binary": n_bin, "kept_trend": n_trend, "kept_unknown": n_unknown,
        })
    return rows


def fmt_index(r):
    """一层: compact 索引行 (~60 字符, 对标其 search 每结果 50-100 token)。"""
    tr = f"{r['transfer']:.2f}" if isinstance(r["transfer"], (int, float)) else "-"
    k = "K" if r["kept"] else "D"
    return f"{r['key']} {k} t={tr} v/h={r['visible_n']}/{r['hidden_n']} mix={r['seed_mix']}"


def cmd_timeline(key, rows):
    """二层: 目标 ±2 邻居 (对其 timeline: 有趣结果周围的时序上下文)。"""
    idx = next((i for i, r in enumerate(rows) if r["key"] == key), None)
    if idx is None:
        print(f"未找到 {key}");
        return 2
    for r in rows[max(0, idx - 2):idx + 3]:
        mark = "▶" if r["key"] == key else " "
        print(f"{mark} {fmt_index(r)}")
    return 0


def cmd_detail(key, reps):
    """三层: 单报告全 JSON (对其 get_observations: 只取过滤后的全文)。"""
    for _, k, d in reps:
        if k == key:
            print(json.dumps(d, ensure_ascii=False, indent=1))
            return 0
    print(f"未找到 {key}");
    return 2


def cmd_cite(kid, rea_keys, trend_keys):
    """引用溯源 (对其 citations): kept_id → 来源收据摘要。"""
    db = sqlite3.connect(KB)
    if kid in rea_keys:
        ns = "rea_smelt"
    elif kid in trend_keys:
        ns = "trendshift"
    else:
        print(f"{kid}: 回查不到来源 (键已删或跨库? 证据链断裂)");
        return 2
    v = db.execute("SELECT value FROM kv_store WHERE namespace=? AND key=?", (ns, kid)).fetchone()
    d = json.loads(v[0])
    if ns == "rea_smelt":
        print(f"{kid} [{ns}] conf={d.get('avg_confidence')} session={d.get('session_id')} "
              f"format={d.get('format')} evidence={d.get('evidence_id', '')[:12]}")
    else:
        print(f"{kid} [{ns}] conf={d.get('confidence')} name={d.get('name')}")
    return 0


def selftest():
    """合成数据自验证三层 formatter (不碰 KB; 对标 nt_edit_guard --selftest 惯例)。"""
    r = {"key": "cycle_9", "ts": 9, "kept": True, "transfer": 1.0,
         "visible_n": 3, "hidden_n": 2, "visible_score": 0.7, "hidden_score": 0.7,
         "discard": None, "seed_mix": "all",
         "kept_n": 2, "kept_binary": 2, "kept_trend": 0, "kept_unknown": 0}
    assert "cycle_9 K t=1.00" in fmt_index(r), fmt_index(r)
    rows = [dict(r, key=f"cycle_{i}", ts=i) for i in range(5)]
    import io, contextlib
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        rc = cmd_timeline("cycle_2", rows)
    assert rc == 0 and buf.getvalue().count("\n") == 5, buf.getvalue()
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        assert cmd_timeline("nope", rows) == 2
    print("selftest: index/timeline/detour OK (cite/detail 需 KB, 跳过)")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--strict", action="store_true")
    ap.add_argument("--json", action="store_true")
    # claude-mem 熔炼 (Apache-2.0): 渐进披露三层 (index→timeline→detail) + cite 溯源。
    # 默认全表行为不变; 三层只读 KB, 不写。
    ap.add_argument("--index", action="store_true", help=" compact 索引: 每 cycle 一行 (~60 字符)")
    ap.add_argument("--timeline", metavar="KEY", default=None, help="目标 ±2 邻居时序上下文")
    ap.add_argument("--detail", metavar="KEY", default=None, help="单报告全 JSON")
    ap.add_argument("--cite", metavar="ID", default=None, help="kept_id 回查来源收据摘要")
    ap.add_argument("--selftest", action="store_true", help="合成数据自验证三层 formatter (不碰 KB)")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    reps, rea_keys, trend_keys = load()
    rows = build_rows(reps, rea_keys, trend_keys)

    # ── 渐进披露层 (只读, 短路返回, 不跑全表警告) ──
    if args.cite:
        return cmd_cite(args.cite, rea_keys, trend_keys)
    if args.detail:
        return cmd_detail(args.detail, reps)
    if args.timeline:
        return cmd_timeline(args.timeline, rows)
    if args.index:
        for r in rows:
            print(fmt_index(r))
        return 0

    warnings = []
    n = len(rows)
    if n < BOOTSTRAP_MIN:
        warnings.append(f"样本不足: 仅 {n} 个 cycle (<{BOOTSTRAP_MIN}), 趋势无统计意义 —— 先播种再审计");
    else:
        kept_flags = [r["kept"] for r in rows[-5:]]
        keep_rate = sum(kept_flags) / len(kept_flags)
        if keep_rate < 0.5:
            warnings.append(f"近5轮 keep_rate={keep_rate:.0%} <50% —— harness 饥荒或门过紧");
        trs = [r["transfer"] for r in rows[-3:] if isinstance(r["transfer"], (int, float))]
        if len(trs) == 3 and trs[0] - trs[2] > 0.1 and trs[0] > trs[1] > trs[2]:
            warnings.append(f"transfer_ratio 三连降 {trs[0]:.3f}→{trs[1]:.3f}→{trs[2]:.3f} —— 疑过拟合漂移");
        deferred = [r for r in rows[-3:] if (r["discard"] or "").startswith("deferred")]
        if len(deferred) == 3:
            warnings.append("连续3轮 deferred (养料不足) —— 非门问题, 先补养料")
    for r in rows:
        if r["kept_unknown"]:
            warnings.append(f"{r['key']}: kept_ids 有 {r['kept_unknown']} 个回查不到来源 (键已删或跨库? 证据链断裂)")

    if args.json:
        print(json.dumps({"cycles": rows, "warnings": warnings}, ensure_ascii=False, indent=1))
        return 0 if not (args.strict and warnings) else 1

    print(f"# RSI cycle 趋势 (n={n})")
    print(f"{'key':<24}{'kept':<6}{'transfer':<9}{'vis/hid':<9}{'mix':<8}kept构成(bin/trend/?)")
    for r in rows:
        tr = f"{r['transfer']:.3f}" if isinstance(r["transfer"], (int, float)) else "-"
        vh = f"{r['visible_n']}/{r['hidden_n']}"
        print(f"{r['key']:<24}{str(r['kept']):<6}{tr:<9}{vh:<9}{str(r['seed_mix']):<8}"
              f"{r['kept_binary']}/{r['kept_trend']}/{r['kept_unknown']}")
        if r["discard"]:
            print(f"  └ discard: {str(r['discard'])[:100]}")
    if warnings:
        print("\n## WARNINGS")
        for w in warnings:
            print(f"  ⚠️ {w}")
    else:
        print("\n无告警")
    return 1 if (args.strict and warnings) else 0


if __name__ == "__main__":
    sys.exit(main())
