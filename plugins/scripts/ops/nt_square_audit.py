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
4b. **落格凭据必须真实存在**（2026-10-20 补强 / 2026-10-21 按 v2 修订）：
    `status=derived`/`hybrid` 的格必须至少 1 个 `kind=recipe` 的可执行项，
    且该可执行项用 `recipe` 字段指向 `config/cell-manifests/` 里**真实存在**的
    CellManifest，并满足：`row`/`col` 与该格一致、`kind=recipe`、
    `term=p.pure.kernel`（纯）、`trust=first-party`、`fallback=deny`、
    `requires` 为空、`basis_refs` 与清单一致、
    且清单的 `selftest` 夹具文件存在且 `cell` 字段对得上。
    ⇒ 修掉了一个真实门洞：**改动前**只要把某格改成 `derived` 并随手写一个
    `kind=recipe` 条目（甚至 id 完全是编的），门就会报 `derived=1` 并 PASS
    （实测 exit 0）——「derived 计数」当时是**不可证伪**的。现在必须拿得出
    一份纯、可执行的 recipe 清单当凭据。
    v2 修订：清单的 `provides`（**实例端口**）**不再**要求与格的 `provides`
    （**契约端口**）逐字相同（那正是两套命名空间混用的病根）；两者的桥是
    清单的 `implements: {contract, slice}`（见下方 schema v2 一节）。
4c. **legacy 可执行项必须被切片认领**（2026-10-21 补强 ⇒ 关掉已知缺口）：
    `status=derived`/`hybrid` 的格，**每个** `kind=legacy` 的可执行项必须被
    **恰好一条** `coverage` 的 `legacy` 条目认领（**反向**对账，与已有的
    「每个 recipe 可执行项被恰好一条 coverage 认领」对称）。
    未被认领 ⇒ 判红（这块能力**不在覆盖分区里** ⇒ 谎报覆盖度）；
    被两条认领 ⇒ 判红（一个 legacy 后端被当成两个切片的凭据）。
    ⇒ 依据：ADR §4.8 裁决二只规定了**正向**分区（「每个切片恰好出现一次」），
    **刻意没规定反向** ⇒ 留了一个真实入口（实测：`p_g` 的 `nt_jailbreak_detect`
    就掉在那个洞里：它挂在格上却不被任何切片认领 ⇒ 这一块能力不在分区里，
    而门照样绿）。补上反向判据后，「格挂了 legacy 却不写进分区」这条路被关掉。
5. **无环**：provider → consumer 依赖图不得有环。
6. **无孤儿**：恰好一个根（`p_q`），且 16 格都能从根到达、都能到达某个 sink。
7. **对角线可解析**：两条 ADR 指定的端到端链必须存在，且每条 `via` 端口
   同时出现在 source.provides 与 target.requires 中。
8. **跳数预算**：根到任意格的最短路径 ≤ 8 跳。
9. **状态棘轮**：cell 集合、legacy 集合、derived 集合、**hybrid 集合**必须与
   baseline 逐项一致；新增 legacy cell 或回退 derived → legacy 都判红，必须显式
   更新 baseline。

## schema v2（2026-10-21 裁决，ADR §4.8）

**两套命名空间**（ADR §4.8 裁决一）：

- **契约端口**（16 族）：幻方格对系统其余部分承诺的契约，由幻方台账**唯一定义**
  ⇒ 格侧 `provides` 是它，`contract.slices[].id` 是它的具名切片。
- **实例端口**（`field.match.v1` 等）：一次实现的能力标签，运行期按 pipeline 动词
  集合派生 ⇒ recipe 清单侧 `provides` 是它。
- ⇒ **两者不得混用**：recipe 清单的 `provides` **不再**要求与格的 `provides` 逐字相同；
  两者的桥是清单新增字段 `implements: {contract, slice}`（ADR §6.1）。

**格状态三档**（ADR §4.8 裁决二）：

- `legacy`：全 legacy 后端；不要求 `contract`/`coverage`（现状保持）。
- `hybrid`：部分切片被 recipe 覆盖，其余由**列明的** legacy 可执行项承担。
- `derived`：**全部** recipeable 切片被 recipe 覆盖，且**不留** legacy 可执行项。

**投影 = 格级 `coverage`：一个覆盖「分区」**（ADR §4.2 不变量 11）：

- `contract.slices` 的**每一个**切片必须在 `coverage` 里**恰好出现一次** ——
  要么被某条 recipe 覆盖（`{"slice":…, "recipe": "<清单 id>"}`），
  要么由保留下来的 legacy 后端承担（`{"slice":…, "legacy": "<legacy 可执行项 id>"}`）。
- ⇒ **不允许有切片被遗忘**（遗忘 = 谎报覆盖度）⇒ 漏覆盖 / 重复认领都判红。
- `recipe` 条目：清单必须**真实存在**，且其 `implements` **逐字**等于
  `{"contract": <格 provides[0]>, "slice": <slice id>}`（投影逐字可核）。
- `legacy` 条目：其 id 必须是本格 `executables` 里 `kind=legacy` 的某一项。
- ⇒ **反向对账同样强制**（2026-10-21 补强）：`derived`/`hybrid` 格里每个
  `kind=legacy` 可执行项必须被**恰好一条** coverage 的 `legacy` 条目认领
  （未认领 ⇒ 判红：那块能力不在分区里 = 谎报覆盖度；被两条认领 ⇒ 判红：
  一个 legacy 后端被当成两个切片的凭据）。

## 刻意不查什么

- 不执行 backend / selftest / health。静态门只能证明「声明存在 + 端口闭合」，
  不能证明运行时健康；运行证明由 `check_capability_liveness.py` 与 cell runtime 负责。
- 不判断「recipe 真的实现了该端口的**语义**契约」——那是**语义**判据，静态门
  判不了；本门能判的是**结构对账**（`implements` 逐字对得上 + 纯 + 坐标一致 +
  清单/夹具真实存在）。语义对账靠 recipe 自己的 selftest 夹具 + Rust 单测
  （`nt_data_cell::tests`）承担 ⇒ 「投影对得上」≠「语义也对得上」，后者仍
  需人/复核方读实现。
- 不计算 §4.2 的 `S(cell)` 加权闭合分；本门只做 §7.2 的结构判据。
- 不把 legacy 后端伪装成 derived/hybrid：门会如实打印 `derived=0 hybrid=1
  legacy=15`，并以 baseline 锁定；新增 legacy 会红，迁移到 recipe 后必须显式
  更新 baseline（`legacy_cell_ids` / `derived_cell_ids` / `hybrid_cell_ids`）才能继续。
- **不判 legacy 后端**内部**的部分覆盖**：反向对账只到**可执行项**这一层
  （`kind=legacy` 的 id）—— 一个 legacy 可执行项内部若还含**未被任何切片
  认领**的能力（如 `crates/nt-jailbreak-detect` 里的 `spotlight` /
  `harden_with_tool_rule` / `SessionAccumulator`），门**判不出来**
  （判据粒度 = 可执行项粒度）。⇒ 这仍是**已知缺口**，不是通过判据。
