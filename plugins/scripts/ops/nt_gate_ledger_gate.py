#!/usr/bin/env python3
"""门登记与 CI 双向对账门（门登记表 <-> CI workflow）。

用途
    把「门登记表 plugins/scripts/gate-registry.tsv」与「CI 里实际跑的门脚本」
    双向对账：登记了却不跑的门，以及跑了却没登记的门，都必须显式面对。

为什么需要这道门
    2026-10-22 实测：登记表 63 条，CI 的 run 块正文里引用了 80 个仓内脚本
    （plugins/scripts 下），两者交集只有 30。也就是说 33 条登记门在 CI 上
    没有腿（写了不跑等于没有），同时有一批 CI 实际在跑的门脚本从未进入登记制
    （跑着但没人审过）。仓内已有一道相邻的元门 nt_gate_coverage.py，
    它管的是「任务索引里的 kind=gate 是否接了 CI」，清单是另一份；
    本门管的是「门登记表这一份清单」，两者互补而不是重复。

判据（两向）
    正向（登记表 -> CI）：登记表里每一条门，要么在某个 workflow 的 run 块正文里
        被引用，要么在豁免表 plugins/scripts/ops/gate-ci-exemptions.tsv 里有条目。
        两者都没有即缺口。
    反向（CI -> 登记表）：CI 里被引用、且看起来像门的脚本，必须已登记或已豁免。
        「像门」的判定分两层，刻意保守：
          第一层（名字）：basename 以 check- 开头；或路径在 plugins/scripts/ops/ 下
            且 basename 以 nt_ 开头。
          第二层（语义）：脚本正文里有门旗标（--check / --strict / --selftest）
            或红退出码语义（exit 1 / sys.exit(1) / process.exit(1) / return 1）。
        第一层命中但第二层拿不准的，只进 advisory 列表并写明理由，不判红。
        取舍：误报会让 CI 常红，比漏报更糟。
    豁免表完整性：每条豁免的理由必须非空，空理由判红。另有两条派生判据：
        死豁免（该门既已登记、又已被 CI 引用，豁免已无意义）判红；
        悬空豁免（豁免指向的路径在仓内不存在且不在登记表里）判红。
    防空转：登记表解析出 0 条、或一个 workflow run 块都读不到，都判红。

退出码
    0 = 对账无缺口；1 = 有缺口；2 = 环境不可用（登记表不可读、workflow 目录缺失等）。
    2 不是通过，调用方必须把 2 当失败处理。

用法
    python3 plugins/scripts/ops/nt_gate_ledger_gate.py                    # 对账（严格）
    python3 plugins/scripts/ops/nt_gate_ledger_gate.py --advisory          # 只报告不判红
    python3 plugins/scripts/ops/nt_gate_ledger_gate.py --json              # 机器可读
    python3 plugins/scripts/ops/nt_gate_ledger_gate.py --selftest          # 合成夹具自证
    python3 plugins/scripts/ops/nt_gate_ledger_gate.py --mutation-check    # 变异探针

**当前定位（2026-10-22 主代理整合后）**：本门是**分诊工具**，不是 CI 阻断腿。
正向缺口（登记门没人跑）已清零：28 条登记表特有的门逐条裁决 —— 10 条零依赖且
`--strict` 实测 rc=0 ⇒ 补了 CI 腿；18 条写入豁免表并写明「谁负责」
（`plugins/scripts/ops/gate-ci-exemptions.tsv`）。
反向缺口（CI 在跑但未登记进门登记表）仍有 30 条 ⇒ 在补登记完成前，
本门恒红 ⇒ **不作 CI 阻断腿**（仓纪律：恒红的门 = 没有门）。
它由 `plugins/scripts/ops/nt_domain_readout.py` 在读数面里跑（每轮迭代的第 1 步）。
反向清零后本门才升级为阻断腿，并登记进 `plugins/scripts/gate-registry.tsv`。

"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import tempfile
from dataclasses import dataclass, field

# 仓库根：本文件在 plugins/scripts/ops/ 下，需剥四层。
REPO_ROOT = os.path.dirname(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
)
DEFAULT_REGISTRY = os.path.join(REPO_ROOT, "plugins", "scripts", "gate-registry.tsv")
DEFAULT_WORKFLOWS = os.path.join(REPO_ROOT, ".github", "workflows")
DEFAULT_EXEMPTIONS = os.path.join(REPO_ROOT, "plugins", "scripts", "ops", "gate-ci-exemptions.tsv")
DEFAULT_BASELINE = os.path.join(REPO_ROOT, "plugins", "scripts", "ops", "gate-ledger-baseline.txt")

# 脚本引用识别：仓内脚本路径（plugins/scripts/... 或等价的 scripts/...）。
# 前置否定断言避免把更长路径的后缀当独立引用。
SCRIPT_REF_RE = re.compile(
    r"(?<![\w./-])((?:plugins/)?scripts/(?:ops/)?[A-Za-z0-9_./-]+\.(?:mjs|sh|py))"
)

# 门语义：门旗标（脚本支持严格/自证形态）
FLAG_RE = re.compile(r"--(?:check|strict|selftest)\b")
# 门语义：红退出码（脚本会阻断）
RED_EXIT_RE = re.compile(
    r"(?:\bexit\s+1\b|\bsys\.exit\(1\)|\bprocess\.exit\(1\)|"
    r"\bprocess\.exitCode\s*=\s*1\b|\breturn\s+1\b)"
)


# --------------------------------------------------------------------------
# 数据结构
# --------------------------------------------------------------------------
@dataclass
class RegistryEntry:
    """门登记表里的一行。"""

    path: str
    line: int
    cls: str
    raw: str


@dataclass
class ExemptionEntry:
    """豁免表里的一行。"""

    path: str
    line: int
    reason: str
    owner: str
    date: str
    columns: int


@dataclass
class CiRef:
    """CI 里的一次脚本引用。"""

    path: str
    workflow: str
    line: int


@dataclass
class Gap:
    """一条判红缺口。"""

    kind: str
    path: str
    where: str
    detail: str
    fix: str


@dataclass
class Advisory:
    """一条不判红的观察项。"""

    kind: str
    path: str
    detail: str


@dataclass
class Ctx:
    """一次对账的全部输入。"""

    repo_root: str
    registry_path: str
    workflows_dir: str
    exemptions_path: str
    registry: list[RegistryEntry] = field(default_factory=list)
    exemptions: list[ExemptionEntry] = field(default_factory=list)
    ci_refs: dict[str, list[CiRef]] = field(default_factory=dict)
    ci_refs_wide: dict[str, list[CiRef]] = field(default_factory=dict)
    # 间接覆盖：CI 直接跑的脚本里引用到的其它仓内脚本（经聚合器 ⇒ 门也间接在 CI 里）
    ci_refs_transitive: dict[str, list[str]] = field(default_factory=dict)
    run_blocks: int = 0
    workflow_files: list[str] = field(default_factory=list)


@dataclass
class Result:
    """一次对账的结论。"""

    gaps: list[Gap] = field(default_factory=list)
    advisories: list[Advisory] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)
    forward_gaps: int = 0
    reverse_gaps: int = 0
    exempt_gaps: int = 0

    @property
    def ok(self) -> bool:
        return not self.gaps


class EnvError(Exception):
    """环境不可用（退出码 2）。"""


# --------------------------------------------------------------------------
# 解析
# --------------------------------------------------------------------------
def normalize_script_path(path: str) -> str:
    """把 CI 里可能出现的 scripts/... 归一到 plugins/scripts/...。

    CI 的工作目录是仓库根，而仓内脚本统一在 plugins/scripts/ 下；
    历史引用里存在不带 plugins/ 前缀的写法，归一后才不会漏配。
    """
    if path.startswith("scripts/"):
        return "plugins/" + path
    return path


def parse_registry(path: str) -> list[RegistryEntry]:
    """读门登记表。空行与以 # 开头的注释行跳过。"""
    entries: list[RegistryEntry] = []
    with open(path, encoding="utf-8") as fh:
        for lineno, raw in enumerate(fh, 1):
            line = raw.rstrip("\n").rstrip("\r")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            cols = line.split("\t")
            gate = cols[0].strip()
            cls = cols[1].strip() if len(cols) > 1 else ""
            entries.append(RegistryEntry(path=gate, line=lineno, cls=cls, raw=line))
    return entries


