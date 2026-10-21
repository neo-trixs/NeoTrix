#!/usr/bin/env python3
"""文档指针门：仓内 Markdown 里指向的仓内文件路径必须真实存在。

为什么要有这道门
----------------
2026-10-21 实测：`docs/architecture/` 重构为 22 个主题子目录后，**所有引用方没跟着改**
⇒ 仓里一次出现 **24 处失效指针**（分布在 15 个源文档，含 AGENTS.md / README.md /
RUST-STANDARDS.md 这些「每个 agent 的第一阅读路径」）。手工修完还会再漂 ⇒ 必须机检。

判据
----
1. 扫 tracked 的 `*.md`（含 docs/、根目录正典文档）；
2. 抓出**形如仓内路径**的引用：`docs/...`、`plugins/...`、`neotrix-core/...`、`crates/...`、
   `scripts/...`，以及反引号包裹的 `*.md` / `*.py` / `*.sh` 裸文件名；
3. 逐条判「文件是否真实存在」；
4. **只报**（默认 rc=0 打印差集）⇒ `--strict` 才判红。

为什么默认不阻断
----------------
仓内现存大量**故意引用旧路径**的说明性文字（AGENTS.md 的「已被取代」小节把旧路径当历史说明
引用；废止索引按设计记录被取代文档的旧位置）⇒ 直接阻断会把「有意引用」判成缺陷。
⇒ 本门**区分两类**：
- `hard`：路径看起来是**活指针**（出现在「正典/去哪读」类小节、且带行号锚点或表格列）⇒ `--strict` 判红；
- `soft`：出现在散文/历史说明里 ⇒ 只报，不阻断。
判定口径：路径所在行同时含「已取代/已废止/旧指针/勘误/历史」等词 ⇒ 归 soft；否则 hard。

用法
----
    python3 plugins/scripts/ops/nt_doc_pointer_gate.py            # 只报（rc=0）
    python3 plugins/scripts/ops/nt_doc_pointer_gate.py --strict   # hard 指针失效 ⇒ rc=1
    python3 plugins/scripts/ops/nt_doc_pointer_gate.py --selftest # 自证：会失败
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

# 扫描面：**正典/导航文档集**（每个 agent 的第一阅读路径）。
# ⛔ 为什么只扫这几份：全仓扫实测 2037 处失效路径（多为**计划文档里的历史设想**，
#   如 .neotrix/implementation-plan.md 指向重构前的 neotrix-core/src/unified/**）
#   ⇒ 全仓门 = 误报机器（仓内教训：门可宽门框必须实；自研判据首版不得采信）。
#   本门只盯「读了会照着走」的活指针面。
CANONICAL_DOCS = [
    "AGENTS.md",
    "README.md",
    "DOCUMENTATION-MAP.md",
    "RUST-STANDARDS.md",
    "CONTRIBUTING.md",
    "docs/architecture/misc/misc/README.md",
    "docs/sessions/README.md",
]

# 仓内路径前缀（只对这些前缀做存在性判断，避免把外部 URL 当路径）
PATH_PREFIXES = ("docs/", "plugins/", "neotrix-core/", "crates/", "scripts/", "config/", ".neotrix/")

# 反引号里的裸文件名（带扩展名）⇒ 也当仓内路径候选
BACKTICK_FILE_RE = re.compile(r"`([A-Za-z0-9_./-]+\.(?:md|py|sh|yml|yaml|toml|json|rs|ts|tsx))`")

# 行内出现这些词 ⇒ 该引用是「有意引用的历史/取代路径」⇒ 只报不阻断
SOFT_HINT_RE = re.compile(
    r"已取代|已废止|旧指针|勘误|历史|曾用|旧名|作废|已归档|取代者|前身|实证|误判|漏报|例如|反例"
)

# 明确不该判为路径的字样（URL、占位符、示例）
IGNORE_RE = re.compile(r"^(?:https?://|mailto:|<|\.{3}|$)")


def repo_files(root: Path) -> list:
    """tracked 的 Markdown 文件（用 git ls-files ⇒ 天然不含 gitignored 的草稿区）。"""
    try:
        res = subprocess.run(
            ["git", "ls-files", "*.md"],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=120,
        )
    except (OSError, subprocess.SubprocessError):
        return []
    return [ln for ln in res.stdout.splitlines() if ln.strip()]


def extract_candidates(text: str) -> list:
    """从一段文本里抓仓内路径候选（含出处行号）。"""
    out = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        if IGNORE_RE.search(line.strip()):
            continue
        # 反引号路径
        for m in BACKTICK_FILE_RE.finditer(line):
            out.append((lineno, m.group(1)))
        # 形如 docs/xxx.md 的路径（可能带行号锚点）
        for m in re.finditer(
            r"(?<![\w/.-])((?:docs|plugins|neotrix-core|crates|scripts|config|\.neotrix)/[\w./-]+\.(?:md|py|sh|yml|yaml|toml|json|rs|ts|tsx))",
            line,
        ):
            out.append((lineno, m.group(1)))
    return out


def classify_hard(line_text: str) -> bool:
    """活指针（hard）还是有意引用的历史/示例路径（soft）。

    两道信号：
    ① 行是引用块（以 `>` 开头）⇒ 引的是别人的话/历史 ⇒ soft；
    ② 行内含「已取代/实证/误判/漏报」等词 ⇒ 在讲历史或举例 ⇒ soft。
    """
    stripped = line_text.strip()
    if stripped.startswith(">"):
        return False
    return not SOFT_HINT_RE.search(line_text)


def scan(root: Path, files: list | None = None) -> dict:
    """扫描 ⇒ 返回 {hard: [...], soft: [...], scanned_files: n}。

    files 为 None 时扫**正典文档集**；显式传入时按给定清单扫（自证用，不依赖 git）。
    """
    hard, soft = [], []
    seen = set()
    scanned = 0
    files = files if files is not None else CANONICAL_DOCS
    for rel in files:
        path = root / rel
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        scanned += 1  # 只数**真读到**的份数（清单长度不等于扫到了 ⇒ 空根守卫靠这个数）
        lines = text.splitlines()
        for lineno, cand in extract_candidates(text):
            if not cand.startswith(PATH_PREFIXES):
                continue
            if (root / cand).exists():
                continue
            key = (rel, lineno, cand)
            if key in seen:
                continue
            seen.add(key)
            entry = {"file": rel, "line": lineno, "path": cand}
            if classify_hard(lines[lineno - 1] if lineno - 1 < len(lines) else ""):
                hard.append(entry)
            else:
                soft.append(entry)
    return {"hard": hard, "soft": soft, "scanned_files": scanned, "listed_files": len(files)}


def render(res: dict) -> str:
    lines = []
    lines.append(f"扫描面：正典/导航文档集（{res['scanned_files']} 份存在）")
    lines.append(f"活指针失效（hard）：{len(res['hard'])}")
    for e in res["hard"][:60]:
        lines.append(f"  {e['file']}:{e['line']}  {e['path']}")
    if len(res["hard"]) > 60:
        lines.append(f"  … 其余 {len(res['hard']) - 60} 条见 --json 输出")
    lines.append(f"有意引用的历史路径（soft，只报不阻断）：{len(res['soft'])}")
    return "\n".join(lines)


def selftest() -> int:
    """自证：合成夹具里，活指针失效必须被抓住、有意引用不得误判、存在路径不得误报。"""
    failures = []

    def check(name, cond, detail=""):
        if cond:
            print(f"  OK: {name}")
        else:
            failures.append(name)
            print(f"  FAIL: {name} {detail}")

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "docs").mkdir()
        (root / "docs" / "real.md").write_text("# 真实存在的文档\n", encoding="utf-8")
        (root / "a.md").write_text(
            "活指针：`docs/real.md`（存在）\n"
            "失效活指针：`docs/gone.md`\n"
            "历史说明：`docs/old.md`（已取代，下面只是历史说明）\n"
            "外部链接：`https://example.com/x.md`\n",
            encoding="utf-8",
        )
        res = scan(root, files=["a.md"])
        hard_paths = {(e["file"], e["path"]) for e in res["hard"]}
        soft_paths = {(e["file"], e["path"]) for e in res["soft"]}
        check("存在的路径不报", ("a.md", "docs/real.md") not in hard_paths)
        check("失效活指针被抓", ("a.md", "docs/gone.md") in hard_paths, str(hard_paths))
        check("历史引用归 soft 不阻断", ("a.md", "docs/old.md") in soft_paths, str(soft_paths))
        check("历史引用不进 hard", ("a.md", "docs/old.md") not in hard_paths)
        check("外部 URL 不当路径", not any("example.com" in p for _, p in hard_paths | soft_paths))

    if failures:
        sys.stderr.write(f"自证失败：{failures}\n")
        return 1
    print("自证通过（5 类判据各自判对）")
    return 0


def main(argv: list) -> int:
    ap = argparse.ArgumentParser(description="文档指针门")
    ap.add_argument("--strict", action="store_true", help="活指针失效 ⇒ rc=1")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--json", action="store_true", help="输出 JSON（机器可读）")
    ap.add_argument("--root", default=None)
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parents[3]
    res = scan(root)
    if args.json:
        import json

        print(json.dumps(res, ensure_ascii=False, indent=2, sort_keys=True))
    else:
        print(render(res))
    if res["scanned_files"] == 0:
        sys.stderr.write("BLOCKED —— 扫描面为空（正典文档一个都没扫到）⇒ 判据未生效，不许当绿\n")
        return 2
    if args.strict and res["hard"]:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
