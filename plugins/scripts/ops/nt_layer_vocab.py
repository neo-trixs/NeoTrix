#!/usr/bin/env python3
"""nt_layer_vocab — 层词汇融合门（T0-4）：两条正交轴的**名字空间不得相交**

## 背景

本仓有**两条正交的轴**，此前都写成 `L<N>` 开头 ⇒ 在同一命名空间里撞名：

| 轴 | 含义 | 正典定义处 |
|---|---|---|
| **A 代码层轴** | 物理目录 + 跨层依赖 DAG | `neotrix-core/src/l6_meta/nt_core_self_review/nt_review_types.rs` 的 `ArchLayer::REAL_DIRS`（`l0_substrate`…`l6_meta`） |
| **Z 抽象层轴** | 能力抽象程度 / 升迁链 | `crates/nt-core-capability-tree/src/node.rs` 的 `NodeLayer`（2026-10-21 起去前缀：`primitive`/`world`/…） |

⇒ `L4Cognition`（能力）与 `l4_emotion`（代码层）**不是同一维度的两个值**，
却在同一命名空间撞名 ⇒ 读代码的人会把它们当成可比的东西。

**解法不是拍平成一张表**（12×7 个空格 + 把伪等价永久化），而是
**让每条轴的名字空间互不相交** ＋ **层名清单只能出自它的唯一定义处**。

## 判据（本门只读，禁写）

- **A · 抽象层旧写法**：`l<N><word>` 形态（`l0primitive`/`l2world`/…）只允许出现在
  `NodeLayer` 的 `serde(alias = ...)` 里（**迁移期兼容旧数据**）⇒ 别处出现即红。
- **B · 第三份层名清单**：任何**代码/数据**文件里若出现 **≥3 个**不同的层名字符串
  ⇒ 说明它在**自建一份层名表** ⇒ 判红（除非该文件是已登记的正典处）。
  ⛔ 判据刻意用「≥3 个」而不是「出现即红」：散文/注释里**提到**某个目录名是合法的
  （如 `RUST-STANDARDS.md` 讲 `l5_cognition`），要拦的是**自建匹配表**这件事。

## 射程

只扫**代码与数据**（`.rs`/`.json`/`.py`/`.sh`/`.mjs`）。
⛔ 不扫 `.md`：散文提到层名是合法的；而且改历史交接件的正文等于篡改考古。

## 退出码

- 0 = PASS
- 1 = FAIL（列名 + 指出越界位置）
- 2 = BLOCKED（门无法判定 ⇒ 不放行也不误判）

用法：
  python3 plugins/scripts/ops/nt_layer_vocab.py [--root .] [--selftest]
"""
import argparse
import os
import re
import sys

# 两条轴各自的**正典定义处**（相对仓库根）。层名清单只允许出现在这里。
CANON_SITES = (
    "crates/nt-core-capability-tree/src/node.rs",            # 抽象层轴：NodeLayer（含 serde alias）
    "neotrix-core/src/l6_meta/nt_core_self_review/nt_review_types.rs",  # 代码层轴：ArchLayer::REAL_DIRS
    ".neotrix/layer-map.json",                                # 代码层轴：层归属真源
    "neotrix-core/tests/architecture_constraints.rs",           # 代码层轴：跨层依赖执法测试（它本就要枚举层名）
    "plugins/scripts/check-layer-deps.sh",                     # 代码层轴：跨层依赖门（它本就要枚举层名）
    "plugins/scripts/probes/check-arch-rules.sh",              # 代码层轴：层规则探针（同上）
    "plugins/scripts/ops/nt_topology.py",                     # 代码层轴：拓扑生成器的层表
    "plugins/scripts/ops/nt_mirror_scan.py",                  # 代码层轴：镜像扫描的层表
)

# 抽象层轴的**旧写法**（迁移期只允许出现在 NodeLayer 的 serde alias 里）
LEGACY_ABSTRACT = re.compile(
    r"\bl[0-8](?:primitive|composite|orchestrator|world|domainservice|memory"
    r"|application|cognition|conscious|self|capability|autonomic)\b"
)
# 代码层轴的 7 个目录名
CODE_LAYER = re.compile(r"\bl[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta)\b")

