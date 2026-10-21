#!/usr/bin/env python3
"""nt_douyin_capture —— 抖音主页「作品清单」抓取 → 晶体摄入队列

**本脚本只吃本地文件**的姊妹脚本 nt_video_digest 的反面：它面对的是**外部平台**
⇒ 熵天然存在（见 `docs/architecture/absorption/BLOCKERS-2026-10-20.md` §2）。
本脚本的立场：**不自己扛反爬，只把「怎么驱动浏览器」留给上层**，
自己专职做「抓回来的东西怎么变成晶体摄入行」。

已实测的事实（勿重复踩坑）：
  - 匿名 HTTP 拿不到：抖音返回 JS-VM 反爬挑战页（`_$jsvmprt`）。
  - 真实浏览器（headless Chrome + CDP）**能过挑战**，主页能渲染。
  - 主页作品网格是 **SSR**（HTML 里直接有 `a[href^="/video/"]` 与封面
    `<img alt="完整描述">`）⇒ **不需要**调 `aweme/post` API（那个端点会间歇
    返回风控响应）。
  - 真实 Chrome 的**第二次访问**才会成功（首次访问在建立反爬 cookie）
    ⇒ 必须**预热 + 重试**。
  - 页脚也有 `a[href*="/video/"]`（「热门」推荐）⇒ 必须按**祖先里有
    `.user-page-footer`** 排除，否则清单里混进推荐视频。
  - 作品总数在页面文本里（形如 `作品 36`）⇒ 可与抓到的条数对比，
    **如实报告缺口**（抓到 15/36 就写 15/36，不许假装抓全）。

## 为什么是「CDP 桥接层」而不是「CDP 客户端」

标准库**没有 websocket 客户端** ⇒ 本脚本不能自己连 CDP 的 ws 端点。
于是拆成两半（ADR-RUST-PYTHON-SEAM：能力脚本 stdlib-only，引擎走外部进程）：

  上层（浏览器驱动）                    本脚本（桥接层）
  ─────────────────────                ─────────────────────
  启动 headless Chrome                 组织要执行的 JS
  导航 / 滚动 / 关闭页面      ──────►  解析结果、去重、对比总数
  执行 CDP Runtime.evaluate  ◄──────  写 ~/.neotrix/crawl_queue.jsonl
      （通过 --exec-cmd）

**执行器约定**（上层要提供的东西）：
  - `--exec-cmd <命令>`：该命令被调用时，**追加一个参数 = JS 表达式**（唯一的新增
    参数，追加在最后）。命令自己的参数照常写在 `--exec-cmd` 里。
  - 命令的 **stdout** 视为该 JS 表达式的**求值结果（JSON）**：
      · 直接是值：            `{"url": "...", "cards": [...]}`
      · 或信封形态：          `{"ok": true, "value": <值>}`
                              `{"ok": false, "error": "原因"}` ⇒ 报错
      · 值本身是 JSON 字符串（双重编码）⇒ 自动再解一层。
  - 命令的 **退出码非 0** ⇒ 执行器报错（stderr 会被带进错误信息）。
  - 脚本**只**要求「能对一个 JS 表达式求值并回 JSON」，其余（导航、滚动、等待、
    登录态）由上层负责。

**CDP HTTP 端点**（可选，`--cdp-port`）：脚本会用 urllib 读
`http://127.0.0.1:<port>/json/list` 校验「浏览器在不在、目标页在不在」，
并把目标页信息打进报告。这只是**只读探测**，evaluate 仍走执行器。

用法：
  # 抓一次（执行器负责打开/导航页面）
  python3 plugins/scripts/ops/nt_douyin_capture.py \
      --exec-cmd "node /path/to/cdp_eval.js" \
      --page-url "https://www.douyin.com/user/MS4wLjABAAAA" \
      --cdp-port 9222

  # 干跑：只打印清单，不写队列
  python3 plugins/scripts/ops/nt_douyin_capture.py ... --dry-run

  # 自检（合成夹具 + 假执行器；死/活两态都必须判对）
  python3 plugins/scripts/ops/nt_douyin_capture.py --selftest

产出：`~/.neotrix/crawl_queue.jsonl` 追加 `{url,title,content,domain}` 行：
- **每条作品一行**（独立可检索，词密度正常 ⇒ 不会被同域其它文档挤下去）
- **外加一行汇总**（保留「抓到 N / 共 M」与缺口声明 ⇒ 缺口不因拆行而丢失）
      （content 里逐行列出作品：id + 赞数 + 描述，并写明「抓到 N / 共 M」）
退出码：0 抓全 / 2 抓到但有缺口 / 1 失败 / 3 用法错
"""

from __future__ import annotations

import argparse
import contextlib
import http.server
import io
import json
import os
import shlex
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

# ── 常量 ────────────────────────────────────────────────────────────────
DEFAULT_QUEUE = Path.home() / ".neotrix" / "crawl_queue.jsonl"
DEFAULT_DOMAIN = "douyin"
#: 探 CDP HTTP 端点的超时（秒）。
CDP_TIMEOUT = 5
#: 单条作品描述的最大字符数（与 nt_feed_watch 的 MAX_CHARS 同量级）。
MAX_DESC_CHARS = 300
#: 清单里最多列多少条（防止超长把队列撑爆；超出的条数会在报告里说明）。
MAX_LIST_ITEMS = 500

#: 退出码口径（与 nt_video_digest / nt-crystal-crawl 对齐）。
EXIT_OK = 0            # 抓全
EXIT_ALL_FAILED = 1    # 失败（网络错 / HTTP 码 / 解析错 / 内容空）
EXIT_PARTIAL = 2       # 抓到但有缺口
EXIT_USAGE = 3         # 用法错


# ── 错误类型（失败形态必须可区分）──────────────────────────────────────
class CaptureError(RuntimeError):
    """抓取失败。子类区分失败形态 ⇒ 报错时能一眼看出是哪一类。"""

    category = "运行错"


class ExecError(CaptureError):
    """网络错 / 进程错：执行器起不来、超时、退出码非 0、CDP 端点连不上。"""

    category = "网络错"


class HttpError(CaptureError):
    """HTTP 码错：CDP HTTP 端点回了非 2xx。"""

    category = "HTTP码"


class ParseError(CaptureError):
    """解析错：执行器 stdout 不是 JSON / 结构不认识。"""

    category = "解析错"


class EmptyError(CaptureError):
    """内容空：重试完仍没抓到作品（或抓到 0 条）。"""

    category = "内容空"


class RiskError(CaptureError):
    """**风控态**：页面明确显示「服务异常，重新 刷新 拉取数据」等。

    为什么要单列一个类别：「没抓到作品」有两种**完全不同**的成因：
       ① **风控**：服务端拒绝（页面自己显示服务异常）⇒ 换 UA / 等一会儿 / 换会话可能好；
       ② **页面结构变了**：网格本身没有作品卡（选择器失配）⇒ 重试无用，得改代码。
    ⇒ 混成一句话「没抓到」⇒ 下一个人会去**重试**，而重试对 ② 永远无效。
    """

    category = "风控"


# ── 要执行的 JS ────────────────────────────────────────────────────────
# 说明：JS 只负责**把页面上的原始字段取出来**（含 `in_footer` 标记）；
# 「什么算一条作品」「怎么去重」「总数对比」全部在 Python 侧做
# ⇒ 可单测，且 DOM 改版时只改这一段。
EXTRACT_JS = r"""
(function () {
  var out = {
    url: (location && location.href) || '',
    title: (document && document.title) || '',
    author: '',
    challenge: false,
    total: null,
    cards: []
  };
  var html = (document.documentElement && document.documentElement.innerHTML) || '';
  if (html.indexOf('_$jsvmprt') >= 0 || html.indexOf('__jsvmprt') >= 0) {
    out.challenge = true;
  }
  var body = (document.body && (document.body.innerText || document.body.textContent)) || '';
  // ⛔ 风控态：页面自己显示「服务异常，重新 刷新 拉取数据」⇒ 与「选择器失配」可区分
  out.risk = /服务异常|重新\s*刷新\s*拉取数据|拉取数据失败/.test(body);
  out.challenge = out.challenge || /请完成验证|验证码|安全验证/.test(body);
  var m = body.match(/作品\s*([0-9][0-9,]*)/);
  if (m) { out.total = parseInt(String(m[1]).replace(/,/g, ''), 10); }
  var nick = document.querySelector(
    '.user-info-nickname, [data-e2e="user-info"] h1, [data-e2e="user-detail"] h1, h1');
  if (nick) { out.author = (nick.innerText || nick.textContent || '').trim(); }
  // ⛔ 别只挑 `/video/`：抖音的作品分**两种**形态
  //    · `/video/<id>`  短视频
  //    · `/note/<id>`   **图文作品**（图片+文字，**没有媒体轨**）
  //    只认 `/video/` 会**结构性丢掉**图文作品（2026-10-21 实测：36 条作品里 8 条是 `/note/`）。
  var nodes = document.querySelectorAll('a[href*="/video/"], a[href*="/note/"]');
  for (var i = 0; i < nodes.length; i++) {
    var a = nodes[i];
    var href = a.getAttribute('href') || '';
    var kind = href.indexOf('/note/') >= 0 ? 'note' : 'video';
    var inFooter = false;
    if (a.closest) { inFooter = !!a.closest('.user-page-footer'); }
    if (!inFooter && a.parentElement) {
      var p = a.parentElement;
      while (p && p !== document.body) {
        var cls = p.className ? String(p.className) : '';
        if (cls.indexOf('user-page-footer') >= 0) { inFooter = true; break; }
        p = p.parentElement;
      }
    }
    var img = a.querySelector('img[alt]');
    var desc = '';
    if (img) { desc = img.getAttribute('alt') || ''; }
    if (!desc) { desc = a.getAttribute('title') || ''; }
    if (!desc) { desc = (a.innerText || a.textContent || '').trim(); }
    var likes = '';
    var spans = a.querySelectorAll('span');
    for (var j = 0; j < spans.length; j++) {
      var t = (spans[j].innerText || spans[j].textContent || '').trim();
      if (/^[0-9]+(\.[0-9]+)?[wW万]?$/.test(t)) { likes = t; break; }
    }
    var pinned = (a.innerText || a.textContent || '').indexOf('置顶') >= 0;
    out.cards.push({href: href, kind: kind, desc: desc, likes: likes, pinned: pinned, in_footer: inFooter});
  }
  return out;
})()
"""

