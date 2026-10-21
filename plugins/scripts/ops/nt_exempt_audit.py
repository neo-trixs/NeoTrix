#!/usr/bin/env python3
"""豁免集审计 —— 别的门登记的「豁免 / 基线 / 正典」条目是否仍然有效。

## 为什么需要

2026-10-21 域轴收敛时踩到**门失效的第四种机制**：判定逻辑没写错，而是
判定所依赖的**豁免集没跟着收缩** —— 某个文件已经改成 `pub use` 转发，
却还挂在 `CANONICAL_DOMAINS` 里，于是有人在那里重新加回 `pub enum Domain`
时门静默放过（报 PASS 却结构上不可能失败）。

这类隐患是系统性的：凡带 baseline / known-list / canonical-set 的门都可能中。
本门只做一件事：**逐个豁免条目问一句「它还算数吗」**，不算数的报 STALE。

## 判据

| 种类 | 条目形态 | 还算数的条件 |
|---|---|---|
| `path` | 行内出现仓库相对路径 | 该路径存在 |
| `path+marker` | 同上（来自门脚本里的正典集） | 路径存在 **且** 文件里仍含该族的定义标记 |
| `not-auditable` | 纯数字 / 符号名 / 其它格式 | 不判（**显式列出**，不假装审计过） |

⛔ 不认识的格式一律 `not-auditable` 并打印清单 —— 宁可少判，不做猜测。

## 两种模式

- 默认：报 STALE 但 **exit 0**（被审的基线属别的门，本门不替它们判红）
- `--strict`：有 STALE 即 **exit 1**（可作为门使用）

## 用法

```sh
python3 plugins/scripts/ops/nt_exempt_audit.py             # 审计报告
python3 plugins/scripts/ops/nt_exempt_audit.py --strict    # 有 STALE 即红
python3 plugins/scripts/ops/nt_exempt_audit.py --json
python3 plugins/scripts/ops/nt_exempt_audit.py --selftest  # 死/活两态自证
```

退出码：0=无 STALE（或默认模式下有 STALE）；1=`--strict` 且有 STALE；2=用法/输入错。
"""

import argparse
import ast
import io
import json
import os
import re
import sys

# ── 被审对象登记 ────────────────────────────────────────────────────────
# kind: path = 只判路径存在；number = 纯计数文件（不可审计）
BASELINE_FILES = (
    ("plugins/scripts/artifact-chain-baseline.txt", "path", "链路产物清单"),
    ("plugins/scripts/decor-noise-baseline.txt", "path", "装饰符号存量（<路径>\\t<处数>）"),
    ("plugins/scripts/doc-drift-baseline.txt", "inverted",
     "死链账本：**路径不存在才是预期**，判据与 path 相反，本门不判"),
    ("plugins/scripts/doc-drift-module-docs-baseline.txt", "path", "模块文档漂移"),
    ("plugins/scripts/ext-wiring-baseline.txt", "path", "spec 接线（<路径>::<符号>）"),
    ("plugins/scripts/fake-signal-baseline.txt", "path", "假信号"),
    ("plugins/scripts/fmt-drift-baseline.txt", "path", "格式化漂移"),
    ("plugins/scripts/net-guard-baseline.txt", "path", "网络守卫"),
    ("plugins/scripts/neocode-readout-baseline.txt", "path", "只读面统计"),
    ("plugins/scripts/orphan-dir-baseline.txt", "path", "孤儿目录"),
    ("plugins/scripts/security-wiring-baseline.txt", "path", "安全接线（<KIND> <路径>）"),
    ("plugins/scripts/silent-failure-baseline.txt", "path", "静默失败（<路径>:<行>）"),
    ("plugins/scripts/truth-surface-baseline.txt", "path", "真值面（<KIND> <路径>）"),
    ("plugins/scripts/unwrap-baseline.txt", "path", "unwrap 存量"),
    ("plugins/scripts/shfmt-baseline.txt", "path", "shell 格式化"),
    ("plugins/scripts/dup-types-baseline.txt", "type",
     "重复类型（<类型名>\\t...）：判据＝该类型的**定义**是否还存在"),
    ("plugins/scripts/dead-flag-baseline.txt", "notauditable",
     "死开关（<开关> | <镜像>）：名字出现在定义处**不等于**开关还活着 ⇒ 需按该门自己的口径判"),
    ("plugins/scripts/naming-baseline.txt", "number", "命名违规计数"),
    ("plugins/scripts/markdownlint-baseline.txt", "number", "markdownlint 计数"),
    ("plugins/scripts/unwired-spec-baseline.txt", "number", "未接线 spec 计数"),
    ("plugins/scripts/drift-count-baseline.txt", "number", "漂移计数"),
    ("plugins/scripts/clippy-baseline.txt", "number", "clippy 计数"),
    ("plugins/scripts/layer-deps-baseline.txt", "number", "跨层依赖（已知不可改道项为空）"),
    ("plugins/scripts/skill-contract-baseline.txt", "number", "技能契约"),
    ("plugins/scripts/table-oracle-baseline.txt", "number", "表 oracle"),
    ("plugins/scripts/test-failures-baseline.txt", "number", "测试失败计数"),
)

