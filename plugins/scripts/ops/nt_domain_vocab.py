#!/usr/bin/env python3
"""nt_domain_vocab — 域轴词汇门：「同名 ≠ 同一符号」的机械判定

## 背景

本仓曾有 **8 个** `pub enum Domain`（实测 2026-10-21），取值集各不相同：

| 位置 | 变体数 | 实际是什么轴 |
|---|---|---|
| `crates/nt-core-capability-tree/src/node.rs` | 12 | **域轴正典**（Core/Mind/Memory/…/Neobot） |
| `neotrix-core/src/l0_substrate/nt_core_capability_types.rs` | 11 | **域轴正典**（NtCore/NtMind/…，另一套命名） |
| `neotrix-core/src/l1_action/nt_file_ability/capability.rs` | 10 | 域轴的**近重复**（已删 ⇒ 改用 L0 正典） |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs` | 11 | 域轴的**近重复** ⇒ 改名 `ExperienceDomain` |
| `neotrix-core/src/l5_cognition/nt_core/capability/nt_core_grounded_gate.rs` | 7 | 域轴的**子集**（门禁局部）⇒ 改名 `GroundDomain` |
| `neotrix-core/src/l1_action/nt_io/.../generation_classifier.rs` | 6 | **不是域轴**（生成类别）⇒ 改名 `GenerationClass` |
| `neotrix-core/src/l2_perception/.../nt_world_model_types.rs` | 6 | **不是域轴**（技术栈）⇒ 改名 `TechStack` |
| `neotrix-core/src/l3_embodiment/nt_shield/slang_norm.rs` | 6 | **不是域轴**（安全俚语类）⇒ 改名 `SlangClass` |

⇒ 「同名 ≠ 同一符号」：读代码的人看到 `Domain::World` 根本不知道是哪条轴。

## 本门判什么

- **判据 A（主判据，精确）**：出现 `pub enum Domain`（或 `pub struct Domain`）
  却**不在正典定义处** ⇒ 判红。
  ⇒ 新写一个叫 `Domain` 的枚举 ⇒ **立刻**红 ⇒ 「同名不同义」不能复活。

- **判据 B（同名族的其余成员）**：`Layer` / `CapabilityMeta` 仍有多处重复定义。
  这些**尚未融合**（融合 = 改取值集 = 产品决策，不是机械改名）⇒
  本门用**只许收缩、不许新增**的基线盯住它们（新增一处即红），
  每一处被融合掉就把基线收一行。

## 刻意**不做**的事（免得下一个人把它加回来）

⛔ **不做「引号里出现域名」的字符串匹配**。域名是**普通英文词**
（`Core` / `Mind` / `Memory` / `World` / `Act` / `Io` / `Shield`）⇒
字符串匹配必然假红：实测现网 18 个文件命中，逐个核实**全是**
i18n key、搜索关键词、领域分类词等无关用法
（`plugins/skills/assets/knowledge_data.json` 里的 `"World"` 就是个普通词）。
⇒ 判据宁窄勿宽：**只判「同名定义」，不判「同名出现」**。

## 退出码

- 0 = PASS
- 1 = FAIL（列出越界位置）
- 2 = BLOCKED（无法判定 ⇒ 不放行也不误判）

用法：`python3 plugins/scripts/ops/nt_domain_vocab.py [--root .] [--selftest]`
"""
from __future__ import annotations

import argparse
import os
import sys

# 域轴的**正典定义处**（2026-10-21 收敛后只剩 1 处）
# ⇒ L0 `nt_core_capability_types.rs` 已改 `pub use nt_core_capability_tree::node::Domain;`
#   ⇒ 它**不再是定义处**，必须从本集合删除 —— 否则有人在那儿重新加回
#   `pub enum Domain {` 时本门会**静默放过**（「豁免集只许收缩」）。
CANONICAL_DOMAINS = {
    "crates/nt-core-capability-tree/src/node.rs",
}

# 同名族的其余成员（`Layer` / `CapabilityMeta`）的**正典定义处**
# ⇒ 2026-10-21 收敛后，每族只剩**一处**定义（其余全是 `pub use` 转发）
# ⇒ 「已知重复处」基线**归零** ⇒ 以后任何新增同名定义都判红。
CANONICAL_LAYERS = {
    # 能力层轴（L1–L6）：neotrix-core/src/l0_substrate/nt_core_layer.rs
    "neotrix-core/src/l0_substrate/nt_core_layer.rs",
}
CANONICAL_METAS = {
    # 能力元数据：neotrix-core/src/l0_substrate/nt_core_capability_types.rs
    "neotrix-core/src/l0_substrate/nt_core_capability_types.rs",
}

