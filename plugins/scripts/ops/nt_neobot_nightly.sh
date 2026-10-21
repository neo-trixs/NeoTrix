#!/usr/bin/env bash
# nt_neobot_nightly.sh —— 真窗 e2e 的**夜间窗口**跑法（2026-10-21 路线 2.3）
#
# ## 为什么要有它（现状缺口）
#
# 真窗探针（plugins/scripts/ops/nt_neobot_realprobe.py）要**抢前台 + 真鼠标 + 粘贴**
# ⇒ 纪律是「GUI 空闲才跑」⇒ 守门器（nt_neobot_e2e_watch.py）一直等空闲
# ⇒ 经常一整天排不上 ⇒ 真窗面的回归**只能靠人盯着跑**。
# 路线 2.3 的要求：**不等空闲 ⇒ 定时跑**（夜间窗口），且**失败要进 TODO 而不是静默**。
#
# ## 三条硬约定
#
# ① **锁**：同一时刻只跑一份（`mkdir` 原子锁 + PID 存活检查）。
#    真窗 e2e 会抢前台 ⇒ 两份并行会互相踩（AX 点击打到对方的窗口）。
#    拿不到锁 ⇒ 本轮**跳过**（明确写进状态文件，退出码 4），不是「过」。
# ② **产出 report.md**：无论成败，探针的 `report.md` 都拷到固定位置（OUT_DIR/report.md）。
# ③ **失败不静默**：失败结论写进
#    - `OUT_DIR/status.json`（机器可读 ⇒ CI/门能读）
#    - `OUT_DIR/status.md`（人可读）
#    - `OUT_DIR/TODO-ITEM.md`（**待登记进 TODO.yml 的条目草稿**）
#    ⛔ **本脚本不写 TODO.yml**（那是协调者统一维护的单一数据源）。
#    但「静默」被禁：草稿落在固定路径 + 退出码非 0 + 日志里点名要登记什么。
#
# ## 输出位置（可被 CI/门读到的位置）
#
# 默认 `OUT_DIR = ${NEOBOT_NIGHTLY_DIR:-$HOME/.neobot-nightly}`：
# 固定、可预测、跨重启存在（在仓库外 ⇒ 不污染 git 工作树）。
# CI/门想消费它：`bash plugins/scripts/ops/nt_neobot_nightly.sh --status`
# （上次红 ⇒ 退出码 1；没跑过 ⇒ 退出码 2）。
#
# ## 用法
#
#   bash plugins/scripts/ops/nt_neobot_nightly.sh                # 跑一轮（窗口外自动跳过）
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --force        # 忽略夜间窗口，立即跑
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --no-wait      # 不等空闲，立即跑（会抢焦点）
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --check-only   # 只查状态（不跑）
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --status        # 打印上次结果（红 ⇒ rc=1）
#
# ## 退出码
#
#   0 = 真窗 e2e 全过
#   1 = 红了（断言失败）⇒ 已写 TODO-ITEM.md，须登记
#   2 = 测不了 / 没等到空闲（不是红，但也不是过）⇒ 已写状态
#   3 = 备料失败（编不出二进制 / 找不到探针）
#   4 = 已有一份在跑（锁）⇒ 本轮跳过（**不是过**）
#   5 = 用法错
set -uo pipefail

REPO="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
# 跑法脚本（默认仓库里的那个；可用环境变量指到别处 —— 便于自测假跑法）。
RUNNER_PY="${NEOBOT_NIGHTLY_RUNNER:-$REPO/plugins/scripts/ops/nt_neobot_e2e_run.py}"
OUT_DIR="${NEOBOT_NIGHTLY_DIR:-$HOME/.neobot-nightly}"
WINDOW="${NEOBOT_NIGHTLY_WINDOW:-22-07}"
FORCE=0
NO_WAIT=0
MODE="run"

usage() {
  echo "[usage] nt_neobot_nightly.sh [--force] [--no-wait] [--check-only] [--status] [--out-dir DIR]"
  exit 5
}

while [ $# -gt 0 ]; do
  case "$1" in
    --force)
      FORCE=1
      ;;
    --no-wait)
      NO_WAIT=1
      ;;
    --check-only)
      MODE="check"
      ;;
    --status)
      MODE="status"
      ;;
    --out-dir)
      shift
      [ $# -gt 0 ] || usage
      OUT_DIR="$1"
      ;;
    -h | --help)
      usage
      ;;
    *)
      echo "未知参数：$1"
      usage
      ;;
  esac
  shift
done