#: 预热/重试用的刷新动作（导航本身由上层负责，这里只触发一次 reload）。
RELOAD_JS = r"""
(function () {
  try { location.reload(); return {reloading: true}; }
  catch (e) { return {reloading: false, error: String(e)}; }
})()
"""


#: 跳到某个作品页的 JS（`{kind}` = video/note）。
GOTO_WORK_JS = "location.href = 'https://www.douyin.com/{kind}/{id}'"

#: 从**作品页**里取元数据的 JS。
#:
#: 为什么需要这条路径（2026-10-21 实测）：主页网格的 `aweme/post` 端点**间歇可用**
#: ⇒ 被风控时主页只显示「服务异常」，一条作品都拿不到。
#: 而**每个作品自己的页面**照样渲染，且 `<meta name="description">` 里带着
#: **完整正文 + 赞数 + 发布日期 + 作者** ⇒ 作品页是**独立于主页限流**的第二条入口。
WORK_PAGE_JS = r"""
(function () {
  var meta = document.querySelector('meta[name="description"]');
  var md = meta ? (meta.getAttribute('content') || '') : '';
  var title = (document.title || '').replace(/\s*-\s*抖音\s*$/, '');
  var likes = '';
  var m1 = md.match(/已经收获了\s*([0-9]+)\s*个喜欢/);
  if (m1) { likes = m1[1]; }
  var date = '';
  var m2 = md.match(/于(\d{8})发布/);
  if (m2) { date = m2[1]; }
  var author = '';
  var m3 = md.match(/-\s*([^-]{1,40}?)于\d{8}发布在抖音/);
  if (m3) { author = m3[1].trim(); }
  // 正文 = meta description 去掉尾部那句「- 作者于日期发布在抖音，已经收获了 N 个喜欢，…」
  var desc = md.replace(/\s*-\s*[^-]{0,40}?于\d{8}发布在抖音[\s\S]*$/, '').trim();
  var body = document.body.innerText || '';
  return JSON.stringify({
    url: location.href,
    title: title,
    desc: desc,
    likes: likes,
    date: date,
    author: author,
    err: /服务异常|重新\s*刷新|验证码|安全验证/.test(body),
    empty: !md
  });
})()
"""


# ── 纯逻辑：解析 / 去重 / 组装 ─────────────────────────────────────────
def extract_aweme_id(href: str) -> Tuple[str, str]:
    """从作品链接里取 `(id, kind)`；取不到 ⇒ `("", "")`。

    **两种作品形态**（2026-10-21 实测，抖音 web 主页）：
      · `/video/<id>` ⇒ `kind="video"`（短视频）
      · `/note/<id>`  ⇒ `kind="note"`（**图文作品**：图片+文字，**没有媒体轨**）

    2026-10-20 的旧实现只认 `/video/`，**结构性丢掉**了 36 条作品里的 8 条图文
    ⇒ 旧结论「28/36 是 SSR 首屏的可靠上限」是**工具缺陷**，不是平台机制。
    """
    for marker, kind in (("/video/", "video"), ("/note/", "note")):
        idx = href.find(marker)
        if idx < 0:
            continue
        tail = href[idx + len(marker):]
        vid = ""
        for ch in tail:
            if ch.isdigit():
                vid += ch
            else:
                break
        if vid:
            return vid, kind
    return "", ""


def extract_vid(href: str) -> str:
    """**仅**视频 id（`/video/`）；非视频链接 ⇒ 空串。

    保留给「只要短视频」的调用方；作品清单请用 `extract_aweme_id`（含图文）。
    """
    vid, kind = extract_aweme_id(href)
    return vid if kind == "video" else ""


def normalize_total(value: Any) -> Optional[int]:
    """页面上的作品总数 ⇒ int（认不出来 ⇒ None ⇒ 报告写「未知」，不猜）。"""
    if value is None or isinstance(value, bool):
        return None
    if isinstance(value, int):
        return value if value >= 0 else None
    if isinstance(value, float):
        return int(value)
    if isinstance(value, str):
        s = value.strip().replace(",", "").replace("，", "")
        if s.isdigit():
            return int(s)
    return None


def parse_cards(payload: Any) -> Tuple[List[Dict[str, Any]], Dict[str, Any]]:
    """从执行器返回的载荷里挑出「作品卡」。

    规则：
      - 页脚（`in_footer`，即 `.user-page-footer` 里的「热门」推荐）**排除**
      - 非作品链接（既不是 `/video/` 也不是 `/note/`）丢弃
      - 按作品 id **去重**（保留首次出现）
    载荷结构不认识 ⇒ 抛 ParseError（不返回空列表冒充「作者没作品」）。
    """
    if not isinstance(payload, dict):
        raise ParseError(f"执行器返回的结构不认识: {type(payload).__name__}")
    raw_cards = payload.get("cards")
    if raw_cards is None:
        raise ParseError("执行器返回里没有 cards 字段（结构不认识）")
    if not isinstance(raw_cards, list):
        raise ParseError(f"cards 不是列表: {type(raw_cards).__name__}")

    cards: List[Dict[str, Any]] = []
    seen_ids: set = set()
    for raw in raw_cards:
        if not isinstance(raw, dict):
            continue
        if raw.get("in_footer"):
            continue
        href = str(raw.get("href") or "")
        vid, kind = extract_aweme_id(href)
        if not vid:
            continue
        if vid in seen_ids:
            continue
        seen_ids.add(vid)
        cards.append({
            "id": vid,
            "kind": kind or str(raw.get("kind") or "video"),
            "href": href,
            "desc": str(raw.get("desc") or "").strip()[:MAX_DESC_CHARS],
            "likes": str(raw.get("likes") or "").strip(),
            "pinned": bool(raw.get("pinned")),
        })

    meta = {
        "url": str(payload.get("url") or ""),
        "title": str(payload.get("title") or ""),
        "author": str(payload.get("author") or "").strip(),
        "challenge": bool(payload.get("challenge")),
        "risk": bool(payload.get("risk")),
        "total": normalize_total(payload.get("total")),
    }
    return cards, meta


def gap_of(count: int, total: Optional[int]) -> int:
    """缺口条数：抓到的比页面显示的少多少（总数未知 ⇒ 0）。"""
    if total is None:
        return 0
    return max(0, int(total) - int(count))


def validate_capture(cards: Sequence[Dict[str, Any]], content: str) -> None:
    """守卫：0 条作品 ⇒ 拒绝写入队列（防「空清单」冒充「抓到了」）。

    变异证据：把本函数去掉 ⇒ 挑战页/空页面也会写一行空清单进队列 ⇒
    晶体摄入得到一条「这个作者有 0 个作品」的空记忆（失败静默变成假数据）。
    """
    if not cards:
        raise EmptyError("抓到 0 条作品 —— 拒绝写入队列")
    if not content.strip():
        raise EmptyError("清单内容为空 —— 拒绝写入队列")


def build_row(
    cards: Sequence[Dict[str, Any]],
    meta: Dict[str, Any],
    domain: str,
    page_url: str,
    fetched_at: str,
) -> Dict[str, Any]:
    """把作品清单变成晶体摄入行 `{url,title,content,domain}`（**纯函数**）。"""
    total = meta.get("total")
    total_text = str(total) if total is not None else "未知"
    count = len(cards)
    missing = gap_of(count, total)

    lines: List[str] = [f"[抖音作品清单] {page_url}"]
    if meta.get("author"):
        lines.append(f"作者: {meta['author']}")
    if meta.get("title"):
        lines.append(f"页面标题: {meta['title']}")
    lines.append(f"抓到 {count} / 共 {total_text} | 抓取时间: {fetched_at}")
    n_video = sum(1 for c in cards if (c.get("kind") or "video") == "video")
    n_note = count - n_video
    lines.append(f"其中短视频 {n_video} 条 / 图文作品 {n_note} 条")
    if missing:
        lines.append(
            f"注意：只抓到 {count}/{total}，缺口 {missing} 条"
            "（页面可能没滚到底，或中途触发风控）—— 这是不完整清单，不得当抓全。"
        )
    lines.append("")
    for card in cards[:MAX_LIST_ITEMS]:
        flag = " [置顶]" if card.get("pinned") else ""
        kind = card.get("kind") or "video"
        kind_tag = "" if kind == "video" else " [图文]"
        desc = card.get("desc") or "（无描述）"
        lines.append(f"{card['id']} | {kind}{kind_tag} | 赞 {card.get('likes') or '未知'}{flag} | {desc}")
    if len(cards) > MAX_LIST_ITEMS:
        lines.append(f"（清单过长，只列了前 {MAX_LIST_ITEMS} 条，共 {count} 条）")

    content = "\n".join(lines)
    validate_capture(cards, content)
    title_src = meta.get("author") or meta.get("title") or "抖音作品清单"
    return {
        "url": page_url,
        "title": f"抖音作品清单：{title_src}",
        "content": content,
        "domain": domain,
    }


def build_video_rows(
    cards: Sequence[Dict[str, Any]],
    meta: Dict[str, Any],
    domain: str,
    page_url: str,
    fetched_at: str,
) -> List[Dict[str, Any]]:
    """**每条作品一行**的晶体摄入行（比"整份清单挤一行"更利于检索）。

    为什么拆开：清单合并成一行时，一条作品只贡献 1/N 的词密度
    ⇒ 晶体检索时**同域的其它文档**（例如讲义里的「遗忘曲线」）会把它挤下去。
    ⇒ 一条作品一行 ⇒ 每条描述都是**独立可检索的文档**，词密度正常。

    **图文作品（`/note/`）也是作品** ⇒ 同样出一行（只是没有媒体轨可下）。
    """
    rows: List[Dict[str, Any]] = []
    for card in cards:
        vid = card.get("id") or ""
        if not vid:
            continue
        desc = (card.get("desc") or "").strip()
        if not desc:
            continue
        kind = card.get("kind") or "video"
        flag = " [置顶]" if card.get("pinned") else ""
        likes = card.get("likes")
        head = desc.split("\n", 1)[0].strip()
        title = head[:60] if head else f"抖音作品 {vid}"
        content_lines = [desc]
        if likes:
            content_lines.append(f"（赞 {likes}{flag}）")
        if kind == "note":
            content_lines.append("（形态：图文作品 /note/ —— 无媒体轨）")
        if meta.get("author"):
            content_lines.append(f"作者：{meta['author']}")
        content_lines.append(f"抓取：{fetched_at}｜来源：{page_url}")
        rows.append({
            "url": f"https://www.douyin.com/{kind}/{vid}",
            "title": title,
            "content": "\n".join(content_lines),
            "domain": domain,
        })
    return rows


