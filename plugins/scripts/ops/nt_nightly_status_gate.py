#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_nightly_status_gate.py —— 夜间真窗 e2e 的状态门（红了不许只躺在文件里）

## 为什么要有它（缺口在哪）

夜间真窗 e2e 的跑法脚本（`plugins/scripts/ops/nt_neobot_nightly.sh`）已经会：
无论成败都留下 `status.json` / `status.md` / `report.md`，失败还写 `TODO-ITEM.md` 草稿。
但**「失败进 TODO 而不是静默」只做了一半** —— 失败结论**只落在文件里**，
没有任何进程/门去读它 ⇒ 一个红了的夜晚可以静静躺在 `~/.neobot-nightly/status.json` 里没人看见。

本门就是那个读者：读 `status.json` ⇒ 按结论给退出码
- `outcome == "pass"` ⇒ rc=0（真过）
- 其他任何结论（fail / skipped_* / unknown / check_only）⇒ **rc=1**（不是过）
- 读不到 / JSON 坏 ⇒ **rc=2**（判据没生效，不许当绿）

⛔ `check_only`（只查状态）**不算过** —— 它自己就写着「不是过也不是红」。

## 用法

    python3 plugins/scripts/ops/nt_nightly_status_gate.py                     # 读默认位置
    python3 plugins/scripts/ops/nt_nightly_status_gate.py --status-dir DIR     # 指定目录
    python3 plugins/scripts/ops/nt_nightly_status_gate.py --selftest           # 合成夹具自证

## 退出码

    0 = 上一轮是 pass
    1 = 上一轮不是 pass（红了/跳过了/只查了状态）⇒ 门判红
    2 = 判据没生效（没有 status.json / JSON 坏 / 用法错）⇒ 宁可红，不许假绿
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

EXIT_PASS = 0
EXIT_NOT_PASS = 1
EXIT_NO_JUDGEMENT = 2

DEFAULT_DIR = Path(os.environ.get("NEOBOT_NIGHTLY_DIR", Path.home() / ".neobot-nightly"))


def judge(status_path: Path) -> tuple[int, str]:
    """读状态文件 ⇒ (退出码, 说明)。判据：只有 outcome=pass 才算过。"""
    if not status_path.is_file():
        return EXIT_NO_JUDGEMENT, f"没有状态文件：{status_path}（没跑过，不是「过」）"
    try:
        data = json.loads(status_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as err:
        return EXIT_NO_JUDGEMENT, f"状态文件读不了/坏了：{status_path}（{err}）"
    if not isinstance(data, dict):
        return EXIT_NO_JUDGEMENT, f"状态文件不是对象：{status_path}"
    outcome = str(data.get("outcome", "")).strip()
    at = str(data.get("at", "")).strip()
    detail = str(data.get("detail", "")).strip()
    rc = data.get("rc")
    if not outcome:
        return EXIT_NO_JUDGEMENT, f"状态文件没有 outcome 字段：{status_path}"
    if outcome == "pass":
        return EXIT_PASS, f"上一轮通过（at={at or '未知'}）"
    return EXIT_NOT_PASS, (
        f"上一轮不是 pass：outcome={outcome}"
        f"（rc={rc}，at={at or '未知'}）"
        + (f"；detail={detail}" if detail else "")
        + f"；文件：{status_path}"
    )


def selftest() -> int:
    """合成夹具：活态/死态/没跑过/坏文件/只查状态 五态。"""
    import tempfile

    cases = [
        ("活态：outcome=pass ⇒ rc=0", {"outcome": "pass", "rc": 0, "at": "2026-10-21T03:17:00Z"}, 0),
        ("死态：outcome=fail ⇒ rc=1", {"outcome": "fail", "rc": 1, "detail": "断言失败"}, 1),
        ("死态：outcome=skipped_out_of_window ⇒ rc=1", {"outcome": "skipped_out_of_window", "rc": 0}, 1),
        ("死态：outcome=check_only ⇒ rc=1（只查状态不算过）", {"outcome": "check_only", "rc": 0}, 1),
        ("判据未生效：没有 outcome 字段 ⇒ rc=2", {"rc": 0}, 2),
    ]
    fails = 0
    with tempfile.TemporaryDirectory(prefix="nt-nightly-gate-") as tmp:
        root = Path(tmp)
        # 死态：文件不存在
        code, msg = judge(root / "missing.json")
        if code == EXIT_NO_JUDGEMENT:
            print(f"[selftest] PASS 判据未生效：文件不存在 ⇒ rc={code}（实得 {msg[:40]}）")
        else:
            fails += 1
            print(f"[selftest] FAIL 文件不存在竟判成 rc={code}")
        # 死态：JSON 坏
        broken = root / "broken.json"
        broken.write_text("{not json", encoding="utf-8")
        code, msg = judge(broken)
        if code == EXIT_NO_JUDGEMENT:
            print(f"[selftest] PASS 判据未生效：JSON 坏 ⇒ rc={code}（实得 {msg[:40]}）")
        else:
            fails += 1
            print(f"[selftest] FAIL 坏 JSON 竟判成 rc={code}")
        # 其余五态
        for name, payload, want in cases:
            path = root / "status.json"
            path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
            code, msg = judge(path)
            if code == want:
                print(f"[selftest] PASS {name}（实得 rc={code}，{msg[:60]}）")
            else:
                fails += 1
                print(f"[selftest] FAIL {name}（实得 rc={code}，期望 {want}：{msg[:60]}）")
    total = len(cases) + 2
    print(f"[selftest] {total} 态：{total - fails} PASS / {fails} FAIL")
    return 0 if fails == 0 else 1


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="夜间真窗 e2e 状态门（不是 pass 就判红）")
    ap.add_argument("--status-dir", help="状态目录（默认 $NEOBOT_NIGHTLY_DIR 或 ~/.neobot-nightly）")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证")
    args = ap.parse_args(argv)
    if args.selftest:
        return selftest()
    status_dir = Path(args.status_dir) if args.status_dir else DEFAULT_DIR
    code, msg = judge(status_dir / "status.json")
    print(msg)
    return code


if __name__ == "__main__":
    sys.exit(main())
