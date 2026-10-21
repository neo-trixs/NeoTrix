# 交接：批次 22 熔炼（37 源）+ 缺陷补齐（2026-10-21）

> 主题：用户给出 37 条 URL（harness/工具/检索族）⇒ 熔炼为己 + 补齐 NeoTrix 缺陷 + 迭代更新建议。
> ⛔ **未 push**（用户硬规：GitHub 端只保留介绍内容）。

## 0. 一句话状态

37 源完成**零克隆取源 + 查重 + 许可 raw 核验 + 机制开码**；
**同 session 落地 1 项接线**（agent `code_context` 工具，接通此前零生产消费者的
`SymbolIndex::context_bundle`）**+ 2 处记录不实修复**（CAS 哈希算法、nt-locate 文档的
AST 层与路径）；产出**熔炼账**与**迭代更新建议**各 1 份；TODO 新增 11 条；
KB 新增 28 节点（6 去重 / 5 带四元组）；census 新增 23 仓。

## 1. 输入与查重

- 输入 38 行 ⇒ **37 唯一**（`JoasASantos/REA-Prompts` 重复 1 次）；36 仓 + FB 文章 1 篇。
- **已深吸收 9 仓**（context-mode / aider / browser-use / OpenHands / openui / layerfs /
  graphify / qm / REA-Prompts）⇒ 逐个**开码复核既有映射是否正确**（不重复吸收）；
- **已在 census 4 仓**（smolagents / imozuru / OpenDots / artex-global）；
- **BLOCKED 2 源**（`ai-jailbreaks` 404、`artex-ymh` 无此仓）⇒ 记 BLOCKED，**不写「无许可」**，
  复检入 TODO。
- 底稿（过程稿，仓外被忽略）：`docs/notes/absorption-batch22-2026-10-21/subagent-{A,B,C,D}.md`。

## 2. 本批同 session 落地（R-P79）

### 2.1 agent `code_context` 工具（接通零读点）

- 动机：gitingest / repomix / serena / opengrok 四仓共同机制 =「检索/仓库结果 → 单一上下文工件」；
  我方 `SymbolIndex::context_bundle` 早就会做，但**只有单测调用**（零读点）。
- 落点：
  - `l2_perception/nt_core_code_search.rs`：**新增** `SymbolIndex::build_capped(root, max_files)`
    （给全仓索引加**文件数上界**）+ 回归测试。
  - `l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs`：工具表新增 `code_context`
    （`query|max_entries`），索引走 **TTL 60s 缓存**（过期重建 ⇒ 源码变更能生效），
    跨层引用走**本层 facade**（`nt_action_facade::nt_core_code_search`，AGENTS §4.2）。
  - 测试 3 条：出现在可见工具表 / 命中返回工件 / 无命中返回空工件。
- 诚实边界：工件是**符号级**（`file:line [kind] signature`），不含正文；索引**有上界**（3000 文件）。

### 2.2 两处记录不实修复（我方缺陷）

| # | 缺陷 | 证据 | 处置 |
|---|---|---|---|
| D1 | `nt_cas.rs` 文档称 SHA-256、实现是 FNV-1a | `nt_cas.rs:4`、`:12` vs `:81` | **已改真 SHA-256**（`sha2` 本仓既有依赖，不新增），回归 `content_hash_is_real_sha256_prefix` 钉住 `2cf24dba5fb0a30e`；CAS 为内存态、唯一外部消费者 `nt_layer_stack.rs:44` 不依赖具体摘要 ⇒ 无兼容问题 |
| D2/D3 | `nt-locate/SKILL.md` 声称「四层含 AST 层」「有 `--no-ast`」+ 路径写错 | `nt_locate.py` 306 行、`rg -ni ast` **零命中**；`--help` 无 `--no-ast`；实为三层 + `--index/--audit`；真实路径 `plugins/scripts/ops/nt_locate.py` | **已订正文档**为真实三层口径 + 补索引模式说明，删掉不存在的 L4 与 `--no-ast`；AST 定位转 TODO `nt-locate-ast-layer` |

### 2.3 产物

- 熔炼账：`docs/architecture/absorption/ABSORPTION-BATCH-22-HARNESS-2026-10-21.md`
- **迭代更新核心建议**：`docs/architecture/absorption/BATCH-22-ITERATION-ROADMAP-2026-10-21.md`
  （6 条建议：编排器薄化 / 技能契约门 / 上下文工件层 / 零读点清理 / 许可台账自动化 / 迭代节奏表）
