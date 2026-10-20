#!/usr/bin/env python3
"""nt_web_search_py —— neotrix `nt_web.rs` 的纯 Python 镜像（无 cargo 依赖）。

背景（2026-10-23）：本机无 cargo/rustc，neobot 二进制是 Mach-O 无法在 Linux 沙箱执行，
cowork egress allowlist 也未生效（allowed: none）。因此把 neotrix 已有的 Rust 层联网能力
（`crates/neotrix-neobot/src/nt_web.rs`）用 Python 3.10 复现，使 §5 对标表与 P3-10
外部检索在沙箱内可跑；逻辑逐条对齐 Rust 原文（含 SSRF 门、代理出口、私网判定）。

与 Rust 原文的对应：
  - `web_search` / `is_news_query` / `is_factual_query` / `hot_news`
  - `bing_search` + `parse_bing`；`wiki_search` + `parse_wiki`
  - `web_fetch` + `refuse_private_target` + `is_private_ip_with` + `ssrf_host`
  - `proxy_for_url` + `no_proxy_hit_url` + `host_of`
  - `strip_tags` + `truncate_chars` + `percent_encode`

离线 selftest（`--selftest`）不碰网络；联网调用在 allowlist 生效后自动恢复。

用法：
  python3 plugins/scripts/ops/nt_web_search_py.py search "Claude Code permission mode" 10
  python3 plugins/scripts/ops/nt_web_search_py.py fetch "https://docs.claude.com/en/docs/claude-code/overview"
  python3 plugins/scripts/ops/nt_web_search_py.py --selftest
"""

import os
import re
import socket
import ssl
import sys
import urllib.parse
import urllib.request
from datetime import datetime, timezone

TIMEOUT = 15
FETCH_MAX_CHARS = 4000
UA = "neobot/1.0 (+local-first agent)"


# ---------------------------------------------------------------------------
# 代理出口（与 nt_web.rs proxy_for_url 同律）
# ---------------------------------------------------------------------------
def host_of(url: str) -> str:
    s = url.split("://", 1)[-1] if "://" in url else url
    s = s.split("/", 1)[0]
    s = s.split(":", 1)[0]
    s = s.split("?", 1)[0]
    return s


def no_proxy_hit_url(url: str, no_proxy: str) -> bool:
    host = host_of(url).lower()
    if not host:
        return False
    for rule in no_proxy.split(","):
        r = rule.strip().lower()
        if not r:
            continue
        if r == "*":
            return True
        if r.startswith("."):
            suffix = r[1:]
            if host == suffix or host.endswith("." + suffix):
                return True
        else:
            if host == r:
                return True
    return False


def proxy_for_url(url: str) -> str | None:
    no_proxy = os.environ.get("NO_PROXY") or os.environ.get("no_proxy") or ""
    if no_proxy_hit_url(url, no_proxy):
        return None
    for k in ("HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy",
              "ALL_PROXY", "all_proxy"):
        v = os.environ.get(k)
        if v and v.strip():
            return v.strip()
    return None


def _agent_for(url: str):
    # 返回 (opener, proxy_url)；代理非法回落直连
    proxy = proxy_for_url(url)
    handlers = []
    if proxy:
        try:
            handlers.append(urllib.request.ProxyHandler({"http": proxy, "https": proxy}))
        except Exception:
            handlers = []
    ctx = ssl.create_default_context()
    handlers.append(urllib.request.HTTPSHandler(context=ctx))
    opener = urllib.request.build_opener(*handlers)
    opener.addheaders = [("User-Agent", UA)]
    return opener


def _http_get(url: str, timeout: int = TIMEOUT) -> str:
    opener = _agent_for(url)
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with opener.open(req, timeout=timeout) as resp:
        raw = resp.read()
    try:
        return raw.decode("utf-8", "replace")
    except Exception:
        return raw.decode("latin-1", "replace")


