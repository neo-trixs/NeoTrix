#!/usr/bin/env python3
"""死用例检测门：`#[test]` 写了但**永不注册进测试清单**（2026-10-21 立）。

# 为什么要有这道门

本仓真实踩过：N3 的回归钉 `child_gate_cannot_widen_beyond_parent_preset`
被插进**另一个测试函数内部**。

Rust **允许函数内嵌套 fn** ⇒ 编译通过、`cargo check` 全绿 ⇒ 但 rustc 的
测试收集器只遍历**模块树**（crate root 与 `mod` 块），**不进函数体** ⇒
嵌套的 `#[test] fn` **不会被注册进测试清单** ⇒ **该用例从未执行过**。

这是最坏的一类「假门」：看着有保护，实际没有。症状是
`cargo test --lib -- --list` 或按名字 filter 时**匹配 0 条**，
而 `cargo check` 永远是绿的。

同族形态：

1. `#[test]`（或 `#[tokio::test]`）的 fn 落在**函数体内部**（嵌套 fn）。
2. `#[cfg(test)] mod` 整体被嵌进 fn ⇒ 该模块不在 crate 模块树内 ⇒
   模块里的 `#[test]` 全部是死用例。
3. `#[test]` 属性后**没有 fn**（属性挂错对象）⇒ 该属性不产生任何测试。

# 边界（**本门不覆盖什么** —— 门审计 F6 实测确认，勿以为已覆盖）

本门只做**词法作用域**判定（花括号配平 ＋ 作用域栈），**不做模块树解析** ⇒
下面这类死用例**抓不到**（实测探针：rc=0、0 findings）：

- **文件级未声明**：`tests/foo.rs` 里写满了 `#[test]`，但 crate 里**没有** `mod foo;`
  ⇒ 该文件整体不参与编译 ⇒ 里面所有用例都是死的。
  ⇒ 这一类由 `plugins/scripts/check-truth-surface.sh` 的 UNDECLARED 判据负责
  （实测它覆盖「.rs 未声明」）⇒ **两道门分工，不重复实现**。
- 同理，**跨文件的 `mod` 声明缺失**也不在本门射程内。

⇒ 结论：本门管「写在了函数体里」（R1/R2），`check-truth-surface.sh` 管「文件没被声明」。
两门都要在 ⇒ 才不漏。

# 判据（三条，各自可被夹具证伪）

| 编号 | 判据 | 报红条件 |
|---|---|---|
| R1 | 嵌套测试函数 | `#[test]` 族属性的 fn 处在**函数体**作用域内 |
| R2 | 嵌套 cfg(test) 模块 | `#[cfg(test)]` 的 mod 处在**函数体**作用域内 |
| R3 | 测试属性挂错对象 | `#[test]` 族属性之后**不是 fn** |

# 口径：什么算「模块位置」，什么算「函数体」

Rust 的测试收集器只走**模块树**。所以「一个 `#[test] fn` 会不会被执行」
= 「它是不是某个模块（crate root 或 `mod` 块）的**直接成员**」。
据此把源码切成四类作用域：

- `module`：crate root 与 `mod x { }` 的块体 ⇒ 里面的 `#[test] fn` **会**注册。
- `fn`：函数体 ⇒ 里面的 `#[test] fn` **不会**注册（R1 命中）。
- `assoc`：`impl` / `trait` / `extern { }` 的块体 ⇒ 里面的 `#[test]`
  是 **rustc 编译错误**（E0760「`#[test]` 只能用于非关联函数」），
  编译器已经拦住 ⇒ **本门不报**（不是「静默死用例」，报了是噪声）。
- `block`：其余一切花括号块（普通块、`if`/`match`/`loop` 体、闭包体、
  结构体字面量…）⇒ 里面的 `#[test] fn` **不会**注册（R1 的 block 变体）。
- `macro`：`macro_rules!` 的模板体 ⇒ 展开位置决定 ⇒ 静态不可判 ⇒ **不报**。

⇒ 一句话口径：**`#[test] fn` 的外层作用域链里只要有一个 `fn` 或 `block`
就是死用例；全是 `module` 才是活用例。**

`impl` / `trait` 不算函数体（按需求口径）；`mod tests { }` 里的顶层
`#[test]` 是活的（不报）。

# 实现口径：花括号配平 + 作用域栈（不用正则硬凑）

逐 token 扫描（字符串/字符/注释先被词法层整段吃掉，不会污染括号计数）：

- 维护「作用域栈」：遇到 `{` 压栈（种类由该 `{` 的头决定：
  `fn` 头⇒`fn`、`mod` 头⇒`module`、`impl`/`trait` 头⇒`assoc`、
  `macro_rules!` 头⇒`macro`、其余⇒`block`），遇到 `}` 出栈。
- 维护「待定作用域种类」：由最近一个条目关键字（`fn`/`mod`/`impl`/
  `trait`/`struct`/`enum`/`union`/`macro_rules`）决定下一个 `{` 的种类。
  `fn` 的优先级最高（`fn f() -> impl Trait {}` 里 `impl` 不能抢）。
- 「条目位置」判定：条目关键字只在前一个 token 是 `;` `{` `}` `)`
  或修饰词（`pub`/`async`/`unsafe`/`const`/`extern`/`default`）或属性时
  才算数 ⇒ `let f: fn() = ...` 里的 `fn`（类型位置）不会被误当函数头。

# 已知边界 / 漏判形态（如实声明，不假装覆盖）

1. **宏展开**：本门看的是**展开前**的源码。`macro_rules!` 模板体里的
   `#[test]` 不报（展开位置不可静态判定）；反之，宏在**函数体内**展开
   出的测试仍是死用例，但本门看不到（源码里看不到那个 `#[test]`）。
2. **过程宏生成的测试**（`#[test_case]`、`#[rstest]` 等）：本门只认
   `#[test]` 与 `#[tokio::test]` 族（末段路径名为 `test`），
   其他测试宏属性不在判据面 ⇒ 不报。
3. **`cfg` 条件编译**：`#[cfg(feature = "x")] #[test] fn` 在 feature
   关闭时不存在。本门不解析 `cfg` 语义 ⇒ 仍按「写了就查」处理
   （偏保守：宁可多查一次，不漏）。
4. **多行/大括号不配对的字符串**：词法层把字符串整段吃掉，Rust 源码
   合法时不会错配；若文件本身语法损坏，本门的结论不可信。
5. **原始字符串跨行**（`r#"..."#` 跨行）按近似规则配对，极端形态可能
   让后续 token 位置偏移。
6. 本门是**静态**的：它能证明「这个用例不会被注册」，不能证明
   「这个用例会失败」。真正的「钉住了」要靠 `cargo test -- --list`
   证明注册（那是 cargo 的活，本门不跑）。

# 复跑命令

    python3 plugins/scripts/ops/nt_test_registration_check.py             # 判定（默认即扫描）
    python3 plugins/scripts/ops/nt_test_registration_check.py --scan      # 同上（显式写法）
    python3 plugins/scripts/ops/nt_test_registration_check.py --strict    # 同上（绝对判据，非棘轮）
    python3 plugins/scripts/ops/nt_test_registration_check.py --selftest  # 合成夹具自证两态
    python3 plugins/scripts/ops/nt_test_registration_check.py --root DIR --ext .rs

# 退出码

- 0：无发现
- 1：有发现（`--strict` 语义）
- 2：用法错 / IO 错 / **未扫描到任何文件**（扫描根是空目录、扩展名拼错、
  路径写错……⇒ 判据根本没生效，这不是「没有问题」，判绿会让门静默失效）
"""

