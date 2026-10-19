#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_neobot_realprobe.py — neobot 桌面壳「真窗」自动化回归门（real-window-probe 配方）。

## 为什么存在（假绿教训，2026-10-19）
`/tmp/build-harness-v2.py`（注入 mock `__TAURI__` 的评测 harness）给过**假绿**：
mock 绕过真 ACL（`plugin:event|listen` 被拒）⇒ 「harness 绿 ≠ 真窗绿」。
本门用**真窗**（WKWebView 真实渲染 + 真实点击/键盘 + 真实 DB 遥测）自动化
NEOBOT-PRODUCT-READINESS-2026-10-19 §1 P0（发送链路整条静默死）与之同批
§5#5（启动期依赖提示面）的**核心回归环**。

## 门覆盖（三环，全部真窗）
  R1 boot 亮：隔离实例启动 ⇒ 窗口出现 + 遥测(probe_chat_target)=1 + 红扫横幅在（目标端口死）
  R2 重试隐：起假监听(:port) ⇒ 点【重试】 ⇒ 横幅消失 + 遥测=2；杀监听
  R3 发送失败重亮：点输入域 ⇒ 剪贴板粘贴自检文本 ⇒ Enter ⇒ 横幅重亮 + 遥测=3
  R4 任务面详情：种子任务（schema 自适应 sqlite）⇒ ⌘K「任务」⇒ 点任务行 ⇒
     ledger 出现 task_steps 行（IPC 真达 Rust）+ 步骤绿点渲染（回归 taskId 类「IPC 静默死」；
     修前 fail 态 = ledger 恒 0 + 细节区「加载失败」）
（手动核对剩两环见 survey §5#5：× 关闭不持久 / 重启必再亮；本门 v1 未覆盖，
shortcut: 记为 --deep 的候选扩展，何时回访=门被用作发布前回归时）

## 三面对账（real-window-probe 判据）
  进程面：winlist 新窗口 + AX window 边界互证 + 清理后窗口消失
  视觉面：screencapture -l <wid>（与 z-order 无关）→ 纯 stdlib BMP 解析红扫
  遥测面：隔离数据目录内 SQLite ledger（surface=settings / detail=probe_chat_target）

## 隔离设计（不碰人类状态）
  实例经 `NEOBOT_DATA_DIR=<mktemp>` 起独立数据目录（load_config 口径，main.rs），
  env 仅喂本进程：`NEOBOT_ENGINE=http` + `NEOBOT_BASE_URL=http://127.0.0.1:<自选死端口>/v1`
  + `NEOBOT_MODEL` + `NEOBOT_THEME=light`；其余 NEOBOT_* 一律剥除 ⇒ 确定性全由门掌控。
  人类正在跑的 neobot 实例不受影响（窗口检测靠「启动前 winlist 集合差 + AX 定位互证」）。

## 动作自证（SKILL 判据 1/2）
  点击 = raise → verify frontmost → click，同一次 osascript 原子完成；`click at` 的返回
  即「被点中的元素名」（拿不到即 CLICK-ERR，换 cliclick 前必再 raise+verify）。
  ⛔ 不盲点：拿不到自证就不当作数，宁可判红。

## 用法 / 退出码
  python3 plugins/scripts/ops/nt_neobot_realprobe.py --selftest   # 纯函数夹具（CI 接线形态）
  python3 plugins/scripts/ops/nt_neobot_realprobe.py              # live 真窗三环（需 Aqua 会话）
  退出码：0 全过 / 1 真红（产品级） / 2 测不了（前置不满足，⛔ 不当作通过）

## 登记
  .neotrix/task-index.json id=nt-neobot-realprobe；CI desktop job 仅接 --selftest
  形态（live 需 GUI 会话 + 辅助功能/屏幕录制权限，CI 不可跑）。
