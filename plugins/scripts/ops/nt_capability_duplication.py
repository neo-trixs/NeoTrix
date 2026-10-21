#!/usr/bin/env python3
"""能力重复检测门 —— 把「同一能力在仓内有两处实现」变成机器可查（2026-10-21 立）。

为什么需要这道门
----------------
本仓的漂移几乎都是「同一件事写了两遍」造成的，而且没人查。已实证三处重复：

  1. ACP 实现两遍：crates/neotrix-neobot/src/nt_acp.rs（真实现，session/new 等）
     与 neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs（静态壳，自标零读点）。
  2. 系统提示加固两处：crates/neotrix-neobot/src/nt_prompt_guard.rs
     与 neotrix-core/src/l3_embodiment/nt_shield/nt_shield_propagation_guard.rs
     （两份防线原文已经不一致 ⇒ 漂移早已发生）。
  3. 命令表两份副本：曾有 TUI 的 SLASH_COMMANDS 与规则侧测试夹具 UI 各一份，
     2026-10-21 已收敛为 nt-neocode-rules 的 UI_COMMANDS 单一事实源。

判据形态
--------
一张登记表：能力名 -> 允许的实现点数 + 实现点的识别规则。
每条规则 = 文件路径通配 + 文件级前置条件 + 定义处的行级特征 + 形状类别。
同一能力落在超过允许数目的**不同文件**上 => 违例（退出码 1）。

登记表放在判据体里（DEFAULT_CAPS），--caps 可用外部 JSON 覆盖（同一 schema）。
理由：判据逻辑很少变，登记表经常被人手改；分开后「改登记」不必碰「改判据」，
也不会出现两套口径。

登记表的 schema
----------------
    {
      "version": 1,
      "capabilities": [
        {
          "name": "能力名",
          "allow": 1,                 # 允许的实现点数（实现点 = 一个文件）
          "note": "说明（给人看）",
          "rules": [
            {
              "label": "规则标签（报告里显示）",
              "path": "**/*.rs",       # 文件路径通配（相对扫描根）
              "kind": "fn",           # fn / const / item / literal
              "carrying": true,       # false = 只作支撑证据，不计入实现点数
              "symbols": ["..."],     # 能力符号族：用于判定「纯转发」
              "require": ["<正则>"],  # 文件级前置条件：全部命中该文件才纳入本规则
              "def": "<正则>"         # 行级：定义处的特征
            }
          ]
        }
      ]
    }

`def` 行级特征必须与判据体自己的形状正则（`_FN_RE` / `_CONST_RE` / `_ITEM_RE`）
**同一口径**：判据的顺序是「先用 def 过滤，再判定定义/引用」⇒ def 比形状正则窄
时，`pub(crate)` / `const` / `unsafe` / `async` / `extern` / `default` 这些形态的
第二处实现永远到不了判定阶段 ⇒ 门放绿。改 def 时用本文件提供的
`_fn_def()` / `_const_def()` / `_item_def()` 构造器，不要手写限定词链。

`allow` 的硬上限是 1（0 也允许）：本门是「同一能力只准一处实现」的绝对判据，
allow 调到 2 以上等于把第二处实现合法化。确需 >1 时，必须在该条的 `note` 里
写出显式豁免串 `allow>1` 与 `exempt:`（两个都要有），否则登记表判红（退出码 2）。

实现点 = 一个文件里至少有一处「承载实现」的定义。

定义与引用的区分
----------------
本门的核心是「只认定义处」，引用处不算：

  - const/static：右侧是字面量 => 定义；右侧是路径（别名）=> 引用。
  - fn：只有声明没有函数体（trait 方法声明、extern 声明）=> 引用；
    函数体只是转调能力符号族里的另一个符号 => 引用（纯转发/薄适配）；
    否则 => 定义。
  - struct/enum/union => 定义；trait/type 只是形状声明 => 引用。
  - 字符串标记型规则（kind=literal）：标记本身即定义处。

「纯转发」的判定：去掉空白与外层花括号后，函数体恰好是一次路径调用
（`foo(...)` / `a::b::foo(...)` / `self.foo(...)`），且被调符号属于该规则的
symbols 族。方法调用（`x.to_owned()`）不是路径调用 => 仍算实现。

落在 #[cfg(test)] 模块或 #[test] 函数体里的定义不算实现点。

用法
----
    python3 plugins/scripts/ops/nt_capability_duplication.py
    python3 plugins/scripts/ops/nt_capability_duplication.py --strict
    python3 plugins/scripts/ops/nt_capability_duplication.py --selftest
    python3 plugins/scripts/ops/nt_capability_duplication.py --list
    python3 plugins/scripts/ops/nt_capability_duplication.py --root <dir>
    python3 plugins/scripts/ops/nt_capability_duplication.py --caps <file>

退出码：0 无违例 / 1 有违例 / 2 用法或 IO 错。
"""

import argparse
import json
import os
import re
import sys
import tempfile
import warnings
from pathlib import Path

PREFIX = "[cap-dup]"
REPO = Path(__file__).resolve().parents[3]

# 扫描时跳过的目录（构建产物、依赖树、其他 worktree）
SKIP_DIRS = {
    ".git", "target", "node_modules", ".worktrees", "dist", "build",
    "vendor", "__pycache__", "coverage", "output", "models",
}
# 单文件读取上限（字节）：超大文件不可能是能力实现点
MAX_FILE_BYTES = 2 * 1024 * 1024

# --------------------------------------------------------------------------
# 形状口径（限定词链的唯一事实源）
# --------------------------------------------------------------------------
# 为什么必须共用一份：analyze() 的顺序是「先用规则里的 def 行级特征过滤，
# 再进 _is_definition 判定定义/引用」⇒ 若 def 比判据体自己的 _FN_RE 窄，
# 则 pub(crate) / const / unsafe / async / extern / default 这些形态的
# **第二处实现永远到不了判定阶段** ⇒ 门放绿（假绿）。
# 故 def 与 _FN_RE / _CONST_RE / _ITEM_RE 共用下面这几个片段，两处不会漂移。

