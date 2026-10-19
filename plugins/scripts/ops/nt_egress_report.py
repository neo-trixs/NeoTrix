#!/usr/bin/env python3
"""nt_egress_report — NeoTrix LLM 出口账（egress ledger）聚合报表（只读，纯 stdlib）。

## 账本 schema 来源

每行一条 JSON，由
`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/observability.rs`
「Egress telemetry」小节的 `egress_event_line()` 产出：

    {"ts":<u64 ms>,"provider":"<str>","model":"<str>","success":<bool>,
     "latency_ms":<int>,"tokens":<int>,"prompt_tokens":<int>,
     "completion_tokens":<int>,"cache_read_tokens":<int>,
     "cache_write_tokens":<int>,"usage_reported":<bool>,
     "cost_usd":<number|null>,"phase":"normal|aggressive_retry"}

路径：`NEOTRIX_EGRESS_LOG`（`0`/`off` 关闭）优先，否则
`~/.neotrix/llm_egress.jsonl`。同一文件还可能混有 `necessity.rs` 的
`necessity_shadow` 事件（带 `event` 键）——本脚本按 `event` 过滤，只统计
出口调用行，避免把影子账算成调用（`other_event_lines` 可对账）。

## 「unknown ≠ 0」口径（本脚本存在的理由）

`usage_reported`（新键，可能缺席）区分「真的 0」与「没报」：
- 显式 `"usage_reported": true`  ⇒ 用量可信（即使是 0）。
- 显式 `"usage_reported": false` ⇒ 用量未知，计入 `usage_missing_calls`。
- 缺席 ⇒ 任一 `tokens` / `prompt_tokens` / `completion_tokens` > 0 视为
  true，否则视为**未知**（不是 0）。缓存字段不参与推断。
`cost_usd: null` 表示「模型牌价未知」，计入 `cost_unknown_calls`，
⛔ 不是免费；`cost_usd: 0.0` 且 `usage_reported=true` 才是 `free_calls`。
`cost_usd_sum` 只累加非 null 值（全未知 ⇒ 0.0，须与计数器合读）。
因此 `calls` 不一定等于 `free + paid`：还有「cost=0 但用量未知」与
「cost=null」两类，分别落在 `usage_missing_calls` / `cost_unknown_calls`。

## 其它口径

- `--since` / `--by day` 用 `ts` 换算出的**本地日历日**（since 含当日），
  与账本 ts 的 UTC 毫秒语义不同；跨时区复跑日键可能不同。
- `success` 仅字面 `true` 计成功；缺失/其它类型计失败。
- 缺数字段按 0；负数/NaN/Inf 按 0；`latency_avg_ms` 分母是 calls
  （缺 latency 的调用以 0 参与），`latency_p95_ms` 用 nearest-rank。
- `success_rate` 是百分数（0–100，一位小数）。
- 排序：`cost_usd_sum` 降序 → `calls` 降序 → 组名升序；`--top` 只截断
  展示，不影响 totals，也不影响按天的时间顺序（天组同样按成本排序）。
- 坏行 = JSON 解析失败或非对象，计 `malformed_lines`；空行另计
  `blank_lines`。两者均为全文件口径（没有可信 ts）。
- `--by model` 仅按 model 归并（不同 provider 的同名模型会合并）。

用法：

    python3 plugins/scripts/ops/nt_egress_report.py
    python3 plugins/scripts/ops/nt_egress_report.py --by provider --since 2026-10-19
    python3 plugins/scripts/ops/nt_egress_report.py --by day --json --top 0
    python3 plugins/scripts/ops/nt_egress_report.py --path /tmp/egress.jsonl
    python3 plugins/scripts/ops/nt_egress_report.py --selftest

退出码：0 正常（含账本缺失 / 出口账关闭）；2 参数或 IO 错误。
"""
import argparse
import datetime
import json
import math
import os
import sys
from pathlib import Path

DEFAULT_LOG = "~/.neotrix/llm_egress.jsonl"
DAY_MS = 86_400_000
UNKNOWN = "(unknown)"
GROUP_MODES = ("provider", "model", "day")


def _number(value):
    """JSON 值 → 非负数字；缺失/布尔/NaN/Inf/负数一律 0。"""
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return 0
    if isinstance(value, float) and not math.isfinite(value):
        return 0
    return value if value > 0 else 0


def _int_field(value):
    return int(_number(value))


