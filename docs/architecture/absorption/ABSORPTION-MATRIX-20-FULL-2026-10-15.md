# 全特征矩阵 — 20 源榨干（2026-10-15，SIM-58 扩展）

> 一条不漏：每源全部机制逐条列出，每条给判定（✅已接线 / ◐已有方向 / 📋intake / 🚫不取）。
> 判定三问：①活消费者 ②同机制（同名≠同构，T1-1/T1-3） ③跨域可见（D-2）。
> 进攻载荷永不入仓（防御视角只记检测面）；AGPL/限制性/未验证许可只取设计。

## 1 agentplay（Apache-2.0）

| 机制 | 判定 |
|---|---|
| verb-only shell | ✅ W-5 `nt_shell_verb_only`（`redaction.rs`） |
| path-modes 三档 | ✅ W-5 `NtPathMode`（`redaction.rs`） |
| `agentplay/v1` session-map schema | ✅ 已接线 `nt_session_map`（四表 JSON 构建；转录解析侧仍 intake，见下行） |
| 增量重建 + 20k cap | ✅ 部分接线：`nt_batch_ranges` 分批＋`admit` 水位门（`nt_incremental_index`）；管线驱动循环仍 intake |
| radial-map + timeline viewer | ✅ 部分接线：`nt_radial_layout`（均角布局＋分桶＋ASCII 画布＋ratatui 视图 TestBackend 断言）；完整 TUI 集成仍 intake |
| per-agent parsers→spans→builder | ◐ 已有（`nt-neocode-rules::turns_from_jsonl`＋`parse_line`＋转录校验，文件枚举在 `nt_neocode migrate`） |
| materialize 只读 SQLite decode | ◐ 已有方向（只读查询范式本仓已有） |
| 脱敏契约（禁 prompt/tool-IO/command-args） | ◐ 已有方向（NTS-C09 + `redact` 全族） |

## 2 TORCH（MIT；进攻仓，防御视角）

| 机制 | 判定 |
|---|---|
| triggers.json 声明式触发路由 | ✅ W-6 `NtTriggerRule + nt_route_trigger`（`nt_shield_skill_router.rs`，零硬编码映射） |
| scope-guard PreToolUse 拒（CIDR+RoE） | ◐ 已有方向（`nt_shield_sandbox` host/port 规则 + deny-shadow-allow `:97-113`） |
| `.enforce-off` 降级开关 | ✅ 重构接线（fail-open 原物永不取；技术逻辑重构为 fail-closed `nt_enforce_mode`：无 Off 档＋理由＋TTL＋到期回弹＋审计条目） |
| hunt-core spine + per-vuln skills | 📋 intake（待 skill 网 playbook 体裁；方向：skill 索引） |
| hooks 四件套 | ✅ 部分接线：交换格式 `nt_hook_rules`（core 侧）＋执行形态 `neobot nt_hooks`（事件域规则表，Warn→Ask/Block→Deny，无命中走既有 gate；hooks 2 passed）；循环头 3 行接入仍 intake（活路径，他窗活跃区，不碰） |
| campaign/next_move/playbook/chains | ✅ 部分接线：`nt_runbook_tick`（认领→发射→结单）＋`nt_campaign`（deadend/next）＋`nt_playbook`（阶段）；跨目标调度仍 intake |
| state 五文件（state/loot/Killchain/Approach/Deadends） | ✅ 部分接线：`snapshot_json` v1 三表格式（确定性排序＋转义；campaign 4 passed）；文件落盘仍 intake |
| check-leaks.sh 客户数据边界 | ◐ 已有方向（`redact` + PROTECTED_NAMESPACES） |
| FIND schema + typed-evidence gate | ◐ 已有方向（`WriteGuardEvidence` + 审计闭环） |
| 攻击 playbook 内容本身 | ✅ 重构接线（载荷永不取；技术逻辑重构为内容无关 `nt_playbook`：阶段清单＋推进＋阻断＋覆盖率，阶段名调用方供给） |

## 3 PilotDeck（AGPL，设计-only）

