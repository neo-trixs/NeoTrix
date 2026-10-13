#!/usr/bin/env python3
"""插件装载点门 —— `PluginRecord.loader` 可定位性（2026-10-13，P1）

## 为什么必须有这道门

依据 `docs/architecture/PLUGIN-ARCH-2026-10-13.md` §三/§五：
统一模型 `PluginRecord = {id, kind, source_of_truth, loader, gate}`。
四要素里 **`loader`（装载点）此前无任何门覆盖** —— 这正是本仓最怕的
「建成未用却看着健康」（`check-doc-claims` / `check-fake-signal` 同族问题）。

已有的门**不覆盖**此判据（实测 2026-10-13，故本门不是重复造轮子）：
- `check-skill-gate.sh` / `check-capability-manifests.sh` ⇒ 查 SKILL.md 的
  frontmatter / index↔文件一致性，**不查** loader。
- `check-gate-satisfiable.sh` ⇒ 查「门是否可失败」，消费
  `gate-registry.tsv`，**不查**插件装载点。
- `check-tool-entrypoints.py` ⇒ 查 Rust 执行入口的装载点（反向调用链），
  **不覆盖** skills/ 脚本侧的声明式 loader。

## 本门判据（三条，全部零假阳性）

1. **载体存在**：`config/plugin-manifest.toml` 与 `scripts/plugin-registry.tsv`
   必须在位（缺任一 ⇒ 红，防清单被删）。
2. **loader 非空**：`plugin-registry.tsv` 每条数据行第 4 列（非注释、非空行）
   必须非空 —— 「loader 必填」是模型的定义。
3. **source_of_truth 可解析**（防漂移）：每条第 3 列指向的路径必须存在；
   含 `*` 的按 glob 展开，**展开后须至少命中 1 个文件**（空 glob ⇒ 红）。
4. **skill 侧 loader 锚点存在**：`skills/index.json` 的 `_plugin_record.loader`
   声明的 Rust 装载函数，须在 `neotrix-core/src/skill_loader.rs` 中真实存在。

## ⛔ 本门刻意不做的事（如实声明边界）

- **不查「loader 是否真的被调用」**——那是 `check-tool-entrypoints.py` 的
  反向调用链职责，且需判定 `#[cfg(test)]`（文本正则必有假阳性，AGENTS.md R-SCAN-1）。
  本门只保证**声明的锚点在代码里找得到**，不保证「被消费」。
- **不逐个校验 159 个 ops 工具**——登记表用 glob 概括（指针守恒），逐工具
  审计用 `nt_find.py`/`nt_locate.py` 现查。
- **不判脚本内容质量**——那是各门自己的事。

## 用法

    python3 scripts/ops/check_plugin_manifest.py            # advisory, exit 0
    python3 scripts/ops/check_plugin_manifest.py --strict   # 任一失败 exit 1
    python3 scripts/ops/check_plugin_manifest.py --list     # 打印登记表
    python3 scripts/ops/check_plugin_manifest.py --selftest # 合成夹具自证能失败

## 新门必须先证明自己会失败（AGENTS.md 2026-10-12 立规）

`--selftest` 用**合成夹具**注入三类违规，必须**逐类判红**；任一漏判 ⇒ rc≠0。
合成夹具写在 `tempfile.mkdtemp()`，⛔ 不污染工作树、不碰真源。
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

MANIFEST = "config/plugin-manifest.toml"
REGISTRY = "scripts/plugin-registry.tsv"
SKILL_INDEX = "skills/index.json"
SKILL_LOADER_RS = "neotrix-core/src/skill_loader.rs"


def _is_data_row(line: str) -> bool:
    s = line.strip()
    return bool(s) and not s.startswith("#") and "\t" in s


def parse_registry(path: str) -> list[dict[str, str]]:
    """解析 plugin-registry.tsv → [{id, kind, source_of_truth, loader, gate}]"""
    rows: list[dict[str, str]] = []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            if not _is_data_row(line):
                continue
            cols = line.rstrip("\n").split("\t")
            cols += [""] * (5 - len(cols))
            rows.append(
                {
                    "id": cols[0].strip(),
                    "kind": cols[1].strip(),
                    "source_of_truth": cols[2].strip(),
                    "loader": cols[3].strip(),
                    "gate": cols[4].strip(),
                }
            )
    return rows


def resolve_source(root: str, spec: str) -> tuple[bool, int, str]:
    """source_of_truth 是否可解析。返回 (ok, 命中数, 说明)。"""
    if not spec:
        return False, 0, "source_of_truth 为空"
    if "*" in spec:
        import glob as _glob

        hits = _glob.glob(os.path.join(root, spec))
        n = len([h for h in hits if os.path.exists(h)])
        return (n > 0, n, f"glob {spec} 命中 {n}")
    full = os.path.join(root, spec)
    return (os.path.exists(full), 1 if os.path.exists(full) else 0, f"path {spec}")


def check(root: str) -> tuple[list[str], list[str], int]:
    """跑全部判据。返回 (errors, notes, checked_count)。"""
    errors: list[str] = []
    notes: list[str] = []

    # C1 载体存在
    man = os.path.join(root, MANIFEST)
    reg = os.path.join(root, REGISTRY)
    if not os.path.exists(man):
        errors.append(f"C1: 聚合清单缺失 {MANIFEST}")
    if not os.path.exists(reg):
        errors.append(f"C1: 脚本登记表缺失 {REGISTRY}")
        return errors, notes, 0
    if not os.path.exists(man):
        return errors, notes, 0

    # C2/C3 逐行
    rows = parse_registry(reg)
    if not rows:
        errors.append("C2: plugin-registry.tsv 无数据行（登记表不能为空，否则模型退化）")
        return errors, notes, 0

    for r in rows:
        rid = r["id"] or "<空 id>"
        if not r["loader"]:
            errors.append(f"C2: loader 为空 → {rid}")
        ok, n, why = resolve_source(root, r["source_of_truth"])
        if not ok:
            errors.append(f"C3: source_of_truth 不可解析 → {rid}（{why}）")
        else:
            notes.append(f"  ok {rid}: {why}")

    # C4 skill 侧 loader 锚点
    idx = os.path.join(root, SKILL_INDEX)
    if os.path.exists(idx):
        try:
            with open(idx, encoding="utf-8") as fh:
                data = json.load(fh)
            rec = data.get("_plugin_record") or {}
            loader_anchor = (rec.get("loader") or "").split("::")[-1].strip()
            if not loader_anchor:
                errors.append("C4: skills/index.json 的 _plugin_record.loader 为空")
            else:
                rs = os.path.join(root, SKILL_LOADER_RS)
                if not os.path.exists(rs):
                    errors.append(f"C4: 装载源缺失 {SKILL_LOADER_RS}")
                else:
                    with open(rs, encoding="utf-8", errors="replace") as fh:
                        body = fh.read()
                    if f"fn {loader_anchor}" not in body:
                        errors.append(
                            f"C4: loader 锚点未在 {SKILL_LOADER_RS} 找到 → {loader_anchor}"
                        )
                    else:
                        notes.append(f"  ok skill loader 锚点存在: {loader_anchor}")
        except json.JSONDecodeError as e:
            errors.append(f"C4: skills/index.json 解析失败 → {e}")
    else:
        notes.append(f"  skip C4: {SKILL_INDEX} 不存在")

    return errors, notes, len(rows)


def selftest() -> int:
    """合成夹具自证能失败（AGENTS.md：新门必须先证明自己会失败）。"""
    print("=== plugin-manifest gate SELFTEST ===")
    cases: list[tuple[str, str]] = [
        ("夹具A: loader 为空 ⇒ C2 必须报", "loader-empty"),
        ("夹具B: source_of_truth 指向不存在路径 ⇒ C3 必须报", "src-missing"),
        ("夹具C: loader 锚点不存在于 .rs ⇒ C4 必须报", "anchor-missing"),
    ]

    registry_tpl = (
        "tool:demo\ttool\t{src}\t{loader}\t—\n"
    )
    index_ok = json.dumps(
        {
            "version": "1.0.0",
            "skill_index": {},
            "_plugin_record": {
                "loader": "neotrix-core::skill_loader::load_skill",
            },
        },
        ensure_ascii=False,
    )
    index_bad = json.dumps(
        {
            "version": "1.0.0",
            "skill_index": {},
            "_plugin_record": {"loader": "neotrix-core::skill_loader::ghost_fn"},
        },
        ensure_ascii=False,
    )
    rs_ok = "pub fn load_skill(x: &str) {}\n"
    rs_bad = "pub fn something_else() {}\n"

    fixtures = {
        "loader-empty": (registry_tpl.format(src="{ROOT}/scripts/ops/nt_*.py", loader=""),
                         index_ok, rs_ok, "C2"),
        "src-missing": (registry_tpl.format(src="{ROOT}/scripts/ops/__nope__/ghost.py",
                                            loader="python3 {ROOT}/scripts/ops/x.py"),
                        index_ok, rs_ok, "C3"),
        "anchor-missing": (registry_tpl.format(src="{ROOT}/scripts/ops/nt_*.py",
                                                loader="python3 {ROOT}/scripts/ops/x.py"),
                           index_bad, rs_bad, "C4"),
    }

    ok_all = True
    for name, kind in cases:
        reg_src, idx_src, rs_src, expect_tag = fixtures[kind]
        with tempfile.TemporaryDirectory() as tmp:
            root = tmp
            for d in ("config", "scripts/ops", "neotrix-core/src", "skills"):
                os.makedirs(os.path.join(root, d), exist_ok=True)
            with open(os.path.join(root, MANIFEST), "w") as fh:
                fh.write("schema_version = 1\n")
            reg_path = os.path.join(root, REGISTRY)
            with open(reg_path, "w") as fh:
                fh.write(reg_src.replace("{ROOT}", root))
            # 让 glob 类 source 可命中（写一个真实文件）
            with open(os.path.join(root, "scripts/ops/nt_demo.py"), "w") as fh:
                fh.write("# demo\n")
            with open(os.path.join(root, SKILL_INDEX), "w") as fh:
                fh.write(idx_src)
            with open(os.path.join(root, SKILL_LOADER_RS), "w") as fh:
                fh.write(rs_src)

            errs, _, _ = check(root)
            hit = [e for e in errs if e.startswith(expect_tag)]
            if hit:
                print(f"  ✅ {name} → 判红（{hit[0]}）")
            else:
                print(f"  ❌ {name} → 未判红 ⇒ 门结构上不可能失败（errors={errs}）")
                ok_all = False

    print("=== SELFTEST 结论 ===")
    if ok_all:
        print("PASS：三类违规均被判红 ⇒ 门可失败，可上线")
        return 0
    print("FAIL：存在判不红的违规 ⇒ ⛔ 不得上线")
    return 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--strict", action="store_true")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()

    if a.selftest:
        return selftest()

    if a.list:
        rows = parse_registry(os.path.join(ROOT, REGISTRY))
        print(f"{'id':34} {'kind':14} {'loader 非空':10} source_of_truth")
        for r in rows:
            print(f"{r['id']:34} {r['kind']:14} {'✓' if r['loader'] else '✗':10} {r['source_of_truth']}")
        print(f"\n共 {len(rows)} 条")
        return 0

    errors, notes, n = check(ROOT)
    for nt in notes:
        print(nt)
    if errors:
        print(f"\ncheck-plugin-manifest: {len(errors)} finding(s) (checked {n} records)")
        for e in errors:
            print(f"  {e}")
        if a.strict:
            return 1
        print("advisory: 加 --strict 阻断")
        return 0
    print(f"\ncheck-plugin-manifest: PASS 0 finding (checked {n} records)")
    return 0


if __name__ == "__main__":
    sys.exit(main())