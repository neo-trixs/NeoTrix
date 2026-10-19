#!/usr/bin/env python3
"""nt_trendshift_feed.py — Trendshift 全榜 → RSI 养料 (`trendshift` KV)。

抓取 trendshift.io 榜单 (daily/weekly/monthly/yearly/github-trending-repositories
五主榜 + 全部 topics 榜), 解析仓库列表, 写入 KB `trendshift` namespace。

⛔ 命名空间语义纪律 (NTS-B10.4「记录真伪是唯一硬停」):
  本脚本写的是 **`trendshift`**, 不是 `rea_smelt`。`rea_smelt` 的语义是
  「REA 已成功熔炼此仓并留下收据」—— 我们只看到了榜单排名, **从未熔炼过
  这些仓**。若混入 `rea_smelt`, RSI cycle 会把「它 trending」误读成
  「我们已逆向它」, 属于伪造证据。故:
    - namespace = `trendshift` (观测, 非熔炼)
    - source    = "trendshift_observation" (显式标注观测来源)
    - confidence 低位封顶 (见下) — 排名是弱信号, 不是 REA ProofAuthority

解析路径 (2026-10-19 全榜扩展):
  - 主 4 榜 (daily/weekly/monthly/yearly): 页面 JSON-LD ItemList (含 description)。
  - github-trending-repositories + topics/*: HTML ranked 锚点:
      href="/repositories/<id>">owner/repo<span class="relative inline-block size-0"
    ⛔ live-mentions 段 (X 帖引用) 的锚没有该 size-0 span; 赞助位不是
    /repositories/ 锚 —— 两者均不命中, selftest 有反证夹具。
  - 采样边界: 只取 SSR 首屏 (主榜 25 / topics 21 / gh-trending 25)。
    「Load more」是客户端 infinite query (next_cursor), 不在本脚本范围内。

置信度打分 (fail-closed 保守, 刻意压低):
  rank 1-3   → 0.45 (社区强信号, 但仍只是提及量)
  rank 4-10  → 0.35
  rank 11-25 → 0.25
  榜单权重: daily=1.0 weekly=0.95 monthly=0.9 yearly=0.85
            github-trending-repositories=0.75 (常青榜, 时间窗弱)
            topics/*=0.85 (时间窗不明确, 取月度档)
            未知榜 → 0.75 (fail-closed 取最低档)

  刻意**不**给 0.7+: 高置信度在 rea_smelt/meta_rsi 里代表"有可核验的
  熔炼证据/算子执行记录", trending 排名两者都不是。
  消费方 (rsi_exam.rs nourishment_from_trendshift_kv) 另有 EvidenceTier::Observed
  上限 0.35 兜底 — 即使此处被篡改成 0.99 也无效。

用法:
  python3 plugins/scripts/ops/nt_trendshift_feed.py             # 全量全榜 (~70 页)
  python3 plugins/scripts/ops/nt_trendshift_feed.py daily weekly # 指定榜
  python3 plugins/scripts/ops/nt_trendshift_feed.py topics       # 仅全部 topics
  python3 plugins/scripts/ops/nt_trendshift_feed.py topics/rag  # 单 topic
  python3 plugins/scripts/ops/nt_trendshift_feed.py --dry-run    # 只打印不写 KB
  python3 plugins/scripts/ops/nt_trendshift_feed.py --selftest   # L2 解析夹具自测

依赖: 无 (纯标准库)。
"""
from __future__ import annotations

import json
import re
import sys
import time
import urllib.request
from datetime import datetime, timezone

BASE = "https://trendshift.io"

# 主 4 榜走 JSON-LD; gh-trending 与 topics 走 HTML ranked 锚点解析。
MAIN_JSONLD_BOARDS = {
    "daily": "/",
    "weekly": "/weekly",
    "monthly": "/monthly",
    "yearly": "/yearly",
}
RANKED_BOARDS = {
    "github-trending-repositories": "/github-trending-repositories",
}
BOARD_WEIGHT = {
    "daily": 1.0,
    "weekly": 0.95,
    "monthly": 0.9,
    "yearly": 0.85,
    "github-trending-repositories": 0.75,
}
TOPIC_WEIGHT = 0.85  # topics/*: 时间窗不明确, 取月度档。

JSON_LD_RE = re.compile(
    r'<script[^>]*type="application/ld\+json"[^>]*>(.*?)</script>', re.S
)
# ranked 卡片锚: <a href="/repositories/<id>">owner/repo<span class="relative inline-block size-0"
# ⛔ live-mentions 段 (X 帖) 的锚没有该 span; 赞助位不是 /repositories/ 锚
#    ⇒ 均不命中 (selftest 有反证夹具, 2026-10-19 全榜解析三形态实测)。
RANKED_RE = re.compile(
    r'href="/repositories/(\d+)">([^<]+)<span class="relative inline-block size-0'
)
TOPICS_INDEX_RE = re.compile(r'href="/topics/([a-z0-9-]+)"')


