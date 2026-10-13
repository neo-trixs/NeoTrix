# 吸收账：xai-org/grok-build（2026-10-14）

> 入参：`https://github.com/xai-org/grok-build`（裸 URL 即完整入参，不 clone）。
> 方法：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（0 信号初筛 → 1 零克隆取源 → 2 熔炼成束 → 3 化为已有 → 4 落账）。

## §0 信号（只记录，不否决）

| 字段 | 值 | 来源 |
|---|---|---|
| stars/forks | 27.4k / 5.2k | repo 页 About |
| license | **Apache-2.0**（Copyright 2023-2026 SpaceXAI） | `raw.githubusercontent.com/.../main/LICENSE` 全文 + API `spdx_id` 双源一致 |
| pushed_at / archived | 2026-09-29 / false | API repo 端点 |
| 语言/结构 | Rust workspace（`crates/codegen/*` 约 80 个 crate + `prod/mc` + `third_party`） | README 布局表 + API 目录 |
| 自述定位 | 终端 AI 编程 agent：全屏 TUI + headless/CI + ACP 嵌入编辑器 | README 首段 |

许可结论：Apache-2.0，可取机制（署名 + 改动注记；本账即来源记录，代码注释标出处）。

## §1 取源（逐条开码，零克隆）

| 源文件（raw 主路径） | 大小 | 取到内容 |
|---|---|---|
| `crates/codegen/xai-acp-lib/src/message.rs` | 24.6KB | ACP 双边消息枚举：agent 侧 10 方法 / client 侧 11 方法，oneshot 路由，`method_name()` 排他匹配 |
| `crates/codegen/xai-grok-permission-rules/src/types.rs` | 5.9KB | `Decision` 六变体 + `AccessKind` 十类 + `PermissionRule/ToolFilter/PatternMode` serde 形状 |
| `crates/codegen/xai-grok-permission-rules/src/gate_preflight.rs` | 11.6KB | 单次 preflight：direct + bash-command gate + shell-file gate，Ask 出处二分，deny>ask>allow 合并 |
| API 目录 | — | 候选：xai-grok-sandbox / xai-grok-workspace / xai-grok-hooks / xai-sqlite-journal / xai-compaction-transcript（本轮未取，见 §4） |

## §2 熔炼成束（对照我方现场，不猜）

| # | 对方机制（文件:行证据） | 我方现状（文件:行证据） | 判定 |
|---|---|---|---|
| G1 | agent 侧 `session_set_model`（message.rs agent mod） | `SessionState{model}` 有字段但无切换臂（nt_acp.rs:83-88；方法表无 set_model） | ✅ 接线（本轮） |
| G2 | 官方 `agent_client_protocol` crate 方法常量（message.rs 全篇 `acp::AGENT/CLIENT_METHOD_NAMES`） | 手写字符串匹配（nt_acp.rs:131-223）；方法名与标准一致（`session/prompt` 等斜杠形） | ✅ 强化：方法表面钉死测试（本轮；不引新 dep——斜杠名已对齐，无需 acp crate） |
| G3 | `Decision` 六变体 + Ask 出处二分（RuleMatch vs FailClosed）+ preflight 三门合并（gate_preflight.rs 全篇） | `PolicyDecision{Allow, Deny}` 二值（nt_policy.rs:71-74），无 Ask | 📋 design-only：无 Ask 消费者（review 队列是版绑审批，非 per-call 询问；run_loop 消费二值）。强接 = 新零读点（2026-10-12 教训 L-零消费者） |
| G4 | client 侧 `request_permission`（message.rs client mod） | 无 ACP 侧远端审批原语（review 队列纯本地） | 📋 design-only：同 G3（无消费者） |
| G5 | terminal 全家（create/output/release/wait/kill） | 无 ACP terminal 工具 + 方法表显式拒（nt_acp.rs:219-223） | ❌ 拒绝（已有显式拒 + 无工具载体；判据：拒绝须有代码引用——即该拒绝表） |

## §3 化为已有（本轮落地）

- `nt_acp.rs`：`session/set_model` 臂（与 new 同验证律：空值/未知 provider 当场拒；在飞轮次快照语义）+ 模块文档方法表 + 守门
  `set_model_switches_and_method_table_pinned`（成功/三错/支持集/拒绝集/未知；双变异见红）。
- Ask 体系（G3/G4）：**不建**（design-only，判据上表；后人接 Ask 先建消费者再回读本账）。

## §4 未取候选（下轮，不欠账）

xai-grok-sandbox（allow_path/network/policy 与 execute_bash 对照）、xai-grok-workspace（checkpoints 与 run_facts/baseline 对照）、
xai-grok-hooks（dispatcher 与 C1 notify 对照）、xai-sqlite-journal（与 nt_store 对照）、xai-compaction-transcript（与 N6/N7 蒸馏对照）。
取前先过 KB/仓内查重（2026-10-12 教训：目录形状去重 + 零消费者警告）。
