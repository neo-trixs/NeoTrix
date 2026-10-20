#!/usr/bin/env python3
"""nt_video_digest —— 本地视频/音频 → 结构化摘要 → 晶体摄入队列

**本脚本只吃本地文件**，不联网、不调任何外部 app、不需要登录/cookie。
   这正是它存在的理由：外部采集（抖音/浏览器/搜索 API）带来的**熵**（登录墙、
   反爬挑战、200 空体、签名过期、账号风控）会把「输入数据」变成不可控变量；
   本地文件是**零外部依赖**的输入源。

用法：
  # 本地视频 → 摘要 → ~/.neotrix/crawl_queue.jsonl（晶体熔炼器会读它）
  python3 plugins/scripts/ops/nt_video_digest.py --from-file ~/Downloads/clip.mp4

  # 批量摄入：递归扫描目录，逐个文件入队
  python3 plugins/scripts/ops/nt_video_digest.py --from-dir ~/资料 --domain-from-path

  # 批量干跑：只列将要处理的文件与行数，不落盘
  python3 plugins/scripts/ops/nt_video_digest.py --from-dir ~/资料 --dry-run

  # 干跑：只打印摘要，不写队列
  python3 plugins/scripts/ops/nt_video_digest.py --from-file clip.mp4 --no-emit

  # 自检（合成夹具；死/活两态都必须判对）
  python3 plugins/scripts/ops/nt_video_digest.py --selftest

批量模式（--from-dir）的纪律：
  - **单个文件失败不许掀翻整批**：记失败、继续下一个，结束时打印统计
    （成功/失败/跳过）并用退出码区分（0 全成 / 2 部分失败 / 1 全灭 / 3 用法错）。
  - **不重复摄入**：按内容指纹（大小+mtime，或 sha256 前 8 位）写
    `~/.neotrix/video_digest_seen.json`（口径同 nt_feed_watch 的 feed_seen.json）。
  - **--domain-from-path**：用「相对扫描根的第一层目录名」当 domain
    （例：--from-dir ~/资料，文件 ~/资料/小凌/vid1.mp4 ⇒ domain="小凌"）。

流程（每一步失败都**显式抛错**，绝不产出"成功但为空"的结果）：
  ① ffprobe  → 媒体元信息（时长/分辨率/音轨）
  ② ffmpeg   → 16k 单声道 wav
  ③ ASR      → 带时间戳的分段转写（faster-whisper / whisper CLI / $NT_ASR_CMD）
  ④ ffmpeg   → 关键帧抽样
  ⑤ 组装摘要 → ⑥ 追加一行 {url,title,content,domain} 到 crawl_queue.jsonl

与晶体摄入的衔接：
  `nt-crystal-smelter` 读 `~/.neotrix/crawl_queue.jsonl`（行格式
  `{url,title,content,domain}`）→ 熔炼进晶体 → `nt-train-export --search` 可检索。
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import wave
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Sequence, Set

# ── 常量 ────────────────────────────────────────────────────────────────
DEFAULT_QUEUE = Path.home() / ".neotrix" / "crawl_queue.jsonl"
DEFAULT_DOMAIN = "video"
DEFAULT_FRAMES = 8
ASR_SAMPLE_RATE = 16000
#: 批量摄入时视为「媒体文件」的扩展名（小写比较）。
MEDIA_EXTS = {".mp4", ".mov", ".mkv", ".webm", ".m4v",
              ".mp3", ".wav", ".m4a", ".aac", ".flac", ".ogg"}
#: 已摄入指纹文件（与 nt_feed_watch 的 feed_seen.json 同一口径：~/.neotrix/<名>_seen.json）。
DEFAULT_SEEN = Path.home() / ".neotrix" / "video_digest_seen.json"
#: seen 文件里最多保留多少条指纹（防无限长）。
SEEN_CAP = 5000

#: 允许注入的 ASR 引擎命令（留空 ⇒ 自动探测）。
#: 约定：该命令读 wav 路径作为 $1，向 stdout 输出 JSON 数组
#: `[{"start":0.0,"end":1.2,"text":"..."}, ...]`。
ASR_ENV = "NT_ASR_CMD"
#: 低于这个转写字符数 ⇒ 视为"没听清" ⇒ 拒绝产出摘要（防空体）。
MIN_TRANSCRIPT_CHARS = 40

#: 退出码口径（与 nt-crystal-crawl 对齐，另把「用法错」独立出来）。
EXIT_OK = 0            # 全成
EXIT_ALL_FAILED = 1    # 全灭（一个都没成功）
EXIT_PARTIAL = 2       # 部分失败
EXIT_USAGE = 3         # 用法错


class DigestError(RuntimeError):
    """管道任一步失败 ⇒ 抛它。**不允许**降级成"空摘要成功"。"""


def die(msg: str, code: int = 1) -> "NoReturn":  # type: ignore[valid-type]
    print(f"[nt-video-digest] ERROR: {msg}", file=sys.stderr)
    raise SystemExit(code)


# ── ① 媒体元信息 ────────────────────────────────────────────────────────
def probe_media(path: Path) -> Dict[str, Any]:
    """ffprobe → 元信息。失败即抛错。"""
    if not shutil.which("ffprobe"):
        raise DigestError("找不到 ffprobe（brew install ffmpeg）")
    cmd = [
        "ffprobe", "-v", "error",
        "-show_format", "-show_streams",
        "-print_format", "json", str(path),
    ]
    out = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if out.returncode != 0:
        raise DigestError(f"ffprobe 失败 rc={out.returncode}: {out.stderr.strip()[:400]}")
    try:
        data = json.loads(out.stdout)
    except json.JSONDecodeError as e:
        raise DigestError(f"ffprobe 输出不是 JSON: {e}") from e

    fmt = data.get("format") or {}
    streams = data.get("streams") or []
    video = next((s for s in streams if s.get("codec_type") == "video"), None)
    audio = next((s for s in streams if s.get("codec_type") == "audio"), None)
    duration = float(fmt.get("duration") or 0.0)
    if duration <= 0 and video and video.get("duration"):
        duration = float(video["duration"])

    meta: Dict[str, Any] = {
        "duration_sec": round(duration, 3),
        "has_video": video is not None,
        "has_audio": audio is not None,
        "width": int(video.get("width", 0)) if video else 0,
        "height": int(video.get("height", 0)) if video else 0,
        "size_bytes": int(fmt.get("size") or 0),
        "format_name": fmt.get("format_name") or "",
    }
    if not meta["has_audio"]:
        raise DigestError("该文件没有音轨 —— 无法转写（若是纯视频，请另配字幕）")
    return meta


# ── ② 抽音轨 ────────────────────────────────────────────────────────────
def extract_audio(path: Path, out_wav: Path) -> Path:
    """ffmpeg → 16k 单声道 wav。失败即抛错。"""
    if not shutil.which("ffmpeg"):
        raise DigestError("找不到 ffmpeg（brew install ffmpeg）")
    cmd = [
        "ffmpeg", "-nostdin", "-y", "-v", "error",
        "-i", str(path), "-vn",
        "-ac", "1", "-ar", str(ASR_SAMPLE_RATE),
        "-c:a", "pcm_s16le", str(out_wav),
    ]
    out = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if out.returncode != 0:
        raise DigestError(f"ffmpeg 抽音轨失败 rc={out.returncode}: {out.stderr.strip()[:400]}")
    if not out_wav.exists() or out_wav.stat().st_size == 0:
        raise DigestError("ffmpeg 抽音轨后文件为空 —— 拒绝产出空摘要")
    return out_wav


# ── ③ ASR ───────────────────────────────────────────────────────────────
def _segments_from_text(raw: str) -> List[Dict[str, Any]]:
    """把 ASR 输出规范成 `[{"start","end","text"}]`。失败即抛错。"""
    raw = raw.strip()
    if not raw:
        raise DigestError("ASR 输出为空")
    data: Any = None
    try:
        data = json.loads(raw)
    except json.JSONDecodeError:
        # whisper CLI 的 JSON 文件形态：{"segments":[{"start","end","text"}]}
        try:
            with open(raw, encoding="utf-8") as fh:
                data = json.load(fh)
        except (OSError, json.JSONDecodeError) as e:
            raise DigestError(f"ASR 输出既不是 JSON 也不是可读文件: {e}") from e
    if isinstance(data, dict):
        data = data.get("segments") or data.get("transcription") or []
    if not isinstance(data, list):
        raise DigestError(f"ASR 输出结构不认识: {type(data).__name__}")
    out: List[Dict[str, Any]] = []
    for seg in data:
        if not isinstance(seg, dict):
            continue
        text = str(seg.get("text", "")).strip()
        if not text:
            continue
        out.append({
            "start": float(seg.get("start", 0.0) or 0.0),
            "end": float(seg.get("end", seg.get("start", 0.0)) or 0.0),
            "text": text,
        })
    if not out:
        raise DigestError("ASR 没吐出任何分段 —— 拒绝产出空摘要")
    return out


def run_asr(wav: Path) -> List[Dict[str, Any]]:
    """跑 ASR。引擎优先级：$NT_ASR_CMD → whisper CLI → faster_whisper 模块。"""
    # (a) 显式注入
    cmd_env = os.environ.get(ASR_ENV, "").strip()
    if cmd_env:
        out = subprocess.run(
            f"{cmd_env} {json.dumps(str(wav))}",
            shell=True, capture_output=True, text=True, check=False,
        )
        if out.returncode != 0:
            raise DigestError(f"{ASR_ENV} 失败 rc={out.returncode}: {out.stderr.strip()[:400]}")
        return _segments_from_text(out.stdout)

    # (b) openai-whisper CLI
    if shutil.which("whisper"):
        with tempfile.TemporaryDirectory() as td:
            cmd = ["whisper", str(wav), "--output_format", "json", "--output_dir", td]
            out = subprocess.run(cmd, capture_output=True, text=True, check=False)
            if out.returncode != 0:
                raise DigestError(f"whisper CLI 失败 rc={out.returncode}: {out.stderr.strip()[:400]}")
            files = list(Path(td).glob("*.json"))
            if not files:
                raise DigestError("whisper CLI 没产出 json")
            return _segments_from_text(files[0].read_text(encoding="utf-8"))

    # (c) faster_whisper 模块（无 CLI ⇒ 用一次性 python 片段调用）
    runner = (
        "import json,sys\n"
        "from faster_whisper import WhisperModel\n"
        "m=WhisperModel('small', device='auto', compute_type='auto')\n"
        "segs,_=m.transcribe(sys.argv[1], language=None, vad_filter=True)\n"
        "print(json.dumps([{'start':s.start,'end':s.end,'text':s.text} for s in segs]))\n"
    )
    probe = subprocess.run(
        [sys.executable, "-c", "import faster_whisper"], capture_output=True, check=False,
    )
    if probe.returncode == 0:
        out = subprocess.run(
            [sys.executable, "-c", runner, str(wav)],
            capture_output=True, text=True, check=False,
        )
        if out.returncode != 0:
            raise DigestError(
                f"faster_whisper 失败 rc={out.returncode}: {out.stderr.strip()[:400]}"
            )
        return _segments_from_text(out.stdout)

    raise DigestError(
        "找不到可用的 ASR 引擎。任选其一：\n"
        f"  1) pip install faster-whisper\n"
        f"  2) 安装 whisper CLI（openai-whisper）\n"
        f"  3) 自备引擎并用 {ASR_ENV}='<命令>' 指定"
        "（读 wav 路径作为 $1，stdout 输出 JSON 数组）"
    )


# ── ④ 关键帧 ────────────────────────────────────────────────────────────
def extract_keyframes(path: Path, out_dir: Path, count: int) -> List[Dict[str, Any]]:
    """ffmpeg 均匀抽 N 帧。失败**不算致命**（视频解析可能失败），但会如实记录。"""
    if not shutil.which("ffmpeg"):
        return []
    if count <= 0:
        return []
    meta = probe_media(path)
    duration = float(meta.get("duration_sec") or 0.0)
    if duration <= 0:
        return []
    out_dir.mkdir(parents=True, exist_ok=True)
    step = duration / float(count)
    manifest: List[Dict[str, Any]] = []
    for i in range(count):
        ts = min(step * (i + 0.5), max(duration - 0.05, 0.0))
        dest = out_dir / f"frame_{i + 1:03d}.png"
        cmd = [
            "ffmpeg", "-nostdin", "-y", "-v", "error",
            "-ss", f"{ts:.3f}", "-i", str(path),
            "-frames:v", "1", str(dest),
        ]
        out = subprocess.run(cmd, capture_output=True, text=True, check=False)
        if out.returncode == 0 and dest.exists() and dest.stat().st_size > 0:
            manifest.append({"index": i + 1, "timestamp": round(ts, 3), "file": dest.name})
    return manifest


# ── ⑤ 摘要组装 ──────────────────────────────────────────────────────────
def fmt_ts(seconds: float) -> str:
    seconds = max(0.0, float(seconds))
    h = int(seconds // 3600)
    m = int((seconds % 3600) // 60)
    s = seconds % 60
    return f"{h:02d}:{m:02d}:{s:06.3f}"


def build_digest(
    title: str,
    meta: Dict[str, Any],
    segments: Sequence[Dict[str, Any]],
    frames: Sequence[Dict[str, Any]],
    source: str,
) -> Dict[str, Any]:
    """把转写 + 关键帧清单组装成摘要文本（**纯函数**，可单测）。"""
    lines: List[str] = [f"[视频摘要] {title}"]
    lines.append(
        "时长: {:.1f}s | 分辨率: {}x{} | 大小: {:.1f}MB | 关键帧: {}".format(
            float(meta.get("duration_sec") or 0.0),
            int(meta.get("width") or 0),
            int(meta.get("height") or 0),
            float(meta.get("size_bytes") or 0) / (1024 * 1024),
            len(frames),
        )
    )
    lines.append(f"来源: {source}")
    lines.append("")
    lines.append("=== 转写（带时间戳）===")
    for seg in segments:
        lines.append(
            "[{} → {}] {}".format(
                fmt_ts(seg.get("start", 0.0)), fmt_ts(seg.get("end", 0.0)), seg.get("text", "")
            )
        )
    if frames:
        lines.append("")
        lines.append("=== 关键帧清单 ===")
        for fr in frames:
            lines.append(
                "frame_{:03d}.png  t={:.2f}s".format(int(fr["index"]), float(fr["timestamp"]))
            )
    return {
        "title": title,
        "content": "\n".join(lines),
        "domain": DEFAULT_DOMAIN,
        "url": source,
        "meta": meta,
        "segments": len(segments),
        "frames": len(frames),
    }


def validate_digest(digest: Dict[str, Any]) -> None:
    """**守卫**：摘要太空 ⇒ 抛错。**不许**产出"成功但为空"的行。

    变异证据：把本函数去掉 ⇒ 空摘要会被写进队列 ⇒
    晶体摄入时得到一条空记忆 ⇒ **失败静默变成假数据**（与抖音"200 空体"同型病）。
    """
    content = (digest.get("content") or "").strip()
    if not content:
        raise DigestError("摘要为空 —— 拒绝写入队列")
    if digest.get("segments", 0) == 0 and digest.get("frames", 0) == 0:
        raise DigestError("摘要既无转写也无关键帧 —— 拒绝写入队列")


# ── ⑥ 写队列 ───────────────────────────────────────────────────────────
def emit_row(digest: Dict[str, Any], queue_path: Path) -> Dict[str, Any]:
    """追加一行 `{url,title,content,domain}` 到 crawl_queue.jsonl。"""
    validate_digest(digest)
    row = {
        "url": digest.get("url") or "",
        "title": digest.get("title") or "",
        "content": digest.get("content") or "",
        "domain": digest.get("domain") or DEFAULT_DOMAIN,
    }
    queue_path.parent.mkdir(parents=True, exist_ok=True)
    with queue_path.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(row, ensure_ascii=False) + "\n")
    return row


# ── 批量摄入：指纹去重 + 目录扫描 ──────────────────────────────────────
def fingerprint(path: Path, mode: str = "mtime") -> str:
    """内容指纹：用于「同一个文件不重复摄入」。

    - mode="mtime"：文件大小 + mtime 纳秒（快；文件被改过 ⇒ 指纹变）
    - mode="sha256"：全文件 sha256 的前 8 位（慢；内容变 ⇒ 指纹变）

    读不到文件属性 ⇒ 抛 DigestError（不返回"看起来像空"的假指纹）。
    """
    try:
        st = path.stat()
    except OSError as e:
        raise DigestError(f"读不到文件属性: {e}") from e
    if mode == "sha256":
        digest = hashlib.sha256()
        try:
            with path.open("rb") as fh:
                for chunk in iter(lambda: fh.read(1 << 20), b""):
                    digest.update(chunk)
        except OSError as e:
            raise DigestError(f"读文件失败: {e}") from e
        return "sha256:" + digest.hexdigest()[:8]
    if mode != "mtime":
        raise DigestError(f"未知的指纹模式: {mode}")
    return f"size:{st.st_size}:mtime:{st.st_mtime_ns}"


def load_seen(path: Path) -> Set[str]:
    """读已见指纹集合。

    文件不存在 ⇒ 空集；文件坏/结构不认识 ⇒ 空集 **并在 stderr 告警**
    （不静默吞错：那会让"已摄入过"的历史悄悄消失 ⇒ 重复摄入）。
    """
    if not path.exists():
        return set()
    try:
        raw = path.read_text(encoding="utf-8")
    except OSError as e:
        print(f"[nt-video-digest] WARN 读 seen 文件失败（按空集处理）: {path} ({e})", file=sys.stderr)
        return set()
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as e:
        print(f"[nt-video-digest] WARN seen 文件不是 JSON（按空集处理）: {path} ({e})", file=sys.stderr)
        return set()
    if not isinstance(data, dict) or not isinstance(data.get("seen"), list):
        print(f"[nt-video-digest] WARN seen 文件结构不认识（按空集处理）: {path}", file=sys.stderr)
        return set()
    return {str(x) for x in data["seen"]}


def save_seen(path: Path, seen: Set[str]) -> None:
    """写已见指纹集合（只留最近 SEEN_CAP 条）。"""
    items = list(seen)[-SEEN_CAP:]
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "seen": items,
        "updated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }
    path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")


def scan_media(root: Path) -> List[Path]:
    """递归扫描目录下的媒体文件（排序稳定 ⇒ 批量处理可复现）。

    跳过：非媒体扩展名、隐藏文件/隐藏目录（名字以 "." 开头）、非普通文件。
    """
    if not root.exists():
        raise DigestError(f"目录不存在: {root}")
    if not root.is_dir():
        raise DigestError(f"不是目录: {root}")
    out: List[Path] = []
    for path in sorted(root.rglob("*")):
        if path.suffix.lower() not in MEDIA_EXTS:
            continue
        try:
            rel = path.relative_to(root)
        except ValueError:
            continue
        if any(part.startswith(".") for part in rel.parts):
            continue
        if not path.is_file():
            continue
        out.append(path)
    return out


def domain_from_relative(path: Path, root: Path, fallback: str) -> str:
    """用「相对扫描根的第一层目录名」当 domain。

    例：--from-dir ~/资料，文件 ~/资料/小凌/vid1.mp4 ⇒ domain="小凌"。
    文件直接位于根目录（没有子目录名）⇒ 回退到 fallback（--domain 的值）。
    """
    try:
        rel = path.resolve().relative_to(root.resolve())
    except (ValueError, OSError):
        return fallback
    parts = rel.parts[:-1]          # 去掉文件名本身
    if not parts:
        return fallback
    return parts[0]


def run_batch(
    files: Sequence[Path],
    root: Path,
    *,
    domain: str,
    domain_from_path: bool,
    title: str,
    title_from_path: bool,
    frames: int,
    queue_path: Optional[Path],
    seen: Set[str],
    seen_path: Optional[Path],
    dry_run: bool,
    fingerprint_mode: str = "mtime",
    processor: Optional[Callable[[Path, str, str], Dict[str, Any]]] = None,
) -> Dict[str, int]:
    """批量摄入：逐个文件处理，**单个失败不掀翻整批**。

    标题规则：--title-from-path ⇒ 文件名（去扩展名）；否则 --title 非空 ⇒ 固定标题；
    两者都没给 ⇒ 文件名（与单文件模式的默认一致）。
    领域规则：--domain-from-path ⇒ 相对目录名；否则 --domain。

    `processor` 可注入（自检用假处理器 ⇒ 不需要 ffmpeg/ASR 就能验证批处理纪律）。
    """
    stats = {"total": len(files), "ok": 0, "failed": 0, "skipped": 0, "emitted": 0, "planned": 0}

    def default_proc(path: Path, t: str, d: str) -> Dict[str, Any]:
        return build_digest_from_file(path, t, d, frames, None)

    proc = processor or default_proc

    for path in files:
        # ① 指纹去重（已入队 ⇒ 跳过）
        try:
            fp = fingerprint(path, fingerprint_mode)
        except DigestError as e:
            stats["failed"] += 1
            print(f"[nt-video-digest] FAIL {path}: {e}", file=sys.stderr)
            continue
        if fp in seen:
            stats["skipped"] += 1
            print(f"[nt-video-digest] SKIP {path}（已摄入过，指纹 {fp}）", file=sys.stderr)
            continue

        # ② 标题 / 领域
        if title_from_path or not title:
            item_title = path.stem
        else:
            item_title = title
        item_domain = domain_from_relative(path, root, domain) if domain_from_path else domain

        # ③ 干跑：只报计划，不落盘
        if dry_run:
            stats["planned"] += 1
            print(f"[nt-video-digest] DRY {path} → 标题={item_title} 领域={item_domain}")
            continue

        # ④ 真处理（失败只记这一条，继续下一个）
        try:
            digest = proc(path, item_title, item_domain)
            validate_digest(digest)
            if queue_path is not None:
                emit_row(digest, queue_path)
        except DigestError as e:
            stats["failed"] += 1
            print(f"[nt-video-digest] FAIL {path}: {e}", file=sys.stderr)
            continue
        except Exception as e:  # noqa: BLE001
            stats["failed"] += 1
            print(f"[nt-video-digest] FAIL {path}: 未预期错误 {e!r}", file=sys.stderr)
            continue

        seen.add(fp)
        stats["ok"] += 1
        stats["emitted"] += 1

    # ⑤ 落 seen（干跑时绝不写）
    if seen_path is not None and not dry_run:
        save_seen(seen_path, seen)
    return stats


def batch_exit_code(stats: Dict[str, int]) -> int:
    """批量统计 ⇒ 退出码：0 全成 / 2 部分失败 / 1 全灭。"""
    if stats.get("failed", 0) == 0:
        return EXIT_OK
    if stats.get("ok", 0) == 0:
        return EXIT_ALL_FAILED
    return EXIT_PARTIAL


# ── 主流程 ──────────────────────────────────────────────────────────────
def build_digest_from_file(
    path: Path,
    title: str,
    domain: str,
    frames: int,
    keep_frames: Optional[Path] = None,
) -> Dict[str, Any]:
    """本地文件 → 摘要（**不写队列**）。任何一步失败都抛 DigestError。"""
    if not path.exists():
        raise DigestError(f"文件不存在: {path}")
    if path.stat().st_size == 0:
        raise DigestError(f"文件为空: {path}")

    source = path.resolve().as_uri()
    with tempfile.TemporaryDirectory() as td:
        td_path = Path(td)
        meta = probe_media(path)
        wav = extract_audio(path, td_path / "audio.wav")
        segments = run_asr(wav)
        frame_dir = keep_frames if keep_frames else td_path / "frames"
        frame_manifest = extract_keyframes(path, frame_dir, frames)

    digest = build_digest(title, meta, segments, frame_manifest, source)
    digest["domain"] = domain or DEFAULT_DOMAIN
    validate_digest(digest)
    return digest


def digest_from_file(
    path: Path,
    title: str,
    domain: str,
    frames: int,
    queue_path: Optional[Path],
    keep_frames: Optional[Path] = None,
) -> Dict[str, Any]:
    """本地文件 → 摘要 →（可选）写队列。任何一步失败都抛 DigestError。"""
    digest = build_digest_from_file(path, title, domain, frames, keep_frames)
    if queue_path is not None:
        emit_row(digest, queue_path)
    return digest


# ── 自检（合成夹具；死/活两态都必须判对）──────────────────────────────
def _read_lines(path: Path) -> List[str]:
    """读队列文件的非空行（文件不存在 ⇒ 空列表）。"""
    if not path.exists():
        return []
    return [l for l in path.read_text(encoding="utf-8").splitlines() if l.strip()]


def _fake_processor(fail_names: Set[str]) -> Callable[[Path, str, str], Dict[str, Any]]:
    """自检用的假处理器：好文件产出合法摘要，指定文件名的文件抛错。

    用它就能在**没有 ffmpeg/ASR**的环境里验证批处理纪律
    （单条失败不掀翻整批、去重幂等、干跑不落盘）。
    """
    meta = {"duration_sec": 3.0, "has_video": True, "has_audio": True,
            "width": 16, "height": 16, "size_bytes": 10, "format_name": "mp4"}

    def proc(path: Path, title: str, domain: str) -> Dict[str, Any]:
        if path.name in fail_names:
            raise DigestError(f"合成失败（自检夹具）: {path.name}")
        segs = [{"start": 0.0, "end": 1.0, "text": "自检转写正文，足够长以通过空摘要守卫。"}]
        digest = build_digest(title, meta, segs, [], path.as_uri())
        digest["domain"] = domain
        return digest

    return proc


def _selftest() -> int:
    """合成夹具自检。

    活态：正常转写 ⇒ 必须产出**恰好一行**、字段齐全、含时间戳。
    死态：空转写 + 无关键帧 ⇒ 必须**拒绝写入**（队列不变）。
    批量：好/坏文件混在一目录 ⇒ 坏的不掀翻整批、好文件仍入队；
          重复文件被跳过（幂等）；干跑不落盘。

    死态就是"去掉守卫"的变异探针：守卫一旦失效，死态会写出一行空摘要 ⇒
    本自检变红 ⇒ 判据本身是有效的（不是"结构上不可能失败"）。
    """
    results: List[tuple] = []
    tmp = Path(tempfile.mkdtemp(prefix="ntvd-selftest-"))

    # ── 活态 ──
    try:
        meta = {"duration_sec": 12.5, "has_video": True, "has_audio": True,
                "width": 720, "height": 1280, "size_bytes": 1024 * 1024, "format_name": "mov"}
        segs = [
            {"start": 0.0, "end": 2.5, "text": "小凌的意识系统分为十个部分。"},
            {"start": 2.5, "end": 5.0, "text": "激活得分等于六项因子之和。"},
        ]
        frames = [{"index": 1, "timestamp": 1.0, "file": "frame_001.png"}]
        digest = build_digest("自检样本", meta, segs, frames, "file:///tmp/sample.mp4")
        digest["domain"] = "video"
        queue = tmp / "live.jsonl"
        row = emit_row(digest, queue)
        lines = [l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()]
        problems: List[str] = []
        if len(lines) != 1:
            problems.append(f"期望恰好 1 行，实际 {len(lines)} 行")
        parsed = json.loads(lines[0]) if lines else {}
        for key in ("url", "title", "content", "domain"):
            if key not in parsed:
                problems.append(f"缺字段 {key}")
        if "00:00:02.500" not in parsed.get("content", ""):
            problems.append("content 缺时间戳")
        if "激活得分" not in parsed.get("content", ""):
            problems.append("content 缺转写正文")
        if row.get("domain") != "video":
            problems.append("domain 不对")
        results.append(("活态：产出恰好一行且字段齐全", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("活态：产出恰好一行且字段齐全", False, f"异常 {e!r}"))

    # ── 死态（守卫探针）──
    try:
        meta = {"duration_sec": 1.0, "has_video": False, "has_audio": True,
                "width": 0, "height": 0, "size_bytes": 10, "format_name": "wav"}
        digest = build_digest("空样本", meta, [], [], "file:///tmp/empty.mp4")
        digest["domain"] = "video"
        queue = tmp / "dead.jsonl"
        queue.write_text("", encoding="utf-8")
        rejected = False
        try:
            emit_row(digest, queue)
        except DigestError:
            rejected = True
        after = [l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()]
        problems = []
        if not rejected:
            problems.append("空摘要居然被写进了队列（守卫失效）")
        if after:
            problems.append(f"队列被污染: {after}")
        # 单独钉住「内容为空但有分段」这一支（只靠上一条会被"既无转写也无关键帧"
        # 那支顺带挡住 ⇒ 去掉内容检查也测不出来 ⇒ 判据会假绿）。
        rejected2 = False
        try:
            emit_row({"url": "file:///x.mp4", "title": "t", "content": "   ",
                      "domain": "video", "segments": 1, "frames": 0}, queue)
        except DigestError:
            rejected2 = True
        after2 = [l for l in queue.read_text(encoding="utf-8").splitlines() if l.strip()]
        if not rejected2:
            problems.append("内容为空却没被拒（空内容守卫失效）")
        if after2:
            problems.append(f"队列被污染: {after2}")
        results.append(("死态：空摘要必须被拒绝且不污染队列", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：空摘要必须被拒绝且不污染队列", False, f"异常 {e!r}"))

    # ── 纯逻辑：时间格式化 / 无关键帧时的摘要形态 ──
    try:
        problems = []
        if fmt_ts(0.0) != "00:00:00.000":
            problems.append(f"fmt_ts(0)={fmt_ts(0.0)}")
        if fmt_ts(3661.5) != "01:01:01.500":
            problems.append(f"fmt_ts(3661.5)={fmt_ts(3661.5)}")
        meta = {"duration_sec": 3.0, "has_video": True, "has_audio": True,
                "width": 1, "height": 1, "size_bytes": 1, "format_name": "mp4"}
        d2 = build_digest("无帧样本", meta, [{"start": 0.0, "end": 1.0, "text": "甲"}], [], "file:///x.mp4")
        if "关键帧清单" in d2["content"]:
            problems.append("无关键帧时不该出现关键帧清单段")
        results.append(("纯逻辑：时间格式化与无帧摘要形态", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：时间格式化与无帧摘要形态", False, f"异常 {e!r}"))

    # ── 批量：目录里混了好文件与坏文件 ⇒ 坏的不掀翻整批、好文件仍然入队 ──
    batch_dir = tmp / "batch"
    (batch_dir / "小凌").mkdir(parents=True, exist_ok=True)
    (batch_dir / "小凌" / "vid1.mp4").write_bytes(b"good-1")
    (batch_dir / "vid2.wav").write_bytes(b"good-2")
    (batch_dir / "坏文件.mp4").write_bytes(b"bad")
    (batch_dir / "笔记.txt").write_text("不是媒体", encoding="utf-8")
    (batch_dir / ".hidden").mkdir(exist_ok=True)
    (batch_dir / ".hidden" / "vid3.mp4").write_bytes(b"hidden")
    try:
        problems = []
        found = scan_media(batch_dir)
        if len(found) != 3:
            problems.append(f"应扫到 3 个媒体文件，实际 {len(found)}")
        if any(p.suffix == ".txt" for p in found):
            problems.append("非媒体文件被扫进来了")
        if any(".hidden" in p.parts for p in found):
            problems.append("隐藏目录里的文件被扫进来了")
        queue = tmp / "batch.jsonl"
        seen_path = tmp / "batch_seen.json"
        seen: Set[str] = set()
        st = run_batch(
            found, batch_dir,
            domain="video", domain_from_path=True, title="", title_from_path=True,
            frames=1, queue_path=queue, seen=seen, seen_path=seen_path, dry_run=False,
            processor=_fake_processor({"坏文件.mp4"}),
        )
        lines = _read_lines(queue)
        if st["failed"] != 1:
            problems.append(f"应记 1 个失败，实际 {st['failed']}")
        if st["ok"] != 2:
            problems.append(f"应记 2 个成功，实际 {st['ok']}")
        if len(lines) != 2:
            problems.append(f"队列应有 2 行（好文件仍入队），实际 {len(lines)}")
        domains = {json.loads(l).get("domain") for l in lines}
        if "小凌" not in domains:
            problems.append(f"--domain-from-path 没生效，domains={domains}")
        if "坏文件.mp4" in " ".join(lines):
            problems.append("失败的文件居然被写进了队列")
        results.append(("批量：坏文件不掀翻整批，好文件仍入队", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("批量：坏文件不掀翻整批，好文件仍入队", False, f"异常 {e!r}"))

    # ── 批量：重复文件被跳过（幂等）──
    # 注意语义：**入过队**的才跳过；上一轮**失败**的文件没入队 ⇒ 下一轮还要再试
    # （失败文件若被"记成已见"⇒ 永远补不进来，比重复摄入更坏）。
    try:
        problems = []
        seen2 = load_seen(seen_path)
        before = _read_lines(queue)
        st2 = run_batch(
            found, batch_dir,
            domain="video", domain_from_path=True, title="", title_from_path=True,
            frames=1, queue_path=queue, seen=seen2, seen_path=seen_path, dry_run=False,
            processor=_fake_processor({"坏文件.mp4"}),
        )
        after = _read_lines(queue)
        if st2["skipped"] != 2:
            problems.append(f"第二遍应跳过 2 个已入队的，实际 skipped={st2['skipped']}")
        if st2["failed"] != 1:
            problems.append(f"第二遍坏文件应再失败 1 次，实际 failed={st2['failed']}")
        if st2["emitted"] != 0:
            problems.append(f"第二遍不该再入队，实际 emitted={st2['emitted']}")
        if len(after) != len(before):
            problems.append(f"第二遍又写了行（去重失效）：{len(before)} → {len(after)}")
        results.append(("批量：重复文件被跳过（幂等）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("批量：重复文件被跳过（幂等）", False, f"异常 {e!r}"))

    # ── 批量：干跑不落盘（不写队列、不改 seen）──
    try:
        problems = []
        dry_queue = tmp / "dry.jsonl"
        dry_seen = tmp / "dry_seen.json"
        st3 = run_batch(
            found, batch_dir,
            domain="video", domain_from_path=False, title="", title_from_path=True,
            frames=1, queue_path=dry_queue, seen=set(), seen_path=dry_seen, dry_run=True,
            processor=_fake_processor(set()),
        )
        if dry_queue.exists():
            problems.append("干跑却写了队列文件")
        if dry_seen.exists():
            problems.append("干跑却写了 seen 文件")
        if st3["emitted"] != 0:
            problems.append(f"干跑却报告入队 emitted={st3['emitted']}")
        if st3["planned"] != 3:
            problems.append(f"干跑应计划 3 个，实际 {st3['planned']}")
        results.append(("批量：干跑不落盘（不写队列/不改 seen）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("批量：干跑不落盘（不写队列/不改 seen）", False, f"异常 {e!r}"))

    # ── 纯逻辑：指纹稳定 / 文件变了指纹就变 / domain 相对路径规则 ──
    try:
        problems = []
        fp_file = tmp / "fp.mp4"
        fp_file.write_bytes(b"abc")
        f1 = fingerprint(fp_file)
        f2 = fingerprint(fp_file)
        if f1 != f2:
            problems.append("同一文件两次指纹不同")
        os.utime(fp_file, (0, 0))
        if fingerprint(fp_file) == f1:
            problems.append("mtime 变了指纹却没变")
        if domain_from_relative(batch_dir / "小凌" / "vid1.mp4", batch_dir, "video") != "小凌":
            problems.append("相对目录名取 domain 不对")
        if domain_from_relative(batch_dir / "vid2.wav", batch_dir, "video") != "video":
            problems.append("根目录下的文件应回退到 --domain")
        results.append(("纯逻辑：指纹稳定性与相对路径 domain 规则", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：指纹稳定性与相对路径 domain 规则", False, f"异常 {e!r}"))

    print("=== nt_video_digest --selftest ===")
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
        description="本地视频/音频 → 结构化摘要 → 晶体摄入队列（不联网、不依赖外部 app）",
    )
    ap.add_argument("--from-file", help="本地视频/音频路径（单文件模式）")
    ap.add_argument("--from-dir", help="目录（递归批量摄入模式）")
    ap.add_argument("--queue", default=str(DEFAULT_QUEUE), help="摄入队列路径（默认 ~/.neotrix/crawl_queue.jsonl）")
    ap.add_argument("--domain", default=DEFAULT_DOMAIN, help=f"领域标签（默认 {DEFAULT_DOMAIN}）")
    ap.add_argument("--domain-from-path", action="store_true",
                    help="用相对扫描根的第一层目录名当 domain（例：~/资料/小凌/vid1.mp4 ⇒ 小凌）")
    ap.add_argument("--title", default="", help="标题（默认取文件名）")
    ap.add_argument("--title-from-path", action="store_true", help="用文件名（去扩展名）当标题")
    ap.add_argument("--frames", type=int, default=DEFAULT_FRAMES, help=f"关键帧数量（默认 {DEFAULT_FRAMES}）")
    ap.add_argument("--no-emit", action="store_true", help="只打印摘要，不写队列")
    ap.add_argument("--dry-run", action="store_true", help="批量干跑：只列将要处理的文件与行数，不落盘")
    ap.add_argument("--seen", default=str(DEFAULT_SEEN),
                    help="已摄入指纹文件（默认 ~/.neotrix/video_digest_seen.json）")
    ap.add_argument("--fingerprint", choices=("mtime", "sha256"), default="mtime",
                    help="指纹模式：mtime=大小+mtime（快）/ sha256=内容摘要前 8 位（慢）")
    ap.add_argument("--force", action="store_true", help="忽略已见指纹，强制重新摄入")
    ap.add_argument("--keep-frames", default="", help="关键帧保留目录（默认临时目录，结束即删）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检（死/活两态）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    if bool(args.from_file) == bool(args.from_dir):
        ap.print_usage()
        print("[nt-video-digest] 需要且只需要 --from-file 或 --from-dir 之一（或 --selftest）", file=sys.stderr)
        return EXIT_USAGE

    seen_path = Path(args.seen).expanduser()
    seen: Set[str] = set() if args.force else load_seen(seen_path)
    keep = Path(args.keep_frames).expanduser() if args.keep_frames else None

    # ── 批量模式 ──
    if args.from_dir:
        root = Path(args.from_dir).expanduser()
        try:
            files = scan_media(root)
        except DigestError as e:
            die(str(e), EXIT_ALL_FAILED)
        if not files:
            print(f"[nt-video-digest] 目录里没有媒体文件: {root}", file=sys.stderr)
            return EXIT_ALL_FAILED
        queue = None if (args.no_emit or args.dry_run) else Path(args.queue).expanduser()
        stats = run_batch(
            files, root,
            domain=args.domain, domain_from_path=args.domain_from_path,
            title=args.title, title_from_path=args.title_from_path,
            frames=args.frames, queue_path=queue, seen=seen, seen_path=seen_path,
            dry_run=args.dry_run, fingerprint_mode=args.fingerprint,
        )
        print(
            "[nt-video-digest] 共 {} 个文件｜成功 {}｜失败 {}｜跳过 {}｜入队 {}".format(
                stats["total"], stats["ok"], stats["failed"], stats["skipped"], stats["emitted"],
            ),
            file=sys.stderr,
        )
        if args.dry_run:
            print("[nt-video-digest] --dry-run：未写队列、未改 seen 文件", file=sys.stderr)
        elif queue is not None:
            print(f"[nt-video-digest] 已写入 {queue}", file=sys.stderr)
        return batch_exit_code(stats)

    # ── 单文件模式 ──
    path = Path(args.from_file).expanduser()
    title = args.title or path.stem
    queue = None if args.no_emit else Path(args.queue).expanduser()

    fp = ""
    if not args.force:
        try:
            fp = fingerprint(path, args.fingerprint)
        except DigestError as e:
            die(str(e), EXIT_ALL_FAILED)
        if fp in seen:
            print(f"[nt-video-digest] SKIP {path}（已摄入过，指纹 {fp}；要重来加 --force）", file=sys.stderr)
            return EXIT_OK

    try:
        digest = digest_from_file(path, title, args.domain, args.frames, queue, keep)
    except DigestError as e:
        die(str(e), EXIT_ALL_FAILED)
    except Exception as e:  # noqa: BLE001
        die(f"未预期错误: {e!r}", EXIT_ALL_FAILED)

    print(digest["content"])
    if queue is not None:
        if not fp:
            try:
                fp = fingerprint(path, args.fingerprint)
            except DigestError:
                fp = ""
        if fp:
            seen.add(fp)
            save_seen(seen_path, seen)
        print(f"\n[nt-video-digest] 已写入 {queue}（domain={digest['domain']}）", file=sys.stderr)
    else:
        print("\n[nt-video-digest] --no-emit：未写队列", file=sys.stderr)
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
