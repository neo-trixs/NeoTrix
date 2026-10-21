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
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if fn.endswith(CODE_EXT):
                yield os.path.join(dirpath, fn)


# **已知待迁移**的第三份层名清单（棘轮：迁一个删一个 ⇒ 单调收缩）。
# 每条都写明「它是什么」＋「为什么还没迁」⇒ 清单不是永久遮蔽罩。
KNOWN_THIRD_TABLES = {
    # 层序号表（自己维护 `("l1_action", 1)` 这类映射）
    "neotrix-core/src/l5_cognition/nt_core_arch_fitness.rs":
        "层序号表：自维护 layer_rank 的层名表 => 待改为引用 ArchLayer::REAL_DIRS（TODO: layer-vocab-migrate-tables）",
    # 层序号表（auto_inspector 自维护 ("l1_action", 1) 映射）
    "neotrix-core/src/l6_meta/nt_meta/auto_inspector/mod.rs":
        "层序号表：auto_inspector 自维护层名到层号的映射 => 待引用 ArchLayer::REAL_DIRS（TODO: layer-vocab-migrate-tables）",
    # 展示名表（给 wiki 渲染用的「L0 Substrate」标签）
    "neotrix-core/src/entry/wiki.rs":
        "展示名表：wiki 渲染用的层显示名 => 待引用 ArchLayer::REAL_DIRS（TODO: layer-vocab-migrate-tables）",
}


def strip_comments(line):
    """粗剥离行内注释（`//` 与 `/*`）=> 判据只看**代码面**。

    近似：字符串里的 `//`（如 URL）会被误剥 => 但本门只关心**层名**，
    而层名不以 `//` 开头 => 误剥只会让判据**更保守**（可能漏判，不会误判）。
    """
    out = []
    i = 0
    n = len(line)
    in_s = None
    while i < n:
        c = line[i]
        if in_s:
            if c == "\\" and in_s == '"':
                i += 2
                continue
            if c == in_s:
                in_s = None
            out.append(c)
            i += 1
            continue
        if c in "\"'":
            in_s = c
            out.append(c)
            i += 1
            continue
        if c == "/" and i + 1 < n and line[i + 1] in ("/", "*"):
            break
        out.append(c)
        i += 1
    return "".join(out)


# **映射表的定义点**（旧写法在这里是**表本身**，不是越界）：
#   ① NodeLayer 的 serde alias（serde 层）
#   ② roadmap.rs 的 parse_layer 兼容臂（手写解析层）
LEGACY_MAP_SITES = {
    "crates/nt-core-capability-tree/src/node.rs",          # serde alias
    "crates/nt-core-capability-tree/src/roadmap.rs",      # 手写 parse_layer 兼容臂
    "plugins/scripts/ops/capability_inventory_gate.py",   # 枚举合法性名单（LEGAL_LAYER）
    "plugins/scripts/ops/nt_layer_vocab.py",              # 本门自身（它的判据里必然列着这些名字）
}


def _is_alias_site(line, rel=""):
    """该行是否是映射表定义点上的旧写法（唯一合法位置）。"""
    if rel in LEGACY_MAP_SITES:
        return True
    return "alias" in line and "serde" in line


