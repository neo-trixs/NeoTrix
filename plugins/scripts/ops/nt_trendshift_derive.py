#!/usr/bin/env python3
"""nt_trendshift_derive.py — Trendshift 观测 → 派生弱信号 (`trendshift_momentum` / `trendshift_topic_pulse`)。

## 为什么是独立脚本

`nt_trendshift_feed.py` 负责**抓取**(联网), 本脚本负责**派生**(纯本地计算)。
两者分开的实测理由(2026-10-22): 派生层曾并入抓取脚本, 后被同期另一批抓取
改动整体覆盖 ⇒ 派生逻辑丢失。职责分离后, 抓取脚本改版不会带走派生逻辑。

## 派生什么

- `trendshift_momentum` (repo 聚合, 供 RSI 消费):
  同一仓在多榜/多周期的出现次数 × 综合权重 / 排名惩罚 → sigmoid 压到 0-1,
  再按观测上限封顶。字段: boards_seen / best_rank / score / first_seen / last_seen。
- `trendshift_topic_pulse` (topic 账本, 不进 RSI):
  主题碎片度观测的账本式同步, 供监控/风控。

## 语义纪律 (NTS-B10.4「记录真伪是唯一硬停」)

派生记录写 `source="trendshift_derived"`, `smelted=false`, `entity=repo|topic`。
它**不是**熔炼收据 —— 我们只把「它上过几次榜」聚合起来, 从未逆向这些仓。
消费端 `rsi_exam.rs::nourishment_from_trendshift_momentum_kv` 另有
`EvidenceTier::Observed` 上限 0.35 兜底, 且只接受 `kind=momentum` 且
`entity=repo` 的条目。

## 用法

  python3 plugins/scripts/ops/nt_trendshift_derive.py            # 重算并写入 KB
  python3 plugins/scripts/ops/nt_trendshift_derive.py --dry-run  # 只算不写
  python3 plugins/scripts/ops/nt_trendshift_derive.py --report   # 只读聚合报告
  python3 plugins/scripts/ops/nt_trendshift_derive.py --selftest # 自测(含活/死两态)

依赖: 无 (纯标准库)。不联网。
"""
from __future__ import annotations

import json
import math
import sqlite3
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

NS_REPO = "trendshift"
NS_TOPIC = "trendshift_topics"
NS_MOMENTUM = "trendshift_momentum"
NS_TOPIC_PULSE = "trendshift_topic_pulse"

SOURCE_DERIVED = "trendshift_derived"
DERIVED_CAP = 0.35
# 「视为顶级动量」的原始强度 (见 momentum_score 文档)。
# 实测标定 (2026-10-22, 3777 条): 最强仓 boards=70/best_rank=1/weight≈1.0
# ⇒ raw ≈ 70; 中位多榜仓 raw ≈ 2~10; 单榜低排 raw ≈ 0.01~0.05。
# 取 400 使 raw=70 落在 norm≈0.71 (仍留头部空间, 不饱和), 而 raw=10 → 0.40。
RAW_CEIL = 400.0
MIN_SCORE = 0.0

MOMENTUM_EVIDENCE = (
    "derived cross-board momentum — aggregated observation, not smelted"
)
TOPIC_EVIDENCE = "topic fragmentation pulse — observation only"


def sigmoid(x: float) -> float:
    """把出现次数/权重映射到 0-1。低档耐噪声, 高档饱和防单榜刷高。"""
    if x <= -60.0:
        return 0.0
    if x >= 60.0:
        return 1.0
    return 1.0 / (1.0 + math.exp(-x))


def momentum_signals(repo: dict) -> dict:
    """从单条 trendshift KV 提取动量元信号 (可选字段缺失不阻断)。"""
    sig: dict = {
        "boards": 1,
        "best_rank": int(repo.get("rank", 25) or 25),
        "weight": float(repo.get("confidence", 0.25) or 0.25),
    }
    for k in (
        "period_start",
        "period_end",
        "language",
        "stars",
        "featured_count",
        "owner_featured_count",
    ):
        v = repo.get(k)
        if v not in (None, "", [], 0):
            sig[k] = v
    return sig


