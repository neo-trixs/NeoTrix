#!/usr/bin/env python3
"""nt_exit_code_gate —— 「门/脚本的退出码必须透传」检查。

立门由来（2026-10-22）
--------------------
本仓反复记录的一条元教训是「报 PASS 却结构上不可能失败」：
门在 stdout 里打印了 FAIL，但**进程退出码仍是 0** ⇒ 接到 CI 里那一步永远是绿的。

本窗亲手踩到的实例：`plugins/scripts/ops/nt_topology.py` 的入口曾写成

    if __name__ == "__main__":
        main()

而 `main()` 的语义是 `return 0` / `return 1` ⇒ 指针自检明明打印 FAIL，
进程退出码仍是 0 ⇒ 接到 CI 里会永远绿。已修为 `raise SystemExit(main())`。
（那个文件已修好，本门只读参考，不改它。）

同类形状在仓内普遍存在：凡是「入口函数有 int 返回语义」而「入口块把返回值丢掉」
的脚本，都是一颗定时炸弹 —— 谁把它接进 CI，谁就得到一个永远绿的门。

判据（只报能确定的，拿不准的进 advisory）
--------------------------------------
用 `ast` 做静态判断（不用正则：正则分不清 `main()` 与 `mian()`，也读不懂作用域）。

1. 找到**入口块**：
   - `if __name__ == "__main__":` 的函数体（主判据）；
   - 模块顶层语句（次判据：没有守卫时的入口）。
2. 找入口块里的**裸调用**（调用结果被丢弃或被赋值后从未用于退出）：
   - `main()` 作为语句值 ⇒ 丢弃；
   - `rc = main()` 后 `rc` 从未进入任何退出调用 ⇒ 丢弃；
   - `print(main())` ⇒ 值被非退出调用消费 ⇒ 丢弃。
3. 判定该调用目标函数**有没有非零返回语义**：
   - 函数体里有 `return <非零 int 常量>`（含 `True`、`-1`、`0 if x else 1` 这类
     「可能是非零」的常量表达式）⇒ 有；
   - 函数体里有 `sys.exit` / `os._exit` / `raise SystemExit` ⇒ 退出码由函数内部决定，
     外层丢不丢都无所谓 ⇒ 不算缺口。
4. 有**非零**返回语义、且入口块**没有把返回值透传给进程** ⇒ 判红（rc=1）。

   为什么只认「非零」：丢弃 `return 0` 不改变退出码（本来就是 0）⇒ 当前无害；
   丢弃非零返回码才是**掩盖失败**。把两者混为一谈会把无害的写法也判红 ⇒ CI 常红。

透传形态（都算合规）：
    raise SystemExit(main())
    sys.exit(main())
    os._exit(main())
    sys.exit(main() or 0)
    rc = main(); sys.exit(rc)

退出码
------
    0  通过（无缺口）
    1  有缺口（至少一处非零返回码被丢弃）
    2  环境不可用（扫描根不存在 / 一个 .py 都没扫到 / 全仓解析失败）

边界（诚实声明）
----------------
- 只覆盖 **Python 入口块**。shell 脚本的 `exit` 语义、`.mjs`/`.rs` 的入口语义不在射程内。
- 只覆盖「**有非零返回语义却被丢弃**」这一种形状。「入口函数根本没有返回值 ⇒ 退出码恒 0」
  是另一种形状（需要「恒 0 出口」判据），本门**不**据此判红。
  「入口函数只返回 0 ⇒ 丢弃它当前无害，但日后新增非零返回就会静默失效」这一形状
  进 advisory（不判红）。
- 只看**静态**结构：`try/except` 包裹、`sys.exit` 被局部变量遮蔽、
  `os._exit` 藏在 `getattr` 里等动态形态，看不出来。
- 入口函数里同时存在内部退出调用与**非零**返回时，哪条路径生效**拿不准** ⇒ 进 advisory，不判红。
- 「入口调用」的认定是**启发式**的：调用目标名像 `main`/`run`/`cli`/`entry`（含下划线变体），
  或它是入口块的最后一条语句。既不象入口、又不是最后一条的辅助函数调用**不看**
  （宁可漏报也不误报 —— 误报会让 CI 常红，比漏报更糟）。
- 调用目标不在本文件里（从别处 import 来的）⇒ 拿不准它的返回语义 ⇒ 进 advisory，不判红。

用法
----
    python3 plugins/scripts/ops/nt_exit_code_gate.py                       # 扫全仓
    python3 plugins/scripts/ops/nt_exit_code_gate.py --root plugins/scripts # 只扫某目录
    python3 plugins/scripts/ops/nt_exit_code_gate.py --path plugins/scripts/ops/nt_topology.py
    python3 plugins/scripts/ops/nt_exit_code_gate.py --verbose              # 连合规项一起打
    python3 plugins/scripts/ops/nt_exit_code_gate.py --json                 # 机器可读
    python3 plugins/scripts/ops/nt_exit_code_gate.py --selftest            # 自证（死/活两态）
"""

