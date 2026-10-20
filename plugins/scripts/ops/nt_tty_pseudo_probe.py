#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_tty_pseudo_probe.py — neocode 真机矩阵「伪终端可验格」探针（证据三段式）。

## 为什么是 Python 不是 shell（ADR 裁决，不是偏好）
- `docs/architecture/adrs/ADR-RUST-PYTHON-SEAM-2026-10-15.md` §2 三层分工：
  L-Gate（Shell）只做「30 行内、只报告」的门；本探针要驱动 pty、解析 ANSI、
  重建屏幕 ⇒ 越界 ⇒ 归 L-Capability（Python3 stdlib-only）。
- ⛔ **BSD `script` 不能当驱动用**（本仓已录，见
  `docs/sessions/2026-10/handoff-2026-10-05-authorization-audit-and-inert-defenses.md`
  §236）：`printf … | script -q /dev/null cmd` 会先送 EOF（`^D`）再送正文，
  管道输入**到达顺序错乱** ⇒ 无法喂「Esc 阶梯」「Ctrl+B」「SGR 鼠标」这类
  需要**定时**输入序列的探针。`pty.fork()` + `TIOCSWINSZ` 才能精确驱动。
  （2026-10-20 本机实测复现：`script` 版输出为 `^Dhello-from-pipe`，EOF 先到。）

## 覆盖哪些矩阵格（`docs/architecture/neocode/NEOCODE-TTY-MATRIX.md`）
| 探针 | 矩阵格 | 伪终端能证什么 |
|---|---|---|
| P1 | T1-4 | 120 列（≥93 阈值）Ctrl+B 分栏开关真在渲染层生效 |
| P2 | T1-4 | 92 列（<93）窄端 Ctrl+B **无操作** |
| P3 | T1-3 | Esc 阶梯·help 臂（`?` 开 → Esc 关） |
| P4 | T1-3 | Esc 阶梯·命令板臂（Alt+L 开 → Esc 关） |
| P5 | T1-3 | Esc 阶梯·中断臂（回合在飞时 Esc → 「已请求中断当前问答」） |
| P6 | T1-2 | 流式 chunk **渐进**上屏（先见 CHUNK-ONE，后见 CHUNK-TWO）＋无残缺 ANSI 序列 |
| P7 | T1-5 | SGR 鼠标事件被接收、鼠标跟踪已开、拖选不崩、Ctrl+Q 干净退出 |
| P8 | T2-3 | 非 TTY（管道）下 `--tui` **有提示**回退行式、stdout 无 alt-screen 序列 |

## 明确**不**覆盖（不可自动化，环境事实）
- **T6 Kitty 真实像素渲染**：伪终端不发 APC 像素协议、也不做字形栅格化 ⇒
  伪终端最多证「APC 帧发得出去」（传输层，T1-6 已机证），**像素渲染只能在
  Kitty/WezTerm/Ghostty 真终端上看**。
- **手感类**（T1-5 拖选手感、T2-1 滚轮手感、T2-2 拖选复制手感）：伪终端能发
  事件、能证契约（不崩/不改滚动），**手感不可自动化** ⇒ 真机窗口。
- **T1-2 真实 LLM 流**：本探针用**本地模型桩**（假 `opencode`，见下）产生
  流，证的是「TUI 渲染层对流式 chunk 的处理」；真实厂商流式（网络/分块差异）
  仍属真机窗口。

## 隔离（不碰人类状态、不碰仓库）
- `HOME` → `mktemp -d`（晶体记忆/审批档案落临时家目录）。
- `PATH` 前置一个**桩目录**，内含假 `opencode`（模式 fail/hang/stream）：
  子进程调模型 CLI 时命中桩 ⇒ 离线、确定性、无计费、无外联。
  ⚠️ 桩**只对子进程生效**（本进程 env 不改），且只遮 `opencode` 一个名字。
- 临时目录退出时删除（`--keep` 保留以便贴证据）。

## ⛔ 纪律
- **本脚本绝不调用 cargo**（不构建、不测试）。只用**已存在**的
  `target/debug/{ntcode,neocode}`；缺失 ⇒ 判 BLOCKED（退出码 2），不代跑构建。
- **不改仓库任何受版本控制文件**：全部产物落临时目录。

