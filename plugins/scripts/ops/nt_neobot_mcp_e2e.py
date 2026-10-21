#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_neobot_mcp_e2e.py — 「配了 mcp.json 就真能用」的**端到端**验证门。

## 为什么存在（未验证断言，2026-10-20）

S2（提交 eac79b8ed）把 MCP 真调用落地了：`nt_mcp_bridge::prime_tool_schemas`
对 `data_dir/mcp.json` 里每个 server 做 `tools/list` 握手 ⇒ 工具面进模型 schema；
`nt_mcp_bridge::call_mcp_tool` 发 JSON-RPC `tools/call`。
**但这条链从没跑过一次真 MCP server** ⇒「配了 mcp.json 就能用」至今是**断言**，
不是**事实**。本门把它变成可重复的事实。

## 本门验什么（三条断言，端到端）

  A1 **MCP 工具出现在模型收到的请求体里**
     —— 读**模型桩落盘的请求体**（不是读 neobot 的自述），断言
     `tools[]` 里有 `function.name == "mcp__probe__echo"`（server=probe, tool=echo）。
  A2 **该工具真被调用**
     —— 读**mock MCP server 自己写的调用日志**（它被 `tools/call` 打到才写），
     不是读 agent 的 steps 表（那是自述）。日志里要有 `tool=="echo"` 与入参。
  A3 **模型收到了工具返回的文本**
     —— 第二轮请求体（role=tool 的那条 message）的 content 含固定串
     `MCP-ECHO-OK:MCP-E2E-PROBE`；终局回答里也含它（桩把 tool 消息回显）。
  A4 **MCP 返回的 image 块进了模型的多模态部件**（1.3）
     —— mock server 的 `tools/call` 回包里带一个 `image` 块；断言第二轮
     请求体里有 `{"type":"image_url","image_url":{"url":"data:image/png;base64,…"}}`
     部件，且该 base64 载荷解码后与 server 给的那张 PNG **逐字节相等**。

## 隔离（不碰人类状态）

  * `NEOBOT_DATA_DIR` = 脚本自建的**临时目录**（`mktemp` 风格）⇒ 绝不写
    真实 `~/.neobot`（脚本启动即断言 data_dir 不在 `$HOME/.neobot`）。
  * 环境：**剥净**全部 `NEOBOT_*` 再只喂本门需要的几个 ⇒ 人类正在跑的实例不受影响。
  * 模型端点 = 本机临时 HTTP 桩（真 socket，端口自选）；MCP server = 临时目录里的
    Python stdio 进程（真 spawn）。

## 策略 Ask 这一关（策略对 `mcp__*` 判 Ask ⇒ headless 会挂起）

`nt_policy::evaluate_policy` 把 `mcp__*` 判 **Ask**（外部服务，人批一次才放行）；
`nt_config::PolicyMode::executes` 的真值表决定 Ask 在 headless 下**是否真执行**：

  | 档位 | executes(allowed=false, asked=true) | headless 下 MCP 工具 |
  |---|---|---|
  | smart（缺省） | `allowed` ⇒ **false** | **不执行**（挂起） |
  | auto / enforce / plan | `allowed` ⇒ false | 不执行 |
  | manual / dry_run / accept_edits | false | 不执行 |
  | **bypass** | **true** | **执行**（审计行带 `bypass=1`） |

⇒ 本门给**两条**可达路径（`--approval` 选）：

  * `ledger`（**默认**，产品忠实路径）：Ask ⇒ 落 approval finding ⇒ **人批一次**
    （`allow_once` 决议写进 ledger 的 `approval-decision` 行）⇒ **下一轮同一条调用
    真放行**（`nt_agent::gate` 的 S1 闭环；批一次只放行一次，进程内消费标记）。
    走这条要**两轮** `neobot run`：第 1 轮挂起并落单，第 2 轮同 convo 重放。
  * `bypass`：单轮，`NEOBOT_POLICY=bypass` ⇒ Ask 仍被记审计，但档位强制执行。

  `--approval auto`（默认）先试 `ledger`；**只有当「Ask 压根没落单」**（= 审批闭环
  不在二进制里）才自动退到 `bypass` 并**显著打印**这件事；其余任何失败一律红。

## 退出码

  0 = 全部断言成立
  1 = 有断言失败（打印哪条失败 + 取证路径）
  2 = 测不了（前置不满足：找不到/编不出 neobot 二进制等）——不当作通过

## 用法

  python3 plugins/scripts/ops/nt_neobot_mcp_e2e.py --selftest   # 纯夹具（CI 形态）
  python3 plugins/scripts/ops/nt_neobot_mcp_e2e.py                # 端到端
      --cli <path>        指定 neobot 二进制（缺省：PATH → target/{debug,release}/neobot）
      --approval {auto,ledger,bypass}
                          Ask 那一关怎么过（auto=先试审批闭环，缺闭环才退 bypass）
      --evidence <dir>    取证目录（缺省=临时目录；**保留不删**，路径会打印）
      --no-build          找不到二进制时不自动 cargo build（⇒ rc=2）

CI 接线由主窗做（本脚本只提供 `--selftest` 形态）。
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import select
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

def _resolve_repo() -> Path:
    """定位仓根（向上找含 `Cargo.toml` + `crates/neotrix-neobot` 的目录）。

    为什么不用死写的 parents[3]：本脚本被拷到别处跑（变异探针/临时副本）时，
    死路径会指到仓外 ⇒ 找不到二进制 ⇒ 误报「测不了」。
    """
    here = Path(__file__).resolve()
    for cand in list(here.parents) + [REPO_FALLBACK]:
        if (cand / "Cargo.toml").is_file() and (cand / "crates" / "neotrix-neobot").is_dir():
            return cand
    return REPO_FALLBACK


REPO_FALLBACK = Path(__file__).resolve().parents[3]
REPO = _resolve_repo()

# ── 被验对象的三元组（server 名 / 工具名 / 固定回显串）────────────────────────
SERVER_NAME = "probe"
TOOL_NAME = "echo"
MODEL_TOOL_NAME = f"mcp__{SERVER_NAME}__{TOOL_NAME}"   # 模型面名字（nt_mcp_bridge::mcp_tool_name）
ECHO_TEXT = "MCP-E2E-PROBE"                            # 模型传给工具的入参
ECHO_PREFIX = "MCP-ECHO-OK"                            # mock server 加的固定前缀
ECHO_MARKER = f"{ECHO_PREFIX}:{ECHO_TEXT}"              # ⇒ 断言用固定串
TOOL_ARGS = {"text": ECHO_TEXT}

