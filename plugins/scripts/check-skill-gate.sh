#!/usr/bin/env bash
# check-skill-gate.sh — Skill 市场入库门禁 (P0-2 三段式 + awesome 领养清单)
#
# 吸收源（思想，非代码）:
# - yibie/awesome-autoresearch "Curation is not endorsement" + 领养前检查表
#   （loop 可跑否 / 有无实证 / 数字有源否 / 试用成本 / 有无 license）
# - sindresorhus/awesome 治理机制（inclusion 规则 + lint 门禁）
# - repowise PR Bot 哲学：绿则静默，有问题才列清单
#
# 用法: check-skill-gate.sh [--strict] [--adopt] [--when] [skills/index.json]
#   默认 advisory 模式：只报告，exit 0（不挡现有存量）。
#   --strict：门禁项任一失败即 exit 1（供 CI 新 skill 增量门）。
#   --adopt：只查**待接入**的 SKILL.md（frontmatter 缺失），供新 skill 增量门用。
#   --when：增查文件侧 description 缺 when 从句（note 级 advisory，默认关闭保字节稳定）。
#
# 2026-10-16 升级（knowledge-work-plugins 熔炼，官方 task-management 实证）：
# 上游 description 范式 = [what 一句能力]＋[when 触发从句]（"Reference this
# when the user asks..."）＋ user-invocable 字段。平台文档亦定：description
# 必须同时说明 what＋when，否则 agent 无法自动发现。门增 note 级检查描述有无
# when 标记（中英双语启发式，误报方向为多报，note 级可接受）；user-invocable
# 字段我方 schema 暂无（index 用 triggers/exclusions 约束），记 intake 不硬加。
#
# 2026-09-28 升级：门此前**只看 index.json，看不见磁盘上真实存在的 SKILL.md**。
# 而真正有判别力的门在文件侧：frontmatter（官方 Agent Skills 规范的发现依据）
# 覆盖不足。故门改为**双侧**校验：
#   ① index 侧：description / triggers / exclusions / output_contract / license
#   ② 文件侧：SKILL.md 存在 + frontmatter 完整（name/description/when_to_use）
#
# 2026-09-29 修正三处**已失效的数字**（实测，见 ABSORPTION-AGENT-ARCH2-2026-09-29.md §4）。
# 这三处是「门记录里的数字本身会陈旧」的活样本 —— 它们不在 nt_manifest.py 的
# 覆盖范围内（那门查 `file:line` 有效性，**不查数字**）：
#   - 上面写的「67 个真实 SKILL.md」  -> 实测磁盘 **68** 个
#   - 「只有 24/67 有 frontmatter」   -> 实测 **34/68**
#   - 「58 条存量」                   -> 门自身报的是 **59**（= categories.*.skills 之和，
#                                        即 SkillLoader::list_skills() 能看到的那部分；
#                                        skill_index 有 60 条，差 1 条是顶层 skills/SKILL.md）
# 修法不是把数字改对就完事 —— 是**每次改这个文件都重跑一遍**：
#   find skills -name SKILL.md | wc -l                                    # 磁盘
#   python3 -c "import json;d=json.load(open('skills/index.json'));\
#     print(len(d['skill_index']), sum(len(v.get('skills',[])) for v in d['categories'].values()))"
#   bash scripts/check-skill-gate.sh | head -2
set -euo pipefail

STRICT=0
ADOPT=0
SARIF=0
WHEN=0
SELFTEST=0
INDEX="plugins/skills/index.json"
for arg in "$@"; do
  case "$arg" in
    --strict) STRICT=1 ;;
    --adopt) ADOPT=1 ;;
    --sarif) SARIF=1 ;;
    --when) WHEN=1 ;;
    --selftest) SELFTEST=1 ;;
    *) INDEX="$arg" ;;
  esac
done

