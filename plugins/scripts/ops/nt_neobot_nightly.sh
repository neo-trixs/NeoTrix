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
#    **本脚本不写 TODO.yml**（那是协调者统一维护的单一数据源）。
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
# ## 调度面（谁在夜里叫它）
#
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --install-launchd --at 03:17
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --launchd-status
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --uninstall-launchd
#   bash plugins/scripts/ops/nt_neobot_nightly.sh --selftest
#
# launchd job 的 Label = com.neotrix.neobot.nightly，plist 落在
# ~/Library/LaunchAgents/<label>.plist。**只动这一个文件**（卸载也不碰别的 plist）。
# --selftest 在临时 HOME 下走一遍装/查/卸，**不碰真实 launchd 状态**。
#
# ## 退出码
#
#   0 = 真窗 e2e 全过
#   1 = 红了（断言失败）⇒ 已写 TODO-ITEM.md，须登记
#   2 = 测不了 / 没等到空闲（不是红，但也不是过）⇒ 已写状态
#   3 = 备料失败（编不出二进制 / 找不到探针）
#   4 = 已有一份在跑（锁）⇒ 本轮跳过（**不是过**）
#   5 = 用法错
#   6 = launchd 装/卸失败（plist 已写但 launchctl 拒绝 ⇒ 打印手工修法）
set -uo pipefail

REPO="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
# 跑法脚本（默认仓库里的那个；可用环境变量指到别处 —— 便于自测假跑法）。
RUNNER_PY="${NEOBOT_NIGHTLY_RUNNER:-$REPO/plugins/scripts/ops/nt_neobot_e2e_run.py}"
OUT_DIR="${NEOBOT_NIGHTLY_DIR:-$HOME/.neobot-nightly}"
WINDOW="${NEOBOT_NIGHTLY_WINDOW:-22-07}"
FORCE=0
NO_WAIT=0
MODE="run"
# 调度面：launchd job 的 Label 与安装时刻（--at 可改时刻）。
LAUNCHD_LABEL="com.neotrix.neobot.nightly"
LAUNCHD_AT="${NEOBOT_NIGHTLY_AT:-03:17}"
# 本脚本的绝对路径（plist 的 ProgramArguments 要用它，不能靠 ${PWD}）。
SCRIPT_ABS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"

usage() {
  echo "[usage] nt_neobot_nightly.sh [--force] [--no-wait] [--check-only] [--status] [--out-dir DIR]"
  echo "[usage] nt_neobot_nightly.sh --install-launchd [--at HH:MM]"
  echo "[usage] nt_neobot_nightly.sh --launchd-status"
  echo "[usage] nt_neobot_nightly.sh --uninstall-launchd"
  echo "[usage] nt_neobot_nightly.sh --selftest"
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
    --install-launchd)
      MODE="install-launchd"
      ;;
    --uninstall-launchd)
      MODE="uninstall-launchd"
      ;;
    --launchd-status)
      MODE="launchd-status"
      ;;
    --at)
      shift
      [ $# -gt 0 ] || usage
      LAUNCHD_AT="$1"
      ;;
    --selftest)
      MODE="selftest"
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

# ── 调度面（launchd）：谁在夜里叫它 ──────────────────────────────────
launchd_plist_path() {
  printf '%s/Library/LaunchAgents/%s.plist' "$HOME" "$LAUNCHD_LABEL"
}

# plist 自检：键齐全且与期望一致。**有牙**（坏 Label / 坏时刻都必须判红）。
launchd_check_plist() {
  local plist="$1" at="$2" hour minute
  [ -f "$plist" ] || return 1
  hour="${at%%:*}"
  minute="${at#*:}"
  grep -qF "<key>Label</key>" "$plist" || return 1
  grep -qF "<string>$LAUNCHD_LABEL</string>" "$plist" || return 1
  grep -qF "$SCRIPT_ABS" "$plist" || return 1
  grep -qF "<key>StartCalendarInterval</key>" "$plist" || return 1
  grep -qF "<integer>$hour</integer>" "$plist" || return 1
  grep -qF "<integer>$minute</integer>" "$plist" || return 1
  grep -qF "<key>StandardOutPath</key>" "$plist" || return 1
  grep -qF "<key>StandardErrorPath</key>" "$plist" || return 1
  grep -qF "<key>WorkingDirectory</key>" "$plist" || return 1
  return 0
}

