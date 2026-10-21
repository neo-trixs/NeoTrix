#!/usr/bin/env python3
"""nt_decor_noise — 代码注释里的装饰性符号清理器（/////等）。

契约（ADR-RUST-PYTHON-SEAM §3）：`nt_` 前缀 + `--selftest` + 退出码 0/1/2
（0 全成 / 1 失败 / 2 用法错）。只用标准库，零构建即可跑。

## 为什么需要这个工具

本仓的规范是「代码文档里只有语言文字，不要搞这些装饰符号」。装饰符号在
注释里是纯噪声：它们不携带语义，只增加 diff 噪音并让「按内容搜索注释」
失效。本工具把这条规范**机械化**：

  - `--scan`  ：只读判定（门用），有装饰符号 ⇒ rc=1
  - `--clean` ：就地清理（`--apply` 才写盘，默认 dry-run 只报告）
  - `--selftest`：合成夹具自证（死态判红 / 活态判绿）

## 关键设计：只动**注释**，不动字符串字面量

装饰符号出现在**字符串字面量**里时，它往往是**内容**而非装饰：

    assert_eq!(x, 3, "三个 handler 都必须被派发到");   ← 断言消息，删了改变语义
    say "[worktree-gate] $n_dirty 个 worktree ..."     ← 运行时输出，被 .githooks/pre-push 依赖

⇒ 本工具按语言精确定位注释区，只在注释区里剥离装饰符号。

## 各语言的注释定位口径

| 语言 | 注释语法 | 定位方式 |
|------|---------|---------|
| Rust  | `//` `///` `//!` `/* */` | 自写词法扫描：跳过字符串/字符/原始字符串 |
| Python| `#` + docstring | `tokenize` 取 COMMENT token；docstring 用 `ast` 判定 |
| Shell | `#` | 跳过引号内与 heredoc 体 |
| JS/MJS| `//` `/* */` | 跳过字符串/模板串/regex 字面量 |

Python 用标准库 `tokenize`（不是正则）⇒ 注释与字符串天然分得开。
Rust/Shell/MJS 用状态机扫描器，同样不靠正则猜。

用法：
  python3 plugins/scripts/ops/nt_decor_noise.py --scan
  python3 plugins/scripts/ops/nt_decor_noise.py --clean --dry-run
  python3 plugins/scripts/ops/nt_decor_noise.py --clean --apply
  python3 plugins/scripts/ops/nt_decor_noise.py --selftest
"""
import argparse
import ast
import contextlib
import io
import os
import re
import shutil
import sys
import tempfile
import tokenize

# ── 装饰符号表 ────────────────────────────────────────────────────
# 只列「装饰性」的 emoji/符号。**不含**那些承载语义或被消费者依赖的字符。
#
# 为什么不按 Unicode 范围整体剥：emoji 里有**语义型**的（如 🔒 表示锁定、
#    📦 表示打包），也有**运行时输出契约型**的。逐个列举 ⇒ 每个都要能说清理由。
#
# 收录标准：**纯装饰**（强调/分段/装饰），删掉后句子语义不变。
#
# ⛔ **实测踩坑（2026-10-20）**：`// ① **emoji 宽度**：`🧠 📦 🔧 ⚡` 实测均占
#    **2 列**` 这行里，📦🔧⚡ 是**被测量的对象**（主题），不是装饰
#    ⇒ 删掉就把「证据」删了。所以语义型的一律不进本表。
DECORATIVE = {
    "⭐",  # WHITE MEDIUM STAR — 强调
    "★",  # BLACK STAR — 强调（但 在**字符串字面量**里也出现，见下）
    "⚠",  # WARNING SIGN — 警示前缀
    "✅",  # WHITE HEAVY CHECK MARK — 通过标记
    "❌",  # CROSS MARK — 失败标记
    "⛔",  # NO ENTRY — 禁止标记
    "🚫",  # PROHIBITED — 禁止
    "📌",  # PUSHPIN — 定位
    "🔍",  # MAGNIFYING GLASS — 检索
    "🎯",  # DIRECT HIT — 目标
    "💡",  # LIGHT BULB — 提示
    "✨",  # SPARKLES — 强调
    "🔥",  # FIRE — 热点
    "📎",  # PAPERCLIP — 附件
    "❗",  # EXCLAMATION — 强调
    "▶",  # BLACK RIGHT-POINTING TRIANGLE — 步骤标记
}

# **语义型**（永不删）：它们在句子里指代某个东西，删掉会改变语义。
#    🔴🟡🟢⚫ = 状态色；📦🔧🛠♻ = 某类工具/对象；🌐🔗⏰💰 = 领域名词；
#    🧪 = 测试；🧭 = 导航；⚡ = 性能；🔒 = 锁定。
# ⚠️ 但其中 ⚡💡📌🔍 在别的仓里也可能只作强调 ⇒ 下面的 `is_decor_ctx`
#    按**上下文**判：行内出现**其它**语义 emoji ⇒ 整行按语义处理，不删。
SEMANTIC_EMOJI = set("🔴🟡🟢⚫📦🔧🛠♻🧪🌐🔗⏰💰🧭🔒⚡💡📌🔍🎯✨🔥📎")