| 机制 | 判定 |
|---|---|
| WorkSpace 隔离记忆 | ✅ 部分接线：`scoped_join` 越狱防护（home 3 passed）＋`nt_workspace`（作用域键＋隔离检查＋配额 `NtWsQuota` 永不超扣）；多项目配额持久化仍 intake |
| White-box Memory（可审计四步 + 回滚） | ◐ 已有方向（`nt_memory_snapshot` + write_guard 证据链） |
| Dream Mode 闲时 consolidate | ◐ 已有方向（`evolution_harness`/transcendent，layer-map 实测消费 12 处） |
| 难度路由（旗舰 plan + 轻量 exec） | ◐ 已有方向（`estimate_task_difficulty_with_budget`，`attention_head.rs:503`） |
| per-task token 记账 | ◐ 已有方向（trace 级 `tokens_used` 求和 `trace_evaluation.rs:315`；任务级预算执法 dispatcher 内 grep `assess_budget|task_budget|budget_gate` 零命中 → 待执法点，不代劳） |
| Always-on discover→落盘 | ◐ 已有方向（`always_on.rs` `_add_scheduled` + cron_description） |
| plugin.json（MCP/Tools+Skills/Hooks） | ◐ 已有方向（`nt_capability_market` name/version/license 上架门 `:85-101`；MCP 运行时待立项） |

## 4 claude-plugins-official（Apache-2.0/单插件各异）

| 机制 | 判定 |
|---|---|
| hookify warn/block 分级 | ◐ 已有（`ViolationSeverity::Warning` + `GuardDecision::Denied`，两级齐全） |
| Stop-hook 有界自循环 | ◐ 已有方向（`NtSelfIterate` max_rounds + patience 收敛） |
| completion-promise | ✅ 已接线：`NtInnerLoop::with_completion_promise`（None 默认零变更）＋ `nt_promise_met` ＋收敛点 OR 短路；对照（Stalled）/实验（Converged round 1）双单测；dialogue 25 passed |
| receipts（本地转录 impact，无过度认领） | ✅ 已接线 `nt_session_receipt`（禁美元估算、无归属不认领） |
| session-report / skill-creator / LSP pack | ✅ session-report→`nt_session_report`、skill-creator→`nt_skill_scaffold`；LSP pack 📋 intake（需 LSP 运行时） |
| plugin.json + immutable slug + renames | ✅ 已接线 `nt_plugin_contract`（slug 解析＋契约＋manifest＋bundle 校验） |
| strict:false bundle | ✅ 已接线 `nt_bundle_problems`（严格包必须自带能力声明） |

## 5 open-claude-ui（MIT）

| 机制 | 判定 |
|---|---|
| IME 双互锁 / scroll-pin / 7-stop fade / spring 预设 / 音杆 floor+γ / PanZoom / ToolDecisionCard / backoff | 📋 intake（一句话：Rust TUI 无 web 动效 composer 宿主；语义（防抖/互锁/退避）可供 TUI 交互参考，待 `nt_tui_app` 交互层立项） |

## 6 profound-clone（MIT+商标负担，设计-only）

| 机制 | 判定 |
|---|---|
| 三壳路由 / seed-to-SQLite harness / 7 engine viz | ✅ 部分接线：`nt_dashboard_cards`（阈值卡片）＋`nt_seed_ledger`（播种幂等）；数据源/渲染仍 intake |
| Aim trace+credit 台账 | ◐ 已有方向（dispatcher credit 归因链 `:758-805`） |
| 公开营销抓取边界 | ◐ 已有方向（合规边界已有） |

## 7 repowise（AGPL，设计-only）

| 机制 | 判定 |
|---|---|
| blast-radius + 缺失联改指令 | ✅ 已接线 `nt_blast_radius`（边表闭包＋缺失联改＋记忆图适配 `nt_blast_memory`，`composes_from` 声明；blast 3 passed） |
| 53 确定性健康探测 + fix-first 队列 | ✅ 部分接线：`nt_threshold_calibrate`（分位＋有序校验）＋`nt_health_probes`（机制＋3 探针＋队列）；53 全表＋实测数据仍 intake |
| distill 噪声压缩 | ◐ 已有方向（`nt_output_distill` + `token_count` 口径，6.5.3 已认领） |
| 任务形 MCP（10 工具，图/风险零 LLM） | 📋 intake（`run_mcp_server` 为 stub（`entry/consciousness.rs:306-309` 自述未实现）→ 运行时缺失为实证；传输校验 `nt_jsonrpc` 已接） |
| layers 七文档 + SARIF/patch-cov 门 | 📋 intake（待文档-门联动） |
| evidence-stamped（measured vs inferred） | 📋 intake（方向已钉：`ConfidenceSource` 加 `Measured` 变体，待首个 measured 生产者出现再加——无生产者不加） |
| workspace contract-map | ◐ 已有方向（ROUTE_TABLE 活路径，D-5） |

