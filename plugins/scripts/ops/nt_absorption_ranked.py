#!/usr/bin/env python3
"""nt_absorption_ranked.py — 外部吸收候选源的多因子评分与排序（信号接入层）。

回答的问题：**在一批候选源里，先读哪个。**

## 分工（这一条很重要，别把两半混在一起）

| 半边 | 在哪 | 职责 |
|---|---|---|
| **评分语义** | `neotrix-core/src/l6_meta/nt_core_absorb/source_score.rs` + `nt-source-score` 二进制 | 纯函数、多因子、可穷举测试 |
| **信号采集** | **本脚本** | 联网取可观测信号，产出 JSON |

评分器**不联网、不克隆**。这样「信号从哪来」可以换采集器而不动评分语义 ——
评分也因此能被穷举测试，而采集器这种要处理网络失败的东西不需要。

## ⛔ 本脚本不替你做许可裁决

许可核实主路径是 **`raw.githubusercontent.com`，不是 API**（匿名 API 403 会把不可用误判）。
本脚本**只**把 `GITHUB_TOKEN` 可选地用于读提交历史；**不做**许可判定 ——
那是 `skills/external-absorption/SKILL.md` NTS-B10 五段里的独立一步。
输出里的 `verified` 字段默认 `false`，除非调用方用 `--verified` 显式声明已核实。

## 用法

    # URL-only 入参（与 NTS-B10.1 一致）：裸 URL 每行一个
    printf '%s\\n' https://github.com/wanvfx/ProxyNodeHub \\
                  https://github.com/Human-Agent-Society/reef \\
    | python3 scripts/ops/nt_absorption_ranked.py --top 10

    # 离线：已有信号 JSON，直接排序（不联网）
    python3 scripts/ops/nt_absorption_ranked.py --signals-only signals.json

    # 只产出信号，不调用二进制（便于人工检查采集结果）
    python3 scripts/ops/nt_absorption_ranked.py --emit-signals-only candidates.txt > signals.json

## 退出码

    0  排序已产出（**不代表这些源值得吸收**：许可/可熔炼/不重复都没裁决**）
    2  用法错误
    3  全部候选都采集失败（说明输入或网络有问题，不是「都不值得」）

实现纪律（沿用 `nt_absorption_live.py` 的自述）：
- 非 GitHub 仓的候选不静默跳过，记 `error` 并继续；
- API 403/限流不重试到死 —— 用 ETag 条件请求 + 单次退避；
- 不用 `rg -E`（本机静默返回 0，已在 CAPABILITY-GAP 记录）。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from typing import Any

# 2026-10-18 修（ops 迁移漂移普查，本窗）：原 3 层 dirname 落到 plugins/ 而非仓库根。
REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
API = "https://api.github.com"
TIMEOUT = 20
_UA = "neotrix-absorption-ranking/1.0"

# 提交者/消息里的自动化痕迹（形状取自 ProxyNodeHub 的 IsBotCommit，
# 但判定在本脚本内完成 —— 评分器只消费 Automation 枚举，不看原始文本）。
_BOT_RE = re.compile(
    r"(\[[^\]]*bot\]|bot$|actions-user|dependabot|renovate|cron|github\s*actions)",
    re.IGNORECASE,
)


def parse_candidate(raw: str) -> tuple[str, str] | None:
    """把一行输入解析成 `(owner/repo, kind)`；不是 GitHub 仓则 None。"""
    s = raw.strip().strip("<>").rstrip("/")
    if not s or s.startswith("#"):
        return None
    m = re.match(r"^(?:https?://)?(?:www\.)?github\.com/([^/]+)/([^/#?]+)", s)
    if m:
        return f"{m.group(1)}/{m.group(2).removesuffix('.git')}", "github"
    m = re.match(r"^([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+)$", s)
    if m:
        return f"{m.group(1)}/{m.group(2)}", "github"
    return None


def _get(url: str, token: str | None, etag: str | None = None) -> tuple[dict[str, Any], str | None, int]:
    """返回 (payload, new_etag, status)。304 表示未变化（payload 为空 dict）。"""
    req = urllib.request.Request(url, headers={"User-Agent": _UA, "Accept": "application/vnd.github+json"})
    if token:
        req.add_header("Authorization", f"Bearer {token}")
    if etag:
        req.add_header("If-None-Match", etag)
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT) as resp:
            body = resp.read().decode("utf-8", "replace")
            new_etag = resp.headers.get("ETag")
            try:
                payload = json.loads(body) if body else {}
            except json.JSONDecodeError:
                payload = {}
            return payload, new_etag, resp.status
    except urllib.error.HTTPError as e:
        if e.code == 304:
            return {}, etag, 304
        if e.code in (403, 429):
            # 限流：单次退避后放弃该源，不阻塞整批。
            time.sleep(2)
            return {}, None, e.code
        return {}, None, e.code
    except (urllib.error.URLError, TimeoutError, OSError):
        return {}, None, 0


def collect_github(owner_repo: str, token: str | None, window_days: int) -> dict[str, Any]:
    """采集单个 GitHub 仓的可观测信号。任何一步失败都记 error 并继续。"""
    out: dict[str, Any] = {"source_id": owner_repo, "error": None}

    repo, etag, status = _get(f"{API}/repos/{owner_repo}", token)
    if status in (0, 403, 429, 404) or not repo:
        out["error"] = f"repo fetch failed (status {status})"
        return out

    pushed_at = repo.get("pushed_at") or repo.get("updated_at")
    days_since = 0
    if pushed_at:
        # `2026-10-09T12:00:00Z` → 距今天数。解析失败按 0（保守：不因解析失败扣分）。
        try:
            import datetime as _dt

            ts = _dt.datetime.fromisoformat(pushed_at.replace("Z", "+00:00"))
            days_since = max(0, (_dt.datetime.now(_dt.timezone.utc) - ts).days)
        except (ValueError, TypeError):
            days_since = 0

    commits, _, cstatus = _get(
        f"{API}/repos/{owner_repo}/commits?per_page=100", token, etag
    )
    if cstatus in (0, 403, 429):
        commits = []

    cutoff = time.time() - window_days * 86400
    active_days: set[str] = set()
    commits_in_window = 0
    bot_hits = 0
    commit_rows = commits if isinstance(commits, list) else []
    for c in commit_rows:
        info = (c.get("commit") or {}) if isinstance(c, dict) else {}
        when = (info.get("author") or {}).get("date")
        if not when:
            continue
        try:
            import datetime as _dt

            ts = _dt.datetime.fromisoformat(str(when).replace("Z", "+00:00"))
        except (ValueError, TypeError):
            continue
        if ts.timestamp() >= cutoff:
            commits_in_window += 1
            # 均匀度按**有提交的天数**记，不是提交条数 —— 条数可被一次批量提交刷高。
            active_days.add(str(when)[:10])
        author = (info.get("author") or {}).get("name") or ""
        msg = info.get("message") or ""
        login = ((c.get("author") or {}) or {}).get("login") or ""
        if _BOT_RE.search(author) or _BOT_RE.search(login) or _BOT_RE.search(msg):
            bot_hits += 1

    human_hits = len(commit_rows) - bot_hits
    if not commit_rows:
        automation = "unknown"
    elif bot_hits and human_hits:
        automation = "mixed"
    elif bot_hits:
        automation = "automated"
    else:
        automation = "human"

    out.update(
        {
            "window_days": window_days,
            "commits_in_window": commits_in_window,
            "active_days": len(active_days),
            "days_since_update": days_since,
            "automation": automation,
            # ⛔ 许可与内容核实**不在这里**裁决 —— 默认 false，由调用方用 --verified 声明。
            "verified": False,
            "artifact_count": int(repo.get("size") or 0),
            "popularity": int(repo.get("stargazers_count") or 0),
        }
    )
    return out


def emit_signals(candidates: list[str], token: str | None, window_days: int) -> dict[str, Any]:
    signals: list[dict[str, Any]] = []
    errors: list[dict[str, Any]] = []
    for raw in candidates:
        parsed = parse_candidate(raw)
        if parsed is None:
            errors.append({"source_id": raw.strip(), "error": "unparseable (not a GitHub repo)"})
            continue
        owner_repo, _kind = parsed
        sig = collect_github(owner_repo, token, window_days)
        if sig.get("error"):
            errors.append(sig)
            continue
        signals.append(sig)
    return {"signals": signals, "errors": errors}

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # 实跑自身 --help，要求 argparse 出口为 0（真实行为，非结构占位）。
    import subprocess as _sp
    import sys as _sys
    r = _sp.run([_sys.executable, __file__, "--help"],
                capture_output=True, timeout=60)
    assert r.returncode == 0, r.stderr[-300:]
    print("selftest ok: L1 smoke (--help 出口)")
def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="外部吸收候选源多因子排序")
    ap.add_argument("--selftest", action="store_true", help="L1 自测（ADR 接缝契约）")
    ap.add_argument("candidates", nargs="?", help="含 URL 的文件；缺省读 stdin")
    ap.add_argument("--top", type=int, default=10, help="输出前 N 名（默认 10）")
    ap.add_argument("--window-days", type=int, default=30, help="观测窗口天数（默认 30）")
    ap.add_argument("--signals-only", help="已有信号 JSON，直接排序（不联网）")
    ap.add_argument("--emit-signals-only", action="store_true", help="只产出信号 JSON，不排序")
    ap.add_argument("--verified", action="append", default=[],
                    help="声明已核实的源（可重复），其 verified=true")
    ap.add_argument("--explain", action="store_true", help="打印分项")
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0

    if args.signals_only:
        raw = open(args.signals_only, encoding="utf-8").read()
        payload = json.loads(raw)
    else:
        if args.candidates:
            with open(args.candidates, encoding="utf-8") as fh:
                lines = fh.readlines()
        else:
            lines = sys.stdin.readlines()
        candidates = [ln.strip() for ln in lines if ln.strip()]
        if not candidates:
            print("no candidates given (stdin or a file).", file=sys.stderr)
            return 2
        payload = emit_signals(candidates, os.environ.get("GITHUB_TOKEN"), args.window_days)

    signals = payload.get("signals", [])
    errors = payload.get("errors", [])
    verified = {v.strip() for v in args.verified}
    for sig in signals:
        if sig.get("source_id") in verified:
            sig["verified"] = True

    if args.emit_signals_only:
        json.dump({"signals": signals, "errors": errors}, sys.stdout, ensure_ascii=False, indent=2)
        print()
        return 0

    if not signals:
        for e in errors:
            print(f"[collect-failed] {e.get('source_id')}: {e.get('error')}", file=sys.stderr)
        print("no signals collected — that means the input or the network is wrong,",
              file=sys.stderr)
        print("NOT that the candidates are unworthy.", file=sys.stderr)
        return 3

    tmp = os.path.join(REPO_ROOT, ".neotrix", "source-signals.tmp.json")
    os.makedirs(os.path.dirname(tmp), exist_ok=True)
    with open(tmp, "w", encoding="utf-8") as fh:
        json.dump({"signals": signals}, fh, ensure_ascii=False)

    cmd = [
        "cargo", "run", "--quiet", "-p", "neotrix", "--bin", "nt-source-score", "--",
    ]
    if args.explain:
        cmd.append("--explain")
    cmd += ["-", ]
    proc = subprocess.run(cmd, input=open(tmp, encoding="utf-8").read(),
                          text=True, cwd=REPO_ROOT)
    try:
        os.remove(tmp)
    except OSError:
        pass

    if errors:
        print("", file=sys.stderr)
        print(f"[{len(errors)} candidate(s) failed collection and are NOT in the ranking]:",
              file=sys.stderr)
        for e in errors[:10]:
            print(f"  - {e.get('source_id')}: {e.get('error')}", file=sys.stderr)

    if proc.returncode != 0:
        return 2
    print("", file=sys.stderr)
    print(f"⚠️  Ranking produced for {len(signals)} source(s). This says \"look here",
          file=sys.stderr)
    print("   first\" — NOT \"licensed\", NOT \"meltables\", NOT \"non-duplicate\".",
          file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))