#!/usr/bin/env python3
"""neocode 能力面读数门：把「手工维护的读数」变成「门重算比对」（2026-10-21 立）。

背景
----
`docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md` 第 1.1 节
有一张「代码面实测基线」表（文件数 / 行数 / 测试数），四个域：

| 域（文档原文的标法） | 文件 | 行数 | 测试 |
|---|---:|---:|---:|
| neotrix-core/src/l1_action/nt_io/nt_io_neocodex/ | 22 | 5,422 | 69 |
| crates/nt-neocode-rules/ | 43 | 16,676 | 489 |
| neotrix-core/src/bin/nt_neocode.rs | 1 | 4,515 | （空） |
| neotrix-core/src/l1_action/nt_tui_app.rs | 1 | 6,537 | （空） |
| 合计 | 67 | 33,150 | 558 |

这张表是 neocode 能力面决策的依据（成熟度评分、路线图排序都引它），
但它是**手工维护**的：改了代码不会自动改表，表会静默过期，
过期后决策依据会变成假依据。2026-10-21 实测已过期（取证见本文件末
「历史漂移取证」段）：规则 crate 测试数文档 489、实测 494；
nt_io_neocodex 测试数文档 69、实测 80；四域合计行数文档 33,150、实测 33,680。

裁决 A2（`docs/architecture/misc/governance/ADJUDICATION-2026-10-21.md`）：
**读数不得手工维护 => 门重算比对**。本门就是那条裁决的执行体。

判据
----
对四个域各算三个数，与基线文件逐域逐字段比对：

1. 文件数：该域下的 .rs 文件数（目录域递归含子目录；单文件域恒为 1）
2. 行数：wc -l 口径 = 文件字节流里的换行符个数（各文件求和）
3. 测试数：`#[test]` 与 `#[tokio::test]` 属性出现次数之和

任一字段不同即报告漂移并判红（rc=1），并区分两类：

- DRIFT(+)：实测 > 基线 = 读数变大（新增了代码或测试）。
  这不是错误，是「读数该更新了」：核过之后请跑 --update-baseline。
- DRIFT(-)：实测 < 基线 = 读数变小（代码或测试被删）。
  这更值得看一眼：可能有人删了东西。

两类都判红，因为本门的作用是「读数与代码不一致时立刻可见」，
不是「不许改」。措辞区分是为了让人一眼看出该先做哪件事。

基线
----
基线文件：`plugins/scripts/neocode-readout-baseline.txt`
格式：每域一行，制表符分隔：<域键> TAB <文件数> TAB <行数> TAB <测试数>

为什么用「逐域一行的清单」而不是一个总计数：计数会让「删一条加一条」
藏住（理由抄 `plugins/scripts/unwrap-baseline.txt` 的注释），而且定位不到
是哪个域漂了。逐域逐字段能逐项定位：哪个域的哪个字段变了。

域清单只有一处定义：本文件顶部的 `DOMAINS`。基线文件只存域键与三个数、
不存路径 => 路径不会在两处各写一份而漂移。

退出码
------
0 = 无漂移
1 = 有漂移（--strict 语义；本门是绝对判据，故 --strict 与默认同义）
2 = 用法错 / IO 错 / 基线缺失或不可解析 / 域路径在代码树里不存在
    （**没有基线不判成全漂移**，而是 rc=2 并提示先跑 --update-baseline）
    / **--update-baseline 时四域有未提交改动**（工作树脏 ⇒ 基线会吸收他窗 WIP
    ⇒ 干净检出上不再漂移 ⇒ CI 永久绿 ⇒ 拒绝更新）

用法
----
    python3 plugins/scripts/ops/nt_neocode_readout.py
    python3 plugins/scripts/ops/nt_neocode_readout.py --strict
    python3 plugins/scripts/ops/nt_neocode_readout.py --update-baseline
    python3 plugins/scripts/ops/nt_neocode_readout.py --selftest
    python3 plugins/scripts/ops/nt_neocode_readout.py --root <dir> --baseline <file>

已知边界（如实声明，不假装覆盖）
--------------------------------
1. 口径只到「域 x 字段」级：同一域内「删一个测试加一个测试」相互抵消，
   三个数不变 => 门看不见。域内更细的账需要逐文件台账（另一种设计）。
2. 测试数按属性出现次数计，不解析作用域：函数体内嵌套 fn 上的 `#[test]`
   也计入（那种用例其实不会注册进测试清单，是另一道门
   `check-test-registration.sh` 的职责）；文档注释里的 `#[test]` 也会计入。
3. 行数是 wc -l 口径（换行符计数）：文件末尾若无换行，最后一行不计入。
4. 基线是快照：若有人只跑 --update-baseline 而不同步更新文档第 1.1 节，
   文档会重新变陈旧（本门钉住的是「代码 <-> 基线」，不钉「代码 <-> 文档」）。
   => 更新基线时请同步更新文档。
5. 门读的是**工作树**（含未提交改动），与本仓其他门一致；共享工作树里
   多窗口并行时，读数会含他窗未提交的 WIP。故 **--update-baseline 前会检查
   四域在 git 眼里是否干净**：有未提交改动 ⇒ 拒绝更新（rc=2）并列出挡路的
   文件；扫描根不在 git 工作树里 ⇒ 同样拒绝（分不清「已提交」与「WIP」）。
6. 域清单是硬编码登记：新增/删除一个域必须同时改 `DOMAINS` 与基线
   （两处 diff 都会进评审，不会静默）。

历史漂移取证（2026-10-21 实测，用于核对基线初值）
--------------------------------------------------
文档第 1.1 节的四行是 2026-10-20 12:1x-14:2x 的工作树快照。把该文档的
首次提交（0434c4288，2026-10-20 14:17）按本门同一口径复算：

| 域 | 文档第 1.1 节 | 0434c4288 复算 | 判定 |
|---|---|---|---|
| crates/nt-neocode-rules/src | 43 / 16,676 / 489 | 43 / 16,676 / 489 | 逐项吻合 |
| nt_io_neocodex/ | 22 / 5,422 / 69 | 22 / 5,378 / 71（67 个 #[test] + 4 个 #[tokio::test]） | 不吻合 |
| neotrix-core/src/bin/nt_neocode.rs | 1 / 4,515 / （空） | 1 / 4,515 / 74 | 行数吻合，测试数该节留空 |
| neotrix-core/src/l1_action/nt_tui_app.rs | 1 / 6,537 / （空） | 1 / 6,537 / 107 | 行数吻合，测试数该节留空 |

⇒ 三个域与该提交逐项吻合 ⇒ 文档快照就是 0434c4288 那个态。
⇒ nt_io_neocodex 域的 5,422 / 69 在该提交上复算不出（纯 #[test] 是 67，
   含 #[tokio::test] 是 71，5,422 落在两者之外）⇒ 该格疑为当日未提交
   工作树态，口径不可复原；本门基线仍照抄文档原文（任务要求），
   并在此留痕：首跑该域的漂移量含 <= 44 行的口径差，但**方向两边一致**
   （两种口径下都是变大）⇒ 判为真漂移（增长），不是读数被误算。
"""

