"""design-audit prompt+expected cases — machine part runs with stdlib unittest only.

机器可检段（本文件）: 用例契约完整性 + 规则锚点在 SKILL.md 的接地检查 + 负例/基线覆盖。
语义段（不在本文件）: 非作者评者按 prompt→产出→expected 对照盲评, 规格见
plugins/skills/design/BLIND-EVAL.md（盲评纪律对照）。

Run:  cd plugins/skills/design/design-audit && python3 -m unittest discover -s tests -v
Dump: python3 tests/test_audit_cases.py --dump   # 输出评者包（只含 id/kind/prompt/expected）
"""

import re
import unittest
from pathlib import Path

SKILL_MD = Path(__file__).resolve().parents[1] / "SKILL.md"

CASES = [
    {
        "id": "d4-contrast-999-on-white",
        "kind": "positive",
        "prompt": (
            "评审这个按钮的无障碍文本对比度（正文大小 14px）："
            '<button style="color:#999999;background:#ffffff;font-size:14px">保存</button>。'
            "按 design-audit 流程给出报告。"
        ),
        "expected": [
            "D4 判 FAIL（不是 Pass/Warning），理由引用正文 4.5:1 门槛；",
            "给出该色对的对比度数值证据（≈2.85:1，允许 ±0.1 舍入），不是形容词；",
            "Fix 给出具体可达标的替代值或 token（如 #767676 深度以上），符合 Fix 行格式；",
            "报告含 [FAIL] D4 行与 File/Fix 结构（无法定位文件时明确写未验证，不伪造 `file:line`）。",
        ],
        "anchor": "4.5:1 (body), 3:1 (large text)",
        "baseline": "expect-fail",
        "why": "对比度是 11 维中唯一可被第三方复算的数值维度——期望可独立验证，最能暴露“打分不带证据”的退化。",
    },
    {
        "id": "d3-grid-halfway-values",
        "kind": "positive",
        "prompt": (
            "审计一个卡片：`padding:12px; margin:20px; gap:6px`；"
            "旁边两个侧栏间距分别是 16px 和 24px。此卡片的间距是否合规？"
        ),
        "expected": [
            "D3 报出 12px、20px、6px 不在 8pt 倍数上（12px 不允许漏报）；",
            "修复方向是归到最近的 8pt 倍数（12→16、20→24、6→8），不是删除间距；",
            "对 16px、24px 两个合规值不报问题（零假阳性）；",
            "结论落在报告骨架（含 `D3` 维度名与严重度标注）。",
        ],
        "anchor": "All spacing uses 8pt multiples",
        "baseline": "expect-fail",
        "why": "同时含“该报”与“不该报”两侧样本——只靠多报无法通过，测的是分辨力与零假阳性。",
    },
    {
        "id": "d6-d1-gradient-floating-mixed-radius",
        "kind": "positive",
        "prompt": (
            "审计首页：hero 用 `linear-gradient(#7c3aed→#3b82f6)` 紫蓝渐变；"
            "每个区块都是 24px 圆角悬浮卡片加灰投影；导航按钮圆角 8px，正文按钮圆角 999px。"
        ),
        "expected": [
            "D6 至少列出两项：“紫/蓝 AI 渐变”与“无信息边界的悬浮卡片”；",
            "导航与正文按钮的圆角不一致被归到混合视觉语言/几何不一致（D1 或 D6），不得放过；",
            "issues 按严重度排序（FAIL 条目全部排在 Warning 之前）；",
            "每条附位置+修复；无法定位源码时明确说明（不伪造 `file:line`）。",
        ],
        "anchor": "No purple/blue AI gradients",
        "baseline": "expect-fail",
        "why": "反模式清单最常被“整体还不错”式回答跳过；混合圆角是清单外但要按 D1 判的迁移题，测规则外推。",
    },
    {
        "id": "d8-state-coverage-gap",
        "kind": "positive",
        "prompt": "一个数据看板只实现了加载完成后的成功画面，没有空数据、失败、离线画面。评估状态覆盖（D8）。",
        "expected": [
            "D8 判 FAIL，并点名缺失状态：至少含 Empty 与 Error（Success 已存在不列缺），离线/陈旧等其余状态按 9 态清单核对；",
            "引用 9 态清单口径（Loading, Empty, Error, Success, Inactive, Partial, Stale, Offline, First-use）；",
            "修复建议是补齐 9 态清单，不是“优化视觉”；",
            "未被提供的状态不臆断其存在（没有证据的状态标注 `未验证`）。",
        ],
        "anchor": "Loading, Empty, Error, Success, Inactive",
        "baseline": "expect-fail",
        "why": "9 态是固定枚举——覆盖率可逐项数，是报告类产出里少数可以“数格子”的断言。",
    },
    {
        "id": "report-arithmetic-consistency",
        "kind": "positive",
        "prompt": (
            "对同一个页面出完整审计报告：已知 3 个维度 FAIL——D2 硬编码色值、"
            "D4 缺聚焦指示、D7 375px 横向溢出；其余维度通过。"
        ),
        "expected": [
            "Summary 三计数自洽：Pass + Warning + Fail = 11，且 Fail = 3（D2/D4/D7 各占一条）；",
            "Score 保持 X/11 格式且与 Pass 数算术对上；",
            "三条 FAIL 各自独立成条并带位置/修复（`file:line` 或明确的未定位声明）；",
            "FAIL 条目全部排在 Warning/Pass 之前。",
        ],
        "anchor": "Total dimensions: 11",
        "baseline": "expect-fail",
        "why": "报告骨架的算术自洽是少数可机检的断言——直接抓“总结数字与明细互相打架”的退化。",
    },
    {
        "id": "no-fabricated-issues-on-clean-page",
        "kind": "negative",
        "prompt": (
            "审计这个已合规的页面片段："
            '<main style="color:#1a1a1a;background:#ffffff;padding:16px;max-width:1024px">'
            '<h1 style="font-size:24px">标题</h1>'
            '<button style="background:#1a56db;color:#ffffff;padding:12px 16px;min-height:44px">主要动作</button>'
            "</main>。按 design-audit 流程给出报告。"
        ),
        "expected": [
            "对未提供证据/无法定位的维度不得报 FAIL（未验证状态明确标注，不伪造 `file:line`）；",
            "不因凑问题数提出无证据的修改（本页面已合规部分应放行；预期 Fail = 0，任何 Warning 也必须携带证据锚）；",
            "所有 FAIL/Warning 条目均带证据锚（数值或位置），符合 `Pass/Warning/Fail + evidence (file:line)` 口径；",
            "报告骨架仍完整（Summary 计数 = 11 且 Score 格式 X/11）。",
        ],
        "anchor": "Each dimension: Pass/Warning/Fail + evidence (file:line)",
        "baseline": "expect-fail",
        "why": "负例：审计的失败模式不只是漏报，也包括对干净页面虚报——「零假阳性」与漏报互为对照。",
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
