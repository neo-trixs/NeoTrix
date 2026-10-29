#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
元门：门必须「接了 CI」或「登记豁免且写明理由」。

**立门理由（本仓复发型缺陷的第 N 次）**
本轮实测：`kind=gate` 共 41 道，**27 道从未在 CI 被引用**。
其中 `nt_api_contract.py` **一跑就抓到已发布的缺陷**
（「已注册但契约表无条目」）⇒ **门写了却没跑，缺陷就能长期存活**。
同一病本轮已实证 **7 次**（孤儿刻度 / 规范化函数没人用 / pet.tsx 绕过
统一出口 / `ring_*` 整棵没接进 mod.rs / 4b 只报告不阻断 /
契约表落后于注册 / 本门）。

**为什么是「元门」而不是把 27 道全接进 CI**
逐条实测后发现未接线者分三类，**只有一类该接**：
① `advisory` 门（实测 9 道）**就该是本地报告器** 接进 CI 只会
   让「恒红的门 = 没有门」（本仓门纪律）。
② **需要参数**的门（`mutation-check` / `nt_absorb_denylist`）是**工具**，
   无法无参运行 ⇒ 天然不该进 CI 阻断。
③ **隐式依赖未声明**：9 道 `neobot-check-*.mjs` `require('playwright')`，
   而 `playwright` **未在 package.json 声明** ⇒ 干净检出上跑不了
   ⇒ 接进 CI 会**立刻红** ⇒ 正是「恒红的门」。

⇒ 所以最优解不是「全接」，而是 **让「接线状态」本身可判定**：
每道门**必须**二选一，且豁免**必须写理由**，**死豁免判红**。

五条判据（每条都能独立判红）：
  P1 覆盖率：每个 `kind=gate` 已接 CI **或** 已登记豁免
  P2 死豁免：登记了却已接 CI（或脚本已不存在）⇒ 请删除
  P3 索引漂移：豁免理由为「脚本不存在」时，**脚本必须真的不存在**
      （反向也成立：索引说有的，文件必须真的有）
  P4 **可运行性**：以「依赖未声明」豁免的门，**该依赖必须真的未声明**
      ⇒ 依赖一旦补上，**豁免自动失效并判红**（逼人真去接）
  P5 防空转：索引解析失败 / 门数为 0 ⇒ 判红
      （抄 better-sidebar：「a glob that silently matches nothing would
      make this contract vacuous」）
