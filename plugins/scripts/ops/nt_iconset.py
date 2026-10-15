#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "pillow",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""nt_iconset —— 把 neotrix 单线符号渲染成 macOS .iconset。

用法:
  python3 scripts/ops/nt_iconset.py --svg <symbol.svg> --out <dir> [--bg RRGGBB]

macOS app icon 规范:
  · 圆角方形底（squircle 近似，radius = 22.37%），**不透明**（系统按
    圆角遮罩裁切，故底色必须是实色，不能透明）。
  · 尺寸链 16/32/128/256/512 + @2x，共 10 张 PNG + Contents.json。
  · 描边在 16px 下只剩 ~1.07px（1.6/24×16），对比不足 ⇒ 16px 走
    `--stroke` 放大变体，其余尺寸用原描边。

⚠️ cairosvg 的 -W/-H 不保证精确尺寸（viewBox 存在时按 intrinsic 比例），
  渲染后**必须 resize 到目标尺寸**再合成，否则 putalpha 会因尺寸不匹配报错。
"""
from __future__ import annotations
import argparse, json, os, subprocess, sys
from PIL import Image, ImageDraw

SIZES = [(16, "icon_16x16.png", "1x"), (32, "icon_16x16@2x.png", "2x"),
         (32, "icon_32x32.png", "1x"), (64, "icon_32x32@2x.png", "2x"),
         (128, "icon_128x128.png", "1x"), (256, "icon_128x128@2x.png", "2x"),
         (256, "icon_256x256.png", "1x"), (512, "icon_256x256@2x.png", "2x"),
         (512, "icon_512x512.png", "1x"), (1024, "icon_512x512@2x.png", "2x")]
MACOS_RADIUS = 0.2237


def parse_rgb(s: str) -> tuple:
    s = s.lstrip("#")
    if len(s) != 6:
        raise SystemExit(f"--bg 需要 RRGGBB，收到 {s!r}")
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


def render(svg: str, size: int, stroke: float | None = None) -> Image.Image:
    """渲染 SVG 到精确 size×size。stroke 非空时生成临时粗描边 SVG。"""
    if stroke is None:
        tmp = f"/tmp/nt_iconset_{os.getpid()}.svg"
        with open(tmp, "w") as f:
            f.write(svg)
    else:
        tmp = f"/tmp/nt_iconset_{os.getpid()}_{stroke}.svg"
        with open(tmp, "w") as f:
            f.write(svg.replace('stroke-width="1.6"', f'stroke-width="{stroke}"'))
    out = f"/tmp/nt_iconset_{os.getpid()}_{size}.png"
    subprocess.run(["/opt/homebrew/bin/cairosvg", tmp, "-o", out,
                    "-W", str(size), "-H", str(size)], check=True)
    im = Image.open(out).convert("RGBA")
    if im.size != (size, size):
        im = im.resize((size, size), Image.LANCZOS)
    return im


def make_iconset(svg: str, outdir: str, bg: tuple, small_stroke: float) -> None:
    os.makedirs(outdir, exist_ok=True)
    images = []
    for size, fname, scale in SIZES:
        # 16px 用粗描边变体，其余用原描边
        stroke = small_stroke if size == 16 else None
        t = render(svg, size, stroke)
        base = Image.new("RGBA", (size, size), bg + (255,))
        mask = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        md = ImageDraw.Draw(mask)
        md.rounded_rectangle([0, 0, size - 1, size - 1],
                             radius=int(size * MACOS_RADIUS), fill=(255, 255, 255, 255))
        comp = Image.alpha_composite(base, t)
        comp.putalpha(mask.split()[3])
        comp.convert("RGB").save(os.path.join(outdir, fname))
        s = size if scale == "1x" else size // 2
        images.append({"idiom": "mac", "size": f"{s}x{s}",
                       "filename": fname, "scale": scale})
    json.dump({"images": images, "info": {"author": "xcode", "version": 1}},
              open(os.path.join(outdir, "Contents.json"), "w"), indent=2)
    print(f"✓ {os.path.basename(outdir)}  ({len(SIZES)} PNG + Contents.json)")


def selftest():
    # L2 语义：parse_rgb 真值表 + SIZES 尺寸链完整性（纯逻辑，无文件/渲染）。
    assert parse_rgb("F3EDE3") == (243, 237, 227)
    assert parse_rgb("#00ff00") == (0, 255, 0)
    try:
        parse_rgb("12345")
    except SystemExit:
        pass
    else:
        raise AssertionError("非法 bg 未拒绝")
    assert len(SIZES) == 10
    assert sorted(s for s, _, _ in SIZES) == [16, 32, 32, 64, 128, 256, 256, 512, 512, 1024]
    assert len({f for _, f, _ in SIZES}) == 10
    assert MACOS_RADIUS == 0.2237
    print("selftest ok: parse_rgb 真值表 + SIZES 链完整")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true", help="L2 自测（ADR 接缝契约）")
    ap.add_argument("--svg", required=False, default="")
    ap.add_argument("--out", required=False, default="")
    ap.add_argument("--bg", default="F3EDE3", help="底色 RRGGBB（默认 surface2 #F3EDE3）")
    ap.add_argument("--small-stroke", type=float, default=3.2,
                    help="16px 变体描边宽度（默认 3.2，补偿小尺寸）")
    a = ap.parse_args()
    if a.selftest:
        selftest()
        return 0
    if not a.svg:
        # --svg/--out 原为 required=True；改为显式校验以便 --selftest 单独可跑，
        # 缺参仍 exit 2（行为与原 required 一致）。
        ap.error("--svg 必填")
    if not a.out:
        ap.error("--out 必填")
    svg = open(a.svg).read()
    make_iconset(svg, a.out, parse_rgb(a.bg), a.small_stroke)
    return 0


if __name__ == "__main__":
    sys.exit(main())
