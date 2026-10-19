#!/usr/bin/env python3
"""neotrix-app 1024 主稿 v2 — macOS 27 / Liquid Glass 世代应用图标。

对标与规范（2026-10-18）：
 · 对标产品（rakazo desktop icon）：**单一主体占满画面** + 干净背景 + 明确光照。
   v1 螺旋跨度 520/896、四角祥云 + 强虚线圈；v2 螺旋 640/1024、去祥云、
   虚线圈弱化 ⇒ 16/32px 小尺寸下主体仍可辨。
 · mac 最新风格（macOS 26+ Icon Composer 世代）：
   - 全出血 squircle（内容 = 整幅画布；圆角 22.37% 烘焙，无外部留白）；
   - 外部**不烘焙投影**（系统呈现深度，烘焙投影是 Big Sur 世代的旧法）；
   - 顶部光 + 边缘内亮线（顶）/ 内暗线（底）= 玻璃厚度。
 · 品牌延续（spiral v1 原稿/产物一律不动）：对角金→珊瑚→紫 stops、
   白螺旋 + 珊瑚 tape 刻度、SUPER 椭圆 n=4.8。

单一主稿 master-1024.png；iconset/icns 派生见 make_iconset.sh。

跨平台层导出（Android 自适应图标的输入，见 `android/README.md`）：

  python3 draw_app_icon.py --dump-layers <dir>   # layer-bg.png + layer-subject.png
"""
from __future__ import annotations

import math
import os
import sys

from PIL import Image, ImageDraw

OUT = os.path.dirname(os.path.abspath(__file__))

S = 1024          # 画布（全出血）
NE = 4.8          # superellipse 指数（Apple squircle 近似）
SPAN = 640.0      # 螺旋跨度 px（v1: 520）
BAND_W = 56       # 螺旋带宽 px（v1: 44）
RING_R = 372      # 虚线圆环半径（螺旋外留白）
TICK = (255, 92, 84, 235)   # 珊瑚 tape 刻度
STOPS = [(0.0, (255, 197, 70)), (0.5, (255, 104, 92)), (1.0, (166, 84, 240))]

# nt-sym-082 紧螺旋（与 spiral v1 / draw_dragons.py 同源 registry.json:794）
SVG_SEGS = [
    ((19, 12), (19, 15.8), (15.8, 19), (12, 19)),
    ((12, 19), (7.5, 19), (4.5, 16), (4.5, 12)),
    ((4.5, 12), (4.5, 8), (7.5, 5), (11, 5)),
    ((11, 5), (14, 5), (16, 7), (16, 9.5)),
    ((16, 9.5), (16, 12), (14, 13.5), (11.5, 13.5)),
    ((11.5, 13.5), (9.5, 13.5), (8, 12.3), (8, 10.8)),
    ((8, 10.8), (8, 9.5), (9, 8.5), (10.2, 8.5)),
]


def _bezier(p0, p1, p2, p3, n=16):
    pts = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        x = u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0]
        y = u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]
        pts.append((x, y))
    return pts


def _lerp3(t, stops):
    if t < 0.5:
        u, a, b = t * 2, stops[0][1], stops[1][1]
    else:
        u, a, b = (t - 0.5) * 2, stops[1][1], stops[2][1]
    return (int(a[0] + (b[0] - a[0]) * u),
            int(a[1] + (b[1] - a[1]) * u),
            int(a[2] + (b[2] - a[2]) * u))


def _se(shrink=0.0, n=NE):
    """superellipse alpha（全幅画布；shrink 为向内缩的 px 数）。"""
    a = Image.new("L", (S, S), 0)
    ap = a.load()
    c = (S - 1) / 2 - shrink
    k = c / (1.6 * n)
    c0 = (S - 1) / 2
    px_row = [abs((x - c0) / c) ** n for x in range(S)]
    for y in range(S):
        dy = abs((y - c0) / c) ** n
        for x in range(S):
            v = px_row[x] + dy
            al = (1.0 - v) * k + 0.5
            ap[x, y] = 0 if al <= 0 else (255 if al >= 1 else int(al * 255))
    return a


def draw_subject(subj: Image.Image) -> None:
    """主体层（虚线圆环 + 白螺旋 + 珊瑚 tape 刻度）画到 subj 上。

    ⚠️ ImageDraw 在 RGBA 上默认**直写像素、不回混** —— 与 v2 主稿既有行为
    一致：alpha<255 的笔触（环 130 / 刻度 235）保留自带 alpha 值。
    """
    scale = SPAN / 14.5
    svg_cx, svg_cy = 11.75, 12.0
    cx, cy = S // 2, S // 2
    sd = ImageDraw.Draw(subj)
    all_pts = []
    for seg in SVG_SEGS:
        all_pts.extend(_bezier(seg[0], seg[1], seg[2], seg[3], n=16))

    def X(px):
        return cx + (px[0] - svg_cx) * scale

    def Y(py):
        return cy + (py[1] - svg_cy) * scale

    # --- 4a. 虚线圆环（弱化为纹理：alpha 130 / width 3，v1 为 200/4） ---
    for a in range(0, 360, 12):
        rad = math.radians(a)
        x0 = cx + (RING_R - 7) * math.cos(rad)
        y0 = cy + (RING_R - 7) * math.sin(rad)
        x1 = cx + (RING_R + 7) * math.cos(rad)
        y1 = cy + (RING_R + 7) * math.sin(rad)
        sd.line([(x0, y0), (x1, y1)], fill=(255, 255, 255, 130), width=3)

    # --- 4b. 白色螺旋主体（大带窄缘） ---
    for i in range(len(all_pts) - 1):
        sd.line([(round(X(all_pts[i])), round(Y(all_pts[i]))),
                 (round(X(all_pts[i + 1])), round(Y(all_pts[i + 1])))],
                fill=(255, 255, 255), width=BAND_W)

    # --- 4c. 珊瑚 tape 刻度（短划微出带缘） ---
    for i in range(0, len(all_pts) - 1, 2):
        dx = all_pts[i + 1][0] - all_pts[i][0]
        dy = all_pts[i + 1][1] - all_pts[i][1]
        _len = max(math.sqrt(dx * dx + dy * dy), 1e-6)
        nx, ny = -dy / _len, dx / _len
        x0, y0 = X(all_pts[i]), Y(all_pts[i])
        L = BAND_W // 2 + 8
        sd.line([(x0 - nx * L, y0 - ny * L), (x0 + nx * L, y0 + ny * L)],
                fill=TICK, width=6)


