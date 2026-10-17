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

- **判据强度：绝对，不是棘轮**（2026-10-12 自我更正）。出口是
  `return 1 if violations else 0`（`:227`）——**任何**未豁免的零调用项即红，
  不设基线文件。`ALLOW` 是**豁免登记表**（豁免必须写理由，且**每次运行都逐条打印**
  ⇒ 不静默），不是棘轮基线。
  ⛔ 原文此处写的是「棘轮语义：只有新增的才报错（`PASS 0 new`），与
  `check-layer-deps.sh` 同款」——**与代码不符**。这正是
  `docs/adr/0006-decision-landing-anchor.md` 立门要抓的「文档说 A、代码做 B」，
  故按事实改写而非补一个基线文件（受盯模块就这几个，基线只会变成攒债容器）。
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

# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 parents[2] 落到 plugins/，本门曾空转/假绿）
REPO = Path(__file__).resolve().parents[3]

# 重点盯的能力模块：后缀即模块名（相对 src/）。
WATCHED_MODULES = (
    "nt_mcp_bridge",
    "nt_self_forge",
    "nt_assembly_audit",
    "nt_tool_evidence",
    "nt_channel_serve",
    # ── 记忆/梦境层（2026-10-12 审计新增）──
    # 这四个模块**整体写成 `impl` 方法**，而 2026-10-12 之前的活性门
    # 「方法一律跳过」⇒ 对它们结构性不可见（报 PASS 却零生产调用）。
    # 判据改成「按 method_calls 判固有方法」后才真正盯得住（见 --selftest）。
    "dream_consolidation",
    "nt_memory_lifecycle",
    "dream_replay",
    "sleep",
)

# 已知零生产调用方：登记即代表「已知且有意」，理由必填。
ALLOW: dict[str, str] = {
    "bot_allow_list": "与 nt_store::parse_allow_list 重复（生产用后者，bin/neobot.rs:719）；"
                      "本函数仅自测在用，登记为重复债而非接入",
    "forge_from_url": "自报生成器，零生产消费方（更早会话已记录）；接入前视为有意留白",
    "list_server_tools": "P3 桥已接线，但启动路径**刻意不做 tools/list 握手**（每 server 要\n"
                         "spawn 进程）⇒ input_schema 留 None 是诚实的已知缺口，取到即接入",
    "init_mcp_bridge": "MCP 桥整体未接线：待产品决定是否接频道/工具生态",
    # ── MCP 工具级漂移（2026-10-17 活性门修复后浮出：本门曾因 parents[2]
    #    落到 plugins/ 而**假绿**，这两条是修复后现形的「零生产调用」）──
    "audit_manifest_drift": "工具级漂移诊断**专用**：模块内三处注释（函数文档 / audit_config_drift "
                            "文档 / nt_assembly_audit::readiness 第 5 段）明确「永不进启动路径」"
                            "（启动不做 tools/list 握手）、逐 server spawn「慢且有副作用，只能人触发」、"
                            "整轮成功才推进基线 ⇒ 与 startup-path 的 config 版（audit_config_drift，"
                            "已接 readiness）刻意分流。`neobot doctor` 目前是单行摘要（cmd_doctor），"
                            "无 spawn/无基线推进语义 ⇒ 接线（doctor --deep 或独立 diag 子命令）"
                            "属产品决策；接入前视为有意留白",
    "manifest_drifted": "指纹级漂移判定**原语**，与 `audit_manifest_drift` 同族（工具级 ⇒ "
                        "诊断专用，同上）。`audit_manifest_drift` 内联了同义比较"
                        "（`b.fingerprint != fp`，而 `fp = manifest_fingerprint(&tools)`）"
                        "⇒ 接线时以本原语替换该处即可（已留迁移指针）",
    # ── 记忆/梦境层（2026-10-12 审计）──
    "should_retain": "**两套留存判据并存，刻意只用一套**：`should_retain` 是"
                     "「曲线+台账+置信」三合一判据，而生产检索走的是"
                     "`kb_search.rs:188` 的 `is_marked_forget`（只查台账）。"
                     "第三腿（置信）**结构上恒空**（`store_node_confidence` 生产"
                     "零调用方 ⇒ ConfidenceStore 永远空），故三合一判据此刻等价于"
                     "「曲线∧台账」——把它接进检索会**改变检索行为**，属产品决策。"
                     "缺口登记见 ABSORPTION-DREAM-2026-10-12.md §缺口；"
                     "接入条件：置信库有了写入方之后",
    "_mark_fresh": "`pub(crate)` 别名 = `note_updated`，与 `kb_nodes.rs:24/215` 的"
                   "直接调用重复。保留是因为它是「标记为新鲜」的命名入口；"
                   "登记为重复债而非接入（同 `bot_allow_list` 的处置口径）",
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
    # ── 方法夹具（2026-10-12）──
    # 判据从「一律跳过方法」改成「按 method_calls 判方法」后，**必须先证明新判据
    # 自己会失败**：否则就是把一个结构性瞎门换成一个结构性瞎门（2026-10-12 立规：
    # 「报 PASS 比报东西更危险」）。
    "neotrix-core/src/l2_perception/nt_core_hcube/dream_consolidation.rs": """
pub struct Box { v: u8 }
impl Box {
    pub fn dead_method(&self) -> u8 { self.v }
    pub fn live_method(&self) -> u8 { self.live_helper() }
    fn live_helper(&self) -> u8 { 1 }
}
pub fn driver(b: &Box) -> u8 { b.live_method() }
""",
    # `impl Trait for T` 的方法由 trait 派发 ⇒ 不该报（否则 `fn default()` 这类
    # 会全仓刷假阳性，门就没人敢用了）。
    "neotrix-core/src/nt_method_trait.rs": """
pub trait Speak { fn speak(&self) -> u8; }
pub struct Dog;
impl Speak for Dog { fn speak(&self) -> u8 { 7 } }
""",
}


