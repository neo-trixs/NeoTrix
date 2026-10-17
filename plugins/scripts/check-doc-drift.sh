#!/bin/bash
# Doc-drift check — R-P232（2026-09-29 改：常量 baseline → 账本棘轮）
#
# 校验每个 nt_*.rs 模块文件（排除 mod.rs / lib.rs / main.rs）在前 3 行内
# 带内层模块文档（//!）。
#
# ## 为什么从「常量 baseline」改成「账本棘轮」（2026-09-29）
#
# 旧实现把基线写死在**注释**里：
#
#     echo "Files missing //! module docs: $COUNT (baseline 111 on 2026-09-21)"
#     if [ "$STRICT" -eq 1 ] && [ "$COUNT" -gt 0 ]; then exit 1; fi
#
# 后果：`COUNT > 0` 恒真 ⇒ **`--strict` 从设计之日起就恒红**（实测 127）。
# 而它同时**已接进 pre-commit** ⇒ 每次提交都报红。
#
# 这是 `awesome-dsh-plugin/.github/workflows/pr-gate.yml` 记的那类病：
#   "A gate that dies before posting is indistinguishable from one that never
#    needed to run."
# **恒红的门比没有门更坏 —— 它训练人忽略红色。**
#
# ⇒ 改成与 `check-truth-surface.sh` / `check-layer-deps.sh` 一致的账本棘轮：
#   - 存量进 `scripts/doc-drift-baseline.txt`（**文件列表，不是数字**）
#   - `--strict` 只拦**新增**
#   - 修好一个就 `--update-baseline` 棘轮下降
#
# ⛔ **绝不要为了让门变绿而调大 baseline。** 那是把症状变成谎言。
#    参照 N-1（2026-09-29 拆掉的 5 个恒红幻影门）。
#
# 用法：
#   bash plugins/scripts/check-doc-drift.sh                  # advisory, exit 0, 打印计数
#   bash plugins/scripts/check-doc-drift.sh --strict         # 仅当有**新增**未文档化文件时 exit 1
#   bash plugins/scripts/check-doc-drift.sh --update-baseline# 把当前存量写入账本（棘轮）
#
# ## 第二类：根文档死链（2026-09-29 新增）
#
# 原实现只扫 `neotrix-core/src` 的 `nt_*.rs` 模块文档 ⇒ **根目录 13 个 .md/.toml
# 完全在门外**。而根文档互引极密（AGENTS.md 一个文件就是 94 处引用的中枢），
# 一份被删/被改名的文档会让下一个 agent 拿着死链去查。
#
# 扫法：抽根文档正文里的仓库内路径（`docs/…` `scripts/…` `.neotrix/…` 等），
# 逐个 `-e` 验证存在。⛔ 不扫 http(s) 链接（本门无网络）。
#
# ⚠️ **两种提及必须区分**（2026-09-29 实测踩到）：
#   · 「指示去读」—— 路径该存在，不存在 = 坏链 ⇒ 报。
#   · 「告知已删」—— 路径**故意**不存在。`TODO.yml` 的「已废止」清单、
#     `RUST-STANDANCES.md` 的「已完全删除」记录、`CONTRIBUTING.md` 对一条
#     失效命令的说明，都是这类。它们若被门判红，会逼人去删真实历史 ——
#     **恒红的门比没有门更坏**（它训练人忽略红色）。
# ⇒ 故跳过命中「已删/已废止/已归档/已失效/已消失/不要再」语境的行。
# 实测 17 条初始命中全部属此类，跳过后归 0。
#
# Note: bash-3.2-safe style (macOS system bash). `bash -n` before commit.

set -uo pipefail

