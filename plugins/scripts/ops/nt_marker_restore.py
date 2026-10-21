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

## 审计域（2026-10-21 路线 2.4 接线时的关键取舍）

**默认只审 markdown 文档层**（`--scope md`）：

- 文档层（`AGENTS.md` / `docs/**.md` / 交接件）：这三个符号是**语义载体**
  （禁行 / 注意 / 已过）⇒ 抹掉 = 纪律语义丢失 = **真损坏** ⇒ 本门该红。
- 代码注释层：这三个符号是**规则明列禁用**的（R-DECOR-1，规则正文
  `RUST-STANDARDS.md` §17.12；机械化门 `plugins/scripts/ops/nt-no-star-noise.sh`
  + 棘轮清单 `plugins/scripts/decor-noise-baseline.txt`）⇒ 代码文件里少一个符号
  是**在执行政策**，不是损坏。
  ⇒ 若不按域过滤，本门会与那道门对着干（把刻意清理报成损坏）⇒ 恒红 ⇒ 门等于没有门。
  ⇒ 确需全量审计时用 `--scope all`（那时看到的是「代码文件少了符号」= 政策执行记录）。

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

# ⑤ 自证能失败（合成夹具：死态必红 / 活态必绿 / 域过滤生效）
python3 plugins/scripts/ops/nt_marker_restore.py --selftest
```

## 设计口径

- **按字节判损**（不靠肉眼、不靠字符集猜测）。
- 恢复**不丢别人的改动**：行级合并（`difflib`）——内容未变的行取 HEAD 的**带标记**版本，
  内容变了的行**原样保留**工作树版本。
- 写前**重校验哈希**（竞态保护）：文件在分析后被他人改写 ⇒ 跳过并报告，不覆盖。
- 只处理**已跟踪**文件（未跟踪的新文件没有 HEAD 对照 ⇒ 跳过）。
- 退出码：`0` = 无损失（`--check`）；`1` = 有损失/有跳过项；`2` = 用法错；
  `--selftest` 期望不满足 ⇒ `1`。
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

# 审计域：md = 只审 markdown 文档层（默认；理由见模块头「审计域」一节）；all = 全文件。
SCOPES = ("md", "all")


def scope_ok(path: str, scope: str) -> bool:
    """域过滤：文档层（md）之外，代码文件里的三个符号是**规则明列禁用**的
    ⇒ 代码文件少一个符号 = 执行政策（nt-no-star-noise.sh 那一道门管），
    **不是损坏** ⇒ 不按域过滤就会与那道门对着干（恒红 = 门等于没有门）。"""
    if scope == "all":
        return True
    return path.lower().endswith(".md")


def _sh(*args: str, repo: Path | None = None) -> bytes:
    return subprocess.run(list(args), cwd=str(repo or REPO), capture_output=True).stdout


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


def head_blob(path: str, repo: Path | None = None) -> bytes | None:
    out = _sh("git", "show", f"HEAD:{path}", repo=repo)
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


def check_worktree(repo: Path | None = None, scope: str = "md") -> list[tuple[str, str, int]]:
    files = _sh("git", "diff", "--name-only", repo=repo).decode("utf-8", "replace").split()
    out: list[tuple[str, str, int]] = []
    for f in files:
        if not scope_ok(f, scope):
            continue
        p = (repo or REPO) / f
        if not p.exists():
            continue
        cur = p.read_bytes()
        head = head_blob(f, repo=repo)
        if not head:
            continue
        hc, cc = marker_counts(head), marker_counts(cur)
        for name in MARKERS:
            if cc[name] < hc[name]:
                out.append((f, name, hc[name] - cc[name]))
    return out


def check_range(
    base: str, head: str, repo: Path | None = None, scope: str = "md"
) -> list[tuple[str, str, str, int]]:
    commits = _sh("git", "log", "--format=%h", f"{base}..{head}", repo=repo).decode().split()
    out: list[tuple[str, str, str, int]] = []
    for c in commits:
        files = _sh(
            "git", "show", "--name-only", "--format=", "-m", c, repo=repo
        ).decode("utf-8", "replace").split()
        for f in sorted(set(x for x in files if x)):
            if not scope_ok(f, scope):
                continue
            a = _sh("git", "show", f"{c}~1:{f}", repo=repo)
            b = _sh("git", "show", f"{c}:{f}", repo=repo)
            if not a or not b:
                continue
            ac, bc = marker_counts(a), marker_counts(b)
            for name in MARKERS:
                if bc[name] < ac[name]:
                    out.append((c, f, name, ac[name] - bc[name]))
    return out


def restore_worktree(repo: Path | None = None, scope: str = "md") -> tuple[int, int]:
    files = _sh("git", "diff", "--name-only", repo=repo).decode("utf-8", "replace").split()
    restored = 0
    raced = 0
    for f in files:
        if not scope_ok(f, scope):
            continue
        p = (repo or REPO) / f
        if not p.exists():
            continue
        cur = p.read_bytes()
        head = head_blob(f, repo=repo)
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


def selftest() -> int:
    """合成夹具自证**能失败**（新门必须先证明自己会失败）。

    夹具在**临时 git 仓库**里造（不碰本仓、不碰他窗工作树）：
      死态① 提交把标记抹掉   ⇒ `--check --range` 必须命中
      活态① 提交没动标记     ⇒ `--check --range` 必须不命中
      死态② 工作树抹掉标记   ⇒ `--check` 必须命中
      活态② 工作树干净       ⇒ `--check` 必须不命中
      域过滤 代码文件(.rs)里少标记 ⇒ md 域**不**命中 / all 域命中
    """
    import shutil
    import tempfile

    checks: list[tuple[bool, str]] = []
    tmp = Path(tempfile.mkdtemp(prefix="nt-marker-selftest-"))
    repo = tmp / "repo"
    repo.mkdir()

    def git(*args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            ["git", "-c", "user.email=t@t", "-c", "user.name=t", *args],
            cwd=str(repo),
            capture_output=True,
            text=True,
        )

    try:
        git("init", "-q")
        # 初始提交：markdown 里带一个标记（U+26D4），代码文件里也带一个。
        mk = b"\xe2\x9b\x94"  # 标记字节（U+26D4）——按**字节**造，不经字符层（掩码事故的教训）
        (repo / "a.md").write_bytes("标题 ".encode("utf-8") + mk + " 禁行\n".encode("utf-8"))
        (repo / "b.rs").write_bytes("// ".encode("utf-8") + mk + " 禁行\n".encode("utf-8"))
        git("add", "-A")
        git("commit", "-q", "-m", "init")

        # 死态①：提交把 markdown 里的标记抹掉。
        (repo / "a.md").write_bytes("标题 禁行\n".encode("utf-8"))
        git("add", "-A")
        git("commit", "-q", "-m", "strip marker")
        hits = check_range("HEAD~1", "HEAD", repo=repo, scope="md")
        checks.append(
            (
                len(hits) == 1 and hits[0][1] == "a.md" and hits[0][3] == 1,
                f"死态① 提交抹掉标记 ⇒ range 审计命中（实得 {hits}）",
            )
        )
        # 死态① 的代码侧对照：.rs 里也抹一个 ⇒ all 域命中两个。
        (repo / "b.rs").write_bytes("// 禁行\n".encode("utf-8"))
        git("add", "-A")
        git("commit", "-q", "-m", "strip marker in rs")
        hits_md = check_range("HEAD~1", "HEAD", repo=repo, scope="md")
        hits_all = check_range("HEAD~1", "HEAD", repo=repo, scope="all")
        checks.append(
            (len(hits_md) == 0, f"域过滤 代码文件(.rs)少标记 ⇒ md 域不命中（实得 {hits_md}）")
        )
        checks.append(
            (
                len(hits_all) == 1 and hits_all[0][1] == "b.rs",
                f"域过滤 all 域仍能命中 .rs（实得 {hits_all}）",
            )
        )

        # 活态①：提交没动标记 ⇒ range 审计不命中。
        (repo / "c.md").write_bytes("新文件 正常内容\n".encode("utf-8"))
        git("add", "-A")
        git("commit", "-q", "-m", "no marker change")
        hits = check_range("HEAD~1", "HEAD", repo=repo, scope="all")
        checks.append((not hits, f"活态① 提交没动标记 ⇒ range 审计不命中（实得 {hits}）"))

        # 活态②：工作树干净 ⇒ 工作树审计不命中。
        hits = check_worktree(repo=repo, scope="md")
        checks.append((not hits, f"活态② 工作树干净 ⇒ 工作树审计不命中（实得 {hits}）"))

        # 死态②：HEAD 里带标记、工作树里被抹掉 ⇒ 工作树审计命中。
        # （口径：工作树审计比的是「相对 HEAD 少了多少」⇒ 夹具必须先让 HEAD 里有标记。）
        (repo / "a.md").write_bytes("标题 ".encode("utf-8") + mk + " 禁行\n".encode("utf-8"))
        git("add", "-A")
        git("commit", "-q", "-m", "restore marker in md")
        hits = check_worktree(repo=repo, scope="md")
        checks.append(
            (not hits, f"活态③ 工作树与 HEAD 一致 ⇒ 不命中（实得 {hits}）")
        )
        (repo / "a.md").write_bytes("标题 禁行\n".encode("utf-8"))
        hits = check_worktree(repo=repo, scope="md")
        checks.append(
            (
                len(hits) == 1 and hits[0][0] == "a.md" and hits[0][2] == 1,
                f"死态② 工作树抹掉标记 ⇒ 工作树审计命中（实得 {hits}）",
            )
        )
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    fails = [name for ok, name in checks if not ok]
    for ok, name in checks:
        print(f"[selftest] {'PASS' if ok else 'FAIL'} {name}")
    print(f"[selftest] {len(checks) - len(fails)}/{len(checks)} PASS")
    return 1 if fails else 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="只审计（默认行为）")
    ap.add_argument("--restore", action="store_true", help="把丢掉的标记放回（保留其他改动）")
    ap.add_argument("--range", help="审计提交区间 base..head")
    ap.add_argument("--report", help="把报告写到该文件")
    ap.add_argument(
        "--scope",
        choices=SCOPES,
        default="md",
        help="审计域：md=只审 markdown 文档层（默认；代码注释层那三个符号是规则禁用的）· all=全文件",
    )
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证能失败（死/活两态）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    lines: list[str] = []
    rc = 0
    if args.range:
        base, _, head = args.range.partition("..")
        findings = check_range(base, head or "HEAD", scope=args.scope)
        lines.append(f"# 标记损失审计：{args.range}（域：{args.scope}）")
        lines.append(f"受损项：{len(findings)}")
        for c, f, name, n in findings:
            lines.append(f"- `{c}` {f} [{name}] -{n}")
        if findings:
            rc = 1
    else:
        findings = check_worktree(scope=args.scope)
        lines.append(f"# 标记损失审计：工作树 vs HEAD（域：{args.scope}）")
        lines.append(f"受损项：{len(findings)}（合计 {sum(x[2] for x in findings)} 个标记）")
        for f, name, n in findings[:200]:
            lines.append(f"- {f} [{name}] -{n}")
        if len(findings) > 200:
            lines.append(f"- …（其余 {len(findings) - 200} 项见 --report 全文）")
        if findings:
            rc = 1
        if args.restore:
            restored, raced = restore_worktree(scope=args.scope)
            lines.append(f"恢复：{restored} 个文件；竞态跳过 {raced}")
            after = check_worktree(scope=args.scope)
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
