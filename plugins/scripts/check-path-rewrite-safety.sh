#!/usr/bin/env bash
# check-path-rewrite-safety.sh — 「批量改路径」类操作的事后校验门
#
# ## 要防的具体事故（2026-10-15 本窗实测踩到两次）
#
# 为还死链债而批量替换路径时，**短名映射会二次命中已改写的长路径**：
#   映射里有 `skills/SKILL.md ⇒ plugins/skills/SKILL.md`
#   而文档里已存在 `.../external-absorption/SKILL.md`
#   ⇒ 二次替换产出 `plugins/plugins/skills/external-absorptionSKILL.md`
#      （多一个 `plugins/`、吞掉一个 `/`）
#
# 同一次操作里还犯过一次**越界**：为改外部仓文档清单而全库去 `docs/` 前缀，
# 把 **AGENTS.md 的本仓正典指针** `docs/architecture/README.md` 也改了
# （⇒ 指针守恒被破坏，下一窗照着找不到索引）。
#
# 两者都不会让任何现有门变红：死链数确实降了、其余门也 PASS。
# **报 PASS 比报东西更危险** —— 所以补这个**只做校验、不改文件**的门。
#
# ## 四条判据（任一命中 ⇒ 红）
#
#   ① 双前缀：`plugins/plugins/`、`docs/docs/` 等重复段
#   ② 吞斜杠：`dirscripts/`、`dirSKILL.md`、`dirreferences/` 这类
#      「目录名紧贴下一段」的畸形（正则：已知目录名后直接跟小写/大写字母）
#   ③ 本仓正典指针被改：`docs/architecture/README.md` 必须**带** `docs/` 前缀
#      在 6 份根文档里出现（AGENTS/README/DOCUMENTATION-MAP/CONTRIBUTING/
#      RUST-STANDARDS/TODO）—— 缺前缀即指针已断
#   ④ 新增路径不存在：本次改动新增的行里出现 `plugins/skills/...` 等
#      仓内路径 token，而该路径在盘上不存在（防二次替换的残留形态）
#
# ## 退出
#   0 = 四条判据全过；1 = 有命中（打印 file:line 供定位）
# 用法：bash plugins/scripts/check-path-rewrite-safety.sh [--staged]
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2

SCOPE="--unified=0"
[ "${1:-}" = "--staged" ] && SCOPE="--cached --unified=0"

ROOTDOCS="AGENTS.md README.md DOCUMENTATION-MAP.md CONTRIBUTING.md RUST-STANDARDS.md TODO.yml"
DIFFTMP=$(mktemp)
trap 'rm -f "$DIFFTMP"' EXIT

# 范围：默认只看工作树改动（与本窗操作方式一致）；--staged 看暂存区。
git diff $SCOPE -- '*.md' > "$DIFFTMP" 2>/dev/null || true
if [ ! -s "$DIFFTMP" ]; then
  echo "PASS: 无 .md 改动，跳过（path-rewrite-safety 只在改文档时有话说）"
  exit 0
fi

FAILS=0

# ── ① 双前缀 ──
d1=$(grep -E '^\+.*(plugins/plugins|docs/docs|crates/crates|scripts/scripts|skills/skills)/' "$DIFFTMP" 2>/dev/null | head -5)
if [ -n "$d1" ]; then
  echo "⛔ ① 双前缀（短名映射二次命中的典型症状）："
  printf '%s\n' "$d1"
  FAILS=$((FAILS+1))
fi

# ── ② 吞斜杠 ──
d2=$(grep -E '^\+.*\b(ui-direction|external-absorption|research-absorption)(scripts|references|SKILL|assets|tests)/' "$DIFFTMP" 2>/dev/null | head -5)
if [ -n "$d2" ]; then
  echo "⛔ ② 吞斜杠（目录名与下一段黏在一起）："
  printf '%s\n' "$d2"
  FAILS=$((FAILS+1))
fi

# ── ③ 本仓正典指针 ──
missing_ptr=0
for f in $ROOTDOCS; do
  [ -f "$f" ] || continue
  # 该文件若含 architecture/README 引用，必须带 docs/ 前缀
  # 判据不写反引号字面量：反引号在 bash 里是命令替换（R36 铁律，
  #    实测本门曾因 `'\`architecture/README'` 而报 `f?: unbound variable`）。
  #    改为「`architecture/README` 形态但**前面没有 docs/**」——
  #    用 grep -o 取引用，再用前一次匹配判断前缀是否存在。
  bad_ptr=$(grep -o '[A-Za-z0-9_./-]*architecture/README\.md' "$f" 2>/dev/null \
            | grep -v -e '^docs/architecture/README\.md$' | head -1)
  if [ -n "$bad_ptr" ]; then
    echo "⛔ ③ 正典指针被去前缀（${f}）：${bad_ptr} 不是本仓路径（应为 docs/architecture/README.md）"
    grep -n -e "$bad_ptr" "$f" | head -2
    missing_ptr=1
  fi
done
[ "$missing_ptr" -eq 1 ] && FAILS=$((FAILS+1))

# ── ④ 新增的仓内路径 token 必须真实存在 ──
# 只查本次新增行里以已知仓库根开头、且看起来是文件的 token。
#
# 2026-10-22 修 tokenization 缺陷（实测假红，非放宽判据）：
# 扩展名清单里 `ts` 排在 `tsx` 之前，且没有 `tsv` ⇒ 正则把
# `plugins/scripts/gate-registry.tsv` 截成 `plugins/scripts/gate-registry.ts`
# （尾部 `v` 不在匹配内）⇒ 真实存在的文件被判成「不存在」。
# 修法：补 `tsv`，并把同前缀的扩展名按长优先排序（`tsv|tsx|ts`）。
# 判据本身不变（仓内路径 token 仍须真实存在），覆盖面反而增了 `.tsv` 一类。
bad=""
while IFS= read -r line; do
  p=$(printf '%s' "$line" | grep -oE '\b(plugins|docs|neotrix-core|crates|scripts|skills)/[A-Za-z0-9_./-]+\.(md|rs|py|sh|json|toml|tsv|tsx|ts|html)' | head -1)
  [ -n "$p" ] || continue
  [ -e "$p" ] || bad="$bad
  $p"
done < <(grep -E '^\+' "$DIFFTMP" | grep -v -e '^+++')
if [ -n "$bad" ]; then
  echo "⛔ ④ 新增行里的仓内路径不存在："
  printf '%s\n' "$bad"
  FAILS=$((FAILS+1))
fi

if [ "$FAILS" -gt 0 ]; then
  echo ""
  echo "FAIL: $FAILS 条判据命中 ⇒ 本次路径改写有副作用，先修再提交。"
  echo "提示：这四类都不会让死链门/其他门变红（它们确实让死链降了）⇒ 必须靠本门拦。"
  exit 1
fi

echo "PASS: 四条判据全过（双前缀/吞斜杠/正典指针/新增路径存在性）"
echo "  扫描范围：工作树 .md 改动 $(grep -c -e '^+' "$DIFFTMP") 行新增"
exit 0