GATE_SELF="$0"
export GATE_SELF
if [ "$SELFTEST" = "1" ]; then
  # 新门自证（T3MP3ST every-script---selftest 熔炼）：合成脏/净两夹具，脏必须判出，
  # 净必须放行，否则本门自身失效（报 PASS 却结构上不可能失败比报错更危险）。
  python3 - <<'PYEOF'
import json, os, subprocess, sys, tempfile
gate = os.environ.get("GATE_SELF", "plugins/scripts/check-skill-gate.sh")
fails = []
def check(name, cond, detail=""):
    print(("PASS " if cond else "FAIL ") + name + ("" if cond else f" — {detail}"))
    if not cond:
        fails.append(name)
def run(args, idx):
    return subprocess.run(["bash", gate] + args + [idx], capture_output=True, text=True)
with tempfile.TemporaryDirectory() as td:
    # 脏/净夹具必须分属不同 tempdir：门对 skills_root（index 所在目录）做整树
    # SKILL.md 死链扫描，同目录会交叉污染（实测已抓到一次，见下）。
    idx = os.path.join(td, "index.json")
    os.makedirs(os.path.join(td, "some"))
    with open(os.path.join(td, "some", "SKILL.md"), "w", encoding="utf-8") as f:
        f.write("# t\n[x](nope.md)\n")
    with open(idx, "w", encoding="utf-8") as f:
        json.dump({"categories": {"c1": {"skills": {
            "bad": {"description": "", "triggers": ["x"], "exclusions": ["e"], "output_contract": "o", "license": "MIT"},
            "ghost": {"description": "d", "triggers": ["x"], "exclusions": ["e"], "output_contract": "o", "license": "MIT"}}}},
            "skill_index": {"c1/bad": {"file": "some/SKILL.md"}, "c1/ghost": {"file": "missing/SKILL.md"}}}, f)
    p = run([], idx)
    check("dirty-advisory-rc0", p.returncode == 0, f"rc={p.returncode}")
    check("dirty-has-findings", "gate findings" in p.stdout and " 0 gate findings" not in p.stdout,
          p.stdout.splitlines()[0] if p.stdout else "empty")
    p = run(["--strict"], idx)
    check("dirty-strict-rc1", p.returncode == 1, f"rc={p.returncode}")
    p = run(["--sarif"], idx)
    try:
        doc = json.loads(p.stdout)
        rids = {(r.get("ruleId"), r.get("level")) for r in doc["runs"][0]["results"]}
        score = doc["runs"][0]["properties"]["skillGateScore"]
    except Exception as e:  # noqa: BLE001 — 夹具自证：解析失败即门失效
        rids, score = set(), None
        check("dirty-sarif-json", False, str(e))
    else:
        check("dirty-sarif-json", True)
    check("dirty-sarif-has-errors",
          ("empty-description", "error") in rids and ("missing-file", "error") in rids
          and ("broken-link", "error") in rids, str(sorted(rids)))
    check("dirty-score-lt-100", isinstance(score, int) and score < 100, str(score))