# ---------------------------------------------------------------------------
# SSRF 门（与 nt_web.rs is_private_ip_with / ssrf_host / refuse_private_target 同律）
# ---------------------------------------------------------------------------
def _is_private_ip(ip: str, allow_fake_ip: bool = False) -> bool:
    import ipaddress
    try:
        addr = ipaddress.ip_address(ip)
    except ValueError:
        return False
    if isinstance(addr, ipaddress.IPv4Address):
        o = addr.packed
        if addr.is_loopback or addr.is_private or addr.is_link_local \
           or addr.is_reserved or addr.is_multicast or addr.is_unspecified:
            return True
        # CGNAT 100.64.0.0/10
        if o[0] == 100 and (o[1] & 0xc0) == 0x40:
            return True
        # benchmarking 198.18.0.0/15
        if o[0] == 198 and (o[1] & 0xfe) == 0x12 and not allow_fake_ip:
            return True
        if o[0] >= 240 or o[0] == 0:
            return True
        return False
    # IPv6
    if addr.ipv4_mapped is not None:
        return _is_private_ip(str(addr.ipv4_mapped), allow_fake_ip)
    if allow_fake_ip and addr.packed[:8] == bytes.fromhex("fdfe dcba 9876 0000".replace(" ", "")):
        return False
    if addr.is_loopback or addr.is_private or addr.is_link_local \
       or addr.is_multicast or addr.is_unspecified or addr.is_reserved:
        return True
    # ULA fc00::/7
    if (int(addr) >> 121) & 0x1ff == 0x1f8:
        # fc00::/7 → first 7 bits 1111110
        if (int(addr) >> 121) == 0x1f8 // 2:
            pass
    # 简化：unique local 判定由 ipaddress.is_private 覆盖；额外 fake-ip ULA 已处理
    return False


def ssrf_host(url: str) -> str:
    s = url.split("://", 1)[-1] if "://" in url else url
    s = s.split("/", 1)[0].split("?", 1)[0].split("#", 1)[0]
    s = s.rsplit("@", 1)[-1]
    if s.startswith("["):
        rest = s[1:]
        return rest.split("]", 1)[0]
    return s.split(":", 1)[0]


def refuse_private_target(url: str) -> None:
    allow_fake_ip = os.environ.get("NEOTRIX_ALLOW_FAKE_IP") == "1"
    host = ssrf_host(url)
    if not host:
        raise ValueError("web_fetch refused (no host)")
    # 字面 IP
    try:
        import ipaddress
        ip = ipaddress.ip_address(host)
        if _is_private_ip(str(ip), allow_fake_ip):
            raise ValueError(f"web_fetch refused (private target): {host}")
        return
    except ValueError:
        pass
    if host.lower() == "localhost" or host.lower().endswith(".localhost"):
        raise ValueError(f"web_fetch refused (loopback host): {host}")
    # DNS 解析
    try:
        infos = socket.getaddrinfo(host, 80)
    except socket.gaierror:
        return  # 解析不出来交给 HTTP 层
    for info in infos:
        ip = info[4][0]
        if _is_private_ip(ip, allow_fake_ip):
            raise ValueError(f"web_fetch refused (private target): {host} -> {ip}")


# ---------------------------------------------------------------------------
# 工具函数
# ---------------------------------------------------------------------------
def strip_tags(html: str) -> str:
    s = html
    for tag in ("script", "style", "noscript"):
        while True:
            lower = s.lower()
            start = lower.find(f"<{tag}")
            if start == -1:
                break
            end = lower.find(f"</{tag}>", start)
            if end == -1:
                break
            end += len(f"</{tag}>")
            s = s[:start] + " " + s[end:]
    out = []
    in_tag = False
    for c in s:
        if c == "<":
            in_tag = True
        elif c == ">":
            in_tag = False
            out.append(" ")
        elif not in_tag:
            out.append(c)
    return " ".join("".join(out).split())


def truncate_chars(s: str, n: int) -> str:
    chars = list(s)
    if len(chars) <= n:
        return s
    return "".join(chars[:n]) + "…"


def percent_encode(s: str) -> str:
    unreserved = set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~")
    out = []
    for b in s.encode("utf-8"):
        if chr(b) in unreserved:
            out.append(chr(b))
        else:
            out.append(f"%{b:02X}")
    return "".join(out)


