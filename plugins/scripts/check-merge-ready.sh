#!/bin/bash
# check-merge-ready.sh — 特性分支合并前的快门聚合（2026-10-15）
#
# ## 为什么有这个门（真实缺陷驱动，不是预防性想象）
#
# 2026-10-15 实测：`tests/full_pipeline.rs` 引用 `l1_action::nt_infra_breaker`，
# 而他窗 `c727346f0` 已把真身移进 `nt_infra/nt_breaker.rs`、`df70dc9e6` 只跟了
# 8 个 `src/` 消费者，漏了第 9 个（tests/）。**5 个非默认 feature 门全红**，
# 而这条红在主干潜伏了好几天。
#
# 根因不是门坏，是**门没被调用**：`.github/workflows/ci.yml` 的
# `on.push.branches: [main]`，特性分支的 2769 个提交从未进过 CI。
#
# ## 为什么不直接把 ci.yml 改成通吃全分支
#
# ci.yml 含 12k+ 测试与 17 项 feature 矩阵，挂在每个 push 上会被直接关掉。
# ⇒ 本门只聚合**快门**（分钟级），重矩阵留在 main。
#
# ## 两档
#
#   tier 1（秒级，纯 bash/python，无 cargo）：层门 / 命名 / 晶体边界 / 锁
#   tier 2（cargo，唯一耗时项）：`cargo check -p neotrix --lib --tests`
#          —— 这正是抓 2026-10-15 那类「测试引用已迁移模块」的形状。
#          ⛔ 不是 `--lib`：**`--lib` 编不到 `#[cfg(test)]` 与 tests/ 目标，
#          而那类缺陷恰好只住在那里**（门注释里的三个 `prefer_free` 错误先例）。
#
# ## 用法
#
#   bash plugins/scripts/check-merge-ready.sh              # 两档全跑（合并前）
#   bash plugins/scripts/check-merge-ready.sh --light      # 只跑 tier 1（秒级）
#   bash plugins/scripts/check-merge-ready.sh --list       # 列出将跑的门
#   bash plugins/scripts/check-merge-ready.sh --selftest   # 证明本门能报红
#
# ## 退出码
#
#   0 全部通过 / 1 任一门红（列出失败门名）/ 2 参数错误
#
# ## `--selftest` 的存在理由（AGENTS.md「新门必须先证明自己会失败」）
#
# 聚合器最容易出的错是**永远绿**：把子门输出 `| tail` 一下，退出码就恒为 0
# （LESSONS L11：管道的 `$?` 是最后一个命令的）。故 selftest 用合成夹具跑
# 同一套聚合逻辑：一个必然退 1 的假门必须让聚合器退 1。
#
# Note: bash-3.2-safe style. `bash -n` before commit.
set -u

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR" || exit 2

MODE="full"
case "${1:-}" in
  --light)   MODE="light" ;;
  --list)    MODE="list" ;;
  --selftest) MODE="selftest" ;;
  "")        MODE="full" ;;
  *) echo "unknown arg: $1 (use --light | --list | --selftest)" >&2; exit 2 ;;
esac

# ============================================================================
# 门清单（数据驱动：聚合逻辑只有一份，selftest 与真跑共用）
#   tier1 = 秒级，无 cargo
#   tier2 = 需要 cargo
# ============================================================================

TIER1_GATES=(
  # ⭐ nt_find --audit 必须排**第一**：它校验 task-index.json 里 88 条 tool 的
  # 路径真实存在。2026-10-15 实测这 88 条**全部**指向不存在的 scripts/...
  # （399812d27 把 scripts/ 搬到 plugins/scripts/ 时没跟着改）⇒
  # AGENTS.md「找该跑哪个脚本」路由到的 nt_find.py **每条命令都跑不通**。
  # 而探测器本身一直是好的（--audit 实测 84 problems / exit 1），
  # 只是没人跑它。⇒ 修数据 + 把探测器接进本门，双管齐下。
  "python3 plugins/scripts/ops/nt_find.py --audit"
  "bash plugins/scripts/check-crystal-plugins.sh --strict"
  "bash plugins/scripts/check-layer-deps.sh --strict"
  "bash plugins/scripts/check-naming.sh"
  "python3 plugins/scripts/ops/nt_lock_audit.py"
)

TIER2_GATES=(
  "cargo check -p neotrix --lib --tests"
)

print_list() {
  echo "tier1（秒级）:"
  for g in "${TIER1_GATES[@]}"; do echo "  $g"; done
  echo "tier2（cargo）:"
  for g in "${TIER2_GATES[@]}"; do echo "  $g"; done
}

if [ "$MODE" = "list" ]; then
  print_list
  exit 0
fi