import argparse
import ast
import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))

# 扫描时跳过的目录名（构建产物、依赖、虚拟环境、git 元数据、本地备份）
SKIP_DIRS = {
    ".git", ".hg", ".svn", "target", "node_modules", "__pycache__",
    ".venv", "venv", ".mypy_cache", ".pytest_cache", ".ruff_cache",
    ".worktrees", "dist", "build", ".tox", ".eggs", "site-packages",
    ".next", ".nuxt", ".cache", ".gradle", ".idea", ".vscode", ".backup",
}

# 单文件大小上限：超过就不解析（避免把生成物/巨型数据文件拖进内存）
MAX_FILE_BYTES = 2 * 1024 * 1024

# 入口函数名的识别：main / run / cli / entry 及其下划线变体
# （含前后下划线，如 _main、main_cli、run_gate）。
# 判据是「像入口」**或**「是入口块的最后一条语句」——后者兜住自定义命名的入口。
ENTRY_NAME_RE = re.compile(r"^_?(?:main|run|cli|entry)(?:_|$)")

# 结论类别
VERDICT_RED = "red"          # 判红：int 返回语义被丢弃
VERDICT_ADVISORY = "advisory"  # 拿不准：只报告，不判红
VERDICT_GREEN = "green"      # 合规


# ────────────────────────────── AST 基础工具 ──────────────────────────────

def _walk_scope(stmts):
    """遍历语句列表，**不下钻**嵌套的函数/类/lambda 定义。

    不下钻是必须的：嵌套函数里的 `return` 属于内层函数，不属于被检查的入口函数。
    """
    stack = list(stmts)
    while stack:
        node = stack.pop()
        yield node
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef,
                             ast.ClassDef, ast.Lambda)):
            continue
        stack.extend(ast.iter_child_nodes(node))


def _is_exit_call(node):
    """判断一个 Call 节点是不是「把退出码交给进程」的调用。

    覆盖：SystemExit(...) / sys.exit(...) / os.exit(...) / os._exit(...)
    """
    if not isinstance(node, ast.Call):
        return False
    func = node.func
    if isinstance(func, ast.Name) and func.id == "SystemExit":
        return True
    if isinstance(func, ast.Attribute) and func.attr in ("exit", "_exit"):
        base = func.value
        if isinstance(base, ast.Name):
            if base.id == "sys" and func.attr == "exit":
                return True
            if base.id == "os" and func.attr in ("exit", "_exit"):
                return True
    return False


def _is_main_guard(test):
    """判断 `if` 的测试式是不是 `__name__ == "__main__"`（含反向写法与 in 写法）。"""
    if not isinstance(test, ast.Compare):
        return False
    has_name = False
    has_main = False
    for part in [test.left] + list(test.comparators):
        if isinstance(part, ast.Name) and part.id == "__name__":
            has_name = True
        elif isinstance(part, ast.Constant) and part.value == "__main__":
            has_main = True
    return has_name and has_main


def _int_const_expr(node):
    """判断表达式是不是**可判定的 int 常量表达式**。

    返回 (是否可判定, 文本描述, 整数值)：
      - 可判定的形态：1 / 0 / True / False / -1 / +2 / (0 if cond else 1)
      - 整数值：常量形态给实际值；条件表达式给 None（值取决于条件 ⇒ 可能是非零）
      - 不可判定的形态（返回 False）：rc / len(x) / compute() / None ...
    """
    if isinstance(node, ast.Constant):
        val = node.value
        if isinstance(val, bool):
            return True, repr(val), int(val)
        if isinstance(val, int):
            return True, repr(val), val
        return False, type(val).__name__, None
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.USub, ast.UAdd)):
        inner = _int_const_expr(node.operand)
        if inner[0]:
            sign = -1 if isinstance(node.op, ast.USub) else 1
            return True, "%s%s" % ("-" if sign < 0 else "+", inner[1]), sign * inner[2]
        return False, inner[1], None
    if isinstance(node, ast.IfExp):
        body = _int_const_expr(node.body)
        orelse = _int_const_expr(node.orelse)
        if body[0] and orelse[0]:
            return True, "%s if cond else %s" % (body[1], orelse[1]), None
        return False, "条件表达式", None
    return False, type(node).__name__, None


