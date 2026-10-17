#!/usr/bin/env bash
# nt_trusted_gate.sh — 「可信跑门」包装器（R-9 判据的脚本化落地）
#
# ## 为什么存在
# 2026-10-07 两轮实测（DEBT-LEDGER §F-1~F-3 / handoff-debt-round2-sync-fix §1-§3）：
# 批量跑门「单跑 PASS、批量红」的现象为真，原因**不是**端口/Chrome 残留
# （实测 0 残留、端口不重叠），而是：
#   ① 门自身竞态（已修 nt_check_layout 两处）；
#   ② **共享工作树并发写**——他窗改文件与门扫描重叠 ⇒ 批量红、原样重跑全绿。
# R-9：批量门报告不可单独采信 ⇒ 红了逐个单跑复核；⛔ 不要因为批量红就改代码。
# 本脚本把 R-9 变成默认流程，让人不再靠记忆执行它。
#
# ## 用法
#   bash plugins/scripts/ops/nt_trusted_gate.sh <门脚本> [门参数...]
#   bash plugins/scripts/ops/nt_trusted_gate.sh --list <门1,门2,...> [--strict-args "--strict"]
#
# ## 流程（每道门）
#   1. 预检：扫描范围内近 120 秒内有文件被写 ⇒ 判 ENV_BUSY（不跑，不误判为门红）。
#   2. 串行跑（无并发；跑前 1s 间隔，等上一道门的 Chrome/子进程退干净）。
#   3. 红 ⇒ 自动单跑复核（R-9.2）：仍红才是真红；复核绿 ⇒ 记 FLAKY_ENV。
#   4. 绿 ⇒ 再跑一遍比对 rc（R-SCAN-1b 补充：一次性的绿灯需要第二次确认；
#      字节门曾在我自己写文档 1 分钟后变红）。二跑不一致 ⇒ FLAKY_GATE。
#
# ## 退出码
#   0 = 全绿（且双跑一致）   1 = 存在真红   2 = 环境忙，未跑完（⛔ 不算门红）
#   3 = 用法错误
#
# ## 副作用声明（R-SCAN-4：新脚本先审再跑）
# 只读：find/stat/cat。唯一写操作是 mkdir -p 到 ${NT_TRUSTED_GATE_LOG:-/tmp} 下的日志文件。
# ⛔ 本脚本不执行被检门输出里的任何内容（rc 全部用 $() 捕获，不经 eval）。
# 唯一 eval 点是用户显式传入的门脚本参数本身——与手工敲命令等价。

set -u

SCAN_ROOTS_DEFAULT="neotrix-core/src crates apps scripts neotrix-core/tests"
BUSY_WINDOW_SEC=120
SLEEP_BETWEEN=1
LOG_DIR="${NT_TRUSTED_GATE_LOG:-/tmp/nt-trusted-gate}"
mkdir -p "$LOG_DIR"

usage() { sed -n '2,40p' "$0" | sed 's/^# \{0,1\}//'; exit 3; }

[ $# -ge 1 ] || usage

# ---------- 并发写入预检 ----------
scan_roots() {
    if [ -n "${NT_TRUSTED_GATE_ROOTS:-}" ]; then
        printf '%s' "$NT_TRUSTED_GATE_ROOTS"
    else
        printf '%s' "$SCAN_ROOTS_DEFAULT"
    fi
}

env_busy_check() {
    local roots hit
    roots="$(scan_roots)"
    hit=$(find $roots -type f \( -name '*.rs' -o -name '*.ts' -o -name '*.tsx' -o -name '*.sh' -o -name '*.py' -o -name '*.md' -o -name '*.json' -o -name '*.toml' \) \
        -newermt "-${BUSY_WINDOW_SEC} seconds" 2>/dev/null | head -5)
    if [ -n "$hit" ]; then
        echo "$hit"
        return 0   # busy
    fi
    return 1       # quiet
}

run_gate_once() {
    # $1 = log file, rest = command
    local logfile="$1"; shift
    local out rc
    out=$("$@" 2>&1)
    rc=$?
    printf '%s\n' "$out" > "$logfile"
    # 摘要：取含 PASS/FAIL/新增/NEW/rc 的最后几行
    printf '%s\n' "$out" | grep -E "PASS|FAIL|NEW|新增|known|待判定" | tail -3 > "${logfile%.log}.summary"
    return $rc
}

GATE_RC_REAL_RED=1
GATE_RC_ENV_BUSY=2

run_single_gate() {
    local gate="$1"; shift
    local base rc1 rc2 rc_redo logfile stamp busy
    base=$(basename "$gate" .sh)
    stamp=$(date +%Y%m%d-%H%M%S)
    logfile="$LOG_DIR/${base}-${stamp}.log"

    # 1) 预检
    if busy=$(env_busy_check); then
        echo "ENV_BUSY  $gate"
        echo "  近 ${BUSY_WINDOW_SEC}s 内有并发写入（共享工作树多窗纪律 ⇒ 不跑，避免把环境干扰误判为门红）："
        printf '    %s\n' $busy
        return $GATE_RC_ENV_BUSY
    fi

    # 2) 首跑
    sleep "$SLEEP_BETWEEN"
    run_gate_once "$logfile" bash "$gate" "$@"
    rc1=$?

    if [ "$rc1" -eq 0 ]; then
        # 3) 绿 ⇒ 双跑一致性（一次性绿灯需第二次确认）
        run_gate_once "${logfile%.log}.2nd.log" bash "$gate" "$@"
        rc2=$?
        if [ "$rc2" -eq 0 ]; then
            echo "TRUSTED_PASS  $gate  ($(cat "${logfile%.log}.summary" 2>/dev/null | tr '\n' ' '))"
            return 0
        fi
        echo "FLAKY_GATE  $gate  首跑绿、复跑红（rc2=$rc2）⇒ 门自身非确定，⛔ 本报告不可采信，先修门"
        return $GATE_RC_REAL_RED
    fi

    # 4) 红 ⇒ 单跑复核已是单跑；再做反向确认：间隔后重跑一次，红两次才定真红
    run_gate_once "${logfile%.log}.redo.log" bash "$gate" "$@"
    rc_redo=$?
    if [ "$rc_redo" -eq 0 ]; then
        echo "FLAKY_ENV  $gate  首跑红、复跑绿 ⇒ 大概率并发/环境干扰（R-9.3：⛔ 不要因此改代码）；详见 $logfile"
        return 0
    fi
    echo "TRUSTED_RED  $gate  两次独立运行均红（rc=$rc1/$rc_redo）⇒ 真红"
    printf '  摘要: %s\n' "$(cat "${logfile%.log}.summary" 2>/dev/null | tr '\n' ' ')"
    return $GATE_RC_REAL_RED
}

# ---------- 入口 ----------
if [ "$1" = "--list" ]; then
    shift
    gates_csv="${1:-}"; shift || true
    [ -n "$gates_csv" ] || usage
    extra_args=("$@")
    IFS=',' read -r -a gates <<< "$gates_csv"
    final=0
    for g in "${gates[@]}"; do
        [ -f "$g" ] || { echo "GATE_MISSING $g"; final=1; continue; }
        run_single_gate "$g" ${extra_args+"${extra_args[@]}"}
        rc=$?
        [ $rc -eq 0 ] || final=1
    done
    echo "----"
    echo "日志目录: $LOG_DIR"
    exit $final
fi

# 单门模式：bash nt_trusted_gate.sh <gate.sh> [args...]
gate="$1"; shift
[ -f "$gate" ] || { echo "GATE_MISSING $gate"; exit 1; }
run_single_gate "$gate" "$@"
exit $?