from __future__ import annotations

import argparse
import contextlib
import io
import re
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
PREFIX = "[test-registration]"

# 扫描时跳过的目录：副本与产物，不是真源。
# 注意 `build` 不在表里（本仓 `neotrix-core/.../mind_modules/build` 是真源码）。
SKIP_DIRS = frozenset(
    {
        ".git",
        ".worktrees",
        ".backup",
        "target",
        "node_modules",
        "__pycache__",
        ".venv",
        "venv",
        ".next",
        ".turbo",
        ".cargo",
        ".rustup",
        ".idea",
        ".vscode",
        "coverage",
        "vendor",
        "third_party",
    }
)

# ── 词法层 ──────────────────────────────────────────────────────────────
# 一条正则吃掉：块注释（支持一层嵌套）、行注释、原始字符串、字符串、
# 字符字面量、生命周期、属性起始、裸标识符、标识符、标点。
# 字符串/注释被整段匹配 ⇒ 它们的 `{` `}` 不会进作用域栈。
TOKEN_RE = re.compile(
    r"""
      (?P<block>/\*(?:[^*]|\*(?!/)|/(?!\*)|/\*(?:[^*]|\*(?!/))*\*/)*\*/)
    | (?P<line>//[^\n]*)
    | (?P<raw0>b?r"[^"]*")
    | (?P<rawN>b?r\#+"(?:[^"]|"(?!\#))*"\#+)
    | (?P<str>b?"(?:\\.|[^"\\])*")
    | (?P<char>'(?:\\u\{[0-9A-Fa-f_]+\}|\\.|[^\\'\n])')
    | (?P<lifetime>'[A-Za-z_][A-Za-z0-9_]*)
    | (?P<attr>\#!?\[)
    | (?P<rawident>r\#[A-Za-z_][A-Za-z0-9_]*)
    | (?P<ident>[A-Za-z_][A-Za-z0-9_]*)
    | (?P<punct>[^\s])
    """,
    re.VERBOSE | re.DOTALL,
)

