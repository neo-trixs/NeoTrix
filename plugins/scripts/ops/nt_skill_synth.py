#!/usr/bin/env python3
"""nt_skill_synth — 代码 → Skill（三件套门对齐）.

吸收 Code2Skill 思想：技能必须 grounded 在真实调用点上，
自带离线校验，不许 hallucinate 接口。输出：

  SKILL.md（name/description/origin/source_session/triggers/condition + 工作流）
  + index-entry.json 条目（含 origin/source/generated_at）
  + gate 自检（对齐 Rust gate_skill：triggers 非空 + exclusions 非空
    + output_contract 非空）

lifecycle 子命令管理技能生命周期（纯本地、无网络、确定性）：触发词完全
相同的 generated 技能合并成一条；30 天未加载的 generated 技能退休。
manual / installed 是受保护来源，永不合并、永不退休。

用法:
  python3 plugins/scripts/ops/nt_skill_synth.py --src plugins/scripts/ops/nt_locate.py --out skills/gen/
  python3 plugins/scripts/ops/nt_skill_synth.py lifecycle --ledger /tmp/skills.json --now 2026-10-28T00:00:00Z --json
  python3 plugins/scripts/ops/nt_skill_synth.py --selftest
"""
import argparse
import ast
import json
import os
import re
import sys
import tempfile
from datetime import datetime, timedelta, timezone

CAP = 12
STALE_DAYS = 30


def split_ident(name):
    parts = re.split(r"_+|(?<=[a-z0-9])(?=[A-Z])", name)
    return [p.lower() for p in parts if len(p) >= 3]


def analyze_py(path):
    tree = ast.parse(open(path, encoding="utf-8").read())
    doc = (ast.get_docstring(tree) or "").strip().splitlines()
    desc = doc[0] if doc else os.path.basename(path)
    fns = []
    for node in ast.walk(tree):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and not node.name.startswith("_"):
            d = (ast.get_docstring(node) or "").strip().splitlines()
            fns.append({"name": node.name, "doc": d[0] if d else "",
                        "args": [a.arg for a in node.args.args if a.arg not in ("self", "cls")]})
    return desc, fns


def analyze_rs(path):
    text = open(path, encoding="utf-8", errors="ignore").read()
    m = re.search(r"//!\s*(.+)", text)
    desc = m.group(1).strip() if m else os.path.basename(path)
    fns = [{"name": n, "doc": "", "args": []}
           for n in re.findall(r"pub\s+(?:async\s+)?fn\s+([a-z_][a-z0-9_]*)", text)]
    seen, uniq = set(), []
    for f in fns:
        if f["name"] not in seen:
            seen.add(f["name"])
            uniq.append(f)
    return desc, uniq[:20]


def utc_now():
    return datetime.now(timezone.utc)


