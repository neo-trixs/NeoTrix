#!/usr/bin/env bash
# 探针：在临时根里放一份「指向已删除文件」的豁免基线，
# --strict 必须判红（STALE）；把那条换成仍存在的文件后必须判绿。
# 全程只在临时目录里动，不碰仓库内任何文件。
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
GATE="plugins/scripts/ops/nt_exempt_audit.py"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/nt_exempt_audit_probe.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

cd "$ROOT" || exit 1

mkdir -p "$TMP/crates/demo/src" "$TMP/plugins/scripts"
: >"$TMP/crates/demo/src/live.rs"

# 死态：基线里挂着已删除的文件
printf '# probe\ncrates/demo/src/ghost.rs\t1\t已删除\n' \
  >"$TMP/plugins/scripts/decor-noise-baseline.txt"
OUT="$(python3 "$GATE" --root "$TMP" --strict 2>&1)"
RC=$?
if [ "$RC" -ne 1 ]; then
  echo "probe FAIL: 死条目未被判红（rc=${RC}，期望 1）"
  echo "$OUT" | tail -3
  exit 1
fi
case "$OUT" in
  *ghost.rs*) ;;
  *)
    echo "probe FAIL: 判红了但没指名死条目"
    exit 1
    ;;
esac

# 活态：同一份基线换成仍存在的文件
printf '# probe\ncrates/demo/src/live.rs\t1\t待清理\n' \
  >"$TMP/plugins/scripts/decor-noise-baseline.txt"
python3 "$GATE" --root "$TMP" --strict >/dev/null 2>&1
if [ $? -ne 0 ]; then
  echo "probe FAIL: 活条目被判红（假阳性）"
  exit 1
fi
echo "probe ok: 死豁免 ⇒ FAIL 且指名；活豁免 ⇒ PASS"
exit 0
