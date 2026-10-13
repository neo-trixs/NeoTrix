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

## 本门判据（C1–C6，全部零假阳性）

1. **C1 载体存在**：`config/plugin-manifest.toml` 与 `scripts/plugin-registry.tsv`
   必须在位（缺任一 ⇒ 红，防清单被删）。
2. **C2 loader 非空**：`plugin-registry.tsv` 每条数据行第 4 列（非注释、非空行）
   必须非空 —— 「loader 必填」是模型的定义。
3. **C3 source_of_truth 可解析**（防漂移）：每条第 3 列指向的路径必须存在；
   含 `*` 的按 glob 展开，**展开后须至少命中 1 个文件**（空 glob ⇒ 红）。
4. **C4 skill 侧 loader 锚点存在**：`skills/index.json` 的 `_plugin_record.loader`
   声明的 Rust 装载函数，须在 `neotrix-core/src/skill_loader.rs` 中真实存在。
5. **C5 manifest count 快照漂移**：`plugin-manifest.toml` 的 `count_*` 须与实测一致。
6. **C6 skills/ 字面量锁定**（PLUGIN-MIGRATION A段）：`.rs` 代码行出现
   `PathBuf::from("skills")` / `format!("skills/` ⇒ 红。收敛点
   `WORKSPACE_SKILLS_DIR` 是唯一合法出处（定义行本身不含这两种模式，无需白名单）。

## ⛔ 本门刻意不做的事（如实声明边界）

- **不查「loader 是否真的被调用」**——那是 `check-tool-entrypoints.py` 的
  反向调用链职责，且需判定 `#[cfg(test)]`（文本正则必有假阳性，AGENTS.md R-SCAN-1）。
  本门只保证**声明的锚点在代码里找得到**，不保证「被消费」。
- **不逐个校验 159 个 ops 工具**——登记表用 glob 概括（指针守恒），逐工具
  审计用 `nt_find.py`/`nt_locate.py` 现查。
- **不判脚本内容质量**——那是各门自己的事。
- **C6 不碰 `join("skills")`**——那是 data_dir 拼接的用户目录（另概念），
  且 `://` 字符串内的 `//` 会让 naive 注释剥离漏判（只产生漏报、不产生误报，
  判据方向安全）。shell 侧字面量（H4–H6）是后续批次，不在本条。

## 用法

    python3 scripts/ops/check_plugin_manifest.py            # advisory, exit 0
    python3 scripts/ops/check_plugin_manifest.py --strict   # 任一失败 exit 1
    python3 scripts/ops/check_plugin_manifest.py --list     # 打印登记表
    python3 scripts/ops/check_plugin_manifest.py --selftest # 合成夹具自证能失败

## 新门必须先证明自己会失败（AGENTS.md 2026-10-12 立规）

`--selftest` 用**合成夹具**注入五类违规（C2/C3/C4/C5/C6），必须**逐类判红**；
任一漏判 ⇒ rc≠0。合成夹具写在 `tempfile.mkdtemp()`，⛔ 不污染工作树、不碰真源。
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import sys
import tempfile

# 2026-10-13 迁移 skills/scripts→plugins/ 后路径加深一层：4 层 dirname 到仓库根
# （旧 3 层在 plugins/scripts/ops/ 下只能到 plugins/，导致 C1 报"登记表缺失"）。
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

MANIFEST = "config/plugin-manifest.toml"
REGISTRY = "plugins/scripts/plugin-registry.tsv"
SKILL_INDEX = "plugins/skills/index.json"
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

    # C5 manifest 的 count_* 快照漂移（T6）
    errors.extend(_check_counts(root, man, notes))

    # C6 skills/ 字面量锁定（PLUGIN-MIGRATION A段）
    errors.extend(_check_literals(root, notes))

    return errors, notes, len(rows)


# ── C6：skills/ 字面量锁定 ──────────────────────────────────────────
# 为什么加这条：H1–H3 已收敛到 WORKSPACE_SKILLS_DIR（A1）。新增
# `PathBuf::from("skills")` / `format!("skills/` 字面量 = 收敛成果反弹。
# 只扫 .rs 代码行（去 `//` 注释后匹配，文档提及不误报）；只认两种危险模式。
_C6_PATTERNS = ('PathBuf::from("skills")', 'format!("skills/')


