#!/usr/bin/env python3
"""WIP 认领与超时接管（advisory）—— 把「不碰他窗在途改动」从永久纪律变成有时限的等待。

## 为什么需要

共享工作树里「不碰他窗在途改动」这条纪律**成本是常态的，不是偶发的**：
2026-10-21 那一批有三件事只因这一条而只能记录不能修
（`market.rs` 的一行、注册表 47 处裁决、桌面端 crate 拆面）。

而仓库里已有一套「超期未认领 ⇒ 自动兜底 patch」的机制
（`plugins/scripts/ops/nt_worktree_gate.sh`），说明**登记 + 超时**这套口径是
既有的，不必新造。本工具补上同样式的**文件级**认领：

- `claim` 登记「谁在改哪个文件、预计多久」
- `list` 列出认领与状态
- `scan` 列出**无人认领且已经凉了一段时间**的未提交改动（存量 WIP 清单）
- `check` 列出**超时且期间无活动**的认领 ⇒ 可接管候选

**只 advisory**：本工具不自动接管任何文件，也不碰工作树。
接管是人的决定（先 patch 兜底），本工具只负责把「等了很久还没人应答」显式化。

## 认领表

`.neotrix/wip-claims.tsv`，tab 分隔：

```
<路径>	<认领人>	<认领时刻 ISO>	<预计分钟数>	<备注>
```

## 用法

```sh
python3 plugins/scripts/ops/nt_wip_claim.py claim crates/x/src/y.rs --owner win-a --minutes 90
python3 plugins/scripts/ops/nt_wip_claim.py list
python3 plugins/scripts/ops/nt_wip_claim.py scan --stale-minutes 120
python3 plugins/scripts/ops/nt_wip_claim.py check --strict
python3 plugins/scripts/ops/nt_wip_claim.py release crates/x/src/y.rs
python3 plugins/scripts/ops/nt_wip_claim.py --selftest
```

退出码：0=正常（`check --strict` 且有超时候选时为 1）；2=用法/输入错。
"""

import argparse
import datetime as dt
import io
import json
import os
import subprocess
import sys
import tempfile

CLAIMS_REL = ".neotrix/wip-claims.tsv"
NOW_FMT = "%Y-%m-%dT%H:%M:%S"


def now_iso():
    return dt.datetime.now().replace(microsecond=0).isoformat()


def parse_iso(s):
    try:
        return dt.datetime.strptime(s, NOW_FMT)
    except (ValueError, TypeError):
        return None


def claims_path(root):
    return os.path.join(root, CLAIMS_REL)


def load_claims(root):
    """读认领表，返回 [{path, owner, claimed_at, minutes, note}]。"""
    p = claims_path(root)
    rows = []
    if not os.path.exists(p):
        return rows
    with io.open(p, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) < 4:
                continue
            note = parts[4] if len(parts) > 4 else ""
            rows.append({"path": parts[0].strip(), "owner": parts[1].strip(),
                         "claimed_at": parts[2].strip(), "minutes": parts[3].strip(),
                         "note": note})
    return rows


def save_claims(root, rows):
    p = claims_path(root)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    header = ("# WIP 认领表 —— 谁在改哪个文件、预计多久\n"
              "# 机器消费：plugins/scripts/ops/nt_wip_claim.py\n"
              "# 列：<路径>\\t<认领人>\\t<认领时刻 ISO>\\t<预计分钟数>\\t<备注>\n"
              "# 超时且期间无活动 ⇒ 可接管候选（只报告，接管由人决定）\n")
    with io.open(p, "w", encoding="utf-8") as f:
        f.write(header)
        for r in rows:
            f.write("%s\t%s\t%s\t%s\t%s\n" % (r["path"], r["owner"], r["claimed_at"],
                                               r["minutes"], r.get("note", "")))


def claim(root, path, owner, minutes, note=""):
    rows = load_claims(root)
    rows = [r for r in rows if r["path"] != path]
    rows.append({"path": path, "owner": owner, "claimed_at": now_iso(),
                 "minutes": str(minutes), "note": note})
    save_claims(root, rows)
    return rows


def release(root, path):
    rows = load_claims(root)
    kept = [r for r in rows if r["path"] != path]
    save_claims(root, kept)
    return len(rows) - len(kept)


