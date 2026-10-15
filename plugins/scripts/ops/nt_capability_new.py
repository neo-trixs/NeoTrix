#!/usr/bin/env python3
"""nt_capability_new — 能力脚本脚手架（ADR-RUST-PYTHON-SEAM §3 的可执行化）。

新能力脚本不再手写骨架：本工具按种类生成已合规的骨架
（`nt_` 前缀 + `--selftest` + 退出码 0/1/2 + 按需 `--dry-run`/`.done` 幂等），
保证“创造”出来的第一个版本即满足接缝契约。只用标准库。

种类：
  download  写盘/外联下载类（尺寸门 + SHA 门 + `.done` 幂等 + `--dry-run`）
  batch     批处理类（逐项幂等跳过 + `--dry-run`）
  gate      只报告的门（stdout 判语，0 可过 / 2 请让路，无写操作）
  probe     只读探针（无写操作、无外联，纯读 + 判语）

用法：
  python3 plugins/scripts/ops/nt_capability_new.py --name nt_foo --kind batch --out plugins/scripts/ops
  python3 plugins/scripts/ops/nt_capability_new.py --name nt_foo --kind gate --dry-run   # 只打印将生成的内容
  python3 plugins/scripts/ops/nt_capability_new.py --selftest
"""
import argparse
import os
import subprocess
import sys
import tempfile

KINDS = ("download", "batch", "gate", "probe")
OUT_DIR = os.path.join("plugins", "scripts", "ops")

HEADER = '''#!/usr/bin/env python3
"""%(name)s — %(oneline)s。

契约（ADR-RUST-PYTHON-SEAM §3）：`nt_` 前缀 + `--selftest` + 退出码 0/1/2
（0 全成 / 1 失败 / 2 用法错）。只用标准库，零构建即可跑。
%(extra_doc)s
用法：
  python3 %(path)s --selftest%(usage)s
"""
'''

BODY_COMMON = '''
import argparse
import sys

def selftest():
    %(selftest_body)s
    print("selftest ok: %(name)s")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="%(name)s")
    ap.add_argument("--selftest", action="store_true")%(extra_args)s
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0
%(main_body)s


if __name__ == "__main__":
    sys.exit(main())
'''

KIND_SPEC = {
    "download": {
        "oneline": "下载类能力",
        "extra_doc": "幂等：`<dest>.done` 完整即跳过；尺寸门 + SHA 门不满不写 `.done`。",
        "usage": "\n  python3 %(path)s --dry-run   # 只打印计划，不下载",
        "extra_args": '\n    ap.add_argument("--dry-run", action="store_true")\n    ap.add_argument("--force", action="store_true")',
        "selftest_body": 'assert True  # TODO: 纯函数断言（URL 形状/落点规则），零 I/O',
        "main_body": '''    if args.dry_run:
        print("dry-run: 打印下载计划（URL/尺寸/落点），不做任何写盘")
        return 0
    # TODO: 下载实现（参考 nt_model_download.py：Range 续传 + 尺寸门 + SHA 门 + .done）
    print("TODO: 未实现", file=sys.stderr)
    return 1
''',
    },
    "batch": {
        "oneline": "批处理类能力",
        "extra_doc": "幂等：已处理项跳过（标记文件或输出存在性）；单项失败记数，不中断整批。",
        "usage": "\n  python3 %(path)s --dry-run   # 只列出将处理项",
        "extra_args": '\n    ap.add_argument("--dry-run", action="store_true")',
        "selftest_body": 'assert True  # TODO: 纯函数断言（分项规则/落点规则），零 I/O',
        "main_body": '''    # TODO: 逐项处理（参考 nt_hf_rows_download.py：skip/ok/fail 三态计数）
    print("TODO: 未实现", file=sys.stderr)
    return 1
''',
    },
    "gate": {
        "oneline": "只报告的门",
        "extra_doc": "只读：除 stdout 外无任何写操作；0 可过 / 2 请让路。",
        "usage": "",
        "extra_args": '',
        "selftest_body": 'assert True  # TODO: 判据两态断言（OPEN 夹具 + BLOCKED 夹具都必须判对）',
        "main_body": '''    # TODO: 检查逻辑（参考 nt_mem_gate.sh：只报告，不杀进程不串行）
    print("[%(name)s] OPEN")
    return 0
''',
    },
    "probe": {
        "oneline": "只读探针",
        "extra_doc": "只读：无写操作、无外联；输出判语供人或门消费。",
        "usage": "",
        "extra_args": '',
        "selftest_body": 'assert True  # TODO: 探针断言（给定夹具输入，判语必须精确匹配）',
        "main_body": '''    # TODO: 只读探查
    print("[%(name)s] TODO: 未实现", file=sys.stderr)
    return 1
''',
    },
}