SRC="neotrix-core/src"
BASELINE="plugins/scripts/doc-drift-baseline.txt"
# ⭐⭐⭐ **第二个账本**（2026-10-06 修门）：`BASELINE` 存的是**死链**条目
#   （形如 `|docs/xxx.md:12`），而上面的 `$CUR` 装的是**缺 module doc 的文件路径**
#   （形如 `neotrix-core/src/....rs`）。
#   两种格式塞进同一个文件 ⇒ `comm -23` **必然全部不匹配**
#   ⇒ 实测输出「resolved 129 + NEW 125」是**格式碰撞**，不是真漂移；
#   且 `--update-baseline`（下段 `cat "$BASELINE.tmp" "$CUR"`）
#   会把文件路径**混进**死链账本 ⇒ **污染源**。
# ⇒ 故拆成两个账本：死链仍用 `BASELINE`，module doc 用 `MODDOC_BASE`。
MODDOC_BASE="${MODDOC_BASE:-plugins/scripts/doc-drift-module-docs-baseline.txt}"
# ⚠️ 扫描面此前**只有 6 份根文档** ⇒ `docs/architecture/` 下 170+ 份架构文档的
#    死链**结构性不可见**（审计实测）。现默认纳入 `docs/architecture/**/*.md`。
#    仍可用 ROOTDOCS=... 覆盖。
ROOTDOCS="${ROOTDOCS:-AGENTS.md README.md DOCUMENTATION-MAP.md CONTRIBUTING.md RUST-STANDARDS.md TODO.yml $(find docs/architecture -name '*.md' -not -path '*/_superseded/*' 2>/dev/null | tr '\n' ' ')}"
# 2026-10-14 `_superseded/` 除外：已废止归档（见 DEPRECATED-DOC-INDEX）是冻结的
# 历史证据，不是"让下一个 agent 去读"的指示；其实测 40 条死链全是归档诚实
# 记录，修它们等于篡改考古。门只扫现行文档（G14：历史事实不动）。
STRICT=0
UPDATE=0
for arg in "$@"; do
  case "$arg" in
    --strict) STRICT=1 ;;
    --update-baseline) UPDATE=1 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

CUR=$(mktemp); NEW=$(mktemp); GONE=$(mktemp); BASE_C=$(mktemp)
trap 'rm -f "$CUR" "$NEW" "$GONE" "$BASE_C"' EXIT

# 收集缺 module doc 的文件（**排序**，保证同一状态同一列表）
rg --files -g 'nt_*.rs' -g '!mod.rs' -g '!lib.rs' -g '!main.rs' "$SRC" 2>/dev/null | sort > "$CUR.all"
: > "$CUR"
while IFS= read -r f; do
  [ -f "$f" ] || continue
  if ! head -n 3 "$f" | rg -q '^//!'; then
    echo "$f" >> "$CUR"
  fi
done < "$CUR.all"
rm -f "$CUR.all"
sort -u "$CUR" -o "$CUR"

TOTAL=$(grep -c . "$CUR" 2>/dev/null); TOTAL=${TOTAL:-0}

if [ "$UPDATE" -eq 1 ]; then
  {
    if [ -f "$MODDOC_BASE" ]; then
      grep '^#' "$MODDOC_BASE" || :
    fi
    cat "$CUR"
  } > "$MODDOC_BASE"
  echo "module-docs baseline updated: $MODDOC_BASE now has $(grep -vc '^#' "$MODDOC_BASE") entries"
  if [ -f "$BASELINE" ]; then
    grep '^#' "$BASELINE" > "$BASELINE.tmp" || : > "$BASELINE.tmp"
  else
    : > "$BASELINE.tmp"
  fi
  # ⛔⛔ **不再**把 `$CUR`（module-doc 文件路径）写进死链账本：
  #   实测这行会把 `doc-drift-baseline.txt` 的 129 条死链记录**整体覆盖**成
  #   module-doc 路径（我实测踩到：恢复前该文件已是 125 条且死链记录全失）。
  #   ⇒ 死链账本只能由它自己的类别更新（当前无 --update 路径，改动需人工核对）。
  rm -f "$BASELINE.tmp"
  echo "deadlink baseline left untouched: $(grep -vc '^#' "$BASELINE" 2>/dev/null || echo 0) entries"
  exit 0
fi

# 与账本求差
if [ -f "$MODDOC_BASE" ]; then
  grep -v '^#' "$MODDOC_BASE" 2>/dev/null | sort -u > "$BASE_C" || : > "$BASE_C"
fi
comm -23 "$CUR" "$BASE_C" > "$NEW"    # 在树里、不在账本 => 新增
comm -13 "$CUR" "$BASE_C" > "$GONE"   # 在账本、树里已修好 => 已解决

