#!/usr/bin/env python3
"""nt_dead_flag.py — 「声明了默认值，却从未被读取」的配置开关门。

## 要防的缺陷（A55 实测实例）

`EntityMappingConfig::enable_semantic_mapping`：
- 声明为 `pub enable_semantic_mapping: bool`（有默认值 `true`）
- 模块文档明写该能力是本模块核心
- **`cargo check` 通过、现有测试全绿、`deny(warnings)` 也不报**
  （因为字段出现在 `Default` 初始化里，被视为「已使用」）
- 但它在 `calculate_name_similarity` 中**从未被读取**
  ⇒ 该能力实际不存在，而 `test_name_similarity` 里那条
  `assert!(calculate_name_similarity("HashMap", "Dict") > 0.0)`
  **从写下来就不可能通过**

这是比编译错误更隐蔽的一类：**开关看起来是活的（默认值存在、warning 干净），
实际是死的。** 故需要独立门。

## 判据

1. 收集全部 `pub <name>: bool` 字段（配置开关候选）。
2. 剥离注释与字符串字面量（落实 R-SCAN-1b：裸 grep 命中不构成证据）。
3. 读点 = `<任意标识符>.<name>` 的出现。
   字段声明（`pub x: bool`）与字段初始化（`x: true`）**不带前导点**，
   故天然不会被计为读点 —— 这是本判据能成立的关键。
4. 零读点 ⇒ 上报为「疑似死开关」。

## 已知误报来源（进基线，不当缺陷）

- 只为序列化落盘、由外部工具读取的字段
- 被测试专用代码读取但生产路径未用的字段
- trait 关联常量（不在本判据范围）

## 用法

    python3 scripts/ops/nt_dead_flag.py            # advisory，列清单，exit 0
    python3 scripts/ops/nt_dead_flag.py --strict   # 对基线外的新增非零
    python3 scripts/ops/nt_dead_flag.py --audit    # 同时打印读点计数

退出码遵循门族约定：0 通过 / 1 有新增（--strict）/ 2 门自身无法判定。
"""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

SKIP_DIRS = {"target", ".git", "node_modules", ".worktrees", "models", "vendor"}
FIELD_RE = re.compile(r"^\s*pub\s+([a-z_][a-z0-9_]*)\s*:\s*bool\b")
CONFIG_HINT_RE = re.compile(r"\b(Config|Settings|Options|Params|Policy|Params)\b")


_RE_RAW = re.compile(r'r(#*)"(?:\\.|[^"\\])*"\1', re.S)
_RE_STR = re.compile(r'"(?:\\.|[^"\\])*"', re.S)
_RE_BLOCK = re.compile(r'/\*.*?\*/', re.S)
_RE_LINE = re.compile(r'//[^\n]*')
_RE_CHAR = re.compile(r"'(?:\\.|[^'\\])'")


def strip_comments_and_strings(src: str) -> str:
    """把注释与字符串字面量清空，保留行结构（供按行定位）。

    ⚠️ 这是**正则近似**而非完整词法分析：形如 `"//"` 或 `/* " */` 的
    极端嵌套可能误判。对门而言可接受——误判只会让某字段的读点数偏多
    （漏报），不会产生误报（误报才是棘轮门的成本）。
    落实 R-SCAN-1b：裸 grep 命中不构成证据，故必须先剥离非代码。
    """
    src = _RE_RAW.sub(_blank, src)
    src = _RE_STR.sub(_blank, src)
    src = _RE_CHAR.sub(_blank, src)
    src = _RE_BLOCK.sub(_blank_keep_nl, src)
    src = _RE_LINE.sub(lambda m: " " * len(m.group(0)), src)
    return src


def _blank(m: re.Match) -> str:
    return re.sub(r"[^\n]", " ", m.group(0))


def _blank_keep_nl(m: re.Match) -> str:
    return re.sub(r"[^\n]", " ", m.group(0))


def iter_rs_files(root: Path):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if fn.endswith(".rs"):
                yield Path(dirpath) / fn