from __future__ import annotations

import argparse
import contextlib
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
PREFIX = "[neocode-readout]"

# ── 域清单（唯一定义处）────────────────────────────────────────────────
# 顺序与文档第 1.1 节的四行一致（规则 crate 在前，宿主文件在后）。
# kind = dir 的域递归含子目录（例如 nt_io_neocodex/agent/）；kind = file 的域是单文件。
# 文档把第一个域标成 crate 根 `crates/nt-neocode-rules/`，但它那一行「43 文件」
# 实为 src/ 下的 .rs 文件数（crate 根共 44 个文件，含 Cargo.toml）=> 域键取 src/。
DOMAINS: tuple[tuple[str, str], ...] = (
    ("crates/nt-neocode-rules/src", "dir"),
    ("neotrix-core/src/l1_action/nt_io/nt_io_neocodex", "dir"),
    ("neotrix-core/src/bin/nt_neocode.rs", "file"),
    ("neotrix-core/src/l1_action/nt_tui_app.rs", "file"),
)

# 三个读数字段（顺序即基线文件里的列顺序）
FIELDS: tuple[str, ...] = ("文件数", "行数", "测试数")

# 测试属性：`#[test]` / `#[tokio::test]`（也认带参数的 `#[tokio::test(...)]`；
# `\b` 防止 `#[test_helper]` 这类被误计）
TEST_ATTR_RE = re.compile(rb"#\[\s*(?:tokio::)?test\b")

# 基线文件相对路径（默认位置；与仓内其它 *-baseline.txt 同风格：放在门旁边）
BASELINE_REL = "plugins/scripts/neocode-readout-baseline.txt"

# 文档第 1.1 节（初值来源）
DOC_REF = "docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md 第 1.1 节"


class ReadoutError(Exception):
    """读数无法完成（基线缺失/不可解析/域路径不存在）=> 退出码 2，不等于通过。"""


