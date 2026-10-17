#!/usr/bin/env python3
"""nt_molt.py — 蜕皮引擎：任务载体的「时态最优」校验与执行（2026-10-17 立）

## 为什么必须有这个工具（不是"再来一遍人工清理"）

本仓的丢失形态反复出现同一形状：**文件只追加、不蜕皮**。
`sessions/` 清理请求被提过三遍；收入台账要靠"只刷新头数字，不重写历史"打补丁。
最贵的实例是 `TODO.yml` 本身（2026-10-17 实测）：

- `meta.generated_at` 停在 2026-09-20，`meta.context` 写着一个月前的编译修复上下文；
- 21 个条目里 6 个是测试夹具（`parent`/`blockable`/`child`，`created: "2026-13-02"`
  —— 月份 13 的非法日期，没有任何门发现）；
- 全文件声称「由 `neotrix todo sync` 生成，禁止手改」，而该子命令**早已随
  kanban 一起删除**（`neotrix-core/src/entry/todo.rs` 实测返回 Err）——
  两个 pre-commit 钩子仍在假装调用它，三处文档仍在引用它。

⇒ 结论（用户 2026-10-17 指令原文）：「文件要做到实时的蜕皮清理旧的信息数据，
   避免不断的追加造成混乱和冗余，要实现每个时态的最优性。」
   协议本体见 `DOCUMENTATION-MAP.md` §四「时态模型」。

## 判据（对 `TODO.yml`，缺一即 FAIL）

- **R1 外皮**：`meta.updated_at` 合法且存在；`meta.total_items` == 条目实数。
- **R2 蜕皮**：条目 `status` ∈ {pending, in_progress, blocked}。
  `done`/`completed`/`cancelled` **不得留在文件里**——完成即退场，
  证据在完成它的 commit 与交接件（git 历史即归档）。
  未知 status 同样 FAIL（防拼写漂移静默积压）。
- **R3 唯一性**：条目 `id` 非空且唯一。
- **R4 时点**：`updated` 必须合法可解析（`YYYY-MM-DD` 或 ISO datetime）；
  `created` 若存在同样校验。`2026-13-02` 这类须被抓住。

## 建议（advisory，不阻断，rc 不变）

- `updated` 距今超过 `NT_MOLT_STALE_DAYS`（默认 30）天 ⇒ 提示确认或蜕皮。
  陈旧条目本身就是"追加不蜕皮"的化石，先让它可见。

## 边界（刻意不做的事）

- ⛔ **不自动改写**：`--check` 永远只读；改文件必须显式 `--apply`
  （预提交场景由 hook 拒绝并给出修法，hook 不替人做提交决策）。
- ⛔ **不猜测"完成"**：只认显式 status；条目是否真的做完由人/门裁决。
- ⛔ **不检查文案真伪**（"X 已接线"这类）—— 那是 `check-doc-claims.sh` 的职责。
- 策略表当前只登记 `TODO.yml`。第二批扩展点（roadmap/followup 类"将来的动作
  文件"）在协议文档 §四 已定义，但须逐文件立判据后再进本表，
  ⛔ 不做通用 YAML 扫描器（判据一宽就成误报机器）。

## 退出码

    --check:   0 = 通过；1 = 有违规；2 = 环境/用法错（含 PyYAML 缺失、文件不存在）
    --strict:  与 --check 同义（供元门 Q2 / CI 调用；advisory 不阻断）
    --apply:   0 = 蜕皮完成（或无事可做）；1 = 有 --apply 修不了的违规（需人工）
    --selftest: 0 = 全部夹具按预期（死判死、活判活）；2 = 任一夹具判错
"""

from __future__ import annotations

import argparse
import copy
import datetime as _dt
import os
import sys
import tempfile
from pathlib import Path

try:
    import yaml
except ImportError:  # pragma: no cover
    print("[molt] ERROR: 需要 PyYAML（pip install pyyaml）", file=sys.stderr)
    sys.exit(2)

# ── 策略常量 ─────────────────────────────────────────────────────────────

ACTIVE_STATUSES = {"pending", "in_progress", "blocked"}
# 已终结/已退场的状态名：它们出现在文件里 = R2 违规（须 --apply 退场）
TERMINAL_STATUSES = {
    "done", "completed", "finished", "closed", "cancelled", "canceled", "dropped",
}
PRIORITIES = {"low", "medium", "high", "critical"}