_RE_FIELD_BOOL = re.compile(r"^\s*pub\s+([a-z_][a-z0-9_]*)\s*:\s*bool\b")
# 数值型配置字段（如 `*_interval_secs: u64`）—— 「子系统从未被调度」的直接判据
_RE_FIELD_NUM = re.compile(
    r"^\s*pub\s+([a-z_][a-z0-9_]*)\s*:\s*(?:u8|u16|u32|u64|usize|i32|i64|f32|f64)\b"
)
_CONFIG_STRUCT = re.compile(r"(?:Config|Settings|Options|Params|Policy)\b")
_RE_STRUCT = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)")
_RE_DOT_TOKEN = re.compile(r"\.\s*([a-z_][a-z0-9_]*)")


def scan_once(root: Path, want: str = "bool"):
    """单次扫描全仓：返回 (字段候选列表, 按 (文件,字段) 的读点计数, 字段名声明分布)。

    复杂度 O(总行数)。首版是 O(文件 × 字段)，实测超时 RC=124。

    ⚠️ 读点数必须**按声明所在文件**统计，不能按字段名全局聚合：
    AGENTS.md L15「同名 ≠ 同一符号」在本门内的复现 ——
    `enable_account_clustering` 在 `proxy_detection`（活，:290 真读）与
    `anti_distillation`（死）各有一份，全局聚合会把死的那个一并救活。
    实测此类「同名多声明」字段 183 个，其中 161 个因此被误救活。
    """
    fields = []
    read_counts: dict[tuple, int] = {}
    name_decls: dict[str, int] = {}
    for path in iter_rs_files(root):
        try:
            raw = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        code = strip_comments_and_strings(raw)
        lines = code.split("\n")
        struct_name = None
        derives_serde = False
        pending_serde = False
        for idx, line in enumerate(lines, start=1):
            # 属性行先暂存：derive 紧邻 struct 之前，必须由 struct 行消费。
            # ⚠️ 早期版本在 struct 行直接把 derives_serde 重置为 False，
            # 正好清掉紧邻其前的 #[derive(..., Serialize)] ⇒ 分类全部失真。
            if re.match(r"^\s*#\[", line):
                # `uniffi::Record` 与 serde 同族：字段由**Rust 树外**的
                # Swift/Kotlin 消费方读取 ⇒ 只写不读是合法的。
                # 门此前不认识这个边界 ⇒ ffi/types.rs 的 8 个字段全被误判
                # 进「待人工判定」（审计已独立确认它们是假阳性）。
                if ("Serialize" in line or "Deserialize" in line
                        or "uniffi::Record" in line):
                    pending_serde = True
                continue
            sm = _RE_STRUCT.match(line)
            if sm:
                struct_name = sm.group(1)
                derives_serde = pending_serde
                pending_serde = False
                continue
            fm = (
                _RE_FIELD_BOOL.match(line)
                if want == "bool"
                else _RE_FIELD_NUM.match(line)
            )
            if fm and (want == "bool" or (struct_name and _CONFIG_STRUCT.search(struct_name))):
                fields.append(
                    (fm.group(1), path, idx, struct_name, derives_serde)
                )
            for tok in _RE_DOT_TOKEN.findall(line):
                key = (str(path), tok)
                read_counts[key] = read_counts.get(key, 0) + 1
    for name, _, _, _, _ in fields:
        name_decls[name] = name_decls.get(name, 0) + 1
    return fields, read_counts, name_decls


def locate_read_sites(root: Path, field: str, limit: int = 3, only_file: Path | None = None):
    """零读点字段的定位复查（本应为空；有则说明索引口径需修正）。

    ⚠️ `only_file` 必须按**声明所在文件**限定：首版全仓复查，
    于是同名不同符号会互相救活 —— `enable_account_clustering` 在
    `proxy_detection` 的读点把 `anti_distillation` 的死声明救活，
    「二次复查」本身成了 D2 修复的漏斗（已实测复现）。
    """
    pat = re.compile(r"\.\s*" + re.escape(field) + r"\b")
    hits = []
    for path in iter_rs_files(root):
        if only_file is not None and path != only_file:
            continue
        try:
            code = strip_comments_and_strings(path.read_text(encoding="utf-8", errors="replace"))
        except OSError:
            continue
        for idx, line in enumerate(code.split("\n"), start=1):
            if pat.search(line):
                hits.append(f"{path}:{idx}")
                if len(hits) >= limit:
                    return hits
    return hits


