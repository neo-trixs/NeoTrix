#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "playwright",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""豆包扫码登录：可见浏览器 + 持久 profile，轮询登录态。"""
import sys
import time
from playwright.sync_api import sync_playwright


def body_logged_in(body):
    """正文登录态判定（纯函数，提纯自行内联条件，一字未改语义）。"""
    head = body[:200]
    # 登录后右上角“登录”消失，出现头像/会员入口
    return "登录" not in head and ("会员" in body or "头像" in body or "我的" in body)


if "--selftest" in sys.argv[1:]:
    # L1 smoke（2026-10-15 全链路迁移补齐）：顶层 import 已执行到此
    # （重依赖缺失会在此行之前抛 ImportError），随后早退，不碰业务。
    # L2 语义：body_logged_in 真值表。
    assert body_logged_in("会员 我的 头像") is True
    assert body_logged_in("扫码登录豆包") is False
    assert body_logged_in("开始对话") is False
    print("selftest ok: L1 smoke (import 通过）+ L2 body_logged_in 真值表")
    import sys as _sys
    _sys.exit(0)

PROFILE = "datasets/doubao/profile"
TIMEOUT = int(sys.argv[1]) if len(sys.argv) > 1 else 300

with sync_playwright() as p:
    ctx = p.chromium.launch_persistent_context(
        PROFILE, channel="chrome", headless=False,
        args=["--disable-blink-features=AutomationControlled"],
        user_agent="Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
                   "AppleWebKit/537.36 (KHTML, like Gecko) "
                   "Chrome/126.0.0.0 Safari/537.36",
        viewport={"width": 1400, "height": 900})
    pg = ctx.pages[0] if ctx.pages else ctx.new_page()
    pg.goto("https://www.doubao.com/chat/",
            wait_until="domcontentloaded", timeout=60000)
    print("请扫码登录豆包（等待%d秒）…" % TIMEOUT)
    t0 = time.time()
    ok = False
    while time.time() - t0 < TIMEOUT:
        try:
            body = pg.evaluate("document.body.innerText.slice(0,200)")
            if body_logged_in(body):
                ok = True
                break
        except Exception:
            pass
        time.sleep(5)
    print("LOGIN-OK" if ok else "LOGIN-TIMEOUT")
    if not ok:
        # 超时即失败——此前恒 exit 0。
        sys.exit(1)
    ctx.close()
