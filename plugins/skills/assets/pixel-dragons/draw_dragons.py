#!/usr/bin/env python3
"""Hand-coded pixel-art dragons — pure procedural drawing (no model calls).

Each sprite is drawn on a small integer-coordinate canvas (true pixel grid),
then upscaled with NEAREST to keep crisp pixels.
"""
import math
from PIL import Image, ImageDraw, ImageFilter

OUT = "/Users/neo/Downloads/neotrix/skills/assets/pixel-dragons"


# ---------- shared helpers ----------

def outline_transparent(img: Image.Image, color) -> Image.Image:
    """Add a 1px outline on the border between opaque and transparent pixels."""
    px = img.load()
    w, h = img.size
    edges = []
    for y in range(h):
        for x in range(w):
            if px[x, y][3] == 0:
                continue
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, ny = x + dx, y + dy
                if not (0 <= nx < w and 0 <= ny < h) or px[nx, ny][3] == 0:
                    edges.append((x, y))
                    break
    for x, y in edges:
        px[x, y] = color
    return img


def save_scaled(img: Image.Image, scale: int, name: str, bg=None):
    if bg is not None:
        base = Image.new("RGBA", img.size, bg)
        base.alpha_composite(img)
        img = base
    big = img.resize((img.width * scale, img.height * scale), Image.NEAREST)
    path = f"{OUT}/{name}"
    big.convert("RGB").save(path)
    print("wrote", path)


def thick_line(d: ImageDraw.ImageDraw, pts, width, fill):
    for i in range(len(pts) - 1):
        d.line([pts[i], pts[i + 1]], fill=fill, width=width)



# ---------- shared anime-chibi style kit (①② 同一角色家族) ----------
# 动漫 Q 版规范: 大头(头:身≈1:2)·大圆眼同侧高光·腮红·
# 1px 深藏青描边(非纯黑)·3 阶色阶(暖高光/冷阴影)·圆润轮廓

# 统一调色板 (①② 共用, 保证同风格)
CHIBI_PAL = {
    "outline": (28, 74, 94, 255),      # 深藏青描边 (非纯黑)
    "body": (155, 233, 242, 255),      # 主体青
    "body_hi": (200, 247, 251, 255),   # 暖高光
    "body_sh": (108, 198, 220, 255),   # 冷阴影
    "belly": (238, 253, 255, 255),     # 白肚皮
    "horn": (255, 240, 200, 255),      # 奶油角
    "horn_sh": (240, 218, 160, 255),
    "eye": (38, 56, 88, 255),          # 深瞳
    "catch": (255, 255, 255, 255),     # 同侧高光
    "blush": (255, 178, 192, 255),     # 腮红
    "wing": (125, 212, 232, 255),
    "wing_mem": (170, 235, 246, 255),
}