# 条目关键字 → 该条目体（下一个 `{`）的作用域种类
ITEM_KEYWORDS = {
    "fn": "fn",
    "mod": "module",
    "impl": "assoc",
    "trait": "assoc",
    "struct": "block",
    "enum": "block",
    "union": "block",
    "macro_rules": "macro",
}

# 不开作用域的条目关键字（`type` / `use` / `let` / `extern crate` / `const` / `static`）
ITEM_KEYWORDS_NO_BODY = frozenset({"type", "use", "let", "extern", "const", "static"})

# 可以出现在条目关键字之前的修饰词
MODIFIERS = frozenset(
    {"pub", "async", "unsafe", "const", "extern", "default", "move", "mut", "ref", "gen"}
)

# 「条目位置」的前置 token：这些之后出现的关键字才是条目头
ITEM_POS_PUNCT = frozenset({";", "{", "}", ")"})

IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")

# 测试属性出现次数（与 is_test_attr 同口径：属性路径末段是 test）
TEST_ATTR_COUNT_RE = re.compile(r"#\[\s*(?:[A-Za-z_]\w*::)*test\b")


@dataclass
class Finding:
    """一条判定结果（死用例候选）。"""

    path: str
    line: int
    rule: str
    message: str

    def render(self) -> str:
        return f"{self.path}:{self.line}: {self.message}"


# ── 词法：把源码切成 token 列表 ─────────────────────────────────────────


def tokenize(src: str) -> list[tuple[str, str, int, int]]:
    """返回 (kind, text, line, start_pos) 列表；行号按出现顺序递增计算。"""
    toks: list[tuple[str, str, int, int]] = []
    line = 1
    last = 0
    for m in TOKEN_RE.finditer(src):
        gap = src.count("\n", last, m.start())
        line += gap
        last = m.start()
        toks.append((m.lastgroup or "punct", m.group(), line, m.start()))
    return toks


def _parse_attr(src: str, start: int) -> tuple[str, str, int]:
    """解析 src[start] 处的属性（`#[` 或 `#![`）⇒ (path, args, 结束位置)。"""
    n = len(src)
    j = start
    while j < n and src[j] in "#!":
        j += 1
    if j >= n or src[j] != "[":
        return "", "", start + 1
    j += 1
    while j < n and src[j].isspace():
        j += 1
    p0 = j
    while j < n and (src[j].isalnum() or src[j] in "_:"):
        j += 1
    path = src[p0:j]
    k = j
    while k < n and src[k].isspace():
        k += 1
    args = ""
    if k < n and src[k] == "(":
        end = _match_paren(src, k)
        args = src[k + 1 : max(k + 1, end - 1)]
        j = end
    # 收尾的 ']'：按括号深度找（起始的 '[' 已消费 ⇒ 深度从 1 起），忽略字符串
    depth = 1
    while j < n:
        c = src[j]
        if c == '"':
            j = _skip_string(src, j)
            continue
        if c == "[":
            depth += 1
        elif c == "]":
            depth -= 1
            if depth == 0:
                return path, args, j + 1
        j += 1
    return path, args, n


def _skip_string(src: str, i: int) -> int:
    """i 指向起始引号 ⇒ 返回结束引号之后的位置。"""
    n = len(src)
    j = i + 1
    while j < n:
        c = src[j]
        if c == "\\":
            j += 2
            continue
        if c == '"':
            return j + 1
        j += 1
    return n


