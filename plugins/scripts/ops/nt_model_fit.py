#!/usr/bin/env python3
"""nt_model_fit — 拉模型前先算账（ADR §8.4 的执行）。

判据：权重 + KV 缓存 + 常驻开销 > 可用内存 ⇒ 不下。账算不过，
下载链接再快也是错的（2026-10-15 实测：16G 机 Q2-27B 13.3G 贴线，
Q3-27B 17.3G 装都装不下，9B-Q4 5.6G 才是甜点）。

KV 口径（估算，非测量）：默认按 9B 量级 ~150MB/1K token；
27B 量级用 --kv-mb-per-1k 覆盖（如 400）。结论只分三档，
不装精确（精确值看 llama.cpp 实际 `--verbose` 行）。

用法（项目根）：
  python3 plugins/scripts/ops/nt_model_fit.py --preset qwen35-9b-q4km --context 32768
  python3 plugins/scripts/ops/nt_model_fit.py --weights-gb 13.3 --context 8192
  python3 plugins/scripts/ops/nt_model_fit.py --selftest

退出码：0 算出结论（结论见文本，不看退出码）/ 1 计算失败 / 2 用法错。
只用标准库，零构建即可跑。
"""
import argparse
import os
import platform
import subprocess
import sys

# 预设（2026-10-15 实测真值：tree API 尺寸 + 本机 16G M5）。
PRESETS = {
    "qwen35-9b-q4km": {"weights_gb": 5.63, "note": "9B Q4_K_M，本机甜点"},
    "qwen35-9b-q6k": {"weights_gb": 7.0, "note": "9B Q6_K（估算）"},
    "qwen38-27b-q2": {"weights_gb": 13.28, "note": "27B Q2 LynnStyle（16G 默认口径 NO，极限可谈）"},
    "qwen38-27b-q3": {"weights_gb": 17.30, "note": "27B Q3，16G 装不下"},
    "qwen38-27b-q6k": {"weights_gb": 23.18, "note": "27B Q6_K，需 32G+ 机器"},
}
DEFAULT_RESERVE_GB = 4.0  # 系统 + 常驻（sidecar/晶体等）预留，不可压到 0
DEFAULT_KV_MB_PER_1K = 150.0  # 9B 量级经验值；27B 用 --kv-mb-per-1k 覆盖


def detect_ram_gb():
    """本机内存 GB；拿不到返回 None（调用方要求显式 --ram-gb）。"""
    try:
        if platform.system() == "Darwin":
            out = subprocess.run(["sysctl", "-n", "hw.memsize"],
                                 capture_output=True, timeout=10)
            return int(out.stdout.strip()) / (1024 ** 3)
        with open("/proc/meminfo", encoding="utf-8") as fh:
            for ln in fh:
                if ln.startswith("MemTotal:"):
                    return int(ln.split()[1]) / (1024 ** 2)
    except (OSError, ValueError, subprocess.SubprocessError):
        pass
    return None


def kv_gb(context_tokens, mb_per_1k):
    if context_tokens < 0 or mb_per_1k < 0:
        raise ValueError("context/kv 系数不能为负")
    return context_tokens / 1000.0 * mb_per_1k / 1024.0


def verdict(weights_gb, kv, reserve_gb, ram_gb):
    """三档结论（启发式阈值，注释写明，不装精确）。"""
    total = weights_gb + kv + reserve_gb
    ratio = total / ram_gb if ram_gb > 0 else float("inf")
    if ratio <= 0.7:
        grade = "FIT"
    elif ratio <= 0.9:
        grade = "TIGHT"
    else:
        grade = "NO"
    return {"total_gb": total, "ratio": ratio, "grade": grade}


def selftest():
    assert abs(kv_gb(32768, 150.0) - 4.8) < 0.01, kv_gb(32768, 150.0)
    assert kv_gb(0, 150.0) == 0.0
    try:
        kv_gb(-1, 150.0)
    except ValueError:
        pass
    else:
        raise AssertionError("负 context 未拒绝")
    v = verdict(5.63, 4.8, 4.0, 16.0)
    assert v["grade"] == "NO", v  # 9B@32K+4G预留=90.2%，默认口径下别下（降 ctx/预留再谈）
    assert verdict(5.63, 2.4, 4.0, 16.0)["grade"] == "TIGHT"  # 9B@16K=75%
    assert verdict(17.3, 1.0, 4.0, 16.0)["grade"] == "NO"
    assert verdict(1.0, 1.0, 1.0, 0.0)["grade"] == "NO"
    r = detect_ram_gb()
    assert r is None or r > 0, r
    assert set(PRESETS) >= {"qwen35-9b-q4km", "qwen38-27b-q2"}
    print("selftest ok: kv/verdict 真值表 + 预设表 + 内存探测")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="nt_model_fit")
    ap.add_argument("--preset", default="",
                    help="预设（%s）" % "/".join(sorted(PRESETS)))
    ap.add_argument("--weights-gb", type=float, default=0.0)
    ap.add_argument("--context", type=int, default=8192)
    ap.add_argument("--kv-mb-per-1k", type=float, default=DEFAULT_KV_MB_PER_1K)
    ap.add_argument("--reserve-gb", type=float, default=DEFAULT_RESERVE_GB)
    ap.add_argument("--extra-gb", type=float, default=0.0,
                    help="mmproj 等附加（27B mmproj 约 0.63G）")
    ap.add_argument("--ram-gb", type=float, default=0.0,
                    help="不给则自动探测，探不到就报错要求显式给")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0
    weights = args.weights_gb
    if args.preset:
        if args.preset not in PRESETS:
            print("未知预设 %s（可选 %s）" % (args.preset, "/".join(sorted(PRESETS))),
                  file=sys.stderr)
            return 2
        weights = PRESETS[args.preset]["weights_gb"] + args.extra_gb
    if weights <= 0:
        print("须给 --preset 或正数 --weights-gb", file=sys.stderr)
        return 2
    ram = args.ram_gb or (detect_ram_gb() or 0.0)
    if ram <= 0:
        print("探不到本机内存，请显式 --ram-gb", file=sys.stderr)
        return 1
    try:
        kv = kv_gb(args.context, args.kv_mb_per_1k)
    except ValueError as e:
        print(str(e), file=sys.stderr)
        return 2
    v = verdict(weights, kv, args.reserve_gb, ram)
    print("权重 %.2fG + KV %.2fG(ctx %d) + 预留 %.2fG = %.2fG / 内存 %.1fG（%.0f%%）=> %s"
          % (weights, kv, args.context, args.reserve_gb,
             v["total_gb"], ram, v["ratio"] * 100, v["grade"]))
    if v["grade"] == "NO":
        print("结论：别下。先降 context，或换小权重，或先停常驻再重算。")
    elif v["grade"] == "TIGHT":
        print("结论：贴线可跑。跑前过内存门，停 sidecar/晶体，context 从小往大加。")
    else:
        print("结论：可跑。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
