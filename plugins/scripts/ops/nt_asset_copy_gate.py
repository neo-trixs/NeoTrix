#!/usr/bin/env python3
"""nt_asset_copy_gate — 资产树里的「副本垃圾」门（逐字节重复 / Finder 别名 / 副本命名）。

为什么存在（实测动因，2026-10-30）
  实测 `plugins/skills/design/previews/` 下有 3 份**同一文件**：
      preview-ui-v2.html / preview-ui-v2_副本.html / preview-ui-v2-fork.html
    md5 逐字节相同（e1e2b35cd3676915628c790f6fed4ce4，各 157.1K）；
    另有 `preview-ui-v2.html的替身`（macOS Finder alias，976B 二进制书签）。
  对后两者的全仓引用 = **0**（rg_reliable 对照探针 trusted=True；「替身」的 12 处命中
  全是中文词义「测试替身」，无一处指向该文件）。
  ⇒ 危害不是那 314KB，而是**修一个漏两个**：改真身时副本静默漂移，下一个人读到的
    可能是旧那份。这与本仓「同名 ≠ 同一符号」（RUST-STANDARDS §17）是同一族缺陷：
    文本相同让 grep/门都分不清哪份是活的。

判据（三条，都可证伪）
  J1 别名/书签垃圾：文件头是 macOS alias/bookmark 魔数 `book\\0\\0\\0\\0mark` ⇒ 判红。
     理由：它不是内容，是**指向某台机器某条路径**的书签，进 git 就是垃圾（不可读、不可审）。
  J2 逐字节重复：同一根下两个 ≥ 4KB 的文件 sha256 相同 ⇒ 判红，**点名两份**。
     阈值 4KB：小文件（图标、夹具、短配置）重复常属正常，且合并收益低于维护成本。
  J3 副本命名：文件名含 副本 / 的替身 / -fork / ` copy` / `copy 2` / `(1)` ⇒ 判红。
     理由：这类名字是「我复制了一份但没定谁是活的」的化石，J2 只能抓当前还相同的，
     命名判据能抓住**已经漂移**的那些（漂移后 sha256 不同，J2 就看不见了）。

豁免：`.neotrix/asset-copy-allow.txt`（一行一个相对路径，`#` 起注释）。仅对 J2/J3 生效
  —— J1（二进制书签）**不可豁免**：没有「正当的别名垃圾」这种状态。

本门不做什么
  不判「哪份该删」（那是 owner 裁决，见 nt_mirror_scan 的分工），只判「这里出现了
  同一份内容的两个活副本 / 不可读的书签」，并要求当场给出人可读的裁决证据。

用法
  python3 plugins/scripts/ops/nt_asset_copy_gate.py                  # 真判（默认根）
  python3 plugins/scripts/ops/nt_asset_copy_gate.py --root DIR ...   # 扫任意根（自证/复用）
  python3 plugins/scripts/ops/nt_asset_copy_gate.py --selftest       # 死/活夹具自证
退出码：0 = 干净；1 = 有违规；2 = 未验成（根不存在等 ⇒ 不许当绿）。
"""
from __future__ import annotations

import hashlib
import os
import re
import sys
import tempfile

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))

# 默认扫描根：**资产树**（人写的 HTML/JS/CSS/模板）。源码树不在此列 ——
# 那里的重复由 nt_dup_dead / nt_fn_drift / nt_mirror_scan 分诊，判据不同。
DEFAULT_ROOTS = ("plugins/skills", "desktop-ui/parts", "desktop-ui/prototype")

# 不扫的目录名（生成物 / 依赖 / 别窗工作树 / 历史快照）
SKIP_DIRS = {
    ".git", ".worktrees", "target", "node_modules", "dist", ".venv", "venv",
    "__pycache__", ".cargo", ".project-map", "_superseded", ".backup", ".next",
}

ALLOW = os.path.join(ROOT, ".neotrix", "asset-copy-allow.txt")

# macOS Finder alias / bookmark 魔数（前 8 字节 `book\0\0\0\0mark`）
ALIAS_MAGIC = b"book\x00\x00\x00\x00mark"

# J3：副本化石命名。故意**不用**宽泛的 "copy" 单词（`copyText`/`copy-utils` 是功能名）。
JUNK_NAME_RE = re.compile(r"(副本|的替身|-fork(?:\.|$)| copy(?: \d+)?(?:\.|$)|copy \d+(?:\.|$)|\(\d+\)(?:\.|$))")

MIN_DUP_BYTES = 4096

# J2 的作用域：**人手可编辑的文本资产**。
# 为什么排除二进制（实测 2026-10-30 踩过）：plugins/skills/assets/icons/**/*.iconset/
#   下 23 处 PNG 逐字节相同 —— 那是 Apple iconset 规范**要求**的
#   （icon_128x128@2x.png 与 icon_256x256.png 同源时必须一致），
#   把它们判红就是「扫描器告警当缺陷」（R-SCAN 纪律）。二进制是黑盒：
#   没人手改 PNG 再忘记改副本 ⇒ 没有「修一个漏两个」这条危害。
#   ⇒ 二进制重复只作 J4 advisory 报数（见 scan()），不进 FAIL。
TEXT_ASSET_EXTS = {
    ".html", ".htm", ".js", ".mjs", ".cjs", ".css", ".json", ".md", ".txt",
    ".svg", ".sh", ".bash", ".py", ".yml", ".yaml", ".toml", ".xml", ".csv",
}