"""
from __future__ import annotations

import argparse
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
APP_DEFAULT = REPO / "desktop-ui/target/release/neobot"
SKILL_DIR = REPO / "plugins/skills/dev-tools/real-window-probe"
CLICLICK = shutil.which("cliclick") or (
    "/opt/homebrew/bin/cliclick" if Path("/opt/homebrew/bin/cliclick").exists() else None
)
DETAIL = "probe_chat_target"


# ─────────────────────────── 基础工具 ───────────────────────────

def sh(cmd, timeout=30, input=None):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, input=input)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(cmd, 124, "", f"TIMEOUT after {timeout}s")
    except FileNotFoundError as e:
        return subprocess.CompletedProcess(cmd, 127, "", str(e))


def osa(script, timeout=90):
    """osascript -e；返回 stdout.strip()，出错返回 OSA-ERR(...) 供调用方判别。"""
    r = sh(["osascript", "-e", script], timeout=timeout)
    if r.returncode != 0:
        return f"OSA-ERR({r.returncode}): {r.stderr.strip()[:300]}"
    return r.stdout.strip()


# ─────────────────────────── BMP（纯 stdlib） ───────────────────────────

class Shot:
    """screencapture -t bmp 产物（32bpp BGRA，可负高=top-down）与夹具（24bpp BGR）共用。"""

    def __init__(self, data, off, w, h, bpp, top_down):
        self.data, self.off, self.w, self.h, self.bpp = data, off, w, abs(h), bpp
        self.top_down = top_down
        self.bytespp = bpp // 8
        self.stride = ((w * self.bytespp + 3) // 4) * 4

    @staticmethod
    def load(path):
        d = Path(path).read_bytes()
        if d[:2] != b"BM":
            raise ValueError("not a BMP")
        off = struct.unpack_from("<I", d, 10)[0]
        w, h = struct.unpack_from("<ii", d, 18)
        bpp = struct.unpack_from("<H", d, 28)[0]
        return Shot(d, off, w, h, bpp, h < 0)

    def rowbase(self, y):
        return self.off + (y if self.top_down else self.h - 1 - y) * self.stride

    def rgb(self, x, y):
        i = self.rowbase(y) + x * self.bytespp
        return (self.data[i + 2], self.data[i + 1], self.data[i])

    def lum(self, x, y):
        i = self.rowbase(y) + x * self.bytespp
        d = self.data
        return (d[i + 2] * 299 + d[i + 1] * 587 + d[i] * 114) // 1000


def write_bmp(path, w, h, rows_rgb):
    """夹具写出（bottom-up 24bpp）。rows_rgb[y][x] = (r,g,b)。"""
    row_size = (w * 3 + 3) & ~3
    body = bytearray()
    for y in range(h - 1, -1, -1):
        row = bytearray()
        for (r, g, b) in rows_rgb[y]:
            row += bytes((b, g, r))
        row += b"\x00" * (row_size - len(row))
        body += row
    header = b"BM" + struct.pack("<IHHI", 14 + 40 + len(body), 0, 0, 14 + 40)
    info = struct.pack("<IiiHHIIiiII", 40, w, h, 1, 24, 0, len(body), 2835, 2835, 0, 0)
    Path(path).write_bytes(header + info + bytes(body))


def scan_banner(shot):
    """红扫横幅。判据：某行红样本 >=100（x 步 4，即 >=400 红 px）且 bbox 宽 >=800px。
    返回 (present, (x0,y0,x1,y1) px)。阈值设计：红色长文本行（稀疏红）的样本数
    <<100，不足以伪阳；横幅边框行 >=340。"""
    d, bs, w = shot.data, shot.bytespp, shot.w
    rows = []
    for y in range(shot.h):
        rb = shot.rowbase(y)
        cnt = 0
        mn = mx = None
        for x in range(0, w, 4):
            i = rb + x * bs
            if d[i + 2] > 170 and d[i + 1] < 110 and d[i] < 110:
                cnt += 1
                if mn is None:
                    mn = x
                mx = x
        if cnt >= 100:
            rows.append((y, mn, mx))
    if not rows:
        return False, None
    y0, y1 = rows[0][0], rows[-1][0]
    x0 = min(r[1] for r in rows)
    x1 = max(r[2] for r in rows)
    if (x1 - x0) < 800:
        return False, None
    return True, (x0, y0, x1, y1)


def dark_count(shot, x0, y0, x1, y1, thr=130):
    """区域暗像素计数（浅色主题下=文字；用于「粘贴后文本真的出现」校验）。"""
    c = 0
    for y in range(max(0, y0), min(shot.h, y1), 2):
        for x in range(max(0, x0), min(shot.w, x1), 2):
            if shot.lum(x, y) < thr:
                c += 1
    return c


def scan_input_row(shot):
    """像素回退：找输入壳上下边框（浅色主题长灰 run），返回中点 (x,y) px 或 None。"""
    hits = []
    for y in range(int(shot.h * 0.68), int(shot.h * 0.97)):
        rb = shot.rowbase(y)
        n = 0
        mn = mx = None
        for x in range(int(shot.w * 0.15), int(shot.w * 0.85), 2):
            i = rb + x * shot.bytespp
            d = shot.data
            lum = (d[i + 2] * 299 + d[i + 1] * 587 + d[i] * 114) // 1000
            if 140 <= lum <= 242:
                n += 1
                if mn is None:
                    mn = x
                mx = x
        if n >= 400:
            hits.append((y, mn, mx))
    if len(hits) >= 2:
        xs = [h[1] for h in hits] + [h[2] for h in hits]
        return ((min(xs) + max(xs)) // 2, (hits[0][0] + hits[-1][0]) // 2)
    return None


# ─────────────────────────── winlist / AX ───────────────────────────

def parse_winlist(text):
    rows = []
    for line in text.splitlines():
        parts = line.split("\t")
        if len(parts) == 4 and parts[0].isdigit():
            try:
                x, y, w, h = (int(float(v)) for v in parts[3].split(","))
                rows.append({"id": int(parts[0]), "owner": parts[1], "title": parts[2],
                             "x": x, "y": y, "w": w, "h": h})
            except ValueError:
                continue
    return rows


def build_winlist(dest):
    src = SKILL_DIR / "winlist.swift"
    if not src.exists():
        return None
    r = sh(["swiftc", "-O", str(src), "-o", str(dest)], timeout=180)
    if r.returncode != 0 or not Path(dest).exists():
        return None
    return str(dest)


# ⚠️ 配方铁律（2026-10-19 实测）：必须先把 `entire contents` 存进变量再遍历。
# 写成 `repeat with e in (entire contents of w)` 内联式会静默返回空表（<=1s、无报错），
# 而且不是稳定性问题——变量式连测 2/2 成功（total=90/91），内联式 3/3 失败。
# ⚠️ 铁律（2026-10-19 真窗实测）：以 `unix id` 匹配目标进程一律手动遍历 `every process`；
# ⛔ 不用 `first process whose unix id is N`（该 whose 形式实测不可靠）。
# 命中后 `contents of p` 解引用再 `tell targetProc`；找不到 → 返回 "NO-PROC"。
OSACOMPILE = Path("/usr/bin/osacompile")

_FIND_PROC_TPL = """  set targetProc to missing value
  repeat with p in (every process)
    try
      if (unix id of p) is {pid} then
        set targetProc to contents of p
        exit repeat
      end if
    end try
  end repeat
  if targetProc is missing value then return "NO-PROC"
"""

AX_ENUM_TPL = """with timeout of 60 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  tell targetProc
    set all to entire contents of window 1
    set out to ""
    repeat with e in all
      try
        set r to role of e
        if (r is "AXTextArea") or (r is "AXButton") then
          set pp to position of e
          set sw to 0
          set shh to 0
          try
            set ss to size of e
            set sw to item 1 of ss
            set shh to item 2 of ss
          end try
          set dd to ""
          try
            set dd to (description of e) as string
          end try
          set tt to ""
          try
            set tt to (title of e) as string
          end try
          set out to out & r & "|" & (item 1 of pp) & "|" & (item 2 of pp) & "|" & sw & "|" & shh & "|" & dd & "|" & tt & linefeed
        end if
      end try
    end repeat
    return out
  end tell
