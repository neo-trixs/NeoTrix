#!/usr/bin/env python3
"""台账一致性门：ABSORPTION-*.md 里 ✅ 行引用的代码路径必须存在。

用法: nt_ledger_consistency.py [--strict] [--selftest]
  扫描 docs/architecture/ABSORPTION-*.md 中 ✅ 行内 `*.rs*` 反引号引用，
  按 basename 全仓定位：零命中 = 死引用（FAIL）；多命中 = 歧义（WARN，不红）。
  默认 advisory；--strict 死引用即 exit 1。
  --selftest 用合成夹具证明死引用能红、活引用能绿（新门先证失败）。
"""
import os
import re
import sys

# 2026-10-18 修（ops 迁移漂移普查，本窗）：原 3 层 dirname 落到 plugins/ 而非仓库根（曾只查 plugins/docs 残档）。
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
DOC_DIR = os.path.join(ROOT, "docs", "architecture")
REF_RE = re.compile(r"`([^`]*\.rs[^`]*)`")


def find_files(basename, root):
    """全仓按 basename 无截断枚举（否定断言禁截断取证）。"""
    hits = []
    for dirpath, dirnames, filenames in os.walk(root):
        if ".git" in dirpath or "target" in dirpath or "node_modules" in dirpath:
            dirnames[:] = []
            continue
        if basename in filenames:
            hits.append(os.path.join(dirpath, basename))
    return hits


def check_line(path, spec):
    """spec 为 `start[-end]` 行号校验；无 spec 即只验存在。"""
    m = re.match(r"^(\d+)(?:-(\d+))?$", spec)
    if not m:
        return True
    try:
        with open(path, encoding="utf-8", errors="replace") as fh:
            total = sum(1 for _ in fh)
    except OSError:
        return False
    end = int(m.group(2) or m.group(1))
    return 1 <= int(m.group(1)) <= end <= total


def audit(doc_dir=DOC_DIR, root=ROOT):
    dead, ambiguous = [], []
    for fn in sorted(os.listdir(doc_dir)):
        if not (fn.startswith("ABSORPTION-") and fn.endswith(".md")):
            continue
        with open(os.path.join(doc_dir, fn), encoding="utf-8", errors="replace") as fh:
            for ln, line in enumerate(fh, 1):
                if "✅" not in line:
                    continue
                for ref in REF_RE.findall(line):
                    base, _, spec = ref.partition(":")
                    base = os.path.basename(base.strip())
                    if not base:
                        continue
                    hits = find_files(base, root)
                    where = f"{fn}:{ln} `{ref}`"
                    if not hits:
                        dead.append(where)
                    elif len(hits) > 1 or not check_line(hits[0], spec.strip()):
                        ambiguous.append(f"{where} -> {hits}")
    return dead, ambiguous


def selftest():
    import tempfile
    tmp = tempfile.mkdtemp(prefix="ntx-ledger-selftest-")
    os.makedirs(os.path.join(tmp, "docs", "architecture"))
    os.makedirs(os.path.join(tmp, "src"))
    with open(os.path.join(tmp, "src", "live.rs"), "w") as f:
        f.write("fn a() {}\nfn b() {}\nfn c() {}\n")
    with open(os.path.join(tmp, "docs", "architecture", "ABSORPTION-T.md"), "w") as f:
        f.write("✅ wired `live.rs:2` ok\n✅ wired `ghost.rs` boom\n")
    dead, _ = audit(os.path.join(tmp, "docs", "architecture"), tmp)
    live_bad = [d for d in dead if "live.rs" in d]
    ghost_hit = [d for d in dead if "ghost.rs" in d]
    assert not live_bad, live_bad
    assert len(ghost_hit) == 1, (live_bad, ghost_hit)
    print("selftest ok: 活引用绿 + 死引用红")
    return 0


def main(argv):
    if "--selftest" in argv:
        return selftest()
    dead, ambiguous = audit()
    for d in dead:
        print(f"FAIL: dead ref {d}")
    for a in ambiguous:
        print(f"WARN: ambiguous {a}")
    if dead:
        print(f"ledger-consistency: {len(dead)} dead refs" + ("" if "--strict" not in argv else " (strict)"))
        return 1 if "--strict" in argv else 0
    print(f"ledger-consistency ok ({len(ambiguous)} ambiguous warnings)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
