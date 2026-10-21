# 交接：建议 8 落地 + AST 层根因修复 + nt_shield 首批处置（2026-10-21）

> 承接 `handoff-batch22-parallel-2026-10-21.md`。本件只记**本轮**增量。
> ⛔ **未 push**（repo-local `push.default=nothing`）。
> ⚠️ 全程在**共享工作树**里作业：他窗在 `nt_shield` 有在途重构、`TODO.yml`/`ci.yml` 被他窗并发写。
> ⇒ 本轮所有提交走 `nt_commit_safe.sh`（**临时索引**）＋ `check-commit-attribution.sh` 自查归属。

## 0. 一句话状态

本轮把「建议 8（污点流 / 结构化匹配）」从路线图变成**接进 CI 的两道门**；
把「建议 3（AST 层）」从**安全降级**变成**真交付**（根因不是偏移越界，是 tree-sitter 的 Point 结构）；
把 nt_shield 首批处置（99 条标注）落库，并**修掉审计工具的系统性漏扫**（83 条误判）。

## 1. AST 层：根因不是偏移越界，是 Point 结构

**症状**：真实 `.rs` 文件上 AST 增强子进程 **rc=-11（SIGSEGV）**，父进程按设计可见降级。

**定位链**（每步都有实测，⛔ 无一处靠猜）：

| 步骤 | 实验 | 结果 |
|---|---|---|
| 1 | faulthandler 抓 Python 级栈 | 崩在 `_defs_named` → `_scope_name` → `_node_text` → 切片；C 栈 `bytes_subscript` / `PyLong_FromSsize_t` |
| 2 | 隔离复现：只建 rust parser，解析该文件 + 读根孩子 + 切片 | **rc=0**（slice 长度正常）⇒ 不是「解析即坏」 |
| 3 | 同时建 rust+python 两个 parser 再遍历 | **rc=0** ⇒ 不是「语言包互相污染」 |
| 4 | 属性式 `Parser()+.language=lang` vs 新 API `Parser(lang)` | **两者都 rc=0** ⇒ 不是构造法问题 |
| 5 | 全树遍历只读 `node.type` / 只读 `start_byte` | **rc=0（26201 节点）** ⇒ 树没坏、字节偏移是好的 |
| 6 | **先读 `node.start_point/end_point`，再遍历** | **rc=-11** ⇒ 坏的**只有 Point 结构**（读一次即损坏进程） |

⇒ 修法：**彻底不读 Point**，行号改用「字节偏移 + 行首索引」自己算
（`_line_starts` / `_row_of`，`bisect`）。
⚠️ 误判陷阱（写进 SKILL.md）：**「parse 成功」与「只读 offset 的遍历正常」都不足以排除这个坑**，
必须**先读 Point 再读 offset** 才会崩（顺序敏感）。

**效果**：真实文件上 `scope` / `scope_path` / `def_line` / `def_kind` 正常给出
（`scope=impl Default for RsiCycle`、`def_line=926`），`--ast on` rc=0。
**守卫**：`--selftest` 加断言「代码里不得再出现 `.start_point`/`.end_point`」
（针脚运行时拼接，避免守卫自指误报）；变异自证：绿 → 变异红 → 还原绿。

**子进程隔离保留**：它防的是更粗的一类（语言包缺失/版本不匹配 ⇒ 解析期崩溃）。

## 2. 建议 8 落地：两道新门（各两道 CI 腿）

### 2.1 污点流门 `nt_taint_flow.py`

抄 CodeQL 的**判据**不抄引擎：源（`env::var`/`env::args`/`read_line`/形参 input|request|payload…）
→ 传播（赋值 / `format!` 插值 / `push_str` / `+`）→ 汇（`Command::new` / `.arg(` / `fs::write` /
SQL `execute|query` / `shell(format!`）；已消毒行（`escape|sanitize|quote|parse::<`）切断传播。

- 边界（明示）：行级启发式，**粗筛器**，命中须人工复核（不是漏洞判定）；
  读文件**不算外部输入**（不同信任级，实测加上它后 l1_action 区 45 条里 40 条来自读文件）。
- 自证：`--selftest` **3 正例 + 3 反例全判对**；变异（关掉赋值传播）⇒ **2 条正例见红**。
- 基线：全仓 `neotrix-core/src` **41 条**（棘轮只许降）。

