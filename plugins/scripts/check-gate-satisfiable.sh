#!/bin/bash
# 门可满足性元门 —— 检查**门本身**是否可信。
#
# ## 为什么需要这道元门
#
# 依据 `i-have-adhd`（51.9k★）的回测报告：它的发布门有一条绝对规则
# *"It has no blocking findings."*，而**相邻规则是比较性的**。后果：
# 一个把阻断项从 7 降到 3 的候选**仍然失败**。原文：
#
#   "The gate fails on one rule: 'It has no blocking findings.' The candidate
#    has three. The rule is absolute where the neighbouring rules are
#    comparative, so a candidate that more than halves the blocker count
#    (7 → 3) still fails."
#   "as written, **no candidate can ever pass** while any blocker survives
#    anywhere in the case set … This is a property of the gate worth deciding
#    on deliberately rather than discovering during a release."
#
# **关键**：它「永远无法通过」这件事，**是跑出来的，不是看出来的**。
#
# ⇒ 本门对每道 `--strict` 门问**两个**问题，缺一即红：
#
#   **Q1 非空门（gate is not vacuous）**
#     注入一个**已知违规**，该门必须变红。
#     ⛔ 从不红的门 = 一个永远绿的假门。它比没有门更坏，因为没人知道它坏了。
#
#   **Q2 可满足性（gate is satisfiable）**
#     存在一个**已知合规**的输入，该门必须变绿。
#     ⛔ 永远红的门同样有害 —— 它训练人忽略红色。
#     依据 `awesome-dsh-plugin/.github/workflows/pr-gate.yml:44-60`：
#     "A gate that dies before posting is indistinguishable from one that never
#      needed to run."
#
# ## 本门刻意不做的事
#
# ⛔ **不替每道门写注入逻辑。** 14 道门结构各异，逐一注入要么写 14 份
#   易腐的脚本，要么在元门里堆一堆 case 语句 —— 两者都会烂尾
#   （`Agentero` 与本仓的 dependency 门都只有 3 条规则，正是因为规则一多就没人维护）。
#   ⇒ **改为「登记制」**：每道门在 `scripts/gate-registry.tsv` 里声明
#   它的注入方式与合规方式；本门只负责**执行登记并核对声明与现实一致**。
#   未登记的门 = **未审**（不是失败，是缺证据）。
#
# 用法：
#   bash scripts/check-gate-satisfiable.sh            # advisory, exit 0
#   bash scripts/check-gate-satisfiable.sh --strict   # 有「未登记 / 恒红 / 假绿」即 exit 1
#   bash scripts/check-gate-satisfiable.sh --list     # 只打印登记表
#
# Note: bash-3.2-safe style (macOS system bash). `bash -n` before commit.

set -uo pipefail

STRICT=0
LIST=0
GATE_TIMEOUT=120     # Q2「当前是否恒红」的单门上限
PROBE_TIMEOUT=900    # Q1「注入后是否变红」的单探针上限（⛔ 2026-10-09 补，原为无上限）
ALLOW_DIRTY=0
ONLY=""
# ⚠️ 2026-10-09 修正一个真 bug：原来用 `for arg in "$@"; do ... shift ... done`。
#   `for` 在**进入循环前**就把 "$@" 展开成了固定列表 ⇒ 循环体内的 `shift`
#   改不动那个列表 ⇒ `--only X` 里的 `X` 下一轮仍被当作独立参数，
#   实测报 "unknown arg: X"（RC=2）。正确写法是 while + shift。
while [ $# -gt 0 ]; do
  case "$1" in
    --strict) STRICT=1; shift ;;
    --list) LIST=1; shift ;;
    --gate-timeout) GATE_TIMEOUT="$2"; shift 2 ;;
    --probe-timeout) PROBE_TIMEOUT="$2"; shift 2 ;;
    --allow-dirty) ALLOW_DIRTY=1; shift ;;
    --only) ONLY="$2"; shift 2 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

REG="plugins/scripts/gate-registry.tsv"
GATE_DIR="plugins/scripts"

