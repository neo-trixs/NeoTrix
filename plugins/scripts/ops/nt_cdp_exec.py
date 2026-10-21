#!/usr/bin/env python3
"""nt_cdp_exec —— 最小 CDP 执行器（只用 Python 标准库）

为 `nt_douyin_capture.py` 提供**执行器**：
- 契约：命令行末尾追加 **一个参数 = JS 表达式**；stdout = 求值结果的 JSON。
- 标准库**没有 websocket 客户端** ⇒ 这里手写一个**最小** RFC 6455 客户端
  （握手 + 掩码文本帧 + 帧解析），只够与 Chrome DevTools Protocol 通信。

用法：
  # 启动一个带调试端口的 Chrome 并打开页面（临时 profile ⇒ 无登录态，但能过反爬挑战）
  python3 plugins/scripts/ops/nt_cdp_exec.py --launch --url <URL> --port 9222 --wait 5

  # 对已开着的浏览器求值（JS 表达式作为**最后一个参数**）
  python3 plugins/scripts/ops/nt_cdp_exec.py --port 9222 'document.title'

  # 当作 nt_douyin_capture.py 的执行器
  python3 plugins/scripts/ops/nt_douyin_capture.py \
      --exec-cmd "python3 plugins/scripts/ops/nt_cdp_exec.py --port 9222" \
      --page-url "https://www.douyin.com/user/<sec_uid>"

本脚本**只做**「把一段 JS 丢给浏览器、拿回结果」；
导航/滚动/登录一律归上层（`nt_douyin_capture.py` 负责发哪段 JS）。

退出码：0 成功 / 1 执行失败（网络/握手/JS 异常）/ 3 用法错。
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import socket
import struct
import subprocess
import sys
import time
import urllib.request
from typing import Any, Dict, List, Optional, Tuple

DEFAULT_PORT = 9222
CHROME_PATHS = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
]


class ExecError(RuntimeError):
    """执行失败。失败形态必须**可区分**（网络 / 握手 / JS 异常 / 无目标）。"""


# ═══════════════════════════════════════════════════════════════
# 最小 WebSocket 客户端（RFC 6455 的子集：文本帧 + 掩码 + ping/pong 忽略）
# ═══════════════════════════════════════════════════════════════


def ws_connect(ws_url: str, timeout: float = 20.0) -> socket.socket:
    """连 CDP 的 ws 端点。失败 ⇒ 抛 `ExecError`（带阶段标签）。"""
    if not ws_url.startswith("ws://"):
        raise ExecError(f"ws-url 非法: {ws_url}")
    rest = ws_url[len("ws://"):]
    hostport, _, path = rest.partition("/")
    path = "/" + path
    host, _, port_s = hostport.partition(":")
    try:
        port = int(port_s) if port_s else 80
    except ValueError:
        raise ExecError(f"ws-url 端口非法: {ws_url}") from None
    try:
        sock = socket.create_connection((host, port), timeout=timeout)
    except OSError as e:
        raise ExecError(f"网络错误: 连不上 {host}:{port} ({e})") from e
    sock.settimeout(timeout)
    key = base64.b64encode(os.urandom(16)).decode()
    req = (
        f"GET {path} HTTP/1.1\r\n"
        f"Host: {host}:{port}\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        f"Sec-WebSocket-Key: {key}\r\n"
        "Sec-WebSocket-Version: 13\r\n\r\n"
    )
    try:
        sock.sendall(req.encode())
        buf = b""
        while b"\r\n\r\n" not in buf:
            chunk = sock.recv(4096)
            if not chunk:
                raise ExecError("握手错误: 对端在握手期间关闭")
            buf += chunk
    except OSError as e:
        raise ExecError(f"握手错误: {e}") from e
    status = buf.split(b"\r\n", 1)[0].decode(errors="replace")
    if "101" not in status:
        raise ExecError(f"握手被拒: {status}")
    return sock


def ws_frame(payload: bytes, opcode: int = 0x1) -> bytes:
    """客户端 → 服务端的帧（**必须掩码**）。"""
    header = bytearray([0x80 | opcode])
    n = len(payload)
    if n < 126:
        header.append(0x80 | n)
    elif n < 65536:
        header.append(0x80 | 126)
        header += struct.pack(">H", n)
    else:
        header.append(0x80 | 127)
        header += struct.pack(">Q", n)
    mask = os.urandom(4)
    header += mask
    masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
    return bytes(header) + masked


def ws_unframe(buf: bytes) -> Tuple[int, bytes, bytes]:
    """从缓冲区解出一帧 ⇒ `(opcode, payload, 剩余)`。"""
    if len(buf) < 2:
        raise ExecError("帧太短")
    b0, b1 = buf[0], buf[1]
    opcode = b0 & 0x0F
    masked = bool(b1 & 0x80)
    ln = b1 & 0x7F
    off = 2
    if ln == 126:
        if len(buf) < off + 2:
            raise ExecError("帧太短(16bit长度)")
        ln = struct.unpack(">H", buf[off:off + 2])[0]
        off += 2
    elif ln == 127:
        if len(buf) < off + 8:
            raise ExecError("帧太短(64bit长度)")
        ln = struct.unpack(">Q", buf[off:off + 8])[0]
        off += 8
    mk = b""
    if masked:
        if len(buf) < off + 4:
            raise ExecError("帧太短(mask)")
        mk = buf[off:off + 4]
        off += 4
    if len(buf) < off + ln:
        raise ExecError("帧太短(payload)")
    payload = buf[off:off + ln]
    rest = buf[off + ln:]
    if masked:
        payload = bytes(b ^ mk[i % 4] for i, b in enumerate(payload))
    return opcode, payload, rest


class WsClient:
    """带缓冲的最小 ws 客户端。"""

    def __init__(self, sock: socket.socket):
        self.sock = sock
        self.buf = b""

    def _need(self, n: int) -> None:
        while len(self.buf) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise ExecError("连接被对端关闭")
            self.buf += chunk

    def send_text(self, text: str) -> None:
        self.sock.sendall(ws_frame(text.encode("utf-8")))

    def recv_text(self) -> str:
        while True:
            # 必须**先按帧头算出总长、再补满缓冲**，否则会在半帧上解帧
            #    （实测症状："帧太短"）。
            self._need(2)
            b1 = self.buf[1]
            masked = bool(b1 & 0x80)
            ln = b1 & 0x7F
            off = 2
            if ln == 126:
                self._need(4)
                ln = struct.unpack(">H", self.buf[2:4])[0]
                off = 4
            elif ln == 127:
                self._need(10)
                ln = struct.unpack(">Q", self.buf[2:10])[0]
                off = 10
            if masked:
                self._need(off + 4)
                off += 4
            self._need(off + ln)
            opcode, payload, rest = ws_unframe(self.buf)
            self.buf = rest
            if opcode == 0x1:
                return payload.decode("utf-8", "replace")
            if opcode == 0x8:
                raise ExecError("对端发送了 close 帧")
            if opcode == 0x9:  # ping ⇒ 回 pong
                self.sock.sendall(ws_frame(payload, 0xA))
            # 其它（binary/continuation）⇒ 忽略

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


# ═══════════════════════════════════════════════════════════════
# CDP
# ═══════════════════════════════════════════════════════════════


def list_targets(port: int, timeout: float = 10.0) -> List[Dict[str, Any]]:
    """读 `http://127.0.0.1:<port>/json/list`（只读探测）。"""
    url = f"http://127.0.0.1:{port}/json/list"
    try:
        with urllib.request.urlopen(url, timeout=timeout) as resp:
            data = json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as e:
        raise ExecError(f"HTTP 错误: {e.code} @ {url}") from e
    except urllib.error.URLError as e:
        raise ExecError(f"网络错误: {e.reason} @ {url}") from e
    except json.JSONDecodeError as e:
        raise ExecError(f"解析错误: {e}") from e
    if not isinstance(data, list):
        raise ExecError("解析错误: /json/list 不是数组")
    return data


def pick_page(targets: List[Dict[str, Any]]) -> Dict[str, Any]:
    """挑一个可求值的 page 目标（优先带 webSocketDebuggerUrl 的）。"""
    for t in targets:
        if t.get("type") == "page" and t.get("webSocketDebuggerUrl"):
            return t
    raise ExecError("没有可用的 page 目标（浏览器没开页面？）")


def call_method(
    method: str,
    params: Optional[Dict[str, Any]],
    port: int = DEFAULT_PORT,
    timeout: float = 30.0,
) -> Any:
    """发一条**任意** CDP 方法（如 `Emulation.setUserAgentOverride`）。

    CDP 的方法**不止** `Runtime.evaluate`：要模拟移动端 UA、设地理定位、
    开关图片加载等，都得走这里 ⇒ 不做"只支持求值"的窄接口。
    """
    target = pick_page(list_targets(port))
    sock = ws_connect(target["webSocketDebuggerUrl"], timeout=timeout)
    client = WsClient(sock)
    try:
        msg = {"id": 1, "method": method, "params": params or {}}
        client.send_text(json.dumps(msg))
        while True:
            raw = client.recv_text()
            try:
                resp = json.loads(raw)
            except json.JSONDecodeError:
                continue
            if resp.get("id") != 1:
                continue
            if resp.get("error"):
                raise ExecError(f"CDP 方法失败: {method} ⇒ {resp['error']}")
            return resp.get("result")
    finally:
        client.close()


def evaluate(expr: str, port: int = DEFAULT_PORT, timeout: float = 30.0) -> Any:
    """在目标页求值一段 JS，返回其值。"""
    target = pick_page(list_targets(port))
    sock = ws_connect(target["webSocketDebuggerUrl"], timeout=timeout)
    client = WsClient(sock)
    try:
        msg = {
            "id": 1,
            "method": "Runtime.evaluate",
            "params": {
                "expression": expr,
                "returnByValue": True,
                "awaitPromise": True,
            },
        }
        client.send_text(json.dumps(msg))
        while True:
            raw = client.recv_text()
            try:
                resp = json.loads(raw)
            except json.JSONDecodeError:
                continue
            if resp.get("id") != 1:
                continue
            result = resp.get("result") or {}
            if result.get("exceptionDetails"):
                detail = result["exceptionDetails"]
                text = detail.get("exception", {}).get("description") or detail.get("text") or ""
                raise ExecError(f"JS 异常: {text[:300]}")
            return (result.get("result") or {}).get("value")
    finally:
        client.close()


def find_chrome() -> str:
    for p in CHROME_PATHS:
        if os.path.exists(p):
            return p
    raise ExecError("找不到 Chrome/Chromium/Edge（--launch 需要）")


def launch_chrome(url: str, port: int, profile_dir: Optional[str] = None) -> int:
    """启动一个带调试端口的 Chrome（临时 profile ⇒ **无登录态**，但能过反爬挑战）。"""
    chrome = find_chrome()
    profile = profile_dir or os.path.join(
        os.environ.get("TMPDIR", "/tmp"), f"nt-cdp-profile-{os.getpid()}"
    )
    os.makedirs(profile, exist_ok=True)
    cmd = [
        chrome,
        f"--remote-debugging-port={port}",
        f"--user-data-dir={profile}",
        "--no-first-run",
        "--no-default-browser-check",
        url,
    ]
    try:
        proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError as e:
        raise ExecError(f"启动浏览器失败: {e}") from e
    return proc.pid


def wait_for_devtools(port: int, timeout: float = 20.0) -> None:
    """等调试端口就绪。"""
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        try:
            list_targets(port, timeout=3.0)
            return
        except ExecError as e:
            last = str(e)
            time.sleep(0.4)
    raise ExecError(f"等调试端口超时: {last}")


# ═══════════════════════════════════════════════════════════════
# 自检（纯逻辑：帧编解码 + 目标选择；不需要浏览器）
# ═══════════════════════════════════════════════════════════════


def _selftest() -> int:
    results = []

    # ① 帧编解码往返（掩码 + 长度三档）
    try:
        problems = []
        for payload in [b"hello", b"x" * 200, b"y" * 70000, "中文内容".encode("utf-8")]:
            frame = ws_frame(payload)
            opcode, got, rest = ws_unframe(frame)
            if opcode != 0x1:
                problems.append(f"opcode 错: {opcode}")
            if got != payload:
                problems.append(f"payload 不等（长度 {len(payload)}）")
            if rest:
                problems.append("剩余缓冲非空")
        results.append(("纯逻辑：websocket 帧编解码往返（三种长度 + UTF-8）", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：websocket 帧编解码往返", False, f"异常 {e!r}"))

    # ② 掩码位必须置上（RFC 6455：客户端帧必须掩码）
    try:
        frame = ws_frame(b"abc")
        masked = bool(frame[1] & 0x80)
        results.append(("纯逻辑：客户端帧必须带掩码位", masked, "" if masked else "掩码位未置"))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：客户端帧必须带掩码位", False, f"异常 {e!r}"))

    # ③ 目标选择：必须排除非 page 目标
    try:
        problems = []
        targets = [
            {"type": "service_worker", "webSocketDebuggerUrl": "ws://x/1"},
            {"type": "page", "webSocketDebuggerUrl": "ws://x/2"},
        ]
        got = pick_page(targets)
        if got["webSocketDebuggerUrl"] != "ws://x/2":
            problems.append("挑错了目标")
        try:
            pick_page([{"type": "service_worker", "webSocketDebuggerUrl": "ws://x/1"}])
            problems.append("没有 page 时应当报错")
        except ExecError:
            pass
        results.append(("纯逻辑：目标选择只认 page，无 page 时报错", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("纯逻辑：目标选择只认 page", False, f"异常 {e!r}"))

    # ④ 死态：连不上的端口必须**可区分**地报网络错误
    try:
        problems = []
        try:
            list_targets(59999, timeout=2.0)
            problems.append("连不上的端口居然没报错")
        except ExecError as e:
            if "网络错误" not in str(e):
                problems.append(f"错误类别不对: {e}")
        results.append(("死态：连不上的调试端口必须报网络错误", not problems, "; ".join(problems)))
    except Exception as e:  # noqa: BLE001
        results.append(("死态：连不上的调试端口必须报网络错误", False, f"异常 {e!r}"))

    print("=== nt_cdp_exec --selftest ===")
    failed = 0
    for name, ok, detail in results:
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f"  —— {detail}" if detail else ""))
        if not ok:
            failed += 1
    print(f"=== {len(results) - failed}/{len(results)} 通过 ===")
    return 1 if failed else 0


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="最小 CDP 执行器（stdlib-only）：把 JS 丢给浏览器、拿回 JSON")
    ap.add_argument("--port", type=int, default=DEFAULT_PORT, help="Chrome 调试端口")
    ap.add_argument("--url", default="", help="--launch 时的目标 URL")
    ap.add_argument("--launch", action="store_true", help="启动一个带调试端口的 Chrome")
    ap.add_argument("--wait", type=float, default=5.0, help="--launch 后等待就绪的秒数")
    ap.add_argument("--timeout", type=float, default=30.0, help="求值超时秒")
    ap.add_argument("--method", default="", help="发一条任意 CDP 方法（如 Emulation.setUserAgentOverride）")
    ap.add_argument("--params", default="{}", help="CDP 方法参数（JSON）")
    ap.add_argument("--selftest", action="store_true", help="纯逻辑自检（不需要浏览器）")
    ap.add_argument("expr", nargs="?", default="", help="要求值的 JS 表达式（最后一个参数）")
    args = ap.parse_args(argv)

    if args.selftest:
        return _selftest()

    try:
        if args.launch:
            if not args.url:
                print("[nt-cdp-exec] --launch 需要 --url", file=sys.stderr)
                return 3
            pid = launch_chrome(args.url, args.port)
            print(f"[nt-cdp-exec] 已启动浏览器 pid={pid} port={args.port}", file=sys.stderr)
            wait_for_devtools(args.port, timeout=max(5.0, args.wait))
            time.sleep(max(0.0, args.wait))
        if args.method:
            try:
                params = json.loads(args.params or "{}")
            except json.JSONDecodeError as e:
                print(f"[nt-cdp-exec] --params 不是合法 JSON: {e}", file=sys.stderr)
                return 3
            result = call_method(args.method, params, port=args.port, timeout=args.timeout)
            print(json.dumps(result, ensure_ascii=False) if result is not None else "{}")
            return 0
        if not args.expr:
            print("[nt-cdp-exec] 需要一个 JS 表达式（最后一个参数）或 --method", file=sys.stderr)
            return 3
        value = evaluate(args.expr, port=args.port, timeout=args.timeout)
        # stdout = 求值结果（JSON）。若 JS 返回的是 JSON 字符串，原样输出。
        if isinstance(value, str):
            print(value)
        else:
            print(json.dumps(value, ensure_ascii=False))
        return 0
    except ExecError as e:
        print(f"[nt-cdp-exec] ERROR: {e}", file=sys.stderr)
        return 1
    except Exception as e:  # noqa: BLE001
        print(f"[nt-cdp-exec] ERROR: 未预期错误 {e!r}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
