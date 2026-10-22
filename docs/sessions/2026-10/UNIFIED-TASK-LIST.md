# 统一任务清单（全域交接文档 + 路线/审计文档 + 遗留缺陷 + 排期正典 + TODO.yml 台账）

> 本文件是**生成物**（`plugins/scripts/ops/nt_unified_tasks.py`），不要手改。
> 改判据改生成器再重跑；`--check` 是门（产物与源不一致 ⇒ rc=1）。

## 0. 口径与铁律

1. **唯一任务数据源仍是 `TODO.yml`** —— 本清单是**视图**，不替代正典。
2. **并集不是相加** —— 遗留缺陷入口、排期正典与特性级清单**指向同一批工作**
   （依据 `docs/sessions/OPEN-DEFECTS.md` §去重说明）⇒ 下面每个数都标了口径。
3. **散文提取不自动晋升** —— 交接/路线/审计文档正文里的待办是自由散文，机器只给候选；
   候选一律进 §5 分诊队列，**登记进台账是人的裁决动作**。

## 1. 总量（按口径分列，不要横向相加）

| 口径 | 数量 | 说明 |
|---|---:|---|
| 台账在账（TODO.yml 全部） | 163 | 其中待办 162 / 进行中 1 |
| 遗留缺陷入口未关闭 | 2 | `OPEN-DEFECTS.md`「待处理」表内未标已修的行 |
| 排期正典未完成（批次 A~E） | 6 | `FINAL-ROADMAP` §5，去掉已标完成行 |
| 特性级清单未完成（第 1 部分） | 12 | `FEATURE-MAP-TASKS` 第 1 部分 |
| 需裁决项（排期 + 特性两侧） | 9 | 需项目所有者裁决，agent 不能自裁 |
| 架构审计非绿门 | 2 | 跑仓内既有判据的结果（快照，带 HEAD sha）⇒ 权威值看 CI |
| **去重后并集** | **193** | 同一件事只算一次；映射见 §4 |

## 2. 台账（TODO.yml，唯一真源）