# 2026-10-19：portable timeout —— macos-26 runner **没有 GNU timeout**（coreutils
#   不在镜像包列表）。run-66 check(macos) 实证：本门对 26 道门的 Q2 与 34 个探针的
#   Q1 结果**全部 exit=127**（127 = `timeout` 命令本身缺失）⇒ 体检工具缺席被伪装成
#   「门坏/探针失败」，整个体检在 macos 上结构性失效。三态：timeout → gtimeout →
#   裸跑（降级态：无超时保护，rc=124 分支永不触发）。本机对照：/opt/homebrew/bin
#   同时有 timeout 与 gtimeout（coreutils 安装），故本地两态都可测。
if command -v timeout >/dev/null 2>&1; then TO_CMD="timeout"
elif command -v gtimeout >/dev/null 2>&1; then TO_CMD="gtimeout"
else TO_CMD=""; fi
to_run() {  # to_run <secs> <cmd...>：无 timeout 工具时裸跑
  if [ -n "$TO_CMD" ]; then "$TO_CMD" "$@"; else shift; "$@"; fi
}

# 列出所有 --strict 门
GATES=$(for s in "$GATE_DIR"/check-*.sh; do
  [ -f "$s" ] || continue
  if grep -q -- "--strict" "$s" 2>/dev/null; then
    echo "$s"
  fi
done | sort)

if [ "$LIST" -eq 1 ]; then
  echo "=== --strict 门清单 ==="
  echo "$GATES" | sed 's/^/  /'
  exit 0
fi

echo "=== 门可满足性元门 ==="

# ─────────────────────────────────────────────────────────────────
# ⛔ 前置：工作树必须干净。
#
# 2026-10-09 实测（不是推演）：本门的 19 个 injectable 探针里有 12 个
# 会**写 tracked 仓库文件** —— `.github/workflows/ci.yml`、`AGENTS.md`、
# `docs/**`、`crates/nt-core-capability-tree/src/market.rs`、
# `neotrix-core/src/**/nt_arch_rules.rs` 等（逐个读 scripts/probes/*.sh 确认）。
#
# 各探针用 `trap cleanup EXIT` 还原。**实测边界**（喂真实信号跑，见下）：
#   - `timeout` 默认发 **SIGTERM** ⇒ bash **会**跑 EXIT trap ⇒ 能还原 ✅
#   - **SIGKILL** ⇒ trap **不跑** ⇒ 注入文件**原地残留** ⛔
# ⇒ 干净树是硬要求：脏树上跑本门，若中途被 SIGKILL，
#   我们会把「别的窗口的未提交改动」和一个**注入出来的假工件**混在一起，
#   事后无法区分谁是谁。宁可拒绝跑。
#
DIRTY=$(git status --porcelain 2>/dev/null | grep -v '^?? \.worktrees/' | head -20)
if [ -n "$DIRTY" ] && [ "$ALLOW_DIRTY" -eq 0 ]; then
  echo
  echo "⛔ 拒绝执行：工作树不干净。"
  echo "   本门会写 tracked 文件再还原；脏树上跑，事后无法把"
  echo "   「他窗未提交改动」与「探针注入的假工件」区分开。"
  echo "   → 要么先 commit/stash，要么在干净检出上跑，"
  echo "     要么显式 --allow-dirty（自担风险）。"
  echo
  printf '%s\n' "$DIRTY" | sed 's/^/     /'
  echo
  exit 4
fi
[ -n "$DIRTY" ] && echo "  ⚠️ --allow-dirty：工作树有 $(printf '%s\n' "$DIRTY" | wc -l | tr -d ' ') 项未提交改动，仍继续。"
echo "  ✓ 前置：工作树干净（探针可安全注入/还原）"
echo "  超时：Q2 单门 ${GATE_TIMEOUT}s · Q1 单探针 ${PROBE_TIMEOUT}s"
echo "  超时工具：${TO_CMD:-（无 —— 裸跑降级，无超时保护）}"

# ---------- 读登记表 ----------
# 列：gate<TAB>class<TAB>probe_cmd<TAB>expect_violation_rc<TAB>note
# class: injectable（可注入违规）/ opaque（无法在无副作用下注入）
# probe_cmd: 注入违规后运行什么；用 {GATE} 占位脚本路径
#
# ⚠️ 不用 bash 关联数组：macOS 系统 bash 是 3.2，`declare -A` 不存在。
# （这是本门开发时实测撞到的，注释留档以免下一个人再写一次。）
reg_field() {  # reg_field <gate> <列号 1..4>
  [ -f "$REG" ] || return 1
  awk -F'\t' -v g="$1" -v col="$2" '
    $1 == g && $0 !~ /^#/ { print $col; exit }
  ' "$REG"
}

