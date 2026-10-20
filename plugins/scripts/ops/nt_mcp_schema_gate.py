#!/usr/bin/env python3
"""nt_mcp_schema_gate.py — tools/list 快照漂移门【已接线 2026-10-19】（来源：xerj 吸收）

模式出处: xerj（schema 自 live tools/list 生成、永不手写、快照入仓、门比对）。

接线状态（2026-10-19 夜）：本文件头原为「机制就绪 · 未接线（2026-10-19, T3）」——
该侦察在其写入时点（11:16 前）成立（当时 mcp_protocol 生产注册表为空 /
acp.rs 的 run_stdio 无启动方 / 唯一活面是 neobot 内部能力面）；当天后续批次使
条件齐备（`ada36d5de` 14:32 真 stdio MCP 宿主 + opencode 生产接线；`be46cb076`
21:00 工具面 2→5）⇒ 本轮接线（原「三步挂载」已执行）：
  - 快照入仓：config/mcp-tools-snapshot.json（只经 --dump 从 live 生成，永不手写）；
  - 门壳：plugins/scripts/check-mcp-schema.sh（--check / --dump / --selftest）；
  - 取样器：plugins/scripts/ops/nt_mcp_live_frames.sh（initialize+tools/list 帧，HOME 隔离）；
  - 元门：gate-registry.tsv 行 = injectable · Q1b 探针（--selftest）。门壳刻意不含
    元门 Q2 探测关键字（二字连字符+strict 形式）：真判需已构建的 neotrix 二进制，而
    Q2 语境（ci check job）无二进制 ⇒ 主循环口径会让 Q2 判「恒红」（同
    check-merge-ready 的窗口错配 / cas-store 族 Q1b 形态）；
  - CI：ci.yml test job 显式两步（selftest + --check，T2 后二进制在位，3 OS）
    + lib 层单测 `tools_list_matches_committed_snapshot`（cargo xl 日循环 + CI 全量档）。

用法（`--live` 必须最后给，REMAINDER 吞参数）:
  python3 nt_mcp_schema_gate.py --selftest
  python3 nt_mcp_schema_gate.py --dump   --snapshot <file.json> --live <cmd> [args...]
  python3 nt_mcp_schema_gate.py --check  --snapshot <file.json> --live <cmd> [args...]

退出码: --check 漂移=1 · --selftest 机理不成立=1 · 一致/成功=0 · 用法=2
"""

from __future__ import annotations

import argparse
import difflib
import json
import subprocess
import sys

# Windows 控制台默认编码是 cp1252（GitHub windows runner 实测），本脚本输出
# ✓/✗/中文会在 print 时抛 UnicodeEncodeError ⇒ 门在 Windows 上"崩"而非判红。
# 统一把 stdout/stderr 切 UTF-8（Python < 3.7 无 reconfigure 则忽略）。
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")  # type: ignore[attr-defined]
    except Exception:
        pass


def normalize(raw) -> dict:
    """tools/list 归一化：{"result":{"tools":[...]}} / {"tools":[...]} / [...] 三形态。

    归一化 = 工具按 name 排序 + 保留**官方 Tool 契约字段**：
      name / description / input_schema（inputSchema 别名归一）/
      title / output_schema（outputSchema 别名归一）/ annotations / _meta。
    其余未知字段仍丢弃（实现噪音）。
    `_meta` 只放**稳定**元数据（如 ui.resourceUri / visibility）；时间戳/随机 id 会令门 flapping。
    resources/list 不在本门覆盖面：server capabilities 目前仅 {"tools":{}}（无 resources 发布面）；
       待 nt_mcp_server 增 resources 能力时，先加 live 帧 + 独立快照面再扩门（勿加恒红检查）。
    2026-10-20 双侧口径对齐：Rust e2e（nt_mcp_server.rs 的 `normalize_tools`）已同扩至
       name/description/input_schema + title/output_schema/annotations/_meta（别名归一；
       null 跳过与 `is not None` 同义；单测 normalize_tools_keeps_official_extended_fields 钉住）。
       新增发布字段或 resources/list 能力时，仍须两侧同批扩 + `--dump` 快照随提交。
    """
    data = raw
    if isinstance(data, dict) and "result" in data:
        data = data["result"]
    if isinstance(data, dict):
        tools = data.get("tools")
    elif isinstance(data, list):
        tools = data
    else:
        raise ValueError("无法识别的 tools/list 形态")
    if not isinstance(tools, list):
        raise ValueError("tools 不是列表")
    out = []
    for t in tools:
        if not isinstance(t, dict) or "name" not in t:
            raise ValueError(f"工具条目缺 name: {t!r}")
        item = {"name": t["name"], "description": t.get("description", "")}
        schema = t.get("input_schema", t.get("inputSchema"))
        if schema is not None:
            item["input_schema"] = schema
        out_schema = t.get("outputSchema", t.get("output_schema"))
        if out_schema is not None:
            item["output_schema"] = out_schema
        for key in ("title", "annotations", "_meta"):
            if key in t:
                item[key] = t[key]
        out.append(item)
    out.sort(key=lambda x: x["name"])
    return {"tools": out}


