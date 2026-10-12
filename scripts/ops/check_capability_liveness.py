#!/usr/bin/env python3
"""能力模块「生产活性」门（2026-10-12）—— 拦 R-P79「导出 ≠ 接入」这一整类缺陷。

# 为什么必须有

R-P79 的判据是「外部技术必须同会话接到生产可用，否则不算做完」。但反复发生的
失效形态不是「忘了接」，而是**接了一半、看起来很完整、实际生产零调用**。
2026-10-12 同一天实测到两例：

- `nt_mcp_bridge`：`init_mcp_bridge` / `register_mcp_servers` / `load_mcp_servers`
  生产调用方**全为零**，`list_server_tools` 只被测试调；`bin/neobot.rs` 完全不碰
  mcp ⇒ 整个 MCP 能力在生产里不存在。
- `nt_self_forge`：自报生成器，零生产消费方（更早会话已记录）。

两者都**有完整实现、有单测、文件头还写着能力说明** ⇒ 任何「读代码判断它在不在用」
的方法都会判成「在用」。这不是个别疏漏，是一类。

# 本门判据

对**指定的能力模块**，列出其中 `pub fn` 里**生产调用方为零**的那些。
判据是**调用点计数**，不是「看起来有没有用」。

- **棘轮语义**：只有**新增**的零调用项才报错（`PASS 0 new`），与
  `check-layer-deps.sh` 同款。已知项登记在 `ALLOW` 里并写明理由。
- 只扫两个 crate（`neotrix-neobot` / `neotrix-core`），与 `check_tool_entrypoints.py`
  同边界；仓外消费者不可见，故 `ALLOW` 里允许写「对外 API」并注明。

# ⛔ 本门不做什么（避免假装覆盖）

- **不判断「该不该活」**：一个能力接线与否是产品决策，本门只保证它**不是悄悄
  断着的**。登记进 `ALLOW` 即代表「已知且有意」，需要时由人改。
- **不追函数指针 / trait 对象 / 宏生成的间接调用**；这类若存在，须登记豁免。
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
# 复用同族门的解析器（测试模块剔除、调用点识别），避免两份实现漂移。
from check_tool_entrypoints import SCAN_ROOTS, TURN_FNS, collect  # noqa: E402

REPO = Path(__file__).resolve().parents[2]

# 重点盯的能力模块：后缀即模块名（相对 src/）。
WATCHED_MODULES = (
    "nt_mcp_bridge",
    "nt_self_forge",
    "nt_assembly_audit",
    "nt_tool_evidence",
    "nt_channel_serve",
)

# 已知零生产调用方：登记即代表「已知且有意」，理由必填。
ALLOW: dict[str, str] = {
    "bot_allow_list": "与 nt_store::parse_allow_list 重复（生产用后者，bin/neobot.rs:719）；"
                      "本函数仅自测在用，登记为重复债而非接入",
    "forge_from_url": "自报生成器，零生产消费方（更早会话已记录）；接入前视为有意留白",
    "list_server_tools": "P3 桥已接线，但启动路径**刻意不做 tools/list 握手**（每 server 要\n"
                         "spawn 进程）⇒ input_schema 留 None 是诚实的已知缺口，取到即接入",
    "init_mcp_bridge": "MCP 桥整体未接线：待产品决定是否接频道/工具生态",
}


SELFTEST_FILES = {
    # 夹具：受盯模块里一个**从未被调用**的 pub fn ⇒ 必须报红。
    "crates/neotrix-neobot/src/nt_mcp_bridge.rs": """
pub fn definitely_dead_helper() -> u8 {
    7
}

pub fn called_helper() -> u8 {
    1
}

pub fn its_caller() -> u8 {
    called_helper()
}
""",
    # 未受盯模块里的死函数 ⇒ 不该报（证明门只盯受盯模块，不是全仓噪声源）。
    "crates/neotrix-neobot/src/nt_unwatched.rs": """
pub fn dead_but_unwatched() -> u8 { 3 }
""",
}


def run_selftest() -> int:
    """证明本门能失败：夹具里的死函数必须被报出，且不误报未受盯模块。"""
    units = collect(SELFTEST_FILES)
    called: set[str] = set()
    for u in units:
        called |= u.calls
    reported = [
        u.name
        for u in units
        if Path(u.path).stem in WATCHED_MODULES and not u.is_method and u.name not in called
    ]
    problems = []
    if "definitely_dead_helper" not in reported:
        problems.append("受盯模块里的死函数未被报出 => 门存在漏报")
    if "dead_but_unwatched" in reported:
        problems.append("未受盯模块被误报 => 门噪声过大")
    if "called_helper" in reported:
        problems.append("有调用方的函数被误报 => 门逻辑异常")
    if problems:
        print("[liveness] SELFTEST FAIL —— 门不能可靠区分「死/活」：")
        for p in problems:
            print(f"[liveness]   x {p}")
        return 1
    print("[liveness] SELFTEST PASS —— 夹具里死函数报红、有调用方放行、门可失败。")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="能力模块生产活性门（R-P79 导出≠接入）")
    ap.add_argument("--list", action="store_true", help="只列出零调用项明细")
    ap.add_argument("--selftest", action="store_true", help="在合成夹具上自测本门能否失败")
    args = ap.parse_args()

    if args.selftest:
        return run_selftest()

    files: dict[str, str] = {}
    for root in SCAN_ROOTS:
        base = REPO / root
        if not base.is_dir():
            continue
        for p in sorted(base.rglob("*.rs")):
            files[str(p.relative_to(REPO))] = p.read_text(encoding="utf-8", errors="replace")

    units = collect(files)

    # 全仓生产调用点集合（按**函数名**计，与同族门一致；同名歧义在结论里注明）。
    called: set[str] = set()
    for u in units:
        called |= u.calls

    prefix = "[liveness]"
    violations: list[tuple[str, str]] = []
    allowed: list[tuple[str, str]] = []
    for u in units:
        mod = Path(u.path).stem
        if mod not in WATCHED_MODULES:
            continue
        # 只看 `pub fn` 的**自由函数**：私有函数被同文件调用是正常的；
        # 方法的调用形态是 `x.foo()`，点号语法不被裸名识别捕获 ⇒
        # 对方法判「零调用」是假阳性（实测 is_complete/reap/admit 全是）。
        if u.is_method:
            continue
        if u.name in called:
            continue
        if u.name in ALLOW:
            allowed.append((u.name, ALLOW[u.name]))
        else:
            violations.append((u.path, u.name))

    if args.list or violations:
        if violations:
            print(f"{prefix} FAIL —— 能力模块里 {len(violations)} 个 pub fn 生产调用方为零：")
            for path, name in violations:
                print(f"{prefix}   x {path}::{name}")
            print(f"{prefix} 处置二选一：① 同会话接到生产（R-P79）；② 登记进 ALLOW 并写明理由。")
        else:
            print(f"{prefix} PASS 0 new —— 受盯模块的 pub fn 均有生产调用方（或已登记豁免）。")
    else:
        print(f"{prefix} PASS 0 new —— 受盯模块的 pub fn 均有生产调用方（或已登记豁免）。")

    for name, why in sorted(allowed):
        print(f"{prefix}   = 已登记豁免 {name}：{why}")
    print(f"{prefix} 边界：只看本仓两 crate、静态按名匹配；间接调用不可见（见文件头）")
    return 1 if violations else 0


if __name__ == "__main__":
    sys.exit(main())