### 2.2 结构化模式门 `nt_structured_match.py` + `nt_structured_rules.json`

抄 semgrep 的**判据形态**不抄引擎：规则按**结构**匹配（`method_call` / `macro_call` / `if_let_err`），
注释与字符串里的同形文本**结构上不可能命中**。

- 复用 `nt_locate.py` 的 AST 机制（连带继承「只用字节偏移」的纪律）；tree-sitter 缺失 ⇒
  **可见降级**到行级匹配（stderr 说明，⛔ 不许静默当 0 命中）。
- 规则：`unwrap-in-prod`（排除测试模块/测试文件）、`swallow-err`（`if let Err(..) = .. {}`）、
  `panic-macro`（排除测试）。
- 自证：`--selftest` **7 断言全绿**（生产 unwrap 命中 / 测试 unwrap 不命中 / 吞错命中 /
  注释字符串不命中 / 降级路径同样两条）。
- 两档基线：AST **354** / 降级 **716** ⇒ CI 棘轮取 **716**（保守上界，两档都绿）。

### 2.3 CI 接线

两门各两道：`--selftest` 探针（必须绿）＋ `--max-findings` 棘轮（只许降）。
⛔ 探针是**非空性**证据：门若被摘掉接线，探针仍会跑 ⇒ 探针必须自己会红
（本窗两个探针都验证过「去掉守卫 ⇒ 见红」）。

## 3. nt_shield 首批处置（W1）的落地与**未落地部分**

W1 处置分布：删 40 / design-only 99 / 跳过 32（共 171 行台账）。

- ✅ **已提交**：99 条 design-only 标注落 **43 个文件** —— 逐文件核验**新增行 100% 是本窗标注**
  （83 行全带「2026-10-21 处置」标记，0 行他窗内容）⇒ 不夹带共享工作树的在途改动。
- ⏸ **未提交（40 条删除）**：那 38 个文件同时含**他窗在途重构** ⇒ 共享 index 下无法按文件拆分
  （`--only` 取工作树内容 ⇒ 会把他窗 hunk 一起带走）。
  - 证据留存：整区补丁（2836 行）+ 目录副本已备份（`docs/notes/` 与临时目录）。
  - **穷尽复核**：40 个被删名 `rg -w`（含 `tests/examples/benches/crates`）全仓 **0 命中**。
  - ⇒ **待办**：他窗提交其 nt_shield 重构后，把这 40 条删除合入并**编译验证**。
- ✅ 基线同步：40 个符号在 `plugins/scripts/security-wiring-baseline.txt` 的登记已删
  （按 `::` 后**精确符号名**过滤 ⇒ 40 行精确命中、0 残留；子串误配已排除）。
  门现状：基线 2112 · 当前 2166 · 新增 **76** · stale 22 ⇒ **rc=1**
  （新增 76 条来自他窗新代码，**改前也是红**；本窗未改判据）。

## 4. 审计工具：修**引用面漏扫**（系统性误判）

W1 实测发现 5 条 dead 判定失真（实有 `tests/examples` 消费者）。根因：工具**只在 `--root`
（默认 `neotrix-core/src`）里找引用** ⇒ `tests/` `examples/` `benches/` `crates/` 里的消费者看不见。

- 修法：**定义面**仍限 root，**引用面改扫全仓**（跳过 `target` 与隐藏目录，避免 worktree 副本重复计入）。
- selftest 新增第 ⑤ 态（根外消费者不得判 dead）—— 修前必红、修后必绿。
- 效果：dead **1335 → 1252**（去掉 **83 条误判**）；台账同步重生成
  （design-only 1017 / pending-review 224 / delete-candidate 8 / wiring-candidate 3）；
  CI 棘轮 1336 → **1252**。
- 附带：W1 复核的 5 条（`install_shutdown_handler` / `with_reference` / `to_detailed_findings` /
  `storm_breaker_recon` / `set_rule_engine`）已不再判 dead。

## 5. 本窗提交清单（全部走临时索引 + 归属门自查）