def canonical(norm: dict) -> str:
    return json.dumps(norm, ensure_ascii=False, sort_keys=True, indent=2)


def run_live(cmd: list) -> dict:
    """运行 live 命令，取 stdout 中最后一个可解析的 tools/list JSON。"""
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    if p.returncode != 0:
        raise SystemExit(
            f"[nt_mcp_schema_gate] live 命令失败 rc={p.returncode}: {p.stderr[:400]}"
        )
    text = p.stdout.strip()
    candidates = [text] + [ln for ln in text.splitlines() if ln.strip()]
    for c in reversed(candidates):
        try:
            return normalize(json.loads(c))
        except (ValueError, json.JSONDecodeError):
            continue
    raise SystemExit("[nt_mcp_schema_gate] live 输出中找不到可解析的 tools/list JSON")


def check(snapshot_path: str, live_cmd: list) -> int:
    with open(snapshot_path, encoding="utf-8") as f:
        snap = canonical(normalize(json.load(f)))
    live = canonical(run_live(live_cmd))
    if snap == live:
        print("[nt_mcp_schema_gate] ✓ 快照与 live 一致")
        return 0
    print("[nt_mcp_schema_gate] ✗ 漂移（snapshot vs live）:")
    for line in difflib.unified_diff(
        snap.splitlines(), live.splitlines(),
        fromfile="snapshot", tofile="live", lineterm="",
    ):
        print(line)
    return 1


def dump(snapshot_path: str, live_cmd: list) -> int:
    norm = run_live(live_cmd)
    text = canonical(norm)
    old = None
    try:
        with open(snapshot_path, encoding="utf-8") as f:
            old = f.read()
    except FileNotFoundError:
        pass
    if old == text:
        print(f"[nt_mcp_schema_gate] = 快照无变化: {snapshot_path}")
        return 0
    with open(snapshot_path, "w", encoding="utf-8") as f:
        f.write(text + "\n")
    verb = "更新" if old is not None else "写入"
    print(f"[nt_mcp_schema_gate] ✓ 快照已{verb}: {snapshot_path}")
    return 0


