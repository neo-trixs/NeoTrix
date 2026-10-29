#!/bin/sh
# read 位置参数不可单独删（删掉改变后字段归属），占位即契约。
# shellcheck disable=SC2034
# worktree 门：多窗口并行时约束 worktree 的创建与回收，兼磁盘体检。
#
# 背景（2026-09-28 实测事故）：22 个 worktree 占 28G，其中 16.6G 是 target
# 编译产物；而 15 个 worktree 合计 850 处未提交改动**不在任何提交里** ——
# `git branch -a --contains` 判不出来。清理时若只看"已合入分支"就删，
# 即永久丢失；本轮我据此误删过 ratchet（4 处脏文件），靠 patch 兜底才恢复。
#
# 本脚本把 R-DISK-1~7 的人工纪律固化为门，**不代替判断，只强制证据**：
#   check  体检 + 分类（退出码：0 无可回收 / 3 有可回收 target / 4 有脏 worktree）
#   clean  清 target（零风险，仅生成物）
#   prune  移除 worktree（须双闸 + patch 兜底，且 --force 时才允许）
#
# 三条硬约束（源自 R-DISK-2/5/7）：
#   ① worktree 本体删除前必须 dirty=0，否则先 patch 兜底
#   ② patch 必须 `git apply --check --reverse` 校验可回放后才准删
#   ③ 任一判据指向"有工作"即放弃 —— 不得挑一个信的判据执行
set -u

REPO=$(git rev-parse --show-toplevel 2>/dev/null) || { echo "ERROR: 非 git 仓库"; exit 1; }
# prune-one：定向回收子命令（2026-10-18 增）——委托 nt_worktree_prune_one.sh。
# $0 解析必须在 cd "$REPO" 之前（相对路径调用时 cd 后 dirname 会错位）。
if [ "${1:-check}" = "prune-one" ]; then
  _sd=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
  shift
  exec sh "$_sd/nt_worktree_prune_one.sh" "$@"
fi
cd "$REPO" || exit 1

CMD=${1:-check}
# 目标磁盘告警阈值（MB），超过即视为可回收
TARGET_WARN_MB=${NT_WT_TARGET_MB:-1024}
SALVAGE_ROOT=${NT_WT_SALVAGE:-$REPO/.neotrix/worktree-salvage}
# 主树 target「书面保留决定」文件（TODO main-tree-target-cap 判据的另一支）：
# 存在且未过期且 cap_mb ≥ 实测 ⇒ 不再打超 cap 告警，改打一行 ℹ️（不静默）。
MAIN_TARGET_KEEP=${NT_WT_MAIN_TARGET_KEEP:-$REPO/.neotrix/main-target-keep}

say() { echo "$@"; }
hr() { say "------------------------------------------------------------"; }

# **主树必须取 `git worktree list` 的第一个条目**，不能靠
#   `REPO=$(git rev-parse --show-toplevel)` + `grep -v "^$REPO$"`。
#   旧写法有个**潜伏危险**：`--show-toplevel` **依赖 cwd** ——
#   在某个 worktree 里调用本脚本时，REPO 变成**那个 worktree**，
#   被排除的也是它 ⇒ **真正的主树会进入 `clean`（rm -rf target）和
#   `prune`（git worktree remove）的循环**。
#   ⓘ `git worktree list` 的**首条恒为主树**，这是规范位置，与 cwd 无关。
MAIN_WT=$(git worktree list --porcelain 2>/dev/null | awk '/^worktree /{print substr($0,10); exit}')

# 列出全部 worktree 路径（主仓除外）
list_worktrees() {
    git worktree list --porcelain 2>/dev/null \
        | awk '/^worktree /{print substr($0,10)}' \
        | grep -v "^${MAIN_WT}\$"
}

# 单个 worktree 的取证：路径|HEAD|分支|脏数|体积MB|targetMB|mtime
probe() {
    _d=$1
    [ -d "$_d" ] || return 1
    _h=$(git -C "$_d" rev-parse --short HEAD 2>/dev/null) || return 1
    _br=$(git -C "$_d" rev-parse --abbrev-ref HEAD 2>/dev/null || echo '?')
    _dirty=$(git -C "$_d" status --porcelain 2>/dev/null | wc -l | tr -d ' ')
    _mb=$(du -sm "$_d" 2>/dev/null | cut -f1)
    _tmb=$(du -sm "$_d/target" 2>/dev/null | cut -f1); _tmb=${_tmb:-0}
    # 最新 .rs mtime（小时数，-1h 内视为活跃）—— 不写死时间窗，R-DISK-7
    _mt=$(find "$_d" -name '*.rs' -newermt '-3 hours' 2>/dev/null | head -1)
    _active="no"; [ -n "$_mt" ] && _active="YES"
    say "$_d|$_h|$_br|$_dirty|$_mb|$_tmb|$_active"
}

