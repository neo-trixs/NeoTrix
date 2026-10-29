#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""工具链钉版一致性门：workflow 不得「跟着最新 stable 跑」（2026-10-21 建门）

## 这道门解决什么（真实事故，不是推演）

仓库有 `rust-toolchain.toml`（`[toolchain] channel = "1.95.0"`，2026-10-19 立），
但 `.github/workflows/lint.yml` 用的是：

    - uses: dtolnay/rust-toolchain@stable

⇒ 该 action 装的是**最新 stable** ⇒ **覆盖**了仓库的钉版 ⇒ CI 实际跑的工具链
≠ 本地验证面（run-66 实测 CI 是 rustc 1.99.1，本地 1.95）⇒
**「本地 0 告警」这类证据不迁移到 CI** ⇒ run-65/66 两条 clippy 腿因此累积
142 条 deny 而双红（TODO `ci-clippy-1.99-lint-drift` 的原始证据）。

⇒ 本门把「钉版」变成**机器可校验**的：
- 仓库的钉版真源 = `rust-toolchain.toml` 的 `channel`；
- 每个 workflow 的工具链动作必须**服从**它：
  - `dtolnay/rust-toolchain@stable|beta|nightly` ⇒ **违例**（跟随最新 ⇒ 覆盖钉版）；
  - `dtolnay/rust-toolchain@master` ＋ `toolchain: <值>` ⇒ `<值>` 必须等于钉版；
  - `dtolnay/rust-toolchain@<版本>` ⇒ 该版本必须等于钉版；
  - `actions-rust-lang/setup-rust-toolchain@v1` **未给** `toolchain:` 输入
    ⇒ 按该动作的文档行为，它会读仓库的 `rust-toolchain.toml` ⇒ **合规**；
    给了输入 ⇒ 该值必须等于钉版。

## 豁免（刻意留的逃生口）

某个 workflow 若**确实**需要别的工具链（例如只在 nightly 上跑的可选腿），
在该步加一行注释 `# nt-toolchain-pin: exempt <理由>` ⇒ 本门跳过该步 ⇒
但**理由必须写在注释里**（机器无法核实理由 ⇒ 人来核 ⇒ 至少留下痕迹）。

## 退出码

- `0` = 全部服从钉版（或默认 advisory 下有违例但未 `--strict`）。
- `1` = 有 workflow 不服从钉版（`--strict` 语义；默认 advisory 只报告）。
- `2` = 用法错 / IO 错 / **判据根本没生效**：
  - 读不到 `rust-toolchain.toml` 或里面没有 `channel` ⇒ 不得当成「全都合规 ⇒ 绿」；
  - workflow 目录不存在或一个 workflow 都没有 ⇒ 同上。
  ⇒ **「判据退化成空 ⇒ 恒绿」是本仓反复出现的头号事故 ⇒ 宁可 rc=2 也不许假绿**。

## 已知边界（不覆盖什么）

- 只认 `uses:` 指向**已知工具链动作**的步（dtolnay/rust-toolchain ·
  actions-rust-lang/setup-rust-toolchain）；别的动作自装工具链 ⇒ 不在本门射程。
- 只看 `.github/workflows/` 下的 `*.yml`/`*.yaml`。

## `--local`：本机 PATH 的 rustc 是否服从钉版（2026-10-27 补）

上面那句「本地 rustup 的默认工具链不在射程」在 2026-10-27 被实测**推翻**：
本机 `which cargo` = `/opt/homebrew/bin/cargo`（homebrew 裸装 **1.94.0**），
而 rustup 代理（`~/.cargo/bin/cargo`，**读** `rust-toolchain.toml` ⇒ 1.95.0）
排在 PATH 更后 ⇒ 默认 `cargo` 实际是 1.94.0，**钉版对它完全不生效**。
两条实测后果：
 ① `cargo check -p neotrix --lib --features sandbox` 直接失败
    （wasmtime 48.0.6 的依赖 `wasmtime-internal-*` 全部 `requires rustc 1.95.0`）；
 ② sccache 的缓存键含 rustc 版本 ⇒ 两个版本交替驱动 ⇒
    同一份代码同样输入，1.94.0 命中而 1.95.0 全 miss ⇒ 命中率从 100% 塌到 ~80%。
⇒ 本模式以钉版为真源，断言 **PATH 上解析到的 cargo/rustc 版本服从它**。
默认 advisory（只报告）；`--strict` 判红。`--local` 是环境判据，无 selftest 合成
夹具（不写 PATH），改判据须配变异证据（见仓内「新门先证伪」纪律）。
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

EXIT_OK = 0
EXIT_VIOLATION = 1
EXIT_ERROR = 2

