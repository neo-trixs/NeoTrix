#!/usr/bin/env python3
"""nt_unwired_check — 检出「机制已写好，但没有生产消费者」的符号（报告型）。

## 为什么需要它（缺口取证）

`nt-core-capability-tree/src/planner.rs` 的 `project_tools` / `compose_chain`
自带一整段文档注释，论证「模型只看到一个字符串清单，参数得靠猜」这个病，
并给出解法。**但全仓 grep 显示：除 `tests/spine_planner_e2e.rs` 外零引用**，
而 `nt_http_engine::tool_schemas` 至今仍是硬编码 JSON 列表。

这类缺口比「机制没写」更危险 —— 它在代码审阅里**看起来是完成的**
（有实现、有单测、有设计论证），只有把「谁在调」拉出来才看得见。

## 判据（刻意保守，宁可漏报不可误报）

1. 只收非测试区的 `pub fn`（`#[cfg(test)]` 之后的行不算）；
2. 统计该函数名在全仓 `.rs` 里的出现，扣掉：定义行自身、测试区、`tests/` 目录；
3. 剩余为 0 ⇒ 报出。

⛔ **只报函数、不报模块** —— 库 crate 的 `pub mod` 天生给外部用，
按模块判会满屏误报。

## ⛔ 它是**报告型**，不是门（刻意）

退出码**恒为 0**。理由：判据只看**本仓内**引用，
而 `nt-core-capability-tree` 等库 crate 的 `pub fn` 本就供外部 crate 使用
⇒ 直接当门红必然误报。
想升级成门，必须先补上「跨 workspace crate 的消费者」计数，
否则就是在制造一个「报红但错」的假信号。

## ⛔ 本脚本无写操作（遵守 R-EXIST-2）

只读：`open(..., 'r')` / `re` / `os.walk`。不 git add、不删、不改。
"""
from __future__ import annotations

import os
import re
import sys
from collections import defaultdict

# 2026-10-18 修（ops 迁移漂移普查，本窗）：原 3 层 dirname 落到 plugins/ 而非仓库根（曾致 0 文件真空扫描）。
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

SKIP_DIRS = {".git", "target", "node_modules", ".worktrees", "coverage", "dist"}

PUB_FN_RE = re.compile(r"^\s*pub(?:\([^)]*\))?\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)")
IDENT_RE = re.compile(r"\b[A-Za-z_][A-Za-z0-9_]*\b")


def _brace_delta(line: str) -> int:
    """行内花括号净增减。粗算（不解析字符串/字符字面量）—— 只用于模块配平。"""
    return line.count("{") - line.count("}")


def test_regions(lines: list[str]) -> list[bool]:
    """标出**模块级** `#[cfg(test)] mod …{…}` 覆盖的行。

    # ⛔ 函数级 `#[cfg(test)] pub fn` **不**开启测试区

    这是本脚本判据返工过一次的地方（两版都错，且都表现为「报绿但抓不到」）：

    - **v1**：见到行首 `#[cfg(test)]` 即认为「从此到文件末尾皆测试区」。
      实测误伤 `nt_http_engine.rs:171` 的函数级 cfg ⇒ 632 行真实生产调用被吞。
    - **v2**：只认行首 `#[cfg(test)]`（想滤掉函数级），
      实测仍误伤 `dispatch.rs` —— 该文件 179/187 行是**函数级**
      `#[cfg(test)] pub fn clear_for_tests()` / `test_guard()`，
      而真正的模块级在 **195**，闭合在 **288**；
      于是 315 行的生产函数 `sync_one_into_spine` 被当成测试代码。

    ⇒ 正确判据 = **配对 + 括号平衡**：仅当 `#[cfg(test)]` 之后（跳过空行/注释）
    紧跟 `mod …` 时开启，直到该模块的大括号闭合为止。
    """
    flags = [False] * len(lines)
    depth = 0
    i = 0
    n = len(lines)
    while i < n:
        if lines[i].startswith("#[cfg(test)]"):
            j = i + 1
            while j < n and (
                not lines[j].strip() or lines[j].lstrip().startswith("//")
            ):
                j += 1
            if j < n and lines[j].lstrip().startswith("mod "):
                start_depth = depth
                d = depth
                k = j
                while k < n:
                    flags[k] = True
                    d += _brace_delta(lines[k])
                    if k > j and d == start_depth:
                        break
                    k += 1
                depth = d
                i = k + 1
                continue
            # 函数级 cfg：只影响该函数自身，**不**改变后续行的归属
            depth += _brace_delta(lines[i])
            i += 1
            continue
        depth += _brace_delta(lines[i])
        i += 1
    return flags


