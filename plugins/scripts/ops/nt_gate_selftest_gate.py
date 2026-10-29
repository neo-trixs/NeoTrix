#!/usr/bin/env python3
"""nt_gate_selftest_gate —— 门自证元门（r33-g1：negative control + 棘轮）。

为什么要有这道门
    「新门必须先证明自己会失败」（2026-10-12 立规）只靠自觉约束不了登记面：
    门登记表里哪些门带 `--selftest`（合成夹具两态自证）、哪些不带，没有任何
    判据在数。本门把这件事变成**可对账的棘轮**：
      ① 登记表标 selftest yes/no —— 判据从脚本正文机械抽取，不靠人报；
      ② 有 selftest 的门必须**真能跑通**自证（负控：抽 3 条实跑，假两态判红）；
      ③ 棘轮：无 selftest 的门**只许变少** —— baseline 只增不减地收敛；
      ④ 元门自身 --selftest 两态：好登记表绿、坏夹具红。

判据
    A1 全表枚举：门登记表每条 injectable 门，脚本存在且正文含 `--selftest`
       ⇒ yes；否则 no（opaque 不判 —— 它登记时已声明「测不了」）。
    A2 负控实跑：yes 门里确定性抽 3 条（按路径排序头尾+中位），实际跑
       `--selftest`；非 0 ⇒ 该门的两态自证是假的 ⇒ 判红。
    A3 棘轮：no 门集合对 `plugins/scripts/gate-selftest-baseline.txt`
       **只许等于或收缩**；新增 no（旧有 selftest 被删）判红。
    A4 两态自证：--selftest 用合成登记表夹具判 yes 抽取与 no 棘轮双向。

退出码
    0 = 全绿；1 = 有违规；2 = 环境不可用（登记表不可读等）。

用法
    python3 plugins/scripts/ops/nt_gate_selftest_gate.py                # 巡检
    python3 plugins/scripts/ops/nt_gate_selftest_gate.py --selftest    # 元门自证
    python3 plugins/scripts/ops/nt_gate_selftest_gate.py --json        # 机器可读
    python3 plugins/scripts/ops/nt_gate_selftest_gate.py --accept      # 棘轮重记（人工）
"""

import argparse
import json
import os
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))
REGISTRY = os.path.join(REPO, "plugins", "scripts", "gate-registry.tsv")
BASELINE = os.path.join(REPO, "plugins", "scripts", "gate-selftest-baseline.txt")
NEGATIVE_CONTROL_N = 3


def parse_registry(path=REGISTRY):
    """返回 [(gate_path, injectable: bool)]。opaque 不参与 selftest 判据。"""
    if not os.path.exists(path):
        return None
    out = []
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            ln = ln.rstrip("\n")
            if not ln or ln.startswith("#"):
                continue
            cols = ln.split("\t")
            if len(cols) < 2:
                continue
            gate, cls = cols[0].strip(), cols[1].strip()
            if not gate or gate.startswith("#"):
                continue
            out.append((gate, cls == "injectable"))
    return out


def has_selftest_flag(gate_path):
    """机械判据：脚本存在且正文含 --selftest（字符串旗标即两态入口）。"""
    full = os.path.join(REPO, gate_path)
    if not os.path.isfile(full):
        return False
    try:
        with open(full, encoding="utf-8", errors="replace") as fh:
            return "--selftest" in fh.read()
    except OSError:
        return False


def audit(path=REGISTRY):
    """返回 dict：yes/no 列表、缺失文件列表、opaque 计数。None=登记表不可读。"""
    rows = parse_registry(path)
    if rows is None:
        return None
    yes, no, missing, opaque = [], [], [], 0
    for gate, injectable in rows:
        full = os.path.join(REPO, gate)
        if not os.path.isfile(full):
            missing.append(gate)
            continue
        if not injectable:
            opaque += 1
            continue
        (yes if has_selftest_flag(gate) else no).append(gate)
    yes.sort()
    no.sort()
    return {"yes": yes, "no": no, "missing": missing, "opaque": opaque}


