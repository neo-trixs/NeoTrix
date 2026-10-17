#!/usr/bin/env python3
"""工具执行入口的插件装载门（2026-10-12）—— 拦「接了 ≠ 接入全」这一类缺陷。

# 为什么必须有

2026-10-12 实测：`nt_plugins::init_and_audit` 第一次接进生产时**只接了 `cmd_run`**，
而仓内有 5 个入口同样能走到 `nt_agent::execute_tool`：

| 入口 | 到 execute_tool 的路径 |
|---|---|
| `cmd_run` | `run_local_turn_{stream_,}as` |
| `cmd_print`（`neobot -p`） | `run_local_turn_stream_as` |
| `cmd_routine_sweep` | `sweep_routines → fire → run_local_turn_as` |
| `cmd_channel_once` / `cmd_channel_serve` | `run_once → on_inbound → run_local_turn_cancellable` |
| `run_dialog`（neotrix-core，跨 crate） | `run_local_turn_as` |

漏接的入口里，`nt_plugins::lookup` **恒 miss** ⇒ 模型看到的插件工具全是
`unknown tool`，且**没有任何报错**（静默降级）。这类缺陷的特点是：
**测试全绿也不代表接线存在** —— 没有任何测试断言「入口装载过插件」。

# 本门判据（结构上必须能失败）

**每个能到达 `execute_tool` 的函数，其反向调用链上必须存在一个装载点。**
装载点 = 调用 `init_and_audit` / `load_plugins_reporting_gaps` / `AssemblyAudit::run`
（后者内部经 `nt_surface::assemble_with_plugins` 调 `init`）。

反向链从「跑轮点」往上游走 ⇒ `on_inbound` 本身没有装载点，但它的上游
`cmd_channel_serve` 有 ⇒ 放行；而**任何一条跑轮链的上游都没有装载点** ⇒ 报错。

本门**不检查测试是否通过**（理由同 `check-discarded-inputs.py`：测试全绿无法区分
「接线存在」与「没人测接线」）。它检查的是**接线本身**。

# 已知边界（如实声明，不假装覆盖）

- **只看本仓源码**。仓外 crate 若直接调 `run_local_turn_*`，本门看不见 ⇒
  对外契约靠 `run_local_turn_cancellable` 的文档注释（API 装载契约）。
- **只认名字能静态解析的调用**。经函数指针 / trait 对象间接调用的路径无法追。
  方法跳（`self.foo()` 类）按**唯一方法名**建反向边（2026-10-17），同名不可
  判定时不建边（宁漏不误）。仓内当前无函数指针 / trait 对象派发形态；若将来
  出现，须在本文件登记豁免并写明理由。
- **不做跨 crate 的完整调用图**：`neotrix-core` 与 `neotrix-neobot` 分开扫描，
  仅按函数名匹配。

# 自测（证明本门会红）

`--selftest` 在合成夹具上跑一遍：夹具里放一个**有跑轮、无装载**的入口，
本门必须报红；再放一个有装载的，必须放行。⇒ 门不是恒绿装饰。
2026-10-17 加**方法式调用链**夹具一对（有/无装载各一）：裸名夹具全绿也
暴露不了方法跳盲区——修前该对夹具必红（变异证据），修后正负对照均判对。
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 parents[2] 落到 plugins/，本门曾空转/假绿）
REPO = Path(__file__).resolve().parents[3]

# 跑轮函数：调用它们即代表「本函数（或其下游）会执行工具」。
TURN_FNS = (
    "run_local_turn",
    "run_local_turn_as",
    "run_local_turn_stream",
    "run_local_turn_stream_as",
    "run_local_turn_cancellable",
    "run_local_turn_inner",
)

# 装载函数：调用它们即代表「插件表已装载」。
LOADER_FNS = ("init_and_audit", "load_plugins_reporting_gaps", "AssemblyAudit::run")

# 根调度器豁免：这些函数**本身**不装载，但它们派发的具体命令各自装载。
# 登记即承诺「豁免只对根层成立」—— 新增命令处理器**不在此表**且必须自带装载。
ROOT_EXEMPT: dict[str, str] = {
    "real_main": "neobot CLI 根分发：派发到 cmd_* 处理器，装载点在那里",
    "main": "进程根：同上",
}

# 扫描根（按 crate 分开扫，跨 crate 仅按函数名匹配）。
SCAN_ROOTS = (
    Path("crates/neotrix-neobot/src"),
    Path("neotrix-core/src"),
)

FN_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)")
MOD_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*\{")
IMPL_RE = re.compile(r"^\s*impl\b")
# `impl Trait for Type` —— 由 trait 派发的方法不参与活性判据（见 Unit.in_trait_impl）。
TRAIT_IMPL_RE = re.compile(r"^\s*impl\b.*\bfor\b")
ATTR_TEST_RE = re.compile(r"#\[cfg\(test\)\]|#\[test\]|mod\s+tests?\b")

# 裸调用：不含方法调用（前置 `.` 已被排除）、不含关键字/宏噪声。
# 允许**任意段**限定名：`neotrix_neobot::nt_channel_serve::run_once(` 是三段，
# 只允许一段会整条漏掉（实测 ⇒ on_inbound/run_once 假告警）。
CALL_RE = re.compile(
    r"(?<![A-Za-z0-9_:.])([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)\s*\("
)
# 方法调用：`x.foo(` / `self.foo(`。CALL_RE 故意排除前置 `.`（见上），所以
# **方法调用对裸名识别完全不可见** —— 而 `impl` 块内的能力（整类：把状态机
# 写成方法的记忆/梦境层）就整块落在盲区里。实测 2026-10-12：
# `nt_core_hcube/dream_consolidation.rs`（650 行）生产调用方为零，而活性门
# 因为「方法一律跳过」判它 PASS —— **报 PASS 却结构上不可能失败**。
#
# ⛔ 本组**不并入 `Unit.calls`**：`calls` 参与可达性传播（入口门 edges）与下行
# 装载证据（guarded()），并进去等于给那两个方向加边、可能把 FAIL 悄悄变成
# PASS。方法跳的可见性改走**独立反向边**（analyse()「方法调用反向边」，只进
# reverse；2026-10-17 实测：ACP 链全程点号调用 ⇒ 反向链断裂、装载点在位也
# 判红）。两条判据（入口门 / 活性门）必须各自独立可审计。
# 前置**只排数字**（排掉 `1.5` 这类浮点），不能排字母 —— 否则 `pool.reap()`
# 的前置字符是 `l`，整条被吞，`reap`/`can_spawn`/`is_complete` 这些**确实有
# 生产调用方**的方法会被误报成死的（2026-10-12 实测门自身缺陷，靠 --selftest 抓到）。
METHOD_CALL_RE = re.compile(r"(?<![0-9])\.([A-Za-z_][A-Za-z0-9_]*)\s*\(")

# 泛用名：按**裸名**跨 crate 建边对这类名字不可靠（同名误连会产生假告警），
# 故不参与可达性传播。实测踩过：`load_code_calibration` 调了一个本地叫 `main`
# 的函数 ⇒ 被误判成「可达 turn」。
GENERIC_NAMES = {
    "main", "run", "new", "default", "init", "test", "helper", "from", "into",
    "clone", "drop", "next", "iter", "map", "collect", "super", "self", "Self",
}

CALL_NOISE = {
    "if", "for", "while", "match", "return", "fn", "let", "move", "loop", "else",
    "unsafe", "await", "as", "in", "impl", "use", "mod", "struct", "enum",
    "println", "eprintln", "format", "vec", "write", "writeln", "panic",
    "assert", "assert_eq", "assert_ne", "log", "warn", "info", "debug", "error", "trace",
}


class Unit:
    """一个函数（按文件 + 名字定位）。"""

    __slots__ = ("path", "name", "crate", "calls", "test_only", "is_method",
                 "in_trait_impl", "method_calls")

    def __init__(self, path: str, name: str, crate: str, test_only: bool,
                 is_method: bool = False, in_trait_impl: bool = False):
        self.path = path
        self.name = name
        self.crate = crate
        self.calls: set[str] = set()
        self.test_only = test_only
        # impl 块内的 fn 是**方法**：调用形态是 `x.foo()`，点号语法不被
        # 裸名调用识别捕获 ⇒ 零调用对方法是假阳性（实测 is_complete /
        # reap / admit 全是这类）。
        # ⇒ 活性门改为「按 `method_calls` 判方法」而不是「跳过方法」
        # （2026-10-12：跳过 = 整类方法型能力结构性不可见，见 METHOD_CALL_RE）。
        self.is_method = is_method
        # `impl Trait for T` 内的 fn 由 trait 派发，按裸名判「零调用」是假阳性
        # （`fn default()` 实际由 `Default::default()` 调到，名字对不上）⇒
        # 活性门只审**固有方法**。
        self.in_trait_impl = in_trait_impl
        self.method_calls: set[str] = set()

    def __repr__(self) -> str:  # pragma: no cover - 调试用
        return f"{self.path}::{self.name}"


def _brace_delta(line: str) -> int:
    return line.count("{") - line.count("}")


def parse_file(path: Path, text: str, crate: str) -> list[Unit]:
    """把一个 .rs 解析成函数单元：名字 / 调用集 / 是否测试代码。"""
    lines = text.splitlines()
    units: list[Unit] = []

    # 先算「测试模块」覆盖的行号区间（含 #[cfg(test)] 的 mod 体）。
    test_lines: set[int] = set()
    i = 0
    while i < len(lines):
        m = MOD_RE.match(lines[i])
        if m and i + 1 < len(lines) and ATTR_TEST_RE.search(lines[i + 1] + lines[i + 2] if i + 2 <= len(lines) else lines[i + 1]):
            depth = 0
            j = i
            started = False
            while j < len(lines):
                depth += _brace_delta(lines[j])
                if "{" in lines[j]:
                    started = True
                if started and depth <= 0:
                    break
                j += 1
            test_lines.update(range(i, min(j + 1, len(lines))))
            i = j
        i += 1
    # 文件尾部整块 #[cfg(test)]（本仓主流写法：mod tests 在文件末）
    for idx, line in enumerate(lines):
        if ATTR_TEST_RE.search(line) and idx not in test_lines:
            # 从该行到文件末都算测试（保守：宁可少报也不误报）
            test_lines.update(range(idx, len(lines)))
            break

    cur: Unit | None = None
    depth = 0
    fn_depth = 0
    impl_depth = 10**9  # 文件开头不在任何 impl 内
    in_trait_impl = False
    for idx, raw in enumerate(lines):
        line = raw.split("//", 1)[0]
        is_test = idx in test_lines

        m = MOD_RE.match(line)
        if m:
            depth += _brace_delta(line)
            continue
        if IMPL_RE.match(line) and not is_test:
            impl_depth = depth + _brace_delta(line)
            in_trait_impl = bool(TRAIT_IMPL_RE.match(line))
            depth += _brace_delta(line)
            continue
        m = FN_RE.match(line)
        if m and not is_test:
            name = m.group(1)
            cur = Unit(str(path), name, crate, False, depth >= impl_depth,
                       depth >= impl_depth and in_trait_impl)
            fn_depth = depth + _brace_delta(line)
            # 单行函数体（`pub fn f() -> u8 { g() }`）的调用在**定义行上**，
            # 不扫就会漏 ⇒ 活性门会把活函数判成死的。⛔ 排除函数自身名，
            # 否则每个函数都「自调用」，什么都是活的（假阴性）。
            for called in CALL_RE.findall(line):
                if called not in CALL_NOISE and called != name:
                    cur.calls.add(called)
                    if "::" in called:
                        cur.calls.add(called.rsplit("::", 1)[1])
            for mname in METHOD_CALL_RE.findall(line):
                if mname not in CALL_NOISE and mname != name:
                    cur.method_calls.add(mname)
            units.append(cur)
            depth += _brace_delta(line)
            continue
        if cur is not None and is_test:
            cur = None
        if cur is not None:
            for name in CALL_RE.findall(line):
                if name in CALL_NOISE:
                    continue
                cur.calls.add(name)
                # 限定名调用（`nt_channel_dispatch::on_inbound(`）额外按**末段**
                # 建边：只按全名建边时，`on_inbound` 的反向链会断（实测假告警）。
                if "::" in name:
                    cur.calls.add(name.rsplit("::", 1)[1])
            for mname in METHOD_CALL_RE.findall(line):
                if mname not in CALL_NOISE and mname != cur.name:
                    cur.method_calls.add(mname)
        depth += _brace_delta(line)
        if depth < fn_depth:
            cur = None
    return units


def crate_of(rel_path: str) -> str:
    if rel_path.startswith("crates/neotrix-neobot/"):
        return "neobot"
    if rel_path.startswith("neotrix-core/"):
        return "core"
    return "other"


def collect(files: dict[str, str]) -> list[Unit]:
    units: list[Unit] = []
    for path, text in sorted(files.items()):
        units.extend(parse_file(Path(path), text, crate_of(path)))
    return units


def analyse(units: list[Unit]) -> tuple[list[Unit], list[Unit]]:
    """返回 (未覆盖的跑轮点, 已覆盖的跑轮点)。

    节点身份 = **每个函数定义自己**（下标），⛔ 不按裸名共享：core 的
    `run_experiment` 曾因为调用了同名的 core `run_once`，而后者与 neobot 的
    `run_once` 共用名字索引，继承了后者的「可达 turn」身份 ⇒ 假告警。
    """
    idx = {u: i for i, u in enumerate(units)}
    defs: dict[str, list[Unit]] = {}
    for u in units:
        defs.setdefault(u.name, []).append(u)

    def resolve(u: Unit, callee: str) -> Unit | None:
        """把 `u` 里的裸名调用解析到唯一定义；不可靠时返回 None（不建边）。

        顺序很重要：**同 crate 优先**。`run_once` 在 neobot 与 core 各有一个定义，
        但对 neobot 里的调用方而言，neobot 那个才是对的。
        """
        cands = defs.get(callee, [])
        if not cands:
            return None
        same_crate = [c for c in cands if c.crate == u.crate]
        if len(same_crate) == 1:
            return same_crate[0]
        if len(same_crate) > 1:
            same_file = [c for c in same_crate if c.path == u.path]
            return same_file[0] if len(same_file) == 1 else None
        cross = [c for c in cands if c.crate != u.crate]
        if len(cross) == 1 and callee in TURN_FNS:
            return cross[0]
        return None

    loaders = {idx[u] for u in units if any(c in LOADER_FNS for c in u.calls)}
    edges: dict[int, set[int]] = {}
    reverse: dict[int, set[int]] = {}
    for u in units:
        for callee in u.calls:
            if callee in GENERIC_NAMES or callee in CALL_NOISE:
                continue
            target = resolve(u, callee)
            if target is None or target.name in GENERIC_NAMES:
                continue
            edges.setdefault(idx[u], set()).add(idx[target])
            reverse.setdefault(idx[target], set()).add(idx[u])

    # ── 方法调用反向边（2026-10-17 修）──────────────────────────────────
    # 背景（ACP 实测形态）：`cmd_acp →(裸) serve_stdio →(var.)→
    # run_prompt_blocking →(self.)→ run_turn_inner` 全程点号调用；方法调用被
    # CALL_RE 排除（见 METHOD_CALL_RE 注）⇒ 反向链在每个方法跳断裂、
    # `run_turn_inner` 结构性判红，而上游装载点（`cmd_acp` 的
    # `load_plugins_reporting_gaps`）其实在位。⇒ covered() 的上游攀爬需要方法边。
    # 认可范围（保守，防假 PASS）：
    #   ① 只进 reverse（作「上游装载证据」），不进 edges —— edges 喂可达性传播
    #      与 guarded()（下行装载证据）；不并入的理由同 2026-10-12 注。
    #   ② 名字解析必须无歧义（全树唯一，或同 crate 唯一）才建边 —— 同名误连会
    #      把不相干调用方接成「装载过的上游」。
    #   ③ 方法语法只命中方法定义（is_method）—— 自由函数同名不算数。
    def resolve_method(u: Unit, mname: str) -> Unit | None:
        cands = [c for c in defs.get(mname, []) if c.is_method]
        if not cands:
            return None
        if len(cands) == 1:
            return cands[0]
        same_crate = [c for c in cands if c.crate == u.crate]
        return same_crate[0] if len(same_crate) == 1 else None

    for u in units:
        for mname in u.method_calls:
            if mname in GENERIC_NAMES or mname in CALL_NOISE:
                continue
            target = resolve_method(u, mname)
            if target is None or target.name in GENERIC_NAMES:
                continue
            reverse.setdefault(idx[target], set()).add(idx[u])

    # 「可达 turn」**向下**传播到定点。必须是传播：否则新增一个「直调
    # on_inbound 却不装载」的入口会漏报（on_inbound 已被别的装载点覆盖着）。
    reach = {idx[u] for u in units if any(c in TURN_FNS for c in u.calls)}
    changed = True
    while changed:
        changed = False
        for u in units:
            if u.name in ROOT_EXEMPT or u.name in GENERIC_NAMES:
                continue  # 根/泛用名不作可达性证据
            if idx[u] not in reach and any(c in reach for c in edges.get(idx[u], set())):
                reach.add(idx[u])
                changed = True

    def guarded(node: int) -> bool:
        """自身到跑轮点的**下行路径**上是否存在装载点。

        为什么需要这条（2026-10-12 实测假阳性）：`nt_gateway::turn_handler` →
        `stream_turn`（装载在 `stream_turn` 内，跑轮也在其后）⇒ 运行期语义正确，
        但只查「上游装载」会把它误报。判据是「跑轮前是否装载过」，
        ⛔ 不是「装载点在不在调用栈的上方」。
        """
        if node in loaders:
            return True
        if node in _guard_memo:
            return _guard_memo[node]
        _guard_memo[node] = False  # 先占位，断递归自环
        result = any(guarded(c) for c in edges.get(node, set()))
        _guard_memo[node] = result
        return result

    _guard_memo: dict[int, bool] = {}

    def covered(node: int, seen: set[int]) -> bool:
        """反向链上是否存在装载点。

        ⛔ 根豁免**只为「不被报告」**，绝不可作为装载证据：否则 `real_main`
        调用所有 cmd_* 处理器，任何入口都会因它而"已覆盖" ⇒ 门对最该管的
        入口完全失效（实测：摘掉 `cmd_print` 的装载点，门仍 PASS）。
        """
        if node in loaders:
            return True
        if node in seen:
            return False
        if guarded(node):
            return True  # 下行路径上装载过 ⇒ 跑轮前已装载
        if node in seen:
            return False
        seen.add(node)
        for c in sorted(reverse.get(node, set())):
            if units[c].name in ROOT_EXEMPT:
                continue  # 根调度器不构成装载证据
            if covered(c, seen):
                return True
        return False

    ok, bad = [], []
    for node in sorted(reach):
        u = units[node]
        if u.name in ROOT_EXEMPT:
            continue  # 根调度器本身不是「入口」，不报告
        (ok if covered(node, set()) else bad).append(u)
    return bad, ok


def render(bad: list[Unit], ok: list[Unit]) -> None:
    prefix = "[entrypoints]"
    if bad:
        print(f"{prefix} FAIL —— 以下跑轮点的反向链上找不到插件装载点：")
        for u in bad:
            print(f"{prefix}   x {u.path}::{u.name}")
        print(f"{prefix} 修法：调用方先 `nt_plugins::init_and_audit(&cfg.data_dir)`；")
        print(f"{prefix}      装载契约见 `nt_agent::run_local_turn_cancellable` 文档。")
    else:
        print(f"{prefix} PASS —— {len(ok)} 个跑轮点的反向链上均有装载点：")
        for u in ok:
            print(f"{prefix}   + {u.path}::{u.name}")
    print(f"{prefix} 边界：只看本仓源码、按函数名静态匹配（仓外消费者与函数指针不可见，见文件头）")


SELFTEST_FILES = {
    # 夹具 1：有装载点的入口 + 库函数 → 必须放行
    "fixture_ok_entry.rs": """