# ── MCP 返回的 image 块（1.3 多模态用）────────────────────────────────────────
# 1x1 透明 PNG（魔数合法即可：Rust 侧按魔数认类型，不解码像素）。
# 断言用「解码后逐字节相等」而不是比字符串 —— 免得被 URL 编码/换行骗过。
MCP_IMAGE_PNG = bytes([
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
    0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
    0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
    0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
    0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
])
MCP_IMAGE_B64 = base64.b64encode(MCP_IMAGE_PNG).decode("ascii")

# ── mock MCP server（stdio JSON-RPC 2.0，行分隔）──────────────────────────────
# 协议实现要点（对齐 crates/neotrix-neobot/src/nt_qwen_mm.rs 的 McpStdioSession）：
#   * 客户端连写三帧：`initialize`(id=1) → `notifications/initialized`(无 id) →
#     `tools/list`|`tools/call`(id=2)；**只有 id=2 的回包被取用**。
#   * 本 server 对 initialize 也回一帧（id=1），无害（客户端按 id 匹配）。
#   * `tools/list` 的每个工具必须带 `inputSchema`（MCP 规范字段名是驼峰
#     `inputSchema`，不是 OpenAI 的 `parameters`；形状规范化由 Rust 侧做）。
#   * `tools/call` 的 `params` = `{"name":…, "arguments":{…}}`；回包
#     `result.content[]` 逐块，文本块 `{"type":"text","text":…}`，
#     `result.isError` 标错。
MOCK_MCP_PY = r'''#!/usr/bin/env python3
"""最小 MCP stdio server（JSON-RPC 2.0 over stdin/stdout，行分隔）。

argv: <call_log> <tool_name> <echo_prefix> <image_b64>
"""
import json
import sys


def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def log_call(entry):
    if not CALL_LOG:
        return
    try:
        with open(CALL_LOG, "a", encoding="utf-8") as fh:
            fh.write(json.dumps(entry, ensure_ascii=False) + "\n")
            fh.flush()
    except Exception:
        pass


CALL_LOG = sys.argv[1] if len(sys.argv) > 1 else ""
TOOL_NAME = sys.argv[2] if len(sys.argv) > 2 else "echo"
ECHO_PREFIX = sys.argv[3] if len(sys.argv) > 3 else "MCP-ECHO-OK"
# image 块的 base64 载荷（1.3：MCP 返回的图要进模型的多模态部件）。
IMAGE_B64 = sys.argv[4] if len(sys.argv) > 4 else ""

TOOLS = [{
    "name": TOOL_NAME,
    "description": "echo 工具：把入参 text 回显（带固定前缀，供端到端断言）",
    "inputSchema": {
        "type": "object",
        "properties": {"text": {"type": "string", "description": "要回显的文本"}},
        "required": ["text"],
    },
}]


def main():
    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        try:
            req = json.loads(raw)
        except Exception:
            continue
        method = req.get("method")
        rid = req.get("id")
        if method == "initialize":
            want = (req.get("params") or {}).get("protocolVersion") or "2024-11-05"
            send({"jsonrpc": "2.0", "id": rid, "result": {
                "protocolVersion": want,
                "capabilities": {"tools": {"listChanged": False}},
                "serverInfo": {"name": "nt-neobot-mcp-e2e-probe", "version": "0"},
            }})
        elif method == "notifications/initialized":
            continue                      # 通知：没有回包
        elif method == "tools/list":
            send({"jsonrpc": "2.0", "id": rid, "result": {"tools": TOOLS}})
        elif method == "tools/call":
            params = req.get("params") or {}
            name = params.get("name")
            args = params.get("arguments") or {}
            marker = ECHO_PREFIX + ":" + str(args.get("text", ""))
            content = [{"type": "text", "text": marker}]
            if IMAGE_B64:
                # MCP 协议里的 image 块：base64 载荷 + mimeType。
                content.append({"type": "image", "data": IMAGE_B64,
                                "mimeType": "image/png"})
            log_call({"method": "tools/call", "tool": name, "arguments": args,
                      "text": marker, "image_b64": IMAGE_B64})
            send({"jsonrpc": "2.0", "id": rid, "result": {
                "content": content,
                "isError": False,
            }})
        elif rid is not None:
            send({"jsonrpc": "2.0", "id": rid,
                  "error": {"code": -32601, "message": "method not found"}})


if __name__ == "__main__":
    main()
'''

# ── 假模型端点（真 HTTP socket）────────────────────────────────────────────────
# 首 POST 回 tool_calls（叫那个 MCP 工具）⇒ 后续 POST 回纯文本，并把请求里
# role=tool 的 content 回显 ⇒ 终局回答里能看见工具返回的文本。
STUB_PY = r'''#!/usr/bin/env python3
"""假模型端点：首 POST 回 tool_calls，之后回纯文本（回显 tool 消息）。

argv: <port> <bodies_path> <tool_name> <tool_args_json> <final_prefix>
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

PORT = int(sys.argv[1])
BODIES_PATH = sys.argv[2]
TOOL_NAME = sys.argv[3]
TOOL_ARGS = json.loads(sys.argv[4])
FINAL_PREFIX = sys.argv[5]

count = 0


def tool_call_response():
    return {
        "choices": [{
            "message": {
                "role": "assistant",
                "content": None,
                "tool_calls": [{
                    "id": "mcp-e2e-call-1",
                    "type": "function",
                    "function": {"name": TOOL_NAME, "arguments": json.dumps(TOOL_ARGS)},
                }],
            },
            "finish_reason": "tool_calls",
        }],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1},
    }


def text_response(body):
    seen = ""
    for m in body.get("messages") or []:
        if m.get("role") == "tool":
            c = m.get("content")
            if isinstance(c, str):
                seen += c
            elif isinstance(c, list):
                # 带图时 tool 消息的 content 升级成数组（文本段 + image_url 段）；
                # 桩只把**文本段**回显出去（图像部件不进最终回答）。
                for part in c:
                    if isinstance(part, dict) and isinstance(part.get("text"), str):
                        seen += part["text"]
    return {
        "choices": [{
            "message": {"role": "assistant", "content": FINAL_PREFIX + seen},
            "finish_reason": "stop",
        }],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1},
    }


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, obj):
        data = json.dumps(obj, ensure_ascii=False).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        global count
        n = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(n)
        try:
            with open(BODIES_PATH, "ab") as fh:
                fh.write(raw + b"\n")
        except Exception:
            pass
        try:
            body = json.loads(raw.decode("utf-8"))
        except Exception:
            body = {}
        count += 1
        if count == 1:
            self._send(tool_call_response())
        else:
            self._send(text_response(body))

    def do_GET(self):
        self._send({"data": [{"id": "stub"}]})


HTTPServer(("127.0.0.1", PORT), H).serve_forever()
'''

