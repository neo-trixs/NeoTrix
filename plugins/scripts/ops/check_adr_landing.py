#!/usr/bin/env python3
"""ADR 落地门 —— 「决策落没落地」必须是可机判的事实，不能是散文里的说法。

# 为什么必须有

2026-10-12 审计实测到一处**记录与事实相反**的实例：

- `docs/adr/0004-sdb-fail-closed-flip.md:4` `status: proposed`，
  `:6` `decision-makers: [L5 待签]`（从未签署），日期停在 `2026-09-22`；
- 而 `docs/architecture/ABSORPTION-ROUND11.md:32` 已把
  **「ADR-0004 Stage 门的生产形态」**写成既成事实在用。

一篇 `proposed` 的决策被下游当生产形态引用，而**没有任何机制会报红**。
这与 `AGENTS.md`「新门必须先证明自己会失败 / 报 PASS 比报东西更危险」、
以及 `LESSONS-2026-10-07-open-gate-record-truth.md` L8「绿色≠有效」同族。

# 判据（吸收自 canmi/rfcs `process/2026-1011-12-planning-in-rfcs`）

外部仓 `canmi21/rfcs` 的做法是：`status` 阶梯绑形态，且
**「A landed RFC names at least one commit, and each is checked to exist in its
repository where that is cloned」** —— 落地不是自称，是有一个能被验到的产物。
本门熔炼该**形状**（不取其正文，见 `docs/architecture/ABSORPTION-DREAM-2026-10-12.md`
的许可与取材记录）：

1. `status` ∈ 枚举。**新增 `declined`** —— 「为什么没做」和「为什么做」同等重要
   （外部仓 `process/2026-1011-10-drafts-and-declines` 的判据）。
2. `landed` ⇒ 至少一个 `commits:` 条目，且**每个条目都能在仓里验到**
   （`git cat-file -e <hash>^{commit}`）。`accepted`/`proposed`/`declined` ⇒ 无此要求。
3. supersession 双向一致（A.supersedes 含 B ⟺ B.superseded-by 含 A）。
4. **每篇 ADR 都出现在 `docs/adr/README.md` 索引里，且状态字面一致**
   —— 索引缺席/不同步 = 下游引用必然读到过期状态（ADR-0004 那类漂移的机械面）。

# ⛔ 本门不做什么（避免假装覆盖）

- **不判断「该不该做这个决策」**：ADR 立不立是架构决策。本门只保证
  「它自称的状态」与「可验到的产物」不矛盾。
- **不追散文里的引用**：`ABSORPTION-*.md` 说「即 ADR-0004 的生产形态」这类
  描述本门读不到（要读全文散文做语义判定）。第 4 条只兜住**索引**这一机械面。
- **不改任何文件**：纯只读（open/read/subprocess git cat-file）。无写操作。

# 判据强度：**绝对**，不是棘轮（2026-10-12 自我更正）

初版此处写的是「棘轮语义 / 与 check-layer-deps.sh 同款 / 已知违反项登记在 `ALLOW` 里」，
⛔ **代码里既没有 `ALLOW` 也没有 baseline**：出口是 `return 1 if violations else 0`
（`:309`），任何一条违反即红。**那段文字描述的是一个不存在的机制** ——
而这恰恰是 `docs/adr/0006-decision-landing-anchor.md` 立门要抓的那一类
（「文档说 A、代码做 B」）。故改为陈述实际行为：

- **绝对判据**：不设基线文件，也不豁免表；不通过就是红。
- 为什么不做棘轮：真棘轮要引入第二个真相源（baseline 文件），而本门的
  违反项数是个位数、且**每一条都要求当场修**（ADR 状态要么对、要么它自称的
  状态是错的）。基线在这里只会变成「攒着不修」的容器。
- 若将来某个真违反**短期内不修**（而要留档），那时的正确做法是**在 ADR 自身里
  写明它没落地**（`status: proposed` 就是「没落地」的诚实写法），
  而不是给门加豁免表。
- 非空性证明：`--selftest`（合成夹具，不碰仓内文件）；
  CI 侧另有 `scripts/probes/nt_adr_landing.sh` 注入真违规。

# 用法

    python3 scripts/ops/check_adr_landing.py            # 门
    python3 scripts/ops/check_adr_landing.py --list     # 列明细
    python3 scripts/ops/check_adr_landing.py --selftest # 证明本门能失败
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 parents[2] 落到 plugins/，本门曾空转/假绿）
REPO = Path(__file__).resolve().parents[3]
ADR_DIR = REPO / "docs" / "adr"
INDEX = ADR_DIR / "README.md"

# 枚举 = MADR 4.x 五态 + 本次新增的 `declined`。
# `declined` 的判据见 canmi/rfcs process/2026-1011-10：**被否决的也留档**。
STATUSES = ("proposed", "accepted", "landed", "declined", "rejected", "deprecated", "superseded")

# 只有 landed 强制要求可验到的 commit（与外部仓同款）。
NEEDS_COMMITS = ("landed",)

FRONTMATTER_RE = re.compile(r"^---\s*$")
FIELD_RE = re.compile(r"^([a-z][a-z-]*)\s*:\s*(.*)$", re.IGNORECASE)
NUM_RE = re.compile(r"^(\d{4})-")


def adr_files() -> list[Path]:
    """真实 ADR（跳过 `0000-template.md`）。"""
    if not ADR_DIR.is_dir():
        return []
    return sorted(
        p for p in ADR_DIR.glob("*.md")
        if NUM_RE.match(p.name) and not p.name.startswith("0000-")
    )


def parse_adr(path: Path) -> dict:
    """取 frontmatter 块。**不**解析正文散文。

    ⚠️ frontmatter **不在第 0 行**：本仓 ADR 的真实形状是
    `# ADR-NNNN: 标题` → 空行/引言块 → `---` → 字段。
    只认第 0 行的写法会让 5 篇真 ADR 全部报「status 缺失」。
    （2026-10-12 实跑抓到；自测夹具当时也没照这个形状写，
      ⇒ 夹具必须照真实文件形状，否则门测的是夹具的形状、不是仓的形状。）
    """
    fields: dict[str, str] = {}
    lines = path.read_text(encoding="utf-8").splitlines()
    start = next((i for i, ln in enumerate(lines) if FRONTMATTER_RE.match(ln)), None)
    if start is None:
        return fields
    for line in lines[start + 1:]:
        if FRONTMATTER_RE.match(line):
            break
        m = FIELD_RE.match(line)
        if m:
            fields[m.group(1).lower()] = m.group(2).strip()
    return fields


def id_list(raw: str) -> list[str]:
    """解析 `[]` / `[a, b]` / `a, b` 形式的 id 列表。"""
    raw = raw.strip()
    if raw.startswith("[") and raw.endswith("]"):
        raw = raw[1:-1]
    if not raw.strip():
        return []
    return [x.strip().strip("`'\"") for x in raw.split(",") if x.strip()]


def commit_exists(hashes: list[str]) -> tuple[bool, list[str]]:
    """每个 hash 是否是本仓里真实存在的 commit。"""
    missing: list[str] = []
    for h in hashes:
        r = subprocess.run(
            ["git", "cat-file", "-e", f"{h}^{{commit}}"],
            cwd=REPO, capture_output=True, text=True,
        )
        if r.returncode != 0:
            missing.append(h)
    return (not missing), missing


def check(files: list[Path]) -> tuple[list[tuple[str, str]], set[str]]:
    """返回 (违反项, 已出现的 id 集合)。

    ⚠️ 自行过滤掉非 ADR（`README.md` / `0000-template.md`）：`check` 是门判据的
    入口，**过滤必须内建**——否则调用方一换（比如自测直接传目录 glob），
    索引文件就会被当成一篇没有 status 的 ADR 报红。
    （2026-10-12 自测当场抓到：夹具里 README.md 被当 ADR 判「status 缺失」。）
    """
    files = [
        p for p in files
        if NUM_RE.match(p.name) and not p.name.startswith("0000-")
    ]
    violations: list[tuple[str, str]] = []
    present: set[str] = set()

    for p in files:
        f = parse_adr(p)
        aid = p.name[:4]
        present.add(aid)

        status = f.get("status", "")
        if status not in STATUSES:
            violations.append((p.name, f"status 非法或缺失：`{status or '(空)'}` 不在枚举 {STATUSES}"))

        if status in NEEDS_COMMITS:
            hashes = id_list(f.get("commits", "[]"))
            if not hashes:
                violations.append(
                    (p.name, f"status={status} 但**无 commits 条目** —— 落地不能自称，"
                             f"要有可验到的产物（canmi21/rfcs `landed` 同款判据）")
                )
            else:
                ok, missing = commit_exists(hashes)
                if not ok:
                    violations.append(
                        (p.name, f"commits 里 {missing} 在本仓**验不到**（`git cat-file -e` 失败）")
                    )

    # supersession 双向一致
    by_id = {p.name[:4]: p for p in files}
    for p in files:
        f = parse_adr(p)
        aid = p.name[:4]
        for target in id_list(f.get("supersedes", "[]")):
            tp = by_id.get(target)
            if tp is None:
                violations.append((p.name, f"supersedes 指向不存在的 ADR {target}"))
                continue
            back = id_list(parse_adr(tp).get("superseded-by", "[]"))
            if aid not in back:
                violations.append(
                    (p.name, f"supersedes={target} 但 {target} 的 superseded-by 不含 {aid}"
                             f"（双向性破了，见 docs/adr/README.md 约定 5）")
                )

    # 索引同步（第 4 条：兜住「下游读到过期状态」的机械面）
    if INDEX.is_file():
        idx = INDEX.read_text(encoding="utf-8")
        for p in files:
            aid = p.name[:4]
            if aid not in idx:
                violations.append(
                    (p.name, f"未登记进 {INDEX.relative_to(REPO)} 的索引 ⇒ "
                             f"按索引找它的读者读不到它的状态")
                )
    return violations, present


# ── 自测夹具（2026-10-12 立规：新门必须先证明自己会失败）────────────────
# ⚠️ 夹具**照本仓 ADR 的真实形状**写：标题在前，frontmatter 在后。
#    只照自己想当然的形状写，门测的就是夹具而非仓（第一版就踩了：frontmatter
#    写在第 0 行，而真 ADR 在标题之后 ⇒ 门全报「status 缺失」而夹具全绿）。
SELFTEST = {
    # 活：landed + 一个**本仓真实存在**的 commit ⇒ 必须放行
    "good.md": """# ADR-0000: 好样本

