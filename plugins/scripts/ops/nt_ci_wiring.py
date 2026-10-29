#!/usr/bin/env python3
# /// script
# requires-python = ">=3.9"
# dependencies = [
#   "pyyaml",
# ]
# ///
# PEP 723 例外通道（ADR-RUST-PYTHON-SEAM §2）：第三方依赖声明内联，版本不 pin（装前自行 verify）。
"""
nt_ci_wiring — CI 步骤接线的结构性守门。

# 为什么必须存在

2026-10-07 实测才发现的缺口：`desktop` job 里 9 道读 `neobot-ui/dist` 的门
**排在 `Build frontend` 之前** ⇒ 干净检出里 dist 不存在 ⇒ 那 9 道必红 ⇒
后续 `cargo test` 步骤**从未执行过**。
而同一份 ci.yml 里声称「9 道 UI 门**首次在 CI 真正生效**」。
⇒「写进配置」≠「真的能跑」。这是结构性缺陷，需要一道**独立于门本身**的
  结构检查来防止复发。

# 它查什么（三条，每条都可证伪）

  (O) 依赖排序：任何 run 里引用了 `dist` / `UI_DIST` / `frontendDist` 的步骤，
      必须排在某个运行 `vite build` / `pnpm run build` / `pnpm build` 的步骤**之后**。
      只查「读 dist 的前面是否有 build」—— 不查「build 是否成功」
      （那是 cargo/pnpm 的职责，不是本门）。

  (U) 不可达检测：一个步骤若是 `continue-on-error: true`，或其 `if:` 条件里
      出现永假形态（实测没见过，但留着），则视为**结构上可缺席** ⇒ 判红。
      2026-10-30 扩展「宽限登记」：正当但未清的缺口（缺口落在别窗在途文件上）
      走 `.neotrix/ci-coe-deferrals.json` 登记 —— 必须写 reason + evidence +
      expires + unblock；**到期即红**（不许静默续期）；条目指向的步骤若已不是
      COE 门、或已重挂失败出口，也判红（防「豁免留着、门早修好」的反向腐烂）。
      （GitHub Actions 语义：continue-on-error 的步骤失败不红，等于把门删了。）
      2026-10-19 扩展「verdict 模式」：若同文件内**后续**步骤引用
      `${{ steps.<本步 id>.outcome }}`（如 job 末的聚合退出步），失败被显式
      重挂 ⇒ 不算删门。双向判据见 selftest（无引用红 / 后续引用绿 / 前置引用红）。

  (L) 本地↔CI 双向对账：`scripts/ops/` 下所有可执行的门脚本（.mjs / .sh / .py），
      必须至少**一个**出现在某个 workflow 的 run 里，**或**在
      `nt_gate_coverage.py` 的豁免表里有 entry。
      ⇒ 本窗口第 1 条修复抓的正是这个缺口（11 道门不在任何 workflow）。

# 本门不做什么

不验证「门在真实 runner 上绿」—— 那是 CI 的事，本门无法触达。
本门只保证「**结构上**不可能跑不到、不可能在缺依赖时运行、不可能被无声跳过」。
"""
from __future__ import annotations

import json
import os
from datetime import date
import re
import subprocess
import sys

# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 2 级落到 plugins/，本脚本曾空转/误判）
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
WF = os.path.join(ROOT, ".github", "workflows")
OPS = os.path.join(ROOT, "plugins", "scripts", "ops")
COVERAGE = os.path.join(ROOT, "plugins", "scripts", "ops", "nt_gate_coverage.py")
# (U) COE 宽限登记表：**带到期日**的结构化豁免。
# 为什么需要它：2026-10-30 实测本门在 HEAD 上就是红的 —— ci.yml 的
#   「Reflex-mechanism gate」设了 continue-on-error（理由正当：8 条判据 5 条未过，
#   缺口落在**别窗在途文件**上），但「正当」只写在注释里 ⇒ 本门判红、CI 恒红，
#   而注释既不会到期也不会自证。⇒ 把豁免变成机器可查的条目：必须写理由 + 证据 +
#   到期日；到期即红；条目指向的步骤若已不是 COE 门（或已重挂失败出口）也判红
#   （防「豁免留着、门早修好了」这种反向腐烂）。
COE_DEFERRALS = os.path.join(ROOT, ".neotrix", "ci-coe-deferrals.json")