def parse_exemptions(path: str) -> list[ExemptionEntry]:
    """读豁免表。文件不存在视为「没有任何豁免」，不算环境不可用。"""
    entries: list[ExemptionEntry] = []
    if not os.path.isfile(path):
        return entries
    with open(path, encoding="utf-8") as fh:
        for lineno, raw in enumerate(fh, 1):
            line = raw.rstrip("\n").rstrip("\r")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            cols = line.split("\t")
            gate = cols[0].strip()
            reason = cols[1].strip() if len(cols) > 1 else ""
            owner = cols[2].strip() if len(cols) > 2 else ""
            date = cols[3].strip() if len(cols) > 3 else ""
            entries.append(
                ExemptionEntry(
                    path=gate,
                    line=lineno,
                    reason=reason,
                    owner=owner,
                    date=date,
                    columns=len(cols),
                )
            )
    return entries


def iter_run_blocks(text: str) -> list[list[tuple[int, str]]]:
    """逐行切出 workflow 里的 run 块。

    只认「run:」键；块体是比该键缩进更深的行。带短横线的形态（- run: |）
    的块体缩进门槛取短横线所在列，避免正文与键同列时被整块漏掉。
    返回值是 [(行号, 行文本)] 的列表，每个 run 块一个列表。
    这是 YAML 的行级近似，不解析 YAML 语义（边界见文件末尾的说明）。
    """
    lines = text.splitlines()
    blocks: list[list[tuple[int, str]]] = []
    i = 0
    while i < len(lines):
        m = re.match(r"^(\s*)(- )?run\s*:\s*(.*)$", lines[i])
        if not m:
            i += 1
            continue
        dash_indent = len(m.group(1))
        key_indent = dash_indent + (2 if m.group(2) else 0)
        floor = dash_indent if m.group(2) else key_indent
        block: list[tuple[int, str]] = [(i + 1, m.group(3))]
        i += 1
        while i < len(lines):
            raw = lines[i]
            if not raw.strip():
                block.append((i + 1, raw))
                i += 1
                continue
            indent = len(raw) - len(raw.lstrip(" "))
            if indent <= floor:
                break
            block.append((i + 1, raw))
            i += 1
        blocks.append(block)
    return blocks


def collect_ci_refs(workflows_dir: str) -> tuple[dict[str, list[CiRef]], dict[str, list[CiRef]], int, list[str]]:
    """扫 workflow，收集脚本引用。

    返回 (窄口径引用表, 宽口径引用表, run 块数, workflow 文件名列表)。
    窄口径 = run 块正文里出现的引用（真正的 CI 腿）；
    宽口径 = 整个 workflow 文本里出现的引用（含注释行与被注释掉的命令行），
    宽口径只用于口径对账与解释读数差异，不参与判红。
    """
    narrow: dict[str, list[CiRef]] = {}
    wide: dict[str, list[CiRef]] = {}
    block_count = 0
    files: list[str] = []
    if not os.path.isdir(workflows_dir):
        raise EnvError(f"workflow 目录不存在：{workflows_dir}")
    for fn in sorted(os.listdir(workflows_dir)):
        if not fn.endswith((".yml", ".yaml")):
            continue
        full = os.path.join(workflows_dir, fn)
        if not os.path.isfile(full):
            continue
        files.append(fn)
        with open(full, encoding="utf-8", errors="replace") as fh:
            text = fh.read()
        for lineno, line in enumerate(text.splitlines(), 1):
            for m in SCRIPT_REF_RE.finditer(line):
                p = normalize_script_path(m.group(1))
                wide.setdefault(p, []).append(CiRef(path=p, workflow=fn, line=lineno))
        for block in iter_run_blocks(text):
            block_count += 1
            for lineno, line in block:
                for m in SCRIPT_REF_RE.finditer(line):
                    p = normalize_script_path(m.group(1))
                    narrow.setdefault(p, []).append(CiRef(path=p, workflow=fn, line=lineno))
    return narrow, wide, block_count, files