cmd_check() {
    say "[worktree-gate] repo=$REPO mode=check"
    hr
    say "路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动"
    say "$(printf -- '-%.0s' {1..74})"
    tot_mb=0; tot_tmb=0; n_dirty=0; n_active=0; dirty_paths=""
    for d in $(list_worktrees); do
        line=$(probe "$d") || continue
        IFS='|' read -r p h br dirty mb tmb act <<EOF
$line
EOF
        say "$p | $h | $br | $dirty | ${mb}M | ${tmb}M | $act"
        tot_mb=$((tot_mb + mb)); tot_tmb=$((tot_tmb + tmb))
        # 记**具体路径**：原实现只报个数 ⇒ 门说「2 个 worktree 脏」，
        #   要定位是哪两个**只能手工重跑一遍**（本次实测：确实只能手工）。
        [ "$dirty" != "0" ] && { n_dirty=$((n_dirty + 1)); dirty_paths="$dirty_paths $p"; }
        [ "$act" = "YES" ] && n_active=$((n_active + 1))
    done

    # 主树**只报告、不阻断**。
    # 刻意**不**把它计入 n_dirty / tot_tmb：实测主树有 13 处未提交
    #   与 ~164GB target ⇒ 若纳入，退出码会**永久**是 4/3，
    #   而 `.githooks/pre-push` 会在**几乎每一次 push** 上硬失败。
    #   ⇒ 那是把一个诊断改进变成流程阻断，超出「让门更可观测」的范围，
    #   必须由人决定怎么处理那些改动，不能由门替人决定。
    main_line=$(probe "$MAIN_WT" 2>/dev/null || true)
    if [ -n "$main_line" ]; then
        # mp/mh/mbr/mmb/mact 虽无读取，但删掉会改变后字段的归属
        # （read 按位置分字段）。占位即契约。
        IFS='|' read -r mp mh mbr mdirty mmb mtmb mact <<EOF
$main_line
EOF
        if [ "$mdirty" != "0" ] || [ "$mtmb" != "0" ]; then
            say "[worktree-gate] ℹ️  **主树**：$mdirty 处未提交 | target ${mtmb}M（**只报告，不影响退出码**）"
            say "[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）"
            say "[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）"
        fi
        # 主树 target 超 cap：只提示，不自动删（clean 不清主树）。
        # 2026-10-30：支持「书面保留决定」(.neotrix/main-target-keep)（TODO main-tree-target-cap
        # 判据②）—— 生效内打 ℹ️；过期 / 低于实测 / 畸形 ⇒ 回到 ⚠️（fail-open，不给静默通过）。
        _keep_txt=""
        if [ -f "$MAIN_TARGET_KEEP" ]; then
            _keep_txt=$(cat "$MAIN_TARGET_KEEP" 2>/dev/null)
        fi
        _adv=$(main_target_advice "$mtmb" "${NT_WT_TARGET_CAP_MB:-10240}" "$_keep_txt" "${NT_WT_TODAY:-$(date +%Y-%m-%d)}")
        case "$_adv" in
            keep\|*)
                say "[worktree-gate] ℹ️  ${_adv#keep|}"
                say "[worktree-gate]    来源 $MAIN_TARGET_KEEP —— 到期后须重新决策或 cargo clean"
                ;;
            "") : ;;
            *)
                say "[worktree-gate] ⚠️  $_adv"
                say "[worktree-gate]    clean **不清主树**（保留 rebuild 成本判断）：需要时人工 cargo clean，先确认无 cargo/rustc 在跑"
                say "[worktree-gate]    或书面保留决定：写 $MAIN_TARGET_KEEP（cap_mb/decided/verify_by/reason；过期自动失效）"
                ;;
        esac
    fi
    hr
    say "[worktree-gate] worktree=$(( $(list_worktrees | wc -l) )) 个 | 合计 ${tot_mb}M | target 占 ${tot_tmb}M"
    say "[worktree-gate] 带未提交改动: $n_dirty 个 | 近3h有改动: $n_active 个"
    if [ "$n_active" -gt 0 ]; then
        say "[worktree-gate] ⚠️  $n_active 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删"
    fi
    if [ "$n_dirty" -gt 0 ]; then
        say "[worktree-gate] ⛔ $n_dirty 个 worktree 的未提交改动**不在任何提交里**："
        for dp in $dirty_paths; do say "[worktree-gate]      ⛔ $dp"; done
        say "[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh $0 prune"
    fi
    if [ "$tot_tmb" -ge "$TARGET_WARN_MB" ]; then
        say "[worktree-gate] ♻️  target 累计 ${tot_tmb}M ≥ ${TARGET_WARN_MB}M ⇒ 零风险可回收：sh $0 clean（闲置≥${NT_WT_IDLE_DAYS:-7}天先清 → LRU 压到 ${NT_WT_TARGET_CAP_MB:-10240}M；近 ${NT_WT_HOT_MIN:-60} 分钟动过不碰）"
    fi
    # TTL-at-creation 熔炼（2026-10-16，supervisor idle-TTL 同源）：兜底 patch 带龄报告。
    # 只报告、不自动删——patch 是他窗安全网，自动删即制造 343a346d 类事故。
    # 超 7 天未认领的由人认领后自行删除。
    if [ -d "$SALVAGE_ROOT" ]; then
        _svg_n=$(find "$SALVAGE_ROOT" -name '*.patch' 2>/dev/null | wc -l | tr -d ' ')
        _svg_mb=$(du -sm "$SALVAGE_ROOT" 2>/dev/null | cut -f1); _svg_mb=${_svg_mb:-0}
        _svg_old=$(find "$SALVAGE_ROOT" -name '*.patch' -mtime +7 2>/dev/null | wc -l | tr -d ' ')
        if [ "$_svg_n" != "0" ]; then
            say "[worktree-gate] 💾 兜底 patch 存量：$_svg_n 个 / ${_svg_mb}M（超7天未认领 $_svg_old 个，认领后自行删除）"
        fi
    fi

    # 退出码：**两条判据都报完再定，且「脏」优先于「体积」**。
    # 旧实现是 `体积 ⇒ exit 3` **先命中并 return**，于是脏判据的
    #   `exit 4` **永远到不了** ⇒ 退出码**只反映体积**。
    #   实测这不是理论问题：2 个脏 worktree、6 处未提交改动时 rc=3，
    #   而 `.githooks/pre-push` 的 `case` 里 `3)` 只打印建议、`LEAK=0`
    #   ⇒ **pre-push 当时正在放行**这些改动。掩盖 bug 是**活的**。
    # ⇒ 语义定为：脏 ⇒ 4（体积信息仍会打印）；仅体积 ⇒ 3；都无 ⇒ 0。
    #   ⓘ 行为变化：两者同时成立时 rc 由 3 变 4 ⇒ pre-push **开始真正拦截**。
    #     这是修复，但属「突然变严」，已写入 WORKTREE-GATE.md 与交接。
    if [ "$n_dirty" -gt 0 ]; then exit 4; fi
    if [ "$tot_tmb" -ge "$TARGET_WARN_MB" ]; then exit 3; fi
    exit 0
}

