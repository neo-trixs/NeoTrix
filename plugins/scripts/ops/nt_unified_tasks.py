#!/usr/bin/env python3
"""统一任务清单生成器：把全域交接文档、遗留缺陷入口、排期正典与 TODO.yml 台账汇成一份清单。

为什么要有这个工具
------------------
「把交接文档和待办列表整理成一份统一任务清单」这个请求在 2026-10-06 被提过三遍
（见 plugins/scripts/ops/nt-handoff-hygiene.sh 头注），一直没做成「可再生」的东西。
人工整理的快照必然腐坏：交接件每天新增，TODO.yml 每天蜕皮，那张表立刻过期。

本工具的立场（三条硬纪律）
--------------------------
1. **不发明真源**：唯一任务数据源仍是 TODO.yml（AGENTS.md §Key Locations 钦定）。
   本工具只做「视图」：把散在各处的候选项汇到一起、去重、标出处，不替代任何正典。
2. **并集不是相加**：遗留缺陷入口与排期正典**指向同一批工作**
   （见 docs/sessions/OPEN-DEFECTS.md §去重说明：真实待办量级是并集，不是两个数字相加）。
   本工具按「同一件事只算一次」出数，并在清单里给出映射表供人核对。
3. **散文提取不自动晋升**：交接文档正文里的待办是**自由散文**，机器提取只能给候选。
   候选一律进「未入账分诊队列」，绝不自动写进 TODO.yml（登记是人的裁决动作）。

用法
----
    python3 plugins/scripts/ops/nt_unified_tasks.py            # 重新生成（写仓内两份产物）
    python3 plugins/scripts/ops/nt_unified_tasks.py --check    # 门：产物与源不一致则 rc=1
    python3 plugins/scripts/ops/nt_unified_tasks.py --selftest  # 自证：证明本门会失败

产物
----
    docs/sessions/2026-10/unified-tasks.yml    # 机读（分层条目 + 出处 + 去重映射）
    docs/sessions/2026-10/UNIFIED-TASK-LIST.md # 人读（按层分组 + 分诊队列）

输出是**确定性**的（无时间戳、按 key 排序）⇒ `--check` 才能当门用：
内容变了就一定变，源没变就一定不变。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
from pathlib import Path

try:
    import yaml
except ImportError:  # pragma: no cover - 环境缺依赖时报清楚
    sys.stderr.write("BLOCKED —— 缺 PyYAML（本工具需要 yaml 解析 TODO.yml）\n")
    raise SystemExit(2)

# ── 源路径（相对仓根）──────────────────────────────────────────────────────────
TODO_REL = "TODO.yml"
DEFECTS_REL = "docs/sessions/OPEN-DEFECTS.md"
ROADMAP_REL = "docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md"
FEATURE_REL = "docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md"
SESSIONS_REL = "docs/sessions"
OUT_YML_REL = "docs/sessions/2026-10/unified-tasks.yml"
OUT_MD_REL = "docs/sessions/2026-10/UNIFIED-TASK-LIST.md"

# 交接件里「待办类」小节的标题关键词（命中即视为待办来源）
TODO_SECTION_KEYWORDS = (
    "下一步",
    "遗留",
    "待办",
    "后续任务",
    "后续待办",
    "未决",
    "阻塞",
    "开放问题",
    "未完成",
    "未做",
)

# 完成/取消标记（命中即视为该行已闭环，不计入待办）
DONE_MARKERS = (
    "已完成",
    "本轮完成",
    "已执行",
    "已落地",
    "已修",
    "已关闭",
    "已退场",
    "已处置",
    "已撤销",
)
CANCEL_MARKERS = ("已证伪", "已取消", "不再列入")
# 「未完成 / 未做完 / 待做」这类**反向**标记：命中即视为未闭环（防「未完成」被「完成」误判）
NOT_DONE_MARKERS = ("未完成", "未做完", "未修", "未开始", "待做", "半落地", "需裁决")

# 相似度阈值：候选标题与已知条目标题的字符二元组 Jaccard 相似度
SIM_THRESHOLD = 0.50


# ── 通用小工具 ────────────────────────────────────────────────────────────────
def norm(text: str) -> str:
    """归一化：去掉 markdown 记号与标点，只留字母数字与汉字，用于比对。"""
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)  # 链接 -> 文本
    text = re.sub(r"[`*_~>#|\-—–:：;；,，。.、/\\()\[\]{}!?！？\"'“”‘’]", "", text)
    return re.sub(r"\s+", "", text.lower())


def bigrams(text: str) -> set:
    """字符二元组集合（中文无词边界，用二元组近似词）。"""
    text = norm(text)
    if len(text) < 2:
        return {text} if text else set()
    return {text[i : i + 2] for i in range(len(text) - 1)}


def similarity(a: str, b: str) -> float:
    """Jaccard 相似度（字符二元组）；一方完全包含另一方时按 0.9 记（长短句同一件事的常见形态）。"""
    ga, gb = bigrams(a), bigrams(b)
    if not ga or not gb:
        return 0.0
    inter = len(ga & gb)
    score = inter / len(ga | gb)
    na, nb = norm(a), norm(b)
    if nb and na and (nb in na or na in nb):
        score = max(score, 0.9)
    return score


def clean_item(text: str) -> str:
    """清掉 markdown 记号，保留可读正文。"""
    text = text.strip()
    text = re.sub(r"^\[[ xX]\]\s*", "", text)          # 复选框记号
    text = re.sub(r"^[-*+]\s+", "", text)              # 列表记号
    text = re.sub(r"^\d+[.)]\s*", "", text)            # 序号
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = text.replace("**", "").replace("`", "")
    text = re.sub(r"^\s*[-—–]\s*", "", text)
    return re.sub(r"\s+", " ", text).strip()


def is_table_separator(cells: list) -> bool:
    """表格分隔行（|---|---|）判定。"""
    return bool(cells) and all(re.fullmatch(r":?-{2,}:?", c.strip()) for c in cells)


def split_cells(line: str) -> list:
    """拆 markdown 表格行（去掉首尾空列）。"""
    parts = line.strip().strip("|").split("|")
    return [p.strip() for p in parts]


def markdown_sections(lines: list) -> list:
    """把 markdown 切成 (heading_level, heading_text, body_lines) 列表。"""
    sections = []
    cur = (0, "", [])
    for line in lines:
        m = re.match(r"^(#{1,6})\s+(.*)$", line)
        if m:
            sections.append((cur[0], cur[1], cur[2]))
            cur = (len(m.group(1)), m.group(2).strip(), [])
        else:
            cur[2].append(line)
    sections.append((cur[0], cur[1], cur[2]))
    return sections


def row_state_done(cells: list, status_index: int) -> bool:
    """判定表格行是否已闭环。

    status_index 指出状态列位置（排期类在首列、特性类在末列）；
    判定顺序：先看反向标记（「未完成/待做/半落地」）⇒ 未闭环，
    再看完成标记（「已完成/本轮完成/已执行/已落地/已修/已关闭」）⇒ 闭环，
    最后看纯「完成」字样（排除含「未完成」的）⇒ 闭环。
    """
    status = cells[status_index] if len(cells) > status_index else ""
    if any(m in status for m in NOT_DONE_MARKERS):
        return False
    if any(m in status for m in DONE_MARKERS):
        return True
    if "完成" in status and "未完成" not in status:
        return True
    return False


def iter_candidates(body_lines: list, start_line: int) -> list:
    """从正文行里提取候选项（列表项 / 编号项 / 表格行），返回 (行号, 文本)。"""
    items = []
    in_fence = False
    for idx, raw in enumerate(body_lines, start=start_line):
        line = raw.rstrip()
        if line.strip().startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        stripped = line.strip()
        if not stripped or stripped.startswith(">"):
            continue
        if re.match(r"^\|", stripped):
            cells = split_cells(stripped)
            if is_table_separator(cells):
                continue
            text = " ".join(c for c in cells if c)
            if text:
                items.append((idx, text))
            continue
        m = re.match(r"^\s*(?:[-*+]|\d+[.)])\s+(.*)$", line)
        if m:
            text = clean_item(m.group(1))
            if text:
                items.append((idx, text))
    return items


# ── 各源解析 ─────────────────────────────────────────────────────────────────
def load_todo(root: Path) -> list:
    """TODO.yml 台账（唯一任务数据源）。"""
    path = root / TODO_REL
    if not path.exists():
        return []
    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    items = data.get("items") if isinstance(data, dict) else data
    out = []
    for it in items or []:
        out.append(
            {
                "tier": "todo",
                "uid": f"todo:{it.get('id')}",
                "id": it.get("id"),
                "title": clean_item(str(it.get("title") or "")),
                "status": it.get("status") or "pending",
                "priority": it.get("priority") or "unset",
                "owner": "台账（TODO.yml）",
                "source": TODO_REL,
                "loc": f"- id: {it.get('id')}",
                "evidence": (it.get("evidence") or "")[:400],
                "links": [],
                "confidence": "exact",
            }
        )
    return out


def load_open_defects(root: Path) -> list:
    """遗留缺陷入口（OPEN-DEFECTS.md）里未关闭的条目。

    口径：**明细表的状态列说了算**（`## P0/P1/P2` 的第 4 列），
    「待处理」映射表只用来补「归属/排期项」链接与该表独有的条目（P1-x / N-x / C-x）。
    """
    path = root / DEFECTS_REL
    if not path.exists():
        return []
    lines = path.read_text(encoding="utf-8").splitlines()

    # ① 映射表：`### 待处理 ...` 小节（给出 P1-13 形态的 id 与归属）
    mapping = {}
    closed_in_title = set()
    in_map = False
    for raw in lines:
        stripped = raw.strip()
        if stripped.startswith("#"):
            in_map = stripped.startswith("### 待处理")
            if in_map:
                # 小节标题自带闭环清单（如「P1-4/P1-5/P1-6/P2-8/C1~C5 已关闭」）⇒ 权威口径
                head = stripped.split("已关闭")[0]
                closed_in_title.update(
                    re.findall(r"[A-Z]{1,2}\d{1,2}(?:[-~～][A-Z]{0,2}\d{1,2})?", head)
                )
            continue
        if not in_map or not stripped.startswith("|"):
            continue
        cells = split_cells(stripped)
        if is_table_separator(cells) or len(cells) < 2:
            continue
        key = clean_item(cells[0])
        m = re.match(r"^([A-Z]{1,2}\d{1,2}(?:[-~～][A-Z]{0,2}\d{1,2})?)\b", key)
        if m:
            mapping[m.group(1)] = {
                "title": key,
                "owner": clean_item(cells[1]),
                "note": clean_item(" | ".join(cells[2:]))[:300],
            }

    # ② 明细表：状态列含「已修/已关闭/已完成」⇒ 闭环，不计入待办
    out = []
    section = ""
    for idx, raw in enumerate(lines, start=1):
        stripped = raw.strip()
        if stripped.startswith("#"):
            m = re.match(r"^#{2,3}\s+(.*)$", stripped)
            section = m.group(1).strip() if m else ""
            continue
        if not stripped.startswith("|"):
            continue
        label = re.match(r"^(P\d)(\s*补充)?", section)
        if not label or "已关闭" in section or "不要重复踩" in section:
            continue
        cells = split_cells(stripped)
        if is_table_separator(cells) or len(cells) < 4:
            continue
        num = clean_item(cells[0])
        if not re.fullmatch(r"\d+", num):
            continue
        status = cells[3]
        if any(m in status for m in DONE_MARKERS) or "已完成" in status:
            continue
        did = f"{label.group(1)}-{num}"
        out.append(
            {
                "tier": "defect",
                "uid": f"defect:{did}",
                "id": did,
                "title": clean_item(cells[1]),
                "status": "open",
                "priority": "unset",
                "owner": section,
                "source": DEFECTS_REL,
                "loc": f"line {idx}",
                "evidence": clean_item(" | ".join([cells[2], status, cells[4] if len(cells) > 4 else ""]))[:300],
                "links": [],
                "confidence": "exact",
            }
        )

    # ③ 映射表独有、且映射表未标闭环的条目 ⇒ 补进来（归属列保留排期链接线索）
    have = {o["id"] for o in out}
    for key, meta in sorted(mapping.items()):
        if key in have or key in closed_in_title:
            continue
        row_text = meta["owner"] + " " + meta["note"]
        if any(m in row_text for m in DONE_MARKERS):
            continue
        out.append(
            {
                "tier": "defect",
                "uid": f"defect:{key}",
                "id": key,
                "title": meta["title"],
                "status": "open",
                "priority": "unset",
                "owner": meta["owner"],
                "source": DEFECTS_REL,
                "loc": "### 待处理 映射表",
                "evidence": meta["note"],
                "links": [],
                "confidence": "exact",
            }
        )
    return out


def load_decisions(root: Path) -> list:
    """需裁决项（排期正典 §6 ＋ 特性级清单 第 4 部分）。

    这些**不能由 agent 自裁**（需项目所有者/外部信息），故单列一层。
    """
    out = []
    for rel, prefix in ((ROADMAP_REL, "roadmap"), (FEATURE_REL, "feature")):
        path = root / rel
        if not path.exists():
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        section = ""
        for idx, raw in enumerate(lines, start=1):
            stripped = raw.strip()
            if stripped.startswith("#"):
                section = stripped.lstrip("#").strip()
                continue
            if "需裁决" not in section:
                continue
            if not stripped.startswith("|"):
                continue
            cells = split_cells(stripped)
            if is_table_separator(cells) or len(cells) < 2:
                continue
            num = clean_item(cells[0])
            if not re.fullmatch(r"\d+", num):
                continue
            did = f"decide-{prefix}-{num}"
            out.append(
                {
                    "tier": "decision",
                    "uid": did,
                    "id": did,
                    "title": clean_item(cells[1]),
                    "status": "needs-decision",
                    "priority": "unset",
                    "owner": section,
                    "source": rel,
                    "loc": f"line {idx}",
                    "evidence": clean_item(" | ".join(cells[2:]))[:300],
                    "links": [],
                    "confidence": "exact",
                }
            )
    return out


def _roadmap_rows(root: Path, rel: str) -> list:
    """通用：扫 roadmap 类文档的表格行，返回 (行号, cells, section_title)。"""
    path = root / rel
    if not path.exists():
        return []
    lines = path.read_text(encoding="utf-8").splitlines()
    rows = []
    section = ""
    for idx, raw in enumerate(lines, start=1):
        stripped = raw.strip()
        if stripped.startswith("#"):
            section = stripped.lstrip("#").strip()
            continue
        if not stripped.startswith("|"):
            continue
        cells = split_cells(stripped)
        if is_table_separator(cells) or len(cells) < 2:
            continue
        rows.append((idx, cells, section))
    return rows


def load_roadmap(root: Path) -> list:
    """排期真源 FINAL-ROADMAP 的批次 A~E 未完成项。"""
    out = []
    for idx, cells, section in _roadmap_rows(root, ROADMAP_REL):
        if "批次" not in section:
            continue
        joined = " ".join(cells)
        if any(m in joined for m in CANCEL_MARKERS):
            continue
        if row_state_done(cells, 0) and not any(m in cells[-1] for m in NOT_DONE_MARKERS):
            continue
        task_cell = cells[1] if len(cells) > 1 else cells[0]
        m = re.search(r"\b([A-E]\d{1,2})\b", task_cell)
        if not m:
            continue
        rid = m.group(1)
        links = []
        alias = re.search(r"=\s*(N-\d{1,2})", task_cell)
        if alias:
            links.append(f"feature:{alias.group(1)}")
        out.append(
            {
                "tier": "roadmap",
                "uid": f"roadmap:{rid}",
                "id": rid,
                "title": clean_item(task_cell),
                "status": "open",
                "priority": "unset",
                "owner": section,
                "source": ROADMAP_REL,
                "loc": f"line {idx}",
                "evidence": clean_item(" | ".join(cells[2:]))[:300],
                "links": links,
                "confidence": "exact",
            }
        )
    return out


def load_feature_map(root: Path) -> list:
    """特性级清单 FEATURE-MAP 的第 1 部分未完成项 ＋ 第 4 部分需裁决项。"""
    out = []
    for idx, cells, section in _roadmap_rows(root, FEATURE_REL):
        joined = " ".join(cells)
        is_decision = "需裁决" in section
        if not is_decision and "第 1 部分" not in section and "批次" not in section:
            continue
        if any(m in joined for m in CANCEL_MARKERS):
            continue
        if not is_decision and row_state_done(cells, len(cells) - 1):
            continue
        first = clean_item(cells[0])
        m = re.match(r"^(N-\d{1,2})\b", first)
        if not m:
            continue
        fid = m.group(1)
        if is_decision:
            title = clean_item(cells[1] if len(cells) > 1 else first)
            tier, uid = "decision", f"decision:{fid}"
            status = "needs-decision"
        else:
            title = clean_item(cells[1] if len(cells) > 1 else first)
            tier, uid = "feature", f"feature:{fid}"
            status = "open"
        out.append(
            {
                "tier": tier,
                "uid": uid,
                "id": fid,
                "title": title,
                "status": status,
                "priority": "unset",
                "owner": section,
                "source": FEATURE_REL,
                "loc": f"line {idx}",
                "evidence": clean_item(" | ".join(cells[2:]))[:300],
                "links": [],
                "confidence": "exact",
            }
        )
    return out


AUDIT_REL = "docs/sessions/2026-10/arch-audit.json"


def load_audit(root: Path) -> list:
    """架构审计层：读审计器产出的 JSON（跑仓内既有判据的结果），非绿门即一行。

    审计器是**快照**（带 HEAD sha 与脏文件数）⇒ 本层只作定位用，
    权威绿证据以 CI 干净检出为准。
    """
    path = root / AUDIT_REL
    if not path.exists():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []
    out = []
    for g in data.get("gates", []):
        if g.get("verdict") == "PASS":
            continue
        out.append(
            {
                "tier": "audit",
                "uid": f"audit:{g.get('gate')}",
                "id": g.get("gate"),
                "title": f"[{g.get('verdict')}] {g.get('gate')}：{g.get('scope')}",
                "status": "audit-red",
                "priority": "unset",
                "owner": g.get("cmd"),
                "source": AUDIT_REL,
                "loc": f"gate={g.get('gate')} rc={g.get('rc')}",
                "evidence": " / ".join((g.get("evidence") or [])[:4])[:400],
                "links": [],
                "confidence": "exact",
            }
        )
    return out


def load_handoff_candidates(root: Path) -> list:
    """交接文档里待办类小节的候选项（散文提取，未分类）。"""
    base = root / SESSIONS_REL
    if not base.exists():
        return []
    out = []
    for path in sorted(base.rglob("handoff-*.md")):
        try:
            lines = path.read_text(encoding="utf-8").splitlines()
        except (OSError, UnicodeDecodeError):
            continue
        rel = str(path.relative_to(root))
        for level, title, body in markdown_sections(lines):
            if level == 0 or not any(k in title for k in TODO_SECTION_KEYWORDS):
                continue
            for lineno, text in iter_candidates(body, 0):
                cleaned = clean_item(text)
                if len(cleaned) < 8:
                    continue
                if re.fullmatch(r"(见|参见|详见|略|同上)\s*§?\s*\d*(\.\d+)*", cleaned):
                    continue
                out.append(
                    {
                        "tier": "handoff",
                        "uid": f"handoff:{rel}#{lineno}",
                        "id": None,
                        "title": cleaned[:220],
                        "status": "candidate",
                        "priority": "unset",
                        "owner": rel,
                        "source": rel,
                        "loc": f"line {lineno} (## {title})",
                        "evidence": "",
                        "links": [],
                        "confidence": "candidate",
                    }
                )
    return out


PLAN_DIRS = (
    "docs/architecture/misc/roadmap",
    "docs/architecture/misc/audit",
)


def load_plan_candidates(root: Path) -> list:
    """路线/审计文档里的待办类小节候选（散文提取，未分类）。

    为什么补这一层（2026-10-22）：统一清单原先只扫**交接件**
    （`docs/sessions/handoff-*.md`）⇒ 路线正典里不在 FINAL-ROADMAP §5 的
    那几份（REDUNDANCY-FLAT-MISALIGN 的 P0「修裁判」段、FOLLOWUP-TASKS 的
    A~F 组、BLUEPRINT-EVO-DEFECT 的裁决表）与**审计类文档**里的「仍开项」
    从未进入分诊队列 ⇒ 「统一」名不副实。

    口径与交接件层**完全一致**（同一套小节关键词与列表提取器）：
    提出来的只是**候选**，不自动晋升为台账条目（§0 铁律 3）。
    """
    out = []
    for rel_dir in PLAN_DIRS:
        base = root / rel_dir
        if not base.exists():
            continue
        for path in sorted(base.rglob("*.md")):
            try:
                lines = path.read_text(encoding="utf-8").splitlines()
            except (OSError, UnicodeDecodeError):
                continue
            rel = str(path.relative_to(root))
            for level, title, body in markdown_sections(lines):
                if level == 0 or not any(k in title for k in TODO_SECTION_KEYWORDS):
                    continue
                for lineno, text in iter_candidates(body, 0):
                    cleaned = clean_item(text)
                    if len(cleaned) < 8:
                        continue
                    if re.fullmatch(r"(见|参见|详见|略|同上)\s*§?\s*\d*(\.\d+)*", cleaned):
                        continue
                    out.append(
                        {
                            "tier": "plan",
                            "uid": f"plan:{rel}#{lineno}",
                            "id": None,
                            "title": cleaned[:220],
                            "status": "candidate",
                            "priority": "unset",
                            "owner": rel,
                            "source": rel,
                            "loc": f"line {lineno} (## {title})",
                            "evidence": "",
                            "links": [],
                            "confidence": "candidate",
                        }
                    )
    return out


def classify_candidates(candidates: list, known: list) -> tuple:
    """把交接件候选分三类：linked（已指到台账 id）/ dup（与已知条目同题）/ unregistered（未入账）。

    判定顺序：先看正文里是否出现**已知的台账 id**（精确 token 匹配），
    再看标题相似度（字符二元组 Jaccard >= SIM_THRESHOLD）。
    两者都不中 ⇒ 未入账 ⇒ 进分诊队列（**不自动登记**）。
    """
    id_tokens = {}
    for t in known:
        if t["tier"] == "todo" and t.get("id"):
            id_tokens[t["id"]] = t["uid"]

    linked, dup, unregistered = [], [], []
    closed = 0
    for cand in candidates:
        text = cand["title"]
        # ① 已闭环的候选不是待办（别窗写「已完成/已修/已闭环」或用删除线标掉）
        if any(m in text for m in ("已完成", "已修", "已闭环", "已关闭", "已退场", "已落地", "已并入")) or text.lstrip().startswith("~~"):
            closed += 1
            continue
        hit = None
        for tid, uid in id_tokens.items():
            if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(tid) + r"(?![A-Za-z0-9_-])", text):
                hit = uid
                break
        if hit:
            cand = dict(cand)
            cand["links"] = [hit]
            cand["confidence"] = "linked"
            cand["uid"] = hit  # 指向同一件事，不另计一条
            linked.append(cand)
            continue
        best_uid, best_score = None, 0.0
        for t in known:
            # 同题异形：台账标题常带长括注或英文 id，交接件正文只写中文简称
            # ⇒ 比「标题 + 证据摘录」，并另用「前导短语」做包含判定
            corpus = t["title"] + ((" " + t["evidence"][:200]) if t.get("evidence") else "")
            score = similarity(text, corpus)
            head, cand_lead = lead(t["title"]), lead(text)
            known_norm = norm(t["title"])
            cand_norm = norm(text)
            if head and len(head) >= 4 and (
                head == cand_lead
                or head in cand_norm
                or (len(cand_lead) >= 4 and cand_lead in known_norm)
            ):
                score = max(score, 0.9)
            if score > best_score:
                best_uid, best_score = t["uid"], score
        if best_uid and best_score >= SIM_THRESHOLD:
            cand = dict(cand)
            cand["links"] = [best_uid]
            cand["confidence"] = "probable-duplicate"
            cand["uid"] = best_uid
            cand["similarity"] = round(best_score, 3)
            dup.append(cand)
            continue
        unregistered.append(cand)
    return linked, dup, dedupe_queue(unregistered), closed


def lead(text: str) -> str:
    """取标题的「前导短语」：截到第一个括号/冒号之前（台账标题常带长括注，交接件正文只写简称）。"""
    m = re.split(r"[（(：:]", text, maxsplit=1)[0]
    return norm(m)


def source_date(rel: str) -> str:
    """从交接件文件名取日期（YYYY-MM-DD 或 YYYYMMDD），取不到返回空串。"""
    base = rel.rsplit("/", 1)[-1]
    m = re.search(r"(20\d{2})-?(\d{2})-?(\d{2})", base)
    if not m:
        return ""
    return f"{m.group(1)}-{m.group(2)}-{m.group(3)}"


def dedupe_queue(items: list) -> list:
    """分诊队列去噪：同一件事（归一化标题相同）只留一条，其余出处并进 evidence。"""
    merged = {}
    order = []
    for it in items:
        key = norm(it["title"])
        if key in merged:
            first = merged[key]
            first["evidence"] = (first.get("evidence") or "") + f" ｜同题出处：{it['source']} {it['loc']}"
            first.setdefault("also_seen_in", []).append(f"{it['source']} {it['loc']}")
            continue
        merged[key] = it
        order.append(key)
    out = [merged[k] for k in order]
    out.sort(key=lambda x: (source_date(x["source"]), x["source"]), reverse=True)
    return out


def build_model(root: Path) -> dict:
    """汇总模型：各层条目 + 去重映射 + 分诊队列 + 源健康。"""
    todo = load_todo(root)
    defects = load_open_defects(root)
    roadmap = load_roadmap(root)
    features = load_feature_map(root)
    decisions = load_decisions(root)
    audits = load_audit(root)

    known = todo + defects + roadmap + features + decisions + audits
    handoff_cands = load_handoff_candidates(root)
    plan_cands = load_plan_candidates(root)
    candidates = handoff_cands + plan_cands
    linked, dup, unregistered, closed_skipped = classify_candidates(candidates, known)

    # 去重映射：roadmap 的 "A5 = N-4" 之类 ⇒ 同一件事
    alias_map = {}
    for t in roadmap:
        for link in t["links"]:
            alias_map[t["uid"]] = link

    # 缺陷行的归属列可能指向排期项（≈ B5）⇒ 同一件事
    defect_links = {}
    for d in defects:
        # 归属信息可能落在「归属列」或「证据文本」两处（缺陷入口重排后位置变过）⇒ 两处都扫
        haystack = f"{d.get('owner') or ''} {d.get('evidence') or ''} {d.get('title') or ''}"
        for m in re.finditer(r"(?<![A-Za-z0-9])([A-E]\d{1,2})(?![A-Za-z0-9])", haystack):
            rid = f"roadmap:{m.group(1)}"
            if any(t["uid"] == rid for t in roadmap):
                defect_links[d["uid"]] = rid
                break

    counts = {
        "todo_total": len(todo),
        "todo_pending": sum(1 for t in todo if t["status"] == "pending"),
        "todo_in_progress": sum(1 for t in todo if t["status"] == "in_progress"),
        "defects_open": len(defects),
        "roadmap_open": len(roadmap),
        "feature_open": sum(1 for t in features if t["tier"] == "feature"),
        "decisions_open": len(decisions),
        "handoff_candidates": len(candidates),
        "handoff_linked": len(linked),
        "handoff_probable_dup": len(dup),
        "handoff_unregistered": len(unregistered),
        "handoff_closed_skipped": closed_skipped,
        "handoff_only_candidates": len(handoff_cands),
        "plan_candidates": len(plan_cands),
        "plan_unregistered": sum(1 for c in unregistered if c.get("tier") == "plan"),
        "audit_red": len(audits),
    }

    # 并集：台账 + 排期/特性/缺陷中**未与其它层重合**的条目
    merged_ids = set()
    for t in known:
        merged_ids.add(t["uid"])
    # 同义合并：roadmap 的 alias 指向 feature ⇒ 只算一条
    merged_ids -= set(alias_map.keys())
    # 缺陷指向排期 ⇒ 只算一条
    merged_ids -= set(defect_links.keys())

    sources_health = []
    for rel in (TODO_REL, DEFECTS_REL, ROADMAP_REL, FEATURE_REL):
        p = root / rel
        sources_health.append(
            {"source": rel, "exists": p.exists(), "bytes": p.stat().st_size if p.exists() else 0}
        )
    for rel_dir in PLAN_DIRS:
        p = root / rel_dir
        n_files = len(list(p.rglob("*.md"))) if p.exists() else 0
        sources_health.append(
            {"source": rel_dir + "/*.md", "exists": p.exists(), "bytes": n_files}
        )

    return {
        "todo": todo,
        "defects": defects,
        "roadmap": roadmap,
        "features": features,
        "decisions": decisions,
        "audits": audits,
        "candidates_linked": linked,
        "candidates_dup": dup,
        "candidates_unregistered": unregistered,
        "alias_map": alias_map,
        "defect_links": defect_links,
        "counts": counts,
        "union_size": len(merged_ids),
        "sources_health": sources_health,
    }


# ── 渲染 ─────────────────────────────────────────────────────────────────────
def render_yaml(model: dict) -> str:
    """机读产物（确定性：键排序、无时间戳）。"""
    doc = {
        "meta": {
            "schema": "unified-tasks/1",
            "generator": "plugins/scripts/ops/nt_unified_tasks.py",
            "canonical_source": "TODO.yml",
            "dedupe_rule": "并集去重：同一件事只算一次（排期项与台账项指向同一批工作时不相加）",
            "counts": model["counts"],
            "union_size": model["union_size"],
            "sources_health": model["sources_health"],
        },
        "tasks": {
            "todo": model["todo"],
            "defects": model["defects"],
            "roadmap": model["roadmap"],
            "features": model["features"],
            "decisions": model["decisions"],
            "audit": model["audits"],
        },
        "dedupe": {
            "roadmap_alias_to_feature": model["alias_map"],
            "defect_to_roadmap": model["defect_links"],
            "handoff_linked_count": model["counts"]["handoff_linked"],
            "handoff_probable_duplicate_count": model["counts"]["handoff_probable_dup"],
        },
        "triage_queue": {
            "note": "交接文档散文里未入账的候选：机器只给候选，登记是人的裁决动作",
            "items": model["candidates_unregistered"],
        },
    }
    return yaml.safe_dump(doc, allow_unicode=True, sort_keys=True, width=100)


STATUS_WORD = {
    "pending": "未开始",
    "in_progress": "进行中",
    "open": "未开始",
    "needs-decision": "需裁决",
    "candidate": "候选",
    "done": "已完成",
}


def render_md(model: dict) -> str:
    """人读产物。"""
    c = model["counts"]
    lines = []
    lines.append("# 统一任务清单（全域交接文档 + 路线/审计文档 + 遗留缺陷 + 排期正典 + TODO.yml 台账）")
    lines.append("")
    lines.append("> 本文件是**生成物**（`plugins/scripts/ops/nt_unified_tasks.py`），不要手改。")
    lines.append("> 改判据改生成器再重跑；`--check` 是门（产物与源不一致 ⇒ rc=1）。")
    lines.append("")
    lines.append("## 0. 口径与铁律")
    lines.append("")
    lines.append("1. **唯一任务数据源仍是 `TODO.yml`** —— 本清单是**视图**，不替代正典。")
    lines.append("2. **并集不是相加** —— 遗留缺陷入口、排期正典与特性级清单**指向同一批工作**")
    lines.append("   （依据 `docs/sessions/OPEN-DEFECTS.md` §去重说明）⇒ 下面每个数都标了口径。")
    lines.append("3. **散文提取不自动晋升** —— 交接/路线/审计文档正文里的待办是自由散文，机器只给候选；")
    lines.append("   候选一律进 §5 分诊队列，**登记进台账是人的裁决动作**。")
    lines.append("")
    lines.append("## 1. 总量（按口径分列，不要横向相加）")
    lines.append("")
    lines.append("| 口径 | 数量 | 说明 |")
    lines.append("|---|---:|---|")
    lines.append(f"| 台账在账（TODO.yml 全部） | {c['todo_total']} | 其中待办 {c['todo_pending']} / 进行中 {c['todo_in_progress']} |")
    lines.append(f"| 遗留缺陷入口未关闭 | {c['defects_open']} | `OPEN-DEFECTS.md`「待处理」表内未标已修的行 |")
    lines.append(f"| 排期正典未完成（批次 A~E） | {c['roadmap_open']} | `FINAL-ROADMAP` §5，去掉已标完成行 |")
    lines.append(f"| 特性级清单未完成（第 1 部分） | {c['feature_open']} | `FEATURE-MAP-TASKS` 第 1 部分 |")
    lines.append(f"| 需裁决项（排期 + 特性两侧） | {c['decisions_open']} | 需项目所有者裁决，agent 不能自裁 |")
    lines.append(f"| 架构审计非绿门 | {c['audit_red']} | 跑仓内既有判据的结果（快照，带 HEAD sha）⇒ 权威值看 CI |")
    lines.append(f"| **去重后并集** | **{model['union_size']}** | 同一件事只算一次；映射见 §4 |")
    lines.append("")
    lines.append("## 2. 台账（TODO.yml，唯一真源）")
    lines.append("")
    lines.append("| 优先级 | id | 状态 | 标题 |")
    lines.append("|---|---|---|---|")
    prio_order = {"high": 0, "medium": 1, "low": 2, "unset": 3}
    for t in sorted(
        model["todo"],
        key=lambda x: (prio_order.get(x.get("priority"), 9), x.get("id") or ""),
    ):
        lines.append(
            f"| {t.get('priority')} | `{t.get('id')}` | {STATUS_WORD.get(t['status'], t['status'])} | {t['title'][:90]} |"
        )
    lines.append("")
    lines.append("## 3. 排期正典与遗留缺陷入口（未关闭项）")
    lines.append("")
    lines.append("| 层 | id | 标题 | 归属/裁决 | 出处 |")
    lines.append("|---|---|---|---|---|")
    for group, label in (
        (model["defects"], "缺陷"),
        (model["roadmap"], "排期"),
        (model["features"], "特性"),
        (model["decisions"], "需裁决"),
        (model["audits"], "审计"),
    ):
        for t in group:
            lines.append(
                f"| {label} | `{t.get('id')}` | {t['title'][:70]} | {str(t.get('owner'))[:40]} | `{t['source']}` |"
            )
    lines.append("")
    lines.append("## 4. 去重映射（同一件事只算一次）")
    lines.append("")
    if model["alias_map"]:
        lines.append("| 排期项 | 同一件事的特性级 id |")
        lines.append("|---|---|")
        for k, v in sorted(model["alias_map"].items()):
            lines.append(f"| `{k}` | `{v}` |")
    else:
        lines.append("（本次未发现排期项与特性级 id 的显式等价）")
    lines.append("")
    if model["defect_links"]:
        lines.append("| 缺陷项 | 指向的排期项 |")
        lines.append("|---|---|")
        for k, v in sorted(model["defect_links"].items()):
            lines.append(f"| `{k}` | `{v}` |")
    else:
        lines.append("（本次未发现缺陷项映射到排期项）")
    lines.append("")
    lines.append("## 5. 未入账分诊队列（交接件与路线/审计文档散落的候选）")
    lines.append("")
    lines.append(
        f"待办类小节共抽出 {c['handoff_candidates']} 条候选"
        f"（交接件 {c.get('handoff_only_candidates', 0)} 条 ＋ "
        f"路线/审计文档 {c.get('plan_candidates', 0)} 条）："
        f"已指到台账 id {c['handoff_linked']} 条、"
        f"与在账条目同题（机器判）{c['handoff_probable_dup']} 条、"
        f"**未入账 {c['handoff_unregistered']} 条**"
        f"（其中路线/审计文档来源 {c.get('plan_unregistered', 0)} 条）；"
        f"另有 {c.get('handoff_closed_skipped', 0)} 条候选自带「已完成/已闭环」标记 ⇒ 已剔除。"
    )
    lines.append("")
    by_month = {}
    for c_ in model["candidates_unregistered"]:
        key = c_["source"].split("/")[2] if len(c_["source"].split("/")) > 2 else "其它"
        by_month[key] = by_month.get(key, 0) + 1
    lines.append("按出处月份分布：")
    lines.append("")
    lines.append("| 月份 | 未入账候选数 |")
    lines.append("|---|---:|")
    for k in sorted(by_month):
        lines.append(f"| {k} | {by_month[k]} |")
    lines.append("")
    lines.append("最近出处的前 60 条（同题已合并，全量见机读产物 `unified-tasks.yml` 的 `triage_queue`）：")
    lines.append("")
    lines.append("| 出处 | 候选 |")
    lines.append("|---|---|")
    for c_ in model["candidates_unregistered"][:60]:
        lines.append(f"| `{c_['source']}` | {c_['title'][:150]} |")
    if len(model["candidates_unregistered"]) > 60:
        lines.append(f"| … | 其余 {len(model['candidates_unregistered']) - 60} 条见机读产物 |")
    lines.append("")
    lines.append("## 6. 源健康（文件在否）")
    lines.append("")
    lines.append("| 源 | 在 | 字节 |")
    lines.append("|---|---|---:|")
    for s in model["sources_health"]:
        lines.append(f"| `{s['source']}` | {'是' if s['exists'] else '否'} | {s['bytes']} |")
    lines.append("")
    return "\n".join(lines)


# ── 写出前指针自检（fail-closed）──────────────────────────────────────────────
# 判据与仓内既有文档指针门（plugins/scripts/ops/nt_doc_pointer_gate.py）同口径：
# 只认「仓内已知顶层目录前缀 + 相对路径 + 文档类扩展名」形态的指针。
# 为什么要有这道自检：本仓已出现过「生成器写死了已搬走的目录层级 ⇒ 每次重建都把
# 死链写进产物，而文档指针门只扫正典文档集 ⇒ 没人发现」（见 nt_topology.py）。
# ⇒ 产物落盘前自己点名，死链就不落盘（宁可停在旧版，也不写进一份带死链的清单）。
#
# 与本文件已有的 `--check` 门是**两件事**：--check 判「产物与源不一致（新鲜度）」，
# 本自检判「产物里的指针还活着（存活度）」⇒ 判据分开，不合并。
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

    机读产物里的路径指针住在字符串值里（例：`source: docs/.../x.md`）⇒ 必须一并判。
    """
    data = None
    try:
        data = json.loads(text)
    except ValueError:
        if not _looks_structured(text):
            return []
        try:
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


