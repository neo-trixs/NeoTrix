#!/usr/bin/env python3
"""nt_codemap_check — codemap.json 的可信校验器（nt_mapgen 的 verifier 门）。

只读仓库源码；唯一写操作是缺图时重建 gitignored 的 `.project-map/` scratch
（非仓库内容，中断/重复跑无害，幂等）。

判据（缺一即红，防空转：每条必须真命中至少一次）：
  ① mapgen 可运行（synthetic fixture 上 rc=0 且条目正确）
  ② schema 完备（meta/files/roots/trees + 每 file 有 path/lang/loc/area/tree/tags）
  ③ 覆盖完备（git 跟踪 + 磁盘存在 的 neotrix-core/src|crates 下 .rs 全在图里；
     工作树已删文件允许不在图里）
  ④ 分类无回归（plugins/* 不得落进 area=other —— 2026-10-14 迁移修法的回归钉）

用法：
  python3 plugins/scripts/ops/nt_codemap_check.py [--root .] [--map .project-map/codemap.json]
  python3 plugins/scripts/ops/nt_codemap_check.py --selftest   # 合成夹具，必绿；并跑一个必红用例
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile

REQ_TOP = ("meta", "files", "roots", "trees")
REQ_FILE = ("path", "lang", "loc", "area", "tree", "tags")
COVER_PREFIXES = ("neotrix-core/src", "crates/")


def _run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=600, **kw)


def gen_map(mapgen, root, out) -> int:
    p = _run([sys.executable, mapgen, "--root", root, "--out", out])
    return p.returncode


def load_map(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def check_schema(doc) -> list[str]:
    fails = []
    for k in REQ_TOP:
        if k not in doc:
            fails.append(f"schema: 缺顶层键 {k}")
    if not isinstance(doc.get("files"), list) or not doc["files"]:
        fails.append("schema: files 非空列表断言失败（空图 ⇒ 门形同虚设）")
        return fails
    bad = [f.get("path", "?") for f in doc["files"]
           if not all(k in f for k in REQ_FILE)]
    if bad:
        fails.append(f"schema: {len(bad)} 条缺字段（首例 {bad[0]}）")
    return fails


def tracked_rs(root) -> list[str]:
    p = _run(["git", "-C", root, "ls-files"])
    if p.returncode != 0:
        return []
    out = []
    for ln in p.stdout.splitlines():
        if ln.endswith(".rs") and (ln.startswith(COVER_PREFIXES)):
            full = os.path.join(root, ln)
            if os.path.isfile(full):  # 工作树已删 ⇒ 允许不在图里
                out.append(ln)
    return out


def check_coverage(doc, root) -> list[str]:
    inmap = {f["path"] for f in doc["files"]}
    tracked = tracked_rs(root)
    if not tracked:
        return ["coverage: 取不到 git 跟踪列表（非 git 环境 ⇒ 无法判定）"]
    missing = [t for t in tracked if t not in inmap]
    if missing:
        return [f"coverage: {len(missing)} 个跟踪文件不在图里（首例 {missing[0]}）"]
    return []


def check_plugins_area(doc) -> list[str]:
    bad = [f["path"] for f in doc["files"]
           if f["path"].startswith("plugins/") and f["area"] == "other"]
    if bad:
        return [f"classifier: {len(bad)} 个 plugins/* 落进 area=other（首例 {bad[0]}）"]
    plug = sum(1 for f in doc["files"] if f["path"].startswith("plugins/"))
    if plug == 0:
        return ["classifier: plugins/* 在图里 0 条（扫描面缺失 ⇒ 断言失效）"]
    return []


def check_all(root, mappath, mapgen) -> tuple[int, list[str]]:
    fails: list[str] = []
    if not os.path.isfile(mappath):
        rc = gen_map(mapgen, root, mappath)
        if rc != 0:
            return 2, [f"mapgen: 生成失败 rc={rc}（门自身无法判定）"]
    try:
        doc = load_map(mappath)
    except (OSError, ValueError) as e:
        return 2, [f"map: 解析失败 {e}"]
    fails += check_schema(doc)
    if not fails:
        fails += check_coverage(doc, root)
        fails += check_plugins_area(doc)
    return (1 if fails else 0), fails


def selftest() -> int:
    here = os.path.dirname(os.path.abspath(__file__))
    mapgen = os.path.join(here, "nt_mapgen.py")
    tmp = tempfile.mkdtemp(prefix="codemap-st-")
    # 绿用例：三层各一文件 + 删除幂等（删后重建即掉出图）
    os.makedirs(os.path.join(tmp, "neotrix-core", "src", "l1_action"))
    os.makedirs(os.path.join(tmp, "plugins", "scripts"))
    a = os.path.join(tmp, "neotrix-core", "src", "l1_action", "nt_demo.rs")
    b = os.path.join(tmp, "plugins", "scripts", "demo.sh")
    with open(a, "w") as fh:
        fh.write("//! demo\npub fn demo() {}\n")
    with open(b, "w") as fh:
        fh.write("#!/bin/bash\necho hi\n")
    mapp = os.path.join(tmp, "codemap.json")
    if gen_map(mapgen, tmp, mapp) != 0:
        print("SELFTEST FAIL: fixture 上 mapgen rc!=0")
        return 1
    doc = load_map(mapp)
    by = {f["path"]: f for f in doc["files"]}
    if "neotrix-core/src/l1_action/nt_demo.rs" not in by:
        print("SELFTEST FAIL: 核心文件不在图里")
        return 1
    if by["neotrix-core/src/l1_action/nt_demo.rs"]["tags"].count("l1_action") != 1:
        print("SELFTEST FAIL: 层 tag 缺失")
        return 1
    if by.get("plugins/scripts/demo.sh", {}).get("area") != "scripts":
        print("SELFTEST FAIL: plugins area 分类回归")
        return 1
    names = [i["name"] for i in by["neotrix-core/src/l1_action/nt_demo.rs"]["items"]]
    if "demo" not in names:
        print("SELFTEST FAIL: 符号行缺失")
        return 1
    # 红用例：fixture 建成 git 仓并跟踪，再从 JSON 里摘掉一个文件 ⇒
    # 真实的 coverage 路径必须报缺（门结构上能红；旁路不算证明）。
    gr = _run(["git", "init", "-q", tmp])
    ga = _run(["git", "-C", tmp, "add", "-A"])
    if gr.returncode != 0 or ga.returncode != 0:
        print("SELFTEST FAIL: fixture 建 git 仓失败（无 git 环境 ⇒ 红证明做不了）")
        return 1
    doc2 = dict(doc)
    doc2["files"] = [f for f in doc["files"]
                     if f["path"] != "neotrix-core/src/l1_action/nt_demo.rs"]
    mapp2 = os.path.join(tmp, "codemap-tampered.json")
    with open(mapp2, "w") as fh:
        json.dump(doc2, fh)
    rc2, fails2 = check_all(tmp, mapp2, mapgen)
    if rc2 != 1 or not any("coverage" in f for f in fails2):
        print(f"SELFTEST FAIL: 篡改后本应 coverage 报红，实测 rc={rc2} {fails2}")
        return 1
    print("SELFTEST PASS: 绿（4 断言）+ 红（摘条目⇒coverage 报缺 rc=1）")
    return 0


def main() -> int:
    args = sys.argv[1:]
    if "--selftest" in args:
        return selftest()
    root = args[args.index("--root") + 1] if "--root" in args else "."
    mapp = args[args.index("--map") + 1] if "--map" in args else ".project-map/codemap.json"
    root = os.path.abspath(root)
    here = os.path.dirname(os.path.abspath(__file__))
    mapgen = os.path.join(here, "nt_mapgen.py")
    rc, fails = check_all(root, mapp, mapgen)
    if rc == 0:
        doc = load_map(mapp)
        print(f"PASS: codemap 可信（{len(doc['files'])} files，schema+覆盖+plugins分类全过）")
    elif rc == 1:
        print("FAIL:")
        for f in fails:
            print(f"  - {f}")
    else:
        print("ERROR(门自身无法判定):")
        for f in fails:
            print(f"  - {f}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