def selftest() -> int:
    """端到端双态自证：活（一致）必须绿、死（三类漂移）必须红。

    走完整链路（临时快照文件 → check() → 退出码），而非只测比较函数 ——
    门须先证明**自己会失败**（repo 纪律：报 PASS 比报东西更危险）。
    """
    import os
    import tempfile

    base = {
        "tools": [
            {
                "name": "add",
                "description": "Adds two numbers",
                "input_schema": {
                    "type": "object",
                    "properties": {"a": {"type": "number"}, "b": {"type": "number"}},
                    "required": ["a", "b"],
                },
            },
            {"name": "echo", "description": "Echo input", "input_schema": {"type": "object"}},
        ]
    }

    def live_cmd_for(obj: dict) -> list:
        code = "import sys,json; sys.stdout.write(json.dumps(%r))" % (obj,)
        return [sys.executable, "-c", code]

    def run_check(snapshot_obj: dict, live_obj: dict) -> int:
        with tempfile.TemporaryDirectory() as td:
            snap_path = os.path.join(td, "snap.json")
            with open(snap_path, "w", encoding="utf-8") as f:
                json.dump(snapshot_obj, f)
            return check(snap_path, live_cmd_for(live_obj))

    missing = json.loads(json.dumps(base))
    missing["tools"] = missing["tools"][:1]
    extra = json.loads(json.dumps(base))
    extra["tools"].append({"name": "delete_file", "description": "New tool"})
    drift = json.loads(json.dumps(base))
    drift["tools"][0]["input_schema"]["required"] = ["a"]
    renamed = json.loads(json.dumps(base))
    renamed["tools"][1]["description"] = "Echo."

    # 官方 Tool 契约字段（title/outputSchema/annotations/_meta）必须进快照面 ——
    # 否则发布面新增这些字段时门会静默通过（静默丢字段 = 门形同虚设）。
    meta_live = json.loads(json.dumps(base))
    meta_live["tools"][0]["_meta"] = {
        "ui": {"resourceUri": "ui://x", "visibility": ["user"]}
    }
    annotations = json.loads(json.dumps(base))
    annotations["tools"][1]["annotations"] = {"readOnlyHint": True}
    annotations_drift = json.loads(json.dumps(annotations))
    annotations_drift["tools"][1]["annotations"]["readOnlyHint"] = False
    out_schema = json.loads(json.dumps(base))
    out_schema["tools"][0]["outputSchema"] = {"type": "object"}
    out_schema_drift = json.loads(json.dumps(out_schema))
    out_schema_drift["tools"][0]["outputSchema"] = {"type": "string"}
    title_drift = json.loads(json.dumps(base))
    title_drift["tools"][1]["title"] = "Echo Tool"

    cases = [
        ("live-identical", base, base, 0),
        ("dead-missing-tool", base, missing, 1),
        ("dead-extra-tool", base, extra, 1),
        ("dead-schema-drift", base, drift, 1),
        ("dead-description-drift", base, renamed, 1),
        ("live-meta-identical", meta_live, meta_live, 0),
        ("dead-meta-drift", base, meta_live, 1),
        ("dead-annotations-drift", annotations, annotations_drift, 1),
        ("dead-output-schema-drift", out_schema, out_schema_drift, 1),
        ("dead-title-drift", base, title_drift, 1),
    ]
    failed = 0
    for name, snap_obj, live_obj, want_rc in cases:
        rc = run_check(snap_obj, live_obj)
        ok = rc == want_rc
        failed += 0 if ok else 1
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}: rc={rc} want={want_rc}")

    # 归一化视角单查：JSON-RPC 包装形态与裸形态等价（否则门会永远误报漂移）
    wrapped = {"result": json.loads(json.dumps(base))}
    norm_ok = canonical(normalize(wrapped)) == canonical(normalize(base))
    failed += 0 if norm_ok else 1
    print(f"  [{'PASS' if norm_ok else 'FAIL'}] normalize-jsonrpc-equivalence")

    # _meta 必须真被保留（两侧同丢会令 live-meta-identical 假绿）
    meta_kept = "_meta" in canonical(normalize(meta_live))
    failed += 0 if meta_kept else 1
    print(f"  [{'PASS' if meta_kept else 'FAIL'}] normalize-keeps-meta")

    # outputSchema / output_schema 别名等价（同 inputSchema：同一语义两种写法不得互判漂移）
    alias_a = json.loads(json.dumps(base))
    alias_a["tools"][0]["outputSchema"] = {"type": "object"}
    alias_b = json.loads(json.dumps(base))
    alias_b["tools"][0]["output_schema"] = {"type": "object"}
    alias_ok = canonical(normalize(alias_a)) == canonical(normalize(alias_b))
    failed += 0 if alias_ok else 1
    print(f"  [{'PASS' if alias_ok else 'FAIL'}] normalize-output-schema-alias")

    if failed:
        print(f"[nt_mcp_schema_gate] ✗ selftest 失败 {failed} 组 —— 门自身机理不成立")
        return 1
    print("[nt_mcp_schema_gate] ✓ selftest 通过（活绿 · 死红十类 · 归一化等价/别名/_meta 保留）")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(add_help=True)
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--dump", action="store_true")
    ap.add_argument("--snapshot")
    ap.add_argument("--live", nargs=argparse.REMAINDER, help="live 命令（必须最后给）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()
    if args.check or args.dump:
        if not args.snapshot or not args.live:
            ap.error("--check/--dump 需要 --snapshot <file> 且 --live <cmd...>（--live 最后）")
        return check(args.snapshot, args.live) if args.check else dump(args.snapshot, args.live)
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
