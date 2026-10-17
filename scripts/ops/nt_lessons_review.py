#!/usr/bin/env python3
"""nt_lessons_review.py — 规则版夜间复盘 (yetone/magpie 熔炼, Apache-2.0)。

熔炼来源: yetone/magpie 方法论文档 (AGENTS 路由 + LESSONS 错题本 +
Seen≥3 升级 + 夜间复盘)。化为已有中可规则化部分：
  返工检测 (同文件 N 天内多 commit) + 薄验证检测 (改 .rs 无测试变更)。
LLM 版复盘 (语义判断"根本不该合") 需模型运行时，无，不装有。
输出为 LESSONS 候选 (人决是否入库)，非自动入库。

用法:
  python3 plugins/scripts/ops/nt_lessons_review.py [--since DAYS] [--json]
  python3 plugins/scripts/ops/nt_lessons_review.py --selftest  # 合成自验证
"""
import argparse
import re
import subprocess
import sys
from collections import defaultdict


def git_log(since_days):
    out = subprocess.run(
        ["git", "log", f"--since={since_days}.days", "--date=short",
         "--pretty=format:%H|%ad|%s", "--name-only"],
        capture_output=True, text=True, check=False,
    ).stdout
    commits = []
    cur = None
    for line in out.splitlines():
        m = re.match(r"^([0-9a-f]{40})\|(\S+)\|(.*)$", line)
        if m:
            cur = {"hash": m.group(1), "date": m.group(2), "subject": m.group(3), "files": []}
            commits.append(cur)
        elif line.strip() and cur is not None:
            cur["files"].append(line.strip())
    return commits


def is_test_path(p):
    pl = p.lower()
    return ("test" in pl) or pl.startswith("tests/") or "/tests/" in pl


def is_code_path(p):
    return p.endswith(".rs") or p.endswith(".py") or p.endswith(".go")


def detect(commits):
    """返回 ([返工候选], [薄验证候选])，纯规则，可单测。"""
    by_file = defaultdict(list)
    for c in commits:
        for f in c["files"]:
            by_file[f].append(c["hash"][:8])
    rework = [(f, hs) for f, hs in sorted(by_file.items())
              if len(set(hs)) >= 2 and is_code_path(f)]
    thin = [c for c in commits
            if any(is_code_path(f) for f in c["files"])
            and not any(is_test_path(f) for f in c["files"])]
    return rework, thin


def selftest():
    """合成数据自验证 (不碰 git)。"""
    fake = [
        {"hash": "a" * 40, "date": "2026-10-12", "subject": "feat x",
         "files": ["src/a.rs", "src/a_test.rs"]},
        {"hash": "b" * 40, "date": "2026-10-13", "subject": "fix x",
         "files": ["src/a.rs"]},
        {"hash": "c" * 40, "date": "2026-10-13", "subject": "docs",
         "files": ["README.md"]},
    ]
    rework, thin = detect(fake)
    assert len(rework) == 1 and rework[0][0] == "src/a.rs", rework
    assert len(thin) == 1 and thin[0]["hash"] == "b" * 40, [c["hash"][:8] for c in thin]
    # 变异自检位: 删 thin 条件任一条即红 (由调用方变异验证，见提交记录)
    print("selftest: rework/thin OK")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", type=int, default=1)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    commits = git_log(args.since)
    rework, thin = detect(commits)
    if args.json:
        import json
        print(json.dumps(
            {"rework": [{"file": f, "commits": hs} for f, hs in rework],
             "thin": [{"hash": c["hash"][:8], "subject": c["subject"]} for c in thin]},
            ensure_ascii=False, indent=1))
        return 0
    print(f"# 复盘 (近{args.since}天, {len(commits)} commits)")
    print(f"## 返工嫌疑 ({len(rework)}): 同文件多 commit")
    for f, hs in rework[:20]:
        print(f"  {f}: {', '.join(hs[:5])}")
    print(f"## 薄验证嫌疑 ({len(thin)}): 改代码无测试变更")
    for c in thin[:20]:
        print(f"  {c['hash'][:8]} {c['subject'][:70]}")
    print("\n以上为候选 (规则启发)，入库 LESSONS 前须人工复核。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
