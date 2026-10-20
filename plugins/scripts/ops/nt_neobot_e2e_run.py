#!/usr/bin/env python3
"""nt_neobot_e2e_run —— 真窗 e2e 的**可重复跑法**（等空闲 → 备料 → 跑门）。

为什么要有它（2026-10-20）：
- 真窗探针会 **raise 窗口 + 真鼠标 + 粘贴** ⇒ 会**抢焦点**，打断同机他窗 ⇒
  纪律是「GUI 空闲才跑」（AGENTS 交接 §5#1）；
- 但「等空闲」这件事若靠人盯 ⇒ 往往就一直不跑 ⇒ 把它做成**守门等待**：
  连续 N 次检查都空闲（无 cargo/rustc）且屏幕未锁 ⇒ 才开跑；
- 料也要自己备：探针默认用 `desktop-ui/target/release/neobot`（release 构建慢且吃内存），
  而 `--app` **接受任意可执行文件** ⇒ 优先用**干净的 debug 二进制**
  （含最新提交，且 release 级的资源已内嵌 ⇒ 渲染面一致）。

用法：
    python3 plugins/scripts/ops/nt_neobot_e2e_run.py                 # 等空闲 → 备料 → 跑
    python3 plugins/scripts/ops/nt_neobot_e2e_run.py --no-wait       # 不等，立即跑（已知会抢焦点）
    python3 plugins/scripts/ops/nt_neobot_e2e_run.py --check-only    # 只查状态（空闲/二进制/屏幕），不跑
    python3 plugins/scripts/ops/nt_neobot_e2e_run.py --selftest     # 夹具自证（不起进程、不碰 GUI）
    python3 plugins/scripts/ops/nt_neobot_e2e_run.py --json          # 末尾多打一行机器可读摘要

退出码（**实测口径**，2026-10-20 校准；旧 docstring 写的「4 = 探针红」是错的，
探针自己红时返回的是 1，4 从来没出现过）：
    0 = 探针全过
    1 = 探针红（断言失败）
    2 = 未等到空闲（超时）；**或** 探针「测不了」（R0 前置失败 / 桩起不来 ⇒ 不是红）
    3 = 备料失败（编不出二进制 / 找不到 CLI / 找不到探针本体）

`--json` 摘要行（守门器 `nt_neobot_e2e_watch.py` 靠它判轮次，不靠猜 stdout）：
    形如 `NT_E2E_JSON {"outcome": "...", "rc": N, "evidence": "...", "detail": "..."}`
    outcome ∈ pass | probe_red | probe_unmeasurable | idle_timeout | prep_failed | probe_missing
    —— outcome 用来区分「rc=2 的两种含义」（没等到空闲 vs 探针测不了），二者都该重试。
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
PROBE = REPO / "plugins/scripts/ops/nt_neobot_realprobe.py"
# 探针的空闲判据：连续这些次数都「无 cargo/rustc」才认为机器空闲。
IDLE_STREAK = 3
IDLE_POLL_SECS = 20
WAIT_TIMEOUT_SECS = 60 * 90


def busy_processes() -> list[str]:
    """当前在跑的 cargo/rustc（构建中的机器 ⇒ 真窗探针不跑：抢焦点 + 抢内存）。"""
    out = []
    try:
        ps = subprocess.run(
            ["ps", "-Ao", "command"], capture_output=True, text=True, timeout=20
        ).stdout.splitlines()
    except Exception:  # noqa: BLE001
        return ["<ps failed>"]
    for line in ps:
        s = line.strip()
        if not s:
            continue
        if "/cargo " in s or s.endswith("/cargo") or "cargo " in s.split()[0:1]:
            out.append(s[:120])
        elif "rustc --crate-name" in s:
            out.append(s[:120])
    return out


# 前台若是这些 ⇒ 大概率有人（或他窗的 agent）在键盘上 ⇒ 真窗探针会抢他的焦点。
KEYBOARD_APPS = {
    "terminal", "iterm", "iterm2", "alacritty", "kitty", "wezterm",
    "visual studio code", "cursor", "zed", "sublime text", "sublime_text",
    "code", "codex", "windsurf", "nova", "lazygit", "htop",
}


def frontmost_app() -> str:
    """前台应用名（小写，空串 = 取不到）。"""
    try:
        r = subprocess.run(
            ["osascript", "-e",
             'tell application "System Events" to get name of first application process whose frontmost is true'],
            capture_output=True, text=True, timeout=20,
        )
        return r.stdout.strip().lower()
    except Exception:  # noqa: BLE001
        return ""


def keyboard_busy() -> bool:
    """前台是终端/编辑器 ⇒ 有人在键盘上 ⇒ 别抢焦点。"""
    app = frontmost_app()
    return any(app == k or app.startswith(k) for k in KEYBOARD_APPS)


def screen_locked() -> bool:
    try:
        r = subprocess.run(
            ["ioreg", "-n", "Root", "-d1"], capture_output=True, text=True, timeout=30
        )
        return "CGSSessionScreenIsLocked" in r.stdout
    except Exception:  # noqa: BLE001
        return False


def fresh_binary(candidates: list[Path], repo_head_mtime: float) -> Path | None:
    """挑一个**比最近一次提交还新**的二进制（避免拿陈旧产物验新功能）。"""
    for c in candidates:
        if not c.exists():
            continue
        if c.stat().st_mtime >= repo_head_mtime:
            return c
    return None


def head_mtime() -> float:
    try:
        r = subprocess.run(
            ["git", "-C", str(REPO), "log", "-1", "--format=%ct"],
            capture_output=True, text=True, timeout=30,
        )
        return float(r.stdout.strip() or 0)
    except Exception:  # noqa: BLE001
        return 0.0


def _worktree_registered(wt: Path) -> bool:
    """这个路径在 git 里还有 worktree 注册吗（目录被 rmtree 掉了但注册还在也算）。

    路径比较必须**两边都 resolve**：macOS 上 TMPDIR 是 `/var/folders/...`，
    而 git 记的是解析后的 `/private/var/folders/...`（实测）⇒ 直接比字符串永远不等。
    """
    try:
        r = subprocess.run(
            ["git", "-C", str(REPO), "worktree", "list", "--porcelain"],
            capture_output=True, text=True, timeout=60,
        )
    except Exception:  # noqa: BLE001
        return False
    try:
        target = wt.resolve()
    except OSError:
        target = wt
    for line in r.stdout.splitlines():
        if not line.startswith("worktree "):
            continue
        listed = line[len("worktree "):].strip()
        if not listed:
            continue
        try:
            same = Path(listed).resolve() == target
        except OSError:
            same = listed == str(wt)
        if same:
            return True
    return False


def build_debug() -> tuple[Path | None, str]:
    """在**干净检出**里编 debug 二进制（主树可能被他窗在途 WIP 挡住编译）。"""
    wt = Path(os.environ.get("TMPDIR", "/tmp")) / "neobot-e2e-build"
    # 上一轮留下的 worktree **注册**必须先摘掉，否则 `worktree add` 会报
    # "missing but already registered worktree" ⇒ 第二轮起永远备料失败。
    # 只动本脚本自己的这个临时路径，不碰别人的 worktree（不跑 `worktree prune`，
    # 那会连带清掉别的窗口还活着的注册）。
    if wt.exists() or _worktree_registered(wt):
        subprocess.run(
            ["git", "-C", str(REPO), "worktree", "remove", "--force", str(wt)],
            capture_output=True, text=True, timeout=300,
        )
        shutil.rmtree(wt, ignore_errors=True)
    try:
        r = subprocess.run(
            ["git", "-C", str(REPO), "worktree", "add", "--detach", str(wt), "HEAD"],
            capture_output=True, text=True, timeout=300,
        )
        if r.returncode != 0:
            return None, f"worktree add 失败：{r.stderr.strip()[:200]}"
        build = subprocess.run(
            ["cargo", "build", "--bin", "neobot"],
            cwd=str(wt / "desktop-ui"), capture_output=True, text=True, timeout=3600,
            env={**os.environ, "CARGO_BUILD_JOBS": "1"},
        )
        if build.returncode != 0:
            return None, f"编译失败（尾部）：{build.stderr.strip()[-400:]}"
        app = wt / "desktop-ui/target/debug/neobot"
        cli = wt / "target/debug/neobot"
        # 编译产物留在 worktree 里（探针要用它）⇒ 先不回收，等探针跑完。
        return (app if app.exists() else None), (
            f"干净检出已编：app={app} cli={cli if cli.exists() else '(缺, 用主树)'}"
        )
    except Exception as e:  # noqa: BLE001
        return None, f"备料异常：{e}"


def _selftest_worktree_registration() -> bool:
    """夹具：真造一个 worktree 注册，验 `_worktree_registered` 活/死两态都判 True。

    在**临时仓库**里造（不碰主仓的 worktree 列表）：起一个 git 仓库 → 加一个
    worktree → 判 True → 删目录（只剩注册）→ 再判 True → 收尾摘干净。
    """
    global REPO
    root = Path(os.environ.get("TMPDIR", "/tmp")) / f"nt-e2e-wt-selftest-{int(time.time())}"
    wt = root / "wt"
    saved_repo = REPO
    try:
        root.mkdir(parents=True, exist_ok=True)
        subprocess.run(["git", "init", "-q", str(root)], capture_output=True, timeout=60)
        subprocess.run(["git", "-C", str(root), "-c", "user.email=a@b", "-c", "user.name=c",
                        "commit", "-q", "--allow-empty", "-m", "x"],
                       capture_output=True, timeout=60)
        add = subprocess.run(["git", "-C", str(root), "worktree", "add", "--detach", str(wt), "HEAD"],
                             capture_output=True, text=True, timeout=120)
        if add.returncode != 0:
            return False
        REPO = root
        alive = _worktree_registered(wt)
        shutil.rmtree(wt, ignore_errors=True)   # 目录没了，只剩注册
        dead = _worktree_registered(wt)
        return alive and dead
    except Exception:  # noqa: BLE001
        return False
    finally:
        REPO = saved_repo
        subprocess.run(["git", "-C", str(root), "worktree", "remove", "--force", str(wt)],
                       capture_output=True, timeout=120)
        shutil.rmtree(root, ignore_errors=True)


def selftest() -> int:
    """夹具自证：不碰 GUI、不起进程，只验本脚本的判据函数。"""
    checks = []
    # ① busy_processes 不炸且能区分自己
    checks.append(("busy_processes 可调用", isinstance(busy_processes(), list)))
    # ② screen_locked 返回布尔
    checks.append(("screen_locked 返回 bool", isinstance(screen_locked(), bool)))
    checks.append(("frontmost_app 返回 str", isinstance(frontmost_app(), str)))
    checks.append(("keyboard_busy 返回 bool", isinstance(keyboard_busy(), bool)))
    # ③ fresh_binary：给一个刚 touch 的文件 ⇒ 必须被认作「新」
    tmp = Path(os.environ.get("TMPDIR", "/tmp")) / "neobot-e2e-selftest.bin"
    tmp.write_bytes(b"x")
    checks.append(("fresh_binary 认新文件", fresh_binary([tmp], 0) == tmp))
    os.utime(tmp, (0, 0))
    checks.append(("fresh_binary 认旧文件为旧", fresh_binary([tmp], time.time()) is None))
    tmp.unlink(missing_ok=True)
    # ④ _worktree_registered：拿一个**没注册过**的路径 ⇒ 必须判 False（不能瞎报 True，
    #    否则会去摘别人的 worktree）。
    checks.append(("_worktree_registered 对未注册路径判 False",
                   _worktree_registered(Path(os.environ.get("TMPDIR", "/tmp")) /
                                        "nt-e2e-selftest-never-registered") is False))
    # ④b 【活/死两态都要判对】真造一个 worktree 注册 ⇒ 必须判 True；
    #     再把目录删掉（只剩注册，macOS 上 TMPDIR 是 /var ↔ git 记 /private/var 的
    #     路径差也在此被覆盖）⇒ 仍必须判 True。判错任一态 ⇒ build_debug 第2轮起
    #     必然 "worktree add 失败" ⇒ 守门器永远卡在 rc=3 重试。
    checks.append(("_worktree_registered 活/死两态都判 True",
                   _selftest_worktree_registration()))
    ok = True
    for name, good in checks:
        print(("✅ " if good else "⛔ ") + name)
        ok = ok and good
    print("selftest ok" if ok else "selftest FAILED")
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-wait", action="store_true", help="不等空闲，立即跑（会抢焦点）")
    ap.add_argument("--check-only", action="store_true", help="只查状态，不跑探针")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--idle-timeout", type=int, default=WAIT_TIMEOUT_SECS)
    ap.add_argument("--json", action="store_true",
                    help="末尾多打一行机器可读摘要（守门器 nt_neobot_e2e_watch.py 靠它判轮次）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    def finish(rc: int, outcome: str, evidence: str | None = None, detail: str = "") -> int:
        """收尾：按需打摘要行，再把 rc 原样交出去（rc 语义不变，守门器靠 outcome 消歧）。"""
        if args.json:
            payload = {"outcome": outcome, "rc": rc, "evidence": evidence, "detail": detail}
            print("NT_E2E_JSON " + json.dumps(payload, ensure_ascii=False), flush=True)
        return rc

    if not PROBE.exists():
        print(f"⛔ 找不到探针：{PROBE}")
        return finish(3, "probe_missing", detail=f"探针不存在：{PROBE}")

    locked = screen_locked()
    busy = busy_processes()
    print(f"[e2e] 屏幕{'已锁（不能跑）' if locked else '未锁'}；构建进程 {len(busy)} 个")
    if args.check_only:
        for b in busy[:6]:
            print("  - " + b)
        return finish(0, "check_only", detail="只查状态")

    if not args.no_wait:
        streak = 0
        t0 = time.time()
        while streak < IDLE_STREAK:
            busy = busy_processes()
            locked = screen_locked()
            kb = keyboard_busy()
            if not busy and not locked and not kb:
                streak += 1
                print(f"[e2e] 空闲 {streak}/{IDLE_STREAK}（{int(time.time()-t0)}s）")
            else:
                streak = 0
                print(f"[e2e] 忙（{len(busy)} 构建 / 锁={locked} / 键盘={frontmost_app() or '?'}），继续等…")
            if streak < IDLE_STREAK:
                time.sleep(IDLE_POLL_SECS)
            if time.time() - t0 > args.idle_timeout:
                print(f"[e2e] ⛔ 未等到空闲（{int(args.idle_timeout)}s 超时）")
                return finish(2, "idle_timeout",
                              detail=f"{int(args.idle_timeout)}s 内没等到空闲窗口")
        print("[e2e] 机器空闲 ⇒ 开始跑")

    head = head_mtime()
    app = fresh_binary(
        [REPO / "desktop-ui/target/debug/neobot", REPO / "desktop-ui/target/release/neobot"],
        head,
    )
    cli = fresh_binary([REPO / "target/debug/neobot"], head)
    if app is None or cli is None:
        print("[e2e] 主树二进制陈旧/缺失 ⇒ 在干净检出里编 debug 版")
        app, note = build_debug()
        print("[e2e] " + note)
        if app is None:
            return finish(3, "prep_failed", detail=note)
        cli = cli or (REPO / "target/debug/neobot")
        if not cli.exists():
            print("⛔ 找不到 neobot CLI")
            return finish(3, "prep_failed", detail=f"找不到 neobot CLI：{cli}")

    evid = Path(os.environ.get("TMPDIR", "/tmp")) / f"rp-live-{int(time.time())}"
    cmd = [
        sys.executable, str(PROBE),
        "--app", str(app), "--cli", str(cli),
        "--evidence", str(evid),
    ]
    print("[e2e] " + " ".join(cmd))
    # 探针的 stderr 收下来存进证据目录（红了要人看时，异常栈就在那儿），
    # 同时原样转录到本脚本 stdout（不吞掉现场）。
    r = subprocess.run(cmd, cwd=str(REPO), stderr=subprocess.PIPE, text=True)
    if r.stderr:
        try:
            (evid / "probe-stderr.txt").write_text(r.stderr, encoding="utf-8")
        except OSError:
            pass
        sys.stderr.write(r.stderr)
        sys.stderr.flush()
    print(f"[e2e] 探针 rc={r.returncode}；证据目录：{evid}")
    if r.returncode == 0:
        print(f"[e2e] ✅ 全过 ⇒ {evid}")
        return finish(0, "pass", evidence=str(evid), detail="真窗 e2e 全过")
    if r.returncode == 1:
        # 探针红（断言失败）。注意：探针未捕获异常退出**也是** 1 ⇒ 同样归「红了，要人看」。
        # （区分方法见 evidence/probe-stderr.txt：里有 Traceback 就是崩了。）
        print(f"[e2e] ⛔ 红 ⇒ {evid}")
        crashed = "Traceback" in (r.stderr or "")
        detail = "探针异常退出（崩了）" if crashed else "探针红（断言失败）"
        return finish(1, "probe_red", evidence=str(evid), detail=detail)
    if r.returncode == 2:
        # 探针「测不了」（R0 前置失败 / 桩起不来 / 截屏环境不对）—— 不是红，可重试。
        print(f"[e2e] ⛔ 测不了 ⇒ {evid}")
        return finish(2, "probe_unmeasurable", evidence=str(evid),
                      detail="探针测不了（前置/环境不满足，不是红）")
    print(f"[e2e] ⛔ 探针异常退出 rc={r.returncode} ⇒ {evid}")
    return finish(r.returncode, "probe_crashed", evidence=str(evid),
                  detail=f"探针异常退出 rc={r.returncode}")


if __name__ == "__main__":
    sys.exit(main())