fn cmd_entry() {
    let cfg = load_config();
    load_plugins_reporting_gaps(&cfg.data_dir);
    dispatch();
}
fn dispatch() {
    on_inbound();
}
fn on_inbound() {
    run_local_turn_cancellable();
}
""",
    # 夹具 2：跑轮点，其上游**无任何装载** → 必须报红
    "fixture_bad_entry.rs": """
fn cmd_entry_no_load() {
    dispatch_no_load();
}
fn dispatch_no_load() {
    run_local_turn_as();
}
""",
    # 夹具 3：**方法式调用链** + 上游装载 → 必须放行（2026-10-17 加）。
    # 形态固化自 ACP 实测链：cmd_acp →(裸) serve_stdio →(var.)→
    # run_prompt_blocking →(self.)→ run_turn_inner。修前：方法调用不建反向边
    # ⇒ 上游装载点不可见 ⇒ 误报（变异证据）。
    "fixture_ok_method_chain.rs": """
struct AgentOk;
impl AgentOk {
    fn turn_m(&self) {
        run_local_turn_cancellable();
    }
    fn prompt_m(&self) {
        self.turn_m();
    }
}
fn serve_m(agent: &AgentOk) {
    agent.prompt_m();
}
fn cmd_entry_method() {
    load_plugins_reporting_gaps();
    serve_m(&AgentOk);
}
""",
    # 夹具 4：方法式调用链 + **无装载** → 必须报红（负对照：防方法边过宽）
    "fixture_bad_method_chain.rs": """
