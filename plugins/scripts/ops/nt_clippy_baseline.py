#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""clippy 逐 crate 清单式棘轮门（2026-10-21 建门）

## 这道门解决什么

CI 现状（建门当日实测，见 .github/workflows/）：
- ``lint.yml:11`` 有 workflow 级 ``RUSTFLAGS: -D warnings`` ⇒ 那条 clippy 腿判红。
- ``ci.yml:859`` 同命令但该 workflow 的 env 没有 ⇒ 那条 clippy 腿不判红。
  ⇒ **两条腿口径不一致**（一个判红一个不判红）。
- 两条腿都带 ``--no-deps`` ⇒ 依赖 crate 不被 clippy lint ⇒ **16 个 workspace crate
  从未被 CI lint 过**（含 crates/nt-neocode-rules 的 20 条存量 lint）。

⇒ 本门把「clippy 判红」这件事变成**可棘轮**的：存量 lint 进基线豁免，
只拦**新增** lint（与 check-fmt-baseline.sh / check-unwrap.sh 同一信任模型）。

## 形态：照抄仓内同型先例

- 基线形态 = **清单式**（不是计数）。理由照抄 plugins/scripts/unwrap-baseline.txt
  第 5 行：「A count would let 'delete one, add one' hide」。逐 crate 分段，
  每条一个位点。
- 基线路径 = **plugins/scripts/clippy-baseline.txt**（与 fmt-drift-baseline.txt /
  unwrap-baseline.txt 同目录同风格：门旁边一个 ``<主题>-baseline.txt``）。
- ``--strict`` 语义 = **默认 advisory（报告，退出码 0）；--strict 有新增 ⇒ 退出码 1**，
  与 check-fmt-baseline.sh 同形。
- 输出风格 = 每条新增一行 ``NEW <crate>\\t<file>:<line>\\t<lint名>``，
  末尾一行 ``SUMMARY rc=<码> crates=<数> new=<数> fixed=<数>``。

## 键：为什么不用 ``file:line`` 直接当身份

朴素键 ``<crate>\\t<file>:<line>\\t<lint名>`` 有**行号漂移**问题：上游改一行代码，
下面所有 lint 的行号全变 ⇒ 上百个位点同时变成「新增 + 已修」，门必红。
本仓已经踩过这个坑并付了迁移代价（check-unwrap.sh 头注：v1 的 ``path:line``
键「实测旧键已陈旧 132 条」，v2 改成内容锚点）。

⇒ 本门的键 = ``<crate>\\t<file>:<line>\\t<lint名>\\t<锚点>``：
前三段照任务书建议，第四段是**内容锚点**（该位点源码行归一化后的 sha1 前 16 位），
用来在行号漂移时仍认出「同一条」。比对按 ``(crate, file, lint)`` 分族逐条配：
- 基线行**带锚点** ⇒ 按锚点配 ⇒ 同一条 lint 换了行号仍认得出 ⇒ 记 **漂移**
  （不算新增）。这是行号漂移免疫的关键。
- 基线行**无锚点**（3 列旧格式）⇒ 只认同行号 ⇒ 保守（宁可多报，不漏报）。
- 配不上的实测 ⇒ 新增（NEW）；配不上的基线 ⇒ 已修（FIXED，不判红但要报告）。

## 作用域：基线首行 ``# scope:`` 显式记棘轮范围

只按「位点清单」判范围 ⇒ 某 crate 存量清零后它就悄悄退出范围 ⇒ 门退化成永绿
（结构上不可能失败）。⇒ 范围**单独记**在基线首行 ``# scope: <crate> ...``：
- 范围来自基线声明 ⇒ 每次跑门只 lint 范围内的 crate（不必编全仓；实测全仓要
  编 core，紧机器上直接 OOM ⇒ 门跑不动）。
- 基线**缺 scope 行** ⇒ **不猜**（猜＝全仓 lint 或永绿）⇒ 退出码 2。

## 采集：为什么用 --message-format json 而不是 short

任务书建议 ``--message-format short``。**实测该格式不带 lint 名**：
短格式输出的是 ``file:line:col: warning: <说明文字>``，说明文字是
「length comparison to zero」这类**散文**，不是 lint 标识；
而基线键需要 lint 名（否则 clippy::len_zero 与 clippy::needless_borrow 无法区分）。
json 格式的 ``message.code.code`` 才带 lint 名，且 ``spans[]`` 带
file/line/column/源码文本 ⇒ 一次采集同时拿到键与锚点。

⇒ 本门用 ``cargo clippy --no-deps -p <crate> --lib --message-format json``。

注意：**json 输出是 JSONL（一行一个 JSON 对象），不是一个 JSON 数组。**
本仓上一版纯 bash 采集器用 ``json.load(sys.stdin)`` 解析它 ⇒ 实测必然抛
JSONDecodeError（Extra data: line 2 column 1）⇒ 它被 except 吞掉后
``sys.exit(0)`` ⇒ **每次都采到 0 条 lint** ⇒ 基线恒空 ⇒ 门恒绿 ⇒
「结构上不可能失败」（本仓纪律：报 PASS 却结构上不可能失败 = 假门）。
⇒ 本门**逐行** json.loads（见 parse_clippy_json），且采集为空时**退出码 2**
而不是当绿。

## 归属：一条 lint 属于哪个 crate

``--no-deps`` 之下，被 lint 的 crate 的**路径依赖**仍会冒出自己的 rustc 告警
（实测：lint b 时 a 的 unused_variables 也混在输出里）⇒ 不能把本次输出整体
记到「本次要 lint 的那个 crate」名下。
⇒ 用 cargo json 的 ``manifest_path`` 对账：只收**属于本次这个 crate 自身
manifest** 的诊断；registry 依赖（非本仓成员）与别的成员的诊断直接丢弃
（每个成员都会被单独 lint 一遍，重复收会双计）。

## 采集失败与「未采集」必须与「零 lint」分开

- 基线文件不存在 ⇒ 打印「基线不存在 ⇒ 请先 --update-baseline」并**退出码 2**。
  （否则首次运行会把全部存量当新增 ⇒ CI 第一跑就红一片。）
  这个判定放在**采集之前**：否则首次运行会先花一小时编一遍全仓，
  再告诉你「基线没生成」⇒ 白跑（自证第 10 项钉住「不跑 cargo」）。
