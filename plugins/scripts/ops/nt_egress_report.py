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
     "cost_usd":<number|null>,"phase":"normal|aggressive_retry",
     # 2026-10-19 新增键（旧行缺席；向后兼容，见下文两节）：
     "estimated_cost_usd":<number|null>,  # 牌价估算（模型未知/未报用量 ⇒ null）
     "provider_cost_usd":<number|null>,   # 供应商账单实值（当前 = OpenRouter usage.cost）
     "cost_source":"provider_reported"|"list_price_estimate"|"unknown",
     # 2026-10-20 新增键（旧行缺席 ⇒ 按「未上报」而非「节省 0」处理）：
     "shrink_kind":"none|json|log|mixed",
     "shrink_messages":<int>,             # 实际被替换的 Role::Tool 消息数
     "shrink_original_chars":<int>,       # Unicode 标量数（chars().count()），非 UTF-8 字节
     "shrink_kept_chars":<int>,
     "shrink_saved_chars":<int>}          # = original - kept（Rust 端派生）

路径：`NEOTRIX_EGRESS_LOG`（`0`/`off` 关闭）优先，否则
`~/.neotrix/llm_egress.jsonl`。同一文件还可能混有 `necessity.rs` 的
`necessity_shadow` 事件（带 `event` 键）——本脚本按 `event` 过滤，只统计
出口调用行，避免把影子账算成调用（`other_event_lines` 可对账）。

2026-10-19 起 Rust 端按 `NEOTRIX_EGRESS_MAX_BYTES`（默认 64 MiB）轮转，
轮转名 = `<stem>.<ms>.<pid>.<ext>`（例 `llm_egress.1760900000123.4242.jsonl`）。
本脚本**自动归集同目录轮转兄弟**（只认该形态，`egress_new.jsonl` 之类的
无关文件不会被吞进总量）；现役文件刚被轮转、尚未重建时，仍可对轮转历史
出报表。输出 `files` 字段给出实际读取的文件数。

## 「unknown ≠ 0」口径（本脚本存在的理由）

`usage_reported`（新键，可能缺席）区分「真的 0」与「没报」：
- 显式 `"usage_reported": true`  ⇒ 用量可信（即使是 0）。
- 显式 `"usage_reported": false` ⇒ 用量未知，计入 `usage_missing_calls`。
- 缺席 ⇒ 任一 `tokens` / `prompt_tokens` / `completion_tokens` > 0 视为
  true，否则视为**未知**（不是 0）。缓存字段不参与推断。
`cost_usd: null` 表示计费值全无（provider 未报且牌价未知），计入
`cost_unknown_calls`，不是免费；`cost_usd: 0.0` 且 `usage_reported=true`
才是 `free_calls`。`cost_usd_sum` 只累加非 null 值（全未知 ⇒ 0.0，须与
计数器合读）。因此 `calls` 不一定等于 `free + paid`：还有「cost=0 但用量
未知」与「cost=null」两类，分别落在 `usage_missing_calls` /
`cost_unknown_calls`。

## `cost_usd` 语义（2026-10-19 扩展；向后兼容）

- **新行**（带新键）：`cost_usd` = **best billing value** =
  `provider_cost_usd` 在场取之，否则 `estimated_cost_usd`，否则 null。
- **旧行**（无新键）：`cost_usd` 仍是牌价估算（旧契约），语义不变；
  拆分字段派生为 null（不臆造）。
- 既有桶（`cost_usd_sum` / `cost_unknown_calls` / `usage_missing_calls` /
  `free_calls` / `paid_calls`）只依赖 `cost_usd` 与 `usage_reported` ⇒ 对
  旧行的输出与扩展前逐字节一致（向后兼容的判据）。

## 成本拆分口径（新增聚合）

- `provider_cost_sum` = Σ `provider_cost_usd`（键在场且为合法非负数的行）。
- `estimated_cost_sum` = Σ **实际走估算通道的计费额**；两拆分互斥、无重叠，
  合起来铺满 `cost_usd_sum`：
  - 新行 provider 缺席 ⇒ 计 `estimated_cost_usd`；
  - 旧行（无新键，**可辨识类**）⇒ 数字型 `cost_usd` 即牌价估算
    （旧契约：非 null `cost_usd` 来自牌价，null 才是「牌价未知」）；
  - provider 在场的行 ⇒ **不计**并存的 `estimated_cost_usd`
    （它只是参考牌价，计了会与 `provider_cost_sum` 双重计数）；
  - `cost_usd` 为 null 的新行 ⇒ 估算键在场也不计（未证明被计费）。
