#!/usr/bin/env python3
"""nt_provider_cert_seed.py — F11 认证数据填充清单生成器 (R7').

只读 + 打印，零写操作（门脚本纪律：除 stdout 外无副作用）。
输入: neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/provider_catalog.rs
输出: markdown 待填表 -- api_version 从 base_url 路径直读（如 /v1），
      eval/expiry 留空待人工逐条考证。禁批量猜（见 CORE-VERDICT-LOGIC P0-1）。

用法:
    python3 plugins/scripts/ops/nt_provider_cert_seed.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TARGET = (
    ROOT
    / "neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/provider_catalog.rs"
)

BLOCK_RE = re.compile(r"ProviderInfo\s*\{(.*?)\}\s*,?", re.DOTALL)
FIELD_RE = re.compile(r'^\s*(name|base_url)\s*:\s*"([^"]*)"', re.MULTILINE)
VERSION_RE = re.compile(r"/(v\d+|v\d+\.\d+|v\d+beta)\b")


def main() -> int:
    text = TARGET.read_text(encoding="utf-8")
    rows = []
    for m in BLOCK_RE.finditer(text):
        fields = dict(FIELD_RE.findall(m.group(1)))
        name = fields.get("name", "")
        base = fields.get("base_url", "")
        if not name:
            continue
        vm = VERSION_RE.search(base)
        rows.append((name, base, vm.group(1) if vm else "", "", ""))
    rows.sort()
    print("| name | base_url | api_version(直读) | eval(待考证) | expiry(待考证) |")
    print("|---|---|---|---|---|")
    for name, base, ver, ev, ex in rows:
        print(f"| {name} | {base} | {ver} | {ev} | {ex} |")
    print(f"\n# 共 {len(rows)} 条；api_version 有值表示 URL 自带，可直接转 sidecar 行。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