# --------------------------------------------------------------------------
# 门语义判定
# --------------------------------------------------------------------------
def looks_like_gate(path: str) -> bool:
    """第一层：名字启发式（保守）。

    basename 以 check- 开头；或路径在 plugins/scripts/ops/ 下且 basename 以 nt_ 开头。
    probes 目录（注入探针）不是门本身，名字启发式天然不覆盖它。
    """
    base = os.path.basename(path)
    if base.startswith("check-"):
        return True
    if path.startswith("plugins/scripts/ops/") and base.startswith("nt_"):
        return True
    return False


def script_semantics(repo_root: str, path: str) -> tuple[bool, bool, str]:
    """第二层：读脚本正文，判门语义。

    返回 (有门旗标, 有红退出码, 说明)。文件读不到时返回 (False, False, 说明)。
    """
    full = os.path.join(repo_root, path)
    if not os.path.isfile(full):
        return False, False, "脚本文件在仓内不存在，无法读其语义"
    try:
        with open(full, encoding="utf-8", errors="replace") as fh:
            text = fh.read()
    except OSError as exc:
        return False, False, f"脚本文件不可读：{exc}"
    has_flag = bool(FLAG_RE.search(text))
    has_red = bool(RED_EXIT_RE.search(text))
    if has_flag and has_red:
        return True, True, "有门旗标且有红退出码语义"
    if has_flag:
        return True, False, "有门旗标但未见红退出码语义（疑似只报告不阻断）"
    if has_red:
        return False, True, "有红退出码语义（会阻断 CI）但无门旗标"
    return False, False, "未见门旗标，也未见红退出码语义"


# --------------------------------------------------------------------------
# 判据
# --------------------------------------------------------------------------
def check_antivacuity(ctx: Ctx) -> list[Gap]:
    """防空转：判据没有输入就不算通过。"""
    gaps: list[Gap] = []
    if not ctx.registry:
        gaps.append(
            Gap(
                kind="防空转",
                path=ctx.registry_path,
                where=rel(ctx.registry_path, ctx.repo_root),
                detail="门登记表解析出 0 条",
                fix="登记表被清空或格式变了，本门无从判定；恢复登记表",
            )
        )
    if ctx.run_blocks == 0:
        gaps.append(
            Gap(
                kind="防空转",
                path=ctx.workflows_dir,
                where=rel(ctx.workflows_dir, ctx.repo_root),
                detail="一个 workflow run 块都读不到（目录里可能没有 yml，或格式变了）",
                fix="检查 .github/workflows 是否存在；本门读不到 run 块时不能假装通过",
            )
        )
    return gaps


def check_forward(ctx: Ctx) -> list[Gap]:
    """正向：登记表里的每条门，必须被 CI 引用，或在豁免表里有条目。"""
    gaps: list[Gap] = []
    ci_paths = set(ctx.ci_refs)
    # 间接覆盖也算接线：CI 跑的聚合器（如 nt_arch_audit.py）会跑到它们
    ci_paths |= set(ctx.ci_refs_transitive)
    exempt_paths = {e.path for e in ctx.exemptions}
    for entry in ctx.registry:
        if entry.path in ci_paths or entry.path in exempt_paths:
            continue
        where = f"{rel(ctx.registry_path, ctx.repo_root)}:{entry.line}"
        cls = entry.cls or "未标注 class"
        gaps.append(
            Gap(
                kind="正向-未接CI",
                path=entry.path,
                where=where,
                detail=f"已登记（class={cls}），但没有任何 workflow 的 run 块引用它，豁免表也无条目",
                fix=f"给 {entry.path} 补一条 CI 腿，或在 {rel(ctx.exemptions_path, ctx.repo_root)} 增行并写明理由",
            )
        )
    return gaps


def check_reverse(ctx: Ctx) -> list[Gap]:
    """反向：CI 里被引用且像门的脚本，必须已登记或已豁免。

    拿不准的只进 advisory，不判红。
    """
    gaps: list[Gap] = []
    registered = {e.path for e in ctx.registry}
    exempt_paths = {e.path for e in ctx.exemptions}
    for path in sorted(ctx.ci_refs):
        if path in registered or path in exempt_paths:
            continue
        refs = ctx.ci_refs[path]
        where = f"{refs[0].workflow}:{refs[0].line}"
        if not looks_like_gate(path):
            reasons = []
            base = os.path.basename(path)
            if path.startswith("plugins/scripts/probes/"):
                reasons.append("它是注入探针，不是门本身")
            if base.startswith("check_"):
                reasons.append("basename 用下划线形态 check_，未被名字启发式覆盖")
            if not reasons:
                reasons.append("basename 不以 check- 开头，且不在 plugins/scripts/ops/ 下")
            ctx.advisories.append(
                Advisory(
                    kind="反向-名字启发式未命中",
                    path=path,
                    detail=f"{where}；" + "；".join(reasons) + "；若它确实是门，请登记或扩启发式",
                )
            )
            continue
        has_flag, has_red, note = script_semantics(ctx.repo_root, path)
        if has_flag and has_red:
            gaps.append(
                Gap(
                    kind="反向-未登记",
                    path=path,
                    where=where,
                    detail="CI 在跑，但既不在门登记表、也不在豁免表；门语义：" + note,
                    fix=f"把它登记进 {rel(ctx.registry_path, ctx.repo_root)}，或在 {rel(ctx.exemptions_path, ctx.repo_root)} 增行并写明理由",
                )
            )
        elif has_red:
            gaps.append(
                Gap(
                    kind="反向-未登记",
                    path=path,
                    where=where,
                    detail="CI 在跑，但既不在门登记表、也不在豁免表；门语义：" + note,
                    fix=f"把它登记进 {rel(ctx.registry_path, ctx.repo_root)}，或在 {rel(ctx.exemptions_path, ctx.repo_root)} 增行并写明理由",
                )
            )
        else:
            ctx.advisories.append(
                Advisory(
                    kind="反向-门语义存疑",
                    path=path,
                    detail=f"{where}；{note}；拿不准，按保守口径不判红，请人工确认是否门",
                )
            )
    return gaps