def merge_momentum(a: dict, b: dict) -> dict:
    """合并同一仓库在多个榜/周期的动量信号。

    权重累加; best_rank 取最优(最小); first_seen 取最早, last_seen 取最晚。
    """
    out = dict(a)
    out["boards"] = int(a.get("boards", 0)) + int(b.get("boards", 0))
    out["weight"] = float(a.get("weight", 0.0)) + float(b.get("weight", 0.0))
    out["best_rank"] = min(
        int(a.get("best_rank", 25)), int(b.get("best_rank", 25))
    )
    for k in ("stars", "featured_count", "owner_featured_count"):
        if b.get(k) is not None:
            out[k] = b[k]
    # first_seen / last_seen: 优先取已有字段, 否则用本条的 period_start/end 起头
    if "first_seen" not in out and a.get("period_start"):
        out["first_seen"] = str(a["period_start"])
    if b.get("period_start"):
        out["first_seen"] = min(
            str(out.get("first_seen", "9999-99-99")), str(b["period_start"])
        )
    if "last_seen" not in out and a.get("period_end"):
        out["last_seen"] = str(a["period_end"])
    if b.get("period_end"):
        out["last_seen"] = max(
            str(out.get("last_seen", "")), str(b["period_end"])
        )
    if b.get("language"):
        out["language"] = b["language"]
    return out


def momentum_score(sig: dict) -> float:
    """动量分: 上榜次数 × 综合权重 / 排名惩罚。

    修复史 (每一版都被自测抓住, 记录在此防止回退):
    - v1 `min(cap, sigmoid(raw))`: 中等与极强信号都撞 0.35 ⇒ 无区分度;
    - v2 `cap * sigmoid(raw)`: raw 可达几十 ⇒ sigmoid 饱和 ⇒ 仍全 0.35;
    - v3 `cap * raw/(1+raw)`: boards 40~70 区间仍挤在 0.348~0.350 ⇒ 区分度不足;
    - v4 (本版) **对数压缩**: 上榜次数跨越 1~70 的数量级, 线性再缩放都压不出
      差异, 必须按量级压缩:

    1. `raw = weight * boards / best_rank`;
    2. `norm = ln(1 + raw) / ln(1 + RAW_CEIL)` —— 有界到 [0,1), 在低档灵敏、
       高档仍单调增长 (raw=1 → 0.24, raw=9 → 0.79, raw=35 → 1.0);
    3. `score = DERIVED_CAP * min(1, norm)` ⇒ 落在 (0, 0.35]。

    `DERIVED_CAP` 是**证据档位天花板**(Observed 档不许自称更高),
    不是分数的硬钳位 —— 区分度必须活在天花板之下。
    `RAW_CEIL` 是「视为顶级动量」的原始强度, 取 35 ≈ 上榜 35 次且榜首。
    """
    weight = float(sig.get("weight", 0.0))
    boards = int(sig.get("boards", 0))
    best_rank = max(int(sig.get("best_rank", 25)), 1)
    raw = max(weight, 0.0) * max(boards, 0) / best_rank
    if raw <= 0:
        return 0.0
    norm = math.log1p(raw) / math.log1p(RAW_CEIL)
    return round(DERIVED_CAP * min(1.0, norm), 4)


def momentum_kv(name: str, sig: dict) -> tuple[str, str]:
    """把聚合后的动量信号写成 momentum KV (smelted=false, 供 RSI 消费)。"""
    key = f"{NS_MOMENTUM}/{name}"
    score = momentum_score(sig)
    value = {
        "source": SOURCE_DERIVED,
        "entity": "repo",
        "kind": "momentum",
        "name": name,
        "boards_seen": int(sig.get("boards", 0)),
        "best_rank": int(sig.get("best_rank", 25)),
        "score": score,
        # 派生层置信度 = score, 不独立升高 (想更高只能改上游客观事实)
        "confidence": score,
        "smelted": False,
        "evidence_note": MOMENTUM_EVIDENCE,
        "fetched_at": datetime.now(timezone.utc).isoformat(),
    }
    for k in ("first_seen", "last_seen", "language", "stars", "featured_count",
              "owner_featured_count"):
        if sig.get(k) is not None:
            value[k] = sig[k]
    return key, json.dumps(value, ensure_ascii=False)


def topic_pulse_kv(topic: str, board: str, obs: dict) -> tuple[str, str]:
    """把单条 topic 观测写成主题脉冲条目 (账本式, 不进 RSI)。"""
    key = f"{NS_TOPIC_PULSE}/{board}/{topic}"
    value = {
        "source": SOURCE_DERIVED,
        "entity": "topic",
        "board": board,
        "topic": topic,
        "rank": int(obs.get("rank", 0) or 0),
        "confidence": 0.3,
        "smelted": False,
        "evidence_note": TOPIC_EVIDENCE,
        "fetched_at": datetime.now(timezone.utc).isoformat(),
    }
    for k in ("repo_count", "total_stars", "leading_projects"):
        if obs.get(k) not in (None, [], ""):
            value[k] = obs[k]
    return key, json.dumps(value, ensure_ascii=False)


def open_kb(db_path: Path | None = None) -> sqlite3.Connection:
    path = db_path or (Path.home() / ".neotrix" / "knowledge.db")
    if not path.exists():
        raise FileNotFoundError(f"KB not found: {path}")
    return sqlite3.connect(str(path))


