# 进化与缺陷蓝图补遗：neotrix / neobot / neocode（2026-10-14）

> **关系声明**：本文件与同日他窗 `SMELT-NEOTRIX-NEOBOT-NEOCODE-2026-10-14.md`
> （N1–N4/B1–B3/C1–C3/G1–G2，EVOLUTION-ARCH 蒸馏）**互补无矛盾**。
> 为避编号碰撞，本文件条目一律 `AB-` 前缀；引用对方用原编号。
> 本批 ground：吸收账 `ABSORPTION-OPENCODE-2026-10-14.md` §6–§21
>（E1–E10、R3/C2/B1、T0、verified-absent×5）。

## §1 进化蓝图 · neotrix（内核）

| ID | 方向 | 与他窗关系 | 状态 |
|---|---|---|---|
| AB-R1 | 审批脊柱：`NtChannelHuman` 先过 shield 规则再渲染（对方 B1 是**事后** findings 落盘，我方是**事前**门禁，同一环两端） | 延伸 B1 | 待 facade 裁决（P0） |
| AB-R2 | hive 去重（gateway/multi-agent 二份同名同函数，定真身）后再加稳定 ID/深度/TTL | 正交（对方未覆盖） | 待执行 |
| AB-R3 | 派生管线 verifier 署名强制化（E6 `mitre_note` 从字符串升为门） | 延伸 N2（新门三问的实例） | 待设计 enforcement 点 |

## §2 进化蓝图 · neobot（执行环）

| ID | 方向 | 与他窗关系 | 状态 |
|---|---|---|---|
| AB-B1 | MCP 清单漂移监控：指纹已入账，缺基线持久化（readiness 刻意无 store，见该文件注释） | 正交（对方 B2 是 telemetry 导出） | 库已落，后续待 store 决策 |
| AB-B2 | 后果性工具调用经 ApprovalWorkflow（含 TTL） | AB-R1 的另一端，R1 先行 | 待 R1 |

## §3 进化蓝图 · neocode（CLI/TUI）

| ID | 方向 | 与他窗关系 | 状态 |
|---|---|---|---|
| AB-C1 | 长任务 checkpoint/resume（`NtTuiApp` 状态落盘 + `/resume`） | 正交（对方 C1–C3 是 parity/进化/成本） | P1 路线 |
| AB-C2 | help 文案契约棘轮 | **已关**（对方 G1 门纪律的实例） | 完成 |

## §4 缺陷蓝图（T0 五类的架构 enforcement 形态）

| 类 | 结构不变式 | enforcement 点 | 现状 |
|---|---|---|---|
| 静默吞没 | 省略必留痕；空列表≠证明 | unknowns/limitations 台账；回滚验真；未知命令提示 | 已有关闭项（safe_applier/E10） |
| 无预算派发 | 先设预算再派发；越界拒/停/告警 | MCP 1MiB；NTS-E13 saturation stop | 部分（线程/内存预算待查） |
| 无限批准 | 批准必 TTL + 清扫；后果黑名单优先 | `sweep_expired`；E5 动词表 | E5/E9 已关；双轨合一待 AB-R1 |
| 未验真宣称 | 启发式=候选；confirmed 须 verifier 署名 | `NT_CANDIDATE_NOTE`；收据字段 | 声明已关，强制未关（AB-R3） |
| 输入信任 | 外部输入过分类器或 fail-closed | 方差-Drop 分类器；无 shell 执行层；MCP null-safe | 3 项验真 1 项已关 |

## §5 迭代顺序（不可反的三段）

- **Phase A（已关）**：E1–E10、R3/C2/B1 库、T0 成文——证据链完整。
- **Phase B（小项穿插）**：AB-R3 enforcement 点设计、C2 类棘轮复制到他处文案。
- **Phase C（ gated）**：AB-R1（facade 裁决）→ AB-B2 → AB-C1；AB-R2 可与 C 并行。
- **Excluded**：图表渲染器、共享动作层统一注册表、web 渲染全套（Tier4+，无消费者）。

## §6 对账（后人读）

- 对方 N2（新门三问+出生证明）是本批 E4/C2/E10 门纪律的上位版本——新门先对 N2。
- 对方 G1（导出≠接入）即本批 T1（先接线后增强）——同一条，两种表述。
- 对方 G2（提交纪律）即本批 T2 协调税部分——同源（AGENTS.md 2026-10-12）。
- 编号 `AB-*` 永不与 `N/B/C/G` 混用；交叉引用一律带文件名前缀。
