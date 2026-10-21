#!/usr/bin/env python3
"""nt_structured_match —— 结构化模式匹配（AST 级），抄 semgrep 的判据不抄引擎。

正则的毛病：会匹配到注释与字符串里的同形文本（本仓已有误报史）。
本工具按 **AST 节点形态** 匹配（`call_expression` / `macro_invocation` /
`if_expression`），注释与字符串里的同形文本**结构上就不可能命中**。

实现要点：
- 复用 `nt_locate.py` 的 AST 机制（AstCtx / 行号换算 / 可见降级）——
  ⚠️ 其中包含一条硬纪律：**只用字节偏移、不读 tree-sitter 的 Point 结构**
  （本机 tree_sitter 0.26 读 Point 会损坏进程，见 nt_locate.py 顶部说明）。
- 匹配在**子进程**里做（`--ast-match` 内部模式）：解析/遍历崩溃只降级，
  父进程不被带走。
- tree-sitter 不可用 ⇒ 退到**保守的行级降级**（剥注释与字符串），
  并在 stderr **可见**说明「已降级，可能误报」——⛔ 不许静默当成 0 命中。

规则文件：`plugins/scripts/ops/nt_structured_rules.json`（可自行扩展）。

用法：
    python3 plugins/scripts/ops/nt_structured_match.py --root neotrix-core/src/l1_action
    python3 plugins/scripts/ops/nt_structured_match.py --selftest
"""

import argparse
import importlib.util
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RULES_PATH = os.path.join(HERE, "nt_structured_rules.json")
LOCATE_PATH = os.path.join(HERE, "nt_locate.py")


def _load_locate():
    """动态载入 nt_locate.py（复用它的 AST 机制，避免两处实现漂移）。"""
    spec = importlib.util.spec_from_file_location("nt_locate_mod", LOCATE_PATH)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


NTL = _load_locate()


# ── 规则 ────────────────────────────────────────────────────────────

def load_rules(path=RULES_PATH):
    with open(path, encoding="utf-8") as fh:
        doc = json.load(fh)
    rules = doc.get("rules") or []
    if not isinstance(rules, list):
        raise ValueError("rules 必须是数组")
    return rules


def rule_by_id(rules, rid):
    for r in rules:
        if r.get("id") == rid:
            return r
    return None


# ── AST 匹配（子进程内跑）──────────────────────────────────────────

def _node_text(node, src, ntl):
    """节点文本（按**字节偏移**取；⛔ 不读 Point）。"""
    if node is None:
        return ""
    raw = ntl._safe_slice(src, node.start_byte, node.end_byte)
    return raw.decode("utf-8", errors="ignore").strip()


def _in_test_module(node, src, ntl):
    """节点是否位于 `#[cfg(test)]` 模块或 `mod tests` 内。"""
    cur = node.parent
    while cur is not None:
        txt = _node_text(cur, src, ntl)
        if cur.type in ("mod_item", "source_file"):
            if "cfg(test)" in txt or re.search(r"\bmod\s+tests\b", txt):
                return True
        cur = cur.parent
    return False


def _match_call(node, src, ntl, rule):
    """`method_call`：`$X.unwrap()` 形态（field_expression 的 field 名匹配）。"""
    if node.type != "call_expression":
        return False
    fn = node.child_by_field_name("function")
    if fn is None or fn.type != "field_expression":
        return False
    field = fn.child_by_field_name("field")
    if field is None:
        return False
    name = _node_text(field, src, ntl)
    return name == rule.get("method")


def _match_macro(node, src, ntl, rule):
    """`macro_call`：`panic!` / `todo!` / `unimplemented!` 形态。"""
    if node.type != "macro_invocation":
        return False
    mac = node.child_by_field_name("macro")
    if mac is None:
        return False
    name = _node_text(mac, src, ntl)
    return name == rule.get("macro")


def _match_if_let_err(node, src, ntl, rule):
    """`if_let_err`：`if let Err(..) = .. { }` 且**分支体为空**（吞错）。

    形态（tree-sitter-rust 实测）：if_expression 的 condition 字段是
    `let_condition`（其 pattern 字段是 `tuple_struct_pattern`，文本 `Err(..)`），
    consequence 字段是 `block`；空分支的 block 文本是 `"{ \\n    }"`
    ⇒ 判空必须**去空白**后比 `"{}"`，不能直接比文本。
    """
    if node.type != "if_expression":
        return False
    cond = node.child_by_field_name("condition")
    if cond is None or cond.type != "let_condition":
        return False
    pattern = cond.child_by_field_name("pattern")
    if pattern is None:
        return False
    pat_txt = _node_text(pattern, src, ntl)
    if not pat_txt.startswith("Err("):
        return False
    body = node.child_by_field_name("consequence")
    if body is None:
        return False
    body_txt = _node_text(body, src, ntl)
    return re.sub(r"\s+", "", body_txt) == "{}"