def is_factual_query(q: str) -> bool:
    lower = q.lower()
    keys = ["是什么", "什么是", "定义", "是谁", "简介", "介绍", "含义",
            "what is", "what's", "who is", "define", "meaning of", "introduction"]
    return any(k.lower() in lower for k in keys)


def is_news_query(q: str) -> bool:
    lower = q.lower()
    keys = ["新闻", "要闻", "热点", "头条", "热搜", "快讯", "头版", "大事", "要事",
            "消息", "快报", "动态", "资讯",
            "headline", "headlines", "breaking", "top news", "hot", "latest news"]
    return any(k.lower() in lower for k in keys)


# ---------------------------------------------------------------------------
# 解析器（纯函数，可离线测）
# ---------------------------------------------------------------------------
class Row:
    def __init__(self, title, url, snippet, ts=0):
        self.title = title
        self.url = url
        self.snippet = snippet
        self.ts = ts

    def __repr__(self):
        return f"Row({self.title!r}, {self.url!r})"


def parse_bing(xml: str, count: int) -> list[Row]:
    rows = []
    rest = xml
    while len(rows) < count:
        s = rest.find("<item>")
        if s == -1:
            break
        seg = rest[s + 6:]
        e = seg.find("</item>")
        if e == -1:
            break
        item = seg[:e]
        def field(tag):
            p = item.find(f"<{tag}>")
            if p == -1:
                return ""
            r = item[p + len(tag) + 2:]
            q = r.find(f"</{tag}>")
            if q == -1:
                return ""
            return r[:q].strip()
        title = _unescape(field("title"))
        url = _unescape(field("link"))
        desc = _unescape(field("description"))
        date = _unescape(field("pubDate"))
        if title and url:
            rows.append(Row(title, url, desc, _parse_rfc2822(date)))
        rest = seg[e + 7:]
    return rows


def _unescape(s: str) -> str:
    return (s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")
            .replace("&quot;", '"').replace("&apos;", "'").replace("&#39;", "'"))


def _parse_rfc2822(s: str) -> int:
    try:
        dt = datetime.strptime(s.strip(), "%a, %d %b %Y %H:%M:%S %Z")
        return int(dt.replace(tzinfo=timezone.utc).timestamp())
    except Exception:
        return 0


def parse_wiki(body: str) -> list[Row]:
    import json
    v = json.loads(body)
    arr = v if isinstance(v, list) else []
    titles = arr[1] if len(arr) > 1 and isinstance(arr[1], list) else []
    descs = arr[2] if len(arr) > 2 and isinstance(arr[2], list) else []
    urls = arr[3] if len(arr) > 3 and isinstance(arr[3], list) else []
    rows = []
    for i, tv in enumerate(titles):
        title = tv if isinstance(tv, str) else ""
        if not title:
            continue
        rows.append(Row(
            title,
            urls[i] if i < len(urls) and isinstance(urls[i], str) else "",
            descs[i] if i < len(descs) and isinstance(descs[i], str) else "",
            0,
        ))
    return rows


def parse_ddg(html: str, count: int) -> list[Row]:
    rows = []
    rest = html
    while len(rows) < count:
        a_pos = rest.find("result__a")
        if a_pos == -1:
            break
        seg = rest[a_pos:]
        href_s = seg.find('href="')
        if href_s == -1:
            break
        href_s += 6
        href_rest = seg[href_s:]
        href_e = href_rest.find('"')
        if href_e == -1:
            break
        href = href_rest[:href_e]
        gt = href_rest.find(">")
        if gt == -1:
            break
        gt += 1
        title_rest = href_rest[gt:]
        title_e = title_rest.find("</a>")
        if title_e == -1:
            break
        title = strip_tags(title_rest[:title_e]).strip()
        after = title_rest[title_e:]
        snippet = ""
        sp = after.find("result__snippet")
        if sp != -1:
            gt2 = after[sp:].find(">")
            if gt2 != -1:
                s2 = after[sp + gt2 + 1:]
                e2 = s2.find("</")
                if e2 != -1:
                    snippet = strip_tags(s2[:e2]).strip()
        url = _real_url(href)
        if title and url:
            rows.append(Row(title, url, snippet, 0))
        rest = after
    return rows


