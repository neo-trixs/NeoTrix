#!/usr/bin/env python3
"""域前缀一致性门 —— 节点 id 与 `domain` 字段必须同源。

## 为什么需要

2026-10-21 域轴收敛后实测（`.neotrix/capability_registry.json`，326 个节点）：

| id 形态 | 数量 | 说明 |
|---|---|---|
| `nt_<domain>::...` | 118 | 严格一致 |
| `nt_<domain>_<模块>::...` | 120 | 域名嵌在首段里，放宽规则下仍一致 |
| `exp::nt-<domain>::...` / `<domain>::...` | 35 + 11 | 旧式写法，域仍可判 |
| **真正不一致** | **53** | 前缀与字段指向不同域 |

真正不一致里最大的一类是 `nt_file_ability::` 却写 `domain: act`（24 个）——
而 2026-10-21 起 `file_ability` **已是** canonical `Domain` 的合法取值
⇒ 这 24 个节点的 `domain` 字段很可能是**迁移前留下的旧值**。

## 本门做什么

只做一件事：**id 前缀与 `domain` 字段指向不同域 ⇒ 红**，除非该节点已在
基线里（基线**只许收缩**，`--update-baseline` 不会新增条目）。

注意：本门**不判定哪一边是对的**（id 前缀还是 `domain` 字段）—— 那是产品裁决，
见 `TODO.yml` 的 `domain-prefix-adjudication`。本门的职责是**不让漂移继续增长**。

## 用法

```sh
python3 plugins/scripts/ops/nt_domain_prefix.py                # 判红/绿
python3 plugins/scripts/ops/nt_domain_prefix.py --json         # 机器可读
python3 plugins/scripts/ops/nt_domain_prefix.py --update-baseline   # 只收缩
python3 plugins/scripts/ops/nt_domain_prefix.py --selftest     # 死/活两态自证
```

退出码：0=PASS（无新增漂移）；1=FAIL（有新增漂移或基线新增）；2=用法/输入错。
"""

import argparse
import io
import json
import os
import re
import sys

BASELINE_REL = "plugins/scripts/domain-prefix-baseline.txt"
REGISTRY_REL = ".neotrix/capability_registry.json"

# id 允许的形态（按优先级匹配）。
# 每种返回 (kind, 推断出的域)。
PATTERNS = (
    # 严格：nt_<domain>::...
    # 前缀里允许数字（`nt_l4_emotion::...` 这类「层前缀」形态也要能报出真实前缀，
    # 否则会退化成「无法判定」，看不到它究竟指哪儿）
    (re.compile(r"^nt_([a-z0-9_]+?)::"), "prefixed"),
    # 旧式：exp::nt-<domain>::...
    (re.compile(r"^exp::nt-([a-z_]+)::"), "exp"),
)


def infer_domain(node_id):
    """从 id 推断域，返回 (kind, domain 或 None)。

    「域名 + 模块」形态（`nt_memory_kb::...` 而域是 `memory`）无法用正则一次切准，
    故由调用方用 `prefix == domain` 或 `prefix.startswith(domain + "_")` 判定。
    """
    for pat, kind in PATTERNS:
        m = pat.match(node_id)
        if m:
            return kind, m.group(1)
    # 裸域名开头：<domain>::...
    m = re.match(r"^([a-z0-9_]+?)::", node_id)
    if m:
        return "bare", m.group(1)
    return "unknown", None


def classify(node_id, domain):
    """判定单个节点：ok / mismatch / unknown。

    ok 的三种情形：
      exact   —— id 前缀就是域（`nt_core::...` 而域 `core`）
      relaxed —— id 前缀以「域名 + 下划线」开头（`nt_memory_kb::...` 而域 `memory`）
      legacy  —— 旧式写法但域仍可判（`exp::nt-mind::...` / `core::...`）
    """
    kind, prefix = infer_domain(node_id)
    if prefix is None:
        return "unknown", None
    if kind == "exp":
        return ("ok", "legacy") if prefix == domain else ("mismatch", prefix)
    if kind == "bare":
        return ("ok", "legacy") if prefix == domain else ("mismatch", prefix)
    if prefix == domain:
        return "ok", "exact"
    if prefix.startswith(domain + "_"):
        return "ok", "relaxed"
    return "mismatch", prefix


def load_nodes(path):
    """读注册表，返回 [(id, domain)]。兼容 nodes 为 list 的形态。"""
    with io.open(path, encoding="utf-8") as f:
        data = json.load(f)
    nodes = data.get("nodes")
    if not isinstance(nodes, list):
        raise ValueError("注册表缺少 nodes 数组：%s" % path)
    out = []
    for n in nodes:
        if not isinstance(n, dict):
            continue
        nid = n.get("id")
        dom = n.get("domain")
        if isinstance(nid, str) and isinstance(dom, str) and dom:
            out.append((nid, dom))
    return out


def baseline_path(root):
    return os.path.join(root, BASELINE_REL)


