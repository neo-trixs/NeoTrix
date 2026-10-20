#!/usr/bin/env python3
"""nt_affected_gates.py — 变更路径 → 需要重跑的门的最小集合。

移植自 `google/adk-recipes` `tools/affected_recipes.py`（Apache-2.0）的机制：
把 `git diff --name-only` 翻成「只需重跑的那一小撮」，而不是每次全量。
原仓把它用于「改一个 recipe 只重验那个 recipe」；本仓的对应单位是**门**。

## 为什么值得做（缺口取证，非推断）

【实测】本仓有 **12** 个 workflow、从中被 workflow 直接调用的门 **40+**
（`rg -o 'scripts/[a-zA-Z0-9_./-]+\\.(sh|py|mjs)' .github/workflows/`）。
另有两道元门存在但都不是这件事：
· `scripts/check-ci-refs.sh` —— 查 job 指向的目录是否被 git 跟踪（防幻影门）；
· `scripts/check-gate-satisfiable.sh` —— 查门本身是否非空/可满足。
⇒ **没有任何一处回答「这次改动需要跑哪些门」**，故本脚本不是重复造轮子。

## 本脚本刻意包含的一条反身检查（--strict）

`LESSONS-2026-10-07-open-gate-record-truth.md` L8「绿色≠有效」：
*一条保证必须同时满足「能被触发 + 被消费为门 + 抑制器不遮视野」*。
一个「把变更映射到门」的脚本，最自然的失败模式是**漏映射**——
未识别的路径静默产出空集，看起来「没有门需要跑」，实则全漏。

⇒ `--strict` 下：**任何一条变更路径映射不到任何门 ⇒ exit 3 + 逐条列出**。
默认**不开** `--strict`（打印告警），因为默认失败会让本脚本在别人扩展仓库时变成阻塞点；
但 CI 若采用它，必须带 `--strict`，否则这个保证结构上不可能失败。

另有一道**自校验**（始终开启）：脚本输出的每个门都必须
(a) 在磁盘上存在，且 (b) 被某个 workflow 调用、或位于 `scripts/` 下可直接本地跑。
不满足即 exit 4 —— 因为「指向不存在的门」正是 `check-ci-refs.sh` 记录的那类幻影门事故。

## 用法

    # 从 stdin 读路径（每行一个），输出受影响的门
    git diff --name-only origin/main...HEAD | python3 scripts/ops/nt_affected_gates.py

    # 让脚本自己算 diff
    python3 scripts/ops/nt_affected_gates.py --base origin/main --head HEAD

    # 只看 neotrix-core 触发的门（按规则名过滤）
    git diff --name-only origin/main...HEAD | \\
        python3 scripts/ops/nt_affected_gates.py --only core

    # 机器消费 / 严格模式（漏映射即红）
    python3 scripts/ops/nt_affected_gates.py --json --strict

## 退出码

    0  成功（可能输出为空集）
    2  用法错误
    3  --strict 下存在未映射的变更路径
    4  自校验失败：映射出的门在磁盘上不存在
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]

# 门命令在 workflow 里的出现形态：`bash scripts/x.sh`、`python3 scripts/ops/y.py`
_GATE_INVOKE_RE = re.compile(
    # 2026-10-15 迁移勘误：旧式只收 `scripts/…`（10-13 已搬 `plugins/scripts/`）。
    # `(?:plugins/)?` 可选前缀 + 下游存在性校验：带前缀且存在 ⇒ 真接线；
    # 裸 `scripts/` ⇒ 磁盘无此物 ⇒ 真幻影。旧写法会对已修正的
    # `plugins/scripts/…` 切出内层短串，造成 46 个假幻影。
    r"(?:(?:plugins/)?scripts/[A-Za-z0-9_./-]+\.(?:sh|py|mjs))"
)

# ── 路径 → 规则 ────────────────────────────────────────────────────────────
# 策略即数据：规则集中在此表，不散落在代码里；改一条只改这里。
# 每条 = (规则名, glob 列表, 门模板列表)
#   门模板里的 {pkg} 会被 crate/app 名替换；`cargo:{pkg}` 表示「跑该包的单测」。
#
# 顺序即优先级：先命中先生效，`--only` 按规则名过滤。

GATE_RULES: list[tuple[str, list[str], list[str]]] = [
    # CI 自身变了 —— 一个 workflow 改动可以关掉任意一道门，故全量。
    (
        "workflow",
        [".github/workflows/*", ".github/*.yml", ".github/actions/*"],
        ["ALL"],
    ),
    # 构建清单变了 —— 依赖/feature 变动影响面最大。
    (
        "manifest",
        ["Cargo.toml", "Cargo.lock", "*/Cargo.toml", "*/*/Cargo.toml"],
        [
            "cargo:workspace",
            "plugins/scripts/check-feature-gates.sh",
            "plugins/scripts/check-license.sh",
            # 2026-10-21：workspace 成员变了 ⇒ 「每个 crate 都得进 CI 的 clippy 命令」
            # 这条承诺可能破（手写名单漏了新 crate）⇒ 复验覆盖门。
            "plugins/scripts/check-clippy-coverage.sh",
        ],
    ),
    # 工具链钉版文件变了 —— CI 跑的工具链可能与仓库钉版脱节 ⇒ 复验钉版门。
    (
        "toolchain",
        ["rust-toolchain.toml"],
        ["plugins/scripts/check-toolchain-pin.sh"],
    ),
    # neocode 读数面 —— 2026-10-21 立读数门（四个域的文件数/行数/测试数 vs 基线）。
    # 刻意放在 core 规则**之前**：本文件的顺序即优先级（先命中先生效）⇒
    # 若排在 core 之后，core 里的 neocode 改动会先命中 core 规则 ⇒ 这道门永远不被触发。
    # 域清单唯一定义处＝读数门判据体的 DOMAINS（此处只列触发路径，不重复域语义）。
    (
        "neocode",
        [
            "crates/nt-neocode-rules/src/*",
            "neotrix-core/src/l1_action/nt_io/nt_io_neocodex/*",
            "neotrix-core/src/bin/nt_neocode.rs",
            "neotrix-core/src/l1_action/nt_tui_app.rs",
        ],
        ["plugins/scripts/check-neocode-readout.sh"],
    ),
    # 核心层 —— 本仓最大的一片，锁/布局/静默失败/解包全在这条上。
    (
        "core",
        ["neotrix-core/src/*", "neotrix-core/tests/*"],
        [
            "cargo:neotrix",
            "plugins/scripts/check-layer-deps.sh",
            "plugins/scripts/check-unwrap.sh",
            "plugins/scripts/check-layout.sh",
            "plugins/scripts/check-orphan-dirs.sh",
            "plugins/scripts/check-forbid-coverage.sh",
            "plugins/scripts/check-silent-failure.sh",
            "plugins/scripts/ops/nt_lock_audit.py",
            # 死用例检测（2026-10-21）：`#[test]` 落在函数体内 ⇒ 编译过、cargo check 绿，
            # 但该用例**从未注册进测试清单** ⇒ 等于没写。纯 Python、秒级。
            "plugins/scripts/check-test-registration.sh",
            # hooks 事件表一致性（2026-10-20 新增门）：枚举 == 已接线 + 留表白名单，
            # 防「事件表悄悄变大」。Python 门，成本 ~1s ⇒ 挂在 core 桶不心疼。
            "plugins/scripts/ops/check-hooks-consistency.py",
        ],
    ),
    # 其余 crate / app —— 单包单测 + 层依赖（跨层引用可能新增）。
    (
        "crate",
        ["crates/*/*", "apps/*/*"],
        [
            "cargo:{pkg}",
            "plugins/scripts/check-layer-deps.sh",
            # nt-neocode-rules 是 hooks 事件表的定义处 ⇒ crate 改动也要复验该门。
            "plugins/scripts/ops/check-hooks-consistency.py",
            # 死用例检测（2026-10-21）：任何 crate 的 .rs 改动都可能把 #[test]
            # 写进函数体里 ⇒ 该用例不注册、从未执行。
            "plugins/scripts/check-test-registration.sh",
        ],
    ),
    # 门脚本自身 —— 改了门就要重验它自己（否则门可以悄悄腐化）。
    (
        "gatescript",
        ["plugins/scripts/*", "plugins/scripts/*/*"],
        ["SELF", "plugins/scripts/check-ci-refs.sh"],
    ),
    # 交接文档 —— 索引对齐 + 宣誓核验（.attest 与正文/HEAD 一致）。
    # 2026-10-20 审计发现：docs/sessions/* 此前只命中 docs 规则，改交接或重签
    # 竟不会触发交接卫生门 ⇒ 收工义务在「受影响门」视图里是隐形的。
    (
        "handoff",
        ["docs/sessions/*", "docs/sessions/*/*"],
        ["plugins/scripts/ops/nt-handoff-hygiene.sh"],
    ),
    # 任务源 —— 蜕皮门必须重验（完成却不退场的条目会让门静默腐化）。
    # 同一审计发现：TODO.yml 曾未映射（--strict 实测 exit 3）。
    (
        "todo",
        ["TODO.yml"],
        ["plugins/scripts/check-todo-molt.sh"],
    ),
    # 文档 —— 声明类门（数字漂移 / 链接漂移）。
    (
        "docs",
        ["docs/*", "docs/*/*", "*.md", "*/README.md", "README.md", "AGENTS.md"],
        [
            "plugins/scripts/check-doc-claims.sh",
            "plugins/scripts/check-doc-drift.sh",
            "plugins/scripts/check-claims-numbers.sh",
        ],
    ),
    # 技能资产 —— 有专用的准入门。
    (
        "skills",
        ["plugins/skills/*", "plugins/skills/*/*"],
        ["plugins/scripts/check-skill-gate.sh"],
    ),
    # 能力系统数据（capability_systems.toml 等）—— 影响能力树与声明。
    (
        "capability-data",
        ["config/capability_systems.toml", ".neotrix/*"],
        ["plugins/scripts/check-capability-manifests.sh", "plugins/scripts/check-truth-surface.sh"],
    ),
]


def _pkg_of(path: str) -> str | None:
    """从 `crates/<pkg>/…` / `apps/<pkg>/…` 取包名。"""
    parts = path.split("/")
    if len(parts) >= 3 and parts[0] in ("crates", "apps"):
        return parts[1]
    if parts and parts[0] == "neotrix-core":
        return "neotrix"
    return None


def match_rule(path: str) -> tuple[str, str] | None:
    """返回命中的 (规则名, 包名或 '')。纯字符串判定，不碰文件系统。"""
    norm = path.rstrip("/")
    for name, globs, _gates in GATE_RULES:
        for pat in globs:
            # `*` 需能跨 `/`（fnmatch 默认就能），但目录模式要能匹配前缀
            if fnmatch.fnmatch(norm, pat) or fnmatch.fnmatch(norm, pat.rstrip("*") + "*"):
                return name, (_pkg_of(norm) or "")
    return None


def gates_for(path: str) -> tuple[list[str], str | None]:
    """返回 (门列表, 命中规则名)。未命中 ⇒ ([], None)。"""
    hit = match_rule(path)
    if hit is None:
        return [], None
    rule, pkg = hit
    spec = next(g for n, _p, g in GATE_RULES if n == rule)
    out: list[str] = []
    for gate in spec:
        if gate == "ALL":
            out.append("__ALL__")
        elif gate.startswith("cargo:"):
            template = gate.split(":", 1)[1]
            if template == "workspace":
                out.append("cargo test --workspace --lib")
            else:
                out.append(f"cargo test -p {template.replace('{pkg}', pkg)} --lib")
        elif gate == "SELF":
            out.extend(self_gates_for(path))
        else:
            out.append(gate.replace("{pkg}", pkg))
    return [g for g in out if g], rule


def _shell_candidates(stem: str) -> list[str]:
    """判据体文件名 → 可能对应的薄壳名（逐个试存在性，不猜）。

    `nt_clippy_baseline.py` ⇒ `check-clippy-baseline.sh`；
    `nt_test_registration_check.py` ⇒ 先试 `check-test-registration-check.sh`，
    再试去掉尾部 `_check` 的 `check-test-registration.sh`。
    ⇒ 注意**要剥掉 `nt_` 前缀**（判据体的命名约定带它，薄壳不带）。
    """
    out: list[str] = []
    bases: list[str] = []
    for base in (stem, stem.removesuffix("_check")):
        if base and base not in bases:
            bases.append(base)
    for base in bases:
        name = base[3:] if base.startswith("nt_") else base
        kebab = name.replace("_", "-")
        cand = kebab + ".sh" if kebab.startswith("check-") else "check-" + kebab + ".sh"
        if cand not in out:
            out.append(cand)
    return out


def _is_runnable_gate(path: str) -> bool:
    """该路径是否**本身就是**某条规则里可直呼的门（判据体也有这种形态）。"""
    for _name, _pat, spec in GATE_RULES:
        for g in spec:
            if g == path:
                return True
    return False


def self_gates_for(path: str) -> list[str]:
    """改了门 ⇒ 要重验**哪些**门（`SELF` 分支的真身）。

    2026-10-21 实测修掉的缺陷：原实现是
    `out.append(path if path.startswith("scripts/") else "")`
    ⇒ 而规则里的路径都是仓库根相对（`plugins/scripts/...`）⇒ **恒为空串**
    ⇒ 「改了门就要重验它自己」这条承诺**结构上不可能发生**（所有门都中招：
    改判据体 `ops/nt_clippy_baseline.py` 与改薄壳 `check-clippy-baseline.sh`
    得到的复验集里都**没有**那道门自己 ⇒ 实测确认）。

    现在的口径：
    - 改的是薄壳（`plugins/scripts/check-*.sh`）⇒ 它自己。
    - 改的是判据体（`plugins/scripts/ops/nt_*.py`）⇒ 它的薄壳（若存在；
      名字映射逐个试存在性，不猜）＋ 它自己（仅当它在某条规则里被**直呼**
      ⇒ 那才是可跑的复验对象）。
    - 改的是 `plugins/scripts/` 下的**非门**文件 ⇒ 不硬塞（只出规则里的固定门）。
    """
    out: list[str] = []
    p = path.replace("\\", "/")
    if p.startswith("scripts/"):
        p = "plugins/" + p
    if not p.startswith("plugins/scripts/"):
        return out
    rel = p[len("plugins/scripts/"):]
    if rel.startswith("ops/") and rel.endswith(".py"):
        if _is_runnable_gate(p):
            out.append(p)
        for cand in _shell_candidates(Path(rel).stem):
            cand_path = "plugins/scripts/" + cand
            if (REPO_ROOT / cand_path).exists():
                out.append(cand_path)
    elif rel.startswith("check-") and rel.endswith(".sh"):
        out.append(p)
    return out


def workflow_gates() -> set[str]:
    """从 .github/workflows/*.yml 抽出被调用的门（真实数据源，不硬编码）。"""
    found: set[str] = set()
    wf_dir = REPO_ROOT / ".github" / "workflows"
    if not wf_dir.is_dir():
        return found
    for wf in sorted(wf_dir.glob("*.yml")) + sorted(wf_dir.glob("*.yaml")):
        try:
            text = wf.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        # 2026-10-15 勘误：整行注释不参判（否则 release.yml 里记录“某路径从未存在”
        # 的注释本身会被当成一次引用，造出 1 个假幻影；实测 provenance_check.sh 案）。
        for ln in text.splitlines():
            if ln.strip().startswith("#"):
                continue
            for m in _GATE_INVOKE_RE.finditer(ln):
                found.add(m.group(0))
    return found


def makefile_targets() -> str:
    """Makefile 全文（不少门是 make 目标而非 workflow job 调用的）。"""
    mk = REPO_ROOT / "Makefile"
    try:
        return mk.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def selfcheck(gates: set[str]) -> tuple[list[str], list[str]]:
    """自校验。

    返回 `(errors, notes)`：
    · **error** —— 门在磁盘上不存在（幻影门，`check-ci-refs.sh` 记录的那类事故）；
    · **note** —— 门存在但既无 workflow 也无 Makefile 调用它。
      【实测 2026-10-15：22 notes（10-09 为 15，随门增多而涨），**不是缺陷**：
      `check-doc-drift.sh` 走 `Makefile:307/310/406`，`nt_lock_audit.py` 则是
      AGENTS.md「三道闸」规定的**手动**门。⇒ 只提示，不判失败。
      （早先只查 workflow，把 Makefile 接线的门误报成「死门」—— 记录在此，
        以免下一个人再把「没进 CI」当成「没人跑」。）
    """
    wf = workflow_gates()
    mk = makefile_targets()
    errors: list[str] = []
    notes: list[str] = []
    for gate in sorted(gates):
        if gate.startswith("cargo ") or gate.startswith("bash "):
            continue
        script = gate.split(" ", 1)[0] if " " in gate else gate
        if not (REPO_ROOT / script).is_file():
            errors.append(f"映射到的门在磁盘上不存在（幻影门）: {script}")
            continue
        if script not in wf and script not in mk:
            notes.append(f"门存在但无 CI/Make 接线（手动门？）: {script}")
    return errors, notes


def expand_all() -> set[str]:
    """`__ALL__` 展开为 workflow 里的全部门 + 本地门。"""
    out = set(workflow_gates())
    for g in sorted((REPO_ROOT / "plugins/scripts").glob("check-*.sh")):
        out.add(f"plugins/scripts/{g.name}")
    return out


def git_changed(base: str, head: str) -> list[str]:
    proc = subprocess.run(
        ["git", "diff", "--name-only", f"{base}...{head}"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr)
        raise SystemExit(2)
    return [ln for ln in proc.stdout.splitlines() if ln.strip()]

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # 实跑自身 --help，要求 argparse 出口为 0（真实行为，非结构占位）。
    import subprocess as _sp
    import sys as _sys
    r = _sp.run([_sys.executable, __file__, "--help"],
                capture_output=True, timeout=60)
    assert r.returncode == 0, r.stderr[-300:]
    # L2（2026-10-21 修 SELF 恒空之后补）：改了门 ⇒ 该门自己必须出现在复验集里。
    # 这条在修之前**恒不成立**（SELF 分支恒返空串 ⇒ 任何门都不进复验集），
    # 故它是本项修复的活判据，不是装饰断言。
    g, _rule = gates_for("plugins/scripts/ops/nt_isolated_verify.py")
    assert "plugins/scripts/check-isolated-verify.sh" in g, (
        "改了判据体 ⇒ 对应薄壳必须进复验集，实际：%s" % g)
    g2, _r2 = gates_for("plugins/scripts/check-isolated-verify.sh")
    assert "plugins/scripts/check-isolated-verify.sh" in g2, (
        "改了薄壳 ⇒ 它自己必须进复验集，实际：%s" % g2)
    g3, _r3 = gates_for("plugins/scripts/ops/nt_clippy_baseline.py")
    assert "plugins/scripts/check-clippy-baseline.sh" in g3, (
        "改了棘轮门判据体 ⇒ 对应薄壳必须进复验集，实际：%s" % g3)
    # 非门文件不得被硬塞进复验集（不许把「什么都复验」当修法）。
    g4, _r4 = gates_for("plugins/scripts/ops/nt_find.py")
    assert "plugins/scripts/ops/nt_find.py" not in g4, (
        "非门文件不该被硬塞，实际：%s" % g4)
    print("selftest ok: L1 smoke ＋ L2 SELF 解析（改了门必进复验集）")
def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(
        description="变更路径 → 需重跑的门（最小集合）"
    )
    ap.add_argument("--selftest", action="store_true", help="L1 自测（ADR 接缝契约）")
    ap.add_argument("--base", help="让脚本自己跑 git diff 的基线（如 origin/main）")
    ap.add_argument("--head", default="HEAD", help="git diff 的头部（默认 HEAD）")
    ap.add_argument("--only", action="append", default=[],
                    help="只保留该规则名触发的门（可重复）")
    ap.add_argument("--json", action="store_true", help="输出 JSON")
    ap.add_argument("--strict", action="store_true",
                    help="任何变更路径映射不到门 ⇒ exit 3（否则本保证不可能失败）")
    ap.add_argument("--no-selfcheck", action="store_true",
                    help="跳过「门必须存在且被 workflow 调用」的自校验")
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0

    paths: list[str] = []
    if args.base:
        paths = git_changed(args.base, args.head)
    else:
        paths = [ln.strip() for ln in sys.stdin if ln.strip()]
    if not paths:
        print("没有变更路径。" if not args.json else "[]")
        return 0

    gates: set[str] = set()
    by_rule: dict[str, list[str]] = {}
    unmapped: list[str] = []
    allowed = set(args.only)
    for p in paths:
        gs, rule = gates_for(p)
        if rule is None:
            unmapped.append(p)
            continue
        by_rule.setdefault(rule, []).append(p)
        if allowed and rule not in allowed:
            continue
        gates.update(gs)

    if "__ALL__" in gates:
        gates = (gates - {"__ALL__"}) | expand_all()

    problems: list[str] = []
    notes: list[str] = []
    if not args.no_selfcheck:
        problems, notes = selfcheck(gates)

    if args.json:
        print(json.dumps(
            {
                "paths": len(paths),
                "gates": sorted(g for g in gates if g),
                "rules": {r: len(v) for r, v in sorted(by_rule.items())},
                "unmapped": sorted(unmapped),
                "selfcheck_problems": problems,
                "selfcheck_notes": notes,
            },
            ensure_ascii=False, indent=2,
        ))
    else:
        for g in sorted(gates):
            if g:
                print(g)
        if unmapped:
            sys.stderr.write(
                f"\n[warn] {len(unmapped)} 条变更路径未映射到任何门：\n"
                + "".join(f"  - {p}\n" for p in unmapped)
            )
        for pb in problems:
            sys.stderr.write(f"[selfcheck][ERROR] {pb}\n")
        for nt in notes:
            sys.stderr.write(f"[selfcheck][note] {nt}\n")

    if problems:
        return 4
    if args.strict and unmapped:
        sys.stderr.write(
            f"[strict] {len(unmapped)} 条路径未映射 ⇒ 拒绝「无需重跑」的结论\n"
        )
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))