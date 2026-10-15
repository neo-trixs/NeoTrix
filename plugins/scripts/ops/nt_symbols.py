#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "cairosvg",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""nt_symbols —— neotrix 符号合集的**单一事实源**校验器 + 渲染器。

# 这道门防什么（2026-10-12 立）

符号合集 = 144 个几何重绘。手工矢量资产最容易出的四类坏，且**没有任何门会红**：

1. **重号**：两个格画成同一个 id ⇒ 引用静默指错符号（"导出 ≠ 调用"的老问题）；
2. **漏格**：源图某格没录 ⇒ 合集"看起来完整"实则缺件，而**没人知道缺的是哪一格**
   —— 缺口位是唯一的判据；
3. **越界**：坐标跑到 24×24 live 区外 ⇒ 该符号在 16px 下被裁掉半边，
   而 SVG 渲染不报错；
4. **凭空造名**：`identity` 字段填一个查不到的名字 ⇒ 合集变成"看起来有考据的
   幻觉"。这是本仓最贵的一类坏（本项目反复记录：报东西比报东西错更危险）。

第 4 条是本门**存在的主要理由**：符号合集里"我认得这是什么"和"我画成什么样"
必须分开记账。`form`（几何构成描述）永远是**可自证的**——它描述的是我画的东西；
`identity`（考据名）是**外部事实**，必须有 `source` 才能填。两者分栏 = 幻觉无处藏。

# ⛔ 本门只读（对齐 R-SCAN-4）

