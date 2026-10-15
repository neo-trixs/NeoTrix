# 吸收账：xai-org/grok-build（2026-10-14）

> 入参：`https://github.com/xai-org/grok-build`（裸 URL 即完整入参，不 clone）。
> 方法：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（0 信号初筛 → 1 零克隆取源 → 2 熔炼成束 → 3 化为已有 → 4 落账）。

## §0 信号（只记录，不否决）

| 字段 | 值 | 来源 |
|---|---|---|
| stars/forks | 27.4k / 5.2k | repo 页 About |
| license | **Apache-2.0**（Copyright 2023-2026 SpaceXAI） | `raw.githubusercontent.com/.../main/LICENSE` 全文 + API `spdx_id` 双源一致 |
| pushed_at / archived | 2026-09-29 / false | API repo 端点 |
| 语言/结构 | Rust workspace（xai 仓内 workspace 根 `codegen/`，约 80 个 crate + `prod/mc` + `third_party`） | README 布局表 + API 目录 |
| 自述定位 | 终端 AI 编程 agent：全屏 TUI + headless/CI + ACP 嵌入编辑器 | README 首段 |

许可结论：Apache-2.0，可取机制（署名 + 改动注记；本账即来源记录，代码注释标出处）。

## §1 取源（逐条开码，零克隆）

| 源文件（raw 主路径） | 大小 | 取到内容 |
|---|---|---|
| xai 仓内 codegen/xai-acp-lib/src/message.rs | 24.6KB | ACP 双边消息枚举：agent 侧 10 方法 / client 侧 11 方法，oneshot 路由，`method_name()` 排他匹配 |
| xai 仓内 codegen/xai-grok-permission-rules/src/types.rs | 5.9KB | `Decision` 六变体 + `AccessKind` 十类 + `PermissionRule/ToolFilter/PatternMode` serde 形状 |
| xai 仓内 codegen/xai-grok-permission-rules/src/gate_preflight.rs | 11.6KB | 单次 preflight：direct + bash-command gate + shell-file gate，Ask 出处二分，deny>ask>allow 合并 |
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

## §5 Round-2（2026-10-14）：sandbox + checkpoint + T9-GUI

三路并行（子代理只读接地，主 agent 开码复核；artifact /tmp/*-grounding.md，
42/17/45 行）。**子代理缺陷断言两处被开码证伪**（记入本账，2026-10-09
"12 条 1 误报"类教训在本轮的实例）。

### sandbox 对照（取源：types.rs/allow_path.rs/network_policy.rs 全读）

| 对方机制 | 我方现场（开码复核） | 改判 |
|---|---|---|
| 网络外联门（整词 curl/wget/ssh/nc…） | 我方 `looks_like_escape` 早有同表（nt_policy.rs:308-311）——子代理"bash curl 可直传"**证伪** | 残留收窄为**混淆调用**（`c""url`、脚本语言 socket）；整词表是同一层 |
| read-deny 绕过（bash cat vs read_file 拒） | read_file 本就不拒 secrets（nt_policy.rs:210-230 读类全 Allow）——**无绕过可言**，证伪 | 真问题是"两边都不拒敏感文件"，但 data_dir 在 workspace 外，`~`/绝对路径针已拦直球；残留同上（混淆） |
| deny 内核强制 | 我方用户态 gate + 执行层 jail 双锁；真隔离已在 roadmap P1（nt_policy.rs:293 明示） | 交叉引用，不立新票 |
| violation 遥测 | 审计行逐调用落库（record_audit 网关律）≈ 已有；聚合计数视图无 | 不建（查表可得；视图等有人喊再说） |
| allow-path 字面目录授权 | 我方子串拒 + join 双锁 | design 注记（收紧方向，无消费者喊痛不先动） |
| hook 自保护 | 同混淆残留（config.json 直球被 `~` 针拦） | 同上，不建戏剧门——**可绕过的子串门不上**（"报 PASS 却结构上不可能失败"类） |

核心结论：混淆残留对应对方的 fail-closed-Ask（不可分解即问），而我方无 Ask（G3 design-only）——
两缺口同源，Ask 消费者出现之日即两者同解之时（本账为凭）。

### checkpoint 对照（取源：sqlite-journal lib + compaction lib 头150行 + workspace 目录）

- BUSY 5s + WAL：我方已有（nt_store/mod.rs:241-244）——对位确认，无码。
- TurnStats 无 tokens/cost：与我方 `trace_does_not_invent_per_run_cost` 同一 deliberate gap——独立趋同，确认。
- reserve-before-fill：与 `nt_output_distill` 同律——确认；oldest-first verbatim **拒绝**（退化到已退役 truncate_history，丢 exit code）。
- RewindCheckpoint（真回退）/ INDEX 关键词行：无消费者 → design-only/out-of-scope，不建。
- NFS SIGBUS：低优先级 record-only。

### T9-GUI verdict（`nt-spike-shell` 真跑）

`timeout 15` 零输出 EXIT 124（存活到被杀，无错文）；后台起 PID 存活 5s、日志 0 字节、干净 kill；
`--help` 亦阻塞（Tauri 典型，无 CLI 面）。`index.html:16` 以 `__TAURI__.core.invoke` 为界，
"亮" = `ping` + `get_surfaces` 进 WebView。判：**NEEDS-DISPLAY** —— 二进制健康已证，
点亮需显示环境（本机无头无解；有屏机跑一次即闭环）。

## §6 Round-3（2026-10-14）：hooks 终轮（sandbox/checkpoint/hooks 全取完）

取源：`xai-grok-hooks/src/event.rs` 头 + `dispatcher.rs` 签名 grep + `matcher.rs`/`result.rs`
全读 + `trust.rs` 头（artifact /tmp/grok-hooks-grounding.md，64 行）。

| 对方机制 | 我方现场（开码复核） | 改判 |
|---|---|---|
| 尺寸上限（reason 256/feedback 10K/payload 128K） | `render_line` 无界（nt-neocli-rules） | ✅ 接线（本轮：title 256/body 4000/source·target 128 + `…` + 字符边界） |
| 16 事件 taxonomy + dispatcher（96KB 异步 runner） | 无 hook 事件枚举、无多 hook 系统（单 `cmd_notify`） | 📋 design-only（taxonomy 无 dispatcher = 装饰；dispatcher Tier-5） |
| Sequential-gate precedence | 单路径，无多 hook 触发序可言 | 📋 design-only（无消费者） |
| matcher exact-vs-regex + 未知 fail-safe | `from_env` 未知→Silent+warn 同极性 | ✅ 已覆盖（零码） |
| trust kill-switch + managed 优先 | default-silent + PolicyMode 同极性；无 hook 注册表 | 📋 design-only（无注册表可杀） |
| HookRunResult 四态 | bin println 状态行；无 --json 面 | ❌ 拒绝（装饰性，无消费者） |
| camel/snake 双兼容 | 管道契约禁止 | ❌ 拒绝（判据：管道契约） |
| level/type 判别器 | Notice 无该字段；路由是全局 env，无分级消费者 | 📋 design-only |

附带核实（非吸收、顺手排除）：`applescript_arg` 反斜杠+引号转义在（注入已防），
故本轮只补 caps 不碰转义。守门 `render_line_caps_long_fields`（精确计数 4003/257 +
短串零行为）；变异（摘截断）见红；全 crate 268 绿；探针 0。教训：测试算数把
source 11 字符漏了（4014≠4003），夹具改空 source —— 断言里的数必须手算一遍。
