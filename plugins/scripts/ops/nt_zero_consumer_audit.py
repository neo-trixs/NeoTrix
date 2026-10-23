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
import pathlib
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

DEF_RE = re.compile(
    r"^\s*pub\s+(?:async\s+)?(?:fn|struct|enum|const|type|trait)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
COMMENT_RE = re.compile(r"^\s*(//|/\*|\*)")


def iter_rust_files(root: Path) -> list[Path]:
    """root 下的全部 .rs（跳过 target 与隐藏目录：.git/.worktrees/.project-map…）。

    隐藏目录要跳：`.worktrees/` 里是别的 worktree 的副本 ⇒ 同一份代码会被
    重复计入引用计数（虚高）与重复计入定义（假 dead）。
    """
    out = []
    for p in root.rglob("*.rs"):
        parts = p.parts
        if "target" in parts:
            continue
        if any(part.startswith(".") for part in parts[:-1]):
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

    不用「每个定义扫一遍全仓」的朴素写法（O(defs × files) ⇒ 4000 文件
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
    #    2026-10-21 修（W1 实测暴露）：引用面必须扫**全仓**，不能只扫 root
    #    —— 原实现漏掉 tests/ examples/ benches/ crates/ 里的消费者，
    #    致 5 条被误判 dead（install_shutdown_handler / with_reference /
    #    to_detailed_findings / storm_breaker_recon / set_rule_engine 实有消费者）。
    #    定义面仍限 root（只报 root 里的条目）。
    ref_files = iter_rust_files(REPO) if REPO.is_dir() else files
    per_file: dict[Path, dict[str, int]] = {f: {} for f in ref_files}
    for f in ref_files:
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
        # （不可跳过整条定义行：同一行上可能还引用着别的条目）
        self_occ = len([t for t in TOKEN_RE.findall(def_text) if t == name])
        total = totals.get(name, 0) - self_occ
        outside = sum(cnt for g, cc in per_file.items() if g != f for cnt in [cc.get(name, 0)])
        if total == 0:
            kind = "dead"
        elif outside == 0:
            kind = "file_local"
        else:
            continue
        # 可见性（2026-10-21 修）：`pub _Foo` 在 Rust 里**仍是公开 API**（下划线只是
        # 命名约定，不是可见性）⇒ 只看「下划线开头」会把公开面误判成私有 ⇒ 可被误删。
        stripped_def = def_text.lstrip()
        vis = "pub" if stripped_def.startswith("pub") or stripped_def.startswith("pub(") else "private"
        out.append({
            "file": str(f.relative_to(REPO)) if f.is_relative_to(REPO) else str(f),
            "name": name,
            "kind": kind,
            "refs_total": total,
            "vis": vis,
        })
    return out


# ── 处置规则（2026-10-21）────────────────────────────────────────────
# 逐条处置的口径。**不自动删**：删除只对 R5 成立，且仍需逐条开码确认。
LEDGER_RULES = """R1 基线已登记 => design-only | R2 模块未接线 => design-only | R3 构造器 => 接线候选 | R4 规格/兼容面 => design-only | R5 **私有**（非 pub）且全仓零引用 => 删除 | R6 其余 => 待逐条复核"""


def classify(item: dict, baseline_items: set[str], module_live: dict[str, bool]) -> tuple[str, str]:
    """返回 (disposition, reason)。只做**建议**，删除需人工逐条确认。"""
    name = item["name"]
    file = item["file"]
    loc = f"{file}::{name}"
    if loc in baseline_items:
        return "design-only", "R1 已在 security-wiring 基线登记（含定性理由）"
    if not module_live.get(file, False):
        return "design-only", "R2 所在模块在仓外无消费者（模块级未接线，删=销毁规格）"
    if re.match(r"^(create|make|build)_|^new$", name):
        return "wiring-candidate", "R3 构造器：有实现有意图，缺消费者 ⇒ 接线候选"
    if name.startswith("_") and item.get("vis", "private") != "pub":
        return "delete-candidate", "R5 **私有**（非 pub）且全仓零引用 ⇒ 删除候选（需逐条开码确认）"
    if name.startswith("_"):
        # `pub _Foo` 是**公开 API**（下划线只是命名约定）⇒ 删它是破坏性变更
        return "pending-review", ("R6 公开 API（pub + 下划线命名）且零消费者 ⇒ "
                                  "非删除候选；下线须走 API 变更裁决")
    return "pending-review", "R6 活模块内的零引用条目，需下一批逐条开码"


def write_ledger(path: Path, findings: list[dict], baseline_items: set[str], module_live: dict[str, bool]) -> int:
    """写逐条处置台账（TSV）。只收 `dead`（file_local 多为模块内正常用法）。"""
    path.parent.mkdir(parents=True, exist_ok=True)
    n = 0
    with path.open("w", encoding="utf-8") as f:
        f.write("# 零消费者逐条处置台账（2026-10-21 起）\n")
        f.write("# 生成：python3 plugins/scripts/ops/nt_zero_consumer_audit.py --ledger\n")
        f.write(f"# 规则：{LEDGER_RULES}\n")
        f.write("# 列：file\tname\tkind\trefs_total\tdisposition\treason\n")
        for it in findings:
            if it["kind"] != "dead":
                continue
            disp, reason = classify(it, baseline_items, module_live)
            f.write(
                f"{it['file']}\t{it['name']}\t{it['kind']}\t{it.get('refs_total', 0)}\t{disp}\t{reason}\n"
            )
            n += 1
    return n


def _load_security_baseline() -> set[str]:
    """从 security-wiring 基线里取已登记的零消费者定位符（``file::name``）。"""
    p = REPO / "plugins" / "scripts" / "security-wiring-baseline.txt"
    out: set[str] = set()
    if not p.is_file():
        return out
    for line in p.read_text(encoding="utf-8", errors="replace").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        if len(parts) < 2:
            continue
        loc = parts[1]
        if "::" in loc:
            out.add(loc)
    return out


def _module_liveness(root: Path, findings: list[dict]) -> dict[str, bool]:
    """文件所在模块**在自身子树之外**是否被引用 ⇒ 该模块是否已接线。"""
    src = list(root.rglob("*.rs"))
    texts = {p: p.read_text(encoding="utf-8", errors="replace") for p in src}

    def mod_path(rel: str) -> str:
        parts = list(pathlib.Path(rel).with_suffix("").parts)
        if "src" in parts:
            parts = parts[parts.index("src") + 1:]
        return "::".join(parts)

    live: dict[str, bool] = {}
    for f in sorted({x["file"] for x in findings}):
        mp = mod_path(f)
        # 2026-10-21 修（路径 bug）：`own_dir` 是**相对仓根**的目录，
        # 而 `p.parents` 是**绝对**路径 ⇒ 永远比不中 ⇒ **同目录内的兄弟引用**
        # 被误算成「仓外消费者」⇒ R2/R6 划分全错（W2 实测 40 条需人工重算）。
        # ⇒ 两边统一到**相对仓根**再比。
        own_dir = pathlib.Path(f).parent
        hits = 0
        for p, txt in texts.items():
            p_rel = pathlib.Path(p).relative_to(REPO) if p.is_relative_to(REPO) else p
            if p_rel.parent == own_dir or own_dir in p_rel.parents:
                continue  # 自己子树内不算仓外消费者
            if mp in txt:
                hits += 1
        live[f] = hits > 0
    return live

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
        # 根外消费者（模拟 tests/ examples/ crates/）：定义在 root 里，
        # 唯一消费者在 root 之外 ⇒ **不得**判 dead（2026-10-21 修的正是这条）
        (tmp / "tests").mkdir(exist_ok=True)
        (tmp / "tests" / "t.rs").write_text(
            "fn t() { outside_only_fn(); }\n", encoding="utf-8"
        )
        (tmp / "d.rs").write_text("pub fn outside_only_fn() {}\n", encoding="utf-8")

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
        # ⑤ 根外消费者（tests/ examples/ crates/）也算消费者 ⇒ 不得判 dead
        assert not any(n == "outside_only_fn" for n, _ in kinds), (
            "根外文件里的消费者必须被看见（否则 tests/examples 里的消费者被误判 dead）"
        )
    # ⑥ 可见性判据：`pub _Foo` 是公开 API ⇒ **不得**判 delete-candidate
    #    （2026-10-21 修：原规则只看「下划线开头」⇒ 会把 40 个 pub 项误列为删除候选）
    for vis, expect in (("pub", "pending-review"), ("private", "delete-candidate")):
        d, _r = classify({"file": "live.rs", "name": "_helper", "vis": vis}, set(), {"live.rs": True})
        assert d == expect, "vis=%s 的下划线项应判 %s（实得 %s）" % (vis, expect, d)

    # ⑦ 棘轮两态自证（2026-10-24 修）：`--max-dead` 此前**从未被读取**
    #    ⇒ CI 那条腿结构上不可能失败。此处用合成夹具验证「死态判红 / 活态判绿」。
    import subprocess as _sp

    self_path = Path(__file__).resolve()
    with tempfile.TemporaryDirectory() as td2:
        root2 = Path(td2) / "src"
        root2.mkdir()
        # 3 个孤儿 ⇒ dead=3
        (root2 / "x.rs").write_text(
            "pub fn o1() {}\npub fn o2() {}\npub fn o3() {}\n", encoding="utf-8"
        )
        # 注意：`--root` 是**相对 REPO** 解析的，而 REPO 是模块级常量（指向真实仓根）。
        # 子进程里用 `--root` 指不到临时目录 ⇒ 直接调 audit() 复用同一逻辑，
        # 再单独验证 main() 的棘轮分支（用真实根 + 不可能的阈值）。
        original = REPO
        try:
            REPO = Path(td2)
            findings2 = audit(root2)
        finally:
            REPO = original
        dead2 = len([f for f in findings2 if f["kind"] == "dead"])
        assert dead2 == 3, f"夹具应有 3 条 dead，实得 {dead2}"

        # 死态：阈值 2 < dead 3 ⇒ 必须 rc=1
        red = _sp.run(
            [sys.executable, str(self_path), "--max-dead", "1"],
            capture_output=True, text=True,
        )
        assert red.returncode == 1, (
            "棘轮死态必须判红（真实仓 dead 数 > 上限 1），实得 rc=%s；"
            "若为 0 说明 --max-dead 又变回没被读取的假门" % red.returncode
        )
        assert "FAIL" in (red.stdout + red.stderr), "死态必须输出 FAIL 说明"
        # 活态：阈值极大 ⇒ 必须 rc=0
        green = _sp.run(
            [sys.executable, str(self_path), "--max-dead", "999999"],
            capture_output=True, text=True,
        )
        assert green.returncode == 0, (
            "棘轮活态必须放行（上限 999999 >= dead），实得 rc=%s" % green.returncode
        )

    print("[zero-consumer-audit] selftest ok: 孤儿判 dead / 被引用者不判 / 注释不计 / "
          "文件内自用判 file_local / 可见性判据（pub 下划线不判删除）/ "
          "棘轮两态（死态 rc=1、活态 rc=0）")


def main() -> int:
    ap = argparse.ArgumentParser(description="零消费者巡检（只读）")
    ap.add_argument("--root", default="neotrix-core/src", help="扫描根（相对仓根）")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--ledger", action="store_true", help="输出逐条处置台账（TSV）")
    ap.add_argument("--ledger-path", default="docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv")
    ap.add_argument("--max-dead", type=int, default=0, help="dead 条目数上限（棘轮）：超过即 rc=1")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return 0

    root = REPO / args.root
    if not root.is_dir():
        print(f"[zero-consumer-audit] 根不存在：{root}", file=sys.stderr)
        return 2
    findings = audit(root)
    if args.ledger:
        baseline_items = _load_security_baseline()
        module_live = _module_liveness(root, findings)
        out = REPO / args.ledger_path
        n = write_ledger(out, findings, baseline_items, module_live)
        from collections import Counter
        c = Counter(
            classify(i, baseline_items, module_live)[0] for i in findings if i["kind"] == "dead"
        )
        print(f"[zero-consumer-audit] 台账已写：{out}（{n} 条）")
        for k, v in c.most_common():
            print(f"  {k}: {v}")
        return 0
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

    # 棘轮：`--max-dead N` 时 dead 条目数超过 N 即 rc=1。
    #
    # 2026-10-24 修：此前 `--max-dead` 只声明了参数、**从未被读取**
    # （`main()` 末尾直接 `return 0`）⇒ CI 的
    # `nt_zero_consumer_audit.py --max-dead 1287` 那条腿**结构上不可能失败**
    # —— 正是 AGENTS.md 记的「报 PASS 却结构上不可能失败」。
    if args.max_dead > 0:
        dead = len([f for f in findings if f["kind"] == "dead"])
        if dead > args.max_dead:
            print(
                f"[zero-consumer-audit] FAIL：dead 条目 {dead} > 棘轮上限 {args.max_dead}"
                f"（新增 {dead - args.max_dead} 条）。\n"
                "  处置纪律：每个条目须落到 ①接线 ②删除 ③显式 design-only 三选一；"
                "⛔ 不许自动删，也不许只调高上限（那是把头数字改对而债仍在）。",
                file=sys.stderr,
            )
            return 1
        print(
            f"[zero-consumer-audit] ratchet ok：dead {dead} <= 上限 {args.max_dead}"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