end tell
end timeout"""


def ax_elements(pid):
    """角色+位置+尺寸+描述+标题（只取 AXTextArea/AXButton，控制每元素往返数）。
    返回 list[dict]；失败（AX 树闪断/超时）重试 3 次，仍空 = 不可用。"""
    for _ in range(3):
        out = osa(AX_ENUM_TPL.format(pid=int(pid)), timeout=90)
        if out and not out.startswith("OSA-ERR"):
            els = []
            for line in out.splitlines():
                f = line.split("|")
                if len(f) == 7 and f[0] in ("AXTextArea", "AXButton"):
                    try:
                        els.append({"role": f[0], "x": int(f[1]), "y": int(f[2]),
                                    "w": int(f[3]), "h": int(f[4]),
                                    "desc": "" if f[5] == "missing value" else f[5],
                                    "title": "" if f[6] == "missing value" else f[6]})
                    except ValueError:
                        continue
            if els:
                return els
            time.sleep(1)
    return []


AX_WIN_TPL = """with timeout of 15 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  tell targetProc
    set pp to position of window 1
    set ss to size of window 1
    return ((item 1 of pp) as string) & "," & ((item 2 of pp) as string) & "|" & ((item 1 of ss) as string) & "," & ((item 2 of ss) as string)
  end tell
end tell
end timeout"""


def ax_window_bounds(pid):
    out = osa(AX_WIN_TPL.format(pid=int(pid)), timeout=25)
    try:
        pos, size = out.split("|")
        x, y = (int(v.strip()) for v in pos.split(","))
        w, h = (int(v.strip()) for v in size.split(","))
        return x, y, w, h
    except Exception:
        return None


AX_RAISE_TPL = """with timeout of 15 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  set frontmost of targetProc to true
  delay 0.4
  if frontmost of targetProc then return "OK"
  return "NOT-FRONTMOST"
end tell
end timeout"""

AX_CLICK_TPL = """with timeout of 25 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  set frontmost of targetProc to true
  delay 0.35
  if not (frontmost of targetProc) then return "FRONTMOST-FAIL"
  try
    set hit to (click at {{{x}, {y}}})
    return "HIT:" & (hit as string)
  on error errMsg number errNum
    return "CLICK-ERR:" & errNum
  end try
end tell
end timeout"""

AX_KEY_TPL = """with timeout of 20 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  if not (frontmost of targetProc) then return "NOT-FRONTMOST"
  {keys}
  return "OK"
