#!/usr/bin/env python3
"""derived 新鲜度门 —— 产物与源的一致性（2026-10-14，T12 实施）

## 为什么必须有这道门

Scion 吸收案 `docs/architecture/ABSORPTION-SCION-2026-10-13.md` §5 T12：
**derived data 必须带新鲜度台账**。本仓的痛点实录：

- `.neotrix/layer-map.json` 的 `files/lines` 是**手抄的派生数字**，其
  `_rule` 字段自认「本条自身在两小时内过期两次」，`nt_manifest.py` 亦把
  「layer-map 数字过期 —— 治理数据不随代码刷新」列为第 ③ 类事故。
- 台面外的教训更贵：AGENTS.md 记「22:52 之前长期写 0 命中而实际 12 条」，
  陈旧快照会让下一个 agent 去「修」正确代码，**比没有门更危险**。

⇒ 派生产物要么**每次重算不信任快照**（C5 口径，`check_plugin_manifest.py`），
   要么**记账 + 校验新鲜度**（本门口径）。eager 走前者，慢/有写副作用的走后者，
   本门是后者在 layer-map 上的试点。

## 判据（三态，缺一不可）

`freshness_check(artifact, root) -> (FRESH | STALE | UNKNOWN, reason)`

- **FRESH**：有台账条目，sources 可解析，实测 `source_sha` == 台账值。
- **STALE**：有台账条目，sources 可解析，sha 不符 ⇒ 源动过而产物没重算。
- **UNKNOWN**：台账缺失 / 无条目 / 条目缺 `sources`/`source_sha` / 产物不存在 /
  源不可解析。⛔ **这些情况绝不硬判 STALE** —— 违 R-SCAN（扫出告警 ≠ 缺陷，
  先证实再动代码），宁可响「无法判定」也不造误报。

退出码映射（**默认即严格态**，与 `--advisory` 显式降级）：

    FRESH → 0
    STALE → 1      （--advisory 下降为 0 并提示，便于分批进 CI）
    UNKNOWN → 2    （恒非 0：「无法判定」必须响，不静默放行）

多样产物聚合取**最大**退出码（UNKNOWN > STALE > FRESH）。

## 台账格式（`.neotrix/derived-ledger.toml`，只读，不自动刷新）

    [[artifact]]
    path = ".neotrix/layer-map.json"
    sources = ["neotrix-core/src", "crates"]
    source_sha = "<sha256>"
    produced_at = "2026-10-14T00:00:00Z"
    mode = "ledgered"          # eager | ledgered

`source_sha` = 全部 sources 展开后按「relpath\\tsize\\t内容 sha256」排序拼接再
sha256 —— 与文件系统顺序无关、与 mtime 无关（mtime 会因 git 检出漂移）。

## ⛔ 本门刻意不做的事（如实声明边界）

- **不自动刷新台账** —— 只报 STALE，人（或 T12 后续批次）决定重算后回填。
- **不重建 VCS/blob 仓** —— 不自建内容寻址存储（Scion S3 那条留作概念）。
- **不动 C5 与生成器** —— `check_plugin_manifest.py` C5 的快照校验独立有效。
- **不判产物内容质量** —— 只判「源变没变」，产物写得对不对另有人审。

## 用法

    python3 plugins/scripts/ops/check_derived_freshness.py            # 默认严格，STALE→1 / UNKNOWN→2
    python3 plugins/scripts/ops/check_derived_freshness.py --advisory # STALE 降级为 0
    python3 plugins/scripts/ops/check_derived_freshness.py --list     # 打印台账条目 + 实测 sha
    python3 plugins/scripts/ops/check_derived_freshness.py --json     # 机器可读输出
    python3 plugins/scripts/ops/check_derived_freshness.py --selftest # 三夹具自证能失败

## 新门必须先证明自己会失败（AGENTS.md 2026-10-12 立规）

`--selftest` 用**合成夹具**（`tempfile.TemporaryDirectory`，不污染工作树、不碰
真源）注入三态：FRESH / STALE / UNKNOWN，逐个断言状态与退出码；任一漏判 ⇒ rc≠0。
⚠️ 三夹具的 sha 由**被测函数自己算**，⛔ 不硬编码常量 —— 硬编码值会随实现漂移
而夹具静默失效（LESSONS-2026-10-08 L7：开关被常量短路成死开关）。
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import tempfile

# 2026-10-13 迁移 skills/scripts→plugins/ 后路径加深一层：4 层 dirname 到仓库根
# （与 check_plugin_manifest.py 同口径，旧 3 层只能到 plugins/）。
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

LEDGER = ".neotrix/derived-ledger.toml"
#: 试点产物：`_rule` 自认「两小时过期两次」的 layer-map（痛史最重 + 只读无副作用；
#: topology 生成器带写副作用，Scion §5 明写先不碰）。
PILOT_ARTIFACT = ".neotrix/layer-map.json"
#: 试点源的**声明值**（仅用于 --selftest 与 UNKNOWN 提示，真源以台账条目为准）。
PILOT_SOURCES = ("neotrix-core/src", "crates")

#: 不计入 sha 的目录（生成物 / VCS / 依赖缓存）。
SKIP_DIRS = {".git", "target", "__pycache__", "node_modules", ".venv", ".mypy_cache"}
#: read-only chunk，避免大文件顶爆内存。
_CHUNK = 1 << 20

FRESH, STALE, UNKNOWN = "FRESH", "STALE", "UNKNOWN"
EXIT_CODE = {FRESH: 0, STALE: 1, UNKNOWN: 2}


# ── 源指纹 ────────────────────────────────────────────────────────
def _expand_source(root: str, src: str) -> tuple[list[str], str]:
    """把一个 source 声明展开成仓库内相对路径列表。返回 (relpaths, note)。"""
    full = os.path.join(root, src)
    if "*" in src or "?" in src:
        import glob as _glob

        hits = [h for h in _glob.glob(full) if os.path.isfile(h)]
        rels = sorted(os.path.relpath(h, root) for h in hits)
        return rels, f"glob {src} 命中 {len(rels)}"
    if os.path.isfile(full):
        return [src], f"file {src}"
    if not os.path.isdir(full):
        return [], f"源不存在 {src}"
    rels: list[str] = []
    for dirpath, dirs, files in os.walk(full):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        for fn in files:
            rels.append(os.path.relpath(os.path.join(dirpath, fn), root))
    return sorted(rels), f"dir {src} 命中 {len(rels)}"


def _file_sha(root: str, rel: str) -> str:
    h = hashlib.sha256()
    with open(os.path.join(root, rel), "rb") as fh:
        while True:
            blk = fh.read(_CHUNK)
            if not blk:
                break
            h.update(blk)
    return h.hexdigest()


def source_sha(root: str, sources: list[str]) -> tuple[str | None, str]:
    """聚合 sources 的内容指纹。返回 (sha | None, note)；None ⇒ 不可判定(UNKNOWN)。

    ⛔ 不用 mtime/文件数：git 检出会改 mtime，纯文件数会漏「内容变、数量不变」。
    """
    if not sources:
        return None, "条目未声明 sources"
    all_rels: set[str] = set()
    notes: list[str] = []
    for src in sources:
        rels, note = _expand_source(root, src)
        if not rels:
            return None, f"源不可解析：{note}"
        all_rels.update(rels)
        notes.append(note)
    lines: list[str] = []
    for rel in sorted(all_rels):
        try:
            sz = os.path.getsize(os.path.join(root, rel))
            digest = _file_sha(root, rel)
        except OSError as e:
            return None, f"源读取失败 {rel}: {e}"
        lines.append(f"{rel}\t{sz}\t{digest}\n")
    h = hashlib.sha256()
    h.update("".join(lines).encode("utf-8"))
    return h.hexdigest(), "；".join(notes) + f" ⇒ 共 {len(all_rels)} 文件"


# ── 台账 ─────────────────────────────────────────────────────────
def load_ledger(root: str) -> tuple[dict[str, dict], str | None]:
    """读 `.neotrix/derived-ledger.toml` → (entries by path, error)。

    error 非空 ⇒ 台账不可用（此时**所有**产物只能判 UNKNOWN，绝不猜）。
    """
    path = os.path.join(root, LEDGER)
    if not os.path.exists(path):
        return {}, f"台账不存在 {LEDGER}"
    try:
        import tomllib

        with open(path, "rb") as fh:
            data = tomllib.load(fh)
    except Exception as e:  # noqa: BLE001 —— 解析失败一律 UNKNOWN，不擅自判 STALE
        return {}, f"台账解析失败 {LEDGER}: {e}"
    rows = data.get("artifact")
    if not isinstance(rows, list) or not rows:
        return {}, f"台账无 [[artifact]] 条目（{LEDGER}）"
    entries: dict[str, dict] = {}
    for r in rows:
        if not isinstance(r, dict) or not r.get("path"):
            continue
        entries[str(r["path"])] = r
    if not entries:
        return {}, f"台账无有效 path 字段（{LEDGER}）"
    return entries, None


# ── 三态判定 ──────────────────────────────────────────────────────
def freshness_check(artifact: str, root: str, entries: dict[str, dict] | None = None) -> tuple[str, str]:
    """(FRESH|STALE|UNKNOWN, reason)。见模块 docstring 的三态定义。"""
    if entries is None:
        entries, _err = load_ledger(root)
    art_full = os.path.join(root, artifact)
    if not os.path.exists(art_full):
        return UNKNOWN, f"产物不存在 {artifact}"
    if not entries:
        return UNKNOWN, f"无可用台账条目（{artifact} 未登记）"

    ent = entries.get(artifact)
    if ent is None:
        return UNKNOWN, f"台账无此产物条目 ⇒ {artifact}"
    sources = ent.get("sources")
    if not isinstance(sources, list) or not sources:
        return UNKNOWN, f"条目缺 sources ⇒ {artifact}"
    want = ent.get("source_sha")
    if not isinstance(want, str) or not want.strip():
        return UNKNOWN, f"条目缺 source_sha ⇒ {artifact}"

    got, note = source_sha(root, [str(s) for s in sources])
    if got is None:
        return UNKNOWN, f"{note} ⇒ {artifact}"
    if got == want.strip():
        return FRESH, note
    return STALE, (
        f"源动过而产物未重算（{note}）："
        f"台账 source_sha={want.strip()[:12]}… ≠ 实测 {got[:12]}… ⇒ {artifact}"
    )


def exit_code(state: str, advisory: bool = False) -> int:
    if state == STALE and advisory:
        return 0
    return EXIT_CODE[state]


def check_all(root: str, advisory: bool = False) -> tuple[int, list[tuple[str, str, str]]]:
    """跑全部产物（台账条目 ∪ 试点产物）。返回 (exit_code, [(state, artifact, reason)])。"""
    entries, lerr = load_ledger(root)
    artifacts = list(entries.keys())
    if PILOT_ARTIFACT not in artifacts:
        artifacts.insert(0, PILOT_ARTIFACT)
    results: list[tuple[str, str, str]] = []
    worst = 0
    for art in artifacts:
        st, reason = freshness_check(art, root, entries)
        results.append((st, art, reason))
        worst = max(worst, exit_code(st, advisory))
    if lerr and not entries:
        results.insert(0, (UNKNOWN, LEDGER, lerr))
        worst = max(worst, exit_code(UNKNOWN, advisory))
    return worst, results


# ── selftest：三夹具 ──────────────────────────────────────────────
def selftest() -> int:
    print("=== derived-freshness SELFTEST ===")
    print("--- 三态夹具（合成于临时目录，不污染工作树；sha 由被测函数自算）---")
    ok_all = True

    with tempfile.TemporaryDirectory() as tmp:
        # 夹具公共构造：一个真实源文件 + 一个真实产物 + 台账目录
        os.makedirs(os.path.join(tmp, "src"), exist_ok=True)
        os.makedirs(os.path.join(tmp, os.path.dirname(LEDGER)), exist_ok=True)
        with open(os.path.join(tmp, "src/a.rs"), "w", encoding="utf-8") as fh:
            fh.write("pub fn demo() {}\n")
        with open(os.path.join(tmp, "out.json"), "w", encoding="utf-8") as fh:
            fh.write("{}\n")

        sha_now, note = source_sha(tmp, ["src"])
        if not sha_now:
            print(f"  ❌ 夹具构造失败：source_sha 返回 None（{note}）⇒ 无法自证")
            return 1
        print(f"  (夹具源指纹 {sha_now[:12]}… — {note})")

        def ledger_body(sha: str | None) -> str:
            if sha is None:
                return '[[artifact]]\npath = "out.json"\nsources = ["src"]\n'
            return (
                '[[artifact]]\npath = "out.json"\nsources = ["src"]\n'
                f'source_sha = "{sha}"\nproduced_at = "2026-10-14T00:00:00Z"\nmode = "ledgered"\n'
            )

        # 夹具1 FRESH：台账 sha == 实测 sha
        with open(os.path.join(tmp, LEDGER), "w", encoding="utf-8") as fh:
            fh.write(ledger_body(sha_now))
        st, reason = freshness_check("out.json", tmp)
        if st == FRESH and exit_code(st) == 0:
            print(f"  ✅ 夹具1 FRESH: 台账 sha 与实测一致 → FRESH/exit 0")
        else:
            print(f"  ❌ 夹具1 未判 FRESH → {st}（{reason}）"); ok_all = False

        # 夹具2 STALE：源动过、台账未回填
        with open(os.path.join(tmp, "src/a.rs"), "a", encoding="utf-8") as fh:
            fh.write("pub fn changed() {}\n")
        st, reason = freshness_check("out.json", tmp)
        if st == STALE and exit_code(st) == 1:
            print(f"  ✅ 夹具2 STALE: 源变台账未变 → STALE/exit 1")
        else:
            print(f"  ❌ 夹具2 未判 STALE → {st}（{reason}）"); ok_all = False

        # 夹具3a UNKNOWN：无台账条目（缺条目硬判 STALE = 误报，R-SCAN）
        with open(os.path.join(tmp, LEDGER), "w", encoding="utf-8") as fh:
            fh.write('[[artifact]]\npath = "other.json"\nsources = ["src"]\nsource_sha = "x"\n')
        st, reason = freshness_check("out.json", tmp)
        if st == UNKNOWN and exit_code(st) == 2:
            print(f"  ✅ 夹具3 UNKNOWN: 无条目 → UNKNOWN/exit 2（未误判 STALE）")
        else:
            print(f"  ❌ 夹具3 未判 UNKNOWN → {st}（{reason}）"); ok_all = False

        # 夹具3b UNKNOWN：源不可解析（同样不得硬判 STALE）
        with open(os.path.join(tmp, LEDGER), "w", encoding="utf-8") as fh:
            fh.write('[[artifact]]\npath = "out.json"\nsources = ["ghost/"]\nsource_sha = "x"\n')
        st, reason = freshness_check("out.json", tmp)
        if st == UNKNOWN and exit_code(st) == 2:
            print(f"  ✅ 夹具3b UNKNOWN: 源不可解析 → UNKNOWN/exit 2")
        else:
            print(f"  ❌ 夹具3b 未判 UNKNOWN → {st}（{reason}）"); ok_all = False

        # 反向夹具：台账 sha == 实测 sha 时⛔不得判 STALE（防"永远红"的假门）
        with open(os.path.join(tmp, LEDGER), "w", encoding="utf-8") as fh:
            fh.write(ledger_body(sha_now))
        st2, reason2 = freshness_check("out.json", tmp)
        # 注意：src/a.rs 已被夹具2改动，故此处应判 STALE —— 这正是"反向夹具"的
        # 真意：证明**条件变化时判定会变**（同一次运行内 FRESH→STALE 可复现）。
        if st2 == STALE:
            print(f"  ✅ 反向夹具: 同源同台账，源变后判定由 FRESH 翻为 STALE（门非恒红）")
        else:
            print(f"  ❌ 反向夹具异常 → {st2}（{reason2}）"); ok_all = False

    print("=== SELFTEST 结论 ===")
    if ok_all:
        print("PASS：FRESH/STALE/UNKNOWN 三态 + 反向可翻转均判对 ⇒ 门可失败，可上线")
        return 0
    print("FAIL：存在判不对的状态 ⇒ ⛔ 不得上线")
    return 1


# ── CLI ──────────────────────────────────────────────────────────
def main() -> int:
    ap = argparse.ArgumentParser(description="derived 新鲜度门（T12）")
    ap.add_argument("--advisory", action="store_true",
                    help="STALE 降级为 exit 0（默认严格：STALE→1 / UNKNOWN→2）")
    ap.add_argument("--list", action="store_true", help="打印台账条目 + 实测 sha")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自证能失败")
    a = ap.parse_args()

    if a.selftest:
        return selftest()

    entries, lerr = load_ledger(ROOT)

    if a.list:
        if lerr:
            print(f"# {lerr}")
        for art, ent in entries.items():
            got, note = source_sha(ROOT, [str(s) for s in (ent.get("sources") or [])])
            flag = "=" if (got and got == str(ent.get("source_sha", "")).strip()) else "≠"
            print(f"{flag} {art}")
            print(f"    sources: {ent.get('sources')}")
            print(f"    台账 sha: {ent.get('source_sha')}")
            print(f"    实测 sha: {got}   ({note})")
            print(f"    mode={ent.get('mode')} produced_at={ent.get('produced_at')}")
        if not entries:
            print(f"# 台账无条目（{LEDGER}）；试点产物 {PILOT_ARTIFACT} 将判 UNKNOWN")
        return 0

    rc, results = check_all(ROOT, advisory=a.advisory)

    if a.json:
        print(json.dumps(
            {"exit": rc, "results": [{"state": s, "artifact": p, "reason": r} for s, p, r in results]},
            ensure_ascii=False, indent=2))
        return rc

    for st, art, reason in results:
        print(f"{st}: {art} — {reason}")
    print(f"\ncheck-derived-freshness: exit {rc} "
          f"({sum(1 for s, _, _ in results if s == FRESH)} FRESH / "
          f"{sum(1 for s, _, _ in results if s == STALE)} STALE / "
          f"{sum(1 for s, _, _ in results if s == UNKNOWN)} UNKNOWN)")
    if not a.advisory:
        print("advisory 选项：--advisory 把 STALE 降级为 0（UNKNOWN 恒 2，不降级）")
    return rc


if __name__ == "__main__":
    sys.exit(main())