def scan(root):
    """返回 [(rel_path, line_no, matched_text, kind)]。"""
    findings = []
    canon = {os.path.normpath(c) for c in CANON_SITES}
    for p in _iter_files(root):
        rel = os.path.normpath(os.path.relpath(p, root))
        try:
            with open(p, encoding="utf-8", errors="replace") as fh:
                lines = fh.read().split("\n")
        except OSError:
            continue
        # 判据 B：**引号里**的层名 = 自建匹配表；注释里的散文提及不算。
        # ⛔ 判别依据：匹配表一定把层名写成**字符串字面量**（拿去 compare/match），
        #    而散文提及是 `// l0_substrate — 基座` 这种**注释形态**。
        distinct = set()
        for line in lines:
            distinct.update(QUOTED_LAYER.findall(strip_comments(line)))
        # 判据 A：抽象层旧写法**出现在生产代码面**。
        #   · 注释里提旧名 = 迁移说明 ⇒ 合法
        #   · `#[cfg(test)]` 之后 = 测试**兼容夹具**（故意喂旧值证明 alias 仍可读）⇒ 合法
        #   · 映射表定义点 ⇒ 合法（表本身就是要列旧名）
        test_start = next((i for i, l in enumerate(lines) if "#[cfg(test)]" in l), None)
        for i, line in enumerate(lines, 1):
            if _is_alias_site(line, rel):
                continue
            if test_start is not None and i - 1 >= test_start:
                continue
            code = strip_comments(line)
            for m in LEGACY_ABSTRACT.finditer(code):
                findings.append((rel, i, m.group(0), "抽象层旧写法(代码面)"))
        # 判据 B：自建层名清单
        if rel not in canon and len(distinct) >= MIN_LAYER_NAMES:
            if rel in KNOWN_THIRD_TABLES or rel in LEGACY_MAP_SITES:
                continue
            findings.append((rel, 0, "%d 个层名" % len(distinct), "疑似自建层名清单"))
    return findings


def selftest():
    """合成夹具：死态（越界 ⇒ 判红）与活态（正典处 ⇒ 不判红）都必须判对。"""
    import tempfile
    fails = []

    def check(name, cond):
        if not cond:
            fails.append(name)

    with tempfile.TemporaryDirectory() as td:
        node_dir = os.path.join(td, "crates/nt-core-capability-tree/src")
        rev_dir = os.path.join(td, "neotrix-core/src/l6_meta/nt_core_self_review")
        os.makedirs(node_dir, exist_ok=True)
        os.makedirs(rev_dir, exist_ok=True)
        # ① 正典处（NodeLayer 的 alias）⇒ 不该判红
        with open(os.path.join(node_dir, "node.rs"), "w") as fh:
            fh.write('    #[serde(rename = "primitive", alias = "l0primitive")]\n    Primitive,\n')
        # ② 正典处（REAL_DIRS）⇒ 不该判红
        with open(os.path.join(rev_dir, "nt_review_types.rs"), "w") as fh:
            fh.write('    ("l0_substrate", ArchLayer::L0Substrate),\n    ("l1_action", ArchLayer::L1Action),\n')
        check("正典处不判红", not scan(td))
        # ③ 越界：旧写法出现在普通代码文件 ⇒ 判红
        with open(os.path.join(node_dir, "other.rs"), "w") as fh:
            fh.write('    let _old = "l0primitive";\n')
        f = scan(td)
        check("旧写法越界判红", any(x[2] == "l0primitive" for x in f))
        # ④ 散文式单次提及**不**判红（判据 B 要 ≥3 个）
        with open(os.path.join(node_dir, "other.rs"), "w") as fh:
            fh.write("// 顺带提一句 l5_cognition 目录\n")
        f = scan(td)
        check("单次提及不判红", not any(x[3] == "疑似自建层名清单" for x in f))
        # ⑤ 自建一份层名表（≥3 个不同层名）⇒ 判红
        with open(os.path.join(node_dir, "other.rs"), "w") as fh:
            fh.write('    match s { "l0_substrate" => 0, "l1_action" => 1, "l2_perception" => 2, _ => 9 }\n')
        f = scan(td)
        check("自建清单判红", any(x[3] == "疑似自建层名清单" for x in f))
        # ⑥ 清理后 ⇒ 不再判红
        with open(os.path.join(node_dir, "other.rs"), "w") as fh:
            fh.write("    match s { _ => 9 }\n")
        check("清理后不判红", not scan(td))

    if fails:
        print("selftest FAIL: %s" % ", ".join(fails))
        return 1
    print("selftest ok: nt_layer_vocab")
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(description="层词汇融合门：两条正交轴的名字空间不得相交")
    ap.add_argument("--root", default=".")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)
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
