#!/usr/bin/env python3
"""有限生成基棘轮门 —— `check-basis` + `check-cell-manifest` + `check-entropy`（2026-10-20）

## 为什么有这道门

ADR：`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`
§4.5（有限生成基）/ §6.1（CellManifest）/ §7.2（棘轮门）/ §7.3（熵公式）。

核心判据：**能力表达式可以无限，生成基必须有限。**
`H_basis = |P| + |L|`，只允许通过 ADR + 显式更新 baseline 来改变集合；
任何派生能力只能写 recipe（`CellManifest.kind=recipe`），不进基。

## 本门查什么（以及刻意不查什么）

1. **基闭集**：`effect_kinds` 恰为 8 类世界接口；`laws` 恰为 9 条生成法则。
2. **primitive 四要素**：`id/kind/endpoint/contract/selftest/evidence/status` 必填；
   `kind ∈ effect_kinds ∪ {pure}`；`status=kernel` ⇒ endpoint 以 `kernel.` 开头；
   `status=endpoint` ⇒ `consumers` 至少 2 个；`evidence` 路径必须存在。
3. **棘轮**：当前 primitive/law/effect_kind 集合必须与 baseline **逐项一致**，
   且 `H_basis` 不得增、不得降而不更新 baseline（降也要显式锁定收益）。
   换元（删一个加一个、H 不变）同样判红 —— 基的语义变了。
4. **CellManifest schema**（存在 `config/cell-manifests/` 时）：
   `schema/id/version/row/col/tier/kind/trust/provides/requires/contract/
   selftest/fallback/cost/source_refs/license` 必填；
   `kind=recipe` 另需 `term/basis_refs/cache`；`kind=primitive` 另需
   `primitive_kind/entry`。
5. **引用闭包**：recipe 的 `term` 中所有 `p.*`/`l.*` token（或裸
   primitive/law 名，如 `seq` → `l.seq`）必须与 `basis_refs` 双向一致，
   且每个 ref 都在基里。`H_cache = recipe 数 ≤ cache.max_recipes`。
6. **可执行 pipeline（`term=p.pure.kernel`）**：必须声明非空 `pipeline`，
   `op` 只能取 `PURE_OPS`（当前 `field_match` / `flow_match` / `policy`），且
   **每个动词的参数集固定**（`flow_match`: `ports`/`protos`/`host_prefixes`；
   `field_match`: `field`/`cmp`/`value`；`policy`: `rules`）、参数值形状合法。
   不允许「清单写新 op、运行时悄悄忽略」——新增动词必须**同时**改 Rust 执行器
   与本门。
   本门会**回读 Rust 源文件的 `PURE_OPS`/`FIELD_CMP_OPS`/`POLICY_ACTIONS`
   常量**做逐字交叉核对（解析不出来即判红 ⇒ 闭集漂移不会被静默放过）。
   **`policy`（纯策略）额外判据**（与运行期同口径）：`rules` 必须是非空数组；
   每条规则 = `{id, event, action, contains?}`（未知键判红）；`id`/`event`
   必填非空；`action` 闭集 = `{warn, block}`（**`allow` 不是规则动作** ⇒ 只能
   由「无规则命中」产生）；`contains` 若声明必须是字符串；
   ⇒ 且 `policy` 的 pipeline **必须恰好 1 个 op**（三值与 bool **不得合取**）。
7. **切片声明 `implements`**（2026-10-21 新增）：形状固定为
   `{contract, slice}` 两段且都非空、不得有未知键（少一段 = 声明半截 ⇒ 判红）。
   ⛔ 本门**不**校验 `contract` 是否属于幻方 16 族之一 —— 16 族的真源是
   `config/capability-square.json`（由幻方台账 + `nt_square_audit.py` 判）；
   在这里抄一份名单 = 两处必然漂移（运行期同口径：只管形状，不管归属）。
8. **契约切片恰好被认领一次**（2026-10-21 口径变更，见下）：
   同**契约切片** `(contract, slice)` 被两条清单同时认领 ⇒ 判红
   （ADR §4.2 不变量 11：每个切片恰好出现一次，重复认领 = 谎报覆盖度）。
9. **实例端口可共享**（2026-10-21 口径变更）：**同一 `provides` 不再判红**
   （ADR §4.8 裁决一：实例端口是「实现属性」，**多个实现可共享同一实例端口
   ⇒ 身份靠 recipe id，不靠端口**）。旧判据假定 `provides` = 契约端口，
   已被 2026-10-21 裁决（两套命名空间分离）取代 ⇒ 判红点从「端口重复」
   移到「同一切片被重复认领」（第 8 条）。共享实例如实报进
   `cells.shared_ports`（不藏）。

**不做的**：不实现完整 term 类型检查器（P2，soundness 必须在核）；
不执行 cell 的 `selftest`（执行证明由 Rust 单测
`nt_data_cell::tests` 承担；本门只保证 schema/引用闭包）；
不读 `.neotrix/capability_registry.json`（那是能力账，不是基账）。
本门只保证「声明可追溯、引用不悬空、基不偷偷扩张」，不冒充执行证明。

## 用法

    python3 plugins/scripts/ops/nt_basis_audit.py                 # 默认 strict（违规 exit 1）
    python3 plugins/scripts/ops/nt_basis_audit.py --advisory      # 只报不拦（探索用）
    python3 plugins/scripts/ops/nt_basis_audit.py --json          # 机器可读
    python3 plugins/scripts/ops/nt_basis_audit.py --selftest      # 合成死/活夹具自证

`--selftest` 不依赖工作树：在 `tempfile.TemporaryDirectory()` 内注入
重复 primitive / 未知 law / 未知 kind / evidence 缺失 / H_basis 增 /
baseline 换元 / recipe 悬空 ref / 缺 license / 契约切片重复认领 /
implements 形状四类（空串 / 缺段 / 未知键 / 非 object）/
H_cache 超限 / primitive_kind 未知 / `p.pure.kernel` 缺 pipeline /
未知 pipeline op / 未知 op 参数 / 未知比较符 / 比较值缺失 / 比较值类型错 /
`exists` 带 value / 长度阈值非负整数三类（负数 / 小数 / 缺 value）/
端口与动词不一致 / 纯 recipe 声明 requires / 纯 recipe 用 evict≠lru /
`policy` 形状十一类（未知参数 / rules 非数组 / rules 为空 / 规则未知键 /
规则缺 id / 规则缺 event / 规则动作非法 / contains 非字符串 /
与 field_match 混用 / 两个 policy op / 端口不匹配），
共 41 类必须判红；活夹具必须判绿（含**实例端口共享**与**纯策略 recipe**的形态）。
"""

from __future__ import annotations

import argparse
import copy
import json
import re
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

ROOT = Path(__file__).resolve().parents[3]
DEFAULT_BASIS = ROOT / "config" / "capability-basis.json"
DEFAULT_BASELINE = ROOT / "config" / "capability-basis-baseline.json"
DEFAULT_CELLS = ROOT / "config" / "cell-manifests"
# Rust 运行时的闭集常量所在文件（门回读它做交叉核对）。
RUNTIME_VERB_SOURCE = (
    ROOT
    / "neotrix-core"
    / "src"
    / "l5_cognition"
    / "nt_crystal_core"
    / "plugins"
    / "nt_data_cell.rs"
)

BASIS_SCHEMA = "nt.basis/v1"
BASELINE_SCHEMA = "nt.basis-baseline/v1"
CELL_SCHEMA = "nt.cell/v1"