N_NEW=$(grep -c . "$NEW" 2>/dev/null); N_NEW=${N_NEW:-0}
N_GONE=$(grep -c . "$GONE" 2>/dev/null); N_GONE=${N_GONE:-0}
N_BASE=$(grep -vc '^#' "$MODDOC_BASE" 2>/dev/null); N_BASE=${N_BASE:-0}

echo "=== NeoTrix doc-drift check (R-P232) ==="
echo "missing //! module docs: $TOTAL   ledger: $N_BASE   resolved since ledger: $N_GONE"
echo "NEW (not in ledger): $N_NEW"

if [ "$N_GONE" -gt 0 ]; then
  echo "--- resolved (drop from ledger via --update-baseline) ---"
  head -n 10 "$GONE"
  [ "$N_GONE" -gt 10 ] && echo "  ... and $((N_GONE-10)) more"
fi

if [ "$N_NEW" -gt 0 ]; then
  echo "--- NEW offenders (regression, not in ledger) ---"
  cat "$NEW"
fi

if [ "$STRICT" -eq 1 ] && [ "$N_NEW" -gt 0 ]; then
  echo "FAIL(strict): $N_NEW new undocumented file(s). Ledger holds $N_BASE standing."
  echo "  Fix: add a //! module doc, or accept it into the ledger via --update-baseline"
  echo "  (only if the file is genuinely archival — a new file with no doc is a real gap)."
  exit 1
fi

echo "DONE(advisory)."

# ─────────────────────────────────────────────────────────────
# 第二类：根文档死链（2026-09-29 新增）
# ─────────────────────────────────────────────────────────────
LINKTMP=$(mktemp)
# ⛔ 后缀剔除用的两个临时文件必须进 trap，否则异常路径会留垃圾
# （LESSONS-2026-10-08 L11 同族：临时文件生命周期＝门生命周期）。
trap 'rm -f "$CUR" "$NEW" "$GONE" "$BASE_C" "$LINKTMP" "$LINKTMP.raw" "$LINKTMP.keep" "$LINKTMP.outside" "$LINKTMP.url"' EXIT