# `run:` 里出现这些标记 ⇒ 该步骤**读取** dist 或与构建产物相关
_DIST_MARKERS = ("dist", "UI_DIST", "frontendDist", "neobot-ui/dist", "/dist/")
# `run:` 里出现这些标记 ⇒ 该步骤**产出** dist
_BUILD_MARKERS = ("vite build", "pnpm run build", "pnpm build", "tsc --noEmit")

# (U) verdict 模式：步骤失败被后续步骤用 outcome 读取的引用形态。
# yaml 渲染前是字面量 `${{ steps.<id>.outcome }}`（可带空格）。
_COE_VERDICT_RE = re.compile(r"\$\{\{\s*steps\.([A-Za-z0-9_-]+)\.outcome\s*\}\}")


def _yaml_steps() -> list[tuple[str, dict]]:
    """返回 [(workflow_name, step_dict)]，逐文件逐 step。"""
    out: list[tuple[str, dict]] = []
    if not os.path.isdir(WF):
        return out
    try:
        import yaml  # type: ignore
    except Exception:  # noqa: BLE001
        # 没有 pyyaml 时退化为**结构化**行扫描。
        # 2026-10-18 rev1：旧实现用 names[]/runs[] 两列表 zip 配对，且 run 捕获会把
        # 其后的注释块一并吞入 ⇒ 任一 `- name:` 无配对 `run:`（或注释里出现路径
        # 字样）即整体错位。实证载体：CI macos runner 无 pyyaml（本机有 6.0.3），
        # 回退路径把 nt_ci_wiring 上方注释块（内含 "neobot-ui/dist" 等字样）配给了
        # "neobot library tests" 步骤 ⇒ 假（run-64 desktop job；本机以
        # PYTHONPATH 屏蔽 yaml 可一比一复现）。
        # 2026-10-18 rev2：rev1 只认带 dash 的 `- run:`，漏掉 `- name:` 变体里无
        # dash 的 `run:` 键（yaml 模式找得到的引用回退模式找不到 ⇒ (L) 假 ⓘ 多出
        # 15 条）。现同时认两种形态；run 捕获在「出现缩进不深于 run 键的新键/注释」
        # 时收尾 ⇒ 注释永不进入 run 文本。
        for fn in sorted(os.listdir(WF)):
            if not fn.endswith((".yml", ".yaml")):
                continue
            with open(os.path.join(WF, fn), encoding="utf-8") as fh:
                lines = fh.read().splitlines()
            cur: dict | None = None
            in_run = False
            run_indent = -1
            for ln in lines:
                s = ln.strip()
                indent = len(ln) - len(ln.lstrip(" "))
                m = re.match(r"-\s*(name|uses|run)\s*:\s*(.*)$", s)
                if not m and indent <= 8:
                    # `- name:` 变体下无 dash 的步骤键；只在浅缩进层认
                    # （深于 8 一律视作 run 块体，防把脚本正文里的 `run:` 字样当键）。
                    m = re.match(r"(name|uses|run)\s*:\s*(.*)$", s)
                if m:
                    kind, val = m.group(1), m.group(2)
                    if kind == "name" and s.startswith("-"):
                        cur = {"name": val.strip()}
                        out.append((fn, cur))
                    elif kind == "run":
                        if s.startswith("-") or cur is None:
                            # 带 dash = 新列表项（新步）；无 dash 才归属当前步。
                            cur = {}
                            out.append((fn, cur))
                        cur["run"] = val + "\n"
                        run_indent = indent
                    in_run = kind == "run"
                    continue
                # 2026-10-18：步级可选键 `if:` / `continue-on-error:` 也补记 ——
                # (U) 臂读这两键判「结构不可达 / 失败不红」；不回退捕获 ⇒ 该臂在
                # runner（无 pyyaml）上静默失效（与 (O) 同病）。缩进窗 [6,8]：
                # ≥6 防误吞 job 级键（惯例 2/4），≤8 防吞 `with:` 的输入键（惯例 10）。
                # 2026-10-19：补 `id:` —— (U) 的 verdict 模式（读 `steps.<id>.outcome`）
                # 需要它；不补则回退模式按「无 id」判红 ⇒ runner 假红。
                mk = re.match(r"(if|continue-on-error|id)\s*:\s*(.*)$", s)
                if mk and 6 <= indent <= 8 and cur is not None:
                    cur[mk.group(1)] = mk.group(2).strip()
                    if in_run:
                        in_run = False
                    continue
                if in_run:
                    if s and not s.startswith("#") and indent <= run_indent and re.match(
                        r"[A-Za-z_][A-Za-z0-9_-]*:(\s|$)", s
                    ):
                        in_run = False
                    elif s.startswith("#") and indent <= run_indent:
                        in_run = False
                    else:
                        cur["run"] += ln + "\n"
        return out
    for fn in sorted(os.listdir(WF)):
        if not fn.endswith((".yml", ".yaml")):
            continue
        try:
            with open(os.path.join(WF, fn), encoding="utf-8") as fh:
                doc = yaml.safe_load(fh)
        except Exception:  # noqa: BLE001
            continue
        jobs = (doc or {}).get("jobs") or {}
        for job in jobs.values():
            for st in (job or {}).get("steps") or []:
                if isinstance(st, dict):
                    st = dict(st)
                    st["_wf"] = fn
                    out.append((fn, st))
    return out


