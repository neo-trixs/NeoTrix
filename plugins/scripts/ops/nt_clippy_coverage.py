#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""clippy 覆盖门：每个 workspace crate 都必须出现在 CI 的 clippy 命令里（2026-10-21 建门）

## 这道门解决什么（真实事故，不是推演）

CI 的两条 clippy 腿是**手写 crate 名单**：

    - run: cargo clippy --no-deps -p <crate> --lib

⇒ 名单是手写的 ⇒ **新增 crate 不会自动进腿** ⇒ 2026-10-21 实测：16 个 workspace crate
里有 15 个**从未被 CI lint 过**（`crates/nt-neocode-rules` 积了 20 条存量 lint，
长期无人发现；门审计与 `ci-clippy-leg-not-gating` 都记了这件事）。

⇒ 本门把「名单」变成**可校验的承诺**：crate 清单的**真源**是根 `Cargo.toml` 的
`[workspace] members`（不是手写名单）⇒ 逐个断言它在 `.github/workflows/*.yml` 的
clippy 命令里出现 ⇒ 少一个即判红并点名。

## 判据

1. **crate 清单真源** = 根 `Cargo.toml` 的 `[workspace] members` ⇒ 逐个成员读它的
   `Cargo.toml` 取 `[package] name`（**目录名 ≠ 包名**：目录 `nt-core-capability-tree`
   的包名是 `nt_core_capability_tree` ⇒ 必须按包名匹配 `-p`）。
2. **覆盖证据** = `.github/workflows/*.yml` 里所有 `cargo clippy` 命令行中的 `-p <包名>`。
   - **注释行不计**（workflow 里大量注释提到 `cargo clippy ... -p X` ⇒ 计了就是假覆盖）。
   - 只认 `cargo clippy` 所在的**真实命令行**；别处出现的 `-p` 不算。
3. **判定**：真源里的每个包名都要被覆盖 ⇒ 缺一个即违例，报告里点名缺哪些。

## 退出码

- `0` = 全覆盖（或默认 advisory 模式下有缺口但未 `--strict`）。
- `1` = 有 crate 没进腿（`--strict` 语义；默认 advisory 只报告）。
- `2` = 用法错 / IO 错 / **判据根本没生效**：
  - 读不到根 `Cargo.toml` 或 `[workspace] members` 为空 ⇒ 不得当成「全都覆盖了 ⇒ 绿」；
  - workflow 目录不存在 ⇒ 同上。
  ⇒ **「判据退化成空 ⇒ 恒绿」是本仓反复出现的头号事故 ⇒ 宁可 rc=2 也不许假绿**。

## 已知边界（不覆盖什么）

- 只认 `cargo clippy` 命令行里的 `-p`。若将来改成 `cargo clippy --workspace`，
  本门需要跟着改（**它会因此误报** ⇒ 不是静默失效，而是立刻报红 ⇒ 可接受）。