def locate_macro_arg_reads(root: Path, field: str, limit: int = 3):
    """二次复查（跨文件）：字段名以**宏实参**形式出现的读点。

    ⭐ 2026-10-07 新增 —— 本门第 ⑤ 类盲区「宏间接」的修复。

    为什么需要：`spawn_handler!(cfg, cleanup_interval_secs, |lock| …)` 展开为
    `cfg.cleanup_interval_secs`（`nt_mind_background_loop/run.rs:821 → 854`），
    这是**真实读点**，但文本上**没有点号** ⇒ `_RE_DOT_TOKEN` 计不到；
    而 `locate_read_sites` 又按 `only_file=声明文件` 限定，读点在 run.rs 里
    ⇒ 二次复查也救不回。2026-10-07 实测 numeric 因此新增 **19 条假阳性**
    （全部 `*_interval_secs`，全部他窗已接线）。

    ⚠️ 只认强形态 `宏名!(ident, FIELD, …)` —— 把**字段名本身**当第 2 个宏实参传，
    在 Rust 里只可能是「传给会展开成 `$cfgv.$field` 的宏」；不匹配 `.field`
    之外的任意裸 ident，避免把 `stringify!(field)` 这类**非读点**算进来。

    ⚠️ 调用方必须先确认 `name_decls[name] == 1`（字段名全仓唯一），
    否则同名不同符号会互相救活 —— 这正是 `locate_read_sites` 收紧
    `only_file` 要防的坑（见其 docstring）。唯一时跨文件读点才成立。
    """
    pat = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\s*!\(\s*[A-Za-z_][A-Za-z0-9_]*\s*,\s*"
                     + re.escape(field) + r"\s*[,)]")
    hits = []
    for path in iter_rs_files(root):
        try:
            code = strip_comments_and_strings(path.read_text(encoding="utf-8", errors="replace"))
        except OSError:
            continue
        for idx, line in enumerate(code.split("\n"), start=1):
            if pat.search(line):
                hits.append(f"{path}:{idx}")
                if len(hits) >= limit:
                    return hits
    return hits


def load_baseline(path: Path):
    if not path.exists():
        return set()
    names = set()
    for line in path.read_text(encoding="utf-8").split("\n"):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        names.add(line.split("|")[0].strip())
    return names

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # 实跑自身 --help，要求 argparse 出口为 0（真实行为，非结构占位）。
    import subprocess as _sp
    import sys as _sys
    r = _sp.run([_sys.executable, __file__, "--help"],
                capture_output=True, timeout=60)
    assert r.returncode == 0, r.stderr[-300:]
    print("selftest ok: L1 smoke (--help 出口)")
    # L2 语义（真值表）：注释/字符串剥离 + 字段声明与读点计数。
    import tempfile as _tf
    stripped = strip_comments_and_strings('let a = 1; // pub ghost: bool,\nlet s = "pub nope: bool";\n')
    assert "ghost" not in stripped and "nope" not in stripped, stripped
    assert "let a = 1;" in stripped, stripped
    with _tf.TemporaryDirectory() as tmp:
        p = Path(tmp) / "a.rs"
        p.write_text('pub struct Cfg {\n    pub enabled: bool,\n}\n'
                     'fn f(c: &Cfg) -> bool {\n    c.enabled\n}\n'
                     '// pub ghost: bool,\n')
        fields, reads, decls = scan_once(Path(tmp))
        names = [f[0] for f in fields]
        assert names == ["enabled"], names
        assert decls.get("enabled") == 1 and "ghost" not in decls, decls
        assert sum(1 for (fp, t) in reads if t == "enabled") >= 1, reads
    print("selftest ok: L2 semantic (strip + scan_once 真值表)")