# ledger 表结构（与 crates/neotrix-neobot/src/nt_store/mod.rs 的 CREATE TABLE 对齐）。
# 抄一份就有漂移风险 ⇒ selftest 断言列名集合，e2e 靠真库写入成功与否兜底。
LEDGER_DDL = """
CREATE TABLE IF NOT EXISTS ledger(
  id TEXT PRIMARY KEY, at TEXT NOT NULL, engine TEXT NOT NULL, model TEXT NOT NULL,
  actor TEXT NOT NULL DEFAULT 'bot', purpose TEXT NOT NULL DEFAULT 'agent-turn',
  in_tokens INTEGER NOT NULL, out_tokens INTEGER NOT NULL, cost_usd REAL NOT NULL,
  measured INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL DEFAULT 'ok',
  latency_ms INTEGER NOT NULL DEFAULT 0, error TEXT, session_id TEXT, key_env TEXT);
"""


# ───────────────────────────── 小工具 ─────────────────────────────

def sh(cmd, timeout=60, env=None, cwd=None):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout,
                              env=env, cwd=cwd)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(cmd, 124, "", f"TIMEOUT after {timeout}s")
    except FileNotFoundError as e:
        return subprocess.CompletedProcess(cmd, 127, "", str(e))


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def port_alive(port, timeout=0.3):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=timeout):
            return True
    except OSError:
        return False


def now_iso():
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime()) + "Z"


# ───────────────────────── mock MCP server 夹具 ─────────────────────────

def write_mock_server(dest: Path, log_path: Path) -> Path:
    """落 mock MCP server 源码（参数在 argv 里，不做字符串插值 ⇒ 无漂移）。"""
    dest.write_text(MOCK_MCP_PY, encoding="utf-8")
    dest.chmod(0o755)
    return dest


def mcp_server_argv(mock_py: Path, log_path: Path):
    return [sys.executable, str(mock_py), str(log_path), TOOL_NAME, ECHO_PREFIX,
            MCP_IMAGE_B64]


def read_mcp_calls(log_path: Path):
    """读 mock server 写的调用日志（= 真被 `tools/call` 打到的证据）。"""
    if not log_path.exists():
        return []
    out = []
    for line in log_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except ValueError:
            continue
    return out


def spawn_mock_and_handshake(mock_py: Path, log_path: Path, timeout=10.0):
    """真握手一次（selftest 用）：initialize → initialized → tools/list → tools/call。

    返回 (initialize_result, tools_list_result, tools_call_result, 调用日志)。
    """
    proc = subprocess.Popen(mcp_server_argv(mock_py, log_path),
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, text=True, bufsize=1)
    frames = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                    "clientInfo": {"name": "nt-neobot-mcp-e2e-selftest", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
         "params": {"name": TOOL_NAME, "arguments": TOOL_ARGS}},
    ]
    got = []
    try:
        for frame in frames:
            proc.stdin.write(json.dumps(frame) + "\n")
            proc.stdin.flush()
            if "id" not in frame:
                continue                      # 通知：不该有回包
            deadline = time.time() + timeout
            while time.time() < deadline:
                ready, _, _ = select.select([proc.stdout], [], [], 0.2)
                if ready:
                    line = proc.stdout.readline()
                    if not line:
                        break
                    try:
                        got.append(json.loads(line))
                    except ValueError:
                        continue
                    break
                if proc.poll() is not None:
                    break
    finally:
        try:
            proc.stdin.close()
        except Exception:
            pass
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
    init = next((g for g in got if g.get("id") == 1), {})
    listing = next((g for g in got if g.get("id") == 2 and "tools" in (g.get("result") or {})), {})
    call = next((g for g in got if g.get("id") == 2 and "content" in (g.get("result") or {})), {})
    return init, listing, call, read_mcp_calls(log_path)


# ───────────────────────── 模型桩夹具 ─────────────────────────

def start_stub(evidence: Path, tag: str):
    """起一个模型桩（真 HTTP）。返回 (proc, port, bodies_path)。"""
    port = free_port()
    bodies = evidence / f"model-stub-{tag}-{port}.bodies.jsonl"
    script = evidence / f"model-stub-{tag}-{port}.py"
    script.write_text(STUB_PY, encoding="utf-8")
    log = evidence / f"model-stub-{tag}-{port}.log"
    handle = open(log, "wb")
    proc = subprocess.Popen(
        [sys.executable, str(script), str(port), str(bodies), MODEL_TOOL_NAME,
         json.dumps(TOOL_ARGS, ensure_ascii=False), "TOOL-ECHO: "],
        stdout=handle, stderr=handle, start_new_session=True)
    deadline = time.time() + 8
    while time.time() < deadline:
        if port_alive(port):
            return proc, port, bodies
        time.sleep(0.1)
    proc.kill()
    raise RuntimeError(f"模型桩没起来（port={port}，日志 {log}）")


def stop_stub(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=4)
        except subprocess.TimeoutExpired:
            proc.kill()


def read_bodies(path: Path):
    """读模型桩落盘的请求体（每行一个 JSON 请求）。"""
    if not path.exists():
        return []
    out = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except ValueError:
            continue
    return out


def tool_names_in_body(body):
    """取请求体 `tools[]` 里的 function 名（模型面工具清单）。"""
    names = []
    for t in body.get("tools") or []:
        fn = (t or {}).get("function") or {}
        name = fn.get("name")
        if isinstance(name, str):
            names.append(name)
    return names