HEADER = (
    "# NeoTrix 唯一任务数据源 —— 蜕皮制（DOCUMENTATION-MAP.md §四）\n"
    "# 规则：只存未完成项；完成即退场（证据在 commit 与交接件）。\n"
    "# 校验：python3 plugins/scripts/ops/nt_molt.py --check（pre-commit 接线）\n"
    "# 修法：python3 plugins/scripts/ops/nt_molt.py --apply\n"
)


def repo_root() -> Path:
    here = Path(__file__).resolve()
    # plugins/scripts/ops/nt_molt.py → 上溯 3 级为仓库根
    for parent in here.parents:
        if (parent / ".git").exists():
            return parent
    return here.parents[3]


def parse_dt(value) -> _dt.datetime | None:
    """接受 date / datetime / ISO 字符串；非法返回 None。"""
    if isinstance(value, _dt.datetime):
        return value
    if isinstance(value, _dt.date):
        return _dt.datetime(value.year, value.month, value.day)
    if not isinstance(value, str):
        return None
    s = value.strip()
    if not s:
        return None
    try:
        return _dt.datetime.fromisoformat(s.replace("Z", "+00:00"))
    except ValueError:
        return None


def check_model(model, stale_days: int) -> tuple[list[str], list[str]]:
    """返回 (failures, advisories)。纯函数，不读写文件。"""
    fails: list[str] = []
    adv: list[str] = []

    if not isinstance(model, dict):
        return ["文件顶层不是映射（meta/items 结构缺失）"], adv

    meta = model.get("meta")
    items = model.get("items")

    # ── R1 外皮 ──────────────────────────────────────────────
    if not isinstance(meta, dict):
        fails.append("R1: meta 缺失或非映射")
    else:
        if parse_dt(meta.get("updated_at")) is None:
            fails.append(
                "R1: meta.updated_at 缺失或非法（须 YYYY-MM-DD 或 ISO datetime）"
            )
        total = meta.get("total_items")
        if not isinstance(total, int) or isinstance(total, bool):
            fails.append("R1: meta.total_items 缺失或非整数（头数字必须可核）")

    if not isinstance(items, list):
        fails.append("R2: items 缺失或非列表")
        return fails, adv

    if isinstance(meta, dict) and isinstance(meta.get("total_items"), int):
        if meta["total_items"] != len(items):
            fails.append(
                f"R1: meta.total_items={meta['total_items']} 与条目实数 {len(items)} 不符"
                "（头数字撒谎 ⇒ 下一个 agent 读到错的总量）"
            )

    # ── R2/R3/R4 逐条 ────────────────────────────────────────
    seen_ids: dict[str, int] = {}
    today = _dt.datetime.now().astimezone()
    for i, item in enumerate(items):
        pos = i + 1
        if not isinstance(item, dict):
            fails.append(f"R2: 第 {pos} 条不是映射")
            continue
        iid = item.get("id")
        if not isinstance(iid, str) or not iid.strip():
            fails.append(f"R3: 第 {pos} 条缺 id")
        else:
            if iid in seen_ids:
                fails.append(f"R3: id 重复：'{iid}'（第 {seen_ids[iid]} 条与第 {pos} 条）")
            else:
                seen_ids[iid] = pos

        title = item.get("title")
        if not isinstance(title, str) or not title.strip():
            fails.append(f"R2: 第 {pos} 条（{iid or '?'}）缺 title")

        status = item.get("status")
        if status in TERMINAL_STATUSES:
            fails.append(
                f"R2: '{iid or '第 ' + str(pos) + ' 条'}' status={status} —— "
                "已完成条目须蜕皮退场（--apply；证据在 commit/交接件，git 历史即归档）"
            )
        elif status not in ACTIVE_STATUSES:
            fails.append(
                f"R2: '{iid or '第 ' + str(pos) + ' 条'}' status={status!r} 非法"
                f"（合法：{sorted(ACTIVE_STATUSES)}）"
            )

        prio = item.get("priority")
        if prio not in PRIORITIES:
            fails.append(
                f"R2: '{iid or '第 ' + str(pos) + ' 条'}' priority={prio!r} 非法"
                f"（合法：{sorted(PRIORITIES)}）"
            )

        updated = parse_dt(item.get("updated"))
        if updated is None:
            fails.append(f"R4: '{iid or '第 ' + str(pos) + ' 条'}' updated 缺失或非法")
        elif status in ACTIVE_STATUSES:
            age = (today - updated.replace(tzinfo=today.tzinfo)).days
            if age > stale_days:
                adv.append(
                    f"[陈旧 {age}d] '{iid}'（{title}）—— 确认仍开放则更新 updated，"
                    "已死则 --apply 退场"
                )
        created = item.get("created")
        if created is not None and parse_dt(created) is None:
            fails.append(f"R4: '{iid or '第 ' + str(pos) + ' 条'}' created 非法：{created!r}")

    return fails, adv


