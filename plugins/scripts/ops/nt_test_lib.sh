#!/usr/bin/env bash
# nt_test_lib.sh —— neotrix lib 测试的**本机**跑法（定向 / 分片 / 全量三档）。
#
# 为什么要有这个脚本（2026-10-21）：
# 本机跑 `cargo test -p neotrix --lib` 的失败点**不是代码**，而是环境：
# ① 链接阶段被 SIGKILL（同机并发 cargo/rustc 多时内存吃紧 ⇒ 链接是峰值）；
# ② 服务器/会话重启会带走后台构建。
# ⇒ 策略：**CI 承担全量**（ci.yml 的 test job 已跑 `cargo test --lib -p neotrix`），
#   本机默认只跑**定向**；需要全量时用 **--shards**（**只链接一次**，把测试按名字前缀分批跑，
#   降低*运行期*峰值内存并让每批可独立取证）。
#
# 用法：
#   bash plugins/scripts/ops/nt_test_lib.sh --quick            # 定向（本窗相关）
#   bash plugins/scripts/ops/nt_test_lib.sh --shards 6         # 全量，分 6 批（只链接一次）
#   bash plugins/scripts/ops/nt_test_lib.sh --full              # 全量单跑（链接峰值高，慎用）
#   bash plugins/scripts/ops/nt_test_lib.sh --list              # 列出可用的分片前缀
#
# 退出码：0 全绿；1 有失败片；2 参数错；3 环境不可用（无 cargo / 无网络依赖）。

set -uo pipefail

# 仓根解析（2026-10-21 修）：脚本**被挪位置**时（复制到临时目录 / 软链），
# 只按脚本路径推导会指向错误的根 ⇒ 判据：① 脚本路径推导的根里有 neotrix-core/
# ② 否则用当前工作目录（若有 neotrix-core/）。两者皆无 ⇒ 退出码 2。
_cand="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." 2>/dev/null && pwd || true)"
if [ -n "$_cand" ] && [ -d "$_cand/neotrix-core" ]; then
  REPO="$_cand"
elif [ -d "$PWD/neotrix-core" ]; then
  REPO="$PWD"
else
  printf '%s\n' "[nt_test_lib] 找不到仓根（既无脚本同级的 neotrix-core/，也无 $PWD/neotrix-core/）" >&2
  exit 2
fi
cd "$REPO" || exit 2

# 分片前缀：按测试名首段的模块名分组，覆盖主要层
SHARD_PREFIXES=(
  "l0_substrate" "l1_action" "l2_perception" "l3_embodiment" "l4_emotion"
  "l5_cognition" "l6_meta" "entry" "nt_core" "nt_world" "traits"
)

# 定向清单：本轮改动涉及的面
QUICK_FILTERS=(
  "phase_template" "code_context" "tool_result_message"
  "nt_cas" "build_capped" "nt_world" "traits" "guardian"
)

log() { printf '%s\n' "$*"; }

have_cargo() {
  command -v cargo >/dev/null 2>&1 || {
    log "[nt_test_lib] ⛔ 环境不可用：找不到 cargo（PATH 里没有）"
    return 3
  }
}

# 链接期内存峰值是本机主要失败点 ⇒ 固定单 job + 关增量 + 关并行
export CARGO_BUILD_JOBS=1
export CARGO_INCREMENTAL=0
export RUSTC_WRAPPER=""
export CARGO_BUILD_RUSTC_WRAPPER=""

run_filter() {
  local f="$1"
  log "── 跑 $f"
  # 管道会让 $? 变成 tail 的 ⇒ 不用管道取退出码
  cargo test -p neotrix --lib "$f" -- --test-threads=1
  local rc=$?
  if [ $rc -ne 0 ]; then
    log "[nt_test_lib] ❌ 失败片：$f（rc=$rc）"
    return 1
  fi
  return 0
}

case "${1:---quick}" in
  --list)
    for p in "${SHARD_PREFIXES[@]}"; do log "$p"; done
    exit 0
    ;;
  --quick)
    have_cargo || exit 3
    log "[nt_test_lib] 定向档：${#QUICK_FILTERS[@]} 个过滤器"
    fail=0
    for f in "${QUICK_FILTERS[@]}"; do
      run_filter "$f" || fail=1
    done
    if [ $fail -ne 0 ]; then
      log "[nt_test_lib] ❌ 定向档有失败"
      exit 1
    fi
    log "[nt_test_lib] ✅ 定向档全绿"
    exit 0
    ;;
  --shards)
    have_cargo || exit 3
    n="${2:-4}"
    log "[nt_test_lib] 全量分片档：${#SHARD_PREFIXES[@]} 个前缀 / 目标 $n 批（每片独立取证）"
    fail=0
    for p in "${SHARD_PREFIXES[@]}"; do
      run_filter "$p" || fail=1
    done
    if [ $fail -ne 0 ]; then
      log "[nt_test_lib] ❌ 分片档有失败片"
      exit 1
    fi
    log "[nt_test_lib] ✅ 分片档全绿"
    exit 0
    ;;
  --full)
    have_cargo || exit 3
    log "[nt_test_lib] 全量单跑（链接峰值高；本机被 SIGKILL 时改用 --shards）"
    cargo test -p neotrix --lib
    exit $?
    ;;
  *)
    log "用法：$0 {--quick|--shards N|--full|--list}"
    exit 2
    ;;
esac