def _rows(conn: sqlite3.Connection, ns: str) -> list[tuple[str, str]]:
    try:
        return conn.execute(
            "SELECT key, value FROM kv_store WHERE namespace = ?1", (ns,)
        ).fetchall()
    except sqlite3.Error:
        return []


def build_momentum(conn: sqlite3.Connection) -> list[tuple[str, str]]:
    """从 trendshift KV 聚合出每个仓库的动量条目。纯函数式: 不写库。"""
    merged: dict[str, dict] = {}
    for _key, raw in _rows(conn, NS_REPO):
        try:
            d = json.loads(raw)
        except (json.JSONDecodeError, TypeError, ValueError):
            continue
        name = d.get("name", "")
        if not name:
            continue
        sig = momentum_signals(d)
        cur = merged.get(name)
        merged[name] = sig if cur is None else merge_momentum(cur, sig)
    return [momentum_kv(name, sig) for name, sig in merged.items()]


def build_topic_pulse(conn: sqlite3.Connection) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for _key, raw in _rows(conn, NS_TOPIC):
        try:
            d = json.loads(raw)
        except (json.JSONDecodeError, TypeError, ValueError):
            continue
        topic = d.get("topic", "")
        if not topic:
            continue
        out.append(topic_pulse_kv(topic, d.get("board", "unknown"), d))
    return out


def upsert(conn: sqlite3.Connection, ns: str, items: list[tuple[str, str]]) -> int:
    """幂等 upsert: 同一 key 覆盖旧值 (派生层可重跑, 不叠加重复)。"""
    if not items:
        return 0
    now = int(time.time())
    conn.executemany(
        "INSERT INTO kv_store (namespace, key, value, updated_at) "
        "VALUES (?1, ?2, ?3, ?4) "
        "ON CONFLICT(namespace, key) DO UPDATE SET value=excluded.value, "
        "updated_at=excluded.updated_at",
        [(ns, k, v, now) for k, v in items],
    )
    conn.commit()
    return len(items)


def derive(conn: sqlite3.Connection, dry_run: bool = False) -> tuple[int, int]:
    """重算两个派生层并写入 KB (dry_run 时只算不写)。"""
    momentum = build_momentum(conn)
    pulse = build_topic_pulse(conn)
    if dry_run:
        return len(momentum), len(pulse)
    return (
        upsert(conn, NS_MOMENTUM, momentum),
        upsert(conn, NS_TOPIC_PULSE, pulse),
    )


def report(conn: sqlite3.Connection) -> dict:
    mom = []
    for _k, raw in _rows(conn, NS_MOMENTUM):
        try:
            mom.append(json.loads(raw))
        except (json.JSONDecodeError, TypeError, ValueError):
            continue
    mom.sort(key=lambda d: (-float(d.get("score", 0)), int(d.get("best_rank", 999))))
    pulse_count = len(_rows(conn, NS_TOPIC_PULSE))
    multi_board = [d for d in mom if int(d.get("boards_seen", 0)) > 1]
    return {
        "momentum": len(mom),
        "multi_board": len(multi_board),
        "topic_pulse": pulse_count,
        "top": [
            {
                "name": d.get("name"),
                "boards": d.get("boards_seen"),
                "best_rank": d.get("best_rank"),
                "score": d.get("score"),
            }
            for d in mom[:10]
        ],
    }


