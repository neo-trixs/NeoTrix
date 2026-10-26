#!/usr/bin/env python3
"""贸易域插件装载点门 —— 守住「贸易域以插件形式存在于 NeoTrix」这条声明。

# 为什么必须有这道门

2026-10-21 用户裁定：外贸电商贸易域在 NeoTrix 里**以插件的形式存在**。
落地形式是插件生态的统一模型（`docs/architecture/PLUGIN-ARCH-2026-10-13.md` §三）：

    PluginRecord = {id, kind, source_of_truth, loader, gate}

本仓此前**没有任何一道门**看这件事：贸易域的代码在
`neotrix-core/src/l1_action/nt_act/nt_act_trade/`（L1 进程内模块），
它的能力面在 `crates/nt-core-capability-tree/src/market.rs` 的 `TRADE_MANIFEST`，
装载点是同目录 `tree_dispatch.rs` 的 `ensure_trade_dispatchers` ——
但插件清单 `config/plugin-manifest.toml` 与插件登记表
`plugins/scripts/plugin-registry.tsv` 里**没有它**（实测：两处均无 trade 族/行）。

⇒ 于是「贸易域是插件」这句话当时**没有任何机器可查的凭据**：删掉整个贸易域目录，
`check-plugin-manifest.sh` 仍然全绿。本门把这句话变成可查的声明。

# 判据（全部零假阳性：只读文本与文件存在性，不跑 cargo，避他窗构建冲突）

- T1 载体：贸易域源码目录存在，且含 .rs 文件。
- T2 装载点：`tree_dispatch.rs` 在位，且同时含 `ensure_trade_dispatchers`
  （对外推荐入口）与 `register_tree_dispatchers`（真正的注册体）。
- T3 家族声明：`config/plugin-manifest.toml` 里有 `[family.trade_domain]`
  且 `id = "trade_domain"`（聚合索引里的指针，不是快照正文）。
- T4 登记表：`plugins/scripts/plugin-registry.tsv` 有 `trade_domain` 数据行，
  且 loader 列非空、source_of_truth 列指向的路径真实存在。
- T5 清单与派发器同数：`trade_tool_manifests()` 的条目数必须等于
  `register_tree_dispatchers()` 里注册的对数 —— 两张表并排放在同一个文件里，
  改一张忘另一张就会让「工具清单」与「真正能派发的」分叉（能力面虚标）。
- T6 产品端口（2026-10-21 跨进程接线裁定后新增）：跨进程端口必须在位且**只读** ——
  端口模块在、含 `ProductApi` 与 `get_json`、含两条产品派发器、
  产品工具清单条数 == 产品派发器条数，且端口**没有写方法**
  （`post_json` / `put_json` / `delete_json` 一律不许出现：写要走产品自己的
  业务入口与审计链，旁路写入会绕过它们）。

# 诚实边界（本门刻意不做的事）

- **不查「装载点是否真被调用」**：那是 `check_tool_entrypoints.py` 的反向调用链职责，
  且需判定 `#[cfg(test)]`（文本正则必有假阳性，AGENTS.md R-SCAN-1）。
  本门只保证「声明的锚点在代码里找得到」。
- **不判贸易能力是否有用**：只判「插件这件事的声明与代码一致」。
- **不把「声明但无执行器」判红**：`TRADE_MANIFEST` 里 `DeclaredOnly` / `Scaffold`
  的贸易条目是**如实记录的缺口**，本门打印数量（不静默），但不因此判红 ——
  判红会让「如实标缺口」变成「不敢标缺口」。

# 用法

    python3 plugins/scripts/ops/nt_trade_plugin_wiring.py            # advisory, exit 0
    python3 plugins/scripts/ops/nt_trade_plugin_wiring.py --strict   # 任一失败 exit 1
    python3 plugins/scripts/ops/nt_trade_plugin_wiring.py --list     # 打印逐条判据
    python3 plugins/scripts/ops/nt_trade_plugin_wiring.py --selftest # 合成夹具自证能失败
    python3 plugins/scripts/ops/nt_trade_plugin_wiring.py --root DIR # 指定仓库根（自测用）

# 新门必须先证明自己会失败（AGENTS.md 2026-10-12 立规）

`--selftest` 在 `tempfile.mkdtemp()` 里造合成树，注入五类违规
（缺目录 / 缺装载点 / 缺家族声明 / 登记表 loader 空 / 清单与派发器不同数），
必须**逐类判红**；另有一组活态夹具必须判绿。合成夹具不污染工作树、不碰真源。
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
from pathlib import Path

TRADE_DIR = "neotrix-core/src/l1_action/nt_act/nt_act_trade"
DISPATCH_REL = TRADE_DIR + "/tree_dispatch.rs"
MARKET_REL = "crates/nt-core-capability-tree/src/market.rs"
MANIFEST_REL = "config/plugin-manifest.toml"
REGISTRY_REL = "plugins/scripts/plugin-registry.tsv"
FAMILY_ID = "trade_domain"
REGISTRY_ROW_ID = "trade_domain"
PRODUCT_CLIENT_REL = TRADE_DIR + "/nt_trade_product_client.rs"
PRODUCT_DISPATCHERS = ("dispatch_trade_product_queue", "dispatch_trade_product_customers")
WRITE_METHODS = ("post_json", "put_json", "delete_json", "patch_json")
RUNTIME_MANIFEST_REL = "config/market-manifest.json"


def _read(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def _trade_manifest_block(market_text: str) -> str:
    """取 TRADE_MANIFEST 数组体（从常量名到下一个 `];`）。"""
    m = re.search(r"TRADE_MANIFEST[^=]*=\s*&\[(.*?)\n\];", market_text, re.S)
    return m.group(1) if m else ""


def _tool_manifest_count(dispatch_text: str) -> int:
    """`trade_tool_manifests()` 里的条目数（数 `TradeToolManifest {`）。"""
    m = re.search(r"pub fn trade_tool_manifests\(\).*?\{(.*?)\n\}", dispatch_text, re.S)
    if not m:
        return -1
    return len(re.findall(r"TradeToolManifest\s*\{", m.group(1)))


def _dispatcher_count(dispatch_text: str) -> int:
    """`register_tree_dispatchers()` 里注册的对数（数 `dispatch::DispatchFn` 数组项）。"""
    m = re.search(
        r"pub fn register_tree_dispatchers\(\).*?let pairs\s*:\s*\[\(&str,\s*dispatch::DispatchFn\);\s*(\d+)\]",
        dispatch_text,
        re.S,
    )
    if m:
        return int(m.group(1))
    # 兜底：数 pairs 数组里的元素行（形如 `(_TREE_ID_X, dispatch_y),`）
    m = re.search(r"pub fn register_tree_dispatchers\(\).*?let pairs[^=]*=\s*\[(.*?)\];", dispatch_text, re.S)
    if not m:
        return -1
    return len(re.findall(r"\(\s*_TREE_ID_[A-Z0-9_]+\s*,", m.group(1)))


def _registry_row(registry_text: str, row_id: str) -> list[str] | None:
    for line in registry_text.split("\n"):
        s = line.strip()
        if not s or s.startswith("#") or "\t" not in s:
            continue
        cols = [c.strip() for c in s.split("\t")]
        if cols and cols[0] == row_id:
            cols += [""] * (5 - len(cols))
            return cols[:5]
    return None


def _source_exists(root: Path, source: str) -> bool:
    if not source:
        return False
    if any(ch in source for ch in "*?["):
        import glob

        return len(glob.glob(str(root / source), recursive=True)) > 0
    return (root / source).exists()


def check(root: Path) -> tuple[list[str], list[str]]:
    findings: list[str] = []
    notes: list[str] = []

    trade_dir = root / TRADE_DIR
    dispatch_path = root / DISPATCH_REL
    market_path = root / MARKET_REL
    manifest_path = root / MANIFEST_REL
    registry_path = root / REGISTRY_REL

    # T1 载体
    if not trade_dir.is_dir():
        findings.append(f"T1: 贸易域源码目录不存在 → {TRADE_DIR}")
    else:
        rs = list(trade_dir.glob("*.rs"))
        if not rs:
            findings.append(f"T1: 贸易域源码目录里没有 .rs 文件 → {TRADE_DIR}")
        else:
            notes.append(f"  ok T1 贸易域载体：{len(rs)} 个 .rs 文件")

    # T2 装载点
    dispatch_text = _read(dispatch_path)
    if not dispatch_text:
        findings.append(f"T2: 装载点文件不在位 → {DISPATCH_REL}")
    else:
        missing = [
            name
            for name in ("ensure_trade_dispatchers", "register_tree_dispatchers")
            if f"fn {name}" not in dispatch_text
        ]
        if missing:
            findings.append(f"T2: 装载点缺符号 → {', '.join(missing)}（{DISPATCH_REL}）")
        else:
            notes.append("  ok T2 装载点：ensure_trade_dispatchers + register_tree_dispatchers")

    # T3 家族声明
    manifest_text = _read(manifest_path)
    if not manifest_text:
        findings.append(f"T3: 插件清单不在位 → {MANIFEST_REL}")
    elif f"[family.{FAMILY_ID}]" not in manifest_text:
        findings.append(f"T3: 插件清单里没有 [family.{FAMILY_ID}]（贸易域未被登记为插件族）")
    elif f'id = "{FAMILY_ID}"' not in manifest_text:
        findings.append(f"T3: [family.{FAMILY_ID}] 的 id 不是 \"{FAMILY_ID}\"")
    else:
        notes.append(f"  ok T3 家族声明：[family.{FAMILY_ID}]")

    # T4 登记表
    registry_text = _read(registry_path)
    if not registry_text:
        findings.append(f"T4: 插件登记表不在位 → {REGISTRY_REL}")
    else:
        row = _registry_row(registry_text, REGISTRY_ROW_ID)
        if row is None:
            findings.append(f"T4: 插件登记表里没有 {REGISTRY_ROW_ID} 行")
        else:
            if not row[3]:
                findings.append("T4: 登记行的 loader 列为空（模型的定义：loader 必填）")
            if not _source_exists(root, row[2]):
                findings.append(f"T4: 登记行的 source_of_truth 指向不存在的路径 → {row[2]}")
            if not row[4] or row[4] == "—":
                notes.append("  note T4 登记行未指派门（本门由家族条目的 gate 字段指派）")
            if not findings:
                notes.append(f"  ok T4 登记表行：{row[1]} / loader={row[3]}")

    # T5 清单与派发器同数
    tools = _tool_manifest_count(dispatch_text)
    dispatchers = _dispatcher_count(dispatch_text)
    if tools < 0:
        findings.append("T5: 在装载点里找不到 trade_tool_manifests()（工具清单不可定位）")
    elif dispatchers < 0:
        findings.append("T5: 在装载点里找不到 register_tree_dispatchers() 的注册表（派发器表不可定位）")
    elif tools != dispatchers:
        findings.append(f"T5: 工具清单 {tools} 条 != 派发器 {dispatchers} 个（能力面虚标）")
    else:
        notes.append(f"  ok T5 工具清单与派发器同数：{tools}")

    # T6 产品端口：跨进程接线（只读）在位
    client_text = _read(root / PRODUCT_CLIENT_REL)
    if not client_text:
        findings.append(f"T6: 跨进程端口模块不在位 → {PRODUCT_CLIENT_REL}")
    else:
        missing = [n for n in ("pub struct ProductApi", "fn from_env", "fn get_json") if n not in client_text]
        if missing:
            findings.append(f"T6: 端口缺符号 → {', '.join(missing)}（{PRODUCT_CLIENT_REL}）")
        writers = [m for m in WRITE_METHODS if f"fn {m}" in client_text]
        if writers:
            findings.append(
                f"T6: 端口出现了写方法 → {', '.join(writers)}"
                "（端口只读：写要走产品自己的业务入口与审计链）"
            )
        if not missing and not writers:
            notes.append("  ok T6 端口：ProductApi + get_json，无写方法")

    if dispatch_text:
        missing_dispatchers = [d for d in PRODUCT_DISPATCHERS if f"fn {d}" not in dispatch_text]
        if missing_dispatchers:
            findings.append(
                f"T6: 产品派发器缺符号 → {', '.join(missing_dispatchers)}（{DISPATCH_REL}）"
            )
        else:
            product_tools = len(re.findall(r'name:\s*"trade_product_[a-z_]+"', dispatch_text))
            if product_tools != len(PRODUCT_DISPATCHERS):
                findings.append(
                    f"T6: 产品工具清单 {product_tools} 条 != 产品派发器 {len(PRODUCT_DISPATCHERS)} 个"
                )
            else:
                notes.append(f"  ok T6 产品派发器与产品工具清单同数：{product_tools}")

    # 诚实报告：声明但无执行器的贸易能力（不判红）
    market_text = _read(market_path)
    block = _trade_manifest_block(market_text)
    compiled_triple: tuple[int, int, int] | None = None
    if block:
        declared = len(re.findall(r'executability:\s*Executability::DeclaredOnly', block))
        scaffold = len(re.findall(r'executability:\s*Executability::Scaffold', block))
        executable = len(re.findall(r'executability:\s*Executability::Executable', block))
        compiled_triple = (executable + declared + scaffold, executable, declared + scaffold)
        notes.append(
            f"  note 贸易能力声明（编译期清单）：可执行 {executable} / 仅声明 {declared}"
            f" / 脚手架 {scaffold}（仅声明与脚手架是如实记录的缺口，不判红）"
        )
    else:
        notes.append("  note 未在能力市场清单里找到 TRADE_MANIFEST 块（该缺口如实记录）")

    # 运行期清单（**实际服务的那份**）也要报：两侧不同 = 编译期兜底落后的凭据。
    #
    # 2026-10-26：此前这句「与编译期不同」是**无条件**印的 ⇒ 两侧补齐成一致后
    # 仍在说「不同」，属谎报。改为真比较后再措辞。
    runtime_text = _read(root / RUNTIME_MANIFEST_REL)
    if runtime_text:
        try:
            runtime_entries = json.loads(runtime_text)
        except json.JSONDecodeError as error:
            notes.append(f"  note 运行期清单不可解析（{error}）")
        else:
            if isinstance(runtime_entries, list):
                trade_entries = [
                    e
                    for e in runtime_entries
                    if isinstance(e, dict) and "trade" in str(e.get("id", ""))
                ]
                runtime_exec = sum(
                    1 for e in trade_entries if e.get("executability") == "executable"
                )
                runtime_other = len(trade_entries) - runtime_exec
                runtime_triple = (len(trade_entries), runtime_exec, runtime_other)
                if compiled_triple is None:
                    tail = "（编译期清单块没取到 ⇒ 无法比较）"
                elif compiled_triple == runtime_triple:
                    tail = "（与编译期一致，编译期兜底不再落后）"
                else:
                    tail = (
                        f"（与编译期 {compiled_triple[0]} 条/可执行 {compiled_triple[1]} 不同"
                        " = 编译期兜底落后，已记账）"
                    )
                notes.append(
                    f"  note 贸易能力声明（运行期清单，实际服务的那份）：{len(trade_entries)} 条"
                    f"，可执行 {runtime_exec} / 其余 {runtime_other}" + tail
                )

    return findings, notes


_CLIENT_ALIVE = (
    "pub struct ProductApi { base: String }\n"
    "impl ProductApi {\n"
    "    pub fn from_env() -> Result<Self, String> { Ok(Self { base: String::new() }) }\n"
    "    pub async fn get_json(&self, path: &str) -> Result<serde_json::Value, String> { Ok(serde_json::Value::Null) }\n"
    "}\n"
)

_CLIENT_WRITER = _CLIENT_ALIVE + (
    "impl ProductApi {\n"
    "    pub async fn post_json(&self, path: &str) -> Result<serde_json::Value, String> { Ok(serde_json::Value::Null) }\n"
    "}\n"
)


def _write_fixture(
    root: Path,
    *,
    dispatch_body: str,
    manifest_body: str,
    registry_body: str,
    client_body: str = _CLIENT_ALIVE,
) -> None:
    (root / TRADE_DIR).mkdir(parents=True, exist_ok=True)
    (root / TRADE_DIR / "mod.rs").write_text("// fixture\n", encoding="utf-8")
    (root / TRADE_DIR / "tree_dispatch.rs").write_text(dispatch_body, encoding="utf-8")
    (root / TRADE_DIR / "nt_trade_product_client.rs").write_text(client_body, encoding="utf-8")
    (root / "crates/nt-core-capability-tree/src").mkdir(parents=True, exist_ok=True)
    (root / "crates/nt-core-capability-tree/src/market.rs").write_text(
        "pub const TRADE_MANIFEST: &[ManifestEntry] = &[\n"
        "    ManifestEntry { id: \"x\", executability: Executability::Executable },\n"
        "];\n",
        encoding="utf-8",
    )
    (root / "config").mkdir(parents=True, exist_ok=True)
    (root / "config/plugin-manifest.toml").write_text(manifest_body, encoding="utf-8")
    (root / "plugins/scripts").mkdir(parents=True, exist_ok=True)
    (root / REGISTRY_REL).write_text(registry_body, encoding="utf-8")


_DISPATCH_ALIVE = """
pub fn ensure_trade_dispatchers() {
    register_tree_dispatchers();
}
fn dispatch_trade_product_queue() {}
fn dispatch_trade_product_customers() {}
pub fn register_tree_dispatchers() -> Vec<String> {
    let pairs: [(&str, dispatch::DispatchFn); 4] = [
        (_TREE_ID_A, dispatch_a),
        (_TREE_ID_B, dispatch_b),
        (_TREE_ID_PRODUCT_QUEUE, dispatch_trade_product_queue),
        (_TREE_ID_PRODUCT_CUSTOMERS, dispatch_trade_product_customers),
    ];
    let _ = pairs;
    Vec::new()
}
pub fn trade_tool_manifests() -> Vec<TradeToolManifest> {
    vec![
        TradeToolManifest { name: "trade_product_queue", description: "q", capability_id: "q", input_schema: TradeToolSchema::Passthrough("{limit?}") },
        TradeToolManifest { name: "trade_product_customers", description: "c", capability_id: "c", input_schema: TradeToolSchema::Passthrough("{limit?}") },
        TradeToolManifest { name: "a", description: "a", capability_id: "a", input_schema: TradeToolSchema::SelfDescribing("T") },
        TradeToolManifest { name: "b", description: "b", capability_id: "b", input_schema: TradeToolSchema::SelfDescribing("T") },
    ]
}
"""

_DISPATCH_DRIFT = _DISPATCH_ALIVE.replace(
    """        TradeToolManifest { name: "b", description: "b", capability_id: "b", input_schema: TradeToolSchema::SelfDescribing("T") },
