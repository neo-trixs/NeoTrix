#!/usr/bin/env python3
"""nt_absorption_budget_gate —— 吸收文档的**深吸收-任务绑定**门 (R32-G1)。

为什么要有这道门：
深吸收（引文级 evidence + 熔炼化为已有）如果只写落点而**不绑定任务 id**，
就无法追踪「这个吸收是为了解决哪个任务」—— absorption 变成不可审计的笔记。
R32-G1 要求：2026-10-28 之后写的新吸收文档，若含「深吸收」关键词，
必须声明 `任务: R32-*/R33-*` 行（绑定到 CORE-EVOLUTION-ROUTE 的任务 id）。

判据：
① 文档含「深吸收」关键词 ⇒ 必须含 `任务: R32-` 或 `任务: R33-` 行
② 任务 id 必须在路线 §6/§9 中真实存在（防编造）
③ --selftest 两态：深吸收+无任务=红，深吸收+有任务=绿
④ 旧文档（2026-10-28 之前）进 baseline（只许变少）

用法：
    python3 plugins/scripts/ops/nt_absorption_budget_gate.py            # 巡检
    python3 plugins/scripts/ops/nt_absorption_budget_gate.py --selftest # 自证
    python3 plugins/scripts/ops/nt_absorption_budget_gate.py --strict   # 含存量也判红
"""

import argparse
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))
ABS_DIR = os.path.join(REPO, "docs", "architecture", "absorption")
BASELINE = os.path.join(REPO, "plugins", "scripts", "absorption-budget-baseline.txt")
ROUTE = os.path.join(REPO, "docs", "architecture", "misc", "roadmap",
                    "CORE-EVOLUTION-ROUTE-2026-10-28.md")

DEEP = re.compile(r"深吸收", re.MULTILINE)
TASK_LINE = re.compile(r"任务:\s*(R3[23]-[a-z0-9-]+)", re.IGNORECASE | re.MULTILINE)
VALID_TASKS = set()


def load_valid_tasks():
    global VALID_TASKS
    if VALID_TASKS:
        return VALID_TASKS
    if os.path.exists(ROUTE):
        with open(ROUTE, encoding="utf-8") as fh:
            for m in re.finditer(r"id:\s*(r3[23]-[a-z0-9-]+)", fh.read(), re.IGNORECASE):
                # 路线 id 形如 r32-c1-ontology-blast-radius；任务绑定用前两段 r32-c1
                full = m.group(1).upper()
                prefix = "-".join(full.split("-")[:2])
                VALID_TASKS.add(full)
                VALID_TASKS.add(prefix)
    return VALID_TASKS


def load_baseline(path=BASELINE):
    if not os.path.exists(path):
        return set()
    out = set()
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            ln = ln.strip()
            if not ln or ln.startswith("#"):
                continue
            out.add(ln)
    return out


def check_doc(path):
    """返回 (违规列表, 是否深吸收, 任务 id 列表)。"""
    with open(path, encoding="utf-8") as fh:
        text = fh.read()
    rel = os.path.relpath(path, REPO)
    problems = []
    is_deep = bool(DEEP.search(text))
    task_ids = [m.group(1).upper() for m in TASK_LINE.finditer(text)]
    valid = load_valid_tasks()

    if is_deep and not task_ids:
        problems.append("深吸收但无 `任务: R32-*/R33-*` 绑定行")
    for tid in task_ids:
        if tid not in valid:
            problems.append("任务 id %s 不在路线 §6/§9 中（防编造）" % tid)
    return problems, is_deep, task_ids


def selftest():
    import tempfile
    ok = True
    with tempfile.TemporaryDirectory() as td:
        good = os.path.join(td, "good.md")
        with open(good, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 深吸收\n\n- 任务: R32-C1\n- 落点：x.rs:1\n")
        no_task = os.path.join(td, "no_task.md")
        with open(no_task, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 深吸收\n\n- 落点：y.rs:1\n")
        bad_task = os.path.join(td, "bad_task.md")
        with open(bad_task, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 深吸收\n\n- 任务: R32-ZZZ\n- 落点：z.rs:1\n")
        shallow = os.path.join(td, "shallow.md")
        with open(shallow, "w", encoding="utf-8") as fh:
            fh.write("# 吸收记录\n\n## 证据\n\n- 源：x.md:1\n")

        p, is_deep, tids = check_doc(good)
        if p or not is_deep or not tids:
            print("[selftest] FAIL 深吸收+任务 应绿：%s" % p)
            ok = False
        else:
            print("[selftest] ok 深吸收+任务 通过（%s）" % tids)
        p, is_deep, tids = check_doc(no_task)
        if not p or not is_deep:
            print("[selftest] FAIL 深吸收+无任务 应红：%s" % p)
            ok = False
        else:
            print("[selftest] ok 深吸收+无任务 判红：%s" % p[0])
        p, is_deep, tids = check_doc(bad_task)
        if not p:
            print("[selftest] FAIL 深吸收+编造任务 应红")
            ok = False
        else:
            print("[selftest] ok 深吸收+编造任务 判红：%s" % p[0])
        p, is_deep, tids = check_doc(shallow)
        if is_deep:
            print("[selftest] FAIL 浅吸收 不应标深吸收")
            ok = False
        else:
            print("[selftest] ok 浅吸收 不触发绑定要求")
    print("[selftest] %s 吸收预算门夹具全部判对" % ("✅" if ok else "❌"))
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--strict", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        sys.exit(selftest())

    baseline = load_baseline()
    violations = []
    for root, _, files in os.walk(ABS_DIR):
        for fn in files:
            if not fn.endswith(".md"):
                continue
            path = os.path.join(root, fn)
            rel = os.path.relpath(path, REPO)
            problems, is_deep, tids = check_doc(path)
            if not is_deep:
                continue
            if problems and (rel not in baseline or args.strict):
                violations.append((rel, problems))

    if violations:
        print("[absorption-budget] %d 个深吸收文档违规：" % len(violations))
        for rel, probs in violations:
            print("  ⛔ %s :: %s" % (rel, "; ".join(probs)))
        sys.exit(1)
    print("[absorption-budget] ✅ 所有深吸收文档均已绑定任务 id")
    sys.exit(0)


if __name__ == "__main__":
    main()
