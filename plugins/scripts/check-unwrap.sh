#!/bin/bash
# Production unwrap/expect/panic ratchet.
#
# WHY THIS GATE EXISTS (2026-09-29)
#   `AGENTS.md` and `RUST-STANDARDS.md` both state: "生产代码禁
#   unwrap()/expect()/panic!()，错误用 ? 传播". Measured 2026-09-29:
#   **4,110 production `.unwrap()`** existed and **no gate or baseline in
#   the entire repo measured it**. The rule was written but never enforced,
#   so the stock is unguarded: new violations would land with no alarm.
#
#   This differs in kind from `check-layer-deps`'s 8 known violations: those
#   are recorded in `layer-deps-baseline.txt` and protected. These 4,110 were
#   naked.
#
# SCOPE — ratchet, NOT a purge.
#   This gate does NOT demand the stock go to zero. It records the current
#   state as a baseline list and fails only on **new** violations. Deleting
#   4,110 call sites is a separate, far larger project; pretending otherwise
#   would make this gate either useless (always red) or dishonest (ignore).
#
# R-SCAN-1 — this repo writes its own banned words as DATA.
#   Raw `grep '\.unwrap()'` returns 5,121; **230 of those are inside string
#   literals** (test fixtures like `let x = val.unwrap();` embedded in
#   `r#"..."#` for the shield/laws scanners). The same trap applies to
#   `unsafe` (see `nt_topology.py::_strip_noncode`). So counting is done in
#   Python with comments and literals stripped, never by grep.
#
# READ-ONLY by construction (R-EXIST-2): reads files, writes only the
# baseline when --update-baseline is passed explicitly. No cargo, no git
# mutation, no network.
#
# Usage:
#   bash scripts/check-unwrap.sh                    # advisory: report, never fail
#   bash scripts/check-unwrap.sh --strict          # exit 1 on new violations
#   bash scripts/check-unwrap.sh --update-baseline # rewrite the baseline
#   bash scripts/check-unwrap.sh --selftest        # synthetic repo: prod hit + cfg/literal exclusions + clean tree
# Exit: 0 pass / 1 new violations (--strict) / 2 bad usage.

set -uo pipefail
cd "$(git rev-parse --show-toplevel 2>/dev/null)" || {
  echo "FAIL: not inside a git work tree" >&2; exit 2; }

STRICT=0
UPDATE=0
SELFTEST=0
case "${1:-}" in
  "") ;;
  --strict)          STRICT=1 ;;
  --update-baseline) UPDATE=1 ;;
  --selftest)        SELFTEST=1 ;;
  *) echo "unknown arg: $1 (use --strict | --update-baseline | --selftest)" >&2; exit 2 ;;
esac