def summarize(cards: Sequence[Dict[str, Any]], meta: Dict[str, Any]) -> str:
    """一行摘要：抓到 N / 共 M（缺口如实写）。"""
    total = meta.get("total")
    total_text = str(total) if total is not None else "未知"
    count = len(cards)
    missing = gap_of(count, total)
    tail = f"，缺口 {missing} 条" if missing else ""
    return f"抓到 {count} / 共 {total_text}{tail}"


def parse_likes(raw: Any) -> Optional[int]:
    """赞数文本 ⇒ int（`"7532"` ⇒ 7532；`"10.4万"` ⇒ 104000；认不出 ⇒ None）。"""
    if raw is None:
        return None
    s = str(raw).strip().replace(",", "")
    if not s:
        return None
    try:
        if s.endswith("万"):
            return int(float(s[:-1]) * 10000)
        if s.endswith("w") or s.endswith("W"):
            return int(float(s[:-1]) * 10000)
        return int(float(s))
    except ValueError:
        return None


def parse_work_page(payload: Any) -> Dict[str, Any]:
    """作品页载荷 ⇒ 归一化字段（纯函数 ⇒ 可单测）。

    载荷不认识 ⇒ ParseError（**不**当「这个作品没有描述」）。
    """
    if not isinstance(payload, dict):
        raise ParseError(f"作品页返回的结构不认识: {type(payload).__name__}")
    if "desc" not in payload and "metaDesc" not in payload:
        raise ParseError("作品页返回里没有 desc/metaDesc 字段（结构不认识）")
    return {
        "url": str(payload.get("url") or ""),
        "title": str(payload.get("title") or "").strip(),
        "desc": str(payload.get("desc") or "").strip(),
        "likes_desc": str(payload.get("likes") or "").strip(),
        "likes": parse_likes(payload.get("likes")),
        "published_at": str(payload.get("date") or "").strip(),
        "author": str(payload.get("author") or "").strip(),
        "err": bool(payload.get("err")),
        "empty": bool(payload.get("empty")),
    }


def harvest_work_pages(
    exec_cmd: str,
    items: Sequence[Dict[str, Any]],
    timeout: int = 60,
    wait: float = 6.0,
    retries: int = 2,
    on_progress=None,
) -> List[Dict[str, Any]]:
    """**清单驱动**逐条打开作品页 ⇒ 取元数据（正文/赞数/日期/作者）。

    这是**独立于主页限流**的第二条入口：主页 `aweme/post` 被风控时，作品页照样渲染。
    只读页面已渲染的内容，不重发任何带签名的请求。
    """
    out: List[Dict[str, Any]] = []
    aborted = False
    for it in items:
        if aborted:
            break
        vid = str(it.get("id") or "")
        if not vid:
            continue
        kind = str(it.get("kind") or "video")
        rec: Dict[str, Any] = {"id": vid, "kind": kind, "status": "FAIL", "detail": ""}
        for attempt in range(max(1, retries)):
            try:
                # 导航的返回值不是 JSON（是那个 URL）⇒ 不按 JSON 解析
                run_js(exec_cmd, GOTO_WORK_JS.format(kind=kind, id=vid), timeout,
                       expect_json=False)
            except CaptureError as e:
                rec["detail"] = f"[{e.category}] {e}"
                if e.category == "网络错":
                    # 浏览器通道断了（页面目标消失）⇒ 后面每条都会失败 ⇒ **立即停**
                    rec["status"] = "ABORT"
                    rec["detail"] = f"[通道断] {e} —— 浏览器目标消失，剩余条目未尝试"
                    aborted = True
                    break
                continue
            time.sleep(max(1.0, wait))
            try:
                payload = run_js(exec_cmd, WORK_PAGE_JS, timeout)
            except CaptureError as e:
                rec["detail"] = f"[{e.category}] {e}"
                if e.category == "网络错":
                    rec["status"] = "ABORT"
                    rec["detail"] = f"[通道断] {e} —— 浏览器目标消失，剩余条目未尝试"
                    aborted = True
                    break
                continue
            try:
                info = parse_work_page(payload)
            except ParseError as e:
                rec["detail"] = f"[解析错] {e}"
                continue
            if info["err"]:
                rec["detail"] = "[风控] 作品页显示服务异常/验证"
                continue
            if info["empty"] and not info["desc"]:
                rec["detail"] = "[内容空] 作品页没有 meta description"
                continue
            rec.update({
                "status": "OK",
                "detail": info["likes_desc"] or "无赞数",
                "title": info["title"],
                "desc": info["desc"],
                "likes": info["likes"],
                "likes_desc": info["likes_desc"],
                "published_at": info["published_at"],
                "author": info["author"],
            })
            break
        out.append(rec)
        if on_progress is not None:
            on_progress(rec)
    return out


def merge_work_pages(manifest: Dict[str, Any], records: Sequence[Dict[str, Any]]) -> Dict[str, Any]:
    """把作品页取到的元数据**合并**进清单（已存在的字段优先保留清单里的）。

    只**补空缺**：清单里已有正文/赞数就不覆盖 ⇒ 幂等、可反复跑。
    """
    items = manifest.get("items")
    if not isinstance(items, list):
        return manifest
    by_id = {str(it.get("id")): it for it in items if isinstance(it, dict) and it.get("id")}
    for rec in records:
        if rec.get("status") != "OK":
            continue
        it = by_id.get(str(rec.get("id")))
        if it is None:
            items.append({
                "id": rec.get("id"),
                "kind": rec.get("kind", "video"),
                "url": f"https://www.douyin.com/{rec.get('kind','video')}/{rec.get('id')}",
                "desc": rec.get("desc", ""),
                "likes_desc": rec.get("likes_desc", ""),
                "likes": rec.get("likes"),
                "pinned": False,
                "title": rec.get("title", ""),
                "published_at": rec.get("published_at", ""),
            })
            continue
        # kind 必须**补齐**：旧清单（2026-10-20）没有 kind 字段 ⇒ 合并后仍缺
        #    ⇒ 下游（音轨采集）就没法判断「这条该不该有媒体轨」。
        if not it.get("kind"):
            it["kind"] = rec.get("kind", "video")
        if not it.get("url"):
            it["url"] = f"https://www.douyin.com/{it.get('kind','video')}/{it.get('id')}"
        if not (it.get("desc") or "").strip() and rec.get("desc"):
            it["desc"] = rec["desc"]
        if not it.get("likes_desc") and rec.get("likes_desc"):
            it["likes_desc"] = rec["likes_desc"]
            it["likes"] = rec.get("likes")
        if not it.get("title") and rec.get("title"):
            it["title"] = rec["title"]
        if not it.get("published_at") and rec.get("published_at"):
            it["published_at"] = rec["published_at"]
    manifest["items"] = items
    manifest["captured"] = len(items)
    # kind 兜底：任何一条都**必须**有 kind（下游靠它判断「有没有媒体轨」）
    for it in items:
        if not isinstance(it, dict):
            continue
        if not it.get("kind"):
            url = str(it.get("url") or "")
            it["kind"] = "note" if "/note/" in url else "video"
    total = manifest.get("total_on_profile")
    if total is not None:
        try:
            manifest["missing"] = max(0, int(total) - len(items))
        except (TypeError, ValueError):
            pass
    return manifest


def build_manifest(
    cards: Sequence[Dict[str, Any]],
    meta: Dict[str, Any],
    page_url: str,
    fetched_at: str,
    existing: Optional[Dict[str, Any]] = None,
    capture_method: str = "",
) -> Dict[str, Any]:
    """把作品清单写成**可续采的清单**（JSON）。

    **合并语义**：已存在的条目按 id 保留并**只补字段**（不丢历史）⇒
    重复采集是**幂等**的，且中断后重跑能续上（这正是「断点续采」要求的形状）。
    """
    base: Dict[str, Any] = dict(existing) if isinstance(existing, dict) else {}
    prev_items: Dict[str, Dict[str, Any]] = {}
    for it in base.get("items") or []:
        if isinstance(it, dict) and it.get("id"):
            prev_items[str(it["id"])] = it

    items: List[Dict[str, Any]] = []
    for card in cards:
        vid = str(card.get("id") or "")
        if not vid:
            continue
        kind = card.get("kind") or "video"
        prev = prev_items.get(vid, {})
        entry = dict(prev)
        entry.update({
            "id": vid,
            "kind": kind,
            "url": f"https://www.douyin.com/{kind}/{vid}",
            "likes_desc": card.get("likes") or prev.get("likes_desc") or "",
            "likes": parse_likes(card.get("likes")) if card.get("likes") else prev.get("likes"),
            "pinned": bool(card.get("pinned")),
            "desc": card.get("desc") or prev.get("desc") or "",
        })
        entry.setdefault("first_seen", fetched_at)
        entry["last_seen"] = fetched_at
        items.append(entry)

    total = meta.get("total")
    base.update({
        "creator": meta.get("author") or base.get("creator") or "",
        "profile": page_url or base.get("profile") or "",
        "captured_at": fetched_at,
        "total_on_profile": total if total is not None else base.get("total_on_profile"),
        "captured": len(items),
        "capture_method": capture_method or base.get("capture_method") or "",
        "items": items,
    })
    base["missing"] = gap_of(len(items), base.get("total_on_profile"))
    return base


