#!/usr/bin/env python3
"""nt_necessity_report — P2 影子必要性闸门账的「可机械替换率下界」报表（只读，纯 stdlib）。

## 字段来源

消费 gateway 影子账（JSONL，一行一事件），事件形状由
`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/necessity.rs`
的 `necessity_event_line()`（约 115-137 行）定义：

    {"ts":<u64 ms>,"event":"necessity_shadow","provider":"<str>","model":"<str>",
     "msg_count":<int>,"tools_declared":<int>,"prompt_chars":<int>,"stream":<bool>,
     "resp_kind":"tool_only|mixed|text|empty","tool_calls":<int>,"content_chars":<int>}

默认路径 `~/.neotrix/llm_egress.jsonl`（与出口账同文件，故必须按
`event=="necessity_shadow"` 过滤）；`--file` 或环境变量
`NEOTRIX_NECESSITY_LOG` 可改道。若 `NEOTRIX_NECESSITY_LOG` 为 `0`/`off`
（gateway 侧显式关闭影子账），本脚本报错退出而非静默读默认文件。

## 「下界」口径

- `resp_kind=="tool_only"` = 响应无正文（`content_chars==0`）且至少一个
  tool call —— 这类响应不含自然语言内容，路由层在原理上可完全机械地产生，
  无需模型生成文本。`tool_only / 有效事件数` 即**可机械替换率下界**：
  ① `mixed`/`text` 中仍可能含有可机械化的部分，故真实可替换率只会更高；
  ② 流式分类按块观测保守聚合（不重组分片，见 `classify_stream_aggregate`），
  可能低估 tool_only；③ 分母刻意取「有效事件数」，跳过行（坏行/非本事件）
  不进分母，避免格式噪声稀释比例。
- 时间窗口按事件 `ts`（毫秒，UTC 日）过滤，`--since/--until` 均含首尾日。
  跳过行计数是**全文件**口径（它们没有可信 ts），窗口外有效事件单独计入
  `filtered_out_of_window`，不混入 `skipped`。
- 坏行判定：JSON 解析失败、非对象、缺任一必填字段、`ts` 非非负整数、
  `stream` 非布尔、`resp_kind` 不在四值枚举内、计数字段非非负整数。
  未知枚举一律计坏行，让 schema 漂移可见而非静默归零。

## 用法

    python3 plugins/scripts/ops/nt_necessity_report.py
    python3 plugins/scripts/ops/nt_necessity_report.py --by-model
    python3 plugins/scripts/ops/nt_necessity_report.py --since 2026-10-19 --json
    python3 plugins/scripts/ops/nt_necessity_report.py --file /tmp/x.jsonl --by-model
    python3 plugins/scripts/ops/nt_necessity_report.py --selftest

退出码：0 正常（含空文件）；2 文件缺失/不可读/日期非法/影子账被关闭。
"""
import argparse
import datetime
import json
import os
import re
import sys
from pathlib import Path

EVENT = "necessity_shadow"
DEFAULT_LOG = "~/.neotrix/llm_egress.jsonl"
DAY_MS = 86_400_000
KINDS = ("tool_only", "mixed", "text", "empty")
COUNTERS = ("msg_count", "tools_declared", "prompt_chars", "tool_calls", "content_chars")
REQUIRED = (
    "ts",
    "event",
    "provider",
    "model",
    "msg_count",
    "tools_declared",
    "prompt_chars",
    "stream",
    "resp_kind",
    "tool_calls",
    "content_chars",
)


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


def resolve_window(since: str, until: str):
    """CLI 日期串 → (since_ms, until_ms) 半开区间 [since, until+1日)。

    两端均可为 None。until 含当日 ⇒ 上界取次日 00:00。
    since 不早于 until 抛 ValueError。
    """
    since_ms = parse_day(since) if since else None
    until_ms = (parse_day(until) + DAY_MS) if until else None
    if since_ms is not None and until_ms is not None and since_ms >= until_ms:
        raise ValueError(f"--since({since}) 不早于 --until({until})，区间为空")
    return since_ms, until_ms


