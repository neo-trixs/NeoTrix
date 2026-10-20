#!/usr/bin/env python3
"""nt_web_prowler —— 封装 neotrix 原生 web_search / web_fetch 的外部检索通道。

用途：把 neotrix 已有的 Rust 层联网能力（`crates/neotrix-neobot/src/nt_web.rs`：
`web_search` Bing RSS → Wikipedia 回退；`web_fetch` SSRF 防护抓取）暴露为可
命令行调用的检索工具，供 §5 对标表补来源链接、P3-10 外部检索补齐使用。

依赖：本机已编译的 neobot 二进制（`cargo build -p neobot` 或 `cargo build --release`）。
本脚本通过子进程调用 `bin/neobot` 的 `web-search` / `web-fetch` 子命令；
若你的 bin 还未暴露这两个子命令，先按下文「给维护者的补丁」加上。

环境变量：
  NEOBOT_BASE_URL_ALLOWLIST  逗号分隔主机名，放行自建/公网检索域名；
  NEOTRIX_HOME               KB 与配置目录隔离（默认按现有规则）。
  HTTPS_PROXY / HTTP_PROXY   如需走代理，按 nt_web.rs proxy_for_url 口径。

用法：
  python3 plugins/scripts/ops/nt_web_prowler.py search "Claude Code permission mode" 10
  python3 plugins/scripts/ops/nt_web_prowler.py fetch "https://docs.claude.com/en/docs/claude-code/overview"
  python3 plugins/scripts/ops/nt_web_prowler.py --selftest
"""

import json
import os
import subprocess
import sys

NEOBOT_BIN = os.environ.get("NEOBOT_BIN", os.path.join("target", "release", "neobot"))


def _run(cmd: list[str]) -> tuple[int, str, str]:
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
        return p.returncode, p.stdout, p.stderr
    except FileNotFoundError:
        return 127, "", f"neobot binary not found at {NEOBOT_BIN!r}; run `cargo build -p neobot --release` first"
    except subprocess.TimeoutExpired:
        return 124, "", "neobot call timed out (120s)"


def search(query: str, count: int = 10) -> str:
    rc, out, err = _run([NEOBOT_BIN, "web-search", "--query", query, "--count", str(count)])
    if rc != 0:
        return f"ERROR: neobot web-search failed (rc={rc}): {err.strip() or out.strip()}"
    return out.strip()


def fetch(url: str) -> str:
    rc, out, err = _run([NEOBOT_BIN, "web-fetch", "--url", url])
    if rc != 0:
        return f"ERROR: neobot web-fetch failed (rc={rc}): {err.strip() or out.strip()}"
    return out.strip()


def selftest() -> str:
    """全离线自证：参数校验、二进制存在性、错误路径不炸。"""
    lines = []
    # 1. 二进制存在性
    if not os.path.exists(NEOBOT_BIN):
        lines.append(f"WARN: {NEOBOT_BIN} 不存在，需先 `cargo build -p neobot --release`")
    else:
        lines.append(f"OK: 找到 neobot 二进制 {NEOBOT_BIN}")
    # 2. 空查询应失败（fail-closed）
    rc, _, _ = _run([NEOBOT_BIN, "web-search", "--query", "", "--count", "1"])
    lines.append(f"OK: 空查询非零退出 (rc={rc})" if rc != 0 else "WARN: 空查询未被拒绝")
    # 3. 非 http(s) URL 应失败
    rc, _, _ = _run([NEOBOT_BIN, "web-fetch", "--url", "ftp://example.com/x"])
    lines.append(f"OK: 非 http(s) URL 被拒 (rc={rc})" if rc != 0 else "WARN: 非 http(s) URL 未被拒")
    return "\n".join(lines)


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    op = sys.argv[1]
    if op == "search":
        if len(sys.argv) < 3:
            print("用法: nt_web_prowler.py search <query> [count]")
            return 2
        count = int(sys.argv[3]) if len(sys.argv) > 3 else 10
        print(search(sys.argv[2], count))
        return 0
    if op == "fetch":
        if len(sys.argv) < 3:
            print("用法: nt_web_prowler.py fetch <url>")
            return 2
        print(fetch(sys.argv[2]))
        return 0
    if op == "--selftest":
        print(selftest())
        return 0
    print(f"未知操作: {op}")
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
