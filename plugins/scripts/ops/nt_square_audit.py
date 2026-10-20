#!/usr/bin/env python3
"""幻方闭合门 —— `check-square-closure`（2026-10-20）

ADR：`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`
§4.1（4×4 坐标）/ §4.2（幻方不变量）/ §7.2（棘轮门）。

## 本门查什么

1. **16 格坐标完整**：`P/K/A/E × Q/T/V/G` 恰好 16 个唯一坐标，缺一格/重复坐标判红。
2. **provides 唯一**：同一端口不得被两个 cell 声明（无区分证据的重复 = 契约分叉）。
3. **契约闭合**：每条 `requires` 必须由某个 cell 的 `provides` 覆盖。
4. **可执行/可验证**：每格至少 1 个 `executable`、至少 1 个 `verifier`；
   legacy 后端必须带可追溯 evidence 路径；derived cell 的可执行项必须带
   `basis_refs` 且全部落在 `config/capability-basis.json` 的有限基内。
4b. **落格凭据必须真实存在**（2026-10-20 补强）：`status=derived` 的格必须
   至少 1 个 `kind=recipe` 的可执行项，且该可执行项用 `recipe` 字段指向
   `config/cell-manifests/` 里**真实存在**的 CellManifest，并满足：
   `provides` 与该格 `provides` **逐字相同**、`row`/`col` 与该格一致、
   `kind=recipe`、`term=p.pure.kernel`（纯）、`trust=first-party`、
   `fallback=deny`、`requires` 为空、`basis_refs` 与清单一致、
   且清单的 `selftest` 夹具文件存在且 `cell` 字段对得上。
   ⇒ 修掉了一个真实门洞：**改动前**只要把某格改成 `derived` 并随手写一个
   `kind=recipe` 条目（甚至 id 完全是编的），门就会报 `derived=1` 并 PASS
   （实测 exit 0）——「derived 计数」当时是**不可证伪**的。现在必须拿得出
   一份端口逐字对得上、纯、可执行的 recipe 清单当凭据。
5. **无环**：provider → consumer 依赖图不得有环。
6. **无孤儿**：恰好一个根（`p_q`），且 16 格都能从根到达、都能到达某个 sink。
7. **对角线可解析**：两条 ADR 指定的端到端链必须存在，且每条 `via` 端口
   同时出现在 source.provides 与 target.requires 中。
8. **跳数预算**：根到任意格的最短路径 ≤ 8 跳。
9. **状态棘轮**：cell 集合、legacy 集合、derived 集合必须与 baseline 逐项一致；
   新增 legacy cell 或回退 derived → legacy 都判红，必须显式更新 baseline。

## 刻意不查什么

- 不执行 backend / selftest / health。静态门只能证明「声明存在 + 端口闭合」，
  不能证明运行时健康；运行证明由 `check_capability_liveness.py` 与 cell runtime 负责。
- 不判断「recipe 真的实现了该端口的**语义**契约」——那是**语义**判据，静态门
  判不了；本门能判的是**结构对账**（端口串逐字相同 + 纯 + 坐标一致 +
  清单/夹具真实存在）。语义对账靠 recipe 自己的 selftest 夹具 + Rust 单测
  （`nt_data_cell::tests`）承担 ⇒ 「端口对得上」≠「语义也对得上」，后者仍
  需人/复核方读实现。
- 不计算 §4.2 的 `S(cell)` 加权闭合分；本门只做 §7.2 的结构判据。
- 不把 legacy 后端伪装成 derived：当前 16 格全部 legacy，门会如实打印
  `derived=0 legacy=16`，并以 baseline 锁定；新增 legacy 会红，迁移到 recipe 后
  必须显式更新 baseline 才能继续。

## 用法

    python3 plugins/scripts/ops/nt_square_audit.py --strict
    python3 plugins/scripts/ops/nt_square_audit.py --advisory
    python3 plugins/scripts/ops/nt_square_audit.py --json
    python3 plugins/scripts/ops/nt_square_audit.py --selftest

`--selftest` 在临时目录内构造合成幻方，逐类注入 26 种死因；
活夹具必须绿（两个：**全 legacy** + **一格 derived 且带真实纯 recipe 凭据**）。
"""

from __future__ import annotations

import argparse
import copy
import json
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

ROOT = Path(__file__).resolve().parents[3]
DEFAULT_SQUARE = ROOT / "config" / "capability-square.json"
DEFAULT_BASELINE = ROOT / "config" / "capability-square-baseline.json"
DEFAULT_BASIS = ROOT / "config" / "capability-basis.json"
DEFAULT_CELLS = ROOT / "config" / "cell-manifests"

SQUARE_SCHEMA = "nt.square/v1"
BASELINE_SCHEMA = "nt.square-baseline/v1"

ROWS = ["P", "K", "A", "E"]
COLS = ["Q", "T", "V", "G"]
STATUSES = {"legacy", "derived"}
EXEC_KINDS = {"legacy", "recipe", "primitive"}
HOP_BUDGET = 8

# 落格凭据的硬判据（ADR §6.1 CellManifest 最小字段 + ADR §4.2「端口 = 契约」）。
# 纯 recipe 才能落格：term 必须是这个、trust 必须是 first-party、
# fallback 必须是 deny、requires 必须为空（纯谓词无外部依赖）。
PURE_TERM = "p.pure.kernel"
RECIPE_TRUST = "first-party"
RECIPE_FALLBACK = "deny"

EXPECTED_DIAGONALS = [
    ("perception-to-evolution", ["p_q", "k_t", "a_v", "e_g"]),
    ("guard-to-absorption", ["p_g", "k_v", "a_t", "e_q"]),
]