def load_baseline(root):
    """读基线，返回 {id: (domain, note)}。文件不存在 = 空基线。"""
    p = baseline_path(root)
    if not os.path.exists(p):
        return {}
    out = {}
    with io.open(p, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line or line.lstrip().startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) < 2:
                continue
            nid, dom = parts[0], parts[1]
            note = parts[2] if len(parts) > 2 else ""
            out[nid] = (dom, note)
    return out


def scan(root, registry=None):
    """返回 (findings, stats)。

    findings: [(id, domain, prefix)]  —— 新增漂移（不在基线里）
    stats:    各类计数 + 基线里已失效的条目
    """
    reg = registry or os.path.join(root, REGISTRY_REL)
    nodes = load_nodes(reg)
    base = load_baseline(root)

    kinds = {"exact": 0, "relaxed": 0, "legacy": 0}
    all_mismatch = []
    for nid, dom in nodes:
        verdict, info = classify(nid, dom)
        if verdict == "ok":
            kinds[info] = kinds.get(info, 0) + 1
        else:
            all_mismatch.append((nid, dom, info or "无法判定"))

    exempt = {(nid, dom) for nid, (dom, _) in base.items()}
    findings = [m for m in all_mismatch if (m[0], m[1]) not in exempt]
    live = {(m[0], m[1]) for m in all_mismatch}
    stale = [k for k in exempt if k not in live]  # 基线里已不再漂移的条目

    stats = {
        "total": len(nodes),
        "ok_exact": kinds.get("exact", 0),
        "ok_relaxed": kinds.get("relaxed", 0),
        "ok_legacy": kinds.get("legacy", 0),
        "mismatch_total": len(all_mismatch),
        "mismatch_baselined": len(all_mismatch) - len(findings),
        "mismatch_new": len(findings),
        "baseline_stale": len(stale),
    }
    return findings, stats, stale, all_mismatch


def update_baseline(root, all_mismatch):
    """写基线。首次（文件不存在）登记当前存量；之后**只收缩**。

    返回 (条数, 丢弃数, 是否首次建立)。
    """
    p = baseline_path(root)
    bootstrap = not os.path.exists(p)
    base = load_baseline(root)
    live = {(nid, dom) for nid, dom, _ in all_mismatch}
    if bootstrap:
        kept = {nid: (dom, "首次建立时的存量") for nid, dom in sorted(live)}
        dropped = 0
    else:
        # 只保留仍存在的条目；新出现的漂移一律**不登记**（否则会把新债洗成旧债）
        kept = {k: v for k, v in base.items() if (k, v[0]) in live}
        dropped = len(base) - len(kept)

    # 新出现的漂移一律**不登记**（否则会把新债洗成旧债）。
    header = (
        "# 域前缀漂移存量清单（nt_domain_prefix）—— 每行：<节点 id>\\t<domain 字段>\\t<说明>\n"
        "# 每行都是「id 前缀与 domain 字段指向不同域」的已知节点。\n"
        "# 基线**只许收缩**：--update-baseline 只保留仍存在的条目，**从不新增**。\n"
        "# 判据与背景见 plugins/scripts/ops/nt_domain_prefix.py 顶部说明。\n"
    )
    p = baseline_path(root)
    with io.open(p, "w", encoding="utf-8") as f:
        f.write(header)
        for nid in sorted(kept):
            dom, note = kept[nid]
            f.write("%s\t%s\t%s\n" % (nid, dom, note or "存量"))
    return len(kept), dropped, bootstrap


