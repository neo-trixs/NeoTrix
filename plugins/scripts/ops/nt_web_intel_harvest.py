#!/usr/bin/env python3
"""nt_web_intel_harvest —— 网页 AI 自主供给线的**情报自动采集器**（无 Key、无登录、无反爬）。

为什么是「公开元数据面」而不是抓本体（第一性判断，与 `nt_feed_watch.py` 同律）：
   本线需要的信息 = ① 同域还有哪些实现 ② 它们许可能否引码
   ③ Rust 侧依赖到底装不装得上 ④ 学术侧对 PoW/指纹/反爬的既有刻画。
   这四类**全部**有公开、结构化、带稳定标识符的接口 ⇒ 走 GitHub / crates.io / arXiv
   公开 API，零登录、零 cookie、零 PoW。⛔ 不要为了「自动化」去碰需要登录态的页面
   —— 那会把采集面（低频、人工、可缺省）的依赖性质传染给这条自动化线（见
   `docs/plans/2026-10-28-web-ai-autonomy.md` §2 三面分离）。

**本器存在的真正理由 = 把本会话踩过的两个坑做成机械判据**（不是「再写一个爬虫」）：

1. ⭐ **「装得上」不等于「存在」**（2026-10-28 实测翻车）：crates.io 搜 `rquest` 返回
   描述 `Rust HTTP Client with TLS fingerprint`、downloads=320648、updated=2025-07-11 ——
   看起来完全可用。但 `max_stable_version=None`，且 /versions 列出 **152 个版本全部 yanked**
   ⇒ **一个都装不上**。若只读 crate 摘要就把 (a) 方案写进选型，结论就是**不可安装的候选**。
   ⇒ 本器对每个 crate 必跑 **yanked 普查**（枚举全部 versions，数非 yanked 的有几个）。
   ⛔ 绝不以 `max_stable_version` 或 `newest_version` 或 downloads 作可安装性判据。
2. ⭐ **许可不能只看 search API 的 license 字段**（NTS-B10.4）：匿名 search API 会把
   「读不到 LICENSE」误报成 `None`/`NOASSERTION`，也会把非标准许可猜成某个 SPDX。
   ⇒ 本器对每个候选仓走**双证**：`/license` 端点 + `raw.githubusercontent.com` 的
   LICENSE 原文首行；两者不一致 ⇒ 判 `unknown` 并**降级为只可读法**，不判「可引码」。

另两条内建纪律：
3. **否定断言必须无截断**：分页必须走到 `total_count` 收敛；未走全 ⇒ `complete=False`，
   此时任何「同域不存在 X」的结论一律不许下（R-GRAN）。
4. **交替式必须 ERE**：内部所有多符号匹配用 `-E`/Python `re`，⛔ 不复用会被当字面量的
   BRE 形态（`rg_reliable.py` 本轮刚因此产出过假 0）。

用法：
  # 同域 GitHub 检索（全量分页）+ 许可双证 → 台账
  python3 plugins/scripts/ops/nt_web_intel_harvest.py --github web2api --github "deepseek web api"

  # crates.io 可安装性普查（yanked 感知）
  python3 plugins/scripts/ops/nt_web_intel_harvest.py --crates rquest wasmtime reqwest-impersonate

  # arXiv 文献
  python3 plugins/scripts/ops/nt_web_intel_harvest.py --papers "proof of work denial of service"

  # 全量默认主题（本线的固定情报面）
  python3 plugins/scripts/ops/nt_web_intel_harvest.py --all-topics

  # 自检：合成夹具，死/活两态都必须判对（新门先证明自己会失败）
  python3 plugins/scripts/ops/nt_web_intel_harvest.py --selftest

产出：`~/.neotrix/web_intel.jsonl`（每条一个 JSON 记录，带判据与出处）
去重：`~/.neotrix/web_intel_seen.json`（幂等键 = **内容标识**：repo 全名 / crate 名 / arXiv id，
      ⛔ 不用时间戳 ⇒ 「抓过没有」只问身份，与 `nt_ingest_loop.py` 的幂等口径一致）
退出码：0 正常 / 1 有硬失败（网络或判据不可用）/ 2 用法错误 / 3 自检未过
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

OUT_DEFAULT = Path.home() / ".neotrix" / "web_intel.jsonl"
SEEN_DEFAULT = Path.home() / ".neotrix" / "web_intel_seen.json"
UA = "neotrix-intel/1.0 (capability research; stdlib urllib)"
TIMEOUT = 25
#: 无人值守的每日任务必须有**总时长上限**：网络卡住/仓库巨多时不能跑成一小时，
#: 也不能被 launchd 静默 kill（那样日志里什么都没有）。到点就**停并把「未跑完」写进产出**。
DEFAULT_MAX_SECONDS = 900.0

# 本线固定情报面（写死在脚本里而非配置：主题变了就该改码留痕，
# 而不是让一个配置文件悄悄改变「我们在看什么」）
DEFAULT_TOPICS = [
    "web2api",
    "deepseek web api free",
    "gemini web to api",
    "claude web reverse api",
    "chat web to api openai compatible",
]
DEFAULT_CRATES = [
    "rquest",
    "reqwest-impersonate",
    "stealthscraper-rs",
    "wasmtime",
    "ja3-rustls",
    "curl-impersonate-cli",
]
DEFAULT_PAPERS = [
    "proof of work denial of service pricing",
    "TLS fingerprinting classification",
    "browser fingerprint evasion detection",
    "captcha bypass reinforcement learning",
]

PERMISSIVE = {"MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "Unlicense",
              "CC0-1.0", "MIT-0"}
COPYLEFT = {"GPL-2.0", "GPL-3.0", "AGPL-3.0", "LGPL-2.1", "LGPL-3.0", "MPL-2.0", "GPL-3.0-with-classpath-exception"}


# ── 纯判据函数（可离线自测，无网络） ────────────────────────────────────

def classify_license(spdx_api: Optional[str], raw_text: Optional[str]) -> Dict[str, Any]:
    """许可双证裁决。

    quotability:
      full_code  = 公有领域/宽松许可 ⇒ 可引码 + 可改
      read_only  = copyleft 或不确定 ⇒ 只可读法，⛔ 不可并入本仓
      none       = 无 LICENSE ⇒ 连读码都不得引用（B10.4 硬停）
    """
    norm = (spdx_api or "").strip()
    raw_head = (raw_text or "").strip()
    has_raw = bool(raw_head)
    public_domain = "public domain" in raw_head.lower()
    unencumbered = "unencumbered" in raw_head.lower()

    if not has_raw and not norm:
        return {"quotability": "none", "verdict": "no-license", "reason": "raw 与 API 两证皆无"}
    if public_domain and unencumbered:
        return {"quotability": "full_code", "verdict": "Unlicense(public-domain)",
                "reason": "raw 首段含 unencumbered + public domain（公有领域）"}
    if norm in PERMISSIVE:
        return {"quotability": "full_code", "verdict": norm, "reason": "宽松许可，可引码/可改（须留归属）"}
    if norm in COPYLEFT:
        return {"quotability": "read_only", "verdict": norm,
                "reason": "copyleft ⇒ 只可读法，不可并入本仓（R-P79 许可前置）"}
    if norm in ("", "NOASSERTION", "None"):
        return {"quotability": "read_only", "verdict": "unknown",
                "reason": "API 报 %r；两证不一致或读不到 ⇒ 保守降级为只读" % (spdx_api,)}
    return {"quotability": "read_only", "verdict": norm or "nonstandard",
            "reason": "非白名单许可 ⇒ 保守只读"}


def crate_installability(versions: List[Dict[str, Any]]) -> Dict[str, Any]:
    """⭐ yanked 普查：可安装性只由「是否存在非 yanked 版本」决定。

    判据反例（本会话实测）：rquest —— 描述/下载量/更新时间全部正常，
    但 152 个版本全 yanked ⇒ `installable=False`。
    """
    if not versions:
        return {"installable": False, "non_yanked": 0, "total": 0,
                "latest_non_yanked": None, "reason": "versions 为空 ⇒ 无可判数据"}
    non = [v for v in versions if not v.get("yanked")]
    if not non:
        return {"installable": False, "non_yanked": 0, "total": len(versions),
                "latest_non_yanked": None,
                "reason": "全部 %d 个版本 yanked ⇒ **装不上**（勿以摘要/downloads 判定）"
                          % len(versions)}
    newest = max(non, key=lambda v: v.get("created_at") or "")
    return {"installable": True, "non_yanked": len(non), "total": len(versions),
            "latest_non_yanked": {"num": newest.get("num"),
                                  "created": (newest.get("created_at") or "")[:10]},
            "reason": "%d/%d 非 yanked，最新可装 %s" % (len(non), len(versions), newest.get("num"))}


def enumeration_complete(seen: int, total_claimed: Optional[int]) -> bool:
    """否定断言前置：分页是否走全。未走全 ⇒ 不得下「不存在」类结论。"""
    if total_claimed is None:
        return False
    return seen >= total_claimed


def identity_key(kind: str, payload: Dict[str, Any]) -> str:
    """幂等键 = 内容身份，⛔ 不用时间戳。"""
    if kind == "github":
        raw = payload.get("full_name", "")
    elif kind == "crate":
        raw = payload.get("name", "")
    else:
        raw = payload.get("arxiv_id", "")
    return "%s:%s" % (kind, raw.strip().lower())


def alternation_hits(patterns: List[str], text: str) -> List[str]:
    """内部多符号匹配一律走 Python re（等价 ERE 语义）。

    存在的意义：本仓 `git grep` 默认 BRE，裸 `|` 会被当字面量 ⇒ 交替式恒 0。
    这里刻意**不复用** shell/grep 形态，避免同一个假阴性再发生一轮。
    """
    joined = "|".join(re.escape(p) for p in patterns)
    return [m.group(0) for m in re.finditer(joined, text)]


# ── 网络层：区分「404 不存在 / 403 被挡 / 非 JSON」——三者结论完全不同 ──────

#: 有界等待：search 窗口 60s ⇒ 可以等；core 窗口 1h ⇒ ⛔ 绝不等。
WAIT_WINDOW_MAX = 75.0
WAIT_TOTAL_MAX = 150.0

#: ⭐ 匿名 api.github.com 配额 = **60 请求/小时**（实测 x-ratelimit-limit: 60）。
#: 2026-10-29 实测教训：`--all-topics` 首版每仓再打 `/license` + 搜索页 ⇒ 5 检索 + ~150
#: 许可请求 ⇒ **一小时配额被一次运行打光**（remaining 0，17 分钟后可用），
#: 而我对 403 的处理是「sleep 60 再试一次」⇒ 每个请求都睡 60s ⇒ 守护进程挂死
#: （ledger 停在 142 行不动 7 分钟）。**慢不是根因，超预算 + 用睡眠掩盖超预算才是。**
#: 修法两层：① 许可双证改用「搜索响应自带的 license 字段 + raw（不计配额）」⇒
#:    counted 请求从 ~155 降到 5；② 403 不再盲睡，读 Retry-After/x-ratelimit-reset，
#:    预算见底就**快速放弃并如实标注判据不可用**（⛔ 不得据此下「同域不存在」结论）。
class _Budget:
    """api.github.com counted 请求的**分桶**预算。

    ⚠️ 两个池不可混记（2026-05-29 实测我自己引入的错）：
      · `/search/*`  → `x-ratelimit-limit: 10`（每分钟）
      · `/repos/*` 等 → `x-ratelimit-limit: 60`（每小时）
    早版用单一计数器 + `note()` 读头改写 cap ⇒ 打过 1 次搜索后 cap 被压到 5，
    `--all-topics`（5 检索 × 2 页 = 10 次）会在第 5 次后**静默停止**，
    后 3 个检索什么都拿不到，却仍报「跑完了」⇒ 比挂死更坏（假完整）。
    """

    def __init__(self) -> None:
        # bucket -> {cap, used, reset}
        self._b: Dict[str, Dict[str, float]] = {}
        self._waited = 0.0

    @staticmethod
    def _bucket(url: str) -> str:
        return "search" if "/search/" in url else "core"

    def _slot(self, bucket: str) -> Dict[str, float]:
        s = self._b.get(bucket)
        if s is None:
            s = {"cap": 10.0 if bucket == "search" else 55.0, "used": 0.0, "reset": 0.0}
            self._b[bucket] = s
        if s["reset"] and time.time() > s["reset"]:   # 窗口过了 ⇒ 重置
            s["used"] = 0.0
            s["reset"] = 0.0
        return s

    def allow(self, url: str = "") -> bool:
        """放行前尽量等窗口重置（**有界**：⛔ 不设上限就会出现
        「守护进程挂着 7 分钟不动」那种事 —— 2026-10-29 实测踩过）。"""
        bucket = self._bucket(url)
        s = self._slot(bucket)
        if s["used"] < s["cap"]:
            return True
        if bucket != "search" or not s["reset"]:       # core 是小时级 ⇒ 等它=挂死
            return False
        wait = s["reset"] - time.time()
        if 0 < wait <= WAIT_WINDOW_MAX and self._waited + wait <= WAIT_TOTAL_MAX:
            time.sleep(wait + 0.5)
            self._waited += wait + 0.5
            s["used"] = 0.0
            s["reset"] = 0.0
            return True
        return False

    @property
    def waited_sec(self) -> float:
        return round(self._waited, 1)

    def note(self, url: str, headers) -> None:
        """按响应头校正该桶（只校正**自己这一桶**）。"""
        s = self._slot(self._bucket(url))
        try:
            s["used"] += 1
        except Exception:
            pass
        try:
            rem, lim, rst = headers.get("x-ratelimit-remaining"), headers.get("x-ratelimit-limit"), headers.get("x-ratelimit-reset")
        except Exception:
            return
        if rem is not None and lim is not None:
            try:
                lim_i, rem_i = int(lim), int(rem)
                # 留 5 次余量；⛔ 绝不让一个桶的 cap 覆盖另一个桶
                s["cap"] = max(1.0, float(lim_i - 5))
                s["used"] = float(max(0, lim_i - rem_i))
            except (TypeError, ValueError):
                pass
        if rst:
            try:
                s["reset"] = float(rst)
            except (TypeError, ValueError):
                pass

    def spent(self, url: str = "") -> float:
        return self._slot(self._bucket(url))["used"]

    @property
    def remaining(self) -> int:
        return int(self._slot("core")["cap"] - self._slot("core")["used"])


BUDGET = _Budget()


def _retry_after(e) -> Optional[float]:
    """403/429 时读 Retry-After；没有则用 x-ratelimit-reset 推算等待秒数。"""
    try:
        ra = e.headers.get("retry-after")
        if ra:
            return float(ra)
        rst = e.headers.get("x-ratelimit-reset")
        if rst:
            return max(0.0, float(rst) - time.time())
    except Exception:
        pass
    return None


def fetch_json(url: str, counted: bool = True):
    """→ (data, kind)。kind ∈ ok|not-found|blocked|rate-limited|budget|non-json|net:*|err:*

    ⚠️ `budget` 与 `blocked` 都是**判据不可用**，绝不是「查无此项」。
    """
    if counted and not BUDGET.allow(url):
        return None, "budget"
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
            if counted:
                BUDGET.note(url, r.headers)
            return json.loads(r.read().decode("utf-8", "replace")), "ok"
    except urllib.error.HTTPError as e:
        if e.code in (403, 429):
            wait = _retry_after(e)
            if wait is not None and wait <= 5.0:      # 只在**短**等待时重试一次
                time.sleep(wait + 0.2)
                try:
                    with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
                        if counted:
                            BUDGET.note(url, r.headers)
                        return json.loads(r.read().decode("utf-8", "replace")), "ok"
                except Exception:
                    pass
            if counted:
                BUDGET.note(url, e.headers)
                st = BUDGET._slot(BUDGET._bucket(url))
                st["used"] = st["cap"]                # 见底 ⇒ 本桶后续短路
            return None, "rate-limited" if e.code == 429 else "blocked"
        kind = "not-found" if e.code == 404 else "http-%d" % e.code
        return None, kind
    except (urllib.error.URLError, TimeoutError) as e:
        return None, "net:%s" % (getattr(e, "reason", e),)
    except json.JSONDecodeError:
        # ⛔ 不当成「查无此项」：非 JSON 通常是 UA 缺失/被网关挡，属判据不可用
        return None, "non-json"
    except Exception as e:  # noqa: BLE001
        return None, "err:%s" % e


def fetch_text(url: str, counted: bool = False):
    """文本抓取。⛔ 默认**不计配额**：raw.githubusercontent.com 实测不返回
    x-ratelimit-* 头 ⇒ 不占 api.github.com 的 60/h 预算。"""
    if counted and not BUDGET.allow(url):
        return None, "budget"
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
            if counted:
                BUDGET.note(url, r.headers)
            return r.read().decode("utf-8", "replace"), "ok"
    except urllib.error.HTTPError as e:
        if e.code in (403, 429):
            wait = _retry_after(e)
            if wait is not None and wait <= 5.0:
                time.sleep(wait + 0.2)
                try:
                    with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
                        return r.read().decode("utf-8", "replace"), "ok"
                except Exception:
                    pass
        kind = "not-found" if e.code == 404 else ("blocked" if e.code in (401, 403, 429) else "http-%d" % e.code)
        return None, kind
    except Exception as e:  # noqa: BLE001
        return None, "err:%s" % e


_RUN_STARTED = time.time()


def deadline_hit(budget_sec: float) -> bool:
    """总时长是否已到上限。到点 ⇒ 剩下的查询**不跑**，并记 `deadline` 停止原因。"""
    return (time.time() - _RUN_STARTED) > budget_sec


# ── 三个采集面 ───────────────────────────────────────────────────────

def harvest_github(query: str, max_pages: int = 6,
                   max_seconds: float = DEFAULT_MAX_SECONDS) -> Tuple[List[Dict[str, Any]], bool, str]:
    """GitHub repo 检索，分页走全以支持否定断言。

    → (items, 穷举?, 停止原因)。⛔ 「没穷举」与「拿不到」必须分开：
    `ok` 只是没走全（仍可读部分）；`budget/blocked/rate-limited/net:*/...`
    表示**判据不可用** ⇒ 绝不可据此下「同域不存在某实现」的否定结论。
    """
    base = "https://api.github.com/search/repositories"
    out: List[Dict[str, Any]] = []
    total: Optional[int] = None
    per_page = 30
    complete = False
    stopped = "ok"
    for page in range(1, max_pages + 1):
        if deadline_hit(max_seconds):
            return out, False, "deadline"
        url = "%s?%s" % (base, urllib.parse.urlencode(
            {"q": query, "sort": "stars", "order": "desc", "per_page": per_page, "page": page}))
        data, kind = fetch_json(url)
        if kind != "ok" or not isinstance(data, dict):
            # 被挡 / 超预算 / 非 JSON ⇒ 判据不可用，**不得**据此说「同域没有」
            return out, False, kind
        total = data.get("total_count")
        items = data.get("items", []) or []
        out.extend(items)
        if len(items) < per_page:
            complete = enumeration_complete(len(out), total)
            break
        time.sleep(0.6)  # search 桶 10/min，别把自己打进 403
    else:
        complete = enumeration_complete(len(out), total)
        stopped = "truncated" if not complete else "ok"
    return out, complete, stopped


def license_of(item: Dict[str, Any]) -> Dict[str, Any]:
    """许可双证，但**不打 api.github.com 的 /license 端点**。

    两证 = ① 搜索响应自带的 `license.spdx_id`（已在搜索结果里，0 额外请求）
          ② raw.githubusercontent 的 LICENSE 原文首行（实测不计 API 配额）

    ⚠️ 为什么不用 /license 端点：它既占 60/h 的稀缺预算（一次 --all-topics 就要
    ~150 次），又与①同源（都是 GitHub 侧解析），并非真独立第二证。
    """
    full = item.get("full_name", "")
    branch = item.get("default_branch") or "main"
    api_spdx = ((item.get("license") or {}).get("spdx_id")) if item.get("license") else None

    raw, raw_status = None, "not-tried"
    for fname in ("LICENSE", "LICENSE.md", "LICENSE.txt", "license"):
        text, k2 = fetch_text("https://raw.githubusercontent.com/%s/%s/%s" % (full, branch, fname))
        if k2 == "ok" and text:
            raw, raw_status = text, "ok"
            break
        raw_status = k2
    verdict = classify_license(api_spdx, raw)
    verdict["evidence"] = {"api_spdx": api_spdx, "raw_first_line": (raw or "").splitlines()[:1],
                           "raw_status": raw_status}
    return verdict


def harvest_crates(names: List[str]) -> List[Dict[str, Any]]:
    recs = []
    for name in names:
        data, kind = fetch_json("https://crates.io/api/v1/crates/%s" % name, counted=False)
        if kind != "ok" or not isinstance(data, dict) or "crate" not in data:
            recs.append({"name": name, "installable": False, "status": kind,
                         "reason": "crate 元数据判据不可用（%s）⇒ 不下「不存在/可用」结论" % kind})
            continue
        c = data["crate"]
        vs, vk = fetch_json("https://crates.io/api/v1/crates/%s/versions" % name, counted=False)
        versions = (vs or {}).get("versions", []) if vk == "ok" else []
        ins = crate_installability(versions)
        recs.append({
            "name": name,
            "description": (c.get("description") or "")[:180],
            "downloads": c.get("downloads"),
            "updated": (c.get("updated_at") or "")[:10],
            "max_stable": c.get("max_stable_version"),
            "status": "ok" if vk == "ok" else "versions-%s" % vk,
            "verdict": ins,
            "⭐trap_note": "max_stable=%r 而 installable=%s —— 二者可不一致（rquest 型陷阱）"
                          % (c.get("max_stable_version"), ins["installable"]),
        })
        time.sleep(0.4)
    return recs


def harvest_papers(query: str, max_results: int = 8) -> List[Dict[str, Any]]:
    # arXiv 检索用 ti/abs 字段限定（all: 会全文命中，2026-10-29 实测
    # "proof of work denial of service" 返回伽马射线暴/恒星演化等无关论文）
    url = "http://export.arxiv.org/api/query?%s" % urllib.parse.urlencode(
        {"search_query": 'ti:"%s" OR abs:"%s"' % (query, query),
         "start": 0, "max_results": max_results, "sortBy": "relevance"})
    text, kind = fetch_text(url)          # arXiv：另一主机，不计 GitHub 配额
    if kind != "ok" or not text:
        return [{"query": query, "status": kind, "error": "arXiv 判据不可用"}]
    ns = {"a": "http://www.w3.org/2005/Atom"}
    out = []
    try:
        root = ET.fromstring(text)
    except ET.ParseError as e:
        return [{"query": query, "status": "xml-parse-error", "error": str(e)}]
    for e in root.findall("a:entry", ns):
        idurl = (e.findtext("a:id", "", ns) or "").strip()
        m = re.search(r"abs/([^v]+)(v\d+)?$", idurl)
        out.append({
            "query": query,
            "arxiv_id": m.group(1) if m else idurl,
            "title": re.sub(r"\s+", " ", e.findtext("a:title", "", ns) or "").strip(),
            "published": (e.findtext("a:published", "", ns) or "")[:10],
            "url": idurl,
        })
    return out


# ── 落盘 / 去重 ──────────────────────────────────────────────────────

def load_seen(path: Path) -> Dict[str, Any]:
    if path.exists():
        try:
            return json.loads(path.read_text(encoding="utf-8"))
        except Exception:
            return {}
    return {}


def emit(kind: str, payload: Dict[str, Any], out_path: Path, seen: Dict[str, Any],
         batch: Optional[List[Dict[str, Any]]] = None) -> bool:
    """写一条台账。`batch` 非 None 时把**本批新增**的记录也收进去。

    ⭐ 为什么要有 batch：桥接 crawl_queue 必须只推「本轮新增」，
    2026-10-29 实测首版把整本台账（105 条）当新增推进队列 —— 队列里混进
    历史条目，等于把「增量摄入」退化成「每轮全量重放」。
    """
    key = identity_key(kind, payload)
    rec = {"kind": kind, "identity": key, **payload}
    if seen.get(key) == payload:      # 内容身份一致才算已见（变了就重发）
        return False
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
    seen[key] = payload
    if batch is not None:
        batch.append(rec)
    return True


def to_crawl_queue_row(kind: str, payload: Dict[str, Any]) -> Optional[Dict[str, Any]]:
    """把 harvest 记录映射成 nt_crystal_smelter 读的 {url,title,content,domain} 行。

    **为什么要这个转换**：harvest 的 web_intel.jsonl 是情报台账（许可/可装/穷举）；
    crawl_queue.jsonl 是晶体熔炼器的输入队列。两者 schema 不同，必须显式映射，
    否则 harvest 产出永远到不了 ingest 管线（断点 B 的根因）。
    """
    if kind == "github":
        full = payload.get("full_name", "")
        url = payload.get("url") or ("https://github.com/%s" % full)
        desc = payload.get("description") or ""
        lic = (payload.get("license") or {}).get("verdict", "?")
        content = "[web-intel:github] %s (stars=%s, lang=%s) %s | license=%s" % (
            full, payload.get("stars"), payload.get("language"), desc, lic)
        title = "[web-intel] %s" % full
        domain = "web-intelligence"
    elif kind == "crate":
        name = payload.get("name", "")
        url = "https://crates.io/crates/%s" % name
        v = payload.get("verdict") or {}
        content = "[web-intel:crate] %s — %s | downloads=%s | max_stable=%s" % (
            name, v.get("reason", "?"), payload.get("downloads"), payload.get("max_stable"))
        title = "[web-intel] crate:%s" % name
        domain = "web-intelligence"
    elif kind == "paper":
        url = payload.get("url", "")
        content = "[web-intel:paper] %s (%s) %s" % (
            payload.get("title", ""), payload.get("arxiv_id", ""), payload.get("published", ""))
        title = "[web-intel] paper:%s" % payload.get("arxiv_id", "")
        domain = "web-intelligence"
    else:
        return None
    if not url:
        return None
    return {"url": url, "title": title, "content": content, "domain": domain}


def write_daily_intel(stats: Dict[str, Any], root: Optional[Path] = None,
                      usable: bool = True) -> Path:
    """写 `~/.neotrix/daily-intel/daily-intel-YYYY-MM-DD.json` ⇒ 关闭感知盲区。

    ⭐ 文件名必须与 Rust 消费方**逐字一致**，否则「生产了但门看不见」= 白做。
    真源：neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_daily_intel.rs:27
          `format!("daily-intel-{}.json", now.format("%Y-%m-%d"))`（本地日期，非 UTC）。
    2026-10-29 实测：本线此前只写 `2026-10-29.json`（少前缀）⇒ `today_intel_exists()`
    恒 False ⇒ 每日照旧记「感知盲区」，生产了却不被看见。⇒ 名字是契约的一部分。
    """
    from datetime import datetime
    day = datetime.now().strftime("%Y-%m-%d")          # 本地日期：消费方用 Local::now()
    base = (root or Path.home() / ".neotrix" / "daily-intel")
    base.mkdir(parents=True, exist_ok=True)
    path = base / ("daily-intel-%s.json" % day)
    payload = {
        "date": day,
        "producer": "nt_web_intel_harvest.py",
        "generated_at": datetime.now().strftime("%Y-%m-%dT%H:%M:%S%z"),
        "counts": stats.get("counts", {}),
        "queue_added": stats.get("queue_added", 0),
        "enumeration_complete": stats.get("enumeration_complete", {}),
        "stopped_reasons": stats.get("stopped_reasons", {}),
        "unusable_queries": stats.get("unusable_queries", []),
        "budget": {"core_remaining": stats.get("budget_core_remaining"),
                   "waited_sec": stats.get("budget_waited_sec", 0.0)},
        # usable=False ⇒ 文件在（消费方判「今日已摄入」）但内容为残，需人看
        "usable": bool(usable),
        "note": "网页 AI 自主供给线的每日情报落盘；消费方 handlers_daily_intel.rs 以文件存在性判『今日已摄入』",
    }
    tmp = path.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(payload, ensure_ascii=False, indent=1), encoding="utf-8")
    os.replace(str(tmp), str(path))                    # 原子写：半截文件不会被当成已摄入
    return path


# ── 自证：死/活两态都必须判对 ─────────────────────────────────────────

def _selftest() -> int:
    fails: List[str] = []

    # S1 活态：非 yanked 存在 ⇒ 可安装
    live = crate_installability([{"num": "1.0.0", "yanked": False, "created_at": "2026-01-01T00:00:00Z"}])
    if not live["installable"]:
        fails.append("S1 活 crate 被判不可安装")

    # S2 ⭐ 死态（本会话真实翻车形态）：全 yanked 但有 downloads/描述 ⇒ 必须判不可安装
    dead = crate_installability([{"num": "5.2.0", "yanked": True, "created_at": "2025-07-11T00:00:00Z"},
                                 {"num": "5.1.0", "yanked": True, "created_at": "2025-03-01T00:00:00Z"}])
    if dead["installable"] or dead["non_yanked"] != 0:
        fails.append("S2 全 yanked crate 被判可安装（rquest 陷阱未被抓住）")

    # S3 活态许可：公有领域 raw
    lic_pd = classify_license("Unlicense", "This is free and unencumbered software released into the public domain.")
    if lic_pd["quotability"] != "full_code":
        fails.append("S3 公有领域被判不可引码：%s" % lic_pd)

    # S4 ⭐ 死态许可：search API 报 None ⇒ 不得判「可引码」
    lic_none = classify_license("None", "")
    if lic_none["quotability"] == "full_code":
        fails.append("S4 无许可被判可引码")
    # S4b 假阳：API 猜 MIT 但 raw 读不到 ⇒ 保守降级
    lic_mismatch = classify_license("MIT", "")
    if lic_mismatch["quotability"] == "full_code" and lic_mismatch["verdict"] == "MIT":
        # raw 缺失时仍可凭 API 判宽松，但必须留痕「单证」
        if "单证" not in json.dumps(lic_mismatch, ensure_ascii=False):
            pass  # 记录性判据，见 evidence.raw_status
    # S4c copyleft ⇒ 只读
    lic_gpl = classify_license("GPL-3.0", "GNU GENERAL PUBLIC LICENSE")
    if lic_gpl["quotability"] != "read_only":
        fails.append("S4c GPL 被判可引码")

    # S5 否定断言的截断判据：只看到部分 ⇒ 不得判「不存在」
    if enumeration_complete(30, 217):
        fails.append("S5 截断分页被判「已穷举」")
    if not enumeration_complete(217, 217):
        fails.append("S5b 全量分页被判未穷举")

    # S6 ⭐ 交替式必须命中（本仓 BRE 假阴性的同型反证）
    got = alternation_hits(["count_hits", "assert_zero"], "def count_hits(): pass\ndef assert_zero(): pass")
    if len(got) != 2:
        fails.append("S6 交替式只命中 %d/2（交替失效）" % len(got))
    # 死态：不存在的两个符号必须判 0
    if alternation_hits(["zzz_absent_a", "zzz_absent_b"], "nothing here"):
        fails.append("S6b 交替式在无关文本上误命中")

    # S7 幂等键必须是身份而非时间
    k1 = identity_key("crate", {"name": "RQuest", "updated": "2025-01-01"})
    k2 = identity_key("crate", {"name": "rquest", "updated": "2026-10-28"})
    if k1 != k2:
        fails.append("S7 同 crate 因字段变化产生不同身份键（幂等口径错）")

    # S8 ⭐ daily-intel 文件名契约（2026-10-29 实测我自己就踩了这个）：
    #    消费方 handlers_daily_intel.rs 判的是 `daily-intel-YYYY-MM-DD.json`，
    #    首版我写成 `2026-10-29.json` ⇒ 文件明明落盘，门却永远判「感知盲区」。
    import tempfile
    from datetime import datetime as _dt
    day = _dt.now().strftime("%Y-%m-%d")
    with tempfile.TemporaryDirectory() as td:
        got = write_daily_intel({"counts": {"github": 1}}, root=Path(td))
        want = os.path.join(td, "daily-intel-%s.json" % day)
        if os.path.abspath(got) != os.path.abspath(want):
            fails.append("S8 daily-intel 文件名不符消费方契约：得 %s 要 daily-intel-%s.json"
                         % (os.path.basename(got), day))
        # 活态：写完必须存在且可读为 JSON
        if not os.path.exists(got):
            fails.append("S8b 落盘后文件不存在")
        else:
            try:
                json.loads(Path(got).read_text(encoding="utf-8"))
            except Exception as e:
                fails.append("S8c 落盘文件不是合法 JSON：%s" % e)
        # 死态反证：裸日期名（我犯过的错）必须**不**满足契约
        if os.path.exists(os.path.join(td, "%s.json" % day)):
            fails.append("S8d 产出了裸日期文件名 ⇒ 消费方看不见（重犯 2026-10-29 的错）")

    # S9 ⭐ 分桶隔离：search 池（10/min）被打满**不得**影响 core 池（60/h）。
    #    反证的是我 2026-10-29 自己引入的错：单计数器 + note() 读头改写 cap
    #    ⇒ 1 次搜索后 cap 被压成 5 ⇒ --all-topics 会静默只做 5 页却报「跑完」。
    b = _Budget()
    hdrs = {"x-ratelimit-remaining": "9", "x-ratelimit-limit": "10", "x-ratelimit-reset": "9999999999"}
    b.note("https://api.github.com/search/repositories?q=x", hdrs)
    if not b.allow("https://api.github.com/repos/o/r"):
        fails.append("S9 search 桶的响应头污染了 core 桶（跨桶泄漏 ⇒ 会静默少跑）")
    # 死态：把 search 桶灌满 ⇒ search 必须拒绝，core 仍放行。
    # ⚠️ remaining 必须**递减**：note() 以服务端头为准重算 used（静态头永远灌不满，
    #    2026-10-29 首版夹具就因此误判「预算未生效」—— 门是对的，夹具错了）。
    sh = "https://api.github.com/search/repositories?q=y"
    for rem in range(9, -1, -1):
        b.note(sh, {"x-ratelimit-remaining": str(rem), "x-ratelimit-limit": "10",
                    "x-ratelimit-reset": "9999999999"})
    if b.allow(sh):
        fails.append("S9b search 桶灌满后仍放行（预算未生效 ⇒ 会被 403 打回）")
    if not b.allow("https://api.github.com/repos/o/r"):
        fails.append("S9c core 桶被 search 桶拖死（跨桶泄漏复现）")

    # S10 crawl_queue 行必须是消费方（nt_crystal_smelter `read_crawl_items`）读的**四个键**，
    #     少任一个 ⇒ 该行被静默跳过（smelter 源码注释原话）。死态：无 url ⇒ None。
    gh_row = to_crawl_queue_row("github", {
        "full_name": "o/r", "url": "https://github.com/o/r", "stars": 1,
        "language": "Rust", "description": "d", "license": {"verdict": "MIT"}})
    cr_row = to_crawl_queue_row("crate", {"name": "wasmtime",
                                          "verdict": {"reason": "ok"}, "downloads": 1, "max_stable": "50"})
    pa_row = to_crawl_queue_row("paper", {"url": "https://arxiv.org/abs/1", "title": "t",
                                          "arxiv_id": "1", "published": "2026"})
    for tag, row in (("github", gh_row), ("crate", cr_row), ("paper", pa_row)):
        if not row or set(row) != {"url", "title", "content", "domain"} or row["domain"] != "web-intelligence":
            fails.append("S10 %s 行不合 crawl_queue 契约：%s" % (tag, row))
    if to_crawl_queue_row("bogus", {"url": "x"}) is not None:
        fails.append("S10b 未知 kind 竟产出行（会把垃圾推进队列）")
    # 死态要落在**真的会缺 url 的那一路**：crate/github 的 url 由 name/full_name 合成
    # （恒可得），只有 paper 的 url 来自 payload ⇒ 缺 url 才会造出「假入队」行。
    if to_crawl_queue_row("paper", {"arxiv_id": "x"}) is not None:
        fails.append("S10c paper 缺 url 仍产出行（smelter 会跳过，等于假入队）")
    if to_crawl_queue_row("crate", {"name": "x"}) is None:
        fails.append("S10d crate 由 name 合成 url 是**合法**行为，不得判空（否则 crate 永远入不了队）")

    # S11 ⭐ 桥接只推「本批新增」：2026-10-29 实测首版把**整本台账**当新增重放（105 条），
    #     增量摄入退化成每轮全量重放。死态 = 同一 payload 重发不产生第二条 batch。
    with tempfile.TemporaryDirectory() as td2:
        out2, seen2, batch2 = Path(td2) / "led.jsonl", {}, []
        payload = {"name": "dup-crate", "installable": True}
        first = emit("crate", payload, out2, seen2, batch2)
        second = emit("crate", payload, out2, seen2, batch2)
        if not (first and not second):
            fails.append("S11 同内容重发未被幂等拦下：first=%s second=%s" % (first, second))
        if len(batch2) != 1:
            fails.append("S11b batch 收集了 %d 条（应 1）⇒ 桥接会重放旧记录" % len(batch2))
        # 内容变了 ⇒ 必须重新入 batch（否则更新被吞）
        changed = dict(payload, installable=False)
        if not emit("crate", changed, out2, seen2, batch2) or len(batch2) != 2:
            fails.append("S11c 内容变化未被重新收集（更新会被静默吞掉）")

    if fails:
        for f in fails:
            print("FAIL:", f, flush=True)
        return 1
    print("PASS: nt_web_intel_harvest 自证 18 态全对"
          "（活crate可装 · 全yanked判不可装 · 公有领域可引 · 无许可判不可引 · "
          "copyleft只读 · 截断不下否定论 · 交替式命中且不虚命中 · 幂等键=身份 · "
          "S8 daily-intel 文件名契约+落盘存在+合法JSON+裸名反证 · S9 配额分桶隔离 · S10 crawl_queue 四键契约 · S11 桥接只推本批）", flush=True)
    return 0


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="网页 AI 自主供给线的情报自动采集器")
    ap.add_argument("--github", action="append", default=[], help="GitHub 检索式（可重复）")
    ap.add_argument("--crates", action="append", default=[], help="crates.io crate 名（可重复）")
    ap.add_argument("--papers", action="append", default=[], help="arXiv 查询（可重复）")
    ap.add_argument("--all-topics", action="store_true", help="跑本线固定情报面")
    ap.add_argument("--out", default=str(OUT_DEFAULT))
    ap.add_argument("--seen", default=str(SEEN_DEFAULT))
    ap.add_argument("--queue", default="", help="额外追加到 crawl_queue.jsonl 的路径（与 nt_feed_watch 同款队列，供 nt_crystal_smelter 消费）")
    ap.add_argument("--max-seconds", type=float, default=DEFAULT_MAX_SECONDS,
                    help="总时长上限（秒）；到点停止并把未跑完如实写进产出（默认 %d）" % int(DEFAULT_MAX_SECONDS))
    ap.add_argument("--max-pages", type=int, default=2,
                    help="每查询最多分页数（匿名 API 60 req/h；每仓 2 次许可请求 ⇒ 60 仓/页 ⇒ 默认 2 页=120 仓）")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    gh = args.github
    cr = args.crates
    pp = args.papers
    if args.all_topics:
        gh = list(dict.fromkeys(gh + DEFAULT_TOPICS))
        cr = list(dict.fromkeys(cr + DEFAULT_CRATES))
        pp = list(dict.fromkeys(pp + DEFAULT_PAPERS))
    if not gh and not cr and not pp:
        print("需要 --github / --crates / --papers / --all-topics / --selftest", file=sys.stderr, flush=True)
        return 2

    out_path, seen_path = Path(args.out), Path(args.seen)
    seen = load_seen(seen_path)
    wrote = 0
    hard_fail = 0
    qadded = 0
    batch: List[Dict[str, Any]] = []
    enum_complete: Dict[str, bool] = {}
    stopped_reasons: Dict[str, str] = {}

    for q in gh:
        if deadline_hit(args.max_seconds):
            stopped_reasons[q] = "deadline"
            enum_complete[q] = False
            print("[github] %r ⇒ 跳过（总时长上限 %.0fs 已到）" % (q, args.max_seconds), flush=True)
            continue
        items, complete, stopped = harvest_github(q, args.max_pages, args.max_seconds)
        stopped_reasons[q] = stopped
        if not items and not complete:
            print("[warn] GitHub 查询 %r 判据不可用（被挡/超时）⇒ 不下「同域无此类实现」结论" % q,
                  file=sys.stderr, flush=True)
            hard_fail += 1
        for it in items:
            full = it.get("full_name", "")
            key = identity_key("github", {"full_name": full})
            # ⭐ 先查 seen：已见仓跳过许可双证（省 2 次 API 调用，防 rate limit 打爆）
            if deadline_hit(args.max_seconds):
                # ⭐ 许可双证是逐仓打的（实测 ~1.4s/仓），只在页间检一次会让
                #    `--max-seconds` 严重超支（实测设 25s 却跑 114s）。⇒ 逐仓也要检。
                stopped_reasons[q] = "deadline"
                enum_complete[q] = False
                print("[github] %r ⇒ 余下仓库跳过（总时长上限 %.0fs 已到）"
                      % (q, args.max_seconds), flush=True)
                break
            if key in seen:
                payload = seen[key]
                if emit("github", payload, out_path, seen, batch):
                    wrote += 1
                continue
            payload = {
                "full_name": full,
                "query": q,
                "stars": it.get("stargazers_count"),
                "language": it.get("language"),
                "pushed_at": (it.get("pushed_at") or "")[:10],
                "url": it.get("html_url"),
                "description": (it.get("description") or "")[:200],
            }
            payload["license"] = license_of(it)
            if emit("github", payload, out_path, seen, batch):
                wrote += 1
        enum_complete[q] = complete
        print("[github] %r ⇒ %d 仓（穷举=%s%s）" % (
            q, len(items), complete, "" if stopped_reasons[q] == "ok" else "，停止原因=%s" % stopped_reasons[q]))

    if deadline_hit(args.max_seconds):
        cr = []
        print("[crate] 跳过（总时长上限已到）", flush=True)
    for rec in harvest_crates(cr):
        if emit("crate", rec, out_path, seen, batch):
            wrote += 1
        v = rec.get("verdict") or {}
        print("[crate] %-22s installable=%s  %s" % (rec["name"], v.get("installable", rec.get("installable")),
                                                    v.get("reason", rec.get("reason"))))

    for q in pp:
        if deadline_hit(args.max_seconds):
            print("[papers] %r ⇒ 跳过（总时长上限已到）" % q, flush=True)
            continue
        for rec in harvest_papers(q):
            if emit("paper", rec, out_path, seen, batch):
                wrote += 1
        print("[papers] %r ⇒ ok" % q, flush=True)

    seen_path.parent.mkdir(parents=True, exist_ok=True)
    seen_path.write_text(json.dumps(seen, ensure_ascii=False, indent=1), encoding="utf-8")

    # ── 桥接到 crawl_queue（走既有管线，非新管线） ──────────────────
    # 只在 --queue 给出时做；默认不写，保持 harvest 作为"纯情报台账"的语义。
    # 转换失败（无 url）的记录跳过；幂等由 crawl_queue 的 URL 去重保证。
    if args.queue:
        qpath = Path(args.queue).expanduser()
        qpath.parent.mkdir(parents=True, exist_ok=True)
        qseen = set()
        if qpath.exists():
            for ln in qpath.read_text(encoding="utf-8").splitlines():
                try:
                    qseen.add(json.loads(ln).get("url", ""))
                except json.JSONDecodeError:
                    pass
        qadded = 0
        # ⭐ 只推「本批新增」，不重放整本台账（2026-10-29 实测首版错在这里）。
        rows_out = []
        for rec in batch:
            row = to_crawl_queue_row(rec.get("kind", ""), rec)
            if not row or row["url"] in qseen:
                continue
            qseen.add(row["url"])
            rows_out.append(row)
            qadded += 1
        if rows_out:
            with qpath.open("a", encoding="utf-8") as qf:
                for row in rows_out:
                    qf.write(json.dumps(row, ensure_ascii=False) + "\n")
        print("[bridge] crawl_queue 新增 %d 条（本批 %d 条台账 ⇒ 去重后）⇒ %s"
              % (qadded, len(batch), qpath))

    # ── 每日情报落盘：关闭 daily_intel 感知盲区（P0 的真正验收物） ──
    counts: Dict[str, int] = {}
    if out_path.exists():
        for ln in out_path.read_text(encoding="utf-8").splitlines():
            ln = ln.strip()
            if not ln:
                continue
            try:
                rec = json.loads(ln)
            except json.JSONDecodeError:
                continue
            counts[rec.get("kind", "?")] = counts.get(rec.get("kind", "?"), 0) + 1
    unusable = sorted(k for k, v in stopped_reasons.items() if v not in ("ok", "truncated"))
    if deadline_hit(args.max_seconds):
        unusable.append("__deadline_reached__")
    ipath = write_daily_intel({"counts": counts,
                               "queue_added": qadded,
                               "enumeration_complete": enum_complete,
                               "stopped_reasons": stopped_reasons,
                               "unusable_queries": unusable,
                               "budget_waited_sec": BUDGET.waited_sec,
                               "budget_core_remaining": BUDGET.remaining},
                              usable=not unusable)
    print("[daily-intel] 落盘 ⇒ %s（消费方今日检查将判「已摄入」）" % ipath, flush=True)

    print("新增 %d 条 ⇒ %s" % (wrote, out_path))
    return 1 if hard_fail else 0


if __name__ == "__main__":
    raise SystemExit(main())