def _text_field(value):
    """provider/model 非字符串或空串 → UNKNOWN（不臆造）。"""
    return value if isinstance(value, str) and value else UNKNOWN


def _cost_field(ev):
    """cost_usd → float | None；None 表示未知（null/缺失/非数字/负数）。"""
    value = ev.get("cost_usd")
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    if isinstance(value, float) and not math.isfinite(value):
        return None
    if value < 0:
        return None
    return float(value)


def _usage_reported(ev, tokens, prompt_tokens, completion_tokens):
    """显式键优先；缺席时按 tokens/prompt/completion 任一 > 0 推断。"""
    explicit = ev.get("usage_reported")
    if isinstance(explicit, bool):
        return explicit
    return tokens > 0 or prompt_tokens > 0 or completion_tokens > 0


def local_day(ts_ms):
    """UNIX 毫秒 → 本地日历日 'YYYY-MM-DD'；越界 ts 退化为 epoch 日。"""
    try:
        return datetime.datetime.fromtimestamp(ts_ms / 1000.0).strftime("%Y-%m-%d")
    except (OverflowError, OSError, ValueError):
        return "1970-01-01"


def _group_label(ev, ts, by):
    if by == "day":
        return local_day(ts)
    if by == "provider":
        return _text_field(ev.get("provider"))
    return _text_field(ev.get("model"))


def _new_stats():
    return {
        "calls": 0,
        "successes": 0,
        "latency_sum": 0,
        "latencies": [],
        "prompt_tokens": 0,
        "completion_tokens": 0,
        "cache_read_tokens": 0,
        "cache_write_tokens": 0,
        "cost_usd_sum": 0.0,
        "cost_unknown_calls": 0,
        "usage_missing_calls": 0,
        "free_calls": 0,
        "paid_calls": 0,
    }


def _add_event(stats, ev, ts):
    stats["calls"] += 1
    if ev.get("success") is True:
        stats["successes"] += 1

    latency = _int_field(ev.get("latency_ms"))
    stats["latency_sum"] += latency
    stats["latencies"].append(latency)

    tokens = _int_field(ev.get("tokens"))
    prompt = _int_field(ev.get("prompt_tokens"))
    completion = _int_field(ev.get("completion_tokens"))
    cache_read = _int_field(ev.get("cache_read_tokens"))
    cache_write = _int_field(ev.get("cache_write_tokens"))
    stats["prompt_tokens"] += prompt
    stats["completion_tokens"] += completion
    stats["cache_read_tokens"] += cache_read
    stats["cache_write_tokens"] += cache_write

    reported = _usage_reported(ev, tokens, prompt, completion)
    if not reported:
        stats["usage_missing_calls"] += 1

    cost = _cost_field(ev)
    if cost is None:
        stats["cost_unknown_calls"] += 1
    else:
        stats["cost_usd_sum"] += cost
        if cost > 0:
            stats["paid_calls"] += 1
        elif cost == 0.0 and reported:
            stats["free_calls"] += 1


