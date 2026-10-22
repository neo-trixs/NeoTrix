# 完整后续任务清单（台账 + 方案阶段 + 跨文档候选）（2026-10-22）

> **本文件是生成物**（`plugins/scripts/ops/nt_followup_inventory.py`），不要手改；
> 改判据改生成器再重跑；`--check` 是门（产物与源不一致 ⇒ rc=1）。
> **唯一任务数据源仍是 `TODO.yml`**（本清单是视图，不新增任务）。

## 0. 总量

| 口径 | 数量 |
|---|---:|
| 台账在账 | 163 |
| 其中带阻塞标注 | 47 |
| 跨来源候选：分诊队列候选 | 1106 |
| 跨来源候选：零消费者待复核 | 208 |
| 跨来源候选：零消费者接线候选 | 16 |
| 跨来源候选：零消费者删除候选 | 3 |

## 1. 按工作流（**这是排期单位**）

| 工作流 | 条数 | 阶段分布 |
|---|---:|---|
| W1-裁判与门 | 33 | 阶段 1-修裁判 29、阶段 2-修机制 4 |
| W8-其它 | 33 | 阶段 2-修机制 26、阶段 3-清存量 7 |
| W2-死面与配置面 | 24 | 阶段 1-修裁判 2、阶段 2-修机制 22 |
| W3-产品差距 | 21 | 阶段 2-修机制 17、阶段 3-清存量 4 |
| W6-平台与工程基建 | 20 | 阶段 2-修机制 18、阶段 3-清存量 2 |
| W4-贸易域 | 20 | 阶段 2-修机制 15、阶段 3-清存量 5 |
| W5-能力与晶体 | 9 | 阶段 2-修机制 9 |
| W7-文档与治理 | 3 | 阶段 2-修机制 3 |

## 2. 按阶段（**这是执行顺序**）

| 阶段 | 条数 | 说明 |
|---|---:|---|
| 阶段 1-修裁判 | 31 | 先让裁判会失败（补判据、接线、自证、变异） |
| 阶段 2-修机制 | 114 | 机制侧：死面/配置面/接线/文档口径（不能跳阶段） |
| 阶段 3-清存量 | 18 | 机械清理与收口（量大，按棘轮逐批） |

## 3. 逐条总账