- **不强制 `kind=primitive` 的可执行项被认领**：反向对账只覆盖
  `kind=legacy`（`kind=primitive` 至今没有运行期 ⇒ 不能作落格凭据，
  但它也不被要求出现在分区里）。

## 用法

    python3 plugins/scripts/ops/nt_square_audit.py --strict
    python3 plugins/scripts/ops/nt_square_audit.py --advisory
    python3 plugins/scripts/ops/nt_square_audit.py --json
    python3 plugins/scripts/ops/nt_square_audit.py --selftest

`--selftest` 在临时目录内构造合成幻方，逐类注入死因；活夹具必须绿（三个：
**全 legacy** + **一格 hybrid（3 切片 + 完整 coverage + 真实 recipe 清单 + 2 个
legacy 承担者 ⇒ 与真实台账 P-G 同构）** +
**一格 derived（全部切片被 recipe 覆盖、无 legacy）**）。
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

SQUARE_SCHEMA = "nt.square/v2"
BASELINE_SCHEMA = "nt.square-baseline/v2"

ROWS = ["P", "K", "A", "E"]
COLS = ["Q", "T", "V", "G"]
# 格状态三档（ADR §4.8 裁决二）：`derived` 仍是合法状态。
STATUSES = {"legacy", "derived", "hybrid"}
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
    """`status=derived`/`hybrid` 的格：**落格凭据必须真实存在且逐字对得上**。

    判据（派生自 ADR §4.8「端口双命名空间」+ §6.1 CellManifest 最小字段）：

    1. 至少 1 个 `kind=recipe` 的可执行项（`kind=primitive` 至今没有运行期
       ⇒ 不能作落格凭据：导出 ≠ 接入）；
    2. 该可执行项用 `recipe` 字段指向 `config/cell-manifests/` 里**真实存在**的
       CellManifest；
    3. 清单的 `provides` 是**实例端口**（运行期按动词派生）⇒ 只要求**非空字符串
       数组**；**不再**要求与格的 `provides`（契约端口）逐字相同 —— 两套命名空间
       各司其职（ADR §4.8 裁决一）；两者的桥是清单的 `implements`（见
       `_check_coverage_recipe`）；
    4. 清单的 `row`/`col` 与该格一致；
    5. 清单是**纯** recipe：`kind=recipe`、`term=p.pure.kernel`、
       `trust=first-party`、`fallback=deny`、`requires` 为空；
    6. 可执行项的 `basis_refs` 与清单的 `basis_refs` 集合一致；
    7. 清单的 `selftest` 夹具文件存在、`cell` 字段对得上、`cases` 非空。

    缺任一条 ⇒ 判红：**「derived/hybrid」必须是可证伪的事实，不是台账上的一个词。**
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
            f"{label}: status=derived/hybrid 至少需要 1 个 kind=recipe 的可执行项"
            "（primitive 尚无运行期 ⇒ 不能作落格凭据）",
        )
        return
    if not manifests:
        _fail(
            failures,
            f"{label}: 无法核实落格凭据：CellManifest 目录 {cells_dir} 不可读"
            "（derived/hybrid 格必须指向真实存在的清单）",
        )
        return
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
        if not _str_list(manifest_provides) or not manifest_provides:
            _fail(
                failures,
                f"{elabel}: recipe {recipe_id!r} 的 provides（实例端口）"
                f"{manifest_provides!r} 必须是非空字符串数组"
                f"（清单：{manifest_paths.get(recipe_id)}）",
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


def _check_contract_slices(
    label: str,
    cell: dict[str, Any],
    failures: list[str],
) -> tuple[dict[str, dict[str, Any]], list[str]]:
    """契约必须**可切**：`contract.slices` 非空，每片带 `id`/`input`/`output`/
    `recipeable`，`recipeable` 是**布尔**，`id` 唯一（ADR §4.8 裁决二）。

    返回 `(slice id → slice, slice id 列表)`；切片本身坏掉时该片不入表 ⇒
    后续分区检查会同时报「漏覆盖」，两处失败都指向同一个病根。
    """
    contract = cell.get("contract")
    if not isinstance(contract, dict):
        _fail(
            failures,
            f"{label}: status=derived/hybrid 必须声明 contract"
            "（object，含 slices；契约此前没有内容 ⇒ 「实现了吗」不可判）",
        )
        return {}, []
    raw = contract.get("slices")
    if not isinstance(raw, list) or not raw:
        _fail(
            failures,
            f"{label}: contract.slices 必须是非空数组（契约必须可切）",
        )
        return {}, []
    by_id: dict[str, dict[str, Any]] = {}
    order: list[str] = []
    for i, sl in enumerate(raw):
        slabel = f"{label}.contract.slices[{i}]"
        if not isinstance(sl, dict):
            _fail(failures, f"{slabel} 必须是 object")
            continue
        sid = sl.get("id")
        if not _nonempty_str(sid):
            _fail(failures, f"{slabel}.id 必填且非空（切片必须具名）")
            continue
        for field in ("input", "output"):
            if not _nonempty_str(sl.get(field)):
                _fail(
                    failures,
                    f"{slabel}.{field} 必填且非空"
                    "（切片契约串必须能核；差异不许含糊成「等价」）",
                )
        # ADR 开放问题 4 裁决（2026-10-21）：契约一律 `Any -> Any`；切片里那些
        # 有类型外观的名字（`MatchVerdict { match: bool }` 之类）只是**意图描述**，
        # 不是类型承诺 ⇒ 必须显式声明 `contract_kind`，否则就是「用一个类型形状骗人」。
        kind = sl.get("contract_kind")
        if kind != "any":
            _fail(
                failures,
                f"{slabel}.contract_kind 必须是 \"any\"，实得 {kind!r}"
                "（契约一律 Any -> Any；有类型外观的名字只是意图描述，"
                "必须显式声明 contract_kind 以免被读成类型承诺）",
            )
        if not isinstance(sl.get("recipeable"), bool):
            _fail(
                failures,
                f"{slabel}.recipeable 必须是布尔（true/false），"
                f"实得 {sl.get('recipeable')!r}",
            )
        if sid in by_id:
            _fail(failures, f"{label}: slice id 重复: {sid!r}")
            continue
        by_id[sid] = sl
        order.append(sid)
    return by_id, order


def _check_coverage_recipe(
    elabel: str,
    cell: dict[str, Any],
    slice_id: str,
    recipe_id: str,
    contract_port: str | None,
    manifests: dict[str, dict[str, Any]],
    manifest_paths: dict[str, Path],
    cells_dir: Path,
    failures: list[str],
) -> None:
    """`coverage` 的 `recipe` 条目：清单必须**真实存在**且 `implements` **逐字**对得上。

    判据（ADR §6.1「新增可选字段 `implements`」+ §4.8 裁决二）：

    1. 清单在 `config/cell-manifests/` 里**真实存在**（不存在 ⇒ 判红）；
    2. 清单的 `implements` **逐字**等于 `{"contract": <格 provides[0]>, "slice": <slice id>}`
       —— 契约端口与切片 id 都在**契约侧**，逐字可核；
    3. 清单的 `provides`（**实例端口**）是非空字符串数组（另一套命名空间，
       不与契约端口逐字比较）；
    4. 该清单必须在本格 `executables` 里被声明为 `kind=recipe`（coverage 与
       可执行项是同一事实的两个视图 ⇒ 必须对账）。
    5. **清单的 `contract` 必须与该切片的 `contract` 逐字相同**（input/output 两段）——
       「切片承诺的契约」与「实现声明的契约」是同一个事实的**两个视图**；
       不一致 ⇒ 切片在**承诺实现没有实现的东西**（2026-10-21 实测事故：
       台账写了 `max_length: Number` 入参 / `admitted: bool` 出参，而实现只有
       `{text}` 入 / `{match: bool}` 出 ⇒ 台账比实现承诺得多 = **谎报覆盖度**）。
    """
    manifest = manifests.get(recipe_id)
    if manifest is None:
        _fail(
            failures,
            f"{elabel}: recipe {recipe_id!r} 在 {cells_dir} 中不存在"
            "（覆盖凭据必须真实存在）",
        )
        return
    # ⑤ 契约逐字对账（切片 ↔ 清单）。
    slices = cell.get("contract")
    slices = slices.get("slices") if isinstance(slices, dict) else None
    slice_obj = None
    if isinstance(slices, list):
        for sl in slices:
            if isinstance(sl, dict) and sl.get("id") == slice_id:
                slice_obj = sl
                break
    if slice_obj is not None:
        manifest_contract = manifest.get("contract")
        manifest_contract = manifest_contract if isinstance(manifest_contract, dict) else {}
        for field in ("input", "output"):
            want = slice_obj.get(field)
            got = manifest_contract.get(field)
            if want != got:
                _fail(
                    failures,
                    f"{elabel}: recipe {recipe_id!r} 的 contract.{field} {got!r} "
                    f"与切片 {slice_id!r} 的 {field} {want!r} 逐字不符"
                    "（切片承诺的契约必须等于实现声明的契约 = 不得承诺没实现的东西）",
                )
    expected = {"contract": contract_port, "slice": slice_id}
    actual = manifest.get("implements")
    if actual != expected:
        _fail(
            failures,
            f"{elabel}: recipe {recipe_id!r} 的 implements {actual!r} "
            f"与期望 {expected!r} 逐字不符（投影必须逐字可核；"
            f"清单：{manifest_paths.get(recipe_id)}）",
        )
    manifest_provides = manifest.get("provides")
    if not _str_list(manifest_provides) or not manifest_provides:
        _fail(
            failures,
            f"{elabel}: recipe {recipe_id!r} 的 provides（实例端口）"
            f"{manifest_provides!r} 必须是非空字符串数组",
        )
    executables = cell.get("executables")
    executables = executables if isinstance(executables, list) else []
    declared = any(
        isinstance(e, dict)
        and e.get("kind") == "recipe"
        and e.get("recipe") == recipe_id
        for e in executables
    )
    if not declared:
        _fail(
            failures,
            f"{elabel}: recipe {recipe_id!r} 未在本格 executables 中声明为 "
            "kind=recipe（coverage 与可执行项必须对账）",
        )


def _check_coverage_partition(
    label: str,
    cell: dict[str, Any],
    slice_ids: list[str],
    manifests: dict[str, dict[str, Any]],
    manifest_paths: dict[str, Path],
    cells_dir: Path,
    failures: list[str],
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """**投影 = 格级 `coverage`：一个覆盖「分区」**（ADR §4.2 不变量 11）。

    判据：

    1. `coverage` 是数组；每条是 object，带 `slice`（必须是已声明的切片）；
    2. 每条 entry **二选一**：`recipe` 或 `legacy`（不能都写、都不能不写）；
    3. **每一个**切片在 `coverage` 里**恰好出现一次**（漏覆盖 = 谎报覆盖度；
       重复认领 = 一个切片被两个实现同时声称）；
    4. `recipe` 条目 ⇒ 清单真实存在 + `implements` 逐字对得上（见
       `_check_coverage_recipe`）；
    5. `legacy` 条目 ⇒ 其 id 必须是本格 `executables` 里 `kind=legacy` 的某一项。

    返回 `(recipe 条目, legacy 条目)`，供状态语义检查使用。
    """
    coverage = cell.get("coverage")
    if not isinstance(coverage, list):
        _fail(
            failures,
            f"{label}: coverage 必须是数组（覆盖分区；缺它 = 谎报覆盖度）",
        )
        return [], []
    provides = cell.get("provides")
    contract_port = provides[0] if isinstance(provides, list) and provides else None
    executables = cell.get("executables")
    executables = executables if isinstance(executables, list) else []
    legacy_exec_ids = {
        e.get("id")
        for e in executables
        if isinstance(e, dict)
        and e.get("kind") == "legacy"
        and _nonempty_str(e.get("id"))
    }
    recipe_entries: list[dict[str, Any]] = []
    legacy_entries: list[dict[str, Any]] = []
    claimed: list[str] = []
    for i, entry in enumerate(coverage):
        elabel = f"{label}.coverage[{i}]"
        if not isinstance(entry, dict):
            _fail(failures, f"{elabel} 必须是 object")
            continue
        sid = entry.get("slice")
        if not _nonempty_str(sid):
            _fail(failures, f"{elabel}.slice 必填且非空（必须指名切片）")
            continue
        if sid not in slice_ids:
            _fail(
                failures,
                f"{elabel}.slice {sid!r} 不在 contract.slices 里"
                "（覆盖只能认领已声明的切片）",
            )
        claimed.append(sid)
        has_recipe = "recipe" in entry
        has_legacy = "legacy" in entry
        if has_recipe and has_legacy:
            _fail(
                failures,
                f"{elabel}: recipe 与 legacy 二选一（不能都写："
                "一个切片只能有一个承担者）",
            )
            continue
        if not has_recipe and not has_legacy:
            _fail(
                failures,
                f"{elabel}: 必须写 recipe 或 legacy（二选一，不能都不写："
                "漏写 = 该切片无人承担）",
            )
            continue
        if has_recipe:
            recipe_id = entry.get("recipe")
            if not _nonempty_str(recipe_id):
                _fail(failures, f"{elabel}.recipe 必填且非空（CellManifest 的 id）")
                continue
            recipe_entries.append(entry)
            _check_coverage_recipe(
                elabel,
                cell,
                sid,
                recipe_id,
                contract_port,
                manifests,
                manifest_paths,
                cells_dir,
                failures,
            )
        else:
            legacy_id = entry.get("legacy")
            if not _nonempty_str(legacy_id):
                _fail(failures, f"{elabel}.legacy 必填且非空（legacy 可执行项 id）")
                continue
            legacy_entries.append(entry)
            if legacy_id not in legacy_exec_ids:
                _fail(
                    failures,
                    f"{elabel}.legacy {legacy_id!r} 不是本格 executables 里 "
                    "kind=legacy 的可执行项（承担者必须真实存在）",
                )
    missing = [s for s in slice_ids if s not in claimed]
    if missing:
        _fail(
            failures,
            f"{label}: coverage 漏覆盖切片（谎报覆盖度）: {missing}",
        )
    dups = _dups(claimed)
    if dups:
        _fail(failures, f"{label}: coverage 重复认领切片: {dups}")
    return recipe_entries, legacy_entries


def _check_status_semantics(
    label: str,
    status: str,
    cell: dict[str, Any],
    slice_by_id: dict[str, dict[str, Any]],
    recipe_entries: list[dict[str, Any]],
    legacy_entries: list[dict[str, Any]],
    failures: list[str],
) -> None:
    """三档状态的语义（ADR §4.8 裁决二）：

    - `derived`：**全部** recipeable 切片被 recipe 覆盖 ∧ **不留** legacy 可执行项
      ∧ coverage 里**没有** legacy 条目；
    - `hybrid`：至少一个切片被 recipe 覆盖 ∧ 至少一个切片由 legacy 承担
      （**只做部分覆盖却写成 derived ⇒ 判红**）。
    """
    if status == "derived":
        if legacy_entries:
            _fail(
                failures,
                f"{label}: status=derived 的 coverage 里不得有 legacy 条目"
                "（derived = 全部由 recipe 覆盖）",
            )
        recipe_slices = {e.get("slice") for e in recipe_entries}
        for sid, sl in slice_by_id.items():
            if sl.get("recipeable") is True and sid not in recipe_slices:
                _fail(
                    failures,
                    f"{label}: status=derived 的 recipeable 切片 {sid!r} "
                    "未被 recipe 覆盖",
                )
            if sl.get("recipeable") is not True:
                _fail(
                    failures,
                    f"{label}: status=derived 的切片 {sid!r} 必须 recipeable=true"
                    "（不可 recipe 的切片需要 legacy 承担 ⇒ 那就不是 derived）",
                )
    elif status == "hybrid":
        if not recipe_entries:
            _fail(
                failures,
                f"{label}: status=hybrid 至少需要 1 个切片被 recipe 覆盖",
            )
        if not legacy_entries:
            _fail(
                failures,
                f"{label}: status=hybrid 至少需要 1 个切片由 legacy 承担",
            )


def _check_recipe_claim_ledger(
    label: str,
    cell: dict[str, Any],
    recipe_entries: list[dict[str, Any]],
    failures: list[str],
) -> None:
    """反向对账：每个 `kind=recipe` 可执行项必须被**恰好一条** coverage 条目认领。

    为什么必须反向也核：清单的 `implements` 只声明**一个** `slice` ⇒ 一个清单
    最多认领一个切片 ⇒ 「可执行项在册、coverage 不认领」= 实现存在但没人记账，
    「被两条认领」= 一个实现被当成两个切片的凭据。两种都判红。
    """
    executables = cell.get("executables")
    executables = executables if isinstance(executables, list) else []
    recipe_exec_ids = [
        e.get("recipe")
        for e in executables
        if isinstance(e, dict)
        and e.get("kind") == "recipe"
        and _nonempty_str(e.get("recipe"))
    ]
    claimed = [e.get("recipe") for e in recipe_entries]
    for recipe_id in recipe_exec_ids:
        count = claimed.count(recipe_id)
        if count == 0:
            _fail(
                failures,
                f"{label}: recipe 可执行项 {recipe_id!r} 未被任何 coverage 条目"
                "认领（落格凭据必须被某个切片认领）",
            )
        elif count > 1:
            _fail(
                failures,
                f"{label}: recipe 可执行项 {recipe_id!r} 被 {count} 条 coverage "
                "条目认领（一个清单只实现一个切片）",
            )


def _check_legacy_claim_ledger(
    label: str,
    cell: dict[str, Any],
    legacy_entries: list[dict[str, Any]],
    recipe_entries: list[dict[str, Any]],
    failures: list[str],
) -> None:
    """反向对账：每个 `kind=legacy` 可执行项必须被**恰好一条** coverage 条目认领。

    为什么必须反向也核（2026-10-21 补强 ⇒ 关掉已知缺口）：

    ADR §4.8 裁决二只规定了**正向**分区 ——「`contract.slices` 的**每一个**切片
    必须在 `coverage` 里**恰好出现一次**」。它**没有**规定反向：「本格的每个
    legacy 可执行项都必须被某个切片认领」。
    ⇒ 两个方向各漏一个 ⇒ 留了一条**谎报覆盖度**的入口：
    格可以挂一个 legacy 可执行项而**不把它写进分区** ⇒ 这一块能力**不在覆盖
    分区里**，而门照样绿。

    实测（2026-10-21）：真实台账 P-G 就落在这个洞里 ——
    `nt_jailbreak_detect`（legacy 可执行项）**未被任何切片认领** ⇒
    「破甲家族分类」这块能力不在分区里，而门当时是绿的（已知缺口，ADR §4.8
    实施记录 IX 诚实记着）。

    本判据与 [`_check_recipe_claim_ledger`] **对称**：

    - 未被认领 ⇒ 判红（这一块能力不在分区里）；
    - 被两条认领 ⇒ 判红（一个 legacy 后端被当成两个切片的凭据）。

    与 `_check_coverage_partition` 里已有的「legacy 条目必须指向本格
    `kind=legacy` 可执行项」合起来 ⇒ derived/hybrid 格的 legacy 可执行项与
    coverage 的 legacy 条目构成**一一对应**（不多不少）。
    """
    executables = cell.get("executables")
    executables = executables if isinstance(executables, list) else []
    legacy_exec_ids = [
        e.get("id")
        for e in executables
        if isinstance(e, dict)
        and e.get("kind") == "legacy"
        and _nonempty_str(e.get("id"))
    ]
    claimed = [e.get("legacy") for e in legacy_entries]
    # 2026-10-21（主代理整合）：**被 recipe 取代**的 legacy 后端也算「已记账」。
    #
    # 为什么需要第三种账目（supersedes）：K-G 落 hybrid 后，
    # `nt_hook_rules` 的职责（逐事件规则求值）**已由 recipe 覆盖** ⇒ 它
    # 不再「承担某个切片」，但它**仍是本格的 legacy 可执行项**（真实在跑的那份实现）
    # ⇒ 若只允许 `legacy` 条目认领，它就会被判红 ⇒ 于是被迫**谎报**（把已被取代的
    # 后端说成还在承担某切片）。
    # ⇒ 三种账目互斥且各司其职：
    #   `legacy`  = 仍在承担该切片；`recipe` = 由 recipe 覆盖；
    #   `supersedes` = 该 legacy 后端的职责**已被这条 recipe 取代**（记账，不是承担）。
    superseded = [e.get("supersedes") for e in recipe_entries if _nonempty_str(e.get("supersedes"))]
    for legacy_id in legacy_exec_ids:
        count = claimed.count(legacy_id) + superseded.count(legacy_id)
        if count == 0:
            _fail(
                failures,
                f"{label}: legacy 可执行项 {legacy_id!r} 未被任何 coverage 条目"
                "认领（这一块能力不在覆盖分区里 = 谎报覆盖度）",
            )
        elif count > 1:
            _fail(
                failures,
                f"{label}: legacy 可执行项 {legacy_id!r} 被 {count} 条 coverage "
                "条目认领（一个 legacy 后端只能承担一个切片）",
            )
    # `supersedes` 指向的必须是本格**真实存在**的 legacy 可执行项（不许凭空虚记）。
    legacy_exec_set = {e for e in legacy_exec_ids if _nonempty_str(e)}
    for entry in recipe_entries:
        target = entry.get("supersedes")
        if _nonempty_str(target) and target not in legacy_exec_set:
            _fail(
                failures,
                f"{label}: coverage 的 supersedes 指向 {target!r}，"
                "但它不是本格的 kind=legacy 可执行项（记账必须指向真实后端）",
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
        "hybrid": 0,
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
    hybrid_ids: list[str] = []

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
        elif status == "derived":
            derived_ids.append(cid)
        else:
            hybrid_ids.append(cid)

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
        if status in {"derived", "hybrid"}:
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
            # schema v2：契约切片 + 覆盖分区（ADR §4.2 不变量 11 / §4.8 裁决二）。
            slice_by_id, slice_ids = _check_contract_slices(label, cell, failures)
            recipe_entries, legacy_entries = _check_coverage_partition(
                label,
                cell,
                slice_ids,
                manifests if manifests is not None else {},
                manifest_paths if manifest_paths is not None else {},
                cells_dir if cells_dir is not None else DEFAULT_CELLS,
                failures,
            )
            _check_status_semantics(
                label,
                status,
                cell,
                slice_by_id,
                recipe_entries,
                legacy_entries,
                failures,
            )
            _check_recipe_claim_ledger(label, cell, recipe_entries, failures)
            # 反向对账（2026-10-21 补强）：每个 legacy 可执行项也必须被
            # **恰好一条** coverage 条目认领 ⇒ 关掉「格挂了 legacy 却不写进
            # 分区 = 谎报覆盖度」这个已知缺口。
            _check_legacy_claim_ledger(
                label, cell, legacy_entries, recipe_entries, failures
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
            ("hybrid_cell_ids", hybrid_ids),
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
    summary["hybrid"] = len(hybrid_ids)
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
            "hybrid": 0,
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
        "hybrid_cell_ids": [],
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
#
# **两套命名空间**（ADR §4.8 裁决一）：
#   - 清单 `provides` = **实例端口**（运行期按动词集合派生）⇒ 这里写
#     `guard.length.v1`，**故意不等于**契约端口 `perception.guard.v1`；
#   - 契约端口 + 切片 id 由清单的 `implements` 引用（ADR §6.1）。
# ⇒ 活夹具证明「hybrid / derived 格 + 真实纯 recipe」是**能**绿的（门不是恒红）。
FIXTURE_RECIPE_ID = "nt.selftest_guard"
FIXTURE_RECIPE_SELFTEST = "cells/nt.selftest_guard.selftest.json"
# 契约端口（= 幻方 P-G 的 provides）与具名切片（ADR §4.8 裁决四的落法）。
FIXTURE_CONTRACT_PORT = FIXTURE_GRAPH["p_g"][1]
FIXTURE_INSTANCE_PORT = "guard.length.v1"
FIXTURE_SLICE_RECIPE = "input_length_admission"
FIXTURE_SLICE_LEGACY = "content_security"
# 第二个 legacy 承担者（与真实台账 P-G 同构：2 个 legacy 可执行项各认领一片）。
FIXTURE_SLICE_LEGACY_2 = "jailbreak_family_classification"
FIXTURE_LEGACY_EXEC = "p_g.legacy"
FIXTURE_LEGACY_EXEC_2 = "p_g.legacy.jailbreak"
# 契约切片的形状：**差异写进契约串**（不许含糊成「等价」）。
FIXTURE_SLICES: list[dict[str, Any]] = [
    {
        "id": FIXTURE_SLICE_RECIPE,
        "input": "InputAdmission { text: String, max_length: Number }",
        "output": "AdmissionVerdict { admitted: bool }",
        "recipeable": True,
        "contract_kind": "any",
    },
    {
        "id": FIXTURE_SLICE_LEGACY,
        "input": "SecurityInput { text: String }",
        "output": "InputValidationResult { violations: List<Violation> }",
        "recipeable": False,
        "contract_kind": "any",
    },
    {
        "id": FIXTURE_SLICE_LEGACY_2,
        "input": "&str (untrusted text) - scan(input: &str)",
        "output": "ScanReport { hits: Vec<Hit>, families: Vec<Family> }",
        "recipeable": False,
        "contract_kind": "any",
    },
]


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
        # 实例端口（≠ 契约端口：两套命名空间）。
        "provides": [FIXTURE_INSTANCE_PORT],
        "requires": [],
        "contract": {
            "input": FIXTURE_SLICES[0]["input"],
            "output": FIXTURE_SLICES[0]["output"],
        },
        # 契约端口 + 切片（逐字可核的桥）。
        "implements": {"contract": FIXTURE_CONTRACT_PORT, "slice": FIXTURE_SLICE_RECIPE},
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


def _fixture_p_g(square: dict[str, Any]) -> dict[str, Any]:
    for cell in square["cells"]:
        if cell["id"] == "p_g":
            return cell
    raise AssertionError("fixture square 缺 p_g")


def _fixture_derived_square() -> dict[str, Any]:
    """把 P-G 改成 derived（全部切片被 recipe 覆盖、无 legacy）⇒ 活夹具之三。"""
    square = _fixture_square()
    cell = _fixture_p_g(square)
    cell["status"] = "derived"
    cell.pop("migration_target", None)
    cell["contract"] = {"slices": [copy.deepcopy(FIXTURE_SLICES[0])]}
    cell["coverage"] = [{"slice": FIXTURE_SLICE_RECIPE, "recipe": FIXTURE_RECIPE_ID}]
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


def _fixture_hybrid_square() -> dict[str, Any]:
    """把 P-G 改成 hybrid（切片 + 完整 coverage + 真实 recipe 清单）⇒ 活夹具之二。

    形状与**真实台账 P-G 同构**：3 个切片（1 recipe 承担 + 2 个 legacy 承担）
    + 2 个 legacy 可执行项 ⇒ 新的反向对账判据在这条路径上**可满足**。
    """
    square = _fixture_square()
    cell = _fixture_p_g(square)
    cell["status"] = "hybrid"
    cell["contract"] = {"slices": copy.deepcopy(FIXTURE_SLICES)}
    cell["coverage"] = [
        {"slice": FIXTURE_SLICE_RECIPE, "recipe": FIXTURE_RECIPE_ID},
        {"slice": FIXTURE_SLICE_LEGACY, "legacy": FIXTURE_LEGACY_EXEC},
        {"slice": FIXTURE_SLICE_LEGACY_2, "legacy": FIXTURE_LEGACY_EXEC_2},
    ]
    cell["executables"] = [
        {
            "id": FIXTURE_LEGACY_EXEC,
            "kind": "legacy",
            "backend": "fixture::p_g",
            "evidence": "evidence.txt",
        },
        {
            "id": FIXTURE_LEGACY_EXEC_2,
            "kind": "legacy",
            "backend": "fixture::p_g.jailbreak",
            "evidence": "evidence.txt",
        },
        {
            "id": FIXTURE_RECIPE_ID,
            "kind": "recipe",
            "recipe": FIXTURE_RECIPE_ID,
            "basis_refs": ["p.pure.kernel"],
            "evidence": "cells/nt.selftest_guard.json",
        },
    ]
    cell["verifiers"] = [
        {
            "id": "p_g.legacy.selftest",
            "kind": "legacy",
            "evidence": "evidence.txt",
        },
        {
            "id": f"{FIXTURE_RECIPE_ID}.selftest",
            "kind": "recipe",
            "evidence": FIXTURE_RECIPE_SELFTEST,
        },
    ]
    return square


def _fixture_derived_baseline() -> dict[str, Any]:
    baseline = _fixture_baseline()
    baseline["legacy_cell_ids"] = [cid for cid in baseline["legacy_cell_ids"] if cid != "p_g"]
    baseline["derived_cell_ids"] = ["p_g"]
    return baseline


def _fixture_hybrid_baseline() -> dict[str, Any]:
    baseline = _fixture_baseline()
    baseline["legacy_cell_ids"] = [cid for cid in baseline["legacy_cell_ids"] if cid != "p_g"]
    baseline["hybrid_cell_ids"] = ["p_g"]
    return baseline


def _fixture_base(
    kind: str,
) -> tuple[
    dict[str, Any],
    dict[str, Any],
    dict[str, dict[str, Any]],
    dict[str, dict[str, Any]],
]:
    """夹具基线：`legacy`（全 legacy）/ `hybrid` / `derived`。

    返回 `(square, baseline, manifests, selftest 夹具)`；`manifests` 里的清单
    **写进临时目录**（不入库）⇒ 活夹具能证明新判据**可满足**（门不是恒红）。
    """
    if kind == "derived":
        return (
            _fixture_derived_square(),
            _fixture_derived_baseline(),
            {FIXTURE_RECIPE_ID: _fixture_recipe_manifest()},
            {"nt.selftest_guard.selftest.json": _fixture_recipe_selftest()},
        )
    if kind == "hybrid":
        return (
            _fixture_hybrid_square(),
            _fixture_hybrid_baseline(),
            {FIXTURE_RECIPE_ID: _fixture_recipe_manifest()},
            {"nt.selftest_guard.selftest.json": _fixture_recipe_selftest()},
        )
    return (_fixture_square(), _fixture_baseline(), {}, {})


def _selftest_case(
    name: str,
    expect: str,
    mutate_square: Callable[[dict[str, Any]], None] | None = None,
    mutate_baseline: Callable[[dict[str, Any]], None] | None = None,
    mutate_basis: Callable[[dict[str, Any]], None] | None = None,
    mutate_manifest: Callable[[dict[str, Any]], None] | None = None,
    mutate_fixture: Callable[[dict[str, Any]], None] | None = None,
    base: str = "legacy",
) -> bool:
    with tempfile.TemporaryDirectory(prefix="nt_square_selftest_") as tmp:
        root = Path(tmp)
        square, baseline, manifests, fixtures = _fixture_base(base)
        square = copy.deepcopy(square)
        baseline = copy.deepcopy(baseline)
        manifests = copy.deepcopy(manifests)
        fixtures = copy.deepcopy(fixtures)
        basis = copy.deepcopy(_fixture_basis())
        if mutate_square:
            mutate_square(square)
        if mutate_baseline:
            mutate_baseline(baseline)
        if mutate_basis:
            mutate_basis(basis)
        if mutate_manifest and manifests:
            mutate_manifest(manifests[FIXTURE_RECIPE_ID])
        if mutate_fixture and fixtures:
            mutate_fixture(fixtures["nt.selftest_guard.selftest.json"])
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

    # 活夹具之二：**hybrid 格 + 完整 coverage 分区 + 真实纯 recipe 清单**必须绿
    # （证明 schema v2 的判据**可满足** ⇒ 门不是恒红；也证明「hybrid」这条路径存在）。
    with tempfile.TemporaryDirectory(prefix="nt_square_selftest_hybrid_") as tmp:
        root = Path(tmp)
        square, baseline, manifests, fixtures = _fixture_base("hybrid")
        square_path, baseline_path, basis_path = _write_fixture(
            root, square, baseline, _fixture_basis(), manifests, fixtures
        )
        report = run_validation(
            square_path, baseline_path, basis_path, root, cells_dir=root / "cells"
        )
        if report["failures"]:
            print("[selftest] alive-hybrid: ⛔ RED (expected GREEN)")
            for failure in report["failures"]:
                print(f"    - {failure}")
            return 1
        print("[selftest] alive-hybrid: GREEN (expected)")

    # 活夹具之三：**derived 格（全部切片被 recipe 覆盖、无 legacy）**必须绿
    # （证明「derived」这条路径真的存在，且 derived 不要求「格 provides == 清单 provides」）。
    with tempfile.TemporaryDirectory(prefix="nt_square_selftest_derived_") as tmp:
        root = Path(tmp)
        square, baseline, manifests, fixtures = _fixture_base("derived")
        square_path, baseline_path, basis_path = _write_fixture(
            root, square, baseline, _fixture_basis(), manifests, fixtures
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

    # ── ADR 开放问题 4 裁决的判据（契约一律 Any -> Any）─────────────────
    def slice_contract_kind_missing(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["contract"]["slices"][0].pop("contract_kind", None)

    def slice_contract_kind_typed(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["contract"]["slices"][0]["contract_kind"] = "typed"

    # ── 落格凭据（derived cell）判据的死夹具 ──────────────────────────
    def derived_no_recipe_field(square: dict[str, Any]) -> None:
        cell = next(c for c in square["cells"] if c["id"] == "p_g")
        cell["executables"][0].pop("recipe")

    def derived_recipe_missing(square: dict[str, Any]) -> None:
        cell = next(c for c in square["cells"] if c["id"] == "p_g")
        cell["executables"][0]["recipe"] = "nt.ghost.recipe"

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

    # ── schema v2：契约切片 + 覆盖分区（ADR §4.8 裁决二）──────────────
    def v2_bad_status(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["status"] = "partial"

    def v2_no_contract(square: dict[str, Any]) -> None:
        _fixture_p_g(square).pop("contract", None)

    def v2_empty_slices(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["contract"]["slices"] = []

    def v2_slice_missing_input(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["contract"]["slices"][0].pop("input")

    def v2_slice_missing_output(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["contract"]["slices"][0].pop("output")

    def v2_slice_duplicate_id(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["contract"]["slices"][1]["id"] = cell["contract"]["slices"][0]["id"]

    def v2_slice_recipeable_not_bool(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["contract"]["slices"][0]["recipeable"] = "true"

    def v2_coverage_missing_slice(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["coverage"] = [cell["coverage"][0]]

    def v2_coverage_duplicate_slice(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["coverage"].append(
            {"slice": FIXTURE_SLICE_RECIPE, "recipe": FIXTURE_RECIPE_ID}
        )

    def v2_coverage_both_recipe_and_legacy(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["coverage"][0]["legacy"] = "p_g.legacy"

    def v2_coverage_neither(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["coverage"][0].pop("recipe")

    def v2_coverage_unknown_slice(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["coverage"][0]["slice"] = "ghost.slice"

    def v2_coverage_recipe_manifest_missing(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["coverage"][0]["recipe"] = "nt.ghost.recipe"

    def v2_coverage_recipe_not_declared(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["executables"] = [
            e for e in cell["executables"] if e.get("kind") != "recipe"
        ]

    def v2_legacy_target_missing(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["coverage"][1]["legacy"] = "nt.ghost.legacy"

    def v2_implements_contract_mismatch(manifest: dict[str, Any]) -> None:
        manifest["implements"]["contract"] = "perception.ingest.v1"

    def v2_implements_slice_mismatch(manifest: dict[str, Any]) -> None:
        manifest["implements"]["slice"] = FIXTURE_SLICE_LEGACY

    def v2_implements_missing(manifest: dict[str, Any]) -> None:
        manifest.pop("implements", None)

    def v2_manifest_provides_empty(manifest: dict[str, Any]) -> None:
        manifest["provides"] = []

    def v2_derived_keeps_legacy_exec(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["executables"].append(
            {
                "id": "p_g.legacy",
                "kind": "legacy",
                "backend": "fixture::p_g",
                "evidence": "evidence.txt",
            }
        )

    def v2_derived_missing_recipeable_slice(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["coverage"] = []

    def v2_derived_nonrecipeable_slice(square: dict[str, Any]) -> None:
        _fixture_p_g(square)["contract"]["slices"][0]["recipeable"] = False

    def v2_hybrid_without_recipe(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        cell["coverage"][0] = {"slice": FIXTURE_SLICE_RECIPE, "legacy": "p_g.legacy"}

    def v2_hybrid_without_legacy(square: dict[str, Any]) -> None:
        cell = _fixture_p_g(square)
        # hybrid 基线有**两条** legacy 覆盖条目 ⇒ 「一个 legacy 承担者都没有」
        # 必须把两条都换掉（只换一条 ⇒ 仍有 legacy 承担 ⇒ 判据被绕过）。
        cell["coverage"][1] = {"slice": FIXTURE_SLICE_LEGACY, "recipe": FIXTURE_RECIPE_ID}
        cell["coverage"][2] = {"slice": FIXTURE_SLICE_LEGACY_2, "recipe": FIXTURE_RECIPE_ID}

    # ── 反向对账：legacy 可执行项必须被**恰好一条** coverage 条目认领 ──────
    def v2_manifest_contract_mismatch(manifest: dict[str, Any]) -> None:
        """recipe 清单的 `contract` 与切片契约**逐字不符** ⇒ 切片在承诺没实现的东西。

        2026-10-21 实测事故的回归夹具：台账里切片写 `max_length: Number` 入参 /
        `admitted: bool` 出参，而实现只有 `{text}` 入 / `{match: bool}` 出
        ⇒ 台账比实现承诺得多 = **谎报覆盖度**。本夹具把清单的 contract 改掉
        ⇒ 只有「契约逐字对账」这条新判据会红。
        """
        contract = manifest.get("contract")
        if isinstance(contract, dict):
            contract["input"] = "SomethingElse { totally: Different }"

    def v2_supersedes_ghost(square: dict[str, Any]) -> None:
        """`supersedes` 指向**不存在**的 legacy 可执行项 ⇒ 记账指向了幽灵。"""
        cell = _fixture_p_g(square)
        for entry in cell.get("coverage", []):
            if isinstance(entry, dict) and entry.get("recipe"):
                entry["supersedes"] = "p_g.legacy.ghost"

    def v2_legacy_exec_unclaimed(square: dict[str, Any]) -> None:
        """挂一个**不被任何切片认领**的 legacy 可执行项。

        切片仍被**恰好认领一次** ⇒ 只有新的反向对账判据会红 ⇒ 这条夹具对
        新判据**可证伪**（不是被别的判据顺带染红 ⇒ 符合「新门必须先证明
        自己会失败」）。
        """
        cell = _fixture_p_g(square)
        cell["executables"].append(
            {
                "id": "p_g.legacy.orphan",
                "kind": "legacy",
                "backend": "fixture::p_g.orphan",
                "evidence": "evidence.txt",
            }
        )

    def v2_legacy_exec_claimed_twice(square: dict[str, Any]) -> None:
        """两个切片声称由**同一个** legacy 后端承担 ⇒ 一个后端被当成两个凭据。

        只留一个 legacy 可执行项（否则另一个会被判「未认领」，红因不唯一）。
        """
        cell = _fixture_p_g(square)
        cell["executables"] = [
            e for e in cell["executables"] if e.get("id") != FIXTURE_LEGACY_EXEC_2
        ]
        cell["coverage"][2]["legacy"] = FIXTURE_LEGACY_EXEC

    def v2_legacy_claim_nonexistent(square: dict[str, Any]) -> None:
        """coverage 认领一个**不存在**的 legacy 可执行项 ⇒ 真实 legacy 掉出分区。

        期望的反向对账消息：认领了一个幽灵 ⇒ 真正的 legacy 可执行项**没人认领**
        ⇒ 它那块能力不在分区里（谎报覆盖度的另一条入口）。
        """
        cell = _fixture_p_g(square)
        cell["coverage"][1]["legacy"] = "nt.ghost.legacy"

    def v2_hybrid_baseline_missing(baseline: dict[str, Any]) -> None:
        baseline["hybrid_cell_ids"].pop()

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
        # ADR 开放问题 4 裁决（契约一律 Any -> Any）：有类型外观的名字必须显式
        # 声明 contract_kind = "any"，否则就是「用一个类型形状骗人」。
        _selftest_case(
            "slice-contract-kind-missing",
            "contract_kind 必须是 \"any\"",
            mutate_square=slice_contract_kind_missing,
            base="hybrid",
        ),
        _selftest_case(
            "slice-contract-kind-typed",
            "实得 'typed'",
            mutate_square=slice_contract_kind_typed,
            base="hybrid",
        ),
        # 落格凭据判据（2026-10-20 补强）
        _selftest_case(
            "derived-recipe-field-missing",
            "必须声明 recipe",
            mutate_square=derived_no_recipe_field,
            base="derived",
        ),
        _selftest_case(
            "derived-recipe-manifest-missing",
            "中不存在",
            mutate_square=derived_recipe_missing,
            base="derived",
        ),
        _selftest_case(
            "derived-recipe-rowcol-mismatch",
            "的 row/col",
            mutate_manifest=derived_rowcol_mismatch,
            base="derived",
        ),
        _selftest_case(
            "derived-recipe-not-pure",
            "term 必须是 p.pure.kernel",
            mutate_manifest=derived_not_pure,
            base="derived",
        ),
        _selftest_case(
            "derived-recipe-trust-mismatch",
            "trust 必须是 first-party",
            mutate_manifest=derived_trust_mismatch,
            base="derived",
        ),
        _selftest_case(
            "derived-recipe-fallback-mismatch",
            "fallback 必须是 deny",
            mutate_manifest=derived_fallback_mismatch,
            base="derived",
        ),
        _selftest_case(
            "derived-recipe-requires-not-empty",
            "不得声明 requires",
            mutate_manifest=derived_requires_not_empty,
            base="derived",
        ),
        _selftest_case(
            "derived-basis-refs-mismatch",
            "basis_refs",
            mutate_square=derived_basis_refs_mismatch,
            base="derived",
        ),
        _selftest_case(
            "derived-only-primitive",
            "至少需要 1 个 kind=recipe",
            mutate_square=derived_only_primitive,
            base="derived",
        ),
        _selftest_case(
            "derived-selftest-file-missing",
            "selftest 文件不存在",
            mutate_manifest=derived_selftest_missing,
            base="derived",
        ),
        _selftest_case(
            "derived-selftest-cell-mismatch",
            "夹具 cell 字段",
            mutate_fixture=derived_selftest_cell_mismatch,
            base="derived",
        ),
        _selftest_case(
            "derived-selftest-empty-cases",
            "cases 必须是非空数组",
            mutate_fixture=derived_selftest_empty_cases,
            base="derived",
        ),
        # ── schema v2（ADR §4.8 裁决二）：契约切片 + 覆盖分区 ──────────
        _selftest_case(
            "v2-status-invalid",
            "status 必须是",
            mutate_square=v2_bad_status,
            base="hybrid",
        ),
        _selftest_case(
            "v2-contract-missing",
            "必须声明 contract",
            mutate_square=v2_no_contract,
            base="hybrid",
        ),
        _selftest_case(
            "v2-slices-empty",
            "contract.slices 必须是非空数组",
            mutate_square=v2_empty_slices,
            base="hybrid",
        ),
        _selftest_case(
            "v2-slice-input-missing",
            ".input 必填且非空",
            mutate_square=v2_slice_missing_input,
            base="hybrid",
        ),
        _selftest_case(
            "v2-slice-output-missing",
            ".output 必填且非空",
            mutate_square=v2_slice_missing_output,
            base="hybrid",
        ),
        _selftest_case(
            "v2-slice-id-duplicate",
            "slice id 重复",
            mutate_square=v2_slice_duplicate_id,
            base="hybrid",
        ),
        _selftest_case(
            "v2-slice-recipeable-not-bool",
            "recipeable 必须是布尔",
            mutate_square=v2_slice_recipeable_not_bool,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-missing-slice",
            "coverage 漏覆盖切片",
            mutate_square=v2_coverage_missing_slice,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-duplicate-slice",
            "coverage 重复认领切片",
            mutate_square=v2_coverage_duplicate_slice,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-both-recipe-and-legacy",
            "recipe 与 legacy 二选一",
            mutate_square=v2_coverage_both_recipe_and_legacy,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-neither",
            "必须写 recipe 或 legacy",
            mutate_square=v2_coverage_neither,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-unknown-slice",
            "不在 contract.slices 里",
            mutate_square=v2_coverage_unknown_slice,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-recipe-manifest-missing",
            "中不存在",
            mutate_square=v2_coverage_recipe_manifest_missing,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-recipe-not-declared",
            "未在本格 executables 中声明为",
            mutate_square=v2_coverage_recipe_not_declared,
            base="hybrid",
        ),
        _selftest_case(
            "v2-coverage-legacy-target-missing",
            "不是本格 executables 里",
            mutate_square=v2_legacy_target_missing,
            base="hybrid",
        ),
        _selftest_case(
            "v2-implements-contract-mismatch",
            "逐字不符",
            mutate_manifest=v2_implements_contract_mismatch,
            base="hybrid",
        ),
        _selftest_case(
            "v2-implements-slice-mismatch",
            "逐字不符",
            mutate_manifest=v2_implements_slice_mismatch,
            base="hybrid",
        ),
        _selftest_case(
            "v2-implements-missing",
            "逐字不符",
            mutate_manifest=v2_implements_missing,
            base="hybrid",
        ),
        _selftest_case(
            "v2-manifest-provides-empty",
            "provides（实例端口）",
            mutate_manifest=v2_manifest_provides_empty,
            base="hybrid",
        ),
        _selftest_case(
            "v2-derived-keeps-legacy-exec",
            "不得保留 legacy executable",
            mutate_square=v2_derived_keeps_legacy_exec,
            base="derived",
        ),
        _selftest_case(
            "v2-derived-missing-recipeable-slice",
            "未被 recipe 覆盖",
            mutate_square=v2_derived_missing_recipeable_slice,
            base="derived",
        ),
        _selftest_case(
            "v2-derived-non-recipeable-slice",
            "必须 recipeable=true",
            mutate_square=v2_derived_nonrecipeable_slice,
            base="derived",
        ),
        _selftest_case(
            "v2-hybrid-without-recipe",
            "至少需要 1 个切片被 recipe 覆盖",
            mutate_square=v2_hybrid_without_recipe,
            base="hybrid",
        ),
        _selftest_case(
            "v2-hybrid-without-legacy",
            "至少需要 1 个切片由 legacy 承担",
            mutate_square=v2_hybrid_without_legacy,
            base="hybrid",
        ),
        _selftest_case(
            "v2-hybrid-baseline-missing",
            "hybrid_cell_ids 与当前集合不一致",
            mutate_baseline=v2_hybrid_baseline_missing,
            base="hybrid",
        ),
        # ── 反向对账（legacy 可执行项 ⇔ coverage 条目，2026-10-21 补强）──
        _selftest_case(
            "v2-legacy-exec-unclaimed",
            "legacy 可执行项 'p_g.legacy.orphan' 未被任何 coverage 条目认领",
            mutate_square=v2_legacy_exec_unclaimed,
            base="hybrid",
        ),
        _selftest_case(
            "v2-legacy-exec-claimed-twice",
            "legacy 可执行项 'p_g.legacy' 被 2 条 coverage 条目认领",
            mutate_square=v2_legacy_exec_claimed_twice,
            base="hybrid",
        ),
        _selftest_case(
            "v2-legacy-claim-nonexistent",
            "legacy 可执行项 'p_g.legacy' 未被任何 coverage 条目认领",
            mutate_square=v2_legacy_claim_nonexistent,
            base="hybrid",
        ),
        # ── 契约逐字对账 + supersedes 记账（2026-10-21 主代理整合）──
        _selftest_case(
            "v2-manifest-contract-mismatch",
            "与切片",
            mutate_manifest=v2_manifest_contract_mismatch,
            base="hybrid",
        ),
        _selftest_case(
            "v2-supersedes-ghost",
            "supersedes 指向",
            mutate_square=v2_supersedes_ghost,
            base="hybrid",
        ),
    ]
    if all(checks):
        print(
            f"[selftest] PASS: {len(checks)} dead fixtures red, "
            "3 alive green (legacy + hybrid + derived)"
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
            f"cells={report['cells']} derived={report['derived']} hybrid={report['hybrid']} "
            f"legacy={report['legacy']} "
            f"edges={report['edges']} max_hop={report['max_hop']} "
            f"diagonals={report['diagonals']}"
        )
        if failures:
            print(f"[square] FAIL ({len(failures)})")
            for failure in failures:
                print(f"  - {failure}")
        else:
            print("[square] PASS: 16 格坐标/契约/无环/无孤儿/对角线/跳数/baseline 全部闭合")
            if report["derived"] == 0 and report["hybrid"] == 0:
                print(
                    "[square] NOTE: derived=0 hybrid=0，16 格仍为 legacy；"
                    "新增 legacy 会红，迁移 recipe 须显式更新 baseline"
                )

    if failures and not args.advisory:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
