#!/usr/bin/env python3
"""nt_trade_audit_wiring.py — 贸易写端点审计接线门（R10）

判据（单一事实源 = 路由表）：
  server.rs 中以 post/put/delete/patch 注册的 `api::trade_*` handler（= 写端点），
  其 api.rs 函数体内必须出现 `audit_or_warn` 调用；未接线者须带理由列入 ALLOWLIST。
  写端点的判定**不从 handler 命名或调用痕迹推断**（会漂移），而是取路由注册事实
  （方法 + handler 名），与 `openapi_lists_all_trade_routes`（路由↔文档漂移）互补：
  那道门管「加了路由没加文档」，本门管「加了写路由没接线审计」。
  口径 = handler 名 `trade_` 前缀（trade 面命名约定；server.rs 同时注册
  session/agent/permission 等非贸易 handler，不加前缀过滤会把它们混进来）。

防空转（PASS 必须结构上可能失败）：
  ① 路由解析出的每个 handler（含 GET）都必须在 api.rs 定位到 `pub async fn`，
     定位不到 ⇒ 判红（解析口径失效 = 断言失效）；
  ② 必须至少解析出 1 个写端点，且 api.rs 必须存在 `fn audit_or_warn(` 定义，否则判红；
  ③ 注释行/行内注释里的 `audit_or_warn` 不算接线（只认代码文本）；
  ④ allowlist 命中但已接线者 ⇒ advisory（可收窄 allowlist），不算红。

收窄纪律：接线一个 handler 就从 ALLOWLIST 删一行。豁免必须带理由（为什么今天不接）。
首个版本由「跑门 + 逐个人工读 handler 判读写/不写库」生成（2026-10-19，R10）。

--selftest：合成夹具五向自证（全部在内存里，不触碰真实树）：
  1) 活态（接线 + 豁免）⇒ 绿；2) 未接线且未豁免 ⇒ 红且指名；
  3) 已接线被摘掉审计 ⇒ 红且指名（回归方向）；4) 空路由表 ⇒ 红（防空转）；
  5) 路由 handler 在 api.rs 定位不到 ⇒ 红且指名。
  五例全对才 exit 0。gate-registry.tsv 探针直接跑 `bash {GATE} --selftest`。
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SERVER_RS = ROOT / "neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs"
API_RS = ROOT / "neotrix-core/src/l1_action/nt_io/nt_io_web/api.rs"

# ── 豁免名单（未接线但有意如此；理由必填；收窄纪律：接一个删一行）────────────
# 首个版本由「跑门 + 逐个人工读 handler 判读」生成（2026-10-19，R10）。
ALLOWLIST: dict[str, str] = {
    # ── 落库 · 审计域外：P3-3 审计链 scope = 采购链 24 端点 + approvals 门面（已接线 25）。
    #    以下写面未纳入该链；扩展审计面时逐条接线并删豁免 ─────────────────────
    "trade_add_contact": "写客户联系人（add_contact）；客户档案面未纳入审计链",
    "trade_record_interaction": "写客户互动（record_interaction）；客户档案面未纳入",
    "trade_create_customer": "写客户档案（upsert_customer）；客户档案面未纳入",
    "trade_create_order": "写订单（upsert_order_json，/v1/trade/orders）；订单面未纳入",
    "trade_create_shipment": "写物流单（upsert_shipment）；物流面未纳入",
    "trade_add_shipment_event": "写物流事件（add_shipment_event）；物流面未纳入",
    "trade_cancel_shipment": "写物流取消（cancel_shipment）；物流面未纳入",
    "trade_approve_contract": "写合同审批（upsert_deal）；合同面未纳入",
    "trade_evolution_execute": "写进化执行（upsert_deal）；进化面未纳入",
    # ── 纯计算/预览 · 不触 trade 库（无 State 注入或 _state 未用 ⇒ 结构上不可能写）──
    "trade_create_quote": "纯计算：报价谈判推演（_state 未用）",
    "trade_review_contract": "纯计算：合同评审（_state 未用）",
    "trade_inspection_plan": "纯计算：AQL 抽检计划（无 State 注入）",
    "trade_execute_full_cycle": "纯计算：全周期推演（无 State 注入）",
    "trade_evolution_feedback": "纯回执：原样回显（无 State 注入，不落任何存储；日后补持久化须重判）",
    "trade_procurement_strategy_feedback": "构造进化提案后回执（无 State 注入；日后接引擎持久化须重判）",
    "trade_settlement_preview": "纯预览：只读 list_payments（取锁只读）",
}

FN_RE = re.compile(r"^pub async fn (\w+)\(", re.M)
BOUND_RE = re.compile(
    r"^(?:pub |fn |struct |enum |impl |const |static |use |mod |type |trait"
    r"|macro_rules!|#\[)",
    re.M,
)
ROUTE_RE = re.compile(r"\b(post|put|delete|patch|get)\(api::(\w+)\)")
AUDIT_FN_RE = re.compile(r"\nfn audit_or_warn\(")
WRITE_METHODS = ("post", "put", "delete", "patch")


def parse_routes(server_text: str):
    """路由表 → (writes: name→方法集, reads: 名字集)。

    放在行内注释（`//` 后）的示例不算注册（本仓 server.rs 文档块多，防误抓）。
    """
    writes: dict[str, set[str]] = {}
    reads: set[str] = set()
    for m in ROUTE_RE.finditer(server_text):
        line_start = server_text.rfind("\n", 0, m.start()) + 1
        cmt = server_text.find("//", line_start)
        if cmt != -1 and cmt < m.start():
            continue
        method, name = m.group(1), m.group(2)
        if method == "get":
            reads.add(name)
        else:
            writes.setdefault(name, set()).add(method)
    return writes, reads


def parse_handler_spans(api_text: str):
    """`pub async fn` 名 → (start, end)；end = 之后第一个顶层 item 起点。"""
    starts = [(m.group(1), m.start()) for m in FN_RE.finditer(api_text)]
    bounds = sorted(m.start() for m in BOUND_RE.finditer(api_text))
    spans: dict[str, tuple[int, int]] = {}
    for name, start in starts:
        nxt = next((b for b in bounds if b > start), len(api_text))
        spans[name] = (start, nxt)
    return spans


def body_has_audit(api_text: str, span: tuple[int, int]) -> bool:
    """函数体内是否有**代码**（非注释）形式的 audit_or_warn。"""
    for ln in api_text[span[0] : span[1]].splitlines():
        s = ln.lstrip()
        if s.startswith("//"):
            continue
        idx = ln.find("//")
        code = ln if idx == -1 else ln[:idx]
        if "audit_or_warn" in code:
            return True
    return False


def check(server_text: str, api_text: str, allowlist: dict[str, str]):
    problems: list[str] = []
    writes_all, reads_all = parse_routes(server_text)
    writes = {n: m for n, m in writes_all.items() if n.startswith("trade_")}
    reads = {n for n in reads_all if n.startswith("trade_")}
    if not writes:
        problems.append("路由解析失效：未解析出任何 trade_ 写端点（断言结构上不可能失败 ⇒ 判红）")
    if not AUDIT_FN_RE.search("\n" + api_text):
        problems.append("api.rs 中找不到 `fn audit_or_warn(` 定义（审计机制消失 ⇒ 判红）")
    spans = parse_handler_spans(api_text)
    routed = set(writes) | reads
    unresolved = sorted(n for n in routed if n not in spans)
    if unresolved:
        problems.append("路由 handler 在 api.rs 定位失败: " + ", ".join(unresolved))
    wired, unwired = [], []
    for name in sorted(writes):
        if name in spans and body_has_audit(api_text, spans[name]):
            wired.append(name)
        else:
            unwired.append(name)
    violations = [n for n in unwired if n not in allowlist]
    advisories = [n for n in wired if n in allowlist]
    stale = [n for n in allowlist if n not in writes]
    return {
        "writes": len(writes),
        "wired": wired,
        "unwired": unwired,
        "violations": violations,
        "advisories": advisories,
        "stale": stale,
        "problems": problems,
    }


def report(label: str, res: dict, allowlist: dict[str, str]) -> bool:
    ok = not res["problems"] and not res["violations"]
    print(
        f"[trade-audit-wiring] {label}: 写端点 {res['writes']} / 已接线 "
        f"{len(res['wired'])} / 未接线 {len(res['unwired'])}（豁免 {len(allowlist)}）"
    )
    for p in res["problems"]:
        print(f"  ✗ {p}")
    for n in res["violations"]:
        print(f"  ✗ 未接线且未豁免: {n}")
    for n in res["unwired"]:
        if n in allowlist:
            print(f"  · 豁免: {n} — {allowlist[n]}")
    for n in res["advisories"]:
        print(f"  ! 已接线但仍列豁免（可收窄 ALLOWLIST）: {n}")
    for n in res["stale"]:
        print(f"  ! 豁免名单陈旧（handler 已不存在或不再注册为写端点）: {n}")
    print(f"[trade-audit-wiring] {'PASS' if ok else 'FAIL'}")
    return ok


# ── selftest 夹具（内存文本，不落盘）────────────────────────────────────────
_SERVER_ALIVE = """
        .route("/v1/trade/a", post(api::trade_wired))
        .route("/v1/trade/b", post(api::trade_known))
        .route("/v1/trade/a", get(api::trade_read))