REQUIRED_EFFECT_KINDS = [
    "read",
    "write",
    "call",
    "emit",
    "observe",
    "wait",
    "random",
    "clock",
]
REQUIRED_LAWS = [
    "l.lift",
    "l.seq",
    "l.par",
    "l.alt",
    "l.iter",
    "l.bind",
    "l.adapt",
    "l.guard",
    "l.compress",
]
ROWS = {"P", "K", "A", "E"}
COLS = {"Q", "T", "V", "G"}
TIERS = {"skill", "declarative", "process", "wasm", "kernel"}
KINDS = {"primitive", "recipe"}
TRUSTS = {"first-party", "community", "untrusted"}
FALLBACKS = {"allow", "deny", "degrade"}
EVICTS = {"lru", "ttl"}
# `term=p.pure.kernel` 的封闭 pipeline 动词集：新增动词必须同时改运行时与门，
# 不允许“清单写一个新 op、运行时悄悄忽略”的假 recipe。
#
# **2026-10-21 新增 `policy`**（ADR §4.8 裁决后的「纯策略」能力面）：策略求值
# 不是纯合取谓词（首命中 + 三值）⇒ 做成一个闭集动词，规则当**数据**写进清单。
PURE_OPS = {"field_match", "flow_match", "policy"}
# `policy` 的**规则动作**闭集：与运行期 `POLICY_ACTIONS` 逐字一致。
#
# ⛔ 闭集里**没有 `allow`**：legacy 的「放行」= **无规则命中**；若允许规则显式写
# `allow`，则「首个命中 = allow」会屏蔽后面的 `block` 规则 ⇒ 静默策略洞。
POLICY_ACTIONS = {"block", "warn"}
# `field_match` 的封闭比较符集（不是表达式求值器：只有有界的谓词才能让门与
# 运行时保持一致）。
#
# **2026-10-21 新增 `len_gte` / `len_lte`**（ADR §4.8 裁决五）：长度准入是纯谓词，
# 而既有比较符**只能比值、不能比长度** ⇒ 没有它们，第一条诚实的纯 recipe
# （长度准入切片）写不出来。闭集**只按真实需要增长** ⇒ 不顺手加别的比较符。
FIELD_CMP_OPS = {
    "equals",
    "exists",
    "gte",
    "in",
    "len_gte",
    "len_lte",
    "lte",
    "prefix",
}
# 长度比较符的阈值必须是**非负整数**（与运行期 `validate_field_value` 同口径：
# `Value::as_u64` 对负数与小数都返回 None ⇒ 两边都拒）。
LEN_CMP_OPS = {"len_gte", "len_lte"}
# 每个动词允许的参数键（未知键 ⇒ 判红；`op` 是动词名本身，不是参数）。
PURE_PIPELINE_KEYS: dict[str, set[str]] = {
    "flow_match": {"op", "ports", "protos", "host_prefixes"},
    "field_match": {"op", "field", "cmp", "value"},
    "policy": {"op", "rules"},
}
# `policy` 的一条规则允许的键（未知键 ⇒ 判红：拼错的键 = 规则形状其实不对）。
POLICY_RULE_KEYS = {"id", "event", "action", "contains"}
# 端口由**动词集合**唯一决定（清单不能自称别的端口）。
#
# ⛔ `policy` **不与布尔动词混用**（运行期装载期拒）：三值与 bool 之间没有定义
# 好的「合取」⇒ 混用组合既没有端口、也不该被放行。
PURE_PORTS: dict[frozenset[str], str] = {
    frozenset({"flow_match"}): "flow.match.v1",
    frozenset({"field_match"}): "field.match.v1",
    frozenset({"flow_match", "field_match"}): "flow.field.match.v1",
    frozenset({"policy"}): "policy.match.v1",
}
# Rust 运行时的闭集常量（回读做交叉核对 ⇒ 两边不许悄悄漂移）。
RUNTIME_CONST_PATTERNS = {
    "PURE_OPS": re.compile(r"pub const PURE_OPS: &\[&str\] = &\[(?P<body>[^\]]*)\];"),
    "FIELD_CMP_OPS": re.compile(
        r"pub const FIELD_CMP_OPS: &\[&str\] = &\[(?P<body>[^\]]*)\];"
    ),
    "POLICY_ACTIONS": re.compile(
        r"pub const POLICY_ACTIONS: &\[&str\] = &\[(?P<body>[^\]]*)\];"
    ),
}
IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_.]*")


# ── 基础工具 ──────────────────────────────────────────────────────────────


