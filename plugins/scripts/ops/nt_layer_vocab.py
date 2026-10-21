#!/usr/bin/env python3
"""nt_layer_vocab — 层词汇融合门（T0-4）：两条正交轴的**名字空间不得相交**

## 背景

本仓有**两条正交的轴**，此前都写成 `L<N>` 开头 ⇒ 在同一命名空间里撞名：

| 轴 | 含义 | 正典定义处 |
|---|---|---|
| **A 代码层轴** | 物理目录 + 跨层依赖 DAG | `neotrix-core/src/l0_substrate/nt_core_layer.rs` 的 `ArchLayer::REAL_DIRS`（`l0_substrate`…`l6_meta`） |
| **Z 抽象层轴** | 能力抽象程度 / 升迁链 | `crates/nt-core-capability-tree/src/node.rs` 的 `NodeLayer`（2026-10-21 起去前缀：`primitive`/`world`/…） |

⇒ `L4Cognition`（能力）与 `l4_emotion`（代码层）**不是同一维度的两个值**，
却在同一命名空间撞名 ⇒ 读代码的人会把它们当成可比的东西。

**解法不是拍平成一张表**（12×7 个空格 + 把伪等价永久化），而是
**让每条轴的名字空间互不相交** ＋ **层名清单只能出自它的唯一定义处**。

## 判据（本门只读，禁写）

- **A · 抽象层旧写法**：`l<N><word>` 形态（`l0primitive`/`l2world`/…）只允许出现在
  **映射表的定义点**（`NodeLayer` 的 serde alias、`roadmap.rs` 的 parse_layer 兼容臂、
  枚举合法性名单）⇒ 别处出现即红。
- **B · 第三份层名清单**：任何**代码/数据**文件里若出现 **≥2 个**不同的**引号里**的
  层名 ⇒ 说明它在**自建一份层名表** ⇒ 判红。
  判据刻意用「引号里」而不是「出现即红」：散文/注释里**提到**某个目录名是合法的
  （如 `RUST-STANDARDS.md` 讲 `l5_cognition`），要拦的是**自建匹配表**这件事。

## 射程

只扫**仓库内容**（入库文件 ∪ 未入库但未被 gitignore 的文件）。
不扫 `.md`：散文提到层名是合法的；改历史交接件的正文等于篡改考古。

## 退出码

- 0 = PASS
- 1 = FAIL（列名 + 指出越界位置）
- 2 = BLOCKED（门无法判定 ⇒ 不放行也不误判）

用法：
  python3 plugins/scripts/ops/nt_layer_vocab.py [--root .] [--selftest]
"""
from __future__ import annotations

import argparse
import os
import subprocess
import sys

# 两条轴各自的**正典定义处**（层名清单只允许出现在这里）。
CANON_SITES = (
    # 代码层轴：唯一真源（L0 基座 ⇒ 人人可依赖）
    "neotrix-core/src/l0_substrate/nt_core_layer.rs",
    # 代码层轴：层归属真源（数据）
    ".neotrix/layer-map.json",
    # 代码层轴：跨层依赖执法者（它本就要枚举层名）
    "plugins/scripts/check-layer-deps.sh",
    "plugins/scripts/probes/check-arch-rules.sh",
    "neotrix-core/tests/architecture_constraints.rs",
    # 代码层轴：拓扑生成器 / 镜像扫描（层表）
    "plugins/scripts/ops/nt_topology.py",
    "plugins/scripts/ops/nt_mirror_scan.py",
)

# **映射表的定义点**（旧写法在这里是**表本身**，不是越界）：
#   ① NodeLayer 的 serde alias（serde 层）
#   ② roadmap.rs 的 parse_layer 兼容臂（手写解析层）
#   ③ 枚举合法性名单（capability_inventory_gate.py 的 LEGAL_LAYER）
#   ④ 本门自身（判据里必然列着这些名字）
LEGACY_MAP_SITES = {
    "crates/nt-core-capability-tree/src/node.rs",
    "crates/nt-core-capability-tree/src/roadmap.rs",
    "plugins/scripts/ops/capability_inventory_gate.py",
    "plugins/scripts/ops/nt_layer_vocab.py",
}

# 抽象层轴的**旧写法**（迁移期只允许出现在映射表定义点里）
LEGACY_ABSTRACT = re.compile(
    r"\bl[0-8](?:primitive|composite|orchestrator|world|domainservice|memory"
    r"|application|cognition|conscious|self|capability|autonomic)\b"
) if (re := __import__("re")) else None

# 代码层轴的 7 个目录名
CODE_LAYER = re.compile(
    r"\bl[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta)\b"
)

# **引号里**的层名（判据 B 的依据：匹配表必然把层名写成字符串字面量）
QUOTED_LAYER = re.compile(
    r"[\"'](l[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta)"
    r"|l[0-8](?:primitive|composite|orchestrator|world|domainservice|memory|application"
    r"|cognition|conscious|self|capability|autonomic))[\"']"
)

