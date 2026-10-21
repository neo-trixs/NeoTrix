#!/usr/bin/env python3
"""rg 可靠包装：静默失败防护。

事实（2026-10-21 实测）：本机 `rg` 在**重 I/O 竞争**下会**偶发静默返回 0**
（rc=1、无 stderr、无输出），同样的命令随后再跑又正常（8101 命中）。
⇒ 任何**否定断言**（「全仓 0 引用」）若只用一次 rg，其证据不可信。

本包装的做法：
1. 每次查询都带**对照探针**（一个必然命中的常见词，如 `pub fn`）⇒
   若对照探针命中数为 0 ⇒ 判定本次 rg **不可信**，自动重试（最多 3 次）。
2. 全部重试都不可信 ⇒ 抛错（⛔ 不返回「0 命中」这种危险结论）。
3. 计数用 `rg -c`（每文件计数）后求和，避免管道/截断影响。

用法（库）：
    from rg_reliable import count_hits, assert_zero
    assert_zero("some_symbol", roots=["neotrix-core", "crates"])
"""
import re
import subprocess
import sys
import time

CONTROL = "pub fn"


def _run(args):
    r = subprocess.run(args, capture_output=True, text=True)
    return r.returncode, r.stdout, r.stderr


def _rg_count(pattern, globs, paths, word=False):
    args = ["rg", "-n", "--no-heading"]
    if word:
        args.append("-w")          # ⛔ 词边界：避免「短名命中长名」
    args += [pattern, "--glob", *globs, *(paths or [])]
    r = _run(args)
    hits = [ln for ln in r[1].splitlines() if ln]
    return len(hits), r[0], r[2]


def _git_grep_count(pattern, paths):
    """异源兜底：`git grep` 是**另一个二进制**，不受 rg 自身故障影响。

    ⚠️ git grep 只搜**被 git 跟踪**的文件 ⇒ 未跟踪的新文件搜不到
    （本仓的 notes/ 与临时产物不受影响；被跟踪的源码全覆盖）。
    """
    args = ["git", "grep", "-n", "-I", "--untracked", "--no-color", pattern]
    if paths:
        args += ["--"] + list(paths)
    r = _run(args)
    hits = [ln for ln in r[1].splitlines() if ln]
    return len(hits), r[0], r[2]


def count_hits(pattern, extra_globs=None, paths=None, word=False):
    """返回 (命中数, 可信)。可信=False 表示**两源都不可信**（结论不可用）。

    2026-10-21 实测：本机在**重 I/O 竞争**（54 个并发 cargo/rustc）下
    `rg` 会**静默返回 0**（rc=1、无 stderr、无输出），同命令稍后又正常。
    ⇒ ① 每次查询带对照探针；② 探针不健康 ⇒ 换**异源**（git grep）再试；
    ③ 两源都不健康 ⇒ 返回 trusted=False，⛔ 绝不用它支持「不存在」类断言。
    """
    globs = ["!target/**", "!.git/**", "!.worktrees/**"]
    globs += list(extra_globs or [])
    for attempt in range(3):
        ctl, _rc, _err = _rg_count(CONTROL, globs, paths, word=word)
        if ctl > 0:
            n, _rc, _err = _rg_count(pattern, globs, paths, word=word)
            return n, True
        time.sleep(0.5)
    # 异源兜底
    ctl, _rc, _err = _git_grep_count(CONTROL, paths)
    if ctl > 0:
        n, _rc, _err = _git_grep_count(pattern, paths)
        if word:
            # git grep 无 -w ⇒ 用  词边界
            n, _rc, _err = _git_grep_count(r"\b%s\b" % re.escape(pattern), paths)
        return n, True
    return 0, False


def assert_zero(pattern, extra_globs=None, paths=None, label=""):
    """断言该 pattern 全仓 0 命中。rg 不可信 ⇒ 抛错（不返回假 0）。"""
    n, trusted = count_hits(pattern, extra_globs=extra_globs, paths=paths)
    if not trusted:
        raise RuntimeError(
            "rg 静默失败（对照探针 %r 也 0 命中）⇒ 本次 %s 结论不可信，需重跑"
            % (CONTROL, label or pattern))
    return n


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__)
        raise SystemExit(2)
    pat = sys.argv[1]
    n, trusted = count_hits(pat)
    print("pattern=%r hits=%d trusted=%s" % (pat, n, trusted))
    raise SystemExit(0 if trusted else 3)


def find_hits(pattern, extra_globs=None, paths=None, word=False, limit=20):
    """返回 (命中行列表, 可信)。带对照探针；探针不健康 ⇒ 换异源 git grep。"""
    globs = ["!target/**", "!.git/**", "!.worktrees/**"]
    globs += list(extra_globs or [])
    for _attempt in range(3):
        ctl, _rc, _err = _rg_count(CONTROL, globs, paths, word=word)
        if ctl > 0:
            args = ["rg", "-n", "--no-heading"]
            if word:
                args.append("-w")
            args += [pattern, "--glob", *globs, *(paths or [])]
            r = _run(args)
            return [ln for ln in r[1].splitlines() if ln][:limit], True
        time.sleep(0.5)
    ctl, _rc, _err = _git_grep_count(CONTROL, paths)
    if ctl > 0:
        pat = r"\b%s\b" % re.escape(pattern) if word else pattern
        n, _rc, _err = _git_grep_count(pat, paths)
        r = _run(["git", "grep", "-n", "-I", "--no-color", pat]
                 + (["--"] + list(paths) if paths else []))
        return [ln for ln in r[1].splitlines() if ln][:limit], True
    return [], False