- 采集**没跑完**（cargo 的 json 流里没有 ``build-finished`` 记录）⇒ 退出码 2。
  （这是「采集失败被当成绿」的主要形态 ⇒ 必须单独钉住，自证第 7 项。）
- 采集为空（一个诊断都没有）而**基线非空** ⇒ 退出码 2。
  （基线说有、本次说没有 ⇒ 更可能是采集坏了，不是「全清完了」⇒ 宁可报未采集。）
- 两侧皆空 ⇒ 绿（仓内已净身，这是合法终态）。

## 自证（--selftest）

合成夹具（临时目录，**不跑 cargo、不写仓库**、退出即清理）覆盖十态：
一致⇒绿 / 多一条⇒红 / 少一条⇒绿（已修）/ 行号漂移⇒只报 MOVED 不报新增 /
基线不存在⇒退出码 2 / 采集为空⇒退出码 2 / 采集未跑完⇒退出码 2 /
两侧皆空⇒绿 / 输出格式（NEW 行 + SUMMARY 行）/ 基线缺失⇒**未跑 cargo**。
⇒ 门可失败（不是结构上不可能红）。

## 用法

    python3 plugins/scripts/ops/nt_clippy_baseline.py                    # 报告（advisory）
    python3 plugins/scripts/ops/nt_clippy_baseline.py --strict           # 有新增 ⇒ 退出码 1
    python3 plugins/scripts/ops/nt_clippy_baseline.py --update-baseline  # 重记基线
    python3 plugins/scripts/ops/nt_clippy_baseline.py --list             # 看基线分布
    python3 plugins/scripts/ops/nt_clippy_baseline.py --selftest         # 合成夹具自证
    python3 plugins/scripts/ops/nt_clippy_baseline.py --crate nt-neocode-rules
    python3 plugins/scripts/ops/nt_clippy_baseline.py --root <dir> --baseline <file>
    python3 plugins/scripts/ops/nt_clippy_baseline.py --all-targets      # 扩到 bin/test/bench

