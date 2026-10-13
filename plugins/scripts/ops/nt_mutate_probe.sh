#!/usr/bin/env bash
# nt_mutate_probe.sh — 变异探针隔离器（T14，defending-code-reference-harness H2 熔炼）
#
# ## 为什么要有这个工具
#
# Harness 的 Verify 纪律：在与发现隔离的环境里证实，且只过最小载荷
# （find→grader 只过 PoC）。我方变异验证跑在工作树里，本会话已出两次事：
#   ① 探针注释险被提交进主干（他窗随时可能提交工作树文件）；
#   ② python 还原破坏 `payload_contract` 方法体（只剩注释无函数体）。
# 本工具把"快照→施变异→探针→还原→hash 验还原"做成机械流程：
# 还原破坏自动判红，不再靠人眼。
#
# ## 用法
#
#   bash plugins/scripts/ops/nt_mutate_probe.sh \
#     --file <路径> --mutate <python脚本> [--expect-red|--expect-green] -- <探针命令...>
#   bash plugins/scripts/ops/nt_mutate_probe.sh --selftest   # hermetic 三路断言
#
# ## 规则
#
#   - 还原只用 `cp` 快照，⛔ 禁用 `git checkout --`（会连带丢他窗同文件 WIP）。
#   - 缺省 --expect-red（门探针：变异后门必须红）；--expect-green 用于回归探针。
#   - 裁决：(rc≠0)==expect-red ? KILLED : SURVIVED；hash 失配 ⇒ FAIL（还原破坏）。
#
# bash-3.2-safe style. `bash -n` before commit.
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2

SELFTEST=0
SHOW_HELP=0
MFILE=""
MUTATE=""
EXPECT_RED=1
while [ "$#" -gt 0 ]; do
  case "$1" in
    --selftest) SELFTEST=1; shift ;;
    --help|-h) SHOW_HELP=1; shift ;;
    --expect-red) EXPECT_RED=1; shift ;;
    --expect-green) EXPECT_RED=0; shift ;;
    --file=*) MFILE="${1#--file=}"; shift ;;
    --mutate=*) MUTATE="${1#--mutate=}"; shift ;;
    --file|--mutate) echo "用法：--file=<路径> --mutate=<脚本>（= 式）" >&2; exit 2 ;;
    --) shift; break ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done
# -- 后的剩余参数即探针命令
PROBE=("$@")

if [ "$SHOW_HELP" -eq 1 ]; then
  sed -n '2,20p' "$0"
  exit 0
fi

# 可移植 hash（darwin shasum / linux sha256sum）
sha256_of() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    sha256sum "$1" | awk '{print $1}'
  fi
}

run_probe() {
  local target_file="$1" mutate_py="$2" expect_red="$3"
  shift 3
  if [ ! -f "$target_file" ]; then
    echo "MUTATE-PROBE: FAIL 目标文件不存在：$target_file"
    return 2
  fi
  if [ ! -f "$mutate_py" ]; then
    echo "MUTATE-PROBE: FAIL 变异脚本不存在：$mutate_py"
    return 2
  fi
  if [ "$#" -eq 0 ]; then
    echo "MUTATE-PROBE: FAIL 未给探针命令（-- 后）"
    return 2
  fi
  local sha_before bak rc sha_after cp_rc
  sha_before="$(sha256_of "$target_file")"
  bak="$(mktemp /tmp/nt-mutate-XXXXXX.bak)"
  cp "$target_file" "$bak"
  python3 "$mutate_py" || {
    echo "MUTATE-PROBE: FAIL 变异脚本执行失败（探针未跑，已还原）"
    cp "$bak" "$target_file"
    rm -f "$bak"
    return 2
  }
  "$@" >/dev/null 2>&1; rc=$?
  cp "$bak" "$target_file"; cp_rc=$?
  rm -f "$bak"
  sha_after="$(sha256_of "$target_file")"
  # 还原破坏（cp 失败或 hash 失配）即 FAIL：此时目标文件可能仍含变异，
  # 必须 loud 报错由人处理，⛔ 不静默二次还原（会掩盖事故）。
  if [ "$cp_rc" -ne 0 ] || [ "$sha_after" != "$sha_before" ]; then
    echo "MUTATE-PROBE: FAIL 还原破坏（hash 失配：${sha_before:0:12} → ${sha_after:0:12}，cp_rc=${cp_rc}）"
    return 1
  fi
  local went_red=0
  [ "$rc" -ne 0 ] && went_red=1
  if [ "$went_red" -eq "$expect_red" ]; then
    echo "MUTATE-PROBE: KILLED（变异后探针 rc=${rc}，还原完好）"
    return 0
  fi
  echo "MUTATE-PROBE: SURVIVED（变异后探针 rc=${rc}，期望反转 ⇒ 判据假阴性）"
  return 1
}