## 用法 / 退出码
  python3 plugins/scripts/ops/nt_tty_pseudo_probe.py --selftest   # 纯函数夹具（离线、秒级）
  python3 plugins/scripts/ops/nt_tty_pseudo_probe.py              # 跑全部活探针
  python3 plugins/scripts/ops/nt_tty_pseudo_probe.py --only P1,P5  # 跑指定探针
  python3 plugins/scripts/ops/nt_tty_pseudo_probe.py --keep        # 保留临时目录（贴证据用）
  退出码：0=全 PASS · 1=有 FAIL · 2=用法错/环境缺（BLOCKED）

## 判据纪律（对齐 R-GRAN / LESSONS-2026-10-08）
- **屏幕重建后再判 marker**：ratatui 逐字定位渲染（每字之间夹 `ESC[row;colH`），
  ⇒ 原始字节流里「内需/结论/池」**不连续**，直接 grep 字节流会**假红**。
  本脚本把字节流重建成字符网格再比对（宽度感知：CJK 宽 2）。
- marker 比对**去空白**（渲染会换行切断短语）。
- 每个探针输出三段式：**命令 / 期望输出 / 实际输出**，外加判定行。
"""

from __future__ import annotations

import argparse
import errno
import fcntl
import os
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
import unicodedata
from typing import Callable, Dict, List, Optional, Sequence, Tuple

# --------------------------------------------------------------------------
# 常量：marker（取自渲染源码，勿凭印象写）
# --------------------------------------------------------------------------

M_SIDEBAR = "内需/结论/池"        # nt_tui_app.rs:3536 侧栏 block 标题
M_HELP = "键位（v2事件驱动）"     # nt_tui_app.rs:3723 帮助面板首行
M_LAUNCHPAD = "走焦点环"          # nt_tui_app.rs:3193 命令板提示行
M_INTERRUPT = "已请求中断当前问答"  # nt_tui_app.rs:1895 中断臂 transcript 标记
M_CHUNK1 = "CHUNK-ONE"           # 模型桩第 1 块
M_CHUNK2 = "CHUNK-TWO"           # 模型桩第 2 块

# 键序列（crossterm 解析口径）
K_CTRL_B = b"\x02"
K_CTRL_Q = b"\x11"
K_ESC = b"\x1b"
K_ALT_L = b"\x1bl"
K_HELP = b"?"
# SGR 鼠标：<btn;col;rowM/M（1006 模式）；btn 64=上滚 65=下滚 0=按下 32=拖动
M_WHEEL_UP = b"\x1b[<64;10;5M"
M_WHEEL_DOWN = b"\x1b[<65;10;5M"
M_PRESS = b"\x1b[<0;10;5M"
M_DRAG = b"\x1b[<32;12;5M"
M_RELEASE = b"\x1b[<0;10;5m"

# 模型桩（假 `opencode`）：只遮这一个命令名，子进程专用
STUB_FAIL = '#!/bin/sh\necho "nt_tty_pseudo_probe: stub-model(fail)" >&2\nexit 3\n'
STUB_HANG = '#!/bin/sh\nsleep 20\n'
STUB_STREAM = (
    "#!/bin/sh\n"
    "printf '{\"part\":{\"type\":\"text\",\"text\":\"CHUNK-ONE\"}}\\n'\n"
    "sleep 1.5\n"
    "printf '{\"part\":{\"type\":\"text\",\"text\":\"CHUNK-TWO\"}}\\n'\n"
    "printf '{\"part\":{\"type\":\"step-finish\"}}\\n'\n"
)

ANSI_WS = re.compile(r"\s+")


def norm(text: str) -> str:
    """去全部空白（渲染换行会切断短语，比对前须归一）。"""
    return ANSI_WS.sub("", text)


def has(screen: str, marker: str) -> bool:
    return norm(marker) in norm(screen)


# --------------------------------------------------------------------------
# 终端屏幕仿真：字节流 → 字符网格
# --------------------------------------------------------------------------

def render_screen(raw: bytes, rows: int, cols: int) -> str:
    """把 pty 捕获的字节流重建成「当前屏幕」文本（宽度感知）。"""
    return "\n".join("".join(r).rstrip() for r in build_grid(raw, rows, cols))


def build_grid(raw: bytes, rows: int, cols: int) -> List[List[str]]:
    """把 pty 捕获的字节流重建成字符网格（宽度感知；CJK 占 2 格）。

    只支持 ratatui/crossterm 实际发出的子集：CUP(H/f)、ED(J)、EL(K)、
    CUU/CUD/CUF/CUB(C/D)、CHA(G)、SGR(m) 及可打印文本；其余 CSI/OSC 忽略。
    """
    grid = [[" "] * cols for _ in range(rows)]
    row = col = 0
    i = 0
    n = len(raw)

    def put(ch: str) -> None:
        nonlocal row, col
        if not (0 <= row < rows) or col < 0:
            return
        width = 2 if unicodedata.east_asian_width(ch) in ("W", "F") else 1
        if col < cols:
            grid[row][col] = ch
            for k in range(1, width):
                if col + k < cols:
                    grid[row][col + k] = ""
        col += width

    while i < n:
        b = raw[i]
        if b == 0x1B:
            nxt = raw[i + 1] if i + 1 < n else b""
            if nxt == 0x5B:  # CSI
                j = i + 2
                while j < n and not (0x40 <= raw[j] <= 0x7E):
                    j += 1
                if j >= n:
                    break  # 流尾的残缺 CSI（撕裂探针要抓这个）
                params = raw[i + 2:j].decode("latin1")
                final = chr(raw[j])
                digits = [int(x) for x in re.findall(r"\d+", params)]
                first = digits[0] if digits else 0
                if final in "Hf":
                    row = (first - 1) if first else 0
                    col = (digits[1] - 1) if len(digits) > 1 and digits[1] else 0
                elif final == "J":
                    mode = digits[0] if digits else 0
                    if mode == 2:
                        grid = [[" "] * cols for _ in range(rows)]
                    elif mode == 0:
                        for c in range(col, cols):
                            grid[row][c] = " "
                        for r in range(row + 1, rows):
                            grid[r] = [" "] * cols
                    elif mode == 1:
                        for c in range(0, min(col + 1, cols)):
                            grid[row][c] = " "
                        for r in range(0, row):
                            grid[r] = [" "] * cols
                elif final == "K":
                    mode = digits[0] if digits else 0
                    if mode == 0:
                        for c in range(col, cols):
                            grid[row][c] = " "
                    elif mode == 1:
                        for c in range(0, min(col + 1, cols)):
                            grid[row][c] = " "
                    else:
                        grid[row] = [" "] * cols
                elif final == "A":
                    row = max(0, row - (first or 1))
                elif final == "B":
                    row = min(rows - 1, row + (first or 1))
                elif final == "C":
                    col = min(cols - 1, col + (first or 1))
                elif final == "D":
                    col = max(0, col - (first or 1))
                elif final == "G":
                    col = (first - 1) if first else 0
                i = j + 1
                continue
            if nxt == 0x5D:  # OSC（terminfo 查询回复等）→ 跳过到 BEL / ST
                j = i + 2
                while j < n:
                    if raw[j] == 0x07:
                        j += 1
                        break
                    if raw[j] == 0x1B and j + 1 < n and raw[j + 1] == 0x5C:
                        j += 2
                        break
                    j += 1
                i = j
                continue
            if nxt in (0x28, 0x29, 0x2A):  # 字符集选择
                i += 3
                continue
            i += 2
            continue
        if b == 0x0D:
            col = 0
            i += 1
            continue
        if b == 0x0A:
            row = min(rows - 1, row + 1)
            i += 1
            continue
        if b == 0x08:
            col = max(0, col - 1)
            i += 1
            continue
        if b == 0x09:
            col = min(cols - 1, (col // 8 + 1) * 8)
            i += 1
            continue
        if b < 0x20:
            i += 1
            continue
        length = 4 if b >= 0xF0 else 3 if b >= 0xE0 else 2 if b >= 0xC0 else 1
        try:
            ch = raw[i:i + length].decode("utf-8")
        except UnicodeDecodeError:
            ch = "?"
        put(ch)
        i += length
    return grid


def torn_sequences(raw: bytes) -> List[str]:
    """抓流里的残缺 ANSI 序列（撕裂代理判据）：流尾未闭合的 CSI/OSC。"""
    torn: List[str] = []
    i = 0
    n = len(raw)
    while i < n:
        if raw[i] != 0x1B:
            i += 1
            continue
        if i + 1 >= n:
            torn.append("ESC@EOF")
            break
        nxt = raw[i + 1]
        if nxt == 0x5B:
            j = i + 2
            while j < n and not (0x40 <= raw[j] <= 0x7E):
                j += 1
            if j >= n:
                torn.append(raw[i:].decode("latin1", "replace")[:32])
                break
            i = j + 1
            continue
        if nxt == 0x5D:
            j = i + 2
            closed = False
            while j < n:
                if raw[j] == 0x07:
                    j += 1
                    closed = True
                    break
                if raw[j] == 0x1B and j + 1 < n and raw[j + 1] == 0x5C:
                    j += 2
                    closed = True
                    break
                j += 1
            if not closed:
                torn.append(raw[i:].decode("latin1", "replace")[:32])
                break
            i = j
            continue
        i += 2
    return torn


# --------------------------------------------------------------------------
# pty 会话
# --------------------------------------------------------------------------

class PtySession:
    """一个伪终端会话：可设窗口尺寸、可定时喂键、可随时取「到目前为止的字节」。"""

    def __init__(self, argv: Sequence[str], env: Dict[str, str], rows: int, cols: int):
        self.argv = list(argv)
        self.env = env
        self.rows = rows
        self.cols = cols
        self.buf = bytearray()
        self.pid = -1
        self.fd = -1
        self.exit_code: Optional[int] = None

    def __enter__(self) -> "PtySession":
        pid, fd = pty.fork()
        if pid == 0:  # 子进程
            try:
                os.environ.clear()
                os.environ.update(self.env)
                os.execv(self.argv[0], self.argv)
            except Exception:  # pragma: no cover - 子进程兜底
                os._exit(127)
        self.pid = pid
        self.fd = fd
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", self.rows, self.cols, 0, 0))
        return self

    def __exit__(self, *_exc) -> None:
        self.close()

    def write(self, data: bytes) -> bool:
        """喂键；子进程已退出（pty 已拆）时返回 False，不抛。"""
        try:
            os.write(self.fd, data)
            return True
        except OSError:
            return False

    def pump(self, seconds: float) -> None:
        """读 seconds 秒（其间可被外部喂键）。到 EOF 即止。"""
        deadline = time.time() + seconds
        while time.time() < deadline:
            try:
                r, _, _ = select.select([self.fd], [], [], 0.05)
            except OSError:
                return
            if not r:
                continue
            try:
                chunk = os.read(self.fd, 65536)
            except OSError as exc:
                if exc.errno in (errno.EIO, errno.EBADF):
                    return
                raise
            if not chunk:
                return
            self.buf.extend(chunk)

    def snapshot(self) -> bytes:
        return bytes(self.buf)

    def screen(self) -> str:
        return render_screen(self.snapshot(), self.rows, self.cols)

    def wait_exit(self, timeout: float) -> Optional[int]:
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.1)
            try:
                pid, status = os.waitpid(self.pid, os.WNOHANG)
            except ChildProcessError:
                return self.exit_code
            if pid:
                self.exit_code = os.waitstatus_to_exitcode(status)
                return self.exit_code
        return None

    def close(self) -> None:
        if self.pid > 0:
            try:
                os.kill(self.pid, signal.SIGKILL)
            except OSError:
                pass
            try:
                os.waitpid(self.pid, 0)
            except OSError:
                pass
            self.pid = -1
        if self.fd >= 0:
            try:
                os.close(self.fd)
            except OSError:
                pass
            self.fd = -1


def wait_for_screen(session: PtySession, predicate: Callable[[str], bool],
                    timeout: float, tick: float = 0.1) -> Tuple[bool, float]:
    """轮询直到屏幕满足 predicate（或超时）。返回 (命中?, 用时秒)。"""
    start = time.time()
    while time.time() - start < timeout:
        session.pump(tick)
        if predicate(session.screen()):
            return True, time.time() - start
    return False, time.time() - start


# --------------------------------------------------------------------------
# 探针结果
# --------------------------------------------------------------------------

class ProbeResult:
    def __init__(self, pid: str, cell: str, title: str, command: str,
                 expected: str, actual: str, verdict: str):
        self.pid = pid
        self.cell = cell
        self.title = title
        self.command = command
        self.expected = expected
        self.actual = actual
        self.verdict = verdict

    def render(self) -> str:
        return (
            f"=== {self.pid} [{self.cell}] {self.title} " + "=" * max(4, 46 - len(self.title))
            + "\n"
            f"命令: {self.command}\n"
            f"期望: {self.expected}\n"
            f"实际: {self.actual}\n"
            f"判定: {self.verdict}\n"
        )


# --------------------------------------------------------------------------
# 环境准备
# --------------------------------------------------------------------------

class Env:
    def __init__(self, bin_dir: str, keep: bool):
        self.bin_dir = os.path.abspath(bin_dir)
        self.keep = keep
        self.tmp = tempfile.mkdtemp(prefix="nt_tty_pseudo_probe_")
        self.home = os.path.join(self.tmp, "home")
        self.stub = os.path.join(self.tmp, "stub")
        os.makedirs(self.home, exist_ok=True)
        os.makedirs(self.stub, exist_ok=True)

    def ntcode(self) -> str:
        return os.path.join(self.bin_dir, "ntcode")

    def neocode(self) -> str:
        return os.path.join(self.bin_dir, "neocode")

    def child_env(self, stub_body: Optional[str] = None) -> Dict[str, str]:
        env = {
            "HOME": self.home,
            "TERM": "xterm-256color",
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "LANG": os.environ.get("LANG", "en_US.UTF-8"),
        }
        if stub_body is not None:
            stub_path = os.path.join(self.stub, "opencode")
            with open(stub_path, "w", encoding="utf-8") as fh:
                fh.write(stub_body)
            os.chmod(stub_path, 0o755)
            env["PATH"] = self.stub + ":" + env["PATH"]
        return env

    def cleanup(self) -> None:
        if self.keep:
            print(f"[keep] 临时目录保留：{self.tmp}")
            return
        shutil.rmtree(self.tmp, ignore_errors=True)


# --------------------------------------------------------------------------
# 探针实现
# --------------------------------------------------------------------------

def _wait_alt_screen(session: PtySession, timeout: float = 12.0) -> bool:
    """等 TUI 进 alternate screen（`ESC[?1049h`）——进 alt screen 之前不算界面就绪。"""
    deadline = time.time() + timeout
    while time.time() < deadline:
        session.pump(0.1)
        if b"\x1b[?1049h" in session.snapshot():
            return True
    return False


def _wait_stable(session: PtySession, seconds: float = 1.5) -> None:
    """等界面稳定（模型桩失败后界面会持续重绘，给一段静默期）。"""
    session.pump(seconds)


def probe_p1_sidebar_wide(env: Env) -> ProbeResult:
    cmd = ("pty 120x40 → target/debug/ntcode hello --tui --model probe/noop "
           "（PATH 前置模型桩 fail）→ 键入 Ctrl+B 两次")
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_FAIL), rows=40, cols=120) as s:
        _wait_alt_screen(s)
        _wait_stable(s, 2.0)
        s0 = s.screen()
        s.write(K_CTRL_B)
        s.pump(1.0)
        s1 = s.screen()
        s.write(K_CTRL_B)
        s.pump(1.0)
        s2 = s.screen()
        s.write(K_CTRL_Q)
        code = s.wait_exit(4.0)
    ok = has(s0, M_SIDEBAR) and not has(s1, M_SIDEBAR) and has(s2, M_SIDEBAR)
    actual = (f"S0(初始) 含「{M_SIDEBAR}」={has(s0, M_SIDEBAR)}；"
              f"S1(Ctrl+B 后) 含={has(s1, M_SIDEBAR)}；"
              f"S2(再按) 含={has(s2, M_SIDEBAR)}；退出码={code}")
    return ProbeResult(
        "P1", "T1-4", "宽端（120 列 ≥93）Ctrl+B 分栏开关",
        cmd,
        "初始含侧栏标题 → Ctrl+B 后不含 → 再按又含",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p2_sidebar_narrow(env: Env) -> ProbeResult:
    cmd = "pty 92x40（<93 阈值）→ 同 P1 → 键入 Ctrl+B"
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_FAIL), rows=40, cols=92) as s:
        _wait_alt_screen(s)
        _wait_stable(s, 2.0)
        s0 = s.screen()
        s.write(K_CTRL_B)
        s.pump(1.0)
        s1 = s.screen()
        s.write(K_CTRL_Q)
        code = s.wait_exit(4.0)
    ok = not has(s0, M_SIDEBAR) and not has(s1, M_SIDEBAR)
    actual = (f"S0(初始) 含「{M_SIDEBAR}」={has(s0, M_SIDEBAR)}；"
              f"S1(Ctrl+B 后) 含={has(s1, M_SIDEBAR)}；退出码={code}")
    return ProbeResult(
        "P2", "T1-4", "窄端（92 列 <93）Ctrl+B 无操作",
        cmd,
        "任何时刻都不含侧栏标题（分栏阈值 93 未达 ⇒ 键无操作）",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p3_esc_help(env: Env) -> ProbeResult:
    cmd = "pty 120x40 → ntcode --tui → 键入 '?' → 再键入 Esc"
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_FAIL), rows=40, cols=120) as s:
        _wait_alt_screen(s)
        _wait_stable(s, 2.0)
        s.write(K_HELP)
        s.pump(1.0)
        s1 = s.screen()
        s.write(K_ESC)
        s.pump(1.0)
        s2 = s.screen()
        s.write(K_CTRL_Q)
        code = s.wait_exit(4.0)
    ok = has(s1, M_HELP) and not has(s2, M_HELP)
    actual = (f"S1('?' 后) 含帮助面板={has(s1, M_HELP)}；"
              f"S2(Esc 后) 含={has(s2, M_HELP)}；退出码={code}")
    return ProbeResult(
        "P3", "T1-3", "Esc 阶梯·help 臂（? 开 / Esc 关）",
        cmd,
        "'?' 后帮助面板出现 → Esc 后消失（阶梯第一臂优先于中断臂）",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p4_esc_launchpad(env: Env) -> ProbeResult:
    cmd = "pty 120x40 → ntcode --tui → 键入 Alt+L（ESC l）→ 再键入 Esc"
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_FAIL), rows=40, cols=120) as s:
        _wait_alt_screen(s)
        _wait_stable(s, 2.0)
        s.write(K_ALT_L)
        s.pump(1.0)
        s1 = s.screen()
        s.write(K_ESC)
        s.pump(1.0)
        s2 = s.screen()
        s.write(K_CTRL_Q)
        code = s.wait_exit(4.0)
    ok = has(s1, M_LAUNCHPAD) and not has(s2, M_LAUNCHPAD)
    actual = (f"S1(Alt+L 后) 含命令板={has(s1, M_LAUNCHPAD)}；"
              f"S2(Esc 后) 含={has(s2, M_LAUNCHPAD)}；退出码={code}")
    return ProbeResult(
        "P4", "T1-3", "Esc 阶梯·命令板臂（Alt+L 开 / Esc 关）",
        cmd,
        "Alt+L 后命令板出现 → Esc 后消失（模态臂先于中断臂）",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p5_esc_interrupt(env: Env) -> ProbeResult:
    cmd = ("pty 120x40 → ntcode --tui（PATH 前置模型桩 hang：回合在飞）"
           "→ 等待 2.5s → 键入 Esc")
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_HANG), rows=40, cols=120) as s:
        _wait_alt_screen(s)
        s.pump(2.5)
        before = s.screen()
        s.write(K_ESC)
        s.pump(1.2)
        after = s.screen()
        s.write(K_CTRL_Q)
        code = s.wait_exit(4.0)
    ok = (not has(before, M_INTERRUPT)) and has(after, M_INTERRUPT)
    actual = (f"Esc 前含「{M_INTERRUPT}」={has(before, M_INTERRUPT)}；"
              f"Esc 后含={has(after, M_INTERRUPT)}；退出码={code}")
    return ProbeResult(
        "P5", "T1-3", "Esc 阶梯·中断臂（回合在飞时 Esc）",
        cmd,
        "回合在飞时按 Esc → 实录出现「已请求中断当前问答」",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p6_stream(env: Env) -> ProbeResult:
    cmd = ("pty 120x40 → ntcode --tui（PATH 前置模型桩 stream：CHUNK-ONE → 1.5s → CHUNK-TWO）"
           "→ 连续采样屏幕")
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_STREAM), rows=40, cols=120) as s:
        hit1, t1 = wait_for_screen(s, lambda sc: has(sc, M_CHUNK1), 12.0)
        mid = s.screen()
        hit2, t2 = wait_for_screen(s, lambda sc: has(sc, M_CHUNK2), 8.0)
        final = s.screen()
        torn = torn_sequences(s.snapshot())
        # 任务跑完（模型桩给了 step-finish）后 TUI 可能自行收尾退出 ⇒ 喂 Ctrl+Q 允许失败
        s.write(K_CTRL_Q)
        code = s.wait_exit(4.0)
    progressive = hit1 and (not has(mid, M_CHUNK2))
    ordered = has(final, M_CHUNK1) and has(final, M_CHUNK2)
    ok = bool(progressive and ordered and not torn)
    actual = (f"先见 {M_CHUNK1}={hit1}（t={t1:.1f}s，此时 {M_CHUNK2} 未现={not has(mid, M_CHUNK2)}）；"
              f"后见 {M_CHUNK2}={hit2}（t={t2:.1f}s）；末屏两段齐={ordered}；"
              f"残缺 ANSI 序列={len(torn)}；退出码={code}")
    return ProbeResult(
        "P6", "T1-2", "流式 chunk 渐进上屏（无撕裂代理判据）",
        cmd,
        f"{M_CHUNK1} 先于 {M_CHUNK2} 出现（渐进，非一次性重绘）；末屏两段齐全；流内无残缺 ANSI 序列",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p7_mouse(env: Env) -> ProbeResult:
    cmd = ("pty 120x40 → ntcode --tui → 喂 SGR 鼠标序列"
           "（滚轮↑↓ / 按下 / 拖动 / 抬起）→ Ctrl+Q 退出")
    with PtySession([env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
                    env.child_env(STUB_FAIL), rows=40, cols=120) as s:
        _wait_alt_screen(s)
        _wait_stable(s, 2.0)
        for seq in (M_WHEEL_UP, M_WHEEL_DOWN, M_WHEEL_UP, M_PRESS, M_DRAG, M_RELEASE):
            s.write(seq)
            s.pump(0.3)
        s.pump(1.0)
        after_mouse = s.screen()
        raw = s.snapshot()
        s.write(K_CTRL_Q)
        code = s.wait_exit(5.0)
    tracking = raw.count(b"\x1b[?1006h")
    panicked = b"panicked at" in raw
    # 退出码含义：Ctrl+Q 退的是「TUI 会话」，ntcode 的退出码取**回合终态**
    # （本探针用 fail 模型桩 ⇒ 回合终态 Stalled ⇒ rc=2），故只断言
    # 「进程自行退出（拿到退出码）」，不断言 rc=0（那是回合态，不是退出路径）。
    ok = (not panicked) and tracking >= 1 and code is not None
    actual = (f"鼠标跟踪开启(ESC[?1006h)={tracking} 次；panic={panicked}；"
              f"Ctrl+Q 后退出码={code}（None=未自行退出，被超时杀掉）")
    return ProbeResult(
        "P7", "T1-5", "SGR 鼠标事件被接收且不崩（手感另需真机）",
        cmd,
        "鼠标跟踪已开、喂序列后不 panic、Ctrl+Q 后进程自行退出（拿到退出码）",
        actual,
        "PASS" if ok else "FAIL",
    )


def probe_p8_non_tty(env: Env) -> ProbeResult:
    cmd = ("非 TTY（stdin=DEVNULL，stdout/stderr=PIPE，start_new_session ⇒ 无控制终端）"
           "→ target/debug/ntcode hello --tui")
    envv = env.child_env(STUB_FAIL)
    t0 = time.time()
    proc = subprocess.run(
        [env.ntcode(), "hello", "--tui", "--model", "probe/noop"],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, stdin=subprocess.DEVNULL,
        env=envv, start_new_session=True, timeout=40,
    )
    elapsed = time.time() - t0
    err = proc.stderr.decode("utf-8", "replace")
    out = proc.stdout.decode("utf-8", "replace")
    fallback = "回退行式" in err
    no_alt = "\x1b[?1049h" not in out
    ok = fallback and no_alt
    actual = (f"stderr 含「回退行式」={fallback}；stdout 含 alt-screen 序列={not no_alt}；"
              f"rc={proc.returncode}；耗时={elapsed:.1f}s")
    return ProbeResult(
        "P8", "T2-3", "非 TTY 下 --tui 有提示回退行式",
        cmd,
        "stderr 出现「回退行式」提示（非静默）；stdout 无 alt-screen 序列；不挂死",
        actual,
        "PASS" if ok else "FAIL",
    )


PROBES = [
    ("P1", probe_p1_sidebar_wide),
    ("P2", probe_p2_sidebar_narrow),
    ("P3", probe_p3_esc_help),
    ("P4", probe_p4_esc_launchpad),
    ("P5", probe_p5_esc_interrupt),
    ("P6", probe_p6_stream),
    ("P7", probe_p7_mouse),
    ("P8", probe_p8_non_tty),
]


# --------------------------------------------------------------------------
# --selftest：纯函数夹具（死/活两态都必须判对 —— 新门先证明自己会失败）
# --------------------------------------------------------------------------

def selftest() -> int:
    fails = []

    def check(name: str, cond: bool, detail: str = "") -> None:
        if cond:
            print(f"  ok   {name}")
        else:
            fails.append(name)
            print(f"  FAIL {name} {detail}")

    # 1) 屏幕仿真：CUP + 文本 + 换行 + ED
    raw = b"\x1b[1;1HAB\x1b[2;1HCD\x1b[2;3H\x1b[2J\x1b[1;1HXY"
    scr = render_screen(raw, 4, 10)
    check("emulator: CUP 定位 + ED 清屏 + 重绘", scr.splitlines()[0].startswith("XY")
          and "CD" not in scr, repr(scr))

    # 2) 宽度感知：CJK 占 2 格（后随字符落在第 3 格）
    grid = build_grid("内X".encode("utf-8"), 2, 6)
    check("emulator: CJK 宽 2", grid[0][0] == "内" and grid[0][1] == "" and grid[0][2] == "X",
          repr(grid[0]))

    # 3) marker 比对：去空白后仍命中（渲染换行切断短语）
    check("matcher: 去空白命中", has("键位（v2\n  事件驱动）", M_HELP))
    check("matcher: 不命中", not has("实录 区", M_HELP))

    # 4) 活/死两态（关键：新门必须能判红）
    live = render_screen("内".encode("utf-8") + "需/结论/池".encode("utf-8"), 3, 40)
    dead = render_screen(b"nothing here", 3, 40)
    check("fixture 活态必判真", has(live, M_SIDEBAR))
    check("fixture 死态必判假", not has(dead, M_SIDEBAR))

    # 5) 撕裂检测：流尾残缺 CSI 必须被抓
    check("torn: 残缺 CSI 被抓", bool(torn_sequences(b"abc\x1b[12;")))
    check("torn: 正常流不误报", not torn_sequences(b"abc\x1b[1;1Hxy\x1b[0m"))

    # 6) pty 机制自证：开一个真 pty 跑 /bin/sh（不碰 neotrix、不碰 cargo）
    try:
        envv = {"HOME": "/tmp", "TERM": "xterm-256color",
                "PATH": os.environ.get("PATH", "/usr/bin:/bin")}
        with PtySession(["/bin/sh", "-c", "printf 'PTY-OK'"], envv, rows=10, cols=40) as s:
            ok, _ = wait_for_screen(s, lambda sc: "PTY-OK" in sc, 5.0)
        check("pty: 真实伪终端可驱动（/bin/sh）", ok)
    except Exception as exc:  # pragma: no cover
        check("pty: 真实伪终端可驱动（/bin/sh）", False, repr(exc))

    print(f"selftest: {'PASS' if not fails else 'FAIL'} ({len(fails)} failed)")
    return 0 if not fails else 1


# --------------------------------------------------------------------------
# main
# --------------------------------------------------------------------------

def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(description="neocode 真机矩阵·伪终端探针（不调 cargo）")
    ap.add_argument("--selftest", action="store_true", help="纯函数夹具（离线秒级）")
    ap.add_argument("--only", default="", help="只跑指定探针（逗号分隔，如 P1,P5）")
    ap.add_argument("--bin-dir", default="target/debug", help="已构建二进制目录（默认 target/debug）")
    ap.add_argument("--keep", action="store_true", help="保留临时目录（贴证据用）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    only = {x.strip().upper() for x in args.only.split(",") if x.strip()}
    env = Env(args.bin_dir, args.keep)
    try:
        missing = [p for p in (env.ntcode(), env.neocode()) if not os.path.isfile(p)]
        if missing:
            print("BLOCKED：找不到已构建二进制 " + "、".join(missing))
            print("        本脚本**不代跑构建**（禁在此期间触发 cargo）。")
            print("        请在无并发编译时 `cargo build -p neotrix --bin ntcode --bin neocode`，再重跑。")
            return 2

        results: List[ProbeResult] = []
        for pid, fn in PROBES:
            if only and pid not in only:
                continue
            print(f"[{pid}] 运行中…", flush=True)
            try:
                results.append(fn(env))
            except Exception as exc:
                results.append(ProbeResult(pid, "?", pid, "(探针异常)", "无异常",
                                           f"{type(exc).__name__}: {exc}", "FAIL"))
        print()
        for res in results:
            print(res.render())
        failed = [r for r in results if r.verdict != "PASS"]
        print(f"汇总：{len(results) - len(failed)}/{len(results)} PASS"
              + (f"；FAIL：{'、'.join(r.pid for r in failed)}" if failed else ""))
        return 1 if failed else 0
    finally:
        env.cleanup()


if __name__ == "__main__":
    sys.exit(main())
