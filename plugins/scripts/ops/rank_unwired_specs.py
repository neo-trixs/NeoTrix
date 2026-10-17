#!/usr/bin/env python3
"""未接线规格分诊器（2026-10-12）—— 把 169 条「填了没人读」变成**可排期的队列**。

# 为什么需要

`check_unwired_spec_ratchet.py` 只保证「不再变大」，但**不告诉人从哪下手**。
本仓已有 169 处 `nt-unwired-spec`（112 个文件），逐条读注释判断代价太高。
本器把每条拆成**证据**，按「消费方是否已存在」分三档：

| 档 | 判据（可复核） | 含义 |
|---|---|---|
| **A** | 所属 struct 在**本文件外**被引用 | 消费方已存在，缺的是**读这个字段的那一行** ⇒ 最便宜 |
| **B** | struct 无外部引用，但所在 crate 有 `bin/` 表面 | 需要先有输出面（如 `doctor`）⇒ 中等 |
| **C** | struct 无外部引用，所在 crate 无 `bin/` 表面 | 纯内部字段，**需先设计消费方** ⇒ 最贵，别盲接 |

# ⛐ 本器不做判断，只摆证据

三档是**启发式**（按 struct 名在仓内的引用面分档），**不是**「该不该做」。
A 档也可能其实不需要接线；C 档也可能恰好有个便宜的读点被人漏看了。
⇒ 输出附判据列，人可复核；分档变化应能追溯。

# 用法

```sh
python3 scripts/ops/rank_unwired_specs.py --tier A
python3 scripts/ops/rank_unwired_specs.py --top 15
```
"""

from __future__ import annotations

import argparse
import re
from pathlib import Path

# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 parents[2] 落到 plugins/，本门曾空转/假绿）
REPO = Path(__file__).resolve().parents[3]
MARKER = "nt-unwired-spec"

# 「本 struct 已有裁定、明确要求不得擅自接线」的信号短语。
# 实测样本：`AdaptiveRagConfig` 四个字段被分档器判为 A 档（可接线），但其
# struct 裁定**明确写了**「强行接线会替换现役 RRF ⇒ 回归检索质量」「正解需
# owner 决策」「我**不擅自实施**」⇒ 分档器若不认这些短语，就会诱导后来者
# （包括我自己）去改一处**前人已明确拒绝**的代码。
ADJUDICATION_HINTS = (
    "为什么不能直接接线",
    "需 owner 决策",
    "不擅自实施",
    "见本 struct 裁定",
)
CRATES = ("crates", "neotrix-core")

FIELD_RE = re.compile(r"^\s*pub\s+(\w+)\s*:")
# ⛔ 必须带 re.MULTILINE：`defs_of` 用 `finditer(整文件文本)`，没有 MULTILINE
# 时 `^` 只匹配字符串开头 ⇒ **一条都匹配不到** ⇒ 同名类型检测恒为「无歧义」。
# 2026-10-12 实测：据此 `A?` 档恒空，差点把同名类型当成干净 A 档。
# （per-line 的 `.match(line)` 路径不受影响，故分档主体当时是对的。）
STRUCT_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+(\w+)", re.MULTILINE)


def has_bin_surface(crate_root: Path) -> bool:
    return (crate_root / "src" / "bin").is_dir() or (crate_root / "src" / "main.rs").is_file()


USE_RE = re.compile(r"use\s+([^;]+);")
ATTR_TEST_RE = re.compile(r"#\[cfg\(test\)\]|#\[test\]")
USAGE_RE = None  # 运行时按类型名构造


