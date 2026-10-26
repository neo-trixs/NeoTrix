#!/usr/bin/env python3
"""注册闭包门 —— `check-registry-closure`（2026-10-20）

ADR：`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`
§7.2。

## 本门查什么（三处 B2/B5 式分叉）

1. **CrystalPlugin 登记闭包**：
   - 扫描 `nt_crystal_core/plugins/**/*.rs` 的 `impl ... CrystalPlugin for <Type>`；
   - 解析 `nt_plugin.rs` 的 `register_all_crystal_plugins()` 唯一登记数组；
   - 两侧类型集合必须逐项一致，数组长度必须等于登记项数；重复登记判红。
   - `nt_plugin.rs` 内的测试 impl 不计入生产集合（它是唯一登记点，不是插件）。
2. **SKILL.md 索引闭包**：
   - 磁盘上 `plugins/skills/**/SKILL.md` 与 `plugins/skills/index.json`
     的 `skill_index[*].file` 双向一致；
   - 顶层 `plugins/skills/SKILL.md` 是导航页（frontmatter 自述「非可执行 skill」），
     作为显式 root-nav 例外，不要求进 `skill_index`；
   - `config/plugin-manifest.toml` 的 `[family.skills].count` 必须等于磁盘文件数。
3. **market JSON 孪生**：
   - 编译期 `TRADE_MANIFEST` / `OFFICE_MANIFEST` 的每个 id 必须在
     `config/market-manifest.json` 有 JSON 孪生；
   - JSON 可含运行时新增条目（B5 的扩展点），但不得重复 id、不得空清单、
     不得缺字段；
   - `runtime_only` 必须为 0 并**判红**（2026-10-26 裁决）：只在 JSON 里
     出现的 id 没有 Rust 侧 `register_dispatcher` / `pairs` 登记，事实上
     不可执行；且 `runtime_manifest_entries()` 在 JSON 缺失/损坏时回退
     编译期常量 ⇒ 这些 id 对应的能力会凭空消失且不告警。
     B5 的收益不受影响：description / tags / input_schema / executability
     仍可只在 JSON 改，只有 **id 增删**要求两侧同时动。

## 刻意不查什么

- 不启动 Rust、不跑 `register_all_crystal_plugins()`；这是纯文本静态闭包，
  运行期登记失败由 serve 的 fail-open 报告负责。
- 仓库当前没有 `ManifestPlugin` trait（`rg 'trait ManifestPlugin'` 零命中）；
  manifest 路径由 market JSON 孪生覆盖，不伪造一个不存在的 trait 检查。
- 不重复 `check-skill-gate.sh` 的 frontmatter/license/triggers 检查；本门只查
  「文件 ↔ 索引」覆盖，避免与既有门产生第二套判据。

## 用法

    python3 plugins/scripts/ops/nt_registry_audit.py --strict
    python3 plugins/scripts/ops/nt_registry_audit.py --advisory
    python3 plugins/scripts/ops/nt_registry_audit.py --json
    python3 plugins/scripts/ops/nt_registry_audit.py --selftest
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

ROOT = Path(__file__).resolve().parents[3]
PLUGIN_DIR_REL = Path("neotrix-core/src/l5_cognition/nt_crystal_core/plugins")
REGISTRY_REL = PLUGIN_DIR_REL / "nt_plugin.rs"
SKILLS_REL = Path("plugins/skills")
SKILL_INDEX_REL = SKILLS_REL / "index.json"
PLUGIN_MANIFEST_REL = Path("config/plugin-manifest.toml")
MARKET_JSON_REL = Path("config/market-manifest.json")
MARKET_RS_REL = Path("crates/nt-core-capability-tree/src/market.rs")

IMPL_RE = re.compile(
    r"impl\s+(?:[A-Za-z_][A-Za-z0-9_]*::)*CrystalPlugin\s+for\s+([A-Za-z_][A-Za-z0-9_]*)"
)
REGISTERED_RE = re.compile(r"&\s*super::[A-Za-z_][A-Za-z0-9_]*::([A-Za-z_][A-Za-z0-9_]*)")
ARRAY_LEN_RE = re.compile(r"\[\s*&dyn\s+CrystalPlugin\s*;\s*(\d+)\s*\]")
MARKET_ID_RE = re.compile(r'\bid\s*:\s*"([^"]+)"')

DOMAINS = {
    "core",
    "mind",
    "memory",
    "world",
    "act",
    "shield",
    "io",
    "meta",
    "nexus",
    "governance",
    "repair",
}
EXECUTABILITY = {"declared_only", "executable", "scaffold"}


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


def _match_balanced(text: str, start: int, open_ch: str, close_ch: str) -> int:
    """从 text[start] 的 open_ch 开始，返回匹配的 close_ch 下标（含注释/字符串的简化处理）。"""
    depth = 0
    in_str = False
    in_line_comment = False
    in_block_comment = False
    i = start
    while i < len(text):
        ch = text[i]
        nxt = text[i + 1] if i + 1 < len(text) else ""
        if in_line_comment:
            if ch == "\n":
                in_line_comment = False
            i += 1
            continue
        if in_block_comment:
            if ch == "*" and nxt == "/":
                in_block_comment = False
                i += 2
                continue
            i += 1
            continue
        if in_str:
            if ch == "\\":
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == "/" and nxt == "/":
            in_line_comment = True
            i += 2
            continue
        if ch == "/" and nxt == "*":
            in_block_comment = True
            i += 2
            continue
        if ch == '"':
            in_str = True
            i += 1
            continue
        if ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def _parse_crystal_impls(root: Path, failures: list[str]) -> dict[str, Any]:
    plugin_dir = root / PLUGIN_DIR_REL
    if not plugin_dir.is_dir():
        _fail(failures, f"插件目录不存在: {plugin_dir}")
        return {"files": 0, "types": []}
    by_file: dict[str, list[str]] = {}
    for path in sorted(plugin_dir.rglob("*.rs")):
        if path.name in {"mod.rs", "nt_plugin.rs"}:
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        names = IMPL_RE.findall(text)
        if names:
            by_file[str(path.relative_to(root))] = names
    all_types = [name for names in by_file.values() for name in names]
    dup = _dups(all_types)
    if dup:
        _fail(failures, f"CrystalPlugin impl 类型重复: {dup}")
    return {"files": len(by_file), "types": all_types, "by_file": by_file}


def _parse_registration(root: Path, failures: list[str]) -> dict[str, Any]:
    path = root / REGISTRY_REL
    if not path.is_file():
        _fail(failures, f"登记点不存在: {path}")
        return {"declared_len": 0, "types": [], "found": False}
    text = path.read_text(encoding="utf-8", errors="replace")
    fn = text.find("pub fn register_all_crystal_plugins")
    if fn < 0:
        _fail(failures, "nt_plugin.rs 缺少 pub fn register_all_crystal_plugins")
        return {"declared_len": 0, "types": [], "found": False}
    type_start = text.find("[", fn)
    if type_start < 0:
        _fail(failures, "register_all_crystal_plugins 内缺少登记数组类型")
        return {"declared_len": 0, "types": [], "found": False}
    type_end = _match_balanced(text, type_start, "[", "]")
    if type_end < 0:
        _fail(failures, "登记数组类型括号不闭合")
        return {"declared_len": 0, "types": [], "found": False}
    type_text = text[type_start : type_end + 1]
    len_match = ARRAY_LEN_RE.search(type_text)
    declared_len = int(len_match.group(1)) if len_match else -1
    if declared_len < 0:
        _fail(failures, "登记数组缺少 [&dyn CrystalPlugin; N] 长度声明")
    array_start = text.find("[", type_end + 1)
    if array_start < 0:
        _fail(failures, "register_all_crystal_plugins 内缺少登记数组字面量")
        return {"declared_len": declared_len, "types": [], "found": False}
    array_end = _match_balanced(text, array_start, "[", "]")
    if array_end < 0:
        _fail(failures, "register_all_crystal_plugins 登记数组括号不闭合")
        return {"declared_len": declared_len, "types": [], "found": False}
    array_text = text[array_start : array_end + 1]
    registered = REGISTERED_RE.findall(array_text)
    dup = _dups(registered)
    if dup:
        _fail(failures, f"登记数组重复类型: {dup}")
    if declared_len >= 0 and declared_len != len(registered):
        _fail(
            failures,
            f"登记数组长度声明 {declared_len} != 实际登记项 {len(registered)}",
        )
    return {
        "declared_len": declared_len,
        "types": registered,
        "found": True,
    }


def _parse_skill_index(root: Path, failures: list[str]) -> dict[str, Any]:
    skills_dir = root / SKILLS_REL
    index_path = root / SKILL_INDEX_REL
    if not skills_dir.is_dir():
        _fail(failures, f"技能目录不存在: {skills_dir}")
        return {"files": 0, "indexed": 0, "root_nav": None}
    files = {
        path.relative_to(skills_dir).as_posix()
        for path in skills_dir.rglob("SKILL.md")
    }
    root_nav = "SKILL.md" if "SKILL.md" in files else None
    if root_nav is None:
        _fail(failures, "缺少顶层 plugins/skills/SKILL.md 导航页")
    if not index_path.is_file():
        _fail(failures, f"技能索引不存在: {index_path}")
        return {"files": len(files), "indexed": 0, "root_nav": root_nav}
    try:
        doc = _load_json(index_path)
    except (OSError, json.JSONDecodeError) as exc:
        _fail(failures, f"技能索引读取/解析失败: {exc}")
        return {"files": len(files), "indexed": 0, "root_nav": root_nav}
    if not isinstance(doc, dict):
        _fail(failures, "技能索引顶层必须是 object")
        return {"files": len(files), "indexed": 0, "root_nav": root_nav}
    skill_index = doc.get("skill_index")
    if not isinstance(skill_index, dict) or not skill_index:
        _fail(failures, "技能索引 skill_index 必须是非空 object")
        skill_index = {}
    indexed: set[str] = set()
    for key, value in skill_index.items():
        if not isinstance(value, dict) or not _nonempty_str(value.get("file")):
            _fail(failures, f"skill_index[{key!r}].file 必填且非空")
            continue
        indexed.add(value["file"])
    expected = files - ({root_nav} if root_nav else set())
    missing = sorted(expected - indexed)
    phantom = sorted(indexed - files)
    if missing:
        _fail(failures, f"磁盘 SKILL.md 未索引: {missing}")
    if phantom:
        _fail(failures, f"索引指向不存在的 SKILL.md: {phantom}")

    manifest_path = root / PLUGIN_MANIFEST_REL
    declared_count = -1
    if manifest_path.is_file():
        text = manifest_path.read_text(encoding="utf-8", errors="replace")
        block_match = re.search(
            r"\[family\.skills\](.*?)(?=\n\[family\.|\Z)", text, re.S
        )
        if not block_match:
            _fail(failures, "config/plugin-manifest.toml 缺少 [family.skills] 族")
        else:
            count_match = re.search(r"^count\s*=\s*(\d+)\b", block_match.group(1), re.M)
            if not count_match:
                _fail(failures, "config/plugin-manifest.toml [family.skills] 缺少 count")
            else:
                declared_count = int(count_match.group(1))
                if declared_count != len(files):
                    _fail(
                        failures,
                        f"[family.skills].count={declared_count} != 磁盘 SKILL.md 数 {len(files)}",
                    )
    else:
        _fail(failures, f"插件清单不存在: {manifest_path}")

    return {
        "files": len(files),
        "indexed": len(indexed),
        "root_nav": root_nav,
        "declared_count": declared_count,
    }


def _parse_market(root: Path, failures: list[str]) -> dict[str, Any]:
    json_path = root / MARKET_JSON_REL
    rs_path = root / MARKET_RS_REL
    if not json_path.is_file():
        _fail(failures, f"market JSON 不存在: {json_path}")
        return {"json": 0, "compiled": 0, "runtime_only": 0}
    try:
        entries = _load_json(json_path)
    except (OSError, json.JSONDecodeError) as exc:
        _fail(failures, f"market JSON 读取/解析失败: {exc}")
        return {"json": 0, "compiled": 0, "runtime_only": 0}
    if not isinstance(entries, list) or not entries:
        _fail(failures, "market JSON 必须是非空数组（拒绝空清单覆盖编译期清单）")
        entries = []
    json_ids: list[str] = []
    for i, entry in enumerate(entries):
        label = f"market_manifest[{i}]"
        if not isinstance(entry, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        eid = entry.get("id")
        if not _nonempty_str(eid):
            _fail(failures, f"{label}.id 必填且非空")
        else:
            json_ids.append(eid)
        domain = entry.get("domain")
        if domain not in DOMAINS:
            _fail(failures, f"{label}.domain 不在 Domain 闭集: {domain!r}")
        for field in ("category", "description"):
            if not _nonempty_str(entry.get(field)):
                _fail(failures, f"{label}.{field} 必填且非空")
        if entry.get("executability") not in EXECUTABILITY:
            _fail(failures, f"{label}.executability 不在闭集: {entry.get('executability')!r}")
        if not _str_list(entry.get("tags")):
            _fail(failures, f"{label}.tags 必须是字符串数组")
        schema = entry.get("input_schema")
        if schema is not None and not isinstance(schema, dict):
            _fail(failures, f"{label}.input_schema 必须是 object 或 null")
    dup_json = _dups(json_ids)
    if dup_json:
        _fail(failures, f"market JSON id 重复: {dup_json}")

    compiled_ids: list[str] = []
    if not rs_path.is_file():
        _fail(failures, f"market.rs 不存在: {rs_path}")
    else:
        text = rs_path.read_text(encoding="utf-8", errors="replace")
        for const_name in ("TRADE_MANIFEST", "OFFICE_MANIFEST"):
            marker = f"pub const {const_name}"
            start = text.find(marker)
            if start < 0:
                _fail(failures, f"market.rs 缺少 {const_name}")
                continue
            value_marker = text.find("= &[", start)
            if value_marker < 0:
                _fail(failures, f"market.rs {const_name} 缺少数组字面量")
                continue
            bracket = value_marker + 2
            end = _match_balanced(text, bracket, "[", "]")
            if end < 0:
                _fail(failures, f"market.rs {const_name} 数组括号不闭合")
                continue
            compiled_ids.extend(MARKET_ID_RE.findall(text[bracket : end + 1]))
    dup_compiled = _dups(compiled_ids)
    if dup_compiled:
        _fail(failures, f"编译期 market id 重复: {dup_compiled}")
    missing_twin = sorted(set(compiled_ids) - set(json_ids))
    if missing_twin:
        _fail(failures, f"编译期 market 条目缺 JSON 孪生: {missing_twin}")
    runtime_only = sorted(set(json_ids) - set(compiled_ids))
    if runtime_only:
        # 单向断言（编译期 ⊆ JSON）会放行这一侧 ⇒ 回退时凭空丢能力。
        _fail(
            failures,
            "market JSON 有编译期清单没有的 id（JSON 缺失/损坏回退时这些能力凭空消失）: "
            + ", ".join(runtime_only),
        )

    return {
        "json": len(json_ids),
        "compiled": len(compiled_ids),
        "runtime_only": len(runtime_only),
        "runtime_only_ids": runtime_only,
    }


def run_validation(root: Path) -> dict[str, Any]:
    failures: list[str] = []
    impls = _parse_crystal_impls(root, failures)
    registration = _parse_registration(root, failures)
    impl_types = impls.get("types", [])
    reg_types = registration.get("types", [])
    impl_set = set(impl_types)
    reg_set = set(reg_types)
    missing = sorted(impl_set - reg_set)
    extra = sorted(reg_set - impl_set)
    if missing:
        _fail(failures, f"有 impl CrystalPlugin 但未登记: {missing}")
    if extra:
        _fail(failures, f"登记了但没有 impl CrystalPlugin: {extra}")
    if len(impl_types) != len(reg_types):
        _fail(
            failures,
            f"impl 数 {len(impl_types)} != 登记数 {len(reg_types)}"
            + ("（登记数组可能漏项/多项）" if not missing and not extra else ""),
        )

    skills = _parse_skill_index(root, failures)
    market = _parse_market(root, failures)
    return {
        "failures": failures,
        "crystal_plugins": {
            "impls": len(impl_types),
            "registered": len(reg_types),
            "declared_len": registration.get("declared_len", -1),
            "files": impls.get("files", 0),
        },
        "skills": skills,
        "market": market,
    }


# ── selftest ──────────────────────────────────────────────────────────────

FIXTURE_REGISTRY = """\
pub fn register_all_crystal_plugins() -> Vec<String> {
    let plugs: [&dyn CrystalPlugin; 2] = [
        &super::alpha::AlphaPlugin,
        &super::beta::BetaPlugin,
    ];
    let mut skipped = Vec::new();
    for p in plugs {
        if let Err(e) = register_crystal_plugin(p) {
            skipped.push(format!("{}: {e}", p.plugin_id()));
        }
    }
    skipped
}
"""

FIXTURE_IMPL = """\
pub struct {name};