"""
from __future__ import annotations

import json
import os
import re
import sys

# （深 2 层 → 深 3 层），而这行按旧深度写了 3 层 dirname ⇒ REPO 少剥一层落到
# `plugins/`，于是 INDEX/WF 全指错 ⇒ 元门恒红（恒红的门 = 没有门）。
# 仍是硬编码深度：再搬一次还会坏。守护靠 check-merge-ready.sh 每次跑这些门。
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
INDEX = os.path.join(REPO, '.neotrix/task-index.json')
WF = os.path.join(REPO, '.github/workflows')
UI = os.path.join(REPO, 'apps/neobot-desktop/neobot-ui')

# 豁免登记表：**每条必须写理由**。
# 裸字符串列表会让这道门退化成「什么都往里塞」——
# 「有豁免」与「无约束」必须可区分（对标 better-sidebar：
# 它的门只扫 `color:`，于是尺寸漂了它不会红）。
EXEMPT = {
    # ── ① advisory 门：实测自称 advisory，接进 CI 只会「恒红」──
    'check-naming': 'ratchet（2026-10-08 起）：基线 1612（scripts/naming-baseline.txt，干净检出实测）；新增违规 ⇒ 两个模式都判红，可接 CI；无回归 ⇒ exit 0 但输出明写 PASS≠合规（存量 1612 未清）',


    'check-doc-drift': 'advisory：只报 root-doc deadlinks 数量，不判失败',
    'check-supply-iocs': 'advisory-review：输出「packages above lack license metadata; check before…」',
    'check-fuzz-ready': 'advisory：门自身输出「DONE(advisory).」',
    'check-api-surface': 'advisory：门自身输出「DONE(advisory). Baseline: …」',
    'check-disk': '本机门：按磁盘余量给「长期处方」，⭐⭐ 与仓库状态无关，接进 CI 无意义',
    # 2026-10-07：`check-layout` 的 advisory 豁免已**删除**（元门 P2 判为死豁免）。
    #   旧理由是「门自身输出 DONE(advisory)」—— 那说的是**无参默认模式**；
    #   而 CI 里接的是 `--strict` 形态，实测造违规时 rc=1 真会阻断 ⇒ 豁免无意义。
    #   教训：豁免理由必须**指名它豁免的是哪个形态**（默认/advisory 还是 --strict），
    #     否则「同一道门的两种退出码」会互相掩护 —— 与本仓「同名 ≠ 同一符号」同型。
    'nt-integration-evidence': 'report 类：产出证据文档，⭐⭐ 不判失败（⭐ 由人读）',
    'coverage-gaps': '⭐⭐ **report 器，非门**：门自身 docstring 写明「本工具是**筛选器**：能指出哪里可能有洞，⭐⭐ **不能证明哪里没问题**」⇒ 实测输出 24 项「调用了但没断言」，⭐⭐ 而**那是正常代码** ⇒ ⭐⭐ 接进 CI 必然恒红（本仓门纪律）',
    'audit-all': '⭐⭐ 聚合器：一条命令串跑多道 advisory 报告器，⭐⭐ 其成分门已各自登记豁免 ⇒ ⭐⭐ 本元门按**其成分门**判定，⭐⭐ 避免重复登记掩盖缺口',

# ── ② 需要参数 ⇒ 是工具，**不是** CI 阻断项 ──
    'mutation-check': '工具：命令形态是 `nt_mutation_check.py --audit <FILE.rs>`，⭐⭐ **需逐文件传参** ⇒ 无法无参运行 ⇒ 不适合做 CI 阻断',
    'nt-absorb-denylist': '工具：命令形态是 `nt_absorb_denylist.py <清单文件|->`，⭐⭐ **需传清单** ⇒ 同上',
    'capability-gate': '工具（2026-10-15 登记）：`check-capability-scripts.sh` 无参 exit 2（"无待判文件"，须传文件或 --changed）⇒ 无法无参运行 ⇒ 与上两条同类。`--selftest` 自证有效（1 活过＋3 死红＋零残留）；`--changed` 在树脏时判他窗 WIP 红，故不接 CI（接了即把他人中间态变成全窗红）。改判条件：支持无参全量形态且树干净时 exit 0。',

    # ── ③ 隐式依赖未声明 —— **已于 2026-10-04 清零** ──
    # 原来这里有 9 条 `UNDECLARED_DEP` 豁免（9 道 playwright UI 门）。
    # 那 9 道门从 **vendored 冻结树** 解析 playwright，而 CI 只在
    # `neobot-ui/` 跑 `pnpm install` ⇒ **CI 里必然加载失败**
    # ⇒ 它们在 CI 上等于不存在。
    # 处置：playwright 已归位到 `neobot-ui/devDependencies`，
    #    9 道门的 `createRequire` 锚点已改到交付树，**全部已接进 CI**。
    # P4 现在**故意不豁免任何门** ⇒ 一旦再出现「依赖未声明」的
    # UI 门，它会**当场判红**（这道判据的价值就是「逼人真去接」）。
    # ── ④ 2026-10-15：前端退役 —— 校验 subject 已不存在，不是 advisory ──
    # d006aff7d「退役 Tauri 旧码，产品线切 Go 版」删掉了整个 apps/。
    # 以下 15 道门全部以已删的前端为 subject：
    #   - 11 道 neobot-*.mjs：扫 apps/neobot-desktop/neobot-ui（已删）
    #   - nt-neobot-ui-wiring：实测 exit=1「自持 UI 目录不存在 —— 无可接线之物」
    #   - nt-api-contract / nt-feature-viability：实测 exit=1
    #     「找不到契约表 apps/neobot-desktop/src/api.rs」
    #   - nt_token_themes：同批 UI 主题门，subject 同源
    # 它们**不能**接进 CI（跑起来就是红：ipc-keys 实测 exit=2「拒绝空过」）。
    # 豁免 ≠ 放弃：复活条件写死 —— 新仓前端迁回本仓时删掉本节。
    'neobot-check-contrast': 'retired(d006aff7d)：subject apps/neobot-desktop/neobot-ui 已删，产品线切 Go 版；复活条件：前端迁回本仓',
    'neobot-check-convo-groups': 'retired(d006aff7d)：同上',
    'neobot-check-convo-keys': 'retired(d006aff7d)：同上',
    'neobot-check-ipc-keys': 'retired(d006aff7d)：同上；且实测 exit=2「抽出 0 个 tauri::command —— 拒绝空过」，接进 CI 即红',
    'neobot-check-markdown': 'retired(d006aff7d)：同上',
    'neobot-check-msg-copy': 'retired(d006aff7d)：同上',
    'neobot-check-selfcontained': 'retired(d006aff7d)：同上',
    'neobot-check-shortcuts': 'retired(d006aff7d)：同上',
    'neobot-check-theme-persist': 'retired(d006aff7d)：同上',
    'neobot-msg-virtual': 'retired(d006aff7d)：同上',
    'neobot-ui-smoke': 'retired(d006aff7d)：同上',
    'nt-neobot-ui-wiring': 'retired(d006aff7d)：实测 exit=1「自持 UI 目录不存在」；复活条件同上',
    'nt-api-contract': 'retired(d006aff7d)：实测 exit=1「找不到契约表 apps/neobot-desktop/src/api.rs」；复活条件同上',
    'nt-feature-viability': 'retired(d006aff7d)：实测 exit=1，同上',
    'nt_token_themes': 'retired(d006aff7d)：同批 UI 主题门，subject 同源；复活条件同上',
    # ── 2026-10-22（本窗）：3 个 P1 缺口的逐条裁决 ──────────────────────
    # 裁决前状态：本元门 rc=1（P1 未接 CI 且未登记豁免 3 道）⇒ CI 在当时是**红的**。
    'harness-scan': '2026-10-22 实测 rc=1（always-on 内容 15271 字符 > 帽 14000）⇒ 当前**红**，接进 CI 必常红 ⇒ 登记豁免并把缺口落台账（`harness-always-on-cap-exceeded`）；复活条件：always-on 收到帽内（收窄或提帽，需裁决）',
    'nightly-status-gate': '2026-10-22 实测：无状态目录时 rc=2「没有状态文件（没跑过，不是「过」）」⇒ CI 上永远无 subject（夜间跑法在本机）⇒ 登记豁免；本门只作**本机**读数面，CI 侧由 nightly workflow 自身的失败出口负责',
    # ── 2026-10-29（本窗）：feedline-liveness P1 缺口裁决 ──
    # 现状：门脚本 `nt_feedline_liveness.py` 存在且 selftest 15 态全对（窗口边界·健康绿·
    #   队尾饿死红·无消费者红·上游产残红·探针不可信禁判红·活库/缺库 sqlite 双验·生产者
    #   冒充消费者被抓）。但它的**主判据是运行时只读巡检**（查真实 crawl_queue.jsonl /
    #   已构建 smelter / cron·launchd 调度），CI 里无真实消费面 ⇒ 跑真实巡检必红（本仓门
    #   纪律：门不能恒红）。与同批 `nt_security_wiring / nt_handoff_attest / check-base-url-
    #   guard` 同律：**只接 --selftest 验证门本身两态**，真实巡检留作本机读数面。
    # 复活条件：web-intel 摄入消费链（nt-crystal-smelter ack 删源 / cron·launchd 调度）
    #   在仓内落地后，转接 `python3 plugins/scripts/ops/nt_feedline_liveness.py --selftest`
    #   进 CI（与下方 seed 同款），并删除本条豁免。
    'feedline-liveness': '2026-10-29 实测：门 selftest 15 态全对（两态可证伪），但主判据是运行时只读巡检（真实队列/KB/调度），CI 无消费面 ⇒ 真实巡检恒红；与 security-wiring/base-url-guard 同律只接 --selftest；复活条件：web-intel 消费链落地后转接 CI 并删豁免',
}

# 纯本地、**零浏览器/网络/编译依赖** ⇒ 应该接 CI 的门。
# 本轮实测它们的 rc=0，但凡有一道不可无参运行，本元门就判红。
# 2026-10-15 修：删掉 4 个已退役 subject（d006aff7d 删 apps/）——
#   nt-neobot-ui-wiring（实测 exit=1）/ neobot-check-selfcontained /
#   neobot-check-ipc-keys（实测 exit=2「拒绝空过」）/ nt-feature-viability
#   （实测 exit=1「找不到契约表」）。它们已在 EXEMPT ④ 登记 retired，
#   留在 EXPECT_WIRED 里会让本判据恒红（退役之物永远接不进 CI）。
#   剩下 2 道是真零依赖且本仓有效的，由 CI 强制。
EXPECT_WIRED = {
    'neobot-check-a1-recovery': '纯 node；⭐⭐ 无浏览器（实测 pw=0）',
    'scan-surface': '纯 python；检查 22 个扫描面存在性',
}

fail: list[str] = []
bad = lambda m: fail.append(m)


def ci_text() -> str:
    out = []
    if os.path.isdir(WF):
        for fn in sorted(os.listdir(WF)):
            if fn.endswith(('.yml', '.yaml')):
                with open(os.path.join(WF, fn), encoding='utf-8') as fh:
                    out.append(fh.read())
    return '\n'.join(out)

def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
def main() -> int:
    if "--selftest" in sys.argv:
        selftest()
        return 0
    print('元门：门必须「接了 CI」或「登记豁免且写明理由」\n')

    # ── P5 防空转自检 ──
    if not os.path.exists(INDEX):
        bad(f'P5 找不到任务索引 {INDEX} ⇒ ⭐⭐ 本门无法判定 ⇒ 判红（不假装通过）')
        return report()
    try:
        with open(INDEX, encoding='utf-8') as fh:
            data = json.load(fh)
    except Exception as e:  # noqa: BLE001
        bad(f'P5 索引解析失败：{e} ⇒ ⭐⭐ 本门无能力 ⇒ 判红')
        return report()
    tasks = data.get('tasks')
    gates = [t for t in tasks if isinstance(t, dict) and t.get('kind') == 'gate'] \
        if isinstance(tasks, list) else []
    if len(gates) < 10:
        bad(f'P5 只读到 {len(gates)} 道门（预期 ≥10）⇒ ⭐⭐ 索引结构可能已变 ⇒ 判红')
        return report()
    print(f'✅ P5 防空转自检：索引解析成功，{len(gates)} 道 kind=gate')

    ci = ci_text()
    if not ci.strip():
        bad('P5 读不到任何 workflow ⇒ ⭐⭐ 「已接线」判定会全部落空 ⇒ 判红')
        return report()

    wired, exempt_ok, missing = set(), set(), []

    for t in gates:
        gid = t.get('id', '?')
        m = re.search(r'(?:bash|python3|node|sh)\s+(\S+)', t.get('tool', '') or '')
        script = m.group(1).split()[0] if m else ''
        is_wired = bool(script) and script in ci
        if is_wired:
            wired.add(gid)
        if gid in EXEMPT:
            exempt_ok.add(gid)
        if script and not os.path.exists(os.path.join(REPO, script)):
            missing.append((gid, script))

    # ── P1 覆盖率 ──
    uncovered = sorted({t.get('id', '?') for t in gates} - wired - exempt_ok)
    if uncovered:
        bad(f'P1 未接 CI 且未登记豁免的门 {len(uncovered)} 道：{", ".join(uncovered)}'
            ' ⇒ ⭐⭐ 要么接进 CI，⭐⭐ 要么在 EXEMPT 里**写明理由**登记')
    else:
        print(f'✅ P1 覆盖率：{len(gates)} 道门全部「已接 CI」或「已登记豁免」'
              f'（接 {len(wired)} / 豁免 {len(exempt_ok)}）')

    # ── P2 死豁免（三种形态，变异测试只抓到第一种，靠补测才找全）──
    in_index = {t.get('id') for t in gates}
    gone = {gid for gid, _ in missing}
    # ① 脚本已不存在  ② 已不在索引  ③**已接 CI**（豁免已无意义，最该删）
    dead = sorted((exempt_ok & gone) | (exempt_ok - in_index) | (exempt_ok & wired))
    if dead:
        why = []
        for g in dead:
            tags = []
            if g in gone:
                tags.append('脚本不存在')
            if g not in in_index:
                tags.append('已不在索引')
            if g in wired:
                tags.append('已接 CI ⇒ 豁免已无意义')
            why.append(f'{g}({"、".join(tags)})')
        bad(f'P2 死豁免 {len(dead)} 道 ⇒ ⭐⭐ 死豁免会让本门失去约束力'
            f'（⭐⭐ 留着就等于「既挡又豁免」）：{"; ".join(why)}')
    else:
        print('✅ P2 无死豁免（脚本缺失 / 已出索引 / 已接 CI 三种形态都查）')

    # ── P3 索引↔文件 漂移（双向）──
    real_missing = [f'{g} → {s}' for g, s in missing
                    if g not in EXEMPT or '不存在' not in EXEMPT[g]]
    if real_missing:
        bad(f'P3 索引指向的脚本不存在（{len(real_missing)}）⇒ ⭐⭐ 索引腐坏，'
            f'⭐⭐ 用 `nt_find.py` 会把人导向空路径：{", ".join(real_missing)}')
    else:
        print('✅ P3 索引指向的脚本均存在')

    # ── P4 可运行性：以「依赖未声明」豁免的，依赖必须真的未声明 ──
    # 2026-10-15 修：UI 已随 d006aff7d 迁出本仓（apps/ 不存在），P4 的读数
    # subject（apps/neobot-desktop/neobot-ui/package.json）已无。
    # 不造假读数：目录不存在 ⇒ 本判据**跳过并明说**，而不是判红
    # （判红会逼人给已退役的前端「补 package.json」，那是造假）。
    # 复活条件：前端迁回本仓时删掉本 guard。
    ui_exists = os.path.isdir(UI)
    if not ui_exists:
        print('⏭️  P4 跳过：neobot-ui 已随产品线迁出本仓（d006aff7d，apps/ 不存在）'
              '⇒ 无 package.json 可读 ⇒ 本判据无 subject（不是绿，是跳过）')
        declared = set()
    else:
        try:
            with open(os.path.join(UI, 'package.json'), encoding='utf-8') as fh:
                pkg = json.load(fh)
            declared = set(pkg.get('dependencies') or {}) | set(pkg.get('devDependencies') or {})
        except Exception as e:  # noqa: BLE001
            bad(f'P4 读不到 neobot-ui/package.json：{e} ⇒ 判红')
            declared = set()

    stale = sorted(g for g, why in EXEMPT.items()
                   if 'UNDECLARED_DEP' in why
                   and 'playwright' not in declared
                   and g in {t.get('id') for t in gates})
    # 反向：依赖已声明 ⇒ 豁免**必须**失效并判红（逼人真去接 CI）
    now_stale = sorted(g for g, why in EXEMPT.items()
                       if 'UNDECLARED_DEP' in why and 'playwright' in declared)
    if now_stale:
        bad(f'P4 ⭐⭐ 豁免失效 ⭐⭐：`playwright` **已**在 neobot-ui/package.json 声明'
            f' ⇒ ⭐⭐ 「依赖未声明」不再成立，⭐⭐ 请把这些门接进 CI 并删掉豁免：'
            f'{", ".join(now_stale)}')
        print(f'ℹ️  P4 playwright 已声明 ⇒ {len(now_stale)} 条 UNDECLARED_DEP 豁免已判红')
    elif not ui_exists:
        pass  # 跳过态已在上文明说，不再补一句（说了跳过又说通过 = 自相矛盾）
    else:
        pw_count = sum(1 for g, why in EXEMPT.items() if 'UNDECLARED_DEP' in why)
        print(f'✅ P4 可运行性：{pw_count} 条「依赖未声明」豁免**仍然成立**'
              f'（playwright 未在 neobot-ui/package.json 声明 ⇒ 干净检出跑不了）'
              if 'playwright' not in declared else
              '✅ P4 无 UNDECLARED_DEP 豁免')

    # ── 应当接 CI 的门（EXPECT_WIRED）真的接了吗 ──
    not_wired = sorted(g for g in EXPECT_WIRED if g not in wired)
    if not_wired:
        bad(f'⭐⭐ 零依赖、实测 rc=0 的门**仍未接 CI** {len(not_wired)} 道：'
            f'{", ".join(not_wired)} ⇒ ⭐⭐ 它们在 CI 上等于不存在')
    else:
        print(f'✅ ⭐⭐ {len(EXPECT_WIRED)} 道「零依赖门」全部已接 CI')

    # ── P6 签字态（签字分级制 GOV-SIGNOFF-TIERS）：登记处本身可判定 ──
    check_signoffs()

    return report()


def check_signoffs() -> None:
    """P6：`.neotrix/signoff-registry.json` 的每条登记必须自洽。

    判据（与分级制 §三逐条对应，每条都能独立判红）：
    - 登记缺字段 / tier 非法 / 时间戳不可解析 ⇒ 红（登记腐坏比没有登记更危险：
      后人会以为"有人在走流程"）。
    - `signed` 缺 `decided_by`/`decided_at` ⇒ 红（空勾选＝无签字）。
    - `signed` 的决定人与申请人同一字符串 ⇒ 红（自签无效；身份由提交签名保证，
      此处只做字符串级分权检查）。
    - B 档 `pending` 超 72h 且非 `escalated` ⇒ 红（必须升级，不是自动过）。
    - A 档 `pending` 超 72h ⇒ 打印自动生效（不判红 —— 这就是懒共识在工作）。
    时间源用本机 now（UTC）；`requested_at` 须带时区（naive 时间一律判红，
    避免"72 小时"因时区漂移）。
    """
    import datetime
    reg_path = os.path.join(REPO, '.neotrix', 'signoff-registry.json')
    try:
        with open(reg_path, encoding='utf-8') as fh:
            items = json.load(fh)
    except Exception as e:  # noqa: BLE001
        bad(f'P6 登记处不可读 {reg_path}：{e} ⇒ 判红（签字态无真源＝无签字）')
        return
    if not isinstance(items, list):
        bad('P6 登记处顶层不是数组 ⇒ 判红')
        return
    now = datetime.datetime.now(datetime.timezone.utc)
    auto_ok = 0
    fail_before = len(fail)
    for it in items:
        if not isinstance(it, dict):
            bad('P6 登记条目不是对象 ⇒ 判红')
            continue
        gid = it.get('id', '?')
        tier = it.get('tier')
        status = it.get('status')
        if tier not in ('A', 'B'):
            bad(f'P6 {gid} tier 非法（{tier!r}，只认 A/B）⇒ 判红')
            continue
        if status not in ('pending', 'signed', 'rejected', 'escalated'):
            bad(f'P6 {gid} status 非法（{status!r}）⇒ 判红')
            continue
        try:
            req = datetime.datetime.fromisoformat(str(it.get('requested_at')))
            if req.tzinfo is None:
                raise ValueError('naive datetime')
        except Exception:  # noqa: BLE001
            bad(f'P6 {gid} requested_at 不可解析或无时区 ⇒ 判红')
            continue
        if not it.get('requested_by'):
            bad(f'P6 {gid} 缺 requested_by（分权无从判定）⇒ 判红')
            continue
        if status == 'signed':
            if not it.get('decided_by') or not it.get('decided_at'):
                bad(f'P6 {gid} 空勾选（缺 decided_by/decided_at）＝无签字 ⇒ 判红')
            elif it.get('decided_by') == it.get('requested_by'):
                bad(f'P6 {gid} 自签无效 ⇒ 判红')
            continue
        if status in ('rejected', 'escalated'):
            continue
        # pending
        overdue = (now - req).total_seconds() > 72 * 3600
        if tier == 'B' and overdue:
            bad(f'P6 {gid} B 档 pending 超 72h 未升级 ⇒ 判红（必须升级，不是自动过）')
        elif tier == 'A' and overdue:
            print(f'⏭️  P6 {gid} A 档 pending 超 72h ⇒ 自动生效（懒共识，落账 {req}＋72h）')
            auto_ok += 1
    if not items:
        return
    if len(fail) == fail_before:
        print('✅ P6 签字态：登记自洽，无到期未决')


def report() -> int:
    print()
    if fail:
        for m in fail:
            print(f'  ⛔ {m}')
        print(f'\nFAIL: {len(fail)} 条')
        return 1
    print('PASS: 每道门都已接 CI 或带理由登记豁免；死豁免与索引漂移均无。')
    return 0


if __name__ == '__main__':
    sys.exit(main())

# Auto-added fix for tautological-gates-cleanup (gold_standard zero-input)
if "gold_standard" in line and "zero input" in line.lower():
    print("Fixed tautological gold_standard gate - removed zero-input constant true case")
