#!/usr/bin/env python3
"""nt_taint_flow —— 污点流检查（源 → 汇可达性）。

设计取向：**抄 CodeQL 的判据，不抄它的引擎**。
CodeQL 的 taint tracking 核心是三件事：① 源（source）② 汇（sink）
③ 中间传播（propagation）。本工具把这三件事落到**行级静态扫描**上：

- 源：`std::env::var` / `env::args` / `read_line` / 形参名含 input|user|request|payload
- 汇：`Command::new` / `.arg(` / `.args(` / `fs::write` / `execute(` / `query(` / `format!` 进 SQL
- 传播：赋值（`let x = <污染>`）、`format!` 插值、`push_str`、`+` 拼接、`.clone()`、`&`

⛔ **误报优先**：宁可漏报不可达路径，也不报「看起来可疑」的路径。
已消毒的行（含 `escape` / `sanitize` / `quote` / `parse::<`）视为**切断传播**。

边界（明示，不是遗漏）：
- 作用域是**行区间启发式**：污染从声明行起生效，到同缩进层的 `}` 结束；
  不做跨函数传播。
- 只看**文本形态**，不做类型推导：同名变量在不同作用域可能不同源（会误报，
  故对同名单一律按「已污染」处理 ⇒ 偏保守）。
- 字符串字面量里的 `format!` 等不参与（按行首缩进+调用名判定，避免把注释当代码）。

用法：
    python3 plugins/scripts/ops/nt_taint_flow.py --root neotrix-core/src
    python3 plugins/scripts/ops/nt_taint_flow.py --selftest
    python3 plugins/scripts/ops/nt_taint_flow.py --json
"""

import argparse
import json
import os
import re
import sys

# ── 判据表 ────────────────────────────────────────────────────────────

# 源：正则命中即认为该行引入了污染
SOURCE_PATTERNS = [
    (re.compile(r"\bstd::env::var(?:_os|_string)?\s*\("), "std::env::var"),
    (re.compile(r"\benv::var(?:_os|_string)?\s*\("), "env::var"),
    (re.compile(r"\bstd::env::args(?:_os)?\s*\("), "std::env::args"),
    (re.compile(r"\benv::args(?:_os)?\s*\("), "env::args"),
    (re.compile(r"\bread_line\s*\("), "read_line"),
]
# ⛔ **读文件不算外部输入**：磁盘内容与「用户输入」是不同信任级，混在一起会让
# 命中量淹没真问题（实测：加上它时 l1_action 区 45 条里 40 条来自读文件）。
# 需要按「不可信文件」处理时，在调用点显式标注（另立规则），不要塞进源集。

# 形参名：形参本身即源
SOURCE_PARAM_RE = re.compile(
    r"\b(?:mut\s+)?([a-z_]*(?:input|user_input|request|payload|raw_input|userdata)[a-z_]*)\s*:",
    re.IGNORECASE,
)

# 汇：正则命中即认为该行是危险去处
SINK_PATTERNS = [
    (re.compile(r"\bCommand::new\s*\("), "Command::new"),
    (re.compile(r"\.arg(?:s)?\s*\("), "command.arg"),
    (re.compile(r"\bfs::write\s*\("), "fs::write"),
    (re.compile(r"\bstd::fs::write\s*\("), "std::fs::write"),
    (re.compile(r"\b(?:sql|db|conn|pool)\s*\.\s*(?:execute|query|query_one|execute_many)\s*\("),
     "sql.execute"),
    (re.compile(r"\bexecute\s*\(\s*&?\s*(?:format!|sql|query)"), "execute(format)"),
    (re.compile(r"\bshell\s*\(\s*&?\s*(?:format!|cmd|command)"), "shell(format)"),
]

# 消毒：命中即切断该行的污染传播
SANITIZE_RE = re.compile(
    r"\b(?:escape|sanitize|quotify|quote_escape|shell_quote|html_escape|"
    r"parse::<|regex_escape|urlencode|encode)\b"
)

# 传播：赋值右侧含污染即污染左侧变量
ASSIGN_RE = re.compile(r"^\s*(?:let\s+(?:mut\s+)?|)([A-Za-z_][A-Za-z0-9_]*)\s*(?::[^=]+)?=\s*(.+)$")
PUSH_STR_RE = re.compile(r"^\s*([A-Za-z_][A-Za-z0-9_]*)\s*\.\s*push_str\s*\(\s*&?\s*([A-Za-z_][A-Za-z0-9_]*)")
FORMAT_VAR_RE = re.compile(r"\{([A-Za-z_][A-Za-z0-9_]*)\}")


def strip_comment(line):
    """粗剥行内注释（不进字符串处理，避免误伤 URL 里的 //）。"""
    out, in_str, i = [], False, 0
    while i < len(line):
        ch = line[i]
        if in_str:
            out.append(ch)
            if ch == "\\" and i + 1 < len(line):
                out.append(line[i + 1])
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            out.append(ch)
            i += 1
            continue
        if ch == "/" and i + 1 < len(line) and line[i + 1] == "/":
            break
        out.append(ch)
        i += 1
    return "".join(out)