# **引号里**的层名（判据 B 的依据：匹配表必然把层名写成字符串字面量）
QUOTED_LAYER = re.compile(
    r"[\"'](l[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta)"
    r"|l[0-8](?:primitive|composite|orchestrator|world|domainservice|memory|application"
    r"|cognition|conscious|self|capability|autonomic))[\"']"
)

# 只扫代码与数据（散文不算）
CODE_EXT = (".rs", ".json", ".py", ".sh", ".mjs")
SKIP_DIRS = {
    ".git", "target", "node_modules", ".worktrees", "models", "dist",
    ".backup", ".cache", ".project-map", "output", "_superseded",
}
# 「自建一份层名表」的判据阈值：同一文件里出现 ≥N 个**不同**的层名
MIN_LAYER_NAMES = 2


def _iter_files(root):
    """扫**仓库内容**（入库文件 + 未入库但**未被 gitignore** 的文件）。

    ⛔ 不用裸 `os.walk`：那会把**未入库的残留**（如
    `neotrix-core/.neotrix/capability_registry.json` 这种旧副本）也扫进来
    ⇒ 门对着**不是仓库内容**的字节报错 ⇒ 假红、且无法通过提交修复。
    ⇒ 口径 ＝ 「入库的」∪「未入库但未忽略的」，排除 gitignore 命中的。
    """
    import subprocess
    tracked, ignored = set(), set()
    try:
        tracked = {x for x in subprocess.run(
            ["git", "-C", root, "ls-files"],
            capture_output=True, text=True, timeout=120).stdout.split("\n") if x}
        ignored = {x for x in subprocess.run(
            ["git", "-C", root, "ls-files", "--others", "--ignored", "--exclude-standard"],
            capture_output=True, text=True, timeout=120).stdout.split("\n") if x}
    except (OSError, subprocess.SubprocessError):
        pass
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if not fn.endswith(CODE_EXT):
                continue
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, root)
            if rel in ignored:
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

    # 判据 B：**引号里**的层名 = 自建匹配表（注释里的散文提及不算）
    distinct = set()
    for line in lines:
        for m in QUOTED_LAYER.finditer(line):
            if in_comment(line, m.start()):
                continue
            distinct.add(m.group(1))

    for i, line in enumerate(lines, 1):
        # 判据 A：抽象层旧写法出现在**生产代码面**
        if not _is_alias_site(line, rel) and not (test_start is not None and i - 1 >= test_start):
            for m in LEGACY_ABSTRACT.finditer(line):
                if in_comment(line, m.start()):
                    continue
                findings.append((rel, i, m.group(0), "抽象层旧写法(代码面)"))
        # 判据 B：自建一份层名清单
        if rel not in canon and len(distinct) >= MIN_LAYER_NAMES:
            if rel in KNOWN_THIRD_TABLES or rel in LEGACY_MAP_SITES:
                distinct = set()
    if rel not in canon and rel not in KNOWN_THIRD_TABLES and rel not in LEGACY_MAP_SITES \
            and len(distinct) >= MIN_LAYER_NAMES:
        findings.append((rel, 0, "%d 个层名" % len(distinct), "疑似自建层名清单"))
    return findings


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

    ⭐ 直接测 `scan_text`（判定层）⇒ 不依赖「文件发现」这层 ⇒ 夹具不会
    因「什么都没扫到」而假绿。
    """
    fails = []

    def expect(name, cond):
        if not cond:
            fails.append(name)

    node_rel = "crates/nt-core-capability-tree/src/node.rs"
    rev_rel = "neotrix-core/src/l6_meta/nt_core_self_review/nt_review_types.rs"
    other_rel = "crates/nt-core-capability-tree/src/other.rs"

    # 活态：正典处的旧写法（serde alias）⇒ 不判红
    alive = ('    #[serde(rename = "primitive", alias = "l0primitive")]\n    Primitive,\n')
    expect("正典处不判红", not scan_text(alive, node_rel))

    # 活态：正典处（REAL_DIRS）的层目录名 ⇒ 不判红
    canon_txt = ('    ("l0_substrate", ArchLayer::L0Substrate),\n'
                 '    ("l1_action", ArchLayer::L1Action),\n')
    expect("REAL_DIRS 不判红", not scan_text(canon_txt, rev_rel))

    # 死态：旧写法出现在普通代码文件 ⇒ 判红
    dead_a = '    let _old = "l0primitive";\n'
    expect("旧写法越界判红", any(x[2] == "l0primitive" for x in scan_text(dead_a, other_rel)))

    # 活态：散文式单次提及 ⇒ 不判红（判据 B 要 ≥2 个引号层名）
    prose = "// 顺带提一句 l5_cognition 目录\n"
    expect("单次提及不判红", not any(x[3] == "疑似自建层名清单" for x in scan_text(prose, other_rel)))

    # 死态：自建一份层名表（≥2 个引号层名）⇒ 判红
    dead_b = '    match s { "l0_substrate" => 0, "l1_action" => 1, _ => 9 }\n'
    expect("自建清单判红",
           any(x[3] == "疑似自建层名清单" for x in scan_text(dead_b, other_rel)))

    # 活态：清理后 ⇒ 不再判红
    fixed = "    match s { _ => 9 }\n"
    expect("清理后不判红", not scan_text(fixed, other_rel))

    if fails:
        print("selftest FAIL: %s" % ", ".join(fails))
        return 1
    print("selftest ok: nt_layer_vocab")
    return 0

#!/usr/bin/env python3
"""nt_layer_vocab — 层词汇融合门（T0-4）：两条正交轴的**名字空间不得相交**

