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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--strict", action="store_true")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    reps, rea_keys, trend_keys = load()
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
