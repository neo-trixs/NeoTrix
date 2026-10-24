#!/usr/bin/env python3
"""给「未接线规格」批注补上 nt-unwired-spec 机器标记。

背景：2026-10-21 实测 248 处批注只有中文描述「未接线规格」而**没有**
`nt-unwired-spec` 机器标记 ⇒ 棘轮门（check_unwired_spec_ratchet.py）
数不到它们 ⇒ 「门绿但事实变」的盲区。

本脚本只改注释行，不动代码语义：
  把 `/// 未接线规格（...）` 改成 `/// 未接线规格（...）（nt-unwired-spec）`
  或 `// 未接线规格 ...` 改成 `// 未接线规格 ... (nt-unwired-spec)`

幂等：已含 marker 的行跳过。
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
ROOTS = ["neotrix-core", "crates"]
MARKER = "nt-unwired-spec"

# 匹配含「未接线规格」但**不含** marker 的注释行
COMMENT_RE = re.compile(r"^(\s*//[/!]?\s*)(.*未接线规格.*)$")


def fix_file(path: Path) -> int:
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return 0
    if "未接线规格" not in text:
        return 0

    lines = text.splitlines(keepends=True)
    changed = 0
    out = []
    for ln in lines:
        if "未接线规格" in ln and MARKER not in ln:
            m = COMMENT_RE.match(ln.rstrip("\n"))
            if m:
                prefix, body = m.group(1), m.group(2)
                # 在行尾追加 marker（保留原换行）
                stripped_end = "\n" if ln.endswith("\n") else ""
                out.append(f"{prefix}{body}（{MARKER}）{stripped_end}")
                changed += 1
                continue
        out.append(ln)

    if changed:
        path.write_text("".join(out), encoding="utf-8")
    return changed


def main() -> int:
    total_files = 0
    total_lines = 0
    for root_name in ROOTS:
        root = REPO / root_name
        if not root.is_dir():
            continue
        for p in root.rglob("*.rs"):
            n = fix_file(p)
            if n:
                total_files += 1
                total_lines += n
                print(f"  {p.relative_to(REPO)}: +{n}")
    print(f"\n共 {total_files} 个文件、{total_lines} 行补上 {MARKER}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
