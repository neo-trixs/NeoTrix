#!/usr/bin/env bash
# 安全提交 —— 治共享工作树里的「双向 index 污染」。
#
# 背景（2026-10-21 实测）
# ----------------------
# ① 提交夹带：共享 index 里可能躺着**别窗的暂存文件**。实测本窗 `git add` 之后
#    暂存区里就有他窗 4 个文件（pet 吸收那批）⇒ 直接 commit 就是一次夹带。
# ② 反向污染：他窗一次目录级 `git add`（或 `-A`）会把我**已经提交**的文件以
#    **旧内容**重新塞进共享 index（实测我的守卫与交接件被退回 −57 行）⇒
#    他窗下一次 commit 就会静默撤销我的修复。
#
# 本脚本把两件事一次做完
# -----------------------
# 1. 提交走**临时索引**（`GIT_INDEX_FILE` + `read-tree HEAD`）⇒ 提交里只有
#    我声明的路径，共享 index 完全不动。
# 2. 提交后立刻把**我这几个文件**在共享 index 里的条目复位到 HEAD
#    （`git restore --staged --source=HEAD`）⇒ 把别人扫进来的「我的旧副本」
#    踢出去。**只对自己声明的文件做**，他窗的暂存条目一律不动。
#
# 用法
# ----
#   # 先写声明清单（一行一个路径，可含目录）
#   printf '%s\n' plugins/scripts/ops/foo.py docs/sessions/2026-10/handoff-x.md > /tmp/decl.txt
#   bash plugins/scripts/ops/nt_commit_safe.sh --declared /tmp/decl.txt --message "feat: …"
#   bash plugins/scripts/ops/nt_commit_safe.sh --declared /tmp/decl.txt --message "…" --dry-run
#   bash plugins/scripts/ops/nt_commit_safe.sh --selftest
#
# 退出码：0=提交成功；1=用法错/自证失败/声明与实际不符（**未提交**）；2=git 失败。
set -u
# 仓库根：默认取本脚本所在仓库；可用 NT_COMMIT_SAFE_ROOT 覆盖（自证与 worktree 场景用）
REPO_ROOT="${NT_COMMIT_SAFE_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)}"
cd "$REPO_ROOT" || exit 2

DECL=""
MSG=""
DRY=0
SELFTEST=0
REPAIR=0

while [ $# -gt 0 ]; do
  case "$1" in
    --declared)
      DECL="${2:-}"
      shift 2
      ;;
    --message)
      MSG="${2:-}"
      shift 2
      ;;
    --dry-run)
      DRY=1
      shift
      ;;
    --repair-index)
      REPAIR=1
      shift
      ;;
    --selftest)
      SELFTEST=1
      shift
      ;;
    -h | --help)
      sed -n '2,34p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *)
      echo "用法：--declared <清单> --message <信息> [--dry-run] [--repair-index] [--selftest]" >&2
      exit 1
      ;;
  esac
done

# ── 自证：死/活两态 ────────────────────────────────────────────────────
if [ "$SELFTEST" = "1" ]; then
  TMP="$(mktemp -d "${TMPDIR:-/tmp}/nt_commit_safe_selftest.XXXXXX")"
  trap 'rm -rf "$TMP"' EXIT
  cd "$TMP" || exit 2
  git init -q .
  git config user.email selftest@example.com
  git config user.name selftest
  printf 'a\n' >mine.txt
  printf 'b\n' >theirs.txt
  git add mine.txt theirs.txt
  git commit -qm init
  # 模拟「他窗的暂存文件躺在 index 里」
  printf 'c\n' >foreign.txt
  git add foreign.txt
  # 我的工作树改动
  printf 'a2\n' >mine.txt
  printf '%s\n' "mine.txt" >decl.txt
  OUT="$(NT_COMMIT_SAFE_ROOT="$TMP" bash "$REPO_ROOT/plugins/scripts/ops/nt_commit_safe.sh" \
    --declared "$TMP/decl.txt" --message "selftest commit" 2>&1)"
  RC=$?
  if [ "$RC" -ne 0 ]; then
    echo "selftest FAIL: 包装脚本返回 $RC"
    printf '%s\n' "$OUT" | tail -5
    exit 1
  fi
  FILES="$(git show --name-only --format= HEAD)"
  case "$FILES" in
    *foreign.txt*)
      echo "selftest FAIL: 提交里混进了他窗的暂存文件"
      exit 1
      ;;
  esac
  case "$FILES" in
    *mine.txt*) ;;
    *)
      echo "selftest FAIL: 提交里没有我声明的文件"
      exit 1
      ;;
  esac
  # 他窗的暂存必须仍在（我不动他窗的工作面）
  if ! git diff --cached --name-only | grep -q foreign.txt; then
    echo "selftest FAIL: 他窗的暂存被本脚本动掉了"
    exit 1
  fi
  # ── 第二态：--repair-index（治「别窗把我的文件暂存成删除」）──────────
  # 模拟：别窗 `git rm --cached` 把我的文件从 index 移除（文件留在工作树）
  git rm --cached -q mine.txt
  if ! git diff --cached --name-status -- mine.txt | grep -q '^D'; then
    echo "selftest FAIL: 夹具没造出「暂存删除」形态"
    exit 1
  fi
  OUT2="$(NT_COMMIT_SAFE_ROOT="$TMP" bash "$REPO_ROOT/plugins/scripts/ops/nt_commit_safe.sh" \
    --declared "$TMP/decl.txt" --repair-index 2>&1)"
  RC2=$?
  if [ "$RC2" -ne 0 ]; then
    echo "selftest FAIL: --repair-index 返回 $RC2"
    printf '%s\n' "$OUT2" | tail -5
    exit 1
  fi
  if git diff --cached --name-status -- mine.txt | grep -q '^D'; then
    echo "selftest FAIL: --repair-index 没能把「暂存删除」复位回 HEAD"
    exit 1
  fi
  if ! git diff --cached --name-only | grep -q foreign.txt; then
    echo "selftest FAIL: --repair-index 动掉了别窗的暂存"
    exit 1
  fi
  echo "selftest ok: nt_commit_safe（提交只含声明文件 / 他窗暂存原样保留 / --repair-index 复位暂存删除）"
  exit 0