def check_exemption_integrity(ctx: Ctx) -> list[Gap]:
    """豁免表完整性：理由必填；死豁免与悬空豁免也要判红。"""
    gaps: list[Gap] = []
    registered = {e.path for e in ctx.registry}
    ci_paths = set(ctx.ci_refs)
    for entry in ctx.exemptions:
        where = f"{rel(ctx.exemptions_path, ctx.repo_root)}:{entry.line}"
        if not entry.reason:
            gaps.append(
                Gap(
                    kind="豁免-理由为空",
                    path=entry.path,
                    where=where,
                    detail="豁免行没有理由；本表不是「什么都往里塞」的桶",
                    fix="写明为什么该门不接 CI 腿；或删掉这一行",
                )
            )
        if entry.path in registered and entry.path in ci_paths:
            gaps.append(
                Gap(
                    kind="豁免-死豁免",
                    path=entry.path,
                    where=where,
                    detail="该门既已登记在门登记表、又被 CI 引用，豁免已无意义",
                    fix="删掉这一行豁免",
                )
            )
        elif entry.path not in registered and not os.path.isfile(
            os.path.join(ctx.repo_root, entry.path)
        ):
            gaps.append(
                Gap(
                    kind="豁免-悬空",
                    path=entry.path,
                    where=where,
                    detail="豁免指向的路径既不在门登记表、仓内也没有这个文件",
                    fix="删掉这一行豁免，或把路径改对",
                )
            )
    return gaps


# 判据集合。变异探针通过替换这个元组来摘掉某条判据。
JUDGEMENT_CHECKS = (
    check_antivacuity,
    check_forward,
    check_reverse,
    check_exemption_integrity,
)


def evaluate(ctx: Ctx, checks=JUDGEMENT_CHECKS) -> Result:
    """跑一遍全部判据。checks 可替换（变异探针用）。"""
    result = Result()
    ctx.advisories = []
    for check in checks:
        for gap in check(ctx):
            if gap.kind.startswith("正向"):
                result.forward_gaps += 1
            elif gap.kind.startswith("反向"):
                result.reverse_gaps += 1
            else:
                result.exempt_gaps += 1
            result.gaps.append(gap)
    result.advisories = list(ctx.advisories)
    return result


# --------------------------------------------------------------------------
# 上下文装配
# --------------------------------------------------------------------------
def rel(path: str, root: str | None = None) -> str:
    """尽量显示仓库相对路径（读数更好认）。"""
    base = root or REPO_ROOT
    try:
        return os.path.relpath(path, base)
    except ValueError:
        return path


def build_ctx(
    repo_root: str,
    registry_path: str,
    workflows_dir: str,
    exemptions_path: str,
) -> Ctx:
    """装配一次对账的输入。任何不可读都抛 EnvError（退出码 2）。"""
    ctx = Ctx(
        repo_root=repo_root,
        registry_path=registry_path,
        workflows_dir=workflows_dir,
        exemptions_path=exemptions_path,
    )
    if not os.path.isfile(registry_path):
        raise EnvError(f"门登记表不存在：{registry_path}")
    try:
        ctx.registry = parse_registry(registry_path)
    except OSError as exc:
        raise EnvError(f"门登记表不可读：{registry_path}：{exc}") from exc
    try:
        ctx.exemptions = parse_exemptions(exemptions_path)
    except OSError as exc:
        raise EnvError(f"豁免表不可读：{exemptions_path}：{exc}") from exc
    try:
        narrow, wide, block_count, files = collect_ci_refs(workflows_dir)
    except OSError as exc:
        raise EnvError(f"workflow 目录不可读：{workflows_dir}：{exc}") from exc
    ctx.ci_refs = narrow
    ctx.ci_refs_wide = wide
    ctx.run_blocks = block_count
    ctx.workflow_files = files
    ctx.ci_refs_transitive = collect_transitive_refs(repo_root, narrow)
    return ctx


def collect_transitive_refs(repo_root: str, ci_refs: dict) -> dict:
    """**间接覆盖**：CI 直接跑的脚本里引用到的其它仓内脚本。

    为什么需要这一层（2026-10-22 主代理整合时实测）：
    `nt_arch_audit.py` 本身在 CI 里跑，它又跑 `check-naming.sh` / `check-doc-drift.sh`
    等 12 道门 ⇒ 那 12 道门**间接在 CI 里**。
    只看「workflow 直接引用」会把它们误判成「没人跑」
    （本仓已记的教训：同名不同路径、传递覆盖，都是按字面比对翻的车）。

    口径：只展开**一层**（CI 跑的脚本 → 它引用的脚本），
    且被引用脚本必须在仓内真实存在 ⇒ 宁可漏判不误判。
    """
    out: dict[str, list[str]] = {}
    for path in ci_refs:
        full = os.path.join(repo_root, path)
        if not os.path.isfile(full):
            continue
        try:
            with open(full, encoding="utf-8", errors="ignore") as fh:
                text = fh.read()
        except OSError:
            continue
        for m in SCRIPT_REF_RE.finditer(text):
            ref = m.group(1)
            if ref.startswith("scripts/"):
                ref = "plugins/" + ref
            if not os.path.isfile(os.path.join(repo_root, ref)):
                continue
            out.setdefault(ref, [])
            if path not in out[ref]:
                out[ref].append(path)
    return out


