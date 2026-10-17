#!/bin/bash
# Table-**已删除** 门 —— 「影子派发表（Table）不得复活」（S4 后）。
#
# 背景（2026-10-09）：S2 把**生产派发面**从 `dispatch::Table` 切到脊柱
#   （`nt_agent.rs:2090` + `nt_crystal_serve.rs:565`）。切换后 Table 在生产侧
#   沦为**影子**，但它仍是「脊柱 ⊋ 派发表」这一风险的**唯一回归对照组**
#   （`spine::dispatch_facade_tests::门面与dispatch语义等价` 用 `via_table` 做对照）。
#
# ── S4 已完成（2026-10-09）──────────────────────────────────────────
# 本门最初是「冻结 Table 角色为仅测试对照组」；S4 **把 Table 整个删掉**了
# （`sync_node_into_spine` 改从脊柱 `as_fn_ptr()` 取 fn 指针，
#   `register_dispatcher` 变单存储并恢复诚实 `Err`）。
# ⇒ 本门**已反转为棘轮归零**：Table 的任何残留（定义、读、写）
#    都判红，且基线为 **0** ⇒ 「复活即红」，这是删表后唯一诚实的门。
#
# 替换掉它的替代证据是 `production_reachability_tests`（4 条，直接对
# 生产派发面断言），已用变异测试证明**能红**。
#
# ⛔ 为什么不靠 `#[deprecated]` 就够了：
#    本仓 2026-10-08 已移除 `#![deny(warnings)]`（见 `Cargo.toml`
#    `[workspace.lints.clippy]` 注释：曾产生 6812 条 denied 告警）。
#    ⇒ 弃用告警**不会被任何机制拦截** ⇒ 那是「报 PASS 却结构上不可能失败」
#    的同型（L8 绿色≠有效）。本门才是真门。
#
# ── 判据 ────────────────────────────────────────────────────────────
#   扫全仓源码里的 Table 残留符号（定义 / 读 / 写）。
#   ⛔ **不再区分测试与生产**：Table 已整体删除，任何残留都是违规
#      （含测试里的 `via_table` 对照臂 —— 它随被测对象一起删掉了）。
#   ⇒ 基线恒为 0；命中即红。
#
# ⚠️ **已犯并已修的两个坑（写下来防止重犯）**：
#   ① 首版未过滤注释行 ⇒ `spine.rs:129` 的**文档注释**里提到
#      `sync_spine_into_dispatch` 被当成生产读 ⇒ 误报。本仓铁律
#      「门分不清字符串字面量/注释」(L14) 在此再次生效，故扫描须排除
#      `//` / `///` / `*` 开头的行。
#   ③ 首版判据写反：`gate=0`（文件内无测试段）时 `ln > 0` 恒真 ⇒ 全部命中被跳过
#      ⇒ 门**结构上不可能失败**。用植入真实违规的夹具实测才发现（RC 仍为 0）。
#      ⇒ 「门必须先证明自己能红」不是形式主义，本门自己就栽在这里。
#   ② `set -u` 下 bash 3.2（macOS 默认）会把变量名后面的**全角标点**
#      并进变量名 ⇒ `并登记进 $BASELINE；` 报 `BASELINE?: unbound variable`。
#      ⇒ 本门所有变量展开一律写 `${...}`。
#
# ── 2026-10-18 判据收窄（带证据；不是基线调整）──────────────────────
#   原 SYMS 含裸 `registered_count`。新统一枢纽 `CapabilityHub`（44218e614，
#   2026-10-13）**合法**定义 `HubReport::registered_count()`；本门实测 5 处
#   命中全部是 HubReport API 与测试断言（`nt_hub.rs:154/384/426/566` +
#   `neotrix-neobot/src/nt_capability_hub.rs:801`），与已删的 `dispatch::Table`
#   无关 —— 「同名 ≠ 同一符号」（AGENTS §4.2）。故该符号移出命中集。
#   Table 复活必带定义 `type Table` / `fn table()` 或调用 `dispatch::dispatch(`
#   / `sync_spine_into_dispatch` 之一 ⇒ 仍会红。收窄后注入 `type Table`
#   夹具实测 rc=1（2026-10-18，干净 checkout `e08eea046` 后复验）。
#
# ⚠️ **本门已知的洞（如实记账，别当它不存在）**：
#   ① 「`#[cfg(test)]` 在前即测试代码」是**行序启发式**。若某文件把
#      `#[cfg(test)] mod` 写在**末尾**而生产代码在其**之后**，该生产命中会被
#      误判为合法测试代码 ⇒ 本门漏报。本仓现状无此形态，但**形态一变即失效**。
#   ② 基线条数可被人为上调而不触发任何告警（与 `check-naming.sh` 同款洞：
#      「同时上调基线 + 新增违规」与「无变化」不可区分）。
#   ⇒ 故基线**不得**在本 PR 里上调；下调需带干净检出的重测证据（R-SCAN-3）。
#
# ⛔ 本门是**纯只读**扫描（find/grep/cut），无任何写操作（R-SCAN-4 纪律）。
set -uo pipefail