def load_allow(path: str) -> set[str]:
    """读豁免表（相对仓根的路径）。文件不存在 = 空表（合法）。"""
    out: set[str] = set()
    if not os.path.isfile(path):
        return out
    with open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.split("#", 1)[0].strip()  # 支持行尾注释（表里要写裁决理由）
            if line:
                out.add(line.lstrip("./"))
    return out


def iter_files(root: str):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            yield os.path.join(dirpath, fn)


def sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def scan(roots: list[str], allow: set[str], base: str) -> tuple[list[str], list[str], list[str]]:
    """返回 (违规, 未验成原因, advisory)。"""
    bad: list[str] = []
    unverified: list[str] = []
    notes: list[str] = []
    seen_hash: dict[str, list[str]] = {}
    seen_binary: dict[str, list[str]] = {}
    for root in roots:
        if not os.path.isdir(root):
            unverified.append(f"  ？ 扫描根不存在：{root} ⇒ 判据没跑（不许当绿）")
            continue
        for path in iter_files(root):
            rel = os.path.relpath(path, base).lstrip("./")
            name = os.path.basename(path)
            try:
                size = os.path.getsize(path)
            except OSError:
                continue
            # J1 别名/书签（不可豁免）
            if size and size < (1 << 20):
                try:
                    with open(path, "rb") as fh:
                        head = fh.read(len(ALIAS_MAGIC))
                except OSError:
                    head = b""
                if head == ALIAS_MAGIC:
                    bad.append(
                        f"  J1 {rel} —— 是 macOS Finder 别名/书签（不是内容）⇒ 删掉它，"
                        f"要留副本就留真文件并写清谁是活的"
                    )
                    continue
            if rel in allow:
                continue
            # J3 命名
            if JUNK_NAME_RE.search(name):
                bad.append(
                    f"  J3 {rel} —— 副本化石命名（副本/的替身/-fork/copy N/(1)）⇒ "
                    f"要么删，要么改名并说明它是唯一真身；确需保留写进 .neotrix/asset-copy-allow.txt"
                )
            # J2 逐字节重复（只对文本资产；二进制只报数，见 TEXT_ASSET_EXTS 注释）
            if size >= MIN_DUP_BYTES:
                ext = os.path.splitext(name)[1].lower()
                if ext in TEXT_ASSET_EXTS and ".iconset" not in rel.replace(os.sep, "/"):
                    seen_hash.setdefault(sha256(path), []).append(rel)
                else:
                    seen_binary.setdefault(sha256(path), []).append(rel)
    for h, paths in sorted(seen_hash.items()):
        if len(paths) < 2:
            continue
        listed = [p for p in paths if p not in allow]
        if len(listed) < 2:
            continue
        bad.append(
            "  J2 逐字节相同的活副本（sha256 " + h[:12] + "）：" + " | ".join(sorted(listed))
            + " ⇒ 修一个漏一个（改真身时副本静默漂移）⇒ 留一份，其余删或改成生成物"
        )
    for h, paths in sorted(seen_binary.items()):
        if len(paths) < 2:
            continue
        notes.append(
            "  J4 [advisory] 二进制资产逐字节相同（sha256 " + h[:12] + "）："
            + " | ".join(sorted(paths))
            + " —— 可能是正当复用（iconset 规范/同图两处发布）⇒ 只报数，不判红"
        )
    return bad, unverified, notes