- **恒等式** `cost_usd_sum == provider_cost_sum + estimated_cost_sum`：
  对 producer 一致行精确成立；自相矛盾行（如 `cost_usd` 与拆分值不符、或
  provider 有值而 `cost_usd` 为 null）留下残差 —— 表内 cost identity 行的
  `delta` 如实显示，不隐藏。
- 来源计数器三源互斥、**全覆盖**：恒有
  `calls == provider_reported_calls + list_price_calls + cost_source_unknown_calls`。
- `cost_source` 裁决（**数字是证据、标签是声称**）：显式键仅在「不被数值
  证据矛盾」时采信：
  - 数值能定源 ⇒ 一律用数值：`provider_cost_usd` 在场 ⇒
    `provider_reported`；否则 `estimated_cost_usd` 在场或 `cost_usd` 为
    数字 ⇒ `list_price_estimate`；三者皆无 ⇒ `unknown`；
  - 数值全空 ⇒ 采信合法显式键（金额贡献仍为 0），否则 `unknown`；
  - 例：显式 `provider_reported` 但 provider 键缺席且存在估算数字 ⇒ 计
    `list_price_estimate`（矛盾时数值胜）；非枚举值的显式键按缺席处理。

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
import re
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


COST_SOURCES = ("provider_reported", "list_price_estimate", "unknown")


def _cost_field(ev, key="cost_usd"):
    """ev[key] → float | None；None 表示未知（null/缺失/非数字/负数/NaN/Inf）。"""
    value = ev.get(key)
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    if isinstance(value, float) and not math.isfinite(value):
        return None
    if value < 0:
        return None
    return float(value)


def _cost_source(ev, provider, estimate, best):
    """成本来源裁决（三源互斥全覆盖）。

    数字是证据、标签是声称：显式 cost_source 仅在「不被数值证据矛盾」时
    采信（数值全空 ⇒ 无证据可矛盾；数值在场 ⇒ 一律用数值结论）。
    """
    if provider is not None:
        derived = "provider_reported"
    elif estimate is not None or best is not None:
        derived = "list_price_estimate"
    else:
        derived = "unknown"
    explicit = ev.get("cost_source")
    if derived == "unknown" and explicit in COST_SOURCES:
        return explicit
    return derived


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


# 上下文组成带（顺序与 Rust 侧 nt_context_composition::BANDS 一致）。
CTX_BANDS = ("system", "tools", "user", "assistant", "tool")


def _fmt_ctx(d):
    """组成带紧凑打印：system=100,tools=200,..."""
    return ",".join(f"{band}={d.get(band, 0)}" for band in CTX_BANDS)