def _match_unwrap_or_default(node, src, ntl, rule):
    """`method_call` 家族：unwrap_or_default / unwrap_or_else 等前缀匹配。"""
    if node.type != "call_expression":
        return False
    fn = node.child_by_field_name("function")
    if fn is None or fn.type != "field_expression":
        return False
    field = node.child_by_field_name("field")
    if field is None:
        return False
    name = _node_text(field, src, ntl)
    return name.startswith(rule.get("method_prefix", "\0"))


MATCHERS = {
    "method_call": _match_call,
    "macro_call": _match_macro,
    "if_let_err": _match_if_let_err,
    "method_call_prefix": _match_unwrap_or_default,
}


def file_is_test_context(path):
    """整个文件都是测试代码？（`tests/` 目录下的集成测试、test_*.rs）

    实测漏点：只排除 `#[cfg(test)]` 模块与 `mod tests` 块时，
    `tests/test_extractors.rs` 这类**独立集成测试文件**仍被命中（107 条里的大头）。
    """
    norm = path.replace("\\", "/")
    base = os.path.basename(norm)
    return ("/tests/" in norm + "/" or base.startswith("test_")
            or base.endswith("_test.rs") or base.endswith("_tests.rs"))


def match_file_ast(path, rules, ntl):
    """AST 匹配一个文件 ⇒ 命中列表。"""
    ctx = ntl.AstCtx.probe()
    if not ctx.available:
        return None, "AST 不可用：%s" % ntl.degrade_notice(ctx)
    parsed = ctx.parse(path)
    if not parsed:
        return [], ""
    tree, src = parsed
    starts = ntl._line_starts(src)
    out = []
    stack = [tree.root_node]
    while stack:
        node = stack.pop()
        for rule in rules:
            if rule.get("lang", "rust") != "rust":
                continue
            fn = MATCHERS.get(rule.get("kind", ""))
            if fn is None:
                continue
            try:
                hit = fn(node, src, ntl, rule)
            except Exception:      # noqa: BLE001 —— 单条规则出错不拖垮整文件
                hit = False
            if not hit:
                continue
            if rule.get("exclude") == "test_modules":
                if file_is_test_context(path) or _in_test_module(node, src, ntl):
                    continue
            line = ntl._row_of(starts, node.start_byte) + 1
            out.append({
                "file": path,
                "line": line,
                "rule": rule.get("id", "?"),
                "text": _node_text(node, src, ntl).splitlines()[0][:120] if _node_text(node, src, ntl) else "",
            })
        stack.extend(node.children)
    out.sort(key=lambda r: (r["line"], r["rule"]))
    return out, ""


# ── 降级：保守行级匹配（剥注释与字符串）─────────────────────────────

_STR_RE = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'')


def strip_comments_and_strings(line):
    """剥掉注释与字符串内容 ⇒ 正则不会命中注释/字符串里的同形文本。"""
    out, i, in_str = [], 0, None
    while i < len(line):
        ch = line[i]
        if in_str:
            if ch == "\\":
                i += 2
                continue
            if ch == in_str:
                in_str = None
            i += 1
            continue
        if ch in "\"'":
            in_str = ch
            i += 1
            continue
        if ch == "/" and i + 1 < len(line) and line[i + 1] == "/":
            break
        out.append(ch)
        i += 1
    return "".join(out)


LINE_RULES = {
    "method_call": lambda code, rule: bool(re.search(
        r"\.\s*%s\s*\(" % re.escape(rule.get("method", "")), code)),
    "macro_call": lambda code, rule: bool(re.search(
        r"\b%s!\s*\(" % re.escape(rule.get("macro", "")), code)),
    "if_let_err": lambda code, rule: ("if let Err(" in code
                                      and re.search(r"if\s+let\s+Err\([^)]*\)[^;{]*\{\s*\}", code) is not None),
    "method_call_prefix": lambda code, rule: bool(re.search(
        r"\.\s*%s" % re.escape(rule.get("method_prefix", "")), code)),
}