def _collect_functions(tree):
    """收集文件内定义的函数：名字 -> FunctionDef（同名取最外层那个）。"""
    funcs = {}
    for node in ast.walk(tree):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            funcs.setdefault(node.name, node)
    return funcs


def _analyze_function(fn):
    """分析入口函数的返回语义与内部退出调用。

    返回 dict:
        returns_int   [(行号, 文本, 值)]  int 常量返回。值取 None 表示
                      「取决于条件」（如 `0 if flag else 1`）⇒ 可能是非零。
        returns_other [(行号, 文本)]      其它返回（拿不准是不是退出码）
        exit_lines    [行号]              函数内部的退出调用
    """
    returns_int = []
    returns_other = []
    exit_lines = []
    for node in _walk_scope(fn.body):
        if isinstance(node, ast.Return):
            if node.value is None:
                continue
            ok, desc, value = _int_const_expr(node.value)
            if ok:
                returns_int.append((node.lineno, "return %s" % desc, value))
            else:
                returns_other.append((node.lineno, "return %s" % desc))
        if _is_exit_call(node):
            exit_lines.append(node.lineno)
    return {
        "returns_int": returns_int,
        "returns_other": returns_other,
        "exit_lines": exit_lines,
    }


def _parents_map(stmts):
    """建立 语句子树 -> 父节点 的映射。"""
    parents = {}
    for stmt in stmts:
        for node in ast.walk(stmt):
            for child in ast.iter_child_nodes(node):
                parents[child] = node
    return parents


def _contains_node(node, target):
    """node 的子树里是否包含 target（按对象身份比对）。"""
    for sub in ast.walk(node):
        if sub is target:
            return True
    return False


def _resolve_consumer(call, parents):
    """判断调用的返回值被谁消费了。

    返回 (类别, 附带信息)：
        "discarded"  值被丢弃（语句值 / 传给非退出调用）⇒ 退出码丢失
        "captured"   值被赋值给变量 ⇒ 还要看该变量有没有进入退出调用
        "propagated" 值直接进入退出调用 ⇒ 合规
        "skip"       值的用法与退出码无关（条件判断、下标、推导式…）⇒ 不看
    """
    node = call
    while True:
        parent = parents.get(node)
        if parent is None:
            return ("skip", "无父节点")
        # 透明包装：值的去向由外层决定
        if isinstance(parent, (ast.BoolOp, ast.IfExp, ast.Starred, ast.NamedExpr)):
            node = parent
            continue
        if isinstance(parent, ast.Expr):
            return ("discarded", None)
        if isinstance(parent, ast.Call):
            if _is_exit_call(parent):
                return ("propagated", parent)
            return ("discarded", parent)
        if isinstance(parent, (ast.Assign, ast.AnnAssign)):
            return ("captured", parent)
        return ("skip", type(parent).__name__)


def _captured_map(stmts):
    """收集「变量 <- 调用」的绑定：变量名 -> 调用节点。

    多目标赋值（`a = b = main()`）要把每个目标都绑上，
    否则 `sys.exit(a)` 这条透传路径会被漏看 ⇒ 误判红。
    """
    bound = {}
    for node in _walk_scope(stmts):
        if isinstance(node, ast.Assign):
            if isinstance(node.value, ast.Call):
                for target in node.targets:
                    if isinstance(target, ast.Name):
                        bound[target.id] = node.value
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            if node.value is not None and isinstance(node.value, ast.Call):
                bound[node.target.id] = node.value
    return bound


def _exit_sites(stmts):
    """收集块内的「退出码出口」调用节点。"""
    sites = []
    for node in _walk_scope(stmts):
        if _is_exit_call(node):
            sites.append(node)
    return sites


def _propagated_by(exit_sites, call, bound):
    """退出码是否通过某个出口交给了进程（直接传参，或经变量中转）。"""
    for site in exit_sites:
        for arg in site.args:
            if _contains_node(arg, call):
                return site
            if isinstance(arg, ast.Name):
                target = bound.get(arg.id)
                if target is not None and target is call:
                    return site
    return None


# ────────────────────────────── 扫描与判定 ──────────────────────────────

