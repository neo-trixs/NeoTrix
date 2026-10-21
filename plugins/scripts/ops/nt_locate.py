#!/usr/bin/env python3
"""nt_locate — 选择器/组件名 → 代码点（文件:行）精准定位.

吸收 Agentation 思想：人类点选（selector/component/sourceFile）必须
落地到可微操作的精确代码点，而不是模糊描述。本工具分层定位：

  L1 sourceFile 直达：basename 全仓找文件，行内再定 token 行
  L2 组件/类 token grep：选择器拆 token，按覆盖度排名
  L3 兜底：selector 原串全文搜
  L4（可选）AST 层：tree-sitter 解析 .rs/.py，命中行标**最内层作用域**
      （fn/impl/struct/def/class），component 命中定义名直接给**定义行**。

输出按置信排序的 file:line:hit 行（给 agent 做微操作前读上下文用）。
只读不写，零硬依赖（rg 优先，fallback grep）；AST 层是**可选依赖**
（tree_sitter / tree_sitter_rust / tree_sitter_python），缺任一包 ⇒
自动降级回 L1/L2/L3，且**降级在 stderr 可见**（不静默）。

用法:
  python3 scripts/ops/nt_locate.py --selector ".sidebar > button.primary" --root .
  python3 plugins/scripts/ops/nt_locate.py --component RsiCycle --source-file nt_rsi_cycle --root .
  python3 plugins/scripts/ops/nt_locate.py --selftest
  python3 plugins/scripts/ops/nt_locate.py --ast off ...   # 禁用 AST 层（只走三层）
  python3 plugins/scripts/ops/nt_locate.py --ast on ...    # 缺包即报错退出（禁静默降级）
"""
import argparse
import bisect
import importlib
import json
import os
import re
import shutil
import subprocess
import sys

RG = shutil.which("rg")
TEXT_EXTS = {".rs", ".ts", ".tsx", ".js", ".jsx", ".py", ".vue", ".svelte",
            ".html", ".css", ".scss", ".json", ".toml", ".yaml", ".yml", ".md",
            ".sh", ".sql", ".ron", ".nt"}
DEFAULT_INDEX = ".project-map/codemap.json"


def load_index(root):
    for cand in (os.path.join(root, DEFAULT_INDEX), DEFAULT_INDEX):
        if os.path.isfile(cand):
            try:
                with open(cand, encoding="utf-8") as fh:
                    return json.load(fh), cand
            except (OSError, ValueError):
                pass
    return None, None


def item_text(item):
    """Normalise an index item to (text, line).

    v1 schema (2026-09-24): items were bare strings  -> "fn foo", 0
    v2 schema (2026-09-29): items are dicts           -> "fn foo", 42

    Both are accepted so an old codemap.json still works (R-EXIST: the
    index is regenerated on a different cadence than the code).
    """
    if isinstance(item, dict):
        name = item.get("name", "")
        kind = item.get("kind", "")
        vis = item.get("vis", "")
        line = item.get("line", 0) or 0
        sig = item.get("sig", "")
        text = (kind + " " + name).strip()
        if vis and vis not in ("pub", "export"):
            text = vis + " " + text
        if sig and len(sig) > len(text):
            text = sig
        return text, line
    return str(item), 0


def locate_index(doc, selector="", component="", source_file="", limit=15):
    """L0: 索引直查（毫秒级）。basename 全等 > item/modpath 包含 > token 覆盖。"""
    hits = []
    seen = set()

    def add(score, path, text, line=0):
        key = (path, line)
        if key in seen:
            return
        seen.add(key)
        hits.append((score, path, line, text[:160]))

    files = doc.get("files", [])
    toks = ([component] if component else []) + tokens_of(selector)
    toks = [t for t in toks if t][:6]
    base = os.path.basename(source_file) if source_file else ""

    if base:
        for f in files:
            if os.path.basename(f["path"]) == base:
                add(100, f["path"], "<index-file> area=%s tree=%s loc=%d"
                    % (f["area"], f.get("tree", "?"), f["loc"]))
                # 行内定点：items 命中。v2 schema 的 item 带 line ⇒ 直接给行号。
                for tok in ([component] + toks)[:4]:
                    if not tok:
                        continue
                    low = tok.lower()
                    for item in f.get("items", []):
                        s, line = item_text(item)
                        if low in s.lower():
                            loc = "<index-item%s> %s" % (("@L%d" % line) if line else "", s)
                            add(95, f["path"], loc, line)
                            break
    if component:
        low = component.lower()
        for f in files:
            matched = False
            for item in f.get("items", []):
                s, line = item_text(item)
                if low in s.lower():
                    add(90, f["path"], "<index-item%s> %s"
                        % (("@L%d" % line) if line else "", s), line)
                    matched = True
            if not matched and f.get("modpath") and low in f["modpath"].lower():
                add(80, f["path"], "<index-mod> " + (f["modpath"] or ""))
    if toks and len(hits) < limit:
        for f in files:
            blob = " ".join(item_text(i)[0] for i in f.get("items", [])) \
                + " " + (f.get("modpath") or "") + " " + f["path"]
            low = blob.lower()
            c = sum(1 for t in toks if t.lower() in low)
            if c >= max(1, len(toks) - 1):
                add(50 + c, f["path"], "<index-cover %d/%d>" % (c, len(toks)))
    hits.sort(key=lambda h: -h[0])
    return [{"score": s, "file": f, "line": ln, "hit": t} for s, f, ln, t in hits[:limit]]