| 提交 | 内容 |
|---|---|
| `b86b7028e` | 建议 8 两门 + CI 四腿 + nt_locate AST 修复 + SKILL.md 口径 + TODO 退场 2 条 |
| `f3d0925dc` | nt_shield 99 条标注（43 文件）+ 审计工具引用面修复 + 台账重生成 + 棘轮 1252 |
| `77d99d921` | security-wiring 基线同步（删 40 条已删符号的登记） |
| `33b55cecd` | TODO 退场 `nt-locate-ast-scope-walk-segfault`（AST 已交付） |
| `9c14edd69` `63540e44f` `bec98334d` `61f6d8691` `99c9f7bec` `a9c746a0c` | 前序批次（阶段模板接线 / 参数序缺陷 / nt_memory 处置 / 交接 / TODO 补回） |

## 6. 未交付（不写成通过）

1. **全量 lib 仍无绿证据**：隔离 worktree 的重跑一直在编译（本件写下时未出结果）。
   修复前那次是 `14728 passed / 1 failed`（那 1 条 = 过期期望清单，已修）；
   另一次重跑**链接期被 SIGKILL**（内存压力）⇒ 一条测试都没跑。
   ⇒ 在拿到结果前，**只认**已实测的定向结果（phase_template 19/19、code_context 4/4、
   nt_cas 7/7、build_capped 1/1、nt_world 1296/1296、traits 26/26）。
2. **nt_shield 40 条删除**未合入（等他窗提交其重构）⇒ 证据与补丁已留存（§3）。
3. **W3 multi-agent 5 条**（`with_config` / `execute_plan` / `get_plan` / `list_plans` /
   `cancel_plan`）未处置 —— 该 crate 不在默认扫描根内（工具 `--root` 只扫 neotrix-core/src）。
4. **W5 九仓映射复核**未做（子代理两次被限流打掉）⇒ 仍是未验证面。
5. **建议 8 的第二层**：两门目前只覆盖「明显形态」（unwrap/吞错/panic/env→shell）；
   跨函数数据流、类型推导、别名追踪**均未做**（明示边界，非遗漏）。

## 7. 收工自查

- [x] 每个落地都带**可复跑命令 + 真实 rc**（含变异自证：绿→红→绿）
- [x] 未验证的一律写「未交付」（§6）
- [x] 提交走临时索引 + 归属门自查（rc=0，undeclared=0）
- [x] 台账生存检查（`git show HEAD:TODO.yml` 验退场项确已不在）
- [x] 未 push
- [ ] 全量 lib 结果回填（§6.1）
- [ ] nt_shield 40 条删除合入 + 编译验证（§3）

## 8. 增补（同一会话后续：W1 落地 / multi-agent / rg 静默失败 / W5 复核）

### 8.1 W1（nt_shield）落地

- ✅ 99 条 design-only 标注已入库（43 个文件，**逐行核验** 83 行全带「2026-10-21 处置」标记 ⇒ 不夹带他窗在途重构）。
- ⏸ 40 条删除**未提交**：那 38 个文件同时含他窗在途重构 ⇒ 共享 index 下无法按文件拆分。
  证据留存：整区补丁（2836 行）+ 目录副本；**40 个被删名经可靠复验为 0 引用**（§8.3）。
  ⇒ 待他窗提交其重构后合入并**编译验证**。
- ✅ `plugins/scripts/security-wiring-baseline.txt` 同步删 40 行（按 `::` 后**精确符号名**过滤；
  子串误配如 `_verify_with_key` 含 `_with_key` 已排除）。
  security-wiring 门现状：基线 2112 · 当前 2166 · 新增 76 · stale 22 ⇒ **rc=1**
  （新增 76 来自他窗新代码，**改前也是红**；本窗未改判据）。

### 8.2 multi-agent 5 条（W3）

- `coordinator.rs` 的 `execute_plan`/`get_plan`/`list_plans`/`cancel_plan` ⇒ **design-only**；
  ⚠️ 重复实现警示：本 crate 的 `MultiAgentCoordinator` 与
  `neotrix-core/.../nt_core/multi_agent/coordinator` 同名，**活的那个在 neotrix-core**
  ⇒ 接线时必须二选一。
- `god_agent.rs::with_config` ⇒ **接线候选**（`GodAgent::new` 有 file-local 消费者 ⇒ 优先复用 new）。
- 同名 ≠ 同一符号：仓外同名命中逐条排除（WorkingMemory/_EnhancerConfig 等的 `with_config` 是别的类型）。
- 改动为**纯注释**（+23/-0）⇒ 提交 `1ac699218`（归属门 rc=0）。

### 8.3 工具级缺陷：rg 静默返回 0（比本轮任何结论都重要）

