#!/usr/bin/env python3
"""desktop-ui 能力 ACL 门（2026-10-19 立，随 R4 CI 接线）。

判据（消费**生成物**，不是源码存在性 —— 「有源文件」≠「ACL 装进产物」）：
  `desktop-ui/gen/schemas/capabilities.json`（tauri-build build script 产出）必须
  ① 存在；② 非空 `{}`；③ 权限表含 `core:*`（chat 流式依赖 core:event 的
  listen/emit；`core:default` 已含）。

为什么存在：2026-10-19 实测根因链 —— 无 `desktop-ui/capabilities/default.json`
⇒ 生成物 `{}` ⇒ `plugin:event|listen` 被 ACL 拒 ⇒ 前端 `await listen()` 拒绝
⇒ **发送链路整条静默死**（无状态文案 / 无 invoke / 零 DB 行）。本门把该判据
固化进 CI；⛔ 自证可失败：`--selftest` 用合成夹具证明「空表 / 缺 core / 坏 JSON
判红，正常表判绿」两态都必须判对。

用法：
  python3 plugins/scripts/ops/check-desktop-capabilities.py             # 查真产物
  python3 plugins/scripts/ops/check-desktop-capabilities.py --selftest  # 自证两态
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

REAL = (
    Path(__file__).resolve().parents[3]
    / "desktop-ui"
    / "gen"
    / "schemas"
    / "capabilities.json"
)


def judge(text: str) -> str | None:
    """返回 None = 过；否则返回失败原因（单一判据真身：真产物与 selftest 共用）。"""
    try:
        d = json.loads(text)
    except json.JSONDecodeError as e:
        return f"不是合法 JSON: {e}"
    if not isinstance(d, dict) or not d:
        return (
            "capabilities 为空 {}：ACL 将拒绝 event.listen —— "
            "2026-10-19 P0 根因（发送链路静默死）"
        )
    perms = sorted(
        {
            p
            for cap in d.values()
            if isinstance(cap, dict)
            for p in cap.get("permissions", [])
        }
    )
    if not any(p == "core:default" or p.startswith("core:") for p in perms):
        return f"capabilities 权限表无 core:*：{perms} —— event.listen 仍会被 ACL 拒"
    return None


def selftest() -> int:
    fixtures = [
        ('{}', "空表", True),
        (
            '{"default": {"windows": ["main"], "permissions": ["shell:allow-open"]}}',
            "表非空但缺 core:*",
            True,
        ),
        ("not json at all", "坏 JSON", True),
        (
            '{"default": {"identifier": "default", "windows": ["main"], '
            '"permissions": ["core:default"]}}',
            "正常表",
            False,
        ),
    ]
    rc = 0
    for text, name, want_red in fixtures:
        reason = judge(text)
        is_red = reason is not None
        ok = is_red == want_red
        verdict = "RED" if is_red else "GREEN"
        mark = "✓" if ok else "❌ 门失效/误报"
        print(f"selftest: [{name}] ⇒ {verdict} {mark} — {reason or 'ok'}")
        rc |= 0 if ok else 1
    print("SELFTEST PASS" if rc == 0 else "SELFTEST FAIL")
    return rc


def main() -> int:
    if "--selftest" in sys.argv[1:]:
        return selftest()
    if not REAL.exists():
        print(f"⛔ 生成物缺失：{REAL}")
        print("   （tauri-build 未跑或未产出 ⇒ CI 里本检查应在 `cargo build` 之后）")
        return 1
    reason = judge(REAL.read_text())
    if reason:
        print(f"FAIL: {reason}")
        return 1
    d = json.loads(REAL.read_text())
    perms = sorted(
        {p for cap in d.values() if isinstance(cap, dict) for p in cap.get("permissions", [])}
    )
    print(f"PASS: capabilities ACL 就位（{len(d)} capability, perms={perms}）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