# ── 文件级操作 ───────────────────────────────────────────────────────────

def load_file(path: Path):
    with path.open(encoding="utf-8") as fh:
        return yaml.safe_load(fh)


def apply_molt(model, today: str) -> tuple[dict, list[str]]:
    """剔除终结态条目，重算头数字。返回 (新模型, 退场 id 列表)。"""
    removed: list[str] = []
    items = model.get("items") or []
    kept = []
    for item in items:
        if isinstance(item, dict) and item.get("status") in TERMINAL_STATUSES:
            removed.append(str(item.get("id", "?")))
        elif isinstance(item, dict) and item.get("status") not in ACTIVE_STATUSES:
            # 未知状态不静默丢：留给 --check 报错，需要人工裁决
            kept.append(item)
        else:
            kept.append(item)
    if not removed:
        return model, []
    model["items"] = kept
    meta = model.setdefault("meta", {})
    meta["updated_at"] = today
    meta["total_items"] = len(kept)
    return model, removed


def dump_model(model, path: Path) -> None:
    body = yaml.safe_dump(
        model, allow_unicode=True, sort_keys=False, default_flow_style=False, width=100
    )
    path.write_text(HEADER + body, encoding="utf-8")


def run_check(path: Path, stale_days: int, quiet: bool = False) -> int:
    try:
        model = load_file(path)
    except FileNotFoundError:
        print(f"[molt] ERROR: 文件不存在：{path}", file=sys.stderr)
        return 2
    except yaml.YAMLError as exc:
        print(f"[molt] FAIL: YAML 解析失败：{exc}", file=sys.stderr)
        return 1

    fails, adv = check_model(model, stale_days)
    if adv and not quiet:
        for a in adv:
            print(f"[molt]   # {a}")
    if fails:
        print(f"[molt] FAIL —— {path.name} 有 {len(fails)} 项违规：", file=sys.stderr)
        for f in fails:
            print(f"[molt]   x {f}", file=sys.stderr)
        print(
            "[molt] 修法：完成条目用 `python3 plugins/scripts/ops/nt_molt.py --apply` 退场；"
            "日期/结构类违规须人工订正",
            file=sys.stderr,
        )
        return 1
    items = model.get("items") or []
    print(f"[molt] OK —— {path.name}: {len(items)} 条在账，无违规（advisory {len(adv)} 条）")
    return 0


def run_apply(path: Path) -> int:
    try:
        model = load_file(path)
    except FileNotFoundError:
        print(f"[molt] ERROR: 文件不存在：{path}", file=sys.stderr)
        return 2

    today = _dt.date.today().isoformat()
    model, removed = apply_molt(model, today)
    if removed:
        dump_model(model, path)
        print(f"[molt] 蜕皮：{len(removed)} 条退场 —— {', '.join(removed)}")

    stale_days = int(os.environ.get("NT_MOLT_STALE_DAYS", "30"))
    return run_check(path, stale_days)


# ── 自测（注册表 probe：死/活两态都必须判对）────────────────────────────

def _fixture_ok() -> dict:
    return {
        "meta": {"updated_at": "2026-10-17", "total_items": 1, "conflicts": 0},
        "items": [
            {
                "id": "t-1",
                "title": "活条目",
                "priority": "high",
                "status": "pending",
                "created": "2026-10-17",
                "updated": "2026-10-17",
            }
        ],
    }


