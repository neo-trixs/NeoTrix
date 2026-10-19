#!/bin/bash
# 探针：check-action-contract.sh 必须能失败（死态×2 + 活态×1 契约）
#
# 三要素（见 probes/_lib.sh 契约）：注入已知违规 → 跑门 → 断言门变红 → 清理。
# 与既有探针的差别：**不碰仓库文件** —— 门支持 $1 指向 action.yml 副本，
# 全部注入发生在 mktemp 副本上 ⇒ 无 .bak/还原窗口（并发更安全）。
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT" || exit 2

GATE="plugins/scripts/check-action-contract.sh"
SRC=".github/actions/neotrix-action/action.yml"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/nt-actprobe.XXXXXX")" || exit 2
trap 'rm -rf "$TMP"' EXIT

fail() { echo "PROBE-BROKEN: $*" >&2; exit 2; }

# 活态：原样必须绿（若此步红，先修门/契约，再谈探针）
if ! bash "$GATE" "$SRC" >/dev/null 2>&1; then
  fail "活态不绿：原 action.yml 未过契约门"
fi

# 死态①：注入历史死链 URL ⇒ 必须红（字形用变量拼装，探针自身不留字面串）
cp "$SRC" "$TMP/action.yml"
{
  echo ''
  echo '      # dead-link regression fixture'
  printf '      curl -fsSL https://raw.githubusercontent.com/%s/%s/main/scripts/install.sh\n' "neotrix" "neotrix"
} >> "$TMP/action.yml"
if bash "$GATE" "$TMP/action.yml" >/dev/null 2>&1; then
  fail "死态①未判红：注入死链 URL 后门仍 PASS（门是空的）"
fi

# 死态②：摘除两态标记 ⇒ 必须红
grep -v 'NEOTRIX_INSTALL_FROM_SOURCE' "$SRC" > "$TMP/action.yml"
if bash "$GATE" "$TMP/action.yml" >/dev/null 2>&1; then
  fail "死态②未判红：摘除两态标记后门仍 PASS"
fi

echo "OK check-action-contract 探针：活态绿 / 死态①死链红 / 死态②两态缺失红"
exit 0