with tempfile.TemporaryDirectory() as td2:
    idx2 = os.path.join(td2, "index2.json")
    os.makedirs(os.path.join(td2, "ok"))
    with open(os.path.join(td2, "ok", "SKILL.md"), "w", encoding="utf-8") as f:
        f.write("---\nname: ok\ndescription: fine\n---\n# ok\n")
    with open(idx2, "w", encoding="utf-8") as f:
        json.dump({"categories": {"c1": {"skills": {
            "ok": {"description": "d", "triggers": ["x"], "exclusions": ["e"], "output_contract": "o", "license": "MIT"}}}},
            "skill_index": {"c1/ok": {"file": "ok/SKILL.md"}}}, f)
    p = run([], idx2)
    check("clean-advisory-rc0", p.returncode == 0, f"rc={p.returncode}")
    check("clean-zero-findings", "0 gate findings" in p.stdout,
          p.stdout.splitlines()[0] if p.stdout else "empty")
    p = run(["--strict"], idx2)
    check("clean-strict-rc0", p.returncode == 0, f"rc={p.returncode}")
    p = run(["--sarif"], idx2)
    try:
        doc2 = json.loads(p.stdout)
        r2 = doc2["runs"][0]["results"]
        s2 = doc2["runs"][0]["properties"]["skillGateScore"]
    except Exception as e:  # noqa: BLE001
        r2, s2 = None, None
        check("clean-sarif-json", False, str(e))
    else:
        check("clean-sarif-json", True)
    check("clean-sarif-empty-score-100", r2 == [] and s2 == 100, f"results={r2} score={s2}")
    # --when 熔炼（knowledge-work-plugins，description what＋when 范式）：
    # fixture 描述 "fine" 无 when 标记 ⇒ note 必发、score 90；默认路径零扰动另验。
    p = run(["--when"], idx2)
    check("when-note-fires", "lacks when-clause" in p.stdout,
          p.stdout.splitlines()[0] if p.stdout else "empty")
    p = run(["--when", "--sarif"], idx2)
    try:
        doc3 = json.loads(p.stdout)
        r3 = {(r.get("ruleId"), r.get("level")) for r in doc3["runs"][0]["results"]}
        s3 = doc3["runs"][0]["properties"]["skillGateScore"]
    except Exception as e:  # noqa: BLE001
        r3, s3 = set(), None
        check("when-sarif-json", False, str(e))
    else:
        check("when-sarif-json", True)
    check("when-sarif-note-score-90", ("missing-when", "note") in r3 and s3 == 90,
          f"rids={sorted(r3)} score={s3}")
with tempfile.TemporaryDirectory() as td3:
    # 死夹具：描述带 when 从句 ⇒ --when 下零 note、score 100。
    idx3 = os.path.join(td3, "index3.json")
    os.makedirs(os.path.join(td3, "ww"))
    with open(os.path.join(td3, "ww", "SKILL.md"), "w", encoding="utf-8") as f:
        f.write("---\nname: ww\ndescription: Does X. Reference this when the user asks about X.\n---\n# ww\n")
    with open(idx3, "w", encoding="utf-8") as f:
        json.dump({"categories": {"c1": {"skills": {
            "ww": {"description": "d", "triggers": ["x"], "exclusions": ["e"], "output_contract": "o", "license": "MIT"}}}},
            "skill_index": {"c1/ww": {"file": "ww/SKILL.md"}}}, f)
    p = run(["--when", "--sarif"], idx3)
    try:
        doc4 = json.loads(p.stdout)
        r4 = {(r.get("ruleId"), r.get("level")) for r in doc4["runs"][0]["results"]}
        s4 = doc4["runs"][0]["properties"]["skillGateScore"]
    except Exception as e:  # noqa: BLE001
        r4, s4 = set(), None
        check("when-clean-sarif-json", False, str(e))
    else:
        check("when-clean-sarif-json", True)
    check("when-clean-score-100", ("missing-when", "note") not in r4 and s4 == 100,
          f"rids={sorted(r4)} score={s4}")
print("selftest: ALL PASS" if not fails else f"selftest: {len(fails)} FAILURES")
sys.exit(1 if fails else 0)
PYEOF
  exit $?
fi

if [ ! -f "$INDEX" ]; then
  echo "skill-gate: index not found: $INDEX"
  exit 2
fi

python3 - "$INDEX" "$STRICT" "$ADOPT" "$SARIF" "$WHEN" <<'PYEOF'
import json, os, re, sys

index_path, strict, adopt_only = sys.argv[1], sys.argv[2] == "1", sys.argv[3] == "1"
sarif = sys.argv[4] == "1"
when_only = sys.argv[5] == "1" if len(sys.argv) > 5 else False
with open(index_path) as f:
    index = json.load(f)

