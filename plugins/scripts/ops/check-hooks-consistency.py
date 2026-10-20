#!/usr/bin/env python3
"""neocode hooks「事件表 ↔ 触发点」一致性门（2026-10-20 立）。

# 为什么需要这道门

`crates/nt-neocode-rules/src/nt_neocode_hooks.rs` 的 `HookEvent` 枚举是 neocode
hooks 的**事件表**（上游全集 33 变体，CC-H2）。设计文档
`docs/architecture/design/DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md` §D8.7
明确：33 个事件里**只有 6 个有真实触发点**，其余 **27 个是「留表」**
（有枚举、无触发点，按设计保留）。

「留表」本身是**有意的诚实记录**，不是缺陷。但它有一个**结构上的漏洞**：
留表是白名单式登记，**加一个枚举变体不需要改任何东西** ⇒ 事件表可以
**悄悄变大**（变体进了 `name()`/`parse()`，但既没接线、也没进留表登记）。
裁决 F5 要求把这道缝堵上。

本门断言（全部可复算）：

    E（枚举变体数） == W（已注册触发点数） + L（留表白名单数）

外加**四条集合判据**（任一不成立即红）：

| 判据 | 内容 |
|---|---|
| C1 | `E != W + L` ⇒ 数量对不上 |
| C2 | 枚举里既没有触发点、也不在白名单的事件 ⇒ 红（这就是「悄悄变大」） |
| C3 | 白名单里已不存在的事件（枚举里已删）⇒ 红 |
| C4 | 同一事件同时在接线名单与留表白名单 ⇒ 红 |
| C5 | 声明的接线名单 `wired_events()` 与**实测触发点**不一致 ⇒ 红 |
| C6 | 留表白名单出现**新事件**（相对基线）⇒ 红（须显式确认） |

# 三个数据源（互相独立 ⇒ 交叉校验有意义）

- **E（事件表）**：解析 `nt_neocode_hooks.rs` 的 `pub enum HookEvent { … }` 变体。
  另交叉校验 `name()` 的 33 个 match 臂与 `parse()` 的 33 个反查臂（三处必须同集）。
- **W（已注册触发点·声明面）**：解析 `nt_neocode_hook_run.rs` 的
  `pub fn wired_events() -> &'static [HookEvent]`。
- **T（已注册触发点·实测面）**：静态扫全仓 Rust **生产码**里
  `HookEvent::<变体>` 的出现（**排除 `#[cfg(test)]` 与 `#[test]` 标注的项、
  排除规则 crate 本体**）。
  ⇒ C5 断言 `W == T`：**声明了却没接线**（W−T）与**接了线却没声明**（T−W）都红。
- **L（留表白名单）**：本文件内 `LEAVE_TABLE` 常量，逐条抄自 DESIGN §D8.7 的
  七个分组；`LEAVE_TABLE_BASELINE` 是**本门建立时（2026-10-20）已被确认的**
  27 条基线 ⇒ C6 靠它发现「留表白名单新增事件」。

# 白名单推导口径（可复核）

DESIGN §D8.7 的正文用 `A/B` 简写（如 `SubagentStart/Stop`），**不是 27 个
全名逐字列举**。本门的 `LEAVE_TABLE` 是**把七个分组的简写展开成全名**后得到
的，展开依据是 `nt_neocode_hooks.rs` 的枚举变体名（`A/B` ⇒ 取「以 B 结尾且
与 A 共享最长公共前缀」的枚举变体）。分组与计数（8/4/3/3/6/2+1＝27）与
DESIGN §D8.7 原文逐项一致，并由本门**每次运行**回读该节做交叉校验
（`DESIGN §D8.7` 分组数向量 vs 本门分组数向量）。

# 复跑命令

    python3 plugins/scripts/ops/check-hooks-consistency.py            # 判定
    python3 plugins/scripts/ops/check-hooks-consistency.py --strict    # 同上（本门是绝对判据）
    python3 plugins/scripts/ops/check-hooks-consistency.py --selftest # 自证会红
    python3 plugins/scripts/ops/check-hooks-consistency.py --list     # 打印名单

手工复算（判据可复算，脚本每次运行也会打印这几条）：

    rg -n '^\\s*[A-Z][A-Za-z0-9]*,\\s*$' crates/nt-neocode-rules/src/nt_neocode_hooks.rs
    rg -n 'HookEvent::' crates/nt-neocode-rules/src/nt_neocode_hook_run.rs
    rg -n 'HookEvent::' neotrix-core/src crates desktop-ui/src --glob '*.rs'

# ⚠️ 已知边界 / 误报风险（如实声明，不假装覆盖）

1. **静态匹配看不到动态派发**：触发点判据是「生产码里出现
   `HookEvent::X`」。若将来某事件经**运行时构造**（如 `HookEvent::parse(name)`
   的结果被派发）而没有字面量 `HookEvent::X`，本门会报「声明了却没触发点」。
   ⇒ 那时该门应改为**双源判据**（字面量 ∪ 显式登记表），而不是放宽本门。
2. **同名 ≠ 同一符号**：全仓另有 3 个 `HookEvent` 枚举（`neotrix-core/src/agent.rs`、
   `l6_meta/nt_behavior_recipe.rs`、`l5_cognition/nt_mind/nt_mind_hook.rs`）。
   本门按「该文件是否引用 `nt_neocode_rules` 的 `HookEvent`」判定类型归属，
   不按名字认。
3. **测试区剔除是启发式**（属性行 → 花括号配平）。标记同时认 `#[cfg(test)]`
   与 **`#[test]`**（bin crate 里大量顶层 `#[test] fn` 不在 `#[cfg(test)] mod`
   内，只认前者会漏剔 ⇒ 会把测试里的引用当触发点＝误报）。带宏生成测试
   或非常规嵌套时仍可能漏剔。方向偏保守：宁可漏剔（少报）也不误剔（多报）。
4. **白名单是硬编码登记**：新增留表事件必须**同时**改 `LEAVE_TABLE` 与
   `LEAVE_TABLE_BASELINE`（两处 diff 都会出现在评审里 ⇒ 不静默）。
5. **规则 crate 本体被排除出触发点扫描面**：若将来在
   `crates/nt-neocode-rules/` 内部新增真实触发点，本门会报「声明了却没触发点」
   ⇒ 那时应把该 crate 的一部分纳入扫描面，而不是放宽本门。
6. 本门**只读**（除 `--selftest` 会在 `mktemp` 目录里造夹具）。
"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
PREFIX = "[hooks-consistency]"

# ── 源文件（相对仓根）────────────────────────────────────────────────────
RULES_DIR = "crates/nt-neocode-rules"
HOOKS_RS = f"{RULES_DIR}/src/nt_neocode_hooks.rs"
HOOK_RUN_RS = f"{RULES_DIR}/src/nt_neocode_hook_run.rs"
DESIGN_MD = "docs/architecture/design/DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md"

# ── 触发点扫描面 ────────────────────────────────────────────────────────
# 全仓 Rust 生产码。规则 crate 本体**排除**：它是「事件表 + 接线声明面」，
# 不是触发面（含 `name()`/`parse()`/超时表等大量 `HookEvent::` 引用）。
SCAN_ROOTS = ("neotrix-core/src", "crates", "desktop-ui/src")
SCAN_EXCLUDE = (f"{RULES_DIR}/",)

# ── 留表白名单（DESIGN §D8.7「其余 27 事件（留表；分组理由）」）─────────
# 分组键 → （DESIGN 原文分组名，DESIGN 原文条数）
GROUPS: dict[str, tuple[str, int]] = {
    "subagent": ("子代理／任务面", 8),
    "compact": ("压缩／失败面", 4),
    "model": ("模型／显示面", 3),
    "notify": ("通知／指令面", 3),
    "env": ("配置／环境／文件面", 6),
    "permission": ("权限面", 2),
    "expand": ("未展开面", 1),
}

# 事件名 → 分组键。逐条抄自 DESIGN §D8.7 七个分组（`A/B` 简写已展开成全名）。
LEAVE_TABLE: dict[str, str] = {
    # 通知／指令面 3
    "Setup": "notify",
    "Notification": "notify",
    "InstructionsLoaded": "notify",
    # 未展开面 1
    "UserPromptExpansion": "expand",
    # 压缩／失败面 4
    "StopFailure": "compact",
    "PostToolUseFailure": "compact",
    "PreCompact": "compact",
    "PostCompact": "compact",
    # 权限面 2
    "PermissionRequest": "permission",
    "PermissionDenied": "permission",
    # 子代理／任务面 8
    "PostToolBatch": "subagent",
    "SubagentStart": "subagent",
    "SubagentStop": "subagent",
    "TaskCreated": "subagent",
    "TaskCompleted": "subagent",
    "Elicitation": "subagent",
    "ElicitationResult": "subagent",
    "TeammateIdle": "subagent",
    # 模型／显示面 3
    "PreModelSwitch": "model",
    "PostModelSwitch": "model",
    "MessageDisplay": "model",
    # 配置／环境／文件面 6
    "ConfigChange": "env",
    "CwdChanged": "env",
    "DirectoryAdded": "env",
    "FileChanged": "env",
    "WorktreeCreate": "env",
    "WorktreeRemove": "env",
}

# ── 留表白名单基线（本门建立时 2026-10-20 已确认的 27 条）──────────────
# 用途：C6「留表白名单新增事件」。新增留表事件必须**同时**改 LEAVE_TABLE
# 与本基线 ⇒ 两处 diff 都会进评审 ⇒ 不可能静默增长。
LEAVE_TABLE_BASELINE: frozenset[str] = frozenset(
    {
        "Setup",
        "Notification",
        "InstructionsLoaded",
        "UserPromptExpansion",
        "StopFailure",
        "PostToolUseFailure",
        "PreCompact",
        "PostCompact",
        "PermissionRequest",
        "PermissionDenied",
        "PostToolBatch",
        "SubagentStart",
        "SubagentStop",
        "TaskCreated",
        "TaskCompleted",
        "Elicitation",
        "ElicitationResult",
        "TeammateIdle",
        "PreModelSwitch",
        "PostModelSwitch",
        "MessageDisplay",
        "ConfigChange",
        "CwdChanged",
        "DirectoryAdded",
        "FileChanged",
        "WorktreeCreate",
        "WorktreeRemove",
    }
)


# ============================================================================
# 解析层（纯函数；夹具与真仓共用同一套代码 ⇒ 自测证明的是真判据）
# ============================================================================


class ParseError(Exception):
    """无法判定（源文件形状变了）⇒ 退出码 2，**不**报 PASS。"""


def _mask(text: str) -> str:
    """把行注释 / 字符串字面量 / 字符字面量涂成空格（**保留位置与换行**）。

    用于：① 花括号配平不被字符串里的 `{` 干扰；② 注释里的 `HookEvent::`
    不被当成代码引用。
    """
    out = list(text)
    n = len(text)
    i = 0
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            j = n if j == -1 else j
            for k in range(i, j):
                out[k] = " "
            i = j
            continue
        if c == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            for k in range(i, min(j, n)):
                if out[k] != "\n":
                    out[k] = " "
            i = j
            continue
        if c == "'":
            m = re.match(r"'(\\.|[^\\'\n])'", text[i:])
            if m:
                for k in range(i, i + len(m.group(0))):
                    if out[k] != "\n":
                        out[k] = " "
                i += len(m.group(0))
                continue
            i += 1
            continue
        i += 1
    return "".join(out)


def _brace_body(masked: str, original: str, open_idx: int) -> str:
    """从 `{` 处取到配平的 `}` 之间的**原文**。

    配平用 masked（注释/字符串里的花括号不参与），切片用 original
    （masked 与 original 等长 ⇒ 索引可直接对齐）。
    """
    depth = 0
    for j in range(open_idx, len(masked)):
        if masked[j] == "{":
            depth += 1
        elif masked[j] == "}":
            depth -= 1
            if depth == 0:
                return original[open_idx + 1 : j]
    raise ParseError("花括号未配平")


def _fn_body(masked: str, original: str, sig: str) -> str:
    """取某个函数体（按签名正则定位；返回**原文**，位置与 masked 一致）。"""
    m = re.search(sig, masked)
    if not m:
        raise ParseError(f"找不到签名 {sig}")
    i = masked.find("{", m.end())
    if i == -1:
        raise ParseError(f"签名 {sig} 后没有函数体")
    return _brace_body(masked, original, i)


def parse_enum_variants(text: str) -> list[str]:
    """E：`pub enum HookEvent { … }` 的变体名（保持源码顺序）。"""
    masked = _mask(text)
    m = re.search(r"pub\s+enum\s+HookEvent\s*\{", masked)
    if not m:
        raise ParseError("找不到 `pub enum HookEvent`")
    body = _brace_body(masked, text, masked.index("{", m.start()))
    variants: list[str] = []
    for raw in body.splitlines():
        line = raw.split("//")[0].strip().rstrip(",").strip()
        if not line:
            continue
        if re.fullmatch(r"[A-Z][A-Za-z0-9]*", line):
            variants.append(line)
    return variants


def parse_name_arms(text: str) -> list[tuple[str, str]]:
    """`fn name(self)` 的 match 臂 ⇒ [(变体, 稳定名), …]。"""
    body = _fn_body(_mask(text), text, r"pub\s+fn\s+name\s*\(\s*self\s*\)")
    return re.findall(r"HookEvent::(\w+)\s*=>\s*\"(\w+)\"", body)


def parse_parse_arms(text: str) -> list[tuple[str, str]]:
    """`fn parse(s)` 的反查臂 ⇒ [(字符串键, 变体), …]。"""
    body = _fn_body(_mask(text), text, r"pub\s+fn\s+parse\s*\(\s*s\s*:\s*&str\s*\)")
    return re.findall(r"\"(\w+)\"\s*=>\s*Some\(\s*HookEvent::(\w+)\s*\)", body)


def parse_wired_events(text: str) -> list[str]:
    """W：`wired_events()` 声明的接线事件（保持源码顺序）。"""
    body = _fn_body(
        _mask(text),
        text,
        r"pub\s+fn\s+wired_events\s*\(\s*\)\s*->\s*&'static\s*\[HookEvent\]",
    )
    return re.findall(r"HookEvent::(\w+)", body)


# 测试区标记：`#[cfg(test)]`（整个 mod/项）与 `#[test]`（**顶层**测试函数——
# bin crate 里大量 `#[test] fn` 不在 `#[cfg(test)] mod` 内，只认前者会漏）。
TEST_MARKER_RE = r"#\[(?:cfg\(test\)|test)\]"


def _cfg_test_lines(masked_lines: list[str]) -> set[int]:
    """标出落在测试项内的行号（**1 基**，与 `lineno` 同口径）。

    做法：找到 `#[cfg(test)]` / `#[test]` → 定位被标注的项（`mod`/`fn`/…）→
    从该项起做花括号配平（或到 `;`）⇒ 该区间整体算测试区。
    """
    regions: set[int] = set()
    i = 0
    while i < len(masked_lines):
        line = masked_lines[i]
        m = re.search(TEST_MARKER_RE, line)
        if not m:
            i += 1
            continue
        rest = line[m.end() :].strip()
        if rest:
            header_line = i
        else:
            j = i + 1
            while j < len(masked_lines):
                s = masked_lines[j].strip()
                if s == "" or s.startswith("#["):
                    j += 1
                    continue
                break
            if j >= len(masked_lines):
                regions.update(range(i + 1, len(masked_lines) + 1))
                break
            header_line = j
        end = _item_end(masked_lines, header_line)
        # 0 基闭区间 [i, end] ⇒ 1 基行号 [i+1, end+1]
        regions.update(range(i + 1, min(end + 2, len(masked_lines) + 1)))
        i = end + 1
    return regions


def _item_end(lines: list[str], start: int) -> int:
    """从 `start` 行起，定位被标注项的结束行（花括号配平；`;` 结尾则就地结束）。"""
    depth = 0
    seen_brace = False
    k = start
    while k < len(lines):
        for ch in lines[k]:
            if ch == "{":
                depth += 1
                seen_brace = True
            elif ch == "}":
                depth -= 1
                if seen_brace and depth <= 0:
                    return k
        if not seen_brace and ";" in lines[k]:
            return k
        k += 1
    return len(lines) - 1


def _imports_neocode_hookevent(masked: str) -> bool:
    """该文件是否从 `nt_neocode_rules` 引入了 `HookEvent`（裸名用法的前提）。"""
    if re.search(r"use\s+nt_neocode_rules\s*::\s*HookEvent\b", masked):
        return True
    for m in re.finditer(r"use\s+nt_neocode_rules\s*::\s*\{", masked):
        i = masked.index("{", m.start())
        try:
            block = _brace_body(masked, masked, i)
        except ParseError:
            continue
        if re.search(r"\bHookEvent\b", block):
            return True
    return False


def scan_trigger_sites(root: Path, enum_names: set[str]) -> dict[str, list[str]]:
    """T：生产码里 `HookEvent::<变体>` 的出现点 ⇒ {变体: ["file:line", …]}。

    排除：① 规则 crate 本体（事件表/声明面，非触发面）；
          ② `#[cfg(test)]` 区域；③ 与本仓 `HookEvent` 无关的同名类型
             （按「文件是否引用 nt_neocode_rules 的 HookEvent」判类型归属）。
    """
    hits: dict[str, list[str]] = {}
    known = set(enum_names)
    for scan_root in SCAN_ROOTS:
        base = root / scan_root
        if not base.is_dir():
            continue
        for p in sorted(base.rglob("*.rs")):
            rel = p.relative_to(root).as_posix()
            if any(rel.startswith(ex) for ex in SCAN_EXCLUDE):
                continue
            try:
                text = p.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            if "HookEvent" not in text:
                continue
            masked = _mask(text)
            qualified = bool(re.search(r"\bnt_neocode_rules\s*::\s*HookEvent\s*::", masked))
            bare = _imports_neocode_hookevent(masked)
            if not (qualified or bare):
                continue
            # 两套模式取并集：
            #  · 限定名 `nt_neocode_rules::HookEvent::X`
            #  · 裸名 `HookEvent::X`（负向回顾排除限定名里的那一段，避免重复计）
            patterns: list[str] = []
            if qualified:
                patterns.append(
                    r"\bnt_neocode_rules\s*::\s*HookEvent\s*::\s*([A-Za-z_][A-Za-z0-9_]*)"
                )
            if bare:
                patterns.append(
                    r"(?<![:\w])HookEvent\s*::\s*([A-Za-z_][A-Za-z0-9_]*)"
                )
            test_lines = _cfg_test_lines(masked.splitlines())
            for pattern in patterns:
                for m in re.finditer(pattern, masked):
                    name = m.group(1)
                    if name not in known:
                        continue
                    lineno = masked.count("\n", 0, m.start()) + 1
                    if lineno in test_lines:
                        continue
                    site = f"{rel}:{lineno}"
                    bucket = hits.setdefault(name, [])
                    if site not in bucket:
                        bucket.append(site)
    return hits


def parse_design_d87(md_text: str) -> tuple[list[int], int | None, int | None]:
    """回读 DESIGN §D8.7 ⇒ (各分组条数向量, 声明总数, 表达式求和)。

    §D8.7 的分组标题形如 `- **子代理／任务面 8**：`；末尾有一行
    `（8+4+3+3+6+2+1＝27 ✓）`。三个值都取；取不到即为空/None
    ⇒ 该项交叉校验**跳过**并明示（不静默当通过）。
    """
    m = re.search(r"###\s*D8\.7(.*?)(?=\n###\s|\Z)", md_text, re.S)
    if not m:
        return [], None, None
    section = m.group(1)
    sizes = [int(n) for _, n in re.findall(r"\*\*([^*]+?)\s+(\d+)\*\*", section)]
    total = None
    expr_sum = None
    tm = re.search(r"([0-9]+(?:\+[0-9]+)+)\s*＝\s*([0-9]+)", section)
    if tm:
        parts = [int(x) for x in tm.group(1).split("+")]
        expr_sum = sum(parts)
        total = int(tm.group(2))
    return sizes, total, expr_sum


# ============================================================================
# 判定层
# ============================================================================


@dataclass
class Analysis:
    enum: list[str] = field(default_factory=list)
    name_arms: list[tuple[str, str]] = field(default_factory=list)
    parse_arms: list[tuple[str, str]] = field(default_factory=list)
    wired: list[str] = field(default_factory=list)
    trigger: dict[str, list[str]] = field(default_factory=dict)
    doc_sizes: list[int] = field(default_factory=list)
    doc_total: int | None = None
    doc_expr_sum: int | None = None
    doc_present: bool = False
    errors: list[str] = field(default_factory=list)


def analyze(root: Path) -> Analysis:
    """读源文件 → 抽出 E / W / T 与文档交叉校验数据（异常即 errors，**不**当 PASS）。"""
    a = Analysis()
    hooks_rs = root / HOOKS_RS
    run_rs = root / HOOK_RUN_RS
    for p in (hooks_rs, run_rs):
        if not p.is_file():
            a.errors.append(f"源文件缺失：{p.relative_to(root)}")
    if a.errors:
        return a

    hooks_text = hooks_rs.read_text(encoding="utf-8", errors="replace")
    run_text = run_rs.read_text(encoding="utf-8", errors="replace")
    try:
        a.enum = parse_enum_variants(hooks_text)
        a.name_arms = parse_name_arms(hooks_text)
        a.parse_arms = parse_parse_arms(hooks_text)
        a.wired = parse_wired_events(run_text)
    except ParseError as e:
        a.errors.append(f"解析失败：{e}")
        return a

    a.trigger = scan_trigger_sites(root, set(a.enum))

    md = root / DESIGN_MD
    if md.is_file():
        a.doc_present = True
        a.doc_sizes, a.doc_total, a.doc_expr_sum = parse_design_d87(
            md.read_text(encoding="utf-8", errors="replace")
        )
    else:
        a.errors.append(f"设计文档缺失：{DESIGN_MD}")
    return a


def judge(
    a: Analysis,
    leave_table: dict[str, str],
    baseline: frozenset[str],
    groups: dict[str, tuple[str, int]] | None = None,
) -> tuple[int, list[str]]:
    """判定 ⇒ (rc, 输出行)。rc: 0=一致 / 1=不一致 / 2=无法判定。"""
    out: list[str] = []
    fails: list[str] = []
    if groups is None:
        groups = GROUPS

    if a.errors:
        out.append(f"{PREFIX} 无法判定（exit 2）：")
        for e in a.errors:
            out.append(f"{PREFIX}   - {e}")
        return 2, out

    E = list(a.enum)
    E_set = set(E)
    W = list(a.wired)
    W_set = set(W)
    L_set = set(leave_table)
    T_set = set(a.trigger)
    B = set(baseline)

    out.append(f"{PREFIX} 计数：E(枚举变体)={len(E)} W(声明接线)={len(W)} "
               f"T(实测触发点)={len(T_set)} L(留表白名单)={len(L_set)}")

    # ── C0a：枚举内部三处同集（枚举体 / name() / parse()）────────────────
    name_variants = [v for v, _ in a.name_arms]
    parse_variants = [v for _, v in a.parse_arms]
    name_names = [n for _, n in a.name_arms]
    parse_keys = [k for k, _ in a.parse_arms]
    if len(E) != len(set(E)):
        dupes = sorted({x for x in E if E.count(x) > 1})
        fails.append(f"枚举变体重复：{dupes}")
    for label, variants in (("name()", name_variants), ("parse()", parse_variants)):
        missing = sorted(E_set - set(variants))
        extra = sorted(set(variants) - E_set)
        if missing:
            fails.append(f"{label} 未覆盖枚举变体：{missing}")
        if extra:
            fails.append(f"{label} 覆盖了枚举里没有的变体：{extra}")
    if len(name_names) != len(set(name_names)):
        fails.append("name() 稳定名重复")
    mismatched = sorted(
        {(v, n) for v, n in a.name_arms if v != n}
    )
    if mismatched:
        fails.append(f"name() 稳定名与变体名不一致（须逐字相同）：{mismatched}")
    if set(parse_keys) != E_set:
        fails.append("parse() 的字符串键集合与枚举变体集合不一致")

    # ── C1：数量对不上 ──────────────────────────────────────────────────
    if len(E) != len(W) + len(L_set):
        fails.append(
            f"数量对不上：E({len(E)}) != W({len(W)}) + L({len(L_set)}) "
            f"= {len(W) + len(L_set)}"
        )

    # ── C2：枚举里既无触发点也不在白名单 ────────────────────────────────
    orphan = sorted(E_set - (W_set | L_set))
    if orphan:
        fails.append(f"枚举里没有触发点也没有白名单的事件：{orphan}")

    # ── C3：白名单里已不存在的事件 ──────────────────────────────────────
    ghost = sorted(L_set - E_set)
    if ghost:
        fails.append(f"白名单里已不存在的事件：{ghost}")

    # ── C4：接线名单与留表白名单相交 ────────────────────────────────────
    both = sorted(W_set & L_set)
    if both:
        fails.append(f"同时出现在接线名单与留表白名单：{both}")

    # ── C5：声明的接线名单 vs 实测触发点 ────────────────────────────────
    declared_only = sorted(W_set - T_set)
    observed_only = sorted(T_set - W_set)
    if declared_only:
        fails.append(f"声明已接线但生产码里找不到触发点：{declared_only}")
    if observed_only:
        fails.append(f"生产码里有触发点但不在 wired_events() 声明里：{observed_only}")

    # ── C6：留表白名单新增事件（相对基线）───────────────────────────────
    new_leave = sorted(L_set - B)
    if new_leave:
        fails.append(
            f"留表白名单新增事件：{new_leave}（须显式确认：同时写入 LEAVE_TABLE "
            f"与 LEAVE_TABLE_BASELINE，并在提交信息说明留表理由）"
        )

    # ── C7：白名单相对基线减少 ──────────────────────────────────────────
    shrunk = sorted(B - L_set)
    if shrunk:
        now_wired = sorted(set(shrunk) & W_set)
        deleted = sorted(set(shrunk) - W_set - E_set)
        if deleted:
            fails.append(f"事件既不在枚举、也不在接线名单（疑似被删）：{deleted}")
        if now_wired:
            out.append(
                f"{PREFIX} 提示：白名单相对基线减少 {len(shrunk)} 条"
                f"（{now_wired} 已接线）⇒ 可收紧基线。"
            )

    # ── C8：分组自洽（留表白名单按 §D8.7 分组统计）─────────────────────
    per_group: dict[str, list[str]] = {}
    for name, gkey in leave_table.items():
        per_group.setdefault(gkey, []).append(name)
    for gkey, (label, expected) in groups.items():
        got = len(per_group.get(gkey, []))
        if got != expected:
            fails.append(f"留表白名单分组「{label}」条数 {got} != DESIGN §D8.7 的 {expected}")
    unknown_groups = sorted(set(per_group) - set(groups))
    if unknown_groups:
        fails.append(f"留表白名单出现未登记分组：{unknown_groups}")
    declared_sizes = [groups[g][1] for g in groups if g in per_group]
    if declared_sizes and sum(declared_sizes) != len(L_set):
        fails.append(
            f"留表白名单分组条数合计 {sum(declared_sizes)} != 名单总数 {len(L_set)}"
        )

    # ── C9：DESIGN §D8.7 交叉校验（文档 vs 本门名单）────────────────────
    if a.doc_present:
        if a.doc_sizes:
            mine = [len(per_group.get(g, [])) for g in groups]
            if a.doc_sizes != mine:
                fails.append(
                    f"DESIGN §D8.7 分组条数 {a.doc_sizes} 与本门留表白名单分组 {mine} 不一致"
                )
            else:
                out.append(
                    f"{PREFIX} DESIGN §D8.7 交叉校验：分组 {a.doc_sizes} "
                    f"与本门分组一致 ✓"
                )
        else:
            out.append(
                f"{PREFIX} ⚠ DESIGN §D8.7 分组数行未解析到 ⇒ 该交叉校验**未执行**"
                f"（不计入通过依据）"
            )
        if a.doc_total is not None and a.doc_expr_sum is not None:
            if a.doc_expr_sum != a.doc_total:
                fails.append(
                    f"DESIGN §D8.7 分组求和 {a.doc_expr_sum} != 声明总数 {a.doc_total}"
                    f"（文档自身不自洽）"
                )
        if a.doc_total is not None and a.doc_total != len(L_set):
            fails.append(
                f"DESIGN §D8.7 声明留表 {a.doc_total} 条 != 本门留表白名单 {len(L_set)} 条"
            )
        elif a.doc_total is not None:
            out.append(
                f"{PREFIX} DESIGN §D8.7 声明留表 {a.doc_total} 条 == 本门 L({len(L_set)}) ✓"
            )

    # ── 输出 ────────────────────────────────────────────────────────────
    out.append(f"{PREFIX} 接线事件触发点明细（实测，生产码）：")
    for name in sorted(W_set):
        sites = a.trigger.get(name, [])
        out.append(f"{PREFIX}   {name:<20} {', '.join(sites) if sites else '（无）'}")

    if fails:
        out.append(f"{PREFIX} FAIL —— 事件表与触发点不一致（{len(fails)} 项）：")
        for f in fails:
            out.append(f"{PREFIX}   ✗ {f}")
        return 1, out

    out.append(
        f"{PREFIX} PASS —— E({len(E)}) == W({len(W)}) + L({len(L_set)})；"
        f"声明接线名单 == 实测触发点；留表白名单无新增。"
    )
    return 0, out


# ============================================================================
# 自测（合成夹具；证明门**会红**）
# ============================================================================


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _fixture(
    root: Path,
    *,
    enum: list[str],
    wired: list[str],
    trigger: dict[str, str],
) -> None:
    """造一个合成仓：枚举 + wired_events() + 生产触发点文件。"""
    variants = "\n".join(f"    {v}," for v in enum)
    _write(
        root / HOOKS_RS,
        "//! 合成夹具\n"
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n"
        "pub enum HookEvent {\n"
        f"{variants}\n"
        "}\n"
        "\n"
        "impl HookEvent {\n"
        "    pub fn name(self) -> &'static str {\n"
        "        match self {\n"
        + "".join(f'            HookEvent::{v} => "{v}",\n' for v in enum)
        + "        }\n"
        "    }\n"
        "\n"
        "    pub fn parse(s: &str) -> Option<Self> {\n"
        "        match s.trim() {\n"
        + "".join(f'            "{v}" => Some(HookEvent::{v}),\n' for v in enum)
        + '            _ => None,\n'
        "        }\n"
        "    }\n"
        "}\n",
    )
    _write(
        root / HOOK_RUN_RS,
        "//! 合成夹具\n"
        "use super::nt_neocode_hooks::HookEvent;\n"
        "\n"
        "pub fn wired_events() -> &'static [HookEvent] {\n"
        "    &[\n"
        + "".join(f"        HookEvent::{v},\n" for v in wired)
        + "    ]\n"
        "}\n",
    )
    for rel, body in trigger.items():
        _write(root / rel, body)


def _prod_trigger(events: list[str]) -> str:
    """造一个「生产触发点」文件：每事件一处 `HookEvent::X` 构造。"""
    return (
        "//! 合成夹具：生产触发点\n"
        "use nt_neocode_rules::HookEvent;\n"
        "pub fn fire(e: HookEvent) {\n"
        "    match e {\n"
        + "".join(f"        HookEvent::{v} => {{ let _ = \"{v}\"; }}\n" for v in events)
        + "        _ => {}\n"
        "    }\n"
        "}\n"
    )


def _test_only_trigger(events: list[str]) -> str:
    """造一个「只在 #[cfg(test)] 里出现」的文件（不该算触发点）。"""
    return (
        "//! 合成夹具：只在测试里出现\n"
        "use nt_neocode_rules::HookEvent;\n"
        "pub fn unused() {}\n"
        "#[cfg(test)]\n"
        "mod tests {\n"
        "    use super::*;\n"
        "    #[test]\n"
        "    fn t() {\n"
        + "".join(f"        let _ = HookEvent::{v};\n" for v in events)
        + "    }\n"
        "}\n"
    )


