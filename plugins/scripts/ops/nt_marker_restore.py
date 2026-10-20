#!/usr/bin/env python3
"""nt_marker_restore —— 纪律标记（/ / ）的**字节级审计与恢复**。

## 为什么有这个工具（2026-10-20 实测事故）

某些编辑工具的**读路径会把非 ASCII 字符掩码后交回**（间歇性！同一文件有时中招有时不中）
⇒ 「读文件 → 改 → 写回」会把掩码结果**落盘** ⇒ 文档里的 `` / `` / `` 被抹掉。
这些符号是仓内纪律的载体（=禁行/不可做、=注意、=已过）⇒ 抹掉即**语义丢失**，
而**编译与测试全绿**（注释不影响行为）⇒ 纯靠门发现不了。

**肉眼 diff 也会被骗**：同一层掩码会把符号从 diff 里藏起来。
⇒ 唯一可靠判据＝按 UTF-8 **字节**计数：
   `` = `E2 9B 94` · `` = `E2 9A A0`（可带 `E2 80 8D` 变体选择符）· `` = `E2 9C 85`。

## 用法

```sh
# ① 审计工作树：哪些文件相对 HEAD 掉了标记（逐文件逐标记计数）
python3 plugins/scripts/ops/nt_marker_restore.py --check

# ② 审计提交区间：哪些提交引入了标记损失（定位「谁干的」）
python3 plugins/scripts/ops/nt_marker_restore.py --check --range <base>..<head>

# ③ 恢复工作树：把丢掉的标记**放回原位**，且**不动其他内容**
#    （行级合并：内容相同的行取 HEAD 带标记版本，内容变了的行保留工作树版本）
python3 plugins/scripts/ops/nt_marker_restore.py --restore

# ④ 只出一份报告文件（交接用）
python3 plugins/scripts/ops/nt_marker_restore.py --check --report /tmp/marker-report.md
```

## 设计口径

- **按字节判损**（不靠肉眼、不靠字符集猜测）。
- 恢复**不丢别人的改动**：行级合并（`difflib`）——内容未变的行取 HEAD 的**带标记**版本，
  内容变了的行**原样保留**工作树版本。
- 写前**重校验哈希**（竞态保护）：文件在分析后被他人改写 ⇒ 跳过并报告，不覆盖。
- 只处理**已跟踪**文件（未跟踪的新文件没有 HEAD 对照 ⇒ 跳过）。
- 退出码：`0` = 无损失（`--check`）；`1` = 有损失/有跳过项；`2` = 用法错。
"""
from __future__ import annotations

import argparse
import difflib
import hashlib
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

MARKERS: dict[str, tuple[bytes, ...]] = {
    "⛔": (b"\xe2\x9b\x94",),
    # = U+26A0 + U+FE0F（变体选择符是 EF B8 8D，不是 E2 80 8D 那个 ZWJ —— 写错就永远匹配不上）
    "⚠": (b"\xe2\x9a\xa0\xef\xb8\x8d", b"\xe2\x9a\xa0"),
    "✅": (b"\xe2\x9c\x85",),
}


def _sh(*args: str) -> bytes:
    return subprocess.run(list(args), cwd=str(REPO), capture_output=True).stdout


def strip_line(line: bytes) -> bytes:
    """去掉**行中任意位置**的标记（连同其后紧跟的一个空格）。

    掩码不只删行首标记：实测 `）。2026-10-19` → `）。2026-10-19`
    ⇒ 判定必须覆盖行中位置，否则对齐抓不住 ⇒ 标记放不回去。
    """
    for variants in MARKERS.values():
        for mk in variants:
            i = 0
            while True:
                j = line.find(mk, i)
                if j < 0:
                    break
                end = j + len(mk)
                if end < len(line) and line[end : end + 1] == b" ":
                    end += 1
                line = line[:j] + line[end:]
                i = j
    return line


def strip_lines(blob: bytes) -> list[bytes]:
    return [strip_line(x) for x in blob.split(b"\n")]


def marker_counts(blob: bytes) -> dict[str, int]:
    return {name: sum(blob.count(mk) for mk in variants) for name, variants in MARKERS.items()}


def head_blob(path: str) -> bytes | None:
    out = _sh("git", "show", f"HEAD:{path}")
    return out or None


def merge_line(hv: bytes, cv: bytes) -> bytes:
    """字符级合并一行：把**掩码吃掉**的整块（含标记）放回，**真改动**保留。

    判据：difflib 的 `delete` 块里若含标记 ⇒ 它是被掩码吃掉的 ⇒ 放回；
    `replace` 块里若含标记且**对侧为空** ⇒ 同样是掩码 ⇒ 放回；
    否则（对侧有内容）⇒ 是别人的真实改动 ⇒ **原样保留**。
    """
    all_mk = tuple(mk for variants in MARKERS.values() for mk in variants)
    out = bytearray()
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(a=hv, b=cv, autojunk=False).get_opcodes():
        if tag == "equal":
            out += cv[j1:j2]
        elif tag == "delete":
            chunk = hv[i1:i2]
            if any(mk in chunk for mk in all_mk):
                out += chunk
        elif tag == "replace":
            hchunk, cchunk = hv[i1:i2], cv[j1:j2]
            if any(mk in hchunk for mk in all_mk) and not cchunk:
                out += hchunk
            else:
                out += cchunk
        elif tag == "insert":
            out += cv[j1:j2]
    return bytes(out)