def _match_paren(src: str, i: int) -> int:
    """i 指向 '(' ⇒ 返回配对 ')' 之后的位置。"""
    n = len(src)
    depth = 0
    j = i
    while j < n:
        c = src[j]
        if c == '"':
            j = _skip_string(src, j)
            continue
        if c == "'" and j + 2 < n and src[j + 2] == "'":
            j += 3
            continue
        if c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return j + 1
        j += 1
    return n


# ── 判据辅助 ────────────────────────────────────────────────────────────


def is_test_attr(path: str) -> bool:
    """属性路径末段是 `test` ⇒ 测试属性（`#[test]` / `#[tokio::test]` / `#[async_std::test]`）。"""
    seg = path.split("::")[-1]
    return seg == "test" and path != ""


def is_cfg_test_attr(path: str, args: str) -> bool:
    """`#[cfg(...)]` 且参数里出现标识符 `test` ⇒ cfg(test) 属性。"""
    if path.split("::")[-1] != "cfg":
        return False
    return any(tok == "test" for tok in IDENT_RE.findall(args))


def _in_item_position(prev: tuple[str, str] | None) -> bool:
    """前一个 token 之后出现的关键字，是否可能是一个「条目头」。"""
    if prev is None:
        return True
    pkind, ptext = prev
    if pkind == "punct":
        return ptext in ITEM_POS_PUNCT
    if pkind == "ident":
        return ptext in MODIFIERS
    if pkind == "attr":
        return True
    return False


def _peek_ident(toks: list[tuple[str, str, int, int]], i: int) -> str | None:
    """从 i 起向前看 ⇒ 第一个标识符 token 的文本（遇 `{`/`}`/`;` 停）。"""
    n = len(toks)
    k = i
    while k < n and k - i < 6:
        kind, text_, _line, _pos = toks[k]
        if kind == "ident":
            return text_
        if kind == "punct" and text_ in "{};":
            return None
        k += 1
    return None


# ── 核心分析 ────────────────────────────────────────────────────────────