if [ "$SELFTEST" = "1" ]; then
  # 新门自证（T3MP3ST every-script 纪律）：隔离仓库（/tmp＋trap）＋真 stripper。
  # 活：生产 unwrap 必 NEW（advisory 列名／strict 红）；死：cfg 块＋字符串
  # 字面量＋干净树必不 NEW。CI×5 调用的门无自证即裸奔。
  # stripper 必须从真仓拷（degraded 版不剥字符串，lit 夹具必假红）。
  # 2026-10-18 扩四形态夹具（对应 test_ranges 两处假阳修复，见其 docstring）：
  #   误缩进闭合 / 顶格 `#[test]` / 属性栈 / 多行签名；其中两个夹具各含一个必须
  #   判「生产」的**对照函数**（prod_after / not_test_after）——钉住「不许一律吞」，
  #   即对照若被吞掉，计数 ≠ 3，selftest 必红。
  #   实证：同样七夹具喂旧判据 = 7 条（4 假阳 + 3 真阳），新判据 = 3 条（0 假阳）。
  T=$(mktemp -d /tmp/nt-unwrap-selftest-XXXXXX) || { echo "SELFTEST FAIL: mktemp" >&2; exit 1; }
  trap 'rm -rf "$T"' EXIT
  SELF_ABS="$(pwd)/plugins/scripts/check-unwrap.sh"
  mkdir -p "$T/src" "$T/plugins/scripts/ops"
  cp "plugins/scripts/ops/nt_topology.py" "$T/plugins/scripts/ops/" || { echo "SELFTEST FAIL: 拷 stripper" >&2; exit 1; }
  printf 'fn f(o: Option<i32>) -> i32 {\n    o.unwrap()\n}\n' > "$T/src/prod.rs"
  printf '#[cfg(test)]\nmod t {\n    fn g(o: Option<i32>) -> i32 {\n        o.unwrap()\n    }\n}\n' > "$T/src/mod_in_test.rs"
  printf 'const S: &str = r#"let x = v.unwrap();"#;\nfn h() -> &str {\n    S\n}\n' > "$T/src/lit.rs"
  printf '#[cfg(test)]\nmod t {\n    fn g(o: Option<i32>) -> i32 {\n        o.unwrap()\n}\n    fn g2(o: Option<i32>) -> i32 {\n        o.unwrap()\n    }\n}\nfn prod_after(o: Option<i32>) -> i32 {\n    o.unwrap()\n}\n' > "$T/src/misindent.rs"
  printf '#[test]\nfn t_top(o: Option<i32>) -> i32 {\n    o.unwrap()\n}\nfn not_test_after(o: Option<i32>) -> i32 {\n    o.unwrap()\n}\n' > "$T/src/toplevel.rs"
  printf '#[cfg(test)]\n#[allow(dead_code)]\nfn attr_stack(o: Option<i32>) -> i32 {\n    o.unwrap()\n}\n' > "$T/src/attr_stack.rs"
  printf '#[test]\nfn multi_sig(\n    o: Option<i32>,\n) -> i32 {\n    o.unwrap()\n}\n' > "$T/src/multi_sig.rs"
  cd "$T" || exit 1
  git init -q . 2>/dev/null || { echo "SELFTEST FAIL: git init" >&2; exit 1; }
  P=0; F=0
  out=$(bash "$SELF_ABS" 2>&1); rc=$?
  if [ "$rc" = "0" ] && printf '%s' "$out" | grep -q "NEW violations: 3" \
     && printf '%s' "$out" | grep -q "prod.rs" \
     && printf '%s' "$out" | grep -q "misindent.rs" \
     && printf '%s' "$out" | grep -q "toplevel.rs"; then P=$((P + 1)); echo "  ✅ 生产恰报3条（1 纯生产 + 2 对照），测试侧零漏判"; else F=$((F + 1)); echo "  ❌ 生产恰报3条(rc=$rc)"; fi
  bash "$SELF_ABS" --strict >/dev/null 2>&1; rc=$?
  if [ "$rc" = "1" ]; then P=$((P + 1)); echo "  ✅ strict必红"; else F=$((F + 1)); echo "  ❌ strict必红(rc=$rc)"; fi
  rm "$T/src/prod.rs" "$T/src/misindent.rs" "$T/src/toplevel.rs"
  out2=$(bash "$SELF_ABS" --strict 2>&1); rc=$?
  if [ "$rc" = "0" ] && printf '%s' "$out2" | grep -q "0 new"; then P=$((P + 1)); echo "  ✅ 干净树strict绿"; else F=$((F + 1)); echo "  ❌ 干净树strict绿(rc=$rc)"; fi
  # ⭐ 2026-10-20 假 Windows 分隔符回归：run-77 Windows check 实测 648 条假 NEW
  #   （基线键是 '/'，Windows 的 os.walk/relpath 给 '\'）。在同一隔离仓重建
  #   基线后再强制 Windows 形态：归一化在 ⇒ 0 new；缺归一化 ⇒ 1 new ⇒ 本用例红。
  printf 'fn w(o: Option<i32>) -> i32 {\n    o.unwrap()\n}\n' > "$T/src/win.rs"
  bash "$SELF_ABS" --update-baseline >/dev/null 2>&1
  out3=$(NT_UNWRAP_FAKE_WIN=1 bash "$SELF_ABS" --strict 2>&1); rc=$?
  if [ "$rc" = "0" ] && printf '%s' "$out3" | grep -q "0 new"; then P=$((P + 1)); echo "  ✅ 反斜杠路径匹配 '/' 基线（Windows 形态）"; else F=$((F + 1)); echo "  ❌ 反斜杠路径匹配 '/' 基线(rc=$rc)"; fi
  echo "[unwrap] selftest: $P 通过 / $F 失败"
  trap - EXIT; rm -rf "$T"
  [ "$F" = "0" ] && exit 0 || exit 1