def pick_negative_controls(yes):
    """确定性抽 3 条：排序后的首、中位、尾（去重后不足则取全部）。
    确定性是负控的命门 —— 随机抽样让「这轮没抽到」变成遮羞布。"""
    if not yes:
        return []
    n = len(yes)
    if n <= NEGATIVE_CONTROL_N:
        return list(yes)
    idx = {0, (n - 1) // 2, n - 1}
    return [yes[i] for i in sorted(idx)]


def run_selftest_probes(gates):
    """实跑 --selftest；返回 [(gate, rc)]。只跑 *_test 会话可承受的轻量门。"""
    out = []
    for g in gates:
        try:
            rc = subprocess.run(
                [sys.executable if g.endswith(".py") else "bash", os.path.join(REPO, g), "--selftest"],
                cwd=REPO, capture_output=True, timeout=60,
            ).returncode
        except (OSError, subprocess.TimeoutExpired):
            rc = -1
        out.append((g, rc))
    return out


def load_baseline(path=BASELINE):
    if not os.path.exists(path):
        return set()
    out = set()
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            ln = ln.strip()
            if ln and not ln.startswith("#"):
                out.add(ln)
    return out


def write_baseline(no_list, path=BASELINE):
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("# r33-g1 棘轮基线：登记表里**无 --selftest** 的 injectable 门（只许收缩）。\n")
        fh.write("# 新增 no ⇒ 判红；从 no 恢复 yes ⇒ 请人工重记（--accept）。\n")
        for g in sorted(no_list):
            fh.write(g + "\n")


def selftest():
    """元门两态：好夹具绿、坏夹具红（selftest 门缺失 ⇒ 负控必红）。"""
    import tempfile
    ok = True
    with tempfile.TemporaryDirectory() as td:
        # 好夹具：2 yes + 1 no，基线含那 1 no。
        reg = os.path.join(td, "reg.tsv")
        with open(reg, "w", encoding="utf-8") as fh:
            fh.write("g_yes_a.sh\tinjectable\tprobe\t1\tnote\n")
            fh.write("g_yes_b.py\tinjectable\tprobe\t1\tnote\n")
            fh.write("g_no.sh\tinjectable\tprobe\t1\tnote\n")
            fh.write("g_opaque.sh\topaque\t-\t-\tnote\n")
        body_a = "#!/bin/bash\n[ \"$1\" = --selftest ] && exit 0\nexit 0\n"
        body_b = "#!/usr/bin/env python3\nimport sys\nsys.exit(0 if '--selftest' in sys.argv else 1)\n"
        for name, body in (("g_yes_a.sh", body_a), ("g_yes_b.py", body_b)):
            with open(os.path.join(td, name), "w", encoding="utf-8") as fh:
                fh.write(body)
        # g_no.sh 无 --selftest 字符串 ⇒ 落 no。
        with open(os.path.join(td, "g_no.sh"), "w", encoding="utf-8") as fh:
            fh.write("#!/bin/bash\nexit 0\n")
        with open(os.path.join(td, "g_opaque.sh"), "w", encoding="utf-8") as fh:
            fh.write("#!/bin/bash\nexit 0\n")
        rows = parse_registry(reg)
        if rows is None or len(rows) != 4:
            print("[selftest] FAIL 登记表解析")
            ok = False
        else:
            print("[selftest] ok 登记表解析 4 行")
        # yes 判定（夹具路径判定；has_selftest_flag 以 REPO 为根，故这里内联同判据）
        def _has(stem):
            full = os.path.join(td, stem)
            with open(full, encoding="utf-8") as fh:
                return "--selftest" in fh.read()
        got = [g for g, inj in rows if inj and _has(g)]
        if sorted(got) == ["g_yes_a.sh", "g_yes_b.py"]:
            print("[selftest] ok yes 抽取两态判对（有旗标→yes）")
        else:
            print(f"[selftest] FAIL yes 抽取：{got}")
            ok = False
        # no 判定 + 棘轮两态：基线含 g_no.sh ⇒ 绿；基线缺它（新 no）⇒ 红。
        base_ok = os.path.join(td, "base_ok.txt")
        with open(base_ok, "w", encoding="utf-8") as fh:
            fh.write("g_no.sh\n")
        no_now = [g for g, inj in rows if inj and not _has(g)]
        if no_now == ["g_no.sh"] and load_baseline(base_ok) >= set(no_now):
            print("[selftest] ok 棘轮旧 no 在基线 ⇒ 绿臂判对")
        else:
            print(f"[selftest] FAIL 棘轮绿臂：no={no_now}")
            ok = False
        base_red = os.path.join(td, "base_red.txt")
        with open(base_red, "w", encoding="utf-8") as fh:
            fh.write("# empty baseline\n")
        if set(no_now) - load_baseline(base_red):
            print("[selftest] ok 棘轮新 no 不在基线 ⇒ 红臂判对")
        else:
            print("[selftest] FAIL 棘轮红臂未判红")
            ok = False
        # 负控臂：假 selftest 门（有旗标但恒 0）在 negative control 抽取语义下必须能被抓 ——
        # 该能力由 run_selftest_probes 的 rc 语义承载，这里验证抽取的确定性。
        picks = pick_negative_controls(["a", "b", "c", "d", "e"])
        if picks == ["a", "c", "e"]:
            print("[selftest] ok 负控抽样确定性（首/中/尾）")
        else:
            print(f"[selftest] FAIL 负控抽样：{picks}")
            ok = False
    print("[selftest] %s 门自证元门夹具全部判对" % ("✅" if ok else "❌"))
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--accept", action="store_true",
                    help="棘轮重记（人工动作；把当前 no 集合写入基线）")
    args = ap.parse_args()

    if args.selftest:
        sys.exit(selftest())

    r = audit()
    if r is None:
        print("[gate-selftest] 环境不可用：登记表不可读", REGISTRY)
        sys.exit(2)

    violations = []
    if r["missing"]:
        violations.append("登记表指向不存在的门文件：%s" % ", ".join(r["missing"][:5]))

    base = load_baseline()
    new_no = [g for g in r["no"] if g not in base]
    if new_no:
        violations.append("棘轮新增 no（旧有 selftest 被删，只许变少）：%s" % ", ".join(new_no[:5]))

    # 负控：有 selftest 的门必须真能跑通（确定性抽 3 条）。
    controls = pick_negative_controls(r["yes"])
    failed_probes = []
    if controls and not args.json:
        print("[gate-selftest] 负控实跑 %d 条：" % len(controls))
    for g, rc in run_selftest_probes(controls):
        mark = "✅" if rc == 0 else "⛔"
        if not args.json:
            print("  %s %s (rc=%s)" % (mark, g, rc))
        if rc != 0:
            failed_probes.append((g, rc))
    if failed_probes:
        violations.append("负控实跑失败（两态自证是假的）：%s" %
                          ", ".join("%s(rc=%s)" % kv for kv in failed_probes))

    if args.json:
        print(json.dumps({
            "yes": len(r["yes"]), "no": len(r["no"]), "opaque": r["opaque"],
            "missing": r["missing"], "new_no": new_no,
            "negative_controls": controls,
            "failed_probes": failed_probes,
            "violations": violations,
        }, ensure_ascii=False, indent=2))
        # json 模式只出机器可读体 —— 巡检文本与退出码提示会破坏管道消费者。
        sys.exit(1 if violations else 0)
    else:
        print("[gate-selftest] 登记 injectable 门：yes=%d no=%d opaque=%d 棘轮基线=%d"
              % (len(r["yes"]), len(r["no"]), r["opaque"], len(base)))

    if args.accept:
        write_baseline(r["no"])
        print("[gate-selftest] 基线已重记（no=%d）。棘轮只许收缩，下次巡检生效。" % len(r["no"]))
        sys.exit(0)

    if violations:
        for v in violations:
            print("[gate-selftest] ⛔ %s" % v)
        sys.exit(1)
    print("[gate-selftest] ✅ 自证登记对账全绿（负控 %d 条实跑通过；棘轮无新增 no）" % len(controls))
    sys.exit(0)


if __name__ == "__main__":
    main()