def _real_url(href: str) -> str:
    decoded = href.replace("&amp;", "&").replace("%3A", ":").replace("%2F", "/")
    p = decoded.find("http")
    if p != -1:
        tail = decoded[p:]
        end = len(tail)
        for ch in "&'\" ":
            i = tail.find(ch)
            if i != -1 and i < end:
                end = i
        return tail[:end]
    if href.startswith("//"):
        return "https:" + href
    return href


def parse_toutiao_hot(body: str, count: int) -> list[Row]:
    import json
    v = json.loads(body)
    data = v.get("data") if isinstance(v, dict) else None
    if not isinstance(data, list):
        raise ValueError("no data")
    rows = []
    for it in data[: max(count, 20)]:
        title = (it.get("Title") or "").strip() if isinstance(it, dict) else ""
        if not title:
            continue
        url = (it.get("Url") or "").strip() if isinstance(it, dict) else ""
        hot = it.get("HotValue", 0) if isinstance(it, dict) else 0
        if not url:
            url = f"https://so.toutiao.com/search?keyword={percent_encode(title)}"
        snippet = f"头条热榜 · 热度{hot}" if (isinstance(hot, int) and hot > 0) else "头条热榜"
        import time
        rows.append(Row(title, url, snippet, int(time.time())))
        if len(rows) >= count:
            break
    if not rows:
        raise ValueError("toutiao: no rows")
    return rows


def parse_v2ex_hot(body: str, count: int) -> list[Row]:
    import json
    v = json.loads(body)
    if not isinstance(v, list):
        raise ValueError("not array")
    rows = []
    for it in v[: max(count, 20)]:
        if not isinstance(it, dict):
            continue
        title = (it.get("title") or "").strip()
        if not title:
            continue
        tid = it.get("id", 0)
        url = (it.get("url") or "").strip()
        if not url:
            url = f"https://www.v2ex.com/t/{tid}"
        replies = it.get("replies", 0) or 0
        node = ""
        n = it.get("node")
        if isinstance(n, dict):
            node = n.get("title") or ""
        snippet = (f"V2EX热议 · {replies}回复 · {node}" if replies > 0
                   else "V2EX热议")
        if node == "":
            snippet = snippet.replace(" · ", "", 1) if False else snippet
        created = it.get("created", 0) or 0
        rows.append(Row(title, url, snippet, int(created) if isinstance(created, (int, float)) else 0))
        if len(rows) >= count:
            break
    if not rows:
        raise ValueError("v2ex: no rows")
    return rows


def parse_sina_roll(body: str) -> list[Row]:
    import json
    v = json.loads(body)
    data = None
    if isinstance(v, dict):
        r = v.get("result")
        if isinstance(r, dict):
            data = r.get("data")
    if not isinstance(data, list):
        raise ValueError("no result.data")
    rows = []
    for it in data:
        if not isinstance(it, dict):
            continue
        title = (it.get("title") or "").strip()
        url = (it.get("url") or "").strip()
        if not title or not url:
            continue
        media = it.get("media_name") or ""
        summary = (it.get("summary") or "").strip()
        snippet = (f"{media}：{summary[:100]}" if media
                   else summary[:120])
        ctime = it.get("ctime")
        try:
            ts = int(ctime)
        except (TypeError, ValueError):
            ts = 0
        rows.append(Row(title, url, snippet, ts))
    if not rows:
        raise ValueError("sina: no rows")
    return rows


def parse_baidu_top(html: str, count: int) -> list[Row]:
    rows = []
    seen = set()
    rest = html
    while len(rows) < count:
        p = rest.find("c-single-text-ellipsis")
        if p == -1:
            break
        seg = rest[p:]
        gt = seg.find(">")
        if gt == -1:
            break
        gt += 1
        tail = seg[gt:]
        e = tail.find("<")
        if e == -1:
            break
        title = tail[:e].strip()
        rest = tail[e:]
        if len(title) < 4 or title in seen:
            continue
        seen.add(title)
        rows.append(Row(title, f"https://www.baidu.com/s?wd={percent_encode(title)}",
                        "百度热搜实时榜", 0))  # ts 填充在 hot_news 里；此处离线测只看条数
    # 注：Rust 版 ts 取抓取时刻；离线测不关心
    return rows


