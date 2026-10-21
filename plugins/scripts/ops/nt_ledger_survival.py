#!/usr/bin/env python3
"""台账生存检查 —— 整文件台账的条目**被静默回退**时点名。

## 为什么需要

`TODO.yml` 是**整文件台账**。别窗基于**更早的 HEAD** 改完再提交时，会把整个文件
替换掉 ⇒ 我新增的条目与 evidence 编辑**被静默回退**，而我的提交**还在 Git 史里**
⇒ 「提交成功」与「我的内容还在」是两件事（2026-10-21 连续实测两次）。

⇒ 本门把「条目是否还活着」变成**机器可查**的事实：

- 扫最近 N 笔碰过台账的提交，逐笔比对其**父提交**与它自己的条目 id 集合；
- 记下每笔提交**新增**了哪些 id；
- 再看这些 id 在 **HEAD** 里是否还在：
  - 还在 ⇒ 正常；
  - 不在了 ⇒ **报出来**，并指出是哪笔提交之后消失的 ⇒ 需人工判：
    「刻意退场（蜕皮制）」还是「被旧版整文件覆盖（事故）」。

## 两种模式

- 默认：报告，exit 0（区分不了「退场」与「事故」⇒ 不替人判）
- `--strict`：有 id 消失即 exit 1

## 用法

```sh
python3 plugins/scripts/ops/nt_ledger_survival.py                # 报告
python3 plugins/scripts/ops/nt_ledger_survival.py --strict       # 有消失即红
python3 plugins/scripts/ops/nt_ledger_survival.py --json
python3 plugins/scripts/ops/nt_ledger_survival.py --selftest     # 死/活两态自证
```

退出码：0=无消失（或默认模式）；1=`--strict` 且有 id 消失；2=用法/输入错。
"""

import argparse
import io
import json
import os
import re
import subprocess
import sys
import tempfile

LEDGER_REL = "TODO.yml"
ID_RE = re.compile(r"^- id: ([A-Za-z0-9_.-]+)\s*$", re.M)


def git(root, *args):
    p = subprocess.run(["git"] + list(args), cwd=root, capture_output=True,
                       text=True, timeout=120)
    return p.returncode, p.stdout, p.stderr


def ids_in(text):
    return set(ID_RE.findall(text))


def ledger_at(root, rev):
    rc, out, _err = git(root, "show", "%s:%s" % (rev, LEDGER_REL))
    if rc != 0:
        return None
    return ids_in(out)


def scan(root, limit=60):
    """返回报告 dict。"""
    rc, out, _err = git(root, "log", "--format=%H", "-n", str(limit), "--", LEDGER_REL)
    if rc != 0:
        raise RuntimeError("读 git log 失败：%s" % _err.strip())
    commits = [c for c in out.split() if c]
    # 每个提交引入的 id（相对其父提交）
    introduced = {}   # id -> [commit, ...]
    vanished = []     # {id, introduced_by, gone_since}
    head_ids = None

    for i, sha in enumerate(commits):
        cur = ledger_at(root, sha)
        if cur is None:
            continue
        parent = ledger_at(root, "%s^" % sha) if i + 1 < len(commits) else None
        if parent is None:
            # 最早的提交：与 HEAD 比不了父，取「比下一笔更老的」不可得 ⇒ 跳过父差分
            parent = set()
        for iid in cur - parent:
            introduced.setdefault(iid, []).append(sha)

    # HEAD 的集合
    rc, out, _err = git(root, "show", "HEAD:%s" % LEDGER_REL)
    head_ids = ids_in(out) if rc == 0 else set()

    # 谁把某个 id「弄没了」：**从旧到新**逐笔扫（旧状态 − 新状态 = 这一笔移除的）
    # ⛔ 方向不能反：从新到旧扫会把「后来新增的」误报成「消失的」（自证实测踩到）。
    alive = set()
    for sha in reversed(commits):
        cur = ledger_at(root, sha)
        if cur is None:
            continue
        for iid in sorted(alive - cur):
            vanished.append({"id": iid, "gone_since": sha,
                             "introduced_by": introduced.get(iid, [])})
        alive = cur
    return {"commits_scanned": len(commits), "head_items": len(head_ids),
            "vanished": vanished}


