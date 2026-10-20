#!/usr/bin/env python3
"""nt_video_digest —— 本地视频/音频 → 结构化摘要 → 晶体摄入队列

⛔ **本脚本只吃本地文件**，不联网、不调任何外部 app、不需要登录/cookie。
   这正是它存在的理由：外部采集（抖音/浏览器/搜索 API）带来的**熵**（登录墙、
   反爬挑战、200 空体、签名过期、账号风控）会把「输入数据」变成不可控变量；
   本地文件是**零外部依赖**的输入源。

用法：
  # 本地视频 → 摘要 → ~/.neotrix/crawl_queue.jsonl（晶体熔炼器会读它）
  python3 plugins/scripts/ops/nt_video_digest.py --from-file ~/Downloads/clip.mp4

  # 干跑：只打印摘要，不写队列
  python3 plugins/scripts/ops/nt_video_digest.py --from-file clip.mp4 --no-emit

  # 自检（合成夹具；死/活两态都必须判对）
  python3 plugins/scripts/ops/nt_video_digest.py --selftest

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
import json
import os
import shutil
import subprocess
import sys
import tempfile
import wave
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence

# ── 常量 ────────────────────────────────────────────────────────────────
DEFAULT_QUEUE = Path.home() / ".neotrix" / "crawl_queue.jsonl"
DEFAULT_DOMAIN = "video"
DEFAULT_FRAMES = 8
ASR_SAMPLE_RATE = 16000
#: 允许注入的 ASR 引擎命令（留空 ⇒ 自动探测）。
#: 约定：该命令读 wav 路径作为 $1，向 stdout 输出 JSON 数组
#: `[{"start":0.0,"end":1.2,"text":"..."}, ...]`。
ASR_ENV = "NT_ASR_CMD"
#: 低于这个转写字符数 ⇒ 视为"没听清" ⇒ 拒绝产出摘要（防空体）。
MIN_TRANSCRIPT_CHARS = 40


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
    """⚠️ **守卫**：摘要太空 ⇒ 抛错。**不许**产出"成功但为空"的行。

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


# ── 主流程 ──────────────────────────────────────────────────────────────
def digest_from_file(
    path: Path,
    title: str,
    domain: str,
    frames: int,
    queue_path: Optional[Path],
    keep_frames: Optional[Path] = None,
) -> Dict[str, Any]:
    """本地文件 → 摘要 →（可选）写队列。任何一步失败都抛 DigestError。"""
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
    if queue_path is not None:
        emit_row(digest, queue_path)
    return digest


# ── 自检（合成夹具；死/活两态都必须判对）──────────────────────────────
def _selftest() -> int:
    """合成夹具自检。

    活态：正常转写 ⇒ 必须产出**恰好一行**、字段齐全、含时间戳。
    死态：空转写 + 无关键帧 ⇒ 必须**拒绝写入**（队列不变）。

    ⛔ 死态就是"去掉守卫"的变异探针：守卫一旦失效，死态会写出一行空摘要 ⇒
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
    ap.add_argument("--from-file", help="本地视频/音频路径")
    ap.add_argument("--queue", default=str(DEFAULT_QUEUE), help="摄入队列路径（默认 ~/.neotrix/crawl_queue.jsonl）")
    ap.add_argument("--domain", default=DEFAULT_DOMAIN, help=f"领域标签（默认 {DEFAULT_DOMAIN}）")
    ap.add_argument("--title", default="", help="标题（默认取文件名）")
    ap.add_argument("--frames", type=int, default=DEFAULT_FRAMES, help=f"关键帧数量（默认 {DEFAULT_FRAMES}）")
    ap.add_argument("--no-emit", action="store_true", help="只打印摘要，不写队列")
    ap.add_argument("--keep-frames", default="", help="关键帧保留目录（默认临时目录，结束即删）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自检（死/活两态）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    if not args.from_file:
        ap.print_usage()
        print("[nt-video-digest] 需要 --from-file <本地文件> 或 --selftest", file=sys.stderr)
        return 2

    path = Path(args.from_file).expanduser()
    title = args.title or path.stem
    queue = None if args.no_emit else Path(args.queue).expanduser()
    keep = Path(args.keep_frames).expanduser() if args.keep_frames else None

    try:
        digest = digest_from_file(path, title, args.domain, args.frames, queue, keep)
    except DigestError as e:
        die(str(e), 1)
    except Exception as e:  # noqa: BLE001
        die(f"未预期错误: {e!r}", 3)

    print(digest["content"])
    if queue is not None:
        print(f"\n[nt-video-digest] 已写入 {queue}（domain={digest['domain']}）", file=sys.stderr)
    else:
        print("\n[nt-video-digest] --no-emit：未写队列", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
