#!/bin/zsh
# raise-click.sh <app进程名> <x> <y> — 原子点击探针（自证）
#
# raise → verify frontmost → click at {x,y}
#   成功：打印「被点中的元素名」（如 "radio button 插件 of tab group 设置分区 ..."）
#   raise 被抢焦点（用户在操作别的 app）：重试 4 次；仍失败打印 FRONTMOST-FAIL-4x
#   且**不点击**（⛔ 绝不盲点 —— 盲点会打进用户别的 app）。
#
# 判据：见 SKILL.md「核心判据」1/2/5。
#   · click at 只对带 press 动作的 AX 元素有效（button/radio/link）；
#     命中 static text / summary / 纯热区会报 -25208 ⇒ 换 cliclick（先 raise 确认）。
#   · 坐标 = 屏幕逻辑 pt（Retina 截图 px ÷ 2 + 窗口原点）。
APP=$1
X=$2
Y=$3
if [[ -z "$APP" || -z "$X" || -z "$Y" ]]; then
  echo "usage: raise-click.sh <app进程名> <x> <y>" >&2
  exit 2
fi
for i in {1..4}; do
  OUT=$(osascript \
    -e 'tell application "System Events"' \
    -e "set frontmost of process \"$APP\" to true" \
    -e 'delay 0.5' \
    -e "if not (frontmost of process \"$APP\") then return \"FRONTMOST-FAIL\"" \
    -e "return (click at {$X, $Y})" \
    -e 'end tell' 2>&1)
  if [[ "$OUT" != "FRONTMOST-FAIL" ]]; then
    echo "$OUT"
    exit 0
  fi
  sleep 0.7
done
echo "FRONTMOST-FAIL-4x"
exit 1