# --------------------------------------------------------------------------
# 报告
# --------------------------------------------------------------------------
def print_report(ctx: Ctx, result: Result, advisory_mode: bool) -> None:
    """打印读数、缺口与 advisory。"""
    registered = {e.path for e in ctx.registry}
    ci_paths = set(ctx.ci_refs)
    wide_paths = set(ctx.ci_refs_wide)
    injectable = sum(1 for e in ctx.registry if e.cls == "injectable")
    opaque = sum(1 for e in ctx.registry if e.cls == "opaque")
    print("=== 门登记 与 CI 双向对账门 ===")
    print()
    print("读数")
    print(
        f"  门登记表 {rel(ctx.registry_path, ctx.repo_root)}：{len(ctx.registry)} 条"
        f"（injectable {injectable} / opaque {opaque}）"
    )
    print(
        f"  CI 引用（run 块正文，仓内 scripts）：{len(ci_paths)} 个脚本，"
        f"分布在 {len(ctx.workflow_files)} 个 workflow，共 {ctx.run_blocks} 个 run 块"
    )
    print(
        f"  宽口径（workflow 全文，含注释行与被注释掉的命令行）：{len(wide_paths)} 个"
        f"（只用于口径对账，不参与判红）"
    )
    print(f"  交集（既登记又在 CI 跑）：{len(registered & ci_paths)}")
    print(f"  豁免表 {rel(ctx.exemptions_path, ctx.repo_root)}：{len(ctx.exemptions)} 条")
    print()

    groups = [
        ("正向（登记表 -> CI）：每条登记门必须被 CI 引用，或在豁免表里有条目", "正向"),
        ("反向（CI -> 登记表）：CI 跑且像门的脚本必须已登记或已豁免", "反向"),
        ("豁免表完整性与防空转", "其他"),
    ]
    for title, prefix in groups:
        print(title)
        if prefix == "正向":
            picked = [g for g in result.gaps if g.kind.startswith("正向")]
        elif prefix == "反向":
            picked = [g for g in result.gaps if g.kind.startswith("反向")]
        else:
            picked = [
                g
                for g in result.gaps
                if not g.kind.startswith("正向") and not g.kind.startswith("反向")
            ]
        if not picked:
            print("  无缺口")
            print()
            continue
        for idx, gap in enumerate(picked, 1):
            print(f"  {idx}. [{gap.kind}] {gap.path}")
            print(f"     位置 {gap.where}")
            print(f"     实况 {gap.detail}")
            print(f"     处置 {gap.fix}")
        print()

    if result.advisories:
        print(f"advisory（不判红，共 {len(result.advisories)} 条）")
        for item in result.advisories:
            print(f"  - [{item.kind}] {item.path}")
            print(f"     {item.detail}")
        print()

    total = len(result.gaps)
    if advisory_mode:
        print(
            f"ADVISORY：发现 {total} 条缺口（正向 {result.forward_gaps} / "
            f"反向 {result.reverse_gaps} / 豁免与防空转 {result.exempt_gaps}）。"
        )
        print("advisory 模式不判红，这不等于合规。")
        return
    if total:
        print(
            f"FAIL: {total} 条缺口"
            f"（正向 {result.forward_gaps} / 反向 {result.reverse_gaps} / "
            f"豁免与防空转 {result.exempt_gaps}）"
        )
        return
    print("PASS: 登记表与 CI 双向对齐；每条登记门都接了 CI 或有理由豁免，CI 跑的每道门都已登记。")


def load_baseline(path: str) -> dict:
    """读棘轮基线（`forward <n>` / `reverse <n>` 两行 + `#` 注释）。

    为什么要有它（2026-10-22）：本门在「缺口收敛期」里天然是红的
    （反向 30 条待补登记）⇒ 若只有「无缺口才算过」，它永远接不进 CI
    （恒红的门 = 没有门）。仓内既有同款棘轮：装饰符号基线 / `--max-dead` /
    clippy 基线 —— 口径都是「**只许降不许升**」，且基线显式、随清零而收缩。
    """
    out: dict[str, int] = {}
    with open(path, encoding="utf-8") as fh:
        for raw in fh:
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            parts = line.split()
            if len(parts) != 2 or parts[0] not in ("forward", "reverse"):
                raise EnvError(f"基线行格式不对（要 `forward <n>` 或 `reverse <n>`）：{line!r}")
            try:
                out[parts[0]] = int(parts[1])
            except ValueError as exc:
                raise EnvError(f"基线不是整数：{line!r}") from exc
    for key in ("forward", "reverse"):
        if key not in out:
            raise EnvError(f"基线缺 {key} 段：{path}")
    return out


def print_json(ctx: Ctx, result: Result) -> None:
    """机器可读输出。"""
    payload = {
        "registry_entries": len(ctx.registry),
        "ci_scripts_narrow": len(ctx.ci_refs),
        "ci_scripts_wide": len(ctx.ci_refs_wide),
        "run_blocks": ctx.run_blocks,
        "exemptions": len(ctx.exemptions),
        "gaps": [
            {"kind": g.kind, "path": g.path, "where": g.where, "detail": g.detail, "fix": g.fix}
            for g in result.gaps
        ],
        "advisories": [
            {"kind": a.kind, "path": a.path, "detail": a.detail} for a in result.advisories
        ],
        "verdict": "pass" if result.ok else "fail",
    }
    print(json.dumps(payload, ensure_ascii=False, indent=2))


# --------------------------------------------------------------------------
# 自证（合成夹具）
# --------------------------------------------------------------------------
def _write(path: str, content: str) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(content)