# 可见性修饰：pub / pub(crate) / pub(in crate::x) / pub(super) / 缺省
_VIS = r"(?:pub(?:\s*\([^)]*\))?\s+)?"
# 函数限定词链：default / const / async / unsafe / extern "C"
_FN_QUAL = (
    r"(?:default\s+)?"
    r"(?:const\s+)?"
    r"(?:async\s+)?"
    r"(?:unsafe\s+)?"
    r"(?:extern\s+\"[^\"]*\"\s+)?"
)
# 常量与静态量的关键字
_CONST_KW = r"(?:const|static)"


def _fn_def(name_pattern: str) -> str:
    """函数定义处的行级特征（与 _FN_RE 同一口径的限定词链）。"""
    return r"^\s*" + _VIS + _FN_QUAL + r"fn\s+" + name_pattern


def _const_def(name_pattern: str) -> str:
    """常量/静态量定义处的行级特征（与 _CONST_RE 同一口径）。"""
    return r"^\s*" + _VIS + _CONST_KW + r"\s+" + name_pattern


def _item_def(name_pattern: str) -> str:
    """类型定义处的行级特征（与 _ITEM_RE 同一口径）。

    与 _ITEM_RE 的唯一差别：这里不含 trait/type —— 那两类是形状声明，
    按定义就是「引用」（_item_is_definition 会判否），在过滤阶段先排掉
    与判定结果等价，不会漏判任何定义。
    """
    return r"^\s*" + _VIS + name_pattern


# --------------------------------------------------------------------------
# 能力登记表（判据体自带；--caps 可用外部 JSON 覆盖）
# --------------------------------------------------------------------------
DEFAULT_CAPS = {
    "version": 1,
    "capabilities": [
        {
            "name": "acp-server",
            "allow": 1,
            "note": (
                "ACP（Agent Client Protocol）编辑器接入面的服务器实现。"
                "候选实现点：neobot 的 nt_acp.rs（真实现，session/new 方法表 ＋ stdio 入口）"
                "与 core 的 nt_io_neocodex/acp.rs（静态壳，自标零读点）。"
                "⇒ 两处各带行为即判红；core 侧改成纯转发（薄适配）后自动转绿。"
            ),
            "rules": [
                {
                    "label": "ACP 服务器类型",
                    "path": "**/*.rs",
                    "kind": "item",
                    "carrying": False,
                    "symbols": ["AcpAgent", "AcpServer"],
                    "require": [r"\bAcp(?:Server|Agent)\b"],
                    "def": _item_def(r"(?:struct|enum|union)\s+Acp(?:Server|Agent)\b"),
                },
                {
                    "label": "ACP stdio 入口",
                    "path": "**/*.rs",
                    "kind": "fn",
                    "carrying": True,
                    "symbols": [
                        "serve_stdio", "run_stdio", "handle_line",
                        "handle_request", "dispatch",
                    ],
                    "require": [r"\bAcp\w*\b"],
                    "def": _fn_def(r"(?:serve_stdio|run_stdio)\b"),
                },
                {
                    "label": "ACP session 方法表",
                    "path": "**/*.rs",
                    "kind": "literal",
                    "carrying": True,
                    "require": [
                        r'"session/new"',
                        r'"session/(?:prompt|cancel|load|set_model)"',
                    ],
                    "def": r'"session/new"',
                },
            ],
        },
        {
            "name": "prompt-hardening",
            "allow": 1,
            "note": (
                "系统提示加固（心智病毒防线追加）。候选实现点：neobot 的 nt_prompt_guard.rs"
                "（真实实现 harden_system_prompt_if）＋ core 的 "
                "nt_shield_propagation_guard.rs（PropagationGuard::harden_system_prompt）。"
                "⇒ 两边各写一份逻辑即判红（两份防线原文曾已不一致）；"
                "core 侧只是转调 neobot 实现时算 1 处 ⇒ 合规。"
            ),
            "rules": [
                {
                    "label": "加固函数",
                    "path": "**/*.rs",
                    "kind": "fn",
                    "carrying": True,
                    "symbols": ["harden_system_prompt", "harden_system_prompt_if"],
                    "require": [],
                    "def": _fn_def(r"harden_system_prompt(?:_if)?\b"),
                },
            ],
        },
        {
            "name": "slash-command-table",
            "allow": 1,
            "note": (
                "UI 的 / 斜杠命令表。定义处是 nt-neocode-rules 的 UI_COMMANDS；"
                "TUI 侧的 SLASH_COMMANDS 只是路径别名（引用）⇒ 不算第二处实现。"
            ),
            "rules": [
                {
                    "label": "命令表常量",
                    "path": "**/*.rs",
                    "kind": "const",
                    "carrying": True,
                    "symbols": ["UI_COMMANDS", "SLASH_COMMANDS"],
                    "require": [],
                    "def": _const_def(r"(?:UI_COMMANDS|SLASH_COMMANDS)\b"),
                },
            ],
        },
    ],
}


# --------------------------------------------------------------------------
# 词法遮蔽：注释与字符串
# --------------------------------------------------------------------------

_RAW_RE = re.compile(r'r(#*)"')
_CHAR_RE = re.compile(r"'(\\.|[^\\'\n])'")


def _skip_string(text: str, i: int) -> int:
    """text[i] 是引号，返回字符串结束后的下标。"""
    n = len(text)
    j = i + 1
    while j < n:
        if text[j] == "\\":
            j += 2
            continue
        if text[j] == '"':
            return j + 1
        j += 1
    return n


