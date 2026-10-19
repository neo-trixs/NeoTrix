#!/bin/zsh
# type-atomic.sh <app进程名> <x> <y> <文本> — 原子输入往返（防 stovepipe）
#
# raise → verify frontmost → click 输入区 → keystroke 文本 → Return
#   全部在同一次 osascript 内完成：中途被抢焦点时不降级、不把键打进别的 app。
#   （实证：一次未原子的击键落进了 Clash Verge。）
#   成功：打印点击命中的元素名；raise 失败：FRONTMOST-FAIL（未输入任何字符）。
#
# 注意：<文本> 不支持双引号与反斜杠（osascript 字符串转义）；需要时改用手工脚本。
APP=$1
X=$2
Y=$3
TXT=$4
if [[ -z "$APP" || -z "$X" || -z "$Y" ]]; then
  echo "usage: type-atomic.sh <app进程名> <x> <y> <文本>" >&2
  exit 2
fi
osascript \
  -e 'tell application "System Events"' \
  -e "set frontmost of process \"$APP\" to true" \
  -e 'delay 0.5' \
  -e "if not (frontmost of process \"$APP\") then return \"FRONTMOST-FAIL\"" \
  -e "set hit to (click at {$X, $Y})" \
  -e 'delay 0.25' \
  -e "keystroke \"$TXT\"" \
  -e 'delay 0.2' \
  -e 'key code 36' \
  -e 'return hit' \
  -e 'end tell'