默认路径**只读 registry + 只写 dist/**，不碰 git、不删文件、不改源。
`--selftest` 纯内存构造夹具，不落盘。

# 用法

    python3 scripts/ops/nt_symbols.py --check           # 校验登记册（CI 用）
    python3 scripts/ops/nt_symbols.py --selftest        # 证明本门判得对
    python3 scripts/ops/nt_symbols.py --build           # 渲染 sheet.svg/index.html/单符号
    python3 scripts/ops/nt_symbols.py --build --png     # 附带 cairosvg 栅格化（可选依赖）

# 退出码

    0  PASS（含 selftest 全过）
    1  有 issue（逐条打印 code + 符号 id）
    2  夹具/环境错（读不到登记册、JSON 非法、--png 缺 cairosvg）
"""

import argparse
import json
import math
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REGISTRY = os.path.join(ROOT, "skills", "assets", "symbols", "registry.json")
DIST = os.path.join(ROOT, "skills", "assets", "symbols", "dist")

# ---------------------------------------------------------------- 契约常量

# 图标规范 = des/icon-design 硬规则：24×24 构造网格 / 1.6px hairline / round 连接。
# 合集沿用同一栅格，才能与 docs 品牌图标同尺同重（见 README「为什么是 24×24」）。
UNIT = 24
LIVE = (1.5, 22.5)          # live 区：留 1.5 边距，保证 16px 下不裁
STROKE = 1.6
CAP = "round"
JOIN = "round"

# ⛔ 字体链写表现属性 + **真实字体名**，禁用 CSS `font:` 简写。
# 实测（2026-10-12，对照矩阵）：
#  · cairosvg **只取字体链的第一个名字，不做逐字回退** —— 链尾兜底是惰性的。
#    `PingFang SC, Helvetica Neue, sans-serif` 渲染 `×` 仍落 LastResort 缺字形。
#  · 单字体能力：PingFang SC 中文✓/×✗ · STHeiti 中文✓/×✓ · Helvetica 中文✗/×✓。
#  · 故 sheet 文本一律用 ASCII（`x` 而非 `×`），把「渲染器容错」从资产里拿掉。
FONT_SANS = "PingFang SC, Hiragino Sans GB, Microsoft YaHei, Noto Sans CJK SC, STHeiti, " \
            "Helvetica Neue, sans-serif"
FONT_MONO = "SF Mono, Menlo, Consolas, monospace"

ID_RE = re.compile(r"^nt-sym-\d{3}$")
CELL_RE = re.compile(r"^r(\d{2})c(\d{2})$")
HEX_RE = re.compile(r"^#[0-9A-Fa-f]{6}$")

# gold 阶白名单（design-language token）。裸 hex 漂移即红 —— token 单一事实源。
GOLD_WHITELIST = {
    "#F0E3C4", "#D6AC58", "#C2933F",   # 浅金渐变三停
    "#E7D2A0",                          # 深色模式 gold
    "#FCFAF3",                          # 浅底 surface
    "#1B1813",                          # 深底 canvas
    "#242018",                          # 深底 surface
    "#3A3324",                          # 深底 hairline
    "#F3EFE4",                          # 深底 ink
    "#8A7B57",                          # 浅底 muted ink（正文次级）
}

FAMILIES = {
    "alchemy": "炼金/相性符号（金属、元素、汞硫盐一系）",
    "astral": "行星/占星/天文符号",
    "sigil": "几何密印（点阵连线、叠圆、织格）",
    "script": "字母/数字/文字形变体（Ω Ψ Ж W 一系）",
    "organic": "有机/曲线构成（螺旋、涡、波、卷）",
    "object": "器物/具象简笔（器、箭、封、笔、轮）",
    "abstract": "抽象几何（无外部名可考）",
}

# identity 允许的置信度。注意：**没有 "low"** —— 存疑即不填 identity，
# 改填 confidence="unattributed" + form 描述（见文件头第 4 条坏）。
CONFIDENCE = {"high", "medium", "unattributed"}

PRIMITIVES = {
    "line": {"x1", "y1", "x2", "y2"},
    "circle": {"cx", "cy", "r"},
    "dot": {"cx", "cy", "r"},
    "arc": {"cx", "cy", "r", "a0", "a1"},
    "poly": {"pts", "close"},
    "path": {"d"},
}

# 允许出现的 Unicode 区间：基础拉丁~西里尔（0x0020 起，覆盖 ASCII 字母、Latin-1、
# Latin Extended、希腊、西里尔）/ 箭头杂项(0x2190) / 几何与杂项符号(0x2600) /
# 炼金(0x1D400)。**区间外 ⇒ 疑似编造**（CJK、emoji 等不作 identity）。
#
# ⚠️ 首版此表从 0x0100 起，把 ASCII 字母（U+0057 W）、西里尔（U+0416 Ж）、
# Latin-1 的 ©（U+00A9）三条**合法**考据判成了"编造"。
# 教训：白名单要按「什么算可考据」立，不能凭印象取区间下界。
UNI_RANGES = ((0x0020, 0x04FF), (0x1D400, 0x1D7FF), (0x2190, 0x27BF))


class Issue(object):
    __slots__ = ("code", "where", "msg")

    def __init__(self, code, where, msg):
        self.code = code
        self.where = where
        self.msg = msg

    def __repr__(self):
        return "[%s] %s: %s" % (self.code, self.where, self.msg)


# ---------------------------------------------------------------- 校验


def _num_ok(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def _in_live(v):
    return LIVE[0] <= v <= LIVE[1]


def _axis_extrema(center, r, a_lo, a_hi, is_x):
    """弧在给定角度区间内，某坐标轴上会取到的极值（含端点）。

    做法：把区间切成 ≤90° 的段，逐段看 0/90/180/270 是否落在段内 ——
    落在段内的轴就是极值；否则极值必在两端点（已另判）。
    """
    vals = []
    segs = int(math.ceil((a_hi - a_lo) / 90.0)) or 1
    step = (a_hi - a_lo) / segs
    for i in range(segs):
        s, e = a_lo + i * step, a_lo + (i + 1) * step
        for crit in (0, 90, 180, 270, 360):
            if s <= crit <= e:
                rad = math.radians(crit)
                vals.append(center + r * (math.cos(rad) if is_x else math.sin(rad)))
    return vals or [center]


def _check_primitive(where, idx, prim, out):
    """单个几何图元的边界/字段检查。

    ⛔ 已知能力上限（诚实声明）：`path` 的 `d` 只做**数字 token 范围**检查，
    不断解贝塞尔控制点。因此一条 `M2 2 C2 2 2 22 2 22` 能过门，但一条
    `M2 2 C2 2 2 99 2 22` 也能过（99 是数字，在范围内）——
    即**控制点越界不拦**。这是刻意的取舍：完整解析 SVG path 需要引入依赖，
    而本门的主要防点是"坐标整体跑出 live 区"这类肉眼可见的裁切。
    真要严判，用 `--build` 后看 PNG。
    """
    if not isinstance(prim, dict) or "p" not in prim:
        out.append(Issue("geom-shape", where, "图元 #%d 不是对象或缺 'p'" % idx))
        return
    kind = prim["p"]
    if kind not in PRIMITIVES:
        out.append(Issue("geom-kind", where, "未知图元类型 %r" % kind))
        return
    required = PRIMITIVES[kind]
    missing = required - set(prim.keys())
    if missing:
        out.append(Issue("geom-field", where, "%s 缺字段 %s" % (kind, sorted(missing))))
        return
    if kind == "line":
        for a, b in (("x1", "x2"), ("y1", "y2")):
            for k in (a, b):
                if not _num_ok(prim[k]):
                    out.append(Issue("geom-nan", where, "%s 非有限数" % k))
                    return
                if not _in_live(prim[k]):
                    out.append(Issue(
                        "geom-bounds", where,
                        "%s=%s 越出 live 区 %s（会被裁）" % (k, prim[k], LIVE)))
    elif kind in ("circle", "dot", "arc"):
        for k in ("cx", "cy"):
            if not _num_ok(prim[k]):
                out.append(Issue("geom-nan", where, "%s 非有限数" % k))
                return
        if not _num_ok(prim["r"]) or prim["r"] <= 0:
            out.append(Issue("geom-radius", where, "r 必须为正，got %r" % prim.get("r")))
            return
        for k in ("cx", "cy"):
            if not _in_live(prim[k]):
                out.append(Issue("geom-bounds", where, "%s=%s 越出 live 区" % (k, prim[k])))
        if kind in ("circle", "dot"):
            # 整圆：外缘必须整体落在 live 区（圆会被完整描出）。
            if prim["cx"] - prim["r"] < LIVE[0] or prim["cx"] + prim["r"] > LIVE[1] \
                    or prim["cy"] - prim["r"] < LIVE[0] or prim["cy"] + prim["r"] > LIVE[1]:
                out.append(Issue("geom-bounds", where, "圆外缘越出 live 区（cx=%s cy=%s r=%s）"
                                 % (prim["cx"], prim["cy"], prim["r"])))
        else:
            # ⚠️ 弧只画一段，**不能按整圆判越界**（半圆弧圆心在 17、r=8 时
            # cy+r=25 在区外，但实际只画 y∈[9,17] 那一段）。
            # 故判据 = 两端点 + 扫掠区间的极值轴落在 live 区。
            for k in ("a0", "a1"):
                if not _num_ok(prim[k]) or not (-720 <= prim[k] <= 720):
                    out.append(Issue("geom-angle", where, "%s 角度异常 %r" % (k, prim[k])))
                    return
            lo, hi = sorted((prim["a0"], prim["a1"]))
            eps = []
            for a in (prim["a0"], prim["a1"]):
                rad = math.radians(a)
                eps.append(prim["cx"] + prim["r"] * math.cos(rad))
                eps.append(prim["cy"] + prim["r"] * math.sin(rad))
            for label, f in (("端点", eps),
                             ("x 极值", _axis_extrema(prim["cx"], prim["r"], lo, hi, True)),
                             ("y 极值", _axis_extrema(prim["cy"], prim["r"], lo, hi, False))):
                for v in f:
                    if not _in_live(v):
                        out.append(Issue("geom-bounds", where,
                                         "弧的%s %s 越出 live 区（cx=%s cy=%s r=%s a=%s..%s）"
                                         % (label, round(v, 2), prim["cx"], prim["cy"],
                                            prim["r"], prim["a0"], prim["a1"])))
    elif kind == "poly":
        pts = prim["pts"]
        if not isinstance(pts, list) or len(pts) < 2:
            out.append(Issue("geom-poly", where, "pts 需 ≥2 点"))
            return
        if not isinstance(prim["close"], bool):
            out.append(Issue("geom-poly", where, "close 必须是布尔"))
            return
        for pt in pts:
            if not (isinstance(pt, list) and len(pt) == 2 and all(_num_ok(v) for v in pt)):
                out.append(Issue("geom-poly", where, "点格式非法：%r" % (pt,)))
                return
            for v in pt:
                if not _in_live(v):
                    out.append(Issue("geom-bounds", where, "顶点 %s 越出 live 区" % v))
    elif kind == "path":
        d = prim["d"]
        if not isinstance(d, str) or not d.strip():
            out.append(Issue("geom-path", where, "d 为空"))
            return
        bad_cmd = set(re.findall(r"[A-Za-z]", d)) - set(_PATH_ARITY)
        if bad_cmd:
            out.append(Issue("geom-path-cmd", where, "非法指令 %s" % sorted(bad_cmd)))
            return
        _check_path_numbers(where, d, out)


# SVG path 每条命令的**标量**参数个数（不是坐标对数 —— `A` 是 7 个，`C` 是 6 个）。
# **必须按命令解析，不能对 `d` 里的数字一刀切**：
# `A rx ry rot large-arc-flag sweep-flag x y` 里前 5 个数字不是坐标
# （标志位合法值就是 0/1，旋转角可任意），一刀切会把每条弧线都误判成"越界"。
_PATH_ARITY = {"M": 2, "L": 2, "T": 2, "H": 1, "V": 1,
               "C": 6, "S": 4, "Q": 4, "A": 7, "Z": 0}
# A 命令中**不参与 live 区判定**的参数下标（rx, ry, rot, large-arc, sweep）
_ARC_SKIP = frozenset((0, 1, 2, 3, 4))
_TOKEN_RE = re.compile(r"[A-Za-z]|-?\d*\.?\d+")


def _check_path_numbers(where, d, out):
    """带命令上下文的 path 数字检查。

    ⛔ 已知能力上限（诚实声明）：只校验**显式坐标参数**是否落在 live 区。
    · 相对命令（小写）的实际落点是「当前点 + 增量」，本检查按增量绝对值判，
      故一个 `m-40 0` 会被判红——保守方向是「误红」而非「漏放」；
    · 贝塞尔控制点只按参数本身判，不做曲线包围盒求解。
    两者都不会让**肉眼可见的裁切**溜过主坐标，最后由 `--build` + PNG 复核。
    """
    toks = _TOKEN_RE.findall(d)
    i = 0
    cur = None
    while i < len(toks):
        t = toks[i]
        if t.isalpha():
            cur = t.upper()
            i += 1
        elif cur is None:
            out.append(Issue("geom-path", where, "path 以数字开头（缺初始 moveto）"))
            return
        if cur not in _PATH_ARITY:
            out.append(Issue("geom-path-cmd", where, "非法指令 %s" % cur))
            return
        n = _PATH_ARITY[cur]
        if n == 0:
            continue
        params = []
        while len(params) < n and i < len(toks) and not toks[i].isalpha():
            params.append(toks[i])
            i += 1
        if len(params) < n:
            out.append(Issue("geom-path", where, "命令 %s 参数不足（要 %d，得 %d）"
                             % (cur, n, len(params))))
            return
        for k, p in enumerate(params):
            if cur == "A" and k in _ARC_SKIP:
                continue
            v = float(p)
            if not _in_live(v):
                out.append(Issue("geom-bounds", where,
                                 "命令 %s 第 %d 参数 %s 越出 live 区" % (cur, k, p)))
                return


def _check_hex_where(where, obj, out):
    """裸 hex 只许取自 gold 阶白名单（token 单一事实源，禁漂移）。"""
    if isinstance(obj, dict):
        for k, v in obj.items():
            if isinstance(v, str) and HEX_RE.match(v):
                if v.upper() not in GOLD_WHITELIST:
                    out.append(Issue("token-drift", where, "裸 hex %s 不在 gold 白名单" % v))
            else:
                _check_hex_where(where, v, out)
    elif isinstance(obj, list):
        for v in obj:
            _check_hex_where(where, v, out)


def _check_identity(where, sym, out):
    """反造名闸：`identity` 是外部事实，必须带 source + 高中置信度。

    这条是本门存在的头号理由。允许的两种自洽状态：
      A) identity 有值 ⇒ confidence ∈ {high,medium} 且 source 非空
      B) identity 为 null ⇒ confidence == "unattributed"（只留 form 描述）
    交叉状态（有名却低置信 / 无名却称高置信）一律红。
    """
    ident = sym.get("identity", None)
    conf = sym.get("confidence")
    if conf not in CONFIDENCE:
        out.append(Issue("confidence", where, "confidence=%r 不在 %s" % (conf, sorted(CONFIDENCE))))
        return
    if ident is None:
        if conf != "unattributed":
            out.append(Issue("identity-gap", where,
                             "identity 为空却称 confidence=%r（自相矛盾）" % conf))
        return
    if not isinstance(ident, dict):
        out.append(Issue("identity-shape", where, "identity 必须是对象或 null"))
        return
    if conf == "unattributed":
        out.append(Issue("identity-overclaim", where, "填了 identity 却不给置信度"))
        return
    name = ident.get("name")
    src = ident.get("source")
    if not isinstance(name, str) or not name.strip():
        out.append(Issue("identity-name", where, "identity.name 为空"))
        return
    if not isinstance(src, str) or not src.strip():
        out.append(Issue("identity-source", where,
                         "identity=%r 无 source ⇒ 不可考据的断言" % name))
        return
    cp = ident.get("unicode")
    if cp is not None:
        if not isinstance(cp, str) or len(cp) != 1:
            out.append(Issue("identity-unicode", where, "unicode 必须是单字符"))
            return
        o = ord(cp)
        if not any(lo <= o <= hi for lo, hi in UNI_RANGES):
            out.append(Issue("identity-unicode", where,
                             "U+%04X 不在可考据区间（疑似编造）" % o))


def validate(reg):
    """返回 Issue 列表。空列表 = PASS。**selftest 与 --check 共用本函数**。"""
    out = []
    if not isinstance(reg, dict):
        return [Issue("root", "<root>", "登记册根必须是对象")]

    meta = reg.get("meta")
    if not isinstance(meta, dict):
        out.append(Issue("meta", "<meta>", "缺 meta"))
        meta = {}
    else:
        if meta.get("unit") != UNIT:
            out.append(Issue("meta", "<meta>", "unit 必须 %d" % UNIT))
        if meta.get("stroke") != STROKE:
            out.append(Issue("meta", "<meta>", "stroke 必须 %s" % STROKE))
        grid = meta.get("grid")
        if not (isinstance(grid, dict) and _num_ok(grid.get("rows")) and _num_ok(grid.get("cols"))
                and grid["rows"] > 0 and grid["cols"] > 0):
            out.append(Issue("meta", "<meta>", "meta.grid 需正整数 rows/cols"))
            grid = None
    _check_hex_where("<meta>", meta, out)

    fams = reg.get("families")
    if not isinstance(fams, list) or not fams:
        out.append(Issue("families", "<families>", "families 必须是非空列表"))
        fams = []
    fkeys = set()
    for i, f in enumerate(fams):
        if not isinstance(f, dict) or not f.get("id") or not f.get("desc"):
            out.append(Issue("families", "<families>[%d]" % i, "缺 id/desc"))
            continue
        if f["id"] in fkeys:
            out.append(Issue("families", "<families>", "重复族 id %s" % f["id"]))
        fkeys.add(f["id"])
    for fid in sorted(fkeys):
        if fid not in FAMILIES:
            out.append(Issue("families", "<families>",
                             "未知族 %r（实现侧未登记，无法渲染分组）" % fid))

    syms = reg.get("symbols")
    if not isinstance(syms, list) or not syms:
        out.append(Issue("symbols", "<symbols>", "symbols 必须是非空列表"))
        return out

    ids, cells = {}, {}
    for i, sym in enumerate(syms):
        w = "<symbols>[%d]" % i
        if not isinstance(sym, dict):
            out.append(Issue("sym-shape", w, "符号必须是对象"))
            continue
        sid = sym.get("id")
        if not isinstance(sid, str) or not ID_RE.match(sid):
            out.append(Issue("id-format", w, "id=%r 不匹配 nt-sym-NNN" % (sid,)))
        elif sid in ids:
            out.append(Issue("id-dup", sid, "与 <symbols>[%d] 重号" % ids[sid]))
        else:
            ids[sid] = i
        w = sid if isinstance(sid, str) and ID_RE.match(sid) else w

        cell = sym.get("cell")
        m = CELL_RE.match(cell) if isinstance(cell, str) else None
        if not m:
            out.append(Issue("cell-format", w, "cell=%r 不匹配 rNNcNN" % (cell,)))
        else:
            r, c = int(m.group(1)), int(m.group(2))
            if grid and not (1 <= r <= grid["rows"] and 1 <= c <= grid["cols"]):
                out.append(Issue("cell-range", w, "cell %s 越出 %dx%d 网格"
                                 % (cell, grid["rows"], grid["cols"])))
            if cell in cells:
                out.append(Issue("cell-dup", w, "格位 %s 与 <symbols>[%d] 重复" % (cell, cells[cell])))
            else:
                cells[cell] = i

        fam = sym.get("family")
        if fam not in FAMILIES:
            out.append(Issue("family", w, "family=%r 未登记" % (fam,)))

        form = sym.get("form")
        if not isinstance(form, str) or not form.strip():
            out.append(Issue("form-empty", w, "form（几何构成描述）为空 —— 那是可自证字段，不许空"))

        _check_identity(w, sym, out)

        geom = sym.get("geometry")
        if not isinstance(geom, list) or not geom:
            out.append(Issue("geom-empty", w, "geometry 为空"))
        else:
            for k, prim in enumerate(geom):
                _check_primitive(w, k, prim, out)
        _check_hex_where(w, sym, out)

    # 覆盖率：源图每格都要有落点，缺口位是"缺件"的唯一判据
    if grid:
        want = {"r%02dc%02d" % (r, c) for r in range(1, grid["rows"] + 1)
                for c in range(1, grid["cols"] + 1)}
        missing = sorted(want - set(cells))
        if missing:
            out.append(Issue("cell-missing", "<symbols>",
                             "源图缺 %d 格：%s%s" % (len(missing), ", ".join(missing[:12]),
                                                   " …" if len(missing) > 12 else "")))
    if ids:
        nums = sorted(int(s.split("-")[-1]) for s in ids)
        if nums != list(range(1, len(nums) + 1)):
            gaps = sorted(set(range(1, nums[-1] + 1)) - set(nums))
            out.append(Issue("id-gap", "<symbols>", "id 不连续，缺号 %s" % gaps[:12]))
    return out


# ---------------------------------------------------------------- 渲染

# ⛔ 渐变必须用 `userSpaceOnUse`，**不可用默认的 objectBoundingBox**。
#
# 实测证据（2026-10-12）：接触表第一次栅格化后，**所有纯水平线/竖线的笔画全部消失**
# （004 的两道横、026 的十字、049 的旗杆只剩斜笔）。最小对照矩阵定位到根因 ——
# 不是 cairosvg 的 bug，而是本资产用了 objectBoundingBox 渐变：
#
#   图元      渐变(userBBox 默认)   实色
#   line            0               106     ← 纯水平线，bbox 高度 = 0
#   polyline        0               106
#   path            0               106
#   circle         32                32     ← bbox 非退化，正常
#   polygon        104               104
#
# 一条纯水平线的 objectBoundingBox **高度为 0**，渐变在退化包围盒上无定义
# （cairosvg 丢弃；浏览器各实现处理不一）。合集里 144 个符号大量使用正交线段，
# 等于把资产押在渲染器的容错上。改 `userSpaceOnUse` 后渐变坐标钉在 0..24 用户空间，
# 与图元包围盒无关，任何渲染器结果一致。
GOLD_DEFS = """  <defs>
    <linearGradient id="gold" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="24">
      <stop offset="0%" stop-color="#F0E3C4"/>
      <stop offset="55%" stop-color="#D6AC58"/>
      <stop offset="100%" stop-color="#C2933F"/>
    </linearGradient>
  </defs>"""


def _fmt(v):
    if isinstance(v, float):
        return ("%.2f" % v).rstrip("0").rstrip(".")
    return str(v)


def prim_to_svg(prim):
    """单个图元 → SVG 子串。圆头圆角由外层 <g> 统一带，不逐图元重复。"""
    k = prim["p"]
    if k == "line":
        return ('<line x1="%s" y1="%s" x2="%s" y2="%s"/>'
                % (_fmt(prim["x1"]), _fmt(prim["y1"]), _fmt(prim["x2"]), _fmt(prim["y2"])))
    if k == "circle":
        return '<circle cx="%s" cy="%s" r="%s"/>' % (
            _fmt(prim["cx"]), _fmt(prim["cy"]), _fmt(prim["r"]))
    if k == "dot":
        return '<circle cx="%s" cy="%s" r="%s" fill="url(#gold)" stroke="none"/>' % (
            _fmt(prim["cx"]), _fmt(prim["cy"]), _fmt(prim["r"]))
    if k == "arc":
        x0 = prim["cx"] + prim["r"] * math.cos(math.radians(prim["a0"]))
        y0 = prim["cy"] + prim["r"] * math.sin(math.radians(prim["a0"]))
        x1 = prim["cx"] + prim["r"] * math.cos(math.radians(prim["a1"]))
        y1 = prim["cy"] + prim["r"] * math.sin(math.radians(prim["a1"]))
        large = 1 if abs(prim["a1"] - prim["a0"]) > 180 else 0
        sweep = 1 if prim["a1"] > prim["a0"] else 0
        return ('<path d="M%s %s A%s %s 0 %d %d %s %s"/>'
                % (_fmt(x0), _fmt(y0), _fmt(prim["r"]), _fmt(prim["r"]),
                   large, sweep, _fmt(x1), _fmt(y1)))
    if k == "poly":
        pts = " ".join("%s,%s" % (_fmt(p[0]), _fmt(p[1])) for p in prim["pts"])
        tag = "polygon" if prim["close"] else "polyline"
        return '<%s points="%s"/>' % (tag, pts)
    if k == "path":
        # `fill:"solid"` ⇒ 实心块（本合集里用于"墨块"一类非单线图元）；
        # 缺省单线，与 icon-design 的 1.6px hairline 规范一致。
        if prim.get("fill") == "solid":
            return '<path d="%s" fill="url(#gold)" stroke="none"/>' % prim["d"]
        return '<path d="%s"/>' % prim["d"]
    raise ValueError("未知图元 %r" % k)


def symbol_body(sym):
    return "\n".join("    " + prim_to_svg(p) for p in sym["geometry"])


def svg_standalone(sym):
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="%d" height="%d" '
        'role="img" aria-label="%s">\n'
        '%s\n'
        '  <g fill="none" stroke="url(#gold)" stroke-width="%s" stroke-linecap="%s" '
        'stroke-linejoin="%s">\n%s\n  </g>\n</svg>\n'
        % (UNIT, UNIT, UNIT, UNIT, sym["id"], GOLD_DEFS, STROKE, CAP, JOIN,
           symbol_body(sym))
    )


def build_sheet(reg):
    """接触表：源图的行列位一一对应，最上排是原图位置，便于肉眼比对。"""
    grid = reg["meta"]["grid"]
    cols, rows = grid["cols"], grid["rows"]
    cell_w, cell_h = 128, 150
    pad = 24
    header = 96
    w = pad * 2 + cols * cell_w
    h = header + pad + rows * cell_h + 40
    by_cell = {s["cell"]: s for s in reg["symbols"]}
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" width="%d" height="%d">'
        % (w, h, w, h),
        # 字体链写表现属性 + 真实字体名，不用 CSS 简写。实测（2026-10-12）：
        #  · `-apple-system` 在 cairosvg 下整串中文变豆腐块 —— cairosvg 只取字体链的
        #    **第一个**名字，不做逐字回退，故链尾兜底是惰性的。
        #  · 浏览器端认 PingFang SC（macOS）/ YaHei（Win）/ Noto CJK（Linux），故两处共用。
        GOLD_DEFS,
        '  <rect width="%d" height="%d" fill="#FCFAF3"/>' % (w, h),
        '  <text x="%d" y="40" font-family="%s" font-size="22" font-weight="600" '
        'fill="#1B1813">neotrix symbol collection</text>' % (pad, FONT_SANS),
        '  <text x="%d" y="64" font-family="%s" font-size="13" fill="#8A7B57">%d symbols · '
        '%dx%d · 24x24 构造网格 · 1.6px hairline · round · gold token</text>'
        % (pad, FONT_SANS, len(reg["symbols"]), cols, rows),
        '  <text x="%d" y="82" font-family="%s" font-size="13" fill="#8A7B57">'
        '格位 = 源图行列位；form 为几何构成描述；identity 仅在可考据时填写</text>'
        % (pad, FONT_SANS),
    ]
    for r in range(1, rows + 1):
        for c in range(1, cols + 1):
            cell = "r%02dc%02d" % (r, c)
            sym = by_cell.get(cell)
            x = pad + (c - 1) * cell_w
            y = header + pad + (r - 1) * cell_h
            out.append('  <g transform="translate(%d %d)">' % (x, y))
            out.append('    <rect x="4" y="4" width="%d" height="%d" rx="10" fill="none" '
                       'stroke="#3A3324" stroke-opacity="0.16"/>' % (cell_w - 8, cell_h - 8))
            if sym:
                sx = (cell_w - UNIT * 3) / 2.0
                out.append('    <g transform="translate(%.1f 10) scale(3)" fill="none" '
                           'stroke="url(#gold)" stroke-width="%s" stroke-linecap="%s" '
                           'stroke-linejoin="%s">' % (sx, STROKE, CAP, JOIN))
                out.append(symbol_body(sym))
                out.append('    </g>')
                name = sym["identity"]["name"] if sym.get("identity") else "—"
                out.append('    <text x="%d" y="%d" text-anchor="middle" font-family="%s" '
                           'font-size="10" fill="#8A7B57">%s</text>'
                           % (cell_w // 2, 24 * 3 + 22, FONT_MONO, sym["id"]))
                out.append('    <text x="%d" y="%d" text-anchor="middle" font-family="%s" '
                           'font-size="11" fill="#8A7B57">%s</text>'
                           % (cell_w // 2, 24 * 3 + 38, FONT_SANS, esc(name)))
            else:
                out.append('    <text x="%d" y="%d" text-anchor="middle" font-family="%s" '
                           'font-size="11" fill="#8A7B57">缺</text>'
                           % (cell_w // 2, 24 * 3 + 32, FONT_SANS))
            out.append('  </g>')
    out.append('</svg>')
    return "\n".join(out) + "\n"


def build_html(reg):
    cards = []
    for s in reg["symbols"]:
        ident = s.get("identity")
        tag = ('<span class="tag">%s</span>' % esc(ident["name"])) if ident else \
              '<span class="tag none">来源未定</span>'
        src = ('<div class="src">来源：%s</div>' % esc(ident["source"])) if ident else ""
        cards.append(
            '<figure class="card" data-fam="%s"><div class="art">%s</div>'
            '<figcaption><b>%s</b><span class="cell">%s</span>%s'
            '<div class="form">%s</div>%s'
            '<div class="meta">族：%s · 置信：%s</div></figcaption></figure>'
            % (esc(s["family"]), svg_inline(s), s["id"], s["cell"], tag,
               esc(s["form"]), src, s["family"], s["confidence"])
        )
    fams = "".join('<option value="%s">%s（%s）</option>' % (esc(k), esc(k), esc(v))
                   for k, v in FAMILIES.items())
    return """<!doctype html>
<html lang="zh"><head><meta charset="utf-8">
<title>neotrix symbol collection</title>
<style>
:root{color-scheme:light}
body{margin:0;background:#FCFAF3;color:#1B1813;
     font:14px/1.6 -apple-system,system-ui,sans-serif}
header{padding:32px 40px 8px}
h1{font-size:24px;margin:0 0 6px}
p.sub{color:#8A7B57;margin:0 0 16px}
#q,#f{padding:8px 12px;border:1px solid #3A3324;border-radius:10px;background:#fff;
       font:13px -apple-system,system-ui,sans-serif;margin-right:8px}
main{display:grid;grid-template-columns:repeat(auto-fill,minmax(196px,1fr));gap:16px;
     padding:16px 40px 64px}
.card{margin:0;background:#fff;border:1px solid rgba(58,51,36,.16);border-radius:14px;
      overflow:hidden}
.art{padding:18px;display:flex;align-items:center;justify-content:center;
     background:linear-gradient(180deg,#fff,#FDFBF6)}
.art svg{width:76px;height:76px}
figcaption{padding:12px 14px 14px;border-top:1px solid rgba(58,51,36,.12)}
.cell{color:#8A7B57;font:11px ui-monospace,monospace;margin-left:6px}
.tag{display:inline-block;margin-top:6px;padding:2px 8px;border-radius:999px;font-size:11px;
     background:rgba(214,172,88,.18);color:#8A6A22}
.tag.none{background:rgba(58,51,36,.08);color:#8A7B57}
.form{margin-top:8px;font-size:12px;color:#3A3324}
.src{margin-top:6px;font-size:11px;color:#8A7B57}
.meta{margin-top:8px;font-size:11px;color:#8A7B57}
</style></head><body>
<header><h1>neotrix symbol collection</h1>
<p class="sub">%d 个符号 · %d×%d 源图格位 · 24×24 构造网格 · 1.6px hairline · round · gold token。
「几何构成描述」是可自证字段；「考据名」只在有出处时出现，缺者标「来源未定」而非编造。</p>
<input id="q" placeholder="搜 id / 考据名 / 几何构成描述" size="34">
<select id="f"><option value="">全部族</option>%s</select></header>
<main>%s</main>
<script>
const q=document.getElementById('q'),f=document.getElementById('f'),cs=[...document.querySelectorAll('.card')];
function ap(){const k=q.value.toLowerCase().trim(),fam=f.value;
 cs.forEach(c=>{c.style.display=(!fam||c.dataset.fam===fam)&&(!k||c.textContent.toLowerCase().includes(k))?'':'none'})}
q.oninput=ap;f.onchange=ap;
</script>
</body></html>
""" % (len(reg["symbols"]), reg["meta"]["grid"]["cols"], reg["meta"]["grid"]["rows"],
       fams, "\n".join(cards))


def svg_inline(sym):
    inner = GOLD_DEFS + ('\n  <g fill="none" stroke="url(#gold)" stroke-width="%s" '
                         'stroke-linecap="%s" stroke-linejoin="%s">\n%s\n  </g>'
                         % (STROKE, CAP, JOIN, symbol_body(sym)))
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" '
            'aria-label="%s">%s</svg>' % (UNIT, UNIT, sym["id"], inner))


def esc(s):
    return (str(s).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;"))


# ---------------------------------------------------------------- 夹具

def _good_symbol(idx=1, cell=None, **over):
    sym = {
        "id": "nt-sym-%03d" % idx,
        "cell": cell or "r01c%02d" % idx,
        "family": "abstract",
        "form": "圆 + 竖线穿过（合成示例）",
        "identity": None,
        "confidence": "unattributed",
        "geometry": [
            {"p": "circle", "cx": 12, "cy": 12, "r": 8},
            {"p": "line", "x1": 12, "y1": 3, "x2": 12, "y2": 21},
        ],
    }
    sym.update(over)
    return sym


def _good_registry(rows=1, cols=1):
    syms = [_good_symbol(i + 1, "r%02dc%02d" % (i // cols + 1, i % cols + 1))
            for i in range(rows * cols)]
    return {
        "meta": {
            "unit": UNIT, "stroke": STROKE, "cap": CAP, "join": JOIN,
            "grid": {"rows": rows, "cols": cols},
            "source_note": "合成夹具，非真实登记册",
            "palette": {"stroke": "url(#gold)", "surface": "#FCFAF3"},
        },
        "families": [{"id": "abstract", "desc": FAMILIES["abstract"]}],
        "symbols": syms,
    }

def selftest():
    """**证明本门判得对**（2026-10-12 立规：新门必须先自证会失败）。

    活态 + 七类坏态，每类都断言「校验器必须报红」。只跑一遍绿是不够的 ——
    一个恒返回空的校验器也能让全套 CI 变绿。故此处对**每个判据**做变异：
    去掉该判据 ⇒ 本 selftest 必须见红。
    """
    fails = []

    def expect_clean(reg, why):
        iss = validate(reg)
        if iss:
            fails.append("应 PASS 却红 [%s]: %s" % (why, iss[:2]))

    def expect_red(reg, code, why):
        iss = validate(reg)
        codes = [i.code for i in iss]
        if code not in codes:
            fails.append("应红 %s 却绿 [%s]: 实得 %s" % (code, why, codes or "无 issue"))

    # 活态
    expect_clean(_good_registry(2, 2), "最小合法登记册")
    expect_clean(_good_registry(12, 12), "12×12 满格")

    def mutated(fn):
        reg = _good_registry(2, 2)
        fn(reg)
        return reg

    # 坏态 1：重号
    def dup_id(reg):
        reg["symbols"][1]["id"] = reg["symbols"][0]["id"]
    expect_red(mutated(dup_id), "id-dup", "两格同 id")

    # 坏态 2：漏格（覆盖率）
    expect_red(mutated(lambda r: r["symbols"].pop()), "cell-missing", "缺一格")

    # 坏态 3：几何越界（会被裁）
    def oob(reg):
        reg["symbols"][0]["geometry"][0]["r"] = 20
    expect_red(mutated(oob), "geom-bounds", "圆外缘越界")

    # 坏态 4：凭空造名（identity 无 source）
    def no_src(reg):
        reg["symbols"][0]["identity"] = {"name": "假名", "unicode": "x"}
        reg["symbols"][0]["confidence"] = "high"
    expect_red(mutated(no_src), "identity-source", "有名无出处")

    # 坏态 5：自相矛盾（identity 为空却称高置信）
    def contra(reg):
        reg["symbols"][0]["confidence"] = "high"
    expect_red(mutated(contra), "identity-gap", "无名却高置信")

    # 活态回归（**回归测试 3**）：ASCII 字母 / 西里尔 / Latin-1 必须是可考据的。
    #   首版白名单从 U+0100 起 ⇒ 把 W / Ж / © 三条**合法**考据判成"编造"。
    for ch, why in (("W", "ASCII 拉丁"), ("Ж", "西里尔"), ("©", "Latin-1"),
                    ("⊕", "几何符号"), ("☼", "杂项符号")):
        reg = _good_registry(1, 1)
        reg["symbols"][0]["identity"] = {"name": "x", "source": "s", "unicode": ch}
        reg["symbols"][0]["confidence"] = "high"
        expect_clean(reg, "可考据 unicode：%s" % why)

    # 坏态 6：可考据区间外的 unicode（疑似编造）
    def bad_cp(reg):
        reg["symbols"][0]["identity"] = {"name": "编造", "source": "s", "unicode": "\u4e2d"}
        reg["symbols"][0]["confidence"] = "high"
    expect_red(mutated(bad_cp), "identity-unicode", "CJK 码位非符号")

    # 坏态 7：form 空（可自证字段不许空）
    expect_red(mutated(lambda r: r["symbols"][0].update({"form": "  "})), "form-empty", "form 空")

    # 坏态 8：裸 hex 漂移（token 纪律）
    def drift(reg):
        reg["meta"]["palette"]["accent"] = "#FF00FF"
    expect_red(mutated(drift), "token-drift", "白名单外 hex")

    # 坏态 9：未知图元 / 未知族
    expect_red(mutated(lambda r: r["symbols"][0]["geometry"].append({"p": "blob"})),
               "geom-kind", "未知图元")
    expect_red(mutated(lambda r: r["symbols"][0].update({"family": "wat"})),
               "family", "未登记族")

    # 活态回归：合法 identity（含 source + 白名单 unicode）必须过
    reg = _good_registry(1, 1)
    reg["symbols"][0]["identity"] = {"name": "示例", "source": "合成夹具", "unicode": "⊕"}
    reg["symbols"][0]["confidence"] = "high"
    expect_clean(reg, "合法 identity")

    # 活态回归（**回归测试**）：弧线路径必须过门。
    # 曾经的缺陷：把 `A` 的参数标志位（0/1）当坐标判越界 ⇒ 每条弧线误红。
    # 这条断言是那个缺陷的墓碑 —— 删掉它，缺陷可以悄悄回来。
    reg = _good_registry(1, 1)
    reg["symbols"][0]["geometry"] = [
        {"p": "path", "d": "M4 12 A8 3 0 1 0 20 12 A8 3 0 1 0 4 12 Z"},
        {"p": "arc", "cx": 12, "cy": 17, "r": 8, "a0": 180, "a1": 360},
        {"p": "path", "d": "M6 18 C6 8 10 5 12 5 C14 5 18 8 18 18",
         "fill": "solid"},
    ]
    expect_clean(reg, "弧线/实心块")

    # 活态回归（**回归测试 2**）：下半圆弧（圆心 17、r=8 ⇒ cy+r=25 在区外）
    # 必须过门 —— 曾经的缺陷是拿整圆判弧，越界误红。
    reg = _good_registry(1, 1)
    reg["symbols"][0]["geometry"] = [{"p": "arc", "cx": 12, "cy": 17, "r": 8,
                                      "a0": 180, "a1": 360}]
    expect_clean(reg, "下半圆弧（只画上段）")

    # 坏态 10：弧线**真的**画到区外（端点越界）必须红 —— 证明上一条不是无脑放行
    def arc_oob(reg):
        reg["symbols"][0]["geometry"] = [{"p": "path", "d": "M4 12 A8 3 0 1 0 40 12"}]
    expect_red(mutated(arc_oob), "geom-bounds", "弧线终点越界")

    # 坏态 11：弧线端点在区内、但扫掠段顶到区外
    #   （SVG 里 +90° 朝下，故 a=180→360 经 270° 顶到 y = 4-6 = -2）
    def arc_sweep_oob(reg):
        reg["symbols"][0]["geometry"] = [{"p": "arc", "cx": 12, "cy": 4, "r": 6,
                                          "a0": 180, "a1": 360}]
    expect_red(mutated(arc_sweep_oob), "geom-bounds", "弧线扫掠顶出区外")

    if fails:
        for f in fails:
            print("SELFTEST FAIL: %s" % f)
        return 1
    print("selftest ok: 3 活态（2x2 / 12x12 / 含 identity / 弧线+实心块+下半圆弧）"
          " + 11 坏态（id-dup · cell-missing · geom-bounds · geom-bounds-arc-sweep · "
          "identity-source · identity-gap · identity-unicode · form-empty · token-drift · "
          "geom-kind · family）")
    return 0


# ---------------------------------------------------------------- main


def load(path):
    try:
        with open(path, encoding="utf-8") as fh:
            return json.load(fh)
    except FileNotFoundError:
        print("FAIL: 读不到登记册 %s" % path, file=sys.stderr)
        sys.exit(2)
    except json.JSONDecodeError as e:
        print("FAIL: 登记册 JSON 非法 %s" % e, file=sys.stderr)
        sys.exit(2)


def main():
    ap = argparse.ArgumentParser(description="neotrix 符号合集：校验 + 渲染")
    ap.add_argument("--check", action="store_true", help="只校验")
    ap.add_argument("--build", action="store_true", help="渲染 dist/")
    ap.add_argument("--png", action="store_true", help="附带栅格化（需 cairosvg）")
    ap.add_argument("--selftest", action="store_true", help="证明本门判得对")
    ap.add_argument("--registry", default=REGISTRY)
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    reg = load(args.registry)
    issues = validate(reg)

    if args.build and not issues:
        os.makedirs(os.path.join(DIST, "svg"), exist_ok=True)
        sheet = os.path.join(DIST, "sheet.svg")
        with open(sheet, "w", encoding="utf-8") as fh:
            fh.write(build_sheet(reg))
        with open(os.path.join(DIST, "index.html"), "w", encoding="utf-8") as fh:
            fh.write(build_html(reg))
        for s in reg["symbols"]:
            with open(os.path.join(DIST, "svg", s["id"] + ".svg"), "w", encoding="utf-8") as fh:
                fh.write(svg_standalone(s))
        print("built: %s + index.html + %d 个单符号 SVG" % (sheet, len(reg["symbols"])))
        if args.png:
            try:
                import cairosvg
            except ImportError:
                print("FAIL: --png 需 cairosvg（pip install cairosvg）", file=sys.stderr)
                return 2
            cairosvg.svg2png(url=sheet, write_to=os.path.join(DIST, "sheet.png"),
                             output_width=1800)
            print("raster: %s" % os.path.join(DIST, "sheet.png"))

    if issues:
        print("FAIL: %d issue" % len(issues))
        for i in issues:
            print("  " + repr(i))
        return 1
    print("PASS: %d symbols, %d×%d, %d families"
          % (len(reg["symbols"]), reg["meta"]["grid"]["cols"],
             reg["meta"]["grid"]["rows"], len(reg["families"])))
    return 0


if __name__ == "__main__":
    sys.exit(main())