WORKFLOW_DIR = os.path.join(".github", "workflows")
TOOLCHAIN_FILE = "rust-toolchain.toml"
EXEMPT_MARK = "nt-toolchain-pin: exempt"

_DTOLNAY = "dtolnay/rust-toolchain"
_SETUP = "actions-rust-lang/setup-rust-toolchain"
_FLOATING = ("stable", "beta", "nightly")

_USES = re.compile(r"^\s*(?:-\s+)?uses:\s*(\S+)\s*$")
_TOOLCHAIN_KEY = re.compile(r"^\s*toolchain:\s*['\"]?([^'\"\s#]+)")
_CHANNEL = re.compile(r'^\s*channel\s*=\s*"([^"]+)"')


# ── 真源：仓库钉版 ────────────────────────────────────────────────────────
def repo_channel(root):
    """读 `rust-toolchain.toml` 的 `[toolchain] channel` ⇒ 版本串。"""
    path = os.path.join(root, TOOLCHAIN_FILE)
    if not os.path.isfile(path):
        raise RuntimeError("读不到 %s ⇒ 判据无法判定" % TOOLCHAIN_FILE)
    in_tool = False
    with open(path, encoding="utf-8", errors="replace") as fh:
        for raw in fh:
            stripped = raw.strip()
            if stripped.startswith("["):
                in_tool = stripped == "[toolchain]"
                continue
            if not in_tool:
                continue
            m = _CHANNEL.match(raw)
            if m:
                return m.group(1)
    raise RuntimeError("%s 里没有 [toolchain] channel ⇒ 判据无法判定" % TOOLCHAIN_FILE)


# ── 判定 ──────────────────────────────────────────────────────────────────
def check_workflow(path, channel):
    """⇒ 违例列表（每条一行字符串）。

    逐行扫（不按「步块」聚合）⇒ 因为**豁免注释通常写在步的前一行**，
    按块聚合会把那行归给上一个块 ⇒ 豁免就永远看不到。
    """
    with open(path, encoding="utf-8", errors="replace") as fh:
        lines = fh.read().splitlines()
    violations = []
    for i, raw in enumerate(lines):
        m = _USES.match(raw)
        if not m:
            continue
        uses = m.group(1)
        if "@" not in uses:
            continue
        # 豁免标记：向上找 3 行（注释通常紧贴在步的前一行）
        window = "\n".join(lines[max(0, i - 3) : i + 1])
        if EXEMPT_MARK in window:
            continue
        action, ref = uses.rsplit("@", 1)
        # toolchain 输入：向下找（遇到下一个步就停）
        pinned = None
        for j in range(i + 1, min(i + 13, len(lines))):
            nxt = lines[j]
            stripped = nxt.strip()
            if stripped.startswith("- ") and not stripped.startswith("- uses:"):
                break
            mt = _TOOLCHAIN_KEY.match(nxt)
            if mt:
                pinned = mt.group(1)
                break
        if action == _DTOLNAY:
            if ref in _FLOATING:
                violations.append(
                    "%s：dtolnay/rust-toolchain@%s 跟随最新版本 ⇒ 覆盖仓库钉版 %s"
                    % (os.path.basename(path), ref, channel)
                )
                continue
            if ref == "master":
                if pinned is None:
                    violations.append(
                        "%s：dtolnay/rust-toolchain@master 没有 toolchain 输入 ⇒ 工具链不确定"
                        % os.path.basename(path)
                    )
                elif pinned != channel:
                    violations.append(
                        "%s：toolchain=%s ≠ 仓库钉版 %s"
                        % (os.path.basename(path), pinned, channel)
                    )
            elif ref != channel:
                violations.append(
                    "%s：dtolnay/rust-toolchain@%s ≠ 仓库钉版 %s"
                    % (os.path.basename(path), ref, channel)
                )
        elif action == _SETUP:
            if pinned is not None and pinned != channel:
                violations.append(
                    "%s：setup-rust-toolchain 的 toolchain=%s ≠ 仓库钉版 %s"
                    % (os.path.basename(path), pinned, channel)
                )
            # 未给输入 ⇒ 按动作文档行为读仓库的 rust-toolchain.toml ⇒ 合规。
    return violations


def judge(root, workflow_dir):
    channel = repo_channel(root)
    if not os.path.isdir(workflow_dir):
        raise RuntimeError("workflow 目录不存在：%s ⇒ 判据无法判定" % workflow_dir)
    files = sorted(
        n for n in os.listdir(workflow_dir) if n.endswith((".yml", ".yaml"))
    )
    if not files:
        raise RuntimeError("workflow 目录里没有 .yml/.yaml ⇒ 判据无法判定")
    violations = []
    for name in files:
        violations.extend(check_workflow(os.path.join(workflow_dir, name), channel))
    return channel, violations, len(files)