def _top_level_test_trigger(events: list[str]) -> str:
    """造一个「顶层 #[test] fn」（bin crate 常见形态；同样不算触发点）。"""
    return (
        "//! 合成夹具：顶层 #[test] fn\n"
        "use nt_neocode_rules::HookEvent;\n"
        "pub fn unused() {}\n"
        "#[test]\n"
        "fn t() {\n"
        + "".join(f"    let _ = HookEvent::{v};\n" for v in events)
        + "}\n"
    )


def _fixture_groups(leave: dict[str, str]) -> dict[str, tuple[str, int]]:
    """夹具用的分组表（夹具只用一个分组 ⇒ 期望条数＝名单总数）。"""
    if not leave:
        return {}
    return {"fixture": ("夹具组", len(leave))}


def _fixture_doc(leave: dict[str, str], declared_total: int | None = None) -> str:
    """造一份最小 DESIGN 文档（带 §D8.7 分组与总数），供夹具走文档交叉校验路径。"""
    size = len(leave)
    total = size if declared_total is None else declared_total
    expr = f"{size}+0" if size else "0"
    return (
        "### D8.7 其余 27 事件（留表；分组理由）\n"
        f"- **夹具组 {size}**：x\n"
        f"（{expr}＝{total} ✓）\n"
    )


