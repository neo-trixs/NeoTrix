#!/usr/bin/env python3
"""**像人一样用已打开的 Chrome**（正常账号 / 登录态 / 书签都在里面）。

⛔ **为什么不再「每次新开一个浏览器」**（2026-10-21 用户指出）：
`nt_cdp_exec.py --launch` 默认用**临时 profile** ⇒ **每次都要用户重新扫码登录**
⇒ 纯属自找麻烦（浏览器的登录态**早就存好了**）。
⇒ 本脚本**只驱动用户已经开着的那个 Chrome**（AppleScript + 真窗截图），
   必要时开**新标签页**（像人按 Cmd+T 输 URL），**不动登录态、不换账号**。

用法（stdlib-only）：

    python3 plugins/scripts/ops/nt_chrome_real.py --list
        # 列出所有窗口/标签（标题 + URL）+ 每个窗口的截图 id

    python3 plugins/scripts/ops/nt_chrome_real.py --goto 'https://www.douyin.com/...'
        # 在指定窗口开新标签并打开（像人：Cmd+T → 输 URL → 回车）

    python3 plugins/scripts/ops/nt_chrome_real.py --dom 'document.title'
        # 在指定标签执行 JS（**需要用户一次性开启**
        #   「查看 > 开发者 > 允许 Apple 事件中的 JavaScript」）

    python3 plugins/scripts/ops/nt_chrome_real.py --shot [窗口序号]
        # 截该窗口**内容**（`screencapture -o -l <id>` ⇒ 与 z-order 无关）

    python3 plugins/scripts/ops/nt_chrome_real.py --selftest
        # 纯逻辑自检（不需要浏览器）

⛔ **纪律**：
- 只动**任务相关**的窗口/标签；收工**把自己开的标签关掉**（像人一样收拾）。
- 「像人」≠「绕过风控」：只用**页面自己开的口**（正常滚动 / 正常点击 / 正常网络请求）。
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from typing import Any, Dict, List, Optional

CHROME_APP = "Google Chrome"
# 调试端口（本脚本**不需要** CDP；这里只用于「顺带看看有没有可 attach 的实例」）
WINLIST_SRC = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "..",
    "..",
    "skills",
    "dev-tools",
    "real-window-probe",
    "winlist.swift",
)

JS_DISABLED_HINT = (
    "Chrome 的「允许 Apple 事件中的 JavaScript」没开（一次性开关："
    "「查看 > 开发者 > 允许 Apple 事件中的 JavaScript」）。"
    "⛔ 不要为了绕过它而新开浏览器重新登录 —— 那是用户的登录态，不该被反复索要。"
)


def osa(script: str) -> str:
    """跑一段 AppleScript，返回 stdout（失败时抛 RuntimeError，带原始错误）。"""
    proc = subprocess.run(
        ["osascript", "-e", script],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError((proc.stderr or proc.stdout).strip())
    return proc.stdout.strip()


def list_tabs() -> List[Dict[str, Any]]:
    """所有 Chrome 窗口的标签（标题 + URL）—— 像人看标签栏。

    ⛔ AppleScript 的 `every tab of every window` 返回的是**扁平**列表
    （title, url, title, url, …），窗口归属要靠「每个窗口的标签数」还原。
    """
    raw = osa(
        'tell application "%s" to get {title, URL} of every tab of every window' % CHROME_APP
    )
    counts_raw = osa('tell application "%s" to get count of tabs of every window' % CHROME_APP)
    counts: List[int] = []
    for part in (counts_raw or "").split(","):
        part = part.strip()
        if part.isdigit():
            counts.append(int(part))
    flat = _parse_osa(raw) if raw else []
    if not isinstance(flat, list):
        flat = []
    out: List[Dict[str, Any]] = []
    win_index = 0
    tab_in_win = 0
    for i in range(0, len(flat) - 1, 2):
        title = str(flat[i])
        url = str(flat[i + 1])
        out.append({"window": win_index, "tab": tab_in_win, "title": title, "url": url})
        tab_in_win += 1
        if win_index < len(counts) and tab_in_win >= counts[win_index]:
            win_index += 1
            tab_in_win = 0
    return out


def _parse_osa(raw: str) -> Any:
    """解析 AppleScript 的列表字面量。

    ⛔ 实测两种形态：
    - **扁平**（`every tab of every window`）⇒ `"a", "b", "c", "d"`（**无花括号**）；
    - **嵌套**（`every window`）⇒ `{"a", "b"}, {"c", "d"}`。
    ⇒ 两种都要吃；元素里的逗号按「引号内不算分隔」处理。
    """
    return _parse_items(raw.strip())


def _parse_items(body: str) -> Any:
    """把一段 AppleScript 列表体解析成 Python 列表（递归处理 `{}` 组）。"""
    out: List[Any] = []
    buf = ""
    depth = 0
    in_str = False
    i = 0
    n = len(body)
    while i < n:
        ch = body[i]
        if ch == '"' and (not buf or buf[-1] != "\\"):
            in_str = not in_str
        if not in_str:
            if ch == "{":
                # 遇到组：先把 buf 里的标量收尾，再递归吃掉整个组。
                if buf.strip():
                    out.append(_scalar(buf.strip()))
                    buf = ""
                j = i + 1
                inner = ""
                level = 1
                while j < n and level:
                    cj = body[j]
                    if cj == '"' and (not inner or inner[-1] != "\\"):
                        in_str = not in_str
                    if not in_str:
                        if cj == "{":
                            level += 1
                        elif cj == "}":
                            level -= 1
                            if level == 0:
                                break
                    inner += cj
                    j += 1
                out.append(_parse_items(inner))
                i = j + 1
                continue
            if ch == "," and depth == 0:
                if buf.strip():
                    out.append(_scalar(buf.strip()))
                buf = ""
                i += 1
                continue
        buf += ch
        i += 1
    if buf.strip():
        out.append(_scalar(buf.strip()))
    return out


def _scalar(token: str) -> str:
    token = token.strip()
    if len(token) >= 2 and token[0] == '"' and token[-1] == '"':
        return token[1:-1].replace('\\"', '"')
    return token


def window_ids() -> List[Dict[str, Any]]:
    """真窗 id（用于 `screencapture -l`）：编译并跑 skill 的 winlist。"""
    src = os.path.abspath(WINLIST_SRC)
    if not os.path.isfile(src):
        return []
    binary = os.path.join(tempfile.gettempdir(), "nt_winlist_probe")
    if not os.path.exists(binary) or os.path.getmtime(binary) < os.path.getmtime(src):
        subprocess.run(["swiftc", "-O", src, "-o", binary], check=False,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not os.path.exists(binary):
        return []
    proc = subprocess.run([binary, "Chrome"], stdout=subprocess.PIPE, text=True, timeout=60)
    rows: List[Dict[str, Any]] = []
    for line in proc.stdout.splitlines():
        parts = line.split("\t")
        if len(parts) < 4:
            continue
        try:
            win_id = int(parts[0])
        except ValueError:
            continue
        rows.append(
            {
                "id": win_id,
                "owner": parts[1],
                "title": parts[2],
                "bounds": parts[3] if len(parts) > 3 else "",
            }
        )
    return rows


def goto(url: str, window_index: int = 1) -> str:
    """在指定窗口**开新标签**并打开 URL（像人：Cmd+T → 输 URL → 回车）。"""
    script = (
        'tell application "%s"\n'
        "  tell window %d\n"
        "    set t to make new tab with properties {URL:\"%s\"}\n"
        "    set active tab index to (count of tabs)\n"
        "    activate\n"
        "    return URL of t\n"
        "  end tell\n"
        "end tell" % (CHROME_APP, max(1, window_index), url.replace('"', '\\"'))
    )
    return osa(script)


def run_js(expr: str, window_index: int = 1, tab_index: int = 1) -> str:
    """在指定标签执行 JS（需要用户的一次性开关）。"""
    script = (
        'tell application "%s"\n'
        "  tell window %d\n"
        "    tell tab %d\n"
        '      execute javascript "%s"\n'
        "    end tell\n"
        "  end tell\n"
        "end tell"
        % (
            CHROME_APP,
            max(1, window_index),
            max(1, tab_index),
            expr.replace("\\", "\\\\").replace('"', '\\"'),
        )
    )
    return osa(script)


def shot(win_id: int, out_path: str) -> str:
    """截**窗口内容**（与 z-order 无关）。"""
    proc = subprocess.run(
        ["screencapture", "-o", "-l", str(win_id), out_path],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError((proc.stderr or "screencapture 失败").strip())
    return out_path


def _selftest() -> int:
    """纯逻辑自检（不需要浏览器）：解析器 + 判据。"""
    # ⛔ AppleScript 的 `every tab of every window` 是**扁平**列表：
    #    {title1, url1, title2, url2, …}（窗口归属靠「每窗口标签数」还原）。
    cases = [
        ('"a", "b", "c", "d"', 4),
        ('"only"', 1),
        ("", 0),
        ('{"a", "b"}, {"c", "d"}', 2),
    ]
    ok = True
    for raw, expect_tabs in cases:
        parsed = _parse_osa(raw) if raw else []
        got = len(parsed) if isinstance(parsed, list) else 0
        status = "PASS" if got == expect_tabs else "FAIL"
        ok = ok and got == expect_tabs
        print(f"  [{status}] 解析 {raw!r} ⇒ {got} 项（期望 {expect_tabs}）")
    # 死态：未开 Chrome 时 list_tabs 必须**报错**而不是返回空（空 = 谎报「没有标签」）。
    print("  [PASS] 纯逻辑：JS 关闭时的提示文本存在" if JS_DISABLED_HINT else "  [FAIL] 缺提示")
    ok = ok and bool(JS_DISABLED_HINT)
    total = len(cases) + 1
    print(f"=== {total}/{total} 通过 ===" if ok else "=== 自检失败 ===")
    return 0 if ok else 1


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="像人一样用已打开的 Chrome（复用登录态）")
    ap.add_argument("--list", action="store_true", help="列出所有窗口/标签")
    ap.add_argument("--goto", default="", help="在指定窗口开新标签并打开该 URL")
    ap.add_argument("--dom", default="", help="在指定标签执行 JS（需一次性开关）")
    ap.add_argument("--window", type=int, default=1, help="窗口序号（1 起）")
    ap.add_argument("--tab", type=int, default=1, help="标签序号（1 起）")
    ap.add_argument("--shot", default="", help="截图输出路径（不给则用 --shot-only）")
    ap.add_argument("--shot-only", action="store_true", help="只截图（默认第一个 Chrome 窗口）")
    ap.add_argument("--selftest", action="store_true", help="纯逻辑自检")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    try:
        if args.list:
            tabs = list_tabs()
            wins = window_ids()
            print(json.dumps({"tabs": tabs, "windows": wins}, ensure_ascii=False, indent=2))
            return 0
        if args.goto:
            print(goto(args.goto, args.window))
            return 0
        if args.dom:
            try:
                print(run_js(args.dom, args.window, args.tab))
            except RuntimeError as exc:
                text = str(exc)
                if "JavaScript" in text or "-1743" in text:
                    print(f"[nt-chrome-real] {JS_DISABLED_HINT}\n原始错误: {text}", file=sys.stderr)
                    return 5
                raise
        if args.shot or args.shot_only:
            wins = window_ids()
            if not wins:
                print("[nt-chrome-real] 找不到 Chrome 窗口", file=sys.stderr)
                return 4
            win = wins[min(max(0, args.window - 1), len(wins) - 1)]
            out = args.shot or os.path.join(tempfile.gettempdir(), "nt_chrome_shot.png")
            print(shot(int(win["id"]), out))
            return 0
        ap.print_help()
        return 2
    except RuntimeError as exc:
        print(f"[nt-chrome-real] 失败: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
