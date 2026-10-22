#!/usr/bin/env python3
"""D2 复用率周报（只读 KB → docs/sessions/report-reuse.md）.

用法: python3 plugins/scripts/ops/nt_reuse_report.py
口径见 docs/plans/2026-09-24-d2-reuse-metric.md §3。
首周基线：helper_use 为空 → reused=0（未知→已知第一步，如实标“未插桩”）。

写出前有**指针自检**（fail-closed）：产物里出现的仓内相对路径指针若不存在 ⇒
拒绝落盘并以非 0 退出码报错点名（判据见下方 PTR_* 常量）。
"""
import datetime
import json
import os
import re
import sqlite3
import sys

KB = "/Users/neo/.neotrix/knowledge.db"
# 仓根（按脚本位置推断）⇒ 产物路径与指针自检都以仓根为基准，不随调用时的 CWD 漂。
ROOT = os.path.abspath(
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..")
)
OUT_REL = "docs/sessions/report-reuse.md"
# 口径文档（产物里以反引号指针引用 ⇒ 自检会验它还在不在）。
SPEC_REL = "docs/plans/2026-09-24-d2-reuse-metric.md"

# ── 写出前指针自检（fail-closed）──────────────────────────────────────────────
# 判据与仓内既有文档指针门（plugins/scripts/ops/nt_doc_pointer_gate.py）同口径：
# 只认「仓内已知顶层目录前缀 + 相对路径 + 文档类扩展名」形态的指针。
# 为什么要有这道自检：本仓已出现过「生成器写死了已搬走的目录层级 ⇒ 每次重建都把
# 死链写进产物，而文档指针门只扫正典文档集 ⇒ 没人发现」（见 nt_topology.py）。
PTR_PREFIXES = (
    "docs/",
    "plugins/",
    "neotrix-core/",
    "crates/",
    "scripts/",
    "config/",
    ".neotrix/",
    ".github/",
    "deploy/",
)
PTR_EXTS = (".md", ".yml", ".yaml", ".json")
BACKTICK_SPAN_RX = re.compile(r"`([^`\n]+)`")
YAML_KEY_RX = re.compile(r"[A-Za-z_][A-Za-z0-9_-]*:")


def _is_repo_pointer(token: str) -> bool:
    """token 是否形如「仓内相对路径指针」。

    判据：含 `/`、以文档类扩展名结尾、以仓内已知顶层目录开头、无空格/通配/锚点。
    ⇒ 散文里的目录名（`docs`）、通配（`docs/*.md`）、外部 URL、历史旧路径
      （`notes/...`）都不算指针，不误判。
    """
    if not token or "/" not in token:
        return False
    if not token.endswith(PTR_EXTS):
        return False
    if not token.startswith(PTR_PREFIXES):
        return False
    if any(ch in token for ch in (" ", "\t", "*", "?", "#", '"', "'", "`", ":", "\\")):
        return False
    if token.startswith("/") or ".." in token.split("/"):
        return False
    return True


def _looks_structured(text: str) -> bool:
    """产物是否是机读产物（JSON 或 YAML）；散文（Markdown）不做结构化解析。"""
    for line in text.splitlines()[:20]:
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        return s.startswith(("{", "[")) or bool(YAML_KEY_RX.match(s))
    return False


def _iter_string_values(text: str) -> list:
    """把产物文本当机读产物解析（JSON 优先，其次 YAML），取出全部字符串值。

    机读产物里的路径指针住在字符串值里（例：`"source": "docs/.../x.md"`）⇒ 必须一并判。
    """
    data = None
    try:
        data = json.loads(text)
    except ValueError:
        if not _looks_structured(text):
            return []
        try:
            import yaml

            data = yaml.safe_load(text)
        except Exception:
            return []
    if not isinstance(data, (dict, list)):
        return []
    out, stack = [], [data]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
        elif isinstance(node, str):
            out.append(node)
    return out


def dead_doc_pointers(text: str, root) -> list:
    """产物文本里**不存在的**仓内相对路径指针（写出前自检用）。

    只认两种形态：
      ① 反引号包住、独占一整段的相对路径（Markdown 产物的主形态）；
      ② 机读产物（JSON/YAML）里独占一个字符串值的相对路径。
    返回死链列表（按出现顺序去重）。
    """
    cands = []
    for m in BACKTICK_SPAN_RX.finditer(text):
        t = m.group(1).strip()
        if _is_repo_pointer(t) and t not in cands:
            cands.append(t)
    for v in _iter_string_values(text):
        t = v.strip()
        if _is_repo_pointer(t) and t not in cands:
            cands.append(t)
    return [p for p in cands if not os.path.exists(os.path.join(root, p))]