def collect() -> list[dict]:
    """抽出每条标记：文件 / struct / 字段 / 该 struct 在**类型位置**被引用的文件。

    ⚠️ 关键修正（2026-10-12）：初版把「同名 struct 的定义数」当引用数 ⇒ 恒为 0，
    A 档永远为空（实测 `Section` 明明出现在 8 个文件却判 0）。现按**类型位置**
    出现判定，并输出引用文件清单供人复核。⛔ 名字碰撞仍可能造成误判 ⇒
    分档只作**排序提示**，结论须看 `refs` 列复核。
    """
    sources: list[tuple[Path, str]] = []
    for root_name in CRATES:
        root = REPO / root_name
        if not root.is_dir():
            continue
        for p in sorted(root.rglob("*.rs")):
            try:
                sources.append((p, p.read_text(encoding="utf-8", errors="replace")))
            except OSError:
                continue

    # 同名类型：在多个文件里各自 `struct X` ⇒ 按名做的分析**无法区分它们**。
    # 实测踩坑：`ProviderCapabilities` 有两个同名定义，未接线的那个在
    # `nt_core_llm`，活的那个在 `provider_catalog` 且已被 gateway 消费 ——
    # 「别处有引用」成立，引用到的却是**另一个类型**。
    defs_of: dict[str, set[str]] = {}
    for p, text in sources:
        for m in STRUCT_RE.finditer(text):
            defs_of.setdefault(m.group(1), set()).add(str(p.relative_to(REPO)))

    items: list[dict] = []
    for p, text in sources:
        rel = str(p.relative_to(REPO))
        crate_root = REPO / rel.split("/")[0]
        # ⚠️ 必须在这里取：定义文件的 stem 是「本条目」的归因锚点。
        #   早前一版把它写在准备循环里 ⇒ 用的永远是**最后一个文件**的 stem，
        #   于是归因全判不中（A 档塌成 0，全部落进「存疑」）。
        mod_name = p.stem
        lines = text.splitlines()
        cur_struct = ""
        adj_structs: set[str] = set()
        for i, line in enumerate(lines):
            ms = STRUCT_RE.match(line)
            if ms:
                cur_struct = ms.group(1)
                # 看该 struct 的前置 doc（含本行）是否写了「不得擅自接线」
                window = "\n".join(lines[max(0, i - 40) : i + 1])
                if any(h in window for h in ADJUDICATION_HINTS):
                    adj_structs.add(cur_struct)
            if MARKER not in line:
                continue
            field = ""
            for j in range(i + 1, min(i + 4, len(lines))):
                mf = FIELD_RE.match(lines[j])
                if mf:
                    field = mf.group(1)
                    break
                if lines[j].strip() and not lines[j].strip().startswith("//"):
                    break

            refs: list[str] = []
            unsure: list[str] = []
            if cur_struct:
                # 类型位置：`: X` / `-> X` / `Vec<X>` / `Option<X>` / `X {`
                usage = re.compile(
                    rf"(?::|->|<)\s*{re.escape(cur_struct)}\b|\b{re.escape(cur_struct)}\s*\{{"
                )
                # ⭐ 归因判据（2026-10-12 修正）：光「别处出现这个名字」**不足** ——
                # 实测有 30 条落到这一类，其中大量是**同名不同类型**（如 nt_shield 的
                # `Section` 被成本核算文件引用）与**再导出**（`mod.rs` 的 pub use）。
                # Rust 里用某类型要么 `use` 进来，要么写全限定路径 ⇒ 二者之一能指向
                # 定义模块时才算「消费方确实在消费这个类型」。
                fully_qualified = re.compile(
                    rf"(?:crate|super|self)::[\w:]*\b{re.escape(mod_name)}\b::"
                    rf"{re.escape(cur_struct)}\b"
                )
                for q, qtext in sources:
                    qrel = str(q.relative_to(REPO))
                    if qrel == rel:
                        continue
                    used = False
                    attributed = False
                    for ql in qtext.splitlines():
                        if STRUCT_RE.match(ql) or not usage.search(ql):
                            continue
                        used = True
                        if fully_qualified.search(ql):
                            attributed = True
                            break
                        if any(
                            mod_name in m.group(1)
                            for m in USE_RE.finditer(qtext)
                            if cur_struct in m.group(1)
                        ):
                            attributed = True
                            break
                        break  # 用到了但归因不明 ⇒ 只记这一条
                    if not used:
                        continue
                    (refs if attributed else unsure).append(qrel)
            same_name = len(defs_of.get(cur_struct, set())) if cur_struct else 1
            tier = "A" if refs else ("unknown" if unsure else ("B" if has_bin_surface(crate_root) else "C"))
            if cur_struct in adj_structs:
                # 已有裁定要求「不得擅自接线」⇒ 从任何可接线档里移出，单列。
                tier = "adjudicated"
            if same_name > 1 and tier == "A":
                # 同名歧义 ⇒ 「别处有引用」不能证明消费方就是这个类型。
                tier = "ambiguous"
            items.append(
                {
                    "file": rel,
                    "struct": cur_struct,
                    "field": field,
                    "refs": refs,
                    "unsure": unsure,
                    "same_name": same_name,
                    "adjudicated": cur_struct in adj_structs,
                    "tier": tier,
                }
            )
    return items



