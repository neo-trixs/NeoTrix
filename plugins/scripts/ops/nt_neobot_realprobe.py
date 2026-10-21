#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""nt_neobot_realprobe.py — neobot 桌面壳「真窗」自动化回归门（real-window-probe 配方）。

## 为什么存在（假绿教训，2026-10-19）
`/tmp/build-harness-v2.py`（注入 mock `__TAURI__` 的评测 harness）给过**假绿**：
mock 绕过真 ACL（`plugin:event|listen` 被拒）⇒ 「harness 绿 ≠ 真窗绿」。
本门用**真窗**（WKWebView 真实渲染 + 真实点击/键盘 + 真实 DB 遥测）自动化
NEOBOT-PRODUCT-READINESS-2026-10-19 §1 P0（发送链路整条静默死）与之同批
§5#5（启动期依赖提示面）的**核心回归环**。

## 门覆盖（八环，全部真窗）
  R1 boot 亮：隔离实例启动 ⇒ 窗口出现 + 遥测(probe_chat_target)=1 + 红扫横幅在（目标端口死）
  R2 重试隐：起假监听(:port) ⇒ 点【重试】 ⇒ 横幅消失 + 遥测=2；杀监听
  R3 发送失败重亮：点输入域（AX 真身优先/像素回退）⇒ 剪贴板粘贴自检文本 ⇒ Enter ⇒
  横幅重亮 + 遥测=3。判字用 AX value 回读（主题无关；暗像素仅旁证），≤3 次尝试梯
  —— 首击常被「窗口激活」吞掉（live-4 试1 0→0、试2 0→232 实证）。
  R4 任务面详情：种子任务（schema 自适应 sqlite）⇒ ⌘K「任务」⇒ 点任务行 ⇒
     ledger 出现 task_steps 行（IPC 真达 Rust）+ 步骤绿点渲染（回归 taskId 类「IPC 静默死」；
     修前 fail 态 = ledger 恒 0 + 细节区「加载失败」）
  R5 面板收起/重开：点「收起面板」⇒ AX 面按钮消失（截图存档）⇒ +1.5s 稳定性复检
     ⇒ ⌘\\ 重开回来
  R6 插件面 v2：最小合法 manifest 种子（name+command）⇒ 设置·插件 tab ⇒ 卡 + 计数行
     + 缺口展开（代码点名）⇒ 隔离/恢复（disabled/ 真文件往返）⇒ 安装按钮弹原生对话框
     （winlist/AX 窗口数 +1 → Esc 取消 → 复原；验到取消即止）
  R7 端点表单：placeholder 定位四字段 ⇒ 真鼠标点入 + Cmd+A + 粘贴（AX value 回读核）⇒ 保存落 providers 表
     （键值对核）⇒ 删除两步（『删除』→『确认删除』→ 落库清零）
  R8 审批闭环（CLI 桩 → 桌面批准 → 重放消费）：本地 HTTP 模型桩（真 socket，回真
     tool_calls: bash echo PLAN-P2-PROBE）⇒ `neobot run --convo r8probe`（NEOBOT_POLICY=plan）
     round1 = finding 落库（steps 含 awaiting approval 且无实执行）⇒ 桌面任务面点『单次批准』
     （决议 allow_once 落库 + 『已批准』回显）⇒ round2 同 convo 重放 ⇒ steps 含 PLAN-P2-PROBE
     + audit 含 `plan=<fid> consumed`
（手动核对剩两环见 survey §5#5：× 关闭不持久 / 重启必再亮；shortcut: 记为 --deep 的候选扩展，
何时回访=门被用作发布前回归时）

## 三面对账（real-window-probe 判据）
  进程面：winlist 新窗口 + AX window 边界互证 + 清理后窗口消失
  视觉面：screencapture -l <wid>（与 z-order 无关）→ 纯 stdlib BMP 解析红扫
  遥测面：隔离数据目录内 SQLite ledger（surface=settings / detail=probe_chat_target）

## 隔离设计（不碰人类状态）
  实例经 `NEOBOT_DATA_DIR=<mktemp>` 起独立数据目录（load_config 口径，main.rs），
  env 仅喂本进程：`NEOBOT_ENGINE=http` + `NEOBOT_BASE_URL=http://127.0.0.1:<自选死端口>/v1`
  + `NEOBOT_MODEL` + `NEOBOT_THEME=light`；其余 NEOBOT_* 一律剥除 ⇒ 确定性全由门掌控。
  人类正在跑的 neobot 实例不受影响（窗口检测靠「启动前 winlist 集合差 + AX 定位互证」）。
  R8 的 CLI 轮（`neobot run` round1/round2）同喂该 `NEOBOT_DATA_DIR` + `NEOBOT_POLICY=plan`
  —— 独立进程、同库；模型桩 = 本地 HTTP（真 socket；这不破隔离，端口自选且随进程回收）。

## 动作自证（SKILL 判据 1/2）
  点击 = raise → verify frontmost → click，同一次 osascript 原子完成；返回 "HIT:<元素名>"，
  元素名取不到时降级为 "HIT:?"（**不会**因字符串化失败误报 CLICK-ERR —— 2026-10-19 修复：
  旧模板单 try 包裹 click+stringify，成功点击却报 CLICK-ERR ⇒ cliclick 兜底二次点击，
  live R5 曾因此「收起后又被重开」）。
  CLICK-ERR 现在**只**代表点击确实没发生 ⇒ cliclick 兜底（先 raise+verify）不会双重触发。
  不盲点：拿不到自证就不当作数，宁可判红。

## 用法 / 退出码
  python3 plugins/scripts/ops/nt_neobot_realprobe.py --selftest   # 纯函数夹具（CI 接线形态）
  python3 plugins/scripts/ops/nt_neobot_realprobe.py              # live 真窗八环（需 Aqua 会话）
    --cli <path>    R8 用的 neobot CLI（缺省 target/debug/neobot；缺失 ⇒ 测不了退出 2）
  退出码：0 全过 / 1 真红（产品级） / 2 测不了（前置不满足，不当作通过）

## 登记
  .neotrix/task-index.json id=nt-neobot-realprobe；CI desktop job 仅接 --selftest
  形态（live 需 GUI 会话 + 辅助功能/屏幕录制权限，CI 不可跑）。
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

try:  # 真滚轮（CGEvent）：无 CoreGraphics（非 mac / 缺库）⇒ None，调用方自行降级，不假绿
    import ctypes
    import ctypes.util

    _CG = ctypes.CDLL(ctypes.util.find_library("CoreGraphics"))
    _CG.CGEventCreateScrollWheelEvent.restype = ctypes.c_void_p
    _CG.CGEventCreateScrollWheelEvent.argtypes = []  # 变参：只声明固定形参
    _CG.CGEventPost.restype = None
    _CG.CGEventPost.argtypes = [ctypes.c_uint32, ctypes.c_void_p]
except Exception:  # pragma: no cover - 平台降级
    _CG = None

REPO = Path(__file__).resolve().parents[3]
APP_DEFAULT = REPO / "desktop-ui/target/release/neobot"
CLI_DEFAULT = REPO / "target/debug/neobot"
SKILL_DIR = REPO / "plugins/skills/dev-tools/real-window-probe"
CLICLICK = shutil.which("cliclick") or (
    "/opt/homebrew/bin/cliclick" if Path("/opt/homebrew/bin/cliclick").exists() else None
)
DETAIL = "probe_chat_target"


# ─────────────────────────── 基础工具 ───────────────────────────

def sh(cmd, timeout=30, input=None, env=None):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout,
                              input=input, env=env)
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


