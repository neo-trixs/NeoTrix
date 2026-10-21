#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_changes_ui_gate — 「本轮文件」接线门（T0-3）

守三件事，缺一即红（**任一件坏掉都不会有界面异常**，只会静默失效）：

  1. **读口在**：Rust 侧 `changes_recent` / `change_detail` 两个命令存在且已注册
     （未注册 ⇒ 前端 invoke 静默失败 ⇒ 页面永远空）。
  2. **前端在用**：desktop-ui 的 parts 里确实调这两个命令（拼装产物里也有一致）。
  3. ⭐ **省略态诚实**：`content_omitted` 为真时，界面**必须**显示「内容已略去」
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

    # ③ 省略态诚实
    if 'content_omitted' not in parts_src:
        problems.append("前端没有读 content_omitted ⇒ 无从知道「没存」")
    else:
        if not any(m in parts_src for m in NOTICE_MARKERS):
            problems.append(
                "省略态没有提示文案（应含 %s 之一）⇒ 会静默渲染空 diff"
                % " / ".join(NOTICE_MARKERS))
    # 空 diff 渲染：省略分支里不得直接渲染 before/after
    for m in re.finditer(r"content_omitted", parts_src):
        seg = parts_src[m.start(): m.start() + 1200]
        if "before" in seg and "after" in seg and not any(x in seg for x in NOTICE_MARKERS):
            problems.append("省略态分支里出现了 before/after 渲染 ⇒ 可能渲染空 diff")
            break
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