# FE0F 是 VARIATION SELECTOR-16（emoji 变体选择符），它必须与**基字符**
# 一起处理：单独留下 U+FE0F 会渲染成豆腐块。⇒ 见到它先向前回看基字符。
VS16 = "️"

# 需要一起处理的「基字符 + VS16」组合（如 "" = U+26A0 U+FE0F）。
DECORATIVE_BASE = {c for c in DECORATIVE}

CODE_EXTS = {".rs", ".py", ".sh", ".mjs", ".toml", ".txt", ".cfg", ".yaml", ".yml"}

# 存量清单文件名（自身被扫描跳过 ⇒ 不自指）
BASELINE_BASENAME = "decor-noise-baseline.txt"

SKIP_DIRS = {
    ".git", "target", "node_modules", ".worktrees", "models", "dist",
    ".backup", ".cache", ".project-map", ".neotrix-absorb", "output",
}


def _is_decor(ch):
    """单字符是否装饰符号（含 VS16 归并规则）。"""
    return ch in DECORATIVE


def is_decor_ctx(ch, line):
    """该位置的符号是否可当作**装饰**删除。

    上下文规则（实测踩坑后的修正）：
    若**同一行**出现了其它**语义型** emoji ⇒ 这一行在**谈论这些符号**
    （例：``// ① **emoji 宽度**：`🧠 📦 🔧 ⚡` 实测均占 **2 列**``）
    ⇒ 该行所有 emoji 都按语义处理，**一个都不删**。
    """
    if ch not in DECORATIVE:
        return False
    for other in SEMANTIC_EMOJI:
        if other != ch and other in line:
            return False
    return True


def strip_decor(text):
    """从一段**文本**里剥离装饰符号，并收拾它留下的空白。

    三件事一起做（分开做会留下难看的双空格 / 缺空格）：

    1. **删符号**：删掉整段连续装饰符号；VS16（U+FE0F，emoji 变体选择符）
       只在**基字符被删**时连带删 —— 若基字符不是装饰符号（如 🎉 U+1F389），
       它的 VS16 **保留**（删了会改变该 emoji 的呈现形态）。
    2. **收空白**：符号删掉后左右各留一个空格会变成 `//  warn`（双空格）。
       ⇒ 再删掉紧邻符号的**一个**空白字符，让分隔符仍恰好一个：
         `// foo` → `// foo`   `（它` → `（它是`   `//` → `//`
    3. **保分隔**：`// x`（符号紧贴注释符）删完必须留一个空格 ⇒ `// x`。
       否则会得到 `//x`，与仓库其它注释风格不一致。

    只删「一个」空白 ⇒ 缩进与对齐（如注释里的表格）不被压掉。
    **按行判定**（`is_decor_ctx`）：一行里若还有别的语义 emoji ⇒ 整行不删。
    """
    if not text:
        return text
    return "\n".join(_strip_decor_line(l) for l in text.split("\n"))


def _strip_decor_line(line):
    """单行内剥离装饰符号（行级上下文判定）。"""
    out = []
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if not is_decor_ctx(ch, line):
            out.append(ch)
            i += 1
            continue
        # ① 吞掉整段连续装饰符号 + 其后的 VS16
        j = i
        while j < n and is_decor_ctx(line[j], line):
            j += 1
        while j < n and line[j] == VS16:
            j += 1
        # ② 收空白 / ③ 保分隔（顺序重要）
        if out and out[-1] in "/#*":
            # 符号**紧贴注释符**（`// x`）⇒ 需要一个分隔空格。
            # 不能走「吃掉后面空白」那条路：那样 `// x` 会变成 `//x`（没分隔）。
            # 也不能靠 `j += 1` 跳过空格 —— 那是把空格**吞掉**，不是保留。
            if j < n:
                if line[j] in " \t":
                    out.append(" ")   # 把这个分隔空格**放进输出**
                    j += 1
                else:
                    out.append(" ")   # 没有空格 ⇒ 补一个
            # j >= n ⇒ 符号在行尾 ⇒ 留 `//`（不加尾随空格）
        elif j < n and line[j] in " \t":
            j += 1
        elif out and out[-1] in " \t":
            out.pop()
        i = j
    return "".join(out)


# ══════════════════════════════════════════════════════════════════
# Rust：词法扫描定位注释
# ══════════════════════════════════════════════════════════════════