def _verdict_for(analysis, propagated):
    """给出单个裸调用的判定。

    关键区分：**丢弃 `return 0` 无害**（退出码本来就是 0），
    **丢弃非零返回码才掩盖失败**。所以判红要求「非零返回码被丢弃」。
    """
    returns_int = analysis["returns_int"]
    returns_other = analysis["returns_other"]
    exit_lines = analysis["exit_lines"]

    # 非零（含「值取决于条件」⇒ 可能是非零）与确定为零
    risky = [r for r in returns_int if r[2] != 0]
    safe = [r for r in returns_int if r[2] == 0]

    if risky:
        detail = "、".join("%s（第 %d 行）" % (r[1], r[0]) for r in risky[:3])
        if exit_lines:
            return VERDICT_ADVISORY, (
                "入口函数内部既有退出调用（第 %s 行）又有非零返回（%s）"
                "⇒ 哪条路径生效拿不准" % (
                    ", ".join(str(x) for x in exit_lines), detail))
        if propagated is not None:
            return VERDICT_GREEN, (
                "非零返回码已透传给进程（第 %s 行）"
                % getattr(propagated, "lineno", "?"))
        return VERDICT_RED, (
            "入口函数的非零返回码 %s 被丢弃 ⇒ 失败被掩盖，进程退出码恒为 0" % detail)

    # 到这里：没有可确认的非零返回
    if returns_other:
        return VERDICT_ADVISORY, (
            "入口函数有 %s（第 %d 行）但不是可判定的 int 常量 ⇒ 拿不准是不是退出码"
            % (returns_other[0][1], returns_other[0][0]))
    if exit_lines:
        return VERDICT_GREEN, (
            "退出码由入口函数内部第 %s 行的退出调用决定" % (
                ", ".join(str(x) for x in exit_lines)))
    if safe:
        detail = "、".join("%s（第 %d 行）" % (r[1], r[0]) for r in safe[:3])
        if propagated is not None:
            return VERDICT_GREEN, "返回值已透传给进程（第 %s 行）" % getattr(
                propagated, "lineno", "?")
        return VERDICT_ADVISORY, (
            "入口函数只返回 %s；丢弃它不改变退出码（当前无害），"
            "但若日后新增非零返回就会静默失效" % detail)
    return VERDICT_GREEN, "入口函数没有 int 返回语义 ⇒ 没有退出码可丢"


def _analyze_block(stmts, funcs, kind, rel, findings, stats=None):
    """分析一个入口块，产出 findings。"""
    if not stmts:
        return
    parents = _parents_map(stmts)
    bound = _captured_map(stmts)
    exit_sites = _exit_sites(stmts)
    last_stmt = stmts[-1]

    for node in list(_walk_scope(stmts)):
        if not isinstance(node, ast.Call):
            continue
        if _is_exit_call(node):
            continue          # 退出调用本身就是「出口」⇒ 不是候选
        consumer, _info = _resolve_consumer(node, parents)
        if consumer == "propagated":
            continue          # 值直接进了退出调用 ⇒ 合规
        if consumer == "skip":
            continue          # 值的用法与退出码无关 ⇒ 不看

        # 解析调用目标
        if isinstance(node.func, ast.Name):
            callee_name = node.func.id
            fn = funcs.get(callee_name)
        elif isinstance(node.func, ast.Attribute):
            callee_name = node.func.attr
            fn = None
        else:
            continue

        # 是不是「入口调用」：名字像入口，或它是入口块的最后一条语句
        top_stmt = node
        while top_stmt in parents:
            top_stmt = parents[top_stmt]
        is_last = top_stmt is last_stmt
        name_like_entry = bool(ENTRY_NAME_RE.match(callee_name))
        if not (name_like_entry or is_last):
            continue          # 辅助函数的顺带调用 ⇒ 不看（避免误报）

        if stats is not None:
            stats["bare_calls"] += 1

        if fn is None:
            # 调用目标不在本文件里：只有「名字像入口」才值得报 advisory
            # （像 print / len / goto 这类内建或外部对象的顺带调用不报，
            #   否则 advisory 列表会被噪音淹没 ⇒ advisory 也就没意义了）。
            if not name_like_entry:
                continue
            findings.append({
                "verdict": VERDICT_ADVISORY,
                "file": rel,
                "kind": kind,
                "call_line": node.lineno,
                "call_text": callee_name + "()",
                "func": callee_name,
                "func_line": None,
                "return_line": None,
                "return_text": None,
                "reason": "调用目标未在本文件定义 ⇒ 拿不准它的返回语义",
            })
            continue

        analysis = _analyze_function(fn)
        if stats is not None and analysis["returns_int"]:
            stats["with_int_return"] += 1
        propagated = None
        if consumer == "captured":
            propagated = _propagated_by(exit_sites, node, bound)
        verdict, reason = _verdict_for(analysis, propagated)
        if verdict == VERDICT_GREEN:
            continue
        risky = [r for r in analysis["returns_int"] if r[2] != 0]
        picks = risky or analysis["returns_int"]
        findings.append({
            "verdict": verdict,
            "file": rel,
            "kind": kind,
            "call_line": node.lineno,
            "call_text": callee_name + "()",
            "func": callee_name,
            "func_line": fn.lineno,
            "return_line": picks[0][0] if picks else None,
            "return_text": picks[0][1] if picks else None,
            "returns_int": [[r[0], r[1]] for r in analysis["returns_int"]],
            "reason": reason,
        })