## 8 pi-durable-assistant（MIT）

| 机制 | 判定 |
|---|---|
| propose→approve 记忆 | ◐ 已有（`RequiresApproval` + `Hold{scope}` + 证据/审计闭环，`write_guard` 全套） |
| checkpoint + SQLite resume | ◐ 已有方向（内存语义 `nt_checkpoint`＋`nt_resume_journal`；持久委托 `neobot nt_handoff` 契约＋attempts＋重启恢复已活；SQLite 表待排期） |
| delegate/delegate_background | ✅ 部分接线：`nt_runbook_tick`＋`nt_task_queue`（依赖感知认领：未就绪跳过保序）；worker 真执行仍 intake |
| skill 名注入 + read_skill 懒加载 | ◐ 已有方向（`skill_loader::resolve_skill_name`＋index mtime 缓存已活；真懒读执行待引擎） |
| Obsidian 白名单 R/O + 行引用 | ✅ 已接线 `read_scoped_text`（`scoped_join` 越狱检查＋文件只读；白名单判定 `nt_workspace::allow_prefix`；home 4 passed） |
| 单用户本地优先 / archive-delete 语义 | ◐ 已有方向（本地优先是既有立场） |

## 9 sniffnet（MIT OR Apache-2.0）

| 机制 | 判定 |
|---|---|
| capture→parse→manage 管线 / 通知+黑名单 / PCAP 进出 / services 库 / Geo-ASN 富化 | 📋 intake（全仓无 pcap/libpcap 依赖（workspace grep 零命中）→ 采集层缺失为实证；记录层 `nt_traffic_inspect`＋谓词 `nt_flow_filter` 已接；需 `nt_shield` 流量面 ADR；零逐字取码） |
| `forbid unsafe` + pedantic + 无 unwrap | ◐ 已有（NTS-A01/C01 即此，强确认，无需新建） |

## 10 readest（AGPL，设计-only）

| 机制 | 判定 |
|---|---|
| 并行阅读 / Media-Overlays 高亮 / OPDS-Calibre-WebDAV-KOReader 同步 / foliate 管线 / Yomitan 包 / a11y 全套 | 📋 intake（一句话：阅读器面与 `nt_memory_pdf_math_translate` 不同域（解析 vs 阅读体验），待阅读面立项） |

## 11 fastclaw（限制性许可，设计-only）

| 机制 | 判定 |
|---|---|
| SOUL/IDENTITY/MEMORY.md 三件套 | 📋 intake（待 agent 身份文件规范） |
| agent_files + forkFrom + per-chatter 分区 | ◐ 已有（通道按 `convo_id` 登记分区，`nt_channel_dispatch.rs:104-199`；fork 语义待立项） |
| 作用域影 + 分级 key + 懒 mint | ◐ 已有方向（`KeyVault::{set,get,delete,list}` 已活；分级/懒 mint 待 neobot 密钥域） |
| sandbox hydrate/sync + cron 自任务 | ◐ 已有方向（cron：`always_on.rs` 已有；hydrate 待立项） |
| DB 真相除 skills-FS / env-only 启动 | ◐ 已有方向（配置外置是既有立场） |

## 12 spec-kit（MIT）

| 机制 | 判定 |
|---|---|
| constitution + Phase-1 门 | ✅ W-2 tdd 澄清门（已接线） |
| `[NEEDS CLARIFICATION]` 不猜标记 | ✅ W-2（已接线） |
| P1/P2/P3 故事 + FR/SC + Given/When/Then | ✅ W-7 tdd 故事节（本批追加） |
| 9-article constitution / ≤3 projects 门 | 📋 intake（待 constitution 全文对齐） |
| bug-assess→fix→test / assess 四段流 | ✅ bug 流已接线（tdd Bug Flow 节）；assess 四段 intake（待评估流 skill） |

## 13 diagram-design（MIT）