def audit_index(doc, root):
    """完整性审计：文件系统 vs 索引。返回 (missing, extra, rs_cov)。"""
    have = set()
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames
                       if d not in ("target", ".git", "node_modules", "thirdparty",
                                    "__pycache__", ".venv", "dist", "build", "models")
                       and not (d.startswith(".") and d != ".github")]
        for fn in filenames:
            if os.path.splitext(fn)[1] in TEXT_EXTS:
                have.add(os.path.relpath(os.path.join(dirpath, fn), root))
    indexed = set(f["path"] for f in doc.get("files", []))
    missing = sorted(have - indexed)
    extra = sorted(indexed - have)
    rs_have = sorted(p for p in have if p.endswith(".rs"))
    rs_hit = [p for p in rs_have if p in indexed]
    return missing, extra, (len(rs_hit), len(rs_have))


def tokens_of(selector):
    parts = re.split(r"[.#>\s+~:\[\]()\"'=,]+", selector or "")
    return [t for t in parts if len(t) >= 2]


def run_grep(pattern, root, files_with_matches=False):
    if RG:
        cmd = [RG, "-n", "--no-heading", "--glob", "!target/**",
               "--glob", "!.git/**", "--glob", "!node_modules/**",
               "--glob", "!thirdparty/**", pattern, root]
        if files_with_matches:
            cmd[3:3] = ["-l"]
    else:
        cmd = ["grep", "-rn", "--exclude-dir=target", "--exclude-dir=.git",
               pattern, root]
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return []
    return p.stdout.decode("utf-8", errors="ignore").splitlines()


def locate(selector="", component="", source_file="", root=".", limit=15):
    hits = []  # (score, file, line, text)
    seen = set()

    def add(score, file, line, text):
        key = (file, line)
        if key in seen:
            return
        seen.add(key)
        hits.append((score, file, line, text.strip()[:160]))

    # L1: sourceFile 直达
    if source_file:
        base = os.path.basename(source_file)
        for line in run_grep(re.escape(base), root, files_with_matches=True):
            f = line.strip()
            if not f or not os.path.splitext(f)[1] in TEXT_EXTS:
                pass
            if base in os.path.basename(f):
                add(100, f, 0, f"<file-match> {base}")
                # 行内再定：用 component/selector token 定行
                for tok in ([component] + tokens_of(selector))[:4]:
                    if not tok:
                        continue
                    for gl in run_grep(re.escape(tok), f):
                        m = re.match(r"^(.*?):(\d+):(.*)$", gl)
                        if m:
                            add(90, m.group(1), int(m.group(2)), m.group(3))

    # L2: token 覆盖度排名
    toks = ([component] if component else []) + tokens_of(selector)
    toks = [t for t in toks if t][:6]
    if toks and len(hits) < limit:
        per_tok = {}
        for tok in toks:
            files = set()
            for gl in run_grep(re.escape(tok), root, files_with_matches=True):
                f = gl.strip()
                if f:
                    files.add(f)
            per_tok[tok] = files
        from collections import Counter
        cov = Counter()
        for tok, files in per_tok.items():
            for f in files:
                cov[f] += 1
        for f, c in cov.most_common(limit):
            if c >= max(1, len(toks) - 1):
                add(50 + c, f, 0, f"<token-cover {c}/{len(toks)}>")

    # L3: 原串兜底
    if selector and len(hits) < 3:
        for gl in run_grep(re.escape(selector), root)[:limit]:
            m = re.match(r"^(.*?):(\d+):(.*)$", gl)
            if m:
                add(10, m.group(1), int(m.group(2)), m.group(3))

    hits.sort(key=lambda h: -h[0])
    return [{"score": s, "file": f, "line": ln, "hit": t} for s, f, ln, t in hits[:limit]]