# 门脚本里的「正典集」：集合名 → (所属脚本, 路径里应含的定义标记)
CANONICAL_SETS = (
    ("CANONICAL_DOMAINS", "plugins/scripts/ops/nt_domain_vocab.py", "pub enum Domain"),
    ("CANONICAL_LAYERS", "plugins/scripts/ops/nt_domain_vocab.py", "pub enum Layer"),
    ("CANONICAL_METAS", "plugins/scripts/ops/nt_domain_vocab.py", "pub struct CapabilityMeta"),
    ("KNOWN_DUPLICATE_SITES", "plugins/scripts/ops/nt_domain_vocab.py", None),
    ("LEGACY_MAP_SITES", "plugins/scripts/ops/nt_layer_vocab.py", None),
)

PATH_TOKEN = re.compile(
    r"(?<![\w/.-])((?:[A-Za-z0-9_.-]+/)*[A-Za-z0-9_.-]+"
    r"(?:\.(?:rs|md|json|tsx?|sh|py|toml|ya?ml|sql|css|html|txt))?)"
    r"(?=[:\s\t]|$)"
)
LINE_SUFFIX = re.compile(r":\d+$")


def top_dirs(root):
    """仓库顶层目录名（用来区分「路径」与「散文里的词」）。"""
    out = set()
    try:
        for name in os.listdir(root):
            if name.startswith("."):
                continue
            if os.path.isdir(os.path.join(root, name)):
                out.add(name)
    except OSError:
        pass
    return out


def extract_paths(line, tops):
    """从一行里抽出「以真实顶层目录开头」的路径 token。"""
    out = []
    for m in PATH_TOKEN.finditer(line):
        tok = m.group(1)
        tok = LINE_SUFFIX.sub("", tok)
        first = tok.split("/")[0]
        if first in tops:
            out.append(tok)
    return out


def read_lines(path):
    try:
        with io.open(path, encoding="utf-8", errors="replace") as f:
            return f.read().splitlines()
    except OSError:
        return []


def audit_baselines(root):
    """返回 [(相对路径, 条目数, [(条目, 判定)])]，判定 in {ok, stale}。"""
    tops = top_dirs(root)
    out = []
    for rel, kind, _note in BASELINE_FILES:
        if kind != "path":
            continue
        rows = []
        for line in read_lines(os.path.join(root, rel)):
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            for tok in extract_paths(line, tops):
                ok = os.path.exists(os.path.join(root, tok))
                rows.append((tok, "ok" if ok else "stale"))
        out.append((rel, len(rows), rows))
    return out


def audit_canonical_sets(root):
    """返回 [(脚本, 集合, 条目, 判定, 说明)]。"""
    out = []
    for name, script, marker in CANONICAL_SETS:
        p = os.path.join(root, script)
        if not os.path.exists(p):
            # 门脚本不存在 = 集合也不存在，没有「失效条目」可言
            # （fixture 根 / 精简检出都会是这样）⇒ 跳过，不假红。
            out.append((script, name, "-", "skip", "门脚本不存在"))
            continue
        try:
            tree = ast.parse(io.open(p, encoding="utf-8").read())
        except SyntaxError as e:
            out.append((script, name, "-", "stale", "脚本语法错误：%s" % e))
            continue
        found = None
        for node in tree.body:
            if not isinstance(node, ast.Assign):
                continue
            names = [t.id for t in node.targets if isinstance(t, ast.Name)]
            if name in names:
                try:
                    found = ast.literal_eval(node.value)
                except (ValueError, SyntaxError):
                    found = None
                break
        if not isinstance(found, (set, frozenset, list, tuple)):
            out.append((script, name, "-", "skip", "集合不存在或不可字面求值"))
            continue
        for entry in sorted(found):
            if not isinstance(entry, str):
                out.append((script, name, repr(entry), "skip", "非字符串条目"))
                continue
            full = os.path.join(root, entry)
            if not os.path.exists(full):
                out.append((script, name, entry, "stale", "路径不存在"))
                continue
            if marker:
                body = io.open(full, encoding="utf-8", errors="replace").read()
                if marker not in body:
                    out.append((script, name, entry, "stale",
                                "不再含定义标记 `%s`（该处已变成转发？）" % marker))
                    continue
            out.append((script, name, entry, "ok", ""))
    return out