def analyze_text(src: str, path_rel: str) -> list[Finding]:
    """对一份 `.rs` 源码做死用例判定。"""
    findings: list[Finding] = []
    toks = tokenize(src)
    n = len(toks)
    # 作用域栈：每项是 (kind, line)
    stack: list[tuple[str, int]] = []
    # 待定作用域种类（下一个 `{` 的种类）
    pending_scope: str | None = None
    # 待定属性组（属性到其条目之间的属性）
    pending_attrs: list[tuple[str, str, int]] = []
    prev: tuple[str, str] | None = None
    i = 0

    def chain() -> list[str]:
        return [k for k, _ in stack]

    def handle_item(item_kind: str, attr_line: int) -> None:
        """处理一个条目头：判定挂在其上的属性。"""
        nonlocal pending_attrs
        for apath, aargs, aline in pending_attrs:
            if is_test_attr(apath):
                if item_kind != "fn":
                    findings.append(
                        Finding(
                            path_rel,
                            aline,
                            "attr-not-fn",
                            f"测试属性挂错对象：[{apath}] 之后是 `{item_kind}` 而不是 fn，"
                            "该属性不产生任何测试",
                        )
                    )
                else:
                    ch = chain()
                    if "macro" in ch:
                        # 宏模板体：展开位置决定 ⇒ 静态不可判 ⇒ 不报
                        pass
                    elif "fn" in ch:
                        findings.append(
                            Finding(
                                path_rel,
                                aline,
                                "nested-test-fn",
                                "嵌套测试函数：[test] 的 fn 落在函数体内部，"
                                "Rust 允许嵌套 fn ⇒ 编译通过但不会注册进测试清单 ⇒ 该用例永不执行",
                            )
                        )
                    elif "block" in ch:
                        findings.append(
                            Finding(
                                path_rel,
                                aline,
                                "block-test-fn",
                                "块内测试函数：[test] 的 fn 落在块作用域内部，"
                                "不在 crate 模块树内 ⇒ 该用例永不执行",
                            )
                        )
                    # chain 里全是 module ⇒ 会被注册 ⇒ 不报
                    # chain 里有 assoc ⇒ rustc 编译错误（E0760）⇒ 不报
            if item_kind == "mod" and is_cfg_test_attr(apath, aargs):
                ch = chain()
                if "macro" in ch:
                    pass
                elif "fn" in ch:
                    findings.append(
                        Finding(
                            path_rel,
                            aline,
                            "nested-cfg-test-mod",
                            "嵌套 cfg(test) 模块：[cfg(test)] 的 mod 落在函数体内部，"
                            "该模块不在 crate 模块树内 ⇒ 模块里的测试永不执行",
                        )
                    )
                elif "block" in ch:
                    findings.append(
                        Finding(
                            path_rel,
                            aline,
                            "block-cfg-test-mod",
                            "块内 cfg(test) 模块：[cfg(test)] 的 mod 落在块作用域内部，"
                            "该模块不在 crate 模块树内 ⇒ 模块里的测试永不执行",
                        )
                    )
        pending_attrs = []

    while i < n:
        kind, text_, line, pos = toks[i]

        # 属性：整段吃掉（含属性内部的 token）
        if kind == "attr":
            apath, aargs, aend = _parse_attr(src, pos)
            pending_attrs.append((apath, aargs, line))
            while i < n and toks[i][3] < aend:
                i += 1
            prev = ("attr", apath)
            continue

        # 标识符 / 关键字
        if kind == "ident":
            in_pos = _in_item_position(prev)
            if in_pos and text_ in ("const", "extern"):
                # `const fn` / `extern "C" fn` 里 const/extern 是修饰词，不是条目头
                nxt = _peek_ident(toks, i + 1)
                if nxt in ("fn", "unsafe"):
                    prev = ("ident", text_)
                    i += 1
                    continue
            if in_pos and text_ in ITEM_KEYWORDS:
                handle_item(text_, line)
                scope_kind = ITEM_KEYWORDS[text_]
                if text_ == "fn":
                    # fn 优先级最高：覆盖任何待定种类
                    pending_scope = "fn"
                elif pending_scope is None:
                    pending_scope = scope_kind
                prev = ("ident", text_)
                i += 1
                continue
            if in_pos and text_ in ITEM_KEYWORDS_NO_BODY:
                handle_item(text_, line)
                if text_ == "extern" and _peek_ident(toks, i + 1) is None:
                    # `extern "C" { ... }` 外来模块块：其成员不是关联函数也不是模块成员
                    pending_scope = "assoc"
                else:
                    pending_scope = None
                prev = ("ident", text_)
                i += 1
                continue
            if in_pos and text_ not in MODIFIERS:
                # 条目位置却不是条目头 ⇒ 挂在其上的测试属性没有 fn
                handle_item("not-fn", line)
                prev = ("ident", text_)
                i += 1
                continue
            prev = ("ident", text_)
            i += 1
            continue

        if kind == "rawident":
            # 裸标识符（r#fn）不是关键字
            prev = ("ident", text_)
            i += 1
            continue

        # 标点
        if kind == "punct":
            if text_ == "{":
                stack.append((pending_scope or "block", line))
                pending_scope = None
                prev = ("punct", "{")
                i += 1
                continue
            if text_ == "}":
                if stack:
                    stack.pop()
                pending_scope = None
                pending_attrs = []
                prev = ("punct", "}")
                i += 1
                continue
            if text_ == ";":
                pending_scope = None
                pending_attrs = []
                prev = ("punct", ";")
                i += 1
                continue
            if text_ == "-":
                # 箭头 `->`：箭头之后不是条目位置
                if i + 1 < n and toks[i + 1][1] == ">":
                    i += 2
                    prev = ("punct", "->")
                    continue
            prev = ("punct", text_)
            i += 1
            continue

        # 字符串 / 字符 / 生命周期 / 注释：对「条目位置」判定是透明的（不改 prev）
        i += 1

    # 文件结束仍有挂着的测试属性 ⇒ 属性后没有 fn
    for apath, aargs, aline in pending_attrs:
        if is_test_attr(apath):
            findings.append(
                Finding(
                    path_rel,
                    aline,
                    "attr-not-fn",
                    f"测试属性挂错对象：[{apath}] 之后没有任何 fn，"
                    "该属性不产生任何测试",
                )
            )

    return findings


# ── 扫描面 ──────────────────────────────────────────────────────────────


