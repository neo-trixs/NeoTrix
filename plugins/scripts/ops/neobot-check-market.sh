#!/usr/bin/env bash
# 能力市场清单自洽门（2026-10-04）
#
# 它防的是什么：市场 `listable()` 只返回可上架的，所以没填 `market.*` 的
# 能力会从视图里彻底消失 —— 「不可见」又回来了，与本轮一路治的「有能力没接线」
# 完全同型。
#
# 真源纪律：「已上架」必须读**市场自己报的清单**（探针的 `market_listable`），
# 不能拿 canary 当地图 —— canary 是监视集合，不是市场集合，两者混用会把分母
# 算成「两个不同集合的和」，报出 `5/10` 这种无意义的数。判据统一走运行期探针，
# 与 neobot-check-emergence.mjs 同源。
#
# 报告 vs 阻断（照抄 nt_gate_coverage.py 的教训）：
#   - 「上架率低」是演进指标。当阻断 ⇒ 恒红 ⇒ 门被关 ⇒ 更坏。
#   - 但「清单不自洽」是缺陷 ⇒ 判红：
#       ① 互斥：listable ∩ unlisted = ∅
#       ② 完备：listable ∪ unlisted = 全部注册能力
#       ③ 反向一致：金丝雀主张接线的，能力树里必须有
#   - 拿不到证据也判红（不把「跑不出结果」当「没问题」）。
set -uo pipefail
# 2026-10-17 修：迁 plugins/scripts/ops 后根目录深一层（原 2 级落到 plugins/，本脚本曾空转/误判）
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
# ⛔ 2026-10-15 修（shellcheck SC2164）：原来是裸 `cd "$ROOT"`。
# cd 失败则门在错误目录下扫描 ⇒ 扫不到文件 ⇒ 恒绿（结构性哑绿）。
cd "$ROOT" || exit 2

echo "能力市场清单门（报告式：演进指标不当阻断）"
echo

# 2026-10-19：portable timeout —— macos-26 runner **没有 GNU timeout**（coreutils
#   不在镜像包列表；run-65 desktop 实证整步 0.07s 即败）。缺 timeout 时旧写法连
#   cargo 都不会被唤起，且 `2>&1 | grep` 会把 bash 的 "command not found" 吞进
#   管道（本地复现：无管道时可见、带管道时消失）⇒ 日志零线索。此外失败时原来
#   丢弃原始输出 ⇒ 无法定性；现改为先收 raw 再解析 + 失败时打印尾部。
if command -v timeout >/dev/null 2>&1; then
  raw="$(timeout 1800 cargo test -p neotrix --lib 运行期探针 -- --nocapture 2>&1)"
elif command -v gtimeout >/dev/null 2>&1; then
  raw="$(gtimeout 1800 cargo test -p neotrix --lib 运行期探针 -- --nocapture 2>&1)"
else
  raw="$(cargo test -p neotrix --lib 运行期探针 -- --nocapture 2>&1)"
fi
probe="$(printf '%s\n' "$raw" | grep -oE '^EMERGENCE_PROBE \{.*\}$' | head -1)"
if [ -z "$probe" ]; then
  echo "运行期探针跑不出结果 ⇒ 无法核对市场清单"
  echo "   以「拿不到证据」当「没问题」是错的 ⇒ 判红"
  echo "   ── 探针原始输出尾部（供定性；此前被丢弃）──"
  printf '%s\n' "$raw" | tail -20
  exit 1
fi
echo "${probe#EMERGENCE_PROBE }" > /tmp/nt-market-probe.json

python3 - <<'PY'
import json
import sys

d = json.load(open('/tmp/nt-market-probe.json'))

listed = d.get('market_listable') or []
unlisted = d.get('market_unlisted') or []
orphan = d.get('canary_expected_but_unregistered') or []
canary = d.get('canary') or []
never = d.get('never_invoked') or []
total = d.get('total')

print(f'  能力节点总数（运行期实测）：{total}')
print(f'  市场上架：{len(listed)}   未上架：{len(unlisted)}   金丝雀监视：{len(canary)}')
print()
# ── 审计新增：脚本收了 canary/never_invoked 证据却从不读 ──
# 原实现只打印 `len(canary)`，从不读 fired_count / healthy，也从不读 never_invoked
# ⇒「5 上架 / 0 未上架 / 5 金丝雀」全绿，而实际 invoked 全为 0（金丝雀 fired_count 恒 0）
#   ——「建成未用却看着健康」，正是本门本该拦的东西。
# 按本门既有定位（报告式：演进指标不当阻断），这里只报告不阻断。
cold = [c for c in canary if isinstance(c, dict) and (c.get('fired_count') or 0) == 0]
if never:
    print(f'  [WARN] 注册但从未被调用：{len(never)} 项')
    for v in never[:8]:
        print(f'      NEVER  {v.get("id", v) if isinstance(v, dict) else v}')
    if len(never) > 8:
        print(f'      ...另有 {len(never) - 8} 项')
else:
    print('  [OK] 注册但从未被调用：0 项')
if cold:
    print(f'  [WARN] 金丝雀 fired_count == 0：{len(cold)}/{len(canary)} 项（存在但从未触发）')
    for c in cold[:8]:
        print(f'      COLD    {c.get("id", c)}')
elif canary:
    print(f'  [OK] 金丝雀全部有触发记录（{len(canary)} 项）')
print()
print('  -- 已上架（license/version/category 齐备）--')
for i in listed:
    print(f'    OK  {i}')
if not listed:
    print('    （无）')
print()
print('  -- 尚未上架（静默消失的那批）--')
for i in unlisted:
    print(f'    MISSING  {i}')
if not unlisted:
    print('    （无）')
print()

fail = []

# 不变量 1：互斥 —— 同一个能力不能既上架又被拦。
both = sorted(set(listed) & set(unlisted))
if both:
    fail.append(f'listable 与 unlisted 交集非空：{both}')

# 不变量 2：完备 —— 两个集合必须无缝拼成全集。
# 第一版就是把 canary 当地图，分母混了不同集合，才报出 5/10。
if total is not None and (len(listed) + len(unlisted)) != total:
    fail.append(
        f'清单不完备：上架 {len(listed)} + 未上架 {len(unlisted)} = '
        f'{len(listed) + len(unlisted)} != 实测总数 {total}'
    )

# 不变量 3：反向一致 —— 金丝雀主张接线的，能力树里必须有。
if orphan:
    fail.append(f'金丝雀主张但能力树没有：{orphan}')

den = total if isinstance(total, int) and total > 0 else len(listed) + len(unlisted)
pct = (len(listed) * 100 // den) if den else 0
print(f'  -- 上架率：{len(listed)}/{den} = {pct}%（演进指标，不判红）--')

if fail:
    for f in fail:
        print(f'\n  FAIL  {f}')
    print('\n  市场清单不自洽 ⇒ 判红（报告式指标不当阻断，不自洽当阻断）')
    sys.exit(1)
print('\n  PASS  市场清单自洽（互斥 + 完备 + 反向一致）')
PY