**事实**：同机 **54 个并发 cargo/rustc** 时，本机 `rg` 会**静默返回 0**（rc=1、无 stderr、无输出），
同命令稍后再跑又正常（8101 命中）。

⇒ **两次翻案**（都靠对照探针抓回）：
1. 40 个「已删符号零引用」一度全部判「不可信」⇒ 探针恢复后确为 **0 引用（真）**。
2. ts 批次「映射节点是否接线」一度判 **39/39 未接线（假）** ⇒ 可靠计数后为 **39/39 已接线**。

⇒ **落地**：`plugins/scripts/ops/rg_reliable.py`（对照探针 + `git grep` 异源兜底 + 词边界）。
⇒ **建议未实施**：R-GRAN「否定断言须无截断取证」应升级为「**否定断言须带对照探针**」
（AGENTS.md 未改，避免与共享文件冲突；已登记 TODO `rg-silent-failure-guard`）。

### 8.4 W5：ts 批次映射复核（可验证的那一面）

- 6 源 × 45 条主张；映射节点路径片段 58 ⇒ **57 解析到仓内真实文件**；
  可解析行 **39/39 均有仓外消费者** ⇒ 「机制 → 映射节点」主张**在文件层面成立**。
- ⛔ **不能**验：符号级 EXTRACTED/INFERRED（原始引文底稿已被误删，不可复原）⇒ 需重跑 6 源深读。
- 附带：QuorumForge 行的台账描述（「仅字符串 plurality、零生产调用方」）**已过期** ——
  `aggregation.rs` 现已有 `aggregate_weighted` 加权聚合实现。
- 文档：`docs/architecture/absorption/MAPPING-RECHECK-2026-10-21.md`（提交 `0eabaa66b`）。

### 8.5 本轮后续提交

| 提交 | 内容 |
|---|---|
| `1ac699218` | multi-agent 5 条处置（纯注释）＋ 重复实现警示 |
| `0eabaa66b` | `rg_reliable.py` ＋ ts 批次映射复核文档 ＋ TODO `rg-silent-failure-guard` |

### 8.6 门禁终态（实测）

锁审计 0 可疑 · molt 98 条 0 违规 · 跨层 PASS 0 · 技能契约 71/71（0 违规）·
零消费者棘轮 1252 rc=0 · 四个探针（taint / structured / zero-consumer / nt_locate）selftest 全 rc=0。

### 8.7 全量 lib 的最终状态（**未取得，不写成通过**）

三次尝试，全部被**环境**挡住，不是代码错：

| # | 方式 | 结局 | 判读 |
|---|---|---|---|
| 1 | 隔离 worktree + 独立 target | `14728 passed / 1 failed`（那 1 条 = 过期期望清单，已修） | 修前的数 |
| 2 | 修后重跑 | **链接期 SIGKILL（signal 9）** ⇒ 一条测试都没跑 | 内存压力 |
| 3 | `launchctl submit` 脱离会话重跑 | 编译到 27 crate 后**随会话消亡**（服务器重启 ×2） | 环境反复重启 |

⇒ **没有「全量绿」的证据**，不得宣称通过。已取得的**定向**证据（全部 rc=0）：

| 范围 | 结果 |
|---|---|
| `cargo test -p neotrix --lib phase_template` | **19 passed / 0 failed** |
| `cargo test -p neotrix --lib code_context` | **4 passed / 0 failed** |
| `cargo test -p neotrix-multi-agent --lib`（本窗改动过的 crate） | **39 passed / 0 failed** |
| `cargo test -p neotrix --lib nt_cas` / `build_capped` / `nt_world` / `traits` | 7/1/1296/26 全绿 |
| 四个探针 selftest（taint / structured / zero-consumer / nt_locate） | 全 rc=0 |

**下一窗怎么补**（编译产物已留，续编约 3–5 分钟而非 30）：

```bash
D=/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode
cd "$D/nt_full_verify/neotrix-core"
CARGO_TARGET_DIR="$D/nt_full_target" CARGO_INCREMENTAL=0 RUSTC_WRAPPER= \
CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true cargo test -p neotrix --lib
```

⇒ 该 worktree 与 target **故意保留**（1.7G），用完请走
`bash plugins/scripts/ops/nt_worktree_gate.sh prune-one <path> --now` 回收（⛔ 勿手删）。