def rust_comment_spans(text):
    """返回 Rust 文件里所有注释的 (start, end) 字符区间。

    状态机而非正则：Rust 里 `//` 可以出现在字符串内（URL 等），
    正则会把 `let s = "http://x";` 误判成注释 ⇒ 会**删掉字符串内容**。
    """
    spans = []
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        # 原始字符串 r"..." / r#"..."# / br#"..."#（可跨行）
        if c in "rb" and i + 1 < n and (text[i + 1] == '"' or text[i + 1] == "#"):
            j = i + 1
            if j < n and text[j] == "#":
                while j < n and text[j] == "#":
                    j += 1
            if j < n and text[j] == '"':
                hashes = text[i + 1:j].count("#") if text[i + 1] == "#" else 0
                close = '"' + "#" * hashes
                end = text.find(close, j + 1)
                i = (end + len(close)) if end >= 0 else n
                continue
        if c == '"':
            # 普通字符串（带转义）
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if c == "'":
            # 字符字面量或生命周期（'a）。跳过字符字面量；生命周期无害，照常处理。
            if i + 2 < n and text[i + 1] == "\\":
                i += 3
                continue
            if i + 2 < n and text[i + 2] == "'":
                i += 3
                continue
            i += 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i)
            if end < 0:
                end = n
            spans.append((i, end))
            i = end
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            # 块注释（Rust 支持嵌套）
            depth = 1
            j = i + 2
            while j < n and depth:
                if text[j] == "/" and j + 1 < n and text[j + 1] == "*":
                    depth += 1
                    j += 2
                elif text[j] == "*" and j + 1 < n and text[j + 1] == "/":
                    depth -= 1
                    j += 2
                else:
                    j += 1
            spans.append((i, j))
            i = j
            continue
        i += 1
    return spans


# ══════════════════════════════════════════════════════════════════
# Python：tokenize + ast
# ══════════════════════════════════════════════════════════════════

def python_comment_spans(text):
    """返回 Python 文件里注释与 docstring 的 (start, end) 区间。

    - COMMENT token：`#` 注释 ⇒ 标准库精确给出。
    - docstring：模块/类/函数的**首个**表达式字符串。ast 判定哪些 STRING
      token 是 docstring（ast.get_docstring 只给内容不给位置，故手工比对）。
    """
    spans = []
    docstring_starts = set()
    try:
        tree = ast.parse(text)
    except SyntaxError:
        tree = None
    if tree is not None:
        for node in ast.walk(tree):
            body = getattr(node, "body", None)
            if not isinstance(body, list) or not body:
                continue
            first = body[0]
            if not isinstance(first, ast.Expr):
                continue
            val = getattr(first, "value", None)
            if isinstance(val, ast.Constant) and isinstance(val.value, str):
                # ast 的 col_offset 是 **UTF-8 字节**偏移，tokenize 是 **字符**
                # 偏移 ⇒ 含多字节字符（是 3 字节）时两者对不上。
                # ⇒ 只用 **起始行号** 匹配（docstring 一定从行首缩进后开始，
                #    起始列在两种口径下都是「引号所在列」，无歧义）。
                docstring_starts.add(val.lineno)

    try:
        seen_docstring_line = set()
        for tok in tokenize.generate_tokens(io.StringIO(text).readline):
            if tok.type == tokenize.COMMENT:
                srow, scol = tok.start
                erow, ecol = tok.end
                spans.append(_offset_span(text, srow, scol, erow, ecol))
            elif tok.type == tokenize.STRING:
                srow, scol = tok.start
                erow, ecol = tok.end
                # docstring 判定：该行是 docstring 起始行，且**本行第一个** STRING
                # token 就是它（docstring 是语句首 ⇒ 同行若有别的串，它在后面）。
                # 不能只看「行号命中」：同一行可能还有运行时字符串。
                if srow in docstring_starts and srow not in seen_docstring_line:
                    seen_docstring_line.add(srow)
                    spans.append(_offset_span(text, srow, scol, erow, ecol))
    except (tokenize.TokenError, IndentationError, SyntaxError):
        # 语法坏掉的文件：只按能解析出的部分处理，不猜。
        pass
    return [s for s in spans if s is not None]


def _offset_span(text, srow, scol, erow, ecol):
    """把 (行, 列) 坐标转成字符区间偏移。"""
    lines = text.splitlines(keepends=True)
    if srow - 1 >= len(lines):
        return None
    start = sum(len(l) for l in lines[: srow - 1]) + scol
    if erow - 1 >= len(lines):
        end = len(text)
    else:
        end = sum(len(l) for l in lines[: erow - 1]) + ecol
    return (start, end)


# ══════════════════════════════════════════════════════════════════
# Shell：跳过引号与 heredoc
# ══════════════════════════════════════════════════════════════════

def shell_comment_spans(text):
    """返回 Shell 文件里注释的 (start, end) 区间。

    Shell 注释 = 行首（可空白）后的 `#`，且不在引号内、不在 heredoc 体内。
    """
    spans = []
    lines = text.splitlines(keepends=True)
    offset = 0
    heredoc_stack = []  # (delimiter, is_quoted)
    for line in lines:
        stripped = line.strip()
        # heredoc 体：直到遇到分隔符行
        if heredoc_stack:
            delim, quoted = heredoc_stack[-1]
            probe = stripped if not quoted else stripped
            if probe == delim:
                heredoc_stack.pop()
            offset += len(line)
            continue

        in_single = False
        in_double = False
        i = 0
        ln = len(line)
        while i < ln:
            ch = line[i]
            if ch == "\\" and not in_single:
                i += 2
                continue
            if ch == "'" and not in_double:
                in_single = not in_single
                i += 1
                continue
            if ch == '"' and not in_single:
                in_double = not in_double
                i += 1
                continue
            if ch == "#" and not in_single and not in_double:
                # 行首 # 或前面是空白 ⇒ 注释起始
                if i == 0 or line[i - 1] in " \t":
                    spans.append((offset + i, offset + len(line.rstrip("\n"))))
                    break
            i += 1
        # 探测本行是否开启 heredoc
        for m in re.finditer(r"<<-?\s*('?)([A-Za-z_][A-Za-z0-9_]*)\1", line):
            heredoc_stack.append((m.group(2), bool(m.group(1))))
        offset += len(line)
    return spans


