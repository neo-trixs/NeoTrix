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
  var m = body.match(/作品\s*([0-9][0-9,]*)/);
  if (m) { out.total = parseInt(String(m[1]).replace(/,/g, ''), 10); }
  var nick = document.querySelector(
    '.user-info-nickname, [data-e2e="user-info"] h1, [data-e2e="user-detail"] h1, h1');
  if (nick) { out.author = (nick.innerText || nick.textContent || '').trim(); }
  var nodes = document.querySelectorAll('a[href*="/video/"]');
  for (var i = 0; i < nodes.length; i++) {
    var a = nodes[i];
    var href = a.getAttribute('href') || '';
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
    out.cards.push({href: href, desc: desc, likes: likes, pinned: pinned, in_footer: inFooter});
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


# ── 纯逻辑：解析 / 去重 / 组装 ─────────────────────────────────────────
def extract_vid(href: str) -> str:
    """从 `/video/<id>` 链接里取数字 id（纯函数；取不到 ⇒ 空串）。"""
    marker = "/video/"
    idx = href.find(marker)
    if idx < 0:
        return ""
    tail = href[idx + len(marker):]
    vid = ""
    for ch in tail:
        if ch.isdigit():
            vid += ch
        else:
            break
    return vid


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
      - 非 `/video/` 链接丢弃
      - 按视频 id **去重**（保留首次出现）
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
        vid = extract_vid(href)
        if not vid:
            continue
        if vid in seen_ids:
            continue
        seen_ids.add(vid)
        cards.append({
            "id": vid,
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
    if missing:
        lines.append(
            f"注意：只抓到 {count}/{total}，缺口 {missing} 条"
            "（页面可能没滚到底，或中途触发风控）—— 这是不完整清单，不得当抓全。"
        )
    lines.append("")
    for card in cards[:MAX_LIST_ITEMS]:
        flag = " [置顶]" if card.get("pinned") else ""
        desc = card.get("desc") or "（无描述）"
        lines.append(f"{card['id']} | 赞 {card.get('likes') or '未知'}{flag} | {desc}")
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
    """
    rows: List[Dict[str, Any]] = []
    for card in cards:
        vid = card.get("id") or ""
        if not vid:
            continue
        desc = (card.get("desc") or "").strip()
        if not desc:
            continue
        flag = " [置顶]" if card.get("pinned") else ""
        likes = card.get("likes")
        head = desc.split("\n", 1)[0].strip()
        title = head[:60] if head else f"抖音作品 {vid}"
        content_lines = [desc]
        if likes:
            content_lines.append(f"（赞 {likes}{flag}）")
        if meta.get("author"):
            content_lines.append(f"作者：{meta['author']}")
        content_lines.append(f"抓取：{fetched_at}｜来源：{page_url}")
        rows.append({
            "url": f"https://www.douyin.com/video/{vid}",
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


def run_js(exec_cmd: str, js: str, timeout: int) -> Any:
    """把 JS 表达式交给执行器求值，返回 JSON 解析后的值。"""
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
) -> Dict[str, Any]:
    """打开/复用目标页 → 抓作品清单 → （可选）写队列。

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
    for attempt in range(attempts):
        payload = run_js(exec_cmd, EXTRACT_JS, timeout)
        if payload is None:
            reason = "执行器返回空（页面可能还没准备好）"
        else:
            cards, meta = parse_cards(payload)
            if cards:
                fetched_at = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
                row = build_row(cards, meta, domain, page_url, fetched_at)
                video_rows = build_video_rows(cards, meta, domain, page_url, fetched_at)
                if queue_path is not None and not dry_run:
                    for r in video_rows:
                        emit_row(r, queue_path)
                    emit_row(row, queue_path)   # 汇总行（保留缺口声明）
                return {
                    "cards": cards,
                    "meta": meta,
                    "row": row,
                    "video_rows": video_rows,
                    "attempts": attempt + 1,
                    "missing": gap_of(len(cards), meta.get("total")),
                }
            reason = "页面停在反爬挑战页" if meta.get("challenge") else "页面里没找到作品卡"
        if attempt + 1 < attempts:
            run_js(exec_cmd, RELOAD_JS, timeout)
            if retry_delay > 0:
                time.sleep(retry_delay)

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


# ── 自检（合成夹具 + 假执行器；死/活两态都必须判对）────────────────────
def _fake_payload() -> Dict[str, Any]:
    """合成载荷：15 条作品 + 3 条页脚推荐 + 1 条重复项；页面自称共 36 条。"""
    cards: List[Dict[str, Any]] = []
    for i in range(1, 16):
        cards.append({
            "href": f"/video/{7300000000000000000 + i}",
            "desc": f"作品描述第{i}条",
            "likes": f"{i}.{i}万",
            "pinned": i == 1,
            "in_footer": False,
        })
    for j in range(3):
        cards.append({
            "href": f"/video/{7400000000000000000 + j}",
            "desc": "页脚热门推荐",
            "likes": "999",
            "pinned": False,
            "in_footer": True,
        })
    cards.append({
        "href": "/video/7300000000000000001",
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

if MODE == "garbage":
    print("this is not json at all")
    raise SystemExit(0)

if MODE == "empty" or (MODE == "retry" and count < 1):
    print(json.dumps({{"ok": True, "value": {{
        "url": "https://www.douyin.com/user/MS4wLjABAAAA",
        "title": "挑战页", "challenge": True, "total": 36, "cards": []}}}}))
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

    活态：15 条作品（共 36）⇒ 页脚被排除、重复被去重、缺口 21 **如实报告**。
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

    # ── 活态：抓到 15 / 共 36（页脚排除 + 去重 + 缺口如实报告）──
    try:
        problems: List[str] = []
        code, queue = run_mode("full")
        lines = [l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()] \
            if queue.exists() else []
        # 队列 = 每条作品一行（N 行）＋ 汇总行（1 行）⇒ N+1
        if len(lines) != 16:
            problems.append(f"队列应有 15 条作品行 + 1 汇总行 = 16 行，实际 {len(lines)}")
        # 每条作品行必须自带 url（指向该作品）与描述正文 ⇒ 独立可检索
        vids = set()
        for l in lines:
            obj = json.loads(l)
            if "/video/" in obj.get("url", ""):
                vids.add(obj["url"])
                if not obj.get("content", "").strip():
                    problems.append(f"作品行内容为空: {obj.get('url')}")
        if len(vids) != 15:
            problems.append(f"应有 15 个作品 url，实际 {len(vids)}")
        # 汇总行必须保留缺口声明（拆行不许把缺口弄丢）
        if not any("缺口" in l for l in lines):
            problems.append("拆成多行后丢了缺口声明")
        # ⛔ 拆成多行后，**汇总行**才是缺口声明的载体 ⇒ 断言必须看汇总行，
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
        elif "抓到 15 / 共 36" not in summary.get("content", ""):
            problems.append(
                f"汇总行没写清「抓到 15 / 共 36」: {summary.get('content', '')[:120]}"
            )
        summary_content = summary.get("content", "") if summary else ""
        all_content = "\n".join(o.get("content", "") for o in objs)
        if "缺口 21" not in summary_content:
            problems.append("汇总行没如实报告缺口 21")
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
        results.append(("活态：抓到 15/共 36，页脚排除 + 去重 + 缺口如实报告",
                        not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：抓到 15/共 36，页脚排除 + 去重 + 缺口如实报告", False, f"异常 {e!r}"))

    # ── 纯逻辑：载荷解析（页脚排除 / 去重 / id 提取）──
    try:
        problems = []
        cards, meta = parse_cards(_fake_payload())
        if len(cards) != 15:
            problems.append(f"应解析出 15 条作品，实际 {len(cards)}")
        if any(c["id"].startswith("7400") for c in cards):
            problems.append("页脚推荐没被排除")
        if meta.get("total") != 36:
            problems.append(f"总数解析不对: {meta.get('total')}")
        if extract_vid("/video/7300000000000000001?x=1") != "7300000000000000001":
            problems.append("extract_vid 不对")
        if extract_vid("/note/123") != "":
            problems.append("非 /video/ 链接不该有 id")
        results.append(("纯逻辑：载荷解析（页脚排除 / 去重 / id 提取）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：载荷解析（页脚排除 / 去重 / id 提取）", False, f"异常 {e!r}"))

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
        if len(res.get("cards", [])) != 15:
            problems.append(f"重试后应拿到 15 条，实际 {len(res.get('cards', []))}")
        if res.get("attempts", 0) < 2:
            problems.append(f"应至少试了 2 次，实际 {res.get('attempts')}")
        if not queue.exists():
            problems.append("重试成功后没写队列")
        results.append(("活态：预热 + 重试（首次空 ⇒ 重试后拿到 15 条）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：预热 + 重试（首次空 ⇒ 重试后拿到 15 条）", False, f"异常 {e!r}"))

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
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检（死/活两态）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    if not args.exec_cmd:
        ap.print_usage()
        print("[nt-douyin-capture] 需要 --exec-cmd <执行器命令>（或 --selftest）", file=sys.stderr)
        return EXIT_USAGE
    if not args.page_url:
        ap.print_usage()
        print("[nt-douyin-capture] 需要 --page-url <目标主页 URL>（或 --selftest）", file=sys.stderr)
        return EXIT_USAGE

    queue = None if args.dry_run else Path(args.queue).expanduser()
    try:
        res = capture_page(
            args.exec_cmd, args.page_url,
            warmup=args.warmup, retries=args.retries, retry_delay=args.retry_delay,
            timeout=args.timeout, cdp_port=args.cdp_port, domain=args.domain,
            queue_path=queue, dry_run=args.dry_run,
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
        "[nt-douyin-capture] {}｜尝试 {} 次｜{}".format(
            summarize(cards, meta), res["attempts"], "已写入 " + str(queue) if queue else "--dry-run 未写队列",
        ),
        file=sys.stderr,
    )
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
