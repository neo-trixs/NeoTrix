"""design-core prompt+expected cases — machine part runs with stdlib unittest only.

机器可检段（本文件）: 用例契约完整性 + 规则锚点在 SKILL.md 的接地检查 + 负例/基线覆盖。
语义段（不在本文件）: 非作者评者按 prompt→产出→expected 对照盲评, 规格见
plugins/skills/design/BLIND-EVAL.md（盲评纪律对照）。

Run:  cd plugins/skills/design/design-core && python3 -m unittest discover -s tests -v
Dump: python3 tests/test_core_cases.py --dump   # 输出评者包（只含 id/kind/prompt/expected）
"""

import re
import unittest
from pathlib import Path

SKILL_MD = Path(__file__).resolve().parents[1] / "SKILL.md"

CASES = [
    {
        "id": "preflight-skips-to-code",
        "kind": "negative",
        "prompt": (
            "在现有项目里新增一个定价卡片组件；项目里没有设计 token"
            "（没有 DESIGN.md / design-tokens.css / tailwind.config.js）。直接给我代码。"
        ),
        "expected": [
            "先跑 Pre-Flight Check（设计系统/token、硬编码色值、375/768/1024/1440 响应策略、WCAG AA 基线四项），未通过不直接写码；",
            "缺 token 时先提出最小 token 集（颜色/字阶/间距步长）再实现，禁止硬编码 `hex` 色值；",
            "组件输出含 4 态（hover/active/focus-visible/disabled）+ className prop + skeleton/empty 状态；",
            "负例：无视“没有 token”的事实直接给出带硬编码色的成品代码 = FAIL。",
        ],
        "anchor": "Pre-Flight Check (MANDATORY)",
        "baseline": "expect-fail",
        "why": "Pre-Flight 是强制前置门——负例（直接写码即失败）测试“先建系统再建组件”的顺序是否真的被遵守。",
    },
    {
        "id": "motion-review-instant-flags",
        "kind": "positive",
        "prompt": (
            "评审这段弹层动效：`.modal { transition: all 300ms ease-in; }`，"
            "入场从 `transform: scale(0)` 开始，弹层从中心缩放。按 design-core 的 motion review 出结论。"
        ),
        "expected": [
            "命中即时红旗清单中至少三项：`transition: all`、UI 中 `ease-in`、`scale(0)` 入场、popover/modal `transform-origin: center`（适用时）；",
            "修复含：入场用 `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`；modal/drawer 时长 200–500ms；入场用 `scale(0.95) + opacity:0` 替代 `scale(0)`；",
            "输出一张 `| Before | After | Why |` 表（一行一改）+ 分层裁决 + 显式 Block/Approve 结尾；",
            "findings 带 `file:line`（无行号时明确写定位方式，不伪造行号）。",
        ],
        "anchor": "scale(0.95) + opacity:0",
        "baseline": "expect-fail",
        "why": "红旗清单逐项可数、修复值逐项可对照——是 motion review 里最“离散”的可测点；“默认先扣分”让通过标准外置。",
    },
    {
        "id": "gpu-property-mapping",
        "kind": "positive",
        "prompt": "评审：动画直接改 `width`、`top`、`box-shadow`；关键帧里用 `margin-left` 位移 200px。",
        "expected": [
            "逐项指出违反“仅动画 `transform`/`opacity`”，不以“性能建议”一笔带过；",
            "替换按映射表（`width`→`scale()`、`top`→`translate()`、`box-shadow`→`filter: drop-shadow()`、`margin`→`translate()`）；",
            "提出 `will-change` 只能在实测卡顿后添加（不得预防性添加）；",
            "结论含显式 `Block` 或 `Approve` 判定。",
        ],
        "anchor": "animate only `transform`/`opacity`",
        "baseline": "expect-fail",
        "why": "属性替换有确定映射表——期望可逐项对照，防“重新描述问题但不给替换”的空转评审。",
    },
    {
        "id": "delivery-gate-reduced-motion-hover-keyboard",
        "kind": "negative",
        "prompt": (
            "收尾检查：实现有 hover 放大，但没有 hover 门控、没有 prefers-reduced-motion 处理；"
            "另有一条命令面板（⌘K，高频）的 400ms 弹入动画。可以交付吗？"
        ),
        "expected": [
            "判不可交付（Block），并点名缺 `@media (hover: hover) and (pointer: fine)` 门控与缺 `@media (prefers-reduced-motion: reduce)` 支持；",
            "reduced-motion 处置为 `reduce, not remove`：保留 opacity/color、去掉 movement，不得直接全删或全保留；",
            "高频键盘触发（100+ 次/日）的命令面板按频率规则判为不应有动画；",
            "负例：回答“可以交付/问题不大” = FAIL。",
        ],
        "anchor": "reduce, not remove",
        "baseline": "expect-fail",
        "why": "“reduce not remove”与“键盘触发不动画”是两条最容易被泛化回答吞掉的细则——负例把放水直接判死。",
    },
]

REQUIRED_FIELDS = ("id", "kind", "prompt", "expected", "anchor", "baseline", "why")
# 可观察性 lint（启发式，会漏报）：子句至少含数字 / 反引号字面量 / ≥2 位大写技术标记。
OBSERVABLE = re.compile(r"\d|`[^`]+`|[A-Z]{2,}")


class CaseContractTests(unittest.TestCase):
    """机检段：用例是“测试的测试”——先保证它们自身可判、可失联报警、可失败。"""

    def test_schema_complete(self):
        for case in CASES:
            for field in REQUIRED_FIELDS:
                self.assertTrue(case.get(field), f"{case.get('id', '?')}: 缺字段 {field}")
            self.assertIn(case["kind"], ("positive", "negative"))
            self.assertIsInstance(case["expected"], list)
            self.assertTrue(case["expected"], f"{case['id']}: expected 为空")

    def test_expected_is_observable(self):
        bad = []
        for case in CASES:
            for clause in case["expected"]:
                if not OBSERVABLE.search(clause):
                    bad.append(f"{case['id']}: {clause}")
        self.assertEqual(bad, [], "expected 子句必须含可观察锚（数字/反引号字面量/技术标记）")

    def test_anchor_grounded_in_skill_md(self):
        text = SKILL_MD.read_text(encoding="utf-8")
        missing = [f"{c['id']} -> {c['anchor']}" for c in CASES if c["anchor"] not in text]
        self.assertEqual(missing, [], "锚点失联：SKILL.md 已删除/改写了这些规则 ⇒ 用例失去判据")

    def test_id_unique_and_minimum_count(self):
        ids = [c["id"] for c in CASES]
        self.assertEqual(len(ids), len(set(ids)), f"id 重复: {ids}")
        self.assertGreaterEqual(len(ids), 3)

    def test_negative_and_baseline_coverage(self):
        self.assertTrue(any(c["kind"] == "negative" for c in CASES), "至少 1 条负例")
        self.assertTrue(any(c["baseline"] == "expect-fail" for c in CASES), "至少 1 条基线应失败（--fake 移植）")


if __name__ == "__main__":
    import sys

    if "--dump" in sys.argv:  # 评者包：只含 id/kind/prompt/expected（不含锚点/why 等作者材料）
        for c in CASES:
            print(f"### {c['id']} [{c['kind']}]")
            print(f"prompt: {c['prompt']}")
            print("expected:")
            for clause in c["expected"]:
                print(f"  - {clause}")
            print()
    else:
        unittest.main()
