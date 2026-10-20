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
  nt_harness.py adopt   --run DIR --task ID --domain NAME --tree DIR --cue S --lesson S --evidence S [--confidence S]
  nt_harness.py prune   --run DIR --domain NAME --keep TASK [--keep TASK ...]
  nt_harness.py scan    --tree DIR --surface FILE [--strict]
  nt_harness.py status  --run DIR
  nt_harness.py --selftest
  nt_harness.py --help

退出码：0 通过 / 1 违规 / 2 用法错。
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

EXIT_OK, EXIT_FAIL, EXIT_USAGE = 0, 1, 2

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
    surface_path = Path(args.surface)
    surface = load_surface(surface_path)
    root = Path(args.root or ".").resolve()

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
    if entry.exists():
        shutil.rmtree(entry)
    (entry / "harness").parent.mkdir(parents=True, exist_ok=True)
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

    _rebuild_index(run / "library" / domain_dir, args.domain)
    print(f"[OK] adopted {args.task} -> {entry}")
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
    surface = load_surface(Path(args.surface))
    tree = Path(args.tree)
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
    run = Path(args.run)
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
        "k": 1, "mode": "agg", "baseline": None, "root": None, "usd": 0,
        "cached": False, "attempts": 1, "confidence": "", "why": "", "strict": False,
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
    try:
        return {
            "init": cmd_init,
            "record": cmd_record,
            "verify": cmd_verify,
            "select": cmd_select,
            "adopt": cmd_adopt,
            "prune": cmd_prune,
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