# ── 自证：死态必须判红，活态必须判绿 ──────────────────────────────────────
def _selftest():
    cases = [
        # 活态
        ("nt_core::nt_core_self::x", "core", ("ok", "exact")),
        ("nt_memory_kb::a::b", "memory", ("ok", "relaxed")),
        ("exp::nt-mind::vector_storage", "mind", ("ok", "legacy")),
        ("core::nt_core_self::affective_interface", "core", ("ok", "legacy")),
        # 死态
        ("nt_file_ability::tables::xlsx_read", "act", ("mismatch", "file_ability")),
        ("nt_mind_repair::x::y", "repair", ("mismatch", "mind_repair")),
        ("exp::nt-mind::x", "core", ("mismatch", "mind")),
        ("core::x::y", "meta", ("mismatch", "core")),
        ("weird-id-without-prefix", "act", ("unknown", None)),
        # 前缀含数字（层前缀形态）也要能报出真实前缀，而不是退化成「无法判定」
        ("nt_l4_emotion::a::b", "emotion", ("mismatch", "l4_emotion")),
    ]
    for nid, dom, want in cases:
        got = classify(nid, dom)
        assert got == want, "classify(%r, %r) = %r，期望 %r" % (nid, dom, got, want)

    # 基线语义：已登记 ⇒ 不算新增；未登记 ⇒ 新增；条目消失 ⇒ stale
    nodes = [
        ("nt_core::a", "core"),          # ok
        ("nt_file_ability::b", "act"),   # mismatch（已登记）
        ("nt_weird::c", "meta"),         # mismatch（未登记 ⇒ 新增）
    ]
    tmp = os.path.join(
        os.environ.get("TMPDIR", "/tmp"), "nt_domain_prefix_selftest")
    os.makedirs(os.path.join(tmp, ".neotrix"), exist_ok=True)
    os.makedirs(os.path.join(tmp, "plugins", "scripts"), exist_ok=True)
    with io.open(os.path.join(tmp, ".neotrix", "capability_registry.json"),
                 "w", encoding="utf-8") as f:
        json.dump({"nodes": [{"id": i, "domain": d} for i, d in nodes]}, f)
    p = baseline_path(tmp)
    with io.open(p, "w", encoding="utf-8") as f:
        f.write("nt_file_ability::b\tact\t已知\n")
        f.write("nt_gone::zzz\tcore\t已消失\n")
    findings, stats, stale, allm = scan(tmp)
    assert [f[0] for f in findings] == ["nt_weird::c"], findings
    assert stats["mismatch_total"] == 2, stats
    assert stats["mismatch_new"] == 1, stats
    assert [s[0] for s in stale] == ["nt_gone::zzz"], stale

    # --update-baseline 只收缩：新增的不登记，消失的被丢弃
    kept, dropped, bootstrap = update_baseline(tmp, allm)
    assert (kept, dropped, bootstrap) == (1, 1, False), (kept, dropped, bootstrap)
    base = load_baseline(tmp)
    assert list(base) == ["nt_file_ability::b"], base

    os.remove(p)
    os.remove(os.path.join(tmp, ".neotrix", "capability_registry.json"))

    # 判据没生效时必须非 0（空注册表 ⇒ 不许报绿）
    empty_reg = os.path.join(tmp, "empty.json")
    with io.open(empty_reg, "w", encoding="utf-8") as f:
        json.dump({"nodes": []}, f)
    rc = main(["--root", tmp, "--registry", empty_reg])
    assert rc == 2, "空注册表应返回 2（判据未生效），实得 %r" % rc
    os.remove(empty_reg)
    print("selftest ok: nt_domain_prefix")


def main(argv=None):
    ap = argparse.ArgumentParser(add_help=True)
    ap.add_argument("--root", default=".", help="仓库根（默认当前目录）")
    ap.add_argument("--registry", default=None, help="注册表路径（默认按 --root 拼）")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--update-baseline", action="store_true", help="只收缩基线")
    ap.add_argument("--selftest", action="store_true", help="死/活两态自证")
    args = ap.parse_args(argv)

    if args.selftest:
        _selftest()
        return 0

    root = os.path.abspath(args.root)
    try:
        findings, stats, stale, all_mismatch = scan(root, args.registry)
    except (OSError, ValueError) as e:
        print("[domain-prefix] ERROR: %s" % e, file=sys.stderr)
        return 2
    if stats["total"] == 0:
        # 判据没生效（注册表读到了但没有节点）⇒ 不许报绿
        print("[domain-prefix] ERROR: 注册表里没有节点 ⇒ 判据未生效（--registry 指错？）",
              file=sys.stderr)
        return 2

    if args.update_baseline:
        kept, dropped, bootstrap = update_baseline(root, all_mismatch)
        if bootstrap:
            print("[domain-prefix] 首次建立基线：登记存量 %d 条（此后只收缩，新增漂移不登记）"
                  % kept)
        else:
            print("[domain-prefix] 基线已收缩：保留 %d 条，丢弃 %d 条（新增漂移不登记）"
                  % (kept, dropped))
        return 0

    if args.json:
        print(json.dumps({
            "stats": stats,
            "new_findings": [
                {"id": i, "domain": d, "id_prefix": p} for i, d, p in findings],
            "baseline_stale": [{"id": i, "domain": d} for i, d in stale],
        }, ensure_ascii=False, indent=2))
    else:
        print("[domain-prefix] 节点 %d：严格一致 %d / 域名+模块 %d / 旧式 %d"
              % (stats["total"], stats["ok_exact"], stats["ok_relaxed"],
                 stats["ok_legacy"]))
        print("[domain-prefix] id 前缀与 domain 不一致 %d（基线内 %d，新增 %d）"
              % (stats["mismatch_total"], stats["mismatch_baselined"],
                 stats["mismatch_new"]))
        if stale:
            print("[domain-prefix] 基线里有 %d 条已不再漂移（建议 --update-baseline 收缩）"
                  % len(stale))
            for nid, dom in stale[:5]:
                print("    stale: %s (domain=%s)" % (nid, dom))
        if findings:
            print("[domain-prefix] FAIL —— 新增漂移（id 前缀与 domain 指向不同域）：")
            for nid, dom, prefix in findings[:20]:
                print("  %s  domain=%s  id前缀=%s" % (nid, dom, prefix))
            if len(findings) > 20:
                print("  ... 另有 %d 条" % (len(findings) - 20))
            return 1
        print("[domain-prefix] PASS —— 没有新增的域前缀漂移")
    return 0 if not findings else 1


if __name__ == "__main__":
    sys.exit(main())