def _nonempty_str(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def _is_int(value: Any) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _is_num(value: Any) -> bool:
    return (_is_int(value) or isinstance(value, float)) and not isinstance(value, bool)


def _fail(failures: list[str], message: str) -> None:
    failures.append(message)


def _load_json(path: Path) -> Any:
    with path.open(encoding="utf-8") as fh:
        return json.load(fh)


def _str_list(value: Any) -> bool:
    return isinstance(value, list) and all(_nonempty_str(item) for item in value)


def _is_scalar(value: Any) -> bool:
    """标量 = 非数组非对象（`equals`/`in` 的比较值只能是标量）。"""
    return value is None or isinstance(value, (str, bool, int, float))


def _json_kind(value: Any) -> str:
    """值的类型名（与 Rust 侧 `json_kind` 同口径 ⇒ 类型不符的判定两边一致）。"""
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "bool"
    if isinstance(value, (int, float)):
        return "number"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "array"
    return "object"


def _dups(items: list[str]) -> list[str]:
    seen: set[str] = set()
    out: list[str] = []
    for item in items:
        if item in seen and item not in out:
            out.append(item)
        seen.add(item)
    return out


def _term_refs(term: str, view: dict[str, Any]) -> set[str]:
    """把 term 里的引用归一化为 `p.*`/`l.*` id。

    ADR §6.1 的 term 示例写 `seq(http_get, ...)`，而 basis_refs 写
    `l.seq`/`p.http_get`。因此裸 law/primitive 名按基里的 id 映射；
    类型/变量名（如 `schema`、`sigma`）忽略。未知的裸名不会在这里被
    当成引用 —— 悬空引用应写成带前缀的 `p.ghost`，由 unknown 检查抓。
    """
    prim_names = {
        pid[2:]: pid for pid in view.get("primitive_ids", []) if pid.startswith("p.")
    }
    law_names = {
        lid[2:]: lid for lid in view.get("law_ids", []) if lid.startswith("l.")
    }
    refs: set[str] = set()
    for token in IDENT_RE.findall(term):
        if token.startswith("p.") or token.startswith("l."):
            refs.add(token)
        elif token in law_names:
            refs.add(law_names[token])
        elif token in prim_names:
            refs.add(prim_names[token])
    return refs


# ── 基校验 ────────────────────────────────────────────────────────────────


def validate_basis_doc(basis: Any, root: Path, failures: list[str]) -> dict[str, Any]:
    """校验基文档，返回后续校验需要的视图（即使有失败也尽量返回可用部分）。"""
    view: dict[str, Any] = {
        "effect_ids": set(),
        "primitive_ids": [],
        "law_ids": [],
        "cache": {},
        "h_basis": 0,
        "primitives": 0,
        "laws": 0,
    }
    if not isinstance(basis, dict):
        _fail(failures, "basis 顶层必须是 object")
        return view
    if basis.get("schema") != BASIS_SCHEMA:
        _fail(failures, f"basis.schema 必须是 {BASIS_SCHEMA}，实得 {basis.get('schema')!r}")

    # effect kinds：固定 8 类
    kinds = basis.get("effect_kinds")
    if not isinstance(kinds, list):
        _fail(failures, "basis.effect_kinds 必须是 array")
        kinds = []
    kind_ids: list[str] = []
    for i, item in enumerate(kinds):
        label = f"effect_kinds[{i}]"
        if not isinstance(item, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        kid = item.get("id")
        if not _nonempty_str(kid):
            _fail(failures, f"{label}.id 必填且非空")
            continue
        if not _nonempty_str(item.get("semantics")):
            _fail(failures, f"{label}.semantics 必填且非空")
        kind_ids.append(kid)
    if len(kind_ids) != 8 or set(kind_ids) != set(REQUIRED_EFFECT_KINDS):
        _fail(
            failures,
            "effect_kinds 必须恰为 8 类闭集 "
            f"{REQUIRED_EFFECT_KINDS}，实得 {kind_ids}",
        )
    dup_kinds = _dups(kind_ids)
    if dup_kinds:
        _fail(failures, f"effect_kinds id 重复: {dup_kinds}")
    view["effect_ids"] = set(kind_ids)
    allowed_kinds = set(kind_ids) | {"pure"}

    # primitives
    prims = basis.get("primitives")
    if not isinstance(prims, list) or not prims:
        _fail(failures, "basis.primitives 必须是非空 array")
        prims = []
    prim_ids: list[str] = []
    for i, item in enumerate(prims):
        label = f"primitives[{i}]"
        if not isinstance(item, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        pid = item.get("id")
        if not _nonempty_str(pid):
            _fail(failures, f"{label}.id 必填且非空")
            continue
        prim_ids.append(pid)
        kind = item.get("kind")
        if kind not in allowed_kinds:
            _fail(failures, f"{label}.kind 不在 effect_kinds/pure 中: {kind!r}")
        endpoint = item.get("endpoint")
        if not _nonempty_str(endpoint):
            _fail(failures, f"{label}.endpoint 必填且非空")
        contract = item.get("contract")
        if not isinstance(contract, dict):
            _fail(failures, f"{label}.contract 必须是 object")
        else:
            if not _nonempty_str(contract.get("input")):
                _fail(failures, f"{label}.contract.input 必填且非空")
            if not _nonempty_str(contract.get("output")):
                _fail(failures, f"{label}.contract.output 必填且非空")
        if not _nonempty_str(item.get("selftest")):
            _fail(failures, f"{label}.selftest 必填且非空")
        evidence = item.get("evidence")
        if not _str_list(evidence) or not evidence:
            _fail(failures, f"{label}.evidence 必须是非空路径数组")
        else:
            for ev in evidence:
                rel = ev.split("#", 1)[0]
                if not (root / rel).exists():
                    _fail(failures, f"{label}.evidence 路径不存在: {rel}")
        status = item.get("status")
        if status not in {"kernel", "endpoint"}:
            _fail(failures, f"{label}.status 必须是 kernel|endpoint，实得 {status!r}")
        elif status == "kernel" and _nonempty_str(endpoint) and not endpoint.startswith("kernel."):
            _fail(failures, f"{label}.endpoint 对 status=kernel 必须以内核前缀 kernel. 开头")
        elif status == "endpoint":
            consumers = item.get("consumers")
            if not _str_list(consumers) or len(consumers) < 2:
                _fail(failures, f"{label}.consumers 对 status=endpoint 必须至少 2 个生产消费者")
        cost = item.get("cost")
        if cost is not None:
            if not isinstance(cost, dict):
                _fail(failures, f"{label}.cost 必须是 object")
            else:
                for key in ("latency_ms", "tokens"):
                    if not _is_num(cost.get(key)) or cost.get(key, -1) < 0:
                        _fail(failures, f"{label}.cost.{key} 必须是非负数")
    dup_prims = _dups(prim_ids)
    if dup_prims:
        _fail(failures, f"primitive id 重复: {dup_prims}")
    view["primitive_ids"] = prim_ids

    # laws：固定 9 条闭集
    laws = basis.get("laws")
    if not isinstance(laws, list):
        _fail(failures, "basis.laws 必须是 array")
        laws = []
    law_ids: list[str] = []
    for i, item in enumerate(laws):
        label = f"laws[{i}]"
        if not isinstance(item, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        lid = item.get("id")
        if not _nonempty_str(lid):
            _fail(failures, f"{label}.id 必填且非空")
            continue
        law_ids.append(lid)
        if not _nonempty_str(item.get("signature")):
            _fail(failures, f"{label}.signature 必填且非空")
        if not _str_list(item.get("requires")):
            _fail(failures, f"{label}.requires 必须是字符串数组")
        if item.get("status") != "kernel":
            _fail(failures, f"{label}.status 必须是 kernel")
    if len(law_ids) != 9 or set(law_ids) != set(REQUIRED_LAWS):
        _fail(
            failures,
            "laws 必须恰为 9 条闭集 "
            f"{REQUIRED_LAWS}，实得 {law_ids}",
        )
    dup_laws = _dups(law_ids)
    if dup_laws:
        _fail(failures, f"law id 重复: {dup_laws}")
    view["law_ids"] = law_ids

    # cache
    cache = basis.get("cache")
    if not isinstance(cache, dict):
        _fail(failures, "basis.cache 必须是 object")
        cache = {}
    max_recipes = cache.get("max_recipes")
    if not _is_int(max_recipes) or max_recipes <= 0:
        _fail(failures, "basis.cache.max_recipes 必须是正整数")
        max_recipes = 0
    default_ttl = cache.get("default_ttl_s")
    max_ttl = cache.get("max_ttl_s")
    if not _is_int(default_ttl) or default_ttl <= 0:
        _fail(failures, "basis.cache.default_ttl_s 必须是正整数")
    if not _is_int(max_ttl) or max_ttl <= 0:
        _fail(failures, "basis.cache.max_ttl_s 必须是正整数")
    if _is_int(default_ttl) and _is_int(max_ttl) and default_ttl > max_ttl:
        _fail(failures, "basis.cache.default_ttl_s 不得大于 max_ttl_s")
    if cache.get("evict") not in EVICTS:
        _fail(failures, f"basis.cache.evict 必须是 {sorted(EVICTS)} 之一")
    view["cache"] = cache

    view["primitives"] = len(prim_ids)
    view["laws"] = len(law_ids)
    view["h_basis"] = len(prim_ids) + len(law_ids)
    return view


def validate_baseline(baseline: Any, view: dict[str, Any], failures: list[str]) -> None:
    if not isinstance(baseline, dict):
        _fail(failures, "baseline 顶层必须是 object")
        return
    if baseline.get("schema") != BASELINE_SCHEMA:
        _fail(failures, f"baseline.schema 必须是 {BASELINE_SCHEMA}，实得 {baseline.get('schema')!r}")
    base_h = baseline.get("h_basis")
    if not _is_int(base_h):
        _fail(failures, "baseline.h_basis 必须是整数")
        base_h = -1
    if view["h_basis"] > base_h:
        _fail(
            failures,
            f"H_basis 扩张: {view['h_basis']} > baseline {base_h}"
            "（新增 primitive/law 需 ADR + 更新 baseline）",
        )
    elif view["h_basis"] < base_h:
        _fail(
            failures,
            f"H_basis 下降: {view['h_basis']} < baseline {base_h}"
            "（降基也要显式更新 baseline 锁定收益）",
        )
    for field, current in (
        ("effect_kind_ids", view["effect_ids"]),
        ("primitive_ids", view["primitive_ids"]),
        ("law_ids", view["law_ids"]),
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
            _fail(failures, f"{field} 与 baseline 不一致: +{plus} -{minus}")
        if len(saved) != len(saved_set):
            _fail(failures, f"baseline.{field} 含重复项")


# ── CellManifest 校验 ─────────────────────────────────────────────────────


def validate_cell(
    cell: Any,
    path: Path,
    view: dict[str, Any],
    failures: list[str],
) -> dict[str, Any] | None:
    label = str(path)
    if not isinstance(cell, dict):
        _fail(failures, f"{label}: 顶层必须是 object")
        return None
    cid = cell.get("id")
    if not _nonempty_str(cid):
        _fail(failures, f"{label}: id 必填且非空")
        return None
    label = f"{path} (id={cid})"
    if cell.get("schema") != CELL_SCHEMA:
        _fail(failures, f"{label}: schema 必须是 {CELL_SCHEMA}，实得 {cell.get('schema')!r}")
    if not _nonempty_str(cell.get("version")):
        _fail(failures, f"{label}: version 必填且非空")
    if cell.get("row") not in ROWS:
        _fail(failures, f"{label}: row 必须是 {sorted(ROWS)} 之一")
    if cell.get("col") not in COLS:
        _fail(failures, f"{label}: col 必须是 {sorted(COLS)} 之一")
    if cell.get("tier") not in TIERS:
        _fail(failures, f"{label}: tier 必须是 {sorted(TIERS)} 之一")
    kind = cell.get("kind")
    if kind not in KINDS:
        _fail(failures, f"{label}: kind 必须是 {sorted(KINDS)} 之一")
    if cell.get("trust") not in TRUSTS:
        _fail(failures, f"{label}: trust 必须是 {sorted(TRUSTS)} 之一")
    if cell.get("fallback") not in FALLBACKS:
        _fail(failures, f"{label}: fallback 必须是 {sorted(FALLBACKS)} 之一（必须显式）")
    if not _str_list(cell.get("provides")) or not cell.get("provides"):
        _fail(failures, f"{label}: provides 必须是非空字符串数组")
    if not _str_list(cell.get("requires")):
        _fail(failures, f"{label}: requires 必须是字符串数组")
    contract = cell.get("contract")
    if not isinstance(contract, dict):
        _fail(failures, f"{label}: contract 必须是 object")
    else:
        if not _nonempty_str(contract.get("input")):
            _fail(failures, f"{label}: contract.input 必填且非空")
        if not _nonempty_str(contract.get("output")):
            _fail(failures, f"{label}: contract.output 必填且非空")
    # 切片声明（`implements`）：形状固定为 `{contract, slice}` 两段。
    #
    # **可选** ⇒ 老 recipe 没有它也合法（向后兼容）。
    # ⛔ 本门**不**校验 `contract` 是否属于幻方 16 族之一 —— 16 族的真源是
    # `config/capability-square.json`（幻方台账 + `nt_square_audit.py` 判），
    # 在这里抄一份名单 = 两处必然漂移（与运行期同口径：只管形状，不管归属）。
    implements = cell.get("implements")
    claim: dict[str, str] | None = None
    if implements is not None:
        if not isinstance(implements, dict):
            _fail(failures, f"{label}: implements 必须是 object")
        else:
            extra = sorted(set(implements) - {"contract", "slice"})
            if extra:
                _fail(
                    failures,
                    f"{label}: implements 含未知键: {extra}"
                    "（形状固定为 contract + slice；多写一个键 = 声明半截）",
                )
            for key in ("contract", "slice"):
                if not _nonempty_str(implements.get(key)):
                    _fail(failures, f"{label}: implements.{key} 必填且非空")
            if _nonempty_str(implements.get("contract")) and _nonempty_str(
                implements.get("slice")
            ):
                claim = {
                    "contract": str(implements["contract"]).strip(),
                    "slice": str(implements["slice"]).strip(),
                }
    if not _nonempty_str(cell.get("selftest")):
        _fail(failures, f"{label}: selftest 必填且非空")
    if not _str_list(cell.get("source_refs")) or not cell.get("source_refs"):
        _fail(failures, f"{label}: source_refs 必须是非空字符串数组")
    if not _nonempty_str(cell.get("license")):
        _fail(failures, f"{label}: license 必填且非空")

    cost = cell.get("cost")
    if not isinstance(cost, dict):
        _fail(failures, f"{label}: cost 必须是 object")
    else:
        for key in ("latency_ms", "tokens"):
            if not _is_num(cost.get(key)) or cost.get(key, -1) < 0:
                _fail(failures, f"{label}: cost.{key} 必须是非负数")

    cache = cell.get("cache")
    cache_cfg = view.get("cache") or {}
    max_ttl = cache_cfg.get("max_ttl_s")
    if kind == "recipe" and not isinstance(cache, dict):
        _fail(failures, f"{label}: kind=recipe 必须声明 cache")
    if cache is not None:
        if not isinstance(cache, dict):
            _fail(failures, f"{label}: cache 必须是 object")
        else:
            ttl = cache.get("ttl_s")
            if not _is_int(ttl) or ttl <= 0:
                _fail(failures, f"{label}: cache.ttl_s 必须是正整数")
            elif _is_int(max_ttl) and ttl > max_ttl:
                _fail(failures, f"{label}: cache.ttl_s 超过基的 max_ttl_s ({ttl} > {max_ttl})")
            if cache.get("evict") not in EVICTS:
                _fail(failures, f"{label}: cache.evict 必须是 {sorted(EVICTS)} 之一")

    basis_ids = set(view.get("primitive_ids", [])) | set(view.get("law_ids", []))
    effect_ids = set(view.get("effect_ids", []))
    if kind == "recipe":
        term = cell.get("term")
        if not _nonempty_str(term):
            _fail(failures, f"{label}: kind=recipe 必须声明非空 term")
            term = ""
        refs = cell.get("basis_refs")
        if not _str_list(refs) or not refs:
            _fail(failures, f"{label}: kind=recipe 必须声明非空 basis_refs")
            refs = []
        ref_set = set(refs)
        token_set = _term_refs(term, view)
        if token_set != ref_set:
            _fail(
                failures,
                f"{label}: term token 与 basis_refs 不一致: "
                f"term-only={sorted(token_set - ref_set)} refs-only={sorted(ref_set - token_set)}",
            )
        unknown = sorted(ref_set - basis_ids)
        if unknown:
            _fail(failures, f"{label}: basis_ref 不在基中: {unknown}")
        if term == "p.pure.kernel":
            # 纯 recipe 不得声明外部依赖（运行期未实现依赖解析 ⇒ 声明了就是
            # 「清单说有、运行时没有」）。
            if cell.get("requires"):
                _fail(
                    failures,
                    f"{label}: term=p.pure.kernel 的纯 recipe 不得声明 requires"
                    "（运行时未实现依赖解析）",
                )
            # 运行期只实现 LRU 淘汰 ⇒ 纯 recipe 的 evict 必须是 lru。
            if isinstance(cache, dict) and cache.get("evict") != "lru":
                _fail(
                    failures,
                    f"{label}: term=p.pure.kernel 的 cache.evict 必须是 lru"
                    f"（运行期只实现 LRU），实得 {cache.get('evict')!r}",
                )
            pipeline = cell.get("pipeline")
            if not isinstance(pipeline, list) or not pipeline:
                _fail(
                    failures,
                    f"{label}: term=p.pure.kernel 必须声明非空 pipeline"
                    "（否则只是声明、没有可执行动词）",
                )
            else:
                verbs: set[str] = set()
                for i, op in enumerate(pipeline):
                    olabel = f"{label}.pipeline[{i}]"
                    if not isinstance(op, dict):
                        _fail(failures, f"{olabel} 必须是 object")
                        continue
                    name = op.get("op")
                    if name not in PURE_OPS:
                        _fail(
                            failures,
                            f"{olabel}.op 必须是 {sorted(PURE_OPS)} 之一，实得 {name!r}",
                        )
                        continue
                    extra = sorted(set(op) - PURE_PIPELINE_KEYS[name])
                    if extra:
                        _fail(failures, f"{olabel} 含未知参数: {extra}")
                    verbs.add(name)
                    if name == "flow_match":
                        ports = op.get("ports")
                        if not isinstance(ports, list) or not all(
                            _is_int(port) and 0 <= port <= 65535 for port in ports
                        ):
                            _fail(failures, f"{olabel}.ports 必须是 0..65535 整数数组")
                        if not _str_list(op.get("protos")):
                            _fail(failures, f"{olabel}.protos 必须是字符串数组")
                        if not _str_list(op.get("host_prefixes")):
                            _fail(failures, f"{olabel}.host_prefixes 必须是字符串数组")
                    elif name == "policy":
                        # 规则表（**数据**）：形状必须与运行期 `build_step` 同口径。
                        rules = op.get("rules")
                        if not isinstance(rules, list):
                            _fail(failures, f"{olabel}.rules 必须是规则数组")
                        elif not rules:
                            # 空规则表 ⇒ 恒返回 allow ⇒ 没有判别力（运行期同样拒）。
                            _fail(
                                failures,
                                f"{olabel}.rules 不得为空"
                                "（空规则表恒返回 allow ⇒ 没有判别力）",
                            )
                        else:
                            for ridx, rule in enumerate(rules):
                                rlabel = f"{olabel}.rules[{ridx}]"
                                if not isinstance(rule, dict):
                                    _fail(failures, f"{rlabel} 必须是 object")
                                    continue
                                extra = sorted(set(rule) - POLICY_RULE_KEYS)
                                if extra:
                                    _fail(
                                        failures,
                                        f"{rlabel} 含未知键: {extra}"
                                        "（拼错的键 = 规则形状其实不对）",
                                    )
                                if not _nonempty_str(rule.get("id")):
                                    _fail(
                                        failures,
                                        f"{rlabel}.id 必填且非空"
                                        "（规则身份 ⇒ matched_rule 可机器核）",
                                    )
                                if not _nonempty_str(rule.get("event")):
                                    _fail(failures, f"{rlabel}.event 必填且非空")
                                action = rule.get("action")
                                if action not in POLICY_ACTIONS:
                                    _fail(
                                        failures,
                                        f"{rlabel}.action 必须是 {sorted(POLICY_ACTIONS)} 之一"
                                        "（`allow` 只能由「无规则命中」产生），"
                                        f"实得 {action!r}",
                                    )
                                if "contains" in rule and not isinstance(
                                    rule["contains"], str
                                ):
                                    _fail(failures, f"{rlabel}.contains 必须是字符串")
                    else:
                        if not _nonempty_str(op.get("field")):
                            _fail(failures, f"{olabel}.field 必填且非空")
                        cmp_name = op.get("cmp")
                        if cmp_name not in FIELD_CMP_OPS:
                            _fail(
                                failures,
                                f"{olabel}.cmp 必须是 {sorted(FIELD_CMP_OPS)} 之一，"
                                f"实得 {cmp_name!r}",
                            )
                            continue
                        has_value = "value" in op
                        value = op.get("value")
                        if cmp_name == "exists":
                            if has_value:
                                _fail(failures, f"{olabel} cmp=exists 不得带 value 参数")
                            continue
                        if not has_value:
                            _fail(failures, f"{olabel} cmp={cmp_name} 必须带 value 参数")
                            continue
                        if cmp_name == "equals":
                            if not _is_scalar(value):
                                _fail(
                                    failures,
                                    f"{olabel} cmp=equals 的 value 必须是标量"
                                    "（字符串/数字/布尔/null）",
                                )
                        elif cmp_name == "in":
                            if not isinstance(value, list) or not value:
                                _fail(
                                    failures,
                                    f"{olabel} cmp=in 的 value 必须是非空数组",
                                )
                            elif not all(_is_scalar(item) for item in value):
                                _fail(
                                    failures,
                                    f"{olabel} cmp=in 的 value 数组元素必须是标量",
                                )
                            elif len({_json_kind(item) for item in value}) > 1:
                                _fail(
                                    failures,
                                    f"{olabel} cmp=in 的 value 数组元素类型必须一致",
                                )
                        elif cmp_name in {"gte", "lte"}:
                            if not _is_num(value):
                                _fail(
                                    failures,
                                    f"{olabel} cmp={cmp_name} 的 value 必须是数字",
                                )
                        elif cmp_name in LEN_CMP_OPS:
                            # 长度阈值必须是**非负整数**（运行期同口径 ⇒ 两边一致拒）。
                            if not _is_int(value) or value < 0:
                                _fail(
                                    failures,
                                    f"{olabel} cmp={cmp_name} 的 value 必须是非负整数",
                                )
                        elif cmp_name == "prefix":
                            if not isinstance(value, str):
                                _fail(
                                    failures,
                                    f"{olabel} cmp=prefix 的 value 必须是字符串",
                                )
                if verbs:
                    # **pipeline 同质性**（与运行期 `from_manifest` 同口径）：
                    # `policy` 产出三值、布尔谓词产出 bool ⇒ 「合取」没有定义
                    # ⇒ 混用（或多个 policy op）必须判红（不许发明组合语义）。
                    if "policy" in verbs and len(pipeline) != 1:
                        _fail(
                            failures,
                            f"{label}: policy 动词的 pipeline 必须恰好 1 个 op"
                            "（policy 产出三值、布尔谓词产出 bool，合取语义无定义"
                            f" ⇒ 不得混用/不得多个 policy），实得 {len(pipeline)} 个 op",
                        )
                    expected_port = PURE_PORTS.get(frozenset(verbs))
                    if expected_port is None:
                        _fail(
                            failures,
                            f"{label}: pipeline 动词组合 {sorted(verbs)} 没有对应端口"
                            "（policy 不得与布尔谓词动词混用）",
                        )
                    else:
                        provides = cell.get("provides")
                        if provides != [expected_port]:
                            _fail(
                                failures,
                                f"{label}: provides 必须恰为 [{expected_port}]"
                                f"（由 pipeline 动词集合 {sorted(verbs)} 决定），"
                                f"实得 {provides!r}",
                            )
        if "primitive_kind" in cell:
            _fail(failures, f"{label}: kind=recipe 不得声明 primitive_kind")
        entry = cell.get("entry")
        if entry is not None and not _nonempty_str(entry):
            _fail(failures, f"{label}: entry 若声明必须非空")
    elif kind == "primitive":
        primitive_kind = cell.get("primitive_kind")
        if primitive_kind not in effect_ids | {"pure"}:
            _fail(
                failures,
                f"{label}: primitive_kind 不在 effect_kinds/pure 中: {primitive_kind!r}",
            )
        if not _nonempty_str(cell.get("entry")):
            _fail(failures, f"{label}: kind=primitive 必须声明非空 entry")
        if _nonempty_str(cell.get("term")):
            _fail(failures, f"{label}: kind=primitive 不得声明 term")
        refs = cell.get("basis_refs")
        if refs is not None:
            if not _str_list(refs):
                _fail(failures, f"{label}: basis_refs 必须是字符串数组")
            else:
                unknown = sorted(set(refs) - basis_ids)
                if unknown:
                    _fail(failures, f"{label}: basis_ref 不在基中: {unknown}")
    else:
        return None

    provides = cell.get("provides")
    return {
        "id": cid,
        "kind": kind,
        "provides": list(provides) if isinstance(provides, list) else [],
        "claim": claim,
    }


def validate_cells(cells_dir: Path, view: dict[str, Any], failures: list[str]) -> dict[str, Any]:
    summary = {
        "present": cells_dir.is_dir(),
        "files": 0,
        "recipes": 0,
        "primitives": 0,
        "ids": [],
        "provides": [],
        "shared_ports": [],
        "slices": [],
    }
    if not cells_dir.is_dir():
        return summary
    files = sorted(cells_dir.rglob("*.json"))
    summary["files"] = len(files)
    infos: list[dict[str, Any]] = []
    for path in files:
        try:
            cell = _load_json(path)
        except (OSError, json.JSONDecodeError) as exc:
            _fail(failures, f"{path}: 读取/解析失败: {exc}")
            continue
        info = validate_cell(cell, path, view, failures)
        if info is None:
            continue
        infos.append(info)
        summary["ids"].append(info["id"])
        summary["provides"].extend(info["provides"])
        if info["kind"] == "recipe":
            summary["recipes"] += 1
        elif info["kind"] == "primitive":
            summary["primitives"] += 1
    dup_ids = _dups(summary["ids"])
    if dup_ids:
        _fail(failures, f"cell id 重复: {dup_ids}")
    # **实例端口可共享**（ADR §4.8 裁决一：实例端口是「实现属性」，
    # **多个实现可共享同一实例端口 ⇒ 身份靠 recipe id，不靠端口**）。
    # ⇒ 旧判据「provides 重复 ⇒ 判红」已被 ADR 取代（它假定 provides = 契约端口，
    #    而 2026-10-21 裁决明确把两套命名空间分开）。
    # ⇒ 但**契约切片必须恰好被认领一次**（ADR §4.2 不变量 11）：
    #    同一切片被两条清单同时认领 ⇒ 判红（重复认领 = 谎报覆盖度）。
    port_owners: dict[str, list[str]] = {}
    for info in infos:
        for provide in info["provides"]:
            port_owners.setdefault(provide, []).append(info["id"])
    for provide, owners in sorted(port_owners.items()):
        if len(owners) > 1:
            summary["shared_ports"].append({"port": provide, "cells": owners})
    slice_owner: dict[tuple[str, str], str] = {}
    for info in infos:
        claim = info.get("claim")
        if not claim:
            continue
        key = (claim["contract"], claim["slice"])
        summary["slices"].append(f"{key[0]}#{key[1]}")
        if key in slice_owner:
            _fail(
                failures,
                f"契约切片 {key[0]}#{key[1]} 被重复认领："
                f"{slice_owner[key]} 与 {info['id']}"
                "（ADR §4.2 不变量 11：每个切片恰好出现一次）",
            )
        else:
            slice_owner[key] = info["id"]
    max_recipes = (view.get("cache") or {}).get("max_recipes")
    if _is_int(max_recipes) and summary["recipes"] > max_recipes:
        _fail(
            failures,
            f"H_cache 超限: {summary['recipes']} > max_recipes {max_recipes}",
        )
    return summary


def cross_check_runtime_verbs(failures: list[str]) -> dict[str, Any]:
    """回读 Rust 运行时的闭集常量 ⇒ 门与运行时必须**逐字一致**。

    ## 为什么要有这道交叉核对

    「闭集」最容易死在**两边各写一份**上：门认 `flow_match`、运行时不认 ⇒
    门放行假 recipe；运行期多认一个门看不见的动词 ⇒ 门形同虚设。
    光靠「两边都写死」是**约定**不是**保证**；这里把约定变成**可执行判据**：
    直接读 Rust 源文件里的常量，解析不出来 ⇒ 判红（静默漂移不被放过）。
    """
    report: dict[str, Any] = {
        "checked": False,
        "runtime_ops": [],
        "runtime_cmps": [],
        "runtime_policy_actions": [],
    }
    if not RUNTIME_VERB_SOURCE.is_file():
        # 源码不在（如裁剪检出）⇒ 不做判断，但**必须显式说明**（不许静默跳过）。
        report["note"] = f"运行期源码不在（{RUNTIME_VERB_SOURCE}）⇒ 未做闭集交叉核对"
        return report
    try:
        text = RUNTIME_VERB_SOURCE.read_text(encoding="utf-8")
    except OSError as exc:
        _fail(failures, f"读取运行期源码失败 ({RUNTIME_VERB_SOURCE}): {exc}")
        return report
    runtime: dict[str, set[str]] = {}
    for name, pattern in RUNTIME_CONST_PATTERNS.items():
        match = pattern.search(text)
        if match is None:
            _fail(
                failures,
                f"无法从 {RUNTIME_VERB_SOURCE} 解析 {name} 常量"
                "（闭集漂移将无法被发现 ⇒ 判红）",
            )
            return report
        runtime[name] = set(re.findall(r'"([^"]+)"', match.group("body")))
    report["checked"] = True
    report["runtime_ops"] = sorted(runtime["PURE_OPS"])
    report["runtime_cmps"] = sorted(runtime["FIELD_CMP_OPS"])
    report["runtime_policy_actions"] = sorted(runtime["POLICY_ACTIONS"])
    if runtime["PURE_OPS"] != PURE_OPS:
        _fail(
            failures,
            f"运行期 PURE_OPS 与门不一致: 运行期={sorted(runtime['PURE_OPS'])} "
            f"门={sorted(PURE_OPS)}（新增动词必须同时改两边）",
        )
    if runtime["FIELD_CMP_OPS"] != FIELD_CMP_OPS:
        _fail(
            failures,
            f"运行期 FIELD_CMP_OPS 与门不一致: 运行期={sorted(runtime['FIELD_CMP_OPS'])} "
            f"门={sorted(FIELD_CMP_OPS)}（新增比较符必须同时改两边）",
        )
    if runtime["POLICY_ACTIONS"] != POLICY_ACTIONS:
        _fail(
            failures,
            f"运行期 POLICY_ACTIONS 与门不一致: 运行期={sorted(runtime['POLICY_ACTIONS'])} "
            f"门={sorted(POLICY_ACTIONS)}（新增动作必须同时改两边）",
        )
    return report


def run_validation(
    basis_path: Path,
    baseline_path: Path,
    cells_dir: Path,
    root: Path,
    check_runtime_verbs: bool = False,
) -> dict[str, Any]:
    failures: list[str] = []
    try:
        basis = _load_json(basis_path)
    except (OSError, json.JSONDecodeError) as exc:
        return {
            "failures": [f"读取 basis 失败 ({basis_path}): {exc}"],
            "h_basis": 0,
            "baseline_h_basis": 0,
            "effect_kinds": 0,
            "primitives": 0,
            "laws": 0,
            "h_cache": 0,
            "max_recipes": 0,
            "cells": {"present": cells_dir.is_dir(), "files": 0, "recipes": 0, "primitives": 0},
        }
    try:
        baseline = _load_json(baseline_path)
    except (OSError, json.JSONDecodeError) as exc:
        baseline = None
        failures.append(f"读取 baseline 失败 ({baseline_path}): {exc}")

    view = validate_basis_doc(basis, root, failures)
    if baseline is None:
        base_h = -1
    else:
        validate_baseline(baseline, view, failures)
        base_h = baseline.get("h_basis", -1) if isinstance(baseline, dict) else -1
    cells = validate_cells(cells_dir, view, failures)
    verb_cross_check: dict[str, Any] = {"checked": False}
    if check_runtime_verbs:
        verb_cross_check = cross_check_runtime_verbs(failures)
    return {
        "failures": failures,
        "verb_cross_check": verb_cross_check,
        "h_basis": view["h_basis"],
        "baseline_h_basis": base_h,
        "effect_kinds": len(view["effect_ids"]),
        "primitives": view["primitives"],
        "laws": view["laws"],
        "h_cache": cells["recipes"],
        "max_recipes": (view.get("cache") or {}).get("max_recipes", 0),
        "cells": {
            "present": cells["present"],
            "files": cells["files"],
            "recipes": cells["recipes"],
            "primitives": cells["primitives"],
            "shared_ports": cells.get("shared_ports", []),
            "slices": cells.get("slices", []),
        },
    }


# ── selftest：合成死/活夹具 ───────────────────────────────────────────────


def _base_basis() -> dict[str, Any]:
    """最小合成基：1 个 primitive + 9 条 law；不依赖真实工作树。"""
    return {
        "schema": BASIS_SCHEMA,
        "version": "selftest",
        "effect_kinds": [
            {"id": kid, "semantics": "synthetic"} for kid in REQUIRED_EFFECT_KINDS
        ],
        "primitives": [
            {
                "id": "p.read.kernel",
                "kind": "read",
                "endpoint": "kernel.read",
                "contract": {"input": "Any", "output": "Any"},
                "selftest": "kernel.effect.read",
                "evidence": ["evidence.txt"],
                "status": "kernel",
                "cost": {"latency_ms": 0, "tokens": 0},
            },
            {
                "id": "p.pure.kernel",
                "kind": "pure",
                "endpoint": "kernel.pure",
                "contract": {"input": "Any", "output": "Any"},
                "selftest": "kernel.effect.pure",
                "evidence": ["evidence.txt"],
                "status": "kernel",
                "cost": {"latency_ms": 0, "tokens": 0},
            },
        ],
        "laws": [
            {
                "id": lid,
                "signature": "A -> A",
                "requires": [],
                "status": "kernel",
            }
            for lid in REQUIRED_LAWS
        ],
        "cache": {
            "max_recipes": 8,
            "default_ttl_s": 60,
            "max_ttl_s": 3600,
            "evict": "lru",
        },
    }


def _base_baseline() -> dict[str, Any]:
    return {
        "schema": BASELINE_SCHEMA,
        "updated": "selftest",
        "h_basis": 11,
        "effect_kind_ids": list(REQUIRED_EFFECT_KINDS),
        "primitive_ids": ["p.read.kernel", "p.pure.kernel"],
        "law_ids": list(REQUIRED_LAWS),
    }


def _recipe_cell(cell_id: str, provide: str) -> dict[str, Any]:
    return {
        "schema": CELL_SCHEMA,
        "id": cell_id,
        "version": "1.0.0",
        "row": "K",
        "col": "G",
        "tier": "declarative",
        "kind": "recipe",
        "trust": "first-party",
        "provides": [provide],
        "requires": ["read.v1"],
        "contract": {"input": "Any", "output": "Any"},
        "selftest": "selftest.json",
        "term": "seq(p.read.kernel, p.read.kernel)",
        "basis_refs": ["l.seq", "p.read.kernel"],
        "fallback": "deny",
        "cache": {"ttl_s": 60, "evict": "lru"},
        "cost": {"latency_ms": 1, "tokens": 0},
        "source_refs": ["ADR-2026-10-20"],
        "license": "MIT",
    }


def _primitive_cell(cell_id: str, provide: str) -> dict[str, Any]:
    return {
        "schema": CELL_SCHEMA,
        "id": cell_id,
        "version": "1.0.0",
        "row": "P",
        "col": "Q",
        "tier": "declarative",
        "kind": "primitive",
        "trust": "first-party",
        "provides": [provide],
        "requires": [],
        "contract": {"input": "Any", "output": "Any"},
        "selftest": "selftest.json",
        "primitive_kind": "read",
        "entry": "entry.json",
        "fallback": "deny",
        "cost": {"latency_ms": 1, "tokens": 0},
        "source_refs": ["ADR-2026-10-20"],
        "license": "MIT",
    }


def _pure_recipe_cell(cell_id: str) -> dict[str, Any]:
    """合成纯 recipe（多 op 合取 + field_match）⇒ 活夹具也走新判据。"""
    return {
        "schema": CELL_SCHEMA,
        "id": cell_id,
        "version": "1.0.0",
        "row": "P",
        "col": "G",
        "tier": "declarative",
        "kind": "recipe",
        "trust": "first-party",
        "provides": ["field.match.v1"],
        "requires": [],
        "contract": {"input": "Any", "output": "Any"},
        "selftest": "selftest.json",
        "term": "p.pure.kernel",
        "basis_refs": ["p.pure.kernel"],
        "pipeline": [
            {"op": "field_match", "field": "env", "cmp": "equals", "value": "prod"},
            {"op": "field_match", "field": "region", "cmp": "in", "value": ["cn-east", "sg-east"]},
        ],
        "fallback": "deny",
        "cache": {"ttl_s": 60, "evict": "lru"},
        "cost": {"latency_ms": 0, "tokens": 0},
        "source_refs": ["ADR-2026-10-20"],
        "license": "MIT",
    }


def _pure_policy_recipe(cell_id: str) -> dict[str, Any]:
    """合成**纯策略** recipe（`policy` 动词：规则表当**数据**）⇒ 活夹具覆盖新判据。

    形状与运行期 `build_step` 同口径：`rules` 是数组，每条规则
    `{id, event, action, contains?}`；`action` 闭集 = `{warn, block}`
    （`allow` 只能由「无规则命中」产生）。
    """
    return {
        "schema": CELL_SCHEMA,
        "id": cell_id,
        "version": "1.0.0",
        "row": "K",
        "col": "G",
        "tier": "declarative",
        "kind": "recipe",
        "trust": "first-party",
        "provides": ["policy.match.v1"],
        "requires": [],
        "contract": {"input": "Any", "output": "Any"},
        "selftest": "selftest.json",
        "term": "p.pure.kernel",
        "basis_refs": ["p.pure.kernel"],
        "pipeline": [
            {
                "op": "policy",
                "rules": [
                    {
                        "id": "warn-curl",
                        "event": "PreToolUse",
                        "action": "warn",
                        "contains": "curl",
                    },
                    {
                        "id": "block-rm-rf",
                        "event": "PreToolUse",
                        "action": "block",
                        "contains": "rm -rf",
                    },
                    {"id": "warn-stop", "event": "Stop", "action": "warn"},
                ],
            }
        ],
        "fallback": "deny",
        "cache": {"ttl_s": 60, "evict": "lru"},
        "cost": {"latency_ms": 0, "tokens": 0},
        "source_refs": ["ADR-2026-10-20"],
        "license": "MIT",
    }


def _slice_claim_recipe(cell_id: str, slice_id: str) -> dict[str, Any]:
    """与 `_pure_recipe_cell` **共享实例端口** `field.match.v1`，但声明了契约切片。

    依据 ADR §4.8 裁决一（2026-10-21）：**实例端口可被多个实现共享**
    （它是「实现属性」，身份靠 recipe id，不靠端口）⇒ 共享必须是**绿的**。
    活夹具必须显式覆盖这个形态，否则「共享即红」的旧判据被悄悄删掉也没人发现。
    """
    cell = _pure_recipe_cell(cell_id)
    cell["implements"] = {
        "contract": "perception.guard.v1",
        "slice": slice_id,
    }
    return cell


def _base_cells() -> list[dict[str, Any]]:
    return [
        _recipe_cell("nt_selftest_recipe", "selftest.recipe.v1"),
        _primitive_cell("nt_selftest_primitive", "selftest.primitive.v1"),
        _pure_recipe_cell("nt_selftest_pure_recipe"),
        # 与 `nt_selftest_pure_recipe` **共享实例端口** `field.match.v1`
        # （ADR §4.8 裁决一：实例端口可共享）⇒ 活夹具必须绿。
        _slice_claim_recipe("nt_selftest_slice_recipe", "input_length_admission"),
        # **纯策略** recipe（`policy` 动词）：证明新判据**能**绿（门不是恒红）。
        _pure_policy_recipe("nt_selftest_policy_recipe"),
    ]


def _write_fixture(
    root: Path,
    basis: dict[str, Any],
    baseline: dict[str, Any],
    cells: list[dict[str, Any]],
) -> tuple[Path, Path, Path]:
    root.mkdir(parents=True, exist_ok=True)
    (root / "evidence.txt").write_text("ok\n", encoding="utf-8")
    basis_path = root / "basis.json"
    baseline_path = root / "baseline.json"
    cells_dir = root / "cells"
    cells_dir.mkdir(exist_ok=True)
    basis_path.write_text(json.dumps(basis, ensure_ascii=False), encoding="utf-8")
    baseline_path.write_text(json.dumps(baseline, ensure_ascii=False), encoding="utf-8")
    for idx, cell in enumerate(cells):
        (cells_dir / f"cell_{idx}.json").write_text(
            json.dumps(cell, ensure_ascii=False), encoding="utf-8"
        )
    return basis_path, baseline_path, cells_dir


def _selftest_case(
    name: str,
    expect: str,
    mutate_basis: Callable[[dict[str, Any]], None] | None = None,
    mutate_baseline: Callable[[dict[str, Any]], None] | None = None,
    mutate_cells: Callable[[list[dict[str, Any]]], None] | None = None,
) -> bool:
    with tempfile.TemporaryDirectory(prefix="nt_basis_selftest_") as tmp:
        root = Path(tmp)
        basis = copy.deepcopy(_base_basis())
        baseline = copy.deepcopy(_base_baseline())
        cells = copy.deepcopy(_base_cells())
        if mutate_basis:
            mutate_basis(basis)
        if mutate_baseline:
            mutate_baseline(baseline)
        if mutate_cells:
            mutate_cells(cells)
        basis_path, baseline_path, cells_dir = _write_fixture(root, basis, baseline, cells)
        report = run_validation(basis_path, baseline_path, cells_dir, root)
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
    with tempfile.TemporaryDirectory(prefix="nt_basis_selftest_live_") as tmp:
        root = Path(tmp)
        basis_path, baseline_path, cells_dir = _write_fixture(
            root, _base_basis(), _base_baseline(), _base_cells()
        )
        report = run_validation(basis_path, baseline_path, cells_dir, root)
        if report["failures"]:
            print("[selftest] alive: ⛔ RED (expected GREEN)")
            for failure in report["failures"]:
                print(f"    - {failure}")
            return 1
        print("[selftest] alive: GREEN (expected)")

    def duplicate_primitive(basis: dict[str, Any]) -> None:
        basis["primitives"].append(copy.deepcopy(basis["primitives"][0]))

    def unknown_law(basis: dict[str, Any]) -> None:
        basis["laws"].append(
            {"id": "l.ghost", "signature": "A -> A", "requires": [], "status": "kernel"}
        )

    def unknown_kind(basis: dict[str, Any]) -> None:
        basis["primitives"][0]["kind"] = "network"

    def missing_evidence(basis: dict[str, Any]) -> None:
        basis["primitives"][0]["evidence"] = ["no_such_evidence_xyz.txt"]

    def basis_expansion(basis: dict[str, Any]) -> None:
        basis["primitives"].append(
            {
                "id": "p.write.kernel",
                "kind": "write",
                "endpoint": "kernel.write",
                "contract": {"input": "Any", "output": "Any"},
                "selftest": "kernel.effect.write",
                "evidence": ["evidence.txt"],
                "status": "kernel",
                "cost": {"latency_ms": 0, "tokens": 0},
            }
        )

    def basis_decrease(basis: dict[str, Any]) -> None:
        basis["laws"].pop()

    def baseline_swap(baseline: dict[str, Any]) -> None:
        baseline["primitive_ids"] = ["p.ghost"]

    def unknown_basis_ref(cells: list[dict[str, Any]]) -> None:
        cells[0]["term"] = "seq(p.read.kernel, p.ghost)"
        cells[0]["basis_refs"] = ["l.seq", "p.read.kernel", "p.ghost"]

    def missing_license(cells: list[dict[str, Any]]) -> None:
        cells[0].pop("license", None)

    # ⚠️ **2026-10-21 口径变更**：同实例端口被两条清单声明**不再判红**
    # （ADR §4.8 裁决一：实例端口是实现属性，多个实现可共享）。
    # ⇒ 旧死夹具 `duplicate-provides` 已被 `duplicate-slice-claim` 取代
    #    （判红点从「端口重复」移到「**同一切片被重复认领**」）。

    def duplicate_slice_claim(cells: list[dict[str, Any]]) -> None:
        # 两条清单认领**同一个契约切片** ⇒ 判红（ADR §4.2 不变量 11：
        # 每个切片恰好出现一次；重复认领 = 谎报覆盖度）。
        cells.append(
            _slice_claim_recipe("nt_selftest_slice_recipe_2", "input_length_admission")
        )

    def implements_empty_contract(cells: list[dict[str, Any]]) -> None:
        cells[3]["implements"] = {"contract": "   ", "slice": "input_length_admission"}

    def implements_missing_slice(cells: list[dict[str, Any]]) -> None:
        cells[3]["implements"] = {"contract": "perception.guard.v1"}

    def implements_unknown_key(cells: list[dict[str, Any]]) -> None:
        cells[3]["implements"] = {
            "contract": "perception.guard.v1",
            "slice": "input_length_admission",
            "extra": 1,
        }

    def implements_not_object(cells: list[dict[str, Any]]) -> None:
        cells[3]["implements"] = "perception.guard.v1"

    def cache_overflow(basis: dict[str, Any], cells: list[dict[str, Any]]) -> None:
        basis["cache"]["max_recipes"] = 1
        cells.append(_recipe_cell("nt_selftest_recipe_2", "selftest.recipe.v2"))

    def unknown_primitive_kind(cells: list[dict[str, Any]]) -> None:
        cells[1]["primitive_kind"] = "network"

    def pure_missing_pipeline(cells: list[dict[str, Any]]) -> None:
        cells[0]["term"] = "p.pure.kernel"
        cells[0]["basis_refs"] = ["p.pure.kernel"]
        cells[0].pop("pipeline", None)

    def pure_unknown_pipeline_op(cells: list[dict[str, Any]]) -> None:
        cells[0]["term"] = "p.pure.kernel"
        cells[0]["basis_refs"] = ["p.pure.kernel"]
        cells[0]["pipeline"] = [{"op": "shell_exec"}]

    def pure_unknown_pipeline_param(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0]["mode"] = "lenient"

    def pure_unknown_field_cmp(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0]["cmp"] = "regex"

    def pure_field_missing_value(cells: list[dict[str, Any]]) -> None:
        del cells[2]["pipeline"][0]["value"]

    def pure_field_exists_with_value(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0] = {
            "op": "field_match",
            "field": "env",
            "cmp": "exists",
            "value": "prod",
        }

    def pure_field_value_type(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0] = {
            "op": "field_match",
            "field": "env",
            "cmp": "gte",
            "value": "prod",
        }

    def pure_field_in_mixed_kinds(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][1]["value"] = ["cn-east", 3]

    def pure_field_len_value_negative(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0] = {
            "op": "field_match",
            "field": "env",
            "cmp": "len_lte",
            "value": -1,
        }

    def pure_field_len_value_float(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0] = {
            "op": "field_match",
            "field": "env",
            "cmp": "len_gte",
            "value": 4096.5,
        }

    def pure_field_len_missing_value(cells: list[dict[str, Any]]) -> None:
        cells[2]["pipeline"][0] = {
            "op": "field_match",
            "field": "env",
            "cmp": "len_lte",
        }

    def pure_port_verb_mismatch(cells: list[dict[str, Any]]) -> None:
        cells[2]["provides"] = ["flow.match.v1"]

    def pure_requires_not_empty(cells: list[dict[str, Any]]) -> None:
        cells[2]["requires"] = ["read.v1"]

    def pure_evict_not_lru(cells: list[dict[str, Any]]) -> None:
        cells[2]["cache"] = {"ttl_s": 60, "evict": "ttl"}

    # ── `policy` 动词（纯策略）· 2026-10-21 ──────────────────────────────
    #
    # 索引 4 = `_pure_policy_recipe`（活夹具里的纯策略 recipe）。

    def pure_policy_unknown_param(cells: list[dict[str, Any]]) -> None:
        cells[4]["pipeline"][0]["mode"] = "lenient"

    def pure_policy_rules_not_array(cells: list[dict[str, Any]]) -> None:
        cells[4]["pipeline"][0]["rules"] = "curl"

    def pure_policy_rules_empty(cells: list[dict[str, Any]]) -> None:
        cells[4]["pipeline"][0]["rules"] = []

    def pure_policy_rule_unknown_key(cells: list[dict[str, Any]]) -> None:
        cells[4]["pipeline"][0]["rules"][0]["pattern"] = "curl"

    def pure_policy_rule_missing_id(cells: list[dict[str, Any]]) -> None:
        del cells[4]["pipeline"][0]["rules"][0]["id"]

    def pure_policy_rule_missing_event(cells: list[dict[str, Any]]) -> None:
        del cells[4]["pipeline"][0]["rules"][0]["event"]

    def pure_policy_rule_bad_action(cells: list[dict[str, Any]]) -> None:
        # `allow` **不是**规则动作（只能由「无规则命中」产生）⇒ 判红。
        cells[4]["pipeline"][0]["rules"][0]["action"] = "allow"

    def pure_policy_rule_contains_not_string(cells: list[dict[str, Any]]) -> None:
        cells[4]["pipeline"][0]["rules"][0]["contains"] = 3

    def pure_policy_mixed_with_field_match(cells: list[dict[str, Any]]) -> None:
        # policy（三值）与 field_match（bool）**不得合取** ⇒ 判红。
        cells[4]["pipeline"].append(
            {"op": "field_match", "field": "env", "cmp": "equals", "value": "prod"}
        )

    def pure_policy_two_ops(cells: list[dict[str, Any]]) -> None:
        cells[4]["pipeline"].append(json.loads(json.dumps(cells[4]["pipeline"][0])))

    def pure_policy_port_mismatch(cells: list[dict[str, Any]]) -> None:
        cells[4]["provides"] = ["field.match.v1"]

    checks = [
        _selftest_case("duplicate-primitive", "primitive id 重复", mutate_basis=duplicate_primitive),
        _selftest_case("unknown-law", "laws 必须恰为 9 条闭集", mutate_basis=unknown_law),
        _selftest_case("unknown-kind", "kind 不在 effect_kinds/pure 中", mutate_basis=unknown_kind),
        _selftest_case("missing-evidence", "evidence 路径不存在", mutate_basis=missing_evidence),
        _selftest_case("basis-expansion", "H_basis 扩张", mutate_basis=basis_expansion),
        _selftest_case("basis-decrease", "H_basis 下降", mutate_basis=basis_decrease),
        _selftest_case("baseline-swap", "primitive_ids 与 baseline 不一致", mutate_baseline=baseline_swap),
        _selftest_case("recipe-unknown-ref", "basis_ref 不在基中", mutate_cells=unknown_basis_ref),
        _selftest_case("missing-license", "license 必填且非空", mutate_cells=missing_license),
        # ⚠️ 2026-10-21：`duplicate-provides` 死夹具被移除（实例端口可共享，
        #    ADR §4.8 裁决一）⇒ 判红点换成「同一切片被重复认领」。
        _selftest_case(
            "duplicate-slice-claim",
            "被重复认领",
            mutate_cells=duplicate_slice_claim,
        ),
        _selftest_case(
            "implements-empty-contract",
            "implements.contract 必填且非空",
            mutate_cells=implements_empty_contract,
        ),
        _selftest_case(
            "implements-missing-slice",
            "implements.slice 必填且非空",
            mutate_cells=implements_missing_slice,
        ),
        _selftest_case(
            "implements-unknown-key",
            "implements 含未知键",
            mutate_cells=implements_unknown_key,
        ),
        _selftest_case(
            "implements-not-object",
            "implements 必须是 object",
            mutate_cells=implements_not_object,
        ),
        _selftest_case(
            "unknown-primitive-kind",
            "primitive_kind 不在 effect_kinds/pure 中",
            mutate_cells=unknown_primitive_kind,
        ),
        _selftest_case(
            "pure-missing-pipeline",
            "term=p.pure.kernel 必须声明非空 pipeline",
            mutate_cells=pure_missing_pipeline,
        ),
        _selftest_case(
            "pure-unknown-pipeline-op",
            "pipeline[0].op 必须是",
            mutate_cells=pure_unknown_pipeline_op,
        ),
        _selftest_case(
            "pure-unknown-pipeline-param",
            "含未知参数",
            mutate_cells=pure_unknown_pipeline_param,
        ),
        _selftest_case(
            "pure-unknown-field-cmp",
            ".cmp 必须是",
            mutate_cells=pure_unknown_field_cmp,
        ),
        _selftest_case(
            "pure-field-missing-value",
            "必须带 value 参数",
            mutate_cells=pure_field_missing_value,
        ),
        _selftest_case(
            "pure-field-exists-with-value",
            "不得带 value 参数",
            mutate_cells=pure_field_exists_with_value,
        ),
        _selftest_case(
            "pure-field-value-type",
            "的 value 必须是数字",
            mutate_cells=pure_field_value_type,
        ),
        _selftest_case(
            "pure-field-len-value-negative",
            "必须是非负整数",
            mutate_cells=pure_field_len_value_negative,
        ),
        _selftest_case(
            "pure-field-len-value-float",
            "必须是非负整数",
            mutate_cells=pure_field_len_value_float,
        ),
        _selftest_case(
            "pure-field-len-missing-value",
            "必须带 value 参数",
            mutate_cells=pure_field_len_missing_value,
        ),
        _selftest_case(
            "pure-field-in-mixed-kinds",
            "元素类型必须一致",
            mutate_cells=pure_field_in_mixed_kinds,
        ),
        _selftest_case(
            "pure-port-verb-mismatch",
            "provides 必须恰为",
            mutate_cells=pure_port_verb_mismatch,
        ),
        _selftest_case(
            "pure-requires-not-empty",
            "不得声明 requires",
            mutate_cells=pure_requires_not_empty,
        ),
        _selftest_case(
            "pure-evict-not-lru",
            "cache.evict 必须是 lru",
            mutate_cells=pure_evict_not_lru,
        ),
        # ── `policy` 动词（纯策略）· 2026-10-21 ──────────────────────────
        _selftest_case(
            "pure-policy-unknown-param",
            "含未知参数",
            mutate_cells=pure_policy_unknown_param,
        ),
        _selftest_case(
            "pure-policy-rules-not-array",
            ".rules 必须是规则数组",
            mutate_cells=pure_policy_rules_not_array,
        ),
        _selftest_case(
            "pure-policy-rules-empty",
            ".rules 不得为空",
            mutate_cells=pure_policy_rules_empty,
        ),
        _selftest_case(
            "pure-policy-rule-unknown-key",
            "含未知键",
            mutate_cells=pure_policy_rule_unknown_key,
        ),
        _selftest_case(
            "pure-policy-rule-missing-id",
            ".id 必填且非空",
            mutate_cells=pure_policy_rule_missing_id,
        ),
        _selftest_case(
            "pure-policy-rule-missing-event",
            ".event 必填且非空",
            mutate_cells=pure_policy_rule_missing_event,
        ),
        _selftest_case(
            "pure-policy-rule-bad-action",
            ".action 必须是",
            mutate_cells=pure_policy_rule_bad_action,
        ),
        _selftest_case(
            "pure-policy-rule-contains-not-string",
            ".contains 必须是字符串",
            mutate_cells=pure_policy_rule_contains_not_string,
        ),
        _selftest_case(
            "pure-policy-mixed-with-field-match",
            "policy 动词的 pipeline 必须恰好 1 个 op",
            mutate_cells=pure_policy_mixed_with_field_match,
        ),
        _selftest_case(
            "pure-policy-two-ops",
            "policy 动词的 pipeline 必须恰好 1 个 op",
            mutate_cells=pure_policy_two_ops,
        ),
        _selftest_case(
            "pure-policy-port-mismatch",
            "provides 必须恰为",
            mutate_cells=pure_policy_port_mismatch,
        ),
    ]
    # cache overflow 需要同时改 basis 与 cells，单独跑。
    with tempfile.TemporaryDirectory(prefix="nt_basis_selftest_cache_") as tmp:
        root = Path(tmp)
        basis = copy.deepcopy(_base_basis())
        cells = copy.deepcopy(_base_cells())
        cache_overflow(basis, cells)
        basis_path, baseline_path, cells_dir = _write_fixture(
            root, basis, copy.deepcopy(_base_baseline()), cells
        )
        report = run_validation(basis_path, baseline_path, cells_dir, root)
        if not any("H_cache 超限" in item for item in report["failures"]):
            print("[selftest] dead cache-overflow: ⛔ GREEN/wrong (expected H_cache 超限)")
            checks.append(False)
        else:
            print("[selftest] dead cache-overflow: RED (expected)")
            checks.append(True)

    if all(checks):
        print(f"[selftest] PASS: {len(checks)} dead fixtures red, 1 alive green")
        return 0
    print("[selftest] FAIL: 至少一个夹具判错（门自身不可信）")
    return 1


# ── CLI ───────────────────────────────────────────────────────────────────


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="有限生成基 + CellManifest 棘轮门")
    parser.add_argument("--basis", default=str(DEFAULT_BASIS), help="基台账 JSON")
    parser.add_argument("--baseline", default=str(DEFAULT_BASELINE), help="棘轮基线 JSON")
    parser.add_argument("--cells", default=str(DEFAULT_CELLS), help="CellManifest 目录（可不存在）")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--strict", action="store_true", help="违规 exit 1（默认）")
    group.add_argument("--advisory", action="store_true", help="只报不拦，exit 0")
    parser.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    parser.add_argument("--selftest", action="store_true", help="合成死/活夹具自证")
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    report = run_validation(
        Path(args.basis),
        Path(args.baseline),
        Path(args.cells),
        ROOT,
        check_runtime_verbs=True,
    )
    failures = report["failures"]
    if args.json:
        print(
            json.dumps(
                {
                    "ok": not failures,
                    **report,
                },
                ensure_ascii=False,
                indent=2,
            )
        )
    else:
        print(
            "[basis] "
            f"effect_kinds={report['effect_kinds']} "
            f"primitives={report['primitives']} "
            f"laws={report['laws']} "
            f"H_basis={report['h_basis']} "
            f"baseline={report['baseline_h_basis']}"
        )
        cells = report["cells"]
        cells_label = (
            f"{cells['files']} files ({cells['recipes']} recipes, "
            f"{cells['primitives']} primitives)"
            if cells["present"]
            else "absent (P1 迁移未开始；允许)"
        )
        print(
            f"[basis] cache: recipes={report['h_cache']}/{report['max_recipes']}; "
            f"cell_manifests={cells_label}"
        )
        # 实例端口共享与契约切片认领**如实报出**（不藏：共享是 ADR 裁决一
        # 允许的形态，但它值得被看见 ⇒ 人工可核「谁共享了端口、谁认领了切片」）。
        shared = cells.get("shared_ports") or []
        if shared:
            for item in shared:
                print(
                    "[basis] 实例端口共享（ADR §4.8 裁决一：身份靠 recipe id）: "
                    f"{item['port']} <- {item['cells']}"
                )
        slices = cells.get("slices") or []
        if slices:
            print(f"[basis] 契约切片认领: {slices}")
        cross = report.get("verb_cross_check") or {}
        if cross.get("checked"):
            # 摘要行**不许在失败时说「逐字一致」**（非作者读 2026-10-20 实测缺陷）：
            # 交叉核对失败时 `checked` 仍为 True ⇒ 摘要行会打印「与门逐字一致」，
            # 紧接着又打印 FAIL ⇒ 同一屏里自相矛盾。
            # ⇒ 一致才写「逐字一致」；否则写「**不一致**」（门本身的判定一直是对的，
            #    撒谎的是这行摘要）。
            consistent = not any(
                "不一致" in failure for failure in failures
            )
            verdict = "与门逐字一致" if consistent else "**与门不一致**"
            print(
                "[basis] verb cross-check: 运行期 PURE_OPS="
                f"{cross.get('runtime_ops')} FIELD_CMP_OPS={cross.get('runtime_cmps')} "
                f"POLICY_ACTIONS={cross.get('runtime_policy_actions')}（{verdict}）"
            )
        elif cross.get("note"):
            print(f"[basis] verb cross-check: {cross['note']}")
        if failures:
            print(f"[basis] FAIL ({len(failures)})")
            for failure in failures:
                print(f"  - {failure}")
        else:
            print("[basis] PASS: 基集合与 baseline 一致，H_basis 未增")

    if failures and not args.advisory:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