def analyze_source(src, rel):
    """分析一份 Python 源码，返回 (findings, 解析错误, 统计)。"""
    try:
        tree = ast.parse(src)
    except SyntaxError as exc:
        return [], "语法错误（第 %s 行）：%s" % (exc.lineno, exc.msg), None
    except ValueError as exc:
        return [], "源码无法解析：%s" % exc, None

    funcs = _collect_functions(tree)
    findings = []
    stats = {"entry_blocks": 0, "bare_calls": 0, "with_int_return": 0}

    # 入口块一：`if __name__ == "__main__":` 的函数体
    guards = 0
    for node in ast.walk(tree):
        if isinstance(node, ast.If) and _is_main_guard(node.test):
            guards += 1
            stats["entry_blocks"] += 1
            _analyze_block(node.body, funcs, "main_guard", rel, findings, stats)

    # 入口块二：模块顶层语句（无守卫时的入口）
    if guards == 0:
        stats["entry_blocks"] += 1
        _analyze_block(tree.body, funcs, "module_level", rel, findings, stats)

    # 去重（同一调用可能被两条路径各看到一次）
    seen = set()
    unique = []
    for f in findings:
        key = (f["file"], f["call_line"], f["func"], f["verdict"])
        if key in seen:
            continue
        seen.add(key)
        unique.append(f)
    return unique, None, stats


def iter_python_files(root, extra_paths=None):
    """产出待扫描的 .py 文件绝对路径。"""
    targets = []
    if extra_paths:
        for item in extra_paths:
            path = item if os.path.isabs(item) else os.path.join(root, item)
            if os.path.isdir(path):
                for dirpath, dirnames, filenames in os.walk(path):
                    dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
                    for name in filenames:
                        if name.endswith(".py"):
                            targets.append(os.path.join(dirpath, name))
            elif os.path.isfile(path) and path.endswith(".py"):
                targets.append(path)
    else:
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
            for name in filenames:
                if name.endswith(".py"):
                    targets.append(os.path.join(dirpath, name))
    return sorted(set(targets))


def scan_tree(root, extra_paths=None):
    """扫描一棵目录树，返回结构化结果。"""
    files = iter_python_files(root, extra_paths)
    red = []
    advisory = []
    parse_errors = []
    scanned = 0
    skipped_big = 0
    stats = {"entry_blocks": 0, "bare_calls": 0, "with_int_return": 0}
    for path in files:
        try:
            size = os.path.getsize(path)
        except OSError:
            continue
        if size > MAX_FILE_BYTES:
            skipped_big += 1
            continue
        try:
            with open(path, "rb") as fh:
                raw = fh.read()
            src = raw.decode("utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            parse_errors.append((os.path.relpath(path, root), "读不出：%s" % exc))
            continue
        scanned += 1
        rel = os.path.relpath(path, root)
        found, err, st = analyze_source(src, rel)
        if err:
            parse_errors.append((rel, err))
            continue
        for key in stats:
            stats[key] += st[key]
        for f in found:
            if f["verdict"] == VERDICT_RED:
                red.append(f)
            else:
                advisory.append(f)
    return {
        "root": root,
        "files_scanned": scanned,
        "files_total": len(files),
        "skipped_big": skipped_big,
        "stats": stats,
        "red": red,
        "advisory": advisory,
        "parse_errors": parse_errors,
    }


def decide(result):
    """由扫描结果定退出码：0 通过 / 1 有缺口 / 2 环境不可用。"""
    if result["files_scanned"] == 0:
        return 2
    if result["parse_errors"] and result["files_scanned"] == len(result["parse_errors"]):
        return 2          # 全仓都解析不了 ⇒ 判据没生效，不是「通过」
    if result["red"]:
        return 1
    return 0


# ────────────────────────────── 输出 ──────────────────────────────

def _kind_label(kind):
    return "if __name__ 守卫块" if kind == "main_guard" else "模块顶层"


def print_result(result, verbose=False, as_json=False):
    if as_json:
        print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True))
        return
    print("[exit-code] 扫描根：%s" % result["root"])
    print("[exit-code] 扫了 %d 个 Python 文件（候选 %d，跳过超大 %d）"
          % (result["files_scanned"], result["files_total"], result["skipped_big"]))
    st = result.get("stats", {})
    print("[exit-code] 判据覆盖面：入口块 %d 个 ｜ 入口裸调用 %d 处 ｜ "
          "其中入口函数带 int 返回语义 %d 处"
          % (st.get("entry_blocks", 0), st.get("bare_calls", 0),
             st.get("with_int_return", 0)))
    print("[exit-code] 判红 %d 处 ｜ advisory %d 处 ｜ 解析失败 %d 个"
          % (len(result["red"]), len(result["advisory"]), len(result["parse_errors"])))
    if result["red"]:
        print("")
        print("[exit-code] 缺口（非零返回码被丢弃 ⇒ 失败被掩盖，进程退出码恒为 0）：")
        for f in result["red"]:
            print("  x %s:%d" % (f["file"], f["call_line"]))
            print("      入口裸调用：%s（%s 内，第 %d 行）"
                  % (f["call_text"], _kind_label(f["kind"]), f["call_line"]))
            if f["func_line"]:
                print("      入口函数：def %s(...) 定义于第 %d 行" % (f["func"], f["func_line"]))
            for line_no, text in f.get("returns_int", []):
                print("      返回语义：%s（第 %d 行）" % (text, line_no))
            print("      判定：%s" % f["reason"])
    else:
        print("[exit-code] 无缺口：没找到「入口函数的非零返回码被丢弃」的脚本")
    if result["advisory"]:
        print("")
        print("[exit-code] advisory（拿不准，不判红）：")
        for f in result["advisory"]:
            print("  ? %s:%d" % (f["file"], f["call_line"]))
            print("      入口裸调用：%s（%s 内，第 %d 行）"
                  % (f["call_text"], _kind_label(f["kind"]), f["call_line"]))
            print("      判定：%s" % f["reason"])
    if result["parse_errors"]:
        print("")
        print("[exit-code] 解析失败（判据没覆盖到的文件，不判红也不当通过）：")
        for rel, msg in result["parse_errors"]:
            print("  ! %s :: %s" % (rel, msg))
    if verbose:
        print("")
        print("[exit-code] 逐文件明细（扫描到的入口块与调用）：见 --json 输出")