def make_fixture(root: str) -> dict:
    """搭一套合成夹具，返回各判据的预期结论。

    夹具完全自建，不读也不写真实仓库，所以夹具不会随仓库漂移。
    """
    reg = os.path.join(root, "registry.tsv")
    exempt = os.path.join(root, "exemptions.tsv")
    wf = os.path.join(root, "workflows")
    scripts = os.path.join(root, "plugins", "scripts")
    ops = os.path.join(scripts, "ops")

    _write(
        reg,
        "# 合成夹具：门登记表\n"
        "plugins/scripts/check-alpha.sh\tinjectable\tbash probe\t1\t注\n"
        "plugins/scripts/check-beta.sh\topaque\tx\t1\t注\n",
    )
    _write(
        exempt,
        "# 合成夹具：豁免表\n"
        "plugins/scripts/check-beta.sh\t理由写在这里\treg\t2026-10-22\n",
    )
    _write(os.path.join(scripts, "check-alpha.sh"), "#!/bin/sh\n# --strict\nexit 1\n")
    _write(os.path.join(scripts, "check-orphan.sh"), "#!/bin/sh\n# --strict\nexit 1\n")
    _write(os.path.join(ops, "nt_gamma.py"), "#!/usr/bin/env python3\n# --check\n")
    _write(os.path.join(ops, "nt_reporter.py"), "#!/usr/bin/env python3\n# --check\nprint(1)\n")
    _write(os.path.join(ops, "nt_plain.sh"), "#!/bin/sh\necho hi\n")
    _write(
        os.path.join(wf, "ci.yml"),
        "name: ci\n"
        "jobs:\n"
        "  test:\n"
        "    runs-on: ubuntu-latest\n"
        "    steps:\n"
        "      - name: alpha\n"
        "        run: bash plugins/scripts/check-alpha.sh --strict\n",
    )
    return {
        "root": root,
        "registry": reg,
        "exemptions": exempt,
        "workflows": wf,
        "scripts": scripts,
        "ops": ops,
    }


def _gaps_of(result: Result, kind_prefix: str) -> list[Gap]:
    return [g for g in result.gaps if g.kind.startswith(kind_prefix)]


def _fixture_ctx(fx: dict, registry_text=None, exemptions_text=None, ci_text=None) -> Ctx:
    """按需改写夹具内容并装配上下文。"""
    if registry_text is not None:
        _write(fx["registry"], registry_text)
    if exemptions_text is not None:
        _write(fx["exemptions"], exemptions_text)
    if ci_text is not None:
        _write(os.path.join(fx["workflows"], "ci.yml"), ci_text)
    return build_ctx(fx["root"], fx["registry"], fx["workflows"], fx["exemptions"])


