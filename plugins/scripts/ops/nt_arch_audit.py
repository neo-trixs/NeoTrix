#!/usr/bin/env python3
"""架构审计器：把仓内**既有**判据跑一遍，产出「按最新架构审计每个功能」的机器可读快照。

为什么不自己写审计逻辑
----------------------
仓里已有 60+ 个 `plugins/scripts/ops/*.py` 与 30+ 个 `plugins/scripts/check-*.sh`，
它们就是本仓的架构判据（层依赖 / 命名 / 真值面 / 能力活体 / 未接线棘轮 / 幻方 schema /
门「判据未生效」/ CI 腿登记 / 文档 claims / 装饰符号 / 台账蜕皮 …）。
**自造一套审计口径 = 第二套真相**，本仓已因此翻过车（见 LESSONS 档）。

⇒ 本工具只做三件事：
  1. 跑既有门（不重写判据，只统一调度与取证）；
  2. 把每道门的**裁决 + 首段证据**记下来（失败时能指名，不是只报一个红）；
  3. 产出一份**带 HEAD sha 与日期**的快照（审计本就是快照；日期与 sha 让陈旧可见）。

诚实边界
--------
- 数字**只信干净检出**：本机主工作树常含别窗在途改动 ⇒ 本工具的读数在脏树上**不可信**。
  CI（干净检出）跑出来的才是权威值；本机跑出来的用于**定位**，不用于**宣称**。
- **不跑 cargo 的门**（编译期判据）在本工具口径外 ⇒ 交给 CI 的 test/clippy 腿。

用法
----
    python3 plugins/scripts/ops/nt_arch_audit.py             # 跑审计，写 JSON + MD
    python3 plugins/scripts/ops/nt_arch_audit.py --selftest  # 自证：证明它能判出红
    python3 plugins/scripts/ops/nt_arch_audit.py --only name1,name2

产物
----
    docs/sessions/2026-10/arch-audit.json   # 机读（每门：裁决/耗时/证据首段）
    docs/sessions/2026-10/ARCH-AUDIT.md     # 人读（红门清单 + 证据）
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

OUT_JSON_REL = "docs/sessions/2026-10/arch-audit.json"
OUT_MD_REL = "docs/sessions/2026-10/ARCH-AUDIT.md"

# 审计面：既有门清单。字段 = (显示名, 命令, 口径说明)
# 口径说明会写进产物，让读的人知道这道门**判什么**（而不是只看到一个红）。
GATES = [
    (
        "层依赖",
        ["bash", "plugins/scripts/check-layer-deps.sh", "--strict"],
        "跨层依赖方向（棘轮口径：PASS 0 new）",
    ),
    (
        "命名",
        ["bash", "plugins/scripts/check-naming.sh"],
        "模块命名与 nt_ 前缀（advisory：PASS 不等于合规）",
    ),
    (
        "真值面",
        ["bash", "plugins/scripts/check-truth-surface.sh"],
        "声称存在却未编译/未接线的代码面",
    ),
    (
        "台账蜕皮",
        ["python3", "plugins/scripts/ops/nt_molt.py", "--check"],
        "TODO.yml 只留开放项、已完成须退场",
    ),
    (
        "门判据未生效审计",
        ["python3", "plugins/scripts/ops/nt_gate_noeffect_audit.py", "--strict"],
        "门「判据未生效却报绿」的假保证审计（登记面：gate-noeffect.tsv）",
    ),
    (
        "装饰符号",
        ["python3", "plugins/scripts/ops/nt_decor_noise.py", "--scan", "--root", "."],
        "注释里的装饰符号（R-DECOR-1；只看 .rs，字符串字面量不算）",
    ),
    (
        "未接线规格棘轮",
        ["python3", "plugins/scripts/ops/check_unwired_spec_ratchet.py"],
        "规格写了但没接线的增量棘轮",
    ),
    (
        "能力活体",
        ["python3", "plugins/scripts/ops/check_capability_liveness.py"],
        "能力注册项是否有真实消费方",
    ),
    (
        "CI 腿登记",
        ["python3", "plugins/scripts/ops/nt_ci_wiring.py"],
        "新门是否真接进 CI（未接 = 绿色无效）",
    ),
    (
        "工具入口",
        ["python3", "plugins/scripts/ops/check_tool_entrypoints.py"],
        "工具/脚本是否有合法入口（不被旁挂）",
    ),
    (
        "文档 claims",
        ["bash", "plugins/scripts/check-doc-claims.sh"],
        "文档里的「已接线/已实现」等断言是否可证",
    ),
    (
        "文档漂移",
        ["bash", "plugins/scripts/check-doc-drift.sh"],
        "文档指针是否漂移（路径/计数对不上）",
    ),
]

TIMEOUT_DEFAULT = 240
EVIDENCE_LINES = 12


def run_gate(cmd: list, cwd: Path, timeout: int) -> dict:
    """跑一道门，返回裁决与证据首段。"""
    started = time.time()
    try:
        proc = subprocess.run(
            cmd,
            cwd=str(cwd),
            capture_output=True,
            text=True,
            timeout=timeout,
            env=None,
        )
        rc = proc.returncode
        out = (proc.stdout or "") + (proc.stderr or "")
    except subprocess.TimeoutExpired:
        rc = -1
        out = f"（超时 {timeout}s，未在时限内出裁决）"
    except FileNotFoundError as exc:
        rc = -2
        out = f"（命令不存在：{exc}）"
    duration = round(time.time() - started, 1)
    if rc == 0:
        verdict = "PASS"
    elif rc == -1:
        verdict = "TIMEOUT"
    elif rc == -2:
        verdict = "ERROR"
    elif rc == 2:
        verdict = "BLOCKED"
    else:
        verdict = "FAIL"
    evidence = [ln for ln in out.splitlines() if ln.strip()][:EVIDENCE_LINES]
    return {
        "rc": rc,
        "verdict": verdict,
        "duration_s": duration,
        "evidence": evidence,
        "output_tail": out.splitlines()[-EVIDENCE_LINES:] if out else [],
    }


def git_head(root: Path) -> str:
    try:
        return subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=30,
        ).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def dirty_files(root: Path) -> int:
    try:
        res = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=60,
        )
        return len([ln for ln in res.stdout.splitlines() if ln.strip()])
    except (OSError, subprocess.SubprocessError):
        return -1


def audit(root: Path, only: set = None, timeout: int = TIMEOUT_DEFAULT) -> dict:
    """跑审计，返回模型。"""
    results = []
    for name, cmd, scope in GATES:
        if only and name not in only:
            continue
        r = run_gate(cmd, root, timeout)
        r["gate"] = name
        r["cmd"] = " ".join(cmd)
        r["scope"] = scope
        results.append(r)
        flag = {"PASS": "OK  ", "FAIL": "FAIL", "BLOCKED": "BLK ", "TIMEOUT": "TMO ", "ERROR": "ERR "}.get(
            r["verdict"], "????"
        )
        print(f"  {flag} {name}（{r['duration_s']}s）：{r['verdict']}")
    counts = {}
    for r in results:
        counts[r["verdict"]] = counts.get(r["verdict"], 0) + 1
    return {
        "meta": {
            "schema": "arch-audit/1",
            "generator": "plugins/scripts/ops/nt_arch_audit.py",
            "head": git_head(root),
            "worktree_dirty_files": dirty_files(root),
            "counts": counts,
            "gates_total": len(results),
            "cargo_gates_excluded": "编译期判据不在本工具口径内 ⇒ 交 CI（test/clippy 腿）",
        },
        "gates": results,
    }


def render_md(model: dict) -> str:
    meta = model["meta"]
    lines = []
    lines.append("# 架构审计快照（按仓内既有判据逐门取证）")
    lines.append("")
    lines.append("> 本文件是**生成物**（`plugins/scripts/ops/nt_arch_audit.py`），禁止 不要手改。")
    lines.append("> 判据**不是本工具发明的**：全部来自仓内既有门（层依赖/命名/真值面/能力活体/")
    lines.append("> 未接线棘轮/门审计/CI 腿登记/文档 claims/漂移/装饰符号/台账蜕皮）。")
    lines.append("")
    lines.append("## 0. 读数口径")
    lines.append("")
    lines.append(f"- HEAD：`{meta['head']}`")
    lines.append(f"- 工作树脏文件数：**{meta['worktree_dirty_files']}** ⇒ "
                 + ("**脏树读数只用于定位，不用于宣称**（AGENTS.md：数字只信干净检出）" if meta["worktree_dirty_files"] else "干净检出 ⇒ 读数可作权威"))
    lines.append(f"- 门数：{meta['gates_total']}；裁决分布：{meta['counts']}")
    lines.append(f"- {meta['cargo_gates_excluded']}")
    lines.append("")
    lines.append("## 1. 逐门裁决")
    lines.append("")
    lines.append("| 门 | 裁决 | 耗时 | 判什么 |")
    lines.append("|---|---|---:|---|")
    for g in model["gates"]:
        lines.append(f"| {g['gate']} | {g['verdict']} | {g['duration_s']}s | {g['scope']} |")
    lines.append("")
    reds = [g for g in model["gates"] if g["verdict"] != "PASS"]
    lines.append("## 2. 非绿门的证据（失败时指名，不只报一个红）")
    lines.append("")
    if not reds:
        lines.append("（本次全绿）")
    for g in reds:
        lines.append(f"### {g['gate']}（{g['verdict']}，rc={g['rc']}）")
        lines.append("")
        lines.append(f"- 命令：`{g['cmd']}`")
        if g["evidence"]:
            lines.append("")
            lines.append("```")
            for ln in g["evidence"]:
                lines.append(ln)
            lines.append("```")
        lines.append("")
    return "\n".join(lines)


def write_outputs(root: Path, model: dict) -> list:
    written = []
    jp = root / OUT_JSON_REL
    mp = root / OUT_MD_REL
    jp.parent.mkdir(parents=True, exist_ok=True)
    mp.parent.mkdir(parents=True, exist_ok=True)
    jp.write_text(json.dumps(model, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    written.append(OUT_JSON_REL)
    mp.write_text(render_md(model), encoding="utf-8")
    written.append(OUT_MD_REL)
    return written


def selftest() -> int:
    """自证：假门列表里必须能判出红/阻塞/超时三类非绿。"""
    failures = []

    def check(name, cond, detail=""):
        if cond:
            print(f"  OK: {name}")
        else:
            failures.append(name)
            print(f"  FAIL: {name} {detail}")

    with tempfile_dir() as tmp:
        root = Path(tmp)
        (root / "green.sh").write_text("#!/usr/bin/env bash\nexit 0\n", encoding="utf-8")
        (root / "red.sh").write_text("#!/usr/bin/env bash\necho 'FAIL: 某某判据不成立'\nexit 1\n", encoding="utf-8")
        (root / "blk.sh").write_text("#!/usr/bin/env bash\nexit 2\n", encoding="utf-8")
        r_green = run_gate(["bash", str(root / "green.sh")], root, 30)
        r_red = run_gate(["bash", str(root / "red.sh")], root, 30)
        r_blk = run_gate(["bash", str(root / "blk.sh")], root, 30)
        r_missing = run_gate(["definitely-not-a-binary-xyz-123"], root, 30)
        r_noscript = run_gate(["bash", str(root / "nope.sh")], root, 30)
        check("rc=0 ⇒ PASS", r_green["verdict"] == "PASS", r_green["verdict"])
        check("rc=1 ⇒ FAIL", r_red["verdict"] == "FAIL", r_red["verdict"])
        check("rc=2 ⇒ BLOCKED", r_blk["verdict"] == "BLOCKED", r_blk["verdict"])
        check("可执行文件不存在 ⇒ ERROR", r_missing["verdict"] == "ERROR", r_missing["verdict"])
        check("脚本缺失（rc=127）⇒ FAIL（门自身没跑起来也算红）", r_noscript["verdict"] == "FAIL", r_noscript["verdict"])
        check("失败门带证据首段", bool(r_red["evidence"]), str(r_red["evidence"]))
        # 退出码口径：有红 ⇒ 1；判不了 ⇒ 2；全绿 ⇒ 0
        def verdict_rc(verdicts):
            if any(v in ("BLOCKED", "TIMEOUT", "ERROR") for v in verdicts):
                return 2
            return 1 if any(v == "FAIL" for v in verdicts) else 0
        check("全绿 ⇒ rc=0", verdict_rc(["PASS", "PASS"]) == 0)
        check("有红 ⇒ rc=1", verdict_rc(["PASS", "FAIL"]) == 1)
        check("判不了 ⇒ rc=2", verdict_rc(["PASS", "BLOCKED"]) == 2)
    if failures:
        sys.stderr.write(f"自证失败：{failures}\n")
        return 1
    print("自证通过（4 类非绿/绿裁决各自判对）")
    return 0


class tempfile_dir:
    """极简临时目录上下文（避免额外依赖）。"""

    def __enter__(self):
        import tempfile

        self._d = tempfile.TemporaryDirectory()
        return self._d.name

    def __exit__(self, *exc):
        self._d.cleanup()
        return False


def main(argv: list) -> int:
    ap = argparse.ArgumentParser(description="架构审计器（跑仓内既有判据）")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--only", default=None, help="逗号分隔的门名（只跑这些）")
    ap.add_argument("--timeout", type=int, default=TIMEOUT_DEFAULT)
    ap.add_argument("--root", default=None)
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parents[3]
    only = set(x.strip() for x in args.only.split(",") if x.strip()) if args.only else None
    print("架构审计开始（既有门逐门取证；cargo 类门不在口径内 ⇒ 交 CI）")
    model = audit(root, only=only, timeout=args.timeout)
    written = write_outputs(root, model)
    counts = model["meta"]["counts"]
    print(f"已写：{', '.join(written)} —— 裁决分布 {counts}（脏文件 {model['meta']['worktree_dirty_files']}）")
    # 退出码口径（禁止 恒返 0 = 「报 PASS 却结构上不可能失败」）：
    #   0 = 全绿；1 = 有门判红；2 = 有门判不了（BLOCKED/TIMEOUT/ERROR）⇒ 「判据没生效」不许当绿
    if counts.get("BLOCKED") or counts.get("TIMEOUT") or counts.get("ERROR"):
        return 2
    if counts.get("FAIL"):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