# ============================================================================
# 计量层（纯函数；夹具与真仓共用同一套代码 => 自测证明的是真判据）
# ============================================================================


def measure_domain(root: Path, rel: str, kind: str) -> tuple[int, int, int]:
    """算一个域的三个读数：(文件数, 行数, 测试数)。"""
    path = root / rel
    if kind == "file":
        if not path.is_file():
            raise ReadoutError(f"域文件在代码树里不存在：{rel}（域清单与代码不符，请核 DOMAINS）")
        files = [path]
    else:
        if not path.is_dir():
            raise ReadoutError(f"域目录在代码树里不存在：{rel}（域清单与代码不符，请核 DOMAINS）")
        files = sorted(p for p in path.rglob("*.rs") if p.is_file())
    n_files = len(files)
    n_lines = 0
    n_tests = 0
    for f in files:
        data = f.read_bytes()
        # 行数 = wc -l 口径 = 换行符个数（末尾无换行的最后一行不计入）
        n_lines += data.count(b"\n")
        n_tests += len(TEST_ATTR_RE.findall(data))
    return (n_files, n_lines, n_tests)


def measure_all(root: Path) -> dict[str, tuple[int, int, int]]:
    """算全部域的读数（域顺序 = DOMAINS 顺序）。"""
    out: dict[str, tuple[int, int, int]] = {}
    for rel, kind in DOMAINS:
        out[rel] = measure_domain(root, rel, kind)
    return out


# ============================================================================
# 基线层
# ============================================================================


def load_baseline(path: Path) -> dict[str, tuple[int, int, int]]:
    """读基线：<域键> TAB <文件数> TAB <行数> TAB <测试数>，逐域一行。"""
    if not path.is_file():
        raise ReadoutError(f"基线文件不存在：{path}")
    rows: dict[str, tuple[int, int, int]] = {}
    for lineno, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 4:
            raise ReadoutError(
                f"基线第 {lineno} 行不是 4 个制表符分隔字段：{raw!r}（格式：域键 TAB 文件数 TAB 行数 TAB 测试数）"
            )
        key = parts[0].strip()
        nums: list[int] = []
        for idx, cell in enumerate(parts[1:]):
            cell = cell.strip()
            if not cell.isdigit():
                raise ReadoutError(f"基线第 {lineno} 行第 {idx + 2} 列不是非负整数：{cell!r}")
            nums.append(int(cell))
        if key in rows:
            raise ReadoutError(f"基线第 {lineno} 行域键重复：{key}")
        rows[key] = (nums[0], nums[1], nums[2])
    known = {rel for rel, _ in DOMAINS}
    unknown = [k for k in rows if k not in known]
    if unknown:
        raise ReadoutError(
            f"基线含未知域键：{', '.join(sorted(unknown))}（域清单唯一定义处是 DOMAINS，请核后 --update-baseline）"
        )
    missing = [k for k in known if k not in rows]
    if missing:
        raise ReadoutError(
            f"基线缺域：{', '.join(sorted(missing))}（域清单与基线不一致，请核后 --update-baseline）"
        )
    return rows


def render_baseline(measured: dict[str, tuple[int, int, int]]) -> str:
    """把实测读数渲染成基线文件全文（含头部说明）。"""
    head = [
        "# neocode 能力面读数基线（逐域一行清单；不用计数）",
        "#",
        "# 用途：neocode 能力面读数门（plugins/scripts/ops/nt_neocode_readout.py）",
        "#       逐域逐字段比对；任一字段不同即判红（漂移）。",
        "# 格式：<域键> TAB <文件数> TAB <行数> TAB <测试数>",
        "# 口径：文件数 = 该域下 .rs 文件数（目录域递归含子目录）",
        "#       行数   = wc -l 口径（换行符计数）",
        "#       测试数 = #[test] 与 #[tokio::test] 属性出现次数之和",
        "# 域清单唯一定义处 = plugins/scripts/ops/nt_neocode_readout.py 的 DOMAINS",
        "#                    （基线只存域键与三个数，不存路径）",
        f"# 初值来源：{DOC_REF}",
        "#           （2026-10-20 12:1x-14:2x 实测快照）",
        "#           两个单文件域的测试数该节留空，取同快照提交 0434c4288 的实测值补录。",
        "# 已知口径差：nt_io_neocodex 域该节记 5,422 行 / 69 个测试，",
        "#           同快照提交 0434c4288 的实测是 5,378 行 / 71 个测试属性",
        "#           （67 个 #[test] + 4 个 #[tokio::test]）=> 该格疑为当日未提交工作树态，",
        "#           口径不可复原；方向仍为变大。",
        "# 更新方式：核过漂移后跑 --update-baseline（请同时同步更新文档第 1.1 节）。",
        "# 值变小 = 代码或测试被删（更值得看一眼）；值变大 = 新增了代码或测试。",
        "",
    ]
    body = [
        f"{key}\t{measured[key][0]}\t{measured[key][1]}\t{measured[key][2]}"
        for key, _kind in DOMAINS
    ]
    return "\n".join(head + body) + "\n"


