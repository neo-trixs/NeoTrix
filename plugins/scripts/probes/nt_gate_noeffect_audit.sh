#!/usr/bin/env bash
# 探针：给「判据未生效」审计器注入一条**恒返回 0** 的假门声明，
# 它必须被标成「假绿候选」；移除注入后必须回到 0 假绿。
# 全程只在临时目录里动，不碰仓库内任何文件。
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
GATE="plugins/scripts/ops/nt_gate_noeffect_audit.py"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/nt_noeffect_probe.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

cd "$ROOT" || exit 1

mkdir -p "$TMP/plugins/scripts" "$TMP/fake"
# 假门：恒返回 0（正是「判据没生效却报绿」的那种门）
cat >"$TMP/fake/always_green.py" <<'PY'
print("PASS")
PY

# 活态行：真门在空根上判「判据未生效」⇒ 非 0
printf 'plugins/scripts/ops/nt_domain_prefix.py\tpython3 {GATE} --root /tmp/nt_noeffect_empty_root --registry /tmp/nt_noeffect_empty_root/.neotrix/capability_registry.json\t活态\n' \
  >"$TMP/plugins/scripts/gate-noeffect.tsv"

OUT="$(python3 "$GATE" --root "$TMP" --json 2>&1)"
FG="$(printf '%s' "$OUT" | python3 -c 'import sys,json; print(json.load(sys.stdin)["false_green"])')"
if [ "$FG" != "0" ]; then
  echo "probe FAIL: 对照组已有假绿候选（false_green=$FG）"
  exit 1
fi

# 注入：加一条恒 0 的假门声明
printf '%s\tpython3 {GATE}\t死态（恒 0）\n' "$TMP/fake/always_green.py" \
  >>"$TMP/plugins/scripts/gate-noeffect.tsv"

OUT="$(python3 "$GATE" --root "$TMP" --json 2>&1)"
FG="$(printf '%s' "$OUT" | python3 -c 'import sys,json; print(json.load(sys.stdin)["false_green"])')"
if [ "$FG" != "1" ]; then
  echo "probe FAIL: 注入后 false_green=${FG}（期望 1）"
  printf '%s' "$OUT" | tail -3
  exit 1
fi
case "$OUT" in
  *always_green.py*) ;;
  *)
    echo "probe FAIL: 判出假绿但没指名那条声明"
    exit 1
    ;;
esac
echo "probe ok: 恒 0 的假门声明 ⇒ 被判为假绿候选；对照组 ⇒ 0 假绿"
exit 0