# 已知的**重复定义处**（只许收缩，不许新增）。2026-10-21 收敛后为**空**：
# 8 个 `Domain` → 2 个正典；3 个 `Layer` → 1 个正典；2 个 `CapabilityMeta` → 1 个正典；
# `nt_rules.rs` 的 `Layer` → 改名 `RuleScope`（本就不是层轴）。
KNOWN_DUPLICATE_SITES = {
}

SKIP_DIRS = {
    ".git", "target", "node_modules", ".worktrees", "models", "dist",
    ".backup", ".cache", ".project-map", "output", "_superseded",
}
CODE_EXT = (".rs",)


def _iter_rs(root):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if fn.endswith(CODE_EXT):
                yield os.path.join(dirpath, fn)


def scan_text(text, rel):
    """判定**一个文件**的同名定义越界。返回 [(rel, line_no, 名字, 判据)]。"""
    findings = []
    lines = text.split("\n")
    for i, line in enumerate(lines, 1):
        s = line.strip()
        # 判据 A：`Domain` 定义
        if s.startswith("pub enum Domain {") or s.startswith("pub struct Domain {"):
            if rel not in CANONICAL_DOMAINS:
                findings.append((rel, i, "Domain", "同名定义(非正典处)"))
        # 判据 B：`Layer` / `CapabilityMeta` 定义必须落在**各自**的正典处
        for name, canon in (("Layer", CANONICAL_LAYERS),
                            ("CapabilityMeta", CANONICAL_METAS)):
            if s.startswith("pub enum %s {" % name) or s.startswith("pub struct %s {" % name):
                if rel not in canon and rel not in KNOWN_DUPLICATE_SITES:
                    findings.append((rel, i, name, "同名族定义不在正典处"))
    return findings


def scan(root):
    findings = []
    for p in _iter_rs(root):
        rel = os.path.normpath(os.path.relpath(p, root))
        try:
            with open(p, encoding="utf-8", errors="replace") as fh:
                text = fh.read()
        except OSError:
            continue
        findings.extend(scan_text(text, rel))
    return findings


def selftest():
    """合成夹具：死态（同名定义在非正典处 ⇒ 判红）与活态（正典处 ⇒ 不判红）都必须判对。

    ⭐ 直接测 `scan_text`（判定层）⇒ 不依赖「文件发现」⇒ 夹具不会因
    「什么都没扫到」而假绿。
    """
    fails = []

    def expect(name, cond):
        if not cond:
            fails.append(name)

    canon_rel = "crates/nt-core-capability-tree/src/node.rs"

    # 活态：正典处的 Domain 定义 ⇒ 不判红
    expect("正典处不判红",
           not scan_text("pub enum Domain {\n    Core,\n}\n", canon_rel))

    # 死态：非正典处的 Domain 定义 ⇒ 判红
    expect("非正典处判红",
           bool(scan_text("pub enum Domain {\n    Core,\n}\n", "neotrix-core/src/x.rs")))

    # 死态：同名族新增（Layer 出现在非正典处）⇒ 判红
    expect("同名族新增判红",
           bool(scan_text("pub enum Layer {\n    L1Action,\n}\n", "neotrix-core/src/y.rs")))

    # 活态：同名族在**正典处** ⇒ 不判红
    expect("Layer 正典处不判红",
           not scan_text("pub enum Layer {\n    L1Action,\n}\n",
                         "neotrix-core/src/l0_substrate/nt_core_layer.rs"))
    expect("CapabilityMeta 正典处不判红",
           not scan_text("pub struct CapabilityMeta {\n    pub id: String,\n}\n",
                         "neotrix-core/src/l0_substrate/nt_core_capability_types.rs"))
    # 死态：同名族出现在**非正典处** ⇒ 判红（原「基线内豁免」已随收敛取消）
    expect("Layer 非正典处判红",
           bool(scan_text("pub enum Layer {\n    L1Action,\n}\n",
                          "neotrix-core/src/somewhere/else.rs")))
    expect("CapabilityMeta 非正典处判红",
           bool(scan_text("pub struct CapabilityMeta {\n    pub id: String,\n}\n",
                          "neotrix-core/src/somewhere/else.rs")))

    if fails:
        print("selftest FAIL: %s" % ", ".join(fails))
        return 1
    print("selftest ok: nt_domain_vocab")
    return 0


def main():
    ap = argparse.ArgumentParser(description="域轴词汇门：同名 ≠ 同一符号")
    ap.add_argument("--root", default=".")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    root = os.path.abspath(args.root)
    findings = scan(root)
    if findings:
        print("[domain-vocab] FAIL —— 同名定义出现在非正典处：")
        for rel, ln, name, kind in findings[:60]:
            print("  %s:%d  %s  (%s)" % (rel, ln, name, kind))
        if len(findings) > 60:
            print("  ... 共 %d 处" % len(findings))
        return 1
    print("[domain-vocab] PASS —— 域轴词汇没有「同名不同义」的新增")
    return 0


if __name__ == "__main__":
    sys.exit(main())