# 只取形如 `path/with.ext` 或 `dir/` 的反引号片段；排除 URL、绝对路径
for d in $ROOTDOCS; do
  [ -f "$d" ] || { echo "root-doc-missing: $d"; continue; }
  # 抽出以已知仓库前缀开头的路径 token
  # ⛔ 2026-10-14 修：`plugins/` 也须进前缀表，否则 `plugins/scripts/ops/X.md`
  #    （2026-10-13 迁移后的真路径）会被 `\b` 从 `/` 后重新起匹配、抽出
  #    `scripts/ops/X.md` 判死 —— **门报的死链是它自己截出来的子串**
  #    （实测 133 条 scripts/* 里绝大多数属此类，文件真存在）。
  #    判据：先取最长前缀（表序即优先级，`plugins` 在 `scripts` 之前），
  #    再从抽取结果里剔除所有「是某个已抽 token 的后缀」者。
  # ⛔ 2026-10-15 修：**仓外绝对路径**不是仓内死链。
  #    实测 `skills/des/ui/SKILL.md` 40 条里，成批来自
  #    `/Users/neo/.agents/skills/des/ui/SKILL.md:95-96` 这类**本机家目录**
  #    引用 —— `\b` 在 `.agents/` 之后重新起匹配，抽出仓内形态的
  #    `skills/des/ui/SKILL.md`，而它在仓库里当然不存在。
  #    判据：抽出前先丢弃**该行含仓外绝对路径前缀**的匹配
  #    （`/Users/` `/home/` `/root/` `/tmp/` `/opt/` `/var/`）。
  #    ⛔ 不用「路径存在就放过」——那会把真死链也放过（假绿）。
  rg -o '/(Users|home|root|tmp|opt|var)/[A-Za-z0-9_./-]+' "$d" 2>/dev/null \
    | sed 's/[.,;:)]*$//' | sort -u >> "$LINKTMP.outside" || true
  # ⛔ 2026-10-15 修（第六处）：**家目录形态** `~/.config/x` / `~/.neotrix/x`
  #    同样是仓外路径，但上一条只认**绝对**前缀（`/Users/…`）⇒ 漏掉 `~/`。
  #    实测 `~/.config/manicode/credentials.json`、`~/.config/neotrix/plugins/*.json`
  #    被剥成 `config/…` 后判成本仓死链（本仓根本没有 `config/` 目录）。
  #    判据：把 `~/` 展开成 `~/<后续段>` 收进 outside，后续剔除逻辑即可复用。
  #    ⚠️ 字符类**必须含 `.`**：`~/.config/x` 抽出的 token 是 `config/x`
  #    （`.` 不在 `[A-Za-z0-9_./-]` 之外的边界处被吃掉）⇒ outside 若只收
  #    `~/config/x` 就与 token 对不上，剔除失效（实测第一版没降数就是这个）。
  # 这里的 `~` 是故意写死的字面量：它是传给 rg 的**正则文本**
  # （匹配文档里的 `~/.config/x` 字样），不是 shell 路径，绝不能展开成 $HOME。
  # shellcheck disable=SC2088
  rg -o '~/[A-Za-z0-9_./-]+' "$d" 2>/dev/null \
    | sed 's/[.,;:)]*$//' | sort -u >> "$LINKTMP.outside" || true
  # ⛔ 2026-10-15 修（第三处门缺陷）：**URL 内部的路径不是仓内引用**。
  #    实测 `https://github.com/block/goose/blob/main/crates/goose-agent/src/machine.rs`
  #    被抽成 `crates/goose-agent/src/machine.rs` 判死；同理
  #    `https://docs.litellm.ai/docs/proxy/load_balancing`、
  #    `https://raw.githubusercontent.com/…/main/LICENSE`。
  #    这些是**外部仓库/站点**的路径，本仓当然没有 ⇒ 纯假象。
  #    判据：先把每个 URL（到空白/反引号为止）整段收进 `$LINKTMP.url`，
  #    再剔除「是某个 URL 内部片段」的 token。
  #    ⛔ 不用「域名不在本仓就跳过」——那是白名单，会随域名增减漂移；
  #       「是否 URL 内部」是**结构判据**，不依赖外部清单。
  rg -o 'https?://[A-Za-z0-9._~:/?#@!$&()*+,;=%-]+' "$d" 2>/dev/null \
    | sed 's/[.,;:)]*$//' | sort -u >> "$LINKTMP.url" || true
  # ⛔ 2026-10-15 修（第七处）：**裸域名 URL**（无 scheme）同样内部含路径。
  #    实测他窗 2026-10-15 新台账写 `` `code.claude.com/docs/en/hooks` ``
  #    —— 没有 `https://`，故上面那条收不到 ⇒ 抽出 `docs/en/hooks` 判死。
  #    判据（结构式，非域名白名单）：`<label>.<tld>/<至少一段路径>` 且
  #    首个 label 不是仓库根名（docs/crates/plugins/skills/…）。
  rg -o '\b[a-z0-9][a-z0-9-]*(\.[a-z0-9-]+)+/[A-Za-z0-9_./-]+' "$d" 2>/dev/null \
    | grep -v -E '^(docs|scripts|crates|skills|plugins|sessions|config|models|neotrix-core|src-tauri|\.neotrix|\.github|\.githooks)/' \
    | sort -u >> "$LINKTMP.url" || true
  rg -o '\b(plugins|docs|scripts|crates|skills|sessions|config|models|neotrix-core|src-tauri|\.neotrix|\.githooks|\.github)/[A-Za-z0-9_./-]+' "$d" 2>/dev/null \
    | sed 's/[.,;:)]*$//' | sort -u >> "$LINKTMP.raw" || true
