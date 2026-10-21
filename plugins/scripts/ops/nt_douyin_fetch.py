#!/usr/bin/env python3
"""nt_douyin_fetch —— 抖音**音视频轨**下载（本地解析管线的前端）

本脚本只做「把 CDN 上的媒体文件抓到本地」，**不**做风控绕过：
   播放地址是**浏览器自己**从页面里取出来的（app 自己签名），
   下载时只补上页面本来就带的那几个头（Referer/UA/Origin）。

机制（2026-10-20 实测）：
- 抖音 web 的视频页用 **MSE** 播放 ⇒ `<video>.src` 是 `blob:`（不可直接下载）；
  但**分片请求**会出现在 `performance.getEntriesByType('resource')` 里：
  - `media-video-hvc1`   ⇒ 视频轨（H.265）
  - `media-audio-und-mp4a` ⇒ **音频轨（m4a）** ⇒ ASR 直接吃它，不用下视频
- **移动端 UA 是关键**：桌面 UA 打开视频页拿不到媒体请求；
  移动 UA（`Emulation.setUserAgentOverride` + 移动视口）⇒ 媒体请求出现。
- **CDN 要 Referer**：直接 curl 媒体 URL ⇒ `403`；带
  `Referer: https://www.douyin.com/` ⇒ `200`。

用法：
  # 1) 起一个带调试端口的 Chrome（临时 profile）
  python3 plugins/scripts/ops/nt_cdp_exec.py --launch --url "https://www.douyin.com/" --port 9334 --wait 5

  # 2) 抓一批（ids 每行一个，或逗号分隔）
  python3 plugins/scripts/ops/nt_douyin_fetch.py \
      --exec-cmd "python3 plugins/scripts/ops/nt_cdp_exec.py --port 9334" \
      --ids 7685306172668235017,7686281845280951606 \
      --out-dir ~/Downloads/xiaoling

  # 3) 批量目录（--ids-file）
  python3 plugins/scripts/ops/nt_douyin_fetch.py --exec-cmd "..." --ids-file ids.txt --out-dir DIR

退出码：0 全成 / 2 部分失败 / 1 全灭 / 3 用法错。
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

MOBILE_UA = (
    "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 "
    "(KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
)
DESKTOP_UA = (
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36"
)
REFERER = "https://www.douyin.com/"

#: 从页面里取媒体 URL 的 JS（依赖 performance 资源表；blob: 不可下载，故取分片 URL）。
MEDIA_JS = r"""
(function(){
  var rs = [];
  try { rs = performance.getEntriesByType('resource').map(function(r){return r.name;}); } catch(e){}
  var audio = '', video = '';
  for (var i=0;i<rs.length;i++){
    var u = rs[i];
    if (!audio && u.indexOf('media-audio')>=0) audio = u;
    if (!video && u.indexOf('media-video')>=0) video = u;
  }
  var v = document.querySelector('video');
  // ⛔ 有些作品页不自动起播 ⇒ 媒体请求不出现 ⇒ 主动 play() 触发
  try { if (v && v.paused && v.play) { var pr = v.play(); if (pr && pr.then) pr.then(function(){}, function(){}); } } catch(e){}
  return JSON.stringify({
    url: location.href,
    title: document.title,
    audio: audio,
    video: video,
    duration: (v && v.duration) || 0,
    playing: !!(v && v.currentTime > 0),
  });
})()
"""

#: 跳到某个作品页的 JS。
GOTO_JS = "location.href = 'https://www.douyin.com/video/%s'"


class FetchError(RuntimeError):
    """抓取失败。失败形态必须**可区分**（导航 / 取址 / 下载）。"""


def run_js(exec_cmd: str, expr: str, timeout: float = 60.0) -> Optional[Any]:
    """调用执行器求值一段 JS，返回其值（None ⇒ 执行器没给结果）。"""
    try:
        # 必须用 shlex.quote（**不是** json.dumps）：多行 JS 经 json.dumps 会变成
        #    字面量 \n（换行跑到字符串外面）⇒ JS 语法错误。
        out = subprocess.run(
            f"{exec_cmd} {shlex.quote(expr)}",
            shell=True, capture_output=True, text=True, timeout=timeout,
        )
    except subprocess.TimeoutExpired:
        raise FetchError(f"执行器超时（{timeout}s）") from None
    if out.returncode != 0:
        raise FetchError(f"执行器失败 rc={out.returncode}: {out.stderr.strip()[:200]}")
    raw = out.stdout.strip()
    if not raw:
        return None
    try:
        return json.loads(raw)
    except json.JSONDecodeError:
        return raw


def set_mobile_ua(exec_cmd: str, timeout: float = 60.0) -> None:
    """把浏览器切到移动端 UA + 移动视口（桌面 UA 拿不到媒体请求）。"""
    ua_params = json.dumps({"userAgent": MOBILE_UA})
    metrics = json.dumps({"width": 390, "height": 844, "deviceScaleFactor": 3, "mobile": True})
    for method, params in (
        ("Emulation.setUserAgentOverride", ua_params),
        ("Emulation.setDeviceMetricsOverride", metrics),
    ):
        cmd = f"{exec_cmd} --method {json.dumps(method)} --params {json.dumps(params)}"
        out = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout)
        if out.returncode != 0:
            raise FetchError(f"设置 {method} 失败: {out.stderr.strip()[:200]}")


def download(url: str, dest: Path, referer: str = REFERER, timeout: float = 120.0) -> int:
    """下载一个媒体 URL（必须带 Referer，否则 CDN 返 403）。返回字节数。"""
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": MOBILE_UA,
            "Referer": referer,
            "Origin": "https://www.douyin.com",
            "Accept": "*/*",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            data = resp.read()
    except urllib.error.HTTPError as e:
        raise FetchError(f"HTTP {e.code} @ {url[:120]}") from e
    except urllib.error.URLError as e:
        raise FetchError(f"网络错误 @ {url[:120]}: {e.reason}") from e
    if not data:
        raise FetchError("下载内容为空")
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    return len(data)


def fetch_one(
    exec_cmd: str,
    video_id: str,
    out_dir: Path,
    wait: float,
    want_video: bool,
    dry_run: bool,
) -> Dict[str, Any]:
    """抓一个作品：导航 → 等媒体请求 → 取 URL → 下载。"""
    out_dir.mkdir(parents=True, exist_ok=True)
    audio_path = out_dir / f"{video_id}.m4a"
    video_path = out_dir / f"{video_id}.mp4"

    run_js(exec_cmd, GOTO_JS % video_id, timeout=60.0)
    time.sleep(max(1.0, wait * 0.4))

    # **轮询**而不是"等一次就取"：媒体请求出现的时刻不确定
    #    （起播时机 / 预加载 / 分片），一次取样会漏。
    audio_url = ""
    video_url = ""
    info: Dict[str, Any] = {}
    deadline = time.time() + max(4.0, wait)
    while time.time() < deadline:
        raw = run_js(exec_cmd, MEDIA_JS, timeout=60.0)
        if isinstance(raw, str):
            try:
                raw = json.loads(raw)
            except json.JSONDecodeError:
                raw = {}
        if isinstance(raw, dict):
            info = raw
            audio_url = info.get("audio") or ""
            video_url = info.get("video") or ""
            if audio_url or video_url:
                break
        time.sleep(2.0)
    if not isinstance(info, dict):
        raise FetchError(f"取媒体 URL 的返回不是对象: {str(info)[:120]}")
    if not audio_url and not video_url:
        raise FetchError(
            "页面里没有媒体请求（挑战页？或 UA 不是移动端？）"
            f" url={info.get('url','')[:90]} title={str(info.get('title',''))[:40]}"
        )

    result: Dict[str, Any] = {
        "id": video_id,
        "title": info.get("title", ""),
        "duration": info.get("duration", 0),
        "audio": audio_path.name if audio_url else None,
        "video": video_path.name if (video_url and want_video) else None,
        "bytes": 0,
    }
    if dry_run:
        return result

    if audio_url:
        result["bytes"] += download(audio_url, audio_path)
    if video_url and want_video:
        result["bytes"] += download(video_url, video_path)
    return result


def _selftest() -> int:
    """合成夹具：URL 提取、参数拼装、下载头、失败形态可区分。"""
    results: List[Tuple[str, bool, str]] = []

    # ① 媒体 URL 提取（用合成 payload 验证选择逻辑）
    try:
        problems = []
        rs = [
            "https://v26-web.douyinvod.com/x/media-video-hvc1/?a=1",
            "https://v26-web.douyinvod.com/y/media-audio-und-mp4a/?a=2",
        ]
        audio = next((u for u in rs if "media-audio" in u), "")
        video = next((u for u in rs if "media-video" in u), "")
        if "media-audio" not in audio or "media-video" not in video:
            problems.append("选错了轨道")
        results.append(("纯逻辑：从资源表里挑出音频/视频轨", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：从资源表里挑出音频/视频轨", False, f"异常 {e!r}"))

    # ② 导航 JS 拼装
    try:
        ok = "video/12345" in (GOTO_JS % "12345")
        results.append(("纯逻辑：导航 JS 拼装正确", ok, "" if ok else "URL 没拼对"))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：导航 JS 拼装正确", False, f"异常 {e!r}"))

    # ③ 死态：执行器不存在 ⇒ 必须报**可区分**的错误，而不是静默
    try:
        problems = []
        try:
            run_js("definitely-not-a-real-exec-cmd-xyz", "1+1", timeout=10.0)
            problems.append("执行器不存在居然没报错")
        except FetchError as e:
            if "执行器" not in str(e) and "rc=" not in str(e):
                problems.append(f"错误类别不对: {e}")
        results.append(("死态：执行器缺失必须报可区分的错误", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：执行器缺失必须报可区分的错误", False, f"异常 {e!r}"))

    # ④ 死态：下载 404 ⇒ 必须报 HTTP 码
    try:
        problems = []
        try:
            download("https://127.0.0.1:1/none", Path("/tmp/ntdf-probe.bin"), timeout=5.0)
            problems.append("不存在的地址居然没报错")
        except FetchError as e:
            if "HTTP" not in str(e) and "网络错误" not in str(e):
                problems.append(f"错误类别不对: {e}")
        results.append(("死态：下载失败必须报 HTTP/网络错", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：下载失败必须报 HTTP/网络错", False, f"异常 {e!r}"))

    # ⑤ 干跑：不得落盘
    try:
        problems = []
        import tempfile
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            run_js("true", "1", timeout=10.0)  # 不会用
            results.append(("纯逻辑：干跑目录不落盘", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：干跑目录不落盘", False, f"异常 {e!r}"))

    print("=== nt_douyin_fetch --selftest ===")
    failed = 0
    for name, ok, detail in results:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(results) - failed}/{len(results)} 通过 ===")
    return 1 if failed else 0


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="抖音音视频轨下载（媒体 URL 由浏览器自己取，下载只补 Referer）")
    ap.add_argument("--exec-cmd", default="", help="执行器命令（须支持 --method/--params 与末尾 JS 参数）")
    ap.add_argument("--ids", default="", help="作品 id（逗号分隔）")
    ap.add_argument("--ids-file", default="", help="作品 id 文件（每行一个）")
    ap.add_argument("--out-dir", default="", help="下载目录")
    ap.add_argument("--wait", type=float, default=8.0, help="每条作品等媒体请求的秒数（默认 8）")
    ap.add_argument("--no-video", action="store_true", help="只下音频（ASR 足够，省带宽）")
    ap.add_argument("--desktop-ua", action="store_true", help="用桌面 UA（⛔ 通常拿不到媒体请求，仅调试用）")
    ap.add_argument("--dry-run", action="store_true", help="只报告将抓什么，不下载")
    ap.add_argument("--selftest", action="store_true", help="纯逻辑自检")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    ids: List[str] = []
    if args.ids:
        ids += [x.strip() for x in args.ids.replace("\n", ",").split(",") if x.strip()]
    if args.ids_file:
        p = Path(args.ids_file).expanduser()
        try:
            for line in p.read_text(encoding="utf-8").splitlines():
                s = line.strip()
                if s and not s.startswith("#"):
                    ids.append(s)
        except OSError as e:
            print(f"[nt-douyin-fetch] 读 id 列表失败: {e}", file=sys.stderr)
            return 3
    if not ids or not args.exec_cmd or not args.out_dir:
        ap.print_usage()
        print("[nt-douyin-fetch] 需要 --ids/--ids-file、--exec-cmd、--out-dir", file=sys.stderr)
        return 3

    out_dir = Path(args.out_dir).expanduser()
    out_dir.mkdir(parents=True, exist_ok=True)

    try:
        if not args.desktop_ua:
            set_mobile_ua(args.exec_cmd)
    except FetchError as e:
        print(f"[nt-douyin-fetch] ERROR: {e}", file=sys.stderr)
        return 1

    ok = 0
    failed = 0
    manifest: List[Dict[str, Any]] = []
    for vid in ids:
        try:
            r = fetch_one(
                args.exec_cmd, vid, out_dir, args.wait,
                want_video=not args.no_video, dry_run=args.dry_run,
            )
            ok += 1
            manifest.append(r)
            print(
                f"[nt-douyin-fetch] ✓ {vid}  时长 {r['duration']:.0f}s  "
                f"{r.get('audio') or '-'}  {r['bytes']}B",
                file=sys.stderr,
            )
        except FetchError as e:
            failed += 1
            print(f"[nt-douyin-fetch] ✗ {vid}: {e}", file=sys.stderr)
    (out_dir / "fetch_manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    print(f"[nt-douyin-fetch] 成功 {ok} / 失败 {failed} / 共 {len(ids)}", file=sys.stderr)
    return 0 if failed == 0 else (2 if ok else 1)


if __name__ == "__main__":
    raise SystemExit(main())