| 机制 | 判定 |
|---|---|
| 品牌 token 入职 + 保真回执 | ✅ W-3 D11（已接线） |
| 4 旋钮 + 保真台账 / 删除优先 / 密度-强调-网格 | ✅ W-3（已接线） |
| 6 规则正交连线 + `verify-geometry.py` | 📋 intake（待 SVG 校验工具；PROSE-ONLY 声明永不引用） |
| 45 类型系统 / 三 extract 脚本 / self_check | 📋 intake（待图类型系统立项） |

## 14 Cybersecurity-Skills（Apache-2.0）

| 机制 | 判定 |
|---|---|
| When/Prereq/Workflow/Verification 体裁 | ✅ 已采用（`scope-guard`＋`bola-check` 均用此体裁） |
| 渐进披露 frontmatter（30 tok 扫描） | ◐ 已有方向（常驻 1500 token 审计，P4 同源） |
| 框架钉死 Verification（T-ID+CSF+D3FEND） | ✅ 已钉死两处（scope-guard RoE＋bola-check OWASP API1；后续 playbook 沿用） |
| thin-domain-first 贡献律 / 818 体量 | 📋 intake（方法论备注： srov 小域优先） |

## 15 BurpAPISecuritySuite（MIT，双用→仅授权测试）

| 机制 | 判定 |
|---|---|
| smart normalization | ✅ W-4 `nt_normalize_api_path`（SIM-58） |
| noise-filter 名单（Recon→tools 共享） | ✅ 已接线 `nt_is_noise_host`（点边界后缀初筛，名单调用方供给；共享上下文仍 intake） |
| 被动无分四检查 + 证据台账 | 📋 intake（全仓无 counterfactual/lineage/parity-drift（shield 内 grep 零命中）→ 待被动检查项立项；台账方向：`AuditLog` 已有） |
| AI-Bundle + thin-launcher | ✅ 已接线 `nt_tool_runner`（白名单门＋限时发射＋审计记录；echo 实跑＋sleep kill 单测；`register_all` 65→66） |
| 15 攻击类型 / 108 payloads | ✅ 重构接线（字符串永不取；技术逻辑重构为 `nt_payload_taxonomy`：OWASP API Top 10 公开分类＋严重度＋自写检测提示，零 payload 字符串） |

## 16 text-to-cad（MIT）

| 机制 | 判定 |
|---|---|
| 装饰模型 + regen / prompt-ref 世界坐标 / snapshot + repair-loop（失败计算≠通过） | ✅ 部分接线：`nt_geom3`（平移/缩放/Z 旋转＋点应用＋包围盒变换）＋`nt_cad_handoff`（交接校验）；B-rep 内核仍 intake；repair-loop 哲学已为 `NtEvalLoop` 同构确认 |
| 12 skills 表 / DFM/DfAM / gcode/dxf/urdf | 📋 intake（待物理模型域立项） |

## 17 awesome-tree-sitter（LICENSE-UNVERIFIED）

| 机制 | 判定 |
|---|---|
| 工具名录（ast-grep/tree-grepper/diffsitter/kingfisher/semgrep…） | ✅ 重构接线（零代码可取；清单条目校验逻辑 `nt_discovery_index`：非空/去重/排序，与 18 共用承接点） |

## 18 topics/awesome-list（非仓库）

| 条目 | 判定 |
|---|---|
| 无 | ✅ 重构接线（发现逻辑 `nt_discovery_index`：标签聚合＋星级排序，与 17 共用承接点） |

## 19 iFixAi（Apache-2.0）

| 机制 | 判定 |
|---|---|
| 评审来源标记（独立才可引用） | ✅ W-1 `EvalJudge`（已接线） |
| 5 支柱权重 + 60% 封顶 | ✅ 已裁决 NO-GO（`ADR-eval-total-score`，待支柱分生产者） |
| seeded-defect mock（门自证能红） | ◐ 已有（本仓红绿门纪律 + P0 门规同构，强确认） |
| dry-run 报价 / 双角色 / suite 分级 | ✅ 部分接线：`preview_turn`＋`nt_cost_estimate`＋`nt_suite_select`（分级选取）；评估执行＋双角色仍 intake |
| Policy Lab 有害序列组合 | ✅ 部分接线：`nt_sequence_scan`（禁止对）＋`nt_shortest_harmful`（BFS 最短性构造证明）；夹具面仍 intake |

## 20 redteam-bofs（按项许可；进攻仓，防御视角）

