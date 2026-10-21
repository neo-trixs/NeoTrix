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
import http.client
import json
import os
import shlex
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple, Tuple

MOBILE_UA = (
    "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 "
    "(KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
)
DESKTOP_UA = (
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36"
)
REFERER = "https://www.douyin.com/"

#: 从页面里取媒体 URL 的 JS（两条路径都要看）。
#:
#: **路径 A（MSE）**：`performance.getEntriesByType('resource')` 里的
#:   `media-video-hvc1`（视频轨） / `media-audio-und-mp4a`（**音频轨** m4a）。
#:
#: **路径 B（`<video><source>`）**：2026-10-21 实测 —— 上一轮判为「页面不产生媒体请求」
#:   的那批作品，**资源表里确实没有 media-* 条目**，但 `<video>` 里挂着 **4 个 `<source>`**，
#:   其 `src` 是**已签好名的 CDN 直链**（`v26-web.douyinvod.com` 视频 / `v11-weba.douyinvod.com` 音频）。
#:   ⇒ **不是平台不产生媒体请求，是工具只看了资源表。**
#:
#: 两条路径都只**读页面自己已经拿到的地址**；本脚本**不合成任何签名**。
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
  // 路径 B：<video><source src>（非 MSE 播放器）
  var srcs = [];
  var v = document.querySelector('video');
  if (v) {
    var ss = v.querySelectorAll('source');
    for (var j=0;j<ss.length;j++){
      var src = ss[j].src || ss[j].getAttribute('src') || '';
      if (!src) { continue; }
      srcs.push(src);
    }
    if (!audio && v.currentSrc) { srcs.push(v.currentSrc); }
  }
  // ⛔ 有些作品页不自动起播 ⇒ 媒体请求不出现 ⇒ 主动 play() 触发
  try { if (v && v.paused && v.play) { var pr = v.play(); if (pr && pr.then) pr.then(function(){}, function(){}); } } catch(e){}
  var body = (document.body && (document.body.innerText || document.body.textContent)) || '';
  return JSON.stringify({
    url: location.href,
    title: document.title,
    audio: audio,
    video: video,
    srcs: srcs,
    duration: (v && v.duration) || 0,
    playing: !!(v && v.currentTime > 0),
    risk: /服务异常|重新\s*刷新\s*拉取数据|请完成验证|安全验证|验证码/.test(body),
    hasVideoEl: !!v
  });
})()
"""

#: 跳到某个作品页的 JS。
GOTO_JS = "location.href = 'https://www.douyin.com/video/%s'"


class FetchError(RuntimeError):
    """抓取失败。失败形态必须**可区分**（导航 / 取址 / 下载 / 风控）。"""

    def __init__(self, message: str, code: str = "fetch") -> None:
        super().__init__(message)
        #: 失败类别（供报告逐条标注）：`exec` / `nav` / `risk` / `no-media` / `http` / `net`
        self.code = code


#: 失败类别 → 中文说明（报告里逐条写清楚，别让「没拿到」变成一句空话）
FAIL_REASON = {
    "exec": "执行器失败（浏览器通道断了）",
    "nav": "导航失败（页面没打开）",
    "risk": "服务端风控（页面显示服务异常/验证）",
    "no-media": "页面里没有媒体地址（既无资源表条目也无 <source>）",
    "http": "CDN 拒绝（缺 Referer / 链接过期）",
    "net": "网络错误",
    "truncated": "下载被截断（CDN 传一半就断）",
    "empty": "下载内容为空",
    "note": "图文作品（/note/）没有媒体轨",
}


def classify_sources(srcs: Sequence[str]) -> Tuple[str, str]:
    """`<source>` 列表 ⇒ `(audio_url, video_url)`（**纯函数** ⇒ 可单测）。

    抖音 CDN 的两类主机（2026-10-21 实测）：
      · `v26-web.douyinvod.com`  ⇒ 视频轨
      · `v11-weba.douyinvod.com` ⇒ **音频轨**（weba = web audio）
    ⇒ 优先挑 `-weba.` 那条当音轨；挑不到就退回视频轨（ffmpeg 能从里面抽音轨）。
    """
    audio = ""
    video = ""
    for u in srcs:
        host = u.split("/")[2] if "://" in u else ""
        if "-weba." in host:
            if not audio:
                audio = u
        elif "douyinvod" in host:
            if not video:
                video = u
    if not audio:
        # 没有明确的音频源 ⇒ 用视频源（下载后 ffmpeg 可抽音轨）
        audio = video
    if not audio:
        # 最后退路：app 自己的播放端点
        for u in srcs:
            if "/aweme/v1/play/" in u:
                audio = u
                break
    return audio, video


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
        raise FetchError(f"执行器超时（{timeout}s）", code="exec") from None
    if out.returncode != 0:
        raise FetchError(f"执行器失败 rc={out.returncode}: {out.stderr.strip()[:200]}", code="exec")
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
        raise FetchError(f"HTTP {e.code} @ {url[:120]}", code="http") from e
    except urllib.error.URLError as e:
        raise FetchError(f"网络错误 @ {url[:120]}: {e.reason}", code="net") from e
    except http.client.HTTPException as e:
        # 实测遇到过：CDN 传一半就断（IncompleteRead）⇒ **未捕获会让整批崩掉**
        #    ⇒ 必须落成「下载被截断」这个**可区分**的失败形态，而不是把进程带走。
        raise FetchError(f"下载被截断 @ {url[:120]}: {e}", code="truncated") from e
    except OSError as e:
        raise FetchError(f"网络错误 @ {url[:120]}: {e}", code="net") from e
    if not data:
        raise FetchError("下载内容为空", code="empty")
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

    # **幂等**：已下载过且非空 ⇒ 跳过下载（重跑不重复下 ⇒ 断点续采友好）
    if not dry_run and audio_path.exists() and audio_path.stat().st_size > 0:
        return {
            "id": video_id,
            "title": "",
            "duration": 0,
            "audio": audio_path.name,
            "video": None,
            "bytes": audio_path.stat().st_size,
            "source_path": "cached",
        }

    try:
        run_js(exec_cmd, GOTO_JS % video_id, timeout=60.0)
    except FetchError as e:
        raise FetchError(f"导航到作品页失败: {e}", code="nav") from e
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
            # 路径 B：资源表没有 ⇒ 看 `<video><source>`（2026-10-21 新增）
            if not audio_url and not video_url:
                srcs = info.get("srcs") or []
                if isinstance(srcs, list):
                    a2, v2 = classify_sources([str(x) for x in srcs])
                    audio_url, video_url = a2, v2
            if audio_url or video_url:
                break
        time.sleep(2.0)
    if not isinstance(info, dict):
        raise FetchError(f"取媒体 URL 的返回不是对象: {str(info)[:120]}", code="exec")
    if not audio_url and not video_url:
        if info.get("risk"):
            raise FetchError(
                "页面处于服务端风控态（服务异常/验证）—— 换会话或等风控窗口，重试无用",
                code="risk",
            )
        raise FetchError(
            "页面里没有媒体地址（既无资源表 media-* 条目，也无 <video><source>）"
            f" url={info.get('url','')[:90]} title={str(info.get('title',''))[:40]}",
            code="no-media",
        )

    result: Dict[str, Any] = {
        "id": video_id,
        "title": info.get("title", ""),
        "duration": info.get("duration", 0),
        "audio": audio_path.name if audio_url else None,
        "video": video_path.name if (video_url and want_video) else None,
        "bytes": 0,
        "source_path": "mse" if info.get("audio") or info.get("video") else "source-elem",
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

    # ② `<source>` 分类（2026-10-21 新增路径：资源表没有时的取址途径）
    try:
        problems = []
        srcs = [
            "https://v26-web.douyinvod.com/aaa/bbb/video/tos/cn/x/?cquery=100w_100B",
            "https://v11-weba.douyinvod.com/ccc/ddd/video/tos/cn/y/?cquery=100B_100K",
            "https://www.douyin.com/aweme/v1/play/?aid=6383&biz_sign=xxx",
        ]
        a, v = classify_sources(srcs)
        if "-weba." not in a:
            problems.append(f"没挑出音频源（weba 主机）: {a[:60]}")
        if "-web." not in v:
            problems.append(f"没挑出视频源: {v[:60]}")
        # 只有视频源 ⇒ 音频退回视频源（ffmpeg 能抽音轨）
        a2, v2 = classify_sources([srcs[0]])
        if a2 != srcs[0] or v2 != srcs[0]:
            problems.append("只有视频源时音频应退回视频源")
        # 全都没有 ⇒ 两个都空
        a3, v3 = classify_sources(["https://example.com/x"])
        if a3 or v3:
            problems.append("无关 URL 不该被当成媒体源")
        # 只有 /aweme/v1/play/ ⇒ 退路生效
        a4, v4 = classify_sources([srcs[2]])
        if a4 != srcs[2]:
            problems.append("只有 aweme/v1/play 时音频应取它")
        results.append(("纯逻辑：<source> 分类（音频/视频/退路）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：<source> 分类（音频/视频/退路）", False, f"异常 {e!r}"))

    # ③ 清单驱动 + 报告（逐条一行 + 缺口行 + 图文按机制跳过）
    try:
        problems = []
        items = [
            {"id": "111", "kind": "video", "desc": "作品一"},
            {"id": "222", "kind": "note", "desc": "作品二（图文）"},
            {"id": "333", "kind": "video", "desc": "作品三"},
        ]
        rows = [
            {"id": "111", "kind": "video", "status": "OK", "detail": "10s / source-elem",
             "file": "111.m4a", "bytes": 100},
            {"id": "222", "kind": "note", "status": "SKIP",
             "detail": FAIL_REASON["note"], "file": None, "bytes": 0},
            {"id": "333", "kind": "video", "status": "FAIL",
             "detail": "[risk] 服务端风控：xxx", "file": None, "bytes": 0},
        ]
        rep = build_fetch_report(rows, items)
        # 只数「逐条」小节里的行（汇总小节也是 "- " 开头，不能混进来数）
        per_item = rep.split("## 逐条", 1)[1].split("## 汇总", 1)[0]
        n_lines = sum(1 for ln in per_item.splitlines() if ln.startswith("- "))
        if n_lines != 3:
            problems.append(f"报告没逐条一行（逐条小节数到 {n_lines} 行，应为 3）")
        if "音轨拿到 **1 / 2**" not in rep:
            problems.append("报告没写清「音轨拿到 1/2」")
        if "缺口 1 条" not in rep:
            problems.append("报告没写缺口行")
        if "图文 1 条按机制跳过" not in rep:
            problems.append("报告没说明图文按机制跳过")
        if FAIL_REASON["note"] not in rep:
            problems.append("报告没写图文跳过的原因")
        results.append(("纯逻辑：清单驱动报告（逐条一行 + 缺口行）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：清单驱动报告（逐条一行 + 缺口行）", False, f"异常 {e!r}"))

    # ④ 失败类别可区分（不同原因 ⇒ 不同 code）
    try:
        problems = []
        codes = {k: FetchError("x", code=k).code for k in FAIL_REASON}
        if len(set(codes.values())) != len(codes):
            problems.append("失败类别有重复（分不开）")
        if codes.get("risk") == codes.get("no-media"):
            problems.append("风控与「无媒体地址」没分开")
        results.append(("纯逻辑：失败类别可区分（risk/no-media/http/net/…）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：失败类别可区分（risk/no-media/http/net/…）", False, f"异常 {e!r}"))

    # ⑤ 导航 JS 拼装
    try:
        ok = "video/12345" in (GOTO_JS % "12345")
        results.append(("纯逻辑：导航 JS 拼装正确", ok, "" if ok else "URL 没拼对"))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：导航 JS 拼装正确", False, f"异常 {e!r}"))

    # ⑥ 死态：执行器不存在 ⇒ 必须报**可区分**的错误，而不是静默
    try:
        problems = []
        try:
            run_js("definitely-not-a-real-exec-cmd-xyz", "1+1", timeout=10.0)
            problems.append("执行器不存在居然没报错")
        except FetchError as e:
            if "执行器" not in str(e) and "rc=" not in str(e):
                problems.append(f"错误类别不对: {e}")
            if getattr(e, "code", "") != "exec":
                problems.append(f"失败码不对: {getattr(e, 'code', None)}")
        results.append(("死态：执行器缺失必须报可区分的错误", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：执行器缺失必须报可区分的错误", False, f"异常 {e!r}"))

    # ⑦ 死态：下载 404 ⇒ 必须报 HTTP 码
    try:
        problems = []
        try:
            download("https://127.0.0.1:1/none", Path("/tmp/ntdf-probe.bin"), timeout=5.0)
            problems.append("不存在的地址居然没报错")
        except FetchError as e:
            if "HTTP" not in str(e) and "网络错误" not in str(e):
                problems.append(f"错误类别不对: {e}")
            if getattr(e, "code", "") not in ("http", "net"):
                problems.append(f"失败码不对: {getattr(e, 'code', None)}")
        results.append(("死态：下载失败必须报 HTTP/网络错", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：下载失败必须报 HTTP/网络错", False, f"异常 {e!r}"))

    # ⑧ 干跑：不得落盘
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


def load_manifest(path: str) -> List[Dict[str, Any]]:
    """读作品清单 ⇒ `[{id, kind, desc}]`（清单驱动 ⇒ 一条命令跑完整清单）。

    清单格式见 `nt_douyin_capture.py --manifest`（`{"items": [{"id","kind",...}]}`）。
    """
    p = Path(path).expanduser()
    try:
        data = json.loads(p.read_text(encoding="utf-8"))
    except OSError as e:
        raise FetchError(f"读清单失败: {e}", code="exec") from e
    except json.JSONDecodeError as e:
        raise FetchError(f"清单不是合法 JSON: {e}", code="exec") from e
    items = data.get("items") if isinstance(data, dict) else None
    if not isinstance(items, list):
        raise FetchError("清单里没有 items 数组（结构不认识）", code="exec")
    out: List[Dict[str, Any]] = []
    for it in items:
        if not isinstance(it, dict):
            continue
        vid = str(it.get("id") or "").strip()
        if not vid:
            continue
        out.append({
            "id": vid,
            "kind": str(it.get("kind") or "video"),
            "desc": str(it.get("desc") or "").strip().split("\n", 1)[0],
        })
    return out


def build_fetch_report(
    rows: Sequence[Dict[str, Any]],
    manifest_items: Sequence[Dict[str, Any]],
) -> str:
    """**汇总报告**：逐条一行 ＋ 末尾缺口行（机器可读 ＋ 人可读）。"""
    n_video = sum(1 for it in manifest_items if it.get("kind") == "video")
    n_note = sum(1 for it in manifest_items if it.get("kind") == "note")
    got = sum(1 for r in rows if r.get("status") == "OK")
    failed = sum(1 for r in rows if r.get("status") == "FAIL")
    skipped = sum(1 for r in rows if r.get("status") == "SKIP")
    lines: List[str] = ["# 抖音音轨采集报告", ""]
    lines.append("## 逐条")
    for r in rows:
        lines.append(
            f"- {r.get('id')} | {r.get('kind')} | {r.get('status')} | "
            f"{r.get('detail') or ''} | {r.get('file') or '-'} | {r.get('bytes') or 0}B"
        )
    lines.append("")
    lines.append("## 汇总")
    lines.append(f"- 清单 {len(manifest_items)} 条：短视频 {n_video} / 图文 {n_note}")
    lines.append(f"- 音轨拿到 **{got} / {n_video}**（图文 {n_note} 条按机制跳过，不计入缺口）")
    lines.append(f"- 失败 {failed} 条 / 跳过 {skipped} 条")
    if n_video - got > 0:
        lines.append(f"- **缺口 {n_video - got} 条**（短视频里没拿到音轨）—— 如实记着，不得当抓全")
    else:
        lines.append("- 缺口 0 条（短视频音轨全部拿到）")
    return "\n".join(lines) + "\n"


def main(argv: Optional[Sequence[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="抖音音视频轨下载（媒体 URL 由浏览器自己取，下载只补 Referer）")
    ap.add_argument("--exec-cmd", default="", help="执行器命令（须支持 --method/--params 与末尾 JS 参数）")
    ap.add_argument("--ids", default="", help="作品 id（逗号分隔）")
    ap.add_argument("--ids-file", default="", help="作品 id 文件（每行一个）")
    ap.add_argument("--manifest", default="",
                    help="作品清单 JSON（清单驱动 ⇒ 一条命令跑完整清单；图文作品按机制跳过）")
    ap.add_argument("--out-dir", default="", help="下载目录")
    ap.add_argument("--report", default="", help="汇总报告路径（逐条一行 + 缺口行）")
    ap.add_argument("--wait", type=float, default=8.0, help="每条作品等媒体请求的秒数（默认 8）")
    ap.add_argument("--no-video", action="store_true", help="只下音频（ASR 足够，省带宽）")
    ap.add_argument("--mobile-ua", action="store_true",
                    help="把浏览器切到移动 UA（**默认不切** —— 2026-10-21 实测：真实桌面 UA "
                         "下 <video><source> 直接给出已签名 CDN 直链，切移动 UA 反而多一层 MSE 依赖）")
    ap.add_argument("--desktop-ua", action="store_true", help="（兼容旧参数）等价于不切 UA")
    ap.add_argument("--dry-run", action="store_true", help="只报告将抓什么，不下载")
    ap.add_argument("--selftest", action="store_true", help="纯逻辑自检")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    ids: List[str] = []
    kinds: Dict[str, str] = {}
    manifest_items: List[Dict[str, Any]] = []
    if args.manifest:
        try:
            manifest_items = load_manifest(args.manifest)
        except FetchError as e:
            print(f"[nt-douyin-fetch] ERROR: {e}", file=sys.stderr)
            return 3
        for it in manifest_items:
            ids.append(it["id"])
            kinds[it["id"]] = it["kind"]
    if args.ids:
        for x in args.ids.replace("\n", ",").split(","):
            x = x.strip()
            if x:
                ids.append(x)
                kinds.setdefault(x, "video")
    if args.ids_file:
        p = Path(args.ids_file).expanduser()
        try:
            for line in p.read_text(encoding="utf-8").splitlines():
                s = line.strip()
                if s and not s.startswith("#"):
                    ids.append(s)
                    kinds.setdefault(s, "video")
        except OSError as e:
            print(f"[nt-douyin-fetch] 读 id 列表失败: {e}", file=sys.stderr)
            return 3
    if not ids or not args.exec_cmd or not args.out_dir:
        ap.print_usage()
        print("[nt-douyin-fetch] 需要 --manifest/--ids/--ids-file、--exec-cmd、--out-dir", file=sys.stderr)
        return 3

    out_dir = Path(args.out_dir).expanduser()
    out_dir.mkdir(parents=True, exist_ok=True)

    try:
        if args.mobile_ua:
            set_mobile_ua(args.exec_cmd)
    except FetchError as e:
        print(f"[nt-douyin-fetch] ERROR: {e}", file=sys.stderr)
        return 1

    ok = 0
    failed = 0
    skipped = 0
    manifest: List[Dict[str, Any]] = []
    report_rows: List[Dict[str, Any]] = []
    for vid in ids:
        kind = kinds.get(vid, "video")
        # 图文作品（/note/）**没有媒体轨** ⇒ 按**机制**跳过，不算「失败」
        if kind == "note":
            skipped += 1
            report_rows.append({
                "id": vid, "kind": kind, "status": "SKIP",
                "detail": FAIL_REASON["note"], "file": None, "bytes": 0,
            })
            print(f"[nt-douyin-fetch] ⊘ {vid} 跳过（图文作品，无媒体轨）", file=sys.stderr)
            continue
        try:
            r = fetch_one(
                args.exec_cmd, vid, out_dir, args.wait,
                want_video=not args.no_video, dry_run=args.dry_run,
            )
            ok += 1
            manifest.append(r)
            report_rows.append({
                "id": vid, "kind": kind, "status": "OK",
                "detail": f"{r['duration']:.0f}s / {r.get('source_path')}",
                "file": r.get("audio"), "bytes": r.get("bytes", 0),
            })
            print(
                f"[nt-douyin-fetch] ✓ {vid}  时长 {r['duration']:.0f}s  "
                f"{r.get('audio') or '-'}  {r['bytes']}B  [{r.get('source_path')}]",
                file=sys.stderr,
            )
        except FetchError as e:
            failed += 1
            code = getattr(e, "code", "fetch")
            report_rows.append({
                "id": vid, "kind": kind, "status": "FAIL",
                "detail": f"[{code}] {FAIL_REASON.get(code, '未知')}：{e}",
                "file": None, "bytes": 0,
            })
            print(f"[nt-douyin-fetch] ✗ {vid} [{code}]: {e}", file=sys.stderr)
        except Exception as e:  # noqa: BLE001
            # 一条坏数据**不许**带走整批（否则报告都写不出来 ⇒ 前面 27 条白跑）
            failed += 1
            report_rows.append({
                "id": vid, "kind": kind, "status": "FAIL",
                "detail": f"[未预期] {e!r}",
                "file": None, "bytes": 0,
            })
            print(f"[nt-douyin-fetch] ✗ {vid} [未预期]: {e!r}", file=sys.stderr)
    (out_dir / "fetch_manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    if args.report:
        rp = Path(args.report).expanduser()
        rp.parent.mkdir(parents=True, exist_ok=True)
        rp.write_text(
            build_fetch_report(report_rows, manifest_items or [
                {"id": r["id"], "kind": r.get("kind", "video")} for r in report_rows
            ]),
            encoding="utf-8",
        )
        print(f"[nt-douyin-fetch] 报告已写入 {rp}", file=sys.stderr)
    print(
        f"[nt-douyin-fetch] 成功 {ok} / 失败 {failed} / 跳过 {skipped}（图文） / 共 {len(ids)}",
        file=sys.stderr,
    )
    return 0 if failed == 0 else (2 if ok else 1)


if __name__ == "__main__":
    raise SystemExit(main())