def iter_rs_files(root: Path, exts: tuple[str, ...]) -> list[Path]:
    """遍历 root 下的目标扩展名文件（跳过副本目录与隐藏目录）。"""
    out: list[Path] = []
    stack = [root]
    while stack:
        cur = stack.pop()
        try:
            entries = list(cur.iterdir())
        except OSError:
            continue
        for e in entries:
            try:
                if e.is_dir():
                    name = e.name
                    if name in SKIP_DIRS or name.startswith("."):
                        continue
                    stack.append(e)
                elif e.is_file():
                    if e.suffix in exts:
                        out.append(e)
            except OSError:
                continue
    out.sort()
    return out


def scan(root: Path, exts: tuple[str, ...]) -> tuple[list[Finding], int, int]:
    """扫描 root ⇒ (发现列表, 扫描文件数, 测试属性出现次数)。

    测试属性计数与 is_test_attr 同口径（属性路径末段是 test）：`#[test]` /
    `#[tokio::test]` / `#[async_std::test]` 都计。
    """
    findings: list[Finding] = []
    scanned = 0
    n_attrs = 0
    for f in iter_rs_files(root, exts):
        try:
            raw = f.read_bytes()
        except OSError as e:
            print(f"{PREFIX} 读取失败（跳过）：{f} —— {e}", file=sys.stderr)
            continue
        try:
            src = raw.decode("utf-8")
        except UnicodeDecodeError:
            continue
        scanned += 1
        n_attrs += len(TEST_ATTR_COUNT_RE.findall(src))
        try:
            rel = str(f.relative_to(root))
        except ValueError:
            rel = str(f)
        findings.extend(analyze_text(src, rel))
    return findings, scanned, n_attrs


def decide_rc(findings: list[Finding], scanned: int) -> int:
    """判定退出码。

    - scanned == 0 ⇒ 2：**一个文件都没扫到** ⇒ 判据根本没生效
      （扫描根是空目录、扩展名拼错、路径写错……）⇒ 这不是「没有问题」，
      是「没查」。判绿会让门静默失效（退化成永绿）。
    - 有发现 ⇒ 1。
    - 否则 ⇒ 0。
    """
    if scanned == 0:
        return 2
    return 1 if findings else 0


# ── 自证夹具 ────────────────────────────────────────────────────────────

# 活态夹具：正常代码，期望 0 发现
FIXTURE_OK = """\
// 正常形态：模块顶层测试 + 模块内测试 + 非测试的嵌套 helper
use std::fmt;

pub fn helper() -> i32 {
    fn inner() -> i32 {
        7
    }
    inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_level_inside_mod() {
        assert_eq!(helper(), 7);
    }

    #[tokio::test]
    async fn async_case() {
        assert_eq!(helper(), 7);
    }

    fn make_helper() -> i32 {
        fn deeper() -> i32 {
            1
        }
        deeper()
    }

    #[test]
    fn uses_helper() {
        assert_eq!(make_helper(), 1);
    }
}

#[test]
fn crate_root_test() {
    assert_eq!(helper(), 7);
}
"""

# 死态夹具一：#[test] 的 fn 落在另一个函数内部（N3 原形态）
FIXTURE_DEAD_NESTED_FN = """\
// 死用例形态：回归钉被插进另一个测试函数内部
#[cfg(test)]
mod tests {
    #[test]
    fn outer_test() {
        assert_eq!(1, 1);

        #[test]
        fn child_gate_cannot_widen_beyond_parent_preset() {
            assert_eq!(2, 2);
        }

        #[tokio::test]
        async fn async_dead_case() {
            assert_eq!(3, 3);
        }
    }
}
"""

# 死态夹具二：#[cfg(test)] mod 被嵌进 fn
FIXTURE_DEAD_CFG_MOD = """\
// 死用例形态：cfg(test) 模块整体被嵌进函数体
pub fn outer() {
    #[cfg(test)]
    mod tests {
        #[test]
        fn inner() {
            assert_eq!(1, 1);
        }
    }
}
"""

# 死态夹具三：#[test] 属性后没有 fn
FIXTURE_DEAD_ATTR_NO_FN = """\
// 死用例形态：测试属性挂错对象
#[test]
const NOT_A_TEST: i32 = 3;
"""

# 死态夹具四：测试 fn 落在普通块内
FIXTURE_DEAD_BLOCK = """\
// 死用例形态：测试 fn 落在块作用域内
pub fn outer() {
    {
        #[test]
        fn buried() {
            assert_eq!(1, 1);
        }
    }
}
"""