def render(name, kind):
    if not name.startswith("nt_") or not name.replace("_", "").isalnum():
        raise ValueError("name 必须 nt_ 前缀 + 小写字母数字下划线")
    if kind not in KIND_SPEC:
        raise ValueError("kind 仅支持 %s" % ("/".join(KINDS)))
    spec = KIND_SPEC[kind]
    path = os.path.join(OUT_DIR, name + ".py")
    main_body = spec["main_body"].replace("%(name)s", name)
    usage = spec["usage"].replace("%(path)s", path) if "%(path)s" in spec["usage"] else spec["usage"]
    text = (HEADER % {"name": name, "oneline": spec["oneline"],
                      "extra_doc": spec["extra_doc"], "path": path, "usage": usage}
            + BODY_COMMON % {"name": name, "selftest_body": spec["selftest_body"],
                             "extra_args": spec["extra_args"], "main_body": main_body})
    return text

def selftest():
    assert set(KIND_SPEC) == set(KINDS)
    with tempfile.TemporaryDirectory() as td:
        for kind in KINDS:
            text = render("nt_probe_x", kind)
            assert "--selftest" in text and "return 2" not in text  # 骨架用 ap 用法错代替手写 2
            assert "sys.exit(main())" in text
            if kind in ("download", "batch"):
                assert "--dry-run" in text, kind
            if kind == "download":
                assert ".done" in text, kind
            p = os.path.join(td, "nt_probe_x.py")
            with open(p, "w", encoding="utf-8") as fh:
                fh.write(text)
            r = subprocess.run([sys.executable, p, "--selftest"],
                               capture_output=True, text=True, timeout=60)
            assert r.returncode == 0, (kind, r.stderr[-500:])
    for bad in ("foo", "nt-foo", "nt_foo!", ""):
        try:
            render(bad, "gate")
        except ValueError:
            pass
        else:
            raise AssertionError("非法名未拒绝: %r" % bad)
    try:
        render("nt_ok", "nope")
    except ValueError:
        pass
    else:
        raise AssertionError("非法 kind 未拒绝")
    print("selftest ok: 4 种类骨架均可生成且自测绿，非法输入均拒绝")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="nt_capability_new")
    ap.add_argument("--name", default="")
    ap.add_argument("--kind", default="batch")
    ap.add_argument("--out", default=OUT_DIR)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args(argv)
    if args.selftest:
        selftest()
        return 0
    if not args.name:
        ap.print_usage(sys.stderr)
        return 2
    try:
        text = render(args.name, args.kind)
    except ValueError as e:
        print(str(e), file=sys.stderr)
        return 2
    if args.dry_run:
        print(text)
        return 0
    dest = os.path.join(args.out, args.name + ".py")
    if os.path.exists(dest) and not args.force:
        print("已存在 %s（加 --force 覆盖）" % dest, file=sys.stderr)
        return 1
    os.makedirs(args.out, exist_ok=True)
    with open(dest, "w", encoding="utf-8") as fh:
        fh.write(text)
    os.chmod(dest, 0o755)
    print("已生成 %s（下一步：填 TODO 纯函数 + 跑 --selftest）" % dest)
    return 0


if __name__ == "__main__":
    sys.exit(main())
