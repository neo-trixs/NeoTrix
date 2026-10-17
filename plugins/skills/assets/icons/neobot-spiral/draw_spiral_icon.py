#!/usr/bin/env python3
"""neobot-spiral 1024 主稿 — 改编自 pixel-dragons/draw_dragons.py draw_mac_app_icon。

改动点（对照参考图 Image 1）：
 1. 画布 1024×1024 直出（F=896 + PAD=64），不做事后放大（保边缘锐度）。
 2. 螺旋刻度改珊瑚红（tape-measure 语义；原稿白色 120alpha 看不清）。
 3. 回纹 chevron 改虚线圆环（参考图即等距短划圆）。
 4. 其余沿用原稿：对角金→珊瑚→紫渐变、顶部高光、squircle 软边、边缘光环、
    祥云四角、阴影。
原稿文件一律不动（跨窗影响面隔离）。
"""
import math
import os
from PIL import Image, ImageDraw, ImageFilter

# 2026-10-17 修：原为迁移前硬编码绝对路径（…/neotrix/skills/…，现址 plugins/skills/）⇒
# 重跑会新建非法根目录 skills/ 并写错位置；改自定位（写到脚本所在目录，抗再次迁移）。
OUT = os.path.dirname(os.path.abspath(__file__))

S_TOTAL, PAD, F = 1024, 64, 896
NE = 4.8


def _bezier(p0, p1, p2, p3, n=12):
    pts = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        x = u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0]
        y = u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]
        pts.append((x, y))
    return pts


# nt-sym-082 紧螺旋 SVG 路径（与 draw_dragons.py 同源 registry.json:794）
SVG_SEGS = [
    ((19, 12), (19, 15.8), (15.8, 19), (12, 19)),
    ((12, 19), (7.5, 19), (4.5, 16), (4.5, 12)),
    ((4.5, 12), (4.5, 8), (7.5, 5), (11, 5)),
    ((11, 5), (14, 5), (16, 7), (16, 9.5)),
    ((16, 9.5), (16, 12), (14, 13.5), (11.5, 13.5)),
    ((11.5, 13.5), (9.5, 13.5), (8, 12.3), (8, 10.8)),
    ((8, 10.8), (8, 9.5), (9, 8.5), (10.2, 8.5)),
]


def _lerp3(t, stops):
    if t < 0.5:
        u, a, b = t * 2, stops[0][1], stops[1][1]
    else:
        u, a, b = (t - 0.5) * 2, stops[1][1], stops[2][1]
    return (int(a[0] + (b[0] - a[0]) * u),
            int(a[1] + (b[1] - a[1]) * u),
            int(a[2] + (b[2] - a[2]) * u))


def _se(shrink=0.0, n=NE):
    a = Image.new("L", (F, F), 0)
    ap = a.load()
    c = (F - 1) / 2 - shrink
    k = c / (1.6 * n)
    c0 = (F - 1) / 2
    PX = [abs((x - c0) / c) ** n for x in range(F)]
    PY = [abs((y - c0) / c) ** n for y in range(F)]
    for y in range(F):
        dy = PY[y]
        for x in range(F):
            v = PX[x] + dy
            al = (1.0 - v) * k + 0.5
            ap[x, y] = 0 if al <= 0 else (255 if al >= 1 else int(al * 255))
    return a


