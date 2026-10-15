#!/usr/bin/env bash
# S0 token 漂移门：生产表面的硬编码色值必须落在 token 允许集内。
#
# 允许集从 crates/nt-design-tokens/src/nt_color.rs 动态提取（加色自动跟上，
# 本脚本内不硬编码任何色值）。用法：./check-token-drift.sh [--help]
# 干净即 PASS 一行；漂移即点名 文件:行 并非 0。
# 可移植：只用 POSIX + grep/sort，不用 mapfile/关联数组（macOS bash 3.2 可跑）。
#
# 扫描面（只扫样式/标记/矢量；.rs 不扫——Rust 侧消费走 nt-design-tokens crate，
# 另有 semantic_resolves_to_primitive 门；注释里的 "golden" 类 prose 不属漂移）：
#   src-tauri/（除 target/、gen/、node_modules/）、docs/.vitepress/（缺即跳过，
#   不报错）、spike-ui/
# 豁免（显式，非静默）：spike-ui/index.html 的 #a00 —— R4-0 一次性 spike，
# 不进生产；生产化前必须清掉本豁免。
set -eu

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
TOKEN_RS="$ROOT/crates/nt-design-tokens/src/nt_color.rs"
ALLOW_FILE="$(mktemp /tmp/nt-token-allow.XXXXXX)"
trap 'rm -f "$ALLOW_FILE"' EXIT INT TERM

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
    echo "用法：$0 —— S0 token 漂移门（色值允许集源自 nt_color.rs，无参即跑）"
    exit 0
fi

# 允许集：一行一 hex（小写归一）。
grep -rhoE '#[0-9A-Fa-f]{3,8}' "$TOKEN_RS" | tr 'A-F' 'a-f' | sort -u > "$ALLOW_FILE"
if [[ ! -s "$ALLOW_FILE" ]]; then
    echo "FAIL: 允许集为空（nt_color.rs 无色值？门自检失败）"
    exit 2
fi
ALLOW_N="$(wc -l < "$ALLOW_FILE" | tr -d ' ')"

# 显式豁免表（加豁免必须同步改本注释）。
is_exempt() {
    if [[ "$1" == "spike-ui/index.html" && "$2" == "#a00" ]]; then
        return 0
    fi
    return 1
}

fail=0
scan_dir() {
    if [[ ! -d "$ROOT/$1" ]]; then
        echo "跳过缺失目录：${1}（不报错）"
        return 0
    fi
    # 中转临时文件（bash 3.2 管道 + set -e 纠缠，文件循环最稳）。
    # -o 逐个输出：行形为 文件:行:hex（hex 即末段，无需内层再提，顺带避开
    # bash 3.2 `var=$(管道)` 在 set -u 下的怪癖）。
    hits="$(mktemp /tmp/nt-token-hits.XXXXXX)"
    grep -rnoE --include='*.css' --include='*.html' --include='*.ts' --include='*.tsx' --include='*.svg' '#[0-9A-Fa-f]{3,8}' "$ROOT/$1" --exclude-dir=target --exclude-dir=gen --exclude-dir=node_modules 2>/dev/null > "$hits" || true
    while IFS= read -r hit; do
        hex="${hit##*:}"
        hex="$(printf '%s' "$hex" | tr 'A-F' 'a-f')"
        front="${hit%:*}"
        line="${front##*:}"
        file="${front%:*}"
        rel="${file#$ROOT/}"
        if grep -qxF "$hex" "$ALLOW_FILE"; then
            continue
        fi
        if is_exempt "$rel" "$hex"; then
            echo "豁免：${rel} ${hex}（spike 非生产，生产化前清）"
            continue
        fi
        echo "漂移：${rel} ${hex}（不在 token 允许集内）"
        echo "DRIFT" >> "$DRIFT_FLAG"
    done < "$hits"
    rm -f "$hits"
    return 0
}

# 漂移标记（子 shell/管道吞退出码，用文件标记代替）。
DRIFT_FLAG="$(mktemp /tmp/nt-token-driftflag.XXXXXX)"
: > "$DRIFT_FLAG"
trap 'rm -f "$ALLOW_FILE" "$DRIFT_FLAG"' EXIT INT TERM
scan_dir "src-tauri"
scan_dir "docs/.vitepress"
scan_dir "spike-ui"

if [[ -s "$DRIFT_FLAG" ]]; then
    fail=1
fi

if [[ "$fail" -eq 0 ]]; then
    echo "PASS: token 漂移门（允许集 $ALLOW_N 色，生产表面零漂移）"
fi
exit "$fail"