fails, total, three_part = [], 0, 0
LIC_MISSING = []
FM_MISSING = []       # SKILL.md 缺 frontmatter
FM_FIELD_MISSING = [] # frontmatter 有但缺必填字段
NO_FILE = []          # index 指向的 SKILL.md 不存在
BROKEN_LINKS = []     # SKILL.md 内的相对链接指向不存在的路径
NO_WHEN = []          # --when 下：文件侧 description 缺 when 从句（note 级）

# description when 标记（knowledge-work-plugins task-management 实证）：
# 上游范式 "… Reference this when the user asks …"。中英启发式，误报方向为
# 多报（note 级可接受）；空描述不重复记（index 侧已 FAIL）。
WHEN_RE = re.compile(
    r"when\b|whenever|if (the )?user|user asks?|user wants?|"
    r"reference this when|use this when|asks? (about|for|to)|"
    r"当用户|当你|如果你|如果用户|需要|遇到|用于|适用|在.+时",
    re.IGNORECASE)

# ---- 文件侧 frontmatter 解析（不引第三方依赖，容忍 YAML 不完整）----
FM_RE = re.compile(r"\A---\r?\n(.*?)\r?\n---", re.S)
REQUIRED_FM = ("name", "description")

def parse_frontmatter(path):
    """Return (has_frontmatter, {key: value} of top-level scalars)."""
    try:
        with open(path, encoding="utf-8", errors="replace") as fh:
            head = fh.read(4096)
    except OSError:
        return (False, {})
    m = FM_RE.match(head)
    if not m:
        return (False, {})
    fields = {}
    for line in m.group(1).splitlines():
        mm = re.match(r"^([A-Za-z_][A-Za-z0-9_-]*)\s*:\s*(.*)$", line)
        if mm:
            fields[mm.group(1)] = mm.group(2).strip().strip("'\"")
    return (True, fields)

skills_root = os.path.dirname(os.path.abspath(index_path)) or "."

for cat_name, cat in index.get("categories", {}).items():
    for skill_name, s in cat.get("skills", {}).items():
        total += 1
        label = f"{cat_name}/{skill_name}"
        desc = (s.get("description") or "").strip()
        triggers = s.get("triggers") or []
        exclusions = s.get("exclusions") or []
        contract = (s.get("output_contract") or "").strip()
        if not desc:
            fails.append(f"{label}: FAIL empty description")
        if not [t for t in triggers if str(t).strip()]:
            fails.append(f"{label}: FAIL empty triggers")
        missing = []
        if not [t for t in exclusions if str(t).strip()]:
            missing.append("exclusions")
        if not contract:
            missing.append("output_contract")
        if missing:
            fails.append(f"{label}: GATE missing {','.join(missing)}")
        else:
            three_part += 1
        # awesome 领养清单：license（仅 advisory）
        if "license" not in s:
            LIC_MISSING.append(label)

        # ---- 文件侧：解析 skill_index 指向的真实 SKILL.md ----
        # ---- 文档侧：SKILL.md 里的相对链接是否指向真实路径 ----
        # 2026-09-28 加：`skills/SKILL.md` 曾列 `src-tauri/`（已随 5c02e738 删除）
        # 一年无人发现。分类表里的死链是**导航腐烂**的入口 —— 照着点进去才发现
        # 目录不存在。判据同上：**路径不存在 ≠ 该面为空**。
        idx_entry = index.get("skill_index", {}).get(label) \
                    or index.get("skill_index", {}).get(skill_name)
        rel = (idx_entry or {}).get("file")
        if not rel:
            continue
        path = os.path.join(skills_root, rel)
        if not os.path.isfile(path):
            NO_FILE.append(label)
            continue
        has_fm, fields = parse_frontmatter(path)
        if not has_fm:
            FM_MISSING.append(label)
        else:
            absent = [k for k in REQUIRED_FM if not fields.get(k)]
            if absent:
                FM_FIELD_MISSING.append(f"{label}: {','.join(absent)}")
            elif when_only:
                _fd = (fields.get("description") or "").strip()
                if _fd and not WHEN_RE.search(_fd):
                    NO_WHEN.append(f"{label}: file description lacks when-clause")