- 只看 `.github/workflows/` 下的 `*.yml`/`*.yaml`；`Makefile` 里的 clippy 目标不算 CI 覆盖。
- 不检查 clippy 的**工具链版本**（那是 `nt_toolchain_pin.py` 的事）与 `-D warnings` 口径。
"""
import argparse
import os
import re
import sys
import tempfile

EXIT_OK = 0
EXIT_MISSING = 1
EXIT_ERROR = 2

WORKFLOW_DIR = os.path.join(".github", "workflows")

# `cargo clippy` 命令行里的 `-p <包名>`
_P_FLAG = re.compile(r"(?:^|\s)-p\s+([A-Za-z0-9_.-]+)")
# workspace 成员行：`    "crates/foo",`
_MEMBER = re.compile(r'^\s*"([^"]+)"\s*,?\s*$')


# ── 真源：workspace 成员 ⇒ 包名 ────────────────────────────────────────────
def read_workspace_members(root):
    """读根 Cargo.toml 的 `[workspace] members` ⇒ 成员目录相对路径列表。

    刻意**不**用目录枚举（`crates/*`）⇒ 目录枚举会把「不在 workspace 里的目录」也算进来
    ⇒ 判据就与真源脱钩了。
    """
    toml_path = os.path.join(root, "Cargo.toml")
    if not os.path.isfile(toml_path):
        raise RuntimeError("读不到根 Cargo.toml：%s" % toml_path)
    members = []
    in_ws = False
    with open(toml_path, encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            line = raw.rstrip("\n")
            stripped = line.strip()
            if stripped.startswith("["):
                in_ws = stripped == "[workspace]"
                continue
            if not in_ws:
                continue
            m = _MEMBER.match(line)
            if m:
                members.append(m.group(1))
            elif members and not stripped.startswith(("#", "[")):
                # members 数组结束（进入下一个键）
                break
    if not members:
        raise RuntimeError("根 Cargo.toml 的 [workspace] members 为空 ⇒ 判据无法判定")
    return members


def package_name(root, member):
    """成员目录 ⇒ 其 Cargo.toml 的 `[package] name`。"""
    man = os.path.join(root, member, "Cargo.toml")
    if not os.path.isfile(man):
        raise RuntimeError("成员 %s 没有 Cargo.toml ⇒ 判据无法判定" % member)
    name = None
    in_pkg = False
    with open(man, encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            stripped = raw.strip()
            if stripped.startswith("["):
                in_pkg = stripped == "[package]"
                continue
            if in_pkg and stripped.startswith("name"):
                m = re.match(r'name\s*=\s*"([^"]+)"', stripped)
                if m:
                    name = m.group(1)
                    break
    if not name:
        raise RuntimeError("成员 %s 的 [package] name 读不到 ⇒ 判据无法判定" % member)
    return name


# ── 覆盖证据：workflow 里的 clippy 命令行 ──────────────────────────────────
def covered_packages(workflow_dir):
    """扫 workflow ⇒ 被 `-p` 点名的包名集合（注释行不计）。"""
    if not os.path.isdir(workflow_dir):
        raise RuntimeError("workflow 目录不存在：%s ⇒ 判据无法判定" % workflow_dir)
    covered = set()
    files = 0
    for name in sorted(os.listdir(workflow_dir)):
        if not name.endswith((".yml", ".yaml")):
            continue
        files += 1
        with open(
            os.path.join(workflow_dir, name), encoding="utf-8", errors="replace"
        ) as fh:
            for raw in fh:
                line = raw.strip()
                if not line or line.startswith("#"):
                    continue
                if "cargo clippy" not in line:
                    continue
                for m in _P_FLAG.finditer(line):
                    covered.add(m.group(1))
    if files == 0:
        raise RuntimeError("workflow 目录里没有 .yml/.yaml ⇒ 判据无法判定")
    return covered


# ── 判定 ──────────────────────────────────────────────────────────────────
def judge(root, workflow_dir):
    """⇒ (missing: list[str], total: int)"""
    members = read_workspace_members(root)
    crates = {}
    for member in members:
        crates[package_name(root, member)] = member
    covered = covered_packages(workflow_dir)
    missing = sorted(pkg for pkg in crates if pkg not in covered)
    return missing, len(crates)


def report(missing, total, strict):
    rc = EXIT_MISSING if (strict and missing) else EXIT_OK
    if missing and not strict:
        print("提示：有 crate 没进 clippy 腿，默认 advisory 不判红；--strict 在此判红。")
    for pkg in missing:
        print("MISSING %s（workspace 成员 %s 没出现在任何 clippy 命令的 -p 里）" % (pkg, pkg))
    print(
        "SUMMARY rc=%d crates=%d covered=%d missing=%d"
        % (rc, total, total - len(missing), len(missing))
    )
    return rc


# ── 自证：合成夹具（不写仓库、不跑 cargo）─────────────────────────────────
def selftest():
    print("=== clippy coverage gate SELFTEST ===")
    ok = True
    tmp = tempfile.mkdtemp(prefix="nt-clippy-cov-selftest-")
    try:
        root = tmp
        os.makedirs(os.path.join(root, "crates", "alpha"), exist_ok=True)
        os.makedirs(os.path.join(root, "crates", "beta"), exist_ok=True)
        os.makedirs(os.path.join(root, WORKFLOW_DIR), exist_ok=True)
        with open(os.path.join(root, "Cargo.toml"), "w", encoding="utf-8") as fh:
            fh.write(
                '[workspace]\nmembers = [\n    "crates/alpha",\n    "crates/beta",\n]\n'
            )
        for pkg in ("alpha", "beta"):
            with open(
                os.path.join(root, "crates", pkg, "Cargo.toml"), "w", encoding="utf-8"
            ) as fh:
                fh.write('[package]\nname = "%s"\nversion = "0.0.0"\n' % pkg)

        def write_wf(text):
            with open(
                os.path.join(root, WORKFLOW_DIR, "ci.yml"), "w", encoding="utf-8"
            ) as fh:
                fh.write(text)

        # ① 全覆盖 ⇒ 绿
        write_wf("jobs:\n  clippy:\n    steps:\n      - run: cargo clippy --no-deps -p alpha -p beta --lib\n")
        missing, total = judge(root, os.path.join(root, WORKFLOW_DIR))
        if not missing and total == 2:
            print("  ok(1): 两个 crate 都覆盖 ⇒ 绿（rc=0）")
        else:
            print("  FAIL(1): 全覆盖却判缺（missing=%s total=%d）" % (missing, total))
            ok = False

        # ② 少一个 ⇒ 红（--strict）
        write_wf("jobs:\n  clippy:\n    steps:\n      - run: cargo clippy --no-deps -p alpha --lib\n")
        missing, total = judge(root, os.path.join(root, WORKFLOW_DIR))
        if missing == ["beta"] and total == 2:
            print("  ok(2): 少一个 crate ⇒ 判缺（rc=1，strict）")
        else:
            print("  FAIL(2): 漏判缺失 crate（missing=%s）" % missing)
            ok = False

        # ③ **注释里的 -p 不算覆盖**（否则 workflow 注释里提到命令就能骗过门）
        write_wf(
            "jobs:\n  clippy:\n    steps:\n"
            "      # 说明：cargo clippy --no-deps -p beta --lib （只是注释）\n"
            "      - run: cargo clippy --no-deps -p alpha --lib\n"
        )
        missing, _ = judge(root, os.path.join(root, WORKFLOW_DIR))
        if missing == ["beta"]:
            print("  ok(3): 注释里的 -p 不算覆盖 ⇒ 仍判缺")
        else:
            print("  FAIL(3): 注释被当成了覆盖证据（missing=%s）" % missing)
            ok = False

        # ④ 目录名 ≠ 包名 ⇒ 按包名匹配（这里把 beta 的包名改成 beta_pkg）
        with open(
            os.path.join(root, "crates", "beta", "Cargo.toml"), "w", encoding="utf-8"
        ) as fh:
            fh.write('[package]\nname = "beta_pkg"\nversion = "0.0.0"\n')
        write_wf("jobs:\n  clippy:\n    steps:\n      - run: cargo clippy --no-deps -p alpha --lib\n")
        missing, _ = judge(root, os.path.join(root, WORKFLOW_DIR))
        if missing == ["beta_pkg"]:
            print("  ok(4): 按**包名**匹配（目录 beta ⇒ 包名 beta_pkg）⇒ 判缺")
        else:
            print("  FAIL(4): 包名/目录名口径错（missing=%s）" % missing)
            ok = False

        # ⑤ 判据退化成空（members 为空）⇒ rc=2，**不得当绿**
        with open(os.path.join(root, "Cargo.toml"), "w", encoding="utf-8") as fh:
            fh.write('[workspace]\nmembers = []\n')
        try:
            judge(root, os.path.join(root, WORKFLOW_DIR))
            print("  FAIL(5): members 为空却没报错（结构上不可能失败）")
            ok = False
        except RuntimeError:
            print("  ok(5): members 为空 ⇒ 判据无法判定 ⇒ rc=2（不假绿）")

        # ⑥ workflow 目录不存在 ⇒ rc=2
        with open(os.path.join(root, "Cargo.toml"), "w", encoding="utf-8") as fh:
            fh.write('[workspace]\nmembers = [\n    "crates/alpha",\n]\n')
        try:
            judge(root, os.path.join(root, "no-such-dir"))
            print("  FAIL(6): workflow 目录缺失却没报错")
            ok = False
        except RuntimeError:
            print("  ok(6): workflow 目录缺失 ⇒ 判据无法判定 ⇒ rc=2")
    finally:
        import shutil

        shutil.rmtree(tmp, ignore_errors=True)

    if ok:
        print("SELFTEST: ALL PASS（门可失败：死/活两态都判对）")
        return EXIT_OK
    print("SELFTEST: FAILED")
    return EXIT_MISSING


def main(argv=None):
    ap = argparse.ArgumentParser(description="clippy 覆盖门：workspace crate 都得进 CI 的 clippy 命令")
    ap.add_argument("--root", default=None, help="仓库根（默认自动定位）")
    ap.add_argument("--workflow-dir", default=None, help="workflow 目录（默认 .github/workflows）")
    ap.add_argument("--strict", action="store_true", help="有 crate 没进腿即判红（退出码 1）")
    ap.add_argument("--selftest", action="store_true", help="跑合成夹具自证（不碰仓库）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = os.path.abspath(args.root or os.getcwd())
    wf_dir = args.workflow_dir or os.path.join(root, WORKFLOW_DIR)
    if not os.path.isabs(wf_dir):
        wf_dir = os.path.join(root, wf_dir)
    try:
        missing, total = judge(root, wf_dir)
    except RuntimeError as exc:
        print("[clippy-coverage] 判据无法判定：%s" % exc, file=sys.stderr)
        return EXIT_ERROR
    return report(missing, total, args.strict)


if __name__ == "__main__":
    sys.exit(main())
