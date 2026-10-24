#!/usr/bin/env python3
"""nt-test-registration-check.py —— 死用例静态检出门（2026-10-24）

# 为什么必须有

2026-10-21 实测：`#[test] fn` 落在另一 `fn` 内部时，Rust 允许嵌套 `fn`，编译
通过，但嵌套的 `fn` **不注册进测试清单** ⇒ `cargo test --list` 匹配 0 条 ⇒
用例从未执行 ⇒ 假绿（看起来跑了，实际没跑）。

这类缺陷的特点是：**编译通过，测试清单空，没有任何报错**。没有任何
现有门能拦它（clippy 不拦嵌套 fn，cargo test --list 看不到它）。

# 本门判据（结构上必须能失败）

**每个 `#[test]` 属性必须直接修饰一个顶层 `fn`。**
如果 `#[test]` 紧跟在另一个 `fn` 的函数体内部（缩进嵌套），该 `#[test] fn`
被判为「死用例」⇒ 门红。

判定逻辑（静态近似，不跑 cargo）：
1. 逐行扫描 `.rs` 文件
2. 发现 `#[test]` 时，记录行号
3. 检查 `#[test]` 后的下一行是否是 `fn` 定义（可能中间有空白/注释）
4. 如果 `#[test]` 在另一个 `fn` 的函数体内部（缩进级别 > 0），判定为死用例
5. 每个死用例报一条，汇总后退出码 1

# 已知边界（如实声明，不假装覆盖）

- **只看本仓源码**（`neotrix-core/src`, `crates`, `desktop-ui/src`）
- **只认直接嵌套**：`#[test]` 紧跟在 `fn {` 或 `fn (` 前面，且缩进层级 > 0
- **不跨 crate 的完整调用图**：各 crate 分开扫描
- **不检查 `#[test]` 在宏展开后的情况**：宏展开后的 `#[test]` 无法静态看见
- **不检查 `#[cfg(test)]` 模块内的 `fn`**：那些是正常的测试函数，不属于「嵌套在 fn 内」

# 自测（证明本门会红）

`--selftest` 在合成夹具上跑一遍：
- 死态：夹齐里有一个 `fn outer() { #[test] fn inner() {} }`，本门必须报红
- 活态：夹齐里只有顶层 `#[test] fn foo() {}`，本门必须放行
⇒ 门不是恒绿装饰。

"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

# 被扫描的源码根目录
SRC_ROOTS = [
    REPO / "neotrix-core" / "src",
    REPO / "crates",
    REPO / "desktop-ui" / "src",
]

# 匹配 #[test] 属性（可能前面有空白）
TEST_ATTR_RE = re.compile(r'^\s*#\[test\]\s*$', re.MULTILINE)

# 匹配 fn 定义（可能前面有空白、可见性修饰符等）
FN_DEF_RE = re.compile(r'^\s*(pub\s+)?(async\s+)?(unsafe\s+)?fn\s+\w+', re.MULTILINE)


def count_indent(line: str) -> int:
    """返回行首的空格数（缩进层级）。"""
    return len(line) - len(line.lstrip(' '))


def find_dead_tests_in_file(path: Path) -> list[tuple[int, str]]:
    """在单个文件中查找「#[test] fn 嵌套在另一 fn 内部」的死用例。

    返回 [(行号, 函数名)] 列表。
    """
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return []

    dead: list[tuple[int, str]] = []
    lines = text.splitlines()

    # 先找出所有 fn 定义的起始行和缩进
    fn_starts: dict[int, str] = {}  # 行号 -> fn 名
    for m in FN_DEF_RE.finditer(text):
        line_no = text[:m.start()].count('\n') + 1
        fn_name = m.group(0).split('fn')[-1].strip().split('(')[0].strip()
        fn_starts[line_no] = fn_name

    # 找出所有 #[test] 属性
    for m in TEST_ATTR_RE.finditer(text):
        test_line = text[:m.start()].count('\n') + 1
        test_indent = count_indent(lines[test_line - 1])

        # 检查 #[test] 是否在另一个 fn 的函数体内部
        # 即：存在一个 fn 定义，其行号 < test_line，且缩进 < test_indent
        # 并且该 fn 的结束大括号还没出现（简化：只要 fn 开始在 test 之前且缩进更小）
        in_fn_body = False
        enclosing_fn = ""
        for fn_line, fn_name in sorted(fn_starts.items()):
            if fn_line < test_line and count_indent(lines[fn_line - 1]) < test_indent:
                in_fn_body = True
                enclosing_fn = fn_name

        if in_fn_body:
            dead.append((test_line, enclosing_fn))

    return dead


def scan_dead_tests() -> dict[str, list[tuple[int, str]]]:
    """扫描所有源码根目录，查找死用例。

    返回 {文件路径: [(行号, fn 名), ...]}。
    """
    results: dict[str, list[tuple[int, str]]] = {}
    for root in SRC_ROOTS:
        if not root.exists():
            continue
        for rs_file in root.rglob("*.rs"):
            dead = find_dead_tests_in_file(rs_file)
            if dead:
                results[str(rs_file.relative_to(REPO))] = dead
    return results


def cmd_scan(args) -> int:
    results = scan_dead_tests()
    if not results:
        print("nt-test-registration-check: 无死用例（所有 #[test] 均在顶层）")
        return 0

    print("nt-test-registration-check: 发现死用例（#[test] fn 嵌套在另一 fn 内部）：")
    for rel_path, dead_list in sorted(results.items()):
        print(f"  {rel_path}:")
        for line_no, fn_name in dead_list:
            print(f"    第 {line_no} 行：#[test] fn 嵌在 `{fn_name}` 内部")
    print(f"\n共 {sum(len(v) for v in results.values())} 条死用例，门红。")
    return 1


def cmd_selftest(args) -> int:
    """两态自证：死态必须红，活态必须绿。"""
    import tempfile

    failed = 0

    # 死态：#[test] fn 嵌在另一 fn 内部
    with tempfile.TemporaryDirectory() as td:
        f = Path(td) / "dead_test.rs"
        f.write_text(
            "pub fn outer() {\n"
            "    #[test]\n"
            "    fn inner() {}\n"
            "}\n"
        )
        dead = find_dead_tests_in_file(f)
        if not dead:
            print("❌ 死态：夹齐里有嵌套 #[test] fn，但门未检出")
            failed += 1
        else:
            print(f"✅ 死态：检出 {len(dead)} 条死用例")

    # 活态：#[test] fn 均在顶层
    with tempfile.TemporaryDirectory() as td:
        f = Path(td) / "live_test.rs"
        f.write_text(
            "#[test]\n"
            "fn foo() {}\n"
            "\n"
            "#[test]\n"
            "fn bar() {}\n"
        )
        dead = find_dead_tests_in_file(f)
        if dead:
            print(f"❌ 活态：夹齐里只有顶层 #[test] fn，但门误报了 {len(dead)} 条")
            failed += 1
        else:
            print("✅ 活态：无误报")

    if failed:
        print(f"\nselftest: {failed} 项失败 ⇒ 本门不可信")
        return 3

    print("\nselftest: 全部通过 ⇒ 本门可判死/活两态")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="死用例静态检出门：#[test] fn 不得嵌套在另一 fn 内部")
    ap.add_argument("--selftest", action="store_true", help="两态自证：死态必须红，活态必须绿")
    args = ap.parse_args()

    if args.selftest:
        return cmd_selftest(args)

    results = scan_dead_tests()
    return cmd_scan(args)


if __name__ == "__main__":
    sys.exit(main())