impl super::nt_plugin::CrystalPlugin for {name} {{
    fn plugin_id(&self) -> &'static str {{ "{lower}" }}
}}
"""

FIXTURE_MARKET_RS = """\
pub const TRADE_MANIFEST: &[ManifestEntry] = &[
    ManifestEntry {
        id: "NT-MEMORY::trade::alpha",
        domain: Domain::Memory,
        category: "trade/alpha",
        description: "alpha",
        executability: Executability::Executable,
        tags: &["alpha"],
        input_schema_json: None,
    },
];

pub const OFFICE_MANIFEST: &[ManifestEntry] = &[];
"""


def _write_fixture(root: Path) -> None:
    plugin_dir = root / PLUGIN_DIR_REL
    plugin_dir.mkdir(parents=True, exist_ok=True)
    (plugin_dir / "nt_plugin.rs").write_text(FIXTURE_REGISTRY, encoding="utf-8")
    for name, lower in (("AlphaPlugin", "alpha"), ("BetaPlugin", "beta")):
        (plugin_dir / f"{lower}.rs").write_text(
            FIXTURE_IMPL.format(name=name, lower=lower), encoding="utf-8"
        )
    skills_dir = root / SKILLS_REL
    (skills_dir / "alpha").mkdir(parents=True, exist_ok=True)
    (skills_dir / "beta").mkdir(parents=True, exist_ok=True)
    (skills_dir / "SKILL.md").write_text(
        "---\nname: skills\ndescription: 非可执行 skill\n---\n", encoding="utf-8"
    )
    (skills_dir / "alpha" / "SKILL.md").write_text("---\nname: alpha\n---\n", encoding="utf-8")
    (skills_dir / "beta" / "SKILL.md").write_text("---\nname: beta\n---\n", encoding="utf-8")
    (skills_dir / "index.json").write_text(
        json.dumps(
            {
                "skill_index": {
                    "alpha": {"file": "alpha/SKILL.md"},
                    "beta": {"file": "beta/SKILL.md"},
                }
            }
        ),
        encoding="utf-8",
    )
    config_dir = root / "config"
    config_dir.mkdir(parents=True, exist_ok=True)
    (config_dir / "plugin-manifest.toml").write_text(
        "[family.skills]\ncount = 3\n", encoding="utf-8"
    )
    (config_dir / "market-manifest.json").write_text(
        json.dumps(
            [
                {
                    "id": "NT-MEMORY::trade::alpha",
                    "domain": "memory",
                    "category": "trade/alpha",
                    "description": "alpha",
                    "executability": "executable",
                    "tags": ["alpha"],
                    "input_schema": None,
                }
            ]
        ),
        encoding="utf-8",
    )
    market_rs = root / MARKET_RS_REL
    market_rs.parent.mkdir(parents=True, exist_ok=True)
    market_rs.write_text(FIXTURE_MARKET_RS, encoding="utf-8")


def _selftest_case(
    name: str,
    expect: str,
    mutate: Callable[[Path], None],
) -> bool:
    with tempfile.TemporaryDirectory(prefix="nt_registry_selftest_") as tmp:
        root = Path(tmp)
        _write_fixture(root)
        mutate(root)
        report = run_validation(root)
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
    with tempfile.TemporaryDirectory(prefix="nt_registry_selftest_live_") as tmp:
        root = Path(tmp)
        _write_fixture(root)
        report = run_validation(root)
        if report["failures"]:
            print("[selftest] alive: ⛔ RED (expected GREEN)")
            for failure in report["failures"]:
                print(f"    - {failure}")
            return 1
        print("[selftest] alive: GREEN (expected)")

    def unregistered_impl(root: Path) -> None:
        (root / PLUGIN_DIR_REL / "gamma.rs").write_text(
            FIXTURE_IMPL.format(name="GammaPlugin", lower="gamma"), encoding="utf-8"
        )

    def registered_missing_impl(root: Path) -> None:
        path = root / REGISTRY_REL
        text = path.read_text(encoding="utf-8").replace(
            "&super::beta::BetaPlugin,", "&super::gamma::GammaPlugin,"
        )
        path.write_text(text, encoding="utf-8")

    def declared_len_mismatch(root: Path) -> None:
        path = root / REGISTRY_REL
        text = path.read_text(encoding="utf-8").replace(
            "&dyn CrystalPlugin; 2", "&dyn CrystalPlugin; 3"
        )
        path.write_text(text, encoding="utf-8")

    def duplicate_registration(root: Path) -> None:
        path = root / REGISTRY_REL
        text = path.read_text(encoding="utf-8").replace(
            "&super::beta::BetaPlugin,", "&super::alpha::AlphaPlugin,"
        )
        path.write_text(text, encoding="utf-8")

    def unindexed_skill(root: Path) -> None:
        path = root / SKILLS_REL / "gamma"
        path.mkdir()
        (path / "SKILL.md").write_text("---\nname: gamma\n---\n", encoding="utf-8")

    def phantom_index(root: Path) -> None:
        path = root / SKILL_INDEX_REL
        doc = _load_json(path)
        doc["skill_index"]["gamma"] = {"file": "gamma/SKILL.md"}
        path.write_text(json.dumps(doc), encoding="utf-8")

    def skills_count_mismatch(root: Path) -> None:
        path = root / PLUGIN_MANIFEST_REL
        path.write_text("[family.skills]\ncount = 4\n", encoding="utf-8")

    def market_missing_twin(root: Path) -> None:
        path = root / MARKET_JSON_REL
        doc = _load_json(path)
        doc[0]["id"] = "NT-MEMORY::trade::beta"
        path.write_text(json.dumps(doc), encoding="utf-8")

    def market_duplicate(root: Path) -> None:
        path = root / MARKET_JSON_REL
        doc = _load_json(path)
        doc.append(dict(doc[0]))
        path.write_text(json.dumps(doc), encoding="utf-8")

    def market_runtime_only(root: Path) -> None:
        path = root / MARKET_JSON_REL
        doc = _load_json(path)
        extra = dict(doc[0])
        extra["id"] = "NT-MEMORY::trade::gamma"
        doc.append(extra)
        path.write_text(json.dumps(doc), encoding="utf-8")

    checks = [
        _selftest_case("unregistered-impl", "未登记", unregistered_impl),
        _selftest_case("registered-missing-impl", "没有 impl", registered_missing_impl),
        _selftest_case("declared-len-mismatch", "长度声明", declared_len_mismatch),
        _selftest_case("duplicate-registration", "登记数组重复类型", duplicate_registration),
        _selftest_case("unindexed-skill", "未索引", unindexed_skill),
        _selftest_case("phantom-index", "索引指向不存在", phantom_index),
        _selftest_case("skills-count-mismatch", "!= 磁盘 SKILL.md 数", skills_count_mismatch),
        _selftest_case("market-missing-twin", "缺 JSON 孪生", market_missing_twin),
        _selftest_case("market-duplicate", "market JSON id 重复", market_duplicate),
        _selftest_case("market-runtime-only", "编译期清单没有", market_runtime_only),
    ]
    if all(checks):
        print(f"[selftest] PASS: {len(checks)} dead fixtures red, 1 alive green")
        return 0
    print("[selftest] FAIL: 至少一个夹具判错（门自身不可信）")
    return 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="注册闭包门（CrystalPlugin/SKILL/market 孪生）")
    parser.add_argument("--root", default=str(ROOT), help="仓库根（selftest/隔离调试用）")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--strict", action="store_true", help="违规 exit 1（默认）")
    group.add_argument("--advisory", action="store_true", help="只报不拦，exit 0")
    parser.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    parser.add_argument("--selftest", action="store_true", help="合成死/活夹具自证")
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    report = run_validation(Path(args.root))
    failures = report["failures"]
    if args.json:
        print(json.dumps({"ok": not failures, **report}, ensure_ascii=False, indent=2))
    else:
        plugins = report["crystal_plugins"]
        skills = report["skills"]
        market = report["market"]
        print(
            "[registry] "
            f"crystal_plugins: impls={plugins['impls']} registered={plugins['registered']} "
            f"declared={plugins['declared_len']} files={plugins['files']}; "
            f"skills: files={skills['files']} indexed={skills['indexed']} "
            f"root_nav={skills['root_nav']}; "
            f"market: json={market['json']} compiled={market['compiled']} "
            f"runtime_only={market['runtime_only']}"
        )
        if failures:
            print(f"[registry] FAIL ({len(failures)})")
            for failure in failures:
                print(f"  - {failure}")
        else:
            print("[registry] PASS: CrystalPlugin 登记 / SKILL.md 索引 / market JSON 孪生全部闭合")

    if failures and not args.advisory:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