fi

BASELINE="plugins/scripts/unwrap-baseline.txt"

# Emit "<path>:<line>\t<token>" for every production unwrap/expect/panic.
# Shares the literal/comment stripper with nt_topology so both tools agree.
python3 - "$BASELINE" "$UPDATE" "$STRICT" <<'PY'
import os, re, sys

baseline_path, update = sys.argv[1], sys.argv[2] == "1"
# ⚠️ STRICT must be passed in, not read from the shell: the logic below runs
# inside the heredoc (Python scope). Reading a bare `STRICT` here raised
# NameError and crashed exactly when a violation existed — i.e. the gate
# failed open on the one input it exists to catch. Caught by feeding it a
# synthetic violation instead of reasoning about it (R-SCAN-2).
strict = sys.argv[3] == "1"
sys.path.insert(0, "plugins/scripts/ops")
try:
    from nt_topology import _strip_noncode
except Exception:
    def _strip_noncode(t):          # degraded but still read-only
        return "\n".join("" if l.strip().startswith("//") else l
                         for l in t.splitlines())

SKIP = ("target", ".git", "models", "node_modules", ".worktrees")
TOKENS = [("unwrap", re.compile(r"\.unwrap\(\)")),
          ("expect", re.compile(r"\.expect\(")),
          ("panic",  re.compile(r"\bpanic!\("))]