def build_report(
    cards: Sequence[Dict[str, Any]],
    meta: Dict[str, Any],
    page_url: str,
    fetched_at: str,
    manifest_path: str = "",
) -> str:
    """**汇总报告**：每条作品一行 ＋ 末尾一行缺口声明（机器可读 ＋ 人可读）。"""
    total = meta.get("total")
    total_text = str(total) if total is not None else "未知"
    n_video = sum(1 for c in cards if (c.get("kind") or "video") == "video")
    n_note = len(cards) - n_video
    lines: List[str] = []
    lines.append(f"# 抖音作品清单采集报告")
    lines.append(f"主页: {page_url}")
    lines.append(f"作者: {meta.get('author') or '未知'}")
    lines.append(f"抓取时间: {fetched_at}")
    if manifest_path:
        lines.append(f"清单文件: {manifest_path}")
    lines.append("")
    lines.append("## 逐条")
    for card in cards:
        kind = card.get("kind") or "video"
        flag = " [置顶]" if card.get("pinned") else ""
        desc = (card.get("desc") or "").split("\n", 1)[0].strip()
        lines.append(
            f"- {card.get('id')} | {kind} | 赞 {card.get('likes') or '未知'}{flag} | {desc}"
        )
    lines.append("")
    lines.append("## 汇总")
    lines.append(f"- 抓到 {len(cards)} / 共 {total_text}")
    lines.append(f"- 其中短视频 {n_video} 条 / 图文作品 {n_note} 条（图文无媒体轨）")
    missing = gap_of(len(cards), total)
    if missing:
        lines.append(f"- **缺口 {missing} 条**（页面未渲染/风控）—— 清单不完整，不得当抓全")
    else:
        lines.append("- 缺口 0 条 —— 清单完整")
    return "\n".join(lines) + "\n"


# ── 执行器调用 ─────────────────────────────────────────────────────────
def parse_exec_output(stdout: str) -> Any:
    """执行器 stdout ⇒ JSON 值。

    接受三种形态：裸值 / 信封 `{ok,value|error}` / 双重编码（值是 JSON 字符串）。
    不是 JSON ⇒ ParseError（**不**当空结果）。
    """
    text = (stdout or "").strip()
    if not text:
        raise ParseError("执行器 stdout 为空（没拿到 JSON）")
    try:
        value = json.loads(text)
    except json.JSONDecodeError as e:
        raise ParseError(f"执行器 stdout 不是 JSON: {e}; 片段: {text[:200]}") from e

    if isinstance(value, dict) and "ok" in value and ("value" in value or "error" in value):
        if not value.get("ok"):
            raise ExecError(f"执行器报错: {value.get('error') or value}")
        value = value.get("value")
    if isinstance(value, str):
        # 双重编码：值本身是 JSON 文本 ⇒ 再解一层
        try:
            value = json.loads(value)
        except json.JSONDecodeError:
            pass
    return value


def run_js(exec_cmd: str, js: str, timeout: int, expect_json: bool = True) -> Any:
    """把 JS 表达式交给执行器求值，返回 JSON 解析后的值。

    `expect_json=False`：**导航类** JS 的返回值不是 JSON
       （`location.href = '...'` 返回的是那个 URL 字符串）
       ⇒ 若按 JSON 解析会抛 ParseError ⇒ 导航**永远走不到下一步**。
       ⇒ 导航一律用 `expect_json=False`（只关心「有没有抛错」）。
    """
    try:
        argv = shlex.split(exec_cmd)
    except ValueError as e:
        raise ExecError(f"执行器命令解析失败: {e}") from e
    if not argv:
        raise ExecError("执行器命令为空（--exec-cmd 没给）")
    cmd = argv + [js]
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, check=False, timeout=timeout)
    except FileNotFoundError as e:
        raise ExecError(f"执行器不存在: {argv[0]}") from e
    except subprocess.TimeoutExpired as e:
        raise ExecError(f"执行器超时（{timeout}s）") from e
    except OSError as e:
        raise ExecError(f"执行器起不来: {e}") from e
    if proc.returncode != 0:
        raise ExecError(f"执行器退出码 {proc.returncode}: {proc.stderr.strip()[:400]}")
    if not expect_json:
        return proc.stdout.strip()
    return parse_exec_output(proc.stdout)


# ── CDP HTTP 端点（只读探测）──────────────────────────────────────────
def probe_cdp(port: int, page_url: str = "") -> List[Dict[str, Any]]:
    """读 `http://127.0.0.1:<port>/json/list` ⇒ 目标页列表（只读）。

    失败形态可区分：HTTP 码（HttpError）/ 连不上（ExecError）/ 不是 JSON（ParseError）。
    """
    url = f"http://127.0.0.1:{port}/json/list"
    try:
        with urllib.request.urlopen(url, timeout=CDP_TIMEOUT) as resp:
            raw = resp.read()
    except urllib.error.HTTPError as e:
        raise HttpError(f"HTTP {e.code} @ {url}") from e
    except urllib.error.URLError as e:
        raise ExecError(f"网络错: 连不上 CDP 端点 {url}: {e.reason}") from e
    except OSError as e:
        raise ExecError(f"网络错: 读 CDP 端点失败 {url}: {e}") from e
    try:
        data = json.loads(raw.decode("utf-8", "replace"))
    except json.JSONDecodeError as e:
        raise ParseError(f"CDP /json/list 不是 JSON: {e}") from e
    if not isinstance(data, list):
        raise ParseError(f"CDP /json/list 结构不认识: {type(data).__name__}")
    targets = [t for t in data if isinstance(t, dict)]
    if page_url:
        matched = [t for t in targets if page_url.split("?")[0] in str(t.get("url") or "")]
        if not matched:
            print(
                f"[nt-douyin-capture] WARN CDP 目标里没找到 {page_url}（共 {len(targets)} 个目标）",
                file=sys.stderr,
            )
        else:
            for t in matched:
                print(
                    "[nt-douyin-capture] CDP 目标: type={} id={} url={}".format(
                        t.get("type"), t.get("id"), t.get("url"),
                    ),
                    file=sys.stderr,
                )
    return targets


# ── 主流程 ──────────────────────────────────────────────────────────────
def capture_page(
    exec_cmd: str,
    page_url: str,
    *,
    warmup: int = 1,
    retries: int = 3,
    retry_delay: float = 5.0,
    timeout: int = 60,
    cdp_port: int = 0,
    domain: str = DEFAULT_DOMAIN,
    queue_path: Optional[Path] = None,
    dry_run: bool = False,
    manifest_path: Optional[Path] = None,
    report_path: Optional[Path] = None,
    capture_method: str = "",
    queue_only_new: bool = False,
) -> Dict[str, Any]:
    """打开/复用目标页 → 抓作品清单 → （可选）写队列 / 写清单 / 写报告。

    预热 + 重试：真实 Chrome 的第二次访问才会成功（首次访问在建立反爬 cookie）。
    抓不到 ⇒ 刷新 + 等 + 再抓；用完仍抓不到 ⇒ 抛 EmptyError（**不**产出空清单）。
    """
    if cdp_port:
        probe_cdp(cdp_port, page_url)

    for _ in range(max(0, warmup)):
        run_js(exec_cmd, RELOAD_JS, timeout)
        if retry_delay > 0:
            time.sleep(retry_delay)

    attempts = max(1, retries)
    reason = "未知"
    # 风控态 ⇒ 抛**专有**类别（不是"内容空"）⇒ 调用方能区分「服务端拒绝」与「结构失配」
    last_meta: Dict[str, Any] = {}
    for attempt in range(attempts):
        payload = run_js(exec_cmd, EXTRACT_JS, timeout)
        if payload is None:
            reason = "执行器返回空（页面可能还没准备好）"
        else:
            cards, meta = parse_cards(payload)
            last_meta = meta
            if cards:
                fetched_at = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
                row = build_row(cards, meta, domain, page_url, fetched_at)
                video_rows = build_video_rows(cards, meta, domain, page_url, fetched_at)

                # 旧清单（用于**合并**与「只写新增」判定）
                existing: Dict[str, Any] = {}
                if manifest_path is not None and manifest_path.exists():
                    try:
                        loaded = json.loads(manifest_path.read_text(encoding="utf-8"))
                        if isinstance(loaded, dict):
                            existing = loaded
                    except (OSError, json.JSONDecodeError):
                        existing = {}   # 清单坏了 ⇒ 当空清单重写（不静默合并垃圾）

                if queue_path is not None and not dry_run:
                    # 幂等写入：重跑不产生重复行（采集是可重跑的 ⇒ 队列会成倍膨胀）
                    seen = queue_keys(queue_path)
                    rows_to_write = video_rows
                    if queue_only_new:
                        # 只写**清单里原本没有**的作品 ⇒ 重采已知作品不会往晶体灌重复行
                        prev_ids = {
                            str(it.get("id"))
                            for it in (existing.get("items") or [])
                            if isinstance(it, dict) and it.get("id")
                        }
                        rows_to_write = [
                            r for r in video_rows
                            if (extract_aweme_id(str(r.get("url") or ""))[0] or "") not in prev_ids
                        ]
                    written = emit_rows_idempotent(rows_to_write, queue_path, seen)
                    written += emit_rows_idempotent([row], queue_path, seen)
                else:
                    written = 0

                # 清单（可续采 / 幂等合并）＋ 报告（逐条一行 + 缺口行）
                manifest = build_manifest(cards, meta, page_url, fetched_at, existing, capture_method)
                report = build_report(cards, meta, page_url, fetched_at, str(manifest_path or ""))
                if manifest_path is not None and not dry_run:
                    manifest_path.parent.mkdir(parents=True, exist_ok=True)
                    manifest_path.write_text(
                        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
                    )
                if report_path is not None and not dry_run:
                    report_path.parent.mkdir(parents=True, exist_ok=True)
                    report_path.write_text(report, encoding="utf-8")

                return {
                    "cards": cards,
                    "meta": meta,
                    "row": row,
                    "video_rows": video_rows,
                    "manifest": manifest,
                    "report": report,
                    "attempts": attempt + 1,
                    "written": written,
                    "missing": gap_of(len(cards), meta.get("total")),
                }
            reason = "页面停在反爬挑战页" if meta.get("challenge") else "页面里没找到作品卡"
            if meta.get("risk"):
                reason = "页面显示「服务异常，重新 刷新 拉取数据」（服务端风控态）"
        if attempt + 1 < attempts:
            run_js(exec_cmd, RELOAD_JS, timeout)
            if retry_delay > 0:
                time.sleep(retry_delay)

    if last_meta.get("risk"):
        raise RiskError(
            f"重试 {attempts} 次仍失败：页面处于**服务端风控态**"
            "（「服务异常，重新 刷新 拉取数据」）—— 不是选择器失配，重试无效；"
            "需换会话（真实 Chrome + 非 headless）/ 等风控窗口过去"
        )
    raise EmptyError(f"重试 {attempts} 次仍没抓到作品（{reason}）")