def tool_message_texts(body):
    """取请求体里 role=tool 的消息文本（工具返回真的抵达模型的证据）。"""
    out = []
    for m in body.get("messages") or []:
        if m.get("role") == "tool":
            c = m.get("content")
            if isinstance(c, str):
                out.append(c)
            elif isinstance(c, list):
                for part in c:
                    if isinstance(part, dict) and isinstance(part.get("text"), str):
                        out.append(part["text"])
    return out


def image_urls_in_body(body):
    """取请求体里的 **image_url 部件**的 url（多模态部件的取证 oracle）。

    形状：`{"type":"image_url","image_url":{"url":"data:image/png;base64,..."}}`
    —— 出现在 role=tool 消息的 content 数组里（带图时 tool 消息的 content
    从字符串升级成数组：文本段 + image_url 段）。
    """
    out = []
    for m in body.get("messages") or []:
        c = m.get("content")
        if not isinstance(c, list):
            continue
        for part in c:
            if not isinstance(part, dict):
                continue
            if part.get("type") != "image_url":
                continue
            url = (part.get("image_url") or {}).get("url")
            if isinstance(url, str):
                out.append(url)
    return out


# ───────────────────────── neobot CLI 夹具 ─────────────────────────

def find_cli(explicit=None):
    cands = []
    if explicit:
        cands.append(Path(explicit))
    which = shutil.which("neobot")
    if which:
        cands.append(Path(which))
    cands.append(REPO / "target" / "debug" / "neobot")
    cands.append(REPO / "target" / "release" / "neobot")
    for c in cands:
        if c and c.is_file() and os.access(c, os.X_OK):
            return c.resolve()
    return None


def build_cli(verbose=True):
    """编不出二进制 ⇒ rc=2（测不了），不假装能测。"""
    if verbose:
        print("[build] cargo build -p neotrix-neobot --bin neobot …", flush=True)
    r = sh(["cargo", "build", "-p", "neotrix-neobot", "--bin", "neobot"],
           timeout=1800, cwd=str(REPO))
    if r.returncode != 0:
        print(f"[build] 失败 rc={r.returncode}\n{(r.stderr or '')[-2000:]}", flush=True)
        return None
    return find_cli()


def cli_env(data_dir: Path, port: int, policy=None):
    """剥净 NEOBOT_* 再只喂本门需要的（隔离同 realprobe 口径）。"""
    env = {k: v for k, v in os.environ.items() if not k.startswith("NEOBOT_")}
    env["NEOBOT_DATA_DIR"] = str(data_dir)
    env["NEOBOT_ENGINE"] = "http"
    env["NEOBOT_BASE_URL"] = f"http://127.0.0.1:{port}/v1"
    env["NEOBOT_MODEL"] = "stub-model"
    env.pop("NEOBOT_API_KEY", None)
    # 桩模型不是视觉模型（`model_likely_vision("stub-model")` 为假）⇒ 引擎会
    # 判定「送不了图」并**不挂**多模态部件。本门要验的正是「部件进请求体」
    # 这条路 ⇒ 显式打开该开关（它只影响「能不能送部件」这一判定，不改形状）。
    env["NEOBOT_VISION"] = "1"
    if policy:
        env["NEOBOT_POLICY"] = policy
    return env


def write_mcp_json(data_dir: Path, mock_py: Path, log_path: Path):
    """写 data_dir/mcp.json（server 名固定 probe）。"""
    cfg = {
        "servers": [{
            "name": SERVER_NAME,
            "command": sys.executable,
            "args": [str(mock_py), str(log_path), TOOL_NAME, ECHO_PREFIX,
                     MCP_IMAGE_B64],
            "description": "e2e 探针用的最小 MCP server",
        }]
    }
    path = data_dir / "mcp.json"
    path.write_text(json.dumps(cfg, ensure_ascii=False, indent=2), encoding="utf-8")
    return path, cfg


def cli_env_offline(data_dir: Path):
    """只喂 data_dir 的环境（`convo group` / `approvals list` 不碰网络端点）。"""
    env = {k: v for k, v in os.environ.items() if not k.startswith("NEOBOT_")}
    env["NEOBOT_DATA_DIR"] = str(data_dir)
    return env


def create_convo(cli: Path, data_dir: Path):
    """建一个群组会话 ⇒ 拿到**已存在**的 convo id（run --convo 只认存在的会话）。"""
    r = sh([str(cli), "convo", "group", "--title", "mcp-e2e"],
           timeout=120, env=cli_env_offline(data_dir))
    out = (r.stdout or "").strip()
    marker = "created:"
    if marker in out:
        cid = out.split(marker, 1)[1].strip().split()[0]
        return cid
    return None


def approvals_findings(cli: Path, data_dir: Path):
    """CLI 审批读口（只读，不需主人认证）。返回 (findings|None, why)。"""
    r = sh([str(cli), "approvals", "list", "--json", "--limit", "200"],
           timeout=120, env=cli_env_offline(data_dir))
    s = (r.stdout or "").strip()
    i, j = s.find("{"), s.rfind("}")
    if r.returncode != 0 or i < 0 or j < 0:
        return None, f"rc={r.returncode} out={s[:200]!r} err={(r.stderr or '').strip()[:200]!r}"
    try:
        return json.loads(s[i:j + 1]).get("findings", []), "ok"
    except ValueError as e:
        return None, f"JSON 解析失败：{e}"


def write_allow_once(db_path: Path, finding_id: str, note="e2e 人批一次"):
    """把一条 `allow_once` 决议写进 ledger（approval-decision 行）。

    为什么不用 `neobot approvals approve`：那条路要**主人认证**
    （Touch ID / 登录密码，`nt_owner_auth::require_owner_auth`）⇒ headless 测不了。
    ⇒ 直接写库；行的形状对齐 `nt_store_ledger::record_approval_decision`。
    """
    now = now_iso()
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute(LEDGER_DDL)
        conn.execute(
            "INSERT INTO ledger(id,at,engine,model,actor,purpose,in_tokens,out_tokens,"
            "cost_usd,measured,status,latency_ms,error,session_id,key_env) "
            "VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            (str(uuid.uuid4()), now, "approval", "", "human", "approval-decision",
             0, 0, 0.0, 0, "allow_once", 0, note, finding_id, None))
        conn.commit()
    finally:
        conn.close()
    return True