# ══ AST 层（可选依赖：tree-sitter）══════════════════════════════════════
# 机制取自 tree-sitter/tree-sitter（MIT）：增量解析（parse 带 old_tree）
# + 命中行标**最内层作用域** + component 命中定义名直接给**定义行**。
# 三包齐备才启用；缺任一 ⇒ 整体降级回 L1/L2/L3，并在 stderr 打印降级
# 提示（不静默）。AST 层只**追加字段**，不改分数、不改排序、不改既有
# 字段 ⇒ 三层行为不受影响。

AST_REQUIRED = ("tree_sitter", "tree_sitter_rust", "tree_sitter_python")
AST_EXT_LANG = {".rs": "rust", ".py": "python"}
# 作用域节点 —— 决定「最内层作用域」标签
AST_SCOPE_KINDS = {
    "rust": {
        "function_item": "fn",
        "impl_item": "impl",
        "struct_item": "struct",
        "enum_item": "enum",
        "union_item": "union",
        "trait_item": "trait",
        "mod_item": "mod",
        "type_item": "type",
        "macro_definition": "macro",
    },
    "python": {
        "function_definition": "def",
        "class_definition": "class",
    },
}
# 定义节点 —— 决定 def_line。impl_item **不算**：impl Foo 是作用域，
# Foo 的定义处是 struct Foo（否则 def_line 会指向 impl 块行）。
AST_DEF_KINDS = {
    "rust": {
        "function_item", "struct_item", "enum_item", "union_item",
        "trait_item", "mod_item", "type_item", "macro_definition",
    },
    "python": {"function_definition", "class_definition"},
}


def _make_parser(ts, lang_mod):
    """构造解析器：**兼容 tree-sitter 新旧两版 API**。

    2026-10-21 实测（本机 tree_sitter 0.26.0）：`lang_mod.language()` 返回
    **PyCapsule**，必须 `ts.Language(capsule)` 包一层；旧版（0.20–0.24）直接
    返回 Language。⇒ 两版都试，任一成功即用；都失败 ⇒ 上层判「不可用」并**可见降级**。
    """
    raw = lang_mod.language()
    lang = raw
    try:
        lang = ts.Language(raw)   # 新版：PyCapsule → Language
    except Exception:
        lang = raw                # 旧版：本身就是 Language
    parser = ts.Parser()
    try:
        parser.language = lang     # 0.22+ 属性式
    except Exception:
        parser.set_language(lang) # 旧版方法式
    return parser


class AstCtx:
    """AST 层上下文。

    available=False ⇒ 整体降级：enrich_ast 原样返回命中（三层结果不受影响），
    degrade_notice() 给出**可见**的降级说明（stderr 打印，不静默）。
    """

    def __init__(self, missing=None, reason="", parsers=None):
        self.missing = list(missing or [])
        self.reason = reason or ""
        self.parsers = parsers or {}
        self.trees = {}          # abs path -> {"key": (mtime,len), "tree":…, "src":…}
        self.available = bool(self.parsers) and not self.missing

    @classmethod
    def probe(cls):
        """探测三包；缺任一（或语法包 ABI 不兼容）⇒ available=False。"""
        missing, reason, mods = [], "", {}
        for name in AST_REQUIRED:
            try:
                mods[name] = importlib.import_module(name)
            except Exception as exc:          # ImportError / 版本不兼容
                missing.append(name)
                reason = reason or "%s: %s" % (name, exc)
        if missing:
            return cls(missing=missing, reason=reason)
        ts = mods["tree_sitter"]
        parsers = {}
        for lang, modname in (("rust", "tree_sitter_rust"),
                              ("python", "tree_sitter_python")):
            try:
                parsers[lang] = _make_parser(ts, mods[modname])
            except Exception as exc:
                missing.append(modname)
                reason = reason or "%s: %s" % (modname, exc)
        # 导入成功 ≠ 能解析：ABI 不兼容会在解析时 segfault ⇒ 必须子进程冒烟。
        ok, why = ast_smoke()
        if not ok:
            return cls(missing=missing or ["tree_sitter"], reason=reason or why)
        return cls(missing=missing, reason=reason, parsers=parsers)

    def parse(self, path):
        """解析文件；内容未变直接复用，变了用 old_tree 增量重解析。"""
        lang = AST_EXT_LANG.get(os.path.splitext(path)[1])
        parser = self.parsers.get(lang or "")
        if parser is None:
            return None
        try:
            with open(path, "rb") as fh:
                src = fh.read()
            key = (os.path.getmtime(path), len(src))
        except OSError:
            return None
        ent = self.trees.get(path)
        if ent and ent["key"] == key and ent["src"] == src:
            return ent["tree"], src
        old = ent["tree"] if ent else None
        try:
            tree = parser.parse(src, old) if old is not None else parser.parse(src)
        except Exception:
            return None
        self.trees[path] = {"key": key, "tree": tree, "src": src}
        return tree, src