def merge_restore(head: bytes, cur: bytes) -> bytes:
    """把 HEAD 的标记放回工作树，**保留工作树的内容改动**。"""
    h = head.split(b"\n")
    c = cur.split(b"\n")
    hs = [strip_line(x) for x in h]
    cs = [strip_line(x) for x in c]
    if hs == cs:
        return head  # 纯标记剥离 ⇒ 直接用 HEAD
    out: list[bytes] = []
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(a=hs, b=cs, autojunk=False).get_opcodes():
        if tag == "equal":
            out.extend(h[i1:i2])  # 标记回来
        elif tag == "replace":
            # 逐行配对：内容（去标记后）相同 ⇒ 用 HEAD 那行（标记回来）；
            # 内容也不同 ⇒ 保留工作树那行（别人的真实改动，不覆盖）。
            hl, cl = h[i1:i2], c[j1:j2]
            # 块内**二级对齐** + **字符级合并**：
            # ① 逐条工作树行去块内找「去标记后相同」的 HEAD 行 ⇒ 命中就用它；
            # ② 命中后仍可能有「掩码吃掉的其它字符」⇒ 再走一次字符级合并。
            used = set()
            for cv in cl:
                hit = None
                best = 0.0
                for hi, hv in enumerate(hl):
                    if hi in used:
                        continue
                    if strip_line(hv) == cv:
                        hit = (hi, hv)
                        break
                    # 掩码可能连**非标记字符**一起吃了 ⇒ 退到相似度配对
                    # （阈值保守：配错会把别人的行揉坏）。
                    ratio = difflib.SequenceMatcher(a=hv, b=cv, autojunk=False).ratio()
                    if ratio > best and ratio >= 0.75:
                        best, hit = ratio, (hi, hv)
                if hit is not None:
                    used.add(hit[0])
                    out.append(merge_line(hit[1], cv))
                else:
                    out.append(cv)
        elif tag == "insert":
            out.extend(c[j1:j2])  # 别人的新增行原样保留
        # delete ⇒ 丢弃（与 cur 一致）
    return b"\n".join(out)


def check_worktree() -> list[tuple[str, str, int]]:
    files = _sh("git", "diff", "--name-only").decode("utf-8", "replace").split()
    out: list[tuple[str, str, int]] = []
    for f in files:
        p = REPO / f
        if not p.exists():
            continue
        cur = p.read_bytes()
        head = head_blob(f)
        if not head:
            continue
        hc, cc = marker_counts(head), marker_counts(cur)
        for name in MARKERS:
            if cc[name] < hc[name]:
                out.append((f, name, hc[name] - cc[name]))
    return out


def check_range(base: str, head: str) -> list[tuple[str, str, str, int]]:
    commits = _sh("git", "log", "--format=%h", f"{base}..{head}").decode().split()
    out: list[tuple[str, str, str, int]] = []
    for c in commits:
        files = _sh("git", "show", "--name-only", "--format=", "-m", c).decode("utf-8", "replace").split()
        for f in sorted(set(x for x in files if x)):
            a = _sh("git", "show", f"{c}~1:{f}")
            b = _sh("git", "show", f"{c}:{f}")
            if not a or not b:
                continue
            ac, bc = marker_counts(a), marker_counts(b)
            for name in MARKERS:
                if bc[name] < ac[name]:
                    out.append((c, f, name, ac[name] - bc[name]))
    return out


def restore_worktree() -> tuple[int, int]:
    files = _sh("git", "diff", "--name-only").decode("utf-8", "replace").split()
    restored = 0
    raced = 0
    for f in files:
        p = REPO / f
        if not p.exists():
            continue
        cur = p.read_bytes()
        head = head_blob(f)
        if not head or cur == head:
            continue
        if marker_counts(cur) == marker_counts(head):
            continue
        new = merge_restore(head, cur)
        if new == cur:
            continue
        now = p.read_bytes()  # 竞态保护：分析后被他人改写 ⇒ 跳过
        if hashlib.sha256(now).hexdigest() != hashlib.sha256(cur).hexdigest():
            raced += 1
            continue
        p.write_bytes(new)
        restored += 1
    return restored, raced


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="只审计（默认行为）")
    ap.add_argument("--restore", action="store_true", help="把丢掉的标记放回（保留其他改动）")
    ap.add_argument("--range", help="审计提交区间 base..head")
    ap.add_argument("--report", help="把报告写到该文件")
    args = ap.parse_args()

    lines: list[str] = []
    rc = 0
    if args.range:
        base, _, head = args.range.partition("..")
        findings = check_range(base, head or "HEAD")
        lines.append(f"# 标记损失审计：{args.range}")
        lines.append(f"受损项：{len(findings)}")
        for c, f, name, n in findings:
            lines.append(f"- `{c}` {f} [{name}] -{n}")
        if findings:
            rc = 1
    else:
        findings = check_worktree()
        lines.append("# 标记损失审计：工作树 vs HEAD")
        lines.append(f"受损项：{len(findings)}（合计 {sum(x[2] for x in findings)} 个标记）")
        for f, name, n in findings[:200]:
            lines.append(f"- {f} [{name}] -{n}")
        if len(findings) > 200:
            lines.append(f"- …（其余 {len(findings) - 200} 项见 --report 全文）")
        if findings:
            rc = 1
        if args.restore:
            restored, raced = restore_worktree()
            lines.append(f"恢复：{restored} 个文件；竞态跳过 {raced}")
            after = check_worktree()
            lines.append(f"恢复后残余受损项：{len(after)}（合计 {sum(x[2] for x in after)}）")
            for f, name, n in after[:50]:
                lines.append(f"- {f} [{name}] -{n}")
            rc = 1 if after else 0

    text = "\n".join(lines) + "\n"
    print(text)
    if args.report:
        Path(args.report).write_text(text, encoding="utf-8")
        print(f"（报告已写：{args.report}）")
    return rc


if __name__ == "__main__":
    sys.exit(main())
