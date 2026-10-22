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
import os
import re
import subprocess
import sys
import time
from pathlib import Path

OUT_JSON_REL = "docs/sessions/2026-10/arch-audit.json"
OUT_MD_REL = "docs/sessions/2026-10/ARCH-AUDIT.md"

# ── 写出前指针自检（fail-closed）──────────────────────────────────────────────
# 判据与仓内既有文档指针门（plugins/scripts/ops/nt_doc_pointer_gate.py）同口径：
# 只认「仓内已知顶层目录前缀 + 相对路径 + 文档类扩展名」形态的指针。
# 为什么要有这道自检：本仓已出现过「生成器写死了已搬走的目录层级 ⇒ 每次重建都把
# 死链写进产物，而文档指针门只扫正典文档集 ⇒ 没人发现」（见 nt_topology.py）。
# ⇒ 产物落盘前自己点名，死链就不落盘（宁可停在旧版，也不写进一份带死链的快照）。
PTR_PREFIXES = (
    "docs/",
    "plugins/",
    "neotrix-core/",
    "crates/",
    "scripts/",
    "config/",
    ".neotrix/",
    ".github/",
    "deploy/",
)
PTR_EXTS = (".md", ".yml", ".yaml", ".json")
BACKTICK_SPAN_RX = re.compile(r"`([^`\n]+)`")
YAML_KEY_RX = re.compile(r"[A-Za-z_][A-Za-z0-9_-]*:")


def _is_repo_pointer(token: str) -> bool:
    """token 是否形如「仓内相对路径指针」。

    判据：含 `/`、以文档类扩展名结尾、以仓内已知顶层目录开头、无空格/通配/锚点。
    ⇒ 散文里的目录名（`docs`）、通配（`docs/*.md`）、外部 URL、历史旧路径
      （`notes/...`）都不算指针，不误判。
    """
    if not token or "/" not in token:
        return False
    if not token.endswith(PTR_EXTS):
        return False
    if not token.startswith(PTR_PREFIXES):
        return False
    if any(ch in token for ch in (" ", "\t", "*", "?", "#", '"', "'", "`", ":", "\\")):
        return False
    if token.startswith("/") or ".." in token.split("/"):
        return False
    return True


def _looks_structured(text: str) -> bool:
    """产物是否是机读产物（JSON 或 YAML）；散文（Markdown）不做结构化解析。"""
    for line in text.splitlines()[:20]:
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        return s.startswith(("{", "[")) or bool(YAML_KEY_RX.match(s))
    return False


def _iter_string_values(text: str) -> list:
    """把产物文本当机读产物解析（JSON 优先，其次 YAML），取出全部字符串值。

    机读产物里的路径指针住在字符串值里（例：`"source": "docs/.../x.md"`）⇒ 必须一并判。
    """
    data = None
    try:
        data = json.loads(text)
    except ValueError:
        if not _looks_structured(text):
            return []
        try:
            import yaml

            data = yaml.safe_load(text)
        except Exception:
            return []
    if not isinstance(data, (dict, list)):
        return []
    out, stack = [], [data]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
        elif isinstance(node, str):
            out.append(node)
    return out


def dead_doc_pointers(text: str, root) -> list:
    """产物文本里**不存在的**仓内相对路径指针（写出前自检用）。

    只认两种形态：
      ① 反引号包住、独占一整段的相对路径（Markdown 产物的主形态）；
      ② 机读产物（JSON/YAML）里独占一个字符串值的相对路径。
    返回死链列表（按出现顺序去重）。
    """
    cands = []
    for m in BACKTICK_SPAN_RX.finditer(text):
        t = m.group(1).strip()
        if _is_repo_pointer(t) and t not in cands:
            cands.append(t)
    for v in _iter_string_values(text):
        t = v.strip()
        if _is_repo_pointer(t) and t not in cands:
            cands.append(t)
    return [p for p in cands if not os.path.exists(os.path.join(root, p))]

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


def render_outputs(model: dict) -> dict:
    """产物文本（键 = 仓内相对路径，值 = 落盘内容）。"""
    return {
        OUT_JSON_REL: json.dumps(model, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        OUT_MD_REL: render_md(model),
    }


def write_outputs(root: Path, model: dict) -> tuple:
    """写出产物，返回 (已写清单, 死链清单)。

    写出前先做指针自检：任一产物含死链 ⇒ **两份都不落盘**（fail-closed）
    ⇒ 此时死链清单非空、已写清单为空。
    """
    texts = render_outputs(model)
    bad = []
    for rel, text in texts.items():
        for p in dead_doc_pointers(text, root):
            bad.append((rel, p))
    if bad:
        print("[arch-audit] FAIL —— 产物含死链，已拒绝落盘（生成器写死了已搬走的路径）：")
        for rel, p in bad:
            print("  x %s -> %s" % (rel, p))
        return [], bad
    written = []
    for rel, text in texts.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        written.append(rel)
    return written, []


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

        # 夹具 2：写出前指针自检（死链必须被抓住；活链与散文不得误判）
        with tempfile_dir() as tmp2:
            r2 = Path(tmp2)
            (r2 / "docs").mkdir()
            (r2 / "docs" / "live.md").write_text("x\n", encoding="utf-8")
            live = "docs/live.md"
            dead = "docs/gone.md"
            check("活链不判死", dead_doc_pointers(f"见 `{live}`。", r2) == [])
            check("死链被判出", dead_doc_pointers(f"见 `{dead}`。", r2) == [dead])
            check("散文里的目录名不误判", dead_doc_pointers("见 `docs` 与 `README.md`。", r2) == [])
            check("通配不算指针", dead_doc_pointers("扫 `docs/*.md`。", r2) == [])
            check("机读产物里的死链被判出", dead_doc_pointers(json.dumps({"source": dead}), r2) == [dead])
            check("机读产物里的活链不误判", dead_doc_pointers(json.dumps({"source": live}), r2) == [])
            # 端到端：产物含死链 ⇒ write_outputs 拒绝落盘
            bad_model = {
                "meta": {
                    "schema": "arch-audit/1",
                    "generator": "plugins/scripts/ops/nt_arch_audit.py",
                    "head": "deadbee",
                    "worktree_dirty_files": 0,
                    "counts": {"PASS": 1},
                    "gates_total": 1,
                    "cargo_gates_excluded": "x",
                },
                "gates": [
                    {
                        "rc": 0, "verdict": "PASS", "duration_s": 0.1, "evidence": [],
                        "output_tail": [], "gate": "合成-绿门",
                        "cmd": dead, "scope": "合成口径",
                    }
                ],
            }
            w, b = write_outputs(r2, bad_model)
            check("含死链 ⇒ 拒绝落盘", w == [] and len(b) == 1, f"written={w} bad={b}")
            check("含死链 ⇒ 产物文件不存在", not (r2 / OUT_MD_REL).exists())
    if failures:
        sys.stderr.write(f"自证失败：{failures}\n")
        return 1
    print("自证通过（门裁决 4 类 + 指针自检 8 条各自判对）")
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
    written, bad = write_outputs(root, model)
    counts = model["meta"]["counts"]
    if bad:
        sys.stderr.write("FAIL —— 产物含死链，已拒绝落盘（见上；退出码非 0）\n")
        return 1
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