TOTAL=0; REGISTERED=0; UNREGISTERED=0
OPAQUE=0; SELF_SKIP=0
ALWAYS_RED=0; ALWAYS_GREEN_PROVEN=0; PROBE_FAILED=0
TIMED_OUT=0
RED_LIST=""; UNREG_LIST=""; FAIL_LIST=""; TIMEOUT_LIST=""

for gate in $GATES; do
  # `--only <path>` 过滤：⛔ 不是给 CI 用的逃生口，是给**人**缩小爆炸半径用的
  #   （本门会写仓库文件，单门试跑比全量安全）。
  if [ -n "$ONLY" ]; then
    case "$gate" in
      *"$ONLY"*) ;;
      *) continue ;;
    esac
  fi
  TOTAL=$((TOTAL+1))
  name=$(basename "$gate")

  # ── Q0：登记了吗？ ──
  klass=$(reg_field "$gate" 2)
  if [ -z "$klass" ]; then
    UNREGISTERED=$((UNREGISTERED+1))
    UNREG_LIST="$UNREG_LIST  $name\n"
    continue
  fi
  REGISTERED=$((REGISTERED+1))

  # opaque 类：声明「无法在无副作用下注入」—— 不算失败，但要显式可见
  if [ "$klass" = "opaque" ]; then
    OPAQUE=$((OPAQUE+1))
    continue
  fi

  # ⛔ 本门**不探测自己**：`{GATE} --strict` 会递归调用本门，
  #   而本门又会探测自己 ⇒ 无限递归（第一版实测 exit=124 超时）。
  #   本门的自证方式不同：见文件末尾的「自检」段。
  if [ "$name" = "check-gate-satisfiable.sh" ]; then
    SELF_SKIP=$((SELF_SKIP+1))
    continue
  fi

  # ── Q2：当前状态下该门是绿的吗？（恒红检测） ──
  # ⚠️ ⛔ 超时**不等于**恒红。timeout 的退出码是 124，与「门返回 1」
  #   是完全不同的两件事。第一版把两者混为一谈（都进 ALWAYS_RED），
  #   等于「门跑太慢」被当成「门坏了」的证据 —— 指控错了对象。
  #   实测依据：`timeout` 的退出码 124 在 POSIX 与 coreutils 里是
  #   **保留码**，与门自己的 1/2/3 不冲突，故可安全区分。
  to_run "$GATE_TIMEOUT" bash "$gate" --strict >/dev/null 2>&1
  cur_rc=$?
  case "$cur_rc" in
    0) ;;                                   # 绿 = 正常
    124) TIMED_OUT=$((TIMED_OUT+1))
         # ⛔ 2026-10-09 修正本补丁自身的缺陷：曾把超时项也塞进 RED_LIST，
         #   于是它被打印在「⛔ 恒红的门」标题下 —— 而那正是我要消除的**错误指控**。
         #   副作用还更难看：计数是 ALWAYS_RED=6，列表却有 7 行（自相矛盾）。
         #   ⇒ 超时走自己的表、自己的标题。
         TIMEOUT_LIST="$TIMEOUT_LIST  $name (⏱ 超时 ${GATE_TIMEOUT}s)\n" ;;
    *)   ALWAYS_RED=$((ALWAYS_RED+1))
         RED_LIST="$RED_LIST  $name (exit=$cur_rc)\n" ;;
  esac

  # ── Q1：注入违规后必须红（非空门证明） ──
  #
  # ⚠️ 语义（2026-09-29 修正，本门第一版把这里写反了）：
  #   **门变红 = 探针成功**。门返回 0 反而说明「注入的违规没被抓住」⇒ 门是空的。
  # 第一版用 `if ! eval ...; then PROBE_FAILED` 判断，等于把「门抓到了违规」
  # 记成失败 —— 结果 7 道门全部报 probe failed，而它们的门其实是对的。
  # ⇒ 改为比对**期望 rc**。
  probe=$(reg_field "$gate" 3)
  want_rc=$(reg_field "$gate" 4)
  [ -n "$probe" ] && [ "$probe" != "—" ] || probe="{GATE} --strict"
  probe_cmd=${probe//\{GATE\}/$gate}
  [ -n "$want_rc" ] && [ "$want_rc" != "—" ] || want_rc=1

  # ⛔ 2026-10-09：**原实现在这里没有超时**。19 道 injectable 门里含
  #   需 cargo 的探针（实测 check-test-baseline 单独跑 174s），累加远超
  #   任何外层 wrapper 的耐心 ⇒ 外层 SIGTERM ⇒ **rc=124 且零输出**。
  #   零输出不是「门没说话」，而是**结构决定的**：本门把所有 print
  #   都攒到最后一行汇总才输出，中途被杀必然一个字都没有。
  #   ⇒ 加单探针上限 + 逐门流式输出（见下）。
  #   ⚠️ 用 `bash -c` 而非直接 eval：让 timeout 能对整棵进程树计时。
  #   ⚠️ timeout 默认发 SIGTERM ⇒ 探针的 `trap cleanup EXIT` **会**跑（实测），
  #     故超时不会留下注入残留；只有 SIGKILL 才会，故前置强制干净树。
  to_run "$PROBE_TIMEOUT" bash -c "$probe_cmd" >/dev/null 2>&1
  got_rc=$?
  case "$got_rc" in
    "$want_rc") ALWAYS_GREEN_PROVEN=$((ALWAYS_GREEN_PROVEN+1)) ;;
    124) PROBE_FAILED=$((PROBE_FAILED+1))
         FAIL_LIST="$FAIL_LIST  $name (⏱ 超时 ${PROBE_TIMEOUT}s —— **未获证**，非假门)\n" ;;
    137) PROBE_FAILED=$((PROBE_FAILED+1))
         FAIL_LIST="$FAIL_LIST  $name (被 SIGKILL 137 —— 探针可能残留注入文件，请查工作树)\n" ;;
    *)   PROBE_FAILED=$((PROBE_FAILED+1))
         FAIL_LIST="$FAIL_LIST  $name (want rc=$want_rc, got $got_rc ← 0=假门)\n" ;;
  esac

  # 流式：每道门跑完立刻打一行。
  # ⛔ 为什么必须有：汇总行在循环**之后**才打印 ⇒ 外层一 kill 就全丢。
  #   进度行是「被杀时唯一还在的证据」，它让部分结果仍然可用。
  printf '  … %-42s Q2=%-4s Q1=%s\n' "$name" "$cur_rc" "$got_rc"