def _nonempty_str(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def _str_list(value: Any) -> bool:
    return isinstance(value, list) and all(_nonempty_str(item) for item in value)


def _dups(items: list[str]) -> list[str]:
    seen: set[str] = set()
    out: list[str] = []
    for item in items:
        if item in seen and item not in out:
            out.append(item)
        seen.add(item)
    return out


def _fail(failures: list[str], message: str) -> None:
    failures.append(message)


def _load_json(path: Path) -> Any:
    with path.open(encoding="utf-8") as fh:
        return json.load(fh)


def _evidence_exists(evidence: str, root: Path) -> bool:
    rel = evidence.split("#", 1)[0].strip()
    return bool(rel) and (root / rel).exists()


def _basis_ids(basis: Any, failures: list[str]) -> set[str]:
    ids: set[str] = set()
    if not isinstance(basis, dict):
        _fail(failures, "basis 顶层必须是 object")
        return ids
    for field in ("primitives", "laws"):
        items = basis.get(field)
        if not isinstance(items, list):
            _fail(failures, f"basis.{field} 必须是 array")
            continue
        for i, item in enumerate(items):
            if not isinstance(item, dict) or not _nonempty_str(item.get("id")):
                _fail(failures, f"basis.{field}[{i}].id 必填且非空")
                continue
            ids.add(item["id"])
    return ids


def _load_cell_manifests(
    cells_dir: Path, failures: list[str]
) -> tuple[dict[str, dict[str, Any]], dict[str, Path]]:
    """读 `config/cell-manifests/` 下的 CellManifest ⇒ `(id → 清单, id → 路径)`。

    目录不存在 **不** 直接判红：legacy 格不需要 recipe 凭据；只有当真的有
    derived 格要核实时才由调用方判红（fail-closed，见 `_check_derived_cell`）。
    跳过 `*.selftest.json`（夹具不是清单；与运行期 `discover_cell_manifests` 同口径）。
    """
    manifests: dict[str, dict[str, Any]] = {}
    paths: dict[str, Path] = {}
    if not cells_dir.is_dir():
        return manifests, paths
    for path in sorted(cells_dir.rglob("*.json")):
        if path.name.endswith(".selftest.json"):
            continue
        try:
            data = _load_json(path)
        except (OSError, json.JSONDecodeError) as exc:
            _fail(failures, f"读取 CellManifest {path} 失败: {exc}")
            continue
        if not isinstance(data, dict):
            _fail(failures, f"CellManifest {path} 顶层必须是 object")
            continue
        cid = data.get("id")
        if not _nonempty_str(cid):
            _fail(failures, f"CellManifest {path} 缺 id")
            continue
        if cid in manifests:
            _fail(failures, f"CellManifest id 重复: {cid!r}（{paths[cid]} 与 {path}）")
            continue
        manifests[cid] = data
        paths[cid] = path
    return manifests, paths


def _check_derived_cell(
    cell_id: str,
    cell: dict[str, Any],
    manifests: dict[str, dict[str, Any]],
    manifest_paths: dict[str, Path],
    cells_dir: Path,
    root: Path,
    failures: list[str],
) -> None:
    """`status=derived` 的格：**落格凭据必须真实存在且逐字对得上**。

    判据（派生自 ADR §4.2「端口 = 契约」+ §6.1 CellManifest 最小字段）：

    1. 至少 1 个 `kind=recipe` 的可执行项（`kind=primitive` 至今没有运行期
       ⇒ 不能作落格凭据：导出 ≠ 接入）；
    2. 该可执行项用 `recipe` 字段指向 `config/cell-manifests/` 里**真实存在**的
       CellManifest；
    3. 清单的 `provides` 与该格 `provides` **逐字相同**；
    4. 清单的 `row`/`col` 与该格一致；
    5. 清单是**纯** recipe：`kind=recipe`、`term=p.pure.kernel`、
       `trust=first-party`、`fallback=deny`、`requires` 为空；
    6. 可执行项的 `basis_refs` 与清单的 `basis_refs` 集合一致；
    7. 清单的 `selftest` 夹具文件存在、`cell` 字段对得上、`cases` 非空。

    缺任一条 ⇒ 判红：**「derived」必须是可证伪的事实，不是台账上的一个词。**
    """
    label = f"cell {cell_id}"
    executables = cell.get("executables")
    executables = executables if isinstance(executables, list) else []
    recipe_execs = [
        (i, e)
        for i, e in enumerate(executables)
        if isinstance(e, dict) and e.get("kind") == "recipe"
    ]
    if not recipe_execs:
        _fail(
            failures,
            f"{label}: status=derived 至少需要 1 个 kind=recipe 的可执行项"
            "（primitive 尚无运行期 ⇒ 不能作落格凭据）",
        )
        return
    if not manifests:
        _fail(
            failures,
            f"{label}: 无法核实落格凭据：CellManifest 目录 {cells_dir} 不可读"
            "（derived 格必须指向真实存在的清单）",
        )
        return
    cell_provides = cell.get("provides") if isinstance(cell.get("provides"), list) else []
    for index, executable in recipe_execs:
        elabel = f"{label}.executables[{index}]"
        recipe_id = executable.get("recipe")
        if not _nonempty_str(recipe_id):
            _fail(
                failures,
                f"{elabel}: kind=recipe 必须声明 recipe（CellManifest 的 id）"
                "——落格凭据必须指名道姓，不许只写一个编号",
            )
            continue
        manifest = manifests.get(recipe_id)
        if manifest is None:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 在 {cells_dir} 中不存在"
                "（落格凭据必须真实存在）",
            )
            continue
        manifest_provides = manifest.get("provides")
        if manifest_provides != cell_provides:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 provides {manifest_provides!r} "
                f"与格端口 {cell_provides!r} 逐字不一致"
                f"（清单：{manifest_paths.get(recipe_id)}）"
                "（端口 = 契约；契约错配 = 调用方拿到错误形状的结果）",
            )
        if manifest.get("row") != cell.get("row") or manifest.get("col") != cell.get("col"):
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 row/col "
                f"({manifest.get('row')!r},{manifest.get('col')!r}) 与格 "
                f"({cell.get('row')!r},{cell.get('col')!r}) 不一致",
            )
        if manifest.get("kind") != "recipe":
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 kind 必须是 recipe"
                f"，实得 {manifest.get('kind')!r}",
            )
        if manifest.get("term") != PURE_TERM:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 term 必须是 {PURE_TERM}"
                f"（只有纯 recipe 有资格落格），实得 {manifest.get('term')!r}",
            )
        if manifest.get("trust") != RECIPE_TRUST:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 trust 必须是 {RECIPE_TRUST}"
                f"，实得 {manifest.get('trust')!r}",
            )
        if manifest.get("fallback") != RECIPE_FALLBACK:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 fallback 必须是 {RECIPE_FALLBACK}"
                f"，实得 {manifest.get('fallback')!r}",
            )
        requires = manifest.get("requires")
        if requires:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 不得声明 requires"
                f"（纯谓词无外部依赖），实得 {requires!r}",
            )
        exec_refs = executable.get("basis_refs")
        manifest_refs = manifest.get("basis_refs")
        if isinstance(exec_refs, list) and isinstance(manifest_refs, list):
            if set(exec_refs) != set(manifest_refs):
                _fail(
                    failures,
                    f"{elabel}: basis_refs {sorted(exec_refs)} 与 recipe "
                    f"{recipe_id!r} 的 basis_refs {sorted(manifest_refs)} 不一致",
                )
        selftest = manifest.get("selftest")
        if not _nonempty_str(selftest):
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 未声明 selftest"
                "（落格凭据必须带可执行夹具）",
            )
            continue
        selftest_path = root / selftest.split("#", 1)[0].strip()
        if not selftest_path.is_file():
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 selftest 文件不存在: {selftest}",
            )
            continue
        try:
            fixture = _load_json(selftest_path)
        except (OSError, json.JSONDecodeError) as exc:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 selftest 夹具读取失败 "
                f"({selftest}): {exc}",
            )
            continue
        if not isinstance(fixture, dict):
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 selftest 夹具顶层必须是 object",
            )
            continue
        if fixture.get("cell") != recipe_id:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 selftest 夹具 cell 字段 "
                f"{fixture.get('cell')!r} 与清单 id 不一致",
            )
        cases = fixture.get("cases")
        if not isinstance(cases, list) or not cases:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 selftest 夹具 cases 必须是非空数组",
            )