## 背景

本仓有**两条正交的轴**，此前都写成 `L<N>` 开头 ⇒ 在同一命名空间里撞名：

| 轴 | 含义 | 正典定义处 |
|---|---|---|
| **A 代码层轴** | 物理目录 + 跨层依赖 DAG | `neotrix-core/src/l6_meta/nt_core_self_review/nt_review_types.rs` 的 `ArchLayer::REAL_DIRS`（`l0_substrate`…`l6_meta`） |
| **Z 抽象层轴** | 能力抽象程度 / 升迁链 | `crates/nt-core-capability-tree/src/node.rs` 的 `NodeLayer`（2026-10-21 起去前缀：`primitive`/`world`/…） |

⇒ `L4Cognition`（能力）与 `l4_emotion`（代码层）**不是同一维度的两个值**，
却在同一命名空间撞名 ⇒ 读代码的人会把它们当成可比的东西。

**解法不是拍平成一张表**（12×7 个空格 + 把伪等价永久化），而是
**让每条轴的名字空间互不相交** ＋ **层名清单只能出自它的唯一定义处**。

## 判据（本门只读，禁写）

- **A · 抽象层旧写法**：`l<N><word>` 形态（`l0primitive`/`l2world`/…）只允许出现在
  `NodeLayer` 的 `serde(alias = ...)` 里（**迁移期兼容旧数据**）⇒ 别处出现即红。
- **B · 第三份层名清单**：任何**代码/数据**文件里若出现 **≥3 个**不同的层名字符串
  ⇒ 说明它在**自建一份层名表** ⇒ 判红（除非该文件是已登记的正典处）。
  ⛔ 判据刻意用「≥3 个」而不是「出现即红」：散文/注释里**提到**某个目录名是合法的
  （如 `RUST-STANDARDS.md` 讲 `l5_cognition`），要拦的是**自建匹配表**这件事。

## 射程

只扫**代码与数据**（`.rs`/`.json`/`.py`/`.sh`/`.mjs`）。
⛔ 不扫 `.md`：散文提到层名是合法的；而且改历史交接件的正文等于篡改考古。

## 退出码

- 0 = PASS
- 1 = FAIL（列名 + 指出越界位置）
- 2 = BLOCKED（门无法判定 ⇒ 不放行也不误判）

用法：
  python3 plugins/scripts/ops/nt_layer_vocab.py [--root .] [--selftest]