- TODO：新增 **11 条**（76 条在账，`nt_molt --check` OK）
- KB：28 节点入库（6 去重、5 带 `absorbed_capability` 四元组）
- census：`repos.csv` 新增 **23 仓**（`source=user-batch-2026-10-21`）

## 3. 实测证据

| 检查 | 结果 |
|---|---|
| `cargo check -p neotrix --lib`（主树） | **PASS**（3m 44s） |
| `cargo test -p neotrix --lib code_context`（干净 worktree） | 见 §3.1 |
| `cargo test -p neotrix --lib nt_cas`（同上） | 见 §3.1 |
| `cargo test -p neotrix --lib build_capped`（同上） | 见 §3.1 |
| `nt_lock_audit.py` | **0 处可疑** |
| `check-layer-deps.sh --strict` | **PASS 0 违规** |
| `nt_molt.py --check` | **76 条在账，0 违规** |
| `git diff --check` | rc=0 |

### 3.1 定向测试结果（最终状态）

| 测试 | 结果 | 说明 |
|---|---|---|
| `cargo test -p neotrix --lib nt_cas` | **7 passed / 0 failed**，rc=0 | 含新回归 `content_hash_is_real_sha256_prefix`（钉住 `2cf24dba5fb0a30e`）⇒ **改真 SHA-256 已验证** |
| `cargo test -p neotrix --lib build_capped` | **1 passed / 0 failed**，rc=0 | 文件数上界确实生效 |
| `cargo test -p neotrix --lib code_context` | **4 passed / 0 failed**，rc=0（修复后） | 修复前曾 2 passed / 1 failed：失败项 `code_context_返回符号工件` 拿到**空工件**，根因是**缓存没按 root 分键**（先跑的测试把别的目录索引留在全局缓存里）⇒ 修复 `a10209f41` + 新增回归 `code_context_缓存按_root_分键`（4 条：可见工具表 / 命中返回工件 / 无命中空工件 / 缓存按 root 分键） |
| `cargo test -p neotrix --lib guardian` | **36 passed / 0 failed**，rc=0 | 含本窗新增两条：字节上限必须删（`test_rotate_enforces_byte_cap`）与**至少留 1 份**（`test_rotate_keeps_at_least_one_backup`） | 失败项 `code_context_返回符号工件` 拿到**空工件**；根因是**我方实现的缓存没按 root 分键**（缓存只存「最近一次建的索引」⇒ 先跑的测试把别的目录索引留在全局缓存里，后跑者必然落空）⇒ 修复 `a10209f41`（缓存条目带 root，root 不同或超 60s TTL 即重建）+ 新增回归 `code_context_缓存按_root_分键`（同进程内先后查两个 root，与执行顺序无关 ⇒ 修复前必红） |
| `cargo check -p neotrix --lib`（主树） | **PASS**（3m 44s） | 覆盖 `code_context` 与 `build_capped` 的编译 |
| 全量 lib（**他窗**干净检出） | 14644 passed / 1 failed | 旁证：全量套件当前**同一条红**且不在本窗改动面（他窗提交 `59a13547d`） |

✅ **全部定向测试已取得结果**（主树，jobs=1）：`guardian` 36/36、`code_context` 4/4、
`nt_cas` 7/7、`build_capped` 1/1，rc 均为 0；`cargo check -p neotrix --lib` rc=0。
（早前几轮的「未取得」是编译链被环境/并发杀死所致，已在主树重跑补齐。）

<details><summary>原始记录（未取得时的初版描述，保留供追溯）</summary>

### 3.1-原始 定向测试结果：**未取得（记为未完成）**

⛔ **本窗未取得这 3 条定向测试的结果**，不写「通过」：

1. **主树** `cargo test -p neotrix --lib` 的**测试编译**被**他窗 trade 域在途重构**阻断
   （`nt_trade_product_client::ProductApi` 未实现 `Debug`、`ActivationFactors` 缺字段、
   `target_layer/source_layer` use-after-move，报错文件均不属本窗改动）⇒ 本窗**未接手**。
2. **独立 worktree** 的验证链两次被**环境终止**（11:56 那次：机器上同时有 3 个他窗 rustc +
   2.2G 独立 target ⇒ 编译进程被杀），**未跑出结果**。