def _check_literals(root: str, notes: list[str]) -> list[str]:
    errs: list[str] = []
    for base in ("neotrix-core/src", "crates"):
        basedir = os.path.join(root, base)
        for dirpath, _dirs, files in os.walk(basedir):
            if "target" in dirpath.split(os.sep):
                continue
            for fn in files:
                if not fn.endswith(".rs"):
                    continue
                fp = os.path.join(dirpath, fn)
                try:
                    with open(fp, encoding="utf-8", errors="replace") as fh:
                        for i, line in enumerate(fh, 1):
                            code = line.split("//", 1)[0]
                            for pat in _C6_PATTERNS:
                                if pat in code:
                                    rel = os.path.relpath(fp, root)
                                    errs.append(f"C6: skills/ 字面量 → {rel}:{i}")
                                    break
                except OSError:
                    continue
    if not errs:
        notes.append("  ok C6: .rs 无新增 skills/ 字面量")
    return errs


# ── C5：manifest count_* 快照漂移 ────────────────────────────────────
# 为什么加这条：`plugin-manifest.toml` 里有实测 count（晶体插件 31+6 /
# opencode agents 4 / skills 62 / check-*.sh 50）。**本仓吃过「陈旧门记录」的亏**
# （AGENTS.md：22:52 之前长期写「0 命中」而实际 12 条）⇒ 快照要么被校验，
# 要么明确标注不校验；本条选**校验**，并用 --selftest 证明能红。
COUNT_SPECS: list[tuple[str, str, str | None]] = [
    ("crystal_kernel_plugins", "count_top_level", "neotrix-core/src/l5_cognition/nt_crystal_core/plugins/*.rs"),
    ("crystal_kernel_plugins", "count_modules", "neotrix-core/src/l5_cognition/nt_crystal_core/plugins/modules/*.rs"),
    ("opencode_agents", "count", ".opencode/agent/*.md"),
    ("skills", "count", None),           # None = 数 SKILL.md
    ("scripts", "gate_count", "plugins/scripts/check-*.sh"),
]
#: 这些 glob 命中的是「插件/模块文件 + mod.rs 门面」，快照口径为**不含 mod.rs**
#: （manifest 的 count_top_level/count_modules 注释明写「不含 mod.rs」）。
_EXCLUDE_MOD_RS = ("plugins/*.rs", "plugins/modules/*.rs")


def _count_actual(root: str, globpat: str | None) -> int | None:
    if globpat is None:
        n = 0
        for dirpath, _dirs, files in os.walk(os.path.join(root, "plugins/skills")):
            n += files.count("SKILL.md")
        return n
    import glob as _glob

    hits = [h for h in _glob.glob(os.path.join(root, globpat)) if os.path.exists(h)]
    if any(globpat.endswith(sfx) for sfx in _EXCLUDE_MOD_RS):
        hits = [h for h in hits if os.path.basename(h) != "mod.rs"]
    return len(hits)


def _check_counts(root: str, man_path: str, notes: list[str]) -> list[str]:
    try:
        import tomllib
    except ImportError:
        notes.append("  skip C5: 无 tomllib")
        return []
    if not os.path.exists(man_path):
        return []
    try:
        with open(man_path, "rb") as fh:
            man = tomllib.load(fh)
    except Exception as e:  # noqa: BLE001
        return [f"C5: {MANIFEST} 解析失败 → {e}"]

    errs: list[str] = []
    for fam, key, globpat in COUNT_SPECS:
        f = ((man.get("family") or {}).get(fam)) or {}
        if key not in f:
            continue  # 该族未声明此快照 ⇒ 无可比对（非漂移）
        declared = f[key]
        if not isinstance(declared, int):
            continue  # count = "动态…" 之类字符串，不校验
        actual = _count_actual(root, globpat)
        if actual is None:
            continue
        if actual != declared:
            errs.append(
                f"C5: {fam}.{key} 快照漂移 → manifest 写 {declared}，实测 {actual}"
            )
        else:
            notes.append(f"  ok count {fam}.{key} = {actual}")
    return errs