def _mask(text: str, keep_strings: bool) -> str:
    """把注释（可选连字符串一起）涂成空格，位置与换行保持不变。

    用途有两处，区别只在字符串：
      - keep_strings=True：用于行级特征匹配（字符串标记型规则要看见字面量）。
      - keep_strings=False：用于花括号配平（字符串里的花括号不参与）。
    """
    out = list(text)
    n = len(text)
    i = 0
    while i < n:
        c = text[i]
        if c == "r":
            m = _RAW_RE.match(text, i)
            if m:
                hashes = len(m.group(1))
                close = '"' + "#" * hashes
                end = text.find(close, m.end())
                end = n if end == -1 else end + len(close)
                if not keep_strings:
                    for k in range(i, min(end, n)):
                        if out[k] != "\n":
                            out[k] = " "
                i = end
                continue
        if c == '"':
            j = _skip_string(text, i)
            if not keep_strings:
                for k in range(i, min(j, n)):
                    if out[k] != "\n":
                        out[k] = " "
            i = j
            continue
        if c == "'":
            m = _CHAR_RE.match(text, i)
            if m:
                ln = len(m.group(0))
                if not keep_strings:
                    for k in range(i, i + ln):
                        if out[k] != "\n":
                            out[k] = " "
                i += ln
                continue
            i += 1
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            j = n if j == -1 else j
            for k in range(i, j):
                out[k] = " "
            i = j
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            depth = 1
            j = i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth += 1
                    j += 2
                    continue
                if text.startswith("*/", j):
                    depth -= 1
                    j += 2
                    continue
                j += 1
            for k in range(i, min(j, n)):
                if out[k] != "\n":
                    out[k] = " "
            i = j
            continue
        i += 1
    return "".join(out)


# --------------------------------------------------------------------------
# 测试区标记
# --------------------------------------------------------------------------

_TEST_MARKER_RE = re.compile(r"#\[\s*(?:cfg\s*\(\s*test\s*\)|test|tokio::test)\s*\]")


def _item_end(lines: list[str], start: int) -> int:
    """从 start 行起定位被标注项的结束行（花括号配平；分号结尾则就地结束）。"""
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


def _test_region_lines(masked_lines: list[str]) -> set[int]:
    """标出落在测试项内的行号（1 基）。

    做法：找到 #[cfg(test)] / #[test] / #[tokio::test] -> 定位被标注的项
    -> 从该项起做花括号配平 => 该区间整体算测试区。
    """
    regions: set[int] = set()
    i = 0
    while i < len(masked_lines):
        line = masked_lines[i]
        m = _TEST_MARKER_RE.search(line)
        if not m:
            i += 1
            continue
        rest = line[m.end():].strip()
        if rest:
            header = i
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
            header = j
        end = _item_end(masked_lines, header)
        regions.update(range(i + 1, min(end + 2, len(masked_lines) + 1)))
        i = end + 1
    return regions


# --------------------------------------------------------------------------
# 定义与引用的判定
# --------------------------------------------------------------------------

_CONST_RE = re.compile(
    r"^\s*" + _VIS + _CONST_KW + r"\s+([A-Za-z_]\w*)\b"
)
_FN_RE = re.compile(
    r"^\s*" + _VIS + _FN_QUAL + r"fn\s+([A-Za-z_]\w*)\b"
)
_ITEM_RE = re.compile(
    r"^\s*" + _VIS + r"(struct|enum|union|type|trait)\s+([A-Za-z_]\w*)\b"
)
_PATH_RE = re.compile(r"^[A-Za-z_]\w*(?:::[A-Za-z_]\w*)*$")
# 单次路径调用：foo(...) / a::b::foo(...) / self.foo(...)
_ONE_CALL_RE = re.compile(
    r"^(?:return\s+)?(?:self\s*\.\s*)?"
    r"(?:[A-Za-z_]\w*::)*([A-Za-z_]\w*)\s*\([^()]*\)\s*;?$"
)
# 规则形状类别
KINDS = ("fn", "const", "item", "literal")

# allow 的硬上限：只允许 0 或 1。
# 理由：本门是「同一能力只准一处实现」的绝对判据；allow 调到 2 以上等于
# 把「第二处实现」合法化 ⇒ 门变成橡皮章。若将来确需 >1，必须在该条的
# note 里写出显式豁免串（下面两个标记都要有）⇒ 否则登记表写错即判红。
ALLOW_MAX = 1
ALLOW_EXEMPT_MARKERS = ("allow>1", "exempt:")


def validate_caps(caps: dict, src: str) -> list[str]:
    """校验登记表自洽性；返回问题清单（空 = 合格）。

    校验项：能力名唯一、allow 是 0 或 1（>1 须在该条 note 里写出豁免串）、
    kind 合法、def 是合法正则、规则至少一条。登记表写错 ⇒ 门必须报出来
    而不是默默少判。
    """
    problems: list[str] = []
    caps_list = caps.get("capabilities")
    if not isinstance(caps_list, list):
        return [f"{src}：capabilities 不是数组"]
    seen: set[str] = set()
    for idx, cap in enumerate(caps_list):
        name = cap.get("name")
        if not isinstance(name, str) or not name:
            problems.append(f"{src}：第 {idx + 1} 条能力缺 name")
            continue
        if name in seen:
            problems.append(f"{src}：能力名重复（{name}）")
        seen.add(name)
        allow = cap.get("allow", 1)
        if not isinstance(allow, int) or isinstance(allow, bool) or allow < 0:
            problems.append(f"{src}：能力 {name} 的 allow 须是非负整数")
        elif allow > ALLOW_MAX:
            note = cap.get("note", "")
            note_text = note if isinstance(note, str) else ""
            missing = [m for m in ALLOW_EXEMPT_MARKERS if m not in note_text]
            if missing:
                problems.append(
                    f"{src}：能力 {name} 的 allow={allow} 超过硬上限 {ALLOW_MAX}；"
                    f"确需 >1 须在该条 note 里写出豁免串"
                    f"（{' 与 '.join(ALLOW_EXEMPT_MARKERS)}，缺 {'、'.join(missing)}）"
                )
        rules = cap.get("rules")
        if not isinstance(rules, list) or not rules:
            problems.append(f"{src}：能力 {name} 没有规则")
            continue
        for ridx, rule in enumerate(rules):
            where = f"{src}：能力 {name} 第 {ridx + 1} 条规则"
            kind = rule.get("kind", "literal")
            if kind not in KINDS:
                problems.append(f"{where}：kind 非法（{kind}），只允许 {KINDS}")
            try:
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore")
                    re.compile(rule.get("def", r"(?!)"))
            except re.error as e:
                problems.append(f"{where}：def 正则不合法（{e}）")
            for req in rule.get("require", []):
                try:
                    with warnings.catch_warnings():
                        warnings.simplefilter("ignore")
                        re.compile(req)
                except re.error as e:
                    problems.append(f"{where}：require 正则不合法（{e}）")
    return problems