if [ "$SELFTEST" -eq 1 ]; then
  echo "=== nt_mutate_probe SELFTEST ==="
  ok_all=1
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  # 世界：toy 门（grep 标记行）+ toy 文件
  printf 'KEEPME\n' > "$TMP/victim.txt"
  printf '#!/usr/bin/env bash\ngrep -q KEEPME "$1"\n' > "$TMP/toygate.sh"
  chmod +x "$TMP/toygate.sh"
  # 变异A：删标记行（门该红）
  printf 'p=open("%s").read()\nopen("%s","w").write(p.replace("KEEPME",""))\n' "$TMP/victim.txt" "$TMP/victim.txt" > "$TMP/mut_kill.py"
  # 变异B：空操作（门该绿）
  printf 'pass\n' > "$TMP/mut_noop.py"

  out="$(run_probe "$TMP/victim.txt" "$TMP/mut_kill.py" 1 "$TMP/toygate.sh" "$TMP/victim.txt")"; rc=$?
  echo "$out" | grep -q 'KILLED' && [ "$rc" -eq 0 ] && echo "  ✅ 路A: 杀伤性变异 ⇒ KILLED" || { echo "  ❌ 路A 未 KILLED（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  out="$(run_probe "$TMP/victim.txt" "$TMP/mut_noop.py" 1 "$TMP/toygate.sh" "$TMP/victim.txt")"; rc=$?
  echo "$out" | grep -q 'SURVIVED' && [ "$rc" -eq 1 ] && echo "  ✅ 路B: 空变异 ⇒ SURVIVED（判据打不死它，诚实上报）" || { echo "  ❌ 路B 未 SURVIVED（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 路C： hostile 探针删掉快照 bak（模拟共享树并发破坏/备份丢失）⇒
  # cp 还原失败 ⇒ 必须报 FAIL 还原破坏（rc=1），不得误判 KILLED/SURVIVED。
  # 注：glob 删 /tmp/nt-mutate-*.bak 在 hermetic 自验环境安全；生产探针禁此写法。
  printf '#!/usr/bin/env bash\nrm -f /tmp/nt-mutate-*.bak\nexit 0\n' > "$TMP/evilprobe.sh"
  chmod +x "$TMP/evilprobe.sh"
  out="$(run_probe "$TMP/victim.txt" "$TMP/mut_noop.py" 0 "$TMP/evilprobe.sh" "$TMP/victim.txt")"; rc=$?
  echo "$out" | grep -q '还原破坏' && [ "$rc" -eq 1 ] && echo "  ✅ 路C: 快照丢失 ⇒ FAIL 还原破坏" || { echo "  ❌ 路C 未判还原破坏（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }
  # 路C 后还原失败，文件保持变异态（fail loud）；重建受害文件以保环境干净。
  printf 'KEEPME\n' > "$TMP/victim.txt"

  echo "=== SELFTEST 结论 ==="
  if [ "$ok_all" -eq 1 ]; then
    echo "PASS：KILLED/SURVIVED/还原破坏三路全过 ⇒ 探针隔离器可用"
    exit 0
  fi
  echo "FAIL：有路没过 ⇒ ⛔ 不得上线"
  exit 1
fi

if [ -z "$MFILE" ] || [ -z "$MUTATE" ]; then
  echo "用法：$0 --file=<路径> --mutate=<脚本> [--expect-red|--expect-green] -- <探针命令...>" >&2
  exit 2
fi
run_probe "$MFILE" "$MUTATE" "$EXPECT_RED" "${PROBE[@]}"