def _ctx_shares(tokens):
    """各带 token 占比（%）；无锚定数据时全 0。"""
    total = sum(tokens.values())
    if not total:
        return {band: 0.0 for band in CTX_BANDS}
    return {band: round(tokens[band] * 100.0 / total, 1) for band in CTX_BANDS}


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
        "provider_reported_calls": 0,
        "provider_cost_sum": 0.0,
        "estimated_cost_sum": 0.0,
        "list_price_calls": 0,
        "cost_source_unknown_calls": 0,
        # 出口上下文压缩：reported 是分母（旧行无 shrink_* 键 ⇒ 未上报）。
        "shrink_reported_calls": 0,
        "shrink_calls": 0,
        "shrink_saved_chars": 0,
        "shrink_original_chars": 0,
        "shrink_kept_chars": 0,
        # 上下文组成账（吸收 dsh-context 的组成分带）：reported 是分母
        # （旧行无 ctx_composition 键 ⇒ 未上报，不按 0 算）。
        "ctx_reported_calls": 0,
        "ctx_anchored_calls": 0,
        "ctx_chars": {band: 0 for band in CTX_BANDS},
        "ctx_tokens": {band: 0 for band in CTX_BANDS},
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

    # —— 既有桶：只看 cost_usd（= best billing value）与 usage_reported，
    #    对旧行输出与扩展前逐字节一致（见 docstring）——
    cost = _cost_field(ev)
    if cost is None:
        stats["cost_unknown_calls"] += 1
    else:
        stats["cost_usd_sum"] += cost
        if cost > 0:
            stats["paid_calls"] += 1
        elif cost == 0.0 and reported:
            stats["free_calls"] += 1

    # —— 新增拆分：provider / estimated 通道互斥，合起来铺满 cost_usd_sum ——
    provider = _cost_field(ev, "provider_cost_usd")
    estimate = _cost_field(ev, "estimated_cost_usd")
    source = _cost_source(ev, provider, estimate, cost)
    if source == "provider_reported":
        stats["provider_reported_calls"] += 1
    elif source == "list_price_estimate":
        stats["list_price_calls"] += 1
    else:
        stats["cost_source_unknown_calls"] += 1
    if provider is not None:
        stats["provider_cost_sum"] += provider
    elif cost is not None:
        # 估算通道计费额：新行取 estimated_cost_usd；旧行数字 cost_usd 即估算
        stats["estimated_cost_sum"] += estimate if estimate is not None else cost

    # —— 出口压缩字符账：只有带 shrink_* 键的行算「已上报」；
    #    旧行缺席 ⇒ 分母只含新行，不能把历史账误报成 0 节省。——
    if any(str(key).startswith("shrink_") for key in ev):
        stats["shrink_reported_calls"] += 1
        original = _int_field(ev.get("shrink_original_chars"))
        kept = _int_field(ev.get("shrink_kept_chars"))
        saved = _int_field(ev.get("shrink_saved_chars"))
        if saved == 0 and original >= kept:
            saved = original - kept
        stats["shrink_original_chars"] += original
        stats["shrink_kept_chars"] += kept
        stats["shrink_saved_chars"] += saved
        if saved > 0:
            stats["shrink_calls"] += 1

    # —— 上下文组成账：只有带 ctx_composition 键的行算「已上报」。——
    comp = ev.get("ctx_composition")
    if isinstance(comp, dict):
        stats["ctx_reported_calls"] += 1
        chars = comp.get("chars")
        if isinstance(chars, dict):
            for band in CTX_BANDS:
                stats["ctx_chars"][band] += _int_field(chars.get(band))
        tokens = comp.get("tokens")
        if isinstance(tokens, list) and len(tokens) == len(CTX_BANDS):
            stats["ctx_anchored_calls"] += 1
            for band, value in zip(CTX_BANDS, tokens):
                stats["ctx_tokens"][band] += _int_field(value)


def _p95(latencies):
    """nearest-rank p95（空集 → 0，不除零）。"""
    if not latencies:
        return 0
    ordered = sorted(latencies)
    rank = max(1, (95 * len(ordered) + 99) // 100)
    return ordered[rank - 1]


def _finalize(stats):
    calls = stats["calls"]
    shrink_saved = stats["shrink_saved_chars"]
    shrink_original = stats["shrink_original_chars"]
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
        "provider_reported_calls": stats["provider_reported_calls"],
        "provider_cost_sum": round(stats["provider_cost_sum"], 6),
        "estimated_cost_sum": round(stats["estimated_cost_sum"], 6),
        "list_price_calls": stats["list_price_calls"],
        "cost_source_unknown_calls": stats["cost_source_unknown_calls"],
        "shrink_reported_calls": stats["shrink_reported_calls"],
        "shrink_calls": stats["shrink_calls"],
        "shrink_saved_chars": shrink_saved,
        "shrink_original_chars": shrink_original,
        "shrink_kept_chars": stats["shrink_kept_chars"],
        "shrink_saved_pct": (
            round(shrink_saved / shrink_original * 100.0, 1)
            if shrink_original
            else 0.0
        ),
        "ctx_reported_calls": stats["ctx_reported_calls"],
        "ctx_anchored_calls": stats["ctx_anchored_calls"],
        "ctx_chars": stats["ctx_chars"],
        "ctx_tokens": stats["ctx_tokens"],
        "ctx_shares_pct": _ctx_shares(stats["ctx_tokens"]),
    }


def sort_rows(rows):
    """cost desc → calls desc → group asc（确定性输出）。"""
    return sorted(
        rows, key=lambda r: (-r["cost_usd_sum"], -r["calls"], r["group"])
    )


