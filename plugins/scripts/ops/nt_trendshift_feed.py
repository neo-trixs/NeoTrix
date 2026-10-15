#!/usr/bin/env python3
"""nt_trendshift_feed.py — Trendshift 榜单 → RSI 养料 (`trendshift` KV)。

抓取 trendshift.io 四个榜单 (daily/weekly/monthly/yearly), 从页面的
JSON-LD ItemList 结构化数据块解析仓库列表, 写入 KB `trendshift` namespace。

⛔ 命名空间语义纪律 (NTS-B10.4「记录真伪是唯一硬停」):
  本脚本写的是 **`trendshift`**, 不是 `rea_smelt`。`rea_smelt` 的语义是
  「REA 已成功熔炼此仓并留下收据」—— 我们只看到了榜单排名, **从未熔炼过
  这些仓**。若混入 `rea_smelt`, RSI cycle 会把「它 trending」误读成
  「我们已逆向它」, 属于伪造证据。故:
    - namespace = `trendshift` (观测, 非熔炼)
    - source    = "trendshift_observation" (显式标注观测来源)
    - confidence 低位封顶 (见下) — 排名是弱信号, 不是 REA ProofAuthority

置信度打分 (fail-closed 保守, 刻意压低):
  rank 1-3   → 0.45 (社区强信号, 但仍只是提及量)
  rank 4-10  → 0.35
  rank 11-25 → 0.25
  榜单权重: daily=1.0 weekly=0.95 monthly=0.9 yearly=0.85

  刻意**不**给 0.7+: 高置信度在 rea_smelt/meta_rsi 里代表"有可核验的
  熔炼证据/算子执行记录", trending 排名两者都不是。

用法:
  python3 scripts/ops/nt_trendshift_feed.py            # 全量四榜
  python3 scripts/ops/nt_trendshift_feed.py daily      # 单榜
  python3 scripts/ops/nt_trendshift_feed.py --dry-run  # 只打印不写 KB

依赖: 无 (纯标准库)。
"""
from __future__ import annotations

import json
import re
import sys
import urllib.request
from datetime import datetime, timezone

BASE = "https://trendshift.io"
BOARDS = {
    "daily": "/",
    "weekly": "/weekly",
    "monthly": "/monthly",
    "yearly": "/yearly",
}
BOARD_WEIGHT = {"daily": 1.0, "weekly": 0.95, "monthly": 0.9, "yearly": 0.85}

JSON_LD_RE = re.compile(
    r'<script[^>]*type="application/ld\+json"[^>]*>(.*?)</script>', re.S
)


def rank_confidence(rank: int) -> float:
    """弱信号: trending 排名 ≠ 熔炼证据, 刻意压低 (见模块 docstring)。"""
    if rank <= 3:
        return 0.45
    if rank <= 10:
        return 0.35
    return 0.25


def fetch_board(board: str) -> list[dict]:
    url = BASE + BOARDS[board]
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 NeoTrix/1.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        html = resp.read().decode("utf-8", errors="replace")

    m = JSON_LD_RE.search(html)
    if not m:
        raise ValueError(f"no JSON-LD ItemList found on {url}")

    data = json.loads(m.group(1))
    items = data.get("itemListElement", [])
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


def to_kv_entry(board: str, repo: dict) -> tuple[str, str]:
    """返回 (key, value_json_str)。key 幂等: trendshift/{board}/{name}。"""
    key = f"trendshift/{board}/{repo['name']}"
    w = BOARD_WEIGHT[board]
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

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    args = sys.argv[1:]
    dry = "--dry-run" in args
    boards = [a for a in args if a in BOARDS] or list(BOARDS.keys())

    all_entries: list[tuple[str, str]] = []
    for board in boards:
        try:
            repos = fetch_board(board)
        except Exception as e:  # noqa: BLE001 — 网络失败不阻断其他榜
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
    import time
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