3. 已取得的**真实**信号只有：`cargo check -p neotrix --lib` **PASS**（3m 44s）——
   覆盖 `code_context` 工具与 `build_capped` 的**编译**；
   `nt_cas.rs` 改真 SHA-256 是在该次 PASS **之后**改的（含 `use sha2::Digest;` 修复），
   **其编译与测试均未验证**。
4. 另有一处**已自查发现并修正**的真实错：首版 `sha2::Sha256::digest(...)` 缺 `Digest` trait
   导入（编译期 E0599），修正后**尚未复跑编译**。

⇒ 接手窗口请按 §7 的复跑入口在**干净检出**上跑这 3 条（`code_context` / `nt_cas` /
`build_capped`），拿到 rc 后回填本节；在此之前，**这两处代码不得被当作已验证**。

</details>

<!--B22_TEST_RESULT-->

> **为何在独立 worktree 测**：主树 `cargo test --lib` 的**测试编译**被**他窗 trade 域
> 在途重构**阻断（`nt_trade_product_client::ProductApi` 未实现 `Debug`、
> `ActivationFactors` 缺字段、`target_layer/source_layer` use-after-move，
> 报错文件均不属本窗改动）⇒ 本窗**未接手**；改为在独立 worktree（HEAD + 本窗 3 个
> Rust 文件）取我方测试证据。

## 4. 缺陷补齐清单（我方，已开码核实）

| # | 缺陷 | 状态 |
|---|---|---|
| D1 | CAS 哈希算法与文档不符 | ✅ 已修 |
| D2/D3 | nt-locate 文档 AST 层/路径不实 | ✅ 已修 |
| D4 | **技能契约执行率 7%**：71 个技能只有 5 个有 `tests/`（`SKILL-SPEC.md:84` 明文要求） | TODO `skill-contract-compliance-gate` |
| D5 | `multi_agent/{aggregation,crew,delegation,graph_orch,role}` 跨文件消费者 **0** | TODO `multi-agent-zero-consumer-cleanup` + `b22-zero-consumer-audit` |
| D6 | 路由缺 `unknown` 价态 | TODO `hermes-unknown-price-state` |
| D7 | 缺 scope 化隔离（qm 族） | TODO `qm-scope-isolation` |
| D8 | 编排器厚：每步由 LLM 决策，无确定性阶段模板 | TODO `thin-orchestrator-phase-template` |
| D9 | `SymbolIndex::context_bundle` 零生产消费者 | ✅ 已接线（`code_context` 工具） |
| D10 | 2 源不可达 | TODO `b22-blocked-sources-recheck` |

## 4.1 磁盘垃圾清理与分析（同窗追加任务）

| 项 | 数值 |
|---|---|
| 清理前可用 | **6.2Gi** |
| 清理后可用 | **102Gi**（回收约 99G） |
| 删掉的 | `desktop-ui/target` 31.9G（gitignore + 0 占用 + 近 24h 无变动）｜KB 旧备份 3 份 19G + wal/shm 残片｜4 个 worktree（含 target，2 个脏的先 patch 兜底）｜临时区无人占用的 target 8.1G｜Go 构建缓存 3G｜Homebrew 缓存 1G｜仓根 2 个测试残渣 |
| 刻意保留 | 主树 `target/debug` 43G（528 进程在用）｜`target/release` 22G（陈旧但可能是分发产物，**留待用户裁决**）｜`opencode.db` 21G（会话历史）｜sccache 10.3G（清掉=下次全量重编）｜模型权重 11G｜他窗 5 个 worktree/target｜仓内 5 项他窗未跟踪 WIP（`git clean -fd` 会吃掉）｜21 份兜底 patch |
| 落账的两条根因 | TODO `kb-backup-retention-by-bytes`（`guardian.rs:135` `keep_n=10` 按份数保留 6.8G 整库 ⇒ 备份可达 68G）｜TODO `temp-target-recycle-discipline`（每窗独立 target 从不回收；门的 clean 只覆盖 worktree 内 target） |
| 磁盘纪律 | 删目录前两道取证：`git check-ignore -v`（被忽略≠可删）+ `lsof +D`（占用检查替代 mtime 判断） |

## 4.2 核心建议的**代码级修复**（收尾追加，已落地）

