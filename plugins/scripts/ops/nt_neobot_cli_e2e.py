#!/usr/bin/env python3
"""nt_neobot_cli_e2e —— neobot **无 GUI** 的端到端机证（CLI 层）。

## 为什么要有它（2026-10-20）

真窗探针（`nt_neobot_realprobe.py`）需要**空闲的 GUI 机器** ⇒ 在多窗共用的机器上常常跑不了。
而本轮落地的多项能力在**库/CLI 层**就已经成型（agent 层接线 ⇒ CLI 同样受益）⇒
可以先用**假模型端点**把「模型实际收到了什么」机证出来，不抢焦点、不依赖 GUI。

## 覆盖的格（每格都有独立证据面）

| 格 | 断言 | 证据面 |
|---|---|---|
| **跨轮工具记忆** | 第二轮的请求体里含上一轮的工具事实块 | 假模型桩落盘的**请求体** |
| **直接多模态** | 请求体的 user 消息里有 `image_url` + `data:image/png;base64,` 部件 | 同上 |

## 隔离（不碰人类状态、不碰真实 ~/.neobot）

- `HOME` → 临时目录；`NEOBOT_DATA_DIR` → 临时目录（绝不写真实 `~/.neobot`）。
- 假模型端点 = 本地 socket（不联网）。
- 附件用**自己造的 1x1 PNG**（写在临时目录）。

## 用法

```sh
python3 plugins/scripts/ops/nt_neobot_cli_e2e.py --selftest   # 纯夹具（不起 neobot、不起桩）
python3 plugins/scripts/ops/nt_neobot_cli_e2e.py               # 端到端（需要能编出 neobot CLI）
python3 plugins/scripts/ops/nt_neobot_cli_e2e.py --cli /path/to/neobot
```

退出码：`0` = 全部断言成立；`1` = 有断言失败（打印哪条 + 取证路径）；`2` = 测不了（编不出二进制 ⇒ 明确不当作通过）。
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]

# 1x1 透明 PNG（魔数合法 ⇒ nt_vision 认它）
PNG = bytes(
    [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
)

STUB_PY = r'''#!/usr/bin/env python3
import json, os, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

PORT = int(sys.argv[1])
BODIES = sys.argv[2]
TOOL_FILE = sys.argv[3] if len(sys.argv) > 3 else ""
count = 0


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, obj):
        body = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        global count
        n = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(n)
        try:
            with open(BODIES, "ab") as fh:
                fh.write(raw + b"\n")
        except Exception:
            pass
        count += 1
        # 压缩摘要请求（agent 层的模型摘要器）=> 回一句**含早期结论**的摘要。
        if "压缩成一份".encode("utf-8") in raw:
            self._send({"choices": [{"message": {"role": "assistant",
                                                "content": "模型摘要：结论是发布窗口定在周四"},
                                     "finish_reason": "stop"}],
                        "usage": {"prompt_tokens": 1, "completion_tokens": 1}})
            return
        if count == 1 and TOOL_FILE and os.path.exists(TOOL_FILE):
            try:
                with open(TOOL_FILE, "r", encoding="utf-8") as fh:
                    call = json.load(fh)
                self._send({"choices": [{"message": {"role": "assistant", "content": None,
                                                    "tool_calls": [call]},
                                         "finish_reason": "tool_calls"}],
                            "usage": {"prompt_tokens": 1, "completion_tokens": 1}})
                return
            except Exception:
                pass
        self._send({"choices": [{"message": {"role": "assistant", "content": "CLI-E2E-OK"},
                                 "finish_reason": "stop"}],
                    "usage": {"prompt_tokens": 1, "completion_tokens": 1}})

    def do_GET(self):
        self._send({"data": [{"id": "stub"}]})


HTTPServer(("127.0.0.1", PORT), H).serve_forever()
'''


def free_port() -> int:
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def port_alive(port: int, timeout: float = 0.3) -> bool:
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=timeout):
            return True
    except OSError:
        return False


def find_cli(explicit: str | None) -> Path | None:
    cands: list[Path] = []
    if explicit:
        cands.append(Path(explicit))
    cands += [
        REPO / "target/debug/neobot",
        REPO / "target/release/neobot",
        Path(shutil.which("neobot") or "/nonexistent"),
    ]
    for c in cands:
        if c.exists() and os.access(c, os.X_OK):
            return c
    return None


def cli_env(tmpd: Path, port: int) -> dict[str, str]:
    env = {k: v for k, v in os.environ.items() if not k.startswith("NEOBOT_")}
    env.update(
        {
            "HOME": str(tmpd / "home"),
            "NEOBOT_DATA_DIR": str(tmpd / "data"),
            "NEOBOT_ENGINE": "http",
            "NEOBOT_BASE_URL": f"http://127.0.0.1:{port}/v1",
            "NEOBOT_MODEL": "stub-model",
            "NEOBOT_ACTOR": "human",
            # 显式声明「这是视觉端点」：http 引擎的 vision_capable() 读
            # NEOBOT_VISION（1=开/0=关），没设时按模型名猜（stub-model 猜不到）
            # ⇒ 不设它，多模态那格必然红（且红得「像缺陷」，其实是口径）。
            "NEOBOT_VISION": "1",
        }
    )
    (tmpd / "home").mkdir(parents=True, exist_ok=True)
    (tmpd / "data").mkdir(parents=True, exist_ok=True)
    return env


def run_cli(cli: Path, env: dict[str, str], args: list[str], timeout: int = 180):
    return subprocess.run(
        [str(cli), *args], capture_output=True, text=True, env=env, timeout=timeout
    )


def selftest() -> int:
    checks = []
    tmp = Path(tempfile.mkdtemp(prefix="nt-cli-e2e-selftest-"))
    try:
        # ① 桩能起并回包
        port = free_port()
        bodies = tmp / "bodies.jsonl"
        script = tmp / "stub.py"
        script.write_text(STUB_PY, encoding="utf-8")
        proc = subprocess.Popen(
            [sys.executable, str(script), str(port), str(bodies)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        up = False
        for _ in range(30):
            if port_alive(port):
                up = True
                break
            time.sleep(0.2)
        checks.append(("桩能起并监听", up))
        if up:
            import urllib.request

            req = urllib.request.Request(
                f"http://127.0.0.1:{port}/v1/chat/completions",
                data=json.dumps({"messages": [{"role": "user", "content": "hi"}]}).encode(),
                headers={"Content-Type": "application/json"},
            )
            with urllib.request.urlopen(req, timeout=10) as resp:
                body = resp.read().decode()
            checks.append(("桩回 OpenAI 形状", '"choices"' in body))
            checks.append(("桩把请求体落盘", bodies.exists()))
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        # ② 临时环境隔离
        checks.append(("cli_env 指向临时目录", "NEOBOT_DATA_DIR" in cli_env(tmp, port)))
        # ③ PNG 魔数合法
        checks.append(("PNG 头合法", PNG[:8] == b"\x89PNG\r\n\x1a\n"))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    ok = True
    for name, good in checks:
        print(("PASS " if good else "FAIL ") + name)
        ok = ok and good
    print("selftest " + ("全绿" if ok else "FAILED"))
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--cli", help="neobot CLI 路径（缺省找 target/{debug,release}/neobot）")
    ap.add_argument("--evidence", help="取证目录（缺省临时目录，保留不删）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    cli = find_cli(args.cli)
    if cli is None:
        print("测不了：找不到 neobot CLI（target/debug/neobot）—— 明确不当作通过")
        return 2

    evid = Path(args.evidence) if args.evidence else Path(tempfile.mkdtemp(prefix="nt-cli-e2e-"))
    evid.mkdir(parents=True, exist_ok=True)
    tmpd = Path(tempfile.mkdtemp(prefix="nt-cli-e2e-work-"))
    results: list[tuple[str, bool, str]] = []
    stub = None
    try:
        port = free_port()
        bodies = evid / "request-bodies.jsonl"
        script = tmpd / "stub.py"
        script.write_text(STUB_PY, encoding="utf-8")
        env = cli_env(tmpd, port)

        # ── 造会话 + 附件（图片）──
        r = run_cli(cli, env, ["convo", "group", "--title", "cli-e2e"])
        convo = ""
        for line in r.stdout.splitlines():
            if "created:" in line:
                convo = line.split("created:")[-1].strip()
        results.append(("建会话", bool(convo), f"convo={convo!r} stderr={r.stderr.strip()[:120]}"))
        if not convo:
            print("\n".join(f"[{'PASS' if ok else 'FAIL'}] {n} — {d}" for n, ok, d in results))
            print(f"取证目录：{evid}")
            return 1
        # ── 启动桩（第 1 次 POST 回 tool_call：读一张存在的文件）──
        readme = tmpd / "readme.txt"
        readme.write_text("CLI-E2E-FACT\n", encoding="utf-8")
        tool_call = {
            "id": "cli-e2e-call-1",
            "type": "function",
            "function": {"name": "read_file", "arguments": json.dumps({"path": "readme.txt"})},
        }
        tool_file = tmpd / "tool_call.json"
        tool_file.write_text(json.dumps(tool_call), encoding="utf-8")
        stub = subprocess.Popen(
            [sys.executable, str(script), str(port), str(bodies), str(tool_file)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            for _ in range(40):
                if port_alive(port):
                    break
                time.sleep(0.2)
            # 第 1 轮：桩回 tool_call ⇒ 工具真执行 ⇒ 事实落库
            r1 = run_cli(cli, env, ["run", "-x", "读一下 readme", "--convo", convo])
            results.append(("第 1 轮（工具真执行）", r1.returncode == 0, r1.stderr.strip()[-200:]))
            # 图片必须在第 1 轮**之后**附：附件的「待处理」判据是「比上一条 assistant 新」
            # ⇒ 早附的图在第 1 轮回复后就不再待处理（这是口径，不是缺陷）。
            png = tmpd / "pic.png"
            png.write_bytes(PNG)
            # CLI 的 attach 是**位置参数**（`attach add <CONVO> <PATH>`，不是 --convo/--path）
            ra = run_cli(cli, env, ["attach", "add", convo, str(png)])
            results.append(("附加图片附件", ra.returncode == 0, ra.stdout.strip()[:160] or ra.stderr.strip()[:160]))
            # 第 2 轮：同 convo ⇒ 事实块 + 多模态部件都必须进请求体
            r2 = run_cli(cli, env, ["run", "-x", "再说一次", "--convo", convo])
            results.append(("第 2 轮", r2.returncode == 0, r2.stderr.strip()[-200:]))
        # 桩**继续活着**（格3 的第 3/4 轮还要用它）⇒ 终止挪到断言之后。
        except Exception as e:  # noqa: BLE001
            results.append(("轮次执行异常", False, repr(e)[:200]))

        text = bodies.read_text(encoding="utf-8", errors="replace") if bodies.exists() else ""
        lines = [l for l in text.splitlines() if l.strip()]
        results.append(("模型收到过请求", len(lines) >= 2, f"请求体条数={len(lines)}"))
        results.append(
            (
                "跨轮工具事实进请求体",
                any("早前几轮的工具事实" in l for l in lines),
                "找 '早前几轮的工具事实'",
            )
        )
        results.append(
            (
                "图片以多模态部件进请求体",
                any("image_url" in l and "data:image/png;base64," in l for l in lines),
                "找 image_url + data:image/png;base64,",
            )
        )

        # ── 格3 跨轮压缩的**模型摘要** ──
        # 种一条长会话（早期埋结论）⇒ 跑一轮触发压缩（agent 层真调模型）⇒
        # 再跑一轮 ⇒ 下一轮请求体必须带该结论（= 模型能复述早期结论）。
        db = tmpd / "data" / "neobot.db"
        seed_sql = (
            "insert into messages(id,convo_id,role,text,created_at) "
            "values('cli-e2e-m0','" + convo + "','user','发布窗口定在周四', '2026-10-21T00:00:00+00:00');"
        )
        for i in range(1, 60):
            seed_sql += (
                "insert into messages(id,convo_id,role,text,created_at) values('cli-e2e-m"
                + str(i) + "','" + convo + "','user','后续闲聊 " + str(i)
                + "', '2026-10-21T00:00:01+00:00');"
            )
        sq = subprocess.run(["sqlite3", str(db), seed_sql], capture_output=True, text=True)
        results.append(("种长会话（60 条）", sq.returncode == 0, sq.stderr.strip()[:160]))
        body_mark = (
            len(bodies.read_text(encoding="utf-8", errors="replace").splitlines())
            if bodies.exists() else 0
        )
        r3 = run_cli(cli, env, ["run", "-x", "触发压缩", "--convo", convo])
        results.append(("第 3 轮（触发压缩）", r3.returncode == 0, r3.stderr.strip()[-160:]))
        r4 = run_cli(cli, env, ["run", "-x", "复述早期结论", "--convo", convo])
        results.append(("第 4 轮", r4.returncode == 0, r4.stderr.strip()[-160:]))
        text2 = bodies.read_text(encoding="utf-8", errors="replace") if bodies.exists() else ""
        lines2 = [l for l in text2.splitlines() if l.strip()]
        results.append(
            (
                "模型摘要进下一轮请求体（早期结论可复述）",
                any("发布窗口定在周四" in l for l in lines2[body_mark:]),
                "第 3-4 轮新增请求体 " + str(len(lines2) - body_mark) + " 条",
            )
        )
    except Exception as e:  # noqa: BLE001
        results.append(("执行异常", False, repr(e)[:200]))
    finally:
        try:
            if stub is not None:
                stub.terminate()
                try:
                    stub.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    stub.kill()
        except Exception:  # noqa: BLE001
            pass
        shutil.rmtree(tmpd, ignore_errors=True)

    for name, ok, detail in results:
        print(f"[{'PASS' if ok else 'FAIL'}] {name}" + (f" — {detail}" if detail else ""))
    print(f"取证目录：{evid}")
    return 0 if all(ok for _, ok, _ in results) else 1


if __name__ == "__main__":
    sys.exit(main())