def resolve_input_path(cli_path):
    """--file > NEOTRIX_NECESSITY_LOG > 默认出口账。显式关闭时抛 ValueError。"""
    if cli_path:
        return Path(cli_path).expanduser()
    env = os.environ.get("NEOTRIX_NECESSITY_LOG")
    if env is not None:
        v = env.strip()
        if v == "0" or v.lower() == "off":
            raise ValueError(
                "NEOTRIX_NECESSITY_LOG 为 0/off：gateway 侧影子账已关闭，无数据可报"
                "（可用 --file 显式指定其它账本）"
            )
        if v:
            return Path(v).expanduser()
    return Path(DEFAULT_LOG).expanduser()


def _valid_event(ev: dict) -> bool:
    """严格校验必要事件形状；未知枚举/类型漂移一律判坏行。"""
    if any(k not in ev for k in REQUIRED):
        return False
    ts = ev["ts"]
    if isinstance(ts, bool) or not isinstance(ts, int) or ts < 0:
        return False
    if not isinstance(ev["stream"], bool):
        return False
    if ev["resp_kind"] not in KINDS:
        return False
    if not isinstance(ev["provider"], str) or not isinstance(ev["model"], str):
        return False
    for k in COUNTERS:
        v = ev[k]
        if isinstance(v, bool) or not isinstance(v, int) or v < 0:
            return False
    return True


def classify_line(line: str):
    """单行 → ('event', obj) | ('bad', None) | ('other', None)。

    'other' = 合法 JSON 且是带字符串 event 的对象，但不是 necessity_shadow。
    'bad' = 解析失败 / 非对象 / 缺 event / 本事件但字段不合规。
    """
    s = line.strip()
    if not s:
        return "bad", None
    try:
        obj = json.loads(s)
    except (json.JSONDecodeError, ValueError):
        return "bad", None
    if not isinstance(obj, dict):
        return "bad", None
    if not isinstance(obj.get("event"), str):
        return "bad", None
    if obj["event"] != EVENT:
        return "other", None
    if not _valid_event(obj):
        return "bad", None
    return "event", obj


def _new_bucket() -> dict:
    return {
        "events": 0,
        "kinds": {k: 0 for k in KINDS},
        "stream": 0,
        "non_stream": 0,
        "totals": {k: 0 for k in COUNTERS},
    }


def _add(bucket: dict, ev: dict) -> None:
    bucket["events"] += 1
    bucket["kinds"][ev["resp_kind"]] += 1
    if ev["stream"]:
        bucket["stream"] += 1
    else:
        bucket["non_stream"] += 1
    for k in COUNTERS:
        bucket["totals"][k] += ev[k]


def _pct(part: int, whole: int) -> float:
    return round(part / whole * 100.0, 1) if whole else 0.0


def _finalize(bucket: dict) -> dict:
    n = bucket["events"]
    return {
        "events": n,
        "replaceable_lower_bound_pct": _pct(bucket["kinds"]["tool_only"], n),
        "kinds": {
            k: {"count": bucket["kinds"][k], "pct": _pct(bucket["kinds"][k], n)}
            for k in KINDS
        },
        "stream": {
            "stream": bucket["stream"],
            "non_stream": bucket["non_stream"],
            "stream_pct": _pct(bucket["stream"], n),
        },
        "totals": dict(bucket["totals"]),
        "averages": {
            k: (round(v / n, 1) if n else 0.0) for k, v in bucket["totals"].items()
        },
    }


def _window_dict(since_ms, until_ms):
    if since_ms is None and until_ms is None:
        return None
    w = {"tz": "UTC"}
    if since_ms is not None:
        w["since"] = _ms_to_day(since_ms)
    if until_ms is not None:
        w["until"] = _ms_to_day(until_ms - DAY_MS)
    return w


