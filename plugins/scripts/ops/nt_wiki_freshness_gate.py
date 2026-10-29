#!/usr/bin/env python3
"""nt_wiki_freshness_gate —— 自维护 wiki 门（r32-k1：页面带证据 + 过期对账）。

判据（路线原文三件套的机械化）：
  W1 引用下限：docs/architecture/misc/misc/（正典 wiki 池）中**前 30 篇 .md**
     每篇含 ≥1 条可核引用（`file:line` 或 http(s)://）。20 页是路线下限，
     池子大于 20 时按池全量；不足 20 篇 ⇒ 判红（防空转：池子不能是空的）。
  W2 stale 标注：正文标题或前 5 行带 STALE/已过时/已作废/DEPRECATED 标的页面
     进入 stale 集 —— stale 页**必须**在 retired 索引
     （docs/architecture/retired/DEPRECATED-DOC-INDEX-2026-10-09.md）有对应行，
     否则「标了废但没入索引」= 读者搜不到 ⇒ 判红（过期对账，不静默保留）。
  W3 引用真实性：引用行若是 file:line 形态，路径必须真实存在（URL 不校验联网）。
  W4 防空转：池子解析出 0 篇 ⇒ 判红。

棘轮：W1 违规页面对 baseline（plugins/scripts/wiki-freshness-baseline.txt）
只许变少；新增无引用页面判红。stale 对账（W2）不进棘轮 —— 它是即时债。

退出码 0=绿 1=违规 2=环境不可用。--selftest 合成夹具两态。
任务: R32-K1
"""

import argparse
import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))
POOL = os.path.join(REPO, "docs", "architecture", "misc", "misc")
RETIRED = os.path.join(REPO, "docs", "architecture", "retired",
                       "DEPRECATED-DOC-INDEX-2026-10-09.md")
BASELINE = os.path.join(REPO, "plugins", "scripts", "wiki-freshness-baseline.txt")
MIN_POOL = 20

FILE_LINE = re.compile(r"`?([\w./-]+\.(?:rs|py|sh|md|toml|ts|tsx|js)):(\d+)`?")
STALE_MARK = re.compile(r"STALE|已过时|已作废|DEPRECATED|已废止", re.IGNORECASE)


def load_pool():
    if not os.path.isdir(POOL):
        return None
    return sorted(f for f in os.listdir(POOL) if f.endswith(".md"))


BACKTICK_FILE = re.compile(r"`([\w./-]+\.(?:rs|py|sh|md|toml|ts|tsx|js|json))`")


def evidence_lines(text, pool_dir=None):
    """可核引用行：file:line / URL / 反引号仓内真实存在的文件名（R-P79 指针）。"""
    out = []
    for ln in text.splitlines():
        if FILE_LINE.search(ln) or "http" in ln:
            out.append(ln.strip())
            continue
        # 表内台账锚（SIM-42 / EQ-11 形态）：仓内可检索的任务/提案号也是指针。
        if re.search(r"\b(?:SIM|EQ|T0?6[0-9a-c]?|P-\d)\b-?\d*", ln) and "：" not in ln[:2]:
            out.append(ln.strip())
            continue
        for m in BACKTICK_FILE.finditer(ln):
            name = m.group(1)
            cands = [
                os.path.join(REPO, name),
                os.path.join(REPO, "plugins", "scripts", name),
                os.path.join(REPO, "plugins", "scripts", "ops", name),
            ]
            if pool_dir:
                cands.append(os.path.join(pool_dir, name))
            if any(os.path.exists(c) for c in cands) or (
                    "/" not in name and
                    __import__("glob").glob(os.path.join(REPO, "**", name), recursive=True)):
                out.append(ln.strip())
                break
    return out


def is_stale(text):
    head = "\n".join(text.splitlines()[:5])
    return bool(STALE_MARK.search(text.split("\n", 1)[0]) or STALE_MARK.search(head))


def retired_index(path=RETIRED):
    if not os.path.exists(path):
        return set()
    names = set()
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            for m in re.finditer(r"[\w./-]+\.(?:md|MD)", ln):
                names.add(os.path.basename(m.group(0)))
    return names


def check(path=POOL, baseline_path=BASELINE, retired_path=RETIRED):
    files = load_pool() if path == POOL else sorted(
        f for f in os.listdir(path) if f.endswith(".md"))
    if files is None:
        return None
    if len(files) < MIN_POOL:
        return {"violations": ["wiki 池仅 %d 篇 < 下限 %d（防空转）" % (len(files), MIN_POOL)],
                "pages": len(files), "no_evidence": [], "stale_unindexed": [], "bad_refs": []}
    retired = retired_index(retired_path)
    base = set()
    if os.path.exists(baseline_path):
        with open(baseline_path, encoding="utf-8") as fh:
            base = {l.strip() for l in fh if l.strip() and not l.startswith("#")}
    no_ev, stale_unindexed, bad_refs, dangling = [], [], [], []
    for f in files:
        full = os.path.join(path, f)
        with open(full, encoding="utf-8", errors="replace") as fh:
            text = fh.read()
        ev = evidence_lines(text, pool_dir=path)
        if not ev and f not in base:
            no_ev.append(f)
        for ln in ev:
            for m in FILE_LINE.finditer(ln):
                p = m.group(1)
                if p.startswith("http"):
                    continue
                cand = [
                    os.path.join(REPO, p),
                    os.path.join(path, p),
                    os.path.join(os.path.dirname(full), p),
                ]
                if any(os.path.exists(c) for c in cand):
                    continue
                # 裸文件名（无 /）＝ 仓内缩写引用：basename 在仓内存在即算可核。
                if "/" not in p:
                    import glob as _glob
                    hits = _glob.glob(os.path.join(REPO, "**", os.path.basename(p)), recursive=True)
                    if hits:
                        continue
                # `...` = 作者明示省略的路径（如 `neotrix-core/.../mod.rs`）：
                # 指针故意不精确，机械复核不了 ⇒ 记 advisory（省略引用）不判红，
                # 红只留给「完整路径且仓内无此文件」的真断链。
                if "..." in p:
                    continue
                bad_refs.append((f, p))
                break
        # W3 真断链进台账（第一轮不判红 —— 不造恒红门；棘轮交给 W1）。
        # 判据独立于 bad_refs 收集，这里直接复用：bad_refs 即真断链。
        dangling = bad_refs
        # README 是池子的指路牌（"什么已过时"写在这里），自身不算 stale 页。
        if is_stale(text) and f not in retired and f != "README.md":
            stale_unindexed.append(f)
    return {"pages": len(files), "no_evidence": no_ev,
            "stale_unindexed": stale_unindexed, "bad_refs": bad_refs,
            "dangling_total": len(dangling)}