# ── target 回收策略（huacnlee/cargo 判据熔炼，2026-10-29）──────────────────
# 输入（stdin）: 每行 "路径|mtime_epoch|MB"
# 输出（stdout）: 每行 "clean|路径|MB|理由" 或 "keep|路径|MB|理由"
# 规则顺序固定，不跳步：
#   ① 最近 NT_WT_HOT_MIN 分钟（默认 60）动过 ⇒ 不碰（可能正有构建在写）
#   ② 闲置 ≥ NT_WT_IDLE_DAYS 天（默认 7）⇒ 先清，不看容量
#   ③ 其余按 mtime 升序（LRU）清理，直到保留总量 < NT_WT_TARGET_CAP_MB（默认 10240）
#      保留总量 = 热的 + 未被清理的候选；闲置项本就要删，不计入。
# 纯策略：不碰文件系统、不删东西，便于 selftest 用合成数据证伪。
plan_clean() {
    _now=${NT_WT_NOW:-$(date +%s)}
    _idle_s=$(( ${NT_WT_IDLE_DAYS:-7} * 86400 ))
    _hot_s=$(( ${NT_WT_HOT_MIN:-60} * 60 ))
    _cap=${NT_WT_TARGET_CAP_MB:-10240}
    _tmp=$(mktemp -d "${TMPDIR:-/tmp}/nt-wt-plan.XXXXXX") || return 2
    while IFS='|' read -r _p _m _mb; do
        [ -n "$_p" ] || continue
        _age=$(( _now - _m ))
        if [ "$_age" -lt "$_hot_s" ]; then
            printf '%s|%s\n' "$_p" "$_mb" >> "$_tmp/hot"
        elif [ "$_age" -ge "$_idle_s" ]; then
            printf '%s|%s\n' "$_p" "$_mb" >> "$_tmp/idle"
        else
            printf '%s|%s|%s\n' "$_m" "$_p" "$_mb" >> "$_tmp/lru"
        fi
    done
    _total=0
    if [ -f "$_tmp/hot" ]; then
        while IFS='|' read -r _p _mb; do
            _total=$(( _total + _mb ))
            printf 'keep|%s|%s|hot\n' "$_p" "$_mb"
        done < "$_tmp/hot"
    fi
    if [ -f "$_tmp/idle" ]; then
        while IFS='|' read -r _p _mb; do
            printf 'clean|%s|%s|idle\n' "$_p" "$_mb"
        done < "$_tmp/idle"
    fi
    if [ -f "$_tmp/lru" ]; then
        while IFS='|' read -r _m _p _mb; do
            _total=$(( _total + _mb ))
        done < "$_tmp/lru"
        sort -t'|' -k1,1n "$_tmp/lru" > "$_tmp/lru.sorted"
        while IFS='|' read -r _m _p _mb; do
            if [ "$_total" -ge "$_cap" ]; then
                printf 'clean|%s|%s|lru\n' "$_p" "$_mb"
                _total=$(( _total - _mb ))
            else
                printf 'keep|%s|%s|under-cap\n' "$_p" "$_mb"
            fi
        done < "$_tmp/lru.sorted"
    fi
    rm -rf "$_tmp"
}