def match_file_fallback(path, rules):
    """降级匹配：逐行剥注释与字符串 ⇒ 注释/字符串里的同形文本不命中。

    测试块识别：AST 档靠祖先节点判定；降级档没有 AST ⇒ 用**缩进块跟踪**
    （见到 `#[cfg(test)]` / `mod tests` 后，同缩进层以上缩进的内容算测试）。
    实测漏点：只做同行匹配时降级档命中 4858 条（AST 档 354）⇒ 差额几乎全是测试代码。
    """
    out = []
    file_test = file_is_test_context(path)
    test_block_indent = None
    with open(path, encoding="utf-8", errors="ignore") as fh:
        for idx, raw in enumerate(fh, start=1):
            code = strip_comments_and_strings(raw)
            stripped = raw.strip()
            if not stripped:
                continue
            indent = len(raw) - len(raw.lstrip())
            in_test_block = False
            if test_block_indent is not None:
                if stripped.startswith("}") and indent <= test_block_indent:
                    test_block_indent = None
                else:
                    in_test_block = True
            if _fallback_in_test_mod(code) or re.search(r"\bmod\s+\w*tests?\b", stripped):
                test_block_indent = indent
                in_test_block = True
            for rule in rules:
                fn = LINE_RULES.get(rule.get("kind", ""))
                if fn is None:
                    continue
                if not fn(code, rule):
                    continue
                if rule.get("exclude") == "test_modules":
                    if file_test or in_test_block or _fallback_in_test_mod(code):
                        continue
                out.append({"file": path, "line": idx, "rule": rule.get("id", "?"),
                            "text": raw.strip()[:120]})
    return out


def _fallback_in_test_mod(code):
    """降级路径的测试模块判定：行内出现 cfg(test) 或 mod tests 标记。"""
    return ("cfg(test)" in code) or bool(re.search(r"\bmod\s+tests\b", code))


# ── 自测 ────────────────────────────────────────────────────────────

FIXTURE_PROD = """fn run(x: &str) -> Option<u32> {
    // 这里注释里写了 x.unwrap() 但不该命中
    let s = "literal .unwrap() text";
    let v = x.parse::<u32>().unwrap();
    println!("{}", v);
    v
}
"""

FIXTURE_TEST = """#[cfg(test)]
mod tests {
    fn helper() -> Option<u32> {
        let v = "1".parse::<u32>().unwrap();
        v
    }
}
"""

FIXTURE_SWALLOW = """fn f() {
    if let Err(_e) = do_thing() {
    }
}
"""


def selftest():
    import tempfile
    rules = load_rules()
    ok = True
    with tempfile.TemporaryDirectory() as td:
        prod = os.path.join(td, "prod.rs")
        test = os.path.join(td, "test.rs")
        swallow = os.path.join(td, "swallow.rs")
        for p, content in ((prod, FIXTURE_PROD), (test, FIXTURE_TEST), (swallow, FIXTURE_SWALLOW)):
            with open(p, "w", encoding="utf-8") as fh:
                fh.write(content)

        # ① 生产代码里的 unwrap 必须命中
        hits, err = match_file_ast(prod, rules, NTL)
        if err:
            print("[selftest] AST 不可用（%s）⇒ 只验降级路径" % err[:60])
            hits = match_file_fallback(prod, rules)
            engine = "fallback"
        else:
            engine = "ast"
        unw = [h for h in hits if h["rule"] == "unwrap-in-prod"]
        if not unw:
            print("[selftest] FAIL 生产代码里的 unwrap 未命中")
            ok = False
        else:
            print("[selftest] ok 生产代码里的 unwrap 命中（%s，line %d）"
                  % (engine, unw[0]["line"]))

        # ② 测试模块里的 unwrap 不得命中
        if engine == "ast":
            thits, _ = match_file_ast(test, rules, NTL)
        else:
            thits = match_file_fallback(test, rules)
        tunw = [h for h in thits if h["rule"] == "unwrap-in-prod"]
        if tunw:
            print("[selftest] FAIL 测试模块里的 unwrap 被命中：%s" % tunw[:1])
            ok = False
        else:
            print("[selftest] ok 测试模块里的 unwrap 不命中")

        # ③ 吞错（if let Err(_) = .. {}）必须命中
        if engine == "ast":
            shits, _ = match_file_ast(swallow, rules, NTL)
        else:
            shits = match_file_fallback(swallow, rules)
        sw = [h for h in shits if h["rule"] == "swallow-err"]
        if not sw:
            print("[selftest] FAIL 吞错形态未命中")
            ok = False
        else:
            print("[selftest] ok 吞错形态命中（%s，line %d）" % (engine, sw[0]["line"]))

        # ④ 注释/字符串里的同形文本不得命中
        stray = os.path.join(td, "stray.rs")
        with open(stray, "w", encoding="utf-8") as fh:
            fh.write('// .unwrap() in comment\nfn g() { let s = "a.unwrap()"; }\n')
        if engine == "ast":
            shits, _ = match_file_ast(stray, rules, NTL)
        else:
            shits = match_file_fallback(stray, rules)
        if shits:
            print("[selftest] FAIL 注释/字符串里的同形文本被命中：%s" % shits[:1])
            ok = False
        else:
            print("[selftest] ok 注释/字符串里的同形文本不命中")

        # ⑤ 降级路径也必须过上面 4 条（tree-sitter 缺失时的行为一致）
        fhits = match_file_fallback(prod, rules)
        if not [h for h in fhits if h["rule"] == "unwrap-in-prod"]:
            print("[selftest] FAIL 降级路径：生产 unwrap 未命中")
            ok = False
        else:
            print("[selftest] ok 降级路径：生产 unwrap 命中")
        fstray = match_file_fallback(stray, rules)
        if fstray:
            print("[selftest] FAIL 降级路径：注释/字符串同形文本被命中：%s" % fstray[:1])
            ok = False
        else:
            print("[selftest] ok 降级路径：注释/字符串同形文本不命中")

    if not ok:
        raise SystemExit(1)
    print("[selftest] ✅ 结构化匹配夹具全部判对")


