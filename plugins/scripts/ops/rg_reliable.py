#!/usr/bin/env python3
"""rg 可靠包装：静默失败防护。

事实（2026-10-21 实测）：本机 `rg` 在**重 I/O 竞争**下会**偶发静默返回 0**
（rc=1、无 stderr、无输出），同样的命令随后再跑又正常（8101 命中）。
⇒ 任何**否定断言**（「全仓 0 引用」）若只用一次 rg，其证据不可信。

本包装的做法：
1. 每次查询都带**对照探针**（一个必然命中的常见词，如 `pub fn`）⇒
   若对照探针命中数为 0 ⇒ 判定本次 rg **不可信**，自动重试（最多 3 次）。
2. 全部重试都不可信 ⇒ 抛错（不返回「0 命中」这种危险结论）。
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
        args.append("-w")          # 词边界：避免「短名命中长名」
    args.append(pattern)
    # `--glob` 一次只吃一个值：原先 `"--glob", *globs` 会把第 2、3 个 glob
    # 当成**位置参数路径** ⇒ rg 报 `No such file or directory` 且 stdout 空
    # ⇒ 对照探针恒 0 ⇒ 主路径**从不生效**，每次调用都悄悄退到 git grep。
    for g in globs:
        args += ["--glob", g]
    args += list(paths or [])
    r = _run(args)
    hits = [ln for ln in r[1].splitlines() if ln]
    return len(hits), r[0], r[2]


def _git_grep_count(pattern, paths, word=False):
    """异源兜底：`git grep` 是**另一个二进制**，不受 rg 自身故障影响。

    git grep 只搜**被 git 跟踪**的文件 ⇒ 未跟踪的新文件搜不到
    （本仓的 notes/ 与临时产物不受影响；被跟踪的源码全覆盖）。
    """
    # -E：git grep 默认是 **BRE**，裸 `|` 是**字面量** ⇒ 任何
    # `A|B` 型 pattern 恒 0 命中，却仍被标 trusted=True（假阴性 + 假可信）。
    # -w：git grep **确实**有 -w（`git grep --help`），旧注释「无 -w」不实；
    # 用 -w 取代 `\\b` 拼接，避免 re.escape 把 `|` 转义成字面量。
    args = ["git", "grep", "-n", "-I", "--untracked", "--no-color", "-E"]
    if word:
        args.append("-w")
    args.append(pattern)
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
    ③ 两源都不健康 ⇒ 返回 trusted=False，绝不用它支持「不存在」类断言。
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
        n, _rc, _err = _git_grep_count(pattern, paths, word=word)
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


def _selftest():
    """门自证（2026-10-28 立）：死/活两态都必须判对。

    本门的历史失效不是「rg 静默 0」，而是**两个 argv 缺陷**：
    ① `--glob` 只吃一个值 ⇒ 多余 glob 变成**位置路径** ⇒ rg 报错、stdout 空
       ⇒ 对照探针恒 0 ⇒ 主路径**从不生效**，全靠 git grep 兜底；
    ② git grep 默认 BRE ⇒ 裸 `|` 是字面量 ⇒ `A|B` 恒 0，却仍标 trusted=True
       （**假阴性 + 假可信**，正是本工具存在的理由被反噬）。
    下面 T1/T2 就是这两个缺陷的**变异证据**：修复前任一条不成立。
    """
    globs = ["!target/**", "!.git/**", "!.worktrees/**"]
    fails = []

    # T3：rg 主路径必须真的活着（缺陷 ① 的直接反证）
    ctl, rc, err = _rg_count(CONTROL, globs, None)
    if ctl == 0:
        fails.append("T3 rg 主路径仍不可用（对照探针 0 命中；rc=%d err=%s）"
                     % (rc, err.strip().splitlines()[:1]))

    # T2：异或探针 —— 一个必然存在的真符号，必须判「活」
    live = "count_hits"
    n, trusted = count_hits(live)
    if not trusted or n == 0:
        fails.append("T2 活符号 %r 判成 hits=%d trusted=%s（应 >0 且可信）"
                     % (live, n, trusted))

    # T1：交替式必须命中（缺陷 ② 的直接反证：修复前恒 0 且 trusted=True）
    # ⚠️ 同 T4：交替串必须拼出来。写成整串字面量 ⇒ `A|B` 作为**字面量**真实存在于
    # 本文件 ⇒ 即使 git grep 退化成 BRE（裸 | 当字面量）也照样命中 ⇒ T7 抓不到 M2。
    # 2026-10-28 实测两次栽在同一类自指夹具上（T4 整串、T1/T7 交替串）。
    alt = "count_hits" + "|" + "assert_zero"
    n, trusted = count_hits(alt)
    if not trusted or n == 0:
        fails.append("T1 交替式 %r 判成 hits=%d trusted=%s（BRE/ERE 回归）"
                     % (alt, n, trusted))

    # T4：真死符号必须判 0 **且**可信 —— 否则「0 命中」永远无法作为证据
    # ⚠️ 必须**拼**出来：写成整串字面量会让它在本文件里真实存在（自指夹具），
    # T4 就永远判不出 0 —— 2026-10-28 首版自证即踩此坑并因此报红。
    dead = "nt_probe_" + "absent_" + "9e3f7a"
    n, trusted = count_hits(dead)
    if not trusted or n != 0:
        fails.append("T4 死符号 %r 判成 hits=%d trusted=%s（应 0 且可信）"
                     % (dead, n, trusted))

    # T5：词边界不得被长名污染（短名命中长名 = 假「活」）
    n_w, _ = count_hits("find_hit", word=True)
    n_raw, _ = count_hits("find_hit")
    if n_w > n_raw:
        fails.append("T5 word=True 命中 %d > 不加边界 %d（词边界失效）"
                     % (n_w, n_raw))

    # T6：find_hits 与 count_hits 不得对同一 pattern 给出矛盾的「存在」结论
    lines, trusted = find_hits(alt, limit=50)
    if not trusted or not lines:
        fails.append("T6 find_hits 对 %r 返回空/不可信（trusted=%s）" % (alt, trusted))

    # T7/T8：**白盒**直打异源源。
    # 为什么必须白盒：rg 健康时 count_hits 永远走主路径，git grep 分支
    # 根本不被触发 ⇒ 只测黑盒会让「git grep 用 BRE ⇒ 交替式恒 0」这个缺陷
    # **无法被自证抓到**（2026-10-28 实测：把 -E 撤掉，6/6 仍报 PASS）。
    # 报 PASS 却结构上不可能失败 ⇒ 就是本仓记过的那一类门。
    n_gg_alt, _rc, _err = _git_grep_count(alt, None)
    if n_gg_alt == 0:
        fails.append("T7 git grep 对交替式 %r 返 0（BRE 回归：裸 | 是字面量，须 -E）"
                     % alt)
    n_gg_live, _rc, _err = _git_grep_count(live, None)
    if n_gg_live == 0:
        fails.append("T8 git grep 对活符号 %r 返 0 ⇒ 异源本身不可用" % live)
    # T9：git grep 的词边界必须走 -w（旧实现用 \b + re.escape，会把 | 吃掉）
    alt2 = "count_hits" + "|" + "find_hits"
    n_gg_w, _rc, _err = _git_grep_count(alt2, None, word=True)
    n_gg, _rc, _err = _git_grep_count(alt2, None)
    if n_gg_w > n_gg:
        fails.append("T9 git grep word=True 命中 %d > 不加边界 %d（-w 未生效）"
                     % (n_gg_w, n_gg))

    if fails:
        for f in fails:
            print("FAIL:", f)
        return 1
    print("PASS: rg_reliable 自证 9/9（rg 主路径活 · 活符号 · 交替式 · 死符号判 0 且可信 · 词边界 · 两函数一致 · 异源交替/存活/-w）")
    return 0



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
            args.append(pattern)
            for g in globs:                    # --glob 一次只吃一个值
                args += ["--glob", g]
            args += list(paths or [])
            r = _run(args)
            return [ln for ln in r[1].splitlines() if ln][:limit], True
        time.sleep(0.5)
    ctl, _rc, _err = _git_grep_count(CONTROL, paths)
    if ctl > 0:
        args = ["git", "grep", "-n", "-I", "--no-color", "-E"]
        if word:
            args.append("-w")
        args.append(pattern)
        if paths:
            args += ["--"] + list(paths)
        r = _run(args)
        return [ln for ln in r[1].splitlines() if ln][:limit], True
    return [], False


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "--selftest":
        raise SystemExit(_selftest())
    if len(sys.argv) < 2:
        print(__doc__)
        raise SystemExit(2)
    pat = sys.argv[1]
    n, trusted = count_hits(pat)
    print("pattern=%r hits=%d trusted=%s" % (pat, n, trusted))
    raise SystemExit(0 if trusted else 3)