# 主树 target 超 cap 时的提示行；空串表示不提示。纯函数，selftest 可证伪。
# 为什么只提示不清理：主树 target 是当前窗口正在用的构建缓存，清掉即全量重建；
# 该不该付这个代价只能由人判断（见 cmd_check 里「主树只报告」的理由）。
#
# 2026-10-30 加「书面保留决定」通道（TODO main-tree-target-cap 判据②）：
#   $3 = 决定文件内容（KEY: value 文本），$4 = 今天（YYYY-MM-DD，selftest 注入用）。
#   生效条件（三条全中才免告警，缺任一 ⇒ 照旧告警 = fail-open）：
#     ① cap_mb 可解析为正整数 ② cap_mb ≥ 实测 MB ③ verify_by ≥ 今天（过期即失效）
#   生效时返回 `keep|<说明>`（调用方打 ℹ️，不是静默通过）。
main_target_advice() {
    _m=${1:-0}
    _c=${2:-10240}
    _keep=${3:-}
    _today=${4:-$(date +%Y-%m-%d)}
    if [ -n "$_keep" ]; then
        _kc=$(printf '%s\n' "$_keep" | sed -n 's/^cap_mb:[[:space:]]*\([0-9][0-9]*\).*/\1/p' | head -1)
        # 严格 YYYY-MM-DD：畸形日期不得换取免告警（防「空白支票」）
        _kexp=$(printf '%s\n' "$_keep" | sed -n 's/^verify_by:[[:space:]]*\([0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}\)[[:space:]]*$/\1/p' | head -1)
        _kc=${_kc:-0}
        if [ "$_kc" -gt 0 ] && [ "$_kc" -ge "$_m" ] && [ -n "$_kexp" ]; then
            # ISO 日期去连字符后按整数比较（2026-11-13 > 2026-10-30）
            _exp_n=$(printf '%s' "$_kexp" | tr -d '-')
            _today_n=$(printf '%s' "$_today" | tr -d '-')
            if [ "$_exp_n" -ge "$_today_n" ]; then
                printf 'keep|主树 target %sM ≤ 保留决定 cap %sM（verify_by %s，未到期）\n' \
                    "$_m" "$_kc" "$_kexp"
                return 0
            fi
        fi
    fi
    [ "$_m" -ge "$_c" ] || return 0
    printf '主树 target %sM ≥ cap %sM（超 %sM）\n' "$_m" "$_c" "$((_m - _c))"
}

