#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "playwright",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""豆包视频总结批量采集（免登录 DOM 驱动，单会话复用）。"""
import json
import os
import sys
import time
from playwright.sync_api import sync_playwright


def batch_failed(ok, attempted):
    """全军覆没判定（纯函数）：有任务且一个没成 ⇒ exit 1；其余（部分成/无任务）⇒ 0。"""
    return attempted > 0 and ok == 0


if "--selftest" in sys.argv[1:]:
    # L1 smoke（2026-10-15 全链路迁移补齐）：顶层 import 已执行到此
    # （重依赖缺失会在此行之前抛 ImportError），随后早退，不碰业务。
    # L2 语义：batch_failed 真值表。
    assert batch_failed(0, 0) is False
    assert batch_failed(2, 5) is False
    assert batch_failed(0, 5) is True
    print("selftest ok: L1 smoke (import 通过）+ L2 batch_failed 真值表")
    import sys as _sys
    _sys.exit(0)

BASE = "datasets/douyin_woniu"
OUT = "%s/doubao_summaries.jsonl" % BASE
vs = json.load(open("%s/videos.json" % BASE, encoding="utf-8"))
done = set()
if os.path.exists(OUT):
    for ln in open(OUT, encoding="utf-8"):
        if ln.strip():
            done.add(json.loads(ln).get("id"))
todo = [v for v in vs if v["id"] not in done]
print("todo=", len(todo), flush=True)
n = 0
with sync_playwright() as p:
    b = p.chromium.launch(channel="chrome", headless=True)
    pg = b.new_page(
        user_agent="Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
                   "AppleWebKit/537.36 (KHTML, like Gecko) "
                   "Chrome/126.0.0.0 Safari/537.36")
    pg.goto("https://www.doubao.com/chat/", wait_until="domcontentloaded",
            timeout=60000)
    pg.wait_for_timeout(5000)
    with open(OUT, "a", encoding="utf-8") as fh:
        for v in todo:
            try:
                box = pg.locator('textarea, [contenteditable="true"]').first
                box.fill("请总结这个视频的内容：%s" % v["url"])
                pg.wait_for_timeout(800)
                pg.keyboard.press("Enter")
                pg.wait_for_timeout(24000)
                t = pg.evaluate("document.body.innerText")
                i = t.find("该视频")
                summary = t[i:i + 1200] if i >= 0 else ""
                if "登录" in t[-200:] and not summary:
                    print("LOGIN-WALL-HIT", v["id"], flush=True)
                    break
                fh.write(json.dumps({"id": v["id"], "title": v.get("title", ""),
                                     "summary": summary}, ensure_ascii=False) + "\n")
                fh.flush()
                n += 1
                print("ok %d/%d %s len=%d" % (n, len(todo), v["id"], len(summary)),
                      flush=True)
                pg.wait_for_timeout(2000)
            except Exception as e:
                print("FAIL", v["id"], str(e)[:80], flush=True)
    print("done new=", n)
    if batch_failed(n, len(todo)):
        # 全军覆没（含登录墙提前 break 且零产出）即失败——此前恒 exit 0。
        print("FAIL: 全军覆没（%d 任务零成功）" % len(todo), file=sys.stderr)
        sys.exit(1)
    b.close()