# ── AST 层的**进程隔离**（2026-10-21）────────────────────────────────
# 事实：tree_sitter 0.26.0 与本机 tree_sitter_rust/tree_sitter_python 存在
# ABI 不兼容，**解析时直接 SIGSEGV**（实测 rc=139，父进程被带走）。
# ⇒ ① 可用性探测必须在**子进程**里做冒烟解析（父进程不能拿自己试）；
#    ② 真正的增强也放在**子进程**里做，父进程只收 JSON ⇒ 崩溃退化为可见降级。

# 冒烟必须**触及节点字节偏移**：只 parse 不够 —— 本机 tree_sitter 0.26.0 与
# tree_sitter_rust 存在 ABI 不兼容，parse 看起来正常，但节点 offset 是垃圾值 ⇒
# 一切 `src[node.start_byte:node.end_byte]` 切片都会 SIGSEGV（实测 rc=-11）。
# ⇒ 冒烟里造一份**较大**的 Rust 源码并做一次真实切片，才算真的可用。
AST_SMOKE_CODE = (
    "import tree_sitter, tree_sitter_rust\n"
    "raw = tree_sitter_rust.language()\n"
    "try:\n"
    "    lang = tree_sitter.Language(raw)\n"
    "except Exception:\n"
    "    lang = raw\n"
    "p = tree_sitter.Parser(lang)\n"
    "src = b''.join(b'fn f%d() { let x = %d; }\\n' % (i, i) for i in range(400))\n"
    "t = p.parse(src)\n"
    "n = t.root_node.children[0]\n"
    "_ = src[n.start_byte:n.end_byte]\n"
)


def ast_smoke() -> tuple[bool, str]:
    """子进程冒烟解析：返回 (可用, 原因)。⛔ 绝不在本进程解析。"""
    try:
        r = subprocess.run(
            [sys.executable, "-c", AST_SMOKE_CODE],
            capture_output=True, timeout=30,
        )
    except Exception as exc:  # noqa: BLE001
        return False, "smoke spawn failed: %s" % (exc,)
    if r.returncode != 0:
        return False, "smoke parse failed rc=%s stderr=%s" % (
            r.returncode, r.stderr.decode("utf-8", "replace")[:200].strip(),
        )
    return True, ""


def ast_enrich_subprocess(hits, root, component) -> tuple[list, str]:
    """在**子进程**里做 AST 增强；返回 (增强后的命中, 错误说明)。

    子进程崩溃/超时 ⇒ 原样返回命中（降级），错误说明非空 ⇒ 调用方必须**可见**地打印。
    """
    if not hits:
        return hits, ""
    payload = json.dumps({"hits": hits, "root": root, "component": component})
    try:
        r = subprocess.run(
            [sys.executable, os.path.abspath(__file__), "--ast-enrich"],
            # ⛔ input 必须是 **bytes**（传 str 会 TypeError: memoryview ... not 'str'）
            input=payload.encode("utf-8"), capture_output=True, timeout=120,
        )
    except Exception as exc:  # noqa: BLE001
        return hits, "AST 子进程失败：%s" % (exc,)
    if r.returncode != 0:
        return hits, "AST 子进程异常退出 rc=%s stderr=%s" % (
            r.returncode, r.stderr.decode("utf-8", "replace")[:200].strip(),
        )
    # 子进程可能**段错误**（tree-sitter ABI 不兼容 ⇒ 节点 offset 非法）⇒ rc=-11
    try:
        out = json.loads(r.stdout.decode("utf-8"))
    except Exception as exc:  # noqa: BLE001
        return hits, "AST 子进程输出不可解析：%s" % (exc,)
    if not isinstance(out, list):
        return hits, "AST 子进程输出形状异常"
    return out, ""

def degrade_notice(ctx):
    """降级提示（stderr 打印；不得静默）。"""
    pkgs = ", ".join(ctx.missing) if ctx.missing else "（未知）"
    tail = "（原因: %s）" % ctx.reason if ctx.reason else ""
    return ("[nt_locate] AST 层不可用，已降级到三层定位（L1/L2/L3）："
            "缺失/不可用的包: %s%s" % (pkgs, tail))