done

# ── Q1b：登记表独有行（2026-10-14 加，有登记、无 --strict 字面量 ⇒ 主循环从未探测） ──
# 实测：21 行里 20 行指向已搬迁的 `scripts/` 幽灵路径（迁移债），仅 codemap 行可跑。
# 幽灵行只提示（ advisory ），不计失败 —— 否则一次合入 20 家的红，炸共享 CI。
# 可跑行走完整探针语义，失败进 PROBE_FAILED（与主循环同权）。
REG_ONLY_OK=0; REG_GHOST=0; REG_GHOST_LIST=""
while IFS= read -r row; do
  case "$row" in \#*|"") continue ;; esac
  r_gate=$(printf '%s' "$row" | cut -s -f1)
  r_klass=$(printf '%s' "$row" | cut -s -f2)
  [ -n "$r_gate" ] || continue
  [ "$r_klass" = "injectable" ] || continue
  # ⛔ 必须精确行匹配：`scripts/x` 是 `plugins/scripts/x` 的子串，
  # 子串匹配会把旧路径幽灵行误判为"主循环已覆盖"（实测漏掉 20 行）。
  if printf '%s\n' "$GATES" | grep -qxF "$r_gate" 2>/dev/null; then continue; fi  # 主循环已覆盖
  if [ -n "$ONLY" ]; then
    case "$r_gate" in *"$ONLY"*) ;; *) continue ;; esac
  fi
  if [ ! -f "$r_gate" ]; then
    REG_GHOST=$((REG_GHOST+1))
    REG_GHOST_LIST="$REG_GHOST_LIST  $r_gate （登记表指向幽灵路径，探针从未跑过）\n"
    continue
  fi
  r_probe=$(printf '%s' "$row" | cut -s -f3)
  r_want=$(printf '%s' "$row" | cut -s -f4)
  [ -n "$r_probe" ] && [ "$r_probe" != "—" ] || r_probe="{GATE} --strict"
  [ -n "$r_want" ] && [ "$r_want" != "—" ] || r_want=1
  r_cmd=${r_probe//\{GATE\}/$r_gate}
  to_run "$PROBE_TIMEOUT" bash -c "$r_cmd" >/dev/null 2>&1
  r_got=$?
  r_name=$(basename "$r_gate")
  case "$r_got" in
    "$r_want") REG_ONLY_OK=$((REG_ONLY_OK+1)) ;;
    124|137) PROBE_FAILED=$((PROBE_FAILED+1))
         FAIL_LIST="$FAIL_LIST  $r_name (Q1b 探针超时/被杀 —— **未获证**，非假门)\n" ;;
    *)   PROBE_FAILED=$((PROBE_FAILED+1))
         FAIL_LIST="$FAIL_LIST  $r_name (Q1b want rc=$r_want, got $r_got ← 0=假门)\n" ;;
  esac
  printf '  … %-42s Q1b=%s\n' "$r_name" "$r_got"