def test_ranges(code):
    """生产代码行号集合（0基），排除所有 `#[cfg(test)]` mod 块。

    ⭐⭐ 2026-10-07 替换「只置位不复位」的朴素 `in_test_block`。
    病根：原实现一旦见到 `#[cfg(test)]`，就把**该文件此后全部行**当测试代码跳过
    ⇒ 测试块**之后**的生产代码对门完全不可见。
    实测受害：`nt_memory/coverage_ledger.rs`（cfg(test) 在 477 行 / 共 566 行）。

    ⛔ 括号计数曾是判定禁区：「剥离注释后的源码里括号不可靠、三版计数互相矛盾」
    —— 那是**接入 `_strip_noncode` 全剥（字符串/注释一并抹除）之前**的结论。
    2026-10-18 重估：剥离后净深度（`{` +1 / `}` −1 累计）可精确定位块尾，
    宏体括号成对、字面量已抹除 ⇒ 不再依赖排版（缩进）配对。

    ⇒ 判定规则（按净深度闭合条目真实块尾；属性栈、多行签名均跨过）：
      A. `#[cfg(test)] mod t {`（**同行**）⇒ 延伸到 EOF（全仓实测 0 例，保留原语义）
      B. 属性**独占行** ⇒ 下一非空行是 `mod ... {`
      C. 属性**独占行** + 下一非空行是 **`fn ... {`**
         （2026-10-09 补：只认 `mod` 会把 `#[cfg(test)] pub(crate) fn` 的 expect
          误报成生产违规，而它在生产构建里根本不编译）
      D. **裸 `#[test]`**（2026-10-18 补，与 cfg(test) 同权）—— dev-dep 探针实证：
         `#[test]` 条目**仅测试期编译**（`#[test] fn t() { devdep::hi(); }` 正常
         `cargo build` 通过；若参与编译必报 unresolved crate）。实测受害：
         `nt_neocode.rs` mod tests 真闭合(3040) 后一批**顶格** `#[test]` 函数
         被旧判据全算生产（20 条假 NEW）。
      2026-10-18 同时修「误缩进提前闭合」：`nt_routine.rs` 测试区内 519 行有一个
      **col-0** 的 `}`（函数收尾顶格）⇒ 旧缩进配对认为 mod tests(366) 到 519
      即闭合，其后 `#[test]` 全算生产（3 条假 NEW）。selftest 已加四形态夹具钉住。
    """
    D = []
    _d = 0
    for l in code:
        _d += l.count("{") - l.count("}")
        D.append(_d)

    prod = set()
    i, n = 0, len(code)

    def _block_end(j):
        """从声明行 j（0 基）用**剥离后净深度**找块尾；返回块结束后下一行。

        ⭐ 2026-10-18：替换原「同缩进裸 `}`」配对 —— 该配对在**误缩进文件**上
        提前闭合：`nt_routine.rs` 测试区内 519 行的 `}` 被排到 col 0（col-0 收尾）
        ⇒ 门认为 `mod tests`(366) 到 519 就结束，其后全部 `#[test]` 函数被算生产
        （3 条假 NEW）；`nt_neocode.rs` 同款（3040/20 条）。净深度不受排版影响。
        （旧注释「括号计数不可靠」= 接 `_strip_noncode` **之前**的结论：字符串/注释
          已由剥器抹除、宏体括号成对 ⇒ 净深度可靠。selftest 夹具已回归钉住。）
        """
        d_pre = D[j - 1] if j > 0 else 0
        o = None
        for k in range(j, min(n, j + 60)):
            s = code[k].strip()
            if k > j and (s.endswith(";") or re.match(
                r"(?:pub\s+)?(?:fn|mod|impl|trait|struct|enum)\b", s
            )):
                break          # 已到下一个条目 ⇒ 本条目无实体块（trait 声明形态）
            if "{" in code[k]:
                o = k
                break
        if o is None:
            return j + 1
        if D[o] <= d_pre:      # 单行体：开括号即闭合
            return o + 1
        for k in range(o + 1, n):
            if D[k] <= d_pre:
                return k + 1
        return n

    def _decl_after_attrs(j0):
        """跳过空白/注释/**后续属性行**，返回条目声明行索引；越界返回 None。"""
        j = j0 + 1
        while j < n:
            t = code[j].strip()
            if not t or t.startswith("//") or t.startswith("#["):
                j += 1
                continue
            return j
        return None

    FN_DECL = re.compile(
        r"(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+\w+"
    )
    MOD_DECL = re.compile(r"(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+.*\{\s*$")

    while i < n:
        line = code[i]
        t = line.strip()
        is_cfg_test = bool(re.match(r"#\[cfg\(", t) and re.search(r"\btest\b", t))
        is_bare_test = bool(re.match(r"#\[test\]\s*$", t))
        if is_cfg_test:
            if re.match(r"#\[cfg\([^)]*\)\s*mod\s+\w+", t):
                i = n
                continue
            j = _decl_after_attrs(i)
            t2 = code[j].strip() if j is not None else ""
            if j is not None and MOD_DECL.match(t2):
                i = _block_end(j)
                continue
            # ⭐ 2026-10-09：补 `#[cfg(test)]` 标在**裸 `fn`** 上的形态。
            # 病根：本函数此前只认 `#[cfg(test)] mod`，
            #   而 `#[cfg(test)] pub(crate) fn helper()` 是完全合法的 Rust，
            #   且**生产构建根本不编它** ⇒ 门把它的 expect 报成「生产违规」。
            #   实测受害（本轮自己的代码）：`nt_channel_wecom/wecom_crypto.rs`
            #   的 `encrypt_for_test` 3 处被报 NEW。
            if j is not None and FN_DECL.match(t2):
                i = _block_end(j)
                continue
        elif is_bare_test:
            # ⭐ 2026-10-18：**裸 `#[test]` 与 `#[cfg(test)]` 同权**。
            # dev-dependency 探针实证：`#[test] fn t() { devdep::hi(); }` 所在 crate
            # 正常 `cargo build` **通过**（dev-dep 在非 test 构建不可见；若函数体参与
            # 编译必报 unresolved crate）⇒ `#[test]` 条目**仅测试期编译**。
            # 实测受害：`nt_neocode.rs` mod tests 真闭合(3040)之后的一批**顶格**
            # `#[test]` 函数被旧判据全算生产（20 条假 NEW）。
            j = _decl_after_attrs(i)
            t2 = code[j].strip() if j is not None else ""
            if j is not None and FN_DECL.match(t2):
                i = _block_end(j)
                continue
        prod.add(i)
        i += 1
    return prod