| 建议 | 落地 | 证据 |
|---|---|---|
| 6 运维按**字节上限** | `guardian.rs` 轮转加 `max_total_bytes`（默认 15 GiB）+ `keep_n` 10→2；**至少留最新 1 份**（恢复路径必须有候选） | `test_rotate_enforces_byte_cap` / `test_rotate_keeps_at_least_one_backup`，`guardian` 36/36 PASS |
| 6 doctor 报总字节 | `sysops.rs` doctor 增「备份总占用 X GiB」（此前只报份数） | `cargo check -p neotrix --lib` rc=0 |
| 3 技能契约成门 | 新增 `plugins/scripts/ops/nt_skill_contract_audit.py`（`--selftest` 合成夹具自测）+ 基线 `plugins/scripts/skill-contract-baseline.txt`（66 条存量豁免，新增判红）＋ **接 CI**（先探针后门） | selftest PASS；CI YAML 有效；**当场抓到 2 处他技能命令路径断链并已修**（`pixel-dragons`、`dev-tools/project-map` 的 `skills/…` → `plugins/skills/…`） |
| 5 零消费者巡检成工具 | 新增 `plugins/scripts/ops/nt_zero_consumer_audit.py`（两档口径：`dead` 真死 / `file_local` 模块级零消费者；单遍倒排索引，4000 文件 **15.8s**） | selftest PASS（两轮口径修正都被 selftest 抓到：① 把「自家文件内被调用」误判；② 跳过整条定义行会丢掉同行的他项引用）。**实跑：7804 个零消费者条目（真死 1348 / 文件内自用 6456，1531 文件）**；multi_agent 31 个且**真死 0** ⇒ 与本窗 rg 结论一致（未接线 ≠ 死代码）⇒ 欠债清单入 TODO `zero-consumer-backlog-1348` |
| 1/4/7 流程修复 | `external-absorption/SKILL.md` 写入三节：产能配比 4:4:2 + 收工必答「消灭了几个零读点」｜文档声称 ⇒ 开码核实那一行 + 量化声明二分｜底稿落被忽略目录 + 删目录两道取证 | — |

## 4.4 建议修复的执行结果（2026-10-21 追加，用户点名执行四项）

