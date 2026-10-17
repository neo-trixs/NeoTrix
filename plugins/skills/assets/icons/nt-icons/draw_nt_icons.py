#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "cairosvg",
#   "Pillow",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""Neotrix 统一图标集（13 枚）—— 单源 SVG → 多尺寸 PNG 栅格化。

遵循 icon-design 规范（crates/nt-design-tokens/src/nt_icon.rs · des/branches/icon-design）：
  - 24×24 构造网格，live 区 [1.5, 22.5]（16px 下不裁）
  - 1.6px hairline 笔画，round 端点 / round 连接
  - 浅金渐变 url(#gold)：#F0E3C4 → #D6AC58 → #C2933F
  - ⛔ 渐变必须 gradientUnits="userSpaceOnUse"：正交线段包围盒高度为 0，
    objectBoundingBox 下 cairosvg 会丢弃这些笔画（同仓 nt_symbols.py 实测证据）
  - 点缀填充 #D6AC58（仅小元素：核心点 / 瞳孔 / 生长点）
  - 禁止裸 hex 漂移（颜色一律取自 gold 阶白名单）

13 枚 = 7 域（nt-core / nt-mind / nt-memory / nt-world / nt-act / nt-io / nt-shield）
+ 6 系统（e8 / gwt / hcube / tree / kb / seal）。语义几何映射见 README.md。

复现：python3 draw_nt_icons.py          # 渲染 + 自校验
     python3 draw_nt_icons.py --check   # 只校验（不重渲染）

产出：
  svg/*.svg                         # 单源主稿
  png/{16,24,32,48,64,128,256,512}/ # 栅格化（透明底）
  preview-contact-sheet.png         # 肉眼比对（大图 + 实尺寸 16/24/32）
"""

import os
import re
import struct
import sys

OUT = os.path.dirname(os.path.abspath(__file__))
SVG_DIR = os.path.join(OUT, "svg")
PNG_DIR = os.path.join(OUT, "png")
SIZES = [16, 24, 32, 48, 64, 128, 256, 512]

GOLD_LIGHT, GOLD_MID, GOLD_DEEP = "#F0E3C4", "#D6AC58", "#C2933F"
INK = "#1B1813"
MUTED = "#8A7B57"

# ---------------------------------------------------------------- 图标定义
# 每个图标：paths=描边路径（1.6px round），dots=点缀填充圆（#D6AC58）。
# 全部坐标已手工约束在 live 区 [1.5, 22.5]；--check 会静态复核 + 渲染复核。
ICONS = {
    # ===== 7 域 =====
    "nt-core": {  # E8 菱格 + 核心点（推理核）
        "paths": [
            "M 12 3 L 21 12 L 12 21 L 3 12 Z",
            "M 12 8 L 16 12 L 12 16 L 8 12 Z",
        ],
        "dots": [(12, 12, 1.0)],
    },
    "nt-mind": {  # 观察者之眼（觉知）+ 瞳孔
        "paths": [
            "M 3.5 12 C 6 7.5 9 5.5 12 5.5 C 15 5.5 18 7.5 20.5 12 "
            "C 18 16.5 15 18.5 12 18.5 C 9 18.5 6 16.5 3.5 12 Z",
            "M 9.6 12 A 2.4 2.4 0 1 1 14.4 12 A 2.4 2.4 0 1 1 9.6 12",
        ],
        "dots": [(12, 12, 0.9)],
    },
    "nt-memory": {  # 三层堆栈（记忆层）
        "paths": [
            "M 12 3.5 L 20.5 8 L 12 12.5 L 3.5 8 Z",
            "M 3.5 12 L 12 16.5 L 20.5 12",
            "M 3.5 16 L 12 20.5 L 20.5 16",
        ],
        "dots": [],
    },
    "nt-world": {  # 星球经纬（世界）
        "paths": [
            "M 4 12 A 8 8 0 1 1 20 12 A 8 8 0 1 1 4 12",
            "M 12 4 A 4 8 0 1 1 12 20 A 4 8 0 1 1 12 4",
            "M 4 12 H 20",
        ],
        "dots": [],
    },
    "nt-act": {  # 闪电（行动 / 自主）
        "paths": [
            "M 13.5 3 L 5.5 13.5 H 11.5 L 10.5 21 L 18.5 10.5 H 12.5 Z",
        ],
        "dots": [],
    },
    "nt-io": {  # 双向传动（进 / 出）
        "paths": [
            "M 4 8.5 H 19",
            "M 15.5 5 L 19 8.5 L 15.5 12",
            "M 20 15.5 H 5",
            "M 8.5 12 L 5 15.5 L 8.5 19",
        ],
        "dots": [],
    },
    "nt-shield": {  # 盾徽 + 核心点（安全）
        "paths": [
            "M 12 3 L 19.5 6 V 12.5 C 19.5 17 16.5 19.8 12 21 "
            "C 7.5 19.8 4.5 17 4.5 12.5 V 6 Z",
        ],
        "dots": [(12, 12, 1.1)],
    },
    # ===== 6 系统 =====
    "e8": {  # 六芒星（六轴）
        "paths": [
            "M 12 3 L 19.8 16.5 L 4.2 16.5 Z",
            "M 12 21 L 4.2 7.5 L 19.8 7.5 Z",
        ],
        "dots": [],
    },
    "gwt": {  # 轨道（全局工作空间广播）+ 轨道节点
        "paths": [
            "M 8.5 12 A 3.5 3.5 0 1 1 15.5 12 A 3.5 3.5 0 1 1 8.5 12",
            # 倾斜椭圆（rx=9 ry=3.5, 旋转 -25°）——用两段对称弧画，避免 transform
            "M 10.52 8.83 A 9 3.5 -25 1 1 13.48 15.17 A 9 3.5 -25 1 1 10.52 8.83",
        ],
        # 节点在轨道右上弧段（参数 t=-40° 处，与椭圆线相交，非端点加厚）
        "dots": [(17.3, 7.05, 1.5)],
    },
    "hcube": {  # 等距立方（HyperCube 晶格）
        "paths": [
            "M 12 3 L 19.8 7.5 L 12 12 L 4.2 7.5 Z",
            "M 4.2 7.5 V 16.5 L 12 21 V 12",
            "M 19.8 7.5 V 16.5 L 12 21",
        ],
        "dots": [],
    },
    "tree": {  # 意识树（分形生长）+ 生长点
        "paths": [
            "M 12 21 V 13.5",
            "M 12 13.5 L 7.5 9",
            "M 12 13.5 L 16.5 9",
            "M 7.5 9 L 4.5 7.5",
            "M 16.5 9 L 19.5 7.5",
        ],
        "dots": [(4.5, 7.5, 0.8), (19.5, 7.5, 0.8)],
    },
    "kb": {  # 典籍（知识库）
        "paths": [
            "M 7 3.5 H 19 A 1.5 1.5 0 0 1 20.5 5 V 19 A 1.5 1.5 0 0 1 19 20.5 H 7",
            "M 7 3.5 C 4.8 5.5 4.8 18.5 7 20.5",
        ],
        "dots": [],
    },
    "seal": {  # 双节点管线（SEAL 管线）+ 流向箭头
        "paths": [
            "M 3.5 12 A 3 3 0 1 1 9.5 12 A 3 3 0 1 1 3.5 12",
            "M 14.5 12 A 3 3 0 1 1 20.5 12 A 3 3 0 1 1 14.5 12",
            "M 9.5 12 H 13.6",
            "M 11.6 9.9 L 13.7 12 L 11.6 14.1",
        ],
        "dots": [],
    },
}


# ---------------------------------------------------------------- SVG 生成

def build_svg(paths, dots, label="icon"):
    body = "\n".join('    <path d="%s"/>' % d for d in paths)
    dot_lines = "\n".join(
        '    <circle cx="%s" cy="%s" r="%s" fill="%s" stroke="none"/>'
        % (cx, cy, r, GOLD_MID) for (cx, cy, r) in dots)
    if dot_lines:
        body = body + "\n" + dot_lines
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" '
        'width="24" height="24" role="img" aria-label="%s">\n'
        '  <defs>\n'
        '    <linearGradient id="gold" gradientUnits="userSpaceOnUse" '
        'x1="0" y1="0" x2="0" y2="24">\n'
        '      <stop offset="0%%" stop-color="%s"/>\n'
        '      <stop offset="55%%" stop-color="%s"/>\n'
        '      <stop offset="100%%" stop-color="%s"/>\n'
        '    </linearGradient>\n'
        '  </defs>\n'
        '  <g fill="none" stroke="url(#gold)" stroke-width="1.6" '
        'stroke-linecap="round" stroke-linejoin="round">\n'
        '%s\n'
        '  </g>\n'
        '</svg>\n'
        % (label, GOLD_LIGHT, GOLD_MID, GOLD_DEEP, body)
    )


# ---------------------------------------------------------------- 校验器
# 判据两级：
#   L1 静态：SVG 文本级 —— 规范标记齐备 + 全部坐标在 live 区 [1.5, 22.5]。
#      （path 命令参数个数表与解析逻辑取自同仓 plugins/scripts/ops/nt_symbols.py：
#        A 命令的 rx/ry/rot/large/sweep 五个参数不参与 live 区判定。）
#   L2 渲染：48px 栅格化后，最外 1px 环必须全透明 —— 直接抓"真实裁切"。
#      为什么是 48px：笔画中心 1.5 → 墨迹外缘 0.7 单元 = 1.4px（@48px 2px/单元），
#      恰好不触环；若坐标 ≤ ~1.2 单元则墨迹落进环内 ⇒ 见红。@16/24px 下
#      live 区边缘会有合法的半像素羽化，故不用它们做环判。

LIVE = (1.5, 22.5)
SPEC_MARKERS = (
    'stroke-width="1.6"', 'stroke-linecap="round"', 'stroke-linejoin="round"',
    "userSpaceOnUse", GOLD_LIGHT, GOLD_MID, GOLD_DEEP,
)

_PATH_ARITY = {"M": 2, "L": 2, "T": 2, "H": 1, "V": 1,
               "C": 6, "S": 4, "Q": 4, "A": 7, "Z": 0}
_ARC_SKIP = frozenset((0, 1, 2, 3, 4))  # A: rx ry rot large sweep 不判 live
_TOK_RE = re.compile(r"[A-Za-z]|-?\d*\.?\d+")
_CIRCLE_RE = re.compile(
    r'<circle\s+cx="(-?[\d.]+)"\s+cy="(-?[\d.]+)"\s+r="(-?[\d.]+)"')
_PATH_D_RE = re.compile(r'<path d="([^"]+)"')


def _in_live(v):
    return LIVE[0] <= v <= LIVE[1]


def spec_fail(svg_text):
    """规范标记缺失 → 返回缺失列表（空 = 过）。"""
    return [m for m in SPEC_MARKERS if m not in svg_text]


def bounds_fail(svg_text):
    """静态越界 → 返回违规描述列表（空 = 过）。"""
    out = []
    for d in _PATH_D_RE.findall(svg_text):
        toks = _TOK_RE.findall(d)
        i, cur = 0, None
        while i < len(toks):
            t = toks[i]
            if t.isalpha():
                cur = t.upper()
                i += 1
            elif cur is None:
                out.append("path 以数字开头（缺 moveto）：%s" % d)
                break
            if cur not in _PATH_ARITY:
                out.append("非法指令 %s" % cur)
                break
            n = _PATH_ARITY[cur]
            if n == 0:
                continue
            params = []
            while len(params) < n and i < len(toks) and not toks[i].isalpha():
                params.append(toks[i])
                i += 1
            if len(params) < n:
                out.append("命令 %s 参数不足（要 %d 得 %d）" % (cur, n, len(params)))
                break
            for k, p in enumerate(params):
                if cur == "A" and k in _ARC_SKIP:
                    continue
                v = float(p)
                if not _in_live(v):
                    out.append("命令 %s 参数 %s 越出 live %s" % (cur, p, LIVE))
    for m in _CIRCLE_RE.finditer(svg_text):
        cx, cy, r = (float(m.group(1)), float(m.group(2)), float(m.group(3)))
        if cx - r < LIVE[0] or cx + r > LIVE[1] or cy - r < LIVE[0] or cy + r > LIVE[1]:
            out.append("圆外缘越出 live（cx=%s cy=%s r=%s）" % (cx, cy, r))
    return out


def edge_ink_fail(png_path, size, ring=1, alpha_min=8):
    """渲染级裁切判据：最外 ring 像素环必须全透明。返回 True=见红。"""
    from PIL import Image
    img = Image.open(png_path).convert("RGBA")
    if img.size != (size, size):
        return True
    a = img.getchannel("A")
    bands = [
        a.crop((0, 0, size, ring)),
        a.crop((0, size - ring, size, size)),
        a.crop((0, 0, ring, size)),
        a.crop((size - ring, 0, size, size)),
    ]
    for band in bands:
        if band.getextrema()[1] > alpha_min:  # 环上出现可见墨迹 ⇒ 被裁
            return True
    return False


def visible_px(png_path, size):
    """有效像素数（alpha>8）；尺寸不符返回 -1。"""
    from PIL import Image
    img = Image.open(png_path).convert("RGBA")
    if img.size != (size, size):
        return -1
    return sum(img.getchannel("A").histogram()[9:])


def png_header_ok(png_path, size):
    with open(png_path, "rb") as f:
        head = f.read(33)
    if len(head) < 33 or head[:8] != b"\x89PNG\r\n\x1a\n" or head[12:16] != b"IHDR":
        return False
    w, h = struct.unpack(">II", head[16:24])
    return (w, h) == (size, size)


# ---------------------------------------------------------------- 渲染

def render_all():
    os.makedirs(SVG_DIR, exist_ok=True)
    import cairosvg
    from PIL import Image, ImageDraw, ImageFont

    for name, spec in ICONS.items():
        with open(os.path.join(SVG_DIR, name + ".svg"), "w", encoding="utf-8") as f:
            f.write(build_svg(spec["paths"], spec["dots"], name))
    print("  OK svg/ x %d" % len(ICONS))

    for name in ICONS:
        src = os.path.join(SVG_DIR, name + ".svg")
        for size in SIZES:
            d = os.path.join(PNG_DIR, str(size))
            os.makedirs(d, exist_ok=True)
            cairosvg.svg2png(url=src, write_to=os.path.join(d, name + ".png"),
                             output_width=size, output_height=size)
    print("  OK png/ x %d sizes" % len(SIZES))

    # 接触表：大图(150px) + 实尺寸 16/24/32 条 + 标签
    cols, cell_w, cell_h, pad = 5, 252, 248, 16
    rows = -(-len(ICONS) // cols)
    sw = pad * (cols + 1) + cols * cell_w
    sh = 64 + pad + rows * cell_h + pad
    sheet = Image.new("RGBA", (sw, sh), (252, 250, 243, 255))
    dr = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/System/Library/Fonts/PingFang.ttc", 15)
        font_s = ImageFont.truetype("/System/Library/Fonts/PingFang.ttc", 12)
    except Exception:
        font = ImageFont.load_default()
        font_s = font
    dr.text((pad + 8, 14), "Neotrix unified icon set (domains + system)", font=font, fill=INK)
    dr.text((pad + 8, 36), "24x24 grid | 1.6px hairline | round | gold token | live area 1.5-22.5",
            font=font_s, fill=MUTED)

    for i, name in enumerate(ICONS):
        cx = pad + (i % cols) * (cell_w + pad)
        cy = 64 + pad + (i // cols) * cell_h
        dr.rounded_rectangle((cx, cy, cx + cell_w, cy + cell_h),
                             radius=12, outline=(58, 51, 36, 40), width=1)
        big = Image.open(os.path.join(PNG_DIR, "256", name + ".png")).convert("RGBA")
        big.thumbnail((150, 150), Image.LANCZOS)
        sheet.paste(big, (cx + (cell_w - big.width) // 2, cy + 12), big)
        # 实尺寸条：16 / 24 / 32，围绕中心线 y=cy+196 垂直居中
        strip_w = 16 + 24 + 32 + 2 * 10
        sx = cx + (cell_w - strip_w) // 2
        for size in (16, 24, 32):
            im = Image.open(os.path.join(PNG_DIR, str(size), name + ".png")).convert("RGBA")
            sheet.paste(im, (sx, cy + 196 - size // 2), im)
            sx += size + 10
        label = name + ("  (domain)" if name.startswith("nt-") else "  (system)")
        dr.text((cx + (cell_w - dr.textlength(label, font=font_s)) // 2, cy + 222),
                label, font=font_s, fill=MUTED)

    out = os.path.join(OUT, "preview-contact-sheet.png")
    sheet.convert("RGB").save(out)
    print("  OK preview-contact-sheet.png")


# ---------------------------------------------------------------- selftest

def selftest():
    """活态 + 死态夹具（新门必须先证明会失败；报 PASS 比报东西更危险）。

    活态：13 图标 —— SVG 规范标记齐 + 静态边界 + 48px 渲染环 + 全尺寸 PNG 有效像素。
    死态 A：越界几何（x=0.2）—— 静态边界必须红 + 48px 渲染环必须红。
    死态 B：缺渐变标记 —— 规范检查必须红。
    """
    fails = []
    import cairosvg
    import tempfile

    # ---- 活态 ----
    for name, spec in ICONS.items():
        svg = build_svg(spec["paths"], spec["dots"], name)
        miss = spec_fail(svg)
        if miss:
            fails.append("[live] %s 规范标记缺 %s" % (name, miss))
        oob = bounds_fail(svg)
        if oob:
            fails.append("[live] %s 静态越界 %s" % (name, oob[:2]))
        for size in SIZES:
            p = os.path.join(PNG_DIR, str(size), name + ".png")
            if not png_header_ok(p, size):
                fails.append("[live] %s@%d PNG 头/尺寸错" % (name, size))
                continue
            n = visible_px(p, size)
            if n < 8:
                fails.append("[live] %s@%d 有效像素 %d" % (name, size, n))
        p48 = os.path.join(PNG_DIR, "48", name + ".png")
        if edge_ink_fail(p48, 48):
            fails.append("[live] %s@48 触边（被裁）" % name)

    # ---- 死态 A：越界必须被抓（静态 + 渲染双通道）----
    bad = build_svg(["M 0.2 12 L 12 20"], [], "dead-oob")
    if not bounds_fail(bad):
        fails.append("[dead-A] 越界 x=0.2 未被静态边界判红（判据失效）")
    with tempfile.TemporaryDirectory() as td:
        p = os.path.join(td, "dead.png")
        cairosvg.svg2png(bytestring=bad.encode(), write_to=p,
                         output_width=48, output_height=48)
        if not edge_ink_fail(p, 48):
            fails.append("[dead-A] 越界 x=0.2 未被 48px 渲染环判红（判据失效）")

    # ---- 死态 B：缺渐变标记必须红 ----
    no_grad = build_svg([], [], "dead-nograd").replace("userSpaceOnUse", "objectBoundingBox")
    if not spec_fail(no_grad):
        fails.append("[dead-B] 缺 userSpaceOnUse 未被规范检查判红（判据失效）")

    # ---- 死态 C：空白（无任何笔画/点）必须被有效像素判红 ----
    blank = build_svg([], [], "dead-blank")
    with tempfile.TemporaryDirectory() as td:
        p = os.path.join(td, "blank.png")
        cairosvg.svg2png(bytestring=blank.encode(), write_to=p,
                         output_width=24, output_height=24)
        if visible_px(p, 24) >= 8:
            fails.append("[dead-C] 空白 SVG 未被有效像素判红（判据失效）")

    if fails:
        for f in fails:
            print("SELFTEST FAIL: %s" % f)
        return 1
    print("selftest ok: 13 活态（规范+边界+渲染环+全尺寸像素）"
          " + 3 死态（越界双通道 / 缺渐变 / 空白）")
    return 0


def check_only():
    """只校验（不重渲染）：对已落盘 SVG + PNG 跑同一套判据。"""
    fails = []
    for name, spec in ICONS.items():
        sp = os.path.join(SVG_DIR, name + ".svg")
        if not os.path.exists(sp):
            fails.append("%s 缺 SVG" % name)
            continue
        with open(sp, encoding="utf-8") as f:
            svg = f.read()
        # 落盘 SVG 必须与内存定义一致（防手改漂移）
        if svg != build_svg(spec["paths"], spec["dots"], name):
            fails.append("%s SVG 与定义不一致（漂移）" % name)
        fails += ["%s %s" % (name, m) for m in spec_fail(svg)]
        fails += ["%s %s" % (name, m) for m in bounds_fail(svg)]
        for size in SIZES:
            p = os.path.join(PNG_DIR, str(size), name + ".png")
            if not (os.path.exists(p) and png_header_ok(p, size) and visible_px(p, size) >= 8):
                fails.append("%s@%d PNG 缺失/无效" % (name, size))
        if edge_ink_fail(os.path.join(PNG_DIR, "48", name + ".png"), 48):
            fails.append("%s@48 触边（被裁）" % name)
    if fails:
        print("CHECK FAIL: %d" % len(fails))
        for f in fails[:20]:
            print("  " + f)
        return 1
    print("CHECK PASS: %d icons x %d sizes" % (len(ICONS), len(SIZES)))
    return 0


def main():
    if "--selftest" in sys.argv:
        return selftest()
    if "--check" in sys.argv:
        return check_only()
    render_all()
    return selftest()


if __name__ == "__main__":
    sys.exit(main())