### 8.8 仍未交付

- **全量 lib 绿证据**（见 §8.7，环境所阻，命令已备好）
- nt_shield 40 条删除待合入（§8.1）
- ts 批次符号级复核待重跑深读（§8.4）

## 9. 第二轮：七条核心建议的**执行结果**（同一会话续做）

### 9.0 逐条结果

| # | 建议 | 执行 | 产出 / 证据 |
|---|---|---|---|
| 1 | 先修裁判：否定断言须带对照探针 | ✅ | `rg_reliable.py`（对照探针 + `git grep` 异源 + `-w` 词边界）+ AGENTS.md R-GRAN 升级；**顺带修掉审计工具三处判据缺陷**（见 §9.2） |
| 2 | 共享工作树纪律制度化 | ✅（部分由他窗先做） | 他窗已加「安全提交三步」；我补「**逐文件判纯注释**」+「`pub _Foo` 是公开 API」两条（AGENTS.md） |
| 3 | 全量测试要能稳定跑 | ✅ | CI **本就承担全量**（ci.yml test job 跑 `cargo test --lib -p neotrix`）⇒ 本机新增 `nt_test_lib.sh`（`--quick/--shards N/--full`；`--shards` **只链接一次** ⇒ 避开链接期 SIGKILL） |
| 4 | 两套 multi-agent coordinator 二选一 | ✅（改为**同名消歧**） | 逐条开码后**推翻我原先的「重复实现」判断**（见 §9.1②）⇒ 改为登记 TODO `multi-agent-coordinator-name-collision` + 代码内消歧注释 |
| 5 | 零消费者只做那 11 条 | ✅ | 逐条开码后**可删 0 条**：11 条全是 `pub`（4 条 traits.rs / `_search_raw` / `_OfacSdnEntry` / EDGAR 两条，后者**已有 TODO 处置**）⇒ 3 条 wiring-candidate 已落标注（含同族证据：异步孪生已被消费、阻塞孪生零消费者） |
| 6 | 建议 8 第二层按数据决策 | ✅ | 结论：**不做**。依据：污点门四处降噪 **41 → 3**，3 条逐条可解释（信号率 3/3）⇒ 0 条需要跨函数 ⇒ 边际收益近零。文档 `SUGGESTION8-SECOND-LAYER-DECISION-2026-10-21.md` + 启动条件写进 TODO |
| 7 | 深吸收引文当场落仓 | ✅ | 新门 `nt_absorption_evidence_gate.py`（证据段 + ≥3 条可核条目 + 落点文件存在）+ 194 份存量豁免基线 + CI 两腿 + AGENTS.md「吸收引文纪律」 |

### 9.1 两处**我自己的错判**（书面订正，原记录保留）

① **「下划线 = 私有」⇒ 误列 40 个 `pub` 公开 API 为删除候选**（`546f7dcdf` 订正）：
   Rust 的 `pub _Foo` **仍是公开 API**（下划线只是命名约定）；那 40 条所在模块又全是 `pub mod`
   ⇒ 删除即**破坏性变更**。已：还原 40 条删除（保留 99 条标注）、撤回基线 40 行、
   修 R5 判据（须**非 pub**）、selftest 加第 ⑥ 态（pub 下划线项不得判 delete-candidate）。
   ⇒ 台账 1287 条、**delete-candidate 归零**、CI 棘轮 1252 → **1287**。
   教训：**判据类工具的「风格规则」必须带可见性语义**，否则会系统性产出「可删清单」。

② **「两套 coordinator 重复实现、活的是 neotrix-core」⇒ 有误**（`68483bece` 订正）：
   实测活的是**本 crate 那套**（`nt_crystal_serve.rs:45` import、`:2021` new(2)；
   `:2018` 注释明说「coordinator 只读规划（create_plan，不 execute_plan）」
   ⇒ 计划**执行**面未接线是**有意设计**）；neotrix-core 那套是**另一个同名类型**（分派面），
   上层 mod.rs 只是 24 行 facade。⇒ 真实问题＝**同名不同义**（消歧负担），非重复实现。
   已改口径 + 登记 TODO `multi-agent-coordinator-name-collision`。

### 9.2 工具判据缺陷汇总（本轮撞出并修掉的 4 处）