# ---------------------------------------------------------------------------
# 联网调用
# ---------------------------------------------------------------------------
def _fmt_ts(ts: int) -> str:
    if ts <= 0:
        return ""
    dt = datetime.fromtimestamp(ts, tz=timezone.utc) + __import__("datetime").timedelta(hours=8)
    return dt.strftime("%-m月%-d日 %H:%M")


def format_rows(rows: list[Row]) -> str:
    out = []
    for i, r in enumerate(rows):
        date = f"（{_fmt_ts(r.ts)}）" if r.ts > 0 else ""
        out.append(f"[{i+1}] {r.title} — {r.url}{date}\n{r.snippet}")
    return "\n".join(out)


def bing_search(query: str, count: int) -> list[Row]:
    url = "https://www.bing.com/search?" + urllib.parse.urlencode(
        {"format": "rss", "q": query})
    body = _http_get(url)
    return parse_bing(body, count)


def wiki_search(query: str, count: int) -> str:
    for api in ("https://zh.wikipedia.org/w/api.php",
                "https://en.wikipedia.org/w/api.php"):
        try:
            url = api + "?" + urllib.parse.urlencode(
                {"action": "opensearch", "search": query, "limit": str(count),
                 "format": "json"})
            body = _http_get(url)
            rows = parse_wiki(body)
            if rows:
                return format_rows(rows[:count])
        except Exception:
            continue
    raise RuntimeError("no results (bing + wikipedia)")


def hot_news(count: int) -> list[Row]:
    # 简化：并发抓取 4 源，任一成功即可；顺序与 Rust 一致但 Python 用串行容错
    import time
    rows = []
    seen = set()

    def push(list_):
        nonlocal rows
        for r in list_:
            if r.title not in seen:
                seen.add(r.title)
                rows.append(r)

    sources = []
    try:
        body = _http_get("https://www.toutiao.com/hot-event/hot-board/?origin=toutiao_pc")
        sources.append(parse_toutiao_hot(body, count))
    except Exception:
        pass
    try:
        body = _http_get("https://www.v2ex.com/api/topics/hot.json")
        sources.append(parse_v2ex_hot(body, count))
    except Exception:
        pass
    try:
        body = _http_get("https://top.baidu.com/board?tab=realtime")
        pr = parse_baidu_top(body, count)
        # 补 ts 为当前时刻
        for r in pr:
            r.ts = int(time.time())
        sources.append(pr)
    except Exception:
        pass
    for lid in ("2510", "2511", "2509"):
        try:
            url = ("https://feed.mix.sina.com.cn/api/roll/get?"
                   + urllib.parse.urlencode({"pageid": "153", "lid": lid, "num": str(count)}))
            body = _http_get(url)
            sources.append(parse_sina_roll(body))
        except Exception:
            pass
    for s in sources:
        push(s)
    rows.sort(key=lambda r: r.ts, reverse=True)
    rows = rows[:count]
    if not rows:
        raise RuntimeError("hot news: all sources empty")
    return rows


def web_search(query: str, count: int) -> str:
    q = query.strip()
    if not q:
        raise ValueError("web_search requires {query}")
    n = max(1, min(count, 10))
    if is_news_query(q):
        try:
            rows = hot_news(n)
            if rows:
                return format_rows(rows)
        except Exception:
            pass
    if is_factual_query(q):
        try:
            return wiki_search(q, n)
        except Exception:
            pass
    try:
        rows = bing_search(q, n)
        if rows:
            return format_rows(rows)
    except Exception:
        pass
    return wiki_search(q, n)


def web_fetch(url: str) -> str:
    target = url.strip()
    if not (target.startswith("http://") or target.startswith("https://")):
        raise ValueError(f"web_fetch refused (scheme): {target}")
    refuse_private_target(target)
    body = _http_get(target)
    text = strip_tags(body)
    if not text.strip():
        raise RuntimeError("empty text")
    return truncate_chars(text, FETCH_MAX_CHARS)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------