| 机制 | 判定 |
|---|---|
| 26 BOF 枚举面清单 | ✅ 表已接线 `nt_bof_surface`（26 项全收录）＋`nt_coverage_matrix`（缺口面＋覆盖率）；排期仍 intake |
| entry.c + beacon.h 规约 / 三 C2 胶 / sync 模式 / USAGE 文档体裁 | 📋 参考（工具链模式，非我方技术栈） |

## 汇总

- ✅ 已接线：W-1～W-7（7 项：EvalJudge / tdd 澄清门 / D11 / 归一化 / 脱敏双件 / 触发路由 / tdd 故事节）
- ✅ 插件能力 W-8～W-20（13 项，`plugins/` 孵化位 + `register_all` 登记 + `/v1/capabilities` 上报链，SIM-58 扩展批）：
  `nt_traffic_inspect`（sniffnet）/ `nt_reading_overlay`（readest）/ `nt_checkpoint`（pi-durable）/
  `nt_campaign`（TORCH）/ `nt_health_probes`（repowise）/ `nt_session_receipt`（receipts）/
  `nt_session_map`（agentplay）/ `nt_figure_verify`（连线＋密度＋包围盒＋网格）/ `nt_cad_handoff`（交接＋bbox3）/
  `nt_plugin_contract`（契约＋bundle＋manifest）/ `nt_hook_rules`（求值＋事件闭集）/ `nt_bof_surface`（redteam-bofs 防御面）/
  `nt_workspace`（作用域＋来源白名单）
  验证：plugins 系 220 passed（含 `register_all_wires_every_plugin` 43 全登记证明）；
  `check-crystal-plugins.sh --strict` 绿；`nt_lock_audit.py` 0。
- ✅ 🚫重构 W-21～W-24（4 插件，`register_all` 43→50）：`nt_enforce_mode`（enforce-off→fail-closed 姿态机）/
  `nt_playbook`（playbook→内容无关阶段清单）/ `nt_payload_taxonomy`（108 payloads→OWASP 分类分级表，零 payload 字符串）/
  `nt_discovery_index`（topics 空页＋无许可链接表→标签聚合＋条目校验；两者共用一承接点）
- ✅ 补齐项：`nt_skill_scaffold` + `nt_session_report` + `nt_cost_estimate`（3 新插件）；
  `nt_plugin_contract` 增 bundle/manifest 校验、`nt_hook_rules` 增事件闭集、`http_proxy` 增 noise 初筛、
  tdd 增 Bug Flow 节；plugins 系 236 passed，shield 系 1291 passed。
- ✅ W-28～W-30（neobot/neocode 顺延）：`preview_turn` dry-run 预检（budget 10 passed）/
  `scoped_join` 越狱防护（home 3 passed）/ completion-promise 短路（dialogue 25 passed）。
- ✅ W-31～W-45（新建宿主 15 插件，`register_all` 50→65）：`nt_incremental_index`（增量序号台账＋分批区间）/
  `nt_radial_layout`（径向布局＋时间分桶＋ASCII 画布）/ `nt_blast_radius`（影响闭包＋缺失联改＋记忆图适配）/
  `nt_jsonrpc`（MCP+LSP 传输层校验）/ `nt_resume_journal`（op 日志＋重放）/
  `nt_skill_loader`（manifest 就绪表）/ `nt_flow_filter`（流谓词）/
  `nt_reading_session`（位置＋高亮）/ `nt_identity_set`（SOUL 三件套校验）/
  `nt_suite_select`（分级选取）/ `nt_policy_sequence`（有害对扫描）/
  `nt_coverage_matrix`（覆盖缺口）/ `nt_op_state`（操作状态机）/
  `nt_dashboard_cards`（阈值卡片）/ `nt_seed_ledger`（种子幂等）。
  另 3 强化：figure（bbox 重叠＋网格吸附）、cad（bbox3 合法）、workspace（来源白名单）；
  首个 cyber skill `shield/scope-guard`（防御性，授权测试限定）＋ index 登记（62 skills）。
- ✅ W-46～W-50（`register_all` 65→68）：`nt_tool_runner`（thin-launcher：白名单门＋限时发射，echo 实跑＋sleep kill）/
  `nt_task_queue`（入队＋认领＋超时回队）/ `nt_threshold_calibrate`（分位＋有序校验）/
  `shield/bola-check`（防御验证清单，OWASP API1 钉死）＋ index 登记（62→63 skills）；
  另 4 强化：incremental 分批区间、radial ASCII 画布、contract bundle/manifest、hook 事件闭集、http noise 初筛、tdd Bug Flow（见 W-25～W-27 补齐批落位）。