def collect_source_files(path):
    """现役账本 + 同目录轮转兄弟（按轮转时间升序，现役最后）。

    轮转名由 Rust `observability::rotate_telemetry_at` 产出：
    `<stem>.<ms>.<pid>.<ext>`。影子账与出口账同文件（默认），故必须同样归集，
    否则轮转后「可机械替换率」会静默少计。只认该形态，无关文件不吞。
    """
    p = Path(path)
    parent = p.parent
    stem = p.stem if p.suffix else p.name
    if not stem or not parent.is_dir():
        return [p] if p.is_file() else []
    pat = re.compile(
        r"^" + re.escape(stem) + r"\.(\d+)\.(\d+)" + re.escape(p.suffix) + r"$"
    )
    rotated = []
    for cand in parent.iterdir():
        m = pat.match(cand.name)
        if m and cand.is_file():
            rotated.append(((int(m.group(1)), int(m.group(2))), cand))
    rotated.sort(key=lambda item: item[0])
    files = [cand for _, cand in rotated]
    if p.is_file():
        files.append(p)
    return files


def analyze_file(path, since_ms=None, until_ms=None, by_model: bool = False) -> dict:
    """流式读取账本并聚合；坏行不崩溃。文件缺失/非普通文件抛 OSError 子类。

    2026-10-19：自动归集同目录轮转兄弟（见 `collect_source_files`）；
    现役文件刚轮转未重建时仍可对历史出报表。
    """
    p = Path(path)
    if p.exists() and not p.is_file():
        raise IsADirectoryError(f"不是普通文件: {p}")
    files = collect_source_files(p)
    if not files:
        raise FileNotFoundError(f"账本不存在: {p}")

    total = _new_bucket()
    models = {}
    bad = 0
    other = 0
    filtered = 0

    for fp in files:
        with fp.open("r", encoding="utf-8", errors="replace") as fh:
            for raw in fh:
                kind, ev = classify_line(raw)
                if kind == "bad":
                    bad += 1
                    continue
                if kind == "other":
                    other += 1
                    continue
                ts = ev["ts"]
                if since_ms is not None and ts < since_ms:
                    filtered += 1
                    continue
                if until_ms is not None and ts >= until_ms:
                    filtered += 1
                    continue
                _add(total, ev)
                if by_model:
                    key = (ev["provider"], ev["model"])
                    _add(models.setdefault(key, _new_bucket()), ev)

    res = {
        "schema": "necessity-report.v1",
        "file": str(p),
        "files": len(files),
        "event": EVENT,
        "window": _window_dict(since_ms, until_ms),
        **_finalize(total),
        "skipped": {"bad": bad, "other_event": other, "total": bad + other},
        "filtered_out_of_window": filtered,
    }
    if by_model:
        rows = []
        for (provider, model), bucket in models.items():
            row = {
                "provider": provider,
                "model": model,
                "label": f"{provider}/{model}" if provider else model,
            }
            row.update(_finalize(bucket))
            rows.append(row)
        rows.sort(key=lambda r: (-r["events"], r["label"]))
        res["models"] = rows
    return res