# ── 行号换算：⛔ 不用 tree-sitter 的 Point 结构 ────────────────────────
# 2026-10-21 实测（本机 tree_sitter 0.26.0）：**读 `node.start_point` / `node.end_point`
# 之后进程随即损坏** —— 随后的任何节点访问都 SIGSEGV（faulthandler 栈落在
# bytes_subscript / PyNumber_InPlaceAdd）。同一次遍历里只读 `start_byte`/`end_byte`
# 则完全正常（26201 节点跑通）⇒ 坏的**只有 Point 结构**（字节偏移是好的）。
# ⇒ 行号一律由**字节偏移 + 行首索引**自己算，彻底不碰 Point。

def _line_starts(src):
    """src 每行的起始字节偏移（第 0 行起点为 0）。"""
    starts = [0]
    prev = 0
    while True:
        i = src.find(b"\n", prev)
        if i < 0:
            break
        starts.append(i + 1)
        prev = i + 1
    return starts


def _row_of(starts, offset):
    """字节偏移 → 0-based 行号（bisect；offset 越界也不抛）。"""
    if not starts:
        return 0
    return bisect.bisect_right(starts, offset) - 1


# 越界切片计数（模块级）：tree-sitter 与语言包 ABI 不匹配时，节点的
# start_byte/end_byte 可能是**垃圾值** ⇒ 直接切片会 SIGSEGV（faulthandler 实测
# 崩在 bytes_subscript）⇒ 切前必须校验范围，越界就跳过并计数。
AST_BAD_OFFSETS = 0


def _safe_slice(src, start, end):
    """按 (start, end) 切 src，**先校验范围**；越界返回 b"" 并计数。

    ⛔ 不要用 `src[node.start_byte:node.end_byte]` 直接切：tree-sitter 在 ABI
    不匹配时给出的偏移可能越界，CPython 会在 bytes_subscript 里段错误
    （整个进程带走）。本函数是唯一的切片入口。
    """
    global AST_BAD_OFFSETS
    try:
        n = len(src)
        a = int(start)
        b = int(end)
    except (TypeError, ValueError):
        AST_BAD_OFFSETS += 1
        return b""
    if a < 0 or b < a or b > n:
        AST_BAD_OFFSETS += 1
        return b""
    return src[a:b]


def _node_text(node, src):
    if node is None:
        return ""
    if isinstance(src, str):
        # 偏移是**字节**偏移；给了 str 就无法安全对齐 ⇒ 不猜，返回空
        global AST_BAD_OFFSETS
        AST_BAD_OFFSETS += 1
        return ""
    raw = _safe_slice(src, node.start_byte, node.end_byte)
    return raw.decode("utf-8", errors="ignore").strip()


def _scope_name(node, src):
    """作用域节点的展示名：fn foo / impl Bar / impl Trait for Bar / class Baz。"""
    if node.type == "impl_item":
        ty = _node_text(node.child_by_field_name("type"), src)
        tr = node.child_by_field_name("trait")
        if tr is not None:
            return "%s for %s" % (_node_text(tr, src), ty)
        return ty
    return _node_text(node.child_by_field_name("name"), src)


def _scope_label(node, src, lang):
    """(kind, name)；kind 取 fn/impl/struct/def/class…；非作用域节点 ⇒ (None, "")。"""
    kind = AST_SCOPE_KINDS.get(lang, {}).get(node.type)
    if not kind:
        return None, ""
    return kind, _scope_name(node, src)


def _scope_text(node, src, lang):
    kind, name = _scope_label(node, src, lang)
    return "%s %s" % (kind, name) if kind and name else ""


def _innermost_scope(root_node, row, lang, starts=None):
    """含 row（0-based 行）的**最内层**作用域节点；无 ⇒ None。

    行号由**字节偏移**经 `starts` 索引换算（⛔ 不用 node.start_point，见上方说明）。
    """
    kinds = AST_SCOPE_KINDS.get(lang, {})
    best, best_depth = None, -1
    stack = [(root_node, 0)]
    while stack:
        node, depth = stack.pop()
        if starts is not None:
            r0 = _row_of(starts, node.start_byte)
            r1 = _row_of(starts, node.end_byte)
        else:
            r0 = r1 = row
        if r0 > row or r1 < row:
            continue
        if node.type in kinds and depth > best_depth:
            best, best_depth = node, depth
        for child in node.children:
            stack.append((child, depth + 1))
    return best