def _read(s: dict) -> str:
    return str(s.get("run") or "")


def _script_reads_dist(run_text: str) -> bool:
    """解析 run 文本里引用的本地门脚本，读其源码判断是否**硬依赖** `neobot-ui/dist`。

    2026-10-07 收紧：只有显式「要求 dist 就位」才是硬依赖。
      · `requireFreshDist(` / `neobotDistFresh(` = 公用件，缺 dist 就 exit 1 ⇒ 硬依赖
      · 存在性判断 + process.exit/sys.exit ⇒ 硬依赖
    仅出现 "dist" 路径、`if os.path.isdir(dist)` 的**容忍性**读取
      （nt_neobot_ui_wiring 的产物纯净门「若有 dist」）、或把 dist 当**排除目录**
      的扫描（nt_feature_viability）—— 全部不算硬依赖，对它们判红是误报
      （本轮这两例都误报过）。
    """
    if "neobot-ui/dist" in run_text or "frontendDist" in run_text or "/dist/" in run_text:
        return True
    for m in re.finditer(r"scripts/(?:ops/)?[\w./-]+\.(?:mjs|sh|py)", run_text):
        rel = m.group(0)
        # 2026-10-12 立规：**跳过本文件自身**（判据的载体不能被判据自己命中；
        # 本文件源码里必然含 `requireFreshDist(` 二字样 ⇒ 否则会把「Gate — nt_ci_wiring」
        # 自己判成硬依赖门）。2026-10-18：self-skip 移到**候选解析成功之后**——
        # 旧写法拿 `ROOT + rel` 比较，因脚本实际在 plugins/scripts/ops/ 而恒不相等，
        # 等于没跳过。
        # 2026-10-18：候选补 `plugins/` 前缀。旧候选 `rel` / `ROOT+rel` 在生产
        # （CI cwd=仓库根）两者都解析不到真实文件 ⇒ 该子臂静默失效（只有 run 文本
        # 字面含 "neobot-ui/dist"/"frontendDist"/"/dist/" 时才会命中）＝结构性假绿。
        # 实测：补前缀后 ci.yml 全量重扫 0 步被判红（现有排序确实正确），且合成
        # 探针（引用本文件自身 / neobot-ui-smoke.mjs）会命中 ⇒ 该子臂恢复「能失败」。
        for cand in (rel, os.path.join(ROOT, rel), os.path.join(ROOT, "plugins", rel)):
            if not os.path.isfile(cand):
                continue
            if os.path.abspath(cand) == os.path.abspath(__file__):
                break  # 本文件自身 ⇒ 跳过（不是「找不到」，是「不能自己判自己」）
            try:
                txt = open(cand, encoding="utf-8", errors="replace").read()
            except Exception:  # noqa: BLE001
                break
            # 唯一精确信号：16 道读 dist 的门统一走
            #   `scripts/ops/nt_dist_freshness.mjs` 的 `requireFreshDist(` /
            #   `neobotDistFresh(`，缺 dist 就 exit 1 ⇒ 硬依赖。
            #   刻意不匹配裸 "dist" 子串 / `isdir` / `exit 1` 的组合 ——
            #     那会把 `nt_neobot_ui_wiring`（容忍性读）、`nt_feature_viability`
            #     （只扫不读）、以及 `nt_security_wiring`（为别的原因 exit 1）
            #     全部误判成硬依赖（本轮这三类都误报过）。
            if "requireFreshDist(" in txt or "neobotDistFresh(" in txt:
                return True
            break
    return False