end tell
end timeout"""


def osa_raise(pid, tries=4):
    for _ in range(tries):
        if osa(AX_RAISE_TPL.format(pid=int(pid)), timeout=30) == "OK":
            return "OK"
        time.sleep(2)
    return "FRONTMOST-FAIL"


def atomic_click(pid, x, y):
    """raise→verify→click 原子自证；click at 不支持时退 cliclick（仍先 raise+verify）。"""
    out = osa(AX_CLICK_TPL.format(pid=int(pid), x=int(x), y=int(y)), timeout=40)
    if out.startswith("HIT:"):
        return out
    if "CLICK-ERR" in out:
        if osa_raise(pid) != "OK":
            return "FRONTMOST-FAIL"
        if CLICLICK:
            sh([CLICLICK, f"c:{int(x)},{int(y)}"], timeout=10)
            return "cliclick"
        return "NO-ACTUATOR"
    return out


def osa_keys(pid, keys):
    return osa(AX_KEY_TPL.format(pid=int(pid), keys=keys), timeout=30)


# ─────────────────── R4：任务面详情回归（taskId 修复，2026-10-19） ───────────────────

SEED_TASK_ID = "seed-task-1"
SEED_TASK_TITLE = "步骤复验"


def build_seed_sql(t_cols, s_cols):
    """按运行时 schema 列集生成种子 SQL（steps 两行：ok=1 绿 + ok=0 红）。
    纯函数 ⇒ 夹具 G 自证。列表外的列一律不出现（防 schema 漂移时猜错列）。"""
    now = "2099-01-01T00:00:00Z"  # 排最上（list_tasks: created_at DESC）
    #  ⚠️ R3 的失败发送会在任务面自建一条 failed 任务行 ⇒ 种子的未来时间戳保证它排最上，
    tv = {"id": f"'{SEED_TASK_ID}'", "title": f"'{SEED_TASK_TITLE}'", "status": "'done'",
          "created_at": f"'{now}'", "updated_at": f"'{now}'", "attempts": "0",
          "visibility": "'team'", "conversation_id": "NULL"}
    tcs = [c for c in ("id", "title", "status", "created_at", "updated_at", "attempts",
                       "visibility", "conversation_id") if c in t_cols]
    sql = (f"insert or replace into tasks({','.join(tcs)}) "
           f"values({','.join(tv[c] for c in tcs)});")
    sv1 = {"task_id": f"'{SEED_TASK_ID}'", "n": "0", "tool": "'bash'", "ok": "1", "output": "'hello-out'"}
    sv2 = dict(sv1, n="1", tool="'edit'", ok="0", output="'fail-out'")
    scs = [c for c in ("task_id", "n", "tool", "ok", "output") if c in s_cols]
    for v in (sv1, sv2):
        sql += (f"insert into steps({','.join(scs)}) "
                f"values({','.join(v[c] for c in scs)});")
    return sql


def success_green_cnt(shot):
    """--success 绿样本计数（浅 #228B3B / 暗 #30a24b，步 2 采样）。
    一枚 8px CSS 圆点 @2x 步 2 采样 ≈ 45。"""
    n = 0
    for y in range(0, shot.h, 2):
        rb = shot.rowbase(y)
        for x in range(0, shot.w, 2):
            i = rb + x * shot.bytespp
            r, g, b = shot.data[i + 2], shot.data[i + 1], shot.data[i]
            if (abs(r - 34) <= 30 and abs(g - 139) <= 30 and abs(b - 59) <= 30) or \
               (abs(r - 48) <= 30 and abs(g - 162) <= 30 and abs(b - 75) <= 30):
                n += 1
    return n


def nav_tasks_panel(pid):
    """⌘K → 粘贴「任务」→ Enter：桌面 ACTIONS 表（11-script-boot）按 label+cli
    过滤后唯一命中「任务与审批：刷新」⇒ setPanel("tasks", true)。⛔ 别改更泛的词。"""
    osa_raise(pid)
    osa_keys(pid, 'keystroke "k" using command down')
    time.sleep(0.7)
    sh(["pbcopy"], input="任务", timeout=10)
    osa_keys(pid, "key code 9 using command down")
    time.sleep(0.8)
    return osa_keys(pid, "key code 36")


def _pragma_cols(db, table):
    out = sh(["sqlite3", str(db), f"pragma table_info({table});"], timeout=10).stdout
    return [ln.split("|")[1] for ln in out.splitlines() if "|" in ln]


def run_r4(proc, db, win, wid, evid, rec):
    """R4：种子 ⇒ 导航 ⇒ 点任务行 ⇒ ledger 判据 + 绿点判据。返回 bool。"""
    pid = proc.proc.pid
    evid = Path(evid)
    sql = build_seed_sql(_pragma_cols(db, "tasks"), _pragma_cols(db, "steps"))
    rr = sh(["sqlite3", str(db), sql], timeout=15)
    if rr.returncode != 0:
        rec.step("R4 种子写入", False, rr.stderr.strip()[:200])
        return False
    rec.step("R4 种子写入", True, f"task={SEED_TASK_ID} + steps×2（绿1/红1）")

    nav_tasks_panel(pid)
    time.sleep(1.4)
    s_nav = shot_of(wid, evid / "04-tasks-nav.bmp")
    g0 = success_green_cnt(s_nav) if s_nav else -1

    def lts():
        r = sh(["sqlite3", str(db), "select count(*) from ledger where error='task_steps';"], timeout=10)
        try:
            return int(r.stdout.strip())
        except ValueError:
            return -1

    base = lts()
    hit = False
    # ① AX 精确寻行（R2/R3 的真实点击已激活 web AX，实测 3→77 元素）：按种子标题找
    #    AXButton ⇒ 中心点。② 兜底 = 坐标阶梯（面板左缘+70pt；首行 ≈ 窗顶+230pt）。
    # ⚠️ 种子 created_at=2099 必须排最上：否则点击命中 R3 自建的 failed 任务行（无步骤），
    #    绿点判据假红（2026-10-19 实测踩中）。
    ax = ax_elements(pid)
    ax_btn = next((e for e in ax if e["role"] == "AXButton"
                   and SEED_TASK_TITLE in (e["desc"] + e["title"])), None)
    rec.step("R4 行定位（AX 优先）", True,
             f"AX 元素 {len(ax)} 个；种子按钮={'有' if ax_btn else '无（走阶梯）'}")
    if ax_btn:
        bx = ax_btn["x"] + ax_btn["w"] / 2
        by = ax_btn["y"] + ax_btn["h"] / 2
        res = atomic_click(pid, bx, by)
        time.sleep(0.9)
        c = lts()
        print(f"   [R4 click AX] @({bx:.0f},{by:.0f}) → {res}; ledger task_steps={c}", flush=True)
        if c > base:
            hit = True
    for off in (230, 210, 250, 270, 290, 310, 330):
        if hit:
            break
        x = win["x"] + win["w"] - 340 + 70
        y = win["y"] + off
        res = atomic_click(pid, x, y)
        time.sleep(0.9)
        c = lts()
        print(f"   [R4 click off={off}] @({x:.0f},{y:.0f}) → {res}; ledger task_steps={c}", flush=True)
        if c > base:
            hit = True
    if not hit:
        shot_of(wid, evid / "04-task-detail-fail.bmp")
        rec.step("R4 点击命中（ledger task_steps 行出现）", False, "阶梯穷尽未命中")
        return False
    rec.step("R4 点击命中（ledger task_steps 行出现）", True, f"ledger={lts()}（修前 fail 态=恒 0）")

    time.sleep(1.0)
    s2 = shot_of(wid, evid / "05-task-detail.bmp")
    g1 = success_green_cnt(s2) if s2 else -1
    ok = (g1 - g0) >= 25
    rec.step("R4 步骤渲染（绿点 Δ≥25）", ok,
             f"green {g0}→{g1}（Δ={g1 - g0}；一枚 8px 点≈45）")

    # 诊断（非断言）：交互后 AX 树激活（实测 3 → ≈70 元素；dump 供事后查）
    tpl_all = AX_ENUM_TPL.replace('if (r is "AXTextArea") or (r is "AXButton") then', "if true then")
    if tpl_all != AX_ENUM_TPL:
        out = osa(tpl_all.format(pid=pid), timeout=60)
        (evid / "ax-dump.txt").write_text(out or "", encoding="utf-8")
        cnt = len([ln for ln in (out or "").splitlines() if ln])
        rec.step("R4+ AX 激活复检（诊断，非断言）", True, f"交互后 AX 元素行={cnt}（dump=ax-dump.txt）")
    return ok


# ─────────────────────────── 遥测 / 端口 / 监听 ───────────────────────────

def find_db(tmpd):
    dbs = sorted(Path(tmpd).glob("*.db"))
    return dbs[0] if dbs else None


def ledger_cnt(db, detail=DETAIL):
    r = sh(["sqlite3", str(db), f"select count(*) from ledger where error='{detail}';"], timeout=15)
    try:
        return int(r.stdout.strip())
    except ValueError:
        return None


def pick_free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def port_alive(port, timeout=0.4):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=timeout):
            return True
    except OSError:
        return False


class Listener:
    """假监听：只保证「端口上有东西听」（与探针 TCP-only 语义对齐）。"""

    def __init__(self, port, logpath):
        self.port = port
        self.log = open(logpath, "wb")
        self.proc = subprocess.Popen(
            [sys.executable, "-m", "http.server", str(port), "--bind", "127.0.0.1"],
            stdout=self.log, stderr=self.log, start_new_session=True,
        )

    def wait_up(self, timeout=8):
        t0 = time.time()
        while time.time() - t0 < timeout:
            if port_alive(self.port):
                return True
            time.sleep(0.3)
        return False

    def kill(self, timeout=4):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        t0 = time.time()
        while time.time() - t0 < timeout:
            if not port_alive(self.port, timeout=0.2):
                return True
            time.sleep(0.2)
        return False


# ─────────────────────────── 被测实例 ───────────────────────────

class AppProc:
    def __init__(self, app, tmpd, port, logpath):
        env = {k: v for k, v in os.environ.items() if not k.startswith("NEOBOT_")}
        env.update({
            "NEOBOT_DATA_DIR": str(tmpd),
            "NEOBOT_ENGINE": "http",
            "NEOBOT_BASE_URL": f"http://127.0.0.1:{port}/v1",
            "NEOBOT_MODEL": "gate-model",
            "NEOBOT_THEME": "light",
        })
        self.logf = open(logpath, "wb")
        self.proc = subprocess.Popen(
            [str(app)], env=env, stdout=self.logf, stderr=self.logf,
            stdin=subprocess.DEVNULL, start_new_session=True,
        )

    def kill(self, timeout=5):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                try:
                    self.proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    pass


# ─────────────────────────── live 三环 ───────────────────────────

class Rec:
    def __init__(self, evid):
        self.evid = Path(evid)
        self.steps = []
        self.evid.mkdir(parents=True, exist_ok=True)

    def step(self, name, ok, detail=""):
        self.steps.append((name, ok, detail))
        mark = "✅" if ok else "⛔"
        print(f"{mark} {name}" + (f" — {detail}" if detail else ""), flush=True)
        return ok

    def report(self, extra=""):
        lines = ["# nt_neobot_realprobe 报告", f"- at: {time.strftime('%Y-%m-%d %H:%M:%S')}",
                 f"- evidence: {self.evid}", ""]
        for name, ok, detail in self.steps:
            lines.append(f"- {'PASS' if ok else 'FAIL'}  {name}  {detail}")
        if extra:
            lines += ["", extra]
        p = self.evid / "report.md"
        p.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"（报告）{p}", flush=True)
        return p


def preflight(app, evid):
    """返回 (ok, why)。⛔ 任何不满足 = 测不了（退出 2），不当作通过。"""
    if not Path(app).exists():
        return False, f"二进制不存在：{app}（先 cargo build -p neobot-desktop? 检查 desktop-ui）"
    r = sh(["launchctl", "managername"], timeout=10)
    if r.stdout.strip() != "Aqua":
        return False, f"非 Aqua 会话（launchctl managername={r.stdout.strip()!r}）⇒ 无 GUI，测不了"
    if not shutil.which("swiftc"):
        return False, "缺 swiftc（winlist 编译需要）"
    if not shutil.which("screencapture"):
        return False, "缺 screencapture"
    if not shutil.which("sqlite3"):
        return False, "缺 sqlite3"
    if not osa('tell application "System Events" to get name of first process', timeout=20):
        return False, "osascript/System Events 不可用（辅助功能/自动化权限缺失）"
    # 屏幕录制权限：抓一个真实窗口验证（抓空/失败 ⇒ 测不了）
    return True, ""


def shot_of(wid, path):
    r = sh(["screencapture", "-x", "-t", "bmp", "-o", "-l", str(wid), str(path)], timeout=25)
    if r.returncode != 0 or not Path(path).exists():
        return None
    try:
        return Shot.load(path)
    except Exception:
        return None


def wait_until(fn, timeout, interval=0.8):
    t0 = time.time()
    while time.time() - t0 < timeout:
        v = fn()
        if v:
            return v
        time.sleep(interval)
    return None


def run_live(args):
    evid = Path(args.evidence) if args.evidence else Path(tempfile.mkdtemp(prefix="nt-realprobe-"))
    rec = Rec(evid)
    tmpd = Path(tempfile.mkdtemp(prefix="nt-realprobe-data-"))
    # ⚠️ emit_ui 守卫「缺库零发射」（main.rs：db.exists() 检查，读口不得催生库）⇒
    # 全新隔离目录必须先有库文件，否则三环的遥测面全空。空文件即可：
    # NeobotStore::open 会幂等 migrate 建 schema（nt_store/mod.rs:241-251 实测）。
    (tmpd / "neobot.db").touch()
    port = pick_free_port()
    app = args.app
    proc = None
    lis = None
    clip_saved = None

    try:
        ok, why = preflight(app, evid)
        if not ok:
            rec.step("R0 前置", False, why)
            rec.report()
            print(f"\n⇒ 退出码 2（测不了，⛔ 不当作通过）。证据：{evid}")
            return 2
        rec.step("R0 前置", True, f"Aqua/工具齐；数据目录 {tmpd}；死端口 :{port}")

        wl_bin = build_winlist(evid / "winlist")
        if not wl_bin:
            rec.step("R0 winlist 编译", False, "swiftc 编译失败")
            rec.report()
            return 2
        before_ids = {r["id"] for r in parse_winlist(sh([wl_bin], timeout=20).stdout)}

        # ── 启动隔离实例 ──
        assert not port_alive(port), "自选端口竟已在监听"
        proc = AppProc(app, tmpd, port, evid / "app.log")
        rec.step("R1 启动", True, f"pid={proc.proc.pid}，env 隔离（NEOBOT_DATA_DIR={tmpd}）")

        def find_win():
            rows = parse_winlist(sh([wl_bin], timeout=20).stdout)
            cands = [r for r in rows if r["id"] not in before_ids and "neobot" in r["owner"].lower()]
            if not cands:
                return None
            bounds = ax_window_bounds(proc.proc.pid)
            if bounds:
                for c in cands:
                    if abs(c["x"] - bounds[0]) <= 3 and abs(c["y"] - bounds[1]) <= 3 \
                       and abs(c["w"] - bounds[2]) <= 3 and abs(c["h"] - bounds[3]) <= 3:
                        return c
                return None  # 有候选但与 AX 不互证 ⇒ 继续等
            return cands[0] if len(cands) == 1 else None

        win = wait_until(find_win, 45, 1.0)
        if not win:
            tail = (evid / "app.log").read_text(errors="replace")[-600:]
            rec.step("R1 窗口出现", False, f"45s 内无新 neobot 窗口；日志尾：{tail!r}")
            rec.report()
            return 1
        wid = win["id"]

        def db_ready():
            db = find_db(tmpd)
            return db if db and ledger_cnt(db) and ledger_cnt(db) >= 1 else None

        db = wait_until(db_ready, 45, 1.0)
        if not db:
            tail = (evid / "app.log").read_text(errors="replace")[-400:]
            rec.step("R1 遥测首行", False, f"45s 内 ledger 无 probe_chat_target 行；日志尾：{tail!r}")
            rec.report()
            return 1
        time.sleep(1.2)
        c1 = ledger_cnt(db)
        rec.step("R1 boot 遥测=1", c1 == 1, f"count={c1}")
        if c1 != 1:
            rec.report()
            return 1

        # ── R1 渲染 + 横幅（红色在两种主题下都可扫）──
        shot = shot_of(wid, evid / "01-boot.bmp")
        if not shot:
            rec.step("R1 截图", False, "screencapture 失败（屏幕录制权限？）")
            rec.report()
            return 2
        present, bbox = scan_banner(shot)
        rec.step("R1 boot 横幅在（目标死 ⇒ 应亮）", present,
                 f"bbox={bbox}（px）; count={c1}")
        if not present:
            rec.report()
            return 1

        ax = ax_elements(proc.proc.pid)
        has_ta = any(e["role"] == "AXTextArea" for e in ax)
        has_landmark = any("新对话" in e["desc"] or "新对话" in e["title"] for e in ax)
        # 已知态（2026-10-19 live 实测×2）：隔离实例**首次交互前** AX 空心（≈3 元素）
        # ⇒ 元素级不可判；渲染真值已由上方横幅像素面断言（交互后激活见 R4+ 复检）。
        if len(ax) < 10:
            rec.step("R1 渲染元素（AX 空心 ⇒ 元素级不可判；旁证=横幅像素面）", True,
                     f"AX 元素 {len(ax)} 个（交互前空心，已知态）")
        else:
            rec.step("R1 渲染元素（TA + 侧栏地标）", has_ta and has_landmark,
                     f"AX 元素 {len(ax)} 个；TA={'有' if has_ta else '无'}；地标={'有' if has_landmark else '无'}")

        scale = shot.w / win["w"] if win["w"] else 2.0
        ta = next((e for e in ax if e["role"] == "AXTextArea"), None)

        # ── R2 假监听 + 重试 → 隐 ──
        lis = Listener(port, evid / "listener.log")
        if not lis.wait_up(8):
            rec.step("R2 假监听", False, "端口起不来")
            rec.report()
            return 1
        rec.step("R2 假监听", True, f":{port} 在听（TCP 可达）")

        clicked = "no-target"
        bx0, by0, bx1, by1 = bbox
        # 截图 px → 窗口相对 pt → 屏幕 pt（AX/cliclick 都是屏幕 pt）
        wx, wy = win["x"], win["y"]
        bpt = (wx + bx0 / scale, wy + by0 / scale, wx + bx1 / scale, wy + by1 / scale)
        for attempt in range(1, 4):
            ax = ax_elements(proc.proc.pid)
            btn = None
            if ax:
                cands = [e for e in ax if e["role"] == "AXButton"
                         and (bpt[0] - 25) <= (e["x"] + e["w"] / 2) <= (bpt[2] + 25)
                         and (bpt[1] - 25) <= (e["y"] + e["h"] / 2) <= (bpt[3] + 25)]
                named = [e for e in cands if "重试" in (e["desc"] + e["title"])]
                non_dismiss = [e for e in cands if "忽略" not in (e["desc"] + e["title"])]
                pick = (named or non_dismiss or [None])[0]
                if pick:
                    btn = (pick["x"] + pick["w"] / 2, pick["y"] + pick["h"] / 2)
            if not btn and attempt == 1:
                # 回退梯：用 bbox 右缘推重试位（步进 27/40/55pt，均安全落在横幅内）
                btn = (wx + bx1 / scale - 27, wy + (by0 + by1) / 2 / scale)
            elif not btn and attempt == 2:
                btn = (wx + bx1 / scale - 40, wy + (by0 + by1) / 2 / scale)
            elif not btn and attempt == 3:
                btn = (wx + bx1 / scale - 55, wy + (by0 + by1) / 2 / scale)
            clicked = atomic_click(proc.proc.pid, btn[0], btn[1])
            print(f"   [R2 attempt {attempt}] click@({btn[0]:.0f},{btn[1]:.0f}) → {clicked}", flush=True)

            def gone():
                s = shot_of(wid, evid / f"02-retry-{attempt}.bmp")
                if not s:
                    return None
                pres, _ = scan_banner(s)
                return True if not pres else None

            if wait_until(gone, 12, 1.0) and ledger_cnt(db) == 2:
                break
        c2 = ledger_cnt(db)
        s2 = shot_of(wid, evid / "02-retry-final.bmp")
        pres2, _ = scan_banner(s2) if s2 else (None, None)
        rec.step("R2 重试 → 横幅隐 + 遥测=2",
                 (not pres2) and c2 == 2,
                 f"click={clicked}; banner_present={pres2}; count={c2}")
        if pres2 or c2 != 2:
            rec.report()
            return 1

        lis.kill()
        if port_alive(port):
            rec.step("R2 杀监听", False, f":{port} 仍可达")
            rec.report()
            return 1
        rec.step("R2 杀监听", True, f":{port} 已关（发送必失败）")

        # ── R3 发送失败 → 横幅重亮 ──
        clip_saved = sh(["pbpaste"], timeout=10).stdout
        if ta:
            tx = ta["x"] + ta["w"] / 2
            ty = ta["y"] + ta["h"] / 2
            # 截图 px = (屏幕 pt - 窗口原点) * scale；加 8pt 余量容错
            tb = (int((ta["x"] - wx - 8) * scale), int((ta["y"] - wy - 8) * scale),
                  int((ta["x"] + ta["w"] - wx + 8) * scale),
                  int((ta["y"] + ta["h"] - wy + 8) * scale))
        else:
            pix = scan_input_row(s2) if s2 else None
            if not pix:
                rec.step("R3 输入域定位", False, "AX 无 TA 且像素回退失败")
                rec.report()
                return 1
            tx, ty = wx + pix[0] / scale, wy + pix[1] / scale
            tb = (pix[0] - 300, pix[1] - 40, pix[0] + 300, pix[1] + 40)
        r3 = atomic_click(proc.proc.pid, tx, ty)
        print(f"   [R3] click TA@({tx:.0f},{ty:.0f}) → {r3}", flush=True)
        msg = "gate 自检 " + time.strftime("%H:%M:%S")
        before_dark = dark_count(s2, *tb) if s2 else 0
        osa_raise(proc.proc.pid)
        sh(["pbcopy"], input=msg, timeout=10)
        key = osa_keys(proc.proc.pid, "key code 9 using command down")
        time.sleep(0.8)
        s3 = shot_of(wid, evid / "03-typed.bmp")
        after_dark = dark_count(s3, *tb) if s3 else 0
        typed_ok = (after_dark - before_dark) >= 20
        rec.step("R3 粘贴落字（试1）", True,
                 f"暗像素 {before_dark}→{after_dark}（{'中' if typed_ok else '未中 ⇒ 重试判终'}；{key}）")
        if not typed_ok:
            # 一次重试（重新点 TA 再粘）
            atomic_click(proc.proc.pid, tx, ty)
            osa_raise(proc.proc.pid)
            key = osa_keys(proc.proc.pid, "key code 9 using command down")
            time.sleep(0.8)
            s3 = shot_of(wid, evid / "03-typed-retry.bmp")
            after_dark = dark_count(s3, *tb) if s3 else 0
            typed_ok = (after_dark - before_dark) >= 20
            rec.step("R3 粘贴落字(重试)", typed_ok, f"暗像素 {before_dark}→{after_dark}")

        enter = osa_keys(proc.proc.pid, "key code 36")

        def failed_visible():
            if ledger_cnt(db) != 3:
                return None
            s = shot_of(wid, evid / "03-sendfail.bmp")
            if not s:
                return None
            pres, _ = scan_banner(s)
            return True if pres else None

        got = wait_until(failed_visible, 25, 1.2)
        c3 = ledger_cnt(db)
        s4 = shot_of(wid, evid / "03-sendfail-final.bmp")
        pres4, bbox4 = scan_banner(s4) if s4 else (None, None)
        rec.step("R3 发送失败 → 横幅重亮 + 遥测=3",
                 bool(got) and pres4 and c3 == 3,
                 f"enter={enter}; banner_present={pres4} bbox={bbox4}; count={c3}")
        if not (got and pres4 and c3 == 3):
            rec.report()
            return 1

        # 软证据：消息行是否落库（失败轮口径，不作断言）
        try:
            # ⚠️ 列名是 text 不是 content（2026-10-19 实测踩中：Parse error 被吞成空串）
            r = sh(["sqlite3", str(db), "select count(*) from messages where text like 'gate 自检%';"], timeout=10)
            rec.step("R3 软证据：messages 落库", True,
                     f"like rows={r.stdout.strip() or '（空）'} rc={r.returncode}"
                     + (f" err={r.stderr.strip()[:120]}" if r.stderr.strip() else ""))
        except Exception as e:  # noqa: BLE001
            rec.step("R3 软证据：messages 落库", True, f"查询失败（口径不适用）：{e}")

        # ── R4 任务面详情（taskId 修复回归，2026-10-19 新增）──
        if not run_r4(proc, db, win, wid, evid, rec):
            rec.report()
            return 1

        rec.report(extra=f"\n四环全过；证据位图：01-boot / 02-retry-final / 03-typed / 03-sendfail-final / 04-tasks-nav / 05-task-detail")
        print(f"\n✅ 四环全过。证据目录：{evid}")
        return 0

    finally:
        if clip_saved:
            try:
                sh(["pbcopy"], input=clip_saved, timeout=10)
            except Exception:  # noqa: BLE001
                pass
        if lis:
            lis.kill()
        if proc and not args.keep_app:
            proc.kill()
            print(f"（清理）实例 pid={proc.proc.pid} 已停" if proc.proc.poll() is not None
                  else f"（清理）实例 pid={proc.proc.pid} 停不掉，请自查", flush=True)
        elif proc:
            print(f"（--keep-app）实例 pid={proc.proc.pid} 保留运行（数据目录 {tmpd}）", flush=True)


# ─────────────────────────── selftest（纯函数夹具） ───────────────────────────

def selftest():
    """死/活两态夹具自证（门纪律：新门必须先证明自己会失败）。无需 GUI。"""
    n = 0
    with tempfile.TemporaryDirectory() as td:
        td = Path(td)
        # A) 横幅活态：红边框长行 ⇒ present=True 且宽 >=800
        W, H = 1000, 400
        rows = [[(255, 255, 255)] * W for _ in range(H)]
        for y in list(range(100, 104)) + list(range(300, 304)):
            for x in range(30, W - 30):
                rows[y][x] = (200, 40, 40)
        pA = td / "a.bmp"
        write_bmp(pA, W, H, rows)
        pres, bbox = scan_banner(Shot.load(pA))
        assert pres and (bbox[2] - bbox[0]) >= 800, ("夹具A 应判活", pres, bbox)
        n += 1
        # B) 空白死态 ⇒ present=False
        pB = td / "b.bmp"
        write_bmp(pB, W, H, [[(255, 255, 255)] * W for _ in range(H)])
        pres, bbox = scan_banner(Shot.load(pB))
        assert not pres and bbox is None, ("夹具B 应判死", pres, bbox)
        n += 1
        # C) 稀疏红文本行（伪阳抑制）⇒ present=False
        rowsC = [[(255, 255, 255)] * W for _ in range(H)]
        for k in range(60):
            x = 60 + k * 14
            rowsC[200][x] = (200, 40, 40)
            rowsC[201][x] = (200, 40, 40)
        pC = td / "c.bmp"
        write_bmp(pC, W, H, rowsC)
        pres, bbox = scan_banner(Shot.load(pC))
        assert not pres, ("夹具C（红文本行）不得伪阳", pres, bbox)
        n += 1
        # D) winlist 解析 + 新窗口挑选
        sample = ("111\tneobot\tmain\t36,33,1440,855\n"
                  "222\tFinder\ttmp\t0,0,100,100\ncount=2\n")
        wl = parse_winlist(sample)
        assert len(wl) == 2 and wl[0]["id"] == 111 and wl[0]["w"] == 1440, wl
        before = {222}
        new = [r for r in wl if r["id"] not in before and "neobot" in r["owner"].lower()]
        assert len(new) == 1 and new[0]["id"] == 111, new
        n += 1
        # E) 横幅 bbox → 重试回退梯坐标落在横幅内（pt；scale=2）
        bx = (600, 1260, 2020, 1341)
        for off in (27, 40, 55):
            x = bx[2] / 2 - off
            assert bx[0] / 2 < x < bx[2] / 2 and bx[1] / 2 < (bx[1] + bx[3]) / 4, (off, x)
        n += 1
        # F) AX 模板冒烟：手动遍历到位、无 whose 残留、osacompile 真语法校验
        rend = {
            "AX_ENUM": AX_ENUM_TPL.format(pid=123),
            "AX_WIN": AX_WIN_TPL.format(pid=123),
            "AX_RAISE": AX_RAISE_TPL.format(pid=123),
            "AX_CLICK": AX_CLICK_TPL.format(pid=123, x=10, y=20),
            "AX_KEY": AX_KEY_TPL.format(pid=123, keys='keystroke "a" using command down'),
        }
        for nm, src in rend.items():
            assert "targetProc" in src and "NO-PROC" in src, (nm, "手动遍历缺失")
            assert "whose unix id" not in src, (nm, "whose 残留回归")
            if OSACOMPILE.exists():
                asp = td / (nm + ".applescript")
                asp.write_text(src, encoding="utf-8")
                r = sh(["osacompile", "-o", str(td / (nm + ".scpt")), str(asp)], timeout=30)
                assert r.returncode == 0, (nm, "AppleScript 语法不过", (r.stderr or "")[:200])
        n += 1
        # G) R4 设施自证：种子 SQL 生成（纯函数）+ 绿点扫描死/活两态
        gsql = build_seed_sql(
            ["id", "title", "status", "created_at", "updated_at", "attempts", "visibility", "conversation_id"],
            ["task_id", "n", "tool", "ok", "output", "tool_call_id"])
        assert "insert or replace into tasks(id,title,status" in gsql, gsql[:160]
        assert gsql.count("insert into steps") == 2, "两行 steps（绿1/红1）"
        assert "'步骤复验'" in gsql and "tool_call_id" not in gsql, "列表外列不得出现"
        imgG = [[(250, 250, 250)] * W for _ in range(H)]
        for yy in range(100, 116):
            for xx in range(100, 116):
                imgG[yy][xx] = (34, 139, 59)
        pG = td / "g.bmp"
        write_bmp(pG, W, H, imgG)
        assert success_green_cnt(Shot.load(pG)) >= 16, "活态：16×16 绿块 @步2 采样应 ≥16"
        assert success_green_cnt(Shot.load(pB)) == 0, "死态：空白图不得计绿"
        n += 1
    print(f"selftest ok: {n}/7 夹具全过（死/活两态 + 伪阳抑制 + 解析 + 梯坐标 + AX 模板 + R4 设施）")
    return 0


def main():
    ap = argparse.ArgumentParser(description="neobot 真窗回归门（real-window-probe 配方）")
    ap.add_argument("--selftest", action="store_true", help="纯函数夹具自证（无 GUI）")
    ap.add_argument("--app", default=str(APP_DEFAULT), help="被测二进制")
    ap.add_argument("--evidence", default=None, help="证据目录（默认 TMPDIR 新目录）")
    ap.add_argument("--keep-app", action="store_true", help="跑完保留实例（调试）")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    return run_live(args)


if __name__ == "__main__":
    sys.exit(main())
