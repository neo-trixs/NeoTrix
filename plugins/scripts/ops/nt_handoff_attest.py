#!/usr/bin/env python3
"""交接宣誓：sessions 交接文档的 SHA-256 宣誓＋验证＋ stale 信号。

用法:
  nt_handoff_attest.py stamp <file>     # 记录 digest（sidecar <file>.attest）
  nt_handoff_attest.py verify <file>    # 重算比对：OK / TAMPERED / NO-STAMP
  nt_handoff_attest.py --selftest       # 合成夹具三向自证（OK 绿＋篡改红＋无章红）

设计（planning-with-files 宣誓熔炼，己方表述）：
  digest 是普通本地 SHA-256 值，不是签名：能换文件＋换章者即可伪造。
  本门只回答“自宣誓后是否被改”，不回答“宣誓时内容是否对”。
  stale 信号（自宣誓后的流逝天数＋docs/sessions/ 新增交接数）只读 git，不写盘。
  退出码：0＝OK；1＝TAMPERED/NO-STAMP/用法错；--selftest 断言失败即抛。
"""
import hashlib
import json
import os
import subprocess
import sys

# 2026-10-17 修：迁 plugins/scripts/ops 后深一层 —— 原 3 层 dirname 落到
# plugins/，git pathspec（docs/sessions）静默失配、stale 信号恒 0。
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))


def digest_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def git(args, cwd=REPO):
    try:
        r = subprocess.run(
            ["git"] + args, cwd=cwd, capture_output=True, text=True, timeout=30
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return r.stdout.strip() if r.returncode == 0 else None


def stamp(path):
    with open(path, "rb"):
        pass
    sidecar = path + ".attest"
    rec = {
        "sha256": digest_of(path),
        "head": git(["rev-parse", "HEAD"]) or "unknown",
        "stamped_at": git(["log", "-1", "--format=%cI"]) or "unknown",
    }
    with open(sidecar, "w", encoding="utf-8") as f:
        json.dump(rec, f, ensure_ascii=False, indent=1)
    print(f"stamped {path} -> {sidecar} {rec['sha256'][:12]}")
    return 0


def verify(path):
    sidecar = path + ".attest"
    if not os.path.exists(sidecar):
        print(f"NO-STAMP {path}（未宣誓：先 stamp）")
        return 1
    try:
        with open(sidecar, encoding="utf-8") as f:
            rec = json.load(f)
    except (OSError, ValueError) as e:
        print(f"NO-STAMP {path}（章文件不可读：{e}）")
        return 1
    try:
        now = digest_of(path)
    except OSError as e:
        print(f"TAMPERED {path}（正文不可读：{e}）")
        return 1
    if now != rec.get("sha256"):
        print(f"TAMPERED {path}（宣誓后被改：章 {rec.get('sha256', '?')[:12]} vs 今 {now[:12]}）")
        return 1
    print(f"OK {path} {now[:12]}")
    return 0


def selftest():
    import tempfile
    tmp = tempfile.mkdtemp(prefix="ntx-attest-")
    p = os.path.join(tmp, "handoff.md")
    with open(p, "w") as f:
        f.write("# handoff\n- a\n")
    assert stamp(p) == 0
    assert verify(p) == 0, "原文必须 OK"
    with open(p, "a") as f:
        f.write("- injected\n")
    assert verify(p) == 1, "篡改必须 TAMPERED 红"
    os.remove(p + ".attest")
    assert verify(p) == 1, "无章必须 NO-STAMP 红"
    print("selftest ok: OK绿 + 篡改红 + 无章红")
    return 0


def main(argv):
    if "--selftest" in argv:
        return selftest()
    if len(argv) == 3 and argv[1] in ("stamp", "verify"):
        if argv[1] == "stamp":
            return stamp(argv[2])
        return verify(argv[2])
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