# ============================================================================
# 基线更新的前置检查（工作树必须干净）
# ============================================================================
# 为什么要有这道闸：门读的是**工作树**（含未提交改动，见文件头「已知边界」5）。
# 共享工作树里跑 --update-baseline 会把他窗未提交的代码/测试写进基线 ⇒
# 基线吸收了 WIP ⇒ 干净检出上不再漂移 ⇒ CI 永久绿（且没人知道基线是假的）。
# 故更新基线前先确认四域在 git 眼里是干净的；有脏文件 ⇒ 拒绝更新（退出码 2）。
#
# 域的两种形态（DOMAINS 的 kind）：
#   kind=dir  ⇒ 该目录下有改动即算脏（git status 对目录递归列脏文件）
#   kind=file ⇒ 该文件本身有改动即算脏（单文件域，不牵连别处）


def git_toplevel(root: Path) -> Path | None:
    """root 所在 git 工作树的根；不在工作树里（或没有 git）返回 None。"""
    if shutil.which("git") is None:
        return None
    try:
        proc = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "--show-toplevel"],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    if proc.returncode != 0:
        return None
    top = proc.stdout.strip()
    if not top:
        return None
    return Path(top).resolve()


def git_dirty_paths(toplevel: Path, pathspecs: list[str]) -> list[str]:
    """给定 pathspec 列表，返回其中有未提交改动的路径（工作树脏）。

    git status --porcelain 的行格式是「两字符状态码 + 空格 + 路径」；
    重命名时路径写成 `旧 -> 新`，这里取新路径。
    """
    if not pathspecs:
        return []
    try:
        proc = subprocess.run(
            ["git", "-C", str(toplevel), "status", "--porcelain", "--", *pathspecs],
            capture_output=True,
            text=True,
            timeout=180,
            check=False,
        )
    except (OSError, subprocess.SubprocessError) as e:
        return [f"git status 执行失败：{type(e).__name__}: {e}"]
    if proc.returncode != 0:
        return [f"git status 退出码 {proc.returncode}：{proc.stderr.strip()}"]
    out: list[str] = []
    for line in proc.stdout.splitlines():
        if not line.strip():
            continue
        p = line[3:].strip() if len(line) > 3 else line.strip()
        if " -> " in p:
            p = p.split(" -> ", 1)[1].strip()
        out.append(p)
    return out


def check_update_preconditions(root: Path) -> list[str]:
    """能不能更新基线 ⇒ 返回阻断清单（空 = 可以更新）。

    阻断条件（任一条成立即拒绝更新）：
      1. 扫描根不在 git 工作树里 ⇒ 分不清「已提交」与「他窗 WIP」。
      2. 域路径落在 git 工作树之外 ⇒ 同样确认不了是否干净。
      3. 四域里有未提交改动（git status --porcelain 非空）。
    """
    top = git_toplevel(root)
    if top is None:
        return [
            f"扫描根不在 git 工作树里（{root}）⇒ 无法区分「已提交」与「他窗未提交的 WIP」"
        ]
    pathspecs: list[str] = []
    outside: list[str] = []
    for rel, _kind in DOMAINS:
        try:
            r = (root / rel).resolve().relative_to(top)
        except (ValueError, OSError):
            outside.append(rel)
            continue
        pathspecs.append(str(r))
    blocked: list[str] = []
    for rel in outside:
        blocked.append(f"域 {rel} 不在 git 工作树（{top}）内 ⇒ 无法确认是否干净")
    for p in git_dirty_paths(top, pathspecs):
        blocked.append(f"域内有未提交改动：{p}")
    return blocked


# ============================================================================
# 判定层
# ============================================================================


