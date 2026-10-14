#!/usr/bin/env python3
"""nt_edit_guard.py — 编辑落盘守卫 (根除「报告成功但未落盘」类事故)。

## 要根除的失败模式 (2026-10-12 实测发生)

`rsi_exam.rs`: 编辑工具返回「Edit applied successfully」, 但紧接的
`rg -n "hidden_fraction > 0.0"` **退出码 1 (零匹配)** —— 守卫根本没落盘。
当时无 cargo 在跑、文件内仅一个 `split` 定义 ⇒ 排除编译中间态,
判定为**他窗并发覆盖**。

若无 `cargo test` 兜底, 这处「报告成功但实际未改」会直接流进提交,
而所有外部信号 (工具返回值 / git status / pre-commit 门) 全部显示正常。

## 为什么不做「归属检测」

AGENTS.md 已判定归属**不可自动化**: 实测 8 个近期提交作者全是 `openhands`,
git 元数据分不出窗口 ⇒「这处改动是谁写的」不可判定。
**任何据此的钩子都会退化成「静默通过」的门。** 本门不碰归属。

## 本门做什么 (可判定的那一半)

把「我声明的编辑是否还在」变成**可自动判定**的二值问题:

  claim <file> <marker>...   # 声明: 这些 marker 必须出现在 <file>
  verify <claim-id>          # 校验: marker 缺失 ⇒ 退出码 1

外加可选的漂移检测 (`--watch-mtime`): 记录编辑时刻的 mtime, 之后若文件
被外部改写而 marker 丢失, 报错信息同时给出漂移事实。

## 命令

  claim <file> <marker> [marker...]
      在 .neotrix/edit_claims.json 追加一条 claim (去重同 file+markers)。
  verify [claim-id...]
      不给 id ⇒ 校验全部。任一 claim 的 marker 缺失 ⇒ 退出码 1。
  list
      列出全部 claim 及其状态。
  clear [--done]
      清空 claim 记录 (--done 只删已通过的)。
  --selftest
      合成夹具证明本门**会失败** (死态) 与会通过 (活态)。
      依据 AGENTS.md「新门必须先证明自己会失败」—— 报 PASS 比报东西更危险。

## 退出码

  0 = 全部 claim 的 marker 均在文件中 (含无 claim 的空态)
  1 = 有 claim 的 marker 缺失 (⚠️ 可能被外部覆盖)
  2 = 用法错误
  3 = selftest 失败 (本门自身坏了)
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import tempfile
import time
from pathlib import Path

CLAIMS_FILE = Path(".neotrix") / "edit_claims.json"


def _load() -> list[dict]:
    if not CLAIMS_FILE.exists():
        return []
    try:
        return json.loads(CLAIMS_FILE.read_text())
    except (json.JSONDecodeError, OSError):
        return []


def _save(claims: list[dict]) -> None:
    CLAIMS_FILE.parent.mkdir(parents=True, exist_ok=True)
    CLAIMS_FILE.write_text(json.dumps(claims, ensure_ascii=False, indent=2))


def claim_id(file: str, markers: list[str]) -> str:
    h = hashlib.sha256()
    h.update(file.encode())
    for m in sorted(markers):
        h.update(b"\x00")
        h.update(m.encode())
    return h.hexdigest()[:12]


def _read(path: Path) -> str | None:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return None


def cmd_claim(args) -> int:
    target = Path(args.file)
    if not target.exists():
        print(f"claim: 文件不存在 {target}", file=sys.stderr)
        return 2
    cid = claim_id(str(target), args.marker)
    claims = _load()
    if any(c["id"] == cid for c in claims):
        print(f"claim: 已存在 {cid} ({target}) — 幂等, 不重复记录")
        return 0
    try:
        st = target.stat()
        mtime = st.st_mtime
        size = st.st_size
    except OSError:
        mtime, size = 0.0, 0
    claims.append(
        {
            "id": cid,
            "file": str(target),
            "markers": args.marker,
            "mtime_at_claim": mtime,
            "size_at_claim": size,
            "claimed_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
        }
    )
    _save(claims)
    print(f"claim: {cid} → {target} ({len(args.marker)} marker)")
    return 0


def cmd_verify(args) -> int:
    claims = _load()
    if args.claim:
        wanted = set(args.claim)
        claims = [c for c in claims if c["id"] in wanted]
        found = {c["id"] for c in claims}
        missing_ids = wanted - found
        if missing_ids:
            print(f"verify: 未知 claim id {sorted(missing_ids)}", file=sys.stderr)
            return 2
    if not claims:
        print("verify: 无 claim (空态 = 门通过; 注意空态不具备判别力)")
        return 0

    bad = 0
    for c in claims:
        target = Path(c["file"])
        text = _read(target)
        if text is None:
            print(f"❌ {c['id']} 文件不可读 {target}")
            bad += 1
            continue
        missing = [m for m in c["markers"] if m not in text]
        if not missing:
            drifted = ""
            try:
                st = target.stat()
                if abs(st.st_mtime - c.get("mtime_at_claim", 0)) > 1.0:
                    drifted = " (⚠️ 文件在 claim 后被改写)"
            except OSError:
                pass
            print(f"✅ {c['id']} {target} — {len(c['markers'])} marker 全在{drifted}")
        else:
            bad += 1
            print(f"❌ {c['id']} {target} — 缺失 {len(missing)}/{len(c['markers'])} marker")
            for m in missing[:5]:
                print(f"     缺失: {m!r}")
            print("     ⇒ 编辑可能被外部覆盖, 请重读文件确认后重新施加")
    if bad:
        print(f"\nverify: {bad}/{len(claims)} claim 失败 (门红)")
        return 1
    print(f"\nverify: {len(claims)}/{len(claims)} claim 通过")
    return 0


def cmd_list(args) -> int:
    claims = _load()
    if not claims:
        print("(无 claim)")
        return 0
    for c in claims:
        status = "?"
        text = _read(Path(c["file"]))
        if text is not None:
            status = "PASS" if all(m in text for m in c["markers"]) else "FAIL"
        print(f"{c['id']} [{status}] {c['file']} — {len(c['markers'])} marker ({c['claimed_at']})")
    return 0


def cmd_clear(args) -> int:
    claims = _load()
    if args.done:
        kept = []
        for c in claims:
            text = _read(Path(c["file"]))
            if text is not None and all(m in text for m in c["markers"]):
                continue  # 已通过 ⇒ 删
            kept.append(c)
        claims = kept
    else:
        claims = []
    _save(claims)
    print(f"clear: 剩余 {len(claims)} 条 claim")
    return 0


# ── selftest: 证明本门会失败 ──────────────────────────────────────────────

def _run_real_verify(tmpdir: str, claims: list[dict]) -> int:
    """把 CLAIMS_FILE 指向临时目录, 走**真实 cmd_verify 生产路径**返回退出码。

    关键设计 (变异测试证据): selftest 必须驱动生产代码, 不能内联复制判据 ——
    否则「把判据改成永远通过」的变异打不到 selftest, 门会报 PASS 却
    结构上不可能失败 (2026-10-12 立规: 报 PASS 比报东西更危险)。
    """
    global CLAIMS_FILE
    orig = CLAIMS_FILE
    CLAIMS_FILE = Path(tmpdir) / "edit_claims.json"
    try:
        _save(claims)
        argv_backup = sys.argv
        sys.argv = ["nt_edit_guard.py", "verify"]
        try:
            rc = cmd_verify(argparse.Namespace(claim=[]))
        finally:
            sys.argv = argv_backup
        return rc
    finally:
        CLAIMS_FILE = orig


def _mk_claim(path: Path, markers: list[str]) -> dict:
    return {
        "id": claim_id(str(path), markers),
        "file": str(path),
        "markers": markers,
        "mtime_at_claim": path.stat().st_mtime,
        "size_at_claim": path.stat().st_size,
        "claimed_at": "selftest",
    }


def _t_dead_marker_missing() -> tuple[bool, str]:
    """死态: 文件里没有 marker ⇒ 真实 verify 必须红 (RC=1)。"""
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "a.rs"
        f.write_text("fn main() { /* 没有守卫 */ }\n")
        rc = _run_real_verify(d, [_mk_claim(f, ["GUARD_MARKER_XYZ"])])
        return rc == 1, f"真实 verify 退出码={rc} (期望 1=红)"


def _t_live_marker_present() -> tuple[bool, str]:
    """活态: marker 在 ⇒ 真实 verify 必须绿 (RC=0)。"""
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "b.rs"
        f.write_text("fn main() { GUARD_MARKER_XYZ; }\n")
        rc = _run_real_verify(d, [_mk_claim(f, ["GUARD_MARKER_XYZ"])])
        return rc == 0, f"真实 verify 退出码={rc} (期望 0=绿)"


def _t_dead_real_incident_shape() -> tuple[bool, str]:
    """死态(真实事故形态): 工具报成功但内容被覆盖 ⇒ 真实 verify 必须红。

    复刻 2026-10-12 rsi_exam.rs 事故: 编辑后内容被外部写掉。
    """
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "c.rs"
        f.write_text("let hidden_fraction = 0.25;\n")
        claims = [_mk_claim(f, ["if self.hidden_fraction > 0.0"])]
        # 编辑工具「成功」写入守卫
        f.write_text("let hidden_fraction = 0.25;\nif self.hidden_fraction > 0.0 { /* guard */ }\n")
        # ⬅️ 他窗覆盖: 守卫消失
        f.write_text("let hidden_fraction = 0.25;\n")
        rc = _run_real_verify(d, claims)
        return rc == 1, f"覆盖后真实 verify 退出码={rc} (期望 1=红)"


def _t_empty_state_is_green_but_flagged() -> tuple[bool, str]:
    """活态边界: 无 claim 时 verify 绿 (RC=0) 且提示空态无判别力。"""
    with tempfile.TemporaryDirectory() as d:
        rc = _run_real_verify(d, [])
        return rc == 0, f"空态 verify 退出码={rc} (期望 0=绿)"


def cmd_selftest(args) -> int:
    cases = [
        ("死态: marker 缺失必判红 (走生产路径)", _t_dead_marker_missing),
        ("活态: marker 存在必判绿 (走生产路径)", _t_live_marker_present),
        ("死态(真实事故形态): 覆盖致守卫丢失必检出", _t_dead_real_incident_shape),
        ("活态边界: 空 claim 集判绿", _t_empty_state_is_green_but_flagged),
    ]
    failed = 0
    for name, fn in cases:
        try:
            ok, detail = fn()
        except Exception as e:  # noqa: BLE001
            ok, detail = False, f"异常 {e}"
        mark = "✅" if ok else "❌"
        print(f"{mark} {name} — {detail}")
        if not ok:
            failed += 1
    if failed:
        print(f"\nselftest: {failed}/{len(cases)} 失败 ⇒ 本门不可信")
        return 3
    print(f"\nselftest: {len(cases)}/{len(cases)} 通过 ⇒ 本门可判死/活两态")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="编辑落盘守卫")
    ap.add_argument("--selftest", action="store_true", help="自证本门会失败")
    sub = ap.add_subparsers(dest="cmd")
    p = sub.add_parser("claim")
    p.add_argument("file")
    p.add_argument("marker", nargs="+")
    p2 = sub.add_parser("verify")
    p2.add_argument("claim", nargs="*")
    p3 = sub.add_parser("list")
    p4 = sub.add_parser("clear")
    p4.add_argument("--done", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        return cmd_selftest(args)
    if not args.cmd:
        ap.print_help()
        return 2
    return {
        "claim": cmd_claim,
        "verify": cmd_verify,
        "list": cmd_list,
        "clear": cmd_clear,
    }[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())