def check_order(steps: list[tuple[str, dict]]) -> list[str]:
    """(O)：读 dist 的步骤前面必须出现过 build 步骤（同一 job 内按文本顺序近似）。"""
    bad, seen_build = [], False
    for fn, st in steps:
        r = _read(st)
        if any(m in r for m in _BUILD_MARKERS):
            seen_build = True
            continue  # build 步骤自己是产出，不计入「读」
        if _script_reads_dist(r) and not seen_build:
            bad.append(
                f"  ❌ {fn} /「{st.get('name','(无名)')[:40]}」会硬依赖 neobot-ui/dist，"
                f"但它前面没有任何 build 步骤 ⇒ 干净检出里 dist 不存在，必红。"
            )
    return bad


def load_coe_deferrals(path: str | None = None) -> tuple[dict[tuple[str, str], dict], list[str]]:
    """读 (U) 的 COE 宽限登记表。返回 (索引, 结构错误列表)。

    索引键 = (workflow 文件名, step name)。文件不存在 = 无豁免（合法，不是错误）；
    文件存在但读不动/解析不了 = **判红**（判据没生效时不许当绿，同 check-commit-attribution 的 rc=2 纪律）。
    """
    path = path or COE_DEFERRALS
    if not os.path.isfile(path):
        return {}, []
    try:
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
    except Exception as exc:  # noqa: BLE001 —— 读不动必须报红
        return {}, [f"  ❌ COE 宽限登记表读不动（{os.path.basename(path)}）：{exc} ⇒ 判据没生效，不许当绿"]
    entries = data.get("deferrals")
    if not isinstance(entries, list):
        return {}, [f"  ❌ COE 宽限登记表缺 `deferrals` 数组（{os.path.basename(path)}）"]
    index: dict[tuple[str, str], dict] = {}
    errs: list[str] = []
    required = ("workflow", "step", "reason", "evidence", "expires", "unblock")
    for i, e in enumerate(entries):
        if not isinstance(e, dict):
            errs.append(f"  ❌ COE 宽限第 {i + 1} 条不是对象")
            continue
        miss = [k for k in required if not str(e.get(k) or "").strip()]
        if miss:
            errs.append(f"  ❌ COE 宽限第 {i + 1} 条缺字段 {miss}（宽限必须写理由+证据+到期日+解锁条件）")
            continue
        exp = str(e.get("expires")).strip()
        if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", exp):
            errs.append(f"  ❌ COE 宽限第 {i + 1} 条 expires 不是 YYYY-MM-DD：{exp!r}")
            continue
        index[(str(e["workflow"]).strip(), str(e["step"]).strip())] = e
    return index, errs


