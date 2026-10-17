#!/usr/bin/env bash
# check-hook-health.sh — 门自己是否在跑的门（2026-10-14 立）。
#
# 病因（实测）：`.githooks/pre-commit` 迁移后 13 处旧 `scripts/` 路径全被
# `[ -x ]` / `[ -f ]` 守卫吞掉 —— 整套提交门零执行，而非"全绿"；
# 已安装的 `.git/hooks/pre-commit` 是指向已删路径的悬空 symlink。
# 静默跳过比报错更贵：人以为"钩子扫过了确实没有"。
#
# 判据：
#   G1 守卫目标存在：hook 里 `[ -x P ]` / `[ -f P ]` 的每个字面量 P 都必须存在
#      （变量/动态路径跳过，只判字面量；缺失即"门看着有、实际没跑" ⇒ 红）。
#   G2 裸调用可达：hook 里直接执行的 `plugins/...` / `scripts/...`
#      路径必须存在（防无守卫的裸调 drift）。
#   G3 本机装机（advisory，只提示）：`.git/hooks/*` 的 symlink 必须可解析；
#      CI 新检出无装机概念，缺失只提示不红。
#
# 只读（除 --selftest 的 mktemp）。bash-3.2-safe。
# 用法：bash plugins/scripts/check-hook-health.sh [--strict] [--selftest]
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
HOOK="$ROOT/.githooks/pre-commit"
STRICT=0
SELFTEST=0
for a in "$@"; do
  case "$a" in
    --strict) STRICT=1 ;;
    --selftest) SELFTEST=1 ;;
    *) echo "unknown arg: $a" >&2; exit 2 ;;
  esac
done

# ── selftest：合成 hook 证明两门都能失败 ──
if [ "$SELFTEST" -eq 1 ]; then
  T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
  mkdir -p "$T/.githooks" "$T/plugins/scripts"
  printf '#!/bin/bash\nif [ -x plugins/scripts/real.sh ]; then\n  plugins/scripts/real.sh\nfi\nif [ -f plugins/scripts/ghost.sh ]; then\n  echo hi\nfi\nplugins/scripts/naked-ghost.sh\n' > "$T/.githooks/pre-commit"
  printf '#!/bin/bash\necho ok\n' > "$T/plugins/scripts/real.sh"
  out=$(HOOK_FILE="$T/.githooks/pre-commit" HOOK_ROOT="$T" bash "$0" 2>&1); rc=$?
  echo "$out" | grep -q "ghost.sh" || { echo "SELFTEST FAIL: 缺失守卫目标未报"; exit 1; }
  echo "$out" | grep -q "naked-ghost.sh" || { echo "SELFTEST FAIL: 裸调用不可达未报"; exit 1; }
  [ "$rc" -ne 0 ] || { echo "SELFTEST FAIL: 有违规却 exit 0"; exit 1; }
  # 全修好 ⇒ 绿
  printf '#!/bin/bash\nif [ -x plugins/scripts/real.sh ]; then\n  plugins/scripts/real.sh\nfi\n' > "$T/.githooks/pre-commit"
  out2=$(HOOK_FILE="$T/.githooks/pre-commit" HOOK_ROOT="$T" bash "$0" 2>&1); rc2=$?
  [ "$rc2" -eq 0 ] || { echo "SELFTEST FAIL: 修好后仍红"; echo "$out2"; exit 1; }
  echo "SELFTEST PASS: 缺失守卫/裸调用必红，修好必绿"
  exit 0
fi

HOOK_FILE="${HOOK_FILE:-$HOOK}"
HOOK_ROOT="${HOOK_ROOT:-$ROOT}"
[ -f "$HOOK_FILE" ] || { echo "ERROR: hook 文件不存在: ${HOOK_FILE}（门自身无法判定）"; exit 2; }

FAIL=0
# G1：守卫目标
guards=$(rg -o '\[ -[xf] [A-Za-z0-9_./$~+-]+' "$HOOK_FILE" 2>/dev/null | sed 's/^\[ -[xf] //' | sort -u || true)
while IFS= read -r g; do
  [ -n "$g" ] || continue
  case "$g" in
    *'$'*|*"'"*|*"?"*|*'*'*) continue ;;  # 变量/动态路径：判不了，跳过（明示）
    # 注：末项 `*'*'*` 匹配的是字面 `*`（glob 路径同样无法 `[ -e ]` 验证）。
    # 它恰好是旧写法"误打误撞"覆盖住的唯一正确部分，予以保留。
    # ⛔ 2026-10-15 修：原来写的是 `*'$'*|*'*'*|*'?*'`，但在 case 模式里
    #   `'*'` 解析成字面 `*`（引号把星号"吃"成了字面量），`'?*'` 解析成
    #   字面两字符 `?*` —— 于是含 `'` / 单独 `?` 的路径**没被跳过**，
    #   而是被 `[ -e ]` 字面检查（shellcheck SC2221/SC2222 先报出重叠）。
    #   实测：`a'b` 与 `a?b` 旧写法下走 CHECK，新写法走 SKIP。
  esac
  if [ ! -e "$HOOK_ROOT/$g" ]; then
    echo "VIOLATION(G1): 守卫目标不存在 ⇒ 该段门静默跳过: $g"
    FAIL=1
  fi
done <<EOF
$guards
EOF
# G2：裸调用（有守卫复核的不重复报：只查未被 G1 覆盖的行）
calls=$(rg -o '(^|[" ;])(plugins|scripts)/[A-Za-z0-9_./-]+\.(sh|py|mjs)' "$HOOK_FILE" 2>/dev/null | sed -E 's/^[" ;]//' | sort -u || true)
while IFS= read -r c; do
  [ -n "$c" ] || continue
  if [ ! -e "$HOOK_ROOT/$c" ]; then
    echo "VIOLATION(G2): 裸调用不可达: $c"
    FAIL=1
  fi
done <<EOF
$calls
EOF
[ "$FAIL" -eq 0 ] && echo "ok: hook 守卫目标与裸调用全可达"
# G3：本机装机（advisory）
if [ -d "$HOOK_ROOT/.git/hooks" ]; then
  for h in "$HOOK_ROOT"/.git/hooks/*; do
    [ -e "$h" ] || continue
    if [ -L "$h" ] && [ ! -e "$h" ]; then
      echo "advisory(G3): 已安装 hook 悬空（本地装机问题，CI 不判）: $h -> $(readlink "$h")"
    fi
  done
fi
if [ "$FAIL" -ne 0 ]; then
  echo "FAIL: hook 有门没在跑（见上）。修法：改指新路径，或删已废段。"
  [ "$STRICT" -eq 1 ] && exit 1
  exit 1
fi
echo "PASS: hook 健康（守卫/调用全可达）"
exit 0