def is_production(path):
    """Production = not a test file, not a test module, not a test-only crate.

    `tests/`, `benches/`, `examples/` and `#[cfg(test)]` blocks are where
    unwrap is idiomatic and `RUST-STANDARDS` does not forbid it.

    ⚠️ The basename test matters as much as the directory one. Measured
    2026-09-29: `neotrix-core/src/bin/experience/tests.rs` is a test file
    that lives in `src/bin/`, NOT under a `tests/` directory. Matching only
    on directories counted it as production, so the first run reported 1,397
    where an independent recount said 1,398. The file is named `tests.rs`
    and holds 1 `unwrap`; it is excluded now.
    """
    base = os.path.basename(path)
    if any(s in path for s in ("/tests/", "/benches/", "/examples/")):
        return False
    stem = base[:-3] if base.endswith(".rs") else base
    if stem in ("test", "tests", "mod_tests") or stem.endswith(("_test", "_tests")):
        return False
    if stem.startswith("test_"):
        return False
    return True

hits = []
for dirpath, dirnames, filenames in os.walk("."):
    dirnames[:] = [d for d in dirnames
                   if d not in SKIP and not (d.startswith(".") and d != ".github")]
    for fn in sorted(filenames):
        if not fn.endswith(".rs"):
            continue
        full = os.path.join(dirpath, fn)
        rel = os.path.relpath(full, ".")
        # ⭐ 2026-10-20：比较/取键之前先归一到 '/'。Windows 下 os.path.relpath
        #   产出 '\'，而基线键一律是 '/' ⇒ run-77 实测 648 条**假 NEW**。
        #   NT_UNWRAP_FAKE_WIN=1 是 --selftest 的形态钩子（见下），
        #   缺下一行归一化时该用例必红 —— 本机 macOS 无法自然触发。
        if os.environ.get("NT_UNWRAP_FAKE_WIN") == "1":
            rel = rel.replace("/", "\\")
        rel = rel.replace("\\", "/")
        if rel.startswith("..") or not is_production(rel):
            continue
        try:
            text = open(full, encoding="utf-8", errors="ignore").read()
        except OSError:
            continue
        code = _strip_noncode(text).splitlines()
        # ⭐ 生产行判定改用 test_ranges（见其 docstring）
        prod_lines = test_ranges(code)
        for i, line in enumerate(code, 1):
            if (i - 1) not in prod_lines:
                continue
            # ⭐⭐ 2026-10-02 修的**假阳性**：原先只认**字面** `#[cfg(test)]`，
            #    而 `#[cfg(all(test, feature = "…"))]` / `#[cfg(any(test, …))]`
            #    同样是「仅测试期编译」，却不被识别 ⇒ 该模块里的 unwrap 被算成**生产代码**。
            #    实测受害者：`nt_shield_sandbox/mod.rs:782` 的
            #    `#[cfg(all(test, feature = "sandbox"))] mod sandbox_vault_tests`
            #    ⇒ 850 那条测试里的 `expect("tempdir")` 被误报为生产违规。
            # ⭐ 判据口径：`#[cfg(…)]` 里**出现** `test` 这个 ident 即算测试边界。
            # ⓰ 注意：`_strip_noncode` 会**抹掉字符串字面量内容**，故门看到的
            #   `#[cfg(all(test, feature = "sandbox"))]` 实际是 `feature = ""`。
            #   本判据不依赖字面量内容 ⇒ 不受影响。
            #   ⛔ 刻意不改成「任何 cfg 都算」——那会把 feature 门（`#[cfg(feature=…)]`）
            #   的生产分支也吞掉，等于放过整片生产代码。
            #   ⛔ 曾试过 `re.match(r"#\[cfg\(([^)]*)\)\]")` 取 cfg 体 ——
            #     **失配**：`all(test, …)` 的 cfg 体里**自带括号**，`[^)]*` 匹配不到
            #     闭合的 `)]` ⇒ 整个正则不命中（实测：修完仍 26，850 仍在名单）。
            #   ⇒ 改为「是 cfg 属性」+「该行含 `test` ident」两条独立判据。
            for name, rx in TOKENS:
                if rx.search(line):
                    # ⭐ **内容锚点**（2026-10-07）：`路径:行号` 会因**行号漂移**失配
                    #   ⇒ 上游任何编辑都可能让「同一位点」看起来是「新增」（假警报），
                    #   或让既有的一条看起来「已修」（棘轮失真）。
                    #   实测旧键已陈旧 **132** 条。
                    # ⇒ 键改为 `路径 \x1f 所属函数名 \x1f 归一化代码行`。
                    #   · 所属函数：向上找最近的 `fn ` 定义行（找不到用 `<toplevel>`）
                    #   · 归一化：去掉所有空白 ⇒ 纯格式调整不触发新增
                    fn_name = "<toplevel>"
                    for k2 in range(i - 1, max(-1, i - 400), -1):
                        cand = code[k2]
                        m2 = re.search(r"\bfn\s+([A-Za-z_]\w*)", cand)
                        if m2:
                            fn_name = m2.group(1)
                            break
                    norm = re.sub(r"\s+", "", line)
                    hits.append((rel, i, name, fn_name, norm))