done
# 剔除「长 token 的后缀」：`plugins/scripts/ops/PATCHING.md` 已抽出时，
# 丢掉同一次抽取产生的 `scripts/ops/PATCHING.md`（rg 对同一行会出两个匹配）。
sort -u "$LINKTMP.raw" > "$LINKTMP"
while IFS= read -r p; do
  [ -n "$p" ] || continue
  # 存在更长的、且以 `/` 相接的已抽 token ⇒ $p 是它的尾部截断，丢弃
  drop=0
  while IFS= read -r longer; do
    [ "$longer" = "$p" ] && continue
    case "$longer" in */"$p") drop=1; break ;; esac
  done < "$LINKTMP"
  # 存在仓外绝对路径（`/Users/.../skills/x.md`）以 `/` 相接 ⇒ $p 是它的尾部
  # ⛔ 两种相接形态都要判（实测 `~/.config/x` 抽出的 token 是 `config/x`，
  #    家目录形态尾部是 `.config/x` —— 中间那个 `.` 让 `*/config/x` **不匹配**）：
  #      `*/$p`      ⇒ `/Users/neo/.config/x` 对 `config/x`
  #      `*/.$p`     ⇒ `~/.config/x` 对 `config/x`  ✅ 家目录
  if [ "$drop" -eq 0 ] && [ -s "$LINKTMP.outside" ]; then
    while IFS= read -r outside; do
      case "$outside" in
        */"$p"|*/."$p") drop=1; break ;;
      esac
    done < "$LINKTMP.outside"
  fi
  # URL 内部片段：`https://…/crates/x/y.rs` 含 `crates/x/y.rs` ⇒ 丢
  if [ "$drop" -eq 0 ] && [ -s "$LINKTMP.url" ]; then
    while IFS= read -r url; do
      case "$url" in *"/$p") drop=1; break ;; esac
    done < "$LINKTMP.url"
  fi
  [ "$drop" -eq 0 ] && echo "$p" >> "$LINKTMP.keep"
done < "$LINKTMP"
mv "$LINKTMP.keep" "$LINKTMP"
# 去重并验证存在
[ -f "$LINKTMP" ] && sort -u "$LINKTMP" -o "$LINKTMP"

# ── 剔除三类**非路径** token（2026-09-29 实测踩到，见下）────────────────
#   ① glob 前缀：  docs/sessions/handoff-<窗口>.md  被截成 docs/sessions/handoff-
#   ② 行号引用：  core/skills/mod.rs:25 被截成 skills/mod.rs（子串）
#   ③ 通配文档：  `LESSONS-*.md` / `docs/2-PLANS/` 这类不是具体文件
#   ⛔ 不剔除的话门会恒红，而恒红的门比没有门更坏（它训练人忽略红色）。
CANDTMP=$(mktemp)
trap 'rm -f "$CUR" "$NEW" "$GONE" "$BASE_C" "$LINKTMP" "$CANDTMP"' EXIT
while IFS= read -r p; do
  [ -n "$p" ] || continue
  # ⓪ **省略号缩写**：`neotrix-core/.../evidence_ledger` /
  #    `docs/architecture/…` —— 文档里刻意省略中段路径的**简写引用**，
  #    不是可解析路径（实测该形态命中 20+ 条，且对应文件真在仓库里）。
  #    判据：token 内含 `...`（或全角 `…`）⇒ 不是具体路径，跳过。
  #    ⚠️ 不能改成"展开省略号去找"——那要求门猜作者省略了哪一段，
  #       猜错即产生**假绿**（门说存在、实际路径写错），比红更坏。
  case "$p" in
    *...*|*…*) continue ;;
  esac
  # ① glob 前缀：前缀后无扩展名、且以 - 结尾（docs/sessions/handoff-）
  case "$p" in *-) continue ;; esac
  # ② 纯 glob 片段（含 * 或 ?）
  case "$p" in *'*'*|*'?'*) continue ;; esac
  # ③ 同名多实例文件：仓库里有 N 份 `mod.rs`（crypto/ extractors/ visual/ …），
  #    文档里写 `core/skills/mod.rs:25` 这类**省略 crate 前缀的模块内相对引用**，
  #    抽出来是 `skills/mod.rs` —— 它不是仓库路径，任何前缀都不该被验存在。
  #    判据：basename 是 mod.rs / lib.rs / main.rs / mod_python.rs ⇒ 跳过。
  #    （这比「首段是不是目录」准：skills/ 确实是目录，但 skills/mod.rs 不是路径）
  case "${p##*/}" in
    mod.rs|lib.rs|main.rs|mod_python.rs) continue ;;
  esac
  # ④ 行号引用被截断：token 的 basename 出现在某根文档里、且**它前面还有
  #    另一段路径**（`core/skills/mod.rs:25` ⇒ 抽出 `skills/mod.rs`）。
  #    判据：从根文档反查是否有 `<某段>/<base>` 形式的更长路径命中真实文件。
  #    ⚠️ rg 默认带 `文件:行:` 前缀，必须 --no-filename 只取内容，否则会把
  #    `TODO.yml:ops/nt_ipc_keys.py` 当成路径而误判（实测踩过）。
  if [ ! -e "$p" ]; then
    base="${p##*/}"
    if [ -n "$base" ] && [ "$base" != "$p" ]; then
      longer=$(rg --no-filename -o '[A-Za-z0-9_.-]+/'"$base" $ROOTDOCS 2>/dev/null \
               | grep -v "^$p$" | head -1)
      # 拼回仓库根验证：命中且存在 ⇒ $p 是被截断的片段
      # 2026-10-14 收紧：必须以后缀相接才算截断（$longer 以 /$p 结尾）。
      # 反例：`crates/agent/Cargo.toml` 缺失，basename `Cargo.toml` 命中
      # `neotrix-core/Cargo.toml`（存在）→ 旧判据误跳过，真死链漏报。
      if [ -n "$longer" ] && [ -e "$longer" ]; then
        case "$longer" in
          */"$p") continue ;;
        esac
      fi
    fi
  fi
  echo "$p" >> "$CANDTMP"