| 优先级 | id | 状态 | 标题 |
|---|---|---|---|
| high | `bench-bin-rusqlite-type-mismatch` | 未开始 | bin neotrix-shanhai-link 编译不过 —— rusqlite 类型不匹配（expected rusqlite::Connection, found Conne |
| high | `ci-clippy-leg-not-gating` | 未开始 | CI clippy 覆盖：15/16 crate 已入两条腿（含工具链钉回仓库钉版）⇒ 余 1 个 crate 待净身入腿 |
| high | `commit-safe-wrapper` | 未开始 | 安全提交包装 nt_commit_safe.sh —— 治共享 index 的双向污染（夹带 + 旧副本回滚） |
| high | `crystal-plugin-compat-path-nt-data-cell` | 未开始 | 晶体插件边界门实测红：nt_data_cell 缺顶层兼容导出（旧路径必须继续可用），而该文件正被别窗改动 |
| high | `crystal-plugins-boundary-real-defect` | 未开始 | 晶体内核/插件边界真缺陷：nt_ingestion 该提升为内核 + nt_data_cell 漏 re-export + purity_passed DTO 未接线 |
| high | `dead-test-and-false-green-detectors` | 未开始 | 把「死用例」与「假绿」从个人纪律做成机器可查的门（死用例静态检出 + 端到端判据必须走生产接线点） |
| high | `full-lib-green-evidence` | 未开始 | 全量 lib 测试的绿证据（本机三次被环境挡：链接 SIGKILL ×1 + 会话重启 ×2） |
| high | `game-generator-clean-tree-integration-verify` | 未开始 | nt_game/nt_generator 的仓内集成验证（整个 neotrix crate 编译 + cargo xl 全量）尚未在本机完成 —— 只有离仓 harness 证据 |
| high | `gate-ci-wiring-new-gates` | 未开始 | 四道新门接 CI：一半已接（readout / test-registration），另一半有明确不接理由与复审条件 |
| high | `gate-noeffect-coverage` | 未开始 | 门「判据未生效 ⇒ 必须非 0」的覆盖审计 —— 自证/探针证明不了的那一象限 |
| high | `gate-strict-red-set-2026-10-22` | 未开始 | 10 道登记门在 --strict 下是红的：接进 CI 就会常红，缺口需逐条修 |
| high | `github-docs-only-guard` | 未开始 | GitHub 仓库已重建为 docs-only —— 需防并发窗口把含源码的分支推回 |
| high | `headroom-agent-egress-accounting` | 未开始 | 对话主路径压缩生效但出口账缺失 —— ShrinkProvider 未持有 CallEvent observer，JSONL shrink_* 仅覆盖 GatewayV2 |
| high | `headroom-feature-gates-verify` | 未开始 | Headroom 压缩落地的 feature 门未跑完（本窗卡 desktop 后主动中止）；需复跑 7 个非默认 feature |
| high | `integration-surface-burndown` | 未开始 | integration 红面收敛（enum2 全量枚举 16 bin / 32 测试；T2 聚合修复后全域首次可见） |
| high | `isolated-verify-postrun-guard` | 未开始 | 隔离验证器缺两道闸 —— 跑完命令后不核对树（⇒ 判定可能来自「目标没编」）＋ 不记录「哪些目标真被编了」 |
| high | `judge-reflex-r1-r5-r6-close` | 未开始 | 反射门 R1/R5/R6 收口（PASS 5 / FAIL 3）⇒ 才能去掉 CI 的 continue-on-error |
| high | `judge-registry-ci-two-way-ledger` | 未开始 | 门登记 ⇄ CI 双向对账缺失：31 条登记门真没人跑、52 个 CI 脚本未登记、196 个脚本既无腿也无豁免 |
| high | `kb-backup-retention-by-bytes` | 未开始 | KB 备份按「份数」保留（keep_n=10）⇒ 库越大越致命：6.8G × 10 = 68G 备份 |
| high | `local-run77-commits-merge` | 未开始 | 本地 10 条提交（run-77 修复 + §9.27 交接 + TODO 14→13）只在 /tmp/nt_fix75 与 backup 分支 —— 须合并进主工作树 |
| high | `mcp-snapshot-regenerate-after-game-tools` | 未开始 | MCP 发布面加了 game_generate / game_play 后，冻结面快照 config/mcp-tools-snapshot.json 尚未由 live 二进制重生（ |
| high | `neobot-tool-exec-isolation` | 未开始 | neobot 工具执行隔离：文件面 + 命令面都上了路径牢笼（词法），实测漏判/误判清单已列，剩沙箱级缺口 |
| high | `neocode-deny-source-merge` | 未开始 | neocode 两套 deny 源未合并 —— config rules 的 deny 未进暴露面（工具描述仍可能给模型） |
| high | `neocode-permission-mode-unreachable` | 未开始 | neocode 的 permission_mode 没有任何生产写点 ⇒ 模式永远 auto，shell 实际无审批 |
| high | `nt-web-redirect-not-rechecked` | 未开始 | 抓取链不逐跳复核重定向 ⇒ 私网可达性可绕（red-bean-qing-tuan 的每跳复核缺口） |
| high | `rg-silent-failure-guard` | 未开始 | rg 在重 I/O 下静默返回 0 ⇒ 否定断言必须带对照探针（已有 rg_reliable.py，未接进门） |
| high | `secret-vault-key-not-agent-visible` | 未开始 | 密钥金库的「agent 永远看不到明文」这一层没有 —— read_key 把明文交回调用方 |
| high | `security-wiring-zero-consumer-triage` | 进行中 | security-wiring zero-consumer triage——首轮 243 条完成；余量 235 条按 zone 处决（nt_shield 18 高优先） |
| high | `shared-index-stale-market-entry` | 未开始 | 共享 index 里 nt-core-capability-tree/src/market.rs 是旧版本 —— 不带 --only 的提交会回退 ec19be9f0 并让测试重新 |
| high | `thin-orchestrator-phase-template` | 未开始 | 编排器薄化 —— 缺确定性阶段模板（FB Thin Orchestrator 对账的实缺口） |
| high | `tool-message-protocol-order-other-sites` | 未开始 | Message::tool 参数序（协议序）仍有反序点 —— 内容进 tool_call_id 字段、id 进 content |
| high | `trade-d1-minor-columns` | 未开始 | 贸易 D1 金额整数化落库 —— 双写过渡（REAL 列旁加 *_minor INTEGER），⛔ 阻塞于 nt_trade_store.rs 他窗 WIP |
| high | `trade-d2-fx-snapshot-columns` | 未开始 | 贸易 D2 汇率快照落库 —— PO/报价/付款三表各加快照列，结算与退款引用快照而非现查 |
| high | `trade-ecommerce-benchmark-core-defects` | 未开始 | 外贸电商系统对标与缺陷修复核心建议已落文档（D1–D8）；P0 前置=金额整数化/汇率快照/收货原子性/幂等 |
| high | `trade-idempotency-same-transaction` | 未开始 | 贸易 D4 幂等 —— 悬空 PENDING 键永久 409（可用性缺口）；裁决选 B（过期回收）先做、A 第二阶段、C 不做 |
| high | `trade-lead-role-layer-e2e-http` | 未开始 | 对话询盘端点的端到端 HTTP 用例（起真服打一次 POST /v1/trade/leads/conversation） |
| high | `trade-product-g0-decisions` | 未开始 | 产品 G0 决策 Q1–Q7 需用户拍板（试点客户 / 目标市场 / 定价 / 数据驻留 / 密钥托管 / 首发范围 / 内嵌域处置） |
| high | `trade-product-object-drafts` | 未开始 | 产品 N3：对象动作产出草稿（询价给采购 / 催尾款 / 生产同步）—— 已接上（一条通用路径，不是三份） |
| high | `trade-web-launch-blockers` | 未开始 | 外贸 Web 上线前 3 个 P0 阻断（贸易面未鉴权/生产库内存态/无限流）+ 业务链 E2E 与探活缺失 |
| high | `unwired-spec-annotation-must-attach-to-item` | 未开始 | 零读点批注插错位置曾把 HEAD 打成红的 —— 批注缺机器标记 ＋ 无「悬空 doc 注释」扫描门 |
| high | `windows-ledger-42-closure` | 未开始 | windows ledger 42 条修复收口（c1ad8bac5；run-71 验收 + hook×8/tui×7 他窗遗留 15 条） |
| high | `windows-leg-compile-2of2` | 未开始 | windows 腿编译验收（2/2）：源码面已收口（proxy_control 0620ab115 + bins 静态净），余 CI windows job 复验 |
| high | `zero-consumer-backlog-1348` | 未开始 | 零消费者欠债 1336 条（真死）—— 首批已处置 12 条，余项待逐条开码 |
| medium | `absorb-window-lessons-into-kb` | 未开始 | 把 2026-10-20 两轮并行窗口的 15 条缺陷/教训入 KB（experience 命名空间，cycle 连续） |
| medium | `arch-gates-windows-vacuous-pass` | 未开始 | architecture_constraints 测试在 windows 真空通过（find 解析为 System32 find.exe → 文件列表空 → 结构上不可能判红）；本 |
| medium | `b22-recover-batch21-deepread-artifacts` | 未开始 | batch-21 两份深读底稿原文被误删（引文级证据丢失）—— 需重跑 QuorumForge/axuse/agentrun 与 DeepInfer/invisible_selen |
| medium | `bare-name-pointer-attribution` | 未开始 | 裸名指针归属：54 处引用只写文件名不写路径（重构后落到 22 个子目录）⇒ 需逐条判定归属目录才能写成完整路径 |
| medium | `capability-market-ui-panel` | 未开始 | 能力市场缺桌面 UI 面板（API/CLI 两面已齐备）⇒ desktop-ui 的 5 个 pmode 里都没有能力市场入口 |
| medium | `capability-ring-inner-verification-wiring` | 未开始 | ring_inner 的结果层判定从未接线：InnerVerification 零消费者、retrieval_allowed 零读点 ⇒ KB namespace/sensitiv |
| medium | `capability-tree-clippy-debt` | 未开始 | nt-core-capability-tree 的 --all-targets 余 35 条 clippy 存量（18 条在他窗在途文件 ＋ 17 条在干净文件可清）⇒ 该 cra |
| medium | `capability-tree-market-manifest-drift` | 未开始 | nt-core-capability-tree 的 market 清单测试在干净检出 @HEAD 上就是红的（既存失败，非本窗引入） |
| medium | `cargo-audit-findings-triage` | 未开始 | 依赖审计（cargo-deny）——六轮修复完成（63→39 块）；余量全上游卡死（agent-sandbox / zip-anydoc / zim / tun-rs / ttf- |
| medium | `ci-clippy-1.99-lint-drift` | 未开始 | CI clippy 工具链漂移（已裁：钉 1.94.0 + 2 条残余 scoped allow；1.99 升级演练 140 条待做） |
| medium | `ci-wire-3-uncovered-gates` | 未开始 | 四道门既没接 CI 也没登记豁免（门覆盖元门 P1 判红）：genui-routing-check / harness-scan / nightly-status-gate / n |
| medium | `core-all-targets-debt` | 未开始 | neotrix（core）的 --all-targets 存量已见 3 条、全量条数未测完 ⇒ 该 crate 暂保持 --lib 腿 |
| medium | `decor-noise-r6-stock-debt` | 未开始 | R6「标记用文字」的存量装饰符号债 —— 干净检出 116 个文件带装饰符号（棘轮新增 0）⇒ 收口条件与分批口径 |
| medium | `disk-usage-semantic-adoption` | 未开始 | 磁盘计量口径：落盘占用（calculate_disk_usage）要不要接管 size_bytes？—— 语义裁决，非纯重构 |
| medium | `doc-pointer-drift-repo-wide` | 未开始 | 指针漂移的仓级存量：全仓 tracked Markdown 里约 2037 处指向不存在路径（多为计划文档里的历史设想）⇒ 需分流处置 |
| medium | `domain-prefix-adjudication` | 未开始 | 节点 id 前缀与 domain 字段不同源 47 处 —— 裁决「以哪边为准」（门只防增长，不判对错） |
| medium | `edgar-kb-ingest-wiring` | 未开始 | EDGAR 的 XBRL 事实抓取与 KB 入库路径已实现但零消费者（待接线） |
| medium | `entry-crate-path-prefix-confusion` | 未开始 | entry/ 属二进制 crate ⇒ 引用 lib 层路径必须写 neotrix::（social.rs:16-17 已有明文规则）⇒ wiki.rs 违反致编译红 |
| medium | `evo04-browser-target-id-wiring` | 未开始 | 浏览器「目标寻址」只到数据契约 —— 快照表/单RTT操作包零生产消费者，且 resolve() 没映回 selector |
| medium | `exp-distill-cjk-verify` | 未开始 | 50304f276 的 exp_distill CJK 二元字修复未经真二进制验证（本窗吸收用旧 bin ⇒ 蒸馏 0 组） |
| medium | `experience-hub-zero-consumer` | 未开始 | 记忆索引（hub）零消费者 ⇒ 「会话开始注入索引」未接线，且记忆有用性未计量（MemCurrent 缺口） |
| medium | `fake-signal-r4-guard-awareness` | 未开始 | check-fake-signal 的 R4 判据对「字面量赋值」格式敏感（同行不报、三行报）—— 需裁决口径 |
| medium | `fmt-gate-missing` | 未开始 | 仓在 HEAD 不是 rustfmt 干净（各文件 5–65 处差异）且没有 fmt 门 ⇒ 格式债无人管 |
| medium | `game-generator-archetype-coverage` | 未开始 | 游戏生成器只覆盖 3 个内核（Placement / SlideMerge / Draft），上游 9 个 genre 里多数未覆盖 |
| medium | `game-generator-web-artifact` | 未开始 | 游戏生成器的 Web 运行时缺产物出口（TargetRuntime::Web 只改计划书与能力束，不产出可玩网页） |
| medium | `gate-data-sameness-selfcheck` | 未开始 | 核心建议：门要判的那份数据，必须与真正被读的那份同源 ⇒ 审计现有关于共享 index / 工作树的门 |
| medium | `github-push-ban-policy` | 未开始 | 「禁止推送源码到 GitHub」已写入 AGENTS.md Always-On Core Rules —— 扩面与复核待做 |
| medium | `harness-always-on-cap-exceeded` | 未开始 | harness 的 always-on 内容 15271 字符 > 帽 14000 ⇒ 门当前红，已豁免但缺口在 |
| medium | `headroom-real-traffic-validation` | 未开始 | Headroom 压缩缺真实出口流量验证 —— 节省率与 retrieve 需求均未测 |
| medium | `headroom-shrink-retrieve-wiring` | 未开始 | 压缩存储 retrieve/stored_entries 无生产调用方 —— marker 只带 id，模型无法自动取回 |
| medium | `install-dialog-null-panel-crash` | 未开始 | 桌面「安装插件」对话框可带走 app —— 原生 NSOpenPanel 返回 NULL ⇒ 依赖 unwrap panic（选项 a 已实施=面板内路径输入；余真机探针复跑） |
| medium | `integration-test-reenable-nt-meta` | 未开始 | 集成测试仍被禁用：neotrix-core/tests/nt_meta_integration.rs.disabled（5 处 E0432 import + 3 条前置）⇒ 当前无 |
| medium | `judge-generator-pointer-selfcheck` | 未开始 | 生成器写出前必须自检指针存活（fail-closed）：重建即产出死链 |
| medium | `judge-three-layer-vocabulary-conflict` | 未开始 | 「修裁判」P0-4 —— 三套层词汇融合为一套（裁决：不做拍平，做「一套规范 + 显式轴分离 + 一道门」） |
| medium | `layerfs-clean-end-refuse-uncommitted` | 未开始 | 「收工拒绝未提交」机制 —— 交接完成前若本窗声明路径仍有未提交改动 ⇒ 不得标完成 |
| medium | `main-worktree-shared-wip-attribution` | 未开始 | 主工作树 59 处未提交改动与 TODO.yml 22 条属他窗（trade/headroom 窗）WIP —— 须由属主窗口自行提交 |
| medium | `multi-agent-coordinator-name-collision` | 未开始 | 两个同名 MultiAgentCoordinator（计划编排面 / 智能体分派面）⇒ 消歧（改名或命名空间） |
| medium | `multi-agent-zero-consumer-cleanup` | 未开始 | multi_agent 五个子模块跨文件消费者为 0 —— 「已建成未接线」的多 agent 能力面 |
| medium | `neobot-all-targets-debt` | 未开始 | neotrix-neobot 的 --all-targets 存量余 15 条（14 条在他窗在途文件 ＋ 1 条待随他窗提交落地）⇒ 该 crate 暂不能进 --all-tar |
| medium | `neobot-approval-two-surfaces` | 未开始 | neobot 审批面两套并存（ledger findings vs review_queue 选择题面板）⇒ 语义分裂（桌面走前者、CLI 走后者） |
| medium | `neobot-changes-panel-ui` | 未开始 | neobot 桌面端「本轮文件」页 —— 列出本轮文件改动并渲染 diff（content_omitted 的第一个真实读点） |
| medium | `neobot-desktop-realwindow-e2e` | 未开始 | neobot 桌面真窗 e2e —— 已真跑并覆盖 9 环，仍缺 4 项新功能（重生成 / 编辑用户消息 / 分页 / 压缩摘要可见） |
| medium | `neobot-http-retry-backoff` | 未开始 | neobot HTTP 单跳无重试：429/5xx 直接变成用户可见失败 |
| medium | `neobot-mcp-cancel-unwired` | 未开始 | neobot 停止信号到不了 MCP 调用：单次最长 20s 无法中断 |
| medium | `neobot-nightly-launchd-schedule` | 未开始 | neobot 夜间真窗 e2e 的调度：真机装/卸已验通 ＋ 真跑在飞，剩「跑出 report.md」与常驻化 |
| medium | `neobot-realwindow-nightly-window` | 未开始 | neobot 真窗 e2e：失败静默已修（退出码），门已存在；剩一次真跑与 CI 接线 |
| medium | `neobot-skill-bundled-tools` | 未开始 | 技能自带工具没有授权口径（技能只能给指令，不能扩能力面） |
| medium | `neobot-ui-contract-outputs` | 未开始 | desktop-ui/ui-contract.json 有 9 个命令的输出形状仍是 null |
| medium | `neocode-acp-editor-unwired` | 未开始 | neocode 的 ACP 服务零消费：AcpServer::run_stdio 没有任何生产入口 |
| medium | `neocode-auto-compact-config-dead` | 未开始 | neocode 的 auto_compact 配置零读点，交互面也没有 /compact |
| medium | `neocode-doc-stale-round2` | 未开始 | neocode 第二轮陈旧陈述订正（4 条新发现 ＋ 基准文档过期行） |
| medium | `neocode-doctor-verify-spec` | 未开始 | neocode 规格缺口：bundled /doctor 四区 与 /verify＋/run 食谱闭环（先出规格，勿自造） |
| medium | `neocode-hooks-trigger-density` | 未开始 | neocode hooks 只接了 6/33 个事件（其余 27 个配了也不触发） |
| medium | `neocode-provider-ssrf-guard` | 未开始 | neocode provider base_url 的 SSRF 最小闭环（出网白名单校验）—— 现在做最便宜，开放自定义地址后就变贵 |
| medium | `neocode-readout-ratchet` | 未开始 | neocode 成熟度读数（文件/行/测试数）手工维护 ⇒ 已漂移；改为门重算比对 |
| medium | `neocode-tool-arms-consistency-gate` | 未开始 | neocode 暴露面工具表与 execute_tool 的臂表无门钉住 —— 现在逐项一致（8 == 8），但改了任一边不会红 |
| medium | `nt-locate-ast-layer` | 未开始 | nt_locate 缺 AST 定位层（tree-sitter 吸收待做）—— 旧文档的 L4/--no-ast 说法已订正为「待做」 |
| medium | `orphan-dir-gate-path-attr-blindspot` | 未开始 | check-orphan-dirs.sh 不识别 |
| medium | `qm-scope-isolation` | 未开始 | 缺 scope 化隔离（qm 族缺口）—— 有命令 denylist，但没有「按作用域」的执行隔离面 |
| medium | `reflex-gate-full-green-then-block` | 未开始 | 反射门 8 条机器判据全绿 ⇒ 才把 CI 真判那步从 continue-on-error: true 改成阻断 |
| medium | `release-version-line-divergence` | 未开始 | 发布版本线与 crate 版本字段脱节：CHANGELOG（Desktop V2 线）已到 v0.25.4，而 Cargo.toml 的 workspace version 仍是  |
| medium | `repo-hooks-path-audit` | 未开始 | 共享工作树的隐形总闸：core.hooksPath 指向不存在目录 ⇒ 所有 pre-commit 门静默失效 |
| medium | `restart-evidence-census` | 未开始 | 『重开库当重启证据』的断言普查 —— 剩 2 条疑似 + 3 处零证据 |
| medium | `reusable-probe-scripts` | 未开始 | 把本轮两个可复用手法做成脚本（bench 取 rc 的标准姿势 ＋ 收工自检清单） |
| medium | `roadmap-status-column-stale` | 未开始 | 排期正源的 ⬜ 状态列整体陈旧（A4 裁决列写「本轮完成」但状态列仍是 ⬜、B5 已被 fdd17081 关闭仍 ⬜）⇒ 不能照抄状态列 |
| medium | `security-wiring-gate-preexisting-red` | 未开始 | security-wiring 门既存红（新增 76 条，非本窗引入）—— 归因与处置 |
| medium | `sessions-readme-index-stale` | 未开始 | docs/sessions/README.md 的「全量清单」滞后于磁盘（表头写 256 份，磁盘已 291 份）⇒ 交接卫生门判红 |
| medium | `shared-tree-cargo-fmt-hygiene` | 未开始 | 共享树上 cargo fmt -p <包> 会把整个包格式化 ⇒ 上千个文件变脏且混入他窗 WIP |
| medium | `skill-manifest-missing-71` | 未开始 | 71 个技能全部没有 .ntx-manifest.json（SKILL-SPEC 规则 7 的「薄索引」未落地） |
| medium | `taint-hits-manual-triage` | 未开始 | 污点门 3 条命中的人工处置（降噪后真候选：MDREAM_BIN 选命令 / CLI 输出路径 / 用户输入进 .arg） |
| medium | `task-index-blindspot-unregistered-gates` | 未开始 | 门覆盖元门的盲区：仓内 352 个脚本里只有 59 个登记进索引 ⇒ 未登记的门（如 nt_plugin_register.py）元门根本看不见 |
| medium | `temp-target-recycle-discipline` | 未开始 | 每个验证窗口各建独立 CARGO_TARGET_DIR 且从不回收 —— 临时区已积 5 个 2–9G |
| medium | `test-action-install-url` | 未开始 | 发布通道建立（GitHub releases + 安装脚本）：就绪后恢复 test-action 端到端（现为契约自检；安装步 404 已修） |
| medium | `trade-domain-missing-executors` | 未开始 | 贸易能力 6 条里只有 2 条可执行（3 条仅声明 + 1 条脚手架）⇒ 「上架」不等于「能干活」 2026-10-21 现状（运行期清单 8 条：可执行 7 / 脚手架 1）：  |
| medium | `trade-gateway-allowlist-leads-conversation` | 未开始 | neobot 贸易网关路由白名单收录 /v1/trade/leads/conversation（否则 agent 经 trade_call 打不到端点） |
| medium | `trade-interaction-direction-default-ruling` | 未开始 | G-2 裁决：互动记录 direction 缺省 outbound（客户询盘被记成己方动作）—— 活 API 行为变更，须用户裁定 |
| medium | `trade-lc-guarded-steps-need-a-note` | 未开始 | 信用证流程里带守卫的迁移（备注/角色）不能由信用证自己的端点推进 ⇒ 流程阶段会落后于记录 |
| medium | `trade-platform-clean-checkout-verify` | 未开始 | 平台侧：贸易能力的二进制级真调用已取到（曾记「未取到」）—— 接线状态现在有真跑证据 |
| medium | `trade-product-customer-receivables` | 未开始 | 产品 N7：客户侧预付款与应收台账缺位（节点 27/37/38）—— 目前只有采购侧的钱，客户侧的钱没有落点 |
| medium | `trade-product-extension-as-client` | 未开始 | 产品：外贸回复扩展改造成产品客户端（读询盘 / 出草稿 / 回写）—— 依赖回话步骤落地后再定接口形态 |
| medium | `trade-product-market-manifest-sync` | 未开始 | 贸易产品两条能力只在上架清单的运行期 JSON 里，编译期兜底清单缺 ⇒ 运行期 JSON 缺失或损坏时能力从市场消失 2026-10-21 更新（合规能力接线后）：现在三条能力在 |
| medium | `trade-product-policy-checks` | 未开始 | 产品 N4：政策型校验（利润率下限 / 交期下限 / 评审否决）—— 已做（租户门槛在动作前被读出来并拒绝） |
| medium | `trade-product-sla-and-redaction` | 未开始 | 产品 N2 逐节点时限（SLA）与 N5 字段级保密（成本/供应商按角色脱敏）—— 两条都已做 |
| medium | `trendshift-agentrun-workflow-dsl` | 未开始 | agentrun 的闭集词汇表 + 「图即文档」工作流 DSL 未接（Apache-2.0，可取码） |
| medium | `trendshift-context-event-ledger` | 未开始 | 上下文事件账（compaction/prune/inject/model/mode + turn/step 归因）未建 —— 当前无消费者故 design-only |
| medium | `trendshift-quorumforge-adjudication` | 未开始 | 多 agent 证据裁决层（加权投票/弃权/四档判定）未接；前置问题是 aggregation 零生产调用方 |
| medium | `unified-task-registry` | 未开始 | 统一任务清单（全域交接文档 + 遗留缺陷 + 排期正典 + TODO.yml 台账）—— 生成物 + 门 + 未入账分诊队列 |
| medium | `unified-tasks-triage-backlog` | 未开始 | 统一清单分诊队列 1084 条的主题化裁决（机器只给候选，登记是人的裁决） |
| medium | `wip-claim-timeout` | 未开始 | WIP 认领 + 超时接管 —— 把「不碰他窗在途改动」从永久纪律改成有时限的等待 |
| medium | `wired-criterion-reachability-condition` | 未开始 | 核心建议：接线类判据不能只数调用点 ⇒ 判据要能指出「在什么条件下这条路会被走到」 |
| medium | `zero-consumer-next-batch-scope` | 未开始 | 零消费者余项 1287 条的下一批范围（只做可动项；⛔ 不再批量标注） |
| medium | `zero-consumer-pending-review-232` | 未开始 | 零消费者台账 232 条待复核 + 3 条接线候选的逐条处置 |
| medium | `zero-consumer-wiring-batch1-16` | 未开始 | 零消费首批 16 条待落地：13 条接线候选（记忆 KB 簇）＋ 3 条删除候选 |
| low | `b22-license-ledger-auto` | 未开始 | 许可核验仍是人肉步骤 —— 37 源里 9 种许可边界（含 3 种非 OSI + 1 专有）靠人记 |
| low | `b22-notes-dir-anchor` | 未开始 | 过程底稿目录从 notes/ 改锚到 docs/notes/ 之后，旧路径的清理习惯仍在制造误删风险 |
| low | `ci-fmt-drift-sweep` | 未开始 | 全树 fmt 漂移清理（2098 文件/17334 hunk @1.95.0 钉版口径）—— 红线已改基线棘轮，存量待冻结窗口大扫 |
| low | `domain-readout-single-command` | 未开始 | 全域读数一条命令：已落地脚本，剩「接进 Makefile 与 CI 腿 + 覆盖缺口项」 |
| low | `headroom-shrink-persistence` | 未开始 | 压缩可恢复存储仅进程内（128 条/30min TTL），重启失效；跨重启需求未裁决 |
| low | `hermes-unknown-price-state` | 未开始 | 路由缺 unknown 价态（oh-my-hermes 对账缺口）—— 未知来源的模型价态没有一等表示 |
| low | `layerfs-per-step-checkpoint` | 未开始 | 每步 checkpoint（每次工具调用一个可回退点）—— 本轮判「不追」，只记再开条件 |
| low | `license-exception-stale-record` | 未开始 | 许可例外登记陈旧：.neotrix/LICENSE-EXCEPTIONS.md 里的 ACKNOWLEDG-2 指向已删除的 vendored 树 ⇒ 例外记录本身成了死链 |
| low | `neobot-acp-stub-http-flaky` | 未开始 | nt_acp 的 stub HTTP 用例在满负载并行下偶发红（环境性 flake，须登记或修） |
| low | `neobot-desktop-ci-package` | 未开始 | neobot 桌面壳无 CI 打包流水线（release.yml 只发 Rust 二进制，不含 NeoBot.app） |
| low | `neobot-mcp-multi-image` | 未开始 | neobot MCP 多图只保留第一张：其余落盘但模型看不见 |
| low | `neobot-new-gates-ci-wiring` | 未开始 | 本轮三道新门（夜间状态门 / GenUI 路由门 / 门自证）还没接进 CI |
| low | `neobot-readiness-parity-gate` | 未开始 | 技能/插件加权就绪度分：打分器已入库，缺矩阵本体与「必须项未完成即红」 |
| low | `neobot-shuttle-mcp-optional` | 未开始 | shuttle-mcp 可当被测 stdio MCP server（条件性，不接其部署能力） |
| low | `neocode-config-loader-unify` | 未开始 | neocode 规则配置的装载器有两份（二进制 ＋ agent 路径）—— 路径约定一致、装载逻辑重复 |
| low | `neocode-keymap-remains` | 未开始 | neocode keymap 改键接线余项（改键接线主体已落 99002af67，余项见设计文档） |
| low | `neocode-upstream-dsh-remainder` | 未开始 | neocode 上游余量：dsh-TUI interaction 剩余约 240 行续取（须同会话接到生产可用） |
| low | `neocode-z-props-verdict` | 未开始 | neocode Z-props ×3 待拍板（指令上限 / SSRF / scheduling） |
| low | `performance-bench-name-drift` | 未开始 | performance.yml bench 名单已对齐 5/5（显式 [[bench]]）+ schedule 空 sample_size 恒红已修；余 NTS-D05 CI ba |
| low | `rea-headless-ghidra-adapter` | 未开始 | REA 外部引擎适配：headless Ghidra 适配器（条件启动：REA 需反编译级能力时） |
| low | `suggestion8-structured-rules-extension` | 未开始 | 结构化匹配门的规则扩展（别名 / 跨文件类型）—— 按触发条件，不主动做 |
| low | `trade-lead-nonlayered-capture-inquiry-disposition` | 未开始 | 非分层版 capture_inquiry 仍零生产消费方 —— 处置待裁定（改签名 / 接线 / 退场） |
| low | `trade-product-full-cycle-17-stages` | 未开始 | 产品：全链路 17 阶段落地（先补 10 处 run_phase，再接已有执行器，最后 FT11-13） |
| low | `trade-product-write-endpoints` | 未开始 | 产品的写端点（建合同/推进信用证/收款）刻意未接到 agent 侧 ⇒ 旁路写入会绕过幂等键与审批 |
| low | `trade-reply-language-priority-lock` | 未开始 | I-4 语言优先级锁（设置 > 买家 > 短确认继承 > 写后校验） |
| low | `trade-reply-semantic-self-repair` | 未开始 | I-3 语义级自修通道（带上一轮回答定向重问：非法 JSON / 空结果 / 语言不符） |
| low | `trendshift-axuse-element-ref-diff` | 未开始 | 浏览器元素级 ref 身份 + 差分（axuse）未接 —— 许可为 PolyForm Noncommercial，禁抄码只能 clean-room |

