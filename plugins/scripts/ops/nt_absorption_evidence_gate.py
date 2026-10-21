#!/usr/bin/env python3
"""nt_absorption_evidence_gate —— 吸收文档的**引文完整性**门。

为什么要有这道门（2026-10-21 立规的由来）：
深吸收的**引文级证据**（外部文件:行 + 许可 + 我方落点）如果只留在 `docs/notes/`
这类**易被清理**的目录里，就会**不可复原** —— 实测：ts 批次 221 行引文底稿在清理
`notes/` 时被误删 ⇒ 后来的「映射复核」只能验到「文件层」（节点存在、已接线），
**符号级 EXTRACTED / INFERRED 永远对不上账**。

判据（对 `docs/architecture/absorption/*.md`）：
① 文档含**证据段**（标题含「证据」「引文」「evidence」之一）
② 证据段里至少 N 条**可核条目**（含 `file:line` 或 `http(s)://` 的行）
③ 证据条目里引用的**仓内落点文件**真实存在（`file:line` 形式 ⇒ 取路径部分校验）

存量豁免：baseline 文件列出「已存在但未达标」的文档（只许变少）。

用法：
    python3 plugins/scripts/ops/nt_absorption_evidence_gate.py            # 巡检（rc=1 有新增违规）
    python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --selftest # 自证
    python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --strict   # 含存量也判红
"""

import argparse
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))
ABS_DIR = os.path.join(REPO, "docs", "architecture", "absorption")
BASELINE = os.path.join(REPO, "plugins", "scripts", "absorption-evidence-baseline.txt")

EVIDENCE_HEAD = re.compile(r"^#{1,4}\s*.*(证据|引文|evidence)", re.IGNORECASE | re.MULTILINE)
FILE_LINE = re.compile(r"(?<![\w/])((?:[\w.-]+/)+[\w.-]+\.[A-Za-z]{1,6}):(\d+)")
URL = re.compile(r"https?://\S+")
# 落点标记：只有标了「落点/映射/landing/节点」的 file:line 才是**我方仓内**路径
# （外部源仓的 file:line 不在我仓 ⇒ 不可用存在性校验）
LANDING = re.compile(r"(落点|landing|映射|节点)", re.IGNORECASE)
MIN_EVIDENCE = 3


def load_baseline(path=BASELINE):
    if not os.path.exists(path):
        return set()
    out = set()
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            ln = ln.strip()
            if not ln or ln.startswith("#"):
                continue
            out.add(ln)
    return out


def evidence_lines(text):
    """证据段内的行（含 file:line 或 URL 的行）。"""
    lines = text.splitlines()
    starts = [i for i, ln in enumerate(lines) if EVIDENCE_HEAD.match(ln)]
    if not starts:
        return []
    ev = []
    for si, s in enumerate(starts):
        end = starts[si + 1] if si + 1 < len(starts) else len(lines)
        ev.extend(lines[s + 1:end])
    return [ln for ln in ev if FILE_LINE.search(ln) or URL.search(ln)]


def check_doc(path):
    """返回 (违规列表, 证据条数)。"""
    with open(path, encoding="utf-8") as fh:
        text = fh.read()
    rel = os.path.relpath(path, REPO)
    problems = []
    if not EVIDENCE_HEAD.search(text):
        problems.append("缺证据段（标题需含「证据/引文/evidence」）")
        return problems, 0
    ev = evidence_lines(text)
    if len(ev) < MIN_EVIDENCE:
        problems.append("证据段可核条目 %d 条 < 下限 %d 条" % (len(ev), MIN_EVIDENCE))
    for ln in ev:
        if not LANDING.search(ln):
            continue          # 外部源引用：不做存在性校验
        for m in FILE_LINE.finditer(ln):
            rel_path = m.group(1)
            if rel_path.startswith(("http", "www")):
                continue
            cand = os.path.join(REPO, rel_path)
            if not os.path.exists(cand):
                problems.append("落点文件不存在：%s（行：%s）" % (rel_path, ln.strip()[:60]))
                break
    return problems, len(ev)


def selftest():
    import tempfile
    ok = True
    with tempfile.TemporaryDirectory() as td:
        good = os.path.join(td, "good.md")
        with open(good, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 证据\n\n"
                     "- 源：docs/architecture/absorption/x.md:12（MIT）\n"
                     "- 落点：neotrix-core/src/l5_cognition/nt_mind/mod.rs:10\n"
                     "- 参考 https://example.com/a\n")
        no_ev = os.path.join(td, "no_ev.md")
        with open(no_ev, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 结论\n\n- 没什么\n")
        bad_path = os.path.join(td, "bad.md")
        with open(bad_path, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 证据\n\n"
                     "- 落点：neotrix-core/src/does/not/exist.rs:3\n"
                     "- 源：docs/architecture/absorption/y.md:1\n"
                     "- 参考 https://example.com/b\n")
        p, n = check_doc(good)
        if p:
            print("[selftest] FAIL 好文档被判违规：%s" % p)
            ok = False
        else:
            print("[selftest] ok 好文档通过（证据 %d 条）" % n)
        p, _n = check_doc(no_ev)
        if not p:
            print("[selftest] FAIL 无证据段文档未被判违规")
            ok = False
        else:
            print("[selftest] ok 无证据段被判违规：%s" % p[0])
        p, _n = check_doc(bad_path)
        if not any("落点文件不存在" in x for x in p):
            print("[selftest] FAIL 坏落点未被判违规：%s" % p)
            ok = False
        else:
            print("[selftest] ok 坏落点被判违规：%s" % p[0])
    if not ok:
        raise SystemExit(1)
    print("[selftest] ✅ 吸收引文门夹具全部判对")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--strict", action="store_true", help="存量豁免也判红")
    ap.add_argument("--dir", default=ABS_DIR)
    args = ap.parse_args()
    if args.selftest:
        selftest()
        return 0

    if not os.path.isdir(args.dir):
        print("[absorption-evidence] 目录不存在：%s" % args.dir, file=sys.stderr)
        return 2
    baseline = load_baseline()
    new_bad, old_bad, ok_docs = [], [], 0
    for name in sorted(os.listdir(args.dir)):
        if not name.endswith(".md"):
            continue
        path = os.path.join(args.dir, name)
        problems, n = check_doc(path)
        if not problems:
            ok_docs += 1
            continue
        rel = os.path.relpath(path, REPO)
        if rel in baseline:
            old_bad.append((rel, problems))
        else:
            new_bad.append((rel, problems))
    print("[absorption-evidence] 吸收文档 %d 份：合规 %d ｜ 存量豁免 %d ｜ **新增违规 %d**"
          % (ok_docs + len(old_bad) + len(new_bad), ok_docs, len(old_bad), len(new_bad)))
    for rel, problems in new_bad:
        for p in problems:
            print("  ⛔ %s :: %s" % (rel, p))
    if old_bad and not args.strict:
        print("  ℹ️ 存量豁免 %d 份（加 --strict 一并判红）" % len(old_bad))
    if new_bad or (args.strict and old_bad):
        return 1
    print("[absorption-evidence] ✅ 无新增违规")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