def selftest() -> int:
    """合成夹具自证：死态必须判红，活态必须判绿。

    覆盖三态：死态（有登记门无 CI 腿且无豁免）、活态（都齐）、豁免缺理由态。
    另覆盖反向死态与反向存疑（advisory 不判红）。
    """
    failures: list[str] = []

    def expect(cond: bool, label: str) -> None:
        if cond:
            print(f"  PASS  {label}")
        else:
            print(f"  FAIL  {label}")
            failures.append(label)

    root = tempfile.mkdtemp(prefix="nt-gate-ledger-selftest-")
    try:
        fx = make_fixture(root)

        # ── 棘轮判据自证（2026-10-22）：缺口数超过基线 ⇒ 判红；不超过 ⇒ 绿；基线缺失 ⇒ rc=2
        _base_path = os.path.join(root, "baseline.txt")
        _common = [
            "--registry", fx["registry"],
            "--workflows", fx["workflows"],
            "--exemptions", fx["exemptions"],
            "--repo-root", fx["root"],
        ]
        # 造一个「反向缺口 1 条」的现场：登记表里多一条既没腿也没豁免的门
        _write(
            fx["registry"],
            "# 合成夹具：门登记表\n"
            "plugins/scripts/check-alpha.sh\tinjectable\tbash probe\t1\t注\n"
            "plugins/scripts/check-beta.sh\topaque\tx\t1\t注\n"
            "plugins/scripts/check-orphan.sh\tinjectable\tbash probe\t1\t注\n",
        )
        _write(fx["exemptions"], "# 合成夹具：豁免表\n")
        # 活态：基线覆盖当前缺口数（正向 2）⇒ 收敛期允许
        _write(_base_path, "forward 2\nreverse 5\n")
        rc_ok = main(["--ratchet", "--baseline", _base_path] + _common)
        expect(rc_ok == 0, f"棘轮活态：缺口数未超基线 ⇒ rc=0（实得 {rc_ok}）")
        _write(_base_path, "forward 0\nreverse 0\n")
        rc_bad = main(["--ratchet", "--baseline", _base_path] + _common)
        expect(rc_bad == 1, f"棘轮死态：缺口数超基线 ⇒ rc=1（实得 {rc_bad}）")
        rc_missing = main(
            ["--ratchet", "--baseline", os.path.join(root, "no-such-baseline.txt")] + _common
        )
        expect(
            rc_missing == 2,
            f"棘轮环境态：基线缺失 ⇒ rc=2 不等于通过（实得 {rc_missing}）",
        )
        # 还原夹具，后续状态用例继续用活态登记表
        _write(
            fx["registry"],
            "# 合成夹具：门登记表\n"
            "plugins/scripts/check-alpha.sh\tinjectable\tbash probe\t1\t注\n"
            "plugins/scripts/check-beta.sh\topaque\tx\t1\t注\n",
        )
        _write(
            fx["exemptions"],
            "# 合成夹具：豁免表\n"
            "plugins/scripts/check-beta.sh\t理由写在这里\treg\t2026-10-22\n",
        )

        # 状态一：活态（登记门有 CI 腿，且另一条有理由豁免）⇒ 绿
        ctx = _fixture_ctx(fx)
        res = evaluate(ctx)
        expect(res.ok, "活态：登记门已接 CI、另一条有理由豁免 => 无缺口")
        expect(len(res.gaps) == 0, f"活态：缺口数为 0（实得 {len(res.gaps)}）")

        # 状态二：死态（登记门无 CI 腿且无豁免）⇒ 红
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-alpha.sh\tinjectable\tp\t1\tn\n",
            exemptions_text="# 合成夹具\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: noop\n        run: echo hi\n"
            ),
        )
        res = evaluate(ctx)
        gaps = _gaps_of(res, "正向")
        expect(len(gaps) == 1, f"死态：正向缺口 1 条（实得 {len(gaps)}）")
        expect(
            bool(gaps) and gaps[0].path == "plugins/scripts/check-alpha.sh",
            "死态：正向缺口点名了 check-alpha.sh",
        )
        expect(
            bool(gaps) and ":" in gaps[0].where,
            "死态：正向缺口带 file:line",
        )
        expect(not res.ok, "死态：整体判红")

        # 状态三：豁免缺理由 ⇒ 红
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-beta.sh\topaque\tp\t1\tn\n",
            exemptions_text="# 合成夹具\nplugins/scripts/check-beta.sh\t\t\t\t\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: noop\n        run: echo hi\n"
            ),
        )
        res = evaluate(ctx)
        gaps = _gaps_of(res, "豁免-理由为空")
        expect(len(gaps) == 1, f"豁免缺理由态：空理由缺口 1 条（实得 {len(gaps)}）")
        expect(not res.ok, "豁免缺理由态：整体判红")

        # 状态四：反向死态（CI 跑了一个像门的脚本，既没登记也没豁免）⇒ 红
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-alpha.sh\tinjectable\tp\t1\tn\n",
            exemptions_text="# 合成夹具\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: alpha\n        run: bash plugins/scripts/check-alpha.sh --strict\n"
                "      - name: orphan\n        run: bash plugins/scripts/check-orphan.sh --strict\n"
            ),
        )
        res = evaluate(ctx)
        gaps = _gaps_of(res, "反向")
        expect(len(gaps) == 1, f"反向死态：反向缺口 1 条（实得 {len(gaps)}）")
        expect(
            bool(gaps) and gaps[0].path == "plugins/scripts/check-orphan.sh",
            "反向死态：反向缺口点名了 check-orphan.sh",
        )
        expect(not res.ok, "反向死态：整体判红")

        # 状态五：反向存疑（像门但拿不准语义）⇒ 只进 advisory，不判红
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-alpha.sh\tinjectable\tp\t1\tn\n",
            exemptions_text="# 合成夹具\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: alpha\n        run: bash plugins/scripts/check-alpha.sh --strict\n"
                "      - name: reporter\n        run: python3 plugins/scripts/ops/nt_reporter.py --check\n"
                "      - name: plain\n        run: bash plugins/scripts/ops/nt_plain.sh\n"
            ),
        )
        res = evaluate(ctx)
        expect(res.ok, "反向存疑态：拿不准的脚本不判红")
        expect(
            len(res.advisories) >= 2,
            f"反向存疑态：进了 advisory 列表（实得 {len(res.advisories)} 条）",
        )

        # 状态六：死豁免（既已登记又已接 CI，还写豁免）⇒ 红
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-alpha.sh\tinjectable\tp\t1\tn\n",
            exemptions_text=(
                "# 合成夹具\nplugins/scripts/check-alpha.sh\t理由\treg\t2026-10-22\n"
            ),
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: alpha\n        run: bash plugins/scripts/check-alpha.sh --strict\n"
            ),
        )
        res = evaluate(ctx)
        gaps = _gaps_of(res, "豁免-死豁免")
        expect(len(gaps) == 1, f"死豁免态：死豁免缺口 1 条（实得 {len(gaps)}）")

        # 状态七：环境不可用（登记表不在）⇒ 退出码 2
        missing = os.path.join(root, "no-such-registry.tsv")
        try:
            build_ctx(root, missing, fx["workflows"], fx["exemptions"])
            expect(False, "环境不可用态：登记表缺失应抛 EnvError")
        except EnvError:
            expect(True, "环境不可用态：登记表缺失抛 EnvError（退出码 2）")

        # 状态八：防空转（登记表 0 条）⇒ 红
        ctx = _fixture_ctx(fx, registry_text="# 合成夹具：空表\n")
        res = evaluate(ctx)
        gaps = _gaps_of(res, "防空转")
        expect(len(gaps) >= 1, f"防空转态：登记表为空判红（实得 {len(gaps)} 条防空转缺口）")
    finally:
        shutil.rmtree(root, ignore_errors=True)

    if failures:
        print(f"\nFAIL: {len(failures)} 条自证未通过")
        for item in failures:
            print(f"  - {item}")
        return 1
    print("\nPASS: 自证三态齐备（死态判红 / 活态判绿 / 豁免缺理由判红），另覆盖反向与防空转")
    return 0


