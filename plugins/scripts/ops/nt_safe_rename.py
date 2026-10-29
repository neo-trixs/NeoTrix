#!/usr/bin/env python3
"""nt_safe_rename.py — 「全局替换/批量重命名」的安全替代方案（治 sed -i 搞坏文件）。

## 要根除的事故 (sed -i 的典型失效)

1. 短名二次命中已改长路径：`skills/SKILL.md ⇒ plugins/skills/SKILL.md`，文档里
   已存在 `.../external-absorption/SKILL.md` ⇒ 二次替换产出
   `plugins/plugins/skills/external-absorptionSKILL.md`（重复前缀、吞斜杠）。
2. 越界：为改外部文档而全库去 `docs/` 前缀，误将本仓正典指针
   `docs/architecture/README.md` 也改掉 ⇒ 指针守恒破坏。
3. 不可见的损坏：sed -i 静默覆盖，工具返回「成功」，实际文件已被二次替换
   成畸形内容；所有门（死链/命名/编译）都可能仍 PASS ⇒ 「报 PASS 比报东西更危险」。

本门把「我声明的替换是否精确落地」变成可自动判定的二值问题：

  * 只改 --declared 列出的文件（隔离，不动他窗 WIP）。
  * 替换按整文件逐 token 做，带词边界，绝不跨行/不吞斜杠/不重复前缀。
  * 替换前后必须用 --claim 标记的片段“存在 ⇒ 仍存在、不存在 ⇒ 仍不存在”。
  * 事后重扫：所有被替换的 token 在全库已不再出现新歧义形态（无重复前缀/吞斜杠）。
  * 受影响的 .rs 文件自动跑 cargo check -p <crate> --lib（若 cargo 可用）。

退出码：0=全部替换并验证通过；1=用法错/验证失败（未落地或有残留歧义）；2=git/cargo 失败；3=selftest 失败。
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import List, Tuple

REPO_ROOT = Path(__file__).resolve().parents[2]


def _fail(msg: str) -> int:
    print(f"⛔ {msg}")
    return 1


def _ok(msg: str) -> str:
    return f"✅ {msg}"


DOUBLE_PREFIX = ["plugins/plugins/", "docs/docs/", "crates/crates/",
                 "scripts/scripts/", "skills/skills/", "target/target/"]
SWALLOW_DIRS = ["plugins/", "scripts/", "skills/", "docs/", "crates/",
                "neotrix-core/", "desktop-ui/"]


def _has_doubled_prefix(text: str) -> List[str]:
    out = []
    for pat in DOUBLE_PREFIX:
        if pat in text:
            out.append(pat)
    return out


def _has_swallowed_slash(text: str) -> List[str]:
    out = []
    for d in SWALLOW_DIRS:
        base = d.rstrip("/")
        if re.search(base + r"[A-Za-z0-9]", text):
            out.append(d)
    return out


def replace_in_file(path: Path, frm: str, to: str, regex: bool,
                    word_boundary: bool) -> Tuple[int, str]:
    text = path.read_text(encoding="utf-8")
    if regex:
        pattern = frm
    else:
        pattern = re.escape(frm)
    if word_boundary and not regex:
        pattern = r"\b" + pattern + r"\b"
    new_text, n = re.subn(pattern, to, text)
    return n, new_text


def apply_replacements(files: List[str], frm: str, to: str, regex: bool,
                       word_boundary: bool, dry_run: bool) -> List[dict]:
    results = []
    for rel in files:
        p = REPO_ROOT / rel
        if not p.exists():
            results.append({"file": rel, "ok": False, "error": "not found",
                            "count": 0})
            continue
        n, new_text = replace_in_file(p, frm, to, regex, word_boundary)
        changed = new_text != p.read_text(encoding="utf-8")
        # 关键防护：替换产出本身绝不可含重复前缀或吞斜杠（治 sed 二次命中/越界）。
        prod_bad = []
        prod_bad += _has_doubled_prefix(new_text)
        prod_bad += _has_swallowed_slash(new_text)
        if prod_bad:
            results.append({
                "file": rel, "ok": False, "error": f"产出含畸形: {prod_bad}",
                "count": n, "changed": False,
            })
            continue
        results.append({
            "file": rel, "ok": n > 0, "count": n, "changed": changed,
            "new_text": new_text if changed else None,
        })
        if changed and not dry_run:
            p.write_text(new_text, encoding="utf-8")
    return results


def _check_markers(path: Path, present: List[str], absent: List[str]) -> List[str]:
    problems: List[str] = []
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as e:
        return [f"无法读取 {path}: {e}"]
    for m in present:
        if m not in text:
            problems.append(f"{path}: 缺失声明片段 {m!r}")
    for m in absent:
        if m in text:
            problems.append(f"{path}: 禁止片段仍在 {m!r}")
    return problems


def scan_residual_ambiguity(declared: List[str], frm: str, to: str) -> List[str]:
    problems: List[str] = []
    declared_set = set(declared)
    base = frm.rstrip("/")
    for base_dir, _, files in os.walk(REPO_ROOT):
        if any(x in base_dir for x in ["/node_modules", "/.git/", "/.backup/",
                                       "/target/"]):
            continue
        for fn in files:
            p = Path(base_dir) / fn
            rel = str(p.relative_to(REPO_ROOT))
            if rel in declared_set:
                continue
            if not p.suffix:
                continue
            try:
                text = p.read_text(encoding="utf-8", errors="ignore")
            except OSError:
                continue
            for dbl in _has_doubled_prefix(text):
                problems.append(f"{rel}: 出现重复前缀 {dbl!r}")
            for sw in _has_swallowed_slash(text):
                problems.append(f"{rel}: 出现吞斜杠 {sw!r}")
            if base and (base + base) in text:
                problems.append(f"{rel}: 出现自我重复前缀 {base!r}")
    return problems


def cargo_check_affected(files: List[str]) -> Tuple[int, str]:
    rs_files = [f for f in files if f.endswith(".rs")]
    if not rs_files:
        return 0, ""
    crates = set()
    for f in rs_files:
        parts = Path(f).parts
        if len(parts) > 1 and parts[0] == "crates":
            crates.add(parts[1])
        elif len(parts) > 2 and parts[0] == "neotrix-core":
            crates.add("neotrix")
    if not crates:
        return 0, ""
    cmd = ["cargo", "check"]
    for c in sorted(crates):
        cmd += ["-p", c, "--lib"]
    try:
        res = subprocess.run(cmd, cwd=REPO_ROOT, capture_output=True,
                             text=True, timeout=600)
    except (subprocess.TimeoutExpired, FileNotFoundError) as e:
        return 1, f"cargo 不可用/超时：{e}"
    if res.returncode != 0:
        tail = res.stderr[-2000:] if res.stderr else res.stdout[-2000:]
        return 1, f"cargo check 失败：\n{tail}"
    return 0, ""


def read_declared(path: Path) -> List[str]:
    items: List[str] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        items.append(line)
    return items


def cmd_replace(args) -> int:
    declared = read_declared(Path(args.declared))
    if not declared:
        return _fail("声明清单为空（--declared）")
    for rel in declared:
        if not (REPO_ROOT / rel).exists():
            return _fail(f"声明文件不存在：{rel}")

    present = [m for m in (args.claim_present or "").split(";") if m]
    absent = [m for m in (args.claim_absent or "").split(";") if m]
    pre_problems: List[str] = []
    for rel in declared:
        pre_problems += _check_markers(REPO_ROOT / rel, present, absent)
    if pre_problems:
        for p in pre_problems:
            print(p)
        return _fail("替换前声明片段不满足，中止（防越界/误改）")

    results = apply_replacements(declared, args.frm, args.to, args.regex,
                                 args.word_boundary, args.dry_run)

    prod_failures = [r for r in results if r.get("error")]
    total = sum(r["count"] for r in results if not r.get("error"))
    changed = [r for r in results if r.get("changed")]
    print(f"替换 {args.frm!r} -> {args.to!r}：命中 {total} 处，"
          f"变更 {len(changed)} 个文件" + (" [dry-run]" if args.dry_run else ""))
    for r in changed:
        print(f"  {r['file']}: {r['count']} 处")
    for r in prod_failures:
        print(f"  ⛔ {r['file']}: {r['error']}")

    if args.dry_run:
        return 0

    post_problems: List[str] = []
    for rel in declared:
        post_problems += _check_markers(REPO_ROOT / rel, present, absent)
    if post_problems:
        for p in post_problems:
            print(p)
        return _fail("替换后声明片段被破坏，建议：git checkout -- <受影响文件>")

    if prod_failures:
        return _fail(f"{len(prod_failures)} 个文件产出含畸形（重复前缀/吞斜杠），中止")

    amb = scan_residual_ambiguity(declared, args.frm, args.to)
    if amb:
        for p in amb[:40]:
            print(p)
        return _fail(f"检测到 {len(amb)} 处残留歧义（重复前缀/吞斜杠），中止")

    rc, msg = cargo_check_affected(declared)
    if rc != 0:
        print(msg)
        return _fail("受影响 .rs 文件未通过 cargo check，中止")

    print(_ok("全部替换并验证通过（无重复前缀/吞斜杠/越界，声明片段完好）"))
    return 0


def cmd_replace_namespace(TMP, decl, frm, to, regex, word_boundary, dry_run,
                          claim_present: str) -> int:
    global REPO_ROOT
    saved = REPO_ROOT
    REPO_ROOT = TMP
    try:
        class A:
            pass
        a = A()
        a.declared = str(decl)
        a.frm = frm
        a.to = to
        a.regex = regex
        a.word_boundary = word_boundary
        a.dry_run = dry_run
        a.claim_present = claim_present
        a.claim_absent = ""
        return cmd_replace(a)
    finally:
        REPO_ROOT = saved


def cmd_selftest(args) -> int:
    TMP = Path(tempfile.mkdtemp(prefix="nt_safe_rename_selftest_"))
    try:
        (TMP / "a.md").write_text("见 skills/SKILL.md 与 docs/architecture/README.md\n", encoding="utf-8")
        (TMP / "b.md").write_text("外部参考 plugins/skills/x.md\n", encoding="utf-8")
        decl = TMP / "decl.txt"
        decl.write_text("a.md\nb.md\n", encoding="utf-8")
        r1 = cmd_replace_namespace(TMP, decl, "skills/SKILL.md",
                                   "plugins/skills/SKILL.md", False, True, False, "")
        if r1 != 0:
            print("selftest FAIL: 活态未通过")
            return 3
        a = (TMP / "a.md").read_text(encoding="utf-8")
        if "plugins/skills/SKILL.md" not in a:
            print("selftest FAIL: 活态替换未落地")
            return 3
        if "docs/docs/" in a or "plugins/plugins/" in a:
            print("selftest FAIL: 活态产生了重复前缀")
            return 3
        print("selftest 活态 PASS")

        (TMP / "c.md").write_text("no marker here\n", encoding="utf-8")
        decl2 = TMP / "decl2.txt"
        decl2.write_text("c.md\n", encoding="utf-8")
        r2 = cmd_replace_namespace(TMP, decl2, "old", "new", False, True, False,
                                   "MUST_EXIST_MARKER")
        if r2 == 0:
            print("selftest FAIL: 死态未判红（缺失声明片段应拒绝）")
            return 3
        print("selftest 死态 PASS")

        (TMP / "d.md").write_text("docs/architecture/README.md\n", encoding="utf-8")
        decl3 = TMP / "decl3.txt"
        decl3.write_text("d.md\n", encoding="utf-8")
        r3 = cmd_replace_namespace(TMP, decl3, "docs/", "docs/docs/", False, True, False, "")
        if r3 == 0:
            print("selftest FAIL: 死态未判红（重复前缀应拒绝）")
            return 3
        print("selftest 死态（重复前缀）PASS")
    finally:
        import shutil
        shutil.rmtree(TMP, ignore_errors=True)
    print("selftest 全部通过")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="安全全局替换（替代 sed -i）")
    ap.add_argument("--selftest", action="store_true", help="死/活两态自证")
    sub = ap.add_subparsers(dest="cmd")

    p_rep = sub.add_parser("replace", help="按声明清单做安全替换")
    p_rep.add_argument("--declared", required=True, help="声明清单（一行一个路径）")
    p_rep.add_argument("--from", dest="frm", required=True, help="被替换文本")
    p_rep.add_argument("--to", dest="to", required=True, help="替换为")
    p_rep.add_argument("--regex", action="store_true", help="把 --from 当正则")
    p_rep.add_argument("--no-word-boundary", action="store_true",
                       help="不加词边界（默认加）")
    p_rep.add_argument("--claim-present", default="",
                       help="替换前后都必须存在的片段（; 分隔）")
    p_rep.add_argument("--claim-absent", default="",
                       help="替换前后都必须不存在的片段（; 分隔）")
    p_rep.add_argument("--dry-run", action="store_true", help="只预览，不写盘")
    p_rep.set_defaults(func=cmd_replace)

    p_self = sub.add_parser("selftest", help="死/活两态自证")
    p_self.set_defaults(func=cmd_selftest)

    args = ap.parse_args()
    if getattr(args, "selftest", False):
        return cmd_selftest(args)
    if not args.cmd:
        ap.print_help()
        return 2
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