def iso_utc(dt):
    return dt.astimezone(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def parse_iso(value):
    """解析 ISO8601 到带 UTC 时区的 datetime；空值返回 None，非法值抛 ValueError。"""
    if not value:
        return None
    if isinstance(value, datetime):
        return value if value.tzinfo else value.replace(tzinfo=timezone.utc)
    text = str(value).strip()
    if text.endswith("Z"):
        text = text[:-1] + "+00:00"
    dt = datetime.fromisoformat(text)
    return dt if dt.tzinfo else dt.replace(tzinfo=timezone.utc)


def synthesize(src, skill_name="", source_session=""):
    ext = os.path.splitext(src)[1]
    if ext == ".py":
        desc, fns = analyze_py(src)
    elif ext == ".rs":
        desc, fns = analyze_rs(src)
    else:
        raise SystemExit(f"unsupported: {ext} (only .py/.rs)")
    base = skill_name or re.sub(r"[^a-z0-9]+", "-", os.path.splitext(os.path.basename(src))[0]).strip("-")
    toks = []
    for f in fns:
        toks += split_ident(f["name"])
    freq = {}
    for t in toks:
        freq[t] = freq.get(t, 0) + 1
    triggers = sorted(freq, key=lambda t: -freq[t])[:8]
    func_list = "\n".join(f"- `{f['name']}({', '.join(f['args'])})`"
                          + (f" — {f['doc']}" if f["doc"] else "") for f in fns[:CAP])
    md = f"""---
name: {base}
description: {desc[:120]}
origin: generated
source_session: {source_session}
triggers: {', '.join(triggers)}
condition: task:auto
---

# {base} — 代码 grounded 技能（nt_skill_synth 生成）

> 源：`{src}`。能力以真实函数为准，禁止脑补不存在的接口。

## 真实调用点

{func_list or '(未发现公开函数)'}

## 工作流

1. 用触发词命中本技能后，先读源文件确认接口仍在
2. 按函数签名调用，不编造参数
3. 跑离线自检（--selftest / 单测）再交付

## exclusions（本技能不碰）

- 不修改源文件本身（只读定位与调用）
- 不绕过调用方的门控与审计

## output_contract（输出长什么样）

- 调用结果原文 + 文件:行证据；失败时返回错误原文，不编造成功

## 离线校验

- [ ] 源文件存在且可解析
- [ ] triggers 非空（gate_skill 三段式之一）
- [ ] exclusions 非空（本技能不碰的列明）
- [ ] output_contract 非空（输出长什么样）
"""
    entry = {"description": desc[:120],
             "tags": ["synth", "grounded"],
             "triggers": triggers,
             "dependencies": [],
             "origin": "generated",
             "source": src,
             "generated_at": iso_utc(utc_now())}
    return base, md, entry


def gate(md):
    """对齐 Rust gate_skill：triggers + exclusions + output_contract 三段式。"""
    m = re.match(r"^---\n(.*?)\n---\n", md, re.S)
    fm = m.group(1) if m else ""
    has_trig = bool(re.search(r"^triggers:\s*\S", fm, re.M))
    has_excl = "exclusions" in md.lower()
    has_contract = "output_contract" in md.lower() or "output contract" in md.lower()
    missing = []
    if not has_trig:
        missing.append("triggers")
    if not has_excl:
        missing.append("exclusions(模板待填)")
    if not has_contract:
        missing.append("output_contract(模板待填)")
    return missing


# ---------- lifecycle ----------

ORIGINS = ("generated", "manual", "installed")
ORIGINS = ("generated", "manual", "installed")
ACTION_MERGE = "merge"
ACTION_RETIRE = "retire"


def norm_triggers(value):
    """触发词统一成去重后的小写排序列表，保证「同一集合」判定与顺序无关。"""
    if isinstance(value, str):
        items = value.split(",")
    elif isinstance(value, (list, tuple)):
        items = list(value)
    else:
        items = []
    out = []
    for item in items:
        text = str(item).strip().lower()
        if text and text not in out:
            out.append(text)
    return sorted(out)


def new_skill(spec):
    """把台账里的一条技能记录补全成固定字段，缺省值保守：无来源视为 manual。"""
    spec = spec if isinstance(spec, dict) else {}
    origin = str(spec.get("origin") or "manual")
    return {
        "origin": origin,
        "load_count": int(spec.get("load_count") or 0),
        "last_loaded_at": spec.get("last_loaded_at") or "",
        "created_at": spec.get("created_at") or "",
        "triggers": norm_triggers(spec.get("triggers")),
        "merged_from": list(spec.get("merged_from") or []),
        "retired": bool(spec.get("retired")),
        "retired_reason": spec.get("retired_reason") or "",
    }


def load_ledger(path):
    """读台账；文件不存在视为空台账。未知顶层字段原样保留。"""
    raw = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            text = f.read().strip()
        if text:
            raw = json.loads(text)
    if not isinstance(raw, dict):
        raise ValueError(f"ledger root must be a JSON object: {path}")
    skills_raw = raw.get("skills") or {}
    if not isinstance(skills_raw, dict):
        raise ValueError(f"ledger.skills must be an object: {path}")
    actions = raw.get("actions") or []
    if not isinstance(actions, list):
        raise ValueError(f"ledger.actions must be a list: {path}")
    ledger = dict(raw)
    ledger["version"] = raw.get("version") or 1
    ledger["skills"] = {name: new_skill(spec) for name, spec in skills_raw.items()}
    ledger["actions"] = actions
    return ledger


def atomic_write_json(path, data):
    """同目录临时文件 + os.replace，避免留下半截台账。"""
    directory = os.path.dirname(os.path.abspath(path))
    os.makedirs(directory, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=directory, prefix=".nt_skill_ledger.", suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
            f.write("\n")
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, path)
    except BaseException:
        if os.path.exists(tmp):
            os.unlink(tmp)
        raise


def ledger_ts(value):
    """台账时间戳解析；坏数据按「无时间」处理，不伪造时间。"""
    try:
        return parse_iso(value)
    except (ValueError, TypeError):
        return None


def sort_ts(skill, field):
    ts = ledger_ts(skill.get(field))
    return ts.timestamp() if ts else float("-inf")


def apply_lifecycle(skills, now):
    """就地更新 skills，返回动作摘要。顺序固定：先 merge 后 retire。"""
    actions = []
    at = iso_utc(now)
    groups = {}
    for name, skill in skills.items():
        if skill["origin"] != "generated" or skill["retired"]:
            continue
        key = tuple(skill["triggers"])
        if not key:
            continue
        groups.setdefault(key, []).append((name, skill))

    merged = 0
    for key in sorted(groups):
        members = groups[key]
        if len(members) < 2:
            continue
        ordered = sorted(members, key=lambda item: (-item[1]["load_count"],
                                                    -sort_ts(item[1], "last_loaded_at"),
                                                    item[0]))
        keeper_name, keeper = ordered[0]
        losers = ordered[1:]
        loser_names = [name for name, _ in losers]
        for name, skill in losers:
            skill["retired"] = True
            skill["retired_reason"] = "merged"
        for name in loser_names:
            if name not in keeper["merged_from"]:
                keeper["merged_from"].append(name)
        merged += len(losers)
        actions.append({"at": at, "skill": keeper_name, "action": ACTION_MERGE,
                        "reason": "duplicate_triggers", "merged_from": loser_names})

    cutoff = now - timedelta(days=STALE_DAYS)
    retired_stale = 0
    for name in sorted(skills):
        skill = skills[name]
        if skill["origin"] != "generated" or skill["retired"]:
            continue
        ref = ledger_ts(skill["last_loaded_at"]) or ledger_ts(skill["created_at"])
        if ref is not None and ref < cutoff:
            skill["retired"] = True
            skill["retired_reason"] = "stale"
            retired_stale += 1
            actions.append({"at": at, "skill": name, "action": ACTION_RETIRE,
                            "reason": "stale", "merged_from": []})

    protected = sum(1 for skill in skills.values() if skill["origin"] != "generated")
    return {"merged": merged, "retired_stale": retired_stale,
            "protected": protected, "actions": actions}


def process_ledger(ledger_path, now):
    ledger = load_ledger(ledger_path)
    summary = apply_lifecycle(ledger["skills"], now)
    ledger["actions"].extend(summary["actions"])
    atomic_write_json(ledger_path, ledger)
    return summary


def run_lifecycle(args):
    try:
        now = parse_iso(args.now) if args.now else utc_now()
    except ValueError:
        print(f"bad --now: {args.now} (expected ISO8601, e.g. 2026-10-28T00:00:00Z)",
              file=sys.stderr, flush=True)
        return 2
    try:
        summary = process_ledger(args.ledger, now)
    except (OSError, ValueError) as exc:
        print(f"lifecycle failed: {type(exc).__name__}: {exc}", file=sys.stderr, flush=True)
        return 1
    if args.as_json:
        print(json.dumps(summary, ensure_ascii=False), flush=True)
    else:
        print(f"lifecycle: merged={summary['merged']} retired_stale={summary['retired_stale']} "
              f"protected={summary['protected']} actions={len(summary['actions'])} "
              f"-> {args.ledger}", flush=True)
        for action in summary["actions"]:
            extra = ",".join(action["merged_from"])
            print(f"  {action['action']:<6} {action['skill']}"
                  + (f" <- {extra}" if extra else ""), flush=True)
    return 0


# ---------- selftest ----------

def repo_path(rel):
    # __file__ = <repo>/plugins/scripts/ops/nt_skill_synth.py ⇒ 上跳 4 层到仓库根
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(os.path.dirname(os.path.dirname(here)))
    return os.path.join(root, rel)


def selftest_spec(origin, load_count=0, last_loaded_at="", created_at="", triggers=None):
    return {"origin": origin, "load_count": load_count,
            "last_loaded_at": last_loaded_at, "created_at": created_at,
            "triggers": list(triggers or []), "merged_from": [],
            "retired": False, "retired_reason": ""}


def selftest_write(path, skills):
    atomic_write_json(path, {"version": 1, "skills": skills, "actions": []})


def selftest_read(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def selftest_now():
    return parse_iso("2026-10-28T00:00:00Z")


def days_before(now, days):
    return iso_utc(now - timedelta(days=days))


def case_merge():
    now = selftest_now()
    recent = days_before(now, 1)
    trig = ["alpha", "beta"]
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "ledger.json")
        selftest_write(path, {
            "gen-hot": selftest_spec("generated", 9, recent, recent, trig),
            "gen-mid": selftest_spec("generated", 4, recent, recent, trig),
            "gen-cold": selftest_spec("generated", 1, recent, recent, trig),
        })
        summary = process_ledger(path, now)
        ledger = selftest_read(path)
        skills = ledger["skills"]
        assert summary["merged"] == 2, summary
        assert skills["gen-hot"]["retired"] is False, skills["gen-hot"]
        assert len(skills["gen-hot"]["merged_from"]) == 2, skills["gen-hot"]["merged_from"]
        assert skills["gen-hot"]["merged_from"] == ["gen-mid", "gen-cold"], skills["gen-hot"]["merged_from"]
        for name in ("gen-mid", "gen-cold"):
            assert skills[name]["retired"] is True, skills[name]
            assert skills[name]["retired_reason"] == "merged", skills[name]


def case_stale():
    now = selftest_now()
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "ledger.json")
        selftest_write(path, {
            "gen-old": selftest_spec("generated", 1, days_before(now, 40), days_before(now, 90), ["old"]),
            "gen-new": selftest_spec("generated", 1, days_before(now, 5), days_before(now, 90), ["new"]),
        })
        summary = process_ledger(path, now)
        skills = selftest_read(path)["skills"]
        assert summary["retired_stale"] == 1, summary
        assert skills["gen-old"]["retired"] is True, skills["gen-old"]
        assert skills["gen-old"]["retired_reason"] == "stale", skills["gen-old"]
        assert skills["gen-new"]["retired"] is False, skills["gen-new"]