def selftest():
    # L1 smoke（2026-10-15 全链路迁移补齐；语义断言为后续 L2 工作）：
    # main 可调用 + 模块加载无异常（能跑到本函数即证接线有效）。
    assert callable(main)
    print("selftest ok: L1 smoke (main 可调用)")
    # L2 指针自检（2026-10-22）：产物里的仓内相对路径指针必须真实存在。
    # 依据：生成器写死了已搬走的目录层级 ⇒ 重建即产出死指针，而文档指针门只扫
    # 正典文档集 ⇒ 生成器回归时没人发现 ⇒ 自检必须 fail-closed。
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        os.makedirs(os.path.join(tmp, "docs", "plans"))
        live = "docs/plans/live.md"
        dead = "docs/plans/gone.md"
        with open(os.path.join(tmp, live), "w") as f:
            f.write("x\n")
        assert dead_doc_pointers(f"见 `{live}`。", tmp) == []
        assert dead_doc_pointers(f"见 `{dead}`。", tmp) == [dead]
        # 对照：不带斜杠的词（散文）与通配不算指针
        assert dead_doc_pointers("见 `docs/plans`。", tmp) == []
        assert dead_doc_pointers("扫 `docs/plans/*.md`。", tmp) == []
        # 机读产物里的路径字符串同样要判
        assert dead_doc_pointers(json.dumps({"source": dead}), tmp) == [dead]
    print("selftest ok: L2 pointer self-check (dead link blocks the write)")


def render_body(today, n_uses, status, reused, created, causal, procedural, exp, rate) -> str:
    """周报正文（确定性：同一批读数 ⇒ 同一份文本）。"""
    return f"""# 复用率周报 — {today}

- helpers 打点数: {n_uses}（{status}）
- 7 天复用数: {reused}
- 持久 helper 存量: {created}（causal_rules={causal} + procedural={procedural}）
- reuse_rate: {rate:.3f}
- experience 池: {exp}

> 口径：reused/created（首周分母为存量，见 `{SPEC_REL}` §3 注记）。
"""


def write_outputs(root, body) -> tuple:
    """写出周报，返回 (已写路径, 死链清单)。

    写出前先做指针自检：产物含死链 ⇒ **不落盘**（fail-closed）⇒ 死链清单非空。
    """
    bad = dead_doc_pointers(body, root)
    if bad:
        print("[reuse] FAIL —— 产物含死链，已拒绝落盘：")
        for p in bad:
            print("  x %s" % p)
        return "", bad
    out_path = os.path.join(root, OUT_REL)
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as fh:
        fh.write(body)
    return OUT_REL, []


def main():
    if "--selftest" in sys.argv:
        selftest()
        return 0
    if not os.path.exists(KB):
        sys.stderr.write(f"BLOCKED —— 找不到知识库 {KB}\n")
        return 2
    c = sqlite3.connect(f"file:{KB}?mode=ro", uri=True)
    q = lambda t: c.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
    causal, procedural, exp = q("causal_rules"), q("procedural_memory"), q("experience")
    uses = c.execute(
        "SELECT key, value FROM kv_store WHERE namespace='helper_use'"
    ).fetchall()
    import time
    now = time.time()
    reused = 0
    for _, v in uses:
        try:
            u = json.loads(v)
            if now - u.get("last_used", 0) < 7 * 86400:
                reused += 1
        except Exception:
            pass
    created = causal + procedural
    rate = (reused / created) if created else 0.0
    today = datetime.date.today().isoformat()
    status = "未插桩（bg loop 常驻后打点）" if not uses else "已打点"
    body = render_body(
        today, len(uses), status, reused, created, causal, procedural, exp, rate
    )
    written, bad = write_outputs(ROOT, body)
    if bad:
        sys.stderr.write("FAIL —— 产物含死链，已拒绝落盘（见上；退出码非 0）\n")
        return 1
    print(f"wrote {written} rate={rate:.3f} n={len(uses)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