def find_stale_markers() -> list[dict]:
    """找**陈旧标注**：带 `nt-unwired-spec` 标记、但字段名在生产代码里已被读。

    为什么需要：标注是**手工**维护的，接线做完若没人回来撤标记，数字就**虚高**。
    实测样本 `AnomalyConfig::min_samples`：标记说「零读点」，而
    `nt_detection.rs:129/152` 的生产代码正在读它。

    判据（可复核）：字段名出现在**本文件之外**、且所在行不在 `#[cfg(test)]`
    之后、且不是注释。⛔ 只是**候选**清单，仍需人确认「那一读真的消费的是它」。
    """
    out: list[dict] = []
    sources = []
    for root_name in CRATES:
        root = REPO / root_name
        if root.is_dir():
            for p in sorted(root.rglob("*.rs")):
                sources.append((p, p.read_text(encoding="utf-8", errors="replace")))
    for p, text in sources:
        rel = str(p.relative_to(REPO))
        lines = text.splitlines()
        in_test = False
        cur_struct = ""
        for i, line in enumerate(lines):
            if ATTR_TEST_RE.search(line):
                in_test = True
            ms = STRUCT_RE.match(line)
            if ms:
                cur_struct = ms.group(1)
            if MARKER not in line or in_test:
                continue
            field = ""
            for j in range(i + 1, min(i + 4, len(lines))):
                mf = FIELD_RE.match(lines[j])
                if mf:
                    field = mf.group(1)
                    break
                if lines[j].strip() and not lines[j].strip().startswith("//"):
                    break
            if not field:
                continue
            pat = re.compile(rf"\b{re.escape(field)}\b")
            # ⛔ 排除「字段初始化」：`field: value,` 是**写**，不是**读**。
            #   实测假阳性：`PerConfig::min_score_to_converge` 的唯一「读点」其实是
            #   `min_score_to_converge: 0.7,` 这个字面量初始化。
            init = re.compile(rf"^\s*(pub\s+)?{re.escape(field)}\s*:")
            readers = []
            for q, qtext in sources:
                qrel = str(q.relative_to(REPO))
                if qrel == rel:
                    continue
                q_in_test = False
                for ql in qtext.splitlines():
                    if ATTR_TEST_RE.search(ql):
                        q_in_test = True
                    if q_in_test or ql.strip().startswith("//") or not pat.search(ql):
                        continue
                    if init.match(ql) or re.match(rf"^\s*{re.escape(field)}\s*:", ql):
                        continue  # 初始化/赋值 = 写，不是读
                    if STRUCT_RE.match(ql):
                        continue
                    # ⛔ 必须给**仓库相对路径**：只给 basename 时同名文件无法定位
                    #   （实测候选清单里出现过定位不到的文件名）。
                    readers.append(qrel)
                    break
            if readers:
                out.append({"file": rel, "struct": cur_struct, "field": field,
                            "readers": readers})
    return out



IMPL_RE = re.compile(r"^\s*impl(?:<[^>]*>)?\s+(?:[\w:]+\s+for\s+)?([A-Za-z_]\w*)")

FIELD_ACCESS_T = "access"       # `.field` —— 可能是读，也可能是写
LITERAL_KEY_T = "literal"       # `field:` —— 结构体字面量键（写）
NOISE_T = "noise"               # 字符串/文档/别的类型的方法


