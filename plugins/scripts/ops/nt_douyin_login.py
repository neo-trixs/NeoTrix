#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "playwright",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""扫码登录：可见浏览器 + 持久 profile，轮询登录态。"""
import sys
import time
from playwright.sync_api import sync_playwright


def login_ok(cookies, body):
    """登录态判定（纯函数，提纯自行内联条件，一字未改语义）。"""
    return "sessionid" in cookies and "登录后免费" not in body


if "--selftest" in sys.argv[1:]:
    # L1 smoke（2026-10-15 全链路迁移补齐）：顶层 import 已执行到此
    # （重依赖缺失会在此行之前抛 ImportError），随后早退，不碰业务。
    # L2 语义：login_ok 真值表。
    assert login_ok({"sessionid", "a"}, "个人主页") is True
    assert login_ok(set(), "个人主页") is False
    assert login_ok({"sessionid"}, "登录后免费畅享高清") is False
    print("selftest ok: L1 smoke (import 通过）+ L2 login_ok 真值表")
    import sys as _sys
    _sys.exit(0)

UID = sys.argv[1] if len(sys.argv) > 1 else "80025557905"
PROFILE = "datasets/douyin_%s/profile" % UID
TIMEOUT = int(sys.argv[2]) if len(sys.argv) > 2 else 300

with sync_playwright() as p:
    ctx = p.chromium.launch_persistent_context(
        PROFILE, channel="chrome", headless=False,
        args=["--disable-blink-features=AutomationControlled"],
        user_agent="Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
                   "AppleWebKit/537.36 (KHTML, like Gecko) "
                   "Chrome/126.0.0.0 Safari/537.36",
        viewport={"width": 1400, "height": 900})
    pg = ctx.pages[0] if ctx.pages else ctx.new_page()
    pg.goto("https://www.douyin.com/user/%s" % UID,
            wait_until="domcontentloaded", timeout=60000)
    print("请用抖音APP扫码登录（等待%d秒）…" % TIMEOUT)
    t0 = time.time()
    ok = False
    while time.time() - t0 < TIMEOUT:
        try:
            cookies = {c["name"] for c in ctx.cookies()}
            body = pg.evaluate("document.body.innerText.slice(0,300)")
            if login_ok(cookies, body):
                ok = True
                break
        except Exception:
            pass
        time.sleep(5)
    print("LOGIN-OK" if ok else "LOGIN-TIMEOUT")
    if not ok:
        # 超时即失败——此前恒 exit 0，扫码没登上也一路绿灯。
        sys.exit(1)
    try:
        pg.screenshot(path="datasets/douyin_%s/login.png" % UID)
    except Exception:
        pass
    ctx.close()
