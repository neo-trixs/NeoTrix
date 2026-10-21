#!/usr/bin/env bash
# check-isolated-verify.sh — 隔离验证器的 shell 包装（2026-10-21）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_isolated_verify.py` —— 只放 ops/ 的 py 不进
#   主循环（同型先例：check-clippy-baseline.sh / check-clippy-coverage.sh）。
#   ⇒ 壳 + py 两层，判据**不复刻**，全在 py 侧。
#
# 这道「工具」管什么（治本仓反复手工做的事）：
#   共享工作树里多个窗口并行改同一批文件 ⇒ 在工作树里跑门/跑测试，失败可能
#   来自**别人在途的 WIP**，结论不可归因。本仓此前的标准做法是手工三步：
#     git archive HEAD | tar -x -C <tmp>   # 造干净树
#     # 只把我声明的路径的 diff 打进去
#     cd <tmp> && <跑门 / 跑测试>
#   本窗一轮里手工搭了 5 次这样的树，每搭一次都是一段易错的 shell。
#   ⇒ 这里的壳把那三步脚本化，并让结论变成**机器可读 JSON**。
#
# 隔离边界（判据在 py 侧，这里只做转发）：
#   - 隔离树 = `git archive <commit>` 解出来的快照（不含 .git、不含未跟踪文件）；
#   - 树里相对基线的差异**只允许**出现在**声明集**路径上，否则 rc=2；
#   - 命令在树内执行，CARGO_TARGET_DIR 指向临时目录 ⇒ 不污染共享 target/。
#
# 用法:
#   bash plugins/scripts/check-isolated-verify.sh --declared <声明清单> \
#        --from-worktree --run "<命令>" [--strict] [--json <file>]
#   bash plugins/scripts/check-isolated-verify.sh --declared <清单> --patch <diff> --run "<命令>"
#   bash plugins/scripts/check-isolated-verify.sh --selftest
#
# 退出码（全仓统一口径）:
#   0 通过；1 违例（--strict 下命令失败）；2 **判据无法判定**
#   （读不到真源 / 声明集为空 / 补丁打不上 / 补丁越出声明集 ⇒ 宁可 rc=2 也不许假绿）。
#
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_isolated_verify.py" --root "$ROOT" "$@"