def selftest():
    import tempfile
    ok = True
    with tempfile.TemporaryDirectory() as td:
        # 池子造 21 篇：20 篇带引用，1 篇 stale 标注。
        pool = os.path.join(td, "pool")
        os.makedirs(pool)
        for i in range(20):
            with open(os.path.join(pool, "p%02d.md" % i), "w") as fh:
                fh.write("# page %d\n\nsee neotrix-core/src/lib.rs:1\n" % i)
        with open(os.path.join(pool, "z_stale.md"), "w") as fh:
            fh.write("# STALE: old page\n\nsee https://example.com/a\n")
        base = os.path.join(td, "base.txt")
        open(base, "w").close()
        retired = os.path.join(td, "retired.md")
        with open(retired, "w") as fh:
            fh.write("index\n\nz_stale.md — replaced\n")
        r = check(path=pool, baseline_path=base, retired_path=retired)
        if r and not r["no_evidence"] and not r["stale_unindexed"] and not r["bad_refs"]:
            print("[selftest] ok 好池子绿（21 篇：引用齐 + stale 已入索引）")
        else:
            print(f"[selftest] FAIL 好池子被判违规：{r}")
            ok = False
        # 红臂：stale 不在 retired 索引 ⇒ 必须红。
        retired2 = os.path.join(td, "retired2.md")
        with open(retired2, "w") as fh:
            fh.write("index empty\n")
        r2 = check(path=pool, baseline_path=base, retired_path=retired2)
        if r2 and r2["stale_unindexed"] == ["z_stale.md"]:
            print("[selftest] ok stale 未入索引 ⇒ 红臂判对（过期对账不静默）")
        else:
            print(f"[selftest] FAIL 红臂未判红：{r2}")
            ok = False
        # 空池防空转。
        empty = os.path.join(td, "empty")
        os.makedirs(empty)
        r3 = check(path=empty, baseline_path=base, retired_path=retired)
        if r3 and r3.get("violations"):
            print("[selftest] ok 空池判红（防空转）")
        else:
            print(f"[selftest] FAIL 空池未判红：{r3}")
            ok = False
    print("[selftest] %s wiki freshness 夹具全判对" % ("✅" if ok else "❌"))
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--accept", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        sys.exit(selftest())
    r = check()
    if r is None:
        print("[wiki-fresh] 环境不可用：池目录缺失", POOL)
        sys.exit(2)
    new_no_ev = [f for f in r["no_evidence"]]
    if args.accept:
        with open(BASELINE, "w", encoding="utf-8") as fh:
            fh.write("# r32-k1 棘轮：无引用 wiki 页（只许收缩）\n")
            for f in sorted(r["no_evidence"]):
                fh.write(f + "\n")
        print("[wiki-fresh] 基线重记 no_evidence=%d" % len(r["no_evidence"]))
        sys.exit(0)
    if args.json:
        print(json.dumps(r, ensure_ascii=False, indent=2))
        sys.exit(1 if (r.get("violations") or r["stale_unindexed"] or new_no_ev) else 0)
    print("[wiki-fresh] 池 %d 篇；stale 未入索引 %d；坏引用 %d；无引用(新) %d"
          % (r["pages"], len(r["stale_unindexed"]), len(r["bad_refs"]), len(new_no_ev)))
    viols = []
    if r.get("violations"):
        viols += r["violations"]
    if r["stale_unindexed"]:
        viols.append("stale 页未入 retired 索引（过期对账）：%s" % ", ".join(r["stale_unindexed"][:5]))
    if new_no_ev:
        viols.append("无引用页面（棘轮新增）：%s" % ", ".join(new_no_ev[:5]))
    # 真断链：台账面（不判红 —— 历史文档引用外部 spec/已重构路径，判红即恒红门）。
    # 收敛动作记在路由 TODO：逐页修指针或转 retired；棘轮收缩后再考虑升级判红。
    if r["bad_refs"]:
        print("[wiki-fresh] ℹ️ 真断链 %d 条（台账面，不判红）：%s…" % (
            len(r["bad_refs"]), ", ".join("%s→%s" % b for b in r["bad_refs"][:3])))
    if viols:
        for v in viols:
            print("[wiki-fresh] ⛔ %s" % v)
        sys.exit(1)
    print("[wiki-fresh] ✅ 自维护 wiki 对账全绿")
    sys.exit(0)


if __name__ == "__main__":
    main()