# frontmatter 缺失属**存量欠账**，advisory；--adopt 只在"新接入"语境报错。
if adopt_only:
    fails.extend(f"{l}: ADOPT no-frontmatter" for l in FM_MISSING)
else:
    for f in FM_FIELD_MISSING:
        fails.append(f"{f}: FAIL frontmatter missing fields")

# ---- 文档侧：扫**整棵 skills 树**的 SKILL.md 相对链接 ----
# 2026-09-28：首版只在 index 覆盖的条目里查，而 `skills/SKILL.md`（顶层导航，
# 含全部分类的链接表）**不在 index.json 里** ⇒ 循环漏掉它，死链照样过。
# 教训与 nt_scan_surface 同源：检查的覆盖面本身也会漂。
import glob as _glob
for _md in _glob.glob(os.path.join(skills_root, "**", "SKILL.md"), recursive=True):
    try:
        with open(_md, encoding="utf-8", errors="replace") as _fh:
            _body = _fh.read()
    except OSError:
        continue
    _dir = os.path.dirname(_md)
    for _lm in re.finditer(r"\[([^\]]+)\]\(([^)]+)\)", _body):
        _t = _lm.group(2).split("#")[0].strip()
        if not _t or _t.startswith(("http://", "https://", "mailto:")):
            continue
        if not os.path.exists(os.path.normpath(os.path.join(_dir, _t))):
            BROKEN_LINKS.append(
                f"{os.path.relpath(_md, skills_root)} -> {_t}")

# ---- AIG 熔炼（skill-scan 三档 verdict＋SARIF＋score）：additive，不改默认输出与退出码 ----
# verdict 映射（AIG T01–T09 思想＋其 Critical-100/High-40/Medium-25/Low-10 扣分表）：
#   error（=High，-40）：FAIL 类（描述/触发器/字段缺失）＋文件缺失＋死链
#   warning（=Medium，-25）：GATE 类（三段式不全）
#   note（=Low，-10）：license 缺失、frontmatter 缺失（存量 advisory）
SARIF_RULES = {
    "empty-description": "index description 为空",
    "empty-triggers": "index triggers 为空",
    "missing-contract": "缺 exclusions/output_contract（三段式不全）",
    "frontmatter-fields": "frontmatter 缺必填字段",
    "adopt-frontmatter": "新接入缺 frontmatter（--adopt）",
    "missing-file": "index 指向的文件不存在",
    "broken-link": "SKILL.md 内相对链接死链",
    "missing-frontmatter": "SKILL.md 缺 frontmatter（存量 advisory）",
    "missing-license": "缺 license 字段（advisory）",
}
if when_only:
    # --when 开启时才注册规则：默认 --sarif 输出逐字节稳定（规则表不膨胀）。
    SARIF_RULES["missing-when"] = "文件侧 description 缺 when 从句（--when advisory）"
_sarif_results = []
def _sres(_rule, _level, _msg, _uri):
    _sarif_results.append({
        "ruleId": _rule, "level": _level,
        "message": {"text": _msg},
        "locations": [{"physicalLocation": {"artifactLocation": {"uri": _uri}}}],
    })
for _f in fails:
    _lbl, _, _what = _f.partition(": ")
    if "empty description" in _what:
        _sres("empty-description", "error", _f, index_path)
    elif "empty triggers" in _what:
        _sres("empty-triggers", "error", _f, index_path)
    elif _what.startswith("GATE missing"):
        _sres("missing-contract", "warning", _f, index_path)
    elif "frontmatter missing fields" in _what:
        _sres("frontmatter-fields", "error", _f, index_path)
    elif "ADOPT no-frontmatter" in _what:
        _sres("adopt-frontmatter", "error", _f, index_path)
    else:
        _sres("missing-contract", "warning", _f, index_path)
for _l in NO_FILE:
    _uri = ((index.get("skill_index", {}).get(_l, {}) or {}).get("file")) or _l
    _sres("missing-file", "error", f"{_l}: index entry points to missing file", _uri)
