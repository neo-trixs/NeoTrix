#!/usr/bin/env python3
"""nt_readiness_parity.py — 加权就绪度分门（功能矩阵 → 百分制 → 退出码）。

回答的问题
----------
某个技能/插件离目标形态还差多远，而且**差在哪个区域最致命**。

口径（对标 Jakeschincariol/replica-skill 的 features.csv 口径，只取口径不取代码）
------------------------------------------------------------------------------
输入一份 CSV（首行表头）。必需列：area, feature, priority, original, current；
可选列：note（证据指针：哪道门 / 哪个提交 / 哪条 e2e 断言）。

- priority 取值 must / should / could，权重 3 / 2 / 1。
  未知取值**直接报错**，不静默当 0：静默会把矩阵自身的错误藏起来，
  让一个坏矩阵看起来像「差得少」。
- original 取值 yes / no。original=no 的行**整行排除**：不计分、不进分母。
  语义是「我额外做的」，额外做的事不该拉低就绪度分。
- current 取值 yes / partial / no，credit 依次 1.0 / 0.5 / 0.0。
- 总分 = 100 * Σ(权重 × credit) / Σ(权重)；按 area 用同一口径聚合，
  **最弱 area 排最前**（差得最狠的那块决定「先修哪个」）。
- 阈值比较用**显示口径**（保留一位小数的百分制），避免出现
  「打印 100.0% 却退出码 1」这种自相矛盾。

退出码
------
0  通过。给了 --fail-under 时表示总分不低于阈值；没给时只打印不判。
1  总分低于 --fail-under 阈值。
2  用法错误，或输入矩阵非法（缺列、非法枚举值、空表、无可计分行）。

用法
----
    python3 plugins/scripts/ops/nt_readiness_parity.py matrix.csv
    python3 plugins/scripts/ops/nt_readiness_parity.py matrix.csv --fail-under 80
    python3 plugins/scripts/ops/nt_readiness_parity.py matrix.csv --json
    python3 plugins/scripts/ops/nt_readiness_parity.py --selftest

自证
----
--selftest 在临时目录合成夹具，逐条打印 PASS 与其实际值（不是只印总数）：
活态 / 死态 / 排除态（含「排除规则真的在起作用」的变异探针）/
坏输入（未知 priority 必须 rc=2 且错误信息点名行号），外加 partial 计分
与区域排序两条。任一条判不对 ⇒ rc=1，不得当绿。
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from typing import Any, Sequence

# ── 口径常量 ────────────────────────────────────────────────────
#: priority → 权重。must 不可缺，should 重要，could 锦上添花。
WEIGHTS: dict[str, int] = {"must": 3, "should": 2, "could": 1}

#: current → credit（达成度）。
CREDIT: dict[str, float] = {"yes": 1.0, "partial": 0.5, "no": 0.0}

#: original → 是否计入。no = 我额外做的，整行排除。
ORIGINALS: dict[str, bool] = {"yes": True, "no": False}

REQUIRED_COLUMNS: tuple[str, ...] = ("area", "feature", "priority", "original", "current")
OPTIONAL_COLUMNS: tuple[str, ...] = ("note",)

#: 退出码。
EXIT_OK = 0
EXIT_BELOW_THRESHOLD = 1
EXIT_USAGE = 2


# ── 数据结构 ────────────────────────────────────────────────────
@dataclass(frozen=True)
class Row:
    """一行矩阵（已通过取值校验）。"""

    line: int
    area: str
    feature: str
    priority: str
    original: str
    current: str
    note: str = ""

    @property
    def weight(self) -> int:
        return WEIGHTS[self.priority]

    @property
    def credit(self) -> float:
        return CREDIT[self.current]

    @property
    def included(self) -> bool:
        """original=no 的行不参与计分，也不进分母。"""
        return ORIGINALS[self.original]


@dataclass(frozen=True)
class Problem:
    """矩阵自身的一处错误（判据没生效，必须显形）。"""

    line: int
    message: str

    def render(self) -> str:
        return f"第 {self.line} 行: {self.message}"


@dataclass
class AreaScore:
    """一个 area 的聚合分。"""

    area: str
    score: float
    weight_total: int
    credit_total: float
    items: int
    gaps: int


@dataclass
class Result:
    """一次完整算分的结果。"""

    overall: float
    weight_total: int
    credit_total: float
    items_scored: int
    items_excluded: int
    areas: list[AreaScore] = field(default_factory=list)
    gaps: list[Row] = field(default_factory=list)
    excluded: list[Row] = field(default_factory=list)


class MatrixError(Exception):
    """输入矩阵不合法（缺列 / 空表 / 非法取值 / 无可计分行）。"""


# ── 解析 ────────────────────────────────────────────────────────
def _cell(value: str | None) -> str:
    return (value or "").strip()


def _norm_enum(value: str) -> str:
    """枚举列取值归一（去空白 + 小写）；列名与取值都允许大小写混写。"""
    return value.strip().lower()


def parse_rows(lines: Sequence[str], source: str = "<input>") -> tuple[list[Row], list[Problem]]:
    """把 CSV 文本行解析成 (有效行, 问题清单)。

    解析不抛异常收集问题：一次把所有坏行点出来，比遇到第一行就退出有用。
    """
    reader = csv.reader(lines)
    try:
        header = next(reader)
    except StopIteration:
        raise MatrixError(f"{source}: 文件为空（缺表头）") from None

    names = [_norm_enum(h) for h in header]
    missing = [c for c in REQUIRED_COLUMNS if c not in names]
    if missing:
        raise MatrixError(f"{source}: 缺少必需列 {', '.join(missing)}（表头: {', '.join(header)}）")

    index = {name: i for i, name in enumerate(names)}
    rows: list[Row] = []
    problems: list[Problem] = []
    prev_end = reader.line_num  # 表头末行行号

    for record in reader:
        if not record or all(not c.strip() for c in record):
            continue  # 空行跳过
        # reader.line_num 是**记录末行**的物理行号（带引号的多行字段会让它 > 记录起始行）。
        # 报错要指到人眼睛看到的那一行 ⇒ 取上一条记录的行号 + 1 作为本记录起始行。
        line = prev_end + 1
        prev_end = reader.line_num

        def get(col: str) -> str:
            i = index[col]
            return record[i] if i < len(record) else ""

        area = _cell(get("area"))
        feature = _cell(get("feature"))
        priority = _norm_enum(get("priority"))
        original = _norm_enum(get("original"))
        current = _norm_enum(get("current"))
        # note 是可选列：表里有就取，没有就空串（OPTIONAL_COLUMNS 声明允许哪些列可选）。
        note = _cell(get("note")) if ("note" in index and "note" in OPTIONAL_COLUMNS) else ""

        if not area:
            problems.append(Problem(line, "area 为空"))
            continue
        if not feature:
            problems.append(Problem(line, "feature 为空"))
            continue
        if priority not in WEIGHTS:
            problems.append(
                Problem(line, f"priority 非法值 {_cell(get('priority'))!r}（允许 {', '.join(WEIGHTS)}）")
            )
            continue
        if original not in ORIGINALS:
            problems.append(
                Problem(line, f"original 非法值 {_cell(get('original'))!r}（允许 {', '.join(ORIGINALS)}）")
            )
            continue
        if current not in CREDIT:
            problems.append(
                Problem(line, f"current 非法值 {_cell(get('current'))!r}（允许 {', '.join(CREDIT)}）")
            )
            continue

        rows.append(Row(line, area, feature, priority, original, current, note))

    return rows, problems


# ── 算分 ────────────────────────────────────────────────────────
def _pct(credit_total: float, weight_total: int) -> float:
    """加权百分制，保留一位小数。"""
    if weight_total <= 0:
        return 0.0
    return round(100.0 * credit_total / weight_total, 1)


def score_rows(rows: Sequence[Row], excluded: Sequence[Row] = ()) -> Result:
    """按口径算分。rows 为参与计分的行，excluded 为被 original=no 排除的行。"""
    included = [r for r in rows if r.included]
    weight_total = sum(r.weight for r in included)
    credit_total = sum(r.weight * r.credit for r in included)

    by_area: dict[str, list[Row]] = {}
    for r in included:
        by_area.setdefault(r.area, []).append(r)

    areas: list[AreaScore] = []
    for area, items in by_area.items():
        a_weight = sum(r.weight for r in items)
        a_credit = sum(r.weight * r.credit for r in items)
        areas.append(
            AreaScore(
                area=area,
                score=_pct(a_credit, a_weight),
                weight_total=a_weight,
                credit_total=round(a_credit, 3),
                items=len(items),
                gaps=sum(1 for r in items if r.credit < 1.0),
            )
        )

    # 最弱 area 排最前；同分按 area 名排序，保证输出稳定可复现。
    areas.sort(key=lambda a: (a.score, a.area))

    # 缺口清单按建造顺序：权重降序 → credit 升序（partial 先于 no）→ area、feature。
    gaps = sorted(
        (r for r in included if r.credit < 1.0),
        key=lambda r: (-r.weight, r.credit, r.area, r.feature),
    )
    excluded_rows = sorted(
        (r for r in excluded if not r.included), key=lambda r: (r.area, r.feature)
    )

    return Result(
        overall=_pct(credit_total, weight_total),
        weight_total=weight_total,
        credit_total=round(credit_total, 3),
        items_scored=len(included),
        items_excluded=len(excluded_rows),
        areas=areas,
        gaps=gaps,
        excluded=excluded_rows,
    )


def compute(
    lines: Sequence[str], source: str = "<input>"
) -> tuple[Result | None, list[Problem], str | None]:
    """解析 + 算分。

    返回 (结果, 问题清单, 致命错误说明)：
    - 致命错误（缺列 / 空表）⇒ 结果为 None，第三项是错误说明；
    - 矩阵有坏行 ⇒ 结果为 None，问题清单非空（逐条点名行号）；
    - 正常 ⇒ 结果非空，两个后两项为空。
    """
    try:
        rows, problems = parse_rows(lines, source)
    except MatrixError as exc:
        return None, [], str(exc)

    if problems:
        return None, problems, None

    included = [r for r in rows if r.included]
    if not included:
        return None, [], f"{source}: 没有任何可计分的行（全部 original=no 或表内无数据行）"

    excluded = [r for r in rows if not r.included]
    return score_rows(included, excluded), [], None


# ── 输出 ────────────────────────────────────────────────────────
def render_text(result: Result, threshold: float | None) -> str:
    lines: list[str] = []
    lines.append(f"就绪度分（加权）: {result.overall:.1f}%")
    lines.append(
        f"  计分项 {result.items_scored} 项（权重和 {result.weight_total}，加权得分 {result.credit_total:g}）"
        f" / 排除行 {result.items_excluded} 项"
    )
    if threshold is None:
        lines.append("  阈值: 未指定（只打印不判）")
    elif result.overall >= threshold:
        lines.append(f"  阈值 {threshold:g}%: 达标")
    else:
        lines.append(f"  阈值 {threshold:g}%: 未达标")
    lines.append("")
    lines.append("区域分（最弱在前）:")
    if not result.areas:
        lines.append("  （无）")
    for a in result.areas:
        lines.append(
            f"  {a.score:6.1f}%  {a.area}"
            f"（权重和 {a.weight_total}，得分 {a.credit_total:g}，{a.items} 项，缺口 {a.gaps} 项）"
        )
    if result.gaps:
        lines.append("")
        lines.append("缺口（按建造顺序：权重降序，partial 先于 no）:")
        for r in result.gaps:
            note = f"  // {r.note}" if r.note else ""
            lines.append(f"  [{r.priority}] {r.area} / {r.feature}  当前={r.current}{note}")
    if result.excluded:
        lines.append("")
        lines.append("排除行（original=no，不计分）:")
        for r in result.excluded:
            note = f"  // {r.note}" if r.note else ""
            lines.append(f"  {r.area} / {r.feature}  当前={r.current}{note}")
    return "\n".join(lines)


def render_json(
    result: Result | None,
    threshold: float | None,
    source: str,
    problems: Sequence[Problem] = (),
    fatal: str | None = None,
) -> str:
    payload: dict[str, Any] = {
        "source": source,
        "overall": None,
        "areas": [],
        "gaps": [],
        "excluded": [],
        "problems": [
            {"line": p.line, "message": p.message} for p in problems
        ],
    }
    if fatal is not None:
        payload["fatal"] = fatal
    if result is not None:
        payload["overall"] = {
            "score": result.overall,
            "weight_total": result.weight_total,
            "credit_total": result.credit_total,
            "items_scored": result.items_scored,
            "items_excluded": result.items_excluded,
            "threshold": threshold,
            "passed": None if threshold is None else result.overall >= threshold,
        }
        payload["areas"] = [
            {
                "area": a.area,
                "score": a.score,
                "weight_total": a.weight_total,
                "credit_total": a.credit_total,
                "items": a.items,
                "gaps": a.gaps,
            }
            for a in result.areas
        ]
        payload["gaps"] = [
            {
                "area": r.area,
                "feature": r.feature,
                "priority": r.priority,
                "current": r.current,
                "note": r.note,
                "line": r.line,
            }
            for r in result.gaps
        ]
        payload["excluded"] = [
            {
                "area": r.area,
                "feature": r.feature,
                "priority": r.priority,
                "current": r.current,
                "note": r.note,
                "line": r.line,
            }
            for r in result.excluded
        ]
    return json.dumps(payload, ensure_ascii=False, indent=2)


# ── 矩阵问题清单 ────────────────────────────────────────────────
def report_problems(problems: Sequence[Problem], source: str) -> int:
    """把矩阵里的坏行逐条点名到 stderr，返回 rc=2。

    行号必须出现在错误信息里：否则「哪一行坏了」要靠人重数 CSV。
    """
    print(
        f"错误: {source}: 矩阵有 {len(problems)} 处问题，判据未生效，不计分",
        file=sys.stderr,
    )
    for p in problems:
        print(f"  {p.render()}", file=sys.stderr)
    return EXIT_USAGE


# ── 自证 ────────────────────────────────────────────────────────
def _run_cli(args: Sequence[str]) -> tuple[int, str, str]:
    """跑本脚本自身（子进程），返回 (rc, stdout, stderr)。"""
    proc = subprocess.run(
        [sys.executable, os.path.abspath(__file__), *args],
        capture_output=True,
        text=True,
    )
    return proc.returncode, proc.stdout, proc.stderr


def _write_csv(path: str, header: Sequence[str], records: Sequence[Sequence[str]]) -> str:
    with open(path, "w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(list(header))
        for rec in records:
            w.writerow(list(rec))
    return path


def selftest() -> int:
    """合成夹具自证：门必须能被判红，也必须能判绿。"""
    print("=== nt_readiness_parity SELFTEST ===")
    failures: list[str] = []

    def report(ok: bool, name: str, actual: str) -> None:
        if ok:
            print(f"  PASS  {name}: {actual}")
        else:
            print(f"  FAIL  {name}: {actual}")
            failures.append(name)

    with tempfile.TemporaryDirectory() as tmp:
        header = ["area", "feature", "priority", "original", "current", "note"]

        live = _write_csv(
            os.path.join(tmp, "live.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", "e2e:chat_stream"],
                ["alpha", "打断改写", "must", "yes", "yes", "e2e:chat_interrupt"],
            ],
        )
        mixed = _write_csv(
            os.path.join(tmp, "mixed.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", "e2e:chat_stream"],
                ["alpha", "打断改写", "must", "yes", "yes", "e2e:chat_interrupt"],
                ["beta", "审批面板", "must", "yes", "no", ""],
            ],
        )
        with_extra = _write_csv(
            os.path.join(tmp, "with_extra.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", "e2e:chat_stream"],
                ["alpha", "打断改写", "must", "yes", "yes", "e2e:chat_interrupt"],
                ["beta", "审批面板", "must", "yes", "no", ""],
                ["beta", "语音输入", "must", "no", "no", "额外做的"],
            ],
        )
        # 变异探针：把被排除的那行改成 original=yes ⇒ 分数必须变。
        # 若不变，说明排除规则其实没生效（门是恒绿的空壳）。
        mutated = _write_csv(
            os.path.join(tmp, "mutated.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", "e2e:chat_stream"],
                ["alpha", "打断改写", "must", "yes", "yes", "e2e:chat_interrupt"],
                ["beta", "审批面板", "must", "yes", "no", ""],
                ["beta", "语音输入", "must", "yes", "no", "额外做的"],
            ],
        )
        partial = _write_csv(
            os.path.join(tmp, "partial.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", ""],
                ["alpha", "打断改写", "must", "yes", "partial", ""],
            ],
        )
        two_areas = _write_csv(
            os.path.join(tmp, "two_areas.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", ""],
                ["beta", "审批面板", "must", "yes", "no", ""],
            ],
        )
        bad_priority = _write_csv(
            os.path.join(tmp, "bad_priority.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", ""],
                ["alpha", "打断改写", "urgent", "yes", "yes", ""],
            ],
        )
        bad_current = _write_csv(
            os.path.join(tmp, "bad_current.csv"),
            header,
            [
                ["alpha", "流式输出", "must", "yes", "yes", ""],
                ["alpha", "打断改写", "must", "yes", "done", ""],
            ],
        )

        # 1) 活态：全 must 且 current=yes ⇒ 100 分，--fail-under 100 ⇒ rc=0
        rc, out, err = _run_cli([live, "--fail-under", "100"])
        score_txt = "100.0" in out
        report(
            rc == EXIT_OK and score_txt,
            "活态（全 must 且 current=yes）",
            f"rc={rc}（期望 0），输出含总分 100.0: {score_txt}（期望 True）",
        )
        if err.strip():
            print(f"        (stderr: {err.strip()})")

        # 2) 死态：一条 must current=no ⇒ 分数下降，--fail-under 100 ⇒ rc=1
        rc, out, err = _run_cli([mixed, "--fail-under", "100"])
        score_txt = "66.7" in out
        report(
            rc == EXIT_BELOW_THRESHOLD and score_txt,
            "死态（一条 must current=no）",
            f"rc={rc}（期望 1），输出含总分 66.7: {score_txt}（期望 True）",
        )

        # 3) 排除态：original=no 的行不影响分数
        rc_base, out_base, _ = _run_cli([mixed, "--fail-under", "0"])
        rc_excl, out_excl, _ = _run_cli([with_extra, "--fail-under", "0"])
        base_score = _extract_score(out_base)
        excl_score = _extract_score(out_excl)
        report(
            base_score is not None and base_score == excl_score,
            "排除态（original=no 的行不参与计分）",
            f"基线分={base_score}，加排除行后={excl_score}（期望两者相等）",
        )

        # 3b) 变异探针：把排除行改成 original=yes ⇒ 分数必须变化。
        #      不变 ⇒ 排除规则是空壳，门报绿是假的。
        rc_mut, out_mut, _ = _run_cli([mutated, "--fail-under", "0"])
        mut_score = _extract_score(out_mut)
        report(
            base_score is not None and mut_score is not None and base_score != mut_score,
            "排除规则变异探针（排除行改计入分 ⇒ 分数必须变）",
            f"基线分={base_score}，计入后={mut_score}（期望不相等）",
        )

        # 4) 坏输入：未知 priority ⇒ rc=2，错误信息点名行号
        rc, out, err = _run_cli([bad_priority, "--fail-under", "100"])
        named = "3" in err and "行" in err
        report(
            rc == EXIT_USAGE and named,
            "坏输入（未知 priority）",
            f"rc={rc}（期望 2），stderr 点名行号: {named}；stderr 首行: {err.strip().splitlines()[-1] if err.strip() else '(空)'}",
        )

        # 4b) 坏输入：未知 current ⇒ rc=2（取值错误一律显形，不静默吞）
        rc, out, err = _run_cli([bad_current, "--fail-under", "100"])
        report(
            rc == EXIT_USAGE,
            "坏输入（未知 current）",
            f"rc={rc}（期望 2）；stderr: {err.strip().splitlines()[-1] if err.strip() else '(空)'}",
        )

        # 5) partial 计分：must yes + must partial ⇒ (3*1 + 3*0.5) / 6 = 75.0
        rc, out, _ = _run_cli([partial, "--fail-under", "0"])
        score = _extract_score(out)
        report(
            score == 75.0,
            "partial 计分（yes+partial ⇒ 75.0）",
            f"总分={score}（期望 75.0）",
        )

        # 6) 区域排序：最弱 area 排最前（alpha 100.0 在 beta 0.0 之后）
        rc, out, _ = _run_cli([two_areas, "--json"])
        try:
            payload = json.loads(out)
            order = [a["area"] for a in payload["areas"]]
        except (json.JSONDecodeError, KeyError, TypeError) as exc:
            order = []
            print(f"        (json 解析失败: {exc})")
        report(
            order == ["beta", "alpha"],
            "区域排序（最弱 area 排最前）",
            f"areas 顺序={order}（期望 ['beta', 'alpha']）",
        )

    print("=== SELFTEST 结论 ===")
    if failures:
        print(f"FAIL: {len(failures)} 条判不对 -> {', '.join(failures)}；不得当绿")
        return EXIT_BELOW_THRESHOLD
    print("PASS: 7 条夹具全部判对（活态/死态/排除态+变异探针/坏输入/partial/排序）")
    return EXIT_OK


def _extract_score(text: str) -> float | None:
    """从文本输出里取总分（用于夹具自证）。"""
    for line in text.splitlines():
        if line.startswith("就绪度分"):
            for token in line.replace(":", " ").split():
                if token.endswith("%"):
                    try:
                        return float(token[:-1])
                    except ValueError:
                        continue
    return None


# ── CLI ─────────────────────────────────────────────────────────
def _pct_arg(value: str) -> float:
    try:
        num = float(value)
    except ValueError:
        raise argparse.ArgumentTypeError(f"阈值必须是数字，得到 {value!r}") from None
    if not 0.0 <= num <= 100.0:
        raise argparse.ArgumentTypeError(f"阈值必须在 0..100 之间，得到 {value!r}")
    return num


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="nt_readiness_parity.py",
        description="加权就绪度分门：功能矩阵 CSV -> 百分制总分 + 区域分（最弱在前）-> 退出码。",
        epilog=(
            "退出码：0 通过 / 1 低于 --fail-under 阈值 / 2 用法错误或矩阵非法。\n"
            "CSV 必需列：area, feature, priority, original, current；可选列：note。\n"
            "priority 取 must|should|could（权重 3/2/1）；original=no 整行排除；current 取 yes|partial|no。"
        ),
    )
    parser.add_argument("csv", nargs="?", help="矩阵 CSV 路径（'-' 读标准输入）")
    parser.add_argument(
        "--fail-under",
        type=_pct_arg,
        metavar="0..100",
        help="总分低于该阈值则退出码 1；不给则只打印不判。",
    )
    parser.add_argument("--json", action="store_true", help="机器可读输出（含 areas 与 overall）")
    parser.add_argument("--selftest", action="store_true", help="合成夹具自证（死/活/排除/坏输入）")
    args = parser.parse_args(argv)

    if args.selftest:
        return selftest()

    if not args.csv:
        print("错误: 缺少矩阵 CSV 路径（或用 --selftest）", file=sys.stderr)
        return EXIT_USAGE

    if args.csv == "-":
        lines = sys.stdin.read().splitlines()
        source = "<stdin>"
    else:
        if not os.path.isfile(args.csv):
            print(f"错误: 矩阵文件不存在: {args.csv}", file=sys.stderr)
            return EXIT_USAGE
        with open(args.csv, encoding="utf-8-sig", newline="") as fh:
            lines = fh.read().splitlines()
        source = args.csv

    result, problems, fatal = compute(lines, source)

    if fatal is not None:
        if args.json:
            print(render_json(None, args.fail_under, source, (), fatal))
        else:
            print(f"错误: {fatal}", file=sys.stderr)
        return EXIT_USAGE

    if problems:
        if args.json:
            print(render_json(None, args.fail_under, source, problems))
        else:
            return report_problems(problems, source)
        return EXIT_USAGE

    if result is None:  # 理论不可达：compute 无问题时必给结果
        print("错误: 内部不一致（无问题但无结果）", file=sys.stderr)
        return EXIT_USAGE

    if args.json:
        print(render_json(result, args.fail_under, source))
    else:
        print(render_text(result, args.fail_under))

    if args.fail_under is None:
        return EXIT_OK
    return EXIT_OK if result.overall >= args.fail_under else EXIT_BELOW_THRESHOLD


if __name__ == "__main__":
    sys.exit(main())
