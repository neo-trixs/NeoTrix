#!/usr/bin/env python3
"""nt_harness.py — NeoTrix 递归 harness 自进化框架（熔炼自 google-research/harness2）。

# 它解决什么

Harness² 的判据：模型的**权重不变**，变的是模型外面的 harness（系统提示/护栏/记忆/
工具指引/子 agent/skill/脚本/插件）。两个递归：

- 任务级：Propose → Probe → Compose（提议编辑 → 用真实执行探测 → 按行为对比组合）
- harness 级：把「被采纳的 harness + 有证据的教训」写进按域的经验库，供下一个任务读

本脚本只实现**可判定的骨架**：账本身份、冻结输入、可编辑面、候选选择、经验库、
反泄漏。它**不做**模型调用，也不假装能替代真实评测——真实打分由外部 evaluator 给出。

# 为什么这些不变量必须有

| 不变量 | 防的缺陷 |
|---|---|
| R=4k / P=3k，且**先查重复标签再查计数** | 重复标签可以「凑满」计数，让没真正跑过的候选进入账本 |
| 冻结输入 sha256 在 init 时钉死，verify 重算 | 评测中途换语料 = 自己出题自己考 |
| 可编辑面白名单 | 优化器改到评测器/护栏 = 既当运动员又当裁判 |
| 禁用标记扫描（pass_rate 等） | 评分结论泄进模型上下文 = 抄答案 |
| 选择必须过棘轮（baseline） | 「新 harness 更差但被采纳」= 退化 |
| EXPERIENCE 三字段（cue/lesson/evidence） | 只存结论不存证据 = 经验库变成传闻库 |
| 冻结 glob 零命中即失败 | 空冻结集让整道门结构上不可能失败 |

# 用法

  nt_harness.py init    --run DIR --task ID --domain NAME --surface FILE [--k K] [--mode agg|seq] [--baseline F]
  nt_harness.py record  --run DIR --kind rollout|session --label L [--usd F] [--cached] [--attempts N]
  nt_harness.py verify  --run DIR [--strict]
  nt_harness.py select  --run DIR --candidates FILE [--baseline F]
  nt_harness.py adopt   --run DIR --task ID --domain NAME --tree DIR --cue S --lesson S --evidence S [--confidence S] [--experience-domain NT-*] [--cycle N]
  nt_harness.py rollback --run DIR --task ID --domain NAME --to SHA|PREFIX
  nt_harness.py prune   --run DIR --domain NAME --keep TASK [--keep TASK ...]
  nt_harness.py audit   --root DIR [--surface FILE] [--runs-dir DIR] [--strict] [--require-run]
  nt_harness.py publish --run DIR [--domain NAME] [--experience-cli PATH] [--dry-run]
  nt_harness.py scan    --tree DIR [--surface FILE] [--mode repo|bundle] [--strict]
  nt_harness.py status  [--run DIR | --root DIR]
  nt_harness.py --selftest
  nt_harness.py --help

`--surface` 省略时回落到 `<root>/.neotrix/harness/neotrix-surface.json`；
`status` 省略 `--run` 时取该仓 runs_dir 里最新的 run。缺 `--run` 的命令报用法错（退出 2）。

退出码：0 通过 / 1 违规 / 2 用法错。
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

EXIT_OK, EXIT_FAIL, EXIT_USAGE = 0, 1, 2

# 这些命令的语义要求显式指定 run 目录（`scan`/`status`/`audit` 有各自回落规则）。
REQUIRE_RUN = ("init", "record", "verify", "select", "adopt", "rollback", "prune", "publish")

DEFAULT_MARKERS = (
    "pass_rate",
    "test_pass_rate",
    "n_passed",
    "n_criteria",
    "deterministic_eval_summary",
    '"expected_label"',
    '"gold_label"',
)

TEXT_SUFFIXES = {
    ".md", ".txt", ".json", ".jsonl", ".csv", ".tsv", ".yaml", ".yml",
    ".html", ".py", ".sh", ".toml", ".ini", ".js", ".mjs", ".rs",
}

# 经验桥（自我循环）：adopt 必须同时产出 `experience.json`，供
# `neotrix-experience absorb -` 写入 KB `experience` 命名空间；Rust 侧
# `nt_core_recursive_harness` 审计该载荷并把采纳能力同步进 NT-META 分支。
EXPERIENCE_SCHEMA = 1
NT_DOMAINS = (
    "NT-CORE", "NT-MIND", "NT-MEMORY", "NT-WORLD", "NT-ACT", "NT-IO",
    "NT-SHIELD", "NT-META", "NT-REPAIR", "NT-GOVERNANCE", "NT-NEXUS",
)
EXPERIENCE_TYPES = ("pattern", "rule", "defect", "insight", "cycle", "artifact")

# 自由域 → 能力网分支（未命中则 NT-META：harness 治理的是元认知指令面）。
# 短词（io/act）只按整词匹配：`agent-instructions` 曾因子串 "io" 被误映射成 NT-IO。
_DOMAIN_HINTS = (
    ("security", "NT-SHIELD"), ("shield", "NT-SHIELD"), ("jailbreak", "NT-SHIELD"),
    ("memory", "NT-MEMORY"), ("recall", "NT-MEMORY"),
    ("world", "NT-WORLD"), ("search", "NT-WORLD"),
    ("repair", "NT-REPAIR"), ("heal", "NT-REPAIR"),
    ("govern", "NT-GOVERNANCE"), ("policy", "NT-GOVERNANCE"),
    ("nexus", "NT-NEXUS"), ("session", "NT-NEXUS"),
    ("instruct", "NT-META"), ("harness", "NT-META"), ("meta", "NT-META"),
    ("mind", "NT-MIND"), ("reason", "NT-MIND"),
    ("tool", "NT-ACT"), ("act", "NT-ACT"),
    ("file", "NT-IO"), ("io", "NT-IO"),
)


class HarnessError(RuntimeError):
    """一条可读的违规说明；main() 会把它打成 [FAIL] 并返回 1。"""


# ─── 基础 IO ────────────────────────────────────────────────────────────────

def _now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _read_json(path: Path):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise HarnessError(f"missing file: {path}")
    except json.JSONDecodeError as exc:
        raise HarnessError(f"invalid JSON in {path}: {exc}")


def _write_json(path: Path, obj) -> None:
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def _append_jsonl(path: Path, obj) -> None:
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(obj, ensure_ascii=False) + "\n")
        fh.flush()
        os.fsync(fh.fileno())


def _read_jsonl(path: Path) -> list[dict]:
    path = Path(path)
    if not path.is_file():
        return []
    out = []
    for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError as exc:
            raise HarnessError(f"{path}:{i} invalid JSON: {exc}")
    return out


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with Path(path).open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _tree_files_sha(tree: Path) -> str:
    """对整棵树做确定性哈希：按相对路径字典序，逐个喂 `rel + "\\0" + 内容 + "\\0"`。

    内容相同就得到同一个值，与落盘顺序、时间戳无关；回滚存档靠它证明自己没被改过。
    """
    tree = Path(tree)
    files = sorted(
        (p for p in tree.rglob("*") if p.is_file()),
        key=lambda p: p.relative_to(tree).as_posix(),
    )
    h = hashlib.sha256()
    for p in files:
        h.update(p.relative_to(tree).as_posix().encode("utf-8"))
        h.update(b"\0")
        h.update(p.read_bytes())
        h.update(b"\0")
    return h.hexdigest()


def _frozen_map_sha(frozen: dict) -> str:
    """对 frozen.json 的 `rel -> sha256` 映射做确定性哈希（按键排序）。"""
    h = hashlib.sha256()
    for rel in sorted(frozen):
        h.update(str(rel).encode("utf-8"))
        h.update(b"\0")
        h.update(str(frozen[rel]).encode("utf-8"))
        h.update(b"\0")
    return h.hexdigest()


# ─── 路径匹配（`*` 不跨 `/`，`**` 跨层）──────────────────────────────────

def _glob_re(pattern: str) -> re.Pattern:
    pat = pattern.replace("\\", "/").lstrip("./")
    out, i = ["^"], 0
    while i < len(pat):
        c = pat[i]
        if c == "*":
            if i + 1 < len(pat) and pat[i + 1] == "*":
                i += 2
                if i < len(pat) and pat[i] == "/":
                    i += 1
                out.append(".*")
                continue
            out.append("[^/]*")
        elif c == "?":
            out.append("[^/]")
        else:
            out.append(re.escape(c))
        i += 1
    out.append("$")
    return re.compile("".join(out))


def _match_any(rel: str, patterns) -> bool:
    rel = rel.replace("\\", "/").lstrip("./")
    return any(_glob_re(p).match(rel) for p in patterns)


def _resolve(root: Path, pattern: str) -> list[Path]:
    """把 glob 展开成文件列表；只支持 `*`/`**`/`?`，够用且不依赖 glob 的隐性行为。

    只从**第一个通配符之前的静态前缀**开始 rglob —— 仓根上直接 rglob 会走进 target/。
    """
    pat = pattern.replace("\\", "/").lstrip("./")
    parts = pat.split("/")
    idx = next((i for i, p in enumerate(parts) if any(ch in p for ch in "*?[")), len(parts))
    base = root.joinpath(*parts[:idx])
    if not base.exists():
        return []
    if idx == len(parts):
        return [base] if base.is_file() else []
    rx = _glob_re(pat)
    return sorted(
        p for p in base.rglob("*")
        if p.is_file() and rx.match(p.relative_to(root).as_posix())
    )


# ─── surface / 账本不变量 ──────────────────────────────────────────────────

DEFAULT_SURFACE_REL = ".neotrix/harness/neotrix-surface.json"


def resolve_surface_path(raw: str, root: Path) -> Path:
    """`--surface` 省略时回落到 `<root>/.neotrix/harness/neotrix-surface.json`。

    2026-10-20 实测：空串会变成 `Path("") == Path(".")`，把目录当文件读，
    直接抛 `IsADirectoryError`（不是门在报错，是工具崩了）⇒ 这里显式分流：
    目录/不存在都给出可读的 HarnessError。
    """
    path = Path(raw) if raw else root / DEFAULT_SURFACE_REL
    if path.is_dir():
        raise HarnessError(f"--surface must point to a file, got a directory: {path}")
    if not path.is_file():
        raise HarnessError(
            f"surface not found: {path} (pass --surface FILE; default is {DEFAULT_SURFACE_REL})"
        )
    return path


def runs_dir_for(root: Path, explicit: str = "") -> Path:
    """run 目录解析：显式 `--runs-dir` > surface.runs_dir > 仓内默认。"""
    if explicit:
        return Path(explicit)
    try:
        surface = load_surface(resolve_surface_path("", root))
        rel = surface.get("runs_dir") or ".neotrix/harness/runs"
    except HarnessError:
        rel = ".neotrix/harness/runs"
    return root / rel


def load_surface(path: Path) -> dict:
    s = _read_json(path)
    if not isinstance(s, dict):
        raise HarnessError("surface must be a JSON object")
    for key in ("name", "editable", "frozen", "always_on"):
        if key not in s:
            raise HarnessError(f"surface missing required key: {key}")
    for key in ("editable", "frozen", "always_on"):
        if not isinstance(s[key], list) or not s[key]:
            raise HarnessError(f"surface.{key} must be a non-empty list")
    s.setdefault("always_on_max", 12000)
    s.setdefault("forbidden_markers", list(DEFAULT_MARKERS))
    s.setdefault("skill_glob", "")
    return s


def expected_rollouts(k: int) -> int:
    """R = 4k：k 基线 + 2k 候选（INV/DOM）+ k 终稿。"""
    return 4 * int(k)


def expected_sessions(k: int) -> int:
    """P = 3k：k INV + k DOM + k 组合。"""
    return 3 * int(k)


def check_ledger(entries: list[dict], k: int) -> dict:
    """先查重复标签，再查计数——顺序不能反（重复能凑满计数）。"""
    rollouts = [e.get("label", "") for e in entries if e.get("kind") == "rollout"]
    sessions = [e.get("label", "") for e in entries if e.get("kind") == "session"]
    bad_kind = sorted({e.get("kind", "") for e in entries} - {"rollout", "session"})
    if bad_kind:
        raise HarnessError(f"unknown ledger kind(s): {bad_kind}")

    dupes = sorted(
        {x for x in rollouts if rollouts.count(x) > 1}
        | {x for x in sessions if sessions.count(x) > 1}
    )
    if dupes:
        raise HarnessError(
            f"duplicate ledger label(s): {dupes} — a repeated label means one run "
            f"silently overwrote another, so a counted candidate was never produced"
        )

    want_r, want_p = expected_rollouts(k), expected_sessions(k)
    if len(rollouts) != want_r or len(sessions) != want_p:
        raise HarnessError(
            f"budget identity violated: R={len(rollouts)} (want {want_r}), "
            f"P={len(sessions)} (want {want_p}); "
            f"rollouts={rollouts}, sessions={sessions}"
        )
    return {
        "k": int(k),
        "R": len(rollouts),
        "P": len(sessions),
        "expected_R": want_r,
        "expected_P": want_p,
        "usd": round(sum(float(e.get("usd", 0) or 0) for e in entries), 6),
        "session_attempts": sum(int(e.get("attempts", 1) or 1) for e in entries if e.get("kind") == "session"),
    }


# ─── init / record ────────────────────────────────────────────────────────

def cmd_init(args) -> int:
    run = Path(args.run)
    root = Path(args.root or ".").resolve()
    surface_path = resolve_surface_path(getattr(args, "surface", ""), root)
    surface = load_surface(surface_path)

    # 冻结集零命中 = 这道门结构上不可能失败 ⇒ 直接拒绝
    frozen = {}
    for pat in surface["frozen"]:
        hits = _resolve(root, pat)
        if not hits:
            raise HarnessError(
                f"frozen glob matched no file: {pat!r} (root={root}) — an empty frozen set "
                f"makes verification structurally unfailable"
            )
        for p in hits:
            frozen[p.relative_to(root).as_posix()] = _sha256(p)

    for pat in surface["editable"]:
        if not _resolve(root, pat):
            raise HarnessError(f"editable glob matched no file: {pat!r} (root={root})")

    run.mkdir(parents=True, exist_ok=True)
    _write_json(run / "run.json", {
        "task": args.task,
        "domain": args.domain,
        "k": int(args.k),
        "mode": args.mode,
        "baseline": args.baseline,
        "created": _now(),
        "surface_name": surface["name"],
        "surface_source": str(surface_path),
        "root": str(root),
    })
    _write_json(run / "surface.json", surface)
    _write_json(run / "frozen.json", frozen)
    (run / "ledger.jsonl").touch()
    (run / "library" / re.sub(r"[\s/\\]+", "__", args.domain).strip() or "unknown").mkdir(
        parents=True, exist_ok=True
    )
    print(f"[OK] init {run} task={args.task} domain={args.domain} k={args.k} "
          f"mode={args.mode} frozen={len(frozen)}")
    return EXIT_OK


def cmd_record(args) -> int:
    run = Path(args.run)
    run_json = _read_json(run / "run.json")
    entries = _read_jsonl(run / "ledger.jsonl")
    label = args.label
    if any(e.get("label") == label and e.get("kind") == args.kind for e in entries):
        # 立刻拒绝，不等 verify：重复标签会静默覆盖一次真实执行
        raise HarnessError(f"duplicate {args.kind} label: {label!r}")
    entry = {
        "kind": args.kind,
        "label": label,
        "usd": float(args.usd or 0),
        "cached": bool(args.cached),
        "attempts": int(args.attempts or 1),
        "at": _now(),
    }
    _append_jsonl(run / "ledger.jsonl", entry)
    entries.append(entry)
    # 允许「未满预算」的中间态；满额时才强校验
    if len([e for e in entries if e["kind"] == "rollout"]) == expected_rollouts(run_json["k"]) and \
       len([e for e in entries if e["kind"] == "session"]) == expected_sessions(run_json["k"]):
        check_ledger(entries, run_json["k"])
        print(f"[OK] record {args.kind}/{label} — ledger complete and identity holds")
    else:
        print(f"[OK] record {args.kind}/{label}")
    return EXIT_OK


# ─── 可编辑面 / 反泄漏校验 ─────────────────────────────────────────────────

def _check_tree_files(surface: dict, tree: Path, *, label: str) -> list[str]:
    """返回违规列表：冻结文件、面外文件、禁用标记。"""
    problems: list[str] = []
    tree = Path(tree)
    if not tree.is_dir():
        return [f"{label}: not a directory: {tree}"]
    for p in sorted(tree.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(tree).as_posix()
        if _match_any(rel, surface["frozen"]):
            problems.append(f"{label}: frozen path inside candidate tree: {rel}")
            continue
        if not _match_any(rel, surface["editable"]):
            problems.append(f"{label}: off-surface file: {rel}")
        if p.suffix.lower() in TEXT_SUFFIXES:
            try:
                body = p.read_text(encoding="utf-8", errors="replace")
            except OSError as exc:
                problems.append(f"{label}: unreadable {rel}: {exc}")
                continue
            for marker in surface.get("forbidden_markers", []):
                if marker in body:
                    problems.append(f"{label}: forbidden marker {marker!r} in {rel}")
    return problems


def _check_always_on(surface: dict, tree: Path) -> tuple[int, list[str]]:
    total, problems = 0, []
    for rel in surface["always_on"]:
        p = Path(tree) / rel
        if not p.is_file():
            problems.append(
                f"always-on file missing: {rel} — a harness tree must be COMPLETE: it has to "
                f"carry every always-on file (they are what the model always reads), not just "
                f"the file you edited"
            )
            continue
        total += len(p.read_text(encoding="utf-8", errors="replace"))
    cap = int(surface.get("always_on_max", 12000))
    if total > cap:
        problems.append(f"always-on content {total} chars > cap {cap}")
    return total, problems


def _check_skills(surface: dict, tree: Path) -> list[str]:
    problems = []
    pattern = surface.get("skill_glob") or ""
    if not pattern:
        return problems
    body = "\n\n".join(
        (Path(tree) / rel).read_text(encoding="utf-8", errors="replace")
        for rel in surface["always_on"]
        if (Path(tree) / rel).is_file()
    )
    for p in _resolve(Path(tree), pattern):
        rel = p.relative_to(tree).as_posix()
        src = p.read_text(encoding="utf-8", errors="replace")[:800]
        m_name = re.search(r"^name:\s*(\S+)\s*$", src, re.M)
        m_desc = re.search(r"^description:\s*(\S.*)$", src, re.M)
        dir_name = p.parent.name
        if not m_desc:
            problems.append(f"skill {rel}: missing frontmatter description (silently dropped at load)")
        if not m_name:
            problems.append(f"skill {rel}: missing frontmatter name")
        else:
            # 14/70 个现有 skill 写 `name: "x"`（带引号是合法 YAML）⇒ 不剥引号会把
            # 合法 skill 判成 name≠dir，门就变成「只接受本仓一半写法」的假门。
            bare = m_name.group(1).strip().strip("\"'")
            if bare != dir_name:
                problems.append(f"skill {rel}: name {bare!r} != dir {dir_name!r}")
        if dir_name not in body:
            problems.append(
                f"skill {rel}: not named in always-on text — an untriggered skill is dead weight"
            )
    return problems


# ─── verify ───────────────────────────────────────────────────────────────

def cmd_verify(args) -> int:
    run = Path(args.run)
    run_json = _read_json(run / "run.json")
    surface = _read_json(run / "surface.json")
    frozen = _read_json(run / "frozen.json")
    entries = _read_jsonl(run / "ledger.jsonl")

    stats = check_ledger(entries, run_json["k"])

    # 冻结输入必须逐字节未变
    root = Path(run_json.get("root", "."))
    for rel, want in sorted(frozen.items()):
        p = root / rel
        if not p.is_file():
            raise HarnessError(f"frozen input missing: {rel}")
        got = _sha256(p)
        if got != want:
            raise HarnessError(
                f"frozen input changed: {rel} (sha256 {got[:12]}… != {want[:12]}…); "
                f"the evaluation corpus must be pinned for the whole run"
            )

    problems: list[str] = []
    for harness_dir in sorted((run / "library").glob("*/harnesses/*/harness")):
        problems += _check_tree_files(surface, harness_dir, label=f"library:{harness_dir.parent.name}")
        _, ao = _check_always_on(surface, harness_dir)
        problems += ao

    sel_path = run / "selection.json"
    if sel_path.is_file():
        sel = _read_json(sel_path)
        if not sel.get("ratchet_ok", False):
            problems.append(
                f"selection refused by ratchet: chosen={sel.get('chosen')} "
                f"score={sel.get('score')} baseline={sel.get('baseline')}"
            )
        baseline = run_json.get("baseline")
        if baseline is not None and sel.get("score") is not None and float(sel["score"]) < float(baseline):
            problems.append(f"chosen score {sel['score']} < baseline {baseline}")

    if problems:
        for p in problems:
            print(f"[FAIL] {p}", file=sys.stderr)
        return EXIT_FAIL

    print(json.dumps({
        "status": "PASS",
        "task": run_json["task"],
        "domain": run_json["domain"],
        "budget": stats,
        "frozen_files": len(frozen),
        "library_entries": len(list((run / "library").glob("*/harnesses/*"))),
    }, ensure_ascii=False, indent=2))
    return EXIT_OK


# ─── select / adopt ───────────────────────────────────────────────────────

def resolve_experience_domain(domain: str, override: str = "") -> str:
    """把 run 的自由域（如 `security-audit`）映射到能力网 `NT-*` 分支。

    `--experience-domain` 显式覆盖优先；非法值直接拒绝（不静默降级）。
    """
    if override:
        d = override.strip().upper()
        if d not in NT_DOMAINS:
            raise HarnessError(
                f"--experience-domain must be one of {list(NT_DOMAINS)}, got {override!r}"
            )
        return d
    d = domain.strip().upper().replace("_", "-")
    if d in NT_DOMAINS:
        return d
    low = domain.lower()
    tokens = set(re.findall(r"[a-z0-9]+", low))
    for needle, branch in _DOMAIN_HINTS:
        if needle in tokens or (len(needle) >= 5 and needle in low):
            return branch
    return "NT-META"


def build_experience_payload(run: Path, task: str, domain: str, cue: str,
                             lesson: str, evidence: str,
                             experience_domain: str = "", cycle: str = "") -> dict:
    """adopt 产出的经验桥载荷（`neotrix-experience absorb -` 的 session schema）。

    只写可执行判据/证据，不写评分结论（库会被下一个任务读到）。
    `session_id` 由 run 目录名 + task 稳定派生 ⇒ 重复 publish 被幂等门禁拒绝。
    """
    run_json = _read_json(run / "run.json")
    branch = resolve_experience_domain(domain, experience_domain)
    slug = task.replace("/", "__")
    session_id = f"harness_{run.name}_{slug}"
    content = (
        f"Adopted harness `{task}` (domain `{domain}`): {lesson.strip()}. "
        f"Trigger: {cue.strip()}."
    )
    return {
        "schema": EXPERIENCE_SCHEMA,
        "session_id": session_id,
        "cycle": (cycle or str(run_json.get("cycle") or run.name)),
        "ts": int(datetime.now(timezone.utc).timestamp()),
        "domain": branch,
        "entries": [{
            "type": "insight",
            "domain": branch,
            "content": content,
            "evidence": evidence.strip(),
            "source": "experiment",
            "verified_by": "recursive-harness adopt",
            "importance": 0.7,
        }],
    }


def validate_experience_payload(payload: dict, surface: dict) -> None:
    """载荷自检：与 Rust `nt_core_recursive_harness` 的审计口径一致。"""
    if payload.get("schema") != EXPERIENCE_SCHEMA:
        raise HarnessError(f"experience.json schema must be {EXPERIENCE_SCHEMA}")
    if not str(payload.get("session_id") or "").strip():
        raise HarnessError("experience.json needs a non-empty session_id")
    dom = str(payload.get("domain") or "")
    if dom not in NT_DOMAINS:
        raise HarnessError(f"experience.json domain must be NT-*, got {dom!r}")
    entries = payload.get("entries")
    if not isinstance(entries, list) or not entries:
        raise HarnessError("experience.json needs a non-empty entries[]")
    for i, e in enumerate(entries):
        if not str(e.get("content") or "").strip():
            raise HarnessError(f"experience entry #{i} has empty content")
        if not str(e.get("evidence") or "").strip():
            raise HarnessError(f"experience entry #{i} has no evidence (a rumour)")
        if e.get("type") not in EXPERIENCE_TYPES:
            raise HarnessError(f"experience entry #{i} type must be one of {list(EXPERIENCE_TYPES)}")
        if e.get("domain") not in NT_DOMAINS:
            raise HarnessError(f"experience entry #{i} domain must be NT-*")
    body = json.dumps(payload, ensure_ascii=False)
    for marker in surface.get("forbidden_markers", []):
        if marker in body:
            raise HarnessError(
                f"forbidden marker {marker!r} in experience.json — the KB experience is "
                f"read by the next task; cite a command or file hash instead of a verdict"
            )


def cmd_select(args) -> int:
    run = Path(args.run)
    run_json = _read_json(run / "run.json")
    raw = _read_json(Path(args.candidates))
    rows = raw.get("candidates", []) if isinstance(raw, dict) else raw
    if not isinstance(rows, list) or not rows:
        raise HarnessError("candidates must be a non-empty list (or {candidates:[...]})")

    pool, dropped = [], []
    for row in rows:
        label = str(row.get("label", "")).strip()
        if not label:
            raise HarnessError("candidate missing label")
        if not bool(row.get("ok", True)):
            dropped.append(f"{label}: rollout not ok ({row.get('error', 'no detail')})")
            continue
        if not bool(row.get("delivered", True)):
            dropped.append(f"{label}: no deliverable")
            continue
        try:
            score = float(row["score"])
        except (KeyError, TypeError, ValueError):
            dropped.append(f"{label}: missing/invalid score")
            continue
        pool.append({
            "label": label,
            "score": score,
            "cost_usd": float(row.get("cost_usd", 0) or 0),
            "why": str(row.get("why", "")),
        })

    if not pool:
        raise HarnessError(f"no usable candidate; dropped={dropped}")

    pool.sort(key=lambda r: (-r["score"], r["cost_usd"], r["label"]))
    best = pool[0]
    baseline = args.baseline if args.baseline is not None else run_json.get("baseline")
    ratchet_ok = baseline is None or best["score"] >= float(baseline)
    record = {
        "task": run_json["task"],
        "domain": run_json["domain"],
        "chosen": best["label"],
        "score": best["score"],
        "cost_usd": best["cost_usd"],
        "baseline": baseline,
        "ratchet_ok": ratchet_ok,
        "why": best["why"] or "highest held-out score; ties broken by cost then label",
        "n_candidates": len(pool),
        "ranking": pool,
        "dropped": dropped,
        "selected_at": _now(),
    }
    _write_json(run / "selection.json", record)
    if not ratchet_ok:
        print(
            f"[FAIL] ratchet: best {best['label']} score={best['score']} < baseline {baseline}; "
            f"refusing adoption (record kept at {run / 'selection.json'})",
            file=sys.stderr,
        )
        return EXIT_FAIL
    print(f"[OK] selected {best['label']} score={best['score']} "
          f"({len(pool)} usable, {len(dropped)} dropped)")
    return EXIT_OK


def cmd_adopt(args) -> int:
    run = Path(args.run)
    run_json = _read_json(run / "run.json")
    surface = _read_json(run / "surface.json")
    tree = Path(args.tree)

    for field, value in (("cue", args.cue), ("lesson", args.lesson), ("evidence", args.evidence)):
        if not str(value or "").strip():
            raise HarnessError(f"EXPERIENCE.{field} must be non-empty (evidence or it is a rumour)")
    if not tree.is_dir() or not any(tree.rglob("*")):
        raise HarnessError(f"harness tree is empty or missing: {tree}")

    problems = _check_tree_files(surface, tree, label="adopt")
    _, ao = _check_always_on(surface, tree)
    problems += ao
    if problems:
        for p in problems:
            print(f"[FAIL] {p}", file=sys.stderr)
        return EXIT_FAIL

    domain_dir = re.sub(r"\s*[/\\]\s*", "__", args.domain).strip() or "unknown"
    slug = args.task.replace("/", "__")
    entry = run / "library" / domain_dir / "harnesses" / slug
    adapter_path = entry / "adapter.json"
    previous = _read_json(adapter_path) if adapter_path.is_file() else {}
    if not isinstance(previous, dict):
        raise HarnessError(f"{adapter_path} must be a JSON object")
    parent_sha = previous.get("files_sha") or None
    versions = [v for v in (previous.get("versions") or []) if isinstance(v, dict)]
    # `.versions` 是回滚存档：重采纳要清掉 entry 里的旧内容，但存档必须留着，
    # 否则上一版就再也回不去了。
    stash = None
    if entry.exists():
        if (entry / ".versions").is_dir():
            stash = entry.parent / f".{slug}.versions.stash"
            if stash.exists():
                shutil.rmtree(stash)
            shutil.move(str(entry / ".versions"), str(stash))
        shutil.rmtree(entry)
    (entry / "harness").parent.mkdir(parents=True, exist_ok=True)
    if stash is not None:
        shutil.move(str(stash), str(entry / ".versions"))
    shutil.copytree(tree, entry / "harness")

    exp = [
        f"# {args.task}",
        "",
        f"- adopted: `{run_json.get('task', args.task)}`",
        f"- components: {sum(1 for p in (entry / 'harness').rglob('*') if p.is_file())} files",
        "",
        "## Why this was chosen",
        (args.why or "selected by held-out score under ratchet").strip(),
        "",
        "## Transferable lesson",
        f"- **cue**: {args.cue.strip()}",
        f"- **lesson**: {args.lesson.strip()}",
        f"- **evidence**: {args.evidence.strip()}",
    ]
    if args.confidence:
        exp.append(f"- **confidence**: {args.confidence.strip()}")
    body = "\n".join(exp)
    # 经验库会被**下一个任务**读进上下文 ⇒ 评分结论写在这里等于把答案递给考生。
    # 上游 harness2 的 assert_no_grader_verdicts 也覆盖 EXPERIENCE.md，不只是 harness 树。
    for marker in surface.get("forbidden_markers", []):
        if marker in body:
            raise HarnessError(
                f"forbidden marker {marker!r} in EXPERIENCE.md — the library is read by the "
                f"next task, so a grader verdict there leaks the answer; cite a command or "
                f"a file hash instead of a score"
            )
    (entry / "EXPERIENCE.md").write_text(body + "\n", encoding="utf-8")

    # 经验桥：adopt 必须同时落一份可被 `neotrix-experience absorb -` 消费的载荷，
    # 否则 harness 的采纳只停留在目录里，意识核心永远学不到（R-P79：导出 ≠ 接入）。
    payload = build_experience_payload(
        run, args.task, args.domain, args.cue, args.lesson, args.evidence,
        experience_domain=getattr(args, "experience_domain", "") or "",
        cycle=getattr(args, "cycle", "") or "",
    )
    validate_experience_payload(payload, surface)
    _write_json(entry / "experience.json", payload)

    # 版本清单：只通过受支持的扩展点（harness 树）进化，每次采纳留一份可回滚的完整副本。
    files_sha = _tree_files_sha(entry / "harness")
    frozen_path = run / "frozen.json"
    frozen_map = _read_json(frozen_path) if frozen_path.is_file() else {}
    if not isinstance(frozen_map, dict):
        raise HarnessError(f"{frozen_path} must be a JSON object")
    at = _now()
    archive = entry / ".versions" / files_sha
    if archive.exists():
        shutil.rmtree(archive)
    shutil.copytree(entry / "harness", archive)
    _write_json(adapter_path, {
        "task": args.task,
        "domain": args.domain,
        "adopted_at": at,
        "parent_sha": parent_sha,
        "files_sha": files_sha,
        "frozen_sha": _frozen_map_sha(frozen_map),
        "versions": versions + [{"files_sha": files_sha, "at": at, "action": "adopt"}],
    })

    _rebuild_index(run / "library" / domain_dir, args.domain)
    print(f"[OK] adopted {args.task} -> {entry} files_sha={files_sha[:12]} "
          f"(experience bridge -> {payload['domain']} {payload['session_id']})")
    return EXIT_OK


def cmd_rollback(args) -> int:
    """把某个任务回滚到 `.versions/<files_sha>/` 里的一份存档。

    `--to` 至少要 8 位十六进制前缀，且必须唯一定位一个已记录版本：命中 0 个或
    多个都报错，不猜。回滚前重算存档的实际哈希，与 adapter.json 里的记录不符
    即判存档被篡改，直接失败且不动当前 harness 树。
    """
    run = Path(args.run)
    _read_json(run / "run.json")
    domain_dir = re.sub(r"\s*[/\\]\s*", "__", args.domain).strip() or "unknown"
    slug = args.task.replace("/", "__")
    entry = run / "library" / domain_dir / "harnesses" / slug
    adapter_path = entry / "adapter.json"
    if not adapter_path.is_file():
        raise HarnessError(f"no adapter.json for {args.task}: {adapter_path} (run adopt first)")
    adapter = _read_json(adapter_path)
    if not isinstance(adapter, dict):
        raise HarnessError(f"{adapter_path} must be a JSON object")

    prefix = str(getattr(args, "to", "") or "").strip().lower()
    if len(prefix) < 8:
        raise HarnessError(f"--to needs at least 8 hex chars of a files_sha, got {prefix!r}")
    matches = sorted({
        str(v.get("files_sha") or "")
        for v in (adapter.get("versions") or [])
        if isinstance(v, dict) and str(v.get("files_sha") or "").startswith(prefix)
    })
    if not matches:
        raise HarnessError(f"--to {prefix!r} matched no recorded version in {adapter_path}")
    if len(matches) > 1:
        raise HarnessError(
            f"--to {prefix!r} is ambiguous: {len(matches)} versions match {matches}; "
            f"pass more hex chars"
        )
    target = matches[0]

    archive = entry / ".versions" / target
    if not archive.is_dir():
        raise HarnessError(f"archive missing for version {target[:12]}: {archive}")
    actual = _tree_files_sha(archive)
    if actual != target:
        raise HarnessError(
            f"archive for {target[:12]} is tampered (recomputed {actual[:12]} != recorded "
            f"{target[:12]}); refusing rollback, current harness left untouched"
        )

    harness = entry / "harness"
    if not harness.is_dir():
        raise HarnessError(f"current harness tree missing: {harness}")
    old_sha = _tree_files_sha(harness)
    shutil.rmtree(harness)
    shutil.copytree(archive, harness)

    at = _now()
    versions = [v for v in (adapter.get("versions") or []) if isinstance(v, dict)]
    versions.append({"files_sha": target, "at": at, "action": "rollback", "from": old_sha})
    adapter["parent_sha"] = old_sha
    adapter["files_sha"] = target
    adapter["versions"] = versions
    _write_json(adapter_path, adapter)
    print(f"[OK] rolled back {args.task} to {target[:12]} (was {old_sha[:12]})")
    return EXIT_OK


def _rebuild_index(domain_dir: Path, domain: str) -> None:
    rows = [
        f"# Library — {domain}",
        "",
        "每个条目是**本域**先前任务里被采纳的 harness：完整组件树 + 为什么选它。",
        "检索是靠目录结构保证的（本目录只含同域条目），不是靠关键词。",
        "",
    ]
    names = sorted(p.name for p in (domain_dir / "harnesses").iterdir() if p.is_dir()) \
        if (domain_dir / "harnesses").is_dir() else []
    if not names:
        rows.append("_(empty — first task in this domain)_")
    for name in names:
        ed = domain_dir / "harnesses" / name
        cue = ""
        exp = ed / "EXPERIENCE.md"
        if exp.is_file():
            m = re.search(r"^- \*\*cue\*\*:\s*(.+)$", exp.read_text(encoding="utf-8"), re.M)
            cue = m.group(1).strip() if m else ""
        n = sum(1 for p in (ed / "harness").rglob("*") if p.is_file())
        rows += [
            f"## `harnesses/{name}/`",
            f"- harness: `harnesses/{name}/harness/` — {n} files",
            f"- why: `harnesses/{name}/EXPERIENCE.md`",
        ]
        if cue:
            rows.append(f"- cue: {cue}")
        rows.append("")
    (domain_dir / "INDEX.md").write_text("\n".join(rows) + "\n", encoding="utf-8")


def cmd_prune(args) -> int:
    """只保留指定任务及之前的条目——防止未来任务的经验泄漏进当前任务。"""
    run = Path(args.run)
    domain_dir = run / "library" / (re.sub(r"\s*[/\\]\s*", "__", args.domain).strip() or "unknown")
    keep = {t.replace("/", "__") for t in args.keep}
    removed = []
    for d in sorted((domain_dir / "harnesses").glob("*")):
        if d.is_dir() and d.name not in keep:
            shutil.rmtree(d)
            removed.append(d.name)
    _rebuild_index(domain_dir, args.domain)
    print(f"[OK] pruned {len(removed)} entr{'y' if len(removed) == 1 else 'ies'}: {removed}")
    return EXIT_OK


# ─── audit / publish（自我循环接线）────────────────────────────────────────

def _audit_surface(root: Path, surface: dict) -> list[str]:
    failures: list[str] = []
    for key in ("editable", "frozen", "always_on"):
        val = surface.get(key)
        if not isinstance(val, list) or not val:
            failures.append(f"surface.{key} must be a non-empty list")
    for pat in surface.get("frozen", []):
        if not _resolve(root, pat):
            failures.append(f"frozen glob matched no file: {pat!r}")
    cap = int(surface.get("always_on_max", 12000))
    for rel in surface.get("always_on", []):
        p = root / rel
        if not p.is_file():
            failures.append(f"always_on {rel} missing")
            continue
        n = len(p.read_text(encoding="utf-8"))
        if n > cap:
            failures.append(f"always_on {rel} is {n} chars > cap {cap}")
    return failures


def _audit_run(root: Path, run_dir: Path, markers: list[str]) -> dict:
    """单 run 审计：内部一致性 + 经验桥 + （调用方决定）冻结哈希。"""
    out = {"run": run_dir.name, "failures": [], "warnings": [], "adopted": [], "completed": False}
    try:
        run_json = _read_json(run_dir / "run.json")
    except HarnessError as exc:
        out["failures"].append(str(exc))
        return out
    try:
        k = int(run_json.get("k", 0))
    except (TypeError, ValueError):
        k = 0
    if k < 1:
        out["failures"].append(f"run {run_dir.name}: k must be >= 1")
        return out
    try:
        entries = _read_jsonl(run_dir / "ledger.jsonl")
        check_ledger(entries, k)
    except HarnessError as exc:
        out["failures"].append(f"run {run_dir.name}: {exc}")

    sel_path = run_dir / "selection.json"
    out["completed"] = sel_path.is_file()
    if out["completed"]:
        try:
            sel = _read_json(sel_path)
            if sel.get("ratchet_ok") is not True:
                out["failures"].append(
                    f"run {run_dir.name}: selection.ratchet_ok != true — "
                    f"a rejected candidate must not be adopted"
                )
            score = sel.get("score")
            if not isinstance(score, (int, float)) or isinstance(score, bool):
                out["failures"].append(f"run {run_dir.name}: selection.score missing/not numeric")
        except HarnessError as exc:
            out["failures"].append(str(exc))
    else:
        out["warnings"].append(f"run {run_dir.name}: no selection.json yet (in progress)")

    for domain_dir in sorted((run_dir / "library").glob("*")):
        if not domain_dir.is_dir():
            continue
        for entry in sorted((domain_dir / "harnesses").glob("*")):
            if not entry.is_dir():
                continue
            slug = entry.name
            exp = entry / "EXPERIENCE.md"
            if not exp.is_file():
                out["failures"].append(f"run {run_dir.name}: adopted {slug} lacks EXPERIENCE.md")
            else:
                body = exp.read_text(encoding="utf-8")
                for marker in markers:
                    if marker in body:
                        out["failures"].append(
                            f"run {run_dir.name}: adopted {slug} EXPERIENCE.md contains "
                            f"forbidden marker {marker!r}"
                        )
            bridge = entry / "experience.json"
            if not bridge.is_file():
                out["failures"].append(
                    f"run {run_dir.name}: adopted {slug} lacks the self-loop experience.json"
                )
            else:
                try:
                    payload = _read_json(bridge)
                    validate_experience_payload(
                        payload, {"forbidden_markers": markers}
                    )
                except HarnessError as exc:
                    out["failures"].append(f"run {run_dir.name}: adopted {slug}: {exc}")
            out["adopted"].append(slug)
    return out


def cmd_audit(args) -> int:
    """全链条审计：surface → runs（账本/棘轮/经验桥）→ 最新 run 的冻结哈希。

    `--strict` 把报告变成门（失败退出 1）；`--require-run` 要求至少一个已完成 run，
    防止「没有 run 所以永远绿」的结构性空门。
    """
    root = Path(getattr(args, "root", "") or ".").resolve()
    surface_path = Path(
        getattr(args, "surface", "") or root / ".neotrix/harness/neotrix-surface.json"
    )
    surface = load_surface(surface_path)
    surface_failures = _audit_surface(root, surface)
    failures = list(surface_failures)
    warnings: list[str] = []

    runs_rel = (
        getattr(args, "runs_dir", "")
        or surface.get("runs_dir")
        or ".neotrix/harness/runs"
    )
    runs_dir = root / runs_rel
    run_dirs = sorted(p for p in runs_dir.glob("*") if p.is_dir()) if runs_dir.is_dir() else []
    runs = [_audit_run(root, d, surface.get("forbidden_markers", [])) for d in run_dirs]
    for r in runs:
        failures.extend(r["failures"])
        warnings.extend(r["warnings"])

    completed = [r for r in runs if r["completed"]]
    if not completed and getattr(args, "require_run", False):
        failures.append("no completed harness run (selection.json absent) while --require-run")

    frozen_checked = False
    if completed:
        # 与 Rust 侧同口径：只复核最新完成 run 的冻结哈希（历史 run 的失配是 surface 演化）。
        def _selected_at(r: dict) -> str:
            try:
                return str(_read_json(runs_dir / r["run"] / "selection.json").get("selected_at", ""))
            except HarnessError:
                return ""

        latest = max(completed, key=lambda r: (_selected_at(r), r["run"]))
        frozen_path = runs_dir / latest["run"] / "frozen.json"
        try:
            frozen = _read_json(frozen_path)
        except HarnessError as exc:
            failures.append(f"latest run: {exc}")
            frozen = {}
        if not isinstance(frozen, dict) or not frozen:
            failures.append(
                "latest run: frozen.json is empty — verification would be structurally unfailable"
            )
        else:
            frozen_checked = True
            for rel, want in frozen.items():
                p = root / rel
                if not p.is_file():
                    failures.append(f"latest run: frozen file missing: {rel}")
                elif _sha256(p) != want:
                    failures.append(f"latest run: frozen file changed since run: {rel}")

    adopted = sorted({name for r in runs for name in r["adopted"]})
    report = {
        "surface": str(surface_path),
        "root": str(root),
        "surface_ok": not surface_failures,
        "runs": len(runs),
        "completed_runs": len(completed),
        "frozen_checked": frozen_checked,
        "adopted": adopted,
        "warnings": warnings,
        "failures": failures,
    }
    print(json.dumps(report, ensure_ascii=False, indent=2))
    if failures:
        for f in failures:
            print(f"[FAIL] {f}", file=sys.stderr)
        return EXIT_FAIL if getattr(args, "strict", False) else EXIT_OK
    return EXIT_OK


def cmd_publish(args) -> int:
    """把已采纳 harness 的 `experience.json` 送进 KB experience 命名空间。

    走已安装的 `neotrix-experience absorb -`（Rust 单一写入源）——本脚本不复制
    SQLite schema，只做协议搬运。重复 publish 由 absorb 的 session_id 幂等门禁拒绝。
    """
    run = Path(args.run)
    surface = _read_json(run / "surface.json")
    want_domain = getattr(args, "domain", "") or ""
    targets = []
    for path in sorted((run / "library").glob("*/harnesses/*/experience.json")):
        if want_domain and path.parents[2].name != re.sub(r"\s*[/\\]\s*", "__", want_domain).strip():
            continue
        payload = _read_json(path)
        validate_experience_payload(payload, surface)
        targets.append((path, payload))
    if not targets:
        raise HarnessError(
            f"no adopted experience.json under {run / 'library'} — run `adopt` first"
        )

    if getattr(args, "dry_run", False):
        for path, payload in targets:
            print(f"[DRY] {path} -> {payload['domain']} {payload['session_id']}")
        return EXIT_OK

    cli = getattr(args, "experience_cli", "") or shutil.which("neotrix-experience")
    if not cli:
        raise HarnessError(
            "neotrix-experience CLI not found (install it or pass --experience-cli)"
        )
    for path, payload in targets:
        proc = subprocess.run(
            [cli, "absorb", "-"],
            input=json.dumps(payload, ensure_ascii=False),
            text=True,
            capture_output=True,
            check=False,
        )
        if proc.returncode != 0:
            raise HarnessError(
                f"absorb failed for {path}: rc={proc.returncode} "
                f"stdout={proc.stdout.strip()!r} stderr={proc.stderr.strip()!r}"
            )
        out = (proc.stdout or "").strip()
        print(f"[OK] published {path.parent.name} ({payload['domain']}): {out.splitlines()[-1] if out else 'absorbed'}")
    return EXIT_OK


# ─── scan / status ────────────────────────────────────────────────────────

def _scan_repo(surface: dict, root: Path) -> tuple[list[str], int, int]:
    """仓模式：只检查可编辑面命中的文件（不把整个仓库当 harness bundle）。"""
    problems: list[str] = []
    seen: set[str] = set()
    for pat in surface["editable"]:
        hits = _resolve(root, pat)
        if not hits:
            problems.append(f"editable glob matched no file: {pat!r} — a vacuous surface cannot fail")
        for p in hits:
            rel = p.relative_to(root).as_posix()
            if rel in seen:
                continue
            seen.add(rel)
            if _match_any(rel, surface["frozen"]):
                problems.append(f"editable match is also frozen: {rel}")
            if p.suffix.lower() in TEXT_SUFFIXES:
                body = p.read_text(encoding="utf-8", errors="replace")
                for marker in surface.get("forbidden_markers", []):
                    if marker in body:
                        problems.append(f"forbidden marker {marker!r} in {rel}")
    total, ao = _check_always_on(surface, root)
    problems += ao
    return problems, total, len(seen)


def cmd_scan(args) -> int:
    tree = Path(getattr(args, "tree", "") or ".").resolve()
    surface = load_surface(resolve_surface_path(getattr(args, "surface", ""), tree))
    mode = getattr(args, "mode", "bundle")
    if mode == "repo":
        problems, total, n_files = _scan_repo(surface, tree)
        if args.strict:
            problems += _check_skills(surface, tree)
    else:
        problems = _check_tree_files(surface, tree, label="scan")
        total, ao = _check_always_on(surface, tree)
        problems += ao
        n_files = sum(1 for p in tree.rglob("*") if p.is_file())
        if args.strict:
            problems += _check_skills(surface, tree)
    if problems:
        for p in problems:
            print(f"[FAIL] {p}", file=sys.stderr)
        return EXIT_FAIL
    print(json.dumps({
        "status": "PASS",
        "mode": mode,
        "tree": str(tree),
        "surface": surface["name"],
        "always_on_chars": total,
        "always_on_max": surface.get("always_on_max"),
        "editable_files": n_files,
    }, ensure_ascii=False, indent=2))
    return EXIT_OK


def cmd_status(args) -> int:
    run_raw = (getattr(args, "run", "") or "").strip()
    if run_raw:
        run = Path(run_raw)
    else:
        # 2026-10-20：`status` 曾直接读 `args.run`，省略该参数即 AttributeError。
        # 现在回落到「该仓 runs_dir 里最新的一个 run」——没有 run 才是可读的失败。
        root = Path(getattr(args, "root", "") or ".").resolve()
        runs_dir = runs_dir_for(root, getattr(args, "runs_dir", ""))
        candidates = sorted(p for p in runs_dir.glob("*") if p.is_dir()) if runs_dir.is_dir() else []
        if not candidates:
            raise HarnessError(f"no run found under {runs_dir} (pass --run DIR)")
        run = candidates[-1]
    run_json = _read_json(run / "run.json")
    entries = _read_jsonl(run / "ledger.jsonl")
    rollouts = [e for e in entries if e.get("kind") == "rollout"]
    sessions = [e for e in entries if e.get("kind") == "session"]
    sel = _read_json(run / "selection.json") if (run / "selection.json").is_file() else None
    library = sorted(p.name for p in (run / "library").glob("*/harnesses/*"))
    print(json.dumps({
        "task": run_json["task"],
        "domain": run_json["domain"],
        "k": run_json["k"],
        "mode": run_json["mode"],
        "R": len(rollouts),
        "expected_R": expected_rollouts(run_json["k"]),
        "P": len(sessions),
        "expected_P": expected_sessions(run_json["k"]),
        "selection": None if sel is None else {
            "chosen": sel.get("chosen"), "score": sel.get("score"),
            "ratchet_ok": sel.get("ratchet_ok"),
        },
        "library": library,
    }, ensure_ascii=False, indent=2))
    return EXIT_OK


# ─── selftest：每个死夹具都必须被判死 ─────────────────────────────────────

def _selftest() -> int:
    import types

    checks: list[tuple[str, bool, str]] = []

    def expect_dead(name: str, fn) -> None:
        try:
            rc = fn()
        except HarnessError as exc:
            checks.append((name, True, f"rejected: {str(exc).splitlines()[0][:90]}"))
            return
        if rc == EXIT_FAIL:
            checks.append((name, True, "rejected with exit 1"))
            return
        checks.append((name, False, f"NOT rejected (rc={rc}; gate cannot fail)"))

    def expect_live(name: str, fn) -> None:
        try:
            rc = fn()
        except HarnessError as exc:
            checks.append((name, False, f"wrongly rejected: {exc}"))
            return
        checks.append((name, rc == EXIT_OK, f"rc={rc}"))

    # 1) 账本：合法 4k/3k
    good = (
        [{"kind": "rollout", "label": f"base{i}"} for i in range(2)]
        + [{"kind": "rollout", "label": f"cand{i}"} for i in range(4)]
        + [{"kind": "rollout", "label": f"final{i}"} for i in range(2)]
        + [{"kind": "session", "label": f"s{i}"} for i in range(6)]
    )  # k=2 => R=8, P=6
    expect_live("ledger_valid", lambda: EXIT_OK if check_ledger(good, 2) else EXIT_FAIL)

    # 2) 重复标签凑满计数 ⇒ 必须死（先查重复）
    dup = [dict(e) for e in good]
    dup[2]["label"] = "base0"  # 仍是 8 条 rollout，但 base0 出现两次
    expect_dead("ledger_duplicate", lambda: check_ledger(dup, 2))

    # 3) 少一次 session ⇒ 必须死
    expect_dead("ledger_missing_session", lambda: check_ledger(good[:-1], 2))

    # 4) 未知 kind ⇒ 必须死
    expect_dead(
        "ledger_unknown_kind",
        lambda: check_ledger(good + [{"kind": "reflection", "label": "x"}], 2),
    )

    with tempfile.TemporaryDirectory(prefix="nt-harness-selftest-") as td:
        root = Path(td)
        surface = {
            "name": "test",
            "editable": ["AGENTS.md", "skills/*/SKILL.md"],
            "frozen": ["corpus/*.tsv"],
            "always_on": ["AGENTS.md"],
            "always_on_max": 200,
            "forbidden_markers": ["pass_rate"],
            "skill_glob": "skills/*/SKILL.md",
        }
        (root / "corpus").mkdir()
        (root / "corpus" / "c1.tsv").write_text("a\tb\n", encoding="utf-8")
        (root / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (root / "skills" / "alpha").mkdir(parents=True)
        (root / "skills" / "alpha" / "SKILL.md").write_text(
            "---\nname: alpha\ndescription: does a thing\n---\n", encoding="utf-8"
        )

        args = types.SimpleNamespace(
            run=str(root / "run"), task="t1", domain="d1", surface=str(root / "s.json"),
            k=2, mode="agg", baseline=0.5, root=str(root),
        )
        _write_json(root / "s.json", surface)
        expect_live("init_valid", lambda: cmd_init(args))
        for e in good:
            _append_jsonl(root / "run" / "ledger.jsonl", e)
        expect_live("verify_valid", lambda: cmd_verify(types.SimpleNamespace(run=args.run)))

        # 5) 冻结输入被改 ⇒ 必须死
        (root / "corpus" / "c1.tsv").write_text("a\tb\tc\n", encoding="utf-8")
        expect_dead(
            "verify_frozen_changed",
            lambda: cmd_verify(types.SimpleNamespace(run=args.run)),
        )
        (root / "corpus" / "c1.tsv").write_text("a\tb\n", encoding="utf-8")

        # 6) 面外文件进入候选树 ⇒ 必须死
        bad_tree = root / "bad-tree"
        bad_tree.mkdir()
        (bad_tree / "AGENTS.md").write_text("x", encoding="utf-8")
        (bad_tree / "crash.log").write_text("x", encoding="utf-8")
        expect_dead(
            "adopt_off_surface",
            lambda: cmd_adopt(types.SimpleNamespace(
                run=args.run, task="t1", domain="d1", tree=str(bad_tree),
                cue="c", lesson="l", evidence="e", confidence="", why="",
            )),
        )

        # 7) 禁用标记 ⇒ 必须死
        marker_tree = root / "marker-tree"
        marker_tree.mkdir()
        (marker_tree / "AGENTS.md").write_text("pass_rate=0.9", encoding="utf-8")
        expect_dead(
            "adopt_forbidden_marker",
            lambda: cmd_adopt(types.SimpleNamespace(
                run=args.run, task="t1", domain="d1", tree=str(marker_tree),
                cue="c", lesson="l", evidence="e", confidence="", why="",
            )),
        )

        # 8) 经验缺 evidence ⇒ 必须死
        expect_dead(
            "adopt_missing_evidence",
            lambda: cmd_adopt(types.SimpleNamespace(
                run=args.run, task="t1", domain="d1", tree=str(root),
                cue="c", lesson="l", evidence="  ", confidence="", why="",
            )),
        )

        # 8b) 经验正文写入评分结论 ⇒ 必须死（库会被下一个任务读到 = 递答案）
        leak_tree = root / "leak-tree"
        (leak_tree / "skills" / "alpha").mkdir(parents=True)
        (leak_tree / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (leak_tree / "skills" / "alpha" / "SKILL.md").write_text(
            "---\nname: alpha\ndescription: does a thing\n---\n", encoding="utf-8"
        )
        expect_dead(
            "adopt_grader_verdict_in_experience",
            lambda: cmd_adopt(types.SimpleNamespace(
                run=args.run, task="t1", domain="d1", tree=str(leak_tree),
                cue="c", lesson="l", evidence="pass_rate=0.9 on held-out",
                confidence="", why="",
            )),
        )

        # 8c) 候选树缺 always-on 文件 ⇒ 必须死（树必须完整，不是「只带你改的那个文件」）
        partial_tree = root / "partial-tree"
        (partial_tree / "skills" / "alpha").mkdir(parents=True)
        (partial_tree / "skills" / "alpha" / "SKILL.md").write_text(
            "---\nname: alpha\ndescription: does a thing\n---\n", encoding="utf-8"
        )
        expect_dead(
            "adopt_incomplete_tree",
            lambda: cmd_adopt(types.SimpleNamespace(
                run=args.run, task="t1", domain="d1", tree=str(partial_tree),
                cue="c", lesson="l", evidence="e", confidence="", why="",
            )),
        )

        # 9) 选择：丢弃未交付，选最高分
        cand = root / "cand.json"
        _write_json(cand, {"candidates": [
            {"label": "a", "score": 0.99, "delivered": False},
            {"label": "b", "score": 0.80, "delivered": True, "cost_usd": 0.2},
            {"label": "c", "score": 0.80, "delivered": True, "cost_usd": 0.1},
        ]})
        expect_live(
            "select_valid",
            lambda: cmd_select(types.SimpleNamespace(run=args.run, candidates=str(cand), baseline=None)),
        )
        sel = _read_json(root / "run" / "selection.json")
        checks.append(("select_dropped_non_delivered", sel["chosen"] == "c" and len(sel["dropped"]) == 1,
                       f"chosen={sel['chosen']} dropped={sel['dropped']}"))

        # 10) 棘轮：低于 baseline ⇒ 必须死
        _write_json(cand, {"candidates": [{"label": "z", "score": 0.1, "delivered": True}]})
        expect_dead(
            "select_ratchet",
            lambda: cmd_select(types.SimpleNamespace(run=args.run, candidates=str(cand), baseline=0.5)),
        )

        # 11) always-on 超帽 ⇒ 必须死（干净树，隔离变量）
        cap_tree = root / "cap-tree"
        (cap_tree / "skills" / "alpha").mkdir(parents=True)
        (cap_tree / "AGENTS.md").write_text("Use skill `alpha`.\n" + "x" * 500, encoding="utf-8")
        (cap_tree / "skills" / "alpha" / "SKILL.md").write_text(
            "---\nname: alpha\ndescription: does a thing\n---\n", encoding="utf-8"
        )
        expect_dead(
            "scan_cap",
            lambda: cmd_scan(types.SimpleNamespace(tree=str(cap_tree), surface=str(root / "s.json"), strict=False)),
        )

        # 12) skill 缺 description ⇒ strict 必须死（干净树，隔离变量）
        skill_tree = root / "skill-tree"
        (skill_tree / "skills" / "alpha").mkdir(parents=True)
        (skill_tree / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (skill_tree / "skills" / "alpha" / "SKILL.md").write_text("---\nname: alpha\n---\n", encoding="utf-8")
        expect_dead(
            "scan_skill_no_description",
            lambda: cmd_scan(types.SimpleNamespace(tree=str(skill_tree), surface=str(root / "s.json"), strict=True)),
        )

        # 12b) 带引号的合法 name ⇒ 必须活（本仓 14/70 个 skill 就是这种写法）
        quoted_tree = root / "quoted-tree"
        (quoted_tree / "skills" / "alpha").mkdir(parents=True)
        (quoted_tree / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (quoted_tree / "skills" / "alpha" / "SKILL.md").write_text(
            '---\nname: "alpha"\ndescription: does a thing\n---\n', encoding="utf-8"
        )
        expect_live(
            "scan_skill_quoted_name",
            lambda: cmd_scan(types.SimpleNamespace(tree=str(quoted_tree), surface=str(root / "s.json"), strict=True)),
        )

        # 12c) name 与目录不符 ⇒ 必须死（证明上一条不是「怎么都放过」）
        mismatch_tree = root / "mismatch-tree"
        (mismatch_tree / "skills" / "alpha").mkdir(parents=True)
        (mismatch_tree / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (mismatch_tree / "skills" / "alpha" / "SKILL.md").write_text(
            '---\nname: "beta"\ndescription: does a thing\n---\n', encoding="utf-8"
        )
        expect_dead(
            "scan_skill_name_mismatch",
            lambda: cmd_scan(types.SimpleNamespace(tree=str(mismatch_tree), surface=str(root / "s.json"), strict=True)),
        )

        # 13) 正常 adopt + INDEX 含完整树与 cue（干净树）
        clean = root / "clean-tree"
        (clean / "skills" / "alpha").mkdir(parents=True)
        (clean / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (clean / "skills" / "alpha" / "SKILL.md").write_text(
            "---\nname: alpha\ndescription: does a thing\n---\n", encoding="utf-8"
        )
        expect_live(
            "adopt_valid",
            lambda: cmd_adopt(types.SimpleNamespace(
                run=args.run, task="t1", domain="d1", tree=str(clean),
                cue="frozen corpus", lesson="pin inputs", evidence="sha256 verified",
                confidence="high", why="held-out win",
            )),
        )
        idx = root / "run" / "library" / "d1" / "INDEX.md"
        checks.append(("index_built", idx.is_file() and "frozen corpus" in idx.read_text(encoding="utf-8"),
                       f"index={idx}"))

        bridge = root / "run" / "library" / "d1" / "harnesses" / "t1" / "experience.json"
        bridge_payload = _read_json(bridge) if bridge.is_file() else {}
        checks.append((
            "adopt_writes_experience_bridge",
            bridge_payload.get("schema") == EXPERIENCE_SCHEMA
            and bridge_payload.get("domain") == "NT-META"
            and bool(bridge_payload.get("entries")),
            f"bridge={bridge} domain={bridge_payload.get('domain')}",
        ))
        checks.append((
            "experience_domain_mapping",
            resolve_experience_domain("security-audit") == "NT-SHIELD"
            and resolve_experience_domain("NT-CORE") == "NT-CORE"
            and resolve_experience_domain("agent-instructions") == "NT-META"
            and resolve_experience_domain("unknown-domain") == "NT-META",
            "security-audit->NT-SHIELD, NT-CORE->NT-CORE, agent-instructions->NT-META, unknown->NT-META",
        ))

        # 15) 全链条 audit：合法 run 活；冻结篡改/棘轮拒绝/泄漏标记/缺经验桥必须死。
        aroot = root / "audit-root"
        (aroot / ".neotrix" / "harness").mkdir(parents=True)
        (aroot / "AGENTS.md").write_text("Use skill `alpha`.\n", encoding="utf-8")
        (aroot / "eval.tsv").write_text("q\ta\n", encoding="utf-8")
        _write_json(aroot / ".neotrix" / "harness" / "neotrix-surface.json", {
            "name": "audit-fixture",
            "editable": ["AGENTS.md"],
            "frozen": ["eval.tsv"],
            "always_on": ["AGENTS.md"],
            "always_on_max": 200,
            "forbidden_markers": ["pass_rate"],
            "runs_dir": ".neotrix/harness/runs",
        })
        arun = aroot / ".neotrix" / "harness" / "runs" / "r1"
        entry = arun / "library" / "NT-META" / "harnesses" / "task-a"
        entry.mkdir(parents=True)
        _write_json(arun / "surface.json", _read_json(
            aroot / ".neotrix" / "harness" / "neotrix-surface.json"
        ))
        _write_json(arun / "run.json", {"task": "task-a", "domain": "d1", "k": 1, "mode": "agg"})
        for i in range(4):
            _append_jsonl(arun / "ledger.jsonl", {"kind": "rollout", "label": f"r{i}"})
        for i in range(3):
            _append_jsonl(arun / "ledger.jsonl", {"kind": "session", "label": f"s{i}"})
        _write_json(arun / "frozen.json", {"eval.tsv": _sha256(aroot / "eval.tsv")})
        _write_json(arun / "selection.json", {
            "chosen": "c", "score": 0.9, "baseline": 0.8,
            "ratchet_ok": True, "selected_at": "2026-10-20T00:00:00Z",
        })
        (entry / "EXPERIENCE.md").write_text("- cue: audit fixture\n", encoding="utf-8")
        _write_json(entry / "experience.json", build_experience_payload(
            arun, "task-a", "d1", "audit fixture", "pin frozen inputs", "sha256",
        ))
        audit_args = types.SimpleNamespace(
            cmd="audit", root=str(aroot), surface="", runs_dir="", strict=True, require_run=True,
        )
        expect_live("audit_valid", lambda: cmd_audit(audit_args))

        (aroot / "eval.tsv").write_text("q\ta\tb\n", encoding="utf-8")
        expect_dead("audit_frozen_changed", lambda: cmd_audit(audit_args))
        (aroot / "eval.tsv").write_text("q\ta\n", encoding="utf-8")

        sel_ok = {"chosen": "c", "score": 0.9, "baseline": 0.8,
                  "ratchet_ok": False, "selected_at": "2026-10-20T00:00:00Z"}
        _write_json(arun / "selection.json", sel_ok)
        expect_dead("audit_ratchet_rejected", lambda: cmd_audit(audit_args))
        sel_ok["ratchet_ok"] = True
        _write_json(arun / "selection.json", sel_ok)

        (entry / "EXPERIENCE.md").write_text("pass_rate=1.0\n", encoding="utf-8")
        expect_dead("audit_library_marker", lambda: cmd_audit(audit_args))
        (entry / "EXPERIENCE.md").write_text("- cue: audit fixture\n", encoding="utf-8")

        (entry / "experience.json").unlink()
        expect_dead("audit_missing_experience_bridge", lambda: cmd_audit(audit_args))
        _write_json(entry / "experience.json", build_experience_payload(
            arun, "task-a", "d1", "audit fixture", "pin frozen inputs", "sha256",
        ))

        expect_live("publish_dry_run", lambda: cmd_publish(types.SimpleNamespace(
            run=str(arun), domain="", experience_cli="", dry_run=True,
        )))

        # 16) scan/status 的缺参回落（2026-10-20 实测：空 --surface 曾把 '.' 当文件读
        # 抛 IsADirectoryError；省略 --run 曾 AttributeError —— 都是崩溃，不是门）
        expect_live("scan_repo_default_surface", lambda: cmd_scan(types.SimpleNamespace(
            cmd="scan", tree=str(aroot), surface="", mode="repo", strict=True,
        )))
        expect_live("status_discovers_latest_run", lambda: cmd_status(types.SimpleNamespace(
            cmd="status", run="", root=str(aroot), runs_dir="",
        )))
        bare = aroot / "bare-tree"
        bare.mkdir()
        expect_dead("scan_surface_missing", lambda: cmd_scan(types.SimpleNamespace(
            cmd="scan", tree=str(bare), surface="", mode="repo", strict=True,
        )))
        expect_dead("scan_surface_is_dir", lambda: cmd_scan(types.SimpleNamespace(
            cmd="scan", tree=str(aroot), surface=str(aroot), mode="repo", strict=True,
        )))

        shutil.rmtree(arun)
        expect_dead("audit_require_run", lambda: cmd_audit(audit_args))
        expect_dead("status_no_run", lambda: cmd_status(types.SimpleNamespace(
            cmd="status", run="", root=str(bare), runs_dir="",
        )))

        # 14) 空冻结集 ⇒ init 必须死（否则门不可能失败）
        surface_bad = dict(surface)
        surface_bad["frozen"] = ["nope/*.tsv"]
        _write_json(root / "s-bad.json", surface_bad)
        expect_dead(
            "init_empty_frozen",
            lambda: cmd_init(types.SimpleNamespace(
                run=str(root / "run2"), task="t", domain="d", surface=str(root / "s-bad.json"),
                k=1, mode="agg", baseline=None, root=str(root),
            )),
        )

        # 17) adapter.json 版本清单 + 回滚：活态 / 不变量 / 篡改死态
        rb_run = root / "run-rb"
        expect_live("rollback_init", lambda: cmd_init(types.SimpleNamespace(
            run=str(rb_run), task="rb", domain="rb-dom", surface=str(root / "s.json"),
            k=2, mode="agg", baseline=None, root=str(root),
        )))
        for e in good:
            _append_jsonl(rb_run / "ledger.jsonl", e)
        expect_live("rollback_verify_before", lambda: cmd_verify(types.SimpleNamespace(run=str(rb_run))))

        rb_tree = root / "rb-tree"
        (rb_tree / "skills" / "alpha").mkdir(parents=True, exist_ok=True)
        (rb_tree / "AGENTS.md").write_text("Use skill `alpha`.\nv1\n", encoding="utf-8")
        (rb_tree / "skills" / "alpha" / "SKILL.md").write_text(
            "---\nname: alpha\ndescription: does a thing\n---\n", encoding="utf-8"
        )

        def rb_adopt_args():
            return types.SimpleNamespace(
                run=str(rb_run), task="rb", domain="rb-dom", tree=str(rb_tree),
                cue="frozen corpus", lesson="pin inputs", evidence="sha256 verified",
                confidence="", why="",
            )

        expect_live("adopt_v1", lambda: cmd_adopt(rb_adopt_args()))
        rb_entry = rb_run / "library" / "rb-dom" / "harnesses" / "rb"
        adapter_v1 = _read_json(rb_entry / "adapter.json") if (rb_entry / "adapter.json").is_file() else {}
        v1_sha = str(adapter_v1.get("files_sha") or "")
        checks.append((
            "adapter_first_parent_null",
            len(v1_sha) == 64 and adapter_v1.get("parent_sha") is None,
            f"files_sha={v1_sha[:12]} parent_sha={adapter_v1.get('parent_sha')}",
        ))
        checks.append((
            "adapter_archive_written",
            bool(v1_sha) and (rb_entry / ".versions" / v1_sha / "AGENTS.md").is_file(),
            f"archive={rb_entry / '.versions' / v1_sha}",
        ))

        (rb_tree / "AGENTS.md").write_text("Use skill `alpha`.\nv2\n", encoding="utf-8")
        expect_live("adopt_v2", lambda: cmd_adopt(rb_adopt_args()))
        adapter_v2 = _read_json(rb_entry / "adapter.json")
        v2_sha = str(adapter_v2.get("files_sha") or "")
        checks.append((
            "adapter_parent_links_previous",
            bool(v2_sha) and v2_sha != v1_sha and adapter_v2.get("parent_sha") == v1_sha,
            f"parent={str(adapter_v2.get('parent_sha'))[:12]} v1={v1_sha[:12]} v2={v2_sha[:12]}",
        ))
        checks.append((
            "adapter_frozen_sha_stable",
            bool(adapter_v1.get("frozen_sha"))
            and adapter_v1.get("frozen_sha") == adapter_v2.get("frozen_sha"),
            f"v1={str(adapter_v1.get('frozen_sha'))[:12]} "
            f"v2={str(adapter_v2.get('frozen_sha'))[:12]}",
        ))

        rb_prefix = v1_sha[:8]
        if v2_sha.startswith(rb_prefix):
            rb_prefix = v1_sha[:12]
        expect_live("rollback_to_v1_prefix", lambda: cmd_rollback(types.SimpleNamespace(
            run=str(rb_run), task="rb", domain="rb-dom", to=rb_prefix,
        )))
        restored = _tree_files_sha(rb_entry / "harness")
        checks.append((
            "rollback_restores_target_sha",
            restored == v1_sha,
            f"tree={restored[:12]} want={v1_sha[:12]}",
        ))
        adapter_rb = _read_json(rb_entry / "adapter.json")
        rb_versions = adapter_rb.get("versions") or [{}]
        last = rb_versions[-1]
        checks.append((
            "rollback_history_appended",
            last.get("action") == "rollback" and last.get("files_sha") == v1_sha
            and last.get("from") == v2_sha and adapter_rb.get("parent_sha") == v2_sha,
            f"last={last} parent_sha={str(adapter_rb.get('parent_sha'))[:12]}",
        ))
        checks.append((
            "rollback_verify_green",
            cmd_verify(types.SimpleNamespace(run=str(rb_run))) == EXIT_OK,
            "cmd_verify after rollback",
        ))

        expect_dead("rollback_unknown_prefix", lambda: cmd_rollback(types.SimpleNamespace(
            run=str(rb_run), task="rb", domain="rb-dom", to="0" * 8,
        )))
        expect_dead("rollback_short_prefix", lambda: cmd_rollback(types.SimpleNamespace(
            run=str(rb_run), task="rb", domain="rb-dom", to=v1_sha[:6],
        )))

        amb_adapter = _read_json(rb_entry / "adapter.json")
        amb_adapter["versions"] = list(amb_adapter.get("versions") or []) + [
            {"files_sha": "f" * 64, "at": _now(), "action": "adopt"},
            {"files_sha": "f" * 8 + "e" * 56, "at": _now(), "action": "adopt"},
        ]
        _write_json(rb_entry / "adapter.json", amb_adapter)
        expect_dead("rollback_ambiguous_prefix", lambda: cmd_rollback(types.SimpleNamespace(
            run=str(rb_run), task="rb", domain="rb-dom", to="f" * 8,
        )))
        _write_json(rb_entry / "adapter.json", adapter_rb)

        rb_archive_v2 = rb_entry / ".versions" / v2_sha
        rb_tamper = sorted(
            (p for p in rb_archive_v2.rglob("*") if p.is_file()),
            key=lambda p: p.relative_to(rb_archive_v2).as_posix(),
        )[0]
        raw = rb_tamper.read_bytes()
        rb_tamper.write_bytes(b"X" + raw[1:])
        before_tamper = _tree_files_sha(rb_entry / "harness")
        expect_dead("rollback_tampered_archive", lambda: cmd_rollback(types.SimpleNamespace(
            run=str(rb_run), task="rb", domain="rb-dom", to=v2_sha,
        )))
        after_tamper = _tree_files_sha(rb_entry / "harness")
        checks.append((
            "rollback_tamper_leaves_tree_intact",
            before_tamper == after_tamper == v1_sha,
            f"before={before_tamper[:12]} after={after_tamper[:12]} want={v1_sha[:12]}",
        ))

    dead = [c for c in checks if not c[1]]
    for name, ok, detail in checks:
        print(f"[{'PASS' if ok else 'FAIL'}] {name}: {detail}")
    print(f"\nselftest: {len(checks) - len(dead)}/{len(checks)} passed")
    return EXIT_OK if not dead else EXIT_FAIL


# ─── CLI ──────────────────────────────────────────────────────────────────

def print_usage() -> None:
    print(__doc__.strip().split("退出码")[0].strip())


def _parse(argv: list[str]):
    if not argv or argv[0] in ("-h", "--help", "help"):
        return None, None
    cmd = argv[0]
    args = {"cmd": cmd}
    i = 1
    while i < len(argv):
        tok = argv[i]
        if tok == "--cached":
            args["cached"] = True
            i += 1
            continue
        if tok == "--strict":
            args["strict"] = True
            i += 1
            continue
        if tok == "--dry-run":
            args["dry_run"] = True
            i += 1
            continue
        if tok == "--require-run":
            args["require_run"] = True
            i += 1
            continue
        if tok.startswith("--"):
            key = tok[2:].replace("-", "_")
            if i + 1 >= len(argv):
                print(f"[FAIL] {tok} needs a value", file=sys.stderr)
                return None, "usage"
            val = argv[i + 1]
            if key == "keep":
                args.setdefault("keep", []).append(val)
            else:
                args[key] = val
            i += 2
            continue
        print(f"[FAIL] unexpected argument: {tok}", file=sys.stderr)
        return None, "usage"
    return args, None


def _ns(d: dict):
    import types

    defaults = {
        "k": 1, "mode": "agg", "baseline": None, "root": "", "usd": 0,
        "cached": False, "attempts": 1, "confidence": "", "why": "", "strict": False,
        "experience_domain": "", "cycle": "", "experience_cli": "", "dry_run": False,
        "require_run": False, "runs_dir": "", "surface": "", "domain": "",
        "run": "", "tree": ".", "to": "",
    }
    merged = dict(defaults)
    merged.update(d)
    if merged.get("baseline") is not None:
        merged["baseline"] = float(merged["baseline"])
    if merged.get("k") is not None:
        merged["k"] = int(merged["k"])
    return types.SimpleNamespace(**merged)


def main(argv: list[str]) -> int:
    if argv and argv[0] == "--selftest":
        return _selftest()
    parsed, err = _parse(argv)
    if err == "usage":
        print_usage()
        return EXIT_USAGE
    if parsed is None:
        print_usage()
        return EXIT_OK
    args = _ns(parsed)
    # 需要 `--run` 的命令缺参时给出可读的用法错 —— 省略后 `Path("") == Path(".")`
    # 会去读当前目录，报出来的错与真实原因无关（2026-10-20 实测）。
    if args.cmd in REQUIRE_RUN and not (args.run or "").strip():
        print(f"[FAIL] {args.cmd} needs --run DIR", file=sys.stderr)
        print_usage()
        return EXIT_USAGE
    try:
        return {
            "init": cmd_init,
            "record": cmd_record,
            "verify": cmd_verify,
            "select": cmd_select,
            "adopt": cmd_adopt,
            "rollback": cmd_rollback,
            "prune": cmd_prune,
            "audit": cmd_audit,
            "publish": cmd_publish,
            "scan": cmd_scan,
            "status": cmd_status,
        }[args.cmd](args)
    except KeyError:
        print(f"[FAIL] unknown command: {args.cmd}", file=sys.stderr)
        print_usage()
        return EXIT_USAGE
    except HarnessError as exc:
        print(f"[FAIL] {exc}", file=sys.stderr)
        return EXIT_FAIL


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