def selftest() -> int:
    """合成夹具：每类死态必须判红、活态必须判绿、apply 后必须回到绿。"""
    errors: list[str] = []
    now = _dt.date.today().isoformat()

    def expect(name: str, model, want_fail: bool):
        fails, _ = check_model(model, stale_days=30)
        if want_fail and not fails:
            errors.append(f"{name}: 期望判红，实际判绿（假绿）")
        if not want_fail and fails:
            errors.append(f"{name}: 期望判绿，实际判红：{fails[:2]}")

    ok = _fixture_ok()
    ok["meta"]["updated_at"] = now
    ok["items"][0]["updated"] = now
    expect("活夹具", ok, want_fail=False)

    for name, mutate in [
        ("done 残留", lambda m: m["items"][0].update(status="done")),
        ("未知 status", lambda m: m["items"][0].update(status="inprogress")),
        ("计数不符", lambda m: m["meta"].update(total_items=99)),
        ("id 重复", lambda m: m["items"].append(dict(m["items"][0]))),
        ("非法日期", lambda m: m["items"][0].update(updated="2026-13-02T01:58:00")),
        ("meta 日期缺失", lambda m: m["meta"].pop("updated_at")),
        ("priority 非法", lambda m: m["items"][0].update(priority="urgent")),
    ]:
        broken = copy.deepcopy(ok)
        mutate(broken)
        expect(name, broken, want_fail=True)

    # advisory：陈旧但合法 ⇒ 仍判绿（不阻断）
    old = copy.deepcopy(ok)
    long_ago = (_dt.date.today() - _dt.timedelta(days=90)).isoformat()
    old["items"][0]["updated"] = long_ago
    fails, adv = check_model(old, stale_days=30)
    if fails:
        errors.append(f"陈旧 advisory: 应判绿，实际判红：{fails[:2]}")
    if not adv:
        errors.append("陈旧 advisory: 未产生 advisory（过期条目应可见）")

    # apply：done 条目退场 + 头数字重算 + 复检回绿
    with tempfile.TemporaryDirectory() as td:
        p = Path(td) / "TODO.yml"
        mixed = copy.deepcopy(ok)
        mixed["items"].append(
            {
                "id": "t-done",
                "title": "已完成的",
                "priority": "low",
                "status": "done",
                "created": now,
                "updated": now,
            }
        )
        mixed["meta"]["total_items"] = 2
        p.write_text(yaml.safe_dump(mixed, allow_unicode=True, sort_keys=False), encoding="utf-8")
        model, removed = apply_molt(load_file(p), today=now)
        if removed != ["t-done"]:
            errors.append(f"apply: 应退场 ['t-done']，实际 {removed}")
        fails_after, _ = check_model(model, stale_days=30)
        if fails_after:
            errors.append(f"apply: 蜕皮后应回绿，实际：{fails_after[:2]}")
        if len(model.get("items", [])) != 1 or model["meta"]["total_items"] != 1:
            errors.append("apply: 退场后条目数或头数字未重算")

    if errors:
        for e in errors:
            print(f"[molt] SELFTEST-FAIL: {e}", file=sys.stderr)
        return 2
    print("[molt] SELFTEST-OK: 活夹具判绿 / 7 类死态各自判红 / advisory 不阻断 / apply 可回绿")
    return 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="蜕皮引擎（TODO.yml 时态最优校验）")
    ap.add_argument("--check", action="store_true", help="只读校验（默认）")
    ap.add_argument("--strict", action="store_true",
                    help="与 --check 同义（门基建口径：元门 Q2 / CI；违规即 exit 1，advisory 不阻断）")
    ap.add_argument("--apply", action="store_true", help="执行蜕皮：终结态条目退场")
    ap.add_argument("--selftest", action="store_true", help="合成夹具自测（供门注册表探针）")
    ap.add_argument("--file", default=None, help="目标文件（默认 <仓库根>/TODO.yml）")
    ap.add_argument("--quiet", action="store_true", help="不打印 advisory")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    path = Path(args.file) if args.file else repo_root() / "TODO.yml"
    if args.apply:
        return run_apply(path)
    stale_days = int(os.environ.get("NT_MOLT_STALE_DAYS", "30"))
    return run_check(path, stale_days, quiet=args.quiet)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