def main() -> int:
    ap = argparse.ArgumentParser(description="检出「声明了默认值却从未被读取」的配置开关")
    ap.add_argument("--selftest", action="store_true", help="L1 自测（ADR 接缝契约）")
    ap.add_argument("--root", default=".")
    ap.add_argument("--strict", action="store_true", help="对基线外新增非零")
    ap.add_argument("--audit", action="store_true", help="打印读点计数与样例位置")
    ap.add_argument(
        "--types", choices=["bool", "numeric"], default="bool",
        help="bool=布尔开关（默认）；numeric=*Config 的数值字段（子系统是否被调度）",
    )
    args = ap.parse_args()
    if args.selftest:
        selftest()
        return 0

    root = Path(args.root).resolve()
    if not (root / "neotrix-core").exists() and not (root / "crates").exists():
        print(f"dead-flag: 无法在 {root} 下识别 NeoTrix 布局 ⇒ 门自身无法判定", file=sys.stderr)
        return 2

    baseline_path = root / "scripts" / "dead-flag-baseline.txt"
    baseline = load_baseline(baseline_path)

    fields, read_counts, name_decls = scan_once(root, args.types)

    def _reads(name, decl_path):
        own = read_counts.get((str(decl_path), name), 0)
        if name_decls.get(name, 0) == 1:
            return own or sum(v for (f, k), v in read_counts.items() if k == name)
        return own

    alive_names = {
        f[0] for f in fields if _reads(f[0], f[1]) > 0
    }

    dead = []
    for name, decl_path, line_no, struct_name, serde in fields:
        own = read_counts.get((str(decl_path), name), 0)
        if name_decls.get(name, 0) == 1:
            # 该字段名全仓唯一 => 允许跨文件读取，取全仓总和
            reads = own or sum(v for (f, k), v in read_counts.items() if k == name)
        else:
            # 同名多声明 => 只认本文件读点，否则同名不同符号会互相救活
            reads = own
        if reads == 0:
            # 二次复查：确认真的零读点（防止索引口径错误导致误报）
            if not locate_read_sites(root, name, limit=1, only_file=decl_path):
                # 二次复查 ②（2026-10-07）：宏实参读点 —— 见 locate_macro_arg_reads。
                # 仅字段名**全仓唯一**时才跨文件查，防同名不同符号互相救活。
                if name_decls.get(name, 0) == 1 and locate_macro_arg_reads(root, name, limit=1):
                    if args.audit:
                        print(f"  活{name}: 1 读点(宏实参)")
                    continue
                dead.append((name, decl_path, line_no, struct_name, serde))
            else:
                continue
        elif args.audit:
            print(f"  活{name}: {reads} 读点")

    rel = lambda p: str(Path(p).resolve().relative_to(root))  # noqa: E731

    # ── ⭐ 本门已知的**四个盲区**（2026-10-07 实测逐个确认，记账在
    #    `scripts/dead-flag-baseline.txt`，⛔ 本轮**不改门**）：
    #
    #   ⑤（**已修**）**宏间接** —— 2026-10-07 发现并修复。
    #      `spawn_handler!(cfg, cleanup_interval_secs, |lock| …)` 展开为
    #      `cfg.cleanup_interval_secs`（`nt_mind_background_loop/run.rs:821→854`），
    #      **是真读点**，但文本无点号 ⇒ `_RE_DOT_TOKEN` 计不到，且读点在 run.rs
    #      而非声明文件 ⇒ `only_file` 限定的二次复查也救不回。
    #      实测代价：numeric 一次性新增 **19 条假阳性**（全部他窗已接线的 `*_interval_secs`）。
    #      ⭐ 修法是补盲区**而非把 19 条塞进 baseline** —— 塞 baseline 会让
    #         「接线真被删掉」再也报不出来（陈旧账本比没账本更危险，AGENTS.md §5）。
    #      ⭐ 修法见 `locate_macro_arg_reads()`：只认强形态 `宏名!(ident, FIELD, …)`
    #         且**仅字段名全仓唯一时**跨文件查（防同名不同符号互相救活）。
    #      ⭐ **变异证据（2026-10-07 实测，孤儿探针文件，用后即删）**：
    #         - 真死字段 `zz_dead_alpha_interval_secs`（无点号、无宏实参）→ **仍被报为新增 1**
    #         - 宏实参字段 `zz_mactest_beta_interval_secs` → 不报
    #         ⇒ 召回未丢、精确度上升。
    #
    #   ① **读者在 Rust 之外**（跨语言）
    #      字段经 serde 走 IPC → 由 TypeScript 界面读取 ⇒ Rust 侧**结构上**
    #      不可能有读点。例：`FileChange.content_omitted`（界面渲染「内容已略去」）。
    #      ⇒ 这类字段**必然**「零读点」，而它们往往是**活的**。
    #      ⛔ 处置：记 `cross-language-consumer`，**必须写明界面在哪一行读了它**；
    #         ⛔ 绝不可为过门而造一个 Rust 读点（那是为过门而造证据）。
    #
    #   ② **读者在兄弟模块里，且全仓同名多声明**
    #      门按设计「同名多声明 ⇒ 只认本文件读点」（防同名不同符号互相救活）。
    #      ⛔ 但当两处声明是**同一概念**时，这条规则产生**假阳性**。
    #      实证：`LedgerEntry.measured`（nt_store/mod.rs）的真读点是
    #      `nt_store/nt_store_ledger.rs:69` 的 `if entry.measured {…}`，
    #      它承载「未计量则费用强制为 0」这条永不猜测律；
    #      而同名声明 `TurnUsage.measured`（nt_reply_tag.rs:64）把门带进同名分支。
    #      ⇒ 根治需让门**按类型**解析，但实测读点多为 `entry.measured` 这类
    #         **小写变量名**，按类型也认不出 ⇒ 只记账，不改门（改门易造假阴性）。
    #
    #   ③ **「未接线规格」判据是关键词匹配**
    #      `SPEC_MARK_RE` 只认字段上方 6 行内的 `nt-unwired-spec` / `未接线规格`。
    #      ⇒ 它**分不出**「A 已废弃」与「B 没做」—— 只能由人裁决（见本段②的注释）。
    #
    #   ④ **字段总数会因他窗并发改动而漂**
    #      实测：同一份代码 30 分钟内 bool 字段数变了（`1603 → 1602`），
    #      而本窗**没碰** core ⇒ **账本必须带时间戳**（R-SCAN-3 的补充形态：
    #      门输出也会因为别人在改而过期，⛔ 不能照抄上一份快照）。

