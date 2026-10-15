#!/usr/bin/env python3
"""nt_hot.py — 统一文件热度判定（epoch 口径）.

为什么需要这个脚本（2026-10-15 立，有实证）：
  本机 `find <file> -mmin -10` 的时间谓词**全坏** —— 1 年前的文件同时
  匹配 `-mmin -10` 和 `-mmin +60`（实测复现，见 R-GRAN-9）。
  此前所有 `find -mmin` 的 HOT/COLD 判定全部不可信（万幸每次实质动作
  另有 git-status/内容归属兜底，未出事故）。

判据（唯一真源，epoch 秒级）：
  age_min = (now - os.path.getmtime(f)) / 60
  age_min < minutes ⇒ HOT，否则 COLD。

用法：
  nt_hot.py [--minutes N] [--quiet] <file...>
  默认 N=10（与"近 10 分钟热文件不动"约定对齐）。

退出码：
  0 = 全部 COLD（可编辑）；
  1 = 至少一个 HOT（别碰）；
  2 = 用法错 / 有文件不存在（MISSING 单独成类：不存在≠可编辑，
      多半是路径打错了，静默当 COLD 会掩盖笔误）。

输出（machine-readable，供脚本消费）：
  HOT <age-min> <file> / COLD <age-min> <file> / MISSING <file>
  --quiet 时只输出码，不打印。
"""

import os
import sys
import time


def classify(path: str, minutes: float) -> tuple[str, float]:
    """返回 (HOT|COLD|MISSING, age_min)。MISSING 的 age 为 -1."""
    try:
        age = (time.time() - os.path.getmtime(path)) / 60.0
    except OSError:
        return ("MISSING", -1.0)
    return ("HOT" if age < minutes else "COLD", age)


def main(argv: list[str]) -> int:
    minutes = 10.0
    quiet = False
    files: list[str] = []
    it = iter(argv)
    for a in it:
        if a == "--minutes":
            try:
                minutes = float(next(it))
            except (StopIteration, ValueError):
                print("nt_hot: --minutes 缺数字", file=sys.stderr)
                return 2
        elif a == "--quiet":
            quiet = True
        elif a in ("-h", "--help"):
            print(__doc__)
            return 0
        elif a == "--selftest":
            return selftest()
        elif a.startswith("-"):
            print(f"nt_hot: 未知参数 {a}", file=sys.stderr)
            return 2
        else:
            files.append(a)
    if not files:
        print("nt_hot: 缺文件参数", file=sys.stderr)
        return 2

    rc = 0
    for f in files:
        tag, age = classify(f, minutes)
        if not quiet:
            if tag == "MISSING":
                print(f"MISSING {f}")
            else:
                print(f"{tag} {age:.1f} {f}")
        if tag == "HOT":
            rc = 1
        elif tag == "MISSING" and rc == 0:
            rc = 2
    return rc


def selftest() -> int:
    """合成夹具：死（旧文件判 COLD）/ 活（新文件判 HOT）两态都必须判对。"""
    import tempfile

    failures: list[str] = []

    def check(cond: bool, name: str) -> None:
        if not cond:
            failures.append(name)

    with tempfile.TemporaryDirectory(prefix="nt_hot_selftest_") as d:
        fresh = os.path.join(d, "fresh.txt")
        with open(fresh, "w", encoding="utf-8") as fh:
            fh.write("new")
        old = os.path.join(d, "old.txt")
        with open(old, "w", encoding="utf-8") as fh:
            fh.write("old")
        # 把 old 回拨 1 天（3600*24 秒）。
        ancient = time.time() - 86400.0
        os.utime(old, (ancient, ancient))
        gone = os.path.join(d, "gone.txt")

        t1, a1 = classify(fresh, 10.0)
        check(t1 == "HOT", f"新文件应 HOT，实得 {t1}")
        t2, a2 = classify(old, 10.0)
        check(t2 == "COLD", f"1 天前文件应 COLD，实得 {t2}")
        t3, _ = classify(gone, 10.0)
        check(t3 == "MISSING", f"不存在文件应 MISSING，实得 {t3}")
        # 边界：阈值本身不算热（age < minutes 才 HOT）。
        check(a1 >= 0.0, "新文件 age 应非负")
        check(a2 > 60.0, f"旧文件 age 应 >60min，实得 {a2:.1f}")

    # 退出码语义：全 COLD ⇒ 0；有 HOT ⇒ 1；有 MISSING ⇒ 2。
    with tempfile.TemporaryDirectory(prefix="nt_hot_rc_") as d:
        c = os.path.join(d, "c.txt")
        with open(c, "w", encoding="utf-8") as fh:
            fh.write("c")
        ancient = time.time() - 86400.0
        os.utime(c, (ancient, ancient))
        check(main(["--quiet", c]) == 0, "全 COLD 应 exit 0")

    if failures:
        print("nt_hot --selftest FAIL:")
        for f in failures:
            print(f"  - {f}")
        return 1
    print("nt_hot --selftest PASS（新判 HOT / 旧判 COLD / 缺失判 MISSING）")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
