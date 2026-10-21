#!/usr/bin/env python3
"""nt_skill_tests_check.py — 技能 `tests/` 契约对的**跑测器**（只读，可判红）。

## 为什么需要它

`plugins/skills/SKILL-SPEC.md` 规则 4 定义 `tests/` 是「**prompt + expected 对**」，
规则 66/84 把「无 tests/ 目录」列为反模式（Dark Forest: compile + test + connect or delete）。
但仓内**没有任何跑测器** ⇒ 补 66 个 `tests/` 文件只会得到 66 个**装饰性文件**
（= 假绿，比没有更坏）。⇒ **先有能红的门，再回填契约对。**

## 契约对格式（`tests/contract.json`）

```json
{
  "prompt": "<触发语：从 SKILL.md 的 When to use / 触发段摘取>",
  "expect": ["<该技能自己声明的产物路径或章节标题>"]
}
```

## 判据（跑测器只做**可机器判定**的事）

1. `prompt` 非空、且必须**能在 SKILL.md 里找到**（防止编造触发语）。
2. 每个 `expect` 条目必须满足其一：
   - 是仓内**存在的路径**（技能声明的脚本/参考/产物）；或
   - 是 SKILL.md 里**出现的字面串**（章节标题/命令名）。
   ⇒ 技能文档改了、契约没改 ⇒ 跑测器**判红**（漂移守卫）。
3. 缺 `tests/contract.json`、JSON 非法、字段缺失 ⇒ 判红。

## 诚实边界

- 这是**漂移守卫**（contract drift guard），**不是**行为测试：文档与契约同源时恒绿。
  真正的行为测试只存在于带 `scripts/` 的技能（脚本存在性 + 可执行性由
  `nt_skill_contract_audit.py` 的 cmd 判据覆盖）。
- 因此本跑测器的价值是：**技能被改后必须显式确认契约**，而不是证明技能好用。

## 用法

```sh
python3 plugins/scripts/ops/nt_skill_tests_check.py            # 全量跑测（有违规即 rc=1）
python3 plugins/scripts/ops/nt_skill_tests_check.py --report   # 只出报告
python3 plugins/scripts/ops/nt_skill_tests_check.py --generate # 回填 tests/contract.json（幂等）
python3 plugins/scripts/ops/nt_skill_tests_check.py --selftest  # 合成夹具自测（活/死两态）
```
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
SKILLS_DIR = REPO / "plugins" / "skills"
CONTRACT = "tests/contract.json"

TRIGGER_RE = re.compile(
    r"^.{0,4}(when to use|use when|触发|适用|当用户|when the user|use cases?).{0,120}$",
    re.I | re.M,
)
PATH_TOKEN_RE = re.compile(r"(?:plugins|scripts|docs|\.neotrix)/[A-Za-z0-9_./-]+\.[A-Za-z0-9]+")
HEADING_RE = re.compile(r"^#{2,3}\s+(.+?)\s*$", re.M)


def skill_dirs(root: Path) -> list[Path]:
    return sorted({p.parent for p in root.rglob("SKILL.md") if p.parent.name != "_archive"})


def _first_headings(md: str) -> list[str]:
    return [h.strip() for h in HEADING_RE.findall(md)][:3]


def _triggers(md: str) -> list[str]:
    out = []
    for m in TRIGGER_RE.finditer(md):
        line = m.group(0).strip()
        if 8 <= len(line) <= 200:
            out.append(line)
        if len(out) >= 3:
            break
    return out


def generate_contract(skill: Path) -> dict:
    """从技能自己的 SKILL.md 摘出契约对（幂等：同输入同输出）。"""
    md = (skill / "SKILL.md").read_text(encoding="utf-8", errors="replace")
    prompt = ""
    for cand in _triggers(md):
        prompt = cand
        break
    if not prompt:
        # 兜底：取第一段非标题正文（至少 8 字）
        for line in md.splitlines():
            s = line.strip()
            if s and not s.startswith(("#", "```", "|", "-", "*")) and len(s) >= 8:
                prompt = s
                break
    expect: list[str] = []
    for tok in PATH_TOKEN_RE.findall(md):
        if tok not in expect and (REPO / tok).exists():
            expect.append(tok)
    for h in _first_headings(md):
        if h and h not in expect:
            expect.append(h)
    return {"prompt": prompt, "expect": expect[:6]}


def check_skill(skill: Path, repo: Path) -> list[str]:
    """返回该技能的违规列表（空 = 通过）。"""
    problems: list[str] = []
    cpath = skill / CONTRACT
    if not cpath.is_file():
        return [f"缺 {CONTRACT}（SKILL-SPEC 规则 4/84：tests/ 是 prompt+expected 对）"]
    try:
        data = json.loads(cpath.read_text(encoding="utf-8"))
    except Exception as e:  # noqa: BLE001
        return [f"{CONTRACT} 非法 JSON：{e}"]
    prompt = data.get("prompt")
    expect = data.get("expect")
    if not isinstance(prompt, str) or not prompt.strip():
        problems.append("prompt 缺失或为空")
    if not isinstance(expect, list) or not expect:
        problems.append("expect 缺失或为空")
    if problems:
        return problems
    md = (skill / "SKILL.md").read_text(encoding="utf-8", errors="replace")
    if prompt.strip() not in md:
        problems.append(f"prompt 在 SKILL.md 中找不到（编造触发语？）: {prompt[:60]!r}")
    for e in expect:
        if not isinstance(e, str) or not e.strip():
            problems.append("expect 含空条目")
            continue
        if (repo / e).exists():
            continue
        if e in md:
            continue
        problems.append(f"expect 条目既非仓内路径、也不在 SKILL.md 中：{e[:60]!r}")
    return problems


def run_all(root: Path, repo: Path) -> list[tuple[str, list[str]]]:
    out = []
    for s in skill_dirs(root):
        p = check_skill(s, repo)
        if p:
            out.append((str(s.relative_to(repo)) if s.is_relative_to(repo) else str(s), p))
    return out


def selftest() -> None:
    import tempfile

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        repo = tmp / "repo"
        skill = repo / "plugins" / "skills" / "demo"
        (skill / "tests").mkdir(parents=True)
        (skill / "SKILL.md").write_text(
            "# demo\n## When to use\n当用户要跑 demo 时使用\n## Steps\n1. do it\n"
            "参考 plugins/skills/demo/ref.md\n",
            encoding="utf-8",
        )
        (skill / "ref.md").write_text("x\n", encoding="utf-8")
        # ① 合规契约
        (skill / CONTRACT).write_text(
            json.dumps({"prompt": "当用户要跑 demo 时使用", "expect": ["plugins/skills/demo/ref.md", "Steps"]}, ensure_ascii=False),
            encoding="utf-8",
        )
        assert not check_skill(skill, repo), "合规契约不应判违规"
        # ② prompt 编造 ⇒ 判红
        (skill / CONTRACT).write_text(
            json.dumps({"prompt": "不存在的触发语", "expect": ["Steps"]}, ensure_ascii=False), encoding="utf-8"
        )
        assert check_skill(skill, repo), "编造 prompt 必须判红"
        # ③ expect 指向不存在的路径且不在 SKILL.md ⇒ 判红
        (skill / CONTRACT).write_text(
            json.dumps({"prompt": "当用户要跑 demo 时使用", "expect": ["plugins/skills/demo/missing.md"]}, ensure_ascii=False),
            encoding="utf-8",
        )
        assert check_skill(skill, repo), "expect 失效必须判红"
        # ④ 缺 contract ⇒ 判红
        (skill / CONTRACT).unlink()
        assert check_skill(skill, repo), "缺 contract 必须判红"
    print("[skill-tests-check] selftest ok: 合规放行 / 编造 prompt 红 / expect 失效红 / 缺 contract 红")


def main() -> int:
    ap = argparse.ArgumentParser(description="技能 tests/ 契约对跑测器")
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--generate", action="store_true", help="回填 tests/contract.json（幂等）")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        selftest()
        return 0

    if args.generate:
        made = 0
        for s in skill_dirs(SKILLS_DIR):
            cpath = s / CONTRACT
            if cpath.is_file():
                continue  # 幂等：已有契约不覆盖（人工修过的优先）
            data = generate_contract(s)
            if not data["prompt"] or not data["expect"]:
                print(f"[skill-tests-check] 跳过（摘不出契约对）：{s}")
                continue
            cpath.parent.mkdir(parents=True, exist_ok=True)
            cpath.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
            made += 1
        print(f"[skill-tests-check] 已回填 {made} 个 tests/contract.json")
        return 0

    bad = run_all(SKILLS_DIR, REPO)
    total = len(skill_dirs(SKILLS_DIR))
    if args.report:
        for skill, problems in bad:
            print(f"  {skill}")
            for p in problems:
                print(f"     - {p}")
        print(f"[skill-tests-check] 技能 {total}｜契约违规 {len(bad)}")
        return 0
    if bad:
        print(f"[skill-tests-check] ⛔ {len(bad)}/{total} 个技能的 tests/ 契约不合规")
        for skill, problems in bad[:20]:
            print(f"  {skill}")
            for p in problems:
                print(f"     - {p}")
        return 1
    print(f"[skill-tests-check] ✅ {total} 个技能的 tests/ 契约全部合规")
    return 0


if __name__ == "__main__":
    sys.exit(main())