def _find_top_level(text: str, want: str) -> int:
    """找第一个不在括号深度 0 的 want 字符位置；找不到返回 -1。

    只跟踪圆括号与方括号深度：Rust 的尖括号与箭头会误配，括号足够挡住
    数组长度（如 [u8; 4]）里的分号。
    """
    depth = 0
    for idx, ch in enumerate(text):
        if ch in "([":
            depth += 1
        elif ch in ")]":
            depth -= 1
        elif ch == want and depth == 0:
            return idx
    return -1


def _brace_body(masked_lines: list[str], code_lines: list[str], start: tuple[int, int]) -> str:
    """取从 (行下标, 花括号列) 起的一段函数体原文（按遮蔽后的行配平）。"""
    j, b = start
    depth = 0
    buf: list[str] = []
    for k in range(j, len(masked_lines)):
        line = masked_lines[k]
        seg = b if k == j else 0
        for idx in range(seg, len(line)):
            ch = line[idx]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    return "".join(buf) + code_lines[k][seg:idx]
            buf.append(code_lines[k][idx])
        buf.append("\n")
    return "".join(buf)


def _is_delegation(body: str, name: str, symbols: list[str]) -> bool:
    """函数体是否只是「转调能力符号族里的另一个符号」。

    判据两段：
      1. 去掉空白与外层花括号后，函数体恰好是一次路径调用
         （`foo(...)` / `a::b::foo(...)` / `self.foo(...)`）。
         方法调用（`x.to_owned()`）不算路径调用 ⇒ 仍算实现。
      2. 被调符号（路径最后一段）属于该规则的 symbols 族。
    两段都成立才算纯转发：只满足第 1 段时（调的是本地私有助手）
    本函数仍是该能力的实现。
    """
    t = re.sub(r"\s+", "", body).strip("{}").strip()
    if t.startswith("return"):
        t = t[len("return"):]
    m = _ONE_CALL_RE.match(t)
    if not m:
        return False
    callee = m.group(1)
    if not symbols:
        return callee == name
    return callee in symbols


def _fn_is_definition(code_lines: list[str], masked_lines: list[str], i: int,
                     symbols: list[str]) -> bool:
    """第 i 行是否是一个「函数定义」（而非声明或纯转发）。"""
    m = _FN_RE.match(code_lines[i])
    if not m:
        return False
    name = m.group(1)
    # 找签名终点：函数体的花括号，或声明结尾的分号
    body_start = None
    j = i
    while j < len(masked_lines):
        line = masked_lines[j]
        b = _find_top_level(line, "{")
        s = _find_top_level(line, ";")
        if b != -1 and (s == -1 or b < s):
            body_start = (j, b)
            break
        if s != -1:
            return False  # 只有声明（trait 方法、extern 声明）
        j += 1
    if body_start is None:
        return False
    body = _brace_body(masked_lines, code_lines, body_start)
    return not _is_delegation(body, name, symbols)


def _const_rhs(code_lines: list[str], i: int) -> str | None:
    """取第 i 行起的常量初始化式右侧；找不到等号返回 None。"""
    depth = 0
    parts: list[str] = []
    j = i
    while j < len(code_lines) and j - i <= 3:
        line = code_lines[j]
        k = 0
        while k < len(line):
            ch = line[k]
            if ch in "([":
                depth += 1
            elif ch in ")]":
                depth -= 1
            elif ch == "=" and depth == 0:
                parts.append(line[k + 1:])
                return "".join(parts)
            elif ch == ";" and depth == 0:
                return None
            k += 1
        parts.append(" ")
        j += 1
    return None


def _const_is_definition(code_lines: list[str], masked_lines: list[str], i: int) -> bool:
    """第 i 行是否是「常量定义」（右侧是字面量）而不是别名。"""
    if not _CONST_RE.match(code_lines[i]):
        return False
    rhs = _const_rhs(code_lines, i)
    if rhs is None:
        return False
    rhs = rhs.strip().rstrip(";").strip()
    if not rhs:
        return False
    # 右侧只是一个路径 => 别名（引用），不是新的定义
    return not _PATH_RE.match(rhs)


def _item_is_definition(code_lines: list[str], masked_lines: list[str], i: int) -> bool:
    """第 i 行是否是「类型定义」（struct/enum/union）。trait/type 只是形状声明。"""
    m = _ITEM_RE.match(code_lines[i])
    if not m:
        return False
    return m.group(1) in ("struct", "enum", "union")


def _is_definition(kind: str, code_lines: list[str], masked_lines: list[str], i: int,
                  symbols: list[str]) -> bool:
    if kind == "fn":
        return _fn_is_definition(code_lines, masked_lines, i, symbols)
    if kind == "const":
        return _const_is_definition(code_lines, masked_lines, i)
    if kind == "item":
        return _item_is_definition(code_lines, masked_lines, i)
    if kind == "literal":
        return True
    return False


# --------------------------------------------------------------------------
# 路径通配
# --------------------------------------------------------------------------


def _glob_match(pattern: str, path: str) -> bool:
    """分段通配：** 匹配任意层目录（含零层），其余段的 * 不跨 /。"""
    pat = [p for p in pattern.strip("/").split("/") if p != ""]
    segs = [p for p in path.strip("/").split("/") if p != ""]
    return _glob_parts(pat, segs)


def _glob_parts(pat: list[str], segs: list[str]) -> bool:
    if not pat:
        return not segs
    if pat[0] == "**":
        for k in range(len(segs) + 1):
            if _glob_parts(pat[1:], segs[k:]):
                return True
        return False
    if not segs:
        return False
    if not _fnmatch_seg(pat[0], segs[0]):
        return False
    return _glob_parts(pat[1:], segs[1:])


def _fnmatch_seg(pat: str, seg: str) -> bool:
    import fnmatch

    return fnmatch.fnmatchcase(seg, pat)


# --------------------------------------------------------------------------
# 扫描
# --------------------------------------------------------------------------