done < "$LINKTMP"
mv "$CANDTMP" "$LINKTMP"
trap 'rm -f "$CUR" "$NEW" "$GONE" "$BASE_C" "$LINKTMP" "$CANDTMP"' EXIT

DEAD=0
SKIPPED=0
KNOWN=0
MENTIONS=0
if [ -s "$LINKTMP" ]; then
  # DEADTMP 记「该路径被当作**指示**提及」
  DEADTMP=$(mktemp)
  DEADTMP2=$(mktemp)   # 上下文判定时的哨兵（指示语境命中即置位）
  HITTMP=$(mktemp)     # 2026-10-14 双口径：rg 进文件再循环（管道 subshell 传不出计数）
  trap 'rm -f "$CUR" "$NEW" "$GONE" "$BASE_C" "$LINKTMP" "$CANDTMP" "$DEADTMP" "$DEADTMP2" "$HITTMP"' EXIT
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    [ -e "$p" ] && continue
    # 逐个根文档找它；只要有一处是指示语境就算死链，全是「已删」语境则跳过
    # 2026-10-14 批量化：旧实现每候选 × 每文档各 spaw 一次 rg（约 8 万次调用，
    # 实测 192s）。现每候选只 spaw 一次（全文档一次 rg，内部扇出），
    # 再逐 hit 取上下文。语义等价：判定是"任一指示提及即死链"的 OR，
    # 与遍历顺序无关；SKIPPED/DEAD 计数口径不变。
    # 正确判据：**全部**提及位置都是历史告知语境才算跳过（截断曾致漂移，见下）。
    #
    # 上下文窗口 ln-3..ln+3（段落跨行：标记常在相邻行，单行/后2行都会漏判）。
    is_dead=0
    : > "$DEADTMP2"
    rg -n -F "$p" $ROOTDOCS 2>/dev/null > "$HITTMP" || true
    MENTIONS=$((MENTIONS + $(grep -c . "$HITTMP" 2>/dev/null || true)))
    while IFS= read -r hit; do
      d=${hit%%:*}; rest=${hit#*:}; ln=${rest%%:*}
      [ -n "$d" ] && [ -f "$d" ] || continue
      [ -n "$ln" ] || continue
      lo=$((ln-3)); [ "$lo" -lt 1 ] && lo=1
      ctx=$(sed -n "${lo},$((ln+3))p" "$d" 2>/dev/null)
      # ⑤ 探针注入点（2026-10-06）：本门判据是「文档让下一个 agent 去读一个
      #    真实存在的路径」。但**探针注入文件按设计只在探针运行期间存在**
      #    （TODO.yml 记载的 check-silent-failure / check-unwrap 落点即如此），
      #    文档记下那个路径是在描述**注入契约**，不是在下指示。
      #    ⛔ 判据必须窄，双条件缺一不可：
      #       (a) 上下文提到探针/probe；(b) 路径本身形如 nt_probe_*.rs。
      #       绝不能泛化成「文件名含 probe 就跳过」—— 那会让真死链溜过去。
      #    （写成 case 的额外分支会与外层 case 的 ;; 冲突 ⇒ 提前 continue）
      if printf '%s' "$ctx" | grep -qE '探针|probe|PROBE' \
         && printf '%s' "$p" | grep -qE '(^|/)nt_probe_[a-z0-9_]*\.rs$'; then
        continue
      fi
      # ⑥ 无效串声明（2026-10-16）：分诊表里明确标为"无效串/非实体/无项目实体"
      #    的 token（如 `docs/x.com/drive/google-doc/`）——文档已声明它不是路径，
      #    与已删家族同类（声明式免责）。⛔ 判据必须窄：仅当上下文含这些字面声明
      #    才跳过；裸提及仍判死（防"写个无效串就direction洗白真死链"）。
      #    实证：MEGA-DELTA 分诊表53行（自声明非实体）被误判，ROOTDOCS 合成夹具
      #    （goodmark＋无效串→跳过／badmark裸提及→死链）双断言通过。
      case "$ctx" in
        *已删*|*已废止*|*已归档*|*已失效*|*已消失*|*不要再*|*已完全*|*归档*|*不要删*|*已移除*|*全无消费者*|*仅自身测试*|*无生产*|*从未入库*|*从未存在*|*不存在*|*已作废*|*已裁决*|*永久丢失*|*正典*|*未关闭*|*未落地*|*不是实测*|*仍然敞开*|*无效串*|*非实体*|*无项目实体*)
            : ;;   # 历史告知 / 订正语境 → 不计
          *) echo DEADLINE >> "$DEADTMP2"; break ;;
      esac
    done < "$HITTMP"
    if [ -s "$DEADTMP2" ]; then is_dead=1; fi
    if [ "$is_dead" -eq 1 ]; then
      echo "$p" >> "$DEADTMP"
    else
      SKIPPED=$((SKIPPED+1))
    fi
  done < "$LINKTMP"
  BASEFILE="${BASEFILE:-plugins/scripts/doc-drift-baseline.txt}"
  if [ -s "$DEADTMP" ]; then
    while IFS= read -r p; do
      # 棘轮：已在基线里的死链只报告（KNOWN），不计入阻断；基线外的新增才拦。
      # 与 orphan-dir / dead-flag 门同一套棘轮纪律。
      if [ -f "$BASEFILE" ] && grep -Fqx "$p" "$BASEFILE" 2>/dev/null; then
        echo "root-doc-deadlink(known): $p"; KNOWN=$((KNOWN+1))
      else
        echo "root-doc-deadlink: $p"; DEAD=$((DEAD+1))
      fi
    done < "$DEADTMP"
  fi
  rm -f "$DEADTMP" "$DEADTMP2"
