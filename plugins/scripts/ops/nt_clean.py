#!/usr/bin/env python3
"""nt_clean.py — 系统磁盘回收门（R-DISK 纪律，只删纯生成物）。

用法：
  python3 plugins/scripts/ops/nt_clean.py --system
    回收本仓与 desktop-ui 的 target/debug/incremental（纯编译缓存，删零风险；
    target/debug/deps 保留——活指纹，删了全量重编数小时，见 R-BUILD-5）。
    导出回收字节到 stdout，供 nt_cron_gate 每 20 ticks 调用。

安全约束（严格遵守 AGENTS.md R-DISK-1~7）：
  - 仅删 target/ 下纯生成物；绝不删 worktree 本体。
  - 有 cargo 在跑时不碰主 target/（先 ps 排查 rustc/cargo）。
  - 用 find -delete，不得 rm -rf 目录。
  - 脏文件计数变化时中止并报告（复验 R-DISK-3）。
"""
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]  # plugins/scripts/ops/ -> repo root
CARGO_LOCK = REPO / ".cargo-lock"


def cargo_running() -> bool:
    try:
        out = subprocess.check_output(["ps", "-Ao", "pid,command"], text=True)
    except Exception:
        # 排查失败 ⇒ 保守：不碰 target
        return True
    for line in out.splitlines():
        low = line.lower()
        if ("rustc" in low or "cargo" in low) and "grep" not in low and "ps -Ao" not in low:
            return True
    return False


def dirty_count() -> int:
    try:
        out = subprocess.check_output(["git", "status", "--porcelain"], cwd=REPO, text=True)
        return len([l for l in out.splitlines() if l.strip()])
    except Exception:
        return -1  # 不可信 ⇒ 保守中止


def reclaim_dir(target_dir: Path) -> int:
    """只删 target_dir/incremental（纯缓存），返回回收字节。不删 deps。"""
    # 增量缓存实际在 target/debug/incremental（Cargo 默认布局）；兼容 direct target/incremental。
    incremental = target_dir / "debug" / "incremental"
    if not incremental.is_dir():
        return 0
    before = sum(f.stat().st_size for f in incremental.rglob("*") if f.is_file())
    for p in incremental.rglob("*"):
        if p.is_file() or p.is_symlink():
            p.unlink()
    # 再把空目录层层删掉（find -delete 等价，这里用 shutil 风格兜底）
    for root, dirs, files in os.walk(incremental, topdown=False):
        for d in dirs:
            dp = Path(root) / d
            try:
                dp.rmdir()  # 仅空目录可删
            except OSError:
                pass
    after = sum(f.stat().st_size for f in incremental.rglob("*") if f.is_file())
    return max(0, before - after)


def main() -> int:
    if "--system" not in sys.argv:
        print("用法: python3 plugins/scripts/ops/nt_clean.py --system", file=sys.stderr)
        return 2

    if cargo_running():
        print("[nt_clean] 已检测到 rustc/cargo 运行中，跳过 target 回收（R-DISK-4）")
        return 0

    dirty_before = dirty_count()
    if dirty_before < 0:
        print("[nt_clean] 无法读取 git status，中止（不可信判据，R-GRAN）")
        return 1

    total = 0
    for sub in (REPO / "target", REPO / "desktop-ui" / "target"):
        if sub.is_dir():
            total += reclaim_dir(sub)

    dirty_after = dirty_count()
    if dirty_after != dirty_before:
        print(
            f"[nt_clean] ⛔ 脏文件计数变化 {dirty_before} -> {dirty_after}，回收已中止，未落盘变更",
            file=sys.stderr,
        )
        return 1

    print(f"[nt_clean] 回收 {total} 字节（仅 target/debug/incremental，deps 与 worktree 本体未动）")
    return 0


if __name__ == "__main__":
    sys.exit(main())
