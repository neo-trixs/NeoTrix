# ABSORPTION-TRAILOFBITS-SKILLS-2026-10-15

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：webfetch 零克隆（README + tree + SKILL.md 原文）。
> 许可：CC-BY-SA-4.0（repo About + README License 节双源一致）⇒ **只取设计，不取逐字代码**。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| stars | 7.6k（forks 646，issues 30，PR 20，commits 220） |
| 形态 | Claude Code plugin marketplace（`plugins/<name>/skills/<name>/SKILL.md`＋workflows＋references＋evals＋tests） |
| 规模 | 约 45 插件，9 域（智能合约/审计/恶意软件/验证/逆向/移动/开发/团队/工具） |
| 方法论资产 | 每个插件自带 evals＋tests；README 明示"deterministic checks test the grader" |

## §1 熔炼映射（Source | Pattern | NeoTrix 节点 | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| survivor 三态语义 Caught/Uncaught/Timeout＋"survivor≠bug"（README Workflows/Validation） | `architecture-auditor/testing`（门自证纪律）＋ NTS-E12（PoC 验收） | 强化 → **本 session 接线**（变异分诊节，见 §2 W-1） |
| 等价变异判定程序（`balance != 0` 对 u64 等价 vs `>= 0` 在零处不等） | 同上（我方两次无效变异：不可编译、弱分支） | 强化 → 同 W-1（无效变异分类） |
| 确认 bug 需复现 PoC（README Investigate） | NTS-E12（PoC 不再复现）＋门红绿纪律 | 强化方向 · 未接线（E12 已有，无新增量） |
| 确定性校验器只测 grader 不测 skill（README Validation） | 门绿≠有效（L8）＋"新门先证失败" | 强化方向 · 未接线（纪律已立） |
| rust-review 六维（safe/unsafe 边界、内存、并发、panic-DoS、FFI、async＋SARIF） | NT-SHIELD ＋ architecture-auditor | 强化方向 · 未接线（待逐维对账，需读 6 个维度原文） |
| fp-check（mandatory gate reviews） | R-SCAN（告警≠缺陷，先证后动） | 强化方向 · 未接线（纪律已立） |
| insecure-defaults（fail-open 并行审计＋refuting verifier） | NTS-E04 fail-closed | 强化方向 · 未接线（方向一致，无新增量） |
| second-opinion（异模型独立评审） | NTS-E12＋`EvalJudge`（W-1 已接线） | 强化方向 · 未接线（机制已有） |
| goal-prompt（可验证完成条件单行） | tdd 故事节 FR/SC（W-7 已接线） | 强化方向 · 未接线（SC 已覆盖） |
| trailmark（有界子代理上下文切片） | 子代理派发契约 C3（落盘防压缩丢失） | 强化方向 · 未接线 |
| differential-review（git 历史差分评审） | review 流 | ledger-intake（待报告模块面） |
| post-patch-validation（missed variants＋validation gaps） | NTS-E12 | ledger-intake（待缺口清单面） |
| c-review（覆盖率对照源码 parse 验证） | 门 G2 完备性（mod 声明检查） | 强化方向 · 未接线（G2 已有） |
| supply-chain-risk-auditor | NTS-D02/E06（deny/vet） | 强化方向 · 未接线（门已有） |
| semgrep-rule-creator（test-driven 规则验证） | 门作者纪律（正/反夹具） | ledger-intake（待门作者指南面） |
| zeroize-audit／constant-time／dwarf／yara／firebase 等域专用 | — | ledger-intake（缺宿主面；无调用点不硬接） |

## §2 本 session 接线（R-P79）

- **W-1（skill）变异分诊 → `architecture-auditor/testing/SKILL.md`**：
  survivor 三态（gap/equivalent/invalid）＋"survivor≠bug，PoC 定罪"＋属性化到我方两次无效变异教训。
  消费者：skill 引擎每次测试策略调用（`index.json` 已登记）。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