def board_weight(board: str) -> float:
    """榜单权重。未知榜 fail-closed 取最低档 (0.75)。"""
    if board in BOARD_WEIGHT:
        return BOARD_WEIGHT[board]
    if board.startswith("topics/"):
        return TOPIC_WEIGHT
    return 0.75


def rank_confidence(rank: int) -> float:
    """弱信号: trending 排名 ≠ 熔炼证据, 刻意压低 (见模块 docstring)。"""
    if rank <= 3:
        return 0.45
    if rank <= 10:
        return 0.35
    return 0.25


def fetch(url: str) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 NeoTrix/1.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return resp.read().decode("utf-8", errors="replace")


def parse_jsonld(html: str) -> list[dict]:
    """主 4 榜: JSON-LD ItemList。无 "/" 的条目 (非仓库) 过滤。"""
    for m in JSON_LD_RE.finditer(html):
        try:
            data = json.loads(m.group(1))
        except (json.JSONDecodeError, ValueError):
            continue
        items = data.get("itemListElement")
        if not items:
            continue
        repos: list[dict] = []
        for it in items:
            item = it.get("item", {})
            name = item.get("name", "")
            if "/" not in name:
                continue
            repos.append(
                {
                    "rank": it.get("position", len(repos) + 1),
                    "name": name,
                    "url": item.get("codeRepository", f"https://github.com/{name}"),
                    "description": item.get("description", ""),
                    "trendshift_url": it.get("url", ""),
                }
            )
            if len(repos) >= 25:
                break
        return repos
    return []


def parse_ranked(html: str) -> list[dict]:
    """topics/gh-trending: ranked 锚点。rid 去重 (防页面重复渲染)。"""
    seen: set[str] = set()
    repos: list[dict] = []
    for rid, name in RANKED_RE.findall(html):
        if rid in seen:
            continue
        seen.add(rid)
        repos.append(
            {
                "rank": len(repos) + 1,
                "name": name,
                "url": f"https://github.com/{name}",
                "description": "",
                "trendshift_url": f"{BASE}/repositories/{rid}",
            }
        )
    return repos


def parse_topics_index(html: str) -> list[str]:
    return sorted(set(TOPICS_INDEX_RE.findall(html)))


def fetch_board(board: str) -> list[dict]:
    if board in MAIN_JSONLD_BOARDS:
        html = fetch(BASE + MAIN_JSONLD_BOARDS[board])
        repos = parse_jsonld(html)
        if not repos:
            # JSON-LD 缺失时的降级路径 (页面改版防御); 正常路径不应触达。
            print(
                f"[trendshift] {board}: JSON-LD empty, falling back to ranked anchors",
                file=sys.stderr,
            )
            repos = parse_ranked(html)
        return repos
    if board in RANKED_BOARDS:
        return parse_ranked(fetch(BASE + RANKED_BOARDS[board]))
    if board.startswith("topics/"):
        return parse_ranked(fetch(f"{BASE}/{board}"))
    raise ValueError(f"unknown board: {board}")


def all_boards() -> list[str]:
    """5 主榜 + 全部 topics (从 /topics 索引页动态枚举)。"""
    boards = list(MAIN_JSONLD_BOARDS) + list(RANKED_BOARDS)
    try:
        topics = parse_topics_index(fetch(BASE + "/topics"))
    except Exception as e:  # noqa: BLE001 — 网络失败降级为仅主榜
        print(
            f"[trendshift] topics index fetch failed ({e}); running main boards only",
            file=sys.stderr,
        )
        return boards
    boards.extend(f"topics/{t}" for t in topics)
    return boards


def to_kv_entry(board: str, repo: dict) -> tuple[str, str]:
    """返回 (key, value_json_str)。key 幂等: trendshift/{board}/{name}。"""
    key = f"trendshift/{board}/{repo['name']}"
    w = board_weight(board)
    conf = min(1.0, w * rank_confidence(repo["rank"]))
    value = {
        "source": "trendshift_observation",
        "board": board,
        "rank": repo["rank"],
        "name": repo["name"],
        "url": repo["url"],
        "description": repo["description"],
        "confidence": conf,
        "smelted": False,
        "evidence_note": "trending rank observation only — NOT reverse-engineered",
        "fetched_at": datetime.now(timezone.utc).isoformat(),
    }
    return key, json.dumps(value, ensure_ascii=False)


