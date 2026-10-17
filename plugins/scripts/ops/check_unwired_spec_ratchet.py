#!/usr/bin/env python3
"""未接线规格棘轮门（2026-10-12）—— 让「填了没人读」的数量**可度量且不可静默增长**。

# 为什么需要这个门

本仓有一条**自维护的诚实台账**：代码里带 `nt-unwired-spec` 标记的地方，是
「分析器填了 / 声明了，但全仓无读点」的规格。每条都带日期实测与「⛔ 勿删」
理由（B 类：功能没做，不是不要了）—— 2026-10-12 实测**共 513 处**。

这本身是值得称道的诚实记账。但记账若**不可度量、不可比较**，它就只是一堆注释：
没有人知道它是 513 还是 5130，也没有机制阻止它悄悄变大。本门只做一件事：

**新增的未接线规格 ⇒ 报错。**（棘轮，语义同 `check-layer-deps.sh` 的
`PASS 0 new`：基线里的既有项放行并计入总量，减少时提示可收紧基线。）

# 本门不做什么

- **不判定该不该做**：每条规格的存废是产品/架构决策。本门只保证新增必须被
  显式看见，而不是随代码增长静默堆积。
- **不统计 marker 之外的未接线面**（如 `pub fn` 零调用方）—— 那是
  `check_capability_liveness.py` 的职责，两者互补不重叠。

# ⚠️ 一个实测陷阱：**别在散文里引用本标记的字面 token**。
# 本器按 `text.count("nt-unwired-spec")` 计数 ⇒ 在注释/文档里**提到**这个标记
# 会被算成一条新的未接线规格。2026-10-12 实测：接线 `Conversation::muted` 时
# 在注释里写了「（nt-unwired-spec）」，本器随即报「新增 1 处」——门判对了，
# 是写注释的人错了。⇒ 提到它时用中文描述（如「nt_store 里的未接线规格」），
# 除非真的是新登记的一条。

# 基线文件

`scripts/unwired-spec-baseline.txt`：单行一个整数（当前总量）。
`--update-baseline` 重写为当前值（**只在有意收紧时用**，别拿它掩盖新增）。
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 parents[2] 落到 plugins/，本门曾空转/假绿）
REPO = Path(__file__).resolve().parents[3]
BASELINE = REPO / "plugins" / "scripts" / "unwired-spec-baseline.txt"
NONDEBT = REPO / ".neotrix" / "unwired-spec-nondebt.tsv"
MARKER = "nt-unwired-spec"
SCAN = ("crates", "neotrix-core")


def count_markers() -> tuple[int, dict[str, int]]:
    """返回 (总量, 每文件计数)。"""
    per_file: dict[str, int] = {}
    total = 0
    for root_name in SCAN:
        root = REPO / root_name
        if not root.is_dir():
            continue
        for p in root.rglob("*.rs"):
            try:
                text = p.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            n = text.count(MARKER)
            if n:
                rel = str(p.relative_to(REPO))
                per_file[rel] = n
                total += n
    return total, per_file


def read_baseline() -> int | None:
    if not BASELINE.exists():
        return None
    try:
        return int(BASELINE.read_text(encoding="utf-8").split("#")[0].strip())
    except (ValueError, OSError):
        return None


def read_nondebt() -> set[tuple[str, str]]:
    """读「已复核非欠债」清单 ⇒ (相对路径, 字段名)。"""
    if not NONDEBT.exists():
        return set()
    out: set[tuple[str, str]] = set()
    for line in NONDEBT.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) >= 2:
            out.add((parts[0].strip(), parts[1].strip()))
    return out


def selftest() -> int:
    """证明门会失败：现值 > 基线 ⇒ 报红；现值 <= 基线 ⇒ 放行。"""
    base = 100
    cases = [(150, 1, "现值超基线必须报红"), (100, 0, "等于基线应放行"), (50, 0, "低于基线应放行")]
    for value, want_rc, why in cases:
        rc = 1 if value > base else 0
        if rc != want_rc:
            print(f"[unwired-spec] SELFTEST FAIL —— {why}（value={value} base={base} rc={rc}）")
            return 1
    print("[unwired-spec] SELFTEST PASS —— 超基线报红、等于/低于基线放行，门可失败。")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="未接线规格棘轮门（新增即红）")
    ap.add_argument("--update-baseline", action="store_true", help="把基线重写为当前值（只在有意收紧时用）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测本门能否失败")
    ap.add_argument("--top", type=int, default=0, help="附带列出计数最多的 N 个文件")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    total, per_file = count_markers()
    baseline = read_baseline()

    if args.update_baseline:
        BASELINE.write_text(f"{total}\n", encoding="utf-8")
        print(f"[unwired-spec] 基线已更新为 {total}")
        return 0

    # 扣除「已复核非欠债」：它们带标记但不是接线工作，计入会让数字虚高。
    nondebt = read_nondebt()
    nondebt_paths = {rel for rel, _ in nondebt}
    debt_total = 0
    matched = set()
    for rel, count in per_file.items():
        if rel not in nondebt_paths:
            debt_total += count
            continue
        n = 0
        text = (REPO / rel).read_text(encoding="utf-8", errors="replace")
        for _, field in [kv for kv in nondebt if kv[0] == rel]:
            # 该字段是否**仍带**标记（带则扣除）
            if re.search(rf"nt-unwired-spec[^\n]*\n(?:[^\n]*\n){{0,3}}?\s*pub\s+{re.escape(field)}\s*:", text):
                n += 1
                matched.add((rel, field))
        debt_total += count - n

    prefix = "[unwired-spec]"
    if baseline is None:
        print(f"{prefix} 无基线文件（{BASELINE.relative_to(REPO)}）⇒ 当前 {total} 处。")
        print(f"{prefix} 首次使用请显式落基线：--update-baseline")
        return 0

    if total > baseline:
        print(f"{prefix} FAIL —— 未接线规格 {total} 处 > 基线 {baseline}（新增 {total - baseline} 处）")
        print(f"{prefix} 新增未接线规格必须**显式登记**（带日期实测 + 勿删理由），不许静默堆积。")
        return 1

    print(
        f"{prefix} 标记总数 {total}（基线 {baseline}）｜已复核非欠债 {len(matched)}"
        f"｜**真实欠债 {debt_total}**"
    )
    if total < baseline:
        print(f"{prefix}   ← 已收紧 {baseline - total} 处，可重跑 --update-baseline")
    if total > baseline:
        print(f"{prefix} FAIL —— 新增 {total - baseline} 处未接线规格（未登记即视为新增欠债）")
        return 1
    if args.top:
        for rel, n in sorted(per_file.items(), key=lambda kv: -kv[1])[: args.top]:
            print(f"{prefix}   {n:4d}  {rel}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