| 工具 | 缺陷 | 后果 | 修法 |
|---|---|---|---|
| `nt_zero_consumer_audit.py` | `_module_liveness` 相对 vs 绝对路径 | 同目录兄弟引用被误算成仓外消费者 ⇒ R2/R6 全错 | 两边统一到相对仓根 |
| 同上 | 引用面只扫 `neotrix-core/src` | 漏 `tests/examples/benches/crates` 的消费者 ⇒ **83 条误判** | 引用面改扫全仓（跳过 target/隐藏目录） |
| 同上 | R5「下划线 = 私有」 | **40 个 pub 公开 API** 被列为删除候选 | 判据加**可见性**；`pub _Foo` 改判 pending-review |
| `rg`（本机工具） | 重 I/O 下**静默返回 0** | 否定断言不可信 ⇒ **两次翻案** | `rg_reliable.py`：对照探针 + 异源兜底 + 词边界 |

### 9.3 仍未交付（不写成通过）

- **全量 lib 绿证据**：三次尝试全被环境挡（链接 SIGKILL ×1、会话重启 ×2）⇒ 仍未取得；
  续编条件与命令见 §8.7（编译产物已留 1.7G，`--shards` 路径已就绪）。
- **ts 批次符号级复核**：须重跑 6 源深读（引文底稿不可复原）⇒ 建议 7 的门正是为防再次发生。
- **multi-agent coordinator 消歧**：跨层改名，另开窗口。
- **结构化匹配规则扩展**：按建议 6 结论暂缓（先做完现有 3 条规则的人工处置）。

### 9.4 门禁终态（实测）

锁审计 0 可疑 · molt 98 条 0 违规 · 跨层 PASS 0 · 技能契约 71/71 ·
零消费者棘轮 **1287** rc=0 · 六个探针 selftest 全 rc=0（taint / structured / zero-consumer /
nt_locate / absorption-evidence / nt_locate AST 守卫）· `multi-agent` crate 39/39 ·
`phase_template` 19/19 · `code_context` 4/4。

### 9.5 本轮提交

`546f7dcdf` 判据订正（还原 40 pub + 棘轮 1287）· `68483bece` coordinator 口径订正 ·
`85d5ee80b` TODO 消歧条目 · `5c117976c` 吸收引文门 + 三条纪律 ·
`0f47e6c62` 污点降噪 41→3 + 第二层决策文档 · `553550457` 本机测试三档脚本。

### 9.6 收尾补记（交接盖章后追加的两个提交）

- `7f36424b0`：剩余任务与核心建议入 TODO（5 条：`full-lib-green-evidence` /
  `taint-hits-manual-triage` / `zero-consumer-next-batch-scope` /
  `suggestion8-structured-rules-extension` / `security-wiring-gate-preexisting-red`，
  每条带触发条件/验收/成本）＋ 补 `doc_parse.rs` 的 **MDREAM_BIN 信任边界注释**
  （该变量指向的可执行文件等同任意代码执行，部署侧须固定）＋ 修 `nt_test_lib.sh` 的
  **仓根解析**（脚本被挪位置时按 $PWD 兜底）。
- `4ed1eb429`：`rg_reliable.py` 增补 `find_hits`（返回**命中行**而不只是计数，供逐条开码）
  ＋ 词边界贯通 ＋ 修掉包装器注释里的自匹配示例。

**全量 lib 的第 4 次尝试**（分片模式 `nt_test_lib.sh --shards 12`，经 `launchctl submit`
脱离会话启动）：编译到 `neotrix-neobot` 时**作业随用户会话消亡**（服务器重启 ⇒ launchd
作业同样被回收，macOS 无 `setsid`）⇒ 仍**无全量绿证据**。⇒ 该项的唯一可靠出口是
**CI 的 test job**（已跑 `cargo test --lib -p neotrix`）或下一窗择内存空档用
`--shards` 跑（编译产物已留 1.7G）。TODO `full-lib-green-evidence` 已记此路径。

门禁终态（本次收尾实测）：锁审计 0 可疑 · molt **114 条** 0 违规 · 跨层 PASS 0 ·
技能契约 0 违规 / 71 合规 · 零消费者棘轮 1287 rc=0 · 五个探针 selftest 全 rc=0 ·
CI YAML 合法（149 steps）· 我方 24 个提交全在 HEAD 链 · **未 push**（远端仍只有
`main`/`gh-pages` 文档分支）。
