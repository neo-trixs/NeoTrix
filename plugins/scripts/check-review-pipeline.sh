#!/usr/bin/env bash
# check-review-pipeline.sh — Phase 1c 门（PLAN-CROSS-NODE-EVOLUTION §门5）。
#
# 判据：`nt_core_review_pipeline` 单测全绿 且 通过数 >= MIN_TESTS
# （should_converge 在 max_rounds 后为 true 由单测断言）。
# 编译失败 / 无 test result 行 ⇒ 红。
# --selftest：合成夹具自证（死态×2 判红，活态判绿）——新门先证明自己会失败。
#
# 用法：bash plugins/scripts/check-review-pipeline.sh [--selftest]
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
FILTER="nt_core_review_pipeline"
MIN_TESTS=7
SELFTEST=0
for a in "$@"; do
  case "$a" in
    --selftest) SELFTEST=1 ;;
    *)
      echo "unknown arg: $a" >&2
      exit 2
      ;;
  esac
done

JUDGE_MSG=""
judge() {
  local out="$1" line passed
  JUDGE_MSG=""
  line=$(printf '%s\n' "$out" | grep -E 'test result:' | head -1)
  [ -n "$line" ] || {
    JUDGE_MSG="no 'test result:' line（编译失败？）"
    return 1
  }
  printf '%s' "$line" | grep -q 'test result: ok\.' || {
    JUDGE_MSG="not ok: $line"
    return 1
  }
  passed=$(printf '%s' "$line" | sed -n 's/.*test result: ok\. \([0-9][0-9]*\) passed.*/\1/p')
  [ -n "$passed" ] || {
    JUDGE_MSG="unparsable passed count"
    return 1
  }
  [ "$passed" -ge "$MIN_TESTS" ] || {
    JUDGE_MSG="passed=$passed < min=$MIN_TESTS"
    return 1
  }
  JUDGE_MSG="passed=$passed >= $MIN_TESTS, 0 failed"
  return 0
}

if [ "$SELFTEST" -eq 1 ]; then
  judge "test result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out" &&
    {
      echo "SELFTEST FAIL: 死态（有 failed）被判绿"
      exit 1
    }
  judge "test result: ok. $((MIN_TESTS - 1)) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out" &&
    {
      echo "SELFTEST FAIL: 死态（数量不足）被判绿"
      exit 1
    }
  judge "test result: ok. $MIN_TESTS passed; 0 failed; 0 ignored; 0 measured; 0 filtered out" ||
    {
      echo "SELFTEST FAIL: 活态被判红（${JUDGE_MSG}）"
      exit 1
    }
  echo "SELFTEST PASS: 死态×2 判红 + 活态判绿"
  exit 0
fi

OUT=$(cd "$ROOT" && cargo test -p neotrix --lib -- "$FILTER" 2>&1) || true
if judge "$OUT"; then
  echo "PASS: $FILTER — $JUDGE_MSG"
else
  echo "FAIL: $FILTER — $JUDGE_MSG"
  printf '%s\n' "$OUT" | grep -E '^error|FAILED' | head -5
  exit 1
fi