def load_repo() -> list[tuple[str, list[str], list[bool]]]:
    """返回 [(相对路径, 行列表, 每行是否在测试区)]，只扫非测试/非 target。"""
    out = []
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for name in sorted(filenames):
            if not name.endswith(".rs"):
                continue
            path = os.path.join(dirpath, name)
            rel = os.path.relpath(path, ROOT)
            try:
                lines = open(path, encoding="utf-8", errors="replace").read().splitlines()
            except OSError:
                continue
            out.append((rel, lines, test_regions(lines)))
    return out

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    files = load_repo()

    # ── 收集候选（定义处，非测试区） ───────────────────────────────────
    defined: dict[str, set[str]] = defaultdict(set)
    def_line_no: dict[str, tuple[str, int]] = {}
    for rel, lines, flags in files:
        for i, line in enumerate(lines):
            if flags[i]:
                continue
            m = PUB_FN_RE.match(line)
            if not m:
                continue
            fname = m.group(1)
            defined[fname].add(rel)
            def_line_no.setdefault(fname, (rel, i))

    # ── 单遍扫出「被引用」的名字（只算生产区） ─────────────────────────
    referenced: set[str] = set()
    for rel, lines, flags in files:
        is_test_dir = os.path.basename(os.path.dirname(rel)) == "tests" or rel.startswith("tests/")
        if is_test_dir:
            continue
        for i, line in enumerate(lines):
            if flags[i]:
                continue
            # ⛔ 定义行**不贡献**引用 —— 否则「定义 + 仅测试引用」的符号
            #    会因为定义行本身而被判为已接线 ⇒ 门永远绿（本轮实测踩到：
            #    首版就是这样把 project_tools 漏掉的，属 L8「报 PASS 却抓不到」）。
            if PUB_FN_RE.match(line):
                continue
            # ⛔ 注释行不算引用 —— 本轮实测踩到：`planner.rs` 的模块文档
            #    `//! - [`project_tools`]：…` 会把定义行「洗白」成已接线。
            #    文档提及 ≠ 调用点，这与 R-SCAN-1b（grep 命中不构成证据）同源。
            stripped = line.lstrip()
            if stripped.startswith("//") or stripped.startswith("*") or stripped.startswith("#["):
                continue
            for ident in IDENT_RE.findall(line):
                referenced.add(ident)

    unwired = []
    for fname, rels in sorted(defined.items()):
        if fname in referenced:
            continue
        unwired.append((fname, sorted(rels)[0]))

    print(f"扫描 {len(files)} 个 .rs 文件；候选 pub fn {len(defined)} 个")
    if not unwired:
        print("nt-unwired-check: 无「零生产消费者」符号")
        return 0

    print(f"\n⚠️  {len(unwired)} 个 pub fn 在本仓内零生产引用：\n")
    for fname, rel in unwired:
        print(f"   {fname:32s} {rel}")
    print(
        "\n判读须知：本检查**只数本仓内**引用。库 crate（如 nt-core-capability-tree）"
        "\n的 pub fn 本就供外部 workspace crate 使用 ⇒ 多数命中是正常的，"
        "\n只有当该 crate 的下游也无人调用时才算真缺口。"
        "\n⇒ 这是**报告**，不是门（退出码恒 0）。"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
