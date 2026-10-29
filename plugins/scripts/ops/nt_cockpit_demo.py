#!/usr/bin/env python3
"""nt_cockpit_demo.py — 驾驶舱演示台（CLI 快照 + 本地 UI 预览，一条命令看完两面）。

为什么不是 `scripts/demo.sh`（任务清单原写法）：
`docs/architecture/adrs/ADR-RUST-PYTHON-SEAM-2026-10-15.md` 的 L-Gate 行钉住
「Shell 只做 30 行内、只报告的门；**JSON 解析、HTTP ⇒ 升 Python**」。
本脚本要解析 `cockpit --json` 并起本地静态服务 ⇒ 按裁决落 Python stdlib，
放 `plugins/scripts/ops/`（与其余 ops 脚本同址），⛔ 不新开根目录 `scripts/`。

演示两面同源（这是本脚本要证明的事，也是 `NEOBOT-COCKPIT-PANELVIEW-2026-10-29.md` §3 的判据）：
  CLI  `neobot cockpit --json`  →  同一份 `nt_cockpit::snapshot()`  →  面板第 ⓪ 块

用法：
    python3 plugins/scripts/ops/nt_cockpit_demo.py                # 打印快照 + 生成预览文件（不起服务）
    python3 plugins/scripts/ops/nt_cockpit_demo.py --serve        # 外加本地 HTTP 预览（Ctrl-C 收）
    python3 plugins/scripts/ops/nt_cockpit_demo.py --convo ID     # 带该会话成本行
    python3 plugins/scripts/ops/nt_cockpit_demo.py --cli PATH     # 指定 neobot 二进制
    python3 plugins/scripts/ops/nt_cockpit_demo.py --selftest     # 合成快照夹具自证（不碰真库）

⛔ 本脚本不判「渲染对不对」：它只把真数据搬到浏览器能看的地方，判据仍是
   `nt_ui_contract.py --check --strict` 与人眼。报 PASS 比报东西更危险。
"""

import argparse
import http.server
import json
import os
import re
import socket
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))
CLI_DEFAULT = os.path.join(REPO, "target", "debug", "neobot")
PARTS = os.path.join(REPO, "desktop-ui", "parts")
PROTOTYPE = os.path.join(REPO, "desktop-ui", "prototype", "index.html")


def die(msg: str) -> None:
    print(f"[cockpit-demo] ⛔ {msg}", file=sys.stderr)
    raise SystemExit(1)


def run_cockpit(cli: str, convo: str | None) -> dict:
    if not os.path.isfile(cli):
        die(f"找不到 neobot 二进制：{cli}\n"
            f"  先编：cargo build -p neotrix-neobot --bin neobot（或用 --cli 指定）")
    cmd = [cli, "cockpit", "--json"]
    if convo:
        cmd += ["--convo", convo]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        die(f"`{' '.join(cmd)}` 退出 {p.returncode}：{(p.stderr or p.stdout).strip()[:300]}")
    try:
        return json.loads(p.stdout)
    except json.JSONDecodeError as e:
        die(f"CLI 输出不是 JSON（{e}）：{p.stdout[:200]!r}")


def render_text(snap: dict) -> str:
    """人读版：字段全部来自快照，⛔ 不补没测到的东西。"""
    gate = snap.get("gate") or {}
    lines = [
        f"交付门 {gate.get('state', '?')}"
        f"{'（' + '；'.join(gate.get('reasons') or []) + '）' if gate.get("reasons") else ''}",
        f"全清 {snap.get('all_clear')}",
    ]
    for b in snap.get("buckets") or []:
        lines.append(f"  [{b.get('id')}] {b.get('title')} = {b.get('count')}")
        for it in (b.get("items") or [])[:3]:
            lines.append(f"    - {it.get('title')} | {it.get('reason')}")
    for s in snap.get("stall") or []:
        lines.append(f"  空转：{s}")
    cost = snap.get("cost")
    if cost:
        unknown = f" + 未知 {cost.get('unmeasured_rows')} 轮" if cost.get("unmeasured_rows") else ""
        lines.append(f"  成本 ${cost.get('total_usd', 0):.4f} / {cost.get('turns')} 轮{unknown}")
    return "\n".join(lines)