def judge(
    measured: dict[str, tuple[int, int, int]],
    baseline: dict[str, tuple[int, int, int]],
) -> tuple[int, list[str], int, int, int]:
    """逐域逐字段比对。返回 (rc, 报告行, 漂移项数, 变大项数, 变小项数)。"""
    lines: list[str] = []
    drift = 0
    up = 0
    down = 0
    for key, _kind in DOMAINS:
        cur = measured[key]
        base = baseline[key]
        for idx, name in enumerate(FIELDS):
            b = base[idx]
            c = cur[idx]
            if b == c:
                continue
            drift += 1
            if c > b:
                up += 1
                tag = "DRIFT(+)"
                why = "读数变大（新增了代码或测试）=> 不是错误：核过之后请跑 --update-baseline"
            else:
                down += 1
                tag = "DRIFT(-)"
                why = "读数变小（代码或测试被删）=> 更值得看一眼：可能有人删了东西"
            lines.append(
                f"{PREFIX} {tag} {key} {name}：基线 {b} -> 实测 {c}（{c - b:+d}）| {why}"
            )
    rc = 1 if drift else 0
    return (rc, lines, drift, up, down)


def status_lines(measured: dict[str, tuple[int, int, int]]) -> list[str]:
    """逐域一行现状。"""
    out = [f"{PREFIX} 逐域现状（文件/行/测试）："]
    for key, _kind in DOMAINS:
        n_files, n_lines, n_tests = measured[key]
        out.append(
            f"{PREFIX}   {key:<48} 文件={n_files:<5} 行={n_lines:<7} 测试={n_tests}"
        )
    return out


def evaluate(root: Path, baseline_path: Path) -> tuple[int, list[str]]:
    """重算 + 比对；返回 (rc, 输出行)。rc=2 = 基线不可用（不等于通过）。"""
    lines: list[str] = []
    try:
        baseline = load_baseline(baseline_path)
        measured = measure_all(root)
    except ReadoutError as e:
        lines.append(f"{PREFIX} 基线/域不可用（exit 2，**不等于通过**）：{e}")
        lines.append(
            f"{PREFIX} 请先跑：python3 plugins/scripts/ops/nt_neocode_readout.py --update-baseline"
        )
        lines.append(f"{PREFIX} SUMMARY rc=2 domains=0 drift=0")
        return 2, lines
    rc, drift_lines, drift, up, down = judge(measured, baseline)
    lines.append(f"{PREFIX} 基线：{baseline_path}")
    lines.append(
        f"{PREFIX} 口径：文件数=.rs 文件数（目录域递归）| 行数=wc -l 口径（换行符计数）"
        f" | 测试数=#[test] 与 #[tokio::test] 属性出现次数"
    )
    lines.extend(status_lines(measured))
    if drift == 0:
        lines.append(f"{PREFIX} 漂移：0 项（四个域的三个读数与基线逐项一致）")
    else:
        lines.append(
            f"{PREFIX} 漂移：{drift} 项（变大 {up} 项 / 变小 {down} 项）"
            f"，涉及 {len({ln.split()[2] for ln in drift_lines})} 个域"
        )
        lines.extend(drift_lines)
    lines.append(f"{PREFIX} SUMMARY rc={rc} domains={len(DOMAINS)} drift={drift}")
    return rc, lines


# ============================================================================
# 自测（合成夹具；证明门会红，且能区分变大/变小）
# ============================================================================


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _fixture_file(n_lines: int, n_tests: int) -> str:
    """造一个合成 .rs 文件：恰好 n_lines 行、n_tests 个测试属性。

    每个测试占 2 行（属性行 + fn 行），其余行填普通函数行。
    """
    lines: list[str] = []
    for i in range(n_tests):
        lines.append("#[test]")
        lines.append(f"fn t{i}() {{}}")
    for i in range(max(n_lines - 2 * n_tests, 0)):
        lines.append(f"pub fn f{i}() {{}}")
    return "\n".join(lines) + "\n" if lines else ""


def _fixture_tree(root: Path, extra: dict[str, str] | None = None) -> None:
    """造合成域树（extra = 额外的「域键 -> 文件内容」，用来造变大/变小）。"""
    spec = {
        "crates/nt-neocode-rules/src": (3, 1),
        "neotrix-core/src/l1_action/nt_io/nt_io_neocodex": (2, 0),
        "neotrix-core/src/bin/nt_neocode.rs": (4, 2),
        "neotrix-core/src/l1_action/nt_tui_app.rs": (5, 0),
    }
    for key, (n_lines, n_tests) in spec.items():
        content = _fixture_file(n_lines, n_tests)
        if extra and key in extra:
            content = extra[key]
        target = root / key
        if key.endswith(".rs"):
            _write(target, content)
        else:
            _write(target / "mod.rs", content)