""",
    "",
)

_MANIFEST_ALIVE = '[family.trade_domain]\nid = "trade_domain"\n'
_MANIFEST_MISSING = '[family.skills]\nid = "skills"\n'

_REGISTRY_ALIVE = (
    "trade_domain\trust-module\t"
    + TRADE_DIR
    + "/\tbash plugins/scripts/check-trade-plugin-wiring.sh\tplugins/scripts/check-trade-plugin-wiring.sh\n"
)
_REGISTRY_NO_LOADER = (
    "trade_domain\trust-module\t" + TRADE_DIR + "/\t\tplugins/scripts/check-trade-plugin-wiring.sh\n"
)


def selftest() -> int:
    print("=== trade plugin wiring gate SELFTEST ===")
    cases: list[tuple[str, bool, str]] = [
        ("夹具A: 贸易域目录缺失 => T1 判红", False, "no-dir"),
        ("夹具B: 装载点缺 ensure_trade_dispatchers => T2 判红", False, "no-anchor"),
        ("夹具C: 清单里没有 [family.trade_domain] => T3 判红", False, "no-family"),
        ("夹具D: 登记表 loader 列为空 => T4 判红", False, "empty-loader"),
        ("夹具E: 工具清单与派发器不同数 => T5 判红", False, "drift"),
        ("夹具F: 端口出现写方法 => T6 判红", False, "writer"),
        ("夹具G: 活态（一切在位）=> 判绿", True, "alive"),
    ]
    failures = 0
    for title, want_pass, kind in cases:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            if kind == "no-dir":
                _write_fixture(
                    root,
                    dispatch_body=_DISPATCH_ALIVE,
                    manifest_body=_MANIFEST_ALIVE,
                    registry_body=_REGISTRY_ALIVE,
                )
                for p in (root / TRADE_DIR).glob("*.rs"):
                    p.unlink()
                (root / TRADE_DIR).rmdir()
            else:
                dispatch = _DISPATCH_ALIVE
                manifest = _MANIFEST_ALIVE
                registry = _REGISTRY_ALIVE
                if kind == "no-anchor":
                    dispatch = dispatch.replace("pub fn ensure_trade_dispatchers", "pub fn other_thing")
                elif kind == "no-family":
                    manifest = _MANIFEST_MISSING
                elif kind == "empty-loader":
                    registry = _REGISTRY_NO_LOADER
                elif kind == "drift":
                    dispatch = _DISPATCH_DRIFT
                client = _CLIENT_ALIVE
                if kind == "writer":
                    client = _CLIENT_WRITER
                _write_fixture(
                    root,
                    dispatch_body=dispatch,
                    manifest_body=manifest,
                    registry_body=registry,
                    client_body=client,
                )
            findings, _notes = check(root)
            passed = not findings
            ok = passed == want_pass
            if not ok:
                failures += 1
            mark = "ok  " if ok else "FAIL"
            print(f"  {mark} {title}" + ("" if ok else f"  判据输出：{findings}"))
    print(f"=== selftest: {len(cases) - failures}/{len(cases)} 夹具判对 ===")
    return 0 if failures == 0 else 1


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="贸易域插件装载点门")
    ap.add_argument("--strict", action="store_true", help="任一失败 exit 1")
    ap.add_argument("--list", action="store_true", help="打印逐条判据")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证能失败")
    ap.add_argument("--root", default=None, help="仓库根（自测用）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parents[3]
    findings, notes = check(root)
    for note in notes:
        print(note)
    if findings:
        for f in findings:
            print(f"  {f}")
        print(f"nt-trade-plugin-wiring: {len(findings)} finding(s)")
        return 1 if args.strict else 0
    print("nt-trade-plugin-wiring: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
