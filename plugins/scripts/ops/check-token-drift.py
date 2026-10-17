#!/usr/bin/env python3
"""S0 token 漂移门：生产表面的硬编码色值必须落在 token 允许集内。

允许集从 crates/nt-design-tokens/src/nt_color.rs 动态提取（加色自动跟上，
本门内不硬编码任何色值）。干净即 PASS 一行；漂移即点名 文件:行:hex 并非 0。

语言分工（ADR-RUST-PYTHON-SEAM）：门逻辑超 30 行 ⇒ Python stdlib，
不用 bash（macOS bash 3.2 无 mapfile，且 `$var<全角>` 会被吞进变量名，
已实测踩坑，见 git 历史 check-token-drift.sh）。

扫描面（只扫样式/标记/矢量；.rs 不扫——Rust 侧消费走 nt-design-tokens crate，
另有 semantic_resolves_to_primitive 门）：
  desktop-ui/（除 target/、gen/、node_modules/）、docs/.vitepress/（缺即跳过，
  不报错）
豁免（显式，非静默）：desktop-ui/prototype/index.html —— R4-0 一次性 spike 原型，
不进生产；生产化前必须清掉本豁免。
"""

import re
import sys
from pathlib import Path

HEX_RE = re.compile(r"#[0-9A-Fa-f]{3,8}")
SUFFIXES = {".css", ".html", ".ts", ".tsx", ".svg"}
SKIP_DIRS = {"target", "gen", "node_modules"}
# (相对路径, hex小写) 豁免表：hex 为 None 表示豁免该文件下所有色值。
# 加豁免必须同步改本注释。
EXEMPT = {("desktop-ui/prototype/index.html", None)}


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent.parent


def load_allowed(root: Path) -> set:
    src = root / "crates/nt-design-tokens/src/nt_color.rs"
    return {m.group(0).lower() for m in HEX_RE.finditer(src.read_text())}


def scan_dir(root: Path, rel: str):
    """产出 (相对路径, 行号, hex原文)；目录缺失即跳过。"""
    d = root / rel
    if not d.is_dir():
        print(f"跳过缺失目录：{rel}（不报错）")
        return
    for path in sorted(d.rglob("*")):
        if not path.is_file() or path.suffix not in SUFFIXES:
            continue
        if any(part in SKIP_DIRS for part in path.relative_to(d).parts[:-1]):
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            for m in HEX_RE.finditer(line):
                yield (str(path.relative_to(root)), lineno, m.group(0))


def main() -> int:
    if len(sys.argv) > 1 and sys.argv[1] in ("--help", "-h"):
        print("用法：check-token-drift.py —— S0 token 漂移门（无参即跑）")
        return 0
    root = repo_root()
    allowed = load_allowed(root)
    if not allowed:
        print("FAIL: 允许集为空（nt_color.rs 无色值？门自检失败）")
        return 2
    drifted = False
    for rel, lineno, hex_raw in scan_dir(root, "src-tauri"):
        drifted |= emit(root, rel, lineno, hex_raw, allowed)
    for rel, lineno, hex_raw in scan_dir(root, "docs/.vitepress"):
        drifted |= emit(root, rel, lineno, hex_raw, allowed)
    for rel, lineno, hex_raw in scan_dir(root, "desktop-ui"):
        drifted |= emit(root, rel, lineno, hex_raw, allowed)
    if not drifted:
        print(f"PASS: token 漂移门（允许集 {len(allowed)} 色，生产表面零漂移）")
        return 0
    return 1


def emit(root: Path, rel: str, lineno: int, hex_raw: str, allowed: set) -> bool:
    hex_norm = hex_raw.lower()
    if hex_norm in allowed:
        return False
    if (rel, hex_norm) in EXEMPT or (rel, None) in EXEMPT:
        print(f"豁免：{rel}:{lineno} {hex_norm}（spike 非生产，生产化前清）")
        return False
    print(f"漂移：{rel}:{lineno} {hex_norm}（不在 token 允许集内）")
    return True


if __name__ == "__main__":
    sys.exit(main())