def _git_init_commit(root: Path) -> None:
    """把 root 变成一个有初始提交的 git 仓库（干净工作树）。

    身份用环境变量给出（不依赖全局 git 配置）；关掉提交签名（免得全局配了
    gpg 的机器上提交失败）。
    """
    env = dict(os.environ)
    env.update(
        {
            "GIT_AUTHOR_NAME": "selftest",
            "GIT_AUTHOR_EMAIL": "selftest@example.invalid",
            "GIT_COMMITTER_NAME": "selftest",
            "GIT_COMMITTER_EMAIL": "selftest@example.invalid",
        }
    )
    subprocess.run(
        ["git", "init", "-q"], cwd=root, env=env, check=True, capture_output=True
    )
    subprocess.run(
        ["git", "add", "-A"], cwd=root, env=env, check=True, capture_output=True
    )
    subprocess.run(
        ["git", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "selftest init"],
        cwd=root,
        env=env,
        check=True,
        capture_output=True,
    )


def _selftest_update_gate() -> tuple[int, int]:
    """基线更新的前置检查自测 ⇒ (失败数, 跳过数)。

    三态：
      死态·四域有未提交改动 ⇒ 拒绝更新（rc=2），基线文件不被写出来
      死态·不在 git 工作树里 ⇒ 拒绝更新（rc=2）
      活态·四域干净 ⇒ 更新成功（rc=0），基线按实测写出来
    """
    failed = 0
    if shutil.which("git") is None:
        print(f"{PREFIX} SELFTEST SKIP｜基线更新闸（环境里没有 git，造不出干净工作树）")
        return 0, 3

    def run(argv: list[str]) -> tuple[int, str]:
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
            rc = main(argv)
        return rc, buf.getvalue()

    # 死态一：四域里有未提交改动（模拟他窗 WIP）⇒ 拒绝更新
    with tempfile.TemporaryDirectory(prefix="neocode-readout-dirty-") as tmp:
        root = Path(tmp)
        _fixture_tree(root)
        _git_init_commit(root)
        dirty = root / "crates/nt-neocode-rules/src/mod.rs"
        dirty.write_text(
            dirty.read_text(encoding="utf-8") + "pub fn wip() {}\n", encoding="utf-8"
        )
        baseline_path = root / "baseline.txt"
        rc, blob = run(
            ["--root", str(root), "--update-baseline", "--baseline", str(baseline_path)]
        )
        ok = rc == 2 and not baseline_path.exists()
        if not ok:
            failed += 1
        print(
            f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}|"
            f"死态·四域有未提交改动 ⇒ 拒绝更新基线|期望 rc=2 实得 rc={rc}"
            f"|基线文件已写出={baseline_path.exists()}"
        )
        if not ok:
            for ln in blob.splitlines():
                print(f"{PREFIX}   {ln}")

    # 死态二：扫描根不在 git 工作树里 ⇒ 无法确认干净 ⇒ 拒绝更新
    with tempfile.TemporaryDirectory(prefix="neocode-readout-nogit-") as tmp:
        root = Path(tmp)
        _fixture_tree(root)
        baseline_path = root / "baseline.txt"
        rc, blob = run(
            ["--root", str(root), "--update-baseline", "--baseline", str(baseline_path)]
        )
        ok = rc == 2 and not baseline_path.exists()
        if not ok:
            failed += 1
        print(
            f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}|"
            f"死态·不在 git 工作树里 ⇒ 拒绝更新基线|期望 rc=2 实得 rc={rc}"
            f"|基线文件已写出={baseline_path.exists()}"
        )
        if not ok:
            for ln in blob.splitlines():
                print(f"{PREFIX}   {ln}")

    # 活态：四域干净 ⇒ 更新成功，且基线内容 = 实测
    with tempfile.TemporaryDirectory(prefix="neocode-readout-clean-") as tmp:
        root = Path(tmp)
        _fixture_tree(root)
        _git_init_commit(root)
        baseline_path = root / "baseline.txt"
        rc, blob = run(
            ["--root", str(root), "--update-baseline", "--baseline", str(baseline_path)]
        )
        written = (
            baseline_path.read_text(encoding="utf-8") if baseline_path.exists() else ""
        )
        ok = rc == 0 and "crates/nt-neocode-rules/src\t1\t3\t1" in written
        if not ok:
            failed += 1
        print(
            f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}|"
            f"活态·四域干净 ⇒ 更新基线成功|期望 rc=0 实得 rc={rc}"
            f"|基线含实测行={'crates/nt-neocode-rules/src' in written}"
        )
        if not ok:
            for ln in blob.splitlines():
                print(f"{PREFIX}   {ln}")
    return failed, 0


