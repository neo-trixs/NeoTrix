#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_changes_ui_gate — 「本轮文件」接线门（T0-3）

守三件事，缺一即红（**任一件坏掉都不会有界面异常**，只会静默失效）：

  1. **读口在**：Rust 侧 `changes_recent` / `change_detail` 两个命令存在且已注册
     （未注册 ⇒ 前端 invoke 静默失败 ⇒ 页面永远空）。
  2. **前端在用**：desktop-ui 的 parts 里确实调这两个命令（拼装产物里也有一致）。
  3. **省略态诚实**：`content_omitted` 为真时，界面**必须**显示「内容已略去」
     提示，且**不得**渲染空 diff —— 渲染空 diff 等于把「没存」说成「没变化」
     （这是「说谎承诺」族的界面版）。

判据纪律（R-SCAN-1）：本门只报**可复现的字节事实**，不推测意图。
退出码：0 = PASS，1 = FAIL，2 = BLOCKED（缺前置，无法判定 ⇒ 不放行也不误判）。
"""
from __future__ import annotations

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
MAIN_RS = os.path.join(REPO, "desktop-ui", "src", "main.rs")
PARTS = os.path.join(REPO, "desktop-ui", "parts")
PROTO = os.path.join(REPO, "desktop-ui", "prototype", "index.html")

# 省略态必须说的那句话（判据：界面里出现**其中之一**且**不**同时渲染空 diff）
NOTICE_MARKERS = ("内容已略去", "整笔不存内容", "超过 256 KiB")

# 省略分支的**条件**（`if (...content_omitted...) {`）
# 判据必须落到**分支块**上，而不是「文件里有没有这些字符串」。
# 旧口径是文件级字符串查找 ⇒ 把条件改成 `if (false)` 后提示文案仍在文件里
# ⇒ 门照样绿 ⇒ **报 PASS 却抓不到完成定义 ③ 点名的那个变异**（2026-10-21 实测复现）。
OMISSION_RE = re.compile(r"if\s*\(([^)]*content_omitted[^)]*)\)\s*\{")


def _extract_block(src, open_idx):
    """从 `{` 开始按**花括号配平**取出整个块（找不到配平则返回空串）。"""
    depth = 0
    i = open_idx
    while i < len(src):
        if src[i] == "{":
            depth += 1
        elif src[i] == "}":
            depth -= 1
            if depth == 0:
                return src[open_idx:i + 1]
        i += 1
    return ""


def _read(path):
    try:
        with open(path, encoding="utf-8") as fh:
            return fh.read()
    except OSError:
        return None


def check():
    """返回 [(问题描述)]；空列表 = PASS。"""
    problems = []
    main_rs = _read(MAIN_RS)
    if main_rs is None:
        return ["缺 desktop-ui/src/main.rs（无法判定）"]

    # ① 读口在：命令定义 + 注册
    for cmd in ("changes_recent", "change_detail"):
        if not re.search(r"fn\s+" + cmd + r"\s*\(", main_rs):
            problems.append("Rust 侧缺命令定义：" + cmd)
        if not re.search(r"^\s*" + cmd + r",", main_rs, re.M):
            problems.append("命令未注册进 invoke_handler：" + cmd)

    # ② 前端在用（parts 拼装源 + 产物）
    parts_src = ""
    if os.path.isdir(PARTS):
        for fn in sorted(os.listdir(PARTS)):
            if fn.endswith(".html"):
                parts_src += _read(os.path.join(PARTS, fn)) or ""
    else:
        problems.append("缺 desktop-ui/parts 目录")
    proto = _read(PROTO) or ""
    for cmd in ("changes_recent", "change_detail"):
        if 'invoke("%s"' % cmd not in parts_src:
            problems.append("前端未调用：" + cmd)
        if 'invoke("%s"' % cmd not in proto:
            problems.append("拼装产物里没有调用：" + cmd + "（parts 与产物漂移？）")

    # ③ 省略态诚实（**分支级**判定：条件 / 提示文案 / 不渲染 diff 必须同属一块）
    branches = list(OMISSION_RE.finditer(parts_src))
    if not branches:
        problems.append("前端没有按 content_omitted 分支 ⇒ 无从知道「没存」"
                        "（哪怕提示文案还在文件里，也说明分支条件被改掉了）")
    else:
        ok = False
        for m in branches:
            blk = _extract_block(parts_src, m.end() - 1)
            if not blk:
                continue
            has_notice = any(x in blk for x in NOTICE_MARKERS)
            renders_diff = ("before" in blk and "after" in blk)
            if has_notice and not renders_diff:
                ok = True
                break
        if not ok:
            problems.append(
                "省略态分支里要么没有提示文案（应含 %s 之一），要么仍在渲染 before/after"
                " ⇒ 可能渲染空 diff（把「没存」说成「没变化」）"
                % " / ".join(NOTICE_MARKERS))
    return problems


def selftest():
    """合成夹具：死态（坏接线）判红 / 活态（好接线）判绿。"""
    import tempfile
    fails = []

    def expect(name, cond):
        if not cond:
            fails.append(name)

    with tempfile.TemporaryDirectory() as td:
        rs = os.path.join(td, "main.rs")
        parts = os.path.join(td, "parts")
        os.makedirs(parts)
        with open(rs, "w") as fh:
            fh.write("fn changes_recent() {}\nfn change_detail() {}\n"
                     "tauri::generate_handler![\n  changes_recent,\n  change_detail,\n]\n")
        with open(os.path.join(parts, "a.html"), "w") as fh:
            fh.write('x = await invoke("changes_recent", {}); y = await invoke("change_detail", {});'
                     " if (d.content_omitted) { box.append(内容已略去); }")
        # 活态：完整接线 + 省略态提示 ⇒ 判绿
        globals()["MAIN_RS"] = rs
        globals()["PARTS"] = parts
        globals()["PROTO"] = os.path.join(parts, "a.html")
        expect("活态判绿", not check())
        # 死态：省略态没有提示文案 ⇒ 判红
        with open(os.path.join(parts, "a.html"), "w") as fh:
            fh.write('x = await invoke("changes_recent", {}); y = await invoke("change_detail", {});'
                     " if (d.content_omitted) { box.append(pre(d.before, d.after)); }")
        expect("死态判红", bool(check()))
        # 死态【完成定义 ③ 点名的变异】：分支条件被改成 `if (false)`，
        #   提示文案**仍留在文件里** ⇒ 旧口径（文件级字符串查找）会误判为绿
        #   ⇒ 新口径必须按**分支块**判定 ⇒ 判红
        with open(os.path.join(parts, "a.html"), "w") as fh:
            fh.write('x = await invoke("changes_recent", {}); y = await invoke("change_detail", {});'
                     " if (false) { box.append(内容已略去); }")
        expect("分支条件被改掉 ⇒ 判红", bool(check()))
        # 死态：分支里同时有提示文案**和** before/after 渲染 ⇒ 判红
        with open(os.path.join(parts, "a.html"), "w") as fh:
            fh.write('x = await invoke("changes_recent", {}); y = await invoke("change_detail", {});'
                     " if (d.content_omitted) { box.append(内容已略去); box.append(d.before, d.after); }")
        expect("省略分支仍渲染 diff ⇒ 判红", bool(check()))
        # 死态：命令没注册 ⇒ 判红
        globals()["MAIN_RS"] = rs
        with open(rs, "w") as fh:
            fh.write("fn changes_recent() {}\n"
                     "tauri::generate_handler![\n  changes_recent,\n]\n")
        with open(os.path.join(parts, "a.html"), "w") as fh:
            fh.write('x = await invoke("changes_recent", {}); y = await invoke("change_detail", {});'
                     " 内容已略去")
        expect("未注册判红", any("未注册" in p for p in check()))

    if fails:
        print("selftest FAIL: %s" % ", ".join(fails))
        return 1
    print("selftest ok: nt_changes_ui_gate")
    return 0


def main():
    if "--selftest" in sys.argv or "--self-test" in sys.argv:
        return selftest()
    problems = check()
    if problems:
        print("[changes-ui] FAIL —— 「本轮文件」接线有缺口：")
        for p in problems:
            print("  - %s" % p)
        return 1
    print("[changes-ui] PASS —— 读口在、前端在用、省略态诚实")
    return 0


if __name__ == "__main__":
    sys.exit(main())