# ── 状态输出（机器可读 + 人可读 + 待登记的 TODO 条目）──────────────────
write_status() {
  # $1=outcome $2=rc $3=detail $4=evidence
  # 用 python3 落 JSON（自己拼字符串会踩引号/换行 ⇒ 产出不是合法 JSON）。
  local outcome="$1" rc="$2" detail="$3" evidence="$4"
  local ts
  ts="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
  mkdir -p "$OUT_DIR" || {
    echo "⛔ 建不了输出目录：$OUT_DIR"
    return 1
  }
  python3 - "$OUT_DIR/status.json" "$outcome" "$rc" "$detail" "$evidence" "$ts" <<'PY' || return 1
import json
import sys

path, outcome, rc, detail, evidence, ts = sys.argv[1:7]
with open(path, "w", encoding="utf-8") as fh:
    json.dump(
        {
            "at": ts,
            "outcome": outcome,
            "rc": int(rc),
            "detail": detail,
            "evidence": evidence,
            "report": path.replace("status.json", "report.md"),
        },
        fh,
        ensure_ascii=False,
        indent=2,
    )
    fh.write("\n")
PY
  {
    echo "# 夜间真窗 e2e 状态"
    echo
    echo "- 时间（UTC）：$ts"
    echo "- 结论：**$outcome**（rc=${rc}）"
    echo "- 说明：$detail"
    echo "- 取证目录：$evidence"
    echo "- 报告：$OUT_DIR/report.md"
  } >"$OUT_DIR/status.md"
}

write_todo_item() {
  # $1=outcome $2=rc $3=detail $4=evidence
  local outcome="$1" rc="$2" detail="$3" evidence="$4"
  local day
  day="$(date -u '+%Y-%m-%d')"
  {
    echo "# 待登记进 TODO.yml 的条目（草稿 —— 本脚本**不写** TODO.yml）"
    echo
    echo "夜间真窗 e2e 这一轮**没绿**（outcome=${outcome}，rc=${rc}）。"
    echo "按路线 2.3 的纪律：失败要进 TODO，不许静默。"
    echo
    echo '```yaml'
    echo "- id: neobot-nightly-realwindow-e2e-failure"
    echo "  title: '夜间真窗 e2e 红了：${outcome}（待查）'"
    echo "  status: pending"
    echo "  priority: high"
    echo "  created: '$day'"
    echo "  updated: '$day'"
    echo "  evidence: 夜间窗口真窗 e2e 跑出 ${outcome}（rc=${rc}）：$detail"
    echo "    ⇒ 取证：$evidence ；报告：$OUT_DIR/report.md"
    echo "    ⇒ 验收：把这一格修绿，或把判据改对（改判据要写明理由）。"
    echo '```'
  } >"$OUT_DIR/TODO-ITEM.md"
}

if [ "$MODE" = "status" ]; then
  if [ ! -f "$OUT_DIR/status.json" ]; then
    echo "没有跑过（找不到 $OUT_DIR/status.json）⇒ 不是「过」"
    exit 2
  fi
  cat "$OUT_DIR/status.json"
  if grep -q '"outcome": "pass"' "$OUT_DIR/status.json"; then
    exit 0
  fi
  exit 1
fi

# ── 夜间窗口（默认 22:00-07:00；窗口外跳过，但**写进状态**，不是静默）──
in_window() {
  local now start end
  now="$(date '+%H')"
  start="${WINDOW%-*}"
  end="${WINDOW#*-}"
  # 起点 <= 终点 ⇒ 同一天内；否则跨午夜（22-07）。
  if [ "$start" -le "$end" ]; then
    [ "$now" -ge "$start" ] && [ "$now" -lt "$end" ]
  else
    [ "$now" -ge "$start" ] || [ "$now" -lt "$end" ]
  fi
}

if [ "$MODE" = "run" ] && [ "$FORCE" -eq 0 ] && ! in_window; then
  echo "现在不在夜间窗口（${WINDOW}）⇒ 本轮跳过（不是「过」）。要现在跑：--force"
  write_status "skipped_out_of_window" 0 "不在夜间窗口 ${WINDOW}（用 --force 可跳过窗口判定）" ""
  exit 0
fi

if [ ! -f "$RUNNER_PY" ]; then
  echo "⛔ 找不到跑法脚本：$RUNNER_PY"
  exit 3
fi