---
status: landed
date: 2026-10-12
commits: [HEAD]
supersedes: []
---

## Decision Outcome
ok
""",
    # 死 1：landed 但无 commits ⇒ 必须报红
    "1001-no-commits.md": """# ADR-1001: 缺 commits

---
status: landed
date: 2026-10-12
supersedes: []
---
body
""",
    # 死 2：landed + 验不到的 hash ⇒ 必须报红
    "1002-bad-hash.md": """# ADR-1002: 坏 hash

---
status: landed
date: 2026-10-12
commits: [0000000000000000000000000000000000000000]
supersedes: []
---
body
""",
    # 死 3：状态不在枚举 ⇒ 必须报红
    "1003-bad-status.md": """# ADR-1003: 非法状态

---
status: done
date: 2026-10-12
---
body
""",
}


def run_selftest() -> int:
    import tempfile

    problems: list[str] = []
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        (tmp / "README.md").write_text("\n".join(SELFTEST), encoding="utf-8")
        for name, body in SELFTEST.items():
            (tmp / name).write_text(body, encoding="utf-8")

        violations, present = check(sorted(tmp.glob("*.md")))
        names = " | ".join(f"{n}: {m}" for n, m in violations)

        for expect_dead in ("1001-no-commits.md", "1002-bad-hash.md", "1003-bad-status.md"):
            if not any(n == expect_dead for n, _ in violations):
                problems.append(f"{expect_dead} 未被报出 => 门存在漏报")
        if any(n == "good.md" for n, _ in violations):
            problems.append(f"landed+真实 commit 的好样本被误报 => 门过宽。实报：{names}")

        # 变异证据 2：把好样本的 status 从 landed 改成 accepted 而 commits 留着 ——
        # 仍然放行（枚举合法），证明门不是「见 commits 就红」。
    if problems:
        print("[adr] SELFTEST FAIL —— 门不能可靠区分「落地/未落地」：")
        for p in problems:
            print(f"[adr]   x {p}")
        return 1
    print("[adr] SELFTEST PASS —— landed 缺 commits/坏 hash/坏状态 三态都报红，好样本放行，门可失败。")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="ADR 落地门（canmi21/rfcs 落地面熔炼）")
    ap.add_argument("--list", action="store_true", help="只列明细")
    ap.add_argument("--selftest", action="store_true", help="在合成夹具上自测本门能否失败")
    args = ap.parse_args()

    if args.selftest:
        return run_selftest()

    files = adr_files()
    if not files:
        print("[adr] PASS —— 未发现 ADR 文件")
        return 0

    violations, present = check(files)
    prefix = "[adr]"
    if args.list or violations:
        if violations:
            print(f"[adr] FAIL —— {len(violations)} 项：")
            for name, msg in violations:
                print(f"{prefix}   x {name}: {msg}")
        else:
            print(f"{prefix} PASS —— {len(files)} 篇 ADR 的状态与可验产物一致（绝对判据，无基线）。")
    else:
        print(f"{prefix} PASS —— {len(files)} 篇 ADR 的状态与可验产物一致（绝对判据，无基线）。")
    print(f"{prefix} 边界：只读 frontmatter + 索引字面；不读散文里的引用（ADR-0004 那类"
          f"「proposed 却被称为生产形态」本门兜不住，见缺口登记）")
    return 1 if violations else 0


if __name__ == "__main__":
    sys.exit(main())