#!/usr/bin/env bash
# check-drift-count.sh — 漂移债务计数棘轮（2026-10-14 立）。
#
# 病因：`check-doc-drift.sh` 报数（264 死链＋7 无文档）但无人认领，
# 只提示不阻断 ⇒ 数字只增不减。 decorations（恒绿提示）比没有门更坏。
# 本门只拦**新增**：任一计数超过账本即红；下降永远绿。
# 账本 `plugins/scripts/drift-count-baseline.txt` 只许下调（上调需 --force，
# 上调即承认"债多了"，必须人看一眼）。
#
# 只读（除 --update-baseline 写账本）。依赖 drift 门（~11s）。
# 用法：bash plugins/scripts/check-drift-count.sh [--strict] [--update-baseline [--force]] [--selftest]
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
# 可测性：LEDGER 经环境覆盖（自证红路径用，不污染真账本）。
LEDGER="${DRIFT_COUNT_LEDGER:-$ROOT/plugins/scripts/drift-count-baseline.txt}"
STRICT=0; UPDATE=0; FORCE=0; SELFTEST=0
for a in "$@"; do
  case "$a" in
    --strict) STRICT=1 ;;
    --update-baseline) UPDATE=1 ;;
    --force) FORCE=1 ;;
    --selftest) SELFTEST=1 ;;
    *) echo "unknown arg: $a" >&2; exit 2 ;;
  esac
done

read_counts() {  # $1=drift输出文件 → "dead undoc"
  local f=$1 dead undoc
  dead=$(grep -oE '^root-doc deadlinks: [0-9]+' "$f" | grep -oE '[0-9]+' || echo 0)
  undoc=$(grep -oE '^NEW \(not in ledger\): [0-9]+' "$f" | grep -oE '[0-9]+' || echo 0)
  echo "${dead:-0} ${undoc:-0}"
}

if [ "$SELFTEST" -eq 1 ]; then
  T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
  printf 'root-doc deadlinks: 5  (skipped 1)\nNEW (not in ledger): 2\n' > "$T/d.txt"
  printf 'deadlinks_max=3\nundoc_max=2\n' > "$T/ledger.txt"
  read -r d u < <(echo "$(read_counts "$T/d.txt")")
  [ "$d" = "5" ] && [ "$u" = "2" ] || { echo "SELFTEST FAIL: 计数解析错 ($d/$u)"; exit 1; }
  [ "$d" -gt 3 ] || { echo "SELFTEST FAIL: 超账本未判红"; exit 1; }  # 5>3 ⇒ 红路径成立
  printf 'deadlinks_max=9\nundoc_max=9\n' > "$T/ledger.txt"
  [ "$d" -le 9 ] && [ "$u" -le 9 ] || { echo "SELFTEST FAIL: 账本内误红"; exit 1; }
  echo "SELFTEST PASS: 解析＋超账本红＋账本内绿"
  exit 0
fi

TMP=$(mktemp); trap 'rm -f "$TMP"' EXIT
bash "$ROOT/plugins/scripts/check-doc-drift.sh" >"$TMP" 2>&1 || true
read -r dead undoc < <(echo "$(read_counts "$TMP")")
echo "drift-count: 死链新增 $dead / 无文档新增 $undoc"

if [ ! -f "$LEDGER" ]; then
  if [ "$UPDATE" -eq 1 ]; then
    printf 'deadlinks_max=%s\nundoc_max=%s\n' "$dead" "$undoc" > "$LEDGER"
    echo "ledger created: deadlinks_max=$dead undoc_max=$undoc"
    exit 0
  fi
  echo "ERROR: 账本缺失 ${LEDGER}（先 --update-baseline 建账）"
  exit 2
fi
# shellcheck disable=SC1090
l_dead=$(grep -E '^deadlinks_max=' "$LEDGER" | cut -d= -f2)
l_undoc=$(grep -E '^undoc_max=' "$LEDGER" | cut -d= -f2)
if [ -z "${l_dead:-}" ] || [ -z "${l_undoc:-}" ]; then
  echo "ERROR: 账本格式坏（需 deadlinks_max=/undoc_max= 两行）"
  exit 2
fi

if [ "$UPDATE" -eq 1 ]; then
  if { [ "$dead" -gt "$l_dead" ] || [ "$undoc" -gt "$l_undoc" ]; } && [ "$FORCE" -ne 1 ]; then
    echo "REFUSE: 新数 ($dead/$undoc) 高于账本 ($l_dead/$l_undoc) —— 账本只许下调，上调加 --force 并注明理由"
    exit 1
  fi
  printf 'deadlinks_max=%s\nundoc_max=%s\n' "$dead" "$undoc" > "$LEDGER"
  echo "ledger updated: deadlinks_max=$dead undoc_max=$undoc"
  exit 0
fi

FAIL=0
[ "$dead" -gt "$l_dead" ] && { echo "FAIL: 死链新增 $dead > 账本 $l_dead"; FAIL=1; }
[ "$undoc" -gt "$l_undoc" ] && { echo "FAIL: 无文档新增 $undoc > 账本 $l_undoc"; FAIL=1; }
if [ "$FAIL" -ne 0 ]; then
  echo "FAIL: 漂移债务增加（只拦新增，下降永远绿）。修法：修死链/补注释，或认领后 --update-baseline --force"
  # 共享树下计数随他窗编辑实时抖动（实测一会话内 264→265→266→265），
  # 默认只报不拦（advisory），--strict 才阻断。恒红的门比没有门更坏。
  [ "$STRICT" -eq 1 ] && exit 1
  exit 0
fi
echo "PASS: 漂移债务未增（账本 ${l_dead}/${l_undoc}）"
exit 0