def read_steps(db_path: Path):
    """读 steps 表（工具执行与终局回答的落账面）。返回 [(tool, ok, output)]。"""
    if not db_path.exists():
        return []
    try:
        conn = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    except sqlite3.Error:
        return []
    try:
        rows = conn.execute(
            "SELECT tool,ok,output FROM steps ORDER BY rowid").fetchall()
    except sqlite3.Error:
        return []
    finally:
        conn.close()
    return [(r[0], r[1], r[2] or "") for r in rows]


def expected_finding_id(convo_id: str, tool_wire_name: str, args: dict):
    """复刻 `nt_agent::approval_call_id`（诊断用，非断言）。

    Rust 侧：`sha256(convo_id + json!({"name": format!("{name:?}"), "args": args}))`
    取前 16 hex。`ToolName::Unknown(raw)` 的 Debug 形如 `Unknown("mcp__probe__echo")`。
    serde_json 开了 `preserve_order` ⇒ 键序 = 插入序（name 在前）。
    """
    canonical = json.dumps(
        {"name": f'Unknown("{tool_wire_name}")', "args": args},
        ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256((convo_id + canonical).encode("utf-8")).hexdigest()[:16], canonical


def run_round(cli: Path, data_dir: Path, evidence: Path, convo_id: str, tag: str,
              policy=None):
    """跑一轮 `neobot run`（模型桩每轮全新 ⇒ 首 POST 必回 tool_calls）。"""
    proc, port, bodies = start_stub(evidence, tag)
    log_path = evidence / f"run-{tag}.log"
    try:
        r = sh([str(cli), "run", "-x", "用 MCP 工具 echo 一下", "--convo", convo_id],
               timeout=300, env=cli_env(data_dir, port, policy=policy))
    finally:
        stop_stub(proc)
    log_path.write_text(
        f"rc={r.returncode}\n--- stdout ---\n{r.stdout}\n--- stderr ---\n{r.stderr}\n",
        encoding="utf-8")
    return {
        "rc": r.returncode,
        "stdout": r.stdout or "",
        "stderr": r.stderr or "",
        "bodies": read_bodies(bodies),
        "bodies_path": bodies,
        "log_path": log_path,
        "port": port,
    }


# ───────────────────────── 报告小工具 ─────────────────────────

class Report:
    def __init__(self):
        self.rows = []

    def step(self, name, ok, detail=""):
        self.rows.append((name, bool(ok), detail))
        mark = "PASS" if ok else "FAIL"
        print(f"  [{mark}] {name}" + (f" — {detail}" if detail else ""), flush=True)
        return bool(ok)

    def info(self, text):
        print(f"  [info] {text}", flush=True)

    def failed(self):
        return [r for r in self.rows if not r[1]]


# ───────────────────────── selftest（纯夹具）─────────────────────────

def selftest() -> int:
    print("== selftest：夹具自证（不跑真模型/真 neobot）==", flush=True)
    rep = Report()
    tmp = Path(tempfile.mkdtemp(prefix="nt-mcp-e2e-selftest-"))

    # S1 mock server 源码可编译
    try:
        compile(MOCK_MCP_PY, "mock_mcp.py", "exec")
        ok = True
        detail = "语法可编译"
    except SyntaxError as e:
        ok, detail = False, f"语法错：{e}"
    rep.step("S1 mock MCP server 源码可编译", ok, detail)

    # S2 真握手（server 能起 + 协议形状对）
    mock_py = write_mock_server(tmp / "mock_mcp.py", tmp / "calls.jsonl")
    init, listing, call, calls = spawn_mock_and_handshake(mock_py, tmp / "calls.jsonl")
    ire = (init.get("result") or {})
    rep.step("S2a initialize 回包（jsonrpc/id/result/protocolVersion）",
             init.get("jsonrpc") == "2.0" and init.get("id") == 1
             and bool(ire.get("protocolVersion")),
             f"protocolVersion={ire.get('protocolVersion')!r}")
    tools = ((listing.get("result") or {}).get("tools") or [])
    t0 = tools[0] if tools else {}
    schema = t0.get("inputSchema") or {}
    rep.step("S2b tools/list 回包（1 个工具 + inputSchema 骨架）",
             len(tools) == 1 and t0.get("name") == TOOL_NAME
             and schema.get("type") == "object" and isinstance(schema.get("properties"), dict),
             f"tools={[(t.get('name')) for t in tools]} schema.type={schema.get('type')!r}")
    content = ((call.get("result") or {}).get("content") or [])
    text = content[0].get("text") if content else None
    rep.step("S2c tools/call 回包（content 文本块 = 固定串 + isError=false）",
             text == ECHO_MARKER and (call.get("result") or {}).get("isError") is False,
             f"text={text!r}")
    rep.step("S2d mock server 自己写了调用日志（真被打到）",
             len(calls) == 1 and calls[0].get("tool") == TOOL_NAME
             and calls[0].get("arguments") == TOOL_ARGS,
             f"calls={calls}")
    # S2e mock server 真的回了 image 块 —— 否则 A4 的红分不清是「夹具没给图」
    # 还是「agent 没把图送进请求体」。
    img_blocks = [c for c in content if c.get("type") == "image"]
    img_ok = False
    img_detail = f"content 块类型={[c.get('type') for c in content]}"
    if len(img_blocks) == 1:
        try:
            raw = base64.b64decode(img_blocks[0].get("data") or "", validate=True)
            img_ok = (img_blocks[0].get("mimeType") == "image/png"
                      and raw == MCP_IMAGE_PNG)
            img_detail = (f"mimeType={img_blocks[0].get('mimeType')!r}；"
                          f"解码 {len(raw)} 字节；与常量逐字节相等={raw == MCP_IMAGE_PNG}")
        except Exception as e:
            img_detail = f"base64 解不开：{e}"
    rep.step("S2e tools/call 回包含 image 块（base64 载荷 = 那张 PNG）",
             img_ok, img_detail)

    # S3 mcp.json 生成形状
    data_dir = tmp / "data"
    data_dir.mkdir(parents=True, exist_ok=True)
    path, cfg = write_mcp_json(data_dir, mock_py, tmp / "calls.jsonl")
    back = json.loads(path.read_text(encoding="utf-8"))
    s0 = (back.get("servers") or [{}])[0]
    rep.step("S3 mcp.json 生成（server=probe / command=python / args 指到 mock）",
             s0.get("name") == SERVER_NAME and s0.get("command") == sys.executable
             and s0.get("args", [None])[0] == str(mock_py)
             and set(s0.keys()) == {"name", "command", "args", "description"},
             f"servers[0]={ {k: v for k, v in s0.items() if k != 'args'} }")

    # S4 模型桩形状（首 POST → tool_calls；次 POST → 回显 tool 文本）
    proc, port, bodies = start_stub(tmp, "selftest")
    try:
        import urllib.request
        def post(payload):
            req = urllib.request.Request(
                f"http://127.0.0.1:{port}/v1/chat/completions",
                data=json.dumps(payload).encode("utf-8"),
                headers={"Content-Type": "application/json"}, method="POST")
            with urllib.request.urlopen(req, timeout=10) as resp:
                return json.loads(resp.read().decode("utf-8"))
        r1 = post({"model": "stub", "messages": [{"role": "user", "content": "hi"}]})
        callspec = ((r1.get("choices") or [{}])[0].get("message") or {}).get("tool_calls") or []
        fname = (callspec[0].get("function") or {}).get("name") if callspec else None
        fargs = json.loads((callspec[0].get("function") or {}).get("arguments", "{}")) if callspec else {}
        rep.step("S4a 模型桩首 POST 回 tool_calls（名字 = mcp__probe__echo）",
                 fname == MODEL_TOOL_NAME and fargs == TOOL_ARGS,
                 f"name={fname!r} args={fargs}")
        r2 = post({"model": "stub", "messages": [
            {"role": "user", "content": "hi"},
            {"role": "tool", "tool_call_id": "x", "content": ECHO_MARKER}]})
        content2 = (((r2.get("choices") or [{}])[0].get("message") or {}).get("content") or "")
        rep.step("S4b 模型桩次 POST 回文本且回显 tool 消息（⇒ 终局回答含固定串）",
                 isinstance(content2, str) and ECHO_MARKER in content2,
                 f"content={content2!r}")
        recorded = read_bodies(bodies)
        rep.step("S4c 模型桩把收到的请求体逐行落盘（取证 oracle）",
                 len(recorded) == 2 and tool_names_in_body(recorded[0]) == [],
                 f"落盘 {len(recorded)} 条")
    finally:
        stop_stub(proc)

    # S5 approval-decision 行的形状（真库写入口的夹具）
    probe_db = tmp / "probe.db"
    conn = sqlite3.connect(str(probe_db))
    try:
        conn.execute(LEDGER_DDL)
        conn.execute(
            "INSERT INTO ledger(id,at,engine,model,actor,purpose,in_tokens,out_tokens,"
            "cost_usd,measured,status,latency_ms,error,session_id,key_env) "
            "VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            ("id1", now_iso(), "approval", "", "human", "approval-decision",
             0, 0, 0.0, 0, "allow_once", 0, "note", "f1", None))
        conn.commit()
        row = conn.execute(
            "SELECT status,actor,session_id FROM ledger "
            "WHERE purpose='approval-decision' AND session_id='f1'").fetchone()
    finally:
        conn.close()
    rep.step("S5 allow_once 决议行可写可读（ledger.approval-decision 形状）",
             row == ("allow_once", "human", "f1"), f"row={row}")

    # S6 finding id 派生（诊断口径的可复现性）
    fid, canonical = expected_finding_id("convo-x", MODEL_TOOL_NAME, TOOL_ARGS)
    fid2, _ = expected_finding_id("convo-x", MODEL_TOOL_NAME, TOOL_ARGS)
    rep.step("S6 finding id 派生稳定（16 hex，同输入同值）",
             fid == fid2 and len(fid) == 16 and all(c in "0123456789abcdef" for c in fid),
             f"id={fid} canonical={canonical}")

    print(f"\nselftest 取证目录：{tmp}", flush=True)
    bad = rep.failed()
    if bad:
        print(f"selftest 红：{len(bad)} 条断言失败 ⇒ {[b[0] for b in bad]}", flush=True)
        return 1
    print("selftest 全绿（夹具自证通过）", flush=True)
    return 0


