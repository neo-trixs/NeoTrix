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
        # 证据三级 (awesome-rsi §Scope & Terminology 熔炼, 2026-10-14):
        # 历史报告缺 gain_level 键 ⇒ "no_gain" (与 Rust 侧 #[serde(default)] 同语义)。
        # KB 里新报告存 snake_case ("retained_gain"); 防御性兼容手工写入的
        # VariantCase ("RetainedGain") ⇒ 显式别名表归一, 未知值原样透传
        # (供审计发现, 不静默改写)。
        raw_gain = d.get("gain_level", "no_gain")
        _GAIN_ALIASES = {
            "nogain": "no_gain", "taskgain": "task_gain",
            "retainedgain": "retained_gain", "improvergain": "improver_gain",
        }
        if isinstance(raw_gain, str):
            g = raw_gain.strip()
            gain = _GAIN_ALIASES.get(g.lower().replace("_", ""), g.lower())
        else:
            gain = "no_gain"
        rows.append({
            "key": key, "ts": ts,
            "kept": bool(d.get("kept")),
            "transfer": d.get("transfer_ratio"),
            "gain": gain,
            "visible_n": d.get("visible_count"), "hidden_n": d.get("hidden_count"),
            "visible_score": d.get("visible_score"), "hidden_score": d.get("hidden_score"),
            "discard": d.get("discard_reason"),
            "seed_mix": d.get("seed_mix"),
            "kept_n": len(kept_ids),
            "kept_binary": n_bin, "kept_trend": n_trend, "kept_unknown": n_unknown,
        })
    return rows


def check_stagnation(rows, window=5):
    """改进机制停滞 tripwire (R4, advisory 非红门)。

    近 window 轮有效结论里全 kept、却无一轮 improver_gain ⇒ 改进机制本身
    可能停滞 (只产出 retained, 门与机制无进步)。deferred / predictive-filter
    行不计入 (养料不足 ≠ 停滞)。返回 warning 文案或 None。
    """
    recent = [r for r in rows[-window:]
              if not (r.get("discard") or "").startswith(("deferred", "predictive-filter"))]
    kept = [r for r in recent if r.get("kept")]
    if len(kept) >= window and not any(r.get("gain") == "improver_gain" for r in kept):
        return (f"近{len(kept)}轮全 kept 但无一轮 improver_gain —— 改进机制可能停滞 "
                f"(只产出 retained, 门与机制无进步; advisory, 先补挑战性养料)")
    return None


def check_divergence(rows, window=3):
    """可见-hidden 系统性背离 tripwire (R7, advisory 非红门, 熔炼 Safety 方向)。

    近 window 轮有效结论持续 discarded, 且每轮 visible 高 (≥0.7) 而 hidden
    系统性偏低 (transfer<0.4, 约为默认门限一半) ⇒ 疑似系统性背离。
    病因不区分 (评估逃逸 / 养料注水 / hidden 集污染三者之一), 本 tripwire
    只负责举手, 不进 keep/discard 判定。deferred 行不计入。
    """
    recent = [r for r in rows[-window:]
              if not (r.get("discard") or "").startswith(("deferred", "predictive-filter"))]
    if len(recent) < window:
        return None
    bad = [r for r in recent
           if not r.get("kept")
           and isinstance(r.get("visible_score"), (int, float)) and r["visible_score"] >= 0.7
           and isinstance(r.get("transfer"), (int, float)) and r["transfer"] < 0.4]
    if len(bad) >= window:
        return (f"近{len(bad)}轮持续 discarded 且 visible≥0.7 / transfer<0.4 —— "
                f"疑似系统性背离 (评估逃逸/养料注水/hidden 污染三选一; advisory, 先查养料来源)")
    return None