# --------------------------------------------------------------------------
# 变异探针
# --------------------------------------------------------------------------
def mutation_check() -> int:
    """变异探针：把判据摘掉，结论必须由红变绿。

    变异在内存里做（替换判据集合），工作树里的文件一个字节都不动。
    """
    failures: list[str] = []
    root = tempfile.mkdtemp(prefix="nt-gate-ledger-mutation-")
    try:
        fx = make_fixture(root)

        # 变异一：摘掉正向判据
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-alpha.sh\tinjectable\tp\t1\tn\n",
            exemptions_text="# 合成夹具\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: noop\n        run: echo hi\n"
            ),
        )
        base = evaluate(ctx)
        mutated = evaluate(
            ctx,
            checks=(check_antivacuity, check_reverse, check_exemption_integrity),
        )
        ok = (not base.ok) and mutated.ok
        print(
            f"  {'PASS' if ok else 'FAIL'}  变异一（摘掉正向判据）："
            f"变异前 {'红' if not base.ok else '绿'}（缺口 {len(base.gaps)}）=> "
            f"变异后 {'绿' if mutated.ok else '红'}（缺口 {len(mutated.gaps)}）"
        )
        if not ok:
            failures.append("变异一：摘掉正向判据后未由红变绿")

        # 变异二：摘掉反向判据
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹架\nplugins/scripts/check-alpha.sh\tinjectable\tp\t1\tn\n",
            exemptions_text="# 合成夹具\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: alpha\n        run: bash plugins/scripts/check-alpha.sh --strict\n"
                "      - name: orphan\n        run: bash plugins/scripts/check-orphan.sh --strict\n"
            ),
        )
        base = evaluate(ctx)
        mutated = evaluate(
            ctx,
            checks=(check_antivacuity, check_forward, check_exemption_integrity),
        )
        ok = (not base.ok) and mutated.ok
        print(
            f"  {'PASS' if ok else 'FAIL'}  变异二（摘掉反向判据）："
            f"变异前 {'红' if not base.ok else '绿'}（缺口 {len(base.gaps)}）=> "
            f"变异后 {'绿' if mutated.ok else '红'}（缺口 {len(mutated.gaps)}）"
        )
        if not ok:
            failures.append("变异二：摘掉反向判据后未由红变绿")

        # 变异三：摘掉豁免完整性判据
        ctx = _fixture_ctx(
            fx,
            registry_text="# 合成夹具\nplugins/scripts/check-beta.sh\topaque\tp\t1\tn\n",
            exemptions_text="# 合成夹具\nplugins/scripts/check-beta.sh\t\t\t\t\n",
            ci_text=(
                "name: ci\njobs:\n  test:\n    steps:\n"
                "      - name: noop\n        run: echo hi\n"
            ),
        )
        base = evaluate(ctx)
        mutated = evaluate(
            ctx,
            checks=(check_antivacuity, check_forward, check_reverse),
        )
        ok = (not base.ok) and mutated.ok
        print(
            f"  {'PASS' if ok else 'FAIL'}  变异三（摘掉豁免完整性判据）："
            f"变异前 {'红' if not base.ok else '绿'}（缺口 {len(base.gaps)}）=> "
            f"变异后 {'绿' if mutated.ok else '红'}（缺口 {len(mutated.gaps)}）"
        )
        if not ok:
            failures.append("变异三：摘掉豁免完整性判据后未由红变绿")
    finally:
        shutil.rmtree(root, ignore_errors=True)

    if failures:
        print(f"\nFAIL: {len(failures)} 条变异证据不成立")
        for item in failures:
            print(f"  - {item}")
        return 1
    print("\nPASS: 三条判据都是承重的（摘掉任一条，结论由红变绿）")
    return 0


# --------------------------------------------------------------------------
# 入口
# --------------------------------------------------------------------------
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="nt_gate_ledger_gate.py",
        description="门登记与 CI 双向对账门（退出码 0 通过 / 1 有缺口 / 2 环境不可用）",
    )
    parser.add_argument("--selftest", action="store_true", help="合成夹具自证（死活两态）")
    parser.add_argument("--mutation-check", action="store_true", help="变异探针（摘掉判据必须由红变绿）")
    parser.add_argument("--advisory", action="store_true", help="只报告不判红（退出码 0，但不代表合规）")
    parser.add_argument("--json", action="store_true", help="机器可读输出")
    parser.add_argument("--registry", default=DEFAULT_REGISTRY, help="门登记表路径")
    parser.add_argument("--workflows", default=DEFAULT_WORKFLOWS, help="workflow 目录")
    parser.add_argument("--exemptions", default=DEFAULT_EXEMPTIONS, help="豁免表路径")
    parser.add_argument(
        "--ratchet",
        action="store_true",
        help="棘轮模式：缺口数不超过基线（forward/reverse）即通过；基线只许降不许升",
    )
    parser.add_argument("--baseline", default=DEFAULT_BASELINE, help="棘轮基线文件路径")
    parser.add_argument(
        "--repo-root",
        default=REPO_ROOT,
        help="仓根（用于解析脚本路径；指向合成夹具仓时用）",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)

    if args.selftest:
        return selftest()
    if args.mutation_check:
        return mutation_check()

    repo_root = os.path.abspath(args.repo_root)
    if not os.path.isdir(args.workflows):
        print(f"BLOCKED: workflow 目录不存在：{args.workflows}（本门无法判定，退出码 2 不等于通过）")
        return 2
    try:
        ctx = build_ctx(repo_root, args.registry, args.workflows, args.exemptions)
    except EnvError as exc:
        print(f"BLOCKED: {exc}（退出码 2 不等于通过）")
        return 2

    result = evaluate(ctx)

    if args.json:
        print_json(ctx, result)
        return 0 if (result.ok or args.advisory) else 1

    print_report(ctx, result, args.advisory)
    if args.advisory:
        return 0
    if result.ok:
        return 0

    # 棘轮模式：缺口数不超过基线即通过（基线只许降不许升）。
    # ⚠️ 这是**明确的过渡口径**，不是「把判据改绿」：缺口仍在报告里点名，
    #    且缺口数一旦超过基线立刻判红（新增缺口 = 红灯）。
    if args.ratchet:
        try:
            base = load_baseline(args.baseline)
        except EnvError as exc:
            print(f"BLOCKED: {exc}（退出码 2 不等于通过）")
            return 2
        except OSError as exc:
            print(f"BLOCKED: 基线不可读：{args.baseline}：{exc}（退出码 2 不等于通过）")
            return 2
        over = []
        if result.forward_gaps > base["forward"]:
            over.append(f"正向 {result.forward_gaps} > 基线 {base['forward']}")
        if result.reverse_gaps > base["reverse"]:
            over.append(f"反向 {result.reverse_gaps} > 基线 {base['reverse']}")
        if not over:
            print(
                f"RATCHET PASS：缺口数未超基线（正向 {result.forward_gaps}/{base['forward']}、"
                f"反向 {result.reverse_gaps}/{base['reverse']}）⇒ 收敛期允许；"
                f"基线只许降不许升，缺口清零后请把基线改成 0 并切回默认判据。"
            )
            return 0
        print(f"RATCHET FAIL：缺口数超过基线（{'；'.join(over)}）⇒ 新增缺口判红")
        return 1
    return 1


if __name__ == "__main__":
    sys.exit(main())