退出码：0 无新增；1 有新增（--strict）；2 用法/IO/采集错。
"""

from __future__ import annotations

import argparse
import glob as globmod
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from collections import defaultdict

# plugins/scripts/ops/nt_clippy_baseline.py -> 仓库根（剥 4 层，与同目录其它门一致）
REPO = os.path.dirname(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
)

#: 基线默认路径（相对扫描根）。与 fmt-drift-baseline.txt / unwrap-baseline.txt 同风格：
#: 门旁边一个 <主题>-baseline.txt。
BASELINE_REL = os.path.join("plugins", "scripts", "clippy-baseline.txt")

EXIT_OK = 0
EXIT_NEW = 1
EXIT_ERROR = 2

LEVELS = ("warning", "error")


class GateError(Exception):
    """门自身无法判定（用法错 / IO 错 / 采集错）。⇒ 退出码 2。"""


# ── TOML 读取（tomllib 优先，缺了退回正则）────────────────────────────
def _read_toml(path):
    """读一个 TOML 文件成 dict。没有 tomllib 时退回正则只取需要的字段。"""
    try:
        import tomllib
    except ImportError:
        tomllib = None
    if tomllib is not None:
        with open(path, "rb") as fh:
            return tomllib.load(fh)
    with open(path, encoding="utf-8", errors="replace") as fh:
        text = fh.read()
    out = {}
    m = re.search(r'(?m)^\s*name\s*=\s*"([^"]+)"', text)
    if m:
        out.setdefault("package", {})["name"] = m.group(1)
    return out


# ── 仓库结构：找出要 lint 的 crate ─────────────────────────────────────
def repo_crates(root):
    """扫描根下的 workspace 成员，返回 [{pkg, dir, manifest}]。

    只取 workspace 成员（根 Cargo.toml 的 [workspace] members）；
    成员目录名与包名可能不同（neotrix-core 目录的包名是 neotrix），
    所以包名一律从成员自己的 Cargo.toml 读。
    """
    root_manifest = os.path.join(root, "Cargo.toml")
    if not os.path.isfile(root_manifest):
        raise GateError("扫描根下没有 Cargo.toml：%s" % root)
    data = _read_toml(root_manifest)
    members = (data.get("workspace") or {}).get("members") or []
    crates = []
    for member in members:
        member = str(member).strip()
        if not member:
            continue
        for mdir in sorted(globmod.glob(os.path.join(root, member))):
            mdir = os.path.normpath(mdir)
            manifest = os.path.join(mdir, "Cargo.toml")
            if not os.path.isfile(manifest):
                continue
            mdata = _read_toml(manifest)
            pkg = ((mdata.get("package") or {}).get("name") or "").strip()
            if not pkg:
                pkg = os.path.basename(mdir)
            crates.append(
                {
                    "pkg": pkg,
                    "dir": os.path.relpath(mdir, root),
                    "manifest": manifest,
                }
            )
    if not crates:
        raise GateError("workspace 成员为空（root=%s）" % root)
    return crates


def _path_key(path):
    """路径的稳定键（解符号链接，因 macOS 的 /tmp -> /private/tmp）。"""
    if not path:
        return ""
    try:
        return os.path.realpath(path)
    except OSError:
        return os.path.abspath(path)


# ── 采集：跑 clippy 并解析 ─────────────────────────────────────────────
def _default_runner(cmd, cwd, env):
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        errors="replace",
    )
    return proc.returncode, proc.stdout, proc.stderr


def clippy_env():
    """采集用的环境变量。

    要点：**摘掉 RUSTFLAGS**。CI 的 lint.yml 在 workflow 级设了
    ``RUSTFLAGS: -D warnings`` ⇒ 同样的告警会被提升成 error，采集到的
    清单就与「本机真实存量」不是一回事（口径漂了）。
    采集要的是中性清单 ⇒ 显式不继承 -D warnings。
    """
    env = dict(os.environ)
    env.pop("RUSTFLAGS", None)
    env["CARGO_TERM_COLOR"] = "never"
    return env


def anchor_of(span):
    """位点内容锚点：源码行归一化后的 sha1 前 16 位。

    行号漂移时（同一条 lint 换了行号），锚点不变 ⇒ 仍能认出是同一条。
    """
    parts = []
    for t in span.get("text") or []:
        if isinstance(t, dict) and t.get("text"):
            parts.append(str(t["text"]))
    raw = "\n".join(parts)
    norm = re.sub(r"\s+", " ", raw).strip()
    if not norm:
        return ""
    return hashlib.sha1(norm.encode("utf-8")).hexdigest()[:16]


def parse_clippy_json(text, root, owner_manifest_key):
    """解析 cargo 的 json 消息流 ⇒ (位点清单, 跑完证明)。

    ``owner_manifest_key`` = 本次要收的那个 crate 的 manifest 路径键。
    诊断的 manifest_path 与它相等才收 ⇒ 依赖 crate 冒出来的告警被挡掉。

    返回的第二个值 = **跑完证明**：流里出现 ``reason == "build-finished"``
    ⇒ cargo 这次真的把 crate 编译完了。缺这个证明 ⇒ 本次采集不可信
    （可能是 cargo 没输出/半路失败）⇒ 门不能把它当「零 lint ⇒ 绿」。
    """
    sites = []
    finished = False
    objects = 0
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            obj = json.loads(line)
        except ValueError:
            continue
        objects += 1
        reason = obj.get("reason")
        if reason == "build-finished":
            # cargo 自报编译成败：success=false ⇒ 这次没编完 ⇒ 不算「跑完证明」。
            finished = obj.get("success") is not False
            continue
        if reason != "compiler-message":
            continue
        if _path_key(obj.get("manifest_path") or "") != owner_manifest_key:
            continue
        msg = obj.get("message") or {}
        level = msg.get("level")
        if level not in LEVELS:
            continue
        code = (msg.get("code") or {}).get("code")
        if not code:
            continue
        span = None
        for sp in msg.get("spans") or []:
            if sp.get("is_primary"):
                span = sp
                break
        if span is None:
            spans = msg.get("spans") or []
            span = spans[0] if spans else None
        if not span:
            continue
        fname = span.get("file_name") or ""
        if not fname:
            continue
        if os.path.isabs(fname):
            fname = os.path.relpath(fname, root)
        fname = fname.replace(os.sep, "/")
        sites.append(
            {
                "file": fname,
                "line": int(span.get("line_start") or 0),
                "lint": str(code),
                "anchor": anchor_of(span),
            }
        )
    # ── 格式漂移自检 ──────────────────────────────────────────────────
    #   正常一次 cargo 采集会吐出几十个 JSON 对象（实测单 crate 39 个：
    #   compiler-artifact 32 ＋ build-script-executed 6 ＋ build-finished 1）。
    #   若只剩下「build-finished 一个对象」⇒ 输出格式变了或 stdout 被污染
    #   ⇒ 此时 sites=0 会被误读成「零 lint ⇒ 绿」⇒ **假绿通道**。
    #   ⇒ 判为未采集（退出码 2），不当绿。
    if finished and objects <= 1:
        raise GateError(
            "clippy JSON 流只解析出 %d 个对象（仅 build-finished 证明）⇒ "
            "疑似输出格式漂移或 stdout 被污染 ⇒ 判为未采集，不判绿。" % objects
        )
    return sites, finished


def collect_crate(root, crate, runner=None, all_targets=False):
    """采集单个 crate 的 lint 位点 ⇒ (位点清单, 跑完证明)。"""
    runner = runner or _default_runner
    cmd = [
        "cargo",
        "clippy",
        "--no-deps",
        "-p",
        crate["pkg"],
    ]
    # target 口径：默认只 lib；--all-targets 扩到 bin/test/bench/example
    # （裁决 T2 ④：bin/nt_neocode.rs 4000+ 行现在没人看）。
    cmd += ["--all-targets"] if all_targets else ["--lib"]
    cmd += ["--message-format", "json"]
    try:
        rc, out, err = runner(cmd, root, clippy_env())
    except OSError as exc:
        raise GateError("cargo 起不来（crate=%s）：%s" % (crate["pkg"], exc))
    if rc != 0:
        tail = "\n".join((err or "").strip().splitlines()[-6:])
        raise GateError(
            "clippy 采集失败（crate=%s，rc=%d）：\n%s" % (crate["pkg"], rc, tail)
        )
    try:
        sites, finished = parse_clippy_json(out, root, _path_key(crate["manifest"]))
    except GateError as exc:
        raise GateError("crate=%s：%s" % (crate["pkg"], exc))
    for s in sites:
        s["crate"] = crate["pkg"]
    return sites, finished


def clippy_version():
    """当前 clippy 版本（记进基线头注，供口径追溯）。拿不到就空串。"""
    try:
        proc = subprocess.run(
            ["cargo", "clippy", "--version"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            errors="replace",
            timeout=60,
        )
    except (OSError, subprocess.SubprocessError):
        return ""
    return proc.stdout.strip()


# ── 基线读写 ────────────────────────────────────────────────────────────
def load_baseline(path):
    """读基线 ⇒ 位点清单。缺文件 ⇒ GateError（调用方决定退出码）。"""
    if not os.path.isfile(path):
        raise GateError("基线不存在 ⇒ 请先 --update-baseline：%s" % path)
    sites = []
    with open(path, encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            line = raw.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            cols = line.split("\t")
            if len(cols) < 3:
                raise GateError("基线行格式不对（期望 tab 分隔的 4 列）：%s" % line)
            crate = cols[0].strip()
            where = cols[1].strip()
            lint = cols[2].strip()
            anchor = cols[3].strip() if len(cols) > 3 else ""
            m = re.match(r"^(.*):(\d+)$", where)
            if not m:
                raise GateError("基线行的位点格式不对（期望 file:line）：%s" % line)
            sites.append(
                {
                    "crate": crate,
                    "file": m.group(1),
                    "line": int(m.group(2)),
                    "lint": lint,
                    "anchor": anchor,
                }
            )
    return sites


def format_baseline(sites, version, scope=None):
    """位点清单 ⇒ 基线文本（逐 crate 分段）。

    ``scope``＝**棘轮范围内的 crate 名单**（与位点清单分开记）：
    某 crate 可以「在范围内但当前 0 条存量」⇒ 只记位点会让它悄悄退出范围
    ⇒ 门变永绿（结构上不可能失败）⇒ 故范围必须显式落在基线里。
    """
    out = []
    if scope is None:
        scope = []
        for st in sites:
            if st["crate"] not in scope:
                scope.append(st["crate"])
    out.append("# scope: %s" % " ".join(scope))
    out.append("# clippy 存量 lint 基线 — generated 2026-10-21 起维护。")
    out.append("# 棘轮：只拦新增（NEW）。存量进基线豁免，--update-baseline 重记（棘轮只向下）。")
    out.append("# 格式：<crate>\\t<file>:<line>\\t<lint名>\\t<内容锚点>")
    out.append("# 重记：bash plugins/scripts/check-clippy-baseline.sh --update-baseline")
    out.append("# 计数会让「删一条补一条」藏起来，所以这里是清单（照 unwrap-baseline.txt 第 5 行）。")
    out.append(
        "# 锚点＝该位点源码行归一化后的 sha1 前 16 位：行号漂移时据此认出是同一条，不误报新增。"
    )
    if version:
        out.append("# clippy: %s" % version)
    out.append("")
    by_crate = defaultdict(list)
    for s in sites:
        by_crate[s["crate"]].append(s)
    for crate in sorted(by_crate):
        out.append("# crate: %s" % crate)
        for s in sorted(
            by_crate[crate], key=lambda x: (x["file"], x["line"], x["lint"])
        ):
            out.append(
                "%s\t%s:%d\t%s\t%s"
                % (s["crate"], s["file"], s["line"], s["lint"], s["anchor"])
            )
        out.append("")
    return "\n".join(out).rstrip("\n") + "\n"


def baseline_scope(path):
    """读基线里的作用域声明（`# scope: a b c`）⇒ crate 名单。

    作用域与位点清单**分开记**：某 crate 可「在棘轮范围内但当前 0 条存量」
    ⇒ 只按位点判范围会让它悄悄退出范围 ⇒ 门退化成永绿。
    基线文件不存在 ⇒ 空作用域（调用方据此判「无法判定」）。
    """
    scope = []
    if not os.path.isfile(path):
        return scope
    with open(path, encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            line = raw.strip()
            if not line.startswith("# scope:"):
                continue
            for tok in line[len("# scope:"):].split():
                if tok not in scope:
                    scope.append(tok)
            break
    return scope


def write_baseline(path, sites, version, scope=None):
    """写基线（先写临时文件再改名 ⇒ 半截文件不会留在基线路径上）。"""
    text = format_baseline(sites, version, scope=scope)
    parent = os.path.dirname(os.path.abspath(path))
    if parent and not os.path.isdir(parent):
        os.makedirs(parent, exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as fh:
        fh.write(text)
    os.replace(tmp, path)


# ── 比对 ────────────────────────────────────────────────────────────────
def _group_key(s):
    """位点分组键：同 crate+file+lint 视为同一族（行号与锚点不参与）。"""
    return (s["crate"], s["file"], s["lint"])


def compare(baseline_sites, current_sites):
    """基线 vs 实测 ⇒ (新增, 已修, 漂移)。

    按 (crate, file, lint) 分族配对（族内逐条配，不做跨族乱配）：
    - 基线行**带锚点**（本门写的 4 列格式）：按锚点配 ⇒ 同一条 lint 换了行号
      仍认得出 ⇒ 记 **漂移**（不算新增）。这是行号漂移免疫的关键。
    - 基线行**无锚点**（3 列旧格式，别窗写的）：只认「同行号」配对 ⇒ 不制造
      假新增；行号变了就当已修 + 新增（保守：宁可多报，不漏报）。
    - 配不上的实测 ⇒ 新增（NEW）。
    - 配不上的基线 ⇒ 已修（FIXED，不判红，但要报告 ⇒ 提示可收缩基线）。
    """
    b_by_group = defaultdict(list)
    c_by_group = defaultdict(list)
    for s in baseline_sites:
        b_by_group[_group_key(s)].append(s)
    for s in current_sites:
        c_by_group[_group_key(s)].append(s)

    new = []
    fixed = []
    moved = []
    for g in sorted(set(b_by_group) | set(c_by_group)):
        bs = list(b_by_group.get(g, []))
        cs = list(c_by_group.get(g, []))
        used = set()  # 已配上的当前侧下标（用下标而非对象，避免等值 dict 误删）
        for b in bs:
            anchor = b.get("anchor") or ""
            hit_idx = None
            if anchor:
                # 带锚点 ⇒ 找同锚点（行号可不同 ⇒ 记漂移）
                for i, c in enumerate(cs):
                    if i not in used and c.get("anchor") == anchor:
                        hit_idx = i
                        break
            else:
                # 无锚点（3 列旧格式）⇒ 只认同行号
                for i, c in enumerate(cs):
                    if i not in used and c["line"] == b["line"]:
                        hit_idx = i
                        break
            if hit_idx is None:
                fixed.append(b)
                continue
            used.add(hit_idx)
            hit = cs[hit_idx]
            if hit["line"] != b["line"]:
                moved.append((b, hit))
        for i, c in enumerate(cs):
            if i not in used:
                new.append(c)

    new = sorted(new, key=lambda x: (x["crate"], x["file"], x["line"], x["lint"]))
    fixed = sorted(fixed, key=lambda x: (x["crate"], x["file"], x["line"], x["lint"]))
    return new, fixed, moved


# ── 报告 ────────────────────────────────────────────────────────────────
def report(new, fixed, moved, crates_n, strict):
    # 输出格式（任务书指定）：每条 NEW 一行 `NEW <crate>\t<file>:<line>\t<lint名>`；
    # 末尾一行 `SUMMARY rc=<码> crates=<数> new=<数> fixed=<数>`。
    for s in new:
        print("NEW %s\t%s:%d\t%s" % (s["crate"], s["file"], s["line"], s["lint"]))
    for s in fixed:
        print("FIXED %s\t%s:%d\t%s" % (s["crate"], s["file"], s["line"], s["lint"]))
    for old, cur in moved:
        print(
            "MOVED %s\t%s:%d->%d\t%s"
            % (cur["crate"], cur["file"], old["line"], cur["line"], cur["lint"])
        )
    if fixed:
        print(
            "提示：%d 条基线位点已不存在（已修）⇒ 可 --update-baseline 收缩基线（棘轮只向下）。"
            % len(fixed)
        )
    if moved:
        print(
            "提示：%d 条位点行号漂移（内容锚点相同）⇒ 不计新增；--update-baseline 可刷新行号。"
            % len(moved)
        )
    rc = EXIT_NEW if (strict and new) else EXIT_OK
    if new and not strict:
        print("提示：有新增 lint，默认 advisory 不判红；--strict 在此判红。")
    print("SUMMARY rc=%d crates=%d new=%d fixed=%d" % (rc, crates_n, len(new), len(fixed)))
    return rc


def cmd_list(path):
    if not os.path.isfile(path):
        print("无基线：%s" % path)
        return EXIT_OK
    sites = load_baseline(path)
    by_crate = defaultdict(int)
    by_lint = defaultdict(int)
    for s in sites:
        by_crate[s["crate"]] += 1
        by_lint[s["lint"]] += 1
    print("=== clippy lint 基线（%d 条位点）：%s ===" % (len(sites), path))
    for crate in sorted(by_crate):
        print("  %-40s %d" % (crate, by_crate[crate]))
    print("  -- 按 lint 名 --")
    for lint in sorted(by_lint, key=lambda k: (-by_lint[k], k)):
        print("  %-40s %d" % (lint, by_lint[lint]))
    return EXIT_OK


# ── 门主流程 ────────────────────────────────────────────────────────────
def gate(args, runner=None):
    root = os.path.abspath(args.root or REPO)
    baseline = args.baseline or os.path.join(root, BASELINE_REL)
    if not os.path.isabs(baseline):
        baseline = os.path.join(root, baseline)

    if args.list:
        return cmd_list(baseline)

    # ── 顺序要紧：基线缺失要在**采集之前**判掉 ──
    #   否则首次运行会先花一小时编一遍全仓，再告诉你「基线没生成」⇒ 白跑。
    #   更新模式例外（它就是来建基线的 ⇒ 基线缺失是正常态）。
    if not args.update_baseline and not os.path.isfile(baseline):
        raise GateError("基线不存在 ⇒ 请先 --update-baseline：%s" % baseline)

    all_crates = repo_crates(root)
    crates = all_crates
    if args.crate:
        wants = [w for w in (args.crate if isinstance(args.crate, list) else [args.crate]) if w]
        picked = []
        for want in wants:
            hit = [
                c
                for c in all_crates
                if c["pkg"] == want or os.path.basename(c["dir"]) == want
            ]
            if not hit:
                raise GateError(
                    "没有这个 crate：%s（可选：%s）"
                    % (want, " / ".join(c["pkg"] for c in all_crates))
                )
            picked.extend(hit)
        crates = picked
    else:
        # ── 作用域来自基线声明（`# scope:`）──────────────────────
        #   只 lint 棘轮范围内的 crate ⇒ 每次跑门不必编全仓（实测全仓要编 core，
        #   在紧机器上直接 OOM ⇒ 门形同虚设）。
        #   基线里没有 scope 行 ⇒ **不猜**（猜=全仓 lint 或永绿）⇒ 判「无法判定」。
        scope = baseline_scope(baseline)
        if scope:
            picked = []
            for want in scope:
                hit = [
                    c
                    for c in all_crates
                    if c["pkg"] == want or os.path.basename(c["dir"]) == want
                ]
                if not hit:
                    raise GateError(
                        "基线声明的作用域 crate 不存在：%s ⇒ 请重记基线" % want
                    )
                picked.extend(hit)
            crates = picked
        elif not args.update_baseline:
            raise GateError(
                "基线未声明作用域（缺 `# scope:` 行）⇒ 门无法判定："
                "请用 --crate <name> --update-baseline 重记基线。"
            )

    if not crates:
        raise GateError("作用域为空 ⇒ 门无法判定（不当成「零新增 ⇒ 绿」）")

    sites = []
    unfinished = []
    for crate in crates:
        got, finished = collect_crate(
            root, crate, runner=runner, all_targets=args.all_targets
        )
        sites.extend(got)
        if not finished:
            unfinished.append(crate["pkg"])

    # ── 采集可信性：cargo 必须把 crate 编译完（build-finished 证明）──
    #   缺证明 = cargo 没输出/半路失败 ⇒ 采集结果不可信 ⇒ 退出码 2，
    #   绝不把它当「零新增 ⇒ 绿」（那是报绿而实际没判定）。
    if unfinished:
        raise GateError(
            "采集不完整（cargo 未给出 build-finished 证明）：%s ⇒ 视为未采集，不判绿。"
            % ", ".join(unfinished)
        )

    if args.update_baseline:
        # ── 棘轮只向下（**强制**，不只是口号）─────────────────────────
        #   「存量可以少（修掉了），不能多（新 lint 不许藏进基线）」。
        #   旧作用域内的 crate 若出现基线里没有的 lint ⇒ 拒绝写入。
        #   作用域新扩进来的 crate 允许一次性把存量记为基线（入棘轮的起点），
        #   但会打印一行让人看见（不留暗账）。
        old_sites = []
        old_scope = set()
        if os.path.isfile(baseline):
            old_sites = load_baseline(baseline)
            old_scope = set(baseline_scope(baseline) or [])
        by_crate = defaultdict(list)
        for s in sites:
            by_crate[s["crate"]].append(s)
        for pkg in sorted(by_crate):
            if pkg not in old_scope:
                print(
                    "NOTE: crate=%s 首次进入棘轮 ⇒ 存量 %d 条记为基线。"
                    % (pkg, len(by_crate[pkg]))
                )
                continue
            old_for_crate = [s for s in old_sites if s["crate"] == pkg]
            added, _, _ = compare(old_for_crate, by_crate[pkg])
            if added:
                raise GateError(
                    "棘轮只能向下：crate=%s 出现 %d 条不在旧基线里的 lint ⇒ 拒绝写基线。\n"
                    "  先修掉它们，或确认是存量后手工并入基线。\n"
                    "  例：%s"
                    % (
                        pkg,
                        len(added),
                        "; ".join(
                            "%s:%d %s" % (n["file"], n["line"], n["lint"])
                            for n in added[:5]
                        ),
                    )
                )
        # 更新模式：零 lint 是**合法**状态（仓内已净身）⇒ 写空基线。
        write_baseline(
            baseline,
            sites,
            clippy_version(),
            scope=[c["pkg"] for c in crates],
        )
        print("baseline written: %d 位点 -> %s" % (len(sites), baseline))
        print("NOTE: 棘轮只向下 —— 新增 lint 会被 --strict 拦下；本命令把当前全量记为存量。")
        return EXIT_OK

    base_sites = load_baseline(baseline)

    # ── 基线也要按本次范围收窄 ──
    #   只 lint 了一个 crate，却拿全仓基线来比 ⇒ 别的 crate 的位点全被判成
    #   「已修」（假 FIXED），本次 crate 的新位点也会被别的 crate 的噪声淹没。
    #   ⇒ 只比本次采集范围内的 crate。
    in_scope = set(c["pkg"] for c in crates)
    base_sites = [s for s in base_sites if s["crate"] in in_scope]

    # 采集为空 ⇒ 未采集 ⇒ 退出码 2（不当成「零新增 ⇒ 绿」）。
    #   基线里有位点而本次一个都没采到 ⇒ 更可能是采集坏了
    #   （不是「全清完了」）⇒ 宁可报未采集，也不放行。
    #   基线本身也是空 ⇒ 两侧皆空，无 lint 可判 ⇒ 绿（仓内已净身）。
    if not sites and base_sites:
        raise GateError(
            "采集为空（clippy 无输出 / 无诊断）而基线有 %d 条 ⇒ 视为未采集，不判绿。"
            "请确认工具链与 crate 是否可编译。" % len(base_sites)
        )
    if not sites:
        print("采集为空且基线为空 ⇒ 两侧皆无 lint ⇒ 绿。")
        print("SUMMARY rc=%d crates=%d new=0 fixed=0" % (EXIT_OK, len(crates)))
        return EXIT_OK

    new, fixed, moved = compare(base_sites, sites)
    return report(new, fixed, moved, len(crates), args.strict)


# ── 自证：合成夹具（不跑 cargo、不写仓库）──────────────────────────────
def _fake_text(lint):
    """夹具位点的源码文本（两侧共用 ⇒ 锚点一致）。"""
    return "let x = fake_%s;" % lint.replace(":", "_")


def _fake_json(rows, manifest_path, finished=True, artifact=True, success=True):
    """造假的 clippy json 输出（自证用，绝不真跑 cargo）。

    ``finished`` 控制是否带 ``build-finished`` 记录 —— 真 cargo 跑完必有它，
    它是「这次采集真的跑完了」的证明（缺它 ⇒ 采集不可信 ⇒ 退出码 2）。
    ``artifact`` 控制是否带 ``compiler-artifact`` 记录 —— 真 cargo 每次至少吐
    一个（实测单 crate 共 39 个对象）⇒ 不带它即「输出格式漂移」的合成夹具。
    ``success`` 控制 build-finished 自报的成功与否（false ⇒ cargo 没编完）。
    """
    lines = []
    for fname, line, lint in rows:
        msg = {
            "reason": "compiler-message",
            "manifest_path": manifest_path,
            "message": {
                "code": {"code": lint},
                "level": "warning",
                "message": "fake",
                "spans": [
                    {
                        "file_name": fname,
                        "line_start": line,
                        "column_start": 1,
                        "is_primary": True,
                        "text": [{"text": _fake_text(lint)}],
                    }
                ],
            },
        }
        lines.append(json.dumps(msg))
    if artifact:
        lines.append(
            json.dumps(
                {
                    "reason": "compiler-artifact",
                    "manifest_path": manifest_path,
                    "target": {"kind": ["lib"], "name": "fake"},
                    "fresh": True,
                }
            )
        )
    if finished:
        lines.append(json.dumps({"reason": "build-finished", "success": success}))
    return "\n".join(lines) + "\n"


def _sites_of(rows, pkg, manifest_path):
    """夹具行 ⇒ 位点清单（锚点算法与 parse 侧一致）。"""
    sites = []
    for fname, line, lint in rows:
        norm = re.sub(r"\s+", " ", _fake_text(lint)).strip()
        sites.append(
            {
                "crate": pkg,
                "file": fname,
                "line": line,
                "lint": lint,
                "anchor": hashlib.sha1(norm.encode("utf-8")).hexdigest()[:16],
            }
        )
    return sites


def selftest():
    print("=== clippy baseline gate SELFTEST ===")
    ok = True
    tmp = tempfile.mkdtemp(prefix="nt-clippy-selftest-")
    try:
        root = tmp
        pkg = "fake_crate"
        manifest = os.path.join(root, "fake_crate", "Cargo.toml")
        os.makedirs(os.path.join(root, "plugins", "scripts"), exist_ok=True)
        os.makedirs(os.path.join(root, "fake_crate", "src"), exist_ok=True)
        with open(os.path.join(root, "Cargo.toml"), "w", encoding="utf-8") as fh:
            fh.write('[workspace]\nmembers = ["fake_crate"]\nresolver = "2"\n')
        with open(manifest, "w", encoding="utf-8") as fh:
            fh.write('[package]\nname = "%s"\nversion = "0.0.0"\n' % pkg)
        with open(
            os.path.join(root, "fake_crate", "src", "lib.rs"), "w", encoding="utf-8"
        ) as fh:
            fh.write("pub fn f() {}\n")
        baseline = os.path.join(root, "plugins", "scripts", "clippy-baseline.txt")

        two = [
            ("fake_crate/src/a.rs", 10, "clippy::len_zero"),
            ("fake_crate/src/b.rs", 20, "clippy::needless_borrow"),
        ]
        three = two + [("fake_crate/src/c.rs", 30, "clippy::redundant_clone")]
        one = [two[0]]

        def runner_for(rows, finished=True, artifact=True, success=True):
            """假 runner：返回预设 json 文本（绝不调 cargo）。"""

            def runner(cmd, cwd, env):
                return (
                    0,
                    _fake_json(
                        rows,
                        manifest,
                        finished=finished,
                        artifact=artifact,
                        success=success,
                    ),
                    "",
                )

            return runner

        def run(rows=None, finished=True, artifact=True, success=True, **kw):
            args = argparse.Namespace(
                root=root,
                baseline=baseline,
                crate=None,
                strict=False,
                update_baseline=False,
                list=False,
                selftest=False,
                all_targets=False,
            )
            for k, v in kw.items():
                setattr(args, k, v)
            use = runner_for(
                rows if rows is not None else [],
                finished=finished,
                artifact=artifact,
                success=success,
            )
            try:
                return gate(args, runner=use)
            except GateError:
                # 采集/基线不可用 ⇒ 门判「无法判定」（退出码 2），不是绿也不是红。
                return EXIT_ERROR

        # ① 一致 ⇒ 绿（零新增）
        write_baseline(baseline, _sites_of(two, pkg, manifest), "")
        rc = run(two)
        if rc == EXIT_OK:
            print("  ok(1): 基线与实测一致 ⇒ 绿（rc=0）")
        else:
            print("  FAIL(1): 一致却判红（rc=%d）" % rc)
            ok = False

        # ② 实测多一条 ⇒ 红（--strict 退出码 1）
        rc = run(three, strict=True)
        if rc == EXIT_NEW:
            print("  ok(2): 实测多一条 ⇒ 红（rc=1）")
        else:
            print("  FAIL(2): 多一条未判红（rc=%d）" % rc)
            ok = False

        # ③ 实测少一条 ⇒ 绿（已修，不判红）
        rc = run(one, strict=True)
        if rc == EXIT_OK:
            print("  ok(3): 实测少一条 ⇒ 绿（已修，rc=0）")
        else:
            print("  FAIL(3): 少一条却判红（rc=%d）" % rc)
            ok = False

        # ④ 行号漂移（同锚点、换行号）⇒ 只报 MOVED，不报新增
        shifted = [
            ("fake_crate/src/a.rs", 99, "clippy::len_zero"),
            ("fake_crate/src/b.rs", 20, "clippy::needless_borrow"),
        ]
        rc = run(shifted, strict=True)
        if rc == EXIT_OK:
            print("  ok(4): 行号漂移 ⇒ 不判新增（rc=0）")
        else:
            print("  FAIL(4): 行号漂移被当成新增（rc=%d）" % rc)
            ok = False

        # ⑤ 基线不存在 ⇒ 退出码 2（不是「全是新增」）
        missing = os.path.join(root, "plugins", "scripts", "no-such-baseline.txt")
        rc = run(two, baseline=missing, strict=True)
        if rc == EXIT_ERROR:
            print("  ok(5): 基线不存在 ⇒ 退出码 2（明确提示，不当判红）")
        else:
            print("  FAIL(5): 基线不存在却未退 2（rc=%d）" % rc)
            ok = False

        # ⑥ 采集为空 ⇒ 退出码 2（不当「零新增 ⇒ 绿」）
        write_baseline(baseline, _sites_of(two, pkg, manifest), "")
        rc = run([], strict=True)
        if rc == EXIT_ERROR:
            print("  ok(6): 采集为空 ⇒ 退出码 2（不当绿）")
        else:
            print("  FAIL(6): 采集为空却判绿（rc=%d）" % rc)
            ok = False

        # ⑦ 采集**没跑完**（无 build-finished 证明）⇒ 退出码 2
        #    （这是「采集失败被当成绿」的主要形态 ⇒ 必须单独钉住）
        write_baseline(baseline, _sites_of(two, pkg, manifest), "")
        rc = run(two, finished=False, strict=True)
        if rc == EXIT_ERROR:
            print("  ok(7): 采集未跑完（无 build-finished 证明）⇒ 退出码 2")
        else:
            print("  FAIL(7): 采集未跑完却判绿（rc=%d）" % rc)
            ok = False

        # ⑧ 两侧皆空（基线空 + 采集空）⇒ 绿（仓内已净身，不是采集失败）
        #    但基线必须**带作用域**（scope=[pkg]）⇒ 才说明「真的检查过这个 crate」
        #    ⇒ 否则空作用域 = 门根本没判定 ⇒ 必须退 2（见 ⑪）。
        empty_base = os.path.join(root, "plugins", "scripts", "empty-baseline.txt")
        write_baseline(empty_base, [], "", scope=[pkg])
        rc = run([], baseline=empty_base, strict=True)
        if rc == EXIT_OK:
            print("  ok(8): 两侧皆空 ⇒ 绿（rc=0，仓内已净身）")
        else:
            print("  FAIL(8): 两侧皆空却未判绿（rc=%d）" % rc)
            ok = False

        # ⑨ 输出格式：每条 NEW 一行 `NEW <crate>\t<file>:<line>\t<lint名>`；
        #    末尾 `SUMMARY rc=<码> crates=<数> new=<数> fixed=<数>`。
        write_baseline(baseline, _sites_of(two, pkg, manifest), "")
        args = argparse.Namespace(
            root=root,
            baseline=baseline,
            crate=None,
            strict=True,
            update_baseline=False,
            list=False,
            selftest=False,
            all_targets=False,
        )
        buf = io.StringIO()
        stdout = sys.stdout
        sys.stdout = buf
        try:
            gate(args, runner=runner_for(three))
        finally:
            sys.stdout = stdout
        text = buf.getvalue()
        want_new = "NEW fake_crate\tfake_crate/src/c.rs:30\tclippy::redundant_clone"
        want_sum = "SUMMARY rc=1 crates=1 new=1 fixed=0"
        if want_new in text and want_sum in text:
            print("  ok(9): 输出格式符合（NEW 行 + SUMMARY 行）")
        else:
            print("  FAIL(9): 输出格式不符（期望 %r 与 %r）" % (want_new, want_sum))
            print(text)
            ok = False

        # ⑩ 基线缺失 ⇒ **不跑 cargo**（否则首次运行白编一小时仓）
        #     用一个「会记账的假 runner」验证：跑过一次 ⇒ 判据就失败。
        calls = []

        def counting_runner(cmd, cwd, env):
            calls.append(cmd)
            return 0, _fake_json(two, manifest), ""

        # ⑪ 基线**无作用域声明** ⇒ 门无法判定 ⇒ 退出码 2
        #     （防空基线 ⇒ 作用域退化成空 ⇒ 门永绿 ⇒ 结构上不可能失败）
        noscope = os.path.join(root, "plugins", "scripts", "noscope-baseline.txt")
        with open(noscope, "w", encoding="utf-8") as fh:
            fh.write("# 手工基线（故意不写 `# scope:` 行）\n")
        rc = run(two, baseline=noscope, strict=True)
        if rc == EXIT_ERROR:
            print("  ok(11): 基线无作用域声明 ⇒ 退出码 2（不永绿）")
        else:
            print("  FAIL(11): 基线无作用域却未退 2（rc=%d）" % rc)
            ok = False

        # ⑫ 基线**有作用域但 0 条存量** + 实测新增 1 条 ⇒ 仍判红（rc=1）
        #     （证明「存量清零」后棘轮依然活着 ⇒ 不是空转绿）
        zero_base = os.path.join(root, "plugins", "scripts", "zero-baseline.txt")
        write_baseline(zero_base, [], "", scope=[pkg])
        rc = run(one, baseline=zero_base, strict=True)
        if rc == EXIT_NEW:
            print("  ok(12): 空存量基线 + 新增 1 条 ⇒ 仍判红（rc=1，棘轮活着）")
        else:
            print("  FAIL(12): 空存量基线未判红（rc=%d）" % rc)
            ok = False

        # ⑬ 采集解析：**JSONL**（一行一个 JSON 对象）必须被正确解析
        #     回归钉：本仓上一版纯 bash 采集器用 json.load(stdin) 解析
        #     cargo 的 JSONL ⇒ 实测必然 JSONDecodeError ⇒ 被 except 吞掉
        #     ⇒ 每次采到 0 条 ⇒ 基线恒空 ⇒ 门恒绿（结构上不可能失败）。
        #     ⇒ 这里断言「多行 JSONL 能解析出 N 条位点」。
        jsonl = _fake_json(two, manifest)
        parsed, fin = parse_clippy_json(jsonl, root, _path_key(manifest))
        if len(parsed) == 2 and fin:
            print("  ok(13): JSONL 逐行解析 ⇒ 采到 2 条位点（不是 0 条）")
        else:
            print(
                "  FAIL(13): JSONL 解析得 %d 条（期望 2）、finished=%s（期望 True）"
                % (len(parsed), fin)
            )
            ok = False

        # ⑭ 格式漂移：JSON 流里只剩 build-finished 一个对象 ⇒ 判未采集（rc=2）
        #     夹具必须用**空基线**：没有漂移判据时 sites=0 ＋ 基线也空 ⇒ 会走
        #     「两侧皆空 ⇒ 绿」⇒ 只有用空基线才能区分「靠漂移判据判红」
        #     与「靠基线非空判红」（后者与漂移判据无关 ⇒ 用例不具区分力）。
        rc = run(
            [],
            finished=True,
            artifact=False,
            baseline=zero_base,
            strict=True,
        )
        if rc == EXIT_ERROR:
            print("  ok(14): JSON 流只剩 build-finished ⇒ 判未采集（rc=2，不假绿）")
        else:
            print("  FAIL(14): 格式漂移未退 2（rc=%d）" % rc)
            ok = False

        # ⑮ build-finished 自报 success=false ⇒ cargo 没编完 ⇒ 判未采集（rc=2）
        rc = run(two, finished=True, success=False, strict=True)
        if rc == EXIT_ERROR:
            print("  ok(15): build-finished success=false ⇒ 判未采集（rc=2）")
        else:
            print("  FAIL(15): success=false 未退 2（rc=%d）" % rc)
            ok = False

        # ⑯ 棘轮只向下（强制）：旧基线 1 条 ⇒ 本次采集 3 条（多 2 条）⇒ 拒绝写基线
        write_baseline(baseline, _sites_of(one, pkg, manifest), "", scope=[pkg])
        with open(baseline, encoding="utf-8") as fh:
            before = fh.read()
        rc = run(three, update_baseline=True)
        with open(baseline, encoding="utf-8") as fh:
            after = fh.read()
        if rc == EXIT_ERROR and before == after:
            print("  ok(16): --update-baseline 遇新 lint ⇒ 拒绝（rc=2）且基线未被改写")
        else:
            print(
                "  FAIL(16): 棘轮向上未被拦（rc=%d，基线是否被改写=%s）"
                % (rc, "是" if before != after else "否")
            )
            ok = False

        # ⑰ 棘轮合法方向：旧基线 2 条 ⇒ 本次采集 1 条（修掉了 1 条）⇒ 允许写
        write_baseline(baseline, _sites_of(two, pkg, manifest), "", scope=[pkg])
        rc = run(one, update_baseline=True)
        now = load_baseline(baseline)
        if rc == EXIT_OK and len(now) == 1:
            print("  ok(17): --update-baseline 只减不增 ⇒ 允许（rc=0，基线 2→1）")
        else:
            print("  FAIL(17): 棘轮向下被误拦（rc=%d，基线条数=%d）" % (rc, len(now)))
            ok = False

        missing2 = os.path.join(root, "plugins", "scripts", "no-baseline-2.txt")
        args = argparse.Namespace(
            root=root,
            baseline=missing2,
            crate=None,
            strict=True,
            update_baseline=False,
            list=False,
            selftest=False,
            all_targets=False,
        )
        rc = EXIT_OK
        try:
            gate(args, runner=counting_runner)
        except GateError:
            rc = EXIT_ERROR
        if rc == EXIT_ERROR and not calls:
            print("  ok(10): 基线缺失 ⇒ 退出码 2 且**未跑 cargo**（不白编一小时）")
        else:
            print(
                "  FAIL(10): 基线缺失 rc=%d、cargo 调用次数=%d（应为 2 与 0）"
                % (rc, len(calls))
            )
            ok = False
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    if ok:
        print("SELFTEST: ALL PASS（门可失败：死/活两态都判对）")
        return EXIT_OK
    print("SELFTEST: FAILED")
    return EXIT_NEW


def main(argv=None):
    ap = argparse.ArgumentParser(
        prog="nt_clippy_baseline.py",
        description="clippy 逐 crate 清单式棘轮门（存量豁免，只拦新增）",
    )
    ap.add_argument("--strict", action="store_true", help="有新增 lint ⇒ 退出码 1")
    ap.add_argument("--update-baseline", action="store_true", help="把当前采集结果写回基线")
    ap.add_argument("--list", action="store_true", help="打印基线分布")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证")
    ap.add_argument(
        "--crate",
        action="append",
        help="只处理这几个 crate（可重复给；省略＝全部 workspace 成员）",
    )
    ap.add_argument("--root", help="扫描/采集根（默认仓库根）")
    ap.add_argument("--baseline", help="基线路径覆盖")
    ap.add_argument(
        "--all-targets",
        action="store_true",
        help="采集范围扩到 bin/test/bench/example（默认只 --lib）",
    )
    args = ap.parse_args(argv)

    try:
        if args.selftest:
            return selftest()
        return gate(args)
    except GateError as exc:
        print("clippy baseline gate: %s" % exc, file=sys.stderr)
        return EXIT_ERROR
    except KeyboardInterrupt:
        print("clippy baseline gate: 中断", file=sys.stderr)
        return EXIT_ERROR


if __name__ == "__main__":
    sys.exit(main())