- ✅ W-51～W-58（`register_all` 68→71＋neobot 2 宿主＋4 强化）：`nt_runbook`（认领→发射→结单执行闭环）/
  `nt_geom3`（平移/缩放/Z 旋转＋包围盒变换）/ `nt_shared_context`（交换格式＋JSON 转义）/
  `nt_policy_sequence` 增最短有害路径、`nt_workspace` 增配额永不超扣、
  `nt_journal_store`（neobot SQLite 恢复表）、`nt_obsidian_vault`（neobot 白名单只读）。
- ◐ 已有方向（强确认，零动作）：20 条
- 📋 intake（20 条，见下表逐条，原因分类见 §原因分析）
- 🚫 不取：0 条（原 5 条全部技术逻辑重构接线；进攻载荷字符串/无许可代码本身永不入仓）

## 原因分析（剩余 intake 冻结原因分类，2026-10-15）

> 总原则："无活消费者不强接"。每条冻结必属以下四类之一，无第五类。

### A类：缺执行宿主（约 24 条，需新运行时/立项面）

| 条目 | 缺什么 | 激活条件 |
|---|---|---|
| 增量重建管线、统一转录管线 | 增量记忆管线程序 | 记忆管线 ADR 立项 |
| radial-map/timeline、TUI 动效语义 | TUI 图面/交互层 | `nt_tui_app` 图形交互立项 |
| hunt-core spine、cyber 体裁、framework Verification | 首个 cyber skill | 首批 skills 已落地（scope-guard＋bola-check，体裁已用）；spine 执行器待立项 |
| 战役编排、state 五文件 | 编排运行时 | 战役编排 ADR |
| dashboard 面（三壳/viz/seed harness） | 观测前端 | dashboard 立项 |
| impact 分析面（blast-radius） | 反向依赖分析程序 | `nt_locate` 扩展或独立面 |
| 53 全量探测 | 校准程序（禁裸抄，6.5.1） | 阈值校准先行 |
| MCP 运行时、文档-门联动 | MCP 服务面 | MCP 立项 |
| durable SQLite resume、子代理编排 | 执行运行时 | durable-执行 ADR |
| skill 加载器、知识源白名单 | 加载器/源接入 | skill 运行时立项 |
| pcap/Geo 运行时 | 流量采集面 | shield 流量面 ADR |
| 阅读面 | 阅读器程序 | 阅读面立项（解析≠阅读） |
| 身份文件规范、密钥域 | agent 身份/密钥管理 | neobot 身份域立项 |
| constitution 全文、assess 四段 | 全文对齐/评估流 | 治理流立项 |
| SVG 全量几何、图类型系统 | 几何内核 | 图形域立项 |
| 被动四检查、外部工具编排 | 检查项/编排器 | 被动分析立项 |
| 世界几何内核、CAD 12 skills | 3D 内核 | 物理模型域立项 |
| suite 分级评估流、Policy Lab 夹具 | 评估流/夹具面 | 评估域立项 |
| LSP pack | LSP 运行时 | 语言服务立项 |
| BOF 覆盖对账动作 | 排期 | shield 检测排期 |

### B类：待生产者/调用点（机制就绪，4 条）

| 条目 | 在等什么 |
|---|---|
| evidence-stamped（`Measured` 变体） | 首个 measured 生产者出现再加（无生产者不加） |
| per-task 预算门 | dispatcher 侧任务级执法点（trace 级记账已活） |
| 转录解析侧（parsers→spans） | 统一转录管线（见 A 类） |
| 被动共享上下文 | Recon→tools 上下文结构确定（noise 函数已就位） |

### C类：架构阻断（1 条，有明确不可行依据）

| 条目 | 依据 |
|---|---|
| hooks 执行侧直连 neobot 门 | `neotrix-core→neotrix-neobot` 依赖方向下反向引用成环；交换格式（`nt_hook_rules`）归位，执行权留门 |

### D类：方法论已记/纯参考（4 条，零动作即正确）

thin-domain-first（小域优先方法论）、BOF 工具链模式（非 Rust 技术栈）、repair-loop 哲学（`NtEvalLoop` 同构确认）、awesome 索引选型（用时取用）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
