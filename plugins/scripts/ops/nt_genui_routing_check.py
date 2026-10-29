#!/usr/bin/env python3
"""nt_genui_routing_check.py —— GenUI 选面路由 + 表格硬约束门（2026-10-21 立）。

背景
----
TODO.yml 两条：
  · `neobot-genui-render-routing` —— 缺「按答案类型选渲染器」的路由层；
    验收要求：映射表是数据（一处定义）、非法类型 ⇒ **可重试错误**，不静默兜底。
  · `neobot-genui-table-limits` —— 表格无硬约束；
    验收要求：≤12 列 / ≤200 行 / 拒列宽不一致 / 必须 provenance，各一条断言。
对标记录：`docs/architecture/absorption/ABSORPTION-OPENINTELLIGENTUI-2026-10-21.md` §3
（CopilotKit/OpenIntelligentUI 的 A2UI 口径）。

判据（消费**带标记的源码锚点**，不是「文件里有个函数名」）
--------------------------------------------------------
  G1   路由表可解析（`@genui-routes-begin/end` 区间）且 6 类渲染器 id 齐全
  G2   14 条期望映射值全部正确（text→chat / table→table / 图表 6 类→chart /
       图示 3 类→diagram / calculator→calculator / map+itinerary→map）；
       多余类型只允许指向已知渲染器
  G3   未知类型走 throw（`genuiRoute` 函数体内有 `throw new Error("genui_route_unknown:`），
       且函数体内**不含任何渲染器 id 字面量** ⇒ 结构上不可能静默兜底
  G4   表格上限常量 = 12 列 / 200 行（`@genui-limits-begin/end` 区间）
  G5a  列数上限分支存在（比较 + 拒绝文案引用常量 ⇒ 文案数字不与判据漂移）
  G5b  行数上限分支存在（同上）
  G5c  列宽一致分支存在（逐行单元格数 vs 表头列数）
  G5d  provenance 必填分支存在（拒绝文案含 provenance）
  G6   接线：`renderGenuiBlocks` 真的走路由（genuiRouteBlock → genuiRoute），
       且表格渲染分支真的调用 `genuiValidateTable`
       （「有函数」≠「在渲染路径上」——本仓铁律：导出 ≠ 调用）

结构级判据只能证明「分支在不在」，不能证明「行为对不对」⇒ 另配**运行时断言**
（`nt_genui_js_test.mjs`，node 真跑真判）：路由命中、未知类型抛错、四条表格拒绝分支、
合法表放行、算式求值与注入串拒绝。

无 node ⇒ 运行时断言**未验成**：本门明确报「SKIP」并用非零码退出，
禁止把「没验成」当「验过了」（本仓教训：绿 ≠ 有效）。

自证可失败
----------
`--selftest` 把真文件复制到临时目录做**变异**（改掉一条映射 / 把上限改 99 /
删掉 provenance 分支）⇒ 每条变异都必须判红；原件必须判绿。
「报 PASS 却结构上不可能失败」是不可接受的（本仓教训：RUST-STANDARDS.md §17.11）。
变异探针有**两套**：结构级（本文件读源码）与运行时（node 真跑）⇒ 两套都要红。

用法
----
    python3 plugins/scripts/ops/nt_genui_routing_check.py --check desktop-ui/parts/11-script-genui.html
    python3 plugins/scripts/ops/nt_genui_routing_check.py --node-smoke desktop-ui/parts/11-script-genui.html
    python3 plugins/scripts/ops/nt_genui_routing_check.py --selftest
    python3 plugins/scripts/ops/nt_genui_routing_check.py          # 查真文件

退出码：全部判据通过 = 0；有红 = 1；未验成（无 node / 被测模块装不进）= 2。
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
TARGET_REL = "desktop-ui/parts/11-script-genui.html"
TARGET = os.path.join(REPO, TARGET_REL)
# 运行时断言脚本（node 真跑真判）。
SMOKE_REL = "plugins/scripts/ops/nt_genui_js_test.mjs"
SMOKE = os.path.join(REPO, SMOKE_REL)

# 源码锚点（标记不是装饰符号，是解析入口）。
ROUTES_BEGIN = "// @genui-routes-begin"
ROUTES_END = "// @genui-routes-end"
LIMITS_BEGIN = "// @genui-limits-begin"
LIMITS_END = "// @genui-limits-end"

# 期望映射（答案类型 → 渲染器 id）：A2UI 口径的固定映射表。
EXPECTED_ROUTES = {
    "text": "chat",
    "table": "table",
    "bar": "chart",
    "line": "chart",
    "scatter": "chart",
    "distribution": "chart",
    "part-to-whole": "chart",
    "trend": "chart",
    "flowchart": "diagram",
    "diagram": "diagram",
    "sequence": "diagram",
    "calculator": "calculator",
    "map": "map",
    "itinerary": "map",
}
EXPECTED_RENDERERS = ("chat", "table", "chart", "diagram", "calculator", "map")

# 上限常量名 → 期望值。
EXPECTED_LIMITS = {"GENUI_TABLE_MAX_COLS": 12, "GENUI_TABLE_MAX_ROWS": 200}


# ── 源码读取与扫描 ────────────────────────────────────────────────────
def read(path: str) -> str:
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        return fh.read()


def write(path: str, text: str) -> None:
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def marker_region(src: str, begin: str, end: str) -> str | None:
    """取两个标记注释之间的正文（含首尾行）。缺任一标记 ⇒ None。"""
    i = src.find(begin)
    if i < 0:
        return None
    j = src.find(end, i)
    if j < 0:
        return None
    return src[i + len(begin) : j]


def strip_js_comments(src: str) -> str:
    """把注释抹成等长空格（保留偏移）。字符串里的 `//` 不当注释。

    为什么：注释/散文命中是本仓最大的误报源（R-SCAN 纪律）——
    注释里写「chat」不算「兜底 chat」。
    """
    out = []
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            j = src.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("".join(c if c == "\n" else " " for c in src[i:j]))
            i = j
            continue
        if ch in "\"'`":
            q = ch
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == q:
                    j += 1
                    break
                j += 1
            out.append(src[i:j])
            i = j
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def scan_block(src: str, start: int) -> str:
    """从 src[start]（必须是 '{'）起做花括号配平扫描，返回含大括号的整块文本。"""
    depth = 0
    i = start
    n = len(src)
    while i < n:
        ch = src[i]
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            i = n if j < 0 else j
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            j = src.find("*/", i + 2)
            i = n if j < 0 else j + 2
            continue
        if ch in "\"'`":
            q = ch
            i += 1
            while i < n:
                if src[i] == "\\":
                    i += 2
                    continue
                if src[i] == q:
                    i += 1
                    break
                i += 1
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return src[start : i + 1]
        i += 1
    return src[start:]


def extract_js_function(src: str, name: str) -> str:
    """取 `function <name>(...) { … }` 的函数体（含大括号）。找不到 ⇒ ""。"""
    m = re.search(r"function\s+" + re.escape(name) + r"\s*\(", src)
    if not m:
        return ""
    open_paren = src.index("(", m.end() - 1)
    depth = 0
    j = open_paren
    while j < len(src):
        if src[j] == "(":
            depth += 1
        elif src[j] == ")":
            depth -= 1
            if depth == 0:
                break
        j += 1
    else:
        return ""
    brace = src.find("{", j)
    if brace < 0:
        return ""
    return scan_block(src, brace)


# ── 标记区解析 ────────────────────────────────────────────────────────
ROUTE_ENTRY = re.compile(
    r"^\s*(?:\"([^\"]+)\"|'([^']+)'|([A-Za-z_$][\w$]*))\s*:\s*\"([^\"]*)\"\s*,?\s*(?://.*)?$"
)
LIMIT_ENTRY = re.compile(r"^\s*(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(\d+)\s*;")


def parse_routes(region: str) -> dict[str, str]:
    """从标记区解析 `键: "值"` 映射（键可带引号，如 "part-to-whole"）。"""
    out: dict[str, str] = {}
    for line in region.splitlines():
        m = ROUTE_ENTRY.match(line)
        if not m:
            continue
        key = m.group(1) or m.group(2) or m.group(3)
        out[key] = m.group(4)
    return out


def parse_limits(region: str) -> dict[str, int]:
    """从标记区解析数值常量。"""
    out: dict[str, int] = {}
    for line in region.splitlines():
        m = LIMIT_ENTRY.match(line)
        if m:
            out[m.group(1)] = int(m.group(2))
    return out


# ── 判据 ──────────────────────────────────────────────────────────────
def check_file(path: str) -> list[tuple[str, bool, str]]:
    """返回 [(判据号, 通过?, 说明)]。真文件与 selftest 变异共用同一判据。"""
    results: list[tuple[str, bool, str]] = []
    if not os.path.exists(path):
        return [("G0", False, f"文件不存在：{path}")]
    src = read(path)

    # ── G1 路由表可解析 + 6 类渲染器齐全 ────────────────────────────
    region = marker_region(src, ROUTES_BEGIN, ROUTES_END)
    if region is None:
        results.append(
            ("G1", False, f"缺标记区间 {ROUTES_BEGIN} … {ROUTES_END} ⇒ 路由表不可解析")
        )
        routes: dict[str, str] = {}
    else:
        routes = parse_routes(region)
        used = sorted(set(routes.values()))
        missing = [r for r in EXPECTED_RENDERERS if r not in used]
        unknown = [v for v in used if v not in EXPECTED_RENDERERS]
        ok = bool(routes) and not missing and not unknown
        why = f"路由表 {len(routes)} 条，渲染器 {used}"
        if missing:
            why += f"；缺渲染器 {missing}"
        if unknown:
            why += f"；未知渲染器 {unknown}"
        results.append(("G1", ok, why))

    # ── G2 期望映射值全部正确 ───────────────────────────────────────
    wrong = {k: (routes.get(k), v) for k, v in EXPECTED_ROUTES.items() if routes.get(k) != v}
    missing_types = [k for k in EXPECTED_ROUTES if k not in routes]
    extra = sorted(k for k in routes if k not in EXPECTED_ROUTES)
    bad_extra = [k for k in extra if routes[k] not in EXPECTED_RENDERERS]
    actual = "、".join(f"{k}→{routes.get(k, '(缺)')}" for k in EXPECTED_ROUTES)
    why = f"期望 {len(EXPECTED_ROUTES)} 条映射：{actual}"
    if wrong:
        why += f"；错配 {wrong}"
    if missing_types:
        why += f"；缺类型 {missing_types}"
    if extra:
        why += f"；额外类型 {extra}" + (f"（其中指向未知渲染器 {bad_extra}）" if bad_extra else "")
    results.append(("G2", not wrong and not missing_types and not bad_extra, why))

    # ── G3 未知类型走 throw（且结构上不可能静默兜底） ────────────────
    route_code = strip_js_comments(extract_js_function(src, "genuiRoute"))
    has_throw = bool(re.search(r"throw\s+new\s+Error\(\s*[\"']genui_route_unknown:", route_code))
    literals = [r for r in EXPECTED_RENDERERS if re.search(r"[\"'`]" + re.escape(r) + r"[\"'`]", route_code)]
    why = f"genuiRoute 抛错={has_throw}；函数体内渲染器 id 字面量={literals or '无'}"
    if not literals:
        why += "（无 ⇒ 结构上不可能静默兜底）"
    results.append(("G3", has_throw and not literals, why))

    # ── G4 上限常量 12 / 200 ────────────────────────────────────────
    lregion = marker_region(src, LIMITS_BEGIN, LIMITS_END)
    if lregion is None:
        results.append(("G4", False, f"缺标记区间 {LIMITS_BEGIN} … {LIMITS_END} ⇒ 上限不可解析"))
        limits: dict[str, int] = {}
    else:
        limits = parse_limits(lregion)
    lim_why = "；".join(
        f"{name}={limits.get(name)}（须 {want}）" for name, want in EXPECTED_LIMITS.items()
    )
    results.append(
        ("G4", all(limits.get(k) == v for k, v in EXPECTED_LIMITS.items()), lim_why)
    )

    # ── G5a–G5d 四个拒绝分支 ────────────────────────────────────────
    vcode = strip_js_comments(extract_js_function(src, "genuiValidateTable"))
    cmp_cols = bool(re.search(r"columns\s*\.\s*length\s*>\s*GENUI_TABLE_MAX_COLS", vcode))
    rej_cols = bool(re.search(r"return\s*\{\s*ok\s*:\s*false[^{}]*GENUI_TABLE_MAX_COLS", vcode))
    results.append(
        (
            "G5a",
            cmp_cols and rej_cols,
            f"列数上限分支：比较列数>上限={cmp_cols} 拒绝文案引用上限常量={rej_cols}",
        )
    )
    cmp_rows = bool(re.search(r"rows\s*\.\s*length\s*>\s*GENUI_TABLE_MAX_ROWS", vcode))
    rej_rows = bool(re.search(r"return\s*\{\s*ok\s*:\s*false[^{}]*GENUI_TABLE_MAX_ROWS", vcode))
    results.append(
        (
            "G5b",
            cmp_rows and rej_rows,
            f"行数上限分支：比较行数>上限={cmp_rows} 拒绝文案引用上限常量={rej_rows}",
        )
    )
    width = bool(re.search(r"!==\s*columns\s*\.\s*length", vcode))
    results.append(
        ("G5c", width, f"列宽一致分支：逐行单元格数 vs 表头列数={width}（不一致即拒，不画歪）")
    )
    prov_check = bool(re.search(r"!\s*\w+\s*\.\s*provenance", vcode))
    prov_rej = bool(re.search(r"return\s*\{\s*ok\s*:\s*false[^{}]*provenance", vcode))
    results.append(
        ("G5d", prov_check and prov_rej, f"provenance 分支：必填校验={prov_check} 拒绝文案含 provenance={prov_rej}")
    )

    # ── G6 接线（导出 ≠ 调用） ──────────────────────────────────────
    render_code = strip_js_comments(extract_js_function(src, "renderGenuiBlocks"))
    block_code = strip_js_comments(extract_js_function(src, "genuiRouteBlock"))
    table_code = strip_js_comments(extract_js_function(src, "genuiRenderTable"))
    wired = "genuiRouteBlock(" in render_code and "genuiRoute(" in block_code
    tbl_wired = "genuiValidateTable(" in table_code
    results.append(
        (
            "G6",
            wired and tbl_wired,
            f"接线：renderGenuiBlocks→genuiRouteBlock→genuiRoute={wired}；"
            f"表格渲染分支调用 genuiValidateTable={tbl_wired}",
        )
    )
    return results


# ── 运行时断言（node 真跑真判）────────────────────────────────────
def find_node() -> str | None:
    """找 node 可执行文件；找不到 ⇒ None（调用方必须显式报「未验成」）。"""
    return shutil.which("node")


def node_version(node: str) -> str:
    try:
        out = subprocess.run(
            [node, "--version"], capture_output=True, text=True, timeout=30
        )
        return (out.stdout or out.stderr or "").strip()
    except Exception as exc:  # noqa: BLE001 —— 版本查不到不该崩门
        return f"(版本查询失败：{exc})"


def run_node_smoke(path: str, node: str | None = None) -> tuple[int, str]:
    """跑运行时断言脚本。返回 (退出码, 合并后的输出)。

    退出码：0 = 全过；1 = 有断言不过；2 = 脚本装不进模块（未验成）。
    """
    if node is None:
        node = find_node()
    if node is None:
        return 2, "SKIP: 无 node，运行时断言未执行（未验成，勿当通过）"
    if not os.path.exists(SMOKE):
        return 2, f"FAIL: 运行时断言脚本不存在：{SMOKE}"
    try:
        proc = subprocess.run(
            [node, SMOKE, path], capture_output=True, text=True, timeout=180
        )
    except subprocess.TimeoutExpired:
        return 2, f"FAIL: 运行时断言超时（180s）：{SMOKE}"
    except Exception as exc:  # noqa: BLE001 —— 起不来必须显式报红
        return 2, f"FAIL: 运行时断言起不来：{exc}"
    out = (proc.stdout or "") + (proc.stderr or "")
    if proc.returncode != 0 and "FAIL LOAD" in out:
        # 被测模块没装进来（源码读不到 / 求值失败）⇒ **未验成**，不是行为判红。
        return 2, out
    return proc.returncode, out


def node_smoke(path: str) -> int:
    """`--node-smoke` 模式：跑运行时断言并如实报结果。"""
    node = find_node()
    if node is None:
        print("SKIP: 无 node，运行时断言未执行（未验成，勿当通过）")
        print("[genui-node-smoke] 未验成：0 条断言被执行（本模式没有验证任何行为）")
        return 2
    rc, out = run_node_smoke(path, node)
    print(out.rstrip("\n"))
    if rc == 0:
        print(f"[genui-node-smoke] 运行时断言通过（node {node_version(node)}；被测 {path}）")
        return 0
    if rc == 2:
        print(f"[genui-node-smoke] 运行时断言**未验成**（node {node_version(node)}；被测 {path}）")
        return 2
    print(f"[genui-node-smoke] 运行时断言**有红**（node {node_version(node)}；被测 {path}）")
    return 1


# ── 变异（自证可失败） ────────────────────────────────────────────────
def mut_route(src: str) -> tuple[str, str]:
    """改掉一条映射：text→chat 改成 text→text。"""
    new = src.replace('text: "chat",', 'text: "text",', 1)
    return new, '路由表 text→"text"（期望 chat）'


def mut_cols(src: str) -> tuple[str, str]:
    """把列上限改成 99。"""
    new = src.replace("GENUI_TABLE_MAX_COLS = 12;", "GENUI_TABLE_MAX_COLS = 99;", 1)
    return new, "GENUI_TABLE_MAX_COLS=99（期望 12）"


def mut_rows(src: str) -> tuple[str, str]:
    """把行上限改成 9999。"""
    new = src.replace("GENUI_TABLE_MAX_ROWS = 200;", "GENUI_TABLE_MAX_ROWS = 9999;", 1)
    return new, "GENUI_TABLE_MAX_ROWS=9999（期望 200）"


def mut_provenance(src: str) -> tuple[str, str]:
    """删掉 provenance 拒绝分支。"""
    new = re.sub(
        r"^[ \t]*if\s*\(\s*!\s*\w+\s*\.\s*provenance\s*\)[^\n]*\n",
        "",
        src,
        count=1,
        flags=re.M,
    )
    return new, "provenance 拒绝分支被删除"


def mut_drop_throw(src: str) -> tuple[str, str]:
    """把「抛错」换成「返回默认渲染器」（= 静默兜底，最该被门抓住的形态）。"""
    new = re.sub(
        r"^[ \t]*if\s*\(\s*!renderer\s*\)\s*throw\s+new\s+Error\([^\n]*\n",
        '  if (!renderer) return "chat";\n',
        src,
        count=1,
        flags=re.M,
    )
    return new, '未知类型改为 return "chat"（静默兜底）'


def mut_fallback_literal(src: str) -> tuple[str, str]:
    """路由查不到时兜一个渲染器 id（结构上排除「静默默认渲染器」）。"""
    new = src.replace(
        "const renderer = Object.prototype.hasOwnProperty.call(GENUI_ROUTES, key) ? GENUI_ROUTES[key] : null;",
        'const renderer = GENUI_ROUTES[key] || "chart";',
        1,
    )
    return new, '路由兜底字面量 "chart"'


def mut_unwire(src: str) -> tuple[str, str]:
    """切断接线：渲染路径不再走路由（函数还在，但没人调 ⇒ 死代码）。"""
    new = src.replace(
        "    const route = genuiRouteBlock(b);\n",
        "    const route = { ok: true, renderer: null };\n",
        1,
    )
    return new, "renderGenuiBlocks 不再调用 genuiRouteBlock"


def mut_width_branch(src: str) -> tuple[str, str]:
    """删掉列宽一致分支（ragged 行会被画歪）。"""
    lines = src.splitlines(keepends=True)
    out: list[str] = []
    i = 0
    hit = False
    while i < len(lines):
        if not hit and re.search(r"if\s*\(\s*n\s*!==\s*columns\.length\s*\)", lines[i]):
            hit = True
            depth = 0
            while i < len(lines):
                depth += lines[i].count("{") - lines[i].count("}")
                i += 1
                if depth <= 0:
                    break
            continue
        out.append(lines[i])
        i += 1
    return "".join(out), "列宽一致分支被删除"


MUTATIONS = [
    ("改掉一条映射", "G2", mut_route),
    ("把上限改 99", "G4", mut_cols),
    ("删掉 provenance 分支", "G5d", mut_provenance),
    ("未知类型改为默认渲染器", "G3", mut_drop_throw),
    ("路由兜底渲染器字面量", "G3", mut_fallback_literal),
    ("切断路由接线", "G6", mut_unwire),
    ("删掉列宽一致分支", "G5c", mut_width_branch),
]

# 运行时自证用的变异：判红的是**运行时断言**（node 真跑），不是结构判据。
# 期望打红的断言 id ⇒ 该 id 必须出现在 node 输出的 FAIL 行里（不是「随便红一条」）。
# id 用**断言编号**（如 T01）而不是整句描述：描述会改，编号是契约。
RUNTIME_MUTATIONS = [
    ("把上限 12 改成 99", "T01", mut_cols),
    ("把行上限 200 改成 9999", "T02", mut_rows),
    ("未知类型改为默认渲染器", "R04", mut_drop_throw),
    ("删掉 provenance 分支", "T04", mut_provenance),
]


def selftest_runtime(src: str, tmp: str) -> tuple[list[str], bool]:
    """运行时自证：原件全绿；每条变异都必须在**指定断言**上打红。

    返回 (失败说明列表, 是否因无 node 而跳过)。空列表 = 全过。
    """
    failures: list[str] = []
    node = find_node()
    if node is None:
        print("SKIP: 无 node，运行时自证未执行（未验成，勿当通过）")
        return [], True

    # 夹具 0：原件 ⇒ 运行时断言必须全绿
    orig = os.path.join(tmp, "node-orig-11-script-genui.html")
    write(orig, src)
    rc, out = run_node_smoke(orig, node)
    if rc != 0:
        failures.append(f"运行时夹具0（原件）应全绿，实际 rc={rc}：\n{out}")
        print(f"FAIL selftest-node-0 原件运行时断言未全绿（rc={rc}）")
    else:
        lines = [ln for ln in out.splitlines() if ln.startswith("PASS ")]
        # markdown 面（M 组）必须真的被断言：没有 M00/M01 的 PASS 行 ⇒ 判据缺失，
        # 而「断言数为 0」极易被读成「验过了」（本项目已犯过同类错，见 R-GRAN）。
        for need in ("PASS M00 ", "PASS M01 ", "PASS M05 "):
            if not any(ln.startswith(need) for ln in lines):
                failures.append(
                    f"原件运行时断言里缺少「{need.strip()}」⇒ markdown 渲染面未被断言（不是通过，是没测）"
                )
        print(f"PASS selftest-node-0 原件运行时断言全绿（{len(lines)} 条 PASS；node {node_version(node)}）")
        for ln in lines:
            print(f"     {ln}")

    # 夹具 1..n：每条变异 ⇒ 必须在指定断言上打红
    for i, (name, expect_red, mutate) in enumerate(RUNTIME_MUTATIONS, start=1):
        mutated, note = mutate(src)
        if mutated == src:
            failures.append(f"运行时变异{i}（{name}）：未命中 ⇒ 变异不成立（源码形态变了）")
            continue
        path = os.path.join(tmp, f"node-mut{i:02d}-11-script-genui.html")
        write(path, mutated)
        rc, out = run_node_smoke(path, node)
        fail_lines = [ln for ln in out.splitlines() if ln.startswith("FAIL ")]
        if rc == 0:
            failures.append(f"运行时变异{i}（{name}）：应判红，实际全绿（{note}）")
            continue
        if rc == 2:
            failures.append(
                f"运行时变异{i}（{name}）：被测模块没装进来（未验成），不是行为判红（{note}）：\n{out}"
            )
            continue
        if not any(ln.startswith(f"FAIL {expect_red} ") or ln.startswith(f"FAIL {expect_red}:")
                   for ln in fail_lines):
            failures.append(
                f"运行时变异{i}（{name}）：应打红于「{expect_red}」，实际打红于 {fail_lines}（{note}）"
            )
            continue
        print(
            f"PASS selftest-node-{i} 变异[{name}] ⇒ 打红于「{expect_red}」（实际值 {note}）"
        )
        for ln in fail_lines:
            print(f"     {ln}")
    return failures, False


def selftest_util_md(node: str | None) -> list[str]:
    """M 组自证：拆掉 07 的 markdown 转义守卫 ⇒ 必须打红在**预期**断言上。

    与 RUNTIME_MUTATIONS 的区别：那批变异打的是 11（genui）的源码，这批打的是
    07 里 `escHtml/mdInline/renderMarkdown`（对话气泡 = 模型原文通道）。
    变异在 node 侧内存里做（不写盘 ⇒ 不留探针在工作树）。
    """
    failures: list[str] = []
    if node is None:
        print("SKIP: 无 node，M 组变异自证未执行（未验成，勿当通过）")
        return failures
    try:
        proc = subprocess.run(
            [node, SMOKE, "--util-mutations"], capture_output=True, text=True, timeout=180
        )
    except subprocess.TimeoutExpired:
        return [f"M 组变异自证超时（180s）：{SMOKE}"]
    except Exception as exc:  # noqa: BLE001 —— 起不来必须显式报红
        return [f"M 组变异自证起不来：{exc}"]
    out = (proc.stdout or "") + (proc.stderr or "")
    for ln in out.splitlines():
        if ln.startswith(("PASS MUT", "FAIL MUT", "[genui-js-test] M 组变异")):
            print(f"     {ln}")
    if proc.returncode != 0:
        failures.append(f"M 组变异自证未通过（rc={proc.returncode}）：\n{out}")
        print("FAIL selftest-util-md M 组变异自证未通过")
        return failures
    if "变异自证：" not in out:
        # 防「什么都没跑也算绿」：必须留下自证摘要行。
        failures.append(f"M 组变异自证没留摘要（rc=0 但输出不像真跑过）：\n{out}")
        print("FAIL selftest-util-md M 组变异自证缺摘要")
        return failures
    print("PASS selftest-util-md M 组变异自证（拆掉 07 转义守卫 ⇒ 打红在预期 M 断言）")
    return failures


def selftest() -> int:
    """自证：原件判绿；每条变异都必须判红（且红在预期判据上）。"""
    failures: list[str] = []
    if not os.path.exists(TARGET):
        print(f"selftest FAIL: 真文件不存在：{TARGET}")
        return 1
    src = read(TARGET)

    with tempfile.TemporaryDirectory() as tmp:
        # 夹具 0：原件（复制到临时目录）⇒ 必须全绿
        orig = os.path.join(tmp, "orig-11-script-genui.html")
        write(orig, src)
        res = check_file(orig)
        red = [r[0] for r in res if not r[1]]
        if red:
            failures.append(f"夹具0（原件）应全绿，实际红于：{red}")
        else:
            print(f"PASS selftest-0 原件判绿（{len(res)}/{len(res)} 判据通过）")

        # 夹具 1..n：每条变异 ⇒ 必须判红
        for i, (name, expect_red, mutate) in enumerate(MUTATIONS, start=1):
            mutated, note = mutate(src)
            if mutated == src:
                failures.append(f"变异{i}（{name}）：未命中 ⇒ 变异不成立（源码形态变了）")
                continue
            path = os.path.join(tmp, f"mut{i:02d}-11-script-genui.html")
            write(path, mutated)
            res = check_file(path)
            red = [r[0] for r in res if not r[1]]
            if not red:
                failures.append(f"变异{i}（{name}）：应判红，实际全绿（{note}）")
                continue
            if expect_red not in red:
                failures.append(f"变异{i}（{name}）：应红于 {expect_red}，实际红于 {red}（{note}）")
                continue
            print(f"PASS selftest-{i} 变异[{name}] ⇒ 判红于 {expect_red}（实际值 {note}；红于 {red}）")

        # 运行时自证（node 真跑）
        rt_failures, rt_skipped = selftest_runtime(src, tmp)
        failures.extend(rt_failures)

    # M 组（对话气泡 markdown 面）变异自证：不依赖 11 的源码，独立一腿
    failures.extend(selftest_util_md(find_node()))

    if failures:
        for f in failures:
            print(f"selftest FAIL: {f}")
        return 1
    if rt_skipped:
        print("selftest: 结构级自证通过；运行时自证**未执行**（无 node，未验成）")
        return 2
    total = 3 + len(MUTATIONS) + len(RUNTIME_MUTATIONS)
    print(
        f"selftest: {total}/{total} 通过"
        f"（结构：原件绿 + {len(MUTATIONS)} 条变异红；运行时：原件绿 + {len(RUNTIME_MUTATIONS)} 条变异红；"
        f"M 组：原件绿 + 3 条守卫变异红）"
    )
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="GenUI 选面路由 + 表格硬约束门")
    ap.add_argument("--check", metavar="PATH", help="检查指定文件（默认真文件）")
    ap.add_argument(
        "--node-smoke",
        action="store_true",
        help="运行时断言（node 真跑真判）；可跟一个路径",
    )
    ap.add_argument("--selftest", action="store_true", help="自证本门能判红（变异真文件）")
    ap.add_argument("path_pos", nargs="?", help="被测文件路径（与 --check 同义）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    path = args.check or args.path_pos or TARGET

    if args.node_smoke:
        return node_smoke(path)

    results = check_file(path)
    failed = 0
    for gid, ok, why in results:
        if not ok:
            failed += 1
        print(f"{'PASS' if ok else 'FAIL'} {gid}: {why}")
    print(f"[genui-routing] {len(results) - failed}/{len(results)} 判据通过（{path}）")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