| 项 | 结果 | 证据 |
|---|---|---|
| **真死 1348 条逐条处置** | 首批 **12 条已删**（playback 5 / nt_world_scrape 2 / nt_world_e8 1 / nt_world_model_v2 2 / nt_world_adsb 1 / frontier 1）；**8 条逐条开码判为规格/兼容面或待接线 ⇒ 代码内标注保留**（⛔ 不删，避免销毁规格）。处置台账 `docs/architecture/absorption-sources/zero-consumer-ledger-2026-10-21.tsv`（1336 行，逐条含 disposition/reason，规则 R1–R6）；工具加 `--ledger` 与 `--max-dead`；**棘轮接 CI**（dead 1336 只许降） | 干净 worktree（HEAD + 本窗 10 文件）：`cargo check` rc=0；`nt_world` **1296 passed**、`traits` **26 passed**、rc=0 |
| **66 条技能缺 tests/** | **清零**：先建**能红的跑测器** `nt_skill_tests_check.py`（编造 prompt / expect 失效 / 缺契约 ⇒ 判红），再回填 **71 份** `tests/contract.json`（prompt 取自各技能自己的触发段，expect 取它声明的路径/章节）；审计基线随之清空 | 跑测器 selftest PASS；71 份契约全绿；审计 **0 违规**；已接 CI（先探针后门） |
| **跨窗层违规** | **已由属主自行修掉**（`nt_act_trade/tree_dispatch.rs` 的越层引用消失）⇒ 层门现 **PASS 0 违规**；本窗未重复改他窗文件 | `check-layer-deps.sh --strict` rc=0 |
| **建议 2/3/8 路线图项** | 建议 2（编排器阶段模板）**已落地机制 + 闸门 + 9 条测试**（`nt_phase_template.rs` + `step_with_template` + `register_workflow`），**但生产消费者仍缺**（react_loop 阶段化未做 ⇒ 不宣称 R-P79 闭环）；建议 3（AST 层）与建议 8（污点流 / 结构化匹配）**仍是路线图**，已各建 TODO（`nt-locate-ast-layer` / `codeql-taint-state-machine` / `semgrep-structured-matching`） | `phase_template` **9/9 PASS**；`cargo check` rc=0；TODO 87 条在账、molt 0 违规 |

## 4.3 跨窗阻断（**非我方改动**，只报不碰）

`check-layer-deps.sh --strict` 现报 **1 处新违规**：
`l1_action/nt_act/nt_act_trade/tree_dispatch.rs:230` 引用 `l4_emotion`
（声明层 l1_action ⇒ 越层）。属**他窗 trade 域在途 WIP**，本窗未接手；
接手窗口需注意 CI 会因此红。

## 5. 本窗事故与处置（记录不撒谎）

**误删事件**：清理 `notes/` 目录时 `rm -rf notes` 误删了 batch-21 的两份深读底稿
（476/317 行全文）——它们是 batch-21 吸收账 §2-B 的**证据指针**。
该目录当时**未被 `.gitignore` 覆盖**（已于 2026-10-17 改锚到 `docs/notes/`，本窗仍沿用旧路径清理），
且子代理会话**未落本机 opencode DB** ⇒ **全文级引文证据不可复原**。

- 处置：① 两份**重建版**底稿写入 `docs/notes/absorption-ts-2026-10-21/`（标注 RECONSTRUCTED，保留四字段表）；
  ② batch-21 吸收账 §2-B 加**勘误**说明证据粒度已降级、结论未受影响；
  ③ 新增 TODO `b22-recover-batch21-deepread-artifacts`（需重跑 6 仓深读）与
  `b22-notes-dir-anchor`（底稿一律落被忽略目录；删任何目录前先 `git check-ignore -v`）。
- 教训落点：过程底稿**必须**落在被忽略目录，否则一次 `rm -rf` 就是不可回滚的证据丢失。

## 5.2 经验吸收（同窗追加）

- session `sess_batch22_cleanup_20261021b` / cycle `2026-10-21-b22`：**7 条**落盘
  （pattern 3 / defect 1 / rule 1 / insight 2），`query --session-id` **7 match**，
  `route-verify` **0 ghost / 300 routes**。
- 主题：底稿必须落被忽略目录（附本窗误删事故）｜子代理断言须双向核实｜
  删目录前 check-ignore + lsof｜按份数轮转 = 乘法膨胀｜同文件夹带的留痕处置｜
  能力缺口分「零消费者⇒接线」与「无消费面⇒design-only」｜编译链被杀后别删 target。

## 6. 未做 / 触发条件

1. **全量 lib 回归与 feature 门**：本批**未跑**（主树测试编译被他窗在途重构阻断）⇒ 记为**未完成**，
   需后续窗口在干净检出上补跑 `cargo test -p neotrix --lib` 与 `check-feature-gates.sh --quick`。
2. **AST 层**（tree-sitter 吸收）、**污点追踪**（codeql）、**scope 隔离**（qm）、
   **`unknown` 价态**、**技能契约门**、**阶段模板**：均为路线图项（见 §2.3 建议书与 TODO）。
3. **许可台账自动化**：`nt_absorption_enrich.py` 扩三列（TODO `b22-license-ledger-auto`）。
4. **底稿全文复原**：见 §5（TODO `b22-recover-batch21-deepread-artifacts`）。

## 7. 提交与归属

- 本窗文件：`nt_cas.rs`、`nt_core_code_search.rs`、`nt_agent_exec.rs`、
  `plugins/skills/nt-locate/SKILL.md`、两份新吸收文档、`TODO.yml`、`repos.csv`、
  batch-21 吸收账勘误。
- 提交用 `git commit --only`；提交后 `git log -S` + `git show --name-only` 自查归属。
- 验证 worktree 与独立 target 收尾时 `git worktree remove` + 删除 target。
- ⛔ **不 push**（repo-local `push.default=nothing`；远端仅 `main`/`gh-pages` 文档分支）。

## 8. 收工自查

- [x] 37 源逐条取源（2 条 BLOCKED 如实记），许可 raw 实测（9 种许可边界，含 3 种非 OSI + 1 专有）
- [x] 既有映射逐个开码复核（graphify / qm / layerfs ⇒ 查出并修掉 1 处记录不实）
- [x] 同 session 落地 1 项接线 + 2 处记录不实修复，定向测试有据
- [x] 缺陷补齐 10 项：3 项已修、7 项入 TODO（带触发条件与验收）
- [x] 迭代更新建议 6 条（每条带现状证据 → 建议 → 落点 → 验收 → 成本）
- [x] 本窗误删事故如实留痕（重建版 + 勘误 + 2 条 TODO + 纪律）
- [x] 静态门全绿（lock 0 / layer PASS / molt 76 OK / diff check rc=0）
- [x] **未 push**
- [ ] 全量 lib + feature 门（§6.1）
- [ ] batch-21 底稿全文复原（§5）