# 合成基线（手写，不从实测生成 => 期望值不依赖被测代码路径）
FIXTURE_BASELINE = (
    "crates/nt-neocode-rules/src\t1\t3\t1\n"
    "neotrix-core/src/l1_action/nt_io/nt_io_neocodex\t1\t2\t0\n"
    "neotrix-core/src/bin/nt_neocode.rs\t1\t4\t2\n"
    "neotrix-core/src/l1_action/nt_tui_app.rs\t1\t5\t0\n"
)


def selftest() -> int:
    """合成夹具自测：一致（绿）/ 变大（红，标 DRIFT(+)）/ 变小（红，标 DRIFT(-)）。"""
    cases: list[tuple[str, dict[str, str] | None, str | None, int, str | None, str | None]] = []
    # (用例名, extra 文件内容覆盖, 基线内容, 期望 rc, 期望出现的标记, 期望不出现的标记)
    cases.append(
        (
            "活态·一致（三个读数逐项相等）",
            None,
            FIXTURE_BASELINE,
            0,
            None,
            "DRIFT(",
        )
    )
    cases.append(
        (
            "死态·某域变大（加一行加一测）",
            {"crates/nt-neocode-rules/src": _fixture_file(4, 2)},
            FIXTURE_BASELINE,
            1,
            "DRIFT(+)",
            "DRIFT(-)",
        )
    )
    cases.append(
        (
            "死态·某域变小（删一行删一测）",
            {"crates/nt-neocode-rules/src": _fixture_file(2, 0)},
            FIXTURE_BASELINE,
            1,
            "DRIFT(-)",
            "DRIFT(+)",
        )
    )
    cases.append(
        (
            "死态·文件数变大（目录域多一个 .rs）",
            None,
            FIXTURE_BASELINE,
            1,
            "DRIFT(+)",
            "DRIFT(-)",
        )
    )
    cases.append(
        (
            "死态·基线文件不存在",
            None,
            None,  # 不写基线文件
            2,
            "--update-baseline",
            None,
        )
    )
    cases.append(
        (
            "死态·基线缺一个域",
            None,
            "crates/nt-neocode-rules/src\t1\t3\t1\n",
            2,
            "基线缺域",
            None,
        )
    )
    cases.append(
        (
            "死态·基线含未知域键",
            None,
            FIXTURE_BASELINE + "crates/nt-neocode-ghost/src\t1\t1\t1\n",
            2,
            "未知域键",
            None,
        )
    )
    cases.append(
        (
            "死态·基线某行字段数不对",
            None,
            FIXTURE_BASELINE + "crates/nt-neocode-rules/src\t1\t3\n",
            2,
            "不是 4 个制表符分隔字段",
            None,
        )
    )

    failed = 0
    for name, extra, baseline_text, want_rc, want_mark, forbid_mark in cases:
        with tempfile.TemporaryDirectory(prefix="neocode-readout-selftest-") as tmp:
            root = Path(tmp)
            _fixture_tree(root, extra)
            if name.startswith("死态·文件数变大"):
                _write(root / "crates/nt-neocode-rules/src/extra.rs", "pub fn g() {}\n")
            baseline_path = root / "baseline.txt"
            if baseline_text is not None:
                baseline_path.write_text(baseline_text, encoding="utf-8")
            rc, lines = evaluate(root, baseline_path)
            blob = "\n".join(lines)
        ok = rc == want_rc
        if ok and want_mark is not None:
            ok = want_mark in blob
        if ok and forbid_mark is not None:
            ok = forbid_mark not in blob
        if not ok:
            failed += 1
        print(f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}|{name}|期望 rc={want_rc} 实得 rc={rc}")
        if not ok:
            for ln in lines:
                print(f"{PREFIX}   {ln}")
            if want_mark is not None:
                print(f"{PREFIX}   期望出现标记：{want_mark}")
            if forbid_mark is not None:
                print(f"{PREFIX}   期望不出现标记：{forbid_mark}")

    # 基线更新的前置检查（工作树必须干净）三态
    gate_failed, skipped = _selftest_update_gate()
    failed += gate_failed

    if failed:
        print(f"{PREFIX} selftest: FAIL ({failed} failed)")
        return 1
    print(
        f"{PREFIX} selftest: PASS (0 failed) —— "
        f"{len(cases) + 3 - skipped} 个合成夹具：一致/变大/变小/基线不可用四类判定，"
        f"加基线更新闸三态（域内有未提交改动 ⇒ 拒绝更新；不在 git 工作树 ⇒ 拒绝更新；"
        f"四域干净 ⇒ 更新成功）"
    )
    return 0


