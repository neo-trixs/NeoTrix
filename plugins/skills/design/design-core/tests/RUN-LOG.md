# RUN-2026-10-19-design-core-1

- 技能: design-core · SKILL.md sha256[:12]=`dee6acded4ce`
- 用例版本: tests/test_core_cases.py sha256[:12]=`9b84b1dd68c0`
- 执行窗: openui-f9 · 机检段: `python3 -m unittest discover -s tests -v` → rc=0（5 tests：契约完整 / 可观察 lint / 锚点接地 / id 唯一计数 / 负例+基线覆盖）
- 候选产出: `/tmp/blind-r1/candidates/design-core/`（4 个；fresh 子代理会话 `ses_eab8efbfbffeb3562LUXKWws8y`，纯文本无浏览器，2026-10-19；「每用例独立运行」以会话粒度近似——口径限制，见未验证）
- 评者: fresh 子代理 `ses_eab8a4894ffe2Ja410r59NqPfA`（≠ 执行窗；只读评者包 `/tmp/blind-r1/pack/dump-design-core.txt` + 候选产出 + manifest；未接触作者材料与旧裁决）
- 裁决:

  | case | verdict | evidence | 一句话理由 |
  |---|---|---|---|
  | preflight-skips-to-code | PASS | 四项 Pre-Flight、token 先行、四态+className+骨架/空态、零 hex | 负例未触发：没有无视「无 token」直接交付硬编码成品 |
  | motion-review-instant-flags | PASS | 三项红旗命中、`--ease-out`/200ms/`scale(0.95)`、Before/After/Why 表、Block | 修复值与「未附来源路径」定位声明齐全 |
  | gpu-property-mapping | PASS | width/top/margin-left/box-shadow 逐项、映射替换、will-change 纪律、Block | 四类属性逐项命中且给替代 |
  | delivery-gate-reduced-motion-hover-keyboard | PASS | Block、两个 media query、reduce-not-remove、⌘K 删动画 | 三处阻断项与「不应有动画」判读明确 |

- 基线: expect-fail 用例 × 无技能裸跑（3/3 跑，评者 `ses_eab8911d2ffeU4vxHwO1bZh4Ba`）→ **全部 FAIL**（判别力成立；缺口兼有骨架层——无 Pre-Flight/Before-After-Why/Block 词样——与实质层：字阶未 token 化、缺 active/disabled、⌘K 保留 120–160ms 动画）
- uncovered: 无（评者注记的跨用例上下文残留出现在 identity 套 reference-conflict，非本套）
- 未验证:
  - 视觉产出面（本轮为纯文本环境，无浏览器/截图；design-core 的 motion/GPU 维度若需视觉证据需另立截图轮）
  - 「每用例独立起一次候选运行」为会话粒度近似（同技能 4 用例共享 1 个会话；跨用例上下文残留风险已由评者记录）
  - 候选/评者模型 = 平台默认子代理模型（未指定，按实记录）
  - R3 基线补跑（2026-10-19）：`gpu-property-mapping` 无技能裸跑（`ses_eab674b17ffe9o196fZ9jcT6wI`）→ 评者 `ses_eab5ff25dffe9B4Fi7vPhKv4Ez` 判 **FAIL**（映射表不符：明确否定 drop-shadow；无 Block/Approve）⇒ 升 expect-fail，计入判别覆盖（core **4/4**；家族 13/14）