launchd_write_plist() {
  # $1=plist 路径 $2=时刻 HH:MM $3=日志目录
  local plist="$1" at="$2" log_dir="$3" hour minute
  hour="${at%%:*}"
  minute="${at#*:}"
  mkdir -p "$(dirname "$plist")" || return 1
  mkdir -p "$log_dir" || return 1
  cat >"$plist" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$LAUNCHD_LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/bash</string>
    <string>$SCRIPT_ABS</string>
  </array>
  <key>WorkingDirectory</key>
  <string>$REPO</string>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>$hour</integer>
    <key>Minute</key>
    <integer>$minute</integer>
  </dict>
  <key>RunAtLoad</key>
  <false/>
  <key>StandardOutPath</key>
  <string>$log_dir/launchd.out.log</string>
  <key>StandardErrorPath</key>
  <string>$log_dir/launchd.err.log</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>NEOBOT_NIGHTLY_WINDOW</key>
    <string>$WINDOW</string>
  </dict>
</dict>
</plist>
XML
}

launchd_do_install() {
  # $1=plist 路径 $2=时刻 HH:MM $3=日志目录 $4=是否真调 launchctl（0=不调）
  local plist="$1" at="$2" log_dir="$3" do_load="${4:-1}"
  local hour minute
  if ! printf '%s' "$at" | grep -Eq '^[0-9]{1,2}:[0-9]{2}$'; then
    echo "时刻格式错（要 HH:MM）：$at"
    return 5
  fi
  hour="${at%%:*}"
  minute="${at#*:}"
  if [ "$hour" -gt 23 ] || [ "$minute" -gt 59 ]; then
    echo "时刻越界（要 00:00-23:59）：$at"
    return 5
  fi
  launchd_write_plist "$plist" "$at" "$log_dir" || {
    echo "⛔ 写不了 plist 或日志目录"
    return 6
  }
  if ! launchd_check_plist "$plist" "$at"; then
    echo "⛔ 刚写的 plist 自检没过（不该发生）"
    return 6
  fi
  echo "plist 已写：$plist"
  echo "计划时刻：每天 ${at}（窗口 ${WINDOW}）"
  if [ "$do_load" = "1" ] && [ "${NEOBOT_NIGHTLY_SKIP_LAUNCHCTL:-0}" != "1" ]; then
    if launchctl bootstrap "gui/$(id -u)" "$plist" 2>/dev/null; then
      echo "已装载：gui/$(id -u)/$LAUNCHD_LABEL"
    elif launchctl load -w "$plist" 2>/dev/null; then
      echo "已装载（load -w）：$LAUNCHD_LABEL"
    else
      echo "⛔ launchctl 拒绝装载。plist 已写好 ⇒ 手工修法："
      echo "   launchctl bootstrap gui/\$(id -u) '$plist'"
      echo "   （plist 在 ~/Library/LaunchAgents/ ⇒ 注销后重登时 launchd 也会自动读）"
      return 6
    fi
  fi
  return 0
}

launchd_do_uninstall() {
  # $1=plist 路径 $2=是否真调 launchctl（0=不调）
  local plist="$1" do_unload="${2:-1}"
  if [ ! -f "$plist" ]; then
    echo "未安装（找不到 ${plist}）"
    return 0
  fi
  if [ "$do_unload" = "1" ] && [ "${NEOBOT_NIGHTLY_SKIP_LAUNCHCTL:-0}" != "1" ]; then
    launchctl bootout "gui/$(id -u)/$LAUNCHD_LABEL" 2>/dev/null ||
      launchctl unload "$plist" 2>/dev/null ||
      true
  fi
  rm -f "$plist" || {
    echo "⛔ 删不掉：$plist"
    return 6
  }
  echo "已卸载：$plist"
  return 0
}