# ============================================================================
# 入口
# ============================================================================


def _print_hints(root: Path, baseline_path: Path) -> None:
    print(f"{PREFIX} 复算命令（手工可核对）：")
    print(f"{PREFIX}   find crates/nt-neocode-rules/src -name '*.rs' | wc -l")
    print(f"{PREFIX}   find crates/nt-neocode-rules/src -name '*.rs' -exec cat {{}} + | wc -l")
    print(f"{PREFIX}   grep -rhoE '#\\[(tokio::)?test\\]' crates/nt-neocode-rules/src | wc -l")
    print(f"{PREFIX} 门：bash plugins/scripts/check-neocode-readout.sh [--strict] [--selftest]")
    print(f"{PREFIX} 基线：{baseline_path}（更新：--update-baseline；请同时同步更新 {DOC_REF}）")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        prog="nt_neocode_readout.py",
        description="neocode 能力面读数门：重算四域的文件数/行数/测试数并与基线比对",
    )
    ap.add_argument(
        "--strict",
        action="store_true",
        help="与默认同义（本门是绝对判据：读数与代码不一致即 rc=1）",
    )
    ap.add_argument("--update-baseline", action="store_true", help="按当前实测重算并写回基线")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测：一致/变大/变小三态各自判对")
    ap.add_argument("--root", default=None, help="仓根目录（默认取本文件所在仓）")
    ap.add_argument("--baseline", default=None, help="基线文件路径（默认 <root>/" + BASELINE_REL + "）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = Path(args.root).resolve() if args.root else REPO
    baseline_path = (
        Path(args.baseline).resolve() if args.baseline else (root / BASELINE_REL)
    )

    if args.update_baseline:
        # 先看四域在工作树里干不干净：脏 ⇒ 拒绝更新（否则基线会吸收他窗 WIP，
        # 干净检出上不再漂移 ⇒ CI 永久绿，且没人知道基线是假的）。
        blocked = check_update_preconditions(root)
        if blocked:
            print(f"{PREFIX} 拒绝更新基线（退出码 2，不等于通过）：")
            for b in blocked:
                print(f"{PREFIX}   {b}")
            print(
                f"{PREFIX} 四域必须没有未提交改动；"
                f"请先提交或收好这些改动，再跑 --update-baseline"
            )
            return 2
        try:
            measured = measure_all(root)
        except ReadoutError as e:
            print(f"{PREFIX} 执行错误（exit 2，**不等于通过**）：{e}")
            return 2
        old: dict[str, tuple[int, int, int]] = {}
        if baseline_path.is_file():
            try:
                old = load_baseline(baseline_path)
            except ReadoutError as e:
                print(f"{PREFIX} 旧基线不可解析（将按实测重写）：{e}")
                old = {}
        baseline_path.parent.mkdir(parents=True, exist_ok=True)
        baseline_path.write_text(render_baseline(measured), encoding="utf-8")
        print(f"{PREFIX} 基线已更新：{baseline_path}")
        for key, _kind in DOMAINS:
            cur = measured[key]
            prev = old.get(key)
            if prev is None:
                print(f"{PREFIX}   {key:<48} 新建 {cur}")
            elif prev == cur:
                print(f"{PREFIX}   {key:<48} 不变 {cur}")
            else:
                diff = tuple(c - b for c, b in zip(cur, prev))
                print(f"{PREFIX}   {key:<48} {prev} -> {cur}（{diff[0]:+d}/{diff[1]:+d}/{diff[2]:+d}）")
        print(f"{PREFIX} 请同步更新文档：{DOC_REF}（否则文档会重新变陈旧）")
        return 0

    _print_hints(root, baseline_path)
    rc, lines = evaluate(root, baseline_path)
    for ln in lines:
        print(ln)
    return rc


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ReadoutError, OSError) as e:
        # 只接「可预期」的失败（基线/域/IO）；其它异常**不吞**（traceback 直出，
        # 退出码 1 但不会有 SUMMARY 行 => 与漂移报告形态不同，不会被误读成通过）。
        print(f"{PREFIX} 执行错误（exit 2，**不等于通过**）：{type(e).__name__}: {e}")
        sys.exit(2)