def audit_occurrences() -> list[dict]:
    """把每个带标记字段的**同名出现**逐条分类，供人工判断「到底有没有读点」。

    为什么必须逐条列：实测 `bidirectional` / `reversible` / `has_issue` 三个字段的
    grep 命中**全是噪音**（字符串字面量、别的类型的构造器、文档、同名局部变量）
    ⇒ 「有没有读点」不能靠一次 grep 回答，必须看每一处命中的**类别与上下文**。
    """
    sources = []
    for root_name in CRATES:
        root = REPO / root_name
        if root.is_dir():
            for p in sorted(root.rglob("*.rs")):
                sources.append((p, p.read_text(encoding="utf-8", errors="replace")))
    rows: list[dict] = []
    for p, text in sources:
        rel = str(p.relative_to(REPO))
        lines = text.splitlines()
        cur_struct = ""
        in_test = False
        for i, line in enumerate(lines):
            ms = STRUCT_RE.match(line)
            if ms:
                cur_struct = ms.group(1)
            if ATTR_TEST_RE.search(line):
                in_test = True
            if MARKER not in line or in_test:
                continue
            field = ""
            for j in range(i + 1, min(i + 4, len(lines))):
                mf = FIELD_RE.match(lines[j])
                if mf:
                    field = mf.group(1)
                    break
                if lines[j].strip() and not lines[j].strip().startswith("//"):
                    break
            if not field:
                continue
            pat = re.compile(rf"\b{re.escape(field)}\b")
            hits = []
            for q, qtext in sources:
                qrel = str(q.relative_to(REPO))
                q_test = False
                q_struct = ""
                # 跟踪 impl 边界：命中处「所处 impl 的类型」是判断
                # 「这是不是本类型的 self」的决定性线索（实测
                # nt_review_runner.rs 既 import SelfReviewGate 又有自己的
                # strict_mode 字段，只看 import 会误判）。
                impl_stack: list[tuple[int, str]] = []
                depth = 0
                for ln_no, ql in enumerate(qtext.splitlines(), 1):
                    mi = IMPL_RE.match(ql)
                    if mi and "{" in ql:
                        impl_stack.append((depth, mi.group(1)))
                    mq = STRUCT_RE.match(ql)
                    if mq:
                        q_struct = mq.group(1)
                    if ATTR_TEST_RE.search(ql):
                        q_test = True
                    if not pat.search(ql) or qrel == rel and ln_no <= i:
                        continue
                    stripped = ql.strip()
                    if stripped.startswith("//") or stripped.startswith("#["):
                        kind = NOISE_T
                    elif re.search(rf"\.{re.escape(field)}\b", ql):
                        kind = FIELD_ACCESS_T
                    elif re.match(rf"^\s*\(?\s*(pub\s+)?{re.escape(field)}\s*[:,]", ql):
                        kind = LITERAL_KEY_T
                    elif '"' in ql:
                        kind = NOISE_T
                    else:
                        kind = NOISE_T
                    in_impl = impl_stack[-1][1] if impl_stack else ""
                    hits.append({
                        "where": f"{Path(qrel).name}:{ln_no}",
                        "kind": kind,
                        "owner": q_struct,
                        "in_impl": in_impl,
                        "test": q_test,
                        "text": stripped[:70],
                    })
                    depth += ql.count("{") - ql.count("}")
                    while impl_stack and depth <= impl_stack[-1][0]:
                        impl_stack.pop()
            rows.append({
                "file": rel, "struct": cur_struct, "field": field,
                "hits": [h for h in hits if not h["test"]],
            })
    return rows