def print_text(res: dict) -> None:
    rotated = res.get("files", 1) - 1
    note = f" (+{rotated} rotated)" if rotated > 0 else ""
    print(f"[necessity-report] file={res['file']}{note}")
    w = res["window"]
    if w:
        print(
            f"  window              since={w.get('since', '-')}"
            f" until={w.get('until', '-')} (UTC 含首尾日; 按事件 ts)"
        )
    else:
        print("  window              all")
    print(f"  events              {res['events']:,}")
    print(f"  resp_kind           {'count':>8}      pct")
    for k in KINDS:
        row = res["kinds"][k]
        print(f"    {k:<16} {row['count']:>8,}  {row['pct']:>6.1f}%")
    print(
        f"  tool_only lower bound {res['replaceable_lower_bound_pct']:.1f}%"
        "  (可机械替换率下界 = tool_only / events)"
    )
    s = res["stream"]
    print(
        f"  stream              {s['stream']:,} stream / {s['non_stream']:,} non-stream"
        f" ({s['stream_pct']:.1f}% stream)"
    )
    sk = res["skipped"]
    print(
        f"  skipped             {sk['total']:,}"
        f"  (bad={sk['bad']:,} other_event={sk['other_event']:,})"
    )
    if res["filtered_out_of_window"]:
        print(f"  filtered            {res['filtered_out_of_window']:,}  (窗口外有效事件)")
    av = res["averages"]
    print(
        f"  avg prompt/tool     {av['prompt_chars']:,.1f} chars / {av['tool_calls']:,.1f} calls"
    )
    if "models" in res:
        print("\n  by-model:")
        for row in res["models"]:
            to = row["kinds"]["tool_only"]
            print(
                f"    {row['label']:<32.32} events {row['events']:>6,}"
                f"  tool_only {to['count']:>6,} ({row['replaceable_lower_bound_pct']:>5.1f}%)"
                f"  stream {row['stream']['stream']:,}/{row['stream']['non_stream']:,}"
            )


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        description="P2 影子必要性闸门账：可机械替换率下界报表（只读）"
    )
    ap.add_argument(
        "--file",
        default=None,
        help=f"账本路径（默认 $NEOTRIX_NECESSITY_LOG 或 {DEFAULT_LOG}）",
    )
    ap.add_argument("--since", metavar="YYYY-MM-DD", help="只统计该日(UTC)起（含当日）")
    ap.add_argument("--until", metavar="YYYY-MM-DD", help="只统计到该日(UTC)（含当日）")
    ap.add_argument("--by-model", action="store_true", help="按 provider/model 分组")
    ap.add_argument("--json", action="store_true", dest="as_json", help="输出 JSON")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    try:
        since_ms, until_ms = resolve_window(args.since, args.until)
    except ValueError as exc:
        print(f"[necessity-report] {exc}", file=sys.stderr)
        return 2

    try:
        path = resolve_input_path(args.file)
    except ValueError as exc:
        print(f"[necessity-report] {exc}", file=sys.stderr)
        return 2

    try:
        res = analyze_file(path, since_ms, until_ms, args.by_model)
    except FileNotFoundError:
        print(f"[necessity-report] 账本不存在: {path}", file=sys.stderr)
        print(
            f"[necessity-report] 影子账默认写 {DEFAULT_LOG}；可用 --file 或 "
            "NEOTRIX_NECESSITY_LOG 指定，并确认必要性影子闸门已开启。",
            file=sys.stderr,
        )
        return 2
    except IsADirectoryError:
        print(f"[necessity-report] 不是普通文件: {path}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"[necessity-report] 读取失败: {path}: {exc}", file=sys.stderr)
        return 2

    if args.as_json:
        print(json.dumps(res, ensure_ascii=False, indent=2))
    else:
        print_text(res)
    return 0


def selftest() -> int:
    """合成夹具自证：比例精确值 / since 过滤 / 坏行计数 / by-model 分组。"""
    import tempfile

    ok = True

    def chk(name, got, want):
        nonlocal ok
        if got != want:
            ok = False
            print(f"[necessity-selftest] FAIL {name}: got={got!r} want={want!r}")

    # —— 日期解析 / 窗口（字面量断言，独立于夹具构造）——
    chk("parse_day_since", parse_day("2026-10-19"), 1_792_368_000_000)
    chk(
        "resolve_window",
        resolve_window("2026-10-19", "2026-10-20"),
        (1_792_368_000_000, 1_792_540_800_000),
    )
    for bad, name in (
        ("2026-13-99", "parse_day_invalid"),
        ("2026/10/19", "parse_day_shape"),
        ("2026-1-1", "parse_day_short"),
    ):
        try:
            parse_day(bad)
            ok = False
            print(f"[necessity-selftest] FAIL {name}: 未抛 ValueError")
        except ValueError:
            pass
    try:
        resolve_window("2026-10-20", "2026-10-19")
        ok = False
        print("[necessity-selftest] FAIL window_inverted: 未抛 ValueError")
    except ValueError:
        pass

    # —— 夹具：10 条有效事件（2 条窗口外 + 8 条窗口内）+ 5 坏行 + 1 非本事件 ——
    OLD = 1_790_812_800_000  # 2026-10-01T00:00:00Z
    SINCE = 1_792_368_000_000  # 2026-10-19T00:00:00Z

    def ev(ts, kind, provider="alpha", model="m1", stream=False):
        tool_only = kind == "tool_only"
        return json.dumps(
            {
                "ts": ts,
                "event": EVENT,
                "provider": provider,
                "model": model,
                "msg_count": 2,
                "tools_declared": 3,
                "prompt_chars": 100,
                "stream": stream,
                "resp_kind": kind,
                "tool_calls": 1 if kind in ("tool_only", "mixed") else 0,
                "content_chars": 0 if tool_only else 20,
            }
        )

    events = [
        # 窗口外：alpha tool_only + beta text（若 since 失效，tool_only 会变 6）
        ev(OLD, "tool_only", "alpha", "m1"),
        ev(OLD + 3_600_000, "text", "beta", "m2", stream=True),
        # 窗口内 alpha：5 条，4 条 tool_only（80.0%），2 条 stream
        ev(SINCE + 0, "tool_only", "alpha", "m1", stream=True),
        ev(SINCE + 60_000, "tool_only", "alpha", "m1", stream=True),
        ev(SINCE + 120_000, "tool_only", "alpha", "m1"),
        ev(SINCE + 180_000, "tool_only", "alpha", "m1"),
        ev(SINCE + 240_000, "text", "alpha", "m1"),
        # 窗口内 beta：3 条，1 条 tool_only（33.3%），1 条 stream
        ev(SINCE + 300_000, "tool_only", "beta", "m2"),
        ev(SINCE + 360_000, "mixed", "beta", "m2", stream=True),
        ev(SINCE + 420_000, "empty", "beta", "m2"),
    ]
    bad_lines = [
        "not-json {",  # 解析失败
        "[]",  # 非对象
        json.dumps({"ts": SINCE, "event": EVENT, "provider": "alpha", "model": "m1"}),  # 缺字段
        ev(SINCE + 480_000, "weird"),  # 未知 resp_kind
        "",  # 空行
    ]
    other = json.dumps({"ts": SINCE, "event": "egress", "provider": "x"})

    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "egress.jsonl"
        path.write_text("\n".join(events + bad_lines + [other]) + "\n", encoding="utf-8")

        # —— 全量：tool_only 6/10 = 60.0%（精确值）——
        allr = analyze_file(path)
        chk("all_events", allr["events"], 10)
        chk("all_tool_only", allr["kinds"]["tool_only"]["count"], 6)
        chk("all_bound", allr["replaceable_lower_bound_pct"], 60.0)
        chk(
            "all_kind_counts",
            {k: allr["kinds"][k]["count"] for k in KINDS},
            {"tool_only": 6, "mixed": 1, "text": 2, "empty": 1},
        )
        chk("all_skipped_bad", allr["skipped"]["bad"], 5)
        chk("all_skipped_other", allr["skipped"]["other_event"], 1)
        chk("all_skipped_total", allr["skipped"]["total"], 6)
        chk("all_filtered", allr["filtered_out_of_window"], 0)
        chk(
            "all_stream",
            (allr["stream"]["stream"], allr["stream"]["non_stream"], allr["stream"]["stream_pct"]),
            (4, 6, 40.0),
        )

        # —— since 过滤：窗口外 2 条剔除，tool_only 必须从 6 降到 5 ——
        wr = analyze_file(path, since_ms=SINCE)
        chk("win_events", wr["events"], 8)
        chk("win_tool_only", wr["kinds"]["tool_only"]["count"], 5)
        chk("win_bound", wr["replaceable_lower_bound_pct"], 62.5)
        chk("win_filtered", wr["filtered_out_of_window"], 2)
        chk(
            "win_stream",
            (wr["stream"]["stream"], wr["stream"]["non_stream"], wr["stream"]["stream_pct"]),
            (3, 5, 37.5),
        )
        chk("win_window", wr["window"], {"tz": "UTC", "since": "2026-10-19"})

        # —— until 含当日：until=2026-10-19 ⇒ 10 条全收；until=2026-10-18 ⇒ 只剩 2 条旧事件 ——
        chk("until_same_day_events", analyze_file(path, None, SINCE + DAY_MS)["events"], 10)
        zr = analyze_file(path, None, SINCE)
        chk("until_empty_events", zr["events"], 2)
        chk("until_empty_bound", zr["replaceable_lower_bound_pct"], 50.0)
        chk("until_empty_stream_pct", zr["stream"]["stream_pct"], 50.0)

        # —— by-model 分组计数（窗口内）：alpha 5，beta 3 ——
        bm = analyze_file(path, since_ms=SINCE, by_model=True)
        chk("bm_len", len(bm["models"]), 2)
        chk("bm_labels", [r["label"] for r in bm["models"]], ["alpha/m1", "beta/m2"])
        chk(
            "bm_events",
            [r["events"] for r in bm["models"]],
            [5, 3],
        )
        chk(
            "bm_tool_only",
            [r["kinds"]["tool_only"]["count"] for r in bm["models"]],
            [4, 1],
        )
        chk(
            "bm_bounds",
            [r["replaceable_lower_bound_pct"] for r in bm["models"]],
            [80.0, 33.3],
        )
        chk(
            "bm_events_sum",
            sum(r["events"] for r in bm["models"]),
            bm["events"],
        )

        # JSON 输出可序列化（stdout 纯 JSON 的前置条件）
        chk(
            "json_roundtrip",
            json.loads(json.dumps(bm))["replaceable_lower_bound_pct"],
            62.5,
        )

        # —— 空文件：0 且除零安全 ——
        empty = Path(tmp) / "empty.jsonl"
        empty.write_text("", encoding="utf-8")
        er = analyze_file(empty, by_model=True)
        chk("empty_events", er["events"], 0)
        chk("empty_bound", er["replaceable_lower_bound_pct"], 0.0)
        chk("empty_skipped", er["skipped"], {"bad": 0, "other_event": 0, "total": 0})
        chk("empty_models", er["models"], [])

        # —— 缺失文件必须抛（main 映射为 rc=2）——
        missing = Path(tmp) / "nope.jsonl"
        try:
            analyze_file(missing)
            ok = False
            print("[necessity-selftest] FAIL missing_file: 未抛 FileNotFoundError")
        except FileNotFoundError:
            pass

    # —— 轮转归集：影子账与出口账同文件，轮转后不得少计 ——
    with tempfile.TemporaryDirectory() as rot_tmp:
        rot_dir = Path(rot_tmp)
        rot_main = rot_dir / "egress.jsonl"
        rot_a = rot_dir / "egress.1700000000000.111.jsonl"
        rot_b = rot_dir / "egress.1700000000001.222.jsonl"
        rot_main.write_text(ev(SINCE, "text") + "\n", encoding="utf-8")
        rot_a.write_text(ev(SINCE, "tool_only") + "\n", encoding="utf-8")
        rot_b.write_text(ev(SINCE, "tool_only") + "\n", encoding="utf-8")
        (rot_dir / "egress_new.jsonl").write_text(
            ev(SINCE, "text") + "\n", encoding="utf-8"
        )
        chk(
            "rotated_files_collected",
            [f.name for f in collect_source_files(rot_main)],
            [rot_a.name, rot_b.name, rot_main.name],
        )
        rot_res = analyze_file(rot_main)
        chk("rotated_files_count", rot_res["files"], 3)
        chk("rotated_events", rot_res["events"], 3)
        chk("rotated_tool_only", rot_res["kinds"]["tool_only"]["count"], 2)
        # 现役文件刚被轮转、尚未重建：仍可对历史出报表
        rot_main.unlink()
        chk("rotated_only_files", len(collect_source_files(rot_main)), 2)
        chk("rotated_only_events", analyze_file(rot_main)["events"], 2)

    print(f"[necessity-selftest] {'PASS' if ok else 'FAIL'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
