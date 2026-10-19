#!/usr/bin/env python3
"""NeoTrix security-audit gate — 上游双校验器 + 两条本仓判据.

用法:
  python3 audit_gate.py --findings F --ledger L [--root TARGET] [--require-complete]
  python3 audit_gate.py --selftest

判据:
  1. upstream: validate-findings.cjs           (schema + 三态语义)
  2. upstream: validate-coverage-ledger.cjs    (覆盖账本状态机)
  3. NT-1 证据接地: findings 的 trace/evidence/remediation.code_changes 中
     file/file_name 必须在 --root 下真实存在（上游只查路径**安全**，不查存在）
  4. NT-2 完成度: --require-complete 时账本不得残留
     planned/in_progress/deferred/blocked 单元（防「扫过=扫完」）

退出码: 0 全过 · 1 任一门失败 · 2 用法/环境错误（如 node 缺失）。

⛔ 本脚本只读输入；不写目标、不执行目标代码。
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

SKILL_DIR = Path(__file__).resolve().parent.parent
FINDINGS_VALIDATOR = SKILL_DIR / "validate-findings.cjs"
LEDGER_VALIDATOR = SKILL_DIR / "validate-coverage-ledger.cjs"
FIXTURES = SKILL_DIR / "tests" / "fixtures"

INCOMPLETE_STATUSES = ("planned", "in_progress", "deferred", "blocked")


def _run_node(script: Path, target: Path) -> int:
    node = shutil.which("node")
    if node is None:
        print("ERROR: node 不在 PATH（上游校验器为 node 脚本；装 node 后重跑）", file=sys.stderr)
        return 2
    if not script.is_file():
        print(f"ERROR: 校验器缺失: {script}", file=sys.stderr)
        return 2
    proc = subprocess.run(
        [node, str(script), str(target)],
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.stdout.strip():
        print(proc.stdout.rstrip())
    if proc.stderr.strip():
        print(proc.stderr.rstrip(), file=sys.stderr)
    return proc.returncode


def _load_json(path: Path) -> object:
    with path.open(encoding="utf-8") as fh:
        return json.load(fh)


def _evidence_paths(finding: dict) -> list[str]:
    paths: list[str] = []
    for field in ("trace", "evidence"):
        entries = finding.get(field)
        if isinstance(entries, list):
            for entry in entries:
                if isinstance(entry, dict) and isinstance(entry.get("file"), str):
                    paths.append(entry["file"])
    remediation = finding.get("remediation")
    if isinstance(remediation, dict) and isinstance(remediation.get("code_changes"), list):
        for change in remediation["code_changes"]:
            if isinstance(change, dict) and isinstance(change.get("file_name"), str):
                paths.append(change["file_name"])
    return paths


def check_evidence_paths(findings_path: Path, root: Path) -> int:
    """NT-1: 每条证据路径必须在审计目标根下真实存在。"""
    findings = _load_json(findings_path)
    if not isinstance(findings, list):
        print("NT-1: findings.json 顶层不是数组，跳过路径检查", file=sys.stderr)
        return 1
    root_real = os.path.realpath(root)
    failures = 0
    seen: set[str] = set()
    for finding in findings:
        if not isinstance(finding, dict):
            continue
        for rel in _evidence_paths(finding):
            if rel in seen:
                continue
            seen.add(rel)
            candidate = os.path.realpath(os.path.join(root_real, rel))
            if os.path.commonpath([root_real, candidate]) != root_real:
                print(f"NT-1 FAIL: {rel}: 越出审计目标根", file=sys.stderr)
                failures += 1
            elif not os.path.exists(candidate):
                print(f"NT-1 FAIL: {rel}: 目标根下不存在（证据未接地）", file=sys.stderr)
                failures += 1
    if failures:
        print(f"NT-1 FAIL: {failures} 条证据路径未接地", file=sys.stderr)
        return 1
    print(f"NT-1 PASS: {len(seen)} 条证据路径均存在")
    return 0


def check_completeness(ledger_path: Path) -> int:
    """NT-2: 完成态账本不得残留未处置单元。"""
    ledger = _load_json(ledger_path)
    if not isinstance(ledger, list):
        print("NT-2 FAIL: coverage-ledger.json 顶层不是数组", file=sys.stderr)
        return 1
    leftover: dict[str, int] = {}
    for unit in ledger:
        if not isinstance(unit, dict):
            continue
        status = unit.get("status")
        if status in INCOMPLETE_STATUSES:
            leftover[status] = leftover.get(status, 0) + 1
    if leftover:
        detail = ", ".join(f"{k}={v}" for k, v in sorted(leftover.items()))
        print(f"NT-2 FAIL: 账本仍有未处置单元（{detail}）⇒ 只能报 partial/incomplete", file=sys.stderr)
        return 1
    print(f"NT-2 PASS: {len(ledger)} 个账本单元均已处置")
    return 0


def run_gate(findings: Path, ledger: Path, root: Path, require_complete: bool) -> int:
    rc_findings = _run_node(FINDINGS_VALIDATOR, findings)
    if rc_findings == 2:
        return 2
    rc_ledger = _run_node(LEDGER_VALIDATOR, ledger)
    if rc_ledger == 2:
        return 2
    rc_paths = check_evidence_paths(findings, root)
    rc_complete = check_completeness(ledger) if require_complete else 0
    rc = 0 if (rc_findings == 0 and rc_ledger == 0 and rc_paths == 0 and rc_complete == 0) else 1
    print(f"GATE {'PASS' if rc == 0 else 'FAIL'} (findings={rc_findings} ledger={rc_ledger} paths={rc_paths} complete={rc_complete})")
    return rc


def selftest() -> int:
    """门自证：每个判据都必须能红，good 必须能绿。"""
    findings = FIXTURES / "good_findings.json"
    ledger = FIXTURES / "good_ledger.json"
    root = FIXTURES / "target"
    cases = [
        ("good must PASS", findings, ledger, root, False, 0),
        ("upstream severity rule must FAIL", FIXTURES / "bad_severity_findings.json", ledger, root, False, 1),
        ("upstream ledger state must FAIL", findings, FIXTURES / "bad_ledger.json", root, False, 1),
        ("NT-1 missing evidence path must FAIL", FIXTURES / "bad_missing_path_findings.json", ledger, root, False, 1),
        ("NT-2 planned ledger must FAIL under --require-complete", findings, ledger, root, True, 1),
    ]
    failures = 0
    for label, f, l, r, req, expected in cases:
        print(f"\n=== selftest: {label} ===")
        got = run_gate(f, l, r, req)
        ok = got == expected
        print(f"SELFTEST {'PASS' if ok else 'FAIL'}: {label} (rc={got}, expected={expected})")
        if not ok:
            failures += 1
    if failures:
        print(f"\nSELFTEST FAIL: {failures} case(s) 未符合预期", file=sys.stderr)
        return 1
    print("\nSELFTEST PASS: 5/5（good 绿 + 四条判据各自可红）")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="NeoTrix security-audit gate")
    parser.add_argument("--findings", type=Path)
    parser.add_argument("--ledger", type=Path)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--require-complete", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return selftest()
    if args.findings is None or args.ledger is None:
        parser.print_usage(sys.stderr)
        print("ERROR: 需要 --findings 与 --ledger（或 --selftest）", file=sys.stderr)
        return 2
    for path in (args.findings, args.ledger, args.root):
        if not path.exists():
            print(f"ERROR: 路径不存在: {path}", file=sys.stderr)
            return 2
    return run_gate(args.findings, args.ledger, args.root, args.require_complete)


if __name__ == "__main__":
    sys.exit(main())