def main() -> int:
    ap = argparse.ArgumentParser(description="未接线规格分诊（按消费方是否存在分档）")
    ap.add_argument("--tier", choices=["A", "ambiguous", "unknown", "adjudicated", "B", "C"], help="只看某一档")
    ap.add_argument("--audit", action="store_true",
                    help="逐条列出**同名出现的全部命中并分类**（字段访问/字面量键/噪音），供人工复核")
    ap.add_argument("--stale", action="store_true",
                    help="只列**陈旧标注**：字段名在生产代码（排除测试）里被读，但标记仍在")
    ap.add_argument("--top", type=int, default=0, help="按档内顺序列出前 N 条")
    args = ap.parse_args()

    if args.audit:
        rows = audit_occurrences()
        prefix = "[audit]"
        print(f"{prefix} 共 {len(rows)} 条带标记字段；下列每处同名出现已分类（access/literal/noise）")
        for it in rows:
            name = f"{it['struct']}::{it['field']}" if it["struct"] else it["field"]
            acc = [h for h in it["hits"] if h["kind"] == FIELD_ACCESS_T]
            lit = [h for h in it["hits"] if h["kind"] == LITERAL_KEY_T]
            print(f"{prefix} {name}  ← {Path(it['file']).name}")
            print(f"{prefix}     字段访问 {len(acc)} 处｜字面量键 {len(lit)} 处｜噪音 {len(it['hits']) - len(acc) - len(lit)} 处")
            for h in acc[:3]:
                tag = f" impl {h['in_impl']}" if h.get("in_impl") else ""
                print(f"{prefix}       [access]{tag} {h['where']}: {h['text']}")
            for h in lit[:2]:
                print(f"{prefix}       [literal] {h['where']} (属 {h['owner'] or '?'}): {h['text']}")
        return 0

    if args.stale:
        stale = find_stale_markers()
        prefix = "[rank]"
        print(f"{prefix} 陈旧标注候选 {len(stale)} 条（标记仍在、但字段名在生产代码已被读）")
        for it in stale:
            name = f"{it['struct']}::{it['field']}" if it["struct"] else it["field"]
            print(f"{prefix}   ? {name}  ← {Path(it['file']).name}  读点: {it['readers'][:3]}")
        print(f"{prefix} ⛔ 这是**候选**清单：须逐条确认「那一读真的消费的是它」再撤标记")
        return 0

    all_items = collect()
    # ⛔ 档位集合必须包含 "ambiguous"：漏掉会让总数比实际少一截（本轮实测 168→141，
    # 因为 A? 项未被计入却仍被当成"已分档"）。
    TIERS = ("A", "ambiguous", "unknown", "adjudicated", "B", "C")
    counts = {t: sum(1 for it in all_items if it["tier"] == t) for t in TIERS}
    items = all_items
    if args.tier:
        items = [it for it in items if it["tier"] == args.tier]
    prefix = "[rank]"
    print(
        f"{prefix} 合计 {sum(counts.values())} 条：A={counts['A']}(归因确凿) "
        f"ambiguous={counts['ambiguous']}(同名类型) unknown={counts['unknown']}(归因不明) "
        f"adjudicated={counts['adjudicated']}(⚠️已有裁定要求不得擅自接线) "
        f"B={counts['B']} C={counts['C']}"
    )
    print(f"{prefix} 判据：A=struct 在本文件外被引用｜ambiguous=同名类型多定义（按名分析不可靠）｜B=无外部引用但有 CLI 表面｜C=纯内部字段")
    ambiguous = sorted({it["file"] for it in all_items if it.get("same_name", 1) > 1})
    if ambiguous:
        print(f"{prefix} ⚠️ 同名类型文件 {len(ambiguous)} 个（ambiguous 档）：按名分析在这些地方**不可靠**")

    shown = items[: args.top] if args.top else items
    for it in shown:
        name = f"{it['struct']}::{it['field']}" if it["struct"] else it["field"] or "(未识别字段)"
        refs = ", ".join(Path(r).name for r in it["refs"][:3]) or "无"
        extra = f"，同名类型 {it['same_name']} 处" if it.get("same_name", 1) > 1 else ""
        if it.get("adjudicated"):
            extra += "，⚠️ 已有裁定：不得擅自接线"
        print(f"{prefix} [{it['tier']}] {name}  ← {it['file']}  (类型位置引用: {refs}{extra})")
    if args.tier and not items:
        print(f"{prefix} 该档无条目")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