def case_manual_protected():
    now = selftest_now()
    trig = ["alpha", "beta"]
    old, recent = days_before(now, 40), days_before(now, 1)
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "ledger.json")
        selftest_write(path, {
            "hand-x": selftest_spec("manual", 0, old, days_before(now, 90), trig),
            "gen-a": selftest_spec("generated", 9, recent, recent, trig),
            "gen-b": selftest_spec("generated", 1, recent, recent, trig),
        })
        summary = process_ledger(path, now)
        skills = selftest_read(path)["skills"]
        assert summary["protected"] == 1, summary
        assert skills["hand-x"]["retired"] is False, skills["hand-x"]
        assert skills["hand-x"]["retired_reason"] == "", skills["hand-x"]
        assert skills["hand-x"]["merged_from"] == [], skills["hand-x"]
        assert skills["gen-b"]["retired"] is True, skills["gen-b"]

        # 负向对照：把同一条 manual 改判成 generated，它必须立刻被退休；
        # 证明上一条断言不是结构上不可能失败。
        mutated = os.path.join(tmp, "ledger-mutated.json")
        data = selftest_read(path)
        data["skills"]["hand-x"]["origin"] = "generated"
        for name in ("gen-a", "gen-b"):
            data["skills"][name]["origin"] = "manual"
        atomic_write_json(mutated, data)
        process_ledger(mutated, now)
        flipped = selftest_read(mutated)["skills"]["hand-x"]
        assert flipped["retired"] is True, flipped
        assert flipped["retired_reason"] in ("merged", "stale"), flipped