# ── 模式 ─────────────────────────────────────────────────────────────────────
def write_outputs(root: Path, model: dict) -> tuple:
    """写出产物，返回 (已写清单, 死链清单)。

    写出前先做指针自检：任一产物含死链 ⇒ **两份都不落盘**（fail-closed）
    ⇒ 此时死链清单非空、已写清单为空。
    """
    texts = {OUT_YML_REL: render_yaml(model), OUT_MD_REL: render_md(model)}
    bad = []
    for rel, text in texts.items():
        for p in dead_doc_pointers(text, root):
            bad.append((rel, p))
    if bad:
        print("[unified-tasks] FAIL —— 产物含死链，已拒绝落盘：")
        for rel, p in bad:
            print("  x %s -> %s" % (rel, p))
        return [], bad
    written = []
    for rel, text in texts.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8")
            written.append(rel)
    return written, []


def check_outputs(root: Path) -> int:
    """门：产物必须与源一致（不一致 ⇒ rc=1，不写文件）。"""
    model = build_model(root)
    problems = []
    for rel, text in ((OUT_YML_REL, render_yaml(model)), (OUT_MD_REL, render_md(model))):
        path = root / rel
        if not path.exists():
            problems.append(f"缺产物：{rel}")
            continue
        cur = path.read_text(encoding="utf-8")
        if cur != text:
            problems.append(f"产物与源不一致（需重跑生成器）：{rel}")
    for p in problems:
        sys.stderr.write(f"FAIL: {p}\n")
    if problems:
        return 1
    print(
        "OK —— 统一任务清单与源一致 "
        f"（台账 {model['counts']['todo_total']} / 并集 {model['union_size']} / "
        f"分诊队列 {model['counts']['handoff_unregistered']}）"
    )
    return 0


