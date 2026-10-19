#!/bin/bash
# 非空门证明：check-dead-config-flag
# 契约（scripts/probes/_lib.sh）：注入已知违规 → 跑门 → 断言门变红 → 清理。
#
# 注入形态：**零读点的 pub bool 字段**。
#   ⚠️ 首版注入写成**私有**字段（`foo: bool`）⇒ 门**不报** ⇒ 探针 FAIL。
#      原因：`_RE_FIELD_BOOL` 要求 `pub`（门只管「对外声称的配置面」，
#      私有字段不构成配置面）。⇒ 注入必须匹配门的**真实契约**，否则
#      探针会因选错形态而**假阴性** —— 那正是 check-orphan-dirs 探针
#      里记过的「选错落点得到 rc=0」同族坑。
#
# ⚠️ 断言必须**指名注入文件**：只判 rc 的话，门若因别处残留而红就会自证循环
#    （gate-registry.tsv 里 check-unwrap / check-silent-failure 的历史教训）。
set -uo pipefail
cd "$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "$0")/../../.." && pwd))" || exit 2
. plugins/scripts/probes/_lib.sh

PROBE_REL="neotrix-core/src/l6_meta/nt_probe_deadflag.rs"
MARK="nt_probe_dead_flag_never_read"

cleanup() { rm -f "$PROBE_REL"; }
trap cleanup EXIT

if [ -e "$PROBE_REL" ]; then
  echo "probe: 落点已存在，先清理" >&2
  exit 2
fi

cat > "$PROBE_REL" <<EOF
// 探针注入（scripts/probes/check-dead-config-flag.sh，注入后自动清理）。
pub struct NtProbeDeadFlag {
    pub $MARK: bool,
}
EOF

out=$(bash plugins/scripts/check-dead-config-flag.sh --strict --types bool 2>&1)

# ⛔ 断言**不得**用 `echo "$out" | grep -qF`：
#    本门输出 ~77KB > 管道容量 64KiB ⇒ echo 分数次写；grep 命中即退 ⇒
#    echo 撞 SIGPIPE(141) ⇒ `set -o pipefail` 把管道 rc 记成 141 ⇒
#    探针**假失败**（门其实指名报出了注入文件）。
#    2026-10-19 run-67 实测：check(ubuntu) Q1=1（假红），check(macos)/本机
#    同字节偶然绿 —— 与输出大小、平台读块时序相关的**竞态**，不是门缺陷。
#    case 为 bash 内建匹配：无管道、无子进程、无竞态。
case "$out" in
  *"$PROBE_REL"*)
    echo "PASS: 门指名报出 $PROBE_REL"
    exit 0
    ;;
esac

echo "FAIL: 门未报出注入的 $PROBE_REL" >&2
printf '%s\n' "$out" | tail -5 >&2
exit 1