def _selftest():
    """死/活两态：活态（条目还在）不报；死态（条目被旧版整文件覆盖 ⇒ 消失）必报。"""
    tmp = tempfile.mkdtemp(prefix="nt_ledger_survival_")
    try:
        import shutil
        def w(path, text):
            io.open(os.path.join(tmp, path), "w", encoding="utf-8").write(text)
        w(LEDGER_REL, "items:\n- id: aaa\n- id: bbb\n")
        subprocess.run(["git", "init", "-q"], cwd=tmp, check=True)
        subprocess.run(["git", "config", "user.email", "t@example.com"], cwd=tmp, check=True)
        subprocess.run(["git", "config", "user.name", "t"], cwd=tmp, check=True)
        subprocess.run(["git", "add", LEDGER_REL], cwd=tmp, check=True)
        subprocess.run(["git", "commit", "-qm", "init"], cwd=tmp, check=True)
        # 活态：新增一条且保留旧的
        w(LEDGER_REL, "items:\n- id: aaa\n- id: bbb\n- id: ccc\n")
        subprocess.run(["git", "add", LEDGER_REL], cwd=tmp, check=True)
        subprocess.run(["git", "commit", "-qm", "add ccc"], cwd=tmp, check=True)
        rep = scan(tmp)
        assert rep["vanished"] == [], rep["vanished"]

        # 死态：用**旧版**整文件覆盖（丢掉 ccc 与 bbb）⇒ ccc 消失 ⇒ 必须报出
        w(LEDGER_REL, "items:\n- id: aaa\n")
        subprocess.run(["git", "add", LEDGER_REL], cwd=tmp, check=True)
        subprocess.run(["git", "commit", "-qm", "clobber"], cwd=tmp, check=True)
        rep2 = scan(tmp)
        gone = {v["id"] for v in rep2["vanished"]}
        assert "ccc" in gone, rep2["vanished"]
        assert "bbb" in gone, rep2["vanished"]
        print("selftest ok: nt_ledger_survival（活 1 绿 / 死 1 红：旧版整文件覆盖被点名）")
    finally:
        import shutil
        shutil.rmtree(tmp, ignore_errors=True)


def main(argv=None):
    ap = argparse.ArgumentParser(add_help=True)
    ap.add_argument("--root", default=".", help="仓库根（默认当前目录）")
    ap.add_argument("--limit", type=int, default=60, help="扫最近多少笔碰过台账的提交")
    ap.add_argument("--strict", action="store_true", help="有条目消失即 exit 1")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--selftest", action="store_true", help="死/活两态自证")
    args = ap.parse_args(argv)

    if args.selftest:
        _selftest()
        return 0

    root = os.path.abspath(args.root)
    if not os.path.exists(os.path.join(root, LEDGER_REL)):
        print("[ledger-survival] ERROR: 台账不存在：%s" % LEDGER_REL, file=sys.stderr)
        return 2
    try:
        rep = scan(root, args.limit)
    except RuntimeError as e:
        print("[ledger-survival] ERROR: %s" % e, file=sys.stderr)
        return 2

    if args.json:
        print(json.dumps(rep, ensure_ascii=False, indent=2))
    else:
        print("[ledger-survival] 扫 %d 笔碰过台账的提交，HEAD 有 %d 条"
              % (rep["commits_scanned"], rep["head_items"]))
        if not rep["vanished"]:
            print("[ledger-survival] PASS —— 没有条目被静默回退")
        else:
            print("[ledger-survival] 有 %d 条曾出现过的条目现在不在 HEAD（需人工判："
                  "刻意退场 vs 被旧版整文件覆盖）：" % len(rep["vanished"]))
            for v in rep["vanished"][:30]:
                intro = v["introduced_by"][0][:9] if v["introduced_by"] else "?"
                print("  %-42s 引入于 %s，消失于 %s"
                      % (v["id"], intro, v["gone_since"][:9]))
    if args.strict and rep["vanished"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
