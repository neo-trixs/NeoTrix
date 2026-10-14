#!/usr/bin/env bash
# check-codemap.sh — codemap 可信门（nt_mapgen 的 verifier）。
#
# 防的是「地图看着全、实际漏了整片」：迁移曾把 plugins/* 静默判进 "other"，
# 若无此门，拓扑与审计会长期少算 331 个文件而全绿。
#
# 只读仓库源码；缺图时重建 gitignored 的 .project-map/ scratch（非仓库内容）。
# 退出：0=可信；1=FAIL（schema/覆盖/分类任一红）；2=门自身无法判定。
# 用法：bash plugins/scripts/check-codemap.sh [--selftest] [--root .] [--map .project-map/codemap.json]
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_codemap_check.py" "$@"
