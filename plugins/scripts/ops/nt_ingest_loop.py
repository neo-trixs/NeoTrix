#!/usr/bin/env python3
"""nt_ingest_loop —— 持续摄入的**统一调度面**（心跳巡检 / RSS 拉取 / 摘要摄入 / 精华摄入）

**为什么需要它**（TODO `nt-ingest-scheduler` 的原始证据，2026-10-21）：
    仓内有**三套互不统一的节奏**：
      · `nt-train-export --heartbeat`   —— 只读安全巡检（Rust bin，注释里写「建议 cron/launchd」）
      · `nt_feed_watch.py --watch`      —— 自带轮询（自己 sleep，自己决定节奏）
      · `nt_douyin_capture.py` + `nt_video_digest.py` —— 一次性（谁调用谁决定节奏）
    ⇒ 没有统一退避、没有统一幂等契约、失败散落在各自的 stderr 里，
      **"某段长期坏了"这件事没有任何一个地方看得见**。

    本脚本**不重写任何一段**：它只做**调度面** ——
    按固定顺序调用既有入口、给每段**独立**的失败退避、把失败抬到**一个**可观测面
    （退出码 + 状态文件 + JSONL 日志三处同时可见）。

**幂等口径（内容指纹，不靠时间戳）**：
    调度面**自己一行摄入队列都不写** ⇒ 幂等性完全由各段自己的**内容指纹**保证，
    本脚本只负责「别把同一段在退避期内跑两遍」：

    | 段         | 既有入口                  | 幂等键                                | 落哪                              |
    |------------|---------------------------|---------------------------------------|-----------------------------------|
    | 心跳巡检   | `nt-train-export --heartbeat` | 无（只读，不落盘）                 | —                                 |
    | RSS 拉取   | `nt_feed_watch.py`        | 条目 guid/link/title                   | `~/.neotrix/feed_seen.json`       |
    | 摘要摄入   | `nt_video_digest.py`      | 文件 size+mtime_ns（或 sha256 前 8 位）| `~/.neotrix/video_digest_seen.json`|
    | 精华摄入   | `nt-train-export --essence` | 内容派生 id（title+mechanism 哈希）  | 晶体 cocoons 内部                 |

    ⚠️ **时间戳只出现在「调度」里，不出现在「幂等」里**：
    退避需要墙钟（下次何时可重试），但它决定的是**何时再问一次**，
    不是**要不要摄入** ⇒ 「这段内容摄入过没有」一律问内容指纹。

**退避口径**：
    初始 60s ⇒ ×2 ⇒ ×2 … ⇒ 上限 3600s（`--base-delay` / `--factor` / `--max-delay` 可调）。
    退避中的源**本轮不执行**（省一次网络/风控），但**失败状态不消失**：
    状态文件记 `consecutive_failures` / `last_error` / `next_retry_at`，
    退出码保持非 0 ⇒ 失败**不被掩盖**（cron/launchd 能看见）。

**四段的顺序与失败隔离**：
    heartbeat → feed → digest → essence ⇒ 一段失败**不掀翻**后面的段
    （每段独立退避、独立退出码记录）。

用法：
    # 列出解析到的段 + 各自上次状态（不执行、不写盘）
    python3 plugins/scripts/ops/nt_ingest_loop.py --list

    # 跑一轮（默认只跑心跳段；其余段需显式配置）
    python3 plugins/scripts/ops/nt_ingest_loop.py \
        --feeds ~/.neotrix/feeds.txt --digest-dir ~/资料 --essence-file ~/.neotrix/essence.jsonl

    # 只跑某一段（名字精确匹配，或 `feed:` 这种前缀）
    python3 plugins/scripts/ops/nt_ingest_loop.py --only feed:

    # 干跑：只解析并打印将要执行什么
    python3 plugins/scripts/ops/nt_ingest_loop.py --dry-run

    # 自检（合成夹具；死/活两态都必须判对）
    python3 plugins/scripts/ops/nt_ingest_loop.py --selftest

⛔ 本脚本**不碰**摄入队列、不碰各段的 seen 文件 ⇒ 幂等责任在既有脚本里，
   调度面只负责「调谁、何时调、失败了怎么办」。
⛔ **不新增 `[[bin]]`**（ADR-RUST-PYTHON-SEAM §3.2）⇒ 能力脚本走 Python stdlib。
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.parse
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

# ── 常量 ────────────────────────────────────────────────────────────────
STATE_VERSION = 1
DEFAULT_STATE = Path.home() / ".neotrix" / "ingest_scheduler_state.json"
DEFAULT_LOG = Path.home() / ".neotrix" / "ingest_scheduler.log"
DEFAULT_LOCK = Path.home() / ".neotrix" / "ingest_scheduler.lock"

#: 退避参数（初始 / 倍率 / 上限）——单位秒。
DEFAULT_BASE_DELAY = 60.0
DEFAULT_FACTOR = 2.0
DEFAULT_MAX_DELAY = 3600.0
#: 单段默认超时（秒）。精华段要读写整份 cocoons.json ⇒ 默认给得宽。
DEFAULT_TIMEOUT = 900.0
#: 锁的默认最长占用（秒）——超过即视为陈旧锁，可被接管。
DEFAULT_LOCK_STALE = 6 * 3600.0

#: JSONL 日志轮转阈值。
LOG_MAX_BYTES = 2 * 1024 * 1024
#: 抓取子进程输出尾部多少字节进日志/状态（防日志爆炸）。
TAIL_BYTES = 2000
#: 状态文件里 `last_error` 保留的最大字符数。
ERROR_MAX_CHARS = 600

#: 段状态词汇（**四态**，语义互斥）：
#:   ok       —— 本轮执行成功
#:   failed   —— 本轮执行失败（非 0 退出码 / 超时 / 起不来）
#:   backoff  —— 本轮**没执行**（上次失败的退避期还没到）⇒ 仍是"不健康"
#:   disabled —— 没配置（如找不到二进制 / 没给源列表）⇒ 不算失败，但记录原因
STATUS_OK = "ok"
STATUS_FAILED = "failed"
STATUS_BACKOFF = "backoff"
STATUS_DISABLED = "disabled"

#: 退出码口径（与 nt_video_digest / nt_feed_watch 对齐）：
EXIT_OK = 0            # 全部健康
EXIT_ALL_FAILED = 1    # 全部不健康
EXIT_PARTIAL = 2       # 部分不健康
EXIT_USAGE = 3         # 用法错 / 没有可跑的段


# ── 小工具 ──────────────────────────────────────────────────────────────
def iso(ts: float) -> str:
    """epoch 秒 → UTC ISO 串（状态文件里的时间一律用它，人眼可读）。"""
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(ts))


def short_hash(text: str, n: int = 8) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:n]


def read_tail(path: Path, limit: int = TAIL_BYTES) -> str:
    """读文件**尾部** limit 字节（防日志/状态被大输出撑爆）。"""
    try:
        size = path.stat().st_size
        with path.open("rb") as fh:
            if size > limit:
                fh.seek(size - limit)
            data = fh.read()
    except OSError:
        return ""
    return data.decode("utf-8", "replace").strip()


def find_repo_root(explicit: str = "") -> Path:
    """定位仓根（用于 `{repo}` 占位符）。优先显式参数，否则从本脚本位置向上找。"""
    if explicit:
        return Path(explicit).expanduser().resolve()
    here = Path(__file__).resolve()
    for parent in here.parents:
        if (parent / "plugins" / "scripts" / "ops").is_dir():
            return parent
    return here.parents[3] if len(here.parents) > 3 else here.parent


def find_train_export(repo: Path) -> Optional[str]:
    """找 `nt-train-export` 可执行文件。

    顺序：`$NT_TRAIN_EXPORT` → release → debug → PATH。
    找不到返回 None（**不报错**：段变成 disabled 并记录原因 ⇒ 不是"失败"）。
    """
    env = os.environ.get("NT_TRAIN_EXPORT", "").strip()
    if env:
        return env
    for rel in ("target/release/nt-train-export", "target/debug/nt-train-export"):
        cand = repo / rel
        if cand.exists() and os.access(str(cand), os.X_OK):
            return str(cand)
    return shutil.which("nt-train-export")


def stage_name_for_feed(url: str) -> str:
    """feed 段的稳定名字（同一 URL ⇒ 同一名字 ⇒ 退避状态跨轮次保持）。"""
    host = urllib.parse.urlparse(url).netloc or "local"
    host = re.sub(r"[^A-Za-z0-9_.-]", "_", host)[:40]
    return f"feed:{host}-{short_hash(url)}"


# ── 状态文件 ────────────────────────────────────────────────────────────
def fresh_state() -> Dict[str, Any]:
    return {"version": STATE_VERSION, "updated_at": iso(time.time()), "stages": {}}


def load_state(path: Path) -> Dict[str, Any]:
    """读状态文件。坏文件 ⇒ 空状态 **并在 stderr 告警**（不静默吞）。

    ⚠️ 坏状态文件 ⇒ 退避记录全丢 ⇒ 失败的源会被立刻重试一次。
    这不掩盖失败（第一次重试照样失败、照样记新的退避），但会多打一次源 ⇒ 告警。
    """
    if not path.exists():
        return fresh_state()
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as e:
        print(f"[nt-ingest-loop] WARN 状态文件不可读（按空状态处理，退避记录已丢）: {path} ({e})",
              file=sys.stderr)
        return fresh_state()
    if not isinstance(data, dict) or not isinstance(data.get("stages"), dict):
        print(f"[nt-ingest-loop] WARN 状态文件结构不认识（按空状态处理）: {path}", file=sys.stderr)
        return fresh_state()
    return data


def save_state(path: Path, state: Dict[str, Any]) -> None:
    """原子写状态文件（同目录 tmp + rename ⇒ 半截文件不会留下）。"""
    state["version"] = STATE_VERSION
    state["updated_at"] = iso(time.time())
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")
    os.replace(str(tmp), str(path))


# ── JSONL 日志 ──────────────────────────────────────────────────────────
def append_log(path: Path, record: Dict[str, Any]) -> None:
    """追加一行 JSON 到调度日志（超过阈值轮转一份 .1）。"""
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        if path.exists() and path.stat().st_size > LOG_MAX_BYTES:
            os.replace(str(path), str(path) + ".1")
        with path.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(record, ensure_ascii=False) + "\n")
    except OSError as e:
        print(f"[nt-ingest-loop] WARN 写调度日志失败: {path} ({e})", file=sys.stderr)


# ── 互斥锁（防 cron 叠跑）──────────────────────────────────────────────
def _pid_alive(pid: int) -> bool:
    if pid <= 0:
        return False
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    except OSError:
        return False
    return True


def acquire_lock(path: Path, stale_sec: float) -> Tuple[bool, Dict[str, Any]]:
    """取锁。返回 `(拿到?, 锁信息)`。

    陈旧锁判定：持有进程已死 **或** 锁的年龄超过 `stale_sec` ⇒ 接管（并记录）。
    """
    path.parent.mkdir(parents=True, exist_ok=True)
    info: Dict[str, Any] = {}
    for _ in range(2):
        try:
            fd = os.open(str(path), os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)
        except FileExistsError:
            try:
                info = json.loads(path.read_text(encoding="utf-8"))
                if not isinstance(info, dict):
                    info = {}
            except (OSError, json.JSONDecodeError):
                info = {}
            pid = int(info.get("pid") or 0)
            started = float(info.get("started_epoch") or 0.0)
            age = time.time() - started if started else 0.0
            if _pid_alive(pid) and age <= stale_sec:
                return False, info
            print(f"[nt-ingest-loop] WARN 接管陈旧锁（pid={pid} age={int(age)}s）: {path}",
                  file=sys.stderr)
            try:
                path.unlink()
            except OSError:
                pass
            continue
        payload = {
            "pid": os.getpid(),
            "started_at": iso(time.time()),
            "started_epoch": time.time(),
        }
        os.write(fd, json.dumps(payload, ensure_ascii=False).encode("utf-8"))
        os.close(fd)
        return True, payload
    return False, info


def release_lock(path: Path, payload: Dict[str, Any]) -> None:
    """放锁（只放自己的：锁里 pid 不是我 ⇒ 不动它）。"""
    try:
        cur = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return
    if int(cur.get("pid") or 0) != int(payload.get("pid") or 0):
        return
    try:
        path.unlink()
    except OSError:
        pass


# ── 退避 ────────────────────────────────────────────────────────────────
def compute_backoff(consecutive_failures: int, base: float, factor: float, max_delay: float) -> float:
    """指数退避：base × factor^(n-1)，封顶 max_delay。

    n = 1 ⇒ base；n = 2 ⇒ base×factor；… ⇒ 封顶。
    ⛔ **必须有上限**（否则连续失败会把重试推到天荒地老 ⇒ 等于静默停摆）。
    """
    if consecutive_failures <= 0:
        return 0.0
    delay = float(base) * (float(factor) ** (consecutive_failures - 1))
    return float(min(float(max_delay), delay))


def stage_is_in_backoff(prev: Dict[str, Any], now: float) -> bool:
    """**退避闸门**：该段此刻是否处于退避期（该跑 ⇒ False）。

    ⚠️ 这是"失败不被掩盖"的核心：退避**只**跳过执行，
    绝不把 `status` 改回健康（那才是掩盖）。
    """
    nxt = prev.get("next_retry_epoch")
    if nxt is None:
        return False
    try:
        return now < float(nxt)
    except (TypeError, ValueError):
        return False


# ── 段的执行 ────────────────────────────────────────────────────────────
def run_command(cmd: Sequence[str], timeout: float, cwd: Optional[Path]) -> Dict[str, Any]:
    """跑一条命令 ⇒ `{rc, ok, error, out_tail, err_tail, duration_sec}`。

    输出**落临时文件再读尾部**（不用 capture_output ⇒ 大输出不会撑爆内存）。
    超时 ⇒ subprocess.run 会杀掉子进程 ⇒ 记 failed（不是"还在跑"）。
    """
    started = time.time()
    with tempfile.TemporaryDirectory(prefix="ntil-run-") as td:
        out_path = Path(td) / "out"
        err_path = Path(td) / "err"
        rc: Optional[int] = None
        error = ""
        with out_path.open("wb") as fo, err_path.open("wb") as fe:
            try:
                proc = subprocess.run(
                    list(cmd),
                    stdout=fo,
                    stderr=fe,
                    stdin=subprocess.DEVNULL,
                    timeout=timeout,
                    cwd=str(cwd) if cwd else None,
                    env=os.environ.copy(),
                    check=False,
                )
                rc = proc.returncode
            except subprocess.TimeoutExpired:
                rc = 124
                error = f"超时（>{int(timeout)}s）⇒ 已终止"
            except FileNotFoundError as e:
                rc = 127
                error = f"命令不存在: {e}"
            except OSError as e:
                rc = 126
                error = f"起不来: {e}"
        out_tail = read_tail(out_path)
        err_tail = read_tail(err_path)
    if error:
        message = error
    elif rc != 0:
        message = f"退出码 {rc}"
        if err_tail:
            message += f"：{err_tail[-ERROR_MAX_CHARS:]}"
    else:
        message = ""
    return {
        "rc": rc,
        "ok": rc == 0,
        "error": message,
        "out_tail": out_tail,
        "err_tail": err_tail,
        "duration_sec": round(time.time() - started, 3),
    }


# ── 段清单（manifest + 内置默认）───────────────────────────────────────
def _stage(name: str, kind: str, cmd: Sequence[str], timeout: Optional[float] = None,
           enabled: bool = True, note: str = "", reason: str = "") -> Dict[str, Any]:
    return {
        "name": name,
        "kind": kind,
        "cmd": list(cmd),
        "timeout": timeout,
        "enabled": enabled,
        "note": note,
        "reason": reason,
    }


def builtin_stages(repo: Path, home: Path, feeds: Sequence[str], digest_dir: str,
                   essence_file: str, want_heartbeat: bool,
                   digest_fingerprint: str = "mtime") -> List[Dict[str, Any]]:
    """内置四段（**复用既有入口，不重写**）。

    - heartbeat：`nt-train-export --heartbeat`（只读巡检）
    - feed     ：`nt_feed_watch.py --source <url>`（一个源一段 ⇒ 单源失败可单独退避）
    - digest   ：`nt_video_digest.py --from-dir <dir>`
    - essence  ：`nt-train-export --essence <file>`
    """
    stages: List[Dict[str, Any]] = []
    feed_script = str(repo / "plugins" / "scripts" / "ops" / "nt_feed_watch.py")
    digest_script = str(repo / "plugins" / "scripts" / "ops" / "nt_video_digest.py")
    queue = str(home / ".neotrix" / "crawl_queue.jsonl")

    if want_heartbeat:
        binary = find_train_export(repo)
        if binary:
            stages.append(_stage("heartbeat", "heartbeat", [binary, "--heartbeat"],
                                 note="只读安全巡检（不落盘）"))
        else:
            stages.append(_stage("heartbeat", "heartbeat", [], enabled=False,
                                 reason="找不到 nt-train-export（设 $NT_TRAIN_EXPORT 或先构建）"))

    for url in feeds:
        url = url.strip()
        if not url or url.startswith("#"):
            continue
        stages.append(_stage(
            stage_name_for_feed(url), "feed",
            [sys.executable, feed_script,
             "--source", url,
             "--queue", queue,
             "--seen", str(home / ".neotrix" / "feed_seen.json"),
             "--domain", "feed"],
            note=f"RSS 拉取 {url}",
        ))

    if digest_dir:
        stages.append(_stage(
            "digest", "digest",
            [sys.executable, digest_script,
             "--from-dir", str(Path(digest_dir).expanduser()),
             "--queue", queue,
             "--seen", str(home / ".neotrix" / "video_digest_seen.json"),
             "--domain", "video",
             # 指纹口径沿用 nt_video_digest 的既有默认（size+mtime_ns）；
             # `--digest-fingerprint sha256` 换成纯内容口径（更慢，见文档「已知缺口」）。
             "--fingerprint", digest_fingerprint],
            note=f"本地媒体摘要摄入 {digest_dir}（指纹 {digest_fingerprint}）",
        ))

    if essence_file:
        binary = find_train_export(repo)
        if binary:
            stages.append(_stage(
                "essence", "essence",
                [binary, "--essence", str(Path(essence_file).expanduser())],
                timeout=1800.0,
                note=f"精华摄入 {essence_file}",
            ))
        else:
            stages.append(_stage("essence", "essence", [], enabled=False,
                                 reason="找不到 nt-train-export（设 $NT_TRAIN_EXPORT 或先构建）"))
    return stages


def load_manifest(path: Path) -> List[Dict[str, Any]]:
    """读 manifest（JSON）。结构不认识 ⇒ 抛错（**不许**静默当空清单）。"""
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except OSError as e:
        raise ValueError(f"读 manifest 失败: {e}") from e
    except json.JSONDecodeError as e:
        raise ValueError(f"manifest 不是 JSON: {e}") from e
    if not isinstance(data, dict) or not isinstance(data.get("stages"), list):
        raise ValueError("manifest 结构不认识：需要 {\"stages\": [...]}")
    out: List[Dict[str, Any]] = []
    for raw in data["stages"]:
        if not isinstance(raw, dict):
            raise ValueError(f"manifest 里有非对象条目: {raw!r}")
        name = str(raw.get("name") or "").strip()
        cmd = raw.get("cmd")
        if not name:
            raise ValueError("manifest 里有段缺 name")
        if cmd is None:
            out.append(_stage(name, str(raw.get("kind") or "custom"), [],
                              enabled=False, reason=str(raw.get("reason") or "manifest 未给 cmd")))
            continue
        if not isinstance(cmd, list) or not cmd or not all(isinstance(x, str) for x in cmd):
            raise ValueError(f"manifest 段 {name} 的 cmd 必须是字符串数组")
        out.append(_stage(
            name, str(raw.get("kind") or "custom"), cmd,
            timeout=float(raw["timeout"]) if raw.get("timeout") is not None else None,
            enabled=bool(raw.get("enabled", True)),
            note=str(raw.get("note") or ""),
        ))
    return out


def expand_cmd(cmd: Sequence[str], repo: Path, home: Path) -> List[str]:
    """展开 `{repo}` / `{home}` / `{state_dir}` 占位符。"""
    mapping = {
        "{repo}": str(repo),
        "{home}": str(home),
        "{state_dir}": str(home / ".neotrix"),
    }
    out: List[str] = []
    for part in cmd:
        s = part
        for key, val in mapping.items():
            s = s.replace(key, val)
        out.append(s)
    return out


def merge_stages(builtin: Sequence[Dict[str, Any]],
                 manifest: Sequence[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """合并：manifest 同名段覆盖内置段；其余内置段保留。"""
    by_name: Dict[str, Dict[str, Any]] = {s["name"]: dict(s) for s in builtin}
    for s in manifest:
        by_name[s["name"]] = dict(s)
    return list(by_name.values())


# ── 主流程 ──────────────────────────────────────────────────────────────
def run_chain(stages: Sequence[Dict[str, Any]], ctx: Dict[str, Any]) -> Dict[str, Any]:
    """跑一轮：每段独立退避、独立记状态 ⇒ **一段失败不掀翻后面的段**。

    返回 `{results, state, rc}`。`results[i]` = 该段本轮结果。
    """
    now = time.time()
    state = load_state(ctx["state_path"])
    state_stages: Dict[str, Any] = state.setdefault("stages", {})
    results: List[Dict[str, Any]] = []

    for stage in stages:
        name = stage["name"]
        prev = state_stages.get(name) if isinstance(state_stages.get(name), dict) else {}
        prev = prev or {}

        # ① 没配 cmd ⇒ disabled（**不是失败**：是"没要求跑"）
        if not stage.get("enabled", True) or not stage.get("cmd"):
            reason = stage.get("reason") or "未配置"
            state_stages[name] = {
                "status": STATUS_DISABLED,
                "reason": reason,
                "last_seen_at": iso(now),
            }
            results.append({"name": name, "kind": stage.get("kind", ""), "status": STATUS_DISABLED,
                            "rc": None, "error": reason, "duration_sec": 0.0,
                            "next_retry_at": None, "backoff_sec": 0.0})
            print(f"[nt-ingest-loop] SKIP {name}（{reason}）", file=sys.stderr)
            continue

        # ② 退避闸门：还在退避期 ⇒ 本轮**不执行**（但状态仍是不健康）
        if stage_is_in_backoff(prev, now):
            nxt = prev.get("next_retry_at")
            entry = dict(prev)
            entry.update({
                "status": STATUS_BACKOFF,
                "last_seen_at": iso(now),
                "skipped_by_backoff": int(prev.get("skipped_by_backoff", 0)) + 1,
            })
            state_stages[name] = entry
            results.append({"name": name, "kind": stage.get("kind", ""), "status": STATUS_BACKOFF,
                            "rc": prev.get("last_rc"), "error": prev.get("last_error", ""),
                            "duration_sec": 0.0, "next_retry_at": nxt,
                            "backoff_sec": float(prev.get("backoff_sec") or 0.0)})
            print(f"[nt-ingest-loop] BACKOFF {name}（退避中，下次可重试: {nxt}）", file=sys.stderr)
            append_log(ctx["log_path"], {
                "ts": iso(now), "event": "stage_backoff", "stage": name,
                "next_retry_at": nxt, "last_error": prev.get("last_error", ""),
            })
            continue

        # ③ 真执行
        timeout = float(stage.get("timeout") or ctx["timeout"])
        cmd = expand_cmd(stage["cmd"], ctx["repo"], ctx["home"])
        started = time.time()
        out = run_command(cmd, timeout, ctx["repo"])
        finished = time.time()

        if out["ok"]:
            state_stages[name] = {
                "status": STATUS_OK,
                "last_rc": 0,
                "last_ok_at": iso(finished),
                "last_duration_sec": out["duration_sec"],
                "consecutive_failures": 0,
                "backoff_sec": 0.0,
                "next_retry_at": None,
                "next_retry_epoch": None,
                "last_error": "",
                "runs": int(prev.get("runs", 0)) + 1,
                "ok_runs": int(prev.get("ok_runs", 0)) + 1,
                "fail_runs": int(prev.get("fail_runs", 0)),
                "last_seen_at": iso(finished),
            }
            results.append({"name": name, "kind": stage.get("kind", ""), "status": STATUS_OK,
                            "rc": 0, "error": "", "duration_sec": out["duration_sec"],
                            "next_retry_at": None, "backoff_sec": 0.0})
            print(f"[nt-ingest-loop] OK   {name}（{out['duration_sec']}s）", file=sys.stderr)
            append_log(ctx["log_path"], {
                "ts": iso(finished), "event": "stage_result", "stage": name,
                "status": STATUS_OK, "rc": 0, "duration_sec": out["duration_sec"],
            })
            continue

        # ④ 失败 ⇒ 退避（指数 + 上限）＋ 状态/日志/退出码三处留痕
        fails = int(prev.get("consecutive_failures", 0)) + 1
        delay = compute_backoff(fails, ctx["base_delay"], ctx["factor"], ctx["max_delay"])
        next_epoch = finished + delay
        err = out["error"][:ERROR_MAX_CHARS]
        state_stages[name] = {
            "status": STATUS_FAILED,
            "last_rc": out["rc"],
            "last_failed_at": iso(finished),
            "last_duration_sec": out["duration_sec"],
            "consecutive_failures": fails,
            "backoff_sec": delay,
            "next_retry_at": iso(next_epoch),
            "next_retry_epoch": next_epoch,
            "last_error": err,
            "runs": int(prev.get("runs", 0)) + 1,
            "ok_runs": int(prev.get("ok_runs", 0)),
            "fail_runs": int(prev.get("fail_runs", 0)) + 1,
            "last_seen_at": iso(finished),
        }
        results.append({"name": name, "kind": stage.get("kind", ""), "status": STATUS_FAILED,
                        "rc": out["rc"], "error": err, "duration_sec": out["duration_sec"],
                        "next_retry_at": iso(next_epoch), "backoff_sec": delay})
        print(f"[nt-ingest-loop] FAIL {name}：{err}（退避 {int(delay)}s，下次可重试 {iso(next_epoch)}）",
              file=sys.stderr)
        append_log(ctx["log_path"], {
            "ts": iso(finished), "event": "stage_result", "stage": name,
            "status": STATUS_FAILED, "rc": out["rc"], "duration_sec": out["duration_sec"],
            "error": err, "consecutive_failures": fails, "backoff_sec": delay,
            "next_retry_at": iso(next_epoch),
        })

    save_state(ctx["state_path"], state)

    enabled = [r for r in results if r["status"] != STATUS_DISABLED]
    unhealthy = [r for r in enabled if r["status"] in (STATUS_FAILED, STATUS_BACKOFF)]
    if not enabled:
        rc = EXIT_USAGE
    elif not unhealthy:
        rc = EXIT_OK
    elif len(unhealthy) == len(enabled):
        rc = EXIT_ALL_FAILED
    else:
        rc = EXIT_PARTIAL
    return {"results": results, "state": state, "rc": rc}


# ── 自检（合成夹具；死/活两态都必须判对）────────────────────────────────
def _fake_ok() -> List[str]:
    return [sys.executable, "-c", "print('fake ok')"]


def _fake_fail() -> List[str]:
    return [sys.executable, "-c", "import sys; sys.stderr.write('boom\\n'); sys.exit(3)"]


#: 模拟 feed_seen 口径的假段：**内容指纹**去重 ⇒ 同一 key 只写一次队列。
_FAKE_QUEUE_STAGE = (
    "import json,os,sys\n"
    "q,s=sys.argv[1],sys.argv[2]\n"
    "key='item-1'\n"
    "seen=[]\n"
    "if os.path.exists(s):\n"
    "    seen=json.load(open(s)).get('seen',[])\n"
    "if key in seen:\n"
    "    print('dup'); sys.exit(0)\n"
    "os.makedirs(os.path.dirname(q),exist_ok=True)\n"
    "open(q,'a').write(json.dumps({'url':key,'title':'t','content':'c','domain':'d'})+'\\n')\n"
    "json.dump({'seen':sorted(seen+[key])},open(s,'w'))\n"
)


def _ctx(tmp: Path, **over: Any) -> Dict[str, Any]:
    ctx: Dict[str, Any] = {
        "repo": tmp,
        "home": tmp / "home",
        "state_path": tmp / "state.json",
        "log_path": tmp / "loop.log",
        "timeout": 30.0,
        "base_delay": 60.0,
        "factor": 2.0,
        "max_delay": 3600.0,
    }
    ctx.update(over)
    Path(ctx["home"]).mkdir(parents=True, exist_ok=True)
    Path(ctx["repo"]).mkdir(parents=True, exist_ok=True)
    return ctx


def _selftest() -> int:
    """合成夹具自检。

    覆盖：
      活态 —— 全成功 ⇒ rc=0；
      失败态 —— 一成一败 ⇒ rc=2，失败段记 consecutive_failures/next_retry_at；
      退避态 —— 立刻再跑 ⇒ 失败段**不执行**（runs 不增），成功段照跑；
      恢复态 —— 换掉失败命令 ⇒ 状态回 ok、连续失败归零、rc 回 0；
      幂等态 —— 3 轮跑同一队列 ⇒ 队列行数不增（内容指纹口径）；
      锁 —— 已有锁 ⇒ 拒绝叠跑；
      **变异探针** —— 把退避闸门置空 ⇒ 失败段会被再次执行 ⇒ 证明闸门是"活的"
        （否则本自检就是"报 PASS 却结构上不可能失败"）。
    """
    results: List[Tuple[str, bool, str]] = []
    tmp = Path(tempfile.mkdtemp(prefix="ntil-selftest-"))

    def stage(name: str, cmd: List[str], timeout: Optional[float] = None) -> Dict[str, Any]:
        return {"name": name, "kind": "custom", "cmd": cmd, "timeout": timeout,
                "enabled": True, "note": "", "reason": ""}

    # ── 活态 ──
    try:
        ctx = _ctx(tmp / "live")
        st = run_chain([stage("a", _fake_ok()), stage("b", _fake_ok())], ctx)
        problems = []
        if st["rc"] != EXIT_OK:
            problems.append(f"期望 rc=0，实际 {st['rc']}")
        for r in st["results"]:
            if r["status"] != STATUS_OK:
                problems.append(f"{r['name']} 状态 {r['status']}")
        saved = load_state(ctx["state_path"])
        if saved["stages"]["a"]["consecutive_failures"] != 0:
            problems.append("成功段的连续失败数没归零")
        results.append(("活态：两段都成功 ⇒ rc=0 且连续失败归零", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：两段都成功 ⇒ rc=0 且连续失败归零", False, f"异常 {e!r}"))

    # ── 失败态 + 退避态 + 恢复态 ──
    try:
        ctx = _ctx(tmp / "fail")
        stages = [stage("good", _fake_ok()), stage("bad", _fake_fail())]
        st1 = run_chain(stages, ctx)
        problems = []
        if st1["rc"] != EXIT_PARTIAL:
            problems.append(f"期望 rc=2（一成一败），实际 {st1['rc']}")
        saved = load_state(ctx["state_path"])
        bad = saved["stages"]["bad"]
        if bad["status"] != STATUS_FAILED:
            problems.append(f"失败段状态 {bad['status']}")
        if bad["consecutive_failures"] != 1:
            problems.append(f"连续失败数 {bad['consecutive_failures']}")
        if not bad.get("next_retry_at"):
            problems.append("失败段没有 next_retry_at（退避没落盘）")
        if not bad.get("last_error"):
            problems.append("失败段没有 last_error（失败不可观测）")
        if saved["stages"]["good"]["status"] != STATUS_OK:
            problems.append("好源受了坏源的影响（不该掀翻）")
        results.append(("失败态：一成一败 ⇒ rc=2，退避与错误都落盘，好源不受影响",
                        not problems, "; ".join(problems)))

        # 第二轮：坏源处于退避期 ⇒ 不执行；好源照跑
        st2 = run_chain(stages, ctx)
        problems = []
        saved2 = load_state(ctx["state_path"])
        bad2 = saved2["stages"]["bad"]
        if bad2["status"] != STATUS_BACKOFF:
            problems.append(f"第二轮坏源状态应为 backoff，实际 {bad2['status']}")
        if int(bad2["runs"]) != int(bad["runs"]):
            problems.append(f"退避期内坏源仍被执行了（runs {bad['runs']}→{bad2['runs']}）")
        if int(saved2["stages"]["good"]["runs"]) != int(saved["stages"]["good"]["runs"]) + 1:
            problems.append("好源第二轮没跑")
        if st2["rc"] != EXIT_PARTIAL:
            problems.append(f"第二轮 rc 期望仍为 2（失败不被掩盖），实际 {st2['rc']}")
        results.append(("退避态：坏源被跳过不执行，好源照跑，退出码仍非 0",
                        not problems, "; ".join(problems)))

        # 恢复态：退避期到了（把 next_retry_epoch 拨回过去，模拟时间流逝）
        #        且把坏源换成好命令 ⇒ 状态回 ok、连续失败归零
        saved2b = load_state(ctx["state_path"])
        saved2b["stages"]["bad"]["next_retry_epoch"] = time.time() - 1.0
        saved2b["stages"]["bad"]["next_retry_at"] = iso(time.time() - 1.0)
        save_state(ctx["state_path"], saved2b)
        st3 = run_chain([stage("good", _fake_ok()), stage("bad", _fake_ok())], ctx)
        problems = []
        saved3 = load_state(ctx["state_path"])
        bad3 = saved3["stages"]["bad"]
        if bad3["status"] != STATUS_OK:
            problems.append(f"恢复后状态 {bad3['status']}")
        if bad3["consecutive_failures"] != 0:
            problems.append(f"恢复后连续失败数没归零：{bad3['consecutive_failures']}")
        if st3["rc"] != EXIT_OK:
            problems.append(f"恢复后 rc 期望 0，实际 {st3['rc']}")
        results.append(("恢复态：源恢复后状态回 ok、连续失败归零、rc 回 0",
                        not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("失败态/退避态/恢复态", False, f"异常 {e!r}"))

    # ── 幂等态：3 轮跑同一队列 ⇒ 行数不增（内容指纹口径）──
    try:
        ctx = _ctx(tmp / "idem")
        queue = tmp / "idem" / "queue.jsonl"
        seen = tmp / "idem" / "seen.json"
        cmd = [sys.executable, "-c", _FAKE_QUEUE_STAGE, str(queue), str(seen)]
        counts = []
        for _ in range(3):
            run_chain([stage("feed:fixture", cmd)], ctx)
            counts.append(len([l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()]))
        problems = []
        if counts[0] != 1:
            problems.append(f"第一轮应写 1 行，实际 {counts[0]}")
        if counts[1:] != [counts[0], counts[0]]:
            problems.append(f"队列在重复增长：{counts}")
        results.append(("幂等态：连跑 3 轮 ⇒ 队列行数不增（内容指纹口径）",
                        not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("幂等态：连跑 3 轮 ⇒ 队列行数不增", False, f"异常 {e!r}"))

    # ── 锁：已有锁 ⇒ 拒绝叠跑 ──
    try:
        ctx = _ctx(tmp / "lock")
        lock_path = tmp / "lock" / "loop.lock"
        ok, payload = acquire_lock(lock_path, 3600.0)
        problems = []
        if not ok:
            problems.append("第一次取锁失败")
        ok2, _ = acquire_lock(lock_path, 3600.0)
        if ok2:
            problems.append("锁没挡住第二次取锁（叠跑没防住）")
        release_lock(lock_path, payload)
        ok3, _ = acquire_lock(lock_path, 3600.0)
        if not ok3:
            problems.append("放锁后取不到锁")
        results.append(("锁：同一时刻只允许一个调度面在跑", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("锁：同一时刻只允许一个调度面在跑", False, f"异常 {e!r}"))

    # ── 变异探针：把退避闸门置空 ⇒ 坏源会被再次执行 ──
    # 目的：证明「退避」这条判据**真的在起作用**（不是"结构上不可能失败"的假绿）。
    try:
        ctx = _ctx(tmp / "mutate")
        stages = [stage("bad", _fake_fail())]
        run_chain(stages, ctx)
        before = load_state(ctx["state_path"])["stages"]["bad"]["runs"]
        original = globals()["stage_is_in_backoff"]
        try:
            globals()["stage_is_in_backoff"] = lambda *a, **k: False  # 变异：拆掉闸门
            run_chain(stages, ctx)
        finally:
            globals()["stage_is_in_backoff"] = original  # 还原（探针不留工作树）
        after = load_state(ctx["state_path"])["stages"]["bad"]["runs"]
        problems = []
        if after <= before:
            problems.append(
                f"拆掉退避闸门后坏源仍没被执行（runs {before}→{after}）"
                "⇒ 闸门形同虚设，本自检是假绿")
        results.append(("变异探针：拆掉退避闸门 ⇒ 坏源被再次执行（证明闸门有效）",
                        not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("变异探针：拆掉退避闸门", False, f"异常 {e!r}"))

    print("=== nt_ingest_loop --selftest ===")
    failed = 0
    for name, ok, detail in results:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(results) - failed}/{len(results)} 通过 ===")
    shutil.rmtree(tmp, ignore_errors=True)
    return 1 if failed else 0


# ── CLI ─────────────────────────────────────────────────────────────────
def _read_feeds(path: str) -> List[str]:
    """读 feed 列表文件（每行一个 URL，`#` 开头为注释）——口径同 nt_feed_watch。"""
    p = Path(path).expanduser()
    try:
        return p.read_text(encoding="utf-8").splitlines()
    except OSError as e:
        raise ValueError(f"读 feeds 文件失败: {p} ({e})") from e


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(
        description="持续摄入的统一调度面（心跳巡检 / RSS 拉取 / 摘要摄入 / 精华摄入）",
    )
    ap.add_argument("--manifest", default="", help="段清单文件（JSON：{\"stages\":[...]}）")
    ap.add_argument("--feeds", default="", help="feed 列表文件（每行一个 URL，# 为注释）")
    ap.add_argument("--digest-dir", default="", help="本地媒体目录（摘要摄入段）")
    ap.add_argument("--digest-fingerprint", choices=("mtime", "sha256"), default="mtime",
                    help="摘要段的指纹口径：mtime=size+mtime（nt_video_digest 既有默认，快）/"
                         "sha256=纯内容摘要前 8 位（慢，但只认内容）")
    ap.add_argument("--essence-file", default="", help="精华 JSONL 文件（精华摄入段）")
    ap.add_argument("--no-heartbeat", action="store_true", help="不跑心跳巡检段")
    ap.add_argument("--only", default="", help="只跑这些段（逗号分隔；`feed:` 这类前缀也算）")
    ap.add_argument("--state", default=str(DEFAULT_STATE), help="状态文件路径")
    ap.add_argument("--log", default=str(DEFAULT_LOG), help="JSONL 调度日志路径")
    ap.add_argument("--lock", default=str(DEFAULT_LOCK), help="互斥锁路径")
    ap.add_argument("--repo-root", default="", help="仓根（占位符 {repo}）")
    ap.add_argument("--home", default="", help="家目录（占位符 {home}；默认取 $HOME）")
    ap.add_argument("--base-delay", type=float, default=DEFAULT_BASE_DELAY, help="退避初始秒数")
    ap.add_argument("--factor", type=float, default=DEFAULT_FACTOR, help="退避倍率")
    ap.add_argument("--max-delay", type=float, default=DEFAULT_MAX_DELAY, help="退避上限秒数")
    ap.add_argument("--timeout", type=float, default=DEFAULT_TIMEOUT, help="单段超时秒数")
    ap.add_argument("--lock-stale", type=float, default=DEFAULT_LOCK_STALE, help="锁的最长占用秒数")
    ap.add_argument("--list", action="store_true", help="只列出解析到的段与上次状态")
    ap.add_argument("--dry-run", action="store_true", help="只解析并打印将要执行什么，不执行")
    ap.add_argument("--reset-backoff", default="", help="清掉某段的退避（段名，逗号分隔）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检（死/活两态）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    repo = find_repo_root(args.repo_root)
    home = Path(args.home).expanduser() if args.home else Path.home()

    # ── 解析段清单 ──
    try:
        feeds = _read_feeds(args.feeds) if args.feeds else []
        builtin = builtin_stages(repo, home, feeds, args.digest_dir, args.essence_file,
                                  not args.no_heartbeat, args.digest_fingerprint)
        manifest_stages = load_manifest(Path(args.manifest).expanduser()) if args.manifest else []
    except ValueError as e:
        print(f"[nt-ingest-loop] ERROR: {e}", file=sys.stderr)
        return EXIT_USAGE
    stages = merge_stages(builtin, manifest_stages)

    if args.only:
        wanted = [w.strip() for w in args.only.split(",") if w.strip()]
        stages = [s for s in stages
                  if s["name"] in wanted or any(s["name"].startswith(w) for w in wanted)]

    if not stages:
        print("[nt-ingest-loop] 没有可跑的段（检查 --manifest / --feeds / --digest-dir / --essence-file）",
              file=sys.stderr)
        return EXIT_USAGE

    state_path = Path(args.state).expanduser()
    log_path = Path(args.log).expanduser()

    # ── --list ──
    if args.list:
        known = load_state(state_path).get("stages", {})
        print(f"{'段名':<34} {'类型':<10} {'上次状态':<9} 备注")
        for s in stages:
            prev = known.get(s["name"], {}) if isinstance(known.get(s["name"]), dict) else {}
            st = prev.get("status", "-")
            note = s.get("note") or s.get("reason") or ""
            print(f"{s['name']:<34} {s.get('kind',''):<10} {st:<9} {note}")
        return EXIT_OK

    # ── --reset-backoff ──
    if args.reset_backoff:
        state = load_state(state_path)
        for name in [w.strip() for w in args.reset_backoff.split(",") if w.strip()]:
            entry = state.get("stages", {}).get(name)
            if isinstance(entry, dict):
                entry["status"] = STATUS_OK
                entry["consecutive_failures"] = 0
                entry["backoff_sec"] = 0.0
                entry["next_retry_at"] = None
                entry["next_retry_epoch"] = None
                print(f"[nt-ingest-loop] 已清除退避: {name}", file=sys.stderr)
            else:
                print(f"[nt-ingest-loop] WARN 状态里没有这一段: {name}", file=sys.stderr)
        save_state(state_path, state)
        return EXIT_OK

    # ── --dry-run ──
    if args.dry_run:
        known = load_state(state_path).get("stages", {})
        now = time.time()
        for s in stages:
            prev = known.get(s["name"], {}) if isinstance(known.get(s["name"]), dict) else {}
            cmd = " ".join(expand_cmd(s["cmd"], repo, home)) if s.get("cmd") else "(未配置)"
            gate = "退避中(将跳过)" if stage_is_in_backoff(prev, now) else "将执行"
            print(f"[dry-run] {s['name']}｜{gate}｜{cmd}")
        print("[nt-ingest-loop] --dry-run：未执行任何段、未写状态", file=sys.stderr)
        return EXIT_OK

    # ── 取锁 ──
    lock_path = Path(args.lock).expanduser()
    got_lock, lock_payload = acquire_lock(lock_path, args.lock_stale)
    if not got_lock:
        print(f"[nt-ingest-loop] 已有调度面在跑（锁: {lock_path}）⇒ 本轮不执行", file=sys.stderr)
        append_log(log_path, {"ts": iso(time.time()), "event": "run_skipped_locked",
                               "lock": str(lock_path)})
        return EXIT_OK

    ctx = {
        "repo": repo,
        "home": home,
        "state_path": state_path,
        "log_path": log_path,
        "timeout": args.timeout,
        "base_delay": args.base_delay,
        "factor": args.factor,
        "max_delay": args.max_delay,
    }
    started = time.time()
    try:
        outcome = run_chain(stages, ctx)
    finally:
        release_lock(lock_path, lock_payload)

    results = outcome["results"]
    unhealthy = [r for r in results if r["status"] in (STATUS_FAILED, STATUS_BACKOFF)]
    summary = {
        "ts": iso(time.time()), "event": "run_summary",
        "duration_sec": round(time.time() - started, 3),
        "stages": len(results),
        "ok": sum(1 for r in results if r["status"] == STATUS_OK),
        "failed": sum(1 for r in results if r["status"] == STATUS_FAILED),
        "backoff": sum(1 for r in results if r["status"] == STATUS_BACKOFF),
        "disabled": sum(1 for r in results if r["status"] == STATUS_DISABLED),
        "rc": outcome["rc"],
    }
    append_log(log_path, summary)
    print(
        "[nt-ingest-loop] 共 {} 段｜成功 {}｜失败 {}｜退避中 {}｜未配置 {}｜退出码 {}".format(
            summary["stages"], summary["ok"], summary["failed"],
            summary["backoff"], summary["disabled"], outcome["rc"],
        ),
        file=sys.stderr,
    )
    if unhealthy:
        for r in unhealthy:
            print(f"[nt-ingest-loop] 不健康: {r['name']}（{r['status']}）{r.get('error','')}",
                  file=sys.stderr)
    return outcome["rc"]


if __name__ == "__main__":
    raise SystemExit(main())
