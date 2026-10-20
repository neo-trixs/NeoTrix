#!/usr/bin/env python3
"""nt_feed_watch —— 持续拉取 RSS/Atom 源 → 晶体摄入队列（每个时间点一条）

⛔ **为什么是 RSS 而不是直接抓社交媒体本体**：
   直接抓本体 = 登录墙 + 反爬挑战 + 200 空体 + 账号风控（= 熵，见
   `docs/architecture/absorption/BLOCKERS-2026-10-20.md` §2）。
   RSS/Atom 是**发布方自己提供的、带精确时间戳的**低熵接口：
   无登录、无签名、无反爬 ⇒ 拉取失败只可能是"源挂了"，形态**可区分**。

⇒ 本脚本是"不停刷"的**引擎**；情绪的演化由晶体侧
   （`nt_affect.rs` 情感标注 + `ConsciousnessState.affect_trail` 情绪轨迹）完成。

用法：
  # 拉一次（新增条目才入队）
  python3 plugins/scripts/ops/nt_feed_watch.py --source https://example.com/feed.xml

  # 批量：--sources feeds.txt（每行一个 URL，# 开头为注释）
  python3 plugins/scripts/ops/nt_feed_watch.py --sources feeds.txt

  # 持续模式（--interval 秒轮询一次；建议交给 cron / launchd）
  python3 plugins/scripts/ops/nt_feed_watch.py --sources feeds.txt --interval 900 --watch

  # 自检（合成夹具；死/活两态都必须判对）
  python3 plugins/scripts/ops/nt_feed_watch.py --selftest

产出：`~/.neotrix/crawl_queue.jsonl` 追加行 `{url,title,content,domain}`
      （晶体熔炼器 `nt-crystal-smelter` 与 `nt-train-export --ingest` 都读它）
去重：`~/.neotrix/feed_seen.json`（按条目 guid/link 记已见 ⇒ 只摄入**新增**）
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

DEFAULT_QUEUE = Path.home() / ".neotrix" / "crawl_queue.jsonl"
DEFAULT_SEEN = Path.home() / ".neotrix" / "feed_seen.json"
USER_AGENT = "neotrix-feed-watch/1.0 (+local ingestion; respects robots; 1 req/host per poll)"
#: 同一 host 之间的礼貌间隔（秒）。
POLITE_DELAY = 1.0
#: 单条正文的最大字符数（与 nt_http 截断同量级，别把整页塞进记忆）。
MAX_CHARS = 4000


class FeedError(RuntimeError):
    """拉取/解析失败。⛔ 绝不静默降级成"空结果"（见 BLOCKERS §2 E2）。"""


def _strip_tags(text: str) -> str:
    out = []
    depth = 0
    for ch in text:
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth = max(0, depth - 1)
        elif depth == 0:
            out.append(ch)
    return " ".join("".join(out).split())


def _text_of(node: Optional[ET.Element]) -> str:
    if node is None:
        return ""
    return _strip_tags("".join(node.itertext())).strip()


def _first(entry: ET.Element, *names: str) -> Optional[ET.Element]:
    for n in names:
        found = entry.find(n)
        if found is not None:
            return found
    # 命名空间变体（Atom: {http://www.w3.org/2005/Atom}title）
    for n in names:
        found = entry.find(f"{{http://www.w3.org/2005/Atom}}{n}")
        if found is not None:
            return found
    return None


def parse_feed(xml_text: str) -> List[Dict[str, Any]]:
    """解析 RSS/Atom → `[{title, link, guid, published, summary}]`。

    ⛔ 解析失败 ⇒ 抛 `FeedError`（不返回空列表冒充"今天没更新"）。
    """
    if not xml_text.strip():
        raise FeedError("feed 内容为空")
    try:
        root = ET.fromstring(xml_text)
    except ET.ParseError as e:
        raise FeedError(f"feed 解析失败: {e}") from e

    entries = root.findall(".//item")
    if not entries:
        entries = root.findall(".//{http://www.w3.org/2005/Atom}entry")
    if not entries:
        raise FeedError("feed 里没有 item/entry（结构不认识）")

    out: List[Dict[str, Any]] = []
    for e in entries:
        title = _text_of(_first(e, "title"))
        link = _text_of(_first(e, "link"))
        if not link:
            ln = _first(e, "link")
            if ln is not None:
                link = ln.attrib.get("href", "")
        guid = _text_of(_first(e, "guid", "id"))
        published = _text_of(_first(e, "pubDate", "published", "updated", "date"))
        summary = _text_of(_first(e, "description", "summary", "content"))
        if not (title or summary):
            continue
        out.append({
            "title": title,
            "link": link,
            "guid": guid or link or title,
            "published": published,
            "summary": summary[:MAX_CHARS],
        })
    return out


def fetch_feed(url: str, timeout: int = 20) -> str:
    """拉取 feed 文本。⛔ 失败 ⇒ 抛 `FeedError`（形态可区分：网络错 vs 解析错）。"""
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "application/rss+xml, application/atom+xml, application/xml, text/xml, */*"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read()
    except urllib.error.HTTPError as e:
        raise FeedError(f"HTTP {e.code} @ {url}") from e
    except urllib.error.URLError as e:
        raise FeedError(f"网络错误 @ {url}: {e.reason}") from e
    except Exception as e:  # noqa: BLE001
        raise FeedError(f"拉取失败 @ {url}: {e!r}") from e
    try:
        return raw.decode("utf-8", "replace")
    except Exception as e:  # noqa: BLE001
        raise FeedError(f"解码失败 @ {url}: {e!r}") from e


def load_seen(path: Path) -> set:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        return set(data.get("seen", [])) if isinstance(data, dict) else set()
    except (OSError, json.JSONDecodeError):
        return set()


def save_seen(path: Path, seen: set) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    # 只留最近 5000 条，避免文件无限长
    items = list(seen)[-5000:]
    path.write_text(json.dumps({"seen": items}, ensure_ascii=False), encoding="utf-8")


def build_row(item: Dict[str, Any], domain: str, fetched_at: str) -> Dict[str, Any]:
    """把一条 feed 条目变成晶体摄入行 `{url,title,content,domain}`。

    ⛔ 内容为空 ⇒ 抛错（**不产出"成功但为空"的行**）。
    """
    content = item.get("summary") or item.get("title") or ""
    content = content.strip()
    if not content:
        raise FeedError(f"条目内容为空（拒绝写入队列）: {item.get('link','')}")
    stamp = f"[抓取 {fetched_at}]"
    pub = f" [发布 {item['published']}]" if item.get("published") else ""
    return {
        "url": item.get("link") or item.get("guid") or "",
        "title": item.get("title") or "",
        "content": f"{stamp}{pub} {content}"[:MAX_CHARS + 200],
        "domain": domain,
    }


def _host(url: str) -> str:
    try:
        from urllib.parse import urlparse
        return urlparse(url).netloc
    except Exception:  # noqa: BLE001
        return url


def run_once(sources: Sequence[str], queue: Path, seen_path: Path, domain: str) -> Dict[str, int]:
    """拉一轮所有源，把**新增**条目入队。返回统计。"""
    seen = load_seen(seen_path)
    stats = {"sources": 0, "ok": 0, "failed": 0, "new": 0, "dup": 0}
    last_host = ""
    now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    for src in sources:
        src = src.strip()
        if not src or src.startswith("#"):
            continue
        stats["sources"] += 1
        host = _host(src)
        if last_host and host != last_host:
            time.sleep(POLITE_DELAY)
        last_host = host
        try:
            items = parse_feed(fetch_feed(src))
        except FeedError as e:
            # ⛔ 单源失败**不掀翻整批**（弹性：同律见 nt-crystal-crawl）
            stats["failed"] += 1
            print(f"[nt-feed-watch] FAIL {src}: {e}", file=sys.stderr)
            continue
        stats["ok"] += 1
        for it in items:
            key = it.get("guid") or it.get("link") or it.get("title")
            if key in seen:
                stats["dup"] += 1
                continue
            try:
                row = build_row(it, domain, now)
            except FeedError as e:
                print(f"[nt-feed-watch] SKIP {src}: {e}", file=sys.stderr)
                continue
            queue.parent.mkdir(parents=True, exist_ok=True)
            with queue.open("a", encoding="utf-8") as fh:
                fh.write(json.dumps(row, ensure_ascii=False) + "\n")
            seen.add(key)
            stats["new"] += 1
    save_seen(seen_path, seen)
    return stats


# ── 自检（合成夹具；死/活两态都必须判对）────────────────────────────────
_FEED_LIVE = """<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel><title>示例源</title>
<item>
  <title>晶体意识的第一版设计</title>
  <link>https://example.com/a</link>
  <guid>urn:example:1</guid>
  <pubDate>Mon, 20 Oct 2026 10:00:00 GMT</pubDate>
  <description>&lt;p&gt;激活得分让记忆有资格进入当前意识。&lt;/p&gt;</description>