def chibi_eye(d, x, y, w, h, pal):
    """动漫大眼 (圆瞳版): 椭圆深瞳 + 左上大高光 + 右下次高光。小眼退化为单点高光。"""
    d.ellipse((x, y, x + w - 1, y + h - 1), fill=pal["eye"])
    if w >= 6 and h >= 6:
        # 大高光 (左上, 约占瞳孔1/3, 两眼一致)
        gw = max(2, w // 3)
        gh = max(2, h // 3)
        d.ellipse((x + 1, y + 1, x + gw, y + gh), fill=pal["catch"])
        # 次高光 (右下角)
        d.point((x + w - 2, y + h - 2), fill=pal["catch"])
    else:
        # 小眼: 单点高光, 保住深瞳主体
        d.point((x + 1, y + 1), fill=pal["catch"])


# ============================================================
# 解剖学 toolkit — 提炼自 Clip Studio TIPS #5781「打造你專屬的龍」
# 要点:
#   龙头比人扁 · 眼偏两侧(无眼白) · 嘴大露齿
#   颈长 · 胸鼓 · 四肢粗短自然弯 · 足似踮脚
#   翼=手: 上臂:前臂≈1:2 · 指骨直(块状非平滑) · 拇指多变
#   鳞: 微弯(非平) · 随轮廓走 · 头鳞比身鳞难
#   装饰对称 · 脊椎刺需脊背外弯留空间
#   四肢只能前后摆(内向受限) · 翼可如人手般表现
# ============================================================

def draw_scales(d, cx, cy, rx, ry, scale_w, scale_h, color, edge_skip=0.35):
    """沿椭圆轮廓排微弯鳞片 (行列交错)。鳞色 color, 随轮廓弯曲不扁平。"""
    import math
    for row in range(int(cy - ry + scale_h * 0.5), int(cy + ry), scale_h):
        # 当前行在椭圆上的半宽
        dy = (row - cy) / max(ry, 1e-6)
        if abs(dy) >= 1:
            continue
        half_w = rx * math.sqrt(1 - dy * dy)
        offset = (scale_w // 2) if (row // scale_h) % 2 else 0
        for col in range(int(cx - half_w + offset), int(cx + half_w), scale_w):
            dx = (col - cx) / max(rx, 1e-6)
            v = dx * dx + dy * dy
            if v > 1.0 - edge_skip:
                continue
            # 微弯鳞片: 上缘弧线 + 下缘直线 (chevron 形)
            sw, sh = scale_w - 1, scale_h - 1
            pts = [(col, row + sh), (col, row + 2),
                   (col + sw // 2, row), (col + sw, row + 2),
                   (col + sw, row + sh)]
            d.polygon(pts, fill=color)


def draw_bat_wing(d, ox, oy, span, height, membrane, bone,
                  finger_ratio=(1, 2, 1.5), fold=0.3):
    """蝙蝠翼: 翼根(ox,oy), 上臂:前臂=1:2, 指骨直且长度不等(finger_ratio), fold=折叠度。"""
    import math
    # 上臂短, 前臂长 (教程 1:2)
    upper_end = (ox + int(span * 0.25), oy - int(height * 0.4))
    elbow = (ox + int(span * 0.45), oy - int(height * 0.6))
    wrist = (ox + int(span * 0.8), oy - int(height * 0.35))
    d.line([(ox, oy), upper_end, elbow, wrist], fill=bone, width=2)
    # 指骨 (从 wrist 放射, 直而非弯)
    tips = []
    ratios = [finger_ratio[0], finger_ratio[1], finger_ratio[2]]
    for i, r in enumerate(ratios):
        ang = -90 - 30 * (1 - i)
        rad = math.radians(ang)
        length = int(height * 0.8 * r / max(finger_ratio))
        tip = (wrist[0] + int(length * math.cos(rad)),
               wrist[1] + int(length * math.sin(rad)))
        d.line([wrist, tip], fill=bone, width=1)
        tips.append(tip)
    # 翼膜 (折扇形)
    for i in range(len(tips) - 1):
        d.polygon([(ox, oy), wrist, tips[i], tips[i + 1]], fill=membrane)


def draw_spine_ridge(d, cx, y_start, length, fin_h, fin_gap, color):
    """脊椎背鳍: 等腰三角连续排列, 对称于 cx。教程要求脊背外弯留刺空间。"""
    n = max(length // fin_gap, 2)
    for i in range(n):
        fy = y_start + i * fin_gap
        fw = max(3, (n - i) * fin_gap // 3)  # 越往尾越窄
        fh = max(2, fin_h - i * fin_gap // 4)
        d.polygon([(cx - fw, fy), (cx, fy - fh), (cx + fw, fy)], fill=color)


# ---------- sprite 1: cute chibi baby dragon icon (1:1, white bg) ----------

def draw_sprite_cute():
    """v19 紧凑版: 翼双叶压至眼腮之间(止于y30), 去膜噪点, 尾下移与翼分离。"""
    S = 48
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    p = CHIBI_PAL
    OUTLINE, BODY, BODY_HI, BODY_SH = p["outline"], p["body"], p["body_hi"], p["body_sh"]
    BELLY, HORN, HORN_SH, EYE, WHITE = p["belly"], p["horn"], p["horn_sh"], p["eye"], p["catch"]
    CHEEK, WING, WING_MEM = p["blush"], p["wing"], p["wing_mem"]

    # ---- wings: 2 rounded lobes, compact (y17-30), solid WING, no membrane noise ----
    for sx in (-1, 1):
        # upper lobe
        d.ellipse((24 + sx * 17 - (0 if sx > 0 else 5), 17,
                   24 + sx * 17 + (5 if sx > 0 else 0), 24), fill=WING)
        # lower lobe
        d.ellipse((24 + sx * 18 - (0 if sx > 0 else 6), 24,
                   24 + sx * 18 + (6 if sx > 0 else 0), 30), fill=WING)

    # ---- tail: spade tip, moved DOWN (y35-40) to clear wing zone (ends y30) ----
    thick_line(d, [(35, 42), (41, 42), (44, 39)], 3, BODY)
    d.polygon([(43, 35), (47, 38), (44, 40), (42, 37)], fill=WING)

    # ---- THE BLOB: solid color near-circle ----
    d.ellipse((4, 3, 44, 45), fill=BODY)

    # ---- soft belly (柔光色呼应④的白肚皮, 非死白不打断圆感) ----
    d.ellipse((19, 33, 29, 42), fill=BODY_HI)
    d.point((23, 36), fill=WHITE)

    # ---- 鳞片纹理 (教程: 微弯鳞随轮廓走, 只铺身体两侧不铺肚皮) ----
    draw_scales(d, 24, 24, 20, 21, 4, 3, BODY_HI, edge_skip=0.45)

    # ---- feet ----
    d.ellipse((15, 42, 22, 48), fill=BODY)
    d.ellipse((26, 42, 33, 48), fill=BODY)
    d.point((18, 46), fill=WHITE)
    d.point((29, 46), fill=WHITE)

    # ---- soft top sheen ----
    d.ellipse((13, 5, 35, 15), fill=BODY_HI)

    # ---- horn nubs ----
    d.ellipse((13, 0, 19, 6), fill=HORN)
    d.ellipse((29, 0, 35, 6), fill=HORN)
    d.chord((13, 0, 19, 6), 180, 360, fill=HORN_SH)
    d.chord((29, 0, 35, 6), 180, 360, fill=HORN_SH)

    # ---- frill ----
    d.polygon([(22, 4), (24, 1), (26, 4), (24, 6)], fill=WING)

    # ---- BIG anime eyes ----
    chibi_eye(d, 12, 18, 8, 9, p)
    chibi_eye(d, 28, 18, 8, 9, p)

    # ---- blush ----
    d.ellipse((8, 27, 14, 31), fill=CHEEK)
    d.ellipse((34, 27, 40, 31), fill=CHEEK)

    # ---- 盲盒风: 毛茸茸柔光点 (散布身体两侧, 仿真绒质感) ----
    for fx, fy in ((8, 20), (10, 32), (38, 20), (36, 32), (6, 26), (40, 26)):
        d.point((fx, fy), fill=BODY_HI)

    # ---- 盲盒风: 快乐张嘴笑 + 小舌头 (替代原来的 tiny :3) ----
    d.pieslice((19, 26, 28, 33), 20, 160, fill=EYE)
    d.pieslice((21, 29, 26, 34), 20, 160, fill=(255, 150, 160, 255))  # 舌头
    d.point((21, 31), fill=(255, 255, 255, 255))  # 牙齿

    # ---- 盲盒风: 小星星道具 (脚边, 互动感) ----
    star_cx, star_cy = 42, 40
    d.polygon([(star_cx, star_cy - 4), (star_cx + 1, star_cy - 1),
               (star_cx + 4, star_cy), (star_cx + 1, star_cy + 1),
               (star_cx, star_cy + 4), (star_cx - 1, star_cy + 1),
               (star_cx - 4, star_cy), (star_cx - 1, star_cy - 1)],
              fill=(255, 220, 100, 255))
    d.point((star_cx, star_cy), fill=(255, 255, 200, 255))

    outline_transparent(img, OUTLINE)
    save_scaled(img, 12, "1_cute_baby_dragon.png", bg=(255, 255, 255, 255))


# ---------- sprite 2: chibi mini dragon (同风格迷你档, 1:1) ----------

def draw_sprite_minimal():
    """① 与 ② 同一动漫 Q 版风格: 同调色板·同大圆眼高光·同藏青描边, 只是尺寸档更小更简约。"""
    S = 20
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    p = CHIBI_PAL
    OUTLINE, BODY, BODY_HI, BODY_SH = p["outline"], p["body"], p["body_hi"], p["body_sh"]
    BELLY, HORN, HORN_SH, EYE, WHITE = p["belly"], p["horn"], p["horn_sh"], p["eye"], p["catch"]
    CHEEK, WING = p["blush"], p["wing"]

    # ---- wings (behind, simplified 2-lobe) ----
    for sx in (-1, 1):
        cx = 10 + sx * 6
        d.polygon([(cx, 11), (cx + sx * 4, 7), (cx + sx * 4, 12)], fill=WING)
        d.polygon([(cx, 14), (cx + sx * 5, 12), (cx + sx * 3, 16)], fill=WING)

    # ---- chubby body ----
    d.ellipse((5, 11, 15, 19), fill=BODY)
    d.ellipse((7, 13, 13, 18), fill=BELLY)
    d.chord((6, 12, 14, 19), 10, 170, fill=BODY_SH)
    d.ellipse((7, 13, 13, 18), fill=BELLY)

    # ---- round feet ----
    d.ellipse((6, 17, 9, 20), fill=BODY_SH)
    d.ellipse((11, 17, 14, 20), fill=BODY_SH)
    d.ellipse((6, 17, 9, 19), fill=BODY)
    d.ellipse((11, 17, 14, 19), fill=BODY)

    # ---- tail (right, spade tip) ----
    thick_line(d, [(14, 16), (17, 16), (18, 14)], 2, BODY)
    d.polygon([(17, 11), (19, 13), (17, 14), (16, 13)], fill=WING)

    # ---- big round head (wider than body — chibi ratio, 同 ③) ----
    d.ellipse((2, 2, 18, 14), fill=BODY)
    d.ellipse((1, 7, 6, 12), fill=BODY)
    d.ellipse((14, 7, 19, 12), fill=BODY)
    d.ellipse((5, 3, 15, 8), fill=BODY_HI)

    # ---- rounded horns ----
    d.ellipse((4, 0, 8, 4), fill=HORN)
    d.ellipse((12, 0, 16, 4), fill=HORN)
    d.chord((4, 0, 8, 4), 180, 360, fill=HORN_SH)
    d.chord((12, 0, 16, 4), 180, 360, fill=HORN_SH)

    # ---- anime eyes (同 ③: 粗上眼睑 + 同侧高光) ----
    chibi_eye(d, 5, 7, 3, 4, p)
    chibi_eye(d, 12, 7, 3, 4, p)

    # ---- blush ----
    d.point((3, 11), fill=CHEEK)
    d.point((4, 11), fill=CHEEK)
    d.point((15, 11), fill=CHEEK)
    d.point((16, 11), fill=CHEEK)

    # ---- tiny smile ----
    d.arc((8, 10, 12, 13), 20, 160, fill=EYE)

    outline_transparent(img, OUTLINE)
    save_scaled(img, 19, "2_minimal_neon_dragon.png", bg=(8, 12, 16, 255))


# ---------- sprite 3: Miyazaki / Ghibli watercolor dragon (1:1 scene) ----------

GHIBLI = {
    "outline": (74, 51, 41, 255),       # 暖棕描边 (吉卜力无冷硬黑线)
    "body":    (134, 192, 180, 255),    # 主体灰绿青
    "light":   (180, 220, 204, 255),    # 受光面
    "shade":   (94, 148, 148, 255),     # 背光面 (偏蓝)
    "belly":   (245, 233, 202, 255),    # 暖奶油肚皮
    "cheek":   (228, 156, 148, 255),    # 灰玫瑰腮红
    "eye":     (58, 46, 40, 255),
    "catch":   (255, 252, 242, 255),
    "horn":    (230, 198, 142, 255),
    "horn_sh": (202, 168, 114, 255),
    "wing":    (104, 158, 152, 255),
}


def _tone_ellipse(d, cx, cy, rx, ry, tone, edge=0.82):
    """椭圆色阶, 近边缘棋盘跳点留空 → 透出底色 = 水彩抖动渐变。edge 越大抖动带越窄。"""
    for y in range(int(cy - ry), int(cy + ry) + 1):
        for x in range(int(cx - rx), int(cx + rx) + 1):
            v = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2
            if v > 1.0:
                continue
            if v > edge and (x + y) % 2 == 0:
                continue  # 留空 → 透出底下底色
            d.point((x, y), fill=tone)


def _soft_ellipse(img, box, fill, edge=0.78):
    """柔边实心椭圆: 边缘棋盘还原底层像素 (皮肤/肚皮晕染)。edge 越大柔边越窄。"""
    x0, y0, x1, y1 = box
    under = img.crop((x0, y0, x1 + 1, y1 + 1))  # crop 右/下边界排他, +1 取满闭区间
    ImageDraw.Draw(img).ellipse(box, fill=fill)
    px = img.load()
    upx = under.load()
    cx, cy = (x0 + x1) / 2.0, (y0 + y1) / 2.0
    rx, ry = max((x1 - x0) / 2.0, 1e-6), max((y1 - y0) / 2.0, 1e-6)
    for yy in range(y0, y1 + 1):
        for xx in range(x0, x1 + 1):
            v = ((xx - cx) / rx) ** 2 + ((yy - cy) / ry) ** 2
            if v > 1.0:
                continue
            if v > edge and (xx + yy) % 2 == 0:
                px[xx, yy] = upx[xx - x0, yy - y0]


def _sky_grass(d, S, gy):
    """天空→地平线 3 段抖动渐变 + 草地 3 段。"""
    sky = [(0.0, (211, 231, 238, 255)), (0.55, (227, 239, 232, 255)),
           (1.0, (247, 239, 217, 255))]
    grass = [(0.0, (160, 192, 116, 255)), (0.45, (120, 156, 88, 255)),
             (1.0, (88, 122, 66, 255))]
    for y in range(S):
        if y < gy:
            stops, t = sky, y / gy
        else:
            stops, t = grass, (y - gy) / max(S - gy, 1)
        if t <= stops[1][0]:
            t0, c0 = stops[0]
            t1, c1 = stops[1]
        else:
            t0, c0 = stops[1]
            t1, c1 = stops[2]
        f = (t - t0) / (t1 - t0) if t1 > t0 else 0.0
        for x in range(S):
            th = 0.5 + (0.20 if (x + y) % 2 == 0 else -0.20)
            d.point((x, y), fill=c1 if f > th else c0)


def _ghibli_eye(d, x, y, w, h, p):
    """吉卜力式圆眼: 深棕圆瞳 + 超大同侧高光 + 次高光。"""
    d.ellipse((x, y, x + w, y + h), fill=p["eye"])
    d.ellipse((x + 2, y + 1, x + 2 + w // 2, y + 1 + h // 2), fill=p["catch"])
    d.point((x + w - 2, y + h - 2), fill=p["catch"])


def draw_ghibli_dragon():
    """⑤ 宫崎骏/吉卜力水彩风: 暖棕描边·灰绿青主体·棋盘抖动色阶·草地小景。"""
    S, GY = 128, 110
    p = GHIBLI
    OUTLINE, BODY = p["outline"], p["body"]
    LIGHT, SHADE, BELLY = p["light"], p["shade"], p["belly"]
    CHEEK, EYE, CATCH = p["cheek"], p["eye"], p["catch"]
    HORN, HORN_SH, WING = p["horn"], p["horn_sh"], p["wing"]

    # ---- L_behind: 肩后小折翼 + 尾 (在身体后方) ----
    behind = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    bd = ImageDraw.Draw(behind)
    # 小折翼 (肩高 y66-88, 在头下方两侧, 不是尖耳朵)
    bd.polygon([(42, 88), (30, 84), (24, 74), (28, 66), (38, 70), (42, 78)], fill=WING)
    bd.polygon([(86, 88), (98, 84), (104, 74), (100, 66), (90, 70), (86, 78)], fill=WING)
    # 翼指骨 (教程: 翼=手, 指骨直且不等长, 从腕部放射)
    for wx, wy, tips in (
        (42, 78, [(38, 70), (30, 72), (27, 68)]),
        (86, 78, [(90, 70), (98, 72), (101, 68)]),
    ):
        for tx, ty in tips:
            bd.line([(wx, wy), (tx, ty)], fill=OUTLINE, width=1)
    # 尾 (细卷 + 小尖瓣)
    thick_line(bd, [(82, 102), (96, 106), (104, 98)], 3, BODY)
    bd.polygon([(102, 92), (109, 98), (103, 103), (99, 97)], fill=WING)

    # ---- L_body: 身体 + 色阶(抖动) ----
    body = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    db = ImageDraw.Draw(body)
    db.ellipse((34, 16, 94, 76), fill=BODY)     # 头 (正圆 d60)
    db.ellipse((40, 54, 88, 116), fill=BODY)    # 身
    db.ellipse((44, 102, 60, 114), fill=BODY)   # 脚 ×2
    db.ellipse((68, 102, 84, 114), fill=BODY)
    ab = body.split()[3]                        # 纯身体蒙版
    # 受光面 (左上) — 边缘棋盘抖动成水彩渐变
    _tone_ellipse(db, 44, 36, 26, 24, LIGHT, 0.8)
    _tone_ellipse(db, 50, 88, 22, 18, LIGHT, 0.85)
    # 背光面 (右侧 + 下侧, 无颈带)
    _tone_ellipse(db, 92, 44, 16, 24, SHADE, 0.8)
    _tone_ellipse(db, 88, 102, 26, 24, SHADE, 0.8)
    # 鳞片纹理 (教程: 微弯鳞随轮廓, 铺头+身不铺肚皮)
    draw_scales(db, 64, 46, 28, 28, 5, 4, SHADE, edge_skip=0.4)
    draw_scales(db, 64, 85, 24, 28, 5, 4, SHADE, edge_skip=0.4)
    # 脊椎背鳍 (教程: 对称三角连续排列, 脊背留空间) — 头后两角之间
    draw_spine_ridge(db, 64, 14, 18, 6, 4, WING)
    clipped = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    clipped.paste(body, mask=ab)                # 裁掉溢出身体的色阶
    body = clipped

    # ---- 合成: 后层 → 身体 ----
    dragon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    dragon.alpha_composite(behind)
    dragon.alpha_composite(body)
    d = ImageDraw.Draw(dragon)

    # ---- 角 + 小顶脊 (最后画, 不沾色阶) ----
    for x0 in (44, 74):
        d.ellipse((x0, 8, x0 + 10, 24), fill=HORN)
        d.chord((x0, 8, x0 + 10, 24), 180, 360, fill=HORN_SH)
    d.polygon([(61, 11), (64, 6), (67, 11), (64, 14)], fill=WING)

    # ---- 奶油肚皮 (柔边) ----
    _soft_ellipse(dragon, (50, 88, 78, 112), BELLY, 0.78)

    # ---- 吉卜力大眼 ----
    _ghibli_eye(d, 42, 41, 10, 11, p)
    _ghibli_eye(d, 71, 41, 10, 11, p)
    # 鼻孔 + 微笑 + 小虎牙
    d.point((61, 55), fill=EYE)
    d.point((67, 55), fill=EYE)
    d.arc((57, 58, 64, 66), 20, 160, fill=EYE)
    d.arc((64, 58, 71, 66), 20, 160, fill=EYE)
    d.polygon([(63, 64), (66, 64), (63, 68)], fill=CATCH)
    # 灰玫瑰腮红 (柔边)
    _soft_ellipse(dragon, (39, 55, 48, 61), CHEEK, 0.78)
    _soft_ellipse(dragon, (80, 55, 89, 61), CHEEK, 0.78)

    outline_transparent(dragon, OUTLINE)

    # ---- 场景: 天空 + 草地 + 小点缀 ----
    scene = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(scene)
    _sky_grass(sd, S, GY)
    # 花粉光点
    for px_, py_ in ((14, 8), (22, 44), (12, 78), (118, 36), (120, 68), (100, 6)):
        sd.ellipse((px_, py_, px_ + 1, py_ + 1), fill=(255, 240, 160, 255))
    # 草地小花
    for fx, fy in ((18, 119), (110, 121)):
        sd.line((fx, fy + 2, fx, fy + 6), fill=(74, 104, 58, 255))
        for dx, dy in ((0, -2), (2, 0), (0, 2), (-2, 0)):
            sd.ellipse((fx + dx - 1, fy + dy - 1, fx + dx + 1, fy + dy + 1),
                       fill=(250, 247, 235, 255))
        sd.ellipse((fx - 1, fy - 1, fx + 1, fy + 1), fill=(255, 224, 110, 255))
    # 蝴蝶
    sd.ellipse((96, 16, 103, 24), fill=(252, 220, 130, 255))
    sd.ellipse((101, 16, 108, 24), fill=(248, 204, 110, 255))
    sd.ellipse((97, 23, 103, 29), fill=(244, 192, 96, 255))
    sd.ellipse((101, 23, 107, 29), fill=(240, 184, 90, 255))
    sd.line((102, 17, 102, 30), fill=(84, 60, 48, 255))
    sd.line((102, 17, 99, 13), fill=(84, 60, 48, 255))
    sd.line((102, 17, 105, 13), fill=(84, 60, 48, 255))
    # 龙落位
    scene.alpha_composite(dragon)
    # 前景草叶 (压住脚边, 前后景深; 中间短两边长, 不挡肚皮)
    sd = ImageDraw.Draw(scene)
    DEEP = (74, 106, 58, 255)
    PALE = (148, 178, 104, 255)
    for bx, bh, col in ((30, 12, DEEP), (42, 7, PALE), (54, 5, DEEP),
                        (74, 5, PALE), (86, 7, DEEP), (98, 11, PALE),
                        (108, 9, DEEP)):
        sd.polygon([(bx - 1, GY + 3), (bx, GY - bh), (bx + 1, GY + 3)], fill=col)

    save_scaled(scene, 6, "3_ghibli_dragon.png")


# ---------- sprite 4: colorful macOS rounded app icon (squircle) ----------

def _icon_glyph():
    """44×44 龙脸徽章 (③ 同款五官 DNA), 供 App 图标用。
    脸型: 蛋形/心形 — 腮帮宽、下巴收窄, 比纯圆更生动。"""
    S = 44
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    p = CHIBI_PAL

    # head: 蛋形脸 (腮宽颚窄, 非正圆) — 加宽腮帮、收窄下巴
    face_pts = [
        (22, 5),   # 顶心
        (13, 6),   # 左上
        (6, 10),   # 左上半
        (4, 18),   # 左腮最宽
        (5, 28),   # 左下半
        (11, 35),  # 左下颚
        (22, 41),  # 下巴尖
        (33, 35),  # 右下颚
        (39, 28),  # 右下半
        (40, 18),  # 右腮最宽
        (38, 10),  # 右上半
        (31, 6),   # 右上
    ]
    d.polygon(face_pts, fill=p["body"])
    # 额头高光 (跟随蛋形顶部)
    d.ellipse((12, 7, 32, 15), fill=p["body_hi"])
    # horns: 尖三角龙角 (放大 9×14, 更醒目)
    for x0 in (9, 25):
        d.polygon([(x0, 0), (x0 + 9, 0), (x0 + 4, 14)], fill=p["horn"])
        d.polygon([(x0 + 3, 0), (x0 + 9, 0), (x0 + 4, 14)], fill=p["horn_sh"])
    # frill
    d.polygon([(20, 6), (22, 2), (24, 6), (22, 9)], fill=p["wing"])
    # anime eyes (③ style)
    chibi_eye(d, 9, 19, 8, 9, p)
    chibi_eye(d, 27, 19, 8, 9, p)
    # blush
    d.ellipse((8, 29, 13, 33), fill=p["blush"])
    d.ellipse((30, 29, 35, 33), fill=p["blush"])
    # 鼻孔点
    d.point((21, 24), fill=p["eye"])
    d.point((23, 24), fill=p["eye"])
    # mouth: 盲盒风快乐张嘴笑 + 舌头
    d.pieslice((17, 26, 28, 34), 20, 160, fill=p["eye"])
    d.pieslice((20, 29, 25, 35), 20, 160, fill=(255, 150, 160, 255))
    d.point((20, 31), fill=(255, 255, 255, 255))

    # 盲盒风: 毛茸茸柔光点
    for fx, fy in ((8, 18), (36, 18), (6, 24), (38, 24)):
        d.point((fx, fy), fill=p["body_hi"])

    # nt-sym-082 紧螺旋 (registry.json:794, 金色渐变)
    def _bezier(p0, p1, p2, p3, n=12):
        """采样三次贝塞尔曲线"""
        pts = []
        for i in range(n + 1):
            t = i / n
            u = 1 - t
            x = u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0]
            y = u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]
            pts.append((x, y))
        return pts
    # nt-sym-082 SVG 路径 (M19 12 C... 紧螺旋)
    svg_segs = [
        ((19, 12), (19, 15.8), (15.8, 19), (12, 19)),
        ((12, 19), (7.5, 19), (4.5, 16), (4.5, 12)),
        ((4.5, 12), (4.5, 8), (7.5, 5), (11, 5)),
        ((11, 5), (14, 5), (16, 7), (16, 9.5)),
        ((16, 9.5), (16, 12), (14, 13.5), (11.5, 13.5)),
        ((11.5, 13.5), (9.5, 13.5), (8, 12.3), (8, 10.8)),
        ((8, 10.8), (8, 9.5), (9, 8.5), (10.2, 8.5)),
    ]
    # 映射到 44×44 glyph: 缩放 1.93, 中心 (22, 22)
    scale, cx, cy = 1.93, 22, 22
    svg_cx, svg_cy = 11.75, 12.0
    gold = [(240, 227, 196, 255), (214, 172, 88, 255), (194, 147, 63, 255)]
    all_pts = []
    for seg in svg_segs:
        all_pts.extend(_bezier(seg[0], seg[1], seg[2], seg[3], n=10))
    for i in range(len(all_pts) - 1):
        t = i / max(len(all_pts) - 2, 1)
        if t < 0.5:
            c = gold[0]
        elif t < 0.8:
            c = gold[1]
        else:
            c = gold[2]
        x0 = cx + (all_pts[i][0] - svg_cx) * scale
        y0 = cy + (all_pts[i][1] - svg_cy) * scale
        x1 = cx + (all_pts[i + 1][0] - svg_cx) * scale
        y1 = cy + (all_pts[i + 1][1] - svg_cy) * scale
        d.line([(round(x0), round(y0)), (round(x1), round(y1))], fill=c, width=2)

    outline_transparent(img, p["outline"])
    return img


def draw_mac_app_icon():
    """⑥ 彩色 macOS 圆角 App 图标: 超椭圆 squircle · 暖彩对角渐变 · nt-sym-082 紧螺旋。"""
    F, PAD, NE = 512, 56, 4.8

    # --- 1. 彩色对角渐变 (金→珊瑚→紫) ---
    chrome = Image.new("RGBA", (F, F))
    stops = [(0.0, (255, 197, 70)), (0.5, (255, 104, 92)), (1.0, (166, 84, 240))]

    def _lerp(t):
        if t < 0.5:
            u = t * 2
            a, b = stops[0][1], stops[1][1]
        else:
            u = (t - 0.5) * 2
            a, b = stops[1][1], stops[2][1]
        return (int(a[0] + (b[0] - a[0]) * u),
                int(a[1] + (b[1] - a[1]) * u),
                int(a[2] + (b[2] - a[2]) * u))

    cpx = chrome.load()
    for y in range(F):
        for x in range(F):
            t = (x + y) / (2 * (F - 1))
            r, g, b = _lerp(t)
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

    # --- 3. 超椭圆 (squircle) 软边蒙版 ---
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

    icon_a = _se()

    # --- 4. 边缘高光环 (顶亮底暗) ---
    inner = _se(shrink=3.0)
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

    # --- 5. nt-sym-082 紧螺旋 (直接绘制在 512×512 背景上) ---
    def _bezier(p0, p1, p2, p3, n=12):
        pts = []
        for i in range(n + 1):
            t = i / n
            u = 1 - t
            x = u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0]
            y = u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]
            pts.append((x, y))
        return pts

    # nt-sym-082 SVG 路径 (registry.json:794)
    svg_segs = [
        ((19, 12), (19, 15.8), (15.8, 19), (12, 19)),
        ((12, 19), (7.5, 19), (4.5, 16), (4.5, 12)),
        ((4.5, 12), (4.5, 8), (7.5, 5), (11, 5)),
        ((11, 5), (14, 5), (16, 7), (16, 9.5)),
        ((16, 9.5), (16, 12), (14, 13.5), (11.5, 13.5)),
        ((11.5, 13.5), (9.5, 13.5), (8, 12.3), (8, 10.8)),
        ((8, 10.8), (8, 9.5), (9, 8.5), (10.2, 8.5)),
    ]
    # 映射: SVG 14.5×14 → 图标 350×350, 居中
    scale = 24.0
    svg_cx, svg_cy = 11.75, 12.0
    cx, cy = F // 2, F // 2
    gold = [(240, 227, 196), (214, 172, 88), (194, 147, 63)]

    sd = ImageDraw.Draw(chrome)
    all_pts = []
    for seg in svg_segs:
        all_pts.extend(_bezier(seg[0], seg[1], seg[2], seg[3], n=16))

    # --- 5a. 龙纹背景装饰 (吸收 616pic.com 龙纹素材设计语言) ---
    # ① 圆形回纹边框 (传统圆形龙纹标准外圈)
    br = 200
    for a in range(0, 360, 15):
        rad = math.radians(a)
        bx = cx + br * math.cos(rad)
        by = cy + br * math.sin(rad)
        sx = 8 * math.cos(rad + math.pi / 2)
        sy = 8 * math.sin(rad + math.pi / 2)
        sd.line([(bx - sx, by - sy), (bx, by), (bx + sx, by + sy)],
                fill=(255, 255, 255, 160), width=2)

    # ② 祥云角饰 (四象限小祥云)
    def _cloud(ox, oy, r):
        sd.arc((ox - r, oy - r // 2, ox + r, oy + r), 200, 340, fill=(255, 255, 255, 220), width=3)
        sd.arc((ox - r // 2, oy - r // 3, ox + r // 2, oy + r // 2), 200, 340, fill=(255, 255, 255, 220), width=3)
        sd.line([(ox + r, oy), (ox + r + 16, oy + 5)], fill=(255, 255, 255, 220), width=3)
    for angle in (45, 135, 225, 315):
        rad = math.radians(angle)
        cloud_r = 220
        _cloud(cx + cloud_r * math.cos(rad), cy + cloud_r * math.sin(rad), 16)

    # --- 5b. nt-sym-082 紧螺旋 (白色主体) ---
    for i in range(len(all_pts) - 1):
        x0 = cx + (all_pts[i][0] - svg_cx) * scale
        y0 = cy + (all_pts[i][1] - svg_cy) * scale
        x1 = cx + (all_pts[i + 1][0] - svg_cx) * scale
        y1 = cy + (all_pts[i + 1][1] - svg_cy) * scale
        sd.line([(round(x0), round(y0)), (round(x1), round(y1))],
                fill=(255, 255, 255), width=32)

    # --- 5c. 龙鳞纹理 (叠加在螺旋线上) ---
    for i in range(0, len(all_pts) - 1, 3):
        x0 = cx + (all_pts[i][0] - svg_cx) * scale
        y0 = cy + (all_pts[i][1] - svg_cy) * scale
        if i + 1 < len(all_pts):
            dx = all_pts[i + 1][0] - all_pts[i][0]
            dy = all_pts[i + 1][1] - all_pts[i][1]
            _len = max(math.sqrt(dx * dx + dy * dy), 1e-6)
            nx, ny = -dy / _len, dx / _len
            sc = 6
            sd.arc((x0 - sc + nx * 8, y0 - sc + ny * 8,
                    x0 + sc + nx * 8, y0 + sc + ny * 8),
                   200, 340, fill=(255, 255, 255, 120), width=2)

    # 整体 squircle alpha
    chrome.putalpha(icon_a)

    # --- 6. 外投影 + 合成画布 ---
    canvas = Image.new("RGBA", (F + 2 * PAD, F + 2 * PAD), (0, 0, 0, 0))
    osh = Image.new("RGBA", (F, F), (36, 10, 48, 255))
    osh.putalpha(icon_a.point(lambda v: v * 150 // 255))
    osh = osh.filter(ImageFilter.GaussianBlur(22))
    canvas.alpha_composite(osh, (PAD, PAD + 20))
    canvas.alpha_composite(chrome, (PAD, PAD))

    path = f"{OUT}/4_mac_app_icon.png"
    canvas.save(path)
    print("wrote", path)


if __name__ == "__main__":
    draw_sprite_cute()
    draw_sprite_minimal()
    draw_ghibli_dragon()
    draw_mac_app_icon()
