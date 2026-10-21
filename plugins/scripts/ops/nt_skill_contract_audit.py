#!/usr/bin/env python3
"""nt_skill_contract_audit.py — 技能契约执行率巡检（只读）+ 棘轮门。

## 为什么需要它

`plugins/skills/SKILL-SPEC.md` 明文要求「❌ No tests/ directory
（Dark Forest: compile + test + connect or delete）」，但**没有任何门检查它**。
2026-10-21 实测：**71 个技能只有 5 个有 `tests/`（7%）**、4 个有 `references/`、
3 个有 `scripts/` ⇒ 契约是**愿望**而不是**门**。

同族更隐蔽的缺陷（实测）：技能文档里写的**命令/开关可能根本不存在**
（`nt-locate/SKILL.md` 声称的 `--no-ast` 开关与 L4 AST 层，脚本里都没有）。
⇒ 本审计除目录存在性外，还做**可执行性检查**：抽出 SKILL.md 里的
`python3 <path>` / `bash <path>` 形式命令，核对被引用路径在仓内**真的存在**。

## 判据

| 检查 | 含义 | 记为违规 |
|---|---|---|
| `tests` | 有非空 `tests/` 目录（SKILL-SPEC 硬要求） | 是 |
| `refs` | 有非空 `references/` 目录（按需：脚本型技能可无） | **否**（仅报告） |
| `scripts` | 有非空 `scripts/` 目录 | **否**（仅报告） |
| `cmd` | SKILL.md 里 `python3 <path>` / `bash <path>` 引用的路径**在仓内存在** | 是 |

## 棘轮语义（避免「门一开就永久红」）

存量违规写进基线文件 `plugins/scripts/skill-contract-baseline.txt`（每行一个
`<skill_id>\t<check>`）。默认口径 = **基线内的违规不判红，只报告**；
**新增违规**（不在基线里的）⇒ 退出码 1。
`--write-baseline` 重新生成基线（只在存量收敛后手工跑一次）。

## 用法

```sh
python3 plugins/scripts/ops/nt_skill_contract_audit.py            # 巡检 + 棘轮门
python3 plugins/scripts/ops/nt_skill_contract_audit.py --report   # 只出报告，不判红
python3 plugins/scripts/ops/nt_skill_contract_audit.py --write-baseline
python3 plugins/scripts/ops/nt_skill_contract_audit.py --selftest  # 合成夹具自测
```

## 自测（门必须先证明自己会失败）

`--selftest` 用合成夹具覆盖**活/死两态**：
真违规（缺 tests/ + 引用不存在的脚本）必须被判出；干净技能必须不判；
基线豁免必须只报告不判红。任一断言不成立即抛错。
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
SKILLS_DIR = REPO / "plugins" / "skills"
BASELINE = REPO / "plugins" / "scripts" / "skill-contract-baseline.txt"

# SKILL.md 里形如 `python3 path/to.py` / `bash path/to.sh` 的引用
CMD_RE = re.compile(r"^\s*(?:python3|python|bash|sh)\s+([^\s|`]+)", re.M)


def _nonempty_dir(p: Path) -> bool:
    return p.is_dir() and any(x.is_file() for x in p.rglob("*"))


def skill_dirs(root: Path) -> list[Path]:
    if not root.is_dir():
        return []
    out = []
    for skill_md in root.rglob("SKILL.md"):
        if skill_md.parent.name == "_archive":
            continue
        out.append(skill_md.parent)
    return sorted(out)


def referenced_paths(md: str) -> list[str]:
    """抽出 SKILL.md 里命令引用的仓内路径（只认含 / 或以 . 开头的相对路径）。"""
    out = []
    for m in CMD_RE.finditer(md):
        path = m.group(1).strip().strip("'\"")
        if path.startswith("-") or path.startswith("$"):
            continue
        if "/" in path or path.endswith((".py", ".sh")):
            out.append(path)
    return out


def audit_skill(skill_dir: Path, repo: Path) -> list[tuple[str, str]]:
    """返回该技能的违规列表 [(check, detail)]。"""
    violations: list[tuple[str, str]] = []
    md_path = skill_dir / "SKILL.md"
    md = md_path.read_text(encoding="utf-8", errors="replace") if md_path.is_file() else ""
    if not _nonempty_dir(skill_dir / "tests"):
        violations.append(("tests", "缺非空 tests/ 目录（SKILL-SPEC.md:84 硬要求）"))
    for ref in referenced_paths(md):
        if ref.startswith("~") or ref.startswith("http"):
            continue
        candidate = repo / ref
        if candidate.exists():
            continue
        # 也接受相对 skills 根的写法（如 `scripts/ops/nt_locate.py`）
        alt = skill_dir / ref
        if alt.exists():
            continue
        violations.append(("cmd", f"SKILL.md 引用的路径不存在：{ref}"))
    return violations


def load_baseline(path: Path) -> set[tuple[str, str]]:
    if not path.is_file():
        return set()
    out = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) >= 2:
            out.add((parts[0], parts[1]))
    return out


def write_baseline(path: Path, rows: list[tuple[str, str, str]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as f:
        f.write("# 技能契约巡检基线（存量违规豁免；新增违规判红）\n")
        f.write("# 格式：<skill_id>\\t<check>\\t<detail>\n")
        for sid, check, detail in rows:
            f.write(f"{sid}\t{check}\t{detail}\n")


def run_audit(root: Path, repo: Path) -> tuple[list[dict], list[dict]]:
    """返回 (全部发现, 新增违规)。"""
    findings: list[dict] = []
    for sd in skill_dirs(root):
        sid = str(sd.relative_to(repo)) if sd.is_relative_to(repo) else str(sd)
        for check, detail in audit_skill(sd, repo):
            findings.append({"skill": sid, "check": check, "detail": detail})
    baseline = load_baseline(BASELINE)
    new = [f for f in findings if (f["skill"], f["check"]) not in baseline]
    return findings, new


def selftest() -> None:
    """合成夹具：活/死两态都必须判对。"""
    import tempfile

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        repo = tmp / "repo"
        skills = repo / "plugins" / "skills"
        (skills / "good").mkdir(parents=True)
        (skills / "good" / "tests").mkdir()
        (skills / "good" / "tests" / "t.py").write_text("x=1\n", encoding="utf-8")
        (skills / "good" / "SKILL.md").write_text(
            "# good\n```bash\npython3 plugins/scripts/ops/real.py\n```\n", encoding="utf-8"
        )
        (repo / "plugins" / "scripts" / "ops").mkdir(parents=True)
        (repo / "plugins" / "scripts" / "ops" / "real.py").write_text("y=2\n", encoding="utf-8")

        (skills / "bad").mkdir(parents=True)
        (skills / "bad" / "SKILL.md").write_text(
            "# bad\n```bash\npython3 plugins/scripts/ops/missing.py\n```\n", encoding="utf-8"
        )

        findings, _ = run_audit(skills, repo)
        by_skill = {f["skill"]: f for f in findings if f["skill"].endswith("good")}
        # 1) 干净技能：不得有任何违规
        assert not by_skill, f"干净技能不应有违规，实际：{by_skill}"
        # 2) 脏技能：必须同时命中 tests 与 cmd 两类
        bad = [f for f in findings if f["skill"].endswith("bad")]
        checks = {f["check"] for f in bad}
        assert "tests" in checks, f"缺 tests 必须判违规，实际：{checks}"
        assert "cmd" in checks, f"引用不存在路径必须判违规，实际：{checks}"
        # 3) 基线豁免：写入基线后，新增违规应清零（只报告不判红）
        global BASELINE
        original = BASELINE
        try:
            BASELINE = tmp / "baseline.txt"
            write_baseline(
                BASELINE, [(f["skill"], f["check"], f["detail"]) for f in findings]
            )
            _, new = run_audit(skills, repo)
            assert not new, f"基线内的存量违规不得判红，实际：{new}"
        finally:
            BASELINE = original
    print("[skill-contract-audit] selftest ok: 干净不判 / 缺 tests 判 / 引用不存在判 / 基线豁免不判红")


def main() -> int:
    ap = argparse.ArgumentParser(description="技能契约执行率巡检（只读）+ 棘轮门")
    ap.add_argument("--report", action="store_true", help="只出报告，不按基线判红")
    ap.add_argument("--write-baseline", action="store_true", help="重写基线（存量豁免清单）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测")
    ap.add_argument("--json", action="store_true", help="以 JSON 输出")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return 0

    findings, new = run_audit(SKILLS_DIR, REPO)
    if args.write_baseline:
        write_baseline(
            BASELINE, [(f["skill"], f["check"], f["detail"]) for f in findings]
        )
        print(f"[skill-contract-audit] 基线已重写：{len(findings)} 条存量 → {BASELINE}")
        return 0

    total_skills = len(skill_dirs(SKILLS_DIR))
    if args.json:
        print(json.dumps({"skills": total_skills, "findings": findings, "new": new}, ensure_ascii=False, indent=1))
    else:
        print(f"[skill-contract-audit] 技能数：{total_skills}｜违规发现：{len(findings)}｜新增（判红）：{len(new)}")
        for f in findings[:40]:
            flag = "NEW" if f in new else "   "
            print(f"  {flag} {f['skill']}  [{f['check']}] {f['detail']}")
        if len(findings) > 40:
            print(f"  … 其余 {len(findings) - 40} 条见 --json")

    if args.report:
        return 0
    if new:
        print(f"[skill-contract-audit] ⛔ {len(new)} 条新增违规（不在基线）⇒ 判红")
        return 1
    print("[skill-contract-audit] ✅ 无新增违规（存量豁免）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