def draw_master(dump_layers: str | None = None) -> Image.Image:
    # --- 1. 对角渐变（品牌三色，与 v1 同 stops） ---
    chrome = Image.new("RGBA", (S, S))
    cpx = chrome.load()
    for y in range(S):
        for x in range(S):
            t = (x + y) / (2 * (S - 1))
            r, g, b = _lerp3(t, STOPS)
            cpx[x, y] = (r, g, b, 255)

    # --- 2. 顶部柔光（v2 增强：72 vs v1 58 —— Liquid Glass 顶光更明确） ---
    gh = int(S * 0.45)
    for y in range(gh):
        a = int(72 * (1 - y / gh) ** 1.7)
        if a <= 0:
            continue
        for x in range(S):
            pr, pg, pb, _ = cpx[x, y]
            cpx[x, y] = (pr + (255 - pr) * a // 255,
                         pg + (255 - pg) * a // 255,
                         pb + (255 - pb) * a // 255, 255)

    icon_a = _se()

    if dump_layers:
        # 跨平台 BG 板（Android 自适应图层输入）：渐变 + 顶光，**不含**玻璃
        # 边线与 squircle 裁切 —— 那两样是 macOS 形状方言，由系统遮罩呈现。
        os.makedirs(dump_layers, exist_ok=True)
        chrome.save(os.path.join(dump_layers, "layer-bg.png"))

    # --- 3. 边缘内光带（v2：顶亮 + 底暗内线 = 玻璃厚度；v1 只有顶亮） ---
    inner = _se(shrink=3.0 * S / 512)
    ia, na = icon_a.load(), inner.load()
    for y in range(S):
        f = 0.55 * (1 - y / S) - 0.30 * (y / S)
        for x in range(S):
            r = ia[x, y] - na[x, y]
            if r <= 0:
                continue
            wa = int(r * abs(f))
            if wa <= 0:
                continue
            pr, pg, pb, _ = cpx[x, y]
            if f >= 0:
                cpx[x, y] = (pr + (255 - pr) * wa // 255,
                             pg + (255 - pg) * wa // 255,
                             pb + (255 - pb) * wa // 255, 255)
            else:
                cpx[x, y] = (pr * (255 - wa) // 255,
                             pg * (255 - wa) // 255,
                             pb * (255 - wa) // 255, 255)

    # --- 4. 主体：独立层绘制 + 按原值覆盖合并 ---
    subj = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    draw_subject(subj)
    if dump_layers:
        subj.save(os.path.join(dump_layers, "layer-subject.png"))
    # 覆盖式合并 = 等价直写（主体像素原值覆盖，背景像素不动）。
    # 与改动前主稿 byte 一致：refactor 后经 sha256 对照验证。
    cover = subj.getchannel("A").point(lambda v: 255 if v > 0 else 0)
    chrome.paste(subj, (0, 0), cover)

    # --- 5. squircle 全出血（无外部投影：macOS 26+ 深度由系统呈现） ---
    chrome.putalpha(icon_a)
    return chrome


def selftest() -> None:
    # L2 契约（与 nt_iconset.py --selftest 同律）：真值表 + 关键常量 + 死/活双态。
    assert _lerp3(0.0, STOPS) == (255, 197, 70)
    assert _lerp3(1.0, STOPS) == (166, 84, 240)
    mid = _lerp3(0.5, STOPS)
    assert mid == (255, 104, 92), mid
    assert SPAN > 520 and SPAN <= S, "v2 主体必须大于 v1 且不越画布"
    assert BAND_W > 44
    small = _se()
    assert small.getpixel((S // 2, S // 2)) == 255, "中心必须不透明（活态）"
    assert small.getpixel((2, 2)) == 0, "角部必须透明（死态）"
    assert small.getpixel((S // 2, 0)) < 128, "顶边中点被圆角裁到"
    print("selftest ok: stops 真值表 + 全出血 squircle 死/活态 + 主体尺度")


def main() -> int:
    args = sys.argv[1:]
    if args and args[0] == "--selftest":
        selftest()
        return 0
    dump = None
    if "--dump-layers" in args:
        i = args.index("--dump-layers")
        if i + 1 >= len(args):
            raise SystemExit("--dump-layers 需要一个目录参数")
        dump = args[i + 1]
    img = draw_master(dump_layers=dump)
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, "master-1024.png")
    img.save(path)
    print("wrote", path, img.size)
    return 0


if __name__ == "__main__":
    sys.exit(main())
