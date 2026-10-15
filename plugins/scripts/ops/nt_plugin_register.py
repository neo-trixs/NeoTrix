#!/usr/bin/env python3
"""插件登记完整性门：mod 声明 × register_all 登记 × 顶层兼容层，三方对账.

用法: nt_plugin_register.py [--strict] [--selftest]
  默认 advisory（只报）；--strict 缺口即 exit 1。
  --selftest 用合成夹具证明三向检查都会红（新门必须先证明自己会失败）。

依据：check-crystal-plugins.sh G2/G3 的 Python 镜像（跨语言复核，非替代）。
"""
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PLUGINS = ROOT / "neotrix-core/src/l5_cognition/nt_crystal_core/plugins"
MOD_RS = PLUGINS / "mod.rs"
PLUGIN_RS = PLUGINS / "nt_plugin.rs"
TOP_MOD = PLUGINS.parent / "mod.rs"


def collect_mods(mod_rs: Path) -> set:
    return set(re.findall(r"^pub mod (nt_\w+);", mod_rs.read_text(), re.M))


def has_plugin_impl(plug_dir: Path, mod_name: str) -> bool:
    """有 `impl CrystalPlugin` 者才可登记（无 impl 的纯模块不受登记门约束）。"""
    if mod_name in ("mod", "nt_plugin"):
        return False
    src = plug_dir / f"{mod_name}.rs"
    return src.exists() and "impl " in src.read_text() and "CrystalPlugin for" in src.read_text()


def collect_registered(plugin_rs: Path) -> set:
    text = plugin_rs.read_text()
    body = text.split("register_all_crystal_plugins", 1)[-1]
    return set(re.findall(r"&super::(nt_\w+)::", body))


def collect_compat(top_mod: Path) -> set:
    return set(re.findall(r"\b(nt_[a-z_0-9]+)\b", top_mod.read_text()))


def check(plug_dir: Path, mod_rs: Path, plugin_rs: Path, top_mod: Path) -> list:
    problems = []
    mods = collect_mods(mod_rs)
    reg = collect_registered(plugin_rs)
    compat = collect_compat(top_mod)
    registrable = {m for m in mods if has_plugin_impl(plug_dir, m)}
    for m in sorted(registrable - reg):
        problems.append(f"declared-not-registered: {m}")
    for m in sorted(reg - mods):
        problems.append(f"registered-not-declared: {m}")
    for m in sorted(mods - compat):
        if m in ("mod", "nt_plugin"):
            continue
        problems.append(f"no-compat-path: {m}")
    return problems


def selftest() -> int:
    with tempfile.TemporaryDirectory() as td:
        base = Path(td)
        (base / "mod.rs").write_text("pub mod nt_a;\npub mod nt_b;\n")
        # nt_a 有 impl（应登记而未登 ⇒ 红），nt_b 无 impl（不受登记门约束）。
        (base / "nt_a.rs").write_text("impl CrystalPlugin for A {}")
        (base / "nt_plugin.rs").write_text(
            "register_all_crystal_plugins &super::nt_c::Y"
        )
        (base / "top_mod.rs").write_text("pub use plugins::nt_a;\n")
        probs = check(base, base / "mod.rs", base / "nt_plugin.rs", base / "top_mod.rs")
        want = {"declared-not-registered: nt_a", "registered-not-declared: nt_c",
                "no-compat-path: nt_b"}
        if want.issubset(set(probs)):
            print("selftest: 3 directions all RED as designed")
            return 0
        print(f"selftest FAILED, got: {probs}")
        return 1


def main() -> int:
    if "--selftest" in sys.argv:
        return selftest()
    strict = "--strict" in sys.argv
    probs = check(PLUGINS, MOD_RS, PLUGIN_RS, TOP_MOD)
    for p in probs:
        print(f"VIOLATION: {p}")
    if probs:
        print(f"{len(probs)} gaps (advisory)" if not strict else "FAIL(strict)")
        return 1 if strict else 0
    print("clean: mod x register x compat 三方一致")
    return 0


if __name__ == "__main__":
    sys.exit(main())
