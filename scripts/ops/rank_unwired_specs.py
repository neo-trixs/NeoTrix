#!/usr/bin/env python3
"""未接线规格分诊器（2026-10-12）—— 把 169 条「填了没人读」变成**可排期的队列**。

# 为什么需要

`check_unwired_spec_ratchet.py` 只保证「不再变大」，但**不告诉人从哪下手**。
本仓已有 169 处 `nt-unwired-spec`（112 个文件），逐条读注释判断代价太高。
本器把每条拆成**证据**，按「消费方是否已存在」分三档：

| 档 | 判据（可复核） | 含义 |
|---|---|---|
| **A** | 所属 struct 在**本文件外**被引用 | 消费方已存在，缺的是**读这个字段的那一行** ⇒ 最便宜 |
| **B** | struct 无外部引用，但所在 crate 有 `bin/` 表面 | 需要先有输出面（如 `doctor`）⇒ 中等 |
| **C** | struct 无外部引用，所在 crate 无 `bin/` 表面 | 纯内部字段，**需先设计消费方** ⇒ 最贵，别盲接 |

# ⛐ 本器不做判断，只摆证据

三档是**启发式**（按 struct 名在仓内的引用面分档），**不是**「该不该做」。
A 档也可能其实不需要接线；C 档也可能恰好有个便宜的读点被人漏看了。
⇒ 输出附判据列，人可复核；分档变化应能追溯。

# 用法

```sh
python3 scripts/ops/rank_unwired_specs.py --tier A
python3 scripts/ops/rank_unwired_specs.py --top 15
```
"""

from __future__ import annotations

import argparse
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MARKER = "nt-unwired-spec"
CRATES = ("crates", "neotrix-core")

FIELD_RE = re.compile(r"^\s*pub\s+(\w+)\s*:")
STRUCT_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+(\w+)")


def has_bin_surface(crate_root: Path) -> bool:
    return (crate_root / "src" / "bin").is_dir() or (crate_root / "src" / "main.rs").is_file()


USAGE_RE = None  # 运行时按类型名构造


def collect() -> list[dict]:
    """抽出每条标记：文件 / struct / 字段 / 该 struct 在**类型位置**被引用的文件。

    ⚠️ 关键修正（2026-10-12）：初版把「同名 struct 的定义数」当引用数 ⇒ 恒为 0，
    A 档永远为空（实测 `Section` 明明出现在 8 个文件却判 0）。现按**类型位置**
    出现判定，并输出引用文件清单供人复核。⛔ 名字碰撞仍可能造成误判 ⇒
    分档只作**排序提示**，结论须看 `refs` 列复核。
    """
    sources: list[tuple[Path, str]] = []
    for root_name in CRATES:
        root = REPO / root_name
        if not root.is_dir():
            continue
        for p in sorted(root.rglob("*.rs")):
            try:
                sources.append((p, p.read_text(encoding="utf-8", errors="replace")))
            except OSError:
                continue

    items: list[dict] = []
    for p, text in sources:
        rel = str(p.relative_to(REPO))
        crate_root = REPO / rel.split("/")[0]
        lines = text.splitlines()
        cur_struct = ""
        for i, line in enumerate(lines):
            ms = STRUCT_RE.match(line)
            if ms:
                cur_struct = ms.group(1)
            if MARKER not in line:
                continue
            field = ""
            for j in range(i + 1, min(i + 4, len(lines))):
                mf = FIELD_RE.match(lines[j])
                if mf:
                    field = mf.group(1)
                    break
                if lines[j].strip() and not lines[j].strip().startswith("//"):
                    break

            refs: list[str] = []
            if cur_struct:
                # 类型位置：`: X` / `-> X` / `Vec<X>` / `Option<X>` / `X {`
                usage = re.compile(
                    rf"(?::|->|<)\s*{re.escape(cur_struct)}\b|\b{re.escape(cur_struct)}\s*\{{"
                )
                for q, qtext in sources:
                    qrel = str(q.relative_to(REPO))
                    if qrel == rel:
                        continue
                    hit = any(
                        usage.search(ql) and not STRUCT_RE.match(ql) for ql in qtext.splitlines()
                    )
                    if hit:
                        refs.append(qrel)
            tier = "A" if refs else ("B" if has_bin_surface(crate_root) else "C")
            items.append(
                {
                    "file": rel,
                    "struct": cur_struct,
                    "field": field,
                    "refs": refs,
                    "tier": tier,
                }
            )
    return items


def main() -> int:
    ap = argparse.ArgumentParser(description="未接线规格分诊（按消费方是否存在分档）")
    ap.add_argument("--tier", choices=["A", "B", "C"], help="只看某一档")
    ap.add_argument("--top", type=int, default=0, help="按档内顺序列出前 N 条")
    args = ap.parse_args()

    all_items = collect()
    counts = {t: sum(1 for it in all_items if it["tier"] == t) for t in "ABC"}
    items = all_items
    if args.tier:
        items = [it for it in items if it["tier"] == args.tier]
    prefix = "[rank]"
    print(f"{prefix} 合计 {sum(counts.values())} 条：A={counts['A']} B={counts['B']} C={counts['C']}")
    print(f"{prefix} 判据：A=struct 在本文件外被引用（消费方已存在）｜B=无外部引用但有 CLI 表面｜C=纯内部字段")

    shown = items[: args.top] if args.top else items
    for it in shown:
        name = f"{it['struct']}::{it['field']}" if it["struct"] else it["field"] or "(未识别字段)"
        refs = ", ".join(Path(r).name for r in it["refs"][:3]) or "无"
        print(f"{prefix} [{it['tier']}] {name}  ← {it['file']}  (类型位置引用: {refs})")
    if args.tier and not items:
        print(f"{prefix} 该档无条目")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
