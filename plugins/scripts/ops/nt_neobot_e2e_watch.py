#!/usr/bin/env python3
"""nt_neobot_e2e_watch —— 真窗 e2e 的**持久化守门器**（后台长期等空闲窗口）。

为什么要有它（2026-10-20 实测）：
- `nt_neobot_e2e_run.py` 跑一轮的形态是「等空闲 → 备料 → 跑探针」；
  若这一轮没等到空闲（机器被他窗持续构建占住），它就以 rc=2 收摊 ⇒
  真窗 e2e **一次都没跑到**（实测：后台挂 90 分钟，rc=2 退出，探针没动过）。
- 「等空闲」这件事若只做一轮，等于把「能不能验」押在「恰好这一轮机器闲下来」上；
  守门任务要的是「迟早验到」⇒ 把「跑一轮」包成**可长期挂着的循环**：
  这轮没等到就睡一会儿再挂下一轮，直到真窗 e2e 真跑出结果。

用法：
    # 后台长期守（默认无限轮次；每轮等空闲 900s；两轮之间隔 120s）
    nohup python3 plugins/scripts/ops/nt_neobot_e2e_watch.py > /tmp/neobot-e2e-watch.log 2>&1 &

    # 人工收手：前台 Ctrl-C，或后台 kill（锁文件里就是 pid）
    kill $(cat "$TMPDIR/nt-neobot-e2e-watch.lock")

    # 人工收手（限定轮数，跑完就退）
    python3 plugins/scripts/ops/nt_neobot_e2e_watch.py --max-rounds 3

    # 只验循环控制流（不起探针、不碰 GUI、不等空闲）
    python3 plugins/scripts/ops/nt_neobot_e2e_watch.py --selftest

证据：
- 探针的证据目录由 runner 产出，形如 `$TMPDIR/rp-live-<时间戳>/`，
  内含 `report.md` 与各环截图/日志；目录路径由 runner 的摘要行给出，
  本脚本在**结束那一轮**时原样打印（历史轮的目录也留在 TMPDIR 里，可按时间找）。
- 本脚本自己的运行日志：起后台时重定向到的那个文件（如上例 /tmp/neobot-e2e-watch.log）。

退出码（本脚本）：
    0 = 真窗 e2e 全过（runner rc=0）
    1 = 探针红了（runner rc=1）—— 停了，要人看
    2 = 用尽 --max-rounds 仍未通过（人工收手的正常出口）
    3 = 守门器自身异常（runner 缺失 / 版本过旧 / runner 崩了没给摘要 / 探针异常退出）
  130 = 被 Ctrl-C 打断

runner（nt_neobot_e2e_run.py）的 rc 口径 —— 判据在 runner 里，本脚本只调它：
    0 = 探针全过；1 = 探针红（断言失败）；2 = 没等到空闲（或探针「测不了」）；3 = 备料失败
  ⇒ 本脚本据此的动作：rc0 收工退 0 / rc1 停退 1 / rc2、rc3 换一轮再挂（重试）。
    判据细节（全过/红/测不了/备料失败的区别）由 runner 的 `outcome` 摘要字段给出，
    本脚本按 `outcome` 判定，两者不自洽就当自身异常停下来让人看。
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
RUNNER = REPO / "plugins/scripts/ops/nt_neobot_e2e_run.py"
# runner 在 --json 模式下打摘要行的前缀（契约，见 runner 的 docstring）。
JSON_TAG = "NT_E2E_JSON "

DEFAULT_IDLE_TIMEOUT = 900   # 每轮给 runner 的等空闲窗口（秒）
DEFAULT_RETRY_SLEEP = 120    # 两轮之间的间隔（秒）

# 本轮怎么走
ACTION_PASS = "pass"    # 全过 -> 收工
ACTION_RED = "red"      # 红了 -> 停，要人看
ACTION_RETRY = "retry"  # 没等到空闲 / 备料失败 -> 下一轮
ACTION_ERROR = "error"  # 守门器自身异常 -> 停

# runner 的 outcome 契约：outcome -> (允许的 rc 集合, 守门器的动作)
#   rc 之所以要一起对：outcome 与 rc 不自洽说明 runner 出了别的问题（版本不匹配 /
#   契约漂移）⇒ 守门器必须**停**并让人看，而不是把它当「没等到空闲」空转。
#   注意 rc=2 有两种含义（没等到空闲 vs 探针「测不了」）—— 靠 outcome 区分，
#   但两者的动作都是「重试下一轮」，所以 rc 语义不变也不影响守门器的行为。
OUTCOME_CONTRACT: dict[str, tuple[set[int], str]] = {
    "pass": ({0}, ACTION_PASS),
    "probe_red": ({1}, ACTION_RED),
    "probe_unmeasurable": ({2}, ACTION_RETRY),
    "idle_timeout": ({2}, ACTION_RETRY),
    "prep_failed": ({3}, ACTION_RETRY),
    "probe_missing": ({3}, ACTION_RETRY),
    # 探针异常退出（崩溃/OOM/信号）⇒ 停，要人看；不能当「红」也不能当「重试」。
    "probe_crashed": (None, ACTION_ERROR),
}


def log(msg: str) -> None:
    print(msg, flush=True)


def decide(rc: int, summary: dict | None) -> tuple[str, str]:
    """按摘要契约判定本轮怎么走。返回 (动作, 理由)。"""
    if summary is None:
        return ACTION_ERROR, "runner 没给出摘要行（崩了？或版本过旧，没有 --json）"
    outcome = summary.get("outcome")
    if not isinstance(outcome, str):
        return ACTION_ERROR, f"摘要缺 outcome 字段：{summary!r}"
    contract = OUTCOME_CONTRACT.get(outcome)
    if contract is None:
        return ACTION_ERROR, f"未知 outcome：{outcome}（runner 版本与守门器契约不匹配）"
    allowed_rcs, action = contract
    if allowed_rcs is not None and rc not in allowed_rcs:
        return ACTION_ERROR, f"摘要与退出码不自洽 outcome={outcome} rc={rc}"
    detail = summary.get("detail") or ""
    if action == ACTION_PASS:
        return ACTION_PASS, detail or "探针全过"
    if action == ACTION_RED:
        return ACTION_RED, detail or "探针红（断言失败）"
    if action == ACTION_ERROR:
        return ACTION_ERROR, detail or f"outcome={outcome}"
    return ACTION_RETRY, detail or f"runner rc={rc}"


def drive(round_fn, max_rounds: int, sleep_secs: int, sleep_fn, log_fn) -> tuple[int, str]:
    """一轮接一轮地守。round_fn() -> (rc, summary|None)。返回 (退出码, 最后理由)。"""
    rounds = 0
    while True:
        rounds += 1
        rc, summary = round_fn()
        action, why = decide(rc, summary)
        log_fn(f"[watch] 第 {rounds} 轮结束 rc={rc} -> {action}：{why}")
        if action == ACTION_PASS:
            return 0, why
        if action == ACTION_RED:
            return 1, why
        if action == ACTION_ERROR:
            return 3, why
        # 只有「可重试」才会走到这里
        if max_rounds and rounds >= max_rounds:
            return 2, f"{why}（轮次用尽：{rounds}/{max_rounds}）"
        log_fn(f"[watch] 睡 {sleep_secs}s 后再挂一轮")
        sleep_fn(sleep_secs)


def run_runner_once(runner: Path, idle_timeout: int) -> tuple[int, dict | None]:
    """跑一轮 runner；把它的输出**实时**转录到本脚本 stdout，并收它的摘要行。"""
    cmd = [sys.executable, str(runner), "--idle-timeout", str(idle_timeout), "--json"]
    log(f"[watch] 起一轮：{' '.join(cmd)}")
    # PYTHONUNBUFFERED：runner 的 stdout 是管道（不是 tty）⇒ 默认块缓冲 ⇒
    # 「忙，继续等…」这类进度会攒着不出来，看守门日志的人会以为卡住了。
    env = {**os.environ, "PYTHONUNBUFFERED": "1"}
    proc = subprocess.Popen(
        cmd,
        cwd=str(REPO),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        bufsize=1,
        env=env,
    )
    summary: dict | None = None
    if proc.stdout is None:      # 管道建不起来（理论上不会）：不静默当成「没摘要」
        proc.wait()
        return proc.returncode, None
    for line in proc.stdout:
        sys.stdout.write(line)
        sys.stdout.flush()
        if line.startswith(JSON_TAG):
            try:
                parsed = json.loads(line[len(JSON_TAG):].strip())
            except json.JSONDecodeError:
                parsed = None
            if isinstance(parsed, dict):
                summary = parsed
    proc.wait()
    return proc.returncode, summary


def preflight(runner: Path) -> str | None:
    """起跑前的自检：runner 在不在、支不支持 --json 摘要。返回错误说明（None=可跑）。"""
    if not runner.exists():
        return f"找不到 runner：{runner}"
    try:
        r = subprocess.run(
            [sys.executable, str(runner), "--help"],
            capture_output=True, text=True, timeout=60, cwd=str(REPO),
        )
    except Exception as e:  # noqa: BLE001
        return f"runner --help 调用失败：{e}"
    if "--json" not in r.stdout:
        return "runner 版本过旧：没有 --json 开关，守门器拿不到证据目录"
    return None


def acquire_lock(lock_path: Path) -> str | None:
    """占一个锁文件，防重复起守门器（两个守门器会互相抢真窗焦点）。返回错误说明（None=拿到）。"""
    for _ in range(2):
        try:
            fd = os.open(str(lock_path), os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)
        except FileExistsError:
            try:
                pid = int(lock_path.read_text(encoding="utf-8").strip() or "0")
            except (OSError, ValueError):
                pid = 0
            alive = False
            if pid > 0:
                try:
                    os.kill(pid, 0)
                    alive = True
                except PermissionError:
                    # 别人的进程（信号发不动）⇒ 它**存在** ⇒ 锁是有效的，别抢。
                    alive = True
                except OSError:
                    alive = False
            if alive:
                return f"已有守门器在跑（pid={pid}）⇒ 本次不起。停它：kill {pid}"
            # 上一个守门器已经死了（锁是残的）=> 清掉重占
            lock_path.unlink(missing_ok=True)
            continue
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            fh.write(str(os.getpid()))
        return None
    return f"拿不到锁文件：{lock_path}"


class FixtureExhausted(Exception):
    """夹具序列被取完还在被调用 ⇒ 控制流多跑了几轮（判据坏了）。"""


def selftest() -> int:
    """夹具自证：不起进程、不碰 GUI，只验「循环控制流」。"""
    checks: list[tuple[str, bool]] = []

    def summary_for(outcome: str, rc: int, evidence: str | None = None) -> dict:
        return {"outcome": outcome, "rc": rc, "evidence": evidence, "detail": f"夹具 {outcome}"}

    def fake_round(seq: list[tuple[int, dict | None]], seen: list[int]):
        """按给定序列吐 (rc, summary)。

        序列取完还来要 ⇒ **抛异常**（不返回「没等到空闲」兜底）：
        否则一旦判据被改坏（例如把「红了」误判成「重试」），这里会**无限循环**
        —— 夹具从「报错」退化成「挂住」，等于测不出东西。
        """
        it = iter(seq)

        def fn() -> tuple[int, dict | None]:
            try:
                rc, summary = next(it)
            except StopIteration:
                raise FixtureExhausted("夹具序列取完了还来要 ⇒ 控制流多跑了轮次")
            seen.append(rc)
            return rc, summary

        return fn

    def run_drive(seq, max_rounds: int = 0, slept: list | None = None):
        """跑一轮 drive 并把「夹具序列取完」转成哨兵码 99（⇒ 判据坏了，不是通过）。"""
        seen: list[int] = []
        slept_list = slept if slept is not None else []
        try:
            rc, why = drive(
                fake_round(seq, seen),
                max_rounds=max_rounds, sleep_secs=120,
                sleep_fn=slept_list.append, log_fn=lambda m: None,
            )
        except FixtureExhausted:
            return 99, "夹具序列被取完（控制流多跑了轮次）", seen, slept_list
        return rc, why, seen, slept_list

    # ① 假 rc 序列 2 -> 2 -> 0：应停并退出 0，且中间睡过两次
    slept: list[int] = []
    rc, _why, seen, _ = run_drive([
        (2, summary_for("idle_timeout", 2)),
        (2, summary_for("idle_timeout", 2)),
        (0, summary_for("pass", 0, "/tmp/rp-live-selftest")),
    ], slept=slept)
    checks.append(("2->2->0 停且退出 0", rc == 0))
    checks.append(("2->2->0 跑满 3 轮", seen == [2, 2, 0]))
    checks.append(("2->2->0 中间睡 2 次", slept == [120, 120]))

    # ② 假 rc 序列 1：应停并退出 1，且**不睡**（红了要人看，不该继续等）
    slept2: list[int] = []
    rc2, _why2, seen2, _ = run_drive(
        [(1, summary_for("probe_red", 1, "/tmp/rp-live-red"))], slept=slept2)
    checks.append(("1 停且退出 1", rc2 == 1))
    checks.append(("1 只跑 1 轮", seen2 == [1]))
    checks.append(("1 不睡（红了立刻停）", slept2 == []))

    # ③ 备料失败（rc=3）应重试到下一轮，直到过
    rc3, _why3, seen3, _ = run_drive([
        (3, summary_for("prep_failed", 3)),
        (0, summary_for("pass", 0)),
    ])
    checks.append(("3->0 重试后退出 0", rc3 == 0))
    checks.append(("3->0 跑满 2 轮", seen3 == [3, 0]))

    # ④ --max-rounds 用尽：跑满仍没过 -> 退出 2（人工收手的出口）
    rc4, _why4, seen4, _ = run_drive([
        (2, summary_for("idle_timeout", 2)),
        (2, summary_for("idle_timeout", 2)),
        (0, summary_for("pass", 0)),
    ], max_rounds=2)
    checks.append(("轮次用尽退出 2", rc4 == 2))
    checks.append(("轮次用尽不多跑", seen4 == [2, 2]))

    # ⑤ 摘要缺失 -> 守门器自身异常（退出 3），不当作「没等到空闲」空转
    rc5, _why5, _seen5, _ = run_drive([(2, None)])
    checks.append(("摘要缺失退出 3", rc5 == 3))

    # ⑥ 摘要与 rc 不自洽 -> 退出 3（不拿不自洽的摘要当结论）
    rc6, _why6, _seen6, _ = run_drive([(1, summary_for("pass", 0))])
    checks.append(("摘要不自洽退出 3", rc6 == 3))

    # ⑦ 未知 rc -> 退出 3
    rc7, _why7, _seen7, _ = run_drive([(9, summary_for("pass", 9))])
    checks.append(("未知 rc 退出 3", rc7 == 3))

    # ⑦b 探针崩溃（outcome=probe_crashed）-> 停，退出 3（不能当红、也不能当重试）
    rc7b, _why7b, _seen7b, _ = run_drive([(139, {"outcome": "probe_crashed", "rc": 139,
                                                 "evidence": "/tmp/rp-live-crash",
                                                 "detail": "探针异常退出"})])
    checks.append(("探针崩溃退出 3", rc7b == 3))

    # ⑦c 未知 outcome -> 退出 3（契约漂移）
    rc7c, _why7c, _seen7c, _ = run_drive([(0, {"outcome": "whatever", "rc": 0})])
    checks.append(("未知 outcome 退出 3", rc7c == 3))

    # ⑧ 契约表本身：每个合法组合都判成预期动作
    checks.append(("契约 pass->0", decide(0, summary_for("pass", 0))[0] == ACTION_PASS))
    checks.append(("契约 probe_red->1", decide(1, summary_for("probe_red", 1))[0] == ACTION_RED))
    checks.append(("契约 idle_timeout->2", decide(2, summary_for("idle_timeout", 2))[0] == ACTION_RETRY))
    checks.append(("契约 probe_unmeasurable->2",
                   decide(2, summary_for("probe_unmeasurable", 2))[0] == ACTION_RETRY))
    checks.append(("契约 prep_failed->3", decide(3, summary_for("prep_failed", 3))[0] == ACTION_RETRY))
    checks.append(("契约 probe_missing->3", decide(3, summary_for("probe_missing", 3))[0] == ACTION_RETRY))
    # 同一个 rc=2 的两种 outcome 都要重试（这是「outcome 存在的意义」）
    checks.append(("契约 rc=2 两义都重试",
                   decide(2, summary_for("idle_timeout", 2))[0] == ACTION_RETRY
                   and decide(2, summary_for("probe_unmeasurable", 2))[0] == ACTION_RETRY))

    ok = True
    for name, good in checks:
        print(("ok  " if good else "FAIL") + " " + name)
        ok = ok and good
    print(f"selftest ok: {sum(1 for _n, g in checks if g)}/{len(checks)} 夹具全过"
          if ok else "selftest FAILED")
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser(description="真窗 e2e 持久化守门器（后台长期等空闲窗口）")
    ap.add_argument("--max-rounds", type=int, default=0,
                    help="最多守几轮（0 = 无限，默认）")
    ap.add_argument("--idle-timeout", type=int, default=DEFAULT_IDLE_TIMEOUT,
                    help=f"每轮给 runner 的等空闲窗口（秒，默认 {DEFAULT_IDLE_TIMEOUT}）")
    ap.add_argument("--retry-sleep", type=int, default=DEFAULT_RETRY_SLEEP,
                    help=f"两轮之间的间隔（秒，默认 {DEFAULT_RETRY_SLEEP}）")
    ap.add_argument("--selftest", action="store_true", help="只验循环控制流（不起进程、不碰 GUI）")
    args = ap.parse_args()

    if args.selftest:
        return selftest()

    err = preflight(RUNNER)
    if err:
        log(f"[watch] 起不来：{err}")
        return 3

    lock_path = Path(os.environ.get("TMPDIR", "/tmp")) / "nt-neobot-e2e-watch.lock"
    err = acquire_lock(lock_path)
    if err:
        log(f"[watch] 起不来：{err}")
        return 3

    log(f"[watch] 真窗 e2e 守门器起来了 pid={os.getpid()}")
    log(f"[watch] 轮次上限={args.max_rounds or '无限'} 每轮等空闲={args.idle_timeout}s "
        f"两轮间隔={args.retry_sleep}s")
    log(f"[watch] 停我：前台 Ctrl-C，或后台 kill {os.getpid()}"
        f"（锁文件 {lock_path} 里也是这个 pid）")
    # 记录每一轮的证据目录（红的/过的轮次才有）⇒ 收工时原样报出来，
    # 免得人去猜「那个 rp-live-* 在哪」。
    seen_evidence: list[str] = []

    def one_round() -> tuple[int, dict | None]:
        rc, summary = run_runner_once(RUNNER, args.idle_timeout)
        if summary and summary.get("evidence"):
            seen_evidence.append(str(summary["evidence"]))
        return rc, summary

    try:
        rc, why = drive(
            one_round,
            max_rounds=args.max_rounds,
            sleep_secs=args.retry_sleep,
            sleep_fn=time.sleep,
            log_fn=log,
        )
    except KeyboardInterrupt:
        log("[watch] 被 Ctrl-C 打断，收手")
        return 130
    finally:
        lock_path.unlink(missing_ok=True)

    if rc == 0:
        log("[watch] 结论：真窗 e2e 全过")
    elif rc == 1:
        log("[watch] 结论：探针红了 —— 停了，要人看")
    elif rc == 2:
        log(f"[watch] 结论：轮次用尽仍未通过（{why}）")
    else:
        log(f"[watch] 结论：守门器自身异常（{why}）")
    if seen_evidence:
        log(f"[watch] 证据目录（共 {len(seen_evidence)} 个，最新一个）：{seen_evidence[-1]}")
        for e in seen_evidence:
            log(f"[watch]   - {e}")
    else:
        log("[watch] 没有产出证据目录（各轮都在等空闲/备料阶段就退了）")
    return rc


if __name__ == "__main__":
    sys.exit(main())