struct AgentNoLoadM;
impl AgentNoLoadM {
    fn turn_x(&self) {
        run_local_turn_as();
    }
    fn prompt_x(&self) {
        self.turn_x();
    }
}
fn serve_x(agent: &AgentNoLoadM) {
    agent.prompt_x();
}
fn cmd_entry_no_load_method() {
    serve_x(&AgentNoLoadM);
}
""",
}


def run_selftest() -> int:
    units = collect(SELFTEST_FILES)
    bad, ok = analyse(units)
    problems = []
    bad_names = {u.name for u in bad}
    ok_names = {u.name for u in ok}
    if "cmd_entry_no_load" not in bad_names:
        problems.append("有跑轮无装载的入口未被报出 => 门存在漏报")
    over = sorted(bad_names & {"cmd_entry", "dispatch", "on_inbound"})
    if over:
        problems.append(f"有装载的链路被误报: {over} => 门过严")
    if "dispatch" not in ok_names:
        problems.append("合法链路未进放行集 => 门逻辑异常")
    # 方法式链夹具（2026-10-17）：修前必红（盲区证明），修后正/负对照均判对
    meth_over = sorted(bad_names & {"turn_m", "prompt_m", "serve_m", "cmd_entry_method"})
    if meth_over:
        problems.append(f"方法式链（有装载）被误报: {meth_over} => 方法跳反向边缺失")
    if "turn_m" not in ok_names:
        problems.append("方法式链（有装载）未进放行集 => 方法跳反向边缺失")
    if "turn_x" not in bad_names:
        problems.append("方法式链（无装载）未被报红 => 方法跳负对照失效")
    if problems:
        print("[entrypoints] SELFTEST FAIL —— 门不能可靠地区分「有装载/无装载」：")
        for p in problems:
            print(f"[entrypoints]   x {p}")
        return 1
    print("[entrypoints] SELFTEST PASS —— 夹具中「有装载」放行、「无装载」报红，门可失败。")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="工具执行入口的插件装载门")
    # --strict 与默认同义（本门缺省即严格：判红 rc=1）。仅为元门口径存在 ——
    # check-*.sh 壳会被 check-gate-satisfiable.sh 以 `bash <gate> --strict` 调用。
    ap.add_argument("--strict", action="store_true", help="兼容元门口径（与默认同义）")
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
            try:
                files[str(p.relative_to(REPO))] = p.read_text(encoding="utf-8", errors="replace")
            except OSError as e:  # pragma: no cover
                print(f"[entrypoints] 读取失败 {p}: {e}", file=sys.stderr)
                return 2

    units = collect(files)
    bad, ok = analyse(units)
    render(bad, ok)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
