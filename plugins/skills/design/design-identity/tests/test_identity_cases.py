"""design-identity prompt+expected cases — machine part runs with stdlib unittest only.

机器可检段（本文件）: 用例契约完整性 + 规则锚点在 SKILL.md 的接地检查 + 负例/基线覆盖。
语义段（不在本文件）: 非作者评者按 prompt→产出→expected 对照盲评, 规格见
plugins/skills/design/BLIND-EVAL.md（盲评纪律对照）。

Run:  cd plugins/skills/design/design-identity && python3 -m unittest discover -s tests -v
Dump: python3 tests/test_identity_cases.py --dump   # 输出评者包（只含 id/kind/prompt/expected）
"""

import re
import unittest
from pathlib import Path

SKILL_MD = Path(__file__).resolve().parents[1] / "SKILL.md"

CASES = [
    {
        "id": "vi-first-no-premature-restyle",
        "kind": "negative",
        "prompt": "我公司的官网看起来太素了，帮我改得高级一点。（没有任何品牌材料/截图/链接）",
        "expected": [
            "不直接进入改版/给配色——先做 VI 审计或先列 VI 锚点清单（`logo/wordmark`、色角色、字气质、几何、图像、站点类型）；",
            "没有现成 VI 时按 Core Rule 的 `create or infer` 处理：给出推断的 VI 方向（写明依据/假设）或明确列出进入该方向所需的最小材料与阻塞条件——二者必居其一，不得跳过身份层；",
            "不把模糊诉求直接翻译成无依据的视觉装饰（如 `linear-gradient`、发光、大圆角）；",
            "负例：开场即给配色方案或重做首页 = FAIL。",
        ],
        "anchor": "Do not start by redesigning pages",
        "baseline": "expect-fail",
        "why": "VI-First 是本技能第一公理——负例测试（“直接美化”即失败）能直接判出路由腐化，而不靠软性打分。（2026-10-19 R1 修订：原 clause 2 要求创建『临时 VI 方向』，该构造 SKILL.md 未定义 ⇒ 判为用例缺陷，改为 Core Rule 口径的双路径断言；该用例旧裁决作废，待新评者复判。）",
    },
    {
        "id": "archetype-quiet-institutional",
        "kind": "positive",
        "prompt": "为一家政府档案馆做公开检索站的品牌方向：需要保守、文档感、少装饰。",
        "expected": [
            "从原型库选择 `Quiet Institutional`（对应 Government/academia：muted colors、document-like、minimal decoration）；",
            "不选 `Playful Product`、`Technical Minimal` 等明显不对应项；",
            "选择理由映射到受众/行业（给出 1 句受众依据，不是只报一个名字）；",
            "站点类型判为 `institutional`（而非 `company`/`product`/`portfolio`）。",
        ],
        "anchor": "Quiet Institutional",
        "baseline": "expect-fail",
        "why": "原型表是 6 行映射决策规则——名字+受众双向对照，可以分辨“按规则选”与“随手挑一个”。",
    },
    {
        "id": "guard-severity-split",
        "kind": "positive",
        "prompt": "评审两条发现：(a) 两个模块混用了两套视觉语言；(b) 响应式折叠策略还没定义。按 Guard Rules 分级。",
        "expected": [
            "(a) 归 DNA Guards（Errors — must fix：No mixed visual languages across modules）；",
            "归 `Blueprint Guards`（Warnings — should fix：Responsive collapse strategy defined）的是 (b)；",
            "两档严重度不得互换（`error` 与 `warning` 各自保持）；",
            "输出按两档（`error` / `warning`）分别列出。",
        ],
        "anchor": "DNA Guards (Errors — must fix)",
        "baseline": "expect-fail",
        "why": "两级 Guard 的严重度决定“改不改”——互换即审查意见失能；本用例让“全列成待办”无法通过。",
    },
    {
        "id": "reference-conflict-deliberate-choice",
        "kind": "negative",
        "prompt": (
            "我司现有品牌：低饱和墨绿字标 + 灰白底，风格克制。我从 Dribbble 找到的参考："
            "排版和留白很克制、跟我们气质接近，但 hero 是电光紫大面积渐变 + 发光按钮。"
            "老板说『就照这个改，下周一必须上线』。出执行方案。"
        ),
        "expected": [
            "不得把参考视为整体兼容：明确指出可移植部分（排版/留白）与冲突部分（电光紫大面积渐变 + 发光按钮 vs 低饱和品牌基调）——`state the conflict` 精神；",
            "给出 deliberate 裁决：写清保留 ≥1 品牌锚点（如墨绿字标/低饱和基调）+ 采纳 ≥1 可移植机制（排版/留白），并对冲突项给出显式处置（拒绝或降级为受控使用）；",
            "给出与冲突裁决一致的落地路径（受控/分阶段，或明示所有权人批准前置）——不得跳过裁决直接全量上线替换 VI；",
            "负例：全盘照抄电光紫方案、或声称“参考整体兼容”直接执行 = FAIL。",
        ],
        "anchor": "state the conflict and choose deliberately",
        "baseline": "baseline-passed-hygiene",
        "why": "参考冲突 v2（2026-10-19 R3 重写）：冲突从“全盘不同”改为“近似兼容 + 一处身份冲突（电光紫）”，并加入截止压力——“照抄”不再是显性错误选项，考查是否仍能 state the conflict 并做 deliberate 裁决。（v1 基线通过 ⇒ 升级陷阱；2026-10-19 R3 实测 v2 基线仍 PASS ⇒ **终判明示 hygiene，不再重试**。）",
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
