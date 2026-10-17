# 后续任务清单：RSI 熔炼收尾之后（2026-10-14 立项）

> 状态机：`待实施` → `观察中` → `可关`；`需ADR` 项不得直接动手。
> 本清单入库即 R-P79 的任务面闭环；实施顺序见 §2 评测结论。

## 1. 任务表

| ID | 任务 | 状态 | 依据/去向 |
|---|---|---|---|
| F1 | radare2 许可 raw 主路径再取（LICENSE/COPYING 双分支已 404，API=NOASSERTION） | 待实施 | `rsi_rea_receipts:rea/tooling/radare2` 留痕；再取失败则永久保持"未取到" |
| F2 | Ghidra MCP Server 源 URL 补充后再核许可 | 待实施 | 清单缺 URL，`rea/tooling/ghidra-mcp-server` 已注记 |
| F3 | rizin/angr/Unicorn raw 主路径补取 | ✅关闭 | rizin 反转 GPL-3.0、angr/Unicorn 确认，收据落账 |
| F4 | 无名小仓深度复核 | ✅关闭 | massCode＋magpie/mdream/open-steps 开码确证；残差见 §3 |
| F5 | 外部 MCP 引擎 ADR 立项（rizin/radare2 经 MCP） | 需ADR | 触发条件：R8 后养料仍低档 ＋ 真实反编译任务；含 E04 逃逸测试 |
| F6 | 孤儿小 analyzer 删除 | 需ADR | 已标注非生产路径；删文件不单方删 |
| F7 | tripwire 进 `--strict` 红门 | 观察中 | 需 ≥5 个带 gain 新 cycle ＋ 零误报一轮≠可升门，误报即回调 |
| F8 | DGM 代码自改写一半 | 需ADR | archive 一半已落地（`ImprovementArchive`＋KB lineage）；自改写需有界编辑门 |
| F9 | multi_agent 模块 | 禁碰 | `nt_core/mod.rs:10` 取证：4655 行从未编译；碰之前先修 8 编译错误＋补测试，另立项 |
| F10 | photocraft retrieve 存疑／artcraft 许可不一致／Atomic-Chat NOASSERTION | ✅部分关闭 | artcraft/Atomic 已复核落账；photocraft 存疑保留（见 §3） |
| F11 | 旧 cycle 报告 transfer>1.0 展示归一化 | ✅关闭 | `fd83d6dbd`，只动展示层 |
| F12 | 攒带 gain 新 cycle（R10 延续观察） | 观察中 | `neotrix-rsi-cycle` 定期跑；2026-10-14 已有 3 个带 gain（…838/…580/…071 improver），trend n=9，`--strict` 绿；停滞/背离双 tripwire 已验证一鸣一默 |

## 2. 实施顺序（评测结论，详见交接触评测记录）

1. F3 → F1/F2（许可收尾，零风险，先行）—— ✅ 2026-10-14 执行完毕（rizin 反转为 GPL-3.0，radare2 止损，Ghidra 打回）
2. F12＋F7 并行（观察期，不动代码）—— ▶ 进行中（n=9，strict 绿）
3. F11（展示层小修，单测覆盖）—— ✅ `fd83d6dbd` 已提交
4. F4（深度复核，逐批，需 grounding 工时）—— ✅ 关闭：massCode＋二批三项开码确证；残差见 §3
5. F10（复议，搭 F4 便车）—— ✅ artcraft/Atomic-Chat 已复核落账；photocraft 存疑保留（见 §3）
6. F5/F6/F8/F9（ADR 通道，不在本清单内直接实施）—— ⛔ 未动（rea-no-real-engine 已重定界为 superseded，MCP 部分留路线图）

## 3. 第三批实施方案评测结论（2026-10-14，本轮先提交后评测）

- EAF（Java 大仓）：描述已显式（OA/ERP 查填办），开码边际收益低 → 描述级接受，不做全树检索。
- photocraft retrieve：属词表级裁决（创意工具无 exact 词表），非证据问题 → 保持存疑保留，推迟到词表修订。
- TBD 占位 11 项：按消费者驱动重开（R-P79：无消费者不追加投入），本轮关闭 F4。
- radare2/Ghidra/3×ADR/观察期：维持原判（止损／打回／通道／继续攒）。
- 结论：F4 关闭（残差如上，均为有理由保留）；吸收 URL 未实现项清零——剩余皆为"有意不做"而非"没做"。
