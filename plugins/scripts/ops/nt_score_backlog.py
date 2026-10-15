#!/usr/bin/env python3
"""nt_score_backlog — 审计打分器 v1（只读，不改树，不起构建）.

把门的机器可读输出变成一个**健康分（0-100）+ 排序 backlog**，
供进化目标选择（先修分低的），而不是凭感觉排期。

分构成（权重即判断，可调）：
  lock-audit 可疑数     × 10（上限扣 30）：并发安全是硬伤
  layer-deps RC         × 20：分层破了最贵
  consumers 幽灵数      × 5（上限扣 15）：地图撒谎
  crystal-plugins RC    × 10：插件边界
  unwrap RC             × 10：生产 unwrap
  ext-wiring RC         × 5：能力接线
  fake-signal RC        × 5：信号诚实
起评 100，扣完为止（floor 0）。超时/跑不动记 UNKNOWN（不扣分也不加分，
宁缺勿错 —— 把"测不出"当 0 分是另一种虚假）。

用法: python3 scripts/ops/nt_score_backlog.py [--json]
退出码恒 0（本工具只报告；门才有资格红）。
"""
import json
import re
import subprocess
import sys


def run(cmd, timeout=300):
    try:
        p = subprocess.run(
            cmd, shell=True, capture_output=True, text=True, timeout=timeout
        )
        return p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        return None, "TIMEOUT"

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main():
    if "--selftest" in sys.argv:
        selftest()
        return 0
    checks = []
    score = 100

    def record(name, status, detail, delta):
        checks.append({"check": name, "status": status, "detail": detail, "delta": delta})

    def gate(name, weight, cap, cmd, parse):
        """parse(rc, out) -> (ok: bool|None, detail: str, units: int)."""
        nonlocal score
        rc, out = run(cmd)
        if rc is None:
            record(name, "UNKNOWN", "timeout", 0)
            return
        ok, detail, units = parse(rc, out)
        if ok:
            record(name, "PASS", detail, 0)
            return
        hit = min(weight * max(units, 1), cap)
        score -= hit
        record(name, "FAIL", detail, -hit)

    def num_after(pattern, out, default=0):
        m = re.search(pattern + r"\s*(\d+)", out)
        return int(m.group(1)) if m else default

    def lock_parse(rc, out):
        n = num_after("可疑", out)
        return (rc == 0 and n == 0, f"suspicious={n} rc={rc}", n)

    gate("lock-audit", 10, 30,
         "python3 scripts/ops/nt_lock_audit.py neotrix-core/src", lock_parse)

    gate("layer-deps", 20, 20,
         "bash scripts/check-layer-deps.sh --strict",
         lambda rc, out: (rc == 0, f"rc={rc}", 1))

    gate("map-consumers", 5, 15,
         "python3 scripts/ops/check_layer_map_consumers.py",
         lambda rc, out: (rc == 0 and out.count("GHOST") == 0,
                          f"ghosts={out.count('GHOST')} rc={rc}",
                          out.count("GHOST")))

    gate("crystal-plugins", 10, 10,
         "bash scripts/check-crystal-plugins.sh --strict",
         lambda rc, out: (rc == 0, f"rc={rc}", 1))

    gate("unwrap", 10, 10,
         "bash scripts/check-unwrap.sh",
         lambda rc, out: (rc == 0, f"rc={rc}", 1))

    gate("ext-wiring", 5, 5,
         "python3 scripts/check-ext-wiring.py",
         lambda rc, out: (rc == 0, f"rc={rc}", 1))

    gate("fake-signal", 5, 5,
         "bash scripts/check-fake-signal.sh",
         lambda rc, out: (rc == 0, f"rc={rc}", 1))

    score = max(0, score)
    backlog = sorted(
        [c for c in checks if c["status"] == "FAIL"],
        key=lambda c: c["delta"],
    )
    report = {"score": score, "checks": checks, "backlog": backlog}
    if "--json" in sys.argv:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(f"neotrix health score: {score}/100")
        for c in checks:
            print(f"  [{c['status']:7}] {c['check']:16} {c['detail']} (delta {c['delta']})")
        if backlog:
            print("backlog (worst first):")
            for c in backlog:
                print(f"  - {c['check']}: {c['detail']}")
        else:
            print("backlog: empty (all green)")


if __name__ == "__main__":
    sys.exit(main())