"""
import argparse
import os
import re
import sys

# 两条轴各自的**正典定义处**（相对仓库根）。层名清单只允许出现在这里。
CANON_SITES = (
    "crates/nt-core-capability-tree/src/node.rs",            # 抽象层轴：NodeLayer（含 serde alias）
    "neotrix-core/src/l6_meta/nt_core_self_review/nt_review_types.rs",  # 代码层轴：ArchLayer::REAL_DIRS
    ".neotrix/layer-map.json",                                # 代码层轴：层归属真源
    "neotrix-core/tests/architecture_constraints.rs",           # 代码层轴：跨层依赖执法测试（它本就要枚举层名）
    "plugins/scripts/check-layer-deps.sh",                     # 代码层轴：跨层依赖门（它本就要枚举层名）
    "plugins/scripts/probes/check-arch-rules.sh",              # 代码层轴：层规则探针（同上）
    "plugins/scripts/ops/nt_topology.py",                     # 代码层轴：拓扑生成器的层表
    "plugins/scripts/ops/nt_mirror_scan.py",                  # 代码层轴：镜像扫描的层表
)

# 抽象层轴的**旧写法**（迁移期只允许出现在 NodeLayer 的 serde alias 里）
LEGACY_ABSTRACT = re.compile(
    r"\bl[0-8](?:primitive|composite|orchestrator|world|domainservice|memory"
    r"|application|cognition|conscious|self|capability|autonomic)\b"
)
# 代码层轴的 7 个目录名
CODE_LAYER = re.compile(r"\bl[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta)\b")

# **引号里**的层名（判据 B 的依据：匹配表必然把层名写成字符串字面量）
QUOTED_LAYER = re.compile(
    r"[\"'](l[0-6]_(?:substrate|action|perception|embodiment|emotion|cognition|meta)"
    r"|l[0-8](?:primitive|composite|orchestrator|world|domainservice|memory|application"
    r"|cognition|conscious|self|capability|autonomic))[\"']"
)

# 只扫代码与数据（散文不算）
CODE_EXT = (".rs", ".json", ".py", ".sh", ".mjs")
SKIP_DIRS = {
    ".git", "target", "node_modules", ".worktrees", "models", "dist",
    ".backup", ".cache", ".project-map", "output", "_superseded",
}
# 「自建一份层名表」的判据阈值：同一文件里出现 ≥N 个**不同**的层名
MIN_LAYER_NAMES = 2


def _iter_files(root):
    """扫**仓库内容**（入库文件 + 未入库但**未被 gitignore** 的文件）。

    ⛔ 不用裸 `os.walk`：那会把**未入库的残留**（如
    `neotrix-core/.neotrix/capability_registry.json` 这种旧副本）也扫进来
    ⇒ 门对着**不是仓库内容**的字节报错 ⇒ 假红、且无法通过提交修复。
    ⇒ 口径 ＝ 「入库的」∪「未入库但未忽略的」，排除 gitignore 命中的。
    """
    import subprocess
    tracked, ignored = set(), set()
    try:
        tracked = {x for x in subprocess.run(
            ["git", "-C", root, "ls-files"],
            capture_output=True, text=True, timeout=120).stdout.split("\n") if x}
        ignored = {x for x in subprocess.run(
            ["git", "-C", root, "ls-files", "--others", "--ignored", "--exclude-standard"],
            capture_output=True, text=True, timeout=120).stdout.split("\n") if x}
    except (OSError, subprocess.SubprocessError):
        pass
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if not fn.endswith(CODE_EXT):
                continue
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, root)
            if rel in ignored:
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

    # 判据 B：**引号里**的层名 = 自建匹配表（注释里的散文提及不算）
    distinct = set()
    for line in lines:
        for m in QUOTED_LAYER.finditer(line):
            if in_comment(line, m.start()):
                continue
            distinct.add(m.group(1))

    for i, line in enumerate(lines, 1):
        # 判据 A：抽象层旧写法出现在**生产代码面**
        if not _is_alias_site(line, rel) and not (test_start is not None and i - 1 >= test_start):
            for m in LEGACY_ABSTRACT.finditer(line):
                if in_comment(line, m.start()):
                    continue
                findings.append((rel, i, m.group(0), "抽象层旧写法(代码面)"))
        # 判据 B：自建一份层名清单
        if rel not in canon and len(distinct) >= MIN_LAYER_NAMES:
            if rel in KNOWN_THIRD_TABLES or rel in LEGACY_MAP_SITES:
                distinct = set()
    if rel not in canon and rel not in KNOWN_THIRD_TABLES and rel not in LEGACY_MAP_SITES \
            and len(distinct) >= MIN_LAYER_NAMES:
        findings.append((rel, 0, "%d 个层名" % len(distinct), "疑似自建层名清单"))
    return findings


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