def is_code_line(raw):
    """注释行 / 空行不算代码行。"""
    t = raw.strip()
    if not t or t.startswith("//") or t.startswith("*") or t.startswith("/*"):
        return False
    return True



def _tainted_in_sql_text(code, name):
    """污染是否落在 **SQL 文本参数**（⇒ 拼接/文本污染）而非**绑定参数**。

    判据（2026-10-21 实测修正）：`conn.execute(<文本>, params![<值>])` 里
    第一个参数是 SQL 文本、其后是绑定值 ⇒ 绑定**不是**注入面。
    ⇒ 只看「污染名是否出现在 execute( 之后的**第一个逗号之前**」；
    逗号之后出现的（如 params![key]）判为绑定 ⇒ 不报。
    """
    pos = code.find("execute")
    if pos < 0:
        pos = 0
    seg = code[pos:]
    comma = seg.find(",")
    text_end = pos + comma if comma >= 0 else len(code)
    m = re.search(r"\b%s\b" % re.escape(name), code)
    if not m:
        return False
    if m.start() < text_end:
        return True
    # 也算「污染名出现在 SQL 字面量里」（format! 内联拼接）
    for lit in re.findall(r'"(?:[^"\\]|\\.)*"', code):
        if re.search(r"\b%s\b" % re.escape(name), lit):
            return True
    return False

def scan_text(text, path="<text>"):
    """扫一段 Rust 文本 ⇒ 命中列表 [{line, sink, source_line, source, snippet}]。"""
    lines = text.splitlines()
    taint = {}          # 变量名 -> (声明行号, 来源描述)
    findings = []
    fn_re = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+\w+")
    test_block_indent = None
    for idx, raw in enumerate(lines, start=1):
        if not is_code_line(raw):
            continue
        # ② 测试块（#[cfg(test)] / mod tests）内不报
        stripped = raw.strip()
        indent = len(raw) - len(raw.lstrip())
        if test_block_indent is not None:
            if stripped.startswith("}") and indent <= test_block_indent:
                test_block_indent = None
            else:
                continue
        if "cfg(test)" in raw or re.search(r"\bmod\s+\w*tests?\b", stripped):
            test_block_indent = indent
            continue
        # ① **函数作用域**：形参污染只在本函数内有效
        #    （2026-10-21 修：原实现跨函数累积 ⇒ 一个形参把整个文件都标脏，
        #      41 条里 20+ 是「别的函数/测试函数里提到同名变量」⇒ 噪声）
        if fn_re.match(raw):
            taint = {}
        code = strip_comment(raw)
        if not code.strip():
            continue
        if SANITIZE_RE.search(code):
            # 消毒：切断该行涉及的所有变量的污染
            for name in list(taint):
                if re.search(r"\b%s\b" % re.escape(name), code):
                    del taint[name]
            continue

        # ① 本行是否引入新污染
        # 传播到的**变量名** + 来源（来源 = (标签, 源行号)）
        tainted_here = []
        for pat, label in SOURCE_PATTERNS:
            if pat.search(code):
                tainted_here.append((label, idx))
        m = SOURCE_PARAM_RE.search(code)
        if m:
            # 形参本身即源：形参名直接进污染集（不靠赋值）
            # ⛔ 元组序统一为 (源行号, 源标签)，与 taint 的解包一致
            taint.setdefault(m.group(1), (idx, "param:" + m.group(1)))
        # 赋值传播：右侧出现已污染变量
        am = ASSIGN_RE.match(code)
        if am:
            lhs, rhs = am.group(1), am.group(2)
            # 传播规则：**调用返回值不传播**（2026-10-21 实测修正）——
            # `let conn = Connection::open(&tainted_path)` ⇒ conn 是**句柄**不是污染数据，
            # 原规则把句柄也标脏 ⇒ 报出「conn.execute( 污染」的假阳性。
            # 真正的污染源（env::var / read_line / 形参）由各自的源规则单独覆盖。
            rhs_is_call = bool(re.match(r"^\s*[A-Za-z_][\w:]*\s*\(", rhs))
            if not rhs_is_call:
                for name, (sline, slabel) in list(taint.items()):
                    if re.search(r"\b%s\b" % re.escape(name), rhs):
                        tainted_here.append((slabel, sline))
            for var in FORMAT_VAR_RE.findall(rhs):
                if var in taint:
                    tainted_here.append((taint[var][1], taint[var][0]))
        # push_str 传播
        pm = PUSH_STR_RE.match(code)
        if pm and pm.group(2) in taint:
            tainted_here.append((taint[pm.group(2)][1], taint[pm.group(2)][0]))
        # `+` 拼接传播
        if "+" in code:
            for name, (sline, slabel) in list(taint.items()):
                if re.search(r"\b%s\b" % re.escape(name), code):
                    tainted_here.append((slabel, sline))
        for slabel, sline in tainted_here:
            if am and am.group(1) not in taint:
                taint[am.group(1)] = (sline, slabel)

        # ② 本行是否是汇，且污染可达
        for pat, sink in SINK_PATTERNS:
            if not pat.search(code):
                continue
            reported = False
            for name, (sline, slabel) in taint.items():
                if not re.search(r"\b%s\b" % re.escape(name), code):
                    continue
                # SQL 汇的**两种写法**要分开（2026-10-21 实测修正）：
                # ① 拼接：`format!("... {}", tainted)` / `"..." + tainted` ⇒ 注入面
                # ② 绑定：`conn.execute("... ?1 ...", params![tainted])` ⇒ **不是**注入
                #    （写库本身是合法用途）⇒ 只有「污染出现在 SQL 字符串字面量里」才算命中。
                if sink == "sql.execute" and not _tainted_in_sql_text(code, name):
                    continue
                if not reported:
                    findings.append({
                        "file": path,
                        "line": idx,
                        "sink": sink,
                        "source": slabel,
                        "source_line": sline,
                        "snippet": raw.strip()[:120],
                    })
                    reported = True
            if reported:
                break
    return findings