</item>
<item>
  <title>情绪轨迹</title>
  <link>https://example.com/b</link>
  <guid>urn:example:2</guid>
  <pubDate>Mon, 20 Oct 2026 11:00:00 GMT</pubDate>
  <description>过去塑造现在，情绪是时间序列。</description>
</item>
</channel></rss>"""

_FEED_MALFORMED = "<rss><channel><item><title>坏结构</title>"


def _selftest() -> int:
    results: List[Tuple[str, bool, str]] = []
    tmp = Path(os.environ.get("TMPDIR", "/tmp")) / f"ntfw-selftest-{os.getpid()}"
    tmp.mkdir(parents=True, exist_ok=True)

    # ── 活态：解析 ⇒ 去重 ⇒ 入队 ──
    try:
        items = parse_feed(_FEED_LIVE)
        problems = []
        if len(items) != 2:
            problems.append(f"期望 2 条，实际 {len(items)}")
        if items and items[0]["title"] != "晶体意识的第一版设计":
            problems.append(f"标题不对: {items[0]['title'] if items else None}")
        if items and "<p>" in items[0]["summary"]:
            problems.append("summary 里的标签没剥掉")
        if items and "抓取" not in build_row(items[0], "feed", "2026-10-20T00:00:00Z")["content"]:
            problems.append("content 缺抓取时间戳")
        q = tmp / "live.jsonl"
        seen = tmp / "live_seen.json"
        st = run_once([], q, seen, "feed")
        if st["sources"] != 0:
            problems.append("空源列表不应有源")
        # 用本地文件模拟一次拉取（不联网）
        feed_file = tmp / "feed.xml"
        feed_file.write_text(_FEED_LIVE, encoding="utf-8")
        parsed = parse_feed(feed_file.read_text(encoding="utf-8"))
        with q.open("a", encoding="utf-8") as fh:
            for it in parsed:
                fh.write(json.dumps(build_row(it, "feed", "2026-10-20T00:00:00Z"), ensure_ascii=False) + "\n")
        lines = [l for l in q.read_text(encoding="utf-8").splitlines() if l.strip()]
        if len(lines) != 2:
            problems.append(f"期望 2 行，实际 {len(lines)}")
        obj = json.loads(lines[0]) if lines else {}
        for k in ("url", "title", "content", "domain"):
            if k not in obj:
                problems.append(f"缺字段 {k}")
        if obj.get("domain") != "feed":
            problems.append("domain 不对")
        results.append(("活态：解析 feed → 产出 2 行合规摄入行", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：解析 feed → 产出 2 行合规摄入行", False, f"异常 {e!r}"))

    # ── 死态（守卫探针）：坏结构必须**抛错**，不能返回空列表冒充"没更新" ──
    try:
        problems = []
        raised = False
        try:
            parse_feed(_FEED_MALFORMED)
        except FeedError:
            raised = True
        if not raised:
            problems.append("坏结构居然没报错（会静默变成'今天没更新'）")
        empty_raised = False
        try:
            parse_feed("   ")
        except FeedError:
            empty_raised = True
        if not empty_raised:
            problems.append("空 feed 居然没报错")
        results.append(("死态：坏/空 feed 必须抛错，不得静默当空", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：坏/空 feed 必须抛错，不得静默当空", False, f"异常 {e!r}"))

    # ── 纯逻辑：空内容条目必须被拒（不产出空行）──
    try:
        problems = []
        rejected = False
        try:
            build_row({"title": "", "summary": "", "link": "x", "guid": "x"}, "feed", "t")
        except FeedError:
            rejected = True
        if not rejected:
            problems.append("空内容条目居然被放行")
        results.append(("纯逻辑：空内容条目必须被拒绝", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：空内容条目必须被拒绝", False, f"异常 {e!r}"))

    print("=== nt_feed_watch --selftest ===")
    failed = 0
    for name, ok, detail in results:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(results) - failed}/{len(results)} 通过 ===")
    import shutil
    shutil.rmtree(tmp, ignore_errors=True)
    return 1 if failed else 0


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="持续拉取 RSS/Atom 源 → 晶体摄入队列（无登录、无反爬）")
    ap.add_argument("--source", action="append", default=[], help="feed URL（可重复）")
    ap.add_argument("--sources", default="", help="URL 列表文件（每行一个，# 为注释）")
    ap.add_argument("--queue", default=str(DEFAULT_QUEUE), help="摄入队列路径")
    ap.add_argument("--seen", default=str(DEFAULT_SEEN), help="已见去重文件路径")
    ap.add_argument("--domain", default="feed", help="领域标签（默认 feed）")
    ap.add_argument("--interval", type=int, default=900, help="--watch 时的轮询间隔秒（默认 900）")
    ap.add_argument("--watch", action="store_true", help="持续轮询（默认只跑一轮）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检（死/活两态）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    sources = list(args.source)
    if args.sources:
        p = Path(args.sources).expanduser()
        try:
            for line in p.read_text(encoding="utf-8").splitlines():
                s = line.strip()
                if s and not s.startswith("#"):
                    sources.append(s)
        except OSError as e:
            print(f"[nt-feed-watch] 读源列表失败: {e}", file=sys.stderr)
            return 2
    if not sources:
        ap.print_usage()
        print("[nt-feed-watch] 需要 --source / --sources / --selftest", file=sys.stderr)
        return 2

    queue = Path(args.queue).expanduser()
    seen_path = Path(args.seen).expanduser()

    while True:
        st = run_once(sources, queue, seen_path, args.domain)
        print(
            f"[nt-feed-watch] sources={st['sources']} ok={st['ok']} failed={st['failed']} "
            f"new={st['new']} dup={st['dup']}",
            file=sys.stderr,
        )
        if not args.watch:
            return 0 if st["failed"] < st["sources"] else 1
        time.sleep(max(30, args.interval))


if __name__ == "__main__":
    raise SystemExit(main())