# ══════════════════════════════════════════════════════════════════
# JS / MJS：跳过字符串、模板串、regex
# ══════════════════════════════════════════════════════════════════

def mjs_comment_spans(text):
    """返回 JS/MJS 文件里注释的 (start, end) 区间。

    跳过：单/双引号串、模板串（可含 `${}` 插值）、regex 字面量。
    regex 与除法的区分用「前一个有效字符」启发式（JS 的经典歧义）。
    """
    spans = []
    i = 0
    n = len(text)
    prev_sig = ""  # 前一个有效字符（判断 regex/除法）
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i)
            if end < 0:
                end = n
            spans.append((i, end))
            i = end
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            end = n if end < 0 else end + 2
            spans.append((i, end))
            i = end
            continue
        if c in "\"'":
            quote = c
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == quote:
                    i += 1
                    break
                i += 1
            prev_sig = quote
            continue
        if c == "`":
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == "`":
                    i += 1
                    break
                i += 1
            prev_sig = "`"
            continue
        if c == "/" and _regex_can_start(prev_sig):
            # regex 字面量
            j = i + 1
            in_class = False
            ok = False
            while j < n:
                ch = text[j]
                if ch == "\\":
                    j += 2
                    continue
                if ch == "\n":
                    break
                if ch == "[":
                    in_class = True
                elif ch == "]":
                    in_class = False
                elif ch == "/" and not in_class:
                    j += 1
                    ok = True
                    break
                j += 1
            if ok:
                while j < n and text[j].isalpha():
                    j += 1
                i = j
                prev_sig = "/"
                continue
        if not c.isspace():
            prev_sig = c
        i += 1
    return spans


def _regex_can_start(prev):
    """前一个有效字符 ⇒ `/` 可能是 regex 起手（否则是除法）。"""
    if prev == "":
        return True
    return prev not in ")]}" and not (prev.isalnum() or prev in "_$")


# ══════════════════════════════════════════════════════════════════
# 统一入口
# ══════════════════════════════════════════════════════════════════

def comment_spans(text, path):
    ext = os.path.splitext(path)[1].lower()
    if ext == ".rs":
        return rust_comment_spans(text)
    if ext == ".py":
        return python_comment_spans(text)
    if ext == ".sh":
        return shell_comment_spans(text)
    if ext in (".mjs", ".js", ".cjs"):
        return mjs_comment_spans(text)
    # 其它文本类（.toml/.txt/.yaml/.cfg）：按 `#` 注释处理
    return shell_comment_spans(text)


def find_decor_in_comments(text, path):
    """返回注释区里出现的**可删装饰符号** [(pos, char, line_no)]。

    判据与 `strip_decor` **完全一致**（同一套 `is_decor_ctx`）⇒ 扫描报的
    就是清理会删的，不会「报了却没删」或「删了却没报」。
    """
    hits = []
    decor_class = "[" + "".join(re.escape(c) for c in sorted(DECORATIVE)) + "]"
    for start, end in comment_spans(text, path):
        chunk = text[start:end]
        # 按行处理 ⇒ 上下文规则（同行有语义 emoji ⇒ 整行不删）可生效
        off = start
        for line in chunk.split("\n"):
            for m in re.finditer(decor_class, line):
                ch = m.group(0)
                if is_decor_ctx(ch, line):
                    hits.append((off + m.start(), ch,
                                 text.count("\n", 0, off + m.start()) + 1))
            off += len(line) + 1
    return hits


def clean_text(text, path):
    """返回清理后的文本（只改注释区）与被改动字符数。

    实现方式：按注释区间**倒序**替换（避免前面的替换让后面的偏移失效），
    每段用 `strip_decor` 处理 ⇒ VS16 与其它装饰符号的处理只有一份实现，
    不会出现「扫描用一套、替换用另一套」的漂移。
    """
    spans = comment_spans(text, path)
    if not spans:
        return text, 0
    # 合并重叠区间（docstring 与 comment 理论上不重叠，但保险）
    spans = sorted(spans)
    merged = []
    for s, e in spans:
        if merged and s <= merged[-1][1]:
            merged[-1] = (merged[-1][0], max(merged[-1][1], e))
        else:
            merged.append((s, e))

    changed = 0
    out = text
    for s, e in reversed(merged):
        chunk = out[s:e]
        cleaned = strip_decor(chunk)
        if cleaned != chunk:
            # 计数用**长度差**，不是逐位比对：`strip_decor` 只删不插 ⇒
            #    长度差 == 被删字符数。逐位 zip 比对会在删除后整体错位 ⇒ 计数虚高。
            changed += len(chunk) - len(cleaned)
            out = out[:s] + cleaned + out[e:]
    return out, changed


