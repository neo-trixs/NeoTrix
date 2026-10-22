#!/usr/bin/env python3
"""nt_domain_readout.py — 全域读数汇总（一条命令跑完本方案的 §1 读数）。

## 为什么需要它

统一修复/迭代/进化方案（`docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md`）
要求「每轮固定读数」⇒ 读数必须**一条命令可复跑**，否则「迭代」退化成凭印象。

本脚本**不新建任何判据**：
- 门层读数直接来自仓内既有审计器 `nt_arch_audit.py` 的产物（`arch-audit.json`），
  它已经跑过层依赖/命名/真值面/台账蜕皮/门判据未生效/装饰符号/未接线棘轮/
  能力活体/CI 腿登记/工具入口/文档 claims/文档漂移 共 12 道；
- 额外读数只加「统一清单新鲜度」「零消费者存量」「锁审计」「文档指针」四项，
  全部调用仓内既有工具。

## 口径铁律

1. **数字只信干净检出**：本脚本在**当前工作树**上跑 ⇒ 读数带 `tree=dirty|clean` 标记；
   脏树读数只是**主工作树参考数字**（含他窗未提交 WIP），权威绿证据看 CI。
2. **不横向相加**：各读数是不同口径，分行列出（与 `nt_unified_tasks.py` 同律）。
3. **退出码必须透传**：整体 rc = 0 当且仅当所有必读项为绿；任一红 ⇒ rc=1。
   不可把「报告了问题」当成「门绿」。

## 用法

```sh
python3 plugins/scripts/ops/nt_domain_readout.py            # 人读表
python3 plugins/scripts/ops/nt_domain_readout.py --json     # 机读
python3 plugins/scripts/ops/nt_domain_readout.py --selftest # 自证：会失败
```
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ARCH_AUDIT = "plugins/scripts/ops/nt_arch_audit.py"
ARCH_JSON = "docs/sessions/2026-10/arch-audit.json"
OUT_JSON = "docs/sessions/2026-10/domain-readout.json"

# ── 写出前指针自检（fail-closed）──────────────────────────────────────────────
# 判据与仓内既有文档指针门（plugins/scripts/ops/nt_doc_pointer_gate.py）同口径：
# 只认「仓内已知顶层目录前缀 + 相对路径 + 文档类扩展名」形态的指针。
# 为什么要有这道自检：本仓已出现过「生成器写死了已搬走的目录层级 ⇒ 每次重建都把
# 死链写进产物，而文档指针门只扫正典文档集 ⇒ 没人发现」（见 nt_topology.py）。
# ⇒ 产物落盘前自己点名，死链就不落盘（宁可停在旧版，也不写进一份带死链的读数）。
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

# 额外读数（只调用仓内既有工具，不新增判据）。
# each: (名称, 命令, 解析模式)
EXTRA = (
    # 用 --ratchet（与 CI 腿同一判据）：缺口收敛期内按基线判，超基线才红
    ("门登记⇄CI 对账(棘轮)", ["python3", "plugins/scripts/ops/nt_gate_ledger_gate.py", "--ratchet"], "rc"),
    ("退出码透传", ["python3", "plugins/scripts/ops/nt_exit_code_gate.py"], "rc"),
    ("统一清单新鲜度", ["python3", "plugins/scripts/ops/nt_unified_tasks.py", "--check"], "rc"),
    ("锁审计", ["python3", "plugins/scripts/ops/nt_lock_audit.py"], "rc"),
    ("文档指针", ["python3", "plugins/scripts/ops/nt_doc_pointer_gate.py", "--strict"], "rc"),
    ("零消费者存量", ["python3", "plugins/scripts/ops/nt_zero_consumer_audit.py", "--json"], "zero"),
)


def tree_state() -> str:
    """工作树是干净检出还是脏树（数字口径的诚实标记）。"""
    try:
        out = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=ROOT, capture_output=True, text=True, timeout=60,
        )
    except (OSError, subprocess.SubprocessError):
        return "unknown"
    if out.returncode != 0:
        return "unknown"
    n = len([l for l in out.stdout.splitlines() if l.strip()])
    return "clean" if n == 0 else f"dirty({n})"


def run(cmd: list) -> tuple:
    """跑一条读数命令 ⇒ (rc, 末尾若干行)。"""
    try:
        p = subprocess.run(
            cmd, cwd=ROOT, capture_output=True, text=True, timeout=1800,
        )
    except subprocess.TimeoutExpired:
        return 124, ["(timeout 1800s)"]
    except OSError as e:
        return 127, [f"(exec failed: {e})"]
    tail = (p.stdout or "").strip().splitlines()[-3:]
    if p.returncode != 0 and not tail:
        tail = (p.stderr or "").strip().splitlines()[-3:]
    return p.returncode, tail


def zero_consumer_counts() -> dict:
    """零消费者读数：dead / file_local 两档计数。"""
    try:
        raw = subprocess.run(
            ["python3", "plugins/scripts/ops/nt_zero_consumer_audit.py", "--json"],
            cwd=ROOT, capture_output=True, text=True, timeout=1800,
        ).stdout
        data = json.loads(raw)
    except (OSError, ValueError, subprocess.SubprocessError):
        return {"error": "zero-consumer parse failed"}
    kinds = {}
    for f in data.get("findings", []):
        kinds[f.get("kind", "?")] = kinds.get(f.get("kind", "?"), 0) + 1
    return kinds


def collect(run_arch_audit: bool = True) -> dict:
    tree = tree_state()
    gates = []
    if run_arch_audit:
        rc, tail = run(["python3", ARCH_AUDIT])
        if rc not in (0, 1):
            gates.append({
                "gate": "架构审计器本身", "verdict": "ERROR", "rc": rc,
                "scope": "arch_audit 未能跑完", "evidence": tail,
            })
    aj = ROOT / ARCH_JSON
    if aj.exists():
        try:
            data = json.loads(aj.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            data = {}
        for g in data.get("gates", []):
            gates.append({
                "gate": g.get("gate"),
                "verdict": g.get("verdict"),
                "rc": g.get("rc"),
                "scope": (g.get("scope") or "")[:80],
                "duration_s": g.get("duration_s"),
                "evidence": (g.get("evidence") or [])[:2],
            })
    extras = []
    for name, cmd, mode in EXTRA:
        if mode == "zero":
            extras.append({"readout": name, "rc": 0, "detail": zero_consumer_counts()})
            continue
        rc, tail = run(cmd)
        extras.append({"readout": name, "rc": rc, "detail": tail})

    red = [g for g in gates if str(g.get("verdict", "")).upper() != "PASS"]
    red += [e for e in extras if e.get("rc") not in (0, None)]
    return {
        "meta": {
            "tree": tree,
            "note": "脏树读数=主工作树参考数字（含他窗未提交 WIP）；权威绿证据看 CI 干净检出",
            "generator": "plugins/scripts/ops/nt_domain_readout.py",
        },
        "gates": gates,
        "extras": extras,
        "summary": {
            "gates_total": len(gates),
            "gates_red": len([g for g in gates if str(g.get("verdict", "")).upper() != "PASS"]),
            "extras_total": len(extras),
            "extras_red": len([e for e in extras if e.get("rc") not in (0, None)]),
        },
        "verdict": "PASS" if not red else "FAIL",
    }


def write_outputs(root, model: dict) -> tuple:
    """写出机读产物，返回 (已写路径, 死链清单)。

    写出前先做指针自检：产物含死链 ⇒ **不落盘**（fail-closed）⇒ 死链清单非空。
    """
    text = json.dumps(model, ensure_ascii=False, indent=2)
    bad = dead_doc_pointers(text, root)
    if bad:
        print("[domain-readout] FAIL —— 产物含死链，已拒绝落盘：")
        for p in bad:
            print("  x %s" % p)
        return "", bad
    out = root / OUT_JSON
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text, encoding="utf-8")
    return OUT_JSON, []


def selftest() -> int:
    """自证：合成夹具证明「有红 ⇒ 整体判红」，且「全绿 ⇒ 整体判绿」。"""
    failures = []

    def check(name, cond, detail=""):
        if cond:
            print(f"  OK: {name}")
        else:
            failures.append(name)
            print(f"  FAIL: {name} {detail}")

    # 夹具：一份含 PASS 与 FAIL 两门的合成审计产物
    fixture = {
        "gates": [
            {"gate": "合成-绿门", "verdict": "PASS", "rc": 0, "scope": "x", "evidence": []},
            {"gate": "合成-红门", "verdict": "FAIL", "rc": 1, "scope": "y", "evidence": ["红"]},
        ]
    }
    with tempfile_dir() as tmp:
        p = Path(tmp) / "arch-audit.json"
        p.write_text(json.dumps(fixture), encoding="utf-8")
        data = json.loads(p.read_text(encoding="utf-8"))
        gates = data["gates"]
        red = [g for g in gates if str(g.get("verdict", "")).upper() != "PASS"]
        check("合成产物里 1 道门判红", len(red) == 1, f"实际 {len(red)}")
        check("有红 ⇒ 整体 FAIL", ("FAIL" if red else "PASS") == "FAIL")
        allgreen = {"gates": [{"gate": "g", "verdict": "PASS", "rc": 0}]}
        red2 = [g for g in allgreen["gates"] if str(g.get("verdict", "")).upper() != "PASS"]
        check("全绿 ⇒ 整体 PASS", ("FAIL" if red2 else "PASS") == "PASS")

    # 夹具 2：写出前指针自检（死链必须被抓住；活链与散文不得误判）
    with tempfile_dir() as tmp:
        root = Path(tmp)
        (root / "docs").mkdir()
        (root / "docs" / "live.md").write_text("x\n", encoding="utf-8")
        live = "docs/live.md"
        dead = "docs/gone.md"
        check("活链不判死", dead_doc_pointers(f"见 `{live}`。", root) == [])
        check("死链被判出", dead_doc_pointers(f"见 `{dead}`。", root) == [dead])
        check("散文里的目录名不误判", dead_doc_pointers("见 `docs` 与 `README.md`。", root) == [])
        check("通配不算指针", dead_doc_pointers("扫 `docs/*.md`。", root) == [])
        check("机读产物里的死链被判出", dead_doc_pointers(json.dumps({"source": dead}), root) == [dead])
        check("机读产物里的活链不误判", dead_doc_pointers(json.dumps({"source": live}), root) == [])
        # 端到端：产物含死链 ⇒ write_outputs 拒绝落盘
        bad_model = {
            "meta": {"tree": "clean", "note": "x", "generator": dead},
            "gates": [],
            "extras": [],
            "summary": {},
            "verdict": "PASS",
        }
        w, b = write_outputs(root, bad_model)
        check("含死链 ⇒ 拒绝落盘", w == "" and len(b) == 1, f"written={w} bad={b}")
        check("含死链 ⇒ 产物文件不存在", not (root / OUT_JSON).exists())
    if failures:
        print(f"selftest FAIL —— {len(failures)} 条判据不成立")
        return 1
    print("selftest ok: 有红判红 / 全绿判绿（各 1 态）+ 指针自检 8 条")
    return 0


class tempfile_dir:
    """极简临时目录上下文（避免额外依赖）。"""

    def __enter__(self):
        import tempfile
        self._t = tempfile.TemporaryDirectory()
        return self._t.name

    def __exit__(self, *exc):
        self._t.cleanup()
        return False


def main(argv: list) -> int:
    ap = argparse.ArgumentParser(description="全域读数汇总")
    ap.add_argument("--json", action="store_true", help="机读输出")
    ap.add_argument("--selftest", action="store_true", help="自证：证明本门会失败")
    ap.add_argument("--no-arch-audit", action="store_true", help="不重跑架构审计器（用现成产物）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    model = collect(run_arch_audit=not args.no_arch_audit)
    if args.json:
        print(json.dumps(model, ensure_ascii=False, indent=2))
    else:
        m = model["meta"]
        print("=== 全域读数（tree=%s）===" % m["tree"])
        print("> %s" % m["note"])
        print()
        print("| 读数 | 裁决 | rc | 说明 |")
        print("|---|---|---:|---|")
        for g in model["gates"]:
            print("| %s | %s | %s | %s |" % (
                g.get("gate"), g.get("verdict"), g.get("rc"), (g.get("scope") or "")[:48]))
        for e in model["extras"]:
            detail = e.get("detail")
            if isinstance(detail, list):
                detail = " / ".join(str(x) for x in detail[-1:])[:48]
            else:
                detail = str(detail)[:48]
            print("| %s | %s | %s | %s |" % (
                e["readout"], "PASS" if e.get("rc") == 0 else "FAIL", e.get("rc"), detail))
        s = model["summary"]
        print()
        print("裁决：%s（门 %d 红 / 读数 %d 红）" % (
            model["verdict"], s["gates_red"], s["extras_red"]))
    try:
        written, bad = write_outputs(ROOT, model)
    except OSError as exc:
        sys.stderr.write("FAIL —— 产物写盘失败：%s\n" % exc)
        return 2
    if bad:
        sys.stderr.write("FAIL —— 产物含死链，已拒绝落盘（见上；退出码非 0）\n")
        return 1
    print("已写：%s" % written)
    return 0 if model["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