SCAN_EXT = (".rs", ".py", ".sh")
SKIP_DIRS = {"target", ".git", ".worktrees", "node_modules", ".backup", "models",
             "dist", "_superseded", ".cache", ".project-map", "vendor"}
# 「类型定义名」：struct/enum/trait/type/union 之后的名字 ＋ use 路径里的末段
TYPE_DEF_RE = re.compile(r"\b(?:struct|enum|trait|type|union)\s+([A-Za-z_][A-Za-z0-9_]*)")
USE_RE = re.compile(r"\buse\s+[^;]*?\b([A-Za-z_][A-Za-z0-9_]*)\s*(?:;|\{)")


def build_type_index(root):
    """扫全仓，建「类型名」索引（定义处 ＋ use 路径末段）。

    用途：重复类型基线判「还算不算数」—— 该类型的**定义**已在仓里消失
    ⇒ 豁免可以撤了（STALE）。

    刻意**不**用「名字作为子串出现过」当判据：那会把
    `PersistedStateSnapshot` 误当成 `PersistedState` 还在（实测踩过）。
    """
    names = set()
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames
                       if d not in SKIP_DIRS and not d.startswith(".")]
        for fname in filenames:
            if not fname.endswith(SCAN_EXT):
                continue
            full = os.path.join(dirpath, fname)
            try:
                with io.open(full, encoding="utf-8", errors="replace") as f:
                    text = f.read()
            except OSError:
                continue
            names.update(TYPE_DEF_RE.findall(text))
            names.update(USE_RE.findall(text))
    return names


def audit_types(root):
    """重复类型基线：该类型的定义是否还存在。返回 [(文件, 符号, 判定)]。"""
    index = build_type_index(root)
    out = []
    for rel, kind, _note in BASELINE_FILES:
        if kind != "type":
            continue
        for line in read_lines(os.path.join(root, rel)):
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            sym = re.split(r"[\t|]", line)[0].strip()
            if not re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", sym):
                out.append((rel, sym, "skip"))
                continue
            out.append((rel, sym, "ok" if sym in index else "stale"))
    return out


def run(root):
    """汇总三类审计，返回报告 dict。"""
    base = audit_baselines(root)
    canon = audit_canonical_sets(root)
    symbols = audit_types(root)

    stale = []
    for rel, _n, rows in base:
        for tok, verdict in rows:
            if verdict == "stale":
                stale.append({"source": rel, "entry": tok, "why": "路径不存在"})
    for script, name, entry, verdict, why in canon:
        if verdict == "stale":
            stale.append({"source": "%s:%s" % (script, name), "entry": entry, "why": why})
    for rel, sym, verdict in symbols:
        if verdict == "stale":
            stale.append({"source": rel, "entry": sym,
                          "why": "该类型的定义已不在仓里（豁免可撤）"})

    audited_paths = sum(len(rows) for _r, _n, rows in base)
    audited_canon = sum(1 for r in canon if r[3] in ("ok", "stale"))
    audited_symbols = sum(1 for s in symbols if s[2] in ("ok", "stale"))
    skipped = [{"file": rel, "kind": kind, "why": note}
               for rel, kind, note in BASELINE_FILES if kind not in ("path", "type")]
    return {
        "baseline_files": len(BASELINE_FILES),
        "audited_path_entries": audited_paths,
        "audited_canonical_entries": audited_canon,
        "audited_symbol_entries": audited_symbols,
        "not_auditable": skipped,
        "skipped_symbols": [s for s in symbols if s[2] == "skip"],
        "stale": stale,
    }