def _iter_files(root: Path):
    """列出扫描根下的候选文件（相对路径 + 绝对路径）。"""
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(
            d for d in dirnames if d not in SKIP_DIRS and not d.startswith(".")
        )
        for fn in sorted(filenames):
            if fn.startswith("."):
                continue
            abspath = os.path.join(dirpath, fn)
            try:
                if os.path.getsize(abspath) > MAX_FILE_BYTES:
                    continue
            except OSError:
                continue
            rel = os.path.relpath(abspath, root).replace(os.sep, "/")
            yield rel, abspath


def _read_text(abspath: str) -> str:
    with open(abspath, "rb") as fh:
        raw = fh.read()
    return raw.decode("utf-8", errors="replace")


def analyze(root: Path, caps: dict) -> dict:
    """扫描并返回 {能力名: {"carrying": [...], "support": [...]}}。

    carrying = 承载实现的定义（计入实现点数）；support = 支撑证据（不计数）。
    每个条目是 (相对路径, 行号, 规则标签)。
    """
    compiled = []
    for cap in caps.get("capabilities", []):
        rules = []
        for rule in cap.get("rules", []):
            rules.append(
                {
                    "label": rule.get("label", ""),
                    "path": rule.get("path", "**/*"),
                    "kind": rule.get("kind", "literal"),
                    "carrying": bool(rule.get("carrying", True)),
                    "symbols": list(rule.get("symbols", [])),
                    "require": [re.compile(x) for x in rule.get("require", [])],
                    "def": re.compile(rule.get("def", r"(?!)")),
                }
            )
        compiled.append((cap.get("name", "?"), rules))

    hits: dict[str, dict] = {
        name: {"carrying": [], "support": []} for name, _ in compiled
    }
    for rel, abspath in _iter_files(root):
        relevant = [
            (name, rule)
            for name, rules in compiled
            for rule in rules
            if _glob_match(rule["path"], rel)
        ]
        if not relevant:
            continue
        text = _read_text(abspath)
        code_lines = _mask(text, True).split("\n")
        masked_lines = _mask(text, False).split("\n")
        code_text = "\n".join(code_lines)
        test_lines = _test_region_lines(masked_lines)
        for name, rule in relevant:
            if rule["require"] and not all(r.search(code_text) for r in rule["require"]):
                continue
            for idx, line in enumerate(code_lines):
                if (idx + 1) in test_lines:
                    continue
                if not rule["def"].search(line):
                    continue
                if not _is_definition(
                    rule["kind"], code_lines, masked_lines, idx, rule["symbols"]
                ):
                    continue
                bucket = "carrying" if rule["carrying"] else "support"
                hits[name][bucket].append((rel, idx + 1, rule["label"]))
    for name in hits:
        for bucket in ("carrying", "support"):
            hits[name][bucket] = sorted(set(hits[name][bucket]))
    return hits


# --------------------------------------------------------------------------
# 判定
# --------------------------------------------------------------------------


def judge(hits: dict, caps: dict) -> tuple[int, list[str]]:
    """按登记表判定；返回 (退出码, 输出行)。"""
    lines: list[str] = []
    violations = 0
    for cap in caps.get("capabilities", []):
        name = cap.get("name", "?")
        allow = int(cap.get("allow", 1))
        bucket = hits.get(name, {"carrying": [], "support": []})
        carrying = bucket.get("carrying", [])
        support = bucket.get("support", [])
        files: list[str] = []
        for rel, _line, _label in carrying:
            if rel not in files:
                files.append(rel)
        found = len(files)
        flist = ", ".join(f"{rel}:{line}" for rel, line, _label in carrying) or "（无）"
        lines.append(f"{PREFIX} {name}: 找到 {found} 处实现（允许 {allow}）: {flist}")
        if support:
            slist = ", ".join(f"{rel}:{line}" for rel, line, _label in support)
            lines.append(f"{PREFIX}   支撑证据（不计数）：{slist}")
        if found > allow:
            violations += 1
            lines.append(
                f"{PREFIX}   违例：同一能力有 {found} 处实现（允许 {allow}）"
                f"｜实现点文件：{' ｜ '.join(files)}"
            )
        else:
            lines.append(
                f"{PREFIX}   合规：实现点文件：{' ｜ '.join(files) or '（无）'}"
            )
    rc = 1 if violations else 0
    lines.append(
        f"{PREFIX} SUMMARY rc={rc} caps={len(caps.get('capabilities', []))} "
        f"violations={violations}"
    )
    return rc, lines


# --------------------------------------------------------------------------
# 自证夹具
# --------------------------------------------------------------------------


def _fixture_caps() -> dict:
    """夹具用的登记表（与真跑同 schema、同判定路径）。"""
    return {
        "version": 1,
        "capabilities": [
            {
                "name": "fixture-fn",
                "allow": 1,
                "note": "夹具：同名函数",
                "rules": [
                    {
                        "label": "夹具函数",
                        "path": "**/*.rs",
                        "kind": "fn",
                        "carrying": True,
                        "symbols": ["fixture_cap", "fixture_cap_if"],
                        "require": [r"\bfixture_cap\b"],
                        "def": _fn_def(r"fixture_cap(?:_if)?\b"),
                    }
                ],
            },
            {
                "name": "fixture-const",
                "allow": 1,
                "note": "夹具：同名常量",
                "rules": [
                    {
                        "label": "夹具常量",
                        "path": "**/*.rs",
                        "kind": "const",
                        "carrying": True,
                        "symbols": ["FIXTURE_CMDS"],
                        "require": [],
                        "def": _const_def(r"FIXTURE_CMDS\b"),
                    }
                ],
            },
        ],
    }


def _fx_fn_real() -> str:
    return (
        "pub fn fixture_cap(x: &str) -> String {\n"
        "    let y = x.to_owned();\n"
        "    y\n"
        "}\n"
    )


def _fx_fn_delegate() -> str:
    """转调同名符号（限定路径）⇒ 纯转发。"""
    return (
        "pub struct Fixture2;\n"
        "impl Fixture2 {\n"
        "    pub fn fixture_cap(&self, x: &str) -> String {\n"
        "        Fixture::fixture_cap(x)\n"
        "    }\n"
        "}\n"
    )


def _fx_fn_delegate_qualified() -> str:
    """跨 crate 转调同族符号（限定路径）⇒ 纯转发。"""
    return (
        "pub fn fixture_cap(x: &str) -> String {\n"
        "    other_crate::other_mod::fixture_cap_if(x, true)\n"
        "}\n"
    )


