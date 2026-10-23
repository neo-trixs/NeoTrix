#!/usr/bin/env python3
"""nt_build_doctor.py — Rust 构建耗时与磁盘占用度量（2026-10-22 立）

## 为什么必须有这个工具

本仓 `.cargo/config.toml` 与 `Cargo.toml [profile.dev]` 里有**大量带实测数字的
注释**（sccache 2.1×、`incremental = false` 省 133G、`debug=line-tables-only`
让 target 从 9.7G 降到 6.8G……），但全仓**没有任何工具**能把"当前这一刻"的
耗时与占用测出来 —— 那些数字全是某次手工 `du`/`time` 的快照，会静默过期。

R-SCAN-3 的原话：「**报 PASS 比报东西更危险**」——没有度量面时，一条过期的
"target 只有 6.8G"注释会让下一个 agent 以为无需关注磁盘。

## 判据（本工具只度量，不判定架构）

- **磁盘**：`target/` 各子目录占用、worktree 游离 target、sccache 缓存目录。
- **缓存**：sccache `--show-stats` 的 hits/misses/non-cacheable，以及
  **`incremental` 是否偷偷回来**（= sccache 一次也命中不了，判据见
  `.cargo/config.toml` 头注：`Non-cacheable reasons: incremental`）。
- **耗时**：可选跑一次定向 cargo，报 wall clock；并**明确提示本机耗时不作结论**
  （Cargo.toml 原注：同一份代码四次 clean 构建 2m55s~5m14s，噪声主导）。

## 边界（刻意不做）

- **不杀进程、不删文件**：纯只读。清理动作归 `nt_worktree_gate.sh` / `make clean`。
- **不自动跑重型构建**：默认不执行 cargo；`--measure` 才跑，且只跑定向的
  `-p neotrix-sysctl --lib`（最小 crate，作为"当前缓存态"的探针）。
- **不给"应该/不应该"的架构裁决**：只把数字连同取数命令一起摆出来。

## 退出码

    --check:   0 = 无异常；1 = 有异常（缓存满/增量回来/磁盘超阈）；2 = 环境错
    --selftest: 0 = 夹具判对；2 = 判错
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path


def repo_root() -> Path:
    """脚本位于 plugins/scripts/ops/ ⇒ 上溯 3 级为仓根。"""
    for parent in Path(__file__).resolve().parents:
        if (parent / ".git").exists():
            return parent
    return Path(__file__).resolve().parents[3]


def sh(args: list[str], cwd: Path | None = None, timeout: int = 60) -> tuple[int, str]:
    """跑命令，返回 (rc, stdout+stderr 合并文本)。不抛异常。"""
    try:
        p = subprocess.run(
            args, cwd=cwd, capture_output=True, text=True, timeout=timeout
        )
        return p.returncode, (p.stdout or "") + (p.stderr or "")
    except FileNotFoundError:
        return 127, f"command not found: {args[0]}"
    except subprocess.TimeoutExpired:
        return 124, f"timeout after {timeout}s: {' '.join(args)}"


def du_mb(path: Path) -> int:
    """目录占用 MB（macOS `du -sm`）；不存在返回 0。"""
    if not path.exists():
        return 0
    rc, out = sh(["du", "-sm", str(path)])
    if rc != 0:
        return 0
    m = re.match(r"\s*(\d+)", out)
    return int(m.group(1)) if m else 0


def df_avail_mb(path: Path) -> int:
    """文件系统可用 MB。"""
    rc, out = sh(["df", "-m", str(path)])
    if rc != 0:
        return 0
    for line in out.splitlines()[1:]:
        f = line.split()
        if len(f) >= 4:
            try:
                return int(f[3])
            except ValueError:
                continue
    return 0


def sccache_stats() -> tuple[dict[str, int], str] | None:
    """解析 `sccache --show-stats` ⇒ (stats, 原始文本)；sccache 缺席返回 None。

    实测（2026-10-22，sccache 0.18.0）：
      · 输出里有 "Cache hits (Rust)" 这类带后缀的同义键 ⇒ 只认首个冒号前的
        规范键（`setdefault`），否则 "Cache hits" 会被覆盖成 0。
      · "Non-cacheable reasons" **只在有非缓存调用时才出现** ⇒ 必须回退到
        原始文本里找（见 non_cacheable_incremental）。
    """
    if shutil.which("sccache") is None:
        return None
    rc, out = sh(["sccache", "--show-stats"])
    if rc != 0:
        return None
    stats: dict[str, int] = {}
    for line in out.splitlines():
        if ":" not in line:
            continue
        k, v = line.split(":", 1)
        v = v.strip()
        if v.isdigit():
            # 实测（2026-10-22）：sccache 0.18 的输出里有 "Cache hits (Rust)"
            # 这类带后缀的同义键 ⇒ 只认**首个冒号前**的规范键，
            # 否则 "Cache hits" 会被 "Cache hits (Rust)" 覆盖成 0。
            stats.setdefault(k.strip(), int(v))
    return stats, out


def non_cacheable_incremental(raw: str) -> int:
    """从 sccache 原始输出里取 "incremental" 造成的非缓存次数。

    判据意义（见 .cargo/config.toml 头注）：sccache **拒绝缓存增量编译**。
    一旦这个数 > 0，说明某处开了 `CARGO_INCREMENTAL=1`，缓存命中不了。
    """
    for line in raw.splitlines():
        if "Non-cacheable reasons" in line:
            # 版式 A: "Non-cacheable reasons    incremental → 3, missing input → 2"
            m = re.search(r"incremental\s*(?:→|=>|:)\s*(\d+)", line)
            if m:
                return int(m.group(1))
    # 版式 B: 缩进的 "  incremental    3"（reasons 块内）
    total = 0
    in_block = False
    for line in raw.splitlines():
        if "Non-cacheable reasons" in line:
            in_block = True
            continue
        if in_block:
            s2 = line.strip()
            if not s2:
                break
            m = re.match(r"incremental\s+(\d+)$", s2)
            if m:
                total += int(m.group(1))
            elif ":" in s2 or "→" in s2 or "=>" in s2:
                continue
            else:
                break
    return total


def cargo_target_dir(root: Path) -> Path:
    """尊重 CARGO_TARGET_DIR；否则 <root>/target。"""
    env = os.environ.get("CARGO_TARGET_DIR")
    return Path(env) if env else root / "target"


def measure_cargo(root: Path, timeout: int = 600) -> dict:
    """跑一次定向 cargo check 并报 wall clock。只读磁盘，不改代码。"""
    t0 = time.monotonic()
    rc, out = sh(
        ["cargo", "check", "-p", "neotrix-sysctl", "--lib"],
        cwd=root,
        timeout=timeout,
    )
    return {
        "seconds": round(time.monotonic() - t0, 1),
        "rc": rc,
        "ok": rc == 0,
    }


def probe(root: Path, target_mb_threshold: int, measure: bool) -> dict:
    """采集全部读数（纯只读）。"""
    root = root.resolve()
    tgt = cargo_target_dir(root)

    # target 子目录（AGENTS.md 记过 incremental 曾 133G ⇒ 单列盯它）
    # 注意：真实布局是 target/debug/{deps,build,incremental,examples}，
    # 不是 target/{deps,...} ⇒ 量错层等于没量。
    sub: dict[str, int] = {}
    for name in ("incremental", "deps", "build", "examples"):
        p = tgt / "debug" / name
        if p.exists():
            sub[name] = du_mb(p)
    tmp_p = tgt / "tmp"
    if tmp_p.exists():
        sub["tmp"] = du_mb(tmp_p)

    # 游离 worktree 的 target（本仓 2026-09-28 事故：22 worktree / 28G）
    stray: list[dict] = []
    rc, wt_out = sh(["git", "worktree", "list", "--porcelain"], cwd=root)
    if rc == 0:
        for line in wt_out.splitlines():
            if line.startswith("worktree "):
                p = Path(line[len("worktree "):].strip())
                if p == root:
                    continue
                mb = du_mb(p / "target")
                if mb > 0:
                    stray.append({"path": str(p), "target_mb": mb})

    st_pair = sccache_stats()
    st = st_pair[0] if st_pair else None
    st_raw = st_pair[1] if st_pair else ""
    cache_dir = Path.home() / "Library" / "Caches" / "Mozilla.sccache"
    cache_mb = du_mb(cache_dir) if cache_dir.exists() else 0

    result = {
        "target_mb": du_mb(tgt),
        "target_sub_mb": sub,
        "stray_worktree_targets": stray,
        "stray_worktree_target_mb": sum(s["target_mb"] for s in stray),
        "disk_avail_mb": df_avail_mb(tgt if tgt.exists() else root),
        "sccache_present": st is not None,
        "sccache_cache_mb": cache_mb,
        "target_threshold_mb": target_mb_threshold,
    }
    if st is not None:
        result["sccache"] = {
            k: st.get(k, 0)
            for k in (
                "Compile requests",
                "Cache hits",
                "Cache misses",
                "Cache errors",
                "Non-cacheable calls",
            )
        }
        # incremental 是否回来：Cargo.toml [profile.dev] incremental=false
        # 必须与 rustc-wrapper 成对存在，否则 sccache 一次也命中不了。
        result["non_cacheable_reasons_incremental"] = non_cacheable_incremental(st_raw)
    if measure:
        result["measure"] = measure_cargo(root)
    return result


def evaluate(p: dict) -> tuple[list[str], list[str]]:
    """返回 (fails, advisories)。fails ⇒ rc=1。"""
    fails: list[str] = []
    adv: list[str] = []

    if p["target_mb"] > p["target_threshold_mb"]:
        fails.append(
            f"target/ 超阈：{p['target_mb']}MB > {p['target_threshold_mb']}MB"
        )
    for s in p["stray_worktree_targets"]:
        fails.append(
            f"游离 worktree target：{s['target_mb']}MB at {s['path']}"
        )
    if p["disk_avail_mb"] and p["disk_avail_mb"] < 20 * 1024:
        fails.append(f"磁盘可用不足 20G：{p['disk_avail_mb']}MB")

    st = p.get("sccache")
    if p["sccache_present"] and st is not None:
        req = st.get("Compile requests", 0)
        hits = st.get("Cache hits", 0)
        misses = st.get("Cache misses", 0)
        if req == 0:
            adv.append("sccache 尚无编译计数（冷态或 wrapper 未生效）")
        elif req > 20 and hits == 0 and misses > 0:
            # 全部未命中 ⇒ 缓存形同虚设（不是错，但值得看）
            adv.append(f"sccache 命中率 0%（requests={req} misses={misses}）")
        if p.get("non_cacheable_reasons_incremental", 0) > 0:
            fails.append(
                "sccache 报 Non-cacheable reasons: incremental ⇒ "
                "某处开了增量，缓存命中不了（Cargo.toml incremental=false 被绕过）"
            )
        # 命中率塌陷（缓存顶满时的典型形态）：requests 有量而 hits 极少
        # ⇒ 「缓存开着」与「缓存没开」等价，等于白付缓存成本。
        # 判据只在**样本足够**时生效（冷态 requests=0 不判）。
        req = st.get("Compile requests", 0)
        hits = st.get("Cache hits", 0)
        if req >= 20:
            rate = hits / req
            if rate < 0.20:
                fails.append(
                    f"sccache 命中率 {rate:.0%} 低于 20%（requests={req} hits={hits}）"
                    " ⇒ 缓存几乎不生效（多半是缓存目录顶满上限）"
                )
    elif p["sccache_present"]:
        adv.append("sccache 在 PATH 但 --show-stats 不可读")
    else:
        adv.append("sccache 未安装 ⇒ 走 shim 直调 rustc，无编译缓存")

    return fails, adv


def render(p: dict) -> None:
    print("=== NeoTrix build doctor (耗时/磁盘) ===")
    print(f"target/            : {p['target_mb']} MB")
    for k, v in sorted(p["target_sub_mb"].items(), key=lambda x: -x[1]):
        print(f"  target/{k:<11}: {v} MB")
    if p["stray_worktree_targets"]:
        print(f"游离 worktree target: {p['stray_worktree_target_mb']} MB")
        for s in p["stray_worktree_targets"]:
            print(f"  {s['target_mb']:>7} MB  {s['path']}")
    else:
        print("游离 worktree target: 0 MB")
    print(f"磁盘可用           : {p['disk_avail_mb']} MB")
    if p["sccache_present"]:
        st = p["sccache"]
        print(f"sccache 缓存目录   : {p['sccache_cache_mb']} MB")
        print(
            "sccache requests   : {Compile requests} (hits {Cache hits} / misses {Cache misses})"
            .format(**st)
        )
        print(f"sccache errors     : {st.get('Cache errors', 0)}")
    else:
        print("sccache            : 未安装（无编译缓存）")
    if "measure" in p:
        m = p["measure"]
        print(
            f"定向 cargo check   : {m['seconds']}s rc={m['rc']}"
            f"  ⚠️ 本机耗时不作结论（共享树/并发，噪声主导）"
        )


def selftest() -> int:
    """合成夹具：判据本身须可失败（AGENTS.md「新门必须先证明自己会失败」）。"""
    import tempfile

    errors: list[str] = []

    def expect(name: str, probe_dict: dict, want_fail: bool):
        fails, _ = evaluate(probe_dict)
        if want_fail and not fails:
            errors.append(f"{name}: 期望判红，实际判绿（假绿）")
        if not want_fail and fails:
            errors.append(f"{name}: 期望判绿，实际判红：{fails[:2]}")

    base = {
        "target_mb": 100,
        "target_sub_mb": {},
        "stray_worktree_targets": [],
        "stray_worktree_target_mb": 0,
        "disk_avail_mb": 100 * 1024,
        "sccache_present": False,
        "sccache_cache_mb": 0,
        "target_threshold_mb": 20480,
    }

    # 活态：小 target、无游离、磁盘充裕 ⇒ 绿
    expect("活态", dict(base), want_fail=False)

    # 死态 1：target 超阈
    big = dict(base, target_mb=99999)
    expect("target 超阈", big, want_fail=True)

    # 死态 2：游离 worktree target
    stray = dict(
        base,
        stray_worktree_targets=[{"path": "/tmp/x", "target_mb": 500}],
        stray_worktree_target_mb=500,
    )
    expect("游离 worktree target", stray, want_fail=True)

    # 死态 3：磁盘可用不足
    low = dict(base, disk_avail_mb=1024)
    expect("磁盘不足", low, want_fail=True)

    # 死态 4：incremental 回来（sccache 命中不了）
    inc = dict(
        base,
        sccache_present=True,
        sccache={"Compile requests": 10, "Cache hits": 0, "Cache misses": 10, "Cache errors": 0, "Non-cacheable calls": 0},
        non_cacheable_reasons_incremental=3,
    )
    expect("incremental 回来", inc, want_fail=True)

    # 死态 5：命中率塌陷（缓存顶满的典型形态）⇒ 必判红
    collapse = dict(
        base,
        sccache_present=True,
        sccache={"Compile requests": 100, "Cache hits": 0, "Cache misses": 100, "Cache errors": 0, "Non-cacheable calls": 0},
        non_cacheable_reasons_incremental=0,
    )
    expect("命中率塌陷", collapse, want_fail=True)

    # 死态 6：命中率塌陷（低命中但非零）
    low_hit = dict(
        base,
        sccache_present=True,
        sccache={"Compile requests": 100, "Cache hits": 5, "Cache misses": 95, "Cache errors": 0, "Non-cacheable calls": 0},
        non_cacheable_reasons_incremental=0,
    )
    expect("命中率过低", low_hit, want_fail=True)

    # 活态 5：sccache 正常命中 ⇒ 绿
    ok = dict(
        base,
        sccache_present=True,
        sccache={"Compile requests": 100, "Cache hits": 90, "Cache misses": 10, "Cache errors": 0, "Non-cacheable calls": 0},
        non_cacheable_reasons_incremental=0,
    )
    expect("sccache 正常", ok, want_fail=False)

    if errors:
        for e in errors:
            print(f"[build-doctor] SELFTEST-FAIL: {e}", file=sys.stderr)
        return 2
    print("[build-doctor] SELFTEST-OK: 活态判绿 / 6 类死态各自判红")
    return 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(
        description="Rust 构建耗时与磁盘占用度量（只读）"
    )
    ap.add_argument("--check", action="store_true", help="默认：度量+判定")
    ap.add_argument("--measure", action="store_true", help="额外跑一次定向 cargo check")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证")
    ap.add_argument(
        "--target-mb",
        type=int,
        default=20480,
        help="target/ 阈值 MB（默认 20480 = 20G）",
    )
    ap.add_argument("--json", action="store_true", help="输出 JSON（供门消费）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = repo_root()
    p = probe(root, args.target_mb, args.measure)
    fails, adv = evaluate(p)

    if args.json:
        print(json.dumps({"probe": p, "fails": fails, "advisories": adv}, ensure_ascii=False, indent=2))
    else:
        render(p)
        for a in adv:
            print(f"ℹ️  {a}")
        for f in fails:
            print(f"⛔ {f}")
        if not fails:
            print("✅ 无异常（本工具只度量占用/缓存态，不裁决架构）")

    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
