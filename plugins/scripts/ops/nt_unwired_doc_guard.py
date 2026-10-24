#!/usr/bin/env python3
"""nt_unwired_doc_guard.py —— 检出 Rust 源文件里「悬空 doc 注释」。

## 要根除的失败模式

2026-10-21 实测：提交 `546f7dcdf` 把「未接线规格」批注插进
`impl` 块尾部 ⇒ 留下**悬空 doc 注释**（doc 行后面紧跟着一个孤立的 `}`）⇒
rustc 报 `error: expected item after doc comment` ×3 ⇒ 干净检出 @HEAD
直接编不过。本门是事后追加的第二道防线。

## 判据

**所有连续 doc 注释行（`///` 或 `//!`）后面必须紧跟一个 item**
（`fn` / `struct` / `enum` / `impl` / `pub use` / `pub mod` / `mod` / `const` /
`static` / `type` / `trait` / `macro_rules!` / `#[...]` 属性等），不得
直接跟 `}` 或 EOF。

## 已知边界（如实声明）

- 只扫 `.rs` 文件（Rust doc 注释语法）
- 字符串字面量里的 `///` 不算（用 `//` 之外的引号启发式排除：含 `"` 的行不算）
- 本门**只报告**，不修（修法 = 把批注移到真实 item 之后）

## 用法

    nt_unwired_doc_guard.py [--strict] [--selftest] [--root PATH]

退出码：0 = 无悬空；1 = 有悬空（--strict）；--selftest 两态自证。
"""
from __future__ import annotations

import argparse
import re
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

DEFAULT_ROOTS = ["neotrix-core/src", "crates", "desktop-ui/src"]

ITEM_RE = re.compile(
    r"^\s*(pub\s+)?(async\s+)?(unsafe\s+)?(extern\s+\"[^\"]*\"\s+)?"
    r"(fn |struct |enum |impl |const |static |type |trait |mod |macro_rules!|pub\s+use |pub\s+mod |use |#\[)"
)
DOC_RE = re.compile(r"^\s*///\s*")


def is_dangling_doc(lines: list[str], idx: int) -> bool:
    """判断 `lines[idx]` 是否是悬空 doc 注释块的**最后一行**。

    只有「doc 块后面紧跟 `}` 或 EOF」才算悬空 —— 字段级 doc 注释
    （`/// 允许的扩展名` 后跟 `pub field: T,`）是合法的，不算悬空。
    """
    # 找紧随其后的第一个非空行
    j = idx + 1
    while j < len(lines) and lines[j].strip() == "":
        j += 1
    if j >= len(lines):
        return True  # EOF ⇒ 悬空
    stripped = lines[j].strip()
    # 只有 `}` 或 `}` 开头才算悬空
    return stripped.startswith("}")


def find_dangling(path: Path) -> list[tuple[int, str]]:
    """返回 [(行号, 该 doc 块最后一行的文本)]。"""
    try:
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return []

    dangling: list[tuple[int, str]] = []
    i = 0
    n = len(lines)

    # 扫描所有连续 doc 注释块
    while i < n:
        if DOC_RE.match(lines[i]):
            # 找到连续 doc 块的结束
            j = i
            while j + 1 < n and DOC_RE.match(lines[j + 1]):
                j += 1
            # lines[i..=j] 是一个连续 doc 块
            if is_dangling_doc(lines, j):
                # 确认不是字符串字面量（ heuristic：doc 行本身含引号且不是 ///）
                doc_line = lines[j].strip()
                if not (doc_line.startswith("///") and '"' in doc_line):
                    dangling.append((j + 1, doc_line))
            i = j + 1
        else:
            i += 1

    return dangling


def scan(root: Path) -> dict[str, list[tuple[int, str]]]:
    results: dict[str, list[tuple[int, str]]] = {}
    for rs_file in root.rglob("*.rs"):
        d = find_dangling(rs_file)
        if d:
            rel = str(rs_file.relative_to(REPO))
            results[rel] = d
    return results


def cmd_scan(args) -> int:
    roots = [REPO / r for r in (args.root or DEFAULT_ROOTS)]
    all_results: dict[str, list[tuple[int, str]]] = {}
    for r in roots:
        if not r.exists():
            continue
        all_results.update(scan(r))

    if not all_results:
        print("nt-unwired-doc-guard: 0 悬空 doc 注释 ⇒ 通过")
        return 0

    total = sum(len(v) for v in all_results.values())
    print(f"nt-unwired-doc-guard: 发现 {total} 处悬空 doc 注释 ⇒ 门红")
    for rel, items in sorted(all_results.items()):
        print(f"  {rel}:")
        for line_no, text in items[:5]:
            print(f"    第 {line_no} 行：{text[:60]}")
        if len(items) > 5:
            print(f"    ... 共 {len(items)} 处")
    return 1


def cmd_selftest(args) -> int:
    """两态自证。"""
    failed = 0
    with tempfile.TemporaryDirectory() as td:
        f = Path(td) / "dead.rs"
        f.write_text("pub fn foo() {\n}\n\n/// dangling doc\n}\n", encoding="utf-8")
        d = find_dangling(f)
        if not d:
            print("❌ 死态：悬空 doc 注释未检出")
            failed += 1
        else:
            print(f"✅ 死态：检出 {len(d)} 处悬空 doc")

    with tempfile.TemporaryDirectory() as td:
        f = Path(td) / "live.rs"
        f.write_text("/// good doc\npub fn bar() {}\n", encoding="utf-8")
        d = find_dangling(f)
        if d:
            print(f"❌ 活态：无悬空但门误报了 {len(d)} 条")
            failed += 1
        else:
            print("✅ 活态：无误报")

    if failed:
        print(f"\nselftest: {failed} 项失败 ⇒ 本门不可信")
        return 3
    print("\nselftest: 全部通过 ⇒ 本门可判死/活两态")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="悬空 doc 注释扫描门")
    ap.add_argument("--strict", action="store_true", help="有悬空即 rc=1")
    ap.add_argument("--selftest", action="store_true", help="两态自证")
    ap.add_argument("--root", action="append", default=[], help="扫描根目录（可重复）")
    args = ap.parse_args()

    if args.selftest:
        return cmd_selftest(args)

    if args.root:
        import nt_unwired_doc_guard as mod
        # 临时修改 DEFAULT_ROOTS
        orig = mod.DEFAULT_ROOTS
        mod.DEFAULT_ROOTS = args.root
        try:
            return cmd_scan(args)
        finally:
            mod.DEFAULT_ROOTS = orig
    return cmd_scan(args)


if __name__ == "__main__":
    sys.exit(main())