def collect_source_files(path):
    """现役账本 + 同目录轮转兄弟（按轮转时间升序，现役文件最后）。

    轮转名由 Rust `observability::rotate_telemetry_at` 产出：
    `<stem>.<ms>.<pid>.<ext>`（无扩展名时 `<name>.<ms>.<pid>`）。只认该形态
    ⇒ `egress_new.jsonl` 等无关文件不会被吞进总量。返回**存在**的文件；
    现役文件缺失（刚轮转、尚未重建）时只返回轮转兄弟。
    """
    p = Path(path).expanduser()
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


def analyze_file(path, by="model", since=None, top=20):
    """流式聚合账本；坏行/空行不崩溃。缺失文件抛 FileNotFoundError。

    2026-10-19：自动归集同目录轮转兄弟（见 `collect_source_files`）——
    轮转后总量不丢；现役文件刚被轮转尚未重建时仍可出报表。
    """
    if by not in GROUP_MODES:
        raise ValueError(f"未知分组维度: {by!r}")
    p = Path(path).expanduser()
    if p.exists() and not p.is_file():
        raise IsADirectoryError(f"不是普通文件: {p}")
    files = collect_source_files(p)
    if not files:
        raise FileNotFoundError(f"账本不存在: {p}")

    counters = {
        "lines_total": 0,
        "blank_lines": 0,
        "malformed_lines": 0,
        "other_event_lines": 0,
        "filtered_out_of_window": 0,
    }
    total = _new_stats()
    groups = {}

    for fp in files:
        with fp.open("r", encoding="utf-8", errors="replace") as fh:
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
        "files": len(files),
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
    rotated = res.get("files", 1) - 1
    note = f" (+{rotated} rotated)" if rotated > 0 else ""
    print(f"[egress-report] file={res['file']}{note}")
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
    print(
        f"  cost split: provider_reported={t['provider_reported_calls']}"
        f" (provider_cost_sum={t['provider_cost_sum']:.6f})"
        f" list_price={t['list_price_calls']}"
        f" (estimated_cost_sum={t['estimated_cost_sum']:.6f})"
        f" source_unknown={t['cost_source_unknown_calls']}"
    )
    split_delta = round(
        t["cost_usd_sum"] - t["provider_cost_sum"] - t["estimated_cost_sum"], 6
    )
    print(
        f"  cost identity: cost_usd_sum={t['cost_usd_sum']:.6f}"
        f" = provider+estimate="
        f"{t['provider_cost_sum'] + t['estimated_cost_sum']:.6f}"
        f" (delta={split_delta:.6f})"
    )
    print(
        f"  context composition: reported={t['ctx_reported_calls']}"
        f" anchored={t['ctx_anchored_calls']}"
        f" tokens={_fmt_ctx(t['ctx_tokens'])}"
        f" shares={_fmt_ctx(t['ctx_shares_pct'])}"
    )
    print(
        f"  context shrink: reported={t['shrink_reported_calls']}"
        f" calls={t['shrink_calls']} saved_chars={t['shrink_saved_chars']}"
        f" (orig={t['shrink_original_chars']} kept={t['shrink_kept_chars']}"
        f" pct={t['shrink_saved_pct']:.1f}%)"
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
        f" {'src=p/l/u':>9}"
    )
    for row in res["groups"]:
        label = row["group"]
        if len(label) > 30:
            label = label[:27] + "..."
        src = (
            f"{row['provider_reported_calls']}/{row['list_price_calls']}"
            f"/{row['cost_source_unknown_calls']}"
        )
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
            f" {src:>9}"
        )
    print(
        "  (cost?=cost_unknown_calls  usage?=usage_missing_calls；"
        "src=p/l/u ⇒ provider_reported/list_price_estimate/source_unknown 调用数；"
        "cost_usd 只含非 null 值；拆分金额与恒等式 delta 见上方两行；"
        "分组拆分金额见 --json)"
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
        _mk(
            BASE,
            shrink_kind="json",
            shrink_original_chars=1000,
            shrink_kept_chars=400,
            shrink_saved_chars=600,
            ctx_composition={
                "source": "provider_anchored",
                "anchor_prompt_tokens": 1000,
                "chars": {
                    "system": 100,
                    "tools": 200,
                    "user": 300,
                    "assistant": 100,
                    "tool": 300,
                    "total": 1000,
                },
                "tokens": [100, 200, 300, 100, 300],
            },
        ),  # A1: cost 0 + usage 推断 true ⇒ free；带压缩账 + 组成账（provider 锚定）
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
            shrink_kind="none",
            shrink_original_chars=0,
            shrink_kept_chars=0,
            shrink_saved_chars=0,
        ),  # A3: null cost（未知牌价，不是免费）；已上报但未压缩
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
            shrink_kind="log",
            shrink_original_chars=500,
            shrink_kept_chars=100,
            shrink_saved_chars=400,
            ctx_composition={
                "source": "chars_only",
                "anchor_prompt_tokens": None,
                "chars": {
                    "system": 50,
                    "tools": 50,
                    "user": 100,
                    "assistant": 0,
                    "tool": 0,
                    "total": 200,
                },
                "tokens": None,
            },
        ),  # B1: paid；带压缩账 + 组成账（只有字符，未锚定）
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
        # 旧账本（无新键）拆分：全部数字型 cost_usd 归估算通道，null 归 unknown
        chk("all_provider_reported_calls", t["provider_reported_calls"], 0)
        chk("all_list_price_calls", t["list_price_calls"], 7)
        chk("all_source_unknown_calls", t["cost_source_unknown_calls"], 1)
        chk("all_provider_cost_sum", t["provider_cost_sum"], 0.0)
        chk("all_estimated_cost_sum", t["estimated_cost_sum"], 0.0325)
        chk(
            "all_cost_identity",
            round(t["provider_cost_sum"] + t["estimated_cost_sum"], 6),
            t["cost_usd_sum"],
        )
        chk(
            "all_source_partition",
            t["provider_reported_calls"]
            + t["list_price_calls"]
            + t["cost_source_unknown_calls"],
            t["calls"],
        )
        chk("all_shrink_reported", t["shrink_reported_calls"], 3)
        chk("all_shrink_calls", t["shrink_calls"], 2)
        chk("all_shrink_saved", t["shrink_saved_chars"], 1000)
        chk("all_shrink_original", t["shrink_original_chars"], 1500)
        chk("all_shrink_kept", t["shrink_kept_chars"], 500)
        chk("all_shrink_pct", t["shrink_saved_pct"], 66.7)
        chk(
            "all_shrink_legacy_unreported",
            t["calls"] - t["shrink_reported_calls"],
            5,
        )

        # 上下文组成账：只有带 ctx_composition 键的行算「已上报」；
        # 旧行（无该键）不得被当成 0 组成。
        chk("all_ctx_reported", t["ctx_reported_calls"], 2)
        chk("all_ctx_anchored", t["ctx_anchored_calls"], 1)
        chk("all_ctx_legacy_unreported", t["calls"] - t["ctx_reported_calls"], 6)
        chk("all_ctx_system_tokens", t["ctx_tokens"]["system"], 100)
        chk("all_ctx_user_tokens", t["ctx_tokens"]["user"], 300)
        chk("all_ctx_system_chars", t["ctx_chars"]["system"], 150)
        chk("all_ctx_shares_system", t["ctx_shares_pct"]["system"], 10.0)

        # 表格路径冒烟：新增 cost split / identity 行与 src 列必须真的渲染
        import contextlib
        import io

        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            print_table(allr)
        rendered = buf.getvalue()
        chk(
            "table_new_rows_rendered",
            (
                "cost split:" in rendered,
                "cost identity:" in rendered,
                "context shrink:" in rendered,
                "src=p/l/u" in rendered,
            ),
            (True, True, True, True),
        )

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
        chk(
            "model_fast_split",
            (
                fast["provider_reported_calls"],
                fast["provider_cost_sum"],
                fast["list_price_calls"],
                fast["estimated_cost_sum"],
                fast["cost_source_unknown_calls"],
            ),
            (0, 0.0, 4, 0.0025, 1),
        )
        chk(
            "model_pro_split",
            (
                pro["provider_reported_calls"],
                pro["provider_cost_sum"],
                pro["list_price_calls"],
                pro["estimated_cost_sum"],
                pro["cost_source_unknown_calls"],
            ),
            (0, 0.0, 3, 0.03, 0),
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
        chk(
            "since_split",
            (
                w["provider_reported_calls"],
                w["list_price_calls"],
                w["cost_source_unknown_calls"],
                w["provider_cost_sum"],
                w["estimated_cost_sum"],
            ),
            (0, 6, 1, 0.0, 0.0125),
        )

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

        # —— 新 schema 夹具：provider / estimate-only / legacy / unknown / free ——
        new_lines = [
            # N1: provider_reported（并存牌价估算 0.0035，不得双重计数）
            json.dumps(
                {
                    "ts": BASE,
                    "provider": "gamma",
                    "model": "m-prov",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 1000,
                    "prompt_tokens": 800,
                    "completion_tokens": 200,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "usage_reported": True,
                    "cost_usd": 0.004,
                    "estimated_cost_usd": 0.0035,
                    "provider_cost_usd": 0.004,
                    "cost_source": "provider_reported",
                    "phase": "normal",
                }
            ),
            # N2: 估算行（新键齐全；cost_usd == estimated_cost_usd）
            json.dumps(
                {
                    "ts": BASE + 1_000,
                    "provider": "gamma",
                    "model": "m-est",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 500,
                    "prompt_tokens": 400,
                    "completion_tokens": 100,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "usage_reported": True,
                    "cost_usd": 0.0015,
                    "estimated_cost_usd": 0.0015,
                    "provider_cost_usd": None,
                    "cost_source": "list_price_estimate",
                }
            ),
            # N3: 旧行（无新键）混入同一文件 ⇒ 仍按牌价估算计入 estimated 通道
            json.dumps(
                {
                    "ts": BASE + 2_000,
                    "provider": "gamma",
                    "model": "m-legacy",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 300,
                    "prompt_tokens": 250,
                    "completion_tokens": 50,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "cost_usd": 0.002,
                }
            ),
            # N4: 未知成本（显式 unknown，三键全 null）
            json.dumps(
                {
                    "ts": BASE + 3_000,
                    "provider": "gamma",
                    "model": "m-unknown",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 0,
                    "prompt_tokens": 0,
                    "completion_tokens": 0,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "usage_reported": False,
                    "cost_usd": None,
                    "estimated_cost_usd": None,
                    "provider_cost_usd": None,
                    "cost_source": "unknown",
                }
            ),
            # N5: 免费 0 成本（新键；usage_reported=true ⇒ free_calls）
            json.dumps(
                {
                    "ts": BASE + 4_000,
                    "provider": "gamma",
                    "model": "m-est",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 10,
                    "prompt_tokens": 10,
                    "completion_tokens": 0,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "usage_reported": True,
                    "cost_usd": 0.0,
                    "estimated_cost_usd": 0.0,
                    "provider_cost_usd": None,
                    "cost_source": "list_price_estimate",
                }
            ),
            # N7: 显式标签与数值矛盾（provider_reported 但 provider 缺数）
            # ⇒ 按数值派生为 list_price_estimate（数字是证据、标签是声称）
            json.dumps(
                {
                    "ts": BASE + 5_000,
                    "provider": "gamma",
                    "model": "m-est",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 400,
                    "prompt_tokens": 400,
                    "completion_tokens": 0,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "usage_reported": True,
                    "cost_usd": 0.001,
                    "estimated_cost_usd": 0.001,
                    "provider_cost_usd": None,
                    "cost_source": "provider_reported",
                }
            ),
            # N8: 数值全空 + 显式 provider_reported ⇒ 计入 provider 计数器，
            # 但金额贡献为 0（无证据可矛盾 ⇒ 采信标签）
            json.dumps(
                {
                    "ts": BASE + 6_000,
                    "provider": "gamma",
                    "model": "m-nullcost",
                    "success": True,
                    "latency_ms": 100,
                    "tokens": 0,
                    "prompt_tokens": 0,
                    "completion_tokens": 0,
                    "cache_read_tokens": 0,
                    "cache_write_tokens": 0,
                    "usage_reported": False,
                    "cost_usd": None,
                    "estimated_cost_usd": None,
                    "provider_cost_usd": None,
                    "cost_source": "provider_reported",
                }
            ),
        ]
        new_path = Path(tmp) / "egress_new.jsonl"
        new_path.write_text("\n".join(new_lines) + "\n", encoding="utf-8")

        nr = analyze_file(new_path)
        nt = nr["totals"]
        chk("new_calls", nt["calls"], 7)
        chk("new_successes", nt["successes"], 7)
        chk("new_cost_sum", nt["cost_usd_sum"], 0.0085)
        chk("new_cost_unknown", nt["cost_unknown_calls"], 2)
        chk("new_usage_missing", nt["usage_missing_calls"], 2)
        chk("new_free", nt["free_calls"], 1)
        chk("new_paid", nt["paid_calls"], 4)
        chk("new_provider_reported_calls", nt["provider_reported_calls"], 2)
        chk("new_provider_cost_sum", nt["provider_cost_sum"], 0.004)
        chk("new_list_price_calls", nt["list_price_calls"], 4)
        # N1 并存的 0.0035 若被计入会变成 0.008 ⇒ 该值同时证明「不双重计数」
        chk("new_estimated_cost_sum", nt["estimated_cost_sum"], 0.0045)
        chk("new_source_unknown", nt["cost_source_unknown_calls"], 1)
        chk(
            "new_cost_identity",
            round(nt["provider_cost_sum"] + nt["estimated_cost_sum"], 6),
            nt["cost_usd_sum"],
        )
        chk(
            "new_source_partition",
            nt["provider_reported_calls"]
            + nt["list_price_calls"]
            + nt["cost_source_unknown_calls"],
            nt["calls"],
        )

        nbm = analyze_file(new_path, by="model")
        chk(
            "new_bym_order",
            [r["group"] for r in nbm["groups"]],
            ["m-prov", "m-est", "m-legacy", "m-nullcost", "m-unknown"],
        )
        n_prov, n_est, n_legacy, n_nullcost, n_unknown = nbm["groups"]
        chk(
            "new_group_prov",
            (
                n_prov["calls"],
                n_prov["provider_reported_calls"],
                n_prov["provider_cost_sum"],
                n_prov["list_price_calls"],
                n_prov["estimated_cost_sum"],
                n_prov["cost_source_unknown_calls"],
            ),
            (1, 1, 0.004, 0, 0.0, 0),
        )
        chk(
            "new_group_est",
            (
                n_est["calls"],
                n_est["provider_reported_calls"],
                n_est["list_price_calls"],
                n_est["estimated_cost_sum"],
            ),
            (3, 0, 3, 0.0025),
        )
        chk(
            "new_group_legacy",
            (
                n_legacy["calls"],
                n_legacy["list_price_calls"],
                n_legacy["estimated_cost_sum"],
                n_legacy["provider_cost_sum"],
            ),
            (1, 1, 0.002, 0.0),
        )
        chk(
            "new_group_nullcost_label",
            (
                n_nullcost["provider_reported_calls"],
                n_nullcost["provider_cost_sum"],
                n_nullcost["cost_unknown_calls"],
            ),
            (1, 0.0, 1),
        )
        chk(
            "new_group_unknown",
            (
                n_unknown["cost_source_unknown_calls"],
                n_unknown["list_price_calls"],
                n_unknown["estimated_cost_sum"],
            ),
            (1, 0, 0.0),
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

    # —— 轮转归集（2026-10-19）：现役 + `<stem>.<ms>.<pid>.<ext>`；无关文件不吞 ——
    with tempfile.TemporaryDirectory() as rot_tmp:
        rot_dir = Path(rot_tmp)
        rot_main = rot_dir / "egress.jsonl"
        rot_a = rot_dir / "egress.1700000000000.111.jsonl"
        rot_b = rot_dir / "egress.1700000000001.222.jsonl"
        rot_main.write_text(_mk(BASE, cost_usd=0.01) + "\n", encoding="utf-8")
        rot_a.write_text(_mk(BASE, cost_usd=0.02) + "\n", encoding="utf-8")
        rot_b.write_text(_mk(BASE, cost_usd=0.03) + "\n", encoding="utf-8")
        (rot_dir / "egress_new.jsonl").write_text(
            _mk(BASE, cost_usd=99.0) + "\n", encoding="utf-8"
        )
        chk(
            "rotated_files_collected",
            [f.name for f in collect_source_files(rot_main)],
            [rot_a.name, rot_b.name, rot_main.name],
        )
        rot_res = analyze_file(rot_main)
        chk("rotated_files_count", rot_res["files"], 3)
        chk("rotated_calls", rot_res["valid_calls"], 3)
        chk("rotated_cost", round(rot_res["totals"]["cost_usd_sum"], 6), 0.06)
        # 现役文件刚被轮转、尚未重建：仍可对历史出报表
        rot_main.unlink()
        chk("rotated_only_files", len(collect_source_files(rot_main)), 2)
        chk("rotated_only_calls", analyze_file(rot_main)["valid_calls"], 2)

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