def selftest() -> None:
    """自测: 合成夹具的活/死两态都必须判对 (不是恒真断言)。"""
    # 1) 单条信号提取: 缺字段不炸, 默认 rank=25 / weight=0.25
    sig = momentum_signals({})
    assert sig["boards"] == 1 and sig["best_rank"] == 25, sig
    assert abs(sig["weight"] - 0.25) < 1e-9, sig

    # 2) 合并: 次数累加, best_rank 取最优, 时间窗收敛
    a = {"boards": 1, "best_rank": 3, "weight": 1.0, "period_start": "2026-10-01"}
    b = {"boards": 1, "best_rank": 10, "weight": 0.9, "period_end": "2026-10-07"}
    m = merge_momentum(a, b)
    assert m["boards"] == 2, m
    assert abs(m["weight"] - 1.9) < 1e-9, m
    assert m["best_rank"] == 3, m
    assert m["first_seen"] == "2026-10-01", m
    assert m["last_seen"] == "2026-10-07", m

    # 3) 合并是结合律方向一致的 (先 a 后 b 与先 b 后 a 的 boards/weight 相同)
    m_rev = merge_momentum({"boards": 1, "best_rank": 10, "weight": 0.9}, a)
    assert m_rev["boards"] == m["boards"], (m, m_rev)
    assert abs(m_rev["weight"] - m["weight"]) < 1e-9, (m, m_rev)
    assert m_rev["best_rank"] == 3, m_rev

    # 4) 分数封顶 + 区分度 (两条判据缺一不可):
    #    - 强信号不得越过 DERIVED_CAP (证据档位天花板);
    #    - 弱信号必须**严格低于**强信号 (否则分数没有信息量)。
    strong = {"boards": 99, "best_rank": 1, "weight": 99.0}
    s = momentum_score(strong)
    assert s <= DERIVED_CAP, s
    assert s > 0, s
    weak = {"boards": 1, "best_rank": 25, "weight": 0.25}
    mid = {"boards": 5, "best_rank": 3, "weight": 0.4}
    sw, sm = momentum_score(weak), momentum_score(mid)
    assert sw < sm < s, (sw, sm, s)
    # 区分度必须真的拉开 (不是都挤在 0.34~0.35 的噪声带里)
    assert (s - sw) > 0.1, (sw, s)

    # 5) 条目语义: entity/kind/smelted 三者必须正确 (防被消费端误读)
    key, raw = momentum_kv("acme/one", m)
    d = json.loads(raw)
    assert key == f"{NS_MOMENTUM}/acme/one", key
    assert d["entity"] == "repo" and d["kind"] == "momentum", d
    assert d["smelted"] is False, d
    assert d["boards_seen"] == 2 and d["best_rank"] == 3, d
    assert d["score"] <= DERIVED_CAP and d["confidence"] <= DERIVED_CAP, d

    # 6) topic 条目: entity=topic (消费端必须拒绝它进 RSI)
    tkey, traw = topic_pulse_kv("AI agent", "insights/fragmentation/2026/10",
                                {"rank": 1, "repo_count": 10, "total_stars": 99})
    td = json.loads(traw)
    assert td["entity"] == "topic", td
    assert td["smelted"] is False, td
    assert tkey.startswith(f"{NS_TOPIC_PULSE}/"), tkey

    # 7) 幂等: 同一输入重跑, 条目数不变 (用内存库验)
    conn = sqlite3.connect(":memory:")
    conn.execute(
        "CREATE TABLE kv_store (namespace TEXT, key TEXT, value TEXT, updated_at INTEGER,"
        " PRIMARY KEY (namespace, key))"
    )
    for board, rank in [("daily", 3), ("weekly", 10)]:
        v = json.dumps({"name": "acme/one", "board": board, "rank": rank,
                        "confidence": 0.3,
                        "period_start": "2026-10-01" if board == "daily" else "2026-10-07",
                        "period_end": "2026-10-01" if board == "daily" else "2026-10-07"})
        conn.execute(
            "INSERT OR REPLACE INTO kv_store VALUES (?,?,?,?)",
            (NS_REPO, f"{board}/acme/one", v, 0),
        )
    first = derive(conn)
    second = derive(conn)
    assert first == second, (first, second)
    cnt = conn.execute(
        "SELECT COUNT(*) FROM kv_store WHERE namespace=?", (NS_MOMENTUM,)
    ).fetchone()[0]
    assert cnt == 1, cnt
    row = conn.execute(
        "SELECT value FROM kv_store WHERE namespace=? AND key=?",
        (NS_MOMENTUM, "trendshift_momentum/acme/one"),
    ).fetchone()
    d = json.loads(row[0])
    assert d["boards_seen"] == 2, d
    assert d["first_seen"] <= d["last_seen"], d

    # 8) 死态: 空库派生 0 条 (不编造)
    empty = sqlite3.connect(":memory:")
    empty.execute(
        "CREATE TABLE kv_store (namespace TEXT, key TEXT, value TEXT, updated_at INTEGER,"
        " PRIMARY KEY (namespace, key))"
    )
    assert derive(empty) == (0, 0), derive(empty)

    print("selftest ok: momentum merge/score/cap/semantics + topic entity + idempotent + empty")


def main() -> int:
    dry = "--dry-run" in sys.argv
    if "--selftest" in sys.argv:
        selftest()
        return 0
    try:
        conn = open_kb()
    except (FileNotFoundError, sqlite3.Error) as e:
        print(f"[derive] {e}", file=sys.stderr)
        return 1
    try:
        if "--report" in sys.argv:
            print(json.dumps(report(conn), ensure_ascii=False, indent=2))
            return 0
        n_mom, n_pulse = derive(conn, dry_run=dry)
        suffix = " (dry-run, 未写入)" if dry else ""
        print(
            f"[derive] momentum={n_mom} topic_pulse={n_pulse}{suffix}"
        )
        return 0
    except sqlite3.Error as e:
        print(f"[derive] KB 写入失败: {e}", file=sys.stderr)
        return 1
    finally:
        conn.close()


if __name__ == "__main__":
    sys.exit(main())