def _fx_fn_local_helper() -> str:
    """转调本地私有助手（非能力符号族）⇒ 仍是实现。"""
    return (
        "pub fn fixture_cap(x: &str) -> String {\n"
        "    local_helper(x)\n"
        "}\n"
    )


def _fx_trait_decl() -> str:
    return (
        "pub trait FixtureLike {\n"
        "    fn fixture_cap(&self, x: &str) -> String;\n"
        "}\n"
    )


def _fx_const_real() -> str:
    return 'pub const FIXTURE_CMDS: &[&str] = &["/help", "/quit"];\n'


def _fx_const_alias() -> str:
    return "pub const FIXTURE_CMDS: &[&str] = crate::a::FIXTURE_CMDS;\n"


def _fx_const_in_test() -> str:
    return (
        "pub const FIXTURE_CMDS: &[&str] = &[\"/help\"];\n"
        "\n"
        "#[cfg(test)]\n"
        "mod tests {\n"
        "    pub const FIXTURE_CMDS: &[&str] = &[\"/stale\"];\n"
        "}\n"
    )


def _fx_fn_visibility(vis: str) -> str:
    """带可见性修饰的函数定义（vis 形如 'pub' / 'pub(crate)' / 'pub(in crate::x)'）。"""
    return (
        f"{vis} fn fixture_cap(x: &str) -> String {{\n"
        "    let y = x.to_owned();\n"
        "    y\n"
        "}\n"
    )


def _fx_fn_qualified(qual: str) -> str:
    """带限定词的函数定义（qual 形如 'const' / 'unsafe extern \"C\"' / 'async' / 'default'）。"""
    return (
        f"{qual} fn fixture_cap(x: &str) -> String {{\n"
        "    let y = x.to_owned();\n"
        "    y\n"
        "}\n"
    )


def _fx_fn_delegate_pubcrate() -> str:
    """pub(crate) 形态的纯转发（转调同族符号）⇒ 仍是引用。"""
    return (
        "pub(crate) fn fixture_cap(x: &str) -> String {\n"
        "    other_crate::other_mod::fixture_cap_if(x, true)\n"
        "}\n"
    )


def _fx_trait_decl_pubcrate() -> str:
    """pub(crate) trait 的方法声明（没有函数体）⇒ 仍是引用。"""
    return (
        "pub(crate) trait FixtureLike {\n"
        "    fn fixture_cap(&self, x: &str) -> String;\n"
        "}\n"
    )


def _fx_const_visibility(vis: str) -> str:
    """带可见性修饰的常量定义。"""
    return f'{vis} const FIXTURE_CMDS: &[&str] = &["/help", "/quit"];\n'


# --------------------------------------------------------------------------
# 真登记表（DEFAULT_CAPS）的活性夹具
# --------------------------------------------------------------------------
# 为什么必须单独造：_fixture_caps() 是**另一套**登记表 ⇒ 只测它的话，
# 把真登记表的 def 规则改坏、或把真 allow 从 1 改成 99，selftest 仍全绿
# ⇒ 真登记表零覆盖。故这里按真登记表造仓，逐条断言「命中的文件数 == allow」。

def _fx_real_acp() -> str:
    """acp-server 的实现点：类型 ＋ stdio 入口 ＋ session 方法表（同一文件）。"""
    return (
        "pub struct AcpAgent;\n"
        "\n"
        "pub fn serve_stdio(agent: AcpAgent) {\n"
        "    let _ = agent;\n"
        "}\n"
        "\n"
        "fn dispatch_table() -> (&'static str, &'static str) {\n"
        "    (\"session/new\", \"session/prompt\")\n"
        "}\n"
    )


def _fx_real_prompt() -> str:
    """prompt-hardening 的实现点（唯一实现形态）。"""
    return (
        "pub fn harden_system_prompt_if(system_prompt: &str, enabled: bool) -> String {\n"
        "    let mut out = system_prompt.to_owned();\n"
        "    if enabled {\n"
        "        out.push_str(\"\\n[guard]\");\n"
        "    }\n"
        "    out\n"
        "}\n"
    )


def _fx_real_prompt_second() -> str:
    """prompt-hardening 的第二处实现（pub(crate) 形态）。"""
    return (
        "pub(crate) fn harden_system_prompt(system_prompt: &str) -> String {\n"
        "    let mut out = system_prompt.to_owned();\n"
        "    out.push_str(\"\\n[guard]\");\n"
        "    out\n"
        "}\n"
    )


def _fx_real_rules() -> str:
    """slash-command-table 的实现点（UI_COMMANDS 是字面量表 ⇒ 定义）。"""
    return 'pub const UI_COMMANDS: &[&str] = &["/help", "/quit"];\n'


# 超出 allow 的「第二处实现」夹具：能力名 -> (文件名, 内容)
_REAL_OVERFLOW = {
    "prompt-hardening": ("prompt_impl2.rs", _fx_real_prompt_second()),
}


def _fx_real_caps_tree(over: str | None = None) -> dict[str, str]:
    """按真登记表 DEFAULT_CAPS 造的夹具仓。

    over = None：每条能力的实现点数恰好等于该条的 allow。
    over = "<能力名>"：该条能力多一处实现（其余不变）。
    """
    files = {
        "acp_impl.rs": _fx_real_acp(),
        "prompt_impl.rs": _fx_real_prompt(),
        "rules_impl.rs": _fx_real_rules(),
    }
    if over:
        extra = _REAL_OVERFLOW.get(over)
        if extra is None:
            raise ValueError(f"没有该能力的第二处实现夹具：{over}")
        files[extra[0]] = extra[1]
    return files


def _real_caps_expect(over: str | None = None) -> dict[str, int]:
    """真登记表下各能力应有的实现点数（取自 allow；over 的那条 +1）。"""
    exp = {
        cap.get("name", "?"): int(cap.get("allow", 1))
        for cap in DEFAULT_CAPS.get("capabilities", [])
    }
    if over:
        exp[over] = exp.get(over, 0) + 1
    return exp