# ────────────────────────────── 自证 ──────────────────────────────

DEAD_BARE = '''#!/usr/bin/env python3
"""死态夹具：入口吞掉返回值。"""


def main():
    print("checking")
    return 1


if __name__ == "__main__":
    main()
'''

LIVE_SYSTEMEXIT = '''#!/usr/bin/env python3
"""活态夹具：raise SystemExit(main())。"""


def main():
    print("checking")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
'''

LIVE_SYSEXIT = '''#!/usr/bin/env python3
"""活态夹具：sys.exit(main())。"""


import sys


def main():
    return 1


if __name__ == "__main__":
    sys.exit(main())
'''

LIVE_VAR = '''#!/usr/bin/env python3
"""活态夹具：先赋值再退出。"""


import sys


def main():
    return 1


if __name__ == "__main__":
    rc = main()
    sys.exit(rc)
'''

LIVE_INTERNAL = '''#!/usr/bin/env python3
"""活态夹具：退出码由函数内部决定。"""


import sys


def main():
    print("bad")
    sys.exit(1)


if __name__ == "__main__":
    main()
'''

LIVE_NO_INT = '''#!/usr/bin/env python3
"""活态夹具：入口函数没有 int 返回语义。"""


def main():
    print("hello")


if __name__ == "__main__":
    main()
'''

LIVE_IFEXP = '''#!/usr/bin/env python3
"""活态夹具：返回值经条件表达式产出，仍需透传。"""


import sys


def main(flag):
    return 0 if flag else 1


if __name__ == "__main__":
    sys.exit(main(True))
'''

DEAD_IFEXP = '''#!/usr/bin/env python3
"""死态夹具：条件表达式产出 int 但被丢弃。"""


def main(flag):
    return 0 if flag else 1


if __name__ == "__main__":
    main(True)
'''

DEAD_BOOL = '''#!/usr/bin/env python3
"""死态夹具：bool 也是 int 语义（True ⇒ 退出码 1）。"""


def main():
    return True


if __name__ == "__main__":
    main()
'''

DEAD_PRINT = '''#!/usr/bin/env python3
"""死态夹具：返回值只被打印，退出码仍然恒 0。"""


def main():
    return 1


if __name__ == "__main__":
    print(main())
'''

DEAD_NEG = '''#!/usr/bin/env python3
"""死态夹具：负数常量也是 int 返回语义。"""


def main():
    return -1


if __name__ == "__main__":
    main()
'''

ADVISORY_EXTERNAL = '''#!/usr/bin/env python3
"""advisory 夹具：入口函数不在本文件定义。"""


import json


def main():
    return json.loads("1")


if __name__ == "__main__":
    main()
'''