# ============================================================================
# 聚合执行器
#   ⛔ 每条门**不经管道**（LESSONS L11）：管道会吃掉子门退出码。
#   ⛔ 不跑 `set -e`：要跑完全部门再汇总，而不是第一个红就退出（那样
#      开发者在一次运行里只能看到一个失败）。
# ============================================================================

RUN_FAIL=0
RUN_NAMES=()

run_one() {
  local name="$1"; shift
  local cmd="$*"
  printf '\n=== [%s] %s\n' "$name" "$cmd"
  # 用 eval 是因为门清单以字符串形式存放；清单是本文件常量、非外部输入。
  eval "$cmd"
  local rc=$?
  if [ "$rc" -ne 0 ]; then
    printf '!!! [%s] RED (exit=%s)\n' "$name" "$rc"
    RUN_FAIL=1
    RUN_NAMES+=("$name")
  else
    printf '    [%s] ok\n' "$name"
  fi
  return 0
}

run_tier1() {
  local i=1
  for g in "${TIER1_GATES[@]}"; do
    run_one "tier1-$i" "$g"
    i=$((i + 1))
  done
}

run_tier2() {
  local i=1
  for g in "${TIER2_GATES[@]}"; do
    run_one "tier2-$i" "$g"
    i=$((i + 1))
  done
}

# ============================================================================
# selftest：证明聚合器**能报红**，且失败门名能被收集
# ============================================================================

if [ "$MODE" = "selftest" ]; then
  echo "=== selftest: 聚合器必须能对退 1 的假门报红 ==="
  RUN_FAIL=0
  RUN_NAMES=()

  # 夹具 1：一个必然成功的假门
  run_one "selftest-pass" "true"
  if [ "$RUN_FAIL" -ne 0 ]; then
    echo "SELFTEST RED: 退 0 的假门被误报为红"
    exit 1
  fi

  # 夹具 2：一个必然失败的假门 —— 这条红是本 selftest 的核心断言
  run_one "selftest-fail" "false"
  if [ "$RUN_FAIL" -ne 0 ]; then
    echo "SELFTEST OK: 假门被正确判红"
  else
    echo "SELFTEST RED: 退 1 的假门被判绿 ⇒ 本门结构上不可能失败"
    exit 1
  fi

  # 夹具 3：失败门名必须进汇总（否则调用方拿不到「哪个门红了」）
  if [ "${#RUN_NAMES[@]}" -ne 1 ] || [ "${RUN_NAMES[0]}" != "selftest-fail" ]; then
    echo "SELFTEST RED: 失败门名未正确收集（实得 ${RUN_NAMES[*]:-空}）"
    exit 1
  fi
  echo "SELFTEST OK: 失败门名收集正确"

  # 夹具 4：清单里的门必须真实存在（防止改名后清单静默失效）
  # ⚠️ 不得用 `local`：本块在函数外（bash 3.2 会报 "can only be used in a
  # function" 并让后续行失准）。同因，`missing` 必须先显式赋值——`set -u`
  # 下未赋值即读会中断 selftest。
  missing=0
  g=""
  f=""
  for g in "${TIER1_GATES[@]}"; do
    # 取脚本路径：去掉 `bash`/`python3` 前缀与 `--flag` 后缀（如
    # `python3 plugins/scripts/ops/nt_find.py --audit` 的 `--audit`）。
    # 旧写法 `f="${g##* }"` 取最后一个 token，对带 flag 的门会取到 `--audit`
    # 而静默跳过存在性检查（`*` 分支）⇒ 清单腐烂了也发现不了。
    # 2026-10-15 自审发现，修法：逐 token 扫描，取第一个以 .sh/.py 结尾的。
    f=""
    for tok in $g; do
      case "$tok" in
        *.sh|*.py) f="$tok"; break ;;
      esac
    done
    case "$f" in
      *.sh|*.py) [ -f "$f" ] || { echo "SELFTEST RED: 清单门不存在：$f"; missing=1; } ;;
      *) echo "SELFTEST RED: 清单门无脚本路径：$g"; missing=1 ;;
    esac
  done
  [ "$missing" -eq 0 ] || exit 1
  echo "SELFTEST OK: 清单内脚本均存在"
  echo "SELFTEST PASS"
  exit 0
fi

# ============================================================================
# 真跑
# ============================================================================

echo "=== check-merge-ready（mode=${MODE}）==="
echo "--- 合并前必跑（依据 AGENTS.md 收工义务）---"
run_tier1
if [ "$MODE" = "full" ]; then
  run_tier2
fi

echo
echo "=== 汇总 ==="
if [ "$RUN_FAIL" -ne 0 ]; then
  echo "RED: ${#RUN_NAMES[@]} 个门失败：${RUN_NAMES[*]}"
  echo "修复后重跑；或先跑 'bash <门> --list' 看该门怎么用。"
  exit 1
fi
echo "PASS: 全部通过"
exit 0