def _carrying_file_counts(hits: dict) -> dict[str, int]:
    """各能力的「承载实现」文件数（judge 用的就是它）。"""
    out: dict[str, int] = {}
    for name, bucket in hits.items():
        files = {rel for rel, _line, _label in bucket.get("carrying", [])}
        out[name] = len(files)
    return out


def selftest() -> int:
    """合成夹具自测：死态必须判红，活态必须判绿。"""
    cases = [
        (
            "死态·两份函数定义",
            {"a.rs": _fx_fn_real(), "b.rs": _fx_fn_real()},
            1,
        ),
        (
            "活态·一份函数定义",
            {"a.rs": _fx_fn_real()},
            0,
        ),
        (
            "死态·两份常量定义",
            {"a.rs": _fx_const_real(), "b.rs": _fx_const_real()},
            1,
        ),
        (
            "活态·定义加别名引用（别名不算实现）",
            {"a.rs": _fx_const_real(), "b.rs": _fx_const_alias()},
            0,
        ),
        (
            "活态·trait 方法声明不算实现",
            {"a.rs": _fx_trait_decl()},
            0,
        ),
        (
            "活态·转调 shim 不算实现",
            {"a.rs": _fx_fn_real(), "b.rs": _fx_fn_delegate()},
            0,
        ),
        (
            "活态·跨 crate 转调同族符号不算实现",
            {"a.rs": _fx_fn_real(), "b.rs": _fx_fn_delegate_qualified()},
            0,
        ),
        (
            "死态·转调本地私有助手仍算实现",
            {"a.rs": _fx_fn_real(), "b.rs": _fx_fn_local_helper()},
            1,
        ),
        (
            "活态·测试区里的同名定义不算实现",
            {"a.rs": _fx_fn_real() + "\n#[cfg(test)]\nmod tests {\n"
                    "    pub fn fixture_cap(x: &str) -> String {\n"
                    "        x.to_owned()\n"
                    "    }\n"
                    "}\n"},
            0,
        ),
        (
            "活态·测试区里的同名常量不算实现",
            {"a.rs": _fx_const_in_test()},
            0,
        ),
        (
            "死态·pub(crate) 形态的两份函数定义",
            {"a.rs": _fx_fn_visibility("pub(crate)"),
             "b.rs": _fx_fn_visibility("pub(crate)")},
            1,
        ),
        (
            "活态·pub(in crate::x) 形态的一份定义",
            {"a.rs": _fx_fn_visibility("pub(in crate::x)")},
            0,
        ),
        (
            "死态·const fn 形态的两份定义",
            {"a.rs": _fx_fn_qualified("const"), "b.rs": _fx_fn_qualified("const")},
            1,
        ),
        (
            "死态·async fn 形态的两份定义",
            {"a.rs": _fx_fn_qualified("async"), "b.rs": _fx_fn_qualified("async")},
            1,
        ),
        (
            "死态·unsafe extern \"C\" 形态的两份定义",
            {"a.rs": _fx_fn_qualified("unsafe extern \"C\""),
             "b.rs": _fx_fn_qualified("unsafe extern \"C\"")},
            1,
        ),
        (
            "死态·default fn 形态的两份定义",
            {"a.rs": _fx_fn_qualified("default"), "b.rs": _fx_fn_qualified("default")},
            1,
        ),
        (
            "活态·pub(crate) 形态的 trait 方法声明仍是引用",
            {"a.rs": _fx_trait_decl_pubcrate()},
            0,
        ),
        (
            "活态·pub(crate) 形态的纯转发仍是引用",
            {"a.rs": _fx_fn_real(), "b.rs": _fx_fn_delegate_pubcrate()},
            0,
        ),
        (
            "死态·pub(crate) const 形态的两份常量定义",
            {"a.rs": _fx_const_visibility("pub(crate)"),
             "b.rs": _fx_const_visibility("pub(crate)")},
            1,
        ),
    ]

    failed = 0
    for name, files, want_rc in cases:
        with tempfile.TemporaryDirectory(prefix="cap-dup-selftest-") as tmp:
            root = Path(tmp)
            for rel, content in files.items():
                target = root / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(content, encoding="utf-8")
            caps = _fixture_caps()
            hits = analyze(root, caps)
            rc, lines = judge(hits, caps)
        ok = rc == want_rc
        if not ok:
            failed += 1
        print(
            f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}｜{name}｜"
            f"期望 rc={want_rc} 实得 rc={rc}"
        )
        if not ok:
            for ln in lines:
                print(f"{PREFIX}   {ln}")

    # ── 真登记表（DEFAULT_CAPS）的活性用例 ────────────────────────────
    # 断言「每条能力的承载实现文件数 == 该条的 allow」⇒ 改坏真 def 规则
    # 或把真 allow 调大，都会被这里抓住（夹具登记表测不到真登记表）。
    real_cases = [
        (
            "活态·真登记表逐条命中数等于 allow",
            _fx_real_caps_tree(),
            0,
            _real_caps_expect(),
        ),
        (
            "死态·真登记表某能力超出 allow",
            _fx_real_caps_tree(over="prompt-hardening"),
            1,
            _real_caps_expect(over="prompt-hardening"),
        ),
    ]
    for name, files, want_rc, want_counts in real_cases:
        with tempfile.TemporaryDirectory(prefix="cap-dup-selftest-real-") as tmp:
            root = Path(tmp)
            for rel, content in files.items():
                target = root / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(content, encoding="utf-8")
            hits = analyze(root, DEFAULT_CAPS)
            rc, lines = judge(hits, DEFAULT_CAPS)
            counts = _carrying_file_counts(hits)
        ok = rc == want_rc
        detail = ""
        if ok:
            bad = {
                k: (counts.get(k), v)
                for k, v in want_counts.items()
                if counts.get(k) != v
            }
            if bad:
                ok = False
                detail = "命中数与 allow 不符：" + "；".join(
                    f"{k} 期望 {v[1]} 实得 {v[0]}" for k, v in sorted(bad.items())
                )
        if not ok:
            failed += 1
        print(
            f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}｜{name}｜"
            f"期望 rc={want_rc} 实得 rc={rc}"
        )
        if not ok:
            for ln in lines:
                print(f"{PREFIX}   {ln}")
            if detail:
                print(f"{PREFIX}   {detail}")

    # ── 登记表自洽性校验的活性用例（allow 的硬上限）──────────────────
    cap_cases = [
        ("活态·真登记表本身通过校验", DEFAULT_CAPS, 0),
        (
            "死态·allow=2 且 note 无豁免串 ⇒ 判红",
            {
                "version": 1,
                "capabilities": [
                    {
                        "name": "x",
                        "allow": 2,
                        "note": "想放两处",
                        "rules": [
                            {
                                "label": "l",
                                "path": "**/*.rs",
                                "kind": "fn",
                                "def": r"fn\s+x\b",
                            }
                        ],
                    }
                ],
            },
            1,
        ),
        (
            "活态·allow=2 且 note 含豁免串 ⇒ 合格",
            {
                "version": 1,
                "capabilities": [
                    {
                        "name": "x",
                        "allow": 2,
                        "note": "allow>1；exempt: 迁移期双写，2026-12-31 前收敛",
                        "rules": [
                            {
                                "label": "l",
                                "path": "**/*.rs",
                                "kind": "fn",
                                "def": r"fn\s+x\b",
                            }
                        ],
                    }
                ],
            },
            0,
        ),
        (
            "死态·allow=-1 ⇒ 判红",
            {
                "version": 1,
                "capabilities": [
                    {
                        "name": "x",
                        "allow": -1,
                        "note": "",
                        "rules": [
                            {
                                "label": "l",
                                "path": "**/*.rs",
                                "kind": "fn",
                                "def": r"fn\s+x\b",
                            }
                        ],
                    }
                ],
            },
            1,
        ),
    ]
    for name, caps, want_bad in cap_cases:
        problems = validate_caps(caps, "selftest")
        bad = 1 if problems else 0
        ok = bad == want_bad
        if not ok:
            failed += 1
        print(
            f"{PREFIX} SELFTEST {'OK  ' if ok else 'FAIL'}｜{name}｜"
            f"期望问题数档位={want_bad} 实得={bad}"
        )
        if not ok:
            for p in problems:
                print(f"{PREFIX}   {p}")

    if failed:
        print(f"{PREFIX} selftest: FAIL ({failed} failed) —— 门可能结构上不可能失败。")
        return 1
    print(
        f"{PREFIX} selftest: PASS (0 failed) —— "
        f"{len(cases) + len(real_cases) + len(cap_cases)} 个合成夹具："
        f"死态（两份定义／限定词形态／超出 allow／allow 无豁免串）判红，"
        f"活态（单份定义／别名引用／trait 声明／转调 shim／测试区同名）判绿；"
        f"含真登记表 DEFAULT_CAPS 的逐条命中数核对 ⇒ 门可失败。"
    )
    return 0