# 判据 C：**键位**上的层名（`=>` match 分支 / `:` 字典键）
# ⛔ 刻意**不认** `,`（路径片段如 `os.path.join(..., "l1_action", ...)` 长得一模一样
#    ⇒ 认了就是假红；实测现网认 `,` 会命中 2 处纯路径引用）
KEYPOS_LAYER = re.compile(
    r"[\"'](l[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta))"
    r"[\"'](?=\s*(?:=>|:))"
)

# 只扫代码与数据（散文不算）
CODE_EXT = (".rs", ".json", ".py", ".sh", ".mjs")
SKIP_DIRS = {
    ".git", "target", "node_modules", ".worktrees", "models", "dist",
    ".backup", ".cache", ".project-map", "output", "_superseded",
}
# 「自建一份层名表」的判据阈值：同一文件里出现 ≥N 个**不同**的引号层名
MIN_LAYER_NAMES = 2


def in_comment(line, pos):
    """该位置是否落在**行注释**里（简化规则：位置之前出现过 `//`）。

    近似：字符串里的 `//`（如 URL）会被当成注释起手 ⇒ 判据偏**保守**
    （可能漏判，不会误判）。本门只关心**层名**，而层名不出现在 URL 里 ⇒ 够用。
    """
    return "//" in line[:pos]


def _iter_files(root):
    """扫**仓库内容**（入库文件 + 未入库但**未被 gitignore** 的文件）。

    不用裸 `os.walk`：那会把**未入库的残留**（如
    `neotrix-core/.neotrix/capability_registry.json` 这种旧副本）也扫进来
    ⇒ 门对着**不是仓库内容**的字节报错 ⇒ 假红、且无法通过提交修复。
    """
    try:
        ignored = {x for x in subprocess.run(
            ["git", "-C", root, "ls-files", "--others", "--ignored", "--exclude-standard"],
            capture_output=True, text=True, timeout=120).stdout.split("\n") if x}
    except (OSError, subprocess.SubprocessError):
        ignored = set()
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if not fn.endswith(CODE_EXT):
                continue
            full = os.path.join(dirpath, fn)
            if os.path.relpath(full, root) in ignored:
                continue
            yield full


def scan_text(text, rel):
    """判定**一个文件**的层名越界：返回 [(rel, line_no, matched, kind)]。

    抽出来是为了让 selftest 能**直接测判定逻辑**，不必依赖「文件发现」
    （那层要 git/文件系统 ⇒ 合成夹具很容易变成「什么都没扫到」的假绿）。
    """
    findings = []
    lines = text.split("\n")
    canon = {os.path.normpath(c) for c in CANON_SITES}
    test_start = next((i for i, l in enumerate(lines) if "#[cfg(test)]" in l), None)

    # 判据 B：**引号里**的层名 = 自建匹配表
    #   · 注释里的散文提及不算
    #   · `#[cfg(test)]` 之后不算（测试**断言**层名是正当用法，
    #     例 `assert_eq!(layer_rank("l0_substrate"), 0)`）
    distinct = set()
    for idx, line in enumerate(lines):
        if test_start is not None and idx >= test_start:
            continue
        for m in QUOTED_LAYER.finditer(line):
            if in_comment(line, m.start()):
                continue
            distinct.add(m.group(1))

    for i, line in enumerate(lines, 1):
        # 判据 A：抽象层旧写法出现在**生产代码面**
        #   · 注释里提旧名 = 迁移说明 ⇒ 合法
        #   · `#[cfg(test)]` 之后 = 测试**兼容夹具**（故意喂旧值）⇒ 合法
        #   · 映射表定义点 = 表本身 ⇒ 合法
        in_test = test_start is not None and i - 1 >= test_start
        if not in_test and not _is_alias_site(line, rel):
            for m in LEGACY_ABSTRACT.finditer(line):
                if in_comment(line, m.start()):
                    continue
                findings.append((rel, i, m.group(0), "抽象层旧写法(代码面)"))

        # 判据 C：层名出现在**键位**（`=>` / `:`）⇒ 自建匹配表的强信号
        #   （判据 B 只在**单文件**内计数 ⇒ 一份清单被拆到多个文件、每文件只 1 个
        #    层名时会漏网；键位是跨文件都成立的信号）
        # ⛔ 覆盖面**故意窄**：只认键位，不认 `,`（路径片段无法与真清单区分）。
        #    「每个文件只放 1 个层名」的拆法因此**仍漏** ⇒ 宁可漏，不可假红。
        if not in_test and rel not in canon and rel not in LEGACY_MAP_SITES:
            for m in KEYPOS_LAYER.finditer(line):
                if in_comment(line, m.start()):
                    continue
                findings.append((rel, i, m.group(1), "层名在键位(疑似自建清单)"))

    # 判据 B：自建一份层名清单
    if (rel not in canon and rel not in LEGACY_MAP_SITES
            and len(distinct) >= MIN_LAYER_NAMES):
        findings.append((rel, 0, "%d 个层名" % len(distinct), "疑似自建层名清单"))
    return findings


def _is_alias_site(line, rel):
    """该行是否是映射表定义点上的旧写法（唯一合法位置）。"""
    return rel in LEGACY_MAP_SITES or ("alias" in line and "serde" in line)


