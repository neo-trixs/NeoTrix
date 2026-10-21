#!/usr/bin/env python3
"""nt_web_access —— **通用**「访问某个 URL」能力（stdlib-only）。

## 它是什么

一个**站点无关**的网页访问/抓取层：
「把一个 URL 变成一份结构化结果」这件事本身是通用能力，
**抓取/采集只是它的一个消费者**（消费方拿 `{url,final_url,status,title,text,links,…}` 自己用）。

本脚本**不是**任何站点的专用脚本：里面没有抖音、没有小红书、没有 B 站。
   站点专属逻辑属于**消费方**（那层去决定「抓哪些 URL、怎么解读正文」）。

## 两档会话策略（**显式声明**，不猜）

| 档 | `--session` | 用谁��浏览器 | 什么时候用 | 代价 |
|---|---|---|---|---|
| 档 1（默认） | `self` | **agent 自己的**浏览器（`--headless`，持久 profile `~/.neotrix/chrome-profile`） | 公开页面、无需账号 | 无 UI；profile 持久（cookie/缓存留住 ⇒ **不需要重复登录**） |
| 档 2（显式） | `user` | **用户的**真窗口（`nt_chrome_real.py` ⇒ AppleScript 导航 + JS 取 DOM） | 需要账号 / 人工验证 | 占用用户窗口；取 DOM 需要用户**一次性**开关 |

⇒ 接口必须**显式声明**用哪档（`--session self|user`），结果里 `session` 字段
  **如实报告实际用了哪档**（失败时 `session=null` + `session_requested` 记录请求值）。
⇒ **绝不静默降级**：要 `user` 档而用户浏览器不可用 ⇒ 报 `session_unavailable`，
  **不偷偷换成 self 档**（那会让调用方误判「已用用户的登录态」）。

## 统一结果形状（两档**同形**，消费方只吃这一份）

```json
{"url":…,"final_url":…,"status":200,"title":…,"text":…,"links":[{"text":…,"href":…}],
 "fetched_at":"2026-10-21T…Z","session":"self","session_requested":"self",
 "degraded":[],"error":null,
 "fingerprint":"sha256:1a2b3c4d","bytes":1234,"duration_ms":812,
 "from_cache":false,"duplicate":false,"duplicate_of":null,
 "robots":{"status":"allowed","rule":"* allow /"},
 "status_source":"cdp","browser":{"headless":true,"ua":"…HeadlessChrome/…"}}
```

## 失败分类（**枚举**，别都叫 failed）

站点级 8 类（**每类不同退出码 + 不同文案 + 不同处置建议**）：

| kind | 退出码 | 含义 |
|---|---|---|
| `dns` | 10 | 域名解析失败 |
| `connect` | 11 | 连接被拒/重置/不可达 |
| `timeout` | 12 | 超时 |
| `http_status` | 13 | HTTP 状态码非成功（4xx/5xx） |
| `requires_account` | 14 | 该内容需要账号才能查看（启发式判定；**不代登录、不处理登录 URL**） |
| `blocked_or_challenge` | 15 | 被拦截 / 人机验证（启发式判定） |
| `parse` | 16 | 内容解析失败（拿不到正文） |
| `budget_exceeded` | 17 | 超出本次抓取配额（页数/字节） |

能力/策略级扩展（**明确不属于站点失败**，单列以便调用方分辨）：
`session_unavailable`(18) · `robots_disallowed`(19) · `cache_miss`(20) · `usage`(3) · `unclassified`(1)

## 礼貌与配额

- **单域串行**：同一 host 的请求**绝不并发**（`HostGate` 按 host 加锁）。
- **限速**：同 host 相邻请求最小间隔 `--rate`（默认 1.0s，依据见设计文档 §5）。
- **每次抓取上限**：`--max-pages`（默认 20）、`--max-bytes`（默认 2_000_000）⇒ 超了是 `budget_exceeded`，**不是**静默截断。
- **robots.txt**：默认**读取并尊重**；拿不到/解析不了 ⇒ 如实标 `robots.status="unknown"`（**未判定**），
  **绝不假装尊重**；被禁 ⇒ `robots_disallowed`（**不发起页面请求**）。

## 内容指纹幂等

- 指纹口径**复用** `nt_video_digest.fingerprint(mode="sha256")`：`"sha256:" + sha256(归一化内容).hexdigest()[:8]`。
- **先查再用**：先按 URL 查缓存（命中且未过期 ⇒ 不发网络请求），
  再按**内容指纹**查（不同 URL 同内容 ⇒ `duplicate=true` ⇒ **不重复产出**）。

## 观测

每次抓取一行结构化日志（JSONL，写 `~/.neotrix/web_access.log`）：
`ts/url/final_url/status/ms/bytes/fp/fail/session/cache/dup`。

## 用法

```bash
# 档 1：自己的 headless 浏览器（默认）
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/

# 档 2：用户的真窗口（需要账号时显式声明）
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --session user

# 离线：只读缓存
python3 plugins/scripts/ops/nt_web_access.py --url https://example.com/ --offline

# 批量（单域串行 + 限速 + 页数配额）
python3 plugins/scripts/ops/nt_web_access.py --urls-file urls.txt --rate 1.5 --max-pages 10

# 纯逻辑自检（**不需要网络/浏览器**）
python3 plugins/scripts/ops/nt_web_access.py --selftest
```

退出码：0 成功 · 1 未分类失败 · 3 用法错 · 10~20 见上表（单 URL 时=该 URL 的失败码）。
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import importlib.util
import json
import os
import re
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Sequence, Tuple

# ── 退出码口径 ────────────────────────────────────────────────────────────
EXIT_OK = 0
EXIT_UNCLASSIFIED = 1
EXIT_USAGE = 3
EXIT_DNS = 10
EXIT_CONNECT = 11
EXIT_TIMEOUT = 12
EXIT_HTTP_STATUS = 13
EXIT_REQUIRES_ACCOUNT = 14
EXIT_BLOCKED = 15
EXIT_PARSE = 16
EXIT_BUDGET = 17
EXIT_SESSION = 18
EXIT_ROBOTS = 19
EXIT_CACHE_MISS = 20

#: 失败分类枚举：kind → (退出码, 文案, 处置建议)
#: 站点级 8 类在前；能力/策略级扩展在后（**调用方据此分辨**）。
FAILURE_KINDS: Dict[str, Tuple[int, str, str]] = {
    "dns": (EXIT_DNS, "域名解析失败", "检查域名拼写/本机 DNS"),
    "connect": (EXIT_CONNECT, "连接失败（拒绝/重置/不可达）", "检查网络/代理/目标是否在线"),
    "timeout": (EXIT_TIMEOUT, "超时", "加大 --timeout 或换更快的站点"),
    "http_status": (EXIT_HTTP_STATUS, "HTTP 状态码非成功", "看 status：404=不存在；403/429=被限或被禁"),
    "requires_account": (
        EXIT_REQUIRES_ACCOUNT,
        "该内容需要账号才能查看",
        "本能力只取公开内容（不代登录、不处理登录 URL）⇒ 换公开来源或自取",
    ),
    "blocked_or_challenge": (EXIT_BLOCKED, "被拦截或遇到人机验证", "降速（--rate）/换档；勿硬刚风控"),
    "parse": (EXIT_PARSE, "内容解析失败（拿不到正文）", "该站可能是纯前端渲染；检查 --wait"),
    "budget_exceeded": (EXIT_BUDGET, "超出本次抓取配额", "提高 --max-pages/--max-bytes 或分批抓"),
    # ── 能力/策略级扩展（不是站点失败）──
    "session_unavailable": (EXIT_SESSION, "会话通道不可用", "档 1：检查 Chrome/端口；档 2：检查用户浏览器与 JS 开关"),
    "robots_disallowed": (EXIT_ROBOTS, "robots.txt 不允许抓取该路径", "尊重它；换路径或换站"),
    "cache_miss": (EXIT_CACHE_MISS, "离线模式且缓存未命中", "先联网抓一次，或去掉 --offline"),
    "usage": (EXIT_USAGE, "用法错（URL 非法/参数缺）", "看 --help"),
    "unclassified": (EXIT_UNCLASSIFIED, "未分类失败", "看 error.message 原文"),
}

#: 站点级 8 类（对外承诺的「失败可区分」口径）
SITE_FAILURE_KINDS = (
    "dns", "connect", "timeout", "http_status",
    "requires_account", "blocked_or_challenge", "parse", "budget_exceeded",
)

# ── 统一结果形状 ──────────────────────────────────────────────────────────
#: 两档**必须**产出同一套键（自检里逐键比对 ⇒ 档间形状漂移会红）。
RESULT_KEYS: Tuple[str, ...] = (
    "url",             # 请求的 URL（原样）
    "final_url",       # 落地 URL（重定向后）
    "status",          # HTTP 状态码；拿不到就是 null（**不猜**）
    "title",           # 页面标题
    "text",            # 正文（可见文本）
    "links",           # [{"text","href"}]
    "fetched_at",      # ISO8601 UTC
    "session",         # **实际**用了哪档（self/user/null）
    "session_requested",  # 调用方请求的档
    "degraded",        # 降级说明列表（**如实**列，不假装完美）
    "error",           # {"kind","code","message","hint"} 或 null
    "fingerprint",     # 内容指纹 "sha256:xxxxxxxx"
    "bytes",           # 正文 utf-8 字节数
    "duration_ms",     # 本次耗时
    "from_cache",      # 是否来自缓存（没发网络请求）
    "duplicate",       # 内容指纹是否已存在（⇒ 不重复产出）
    "duplicate_of",    # 已存在时的首个 URL
    "robots",          # {"status","rule"}  status ∈ allowed/disallowed/unknown/not_checked
    "status_source",   # 状态码来源：cdp/navigation-timing/unknown/cache
    "browser",         # {"headless":bool|null,"ua":str|null}
)

#: 传输层（两档共用的抽取 JS 与字段口径）
RAW_KEYS: Tuple[str, ...] = (
    "status", "final_url", "title", "text", "links",
    "bytes", "status_source", "degraded", "obstacle",
)

DEFAULT_CACHE_DIR = Path.home() / ".neotrix" / "web_cache"
DEFAULT_LOG_PATH = Path.home() / ".neotrix" / "web_access.log"
DEFAULT_PROFILE = Path.home() / ".neotrix" / "chrome-profile"

#: 限速默认值 1.0s/host —— 依据见设计文档 §5（公开爬虫的通行礼貌下限）。
DEFAULT_RATE = 1.0
DEFAULT_MAX_PAGES = 20
DEFAULT_MAX_BYTES = 2_000_000
DEFAULT_MAX_TEXT = 200_000
DEFAULT_MAX_LINKS = 200
DEFAULT_MAX_AGE = 3600
DEFAULT_TIMEOUT = 30.0
DEFAULT_WAIT = 0.5
DEFAULT_PORT = 9222
#: 浏览器**冷启动**等待 DevTools 端口的秒数（首启要建 profile ⇒ 比页面超时宽）
DEFAULT_BOOT_TIMEOUT = 60.0

ROBOTS_UA = "NeoTrix-WebAccess"
USER_AGENT = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
"(KHTML, like Gecko) Chrome/124.0 Safari/537.36 NeoTrix-WebAccess/1.0"


class FetchFailure(Exception):
    """带**分类**的失败。kind 必须在 FAILURE_KINDS 里（不许自造）。"""

    def __init__(self, kind: str, message: str, extra: Optional[Dict[str, Any]] = None):
        if kind not in FAILURE_KINDS:
            raise ValueError(f"未知失败分类: {kind}")
        super().__init__(message)
        self.kind = kind
        self.message = message
        self.extra = extra or {}


# ═══════════════════════════════════════════════════════════════════════
# ① URL 归一化 / 缓存键
# ═══════════════════════════════════════════════════════════════════════


def normalize_url(url: str) -> str:
    """补全 scheme、校验 host。非法 ⇒ `usage`。"""
    raw = (url or "").strip()
    if not raw:
        raise FetchFailure("usage", "URL 为空")
    if "://" not in raw:
        raw = "https://" + raw
    parts = urllib.parse.urlsplit(raw)
    if parts.scheme not in ("http", "https"):
        raise FetchFailure("usage", f"只支持 http/https：{url!r}")
    if not parts.netloc:
        raise FetchFailure("usage", f"URL 缺 host：{url!r}")
    return urllib.parse.urlunsplit(
        (parts.scheme, parts.netloc, parts.path or "/", parts.query, parts.fragment)
    )


def cache_key(url: str) -> str:
    """缓存键：去掉 fragment（fragment 不发给服务器，且 SPA 路由常变）。"""
    parts = urllib.parse.urlsplit(url)
    return urllib.parse.urlunsplit((parts.scheme, parts.netloc, parts.path or "/", parts.query, ""))


def host_of(url: str) -> str:
    """取 host（���端口）。限速/robots 都按它分桶。"""
    parts = urllib.parse.urlsplit(url)
    return parts.netloc.lower()


def path_of(url: str) -> str:
    parts = urllib.parse.urlsplit(url)
    p = parts.path or "/"
    if parts.query:
        p += "?" + parts.query
    return p


# ═══════════════════════════════════════════════════════════════════════
# ② 失败分类器（纯逻辑 ⇒ 可单测）
# ═══════════════════════════════════════════════════════════════════════

#: Chromium 网络错误码 → 失败分类
_NET_ERR_MAP = {
    "ERR_NAME_NOT_RESOLVED": "dns",
    "ERR_NAME_RESOLUTION_FAILED": "dns",
    "ERR_DNS_": "dns",
    "ERR_INTERNET_DISCONNECTED": "connect",
    "ERR_CONNECTION_REFUSED": "connect",
    "ERR_CONNECTION_RESET": "connect",
    "ERR_CONNECTION_CLOSED": "connect",
    "ERR_CONNECTION_ABORTED": "connect",
    "ERR_CONNECTION_FAILED": "connect",
    "ERR_ADDRESS_UNREACHABLE": "connect",
    "ERR_NETWORK_CHANGED": "connect",
    "ERR_PROXY_CONNECTION_FAILED": "connect",
    "ERR_SOCKS_CONNECTION_FAILED": "connect",
    "ERR_TIMED_OUT": "timeout",
    "ERR_CONNECTION_TIMED_OUT": "timeout",
    "ERR_EMPTY_RESPONSE": "timeout",
}


def classify_net_error(text: str) -> str:
    """把网络错误文本归到 8 类之一（**纯逻辑**）。

    Chromium 的 `net::ERR_*` 与 Python 的 `socket.gaierror` / `URLError` 走同一张表
    ⇒ 两档/两种传输的错误口径一致。
    """
    s = (text or "").upper()
    if "GAIERror" in s or "NAME OR SERVICE NOT KNOWN" in s or "NODENAME NOR SERVNAME" in s:
        return "dns"
    for token, kind in _NET_ERR_MAP.items():
        if token in s:
            return kind
    if "TIMED OUT" in s or "TIMEOUT" in s:
        return "timeout"
    if "REFUSED" in s or "RESET" in s or "UNREACHABLE" in s or "CONNECTION" in s:
        return "connect"
    if "NAME" in s and ("RESOLV" in s or "NOT FOUND" in s):
        return "dns"
    return "unclassified"


def classify_exception(exc: BaseException) -> str:
    """Python 异常 → 失败分类（纯逻辑）。"""
    if isinstance(exc, socket.gaierror):
        return "dns"
    if isinstance(exc, (socket.timeout, TimeoutError)):
        return "timeout"
    if isinstance(exc, urllib.error.URLError):
        reason = getattr(exc, "reason", None)
        if isinstance(reason, socket.gaierror):
            return "dns"
        if isinstance(reason, (socket.timeout, TimeoutError)):
            return "timeout"
        return classify_net_error(str(reason if reason is not None else exc))
    if isinstance(exc, (ConnectionError, OSError)):
        return classify_net_error(str(exc))
    return "unclassified"


# ── 「需要账号才能看」的**启发式**判定 ＋ 人机挑战判定（纯逻辑）────────────
#: 启发式 ⇒ 结果里会带 `detected_by="heuristic"`，调用方别当权威判定。
#:
#: **本能力不含任何登录动作，也不按登录 URL 判定**：
#:    早期版本有一张「登录 URL 后缀表」（`/login`、`/signin`、`/passport`…），
#:    命中即判「需要登录」—— 那是**登录路径的处理**，与本能力「只取公开内容」
#:    的定位相冲突，且会把「URL 里带 login 字样的正常页面」误判 ⇒ 已移除。
#:    现在只按**页面内容**（标题/正文）判定「这页要账号才能看」⇒ 判完就**停下**，
#:    不代登录、不构造登录链接、不绕验证。
_ACCOUNT_PATTERNS = (
    "请先登录", "登录后查看", "登录以继续", "登录后可见", "需要登录",
    "sign in", "log in", "login required", "please log in",
)
_CHALLENGE_PATTERNS = (
    "验证码", "人机验证", "安全验证", "滑动验证", "拖动滑块", "请完成验证", "访问被拒绝",
    "captcha", "are you a robot", "verify you are human", "checking your browser",
    "just a moment", "access denied", "cloudflare", "bot detection", "unusual traffic",
)


def detect_obstacle(status: Optional[int], final_url: str, title: str, text: str) -> Optional[Dict[str, str]]:
    """判定「需要账号才能看 / 人机挑战」。返回 `{"kind","matched"}` 或 None。

    **启发式**：命中不等于站点一定如此（页面正文里提到「登录」也算命中 ⇒ 误报可能）。
    ⇒ 调用方据此**降级**处理，不要据此做风控决策。

    **不按登录 URL 判定**（早期版本的 `_LOGIN_URL_PATTERNS` 已移除）：
    URL 里带 `login` 字样不等于要账号 ⇒ 按 URL 判会误伤正常页面，
    而「登录路径怎么处理」不属于本能力（只取公开内容，不代登录）。
    """
    title_l = (title or "").strip()
    head = (text or "")[:1500].lower()

    # 人机挑战优先（挑战页常同时含「账号」字样）
    for pat in _CHALLENGE_PATTERNS:
        if pat in title_l.lower() or pat in head:
            return {"kind": "blocked_or_challenge", "matched": pat}
    if status in (403, 429) and not (title_l or head):
        return {"kind": "blocked_or_challenge", "matched": f"status={status}"}

    for pat in _ACCOUNT_PATTERNS:
        if pat in title_l.lower():
            return {"kind": "requires_account", "matched": pat}
    for pat in _ACCOUNT_PATTERNS:
        if pat in head:
            return {"kind": "requires_account", "matched": pat}
    return None


# ═══════════════════════════════════════════════════════════════════════
# ③ 内容指纹（口径复用 nt_video_digest.fingerprint(mode="sha256")）
# ═══════════════════════════════════════════════════════════════════════


def normalize_content(title: str, text: str) -> str:
    """归一化内容（指纹的输入）：去行首尾空白、**去掉空行**。

    ⇒ 只差空白/空行的两个页面**同指纹**（幂等判定不被排版噪声搅乱）。
    """
    lines = [ln.strip() for ln in ((title or "") + "\n" + (text or "")).splitlines()]
    out = [ln for ln in lines if ln]
    return "\n".join(out).strip()


def content_fingerprint(title: str, text: str) -> str:
    """内容指纹：`"sha256:" + sha256(归一化内容).hexdigest()[:8]`（同 nt_video_digest 口径）。"""
    norm = normalize_content(title, text)
    return "sha256:" + hashlib.sha256(norm.encode("utf-8")).hexdigest()[:8]


def content_bytes(title: str, text: str) -> int:
    """正文 utf-8 字节数（观测字段）。"""
    return len(((title or "") + (text or "")).encode("utf-8"))


# ═══════════════════════════════════════════════════════════════════════
# ④ robots.txt（读取 + 尊重；**拿不到就说未判定**）
# ═══════════════════════════════════════════════════════════════════════


def _ua_token(ua: str) -> str:
    """产品 token 归一：小写、去掉 `/版本` 后缀。"""
    return (ua or "").strip().split("/")[0].lower()


class RobotsRules:
    """最小 robots.txt 规则集（RFC 9309 的子集：UA 组 / Allow / Disallow / Crawl-delay）。

    ## UA 组匹配口径（**保守**，写明以免猜）

    - 我们的产品 token = `NeoTrix-WebAccess`（发给 robots.txt 的 UA 就是它）。
    - 只有**精确**匹配该 token 的组才生效（`User-agent: NeoTrix-WebAccess`）。
      `User-agent: NeoTrix` **不算**我们（token 不同）⇒ 走 `*` 组（通常更严）。
    - 命中具体组时**只用**该组（RFC 9309 §2.2.1：最具体者胜，`*` 组被忽略）；
      同 token 的多个组**合并**（§2.2.2）。
    """

    def __init__(self, groups: Optional[List[Dict[str, Any]]] = None):
        # groups: [{"agents": [str], "rules": [(allow: bool, path: str)], "crawl_delay": float|None}]
        self.groups = groups or []

    def _matching_groups(self, ua: str) -> List[Dict[str, Any]]:
        product = _ua_token(ua)
        exact = [g for g in self.groups
                 if any(_ua_token(a) == product for a in g["agents"])]
        if exact:
            return exact
        return [g for g in self.groups if "*" in g["agents"]]

    def allows(self, path: str, ua: str = ROBOTS_UA) -> Tuple[bool, str]:
        """返回 (是否允许, 命中的规则说明)。"""
        groups = self._matching_groups(ua)
        if not groups:
            return True, "no matching group (empty robots)"
        best_len = -1
        best_allow = True
        best_rule = "* allow (no rule matched)"
        for g in groups:
            for allow, rule_path in g["rules"]:
                if rule_path == "":
                    # "Disallow:" 空 ⇒ 允许全部
                    if allow and best_len < 0:
                        best_len, best_allow, best_rule = 0, True, "allow (empty rule)"
                    continue
                if path.startswith(rule_path):
                    if len(rule_path) > best_len or (len(rule_path) == best_len and allow):
                        best_len = len(rule_path)
                        best_allow = allow
                        best_rule = ("allow " if allow else "disallow ") + rule_path
        return best_allow, best_rule

    def crawl_delay(self, ua: str = ROBOTS_UA) -> Optional[float]:
        for g in self._matching_groups(ua):
            if g.get("crawl_delay") is not None:
                return float(g["crawl_delay"])
        return None


def parse_robots(text: str) -> RobotsRules:
    """解析 robots.txt（纯逻辑 ⇒ 可单测）。"""
    groups: List[Dict[str, Any]] = []
    cur: Optional[Dict[str, Any]] = None
    expecting_agent = False
    for raw_line in (text or "").splitlines():
        line = raw_line.split("#", 1)[0].strip()
        if not line or ":" not in line:
            continue
        field, _, value = line.partition(":")
        field = field.strip().lower()
        value = value.strip()
        if field == "user-agent":
            if not expecting_agent:
                cur = {"agents": [], "rules": [], "crawl_delay": None}
                groups.append(cur)
                expecting_agent = True
            cur["agents"].append(value)  # type: ignore[union-attr]
            continue
        expecting_agent = False
        if cur is None:
            cur = {"agents": ["*"], "rules": [], "crawl_delay": None}
            groups.append(cur)
        if field == "disallow":
            cur["rules"].append((False, value))  # type: ignore[union-attr]
        elif field == "allow":
            cur["rules"].append((True, value))  # type: ignore[union-attr]
        elif field == "crawl-delay":
            try:
                cur["crawl_delay"] = float(value)  # type: ignore[union-attr]
            except ValueError:
                pass
    return RobotsRules(groups)


class RobotsClient:
    """取并缓存 robots.txt（按 host）。**拿不到 ⇒ 未判定（unknown），不假装尊重。**

    `opener` 可注入（自检用假实现 ⇒ 自检**不碰网络**）：
    `opener(url) -> (status_code, text)`；抛异常 ⇒ 判「未判定」。
    """

    def __init__(self, cache_dir: Optional[Path] = None, max_age: int = DEFAULT_MAX_AGE,
                 timeout: float = 10.0, enabled: bool = True,
                 opener: Optional[Callable[[str], Tuple[int, str]]] = None):
        self.cache_dir = cache_dir
        self.max_age = max_age
        self.timeout = timeout
        self.enabled = enabled
        self.opener = opener
        self._mem: Dict[str, Dict[str, Any]] = {}

    def _default_opener(self, robots_url: str) -> Tuple[int, str]:
        req = urllib.request.Request(robots_url, headers={"User-Agent": USER_AGENT})
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                return int(resp.status), resp.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as e:
            # 4xx/5xx 也**返回**状态码（而不是抛）⇒ 404=无 robots.txt（约定允许）
            try:
                body = e.read().decode("utf-8", "replace")
            except Exception:  # noqa: BLE001
                body = ""
            return int(e.code), body

    def _robots_url(self, url: str) -> str:
        parts = urllib.parse.urlsplit(url)
        return urllib.parse.urlunsplit((parts.scheme, parts.netloc, "/robots.txt", "", ""))

    def _cache_path(self, url: str) -> Optional[Path]:
        if not self.cache_dir:
            return None
        host = host_of(url).replace("/", "_").replace(":", "_")
        return self.cache_dir / "robots" / f"{host}.json"

    def _load_cached(self, url: str) -> Optional[Dict[str, Any]]:
        key = host_of(url)
        if key in self._mem:
            return self._mem[key]
        path = self._cache_path(url)
        if path and path.exists():
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, json.JSONDecodeError):
                data = None
            if isinstance(data, dict) and "text" in data:
                age = time.time() - float(data.get("fetched_at") or 0)
                if age <= self.max_age:
                    self._mem[key] = data
                    return data
        return None

    def _store(self, url: str, payload: Dict[str, Any]) -> None:
        """写 robots 缓存。

        **「未判定」不落缓存**：取不到是一次**瞬时**失败 ⇒ 钉住一小时会让
        「未判定」变成「假装判定」。⇒ 只缓存**确定**结论（allowed / disallowed）。
        """
        if payload.get("status") == "unknown":
            self._mem[host_of(url)] = payload  # 本次运行内仍复用（避免同 host 重复打）
            return
        self._mem[host_of(url)] = payload
        path = self._cache_path(url)
        if not path:
            return
        try:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
        except OSError:
            pass  # 缓存写失败不影响抓取（**如实**：不静默假装已缓存）

    def fetch_rules(self, url: str) -> Dict[str, Any]:
        """返回 `{"status": allowed|disallowed|unknown, "rule": str, "raw": str|None}`。

        - 200 ⇒ 解析后由调用方判 allowed/disallowed
        - 404 ⇒ 无 robots.txt ⇒ 约定允许
        - 其它/网络失败 ⇒ **unknown（未判定）**
        """
        if not self.enabled:
            return {"status": "not_checked", "rule": "--ignore-robots", "raw": None}
        cached = self._load_cached(url)
        if cached is not None:
            text = cached.get("text") or ""
            return {"status": cached.get("status") or "unknown",
                    "rule": cached.get("rule") or "", "raw": text}
        robots_url = self._robots_url(url)
        opener = self.opener or self._default_opener
        try:
            code, text = opener(robots_url)
            if code == 404:
                payload = {"text": "", "fetched_at": time.time(),
                           "status": "allowed", "rule": "404: no robots.txt (no restrictions)",
                           "crawl_delay": None}
                self._store(url, payload)
                return {"status": "allowed", "rule": payload["rule"], "raw": ""}
            if code != 200:
                payload = {"text": "", "fetched_at": time.time(), "status": "unknown",
                           "rule": f"robots.txt HTTP {code}（未判定）", "crawl_delay": None}
                self._store(url, payload)
                return {"status": "unknown", "rule": payload["rule"], "raw": None}
            rules = parse_robots(text)
            allowed, rule = rules.allows(path_of(url), ROBOTS_UA)
            delay = rules.crawl_delay(ROBOTS_UA)
            payload = {
                "text": text,
                "fetched_at": time.time(),
                "status": "allowed" if allowed else "disallowed",
                "rule": rule,
                "crawl_delay": delay,
            }
            self._store(url, payload)
            return {"status": payload["status"], "rule": rule, "raw": text}
        except Exception as e:  # noqa: BLE001
            kind = classify_exception(e)
            payload = {"text": "", "fetched_at": time.time(), "status": "unknown",
                       "rule": f"robots.txt 取不到（{kind}）：{e}（未判定）", "crawl_delay": None}
            self._store(url, payload)
            return {"status": "unknown", "rule": payload["rule"], "raw": None}


# ═══════════════════════════════════════════════════════════════════════
# ⑤ 礼貌：单域串行 + 限速；配额：页数/字节
# ═══════════════════════════════════════════════════════════════════════


class HostGate:
    """按 host 串行 + 最小间隔（**同 host 绝不并发**）。

    ## 关键：锁必须**覆盖整个请求**

    早先的实现把「等间隔」放在 `acquire()` 里、**请求在锁外** ⇒
    两个线程可以「都等完了、都拿到许可」然后**同时**打同一个 host
    ⇒ 「同一 host 不并发」这条判据**形同虚设**（变异探针 M3 抓到了）。
    ⇒ 现在用 `with gate.slot(host):` 包住**整个请求**：锁在临界区内才释放。

    注入 clock/sleep ⇒ 自检里可**无等待**地验证时序判据。
    """

    def __init__(self, min_interval: float = DEFAULT_RATE,
                 clock: Callable[[], float] = time.monotonic,
                 sleep: Callable[[float], None] = time.sleep):
        self.min_interval = max(0.0, float(min_interval))
        self._clock = clock
        self._sleep = sleep
        self._locks: Dict[str, threading.Lock] = {}
        self._guard = threading.Lock()
        self._last: Dict[str, float] = {}

    def _lock_for(self, host: str) -> threading.Lock:
        with self._guard:
            lock = self._locks.get(host)
            if lock is None:
                lock = threading.Lock()
                self._locks[host] = lock
            return lock

    def _wait_interval(self, host: str) -> None:
        now = self._clock()
        last = self._last.get(host)
        if last is not None:
            wait = (last + self.min_interval) - now
            if wait > 0:
                self._sleep(wait)
        self._last[host] = self._clock()

    @contextlib.contextmanager
    def slot(self, host: str):
        """占住该 host 的槽位：**临界区覆盖整个请求**（同 host 绝不并发）。"""
        with self._lock_for(host):
            self._wait_interval(host)
            yield

    def acquire(self, host: str) -> None:
        """（兼容）只占位不等待 —— **不能**用它包请求（锁会提前释放）。"""
        with self.slot(host):
            pass


class Budget:
    """每次抓取的配额：页数 + 字节。超了是 `budget_exceeded`（**不静默截断**）。"""

    def __init__(self, max_pages: int = DEFAULT_MAX_PAGES, max_bytes: int = DEFAULT_MAX_BYTES):
        self.max_pages = max_pages
        self.max_bytes = max_bytes
        self.pages = 0
        self.bytes = 0
        self._lock = threading.Lock()

    def take_page(self) -> None:
        with self._lock:
            if self.pages >= self.max_pages:
                raise FetchFailure(
                    "budget_exceeded",
                    f"页数配额用尽（{self.pages}/{self.max_pages}）",
                    {"limit": "max_pages", "max": self.max_pages},
                )
            self.pages += 1

    def check_bytes(self, n: int) -> None:
        with self._lock:
            if self.bytes + n > self.max_bytes:
                raise FetchFailure(
                    "budget_exceeded",
                    f"字节配额用尽（{self.bytes}+{n} > {self.max_bytes}）",
                    {"limit": "max_bytes", "max": self.max_bytes},
                )
            self.bytes += n


# ═══════════════════════════════════════════════════════════════════════
# ⑥ 缓存（内容寻址：~/.neotrix/web_cache/<指纹>.json）
# ═══════════════════════════════════════════════════════════════════════


class WebCache:
    """内容寻址缓存：`root/<fingerprint>.json` + `root/index.json`。

    - **先查再用**：按 URL 查（命中且未过期 ⇒ 不发网络请求）
    - 按**内容指纹**查 ⇒ 不同 URL 同内容 ⇒ `duplicate=true` ⇒ **不重复产出**
    - **按档隔离**（`scope` = 会话档）：档 2（用户浏览器）的内容**不**给档 1 用，
      反之亦然 ⇒ 否则「要用户那一档」却拿到另一档的内容 ⇒ **静默错答**。
    """

    def __init__(self, root: Optional[Path] = None, enabled: bool = True):
        self.root = Path(root).expanduser() if root else None
        self.enabled = enabled and self.root is not None
        self._lock = threading.Lock()
        self._index: Optional[Dict[str, Any]] = None

    @staticmethod
    def _scope_key(scope: str, url: str) -> str:
        return f"{scope or 'self'}|{cache_key(url)}"

    @property
    def index_path(self) -> Optional[Path]:
        return self.root / "index.json" if self.root else None

    def _load_index(self) -> Dict[str, Any]:
        if self._index is not None:
            return self._index
        data: Dict[str, Any] = {"urls": {}, "fingerprints": {}}
        path = self.index_path
        if path and path.exists():
            try:
                loaded = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, json.JSONDecodeError):
                loaded = None
            if isinstance(loaded, dict) and isinstance(loaded.get("urls"), dict):
                data = loaded
                data.setdefault("fingerprints", {})
        self._index = data
        return data

    def _save_index(self) -> None:
        path = self.index_path
        if not path or not self._index:
            return
        try:
            path.parent.mkdir(parents=True, exist_ok=True)
            self._index["updated_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            path.write_text(json.dumps(self._index, ensure_ascii=False, indent=1), encoding="utf-8")
        except OSError:
            pass

    def _entry_path(self, fingerprint: str) -> Optional[Path]:
        return self.root / f"{fingerprint.replace(':', '_')}.json" if self.root else None

    def lookup_url(self, url: str, max_age: int, scope: str = "self") -> Optional[Dict[str, Any]]:
        """按 URL 查缓存（命中且未过期 ⇒ 返回完整结果）。**按档隔离**。"""
        if not self.enabled:
            return None
        with self._lock:
            index = self._load_index()
            rec = index["urls"].get(self._scope_key(scope, url))
            if not isinstance(rec, dict):
                return None
            age = time.time() - float(rec.get("fetched_at") or 0)
            if age > max_age:
                return None
            path = self._entry_path(str(rec.get("fingerprint") or ""))
            if not path or not path.exists():
                return None
            try:
                payload = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, json.JSONDecodeError):
                return None
            if not isinstance(payload, dict):
                return None
            payload["_cache_age"] = age
            return payload

    def lookup_fingerprint(self, fingerprint: str) -> Optional[Dict[str, Any]]:
        """按内容指纹查（⇒ 是否重复内容）。"""
        if not self.enabled:
            return None
        with self._lock:
            index = self._load_index()
            rec = index["fingerprints"].get(fingerprint)
            return rec if isinstance(rec, dict) else None

    def put(self, url: str, payload: Dict[str, Any], scope: str = "self") -> Tuple[str, Optional[str]]:
        """写缓存。返回 `(fingerprint, duplicate_of_url)`。**按档隔离**（URL 索引）。"""
        fingerprint = payload.get("fingerprint") or ""
        if not self.enabled or not fingerprint:
            return fingerprint, None
        duplicate_of: Optional[str] = None
        with self._lock:
            index = self._load_index()
            fps = index.setdefault("fingerprints", {})
            existing = fps.get(fingerprint)
            if isinstance(existing, dict) and existing.get("first_url") and existing.get("first_url") != url:
                duplicate_of = existing.get("first_url")
            entry = dict(payload)
            entry["url"] = url
            entry["scope"] = scope
            path = self._entry_path(fingerprint)
            if path:
                try:
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(json.dumps(entry, ensure_ascii=False), encoding="utf-8")
                except OSError:
                    pass
            now = time.time()
            index["urls"][self._scope_key(scope, url)] = {
                "fingerprint": fingerprint,
                "fetched_at": now,
                "final_url": payload.get("final_url"),
                "scope": scope,
            }
            if fingerprint not in fps:
                fps[fingerprint] = {"first_url": url, "urls": [url], "fetched_at": now}
            else:
                urls = fps[fingerprint].setdefault("urls", [])
                if url not in urls:
                    urls.append(url)
            self._save_index()
        return fingerprint, duplicate_of


# ═══════════════════════════════════════════════════════════════════════
# ⑦ 抽取 JS（**两档共用同一段** ⇒ 形状一致是构造保证）
# ═══════════════════════════════════════════════════════════════════════


def extraction_js(max_links: int = DEFAULT_MAX_LINKS, max_text: int = DEFAULT_MAX_TEXT) -> str:
    """两档共用的抽取脚本（单行、无反斜杠 ⇒ AppleScript 嵌入安全）。"""
    return (
        "(function(){try{"
        "var d=document;"
        "var b=d.body?(d.body.innerText||''):'';"
        "var L=[];var as=(d.querySelectorAll?d.querySelectorAll('a[href]'):[]);"
        "for(var i=0;i<as.length&&i<__MAXL__;i++){var a=as[i];"
        "L.push({text:((a.textContent||'').trim().slice(0,120)),href:(a.href||'')});}"
        "var st=null;try{var n=performance.getEntriesByType('navigation');"
        "if(n&&n.length&&n[0].responseStatus){st=n[0].responseStatus;}}catch(e){}"
        "return JSON.stringify({title:(d.title||'').trim(),text:b.slice(0,__MAXT__),"
        "links:L,href:(location&&location.href)?location.href:'',status:st,"
        "readyState:d.readyState||'',htmlLen:(d.documentElement&&d.documentElement.outerHTML)"
        "?d.documentElement.outerHTML.length:0});"
        "}catch(e){return JSON.stringify({error:String(e)});}})()"
    ).replace("__MAXL__", str(int(max_links))).replace("__MAXT__", str(int(max_text)))


def parse_extraction_payload(value: Any) -> Dict[str, Any]:
    """把抽取 JS 的返回解析成 raw dict（两档共用 ⇒ 字段口径一致）。"""
    if isinstance(value, dict):
        data = value
    else:
        if not isinstance(value, str) or not value.strip():
            raise FetchFailure("parse", "抽取脚本没有返回内容")
        try:
            data = json.loads(value)
        except json.JSONDecodeError as e:
            raise FetchFailure("parse", f"抽取结果不是合法 JSON：{e}") from e
    if not isinstance(data, dict):
        raise FetchFailure("parse", "抽取结果不是对象")
    if data.get("error"):
        raise FetchFailure("parse", f"页面内抽取抛错：{data['error']}")
    links = []
    for item in data.get("links") or []:
        if isinstance(item, dict):
            links.append({"text": str(item.get("text") or ""), "href": str(item.get("href") or "")})
        elif isinstance(item, str):
            links.append({"text": "", "href": item})
    return {
        "status": data.get("status"),
        "final_url": str(data.get("href") or ""),
        "title": str(data.get("title") or ""),
        "text": str(data.get("text") or ""),
        "links": links,
        "html_len": int(data.get("htmlLen") or 0),
    }


# ═══════════════════════════════════════════════════════════════════════
# ⑧ 会话适配器（两档**同接口**）
# ═══════════════════════════════════════════════════════════════════════


def normalize_raw(raw: Dict[str, Any]) -> Dict[str, Any]:
    """把传输层返回压成**统一** raw 形状（缺字段补默认值 ⇒ 两档形状一致）。"""
    out: Dict[str, Any] = {k: None for k in RAW_KEYS}
    out.update(raw)
    out["status"] = out.get("status")
    if not isinstance(out.get("status"), int):
        out["status"] = None
    out["final_url"] = str(out.get("final_url") or "")
    out["title"] = str(out.get("title") or "")
    out["text"] = str(out.get("text") or "")
    out["links"] = list(out.get("links") or [])
    out["bytes"] = int(out.get("bytes") or content_bytes(out["title"], out["text"]))
    out["status_source"] = str(out.get("status_source") or "unknown")
    out["degraded"] = list(out.get("degraded") or [])
    out["obstacle"] = out.get("obstacle")
    out.pop("html_len", None)
    return out


class SessionAdapter:
    """会话适配器基类：**两档同接口**。

    关键设计：抽取逻辑（`extraction_js`）与结果整形（`normalize_raw`）都在**基类**，
    ⇒ 「两档形状一致」不是靠约定，而是**构造保证**。
    """

    kind = "base"
    session_label = "base"

    def __init__(self, transport: Optional[Callable[[str], Dict[str, Any]]] = None):
        self._injected = transport
        self.browser_info: Dict[str, Any] = {"headless": None, "ua": None}
        self.opened = False

    # ── 子类实现 ──
    def open(self) -> None:  # pragma: no cover - 需真实浏览器
        self.opened = True

    def close(self) -> None:  # pragma: no cover - 需真实浏览器
        self.opened = False

    def _transport(self, url: str) -> Dict[str, Any]:  # pragma: no cover - 需真实浏览器
        raise NotImplementedError

    # ── 统一入口 ──
    def fetch(self, url: str) -> Dict[str, Any]:
        """取一页 ⇒ 返回**统一 raw 形状**（两档完全一致）。"""
        if self._injected is not None:
            raw = self._injected(url)
        else:
            raw = self._transport(url)
        return normalize_raw(raw)


# ── 档 1：自己的 headless 浏览器（持久 profile）───────────────────────


def _load_sibling(mod_name: str) -> Any:
    """加载同目录的 ops 脚本（**复用，不重写**）。"""
    here = os.path.dirname(os.path.abspath(__file__))
    candidates = [here]
    probe = here
    for _ in range(6):
        probe = os.path.dirname(probe)
        if not probe or probe == "/":
            break
        cand = os.path.join(probe, "plugins", "scripts", "ops")
        if os.path.isfile(os.path.join(cand, mod_name + ".py")):
            candidates.append(cand)
            break
    for directory in candidates:
        path = os.path.join(directory, mod_name + ".py")
        if not os.path.isfile(path):
            continue
        spec = importlib.util.spec_from_file_location("nt_ops_" + mod_name, path)
        if spec and spec.loader:
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            return module
    raise FetchFailure("session_unavailable", f"找不到同目录依赖脚本：{mod_name}.py")


class CdpSession:
    """最小 CDP 会话（**复用** `nt_cdp_exec` 的 ws 客户端，不重写握手）。

    与 `nt_cdp_exec.capture_network` 同一个约束：**一个 page target 同时只允许一个
    DevTools 客户端** ⇒ 导航/取状态/抽取都在**同一条连接**里做。
    """

    def __init__(self, port: int, timeout: float = DEFAULT_TIMEOUT, cdp: Any = None):
        self.port = port
        self.timeout = timeout
        self.cdp_mod = cdp or _load_sibling("nt_cdp_exec")
        target = self.cdp_mod.pick_page(self.cdp_mod.list_targets(port))
        self.sock = self.cdp_mod.ws_connect(target["webSocketDebuggerUrl"], timeout=timeout)
        self.client = self.cdp_mod.WsClient(self.sock)
        self._events: List[Dict[str, Any]] = []
        self._next_id = 0

    def clear_events(self) -> None:
        self._events.clear()

    def _recv(self, deadline: float) -> Optional[Dict[str, Any]]:
        """收一条 CDP 消息；**到 deadline 为止都收不到**才返回 None。

        关键：socket 的 0.5s 轮询超时**不是**命令超时 ⇒ 这里**继续轮询**，
        只有 deadline 真到了才返回 None（否则会把「响应慢一点」误判成超时）。
        """
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return None
            self.sock.settimeout(min(0.5, max(0.01, remaining)))
            try:
                raw = self.client.recv_text()
            except (socket.timeout, TimeoutError):
                continue
            except Exception as e:  # noqa: BLE001
                raise FetchFailure("session_unavailable", f"CDP 连接中断：{e}") from e
            try:
                msg = json.loads(raw)
            except json.JSONDecodeError:
                continue
            return msg if isinstance(msg, dict) else None

    def send(self, method: str, params: Optional[Dict[str, Any]] = None,
             timeout: Optional[float] = None) -> Dict[str, Any]:
        self._next_id += 1
        mid = self._next_id
        try:
            self.client.send_text(json.dumps({"id": mid, "method": method, "params": params or {}}))
        except OSError as e:
            raise FetchFailure("session_unavailable", f"CDP 发送失败：{e}") from e
        deadline = time.monotonic() + (self.timeout if timeout is None else timeout)
        while True:
            msg = self._recv(deadline)
            if msg is None:
                raise FetchFailure("timeout", f"CDP {method} 超时（{deadline - time.monotonic():.1f}s 剩余）")
            if msg.get("id") == mid:
                if msg.get("error"):
                    raise FetchFailure("session_unavailable", f"CDP {method} 失败：{msg['error']}")
                return msg.get("result") or {}
            if "method" in msg:
                self._events.append(msg)
                if len(self._events) > 2000:
                    del self._events[:1000]

    def wait_event(self, predicate: Callable[[Dict[str, Any]], bool],
                   deadline: float) -> Optional[Dict[str, Any]]:
        for i, evt in enumerate(self._events):
            if predicate(evt):
                return self._events.pop(i)
        while True:
            msg = self._recv(deadline)
            if msg is None:
                return None
            if "id" in msg:
                continue
            if predicate(msg):
                return msg
            self._events.append(msg)
            if len(self._events) > 2000:
                del self._events[:1000]

    def evaluate(self, expr: str, timeout: Optional[float] = None) -> Any:
        res = self.send(
            "Runtime.evaluate",
            {"expression": expr, "returnByValue": True, "awaitPromise": True},
            timeout=timeout,
        )
        if res.get("exceptionDetails"):
            detail = res["exceptionDetails"]
            text = (detail.get("exception") or {}).get("description") or detail.get("text") or ""
            raise FetchFailure("parse", f"JS 异常：{str(text)[:200]}")
        return (res.get("result") or {}).get("value")

    def close(self) -> None:
        try:
            self.client.close()
        except Exception:  # noqa: BLE001
            pass


class SelfSession(SessionAdapter):
    """档 1：**agent 自己的** headless 浏览器（持久 profile ⇒ cookie/缓存留住）。"""

    kind = "self"
    session_label = "self(headless)"

    def __init__(self, port: int = DEFAULT_PORT, headless: bool = True,
                 timeout: float = DEFAULT_TIMEOUT, wait: float = DEFAULT_WAIT,
                 allow_attach: bool = True, profile: Optional[Path] = None,
                 max_links: int = DEFAULT_MAX_LINKS, max_text: int = DEFAULT_MAX_TEXT,
                 boot_timeout: float = DEFAULT_BOOT_TIMEOUT,
                 transport: Optional[Callable[[str], Dict[str, Any]]] = None):
        super().__init__(transport=transport)
        self.port = port
        self.headless = headless
        self.timeout = timeout
        self.wait = wait
        self.allow_attach = allow_attach
        self.profile = Path(profile).expanduser() if profile else DEFAULT_PROFILE
        self.max_links = max_links
        self.max_text = max_text
        self.boot_timeout = boot_timeout
        self.session: Optional[CdpSession] = None
        self._launched_pid: Optional[int] = None
        self._notes: List[str] = []

    # ── 生命周期 ──
    def open(self) -> None:
        cdp = _load_sibling("nt_cdp_exec")
        if self.allow_attach:
            port = self._find_reusable_headless(cdp)
            if port:
                self.port = port
                self._notes.append(f"复用已有 headless 实例 port={port}")
        if self.session is None:
            self._launch(cdp)
        self.session = CdpSession(self.port, timeout=self.timeout, cdp=cdp)
        self.session.send("Page.enable", {})
        self.session.send("Network.enable", {})
        ver = self._probe_version(cdp)
        if ver:
            self.browser_info = {"headless": ver.get("headless"), "ua": ver.get("ua")}
        self.opened = True

    def _find_reusable_headless(self, cdp: Any) -> Optional[int]:
        """找一个**活着的 headless** 调试端口（可复用 ⇒ 少开浏览器）。

        只复用 **HeadlessChrome**；用户自己的浏览器（非 headless）**不碰**
        ⇒ 避免「档 1 偷偷用了用户的窗口」。
        """
        for port in (self.port, 9223, 9334, 9335, 9444):
            try:
                cdp.list_targets(port, timeout=1.0)
            except Exception:  # noqa: BLE001
                continue
            ua = self._browser_ua(cdp, port)
            if ua and "headlesschrome" in ua.lower():
                return port
        return None

    def _browser_ua(self, cdp: Any, port: int) -> Optional[str]:
        """读浏览器级 UA（**走浏览器端点**，不碰 page target）。

        为什么不用 page target：Chrome 的**一个 page target 同时只允许一个
        DevTools 客户端** ⇒ 在主会话开着的时候另连 page 会把主会话**顶掉**
        （`nt_cdp_exec.capture_network` 的注释记着这条坑）。
        ⇒ 用 `/json/version` 里的**浏览器级** ws 端点问 `Browser.getVersion`。
        """
        try:
            import urllib.request as _u
            with _u.urlopen(f"http://127.0.0.1:{port}/json/version", timeout=3.0) as resp:
                meta = json.loads(resp.read().decode("utf-8", "replace"))
            ws_url = meta.get("webSocketDebuggerUrl")
            if not ws_url:
                return None
            sock = cdp.ws_connect(ws_url, timeout=5.0)
            client = cdp.WsClient(sock)
            try:
                client.send_text(json.dumps({"id": 1, "method": "Browser.getVersion", "params": {}}))
                deadline = time.monotonic() + 5.0
                while time.monotonic() < deadline:
                    raw = client.recv_text()
                    msg = json.loads(raw)
                    if msg.get("id") == 1:
                        return (msg.get("result") or {}).get("userAgent")
            finally:
                client.close()
        except Exception:  # noqa: BLE001
            return None
        return None

    def _probe_version(self, cdp: Any) -> Optional[Dict[str, Any]]:
        ua = self._browser_ua(cdp, self.port)
        if not ua:
            return None
        return {"ua": ua, "headless": "headlesschrome" in ua.lower()}

    def _launch(self, cdp: Any) -> None:
        """启动**自己的**浏览器（持久 profile）。"""
        self.profile.mkdir(parents=True, exist_ok=True)
        chrome = cdp.find_chrome()
        cmd = [
            chrome,
            f"--remote-debugging-port={self.port}",
            f"--user-data-dir={self.profile}",
            "--no-first-run",
            "--no-default-browser-check",
        ]
        if self.headless:
            cmd.append("--headless=new")  # 新版 headless 才保留 CDP
        try:
            proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as e:
            raise FetchFailure("session_unavailable", f"启动自己的浏览器失败：{e}") from e
        self._launched_pid = proc.pid
        try:
            cdp.wait_for_devtools(self.port, timeout=max(10.0, self.boot_timeout))
        except Exception as e:  # noqa: BLE001
            self.close()
            raise FetchFailure(
                "session_unavailable",
                f"自己的浏览器没起来（port={self.port}，等 {self.boot_timeout:.0f}s）：{e}",
            ) from e

    def close(self) -> None:
        if self.session is not None:
            self.session.close()
            self.session = None
        if self._launched_pid:
            _kill_launched(self._launched_pid)
            self._launched_pid = None
        self.opened = False

    # ── 传输 ──
    def _transport(self, url: str) -> Dict[str, Any]:
        if self.session is None:
            raise FetchFailure("session_unavailable", "会话未打开")
        sess = self.session
        sess.clear_events()
        res = sess.send("Page.navigate", {"url": url}, timeout=self.timeout)
        err = res.get("errorText")
        if err:
            raise FetchFailure(classify_net_error(str(err)), f"导航失败：{err}")
        deadline = time.monotonic() + self.timeout
        sess.wait_event(lambda e: e.get("method") == "Page.loadEventFired", deadline)
        if self.wait:
            time.sleep(self.wait)
        doc_status = self._document_status(sess)
        value = sess.evaluate(extraction_js(self.max_links, self.max_text))
        data = parse_extraction_payload(value)
        status = doc_status if doc_status is not None else data.get("status")
        source = "cdp" if doc_status is not None else (
            "navigation-timing" if data.get("status") is not None else "unknown")
        return {
            "status": status,
            "final_url": data.get("final_url") or url,
            "title": data.get("title"),
            "text": data.get("text"),
            "links": data.get("links"),
            "status_source": source,
            "degraded": list(self._notes),
        }

    @staticmethod
    def _document_status(sess: CdpSession) -> Optional[int]:
        """从已收到的 Network 事件里找主文档响应的状态码。"""
        best: Optional[int] = None
        for evt in sess._events:  # noqa: SLF001 - 同模块内协作
            if evt.get("method") != "Network.responseReceived":
                continue
            params = evt.get("params") or {}
            if params.get("type") != "Document":
                continue
            resp = params.get("response") or {}
            code = resp.get("status")
            if isinstance(code, int):
                best = code
        return best


def _kill_launched(pid: int) -> None:
    """只杀**自己**启动的那个浏览器（先核对进程是 Chrome）。"""
    try:
        out = subprocess.run(["ps", "-p", str(pid), "-o", "comm="],
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                             text=True, timeout=5)
        comm = (out.stdout or "").strip()
    except (OSError, subprocess.SubprocessError):
        return
    if "Chrome" not in comm and "Chromium" not in comm and "Edge" not in comm:
        return
    try:
        os.kill(pid, 15)
    except OSError:
        pass


# ── 档 2：用户的真窗口（nt_chrome_real）──────────────────────────────


class UserSession(SessionAdapter):
    """档 2：**用户的**真窗口。

    **不代为启动**用户的浏览器（除非显式 `--allow-launch-user-chrome`）：
       启动会在用户桌面上弹窗 ⇒ 那是**侵入性副作用**，必须由用户决定。
    取 DOM 需要用户**一次性**开关（「查看 > 开发者 > 允许 Apple 事件中的 JavaScript」）：
       开关没开 ⇒ **如实降级**（只报标题/URL，`degraded` 里写明），**不假装拿到了正文**。
    """

    kind = "user"
    session_label = "user(real window)"

    def __init__(self, window: int = 1, timeout: float = DEFAULT_TIMEOUT,
                 allow_launch: bool = False, max_links: int = DEFAULT_MAX_LINKS,
                 max_text: int = DEFAULT_MAX_TEXT, settle: float = 1.5,
                 transport: Optional[Callable[[str], Dict[str, Any]]] = None):
        super().__init__(transport=transport)
        self.window = window
        self.timeout = timeout
        self.allow_launch = allow_launch
        self.max_links = max_links
        self.max_text = max_text
        self.settle = settle
        self._real: Any = None
        self._js_enabled: Optional[bool] = None
        self._launched_app = False
        self._created_window = False
        self._notes: List[str] = []

    # ── 生命周期 ──
    def open(self) -> None:
        self._real = _load_sibling("nt_chrome_real")
        if not self._chrome_running():
            if not self.allow_launch:
                raise FetchFailure(
                    "session_unavailable",
                    "用户的 Chrome 没在运行 ⇒ 档 2 不可用（本能力不代为启动用户的浏览器；"
                    "要启动请显式 --allow-launch-user-chrome）",
                )
            self._launch_chrome()
        self._js_enabled = self._probe_js()
        if self._js_enabled is False:
            self._notes.append(self._JS_DISABLED_NOTE)

    def close(self) -> None:
        self.opened = False
        if self._launched_app:
            # 本次是**我们**启动的用户 Chrome ⇒ 收工**退出它**（恢复用户原来的环境）
            try:
                self._real.osa('tell application "Google Chrome" to quit')  # type: ignore[union-attr]
            except Exception:  # noqa: BLE001
                pass
            self._launched_app = False

    def _chrome_running(self) -> bool:
        """用户的 **GUI** Chrome 是否在跑（**headless 实例不算**）。

        必须排除 `--headless` 的实例：那是**档 1** 自己的浏览器，
           拿它当「用户窗口」⇒ 会用 AppleScript 去驱动**另一个 GUI 实例**
           （AppleScript 会**自动启动** app ⇒ 在用户桌面弹窗）⇒ 副作用不可接受。
        """
        try:
            out = subprocess.run(["pgrep", "-x", "Google Chrome"], stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, text=True, timeout=5)
            if out.returncode != 0:
                return False
            for pid in (out.stdout or "").split():
                args = self._process_args(pid)
                if not args:
                    continue
                if "--headless" in args:
                    continue          # headless ⇒ 档 1 的浏览器，不是用户窗口
                return True
            return False
        except (OSError, subprocess.SubprocessError):
            return False

    @staticmethod
    def _process_args(pid: str) -> str:
        try:
            out = subprocess.run(["ps", "-p", str(pid), "-o", "args="], stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, text=True, timeout=5)
            return (out.stdout or "").strip()
        except (OSError, subprocess.SubprocessError):
            return ""

    def _launch_chrome(self) -> None:
        try:
            subprocess.run(["open", "-a", "Google Chrome"], stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=20, check=False)
        except (OSError, subprocess.SubprocessError) as e:
            raise FetchFailure("session_unavailable", f"启动用户的 Chrome 失败：{e}") from e
        self._launched_app = True
        deadline = time.monotonic() + 20.0
        while time.monotonic() < deadline:
            if self._chrome_running():
                time.sleep(1.0)
                return
            time.sleep(0.5)
        raise FetchFailure("session_unavailable", "启动用户的 Chrome 超时")

    def _probe_js(self) -> Optional[bool]:
        """预检 JS 开关（**在用户当前标签**上跑一句无害的 JS）。"""
        try:
            value = self._real.run_js("1+1", self.window, 1)
            return "2" in str(value)
        except Exception as e:  # noqa: BLE001
            text = str(e)
            if "-1743" in text or "JavaScript" in text or "不允许" in text:
                return False
            if "-1719" in text or "无效的索引" in text or "invalid index" in text.lower():
                return None   # 只是**没有窗口**（不是开关问题）⇒ 稍后开一个窗口
            return None

    # ── 窗口/标签辅助（像人一样：没窗口就按 Cmd+N）──
    #: 降级说明（**如实**告诉调用方「这一档拿不到正文」的原因）
    _JS_DISABLED_NOTE = (
        "js_via_apple_events_disabled：Chrome「允许 Apple 事件中的 JavaScript」没开"
        "（一次性开关：查看 > 开发者 > 允许 Apple 事件中的 JavaScript）"
        "⇒ 本档只能取标题/URL，取不到正文"
    )
    #: 自取标签时用的分隔符（标题/URL 里出现它的概率≈0）
    _SEP = "|||"

    @staticmethod
    def _looks_js_disabled(exc: BaseException) -> bool:
        text = str(exc)
        return ("-1743" in text or "JavaScript" in text or "执行 JavaScript 的功能已关闭" in text
                or "不允许" in text)

    @staticmethod
    def _degraded_payload(url: str, tab: Dict[str, Any], degraded: List[str]) -> Dict[str, Any]:
        """JS 开关没开时的**降级**结果（标题/URL 仍是真的，正文为空且如实标注）。"""
        return {
            "status": None,
            "final_url": tab.get("url") or url,
            "title": tab.get("title") or "",
            "text": "",
            "links": [],
            "status_source": "unknown",
            "degraded": degraded,
        }

    def _osa(self, script: str) -> str:
        try:
            return self._real.osa(script)  # type: ignore[union-attr]
        except Exception as e:  # noqa: BLE001
            raise FetchFailure("session_unavailable", f"用户窗口操作失败：{e}") from e

    def _list_tabs(self) -> List[Dict[str, Any]]:
        """**逐标签**取 (窗口, 序号, 标题, URL)。

        **为什么不直接用 `nt_chrome_real.list_tabs()`**：实测 Chrome 的
        `get {title, URL} of every tab of every window` 在 N>1 标签时返回的是
        **[标题们…, URL们…]**（不是 [t1,u1,t2,u2]）⇒ 按「两个一组」配对会**串位**
        （实测：final_url 拿到了标题、title 拿到了另一个标题）。
        ⇒ 这里**逐个标签**取，并用分隔符拼接 ⇒ 无歧义。
        （`nt_chrome_real.py` 本次**不改**——不在本任务的文件清单内。）
        """
        out: List[Dict[str, Any]] = []
        try:
            wcount = int(self._osa('tell application "Google Chrome" to get count of windows').strip() or 0)
        except FetchFailure:
            return out
        for w in range(1, wcount + 1):
            try:
                n = int(self._osa(
                    'tell application "Google Chrome" to get count of tabs of window %d' % w).strip() or 0)
            except FetchFailure:
                continue
            for t in range(1, n + 1):
                script = (
                    'tell application "Google Chrome"\n'
                    "  set t to title of tab %d of window %d\n"
                    "  set u to URL of tab %d of window %d\n"
                    '  if t is missing value then set t to ""\n'
                    '  return (t as text) & "%s" & (u as text)\n'
                    "end tell" % (t, w, t, w, self._SEP)
                )
                try:
                    raw = self._osa(script)
                except FetchFailure:
                    continue
                title, _, url = raw.partition(self._SEP)
                out.append({"window": w, "tab": t, "title": title.strip(), "url": url.strip()})
        return out

    def _has_window(self) -> bool:
        return any(t.get("window") == self.window for t in self._list_tabs())

    def _open_window(self, url: str) -> int:
        """在用户 Chrome 里**新开一个窗口**并打开 URL（像人按 Cmd+N）。

        只在「用户的 Chrome 一个窗口都没有」时做（否则不该动用户的窗口布局）。
        ⇒ 返回**新窗口的序号**（`make new window` 后新窗口**未必**是 1 ⇒ 实测踩过）。
        """
        script = (
            'tell application "Google Chrome"\n'
            "  make new window\n"
            "  set w to index of front window\n"
            '  set URL of active tab of window w to "%s"\n'
            "  return w\n"
            "end tell" % url.replace('"', '\\"')
        )
        raw = self._osa(script).strip()
        try:
            idx = int(raw.splitlines()[-1].strip())
        except (ValueError, IndexError):
            idx = self.window
        self._created_window = True
        return idx

    def _close_window(self, index: int) -> None:
        try:
            self._osa('tell application "Google Chrome" to close window %d' % int(index))
        except FetchFailure:
            pass

    # ── 传输 ──
    def _transport(self, url: str) -> Dict[str, Any]:
        if self._real is None:
            raise FetchFailure("session_unavailable", "用户会话未打开")
        before = self._list_tabs()
        tab: Dict[str, Any] = {"window": self.window, "tab": 1, "url": "", "title": ""}
        self._created_window = False
        win_index = self.window
        try:
            if self._has_window():
                try:
                    self._real.goto(url, self.window)
                except Exception as e:  # noqa: BLE001
                    raise FetchFailure("session_unavailable", f"用户窗口导航失败：{e}") from e
            else:
                # 用户 Chrome **一个窗口都没有** ⇒ 像人一样开一个（Cmd+N）
                win_index = self._open_window(url)
            # 页面标题是**异步**加载的 ⇒ 等一下再读（否则标题是空的）
            time.sleep(self.settle)
            tab = self._find_new_tab(before, url, win_index)
            degraded = list(self._notes)
            # 窗口刚建好 ⇒ 之前那次预检（没窗口时）不算数 ⇒ **重探一次**
            if self._js_enabled is None:
                self._js_enabled = self._probe_js()
                if self._js_enabled is False:
                    degraded.append(self._JS_DISABLED_NOTE)
            if self._js_enabled is False:
                # 取不到 DOM ⇒ 只报标题/URL（如实降级）
                return self._degraded_payload(url, tab, degraded)
            try:
                value = self._real.run_js(extraction_js(self.max_links, self.max_text),
                                           int(tab.get("window") or win_index),
                                           int(tab.get("tab") or 1))
            except Exception as e:  # noqa: BLE001
                if self._looks_js_disabled(e):
                    # 开关其实没开 ⇒ **降级**（不硬失败）：标题/URL 仍拿得到
                    self._js_enabled = False
                    degraded.append(self._JS_DISABLED_NOTE)
                    return self._degraded_payload(url, tab, degraded)
                raise FetchFailure("session_unavailable", f"用户窗口取 DOM 失败：{e}") from e
            data = parse_extraction_payload(value)
            return {
                "status": data.get("status"),
                "final_url": data.get("final_url") or tab.get("url") or url,
                "title": data.get("title") or tab.get("title") or "",
                "text": data.get("text"),
                "links": data.get("links"),
                "status_source": "navigation-timing" if data.get("status") is not None else "unknown",
                "degraded": degraded,
            }
        finally:
            # 纪律：收工**把自己开的标签/窗口关掉**（像人一样收拾）
            self._close_tab(tab)
            if self._created_window:
                self._close_window(int(tab.get("window") or win_index))

    def _close_tab(self, tab: Dict[str, Any]) -> None:
        """关掉本次开的那个标签（尽力而为；失败不报错）。"""
        if not tab or not tab.get("url"):
            return
        script = (
            'tell application "Google Chrome"\n'
            "  try\n"
            "    close tab %d of window %d\n"
            "  end try\n"
            "end tell" % (int(tab.get("tab") or 1), int(tab.get("window") or self.window))
        )
        try:
            self._real.osa(script)  # type: ignore[union-attr]
        except Exception:  # noqa: BLE001
            pass

    def _tab_snapshot(self) -> List[Dict[str, Any]]:
        """（兼容旧接口）标签快照 —— 现在走**稳健**的逐标签取法。"""
        try:
            return self._list_tabs()
        except Exception:  # noqa: BLE001
            return []

    def _find_new_tab(self, before: List[Dict[str, Any]], url: str = "",
                      window_index: int = 0) -> Dict[str, Any]:
        """找到刚开的那个标签：先按 **URL 匹配**，再退到「新增的那个」。"""
        after = self._list_tabs()
        before_keys = {(t.get("window"), t.get("url"), t.get("tab")) for t in before}
        target = (url or "").rstrip("/")
        for t in after:
            if (t.get("window"), t.get("url"), t.get("tab")) in before_keys:
                continue
            if target and (t.get("url") or "").rstrip("/").startswith(target):
                return dict(t)
        for t in after:
            if (t.get("window"), t.get("url"), t.get("tab")) not in before_keys:
                if not window_index or t.get("window") == window_index:
                    return dict(t)
        same = [t for t in after if not window_index or t.get("window") == window_index]
        if same:
            return dict(same[-1])
        return {"window": window_index or self.window, "tab": 1, "url": "", "title": ""}


# ═══════════════════════════════════════════════════════════════════════
# ⑨ 编排（两档走**同一条**流水线 ⇒ 形状一致）
# ═══════════════════════════════════════════════════════════════════════


def blank_result(url: str, session_requested: str) -> Dict[str, Any]:
    """造一个**键齐全**的空结果（⇒ 任何路径下形状都不漂）。"""
    return {
        "url": url,
        "final_url": "",
        "status": None,
        "title": "",
        "text": "",
        "links": [],
        "fetched_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "session": None,
        "session_requested": session_requested,
        "degraded": [],
        "error": None,
        "fingerprint": "",
        "bytes": 0,
        "duration_ms": 0,
        "from_cache": False,
        "duplicate": False,
        "duplicate_of": None,
        "robots": {"status": "not_checked", "rule": ""},
        "status_source": "unknown",
        "browser": {"headless": None, "ua": None},
    }


def error_payload(kind: str, message: str, extra: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
    code, text, hint = FAILURE_KINDS.get(kind, FAILURE_KINDS["unclassified"])
    payload = {"kind": kind, "code": code, "message": message or text, "hint": hint}
    if extra:
        payload.update(extra)
    return payload


class WebAccess:
    """通用访问层的编排器（**与站点无关**）。"""

    def __init__(self, session: SessionAdapter, cache: WebCache, robots: RobotsClient,
                 gate: HostGate, budget: Budget, opts: Dict[str, Any]):
        self.session = session
        self.cache = cache
        self.robots = robots
        self.gate = gate
        self.budget = budget
        self.opts = opts

    # ── 单 URL ──
    def fetch(self, url: str) -> Dict[str, Any]:
        started = time.monotonic()
        result = blank_result(url, str(self.opts.get("session_requested") or self.session.kind))
        try:
            self._fetch_inner(url, result)
        except FetchFailure as e:
            result["error"] = error_payload(e.kind, e.message, e.extra)
        except Exception as e:  # noqa: BLE001
            result["error"] = error_payload("unclassified", f"未预期错误：{e!r}")
        result["duration_ms"] = int((time.monotonic() - started) * 1000)
        self._log(result)
        return result

    def _fetch_inner(self, url: str, result: Dict[str, Any]) -> None:
        norm = normalize_url(url)
        result["url"] = norm
        result["browser"] = dict(self.session.browser_info)
        max_age = int(self.opts.get("max_age", DEFAULT_MAX_AGE))
        offline = bool(self.opts.get("offline"))

        # ① 先查缓存（命中 ⇒ 不发网络请求；**按档隔离** ⇒ 不会把别的档的内容当本档）
        cached = self.cache.lookup_url(norm, max_age, scope=self.session.kind)
        if cached is not None:
            self._fill_from_cache(result, cached)
            return
        if offline:
            raise FetchFailure("cache_miss", f"离线模式且缓存未命中：{norm}")

        # ② 配额（页数）
        self.budget.take_page()

        # ③ robots（读取并尊重；未判定就如实说未判定）
        robots = self.robots.fetch_rules(norm)
        result["robots"] = {"status": robots["status"], "rule": robots.get("rule") or ""}
        if robots["status"] == "unknown":
            result["degraded"].append("robots_unverified：robots.txt 未判定（取不到/解析不了）")
        if robots["status"] == "disallowed":
            raise FetchFailure("robots_disallowed",
                               f"robots.txt 不允许抓取该路径（{robots.get('rule')}）")

        # ④ 限速（同 host 串行 + 最小间隔）—— **锁覆盖整个请求**（否则并发照旧）
        with self.gate.slot(host_of(norm)):
            # ⑤ 真取（两档同一接口）
            raw = self.session.fetch(norm)
        result["session"] = self.session.kind
        result["browser"] = dict(self.session.browser_info)
        result["degraded"].extend(raw.get("degraded") or [])
        result["final_url"] = raw.get("final_url") or norm
        result["status"] = raw.get("status")
        result["status_source"] = raw.get("status_source") or "unknown"
        result["title"] = raw.get("title") or ""
        result["text"] = raw.get("text") or ""
        result["links"] = raw.get("links") or []
        result["bytes"] = int(raw.get("bytes") or content_bytes(result["title"], result["text"]))

        # ⑥ 字节配额（超了 ⇒ budget_exceeded）
        self.budget.check_bytes(result["bytes"])

        # ⑦ 指纹 + 幂等（**先查再用**）
        fingerprint = content_fingerprint(result["title"], result["text"])
        result["fingerprint"] = fingerprint

        # ⑧ 失败分类（状态码 / 需要账号 / 挑战）—— **先算结论，不急着抛**：
        #    结论要**一起写进缓存**，否则「缓存命中」会把 404 当成功（实测过的真 bug）。
        verdict = self._judge(result, raw)

        if not self.opts.get("no_cache"):
            payload = {
                "fingerprint": fingerprint,
                "final_url": result["final_url"],
                "status": result["status"],
                "title": result["title"],
                "text": result["text"],
                "links": result["links"],
                "bytes": result["bytes"],
                "fetched_at": result["fetched_at"],
                "session": result["session"],
                "status_source": result["status_source"],
                "robots": result["robots"],
                "error": error_payload(verdict[0], verdict[1], verdict[2]) if verdict else None,
            }
            _, duplicate_of = self.cache.put(norm, payload, scope=self.session.kind)
            if duplicate_of:
                result["duplicate"] = True
                result["duplicate_of"] = duplicate_of
                result["degraded"].append(f"duplicate_content：内容指纹已存在（{duplicate_of}）⇒ 不重复产出")

        if verdict:
            raise FetchFailure(verdict[0], verdict[1], verdict[2])

    @staticmethod
    def _judge(result: Dict[str, Any], raw: Dict[str, Any]):
        """判定这一页算不算成功。返回 `(kind, message, extra)` 或 None。"""
        obstacle = raw.get("obstacle") or detect_obstacle(
            result["status"], result["final_url"], result["title"], result["text"])
        status = result["status"]
        if obstacle:
            kind = obstacle["kind"]
            return (kind, f"{FAILURE_KINDS[kind][1]}（命中：{obstacle.get('matched')}）",
                    {"detected_by": "heuristic", "matched": obstacle.get("matched")})
        if isinstance(status, int) and (status < 200 or status >= 400):
            return ("http_status", f"HTTP {status}", {"status": status})
        if status is None:
            result["degraded"].append("status_unknown：没拿到 HTTP 状态码（如实留空，不猜）")
        return None

    def _fill_from_cache(self, result: Dict[str, Any], cached: Dict[str, Any]) -> None:
        result["final_url"] = cached.get("final_url") or result["url"]
        result["status"] = cached.get("status")
        result["title"] = cached.get("title") or ""
        result["text"] = cached.get("text") or ""
        result["links"] = cached.get("links") or []
        result["bytes"] = int(cached.get("bytes") or 0)
        result["fingerprint"] = cached.get("fingerprint") or ""
        result["fetched_at"] = cached.get("fetched_at") or result["fetched_at"]
        result["session"] = cached.get("session")
        result["status_source"] = cached.get("status_source") or "cache"
        result["from_cache"] = True
        if isinstance(cached.get("robots"), dict):
            result["robots"] = cached["robots"]
        result["degraded"].append("cache_hit：命中缓存（未发网络请求）")
        # 判定**一起缓存** ⇒ 缓存命中时的结论与首次抓取一致（404 仍是 404）
        cached_error = cached.get("error")
        if isinstance(cached_error, dict) and cached_error.get("kind"):
            result["error"] = cached_error

    # ── 观测 ──
    def _log(self, result: Dict[str, Any]) -> None:
        err = result.get("error") or {}
        line = {
            "ts": result["fetched_at"],
            "url": result["url"],
            "final_url": result.get("final_url") or "",
            "status": result.get("status"),
            "ms": result.get("duration_ms"),
            "bytes": result.get("bytes"),
            "fp": result.get("fingerprint") or "-",
            "fail": err.get("kind") or "-",
            "session": result.get("session") or "-",
            "cache": bool(result.get("from_cache")),
            "dup": bool(result.get("duplicate")),
        }
        text = json.dumps(line, ensure_ascii=False)
        log_path = self.opts.get("log_path")
        if log_path and not self.opts.get("no_log"):
            try:
                path = Path(log_path).expanduser()
                path.parent.mkdir(parents=True, exist_ok=True)
                with path.open("a", encoding="utf-8") as fh:
                    fh.write(text + "\n")
            except OSError:
                pass
        if self.opts.get("quiet"):
            return
        print(
            "[nt-web-access] {} status={} ms={} bytes={} fp={} fail={} session={}{}".format(
                result["url"],
                result.get("status"),
                result.get("duration_ms"),
                result.get("bytes"),
                (result.get("fingerprint") or "-")[:8] + ("..." if result.get("fingerprint") else ""),
                err.get("kind") or "-",
                result.get("session") or "-",
                " cache" if result.get("from_cache") else "",
            ),
            file=sys.stderr,
        )


# ═══════════════════════════════════════════════════════════════════════
# ⑩ 自检（纯逻辑：**不需要网络 / 不需要浏览器**）
# ═══════════════════════════════════════════════════════════════════════


def _fake_transport(pages: Dict[str, Dict[str, Any]], default: Optional[Dict[str, Any]] = None,
                    error: Optional[FetchFailure] = None) -> Callable[[str], Dict[str, Any]]:
    """假传输层（自检用）：不碰网络、不碰浏览器。"""
    def _t(url: str) -> Dict[str, Any]:
        if error is not None:
            raise error
        return dict(pages.get(url) or default or {})
    return _t


def _selftest() -> int:
    results: List[Tuple[str, bool, str]] = []
    tmp = Path(os.environ.get("TMPDIR", "/tmp")) / f"nt_web_access_selftest_{os.getpid()}"
    tmp.mkdir(parents=True, exist_ok=True)

    # ① robots 解析：allow / disallow / 最长匹配 / UA 组（**最具体者胜**）
    try:
        problems: List[str] = []
        rules = parse_robots(
            "User-agent: *\nDisallow: /private\nAllow: /private/public\n\n"
            "User-agent: NeoTrix\nDisallow: /nope\n"
        )
        ok, rule = rules.allows("/public/ok", ROBOTS_UA)
        if not ok:
            problems.append(f"应当允许 /public/ok，实际拒绝（{rule}）")
        ok, rule = rules.allows("/private/secret", ROBOTS_UA)
        if ok:
            problems.append("应当拒绝 /private/secret（* 组规则）")
        ok, rule = rules.allows("/private/public/x", ROBOTS_UA)
        if not ok:
            problems.append(f"最长匹配应允许 /private/public/x（{rule}）")
        # 具体组命中 ⇒ 覆盖 * 组（RFC 9309 §2.2.1）
        ok, rule = rules.allows("/nope/1", "NeoTrix")
        if ok:
            problems.append("UA 特组应禁 /nope")
        ok, rule = rules.allows("/private/secret", "NeoTrix")
        if not ok:
            problems.append("命中具体组时不应再看 * 组")
        ok, rule = rules.allows("/nope/1", "SomeOtherBot")
        if not ok:
            problems.append("其它 UA 不该被 NeoTrix 的规则影响")
        ok, rule = rules.allows("/private/secret", "SomeOtherBot")
        if ok:
            problems.append("其它 UA 仍应受 * 组的 /private 限制")
        results.append(("纯逻辑：robots.txt 解析（allow/disallow/最长匹配/UA 组）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：robots.txt 解析", False, f"异常 {e!r}"))

    # ② robots 缺失/异常 ⇒ 未判定（**不假装尊重**）（注入假 opener ⇒ 不碰网络）
    try:
        problems = []
        def failing_opener(url: str) -> Tuple[int, str]:
            raise socket.gaierror("nodename nor servname provided")
        client = RobotsClient(cache_dir=None, enabled=True, opener=failing_opener)
        info = client.fetch_rules("https://nt-web-access-selftest.invalid/x")
        if info["status"] != "unknown":
            problems.append(f"取不到 robots 时应判 unknown，实际 {info['status']}")
        if "未判定" not in info["rule"]:
            problems.append(f"未判定文案缺失：{info['rule']}")
        # 404 ⇒ 约定允许；200 + disallow ⇒ 禁
        client404 = RobotsClient(cache_dir=None, enabled=True,
                                 opener=lambda u: (404, ""))
        if client404.fetch_rules("https://x.com/a")["status"] != "allowed":
            problems.append("404 应判 allowed（无 robots.txt ⇒ 无限制）")
        client200 = RobotsClient(cache_dir=None, enabled=True,
                                 opener=lambda u: (200, "User-agent: *\nDisallow: /x\n"))
        if client200.fetch_rules("https://x.com/x/y")["status"] != "disallowed":
            problems.append("robots 明禁时应判 disallowed")
        results.append(("纯逻辑：robots 取不到 ⇒ 判「未判定」而非假装尊重", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：robots 未判定判定", False, f"异常 {e!r}"))

    # ③ 网络错误分类（Chromium net::ERR_* 与 Python 异常同一张表）
    try:
        problems = []
        cases = [
            ("net::ERR_NAME_NOT_RESOLVED", "dns"),
            ("net::ERR_CONNECTION_REFUSED", "connect"),
            ("net::ERR_TIMED_OUT", "timeout"),
            ("net::ERR_CONNECTION_RESET", "connect"),
            ("net::ERR_ADDRESS_UNREACHABLE", "connect"),
            ("net::ERR_SOMETHING_ELSE", "unclassified"),
        ]
        for text, want in cases:
            got = classify_net_error(text)
            if got != want:
                problems.append(f"{text} ⇒ {got}（期望 {want}）")
        if classify_exception(socket.gaierror("nodename nor servname")) != "dns":
            problems.append("gaierror 应判 dns")
        if classify_exception(TimeoutError("timed out")) != "timeout":
            problems.append("TimeoutError 应判 timeout")
        results.append(("纯逻辑：网络错误分类（dns/connect/timeout/其它）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：网络错误分类", False, f"异常 {e!r}"))

    # ④ 需要账号 / 人机挑战启发式（正例 + 反例；**不按登录 URL 判**）
    try:
        problems = []
        if (detect_obstacle(200, "https://x.com/login", "", "") or {}).get("kind") is not None:
            problems.append("登录 URL 不得被判成需要账号（登录 URL 处理已移除）")
        if (detect_obstacle(200, "https://x.com/", "请登录后查看", "") or {}).get("kind") != "requires_account":
            problems.append("标题里的账号提示未判 requires_account")
        if (detect_obstacle(200, "https://x.com/", "安全验证", "请拖动滑块") or {}).get("kind") != "blocked_or_challenge":
            problems.append("验证页未判 blocked_or_challenge")
        if (detect_obstacle(200, "https://x.com/", "captcha", "") or {}).get("kind") != "blocked_or_challenge":
            problems.append("captcha 未判 blocked_or_challenge")
        if detect_obstacle(200, "https://example.com/", "Example Domain", "This domain is for use in examples."):
            problems.append("正常页被误判成障碍")
        results.append(("纯逻辑：需要账号/挑战启发式（正例 + 反例；登录 URL 不判）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：障碍启发式", False, f"异常 {e!r}"))

    # ⑤ 指纹：稳定 / 内容变则变 / 与 nt_video_digest 口径一致
    try:
        problems = []
        fp1 = content_fingerprint("T", "hello world")
        fp2 = content_fingerprint("T", "hello world")
        fp3 = content_fingerprint("T", "hello world!")
        if fp1 != fp2:
            problems.append("同内容两次指纹不同")
        if fp1 == fp3:
            problems.append("内容变了指纹没变")
        if not re.fullmatch(r"sha256:[0-9a-f]{8}", fp1):
            problems.append(f"指纹口径不符 nt_video_digest（应为 sha256:xxxxxxxx）: {fp1}")
        if content_fingerprint("T", "  a  \n\n\n  b ") != content_fingerprint("T", "a\nb"):
            problems.append("归一化未生效（空白差异应同指纹）")
        results.append(("纯逻辑：内容指纹（稳定/敏感/口径/归一化）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：内容指纹", False, f"异常 {e!r}"))

    # ⑥ 缓存：写 → 按 URL 查 → 按指纹查（**先查再用**）
    try:
        problems = []
        cache = WebCache(root=tmp / "cache", enabled=True)
        payload = {"fingerprint": content_fingerprint("T", "body"), "final_url": "https://x.com/a",
                   "status": 200, "title": "T", "text": "body", "links": [], "bytes": 4,
                   "fetched_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                   "session": "self", "status_source": "cdp"}
        fp, dup = cache.put("https://x.com/a", payload)
        if dup is not None:
            problems.append("首次写入不该判重复")
        hit = cache.lookup_url("https://x.com/a", max_age=3600)
        if not hit:
            problems.append("按 URL 查缓存未命中")
        if hit and hit.get("text") != "body":
            problems.append("缓存内容不对")
        if cache.lookup_url("https://x.com/a", max_age=0) is not None:
            problems.append("max-age=0 时不该命中")
        fp2, dup2 = cache.put("https://x.com/b", dict(payload))
        if dup2 != "https://x.com/a":
            problems.append(f"同内容不同 URL 应判重复（得到 {dup2}）")
        results.append(("纯逻辑：缓存往返（URL 查/指纹查/重复判定）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：缓存往返", False, f"异常 {e!r}"))

    # ⑦ 配额：页数/字节超限 ⇒ budget_exceeded
    try:
        problems = []
        budget = Budget(max_pages=2, max_bytes=100)
        budget.take_page()
        budget.take_page()
        try:
            budget.take_page()
            problems.append("页数超限未被拒")
        except FetchFailure as e:
            if e.kind != "budget_exceeded":
                problems.append(f"页数超限分类不对：{e.kind}")
        try:
            budget.check_bytes(200)
            problems.append("字节超限未被拒")
        except FetchFailure as e:
            if e.kind != "budget_exceeded":
                problems.append(f"字节超限分类不对：{e.kind}")
        results.append(("纯逻辑：配额超限 ⇒ budget_exceeded", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：配额", False, f"异常 {e!r}"))

    # ⑧ 限速门：同 host 串行 + 最小间隔（注入假时钟 ⇒ 不真等）
    try:
        problems = []
        events: List[Tuple[str, str]] = []
        state = {"t": 0.0}

        def fake_clock() -> float:
            return state["t"]

        def fake_sleep(d: float) -> None:
            state["t"] += d

        gate = HostGate(min_interval=1.0, clock=fake_clock, sleep=fake_sleep)
        gate.acquire("a.com")
        events.append(("a.com", f"{state['t']:.1f}"))
        gate.acquire("a.com")
        events.append(("a.com", f"{state['t']:.1f}"))
        if abs(state["t"] - 1.0) > 1e-6:
            problems.append(f"同 host 第二次未等够 1.0s（t={state['t']}）")
        gate.acquire("b.com")
        if abs(state["t"] - 1.0) > 1e-6:
            problems.append(f"不同 host 不该被限速拖慢（t={state['t']}）")
        results.append(("纯逻辑：限速门（同 host 串行+间隔/异 host 不拖慢）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：限速门", False, f"异常 {e!r}"))

    # ⑧b 同 host **绝不并发**（真线程验证；**必须走 slot()**⇒锁覆盖整个请求）
    try:
        problems = []
        state2 = {"in_flight": 0, "max_in_flight": 0}
        lock = threading.Lock()
        gate2 = HostGate(min_interval=0.0)

        def worker() -> None:
            with gate2.slot("h.com"):          # ← 临界区 = 整个请求
                with lock:
                    state2["in_flight"] += 1
                    state2["max_in_flight"] = max(state2["max_in_flight"], state2["in_flight"])
                time.sleep(0.02)
                with lock:
                    state2["in_flight"] -= 1

        threads = [threading.Thread(target=worker) for _ in range(6)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        if state2["max_in_flight"] > 1:
            problems.append(f"同 host 出现并发（max_in_flight={state2['max_in_flight']}）")
        # 不同 host ⇒ 允许并行（不被限速拖住）
        state3 = {"in_flight": 0, "max_in_flight": 0}
        def worker2(host: str) -> None:
            with gate2.slot(host):
                with lock:
                    state3["in_flight"] += 1
                    state3["max_in_flight"] = max(state3["max_in_flight"], state3["in_flight"])
                time.sleep(0.05)
                with lock:
                    state3["in_flight"] -= 1
        threads2 = [threading.Thread(target=worker2, args=(f"h{i}.com",)) for i in range(4)]
        for t in threads2:
            t.start()
        for t in threads2:
            t.join()
        if state3["max_in_flight"] < 2:
            problems.append(f"不同 host 应当允许并行（max_in_flight={state3['max_in_flight']}）")
        results.append(("纯逻辑：同 host 绝不并发（6 线程走 slot() 实测）+ 异 host 可并行",
                        not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：同 host 并发检查", False, f"异常 {e!r}"))

    # ⑨ **两档同形**：同一条流水线 + 假传输 ⇒ 键集合完全一致
    try:
        problems = []
        page = {"status": 200, "final_url": "https://x.com/", "title": "T", "text": "body",
                "links": [{"text": "a", "href": "https://x.com/a"}], "status_source": "cdp"}
        shapes = {}
        for kind in ("self", "user"):
            sess = (SelfSession(transport=_fake_transport({}, default=page)) if kind == "self"
                    else UserSession(transport=_fake_transport({}, default=page)))
            acc = WebAccess(
                session=sess,
                cache=WebCache(root=tmp / f"cache_{kind}", enabled=True),
                robots=RobotsClient(cache_dir=None, enabled=False),
                gate=HostGate(0.0),
                budget=Budget(),
                opts={"session_requested": kind, "max_age": 3600, "log_path": None, "no_log": True,
                      "quiet": True, "no_cache": False},
            )
            res = acc.fetch("https://x.com/")
            shapes[kind] = sorted(res.keys())
            if res.get("error"):
                problems.append(f"{kind} 档不该报错：{res['error']}")
            if res.get("status") != 200 or res.get("title") != "T":
                problems.append(f"{kind} 档结果不对：{res.get('status')}/{res.get('title')}")
        if shapes.get("self") != shapes.get("user"):
            problems.append(f"两档键集合不一致：self-only={set(shapes['self']) - set(shapes['user'])} "
                            f"user-only={set(shapes['user']) - set(shapes['self'])}")
        if set(shapes.get("self") or []) != set(RESULT_KEYS):
            problems.append(f"结果键集合与 RESULT_KEYS 不符：缺 {set(RESULT_KEYS) - set(shapes.get('self') or [])}")
        results.append(("纯逻辑：两档同形（键集合逐键比对 + 与 RESULT_KEYS 一致）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：两档同形", False, f"异常 {e!r}"))

    # ⑩ 失败可区分：DNS 故障 ⇒ kind=dns（**不是**笼统 failed）
    try:
        problems = []
        for kind, want_code in (("dns", EXIT_DNS), ("timeout", EXIT_TIMEOUT),
                                ("http_status", EXIT_HTTP_STATUS), ("parse", EXIT_PARSE),
                                ("requires_account", EXIT_REQUIRES_ACCOUNT),
                                ("blocked_or_challenge", EXIT_BLOCKED),
                                ("budget_exceeded", EXIT_BUDGET)):
            sess = SelfSession(transport=_fake_transport({}, error=FetchFailure(kind, "注入的失败")))
            acc = WebAccess(
                session=sess, cache=WebCache(root=tmp / "cache_err", enabled=True),
                robots=RobotsClient(cache_dir=None, enabled=False),
                gate=HostGate(0.0), budget=Budget(),
                opts={"session_requested": "self", "max_age": 3600, "log_path": None,
                      "no_log": True, "quiet": True, "no_cache": False},
            )
            res = acc.fetch("https://x.com/")
            err = res.get("error") or {}
            if err.get("kind") != kind:
                problems.append(f"{kind} ⇒ {err.get('kind')}")
            if err.get("code") != want_code:
                problems.append(f"{kind} 退出码 {err.get('code')}（期望 {want_code}）")
            if err.get("message") == "failed":
                problems.append(f"{kind} 的文案是笼统的 failed")
            if sorted(res.keys()) != sorted(RESULT_KEYS):
                problems.append(f"{kind} 失败路径下键集合漂移")
        results.append(("纯逻辑：失败分类枚举（8 类各自 kind/退出码/文案 + 形状不漂）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：失败分类枚举", False, f"异常 {e!r}"))

    # ⑪ robots 被禁 ⇒ **不发页面请求**（证明「尊重」是真的）
    try:
        problems = []
        called = {"n": 0}

        def counting_transport(url: str) -> Dict[str, Any]:
            called["n"] += 1
            return {"status": 200, "final_url": url, "title": "T", "text": "x", "links": []}

        class FixedRobots(RobotsClient):
            def fetch_rules(self, url: str) -> Dict[str, Any]:
                return {"status": "disallowed", "rule": "disallow /private", "raw": ""}

        sess = SelfSession(transport=counting_transport)
        acc = WebAccess(
            session=sess, cache=WebCache(root=tmp / "cache_robots", enabled=True),
            robots=FixedRobots(cache_dir=None, enabled=True),
            gate=HostGate(0.0), budget=Budget(),
            opts={"session_requested": "self", "max_age": 3600, "log_path": None,
                  "no_log": True, "quiet": True, "no_cache": False},
        )
        res = acc.fetch("https://x.com/private/a")
        if (res.get("error") or {}).get("kind") != "robots_disallowed":
            problems.append(f"应判 robots_disallowed，实际 {(res.get('error') or {}).get('kind')}")
        if called["n"] != 0:
            problems.append(f"robots 禁止时仍发了 {called['n']} 次页面请求")
        results.append(("纯逻辑：robots 禁止 ⇒ 拒绝且**不发页面请求**", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：robots 拒绝路径", False, f"异常 {e!r}"))

    # ⑪b robots **未判定** ⇒ 结果里必须**如实标注**（不假装尊重）
    try:
        problems = []

        class UnknownRobots(RobotsClient):
            def fetch_rules(self, url: str) -> Dict[str, Any]:
                return {"status": "unknown", "rule": "取不到（未判定）", "raw": None}

        sess = SelfSession(transport=_fake_transport({}, default={
            "status": 200, "final_url": "https://x.com/", "title": "T", "text": "x", "links": []}))
        acc = WebAccess(
            session=sess, cache=WebCache(root=tmp / "cache_robots_unknown", enabled=True),
            robots=UnknownRobots(cache_dir=None, enabled=True),
            gate=HostGate(0.0), budget=Budget(),
            opts={"session_requested": "self", "max_age": 3600, "log_path": None,
                  "no_log": True, "quiet": True, "no_cache": False},
        )
        res = acc.fetch("https://x.com/")
        deg = res.get("degraded") or []
        if not any("robots" in d for d in deg):
            problems.append(f"robots 未判定未标注到 degraded：{deg}")
        if (res.get("robots") or {}).get("status") != "unknown":
            problems.append(f"robots 状态没如实留成 unknown：{res.get('robots')}")
        results.append(("纯逻辑：robots 未判定 ⇒ 结果里如实标注（不假装尊重）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：robots 未判定标注", False, f"异常 {e!r}"))

    # ⑫ 缓存命中 ⇒ **不发网络请求**（先查再用）
    try:
        problems = []
        called2 = {"n": 0}

        def counting_transport2(url: str) -> Dict[str, Any]:
            called2["n"] += 1
            return {"status": 200, "final_url": url, "title": "T", "text": "x", "links": []}

        cache3 = WebCache(root=tmp / "cache_hit", enabled=True)
        sess = SelfSession(transport=counting_transport2)
        opts = {"session_requested": "self", "max_age": 3600, "log_path": None,
                "no_log": True, "quiet": True, "no_cache": False}
        acc = WebAccess(session=sess, cache=cache3, robots=RobotsClient(cache_dir=None, enabled=False),
                        gate=HostGate(0.0), budget=Budget(), opts=opts)
        acc.fetch("https://x.com/a")
        acc.fetch("https://x.com/a")
        if called2["n"] != 1:
            problems.append(f"第二次应走缓存，实际网络请求 {called2['n']} 次")
        results.append(("纯逻辑：缓存命中 ⇒ 不发网络请求（先查再用）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：缓存命中路径", False, f"异常 {e!r}"))

    # ⑫b 缓存命中 ⇒ **判定一致**（404 缓存后仍报 http_status，不能变成功）
    try:
        problems = []
        cache4 = WebCache(root=tmp / "cache_verdict", enabled=True)
        sess = SelfSession(transport=_fake_transport({}, default={
            "status": 404, "final_url": "https://x.com/404", "title": "Not Found",
            "text": "nope", "links": [], "status_source": "cdp"}))
        opts4 = {"session_requested": "self", "max_age": 3600, "log_path": None,
                 "no_log": True, "quiet": True, "no_cache": False}
        acc4 = WebAccess(session=sess, cache=cache4, robots=RobotsClient(cache_dir=None, enabled=False),
                         gate=HostGate(0.0), budget=Budget(), opts=opts4)
        first = acc4.fetch("https://x.com/404")
        second = acc4.fetch("https://x.com/404")
        if (first.get("error") or {}).get("kind") != "http_status":
            problems.append(f"首次应判 http_status，实际 {(first.get('error') or {}).get('kind')}")
        if (second.get("error") or {}).get("kind") != "http_status":
            problems.append(f"缓存命中后判定漂移（变成成功）实际 {(second.get('error') or {}).get('kind')}")
        if not second.get("from_cache"):
            problems.append("第二次应命中缓存")
        results.append(("纯逻辑：缓存命中 ⇒ 判定一致（404 仍是 404）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：缓存判定一致性", False, f"异常 {e!r}"))

    # ⑫c 缓存**按档隔离**：档 1 的内容**不**能给档 2 用（否则跨档拿到错内容）
    try:
        problems = []
        cache5 = WebCache(root=tmp / "cache_scope", enabled=True)
        calls = {"self": 0, "user": 0}

        def mk_transport(kind: str):
            def _t(url: str) -> Dict[str, Any]:
                calls[kind] += 1
                return {"status": 200, "final_url": url, "title": "T", "text": "body",
                        "links": [], "status_source": "cdp"}
            return _t

        opts5 = {"session_requested": "self", "max_age": 3600, "log_path": None,
                 "no_log": True, "quiet": True, "no_cache": False}
        acc_self = WebAccess(session=SelfSession(transport=mk_transport("self")), cache=cache5,
                              robots=RobotsClient(cache_dir=None, enabled=False),
                              gate=HostGate(0.0), budget=Budget(), opts=opts5)
        acc_self.fetch("https://x.com/same")
        acc_user = WebAccess(session=UserSession(transport=mk_transport("user")), cache=cache5,
                              robots=RobotsClient(cache_dir=None, enabled=False),
                              gate=HostGate(0.0), budget=Budget(), opts=opts5)
        res_user = acc_user.fetch("https://x.com/same")
        if calls["user"] != 1:
            problems.append(f"档 2 不该复用档 1 的缓存（网络调用 {calls['user']} 次）")
        if res_user.get("from_cache"):
            problems.append("档 2 命中了档 1 的缓存条目")
        results.append(("纯逻辑：缓存按档隔离（档 2 不吃档 1 的缓存）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：缓存按档隔离", False, f"异常 {e!r}"))

    # ⑬ 离线 + 缓存未命中 ⇒ cache_miss（不是笼统 failed）
    try:
        problems = []
        sess = SelfSession(transport=_fake_transport({}))
        acc = WebAccess(
            session=sess, cache=WebCache(root=tmp / "cache_off", enabled=True),
            robots=RobotsClient(cache_dir=None, enabled=False),
            gate=HostGate(0.0), budget=Budget(),
            opts={"session_requested": "self", "max_age": 3600, "log_path": None, "no_log": True,
                  "quiet": True, "offline": True, "no_cache": False},
        )
        res = acc.fetch("https://x.com/never-seen")
        err = res.get("error") or {}
        if err.get("kind") != "cache_miss":
            problems.append(f"离线未命中应判 cache_miss，实际 {err.get('kind')}")
        results.append(("纯逻辑：离线未命中 ⇒ cache_miss", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：离线路径", False, f"异常 {e!r}"))

    # ⑭ 抽取 JS：两档**同一段** ⇒ 形状一致的前提
    try:
        problems = []
        js = extraction_js(10, 1000)
        if "document" not in js or "querySelectorAll" not in js:
            problems.append("抽取 JS 形态不对")
        if "__MAXL__" in js or "__MAXT__" in js:
            problems.append("抽取 JS 占位符没替换")
        if "\\" in js:
            problems.append("抽取 JS 含反斜杠（AppleScript 嵌入易炸）")
        payload = parse_extraction_payload(
            '{"title":"T","text":"body","links":[{"text":"a","href":"h"}],"href":"https://x.com/","status":200}')
        if payload["title"] != "T" or payload["status"] != 200 or len(payload["links"]) != 1:
            problems.append(f"抽取结果解析不对：{payload}")
        results.append(("纯逻辑：抽取 JS/解析（两档共用 + 无反斜杠）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：抽取 JS", False, f"异常 {e!r}"))

    # ⑮ URL 归一化 + 缓存键
    try:
        problems = []
        if normalize_url("example.com") != "https://example.com/":
            problems.append(f"scheme 补全不对：{normalize_url('example.com')}")
        try:
            normalize_url("ftp://x.com/")
            problems.append("非 http(s) 未被拒")
        except FetchFailure as e:
            if e.kind != "usage":
                problems.append(f"非法 scheme 分类不对：{e.kind}")
        if cache_key("https://x.com/a#frag") != "https://x.com/a":
            problems.append(f"缓存键应去 fragment：{cache_key('https://x.com/a#frag')}")
        results.append(("纯逻辑：URL 归一化 + 缓存键", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：URL 归一化", False, f"异常 {e!r}"))

    print("=== nt_web_access --selftest ===")
    failed = 0
    for name, ok, detail in results:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(results) - failed}/{len(results)} 通过 ===")
    try:
        import shutil
        shutil.rmtree(tmp, ignore_errors=True)
    except Exception:  # noqa: BLE001
        pass
    return 1 if failed else 0


# ═══════════════════════════════════════════════════════════════════════
# ⑪ CLI
# ═══════════════════════════════════════════════════════════════════════


def build_session(args: argparse.Namespace) -> SessionAdapter:
    if args.session == "user":
        return UserSession(window=args.user_window, timeout=args.timeout,
                           allow_launch=args.allow_launch_user_chrome,
                           max_links=args.max_links, max_text=args.max_text)
    return SelfSession(port=args.port, headless=not args.no_headless, timeout=args.timeout,
                       wait=args.wait, allow_attach=not args.no_attach, profile=args.profile,
                       max_links=args.max_links, max_text=args.max_text,
                       boot_timeout=args.boot_timeout)


def collect_urls(args: argparse.Namespace) -> List[str]:
    urls = list(args.url or [])
    if args.urls_file:
        path = Path(args.urls_file).expanduser()
        try:
            for line in path.read_text(encoding="utf-8").splitlines():
                line = line.strip()
                if line and not line.startswith("#"):
                    urls.append(line)
        except OSError as e:
            raise FetchFailure("usage", f"读 urls 文件失败：{e}") from e
    return urls


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(
        description="通用「访问某个 URL」能力（两档会话：self=自己的 headless 浏览器 / user=用户真窗口）",
    )
    ap.add_argument("--url", action="append", help="要访问的 URL（可重复）")
    ap.add_argument("--urls-file", default="", help="URL 列表文件（一行一个，# 开头为注释）")
    ap.add_argument("--session", choices=("self", "user"), default="self",
                    help="用哪一档会话（**显式声明**）：self=自己的 headless 浏览器（默认）/ user=用户真窗口")
    ap.add_argument("--port", type=int, default=DEFAULT_PORT, help="档 1 的 CDP 端口（默认 9222）")
    ap.add_argument("--no-headless", action="store_true", help="档 1 不带 --headless（会开 UI 窗口，慎用）")
    ap.add_argument("--no-attach", action="store_true", help="档 1 不复用已有 headless 实例（每次新起）")
    ap.add_argument("--profile", default="", help="档 1 的 profile 目录（默认 ~/.neotrix/chrome-profile ⇒ cookie/缓存持久）")
    ap.add_argument("--user-window", type=int, default=1, help="档 2 的窗口序号（1 起）")
    ap.add_argument("--allow-launch-user-chrome", action="store_true",
                    help="档 2：允许**代为启动**用户的 Chrome（会在用户桌面弹窗 ⇒ 默认关闭）")
    ap.add_argument("--timeout", type=float, default=DEFAULT_TIMEOUT, help="单页超时秒（默认 30）")
    ap.add_argument("--boot-timeout", type=float, default=DEFAULT_BOOT_TIMEOUT,
                    help="档 1 等浏览器 DevTools 端口就绪的秒数（默认 60；首启建 profile 较慢）")
    ap.add_argument("--wait", type=float, default=DEFAULT_WAIT, help="导航后额外等待秒（默认 0.5，等前端渲染）")
    ap.add_argument("--rate", type=float, default=DEFAULT_RATE, help="同 host 相邻请求最小间隔秒（默认 1.0）")
    ap.add_argument("--max-pages", type=int, default=DEFAULT_MAX_PAGES, help="本次抓取页数上限（默认 20）")
    ap.add_argument("--max-bytes", type=int, default=DEFAULT_MAX_BYTES, help="本次抓取字节上限（默认 2000000）")
    ap.add_argument("--max-text", type=int, default=DEFAULT_MAX_TEXT, help="单页正文字符上限（默认 200000）")
    ap.add_argument("--max-links", type=int, default=DEFAULT_MAX_LINKS, help="单页链接数上限（默认 200）")
    ap.add_argument("--max-age", type=int, default=DEFAULT_MAX_AGE, help="缓存新鲜度秒（默认 3600）")
    ap.add_argument("--offline", action="store_true", help="**只读缓存**（不发任何网络请求）")
    ap.add_argument("--no-cache", action="store_true", help="不读也不写缓存")
    ap.add_argument("--ignore-robots", action="store_true", help="**显式**跳过 robots.txt（会在结果里如实标注）")
    ap.add_argument("--cache-dir", default=str(DEFAULT_CACHE_DIR), help="缓存目录（默认 ~/.neotrix/web_cache，不在仓内）")
    ap.add_argument("--log", default=str(DEFAULT_LOG_PATH), help="结构化日志路径（默认 ~/.neotrix/web_access.log）")
    ap.add_argument("--no-log", action="store_true", help="不写日志文件")
    ap.add_argument("--quiet", action="store_true", help="不打印 stderr 摘要行")
    ap.add_argument("--output", choices=("json", "jsonl", "text"), default="json", help="输出格式（默认 json）")
    ap.add_argument("--jobs", type=int, default=1, help="并发档数（**同 host 仍串行**，默认 1）")
    ap.add_argument("--selftest", action="store_true", help="纯逻辑自检（不需要网络/浏览器）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    try:
        urls = collect_urls(args)
    except FetchFailure as e:
        print(f"[nt-web-access] ERROR: {e.message}", file=sys.stderr)
        return FAILURE_KINDS[e.kind][0]
    if not urls:
        ap.print_usage()
        print("[nt-web-access] 需要 --url 或 --urls-file（或 --selftest）", file=sys.stderr)
        return EXIT_USAGE

    cache = WebCache(root=Path(args.cache_dir), enabled=not args.no_cache)
    robots = RobotsClient(cache_dir=Path(args.cache_dir), max_age=args.max_age,
                          timeout=min(10.0, args.timeout), enabled=not args.ignore_robots)
    gate = HostGate(min_interval=args.rate)
    budget = Budget(max_pages=args.max_pages, max_bytes=args.max_bytes)
    opts = {
        "session_requested": args.session,
        "max_age": args.max_age,
        "offline": args.offline,
        "no_cache": args.no_cache,
        "log_path": args.log,
        "no_log": args.no_log,
        "quiet": args.quiet,
    }

    session = build_session(args)
    try:
        session.open()
    except FetchFailure as e:
        payload = error_payload(e.kind, e.message, e.extra)
        print(f"[nt-web-access] ERROR: {e.kind}: {e.message}", file=sys.stderr)
        print(json.dumps({"url": urls[0], "session": None,
                          "session_requested": args.session, "error": payload},
                         ensure_ascii=False), )
        return payload["code"]
    except Exception as e:  # noqa: BLE001
        print(f"[nt-web-access] ERROR: 会话打开失败：{e!r}", file=sys.stderr)
        return EXIT_SESSION

    acc = WebAccess(session=session, cache=cache, robots=robots, gate=gate, budget=budget, opts=opts)
    results: List[Dict[str, Any]] = []
    try:
        if args.jobs > 1 and len(urls) > 1:
            from concurrent.futures import ThreadPoolExecutor
            with ThreadPoolExecutor(max_workers=args.jobs) as pool:
                results = list(pool.map(acc.fetch, urls))
        else:
            results = [acc.fetch(u) for u in urls]
    finally:
        try:
            session.close()
        except Exception:  # noqa: BLE001
            pass

    if args.output == "jsonl":
        for res in results:
            print(json.dumps(res, ensure_ascii=False))
    elif args.output == "text":
        for res in results:
            err = res.get("error") or {}
            print("{}\tstatus={}\ttitle={}\tchars={}\tfp={}\tfail={}".format(
                res["url"], res.get("status"), (res.get("title") or "")[:60],
                len(res.get("text") or ""), res.get("fingerprint") or "-",
                err.get("kind") or "-"))
    else:
        print(json.dumps(results[0] if len(results) == 1 else results, ensure_ascii=False, indent=1))

    failed = [r for r in results if r.get("error")]
    if not failed:
        return EXIT_OK
    if len(failed) == len(results):
        return int((failed[0].get("error") or {}).get("code") or EXIT_UNCLASSIFIED)
    return 2  # 部分失败（与 nt_video_digest 口径一致：0 全成 / 2 部分失败）


if __name__ == "__main__":
    raise SystemExit(main())