def _scope_chain(node, src, lang):
    """从外到内的作用域链（文本列表）—— scope_path 用。"""
    kinds = AST_SCOPE_KINDS.get(lang, {})
    chain, cur = [], node
    while cur is not None:
        if cur.type in kinds:
            txt = _scope_text(cur, src, lang)
            if txt:
                chain.append(txt)
        cur = cur.parent
    chain.reverse()
    return chain


def _defs_named(root_node, lang, src, name):
    """文件里名为 name 的**定义**节点；先精确匹配，再退到忽略大小写。"""
    kinds = AST_DEF_KINDS.get(lang, set())
    exact, loose = [], []
    low = name.lower()
    stack = [root_node]
    while stack:
        node = stack.pop()
        if node.type in kinds:
            nm = _scope_name(node, src)
            if nm:
                if nm == name:
                    exact.append(node)
                elif nm.lower() == low:
                    loose.append(node)
        stack.extend(node.children)
    exact.sort(key=lambda n: n.start_byte)
    loose.sort(key=lambda n: n.start_byte)
    return exact or loose


def _resolve_path(path, root):
    """命中里的路径 → 真实文件路径（索引路径相对仓根，grep 路径相对 root/CWD）。"""
    if not path:
        return None
    cands = [path]
    if root:
        cands.append(os.path.join(root, path))
    for cand in cands:
        if os.path.isfile(cand):
            return cand
    return None


def with_ast_fields(hits):
    """补齐 AST 字段默认值 —— JSON 形状稳定，与 AST 是否可用无关。"""
    for h in hits:
        h.setdefault("scope", "")
        h.setdefault("scope_path", "")
        h.setdefault("def_line", 0)
        h.setdefault("def_kind", "")
    return hits


def enrich_ast(hits, root, component, ctx):
    """给命中追加 AST 字段：scope（最内层作用域）/ scope_path / def_line / def_kind。

    只填字段，不改分数、不改排序、不删既有字段 ⇒ 三层行为不受影响。
    ctx.available=False ⇒ 原样返回（降级路径）。
    """
    if not ctx.available or not hits:
        return hits
    defs_cache = {}
    for h in hits:
        path = _resolve_path(h.get("file", ""), root)
        if not path:
            continue
        lang = AST_EXT_LANG.get(os.path.splitext(path)[1])
        if not lang:
            continue
        parsed = ctx.parse(path)
        if not parsed:
            continue
        tree, src = parsed
        row = (h.get("line") or 0) - 1
        starts = _line_starts(src)
        # ① 最内层作用域（命中行所在）
        scope_node = (_innermost_scope(tree.root_node, row, lang, starts)
                      if row >= 0 else None)
        # ② component 的定义行
        defs = []
        if component:
            if path not in defs_cache:
                defs_cache[path] = _defs_named(tree.root_node, lang, src, component)
            defs = defs_cache[path]
        def_node = None
        for d in defs:
            if (_row_of(starts, d.start_byte) <= row
                    <= _row_of(starts, d.end_byte)):
                def_node = d
                break
        if def_node is None and defs:
            def_node = defs[0]
        if scope_node is None:
            scope_node = def_node
        if scope_node is not None:
            h["scope"] = _scope_text(scope_node, src, lang)
            h["scope_path"] = " > ".join(_scope_chain(scope_node, src, lang))
        if def_node is not None:
            h["def_line"] = _row_of(starts, def_node.start_byte) + 1
            kind, _ = _scope_label(def_node, src, lang)
            h["def_kind"] = kind or ""
    return hits