fi
echo "root-doc deadlinks: $DEAD paths / $MENTIONS mentions  (skipped $SKIPPED intentional '已删' mentions; scanned $(grep -c . "$LINKTMP" 2>/dev/null || true) path refs across: $ROOTDOCS)"
# ⛔ 2026-10-15 补口径说明：上面那行报的是 **DEAD（棘轮账本口径，不含 known）**，
#    但本门**实际输出** `known + DEAD` 条死链行。实测两者不等（142 行 vs 90）
#    ⇒ 人看输出行数会以为比账本多 52 条，从而误判"我又欠了 52"。
#    两个数都是对的，只是口径不同：known = 已在 doc-drift-baseline.txt 里
#    **裁决过**的历史债（只报告不阻断），DEAD = 账本外的新增（会被 --strict 拦）。
#    `check-drift-count.sh` 读的正是 DEAD 那一列。
echo "  └─ 口径：上面 paths=$DEAD 是**账本外新增**（drift-count 读它）；本门共输出 $((DEAD + KNOWN)) 条（另有 $KNOWN 条在 doc-drift-baseline.txt 里已裁决，只报告不阻断）"

if [ "$STRICT" -eq 1 ] && [ "$DEAD" -gt 0 ]; then
  echo "FAIL(strict): $DEAD dead path reference(s) in root docs."
  echo "  These are real paths the docs tell the next agent to read."
  echo "  Either restore the file, or fix the reference."
  exit 1
fi