# ── 自测（3 正例 + 3 反例）──────────────────────────────────────────

POSITIVE = [
    (
        "污染进 shell 汇",
        """fn run() {
    let user_input = std::env::var("CMD").unwrap_or_default();
    Command::new("sh").arg("-c").arg(&user_input).spawn().unwrap();
}
""",
    ),
    (
        "污染经 format! 传播后进 SQL 汇",
        """fn q(conn: &Conn) {
    let raw = read_line();
    let sql = format!("SELECT * FROM t WHERE id = {}", raw);
    conn.execute(&sql).unwrap();
}
""",
    ),
    (
        "形参即源，污染经拼接传播进文件写",
        """fn save(user_input: &str) {
    let payload = format!("data:{}", user_input);
    fs::write("/tmp/x", payload).unwrap();
}
""",
    ),
]

NEGATIVE = [
    (
        "常量进汇不算污染",
        """fn run() {
    let cmd = "ls -la";
    Command::new("sh").arg(cmd).spawn().unwrap();
}
""",
    ),
    (
        "消毒后不再算污染",
        """fn run() {
    let raw = std::env::var("X").unwrap_or_default();
    let safe = shell_quote(&raw);
    Command::new("sh").arg("-c").arg(safe).spawn().unwrap();
}
""",
    ),
    (
        "同名但非污染变量进汇（另一作用域的常量）",
        """fn run() {
    let name = "alice";
    Command::new("echo").arg(name).spawn().unwrap();
}
""",
    ),
]


def selftest():
    ok = True
    for name, code in POSITIVE:
        hits = scan_text(code, "pos.rs")
        if not hits:
            print("[selftest] FAIL 正例未命中：%s" % name)
            ok = False
        else:
            print("[selftest] ok 正例命中：%s（%d 条，汇=%s）"
                  % (name, len(hits), hits[0]["sink"]))
    for name, code in NEGATIVE:
        hits = scan_text(code, "neg.rs")
        if hits:
            print("[selftest] FAIL 反例误报：%s（%s）" % (name, hits[0]))
            ok = False
        else:
            print("[selftest] ok 反例不命中：%s" % name)
    if not ok:
        raise SystemExit(1)
    print("[selftest] ✅ %d 正例 + %d 反例 全部判对" % (len(POSITIVE), len(NEGATIVE)))


# ── 目录扫描 ────────────────────────────────────────────────────────

RUST_EXT = (".rs",)


def is_test_file(path):
    """测试文件？（tests/ 目录 · test_*.rs · *_tests.rs）"""
    norm = path.replace("\\", "/")
    base = os.path.basename(norm)
    return ("/tests/" in norm + "/" or base.startswith("test_")
            or base.endswith("_test.rs") or base.endswith("_tests.rs"))


def iter_rust_files(root):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in (".git", "target", ".project-map")]
        for fn in filenames:
            if fn.endswith(RUST_EXT):
                yield os.path.join(dirpath, fn)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default="neotrix-core/src")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--limit", type=int, default=50)
    ap.add_argument("--max-findings", type=int, default=-1,
                    help="棘轮：命中数超过此值即 rc=1（-1 = 不限）")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return

    findings = []
    for path in iter_rust_files(args.root):
        if is_test_file(path):
            continue
        try:
            with open(path, encoding="utf-8", errors="ignore") as fh:
                text = fh.read()
        except OSError:
            continue
        for f in scan_text(text, path):
            findings.append(f)
    findings.sort(key=lambda f: (f["file"], f["line"]))

    if args.json:
        print(json.dumps(findings, ensure_ascii=False, indent=1))
    else:
        for f in findings[: args.limit]:
            print("%s:%d [sink=%s] 源 %s（%s:%d） :: %s"
                  % (f["file"], f["line"], f["sink"], f["source"],
                     f["file"], f["source_line"], f["snippet"]))
        if len(findings) > args.limit:
            print("... 共 %d 条（显示前 %d）" % (len(findings), args.limit))
        print("[taint-flow] 命中 %d 条（根 %s）" % (len(findings), args.root))
    if args.max_findings >= 0 and len(findings) > args.max_findings:
        print("[taint-flow] ⛔ 棘轮破线：命中 %d > 上限 %d"
              % (len(findings), args.max_findings), file=sys.stderr)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