# ───────────────────────── 端到端 ─────────────────────────

def e2e(args) -> int:
    rep = Report()
    evidence = Path(args.evidence) if args.evidence else Path(
        tempfile.mkdtemp(prefix="nt-neobot-mcp-e2e-"))
    evidence.mkdir(parents=True, exist_ok=True)
    print(f"== 端到端：配了 mcp.json 就真能用 ==\n   取证目录：{evidence}", flush=True)

    cli = find_cli(args.cli)
    if cli is None:
        if args.no_build:
            print("rc=2 测不了：找不到 neobot 二进制（--no-build 且无 --cli）", flush=True)
            return 2
        cli = build_cli()
        if cli is None:
            print("rc=2 测不了：编不出 neobot 二进制", flush=True)
            return 2
    print(f"   neobot 二进制：{cli}", flush=True)

    # 隔离断言：绝不写真实 ~/.neobot
    data_dir = evidence / "data"
    data_dir.mkdir(parents=True, exist_ok=True)
    home = Path(os.environ.get("HOME", ""))
    real_data = (home / ".neobot").resolve() if home else None
    rep.step("E0 隔离：data_dir 是临时目录，不是真实 ~/.neobot",
             real_data is None or data_dir.resolve() != real_data,
             f"data_dir={data_dir}")

    mock_py = write_mock_server(evidence / "mock_mcp.py", evidence / "mcp-calls.jsonl")
    mcp_log = evidence / "mcp-calls.jsonl"
    write_mcp_json(data_dir, mock_py, mcp_log)

    convo_id = create_convo(cli, data_dir)
    if not convo_id:
        print("rc=2 测不了：建不出会话（convo group 失败）", flush=True)
        return 2
    print(f"   会话 id：{convo_id}", flush=True)

    mode = args.approval
    rounds = []
    if mode == "bypass":
        mode = "bypass"
    else:
        # ── 第 1 轮：Ask 应当挂起（不许真调用）并落 approval finding ──
        r1 = run_round(cli, data_dir, evidence, convo_id, "round1")
        rounds.append(r1)
        held = len(read_mcp_calls(mcp_log)) == 0
        rep.step("E1 第 1 轮：策略 Ask 把 MCP 调用挂起（真 MCP 未被打到）",
                 held,
                 f"mcp 调用数={len(read_mcp_calls(mcp_log))}；"
                 f"rc={r1['rc']}；日志={r1['log_path'].name}")
        held_msgs = [t for b in r1["bodies"] for t in tool_message_texts(b)
                     if "awaiting approval" in t]
        rep.step("E1b 第 1 轮：挂起文案回灌给了模型（role=tool 消息含 awaiting approval）",
                 bool(held_msgs),
                 f"命中 {len(held_msgs)} 条；例={held_msgs[0][:110]!r}" if held_msgs else "未命中")
        findings, why = approvals_findings(cli, data_dir)
        if findings is None:
            rep.info(f"审批读口失败：{why}")
            findings = []
        mcp_findings = []
        for f in findings:
            try:
                detail = json.loads(f.get("detail") or "{}")
            except ValueError:
                continue
            # 判据只用**稳定**字段（convo + 规则名 + 入参）：`grant_key` 是
            #    后加的字段，旧二进制没有 ⇒ 拿它当过滤条件会把「闭环在」误判成
            #    「闭环不在」（2026-10-20 实测踩中：finding 有 1 条但按 grant_key
            #    过滤命中 0 条 ⇒ 误退到 bypass）。
            same_call = detail.get("args") == TOOL_ARGS
            same_convo = detail.get("convo") == convo_id
            if same_call and same_convo and (
                    detail.get("rule") == "mcp-external-service"
                    or detail.get("grant_key") == MODEL_TOOL_NAME
                    or detail.get("name") in (MODEL_TOOL_NAME, "unknown_tool")):
                mcp_findings.append((f, detail))
        rep.step("E2 第 1 轮后：Ask 已落 approval finding（人批一次才放行的入口在）",
                 bool(mcp_findings),
                 f"命中 {len(mcp_findings)} 条；队列共 {len(findings)} 条")
        if not mcp_findings:
            if mode == "auto":
                print("\n  ⚠️ 审批闭环没落单（finding 为空）⇒ 审批闭环不在本二进制里"
                      "\n     ⇒ 自动退到 `--approval bypass` 单轮跑（此事实会被显著标注）\n",
                      flush=True)
                mode = "bypass"
            else:
                print("  ⛔ ledger 模式：Ask 没落单 ⇒ 审批闭环缺失 ⇒ 端到端不成立", flush=True)
                return 1
        else:
            fid = mcp_findings[0][0].get("finding_id")
            detail = mcp_findings[0][1]
            exp_fid, canonical = expected_finding_id(convo_id, MODEL_TOOL_NAME, TOOL_ARGS)
            rep.info(f"finding_id={fid}（detail.name={detail.get('name')!r} "
                     f"grant_key={detail.get('grant_key')!r} rule={detail.get('rule')!r}）")
            rep.info(f"派生口径诊断：Python 复刻 = {exp_fid} "
                     f"{'（与 CLI 一致 ⇒ finding_id 可由 (convo, 工具名, 参数) 派生）' if exp_fid == fid else '（与 CLI 不一致 ⇒ 仅诊断，不影响判定）'}")
            write_allow_once(data_dir / "neobot.db", fid)
            rep.step("E3 已写入一条 allow_once 决议（ledger.approval-decision）", True,
                     f"finding_id={fid}")
            # ── 第 2 轮：同 convo 重放 ⇒ 真放行 ⇒ 真调用 ──
            r2 = run_round(cli, data_dir, evidence, convo_id, "round2")
            rounds.append(r2)
            mode = "ledger"

    if mode == "bypass":
        rb = run_round(cli, data_dir, evidence, convo_id, "bypass", policy="bypass")
        rounds.append(rb)
    rep.info(f"Ask 那一关走法：{mode}"
             + ("（审批闭环：Ask 落单 → 写 allow_once 决议 → 同 convo 重放真放行）"
                if mode == "ledger" else
                "（档位 bypass：Ask 仍记审计，但 PolicyMode::executes 强制执行）"))

    # ── 三条断言 ──
    bodies = []
    for r in rounds:
        bodies.extend(r["bodies"])
    final_round = rounds[-1]
    rep.step("E4 每一轮 neobot run 都正常退出（rc=0）",
             all(r["rc"] == 0 for r in rounds),
             f"各轮 rc={[r['rc'] for r in rounds]}")

    # A1 模型收到的 tools[] 里有那个 MCP 工具
    hit = None
    for b in bodies:
        if MODEL_TOOL_NAME in tool_names_in_body(b):
            hit = b
            break
    rep.step("A1 MCP 工具进了模型收到的请求体（tools[] 里的 mcp__probe__echo）",
             hit is not None,
             f"请求体 {len(bodies)} 条；命中 {MODEL_TOOL_NAME}" if hit
             else f"请求体 {len(bodies)} 条；tools 名="
                  f"{tool_names_in_body(bodies[0]) if bodies else '（无请求体）'}")
    if hit is not None:
        entry = next(t for t in hit["tools"]
                     if (t.get("function") or {}).get("name") == MODEL_TOOL_NAME)
        params = (entry.get("function") or {}).get("parameters") or {}
        rep.step("A1b 该工具的入参 schema 已规范化（type/properties 骨架在）",
                 params.get("type") == "object" and isinstance(params.get("properties"), dict),
                 f"parameters={json.dumps(params, ensure_ascii=False)[:160]}")

    # ── E5（2026-10-21 吸收 OpenBot/OpenDots 的 governed MCP）：
    #    关停一个 MCP 工具 ⇒ ① 模型面里没有它（请求体 tools[]）
    #    ② 直接调用被拒（姿态说「在禁用名单里」，不是「不存在」）。
    #    这两格是**进程级**取证：单测只判纯函数，证明不了「请求体里真的没有」。
    calls_before = len(read_mcp_calls(mcp_log))
    patch_file = data_dir / "plugin_patch.json"
    patch_file.write_text(
        json.dumps([{"id": MODEL_TOOL_NAME, "disabled": True}], ensure_ascii=False),
        encoding="utf-8")
    r5 = run_round(cli, data_dir, evidence, convo_id, "round5-tool-disabled", policy="bypass")
    rounds.append(r5)
    names5 = [n for b in r5["bodies"] for n in tool_names_in_body(b)]
    rep.step("E5a 关停后请求体里没有该 MCP 工具（模型面剔除）",
             bool(r5["bodies"]) and not any(n == MODEL_TOOL_NAME for n in names5),
             f"本轮请求体 {len(r5['bodies'])} 条；tools 名={sorted(set(names5))[:12]}")
    # E5b 的判据用**真 MCP server 侧的调用次数**：被关停的工具**不得**被真调用。
    # （此前想用 CLI 日志里的拒绝文案做判据 —— 错：工具错误进的是**对话**，
    #   不进 CLI 的 stdout/stderr ⇒ 那个判据结构上不可能通过。）
    calls_after = len(read_mcp_calls(mcp_log))
    rep.step("E5b 关停后该工具没被真调用（server 侧调用次数没涨）",
             calls_after == calls_before,
             f"server tools/call 次数 {calls_before} → {calls_after}")
    # 复原（后续轮次若还有，别被这一格的状态污染）。
    try:
        patch_file.unlink()
    except OSError:
        pass

    # A2 MCP server 真被打到
    calls = read_mcp_calls(mcp_log)
    echo_calls = [c for c in calls if c.get("tool") == TOOL_NAME]
    rep.step("A2 真 MCP server 收到 tools/call（证据＝server 侧调用日志）",
             len(echo_calls) >= 1,
             f"tools/call 次数={len(echo_calls)}；日志={mcp_log.name}")
    if echo_calls:
        rep.step("A2b 入参与模型发出的一致",
                 echo_calls[0].get("arguments") == TOOL_ARGS,
                 f"args={echo_calls[0].get('arguments')}")

    # A3 模型收到了工具返回的文本
    got_text = None
    for b in bodies:
        for t in tool_message_texts(b):
            if ECHO_MARKER in t:
                got_text = t
                break
        if got_text:
            break
    rep.step("A3 模型收到了工具返回的文本（role=tool 消息含固定串）",
             got_text is not None,
             f"固定串={ECHO_MARKER!r}" + (f"；命中长度={len(got_text)}" if got_text else "；未命中"))
    # A3b 终局回答（assistant 的最后一句话）里也含该固定串 ⇒ 往返闭合。
    # 证据面：`neobot run` **不把回答打到 stdout**（stdout 只有
    #    `neobot run ok: status=…`）⇒ 落盘面是 steps 表的 `reply` 行。
    steps = read_steps(data_dir / "neobot.db")
    replies = [out for tool, _ok, out in steps if tool == "reply"]
    rep.step("A3b 终局回答里也含该固定串（steps 表 reply 行）",
             any(ECHO_MARKER in out for out in replies),
             f"reply 行 {len(replies)} 条；命中="
             f"{[out[:120] for out in replies if ECHO_MARKER in out][:1]}")
    rep.step("A3c 工具执行的落盘输出含该固定串（steps 表工具行）",
             any(ECHO_MARKER in out and tool != "reply" for tool, _ok, out in steps),
             f"工具行={[ (tool, out[:80]) for tool, _ok, out in steps if tool != 'reply' and ECHO_MARKER in out][:1]}")

    # ── A4（1.3）：MCP 返回的 image 块 ⇒ 真多模态部件进了**模型请求体** ──
    #
    # 判据是**进程级**的：读模型桩落盘的请求体（不是 agent 的自述），
    # 找 `{"type":"image_url","image_url":{"url":...}}` 部件，并核对它的
    # 载荷是 base64 data URL 且解码后与 mock server 给的那张 PNG 逐字节相等。
    img_urls = [u for b in bodies for u in image_urls_in_body(b)]
    hit_url = None
    for u in img_urls:
        if not u.startswith("data:image/png;base64,"):
            continue
        payload = u.split(",", 1)[1]
        try:
            raw = base64.b64decode(payload, validate=True)
        except Exception:
            continue
        if raw == MCP_IMAGE_PNG:
            hit_url = u
            break
    rep.step("A4 MCP 的 image 块进了模型请求体（image_url 部件 + base64 data URL）",
             hit_url is not None,
             (f"image_url 部件 {len(img_urls)} 个；载荷解码 {len(MCP_IMAGE_PNG)} 字节，"
              f"与 server 给的 PNG 逐字节相等；data URL 长度={len(hit_url)}")
             if hit_url else
             (f"请求体 {len(bodies)} 条里只找到 {len(img_urls)} 个 image_url 部件，"
              f"没有一个是 base64 data URL 且载荷等于那张 PNG"))
    if img_urls and hit_url is None:
        rep.info(f"image_url 样例：{img_urls[0][:80]!r}")

    # 附加取证（诊断）
    rep.info(f"最后一轮 rc={final_round['rc']}；日志={final_round['log_path']}")
    rep.info(f"最后一轮 stderr 尾：{(final_round['stderr'] or '')[-300:]!r}")
    if "mcp tool schemas primed" in (final_round["stderr"] or ""):
        rep.info("二进制确有 MCP 工具面握手（stderr 出现 `mcp tool schemas primed`）")

    bad = rep.failed()
    print(f"\n取证目录：{evidence}", flush=True)
    if bad:
        print(f"端到端红：{len(bad)} 条断言失败 ⇒ {[b[0] for b in bad]}", flush=True)
        return 1
    print("端到端全绿：MCP 工具进模型面 / 真被调用 / 返回文本真回模型", flush=True)
    return 0


# ───────────────────────── main ─────────────────────────

def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="neobot MCP 端到端验证门")
    ap.add_argument("--selftest", action="store_true",
                    help="只验夹具（mock server 起得来 / 桩形状 / mcp.json 生成）")
    ap.add_argument("--cli", default=None, help="neobot 二进制路径")
    ap.add_argument("--approval", choices=["auto", "ledger", "bypass"], default="auto",
                    help="Ask 那一关怎么过：auto=先试审批闭环(默认) / ledger=只审批闭环 / bypass=档位强放行")
    ap.add_argument("--evidence", default=None, help="取证目录（缺省=临时目录）")
    ap.add_argument("--no-build", action="store_true",
                    help="找不到二进制时不自动 cargo build（⇒ rc=2）")
    args = ap.parse_args(argv)
    if args.selftest:
        return selftest()
    return e2e(args)


if __name__ == "__main__":
    sys.exit(main())