def _find_cycle(nodes: list[str], edges: dict[str, list[str]]) -> list[str] | None:
    color: dict[str, int] = {node: 0 for node in nodes}
    stack: list[str] = []

    def visit(node: str) -> list[str] | None:
        color[node] = 1
        stack.append(node)
        for nxt in edges.get(node, []):
            if color.get(nxt) == 1:
                start = stack.index(nxt)
                return stack[start:] + [nxt]
            if color.get(nxt) == 0:
                found = visit(nxt)
                if found:
                    return found
        stack.pop()
        color[node] = 2
        return None

    for node in nodes:
        if color[node] == 0:
            found = visit(node)
            if found:
                return found
    return None


def _distances(start: str, edges: dict[str, list[str]], nodes: list[str]) -> dict[str, int]:
    dist = {start: 0}
    queue = [start]
    while queue:
        node = queue.pop(0)
        for nxt in edges.get(node, []):
            if nxt not in dist:
                dist[nxt] = dist[node] + 1
                queue.append(nxt)
    return dist


def validate_square(
    square: Any,
    baseline: Any,
    basis: Any,
    root: Path,
    failures: list[str],
    manifests: dict[str, dict[str, Any]] | None = None,
    manifest_paths: dict[str, Path] | None = None,
    cells_dir: Path | None = None,
) -> dict[str, Any]:
    summary: dict[str, Any] = {
        "cells": 0,
        "derived": 0,
        "legacy": 0,
        "edges": 0,
        "max_hop": 0,
        "diagonals": 0,
    }
    if not isinstance(square, dict):
        _fail(failures, "square 顶层必须是 object")
        return summary
    if square.get("schema") != SQUARE_SCHEMA:
        _fail(failures, f"square.schema 必须是 {SQUARE_SCHEMA}，实得 {square.get('schema')!r}")
    if square.get("rows") != ROWS:
        _fail(failures, f"square.rows 必须恰为 {ROWS}，实得 {square.get('rows')!r}")
    if square.get("cols") != COLS:
        _fail(failures, f"square.cols 必须恰为 {COLS}，实得 {square.get('cols')!r}")

    basis_ids = _basis_ids(basis, failures)
    cells = square.get("cells")
    if not isinstance(cells, list):
        _fail(failures, "square.cells 必须是 array")
        cells = []
    if len(cells) != 16:
        _fail(failures, f"square.cells 必须恰为 16 格，实得 {len(cells)}")
    summary["cells"] = len(cells)

    cell_ids: list[str] = []
    coords: list[tuple[str, str]] = []
    provides_owner: dict[str, str] = {}
    cell_by_id: dict[str, dict[str, Any]] = {}
    legacy_ids: list[str] = []
    derived_ids: list[str] = []

    for i, cell in enumerate(cells):
        label = f"cells[{i}]"
        if not isinstance(cell, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        cid = cell.get("id")
        if not _nonempty_str(cid):
            _fail(failures, f"{label}.id 必填且非空")
            continue
        label = f"cell {cid}"
        cell_ids.append(cid)
        cell_by_id[cid] = cell
        row = cell.get("row")
        col = cell.get("col")
        if row not in ROWS:
            _fail(failures, f"{label}: row 必须是 {ROWS} 之一，实得 {row!r}")
        if col not in COLS:
            _fail(failures, f"{label}: col 必须是 {COLS} 之一，实得 {col!r}")
        if row in ROWS and col in COLS:
            coords.append((row, col))

        status = cell.get("status")
        if status not in STATUSES:
            _fail(failures, f"{label}: status 必须是 {sorted(STATUSES)} 之一，实得 {status!r}")
        elif status == "legacy":
            legacy_ids.append(cid)
        else:
            derived_ids.append(cid)

        provides = cell.get("provides")
        if not _str_list(provides) or not provides:
            _fail(failures, f"{label}: provides 必须是非空字符串数组")
            provides = []
        for port in provides:
            if port in provides_owner:
                _fail(
                    failures,
                    f"provides 重复: {port!r} 同时被 {provides_owner[port]} 与 {cid} 声明",
                )
            else:
                provides_owner[port] = cid

        requires = cell.get("requires")
        if not _str_list(requires):
            _fail(failures, f"{label}: requires 必须是字符串数组")
            requires = []
        if _dups(requires):
            _fail(failures, f"{label}: requires 含重复项: {_dups(requires)}")

        executables = cell.get("executables")
        if not isinstance(executables, list) or not executables:
            _fail(failures, f"{label}: executables 至少 1 项")
            executables = []
        exec_ids: list[str] = []
        for j, executable in enumerate(executables):
            elabel = f"{label}.executables[{j}]"
            if not isinstance(executable, dict):
                _fail(failures, f"{elabel} 必须是 object")
                continue
            eid = executable.get("id")
            if not _nonempty_str(eid):
                _fail(failures, f"{elabel}.id 必填且非空")
            else:
                exec_ids.append(eid)
            kind = executable.get("kind")
            if kind not in EXEC_KINDS:
                _fail(failures, f"{elabel}.kind 必须是 {sorted(EXEC_KINDS)} 之一")
                continue
            evidence = executable.get("evidence")
            if not _nonempty_str(evidence):
                _fail(failures, f"{elabel}.evidence 必填且非空")
            elif not _evidence_exists(evidence, root):
                _fail(failures, f"{elabel}.evidence 路径不存在: {evidence.split('#', 1)[0]}")
            if kind == "legacy":
                if not _nonempty_str(executable.get("backend")):
                    _fail(failures, f"{elabel}.backend 对 kind=legacy 必填且非空")
                if status == "derived":
                    _fail(failures, f"{label}: status=derived 不得保留 legacy executable {eid!r}")
            else:
                refs = executable.get("basis_refs")
                if not _str_list(refs) or not refs:
                    _fail(failures, f"{elabel}.basis_refs 对 kind={kind} 必须是非空字符串数组")
                    refs = []
                unknown = sorted(set(refs) - basis_ids)
                if unknown:
                    _fail(failures, f"{elabel}.basis_refs 不在有限基中: {unknown}")
        if _dups(exec_ids):
            _fail(failures, f"{label}: executable id 重复: {_dups(exec_ids)}")

        verifiers = cell.get("verifiers")
        if not isinstance(verifiers, list) or not verifiers:
            _fail(failures, f"{label}: verifiers 至少 1 项")
            verifiers = []
        for j, verifier in enumerate(verifiers):
            vlabel = f"{label}.verifiers[{j}]"
            if not isinstance(verifier, dict):
                _fail(failures, f"{vlabel} 必须是 object")
                continue
            if not _nonempty_str(verifier.get("id")):
                _fail(failures, f"{vlabel}.id 必填且非空")
            kind = verifier.get("kind")
            if kind not in EXEC_KINDS:
                _fail(failures, f"{vlabel}.kind 必须是 {sorted(EXEC_KINDS)} 之一")
                continue
            evidence = verifier.get("evidence")
            if not _nonempty_str(evidence):
                _fail(failures, f"{vlabel}.evidence 必填且非空")
            elif not _evidence_exists(evidence, root):
                _fail(failures, f"{vlabel}.evidence 路径不存在: {evidence.split('#', 1)[0]}")
            if status == "derived" and kind == "legacy":
                _fail(failures, f"{label}: status=derived 的 verifier 不得是 legacy")
        if status == "derived":
            if not any(
                isinstance(e, dict) and e.get("kind") in {"recipe", "primitive"}
                for e in executables
            ):
                _fail(failures, f"{label}: status=derived 至少需要 1 个 recipe/primitive executable")
            # 落格凭据必须真实存在且逐字对得上（见 `_check_derived_cell` 文档）。
            _check_derived_cell(
                cid,
                cell,
                manifests if manifests is not None else {},
                manifest_paths if manifest_paths is not None else {},
                cells_dir if cells_dir is not None else DEFAULT_CELLS,
                root,
                failures,
            )
        else:
            target = cell.get("migration_target")
            if not _nonempty_str(target):
                _fail(failures, f"{label}: status=legacy 必须声明非空 migration_target")

    dup_ids = _dups(cell_ids)
    if dup_ids:
        _fail(failures, f"cell id 重复: {dup_ids}")
    if len(coords) != len(set(coords)):
        _fail(failures, f"坐标重复: {sorted({c for c in coords if coords.count(c) > 1})}")
    expected_coords = {(row, col) for row in ROWS for col in COLS}
    actual_coords = set(coords)
    missing = sorted(expected_coords - actual_coords)
    extra = sorted(actual_coords - expected_coords)
    if missing or extra:
        _fail(failures, f"坐标覆盖不完整: missing={missing} extra={extra}")

    # 契约闭合 + 依赖图
    edges: dict[str, list[str]] = {cid: [] for cid in cell_by_id}
    for cid, cell in cell_by_id.items():
        for port in cell.get("requires", []):
            owner = provides_owner.get(port)
            if owner is None:
                _fail(failures, f"cell {cid}: requires 悬空端口 {port!r}")
                continue
            edges.setdefault(owner, []).append(cid)
    summary["edges"] = sum(len(v) for v in edges.values())

    cycle = _find_cycle(cell_ids, edges)
    if cycle:
        _fail(failures, f"依赖图有环: {' -> '.join(cycle)}")

    roots = sorted(cid for cid, cell in cell_by_id.items() if not cell.get("requires"))
    if roots != ["p_q"]:
        _fail(failures, f"必须恰有唯一根 p_q（无 requires），实得 roots={roots}（孤儿根/多根）")
    if "p_q" in cell_by_id and cell_by_id["p_q"].get("requires"):
        _fail(failures, "p_q 必须是根（requires 为空）")

    if "p_q" in cell_by_id:
        dist = _distances("p_q", edges, cell_ids)
        unreachable = sorted(set(cell_ids) - set(dist))
        if unreachable:
            _fail(failures, f"孤儿格（从 p_q 不可达）: {unreachable}")
        summary["max_hop"] = max(dist.values()) if dist else 0
        if summary["max_hop"] > HOP_BUDGET:
            _fail(
                failures,
                f"跳数超预算: p_q 到最远格 {summary['max_hop']} > {HOP_BUDGET}",
            )

    sinks = sorted(cid for cid in cell_ids if not edges.get(cid))
    if not sinks:
        _fail(failures, "依赖图无 sink（全图成环或边方向异常）")
    else:
        reverse: dict[str, list[str]] = {cid: [] for cid in cell_ids}
        for src, targets in edges.items():
            for dst in targets:
                reverse.setdefault(dst, []).append(src)
        can_reach_sink: set[str] = set(sinks)
        queue = list(sinks)
        while queue:
            node = queue.pop(0)
            for prev in reverse.get(node, []):
                if prev not in can_reach_sink:
                    can_reach_sink.add(prev)
                    queue.append(prev)
        no_sink = sorted(set(cell_ids) - can_reach_sink)
        if no_sink:
            _fail(failures, f"无法到达 sink 的格（闭环/孤儿）: {no_sink}")

    # 对角线：必须包含 ADR 指定的两条链，且 via 端口逐边对账
    diagonals = square.get("diagonals")
    if not isinstance(diagonals, list):
        _fail(failures, "square.diagonals 必须是 array")
        diagonals = []
    summary["diagonals"] = len(diagonals)
    for i, diagonal in enumerate(diagonals):
        label = f"diagonals[{i}]"
        if not isinstance(diagonal, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        chain = diagonal.get("cells")
        via = diagonal.get("via")
        if not _str_list(chain) or len(chain) != 4:
            _fail(failures, f"{label}.cells 必须是 4 个 cell id")
            continue
        if not _str_list(via) or len(via) != len(chain) - 1:
            _fail(failures, f"{label}.via 必须是 {len(chain) - 1} 个端口")
            continue
        for cid in chain:
            if cid not in cell_by_id:
                _fail(failures, f"{label}: 未知 cell {cid!r}")
        for edge_idx, port in enumerate(via):
            src = chain[edge_idx]
            dst = chain[edge_idx + 1]
            if src not in cell_by_id or dst not in cell_by_id:
                continue
            src_provides = set(cell_by_id[src].get("provides", []))
            dst_requires = set(cell_by_id[dst].get("requires", []))
            if port not in src_provides:
                _fail(failures, f"{label}: via[{edge_idx}]={port!r} 不在 {src}.provides")
            if port not in dst_requires:
                _fail(failures, f"{label}: via[{edge_idx}]={port!r} 不在 {dst}.requires")
            if src not in edges or dst not in edges[src]:
                _fail(failures, f"{label}: 缺少依赖边 {src} -> {dst}")
            if "p_q" in cell_by_id:
                dist = _distances(src, edges, cell_ids)
                hops = dist.get(dst)
                if hops is None:
                    _fail(failures, f"{label}: {src} 到 {dst} 无路径")
                elif hops > HOP_BUDGET:
                    _fail(failures, f"{label}: {src} -> {dst} 跳数 {hops} > {HOP_BUDGET}")

    present_chains = {
        tuple(d.get("cells", [])) for d in diagonals if isinstance(d, dict)
    }
    for name, chain in EXPECTED_DIAGONALS:
        if tuple(chain) not in present_chains:
            _fail(failures, f"缺少 ADR 指定对角线 {name}: {chain}")

    # baseline 棘轮：集合级一致（新增/回退都必须显式改 baseline）
    if not isinstance(baseline, dict):
        _fail(failures, "baseline 顶层必须是 object")
    else:
        if baseline.get("schema") != BASELINE_SCHEMA:
            _fail(
                failures,
                f"baseline.schema 必须是 {BASELINE_SCHEMA}，实得 {baseline.get('schema')!r}",
            )
        for field, current in (
            ("cell_ids", cell_ids),
            ("legacy_cell_ids", legacy_ids),
            ("derived_cell_ids", derived_ids),
        ):
            saved = baseline.get(field)
            if not _str_list(saved):
                _fail(failures, f"baseline.{field} 必须是字符串数组")
                continue
            saved_set = set(saved)
            current_set = set(current)
            if saved_set != current_set:
                plus = sorted(current_set - saved_set)
                minus = sorted(saved_set - current_set)
                _fail(failures, f"baseline.{field} 与当前集合不一致: +{plus} -{minus}")
            if len(saved) != len(saved_set):
                _fail(failures, f"baseline.{field} 含重复项")

    summary["legacy"] = len(legacy_ids)
    summary["derived"] = len(derived_ids)
    return summary


def run_validation(
    square_path: Path,
    baseline_path: Path,
    basis_path: Path,
    root: Path,
    cells_dir: Path | None = None,
) -> dict[str, Any]:
    failures: list[str] = []
    try:
        square = _load_json(square_path)
    except (OSError, json.JSONDecodeError) as exc:
        return {
            "failures": [f"读取 square 失败 ({square_path}): {exc}"],
            "cells": 0,
            "derived": 0,
            "legacy": 0,
            "edges": 0,
            "max_hop": 0,
            "diagonals": 0,
        }
    try:
        baseline = _load_json(baseline_path)
    except (OSError, json.JSONDecodeError) as exc:
        baseline = None
        failures.append(f"读取 baseline 失败 ({baseline_path}): {exc}")
    try:
        basis = _load_json(basis_path)
    except (OSError, json.JSONDecodeError) as exc:
        basis = None
        failures.append(f"读取 basis 失败 ({basis_path}): {exc}")
    resolved_cells = cells_dir if cells_dir is not None else DEFAULT_CELLS
    manifests, manifest_paths = _load_cell_manifests(resolved_cells, failures)
    summary = validate_square(
        square,
        baseline,
        basis,
        root,
        failures,
        manifests=manifests,
        manifest_paths=manifest_paths,
        cells_dir=resolved_cells,
    )
    summary["failures"] = failures
    summary["cell_manifests"] = len(manifests)
    return summary


# ── selftest：合成死/活夹具 ────────────────────────────────────────────────

FIXTURE_ORDER = [
    "p_q",
    "p_t",
    "p_v",
    "p_g",
    "k_q",
    "k_t",
    "k_v",
    "k_g",
    "a_q",
    "a_t",
    "a_v",
    "a_g",
    "e_q",
    "e_t",
    "e_v",
    "e_g",
]
FIXTURE_COORDS = {
    cid: (row, col)
    for cid, (row, col) in zip(
        FIXTURE_ORDER,
        [(row, col) for row in ROWS for col in COLS],
    )
}
# 与真实幻方同构的合成依赖图：cell -> (requires-cell ids, 唯一 provide 端口)。
# 这不是从工作树读数据；selftest 必须能在任意临时目录独立跑。
FIXTURE_GRAPH: dict[str, tuple[list[str], str]] = {
    "p_q": ([], "perception.ingest.v1"),
    "p_t": (["p_q"], "perception.fuse.v1"),
    "p_v": (["p_t"], "perception.verify.v1"),
    "p_g": (["p_v"], "perception.guard.v1"),
    "k_q": (["p_q"], "cognition.retrieve.v1"),
    "k_t": (["p_q", "p_t", "k_q"], "cognition.reason.v1"),
    "k_v": (["p_g", "k_q", "k_t"], "cognition.calibrate.v1"),
    "k_g": (["p_g", "k_v"], "cognition.policy.v1"),
    "a_q": (["k_q"], "action.discover.v1"),
    "a_t": (["a_q", "k_t", "k_v"], "action.orchestrate.v1"),
    "a_v": (["k_t", "k_v", "a_t"], "action.receipt.v1"),
    "a_g": (["a_v", "k_g"], "action.approve.v1"),
    "e_q": (["a_t"], "evolution.absorb.v1"),
    "e_t": (["e_q", "a_t"], "evolution.smelt.v1"),
    "e_v": (["e_t", "a_v"], "evolution.evaluate.v1"),
    "e_g": (["e_v", "a_v", "k_g"], "evolution.retire.v1"),
}
FIXTURE_CHAINS = {
    "perception-to-evolution": ["p_q", "k_t", "a_v", "e_g"],
    "guard-to-absorption": ["p_g", "k_v", "a_t", "e_q"],
}


def _fixture_square() -> dict[str, Any]:
    cells: list[dict[str, Any]] = []
    for cid in FIXTURE_ORDER:
        row, col = FIXTURE_COORDS[cid]
        requires_cells, provide = FIXTURE_GRAPH[cid]
        requires = [FIXTURE_GRAPH[src][1] for src in requires_cells]
        cells.append(
            {
                "id": cid,
                "label": f"{row}-{col}",
                "row": row,
                "col": col,
                "status": "legacy",
                "provides": [provide],
                "requires": requires,
                "executables": [
                    {
                        "id": f"{cid}.legacy",
                        "kind": "legacy",
                        "backend": f"fixture::{cid}",
                        "evidence": "evidence.txt",
                    }
                ],
                "verifiers": [
                    {
                        "id": f"{cid}.selftest",
                        "kind": "legacy",
                        "evidence": "evidence.txt",
                    }
                ],
                "migration_target": f"config/cell-manifests/{cid}.json",
            }
        )
    diagnostics = []
    for name, chain in FIXTURE_CHAINS.items():
        via = [FIXTURE_GRAPH[chain[i]][1] for i in range(len(chain) - 1)]
        diagnostics.append({"id": name, "cells": chain, "via": via})
    return {
        "schema": SQUARE_SCHEMA,
        "version": "selftest",
        "rows": ROWS,
        "cols": COLS,
        "diagonals": diagnostics,
        "cells": cells,
    }


def _fixture_baseline() -> dict[str, Any]:
    return {
        "schema": BASELINE_SCHEMA,
        "updated": "selftest",
        "cell_ids": list(FIXTURE_ORDER),
        "legacy_cell_ids": list(FIXTURE_ORDER),
        "derived_cell_ids": [],
    }


def _fixture_basis() -> dict[str, Any]:
    return {
        "primitives": [{"id": "p.pure.kernel"}],
        "laws": [{"id": "l.seq"}],
    }


def _write_fixture(
    root: Path,
    square: dict[str, Any],
    baseline: dict[str, Any],
    basis: dict[str, Any],
    manifests: dict[str, dict[str, Any]] | None = None,
    fixtures: dict[str, dict[str, Any]] | None = None,
) -> tuple[Path, Path, Path]:
    root.mkdir(parents=True, exist_ok=True)
    (root / "evidence.txt").write_text("ok\n", encoding="utf-8")
    square_path = root / "square.json"
    baseline_path = root / "baseline.json"
    basis_path = root / "basis.json"
    square_path.write_text(json.dumps(square, ensure_ascii=False), encoding="utf-8")
    baseline_path.write_text(json.dumps(baseline, ensure_ascii=False), encoding="utf-8")
    basis_path.write_text(json.dumps(basis, ensure_ascii=False), encoding="utf-8")
    cells_dir = root / "cells"
    cells_dir.mkdir(exist_ok=True)
    for cid, manifest in (manifests or {}).items():
        (cells_dir / f"{cid}.json").write_text(
            json.dumps(manifest, ensure_ascii=False), encoding="utf-8"
        )
    for name, fixture in (fixtures or {}).items():
        (cells_dir / name).write_text(
            json.dumps(fixture, ensure_ascii=False), encoding="utf-8"
        )
    return square_path, baseline_path, basis_path


# 合成「落格凭据」：一份纯 recipe 清单 + 它的 selftest 夹具。
# 端口逐字取自 `FIXTURE_GRAPH["p_g"]`（= 幻方 P-G 的端口）⇒ 活夹具证明
# 「derived 格 + 真实纯 recipe」是**能**绿的（门不是恒红）。
FIXTURE_RECIPE_ID = "nt.selftest_guard"
FIXTURE_RECIPE_SELFTEST = "cells/nt.selftest_guard.selftest.json"


def _fixture_recipe_manifest() -> dict[str, Any]:
    return {
        "schema": "nt.cell/v1",
        "id": FIXTURE_RECIPE_ID,
        "version": "1.0.0",
        "row": "P",
        "col": "G",
        "tier": "declarative",
        "kind": "recipe",
        "trust": "first-party",
        "provides": [FIXTURE_GRAPH["p_g"][1]],
        "requires": [],
        "contract": {"input": "Any", "output": "Any"},
        "selftest": FIXTURE_RECIPE_SELFTEST,
        "term": PURE_TERM,
        "basis_refs": ["p.pure.kernel"],
        "fallback": "deny",
        "cache": {"ttl_s": 60, "evict": "lru"},
        "cost": {"latency_ms": 0, "tokens": 0},
        "source_refs": ["selftest"],
        "license": "MIT",
    }


def _fixture_recipe_selftest() -> dict[str, Any]:
    return {
        "schema": "nt.cell-selftest/v1",
        "cell": FIXTURE_RECIPE_ID,
        "cases": [{"name": "allow", "input": {}, "expect": {"match": True}}],
    }


def _fixture_derived_square() -> dict[str, Any]:
    """把 P-G 改成 derived（带真实 recipe 凭据）⇒ 活夹具的基线形状。"""
    square = _fixture_square()
    for cell in square["cells"]:
        if cell["id"] != "p_g":
            continue
        cell["status"] = "derived"
        cell.pop("migration_target", None)
        cell["executables"] = [
            {
                "id": FIXTURE_RECIPE_ID,
                "kind": "recipe",
                "recipe": FIXTURE_RECIPE_ID,
                "basis_refs": ["p.pure.kernel"],
                "evidence": "cells/nt.selftest_guard.json",
            }
        ]
        cell["verifiers"] = [
            {
                "id": f"{FIXTURE_RECIPE_ID}.selftest",
                "kind": "recipe",
                "evidence": FIXTURE_RECIPE_SELFTEST,
            }
        ]
    return square


def _fixture_derived_baseline() -> dict[str, Any]:
    baseline = _fixture_baseline()
    baseline["legacy_cell_ids"] = [cid for cid in baseline["legacy_cell_ids"] if cid != "p_g"]
    baseline["derived_cell_ids"] = ["p_g"]
    return baseline


def _selftest_case(
    name: str,
    expect: str,
    mutate_square: Callable[[dict[str, Any]], None] | None = None,
    mutate_baseline: Callable[[dict[str, Any]], None] | None = None,
    mutate_basis: Callable[[dict[str, Any]], None] | None = None,
    mutate_manifest: Callable[[dict[str, Any]], None] | None = None,
    mutate_fixture: Callable[[dict[str, Any]], None] | None = None,
    derived_base: bool = False,
) -> bool:
    with tempfile.TemporaryDirectory(prefix="nt_square_selftest_") as tmp:
        root = Path(tmp)
        if derived_base:
            square = copy.deepcopy(_fixture_derived_square())
            baseline = copy.deepcopy(_fixture_derived_baseline())
            manifest = _fixture_recipe_manifest()
            fixture = _fixture_recipe_selftest()
        else:
            square = copy.deepcopy(_fixture_square())
            baseline = copy.deepcopy(_fixture_baseline())
            manifest = None
            fixture = None
        basis = copy.deepcopy(_fixture_basis())
        if mutate_square:
            mutate_square(square)
        if mutate_baseline:
            mutate_baseline(baseline)
        if mutate_basis:
            mutate_basis(basis)
        if mutate_manifest and manifest is not None:
            mutate_manifest(manifest)
        if mutate_fixture and fixture is not None:
            mutate_fixture(fixture)
        manifests = {manifest["id"]: manifest} if manifest is not None else {}
        fixtures = (
            {"nt.selftest_guard.selftest.json": fixture} if fixture is not None else {}
        )
        square_path, baseline_path, basis_path = _write_fixture(
            root, square, baseline, basis, manifests, fixtures
        )
        report = run_validation(
            square_path, baseline_path, basis_path, root, cells_dir=root / "cells"
        )
        failures = report["failures"]
        if not failures:
            print(f"[selftest] dead {name}: ⛔ GREEN (expected RED)")
            return False
        joined = "\n".join(failures)
        if expect not in joined:
            print(f"[selftest] dead {name}: ⛔ RED but wrong reason (missing {expect!r})")
            for failure in failures:
                print(f"    - {failure}")
            return False
        print(f"[selftest] dead {name}: RED (expected)")
        return True


def run_selftest() -> int:
    with tempfile.TemporaryDirectory(prefix="nt_square_selftest_live_") as tmp:
        root = Path(tmp)
        square_path, baseline_path, basis_path = _write_fixture(
            root, _fixture_square(), _fixture_baseline(), _fixture_basis()
        )
        report = run_validation(
            square_path, baseline_path, basis_path, root, cells_dir=root / "cells"
        )
        if report["failures"]:
            print("[selftest] alive: ⛔ RED (expected GREEN)")
            for failure in report["failures"]:
                print(f"    - {failure}")
            return 1
        print("[selftest] alive: GREEN (expected)")

    # 活夹具之二：**derived 格 + 真实纯 recipe 凭据**必须绿
    # （证明新判据可满足 ⇒ 门不是恒红；也证明「derived」这条路径真的存在）。
    with tempfile.TemporaryDirectory(prefix="nt_square_selftest_derived_") as tmp:
        root = Path(tmp)
        manifest = _fixture_recipe_manifest()
        fixture = _fixture_recipe_selftest()
        square_path, baseline_path, basis_path = _write_fixture(
            root,
            _fixture_derived_square(),
            _fixture_derived_baseline(),
            _fixture_basis(),
            {manifest["id"]: manifest},
            {"nt.selftest_guard.selftest.json": fixture},
        )
        report = run_validation(
            square_path, baseline_path, basis_path, root, cells_dir=root / "cells"
        )
        if report["failures"]:
            print("[selftest] alive-derived: ⛔ RED (expected GREEN)")
            for failure in report["failures"]:
                print(f"    - {failure}")
            return 1
        print("[selftest] alive-derived: GREEN (expected)")

    def missing_cell(square: dict[str, Any]) -> None:
        square["cells"].pop()

    def duplicate_coord(square: dict[str, Any]) -> None:
        square["cells"][1]["row"] = square["cells"][0]["row"]
        square["cells"][1]["col"] = square["cells"][0]["col"]

    def duplicate_provides(square: dict[str, Any]) -> None:
        square["cells"][1]["provides"] = list(square["cells"][0]["provides"])

    def unknown_require(square: dict[str, Any]) -> None:
        square["cells"][1]["requires"].append("ghost.port.v1")

    def cycle(square: dict[str, Any]) -> None:
        square["cells"][0]["requires"].append(FIXTURE_GRAPH["e_g"][1])

    def orphan_root(square: dict[str, Any]) -> None:
        square["cells"][8]["requires"] = []

    def diagonal_via(square: dict[str, Any]) -> None:
        square["diagonals"][0]["via"][0] = "port.ghost.v1"

    def derived_with_legacy(square: dict[str, Any]) -> None:
        square["cells"][0]["status"] = "derived"

    def legacy_baseline_missing(baseline: dict[str, Any]) -> None:
        baseline["legacy_cell_ids"].pop()

    def missing_executable(square: dict[str, Any]) -> None:
        square["cells"][0]["executables"] = []

    def missing_verifier(square: dict[str, Any]) -> None:
        square["cells"][0]["verifiers"] = []

    def hop_budget(square: dict[str, Any]) -> None:
        for index, cell in enumerate(square["cells"]):
            cell["requires"] = (
                []
                if index == 0
                else [FIXTURE_GRAPH[FIXTURE_ORDER[index - 1]][1]]
            )

    def derived_unknown_basis(square: dict[str, Any]) -> None:
        cell = square["cells"][0]
        cell["status"] = "derived"
        cell["executables"] = [
            {
                "id": "fixture.recipe",
                "kind": "recipe",
                "basis_refs": ["p.ghost"],
                "evidence": "evidence.txt",
            }
        ]
        cell["verifiers"] = [
            {"id": "fixture.verifier", "kind": "recipe", "evidence": "evidence.txt"}
        ]

    # ── 落格凭据（derived cell）判据的死夹具 ──────────────────────────
    def derived_no_recipe_field(square: dict[str, Any]) -> None:
        cell = next(c for c in square["cells"] if c["id"] == "p_g")
        cell["executables"][0].pop("recipe")

    def derived_recipe_missing(square: dict[str, Any]) -> None:
        cell = next(c for c in square["cells"] if c["id"] == "p_g")
        cell["executables"][0]["recipe"] = "nt.ghost.recipe"

    def derived_port_mismatch(manifest: dict[str, Any]) -> None:
        manifest["provides"] = ["flow.match.v1"]

    def derived_rowcol_mismatch(manifest: dict[str, Any]) -> None:
        manifest["row"] = "K"

    def derived_not_pure(manifest: dict[str, Any]) -> None:
        manifest["term"] = "p.read.kernel"

    def derived_trust_mismatch(manifest: dict[str, Any]) -> None:
        manifest["trust"] = "community"

    def derived_fallback_mismatch(manifest: dict[str, Any]) -> None:
        manifest["fallback"] = "allow"

    def derived_requires_not_empty(manifest: dict[str, Any]) -> None:
        manifest["requires"] = ["some.port.v1"]

    def derived_basis_refs_mismatch(square: dict[str, Any]) -> None:
        cell = next(c for c in square["cells"] if c["id"] == "p_g")
        cell["executables"][0]["basis_refs"] = ["l.seq"]

    def derived_only_primitive(square: dict[str, Any]) -> None:
        cell = next(c for c in square["cells"] if c["id"] == "p_g")
        cell["executables"] = [
            {
                "id": "nt.selftest_primitive",
                "kind": "primitive",
                "basis_refs": ["p.pure.kernel"],
                "evidence": "evidence.txt",
            }
        ]

    def derived_selftest_missing(manifest: dict[str, Any]) -> None:
        manifest["selftest"] = "cells/nope.selftest.json"

    def derived_selftest_cell_mismatch(fixture: dict[str, Any]) -> None:
        fixture["cell"] = "nt.somebody_else"

    def derived_selftest_empty_cases(fixture: dict[str, Any]) -> None:
        fixture["cases"] = []

    checks = [
        _selftest_case("missing-cell", "必须恰为 16 格", mutate_square=missing_cell),
        _selftest_case("duplicate-coord", "坐标重复", mutate_square=duplicate_coord),
        _selftest_case("duplicate-provides", "provides 重复", mutate_square=duplicate_provides),
        _selftest_case("unknown-require", "requires 悬空端口", mutate_square=unknown_require),
        _selftest_case("cycle", "依赖图有环", mutate_square=cycle),
        _selftest_case("orphan-root", "孤儿根", mutate_square=orphan_root),
        _selftest_case("diagonal-via", "不在", mutate_square=diagonal_via),
        _selftest_case("derived-with-legacy", "不得保留 legacy", mutate_square=derived_with_legacy),
        _selftest_case(
            "legacy-baseline-missing",
            "legacy_cell_ids 与当前集合不一致",
            mutate_baseline=legacy_baseline_missing,
        ),
        _selftest_case("missing-executable", "executables 至少 1 项", mutate_square=missing_executable),
        _selftest_case("missing-verifier", "verifiers 至少 1 项", mutate_square=missing_verifier),
        _selftest_case("hop-budget", "跳数超预算", mutate_square=hop_budget),
        _selftest_case("derived-unknown-basis", "不在有限基中", mutate_square=derived_unknown_basis),
        # 落格凭据判据（2026-10-20 补强）
        _selftest_case(
            "derived-recipe-field-missing",
            "必须声明 recipe",
            mutate_square=derived_no_recipe_field,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-manifest-missing",
            "中不存在",
            mutate_square=derived_recipe_missing,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-port-mismatch",
            "逐字不一致",
            mutate_manifest=derived_port_mismatch,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-rowcol-mismatch",
            "的 row/col",
            mutate_manifest=derived_rowcol_mismatch,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-not-pure",
            "term 必须是 p.pure.kernel",
            mutate_manifest=derived_not_pure,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-trust-mismatch",
            "trust 必须是 first-party",
            mutate_manifest=derived_trust_mismatch,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-fallback-mismatch",
            "fallback 必须是 deny",
            mutate_manifest=derived_fallback_mismatch,
            derived_base=True,
        ),
        _selftest_case(
            "derived-recipe-requires-not-empty",
            "不得声明 requires",
            mutate_manifest=derived_requires_not_empty,
            derived_base=True,
        ),
        _selftest_case(
            "derived-basis-refs-mismatch",
            "basis_refs",
            mutate_square=derived_basis_refs_mismatch,
            derived_base=True,
        ),
        _selftest_case(
            "derived-only-primitive",
            "至少需要 1 个 kind=recipe",
            mutate_square=derived_only_primitive,
            derived_base=True,
        ),
        _selftest_case(
            "derived-selftest-file-missing",
            "selftest 文件不存在",
            mutate_manifest=derived_selftest_missing,
            derived_base=True,
        ),
        _selftest_case(
            "derived-selftest-cell-mismatch",
            "夹具 cell 字段",
            mutate_fixture=derived_selftest_cell_mismatch,
            derived_base=True,
        ),
        _selftest_case(
            "derived-selftest-empty-cases",
            "cases 必须是非空数组",
            mutate_fixture=derived_selftest_empty_cases,
            derived_base=True,
        ),
    ]
    if all(checks):
        print(
            f"[selftest] PASS: {len(checks)} dead fixtures red, "
            "2 alive green (legacy + derived)"
        )
        return 0
    print("[selftest] FAIL: 至少一个夹具判错（门自身不可信）")
    return 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="能力幻方闭合门（16 格/无环/无孤儿/对角线）")
    parser.add_argument("--square", default=str(DEFAULT_SQUARE), help="幻方数据 JSON")
    parser.add_argument("--baseline", default=str(DEFAULT_BASELINE), help="幻方棘轮基线 JSON")
    parser.add_argument("--basis", default=str(DEFAULT_BASIS), help="有限基 JSON")
    parser.add_argument(
        "--cells-dir",
        default=str(DEFAULT_CELLS),
        help="CellManifest 目录（derived 格的落格凭据在这里核）",
    )
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--strict", action="store_true", help="违规 exit 1（默认）")
    group.add_argument("--advisory", action="store_true", help="只报不拦，exit 0")
    parser.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    parser.add_argument("--selftest", action="store_true", help="合成死/活夹具自证")
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    report = run_validation(
        Path(args.square),
        Path(args.baseline),
        Path(args.basis),
        ROOT,
        cells_dir=Path(args.cells_dir),
    )
    failures = report["failures"]
    if args.json:
        print(json.dumps({"ok": not failures, **report}, ensure_ascii=False, indent=2))
    else:
        print(
            "[square] "
            f"cells={report['cells']} derived={report['derived']} legacy={report['legacy']} "
            f"edges={report['edges']} max_hop={report['max_hop']} "
            f"diagonals={report['diagonals']}"
        )
        if failures:
            print(f"[square] FAIL ({len(failures)})")
            for failure in failures:
                print(f"  - {failure}")
        else:
            print("[square] PASS: 16 格坐标/契约/无环/无孤儿/对角线/跳数/baseline 全部闭合")
            if report["derived"] == 0:
                print(
                    "[square] NOTE: derived=0，16 格仍为 legacy；"
                    "新增 legacy 会红，迁移 recipe 须显式更新 baseline"
                )

    if failures and not args.advisory:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