def build_preview(snap: dict) -> str:
    """拼 prototype（parts 是唯一真源）→ 注入 panel_view 桩 → 写到临时文件。

    桩的载荷形状 = 壳侧 `panel_view_at` 第 ⓪ 块（`{"kind":"cockpit","snapshot":…}`），
    其余命令回空 ⇒ 界面走各自的「无数据」分支（不伪造别的块）。
    """
    r = subprocess.run(["sh", os.path.join(PARTS, "build-prototype.sh")],
                       capture_output=True, text=True)
    if r.returncode != 0:
        die(f"拼装失败：{(r.stderr or r.stdout).strip()[:300]}")
    if not os.path.isfile(PROTOTYPE):
        die(f"拼装后产物不存在：{PROTOTYPE}")
    html = open(PROTOTYPE, encoding="utf-8").read()
    blocks = [{"kind": "cockpit", "snapshot": snap}]
    stub = (
        "<script>\n"
        "window.__TAURI__ = { core: { invoke: async (c) => (c === \"panel_view\" ? "
        + json.dumps({"blocks": blocks})
        + " : (c === \"cockpit_snapshot\" ? "
        + json.dumps(snap)
        + " : (c === \"task_steps\" ? { steps: [] } : {}))) }, "
        "event: { listen: async () => (() => {}) }, window: {} };\n"
        "</script>\n"
    )
    idx = html.find("<script>")
    if idx < 0:
        die("产物里找不到 <script> ⇒ 桩无处可注入（产物形状变了，先看 nt_ui_contract）")
    out = html[:idx] + stub + html[idx:]
    fd, path = tempfile.mkstemp(prefix="nt-cockpit-demo-", suffix=".html", text=True)
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        fh.write(out)
    return path


def serve(path: str, port: int) -> None:
    d, f = os.path.split(path)
    os.chdir(d)
    with socket.socket() as s:
        if port == 0:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
    class Q(http.server.SimpleHTTPRequestHandler):
        def do_GET(self):  # noqa: N802
            self.path = "/" + f if self.path in ("/", "/index.html") else self.path
            return super().do_GET

        def log_message(self, *a):  # 静音访问日志
            pass

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", port), Q)
    print(f"[cockpit-demo] 预览 http://127.0.0.1:{port}/  （Ctrl-C 结束；文件 {path}）")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print("\n[cockpit-demo] 收")
    finally:
        srv.server_close()


def selftest() -> int:
    """合成夹具：证明 render/build 的形状判据**能红**（不是恒绿）。"""
    snap = {"gate": {"state": "yellow", "reasons": ["r1"]}, "all_clear": False,
            "buckets": [{"id": "needs_you", "title": "需要你", "count": 1,
                         "items": [{"title": "t", "reason": "because"}]},
                        {"id": "working", "title": "在做", "count": 0, "items": []}],
            "stall": ["s1"], "cost": {"total_usd": 0.5, "turns": 2, "unmeasured_rows": 1}}
    txt = render_text(snap)
    ok = True
    for want in ("交付门 yellow", "[needs_you] 需要你 = 1", "空转：s1", "未知 1 轮"):
        if want not in txt:
            print(f"[selftest] FAIL 人读版缺字段：{want}")
            ok = False
    # 死态：全零快照必须画出「需要你 = 0」而不是什么都没有（空盘也要可见）
    empty = {"gate": {"state": "green", "reasons": []}, "all_clear": True,
             "buckets": [{"id": "needs_you", "title": "需要你", "count": 0, "items": []}],
             "stall": []}
    t2 = render_text(empty)
    if "[needs_you] 需要你 = 0" not in t2:
        print("[selftest] FAIL 空桶未画出计数（会被读成坏了）")
        ok = False
    if not os.path.isfile(PROTOTYPE.replace("index.html", "")) and not os.path.isdir(
            os.path.dirname(PROTOTYPE)):
        print("[selftest] FAIL desktop-ui/prototype 目录不存在")
        ok = False
    print("[selftest] ✅ 全部判对" if ok else "[selftest] ⛔ 见上")
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--serve", action="store_true", help="起本地 HTTP 预览")
    ap.add_argument("--convo", help="带该会话成本行")
    ap.add_argument("--cli", default=CLI_DEFAULT, help="neobot 二进制路径")
    ap.add_argument("--port", type=int, default=0, help="预览端口（0=自动）")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    snap = run_cockpit(a.cli, a.convo)
    print(render_text(snap))
    path = build_preview(snap)
    print(f"[cockpit-demo] 预览文件：{path}")
    print("  浏览器打开即可看到驾驶舱块（数据 = 上面 CLI 同一份快照）")
    if a.serve:
        serve(path, a.port)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