def run_selftest() -> int:
    """证明本门能失败：夹具里的死函数/死方法必须被报出，且不误报未受盯模块与 trait 方法。"""
    units = collect(SELFTEST_FILES)
    called: set[str] = set()
    for u in units:
        called |= u.calls
        called |= u.method_calls
    reported = [
        u.name
        for u in units
        if Path(u.path).stem in WATCHED_MODULES
        and not u.in_trait_impl
        and u.name not in called
    ]
    problems = []
    if "definitely_dead_helper" not in reported:
        problems.append("受盯模块里的死函数未被报出 => 门存在漏报")
    if "dead_but_unwatched" in reported:
        problems.append("未受盯模块被误报 => 门噪声过大")
    if "called_helper" in reported:
        problems.append("有调用方的函数被误报 => 门逻辑异常")
    # 方法三态（判据改动的变异证据）
    if "dead_method" not in reported:
        problems.append("受盯模块里的**死方法**未被报出 => 方法判据不存在/失效")
    if "live_method" in reported:
        problems.append("有调用方的**活方法**被误报 => 方法判据过宽")
    if "live_helper" in reported:
        problems.append("同文件内被调用的私有方法被误报 => 方法判据过宽")
    if "speak" in reported:
        problems.append("`impl Trait for T` 的方法被误报 => 假阳性会淹没真阳性")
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
    # 方法调用并入本集合：2026-10-12 之前**只并 `calls`**，而 `CALL_RE` 排除前置
    # `.` ⇒ 方法调用整类不可见 ⇒ 「impl 写的能力」对活性门结构性隐形
    # （实测 dream_consolidation 650 行生产零调用而门报 PASS）。
    called: set[str] = set()
    for u in units:
        called |= u.calls
        called |= u.method_calls

    prefix = "[liveness]"
    violations: list[tuple[str, str]] = []
    allowed: list[tuple[str, str]] = []
    for u in units:
        mod = Path(u.path).stem
        if mod not in WATCHED_MODULES:
            continue
        # `impl Trait for T` 的方法由 trait 派发，裸名判「零调用」是假阳性 ⇒ 放行。
        if u.in_trait_impl:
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
            print(f"{prefix} PASS —— 受盯模块的 pub fn 均有生产调用方（或已登记豁免）；绝对判据，无基线")
    else:
        print(f"{prefix} PASS —— 受盯模块的 pub fn 均有生产调用方（或已登记豁免）；绝对判据，无基线")

    for name, why in sorted(allowed):
        print(f"{prefix}   = 已登记豁免 {name}：{why}")
    print(f"{prefix} 边界：只看本仓两 crate、静态按名匹配；间接调用不可见（见文件头）")
    return 1 if violations else 0


if __name__ == "__main__":
    sys.exit(main())