def ast_selftest():
    """AST 层合成夹具：能判出作用域/定义行；缺包时判「降级路径可用」。"""
    import tempfile

    rs_src = (
        "pub struct AstProbe { pub v: u32 }\n"         # 1 struct 定义
        "\n"                                             # 2
        "impl AstProbe {\n"                             # 3 impl 作用域
        "    pub fn ast_probe_method(&self) -> u32 {\n"  # 4 fn
        "        self.v + 1\n"                           # 5 命中行 ⇒ fn ast_probe_method
        "    }\n"                                        # 6
        "}\n"                                            # 7
        "\n"                                             # 8
        "fn ast_probe_free() {\n"                       # 9
        "    let _x = 1;\n"                              # 10 命中行 ⇒ fn ast_probe_free
        "}\n"                                            # 11
    )
    py_src = (
        "class AstProbePy:\n"        # 1 class 定义
        "    def method(self):\n"    # 2 def
        "        return 1\n"          # 3 命中行 ⇒ def method
    )
    with tempfile.TemporaryDirectory() as td:
        rs = os.path.join(td, "nt_ast_probe.rs")
        py = os.path.join(td, "nt_ast_probe.py")
        with open(rs, "w", encoding="utf-8") as fh:
            fh.write(rs_src)
        with open(py, "w", encoding="utf-8") as fh:
            fh.write(py_src)

        def fixture():
            return [
                {"score": 90, "file": rs, "line": 5, "hit": "self.v + 1"},
                {"score": 90, "file": rs, "line": 3, "hit": "impl AstProbe {"},
                {"score": 90, "file": rs, "line": 10, "hit": "let _x = 1;"},
                {"score": 100, "file": rs, "line": 0, "hit": "<file-match>"},
                {"score": 90, "file": py, "line": 3, "hit": "return 1"},
            ]

        ctx = AstCtx.probe()
        if ctx.available:
            out = enrich_ast(fixture(), td, "AstProbe", ctx)
            assert out[0]["scope"] == "fn ast_probe_method", out[0]
            assert out[1]["scope"] == "impl AstProbe", out[1]
            assert out[2]["scope"] == "fn ast_probe_free", out[2]
            assert out[0]["def_line"] == 1 and out[0]["def_kind"] == "struct", out[0]
            assert out[3]["def_line"] == 1, out[3]        # 文件级命中（line=0）也给定义行
            assert out[3]["scope"] == "struct AstProbe", out[3]
            outpy = enrich_ast(fixture()[4:], td, "AstProbePy", ctx)
            assert outpy[0]["scope"] == "def method", outpy[0]
            assert outpy[0]["def_line"] == 1, outpy[0]
            assert outpy[0]["def_kind"] == "class", outpy[0]
            # 守卫：⛔ 本机 tree_sitter 0.26 的 Point 结构（node.start_point/end_point）
            # 一读就损坏进程（随后任何节点访问 SIGSEGV）⇒ 行号只准用字节偏移算。
            # 这条断言把「谁又用回 Point 了」当场抓住（否则只在真实文件上才崩）。
            import os as _os
            with open(_os.path.abspath(__file__), encoding="utf-8") as _fh:
                _code = _fh.read()
            # 针脚**运行时拼接**：守卫自身源码里不能出现字面量，否则自指误报
            for _bad in ("." + "start" + "_point", "." + "end" + "_point"):
                _bad_lines = [
                    ln for ln in _code.splitlines()
                    if _bad in ln
                    and not ln.strip().startswith("#")
                    and "点结构" not in ln
                    and "见上方说明" not in ln
                ]
                assert not _bad_lines, (
                    "代码里不得再出现 %s（Point 结构在本机会损坏进程）：%s"
                    % (_bad, _bad_lines[:2])
                )
            print("[selftest] AST 层夹具 OK：scope=fn ast_probe_method / impl AstProbe / "
                  "def method；def_line=1 def_kind=struct", flush=True)
        else:
            print("[selftest] AST 层不可用（缺失 %s）⇒ 本次只验降级路径"
                  % ", ".join(ctx.missing), flush=True)

        # ── 降级路径夹具（两种环境都跑）──────────────────────────────
        fake = AstCtx(missing=["tree_sitter"], reason="forced by selftest")
        notice = degrade_notice(fake)
        assert "AST 层不可用，已降级" in notice, notice
        assert "tree_sitter" in notice, notice
        probe_hits = fixture()
        degraded = enrich_ast(probe_hits, td, "AstProbe", fake)
        assert degraded == probe_hits, degraded
        assert all("scope" not in h for h in degraded), degraded
        print("[selftest] 降级路径夹具 OK：提示可见 + 命中原样返回（无 scope/def_line）",
              flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selector", default="")
    ap.add_argument("--component", default="")
    ap.add_argument("--source-file", default="")
    ap.add_argument("--root", default=".")
    ap.add_argument("--limit", type=int, default=15)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--index", default="",
                    help="codemap.json 路径（默认自动找 .project-map/codemap.json）；"
                         "--index=off 强制走 grep")
    ap.add_argument("--audit", action="store_true",
                    help="完整性审计：文件系统 vs 索引覆盖率")
    ap.add_argument("--ast", choices=("auto", "on", "off"), default="auto",
                    help="AST 层：auto=有则用、缺则降级并可见；on=缺包即报错退出"
                         "（禁静默降级）；off=完全不用（只走三层）")
    ap.add_argument("--ast-enrich", action="store_true",
                    help=argparse.SUPPRESS)  # 内部：子进程模式（stdin JSON → stdout JSON）
    args = ap.parse_args()

    if args.ast_enrich:
        # 子进程模式：stdin {hits, root, component} → stdout 增强后的 hits
        try:
            data = json.loads(sys.stdin.read())
        except Exception as exc:  # noqa: BLE001
            print("bad input: %s" % (exc,), file=sys.stderr)
            raise SystemExit(2)
        ctx = AstCtx.probe()
        if not ctx.available:
            print(degrade_notice(ctx), file=sys.stderr)
            raise SystemExit(3)
        out = enrich_ast(data.get("hits") or [], data.get("root") or ".",
                         data.get("component") or "", ctx)
        print(json.dumps(out, ensure_ascii=False))
        raise SystemExit(0)

    if args.audit:
        doc, found = load_index(args.root)
        if not doc:
            print("no index found; run: python3 scripts/ops/nt_mapgen.py", flush=True)
            raise SystemExit(1)
        missing, extra, (hit, total) = audit_index(doc, os.path.abspath(args.root))
        print(f"[audit] index={found} rs_coverage={hit}/{total} "
              f"missing={len(missing)} extra={len(extra)}", flush=True)
        for p in missing[:20]:
            print(f"  MISSING {p}", flush=True)
        for p in extra[:20]:
            print(f"  EXTRA {p}", flush=True)
        raise SystemExit(0 if not missing else 1)

    if args.selftest:
        # 锚点（2026-10-15 更新v2）：旧锚 CrystalIterState/handlers_crystal.rs 已随重构
        # 消失（tree 内零命中）；RsiCycle + 短名 nt_rsi 曾因与 nt_rsi_trend.py 并列 100
        # 分而翻转（readdir 顺序相关），改用全名 nt_rsi_cycle（100 vs 次名 51）。
        # 若未来又红 ⇒ 先查锚点是否还在树上（断言错），再查排序（实现错）。
        root = os.getcwd()
        r = locate(component="RsiCycle",
                   source_file="nt_rsi_cycle", root=root)
        assert r, "selftest: no hits"
        top = r[0]
        assert top["file"].endswith("nt_rsi_cycle.rs"), top
        assert top["score"] >= 90, top
        print(f"[selftest] OK top={top['file']}:{top['line']} score={top['score']}", flush=True)
        # AST 层夹具也要跑（否则「自检通过」只覆盖三层 ⇒ AST 回归无人守）
        ast_selftest()
        return

    if not (args.selector or args.component or args.source_file):
        print("need --selector/--component/--source-file", flush=True)
        raise SystemExit(2)
    # 索引优先（毫秒级），无索引/命中不足回落 grep
    use_index = args.index != "off"
    doc = None
    if use_index:
        if args.index:
            try:
                with open(args.index, encoding="utf-8") as fh:
                    doc = json.load(fh)
            except (OSError, ValueError):
                doc = None
        else:
            doc, _ = load_index(args.root)
    out = locate_index(doc, args.selector, args.component,
                       args.source_file, args.limit) if doc else []
    if len(out) < 3:
        out = out + [h for h in locate(args.selector, args.component,
                                       args.source_file, args.root, args.limit)
                     if h["file"] not in {x["file"] for x in out}][:args.limit]
        out = out[:args.limit]
    # AST 层接线（2026-10-21）：命中补 scope/def_line/def_kind；
    # 缺包时**可见降级**（stderr），--ast on 则直接失败退出（禁静默降级）。
    if args.ast == "off":
        out = with_ast_fields(out)
    else:
        ctx = AstCtx.probe()
        if ctx.available:
            out, err = ast_enrich_subprocess(out, args.root, args.component)
            if err:
                print("[nt_locate] " + err + " ⇒ 降级到三层定位", file=sys.stderr, flush=True)
                if args.ast == "on":
                    # --ast on 的契约：AST 层**不可用/不可交付** ⇒ 失败退出（禁静默降级）
                    raise SystemExit(3)
                out = with_ast_fields(out)
        else:
            notice = degrade_notice(ctx)
            print(notice, file=sys.stderr, flush=True)
            if args.ast == "on":
                raise SystemExit(3)
            out = with_ast_fields(out)
    if args.json:
        print(json.dumps(out, ensure_ascii=False, indent=1))
    else:
        for h in out:
            ln = f":{h['line']}" if h["line"] else ""
            scope = f" scope={h.get('scope')}" if h.get("scope") else ""
            dline = f" def_line={h['def_line']}" if h.get("def_line") else ""
            print(f"[{h['score']}] {h['file']}{ln}{scope}{dline} :: {h['hit']}", flush=True)
        if not out:
            print("(no hits)", flush=True)


if __name__ == "__main__":
    main()
