#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""desktop-ui UI 契约生成器 + 静态门。

## 为什么有它（吸收 longbridge/nsh，Apache-2.0，方法论级）

外源：https://github.com/longbridge/nsh（Native Shell）。
它对我们**现树**（`desktop-ui/`，Tauri + parts HTML）真正可移植的三条纪律：

  1. **模型可读文档是框架组件**（llms.txt / 生成式声明）：AI 生成或修改 UI 前，
     应读一份**从单一真源生成的契约**，而不是在 158KB 的 index.html 里猜 id / 动作。
  2. **框架自带检查**（nsh 的 build-time class check / `nsh trace` 的
     "tap 无更新即非零退出"）：结构性问题要在**静态、确定性**的层面拦掉。
  3. **拒绝信息要教会修法**（nsh capabilities 拒绝日志：告诉我该加哪个键）：
     每条 finding 都附「修法」，不做「报错了但我不知道怎么办」。

另：本工具复活并一般化了 2026-10-10 随旧树（`apps/neobot-desktop/`）退役的
`neobot-check-ipc-keys.mjs` 的**核心判据**（Tauri 载荷键 = lowerCamel，无 snake_case
回退）—— 那类缺陷造成过 P0「消息从不落库且静默」（见该文件头注释与 git 历史）。

本工具**不**做的事（如实声明边界）：
  · 不做运行时往返 —— 真判据仍需真 app 跑一次（门 `nt_neobot_realprobe.py`）；
  · 不解析完整 JS/Rust 语法 —— 正则 + 括号配平；**抓不到的会明说**（unparsed 计数），
    绝不「静默跳过」（静默跳过 = 报 PASS 却结构上不可能失败）。
  · 不判视觉质量 —— 那是设计师/真窗取证的活。

## 判据（blocking = --strict 时非 0）

  J1 invoke_cmd_not_registered  JS `invoke("x")` 不在 `generate_handler!` 清单
  J2a ipc_arg_unknown           JS 载荷键不在该命令的 lowerCamel 期望集
  J2b ipc_arg_missing           非 Option 形参 JS 未提供（运行时硬失败类）
  J3  action_missing_cli/run    S1 doctrine：动作表「说不出的不许上船」机检化
  J4  duplicate_id              同一 id 出现多次（`$()` 取到的是第一个，后写者死）
  J7  js_ref_missing_id         JS 引用了 HTML 不存在的 id（wire() 静默不接线类）
  J9  command_not_registered    `#[tauri::command]` 了但没进 generate_handler!（死命令）
  J10 openui_whitelist_drift    Rust `OpenUiComponent` 的 serde type 集 ↔
                                parts/11 `openuiNode` 的 `case "…"` 集（双向差集；
                                只走 --check 判红，不写入契约 JSON）
info（只记录，不拦）：
  J5  unnamed_interactive       交互控件缺可及名（aria-label / labelledby / 关联 label / title /
                                content 皆算名；仅 placeholder 可及另措辞报出）
  J6  unparsed                  args 对象解析失败 + spread/计算键计数（抓不到的明说）
  J8  id_never_referenced       无任何 JS 引用（id 引用与类选择器都不覆盖）的 id（审阅清单）

## 用法

    python3 plugins/scripts/ops/nt_ui_contract.py              # 报告（只读）
    python3 plugins/scripts/ops/nt_ui_contract.py --update     # 重生成契约 JSON
    python3 plugins/scripts/ops/nt_ui_contract.py --check      # 漂移门：契约是否过期
    python3 plugins/scripts/ops/nt_ui_contract.py --check --strict  # CI 一步：漂移 + blocking
    python3 plugins/scripts/ops/nt_ui_contract.py --strict     # 报告 + blocking 判红
    python3 plugins/scripts/ops/nt_ui_contract.py --selftest   # 合成夹具自证能失败

退出码：报告 0（--strict 时 blocking ⇒ 1）；--check 漂移 ⇒ 1；--selftest 期望不满足 ⇒ 1。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))

PARTS_DIR = "desktop-ui/parts"
# 拼装顺序的真源（2026-10-29）：parts 文件名的字典序**不是**拼装顺序
# （`00-login-script.html` 会排到 `01-head.html` 之前 ⇒ `<script>` 落到
#  `<html>` 前面 ⇒ 整棵树解析错位，报出一串假阳性）。顺序只认这个脚本。
BUILD_SCRIPT = "desktop-ui/parts/build-prototype.sh"
MAIN_RS = "desktop-ui/src/main.rs"
CONTRACT_REL = "desktop-ui/ui-contract.json"
# AI 供料面（nsh llms.txt 纪律）：随 --update 的伴随产物。
LLMS_REL = "desktop-ui/ui-llms.txt"
# J10：生成式面板白名单的两侧（serde 真源 ↔ 桌面渲染器）。
OPENUI_RS = "neotrix-core/src/l1_action/nt_openui.rs"
GENUI_PART = "desktop-ui/parts/11-script-genui.html"

INTERACTIVE_TAGS = {"button", "input", "textarea", "select", "a", "summary", "option", "details"}
INTERACTIVE_ROLES = {
    "button", "tab", "menuitem", "menuitemcheckbox", "menuitemradio",
    "switch", "checkbox", "radio", "combobox", "link", "textbox",
}

# ─────────────────────────── 基础：掩码与定位 ───────────────────────────

ELEM_RE = re.compile(r"<([a-zA-Z][a-zA-Z0-9-]*)((?:[^>\"']|\"[^\"]*\"|'[^']*')*)>")
ID_RE = re.compile(r"\bid\s*=\s*\"([^\"]*)\"")
ATTR_RE = re.compile(r"\b([a-zA-Z-]+)\s*=\s*(\"([^\"]*)\"|'([^']*)')")
HANDLER_RE = re.compile(r"generate_handler!\s*\[([\s\S]*?)\]")
CMD_RE = re.compile(r"#\[tauri::command\]\s*(?:#\[[^\]]*\]\s*)*fn\s+([a-z_][a-z0-9_]*)\s*\(")
# 出参面（J11/J12，2026-10-21 路线 2.1）：本文件内的 fn 定义、`json!` 宏、调用点。
FN_RE = re.compile(r"\bfn\s+([a-z_][a-z0-9_]*)\s*(?:<[^>]*>)?\s*\(")
JSON_MACRO_RE = re.compile(r"(?:serde_json::)?json!\s*\(")
CALL_RE = re.compile(r"\b([a-z_][a-z0-9_]*)\s*\(")


def _space_pad(m: re.Match) -> str:
    """把匹配区替换为等长空白（保留换行）——行号/偏移不漂移。"""
    return "".join(("\n" if ch == "\n" else " ") for ch in m.group(0))


def mask(text: str, pattern: str) -> str:
    """注释/区域掩码：只把命中区变成空白，行号不变（R-GRAN 取证粒度）。"""
    return re.sub(pattern, _space_pad, text)


def line_of(text: str, pos: int) -> int:
    return text.count("\n", 0, pos) + 1


SCRIPT_RE = re.compile(r"<(script|style)[^>]*>([\s\S]*?)</\1>")