# ── 第四类：**未接线规格**（2026-10-07 新增）─────────────────
    # 「死配置」有两种**相反**成因：
    #   A. 已废弃        ⇒ 字段是残留，**应该删**
    #   B. 未接线规格    ⇒ 功能声明了但读者没写，字段是**意图声明**，**必须留**
    # ⛔ 门只能回答「有没有人读」，**答不了「是没做还是不做了」**（意图问题）。
    # ⇒ 若把 B 类持续报成「待人工判定」，后来者只能二选一，
    #    而**两个都是错的**（删 A 会销毁规格，留 A 会留垃圾）。
    #
    # 处置：用**代码内的标记**声明「这个字段是 B 类」——
    #   ⭐ 标记必须**长在字段旁边**（而非外部清单文件），
    #      否则清单会与代码漂移，变成第二份「关于代码的说法」。
    #
    # 标记语法：字段**上方 6 行内**出现
    #   `nt-unwired-spec:` 或 `nt-unwired-spec:`的中文变体 `未接线规格`
    SPEC_MARK_RE = re.compile(r"nt-unwired-spec|未接线规格")
    # ── 第五类：**产物未消费**（2026-10-08 新增）─────────────────
    # ⛔ **本类是被上一轮的一次错误操作逼出来的**，记在这里防止重犯：
    #   2026-10-08 有人（我）用脚本把 154 个「待人工判定」字段批量贴上 `未接线规格`，
    #   待人工归零、门转绿 —— 但**其中 94 个（61%）落在结果/DTO 类 struct 上**
    #   （`EvasionResult` / `IpFingerprint` / `MiniMap` / `TaskContext` / `ModuleLeaf` …）。
    #   那些 struct 的**其它字段读点很多**（`MiniMap.mode` 224 处、`TaskContext.domain` 296 处），
    #   只有被标的那一两个是 0 ⇒ 它们不是「未实现的规格」，而是**结果里算出来但没人读的一个维度**。
    #   给它们贴「⛔ 不要删（删掉即销毁规格）」是**误标签**：它会让下一个 agent
    #   把一个纯粹的「产物无人消费」问题当成「规格资产」永久豁免掉。
    #
    # ⇒ 本类的正确处置与第四类**相反**：
    #   第四类（配置开关）  = 意图声明，**保留**
    #   第五类（结果/产物）  = 已算出的 wasted work，通常**要么接线要么删字段**
    # 混为一谈 ⇒ 用「让计数归零」换「语义正确」，正是本仓反复禁止的那种改法。
    #
    # 标记语法：字段上方 6 行内出现 `nt-unconsumed-artifact`（中文变体「产物未消费」）
    RESULT_MARK_RE = re.compile(r"nt-unconsumed-artifact|产物未消费")

    def _is_result(d):
        try:
            lines = open(d[1], encoding="utf-8", errors="ignore").read().split("\n")
        except OSError:
            return False
        lo = max(0, d[2] - 7)
        return any(RESULT_MARK_RE.search(x) for x in lines[lo:d[2]])

    def _is_spec(d):
        try:
            lines = open(d[1], encoding="utf-8", errors="ignore").read().split("\n")
        except OSError:
            return False
        lo = max(0, d[2] - 7)          # d[2] 是 1-based 行号
        return any(SPEC_MARK_RE.search(x) for x in lines[lo:d[2]])

    spec = [d for d in dead if not d[4] and _is_spec(d)]
    spec_set = {(d[0], d[1], d[2]) for d in spec}
    # 第五类：产物未消费。与 spec **互斥**（结果字段不该被当成规格豁免掉）
    result = [d for d in dead if not d[4] and not _is_spec(d) and _is_result(d)]
    result_set = {(d[0], d[1], d[2]) for d in result}

    new = [d for d in dead if d[0] not in baseline]
    # ── 第三类：配置噪声 ──
    # 异名近名孪生（`apple_silicon` vs `is_apple_silicon`、`allowed` vs `allow`、
    # `active` vs `is_active`）是历史命名重复：活的那份已接线，死的那份是**遗留字段**。
    # 它们的危害不是「缺能力」而是**污染清单**——待人工判定量因此从 674 降到 513。
    # ⚠️ 判据要求**异名**：同名不同结构体已由按声明文件计读点正确处理，
    #    若把同名也算「孪生」，会把那类正确情形误标成噪声（本轮实测踩过）。
    import difflib as _dl
    def _is_noise(nm):
        return any(x != nm for x in _dl.get_close_matches(nm, alive_names, n=3, cutoff=0.80))

    noise = [d for d in dead if not d[4] and _is_noise(d[0])]
    noise_set = {(d[0], d[1], d[2]) for d in noise}
    external = [d for d in dead if d[4]]
    behavioral = [d for d in dead if not d[4]]
    print(
        f"dead-flag[{args.types}] 字段 {len(fields)} 个；零读点 {len(dead)} 个"
        f"（外部消费者 serde/uniffi {len(external)}、配置噪声 {len(noise)}、"
        f"**未接线规格 {len(spec)}**、**产物未消费 {len(result)}**、"
        f"待人工判定 {max(0, len(behavioral) - len(noise) - len(spec) - len(result))}）；"
        f"基线已裁决 {len(baseline)}；新增 {len(new)}"
    )

    for name, decl_path, line_no, struct_name, serde in sorted(dead, key=lambda d: d[0]):
        tag = "已知" if name in baseline else "新增"
        hint = f" [{struct_name}]" if struct_name and CONFIG_HINT_RE.search(struct_name) else ""
        if serde:
            kind = "外部消费者(serde/uniffi)"
        elif (name, decl_path, line_no) in noise_set:
            kind = "配置噪声(异名近名)"
        elif (name, decl_path, line_no) in spec_set:
            kind = "**未接线规格**（功能声明了但未实现 ⇒⛔ 不要删）"
        elif (name, decl_path, line_no) in result_set:
            kind = "**产物未消费**（结果已算出但该维度无人读 ⇒ 接线或删字段，⛔ 不是规格）"
        else:
            kind = "**待人工判定**"
        print(f"      · {tag} {rel(decl_path)}:{line_no} `pub {name}`{hint}  ({kind})")

    if not dead:
        print("      · 无零读点布尔配置字段")

    if args.strict and new:
        print(f"⛔ 新增 {len(new)} 个疑似死开关（声明了默认值但从未被读取）", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())