# ── 自证（证明本门会失败）────────────────────────────────────────────────────
def selftest() -> int:
    """合成夹具自证：四类判据各自能判红，且解析口径符合预期。"""
    failures = []

    def check(name: str, cond: bool, detail: str = "") -> None:
        if cond:
            print(f"  OK: {name}")
        else:
            failures.append(name)
            print(f"  FAIL: {name} {detail}")

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)

        # 夹具 1：台账 2 条
        (root / TODO_REL).parent.mkdir(parents=True, exist_ok=True)
        (root / TODO_REL).write_text(
            "meta:\n  total_items: 2\nitems:\n"
            "- id: alpha-one\n  title: 第一个待办条目\n  status: pending\n  priority: high\n"
            "- id: beta-two\n  title: 第二个待办条目\n  status: pending\n  priority: low\n",
            encoding="utf-8",
        )
        todo = load_todo(root)
        check("台账解析出 2 条", len(todo) == 2, f"实际 {len(todo)}")
        check("台账 uid 带层前缀", todo[0]["uid"] == "todo:alpha-one", todo[0]["uid"])

        # 夹具 2：缺陷入口 2 行，其中 1 行标已修 ⇒ 只应留 1
        (root / DEFECTS_REL).parent.mkdir(parents=True, exist_ok=True)
        (root / DEFECTS_REL).write_text(
            "# OPEN-DEFECTS\n\n### 待处理\n\n"
            "| 缺陷 | 归属 | 可否现在做 |\n|---|---|---|\n"
            "| P1-13 测试隔离 | 无排期项 | 可以 |\n"
            "| P1-6 上下文装配 | 约 D6 | 已修 |\n\n"
            "## P0\n\n别的节不该被收进来\n",
            encoding="utf-8",
        )
        defects = load_open_defects(root)
        check("缺陷入口只收未关闭行", len(defects) == 1, f"实际 {len(defects)}")
        check("缺陷 id 解析正确", defects and defects[0]["id"] == "P1-13")

        # 夹具 3：排期 1 行未完成 + 1 行已完成；特性 1 行未完成；等价关系 A5 = N-4
        (root / ROADMAP_REL).parent.mkdir(parents=True, exist_ok=True)
        (root / ROADMAP_REL).write_text(
            "# R\n\n### 批次 A\n\n| 状态 | 任务 | 裁决 |\n|---|---|---|\n"
            "| 未完成 | A5 = N-4 接线 | 待办 |\n"
            "| 完成 | A6 改判 | 已执行 |\n",
            encoding="utf-8",
        )
        (root / FEATURE_REL).write_text(
            "# F\n\n## 第 1 部分\n\n## 批次 A\n\n| ID | 特性 | 来源 | 落点 | 验收 | 状态 |\n|---|---|---|---|---|---|\n"
            "| **N-4** | skill policy 接线 | 规范 | x.rs | 验收 | 未完成 |\n"
            "| **N-5** | claims 数字 | kev | y.py | 验收 | 完成 |\n",
            encoding="utf-8",
        )
        roadmap = load_roadmap(root)
        features = load_feature_map(root)
        check("排期只收未完成行", len(roadmap) == 1, f"实际 {len(roadmap)}")
        check("特性只收未完成行", len(features) == 1, f"实际 {len(features)}")
        check("等价关系 A5=N-4 被记下", roadmap and roadmap[0]["links"] == ["feature:N-4"])

        # 夹具 4：交接件候选分三类
        (root / SESSIONS_REL / "2026-10").mkdir(parents=True, exist_ok=True)
        (root / SESSIONS_REL / "2026-10" / "handoff-x.md").write_text(
            "# H\n\n## 5. 下一步\n\n"
            "- 见 `alpha-one` 的收口\n"
            "- 第一个待办条目 需要补验收判据\n"
            "- 全新的一件事：把指标面板接到运行时\n",
            encoding="utf-8",
        )
        known = todo + defects + roadmap + features
        cands = load_handoff_candidates(root)
        linked, dup, unreg, closed_n = classify_candidates(cands, known)
        check("候选全部被抽出", len(cands) == 3, f"实际 {len(cands)}")
        check("指到台账 id ⇒ linked", len(linked) == 1, f"实际 {len(linked)}")
        check("同题 ⇒ probable-duplicate", len(dup) == 1, f"实际 {len(dup)}")
        check("未入账 ⇒ 进分诊队列", len(unreg) == 1, f"实际 {len(unreg)}")
        check("已闭环候选被剔除", closed_n == 0, f"实际 {closed_n}")

        # 夹具 4b：路线/审计文档里的待办小节**也要进分诊队列**（2026-10-22 补的层）
        plan_dir = root / PLAN_DIRS[0]
        plan_dir.mkdir(parents=True, exist_ok=True)
        (plan_dir / "R.md").write_text(
            "# 路线\n\n## 下一步\n\n"
            "- 修裁判：把恒 PASS 的分层检查改成能判红\n"
            "\n## 设计说明\n\n"
            "- 另一节（不含待办关键词）不该被收进来\n",
            encoding="utf-8",
        )
        plan_cands = load_plan_candidates(root)
        check("路线文档的待办小节被抽出", len(plan_cands) == 1, f"实际 {len(plan_cands)}")
        check(
            "路线候选 tier=plan",
            plan_cands and plan_cands[0].get("tier") == "plan",
            str(plan_cands[:1]),
        )
        _, _, unreg_plan, _ = classify_candidates(plan_cands, known)
        check("路线候选进未入账分诊队列", len(unreg_plan) == 1, f"实际 {len(unreg_plan)}")

        # 夹具 5：门必须能判红（产物被篡改 ⇒ check rc=1）
        model = build_model(root)
        written, bad = write_outputs(root, model)
        check("产物新鲜时无死链", bad == [], f"bad={bad}")
        check("产物新鲜时已写出", len(written) == 2, f"written={written}")
        rc_ok = check_outputs(root)
        check("产物新鲜时 check 通过", rc_ok == 0, f"rc={rc_ok}")
        md_path = root / OUT_MD_REL
        md_path.write_text(md_path.read_text(encoding="utf-8") + "\n篡改一行\n", encoding="utf-8")
        rc_bad = check_outputs(root)
        check("产物被篡改时 check 判红", rc_bad != 0, f"rc={rc_bad}")
        md_path.unlink()
        rc_missing = check_outputs(root)
        check("产物缺失时 check 判红", rc_missing != 0, f"rc={rc_missing}")

        # 夹具 6：写出前指针自检（死链必须被抓住；活链与散文不得误判）
        (root / "docs" / "live").mkdir(parents=True, exist_ok=True)
        (root / "docs" / "live" / "ok.md").write_text("x\n", encoding="utf-8")
        live_rel = "docs/live/ok.md"
        dead_rel = "docs/live/gone.md"
        check("活链不判死", dead_doc_pointers(f"见 `{live_rel}`。", root) == [])
        check("死链被判出", dead_doc_pointers(f"见 `{dead_rel}`。", root) == [dead_rel])
        check("散文里的目录名不误判", dead_doc_pointers("见 `docs/live`。", root) == [])
        check("通配不算指针", dead_doc_pointers("扫 `docs/live/*.md`。", root) == [])
        check(
            "机读产物里的死链被判出",
            dead_doc_pointers(yaml.safe_dump({"source": dead_rel}), root) == [dead_rel],
        )
        check(
            "机读产物里的活链不误判",
            dead_doc_pointers(yaml.safe_dump({"source": live_rel}), root) == [],
        )
        # 端到端：产物含死链 ⇒ write_outputs 拒绝落盘（不写任何一份产物）
        write_outputs(root, model)  # 先把产物补回（前面那条用例把它删了）
        bad_model = json.loads(json.dumps(model, ensure_ascii=False))
        bad_model["defects"][0]["source"] = dead_rel
        yml_path = root / OUT_YML_REL
        md_path2 = root / OUT_MD_REL
        before = (yml_path.read_text(encoding="utf-8"), md_path2.read_text(encoding="utf-8"))
        w2, b2 = write_outputs(root, bad_model)
        check("含死链 ⇒ 拒绝落盘", w2 == [] and len(b2) >= 1, f"written={w2} bad={b2}")
        check(
            "含死链 ⇒ 旧产物原样保留",
            (yml_path.read_text(encoding="utf-8"), md_path2.read_text(encoding="utf-8")) == before,
        )

    if failures:
        sys.stderr.write(f"自证失败 {len(failures)} 条：{failures}\n")
        return 1
    print("自证通过（6 类判据 + 指针自检 9 条各自判红）")
    return 0


def main(argv: list) -> int:
    ap = argparse.ArgumentParser(description="统一任务清单生成器")
    ap.add_argument("--check", action="store_true", help="门：产物与源不一致则 rc=1（只读）")
    ap.add_argument("--selftest", action="store_true", help="自证：证明本门会失败")
    ap.add_argument("--root", default=None, help="仓根目录（默认按脚本位置推断）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parents[3]
    if not (root / TODO_REL).exists():
        sys.stderr.write(f"BLOCKED —— 找不到 {TODO_REL}（root={root}）\n")
        return 2

    if args.check:
        return check_outputs(root)

    model = build_model(root)
    written, bad = write_outputs(root, model)
    c = model["counts"]
    if bad:
        sys.stderr.write("FAIL —— 产物含死链，已拒绝落盘（见上；退出码非 0）\n")
        return 1
    print(
        f"已生成：{', '.join(written) if written else '（内容未变，未写）'} "
        f"—— 台账 {c['todo_total']} / 并集 {model['union_size']} / "
        f"未入账分诊 {c['handoff_unregistered']}（交接件候选 {c['handoff_candidates']}）"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
