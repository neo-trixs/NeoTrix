#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "pillow",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：与 nt_iconset.py 同律，依赖声明内联。
"""nt_appicon_android —— 单主稿 → 整套 Android 自适应启动图标（res/mipmap-*）。

吸收来源与边界（记录不撒谎；吸收记录 ABSORPTION-USER-BATCH-10-2026-10-19.md）：
  kuafuai/andee `tools/make_launcher_icon.py`（Apache-2.0 **+ 附加条款**，
  其 A.1(d) 禁止「装入你出售的产品」；A.3 商标不授权）。
  ⇒ 本实现为**技法级干净室重写，未复制其任何代码**。吸收的工程经验：
  ① 全层同一次变换（各层各缩会让单色层与前景差 1px）；② 外接圆定尺 +
  最小化「到画布中心最大距离」的整体下移；③ 传统光栅（48dp）独立构建，
  不从自适应画布缩下来；④ monochrome 主题层；⑤ 预乘 alpha 缩放防暗边。
  几何规范本身（108dp 画布 / 72dp 可见区 / 48dp 传统图 / 五档密度）为
  Android 平台公开文档。与 andee 的差异：本仓产物用 PNG（仓库先例），
  XML 目录用标准 `mipmap-anydpi-v26`。

产物（--out <res 目录>）：
  mipmap-{m,h,x,xx,xxx}hdpi/
    ic_launcher_foreground.png   自适应前景（主体，透明底）
    ic_launcher_background.png   自适应背景（--bg 纯色 或 --bg-src 图板）
    ic_launcher_monochrome.png   主题图标层（黑=实体、透明=镂空）
    ic_launcher.png              传统光栅（48dp 合成图，独立构建）
    ic_launcher_round.png        传统光栅圆形版
  mipmap-anydpi-v26/ic_launcher.xml + ic_launcher_round.xml

用法:
  python3 nt_appicon_android.py --src layer-subject.png --bg-src layer-bg.png --out res/
  python3 nt_appicon_android.py --src mark.svg --bg 1B1B1F --out /tmp/res --preview /tmp/p.png
  python3 nt_appicon_android.py --selftest
  python3 nt_appicon_android.py --check res/
"""
from __future__ import annotations

import argparse
import math
import os
import subprocess
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageMath

DENSITIES = [("mdpi", 1.0), ("hdpi", 1.5), ("xhdpi", 2.0), ("xxhdpi", 3.0), ("xxxhdpi", 4.0)]
ADAPTIVE_DP = 108.0
LEGACY_DP = 48.0
VISIBLE = 72.0 / 108.0        # 系统保证可见的中央比例（外圈 18dp 可能被遮）
CONTENT = 0.86                # 主体外接圆半径 / 可见圆半径（andee 实测基准）
LEGACY_CONTENT = 0.90         # 主体外接圆半径 / 传统方图半边长
GRID = 256                    # 几何量算网格（源图缩到此尺寸扫描）
ALPHA_MIN = 8                 # 内容判定阈值
SHARPEN = 40                  # 只锐化 RGB 的百分比；0 = 关
ANYD = "mipmap-anydpi-v26"

XML = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@mipmap/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
    <monochrome android:drawable="@mipmap/ic_launcher_monochrome" />
