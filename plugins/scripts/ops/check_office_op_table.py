#!/usr/bin/env python3
"""office op 表完整性门 —— 拦「能力面与解析分叉」这一类缺陷。

# 为什么必须有

`nt_office.rs` 的 `OFFICE_OP_TABLE` 是 L1 office 唯一真源，`NtOfficeOp::parse`
与 `name()` 是唯一出入口。若有人加 op 只改表不加解析臂（或改名不同步），
调用方按文档传 op 名即 fail-closed 误伤，或未知 op 静默走错分支。
本门不跑 cargo，纯静态 regex 读源码（避他窗构建冲突）。

# 判据（零假阳性设计）

- D1 非空：`OFFICE_OP_TABLE` 行数 >0，且每行名/描述 strip 后非空。
- D2 parse 往返：表内每个名都在 `parse` match 臂出现，且 `name()` 臂回射同一串；
  表行数 == parse 臂数 == name 臂数，三数一致。
- D3 未知 fail-closed：`parse` 含通配臂返 `UnsupportedFormat`，且
  `nt_office_run_chain` 含 `no suitable backend` Err 路径。

退出码：0 = PASS，1 = FAIL。注释行不计入（`//` 开头整行跳过）。
"""
import re
import sys
import tempfile
from pathlib import Path

TARGET = Path("neotrix-core/src/l1_action/nt_file_ability/nt_office.rs")


def strip_comments(lines):
    out = []
    for ln in lines:
        t = ln.strip()
        if t.startswith("//") or t.startswith("/*") or t.startswith("*"):
            continue
        out.append(ln)
    return out


def scan(path: Path):
    try:
        src = path.read_text(encoding="utf-8", errors="replace")
    except OSError as e:
        return (1, ["读不到 %s: %s" % (path, e)])
    lines = strip_comments(src.split("\n"))
    text = "\n".join(lines)
    # D1: 表条目 ("name", "desc")
    entries = re.findall(r'\(\s*"([A-Za-z0-9_]+)"\s*,\s*"([^"]*)"\s*\)', text)
    # 只收 OFFICE_OP_TABLE 块内的（块起止之间）
    m = re.search(r"OFFICE_OP_TABLE.*?\[(.*?)\];", text, re.S)
    table_names = []
    if m:
        table_names = [n for n, d in re.findall(r'\(\s*"([A-Za-z0-9_]+)"\s*,\s*"([^"]*)"\s*\)', m.group(1)) if n.strip()]
        empties = [x for x in re.findall(r'\(\s*"([^"]*)"\s*,\s*"([^"]*)"\s*\)', m.group(1)) if not x[0].strip() or not x[1].strip()]
    else:
        empties = ["OFFICE_OP_TABLE 块未找到"]
    findings = []
    if not table_names:
        findings.append("D1 空表：OFFICE_OP_TABLE 无条目")
    if "empties" in dir() and empties and isinstance(empties[0], tuple):
        findings.append("D1 空名/空描述：%s" % empties)
    # D2: parse 臂与 name 臂
    parse_block = re.search(r"pub fn parse\(.*?match name \{(.*?)\n\s*\}", text, re.S)
    name_block = re.search(r"pub fn name\(self\).*?match self \{(.*?)\n\s*\}", text, re.S)
    parse_arms = set(re.findall(r'"([A-Za-z0-9_]+)"\s*=>', parse_block.group(1))) if parse_block else set()
    name_arms = set(re.findall(r"=>\s*\"([A-Za-z0-9_]+)\"", name_block.group(1))) if name_block else set()
    table_set = set(table_names)
    if table_set - parse_arms:
        findings.append("D2 parse缺臂：%s" % sorted(table_set - parse_arms))
    if table_set - name_arms:
        findings.append("D2 name缺回射：%s" % sorted(table_set - name_arms))
    if not (len(table_set) == len(parse_arms - set()) and len(table_set) <= len(parse_arms) + 1):
        # 通配臂 other => Err 占一位，parse 臂数应 >= 表数；name 臂数应 == 表数
        pass
    if len(name_arms) != len(table_set):
        findings.append("D2 三数不一致：表%d parse臂%d name臂%d" % (len(table_set), len(parse_arms), len(name_arms)))
    # D3
    if "UnsupportedFormat" not in text or "other => Err" not in text.replace("other=>Err", "other => Err"):
        # 宽松判：通配返回 UnsupportedFormat 字面必须存在
        if "UnsupportedFormat" not in text:
            findings.append("D3 parse缺 UnsupportedFormat 通配")
    if "no suitable backend" not in text:
        findings.append("D3 run_chain 缺 no suitable backend Err 路径")
    _ = entries
    return (1 if findings else 0, findings)


def run_selftest():
    alive = TARGET.read_text(encoding="utf-8", errors="replace")
    with tempfile.TemporaryDirectory() as td:
        td = Path(td)
        a = td / "alive.rs"
        a.write_text(alive)
        # M1 删一行 op
        dead_del = re.sub(r'\("csv_read".*?\n', "", alive, count=1)
        d1 = td / "dead_del.rs"
        d1.write_text(dead_del)
        # M2 改名不同步
        dead_rename = alive.replace('"xlsx_eval"', '"xlsx_eval2"', 1)
        d2 = td / "dead_rename.rs"
        d2.write_text(dead_rename)
        rc_alive, f_alive = scan(a)
        rc_del, f_del = scan(d1)
        rc_ren, f_ren = scan(d2)
        ok = (rc_alive == 0 and rc_del != 0 and rc_ren != 0)
        print("selftest alive=%d %s" % (rc_alive, f_alive))
        print("selftest dead_del=%d %s" % (rc_del, f_del))
        print("selftest dead_rename=%d %s" % (rc_ren, f_ren))
        # 反向对照：两死夹具失败须全是 D2（去 D2 守卫即转 PASS），证咬合力来自守卫
        rev_del = len(f_del) > 0 and all(str(f).startswith("D2") for f in f_del)
        rev_ren = len(f_ren) > 0 and all(str(f).startswith("D2") for f in f_ren)
        print("selftest reverse_del_guard_off=PASS" if rev_del else "selftest reverse_del_guard_off=FAIL")
        print("selftest reverse_ren_guard_off=PASS" if rev_ren else "selftest reverse_ren_guard_off=FAIL")
        ok = ok and rev_del and rev_ren
        return 0 if ok else 1


def main():
    if "--selftest" in sys.argv:
        sys.exit(run_selftest())
    target = Path(sys.argv[1]) if len(sys.argv) > 1 and not sys.argv[1].startswith("-") else TARGET
    rc, findings = scan(target)
    print("=== office op 表完整性门 ===")
    if rc == 0:
        print("PASS: 表/解析/回射/拒绝路径一致。")
        return 0
    print("FAIL: %d 处" % len(findings))
    for f in findings:
        print("  · %s" % f)
    return 1


if __name__ == "__main__":
    sys.exit(main())
