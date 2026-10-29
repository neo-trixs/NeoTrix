#!/usr/bin/env python3
"""nt_cron_gate.py — NaturalCron 风格 DAG 触发器门（≤30 行，Python stdlib）。

吸收来源：hugoj0s3/NaturalCron（人类可读 cron → DAG 触发，MIT）。
用途：把 `every day at 9am except sunday` 这类自然语言 cron 解析为
`nt_workflow.rs` DAG 节点参数，供 `with_params_and_persistence` / `with_params`
调用。只做“可判定”的基础表达式与 except 字段判断，不抄码。
"""

import re
import sys


def parse_natural_cron(text: str) -> tuple[str, str] | None:
    """解析自然语言 cron 为 (cron_expr, except_field)。

    支持：every <day> at <hh:mm> except <weekday>，或 at <hamm> 格式。
    返回：(cron_expr, except_day)；不支持则返回 None。
    """
    m = re.match(
        r"^every\s+(monday|tuesday|wednesday|thursday|friday|saturday|sunday|day)"
        r"\s+at\s+(\d{1,2})(?::(\d{2}))?\s*(am|pm)?"
        r"(?:\s+except\s+(monday|tuesday|wednesday|thursday|friday|saturday|sunday))?$",
        text.strip(),
        re.I,
    )
    if not m:
        return None
    day, hh, mm, ampm, except_day = m.groups()
    minute = mm if mm else "00"
    hour = int(hh)
    if ampm:
        ampm = ampm.lower()
        if ampm == "pm" and hour != 12:
            hour += 12
        if ampm == "am" and hour == 12:
            hour = 0
    cron_expr = f"{minute} {hour:02d} * * {day.lower()}"
    return cron_expr, (except_day.lower() if except_day else "")


def main() -> int:
    if len(sys.argv) < 2:
        print("用法: python3 nt_cron_gate.py '<自然语言cron>'", file=sys.stderr)
        return 2
    result = parse_natural_cron(sys.argv[1])
    if result is None:
        print(f"不支持的 cron 表达式: {sys.argv[1]}", file=sys.stderr)
        return 1
    cron_expr, except_day = result
    print(f"cron={cron_expr} except={except_day}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