def selftest() -> int:
    """死/活夹具自证：每条判据都必须有能判红的夹具，且干净夹具不许误报。"""
    failures: list[str] = []
    big = "x" * 8192
    with tempfile.TemporaryDirectory() as td:
        def w(rel: str, data) -> str:
            p = os.path.join(td, rel)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            with open(p, "wb") as fh:
                fh.write(data if isinstance(data, bytes) else data.encode("utf-8"))
            return p

        # 死态 J2：两份 ≥4KB 逐字节相同 ⇒ 必须判红且点名两份
        w("a/one.html", big)
        w("a/two.html", big)
        bad, unv, _ = scan([os.path.join(td, "a")], set(), td)
        assert not unv, f"夹具根不该未验成：{unv}"
        assert any("J2" in b and "one.html" in b and "two.html" in b for b in bad), f"死态 J2 未判红：{bad}"
        print("PASS selftest J2 逐字节重复 ⇒ 判红并点名两份")

        # 活态：内容不同 ⇒ 不许红
        w("b/one.html", big)
        w("b/two.html", big + "y")
        bad, _, _ = scan([os.path.join(td, "b")], set(), td)
        assert not bad, f"活态被误判红（内容不同）：{bad}"
        print("PASS selftest 活态（内容不同）⇒ 不判红")

        # 小文件重复（<4KB）⇒ 不判红（阈值判据）
        w("c/one.css", ".a{color:red}")
        w("c/two.css", ".a{color:red}")
        bad, _, _ = scan([os.path.join(td, "c")], set(), td)
        assert not bad, f"小文件重复被误判红：{bad}"
        print("PASS selftest 阈值（<4KB 重复）⇒ 不判红")

        # 死态 J1：Finder 别名 ⇒ 必须判红
        w("d/junk.html", ALIAS_MAGIC + b"\x00" * 40)
        bad, _, _ = scan([os.path.join(td, "d")], set(), td)
        assert any("J1" in b for b in bad), f"死态 J1 未判红：{bad}"
        print("PASS selftest J1 Finder 别名 ⇒ 判红")

        # 死态 J3：副本化石命名（含已漂移、内容不同的情形）⇒ 必须判红
        w("e/real.html", big)
        w("e/real_副本.html", big + "drift")
        bad, _, _ = scan([os.path.join(td, "e")], set(), td)
        assert any("J3" in b and "real_副本.html" in b for b in bad), f"死态 J3 未判红：{bad}"
        print("PASS selftest J3 副本命名（已漂移）⇒ 判红")

        # 活态 J3 反例：功能名里含 copy 字样不得误报
        w("f/copy-utils.js", "export const x = 1")
        w("f/copyText.js", "export const y = 2")
        bad, _, _ = scan([os.path.join(td, "f")], set(), td)
        assert not bad, f"功能名被误判红：{bad}"
        print("PASS selftest J3 反例（copy-utils/copyText）⇒ 不判红")

        # 豁免表：登记后 J2/J3 不判红；但 J1 不可豁免
        allow = {"g/one.html", "g/one_副本.html"}
        w("g/one.html", big)
        w("g/one_副本.html", big)
        bad, _, _ = scan([os.path.join(td, "g")], allow, td)
        assert not bad, f"豁免后仍判红：{bad}"
        w("g/alias_副本.html", ALIAS_MAGIC + b"\x00" * 40)
        bad, _, _ = scan([os.path.join(td, "g")], allow | {"g/alias_副本.html"}, td)
        assert any("J1" in b for b in bad), f"J1 被豁免表挡住（不该可豁免）：{bad}"
        print("PASS selftest 豁免表（J2/J3 可豁免；J1 不可豁免）")

        # 未验成：根不存在 ⇒ 必须报「未验成」而不是绿
        bad, unv, _ = scan([os.path.join(td, "nope")], set(), td)
        assert not bad and unv, f"缺根未报未验成：bad={bad} unv={unv}"
        print("PASS selftest 缺根 ⇒ 未验成（不是绿）")

        # 真实形态复现：三份同内容 HTML + 一份别名（本轮真缺陷的夹具化）
        for n in ("p/preview-ui-v2.html", "p/preview-ui-v2_副本.html", "p/preview-ui-v2-fork.html"):
            w(n, big)
        w("p/preview-ui-v2.html的替身", ALIAS_MAGIC + b"\x00" * 40)
        bad, _, _ = scan([os.path.join(td, "p")], set(), td)
        kinds = {b.strip().split()[0] for b in bad}
        assert kinds == {"J1", "J2", "J3"}, f"真实形态夹具未三条全红：{bad}"
        print("PASS selftest 真实形态（3 份同内容 + 别名）⇒ J1/J2/J3 三条全红")

    if failures:
        for f in failures:
            print(f"selftest FAIL: {f}")
        return 1
    print("[asset-copy] selftest: 9/9 通过（3 条判据各有死态夹具 + 真实形态复现；活态/阈值/反例/豁免/缺根五态不许误报）")
    return 0


def main() -> int:
    if "--selftest" in sys.argv:
        return selftest()

    roots: list[str] = []
    allow_path = ALLOW
    argv = sys.argv[1:]
    i = 0
    while i < len(argv):
        if argv[i] == "--root" and i + 1 < len(argv):
            roots.append(os.path.abspath(argv[i + 1]))
            i += 2
            continue
        if argv[i] == "--allow" and i + 1 < len(argv):
            allow_path = os.path.abspath(argv[i + 1])
            i += 2
            continue
        print(f"未知参数：{argv[i]}（用法见文件头）")
        return 2

    if not roots:
        roots = [os.path.join(ROOT, r) for r in DEFAULT_ROOTS]
        base = ROOT
    else:
        base = os.path.commonpath(roots) if len(roots) > 1 else roots[0]
        base = base if os.path.isdir(base) else roots[0]

    allow = load_allow(allow_path)
    bad, unverified, notes = scan(roots, allow, base)
    print("=== 资产树副本垃圾检查 ===")
    for u in unverified:
        print(u)
    for n in notes:
        print(n)
    if bad:
        print("\n".join(bad))
        print(f"\nFAIL: {len(bad)} 条副本垃圾（逐条见上；J1 不可豁免）")
        return 1
    if unverified:
        print("\n未验成：有扫描根不存在 ⇒ 判据没跑全（不许当绿）")
        return 2
    print(f"PASS: {len(roots)} 个根下无逐字节重复、无别名书签、无副本化石命名（豁免 {len(allow)} 条）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