BASELINE="$(dirname "$0")/table-oracle-baseline.txt"
DEF="crates/nt-core-capability-tree/src/dispatch.rs"   # 定义处，排除
ROOTS="neotrix-core/src crates"

SYMS='dispatch::dispatch\(|sync_spine_into_dispatch|type Table|fn table\(\)'
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
: > "$TMP/hits"

for root in $ROOTS; do
  [ -d "$root" ] || continue
  find "$root" -name '*.rs' -type f | while IFS= read -r f; do
    [ "$f" = "$DEF" ] && continue
    # ⛔ S4 后 gate 变量已无用（不再豁免测试代码），保留仅为日志定位
    gate=$(grep -n '#\[cfg(test)\]' "$f" 2>/dev/null | head -1 | cut -d: -f1)
    gate=${gate:-0}
    grep -nE "$SYMS" "$f" 2>/dev/null | grep -vE ':[[:space:]]*(//|/\*|\*)' \
      | cut -d: -f1 | while IFS= read -r ln; do
      [ -z "$ln" ] && continue
      # ⛔ 首版这里写成 `[ "$ln" -gt "$gate" ] && continue`，是**反的**：
      #    文件内无 #[cfg(test)] 时 gate=0，而任意行号都 > 0
      #    ⇒ **全部命中被跳过** ⇒ 门结构上不可能失败（植入真实违规实测仍 PASS）。
      #    正解：必须 gate>0（该文件确有测试段）**且** 命中位于其之后，才算测试代码。
      printf '%s:%s\n' "$f" "$ln" >> "$TMP/hits"
    done
  done
done

sort -u "$TMP/hits" -o "$TMP/hits"
grep -vE '^\s*(#|$)' "$BASELINE" 2>/dev/null | sort -u > "$TMP/base" || : > "$TMP/base"
: > "$TMP/new"
COUNT=0
while IFS= read -r f; do
  [ -z "$f" ] && continue
  COUNT=$((COUNT+1))
  grep -Fxq "$f" "$TMP/base" || printf '%s\n' "$f" >> "$TMP/new"
done < "$TMP/hits"

LIMIT=$(wc -l < "$TMP/base" | tr -d ' ')
stale=0
while IFS= read -r a; do
  [ -z "$a" ] && continue
  grep -Fxq "$a" "$TMP/hits" || { echo "  (基线已失效，可下调) $a"; stale=$((stale+1)); }
done < "$TMP/base"

NEWCOUNT=$(wc -l < "$TMP/new" | tr -d ' ')
echo "=== Table-oracle 门 ==="
echo "Table 残留命中: $COUNT (基线 ${LIMIT}，S4 后应恒为 0)"

if [ "$NEWCOUNT" -gt 0 ]; then
  echo "FAIL: ${NEWCOUNT} 处 Table 残留 —— 影子派发表被复活，脊柱真源被绕过："
  sed 's/^/  x /' "$TMP/new"
  echo
  echo "处置：S4 已删 Table ⇒ 这些符号不应再存在（含测试里的对照组）。"
  echo "      派发一律走 spine::dispatch；取 fn 指针走 executor.as_fn_ptr()。"
  echo "      ⛔ 基线不得上调 —— 上调会让本门重新变成恒绿。"
  exit 1
fi

echo "PASS: 全仓无 Table 残留（${COUNT} 命中，基线 ${LIMIT}）。"
echo "PASS 的含义：影子表未被复活。若你**正在**复活它，本门会红。"
[ "$stale" -gt 0 ] && echo "提示：$stale 条基线已失效 => 可下调（下调不需本门判红）"
exit 0