def case_installed_protected():
    now = selftest_now()
    old = days_before(now, 40)
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "ledger.json")
        selftest_write(path, {
            "inst-y": selftest_spec("installed", 0, old, old, ["gamma"]),
        })
        process_ledger(path, now)
        skills = selftest_read(path)["skills"]
        assert skills["inst-y"]["retired"] is False, skills["inst-y"]
        assert skills["inst-y"]["retired_reason"] == "", skills["inst-y"]

        # 负向对照：同一份数据改判 generated 后必须被 stale 退休。
        mutated = os.path.join(tmp, "ledger-mutated.json")
        data = selftest_read(path)
        data["skills"]["inst-y"]["origin"] = "generated"
        atomic_write_json(mutated, data)
        process_ledger(mutated, now)
        flipped = selftest_read(mutated)["skills"]["inst-y"]
        assert flipped["retired"] is True and flipped["retired_reason"] == "stale", flipped


def case_action_ledger():
    now = selftest_now()
    recent = days_before(now, 1)
    trig = ["alpha", "beta"]
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "ledger.json")
        selftest_write(path, {
            "gen-a": selftest_spec("generated", 9, recent, recent, trig),
            "gen-b": selftest_spec("generated", 1, recent, recent, trig),
            "gen-old": selftest_spec("generated", 1, days_before(now, 40), days_before(now, 90), ["old"]),
        })
        process_ledger(path, now)
        first = selftest_read(path)["actions"]
        kinds = [a["action"] for a in first]
        assert kinds.count(ACTION_MERGE) >= 1, first
        assert kinds.count(ACTION_RETIRE) >= 1, first
        assert all({"at", "skill", "action", "reason", "merged_from"} <= set(a) for a in first), first

        # 追加不覆盖：再跑一次不得清空既有动作，且不重复记账。
        process_ledger(path, now)
        second = selftest_read(path)["actions"]
        assert second[:len(first)] == first, (first, second)
        assert len(second) == len(first), (first, second)