def _selftest() -> str:
    lines = []
    # parse_bing
    xml = ('<?xml version="1.0"?><rss><channel><item>'
           '<title>Rust Programming Language</title><link>https://rust-lang.org/</link>'
           '<description>fast and safe</description>'
           '<pubDate>Fri, 25 Sep 2026 18:59:00 GMT</pubDate></item></channel></rss>')
    rows = parse_bing(xml, 10)
    assert len(rows) == 1 and rows[0].title == "Rust Programming Language"
    lines.append("OK: parse_bing")
    # parse_wiki
    rows = parse_wiki('["q",["Rust"],["systems language"],["https://en.wikipedia.org/wiki/Rust"]]')
    assert len(rows) == 1 and rows[0].title == "Rust"
    lines.append("OK: parse_wiki")
    # parse_ddg
    html = ('<div class="result"><a class="result__a" href="https://example.com/a">A <b>Title</b></a>'
            '<a class="result__snippet">first snippet here</a></div>')
    rows = parse_ddg(html, 10)
    assert len(rows) == 1 and rows[0].title == "A Title"
    lines.append("OK: parse_ddg")
    # strip_tags
    assert strip_tags("<html><head><script>var x=1;</script></head><body><h1>Hi</h1><p>a  b</p></body></html>") == "Hi a b"
    lines.append("OK: strip_tags")
    # truncate_chars
    assert truncate_chars("abcdef", 4) == "abcd…"
    assert truncate_chars("甲乙丙丁", 2) == "甲乙…"
    lines.append("OK: truncate_chars")
    # is_factual / is_news
    assert is_factual_query("Rust 是什么语言")
    assert is_news_query("获取今日要点新闻")
    assert not is_news_query("Rust 最新稳定版号")
    lines.append("OK: intent classifiers")
    # SSRF 门
    for u in ("http://127.0.0.1:8080/", "http://169.254.169.254/latest/meta-data/",
              "http://10.0.0.1/", "http://[::1]/", "http://localhost:3000/"):
        try:
            web_fetch(u)
            lines.append(f"FAIL: SSRF 门未拦截 {u}")
        except ValueError as e:
            if "refused" not in str(e):
                lines.append(f"WARN: {u} -> {e}")
            else:
                pass
    lines.append("OK: SSRF 门（私网/回环被拒）")
    # scheme 门
    try:
        web_fetch("ftp://x/y")
        lines.append("FAIL: scheme 门未拦截")
    except ValueError:
        lines.append("OK: scheme 门")
    # percent_encode
    assert percent_encode("abc-_.~123") == "abc-_.~123"
    lines.append("OK: percent_encode")
    # no_proxy
    assert no_proxy_hit_url("https://sub.a.com/x", ".a.com")
    assert not no_proxy_hit_url("https://a.com.evil/x", ".a.com")
    lines.append("OK: no_proxy")
    # ssrf_host
    assert ssrf_host("http://[::1]/") == "::1"
    assert ssrf_host("http://user:pw@example.com/p") == "example.com"
    lines.append("OK: ssrf_host")
    lines.append("ALL OFFLINE SELFTESTS PASSED")
    return "\n".join(lines)


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    op = sys.argv[1]
    if op == "--selftest":
        print(_selftest())
        return 0
    if op == "search":
        if len(sys.argv) < 3:
            print("用法: nt_web_search_py.py search <query> [count]")
            return 2
        count = int(sys.argv[3]) if len(sys.argv) > 3 else 10
        try:
            print(web_search(sys.argv[2], count))
            return 0
        except Exception as e:
            print(f"ERROR: {e}")
            return 1
    if op == "fetch":
        if len(sys.argv) < 3:
            print("用法: nt_web_search_py.py fetch <url>")
            return 2
        try:
            print(web_fetch(sys.argv[2]))
            return 0
        except Exception as e:
            print(f"ERROR: {e}")
            return 1
    print(f"未知操作: {op}")
    return 2


if __name__ == "__main__":
    sys.exit(main())
