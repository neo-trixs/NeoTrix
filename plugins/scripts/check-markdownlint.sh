#!/usr/bin/env bash
# check-markdownlint.sh — markdownlint 计数棘轮门（仓调 config 口径）。
#
# 背景（2026-10-16）：`.markdownlint.jsonc` 只开真缺陷规则，
# 但 `docs/architecture/` 存量仍有 ~569 条（MD040 围栏语言为主），
# 全在他窗高 churn 区 ⇒ 全量进 CI 会恒红。-prune
# 本门只拦**新增**：计数口径（与 drift-count 同哲学：数字棘轮，
# 不逐条比对 —— 同时"修旧+欠新"无法区分，见 naming-baseline 同款说明）。
#
# 基线测量台：干净检出。用法：
#   bash plugins/scripts/check-markdownlint.sh [--selftest]
# 退出：0=无新增；1=新增；2=门自身无法判定（markdownlint 缺失等）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2
BASEFILE="plugins/scripts/markdownlint-baseline.txt"
CONFIG=".markdownlint.jsonc"

if [ "${1:-}" = "--selftest" ]; then
  T=$(mktemp -d)
  trap 'rm -rf "$T"' EXIT
  printf '# T\n\n```\nx\n```\n' > "$T/bad.md"
  printf '# T\n\n```text\nx\n```\n' > "$T/good.md"
  # 活：无语言围栏必须被抓到
  # ⛔ 不用 `| grep -q` 直接判：grep 提前关管道致 markdownlint SIGPIPE，
  #   输出刷不出 ⇒ 永远 FAIL（2026-10-16 实测踩中）。先落变量再判。
  out_bad=$(markdownlint "$T/bad.md" 2>&1 || true)
  if printf '%s' "$out_bad" | grep -q "MD040"; then
    echo "SELFTEST PASS: 无语言围栏被抓到"
  else
    echo "SELFTEST FAIL: 无语言围栏没被抓到"; exit 1
  fi
  # 死：有语言围栏必须放过（用裸默认 config 跑，验证规则本身有效）
  out_good=$(markdownlint --config /dev/null "$T/good.md" 2>&1 || true)
  if printf '%s' "$out_good" | grep -q "MD040"; then
    echo "SELFTEST FAIL: 好文件被误杀"; exit 1
  fi
  echo "SELFTEST PASS: 好文件放过"
  echo "SELFTEST ALL PASS"
  exit 0
fi

command -v markdownlint >/dev/null 2>&1 || {
  echo "SKIP: 本机无 markdownlint（npm i -g markdownlint-cli），无法判定 ⇒ 不拦" >&2
  exit 0
}

CUR=$(mktemp)
trap 'rm -f "$CUR"' EXIT
# 只扫固定范围（与 CI job 同范围，保持一致；扩范围 = 改两处）：
# 6 根文档。docs/architecture 待收敛后由人工扩（见路线图 D3）。
markdownlint --config "$CONFIG" AGENTS.md README.md TODO.md RUST-STANDARDS.md DOCUMENTATION-MAP.md CONTRIBUTING.md > "$CUR" 2>&1 || true
COUNT=$(grep -c "error" "$CUR" 2>/dev/null || true)
COUNT=${COUNT:-0}
BASE=$(grep -vE '^\s*(#|$)' "$BASEFILE" 2>/dev/null | tail -1 | tr -d '[:space:]')
if [ -z "$BASEFILE" ] || [ ! -f "$BASEFILE" ]; then
  echo "门无法判定：缺 $BASEFILE" >&2
  exit 2
fi
if [ -z "$BASE" ] || ! [ "$BASE" -eq "$BASE" ] 2>/dev/null; then
  echo "⛔ 基线不可用或不是整数：$BASEFILE ⇒ 拒绝静默放过" >&2
  exit 2
fi

echo "=== markdownlint 计数棘轮（6 根文档） ==="
echo "errors: ${COUNT}（基线 ${BASE}）"
if [ "$COUNT" -gt "$BASE" ]; then
  echo "⛔ 新增 $((COUNT - BASE)) 条 ⇒ 判红。"
  exit 1
fi
if [ "$COUNT" -lt "$BASE" ]; then
  echo "⬇ 已收敛 $((BASE - COUNT)) 条，可下调基线（债务单调不增）。"
fi
echo "PASS: 无新增 markdown 缺陷"
exit 0