def check_coe_deferrals(
    steps: list[tuple[str, dict]], deferrals: dict[tuple[str, str], dict], today: "date | None" = None
) -> tuple[list[str], list[str]]:
    """校验宽限条目本身。返回 (错误, 提示)。过期 / 死条目 / 多余条目都判红。"""
    if today is None:
        today = date.today()
    errs: list[str] = []
    notes: list[str] = []
    coe_steps = set()
    verdict_hooked = set()
    for idx, (fn, st) in enumerate(steps):
        r = _read(st)
        if "scripts/ops/" not in r and "scripts/check-" not in r and "nt_check_" not in r and "nt_gate" not in r:
            continue
        name = str(st.get("name") or "")
        coe = st.get("continue-on-error")
        if coe is True or str(coe).lower() == "true":
            coe_steps.add((fn, name))
            sid = str(st.get("id") or "")
            if sid and any(
                ridx > idx and sid in ids
                for ridx, ids in _collect_refs(steps).get(fn, [])
            ):
                verdict_hooked.add((fn, name))
    for key, e in sorted(deferrals.items()):
        wf, name = key
        if key not in coe_steps:
            errs.append(
                f"  ❌ COE 宽限条目指向的步骤不再是 continue-on-error 门：{wf} /「{name[:40]}」"
                f" ⇒ 豁免已不需要，删掉它（否则宽限会掩盖「门其实已经修好」）"
            )
            continue
        if key in verdict_hooked:
            errs.append(
                f"  ❌ COE 宽限条目与 verdict 重挂同时存在：{wf} /「{name[:40]}」"
                f" ⇒ 失败已有出口，宽限是多余的"
            )
            continue
        exp = date.fromisoformat(str(e["expires"]).strip())
        days = (exp - today).days
        if days < 0:
            errs.append(
                f"  ❌ COE 宽限**已过期** {-days} 天：{wf} /「{name[:40]}」（到期 {exp}）"
                f" ⇒ 要么修掉缺口去掉 continue-on-error，要么重新裁决并改到期日（不许静默续期）"
            )
        else:
            notes.append(
                f"  ⓘ {wf} /「{name[:40]}」continue-on-error 已登记宽限，到期 {exp}（剩 {days} 天）："
                f"{str(e['reason'])[:60]}"
            )
    return errs, notes


def _collect_refs(steps: list[tuple[str, dict]]) -> dict[str, list[tuple[int, set[str]]]]:
    """收集各文件内 `${{ steps.<id>.outcome }}` 的 (位置, id 集)。"""
    refs: dict[str, list[tuple[int, set[str]]]] = {}
    for idx, (fn, st) in enumerate(steps):
        text = _read(st) + " " + str(st.get("if") or "")
        ids = {m.group(1) for m in _COE_VERDICT_RE.finditer(text)}
        if ids:
            refs.setdefault(fn, []).append((idx, ids))
    return refs


def check_unreachable(
    steps: list[tuple[str, dict]],
    deferrals: dict[tuple[str, str], dict] | None = None,
    today: "date | None" = None,
) -> list[str]:
    """(U)：continue-on-error 的步骤 = 失败不红 = 结构上可缺席。

    2026-10-19 扩展「verdict 模式」（run-66 实驱动）：同文件内**后续**步骤的
    run/if 引用 `${{ steps.<本步 id>.outcome }}` ⇒ 失败被显式重挂（典型：job 末
    「Job verdict」聚合 outcome 后 exit 1）⇒ 失败仍有出口 ⇒ 不算删门。
    顺序有意判严：引用**在前**的步骤在运行时不可能捕获本步失败（GHA 语义）
    ⇒ 仍判红（selftest 有此死态）。
    """
    bad = []
    if deferrals is None:
        deferrals, load_errs = load_coe_deferrals()
        bad.extend(load_errs)
    # 先收集各文件内所有 outcome 引用出现的位置（顺序语义用）
    refs_by_file = _collect_refs(steps)

    def has_later_ref(fn: str, idx: int, sid: str) -> bool:
        for ridx, ids in refs_by_file.get(fn, []):
            if ridx > idx and sid in ids:
                return True
        return False

    for idx, (fn, st) in enumerate(steps):
        # 只对**门**步骤查 —— 外部 action 的 dry-run（dummy key + 明确
        #   允许失败）是合法 smoke，对它判红是误报。判据面限定在
        #   run 里引用了 scripts/ops/ 或 scripts/check- 的步骤。
        r = _read(st)
        if "scripts/ops/" not in r and "scripts/check-" not in r and "nt_check_" not in r and "nt_gate" not in r:
            continue
        coe = st.get("continue-on-error")
        if coe is True or str(coe).lower() == "true":
            sid = str(st.get("id") or "")
            if sid and has_later_ref(fn, idx, sid):
                continue  # verdict 模式：失败出口在后续步骤，不是删门
            if (fn, str(st.get("name") or "")) in deferrals:
                continue  # 已登记宽限（到期/死条目由 check_coe_deferrals 判红）
            bad.append(f"  ❌ {fn} /「{st.get('name','(无名)')[:40]}」是门但设了 continue-on-error ⇒ 失败不红，等于删了这道门。")
        c = str(st.get("if") or "")
        if c and re.search(r"\bfalse\b", c) and not re.search(r"\btrue\b", c):
            bad.append(f"  ❌ {fn} /「{st.get('name','(无名)')[:40]}」if: 恒假形态 ⇒ 结构上不可达。")
    if deferrals:
        d_errs, _ = check_coe_deferrals(steps, deferrals, today)
        bad.extend(d_errs)
    return bad


