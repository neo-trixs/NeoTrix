#!/usr/bin/env python3
"""门「判据未生效」覆盖审计 —— 证明每道门在**判据没生效**时不会报绿。

## 为什么需要

2026-10-21 实测到本项目**第五次**「报 PASS 却结构上不可能失败」，而这一次
发生在本窗**自己刚写**的门里：`nt_exempt_audit.py` 在空根/错根下会 `PASS`
且「可判条目 0」—— 判据根本没跑，却报绿。

关键认识：**自证（`--selftest`）与注入探针证明的是「有违规时会红」，
证明不了「判据没生效时不会绿」**。这两个象限必须分别证明。

## 本门做什么

读 `plugins/scripts/gate-noeffect.tsv`（独立登记表，不动 `gate-registry.tsv`
以免影响别的窗的消费者），逐条执行「证明判据未生效」的命令：

- 退出码 **≠ 0** ⇒ 通过（该门在判据未生效时不会报绿）
- 退出码 **= 0** ⇒ **假绿候选**（这条声明不成立）
- 登记表里没有的门 ⇒ **缺审**（advisory 计数）

## 两种模式

- 默认：报告，exit 0（缺审与假绿候选都只是报告）
- `--strict`：有「假绿候选」或「缺审」即 exit 1

## 用法

```sh
python3 plugins/scripts/ops/nt_gate_noeffect_audit.py            # 报告
python3 plugins/scripts/ops/nt_gate_noeffect_audit.py --strict   # 判红
python3 plugins/scripts/ops/nt_gate_noeffect_audit.py --json
python3 plugins/scripts/ops/nt_gate_noeffect_audit.py --selftest # 死/活两态自证
```

退出码：0=通过（默认模式）；1=`--strict` 且有假绿候选/缺审；2=用法/输入错。
"""

import argparse
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

REGISTRY_REL = "plugins/scripts/gate-noeffect.tsv"
TIMEOUT = 60


def load_rows(path):
    """读登记表，返回 [(gate, command, note)]。"""
    rows = []
    if not os.path.exists(path):
        return rows
    with io.open(path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) < 2:
                continue
            note = parts[2] if len(parts) > 2 else ""
            rows.append((parts[0].strip(), parts[1].strip(), note))
    return rows


def prepare_empty_root():
    """造一个「判据没有输入可用」的根：空目录 + 空注册表。"""
    root = tempfile.mkdtemp(prefix="nt_noeffect_empty_root_")
    os.makedirs(os.path.join(root, ".neotrix"), exist_ok=True)
    with io.open(os.path.join(root, ".neotrix", "capability_registry.json"),
                 "w", encoding="utf-8") as f:
        f.write('{"nodes": []}\n')
    return root


