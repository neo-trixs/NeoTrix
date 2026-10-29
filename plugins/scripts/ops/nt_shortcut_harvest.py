#!/usr/bin/env python3
"""nt_shortcut_harvest.py — Hallmark shortcut: 注释收割器（≤30 行，Python stdlib）。

吸收来源：Nutlope/hallmark（sloplint waiver ledger，MIT）。
用途：汇总散在仓内的 `shortcut:` 注释，输出集中清单，对照
`check-commit-attribution.sh` 归属判据。只做“发现”与“汇总”，不改代码。
输出格式：
  file:line | shortcut: <事> + 何时回访
"""

import re
import sys
from pathlib import Path

SHORTCUT_RE = re.compile(r"shortcut:\s*(.+)")


def harvest(root: Path) -> list[tuple[str, int, str]]:
    """收集 root 下所有 .rs / .py / .md 文件中的 shortcut: 注释。"""
    found: list[tuple[str, int, str]] = []
    for p in root.rglob("*"):
        if p.is_file() and p.suffix in {".rs", ".py", ".md"} and "target" not in p.parts:
            try:
                text = p.read_text(encoding="utf-8", errors="ignore")
            except OSError:
                continue
            for i, line in enumerate(text.splitlines(), 1):
                m = SHORTCUT_RE.search(line)
                if m:
                    found.append((str(p.relative_to(root)), i, m.group(1).strip()))
    return found


def main() -> int:
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")
    found = harvest(root)
    if not found:
        print("未找到 shortcut: 注释")
        return 0
    for f, ln, msg in found:
        print(f"{f}:{ln} | shortcut: {msg}")
    print(f"\n共 {len(found)} 处 shortcut: 注释")
    return 0


if __name__ == "__main__":
    sys.exit(main())