def case_synth_py():
    src = repo_path("plugins/scripts/ops/nt_locate.py")
    base, md, entry = synthesize(src)
    assert base == "nt-locate", base
    assert "locate" in md, "tokens must include locate"
    assert entry["triggers"], "triggers empty"
    assert entry["origin"] == "generated", entry
    assert entry["source"] == src, entry
    assert entry["generated_at"].endswith("Z"), entry
    assert "origin: generated" in md, md[:200]
    assert "source_session:" in md, md[:200]
    assert gate(md) == [], gate(md)


def case_synth_rs():
    src = repo_path("neotrix-core/src/l6_meta/nt_core_goal.rs")
    assert os.path.exists(src), f"missing fixture: {src}"
    base, md, entry = synthesize(src)
    assert base == "nt-core-goal", base
    assert "nt_core_goal.rs" in md, md[:200]
    assert entry["triggers"], "rs triggers empty"
    assert "origin: generated" in md, md[:200]
    assert gate(md) == [], gate(md)


def run_selftest():
    cases = [
        ("merge: 同触发词 generated 只留 load_count 最高者", case_merge),
        ("retire: 40 天未加载的 generated 标 stale", case_stale),
        ("manual 受保护（含改判 generated 的负向对照）", case_manual_protected),
        ("installed 受保护（含改判 generated 的负向对照）", case_installed_protected),
        ("动作账本：merge/retire 各 >=1 且追加不覆盖", case_action_ledger),
        ("synth .py 回归：nt_locate.py 原断言 + 来源字段", case_synth_py),
        ("synth .rs 回归：nt_core_goal.rs 不崩且有触发词", case_synth_rs),
    ]
    failed = 0
    for idx, (label, fn) in enumerate(cases, 1):
        try:
            fn()
        except Exception as exc:
            failed += 1
            print(f"selftest {idx}. FAIL {label}: {type(exc).__name__}: {exc}", flush=True)
        else:
            print(f"selftest {idx}. PASS {label}", flush=True)
    print(f"selftest: {len(cases) - failed}/{len(cases)} passed", flush=True)
    return 0 if failed == 0 else 1


def main(argv=None):
    ap = argparse.ArgumentParser(description="代码 grounding 技能合成 + 技能生命周期")
    ap.add_argument("--src", default=None)
    ap.add_argument("--out", default=None)
    ap.add_argument("--name", default="")
    ap.add_argument("--source-session", default="", help="产物来源会话（写入 SKILL.md frontmatter）")
    ap.add_argument("--selftest", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    lc = sub.add_parser("lifecycle", help="合并重复技能 / 退休过期技能")
    lc.add_argument("--ledger", required=True, help="台账 JSON 路径（不存在则初始化）")
    lc.add_argument("--now", default=None, help="注入当前时间（ISO8601，默认 UTC now）")
    lc.add_argument("--json", action="store_true", dest="as_json", help="输出 JSON 摘要")
    args = ap.parse_args(argv)

    if args.cmd == "lifecycle":
        return run_lifecycle(args)
    if args.selftest:
        return run_selftest()
    if not args.src or not args.out:
        print("need --src <file> --out <dir>", flush=True)
        return 2
    base, md, entry = synthesize(args.src, args.name, args.source_session)
    os.makedirs(args.out, exist_ok=True)
    with open(os.path.join(args.out, "SKILL.md"), "w", encoding="utf-8") as f:
        f.write(md)
    with open(os.path.join(args.out, "index-entry.json"), "w", encoding="utf-8") as f:
        json.dump({base: entry}, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(f"[synth] skill={base} gate_missing={gate(md)} -> {args.out}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