ADVISORY_NONCONST = '''#!/usr/bin/env python3
"""advisory 夹具：返回值不是可判定的 int 常量。"""


def compute():
    return 3


def main():
    return compute()


if __name__ == "__main__":
    main()
'''

ADVISORY_MIXED = '''#!/usr/bin/env python3
"""advisory 夹具：内部退出调用与 int 返回并存。"""


import sys


def main():
    if True:
        sys.exit(2)
    return 1


if __name__ == "__main__":
    main()
'''

LIVE_MODULE_LEVEL = '''#!/usr/bin/env python3
"""活态夹具：模块顶层入口，退出码已透传。"""


def main():
    return 1


raise SystemExit(main())
'''

LIVE_HELPER = '''#!/usr/bin/env python3
"""活态夹具：辅助函数返回 int 但只是顺带调用，不是入口 ⇒ 不该被判红。

helper() 在入口块里被裸调用，但它既不像入口名、又不是入口块的最后一条语句
⇒ 它的返回值是不是退出码拿不准 ⇒ 门应当跳过它（宁可漏报也不误报）。
"""


def helper():
    return 7


def main():
    print("hi")


if __name__ == "__main__":
    helper()
    main()
'''

ADVISORY_ZERO_ONLY = '''#!/usr/bin/env python3
"""advisory 夹具：入口函数只返回 0 ⇒ 丢弃它不改变退出码（当前无害）。"""


def main():
    if "--selftest" in sys.argv:
        return 0
    print("report")


if __name__ == "__main__":
    main()
'''

LIVE_ZERO_AND_EXIT = '''#!/usr/bin/env python3
"""活态夹具：只返回 0，且失败路径走内部退出调用 ⇒ 退出码没丢。"""


import sys


def main():
    if "--selftest" in sys.argv:
        return 0
    sys.exit(2)


if __name__ == "__main__":
    main()
'''

BROKEN_SYNTAX = '''#!/usr/bin/env python3
"""解析失败夹具：语法错误，判据读不出，不判红。"""


def main(:
    return 1
'''


def _write(tmpdir, name, content):
    path = os.path.join(tmpdir, name)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(content)
    return path


def _find(res, fname, callee):
    for bucket in ("red", "advisory"):
        for f in res[bucket]:
            if f["file"] == fname and f["func"] == callee:
                return bucket, f
    return None, None


