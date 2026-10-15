#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "playwright",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""逐视频页拦截 aweme/detail API，存 JSON（play直链+描述+作者）。"""
import json
import os
import sys
from playwright.sync_api import sync_playwright

def batch_failed(ok, attempted):
    """全军覆没判定（纯函数）：有任务且一个没成 ⇒ exit 1；其余（部分成/无任务）⇒ 0。"""
    return attempted > 0 and ok == 0


if "--selftest" in sys.argv[1:]:
    # L1 smoke（2026-10-15 全链路迁移补齐）：顶层 import 已执行到此
    # （重依赖缺失会在此行之前抛 ImportError），随后早退，不碰业务。
    # L2 语义：batch_failed 真值表（纯函数，全军覆没才非零）。
    assert batch_failed(0, 0) is False
    assert batch_failed(3, 5) is False
    assert batch_failed(0, 5) is True
    print("selftest ok: L1 smoke (import 通过）+ L2 batch_failed 真值表")
    import sys as _sys
    _sys.exit(0)

BASE = "datasets/douyin_woniu"
PROFILE = "datasets/douyin_80025557905/profile"
os.makedirs("%s/detail" % BASE, exist_ok=True)
vs = json.load(open("%s/videos.json" % BASE, encoding="utf-8"))
todo = [v for v in vs
        if not os.path.exists("%s/detail/%s.json" % (BASE, v["id"]))]
print("todo=", len(todo))
got = {}


def on_resp(resp):
    try:
        if "aweme/v1/web/aweme/detail" in resp.url:
            got["last"] = resp.json()
    except Exception:
        pass


with sync_playwright() as p:
    ctx = p.chromium.launch_persistent_context(
        PROFILE, channel="chrome", headless=True,
        args=["--disable-blink-features=AutomationControlled"])
    pg = ctx.pages[0] if ctx.pages else ctx.new_page()
    pg.on("response", on_resp)
    ok = 0
    for v in todo:
        got.clear()
        try:
            pg.goto(v["url"], wait_until="domcontentloaded", timeout=45000)
            pg.wait_for_timeout(4000)
            if "last" in got:
                with open("%s/detail/%s.json" % (BASE, v["id"]), "w",
                          encoding="utf-8") as fh:
                    json.dump(got["last"], fh, ensure_ascii=False)
                ok += 1
            else:
                print("NOAPI", v["id"])
        except Exception as e:
            print("FAIL", v["id"], str(e)[:60])
    print("saved-detail=", ok)
    ctx.close()
    if batch_failed(ok, len(todo)):
        print("FAIL: 全军覆没（%d 任务零成功）" % len(todo), file=sys.stderr)
        sys.exit(1)