def red_clusters(shot, x0, y0, x1, y1, step=1, min_px=24):
    """带内「强红」簇（`--danger` #DC2626 / 暗色 #e5484d）—— 端点卡**删除钮**的专属视觉信号。

    为什么不用 AX 定位删除钮（rp-live-13/14 六次实测）：
      ① 卡内按钮 AX 几何**恒定重合**（两卡四钮全 y=583，而同卡标题/文本几何正确）；
      ② `entire contents` 枚举序**跨次交错** ⇒ 按序号或「前一个静态文本」关联都会命中**别卡**
         （实测两次把 neotrix 卡 arm 了，DB 两行始终在）；
      ③ `perform action "AXPress"` 只改 label 不触发 onclick（同实证）。
    ⇒ 走**用户真实路径**：视觉找红 → 真鼠标点。`.card-desc`、停用/编辑钮都是中性/ muted 色，
    红色在面板带内只可能来自 `.danger`（返回 [(cx, cy, n_px, y0, y1)]，px，按 y 升序）。"""
    rows = {}
    for y in range(max(0, y0), min(shot.h, y1), step):
        n = sx = 0
        for x in range(max(0, x0), min(shot.w, x1), step):
            r, g, b = shot.rgb(x, y)
            if r >= 150 and g <= 90 and b <= 90 and (r - g) >= 80:
                n += 1
                sx += x
        if n:
            rows[y] = (n, sx // n)
    clusters, cur = [], []
    for y in sorted(rows):
        if cur and y - cur[-1] > 6:
            clusters.append(cur)
            cur = []
        cur.append(y)
    if cur:
        clusters.append(cur)
    out = []
    for c in clusters:
        n = sum(rows[y][0] for y in c)
        if n < min_px:
            continue
        cx = sum(rows[y][0] * rows[y][1] for y in c) // n
        out.append((cx, (c[0] + c[-1]) // 2, n, c[0], c[-1]))
    return out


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


# 配方铁律（2026-10-19 实测）：必须先把 `entire contents` 存进变量再遍历。
# 写成 `repeat with e in (entire contents of w)` 内联式会静默返回空表（<=1s、无报错），
# 而且不是稳定性问题——变量式连测 2/2 成功（total=90/91），内联式 3/3 失败。
# 铁律（2026-10-19 真窗实测）：以 `unix id` 匹配目标进程一律手动遍历 `every process`；
# 不用 `first process whose unix id is N`（该 whose 形式实测不可靠）。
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


# R5–R8 用扩展角色面（含 value/placeholder）：与 AX_ENUM_TPL 同构，加角色 + 两字段。
# 旧模板不动（selftest F 校验它；加法不换血）。
AX_ENUM_EXT_TPL = """with timeout of 90 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  tell targetProc
    set all to entire contents of window 1
    set out to ""
    repeat with e in all
      try
        set r to role of e
        if (r is "AXTextArea") or (r is "AXButton") or (r is "AXStaticText") or (r is "AXTextField") or (r is "AXDisclosureTriangle") or (r is "AXCheckBox") or (r is "AXPopUpButton") or (r is "AXRadioButton") then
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
          set vv to ""
          try
            set vv to (value of e) as string
          end try
          set ph to ""
          if r is "AXTextField" then
            try
              set ph to (value of attribute "AXPlaceholderValue" of e) as string
            end try
          end if
          set out to out & r & "|" & (item 1 of pp) & "|" & (item 2 of pp) & "|" & sw & "|" & shh & "|" & dd & "|" & tt & "|" & vv & "|" & ph & linefeed
        end if
      end try
    end repeat
    return out
  end tell
end tell
end timeout"""

AX_EXT_ROLES = ("AXTextArea", "AXButton", "AXStaticText", "AXTextField",
                "AXDisclosureTriangle", "AXCheckBox", "AXPopUpButton",
                "AXRadioButton")
# AXRadioButton：2026-10-19 实证 —— 设置分区 tab（role="tab"）在 WebKit 暴露为
# AXRadioButton（r6diag-allroles.txt: AXRadioButton|1275,134||插件）⇒ 旧 7 角色
# 过滤把它滤掉，R6/R7 的 settings_tab 永远找不到『插件/模型』tab。


def parse_ax_ext(text):
    """纯函数（selftest 夹具 J 自证）：9 字段行 → list[dict]；坏行/坏角色即跳。
    字段：role|x|y|w|h|desc|title|value|placeholder。"""
    els = []
    for line in (text or "").splitlines():
        f = line.split("|")
        if len(f) != 9 or f[0] not in AX_EXT_ROLES:
            continue
        try:
            els.append({"role": f[0], "x": int(f[1]), "y": int(f[2]),
                        "w": int(f[3]), "h": int(f[4]),
                        "desc": "" if f[5] == "missing value" else f[5],
                        "title": "" if f[6] == "missing value" else f[6],
                        "value": "" if f[7] == "missing value" else f[7],
                        "ph": "" if f[8] == "missing value" else f[8]})
        except ValueError:
            continue
    return els


def ax_elements_ext(pid):
    """扩展角色面（R5–R8 用）；重试 3 次仍空 = 不可用（同 ax_elements 口径）。"""
    for _ in range(3):
        out = osa(AX_ENUM_EXT_TPL.format(pid=int(pid)), timeout=120)
        if out and not out.startswith("OSA-ERR"):
            els = parse_ax_ext(out)
            if els:
                return els
            time.sleep(1)
    return []


def text_of(e):
    return e["desc"] + e["title"] + e.get("value", "") + e.get("ph", "")


def find_btn(els, *words):
    return next((e for e in els if e["role"] == "AXButton"
                 and any(w in text_of(e) for w in words)), None)


def find_any(els, *words):
    return next((e for e in els if any(w in text_of(e) for w in words)), None)


def center(e):
    return e["x"] + e["w"] / 2, e["y"] + e["h"] / 2


AX_WINCNT_TPL = """with timeout of 15 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  return (count of windows of targetProc) as string
end tell
end timeout"""


def ax_window_count(pid):
    out = osa(AX_WINCNT_TPL.format(pid=int(pid)), timeout=25)
    try:
        return int(out)
    except (TypeError, ValueError):
        return None


AX_SHEETCNT_TPL = """with timeout of 15 seconds
tell application "System Events"
""" + _FIND_PROC_TPL + """  tell targetProc
    try
      return (count of sheets of window 1) as string
    on error errMsg
      return "SHEET-ERR:" & errMsg
    end try
  end tell
end tell
end timeout"""


def ax_sheet_count(pid):
    """主窗挂载的 sheet 数。2026-10-19 实证（rp-live-6 截图 + r6inst-diag）：
    NSOpenPanel（安装对话框）以 **sheet** 呈现 ⇒ `count of windows` 恒 1
    （旧判据「窗口数 +1」对 sheet 结构性失效，且 Esc 后「复原」是伪阳）；
    sheet 通道 1↔0 干净。模态面板开着时 entire contents 类枚举会阻塞
    （ax_elements_ext 实测卡 211s）⇒ 模态期间只用本轻通道。"""
    out = osa(AX_SHEETCNT_TPL.format(pid=int(pid)), timeout=25)
    try:
        return int(out)
    except (TypeError, ValueError):
        return None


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
    try
      set nm to (hit as string)
    on error
      set nm to "?"
    end try
    return "HIT:" & nm
  on error errMsg number errNum
    return "CLICK-ERR:" & errNum
  end try
end tell
end timeout"""
# 2026-10-19 修复（live R5 失败归因）：旧模板把 `(hit as string)` 与 `click at` 放在
# 同一个 try 里 —— 点击**已发生**但字符串化报错时返回 CLICK-ERR，atomic_click 会再补一发
# cliclick（双执行器：第一击收起面板、第二击落在右移后的显示器钮 → 面板又被重开）。
# 现在字符串化单独 try：CLICK-ERR ⟹ 点击确实没发生，cliclick 兜底不再可能双重触发。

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


def click_el(pid, el):
    """webview 元素点击 = cliclick 真鼠标优先（2026-10-19 对照实验实证）：
    System Events `click at` 对部分 WebKit 元素是 **no-op**（空 textarea 点击后焦点
    不动、role=tab 的 radio 等）；cliclick 同坐标有效（AXFocusedUIElement 真变）。
    不动 R2/R4/R5 —— 那些 click at 已有 live 绿灯证据（破坏即回退）。"""
    x, y = center(el)
    if CLICLICK and osa_raise(pid) == "OK":
        sh([CLICLICK, f"c:{int(x)},{int(y)}"], timeout=10)
        return "cliclick"
    return atomic_click(pid, x, y)


def click_pt(pid, x, y):
    """真鼠标点**坐标**（cliclick，先 raise）—— 用于视觉定位到的目标（无 AX 元素可取）。
    理由同 click_el：webview 内 `click at` 对部分元素是 no-op，cliclick 同坐标有效。"""
    if CLICLICK and osa_raise(pid) == "OK":
        sh([CLICLICK, f"c:{int(x)},{int(y)}"], timeout=10)
        return "cliclick"
    return atomic_click(pid, x, y)


def osa_keys(pid, keys):
    return osa(AX_KEY_TPL.format(pid=int(pid), keys=keys), timeout=30)


# ─────────────────── R4：任务面详情回归（taskId 修复，2026-10-19） ───────────────────

SEED_TASK_ID = "seed-task-1"
SEED_TASK_TITLE = "步骤复验"


def build_seed_sql(t_cols, s_cols):
    """按运行时 schema 列集生成种子 SQL（steps 两行：ok=1 绿 + ok=0 红）。
    纯函数 ⇒ 夹具 G 自证。列表外的列一律不出现（防 schema 漂移时猜错列）。"""
    now = "2099-01-01T00:00:00Z"  # 排最上（list_tasks: created_at DESC）
    #  R3 的失败发送会在任务面自建一条 failed 任务行 ⇒ 种子的未来时间戳保证它排最上，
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


def nav_palette(pid, word):
    """⌘K → 粘贴词 → Enter（palette 按 label+cli 过滤，Enter 执行首条命中）。
    用词必须唯一命中目标动作（selftest 夹具 K 从真源 12-script-boot.html 核）。"""
    osa_raise(pid)
    osa_keys(pid, 'keystroke "k" using command down')
    time.sleep(0.7)
    sh(["pbcopy"], input=word, timeout=10)
    osa_keys(pid, "key code 9 using command down")
    time.sleep(0.9)
    return osa_keys(pid, "key code 36")


def nav_tasks_panel(pid):
    """桌面 ACTIONS 表唯一命中「任务与审批：刷新」⇒ setPanel("tasks", true)。"""
    return nav_palette(pid, "任务")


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
    # 种子 created_at=2099 必须排最上：否则点击命中 R3 自建的 failed 任务行（无步骤），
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


# ─────────────────── R5–R8：面板 / 插件 v2 / 端点表单 / 审批闭环（2026-10-19 增） ───────────────────

# S3 新增：探针用的假 MCP server 名（面板可见性断言用）。
MCP_PROBE_SERVER = "probe-echo"

R6_PLUGIN_NAME = "r6probe"
# PluginManifest 必填 = name + command（nt_plugins.rs「PluginManifest」字段区，无 serde default）；
# 缺 description/input_schema/authority + schema_version=0 ⇒ 应出 4 缺口（含 2 阻断）。
R6_SEED = json.dumps({"name": R6_PLUGIN_NAME, "command": "/usr/bin/true"}, ensure_ascii=False)
# R6-尾（面板内路径安装）的新 manifest：与种子不同名（种子已装 ⇒ 重名会走拒绝分支），
# 用来验「填空路径 → invoke 真装成功」全链。
R6_TAIL_SEED = json.dumps({"name": "r6tail-plug", "command": "/usr/bin/true"}, ensure_ascii=False)

# 端点卡「删除」钮中心相对本卡『密钥 …』文本行 y 的偏移（pt=px/scale 同尺度）：
# 实测自**真渲染**（rp-live-13 双卡一致：596-549=47 / 740-693=47；CSS 粗推 35 偏低）⇒
# 用实测量 + ±40 容差。同一布局下两卡同值，换主题/字号需重测（红簇带内仅 1 簇可自证）。
R7_BTN_DY = 47

R7_NAME = "r7probe"
R7_URL = "http://127.0.0.1:9/v1"
R7_KEY = "R7PROBE_KEY"
R7_MODEL = "r7/stub-model"
# 占位符即定位键（与 05-main-panel.html 的 pv-* placeholder 逐字一致；改 UI 文案这里必须同步）。
def find_text_field(ax, ph):
    """按 placeholder 找输入框：**精确优先**，找不到则**前缀**兜底。

    为什么要有前缀兜底（2026-10-21 真窗实证）：placeholder 后面常追加说明文字
    （如「密钥变量名」的 placeholder 是「NEOBOT_API_KEY（可留空）」）⇒ 探针写死
    精确串就会**恒红**，而红的原因不在产品 ⇒ 判据被 UI 措辞绑架。
    前缀兜底只放宽**末尾说明**，不放宽开头 ⇒ 不会张冠李戴到别的字段。
    """
    hit = next((e for e in ax if e["role"] == "AXTextField" and e["ph"] == ph), None)
    if hit is not None:
        return hit
    return next((e for e in ax if e["role"] == "AXTextField" and e["ph"].startswith(ph)), None)


def matched_fields(axs):
    """{期望 placeholder: AX 元素}（精确优先 ⇒ 前缀兜底）。

    为什么要这张表（2026-10-21 真窗实证）：值回读与补填若各自按**精确** placeholder
    取键，而 UI 的 placeholder 带了说明文字（「NEOBOT_API_KEY（可留空）」）⇒
    回读永远取不到 ⇒ 补填梯空转 3 次 ⇒ 每次点填都让面板滚动 ⇒ 随后的
    「保存端点」坐标失效 ⇒ 端点**没落库** ⇒ 红了却与产品无关。
    ⇒ 全文统一走这张表：定位、回读、补填同一口径。
    """
    out = {}
    for _tid, ph, _val in PV_FIELDS:
        el = find_text_field(axs, ph)
        if el is not None:
            out[ph] = el
    return out


PV_FIELDS = (
    ("name", "zen", R7_NAME),
    ("url", "https://…/v1", R7_URL),
    ("key", "NEOBOT_API_KEY", R7_KEY),
    ("model", "opencode/space-bunny-free", R7_MODEL),
)

R8_CONVO = "r8probe"
R8_ARGS = {"command": "echo PLAN-P2-PROBE"}
STUB_JSON = {
    "choices": [{
        "message": {
            "role": "assistant", "content": None,
            "tool_calls": [{
                "id": "r8-call-1", "type": "function",
                "function": {"name": "bash", "arguments": json.dumps(R8_ARGS)},
            }],
        },
        "finish_reason": "tool_calls",
    }],
    "usage": {"prompt_tokens": 1, "completion_tokens": 1},
}

# 模型桩：真 socket；首 POST 回 tool_calls，后续 POST 回纯文本（防 agent 循环）。
# 一轮一个桩进程（计数从 0 起）⇒ round2 用新桩，与 round1 同形（同 plan_id 同调用）。
STUB_PY = '''#!/usr/bin/env python3
import json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

TOOL_CALL = __TOOL_CALL_JSON__
PORT = int(sys.argv[1])
BODIES_PATH = sys.argv[2] if len(sys.argv) > 2 else ""
count = 0

class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass
    def _send(self, obj):
        body = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_POST(self):
        global count
        n = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(n)
        # S3 断言 oracle：把**收到的请求体**逐行落盘（跨轮工具事实/多模态
        # 部件都只能从「模型实际收到的请求」里看，DB 与 UI 都看不到）。
        try:
            with open(BODIES_PATH, "ab") as fh:
                fh.write(raw + b"\\n")
        except Exception:
            pass
        count += 1
        if count == 1:
            self._send(TOOL_CALL)
        else:
            self._send({"choices": [{"message": {"role": "assistant", "content": "done"},
                                     "finish_reason": "stop"}]})
    def do_GET(self):
        self._send({"data": [{"id": "stub"}]})

HTTPServer(("127.0.0.1", PORT), H).serve_forever()
'''


def stub_source():
    """渲染桩源码（纯函数 ⇒ selftest 夹具 I 可 compile()+eval 双验）。
    必须嵌 **Python 字面量**（repr）——嵌 json.dumps 产物会带 null/true
    （语法合法但运行即 NameError，2026-10-19 实测踩中：compile 绿 ≠ 运行绿）。"""
    return STUB_PY.replace("__TOOL_CALL_JSON__", repr(STUB_JSON))


class ModelStub:
    """真 HTTP 模型桩（首 POST 回 tool_calls，之后回文本）。"""

    def __init__(self, port, logpath):
        self.port = port
        self.log = open(logpath, "wb")
        self.script = Path(logpath).parent / f"model-stub-{port}.py"
        self.script.write_text(stub_source(), encoding="utf-8")
        # 请求体落盘路径（与桩日志同目录）⇒ 主窗可用它断言「模型实际收到了什么」。
        self.bodies = Path(logpath).parent / f"model-stub-{port}.bodies.jsonl"
        self.proc = subprocess.Popen(
            [sys.executable, str(self.script), str(port), str(self.bodies)],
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


def cli_env(tmpd):
    """CLI 轮环境：剥净 NEOBOT_* 后仅喂本门变量（隔离同 AppProc 口径）。"""
    env = {k: v for k, v in os.environ.items() if not k.startswith("NEOBOT_")}
    env["NEOBOT_DATA_DIR"] = str(tmpd)
    return env


def cli_round(cli, tmpd, port, convo_id, evid, tag):
    """R8 一轮：`neobot run -x go --convo <id>`（plan 策略 + http 引擎指桩）。
    --convo 传**已存在的会话 id**（run 不做按名解析；缺省才自动建群）。"""
    env = cli_env(tmpd)
    env.update({
        "NEOBOT_ENGINE": "http",
        "NEOBOT_BASE_URL": f"http://127.0.0.1:{port}/v1",
        "NEOBOT_MODEL": "stub-model",
        "NEOBOT_POLICY": "plan",
        "NEOBOT_ACTOR": "human",
    })
    r = sh([str(cli), "run", "-x", "go", "--convo", convo_id], timeout=180, env=env)
    (Path(evid) / f"r8-{tag}.log").write_text(
        f"rc={r.returncode}\n--- stdout ---\n{r.stdout}\n--- stderr ---\n{r.stderr}\n",
        encoding="utf-8")
    return r


def cli_round_smart(cli, tmpd, port, convo_id, evid, tag):
    """R9 一轮：**默认策略**（不设 NEOBOT_POLICY）的 CLI 轮。

    为什么不用 `cli_round`（它写死 plan 策略）：plan 档下工具调用**被挂起**
    （等人工批准）⇒ 工具**不执行** ⇒ 工具事实**不产生** ⇒ 跨轮记忆断言无从谈起。
    ⇒ R9 用默认（智能）档：桩首 POST 的 `bash echo …` 属只读白名单 ⇒ 真执行。
    """
    env = cli_env(tmpd)
    env.update({
        "NEOBOT_ENGINE": "http",
        "NEOBOT_BASE_URL": f"http://127.0.0.1:{port}/v1",
        "NEOBOT_MODEL": "stub-model",
        "NEOBOT_ACTOR": "human",
    })
    env.pop("NEOBOT_POLICY", None)
    r = sh([str(cli), "run", "-x", "go", "--convo", convo_id], timeout=180, env=env)
    (Path(evid) / f"r9-{tag}.log").write_text(
        f"rc={r.returncode}\n--- stdout ---\n{r.stdout}\n--- stderr ---\n{r.stderr}\n",
        encoding="utf-8")
    return r


def create_convo(cli, tmpd, title):
    """建群组会话（R8 两轮共用 convo id ⇒ plan_id 两轮同值的前提）。
    口面：`neobot convo group --title <t>` → stdout `… created: <id>`。返回 (id|None, why)。"""
    r = sh([str(cli), "convo", "group", "--title", title], timeout=60, env=cli_env(tmpd))
    m = re.search(r"created:\s*(\S+)\s*$", r.stdout or "", re.M)
    if r.returncode != 0 or not m:
        return None, f"rc={r.returncode} out={(r.stdout or '')[:200]!r} err={r.stderr.strip()[:200]!r}"
    return m.group(1), "ok"


def approvals_findings(cli, tmpd):
    """CLI 审批读口（--json）；返回 (findings 列表 | None, why)。"""
    r = sh([str(cli), "approvals", "list", "--json"], timeout=60, env=cli_env(tmpd))
    s = (r.stdout or "").strip()
    i, j = s.find("{"), s.rfind("}")
    if r.returncode != 0 or i < 0 or j < 0:
        return None, f"rc={r.returncode} out={s[:200]!r} err={r.stderr.strip()[:200]!r}"
    try:
        return json.loads(s[i:j + 1]).get("findings", []), "ok"
    except ValueError as e:
        return None, f"JSON 解析失败：{e}：{s[:200]!r}"


def q1(db, sql):
    return sh(["sqlite3", str(db), sql], timeout=10).stdout.strip()


def run_r5(pid, wid, evid, rec):
    """R5：面板收起（点 panel-x）→ AX 面消失；⌘\\ 重开 → 回来。返回 bool。"""
    evid = Path(evid)
    ax = ax_elements_ext(pid)
    btn = find_btn(ax, "收起面板")
    rec.step("R5 收起按钮（AX 定位）", bool(btn),
             f"元素 {len(ax)}；『收起面板』={'有' if btn else '无'}")
    if not btn:
        return False
    res = atomic_click(pid, *center(btn))
    time.sleep(1.2)
    shot_of(wid, evid / "06-panel-collapsed.bmp")
    ax2 = ax_elements_ext(pid)
    gone = find_btn(ax2, "收起面板") is None
    rec.step("R5 收起（AX 面按钮消失）", gone,
             f"click={res}; 收起后元素 {len(ax2)}；按钮={'无' if gone else '仍在'}")
    if not gone:
        return False
    # 稳定性复检（+1.5s）：2026-10-19 live 失败的两大候选（探针双执行器 / 应用自愈重开）
    # 已分别修复与证伪 —— 此步把「收起后无人再点仍重开」钉成可判据（真产品 bug 即红）。
    time.sleep(1.5)
    ax2b = ax_elements_ext(pid)
    still_gone = find_btn(ax2b, "收起面板") is None
    rec.step("R5 收起稳定性（+1.5s 仍收起）", still_gone,
             f"复检元素 {len(ax2b)}；按钮={'无' if still_gone else '又出现（被重开）'}")
    if not still_gone:
        return False
    key = osa_keys(pid, 'keystroke "\\\\" using command down')
    time.sleep(1.4)
    ax3 = ax_elements_ext(pid)
    back = find_btn(ax3, "收起面板") is not None
    shot_of(wid, evid / "07-panel-reopened.bmp")
    rec.step("R5 重开（⌘\\）", back, f"keys={key}; 重开后元素 {len(ax3)}；按钮={'有' if back else '无'}")
    return back


def find_settings_tab(axs, word):
    """设置分区 tab 定位（2026-10-19 实证：tab=AXRadioButton，title/desc 精确含词）。
    不用 text_of 广匹配 AXButton：作曲家的「模型…」芯片钮也含『模型』，
    DOM 序在设置面板之前 ⇒ 会把 R7 的 tab 点击打到芯片菜单上。"""
    exact = next((e for e in axs if e["role"] == "AXRadioButton"
                  and word in (e["title"], e["desc"])), None)
    if exact:
        return exact
    return next((e for e in axs if e["role"] in ("AXRadioButton", "AXButton")
                 and word in text_of(e)), None)


def settings_tab(pid, word, rec, tag):
    """⌘K「设置」→ 点分区 tab（通用/模型/插件）。返回 click 自证或 None。
    live 实测（2026-10-19 R6 第 3 跑）：点击偶发不生效（aria-selected 仍 false；
    diag 同法成功）⇒ 以 value==true 回读判激活，≤3 次尝试梯（与 R3 同律）。"""
    nav_palette(pid, "设置")
    time.sleep(1.5)
    res = "TAB-MISS"
    for attempt in range(1, 4):
        ax = ax_elements_ext(pid)
        tab = find_settings_tab(ax, word)
        if not tab:
            res = f"attempt {attempt}: TAB-MISS（元素 {len(ax)}）"
            print(f"   [设置 tab {word}] {res}", flush=True)
            time.sleep(0.9)
            continue
        res = click_el(pid, tab)
        print(f"   [设置 tab {word}] attempt {attempt}: click={res}", flush=True)
        time.sleep(1.1)
        ax2 = ax_elements_ext(pid)
        now = next((e for e in ax2 if e["role"] == "AXRadioButton"
                    and word in (e["title"], e["desc"])), None)
        if now and str(now.get("value", "")).lower() in ("true", "1"):
            return res
        res = f"{res}|未激活(attempt {attempt})"
    rec.step(f"{tag} 设置·{word} tab（AX 激活回读 ≤3 试）", False, res)
    return None


def seed_plugin(tmpd, rec):
    pdir = Path(tmpd) / "plugins"
    pdir.mkdir(exist_ok=True)
    p = pdir / f"{R6_PLUGIN_NAME}.json"
    p.write_text(R6_SEED, encoding="utf-8")
    rec.step("R6 种子插件（最小合法 manifest）", True, f"{p} ← {R6_SEED}")


def seed_mcp(tmpd, rec):
    """种一个**假** MCP server（面板可读面用）。

    命令用 `/usr/bin/true`：桌面启动会后台握手 MCP 工具面（会 spawn）⇒
    用 true 让握手**秒失败**（工具面为空），但**注册**仍发生 ⇒ 面板显示
    「已注册」+ server 名。不留孤儿进程、不真握手。
    """
    p = Path(tmpd) / "mcp.json"
    body = json.dumps({"servers": [{
        "name": MCP_PROBE_SERVER,
        "command": "/usr/bin/true",
        "args": [],
        "description": "探针用假 MCP server（不真握手）",
    }]}, ensure_ascii=False, indent=2)
    p.write_text(body, encoding="utf-8")
    rec.step("R6 种子 MCP server（假命令，注册即可见）", True, f"{p} ← {body[:80]}…")


def run_r6(pid, wid, evid, rec, tmpd):
    """R6：插件 tab 卡渲染 + 缺口展开 + 隔离/恢复往返（安装面见 run_r6_install）。"""
    evid = Path(evid)
    if settings_tab(pid, "插件", rec, "R6") is None:
        return False
    ax = ax_elements_ext(pid)
    shot_of(wid, evid / "08-plugins-tab.bmp")
    (evid / "ax-ext-plugins.txt").write_text(
        "\n".join(f"{e['role']}|{e['x']}|{e['y']}|{e['desc']}|{e['title']}|{e['value']}" for e in ax),
        encoding="utf-8")
    name_el = find_any(ax, R6_PLUGIN_NAME)
    sum_el = find_any(ax, "已加载 1 · 已隔离 0")
    rec.step("R6 卡片渲染（名 + 计数行）", bool(name_el and sum_el),
             f"『{R6_PLUGIN_NAME}』={'有' if name_el else '无'}；『已加载 1 · 已隔离 0』={'有' if sum_el else '无'}")
    if not (name_el and sum_el):
        return False
    # S3：MCP 面板可见性（本轮新增面）—— 设置面「插件」tab 里必须有 MCP 区块，
    # 且种下的 server 名可见（注册态由桌面启动时的 init_mcp_bridge 决定）。
    # MCP 区块是**异步**渲染（renderSettingsMcp 是 async invoke）⇒ 断言前
    #    先等它出现（AX 快照紧跟开 tab 可能还没到）。
    def _mcp_ready():
        els = ax_elements_ext(pid)
        return els if (find_any(els, "MCP 服务器") and find_any(els, MCP_PROBE_SERVER)) else None

    ax = wait_until(_mcp_ready, 3.0, 0.6) or ax
    # MCP server 行来自**异步** invoke（mcp_list）=> 开 tab 后立刻取 AX 可能还没渲染
    # => 这里**等**它出现（上限 6s），否则会把「时序」误判成「缺陷」。
    mcp_deadline = time.time() + 6.0
    while time.time() < mcp_deadline and not find_any(ax, MCP_PROBE_SERVER):
        time.sleep(0.5)
        ax = ax_elements_ext(pid)
    mcp_head = find_any(ax, "MCP 服务器")
    mcp_name = find_any(ax, MCP_PROBE_SERVER)
    rec.step("R6 MCP 面板（MCP 区块 + server 行可见）", bool(mcp_head and mcp_name),
             f"『MCP 服务器』={'有' if mcp_head else '无'}；『{MCP_PROBE_SERVER}』="
             f"{'有' if mcp_name else '无'}")
    if not (mcp_head and mcp_name):
        return False
    det = find_any(ax, "契约缺口")
    if not det:
        rec.step("R6 缺口摘要（AX）", False, "未找到『契约缺口』摘要行")
        return False
    if det["role"] != "AXDisclosureTriangle":
        rec.step("R6 缺口摘要角色（诊断）", True, f"命中角色={det['role']}（预期 AXDisclosureTriangle）")
    res = click_el(pid, det)
    time.sleep(1.0)
    ax2 = ax_elements_ext(pid)
    codes = [c for c in ("no_description", "no_input_schema", "authority_undeclared",
                         "unknown_schema_version") if find_any(ax2, c)]
    rec.step("R6 缺口展开（代码点名上桌）", len(codes) >= 3,
             f"click={res}; 可见代码 {codes}（期望 ≥3/4 条）")
    if len(codes) < 3:
        return False
    # 隔离/恢复（disabled/ 真文件往返）
    off = find_btn(ax2, "隔离")
    if not off:
        rec.step("R6 隔离按钮（AX）", False, "未找到『隔离』")
        return False
    live = Path(tmpd) / "plugins" / f"{R6_PLUGIN_NAME}.json"
    dead = Path(tmpd) / "plugins" / "disabled" / f"{R6_PLUGIN_NAME}.json"
    res = click_el(pid, off)
    ok1 = wait_until(lambda: dead.exists() and not live.exists(), 6, 0.5) is not None
    rec.step("R6 隔离（文件移入 disabled/）", bool(ok1),
             f"click={res}; dead={dead.exists()} live={live.exists()}")
    if not ok1:
        return False
    time.sleep(0.6)
    ax3 = ax_elements_ext(pid)
    has_dis = find_any(ax3, "已隔离（disabled/）")
    shot_of(wid, evid / "09-plugin-quarantined.bmp")
    rec.step("R6 隔离卡（『已隔离（disabled/）』行）", bool(has_dis), "")
    back = find_btn(ax3, "恢复")
    if not back:
        rec.step("R6 恢复按钮（AX）", False, "未找到『恢复』")
        return False
    res2 = click_el(pid, back)
    ok2 = wait_until(lambda: live.exists() and not dead.exists(), 6, 0.5) is not None
    rec.step("R6 恢复（文件移回 plugins/）", bool(ok2),
             f"click={res2}; live={live.exists()} dead={dead.exists()}")
    if not ok2:
        return False
    return True


def run_r6_install(pid, wid, evid, rec, tmpd):
    """R6-尾：安装插件面 —— **面板内路径输入 + 按钮**（原生 NSOpenPanel 已撤）。

    2026-10-20 产品侧修复（TODO `install-dialog-null-panel-crash` 选项 a）：
    安装按钮不再拉起 macOS 原生 NSOpenPanel —— 该面板在 view-bridge XPC 不可用
    时返回 NULL，objc2 生成码 panic 带走进程（rp-live-16 实证：`unexpected NULL
    returned from +[NSOpenPanel openPanel]` → 整进程死亡，后续断言连坐成 NO-PROC）。
    现在：空输入点按钮 = 本地拒绝（toast，不崩）；填路径点按钮 = invoke(plugin_install, path)。

    断言：① 空输入点击后 app 存活 + **无 sheet**（崩溃面除根）；② 填一份新
    manifest 路径再点，app 仍存活且无 sheet（走真 invoke 链，成功安装）。
    仍保留在全跑末尾（历史顺序，已无带走进程之虞）。
    """
    evid = Path(evid)
    s0 = ax_sheet_count(pid)
    if settings_tab(pid, "插件", rec, "R6-尾") is None:
        rec.step("R6-尾 设置·插件 tab", False, "tab 激活失败")
        return False
    inst = find_btn(ax_elements_ext(pid), "安装插件")
    if not inst:
        alive = app_alive(pid)
        rec.step("R6-尾 安装按钮（AX）", False,
                 f"未找到『安装插件』；app_alive={alive}"
                 + (f"；panic: {panic_tail(evid)}" if alive is False else ""))
        return False
    res = click_el(pid, inst)
    # ① 空输入：本地拒绝，绝不能弹 sheet / 死进程
    opened = wait_until(lambda: (ax_sheet_count(pid) or 0) > (s0 or 0), 10, 0.8) is not None
    shot_of(wid, evid / "10-plugin-install-inline.bmp")
    alive = app_alive(pid)
    rec.step("R6-尾 空输入点击 = 本地拒绝（无 sheet / app 存活）", bool(alive and not opened),
             f"click={res}; sheets {s0}→{ax_sheet_count(pid)}; opened={opened}; app_alive={alive}")
    if not alive:
        pt = panic_tail(evid)
        rec.step("R6-尾 panic 归因", False, f"panic: {pt}" if pt else "app.log 无 panic 行")
        return False
    if opened:
        return False
    # ② 填路径 → 再点：真 invoke 链（新 manifest ⇒ 安装成功、列表刷新）
    ax = ax_elements_ext(pid)
    field = next((e for e in ax if e["role"] == "AXTextField"
                  and str(e.get("ph") or "").startswith("插件 manifest")), None)
    if field is None:
        rec.step("R6-尾 路径输入框（按 placeholder 定位）", False,
                 "未找到『插件 manifest … 路径』输入框")
        return False
    fixture = Path(tmpd) / "r6tail-manifest.json"
    fixture.write_text(R6_TAIL_SEED, encoding="utf-8")
    typed = fill_field(pid, field, str(fixture))
    inst2 = find_btn(ax_elements_ext(pid), "安装插件")
    res2 = click_el(pid, inst2) if inst2 else "NO-BTN"
    time.sleep(1.2)
    alive2 = app_alive(pid)
    opened2 = (ax_sheet_count(pid) or 0) > (s0 or 0)
    rec.step("R6-尾 填路径点击（真 invoke / 无 sheet / app 存活）",
             bool(inst2 and alive2 and not opened2),
             f"typed={typed}; click={res2}; sheets={ax_sheet_count(pid)}; app_alive={alive2}")
    return bool(inst2 and alive2 and not opened2)


def fill_field(pid, field, value):
    """点字段 → Cmd+A 全选 → 粘贴值（真键击事件流）。返回自证串。
    2026-10-19 对照实验（r3-repro2 [C]/[D]）：System Events `click at` 对
    WebKit textarea 可能 no-op（焦点不动、粘贴落别处）；cliclick 真鼠标同坐标有效
    ⇒ 主执行器 cliclick（人类等价物）。Cmd+A 保证幂等（清既有内容再粘）。"""
    osc = osa_raise(pid)
    res = "RAISE-FAIL"
    if osc == "OK":
        if CLICLICK:
            cx, cy = center(field)
            sh([CLICLICK, f"c:{int(cx)},{int(cy)}"], timeout=10)
            res = "cliclick"
        else:
            res = atomic_click(pid, *center(field))
    time.sleep(0.35)
    osa_raise(pid)
    osa_keys(pid, 'keystroke "a" using command down')
    sh(["pbcopy"], input=value, timeout=10)
    key = osa_keys(pid, "key code 9 using command down")
    time.sleep(0.35)
    return f"{res}/{key}"


def window_rect(pid):
    """app 窗口 1 的全局矩形（AX 的 position 是全局坐标；点窗外 = 误写，rp-live-10 实证）。"""
    out = osa("""tell application "System Events"
  tell (first process whose unix id is %d)
    set p to position of window 1
    set s to size of window 1
    return (item 1 of p) as string & "|" & (item 2 of p) as string & "|" & (item 1 of s) as string & "|" & (item 2 of s) as string
  end tell
end tell""" % int(pid))
    try:
        x, y, w, h = (float(v) for v in out.strip().split("|"))
        return (x, y, w, h)
    except (ValueError, AttributeError):
        # 取不到窗口矩形时不拦（退化为原行为）；不假绿：调用方把 rect 写进证据。
        return None


def in_window(e, rect):
    if not rect:
        return True
    cx, cy = center(e)
    x, y, w, h = rect
    return x <= cx <= x + w and y <= cy <= y + h


def cg_scroll(dy, dx=0):
    """真滚轮事件（像素单位）。**负 dy = 向下滚**（内容上移），正 = 向上滚。
    无 CoreGraphics ⇒ None（调用方自行降级，不假绿）。
    cliclick 的 `w:` 是「等待毫秒」不是滚轮（`cliclick -h` 实测）——
    2026-10-19 前一直写 `w:0,600` 当滚轮用 ⇒ 探针从未滚动过（rp-live-12 诊断）。"""
    if _CG is None:
        return None
    # 单位常量：kCGScrollEventUnitPixel = 0、kCGScrollEventUnitLine = 1。
    # 2026-10-21 真窗实证：此前传的是 **1（行）** ⇒ 一次滚 240 **行** ⇒ 面板直接跳到底
    # ⇒ 方向判据随后反向 ⇒ 来回翻 ⇒ 字段始终进不了窗（R7 恒红，与产品无关）。
    ev = _CG.CGEventCreateScrollWheelEvent(None, 0, 2, int(dy), int(dx))  # kCGScrollEventUnitPixel
    if not ev:
        return None
    _CG.CGEventPost(0, ctypes.c_void_p(ev))  # kCGHIDEventTap
    return True


def ensure_form_visible(pid):
    """四字段必须都在窗内才点。
    rp-live-10/12 实证：`.panel` 跨 tab 保留 scrollTop，且**已存端点卡**（~96px）
    会把「模型」表单推到窗底外（model 中心 888.5 > 窗底 888）⇒ 点窗外不聚焦，
    粘贴覆盖上一字段（观察到 key 装着 model 值）。
    产品面已修（setSettingsSection 归零 scrollTop）；此处兜底：真滚轮按「字段相对窗」
    的方向自适应滚动，每步回读，全在窗内即停（方向由实测决定，不猜）。
    返回 (AX 面, 窗口矩形)。"""
    ax = ax_elements_ext(pid)
    rect = window_rect(pid)
    phs = {f[1] for f in PV_FIELDS}

    def fields_of(axs):
        # 前缀容错：期望 placeholder 可能是真实 placeholder 的**前缀**
        # （真实值后面常带说明文字）⇒ 精确集合会把该字段**排除**在窗内判据外。
        return [e for e in axs
                if e["role"] == "AXTextField"
                and any(e["ph"] == p or e["ph"].startswith(p) for p in phs)]

    if not rect or all(in_window(e, rect) for e in fields_of(ax)):
        return ax, rect
    anchor = next((e for e in fields_of(ax) if e["ph"] == "zen"), None)
    if anchor:
        cx, cy = center(anchor)
        sh([CLICLICK, f"m:{int(cx)},{int(cy)}"], timeout=10)  # 鼠标须落在面板上
        for _ in range(6):
            fs = fields_of(ax)
            if not fs:
                break
            top, bottom = rect[1], rect[1] + rect[3]
            if any(center(e)[1] > bottom for e in fs):
                dy = -120  # 字段在窗底下方 ⇒ 向下滚（像素单位 ⇒ 一小步）
            elif any(center(e)[1] < top for e in fs):
                dy = 120  # 字段在窗顶上方 ⇒ 向上滚（像素单位 ⇒ 一小步）
            else:
                break
            if cg_scroll(dy) is None:
                break
            time.sleep(0.3)
            ax = ax_elements_ext(pid)
    return ax, rect


def run_r7(pid, wid, evid, rec, db):
    """R7：端点表单填充（真键击 + AX 回读）⇒ 保存落库（键值对核）⇒ 删除两步清零。"""
    evid = Path(evid)
    if settings_tab(pid, "模型", rec, "R7") is None:
        return False
    # 取证（非断言）：切 tab 后**原始**坐标 —— 分清「表单本来就在窗外」与「滚动残留」。
    shot_of(wid, evid / "r7-00-tab.png")
    ax0 = ax_elements_ext(pid)
    rect0 = window_rect(pid)
    print("   [R7 diag] 切 tab 原始字段面: "
          + repr({e["ph"]: (e["y"], e["h"], in_window(e, rect0))
                  for e in ax0 if e["role"] == "AXTextField" and e["ph"] in {f[1] for f in PV_FIELDS}}),
          flush=True)
    ax, rect = ensure_form_visible(pid)
    found = {}
    for tid, ph, _ in PV_FIELDS:
        found[tid] = find_text_field(ax, ph)
    rec.step("R7 端点表单四字段（按 placeholder 定位）", all(found.values()),
             "字段：" + " ".join(f"{k}={'✓' if v else '✗'}" for k, v in found.items()))
    if not all(found.values()):
        return False
    outside = [tid for tid, e in found.items() if not in_window(e, rect)]
    rec.step("R7 四字段在窗内（窗外点击不聚焦 ⇒ 会误写上一格）", not outside,
             f"rect={rect}" if not outside else
             f"窗外={ [(tid, found[tid]['y'], center(found[tid])[1]) for tid in outside] }; "
             f"rect={rect} 底={rect[1] + rect[3] if rect else None}")
    if outside:
        shot_of(wid, evid / "r7-01-outside.png")
        return False
    for tid, _, val in PV_FIELDS:
        res = fill_field(pid, found[tid], val)
        print(f"   [R7 填充 {tid}] @({found[tid]['x']},{found[tid]['y']}) → {res}", flush=True)

    def read_vals(axs):
        # 键 = **期望** placeholder（不是真实 placeholder）⇒ 判据与定位同口径。
        return {ph: el["value"] for ph, el in matched_fields(axs).items()}

    # 取证（非断言）：填后立刻截图 + 全量 dump —— 分清「字没落」与「AX 不显」。
    shot_of(wid, evid / "r7-01-after-fills.bmp")
    ax2 = ax_elements_ext(pid)
    (evid / "r7-ax-after-fills.txt").write_text(
        "\n".join(f"{e['role']} ph={e['ph']!r} val={e['value']!r} @({e['x']},{e['y']},{e['w']},{e['h']})"
                  for e in ax2 if e["role"] in ("AXTextField", "AXTextArea")), encoding="utf-8")
    print("   [R7 diag] 填后字段面: "
          + repr({e["ph"]: (e["value"], e["x"], e["y"]) for e in ax2 if e["role"] == "AXTextField"}),
          flush=True)
    # 2026-10-19 实测（rp-live-7 首达 R7）：四连填偶发整体不落字（回读全空），
    # 同序定点复现 4/4 全中对 ⇒ 时序 flake，不是产品缺陷。逐字段补填 ≤3 试
    # （与 R3「粘贴落字 ≤3 试」、settings_tab 激活回读同律）。补填前重取现面元素。
    for attempt in range(1, 4):
        vals = read_vals(ax2)
        missing = [(tid, ph, val) for tid, ph, val in PV_FIELDS if vals.get(ph) != val]
        if not missing:
            break
        print(f"   [R7 补填 attempt {attempt}] 缺 {[m[0] for m in missing]}", flush=True)
        fresh = matched_fields(ax2)
        gone = [m[0] for m in missing if m[1] not in fresh]
        if gone:
            print(f"   [R7 补填] AX 面已无元素: {gone}（现面 ph={list(fresh)}）", flush=True)
        for tid, ph, val in missing:
            el = fresh.get(ph)
            if el:
                print(f"   [R7 补填] {tid} @({el['x']},{el['y']})", flush=True)
                fill_field(pid, el, val)
        time.sleep(0.5)
        ax2 = ax_elements_ext(pid)
    vals_ok = all(read_vals(ax2).get(ph) == val for _, ph, val in PV_FIELDS)
    rec.step("R7 填充回读（AX value == 键入值）", vals_ok, "")
    save = find_btn(ax2, "保存端点")
    if not save:
        rec.step("R7 保存按钮（AX）", False, "未找到『保存端点』")
        return False
    res = click_el(pid, save)
    time.sleep(1.2)
    want = f"{R7_URL}|{R7_KEY}|{R7_MODEL}"
    row = q1(db, "select base_url || '|' || key_env || '|' || model "
                 f"from providers where name='{R7_NAME}';")
    rec.step("R7 保存 → providers 落行（键值对核）", row == want,
             f"click={res}; row={row!r}（期望 {want!r}）")
    if row != want:
        return False
    # 列表刷新（保存后可能未自动重渲染 ⇒ 重导航设置·模型，setPanel 重拉 settings_snapshot）
    ax3 = ax_elements_ext(pid)
    if not find_any(ax3, R7_NAME):
        nav_palette(pid, "设置")
        time.sleep(1.4)
        tab = find_settings_tab(ax_elements_ext(pid), "模型")
        if tab:
            click_el(pid, tab)
            time.sleep(1.2)
        ax3 = ax_elements_ext(pid)
    # 锚点取**本卡 URL 文本**（AX 几何正确）；不用 find_any(R7_NAME) —— rp-live-13 实测
    # 它先命中「可以调用的模型」区的模型行按钮（'r7probe r7/stub-model'），锚到别处。
    card_el = next((e for e in ax3 if R7_URL in text_of(e)), None)
    rec.step("R7 列表出现 r7probe（AX）", bool(card_el),
             f"锚点 y={card_el['y'] if card_el else '—'}")
    # 删除两步：走**视觉红簇 + 真鼠标**（AX 对卡内按钮失效：几何恒定重合 + 枚举序交错 +
    # AXPress 只改 label 不触发 onclick —— 三条均 rp-live-13/14 实证，见 red_clusters）。
    # 先回顶：本步只需卡片区，且滚动期 WebKit AX 几何可能带偏移（基准必须与截图同一态）。
    win = window_rect(pid)
    if not win:
        rec.step("R7 删除钮（视觉红簇定位）", False, "拿不到窗口矩形")
        return False
    sh([CLICLICK, f"m:{int(win[0] + 1180)},{int(win[1] + 400)}"], timeout=10)
    for _ in range(3):
        cg_scroll(240)
        time.sleep(0.2)
    ax3 = ax_elements_ext(pid)
    shot = shot_of(wid, evid / "r7-02-cards.png")
    kx = next((e for e in ax3 if R7_KEY in text_of(e)), None)  # 本卡『密钥 缺失（变量 …）』行
    # 取证（诊断，非断言）：把这一步的 AX 面转储 ⇒ 红时能分清「卡片不在 AX 枚举里」
    # 与「卡片在但文本不含密钥名」。
    try:
        (evid / "r7-ax-cards.txt").write_text(
            "\n".join(f"{e['role']} y={e['y']} h={e['h']} txt={text_of(e)[:80]!r}"
                      for e in ax3), encoding="utf-8")
    except OSError:
        pass
    if not shot:
        rec.step("R7 删除钮（视觉红簇定位）", False, "截屏失败")
        return False
    scale = shot.w / win[2] if win[2] else 2.0
    wx, wy = win[0], win[1]
    if kx:
        want_y = kx["y"] + R7_BTN_DY
        cands = red_clusters(shot, int((1180 - wx) * scale), int((want_y - wy - 40) * scale),
                             shot.w, int((want_y - wy + 40) * scale))
        print(f"   [R7 diag] 本卡密钥行 y={kx['y']}；带内红簇: {cands}", flush=True)
        if not cands:
            rec.step("R7 删除钮（视觉红簇定位）", False, "带内无红簇（.danger）")
            return False
        cx, cy = min(cands, key=lambda c: abs((wy + c[1] / scale) - want_y))[:2]
        lx, ly = wx + cx / scale, wy + cy / scale
        rec.step("R7 删除钮（视觉红簇定位）", abs(ly - want_y) <= 40,
                 f"红簇=({lx:.0f},{ly:.0f}) 期望 y≈{want_y:.0f}（差 {ly - want_y:+.0f}pt；候选 {len(cands)}）")
        if abs(ly - want_y) > 40:
            return False
    else:
        # 兜底（2026-10-21 真窗实证）：AX 面**可能不含卡内文本** ⇒ 拿不到本卡密钥行。
        # ⇒ 退到「全图红簇 ⇒ 取最靠下的一张卡」（新建端点卡在列表末尾），
        #    **判据仍由 DB 核对兜底**（点错卡 ⇒ DB 行数不变 ⇒ 红，不会假绿）。
        cands_all = red_clusters(shot, 0, 0, shot.w, shot.h)
        print(f"   [R7 diag] AX 面无本卡密钥行；全图红簇: {len(cands_all)}", flush=True)
        if not cands_all:
            rec.step("R7 删除钮（视觉红簇定位）", False,
                     "AX 面无本卡密钥行，且全图无红簇（删除钮不在视口）")
            return False
        cx, cy = cands_all[-1][0], cands_all[-1][1]
        lx, ly = wx + cx / scale, wy + cy / scale
        rec.step("R7 删除钮（视觉红簇定位，AX 无密钥行 ⇒ 取最下方红簇）", True,
                 f"红簇=({lx:.0f},{ly:.0f})；候选 {len(cands_all)}")
    res = click_pt(pid, lx, ly)
    time.sleep(0.35)
    mid = q1(db, f"select count(*) from providers where name='{R7_NAME}';")
    if mid != "1":
        rec.step("R7 删除首击只 arm（两步安全：未删）", False,
                 f"click={res}; count={mid!r}（期望 1 —— 首击就删 = 两步保护失效）")
        return False
    rec.step("R7 删除首击只 arm（两步安全：未删）", True, f"click={res}; count={mid!r}")
    shot_of(wid, evid / "r7-03-armed.png")  # 取证：确认态
    res2 = click_pt(pid, lx, ly)
    time.sleep(0.8)
    cnt = q1(db, f"select count(*) from providers where name='{R7_NAME}';")
    rec.step("R7 删除（arm + 确认 → 落库清零）", cnt == "0", f"click={res2}; count={cnt!r}")
    if cnt != "0":
        return False
    ax4 = ax_elements_ext(pid)  # 列表刷新核（同保存后路径：重导航设置·模型）
    if any(R7_URL in text_of(e) for e in ax4):
        nav_palette(pid, "设置")
        time.sleep(1.4)
        tab = find_settings_tab(ax_elements_ext(pid), "模型")
        if tab:
            click_el(pid, tab)
            time.sleep(1.2)
        ax4 = ax_elements_ext(pid)
    left = any(R7_URL in text_of(e) for e in ax4)
    rec.step("R7 删除后列表消失（AX 面）", not left, "URL 文本仍在" if left else "")
    return not left


def r8_assert_round1(cli, tmpd, db, rec):
    """round1 断言：finding 落库 + steps 含 awaiting approval 且未实执行。返回 fid 或 None。"""
    findings, why = approvals_findings(cli, tmpd)
    if findings is None:
        rec.step("R8 round1 finding（CLI 读口）", False, why)
        return None
    pending = [f for f in findings if not f.get("decision")]
    if not pending:
        rec.step("R8 round1 finding（CLI 读口）", False, f"findings={findings}（无待决）")
        return None
    fid = pending[0].get("finding_id", "")
    rec.step("R8 round1 finding（CLI 读口）", bool(fid),
             f"fid={fid}; severity={pending[0].get('severity')}")
    if not fid:
        return None
    await_cnt = q1(db, "select count(*) from steps where output like '%awaiting approval%';")
    probe_cnt = q1(db, "select count(*) from steps where output like '%PLAN-P2-PROBE%';")
    rec.step("R8 round1 未执行（awaiting 在册 + PROBE 不在册）",
             await_cnt not in ("", "0") and probe_cnt == "0",
             f"awaiting={await_cnt!r}; probe={probe_cnt!r}（期望 ≥1 且 0）")
    return fid


def run_r8_desktop(pid, wid, evid, rec, db, fid):
    """R8 桌面段：任务面 finding 卡 ⇒ 点『单次批准』⇒ 决议落库 + 回显。"""
    evid = Path(evid)
    nav_tasks_panel(pid)
    time.sleep(1.6)
    ax = ax_elements_ext(pid)
    shot_of(wid, evid / "11-approval-card.bmp")
    fid_el = find_any(ax, fid)
    ok_btn = find_btn(ax, "单次批准")
    rec.step("R8 桌面 finding 卡（fid + 『单次批准』）", bool(fid_el and ok_btn),
             f"fid 文本={'有' if fid_el else '无'}；按钮={'有' if ok_btn else '无'}")
    if not (fid_el and ok_btn):
        return False
    res = click_el(pid, ok_btn)

    def dec():
        return q1(db, "select status from ledger where purpose='approval-decision' "
                      f"and session_id='{fid}' order by rowid desc limit 1;")

    got = wait_until(lambda: dec() == "allow_once", 8, 0.6) is not None
    rec.step("R8 桌面批准 → 决议落库（allow_once）", bool(got), f"click={res}; status={dec()!r}")
    if not got:
        return False
    ax2 = ax_elements_ext(pid)
    echo = find_any(ax2, "已批准")
    shot_of(wid, evid / "12-approval-decided.bmp")
    rec.step("R8 决议回显（桌面『已批准』）", bool(echo), "")
    return bool(echo)


def run_r8_round2(cli, tmpd, port, convo, evid, rec, db, fid):
    """round2：同 convo 重放 ⇒ 执行 + 消费审计。"""
    r = cli_round(cli, tmpd, port, convo, evid, "round2")
    probe_cnt = q1(db, "select count(*) from steps where output like '%PLAN-P2-PROBE%';")
    cons = q1(db, f"select count(*) from audit where detail like '%plan={fid} consumed%';")
    ok1 = probe_cnt.isdigit() and int(probe_cnt) >= 1
    ok2 = cons.isdigit() and int(cons) >= 1
    rec.step("R8 round2 执行（steps 含 PLAN-P2-PROBE）", ok1,
             f"rc={r.returncode}; steps={probe_cnt!r}")
    rec.step("R8 round2 消费审计（`plan=<fid> consumed`）", ok2, f"audit={cons!r}")
    return ok1 and ok2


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


def pick_free_port_avoid(banned):
    """自选端口但避开被禁端口（主实例端口；防系统把释放端口又发回来撞车）。"""
    p = pick_free_port()
    while p == banned:
        p = pick_free_port()
    return p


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


def parse_locked(ioreg_out):
    """纯函数（selftest 夹具 M 自证）：`ioreg -n Root -d1` 文本 → True/False/None（None=没这个键）。

    只认 `CGSSessionScreenIsLocked`=Yes/No 这对键值；键缺失一律 None（不得把「查不到」当「没锁」）。
    """
    if not ioreg_out or "CGSSessionScreenIsLocked" not in ioreg_out:
        return None
    return bool(re.search(r'CGSSessionScreenIsLocked"?\s*=\s*"?Yes', ioreg_out))


def session_locked():
    """锁屏检测（`ioreg -n Root -d1` 的 `CGSSessionScreenIsLocked` 位）。

    为什么是硬前置：锁屏 shield（loginwindow 覆盖窗）会**切换显示模式**并令窗口被重建
    ⇒ `screencapture -l <窗口 id>` 直接失败、真鼠标点击被 shield 吞掉。2026-10-20 实测
    （rp-live-17 的「R2 三次点击无效果」、rp-live-18 的「R1 截图失败」真因即是此：
    锁屏期间分辨率 1440×855 → 1512×982、全屏截图 2880×1710 → 3024×1964）。
    ⇒ 锁屏下 GUI 断言**既不能报绿也不能报红**，只能报「测不了」。返回 True/False/None（None=查不到）。
    """
    try:
        out = sh(["ioreg", "-n", "Root", "-d1"], timeout=15).stdout
    except Exception:  # noqa: BLE001
        return None
    return parse_locked(out)


def preflight(app, cli, evid):
    """返回 (ok, why)。任何不满足 = 测不了（退出 2），不当作通过。"""
    if not Path(app).exists():
        return False, f"二进制不存在：{app}（先 cargo build -p neobot-desktop? 检查 desktop-ui）"
    if not (Path(cli).is_file() and os.access(str(cli), os.X_OK)):
        return False, f"CLI 不存在/不可执行：{cli}（cargo build -p neotrix-neobot --bin neobot）"
    r = sh(["launchctl", "managername"], timeout=10)
    if r.stdout.strip() != "Aqua":
        return False, f"非 Aqua 会话（launchctl managername={r.stdout.strip()!r}）⇒ 无 GUI，测不了"
    if session_locked() is True:
        return False, ("屏幕**已锁定**（ioreg CGSSessionScreenIsLocked=Yes）⇒ GUI 断言不成立："
                       "锁屏 shield 会改显示模式并重建窗口（截图失效 + 点击被吞）⇒ 解锁后重跑；"
                       "⛔ 这不是产品缺陷，也不当作通过")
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


def app_alive(pid):
    """进程是否还在 —— 用来分清「步骤失败」与「app 已死」（后者会把后续全连坐成 NO-PROC）。"""
    try:
        r = sh(["ps", "-p", str(pid), "-o", "pid="], timeout=8)
        return r.returncode == 0 and bool(r.stdout.strip())
    except Exception:  # noqa: BLE001
        return None


def panic_tail(evid, n=2):
    """`app.log` 里的 panic 行（app 死亡归因用；无则 ''）。只抄现场，不猜。"""
    p = Path(evid) / "app.log"
    if not p.exists():
        return ""
    keys = ("panicked at", "unexpected NULL", "Connection interrupted")
    lines = [l.strip() for l in p.read_text(errors="replace").splitlines()
             if any(k in l for k in keys)]
    return " | ".join(lines[-n:])[:400]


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
    # emit_ui 守卫「缺库零发射」（main.rs：db.exists() 检查，读口不得催生库）⇒
    # 全新隔离目录必须先有库文件，否则三环的遥测面全空。空文件即可：
    # NeobotStore::open 会幂等 migrate 建 schema（nt_store/mod.rs:241-251 实测）。
    (tmpd / "neobot.db").touch()
    port = pick_free_port()
    app = args.app
    cli = Path(args.cli)
    proc = None
    lis = None
    stub1 = None
    stub2 = None
    clip_saved = None
    r8_fid = None

    try:
        ok, why = preflight(app, cli, evid)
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

        # ── R6 种子（启动前落盘，实例 boot 后 UI 即读到）+ R8 round1（CLI 段）──
        seed_plugin(tmpd, rec)
        r8_convo, why = create_convo(cli, tmpd, R8_CONVO)
        if not r8_convo:
            rec.step("R8 会话创建（convo group）", False, why)
            rec.report()
            print(f"\n⇒ R8 会话建不出来（run --convo 需已存在 id）；证据：{evid}")
            return 1
        rec.step("R8 会话创建（convo group）", True, f"convo={r8_convo}")
        # S3：先种 MCP server（桌面启动时 init_mcp_bridge 注册 ⇒ 面板可见）。
        seed_mcp(tmpd, rec)
        stub1 = ModelStub(pick_free_port_avoid(port), evid / "stub-round1.log")
        if not stub1.wait_up(8):
            rec.step("R8 桩（round1）", False, f":{stub1.port} 起不来")
            rec.report()
            print(f"\n⇒ 退出码 2（测不了，⛔ 不当作通过）。证据：{evid}")
            return 2
        r1 = cli_round(cli, tmpd, stub1.port, r8_convo, evid, "round1")
        r8_fid = r8_assert_round1(cli, tmpd, find_db(tmpd), rec)
        stub1.kill()
        if not r8_fid:
            rec.report()
            print(f"\n⇒ R8 round1 未出 finding（run rc={r1.returncode}）；证据：{evid}")
            return 1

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
        # 截图失败先**重找窗口再截**：`screencapture -l <id>` 依赖窗口 id 在窗口服务器里仍有效，
        # 而「列举 → 截图」之间窗口可能被重建/回收（rp-live-18 实测：全屏截图 EXIT=0 正常、
        # 同刻 `-l` 失败 ⇒ 不是 TCC 权限问题，是 id 失效）。重找含 AX 互证，失败才报红。
        shot = shot_of(wid, evid / "01-boot.bmp")
        if not shot:
            w2 = wait_until(find_win, 12, 0.8)
            if w2:
                win = w2
                wid = win["id"]
                shot = shot_of(wid, evid / "01-boot.bmp")
        if not shot:
            lk = session_locked()
            rec.step("R1 截图", False,
                     "screencapture 失败（重找窗口后仍失败）"
                     + ("；**屏幕已锁定**（锁屏 shield 会改显示模式⇒窗口 id 失效）⇒ 解锁后重跑、"
                        "⛔ 不当作产品红" if lk is True else "；查 TCC 或窗口存活"))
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
        # 旧版此处预取 `ta`：R2 前 AX 空心 ⇒ 恒 None，R3 因此走像素回退且首击被
        # 窗口激活吞掉（live-4/5 实证）⇒ 已删除；R3 改为交互后重新枚举
        # （`r3_ta_now()`），AX value 回读判字。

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
            # 促发器交叉重试：attempt 1 保历史路径（System Events `click at`，R2 长期绿灯）；
            # attempt ≥2 换 **cliclick 真鼠标** —— rp-live-17 实证：`click at` 命中判定为真
            # （HIT）但对 WebKit 横幅钮可为 **no-op**（三次同点 ⇒ 横幅不隐、遥测仍 1、
            # 且每次坐标都是从 AX 真身取的中心 ⇒ 不是定位问题）。同类记录见 click_el 头注。
            clicked = (atomic_click(proc.proc.pid, btn[0], btn[1]) if attempt == 1
                       else click_pt(proc.proc.pid, btn[0], btn[1]))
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
        msg = "gate 自检 " + time.strftime("%H:%M:%S")

        def r3_ta_now():
            axs = ax_elements_ext(proc.proc.pid)
            return next((e for e in axs if e["role"] == "AXTextArea"), None)

        # 点击目标：AX 真身（R2 后树已激活）优先；像素回退。
        # 2026-10-19 live 实测（live-4/live-5 对账）：首击常被「窗口激活」吞掉
        # （live-4 试1 0→0、试2 才 0→232）⇒ 判据改 AX value 回读（**主题无关**：
        # 暗色主题下暗像素判字不可靠），尝试梯 ≤3（每梯 = 点击 + 粘贴 + 回读）。
        t_el = r3_ta_now()
        if t_el:
            tx, ty = center(t_el)
            tb = (int((t_el["x"] - wx - 8) * scale), int((t_el["y"] - wy - 8) * scale),
                  int((t_el["x"] + t_el["w"] - wx + 8) * scale),
                  int((t_el["y"] + t_el["h"] - wy + 8) * scale))
        else:
            pix = scan_input_row(s2) if s2 else None
            if not pix:
                rec.step("R3 输入域定位", False, "AX 无 TA 且像素回退失败")
                rec.report()
                return 1
            tx, ty = wx + pix[0] / scale, wy + pix[1] / scale
            tb = (pix[0] - 300, pix[1] - 40, pix[0] + 300, pix[1] + 40)
        before_dark = dark_count(s2, *tb) if s2 else 0

        typed_ok = False
        r3_detail = ""
        for attempt in range(1, 4):
            # 2026-10-19 对照实验（r3-repro2.py，A/B/C/D 四组）：
            #  System Events `click at` 对 WebKit 空 textarea 是 **no-op**（点击后焦点
            #  仍留在搜索框、粘贴进搜索框）——cliclick 真鼠标**同坐标**则 focus+粘贴
            #  成功（AXFocusedUIElement=AXTextArea、value 命中）。⇒ R3 主执行器改
            #  cliclick（CGEvent 真鼠标 = 人类等价物）；判据仍为 AX value 回读。
            osc = osa_raise(proc.proc.pid)
            r3 = "RAISE-FAIL"
            if osc == "OK" and CLICLICK:
                sh([CLICLICK, f"c:{int(tx)},{int(ty)}"], timeout=10)
                r3 = "cliclick"
            elif osc == "OK":
                r3 = atomic_click(proc.proc.pid, tx, ty)
            print(f"   [R3 attempt {attempt}] click TA@({tx:.0f},{ty:.0f}) via {r3}", flush=True)
            osa_raise(proc.proc.pid)
            sh(["pbcopy"], input=msg, timeout=10)
            key = osa_keys(proc.proc.pid, "key code 9 using command down")
            time.sleep(1.1)
            val = (r3_ta_now() or {}).get("value", "")
            s3 = shot_of(wid, evid / f"03-typed-{attempt}.bmp")
            after_dark = dark_count(s3, *tb) if s3 else -1
            typed_ok = bool(val) and msg in val
            r3_detail = (f"attempt {attempt}: click={r3}; AX value={val[-26:]!r}; "
                         f"暗像素 {before_dark}→{after_dark}（旁证）；keys={key}")
            if typed_ok:
                break
        rec.step("R3 粘贴落字（AX value 回读 ≤3 试）", typed_ok, r3_detail)

        # Enter 送达梯（2026-10-19 20:47 live 实测一次丢键：Enter osascript 返回 OK
        # 但输入框未清、消息未落库、横幅未亮 ⇒ 系统层偶发丢键/抢焦，非应用缺陷；
        # 隔离复现 ×3 全绿）。与粘贴同律：重按 ≤3 试，判据 = 输入框被清
        # （send 已在 keydown 同步清空）或 messages 表出现该消息。
        def enter_gate():
            v = (r3_ta_now() or {}).get("value", "")
            if typed_ok and val and v == "":
                return True
            r0 = sh(["sqlite3", str(db), "select count(*) from messages where text like 'gate 自检%';"],
                    timeout=10)
            try:
                return int(r0.stdout.strip()) >= 1
            except ValueError:
                return False

        enter = "no-enter"
        sent_started = False
        for attempt in range(1, 4):
            enter = osa_keys(proc.proc.pid, "key code 36")
            t0 = time.time()
            while time.time() - t0 < 6.0:
                if enter_gate():
                    sent_started = True
                    break
                time.sleep(1.0)
            if sent_started:
                break
            osa_raise(proc.proc.pid)
            time.sleep(0.4)
        enter = f"{enter}（试次={attempt}; 起送={'是' if sent_started else '否'}）"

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
            # 列名是 text 不是 content（2026-10-19 实测踩中：Parse error 被吞成空串）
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

        # ── R5 面板收起/重开（panel-x + ⌘\）──
        if not run_r5(proc.proc.pid, wid, evid, rec):
            rec.report()
            return 1

        # ── R6 插件面 v2（种子已在启动前落；安装面末步见 run_r6_install）──
        if not run_r6(proc.proc.pid, wid, evid, rec, tmpd):
            rec.report()
            return 1

        # ── R7 端点表单（填充 → 保存 → 删除两步）──
        if not run_r7(proc.proc.pid, wid, evid, rec, db):
            rec.report()
            return 1

        # ── R8 桌面段（round1 的 finding ⇒ 点『单次批准』）──
        if not run_r8_desktop(proc.proc.pid, wid, evid, rec, db, r8_fid):
            rec.report()
            return 1

        # ── R6-尾：安装面（面板内路径输入；原生 sheet 面已撤 —— 见 run_r6_install 头注）──
        if not run_r6_install(proc.proc.pid, wid, evid, rec, tmpd):
            rec.report()
            return 1

        # ── R8 round2：关停实例后同 convo 重放（新桩，计数从 0 起）──
        proc.kill()
        time.sleep(1.0)
        stub2 = ModelStub(pick_free_port_avoid(port), evid / "stub-round2.log")
        if not stub2.wait_up(8):
            rec.step("R8 桩（round2）", False, f":{stub2.port} 起不来")
            rec.report()
            return 2
        ok_r2 = run_r8_round2(cli, tmpd, stub2.port, r8_convo, evid, rec, db, r8_fid)
        stub2.kill()
        if not ok_r2:
            rec.report()
            return 1

        # ── R9 跨轮工具记忆（2026-10-20 新增）──
        #    判据两段：① 工具**真执行** ⇒ DB 里有工具事实行；
        #    ② 下一轮的**请求体**带事实块 ⇒ 模型真的「记得」上一轮做过什么。
        #    oracle：DB（convo_tool_facts）+ 桩落盘的请求体（DB 与 UI 都看不到请求）。
        r9_convo, why9 = create_convo(cli, tmpd, "r9facts")
        if not r9_convo:
            rec.step("R9 建会话", False, f"建会话失败：{why9}")
            rec.report()
            return 1
        stub_r9a = ModelStub(pick_free_port_avoid(port), evid / "stub-r9a.log")
        if not stub_r9a.wait_up(8):
            rec.step("R9 桩（a）", False, f":{stub_r9a.port} 起不来")
            rec.report()
            return 2
        cli_round_smart(cli, tmpd, stub_r9a.port, r9_convo, evid, "roundA")
        stub_r9a.kill()
        facts_n = 0
        try:
            # convo_id 来自应用生成的 UUID（不是用户输入）⇒ 拼进 SQL 无注入面。
            fr = sh(
                ["sqlite3", str(db),
                 f"select count(*) from convo_tool_facts where convo_id='{r9_convo}';"],
                timeout=10)
            facts_n = int((fr.stdout or "0").strip() or 0)
        except Exception as e:  # noqa: BLE001
            rec.step("R9 事实行查询", True, f"查询失败（口径不适用）：{e}")
        rec.step("R9 工具事实入库（工具真执行）", facts_n >= 1, f"convo_tool_facts 行数={facts_n}")
        stub_r9b = ModelStub(pick_free_port_avoid(port), evid / "stub-r9b.log")
        if not stub_r9b.wait_up(8):
            rec.step("R9 桩（b）", False, f":{stub_r9b.port} 起不来")
            rec.report()
            return 2
        cli_round_smart(cli, tmpd, stub_r9b.port, r9_convo, evid, "roundB")
        stub_r9b.kill()
        bodies_hit = []
        for sp in (getattr(stub_r9b, "bodies", None),):
            if not sp or not Path(sp).exists():
                continue
            for line in Path(sp).read_text(encoding="utf-8", errors="replace").splitlines():
                if "早前几轮的工具事实" in line:
                    bodies_hit.append(sp)
                    break
        rec.step("R9 跨轮工具记忆：下一轮请求带事实块", bool(bodies_hit),
                 f"命中请求体文件={bodies_hit or '（无）'}（桩落盘 oracle）")
        if facts_n < 1 or not bodies_hit:
            rec.report()
            return 1

        rec.report(extra="\n八环全过；证据位图：01-boot / 02-retry-final / 03-typed / "
                         "03-sendfail-final / 04-tasks-nav / 05-task-detail / 06-panel-collapsed / "
                         "07-panel-reopened / 08-plugins-tab / 09-plugin-quarantined / "
                         "10-plugin-install-dialog / 11-approval-card / 12-approval-decided")
        print(f"\n✅ 八环全过。证据目录：{evid}")
        return 0

    finally:
        if clip_saved:
            try:
                sh(["pbcopy"], input=clip_saved, timeout=10)
            except Exception:  # noqa: BLE001
                pass
        if lis:
            lis.kill()
        for s in (stub1, stub2):
            if s:
                s.kill()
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
            "AX_ENUM_EXT": AX_ENUM_EXT_TPL.format(pid=123),
            "AX_WIN": AX_WIN_TPL.format(pid=123),
            "AX_WINCNT": AX_WINCNT_TPL.format(pid=123),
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
        # H) R6 种子契约：最小合法 manifest（name+command 必填，同 nt_plugins.rs PluginManifest）
        seed = json.loads(R6_SEED)
        assert set(seed) == {"name", "command"}, seed
        assert seed.get("name") == R6_PLUGIN_NAME and seed.get("command"), seed
        n += 1
        # H2) R6-尾 面板内路径安装的新 manifest（与种子不同名 ⇒ 不会撞重名拒绝分支）
        tail = json.loads(R6_TAIL_SEED)
        assert set(tail) == {"name", "command"}, tail
        assert tail.get("name") and tail["name"] != R6_PLUGIN_NAME and tail.get("command"), tail
        n += 1
        # I) R8 桩契约：tool_calls 形状（OpenAI 兼容）+ 桩源码 compile+eval 双验
        #    （eval 抓「语法合法但运行即炸」类：null/true 残渣会在此 NameError）
        tj = json.loads(json.dumps(STUB_JSON))
        fn = tj["choices"][0]["message"]["tool_calls"][0]["function"]
        assert fn["name"] == "bash", fn
        assert json.loads(fn["arguments"]) == R8_ARGS, fn
        assert tj["choices"][0]["message"]["tool_calls"][0]["id"], "tool_call id 不得空"
        srcI = stub_source()
        compile(srcI, "<model-stub>", "exec")
        lineI = next(l for l in srcI.splitlines() if l.startswith("TOOL_CALL = "))
        assert eval(lineI.split(" = ", 1)[1], {}) == STUB_JSON, "嵌字面量真求值必须等于 STUB_JSON"
        n += 1
        # J) 扩展 AX 解析：9 字段/角色白名单/坏行即跳/missing value 归一
        #    2026-10-19：AXRadioButton 入白名单（设置 tab 真身角色）——夹具含 radio 行证真。
        fx = ("AXButton|10|20|30|12|主按钮|保存端点|missing value|missing value\n"
              "AXTextField|5|60|200|22|模型|missing value|typed-value|opencode/space-bunny-free\n"
              "AXStaticText|1|2|3|4|missing value|契约缺口 4（阻断 2）|missing value|missing value\n"
              "AXCheckBox|1|1|1|1|d|t|1|missing value\n"
              "AXRadioButton|1275|134|30|20||插件|missing value|missing value\n"
              "AXTotallyUnknown|0|0|0|0|x|y|z|w\n"
              "AXButton|bad|1|2|3|d|t|v|p\n")
        elsJ = parse_ax_ext(fx)
        assert len(elsJ) == 5, elsJ
        assert elsJ[0]["desc"] == "主按钮" and elsJ[0]["value"] == "" and elsJ[0]["ph"] == ""
        assert elsJ[1]["ph"] == "opencode/space-bunny-free" and elsJ[1]["value"] == "typed-value"
        assert elsJ[2]["title"].startswith("契约缺口")
        assert elsJ[4]["role"] == "AXRadioButton" and elsJ[4]["title"] == "插件"
        assert find_btn(elsJ, "保存端点") is not None and find_btn(elsJ, "模型") is None
        n += 1
        # K) palette 词唯一性（从真源 12-script-boot.html 的 ACTIONS 表核）：
        #    nav_palette 用词必须唯一命中目标动作（过滤器 = (label+cli).includes）。
        #    2026-10-19：boot part 由 11 顺延为 12（11 = 生成式面板脚本），路径同步。
        boot = (REPO / "desktop-ui/parts/12-script-boot.html").read_text(encoding="utf-8")
        acts = re.findall(r'label:\s*"([^"]+)",\s*cli:\s*"([^"]+)"', boot)
        assert len(acts) >= 10, f"ACTIONS 表解析异常：{len(acts)} 条"
        for word in ("任务", "设置"):
            hits = [lbl for lbl, cli in acts if word in (lbl + cli)]
            assert len(hits) == 1 and hits[0].startswith(word), (word, hits)
        n += 1
        # L) R7 删除钮**视觉定位**：红簇活态 / 中性灰死态 / 浅粉伪阳（r-g 不足）抑制
        #    —— 夹具证 red_clusters 有牙（死态与伪阳都必须判空，否则会点到中性钮上）
        imgL = [[(255, 255, 255)] * W for _ in range(H)]
        for yy in range(300, 328):  # 活态：--danger 实心块（#DC2626 域）
            for xx in range(500, 560):
                imgL[yy][xx] = (220, 38, 38)
        for yy in range(200, 214):  # 死态：muted 灰（.card-desc 同色域）
            for xx in range(500, 560):
                imgL[yy][xx] = (140, 140, 145)
        for yy in range(250, 264):  # 伪阳：浅粉描边（r-g=60 < 80）
            for xx in range(500, 560):
                imgL[yy][xx] = (240, 180, 180)
        pL = td / "l.bmp"
        write_bmp(pL, W, H, imgL)
        clsL = red_clusters(Shot.load(pL), 400, 150, 700, 360)
        assert len(clsL) == 1 and 300 <= clsL[0][1] <= 327, clsL
        assert not red_clusters(Shot.load(pL), 400, 150, 700, 240), "灰带不得计红"
        assert not red_clusters(Shot.load(pL), 400, 245, 700, 290), "浅粉不得伪阳"
        n += 1
        # M) 锁屏位解析（纯函数）：Yes 活态 / No 死态 / **无此键 → None**（不得当「没锁」）
        #    —— 夹具证 R0 前置门有牙：真锁屏字符串取自 2026-10-20 实机 `ioreg -n Root -d1`。
        locked_s = ('{"IOConsoleUsers" = ({"kCGSSessionOnConsoleKey"=Yes,"kCGSessionUserNameKey"="neo",'
                    '"CGSSessionScreenLockedTime"=1792429483,"CGSSessionScreenIsLocked"=Yes,'
                    '"kCGSessionAuditID"=100021})}')
        unlocked_s = locked_s.replace('"CGSSessionScreenIsLocked"=Yes', '"CGSSessionScreenIsLocked"=No')
        assert parse_locked(locked_s) is True, "活态必须判 True"
        assert parse_locked(unlocked_s) is False, "死态必须判 False"
        assert parse_locked("no such key here") is None, "键缺失必须 None（不得当没锁）"
        assert parse_locked("") is None, "空输入必须 None"
        n += 1
    print(f"selftest ok: {n}/13 夹具全过（死/活两态 + 伪阳抑制 + 解析 + 梯坐标 + AX 模板（含扩展）"
          f" + R4/R6/R8 设施 + AX 扩展解析 + palette 词唯一性 + R7 红簇定位 + 锁屏位解析）")
    return 0


def main():
    ap = argparse.ArgumentParser(description="neobot 真窗回归门（real-window-probe 配方）")
    ap.add_argument("--selftest", action="store_true", help="纯函数夹具自证（无 GUI）")
    ap.add_argument("--app", default=str(APP_DEFAULT), help="被测二进制")
    ap.add_argument("--cli", default=str(CLI_DEFAULT), help="R8 用的 neobot CLI（缺省 target/debug/neobot）")
    ap.add_argument("--evidence", default=None, help="证据目录（默认 TMPDIR 新目录）")
    ap.add_argument("--keep-app", action="store_true", help="跑完保留实例（调试）")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    return run_live(args)


if __name__ == "__main__":
    sys.exit(main())