"""
_API_ALIVE = """
fn audit_or_warn(g: &mut G, a: &str, act: &str, t: &str, id: &str) -> Option<W> {
    None
}

pub async fn trade_wired() {
    audit_or_warn(&mut guard, "api", "send", "purchase_order", "1", None);
}

pub async fn trade_known() {
    // 夹具：未接线但豁免
}

pub async fn trade_read() {}
"""
_API_WIRED_LOST = _API_ALIVE.replace(
    '    audit_or_warn(&mut guard, "api", "send", "purchase_order", "1", None);\n', ""
)
_SERVER_AIR = """
        .route("/v1/trade/a", get(api::trade_read))
"""
_SERVER_UNRESOLVED = """
        .route("/v1/trade/a", post(api::trade_missing))
"""


def selftest() -> int:
    cases = []
    # 1) 活态：接线 + 豁免 ⇒ 绿
    r = check(_SERVER_ALIVE, _API_ALIVE, {"trade_known": "夹具理由"})
    cases.append(("活态（接线+豁免）⇒ 绿", not r["problems"] and not r["violations"]))
    # 2) 未接线且未豁免 ⇒ 红且指名
    r = check(_SERVER_ALIVE, _API_ALIVE, {})
    cases.append(
        (
            "未接线未豁免 ⇒ 红且指名 trade_known",
            "trade_known" in r["violations"] and "trade_wired" not in r["violations"],
        )
    )
    # 3) 已接线被摘掉审计 ⇒ 红且指名（回归方向）
    r = check(_SERVER_ALIVE, _API_WIRED_LOST, {"trade_known": "夹具理由"})
    cases.append(("摘掉已接线审计 ⇒ 红且指名 trade_wired", "trade_wired" in r["violations"]))
    # 4) 空路由表 ⇒ 红（防空转）
    r = check(_SERVER_AIR, _API_ALIVE, {})
    cases.append(("空写路由表 ⇒ 红", bool(r["problems"])))
    # 5) 路由 handler 定位不到 ⇒ 红且指名
    r = check(_SERVER_UNRESOLVED, _API_ALIVE, {})
    cases.append(
        (
            "handler 定位失败 ⇒ 红且指名 trade_missing",
            any("trade_missing" in p for p in r["problems"]),
        )
    )
    all_ok = True
    for label, ok in cases:
        print(f"[selftest] {'PASS' if ok else 'FAIL'}: {label}")
        all_ok = all_ok and ok
    print(f"[selftest] {'全对' if all_ok else '有反例未过'}")
    return 0 if all_ok else 1


def main(argv: list[str]) -> int:
    mode = argv[1] if len(argv) > 1 else "--strict"
    if mode == "--selftest":
        return selftest()
    if mode == "--strict":
        server_text = SERVER_RS.read_text(encoding="utf-8")
        api_text = API_RS.read_text(encoding="utf-8")
        res = check(server_text, api_text, ALLOWLIST)
        ok = report("real-tree", res, ALLOWLIST)
        return 0 if ok else 1
    print(
        "用法: check-trade-audit-wiring.sh [--strict|--selftest]",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