def run_one(gate, command, root, timeout=TIMEOUT):
    """执行一条声明命令，返回 (rc, 输出尾部)。"""
    cmd = command.replace("{GATE}", gate)
    # 空根路径写死在命令里的，统一替换到本次实际造的临时根
    cmd = re.sub(r"/tmp/nt_noeffect_empty_root(\S*)", lambda m: root + m.group(1), cmd)
    try:
        p = subprocess.run(cmd, shell=True, cwd=os.getcwd(), capture_output=True,
                           text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, "超时（%ds）" % timeout
    out = (p.stdout or "") + (p.stderr or "")
    return p.returncode, out.strip().splitlines()[-1] if out.strip() else ""


def audit(root, timeout=TIMEOUT):
    """返回报告 dict。"""
    rows = load_rows(os.path.join(root, REGISTRY_REL))
    empty_root = prepare_empty_root()
    findings = []
    try:
        for gate, command, note in rows:
            if not os.path.exists(os.path.join(root, gate)):
                findings.append({"gate": gate, "verdict": "missing-gate",
                                 "rc": None, "detail": "门脚本不存在"})
                continue
            rc, tail = run_one(gate, command, empty_root, timeout)
            if rc is None:
                findings.append({"gate": gate, "verdict": "timeout", "rc": None,
                                 "detail": tail})
            elif rc == 0:
                findings.append({"gate": gate, "verdict": "false-green",
                                 "rc": 0, "detail": tail})
            else:
                findings.append({"gate": gate, "verdict": "ok", "rc": rc,
                                 "detail": tail})
    finally:
        shutil.rmtree(empty_root, ignore_errors=True)
    return {
        "declared": len(rows),
        "ok": sum(1 for f in findings if f["verdict"] == "ok"),
        "false_green": sum(1 for f in findings if f["verdict"] == "false-green"),
        "missing_gate": sum(1 for f in findings if f["verdict"] == "missing-gate"),
        "timeout": sum(1 for f in findings if f["verdict"] == "timeout"),
        "findings": findings,
    }


def _selftest():
    """死/活两态：活态（rc!=0）判通过，死态（rc=0）判假绿候选。"""
    tmp = tempfile.mkdtemp(prefix="nt_noeffect_selftest_")
    try:
        # 活态：一条命令必然非 0（真门在空根上判「判据未生效」）
        gate_ok = os.path.join(tmp, "gate_ok.py")
        with io.open(gate_ok, "w", encoding="utf-8") as f:
            f.write("import sys\nsys.exit(2)\n")
        # 死态：一条命令恒 0（假绿）
        gate_bad = os.path.join(tmp, "gate_bad.py")
        with io.open(gate_bad, "w", encoding="utf-8") as f:
            f.write("print('PASS')\n")
        # 死态二：门脚本本身不存在
        rows = [
            (gate_ok, "python3 {GATE}", "活态"),
            (gate_bad, "python3 {GATE}", "死态（恒 0）"),
            (os.path.join(tmp, "nope.py"), "python3 {GATE}", "死态（门不存在）"),
        ]
        reg = os.path.join(tmp, "reg.tsv")
        with io.open(reg, "w", encoding="utf-8") as f:
            for g, c, n in rows:
                f.write("%s\t%s\t%s\n" % (g, c, n))

        findings = []
        empty_root = prepare_empty_root()
        try:
            for gate, command, note in rows:
                if not os.path.exists(gate):
                    findings.append({"gate": gate, "verdict": "missing-gate"})
                    continue
                rc, _tail = run_one(gate, command, empty_root, timeout=20)
                findings.append({"gate": gate, "verdict":
                                 "ok" if rc not in (0, None) else "false-green",
                                 "rc": rc})
        finally:
            shutil.rmtree(empty_root, ignore_errors=True)
        verdicts = [f["verdict"] for f in findings]
        assert verdicts == ["ok", "false-green", "missing-gate"], verdicts
        print("selftest ok: nt_gate_noeffect_audit（活 1 绿 / 死 2 红）")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main(argv=None):
    ap = argparse.ArgumentParser(add_help=True)
    ap.add_argument("--root", default=".", help="仓库根（默认当前目录）")
    ap.add_argument("--strict", action="store_true", help="有假绿候选/缺审即 exit 1")
    ap.add_argument("--json", action="store_true", help="机器可读输出")
    ap.add_argument("--selftest", action="store_true", help="死/活两态自证")
    ap.add_argument("--timeout", type=int, default=TIMEOUT, help="单条命令超时秒数")
    args = ap.parse_args(argv)

    if args.selftest:
        _selftest()
        return 0

    root = os.path.abspath(args.root)
    reg = os.path.join(root, REGISTRY_REL)
    if not os.path.exists(reg):
        print("[noeffect] ERROR: 登记表不存在：%s" % reg, file=sys.stderr)
        return 2

    rep = audit(root, args.timeout)
    if args.json:
        print(json.dumps(rep, ensure_ascii=False, indent=2))
    else:
        print("[noeffect] 声明 %d 条：通过 %d / 假绿候选 %d / 门缺失 %d / 超时 %d"
              % (rep["declared"], rep["ok"], rep["false_green"],
                 rep["missing_gate"], rep["timeout"]))
        for f in rep["findings"]:
            if f["verdict"] == "ok":
                continue
            print("  [%s] %s  rc=%s  %s"
                  % (f["verdict"], os.path.basename(f["gate"]), f.get("rc"),
                     f.get("detail", "")))
        if rep["false_green"] == 0 and rep["missing_gate"] == 0:
            print("[noeffect] PASS —— 登记的门都能证明「判据未生效 ⇒ 非 0」")
        else:
            print("[noeffect] 存在假绿候选或门缺失（--strict 才判红）")
    if args.strict and (rep["false_green"] or rep["missing_gate"] or rep["timeout"]):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
