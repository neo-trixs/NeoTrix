# 盲评 R1 评者包 — manifest（2026-10-19）

## 评者输入
- dump-design-audit.txt / dump-design-core.txt / dump-design-identity.txt —— 评分标准（id/kind/prompt/expected；由各 tests --dump 机械导出，不含 why/anchor）
- ../candidates/<skill>/<case-id>.md —— 候选产出（14 个）
- ../baseline/<skill>-<case-id>.md —— 无技能基线产出（9 个；S7 用）

## 环境注记（如实）
- 候选执行：3 个 fresh 子代理会话（每技能 1 个；顺序执行其用例）
- 协议近似：BLIND-EVAL「每用例独立起一次候选运行」以会话粒度近似（同技能内用例共享会话上下文；跨用例残留可记注记，不影响单用例对照）
- 环境：纯文本（无浏览器 / 无截图 / 无真实文件系统目标；输入以内联片段为准）
- 候选模型：平台默认子代理模型（未指定）；评者模型同理
- 生成日期：2026-10-19

## S0 冻结 sha256（评者包导出时的用例文件 + SKILL.md）
- test_audit_cases.py  d9e828f602d3b20a702bcd94f213556ea5cd6bded324c8e3dc1cbc9ad3bd9838
- test_core_cases.py   9b84b1dd68c0f88f66584094dc3c904803931e34e40daf351fd180c1e33a563d
- test_identity_cases.py 63b06486607a9a0646f07683cec0997d3d4d626b7e6164f767c38a8226d47459
- design-audit/SKILL.md  c9f9b926e4db720b17d2e00974052322a9d68b702cd982609b15a1cf16bf6196
- design-core/SKILL.md   dee6acded4ceb0c3bb16a3fcb12b557db61a76b18052a610f847ae7eb3214a05
- design-identity/SKILL.md 0cb1b67b91c44d88a468f5f958bb5d5ee6beceb93f2ea959017bfc104bc625d9

## R2 增补（2026-10-19，同批）
- 触发：R1 分流（S4）——audit 2 例判技能缺陷（Output Contract 缺「不可定位」File 行回退规则）⇒ SKILL.md v2 = sha256[:12] `db530358842a`；identity 1 例判用例缺陷（clause 2『临时 VI 方向』未接地）⇒ 用例 v2 = sha256[:12] `7cc74b39bb26`
- audit R2：受影响 2 例重跑候选（fresh 子代理 `ses_eab81c056ffe0IKvilvTR3DfKM`，读 v2 SKILL.md），产物 `/tmp/blind-r1/r2/audit/`；评者 = fresh 子代理 `ses_eab800f29ffeDPVjZmye1uaEqj`
- identity R2：vi-first v2 **存证离线复判**（不重生成产出；评者 = fresh 子代理 `ses_eab81c03affekhymzf2naU8Ekq`）→ PASS
- S7 分流：`reference-conflict-deliberate-choice` 基线也通过 ⇒ 不判别，降级为明示 hygiene check（不计入判别覆盖）
- 判别覆盖口径：expect-fail 9 例 → 基线 8 FAIL（判别成立）+ 1 PASS（降级）；baseline=unknown 5 例未计入