# 活态夹具二：impl / trait 内的 #[test] 不在本门判据面（rustc 自己报编译错）
FIXTURE_OK_ASSOC = """\
// 正常形态：impl/trait 内的 #[test] 不是「静默死用例」，本门不报
pub struct S;

impl S {
    #[test]
    fn associated() {
        assert_eq!(1, 1);
    }
}

pub trait T {
    #[test]
    fn method(&self);
}
"""

# 活态夹具三：属性与 fn 之间夹注释 / 夹别的属性（本门不得把属性「漏接」给后面的语句）
FIXTURE_OK_COMMENTS = """\
// 正常形态：属性与 fn 之间夹注释（文档注释、行尾注释、别的属性）
#[cfg(test)]
mod tests {
    #[test]
    /// 这是文档注释，夹在属性与 fn 之间
    fn doc_comment_between() {
        assert_eq!(1, 1);
    }

    #[test]
    #[ignore] // 行尾注释
    fn trailing_comment_after_attr() {
        assert_eq!(1, 1);
    }

    #[test]
    #[should_panic]
    fn other_attr_between() {
        panic!("boom");
    }
}
"""


def _run_case(tmp: Path, name: str, src: str, want_rc: int) -> tuple[bool, int, str]:
    """在一个临时目录里跑一个夹具 ⇒ (是否符合期望, 实得 rc, 摘要)。"""
    d = tmp / name.replace("·", "_").replace(" ", "_")
    d.mkdir(parents=True, exist_ok=True)
    (d / "fixture.rs").write_text(src, encoding="utf-8")
    findings, scanned, n_attrs = scan(d, (".rs",))
    rc = decide_rc(findings, scanned)
    detail = "; ".join(f.render() for f in findings) if findings else "无发现"
    ok = rc == want_rc
    print(
        f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}｜{name}｜"
        f"期望 rc={want_rc} 实得 rc={rc}｜scanned={scanned}｜attrs={n_attrs}｜{detail}"
    )
    return ok, rc, detail


def _run_entry_case(name: str, argv: list[str], want_rc: int,
                    want_mark: str | None = None) -> bool:
    """走入口 main() 的夹具 ⇒ 判据是否按期望判红/判绿。

    用它覆盖「退化输入」：扫描根是空目录、扩展名拼错 ⇒ 一个文件都没扫到
    ⇒ 门必须判红（退出码 2），不能判绿（判绿 = 门静默失效）。
    """
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
        rc = main(argv)
    blob = buf.getvalue()
    ok = rc == want_rc
    if ok and want_mark is not None:
        ok = want_mark in blob
    print(
        f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}｜{name}｜"
        f"期望 rc={want_rc} 实得 rc={rc}"
    )
    if not ok:
        for ln in blob.splitlines():
            print(f"{PREFIX}   {ln}")
        if want_mark is not None:
            print(f"{PREFIX}   期望出现标记：{want_mark}")
    return ok


