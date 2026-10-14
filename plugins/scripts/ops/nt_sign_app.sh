#!/usr/bin/env bash
# 给 NeoBot.app 补上**包级**签名。
#
# ⭐ 为什么需要这一步（实测，非理论）：
#   `cargo tauri build --bundles app` 产出的 .app 里，**只有 Mach-O 的
#   linker 签名**，⛔ 没有 `Contents/_CodeSignature/CodeResources`
#   ⇒ `codesign -dv` 显示 "adhoc" 看着像签了，
#   ⛔ 但 `spctl -a -vvv`（Gatekeeper 自己的检查器）直接判
#      「code has no resources but signature indicates they must be present」。
#   ⇒ 症状：本地双击能开（无 quarantine），⛔ 一旦拷到别的 Mac 就被拦。
#
# ⛔ 本脚本只做 **ad-hoc 签名**：能过本机，⛔ 过不了 Gatekeeper 分发
#   （那需要 Developer ID + 公证票，见 handoff 的「发布」一节）。
set -euo pipefail
APP="${1:?用法: nt_sign_app.sh <NeoBot.app 路径>}"
[ -d "$APP" ] || { echo "⛔ 不是目录：$APP" >&2; exit 2; }

before="$(spctl -a -vvv "$APP" 2>&1 || true)"
echo "签名前：$before"

codesign --force --sign - --timestamp=none "$APP"

echo "签名后："
codesign -dv "$APP" 2>&1 | grep -iE 'Identifier|Signature' || true
ls "$APP/Contents/_CodeSignature/" >/dev/null 2>&1 \
  && echo "✅ CodeResources 已生成（包级签名到位）" \
  || { echo "⛔ 仍无 _CodeSignature" >&2; exit 1; }
echo "ⓘ Gatekeeper 判定：$(spctl -a -vvv "$APP" 2>&1 || true)"
echo "   ⛔ rejected 是**预期**：ad-hoc 签名不等于分发签名。"