cmd_clean() {
    # 派发器是 `cmd_clean "${2:-}"` —— flag 已被传成**函数内的 $1**（同 prune）。
    DRY=${1:-}   # set -u 下必须显式兜底
    if [ "$DRY" = "--dry-run" ]; then
        say "[worktree-gate] mode=clean --dry-run —— 只报告删什么，不删（T3MP3ST 熔炼）"
    else
        say "[worktree-gate] mode=clean —— 仅删 target（生成物，已 gitignore）"
    fi
    # 有 cargo 在跑时不碰（R-DISK-4）
    if pgrep -x cargo >/dev/null 2>&1 || pgrep -x rustc >/dev/null 2>&1; then
        say "[worktree-gate] ⛔ 检测到 cargo/rustc 在运行 ⇒ 让位（R-DISK-4）"; exit 2
    fi
    say "[worktree-gate] 策略: 闲置≥${NT_WT_IDLE_DAYS:-7}天先清 → LRU 压到 ${NT_WT_TARGET_CAP_MB:-10240}M; 近 ${NT_WT_HOT_MIN:-60} 分钟动过不碰"
    _rows=$(mktemp "${TMPDIR:-/tmp}/nt-wt-rows.XXXXXX") || exit 2
    _plan=$(mktemp "${TMPDIR:-/tmp}/nt-wt-planin.XXXXXX") || { rm -f "$_rows"; exit 2; }
    for d in $(list_worktrees); do
        # 体积先量（实删后路径即消失，事后 du 量不到；set -u 下空值会炸算术）。
        [ -e "$d/target" ] || [ -L "$d/target" ] || continue
        mb=$(du -sm "$d/target" 2>/dev/null | cut -f1); mb=${mb:-0}
        mt=$(stat -f %m "$d/target" 2>/dev/null || stat -c %Y "$d/target" 2>/dev/null || echo 0)
        printf '%s|%s|%s\n' "$d/target" "$mt" "$mb" >> "$_rows"
    done
    plan_clean < "$_rows" > "$_plan"
    freed=0
    while IFS='|' read -r _act _t _mb _why; do
        [ -n "$_act" ] || continue
        if [ "$_act" != "clean" ]; then
            say "  ➖ 保留 $_t (${_mb}M, ${_why})"
            continue
        fi
        _root=${_t%/target}
        if clean_one "$_root" "$_t" "$DRY"; then
            say "     理由: $_why"
            freed=$((freed + _mb))
        fi
    done < "$_plan"
    rm -f "$_rows" "$_plan"
    if [ "$DRY" = "--dry-run" ]; then
        say "[worktree-gate] dry-run 计 ${freed}M 可回收（未动）"
    else
        say "[worktree-gate] 释放 ${freed}M"
    fi
    # R-DISK-3：复验脏文件计数未变
    say "[worktree-gate] 复验各 worktree 脏文件计数："
    for d in $(list_worktrees); do
        say "  $(basename "$d"): $(git -C "$d" status --porcelain 2>/dev/null | wc -l | tr -d ' ') 处"
    done
    exit 0
}