# ── 锁（mkdir 原子；拿不到就跳过本轮，不排队）──────────────────────────
LOCK_DIR="$OUT_DIR/nightly.lock"
mkdir -p "$OUT_DIR" || {
  echo "⛔ 建不了输出目录：$OUT_DIR"
  exit 3
}
if ! mkdir "$LOCK_DIR" 2>/dev/null; then
  old_pid="$(cat "$LOCK_DIR/pid" 2>/dev/null || echo '?')"
  if [ "$old_pid" != "?" ] && kill -0 "$old_pid" 2>/dev/null; then
    echo "已有一份在跑（PID ${old_pid}）⇒ 本轮跳过（不是「过」）。"
    write_status "skipped_locked" 4 "已有一份夜间 e2e 在跑（PID ${old_pid}）" ""
    exit 4
  fi
  # 上一个实例死了但锁还在（机器重启/被 kill -9）⇒ 清掉重取。
  echo "发现残留锁（PID $old_pid 已不在）⇒ 清掉重取。"
  rm -rf "$LOCK_DIR"
  if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    echo "⛔ 取锁失败（另一份刚好抢先）⇒ 本轮跳过"
    write_status "skipped_locked" 4 "取锁失败（另一份刚好抢先）" ""
    exit 4
  fi
fi
echo $$ >"$LOCK_DIR/pid"
cleanup() {
  rm -rf "$LOCK_DIR"
}
trap cleanup EXIT INT TERM

RUN_ARGS=(--json)
if [ "$MODE" = "check" ]; then
  RUN_ARGS=(--check-only --json)
elif [ "$NO_WAIT" -eq 1 ]; then
  RUN_ARGS=(--no-wait --json)
fi

LOG="$OUT_DIR/last-run.log"
echo "夜间真窗 e2e 开始：$(date -u '+%Y-%m-%dT%H:%M:%SZ')（日志：${LOG}）"
python3 "$RUNNER_PY" "${RUN_ARGS[@]}" 2>&1 | tee "$LOG"
RC="${PIPESTATUS[0]}"

# ── 解析跑法脚本的机器可读摘要（NT_E2E_JSON {...}）────────────────────
OUTCOME="unknown"
DETAIL="跑法脚本没有给出 NT_E2E_JSON 摘要行（见 ${LOG}）"
EVIDENCE=""
json_line="$(grep -m1 '^NT_E2E_JSON ' "$LOG" 2>/dev/null || true)"
if [ -n "$json_line" ]; then
  payload="${json_line#NT_E2E_JSON }"
  OUTCOME="$(printf '%s' "$payload" | sed -n 's/.*"outcome": *"\([^"]*\)".*/\1/p')"
  DETAIL="$(printf '%s' "$payload" | sed -n 's/.*"detail": *"\([^"]*\)".*/\1/p')"
  EVIDENCE="$(printf '%s' "$payload" | sed -n 's/.*"evidence": *"\([^"]*\)".*/\1/p')"
  [ -n "$OUTCOME" ] || OUTCOME="unknown"
  [ -n "$DETAIL" ] || DETAIL="（摘要行无 detail）"
  [ -n "$EVIDENCE" ] || EVIDENCE="（摘要行无 evidence）"
fi

# ── 产出 report.md（探针的逐格报告拷到固定位置）────────────────────────
if [ -n "$EVIDENCE" ] && [ -f "$EVIDENCE/report.md" ]; then
  cp "$EVIDENCE/report.md" "$OUT_DIR/report.md"
  echo "报告已拷到：$OUT_DIR/report.md"
else
  echo "⚠️  这一轮没有 report.md 可拷（探针没跑到产出报告那一步）"
fi

if [ "$RC" -eq 0 ] && [ "$OUTCOME" = "pass" ]; then
  write_status "pass" 0 "$DETAIL" "$EVIDENCE"
  rm -f "$OUT_DIR/TODO-ITEM.md"
  echo "✅ 真窗 e2e 全过 ⇒ $OUT_DIR/status.json"
  exit 0
fi

# 只查状态（--check-only）：是「现在能不能跑」的读数，不是「过/红」⇒ 不写 TODO 条目。
if [ "$MODE" = "check" ]; then
  write_status "$OUTCOME" "$RC" "$DETAIL" "$EVIDENCE"
  echo "只查状态：outcome=${OUTCOME}（不是「过」也不是「红」）⇒ $OUT_DIR/status.json"
  exit 0
fi

# 非全过 ⇒ 写状态 + 写待登记的 TODO 条目（**不静默**）。
write_status "$OUTCOME" "$RC" "$DETAIL" "$EVIDENCE"
write_todo_item "$OUTCOME" "$RC" "$DETAIL" "$EVIDENCE"
echo "⛔ 这一轮没过（outcome=${OUTCOME}，rc=${RC}）"
echo "   状态：$OUT_DIR/status.json"
echo "   待登记进 TODO.yml 的条目草稿：$OUT_DIR/TODO-ITEM.md"
exit "$RC"
