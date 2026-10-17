#!/usr/bin/env python3
"""nt_plugins.py — 插件运行时可查：list / audit / why-not-loaded。

## 为什么需要这个工具

静态门（check_plugin_manifest.py）只能证明「声明的锚点找得到」，
回答不了「现在装了哪些 / 某个为什么没被装载」。本工具是 P2 的
运行时可查面：读同一套真源（plugin-registry.tsv + skills/index.json +
plugin-manifest.toml），给出**当前**状态。

## 与 check_plugin_manifest.py 的分工（不重复造轮子）

- 本工具的 `audit` 子命令**直接复用**该门的 `check()` 函数（import，非复制）。
- 本工具不做新判据：`list` 是展示，`why-not-loaded` 是把门的 finding
  翻译成针对单个 id 的解释。
- ⛔ 本工具**不替代**门：门红就是红，本工具只是让红的原因可读。

## 用法

    python3 plugins/scripts/ops/nt_plugins.py list                  # 列出 19 条登记 + 5 族 + skill_index 计数
    python3 plugins/scripts/ops/nt_plugins.py audit                 # 跑门的 check()，报告 C1–C5
    python3 plugins/scripts/ops/nt_plugins.py why-not-loaded <id>   # 解释某条为何未装载
    python3 plugins/scripts/ops/nt_plugins.py --selftest            # 自检：三子命令在真树上可跑

## ⛔ 边界

- 只读真源，不写任何文件。
- `why-not-loaded` 的结论上限 = 门的判据上限：能说「声明缺 loader」/
  「source 不可解析」，**不能说「loader 没被调用」**（那是
  check_tool_entrypoints.py 反向链的职责）。
"""

from __future__ import annotations

import argparse
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "scripts", "ops"))

try:
    import check_plugin_manifest as _gate
except ImportError as e:  # noqa: BLE001
    print(f"FATAL: 无法 import check_plugin_manifest: {e}", file=sys.stderr)
    sys.exit(2)

MANIFEST = "config/plugin-manifest.toml"
SKILL_INDEX = "plugins/skills/index.json"


def cmd_list() -> int:
    rows = _gate.parse_registry(os.path.join(ROOT, _gate.REGISTRY))
    print(f"== plugin-registry.tsv: {len(rows)} 条 ==")
    kinds: dict[str, int] = {}
    for r in rows:
        kinds[r["kind"]] = kinds.get(r["kind"], 0) + 1
        print(f"  {r['id']:32} [{r['kind']}] loader={'✓' if r['loader'] else '✗空'}")
    print(f"  -- 按 kind: {kinds}")
    print()
    try:
        import tomllib
        with open(os.path.join(ROOT, MANIFEST), "rb") as fh:
            man = tomllib.load(fh)
        fams = man.get("family", {})
        print(f"== plugin-manifest.toml: {len(fams)} 族 ==")
        for fid, f in fams.items():
            print(f"  {fid}: kind={f.get('kind')} gate={f.get('gate', '—')}")
    except (ImportError, OSError) as e:
        print(f"  (manifest 不可读: {e})")
    print()
    try:
        with open(os.path.join(ROOT, SKILL_INDEX), encoding="utf-8") as fh:
            si = json.load(fh).get("skill_index", {})
        print(f"== skills/index.json: skill_index {len(si)} 条 ==")
    except (OSError, json.JSONDecodeError) as e:
        print(f"  (skill_index 不可读: {e})")
    return 0


def cmd_audit() -> int:
    errors, notes, n = _gate.check(ROOT)
    for nt in notes:
        print(nt)
    if errors:
        print(f"\naudit: {len(errors)} finding(s) (checked {n} records)")
        for e in errors:
            print(f"  {e}")
        return 1
    print(f"\naudit: PASS 0 finding (checked {n} records)")
    return 0


def cmd_why(pid: str) -> int:
    rows = _gate.parse_registry(os.path.join(ROOT, _gate.REGISTRY))
    hit = [r for r in rows if r["id"] == pid]
    if not hit:
        # 也查 skill 侧
        try:
            with open(os.path.join(ROOT, SKILL_INDEX), encoding="utf-8") as fh:
                si = json.load(fh).get("skill_index", {})
            if pid in si:
                print(f"{pid} 在 skill_index 中存在（file={si[pid].get('file')}）。")
                print("未在 plugin-registry.tsv 登记 ⇒ 门不覆盖它（登记≠通过，但未登记=缺审）。")
                print("建议：若它是可执行入口，按 PLUGIN-ARCH §三补 PluginRecord 四要素。")
                return 0
        except (OSError, json.JSONDecodeError):
            pass
        print(f"未找到 id={pid!r}（registry 与 skill_index 均无）。")
        print("可能：拼写错误，或该插件从未被声明（连清单都没有 ⇒ 先补声明再谈装载）。")
        return 2
    r = hit[0]
    print(f"id:     {r['id']}")
    print(f"kind:   {r['kind']}")
    print(f"source: {r['source_of_truth']}")
    print(f"loader: {r['loader'] or '（空）'}")
    print(f"gate:   {r['gate'] or '（无）'}")
    print()
    problems: list[str] = []
    if not r["loader"]:
        problems.append("loader 为空 ⇒ 无装载点声明（C2 会红）。补 loader 列。")
    ok, n, why = _gate.resolve_source(ROOT, r["source_of_truth"])
    if not ok:
        problems.append(f"source 不可解析 ⇒ {why}（C3 会红）。修路径或补文件。")
    if not problems:
        print("声明面无问题（loader 非空 + source 可解析）。")
        print("若运行时仍未装载 ⇒ 问题在**调用链**（loader 没被调用），超出本工具上限；")
        print("用 check_tool_entrypoints.py 查反向调用链。")
        return 0
    print("未装载原因（声明面）：")
    for p in problems:
        print(f"  - {p}")
    return 1


def selftest() -> int:
    """自检：三子命令在真树上可跑且语义正确（只读，不污染）"""
    print("=== nt_plugins SELFTEST ===")
    ok = True
    # list 必须跑通
    rc = cmd_list()
    print(f"  {'✅' if rc == 0 else '❌'} list 可跑")
    ok &= rc == 0
    # audit 在真树（PASS 态）必须返回 0
    rc2 = cmd_audit()
    print(f"  {'✅' if rc2 == 0 else '❌'} audit 真树 PASS")
    ok &= rc2 == 0
    # why-not-loaded 对存在的 id 必须解释，对不存在的必须报 2
    rc3 = cmd_why("tool:nt-locate")
    print(f"  {'✅' if rc3 == 0 else '❌'} why-not-loaded 已登记 id")
    ok &= rc3 == 0
    rc4 = cmd_why("__no_such_plugin__")
    print(f"  {'✅' if rc4 == 2 else '❌'} why-not-loaded 未知 id 返回 2")
    ok &= rc4 == 2
    print("=== SELFTEST 结论 ===")
    print("PASS：三子命令语义正确" if ok else "FAIL")
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser(prog="nt_plugins.py")
    ap.add_argument("--selftest", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    sub.add_parser("list", help="列出登记 + 五族 + skill 计数")
    sub.add_parser("audit", help="跑门的 check()（复用，不复制判据）")
    w = sub.add_parser("why-not-loaded", help="解释某 id 为何未装载")
    w.add_argument("id", help="plugin id（如 tool:nt-locate）")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.cmd == "list":
        return cmd_list()
    if a.cmd == "audit":
        return cmd_audit()
    if a.cmd == "why-not-loaded":
        return cmd_why(a.id)
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