def iter_code_files(root, exts=None):
    """遍历仓库里的代码文件（跳过归档/生成物目录 + 基线清单自身）。"""
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS and not d.startswith("_superseded")]
        for fn in filenames:
            p = os.path.join(dirpath, fn)
            ext = os.path.splitext(fn)[1].lower()
            if exts and ext not in exts:
                continue
            if ext not in CODE_EXTS:
                continue
            # 基线清单**自身**跳过：它要逐行列出别的文件的违规，若它也带装饰
            # 符号 ⇒ 自己判自己红（自指）。清单头用普通文字即可。
            if os.path.basename(p) == BASELINE_BASENAME:
                continue
            yield p


def load_baseline(baseline):
    """读存量清单 ⇒ {相对路径: 登记处数}。

    格式：每行 `<相对路径>\t<剩余处数>[\t<说明>]`，`#` 开头为注释行。
    解析必须与**写入口径一致** ⇒ 抽成共用函数。
    （曾因读写两处各写一遍而漂移：写侧全量重建、读侧按旧格式解析 ⇒ 口径不一致。）
    """
    allowed = {}
    if not baseline or not os.path.exists(baseline):
        return allowed
    with open(baseline, encoding="utf-8") as f:
        for line in f:
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            parts = line.split("\t", 1)
            path = os.path.normpath(parts[0].strip())
            try:
                n = int(parts[1].strip().split("\t", 1)[0])
            except (IndexError, ValueError):
                n = 0
            allowed[path] = n
    return allowed