def _selftest():
    """死态必须判红，活态必须判绿（合成夹具，不碰真仓库）。"""
    tmp = os.path.join(os.environ.get("TMPDIR", "/tmp"), "nt_exempt_audit_selftest")
    os.makedirs(os.path.join(tmp, "plugins", "scripts", "ops"), exist_ok=True)
    os.makedirs(os.path.join(tmp, "crates", "demo", "src"), exist_ok=True)

    # 活夹具：一个存在的文件
    live = os.path.join(tmp, "crates", "demo", "src", "live.rs")
    io.open(live, "w", encoding="utf-8").write("pub enum Domain { A }\n")

    # 基线：一条活、一条死（死 = 路径不存在）
    io.open(os.path.join(tmp, "plugins/scripts/decor-noise-baseline.txt"),
            "w", encoding="utf-8").write(
        "# 注释\n"
        "crates/demo/src/live.rs\t2\t待清理\n"
        "crates/demo/src/ghost.rs\t1\t已删除的文件\n")
    # 纯数字基线：必须被判为不可审计，而不是假 STALE
    io.open(os.path.join(tmp, "plugins/scripts/naming-baseline.txt"),
            "w", encoding="utf-8").write("1530\n")

    # 正典集：一条路径存在且含标记；一条路径存在但标记已消失（典型「已变转发」）
    io.open(os.path.join(tmp, "crates/demo/src/forwarder.rs"),
            "w", encoding="utf-8").write("pub use other::Domain;\n")
    io.open(os.path.join(tmp, "plugins/scripts/ops/nt_domain_vocab.py"),
            "w", encoding="utf-8").write(
        "CANONICAL_DOMAINS = {\n"
        "    'crates/demo/src/live.rs',\n"
        "    'crates/demo/src/forwarder.rs',\n"
        "    'crates/demo/src/vanished.rs',\n"
        "}\n"
        "KNOWN_DUPLICATE_SITES = set()\n")

    rep = run(tmp)
    stale_entries = {(s["source"], s["entry"]) for s in rep["stale"]}

    assert ("plugins/scripts/decor-noise-baseline.txt",
            "crates/demo/src/ghost.rs") in stale_entries, stale_entries
    assert ("plugins/scripts/decor-noise-baseline.txt",
            "crates/demo/src/live.rs") not in stale_entries, stale_entries
    assert ("plugins/scripts/ops/nt_domain_vocab.py:CANONICAL_DOMAINS",
            "crates/demo/src/forwarder.rs") in stale_entries, stale_entries
    assert ("plugins/scripts/ops/nt_domain_vocab.py:CANONICAL_DOMAINS",
            "crates/demo/src/vanished.rs") in stale_entries, stale_entries
    assert ("plugins/scripts/ops/nt_domain_vocab.py:CANONICAL_DOMAINS",
            "crates/demo/src/live.rs") not in stale_entries, stale_entries
    assert rep["audited_path_entries"] == 2, rep["audited_path_entries"]
    assert any(x["file"].endswith("naming-baseline.txt")
               for x in rep["not_auditable"]), rep["not_auditable"]

    # 判据没生效时必须非 0（空根 ⇒ 无可判条目 ⇒ 不许报绿）
    empty_root = os.path.join(os.environ.get("TMPDIR", "/tmp"),
                              "nt_exempt_audit_selftest_empty")
    os.makedirs(empty_root, exist_ok=True)
    rc = main(["--root", empty_root, "--strict"])
    assert rc == 2, "空根应返回 2（判据未生效），实得 %r" % rc
    print("selftest ok: nt_exempt_audit（活 2 绿 / 死 3 红 / 数字基线不误判 / 空根不报绿）")


def main(argv=None):
    ap = argparse.ArgumentParser(add_help=True)
    ap.add_argument("--root", default=".", help="仓库根（默认当前目录）")
    ap.add_argument("--strict", action="store_true", help="有 STALE 即 exit 1")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--selftest", action="store_true", help="死/活两态自证")
    args = ap.parse_args(argv)

    if args.selftest:
        _selftest()
        return 0

    root = os.path.abspath(args.root)
    rep = run(root)

    if rep["audited_path_entries"] == 0:
        # 判据没生效（根目录不对 / 基线格式变了 / 基线被搬走）⇒ 不许报绿
        print("[exempt-audit] ERROR: 没有可判的路径条目 ⇒ 判据未生效"
              "（--root 指错？基线格式变了？）", file=sys.stderr)
        return 2

    if args.json:
        print(json.dumps(rep, ensure_ascii=False, indent=2))
    else:
        print("[exempt-audit] 基线文件 %d 个：可判路径条目 %d，可判正典条目 %d，可判符号条目 %d"
              % (rep["baseline_files"], rep["audited_path_entries"],
                 rep["audited_canonical_entries"], rep["audited_symbol_entries"]))
        print("[exempt-audit] 不可审计 %d 个（格式或语义不适用）："
              % len(rep["not_auditable"]))
        for s in rep["not_auditable"]:
            print("  %-38s %s" % (os.path.basename(s["file"]), s["why"]))
        if rep.get("skipped_symbols"):
            print("[exempt-audit] 符号条目里 %d 条无法判定（格式不是标识符）"
                  % len(rep["skipped_symbols"]))
        if not rep["stale"]:
            print("[exempt-audit] PASS —— 没有失效的豁免条目")
        else:
            print("[exempt-audit] STALE %d 条（豁免仍挂着，但它指向的东西已经不算数）："
                  % len(rep["stale"]))
            for s in rep["stale"][:30]:
                print("  %s  <-  %s  (%s)" % (s["entry"], s["source"], s["why"]))
            if len(rep["stale"]) > 30:
                print("  ... 另有 %d 条" % (len(rep["stale"]) - 30))
            if not args.strict:
                print("[exempt-audit] 默认模式：报告但不判红（加 --strict 判红）")
    if args.strict and rep["stale"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