def draw_spiral_master():
    # --- 1. 对角渐变（金→珊瑚→紫，与原稿同 stops） ---
    chrome = Image.new("RGBA", (F, F))
    stops = [(0.0, (255, 197, 70)), (0.5, (255, 104, 92)), (1.0, (166, 84, 240))]
    cpx = chrome.load()
    for y in range(F):
        for x in range(F):
            t = (x + y) / (2 * (F - 1))
            r, g, b = _lerp3(t, stops)
            cpx[x, y] = (r, g, b, 255)

    # --- 2. 顶部柔和高光 ---
    gh = int(F * 0.45)
    for y in range(gh):
        a = int(58 * (1 - y / gh) ** 1.7)
        if a <= 0:
            continue
        for x in range(F):
            pr, pg, pb, _ = cpx[x, y]
            cpx[x, y] = (pr + (255 - pr) * a // 255,
                         pg + (255 - pg) * a // 255,
                         pb + (255 - pb) * a // 255, 255)

    icon_a = _se()

    # --- 3. 边缘高光环（顶亮底暗） ---
    inner = _se(shrink=3.0 * F / 512)
    ia, na = icon_a.load(), inner.load()
    for y in range(F):
        f = 0.22 + 0.5 * (1 - y / F)
        for x in range(F):
            r = ia[x, y] - na[x, y]
            if r <= 0:
                continue
            wa = int(r * f)
            if wa <= 0:
                continue
            pr, pg, pb, _ = cpx[x, y]
            cpx[x, y] = (pr + (255 - pr) * wa // 255,
                         pg + (255 - pg) * wa // 255,
                         pb + (255 - pb) * wa // 255, 255)

    # --- 4. 螺旋采样（SVG 14.5×14 → 520px 跨度，居中；带幅相对收窄，
    # 参考图即窄带 + 短刻度，非齿轮感）。
    scale = 520.0 / 14.5
    BAND_W = 44
    svg_cx, svg_cy = 11.75, 12.0
    cx, cy = F // 2, F // 2
    sd = ImageDraw.Draw(chrome)
    all_pts = []
    for seg in SVG_SEGS:
        all_pts.extend(_bezier(seg[0], seg[1], seg[2], seg[3], n=16))

    def X(px):
        return cx + (px[0] - svg_cx) * scale

    def Y(py):
        return cy + (py[1] - svg_cy) * scale

    # --- 4a. 虚线圆环边框（螺旋外留白，参考图即等距短划圆）
    br = 310
    for a in range(0, 360, 12):
        rad = math.radians(a)
        x0 = cx + (br - 8) * math.cos(rad)
        y0 = cy + (br - 8) * math.sin(rad)
        x1 = cx + (br + 8) * math.cos(rad)
        y1 = cy + (br + 8) * math.sin(rad)
        sd.line([(x0, y0), (x1, y1)], fill=(255, 255, 255, 200), width=4)

    # --- 4b. 祥云四角 ---
    def _cloud(ox, oy, r):
        sd.arc((ox - r, oy - r // 2, ox + r, oy + r), 200, 340,
               fill=(255, 255, 255, 220), width=5)
        sd.arc((ox - r // 2, oy - r // 3, ox + r // 2, oy + r // 2), 200, 340,
               fill=(255, 255, 255, 220), width=5)
        sd.line([(ox + r, oy), (ox + r + 28, oy + 9)],
                fill=(255, 255, 255, 220), width=5)

    for angle in (45, 135, 225, 315):
        rad = math.radians(angle)
        _cloud(cx + 385 * math.cos(rad), cy + 385 * math.sin(rad), 28)

    # --- 4c. 白色螺旋主体（窄带） ---
    for i in range(len(all_pts) - 1):
        sd.line([(round(X(all_pts[i])), round(Y(all_pts[i]))),
                 (round(X(all_pts[i + 1])), round(Y(all_pts[i + 1])))],
                fill=(255, 255, 255), width=BAND_W)

    # --- 4d. 珊瑚红 tape 刻度（短划微出带缘，非齿轮式全横穿） ---
    TICK = (255, 92, 84, 235)
    for i in range(0, len(all_pts) - 1, 2):
        dx = all_pts[i + 1][0] - all_pts[i][0]
        dy = all_pts[i + 1][1] - all_pts[i][1]
        _len = max(math.sqrt(dx * dx + dy * dy), 1e-6)
        nx, ny = -dy / _len, dx / _len
        x0, y0 = X(all_pts[i]), Y(all_pts[i])
        L = BAND_W // 2 + 8
        sd.line([(x0 - nx * L, y0 - ny * L), (x0 + nx * L, y0 + ny * L)],
                fill=TICK, width=6)

    # 整体 squircle alpha
    chrome.putalpha(icon_a)

    # --- 5. 外投影 + 合成画布 ---
    canvas = Image.new("RGBA", (S_TOTAL, S_TOTAL), (0, 0, 0, 0))
    osh = Image.new("RGBA", (F, F), (36, 10, 48, 255))
    osh.putalpha(icon_a.point(lambda v: v * 150 // 255))
    osh = osh.filter(ImageFilter.GaussianBlur(38))
    canvas.alpha_composite(osh, (PAD, PAD + 35))
    canvas.alpha_composite(chrome, (PAD, PAD))

    os.makedirs(OUT, exist_ok=True)
    path = f"{OUT}/master-1024.png"
    canvas.save(path)
    print("wrote", path, canvas.size)


if __name__ == "__main__":
    draw_spiral_master()
