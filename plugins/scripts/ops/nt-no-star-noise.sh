#!/usr/bin/env bash
# 只读。本脚本**绝不**修改任何文件（只读扫描 + 计数）。
#
# 门：代码注释里不得有装饰性符号（…）。
#
# ## 为什么需要门（2026-10-06 实测）
#
# 一次批量清理（`854d4131`，123 文件、4526→285）**当天**就被证明不够：
# 紧随其后的 4 个提交里又新增了 **21 行**带 的注释，其中一条 commit 标题就是
# `fix(l6/approval): 审批绑定内容指纹`。
# ⇒ 只要没有门，下一个窗口会照旧写，清理就变成永远还债的猫鼠游戏。
#
# ## 2026-10-20 重写：为什么不再自己 grep
#
# 旧实现有**两个结构缺陷**，都是「报 PASS 却判不到真问题」：
#
# ① **口径只覆盖 .rs**：本仓代码还有 .py（17 文件）/ .sh（22）/ .mjs（26），
#    合计 **1880 处**装饰符号在门的**射程之外** ⇒ 门绿着而仓库不干净。
# ② **判据是 diff 的 `+` 行**：CI 的干净检出上 `git diff HEAD` 为空 ⇒ 门**恒绿**，
#    结构上不可能判红（L8：「报 PASS 却结构上不可能失败」）。
#    实测：干净 worktree 上跑本门 ⇒ `PASS —— 相对 HEAD 无 .rs 改动` rc=0。
#
# ⇒ 新实现：**全树扫描**（不是 diff），判据交给 `nt_decor_noise.py`
#   （它按语言精确定位注释区：Rust 词法扫描 / Python `tokenize` / Shell 引号+heredoc
#   / MJS 字符串+模板+regex）⇒ **字符串字面量里的符号一律不误判**
#   （实测 2924 个 .rs 全量交叉校验，字符串字面量违规 0）。
#
# ## 为什么字符串字面量里的符号不判红
#
# 那些是**内容**不是装饰：断言消息（`assert_eq!(x, 3, "三个 handler …")`）、
# 运行时输出（`say "[worktree-gate] …"`，`.githooks/pre-push` 依赖该子串）。
# 删它们会改语义/破消费者 ⇒ 门只管**注释**。
set -euo pipefail

# 支持 `NT_REPO_ROOT` 覆盖：本门自己的单元测试要在**临时仓库**里跑，
#    否则会在真实仓库上误测（2026-10-06 首次自测就踩了这个：门 `cd` 到本仓，
#    于是「测试新仓库」实际测的是本仓未提交改动 ⇒ 三个场景结论全错）。
ROOT="${NT_REPO_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)}"
cd "$ROOT"

# 历史契约：本门曾接受 `[ref]` 参数（比对该 ref 的改动行）。
#    2026-10-20 起判据改为**全树扫描** ⇒ ref 不再有意义，但**继续接受**该参数
#    （task-index.json 的 tool 字段仍写着 `…sh [ref]`；删参数会让调用方报未知参数）。
REF="${1:-}"
if [ -n "$REF" ]; then
  printf '  (note) 本门已改为全树扫描，忽略 ref=%s\n' "$REF"
fi

RED=$'\033[31m'; GRN=$'\033[32m'; RST=$'\033[0m'

SCANNER="plugins/scripts/ops/nt_decor_noise.py"
if [ ! -f "$SCANNER" ]; then
  printf '%sBLOCKED%s —— 缺扫描器 %s（门无法判定 ⇒ 不放行也不误判）\n' "$RED" "$RST" "$SCANNER"
  exit 2
fi

# 全树扫描（不再看 diff ⇒ 干净检出上也能判红）
# `set -e` 下不能直接写 `if cmd; then` 后再取 `$?`（`fi` 之后的 `$?`
#    已被 `fi` 覆盖）⇒ 用 `set +e` 显式捕获退出码。
set +e
python3 "$SCANNER" --scan --root "$ROOT"
rc=$?
set -e

case "$rc" in
  0)
    exit 0
    ;;
  1)
    printf '\n'
    printf '  ⛔ 装饰符号在**注释**里是纯噪声（不携带语义，只增 diff 噪音）。\n'
    printf '  ⛔ 确有必要强调时改用普通文字（如「注意」「禁止」「关键」）。\n'
    printf '  ⛔ 自助修复：python3 plugins/scripts/ops/nt_decor_noise.py --clean --apply\n'
    printf '  ⛔ 字符串字面量里的符号**不判红**（那是内容：断言消息 / 运行时输出）。\n'
    exit 1
    ;;
  *)
    printf '%sBLOCKED%s —— 扫描器异常退出 rc=%s\n' "$RED" "$RST" "$rc"
    exit 2
    ;;
esac