def git_dirty_files(root):
    """未提交改动的文件清单（已跟踪文件 + 未跟踪文件）。"""
    try:
        p = subprocess.run(["git", "status", "--porcelain"], cwd=root,
                           capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return []
    if p.returncode != 0:
        return []
    out = []
    for line in p.stdout.splitlines():
        if len(line) < 4:
            continue
        st, name = line[:2], line[3:].strip()
        if " -> " in name:  # 重命名
            name = name.split(" -> ")[-1].strip()
        if st.strip() == "" and not name:
            continue
        out.append(name)
    return out


def mtime_minutes(root, rel):
    full = os.path.join(root, rel)
    if not os.path.exists(full):
        return None
    return (dt.datetime.now().timestamp() - os.path.getmtime(full)) / 60.0


def scan_unclaimed(root, stale_minutes):
    """无人认领 + 凉了一段时间的未提交改动。"""
    claimed = {r["path"] for r in load_claims(root)}
    out = []
    for rel in git_dirty_files(root):
        if rel in claimed:
            continue
        age = mtime_minutes(root, rel)
        if age is None:
            continue
        if age >= stale_minutes:
            out.append({"path": rel, "idle_minutes": int(age)})
    out.sort(key=lambda x: -x["idle_minutes"])
    return out


def check_overdue(root):
    """超时且期间无活动的认领 ⇒ 可接管候选。"""
    out = []
    now = dt.datetime.now()
    for r in load_claims(root):
        started = parse_iso(r["claimed_at"])
        if started is None:
            out.append({"path": r["path"], "owner": r["owner"], "why": "认领时刻无法解析"})
            continue
        try:
            eta = float(r["minutes"])
        except ValueError:
            out.append({"path": r["path"], "owner": r["owner"], "why": "预计分钟数非法"})
            continue
        deadline = started + dt.timedelta(minutes=eta)
        if now < deadline:
            continue
        age = mtime_minutes(root, r["path"])
        touched = age is not None and age < (now - started).total_seconds() / 60.0
        if touched:
            continue  # 认领期间还有活动 ⇒ 不是「放着不管」
        out.append({"path": r["path"], "owner": r["owner"],
                    "eta_minutes": int(eta),
                    "idle_minutes": int(age) if age is not None else None,
                    "why": "已过预计时长且期间无文件活动"})
    return out


def _selftest():
    """死/活两态：活认领不报超时；超时且无活动 ⇒ 报可接管候选。"""
    root = tempfile.mkdtemp(prefix="nt_wip_claim_selftest_")
    try:
        # 活态：刚认领 90 分钟 ⇒ 不算超时
        claim(root, "a.rs", "win-a", 90, "刚开工")
        assert not check_overdue(root), check_overdue(root)
        # 死态：认领时刻很久以前、预计 1 分钟、文件期间无活动
        rows = load_claims(root)
        rows[0]["claimed_at"] = (dt.datetime.now() - dt.timedelta(hours=5)).replace(
            microsecond=0).isoformat()
        rows[0]["minutes"] = "1"
        save_claims(root, rows)
        over = check_overdue(root)
        assert len(over) == 1, over
        assert over[0]["path"] == "a.rs", over
        # 活态二：认领期间文件有活动 ⇒ 不算「放着不管」
        with io.open(os.path.join(root, "a.rs"), "w", encoding="utf-8") as f:
            f.write("x\n")
        rows = load_claims(root)
        rows[0]["claimed_at"] = (dt.datetime.now() - dt.timedelta(hours=5)).replace(
            microsecond=0).isoformat()
        save_claims(root, rows)
        assert not check_overdue(root), check_overdue(root)
        # 放行：release 后不再有认领
        assert release(root, "a.rs") == 1
        assert not load_claims(root)
        print("selftest ok: nt_wip_claim（活 2 绿 / 死 1 红）")
    finally:
        import shutil
        shutil.rmtree(root, ignore_errors=True)


def main(argv=None):
    ap = argparse.ArgumentParser(add_help=True)
    ap.add_argument("--root", default=".", help="仓库根（默认当前目录）")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--selftest", action="store_true", help="死/活两态自证")
    sub = ap.add_subparsers(dest="cmd")

    p_claim = sub.add_parser("claim", help="登记认领")
    p_claim.add_argument("path")
    p_claim.add_argument("--owner", required=True)
    p_claim.add_argument("--minutes", type=int, default=60)
    p_claim.add_argument("--note", default="")

    p_rel = sub.add_parser("release", help="释放认领")
    p_rel.add_argument("path")

    sub.add_parser("list", help="列出认领")

    p_scan = sub.add_parser("scan", help="列出无人认领且已凉的无提交改动")
    p_scan.add_argument("--stale-minutes", type=int, default=120)

    p_check = sub.add_parser("check", help="列出超时且无活动的认领（可接管候选）")
    p_check.add_argument("--strict", action="store_true")

    args = ap.parse_args(argv)

    if args.selftest:
        _selftest()
        return 0

    root = os.path.abspath(args.root)
    cmd = args.cmd or "list"

    if cmd == "claim":
        claim(root, args.path, args.owner, args.minutes, args.note)
        print("[wip-claim] 已认领 %s（%s，预计 %d 分钟）"
              % (args.path, args.owner, args.minutes))
        return 0
    if cmd == "release":
        n = release(root, args.path)
        print("[wip-claim] 已释放 %s（移除 %d 条）" % (args.path, n))
        return 0
    if cmd == "list":
        rows = load_claims(root)
        if args.json:
            print(json.dumps(rows, ensure_ascii=False, indent=2))
        else:
            print("[wip-claim] 认领 %d 条：" % len(rows))
            for r in rows:
                print("  %-60s %-12s %s（%s 分钟）" % (r["path"], r["owner"],
                                                      r["claimed_at"], r["minutes"]))
        return 0
    if cmd == "scan":
        rows = scan_unclaimed(root, args.stale_minutes)
        if args.json:
            print(json.dumps(rows, ensure_ascii=False, indent=2))
        else:
            print("[wip-claim] 无人认领且超过 %d 分钟无活动的未提交改动：%d 个"
                  % (args.stale_minutes, len(rows)))
            for r in rows[:30]:
                print("  %6d 分钟  %s" % (r["idle_minutes"], r["path"]))
        return 0
    if cmd == "check":
        rows = check_overdue(root)
        if args.json:
            print(json.dumps(rows, ensure_ascii=False, indent=2))
        else:
            print("[wip-claim] 超时且期间无活动的认领（可接管候选）：%d 条" % len(rows))
            for r in rows:
                print("  %-60s 认领人 %s（%s）" % (r["path"], r["owner"], r["why"]))
            if rows:
                print("[wip-claim] 接管是人的决定：先 patch 兜底，再动手")
        if args.strict and rows:
            return 1
        return 0
    return 2


if __name__ == "__main__":
    sys.exit(main())
