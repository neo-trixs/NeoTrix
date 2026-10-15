#!/bin/bash
# ADR-RUST-PYTHON-SEAM §3 接缝门：新/改动的 `nt_*.py` 是否满足能力脚本契约。
# 只判给定文件（参数或 --changed），历史 54 个无自测脚本不在 scope 内（不追溯），
# 故不需要基线棘轮——scope 本身就是棘轮：老文件不动永远不红，新文件必须全绿。
#
# 用法（项目根）：
#   bash plugins/scripts/check-capability-scripts.sh plugins/scripts/ops/nt_foo.py [...]  # 判指定文件
#   bash plugins/scripts/check-capability-scripts.sh --changed   # 判相对 HEAD 新增/改动的 nt_*.py
#   bash plugins/scripts/check-capability-scripts.sh --selftest  # 死/活夹具自证（新门必须先证明自己会失败）
# 退出码：0 全过 / 1 有违规 / 2 用法错。
#
# 检查项（ADR §3 转写，每项都是 grep/py_compile 可判定）：
#   C1 文件名 `nt_*.py` 且位于 plugins/scripts/ops/（错即红）
#   C2 含 `--selftest`（错即红）
#   C3 退出码 0/1/2 惯例：含 `return 1` 且（`return 2` 或 `print_usage`）（错即红）
#   C4 下载类（命中 urlopen/requests/urlretrieve）必须同时有 dry-run + `.done` + sha256 字样（错即红）
#   C5 stdlib-only：顶层 import 根须在 `sys.stdlib_module_names` 内；
#      带 PEP 723 标记（`# /// script`）降为注记（uv 例外通道，ADR §2）
#   C6 `python3 -m py_compile` 通过（错即红）
set -u

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT" || exit 2

fail=0
checked=0

# C5 用：本机 python3 的标准库名单（版本相关，运行时取，不硬编码）。
STDLIB_LIST="$(python3 -c 'import sys; print("\n".join(sorted(sys.stdlib_module_names)))' 2>/dev/null)"
if [ -z "$STDLIB_LIST" ]; then
  echo "[cap-gate] BLOCKED: 取不到 sys.stdlib_module_names（python3 异常），无法判 C5" >&2
  exit 2
fi

is_stdlib() {
  # $1 = import 根名；返回 0 表标准库内
  printf '%s\n' "$STDLIB_LIST" | grep -qx "$1"
}

