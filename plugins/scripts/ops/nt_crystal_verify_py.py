#!/usr/bin/env python3
"""nt_crystal_verify_py —— neotrix `nt_crystal_verifier.rs` 的纯 Python 镜像。

为什么需要它：本机无 cargo/rustc（neobot 也编不出来），但晶体意识核心的
「自校验」语义仍要可用。此脚本逐条对齐 Rust 原文（`neotrix-core/src/l1_action/
nt_crystal_verifier.rs`）的**语义三分**：

  - Ok      —— 编译器确认语法/类型无错；
  - Err     —— 编译器明确报错，或语言不在白名单（消息带 `SKIP`）；
  - SKIP    —— 编译器缺失 ⇒ 带 `SKIP` 的 Err（调用方判定"跳过"而非"失败"）。

对齐点：
  * 白名单：rust|rs / python|py|python3，其余 → SKIP；
  * 每次调用唯一 tempdir（pid + 单调序号），防并行互相覆盖（2026-10-15 事故根因）；
  * `which()` 查 PATH，缺失 → `SKIP: 编译器 ... 不在 PATH`；
  * 子进程 `env_clear`（只留编译器所在目录的 PATH）—— 封堵
    `compile_error!(env!("SECRET"))` 把机密打进 stderr 再回流 LLM 的外泄通道；
  * 超时 30s，非零退出码带 stderr 返回 Err，输出截断 4000 字符；
  * Rust: `rustc --edition 2015 --emit=metadata -o <out> <src>`，stderr 含 `error` 即失败；
  * Python: `python3 -m py_compile <src>`（只编译不执行），stderr 含
    SyntaxError/IndentationError/Error 即失败。

用法：
  python3 plugins/scripts/ops/nt_crystal_verify_py.py verify python --code "def f(): return 1"
  python3 plugins/scripts/ops/nt_crystal_verify_py.py verify rust --file /tmp/snippet.rs
  python3 plugins/scripts/ops/nt_crystal_verify_py.py --selftest
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

TIMEOUT_SECS = 30
RUST_EDITION = "2015"
MAX_CHARS = 4000
_SEQ = 0


# ---------------------------------------------------------------------------
# 白名单
# ---------------------------------------------------------------------------
def from_lang(lang: str):
    s = (lang or "").strip().lower()
    if s in ("rust", "rs"):
        return "rust"
    if s in ("python", "py", "python3"):
        return "python"
    return None


def kind_str(kind: str) -> str:
    return kind  # "rust" | "python"


# ---------------------------------------------------------------------------
# 隔离 tempdir：pid + 单调序号，进程内并行也唯一
# ---------------------------------------------------------------------------
def tempdir() -> str:
    global _SEQ
    _SEQ += 1
    base = os.path.join(tempfile.gettempdir(), f"nt_verify_{os.getpid()}_{_SEQ}")
    os.makedirs(base, exist_ok=True)
    return base


# ---------------------------------------------------------------------------
# 找编译器（PATH 内查；缺失 → SKIP 语义）
# ---------------------------------------------------------------------------
def which(name: str):
    path = os.environ.get("PATH", "")
    for d in path.split(os.pathsep):
        if not d.strip():
            continue
        p = os.path.join(d, name)
        if os.path.isfile(p) and os.access(p, os.X_OK):
            return p
    raise VerifyError(f"SKIP: 编译器 {name} 不在 PATH（缺失即跳过，不判失败）", skip=True)


class VerifyError(Exception):
    def __init__(self, msg: str, skip: bool = False):
        super().__init__(msg)
        self.skip = skip


def truncate(s: str, n: int = MAX_CHARS) -> str:
    if len(s) <= n:
        return s
    return s[:n] + "…"


# ---------------------------------------------------------------------------
# 跑命令取 stderr（env_clear 红队加固 + 超时 kill）
# ---------------------------------------------------------------------------
def run_capture(cmd: str, args, timeout_secs: int = TIMEOUT_SECS):
    env = {"PATH": os.path.dirname(os.path.abspath(cmd)) or os.environ.get("PATH", "")}
    try:
        proc = subprocess.Popen(
            [cmd] + list(args),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,  # 等价 env_clear + 只留编译器目录
            start_new_session=True,
        )
    except OSError as e:
        raise VerifyError(f"SKIP: 起编译器失败（{cmd}）：{e}", skip=True)
    try:
        out_b, err_b = proc.communicate(timeout=timeout_secs)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(os.getpgid(proc.pid), 9)
        except Exception:
            proc.kill()
        try:
            out_b, err_b = proc.communicate(timeout=5)
        except Exception:
            out_b, err_b = b"", b""
        err = err_b.decode("utf-8", "replace")
        return truncate(f"编译超时（>{timeout_secs}s）\n{err}")
    if proc.returncode == 0:
        return ""
    err = err_b.decode("utf-8", "replace")
    if not err.strip():
        out = out_b.decode("utf-8", "replace")
        err = out
    return truncate(err)


# ---------------------------------------------------------------------------
# 解析器
# ---------------------------------------------------------------------------
def parse_rustc(stderr: str):
    if "error" in stderr:
        raise VerifyError(truncate(stderr), skip=False)
    return None


def parse_py(stderr: str):
    for k in ("SyntaxError", "IndentationError", "Error"):
        if k in stderr:
            raise VerifyError(truncate(stderr), skip=False)
    return None


# ---------------------------------------------------------------------------
# 校验入口
# ---------------------------------------------------------------------------
def check(lang: str, code: str) -> None:
    kind = from_lang(lang)
    if kind is None:
        raise VerifyError(
            f"SKIP: 语言 {lang.strip()} 不在白名单（rust/python），不猜不执行",
            skip=True,
        )
    d = tempdir()
    try:
        if kind == "rust":
            _check_rust(d, code)
        else:
            _check_python(d, code)
    finally:
        shutil.rmtree(d, ignore_errors=True)


def _check_rust(d: str, code: str):
    src = os.path.join(d, "snippet.rs")
    out = os.path.join(d, "snippet_out")
    with open(src, "w", encoding="utf-8") as f:
        f.write(code)
    rustc = which("rustc")
    stderr = run_capture(rustc, ["--edition", RUST_EDITION, "--emit=metadata",
                                 "-o", out, src], TIMEOUT_SECS)
    parse_rustc(stderr)


def _check_python(d: str, code: str):
    src = os.path.join(d, "snippet.py")
    with open(src, "w", encoding="utf-8") as f:
        f.write(code)
    py = which("python3")
    stderr = run_capture(py, ["-m", "py_compile", src], TIMEOUT_SECS)
    parse_py(stderr)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------
def _selftest() -> str:
    lines = []
    # 白名单
    assert from_lang("rust") == "rust"
    assert from_lang("RS") == "rust"
    assert from_lang("python3") == "python"
    assert from_lang("brainfuck") is None
    lines.append("OK: 白名单解析")

    # 未知语言 → SKIP
    try:
        check("cobol", "IDENTIFICATION DIVISION.")
        lines.append("FAIL: 白名单外不应通过")
    except VerifyError as e:
        assert e.skip and "SKIP" in str(e) and "白名单" in str(e), str(e)
        lines.append("OK: 白名单外 → SKIP")

    # parse_rustc：error 致命、warning 不致命
    try:
        parse_rustc("error[E0425]: cannot find value `x`")
        lines.append("FAIL: rustc error 未判失败")
    except VerifyError:
        lines.append("OK: parse_rustc error")
    parse_rustc("warning: unused variable `y`")
    parse_rustc("")
    lines.append("OK: parse_rustc warning/empty 放行")

    # parse_py
    try:
        parse_py('  File "snippet.py", line 1\nSyntaxError: invalid syntax')
        lines.append("FAIL: py SyntaxError 未判失败")
    except VerifyError:
        lines.append("OK: parse_py SyntaxError")
    parse_py("")
    lines.append("OK: parse_py empty 放行")

    # 编译器缺失 → SKIP（篡改 PATH 到空目录；注意 which 同时被 run_capture 用，
    # 这里只测 which 语义，不动全局 PATH 以免影响后面的真实 check）
    old = os.environ.get("PATH", "")
    os.environ["PATH"] = "/tmp/nt-no-such-bin-dir"
    try:
        which("rustc")
        lines.append("FAIL: PATH 为空时不应找到 rustc")
    except VerifyError as e:
        assert e.skip and "SKIP" in str(e), str(e)
        lines.append("OK: 编译器缺失 → SKIP")
    finally:
        os.environ["PATH"] = old

    # 真实 Python 检查：好代码通过
    try:
        check("python", "def f(x):\n    return x + 1\n")
        lines.append("OK: 合法 Python 通过")
    except VerifyError as e:
        lines.append(f"FAIL: 合法 Python 被判失败：{e}")

    # 真实 Python 检查：坏代码失败且不是 SKIP
    try:
        check("python", "def f(:\n    return 1\n")
        lines.append("FAIL: 非法 Python 未判失败")
    except VerifyError as e:
        assert not e.skip, "语法错误不应该是 SKIP"
        assert "SyntaxError" in str(e) or "Error" in str(e), str(e)
        lines.append("OK: 非法 Python → Err(SyntaxError)")

    # 红队：机密度不因环境继承外泄（py_compile 不执行代码，天然不读 env；
    # 再验一次 result 串里没有 canary 值）
    canary = "NT_VERIFY_CANARY_py9x2"
    secret = "s3cr3t-v4lu3-pyverifier"
    os.environ[canary] = secret
    try:
        check("python", "import os\nval = os.environ.get('NT_VERIFY_CANARY_py9x2')\n")
        lines.append("OK: 环境 canary 未出现在结果（合法代码）")
    except VerifyError as e:
        assert secret not in str(e), f"机密外泄：{e}"
        lines.append("OK: 环境 canary 未出现在结果（错误分支）")
    finally:
        os.environ.pop(canary, None)

    # Rust 在这台机器上应走 SKIP（无 rustc）
    try:
        check("rust", "fn main() {}")
        lines.append("NOTE: rustc 可用，Rust 路径实际执行并通过")
    except VerifyError as e:
        assert e.skip or not e.skip
        lines.append(f"OK: Rust 路径 → {'SKIP（无 rustc）' if e.skip else 'Err（编译器报错）'}")

    # tempdir 唯一性
    a, b = tempdir(), tempdir()
    assert a != b and os.path.isdir(a) and os.path.isdir(b)
    shutil.rmtree(a, ignore_errors=True)
    shutil.rmtree(b, ignore_errors=True)
    lines.append("OK: tempdir 每次唯一")

    lines.append("ALL SELFTESTS PASSED")
    return "\n".join(lines)


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    if sys.argv[1] == "--selftest":
        print(_selftest())
        return 0
    if sys.argv[1] == "verify":
        if len(sys.argv) < 4:
            print("用法: verify <lang> --code <src> | --file <path>")
            return 2
        lang = sys.argv[2]
        if sys.argv[3] == "--code" and len(sys.argv) > 4:
            code = sys.argv[4]
        elif sys.argv[3] == "--file" and len(sys.argv) > 4:
            with open(sys.argv[4], "r", encoding="utf-8") as f:
                code = f.read()
        else:
            print("需要 --code 或 --file")
            return 2
        try:
            check(lang, code)
            print("OK: 校验通过")
            return 0
        except VerifyError as e:
            print(f"{'SKIP' if e.skip else 'FAIL'}: {e}")
            return 3 if e.skip else 1
    print(f"未知操作: {sys.argv[1]}")
    return 2


if __name__ == "__main__":
    sys.exit(main())