## 3. 排期正典与遗留缺陷入口（未关闭项）

| 层 | id | 标题 | 归属/裁决 | 出处 |
|---|---|---|---|---|
| 缺陷 | `P2-11` | 能力市场无 API/UI；KB namespace/sensitivity → ring_inner 结果层门未接 | P2 | `docs/sessions/OPEN-DEFECTS.md` |
| 缺陷 | `N1` | N1 集成测试被禁用（.disabled） | 排期未列；integration-surface-burndown 不覆盖它（该 | `docs/sessions/OPEN-DEFECTS.md` |
| 排期 | `A1` | A1 CI 幻影门 · A2 未编译代码可见 | 批次 A（零 `.rs`，~2 天）—— ⛔ **2026-10-06 裁决：「 | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 排期 | `A3` | A3 = N-3 test 账本棘轮 | 批次 A（零 `.rs`，~2 天）—— ⛔ **2026-10-06 裁决：「 | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 排期 | `B1` | B1 门可满足性元门 · B2 env 指纹 · B3 证伪门 · B4 maturity 降级 | 批次 B（测量面） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 排期 | `C1` | C1 三态工具策略 · C2 StopReason · C3 策略地板 · C4 DNS · C5 MCP | 批次 C（策略面，⚠️ 并发冲突） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 排期 | `D1` | D1–D5（前四轮） | 批次 D（记忆与检索） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 排期 | `E1` | E1–E4（前四轮） | 批次 E（桌面回路） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 特性 | `N-1` | CI 幻影门拆除 + 引用门 | 批次 A · 让「绿」有意义（零 `.rs`，~2 天） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-2` | 未编译代码检测 | 批次 A · 让「绿」有意义（零 `.rs`，~2 天） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-3` | test 账本棘轮 | 批次 A · 让「绿」有意义（零 `.rs`，~2 天） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-4` | skill policy 接线（第一轮误标为「核心代码」） | 批次 A · 让「绿」有意义（零 `.rs`，~2 天） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-5` | claims 数字追溯 | 批次 A · 让「绿」有意义（零 `.rs`，~2 天） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-6` | docs/package.json 裁决 | 批次 A · 让「绿」有意义（零 `.rs`，~2 天） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-11` | 门记录带 env 指纹 | 批次 B · 测量面（最高长期价值，~1 周） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-12` | 门可满足性元门 | 批次 B · 测量面（最高长期价值，~1 周） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-7` | StopReason 与 TurnStatus 正交 | 批次 C · 策略面（⚠️ 并发阻塞） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-10` | delta-op 记忆更新 | 批次 D · 记忆与检索 | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-9` | 多因子打分缺失塌 1.0 | 批次 D · 记忆与检索 | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 特性 | `N-8` | 缓存键含代码与路径 | 批次 D · 记忆与检索 | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 需裁决 | `decide-roadmap-7` | qybaihe/mu 署名链（Mario Zechner / qybaihe / 上游关系） | 6. ⛔ 需裁决（本轮新增 3 项，累计 9 项） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 需裁决 | `decide-roadmap-8` | Aegis 与 Jesse Vincent 的关系（双署名但零提及） | 6. ⛔ 需裁决（本轮新增 3 项，累计 9 项） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 需裁决 | `decide-roadmap-9` | Aegis 的 22 个 skill 要不要吸收 | 6. ⛔ 需裁决（本轮新增 3 项，累计 9 项） | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` |
| 需裁决 | `decide-feature-1` | 212 条未编译 .rs 的逐条处置 | 第 4 部分 · ⛔ 需裁决（6 项，本清单不给答案） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 需裁决 | `decide-feature-2` | hybrid_retrieval/ 6 文件 | 第 4 部分 · ⛔ 需裁决（6 项，本清单不给答案） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 需裁决 | `decide-feature-3` | nt_meta/eval_engine/ 641 行 | 第 4 部分 · ⛔ 需裁决（6 项，本清单不给答案） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 需裁决 | `decide-feature-4` | docs/ 恢复 vitepress 站 | 第 4 部分 · ⛔ 需裁决（6 项，本清单不给答案） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 需裁决 | `decide-feature-5` | 批次 E 桌面回路落点 | 第 4 部分 · ⛔ 需裁决（6 项，本清单不给答案） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 需裁决 | `decide-feature-6` | N-6b/N-7 何时做 | 第 4 部分 · ⛔ 需裁决（6 项，本清单不给答案） | `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` |
| 审计 | `装饰符号` | [FAIL] 装饰符号：注释里的装饰符号（R-DECOR-1；只看 .rs，字符串字面量不算） | python3 plugins/scripts/ops/nt_decor_noi | `docs/sessions/2026-10/arch-audit.json` |
| 审计 | `CI 腿登记` | [FAIL] CI 腿登记：新门是否真接进 CI（未接 = 绿色无效） | python3 plugins/scripts/ops/nt_ci_wiring | `docs/sessions/2026-10/arch-audit.json` |

## 4. 去重映射（同一件事只算一次）

| 排期项 | 同一件事的特性级 id |
|---|---|
| `roadmap:A3` | `feature:N-3` |

（本次未发现缺陷项映射到排期项）

## 5. 未入账分诊队列（交接件与路线/审计文档散落的候选）

待办类小节共抽出 1357 条候选（交接件 1278 条 ＋ 路线/审计文档 79 条）：已指到台账 id 26 条、与在账条目同题（机器判）146 条、**未入账 1106 条**（其中路线/审计文档来源 60 条）；另有 55 条候选自带「已完成/已闭环」标记 ⇒ 已剔除。

按出处月份分布：

| 月份 | 未入账候选数 |
|---|---:|
| 2025-09 | 6 |
| 2026-09 | 151 |
| 2026-10 | 889 |
| misc | 60 |

最近出处的前 60 条（同题已合并，全量见机读产物 `unified-tasks.yml` 的 `triage_queue`）：

| 出处 | 候选 |
|---|---|
| `docs/sessions/2026-10/handoff-judge-repair-round3-2026-10-22.md` | 反射门 R1 剩 1 条 该文件（docs/architecture/absorption/ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md）是他窗在途（git status = AM）⇒ 本窗不碰 他窗提交后补一张分层表即转绿 |
| `docs/sessions/2026-10/handoff-judge-repair-round3-2026-10-22.md` | 反射门 R6 仍红（干净检出 24 个文件） 全部是他窗在途 WIP（market.rs / dispatch.rs / nt_neocode.rs 等）⇒ 本窗不碰 各窗收尾时跑一次 nt_decor_noise.py --clean --apply 并提交；归因表见 docs/architect |
| `docs/sessions/2026-10/handoff-judge-repair-round3-2026-10-22.md` | plugins/scripts/ops/nt_ci_wiring.py 仍红（反射门那步 continue-on-error） 依赖上面两条 R1+R6 全绿后去掉 continue-on-error ⇒ 该元门转绿 ⇒ 阶段 1 收官 |
| `docs/sessions/2026-10/handoff-judge-repair-round3-2026-10-22.md` | 统一清单分诊队列 1102 条 抽样判读：绝大多数含规范性词（需要/待/缺/应…）⇒ 不是纯噪声，是未裁决的真实候选 按主题分批裁决，每批落台账后队列单调下降 |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md` | 阻塞 归因 下一步 |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md` | 反射门 R1 剩 1 条红点 该文件（docs/architecture/absorption/ABSORPTION-DESKTOP-PET-CROSSPET-2026-10-21.md）是他窗在途（git status = AM）⇒ 本窗不碰 他窗提交后补一张分层表即转绿 |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md` | 反射门 R6 仍红（干净检出 91 个文件带装饰符号） 绝大多数是他窗已清但未提交的工作树改动；另有 3 个是他窗在途文件（market.rs / plugins/scripts/ops/nt_feed_watch.py / plugins/scripts/check-doc-claims.sh）⇒ |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md` | plugins/scripts/ops/nt_ci_wiring.py 仍红（反射门那步 continue-on-error） 依赖上面两条 R1+R6 全绿后去掉 continue-on-error ⇒ 该元门转绿 |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md` | 门登记反向缺口 30 条 CI 在跑但未登记进门登记表 台账 gate-registry-reverse-backlog |
| `docs/sessions/2026-10/handoff-judge-repair-parallel-2026-10-22.md` | 统一清单分诊队列 1084 条、零消费待复核 232 条 体量大、噪声高 按方案 §3 阶段 2，阶段 1 未做完前不开工 |
| `docs/sessions/2026-10/handoff-doc-claims-subject-binding-2026-10-22.md` | 若要扩大门的覆盖面（未做，属另立一单）：门的解析器只能判文件/模块级断言， |
| `docs/sessions/2026-10/handoff-doc-claims-subject-binding-2026-10-22.md` | DOC_CLAIMS_SESSIONS=1 口径下本门仍报 3 处红（docs/sessions//handoff-*.md 的时点记录）， |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | 文件 装饰符号处数 归因 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-core-capability-tree/src/dispatch.rs 34 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-core-capability-tree/src/market.rs 27 他窗在途（git status = MM）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-core-capability-tree/src/nt_verdict.rs 1 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-core-capability-tree/src/planner.rs 4 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-core-capability-tree/src/spine.rs 10 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-core-capability-tree/tests/spine_planner_e2e.rs 5 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | crates/nt-jailbreak-detect/tests/heldout_eval.rs 1 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | plugins/scripts/ops/neobot-check-convo-keys.mjs 39 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | plugins/scripts/ops/neobot-check-emergence.mjs 189 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | plugins/scripts/ops/neobot-ui-smoke.mjs 277 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/architecture/misc/audit/R6-BLOCKERS-2026-10-22.md` | plugins/scripts/ops/nt_feed_watch.py 6 他窗在途（git status = M）⇒ 本窗不碰 |
| `docs/sessions/2026-10/handoff-trendshift-composition-2026-10-21.md` | Fleet UI / Context Browser：design-only（同上）。 |
| `docs/sessions/2026-10/handoff-trendshift-composition-2026-10-21.md` | feature 门 check-feature-gates.sh --quick：本窗未跑（时间 + 他窗并发）， |
| `docs/sessions/2026-10/handoff-trendshift-composition-2026-10-21.md` | census 许可字段：repos.csv 新增 379 行的 stars/language 为空（与既有 79% 存量同况）； |
| `docs/sessions/2026-10/handoff-trendshift-composition-2026-10-21.md` | 命名基线下调：实测 1528 < baseline 1530，可在干净检出上收紧 |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | I-1 / I-2：几何证据链、离线许可 —— 有触发条件再做。 |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | crates/nt-core-capability-tree/src/nt_synth.rs:1356 的 occurs_in(name, &law.result) 缺 & |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 阻塞 2（HEAD 级，2026-10-21 16:45 实测）：HEAD 本身编译不过 —— |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 绕过方式 2（本轮采用的取证路径）：一次性干净检出 |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 命名门判红根因（非本会话）：check-naming.sh 报 1531 > baseline 1530， |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 新增教训（2026-10-21 17:10 实测，「导出 ≠ 调用」第二次中招）：本窗原在 |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 新增教训（2026-10-21 17:00 实测，属「绿 ≠ 有效」家族）：离仓 harness 7/7 绿却漏掉了 |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 阻塞 4（OOM，2026-10-21 19:32 实测）：仓内测试二进制编译被 SIGKILL（signal: 9）—— |
| `docs/sessions/2026-10/handoff-trade-reply-absorb-2026-10-21.md` | 书面纠正（2026-10-21 19:58→20:0x，本窗自己犯的错，不推给他窗/环境）： |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-21.md` | # 事项 台账 id 本轮进展 |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-21.md` | 2 P4/P8 的第二层接线 （未登记，见下注） 解释目前只在 explain_action() 里可用，self_report 还没挂解释；人格层目前只进 reason 与有界置信度，不参与优先级裁决（保守取舍，要不要更强由用户/ADR 定） |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-21.md` | 3 索引新鲜度门接运行时 （别窗在途，不重复登记） 已核实别窗正在 nt_ingest_loop.py 里做（四态 ＋ 独立失败类 ＋ 冷却抑制 ＋ 复用既有入口）⇒ 本窗不重复实现 |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-21.md` | 4 derived 仍为 0 （既有 ADR 已裁决，不重复登记） 裁决四 ＋ §4.8 ＋ K-G hybrid 记录已写明「不靠收窄契约造 derived」⇒ 再开条件＝格端口与 recipe provides 逐字相同 |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-21.md` | 5 core.hooksPath 指向已不存在的临时目录 （已有条目，不重复登记） 提交时门根本没跑 ⇒ 本窗改手工跑门并把结果写进交接件；共享工作树上恢复它会立刻挡住别窗提交 ⇒ 未擅自改全局配置 |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | 提交文档的追加部分：docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | HEAD 既有缺陷（一行修法，主代理裁决）： |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | HEAD 既有缺陷（测试前提写错）： |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | 门未接 CI：nt_index_freshness_gate.py 目前只能手跑；建议接周期巡检 |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | BM25 后端仍每次现算分词（见文档 §9.1）：修它要改 consciousness.rs |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | 无阻塞（本窗口的产出已提交、已测）。 |
| `docs/sessions/2026-10/handoff-p7-recall-index-2026-10-21.md` | ⚠️ 但共享工作树当前编译不过：l0_substrate/nt_core_layer.rs（他窗未跟踪的新文件） |
| `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md` | 序 事项 状态 谁来做 / 卡在什么 |
| `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md` | 2 CI 接线（三道新门） 片段已写好（§10.11） ci.yml 他窗在途 ⇒ 等其持有者；⛔ 状态门在 CI 上必须「读不到就跳过」 |
| `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md` | 3 技能自带工具的授权口径 未动 唯一没动的 neobot 能力缺口：技能只能给指令，不能扩能力面；需在插件 manifest（默认 deny）上开通道 |
| `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md` | 4 就绪度矩阵本体 打分器已入库 需逐行 grounding 的矩阵 CSV ＋ 「must 未完成即红」口径；落点等他窗收口 nt_capability_canary / nt-core-capability-tree |
| `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md` | 5 工具隔离的沙箱级缺口 词法门已上 词法边界已逐条明写（引号段 / 命令替换 / 变量展开 / 选项值 / file:// / ;）；要真隔离得上容器/沙箱；另需定 ~ 的口径（与运行期洗白后的 HOME 不一致） |
| `docs/sessions/2026-10/handoff-neobot-g1g2-absorb-2026-10-21.md` | 8 审批面两套并存 未动 ledger findings vs review_queue 面板的语义分裂；属他窗在途的审批线，勿并行改 |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | 提交（由主代理统一做）：git add plugins/scripts/ops/nt_ingest_loop.py |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | TODO.yml 退场：条目 nt-ingest-scheduler（:619-628）证据已被本窗实测取代 |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | 索引补行：docs/architecture/misc/misc/README.md 加一行指向本文档 |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | （可选）统一幂等口径：现各段仍用各自口径（feed: guid/link/title；digest: size+mtime_ns； |
| `docs/sessions/2026-10/handoff-ingest-scheduler-2026-10-21.md` | 无阻塞（本窗交付完整、可独立提交）。 |
| … | 其余 1046 条见机读产物 |

## 6. 源健康（文件在否）

| 源 | 在 | 字节 |
|---|---|---:|
| `TODO.yml` | 是 | 273781 |
| `docs/sessions/OPEN-DEFECTS.md` | 是 | 28152 |
| `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` | 是 | 28322 |
| `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` | 是 | 26206 |
| `docs/architecture/misc/roadmap/*.md` | 是 | 9 |
| `docs/architecture/misc/audit/*.md` | 是 | 15 |