check_file() {
  # $1 = 相对项目根的路径
  f="$1"
  checked=$((checked + 1))
  base="$(basename "$f")"
  case "$base" in
    nt_*.py) ;;
    *) echo "[cap-gate] FAIL $f C1: 文件名须 nt_*.py"; fail=1; return;;
  esac
  case "$f" in
    plugins/scripts/ops/*) ;;
    *) echo "[cap-gate] FAIL $f C1: 须位于 plugins/scripts/ops/"; fail=1; return;;
  esac
  [ -f "$f" ] || { echo "[cap-gate] FAIL $f C1: 文件不存在"; fail=1; return; }
  grep -q 'selftest' "$f" || { echo "[cap-gate] FAIL $f C2: 缺 --selftest"; fail=1; }
  # C3 勘误（2026-10-15 全量 107 跑出的误报校准）：
  # Python 结构自带 0（正常返回）/1（未捕获异常）；argparse 结构自带 2（用法错）。
  # 故 C3 的真缺陷类 = “既无显式失败出口、又无 argparse”的脚本（大概率恒 exit 0）。
  # 有 argparse 的不再强求字面 `return 1`（82 个 C3 里绝大多数属此类误报）。
  # C3 勘误2（2026-10-15）：`sys.exit(main(...))` 且 main 内含 return 0/1/2
  # （如 nt_absorb_denylist）= 完整惯例，grep 字面 `return 1` 会漏判。
  # 故失败出口满足任一：字面 return 1 / sys.exit(1) / sys.exit(main(…
  # C3 勘误3（2026-10-15）：全文件零 ExceptHandler ⇒ 错误只能以 traceback
  # 形式传播 ⇒ exit 1 结构成立（如 nt_ok_audit/nt_topology：main 直落 return 0，
  # 但无任何捕获，任何异常即 exit 1）。有捕获无显式失败出口的才判红。
  # C3 勘误3（2026-10-15）：捕获只数 main() 内（失败语义只与主流程有关；
  # helper 内部的 try/except 不影响主流程传播）。main 内零捕获 ⇒ 错误只能
  # traceback ⇒ exit 1 结构成立。有 main 内捕获却无显式失败出口的才判红。
  # 无 main 的裸脚本按全文件计（顶层即主流程）。
  # C3 勘误3（2026-10-15）：捕获只数主流程。单 main 计 main 内；无 main 的裸脚本
  # 只数顶层流程（嵌套 def/class 回调内的 except 不算——如抓包回调的吞错不影响
  # 主流程传播）。零捕获 ⇒ 错误只能 traceback ⇒ exit 1 结构成立。
  has_fail=0; has_usage=0
  grep -qE 'return 1|sys\.exit\(1\)|sys\.exit\(main' "$f" && has_fail=1
  grep -qE 'add_argument|return 2|sys\.exit\(2\)|print_usage' "$f" && has_usage=1
  if [ "$has_fail" = "0" ] && [ "$has_usage" = "0" ]; then
    handlers="$(python3 - "$f" <<'PYEOF' 2>/dev/null || echo "?mixed?"
import ast, sys
try:
    t = ast.parse(open(sys.argv[1], encoding="utf-8").read())
except (SyntaxError, UnicodeDecodeError):
    print("?");
    raise SystemExit
mains = [n for n in t.body if isinstance(n, ast.FunctionDef) and n.name == "main"]
if len(mains) == 1:
    scope = [mains[0]]
else:
    scope = list(t.body)


def _count(node, nested):
    c = 0
    for ch in ast.iter_child_nodes(node):
        child_nested = nested or isinstance(
            ch, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Lambda))
        if isinstance(ch, ast.ExceptHandler) and not nested:
            c += 1
        c += _count(ch, child_nested)
    return c


print(sum(_count(s, isinstance(s, (ast.FunctionDef, ast.AsyncFunctionDef,
      ast.ClassDef, ast.Lambda))) for s in scope))
PYEOF
)"
    if [ "$handlers" != "0" ]; then
      echo "[cap-gate] FAIL $f C3: 主流程捕获($handlers 处)却无显式失败出口且无 argparse（恒 exit 0 嫌疑）"; fail=1
    fi
  fi
  # C4 校准（2026-10-15 九文件逐读现场，三档）：
  #   S 严格（权重二进制 gguf/safetensors/pt/onnx）：dry-run + .done + sha256 全要
  #     —— 2026-10-15 截断教训的原案，单读短读不报错 + 体积大，缺一不可。
  #   M 中档（urlopen + 写盘，JSON/API 小载荷）：要 dry-run 或 skip/exist 任一幂等信号
  #     —— 单次读 + json.loads 即完整性校验，tmp 原子写已够，不强求 sha。
  #   P 探针（urlopen 但无写盘，如 localhost 健康检查）：只 NOTE，不判。
  if grep -qE 'urlopen|urlretrieve|requests\.get|wget\.download' "$f"; then
    if grep -qE 'gguf|safetensors|\.pt|\.onnx|Q4_K_M|mmproj|weight' "$f"; then
      miss=""
      grep -qE 'dry-run|dry_run' "$f" || miss="$miss dry-run"
      grep -q '\.done' "$f" || miss="$miss .done"
      grep -qi 'sha256' "$f" || miss="$miss sha256"
      if [ -n "$miss" ]; then
        echo "[cap-gate] FAIL $f C4-S: 权重下载缺:${miss}（尺寸门+SHA 门+.done）"; fail=1
      fi
    elif grep -qE '(^|[^a-zA-Z0-9_])open\([^)]*[wa]' "$f"; then
      if ! grep -qE 'dry-run|dry_run|skip|exist' "$f"; then
        echo "[cap-gate] FAIL $f C4-M: API 获取写盘但无幂等信号（dry-run 或 skip/exist 任一）"; fail=1
      fi
    else
      echo "[cap-gate] NOTE $f C4-P: 只读探针（无写盘），免判"
    fi
  fi
  # C5 勘误（2026-10-15）：`nt_*` 根是仓内能力树自引用（同目录兄弟模块），
  # 不是第三方依赖，一律豁免；剩下才判 stdlib（playwright 等走 PEP 723 例外通道）。
  if grep -q '# /// script' "$f"; then
    echo "[cap-gate] NOTE $f C5: PEP 723 标记，走 uv 例外通道，第三方 import 免判"
  else
    # 顶层 import 根用 AST 取（2026-10-15 校准：grep 会吃到 docstring 里的 TS 示例
    # `import Channel from invoke`；AST 只见真代码。注释/文档天然免疫）。
    # `nt_*` 兄弟模块豁免；能解析到仓内同名 .py 的记 NOTE 不判红。
    bad=""; noted=""
    roots="$(python3 - "$f" <<'PYEOF' 2>/dev/null || true
import ast, sys
try:
    t = ast.parse(open(sys.argv[1], encoding="utf-8").read())
except (SyntaxError, UnicodeDecodeError):
    raise SystemExit
r = set()
for n in ast.walk(t):
    if isinstance(n, ast.Import):
        r.update(a.name.split(".")[0] for a in n.names)
    elif isinstance(n, ast.ImportFrom) and n.module and not n.level:
        r.add(n.module.split(".")[0])
print("\n".join(sorted(x for x in r if not x.startswith("nt_"))))
PYEOF
)"
    for r in $roots; do
      if is_stdlib "$r"; then
        continue
      fi
      found=0
      for cand in "plugins/scripts/ops/$r.py" "models/training/$r.py"; do
        if [ -f "$cand" ]; then found=1; break; fi
      done
      if [ "$found" = "1" ]; then
        noted="$noted $r"
      else
        bad="$bad $r"
      fi
    done
    if [ -n "$noted" ]; then
      echo "[cap-gate] NOTE $f C5: 仓内自有模块:${noted}（同仓 .py，免判）"
    fi
    if [ -n "$bad" ]; then
      echo "[cap-gate] FAIL $f C5: 非标准库 import:${bad}（要么去掉，要么加 PEP 723 走 uv 通道）"; fail=1
    fi
  fi
  if ! python3 -m py_compile "$f" 2>/dev/null; then
    echo "[cap-gate] FAIL $f C6: py_compile 不通过"; fail=1
  fi
}

selftest() {
  # 死/活夹具：坏的必须红，好的必须绿（R-GRAN-3：新门先证伪）。
  # 夹具直接落真目录（门判路径要求 plugins/scripts/ops/nt_*.py），跑完即删，
  # 删后验零残留（变异探针不得在工作树停留）。
  # 活夹具：最小合规脚本（三出口齐全的真·最小工具）。
  cat > "plugins/scripts/ops/nt_capgate_good.py" <<'EOF'
#!/usr/bin/env python3
"""nt_capgate_good — 活夹具（自测后删除）。"""
import argparse
import sys


def selftest():
    assert True
    print("selftest ok")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="nt_capgate_good")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--echo", default="")
    ap.add_argument("--fail", action="store_true")
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0
    if args.fail:
        print("fail 出口演示", file=sys.stderr)
        return 1
    if args.echo:
        print(args.echo)
        return 0
    ap.print_usage(sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
EOF
  # 死夹具 1：无 selftest（C2 必红；return 1 + print_usage 保留，隔离变量）。
  sed 's/selftest/nosuchthing/g' "plugins/scripts/ops/nt_capgate_good.py" > "plugins/scripts/ops/nt_capgate_noself.py"
  # 死夹具 2：权重下载无 dry-run/.done/sha（C4-S 必红）。
  cat > "plugins/scripts/ops/nt_capgate_rawdl.py" <<'EOF'
#!/usr/bin/env python3
"""nt_capgate_rawdl — 死夹具（自测后删除）。"""
import argparse
import sys
import urllib.request


def selftest():
    assert True


def main(argv=None):
    ap = argparse.ArgumentParser(prog="nt_capgate_rawdl")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0
    body = urllib.request.urlopen("https://example.com/x.gguf").read()
    with open("x.gguf", "wb") as fh:
        fh.write(body)
    return 1


if __name__ == "__main__":
    sys.exit(main())
EOF
  # 死夹具 3：第三方 import 且无 PEP 723（C5 必红）。
  sed 's/^import sys$/import sys, requests/' "plugins/scripts/ops/nt_capgate_good.py" > "plugins/scripts/ops/nt_capgate_third.py"
  cleanup() { rm -f plugins/scripts/ops/nt_capgate_*.py; }
  if ! bash "$0" plugins/scripts/ops/nt_capgate_good.py >/dev/null 2>&1; then
    echo "[cap-gate] SELFTEST FAIL: 活夹具未通过"; cleanup; return 1
  fi
  for b in noself rawdl third; do
    if bash "$0" "plugins/scripts/ops/nt_capgate_$b.py" >/dev/null 2>&1; then
      echo "[cap-gate] SELFTEST FAIL: 死夹具 $b 未判红（门结构上不能失败）"
      cleanup
      return 1
    fi
  done
  cleanup
  if ls plugins/scripts/ops/nt_capgate_*.py >/dev/null 2>&1; then
    echo "[cap-gate] SELFTEST FAIL: 夹具残留工作树"
    cleanup
    return 1
  fi
  echo "[cap-gate] selftest ok: 1 活过 + 3 死红 + 零残留"
  return 0
}

FILES=""
MODE="files"
for a in "$@"; do
  case "$a" in
    --selftest) selftest; exit $?;;
    --changed) MODE="changed";;
    -h|--help)
      sed -n '2,14p' "$0"; exit 0;;
    -*) echo "[cap-gate] 未知参数 $a" >&2; exit 2;;
    *) FILES="$FILES $a";;
  esac
done

if [ "$MODE" = "changed" ]; then
  # 相对 HEAD 新增/改动（含未暂存，共享工作树下他窗 WIP 同样被判——门判文件不判人）。
  FILES="$(git diff --name-only HEAD -- 'plugins/scripts/ops/nt_*.py' 2>/dev/null)"
  # 未被 git 跟踪的新文件另补（git diff 看不见 untracked）。
  FILES="$FILES $(git status --porcelain -- 'plugins/scripts/ops/nt_*.py' 2>/dev/null | awk '$1=="??" {print $2}')"
fi

if [ -z "$FILES" ]; then
  echo "[cap-gate] 无待判文件（传文件参数或 --changed）" >&2
  exit 2
fi

for f in $FILES; do
  check_file "$f"
done

if [ "$fail" = "0" ]; then
  echo "[cap-gate] PASS: $checked 个文件全过（PASS = 本批合规，不代表历史 54 个已补）"
  exit 0
else
  echo "[cap-gate] FAIL: 见上（历史文件不在 scope，不追溯）" >&2
  exit 1
fi
