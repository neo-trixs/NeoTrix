#!/bin/sh
# 主稿 → macOS 全尺寸 iconset → icns（单源派生，禁止各平台各画一份）。
# 用法: ./make_iconset.sh   （在脚本目录内执行）
set -eu
cd "$(dirname "$0")"
M=master-1024.png
[ -f "$M" ] || { echo "缺主稿 $M（先跑 python3 draw_app_icon.py）" >&2; exit 1; }
rm -rf app.iconset && mkdir app.iconset
sips -z 16 16   "$M" --out app.iconset/icon_16x16.png      >/dev/null
sips -z 32 32   "$M" --out app.iconset/icon_16x16@2x.png   >/dev/null
sips -z 32 32   "$M" --out app.iconset/icon_32x32.png      >/dev/null
sips -z 64 64   "$M" --out app.iconset/icon_32x32@2x.png   >/dev/null
sips -z 128 128 "$M" --out app.iconset/icon_128x128.png    >/dev/null
sips -z 256 256 "$M" --out app.iconset/icon_128x128@2x.png >/dev/null
sips -z 256 256 "$M" --out app.iconset/icon_256x256.png    >/dev/null
sips -z 512 512 "$M" --out app.iconset/icon_256x256@2x.png >/dev/null
sips -z 512 512 "$M" --out app.iconset/icon_512x512.png    >/dev/null
cp "$M" app.iconset/icon_512x512@2x.png
iconutil -c icns app.iconset -o NeoTrix.icns
# 尺寸链校验（少一张即失败：图标集是尺寸链不是"一张图"）
n=$(ls app.iconset | wc -l | tr -d ' ')
[ "$n" = "10" ] || { echo "iconset 应为 10 件，实际 $n" >&2; exit 1; }
echo "ok: app.iconset(10) + NeoTrix.icns ($(stat -f%z NeoTrix.icns) bytes)"