launchd_do_status() {
  local plist="$1"
  if [ ! -f "$plist" ]; then
    echo "未安装（找不到 ${plist}）"
    return 2
  fi
  echo "plist：$plist"
  local hh mm
  hh="$(grep -A6 'StartCalendarInterval' "$plist" | grep -A1 '<key>Hour</key>' | grep -E '<integer>' | tr -dc '0-9' || true)"
  mm="$(grep -A6 'StartCalendarInterval' "$plist" | grep -A1 '<key>Minute</key>' | grep -E '<integer>' | tr -dc '0-9' || true)"
  echo "计划时刻：每天 ${hh}:${mm}"
  if launchctl print "gui/$(id -u)/$LAUNCHD_LABEL" >/dev/null 2>&1; then
    echo "launchd：已装载（gui/$(id -u)/${LAUNCHD_LABEL}）"
  else
    echo "launchd：未装载（plist 在位，等登录或手工 bootstrap）"
  fi
  if launchd_check_plist "$plist" "03:17"; then
    echo "plist 自检：键齐全"
  fi
  return 0
}

cmd_selftest() {
  # 合成夹具：装 → 自检 → 两个死态 → 卸载（只删自己）→ 幂等 → 非法时刻。
  # 全程在临时目录里，**不碰真实 launchd 状态**（do_load=0）。
  local tmp pass=0 fail=0 plist other
  tmp="$(mktemp -d)"
  plist="$tmp/Library/LaunchAgents/$LAUNCHD_LABEL.plist"
  other="$tmp/Library/LaunchAgents/com.example.other.plist"
  mkdir -p "$(dirname "$plist")"
  printf '{"keep":1}\n' >"$other"

  if launchd_do_install "$plist" "03:17" "$tmp/out" 0 >/dev/null 2>&1; then
    pass=$((pass + 1))
    echo "[selftest] PASS 装出 plist（键齐全）"
  else
    fail=$((fail + 1))
    echo "[selftest] FAIL 装不出 plist"
  fi

  if launchd_check_plist "$plist" "03:17"; then
    pass=$((pass + 1))
    echo "[selftest] PASS 活态：plist 自检判绿"
  else
    fail=$((fail + 1))
    echo "[selftest] FAIL 活态：plist 自检竟然判红"
  fi

  # 死态一：把 Label 改坏 ⇒ 自检必须判红（检查器有牙）。
  python3 - "$plist" "$tmp/bad-label.plist" <<'PYMUT'
import sys
src, dst = sys.argv[1], sys.argv[2]
text = open(src, encoding="utf-8").read().replace("com.neotrix.neobot.nightly", "com.neotrix.bogus")
open(dst, "w", encoding="utf-8").write(text)
PYMUT
  if launchd_check_plist "$tmp/bad-label.plist" "03:17"; then
    fail=$((fail + 1))
    echo "[selftest] FAIL 死态：Label 改坏竟判过（自检没牙）"
  else
    pass=$((pass + 1))
    echo "[selftest] PASS 死态：Label 改坏 ⇒ 自检判红"
  fi

  # 死态二：时刻改坏 ⇒ 自检必须判红。
  python3 - "$plist" "$tmp/bad-time.plist" <<'PYMUT'
import sys
src, dst = sys.argv[1], sys.argv[2]
text = open(src, encoding="utf-8").read().replace("<integer>17</integer>", "<integer>99</integer>")
open(dst, "w", encoding="utf-8").write(text)
PYMUT
  if launchd_check_plist "$tmp/bad-time.plist" "03:17"; then
    fail=$((fail + 1))
    echo "[selftest] FAIL 死态：时刻改坏竟判过（自检没牙）"
  else
    pass=$((pass + 1))
    echo "[selftest] PASS 死态：时刻改坏 ⇒ 自检判红"
  fi

  # 卸载只删自己的 plist（别人的那份必须在）。
  launchd_do_uninstall "$plist" 0 >/dev/null 2>&1
  if [ ! -f "$plist" ] && [ -f "$other" ]; then
    pass=$((pass + 1))
    echo "[selftest] PASS 卸载只删自己的 plist（别人的仍在）"
  else
    fail=$((fail + 1))
    echo "[selftest] FAIL 卸载越界或没删干净"
  fi

  # 幂等：再卸一次 ⇒ rc=0 且打印「未安装」。
  if launchd_do_uninstall "$plist" 0 >/dev/null 2>&1; then
    pass=$((pass + 1))
    echo "[selftest] PASS 卸载幂等（未安装 ⇒ rc=0）"
  else
    fail=$((fail + 1))
    echo "[selftest] FAIL 卸载不幂等"
  fi

  # 非法时刻必须被拒。
  if launchd_do_install "$tmp/bad-at.plist" "99:99" "$tmp/out" 0 >/dev/null 2>&1; then
    fail=$((fail + 1))
    echo "[selftest] FAIL 非法时刻竟被接受"
  else
    pass=$((pass + 1))
    echo "[selftest] PASS 非法时刻被拒（rc≠0）"
  fi

  # 死态4：跑法脚本**没给 NT_E2E_JSON 摘要行**（被打断/异常退出）⇒
  # 结论不是 pass ⇒ **退出码必须非 0**（曾经给 0 ⇒ 看退出码的调用方会误以为过了）。
  fake_runner="$tmp/fake_runner_no_summary.sh"
  # 假跑法是 **python**（真跑法就是 python3 起的）⇒ 正常退出但**不给摘要行**
  {
    echo 'import sys'
    echo 'print("被中断的跑法脚本，什么摘要行都不给")'
    echo 'sys.exit(0)'
  } >"$fake_runner"
  chmod +x "$fake_runner"
  fake_out="$tmp/fake_out"
  mkdir -p "$fake_out"
  set +e
  (
    NEOBOT_NIGHTLY_RUNNER="$fake_runner" \
      NEOBOT_NIGHTLY_DIR="$fake_out" \
      bash "$SCRIPT_ABS" --force
  ) >"$fake_out/run.log" 2>&1
  fake_rc=$?
  set -e
  if [ "$fake_rc" -ne 0 ]; then
    pass=$((pass + 1))
    echo "[selftest] PASS 死态4：没摘要行 ⇒ 退出码非 0（实得 ${fake_rc}）"
  else
    fail=$((fail + 1))
    echo "[selftest] FAIL 死态4：没摘要行竟然退出码 0（会被当成过）"
  fi

  rm -rf "$tmp"
  echo "[selftest] $((pass + fail)) 态：$pass PASS / $fail FAIL"
  [ "$fail" -eq 0 ]
}