def scan(root):
    """扫描整个仓库：返回 [(rel_path, line_no, matched, kind)]。"""
    findings = []
    for p in _iter_files(root):
        rel = os.path.normpath(os.path.relpath(p, root))
        try:
            with open(p, encoding="utf-8", errors="replace") as fh:
                text = fh.read()
        except OSError:
            continue
        findings.extend(scan_text(text, rel))
    return findings


def selftest():
    """合成夹具：死态（越界 ⇒ 判红）与活态（正典处 ⇒ 不判红）都必须判对。

    直接测 `scan_text`（判定层）⇒ 不依赖「文件发现」这层 ⇒ 夹具不会
    因「什么都没扫到」而假绿。
    """
    fails = []

    def expect(name, cond):
        if not cond:
            fails.append(name)

    node_rel = "crates/nt-core-capability-tree/src/node.rs"
    rev_rel = "neotrix-core/src/l0_substrate/nt_core_layer.rs"
    other_rel = "crates/nt-core-capability-tree/src/other.rs"

    # 活态：映射表定义点上的旧写法（serde alias）⇒ 不判红
    alive = '    #[serde(rename = "primitive", alias = "l0primitive")]\n    Primitive,\n'
    expect("映射表定义处不判红", not scan_text(alive, node_rel))

    # 活态：正典处（REAL_DIRS）的层目录名 ⇒ 不判红
    canon_txt = ('    ("l0_substrate", ArchLayer::L0Substrate),\n'
                 '    ("l1_action", ArchLayer::L1Action),\n')
    expect("正典处不判红", not scan_text(canon_txt, rev_rel))

    # 死态：旧写法出现在普通代码文件 ⇒ 判红
    dead_a = '    let _old = "l0primitive";\n'
    expect("旧写法越界判红", any(x[2] == "l0primitive" for x in scan_text(dead_a, other_rel)))

    # 活态：散文式单次提及 ⇒ 不判红（判据 B 要 ≥2 个引号层名）
    prose = "// 顺带提一句 l5_cognition 目录\n"
    expect("单次提及不判红",
           not any(x[3] == "疑似自建层名清单" for x in scan_text(prose, other_rel)))

    # 死态：自建一份层名表（≥2 个引号层名）⇒ 判红
    dead_b = '    match s { "l0_substrate" => 0, "l1_action" => 1, _ => 9 }\n'
    expect("自建清单判红",
           any(x[3] == "疑似自建层名清单" for x in scan_text(dead_b, other_rel)))

    # 活态：清理后 ⇒ 不再判红
    fixed = "    match s { _ => 9 }\n"
    expect("清理后不判红", not scan_text(fixed, other_rel))

    # ⑲ 死态【判据 C】：层名在**键位**（`=>` / `:`）⇒ 判红（自建匹配表）
    dead_c = '    match s { "l1_action" => 1, _ => 9 }\n'
    expect("键位判红",
           any(x[3] == "层名在键位(疑似自建清单)" for x in scan_text(dead_c, other_rel)))

    # ⑳ 活态【判据 C】：**路径片段**长得像清单但不是清单 ⇒ 不得判红
    #     （实测现网有 2 处纯路径引用：`os.path.join(..., "l1_action", ...)`）
    path_frag = '    p = os.path.join("neotrix-core", "src", "l1_action", "x.rs");\n'
    expect("路径片段不判红",
           not any(x[3] == "层名在键位(疑似自建清单)" for x in scan_text(path_frag, other_rel)))

    # ㉑ 活态【判据 C】：正典定义处即使用键位 ⇒ 不判红
    canon_key = '    ("l0_substrate", ArchLayer::L0Substrate),\n'
    expect("正典处键位不判红",
           not any(x[3] == "层名在键位(疑似自建清单)" for x in scan_text(canon_key, rev_rel)))

    # ㉒ 活态【判据 C】：注释里提到键位形态 ⇒ 不判红
    comment_key = '    // 形如 "l1_action" => 1 的写法应被判红\n'
    expect("注释里的键位不判红",
           not any(x[3] == "层名在键位(疑似自建清单)" for x in scan_text(comment_key, other_rel)))

    if fails:
        print("selftest FAIL: %s" % ", ".join(fails))
        return 1
    print("selftest ok: nt_layer_vocab")
    return 0


def main():
    ap = argparse.ArgumentParser(description="层词汇融合门：两条正交轴的名字空间不得相交")
    ap.add_argument("--root", default=".")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    root = os.path.abspath(args.root)
    findings = scan(root)
    if findings:
        print("[layer-vocab] FAIL —— 层名出现在正典定义处之外：")
        for rel, ln, txt, kind in findings[:60]:
            where = "%s:%d" % (rel, ln) if ln else rel
            print("  %s  %s  (%s)" % (where, txt, kind))
        if len(findings) > 60:
            print("  ... 共 %d 处" % len(findings))
        return 1
    print("[layer-vocab] PASS —— 层名只出现在各自的正典定义处")
    return 0


if __name__ == "__main__":
    sys.exit(main())