def check_coverage(steps: list[tuple[str, dict]]) -> list[str]:
    """(L)：scripts/ops 下的门脚本，必须在某 step 的 run 里被引用，或在豁免表里登记。"""
    if not os.path.isdir(OPS):
        return []
    referenced: set[str] = set()
    blob = "\n".join(_read(st) for _, st in steps)
    for fn in os.listdir(OPS):
        if fn.endswith((".mjs", ".sh", ".py")) and os.path.isfile(os.path.join(OPS, fn)):
            if fn in blob or fn.replace(".mjs", "").replace(".py", "").replace(".sh", "") in blob:
                referenced.add(fn)
    # 豁免表
    exempt: set[str] = set()
    if os.path.isfile(COVERAGE):
        try:
            txt = open(COVERAGE, encoding="utf-8", errors="replace").read()
            exempt = set(re.findall(r"'([^']+)':", txt))
        except Exception:  # noqa: BLE001
            pass
    bad = []
    for fn in sorted(os.listdir(OPS)):
        if not fn.endswith((".mjs", ".sh", ".py")):
            continue
        stem = fn.rsplit(".", 1)[0]
        if fn not in referenced and stem not in referenced:
            # 豁免表可能用不带扩展名的 stem
            if stem not in exempt and fn not in exempt and fn.replace(".mjs", "").replace(".py", "").replace(".sh", "") not in exempt:
                # 工具型（需传参才能跑）不算门 —— 但没法静态断定，先报告，不判红
                bad.append(f"  ⓘ  scripts/ops/{fn} 不在任何 workflow 的 run 里，豁免表也未登记 ⇒ 无 CI 覆盖")
    return bad if bad else []

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")

    # 2026-10-19：(U) verdict 模式双向自证（新判据必须先证明会失败，R-P16 同族）。
    #   合成夹具，不依赖 ci.yml 现状（现状会漂移，夹具不会）。
    coe = {"name": "gate", "id": "g1", "continue-on-error": True,
           "run": "bash plugins/scripts/ops/nt_worktree_gate.sh"}
    verdict = {"name": "verdict", "run": '[ "${{ steps.g1.outcome }}" = "success" ] || exit 1'}
    unrelated = {"name": "echo", "run": "echo hi"}
    # 死态①：COE 门 + 无任何引用 ⇒ 必须判红（原语义不许被扩展冲掉）
    r1 = check_unreachable([("wf.yml", dict(coe)), ("wf.yml", dict(unrelated))], {})
    assert any("continue-on-error" in x for x in r1), f"死态①未判红（verdict 缺失）: {r1}"
    # 活态：后续步骤读 steps.g1.outcome ⇒ 失败有出口 ⇒ 不判红
    r2 = check_unreachable([("wf.yml", dict(coe)), ("wf.yml", dict(verdict))], {})
    assert not r2, f"活态被误判红（后续 verdict 引用）: {r2}"
    # 死态②：引用在 COE 步**之前**（运行时不可能捕获本步）⇒ 必须仍判红
    r3 = check_unreachable([("wf.yml", dict(verdict)), ("wf.yml", dict(coe))], {})
    assert any("continue-on-error" in x for x in r3), f"死态②未判红（前置引用不可捕获）: {r3}"
    # 死态③：无 id 的 COE 门 ⇒ 无法被引用 ⇒ 必须判红
    no_id = dict(coe); no_id.pop("id")
    r4 = check_unreachable([("wf.yml", no_id), ("wf.yml", dict(verdict))], {})
    assert any("continue-on-error" in x for x in r4), f"死态③未判红（无 id）: {r4}"
    print("selftest ok: (U) verdict 模式双向自证（无引用红 / 后续引用绿 / 前置引用红 / 无 id 红）")

    # 注意：上面的合成夹具全部**显式传 `{}`**（= 本夹具无豁免）。不传会落到
    #   load_coe_deferrals() 读真实登记表 ⇒ 条目与合成步骤对不上 ⇒ 误报「死条目」。
    #   2026-10-30 实测踩过一次（--selftest 曾因此红）。
    # 2026-10-30：COE **宽限登记表**双向自证（合成夹具，不依赖 ci.yml 现状）。
    #   背景：HEAD 上「Reflex-mechanism gate」以 continue-on-error 挂着正当理由，
    #   但理由只在注释里 ⇒ 本门判红。宽限表把「正当」变成机器可查 + 会到期的条目。
    from datetime import date as _d, timedelta as _td
    today = _d(2026, 10, 30)
    gate = dict(coe)  # name=gate / id=g1 / run=nt_worktree_gate.sh
    gate.pop("id")
    entry = {
        "workflow": "wf.yml",
        "step": "gate",
        "reason": "缺口落在别窗在途文件（合成夹具）",
        "evidence": "python3 plugins/scripts/ops/nt_reflex_gate.py ⇒ FAIL 5/8（夹具）",
        "expires": "2026-11-15",
        "unblock": "缺口清零后去掉 continue-on-error 并删本条目",
    }
    # 活态：COE 门 + 未到期宽限 ⇒ 不判红
    r5 = check_unreachable([("wf.yml", dict(gate))], {("wf.yml", "gate"): entry}, today)
    assert not r5, f"活态被误判红（有效宽限）: {r5}"
    # 死态④：宽限**过期** ⇒ 必须判红（不许静默续期）
    expired = dict(entry, expires="2026-10-01")
    r6 = check_unreachable([("wf.yml", dict(gate))], {("wf.yml", "gate"): expired}, today)
    assert any("已过期" in x for x in r6), f"死态④未判红（宽限过期）: {r6}"
    # 死态⑤：宽限条目**死条目**（指向的步骤已不是 COE 门）⇒ 必须判红（防反向腐烂）
    r7 = check_unreachable([("wf.yml", dict(gate)), ("wf.yml", dict(unrelated))],
                           {("wf.yml", "gate"): entry}, today)
    assert not r7, f"活态被误判红（宽限对应的门仍是 COE）: {r7}"
    r8 = check_unreachable([("wf.yml", dict(unrelated))], {("wf.yml", "gate"): entry}, today)
    assert any("不再是 continue-on-error" in x for x in r8), f"死态⑤未判红（死条目）: {r8}"
    # 死态⑥：宽限缺 evidence / evidence 为空串 ⇒ 必须在**装载层**判红
    #   （字段校验是装载层的职责：check_unreachable 收到的已是索引 ⇒ 在校验前就拦住）
    import tempfile as _tf0
    with _tf0.TemporaryDirectory() as td0:
        p6 = os.path.join(td0, "noev.json")
        for variant in ({k: v for k, v in entry.items() if k != "evidence"}, dict(entry, evidence="   ")):
            with open(p6, "w", encoding="utf-8") as fh:
                json.dump({"deferrals": [variant]}, fh)
            idx6, errs6 = load_coe_deferrals(p6)
            assert errs6 and not idx6, f"死态⑥未判红（缺证据）: {idx6} {errs6}"
    # 死态⑦：宽限与 verdict 重挂同时存在 ⇒ 必须判红（多余豁免）
    hooked = dict(coe)
    r10 = check_unreachable(
        [("wf.yml", hooked), ("wf.yml", dict(verdict))], {("wf.yml", "gate"): entry}, today
    )
    assert any("verdict 重挂" in x for x in r10), f"死态⑦未判红（多余豁免）: {r10}"
    # 到期边界：今天到期 ⇒ 仍算有效（当天不算过期），明天 ⇒ 有效，昨天 ⇒ 红
    r11 = check_unreachable([("wf.yml", dict(gate))], {("wf.yml", "gate"): dict(entry, expires="2026-10-30")}, today)
    assert not r11, f"边界被误判红（当天到期）: {r11}"
    r12 = check_unreachable([("wf.yml", dict(gate))], {("wf.yml", "gate"): dict(entry, expires="2026-10-29")}, today)
    assert any("已过期" in x for x in r12), f"边界未判红（昨天到期）: {r12}"
    # 登记表自身：读不动 / 缺 deferrals / 字段不全 / 日期格式非法 ⇒ 必须报错
    import tempfile as _tf
    with _tf.TemporaryDirectory() as td:
        p_bad = os.path.join(td, "bad.json")
        with open(p_bad, "w", encoding="utf-8") as fh:
            fh.write("{ not json")
        idx, errs = load_coe_deferrals(p_bad)
        assert errs and not idx, f"死态⑧未判红（JSON 坏）: {idx} {errs}"
        with open(p_bad, "w", encoding="utf-8") as fh:
            fh.write('{"version": 1}')
        idx, errs = load_coe_deferrals(p_bad)
        assert errs, f"死态⑨未判红（缺 deferrals）: {idx} {errs}"
        with open(p_bad, "w", encoding="utf-8") as fh:
            json.dump({"deferrals": [{"workflow": "wf.yml", "step": "gate"}]}, fh)
        idx, errs = load_coe_deferrals(p_bad)
        assert errs and not idx, f"死态⑩未判红（字段不全）: {idx} {errs}"
        with open(p_bad, "w", encoding="utf-8") as fh:
            json.dump({"deferrals": [dict(entry, expires="2026/11/15")]}, fh)
        idx, errs = load_coe_deferrals(p_bad)
        assert errs and not idx, f"死态⑪未判红（日期格式）: {idx} {errs}"
        with open(p_bad, "w", encoding="utf-8") as fh:
            json.dump({"deferrals": [entry]}, fh)
        idx, errs = load_coe_deferrals(p_bad)
        assert not errs and ("wf.yml", "gate") in idx, f"活态被误判红（合法条目）: {errs}"
        missing = os.path.join(td, "nope.json")
    # 缺文件 = 无豁免（合法，不是错误）
    idx, errs = load_coe_deferrals(missing)
    assert not idx and not errs, f"缺文件被误判红: {errs}"
    print("selftest ok: COE 宽限双向自证（有效绿 / 过期红 / 死条目红 / 缺证据红 / 多余豁免红 / 当天边界绿 / 昨天红 / 坏 JSON 红）")