</adaptive-icon>
"""


# ---------------------------------------------------------------- 基础件
def parse_rgb(s: str) -> tuple:
    s = s.lstrip("#")
    if len(s) != 6:
        raise SystemExit(f"--bg 需要 RRGGBB，收到 {s!r}")
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


def resize_rgba(im: Image.Image, size: int) -> Image.Image:
    """RGBA 缩放（预乘 LANCZOS）：透明像素的 RGB 不渗进半透明边缘（防暗边）。

    预乘 → 缩放 → 反预乘；纯 PIL（ImageChops/ImageMath），零 numpy。
    """
    im = im.convert("RGBA")
    r, g, b, a = im.split()
    pm = Image.merge("RGBA", (ImageChops.multiply(r, a),
                              ImageChops.multiply(g, a),
                              ImageChops.multiply(b, a), a))
    r2, g2, b2, a2 = pm.resize((size, size), Image.LANCZOS).split()
    # Pillow ≥12 移除了 ImageMath.eval；unsafe_eval 为现行逃生口（含 max 内置）。
    return Image.merge("RGBA", (
        ImageMath.unsafe_eval("convert((a * 255) / max(b, 1), 'L')", a=r2, b=a2),
        ImageMath.unsafe_eval("convert((a * 255) / max(b, 1), 'L')", a=g2, b=a2),
        ImageMath.unsafe_eval("convert((a * 255) / max(b, 1), 'L')", a=b2, b=a2),
        a2))


def sharpen_rgb(im: Image.Image, percent: int) -> Image.Image:
    """只锐化 RGB，不碰 alpha（碰 alpha 会把剪影弄毛）。"""
    r, g, b, a = im.split()
    rgb = Image.merge("RGB", (r, g, b)).filter(
        ImageFilter.UnsharpMask(radius=1.0, percent=percent, threshold=0))
    r2, g2, b2 = rgb.split()
    return Image.merge("RGBA", (r2, g2, b2, a))


def blit(dst: Image.Image, src: Image.Image, ox: int, oy: int) -> None:
    """贴图，负坐标也正确裁剪。全部层必须走这一个函数（同一次变换）。"""
    dw, dh = dst.size
    sw, sh = src.size
    x0, y0 = max(0, ox), max(0, oy)
    x1, y1 = min(dw, ox + sw), min(dh, oy + sh)
    if x1 <= x0 or y1 <= y0:
        return
    patch = src.crop((x0 - ox, y0 - oy, x1 - ox, y1 - oy))
    dst.paste(patch, (x0, y0), patch if patch.mode == "RGBA" else None)


def circ_mask(n: int, ss: int = 4) -> Image.Image:
    """圆形 alpha 遮罩（4 倍超采样再降采样——ImageDraw 没有抗锯齿）。"""
    big = n * ss
    m = Image.new("L", (big, big), 0)
    ImageDraw.Draw(m).ellipse([0, 0, big - 1, big - 1], fill=255)
    return m.resize((n, n), Image.LANCZOS)


# ---------------------------------------------------------------- 几何
def content_circle(mask: Image.Image):
    """mask(L) → (r, dy)：内容外接圆半径 + 整体下移量（源/网格像素，+向下）。

    在 DOWN 方向扫描 dy 使「到画布中心的最大距离」最小（行极值上精确：
    固定 y 时距离对 |x−cx| 单调，故逐行的 xmin/xmax 即该行最大距离）。
    """
    w, h = mask.size
    px = mask.load()
    rows = []
    for y in range(h):
        lo, hi = -1, -1
        for x in range(w):
            if px[x, y] >= ALPHA_MIN:
                if lo < 0:
                    lo = x
                hi = x
        if lo >= 0:
            rows.append((y, lo, hi))
    if not rows:
        raise SystemExit("源图内容为空（全透明）—— 没有可制作图标的主体")
    ccx, ccy = (w - 1) / 2.0, (h - 1) / 2.0
    best = None
    for dy in range(-h // 8, h // 4 + 1):
        m2 = 0.0
        for (y, lo, hi) in rows:
            yy = y + dy - ccy
            yy2 = yy * yy
            dlo = (lo - ccx) ** 2 + yy2
            dhi = (hi - ccx) ** 2 + yy2
            d = dlo if dlo > dhi else dhi
            if d > m2:
                m2 = d
        if best is None or m2 < best[0]:
            best = (m2, dy)
    return math.sqrt(best[0]), float(best[1])


# ---------------------------------------------------------------- 主流程
def render_source(src: str, size: int) -> Image.Image:
    """源图 → RGBA。SVG 走 cairosvg 子进程；PNG 用原生尺寸（不放大）。"""
    if src.lower().endswith(".svg"):
        tmp = f"/tmp/nt_appicon_{os.getpid()}.png"
        for exe in ("cairosvg", "/opt/homebrew/bin/cairosvg"):
            try:
                subprocess.run([exe, src, "-o", tmp, "-W", str(size), "-H", str(size)],
                               check=True)
                break
            except FileNotFoundError:
                continue
        else:
            raise SystemExit("--src 是 SVG 时需要 cairosvg（PNG 输入不需要）")
        im = Image.open(tmp).convert("RGBA")
        os.unlink(tmp)
        return im
    im = Image.open(src).convert("RGBA")
    if im.width != im.height:
        print(f"⚠ 源图非正方 {im.size}，按画布中心摆放（可能偏移）")
    return im


def build(src_img: Image.Image, bg_color: tuple, bg_img: Image.Image,
          out: str, content: float, sharpen: int) -> None:
    W, H = src_img.size
    g = min(GRID, W, H)
    mask = src_img.getchannel("A").resize((g, g), Image.BOX)
    r_g, dy_g = content_circle(mask)
    k = W / g
    r_src, dy_src = r_g * k, dy_g * k
    if r_src < 4:
        raise SystemExit(f"主体过小（外接圆半径 {r_src:.1f}px）——检查源图 alpha")
    ccx, ccy = (W - 1) / 2.0, (H - 1) / 2.0
    print(f"主体 {W}×{H}  外接圆半径 {r_src:.1f}px  下移 {dy_src:+.1f}px")

    alpha = src_img.getchannel("A")
    black = Image.new("L", src_img.size, 0)
    mono_src = Image.merge("RGBA", (black, black, black, alpha))

    total = 0
    for name, dpi in DENSITIES:
        outdir = os.path.join(out, f"mipmap-{name}")
        os.makedirs(outdir, exist_ok=True)
        cvs = int(round(ADAPTIVE_DP * dpi))
        lgs = int(round(LEGACY_DP * dpi))

        # ---- 自适应三层：同一次变换（同一 scale、同一组整数 offset） ----
        vis_r = cvs * VISIBLE / 2.0
        scale = vis_r * content / r_src
        n = max(8, int(round(W * scale)))
        off_x = int(round(cvs / 2.0 - ccx * scale))
        off_y = int(round(cvs / 2.0 - ccy * scale + dy_src * scale))

        fg = Image.new("RGBA", (cvs, cvs), (0, 0, 0, 0))
        blit(fg, resize_rgba(src_img, n), off_x, off_y)
        if sharpen:
            fg = sharpen_rgb(fg, sharpen)
        fg.save(os.path.join(outdir, "ic_launcher_foreground.png"))

        bgc = Image.new("RGB", (cvs, cvs), bg_color)
        if bg_img is not None:
            blit(bgc, bg_img.resize((n, n), Image.LANCZOS), off_x, off_y)
        bgc.save(os.path.join(outdir, "ic_launcher_background.png"))

        mono = Image.new("RGBA", (cvs, cvs), (0, 0, 0, 0))
        blit(mono, resize_rgba(mono_src, n), off_x, off_y)
        mono.save(os.path.join(outdir, "ic_launcher_monochrome.png"))

        # ---- 传统光栅：独立构建（不从自适应画布缩下来） ----
        lscale = (lgs / 2.0) * LEGACY_CONTENT * content / r_src
        ln = max(8, int(round(W * lscale)))
        lx = int(round(lgs / 2.0 - ccx * lscale))
        ly = int(round(lgs / 2.0 - ccy * lscale + dy_src * lscale))
        flat = Image.new("RGB", (lgs, lgs), bg_color)
        if bg_img is not None:
            blit(flat, bg_img.resize((ln, ln), Image.LANCZOS), lx, ly)
        lc = Image.new("RGBA", (lgs, lgs), (0, 0, 0, 0))
        blit(lc, resize_rgba(src_img, ln), lx, ly)
        if sharpen:
            lc = sharpen_rgb(lc, sharpen)
        flat.paste(lc, (0, 0), lc)
        flat.save(os.path.join(outdir, "ic_launcher.png"))
        rnd = Image.new("RGBA", (lgs, lgs), (0, 0, 0, 0))
        rnd.paste(flat, (0, 0), circ_mask(lgs))
        rnd.save(os.path.join(outdir, "ic_launcher_round.png"))

        total += sum(os.path.getsize(os.path.join(outdir, f)) for f in (
            "ic_launcher.png", "ic_launcher_round.png", "ic_launcher_foreground.png",
            "ic_launcher_background.png", "ic_launcher_monochrome.png"))
        print(f"  {name:7s} 画布 {cvs:3d} 传统 {lgs:3d}  主体外接圆 {r_src * scale:5.1f}px / 可见 {vis_r:.0f}px")

    for f in ("ic_launcher.xml", "ic_launcher_round.xml"):
        p = os.path.join(out, ANYD, f)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as fh:
            fh.write(XML)
    print(f"✓ {out}：{5 * len(DENSITIES)} PNG + 2 XML，共 {total / 1024:.0f}KB")


# ---------------------------------------------------------------- 预览
def make_preview(res: str, out_png: str, density: str = "xxxhdpi") -> None:
    """真实像素尺寸接触表（非放大看）：自适应真尺寸 / 两遮罩 / 传统 / 单色。"""
    SIZES = [192, 144, 96, 72, 48]
    ZOOM, PAD, CHECKER = 6, 18, 8

    def checkerboard(w, h):
        img = Image.new("RGB", (w, h), (58, 58, 64))
        d = ImageDraw.Draw(img)
        for yy in range(0, h, CHECKER):
            for xx in range(0, w, CHECKER):
                if ((xx // CHECKER) + (yy // CHECKER)) % 2:
                    d.rectangle([xx, yy, xx + CHECKER - 1, yy + CHECKER - 1], fill=(78, 78, 86))
        return img

    def mask_for(kind, size, ss=4):
        big = size * ss
        m = Image.new("L", (big, big), 0)
        d = ImageDraw.Draw(m)
        if kind == "circle":
            d.ellipse([0, 0, big - 1, big - 1], fill=255)
        else:
            d.rounded_rectangle([0, 0, big - 1, big - 1], radius=int(big * 0.22), fill=255)
        return m.resize((size, size), Image.LANCZOS)

    def adaptive_slot(size):
        # 系统把画布中央 72/108 铺满图标位（不是整幅缩），外围裁掉
        fg = Image.open(os.path.join(res, f"mipmap-{density}", "ic_launcher_foreground.png")).convert("RGBA")
        bg = Image.open(os.path.join(res, f"mipmap-{density}", "ic_launcher_background.png")).convert("RGBA")
        full = bg.copy()
        full.alpha_composite(fg)
        big = max(1, int(round(size * 108.0 / 72.0)))
        s = full.resize((big, big), Image.LANCZOS)
        c = big // 2
        return s.crop((c - size // 2, c - size // 2, c + size // 2, c + size // 2))

    def legacy_tile(size):
        im = Image.open(os.path.join(res, f"mipmap-{density}", "ic_launcher.png")).convert("RGBA")
        return im.resize((size, size), Image.LANCZOS)

    def mono_tile(size):
        # 语义「黑=实体」，深色底上涂亮才可见
        im = Image.open(os.path.join(res, f"mipmap-{density}", "ic_launcher_monochrome.png")).convert("RGBA")
        light = Image.new("L", im.size, 235)
        return Image.merge("RGBA", (light, light, light, im.getchannel("A"))).resize(
            (size, size), Image.LANCZOS)

    def tile(lab, size):
        if lab.startswith("adaptive"):
            return adaptive_slot(size)
        if lab.startswith("mask"):
            t = adaptive_slot(size)
            t.putalpha(mask_for("circle" if "circle" in lab else "squircle", size))
            return t
        if lab.startswith("legacy"):
            return legacy_tile(size)
        return mono_tile(size)

    labels = ["adaptive (crop center 72/108)", "mask: circle", "mask: squircle",
              "legacy 48dp (composited)", "monochrome (tinted light)"]
    row_h = 192 + 46
    W = PAD + sum(s + PAD for s in SIZES) + 30 + 48 * ZOOM + PAD
    H = PAD + row_h * len(labels) + PAD
    canvas = checkerboard(W, H)
    d = ImageDraw.Draw(canvas)
    y = PAD
    for lab in labels:
        d.text((PAD, y - 16), lab, fill=(240, 240, 245))
        x = PAD
        for sz in SIZES:
            base = Image.new("RGBA", (192, 192), (0, 0, 0, 0))
            base.alpha_composite(tile(lab, sz), (0, 0))
            canvas.paste(base, (x, y), base)
            d.rectangle([x, y, x + 191, y + 191], outline=(96, 96, 106))
            d.text((x, y + 198), f"{sz}px", fill=(200, 200, 210))
            x += sz + PAD
        x += 30
        z = tile(lab, 48).resize((48 * ZOOM, 48 * ZOOM), Image.NEAREST)
        canvas.paste(z, (x, y), z)
        d.text((x, y + 198), f"48px x{ZOOM} nearest", fill=(200, 200, 210))
        y += row_h
    canvas.save(out_png)
    print(f"预览 -> {out_png}  ({canvas.size[0]}×{canvas.size[1]})")


# ---------------------------------------------------------------- 校验
def check(res: str) -> int:
    """落盘物一致性：25 张 PNG 尺寸链 + 2 份 XML 引用面。"""
    problems = []
    for name, dpi in DENSITIES:
        cvs = int(round(ADAPTIVE_DP * dpi))
        lgs = int(round(LEGACY_DP * dpi))
        for f, want in (("ic_launcher_foreground.png", cvs),
                        ("ic_launcher_background.png", cvs),
                        ("ic_launcher_monochrome.png", cvs),
                        ("ic_launcher.png", lgs),
                        ("ic_launcher_round.png", lgs)):
            p = os.path.join(res, f"mipmap-{name}", f)
            if not os.path.exists(p):
                problems.append(f"缺 {p}")
                continue
            if Image.open(p).size != (want, want):
                problems.append(f"{p} 尺寸 {Image.open(p).size} ≠ {want}×{want}")
    for f in ("ic_launcher.xml", "ic_launcher_round.xml"):
        p = os.path.join(res, ANYD, f)
        if not os.path.exists(p):
            problems.append(f"缺 {p}")
            continue
        t = open(p).read()
        for ref in ("@mipmap/ic_launcher_background", "@mipmap/ic_launcher_foreground",
                    "@mipmap/ic_launcher_monochrome"):
            if ref not in t:
                problems.append(f"{p} 缺 {ref}")
    if problems:
        for p in problems:
            print("✗", p)
        return 1
    print(f"✓ check ok：{res}（25 PNG 尺寸链 + 2 XML 引用）")
    return 0


# ---------------------------------------------------------------- 自测
def selftest() -> None:
    # 1) 密度链数学（andee 实测锚点：108/48/432/192）
    assert int(round(ADAPTIVE_DP * 1.0)) == 108
    assert int(round(LEGACY_DP * 1.0)) == 48
    assert int(round(ADAPTIVE_DP * 4.0)) == 432
    assert int(round(LEGACY_DP * 4.0)) == 192
    assert abs(VISIBLE - 72.0 / 108.0) < 1e-12
    # 2) 外接圆：合成掩膜真值表
    m = Image.new("L", (64, 64), 0)
    ImageDraw.Draw(m).ellipse([4, 4, 59, 59], fill=255)
    r, dy = content_circle(m)
    assert 27.0 < r < 29.0, r
    assert abs(dy) <= 2, dy
    m2 = Image.new("L", (64, 64), 0)          # 上重下轻 → 下移为正
    ImageDraw.Draw(m2).rectangle([24, 2, 39, 20], fill=255)
    _, dy2 = content_circle(m2)
    assert dy2 > 0, dy2
    try:                                       # 空掩膜：死态必须报错
        content_circle(Image.new("L", (16, 16), 0))
    except SystemExit:
        pass
    else:
        raise AssertionError("空掩膜未拒绝（死态应报错）")
    # 3) 预乘缩放：防暗边（去预乘 ⇒ 本断言见红）
    src = Image.new("RGBA", (128, 128), (0, 0, 0, 0))
    ImageDraw.Draw(src).ellipse([16, 16, 111, 111], fill=(255, 255, 255, 255))
    small = resize_rgba(src, 32)
    assert small.getpixel((0, 0))[3] == 0, small.getpixel((0, 0))
    px = small.load()
    edge = [px[x, y] for y in range(32) for x in range(32) if 10 < px[x, y][3] < 245]
    assert edge, "夹具构造失败：应有半透明边缘像素"
    mn = min(min(p[0], p[1], p[2]) for p in edge)
    assert mn >= 235, f"出现暗边：边缘最小通道 {mn}"
    # 4) XML 三引用
    assert XML.count("@mipmap/") == 3
    print("selftest ok: 密度链 + 外接圆真值表(活/死) + 预乘防暗边 + XML 三引用")


# ---------------------------------------------------------------- CLI
def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true", help="L2 自测（ADR 接缝契约）")
    ap.add_argument("--check", metavar="RES", default="", help="校验既有产物")
    ap.add_argument("--src", default="", help="主体源（PNG 带 alpha / SVG）")
    ap.add_argument("--bg-src", default="", help="背景图板（PNG；与 --bg 二选一）")
    ap.add_argument("--bg", default="F3EDE3", help="背景纯色 RRGGBB（默认 surface2）")
    ap.add_argument("--out", default="", help="Android res 目录（写 mipmap-*）")
    ap.add_argument("--content", type=float, default=1.0, help="主体大小因子")
    ap.add_argument("--sharpen", type=int, default=SHARPEN, help="RGB 锐化百分比（0=关）")
    ap.add_argument("--render-size", type=int, default=1024, help="SVG 光栅化工作尺寸")
    ap.add_argument("--preview", default="", help="另存接触表预览 PNG")
    args = ap.parse_args()
    if args.selftest:
        selftest()
        return 0
    if args.check:
        return check(args.check)
    if not args.src:
        ap.error("--src 必填（或 --selftest / --check）")
    if not args.out:
        ap.error("--out 必填")
    src_img = render_source(args.src, args.render_size)
    bg_img = Image.open(args.bg_src).convert("RGB") if args.bg_src else None
    build(src_img, parse_rgb(args.bg), bg_img, args.out, args.content, args.sharpen)
    if args.preview:
        make_preview(args.out, args.preview)
    return 0


if __name__ == "__main__":
    sys.exit(main())