def code_view(text: str) -> str:
    """把 JS 注释变等长空白（保留字符串字面量；`//`、`/*` 出现在**字符串里**不再误吞）。

    2026-10-19 实测教训：对整段 JS 朴素跑 `//[^\\n]*` / `/\\*[\\s\\S]*?\\*/`，
    字符串里的 `data_dir/plugins/*.json`、`https://…` 会被当注释起头，吞掉其后一大片
    ⇒ `wire("sb-close")` 等调用从扫描里消失、J8 假报「无任何 JS 引用」。
    这里做字符串感知扫描：`"` `'` `` ` `` 内不认注释（模板插值 `${}` 内的代码会整体
    按字符串处理 —— 已知限制，装配面调用不写在插值里；如实声明，非静默）。
    """
    out = list(text)
    i, n = 0, len(text)
    quote = None
    while i < n:
        ch = text[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
            i += 1
            continue
        if ch in "\"'`":
            quote = ch
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            j = n if j == -1 else j
            for k in range(i, j):
                out[k] = " "
            i = j
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            j = text.find("*/", i + 2)
            j = n if j == -1 else j + 2
            for k in range(i, j):
                if out[k] != "\n":
                    out[k] = " "
            i = j
            continue
        i += 1
    return "".join(out)


def split_views(concat: str):
    """返回 (html_view, js_view)。

    注释剥离**只允许作用于 script/style 区域内部**（2026-10-19 实测教训）：
    HTML 文本里出现的 `data_dir/plugins/*.json`（含 `/*`）若参与全局块注释掩码，
    会把**到下一个 `*/` 为止的一大片**（含整个 script 区）误吞成空白。
    区域内部再用 code_view（字符串感知）剥离注释。
    """
    base = mask(concat, r"<!--[\s\S]*?-->")
    spans = [(m.start(2), m.end(2)) for m in SCRIPT_RE.finditer(base)]
    chars = list(base)
    for s, e in spans:
        chars[s:e] = code_view(base[s:e])
    base = "".join(chars)
    spans = [(m.start(2), m.end(2)) for m in SCRIPT_RE.finditer(base)]
    html_chars = list(base)
    for s, e in spans:
        for i in range(s, e):
            if html_chars[i] != "\n":
                html_chars[i] = " "
    js_chars = list(base)
    keep = [False] * len(base)
    for s, e in spans:
        for i in range(s, e):
            keep[i] = True
    for i, ch in enumerate(js_chars):
        if not keep[i] and ch != "\n":
            js_chars[i] = " "
    return "".join(html_chars), "".join(js_chars)


def attr(attrs: str, name: str) -> str:
    for m in ATTR_RE.finditer(attrs):
        if m.group(1) == name:
            return m.group(3) if m.group(3) is not None else (m.group(4) or "")
    return ""


def to_lower_camel(snake: str) -> str:
    """heck `to_lower_camel_case` 的同规则实现（tauri-macros 的 ArgumentCase::Camel）：
    下划线分段 → 首段原样 + 后续段首字母大写。"""
    parts = [p for p in snake.split("_") if p]
    if not parts:
        return snake
    return parts[0] + "".join(p[0].upper() + p[1:] for p in parts[1:])


def balanced(text: str, start: int, open_ch: str, close_ch: str):
    """从 text[start] == open_ch 起做括号配平（跳过字符串字面量）；失败返回 None。"""
    depth = 0
    i = start
    quote = None
    n = len(text)
    while i < n:
        ch = text[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
        elif ch in "\"'`":
            quote = ch
        elif ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return text[start:i + 1], i
        i += 1
    return None, start


def object_keys(obj_text: str):
    """浅解析 JS 对象字面量的**顶层键**；返回 (keys, has_spread, has_computed)。

    成员态状态机（expect_member）—— 只把「成员起始处」的标识符当键：
      `{ kind, name: x }`  shorthand `kind` ✓ / `name:` ✓；
      `{ pinned: !wasPinned }` 值位置的 `wasPinned` 不当键（2026-10-19 假阳性教训）；
      `{...rest}` → has_spread；`{[k]: v}` → has_computed（键集不完整，调用方须跳过 missing 判定）；
      `{ "a-b": 1 }` 引号键与 `{ foo() {} }` 方法简写 ✓。
    """
    keys = []
    spread = computed = False
    depth = 0
    i = 0
    n = len(obj_text)
    quote = None
    expect_member = False
    while i < n:
        ch = obj_text[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
            i += 1
            continue
        if ch in "\"'`":
            if expect_member and ch in "\"'":
                end = i + 1
                while end < n and obj_text[end] != ch:
                    end += 2 if obj_text[end] == "\\" else 1
                k = end + 1
                while k < n and obj_text[k] in " \t\n\r":
                    k += 1
                if k < n and obj_text[k] == ":":
                    keys.append(obj_text[i + 1:end])
                    i = k + 1
                    expect_member = False
                    continue
            quote = ch
            i += 1
            continue
        if ch == "{":
            depth += 1
            if depth == 1:
                expect_member = True
            i += 1
            continue
        if ch == "}":
            depth -= 1
            i += 1
            continue
        if ch in "[(":
            if ch == "[" and depth == 1 and expect_member:
                computed = True
            depth += 1
            i += 1
            continue
        if ch in "])":
            depth -= 1
            i += 1
            continue
        if depth == 1 and ch == ",":
            expect_member = True
            i += 1
            continue
        if depth == 1 and ch in " \t\n\r":
            i += 1
            continue
        if depth == 1 and expect_member:
            if obj_text.startswith("...", i):
                spread = True
                expect_member = False
                i += 3
                continue
            if ch.isalpha() or ch in "_$":
                j = i + 1
                while j < n and (obj_text[j].isalnum() or obj_text[j] in "_$"):
                    j += 1
                k = j
                while k < n and obj_text[k] in " \t\n\r":
                    k += 1
                nxt = obj_text[k] if k < n else ""
                if nxt == ":":
                    keys.append(obj_text[i:j])
                    i = k + 1
                elif nxt in (",", "}", "("):
                    keys.append(obj_text[i:j])
                    i = j
                else:
                    i = j
                expect_member = False
                continue
            expect_member = False
        i += 1
    return keys, spread, computed


# ─────────────────────────── 解析 ───────────────────────────

def read_build_order(root: str):
    """从 `build-prototype.sh` 取 parts 拼装顺序（返回 `(files, error)`）。

    2026-10-29 实测：旧实现用 `sorted()`，而真树的字典序把
    `00-login-script.html` 排到 `01-head.html` 之前 ⇒ 拼接体里 `<script>` 内容
    落在 `<html>` 前面 ⇒ 解析器把整棵树读错位，一次性报出 101 条
    `js_ref_missing_id`（全是假阳性，且都会把下一个 agent 引去「修」正确代码）。
    顺序只能有一个真源；取不到就**判红**，不静默退回 `sorted()`。
    """
    path = os.path.join(root, BUILD_SCRIPT)
    if not os.path.isfile(path):
        return [], f"{BUILD_SCRIPT} 不存在"
    raw = open(path, encoding="utf-8").read()
    m = re.search(r"\bcat\s+([\s\S]*?)>\s*\.\./prototype/index\.html", raw)
    if not m:
        return [], f"{BUILD_SCRIPT} 里找不到 `cat … > ../prototype/index.html`"
    names = re.findall(r"([0-9]{2}-[A-Za-z0-9._-]+\.html)", m.group(1))
    if not names:
        return [], f"{BUILD_SCRIPT} 的 cat 段没有文件名"
    return names, None


def parse_parts(root: str):
    """解析 parts —— 必须先按 build-prototype.sh 同款**拼接**再解析。

    实测（2026-10-19 首跑）：`<script>` 开口不在 06–11 各自文件里（06–11 是裸 JS，
    开口/收口由**拼接后**的 index.html 给出）⇒ 逐文件解析时 js_view 全空、
    invoke/ACTIONS 全部扫不到（acc=0 而真树明明有）⇒ **真源是拼装体，不是单文件**。
    故此处 concat 后解析，用偏移把每个位置映射回 (part, 局部行号)。

    顺序来源见 [`read_build_order`]：⛔ 不用 `sorted()`。
    """
    parts_dir = os.path.join(root, PARTS_DIR)
    present = []
    if os.path.isdir(parts_dir):
        present = sorted(f for f in os.listdir(parts_dir)
                         if re.fullmatch(r"\d\d-.*\.html", f))
    files, order_error = read_build_order(root)
    orphans, missing = [], []
    if order_error:
        # 顺序不可判定：仍按存在文件解析（让其余判据可跑），但 judge 会判红。
        files = present
    else:
        orphans = [f for f in present if f not in files]
        missing = [f for f in files if f not in present]
        files = [f for f in files if f in present]
    part_list, chunks = [], []
    for fname in files:
        raw = open(os.path.join(parts_dir, fname), encoding="utf-8").read()
        part_list.append({"file": fname, "bytes": len(raw.encode("utf-8"))})
        chunks.append((fname, raw))
    concat = "".join(raw for _, raw in chunks)
    starts, off = [], 0
    for fname, raw in chunks:
        starts.append((fname, off, line_of(concat, off)))
        off += len(raw)

    def locate(pos):
        fname, sline = starts[0][0], starts[0][2]
        for f, s, sl in starts:
            if s <= pos:
                fname, sline = f, sl
            else:
                break
        return fname, line_of(concat, pos) - (sline - 1)

    base = mask(concat, r"<!--[\s\S]*?-->")           # HTML 注释（平衡，可全局）
    html_view, js_view = split_views(base)

    ids, actions, shortcuts, invokes, flow_tags, refs, dyn_ids = [], [], [], [], [], {}, []
    class_refs = set()
    unparsed = {"invoke_args": 0, "invoke_args_lines": [],
                "spread_objects": 0, "computed_objects": 0}

    # ── label 关联（可及名来源：wrapping label / for=）——J5 精度所需 ──
    label_wrapped, label_for = {}, set()
    for m in re.finditer(r"<label\b([^>]*)>([\s\S]*?)</label>", html_view):
        fid = attr(m.group(1), "for")
        if fid:
            label_for.add(fid)
        text = re.sub(r"<[^>]*>", "", m.group(2)).strip()
        if text:
            for im in ID_RE.finditer(m.group(2)):
                label_wrapped[im.group(1)] = text[:40]

    # ── 元素（id 库存）──
    for m in ELEM_RE.finditer(html_view):
        tag, attrs = m.group(1).lower(), m.group(2)
        eid = attr(attrs, "id")
        if not eid:
            continue
        aria, labelledby = attr(attrs, "aria-label"), attr(attrs, "aria-labelledby")
        title, role = attr(attrs, "title"), attr(attrs, "role")
        onclick, cls, ph = attr(attrs, "onclick"), attr(attrs, "class"), attr(attrs, "placeholder")
        interactive = (tag in INTERACTIVE_TAGS) or (role in INTERACTIVE_ROLES) or bool(onclick)
        if aria:
            named, src = True, "aria-label"
        elif labelledby:
            named, src = True, "aria-labelledby"
        elif eid in label_wrapped:
            named, src = True, "label"
        elif eid in label_for:
            named, src = True, "label-for"
        elif title:
            named, src = True, "title"
        elif tag in ("button", "a", "summary"):
            named, src = True, "content"
        elif ph:
            named, src = False, "placeholder"
        else:
            named, src = (not interactive), "none"
        part, line = locate(m.start())
        ids.append({
            "id": eid, "tag": tag, "part": part, "line": line,
            "classes": [c for c in cls.split() if c],
            "interactive": interactive, "named": named, "name_source": src,
        })

    # ── 快捷键（仅 mod+key 全局绑定）──
    for m in re.finditer(r"e\.metaKey\s*\|\|\s*e\.ctrlKey\)\s*&&\s*e\.key(?:\.toLowerCase\(\))?\s*===\s*\"([^\"]+)\"", js_view):
        part, line = locate(m.start())
        shortcuts.append({"combo": "mod+" + m.group(1), "part": part, "line": line})

    # ── invoke（命令 + 载荷键）──
    for m in re.finditer(r"invoke\(\s*\"([a-zA-Z_0-9]+)\"", js_view):
        cmd = m.group(1)
        pos = m.end()
        has_args, args_parsed, args_keys, spread, computed = False, True, [], False, False
        m2 = re.match(r"\s*,\s*", js_view[pos:pos + 400])
        if m2 and pos + m2.end() < len(js_view) and js_view[pos + m2.end()] == "{":
            has_args = True
            obj, _ = balanced(js_view, pos + m2.end(), "{", "}")
            if obj is None:
                args_parsed = False
            else:
                args_keys, spread, computed = object_keys(obj)
        part, line = locate(m.start())
        invokes.append({
            "cmd": cmd, "part": part, "line": line, "has_args": has_args,
            "args_keys": args_keys, "args_parsed": args_parsed,
            "has_spread": spread, "has_computed": computed,
        })
        if not args_parsed:
            unparsed["invoke_args"] += 1
            unparsed["invoke_args_lines"].append(f"{part}:{line}")
        if spread:
            unparsed["spread_objects"] += 1
        if computed:
            unparsed["computed_objects"] += 1

    # ── 动态创建 id（`x.id = "y"` / setAttribute("id", …)）—— J7 的合法排除项 ──
    for pat in (r"\.id\s*=\s*\"([A-Za-z0-9_-]+)\"",
                r"setAttribute\(\s*\"id\"\s*,\s*\"([A-Za-z0-9_-]+)\"\s*\)"):
        for m in re.finditer(pat, js_view):
            part, line = locate(m.start())
            dyn_ids.append({"id": m.group(1), "part": part, "line": line})

    # ── JS 侧 id 引用（$() / wire() / getElementById / querySelector("#")）──
    for pat, grp in ((r"\$\(\"([A-Za-z0-9_-]+)\"\)", 1),
                     (r"\bwire\(\"([A-Za-z0-9_-]+)\"", 1),
                     (r"getElementById\(\"([A-Za-z0-9_-]+)\"\)", 1),
                     (r"querySelector\(\"#([A-Za-z0-9_-]+)\"\)", 1)):
        for m in re.finditer(pat, js_view):
            part, line = locate(m.start())
            refs.setdefault(m.group(grp), []).append((part, line))

    # ── 类选择器接线（querySelectorAll(".x") / querySelector(".x") / closest(".x")）—— J8 的排除项 ──
    for pat in (r"querySelectorAll\(\s*['\"]\.([A-Za-z0-9_-]+)",
                r"querySelector\(\s*['\"]\.([A-Za-z0-9_-]+)",
                r"closest\(\s*['\"]\.([A-Za-z0-9_-]+)"):
        for m in re.finditer(pat, js_view):
            class_refs.add(m.group(1))

    # ── ACTIONS（S1 动作表）──
    am = re.search(r"const ACTIONS\s*=\s*\[", js_view)
    if am:
        block, _ = balanced(js_view, am.end() - 1, "[", "]")
        if block:
            base_part, base_line = locate(am.end() - 1)
            starts_in_block = [m.start() for m in re.finditer(r"\{\s*label:", block)]
            for i, s in enumerate(starts_in_block):
                chunk = block[s:starts_in_block[i + 1] if i + 1 < len(starts_in_block) else len(block)]
                lab = re.search(r"label:\s*\"([^\"]*)\"", chunk)
                cli = re.search(r"cli:\s*\"([^\"]*)\"", chunk)
                actions.append({
                    "label": lab.group(1) if lab else "",
                    "cli": cli.group(1) if cli else "",
                    "has_run": bool(re.search(r"\brun\s*:", chunk)),
                    "part": base_part,
                    "line": base_line + block[:s].count("\n"),
                })

    # ── 流事件标签 ──
    for m in re.finditer(r"const FLOW_TAG_CLASS\s*=\s*\{([\s\S]*?)\}", js_view):
        part, _ = locate(m.start())
        for p in re.finditer(r"\"([^\"]+)\"\s*:\s*\"([^\"]+)\"", m.group(1)):
            flow_tags.append({"tag": p.group(1), "class": p.group(2), "part": part})

    return {
        "parts": part_list, "ids": ids, "actions": actions, "shortcuts": shortcuts,
        "invokes": invokes, "flow_tags": flow_tags, "refs": refs, "dyn_ids": dyn_ids,
        "class_refs": sorted(class_refs), "unparsed": unparsed,
        "order_error": order_error, "orphans": orphans, "missing_parts": missing,
    }


def balanced_rust(text: str, start: int, open_ch: str, close_ch: str):
    """Rust 版括号配平：**认识生命周期**（`'_` 不是字符串）。

    `balanced` 把 `'` 当字符串开头 ⇒ `tauri::State<'_, ScreenRecorder>` 的引号永不闭合
    ⇒ 整个签名解析失败（`panel_view` 的形参/返回类型因此一直是空的）。
    Rust 里 `'` 有三种用法：字符字面量 `'x'`、生命周期 `'_`、字符串（本文件用 `"`）。
    这里按「后面紧跟闭合引号」判字符字面量，否则当生命周期跳过。
    """
    depth = 0
    i = start
    quote = None
    n = len(text)
    while i < n:
        ch = text[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
            i += 1
            continue
        if ch == '"':
            quote = '"'
            i += 1
            continue
        if ch == "'":
            j = i + 1
            if j < n and text[j] == "\\":
                k = j + 1
                while k < n and text[k] != "'":
                    k += 1
                if k < n:
                    i = k + 1
                    continue
            elif j + 1 < n and text[j + 1] == "'":
                i = j + 2
                continue
            i += 1  # 生命周期：跳过这个引号
            continue
        if ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return text[start:i + 1], i
        i += 1
    return None, start


def split_params(inner: str):
    """切分 Rust 形参列表（顶层逗号切分；字符串/字符/嵌套括号不切）。"""
    params, cur, depth, quote = [], [], 0, None
    for ch in inner:
        if quote:
            cur.append(ch)
            if ch == quote:
                quote = None
            continue
        if ch == '"':
            quote = '"'
            cur.append(ch)
            continue
        if ch == "'":
            j = len(cur)
            rest = inner[j:]
            m = re.match(r"'(?:\\.|[^\\'])'", rest)
            if m:
                cur.append(m.group(0))
                continue
            cur.append(ch)  # 生命周期
            continue
        if ch in "<([":
            depth += 1
            cur.append(ch)
        elif ch in ">)]":
            depth -= 1
            cur.append(ch)
        elif ch == "," and depth == 0:
            params.append("".join(cur))
            cur = []
        else:
            cur.append(ch)
    if "".join(cur).strip():
        params.append("".join(cur))
    return params


def split_top_level(text: str, sep: str):
    """按 `sep` 切分，**顶层**才算分隔（`<>`/`()`/`[]` 内与字符串内不算）。"""
    parts, cur, depth, quote = [], [], 0, None
    for ch in text:
        if quote:
            cur.append(ch)
            if ch == quote:
                quote = None
            continue
        if ch in "\"'`":
            quote = ch
            cur.append(ch)
            continue
        if ch in "<([{":
            depth += 1
        elif ch in ">)]}":
            depth -= 1
        if ch == sep and depth == 0:
            parts.append("".join(cur))
            cur = []
            continue
        cur.append(ch)
    parts.append("".join(cur))
    return parts


def parse_return_type(ret: str):
    """返回类型 → {success, error}。`Result<A, B>` ⇒ error=B；非 Result ⇒ error=None。"""
    ret = re.sub(r"\s+", " ", (ret or "").strip())
    if ret.startswith("->"):
        ret = ret[2:].strip()
    if " where " in ret:
        ret = ret.split(" where ")[0].strip()
    m = re.match(r"^Result\s*<", ret)
    if not m:
        return {"success": ret, "error": None}
    open_at = ret.index("<", m.start())
    inner, _ = balanced(ret, open_at, "<", ">")
    if not inner:
        return {"success": ret, "error": None}
    parts = split_top_level(inner[1:-1], ",")
    success = parts[0].strip() if parts else ""
    error = parts[1].strip() if len(parts) > 1 else None
    return {"success": success, "error": error}


def parse_fns(text: str):
    """本文件内所有 `fn` 定义 → {name: [(函数体, 返回类型串)]}（同名多定义全收）。"""
    out = {}
    for m in FN_RE.finditer(text):
        name = m.group(1)
        p = text.find("(", m.end() - 1)
        sig, _ = balanced_rust(text, p, "(", ")")
        if not sig:
            continue
        after = p + len(sig)
        brace = text.find("{", after)
        if brace == -1:
            continue
        body, _ = balanced_rust(text, brace, "{", "}")
        if body is None:
            continue
        out.setdefault(name, []).append((body[1:-1], text[after:brace].strip()))
    return out


def rust_no_strings(text: str) -> str:
    """Rust 字符串字面量内容 → 等长空白（保留引号与行数）。

    只为「函数调用扫描」服务：字符串里出现的 `foo(` 不是调用。
    注释已由 `rust_code_view` 负责掩码。
    """
    out = list(text)
    i, n = 0, len(text)
    while i < n:
        ch = text[i]
        if ch == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    break
                j += 1
            for k in range(i + 1, min(j, n)):
                if out[k] != "\n":
                    out[k] = " "
            i = j + 1
            continue
        i += 1
    return "".join(out)


def json_macro_spans(body: str):
    """body 内所有 `json!(...)` 宏调用的区间 [(起, 止)]（止 = 右括号位置）。"""
    spans = []
    for m in JSON_MACRO_RE.finditer(body):
        blk, end = balanced(body, m.end() - 1, "(", ")")
        if blk:
            spans.append((m.end() - 1, end))
    return spans


def json_keys_of(body: str):
    """**非嵌套** `json!({...})` 对象字面量的顶层键并集。

    嵌套的 `json!`（数组元素/对象值里的）不是「出参顶层键」——
    例 `json!({"convos": [json!({"id": 1})]})` 的出参顶层键只有 `convos`。
    """
    spans = json_macro_spans(body)
    keys = set()
    for (s, e) in spans:
        nested = any(s2 < s and e <= e2 for (s2, e2) in spans if (s2, e2) != (s, e))
        if nested:
            continue
        inner = body[s + 1:e].strip()
        if not inner.startswith("{"):
            continue
        obj, _ = balanced(inner, 0, "{", "}")
        if not obj:
            continue
        k, _sp, _cp = object_keys(obj)
        keys.update(k)
    return keys


def output_keys_for(name: str, fns: dict, depth: int = 2):
    """命令的出参顶层键集 = 命令体 + 其（≤depth 层）同文件 helper 体内
    **非嵌套** `json!` 对象字面量的顶层键并集。

    口径如实声明（写进契约 `outputs_about`）：这是**静态派生的超集**——
    「局部构造对象」的键也会在内（例如分页列表里每行的键）。
    静态派不出（`serde_json::to_value(&struct)` 等）⇒ 空集 ⇒ 契约记 `null`（未声明）。
    """
    keys = set()
    seen = {name}

    def walk(fname, d):
        nonlocal keys
        for (body, _ret) in fns.get(fname, []):
            keys |= json_keys_of(body)
            if d <= 0:
                continue
            for m in CALL_RE.finditer(rust_no_strings(body)):
                cn = m.group(1)
                if cn in fns and cn not in seen:
                    seen.add(cn)
                    walk(cn, d - 1)

    walk(name, depth)
    return sorted(keys)


def parse_rust(root: str):
    path = os.path.join(root, MAIN_RS)
    text = open(path, encoding="utf-8").read() if os.path.isfile(path) else ""
    m = HANDLER_RE.search(text)
    handlers = re.findall(r"[A-Za-z_][A-Za-z0-9_]*", m.group(1)) if m else []
    commands = {}
    for cm in CMD_RE.finditer(text):
        name = cm.group(1)
        sig, _ = balanced_rust(text, cm.end() - 1, "(", ")")
        params = []
        if sig:
            params = split_params(sig[1:-1])
        parsed_params = []
        for p in params:
            pm = re.match(r"\s*(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([\s\S]+)$", p.strip())
            if not pm:
                continue
            pname, ptype = pm.group(1), pm.group(2).strip()
            if re.search(r"(State<|AppHandle|WebviewWindow|Window<|tauri::)", ptype):
                continue  # Tauri 注入，不经载荷
            parsed_params.append({"param": pname, "type": ptype, "expect": to_lower_camel(pname)})
        commands[name] = parsed_params
    # ── 出参面（2026-10-21 路线 2.1）：返回类型 + 错误形状 + 出参顶层键集 ──
    fns = parse_fns(text)
    returns, out_keys = {}, {}
    for cm in CMD_RE.finditer(text):
        name = cm.group(1)
        sig, _ = balanced_rust(text, cm.end() - 1, "(", ")")
        if not sig:
            continue
        after = cm.end() - 1 + len(sig)
        brace = text.find("{", after)
        if brace == -1:
            continue
        returns[name] = parse_return_type(text[after:brace])
        out_keys[name] = output_keys_for(name, fns)
    return {
        "handlers": handlers, "commands": commands,
        "returns": returns, "output_keys": out_keys,
    }


# ─────────────── OpenUI 白名单漂移（J10：serde 真源 ↔ 桌面渲染器）───────────────
#
# 外源机制：thesysdev/open-intelligent-ui 的「库 → spec/system-prompt 再生成」
# 纪律（吸收档 2026-10-19 的 O1）。我方不引 Node/CLI，用**静态门**做本地等价：
# 改 enum 或渲染器任一侧，J10 必须见红。真源 = `nt_openui.rs` 的 serde 形状。

def rust_code_view(text: str) -> str:
    """Rust 注释 → 等长空白（保留字符串；不把 `'` 生命周期当字符字面量）。

    只为 J10 的 enum 变体扫描服务：偏移/行号不变，注释里的花括号不再干扰配平。
    """
    out = list(text)
    i, n = 0, len(text)
    in_str = False
    while i < n:
        ch = text[i]
        if in_str:
            if ch == "\\":
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
            continue
        if ch == '"':
            in_str = True
            i += 1
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j == -1 else j
            for k in range(i, j):
                out[k] = " "
            i = j
            continue
        if text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j == -1 else j + 2
            for k in range(i, j):
                if out[k] != "\n":
                    out[k] = " "
            i = j
            continue
        i += 1
    return "".join(out)


def snake_case(name: str) -> str:
    """PascalCase → snake_case（serde `rename_all = "snake_case"` 的最小实现）。"""
    s1 = re.sub(r"(.)([A-Z][a-z]+)", r"\1_\2", name)
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s1).lower()


def parse_openui_rust_types(raw: str):
    """从 `pub enum OpenUiComponent` 抽 serde 线上 type 集。

    支持 enum 级 `#[serde(rename_all = "snake_case")]` 与变体级
    `#[serde(rename = "…")]`；其他 rename 约定**显式报错**（fail-closed：
    解析器不认识就不许静默放过）。
    """
    src = rust_code_view(raw)
    m = re.search(r"\bpub\s+enum\s+OpenUiComponent\b", src)
    if not m:
        raise ValueError("找不到 `pub enum OpenUiComponent`（真源名字改了？）")
    head = src[max(0, m.start() - 500):m.start()]
    rename_all = None
    for am in re.finditer(r"#\[serde\(([\s\S]*?)\)\]", head):
        rm = re.search(r'rename_all\s*=\s*"([^"]+)"', am.group(1))
        if rm:
            rename_all = rm.group(1)
    if rename_all not in (None, "snake_case"):
        raise ValueError(f"不支持的 serde rename_all={rename_all!r}（J10 只实现 snake_case）")
    brace = src.find("{", m.end())
    if brace == -1:
        raise ValueError("OpenUiComponent 枚举缺 `{`")
    block, _ = balanced(src, brace, "{", "}")
    if block is None:
        raise ValueError("OpenUiComponent 枚举花括号不配平")
    names, i, depth, pending_rename = [], 0, 0, None
    while i < len(block):
        ch = block[i]
        if ch == '"':
            i += 1
            while i < len(block):
                if block[i] == "\\":
                    i += 2
                    continue
                if block[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "#" and depth == 1:
            j = block.find("[", i)
            if j != -1:
                attr, end = balanced(block, j, "[", "]")
                if attr:
                    rm = re.search(r'rename\s*=\s*"([^"]+)"', attr)
                    if rm:
                        pending_rename = rm.group(1)
                    i = end + 1
                    continue
        if ch == "{":
            depth += 1
            i += 1
            continue
        if ch == "}":
            depth -= 1
            i += 1
            continue
        if depth == 1 and (ch.isalpha() or ch == "_"):
            j = i + 1
            while j < len(block) and (block[j].isalnum() or block[j] == "_"):
                j += 1
            ident = block[i:j]
            k = j
            while k < len(block) and block[k].isspace():
                k += 1
            nxt = block[k] if k < len(block) else ""
            if nxt in "{=(,":
                names.append(pending_rename or (snake_case(ident) if rename_all else ident))
                pending_rename = None
            i = j
            continue
        i += 1
    if not names:
        raise ValueError("OpenUiComponent 枚举没解析出任何变体")
    return names


def parse_openui_js_types(raw: str):
    """从 `openuiNode` 的 `switch (c.type)` 抽 `case "…"` 集 + 函数起始行。"""
    src = code_view(raw)
    m = re.search(r"function\s+openuiNode\s*\([^)]*\)\s*\{", src)
    if not m:
        raise ValueError("找不到 `function openuiNode(c) {`（渲染器名字改了？）")
    block, _ = balanced(src, m.end() - 1, "{", "}")
    if block is None:
        raise ValueError("openuiNode 函数花括号不配平")
    sm = re.search(r"switch\s*\(\s*c\.type\s*\)\s*\{", block)
    if not sm:
        raise ValueError("openuiNode 内找不到 `switch (c.type) {`")
    switch_block, _ = balanced(block, sm.end() - 1, "{", "}")
    if switch_block is None:
        raise ValueError("openuiNode 的 switch 花括号不配平")
    cases = [mm.group(2) for mm in re.finditer(r"\bcase\s+([\"'])([^\"']+)\1\s*:", switch_block)]
    if not cases:
        raise ValueError("openuiNode 的 switch 没解析出任何 case")
    return cases, line_of(raw, m.start())


def parse_openui_whitelist(root: str):
    """两侧白名单 + 解析错误（错误不静默：J10 按 FAIL 处理）。"""
    out = {"rust_types": [], "js_types": [], "rust_error": "", "js_error": "",
           "js_part": GENUI_PART, "js_line": 0}
    try:
        raw = open(os.path.join(root, OPENUI_RS), encoding="utf-8").read()
        out["rust_types"] = sorted(parse_openui_rust_types(raw))
    except (OSError, ValueError) as e:
        out["rust_error"] = f"{OPENUI_RS}: {e}"
    try:
        raw = open(os.path.join(root, GENUI_PART), encoding="utf-8").read()
        types, line = parse_openui_js_types(raw)
        out["js_types"] = sorted(types)
        out["js_line"] = line
    except (OSError, ValueError) as e:
        out["js_error"] = f"{GENUI_PART}: {e}"
    return out


def judge_openui_whitelist(root: str):
    """J10：双向差集。任一侧多/少 ⇒ 一条 blocking finding（含两边完整清单）。"""
    w = parse_openui_whitelist(root)
    if w["rust_error"] or w["js_error"]:
        errs = "；".join(x for x in (w["rust_error"], w["js_error"]) if x)
        return [{
            "code": "openui_whitelist_drift", "blocking": True,
            "detail": f"J10 openui 白名单无法判定（解析失败 ⇒ 按 FAIL）：{errs}。"
                      f" 修法：确认文件存在，且枚举/渲染器没被改写成 J10 不认识的形式。",
            "part": GENUI_PART, "line": w["js_line"],
        }]
    rust, js = set(w["rust_types"]), set(w["js_types"])
    rust_only, js_only = sorted(rust - js), sorted(js - rust)
    if not rust_only and not js_only:
        return []
    detail = (
        f"J10 openui 白名单漂移：Rust 枚举 {sorted(rust)} ↔ 渲染器 {sorted(js)}"
        f"（{GENUI_PART}:{w['js_line']}）"
        f"。 仅 Rust 有（渲染器缺 case，节点会被静默跳过不画）：{rust_only or '无'}"
        f"；仅渲染器有（枚举不接受，模型永远画不出来）：{js_only or '无'}"
        f"。 修法：两侧同步补 case / 补枚举变体 / 统一改名（真源 = {OPENUI_RS} 的 serde 形状）。"
    )
    return [{
        "code": "openui_whitelist_drift", "blocking": True, "detail": detail,
        "part": GENUI_PART, "line": w["js_line"],
    }]


# ─────────────────────────── 判据 ───────────────────────────

def judge(parsed, rust):
    findings = []

    def add(code, blocking, detail, part, line):
        findings.append({"code": code, "blocking": blocking, "detail": detail, "part": part, "line": line})

    # J0a：拼装顺序不可判定 ⇒ 一切下游判据都不可信，直接判红。
    # 实测依据：旧实现 sorted() 造成 101 条假阳性（见 read_build_order）。
    if parsed.get("order_error"):
        add("part_order_unknown", True,
            f"parts 拼装顺序不可判定：{parsed['order_error']}。"
            f" 顺序错了会让解析树错位，进而报出一串假的 js_ref_missing_id ⇒ 判据失去意义。"
            f" 修法：在 {BUILD_SCRIPT} 里保留 `cat … > ../prototype/index.html` 段，或在此门内显式声明顺序。",
            BUILD_SCRIPT, 0)
    # J0b：文件在 parts/ 里但没被拼装 ⇒ 这段 UI 永不生效（写了等于没写）。
    for f in parsed.get("orphans", []):
        add("part_not_assembled", True,
            f"{PARTS_DIR}/{f} 存在，但没有被 {BUILD_SCRIPT} 拼进 prototype ⇒ "
            f"文件里的 DOM/JS 在真应用里一个像素都不生效（同文件里引用的 id 也会被误判为「缺失」）。"
            f" 修法：把它加进 cat 段，或删除该文件。",
            f"{PARTS_DIR}/{f}", 0)
    # J0c：脚本列了但文件不在 ⇒ 拼装会中断（cat 报错，产物是半截）。
    for f in parsed.get("missing_parts", []):
        add("part_missing", True,
            f"{BUILD_SCRIPT} 列了 {f}，但 {PARTS_DIR}/ 里没有这个文件 ⇒ `cat` 中断，产物是半截 HTML。"
            f" 修法：补文件，或从 cat 段删除该行。",
            BUILD_SCRIPT, 0)

    handlers = set(rust["handlers"])
    # J9：声明了命令但没注册
    for name in sorted(rust["commands"]):
        if name not in handlers:
            add("command_not_registered", True,
                f"`#[tauri::command] fn {name}` 未列入 generate_handler! ⇒ 前端 invoke 必死于「command not found」。"
                f" 修法：把 {name} 加进 desktop-ui/src/main.rs 的 generate_handler![...]", MAIN_RS, 0)
    # J11：错误形状统一（2026-10-21 路线 2.1）
    #   桌面 IPC 的错误形状统一是 `Err(String)`：前端只需 `catch (e) => 提示(e)`。
    #   改一条命令的错误类型（如 `Result<_, i32>`）⇒ 形状不再统一 ⇒ 判红。
    for name in sorted(rust.get("returns", {})):
        err = rust["returns"][name].get("error")
        if err and err != "String":
            add("ipc_error_shape_not_unified", True,
                f"命令 `{name}` 的错误类型是 `{err}`，不是统一的 `String` ⇒ 前端的"
                f" `catch (e) => 提示(e)` 拿到的不是字符串（会渲染成 [object Object]）。"
                f" 修法：统一成 `Result<_, String>`，错误用 `.map_err(|e| e.to_string())` 转字符串。",
                MAIN_RS, 0)
    # J1/J2：JS invoke 侧
    for inv in parsed["invokes"]:
        cmd, where = inv["cmd"], f"{inv['part']}:{inv['line']}"
        if cmd not in handlers:
            add("invoke_cmd_not_registered", True,
                f"JS invoke(\"{cmd}\") 未在 generate_handler! 注册 ⇒ 运行时失败。"
                f" 修法：在 desktop-ui/src/main.rs 注册该命令，或删除此调用（{where}）", inv["part"], inv["line"])
            continue
        params = rust["commands"].get(cmd)
        if not params or not inv.get("has_args"):
            continue
        expected = {p["expect"] for p in params}
        js_keys = set(inv["args_keys"])
        for k in sorted(js_keys - expected):
            add("ipc_arg_unknown", True,
                f"invoke(\"{cmd}\") 传载荷键 `{k}`，而 Rust 形参期望 {sorted(expected)}"
                f"（Tauri 默认 lowerCamel、精确匹配、无 snake_case 回退）⇒ 该键读不到。"
                f" 修法：改键名为期望集内的键，或改 Rust 形参名（{where}）", inv["part"], inv["line"])
        if inv["has_spread"] or inv["has_computed"]:
            continue  # 键集不完整（`...rest` / 计算键）—— missing 判定会假阳性，跳过（unparsed 已计数）
        option_names = {p["expect"] for p in params if p["type"].startswith("Option<")}
        for p in params:
            if p["expect"] not in js_keys and p["expect"] not in option_names:
                add("ipc_arg_missing", True,
                    f"invoke(\"{cmd}\") 未提供非 Option 形参 `{p['param']}`（期望键 `{p['expect']}`）⇒ 运行时硬失败。"
                    f" 修法：补键，或把 Rust 形参改为 Option（{where}）", inv["part"], inv["line"])
    # J3：S1 动作表
    for a in parsed["actions"]:
        if not a["cli"].strip():
            add("action_missing_cli", True,
                f"动作「{a['label']}」缺等价机器调用（cli）—— S1 doctrine：说不出的不许上船。"
                f" 修法：填 cli（读口/写口名）或撤下该动作", a["part"], a["line"])
        if not a["has_run"]:
            add("action_missing_run", True,
                f"动作「{a['label']}」缺 run 执行体 ⇒ 面板里点了没反应。 修法：补 run", a["part"], a["line"])
    # J4：重复 id
    seen = {}
    for e in parsed["ids"]:
        seen.setdefault(e["id"], []).append(e)
    for eid, rows in seen.items():
        if len(rows) > 1:
            where = ", ".join(f"{r['part']}:{r['line']}" for r in rows)
            add("duplicate_id", True,
                f"id `{eid}` 出现 {len(rows)} 次（{where}）—— `$()` 只取第一个，其余为死元素。"
                f" 修法：保留一个，另一个改名", rows[1]["part"], rows[1]["line"])
    # J5：交互控件可及名（aria-label/aria-labelledby/关联 label/title/content 均算；
    #     仅 placeholder 可及 ⇒ 仍报 info —— 可寻址但不达无障碍名标准）
    for e in parsed["ids"]:
        if e["interactive"] and not e["named"]:
            if e["name_source"] == "placeholder":
                add("unnamed_interactive", False,
                    f"交互元素 `{e['id']}`（<{e['tag']}>）仅 placeholder 可及 —— AX 多按描述暴露，不够稳。"
                    f" 修法：补 aria-label 或 title", e["part"], e["line"])
            else:
                add("unnamed_interactive", False,
                    f"交互元素 `{e['id']}`（<{e['tag']}>）无 aria-label/labelledby/关联 label/title"
                    f" —— 真窗门按 AX 找它时只能靠坐标。 修法：补 aria-label 或 title", e["part"], e["line"])
    # J7/J8：id 引用对账（JS 引用了不存在的 id 最危险：wire() 静默不接线）
    refs = parsed["refs"]
    html_ids = {e["id"] for e in parsed["ids"]}
    dyn_ids = {d["id"] for d in parsed["dyn_ids"]}
    for rid, rows in sorted(refs.items()):
        if rid not in html_ids and rid not in dyn_ids:
            where = ", ".join(f"{f}:{l}" for f, l in rows[:3])
            add("js_ref_missing_id", True,
                f"JS 引用 id `{rid}` 但 HTML 无此元素（{where}）—— `$()` 返回 null ⇒ 接线静默失效。"
                f" 修法：补元素、或改 id 拼写、或删除该引用", rows[0][0], rows[0][1])
    # J8：id 无任何引用（id 引用、类选择器都不覆盖）
    class_refs = set(parsed["class_refs"])
    for e in parsed["ids"]:
        if e["id"] not in refs and not (set(e["classes"]) & class_refs):
            add("id_never_referenced", False,
                f"id `{e['id']}`（<{e['tag']}>）无 id 引用、类选择器也不覆盖 —— 可能是死标记（审阅用）。"
                f" 修法：如属纯 CSS 锚点可忽略；否则接线或删除", e["part"], e["line"])
    findings.sort(key=lambda f: (f["part"], f["line"], f["code"]))
    return findings


# ─────────────────────────── 组装 ───────────────────────────

def build_outputs(rust):
    """出参契约段：每条命令的 {keys, error, success}。

    · `keys`   —— 出参顶层键集（**静态派生**：`json!` 对象字面量的顶层键并集，
                   含命令体与 ≤2 层同文件 helper 体；派不出 ⇒ `null` = 未声明）。
    · `error`  —— 错误形状（统一 `String`；非 Result ⇒ `null`）。
    · `success`—— 成功出参类型。
    """
    out = {}
    for name in sorted(rust.get("commands", {})):
        ret = rust.get("returns", {}).get(name, {})
        keys = rust.get("output_keys", {}).get(name) or []
        out[name] = {
            "keys": keys if keys else None,
            "error": ret.get("error"),
            "success": ret.get("success"),
        }
    return out


def build_contract(root: str):
    parsed = parse_parts(root)
    rust = parse_rust(root)
    findings = judge(parsed, rust)
    interactive = [e for e in parsed["ids"] if e["interactive"]]
    outputs = build_outputs(rust)
    contract = {
        "about": "desktop-ui UI 契约（生成物，勿手改；真源 = desktop-ui/parts/*.html + desktop-ui/src/main.rs）。"
                 "生成/检查：plugins/scripts/ops/nt_ui_contract.py。方法论来源：longbridge/nsh（Apache-2.0）的"
                 "「模型可读文档 + 框架自带检查 + 拒绝信息教修法」三纪律；代码为自成实现。",
        "schema": 2,
        "regen": "python3 plugins/scripts/ops/nt_ui_contract.py --update",
        "outputs_about": "outputs 段 = 每条 invoke 命令的**出参**契约（路线 2.1，2026-10-21）。"
                         "keys = 出参顶层键集，**静态派生**口径：命令体与 ≤2 层同文件 helper 体内"
                         "所有**非嵌套** `json!({...})` 对象字面量的顶层键并集（⇒ 是真出参的**超集**："
                         "局部构造对象的键也在内；静态派不出时记 null = 未声明）。"
                         "error = 错误形状（统一 String）。success = 成功出参类型。"
                         "改一条命令的出参 ⇒ 本段变化 ⇒ --check 判红（漂移门）。",
        "parts": parsed["parts"],
        "totals": {
            "parts": len(parsed["parts"]),
            "bytes": sum(p["bytes"] for p in parsed["parts"]),
            "ids": len(parsed["ids"]),
            "interactive": len(interactive),
            "actions": len(parsed["actions"]),
            "invokes": len(parsed["invokes"]),
            "shortcuts": len(parsed["shortcuts"]),
            "flow_tags": len(parsed["flow_tags"]),
            "dynamic_ids": len(parsed["dyn_ids"]),
            "handlers": len(rust["handlers"]),
            "outputs": len(outputs),
            "outputs_declared": sum(1 for v in outputs.values() if v.get("keys")),
            "findings_blocking": sum(1 for f in findings if f["blocking"]),
            "findings_info": sum(1 for f in findings if not f["blocking"]),
        },
        "rust": {"handler_count": len(rust["handlers"]), "commands": sorted(rust["handlers"])},
        "outputs": outputs,
        "ids": parsed["ids"],
        "dynamic_ids": parsed["dyn_ids"],
        "class_refs": parsed["class_refs"],
        "actions": parsed["actions"],
        "shortcuts": parsed["shortcuts"],
        "flow_tags": parsed["flow_tags"],
        "invokes": parsed["invokes"],
        "unparsed": parsed["unparsed"],
        "findings": findings,
        # AI 供料面（nsh 纪律「模型可读文档」 → 本项目化为生成文本，2026-10-26）。
        # 让模型/agent 在生成或修改 UI 前读一份**从单一真源生成**的 llms.txt，
        # 而不是在 222KB 的 parts 拼接里猜 id / 动作 / invoke。与上游机制同源，
        # 实现不同（本项目自成生成器），判定：化为已有 + 机器可读。
        "llms": build_llms(parsed, rust),
    }
    return contract


def build_llms(parsed, rust) -> dict:
    """生成 AI 供料面（llms.txt 内容）。

    内容 = 单一真源自述：UI 真源说明 / 真源分片 / 动作表 / invoke 命令清单 /
    openui 围栏协议 / 设计 token 位置。模型读它，再据此生成 UI —— 这是
    「生成 ≠ 手写」的机器入口，也是 nsh 三纪律落地到自有壳的关键缺口。
    """
    actions = parsed.get("actions") or []
    invokes = parsed.get("invokes") or []
    openui_js_line = 240
    # openui 白名单（双向一致的 J10 通过即可引用，失败时给全名单兜底）。
    try:
        w = parse_openui_whitelist(REPO)
        if not w["rust_error"] and not w["js_error"]:
            openui_js_line = w["js_line"]
        openui_types = sorted(set(w.get("rust_types") or []) | set(w.get("js_types") or []))
    except Exception:
        openui_types = ["card", "row", "col", "text", "chart", "form", "tool", "map"]

    llms_lines = [
        "# neobot desktop UI — AI 供料面（llms.txt 形态）",
        "# 生成于 nt_ui_contract 门；真源 = desktop-ui/parts/*.html + desktop-ui/src/main.rs",
        "# 方法论来源：longbridge/nsh（Apache-2.0）的「模型可读文档」纪律",
        "",
        "## 单一真源",
        f"- UI 由 {len(parsed.get('parts') or [])} 个 part 拼成并渲染。",
        f"- 合约生成：python3 plugins/scripts/ops/nt_ui_contract.py --update",
        f"- 漂移门：python3 plugins/scripts/ops/nt_ui_contract.py --check --strict",
        "",
        "## 动作表（说不出的动作不许上船）",
    ]
    for a in actions:
        llms_lines.append(
            f"- {a.get('label', '')} → CLI：{a.get('cli', '')}（有 run={bool(a.get('has_run'))}）"
        )
    llms_lines.append("")
    llms_lines.append("## Invoke 命令（前端 → Rust Tauri 命令）")
    for inv in invokes:
        keys = ", ".join(inv.get("args_keys") or [])
        llms_lines.append(
            f"- {inv.get('cmd')}（keys: {keys or '无'}) — {inv.get('part')}:{inv.get('line')}"
        )
    llms_lines += [
        "",
        "## 生成式 UI（openui 围栏）",
        "- 模型回答末尾可输出 ```` ```openui ```` 围栏，内含单棵 tagged JSON 组件树。",
        "- 可用 type（Rust enum ↔ 渲染器一致，J10 门校验）：",
    ]
    llms_lines.append(" ".join(f"`{t}`" for t in openui_types))
    llms_lines += [
        "- 执行/动作面是对话层（tool 只示意），面板只画不改。",
        "",
        "## 设计 token",
        "- 色/字/间距 token 单一来源：desktop-ui/parts/01-head.html（CSS vars）。",
        "- 字体 token：--font-xsmall/small/base/large/xl/mono（定义于 01-head.html）。",
        "",
        "## 不做的事",
        "- 不做视觉质量判定（真窗门负责）。",
        "- 不做运行时往返判定（真 app 门负责）。",
    ]
    return {
        "schema": 2,
        "source_method": "nt_ui_contract.py 静态生成",
        "llms_lines": [ln for ln in llms_lines if ln is not None],
        "counts": {
            "actions": len(actions),
            "invokes": len(invokes),
            "openui_types": openui_types,
        },
    }


def serialize(contract) -> str:
    return json.dumps(contract, ensure_ascii=False, indent=2, sort_keys=False) + "\n"


# ─────────────────────────── 出口 ───────────────────────────

def print_report(contract):
    t = contract["totals"]
    print(f"[契约] parts={t['parts']} bytes={t['bytes']} ids={t['ids']} 交互={t['interactive']} "
          f"actions={t['actions']} invokes={t['invokes']} shortcuts={t['shortcuts']} "
          f"flow_tags={t['flow_tags']} handlers={t['handlers']}")
    if contract["unparsed"]["invoke_args"]:
        print(f"[契约] ⚠️ 未解析 invoke args × {contract['unparsed']['invoke_args']}: "
              f"{', '.join(contract['unparsed']['invoke_args_lines'][:8])}")
    blocking = [f for f in contract["findings"] if f["blocking"]]
    infos = [f for f in contract["findings"] if not f["blocking"]]
    for f in blocking:
        print(f"[BLOCK] {f['code']} {f['part']}:{f['line']} {f['detail']}")
    for f in infos[:40]:
        print(f"[info ] {f['code']} {f['part']}:{f['line']} {f['detail']}")
    if len(infos) > 40:
        print(f"[info ] …（另 {len(infos) - 40} 条 info，见 desktop-ui/ui-contract.json 的 findings）")
    if not contract["findings"]:
        print("[契约] 无 findings。")


def judge_output_drift(committed: dict, fresh: dict):
    """J12：已提交契约的出参形状 ↔ 当前代码派生的出参形状。

    与「契约整体漂移」互补：这里给的是**点名**的差集（少了哪个键 / 多了哪个键），
    而不是几百行 diff。判定只吃两份契约（已提交 vs 现算）⇒ 纯函数 ⇒ 可自证。
    """
    findings = []
    c_out = committed.get("outputs") or {}
    f_out = fresh.get("outputs") or {}

    def add(code, detail):
        findings.append({"code": code, "blocking": True, "detail": detail,
                         "part": MAIN_RS, "line": 0})

    for name in sorted(f_out):
        fc = f_out[name] or {}
        cc = c_out.get(name)
        if cc is None:
            add("ipc_output_unregistered",
                f"命令 `{name}` 没有出参契约条目（契约过期）⇒ 它的出参不受契约约束。"
                f" 修法：python3 plugins/scripts/ops/nt_ui_contract.py --update")
            continue
        ck = sorted(cc.get("keys") or [])
        fk = sorted(fc.get("keys") or [])
        if ck != fk:
            gone = [k for k in ck if k not in fk]
            added = [k for k in fk if k not in ck]
            add("ipc_output_drift",
                f"命令 `{name}` 的出参键集变了：少了 {gone or '无'}；多了 {added or '无'}"
                f"（已提交契约 {ck} ↔ 当前代码 {fk}）"
                f" 修法：若是有意改出参 ⇒ 重生成契约（--update）；若不是 ⇒ 把出参改回去。")
        ce = cc.get("error")
        fe = fc.get("error")
        if (ce or None) != (fe or None):
            add("ipc_error_shape_drift",
                f"命令 `{name}` 的错误形状变了：{ce or '无'} → {fe or '无'}"
                f" 修法：错误形状统一 String；改了就重生成契约（--update）。")
    for name in sorted(c_out):
        if name not in f_out:
            add("ipc_output_stale",
                f"契约里有命令 `{name}` 的出参条目，但代码里已没有这条命令"
                f" 修法：重生成契约（--update）。")
    return findings


def cmd_check(root: str) -> int:
    path = os.path.join(root, CONTRACT_REL)
    fresh = serialize(build_contract(root))
    # J10 独立于契约 JSON（--update 不写它）：只在这里判红，保持 --update/--check
    # 的既有语义 —— 契约仍只由 parts/main.rs 的真源再生。
    drift = judge_openui_whitelist(root)
    for f in drift:
        print(f"[BLOCK] {f['code']} {f['part']}:{f['line']} {f['detail']}")
    if not os.path.isfile(path):
        print(f"[check] FAIL：{CONTRACT_REL} 不存在。修法：跑 --update 并提交。")
        return 1
    committed = open(path, encoding="utf-8").read()
    # J12：出参漂移（点名差集；比整体 diff 更能指认「哪个命令少了哪个键」）。
    out_findings = []
    try:
        committed_json = json.loads(committed)
    except (ValueError, TypeError) as e:
        committed_json = {}
        out_findings.append({
            "code": "ipc_output_unreadable", "blocking": True,
            "detail": f"{CONTRACT_REL} 不是合法 JSON（{e}）⇒ 出参契约无法比对。修法：跑 --update 重生成。",
            "part": CONTRACT_REL, "line": 0,
        })
    else:
        out_findings.extend(judge_output_drift(committed_json, json.loads(fresh)))
    for f in out_findings:
        print(f"[BLOCK] {f['code']} {f['part']}:{f['line']} {f['detail']}")
    if committed != fresh:
        import difflib
        diff = list(difflib.unified_diff(committed.splitlines()[:4000], fresh.splitlines()[:4000],
                                         "committed", "regenerated", lineterm="", n=1))
        print(f"[check] FAIL：{CONTRACT_REL} 已过期（parts 或 main.rs 变了，契约没重生成）。")
        for line in diff[:30]:
            print("  " + line)
        print("  修法：python3 plugins/scripts/ops/nt_ui_contract.py --update && git add desktop-ui/ui-contract.json")
        return 1
    if out_findings:
        print(f"[check] FAIL：出参契约漂移（{len(out_findings)} 条）。")
        return 1
    if drift:
        print(f"[check] FAIL：J10 openui 白名单漂移（{len(drift)} 条）——渲染器与 Rust 枚举不同步。")
        return 1
    print(f"[check] PASS：契约与真源一致（{CONTRACT_REL}）。")
    return 0


def cmd_selftest() -> int:
    """合成夹具：每类判据必须**见红**，干净夹具必须**全绿**（新门先证能失败）。"""
    import tempfile
    tmp = tempfile.mkdtemp(prefix="nt-ui-contract-selftest-")
    parts = os.path.join(tmp, PARTS_DIR)
    os.makedirs(parts)
    # 拼装顺序真源（2026-10-29）：夹具也必须给 build-prototype.sh，
    # 否则 J0a 判红 —— 那会让所有「干净夹具应全绿」的断言失去意义。
    open(os.path.join(parts, "build-prototype.sh"), "w", encoding="utf-8").write(
        "#!/bin/sh\ncat 01-x.html 11-script-genui.html > ../prototype/index.html\n")
    os.makedirs(os.path.join(tmp, "desktop-ui", "src"))
    # J10 两侧夹具：干净的渲染器 + 干净的 serde 枚举（8 ↔ 8 同步）。
    openui_js = """
function openuiNode(c) {
  switch (c.type) {
    case "map": return null;
    case "chart": return null;
    case "form": return null;
    case "tool": return null;
    case "text": return null;
    case "card": return null;
    case "row": case "col": return null;
    default: return null;
  }
}
"""
    openui_rs = """#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OpenUiComponent {
    Map { lat: f64, lng: f64, markers: Vec<Marker> },
    Chart { chart_type: ChartType, data: Vec<DataPoint> },
    Form { fields: Vec<FormField> },
    Tool { name: String, params: std::collections::HashMap<String, String> },
    Text { content: String },
    Card { title: String, children: Vec<OpenUiComponent> },
    Row { children: Vec<OpenUiComponent> },
    Col { children: Vec<OpenUiComponent> },
}
"""
    os.makedirs(os.path.dirname(os.path.join(tmp, OPENUI_RS)), exist_ok=True)
    open(os.path.join(tmp, OPENUI_RS), "w", encoding="utf-8").write(openui_rs)
    # 渲染器夹具单独落一个 part（真树形态：parts/11 是裸 JS，script 标签由拼装体给出）。
    open(os.path.join(parts, "11-script-genui.html"), "w", encoding="utf-8").write(openui_js)
    dirty = """<!doctype html><html><body>
<button id="btn-ok" aria-label="ok">OK</button>
<button id="dup-x" title="a">A</button>
<button id="dup-x">B</button>
<div id="orphan-div" onclick="go()">无 aria</div>
<label>名字<input id="lab-in"></label>
<input id="ph-in" placeholder="x">
<script>
const ACTIONS = [
  { label: "好动作", cli: "读口 good_read", run: () => console.log("x") },
  { label: "坏动作", run: () => console.log("y") },
];
const FLOW_TAG_CLASS = { "电脑": "computer" };
document.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") { }
});
async function boot() {
  wire("btn-ok", () => {});
  wire("ghost-wire", () => {});
  await invoke("ghost_cmd");
  await invoke("real_cmd", { wrongKey: 1 });
  await invoke("real_cmd2", { realThing2 });
  const dyn = document.createElement("div"); dyn.id = "dyn-el"; $("dyn-el");
}
</script></body></html>
"""
    open(os.path.join(parts, "01-x.html"), "w", encoding="utf-8").write(dirty)
    open(os.path.join(tmp, MAIN_RS), "w", encoding="utf-8").write("""#[tauri::command]
fn real_cmd(real_thing: String) -> Result<(), String> { Ok(()) }
#[tauri::command]
fn real_cmd2(real_thing2: String) -> Result<(), String> { Ok(()) }
#[tauri::command]
fn dead_cmd(x: u32) -> Result<(), String> { Ok(()) }
fn main() { tauri::Builder::default().invoke_handler(tauri::generate_handler![real_cmd, real_cmd2, real_thing_no]); }
""")
    checks = []
    c = build_contract(tmp)
    codes = {f["code"] for f in c["findings"] if f["blocking"]}
    want = {"invoke_cmd_not_registered", "ipc_arg_unknown", "ipc_arg_missing",
            "action_missing_cli", "duplicate_id", "js_ref_missing_id", "command_not_registered"}
    for w in sorted(want):
        ok = w in codes
        checks.append((ok, f"夹具A 判红 {w}"))
    ok5 = any(f["code"] == "unnamed_interactive" for f in c["findings"])
    checks.append((ok5, "夹具A info unnamed_interactive"))
    ok8 = any(f["code"] == "id_never_referenced" for f in c["findings"])
    checks.append((ok8, "夹具A info id_never_referenced"))
    ok_sh = not any("real_cmd2" in f["detail"] for f in c["findings"])
    checks.append((ok_sh, "夹具A shorthand 键（{ realThing2 }）不误报"))
    ok_dyn = not any("dyn-el" in f["detail"] for f in c["findings"])
    checks.append((ok_dyn, "夹具A 动态 id（dyn.id = \"dyn-el\"）不误报"))
    ok_lab = not any(f["code"] == "unnamed_interactive" and "lab-in" in f["detail"] for f in c["findings"])
    checks.append((ok_lab, "夹具A wrapping label 可及名（lab-in 不误报）"))
    ok_ph = any(f["code"] == "unnamed_interactive" and "ph-in" in f["detail"] for f in c["findings"])
    checks.append((ok_ph, "夹具A 仅 placeholder（ph-in 报 info）"))

    clean = """<!doctype html><html><body>
<button id="btn-ok" aria-label="ok">OK</button>
<script>
const ACTIONS = [ { label: "好动作", cli: "读口 good_read", run: () => {} } ];
async function boot() { wire("btn-ok", () => {}); await invoke("real_cmd", { realThing: "1" }); }
</script></body></html>
"""
    # 干净夹具的 main.rs 带一条**有出参**的命令（real_cmd3）—— 出参契约（J11/J12）
    # 的死/活两态夹具要靠它：出参键集从 `json!` 字面量派生。
    clean_rs = """#[tauri::command]
fn real_cmd(real_thing: String) -> Result<(), String> { Ok(()) }
#[tauri::command]
fn real_cmd3() -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({"alpha": 1, "beta": 2}))
}
fn main() { tauri::Builder::default().invoke_handler(tauri::generate_handler![real_cmd, real_cmd3]); }
"""
    open(os.path.join(parts, "01-x.html"), "w", encoding="utf-8").write(clean)
    open(os.path.join(tmp, MAIN_RS), "w", encoding="utf-8").write(clean_rs)
    c2 = build_contract(tmp)
    ok = not any(f["blocking"] for f in c2["findings"])
    checks.append((ok, f"夹具B 干净 ⇒ 0 blocking（实际 {[f['code'] for f in c2['findings'] if f['blocking']]}）"))
    w = parse_openui_whitelist(tmp)
    expected_types = sorted(["map", "chart", "form", "tool", "text", "card", "row", "col"])
    ok_j10 = (not w["rust_error"] and not w["js_error"]
              and w["rust_types"] == expected_types
              and w["js_types"] == expected_types)
    checks.append((ok_j10, f"夹具B J10 白名单同步 8↔8（rust={w['rust_types']} js={w['js_types']}）"))

    path = os.path.join(tmp, CONTRACT_REL)
    open(path, "w", encoding="utf-8").write(serialize(c2))
    rc_check_clean = cmd_check(tmp)
    open(os.path.join(parts, "01-x.html"), "a", encoding="utf-8").write("\n<!-- drift -->\n")
    rc_check_drift = cmd_check(tmp)
    checks.append((rc_check_clean == 0, "夹具B 契约新鲜 ⇒ --check PASS"))
    checks.append((rc_check_drift == 1, "夹具B 改动后 ⇒ --check FAIL（漂移门有牙）"))

    # ── 夹具C：渲染器缺一个 case（map）⇒ J10 必红，且点名「仅 Rust 有」──
    html_path = os.path.join(parts, "01-x.html")
    js_path = os.path.join(parts, "11-script-genui.html")
    open(js_path, "w", encoding="utf-8").write(
        openui_js.replace('    case "map": return null;\n', "", 1))
    f_c = judge_openui_whitelist(tmp)
    ok_c = any(f["code"] == "openui_whitelist_drift"
               and "'map'" in f["detail"]
               and "仅 Rust 有" in f["detail"]
               and "仅渲染器有（枚举不接受，模型永远画不出来）：无" in f["detail"]
               for f in f_c)
    checks.append((ok_c, "夹具C 渲染器缺 case(map) ⇒ J10 红（仅 Rust 有）"))
    # parts 变了 ⇒ 先重生成契约，确保此刻 --check 的红只能来自 J10（不是契约过期）。
    open(path, "w", encoding="utf-8").write(serialize(build_contract(tmp)))
    checks.append((cmd_check(tmp) == 1, "夹具C 契约新鲜时 --check 仍 FAIL（J10 有牙）"))

    # ── 夹具D：枚举缺一个 type（map）⇒ J10 必红，且点名「仅渲染器有」──
    open(html_path, "w", encoding="utf-8").write(clean)
    open(js_path, "w", encoding="utf-8").write(openui_js)
    open(os.path.join(tmp, OPENUI_RS), "w", encoding="utf-8").write(
        openui_rs.replace("    Map { lat: f64, lng: f64, markers: Vec<Marker> },\n", "", 1))
    f_d = judge_openui_whitelist(tmp)
    ok_d = any(f["code"] == "openui_whitelist_drift"
               and "'map'" in f["detail"]
               and "仅渲染器有" in f["detail"]
               and "仅 Rust 有（渲染器缺 case，节点会被静默跳过不画）：无" in f["detail"]
               for f in f_d)
    checks.append((ok_d, "夹具D 枚举缺 type(map) ⇒ J10 红（仅渲染器有）"))
    # 恢复干净 parts 后重生成契约，确保 red 只来自 J10。
    open(path, "w", encoding="utf-8").write(serialize(build_contract(tmp)))
    checks.append((cmd_check(tmp) == 1, "夹具D 契约新鲜时 --check 仍 FAIL（J10 有牙）"))

    # ── 夹具E/F/G：出参契约（J11 错误形状 / J12 出参漂移）死/活两态 ──
    # 先把 J10 两侧恢复完整（否则 --check 的红会混进 J10 ⇒ 判据不纯）。
    open(os.path.join(tmp, OPENUI_RS), "w", encoding="utf-8").write(openui_rs)
    open(js_path, "w", encoding="utf-8").write(openui_js)
    open(html_path, "w", encoding="utf-8").write(clean)
    open(os.path.join(tmp, MAIN_RS), "w", encoding="utf-8").write(clean_rs)
    live = build_contract(tmp)
    open(path, "w", encoding="utf-8").write(serialize(live))
    # 活态：契约与代码一致 ⇒ J12 无 finding，--check 绿。
    ok_e = judge_output_drift(live, live) == []
    checks.append((ok_e, "夹具E 出参契约一致 ⇒ J12 绿（活态）"))
    checks.append((cmd_check(tmp) == 0, "夹具E 契约新鲜 ⇒ --check PASS（活态）"))
    ok_keys = sorted((live["outputs"].get("real_cmd3") or {}).get("keys") or []) == ["alpha", "beta"]
    checks.append((ok_keys,
                   f"夹具E 出参键集派生 = ['alpha','beta']（实际 "
                   f"{(live['outputs'].get('real_cmd3') or {}).get('keys')}）"))
    ok_err = (live["outputs"].get("real_cmd3") or {}).get("error") == "String"
    checks.append((ok_err, "夹具E 错误形状记为 String（活态）"))

    # 死态F：出参**少一个键**（beta）⇒ J12 必红，且点名少了哪个键。
    open(os.path.join(tmp, MAIN_RS), "w", encoding="utf-8").write(
        clean_rs.replace('{"alpha": 1, "beta": 2}', '{"alpha": 1}'))
    dead = build_contract(tmp)
    f_f = judge_output_drift(live, dead)
    ok_f = any(f["code"] == "ipc_output_drift" and "beta" in f["detail"] for f in f_f)
    checks.append((ok_f, "夹具F 出参少一个键(beta) ⇒ J12 红并点名 beta"))
    checks.append((cmd_check(tmp) == 1, "夹具F 出参变了 ⇒ --check FAIL（漂移门有牙）"))

    # 死态G：错误形状不是 String ⇒ J11 必红（错误形状统一这条硬约定）。
    open(os.path.join(tmp, MAIN_RS), "w", encoding="utf-8").write(
        clean_rs.replace("Result<serde_json::Value, String>", "Result<serde_json::Value, i32>"))
    g = build_contract(tmp)
    ok_g = any(f["code"] == "ipc_error_shape_not_unified" and "real_cmd3" in f["detail"]
               for f in g["findings"])
    checks.append((ok_g, "夹具G 错误形状非 String ⇒ J11 红（统一 Err(String)）"))

    # 还原：夹具跑完不留脏状态（夹具目录是 tmp，但契约文件要回到「与代码一致」）。
    open(os.path.join(tmp, MAIN_RS), "w", encoding="utf-8").write(clean_rs)
    open(path, "w", encoding="utf-8").write(serialize(build_contract(tmp)))

    # ── 夹具H/I：拼装顺序以 build-prototype.sh 为准（不是 sorted）+ 孤儿 part 判红 ──
    build = os.path.join(parts, "build-prototype.sh")
    orphan_part = os.path.join(parts, "00-login-script.html")
    open(orphan_part, "w", encoding="utf-8").write(
        "<script>document.getElementById('later-el');</script>\n")
    # 死态I：build 脚本没列它 ⇒ 孤儿判红，且点名文件（写了等于没写）。
    open(build, "w", encoding="utf-8").write(
        "#!/bin/sh\ncat 01-x.html 11-script-genui.html > ../prototype/index.html\n")
    parsed_i = parse_parts(tmp)
    ok_i = (
        parsed_i["orphans"] == ["00-login-script.html"]
        and any(f["code"] == "part_not_assembled" and "00-login-script.html" in f["detail"]
                for f in judge(parsed_i, parse_rust(tmp)))
    )
    checks.append((ok_i, "夹具I part 未被拼装 ⇒ J0b 红并点名（写了等于没写）"))
    # 活态H：把它加进 cat 段 ⇒ 顺序 = 脚本顺序，且**不等于** sorted()。
    open(build, "w", encoding="utf-8").write(
        "#!/bin/sh\ncat 01-x.html 00-login-script.html 11-script-genui.html > ../prototype/index.html\n")
    parsed_h = parse_parts(tmp)
    order = [p["file"] for p in parsed_h["parts"]]
    ok_h = (
        order == ["01-x.html", "00-login-script.html", "11-script-genui.html"]
        and order != sorted(order)
        and parsed_h["orphans"] == []
        and not parsed_h["order_error"]
    )
    checks.append((ok_h, "夹具H 拼装顺序取 build 脚本（sorted 会把 00 排到 01 前 ⇒ 树错位）"))
    # 死态J：脚本缺失 ⇒ 顺序不可判定，必红（⛔ 不静默退回 sorted）。
    os.remove(build)
    parsed_j = parse_parts(tmp)
    ok_j = bool(parsed_j["order_error"]) and any(
        f["code"] == "part_order_unknown" for f in judge(parsed_j, parse_rust(tmp)))
    checks.append((ok_j, "夹具J build 脚本缺失 ⇒ J0a 红（不静默 sorted）"))
    # 还原夹具状态。
    open(build, "w", encoding="utf-8").write(
        "#!/bin/sh\ncat 01-x.html 11-script-genui.html > ../prototype/index.html\n")
    os.remove(orphan_part)

    fails = [name for ok, name in checks if not ok]
    for ok, name in checks:
        print(f"[selftest] {'PASS' if ok else 'FAIL'} {name}")
    print(f"[selftest] {len(checks) - len(fails)}/{len(checks)} PASS；夹具目录 {tmp}")
    return 1 if fails else 0


def main() -> int:
    ap = argparse.ArgumentParser(description="desktop-ui UI 契约生成器 + 静态门")
    ap.add_argument("--update", action="store_true", help="重生成 desktop-ui/ui-contract.json")
    ap.add_argument("--check", action="store_true", help="漂移门：契约是否过期")
    ap.add_argument("--strict", action="store_true", help="blocking finding ⇒ rc=1")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证能失败")
    ap.add_argument("--root", default=REPO, help="仓库根（默认自动定位；selftest 用）")
    args = ap.parse_args()

    if args.selftest:
        return cmd_selftest()
    if args.check:
        rc = cmd_check(args.root)
        if args.strict:
            contract = build_contract(args.root)
            blocking = [f for f in contract["findings"] if f["blocking"]]
            if blocking:
                print(f"[check] FAIL：{len(blocking)} 条 blocking finding：")
                for f in blocking[:20]:
                    print(f"  {f['code']} {f['part']}:{f['line']} {f['detail']}")
                rc = 1
        return rc

    contract = build_contract(args.root)
    # J10 独立于契约 JSON：报告/--strict 里也可见，但 --update 不把它写进契约。
    drift = judge_openui_whitelist(args.root)
    for f in drift:
        print(f"[BLOCK] {f['code']} {f['part']}:{f['line']} {f['detail']}")
    print_report(contract)
    if args.update:
        path = os.path.join(args.root, CONTRACT_REL)
        open(path, "w", encoding="utf-8").write(serialize(contract))
        llms_text = "\n".join(contract.get("llms", {}).get("llms_lines") or []) + "\n"
        llms_path = os.path.join(args.root, LLMS_REL)
        open(llms_path, "w", encoding="utf-8").write(llms_text)
        print(f"[契约] 已写入 {CONTRACT_REL} + {LLMS_REL}")
    blocking = [f for f in contract["findings"] if f["blocking"]]
    if args.strict and (blocking or drift):
        print(f"[契约] --strict：{len(blocking)} 条 blocking + {len(drift)} 条 J10 drift ⇒ FAIL")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