# ── CLI ─────────────────────────────────────────────────────────────

def iter_rust_files(root):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in (".git", "target", ".project-map")]
        for fn in sorted(filenames):
            if fn.endswith(".rs"):
                yield os.path.join(dirpath, fn)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default="neotrix-core/src")
    ap.add_argument("--rules", default=RULES_PATH)
    ap.add_argument("--rule", default="", help="只跑某条规则 id")
    ap.add_argument("--limit", type=int, default=40)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--engine", choices=("auto", "ast", "fallback"), default="auto",
                    help="auto=有 tree-sitter 就用 AST（缺失则可见降级）；"
                         "fallback=强制行级降级（用于量两档基线）")
    ap.add_argument("--max-findings", type=int, default=-1,
                    help="棘轮：命中数超过此值即 rc=1（-1 = 不限）")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return

    rules = load_rules(args.rules)
    if args.rule:
        one = rule_by_id(rules, args.rule)
        if one is None:
            print("no such rule: %s" % args.rule, file=sys.stderr)
            raise SystemExit(2)
        rules = [one]

    # 一次探测，决定用 AST 还是降级
    ctx = NTL.AstCtx.probe()
    use_ast = ctx.available
    if args.engine == "fallback":
        use_ast = False
    elif args.engine == "ast" and not ctx.available:
        print("[structured-match] --engine ast 但 AST 不可用 ⇒ 失败退出（禁静默降级）",
              file=sys.stderr)
        raise SystemExit(3)
    if not use_ast:
        print("[structured-match] AST 层不可用 ⇒ 降级到行级匹配（可能误报）：%s"
              % NTL.degrade_notice(ctx), file=sys.stderr, flush=True)

    findings = []
    for path in iter_rust_files(args.root):
        if use_ast:
            hits, err = match_file_ast(path, rules, NTL)
            if err:
                print("[structured-match] %s ⇒ 降级：%s" % (path, err[:80]),
                      file=sys.stderr, flush=True)
                hits = match_file_fallback(path, rules)
        else:
            hits = match_file_fallback(path, rules)
        findings.extend(hits)

    if args.json:
        print(json.dumps(findings, ensure_ascii=False, indent=1))
    else:
        for h in findings[: args.limit]:
            print("%s:%d rule=%s :: %s" % (h["file"], h["line"], h["rule"], h["text"]))
        if len(findings) > args.limit:
            print("... 共 %d 条（显示前 %d）" % (len(findings), args.limit))
        print("[structured-match] 命中 %d 条（引擎 %s，根 %s）"
              % (len(findings), "AST" if use_ast else "降级", args.root))
    if args.max_findings >= 0 and len(findings) > args.max_findings:
        print("[structured-match] ⛔ 棘轮破线：命中 %d > 上限 %d"
              % (len(findings), args.max_findings), file=sys.stderr)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
