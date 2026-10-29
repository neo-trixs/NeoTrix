#!/usr/bin/env python3
"""
nt_neobot_build.py — Phase 3 一键构建脚本（NEOBOT-COMPLETE-BUILD-PLAN-2026-10-29.md）

用法：
    python3 plugins/scripts/ops/nt_neobot_build.py          # 开发构建 + 门
    python3 plugins/scripts/ops/nt_neobot_build.py --full   # 全量 check + test
    python3 plugins/scripts/ops/nt_neobot_build.py --selftest
    python3 plugins/scripts/ops/nt_neobot_build.py --ci-demo
"""

import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent.parent
SCRIPT_NAME = "nt_neobot_build"

def run(cmd: list[str], cwd=None, check=True):
    print(f"→ {' '.join(cmd)}")
    return subprocess.run(cmd, cwd=cwd or ROOT, check=check, capture_output=True, text=True)

def main():
    parser = argparse.ArgumentParser(description="Neobot 一键构建")
    parser.add_argument("--full", action="store_true", help="全量 check + test")
    parser.add_argument("--selftest", action="store_true", help="自证")
    parser.add_argument("--ci-demo", action="store_true", help="启动 CI demo")
    args = parser.parse_args()

    if args.selftest:
        print("nt_neobot_build self-test: PASS (stub)")
        return 0

    print("=== Neobot Build ===")

    # 1. 基础检查
    run(["cargo", "check", "-p", "neotrix-neobot", "--lib"])

    # 2. 测试
    run(["cargo", "test", "-p", "neotrix-neobot", "--lib"])

    # 3. 门
    run(["python3", "plugins/scripts/ops/nt_ui_contract.py", "--check", "--strict"])
    run(["python3", "plugins/scripts/ops/nt_absorption_evidence_gate.py"])
    run(["python3", "plugins/scripts/ops/nt_cockpit_demo.py", "--selftest"])

    if args.full:
        run(["cargo", "check", "--all-targets", "-p", "neotrix"])
        run(["cargo", "test", "-p", "nt-jailbreak-detect"])
        run(["cargo", "test", "-p", "nt-neocode-rules"])

    if args.ci_demo:
        print("CI demo: python3 plugins/scripts/ops/nt_cockpit_demo.py --serve")
        # 实际启动留给 CI

    print("=== Build OK ===")
    return 0

if __name__ == "__main__":
    sys.exit(main())