for _b in BROKEN_LINKS:
    _sres("broken-link", "error", _b, _b.split(" -> ")[0])
for _l in FM_MISSING:
    _sres("missing-frontmatter", "note", f"{_l}: SKILL.md without frontmatter", _l)
for _l in LIC_MISSING:
    _sres("missing-license", "note", f"{_l}: skill lacks license field", index_path)
for _l in NO_WHEN:
    _sres("missing-when", "note", f"{_l}: file description lacks when-clause", _l)
_n_err = sum(1 for _r in _sarif_results if _r["level"] == "error")
_n_warn = sum(1 for _r in _sarif_results if _r["level"] == "warning")
_n_note = sum(1 for _r in _sarif_results if _r["level"] == "note")
_sarif_score = max(0, 100 - 40 * _n_err - 25 * _n_warn - 10 * _n_note)
_sarif_doc = {
    "version": "2.1.0",
    "$schema": "https://docs.oasis-open.org/sarif/sarif/v2.1.0/os/schemas/sarif-schema-2.1.0.json",
    "runs": [{
        "tool": {"driver": {"name": "skill-gate", "version": "1",
                 "rules": [{"id": _k, "shortDescription": {"text": _v}}
                           for _k, _v in SARIF_RULES.items()]}},
        "results": _sarif_results,
        "properties": {"skillGateScore": _sarif_score,
                       "summary": {"skills": total, "threePartComplete": three_part,
                                   "errors": _n_err, "warnings": _n_warn, "notes": _n_note}},
    }],
}

if sarif:
    print(json.dumps(_sarif_doc, ensure_ascii=False, indent=2))
else:
    print(f"skill-gate: {total} skills, {three_part} three-part complete, "
          f"{len(fails)} gate findings, {len(LIC_MISSING)} missing license(advisory)")
    print(f"skill-gate: file-side — {len(NO_FILE)} index-path missing, "
          f"{len(FM_MISSING)}/{total} SKILL.md without frontmatter (advisory), "
          f"{len(FM_FIELD_MISSING)} frontmatter incomplete, "
          f"{len(BROKEN_LINKS)} broken doc links")
    for line in fails[:20]:
        print("  " + line)
    if len(fails) > 20:
        print(f"  ... and {len(fails) - 20} more")
    if FM_MISSING:
        _fm_ex = ", ".join(FM_MISSING[:3])
        print(f"  advisory: {len(FM_MISSING)} SKILL.md lack frontmatter ⇒ "
              f"在 Agent Skills 规范的 agent 里不可自动发现 (e.g. {_fm_ex})")
    if BROKEN_LINKS:
        _bl_ex = "; ".join(BROKEN_LINKS[:5])
        print(f"  FAIL: {len(BROKEN_LINKS)} SKILL.md 内的相对链接指向不存在的路径 (e.g. {_bl_ex})")
        print("       ⇒ 导航腐烂：照着点进去才发现目录不存在。路径不存在 ≠ 该面为空。")
    if NO_FILE:
        _nf_ex = ", ".join(NO_FILE[:3])
        print(f"  FAIL: {len(NO_FILE)} index entries point to missing files "
              f"(e.g. {_nf_ex})")
    if LIC_MISSING:
        _lic_ex = ", ".join(LIC_MISSING[:3])
        print(f"  advisory: {len(LIC_MISSING)} skills lack license field "
              f"(e.g. {_lic_ex})")
    if NO_WHEN:
        _when_ex = ", ".join(NO_WHEN[:3])
        print(f"  advisory: {len(NO_WHEN)} SKILL.md descriptions lack when-clause "
              f"(--when; e.g. {_when_ex})")

if strict and fails:
    if not sarif:
        print("skill-gate: STRICT mode → failing")
    sys.exit(1)
if not sarif:
    print("skill-gate: OK" if not fails else "skill-gate: advisory only (use --strict to enforce)")
PYEOF