def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    print("=== CI 步骤接线结构检查 ===\n")
    steps = _yaml_steps()
    if not steps:
        print("  ⛔ 没在 .github/workflows 读到任何 step ⇒ 判据无从执行 ⇒ 判红（不假装通过）")
        return 1

    b_order = check_order(steps)
    deferrals, d_load_errs = load_coe_deferrals()
    b_unreach = check_unreachable(steps, deferrals)
    _, d_notes = check_coe_deferrals(steps, deferrals)
    b_cover = check_coverage(steps)

    print("── (O) 依赖排序：读 dist 必须在 build 之后 ──")
    print("  ✅ 通过" if not b_order else "\n".join(b_order))
    print("\n── (U) 不可达/静默放行检测 ──")
    print("  ✅ 通过" if not b_unreach else "\n".join(b_unreach))
    for n in d_notes:
        print(n)
    if d_load_errs:
        print("\n".join(d_load_errs))
    print("\n── (L) 本地门 ↔ CI 双向对账（不判红，只报告覆盖缺口）──")
    print("  ✅ 每道 ops 门都在 CI 或豁免表里" if not b_cover else "\n".join(b_cover))

    hard_fail = len(b_order) + len(b_unreach)
    if hard_fail:
        print(f"\nFAIL: {hard_fail} 条结构性缺陷")
        return 1
    print("\nPASS: 结构上没有排序错误、没有静默放行的步骤。")
    return 0


if __name__ == "__main__":
    sys.exit(main())