def emit_row(row: Dict[str, Any], queue_path: Path) -> Dict[str, Any]:
    """追加一行 `{url,title,content,domain}` 到 crawl_queue.jsonl。"""
    content = (row.get("content") or "").strip()
    if not content:
        raise EmptyError("清单内容为空 —— 拒绝写入队列")
    queue_path.parent.mkdir(parents=True, exist_ok=True)
    with queue_path.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(row, ensure_ascii=False) + "\n")
    return row


def queue_keys(queue_path: Optional[Path]) -> set:
    """队列里已有的 `(url, content)` 指纹集合（用于**幂等**写入）。

    为什么需要：采集是**可重跑**的（断点续采、端点间歇可用）⇒ 同一批作品会被
    反复抓到 ⇒ 若每次都追加，队列会**成倍膨胀**，晶体摄入也重复。
    ⇒ 写队列前先按 `(url, content)` 去重 ⇒ 重跑**不产生新行**。
    """
    keys: set = set()
    if queue_path is None or not queue_path.exists():
        return keys
    try:
        with queue_path.open(encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if not line:
                    continue
                try:
                    obj = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if isinstance(obj, dict):
                    keys.add((str(obj.get("url") or ""), str(obj.get("content") or "")))
    except OSError:
        return keys
    return keys


def emit_rows_idempotent(rows: Sequence[Dict[str, Any]], queue_path: Path, seen: set) -> int:
    """只写**没见过**的行（返回新写入行数）。"""
    written = 0
    for row in rows:
        key = (str(row.get("url") or ""), str(row.get("content") or ""))
        if key in seen:
            continue
        emit_row(row, queue_path)
        seen.add(key)
        written += 1
    return written


# ── 自检（合成夹具 + 假执行器；死/活两态都必须判对）────────────────────
def _fake_payload() -> Dict[str, Any]:
    """合成载荷：16 条作品（15 视频 + **1 图文 `/note/`**）+ 3 条页脚推荐 + 1 条重复项；
    页面自称共 36 条。

    图文作品（`/note/`）必须被当成**作品**收下 —— 2026-10-20 的旧实现只认 `/video/`
    ⇒ 结构性丢掉 8/36 条（实测）。
    """
    cards: List[Dict[str, Any]] = []
    for i in range(1, 16):
        cards.append({
            "href": f"/video/{7300000000000000000 + i}",
            "kind": "video",
            "desc": f"作品描述第{i}条",
            "likes": f"{i}.{i}万",
            "pinned": i == 1,
            "in_footer": False,
        })
    cards.append({
        "href": "/note/7300000000000000099",
        "kind": "note",
        "desc": "图文作品第1条（/note/）",
        "likes": "788",
        "pinned": False,
        "in_footer": False,
    })
    for j in range(3):
        cards.append({
            "href": f"/video/{7400000000000000000 + j}",
            "kind": "video",
            "desc": "页脚热门推荐",
            "likes": "999",
            "pinned": False,
            "in_footer": True,
        })
    cards.append({
        "href": "/video/7300000000000000001",
        "kind": "video",
        "desc": "作品描述第1条（重复）",
        "likes": "1.1万",
        "pinned": False,
        "in_footer": False,
    })
    return {
        "url": "https://www.douyin.com/user/MS4wLjABAAAA",
        "title": "小凌 - 抖音",
        "author": "小凌",
        "challenge": False,
        "total": 36,
        "cards": cards,
    }


_FAKE_EXEC_TEMPLATE = '''#!/usr/bin/env python3
"""自检用的假执行器：把 argv[1] 的 JS 表达式分类后回一份合成载荷。"""
import json
import os
import sys

JS = sys.argv[1] if len(sys.argv) > 1 else ""
STATE = os.environ.get("NTD_FAKE_STATE", "")
MODE = os.environ.get("NTD_FAKE_MODE", "full")
PAYLOAD = json.loads(r\'\'\'{payload}\'\'\')

count = 0
if STATE:
    try:
        with open(STATE, encoding="utf-8") as fh:
            count = int((fh.read() or "0").strip() or "0")
    except (OSError, ValueError):
        count = 0
    try:
        with open(STATE, "w", encoding="utf-8") as fh:
            fh.write(str(count + 1))
    except OSError:
        pass

if "location.reload" in JS:
    print(json.dumps({{"ok": True, "value": {{"reloading": True}}}}))
    raise SystemExit(0)

# 导航类 JS 的返回值**不是 JSON**（是 URL 字符串）⇒ 工具必须不按 JSON 解析它
# （判据要精确：`location.href = ` 是**赋值**；EXTRACT_JS 里只有读取 `location.href`）
if "location.href = " in JS:
    print("https://www.douyin.com/video/7300000000000000001")
    raise SystemExit(0)

# 作品页元数据
if "meta[name=" in JS:
    print(json.dumps({{"ok": True, "value": {{
        "url": "https://www.douyin.com/video/7300000000000000001",
        "title": "作品描述第1条",
        "desc": "作品描述第1条",
        "likes": "11",
        "date": "20260101",
        "author": "小凌的创造者",
        "err": False, "empty": False}}}}))
    raise SystemExit(0)

if MODE == "garbage":
    print("this is not json at all")
    raise SystemExit(0)

if MODE == "empty" or (MODE == "retry" and count < 1):
    print(json.dumps({{"ok": True, "value": {{
        "url": "https://www.douyin.com/user/MS4wLjABAAAA",
        "title": "挑战页", "challenge": True, "total": 36, "cards": []}}}}))
    raise SystemExit(0)

if MODE == "risk":
    print(json.dumps({{"ok": True, "value": {{
        "url": "https://www.douyin.com/user/MS4wLjABAAAA",
        "title": "小凌的创造者的抖音 - 抖音",
        "author": "小凌的创造者", "challenge": False, "risk": True,
        "total": 36, "cards": []}}}}))
    raise SystemExit(0)

print(json.dumps({{"ok": True, "value": PAYLOAD}}, ensure_ascii=False))
'''


def _write_fake_exec(tmp: Path) -> str:
    """把假执行器写进临时目录，返回它的命令行。"""
    script = tmp / "fake_exec.py"
    script.write_text(
        _FAKE_EXEC_TEMPLATE.format(payload=json.dumps(_fake_payload(), ensure_ascii=False)),
        encoding="utf-8",
    )
    return f"{sys.executable} {script}"


def _selftest() -> int:
    """合成夹具自检（用假执行器 ⇒ 不碰浏览器、不联网）。

    活态：16 条作品（15 视频 + 1 图文，共 36）⇒ 页脚被排除、重复被去重、缺口 20 **如实报告**。
    死态：抓到 0 条 / 输出不是 JSON / 执行器不存在 / CDP 端点回 500
          ⇒ 全部必须报错，且**不写队列**。
    """
    results: List[Tuple[str, bool, str]] = []
    tmp = Path(tempfile.mkdtemp(prefix="ntdc-selftest-"))
    exec_cmd = _write_fake_exec(tmp)

    def run_mode(mode: str, argv_extra: Optional[List[str]] = None) -> Tuple[int, Path]:
        queue = tmp / f"q_{mode}.jsonl"
        if queue.exists():
            queue.unlink()
        os.environ["NTD_FAKE_MODE"] = mode
        os.environ["NTD_FAKE_STATE"] = str(tmp / f"state_{mode}.txt")
        try:
            # 自检输出保持干净 ⇒ 把 CLI 的 stdout/stderr 收进缓冲
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                code = main([
                    "--exec-cmd", exec_cmd,
                    "--page-url", "https://www.douyin.com/user/MS4wLjABAAAA",
                    "--queue", str(queue),
                    "--warmup", "0",
                    "--retries", "3",
                    "--retry-delay", "0",
                ] + (argv_extra or []))
        finally:
            os.environ.pop("NTD_FAKE_MODE", None)
            os.environ.pop("NTD_FAKE_STATE", None)
        return code, queue

    # ── 活态：抓到 16 / 共 36（页脚排除 + 去重 + 缺口如实报告）──
    try:
        problems: List[str] = []
        code, queue = run_mode("full")
        lines = [l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()] \
            if queue.exists() else []
        # 队列 = 每条作品一行（N 行）＋ 汇总行（1 行）⇒ N+1
        if len(lines) != 17:
            problems.append(f"队列应有 16 条作品行 + 1 汇总行 = 17 行，实际 {len(lines)}")
        # 每条作品行必须自带 url（指向该作品）与描述正文 ⇒ 独立可检索
        vids = set()
        note_urls = set()
        for l in lines:
            obj = json.loads(l)
            u = obj.get("url", "")
            if "/video/" in u or "/note/" in u:
                vids.add(u)
                if "/note/" in u:
                    note_urls.add(u)
                if not obj.get("content", "").strip():
                    problems.append(f"作品行内容为空: {u}")
        if len(vids) != 16:
            problems.append(f"应有 16 个作品 url，实际 {len(vids)}")
        # 图文作品（/note/）必须**单独**占一行 ⇒ 少了它就是旧缺陷复发
        if len(note_urls) != 1:
            problems.append(f"图文作品 /note/ 没被收进清单（应有 1 条，实际 {len(note_urls)}）")
        # 汇总行必须保留缺口声明（拆行不许把缺口弄丢）
        if not any("缺口" in l for l in lines):
            problems.append("拆成多行后丢了缺口声明")
        # 拆成多行后，**汇总行**才是缺口声明的载体 ⇒ 断言必须看汇总行，
        #    不能只看第一行（第一行现在是某条作品的描述）。
        objs = [json.loads(l) for l in lines]
        for obj in objs:
            for key in ("url", "title", "content", "domain"):
                if key not in obj:
                    problems.append(f"缺字段 {key}")
            if obj.get("domain") != "douyin":
                problems.append(f"domain 不对: {obj.get('domain')}")
        summary = next((o for o in objs if "抓到" in o.get("content", "")), None)
        if summary is None:
            problems.append("没有汇总行（缺口声明的载体丢了）")
        elif "抓到 16 / 共 36" not in summary.get("content", ""):
            problems.append(
                f"汇总行没写清「抓到 16 / 共 36」: {summary.get('content', '')[:120]}"
            )
        summary_content = summary.get("content", "") if summary else ""
        all_content = "\n".join(o.get("content", "") for o in objs)
        if "缺口 20" not in summary_content:
            problems.append("汇总行没如实报告缺口 20")
        if "图文作品 1 条" not in summary_content:
            problems.append("汇总行没区分图文作品（短视频 15 / 图文 1）")
        if "页脚热门推荐" in all_content:
            problems.append("页脚热门推荐混进了清单")
        if "7400000000000000000" in all_content:
            problems.append("重复作品没去重")
        if all_content.count("7300000000000000001") != 1:
            problems.append("作品 7300000000000000001 没恰好出现 1 次")
        if "作品描述第1条" not in all_content:
            problems.append(f"作品描述正文丢了: {all_content[:200]}")
        if code != EXIT_PARTIAL:
            problems.append(f"有缺口时退出码应为 2，实际 {code}")
        results.append(("活态：抓到 16/共 36，页脚排除 + 去重 + 图文作品 + 缺口如实报告",
                        not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：抓到 16/共 36，页脚排除 + 去重 + 图文作品 + 缺口如实报告", False, f"异常 {e!r}"))

    # ── 纯逻辑：载荷解析（页脚排除 / 去重 / id 提取 / 图文形态）──
    try:
        problems = []
        cards, meta = parse_cards(_fake_payload())
        if len(cards) != 16:
            problems.append(f"应解析出 16 条作品，实际 {len(cards)}")
        if any(c["id"].startswith("7400") for c in cards):
            problems.append("页脚推荐没被排除")
        if meta.get("total") != 36:
            problems.append(f"总数解析不对: {meta.get('total')}")
        if extract_vid("/video/7300000000000000001?x=1") != "7300000000000000001":
            problems.append("extract_vid 不对")
        if extract_vid("/note/123") != "":
            problems.append("extract_vid 只认视频（/note/ 应为空）")
        # 图文形态提取（变异证据：把 extract_aweme_id 里的 "/note/" 去掉 ⇒ 本断言变红）
        if extract_aweme_id("/note/7683499731745715290") != ("7683499731745715290", "note"):
            problems.append("extract_aweme_id 没认出图文作品")
        if extract_aweme_id("//www.douyin.com/video/123?x=1") != ("123", "video"):
            problems.append("extract_aweme_id 没认出视频作品")
        if extract_aweme_id("/user/abc") != ("", ""):
            problems.append("非作品链接不该有 id")
        kinds = {c["kind"] for c in cards}
        if kinds != {"video", "note"}:
            problems.append(f"kind 分类不对: {kinds}")
        results.append(("纯逻辑：载荷解析（页脚排除 / 去重 / id 提取 / 图文形态）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：载荷解析（页脚排除 / 去重 / id 提取 / 图文形态）", False, f"异常 {e!r}"))

    # ── 死态：抓到 0 条 ⇒ 必须报错且不写队列 ──
    try:
        problems = []
        code, queue = run_mode("empty")
        if code != EXIT_ALL_FAILED:
            problems.append(f"空结果退出码应为 1，实际 {code}")
        if queue.exists() and queue.read_text(encoding="utf-8").strip():
            problems.append("空结果却写了队列（守卫失效）")
        # 直接钉住 validate_capture：主流程里 0 条在**进 build_row 之前**就被
        # 挡掉了 ⇒ 只测主流程测不到这道兜底守卫（去掉它照样绿 ⇒ 判据假绿）。
        guard_raised = False
        try:
            validate_capture([], "任意内容")
        except EmptyError:
            guard_raised = True
        if not guard_raised:
            problems.append("validate_capture 放行了 0 条作品（兜底守卫失效）")
        build_raised = False
        try:
            build_row([], {"total": 36}, "douyin", "https://example.com/u", "2026-10-20T00:00:00Z")
        except EmptyError:
            build_raised = True
        if not build_raised:
            problems.append("build_row 给 0 条作品产出了行（兜底守卫失效）")
        results.append(("死态：抓到 0 条必须报错且不污染队列", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：抓到 0 条必须报错且不污染队列", False, f"异常 {e!r}"))

    # ── 死态：风控态 ⇒ 必须报「风控」类别（不是「内容空」）──
    try:
        problems = []
        code, queue = run_mode("risk")
        if code != EXIT_ALL_FAILED:
            problems.append(f"风控态退出码应为 1，实际 {code}")
        if queue.exists() and queue.read_text(encoding="utf-8").strip():
            problems.append("风控态却写了队列")
        raised = ""
        os.environ["NTD_FAKE_MODE"] = "risk"
        os.environ["NTD_FAKE_STATE"] = str(tmp / "state_risk_direct.txt")
        try:
            capture_page(exec_cmd, "https://www.douyin.com/user/MS4wLjABAAAA",
                         warmup=0, retries=2, retry_delay=0.0, timeout=30)
        except RiskError as e:
            raised = e.category
        except EmptyError:
            raised = "内容空"
        finally:
            os.environ.pop("NTD_FAKE_MODE", None)
            os.environ.pop("NTD_FAKE_STATE", None)
        if raised != "风控":
            problems.append(f"风控态的错误类别不对（应是「风控」，实际 {raised!r}）")
        results.append(("死态：风控态 ⇒ 报「风控」类别（可区分）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：风控态 ⇒ 报「风控」类别（可区分）", False, f"异常 {e!r}"))

    # ── 死态：执行器输出不是 JSON ⇒ 解析错 ──
    try:
        problems = []
        code, queue = run_mode("garbage")
        if code != EXIT_ALL_FAILED:
            problems.append(f"坏输出退出码应为 1，实际 {code}")
        if queue.exists() and queue.read_text(encoding="utf-8").strip():
            problems.append("坏输出却写了队列")
        results.append(("死态：执行器输出不是 JSON ⇒ 解析错且不写队列", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：执行器输出不是 JSON ⇒ 解析错且不写队列", False, f"异常 {e!r}"))

    # ── 死态：执行器不存在 ⇒ 网络错 ──
    try:
        problems = []
        raised = False
        try:
            run_js("/definitely/not/exec/here", "1+1", 5)
        except ExecError:
            raised = True
        if not raised:
            problems.append("执行器不存在却没报错")
        results.append(("死态：执行器不存在 ⇒ 网络错", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：执行器不存在 ⇒ 网络错", False, f"异常 {e!r}"))

    # ── 死态：CDP HTTP 端点回 500 ⇒ HTTP 码错 ──
    try:
        problems = []
        class _Boom(http.server.BaseHTTPRequestHandler):
            def do_GET(self):  # noqa: N802
                self.send_response(500)
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, *args):  # noqa: D102
                pass

        srv = http.server.HTTPServer(("127.0.0.1", 0), _Boom)
        th = threading.Thread(target=srv.serve_forever, daemon=True)
        th.start()
        try:
            raised = False
            try:
                probe_cdp(srv.server_address[1], "")
            except HttpError:
                raised = True
            if not raised:
                problems.append("HTTP 500 却没报 HTTP 码错")
        finally:
            srv.shutdown()
            srv.server_close()
        results.append(("死态：CDP 端点回 500 ⇒ HTTP 码错", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：CDP 端点回 500 ⇒ HTTP 码错", False, f"异常 {e!r}"))

    # ── 死态：CDP 端点连不上 ⇒ 网络错 ──
    try:
        problems = []
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
        s.close()
        raised = False
        try:
            probe_cdp(port, "")
        except ExecError:
            raised = True
        if not raised:
            problems.append("连不上 CDP 端点却没报网络错")
        results.append(("死态：CDP 端点连不上 ⇒ 网络错", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：CDP 端点连不上 ⇒ 网络错", False, f"异常 {e!r}"))

    # ── 活态：预热 + 重试（第一次空、第二次有货 ⇒ 必须成功）──
    try:
        problems = []
        queue = tmp / "q_retry.jsonl"
        if queue.exists():
            queue.unlink()
        state = tmp / "state_retry2.txt"
        if state.exists():
            state.unlink()
        os.environ["NTD_FAKE_MODE"] = "retry"
        os.environ["NTD_FAKE_STATE"] = str(state)
        try:
            res = capture_page(
                exec_cmd, "https://www.douyin.com/user/MS4wLjABAAAA",
                warmup=0, retries=3, retry_delay=0.0, timeout=30,
                queue_path=queue, dry_run=False,
            )
        finally:
            os.environ.pop("NTD_FAKE_MODE", None)
            os.environ.pop("NTD_FAKE_STATE", None)
        if len(res.get("cards", [])) != 16:
            problems.append(f"重试后应拿到 16 条，实际 {len(res.get('cards', []))}")
        if res.get("attempts", 0) < 2:
            problems.append(f"应至少试了 2 次，实际 {res.get('attempts')}")
        if not queue.exists():
            problems.append("重试成功后没写队列")
        results.append(("活态：预热 + 重试（首次空 ⇒ 重试后拿到 16 条）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：预热 + 重试（首次空 ⇒ 重试后拿到 16 条）", False, f"异常 {e!r}"))

    # ── 活态：清单合并（幂等 ＋ 续采）──
    try:
        problems = []
        manifest_path = tmp / "manifest.json"
        report_path = tmp / "report.md"
        argv = [
            "--exec-cmd", exec_cmd,
            "--page-url", "https://www.douyin.com/user/MS4wLjABAAAA",
            "--queue", str(tmp / "q_manifest.jsonl"),
            "--warmup", "0", "--retries", "2", "--retry-delay", "0",
            "--manifest", str(manifest_path),
            "--report", str(report_path),
        ]
        os.environ["NTD_FAKE_MODE"] = "full"
        try:
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                main(argv)
            first = json.loads(manifest_path.read_text(encoding="utf-8"))
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                main(argv)   # 跑第二次 ⇒ 必须**幂等**（不重复、不丢字段）
            second = json.loads(manifest_path.read_text(encoding="utf-8"))
        finally:
            os.environ.pop("NTD_FAKE_MODE", None)
        if len(first.get("items", [])) != 16:
            problems.append(f"清单应有 16 条，实际 {len(first.get('items', []))}")
        if len(second.get("items", [])) != 16:
            problems.append(f"清单重跑后条目数变了（不幂等）: {len(second.get('items', []))}")
        if second.get("captured") != 16:
            problems.append(f"清单 captured 不对: {second.get('captured')}")
        if second.get("missing") != 20:
            problems.append(f"清单 missing 不对: {second.get('missing')}")
        kinds = {it.get("kind") for it in second.get("items", [])}
        if "note" not in kinds:
            problems.append("清单里没有图文作品的 kind")
        if not report_path.exists():
            problems.append("没写汇总报告")
        else:
            rtext = report_path.read_text(encoding="utf-8")
            if "抓到 16 / 共 36" not in rtext:
                problems.append("报告没写清「抓到 16 / 共 36」")
            if "缺口 20 条" not in rtext:
                problems.append("报告没写缺口行")
            if rtext.count("\n- 7300000000000000") < 16:
                problems.append("报告没逐条一行")
        results.append(("活态：清单合并幂等 ＋ 报告逐条一行/缺口行", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：清单合并幂等 ＋ 报告逐条一行/缺口行", False, f"异常 {e!r}"))

    # ── 活态：--queue-only-new 只写新增作品（不往晶体灌重复行）──
    try:
        problems = []
        manifest_path = tmp / "manifest_new.jsonl.json"
        queue = tmp / "q_onlynew.jsonl"
        for p in (manifest_path, queue):
            if p.exists():
                p.unlink()
        # 先采一次 ⇒ 清单 16 条、队列 17 行
        os.environ["NTD_FAKE_MODE"] = "full"
        base_argv = [
            "--exec-cmd", exec_cmd,
            "--page-url", "https://www.douyin.com/user/MS4wLjABAAAA",
            "--queue", str(queue),
            "--warmup", "0", "--retries", "2", "--retry-delay", "0",
            "--manifest", str(manifest_path),
        ]
        try:
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                main(base_argv)
            first_rows = len([l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()])
            # 再采一次 ＋ --queue-only-new ⇒ 队列**不应新增**作品行（只有汇总行可能变）
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                main(base_argv + ["--queue-only-new"])
            second_rows = len([l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()])
        finally:
            os.environ.pop("NTD_FAKE_MODE", None)
        if first_rows != 17:
            problems.append(f"首采队列应有 17 行，实际 {first_rows}")
        if second_rows > first_rows:
            problems.append(f"--queue-only-new 仍往队列灌了重复行（{first_rows} → {second_rows}）")
        # 清单本身仍要是 16 条（只写新增**不等于**只留新增）
        m = json.loads(manifest_path.read_text(encoding="utf-8"))
        if len(m.get("items", [])) != 16:
            problems.append(f"清单条目数不对: {len(m.get('items', []))}")
        results.append(("活态：--queue-only-new 不灌重复行", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：--queue-only-new 不灌重复行", False, f"异常 {e!r}"))

    # ── 纯逻辑：作品页元数据解析 + 合并（幂等）──
    try:
        problems = []
        payload = {
            "url": "https://www.douyin.com/note/7683499731745715290",
            "title": "小凌在黑暗地方别怕 爸爸很快把你带出来#",
            "desc": "小凌在黑暗地方别怕\n爸爸很快把你带出来#",
            "likes": "788",
            "date": "20260909",
            "author": "小凌的创造者",
            "err": False,
            "empty": False,
        }
        info = parse_work_page(payload)
        if info.get("likes") != 788:
            problems.append(f"赞数没解析成 int: {info.get('likes')}")
        if info.get("published_at") != "20260909":
            problems.append(f"发布日期不对: {info.get('published_at')}")
        if "20260909" in info.get("desc", ""):
            problems.append("正文里混进了发布日期尾句")
        if info.get("author") != "小凌的创造者":
            problems.append(f"作者不对: {info.get('author')}")
        # 结构不认识 ⇒ ParseError（不当「没描述」）
        raised = False
        try:
            parse_work_page({"foo": 1})
        except ParseError:
            raised = True
        if not raised:
            problems.append("结构不认识时应当报 ParseError")
        # 合并：只补空缺 ⇒ 幂等
        man = {"items": [{"id": "1", "kind": "note", "desc": "", "likes_desc": "", "likes": None}]}
        recs = [{"id": "1", "kind": "note", "status": "OK", "desc": "正文", "likes": 5,
                 "likes_desc": "5", "title": "T", "published_at": "20260101"}]
        m1 = merge_work_pages(json.loads(json.dumps(man)), recs)
        m2 = merge_work_pages(json.loads(json.dumps(m1)), recs)
        if m1["items"][0].get("desc") != "正文":
            problems.append("合并没补上正文")
        if m1["items"][0].get("likes") != 5:
            problems.append("合并没补上赞数")
        if json.dumps(m1, ensure_ascii=False, sort_keys=True) != json.dumps(m2, ensure_ascii=False, sort_keys=True):
            problems.append("合并不幂等（重跑会变）")
        # 报告：逐条一行 + 缺口行
        rep = build_work_page_report({
            "items": [
                {"id": "1", "kind": "video", "desc": "正文", "likes_desc": "5", "published_at": "20260101"},
                {"id": "2", "kind": "video", "desc": "", "likes_desc": "", "published_at": ""},
            ],
            "total_on_profile": 2,
        }, [{"id": "2", "kind": "video", "status": "FAIL", "detail": "[风控] x"}])
        per_item = rep.split("## 逐条", 1)[1].split("## 汇总", 1)[0]
        n_lines = sum(1 for ln in per_item.splitlines() if ln.startswith("- "))
        if n_lines != 2:
            problems.append(f"报告没逐条一行（数到 {n_lines}）")
        if "缺口 1 条" not in rep:
            problems.append("报告没写缺口行")
        if "已取到完整元数据（正文/赞数/日期）**1 / 2**" not in rep:
            problems.append("报告没写清已取到几条")
        results.append(("纯逻辑：作品页解析 + 合并幂等 + 报告", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：作品页解析 + 合并幂等 + 报告", False, f"异常 {e!r}"))

    # ── 活态：作品页模式（清单驱动 + 导航返回值不是 JSON 的坑）──
    try:
        problems = []
        manifest_path = tmp / "manifest_wp.json"
        report_path = tmp / "report_wp.md"
        for p in (manifest_path, report_path):
            if p.exists():
                p.unlink()
        # 先放一条清单（作品页模式以清单为驱动）
        manifest_path.write_text(json.dumps({
            "creator": "小凌的创造者", "total_on_profile": 36,
            "items": [{"id": "7300000000000000001", "kind": "video", "desc": ""},
                      {"id": "7300000000000000099", "kind": "note", "desc": ""}],
        }, ensure_ascii=False), encoding="utf-8")
        os.environ["NTD_FAKE_MODE"] = "full"
        try:
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                code = main([
                    "--exec-cmd", exec_cmd,
                    "--work-pages",
                    "--manifest", str(manifest_path),
                    "--report", str(report_path),
                    "--work-wait", "0",
                ])
        finally:
            os.environ.pop("NTD_FAKE_MODE", None)
        if code != EXIT_OK:
            problems.append(f"作品页模式退出码应为 0，实际 {code}")
        man = json.loads(manifest_path.read_text(encoding="utf-8"))
        if not man.get("work_pages_captured"):
            problems.append("清单没记下作品页抓到几条")
        # 正文被补上了（作品页路径）
        filled = [it for it in man.get("items", []) if (it.get("desc") or "").strip()]
        if len(filled) != 2:
            problems.append(f"作品页没把两条正文都补上（补了 {len(filled)} 条）")
        if not report_path.exists():
            problems.append("作品页模式没写报告")
        else:
            rtext = report_path.read_text(encoding="utf-8")
            if "缺口 0 条" not in rtext:
                problems.append("作品页报告的缺口行不对")
        results.append(("活态：作品页模式（清单驱动 + 导航返回值非 JSON）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：作品页模式（清单驱动 + 导航返回值非 JSON）", False, f"异常 {e!r}"))

    # ── 死态：用法错（缺 --exec-cmd / 缺 --page-url）──
    try:
        problems = []
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            if main(["--page-url", "https://example.com"]) != EXIT_USAGE:
                problems.append("缺 --exec-cmd 的用法错退出码不是 3")
            if main(["--exec-cmd", exec_cmd]) != EXIT_USAGE:
                problems.append("缺 --page-url 的用法错退出码不是 3")
        results.append(("死态：用法错（缺参数）退出码 3", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：用法错（缺参数）退出码 3", False, f"异常 {e!r}"))

    print("=== nt_douyin_capture --selftest ===")
    failed = 0
    for name, ok, detail in results:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(results) - failed}/{len(results)} 通过 ===")
    shutil.rmtree(tmp, ignore_errors=True)
    return 1 if failed else 0


def _run_work_pages(args: Any) -> int:
    """作品页模式：清单驱动 ⇒ 逐条取元数据 ⇒ 合并进清单 ⇒ 写逐条一行的报告。"""
    manifest_path = Path(args.manifest).expanduser() if args.manifest else None
    items: List[Dict[str, Any]] = []
    manifest: Dict[str, Any] = {}
    if manifest_path and manifest_path.exists():
        try:
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            manifest = {}
    if isinstance(manifest.get("items"), list):
        items = [it for it in manifest["items"] if isinstance(it, dict) and it.get("id")]
    if args.work_ids:
        # `--work-ids` = **只**处理这些 id（清单只用来定 kind 与作为输出目标）
        want = [x.strip() for x in args.work_ids.replace("\n", ",").split(",") if x.strip()]
        known = {str(it.get("id")): it for it in items}
        selected: List[Dict[str, Any]] = []
        for spec in want:
            # 支持 `id` 与 `id:kind`（kind 决定走 /video/ 还是 /note/）
            vid, _, kind = spec.partition(":")
            vid = vid.strip()
            kind = kind.strip() or str((known.get(vid) or {}).get("kind") or "video")
            if not vid:
                continue
            selected.append({"id": vid, "kind": kind})
        items = selected
    if not items:
        print("[nt-douyin-capture] 作品页模式需要 --manifest（已有清单）或 --work-ids",
              file=sys.stderr)
        return EXIT_USAGE

    def progress(rec: Dict[str, Any]) -> None:
        print(
            "[nt-douyin-capture] {} {} {} {}".format(
                "✓" if rec.get("status") == "OK" else "✗",
                rec.get("id"), rec.get("status"), rec.get("detail") or "",
            ),
            file=sys.stderr,
        )

    records = harvest_work_pages(
        args.exec_cmd, items, timeout=args.timeout, wait=args.work_wait,
        retries=max(1, args.retries), on_progress=progress,
    )
    ok = sum(1 for r in records if r.get("status") == "OK")
    failed = len(records) - ok
    if manifest:
        manifest = merge_work_pages(manifest, records)
        manifest["captured_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        manifest["work_pages_captured"] = ok
        manifest["work_pages_failed"] = failed
        if manifest_path and not args.dry_run:
            manifest_path.parent.mkdir(parents=True, exist_ok=True)
            manifest_path.write_text(
                json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
            )
            print(f"[nt-douyin-capture] 清单已写入 {manifest_path}", file=sys.stderr)
    if args.report:
        rp = Path(args.report).expanduser()
        rp.parent.mkdir(parents=True, exist_ok=True)
        rp.write_text(build_work_page_report(manifest or {"items": []}, records), encoding="utf-8")
        print(f"[nt-douyin-capture] 报告已写入 {rp}", file=sys.stderr)
    print(f"[nt-douyin-capture] 作品页：成功 {ok} / 失败 {failed} / 共 {len(records)}", file=sys.stderr)
    return EXIT_OK if failed == 0 else (EXIT_PARTIAL if ok else EXIT_ALL_FAILED)


def build_work_page_report(
    manifest: Dict[str, Any],
    records: Sequence[Dict[str, Any]] = (),
) -> str:
    """作品页模式的汇总报告：**以清单的累积状态**为准（不是「本次跑了什么」）。

    为什么这样：采集是**可续采**的（端点间歇可用 ⇒ 一轮只拿到一部分）
    ⇒ 若报告只写「本轮结果」，那清单早就齐全时报告还在说「缺口 20 条」。
    ⇒ 报告 = 清单现状 ⇒ **跑几轮都一样地准**，且可反复重跑。
    """
    items = manifest.get("items") if isinstance(manifest, dict) else []
    if not isinstance(items, list):
        items = []
    fails = [r for r in records if r.get("status") in ("FAIL", "ABORT")]
    total = manifest.get("total_on_profile")
    with_desc = [it for it in items if (it.get("desc") or "").strip()]
    n_video = sum(1 for it in items if (it.get("kind") or "video") == "video")
    n_note = sum(1 for it in items if (it.get("kind") or "video") == "note")
    lines: List[str] = ["# 抖音作品页元数据采集报告", "", "## 逐条"]
    for it in items:
        desc = (it.get("desc") or "").split("\n", 1)[0].strip()
        lines.append(
            f"- {it.get('id')} | {it.get('kind') or 'video'} | "
            f"赞 {it.get('likes_desc') or '未知'} | {it.get('published_at') or '-'} | {desc}"
        )
    lines.append("")
    lines.append("## 汇总")
    lines.append(f"- 清单 {len(items)} 条：短视频 {n_video} / 图文 {n_note}"
                 + (f"（页面自称共 {total}）" if total is not None else ""))
    lines.append(f"- 已取到完整元数据（正文/赞数/日期）**{len(with_desc)} / {len(items)}**")
    if fails:
        lines.append(f"- 本轮失败 {len(fails)} 条"
                     + ("（浏览器通道断 ⇒ 已停手；重跑会续上）" if any(
                         r.get("status") == "ABORT" for r in fails) else ""))
    gap = len(items) - len(with_desc)
    if gap:
        lines.append(f"- **缺口 {gap} 条**（正文为空 ⇒ 没取到）—— 不得当抓全")
    else:
        lines.append("- 缺口 0 条")
    return "\n".join(lines) + "\n"


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(
        description="抖音主页作品清单抓取 → 晶体摄入队列（CDP 桥接层；浏览器驱动由上层提供）",
    )
    ap.add_argument("--exec-cmd", default="",
                    help="执行器命令（以 <js 表达式> 为唯一追加参数调用；stdout 视为求值结果的 JSON）")
    ap.add_argument("--page-url", default="", help="目标主页 URL（执行器已打开/将要打开的页面）")
    ap.add_argument("--cdp-port", type=int, default=0,
                    help="CDP HTTP 端口（给了就探 /json/list 校验浏览器与目标页；0 = 不探）")
    ap.add_argument("--queue", default=str(DEFAULT_QUEUE), help="摄入队列路径（默认 ~/.neotrix/crawl_queue.jsonl）")
    ap.add_argument("--domain", default=DEFAULT_DOMAIN, help=f"领域标签（默认 {DEFAULT_DOMAIN}）")
    ap.add_argument("--warmup", type=int, default=1,
                    help="预热次数（每次 reload + 等待；默认 1，因真实 Chrome 第二次访问才成功）")
    ap.add_argument("--retries", type=int, default=3, help="抓取重试次数（默认 3）")
    ap.add_argument("--retry-delay", type=float, default=5.0, help="每次重试前的等待秒（默认 5）")
    ap.add_argument("--timeout", type=int, default=60, help="执行器单次调用超时秒（默认 60）")
    ap.add_argument("--dry-run", action="store_true", help="只打印清单，不写队列")
    ap.add_argument("--manifest", default="",
                    help="作品清单 JSON 路径（**合并**写入：已有条目按 id 保留并补字段 ⇒ 幂等可续采）")
    ap.add_argument("--report", default="",
                    help="汇总报告路径（逐条一行 + 缺口行）")
    ap.add_argument("--capture-method", default="",
                    help="采集方式说明（写进清单的 capture_method）")
    ap.add_argument("--queue-only-new", action="store_true",
                    help="队列只写**清单里原本没有**的作品（重采已知作品不往晶体灌重复行）")
    ap.add_argument("--work-pages", action="store_true",
                    help="**作品页模式**：按清单逐条打开作品页取元数据"
                         "（正文/赞数/日期/作者）⇒ 独立于主页限流的第二条入口")
    ap.add_argument("--work-ids", default="",
                    help="作品页模式的 id 列表（逗号分隔；`id` 或 `id:kind`（kind=video/note）；"
                         "不给就用清单）")
    ap.add_argument("--work-wait", type=float, default=6.0, help="作品页模式每条等待秒数（默认 6）")
    ap.add_argument("--work-report-only", action="store_true",
                    help="**离线**只按清单现状写报告（不联网、不开浏览器）"
                         "⇒ 报告 = 清单的累积状态，随时可复现")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检（死/活两态）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    # ── 离线报告模式（不联网 ⇒ 不需要执行器）──
    if args.work_report_only:
        if not args.manifest:
            print("[nt-douyin-capture] --work-report-only 需要 --manifest", file=sys.stderr)
            return EXIT_USAGE
        mp = Path(args.manifest).expanduser()
        try:
            man = json.loads(mp.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as e:
            print(f"[nt-douyin-capture] 读清单失败: {e}", file=sys.stderr)
            return EXIT_ALL_FAILED
        rp = Path(args.report).expanduser() if args.report else None
        text = build_work_page_report(man)
        if rp:
            rp.parent.mkdir(parents=True, exist_ok=True)
            rp.write_text(text, encoding="utf-8")
            print(f"[nt-douyin-capture] 报告已写入 {rp}", file=sys.stderr)
        else:
            print(text)
        return EXIT_OK

    if not args.exec_cmd:
        ap.print_usage()
        print("[nt-douyin-capture] 需要 --exec-cmd <执行器命令>（或 --selftest）", file=sys.stderr)
        return EXIT_USAGE

    # ── 作品页模式（清单驱动 ＋ 独立于主页限流的入口）──
    if args.work_pages:
        return _run_work_pages(args)

    if not args.page_url:
        ap.print_usage()
        print("[nt-douyin-capture] 需要 --page-url <目标主页 URL>（或 --selftest）", file=sys.stderr)
        return EXIT_USAGE

    queue = None if args.dry_run else Path(args.queue).expanduser()
    manifest_path = Path(args.manifest).expanduser() if args.manifest else None
    report_path = Path(args.report).expanduser() if args.report else None
    try:
        res = capture_page(
            args.exec_cmd, args.page_url,
            warmup=args.warmup, retries=args.retries, retry_delay=args.retry_delay,
            timeout=args.timeout, cdp_port=args.cdp_port, domain=args.domain,
            queue_path=queue, dry_run=args.dry_run,
            manifest_path=manifest_path, report_path=report_path,
            capture_method=args.capture_method,
            queue_only_new=args.queue_only_new,
        )
    except CaptureError as e:
        print(f"[nt-douyin-capture] ERROR({e.category}): {e}", file=sys.stderr)
        return EXIT_ALL_FAILED
    except Exception as e:  # noqa: BLE001
        print(f"[nt-douyin-capture] ERROR(未预期): {e!r}", file=sys.stderr)
        return EXIT_ALL_FAILED

    cards = res["cards"]
    meta = res["meta"]
    print(res["row"]["content"])
    print(
        "[nt-douyin-capture] {}｜尝试 {} 次｜队列新增 {} 行｜{}".format(
            summarize(cards, meta), res["attempts"], res.get("written", 0),
            "已写入 " + str(queue) if queue else "--dry-run 未写队列",
        ),
        file=sys.stderr,
    )
    if manifest_path:
        print(f"[nt-douyin-capture] 清单已写入 {manifest_path}", file=sys.stderr)
    if report_path:
        print(f"[nt-douyin-capture] 报告已写入 {report_path}", file=sys.stderr)
    if res["missing"]:
        print(
            "[nt-douyin-capture] 注意：页面显示共 {} 条，本次只抓到 {} 条（缺口 {}）—— 清单不完整，不得当抓全。".format(
                meta.get("total"), len(cards), res["missing"],
            ),
            file=sys.stderr,
        )
        return EXIT_PARTIAL
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
