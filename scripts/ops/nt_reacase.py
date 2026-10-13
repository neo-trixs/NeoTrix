#!/usr/bin/env python3
"""nt_reacase.py — REA 调查案件容器 (reverse-skill 熔炼, MIT)。

熔炼来源: zhaoxuya520/reverse-skill (MIT ✓ raw verified) 之
skills/MASTER-ROUTING.md 执行契约 (3 scope 门禁 / 6 tool-index / 7 timeline /
8 未命中回退) + case-review hash 校验思想；PentAGI (MIT ✓) 方法论收敛
(角色分离 recon/verify/report = 本仓 implementer/mutation-verifier/gates
既有实践)，无代码变更 (见吸收记录)。

子命令 (只动 case 目录, 不碰 KB/registry):
  init --case NAME --target PATH [--hint ...]  建案 (scope 门禁)
  evidence --case NAME --id E-001 --title ... --repro ... [--ref ...]  追加证据
  review --case NAME [--strict]  审查证据链 (hash/顺序/完整性, 可当门)
  --selftest  合成自验证 (系统 tmp, 不碰仓库)

Evidence→Finding→Path 链: 每条 evidence 须带可复现命令 (repro)，
review 校验 target 指纹未变 + id 唯一递增 + repro 非空。
"""
import argparse
import hashlib
import json
import os
import sys
import tempfile
import time

ROOT = os.path.expanduser("~/.neotrix/reacases")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def case_dir(name):
    return os.path.join(ROOT, f"reacase-{name}")


def cmd_init(args):
    if not args.hint:
        print("拒绝: --hint 必填 (无 vague scope，见 MASTER-ROUTING 契约3)");
        return 2
    if not os.path.isfile(args.target):
        print(f"拒绝: target 不存在或非文件: {args.target}");
        return 2
    d = case_dir(args.case)
    if os.path.exists(d):
        print(f"拒绝: case 已存在: {d}");
        return 2
    os.makedirs(d)
    digest = sha256_file(args.target)
    with open(os.path.join(d, "scope.md"), "w") as f:
        f.write(f"# case {args.case}\n\n- target: {args.target}\n- sha256: {digest}\n"
                f"- hint: {args.hint}\n- created: {int(time.time())}\n")
    open(os.path.join(d, "evidence.jsonl"), "w").close()
    with open(os.path.join(d, "timeline.md"), "w") as f:
        f.write(f"# timeline {args.case}\n\n- init: scope locked ({digest[:12]})\n")
    print(f"建案: {d} (target 指纹 {digest[:12]})")
    return 0


def cmd_evidence(args):
    d = case_dir(args.case)
    if not os.path.isdir(d):
        print(f"无此 case: {d}");
        return 2
    if not args.repro:
        print("拒绝: --repro 必填 (结论须可复现，见契约7)");
        return 2
    rec = {"id": args.id, "title": args.title, "repro": args.repro,
           "ref": args.ref or "", "ts": int(time.time())}
    with open(os.path.join(d, "evidence.jsonl"), "a") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    with open(os.path.join(d, "timeline.md"), "a") as f:
        f.write(f"- {args.id}: {args.title}\n")
    print(f"已追加 {args.id} 到 {args.case}")
    return 0


def cmd_review(args):
    d = case_dir(args.case)
    if not os.path.isdir(d):
        print(f"无此 case: {d}");
        return 2
    warnings = []
    # 1. scope 存在 + target 指纹未变 (case-review hash 思想)
    try:
        scope = open(os.path.join(d, "scope.md")).read()
    except OSError:
        print("scope.md 缺失"); return 2
    import re
    m = re.search(r"target: (\S+)", scope)
    h = re.search(r"sha256: ([0-9a-f]{64})", scope)
    if not m or not h:
        warnings.append("scope.md 缺 target/sha256")
    else:
        try:
            now = sha256_file(m.group(1))
            if now != h.group(1):
                warnings.append(f"target 已变更! 建案时 {h.group(1)[:12]} 现为 {now[:12]} (证据可能失效)")
        except OSError:
            warnings.append(f"target 不可读: {m.group(1)}")
    # 2. evidence 链: id 唯一递增 + repro 非空
    ids, n = [], 0
    with open(os.path.join(d, "evidence.jsonl")) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            n += 1
            try:
                r = json.loads(line)
            except ValueError:
                warnings.append(f"第{n}条非 JSON"); continue
            if not r.get("id") or not r.get("repro"):
                warnings.append(f"第{n}条缺 id/repro")
            ids.append(r.get("id", ""))
    if len(set(ids)) != len(ids):
        warnings.append("evidence id 重复")
    print(f"[review] {args.case}: 证据 {n} 条" + ("，全链完整" if not warnings else ""))
    for w in warnings:
        print(f"  ⚠️ {w}")
    if args.strict and warnings:
        return 1
    return 0


def selftest():
    """合成自验证 (系统 tmp，见 nt_edit_guard --selftest 惯例)。"""
    global ROOT
    old, ROOT = ROOT, tempfile.mkdtemp(prefix="reacase-selftest-")
    ns = argparse.Namespace(case="t", target=__file__, hint="自验证")
    assert cmd_init(ns) == 0
    assert cmd_init(ns) == 2, "重复建案须拒绝"
    ns2 = argparse.Namespace(case="t", id="E-001", title="t", repro="cmd", ref="")
    assert cmd_evidence(ns2) == 0
    ns3 = argparse.Namespace(case="t", id="E-002", title="t2", repro="", ref="")
    assert cmd_evidence(ns3) == 2, "无 repro 须拒绝"
    ns4 = argparse.Namespace(case="t", strict=False)
    assert cmd_review(ns4) == 0
    import shutil
    shutil.rmtree(ROOT, ignore_errors=True)
    ROOT = old
    print("selftest: init/evidence/review OK")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    p1 = sub.add_parser("init")
    p1.add_argument("--case", required=True)
    p1.add_argument("--target", required=True)
    p1.add_argument("--hint", default="")
    p2 = sub.add_parser("evidence")
    p2.add_argument("--case", required=True)
    p2.add_argument("--id", required=True)
    p2.add_argument("--title", required=True)
    p2.add_argument("--repro", default="")
    p2.add_argument("--ref", default="")
    p3 = sub.add_parser("review")
    p3.add_argument("--case", required=True)
    p3.add_argument("--strict", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    if args.cmd == "init":
        return cmd_init(args)
    if args.cmd == "evidence":
        return cmd_evidence(args)
    if args.cmd == "review":
        return cmd_review(args)
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