### W1-裁判与门（33 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | medium | `cargo-audit-findings-triage` | 依赖审计（cargo-deny）——六轮修复完成（63→39 块）；余量全上游卡死（agent-sandbox / zip-anydoc / zim / tun-rs / ttf-parser），仅监控 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 1-修裁判 | medium | `ci-clippy-1.99-lint-drift` | CI clippy 工具链漂移（已裁：钉 1.94.0 + 2 条残余 scoped allow；1.99 升级演练 140 条待做） | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | high | `windows-leg-compile-2of2` | windows 腿编译验收（2/2）：源码面已收口（proxy_control 0620ab115 + bins 静态净），余 CI windows job 复验 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | medium | `arch-gates-windows-vacuous-pass` | architecture_constraints 测试在 windows 真空通过（find 解析为 System32 find.exe → 文件列表空 → 结构上不可能判红）；本窗已修（纯 Rust 遍历 + 空列表守 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | low | `ci-fmt-drift-sweep` | 全树 fmt 漂移清理（2098 文件/17334 hunk @1.95.0 钉版口径）—— 红线已改基线棘轮，存量待冻结窗口大扫 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | high | `windows-ledger-42-closure` | windows ledger 42 条修复收口（c1ad8bac5；run-71 验收 + hook×8/tui×7 他窗遗留 15 条） | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `orphan-dir-gate-path-attr-blindspot` | check-orphan-dirs.sh 不识别 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 2-修机制 | medium | `main-worktree-shared-wip-attribution` | 主工作树 59 处未提交改动与 TODO.yml 22 条属他窗（trade/headroom 窗）WIP —— 须由属主窗口自行提交 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 1-修裁判 | medium | `judge-three-layer-vocabulary-conflict` | 「修裁判」P0-4 —— 三套层词汇融合为一套（裁决：不做拍平，做「一套规范 + 显式轴分离 + 一道门」） | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | low | `neobot-desktop-ci-package` | neobot 桌面壳**无 CI 打包流水线**（release.yml 只发 Rust 二进制，不含 NeoBot.app） | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `neobot-approval-two-surfaces` | neobot 审批面**两套并存**（ledger findings vs `review_queue` 选择题面板）⇒ 语义分裂（桌面走前者、CLI 走后者） | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | medium | `reusable-probe-scripts` | 把本轮两个可复用手法做成脚本（bench 取 rc 的标准姿势 ＋ 收工自检清单） | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | high | `ci-clippy-leg-not-gating` | CI clippy 覆盖：15/16 crate 已入两条腿（含工具链钉回仓库钉版）⇒ 余 1 个 crate 待净身入腿 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | medium | `trendshift-context-event-ledger` | 上下文事件账（compaction/prune/inject/model/mode + turn/step 归因）未建 —— 当前无消费者故 design-only | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | low | `b22-license-ledger-auto` | 许可核验仍是人肉步骤 —— 37 源里 9 种许可边界（含 3 种非 OSI + 1 专有）靠人记 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | medium | `trade-product-market-manifest-sync` | 贸易产品两条能力只在上架清单的运行期 JSON 里，编译期兜底清单缺 ⇒ 运行期 JSON 缺失或损坏时能力从市场消失 **2026-10-21 更新（合规能力接线后）**：现在**三条**能力在运行期清单里是 `exe | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | high | `gate-ci-wiring-new-gates` | 四道新门接 CI：一半已接（readout / test-registration），另一半有明确不接理由与复审条件 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `capability-tree-clippy-debt` | nt-core-capability-tree 的 --all-targets 余 35 条 clippy 存量（18 条在他窗在途文件 ＋ 17 条在干净文件可清）⇒ 该 crate 暂不能进 --all-target | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | high | `gate-noeffect-coverage` | 门「判据未生效 ⇒ 必须非 0」的覆盖审计 —— 自证/探针证明不了的那一象限 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | low | `neobot-new-gates-ci-wiring` | 本轮三道新门（夜间状态门 / GenUI 路由门 / 门自证）**还没接进 CI** | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 2-修机制 | medium | `repo-hooks-path-audit` | 共享工作树的**隐形总闸**：`core.hooksPath` 指向不存在目录 ⇒ 所有 pre-commit 门静默失效 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 1-修裁判 | medium | `fmt-gate-missing` | 仓在 HEAD 不是 rustfmt 干净（各文件 5–65 处差异）且没有 fmt 门 ⇒ 格式债无人管 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `security-wiring-gate-preexisting-red` | security-wiring 门**既存红**（新增 76 条，非本窗引入）—— 归因与处置 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | medium | `decor-noise-r6-stock-debt` | R6「标记用文字」的存量装饰符号债 —— 干净检出 116 个文件带装饰符号（棘轮新增 0）⇒ 收口条件与分批口径 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `reflex-gate-full-green-then-block` | 反射门 8 条机器判据全绿 ⇒ 才把 CI 真判那步从 continue-on-error: true 改成阻断 | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `gate-data-sameness-selfcheck` | 核心建议：门要判的那份数据，必须与真正被读的那份同源 ⇒ 审计现有关于共享 index / 工作树的门 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `unified-task-registry` | 统一任务清单（全域交接文档 + 遗留缺陷 + 排期正典 + TODO.yml 台账）—— 生成物 + 门 + 未入账分诊队列 | 需裁决 | 先解阻塞（需裁决）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | medium | `ci-wire-3-uncovered-gates` | 四道门既没接 CI 也没登记豁免（门覆盖元门 P1 判红）：genui-routing-check / harness-scan / nightly-status-gate / nt_plugin_register.py | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 2-修机制 | high | `neocode-permission-mode-unreachable` | neocode 的 permission_mode 没有任何生产写点 ⇒ 模式永远 auto，shell 实际无审批 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 1-修裁判 | high | `judge-registry-ci-two-way-ledger` | 门登记 ⇄ CI 双向对账缺失：31 条登记门真没人跑、52 个 CI 脚本未登记、196 个脚本既无腿也无豁免 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | medium | `judge-generator-pointer-selfcheck` | 生成器写出前必须自检指针存活（fail-closed）：重建即产出死链 | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 1-修裁判 | high | `judge-reflex-r1-r5-r6-close` | 反射门 R1/R5/R6 收口（PASS 5 / FAIL 3）⇒ 才能去掉 CI 的 continue-on-error | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |
| 阶段 1-修裁判 | high | `gate-strict-red-set-2026-10-22` | 10 道登记门在 --strict 下是红的：接进 CI 就会常红，缺口需逐条修 | 需裁决 | 先解阻塞（需裁决）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |

### W8-其它（33 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 3-清存量 | low | `rea-headless-ghidra-adapter` | REA 外部引擎适配：headless Ghidra 适配器（条件启动：REA 需反编译级能力时） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | medium | `install-dialog-null-panel-crash` | 桌面「安装插件」对话框可带走 app —— 原生 NSOpenPanel 返回 NULL ⇒ 依赖 unwrap panic（选项 a 已实施=面板内路径输入；余真机探针复跑） | 待裁决 | 先解阻塞（待裁决）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `exp-distill-cjk-verify` | 50304f276 的 exp_distill CJK 二元字修复未经真二进制验证（本窗吸收用旧 bin ⇒ 蒸馏 0 组） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `isolated-verify-postrun-guard` | 隔离验证器缺两道闸 —— 跑完命令后不核对树（⇒ 判定可能来自「目标没编」）＋ 不记录「哪些目标真被编了」 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `trendshift-agentrun-workflow-dsl` | agentrun 的闭集词汇表 + 「图即文档」工作流 DSL 未接（Apache-2.0，可取码） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trendshift-quorumforge-adjudication` | 多 agent 证据裁决层（加权投票/弃权/四档判定）未接；前置问题是 aggregation 零生产调用方 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `trendshift-axuse-element-ref-diff` | 浏览器元素级 ref 身份 + 差分（axuse）未接 —— 许可为 PolyForm Noncommercial，禁抄码只能 clean-room | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | high | `thin-orchestrator-phase-template` | 编排器薄化 —— 缺确定性阶段模板（FB Thin Orchestrator 对账的实缺口） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `nt-locate-ast-layer` | nt_locate 缺 AST 定位层（tree-sitter 吸收待做）—— 旧文档的 L4/--no-ast 说法已订正为「待做」 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `qm-scope-isolation` | 缺 scope 化隔离（qm 族缺口）—— 有命令 denylist，但没有「按作用域」的执行隔离面 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `hermes-unknown-price-state` | 路由缺 `unknown` 价态（oh-my-hermes 对账缺口）—— 未知来源的模型价态没有一等表示 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | medium | `b22-recover-batch21-deepread-artifacts` | batch-21 两份深读底稿原文被误删（引文级证据丢失）—— 需重跑 QuorumForge/axuse/agentrun 与 DeepInfer/invisible_selenium/REA-Prompts 深读 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `b22-notes-dir-anchor` | 过程底稿目录从 notes/ 改锚到 docs/notes/ 之后，旧路径的清理习惯仍在制造误删风险 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | high | `kb-backup-retention-by-bytes` | KB 备份按「份数」保留（keep_n=10）⇒ 库越大越致命：6.8G × 10 = 68G 备份 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `temp-target-recycle-discipline` | 每个验证窗口各建独立 CARGO_TARGET_DIR 且从不回收 —— 临时区已积 5 个 2–9G | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `edgar-kb-ingest-wiring` | EDGAR 的 XBRL 事实抓取与 KB 入库路径已实现但零消费者（待接线） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `nt-web-redirect-not-rechecked` | 抓取链不逐跳复核重定向 ⇒ 私网可达性可绕（red-bean-qing-tuan 的每跳复核缺口） | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `evo04-browser-target-id-wiring` | 浏览器「目标寻址」只到数据契约 —— 快照表/单RTT操作包零生产消费者，且 resolve() 没映回 selector | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `domain-prefix-adjudication` | 节点 id 前缀与 domain 字段不同源 47 处 —— 裁决「以哪边为准」（门只防增长，不判对错） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `commit-safe-wrapper` | 安全提交包装 nt_commit_safe.sh —— 治共享 index 的双向污染（夹带 + 旧副本回滚） | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `wip-claim-timeout` | WIP 认领 + 超时接管 —— 把「不碰他窗在途改动」从永久纪律改成有时限的等待 | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `core-all-targets-debt` | neotrix（core）的 --all-targets 存量已见 3 条、全量条数未测完 ⇒ 该 crate 暂保持 --lib 腿 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `entry-crate-path-prefix-confusion` | entry/ 属二进制 crate ⇒ 引用 lib 层路径必须写 neotrix::（social.rs:16-17 已有明文规则）⇒ wiki.rs 违反致编译红 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `multi-agent-coordinator-name-collision` | 两个同名 MultiAgentCoordinator（计划编排面 / 智能体分派面）⇒ 消歧（改名或命名空间） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `taint-hits-manual-triage` | 污点门 3 条命中的**人工处置**（降噪后真候选：MDREAM_BIN 选命令 / CLI 输出路径 / 用户输入进 .arg） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `suggestion8-structured-rules-extension` | 结构化匹配门的**规则扩展**（别名 / 跨文件类型）—— 按触发条件，不主动做 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | medium | `layerfs-clean-end-refuse-uncommitted` | 「收工拒绝未提交」机制 —— 交接完成前若本窗声明路径仍有未提交改动 ⇒ 不得标完成 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 3-清存量 | low | `layerfs-per-step-checkpoint` | 每步 checkpoint（每次工具调用一个可回退点）—— 本轮判「不追」，只记再开条件 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | medium | `restart-evidence-census` | 『重开库当重启证据』的断言普查 —— 剩 2 条疑似 + 3 处零证据 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `disk-usage-semantic-adoption` | 磁盘计量口径：落盘占用（`calculate_disk_usage`）要不要接管 `size_bytes`？—— 语义裁决，非纯重构 | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `task-index-blindspot-unregistered-gates` | 门覆盖元门的盲区：仓内 352 个脚本里只有 59 个登记进索引 ⇒ 未登记的门（如 nt_plugin_register.py）元门根本看不见 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `domain-readout-single-command` | 全域读数一条命令：已落地脚本，剩「接进 Makefile 与 CI 腿 + 覆盖缺口项」 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | medium | `harness-always-on-cap-exceeded` | harness 的 always-on 内容 15271 字符 > 帽 14000 ⇒ 门当前红，已豁免但缺口在 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |

### W2-死面与配置面（24 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | high | `security-wiring-zero-consumer-triage` | security-wiring zero-consumer triage——首轮 243 条完成；余量 235 条按 zone 处决（nt_shield 18 高优先） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 1-修裁判 | high | `dead-test-and-false-green-detectors` | 把「死用例」与「假绿」从个人纪律做成机器可查的门（死用例静态检出 + 端到端判据必须走生产接线点） | - | 补判据/接线/自证 ⇒ 修完把门接进 CI 并登记 |
| 阶段 2-修机制 | medium | `neocode-doc-stale-round2` | neocode 第二轮陈旧陈述订正（4 条新发现 ＋ 基准文档过期行） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `unwired-spec-annotation-must-attach-to-item` | 零读点批注插错位置曾把 HEAD 打成红的 —— 批注缺机器标记 ＋ 无「悬空 doc 注释」扫描门 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | high | `neocode-deny-source-merge` | neocode 两套 deny 源未合并 —— config rules 的 deny 未进暴露面（工具描述仍可能给模型） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neocode-doctor-verify-spec` | neocode 规格缺口：bundled /doctor 四区 与 /verify＋/run 食谱闭环（先出规格，勿自造） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `multi-agent-zero-consumer-cleanup` | multi_agent 五个子模块跨文件消费者为 0 —— 「已建成未接线」的多 agent 能力面 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-domain-missing-executors` | 贸易能力 6 条里只有 2 条可执行（3 条仅声明 + 1 条脚手架）⇒ 「上架」不等于「能干活」 **2026-10-21 现状（运行期清单 8 条：可执行 7 / 脚手架 1）**： - `trade_product | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | high | `zero-consumer-backlog-1348` | 零消费者欠债 1336 条（真死）—— 首批已处置 12 条，余项待逐条开码 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `skill-manifest-missing-71` | 71 个技能全部没有 `.ntx-manifest.json`（SKILL-SPEC 规则 7 的「薄索引」未落地） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `mcp-snapshot-regenerate-after-game-tools` | MCP 发布面加了 game_generate / game_play 后，冻结面快照 config/mcp-tools-snapshot.json 尚未由 live 二进制重生（两处快照比对测试当前是红的） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `experience-hub-zero-consumer` | 记忆索引（hub）零消费者 ⇒ 「会话开始注入索引」未接线，且记忆有用性未计量（MemCurrent 缺口） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | low | `neocode-config-loader-unify` | neocode 规则配置的装载器有两份（二进制 ＋ agent 路径）—— 路径约定一致、装载逻辑重复 | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `zero-consumer-next-batch-scope` | 零消费者余项 1287 条的**下一批范围**（只做可动项；⛔ 不再批量标注） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `shared-index-stale-market-entry` | 共享 index 里 `nt-core-capability-tree/src/market.rs` 是旧版本 —— 不带 `--only` 的提交会回退 `ec19be9f0` 并让测试重新变红 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `sessions-readme-index-stale` | docs/sessions/README.md 的「全量清单」滞后于磁盘（表头写 256 份，磁盘已 291 份）⇒ 交接卫生门判红 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | low | `license-exception-stale-record` | 许可例外登记陈旧：.neotrix/LICENSE-EXCEPTIONS.md 里的 ACKNOWLEDG-2 指向已删除的 vendored 树 ⇒ 例外记录本身成了死链 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `roadmap-status-column-stale` | 排期正源的 ⬜ 状态列整体陈旧（A4 裁决列写「本轮完成」但状态列仍是 ⬜、B5 已被 fdd17081 关闭仍 ⬜）⇒ 不能照抄状态列 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neocode-acp-editor-unwired` | neocode 的 ACP 服务零消费：AcpServer::run_stdio 没有任何生产入口 | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `neocode-auto-compact-config-dead` | neocode 的 auto_compact 配置零读点，交互面也没有 /compact | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neobot-mcp-cancel-unwired` | neobot 停止信号到不了 MCP 调用：单次最长 20s 无法中断 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `zero-consumer-pending-review-232` | 零消费者台账 232 条待复核 + 3 条接线候选的逐条处置 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `zero-consumer-wiring-batch1-16` | 零消费首批 16 条待落地：13 条接线候选（记忆 KB 簇）＋ 3 条删除候选 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 1-修裁判 | medium | `fake-signal-r4-guard-awareness` | check-fake-signal 的 R4 判据对「字面量赋值」格式敏感（同行不报、三行报）—— 需裁决口径 | 需裁决 | 先解阻塞（需裁决）⇒ 阻塞解后按「阶段 1-修裁判」的动作做 |

### W3-产品差距（21 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | medium | `neobot-changes-panel-ui` | neobot 桌面端「本轮文件」页 —— 列出本轮文件改动并渲染 diff（content_omitted 的第一个真实读点） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neobot-desktop-realwindow-e2e` | neobot 桌面真窗 e2e —— 已真跑并覆盖 9 环，**仍缺 4 项新功能**（重生成 / 编辑用户消息 / 分页 / 压缩摘要可见） | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `neobot-realwindow-nightly-window` | neobot 真窗 e2e：**失败静默已修（退出码）**，门已存在；剩一次真跑与 CI 接线 | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | high | `neobot-tool-exec-isolation` | neobot 工具执行隔离：**文件面 + 命令面都上了路径牢笼**（词法），实测漏判/误判清单已列，剩沙箱级缺口 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neobot-nightly-launchd-schedule` | neobot 夜间真窗 e2e 的调度：**真机装/卸已验通 ＋ 真跑在飞**，剩「跑出 report.md」与常驻化 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `neobot-skill-bundled-tools` | 技能**自带工具**没有授权口径（技能只能给指令，不能扩能力面） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `neobot-readiness-parity-gate` | 技能/插件加权就绪度分：**打分器已入库**，缺矩阵本体与「必须项未完成即红」 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | low | `neobot-shuttle-mcp-optional` | shuttle-mcp 可当**被测 stdio MCP server**（条件性，不接其部署能力） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `neocode-keymap-remains` | neocode keymap 改键接线余项（改键接线主体已落 99002af67，余项见设计文档） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 3-清存量 | low | `neocode-upstream-dsh-remainder` | neocode 上游余量：dsh-TUI interaction 剩余约 240 行续取（须同会话接到生产可用） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 3-清存量 | low | `neocode-z-props-verdict` | neocode Z-props ×3 待拍板（指令上限 / SSRF / scheduling） | 需用户 | 先解阻塞（需用户）⇒ 阻塞解后按「阶段 3-清存量」的动作做 |
| 阶段 2-修机制 | medium | `neocode-readout-ratchet` | neocode 成熟度读数（文件/行/测试数）手工维护 ⇒ 已漂移；改为门重算比对 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neocode-provider-ssrf-guard` | neocode provider base_url 的 SSRF 最小闭环（出网白名单校验）—— 现在做最便宜，开放自定义地址后就变贵 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `neobot-all-targets-debt` | neotrix-neobot 的 --all-targets 存量余 15 条（14 条在他窗在途文件 ＋ 1 条待随他窗提交落地）⇒ 该 crate 暂不能进 --all-targets 硬腿 | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | low | `neobot-acp-stub-http-flaky` | `nt_acp` 的 stub HTTP 用例在满负载并行下偶发红（环境性 flake，须登记或修） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neocode-tool-arms-consistency-gate` | neocode 暴露面工具表与 execute_tool 的臂表**无门钉住** —— 现在逐项一致（8 == 8），但改了任一边不会红 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-gateway-allowlist-leads-conversation` | neobot 贸易网关路由白名单收录 /v1/trade/leads/conversation（否则 agent 经 trade_call 打不到端点） | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `neocode-hooks-trigger-density` | neocode hooks 只接了 6/33 个事件（其余 27 个配了也不触发） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neobot-http-retry-backoff` | neobot HTTP 单跳无重试：429/5xx 直接变成用户可见失败 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | low | `neobot-mcp-multi-image` | neobot MCP 多图只保留第一张：其余落盘但模型看不见 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `neobot-ui-contract-outputs` | desktop-ui/ui-contract.json 有 9 个命令的输出形状仍是 null | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |

### W6-平台与工程基建（20 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | medium | `test-action-install-url` | 发布通道建立（GitHub releases + 安装脚本）：就绪后恢复 test-action 端到端（现为契约自检；安装步 404 已修） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `integration-surface-burndown` | integration 红面收敛（enum2 全量枚举 16 bin / 32 测试；T2 聚合修复后全域首次可见） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `performance-bench-name-drift` | performance.yml bench 名单已对齐 5/5（显式 [[bench]]）+ schedule 空 sample_size 恒红已修；余 NTS-D05 CI bake（gh-pages 数据面 + 1  | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 3-清存量」的动作做 |
| 阶段 2-修机制 | high | `headroom-feature-gates-verify` | Headroom 压缩落地的 feature 门未跑完（本窗卡 desktop 后主动中止）；需复跑 7 个非默认 feature | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `headroom-agent-egress-accounting` | 对话主路径压缩生效但出口账缺失 —— ShrinkProvider 未持有 CallEvent observer，JSONL shrink_* 仅覆盖 GatewayV2 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `headroom-real-traffic-validation` | Headroom 压缩缺真实出口流量验证 —— 节省率与 retrieve 需求均未测 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `headroom-shrink-retrieve-wiring` | 压缩存储 retrieve/stored_entries 无生产调用方 —— marker 只带 id，模型无法自动取回 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `headroom-shrink-persistence` | 压缩可恢复存储仅进程内（128 条/30min TTL），重启失效；跨重启需求未裁决 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | high | `github-docs-only-guard` | GitHub 仓库已重建为 docs-only —— 需防并发窗口把含源码的分支推回 | 需用户 | 先解阻塞（需用户）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `github-push-ban-policy` | 「禁止推送源码到 GitHub」已写入 AGENTS.md Always-On Core Rules —— 扩面与复核待做 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `local-run77-commits-merge` | 本地 10 条提交（run-77 修复 + §9.27 交接 + TODO 14→13）只在 /tmp/nt_fix75 与 backup 分支 —— 须合并进主工作树 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `bench-bin-rusqlite-type-mismatch` | bin neotrix-shanhai-link 编译不过 —— rusqlite 类型不匹配（expected rusqlite::Connection, found Connection） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `shared-tree-cargo-fmt-hygiene` | 共享树上 `cargo fmt -p <包>` 会把**整个包**格式化 ⇒ 上千个文件变脏且混入他窗 WIP | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `secret-vault-key-not-agent-visible` | 密钥金库的「agent 永远看不到明文」这一层没有 —— read_key 把明文交回调用方 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `rg-silent-failure-guard` | rg 在重 I/O 下静默返回 0 ⇒ 否定断言必须带对照探针（已有 rg_reliable.py，未接进门） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `tool-message-protocol-order-other-sites` | Message::tool 参数序（协议序）仍有反序点 —— 内容进 tool_call_id 字段、id 进 content | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | high | `full-lib-green-evidence` | 全量 lib 测试的**绿证据**（本机三次被环境挡：链接 SIGKILL ×1 + 会话重启 ×2） | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `wired-criterion-reachability-condition` | 核心建议：接线类判据不能只数调用点 ⇒ 判据要能指出「在什么条件下这条路会被走到」 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `integration-test-reenable-nt-meta` | 集成测试仍被禁用：neotrix-core/tests/nt_meta_integration.rs.disabled（5 处 E0432 import + 3 条前置）⇒ 当前无人跟踪 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `unified-tasks-triage-backlog` | 统一清单分诊队列 1084 条的主题化裁决（机器只给候选，登记是人的裁决） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |

### W4-贸易域（20 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | high | `trade-ecommerce-benchmark-core-defects` | 外贸电商系统对标与缺陷修复核心建议已落文档（D1–D8）；P0 前置=金额整数化/汇率快照/收货原子性/幂等 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `trade-web-launch-blockers` | 外贸 Web 上线前 3 个 P0 阻断（贸易面未鉴权/生产库内存态/无限流）+ 业务链 E2E 与探活缺失 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `trade-d1-minor-columns` | 贸易 D1 金额整数化落库 —— 双写过渡（REAL 列旁加 *_minor INTEGER），⛔ 阻塞于 nt_trade_store.rs 他窗 WIP | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | high | `trade-d2-fx-snapshot-columns` | 贸易 D2 汇率快照落库 —— PO/报价/付款三表各加快照列，结算与退款引用快照而非现查 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `trade-idempotency-same-transaction` | 贸易 D4 幂等 —— 悬空 PENDING 键永久 409（可用性缺口）；裁决选 B（过期回收）先做、A 第二阶段、C 不做 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `trade-product-write-endpoints` | 产品的写端点（建合同/推进信用证/收款）刻意未接到 agent 侧 ⇒ 旁路写入会绕过幂等键与审批 | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | medium | `trade-lc-guarded-steps-need-a-note` | 信用证流程里**带守卫的迁移**（备注/角色）不能由信用证自己的端点推进 ⇒ 流程阶段会落后于记录 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `trade-lead-role-layer-e2e-http` | 对话询盘端点的**端到端 HTTP 用例**（起真服打一次 POST /v1/trade/leads/conversation） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-interaction-direction-default-ruling` | G-2 裁决：互动记录 direction 缺省 outbound（客户询盘被记成己方动作）—— 活 API 行为变更，须用户裁定 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `trade-lead-nonlayered-capture-inquiry-disposition` | 非分层版 capture_inquiry 仍零生产消费方 —— 处置待裁定（改签名 / 接线 / 退场） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 3-清存量 | low | `trade-reply-semantic-self-repair` | I-3 语义级自修通道（带上一轮回答定向重问：非法 JSON / 空结果 / 语言不符） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 3-清存量 | low | `trade-reply-language-priority-lock` | I-4 语言优先级锁（设置 > 买家 > 短确认继承 > 写后校验） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | high | `trade-product-object-drafts` | 产品 N3：对象动作产出草稿（询价给采购 / 催尾款 / 生产同步）—— **已接上**（一条通用路径，不是三份） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-product-policy-checks` | 产品 N4：政策型校验（利润率下限 / 交期下限 / 评审否决）—— **已做**（租户门槛在动作前被读出来并拒绝） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-product-sla-and-redaction` | 产品 N2 逐节点时限（SLA）与 N5 字段级保密（成本/供应商按角色脱敏）—— **两条都已做** | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-product-customer-receivables` | 产品 N7：客户侧预付款与应收台账缺位（节点 27/37/38）—— 目前只有采购侧的钱，客户侧的钱没有落点 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `trade-product-extension-as-client` | 产品：外贸回复扩展改造成产品客户端（读询盘 / 出草稿 / 回写）—— 依赖回话步骤落地后再定接口形态 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 3-清存量 | low | `trade-product-full-cycle-17-stages` | 产品：全链路 17 阶段落地（先补 10 处 run_phase，再接已有执行器，最后 FT11-13） | - | 批量清理/收口 ⇒ 逐条改并让棘轮数字下降 |
| 阶段 2-修机制 | high | `trade-product-g0-decisions` | 产品 G0 决策 Q1–Q7 需用户拍板（试点客户 / 目标市场 / 定价 / 数据驻留 / 密钥托管 / 首发范围 / 内嵌域处置） | 需用户 | 先解阻塞（需用户）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `trade-platform-clean-checkout-verify` | 平台侧：贸易能力的二进制级真调用已取到（曾记「未取到」）—— 接线状态现在有真跑证据 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |

### W5-能力与晶体（9 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | medium | `absorb-window-lessons-into-kb` | 把 2026-10-20 两轮并行窗口的 15 条缺陷/教训入 KB（experience 命名空间，cycle 连续） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `game-generator-web-artifact` | 游戏生成器的 Web 运行时缺产物出口（TargetRuntime::Web 只改计划书与能力束，不产出可玩网页） | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `game-generator-archetype-coverage` | 游戏生成器只覆盖 3 个内核（Placement / SlideMerge / Draft），上游 9 个 genre 里多数未覆盖 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `game-generator-clean-tree-integration-verify` | nt_game/nt_generator 的仓内集成验证（整个 neotrix crate 编译 + cargo xl 全量）尚未在本机完成 —— 只有离仓 harness 证据 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `capability-tree-market-manifest-drift` | nt-core-capability-tree 的 market 清单测试在**干净检出 @HEAD 上就是红的**（既存失败，非本窗引入） | 阻塞 | 先解阻塞（阻塞）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | high | `crystal-plugin-compat-path-nt-data-cell` | 晶体插件边界门实测红：nt_data_cell 缺顶层兼容导出（旧路径必须继续可用），而该文件正被别窗改动 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `capability-market-ui-panel` | 能力市场缺桌面 UI 面板（API/CLI 两面已齐备）⇒ desktop-ui 的 5 个 pmode 里都没有能力市场入口 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | medium | `capability-ring-inner-verification-wiring` | ring_inner 的结果层判定从未接线：InnerVerification 零消费者、retrieval_allowed 零读点 ⇒ KB namespace/sensitivity 到结果层的通路不存在 | - | 补读点或接线 ⇒ 落代码 + 落台账（每条留可复算证据） |
| 阶段 2-修机制 | high | `crystal-plugins-boundary-real-defect` | 晶体内核/插件边界真缺陷：nt_ingestion 该提升为内核 + nt_data_cell 漏 re-export + purity_passed DTO 未接线 | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |

### W7-文档与治理（3 条）

| 阶段 | 优先级 | id | 标题 | 阻塞 | 下一步 |
|---|---|---|---|---|---|
| 阶段 2-修机制 | medium | `release-version-line-divergence` | 发布版本线与 crate 版本字段脱节：CHANGELOG（Desktop V2 线）已到 v0.25.4，而 Cargo.toml 的 workspace version 仍是 0.23.0 | 别窗 | 先解阻塞（别窗）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `doc-pointer-drift-repo-wide` | 指针漂移的仓级存量：全仓 tracked Markdown 里约 2037 处指向不存在路径（多为计划文档里的历史设想）⇒ 需分流处置 | 他窗在途 | 先解阻塞（他窗在途）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |
| 阶段 2-修机制 | medium | `bare-name-pointer-attribution` | 裸名指针归属：54 处引用只写文件名不写路径（重构后落到 22 个子目录）⇒ 需逐条判定归属目录才能写成完整路径 | 归属 | 先解阻塞（归属）⇒ 阻塞解后按「阶段 2-修机制」的动作做 |

## 4. 边界

- 分诊队列与零消费者待复核**只作候选计数**，不逐条进总账（散文候选会灌爆总账，且它们需要人工裁决）。
- 跨文档残留（路线文档 §5 的 31 行、特性清单的 12 项、缺陷入口的 2 行）由统一清单生成器单独对账，
  本清单不重复计入（同一件事只算一次）。
- 「阻塞」是**文本判定**（关键词命中），机器判不了真伪 ⇒ 落地前要人工确认归因。
- 阶段归属是**启发式**（关键词），不是裁决；真阶段以方案正典为准。