# --------------------------------------------------------------------------
# 入口
# --------------------------------------------------------------------------


def _load_caps(path: str) -> dict:
    """读外部登记表（--caps）；失败即退出码 2。"""
    try:
        with open(path, "rb") as fh:
            raw = fh.read()
    except OSError as e:
        print(f"{PREFIX} 读不到登记表 {path}：{type(e).__name__}: {e}")
        raise SystemExit(2)
    try:
        data = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as e:
        print(f"{PREFIX} 登记表不是合法 JSON（{path}）：{type(e).__name__}: {e}")
        raise SystemExit(2)
    if not isinstance(data, dict) or not isinstance(data.get("capabilities"), list):
        print(f"{PREFIX} 登记表 schema 不对（{path}）：缺 capabilities 数组")
        raise SystemExit(2)
    return data


def _print_registry(caps: dict) -> None:
    print(f"{PREFIX} 能力登记表（{len(caps.get('capabilities', []))} 条）：")
    for cap in caps.get("capabilities", []):
        print(
            f"{PREFIX}   {cap.get('name')}｜允许 {cap.get('allow', 1)} 处｜"
            f"{cap.get('note', '')}"
        )
        for rule in cap.get("rules", []):
            print(
                f"{PREFIX}     规则[{rule.get('kind')}]"
                f"{'（支撑证据，不计数）' if rule.get('carrying') is False else ''} "
                f"{rule.get('path')} def={rule.get('def')} "
                f"require={rule.get('require', [])} symbols={rule.get('symbols', [])}"
            )


def main() -> int:
    ap = argparse.ArgumentParser(
        description="能力重复检测门：同一能力出现第 N+1 处实现即红"
    )
    ap.add_argument(
        "--strict",
        action="store_true",
        help="与默认同义（本门是绝对判据：任何重复即红，故无须分档）",
    )
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测本门能否失败")
    ap.add_argument("--list", action="store_true", help="打印能力登记表")
    ap.add_argument("--root", default=None, help="扫描根（默认仓库根）")
    ap.add_argument("--caps", default=None, help="能力登记表路径（默认用判据体内置的）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    if args.caps:
        caps = _load_caps(args.caps)
        caps_src = args.caps
    else:
        caps = DEFAULT_CAPS
        caps_src = "判据体内置（--caps 可覆盖）"

    problems = validate_caps(caps, caps_src)
    if problems:
        for p in problems:
            print(f"{PREFIX} 登记表不合规：{p}")
        return 2

    if args.list:
        _print_registry(caps)
        return 0

    root = Path(args.root).resolve() if args.root else REPO
    if not root.is_dir():
        print(f"{PREFIX} 扫描根不是目录：{root}")
        return 2

    print(f"{PREFIX} 扫描根：{root}")
    print(f"{PREFIX} 登记表：{caps_src}")
    try:
        hits = analyze(root, caps)
    except OSError as e:
        print(f"{PREFIX} 扫描失败：{type(e).__name__}: {e}")
        return 2
    rc, lines = judge(hits, caps)
    for ln in lines:
        print(ln)
    print(f"{PREFIX} 复跑：python3 plugins/scripts/ops/nt_capability_duplication.py")
    return rc


if __name__ == "__main__":
    try:
        sys.exit(main())
    except SystemExit:
        raise
    except Exception as e:  # noqa: BLE001 — 门自身崩了不等于门通过
        print(f"{PREFIX} 门自身异常（退出码 2，不等于通过）：{type(e).__name__}: {e}")
        sys.exit(2)