def fmt_index(r):
    """一层: compact 索引行 (~60 字符, 对标其 search 每结果 50-100 token)。"""
    # F11 展示诚实: 旧报告 transfer>1.0 (clamp前版本产物) 显示压到 1.00, KB 原值不动。
    tv = r['transfer'] if isinstance(r["transfer"], (int, float)) else None
    tr = f"{min(tv, 1.0):.2f}" if tv is not None else "-"
    k = "K" if r["kept"] else "D"
    g = r.get("gain", "no_gain")
    return f"{r['key']} {k} t={tr} g={g} v/h={r['visible_n']}/{r['hidden_n']} mix={r['seed_mix']}"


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
         "gain": "retained_gain",
         "visible_n": 3, "hidden_n": 2, "visible_score": 0.7, "hidden_score": 0.7,
         "discard": None, "seed_mix": "all",
         "kept_n": 2, "kept_binary": 2, "kept_trend": 0, "kept_unknown": 0}
    assert "cycle_9 K t=1.00" in fmt_index(r), fmt_index(r)
    assert "g=retained_gain" in fmt_index(r), fmt_index(r)
    # F11: 旧报告 transfer>1.0 显示压到 1.00 (KB 原值不动, 判据用原值)。
    r_big = dict(r, transfer=1.077)
    assert "t=1.00" in fmt_index(r_big), fmt_index(r_big)
    # 缺 gain 键的老行 ⇒ fmt 不炸, 回退 no_gain (与 Rust #[serde(default)] 同语义)。
    r_old = dict(r)
    del r_old["gain"]
    assert "g=no_gain" in fmt_index(r_old), fmt_index(r_old)
    # build_rows 归一化: VariantCase → snake_case, 缺键 → no_gain。
    reps = [(1, "cycle_1", {"kept": True, "kept_ids": [], "transfer_ratio": 1.0,
            "gain_level": "RetainedGain", "visible_count": 3, "hidden_count": 1,
            "visible_score": 0.7, "hidden_score": 0.7}),
            (2, "cycle_2", {"kept": False, "kept_ids": [],
            "visible_count": 2, "hidden_count": 0})]
    b = build_rows(reps, set(), set())
    assert b[0]["gain"] == "retained_gain", b[0]
    assert b[1]["gain"] == "no_gain", b[1]
    # R4 停滞 tripwire: 5 轮全 kept 无 improver ⇒ 告警; 含 improver ⇒ 静默;
    # 混入 deferred ⇒ 不计入, 不足 5 轮有效结论 ⇒ 静默。
    stag_rows = [{"kept": True, "gain": "retained_gain", "discard": None} for _ in range(5)]
    assert check_stagnation(stag_rows) is not None
    ok_rows = stag_rows[:4] + [{"kept": True, "gain": "improver_gain", "discard": None}]
    assert check_stagnation(ok_rows) is None
    mixed = stag_rows[:3] + [{"kept": False, "gain": "no_gain",
                              "discard": "deferred: 2 nourishment < min 4"}] * 2
    assert check_stagnation(mixed) is None
    # R7 背离 tripwire: 3 轮 visible 高 + transfer 极低 ⇒ 告警; 混入 kept ⇒ 静默。
    div_rows = [{"kept": False, "gain": "task_gain", "discard": "transfer_ratio 0.200 < min 0.800",
                 "visible_score": 0.8, "transfer": 0.2} for _ in range(3)]
    assert check_divergence(div_rows) is not None
    ok_div = div_rows[:2] + [{"kept": True, "gain": "retained_gain", "discard": None,
                              "visible_score": 0.8, "transfer": 1.0}]
    assert check_divergence(ok_div) is None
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
        # R4: 改进机制停滞 tripwire (advisory, 非红门)。
        stag = check_stagnation(rows)
        if stag:
            warnings.append(stag)
        # R7: 可见-hidden 系统性背离 tripwire (advisory, 非红门)。
        div = check_divergence(rows)
        if div:
            warnings.append(div)
    for r in rows:
        if r["kept_unknown"]:
            warnings.append(f"{r['key']}: kept_ids 有 {r['kept_unknown']} 个回查不到来源 (键已删或跨库? 证据链断裂)")

    if args.json:
        print(json.dumps({"cycles": rows, "warnings": warnings}, ensure_ascii=False, indent=1))
        return 0 if not (args.strict and warnings) else 1

    print(f"# RSI cycle 趋势 (n={n})")
    print(f"{'key':<24}{'kept':<6}{'transfer':<9}{'gain':<14}{'vis/hid':<9}{'mix':<8}kept构成(bin/trend/?)")
    for r in rows:
        # F11 同上: 显示压到 1.00 (三连降判据用原值, 不动)。
        tv = r['transfer'] if isinstance(r["transfer"], (int, float)) else None
        tr = f"{min(tv, 1.0):.3f}" if tv is not None else "-"
        vh = f"{r['visible_n']}/{r['hidden_n']}"
        print(f"{r['key']:<24}{str(r['kept']):<6}{tr:<9}{str(r.get('gain', 'no_gain')):<14}{vh:<9}{str(r['seed_mix']):<8}"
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