def selftest() -> int:
    """合成夹具自证能失败（AGENTS.md：新门必须先证明自己会失败）。C2/C3/C4/C5/C6 五类。"""
    print("=== plugin-manifest gate SELFTEST ===")
    cases: list[tuple[str, str]] = [
        ("夹具A: loader 为空 ⇒ C2 必须报", "loader-empty"),
        ("夹具B: source_of_truth 指向不存在路径 ⇒ C3 必须报", "src-missing"),
        ("夹具C: loader 锚点不存在于 .rs ⇒ C4 必须报", "anchor-missing"),
        ("夹具D: manifest count 快照漂移 ⇒ C5 必须报", "count-drift"),
        ("夹具E: .rs 新增 skills/ 字面量 ⇒ C6 必须报", "literal-new"),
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
        # C5：manifest 声明 opencode_agents.count=4，但夹具里造 1 个 agent ⇒ 漂移
        "count-drift": (registry_tpl.format(src="{ROOT}/scripts/ops/nt_*.py",
                                            loader="python3 {ROOT}/scripts/ops/x.py"),
                        index_ok, rs_ok, "C5"),
        # C6：在 neotrix-core/src 下放一个含字面量的受害文件 ⇒ 必须判红
        "literal-new": (registry_tpl.format(src="{ROOT}/scripts/ops/nt_*.py",
                                            loader="python3 {ROOT}/scripts/ops/x.py"),
                        index_ok, rs_ok, "C6"),
    }
    # 各夹具的 manifest 内容（D 需声明一个会漂移的 count）
    MANIFEST_PLAIN = "schema_version = 1\n"
    MANIFEST_DRIFT = (
        "schema_version = 1\n"
        "[family.opencode_agents]\n"
        'id = "opencode_agents"\n'
        "count = 4\n"
    )

    ok_all = True
    for name, kind in cases:
        reg_src, idx_src, rs_src, expect_tag = fixtures[kind]
        with tempfile.TemporaryDirectory() as tmp:
            root = tmp
            for d in ("config", "plugins/scripts/ops", "neotrix-core/src", "plugins/skills"):
                os.makedirs(os.path.join(root, d), exist_ok=True)
            man_body = MANIFEST_DRIFT if kind == "count-drift" else MANIFEST_PLAIN
            with open(os.path.join(root, MANIFEST), "w") as fh:
                fh.write(man_body)
            if kind == "count-drift":
                os.makedirs(os.path.join(root, ".opencode/agent"), exist_ok=True)
                with open(os.path.join(root, ".opencode/agent/only-one.md"), "w") as fh:
                    fh.write("# demo\n")   # 实测 1 ≠ 声明 4 ⇒ C5 必须判红
            reg_path = os.path.join(root, REGISTRY)
            with open(reg_path, "w") as fh:
                fh.write(reg_src.replace("{ROOT}", root))
            # 让 glob 类 source 可命中（写一个真实文件）
            with open(os.path.join(root, "plugins/scripts/ops/nt_demo.py"), "w") as fh:
                fh.write("# demo\n")
            with open(os.path.join(root, SKILL_INDEX), "w") as fh:
                fh.write(idx_src)
            with open(os.path.join(root, SKILL_LOADER_RS), "w") as fh:
                fh.write(rs_src)
            if kind == "literal-new":
                with open(os.path.join(root, "neotrix-core/src/probe_victim.rs"), "w") as fh:
                    fh.write('use std::path::PathBuf;\n'
                             'pub fn bad() -> PathBuf { PathBuf::from("skills") }\n')

            errs, _, _ = check(root)
            hit = [e for e in errs if e.startswith(expect_tag)]
            if hit:
                print(f"  ✅ {name} → 判红（{hit[0]}）")
            else:
                print(f"  ❌ {name} → 未判红 ⇒ 门结构上不可能失败（errors={errs}）")
                ok_all = False

    print("=== SELFTEST 结论 ===")
    if ok_all:
        print(f"PASS：{len(cases)} 类违规均被判红 ⇒ 门可失败，可上线")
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