fi

if [ -z "$DECL" ]; then
  echo "用法：--declared <清单> --message <信息> [--dry-run] [--repair-index] [--selftest]" >&2
  exit 1
fi
if [ ! -f "$DECL" ]; then
  echo "错误：声明清单不存在：$DECL" >&2
  exit 1
fi

# 读声明清单（去空行与注释）
PATHS="$(grep -v '^[[:space:]]*$' "$DECL" | grep -v '^[[:space:]]*#' | tr '\n' ' ')"
if [ -z "$PATHS" ]; then
  echo "错误：声明清单为空：$DECL" >&2
  exit 1
fi

# ── 模式：只修复 index（收工自检用）────────────────────────────────────
# 治「别窗的 rm --cached / 目录级 git add 把**我的**文件在 index 里弄成删除或旧版」
# ⇒ 别窗一提交就会把我的成果从 HEAD 带走（实测：我的新 crate 被暂存成删除）。
if [ "$REPAIR" = "1" ]; then
  BEFORE="$(git -c core.quotepath=false diff --cached --name-status -- $PATHS 2>/dev/null | sort)"
  git restore --staged --source=HEAD -- $PATHS 2>/dev/null || true
  AFTER="$(git -c core.quotepath=false diff --cached --name-status -- $PATHS 2>/dev/null | sort)"
  if [ -n "$BEFORE" ]; then
    echo "index 里你的文件曾被改动为："
    printf '%s\n' "$BEFORE" | sed 's/^/  /'
    echo "已复位到 HEAD（别窗那一次提交就不会再把它们带走）。"
  else
    echo "index 里你的文件本来就是 HEAD 版本，无需修复。"
  fi
  if [ "$AFTER" != "$BEFORE" ]; then
    echo "剩余差异（若非空，说明还有别窗条目在同路径上）："
    printf '%s\n' "$AFTER" | sed 's/^/  /'
  fi
  exit 0
fi

IDX="$(mktemp "${TMPDIR:-/tmp}/nt_commit_safe_idx.XXXXXX")"
rm -f "$IDX"
MSGFILE="$(mktemp "${TMPDIR:-/tmp}/nt_commit_safe_msg.XXXXXX")"
printf '%s\n' "$MSG" >"$MSGFILE"

cleanup() { rm -f "$IDX" "$MSGFILE"; }
trap cleanup EXIT

# ── 第一步：临时索引里只放我声明的路径 ────────────────────────────────
GIT_INDEX_FILE="$IDX" git read-tree HEAD || exit 2
# shellcheck disable=SC2086
GIT_INDEX_FILE="$IDX" git add -- $PATHS || exit 2

# 2026-10-30 修：`core.quotepath` 默认 true ⇒ 非 ASCII 路径被输出成 `"…\347\232\204…"`
#   转义形态，与声明清单里的**原始 UTF-8** 路径对不上 ⇒ 本工具对含中文名的文件
#   恒报「暂存内容超出声明范围」并中止（实测：plugins/skills/design/previews/
#   preview-ui-v2.html的替身）。⇒ 取路径一律关掉 quotepath（原始字节口径）。
STAGED="$(GIT_INDEX_FILE="$IDX" git -c core.quotepath=false diff --cached --name-only | sort -u)"
DECLSORT="$(printf '%s\n' $PATHS | tr ' ' '\n' | sed '/^$/d' | sort -u)"

# 声明的若是目录，展开成文件后再比
EXTRA="$(comm -23 <(printf '%s\n' "$STAGED") <(printf '%s\n' "$DECLSORT"))"
if [ -n "$EXTRA" ]; then
  echo "错误：暂存内容超出声明范围（已中止，未提交）：" >&2
  printf '%s\n' "$EXTRA" | sed 's/^/  多出：/' >&2
  exit 1
fi
if [ -z "$STAGED" ]; then
  echo "错误：没有可提交的内容（声明的路径相对 HEAD 无改动）" >&2
  exit 1
fi

echo "待提交文件（$(printf '%s\n' "$STAGED" | wc -l | tr -d ' ') 个）："
printf '%s\n' "$STAGED" | sed 's/^/  /'

if [ "$DRY" = "1" ]; then
  echo "dry-run：未提交。"
  exit 0
fi

# ── 第二步：用临时索引提交 ────────────────────────────────────────────
GIT_INDEX_FILE="$IDX" git commit -q -F "$MSGFILE" || exit 2
COMMIT="$(git rev-parse --short HEAD)"

# ── 第三步：把我这几个文件在**共享 index** 里的条目复位到 HEAD ─────────
# （别人可能扫进了我的旧副本；只动我声明的文件）
# shellcheck disable=SC2086
git restore --staged --source=HEAD -- $PATHS 2>/dev/null || true

echo "已提交 ${COMMIT}（临时索引，共享 index 未被扰动）"
echo "已把声明文件在共享 index 里的条目复位到 HEAD（清掉别人扫进来的旧副本）"
exit 0