def scan(root, exts=None, verbose=True, baseline=None):
    """只读扫描：返回**硬违规** [(path, line, char)] 列表。

    baseline（可选）：存量清单，每行 `<相对路径>\t<剩余处数>`。
    口径 = **棘轮**（不是豁免）：
      - 清单里的文件**不算硬违规**（它们是已登记的存量债）；
      - 但若某文件的实际处数 **超过**清单登记数 ⇒ 说明**新增了**装饰符号
        ⇒ 判红（否则清单会变成永久遮蔽罩 —— 那正是「空转门」的形状）。
      - 清单只登记**确实还有**违规的文件 ⇒ 清理完自动消失 ⇒ 单调收缩。
    """
    findings = []
    allowed = load_baseline(baseline)
    for p in iter_code_files(root, exts):
        try:
            text = open(p, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        for _pos, ch, line in find_decor_in_comments(text, p):
            findings.append((p, line, ch))

    # 按文件分组 ⇒ 应用棘轮（实际处数 vs 登记处数）
    byfile = {}
    for p, line, ch in findings:
        byfile.setdefault(os.path.normpath(os.path.relpath(p, root)), []).append((p, line, ch))

    hard = []
    regressed = []
    shrinkable = []
    for rel, items in sorted(byfile.items()):
        limit = allowed.get(rel)
        if limit is None:
            hard.extend(items)          # 未登记 ⇒ 全新违规
        elif len(items) > limit:
            hard.extend(items[limit:])   # 登记过但变多 ⇒ 新增 ⇒ 硬违规（棘轮）
            regressed.append((rel, len(items), limit))
    # 基线漂移 = **空头额度**：登记数 > 实际数 ⇒ 那段额度可被**无声**塞回符号
    # （实测：清理后基线未收缩 ⇒ 104 个已清空的文件各留额度，合计 1733 处）
    for rel, lim in sorted(allowed.items()):
        now = len(byfile.get(rel, []))
        if now < lim:
            shrinkable.append((rel, lim, now))
    if verbose:
        if hard:
            byf = {}
            for p, line, ch in hard:
                byf.setdefault(p, []).append((line, ch))
            print("[decor-noise] FAIL —— 注释里存在装饰符号：")
            for p in sorted(byf):
                its = byf[p]
                chars = "".join(sorted({c for _l, c in its}))
                print("  %s  (%d 处: %s)" % (os.path.relpath(p, root), len(its), chars))
            for rel, now, lim in regressed:
                print("  ! %s 已登记 %d 处，现为 %d 处 ⇒ 新增 ⇒ 判红（棘轮）" % (rel, lim, now))
        else:
            print("[decor-noise] PASS —— 代码注释里无装饰符号")
        if allowed:
            known = [f for f in findings
                     if os.path.normpath(os.path.relpath(f[0], root)) in allowed]
            if known:
                print("[decor-noise] NOTE —— 已登记存量 %d 处（%d 个文件，清完后收缩清单）"
                      % (len(known), len({f[0] for f in known})))
        if shrinkable:
            print("[decor-noise] WARN —— 基线**可收缩**（登记 > 现存 ⇒ 那段**空头额度**"
                  "可被无声塞回符号，门会漏判）：")
            for rel, lim, now in shrinkable[:10]:
                print("  ~ %s 登记 %d 现存 %d ⇒ 可收缩 %d 处" % (rel, lim, now, lim - now))
            if len(shrinkable) > 10:
                print("  ... 共 %d 个文件 / %d 处空头额度"
                      % (len(shrinkable), sum(l - n for _r, l, n in shrinkable)))
            print("  ⇒ 收缩命令：python3 plugins/scripts/ops/nt_decor_noise.py --update-baseline")
    return hard


def clean(root, exts=None, apply=False, verbose=True):
    """清理注释里的装饰符号。apply=False ⇒ 只报告（dry-run）。"""
    total = 0
    touched = 0
    for p in iter_code_files(root, exts):
        try:
            text = open(p, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        new, changed = clean_text(text, p)
        if not changed:
            continue
        touched += 1
        total += changed
        if verbose:
            print("  %s  %d 处" % (os.path.relpath(p, root), changed))
        if apply:
            with open(p, "w", encoding="utf-8") as f:
                f.write(new)
    if verbose:
        mode = "已写盘" if apply else "dry-run（未写盘）"
        print("[decor-noise] %s：%d 个文件，%d 处装饰符号" % (mode, touched, total))
    return total


# ══════════════════════════════════════════════════════════════════
# 自检
# ══════════════════════════════════════════════════════════════════

def selftest():
    fails = []

    def check(name, cond):
        if not cond:
            fails.append(name)

    # ① 装饰符号基本剥离（连带收拾它留下的空白，避免 `//  warn` 双空格）
    check("strip basic", strip_decor("⭐ hello") == "hello")
    check("strip multi", strip_decor("⭐⭐ ok") == "ok")
    check("strip vs16", strip_decor("⚠️ warn") == "warn")
    check("strip keeps text", strip_decor("normal text") == "normal text")
    check("strip collapses space", strip_decor("// ⭐ foo") == "// foo")
    check("strip trailing", strip_decor("// ⭐") == "//")
    check("strip no leading space", strip_decor("（⭐⭐ 它") == "（它")

    # ② Rust：字符串里的 必须原样保留
    rust = 'let s = "⭐ in string";\n// ⭐ in comment\n'
    hits = find_decor_in_comments(rust, "x.rs")
    check("rust string kept", len(hits) == 1)
    check("rust comment hit", hits and hits[0][2] == 2)
    new, ch = clean_text(rust, "x.rs")
    check("rust string intact", '"⭐ in string"' in new)
    check("rust comment cleaned", "// in comment" in new)
    # 计数口径 = **被删字符数**（符号 + 随之收掉的一个空白）
    check("rust changed count", ch == 2)

    # ③ Rust：URL 里的 // 不能被当成注释
    url = 'let u = "http://x/⭐";\n'
    check("rust url not comment", len(find_decor_in_comments(url, "x.rs")) == 0)

    # ④ Rust：原始字符串跨行
    raw = 'let r = r#"⭐\nstill raw"#;\n// ⭐ c\n'
    hits = find_decor_in_comments(raw, "x.rs")
    check("rust raw string kept", len(hits) == 1 and hits[0][2] == 3)

    # ⑤ Python：注释与 docstring 分开，运行时串保留
    py = '"""⭐ docstring"""\n# ⭐ comment\nx = "⭐ string"\n'
    hits = find_decor_in_comments(py, "x.py")
    check("py docstring+comment", len(hits) == 2)
    check("py string kept", len(find_decor_in_comments('x = "⭐ s"\n', "x.py")) == 0)

    # ⑤b Python：docstring 与运行时串同行 ⇒ 只有 docstring 被判注释
    py2 = 'def f():\n    """⭐ doc"""\n    return "⭐ runtime"\n'
    hits2 = find_decor_in_comments(py2, "x.py")
    check("py doc not runtime", len(hits2) == 1)

    # ⑥ Shell：引号内的 # 不是注释
    sh = 'echo "⭐ # not comment"\n# ⭐ real comment\n'
    hits = find_decor_in_comments(sh, "x.sh")
    check("sh quote kept", len(hits) == 1 and hits[0][2] == 2)

    # ⑦ MJS：regex 里的 // 不是注释
    js = 'const r = /a\\/\\/b/;\n// ⭐ c\n'
    hits = find_decor_in_comments(js, "x.mjs")
    check("mjs regex kept", len(hits) == 1 and hits[0][2] == 2)

    # ⑧ 幂等：清理后再清理 ⇒ 无变化
    src = '// ⭐ a\nlet s = "⭐ b";\n'
    once, _ = clean_text(src, "x.rs")
    twice, ch2 = clean_text(once, "x.rs")
    check("idempotent", once == twice and ch2 == 0)

    # ⑨ 行数不变（基线按行号定位 ⇒ 改了会全盘失效）
    multi = "// ⭐ a\nfn x() {}\n// ⭐ b\n"
    newm, _ = clean_text(multi, "x.rs")
    check("line count stable", newm.count("\n") == multi.count("\n"))

    # ⑩ 无装饰符号 ⇒ 完全不动
    clean_src = '// plain\nlet s = "text";\n'
    newc, chc = clean_text(clean_src, "x.rs")
    check("no-op clean", newc == clean_src and chc == 0)

    # ⑪ 多种符号都要剥（不止）
    multi_sym = '// ⛔ ✅ ❌ ⚠ ★ ▶\nlet s = "⛔ keep";\n'
    new11, ch11 = clean_text(multi_sym, "x.rs")
    check("multi symbol stripped", "⛔" not in new11.split("\n")[0] and "✅" not in new11)
    # 6 个符号 + 6 个随之收掉的空白 = 12
    check("multi symbol count", ch11 == 12)
    check("multi symbol string kept", '"⛔ keep"' in new11)

    # ⑫ VS16（emoji 变体选择符）必须跟着基字符一起走，否则留豆腐块
    vs = '// ⚠️ warn\n'
    new12, ch12 = clean_text(vs, "x.rs")
    check("vs16 removed", "️" not in new12 and new12.strip() == "// warn")

    # ⑬ 非装饰 emoji 的 VS16 必须保留（删了会改变该 emoji 的呈现形态）
    keep = '// 🎉 done\n'
    new13, ch13 = clean_text(keep, "x.rs")
    check("non-decor vs16 kept", new13 == keep and ch13 == 0)

    # ⑭【实测缺陷回归】语义 emoji 被测量时**不能删**（删了就把证据删了）
    #     `// ① **emoji 宽度**：`🧠 📦 🔧 ⚡` 实测均占 **2 列**`
    subj = '// ① **emoji 宽度**：`🧠 📦 🔧 ⚡` 实测均占 **2 列**\n'
    new14, ch14 = clean_text(subj, "x.rs")
    check("semantic emoji kept", new14 == subj and ch14 == 0)

    # ⑮【实测缺陷回归】同行有语义 emoji ⇒ 该行的装饰符号也不删
    mixed = '// ⭐ 这个 📦 是被测对象\n'
    new15, ch15 = clean_text(mixed, "x.rs")
    check("mixed line kept", new15 == mixed and ch15 == 0)

    # ⑯【实测缺陷回归】符号紧贴注释符时删完要留空格（`//x` → `// x`）
    tight = '//⛔ 不 derive(Debug)\n'
    new16, ch16 = clean_text(tight, "x.rs")
    check("tight marker spaced", new16 == '// 不 derive(Debug)\n')

    # ⑰ 扫描口径必须与清理口径一致（不会「报了却没删」）
    a = '// ⭐ a\nlet s = "⭐ b";\n// ⭐ 📦 c\n'
    hits_a = find_decor_in_comments(a, "x.rs")
    new_a, ch_a = clean_text(a, "x.rs")
    check("scan==clean口径", len(hits_a) == 1 and ch_a == 2)

    # ⑱ 语义 emoji 单独一行（无其它 emoji）⇒ 不在语义表 ⇒ 也不该被删
    only_sem = '// 📦 打包说明\n'
    new18, ch18 = clean_text(only_sem, "x.rs")
    check("semantic-only kept", new18 == only_sem and ch18 == 0)

    # ⑲–㉕【实测缺陷回归】**基线棘轮**判定（门的「过 / 不过」逻辑，原先零覆盖）
    #     夹具用临时目录 ⇒ 不依赖仓库状态（避免「什么都没扫到」的假绿）。
    tmp = tempfile.mkdtemp(prefix="decor_noise_selftest_")
    try:
        a_rs = os.path.join(tmp, "a.rs")     # 未登记 ⇒ 有符号就判红
        b_rs = os.path.join(tmp, "b.rs")     # 已登记 ⇒ 按登记数判
        io.open(a_rs, "w", encoding="utf-8").write("// ⭐ a\n")
        io.open(b_rs, "w", encoding="utf-8").write("// ⭐ b\n")
        bl = os.path.join(tmp, "baseline.txt")

        # ⑲ 活态：登记数 = 实际数 ⇒ b.rs 不判红；未登记的 a.rs 判红
        io.open(bl, "w", encoding="utf-8").write("b.rs\t1\t待清理\n")
        hard = scan(tmp, None, verbose=False, baseline=bl)
        hard_rel = {os.path.relpath(p, tmp) for p, _l, _c in hard}
        check("未登记文件判红", hard_rel == {"a.rs"})
        check("登记数内不判红", "b.rs" not in hard_rel)

        # ⑳ 死态：登记数 < 实际数 ⇒ 棘轮判红（登记 0、实际 1）
        io.open(bl, "w", encoding="utf-8").write("b.rs\t0\t待清理\n")
        hard2 = scan(tmp, None, verbose=False, baseline=bl)
        check("棘轮：登记数不足判红",
              {os.path.relpath(p, tmp) for p, _l, _c in hard2} == {"a.rs", "b.rs"})

        # ㉑【关键】update_baseline **不得新增**未登记文件
        #     （旧口径是全量重建 ⇒ 跑一次就把新欠账洗白 ⇒ 门当场空转）
        update_baseline(tmp, None, bl)
        rows = load_baseline(bl)
        check("update 不新增未登记文件", set(rows) == {"b.rs"})
        check("update 不新增未登记文件（无 a.rs）", "a.rs" not in rows)

        # ㉒【关键】已登记文件的登记数被改成**实际数**（不留空头额度）
        check("update 收缩到实际值", rows.get("b.rs") == 1)

        # ㉓ 清零后从清单消失（清单单调收缩）
        io.open(b_rs, "w", encoding="utf-8").write("// clean\n")
        update_baseline(tmp, None, bl)
        check("清零即从清单消失", load_baseline(bl) == {})

        # ㉔ 基线漂移（登记 > 现存 ⇒ 空头额度）必须**可见**，否则可无声塞回符号
        io.open(bl, "w", encoding="utf-8").write("b.rs\t5\t待清理\n")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            scan(tmp, None, verbose=True, baseline=bl)
        out = buf.getvalue()
        check("漂移可见：WARN 出现", "WARN" in out)
        check("漂移可见：列出该文件", "b.rs" in out)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    if fails:
        print("selftest FAIL: %s" % ", ".join(fails))
        return 1
    print("selftest ok: nt_decor_noise")
    return 0


def update_baseline(root, exts=None, baseline=None):
    """**收缩**基线：只把**已登记**文件的剩余处数改成实际值。

    口径（2026-10-21 修正；旧口径有两个洞，合计可让门**空转**）：
      ① **不新增**：新出现的带符号文件**不登记** ⇒ 仍判红
         （旧口径是「全量重建」⇒ 跑一次 --update-baseline 就把新欠账**洗白**
          ⇒ 门当场失效。实测旧基线 104 文件/1741 处，实际只剩 21 文件/69 处）
      ② **不留空头**：已登记文件的登记数改成**实际数** ⇒ 额度 = 0
         ⇒ 重新塞进一个符号就判红（旧口径下 98 个已清空的文件各留额度，
         合计 **1733 处**可被无声塞回；`neobot-ui-smoke.mjs` 登记 277、现存 0）
      ③ 已登记但已清零的文件从清单消失 ⇒ 清单单调收缩
    """
    hits = {}
    for p in iter_code_files(root, exts):
        try:
            text = open(p, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError):
            continue
        f = find_decor_in_comments(text, p)
        if f:
            hits[os.path.normpath(os.path.relpath(p, root))] = len(f)

    allowed = load_baseline(baseline)
    # 只收缩：已登记 ∧ 现存 > 0 ⇒ 登记数 = 现存数；清零 ⇒ 从清单消失
    new_rows = {path: hits[path] for path in allowed if hits.get(path, 0) > 0}

    with open(baseline, "w", encoding="utf-8") as fh:
        fh.write("# 装饰符号存量清单（decor-noise）—— 每行：<相对路径>\t<剩余处数>\t<说明>\n")
        fh.write("# 只登记**确实还有**装饰符号的文件，清理完自动消失，故清单单调收缩。\n")
        fh.write("# 本清单**不是豁免**：清单里的文件仍会被 --clean 清理，也仍会被报告。\n")
        fh.write("# 口径（2026-10-21）：--update-baseline **只收缩、不新增** ——\n")
        fh.write("#   新出现的带符号文件**不登记**（仍判红）；已登记文件的登记数改为**实际数**\n")
        fh.write("#   （不留空头额度，否则清理过的文件可被无声塞回符号）。\n")
        for path in sorted(new_rows):
            fh.write("%s\t%d\t待清理\n" % (path, new_rows[path]))
    dropped = len(allowed) - len(new_rows)
    print("[decor-noise] 基线已收缩：%d 个文件 / %d 处（原 %d 个文件；清零移除 %d 个；未新增）"
          % (len(new_rows), sum(new_rows.values()), len(allowed), dropped))
    return new_rows


def main(argv=None):
    ap = argparse.ArgumentParser(description="代码注释里的装饰符号清理器")
    ap.add_argument("--scan", action="store_true", help="只读扫描（门用）：有装饰符号则 rc=1")
    ap.add_argument("--clean", action="store_true", help="清理注释里的装饰符号")
    ap.add_argument("--apply", action="store_true", help="真正写盘（默认 dry-run）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检")
    ap.add_argument("--update-baseline", action="store_true", help="重建存量清单")
    ap.add_argument("--baseline", default="plugins/scripts/decor-noise-baseline.txt", help="存量清单路径")
    ap.add_argument("--root", default=".", help="仓库根（默认当前目录）")
    ap.add_argument("--ext", default="", help="逗号分隔的扩展名过滤，如 .rs,.py")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = os.path.abspath(args.root)
    exts = set(x.strip() for x in args.ext.split(",") if x.strip()) or None
    baseline = args.baseline if os.path.isabs(args.baseline) else os.path.join(root, args.baseline)

    if args.update_baseline:
        update_baseline(root, exts, baseline)
        return 0
    if args.scan:
        findings = scan(root, exts, baseline=baseline)
        return 1 if findings else 0
    if args.clean:
        if args.apply:
            clean(root, exts, apply=True)
            return 0
        clean(root, exts, apply=False)
        return 0
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