def report(channel, violations, files, strict):
    rc = EXIT_VIOLATION if (strict and violations) else EXIT_OK
    if violations and not strict:
        print("提示：有 workflow 不服从仓库钉版，默认 advisory 不判红；--strict 在此判红。")
    for v in violations:
        print("VIOLATION %s" % v)
    print(
        "SUMMARY rc=%d workflows=%d channel=%s violations=%d"
        % (rc, files, channel, len(violations))
    )
    return rc


# ── 本机判据：PATH 上的 cargo/rustc 是否服从钉版 ──────────────────────────
def _run_version(argv):
    """跑 `<argv> --version` ⇒ 版本串；跑不起来/解析不出 ⇒ None。"""
    try:
        out = subprocess.run(
            argv + ["--version"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=60,
        ).stdout.decode("utf-8", "replace")
    except (OSError, subprocess.SubprocessError):
        return None
    m = re.search(r"(\d+\.\d+\.\d+)", out)
    return m.group(1) if m else None


def judge_local(channel):
    """⇒ (violations, facts)。

    判据：PATH 上解析到的 `cargo` / `rustc` 版本必须等于钉版，且两者同源。
    用 `shutil.which` 取**同一套 PATH 解析** ⇒ 真正决定编译的是 cargo 自己
    选的那个 rustc；两者版本不一致本身就是一条违例（sccache 缓存键分裂）。
    """
    cargo = shutil.which("cargo")
    rustc = shutil.which("rustc")
    cargo_v = _run_version([cargo]) if cargo else None
    rustc_v = _run_version([rustc]) if rustc else None
    facts = {
        "cargo": cargo,
        "cargo_version": cargo_v,
        "rustc": rustc,
        "rustc_version": rustc_v,
    }
    violations = []
    if not cargo:
        raise RuntimeError("PATH 上找不到 cargo ⇒ 判据无法判定（不得当绿）")
    if not cargo_v:
        raise RuntimeError("cargo --version 不可解析 ⇒ 判据无法判定（不得当绿）")
    if cargo_v != channel:
        violations.append(
            "PATH cargo=%s（%s）≠ 仓库钉版 %s ⇒ 钉版对本机默认 cargo 不生效"
            % (cargo_v, cargo, channel)
        )
    if rustc and rustc_v and rustc_v != cargo_v:
        violations.append(
            "PATH rustc=%s（%s）≠ PATH cargo=%s ⇒ 二者不同源，sccache 缓存键会分裂"
            % (rustc_v, rustc, cargo_v)
        )
    return violations, facts


def report_local(channel, violations, facts, strict):
    rc = EXIT_VIOLATION if (strict and violations) else EXIT_OK
    for v in violations:
        print("VIOLATION %s" % v)
    print(
        "SUMMARY rc=%d cargo=%s@%s rustc=%s@%s channel=%s violations=%d"
        % (
            rc,
            facts.get("cargo"),
            facts.get("cargo_version"),
            facts.get("rustc"),
            facts.get("rustc_version"),
            channel,
            len(violations),
        )
    )
    return rc


# ── 自证：合成夹具（不写仓库）─────────────────────────────────────────────
def selftest():
    print("=== toolchain pin gate SELFTEST ===")
    ok = True
    tmp = tempfile.mkdtemp(prefix="nt-toolchain-pin-selftest-")
    try:
        root = tmp
        os.makedirs(os.path.join(root, WORKFLOW_DIR), exist_ok=True)
        with open(os.path.join(root, TOOLCHAIN_FILE), "w", encoding="utf-8") as fh:
            fh.write('[toolchain]\nchannel = "1.95.0"\ncomponents = ["clippy"]\n')

        def write_wf(text):
            with open(
                os.path.join(root, WORKFLOW_DIR, "ci.yml"), "w", encoding="utf-8"
            ) as fh:
                fh.write(text)

        # ① 全部服从 ⇒ 绿
        write_wf(
            "jobs:\n  a:\n    steps:\n      - uses: dtolnay/rust-toolchain@master\n"
            "        with:\n          toolchain: 1.95.0\n          components: clippy\n"
            "      - uses: actions-rust-lang/setup-rust-toolchain@v1\n"
            "        with:\n          components: clippy\n"
        )
        channel, violations, files = judge(root, os.path.join(root, WORKFLOW_DIR))
        if not violations and channel == "1.95.0":
            print("  ok(1): 服从钉版（@master+输入 / setup 不给输入）⇒ 绿")
        else:
            print("  FAIL(1): 误判违例（violations=%s）" % violations)
            ok = False

        # ② @stable（跟随最新）⇒ 违例
        write_wf(
            "jobs:\n  a:\n    steps:\n      - uses: dtolnay/rust-toolchain@stable\n"
            "        with:\n          components: clippy\n"
        )
        _, violations, _ = judge(root, os.path.join(root, WORKFLOW_DIR))
        if len(violations) == 1 and "跟随最新版本" in violations[0]:
            print("  ok(2): @stable ⇒ 判违例（覆盖仓库钉版）")
        else:
            print("  FAIL(2): @stable 未被判违例（violations=%s）" % violations)
            ok = False

        # ③ 显式版本 ≠ 钉版 ⇒ 违例
        write_wf(
            "jobs:\n  a:\n    steps:\n      - uses: dtolnay/rust-toolchain@master\n"
            "        with:\n          toolchain: 1.99.1\n"
        )
        _, violations, _ = judge(root, os.path.join(root, WORKFLOW_DIR))
        if len(violations) == 1 and "≠ 仓库钉版" in violations[0]:
            print("  ok(3): toolchain=1.99.1 ≠ 钉版 ⇒ 判违例")
        else:
            print("  FAIL(3): 版本不一致未判违例（violations=%s）" % violations)
            ok = False

        # ④ 豁免标记 ⇒ 跳过
        write_wf(
            "jobs:\n  a:\n    steps:\n      # nt-toolchain-pin: exempt 只在 nightly 跑\n"
            "      - uses: dtolnay/rust-toolchain@nightly\n"
        )
        _, violations, _ = judge(root, os.path.join(root, WORKFLOW_DIR))
        if not violations:
            print("  ok(4): 豁免标记 ⇒ 跳过该步")
        else:
            print("  FAIL(4): 豁免未生效（violations=%s）" % violations)
            ok = False

        # ⑤ 没有 channel ⇒ rc=2，**不得当绿**
        with open(os.path.join(root, TOOLCHAIN_FILE), "w", encoding="utf-8") as fh:
            fh.write('[toolchain]\ncomponents = ["clippy"]\n')
        try:
            judge(root, os.path.join(root, WORKFLOW_DIR))
            print("  FAIL(5): 没有 channel 却没报错（结构上不可能失败）")
            ok = False
        except RuntimeError:
            print("  ok(5): 没有 channel ⇒ 判据无法判定 ⇒ rc=2（不假绿）")

        # ⑥ workflow 目录为空 ⇒ rc=2
        with open(os.path.join(root, TOOLCHAIN_FILE), "w", encoding="utf-8") as fh:
            fh.write('[toolchain]\nchannel = "1.95.0"\n')
        os.remove(os.path.join(root, WORKFLOW_DIR, "ci.yml"))
        try:
            judge(root, os.path.join(root, WORKFLOW_DIR))
            print("  FAIL(6): workflow 目录为空却没报错")
            ok = False
        except RuntimeError:
            print("  ok(6): workflow 目录为空 ⇒ 判据无法判定 ⇒ rc=2")
    finally:
        import shutil

        shutil.rmtree(tmp, ignore_errors=True)

    if ok:
        print("SELFTEST: ALL PASS（门可失败：死/活两态都判对）")
        return EXIT_OK
    print("SELFTEST: FAILED")
    return EXIT_VIOLATION


def main(argv=None):
    ap = argparse.ArgumentParser(description="工具链钉版一致性门：CI 不得跟着最新 stable 跑")
    ap.add_argument("--root", default=None, help="仓库根（默认当前目录）")
    ap.add_argument("--workflow-dir", default=None, help="workflow 目录（默认 .github/workflows）")
    ap.add_argument("--local", action="store_true", help="查本机 PATH 的 cargo/rustc 是否服从钉版")
    ap.add_argument("--strict", action="store_true", help="有违例即判红（退出码 1）")
    ap.add_argument("--selftest", action="store_true", help="跑合成夹具自证（不碰仓库）")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    root = os.path.abspath(args.root or os.getcwd())
    if args.local:
        try:
            channel = repo_channel(root)
            violations, facts = judge_local(channel)
        except RuntimeError as exc:
            print("[toolchain-pin] 判据无法判定：%s" % exc, file=sys.stderr)
            return EXIT_ERROR
        return report_local(channel, violations, facts, args.strict)
    wf_dir = args.workflow_dir or os.path.join(root, WORKFLOW_DIR)
    if not os.path.isabs(wf_dir):
        wf_dir = os.path.join(root, wf_dir)
    try:
        channel, violations, files = judge(root, wf_dir)
    except RuntimeError as exc:
        print("[toolchain-pin] 判据无法判定：%s" % exc, file=sys.stderr)
        return EXIT_ERROR
    return report(channel, violations, files, args.strict)


if __name__ == "__main__":
    sys.exit(main())