def selftest():
    """合成夹具自证：死态判红、活态判绿、拿不准进 advisory。

    判据变更后本段必须由红变绿（rc 0 -> 1），否则门就废了。
    """
    import tempfile

    cases = [
        # (夹具名, 源码, 期望结论, 期望 callee 名)
        ("dead_bare.py", DEAD_BARE, "red", "main"),
        ("live_systemexit.py", LIVE_SYSTEMEXIT, None, "main"),
        ("live_sysexit.py", LIVE_SYSEXIT, None, "main"),
        ("live_var.py", LIVE_VAR, None, "main"),
        ("live_internal.py", LIVE_INTERNAL, None, "main"),
        ("live_no_int.py", LIVE_NO_INT, None, "main"),
        ("live_ifexp.py", LIVE_IFEXP, None, "main"),
        ("live_module_level.py", LIVE_MODULE_LEVEL, None, "main"),
        ("live_helper.py", LIVE_HELPER, None, "main"),
        ("dead_ifexp.py", DEAD_IFEXP, "red", "main"),
        ("dead_bool.py", DEAD_BOOL, "red", "main"),
        ("dead_print.py", DEAD_PRINT, "red", "main"),
        ("dead_neg.py", DEAD_NEG, "red", "main"),
        ("advisory_external.py", ADVISORY_EXTERNAL, "advisory", "main"),
        ("advisory_nonconst.py", ADVISORY_NONCONST, "advisory", "main"),
        ("advisory_mixed.py", ADVISORY_MIXED, "advisory", "main"),
        ("advisory_zero_only.py", ADVISORY_ZERO_ONLY, "advisory", "main"),
        ("live_zero_and_exit.py", LIVE_ZERO_AND_EXIT, None, "main"),
    ]

    failures = []
    with tempfile.TemporaryDirectory() as td:
        for name, content, _expect, _callee in cases:
            _write(td, name, content)
        res = scan_tree(td)
        for name, content, expect, callee in cases:
            bucket, finding = _find(res, name, callee)
            if expect is None:
                if bucket is not None:
                    failures.append("%s：期望判绿，实际落在 %s（%s）"
                                    % (name, bucket, finding["reason"]))
                else:
                    print("[selftest] ok  %-24s 判绿（无缺口、无 advisory）" % name)
                continue
            if bucket != expect:
                failures.append("%s：期望 %s，实际 %s（%s）"
                                % (name, expect, bucket or "无结论",
                                   finding["reason"] if finding else "没出结论"))
            else:
                print("[selftest] ok  %-24s 判为 %s" % (name, expect))

        # 活态树 ⇒ 整树判绿；死态树 ⇒ 整树判红
        live_dir = os.path.join(td, "live")
        dead_dir = os.path.join(td, "dead")
        os.makedirs(live_dir, exist_ok=True)
        os.makedirs(dead_dir, exist_ok=True)
        _write(live_dir, "a.py", LIVE_SYSTEMEXIT)
        _write(live_dir, "b.py", LIVE_SYSEXIT)
        _write(live_dir, "c.py", LIVE_VAR)
        _write(live_dir, "d.py", LIVE_INTERNAL)
        _write(live_dir, "e.py", LIVE_NO_INT)
        live_res = scan_tree(live_dir)
        live_rc = decide(live_res)
        if live_rc != 0:
            failures.append("活态树应判绿，实际 rc=%d" % live_rc)
        else:
            print("[selftest] ok  活态树整树 rc=0")

        _write(dead_dir, "a.py", DEAD_BARE)
        _write(dead_dir, "b.py", DEAD_BOOL)
        dead_res = scan_tree(dead_dir)
        dead_rc = decide(dead_res)
        if dead_rc != 1:
            failures.append("死态树应判红，实际 rc=%d" % dead_rc)
        else:
            print("[selftest] ok  死态树整树 rc=1（门可失败）")

        # 解析失败 ⇒ 进 parse_errors，不判红也不当通过
        broken_dir = os.path.join(td, "broken")
        os.makedirs(broken_dir, exist_ok=True)
        _write(broken_dir, "bad.py", BROKEN_SYNTAX)
        broken_res = scan_tree(broken_dir)
        if not broken_res["parse_errors"]:
            failures.append("语法错误文件应进 parse_errors")
        elif broken_res["red"]:
            failures.append("语法错误文件不应产生判红项")
        else:
            print("[selftest] ok  语法错误进 parse_errors（不判红）")

        # 空目录 ⇒ rc=2（空转不算通过）
        empty_dir = os.path.join(td, "empty")
        os.makedirs(empty_dir, exist_ok=True)
        empty_res = scan_tree(empty_dir)
        empty_rc = decide(empty_res)
        if empty_rc != 2:
            failures.append("空目录应判 rc=2，实际 rc=%d" % empty_rc)
        else:
            print("[selftest] ok  空目录 rc=2（空转不算通过）")

    if failures:
        print("")
        for f in failures:
            print("[selftest] FAIL %s" % f)
        print("[selftest] 失败 %d 项" % len(failures))
        raise SystemExit(1)
    print("[selftest] 退出码透传门夹具全部判对（死态判红、活态判绿、拿不准进 advisory）")


# ────────────────────────────── 入口 ──────────────────────────────

def main():
    ap = argparse.ArgumentParser(
        description="检查 Python 脚本入口是否把 int 返回语义透传给进程退出码")
    ap.add_argument("--root", default=REPO,
                    help="扫描根目录（默认：仓库根）")
    ap.add_argument("--path", action="append", default=None,
                    help="只扫这些文件/目录（相对 --root 或绝对路径，可重复）")
    ap.add_argument("--verbose", action="store_true", help="多打一些上下文")
    ap.add_argument("--json", action="store_true", help="输出机器可读 JSON")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证")
    # 仓内惯例是所有门都接受 --strict（门可满足性元门的 Q2 恒红检测会传它）。
    # 本门**只有一档**：默认就是 strict（有缺口即 rc=1，没有「宽松档」可退）。
    # ⇒ 这里显式接受它，是为了不让元门把「不认这个参数」误记成「恒红」；
    #   它**不**改变任何判定口径（不是「--strict=--light」那种骗绿别名）。
    ap.add_argument("--strict", action="store_true",
                    help="与默认同义（本门只有一档）；为兼容仓内门调用惯例而接受")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return 0

    root = os.path.abspath(args.root)
    if not os.path.isdir(root):
        print("[exit-code] 扫描根不存在：%s" % root, file=sys.stderr)
        return 2

    result = scan_tree(root, args.path)
    print_result(result, verbose=args.verbose, as_json=args.json)
    rc = decide(result)
    if rc == 2:
        print("[exit-code] 环境不可用：没扫到可判定的 Python 文件（空转不算通过）",
              file=sys.stderr)
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
