#!/usr/bin/env python3
"""nt_zero_consumer_audit.py — 「已建成未接线」零消费者巡检（只读）。

## 为什么需要它

2026-10-21 批次 22 实测：`multi_agent/{aggregation,crew,delegation,graph_orch,role}`
五个模块的**跨文件消费者为 0** ⇒ 整块多 agent 能力是**已建成未接线**；
`nt_code_graph.rs` 曾同类零消费者、后来被删（**无门** ⇒ 同类问题会再长）。

仓内已有同类纪律（`plugins/skills/external-absorption/SKILL.md`）：
「**无消费者不硬接**」，以及 2026-10-12「已建成 ≠ 已接线」。
本脚本把那条纪律变成**可复跑的清单**：列出**定义在公开接口上、却在模块外零引用**的条目。

## 判据（口径必须写死，否则会误报）

条目分**两档**（2026-10-21 实测修正：初版只看「跨文件引用」，
把**自家文件内被调用**的 `pub fn` 也判成零消费者 ⇒ 假阳性）：

| 档 | 判据 | 含义 |
|---|---|---|
| `dead` | `refs_total == 0`（除定义行外**全仓**零引用） | 真死：连自家文件都没人用 |
| `file_local` | `refs_total > 0` 且 `refs_outside == 0` | 只在自家文件里被用 ⇒ **模块级零消费者**（2026-10-12 教训里的那档：`KVCacheOptimizer` 自身文件外零调用） |

其余口径：
- 计数**排除整行注释**（`//`、`///`、`/*`、`*` 开头）；字符串字面量里的同名文本
  仍可能造成**漏报**（方向保守）。
- 同名不同项（不同模块的同名 `pub fn new`）**会被聚合** ⇒ 本清单是**候选**
  而非判决，须人工开码确认。

## 用法

```sh
python3 plugins/scripts/ops/nt_zero_consumer_audit.py            # 巡检（默认只看 neotrix-core）
python3 plugins/scripts/ops/nt_zero_consumer_audit.py --root crates # 换根
python3 plugins/scripts/ops/nt_zero_consumer_audit.py --json
python3 plugins/scripts/ops/nt_zero_consumer_audit.py --selftest # 合成夹具自测
```

## 自测（门必须先证明自己会失败）

`--selftest` 覆盖**活/死两态**：定义了却无人引用的 `pub fn` 必须被列出；
被另一文件引用的同名 `pub fn` 必须**不**被列出。
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

DEF_RE = re.compile(
    r"^\s*pub\s+(?:async\s+)?(?:fn|struct|enum|const|type|trait)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
COMMENT_RE = re.compile(r"^\s*(//|/\*|\*)")


def iter_rust_files(root: Path) -> list[Path]:
    out = []
    for p in root.rglob("*.rs"):
        if "target" in p.parts:
            continue
        out.append(p)
    return out


def defs_in_file(path: Path) -> list[tuple[str, int, str]]:
    """返回 [(名字, 定义行号, 该行原文)]（行号从 0 起）。"""
    names: list[tuple[str, int, str]] = []
    try:
        for idx, line in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines()):
            if COMMENT_RE.match(line):
                continue
            m = DEF_RE.match(line)
            if m:
                names.append((m.group(1), idx, line))
    except OSError:
        return []
    return names


TOKEN_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


def audit(root: Path) -> list[dict]:
    """单遍倒排索引：先收全部定义名，再扫一遍源码累计引用计数。

    ⛔ 不用「每个定义扫一遍全仓」的朴素写法（O(defs × files) ⇒ 4000 文件
    要跑十几分钟，工具本身就成了垃圾）。这里一遍扫源文件、按 token 计数。
    """
    files = iter_rust_files(root)
    # ① 收集定义：(文件, 行号, 名字)
    defs: list[tuple[Path, int, str, str]] = []
    name_set: set[str] = set()
    for f in files:
        for name, line, text in defs_in_file(f):
            defs.append((f, line, name, text))
            name_set.add(name)
    if not name_set:
        return []
    # ② 单遍扫源码累计 token 出现次数（按文件）
    per_file: dict[Path, dict[str, int]] = {f: {} for f in files}
    for f in files:
        try:
            lines = f.read_text(encoding="utf-8", errors="replace").splitlines()
        except OSError:
            continue
        counter = per_file[f]
        for line in lines:
            if COMMENT_RE.match(line):
                continue
            for tok in TOKEN_RE.findall(line):
                if tok in name_set:
                    counter[tok] = counter.get(tok, 0) + 1
    # ③ 逐定义扣掉「定义行本身」那一次，再判两档
    out = []
    totals: dict[str, int] = {}
    for cc in per_file.values():
        for name, cnt in cc.items():
            totals[name] = totals.get(name, 0) + cnt
    for f, _def_line, name, def_text in defs:
        # 只扣掉**自身定义行上**自身名字的出现次数
        # （⛔ 不可跳过整条定义行：同一行上可能还引用着别的条目）
        self_occ = len([t for t in TOKEN_RE.findall(def_text) if t == name])
        total = totals.get(name, 0) - self_occ
        outside = sum(cnt for g, cc in per_file.items() if g != f for cnt in [cc.get(name, 0)])
        if total == 0:
            kind = "dead"
        elif outside == 0:
            kind = "file_local"
        else:
            continue
        out.append({
            "file": str(f.relative_to(REPO)) if f.is_relative_to(REPO) else str(f),
            "name": name,
            "kind": kind,
            "refs_total": total,
        })
    return out


def selftest() -> None:
    import tempfile

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        (tmp / "a.rs").write_text(
            "pub fn orphan_fn() {}\npub struct OrphanStruct;\n// pub fn commented_out() {}\n",
            encoding="utf-8",
        )
        (tmp / "b.rs").write_text(
            "pub fn used_fn() {}\npub fn caller() { used_fn(); }\n"
            "pub fn file_local_fn() {}\npub fn local_caller() { file_local_fn(); }\n",
            encoding="utf-8",
        )
        (tmp / "c.rs").write_text("fn main() { caller(); }\n", encoding="utf-8")

        global REPO
        original = REPO
        try:
            REPO = tmp
            findings = audit(tmp)
            names = {(f["file"], f["name"]) for f in findings}
        finally:
            REPO = original

        kinds = {(f["name"], f["kind"]) for f in findings}
        # ① 真死：定义后全仓无人引用
        assert ("orphan_fn", "dead") in kinds, "定义却无人引用的 pub fn 必须判为 dead"
        # ② 文件内自用：只在自家文件被调用 ⇒ 跨文件零消费者（file_local 档）
        assert ("used_fn", "file_local") in kinds, "只在自家文件被引用的 pub fn 属 file_local"
        assert ("file_local_fn", "file_local") in kinds, "文件内自用必须进 file_local 档"
        # ③ 被别的文件引用 ⇒ 完全不判
        assert not any(n == "caller" for n, _ in kinds), "被别处引用的 pub fn 不得判为零消费者"
        # ④ 注释里的 pub 不算定义
        assert not any(n == "commented_out" for n, _ in kinds), "注释里的 pub 不得被计为定义"
    print("[zero-consumer-audit] selftest ok: 孤儿判 dead / 被引用者不判 / 注释不计 / 文件内自用判 file_local")


def main() -> int:
    ap = argparse.ArgumentParser(description="零消费者巡检（只读）")
    ap.add_argument("--root", default="neotrix-core/src", help="扫描根（相对仓根）")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return 0

    root = REPO / args.root
    if not root.is_dir():
        print(f"[zero-consumer-audit] 根不存在：{root}", file=sys.stderr)
        return 2
    findings = audit(root)
    if args.json:
        print(json.dumps({"root": args.root, "count": len(findings), "findings": findings}, ensure_ascii=False, indent=1))
    else:
        by_file: dict[str, list[str]] = {}
        for f in findings:
            by_file.setdefault(f["file"], []).append(f"{f['name']}[{f['kind']}]")
        dead = len([f for f in findings if f["kind"] == "dead"])
        print(f"[zero-consumer-audit] 根：{args.root}｜零消费者条目：{len(findings)}（真死 {dead} / 文件内自用 {len(findings) - dead}，涉及 {len(by_file)} 个文件）")
        for file in sorted(by_file, key=lambda k: -len(by_file[k]))[:25]:
            names = by_file[file]
            print(f"  {file}  ({len(names)})  {', '.join(names[:8])}{' …' if len(names) > 8 else ''}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