done <<REGROWS
$(grep -v '^#' "$REG" 2>/dev/null | grep -v '^$' || true)
REGROWS

echo "  --strict 门总数:        $TOTAL"
echo "  已登记:                $REGISTERED"
echo "  登记表独有行已探针:    $REG_ONLY_OK"
echo "  登记表幽灵行（只提示）:$REG_GHOST"
echo "  未登记（缺证据）:      $UNREGISTERED"
echo "  opaque（声明不可注入）:$OPAQUE"
echo "  本门自身（自检，不探测）:$SELF_SKIP"
echo "  ⛔ 当前恒红:            $ALWAYS_RED"
echo "  ⏱ 超时（**非**恒红证据）:$TIMED_OUT"
echo "  探针执行失败:          $PROBE_FAILED"

if [ -n "$UNREG_LIST" ]; then
  echo
  echo "--- 未登记的门（不是失败，是**缺审**）---"
  printf "%b" "$UNREG_LIST"
  echo "  ⇒ 在 $REG 加一行即可。格式："
  echo "    <gate><TAB>injectable|opaque<TAB>{GATE} --strict<TAB><rc><TAB><note>"
fi

if [ -n "$RED_LIST" ]; then
  echo
  echo "--- ⛔ 恒红的门（比没有门更坏：它训练人忽略红色）---"
  printf "%b" "$RED_LIST"
  echo "  ⇒ 两种可能，必须二选一："
  echo "    ① 门真的坏了        → 修门"
  echo "    ② 存量债已记账      → 把存量搬进 baseline 账本，--strict 只挡新增"
  echo "  ⛔ 绝不要为了让门变绿而**调大 baseline**或**删掉 --strict**。"
  echo "     那是把症状变成谎言 —— 见 N-1（2026-09-29 拆掉的 5 个幻影门）。"
fi

if [ -n "$TIMEOUT_LIST" ]; then
  echo
  echo "--- ⏱ 超时的门（**不是**恒红证据：门可能只是慢/卡住，尚未判定）---"
  printf "%b" "$TIMEOUT_LIST"
  echo "  ⇒ 加大 --gate-timeout / --probe-timeout 复跑；"
  echo "    在拿到结论之前，⛔ 不要把这些门记成「坏了」。"
fi

if [ -n "$FAIL_LIST" ]; then
  echo
  echo "--- 探针自身失败（门有效性未获证）---"
  printf "%b" "$FAIL_LIST"
fi

if [ -n "$REG_GHOST_LIST" ]; then
  echo
  echo "--- 登记表幽灵行（advisory：探针从未跑过，不计失败，归迁移 owner 刷新）---"
  printf "%b" "$REG_GHOST_LIST"
fi

if [ "$STRICT" -eq 1 ] && { [ "$UNREGISTERED" -gt 0 ] || [ "$ALWAYS_RED" -gt 0 ] || [ "$PROBE_FAILED" -gt 0 ]; }; then
  echo
  echo "FAIL(strict): $((UNREGISTERED + ALWAYS_RED + PROBE_FAILED)) 门不可信。"
  echo "  未登记=$UNREGISTERED 恒红=$ALWAYS_RED 探针失败=$PROBE_FAILED"
  exit 1
fi

echo "DONE(advisory)."