def selftest() -> int:
    """合成夹具自测：死态（必须红）× 活态（必须绿）。"""
    cases: list[tuple[str, dict, dict[str, str], frozenset[str], int]] = []
    # (用例名, 夹具参数, leave_table, baseline, 期望 rc)
    cases.append(
        (
            "活态·一致（枚举=接线+留表）",
            dict(enum=["A", "B", "C"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A", "B"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            0,
        )
    )
    cases.append(
        (
            "死态·事件表悄悄变大（新增变体无归属）",
            dict(enum=["A", "B", "C", "D"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A", "B"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            1,
        )
    )
    cases.append(
        (
            "死态·白名单里已不存在的事件",
            dict(enum=["A", "B"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A", "B"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            1,
        )
    )
    cases.append(
        (
            "死态·数量对不上（接线少一个）",
            dict(enum=["A", "B", "C"], wired=["A"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            1,
        )
    )
    cases.append(
        (
            "死态·声明已接线但生产码无触发点",
            dict(enum=["A", "B", "C"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            1,
        )
    )
    cases.append(
        (
            "死态·留表白名单新增事件",
            dict(enum=["A", "B", "C", "D"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A", "B"])}),
            {"C": "fixture", "D": "fixture"},
            frozenset({"C"}),
            1,
        )
    )
    cases.append(
        (
            "死态·触发点只在 #[cfg(test)] 里（不算接线）",
            dict(enum=["A", "B"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _test_only_trigger(["A", "B"])}),
            {},
            frozenset(),
            1,
        )
    )
    cases.append(
        (
            "死态·触发点只在顶层 #[test] fn 里（不算接线）",
            dict(enum=["A", "B"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _top_level_test_trigger(["A", "B"])}),
            {},
            frozenset(),
            1,
        )
    )
    cases.append(
        (
            "活态·事件表合法变大（新增变体已接线）",
            dict(enum=["A", "B", "C", "D"], wired=["A", "B", "D"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A", "B", "D"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            0,
        )
    )
    cases.append(
        (
            "死态·DESIGN §D8.7 声明的留表数与名单对不上",
            dict(enum=["A", "B", "C"], wired=["A", "B"], trigger={"neotrix-core/src/x.rs": _prod_trigger(["A", "B"])}),
            {"C": "fixture"},
            frozenset({"C"}),
            1,
        )
    )

    failed = 0
    for name, params, leave, base, want_rc in cases:
        with tempfile.TemporaryDirectory(prefix="hooks-consistency-selftest-") as tmp:
            root = Path(tmp)
            _fixture(root, **params)
            # 夹具的分组/文档数字随夹具变化 ⇒ 重建；其中「文档总数对不上」
            # 这一例故意把文档写成 99。
            doc_total = 99 if "DESIGN" in name else None
            md = root / DESIGN_MD
            md.parent.mkdir(parents=True, exist_ok=True)
            md.write_text(_fixture_doc(leave, doc_total), encoding="utf-8")
            a = analyze(root)
            rc, lines = judge(a, leave, base, groups=_fixture_groups(leave))
        got = rc
        ok = got == want_rc
        if not ok:
            failed += 1
        print(f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}｜{name}｜期望 rc={want_rc} 实得 rc={got}")
        if not ok:
            for ln in lines:
                print(f"{PREFIX}   {ln}")

    if failed:
        print(f"{PREFIX} SELFTEST FAIL —— {failed} 个夹具判错（门可能结构上不可能失败）。")
        return 1
    print(
        f"{PREFIX} SELFTEST PASS —— {len(cases)} 个合成夹具："
        f"死态（事件表变大／白名单幽灵／数量对不上／声明无触发点／白名单新增／"
        f"测试区误计(cfg(test) mod 与顶层 #[test] fn)／文档数对不上）全部判红，"
        f"活态（一致／合法变大）判绿 ⇒ 门可失败。"
    )
    return 0


# ============================================================================
# 入口
# ============================================================================


def _print_recompute_hints() -> None:
    print(f"{PREFIX} 复跑：python3 plugins/scripts/ops/check-hooks-consistency.py")
    print(f"{PREFIX} 自证：python3 plugins/scripts/ops/check-hooks-consistency.py --selftest")
    print(f"{PREFIX} 计数口径：E=枚举变体数｜W=声明接线数(wired_events())｜"
          f"T=实测触发点数(生产码静态扫描,排除 #[cfg(test)]/#[test] 与规则 crate 本体)｜"
          f"L=留表白名单数(DESIGN §D8.7)")
    print(f"{PREFIX} 手工复算：")
    print(f"{PREFIX}   rg -n '^\\s*[A-Z][A-Za-z0-9]*,\\s*$' {HOOKS_RS}")
    print(f"{PREFIX}   rg -n 'HookEvent::' {HOOK_RUN_RS}")
    print(f"{PREFIX}   rg -n 'HookEvent::' neotrix-core/src crates desktop-ui/src --glob '*.rs'")


def main() -> int:
    ap = argparse.ArgumentParser(description="neocode hooks 事件表 ↔ 触发点一致性门")
    ap.add_argument(
        "--strict",
        action="store_true",
        help="与默认同义（本门是**绝对判据**，非棘轮：任何不一致即红，故无须分档）",
    )
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测本门能否失败")
    ap.add_argument("--list", action="store_true", help="打印留表白名单与接线名单")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    if args.list:
        a = analyze(REPO)
        print(f"{PREFIX} 枚举变体（{len(a.enum)}）：{', '.join(a.enum)}")
        print(f"{PREFIX} 声明接线（{len(a.wired)}）：{', '.join(a.wired)}")
        print(f"{PREFIX} 实测触发点（{len(a.trigger)}）：{', '.join(sorted(a.trigger))}")
        print(f"{PREFIX} 留表白名单（{len(LEAVE_TABLE)}）：")
        for gkey, (label, _) in GROUPS.items():
            names = sorted(n for n, g in LEAVE_TABLE.items() if g == gkey)
            print(f"{PREFIX}   [{label}] {', '.join(names)}")
        return 0

    _print_recompute_hints()
    a = analyze(REPO)
    rc, lines = judge(a, LEAVE_TABLE, LEAVE_TABLE_BASELINE)
    for ln in lines:
        print(ln)
    print(f"{PREFIX} SUMMARY rc={rc} E={len(a.enum)} W={len(a.wired)} "
          f"T={len(a.trigger)} L={len(LEAVE_TABLE)}")
    return rc


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:  # noqa: BLE001 — 门自身崩了 ≠ 门通过
        print(f"{PREFIX} 门自身异常（exit 2，**不等于通过**）：{type(e).__name__}: {e}")
        sys.exit(2)
