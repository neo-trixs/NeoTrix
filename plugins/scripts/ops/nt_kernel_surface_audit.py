#!/usr/bin/env python3
"""内核表面棘轮门 —— `check-kernel-surface`（2026-10-20）

ADR：`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`
§3.2（K1 的 9 个稳定端口）/ §7.2（棘轮门）。

## 判据

1. **端口集合闭集**：`config/kernel-surface.json` 必须恰有 9 个端口
   （`store/event/model/tool/dispatch/trace/policy/clock/config`），
   id 唯一、版本 `v1`、职责非空；新增端口 = ADR，门先红。
2. **锚点真实**：非 external 端口至少 1 个 anchor 文件且路径必须存在；
   `external` 端口必须无 anchor、无 trait、有 evidence。
3. **状态与实现一致**：
   - `materialized`：至少声明 1 个 trait；
   - `module-only`：无 trait，但有 anchor（现有模块承接、尚未抽 trait）；
   - `external`：无 anchor/trait（std/chrono 等宿主承接）。
   声明的 trait 必须能在 anchor 文件里找到 `pub trait <Name>`。
4. **trait 棘轮**：baseline 记录每个 anchor 文件的 `pub trait` 快照；
   当前文件出现 **新** trait ⇒ 红（有人把新端口塞回内核）。
   删除 trait 不红（只减不增），但若它是端口声明 trait，第 3 条会红。
5. **baseline 覆盖**：baseline 必须覆盖 manifest 的每个 anchor 文件，
   且 `port_ids` 与 manifest 集合逐项一致；否则先更新 baseline 再谈通过。

## 刻意不查什么

- ⛔ 不扫描整个 `neotrix-core` 的 `pub trait`。那会把内部辅助 trait 全算成端口，
  产生大量误报并训练人忽略门。本门只扫 **manifest 声明的 K1 端口锚文件**；
  新增端口必须落在这组锚文件里，否则它连“端口”都没登记。
- ⛔ 不检查 trait 方法签名/值类型/Result 约束（完整端口契约检查需要 Rust 类型系统，
  属 P2）。本门只保证「端口集合不偷偷扩张 + 声明 trait 真实存在」。
- ⛔ 不把 `materialized=7/9`（tool=module-only, clock=external）伪装成 9/9；
  输出会如实报告缺口。

## 用法

    python3 plugins/scripts/ops/nt_kernel_surface_audit.py --strict
    python3 plugins/scripts/ops/nt_kernel_surface_audit.py --advisory
    python3 plugins/scripts/ops/nt_kernel_surface_audit.py --json
    python3 plugins/scripts/ops/nt_kernel_surface_audit.py --selftest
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
DEFAULT_MANIFEST = ROOT / "config" / "kernel-surface.json"
DEFAULT_BASELINE = ROOT / "config" / "kernel-surface-baseline.json"

MANIFEST_SCHEMA = "nt.kernel-surface/v1"
BASELINE_SCHEMA = "nt.kernel-surface-baseline/v1"
EXPECTED_PORTS = [
    "store",
    "event",
    "model",
    "tool",
    "dispatch",
    "trace",
    "policy",
    "clock",
    "config",
]
PORT_STATUSES = {"materialized", "module-only", "external"}
TRAIT_RE = re.compile(r"^pub trait\s+([A-Za-z_][A-Za-z0-9_]*)", re.M)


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


def _scan_traits(path: Path) -> set[str]:
    text = path.read_text(encoding="utf-8", errors="replace")
    return set(TRAIT_RE.findall(text))


def validate_surface(
    manifest: Any,
    baseline: Any,
    root: Path,
    failures: list[str],
) -> dict[str, Any]:
    summary: dict[str, Any] = {
        "ports": 0,
        "materialized": 0,
        "module_only": 0,
        "external": 0,
        "scanned_traits": 0,
        "new_traits": 0,
        "removed_traits": 0,
    }
    if not isinstance(manifest, dict):
        _fail(failures, "manifest 顶层必须是 object")
        return summary
    if manifest.get("schema") != MANIFEST_SCHEMA:
        _fail(
            failures,
            f"manifest.schema 必须是 {MANIFEST_SCHEMA}，实得 {manifest.get('schema')!r}",
        )
    ports = manifest.get("ports")
    if not isinstance(ports, list):
        _fail(failures, "manifest.ports 必须是 array")
        ports = []
    if len(ports) != 9:
        _fail(failures, f"内核端口必须恰为 9 个，实得 {len(ports)}")
    summary["ports"] = len(ports)

    port_ids: list[str] = []
    port_by_id: dict[str, dict[str, Any]] = {}
    anchor_files: set[str] = set()
    for i, port in enumerate(ports):
        label = f"ports[{i}]"
        if not isinstance(port, dict):
            _fail(failures, f"{label} 必须是 object")
            continue
        pid = port.get("id")
        if not _nonempty_str(pid):
            _fail(failures, f"{label}.id 必填且非空")
            continue
        label = f"port {pid}"
        port_ids.append(pid)
        port_by_id[pid] = port
        if not _nonempty_str(port.get("name")):
            _fail(failures, f"{label}: name 必填且非空")
        if port.get("version") != "v1":
            _fail(failures, f"{label}: version 必须是 v1，实得 {port.get('version')!r}")
        if not _nonempty_str(port.get("responsibility")):
            _fail(failures, f"{label}: responsibility 必填且非空")
        status = port.get("status")
        if status not in PORT_STATUSES:
            _fail(failures, f"{label}: status 必须是 {sorted(PORT_STATUSES)} 之一")
            continue
        anchors = port.get("anchors")
        if not isinstance(anchors, list) or not all(isinstance(a, str) for a in anchors):
            _fail(failures, f"{label}: anchors 必须是字符串数组")
            anchors = []
        if _dups(anchors):
            _fail(failures, f"{label}: anchors 含重复路径: {_dups(anchors)}")
        traits = port.get("traits")
        if not isinstance(traits, list) or not all(isinstance(t, str) for t in traits):
            _fail(failures, f"{label}: traits 必须是字符串数组")
            traits = []
        if _dups(traits):
            _fail(failures, f"{label}: traits 含重复项: {_dups(traits)}")

        if status == "external":
            if anchors:
                _fail(failures, f"{label}: external 不得声明 anchors")
            if traits:
                _fail(failures, f"{label}: external 不得声明 traits")
            if not _nonempty_str(port.get("evidence")):
                _fail(failures, f"{label}: external 必须声明 evidence")
            summary["external"] += 1
            continue

        if not anchors:
            _fail(failures, f"{label}: 非 external 端口至少需要 1 个 anchor")
            continue
        for anchor in anchors:
            path = root / anchor
            if not path.is_file():
                _fail(failures, f"{label}: anchor 不存在: {anchor}")
            else:
                anchor_files.add(anchor)
        scanned: set[str] = set()
        for anchor in anchors:
            path = root / anchor
            if path.is_file():
                scanned |= _scan_traits(path)
        for trait in traits:
            if trait not in scanned:
                _fail(failures, f"{label}: 声明 trait 不存在于 anchor 文件: {trait}")
        if status == "materialized":
            if not traits:
                _fail(failures, f"{label}: materialized 必须至少声明 1 个 trait")
            summary["materialized"] += 1
        elif status == "module-only":
            if traits:
                _fail(failures, f"{label}: module-only 不得声明 traits（有 trait 就应为 materialized）")
            summary["module_only"] += 1

    dup_ids = _dups(port_ids)
    if dup_ids:
        _fail(failures, f"端口 id 重复: {dup_ids}")
    if set(port_ids) != set(EXPECTED_PORTS):
        plus = sorted(set(port_ids) - set(EXPECTED_PORTS))
        minus = sorted(set(EXPECTED_PORTS) - set(port_ids))
        _fail(failures, f"端口集合必须恰为 {EXPECTED_PORTS}: +{plus} -{minus}")

    # baseline 棘轮
    if not isinstance(baseline, dict):
        _fail(failures, "baseline 顶层必须是 object")
        return summary
    if baseline.get("schema") != BASELINE_SCHEMA:
        _fail(
            failures,
            f"baseline.schema 必须是 {BASELINE_SCHEMA}，实得 {baseline.get('schema')!r}",
        )
    saved_ports = baseline.get("port_ids")
    if not _str_list(saved_ports):
        _fail(failures, "baseline.port_ids 必须是字符串数组")
    else:
        if set(saved_ports) != set(port_ids):
            plus = sorted(set(port_ids) - set(saved_ports))
            minus = sorted(set(saved_ports) - set(port_ids))
            _fail(failures, f"baseline.port_ids 与当前端口不一致: +{plus} -{minus}")
        if len(saved_ports) != len(set(saved_ports)):
            _fail(failures, "baseline.port_ids 含重复项")
    saved_traits = baseline.get("traits")
    if not isinstance(saved_traits, dict):
        _fail(failures, "baseline.traits 必须是 object")
        return summary
    for anchor in sorted(anchor_files):
        if anchor not in saved_traits:
            _fail(failures, f"baseline 未覆盖 anchor 文件: {anchor}（先更新 baseline 快照）")
    for anchor, saved in sorted(saved_traits.items()):
        if not _str_list(saved):
            _fail(failures, f"baseline.traits[{anchor!r}] 必须是字符串数组")
            continue
        if len(saved) != len(set(saved)):
            _fail(failures, f"baseline.traits[{anchor!r}] 含重复项")
        path = root / anchor
        if not path.is_file():
            _fail(failures, f"baseline trait 文件不存在: {anchor}")
            continue
        current = _scan_traits(path)
        saved_set = set(saved)
        new = sorted(current - saved_set)
        removed = sorted(saved_set - current)
        summary["scanned_traits"] += len(current)
        summary["new_traits"] += len(new)
        summary["removed_traits"] += len(removed)
        if new:
            _fail(
                failures,
                f"新增内核 trait（只减不增）: {anchor}: {new}"
                "（新增端口需 ADR + 显式更新 baseline）",
            )
    return summary


def run_validation(manifest_path: Path, baseline_path: Path, root: Path) -> dict[str, Any]:
    failures: list[str] = []
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return {
            "failures": [f"读取 manifest 失败 ({manifest_path}): {exc}"],
            "ports": 0,
            "materialized": 0,
            "module_only": 0,
            "external": 0,
            "scanned_traits": 0,
            "new_traits": 0,
            "removed_traits": 0,
        }
    try:
        baseline = json.loads(baseline_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        baseline = None
        failures.append(f"读取 baseline 失败 ({baseline_path}): {exc}")
    summary = validate_surface(manifest, baseline, root, failures)
    summary["failures"] = failures
    return summary


# ── selftest ──────────────────────────────────────────────────────────────


def _fixture_manifest() -> dict[str, Any]:
    ports = []
    for pid in EXPECTED_PORTS:
        if pid == "store":
            ports.append(
                {
                    "id": pid,
                    "name": "Store",
                    "version": "v1",
                    "responsibility": "fixture store",
                    "status": "materialized",
                    "anchors": ["a.rs"],
                    "traits": ["A1"],
                }
            )
        elif pid == "event":
            ports.append(
                {
                    "id": pid,
                    "name": "Event",
                    "version": "v1",
                    "responsibility": "fixture event",
                    "status": "materialized",
                    "anchors": ["b.rs"],
                    "traits": ["B1"],
                }
            )
        elif pid == "tool":
            ports.append(
                {
                    "id": pid,
                    "name": "Tool",
                    "version": "v1",
                    "responsibility": "fixture tool module",
                    "status": "module-only",
                    "anchors": ["b.rs"],
                    "traits": [],
                }
            )
        else:
            ports.append(
                {
                    "id": pid,
                    "name": pid.title(),
                    "version": "v1",
                    "responsibility": f"fixture {pid} external",
                    "status": "external",
                    "anchors": [],
                    "traits": [],
                    "evidence": "fixture host",
                }
            )
    return {"schema": MANIFEST_SCHEMA, "version": "selftest", "ports": ports}


def _fixture_baseline() -> dict[str, Any]:
    return {
        "schema": BASELINE_SCHEMA,
        "updated": "selftest",
        "port_ids": list(EXPECTED_PORTS),
        "traits": {"a.rs": ["A1"], "b.rs": ["B1"]},
    }


def _write_fixture(
    root: Path,
    manifest: dict[str, Any],
    baseline: dict[str, Any],
    a_traits: list[str] | None = None,
    b_traits: list[str] | None = None,
) -> tuple[Path, Path]:
    root.mkdir(parents=True, exist_ok=True)
    (root / "a.rs").write_text(
        "\n".join(f"pub trait {name} {{}}" for name in (a_traits or ["A1"])) + "\n",
        encoding="utf-8",
    )
    (root / "b.rs").write_text(
        "\n".join(f"pub trait {name} {{}}" for name in (b_traits or ["B1"])) + "\n",
        encoding="utf-8",
    )
    manifest_path = root / "manifest.json"
    baseline_path = root / "baseline.json"
    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf-8")
    baseline_path.write_text(json.dumps(baseline, ensure_ascii=False), encoding="utf-8")
    return manifest_path, baseline_path


def _selftest_case(
    name: str,
    expect: str,
    mutate_manifest: Callable[[dict[str, Any]], None] | None = None,
    mutate_baseline: Callable[[dict[str, Any]], None] | None = None,
    mutate_files: Callable[[Path], None] | None = None,
) -> bool:
    with tempfile.TemporaryDirectory(prefix="nt_kernel_selftest_") as tmp:
        root = Path(tmp)
        manifest = _fixture_manifest()
        baseline = _fixture_baseline()
        if mutate_manifest:
            mutate_manifest(manifest)
        if mutate_baseline:
            mutate_baseline(baseline)
        manifest_path, baseline_path = _write_fixture(root, manifest, baseline)
        if mutate_files:
            mutate_files(root)
        report = run_validation(manifest_path, baseline_path, root)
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
    with tempfile.TemporaryDirectory(prefix="nt_kernel_selftest_live_") as tmp:
        root = Path(tmp)
        manifest_path, baseline_path = _write_fixture(
            root, _fixture_manifest(), _fixture_baseline()
        )
        report = run_validation(manifest_path, baseline_path, root)
        if report["failures"]:
            print("[selftest] alive: ⛔ RED (expected GREEN)")
            for failure in report["failures"]:
                print(f"    - {failure}")
            return 1
        print("[selftest] alive: GREEN (expected)")

    def new_port(manifest: dict[str, Any]) -> None:
        manifest["ports"][-1]["id"] = "ghost"

    def missing_port(manifest: dict[str, Any]) -> None:
        manifest["ports"].pop()

    def duplicate_port(manifest: dict[str, Any]) -> None:
        manifest["ports"][1]["id"] = manifest["ports"][0]["id"]

    def missing_anchor(manifest: dict[str, Any]) -> None:
        manifest["ports"][0]["anchors"] = ["no_such_file.rs"]

    def missing_declared_trait(manifest: dict[str, Any]) -> None:
        manifest["ports"][0]["traits"] = ["GhostTrait"]

    def materialized_without_trait(manifest: dict[str, Any]) -> None:
        manifest["ports"][0]["traits"] = []

    def module_only_with_trait(manifest: dict[str, Any]) -> None:
        manifest["ports"][3]["traits"] = ["B1"]

    def external_with_anchor(manifest: dict[str, Any]) -> None:
        manifest["ports"][4]["anchors"] = ["a.rs"]

    def baseline_port_mismatch(baseline: dict[str, Any]) -> None:
        baseline["port_ids"][0] = "ghost"

    def baseline_missing_file(baseline: dict[str, Any]) -> None:
        baseline["traits"].pop("a.rs")

    def new_trait_in_file(root: Path) -> None:
        (root / "a.rs").write_text("pub trait A1 {}\npub trait A2 {}\n", encoding="utf-8")

    checks = [
        _selftest_case("new-port", "端口集合必须恰为", mutate_manifest=new_port),
        _selftest_case("missing-port", "必须恰为 9 个", mutate_manifest=missing_port),
        _selftest_case("duplicate-port", "端口 id 重复", mutate_manifest=duplicate_port),
        _selftest_case("missing-anchor", "anchor 不存在", mutate_manifest=missing_anchor),
        _selftest_case(
            "missing-declared-trait",
            "声明 trait 不存在",
            mutate_manifest=missing_declared_trait,
        ),
        _selftest_case(
            "materialized-without-trait",
            "materialized 必须至少声明",
            mutate_manifest=materialized_without_trait,
        ),
        _selftest_case(
            "module-only-with-trait",
            "module-only 不得声明",
            mutate_manifest=module_only_with_trait,
        ),
        _selftest_case(
            "external-with-anchor",
            "external 不得声明 anchors",
            mutate_manifest=external_with_anchor,
        ),
        _selftest_case(
            "baseline-port-mismatch",
            "baseline.port_ids 与当前端口不一致",
            mutate_baseline=baseline_port_mismatch,
        ),
        _selftest_case(
            "baseline-missing-file",
            "baseline 未覆盖 anchor",
            mutate_baseline=baseline_missing_file,
        ),
        _selftest_case("new-trait", "新增内核 trait", mutate_files=new_trait_in_file),
    ]
    if all(checks):
        print(f"[selftest] PASS: {len(checks)} dead fixtures red, 1 alive green")
        return 0
    print("[selftest] FAIL: 至少一个夹具判错（门自身不可信）")
    return 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="内核 K1 端口表面棘轮门")
    parser.add_argument("--manifest", default=str(DEFAULT_MANIFEST), help="内核表面 manifest")
    parser.add_argument("--baseline", default=str(DEFAULT_BASELINE), help="内核表面 baseline")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--strict", action="store_true", help="违规 exit 1（默认）")
    group.add_argument("--advisory", action="store_true", help="只报不拦，exit 0")
    parser.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    parser.add_argument("--selftest", action="store_true", help="合成死/活夹具自证")
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    report = run_validation(Path(args.manifest), Path(args.baseline), ROOT)
    failures = report["failures"]
    if args.json:
        print(json.dumps({"ok": not failures, **report}, ensure_ascii=False, indent=2))
    else:
        print(
            "[kernel-surface] "
            f"ports={report['ports']} materialized={report['materialized']} "
            f"module_only={report['module_only']} external={report['external']} "
            f"scanned_traits={report['scanned_traits']} "
            f"new_traits={report['new_traits']} removed_traits={report['removed_traits']}"
        )
        if failures:
            print(f"[kernel-surface] FAIL ({len(failures)})")
            for failure in failures:
                print(f"  - {failure}")
        else:
            print("[kernel-surface] PASS: 9 端口闭集，锚文件真实，trait 未增")
            if report["materialized"] < 9:
                print(
                    "[kernel-surface] NOTE: materialized < 9（tool=module-only, "
                    "clock=external）；这是诚实缺口，不是 PASS 的装饰"
                )

    if failures and not args.advisory:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