case "$MODE" in
  install-launchd)
    launchd_do_install "$(launchd_plist_path)" "$LAUNCHD_AT" "$OUT_DIR" 1
    exit $?
    ;;
  uninstall-launchd)
    launchd_do_uninstall "$(launchd_plist_path)" 1
    exit $?
    ;;
  launchd-status)
    launchd_do_status "$(launchd_plist_path)"
    exit $?
    ;;
  selftest)
    cmd_selftest
    exit $?
    ;;
esac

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
# PYTHONUNBUFFERED=1：跑法脚本的进度行（「空闲 1/3」等）否则被 Python 的块缓冲
# 扣在管道里 ⇒ 真跑时**看不到它在等什么**（本轮实测：日志空着，像卡死）。
PYTHONUNBUFFERED=1 python3 "$RUNNER_PY" "${RUN_ARGS[@]}" 2>&1 | tee "$LOG"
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
# 退出码：**只有 pass 才给 0**。
# 2026-10-21 实测：跑法脚本被 SIGTERM 打断 ⇒ 没有 NT_E2E_JSON 摘要行 ⇒
# OUTCOME=unknown 而 RC=0 ⇒ 原先 `exit "$RC"` 会给 **0** ⇒ 看退出码的调用方
# （CI 步骤 / 守门器）会以为「过了」⇒ 这里兜住：不是 pass 一律非 0。
if [ "$RC" -eq 0 ]; then
    echo "   （跑法脚本没给失败退出码，但结论不是 pass ⇒ 退出码按 2 计）"
    RC=2
fi
exit "$RC"