def selftest() -> int:
    """合成夹具自测：死态（必须红）× 活态（必须绿）。"""
    cases: list[tuple[str, str, int]] = [
        ("活态·模块顶层与 mod 内测试", FIXTURE_OK, 0),
        ("活态·impl/trait 内的 test 属性不报", FIXTURE_OK_ASSOC, 0),
        ("活态·属性与 fn 之间夹注释不误报", FIXTURE_OK_COMMENTS, 0),
        ("死态·test 的 fn 嵌在另一个 fn 内", FIXTURE_DEAD_NESTED_FN, 1),
        ("死态·cfg(test) mod 嵌在 fn 内", FIXTURE_DEAD_CFG_MOD, 1),
        ("死态·test 属性后没有 fn", FIXTURE_DEAD_ATTR_NO_FN, 1),
        ("死态·test 的 fn 落在块作用域内", FIXTURE_DEAD_BLOCK, 1),
    ]
    failed = 0
    with tempfile.TemporaryDirectory(prefix="test-registration-selftest-") as tmpdir:
        tmp = Path(tmpdir)
        for name, src, want_rc in cases:
            ok, _rc, _detail = _run_case(tmp, name, src, want_rc)
            if not ok:
                failed += 1
        # ── 入口态（走 main()）：退化输入必须判红 ─────────────────────
        # 扫描根是空目录 / 扩展名拼错 ⇒ scanned == 0 ⇒ 判据根本没生效
        # ⇒ 必须判红（rc=2），判绿会让门静默失效（永绿）。
        empty = tmp / "empty_root"
        empty.mkdir(parents=True, exist_ok=True)
        ok = _run_entry_case(
            "死态·空扫描根（一个文件都没扫到）⇒ 判红",
            ["--root", str(empty)],
            2,
            "未扫描到任何文件",
        )
        if not ok:
            failed += 1
        wrong_ext = tmp / "wrong_ext_root"
        wrong_ext.mkdir(parents=True, exist_ok=True)
        (wrong_ext / "fixture.rs").write_text(FIXTURE_OK, encoding="utf-8")
        ok = _run_entry_case(
            "死态·扩展名拼错（一个文件都没扫到）⇒ 判红",
            ["--root", str(wrong_ext), "--ext", "rust"],
            2,
            "未扫描到任何文件",
        )
        if not ok:
            failed += 1
        ok = _run_entry_case(
            "活态·正常扫描根（扫到文件且无死用例）⇒ 判绿",
            ["--root", str(wrong_ext)],
            0,
            None,
        )
        if not ok:
            failed += 1
    if failed:
        raise RuntimeError(
            f"selftest: FAIL ({failed} failed) —— 门可能结构上不可能失败，判据不可信"
        )
    print(
        f"selftest: PASS (0 failed) —— {len(cases) + 3} 个合成夹具："
        f"死态（嵌套 test fn / 嵌套 cfg(test) mod / test 属性无 fn / 块内 test fn / "
        f"退化输入未扫到文件）全部判红，活态（模块顶层测试 / impl 内 test 不报 / "
        f"扫得到文件且无死用例）判绿 ⇒ 门可失败。"
    )
    return 0


# ── 入口 ────────────────────────────────────────────────────────────────


def _print_hints(root: Path) -> None:
    print(f"{PREFIX} 扫描根：{root}")
    print(
        f"{PREFIX} 判据：R1 嵌套 test fn（函数体内）｜R2 嵌套 cfg(test) mod｜"
        f"R3 test 属性后无 fn"
    )
    print(
        f"{PREFIX} 复跑：python3 plugins/scripts/ops/nt_test_registration_check.py"
        f"｜自证：python3 plugins/scripts/ops/nt_test_registration_check.py --selftest"
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description="死用例检测门：.rs 里写了但永不注册进测试清单的 #[test] 用例"
    )
    ap.add_argument(
        "--strict",
        action="store_true",
        help="与默认同义（本门是绝对判据：任何发现即红）",
    )
    ap.add_argument("--scan", action="store_true", help="显式写法：扫描判定（默认即扫描）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测本门能否失败")
    ap.add_argument("--root", default=None, help="扫描根目录（默认：仓库根）")
    ap.add_argument(
        "--ext",
        action="append",
        default=None,
        help="扩展名过滤（可重复；默认 .rs）",
    )
    args = ap.parse_args(argv)

    if args.selftest:
        try:
            return selftest()
        except RuntimeError as e:
            print(f"{PREFIX} {e}", file=sys.stderr)
            return 1

    root = Path(args.root).expanduser().resolve() if args.root else REPO
    exts = tuple(args.ext) if args.ext else (".rs",)
    if not root.is_dir():
        print(f"{PREFIX} 扫描根不存在或不是目录：{root}", file=sys.stderr)
        return 2

    _print_hints(root)
    try:
        findings, scanned, n_attrs = scan(root, exts)
    except OSError as e:
        print(f"{PREFIX} 扫描失败：{e}", file=sys.stderr)
        return 2

    for f in findings:
        print(f.render())
    rc = decide_rc(findings, scanned)
    print(
        f"{PREFIX} 扫描范围：{scanned} 个文件（扩展名过滤：{', '.join(exts) or '（空）'}）"
        f"｜测试属性出现 {n_attrs} 处"
    )
    if scanned == 0:
        print(
            f"{PREFIX} 未扫描到任何文件 ⇒ 判据未生效（退出码 2，不等于通过）："
            f"扫描根={root}，扩展名过滤={', '.join(exts) or '（空）'}",
            file=sys.stderr,
        )
    print(
        f"SUMMARY rc={rc} scanned={scanned} files {len(findings)} findings "
        f"attrs {n_attrs}"
    )
    return rc


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(2)
    except Exception as e:  # 顶层兜底：任何意外都算用法/IO 错
        print(f"{PREFIX} 意外错误：{e}", file=sys.stderr)
        sys.exit(2)