def selftest() -> None:
    """L2 解析夹具自测: 合成夹具 + 排除反证 (活/死两态必须判对)。

    2026-10-19 全榜扩展时补齐 (原为 L1 smoke, 只证 main 可调用)。
    """
    # 1) JSON-LD: 无 "/" 条目必须被过滤; codeRepository/description 透传
    jl = (
        '<script type="application/ld+json">'
        '{"itemListElement":['
        '{"position":1,"item":{"name":"acme/one","codeRepository":"https://github.com/acme/one","description":"d1"},"url":"ts/1"},'
        '{"position":2,"item":{"name":"not-a-repo"}},'
        '{"position":3,"item":{"name":"acme/two"}}'
        "]}</script>"
    )
    repos = parse_jsonld(jl)
    assert [r["name"] for r in repos] == ["acme/one", "acme/two"], repos
    assert repos[0]["url"] == "https://github.com/acme/one", repos[0]
    assert repos[0]["description"] == "d1", repos[0]

    # 2) ranked: 命中 size-0 span 卡片; live-mentions 锚与赞助位必须排除
    ranked = (
        '<a href="/repositories/11">owner/one<span class="relative inline-block size-0"></span></a>'
        '<a class="text-foreground hover:text-primary font-semibold underline-offset-2" '
        'href="/repositories/99">x/live-mention</a>'
        '<a href="/repositories/22">owner/two<span class="relative inline-block size-0"></span></a>'
        '<a href="https://github.com/sponsor/promo">sponsor/promo</a>'
    )
    repos = parse_ranked(ranked)
    assert [r["name"] for r in repos] == ["owner/one", "owner/two"], repos
    assert [r["rank"] for r in repos] == [1, 2], repos
    assert repos[0]["trendshift_url"] == f"{BASE}/repositories/11", repos[0]

    # 3) 同一 rid 出现两次 (页面重复渲染) ⇒ 去重
    dup = (
        '<a href="/repositories/33">a/b<span class="relative inline-block size-0"></span></a>'
        '<a href="/repositories/33">a/b<span class="relative inline-block size-0"></span></a>'
    )
    assert len(parse_ranked(dup)) == 1, parse_ranked(dup)

    # 4) topics 索引: 去重 + 排序
    ti = (
        '<a href="/topics/rag">r</a><a href="/topics/ai-agent">a</a>'
        '<a href="/topics/rag">r2</a>'
    )
    assert parse_topics_index(ti) == ["ai-agent", "rag"], parse_topics_index(ti)

    # 5) 权重表: 未知榜必须取最低档 (fail-closed)
    assert board_weight("daily") == 1.0
    assert board_weight("topics/rag") == TOPIC_WEIGHT
    assert board_weight("mystery-board") == 0.75

    print("selftest ok: L2 (jsonld 过滤 / ranked 排除反证 / rid 去重 / topics 索引 / 权重 fail-closed)")


def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    dry = "--dry-run" in sys.argv

    if args:
        selectors: list[str] = []
        for a in args:
            if a == "topics":
                selectors.extend(b for b in all_boards() if b.startswith("topics/"))
            elif a == "all":
                selectors.extend(all_boards())
            else:
                selectors.append(a)
        seen: set[str] = set()
        boards = [b for b in selectors if not (b in seen or seen.add(b))]
    else:
        boards = all_boards()

    all_entries: list[tuple[str, str]] = []
    for i, board in enumerate(boards):
        if i:
            time.sleep(0.5)  # 礼貌间隔 (~70 榜全量约 40s)
        try:
            repos = fetch_board(board)
        except Exception as e:  # noqa: BLE001 — 单榜失败不阻断其他榜
            print(f"[trendshift] {board}: fetch failed: {e}", file=sys.stderr)
            continue
        for repo in repos:
            key, val = to_kv_entry(board, repo)
            all_entries.append((key, val))
        top3 = ", ".join(r["name"] for r in repos[:3])
        print(f"[trendshift] {board}: {len(repos)} repos (top3: {top3})")

    if dry:
        for key, val in all_entries[:10]:
            print(f"DRY {key}")
        print(f"[trendshift] dry-run total: {len(all_entries)} entries")
        return 0

    # 写 KB: 直接写 ~/.neotrix/knowledge.db 的 kv_store 表 (生产代码同源)。
    # ⛔ namespace = 'trendshift' 而非 'rea_smelt' — 见模块 docstring 的语义纪律。
    import sqlite3
    from pathlib import Path

    db_path = Path.home() / ".neotrix" / "knowledge.db"
    if not db_path.exists():
        print(f"[trendshift] KB not found: {db_path}", file=sys.stderr)
        return 1

    now = int(time.time())
    conn = sqlite3.connect(str(db_path))
    try:
        conn.executemany(
            "INSERT INTO kv_store (namespace, key, value, updated_at) "
            "VALUES ('trendshift', ?, ?, ?) "
            "ON CONFLICT(namespace, key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
            [(k, v, now) for k, v in all_entries],
        )
        conn.commit()
        print(f"[trendshift] wrote {len(all_entries)} entries to {db_path} (ns=trendshift)")
    finally:
        conn.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