def _p95(latencies):
    """nearest-rank p95（空集 → 0，不除零）。"""
    if not latencies:
        return 0
    ordered = sorted(latencies)
    rank = max(1, (95 * len(ordered) + 99) // 100)
    return ordered[rank - 1]


def _finalize(stats):
    calls = stats["calls"]
    return {
        "calls": calls,
        "successes": stats["successes"],
        "failures": calls - stats["successes"],
        "success_rate": round(stats["successes"] / calls * 100.0, 1) if calls else 0.0,
        "latency_avg_ms": round(stats["latency_sum"] / calls, 1) if calls else 0.0,
        "latency_p95_ms": _p95(stats["latencies"]),
        "prompt_tokens": stats["prompt_tokens"],
        "completion_tokens": stats["completion_tokens"],
        "cache_read_tokens": stats["cache_read_tokens"],
        "cache_write_tokens": stats["cache_write_tokens"],
        "cost_usd_sum": round(stats["cost_usd_sum"], 6),
        "cost_unknown_calls": stats["cost_unknown_calls"],
        "usage_missing_calls": stats["usage_missing_calls"],
        "free_calls": stats["free_calls"],
        "paid_calls": stats["paid_calls"],
    }


def sort_rows(rows):
    """cost desc → calls desc → group asc（确定性输出）。"""
    return sorted(
        rows, key=lambda r: (-r["cost_usd_sum"], -r["calls"], r["group"])
    )


def analyze_file(path, by="model", since=None, top=20):
    """流式聚合账本；坏行/空行不崩溃。缺失文件抛 FileNotFoundError。"""
    if by not in GROUP_MODES:
        raise ValueError(f"未知分组维度: {by!r}")
    p = Path(path).expanduser()
    if not p.exists():
        raise FileNotFoundError(f"账本不存在: {p}")
    if not p.is_file():
        raise IsADirectoryError(f"不是普通文件: {p}")

    counters = {
        "lines_total": 0,
        "blank_lines": 0,
        "malformed_lines": 0,
        "other_event_lines": 0,
        "filtered_out_of_window": 0,
    }
    total = _new_stats()
    groups = {}

    with p.open("r", encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            counters["lines_total"] += 1
            line = raw.strip()
            if not line:
                counters["blank_lines"] += 1
                continue
            try:
                ev = json.loads(line)
            except (json.JSONDecodeError, ValueError):
                counters["malformed_lines"] += 1
                continue
            if not isinstance(ev, dict):
                counters["malformed_lines"] += 1
                continue

            # 同一文件混有 necessity_shadow 等事件 ⇒ 非 egress 行不计调用。
            # 当前 egress_event_line 无 event 键；兼容将来显式 "egress"。
            event = ev.get("event")
            if isinstance(event, str) and event != "egress":
                counters["other_event_lines"] += 1
                continue

            ts = _int_field(ev.get("ts"))
            if since is not None and local_day(ts) < since:
                counters["filtered_out_of_window"] += 1
                continue

            _add_event(total, ev, ts)
            group = _group_label(ev, ts, by)
            _add_event(groups.setdefault(group, _new_stats()), ev, ts)

    rows = [{"group": name, **_finalize(stats)} for name, stats in groups.items()]
    rows = sort_rows(rows)
    shown = rows if top == 0 else rows[:top]
    totals = _finalize(total)
    return {
        "schema": "egress-report.v1",
        "file": str(p),
        "by": by,
        "since": since,
        "top": top,
        "totals": totals,
        "groups": shown,
        "groups_total": len(rows),
        "groups_shown": len(shown),
        "valid_calls": totals["calls"],
        **counters,
    }


def print_table(res):
    print(f"[egress-report] file={res['file']}")
    window = (
        f"since={res['since']} (本地日, 含当日)" if res["since"] else "since=all"
    )
    print(
        f"  by={res['by']}  {window}"
        f"  groups={res['groups_total']} shown={res['groups_shown']}"
    )
    print(
        f"  lines={res['lines_total']} valid_calls={res['valid_calls']}"
        f" blank={res['blank_lines']} malformed={res['malformed_lines']}"
        f" other_event={res['other_event_lines']}"
        f" filtered={res['filtered_out_of_window']}"
    )
    t = res["totals"]
    print(
        f"  totals calls={t['calls']} ok={t['successes']} fail={t['failures']}"
        f" rate={t['success_rate']:.1f}% avg={t['latency_avg_ms']:.1f}ms"
        f" p95={t['latency_p95_ms']}ms cost_usd={t['cost_usd_sum']:.6f}"
        f" cost_unknown={t['cost_unknown_calls']}"
        f" usage_missing={t['usage_missing_calls']}"
        f" free={t['free_calls']} paid={t['paid_calls']}"
    )
    print(
        f"  tokens prompt={t['prompt_tokens']}"
        f" completion={t['completion_tokens']}"
        f" cache_read={t['cache_read_tokens']}"
        f" cache_write={t['cache_write_tokens']}"
    )
    if not res["groups"]:
        print("  (no calls)")
        return

    print()
    print(
        f"  {'group':<30} {'calls':>6} {'ok':>5} {'fail':>5} {'rate%':>6}"
        f" {'avg_ms':>9} {'p95_ms':>8} {'prompt':>9} {'compl':>9}"
        f" {'cache_r':>9} {'cache_w':>9} {'cost_usd':>12}"
        f" {'cost?':>6} {'usage?':>6} {'free':>5} {'paid':>5}"
    )
    for row in res["groups"]:
        label = row["group"]
        if len(label) > 30:
            label = label[:27] + "..."
        print(
            f"  {label:<30} {row['calls']:>6} {row['successes']:>5}"
            f" {row['failures']:>5} {row['success_rate']:>6.1f}"
            f" {row['latency_avg_ms']:>9.1f} {row['latency_p95_ms']:>8}"
            f" {row['prompt_tokens']:>9} {row['completion_tokens']:>9}"
            f" {row['cache_read_tokens']:>9} {row['cache_write_tokens']:>9}"
            f" {row['cost_usd_sum']:>12.6f}"
            f" {row['cost_unknown_calls']:>6}"
            f" {row['usage_missing_calls']:>6}"
            f" {row['free_calls']:>5} {row['paid_calls']:>5}"
        )
    print(
        "  (cost?=cost_unknown_calls  usage?=usage_missing_calls；"
        "cost_usd 只含非 null 牌价)"
    )


def _date_arg(value):
    try:
        if len(value) != 10:
            raise ValueError
        parsed = datetime.date.fromisoformat(value)
        if parsed.isoformat() != value:
            raise ValueError
    except ValueError as exc:
        raise argparse.ArgumentTypeError(
            f"非法日期（须 YYYY-MM-DD）: {value!r}"
        ) from exc
    return value


def _top_arg(value):
    try:
        parsed = int(value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError(f"非法 --top: {value!r}") from exc
    if parsed < 0:
        raise argparse.ArgumentTypeError("--top 必须 >= 0（0 = 全部）")
    return parsed


def resolve_path(cli_path):
    """返回 (Path, None) | (None, 关闭原因)；显式 --path 优先于环境变量。"""
    if cli_path:
        return Path(cli_path).expanduser(), None
    env = os.environ.get("NEOTRIX_EGRESS_LOG")
    if env is not None:
        value = env.strip()
        if value == "0" or value.lower() == "off":
            return None, "NEOTRIX_EGRESS_LOG=0/off"
        if value:
            return Path(value).expanduser(), None
    return Path(DEFAULT_LOG).expanduser(), None


def main(argv=None):
    ap = argparse.ArgumentParser(
        description="NeoTrix LLM 出口账聚合报表（只读，纯 stdlib）"
    )
    ap.add_argument(
        "--path",
        default=None,
        help=f"账本路径（默认 $NEOTRIX_EGRESS_LOG 或 {DEFAULT_LOG}）",
    )
    ap.add_argument(
        "--by",
        choices=GROUP_MODES,
        default="model",
        help="分组维度（默认 model）",
    )
    ap.add_argument(
        "--since", type=_date_arg, metavar="YYYY-MM-DD", help="只统计本地日 >= 该日"
    )
    ap.add_argument(
        "--top", type=_top_arg, default=20, metavar="N", help="只展示前 N 组（0=全部）"
    )
    ap.add_argument("--json", action="store_true", dest="as_json", help="输出 JSON")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    path, disabled = resolve_path(args.path)
    if disabled:
        print(
            f"[egress-report] {disabled}：出口账已关闭，无数据可报",
            file=sys.stderr,
        )
        return 0

    try:
        res = analyze_file(path, by=args.by, since=args.since, top=args.top)
    except FileNotFoundError:
        print(f"[egress-report] 账本不存在: {path}", file=sys.stderr)
        print(
            f"[egress-report] 尚未产生出口事件（gateway 默认写 {DEFAULT_LOG}）；"
            "可用 --path 或 NEOTRIX_EGRESS_LOG 指定。",
            file=sys.stderr,
        )
        return 0
    except IsADirectoryError:
        print(f"[egress-report] 不是普通文件: {path}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"[egress-report] 读取失败: {path}: {exc}", file=sys.stderr)
        return 2

    if args.as_json:
        print(json.dumps(res, ensure_ascii=False, indent=2, sort_keys=False))
    else:
        print_table(res)
    return 0


# ═══════════════════════════════════════════════════════════════════
# Selftest — 合成夹具（不读外部文件）
# ═══════════════════════════════════════════════════════════════════
BASE = 1_792_411_200_000  # 2026-10-19T12:00:00Z（避开本地日界，跨时区稳定）


def _mk(ts, provider="alpha", model="m-fast", **overrides):
    ev = {
        "ts": ts,
        "provider": provider,
        "model": model,
        "success": True,
        "latency_ms": 100,
        "tokens": 1000,
        "prompt_tokens": 800,
        "completion_tokens": 200,
        "cache_read_tokens": 100,
        "cache_write_tokens": 0,
        "cost_usd": 0.0,
        "phase": "normal",
    }
    ev.update(overrides)
    return json.dumps(ev)


def selftest():
    import tempfile

    ok = True

    def chk(name, got, want):
        nonlocal ok
        if got != want:
            ok = False
            print(f"[egress-selftest] FAIL {name}: got={got!r} want={want!r}")

    d0 = local_day(BASE)
    d1 = local_day(BASE + DAY_MS)
    d_old = local_day(BASE - 3 * DAY_MS)
    chk("fixture_days_distinct", (d0 != d1, d0 != d_old), (True, True))

    lines = [
        # alpha/m-fast — D0：5 calls（1 免费 / 1 付费 / 1 null cost / 2 用量未知）
        _mk(BASE),  # A1: cost 0 + usage 推断 true ⇒ free
        "not-json {",  # malformed
        _mk(
            BASE + 1_000,
            success=False,
            latency_ms=300,
            tokens=500,
            prompt_tokens=400,
            completion_tokens=100,
            cache_read_tokens=0,
            cache_write_tokens=50,
            cost_usd=0.0025,
        ),  # A2: paid
        "",  # blank
        _mk(
            BASE + 2_000,
            latency_ms=200,
            tokens=200,
            prompt_tokens=200,
            completion_tokens=0,
            cache_read_tokens=0,
            cost_usd=None,
            usage_reported=True,
        ),  # A3: null cost（未知牌价，不是免费）
        # beta/m-pro — D1：2 calls 在窗口内
        _mk(
            BASE + DAY_MS,
            provider="beta",
            model="m-pro",
            latency_ms=1_000,
            tokens=10,
            prompt_tokens=5,
            completion_tokens=5,
            cache_read_tokens=0,
            cost_usd=0.01,
        ),  # B1: paid
        json.dumps(
            {
                "ts": BASE + 500,
                "event": "necessity_shadow",
                "provider": "alpha",
                "model": "m-fast",
                "msg_count": 2,
            }
        ),  # 兄弟事件：必须被过滤
        _mk(
            BASE + 3_000,
            latency_ms=400,
            tokens=0,
            prompt_tokens=0,
            completion_tokens=0,
            cache_read_tokens=0,
            cost_usd=0.0,
            usage_reported=False,
        ),  # A4: 显式未报用量（cost=0 也不算 free）
        "[]",  # malformed（非对象）
        _mk(
            BASE + DAY_MS + 1_000,
            provider="beta",
            model="m-pro",
            latency_ms=3_000,
            tokens=0,
            prompt_tokens=0,
            completion_tokens=0,
            cache_read_tokens=0,
            cost_usd=0.0,
        ),  # B2: 无 usage_reported 且全 0 ⇒ 推断未知
        _mk(
            BASE - 3 * DAY_MS,
            provider="beta",
            model="m-pro",
            success=False,
            latency_ms=5_000,
            tokens=50,
            prompt_tokens=0,
            completion_tokens=50,
            cache_read_tokens=0,
            cost_usd=0.02,
        ),  # B3: 窗口外
        json.dumps(
            {
                "ts": BASE + 4_000,
                "provider": "alpha",
                "model": "m-fast",
                "success": True,
                "cost_usd": 0.0,
            }
        ),  # A5: 缺全部数字段（按 0）+ usage 推断未知
        '{"ts": ',  # malformed（截断）
    ]

    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "egress.jsonl"
        path.write_text("\n".join(lines) + "\n", encoding="utf-8")

        # —— 全量（无 since）：8 calls，精确合计 ——
        allr = analyze_file(path)
        t = allr["totals"]
        chk("all_calls", t["calls"], 8)
        chk("all_successes", t["successes"], 6)
        chk("all_failures", t["failures"], 2)
        chk("all_success_rate", t["success_rate"], 75.0)
        chk("all_latency_avg", t["latency_avg_ms"], 1250.0)
        chk("all_latency_p95", t["latency_p95_ms"], 5000)
        chk("all_prompt_tokens", t["prompt_tokens"], 1405)
        chk("all_completion_tokens", t["completion_tokens"], 355)
        chk("all_cache_read", t["cache_read_tokens"], 100)
        chk("all_cache_write", t["cache_write_tokens"], 50)
        chk("all_cost_sum", t["cost_usd_sum"], 0.0325)
        chk("all_cost_unknown", t["cost_unknown_calls"], 1)
        chk("all_usage_missing", t["usage_missing_calls"], 3)
        chk("all_free", t["free_calls"], 1)
        chk("all_paid", t["paid_calls"], 3)
        chk("all_malformed", allr["malformed_lines"], 3)
        chk("all_blank", allr["blank_lines"], 1)
        chk("all_other_event", allr["other_event_lines"], 1)
        chk("all_valid_calls", allr["valid_calls"], 8)
        chk("all_lines_total", allr["lines_total"], 13)

        # —— --by model（默认）：beta/m-pro 成本更高排前 ——
        bym = analyze_file(path, by="model")
        chk("bym_order", [r["group"] for r in bym["groups"]], ["m-pro", "m-fast"])
        fast = bym["groups"][1]
        pro = bym["groups"][0]
        chk(
            "model_fast",
            (
                fast["calls"],
                fast["successes"],
                fast["failures"],
                fast["success_rate"],
                fast["latency_avg_ms"],
                fast["latency_p95_ms"],
                fast["prompt_tokens"],
                fast["completion_tokens"],
                fast["cache_read_tokens"],
                fast["cache_write_tokens"],
                fast["cost_usd_sum"],
                fast["cost_unknown_calls"],
                fast["usage_missing_calls"],
                fast["free_calls"],
                fast["paid_calls"],
            ),
            (5, 4, 1, 80.0, 200.0, 400, 1400, 300, 100, 50, 0.0025, 1, 2, 1, 1),
        )
        chk(
            "model_pro",
            (
                pro["calls"],
                pro["successes"],
                pro["failures"],
                pro["success_rate"],
                pro["latency_avg_ms"],
                pro["latency_p95_ms"],
                pro["prompt_tokens"],
                pro["completion_tokens"],
                pro["cost_usd_sum"],
                pro["cost_unknown_calls"],
                pro["usage_missing_calls"],
                pro["free_calls"],
                pro["paid_calls"],
            ),
            (3, 2, 1, 66.7, 3000.0, 5000, 5, 55, 0.03, 0, 1, 0, 2),
        )

        # —— --by provider ——
        byp = analyze_file(path, by="provider")
        chk("byp_order", [r["group"] for r in byp["groups"]], ["beta", "alpha"])
        chk(
            "byp_calls",
            [r["calls"] for r in byp["groups"]],
            [3, 5],
        )

        # —— --by day（本地日）：全量含窗口外旧日，排序仍是成本 desc ——
        byd = analyze_file(path, by="day")
        chk("byd_order", [r["group"] for r in byd["groups"]], [d_old, d1, d0])
        by_day = {r["group"]: r for r in byd["groups"]}
        day1 = by_day[d1]
        day0 = by_day[d0]
        chk(
            "day_d1",
            (
                day1["calls"],
                day1["success_rate"],
                day1["latency_avg_ms"],
                day1["latency_p95_ms"],
                day1["prompt_tokens"],
                day1["completion_tokens"],
                day1["cost_usd_sum"],
                day1["usage_missing_calls"],
                day1["paid_calls"],
            ),
            (2, 100.0, 2000.0, 3000, 5, 5, 0.01, 1, 1),
        )
        chk(
            "day_d0",
            (
                day0["calls"],
                day0["success_rate"],
                day0["latency_p95_ms"],
                day0["cost_usd_sum"],
                day0["free_calls"],
            ),
            (5, 80.0, 400, 0.0025, 1),
        )
        chk(
            "day_old",
            (
                by_day[d_old]["calls"],
                by_day[d_old]["successes"],
                by_day[d_old]["latency_p95_ms"],
                by_day[d_old]["completion_tokens"],
                by_day[d_old]["cost_usd_sum"],
                by_day[d_old]["paid_calls"],
            ),
            (1, 0, 5000, 50, 0.02, 1),
        )

        # —— --since（含当日）：窗口外 B3 被剔除 ——
        win = analyze_file(path, since=d0)
        w = win["totals"]
        chk("since_calls", w["calls"], 7)
        chk("since_successes", w["successes"], 6)
        chk("since_failures", w["failures"], 1)
        chk("since_rate", w["success_rate"], 85.7)
        chk("since_avg", w["latency_avg_ms"], 714.3)
        chk("since_p95", w["latency_p95_ms"], 3000)
        chk("since_prompt", w["prompt_tokens"], 1405)
        chk("since_completion", w["completion_tokens"], 305)
        chk("since_cost", w["cost_usd_sum"], 0.0125)
        chk("since_unknown_cost", w["cost_unknown_calls"], 1)
        chk("since_usage_missing", w["usage_missing_calls"], 3)
        chk("since_free", w["free_calls"], 1)
        chk("since_paid", w["paid_calls"], 2)
        chk("since_filtered", win["filtered_out_of_window"], 1)

        # —— since 之后：0 调用且不除零 ——
        future = (datetime.date.fromisoformat(d1) + datetime.timedelta(days=1)).isoformat()
        empty = analyze_file(path, since=future)
        et = empty["totals"]
        chk(
            "since_future_zero",
            (
                et["calls"],
                et["success_rate"],
                et["latency_avg_ms"],
                et["latency_p95_ms"],
                et["cost_usd_sum"],
                empty["groups"],
                empty["filtered_out_of_window"],
            ),
            (0, 0.0, 0.0, 0, 0.0, [], 8),
        )

        # —— --top 只截断展示，totals 不变 ——
        top1 = analyze_file(path, since=d0, top=1)
        chk(
            "top1",
            (
                len(top1["groups"]),
                top1["groups_total"],
                top1["groups_shown"],
                top1["totals"]["calls"],
            ),
            (1, 2, 1, 7),
        )

        # —— 排序：成本 desc → calls desc → 名称 asc ——
        chk(
            "sort_order",
            [
                r["group"]
                for r in sort_rows(
                    [
                        {"group": "b", "cost_usd_sum": 0.0, "calls": 2},
                        {"group": "a", "cost_usd_sum": 0.0, "calls": 2},
                        {"group": "c", "cost_usd_sum": 0.0, "calls": 3},
                        {"group": "d", "cost_usd_sum": 0.01, "calls": 1},
                    ]
                )
            ],
            ["d", "c", "a", "b"],
        )

        # —— 空文件 / 纯坏行：不崩溃、不除零 ——
        empty_path = Path(tmp) / "empty.jsonl"
        empty_path.write_text("", encoding="utf-8")
        er = analyze_file(empty_path, by="day")
        chk(
            "empty_file",
            (
                er["totals"]["calls"],
                er["totals"]["success_rate"],
                er["totals"]["latency_p95_ms"],
                er["groups"],
            ),
            (0, 0.0, 0, []),
        )
        bad_path = Path(tmp) / "bad.jsonl"
        bad_path.write_text("x\n[]\n", encoding="utf-8")
        br = analyze_file(bad_path)
        chk(
            "bad_only",
            (br["totals"]["calls"], br["malformed_lines"]),
            (0, 2),
        )

        # —— 缺失文件必须抛（main 映射为 clean exit 0）——
        try:
            analyze_file(Path(tmp) / "missing.jsonl")
            ok = False
            print("[egress-selftest] FAIL missing_file: 未抛 FileNotFoundError")
        except FileNotFoundError:
            pass

    # —— 路径解析：env off / env path / 显式 --path 优先 ——
    saved = os.environ.get("NEOTRIX_EGRESS_LOG")
    try:
        os.environ["NEOTRIX_EGRESS_LOG"] = "off"
        chk("env_off", resolve_path(None), (None, "NEOTRIX_EGRESS_LOG=0/off"))
        os.environ["NEOTRIX_EGRESS_LOG"] = "0"
        chk("env_zero", resolve_path(None), (None, "NEOTRIX_EGRESS_LOG=0/off"))
        os.environ["NEOTRIX_EGRESS_LOG"] = "/tmp/egress-env.jsonl"
        env_path, env_reason = resolve_path(None)
        chk("env_path", (str(env_path), env_reason), ("/tmp/egress-env.jsonl", None))
        explicit_path, explicit_reason = resolve_path("/tmp/egress-explicit.jsonl")
        chk(
            "explicit_wins",
            (str(explicit_path), explicit_reason),
            ("/tmp/egress-explicit.jsonl", None),
        )
        os.environ["NEOTRIX_EGRESS_LOG"] = ""
        default_path, default_reason = resolve_path(None)
        chk(
            "env_empty_default",
            (str(default_path), default_reason),
            (str(Path(DEFAULT_LOG).expanduser()), None),
        )
    finally:
        if saved is None:
            os.environ.pop("NEOTRIX_EGRESS_LOG", None)
        else:
            os.environ["NEOTRIX_EGRESS_LOG"] = saved

    print("SELFTEST PASS" if ok else "SELFTEST FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
