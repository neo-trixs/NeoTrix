#!/usr/bin/env python3
"""nt_touch_check.py — 动手前文件状态 reporter（共享工作树并发公约的取证助手）

背景：同文件双窗口并行改会互相夹带（`--only` 取工作树内容，挡不住）。
本工具只**报告三项事实**，不下"能不能碰"的结论：
  1. git 状态：clean / modified(tracked dirty) / untracked / missing
  2. mtime 距今（分钟）：近 10 分钟标 CAUTION（公约阈值，见 AGENTS.md）
  3. 是否在调用方声明的文件列表里（--claim 可重复）

⛔ 能力边界（先说清楚，比报 PASS 重要）：
  - CAUTION ≠ 他人的，TOUCHABLE ≠ 安全的。git 作者元数据全是 openhands，
    "谁写的"不可判定，任何据此的自动门都会退化成静默通过。
  - 所以本工具**恒退出 0**：它是 reporter，不是 gate（R-GRAN-3：
    首版判据不得采信为门）。要拦人，靠开工前声明文件列表的约定，不靠本工具。

用法: python3 scripts/ops/nt_touch_check.py [--claim PATH]... PATH...
示例: python3 scripts/ops/nt_touch_check.py --claim a.rs --claim b.rs a.rs b.rs c.rs
退出码: 恒 0（报告模式）。
"""
import os
import subprocess
import sys
import time


def git_status(path):
    r = subprocess.run(
        ["git", "status", "--porcelain", "--", path],
        capture_output=True, text=True)
    out = r.stdout.strip()
    if not out:
        return "clean" if os.path.exists(path) else "missing"
    if out.startswith("??"):
        return "untracked"
    return "modified"


def mtime_age_min(path):
    try:
        return (time.time() - os.stat(path).st_mtime) / 60.0
    except OSError:
        return None

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main(argv):
    if "--selftest" in sys.argv:
        selftest()
        return 0
    claims, paths = set(), []
    it = iter(argv)
    for a in it:
        if a == "--claim":
            try:
                claims.add(next(it))
            except StopIteration:
                print("ERR: --claim 缺路径", file=sys.stderr)
                return 0
        else:
            paths.append(a)
    if not paths:
        print("用法: nt_touch_check.py [--claim PATH]... PATH...", file=sys.stderr)
        return 0
    for p in paths:
        st = git_status(p)
        age = mtime_age_min(p)
        age_s = f"{age:.1f}min" if age is not None else "n/a"
        flag = ""
        if st in ("modified", "untracked"):
            flag = "CAUTION(uncommitted)"
        elif age is not None and age < 10:
            flag = "CAUTION(recent)"
        claimed = "claimed" if p in claims else "UNCLAIMED"
        print(f"{p}\tgit={st}\tmtime={age_s}\t{claimed}\t{flag}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