# disktree 熔炼（2026-10-16，MIT）：删除守卫三件。
#   ① 只删扫描根下（路径前缀校验，防注入/错配）；
#   ② 拒绝 symlink（target 若是链接，rm -rf 会杀到别处去）；
#   ③ 挂载边界停删（device 不一致即跨卷，拒绝）。
# 任一不过即跳过并给理由（blocked+reason 即 disktree Plan 语义）；方向 fail-safe：
# 只会多跳过、永不多删。$1=worktree 根，$2=待删 target（显式传参，守卫才可证伪），
# $3=--dry-run 或空。返回 0=已删或已报告。
clean_one() {
    _cd=$1; _ct=$2; _cdry=${3:-}
    # 不存在（且非断链）即无事，静默过
    if [ ! -e "$_ct" ] && [ ! -L "$_ct" ]; then return 1; fi
    case "$_ct" in
        "$_cd"/*) ;;
        *) say "  ⛔ $_ct 不在 $_cd 之下 ⇒ 拒绝（根下守卫）"; return 1 ;;
    esac
    case "$_ct" in
        *"..") say "  ⛔ $_ct 含 .. ⇒ 拒绝（根下守卫）"; return 1 ;;
        *"/../"*) say "  ⛔ $_ct 含 .. ⇒ 拒绝（根下守卫）"; return 1 ;;
    esac
    if [ -L "$_ct" ]; then
        say "  ⛔ $_ct 是 symlink ⇒ 拒绝（链接守卫）"; return 1
    fi
    _dev_wt=$(stat -f %d "$_cd" 2>/dev/null || stat -c %d "$_cd" 2>/dev/null || echo "?")
    _dev_t=$(stat -f %d "$_ct" 2>/dev/null || stat -c %d "$_ct" 2>/dev/null || echo "!")
    if [ "$_dev_wt" != "$_dev_t" ]; then
        say "  ⛔ ${_ct} 与 worktree 跨卷（dev ${_dev_wt} vs ${_dev_t}）⇒ 拒绝（挂载守卫）"; return 1
    fi
    _cmb=$(du -sm "$_ct" 2>/dev/null | cut -f1)
    if [ "$_cdry" = "--dry-run" ]; then
        say "  🖋  可清 $_ct (${_cmb}M，dry-run 未动)"; return 0
    fi
    rm -rf "$_ct" && { say "  ✅ 清 $_ct (${_cmb}M)"; return 0; }
    return 1
}

salvage_one() {
    # $1=worktree 路径；导出 patch+清单并校验可回放，返回 0=已兜底
    _d=$1
    _name=$(basename "$_d")
    mkdir -p "$SALVAGE_ROOT" || return 1
    _pf="$SALVAGE_ROOT/${_name}.patch"
    _ut="$SALVAGE_ROOT/${_name}.untracked.txt"
    git -C "$_d" diff > "$_pf" 2>/dev/null
    git -C "$_d" status --porcelain | grep '^??' > "$_ut" 2>/dev/null
    if [ -s "$_pf" ] && git -C "$_d" apply --check --reverse "$_pf" 2>/dev/null; then
        say "  ✅ $_name 已兜底 $(du -k "$_pf" | cut -f1)K + $(wc -l < "$_ut" | tr -d ' ') 未跟踪"
        return 0
    fi
    if [ ! -s "$_pf" ] && [ ! -s "$_ut" ]; then
        say "  ➖ $_name 无需兜底（无改动）"; return 0
    fi
    say "  ⛔ $_name 兜底校验未过 ⇒ 拒绝删除"; return 1
}

cmd_prune() {
    # 派发器是 `cmd_prune "${2:-}"` —— flag 已被传成**函数内的 $1**。
    #    原先这里读 $2（函数内不存在）⇒ FORCE 恒空 ⇒ `prune --force` 静默空转，
    #    永远走不到 `git worktree remove`。文档化的 --force 实际从来没生效过。
    #    2026-09-29 修复：改读 $1。改前请用 `prune` 输出核对 mode 行是否含 `--force`。
    FORCE=${1:-}   # set -u 下必须显式兜底，否则未传时报 unbound variable
    say "[worktree-gate] mode=prune${FORCE:+ --force} —— 双闸 + patch 兜底（R-DISK-2/5）"
    for d in $(list_worktrees); do
        _name=$(basename "$d")
        _h=$(git -C "$d" rev-parse --short HEAD 2>/dev/null)
        _dirty=$(git -C "$d" status --porcelain 2>/dev/null | wc -l | tr -d ' ')
        _merged=$(git branch -a --contains "$_h" 2>/dev/null | wc -l | tr -d ' ')
        # 判据三：近 3h 有 .rs 改动 ⇒ 他窗在用，放弃（R-DISK-7）
        # 2026-09-29 修正判据顺序：该判据原为**首道**，但它是个 mtime 启发式，
        #    无法区分「他窗正在写」与「我自己刚做完」——`git merge`/checkout 会刷新
        #    全树 .rs 的 mtime，于是自己刚收工的干净 worktree 也被判成他窗在用，
        #    永远清不掉（本会话实测：merge-test 与 integrate 均被误拦）。
        #    但 mtime 只在「有东西可能丢」时才有意义：
        #      · worktree 干净 + HEAD 已含于某分支 ⇒ `git worktree remove` 可证无损，
        #        此时 mtime 无关紧要；
        #      · worktree 脏 ⇒ 才真有可能丢未提交改动，此时 mtime 判据才有意义。
        #    故改为：脏 → 先走 mtime 判据 + patch 兜底；干净 → 跳过 mtime 直通双闸。
        #    这让门更**准确**（去掉误报），不是放松（脏 worktree 的保护完全不变）。
        _was_clean=0
        if [ "$_dirty" != "0" ]; then
            _hot=$(find "$d" -name '*.rs' -newermt '-3 hours' 2>/dev/null | wc -l | tr -d ' ')
            if [ "$_hot" != "0" ]; then
                say "  ⏭  $_name 脏($_dirty 处) 且近3h有 $_hot 个 .rs 改动 ⇒ 疑似他窗在用，跳过"; continue
            fi
            say "  💾 $_name 有 $_dirty 处未提交改动 ⇒ 先兜底"
            salvage_one "$d" || continue
        else
            _was_clean=1
        fi
        if [ "$_merged" = "0" ]; then
            say "  ⏭  $_name HEAD($_h) 未含于任何分支，跳过"; continue
        fi
        if [ "$FORCE" != "--force" ]; then
            say "  🖋  $_name 可删（双闸通过）。加 --force 才实际执行"; continue
        fi
        # disktree 熔炼：执行前重验（scan 与执行间的 TOCTOU，他窗可能在此间写入）。
        # 只对 scan 时干净的 worktree 重验：它在本轮未走 patch 兜底，新脏必须拦；
        # 脏→已兜底的不重验（patch 已落盘，删之可恢复），保持原流程。
        # 方向是 fail-safe 的：只会多跳过、永不多删。
        if [ "${_was_clean:-0}" = "1" ]; then
            _redirty=$(git -C "$d" status --porcelain 2>/dev/null | wc -l | tr -d ' ')
            if [ "$_redirty" != "0" ]; then
                say "  ⏭  $_name 在执行前变脏($_redirty 处) ⇒ 疑似他窗写入，跳过（下轮清）"; continue
            fi
        fi
        git worktree remove --force "$d" 2>&1 | sed 's|^|     |'
    done
    git worktree prune
    say "[worktree-gate] 剩余 worktree: $(list_worktrees | wc -l | tr -d ' ') 个"
    exit 0
}

# T3MP3ST 熔炼（2026-10-16）：every-script --self-test。
# 合成夹具（/tmp＋trap 回收，不碰共享树），断言 clean_one 的行为语义：
#   真目录→可删（dry-run 不动、实删消失）；symlink／根外／断链→拒绝且不动别处。
# SQUEEZE §1b  awaited 的「--selftest 式合成夹具」即此（先覆盖 clean 面；
# prune 实删路径仍待隔离台，维持原判如实记）。
cmd_selftest() {
    say "[worktree-gate] mode=selftest —— 合成夹具（/tmp，trap 回收）"
    _fx=$(mktemp -d /tmp/nt-wt-selftest-XXXXXX) || { say "FAIL: mktemp 失败"; exit 1; }
    trap 'rm -rf "$_fx"' EXIT
    _pass=0; _fail=0
    _assert() {
        # $1=标签 $2=条件命令…（用 "$@" 重跑）
        _label=$1; shift
        if "$@" >/dev/null 2>&1; then _pass=$((_pass + 1)); say "  ✅ $_label";
        else _fail=$((_fail + 1)); say "  ❌ $_label"; fi
    }
    _assert_not() {
        _label=$1; shift
        # 必须用 ${_label} 花括号式：macOS /bin/sh 是 bash 3.2，
        #   `set -u` 下 `$var` 紧跟全角字符会被解析进变量名（如 `$_label（`
        #   读成 `label（` ⇒ unbound crash；2026-10-16 变异探针实锤——绿跑从未
        #   走进此分支，bug 潜伏，mutant 一跑即炸。
        if "$@" >/dev/null 2>&1; then _fail=$((_fail + 1)); say "  ❌ ${_label}（应拒绝却放行）";
        else _pass=$((_pass + 1)); say "  ✅ ${_label}"; fi
    }
    mkdir -p "$_fx/wt/target" "$_fx/elsewhere"
    echo x > "$_fx/wt/target/f.o"
    echo y > "$_fx/elsewhere/f.o"
    # 1. 真目录 dry-run：放行＋不动
    _assert "真目录dry-run放行" clean_one "$_fx/wt" "$_fx/wt/target" "--dry-run"
    _assert "dry-run未动文件" test -f "$_fx/wt/target/f.o"
    # 2. 真目录实删：放行＋消失
    _assert "真目录实删放行" clean_one "$_fx/wt" "$_fx/wt/target" ""
    _assert_not "实删后目录消失" test -d "$_fx/wt/target"
    # 3. symlink 拒绝：链接在，别处不动
    mkdir -p "$_fx/wt2" && ln -s "$_fx/elsewhere" "$_fx/wt2/target"
    _assert_not "symlink拒绝" clean_one "$_fx/wt2" "$_fx/wt2/target" ""
    _assert "symlink别处不动" test -f "$_fx/elsewhere/f.o"
    _assert "symlink本身不动" test -L "$_fx/wt2/target"
    # 4. 根外拒绝：显式错配对（根 A＋目标 B）必须拦
    mkdir -p "$_fx/other/target" && echo z > "$_fx/other/target/f.o"
    _assert_not "根外拒绝" clean_one "$_fx/wt" "$_fx/other/target" ""
    _assert "根外别处不动" test -f "$_fx/other/target/f.o"
    # 4b. .. 穿透拒绝
    _assert_not "点点拒绝" clean_one "$_fx/wt" "$_fx/wt/../other/target" ""
    _assert "点点别处不动" test -f "$_fx/other/target/f.o"
    # 5. 不存在静默跳过（返回非 0，调用方 continue）
    _assert_not "不存在跳过" clean_one "$_fx/nonexist" "$_fx/nonexist/target" ""
    # 6. 回收策略（纯函数，合成数据）：热保留 / 闲置先清 / LRU 到上限
    _now=1000000000
    _day=86400
    _plan_out=$(printf '%s\n' \
        "$_fx/wt/hot|$((_now - 600))|100" \
        "$_fx/wt/idle|$((_now - 10 * _day))|200" \
        "$_fx/wt/old|$((_now - 2 * _day))|9000" \
        "$_fx/wt/new|$((_now - 1 * _day))|5000" \
        | NT_WT_NOW=$_now NT_WT_IDLE_DAYS=7 NT_WT_HOT_MIN=60 NT_WT_TARGET_CAP_MB=10000 plan_clean)
    _assert "策略-热target保留" sh -c "printf '%s\n' '$_plan_out' | grep -q 'keep|$_fx/wt/hot|100|hot'"
    _assert "策略-闲置先清" sh -c "printf '%s\n' '$_plan_out' | grep -q 'clean|$_fx/wt/idle|200|idle'"
    _assert "策略-LRU清最旧" sh -c "printf '%s\n' '$_plan_out' | grep -q 'clean|$_fx/wt/old|9000|lru'"
    _assert "策略-压到上限内保留新" sh -c "printf '%s\n' '$_plan_out' | grep -q 'keep|$_fx/wt/new|5000|under-cap'"
    # 热目录即使独占超上限也不许清
    _plan_hot=$(printf '%s\n' "$_fx/wt/hot|$((_now - 60))|20000" \
        | NT_WT_NOW=$_now NT_WT_HOT_MIN=60 NT_WT_TARGET_CAP_MB=10000 plan_clean)
    _assert "策略-热target不因超限被清" sh -c "printf '%s\n' '$_plan_hot' | grep -q 'keep|$_fx/wt/hot|20000|hot'"
    _assert_not "策略-热target不出现在clean" sh -c "printf '%s\n' '$_plan_hot' | grep -q '^clean|'"
    # 7. 主树超 cap 提示：超了要说，没超不许刷噪声
    _adv_over=$(main_target_advice 10524 10240)
    _adv_under=$(main_target_advice 100 10240)
    _assert "策略-主树超cap有提示" sh -c "printf '%s\n' '$_adv_over' | grep -q '超 284M'"
    _assert_not "策略-主树未超cap无提示" sh -c "printf '%s\n' '$_adv_under' | grep -q '超 '"
    # 7b. 主树 target「书面保留决定」（2026-10-30，TODO main-tree-target-cap 判据②）：
    #     生效内免告警；到期 / ceiling 不足 / 缺字段 / 畸形日期 ⇒ 必回告警（fail-open）。
    _kp_ok='cap_mb: 12288
verify_by: 2999-01-01
reason: selftest'
    _kp_exp='cap_mb: 12288
verify_by: 2000-01-01
reason: selftest'
    _kp_low='cap_mb: 8000
verify_by: 2999-01-01
reason: selftest'
    _kp_nocap='verify_by: 2999-01-01
reason: selftest'
    _kp_baddate='cap_mb: 12288
verify_by: 2999-1-1
reason: selftest'
    _adv_keep_ok=$(main_target_advice 10652 10240 "$_kp_ok" 2026-10-30)
    _assert "保留决定-生效内打keep行(不静默)" sh -c "printf '%s\n' '$_adv_keep_ok' | grep -q '^keep|'"
    _assert_not "保留决定-生效内不打超cap告警" sh -c "printf '%s\n' '$_adv_keep_ok' | grep -q '超 '"
    _adv_keep_exp=$(main_target_advice 10652 10240 "$_kp_exp" 2026-10-30)
    _assert "保留决定-到期必回告警" sh -c "printf '%s\n' '$_adv_keep_exp' | grep -q '超 412M'"
    _adv_keep_low=$(main_target_advice 10652 10240 "$_kp_low" 2026-10-30)
    _assert "保留决定-ceiling低于实测必告警" sh -c "printf '%s\n' '$_adv_keep_low' | grep -q '超 412M'"
    _adv_keep_nocap=$(main_target_advice 10652 10240 "$_kp_nocap" 2026-10-30)
    _assert "保留决定-缺cap_mb必告警" sh -c "printf '%s\n' '$_adv_keep_nocap' | grep -q '超 412M'"
    _adv_keep_baddate=$(main_target_advice 10652 10240 "$_kp_baddate" 2026-10-30)
    _assert "保留决定-畸形日期不得免告警" sh -c "printf '%s\n' '$_adv_keep_baddate' | grep -q '超 412M'"
    trap - EXIT
    rm -rf "$_fx"
    say "[worktree-gate] selftest: $_pass 通过 / $_fail 失败"
    [ "$_fail" = "0" ]
}

case "$CMD" in
    check) cmd_check ;;
    clean) cmd_clean "${2:-}" ;;
    prune) cmd_prune "${2:-}" ;;
    selftest) cmd_selftest ;;
    *) say "用法: sh $0 {check|clean [--dry-run]|prune [--force]|prune-one <path> [--now]|selftest}"; exit 1 ;;
esac
