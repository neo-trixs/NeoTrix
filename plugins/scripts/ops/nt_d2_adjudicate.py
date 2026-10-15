#!/usr/bin/env python3
"""nt_d2_adjudicate — D2 Wave-3 逐项三判器（接线 / 转规格 / 可删）。

# 为什么有这个工具

`docs/architecture/D2-WAVE23-TODO-2026-10-07.md` 原先给 Wave-3 的动作是
「逐目录批量删字段」。**那条方案已被现场读码否证**：`BackgroundConfig` 里这批
字段是 **interval 规格声明**，源码自带

    ⛔ **不要因为「门报死配置」就删它们** —— 删掉等于把「要实现什么」抹掉。

⇒ 批量删 61 个字段不会让系统更对，只会让**规格表变空白**。
本工具把「逐项三判」变成**可重复运行的取证过程**，而不是一次性的手工裁决。

# 三判的判据（每一条都必须有 file:line 证据，不接受推测）

| 判定 | 判据 | 处置 |
|---|---|---|
| `wire` 接线 | 存在 `handle_<name>` 函数或读点，但只是**没接到派发** | 在派发点加读点 + 单测 |
| `spec` 转规格 | 字段带「已声明未实现」「⛔ 不要删」类维护注释 | 字段保留；写 SPEC 条目进 DEBT-LEDGER |
| `review` 待人判 | 零读点，但**有描述性注释**（作者写了打算做什么，只是没实现） | 人读注释后判 spec / wire |
| `delete` 可删 | 字段**既无**读点、**又无**handler、**又无任何注释** | 删字段 + Default，⚠️ 必须逐条读码后再删 |

⚠️ 工具**只产出建议 + 证据**，不自动改代码。
理由：R-SCAN-1（扫描器告警须先读现场证实/证伪）——把「无 handler」当成
「可删」正是把假信号引进正确代码的路径。

## 三个实测出来的版本错误（保留作证，别重犯）

| 版本 | 缺陷 | 现象 | 修法 |
|---|---|---|---|
| v1 | 只按「无 handler + 无维护注释」判 delete | 把 `proxy_enabled` / `efe_epistemic_scale` / `enable_exploration` 全判 delete —— 而这三个字段的注释明写「✅ 已接线（2026-10-07）」 | 加**读点扫描**；`有读点 ⇒ 绝不判 delete` |
| v2 | 读点扫描把结构体字面量 `field: value`（Default impl）算成读点 | 39 个字段**全部**变成 `wire`，裁决表全绿且零信息量 | 区分**写**（`field:`/`field=`）与**读**（`.field` / 裸值传参） |
| v3 | 「无注释」判据太窄 | 把 `whale_interval_secs` 判 delete，而它的注释明写「每间隔运行一次 WHALE phase detection → optimize → evaluate → decide next phase」—— 那就是规格 | 带描述性注释而零读点 ⇒ 降级为 `review` 交人判 |

# 用法

    python3 scripts/ops/nt_d2_adjudicate.py --list        # 只列候选与判据
    python3 scripts/ops/nt_d2_adjudicate.py --json       # 机读
    python3 scripts/ops/nt_d2_adjudicate.py --config neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/config.rs

写操作：无（只读文件 + 打印）。审计按 R-SCAN-4。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys

# 字段注释里出现这些词 ⇒ 作者写了「这不能删 / 这是要实现什么」⇒ spec 候选。
SPEC_MARKERS = (
    "不要删",
    "未接线规格",
    "已声明但读者未实现",
    "功能已**声明**",
    "删掉等于把",
)

# interval 类字段：名字自带 _interval_secs / _interval_ms / _interval_hours。
INTERVAL_RE = re.compile(r"^\s*pub\s+(\w*(?:interval|ttl|timeout|age|window)\w*)\s*:\s*(.+?),\s*$")
PLAIN_FIELD_RE = re.compile(r"^\s*pub\s+(\w+)\s*:\s*(.+?),\s*$")

# 从字段名推出可能的 handler 名（去掉 _interval_secs / _interval_ms / _interval_hours 后缀）。
def handler_candidates(field: str) -> list[str]:
    stem = re.sub(r"_(interval|ttl|timeout|age|window)_(secs|ms|hours|hours)$", "", field)
    return [f"handle_{stem}"]


def collect_doc_comment(lines: list[str], field_line_idx: int) -> str:
    """收集字段上方的连续 `///` / `//` 注释块。"""
    out: list[str] = []
    i = field_line_idx - 1
    while i >= 0:
        raw = lines[i].strip()
        if raw.startswith("///") or raw.startswith("//"):
            out.append(raw)
            i -= 1
            continue
        break
    return "\n".join(reversed(out))


def find_handlers(repo_root: str, names: list[str]) -> dict[str, list[str]]:
    """全仓 `.rs` 里搜 `fn <name>` 的定义点（file:line）。"""
    hits: dict[str, list[str]] = {n: [] for n in names}
    rx = re.compile(r"\bfn\s+(" + "|".join(re.escape(n) for n in names) + r")\s*\(")
    for dirpath, dirs, files in os.walk(repo_root):
        dirs[:] = [d for d in dirs if d not in {".git", "target", "node_modules", ".worktrees"}]
        for fn in files:
            if not fn.endswith(".rs"):
                continue
            p = os.path.join(dirpath, fn)
            try:
                txt = open(p, encoding="utf-8", errors="ignore").read()
            except OSError:
                continue
            for i, line in enumerate(txt.splitlines(), 1):
                m = rx.search(line)
                if m:
                    hits[m.group(1)].append(f"{os.path.relpath(p, repo_root)}:{i}")
    return hits


def find_read_sites(repo_root: str, fields: list[str], skip_files: set[str]) -> dict[str, list[str]]:
    """搜字段的**读点**：`.field` / `field:` / `field =` / `field,` 出现在别处。

    # 为什么必须做这一步（实测教训）

    第一版工具只按「无 handler + 无维护注释」判 delete，结果把
    `proxy_enabled`、`enable_exploration`、`efe_epistemic_scale` 全判成 delete ——
    而这三个字段在源码注释里明写「✅ 已接线（2026-10-07）：run.rs:837 现按此开关守门」。

    ⇒ 「没有同名 `fn handle_*`」**不等于**「没被消费」。
    「门看不见 handler」与「字段没人读」是两个不同的问题，工具必须都能看见，
    否则它输出的 delete 清单会直接把人推向「删掉正在工作的代码」
    （这正是本仓 2026-09-30 那次删活代码事故的同型：搜索模式没匹配上 → 零命中 → 下结论）。
    """
    hits: dict[str, list[str]] = {f: [] for f in fields}
    for dirpath, dirs, files in os.walk(repo_root):
        dirs[:] = [d for d in dirs if d not in {".git", "target", "node_modules", ".worktrees"}]
        for fn in files:
            if not fn.endswith(".rs"):
                continue
            p = os.path.join(dirpath, fn)
            rel = os.path.relpath(p, repo_root)
            if rel in skip_files:
                # 同文件也要看读点（`self.proxy_enabled`），但排除字段声明行本身。
                pass
            try:
                lines = open(p, encoding="utf-8", errors="ignore").read().splitlines()
            except OSError:
                continue
            for f in fields:
                # ⛔ **必须区分「写」与「读」**。`field: <value>` 是结构体字面量里的
                #    **写**（Default impl 就是这样），把它算成读点 ⇒ 每个字段都变成
                #    "wire"，裁决表全绿且全无信息量（第二版的实测失败）。
                # 读点的两种可靠形状：`.field`（点访问）或裸 `field` 作值（传参/比较）。
                init_kv = re.compile(r"(?:^|[,{\s])" + re.escape(f) + r"\s*[:=]")
                use = re.compile(r"(?:\.\s*" + re.escape(f) + r"\b)|(?:\b" + re.escape(f) + r"\b\s*[),;]|==\s*" + re.escape(f) + r"\b)")
                for i, line in enumerate(lines, 1):
                    if re.match(r"^\s*pub\s+" + re.escape(f) + r"\s*:", line):
                        continue  # 字段声明行本身
                    if init_kv.search(line) and not use.search(line):
                        continue  # 纯写入
                    if use.search(line) or (re.search(r"\b" + re.escape(f) + r"\b", line) and not init_kv.search(line)):
                        if len(hits[f]) < 5:
                            hits[f].append(f"{rel}:{i}")
    return hits


def adjudicate_field(
    field: str,
    ty: str,
    doc: str,
    handler_hits: dict[str, list[str]],
    read_hits: list[str],
) -> dict:
    names = handler_candidates(field)
    hits = {n: handler_hits.get(n, []) for n in names}
    has_handler = any(hits.values())
    is_spec = any(marker in doc for marker in SPEC_MARKERS)
    is_interval = bool(re.search(r"interval|ttl|timeout", field))
    has_reads = bool(read_hits)

    # ⚠️ 判据顺序很重要：**有读点 ⇒ 绝不能判 delete**。
    #    「找不到 handler」只是「门看不见 handler」，不是「没人消费」。
    if has_reads:
        verdict = "wire"
        why = f"存在读点 ⇒ 字段是活的（⚠️ 若你以为它没接线，那是你没找到读点，不是字段没接线）：{read_hits[:3]}"
    elif has_handler and is_spec:
        verdict = "spec"
        why = f"handler 存在但注释声明『未实现』⇒ 先读 handler 确认它是否真的不消费：{hits}"
    elif is_spec and is_interval:
        verdict = "spec"
        why = "interval 类 + 源码自带「不要删」维护指令 ⇒ 规格声明，删掉会抹掉意图"
    elif is_spec:
        verdict = "spec"
        why = "源码带「未接线/不要删」维护指令 ⇒ 规格声明"
    elif has_handler:
        verdict = "spec"
        why = f"存在同名 handler 但字段本身零读点 ⇒ 要么 handler 名不对应，要么字段该被 handler 读：{hits}"
    elif doc.strip():
        # ⭐ 「有注释但没命中 SPEC_MARKERS」不能判 delete。
        #    实测：`whale_interval_secs` 的注释是「每间隔运行一次 WHALE phase
        #    detection → optimize → evaluate → decide next phase」—— 没写「不要删」，
        #    但那**就是**规格声明（作者写清了打算做什么）。
        #    ⇒ 凡带描述性注释而零读点的，降级为 review 交人读，不判 delete。
        verdict = "review"
        why = "零读点但**有描述性注释** ⇒ 作者写了打算做什么，只是没实现 ⇒ 交人判，不判 delete"
    else:
        verdict = "delete"
        why = "无读点、无 handler、**无任何注释** ⇒ 疑似纯残留（⚠️ 仍必须逐条读码后再删）"
    return {
        "field": field,
        "type": ty.strip(),
        "verdict": verdict,
        "why": why,
        "handler_hits": {k: v for k, v in hits.items() if v},
        "read_hits": read_hits[:5],
        "doc_excerpt": doc.replace("///", "").strip()[:220],
    }

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # 实跑自身 --help，要求 argparse 出口为 0（真实行为，非结构占位）。
    import subprocess as _sp
    import sys as _sys
    r = _sp.run([_sys.executable, __file__, "--help"],
                capture_output=True, timeout=60)
    assert r.returncode == 0, r.stderr[-300:]
    print("selftest ok: L1 smoke (--help 出口)")
def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true", help="L1 自测（ADR 接缝契约）")
    ap.add_argument("--repo-root", default=".")
    ap.add_argument(
        "--config",
        default="neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/config.rs",
    )
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--list", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        selftest()
        return 0

    cfg_path = os.path.join(args.repo_root, args.config)
    if not os.path.exists(cfg_path):
        print(f"[d2-adjudicate] no such file: {cfg_path}", file=sys.stderr)
        return 2

    lines = open(cfg_path, encoding="utf-8", errors="ignore").read().splitlines()

    # 只取**第一个 struct**（BackgroundConfig）的字段：文件里还有
    # TelemetryCollector / TelemetrySnapshot 两个结构体，它们的字段天然与
    # 「handler 接线」无关，混进来会把裁决表搅浑。
    struct_end = len(lines)
    struct_start = None
    for i, line in enumerate(lines):
        if re.match(r"^\s*pub struct \w+", line):
            struct_start = i
            break
    if struct_start is not None:
        for i in range(struct_start, len(lines)):
            if lines[i].strip() == "}":
                struct_end = i
                break

    cands: list[tuple[str, str, str, int]] = []
    for i in range(struct_start or 0, struct_end):
        line = lines[i]
        m = INTERVAL_RE.match(line) or PLAIN_FIELD_RE.match(line)
        if not m:
            continue
        field, ty = m.group(1), m.group(2)
        cands.append((field, ty, collect_doc_comment(lines, i), i + 1))

    names = sorted({n for f, _, _, _ in cands for n in handler_candidates(f)})
    handler_hits = find_handlers(args.repo_root, names)
    read_hits = find_read_sites(args.repo_root, sorted({f for f, _, _, _ in cands}), set())

    results = [
        adjudicate_field(f, ty, doc, handler_hits, read_hits.get(f, [])) for f, ty, doc, _ in cands
    ]
    for r, (_, _, _, ln) in zip(results, cands):
        r["declared_at"] = f"{args.config}:{ln}"

    tally: dict[str, int] = {}
    for r in results:
        tally[r["verdict"]] = tally.get(r["verdict"], 0) + 1

    if args.json:
        print(json.dumps({"tally": tally, "items": results}, ensure_ascii=False, indent=2))
        return 0

    print(f"[d2-adjudicate] {args.config} — {len(results)} 个 pub 字段")
    print(f"  wire={tally.get('wire', 0)}  spec={tally.get('spec', 0)}  delete={tally.get('delete', 0)}")
    print()
    print("  ⚠️ 本工具只给建议与证据，**不改代码**。每一条 delete 候选仍需人工读码确认（R-SCAN-1）。")
    print()
    for r in sorted(results, key=lambda x: (x["verdict"], x["field"])):
        if args.list and r["verdict"] == "spec":
            continue
        print(f"  [{r['verdict']:6}] {r['field']}")
        print(f"           {r['why']}")
        print(f"           声明于 {r['declared_at']}")
        if r["handler_hits"]:
            for k, v in r["handler_hits"].items():
                print(f"           handler {k} → {', '.join(v[:3])}")
    return 0


if __name__ == "__main__":
    sys.exit(main())