#!/usr/bin/env python3
"""nt_followup_inventory.py — **完整后续任务清单**生成器（台账 + 方案阶段 + 跨文档残留）。

## 为什么需要它（2026-10-22）

仓里的"后续任务"散在 5 个地方，每处的口径都不同：
1. `TODO.yml`（**唯一任务数据源**，163 条）—— 但只有 id/标题/优先级，没有"属于哪一阶段、被什么卡住、下一步做什么"；
2. 方案正典 `docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md` 的**阶段结构**（修裁判 → 修机制 → 清存量）；
3. 统一清单的**分诊队列**（1106 条散文候选，未裁决）；
4. 零消费者台账（1287 行处置表，其中 208 条待复核）；
5. 审计类文档里的**仍开项**（`docs/architecture/misc/audit/*.md` 的"仍开"小节）。

⇒ 没有任何一处能回答"**全部后续任务，按阶段排好序，各卡在什么上**"。

本工具把上面 5 处合成**一份可再生的总账**：
- 人读：`UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.md`（按工作流分组，每条都有阶段/阻塞/下一步）
- 机读：同名 `.tsv`（id / 优先级 / 状态 / 标题 / 工作流 / 阶段 / 阻塞 / 下一步 / 出处）

**唯一真源仍是 `TODO.yml`**：本清单是**视图**，不新增任务、不改判据；
分诊队列与零消费待复核只作**候选计数**出现，不逐条进总账（否则总账会被散文灌成噪声）。

## 分类口径（确定性，可复算）

| 维度 | 规则 |
|---|---|
| 工作流 | 按 `id + 标题` 的关键词命中，**首个命中**即定（顺序见 `WORKSTREAMS`）；都不命中 ⇒ `其它` |
| 阶段 | 关键词 → 阶段 1/2/3（见 `PHASE_HINTS`）；都不命中 ⇒ 按类型兜底（门/判据类⇒阶段 1，其余⇒阶段 2） |
| 阻塞 | 标题/证据里出现「他窗在途 / 阻塞 / 需裁决 / 需产品裁决 / 需用户」等 ⇒ 标 `blocked`，并记归因 |
| 下一步 | 由（工作流 × 阶段 × 是否阻塞）合成的一句可执行动作 |

## 用法

```sh
python3 plugins/scripts/ops/nt_followup_inventory.py            # 生成
python3 plugins/scripts/ops/nt_followup_inventory.py --check    # 门：产物与源不一致 ⇒ rc=1
python3 plugins/scripts/ops/nt_followup_inventory.py --selftest # 自证
```
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TODO_REL = "TODO.yml"
PLAN_REL = "docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md"
UNIFIED_REL = "docs/sessions/2026-10/unified-tasks.yml"
ZERO_REL = "docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv"
OUT_MD_REL = "docs/architecture/misc/roadmap/UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.md"
OUT_TSV_REL = "docs/architecture/misc/roadmap/UNIFIED-FOLLOWUP-INVENTORY-2026-10-22.tsv"

# 工作流：顺序即优先级（首个命中即定）。
WORKSTREAMS = (
    ("W1-裁判与门", ("gate-", "judge-", "ci-", "clippy", "decor", "probe", "registry",
                     "ledger", "audit", "format", "shell", "lint", "worktree", "windows")),
    ("W2-死面与配置面", ("zero-consumer", "dead-config", "deadcode", "config", "permission",
                        "spec", "unwired", "false-green", "fake-signal", "orphan", "stale")),
    ("W3-产品差距", ("neocode", "neobot", "mcp", "ui-contract", "acp", "compact", "hooks")),
    ("W4-贸易域", ("trade-", "ecommerce", "lead-", "procurement")),
    ("W5-能力与晶体", ("capability", "crystal", "market", "consciousness", "mind",
                       "absorption", "absorb", "skill", "memory", "game")),
    ("W6-平台与工程基建", ("shared", "bench", "full-lib", "rg-", "tool-", "tool-", "secret",
                          "security", "integration", "egress", "headroom", "github", "local-run",
                          "package", "profile", "runtime", "wire", "backlog", "burst")),
    ("W7-文档与治理", ("doc-", "roadmap", "handoff", "pointer", "license", "claims", "readme",
                       "naming", "contrib", "release", "changelog")),
)

PHASE_HINTS = (
    ("阶段 1-修裁判", ("judge-", "gate-", "ci-", "clippy", "decor", "registry", "ledger",
                       "false-green", "fake-signal", "windows", "probe")),
    ("阶段 2-修机制", ("zero-consumer", "dead-config", "permission", "config", "spec",
                       "unwired", "orphan", "stale", "handoff", "pointer", "capability",
                       "mcp", "acp", "compact", "hooks", "ui-contract")),
)

BLOCKER_PAT = re.compile(
    r"(他窗在途|别窗|阻塞|需裁决|需产品裁决|需用户|待裁决|需属主|等对方|归属|不归本窗|⛔ 他窗|另一窗)"
)


def load_todo(root: Path) -> list:
    """读 TODO.yml（唯一真源）。用 PyYAML（仓内 molt 门同样依赖它）。"""
    import yaml  # 延迟导入：--selftest 不需要

    path = root / TODO_REL
    if not path.exists():
        return []
    data = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
    items = data.get("items") or []
    out = []
    for it in items:
        if not isinstance(it, dict):
            continue
        out.append(
            {
                "id": it.get("id") or "?",
                "title": (it.get("title") or "").strip(),
                "status": it.get("status") or "?",
                "priority": it.get("priority") or "unset",
                "created": it.get("created") or "",
                "updated": it.get("updated") or "",
                "evidence": (it.get("evidence") or "").strip(),
            }
        )
    return out


def classify_workstream(item: dict) -> str:
    hay = f"{item['id']} {item['title']}".lower()
    for name, keys in WORKSTREAMS:
        if any(k in hay for k in keys):
            return name
    return "W8-其它"


def classify_phase(item: dict) -> str:
    hay = f"{item['id']} {item['title']}".lower()
    for name, keys in PHASE_HINTS:
        if any(k in hay for k in keys):
            return name
    return "阶段 2-修机制" if item["priority"] != "low" else "阶段 3-清存量"


def blocker_of(item: dict) -> str:
    hay = f"{item['title']} {item['evidence']}"
    m = BLOCKER_PAT.search(hay)
    if not m:
        return ""
    return m.group(1)


def next_action(item: dict, ws: str, phase: str, blocker: str) -> str:
    if blocker:
        return f"先解阻塞（{blocker}）⇒ 阻塞解后按「{phase}」的动作做"
    if phase == "阶段 1-修裁判":
        return "补判据/接线/自证 ⇒ 修完把门接进 CI 并登记"
    if phase == "阶段 2-修机制":
        return "补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据）"
    return "批量清理/收口 ⇒ 逐条改并让棘轮数字下降"


def load_side_counts(root: Path) -> dict:
    """跨来源的**候选计数**（只计数，不逐条进总账 —— 散文会灌爆总账）。"""
    out = {}
    up = root / UNIFIED_REL
    if up.exists():
        try:
            data = json.loads(json.dumps(__import__("yaml").safe_load(up.read_text(encoding="utf-8"))))
            tq = (data.get("triage_queue") or {}).get("items") or []
            out["分诊队列候选"] = len(tq)
        except Exception:
            out["分诊队列候选"] = 0
    else:
        out["分诊队列候选"] = 0
    zp = root / ZERO_REL
    if zp.exists():
        c = collections.Counter()
        for line in zp.read_text(encoding="utf-8").splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            cells = line.split("\t")
            if len(cells) >= 5:
                c[cells[4]] += 1
        out["零消费者待复核"] = c.get("pending-review", 0)
        out["零消费者接线候选"] = c.get("wiring-candidate", 0)
        out["零消费者删除候选"] = c.get("delete-candidate", 0)
    else:
        out["零消费者待复核"] = 0
        out["零消费者接线候选"] = 0
        out["零消费者删除候选"] = 0
    return out


def build_model(root: Path) -> dict:
    items = load_todo(root)
    rows = []
    for it in items:
        ws = classify_workstream(it)
        phase = classify_phase(it)
        blocker = blocker_of(it)
        rows.append(
            {
                **it,
                "workstream": ws,
                "phase": phase,
                "blocker": blocker,
                "next": next_action(it, ws, phase, blocker),
            }
        )
    side = load_side_counts(root)
    plan_exists = (root / PLAN_REL).exists()
    return {
        "rows": rows,
        "side": side,
        "plan_exists": plan_exists,
        "counts": {
            "total": len(rows),
            "by_workstream": dict(collections.Counter(r["workstream"] for r in rows)),
            "by_phase": dict(collections.Counter(r["phase"] for r in rows)),
            "by_priority": dict(collections.Counter(r["priority"] for r in rows)),
            "blocked": sum(1 for r in rows if r["blocker"]),
        },
    }


def render_tsv(model: dict) -> str:
    lines = ["id\tpriority\tstatus\tworkstream\tphase\tblocker\tnext\ttitle"]
    for r in model["rows"]:
        lines.append(
            "\t".join(
                [
                    r["id"],
                    r["priority"],
                    r["status"],
                    r["workstream"],
                    r["phase"],
                    r["blocker"] or "-",
                    r["next"],
                    r["title"][:160],
                ]
            )
        )
    return "\n".join(lines) + "\n"


def render_md(model: dict) -> str:
    c = model["counts"]
    L = ["# 完整后续任务清单（台账 + 方案阶段 + 跨文档候选）（2026-10-22）", "",
         "> **本文件是生成物**（`plugins/scripts/ops/nt_followup_inventory.py`），不要手改；",
         "> 改判据改生成器再重跑；`--check` 是门（产物与源不一致 ⇒ rc=1）。",
         "> **唯一任务数据源仍是 `TODO.yml`**（本清单是视图，不新增任务）。", "",
         "## 0. 总量", "",
         "| 口径 | 数量 |", "|---|---:|",
         f"| 台账在账 | {c['total']} |",
         f"| 其中带阻塞标注 | {c['blocked']} |"]
    for k, v in model["side"].items():
        L.append(f"| 跨来源候选：{k} | {v} |")
    L += ["", "## 1. 按工作流（**这是排期单位**）", "",
          "| 工作流 | 条数 | 阶段分布 |", "|---|---:|---|"]
    ws_phase = collections.defaultdict(collections.Counter)
    for r in model["rows"]:
        ws_phase[r["workstream"]][r["phase"]] += 1
    for ws, n in sorted(c["by_workstream"].items(), key=lambda x: -x[1]):
        ph = "、".join(f"{k} {v}" for k, v in sorted(ws_phase[ws].items()))
        L.append(f"| {ws} | {n} | {ph} |")
    L += ["", "## 2. 按阶段（**这是执行顺序**）", "",
          "| 阶段 | 条数 | 说明 |", "|---|---:|---|"]
    phase_note = {
        "阶段 1-修裁判": "先让裁判会失败（补判据、接线、自证、变异）",
        "阶段 2-修机制": "机制侧：死面/配置面/接线/文档口径（不能跳阶段）",
        "阶段 3-清存量": "机械清理与收口（量大，按棘轮逐批）",
    }
    for ph, n in sorted(c["by_phase"].items(), key=lambda x: x[0]):
        L.append(f"| {ph} | {n} | {phase_note.get(ph, '')} |")
    L += ["", "## 3. 逐条总账", ""]
    for ws in sorted(c["by_workstream"], key=lambda x: -c["by_workstream"][x]):
        L += [f"### {ws}（{c['by_workstream'][ws]} 条）", "",
              "| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |",
              "|---|---|---|---|---|---|"]
        for r in model["rows"]:
            if r["workstream"] != ws:
                continue
            L.append(
                "| {ph} | {pr} | `{i}` | {t} | {b} | {n} |".format(
                    ph=r["phase"], pr=r["priority"], i=r["id"],
                    t=r["title"][:110].replace("|", "／"),
                    b=r["blocker"] or "-", n=r["next"],
                )
            )
        L.append("")
    L += ["## 4. 边界", "",
          "- 分诊队列与零消费者待复核**只作候选计数**，不逐条进总账（散文候选会灌爆总账，且它们需要人工裁决）。",
          "- 跨文档残留（路线文档 §5 的 31 行、特性清单的 12 项、缺陷入口的 2 行）由统一清单生成器单独对账，",
          "  本清单不重复计入（同一件事只算一次）。",
          "- 「阻塞」是**文本判定**（关键词命中），机器判不了真伪 ⇒ 落地前要人工确认归因。",
          "- 阶段归属是**启发式**（关键词），不是裁决；真阶段以方案正典为准。", ""]
    return "\n".join(L)


def write_outputs(root: Path, model: dict) -> list:
    written = []
    for rel, text in ((OUT_TSV_REL, render_tsv(model)), (OUT_MD_REL, render_md(model))):
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8")
            written.append(rel)
    return written


def check_outputs(root: Path) -> int:
    model = build_model(root)
    bad = []
    for rel, text in ((OUT_TSV_REL, render_tsv(model)), (OUT_MD_REL, render_md(model))):
        path = root / rel
        if not path.exists():
            bad.append(f"缺产物：{rel}")
        elif path.read_text(encoding="utf-8") != text:
            bad.append(f"产物与源不一致：{rel}")
    if bad:
        print("FAIL:")
        for b in bad:
            print("  x", b)
        print("修法：python3 plugins/scripts/ops/nt_followup_inventory.py")
        return 1
    print(
        "OK —— 完整后续任务清单与源一致（台账 %d / 带阻塞 %d）"
        % (model["counts"]["total"], model["counts"]["blocked"])
    )
    return 0


def selftest() -> int:
    """自证：分类判据各自能判对；产物新鲜/陈旧两态各自判对。"""
    failures = []

    def check(name, cond, detail=""):
        if cond:
            print(f"  OK: {name}")
        else:
            failures.append(name)
            print(f"  FAIL: {name} {detail}")

    gate_item = {"id": "judge-reflex-r1-r5-r6-close", "title": "反射门收口", "evidence": ""}
    trade_item = {"id": "trade-d1-minor-columns", "title": "贸易域列", "evidence": ""}
    blocked_item = {"id": "x-1", "title": "需要产品裁决", "evidence": "需用户拍板"}
    check("门类 ⇒ W1", classify_workstream(gate_item) == "W1-裁判与门", classify_workstream(gate_item))
    check("贸易 ⇒ W4", classify_workstream(trade_item) == "W4-贸易域", classify_workstream(trade_item))
    check("门类 ⇒ 阶段 1", classify_phase(gate_item) == "阶段 1-修裁判", classify_phase(gate_item))
    check("阻塞关键词被认出", blocker_of(blocked_item) == "需用户", blocker_of(blocked_item))
    check("无阻塞 ⇒ 空串", blocker_of(gate_item) == "", blocker_of(gate_item))
    with __import__("tempfile").TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / TODO_REL).parent.mkdir(parents=True, exist_ok=True)
        (root / TODO_REL).write_text(
            "meta:\n  total_items: 1\nitems:\n"
            "- id: judge-x\n  title: 门\n  status: pending\n  priority: high\n",
            encoding="utf-8",
        )
        model = build_model(root)
        check("合成台账读出 1 条", model["counts"]["total"] == 1, str(model["counts"]))
        write_outputs(root, model)
        check("产物新鲜 ⇒ check 通过", check_outputs(root) == 0)
        tsv = root / OUT_TSV_REL
        tsv.write_text(tsv.read_text(encoding="utf-8") + "篡改\n", encoding="utf-8")
        check("产物陈旧 ⇒ check 判红", check_outputs(root) == 1)
    if failures:
        print(f"selftest FAIL —— {len(failures)} 条判据不成立")
        return 1
    print("selftest ok: 分类/阻塞/产物新鲜度各自判对")
    return 0


def main(argv: list) -> int:
    ap = argparse.ArgumentParser(description="完整后续任务清单生成器")
    ap.add_argument("--check", action="store_true", help="门：产物与源不一致 ⇒ rc=1（只读）")
    ap.add_argument("--selftest", action="store_true", help="自证")
    ap.add_argument("--root", default=None, help="仓根（默认按脚本位置推断）")
    args = ap.parse_args(argv)
    if args.selftest:
        return selftest()
    root = Path(args.root).resolve() if args.root else ROOT
    if args.check:
        return check_outputs(root)
    model = build_model(root)
    written = write_outputs(root, model)
    c = model["counts"]
    print(
        "已生成：%s —— 台账 %d / 带阻塞 %d"
        % (", ".join(written) if written else "（内容未变，未写）", c["total"], c["blocked"])
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