# Baseline is a LIST, never a count: a count would let "delete one, add one"
# hide forever. Same rationale as layer-deps-baseline.txt.
SEP = "\x1f"


def anchor(path, fn_name, norm):
    """内容锚点键：**行号漂移免疫**。"""
    return "%s%s%s%s%s" % (path, SEP, fn_name, SEP, norm)


# `cur` 用内容锚点作键；同时保留 `路径:行号` 索引，供 v1 旧账本过渡期折算
cur = {}
line_of = {}
path_of = {}
fn_of = {}
norm_of = {}
cur_by_line = {}
for _p, _l, _n, _fn, _norm in hits:
    _a = anchor(_p, _fn, _norm)
    cur[_a] = _n
    cur_by_line["%s:%d" % (_p, _l)] = (_a, _n)
    line_of[_a] = _l
    path_of[_a] = _p
    fn_of[_a] = _fn
    norm_of[_a] = _norm
have = {}
# ⭐ 2026-10-07：**记录被丢弃的基线条目**。
#
# ⛔ **原实现的盲区**（实测证据）：v1 条目仅当「此刻该行号仍被检出」才折算，
#    否则**静默丢弃** —— 既不计入 `have`，也不报「失效」。
#    ⇒ 实测：把一条**已失效**的 v1 条目改指向任意文件，
#       门仍输出 `baseline entries: 514` + `PASS: 0 new` ⇒ **完全无感**。
#    ⇒ 后果：基线可无限膨胀（实测文件 705 条 vs 门认 514 ⇒ **191 条隐形**），
#       而「基线已瘦身」这件事**在门输出里看不出来**。
#    ⇒ 这正是 R-SCAN-3「门记录声称已做而实现从未入库」的同类：
#       门看起来绿，实际有 27% 的死条目。
stale_baseline = []          # 折算失败的 v1 条目（原样保留行号，便于人工核对）
if os.path.exists(baseline_path):
    for line in open(baseline_path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line and not line.startswith("#"):
            key = line.split("\t")[0]
            tok = line.split("\t")[-1]
            if SEP in key:
                # v2 内容锚点键 ⇒ 直接采用
                have[key] = tok
            elif key in cur_by_line:
                # v1 `路径:行号` ⇒ **仅当该位点此刻仍被检出**时才折算成锚点。
                # ⛔ 绝不无条件折算：旧账本那 132 条「已不存在」的条目若被折算，
                #    会凭空造出 never-seen 的锚点 ⇒ **等于洗白**。
                have[cur_by_line[key][0]] = tok
            else:
                # ⭐ 2026-10-07 新增：v1 条目此刻**无对应检出** ⇒ 记为失效，
                #    ⛔ 仍然不折算（保持原「不洗白」语义），但**必须被看见**。
                stale_baseline.append(line)

if update:
    with open(baseline_path, "w", encoding="utf-8") as fh:
        fh.write("# Production unwrap/expect/panic baseline — generated 2026-09-29.\n")
        fh.write("# Ratchet: only NEW sites fail. Format = <path>:<line>\t<token>\n")
        fh.write("# Regenerate: bash scripts/check-unwrap.sh --update-baseline\n")
        fh.write("# A count would let 'delete one, add one' hide; this is a list.\n")
        for k in sorted(cur, key=lambda k: (cur[k], k)):
            fh.write("%s\t%s\n" % (k, cur[k]))
    print("[unwrap] baseline written: %d sites -> %s" % (len(cur), baseline_path))
    sys.exit(0)

new = sorted(set(cur) - set(have))
fixed = sorted(set(have) - set(cur))
by_tok = {}
for k in new:
    by_tok.setdefault(cur[k], []).append(k)

print("  production unwrap/expect/panic sites: %d" % len(cur))
print("  baseline entries:                   %d" % len(have))
# ⭐ 2026-10-07：显式报告**基线文件里已失效的条目**。
#   ⛔ 此前它们被静默丢弃 ⇒ 门输出与基线文件**行数不符也无人察觉**
#      （实测：文件 705 条 / 门认 514 ⇒ 191 条隐形，占 27%）。
if stale_baseline:
    _n = len(stale_baseline)
    print("  \u26d4 %d baseline entr(ies) matched NO current site — STALE:" % _n)
    print("     (baseline file has %d, gate honoured %d)"
          % (_n + len(have) + len(fixed), len(have)))
    print("     These are v1 `path:line` rows whose line no longer holds a")
    print("     violation (code moved, or it was already fixed). They are")
    print("     NOT counted as honoured, and NOT counted as NEW \u2014 i.e. invisible.")
    print("     Fix: `bash scripts/check-unwrap.sh --update-baseline`")
    print("     (safe: it re-derives from live sites, so stale rows just vanish.)")
    for _l in stale_baseline[:5]:
        print("       - %s" % _l)
    if _n > 5:
        print("       ... and %d more" % (_n - 5))
if fixed:
    print("  ⛔ %d baseline site(s) no longer exist — baseline is stale:" % len(fixed))
    print("     (good news: someone fixed them. Re-run --update-baseline to shrink.)")
    for k in fixed[:5]:
        print("       - %s" % k)
if new:
    print("  NEW violations: %d" % len(new))
    for t in sorted(by_tok):
        print("    %s: %d" % (t, len(by_tok[t])))
        # ⚠️⛔ 原为 `by_tok[t][:8]`：**每种 token 只打印前 8 条**。
        #   ⇒ 门探针 `check-unwrap` 断言「输出里指名注入文件」，
        #     而注入文件常排在后面 ⇒ **NEW 一旦超过 8，探针必假失败**。
        #   实测：NEW 16 时靠分组侥幸通过；NEW 升到 28 时注入项被挤出窗口 ⇒ 探针变红。
        # ⇒ 结论：**这个探针从未真正证明过本门**（它只在小规模下成立）。
        # ⇒ 现在打印全部（行数可控，且「边界可见」优先于「输出短」）。
        for k in by_tok[t]:
            # ⚠️ 锚点含 `\x1f`（不可见）⇒ **必须还原**成可读/可 grep 形式，
            #   否则「按 path:line 查」这一最常见动作会失效（我第一版漏了，输出不可读）。
            _ln = line_of.get(k, "?")
            print("      + %s:%s  [%s]  %s" % (path_of.get(k, "?"), _ln, fn_of.get(k, "?"), norm_of.get(k, "")))

if not new:
    print("PASS: 0 new violation(s); %d known/recorded." % len(have))
    if have:
        print("      The standing debt is real and unresolved — see TODO.md.")
        print("      This gate protects against regression; it does NOT certify")
        print("      the codebase is panic-free. Clearing the stock is a")
        print("      separate project.")
    sys.exit(0)

if strict:
    print("FAIL: %d new violation(s). Fix them, or add to the baseline only if" % len(new))
    print("      each one is deliberate AND commented with a // SAFETY-style")
    print("      rationale. Do not baseline a sweep: that erases the signal.")
    sys.exit(1)
sys.exit(0)
PY
