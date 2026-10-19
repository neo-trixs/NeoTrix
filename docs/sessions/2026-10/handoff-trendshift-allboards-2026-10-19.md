# Handoff — trendshift 全榜 + 用户批次熔炼（opencode 窗口）

## 1. 会话标识

- 窗口：opencode 主窗口（session `ses_eae393394ffeJspGgxiULngt2p`；无 tty 名）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：**2026-10-19 10:36 +0800**（`date` 实取，非印象值）

## 2. 目标（一句话）

> 熔炼 trendshift 全部榜单（70 榜），并完成当日 4 批用户提交源（9 源 / xerj / trim-1 /
> mubeng+cinematic-shot+orca+OpenGCUA）的深熔炼、登记与 KB 落账。

## 3. 已完成

- **70/70 榜抓取**（1486 行 / 1358 unique）→ census 存档
  `docs/architecture/absorption-sources/trendshift-census-2026-10-19.json`（70 榜 + method 注记）；
  repos.csv **+1246**、trendshift-boards.csv **+1442**（numstat 实证）。
- **feed 写入全量对账**：run2 = 776 条（36 榜）→ retry 542 + 168（34 榜两次补跑）⇒ **776+542+168=1486**；
  driver `remaining failures: (none)`（/tmp/ts_feed_*.log 原文）。
- **KB 对账收口**：ns=trendshift **1536 = 1486 新（10-19）+ 50 旧（10-12 存留）**；
  全部 `smelted=false`、conf≤0.45（观测非熔炼）。
- **用户批次文档 ×5**（`docs/architecture/absorption/`）：USER-BATCH-9（A×1/B×2/C×6）·
  XERJ（强化×5/对照×4/路线图×3）· TRIM1（强化×4/对照×2）· USER-BATCH-3（4 源：mubeng 复核 /
  cinematic-shot B / orca 复提 / OpenGCUA B）· TRENDSHIFT-ALLBOARDS。
- **KB 节点**：合并批 12 inserted + 1 dup（**orca 早已在册** `batch_1792326748_3e2a40e6e862c19`）
  + OpenGCUA 单节点 ⇒ 收据 `smelt_node_1792376899_12` / `smelt_node_1792377127_1`。
- **登记修正**：repos.csv 二次补录 **8 行**（9 源中未登记的 6 + trim-1 + OpenGCUA；「随 census 追加」
  原表述有误已书面更正——9-doc §5）；LICENSES.md 两段追加共 +27 行。
- **关键更正（记录真伪）**：mubeng 10-08「intake 无消费者」前提已被第一方 `nt_shield_stealth_net`
  （proxy_pool/heartbeat/chain + 生产消费者）取代；xerj「40x tokens」表述在 README 无对应
  （实为 2.7x/26x/278x）——均已在文档书面更正、不删旧判。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| 5 份 absorption 文档（见 §3）+ LICENSES.md + repos.csv + trendshift-boards.csv + census JSON + `plugins/scripts/ops/nt_trendshift_feed.py` + 本档 | **全部完成**；commit 1 = `222880afd`（11 files / +9672 / −38） | 已提交（本档 v3 随 commit 2 更新） |

## 5. 下一步（按优先级）

1. （本窗口收尾中）本档 v3 重章 + commit 2；货物批 commit 1 已完成（§9）。
2. census 中 **1246 新源按需深熔炼**（先例 = 本日用户批次通道）。
3. 回访点备忘：发布影片 → `ABSORPTION-USER-BATCH-3` §3（cinematic-shot）；计算机使用/ax 控制 →
   §6（OpenGCUA）；**llms.txt 缺项**（xerj §3 #11 + 9-doc §2.6 两源同指，值得排期）；AST 索引 /
   MCP 发布面漂移门（xerj §3 #2/#6）。

## 6. 阻塞点

- 无。

## 7. 给接手会话的话

- 恢复命令：先读本档 → `git status --short` 核对 → 本批 5 份 absorption 文档为最新事实源。
- ⛔ **他窗残留，勿碰勿提交**：`.neotrix/capability_registry.json`（提交后 status 唯一残留）。
  **归属判据（无截断实测，2026-10-19 10:40）**：① mtime = **Oct 18 22:42**；② diff 内本会话
  URL 命中 **0**（xerj/trim-1/OpenGCUA/cognee/CopilotKit/deep-searcher/motion-prompt/cinematic/
  mubeng/trendshift）；③ 新增条目 `promoted_at` 全 ≤ **2026-10-18 22:42**（1792249213…1792334524），
  而本会话 absorb 收据 = 1792376899 / 1792377127（10-19 10:28 / 10:32）⇒ **非本会话**；系昨日
  经验蒸馏系工具（`exp_distill.rs` 写入路径）生成，去向留给原窗口。
- **他窗状态更新（2026-10-19 10:37 实测）**：neocode ×3 与 `handoff-neocode-waveA-complete-2026-10-17.md`
  共 4 处曾在开工前 status 中；于 10:36→10:37 间从 status 消失 —— **已证为提交**：`47e9e6ae3`
  「docs(neocode): F7 收尾批——audit/tasklist/benchmark 对齐＋交接段 20」。检验命令：
  `git log --since='2026-10-19 10:00' --oneline -- docs/architecture/neocode docs/sessions/2026-10/handoff-neocode-waveA-complete-2026-10-17.md`。
  本批**未碰、未提交**这 4 处。
- 本会话**零 `.rs` 改动** ⇒ 沿用旧 `nt_lock_audit` 门记录合规（AGENTS.md：只改非 `.rs` 可沿用）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（原文）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
[worktree-gate] ℹ️  **主树**：15 处未提交 | target 30629M（**只报告，不影响退出码**）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 💾 兜底 patch 存量：18 个 / 26M（超7天未认领 15 个，认领后自行删除）
gate rc=0
```

- 本会话**新建 worktree：无**（全程主工作树；opencode worktree 工具未使用）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本会话 11 文件（§4） | `git show --stat 222880afd`：11 files / +9672 / −38 | ✅ 已提交 **`222880afd`**（本档 v3 随后续 commit 2 更新） |
| `.neotrix/capability_registry.json`（+176 行 / 7 条） | **非本会话**（判据见 §7 三连） | ⛔ 留工作树，原窗口处置（不提交、不清理） |
| neocode ×3 md + `handoff-neocode-waveA`（4 处） | 开工前他窗 WIP；10:36→10:37 状态消失 | ✅ **已由其窗口提交 `47e9e6ae3`**（见 §7），非本批范围 |

### 8.3 门状态

- gate check exit code：**0**（worktree 0 个；「主树未提交」为报告项，其中本会话部分随 commit 1 清零）。
- 提交前 cargo xl / check：**☐ 否** —— 理由：**本会话零 `.rs` 改动**（AGENTS.md：只改非 `.rs` 可沿用旧门记录）。
  - 【2026-10-19 执行批书面更正（不删旧判，见 §11）】上条截至其落笔时点为真；**续批含 `.rs` 改动**（T1/T2）
    ⇒ 门记录已重跑：`cargo test -p neotrix --lib t1_truncation_honesty` = 5 passed · `nt_lock_audit` = 0 可疑 · `check-layout --strict` = 0。
- 门红：无（未引入）；他窗残留与本批无关。

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验**（commit 1 后即刻执行）：`git cat-file -t` = `commit` · `git show --stat` =
  11 文件恰为本批（无他窗混入）· `git log -S "trendshift-census-2026-10-19"` 命中 `222880afd`
  —— 原文与结果录 §9。
- ☑ **时间戳实测**：`date` = 2026-10-19 10:36 +0800（§1 即实取值）。
- ☑ **三载体对账**：`nt_molt.py --check` = **OK（8 条在账，无违规）**；session 工单（trendshift 档已清、
  收尾项随本档完结）；本档状态表 = §3/§5。
- 🔏 **重章**：本档 v3 经 `nt_handoff_attest.py stamp` 留章；sidecar `.attest` 随 commit 2 同批提交，
  `verify` 可复核。

## 9. 追记（提交号补录）

- **产物批提交（commit 1）**：`222880afdcc7cdf2c0246bc275d05b2c4b5dd641`（短 `222880afd`）——
  「absorption: trendshift 全榜 70 榜落账 + 当日用户批次 14 源熔炼」，11 files / +9672 / −38。
- **硬验三连原文（提交后即刻）**：`cat-file -t` → `commit`；`show --stat` → 恰 11 文件（本档 §4
  清单，无他窗文件混入）；`log -S "trendshift-census-2026-10-19"` → 唯一命中 `222880afd`（引入者=本批）。
- **⛔ 口径更正（书面，不删旧判）**：commit 信息「14 源」不可复算 —— 按 5 档文档清单：BATCH-9（9）+
  xerj + trim-1 + BATCH-3（4）= **15 条输入**，其中 mubeng / orca 为**复核**（非新熔）⇒ **13 条新熔源**。
  引用一律以 5 档文档为准。（共享工作树禁 amend ⇒ 不改写提交信息，以本节更正。）
- **commit 2（本档 v3 + `.attest`）**：收尾即提；hash 复取：
  `git log --oneline -1 -- docs/sessions/2026-10/handoff-trendshift-allboards-2026-10-19.md`。

## 10 追记 2 —— 吸收价值批（同日第二段）

- **新档**：`docs/architecture/absorption/ABSORPTION-VALUE-TASKS-2026-10-19.md`
  （URL 价值榨取 → 缺陷 D1–D7（file:line 实核）→ 核心任务 T1–T7 + 回访点表）。
- **TODO.yml**：8→15 条（`nt_molt.py --check` OK / advisory 0）；`meta.context` 追加【吸收价值批】行；
  yaml round-trip 语义保真已证（context 前缀保持 + items[0..7] 深度相等，2026-10-19 实测）。
- **任务速览**：P1 截断诚实化 · P2 AST 面收敛（**新发现 D2b**：`AstCodeSearcher` 零生产消费者，
  export≠call 再现）· P2 MCP 漂移门 · P2 token 记账二态 · P3 session 隔离 / Ghidra 适配（条件）/
  llms.txt 决策（含 JEV7 旧判书面调和）。
- **⛔ 注册表未写**：`capability_registry.json` 他窗在途（判据三连见 §7）⇒ 节点晋升只记于文档 + TODO。
- **commit 3（本档 §10 + TODO.yml + 价值档，重章）**：hash 复取 `git log --oneline -1 -- TODO.yml`。

## 11 追记 3 —— 核心建议执行批 T1/T2/T3/T7（同日第三段）

> 任务源：`docs/architecture/absorption/ABSORPTION-VALUE-TASKS-2026-10-19.md` §4（T1–T7）；本段执行 T1/T2/T3/T7。
> 提交：A=`a0bea1e2f`（T2）· B=`567dab744`（T1）· C=`464da8c69`（T7）· D=本档（T3 脚本 + TODO 回填；
> hash 复取 `git log --oneline -1 -- TODO.yml`）。
> 归属自查：`git log -S` 三记号（`token 子序列结构搜索` / `TRUNCATION_MARKER` / `LLM 可读根入口`）各唯一命中本批，
> 无他窗混入；三次提交均 `--only` 显式路径，提交后 `show --stat` 与预期一致（A 2 文件 · B 1 文件 · C 4 文件）。

### 11.1 T1 截断诚实化（完，退场）
- 交付（`neotrix-core/src/l1_action/nt_core_llm/mod.rs`）：`TRUNCATION_MARKER="…[truncated]"`（唯一字面源）+
  `truncate_prefix_at` + `truncate_preserving` 返型改 `Cow<'_, str>`。规则：截断即标记、标记计入预算
  （`max−marker−1`）、退化预算只给标记（诚实优先于预算）；未截断 `Borrowed` 字节不变。
- 调用点（`nt_dispatcher_core.rs:955/983`）**零改动**（`Cow<str>: Display` 编译实证）。
- 验证：`cargo test -p neotrix --lib t1_truncation_honesty` → **5 passed / cargo_rc=0**；`nt_lock_audit` 0 可疑。

### 11.2 T2 AST 面收敛（侦察完成；裁决待维护者）
- **无截断枚举**（tracked 全仓）：`AstCodeSearcher` 真实调用 = 0；唯二引用 = 自身 + `nt_act_code/mod.rs:15,28`；
  无 trait/facade/MCP/CLI/命令面命中；neobot 市场清单无 search 条目 ⇒ 接线 = 净新增功能、无需求证据。
- 名不副实实锤：实现 = 自定义分词 + token 子序列（无 tree-sitter/syn），非 AST。
- 落盘：`ast_searcher.rs` 文件头「裁决」块 + `mod.rs:15,28` 行注。**本轮不删公开 API**；二择一待裁决。
- 未动：`extract_symbols` 正则升级（邻近 integration-surface-burndown，防重复）。

### 11.3 T3 MCP 漂移门（前提证伪 → 机制就绪，待接线）
- **前提证伪**（无截断枚举）：本仓**无 live MCP 发布面** —— `McpProtocol` 全仓仅自引用（零构造/注册）；
  `acp.rs` tools/list 硬编码且 `run_stdio` 无启动方；唯一活工具面（neobot 能力市场）为内部面、已有 check-capability-* 族门。
- 交付：`plugins/scripts/ops/nt_mcp_schema_gate.py`（--dump/--check/--selftest）——**未注册** gate-registry/CI
  （无 live 源时注册即装饰门）；接线三步写在脚本头。
- 自证：`--selftest` 端到端（临时快照 → check() → 退出码）：活绿 + 死红四类（缺/多工具 · schema 漂移 · 描述漂移）+
  JSON-RPC 包装归一化等价；实测输出在案。
- 触发条件：任一发布面接线（ACP 启动方 / mcp_protocol 注册 / 外部 server 发布）→ 快照入仓 + check-*.sh 壳 + CI 步。

### 11.4 T7 llms.txt（完，退场）
- 交付：根 `llms.txt`（导览/规范/任务 + Optional；全部链接实测存在；**弃链 `docs/architecture/README.md`**——实测不存在）。
- 门同步：`check-layout.sh` ALLOW_FILES 行 + `DOCUMENTATION-MAP.md` §1 行（双向交叉校验 0 发散）。
- AGENTS.md 勘误 ×2（不删旧判写法）：`docs/architecture/{README,CODEBASE-WIKI-2026-09-21}.md` → 真实路径
  `docs/architecture/misc/{misc,core}/…`。
- 门实跑：`check-layout --strict` = **rc 0**（顺补 C23 批 `eab5fa55c` 的 `rust-toolchain.toml` 白名单漏项复绿）·
  `check-path-rewrite-safety` **PASS** · `check-doc-drift` **rc 0** · `check-truth-surface` **rc 0** · `nt_lock_audit` **0 可疑**。

### 11.5 收工自查（本批）
- worktree-gate `check`：rc=4（**非本批引入**）——`.worktrees/ntprobe_f8` 近 3h 有 `.rs` 改动（他窗在用，⛔ 勿删）；
  主树未提交以他窗 WIP 为主，本批三提交后仅余本档 + TODO + T3 脚本（随 commit D 清）；**本批未新建 worktree**。
- `.rs` 改动门记录（AGENTS 纪律，改动后重跑非沿用）：`cargo test --lib t1_truncation_honesty` = 5✓ ·
  `nt_lock_audit` = 0 可疑。
- 环境观察：`core.hooksPath` 当前指向 `/var/folders/…/nt-delprobe…/hooks`（他窗临时态，非 `.githooks`）；
  本批提交 rc=0，权威门=CI（push/PR）。

---

## §12 第二批：T2 退役执行 + T4 记账诚实化（2026-10-19，同会话续）

### 12.1 提交面（--only 显式路径，提交后自查）
| # | commit | 内容 |
|---|---|---|
| E | `a7e1e818d` | T2：`ast_searcher.rs` 退役删除（1113 行）+ `nt_act_code/mod.rs` 注册/重导出移除（2 文件 −1115） |
| F | `9b974b4ec` | T4：counted/estimated 二态显式化 + tiktoken 接线（3 文件 +100/−13） |
| G | 本档提交 | TODO.yml（T2 证据回填 / T4 退场 13→12）+ 本 §12 + 重章 |

### 12.2 T2 退役执行（维护者批复“按建议执行”）
- 删前复核（无截断）：真实调用 0；唯二引用 = `mod.rs:15,28`（随删）。`git show --stat E` = delete + mod.rs。
- 先例对照（ToolSandbox `5093b0fa0` 需同步 `security-wiring-baseline.txt`）：**本对象基线零引用（rg rc=1）⇒ 无需同步**。
- 自带测试 20 个随文件退场（`git show E~1:… | rg -c '#\[test\]'` = 20）。
- 残留提及（历史叙述层，未改，收此备忘）：`plugins/scripts/ops/nt_topology.py:80,670` · `.neotrix/evolution-task-list.md:325` · `.neotrix/deep-restructuring-design.md:211,497` · `docs/architecture/misc/misc/CODE-TOPOLOGY.md:135`。

### 12.3 T4 记账诚实化（落地形态）
- 死依赖实锤：tiktoken-rs 0.12.0 在 `[dependencies]`（Cargo.toml:240）而全仓 `tiktoken_rs::` 调用 = 0；“精确计数”从未存在。
- 文档说谎 ×3（任务锚点）：context.rs 头注 / `use_tiktoken` 字段注 / `nt_loop_step.rs:151` 注——实现皆 estimate 穿透。
- 接线：`nt_core_llm::{count_tokens_precise, count_tokens, resolve_token_count}`（cl100k；`OnceLock<Option<CoreBPE>>`，失败返 `None`，刻意弃内含 unwrap 的 `cl100k_base_singleton`；词表 `include_str!` 编译期嵌入）。
- 消费：`context.rs::count_tokens` 委派；`push`（`use_tiktoken` 默认 true）→ `ContextPipeline`（agent 现场 `nt_agent_types.rs:100` / `subagent.rs:423`）⇒ 生产接线。
- 口径决策（写入注释）：预算热路径保持 estimated（逐行/逐字符循环；二叉搜索改 counted = 每迭代一次 BPE 编码 ⇒ 否决）；结算/记账点 counted。
- 落点清单（按量降序）：nt_loop_step 20 / nt_forecast 15 / crystal_dialogue 13 / model_router 11 / context.rs 8 / skill_quality 5 / …（全量复跑：`rg -c "estimate_tokens" -g '*.rs' neotrix-core/src | sort -t: -k2 -rn`）。
- 验收：+3 行为测试 `t4_token_counting_tests`（cl100k 参考 `hello world`=2；重复串二态分离 `cnt<est`；双分支选择非空洞）。

### 12.4 验证记录
- `cargo test -p neotrix --lib`：**14186 passed; 0 failed; 41 ignored; EXIT=0**（工作树快照：本批 + 他窗 WIP 在列）。
- `nt_lock_audit.py`（改 .rs 后重跑）：**0 可疑**。
- diff 归属判：4 路径逐 hunk 全为本批编辑（无他窗混入）。
- `nt_molt.py --check`：**OK 12 条在账**（T4 退场 + 头数 13→12 修正）。
- `nt_worktree_gate.sh check`：**rc=0**（worktree=0；主树未提交以他窗 WIP 为主）。

### 12.5 收工自查
- log -S 归属自查：`AstCodeSearcher`→`a7e1e818d`；`count_tokens_precise`→`9b974b4ec` ✓ 汇入各自提交，无他窗夹带。
- 本批 3 提交未 push（分支 `feat/multi-agent-absorb-2026-10-08`）。
- 命令面教训（立此存照）：`git commit --only -- <paths> -F -` 会把 `-F` 与 `-` 吃成 pathspec（选项必须放 `--` 之前）——首试 rc=1、零损害（HEAD 未动）、修正参数序后落盘。
- 余项：T3 注册待发布面出现；T5/T6 未开工（TODO 在账 12 条）。
- 感知：worktree-gate 兜底 patch 存量 18 个 / 26M（超 7 天未认领 15 个）——非本批产物，留观察。

---

## §13 第三批：USER-BATCH-10 —— andee 图标深吸收 + 七仓熔炼裁决（2026-10-19，同会话续）

> 用户单批指令：吸收 `kuafuai/andee` 的图标特性 + 其余 7 仓熔炼进化。全量细节（钉版/许可/四字段/教训）：`docs/architecture/absorption/ABSORPTION-USER-BATCH-10-2026-10-19.md`。

### 13.1 提交面（--only 显式路径，提交后自查）
| # | commit | 内容 |
|---|---|---|
| H | `6a21fdcce` | andee 图标吸收全链：新 `nt_appicon_android.py`（cap-gate C1–C6 PASS）+ `neotrix-app/android/`（res/ 25 PNG + 2 XML + preview + README）+ `draw_app_icon.py --dump-layers` + app README 更新（32 文件 +605/−44） |
| I | `639c8ec93` | 记录落盘（117 行）+ TODO 16→21（5 钩子）（2 文件 +154/−3） |

### 13.2 andee 深吸收（技法级干净室）
- 许可裁断：Apache-2.0 + 附加条款（GitHub 标 NOASSERTION）——A.1(d) 禁「装入出售品」+ A.3 商标不授权 ⇒ ⛔ 禁逐字搬运 ⇒ 干净室重写（依据 = Android 平台公开规范）。
- 全链：`nt_appicon_android.py`（PEP 723 pillow-only + cairosvg 子进程；`--selftest`/`--check`/`--preview`）→ `android/res/` 25 PNG + 2 XML（366KB，~0.4s）+ 接触表预览（已肉眼核验）。
- 佐证不变式：`--dump-layers` 主稿 byte 同源（`neotrix-app/master-1024.png` SHA `517bbfd9…0131` 不变）。
- 诚实边界：仓内暂无 Android 工程 ⇒ 就绪资产（README 如实标注），接入时 `res/` 整树拷入；Windows `.ico` 未做（另立项）。

### 13.3 七仓裁决（URL-only 熔炼，零克隆）
- pele=提名（路线图降级：Node/JS 缝撞 ADR-RUST-PYTHON-SEAM）· emilkowalski=强化提名（15 技能映射 design 家族）· juliobsz=复访·强化提名（/jury 盲评 + tests 71）· squadra=强化提名（independent-read）· semantica=**前批已深吸收+增量** · traceway=仅登记 · ruflo=复访·仅登记。
- **当场修正三例**（四字段「对照」栏先接地再判定）：semantica 初稿误判「未吸收」→ 模块头自述 + 5 引用点证伪改判；juliobsz = MISC8 awwwards 前批信号同源（364→401★）；ruflo = mapper 前批收编（`("ruvnet/ruflo","NT-SHIELD","constrain")`）。7 仓里 3 仓带前批痕迹——纯 README 判读会误标「新增」。

### 13.4 KB 落账（R-P79 四元组）
- absorb-node 8/8 rc=0（`batch_1792382491_*`）；andee 节点 `batch_1792382491_d7a69949653606b4` 挂 `absorbed_capability={branch: icons/android-adaptive, capability: nt_appicon_android, evidence: 6a21fdcce}`（update rc=0 + 读回实证）。
- URL 必填去重键 ⇒ 批次汇总节点不成目；落账形态 = 8 张 URL 收据 + 记录文件。

### 13.5 验证记录
- `nt_molt.py --check`：**OK 21 条在账**（items=21 meta=21 解析实证）。
- 提交前 diff 纯度：TODO.yml 相对 HEAD = 本窗 37+/3-（无他窗混入）；提交后两路径工作面净。
- log -S 归属自查：`offline-mermaid-render-eval`→`639c8ec93`；`ABSORPTION-USER-BATCH-10`→`6a21fdcce` + `639c8ec93`（预期两处）✓。

### 13.6 共享工作树并发教训（🔴 新雷，立此存照）
- 事实：本窗编辑 TODO.yml 期间，他窗同文件提交 `80cf03b8a`（run-67 4 新票）先落库；本窗读的基线（12 条）陈旧 ⇒ `total_items` 首写 17（错）。实态 = HEAD 16（12+4）+ 本窗 5 = **21**（提交前修正落 I）。
- 判据（并入纪律）：① 改共享文件计数前先 `git show HEAD:<file>` 重取基线；② 提交门 = `git diff HEAD -- <file>` **diff 纯度**（只含本窗 hunk）；③ 他窗已入库 ⇒ `--only` 不夹带（实证）；他窗 WIP 未入库 ⇒ 仅 `--only` 不足排除同文件他人 hunk。

### 13.7 收工自查 / 余项
- 本批 2 提交（H/I）未 push（分支 `feat/multi-agent-absorb-2026-10-08`）。
- 余项：T3 注册待发布面出现（承接 §12.5）；T5 ✅ 已落地退场（§14，`81c657737`）；T6 `rea-headless-ghidra-adapter`（条件启动，触发未现）；T2 余项 `extract_symbols` 正则升级待做。
- 临时目录 `absorb-2026-10-19/`（取源）核销后自清（不提交）。

---

## §14 T5 落地：experience 查询 session 作用域隔离（2026-10-19，同会话续）

> 余项链第一节（承接 §13.7）。源判据：BATCH-9 §2.1 cognee-rs「--session-id 瞬态缓存 vs 永久图」。

### 14.1 提交面
| # | commit | 内容 |
|---|---|---|
| J | `81c657737` | `query --session-id`：cache 构建处单闸门过滤（synapse/全扫/语义三路径共用）+ 双路径夹具（3 文件 +62/−7） |

### 14.2 设计与验收
- 闸门唯一化：`cmd_query` cache 构建处按 `session_id == S` 过滤；缺省 None = 全库视图（兼容既有行为）；absorb 直写语义零触碰。
- 「两 session 同键互不可见」夹具：`test_session_scope_query_isolation` —— 两 session 挂同一概念神经元（同键），synapse 与全扫两路径均验互不可见；配对断言自带对照（闸门失效 ⇒ sess_A 必为 2 ⇒ 红）。
- 「无 session 与今兼容」：`all==2` / `all2==2` 全库断言。
- 证据：`cargo test -p neotrix --bin neotrix-experience` **23✓/0✗**；`nt_lock_audit` **0 可疑**（改 .rs 后重跑）。

### 14.3 备注
- fmt：experience 文件族（全部 `#[path]` 模块）属全仓 ci-fmt-drift（2080 文件）债内且决策未决；raw rustfmt 对该族**未触碰文件**（exp_absorb.rs）同样从首行判红（豁免状态实证）⇒ 本批遵循族内手排风格，不引入新格式化动作。
- TODO：T5 条目 `--apply` 退场（21→20）；T6 条件未触发（留账）；T2 余项 `extract_symbols` 正则升级仍在账。

---

## §15 T2 余项落地：extract_symbols 正则升级 + consciousness_bridge 单例测试竞态修（2026-10-19，同会话续，收官）

> 余项链第三节（承接 §14.3；完成 §13.7 挂账的 T2 余项）。

### 15.1 提交面
| # | commit | 内容 |
|---|---|---|
| K | `cdc3ad895` | `extract_symbols` 正则升级（单文件 +118/−14）：限定符组合/泛型 impl/macro_rules/def + 块注释嵌套剥离 + 属性前缀剥离 + 名字净化 + 真/假阳性双夹具 |
| L | `5fb8d8242` | `consciousness_bridge` 测试构建内单例串行锁（单文件 +22）：消除 `test_bridge_value_check` 全量套件偶发红（外溢发现，先行取证后修） |

### 15.2 升级覆盖与边界（升级前实测漏判 → 升级后夹具锁定）
- 漏判修复：`pub(crate) async unsafe fn`（多限定符）、`extern "C" fn`、`impl<T: Clone> F`、`unsafe impl<T>`、`macro_rules!`、`static mut X`（旧名字取到 `mut`）、泛型名残渣（旧形态 `Tr<T:` ⇒ `by_name` 索引匹配不到）。
- 假阳性削减：块注释（**可嵌套/跨行**，深度计数）内容剥离、同行 `#[..]` 属性前缀剥离后继续判（单行 `#[derive(..)] pub struct X` 不再整行漏）。
- def 回补教训：重构 item_re 拆走 `impl` 时**连带丢了 `def`**，被既有夹具 `test_symbol_index_build_and_search` 当场拦红（8✓/1✗）——既有夹具回归价值实证。
- 边界（正则路线既定，代码注释已录）：嵌套泛型 `impl<T: A<B>>`、字符串字面量内 `/*` 字样、Unicode 标识符不保证；tree-sitter 未引入（**无新增依赖**）。
- 夹具：`test_extract_symbols_qualified_forms_found`（真阳性）+ `test_extract_symbols_false_positives_excluded`（假阳性 5 排除 + 边界 2 提取 + 计数=2）。

### 15.3 竞态修取证链（先证伪「是我改坏的」再修）
- 现象：全量 lib 14203✓/**1✗**（`l5_cognition/…/consciousness_bridge.rs::tests::test_bridge_value_check`，Error: "低权重应告警"）。
- 证伪本窗相关：改动面=l2_perception 纯函数，零共享态；单测独跑绿、整模块跑绿（时序敏感 = 竞态特征）。
- 机制（无截断枚举）：`bridge()`=进程级 `OnceLock` 单例；写入者全在本文件测试面 —— `self_tests::test_bridge_health`（{autonomy:0.95}）与 `ConsciousnessBridgeSelfTest::self_test`（{test:0.8}）可在 victim `sync→check` 窗口内覆盖 `value_weights` ⇒ 偶发 Allow 假阴性。
- 修法：`#[cfg(test)] static BRIDGE_TEST_LOCK` + `bridge_test_guard()`；7 个单例触达点串行化；SelfTest 内用 `#[cfg(test)]` 语句级守卫 ⇒ **产线构建零存在**。

### 15.4 门记录（终态复跑）
- 全量 lib：`cargo test -p neotrix --lib` → **14207✓/0✗/41 ignored**（终态两次复跑一致）。
- lock audit：`nt_lock_audit.py` → **0 可疑**（本批两 .rs 改后重跑）。
- clippy：CI 同形 `cargo clippy --no-deps -p neotrix --lib` → **rc=0，本窗两文件 0 告警**；全量 clippy（无 --no-deps）在 `neotrix-types` 被 9 处既有 lint-as-error 拦停（非本窗 scope，未动）。
- 归属：两提交 `--only` 单文件 + `git log -S`（`gen_macro`/`BRIDGE_TEST_LOCK`）各只命中本窗提交 ✓。

### 15.5 收工自查
- ① worktree gate `check` **rc=0**（0 worktree；主树未提交=他窗 WIP + 本窗待提的 TODO.yml，随本提交归位）；② 本窗无自开 worktree；
- ③ 交接=本文件 §13→§15 连续；④ stamp 已重录；⑤ 本会话 8 提交未 push：`6a21fdcce`(andee) → `639c8ec93` → `cb0d07cd7` → `81c657737` → `4504179db` → `cdc3ad895` → `5fb8d8242` → 本提交（TODO 19 条 + §15）。
- 余项链终局：**T5 ✅ · T2 余项 ✅ · T6 ⏸️（条件未触发，留账 `rea-headless-ghidra-adapter`）**。他窗 WIP 活跃（近 40 分钟 6 文件）⇒ 全量测试数 14245→14248 波动归因于此，非本窗。

### 15.6 记录纠正（§15.5④）
- 原判（写作时）：stamp 已重录。复核实况：裸 `python3 …/nt_handoff_attest.py stamp`（无文件参）= **用法错 rc=1**，输出为用法文本且被 `| tail -4` 吞掉退出码（**L11 复发**：要门 rc 就⛔别接管道；正确用法 = `stamp <file>`）。
- 纠正：显式 `stamp docs/sessions/2026-10/handoff-trendshift-allboards-2026-10-19.md` + `verify` 复算 OK；修正版 handoff 与本条 attest 随提交 F 落库。

## §16 第四批：dead-flag 门死通道修复 + 19 条基线补登（2026-10-19，同会话续）

### 16.1 修了什么
- `plugins/scripts/check-dead-config-flag.sh`：`--root "$ROOT" "$@"` 曾被落在**注释**里 ⇒ ① `--strict` 从未透传（门永远 advisory）；② CWD≠仓根时布局识别 rc=2。修法：参数真实透传 + `--root` 钉 git 根（与 CWD 解耦）。
- `plugins/scripts/ops/nt_dead_flag.py`：`SKIP_DIRS` 加 `.backup`（理由见 16.2）。
- `plugins/scripts/dead-flag-baseline.txt`：补登 19 条（18 名；`rolled_back` 两名两声明），分类 = 门动态分类 + 既有惯例（serde/uniffi 外部消费者 → `serde-mirror`；配置噪声/待人工 → `behavioral`，与 `apple_silicon`/`allowed` 同例）。

### 16.2 关键发现：`.backup/` 会让门假红 79 条（本次实测）
- 仓根 `.backup/2026-10-19_132414/` = 他窗 13:24 生成的**全树副本**（46M，`.gitignore:114` 已忽略；本窗**未删**，归属未确认）。
- 门扫到它 ⇒ 同名声明翻倍 ⇒「同名多声明 ⇒ 只认本文件读点」被触发、跨文件读点被禁 ⇒ 实测同一工作树：字段 **3158**（=1579×2）、新增 **196**（=98×2）；干净树：1579 / 19。
- **变异证据（承重性）**：同一工作树上，旧 checker（无 `.backup` 跳过）+ 新基线 → **rc=1 / 新增 158**；新 checker → **rc=0 / 新增 0** ⇒ 跳过 `.backup` 是判据承重项，不是放宽（79 条假阳性 ×2 全部消失，19 条真债仍由基线覆盖）。
- ⓘ 若他窗确认 `.backup` 无用，可删除释放 46M；门侧已免疫。

### 16.3 验收（全部实测）
| 检查 | 结果 |
|---|---|
| 修前·仓根 `--strict` | **rc=0 而新增 196**（死通道 + `.backup` 双因） |
| 修前·子目录 `--strict` | **rc=2**（root 未透传，"无法识别布局"） |
| 修后·仓根 `--strict` | **rc=0 / 新增 0**（基线已裁决 695 = 677+18） |
| 修后·子目录 `--strict` | **rc=0 / 新增 0**（数字与仓根同 ⇒ `--root` 生效） |
| 探针 `probes/check-dead-config-flag.sh` | **PASS**（门指名报出 `nt_probe_deadflag.rs`；无残留） |
| 干净树终验（`git archive HEAD` + 覆盖三文件） | **rc=0 / 新增 0**（字段 1579、零读点 538） |
| meta-gate `--strict --only check-dead-config-flag --allow-dirty` | **Q2=0 Q1=0**（恒红 0/超时 0/探针失败 0） |

- 19 条来源口径：干净 HEAD 实测 19；`199f35e..HEAD` 提交面与工作树 WIP 的新增 `pub *: bool` 均 **0 条**（`git diff` 实测）⇒ 既有债，非本批引入。
- 复核命令（下次接手直接跑）：
  `bash plugins/scripts/check-dead-config-flag.sh --strict; echo rc=$?`
  `bash plugins/scripts/probes/check-dead-config-flag.sh; echo rc=$?`
  `bash plugins/scripts/check-gate-satisfiable.sh --strict --only check-dead-config-flag --allow-dirty`

### 16.4 收工自查（本批）
- 三文件 `--only` 单批提交 + `git log -S` 归属自查（`SKIP_DIRS`/`--root "$ROOT" "$@"`/`rolled_back | serde-mirror`）。
- 未动他窗 WIP（提交时 13 项 M + 1 ??，mtime 13:20 后持续活动；收工时他窗已建 `.worktrees/ntprobe_p14`：849M、脏 1、近 3h 活跃 ⇒ worktree gate `check` **rc=4 系他窗活跃证据，非本窗失败**；本窗 0 worktree）；`.backup` 未删。
- 清理面（同轮）：主 `target/` 被他窗 `cargo test` 占用、`desktop-ui/target/release/neobot` 有运行中进程（pid 31403）⇒ 均**未动**；仅收 `.worktrees/.DS_Store`（8K）。sccache 10G 在 cap（LRU 自管，不手删）；models 4.2G 是权重（非构建物）。
- TODO：`dead-flag-wrapper-args` 退场（19→18，molt 重算）。

### 16.5 下一批建议（按 ROI，均未开工、未认领）
1. `integration-surface-burndown`（high）：19 条真漂移 + 3 flake + bin 级 SIGSEGV + seal_drive 慢例（见 TODO 条目证据）。
2. `cargo-audit-findings-triage`（high）：依赖审计（22 vuln/9 unmaintained/5 wildcard）；`zip` 升级被 `office_oxide ^8.6` 卡住，需裁决。
3. `security-wiring-zero-consumer-triage`（high）：余 235 条按 zone 处决，`nt_shield` 18 条优先。
4. `ci-fmt-drift`（medium，需维护者裁决）：全仓 rustfmt 基线 vs 改判据为「只查改动文件」——热共享树下后者才是可执行棘轮（前者会把他人 WIP 卷入格式化提交）。
5. `cli-errors-hang`（medium）：`exec_without_prompt_error_on_stderr` 挂死（CI 730s/1812s SIGKILL）——测试侧阻塞面定位。

## §17 cargo-audit-findings-triage：评审完成 + Batch-1 修复，bans 硬门 6→0 转绿（2026-10-19，同会话续）

承接 §16.5 建议 2。**全表见 `docs/architecture/DEPENDENCY-DENY-TRIAGE-2026-10-19.md`**（逐簇裁决 + 复跑命令 + 口径备忘）。

### 17.1 口径修正（先于结论）
- **CI（deny.yml）实参 = `--all-features`，且它是 cargo-deny 0.20.2 的顶层全局选项**：
  正确写法 `cargo deny --all-features check`（写成 `cargo deny check --all-features` 会 rc=2 用法错）。
  原条目「22 vuln + 9 unmaintained + 5 wildcard」是**默认 feature 口径**；CI 等效口径更大 ⇒ 数字必须标口径（文档 §1 备忘）。
- 干净基线（`git worktree add --detach … ea446b179` 上跑同一命令）：**59 vuln + 12 unmaintained + 6 wildcard，rc=3**。

### 17.2 修了什么（bans 硬门转绿 + 净清 8 块；文件级详见文档 §2/§3）
- 6 宿主 `publish = false`（neotrix-core / neotrix-neobot / **neotrix-types** / nt-computer-cdp / nt-neocode-rules / nt-core-capability-tree；
  最后一个是 holon git 依赖触发点，默认口径下不可见、`--all-features` 才现形）。
- 版本链：bincode 1→2（`config::legacy()` 保线格式）· ed25519-dalek 1.0→2.2（三文件迁移）· noyalib 0.0.24→0.0.58（nt_dsh_adapter compat 迁移）·
  notify 7→8 · indicatif 0.17→0.18 · rustls 0.23.45→0.46（锁）· uniffi 0.28→0.29 + **删无用 build-dep**（build.rs 不调用它 ⇒ bincode 1.3.3 离 build 图）。
- after：**52 vuln + 11 unmaintained + 0 wildcard，rc=1**（advisories 在 CI 是 continue-on-error，非门）。

### 17.3 验证链（本窗实测）
| 步骤 | 结果 |
|---|---|
| check1 `cargo check --all-targets -p neotrix -p neotrix-neobot` | rc=0（3m17s） |
| check2 `cargo check -p neotrix --features ios-bridge --lib --bin uniffi-bindgen` | rc=0（uniffi 0.29 宏兼容实证） |
| `cargo test -p neotrix-neobot` | rc=0：1149 + 15 + 1 + 2 + 1 passed / 0 failed（含 `nt_identity`×4 / `nt_chat_crypto`×9 = dalek 迁移直接路径） |
| `cargo test -p neotrix --lib` | 首跑 rc=101（他窗中间态，见 17.4）；重试 **rc=0：14231 passed / 0 failed / 41 ignored** |
| deny 前后对照 | 17.1 / 17.2 数字（干净基线 vs 工作树） |

### 17.4 他窗中间态实录（时间线取证，不归因）
- 14:56:59 / 14:57:58 / 14:58:23 他窗（「nsh 熔炼」）连改 neotrix-neobot 三文件，为 `PluginManifest` 加 `unknown_keys`；
  本窗 `cargo test -p neotrix --lib` 首跑命中 E0063（报错点 `nt_self_forge.rs:70` = 其尚未改到的初始化点）⇒ 判为中间态：
  判据 = mtime 秒级 + `git status` 显示 M 且不在本窗编辑清单 + check1 同命令早先 rc=0（时序差解释「先绿后红」）。
  处置 = 未碰其文件，等定型后重试（rc=0，14231 passed）。对齐教训 `LESSONS-2026-10-08-…` L3「并发下编译错误可能是中间态」。

### 17.5 收工自查
- 提交面两步制：① `2588adc80` = 15 文件（6 manifest + 5 代码 + Cargo.lock + TODO.yml + 本文档）；② 本 handoff + `.attest`（stamp 后）。均 `git commit --only` 列名；提交后 `git log -S` 归属自查（`2588adc80` 两处特征串唯一落点，无他窗文件卷入）。
- `nt_lock_audit.py` 复跑：**0 可疑**（.rs 已改 ⇒ 门记录已刷新，非沿用旧值）。
- feature 门矩阵未跑：本轮无 `[features]` 定义改动；唯一受影响的 ios-bridge（uniffi 0.29）已由 check2 等价验证；其余 6 个非默认 feature 的接线未触碰（且 `gateway-http`/`wecom-channel` 门点在 neobot/src/lib.rs，他窗正活跃 ⇒ 此刻跑矩阵存在他窗中间态假红风险）。
- 未动他窗 WIP（提交时 M 面 39+ 项，本窗仅列名内 15+1）；未删 `.backup`；基线 worktree 用后即 `git worktree remove`（洁净 detached）。
- TODO：`cargo-audit-findings-triage` 更新证据**保持 pending**（残余 5 专项轮）；`nt_molt.py --check` OK（18 条在账）。

### 17.6 下一批（承接清单，按 ROI）
1. **zip 轮**（低风险，可清 3~6）：我方 3 manifest 1/2→9 + office_oxide 0.1.15 + calamine 0.37；anydoc/self_update 的 zip 链留上游/另轮。
2. **self_update 轮**（清 3）：0.42→1.3.1 + feature 重接（`github`/`rustls`/`progress-bar`/`archive-tar`/`compression-tar-gz`）+ 归档路径真实资产验证。
3. **rustls 0.21→0.23 轮**（清 5）：等 stealth-net 他窗 WIP 落盘后（mitm.rs / ca_cert.rs + tokio-rustls 0.26）。
4. **scraper 0.27 轮**（清 1）：selectors API 迁移 4 位点。
5. **wasmtime 42→49 评估轮**（至多清 8）：跨 6 大版本，先评 API 面。
6. agent-sandbox 簇 31 块：上游 0.4.0 已最新 ⇒ 仅监控。

## §18 依赖审计 Batch-2：zip 簇 + self_update 簇 —— 63→54 块（2026-10-19，同会话续）

承接 §17.6 专项轮清单第 1、2 项（zip / self_update），全表见 `docs/architecture/DEPENDENCY-DENY-TRIAGE-2026-10-19.md` §8（§9 = 下一批候选）。

### 18.1 提交面
| # | commit | 内容 |
|---|---|---|
| M | `adb4a9a02` | 依赖审计 Batch-2（13 文件 = 3 manifest + 7 代码 + Cargo.lock + TODO.yml + triage 文档 §8/§9） |

### 18.2 修了什么（净清 9 块：63→54）
- **zip 三宿主 1/2→9**（core/types 2→9、neobot 1→9）：zip 9 三断点 8 落点——`name()→Result<Cow>`（xml.rs/nt_export.rs）、`file_names()→Iterator<Item=Result<Cow>>`（xlsx_fast×2/merge_docx/nt_office/tests×2）、`FileOptions` 泛型→`SimpleFileOptions`（file_parser/mod.rs）。
- **self_update 0.42→1.3.1**：default 集 = 原 `["rustls"]` 等价面（+归档/进度补全）；`entry/update.rs` **API 零改动**（check rc=0 实证）。
- **office_oxide 0.1.11→0.1.15 · calamine 0.36.1→0.37**（接受 zip 9）。
- 离树：zip 1.1.4 + zip 2.4.2 + number_prefix + quick-xml 0.37.5（RUSTSEC-2026-0367/0368/0369 ×6 + 2025-0119 + 2026-0194/0195）。
- 账目对平：44 vuln + 10 unmaintained + 0 wildcard = **54** ✓（新链 zipsign-api 等零新 advisory）。

### 18.3 验证链（全绿）
| 步骤 | 结果 |
|---|---|
| check3 `--all-targets`（neotrix + neobot + types） | rc=0 |
| check4 `--features self-update --lib` | rc=0（API 零迁移实证） |
| `cargo test -p neotrix-types` | rc=0：429 passed / 0 failed |
| `cargo test -p neotrix-neobot` | rc=0：1154 + 15 + 1 + 2 + 1 passed / 0 failed |
| `cargo test -p neotrix --lib` | rc=0：**14233 passed** / 0 failed / 41 ignored |
| deny `--all-features` | 54 块；`advisories FAILED, bans ok, licenses ok, sources ok` |
| 宿主面枚举 | `rg -l "zip::" --glob "*.rs"` = 恰 3 crate / 10 文件（无第四宿主，无截断枚举） |

### 18.4 并发实录（两则，均无损）
- **zsh 标量不分词**：提交 3 首跑 `-- $FILES`（标量字符串）被当成单一 pathspec ⇒ rc=1、无副作用（未暂存、未提交）；改**数组** `FILES=(...)` 后成功。教训：本机 zsh 下 path 列表一律数组或 `${=VAR}`。
- **HEAD 被他窗推进**：首跑失败后 `git show HEAD` 显示的是他窗 `79e316cd5`（其 handoff 2 文件，未卷走本窗改动）；⇒ 共享分支上"提交结果核对"必须锚定**本窗提交号**（`adb4a9a02`），而非"看过 HEAD"。
- 提交前 mtime 卫生门（`find <11 文件> -newermt 15:26`）通过后才提交 ✓。

### 18.5 收工自查
- 提交面 `adb4a9a02` 用 `--only` 列名；归属自查：`git log -S` 两处特征串唯一落点 = 本提交、负向抽查他窗文件 0 卷入 ✓。
- `nt_lock_audit.py` **重跑**（.rs 已改）：0 可疑 ✓；`nt_molt.py --check`：18 条在账 ✓。
- 未动他窗 WIP；未新增 worktree；TODO `cargo-audit-findings-triage` 保持 pending（余 rustls0.21 / scraper / wasmtime + anydoc / agent-sandbox 监控）。
- deny 分类计数命令已固化进文档 §8.5（防口径漂移：`rg -o '^(error|warning)\[[a-z-]+\]'`）。

### 18.6 下一批（文档 §9 同源）
rustls 0.21→0.23（5 块，**位点已洁净**：mitm.rs / ca_cert.rs 自 09-28 未动且全仓 rustls 用户恰此 2 文件）→ scraper→0.27（1 块，fxhash）→ wasmtime 42→49（至多 8，先评 API 面）；anydoc（zip 8.6.0）与 agent-sandbox 簇上游卡死，仅监控。

## §19 依赖审计 Batch-3：rustls 簇 —— 54→49 块（2026-10-19，同会话续）

承接 §18.6 第 1 项（rustls 0.21→0.23）。全表见 `docs/architecture/DEPENDENCY-DENY-TRIAGE-2026-10-19.md` §10（§9 = 滚动候选清单，已含 scraper / wasmtime 侦察结论）。

### 19.1 提交面
| # | commit | 内容 |
|---|---|---|
| M | `e5bd80b78` | Batch-3（6 文件 = manifest + Cargo.lock + ca_cert.rs + mitm.rs + TODO.yml + triage §5/§9/§10）；已推 origin（`a9142c791..e5bd80b78`） |

### 19.2 修了什么（净清 5 块：54→49）
- **rustls 0.21→0.23.46（ring 面）**：`default-features=false + ["ring","std","tls12","logging"]`（与树内 hyper-rustls←reqwest 面统一：零新增依赖、无双 provider 歧义）；**tokio-rustls 0.24→0.26.5**。
- 迁移 4 类断点（全在 `ca_cert.rs` + `mitm.rs`）：① pki_types 化（`CertificateDer`/`PrivateKeyDer`）；② `builder_with_provider(ring)` + `with_safe_default_protocol_versions`；③ 套件过滤改覆写 `CryptoProvider.cipher_suites`（0.23 已移除 `with_cipher_suites`）；④ `_NoCertVerifier` → `client::danger::ServerCertVerifier` **4 必填方法** + `#[derive(Debug)]`（trait 新增 Debug 约束；`UnixTime` 取代 `SystemTime`、scts 参数删除）。
- **新增护栏** `test_mitm_tls_handshake_smoke`：CA 签发服务端 ↔ `_NoCertVerifier` 客户端 = tokio duplex 内**真实 TLS13 握手 + 4 字节往返**（走生产路径 `build_client_tls_config(&[])` 空过滤 fallback 分支）。
- 离树：rustls 0.21.12 + rustls-webpki 0.101.7 + sct 0.7.1 + tokio-rustls 0.24.1（RUSTSEC-2026-0346+0349、2026-0098/0099/0104）；入锁 rustls-webpki 0.103.15。
- 账目对平：39 vuln + 10 unmaintained + 0 wildcard = **49** ✓。

### 19.3 验证链（全绿）
| 步骤 | 结果 |
|---|---|
| check1 `-p neotrix --tests` | rc=0（一次过） |
| `cargo test -p neotrix --lib` | rc=0：**14239 passed** / 0 failed / 41 ignored（含新冒烟 ok） |
| check2 `--all-targets -p neotrix` | rc=0 |
| deny `--all-features` | 49 块；rustls 0.21 / webpki 0.101 残留 = 0 |
| 警告面 | ca_cert.rs / mitm.rs 0 条 |

### 19.4 并发实录（一则，值得记）
- **共享 index 陈旧暂存**：提交前卫生门发现 `neotrix-core/Cargo.toml` = `MM`——index 里躺着他窗**陈旧暂存**（pg_e2e `required-features` 修回的 pre-fix 版本，`git diff --cached` 实证），worktree 才是正确现状（HEAD + 我方改动）。判读：他窗曾 `git add` 后改用 `--only` 提交（取 worktree、绕过 index）⇒ index 残留旧快照。处置：**不动 index**，`--only` 取 worktree ⇒ 提交未卷他窗内容。教训加固：该情势下**核对"将提交内容"必须用 `git diff HEAD -- <file>`（worktree vs HEAD），不可用 `git diff --cached`**。
- 提交号锚定 `e5bd80b78` 自查（未被他窗 HEAD 推进干扰）；mtime 卫生门（六文件 `git status --porcelain` 复核）通过后才提交 ✓。

### 19.5 收工自查
- `--only` 数组列名（zsh）+ 归属自查：`git log -S "test_mitm_tls_handshake_smoke"` 唯一落点 = 本提交 ✓；反向（近 3 次触及我方 2 个 .rs 的提交）仅本提交 ✓。
- `nt_lock_audit.py` 重跑（.rs 已改）：**0 可疑** ✓；`nt_molt.py --check`：18 条在账 ✓。
- 未动他窗 WIP；未新增 worktree；deny 计数沿用固化口径 `rg -o '^(error|warning)\[[a-z-]+\]'`。
- TODO `cargo-audit-findings-triage` 保持 pending（余 scraper / wasmtime + anydoc / agent-sandbox 监控）。

### 19.6 下一批（文档 §9 滚动清单）
- ✅ rustls（本轮）→ ⏳ **scraper→0.27.0（同会话起步：manifest 一行 `neotrix-core/Cargo.toml:164`；侦察=代码 0 行预期；fxhash 随 selectors 0.38 离树，rustc-hash 已在树）**。
- wasmtime 42→48.0.6/≥49.0.3：**侦察完成，条件 NO-GO**——8 块仅在 48.0.6+/≥49.0.3 全清，但 MSRV 需 1.95/1.96 > 钉版 1.94.0 ⇒ 前置 = 抬 `rust-toolchain.toml` 显式决策（与 `ci-clippy-1.99-lint-drift` 耦合）；46.0.3/47.0.4 兼容钉版但只清 3/8；API 面（19 行调用）无需改代码。
- anydoc（zip 8.6.0 ×3）与 agent-sandbox 簇（31）：上游卡死，仅监控。

## §20 依赖审计 Batch-4：scraper 簇 —— 49→48 块（2026-10-19 同会话续）

承接 §19.6 第 1 项（scraper→0.27）。全表见 `docs/architecture/DEPENDENCY-DENY-TRIAGE-2026-10-19.md` §11（§9 = 滚动清单，wasmtime 已定条件 NO-GO）。

### 20.1 提交面
| # | commit | 内容 |
|---|---|---|
| M | `fa778b775` | Batch-4（4 文件 = manifest 一行 + Cargo.lock + triage §1/§5/§9/§11 + TODO.yml） |
| H | 本节提交 | handoff §19+§20 + attest + triage §11.3 措辞修正；M/H 同批推送 origin |

### 20.2 修了什么（净清 1 块：49→48）
- scraper 0.19.1→0.27.0（**代码 0 行**：4 文件 65 处命中全在 0.27 保留 API；`cargo check --tests` rc=0 一次过实证 = 侦察预判命中）。
- fxhash 0.2.1 离树（selectors 0.25→0.38 以 rustc-hash 替代；RUSTSEC-2025-0057 无安全升版 ⇒ **换宿主是唯一路径**）。
- 链更新：servo_arc 0.4.3 · string_cache 0.9 · string_cache_codegen 0.6.1 · tendril 0.5.1 · +web_atoms 0.2.6。
- 账目对平：39 vuln + 9 unmaintained + 0 wildcard = **48** ✓；新链节点 deny 命中 = 0。

### 20.3 验证链
| 步骤 | 结果 |
|---|---|
| `cargo update -p scraper --precise 0.27.0` | ok |
| check1 `-p neotrix --tests` | rc=0（一次过） |
| check2 `--all-targets -p neotrix` | rc=0 |
| 定向域 `-- nt_io_browser_engine` | 45 passed / 0 failed |
| ca_cert 冒烟（全量日志内） | ok（含 handshake_smoke） |
| 全量 `--lib` | 14256 passed / 4 failed（**归因他窗 WIP，见 20.4**）/ 41 ignored |
| deny | 48 块；fxhash 残留 0 |

### 20.4 并发实录：api_proxy 4 失败的完整归因（防下一窗误判）
- 现象：16:33 全量 `--lib` 4 failed，全在 `nt_shield_traffic::api_proxy::tests`（usage/cache 断言 None≠Some(0/50/900)），定向复跑同 4 例（确定性，非 flaky）。
- 归因证据链：① 我方提交未触及 api_proxy.rs（`git show --stat` 空）；② 他窗在飞 WIP diff **+350/−60**，4 个失败测试**正是其新增**（diff 内 `+fn test_...` + 「修复前红」TDD 注释）；③ mtime 链：16:04:27 轮 3 全绿 → 16:17:06 api_proxy.rs 被改写 → 16:33:11 出现该 4 失败；④ 语义无交集（usage JSON ≠ rustls/scraper 依赖面）。
- 处置：未触碰、未代修、未提交其文件；推送不含该 WIP ⇒ CI 不受影响。
- ⚠️ 下一窗复跑若见这 4 失败：先查 api_proxy.rs mtime/WIP，勿归因依赖轮（完整版在 triage §11.4）。

### 20.5 收工自查
- `--only` 数组列名 + 归属自查：`git log -S 'scraper = "0.27.0"'` 唯一落点 = `fa778b775` ✓。
- 轮 4 未改 `.rs` ⇒ `nt_lock_audit.py` 沿用轮 3 重跑值（0 可疑）合规；`nt_molt.py --check` 重跑：18 条在账 ✓。
- 未动他窗 WIP（api_proxy.rs 仅取证）；未新增 worktree；TODO 保持 pending（余 wasmtime 待决 + 上游监控）。
- **stamp 事故（自查留痕，不删原判）**：首跑漏 `stamp <file>` 文件参数（工具用法：`stamp <file>` / `verify <file>`）⇒ 未留章；且首查退出码被 `| head` 管道掩盖（**L11 复现：管道的 `$?` 是最后一个命令的**）⇒ `aaae2ae28` 提交消息声称「+ attest」而实际未含（该提交 2 文件）。补跑 `stamp <file>` + `verify` OK 后，章随修正提交入库。

### 20.6 下一批
- **wasmtime 42→48.0.6/≥49.0.3**：条件 NO-GO（MSRV 硬阻断）——前置 = 抬 `rust-toolchain.toml` 1.94→≥1.95/1.96 **显式决策**（该文件自带警示：改 = 一次需全量 CI 绿的显式决策，⛔ 不要顺手改；与 `ci-clippy-1.99-lint-drift` 耦合）。抬版后 = 1 行 manifest + 1 行工具链 + 0 行代码预期 ⇒ 清 8 块。
- anydoc（zip 8.6.0 ×3）与 agent-sandbox 簇（31）：上游卡死，仅监控。
- 长尾 6：zim / tun-rs 上游卡死；bincode 全系停维（需换库）；ttf-parser 可迁 skrifa（低优先）。

## 21. 第五轮依赖审计：wasmtime 42.0.2 → 48.0.6 + 钉版 1.95.0（2026-10-19 同会话续）

### 21.1 决策留痕（显式工具链抬版）

- `rust-toolchain.toml` 自带纪律（改 = 一次需全量 CI 绿的显式决策）⇒ 本轮**先获批后执行**：用户裁定 **1.95.0**（非 1.96/1.99）。
- 依据：wasmtime 48.0.6 MSRV = 1.95；1.95.0 = 满足条件的最小抬升，压缩 CI 漂移面（`ci-clippy-1.99-lint-drift` 保持独立不动）。
- 执行面：1 行工具链 + 1 行 manifest + lock 再生，**代码 0 行**（侦察预判 = 实证）。

### 21.2 清账与变更面

- deny 48 → **40**（31 vuln + 9 unmaintained + 0 wildcard）；清 8 块：RUSTSEC-2026-0114 / 0222 / 0269 / 0316 / 0327 / 0359 / 0362 / 0363（0359/0362 彻底消失；其余 6 ID = dual-affect wasmtime 41，卡 agent-sandbox 上游）。
- 提交 `ef1007310`（7 文件：`rust-toolchain.toml` · `neotrix-core/Cargo.toml` · `Cargo.lock` · `deny.toml` · `.cargo/audit.toml` · `TODO.yml` · triage 文档 §1/§5/§9/§12）。
- 归属自查：`git log -S 'wasmtime = { version = "48.0.6"'` / `-S 'channel = "1.95.0"'` / `-S '第五轮'` 唯一落点均 = `ef1007310` ✓；`git show --stat` = 恰好 7 文件，无夹带。
- ⚠️ **`supply-chain/config.toml`（cargo-vet 豁免）未同步**：仍含 wasmtime 41.0.4 / ~~42.0.2~~ 与 wit-parser 0.243.0 / ~~0.244.0~~ 旧豁免，缺 wasmtime 48.0.6 族 + wit-parser/wit-component 0.254.2；**仓内 CI/脚本无 cargo-vet 门**（rg 实测零引用）⇒ 不影响本轮/CI；将来启用 vet 时须 `cargo vet regenerate exemptions`（或人工补豁免）后再生。
- 详细账目：`docs/architecture/DEPENDENCY-DENY-TRIAGE-2026-10-19.md` §12（含复跑命令）。

### 21.3 验证（双轨：主树含 WIP 仅记录，洁净 worktree 为权威）

**洁净 worktree** `.worktrees/round5-verify` @ `d4634d5ab` + 本轮 3 构建文件（`diff -q` 核对 ✓）：

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **14256 passed / 2 failed / 41 ignored**（146.82s）—— 2 失败 = `nt_policy::tests` 两测试（**HEAD@d4634d5ab 既有红态**，引入 `e520913ab`「P2 影子必要性闸门 + F1 语义缓存止血」，与本轮 0 行 .rs 无关）；旧 api_proxy 4 例**全 ok**（`71dc9712f` 转正生效） |
| `cargo check -p neotrix --features sandbox` | **rc=0**（13m21s 冷编译）—— wasmtime 48.0.6 全 API 面 |
| `cargo check --all-targets -p neotrix` | **rc=0** |
| `cargo check -p neotrix --features onnx` | **rc=0**（11m36s）—— 闭合主树 fgates onnx 红的归因 |

**主树并行轨**（含他窗 WIP，记录用）：check1 sandbox rc=0（15m11s，706 单元，零 error/warning）· fgates `FAIL: onnx sandbox`（他窗 `nt_policy.rs` WIP E0308 中途态，18:19-18:25；其后 simd-vsa / wecom-channel 转绿）· deny **40**（wasmtime 42 残留 0）。

### 21.4 并发时序实录（本轮最有价值的教训素材）

- 他窗 `nt_policy.rs` WIP（F5 修复）把主树 `--features sandbox/onnx` 编译打成 E0308 ⇒ 主树 fgates 2 红**不可归因于轮 5**（反证：同命令 17:21 主树 rc=0 + 19:24 洁净树 rc=0 双绿）。**「红 = 先读现场，再归因」在本轮第 4 次成立。**
- **`4d3623e6b`（19:3x 落库）：ResponseCache F2/F4/F5/F7 硬化** —— 消息面「键维度 / 全 pinned 拒写」正对洁净树那 2 个失败测试；**已由主树链收官证实**：`cargo test -p neotrix --lib` = **14304 passed / 0 failed / 41 ignored**（主树 = HEAD + 他窗修复 + 本轮改动），time 80.71s；主树 check2 rc=0、deny 40 同步收官 ⇒ 洁净树那 2 红清零、§21.4 预测成立。
- 他窗期间推送 `0c07ecca9`（19:37:54）；我的 `ef1007310` 为其后快进（push 范围 `0c07ecca9..ef1007310`，rc=0）。
- **口径纪律复现**：`git diff HEAD -- '*.rs'` 在共享工作树**非空 ≠ 我方改动**（他窗 WIP 全在）；我方改动面**以自报文件清单为准**（本轮 0 行 .rs）。

### 21.5 收工自查

- `--only` zsh 数组列名 7 文件 ✓ · 归属自查三签名 ✓ · 推送 rc=0 ✓
- 未动他窗 WIP（`nt_policy.rs` / `api_proxy.rs` 等仅取证）；worktree `round5-verify` 用完 → `nt_worktree_gate.sh prune` 收（他窗 3 个自带活动，勿动）
- `TODO.yml`：标题 / 证据 / 残余裁决同步（**bincode = 轮 6 唯一需决策项**；ttf-parser = 上游卡死修正）
- `nt_lock_audit.py`：本轮未改 `.rs` ⇒ 按纪律沿用（本会话轮 1–4 重跑值：0 可疑）；门记录核实时间 = 2026-10-19 本会话。
- stamp：本节落盘后 `nt_handoff_attest.py stamp <file>` → `verify` OK → 随修正提交入库

### 21.6 下一批

- **轮 6（待用户决策）**：bincode 2.0.1 换格式 —— `save.rs` 3 调用点（`:50`/`:61`/`:169`）；兼容策略二选一：JSON + 手写 legacy 解码嗅探（可读旧档）/ 接受断档（旧档弃读）。
- 顺带卫生（可合并轮 6）：删 `ttf-parser` 死声明（`neotrix-core/Cargo.toml:237`，零引用）+ lopdf 0.42→0.44（deny 计数不变；pdf-inspector（←anydoc）弧仍卡上游）。
- 监控（全上游）：agent-sandbox 31 · zip-anydoc 3 · zim 3 · tun-rs 1 · ttf-parser 1。

## 22. 第六轮依赖审计：bincode 2.0.1 → serde_json（接受断档）+ 卫生项（2026-10-19 同会话续）

### 22.1 决策留痕（断档策略）

- 用户裁定：**JSON + 旧档断档**——旧 bincode 存档解码失败返回错误、不 panic；不做 legacy 嗅探/迁移。
- 理由：bincode 全系停维（RUSTSEC-2025-0141），2.0.1 本身也被覆盖；JSON 去掉一个停维依赖，代价是旧档不可读（用户接受）。
- 备选（未采纳）：手写 bincode1 legacy 解码嗅探——能在读旧档的同时清块，但增加长期兼容代码与测试面。

### 22.2 清账与变更面

- deny 40 → **39**（31 vuln + 8 unmaintained + 0 wildcard；另有 1 warning `no-license-field` 既有）。
- 清 1 块：bincode 2.0.1（RUSTSEC-2025-0141）离树。
- 卫生：删 `ttf-parser` 死声明（core `:237`）；`lopdf 0.42→0.44`（3 manifest，`pdf.rs` 3 处 API 适配）；`.cargo/audit.toml` 删陈旧 `RUSTSEC-2025-0141` ignore。
- 变更文件：`save.rs` · `pdf.rs` · 3 manifest · `Cargo.lock` · `.cargo/audit.toml`（7 文件）+ 文档。
- 详细账目：`docs/architecture/DEPENDENCY-DENY-TRIAGE-2026-10-19.md` §13。

### 22.3 验证（双轨：洁净 worktree 权威）

**洁净 worktree** `.worktrees/r6-verify` @ `d71dfdc5e` + 本轮 6 文件（`diff -q` ✓；污染核查恰好 6 文件）：

| 项 | 结果 |
|---|---|
| types / core / neobot check | rc=0 / **rc=0（5m39s）** / rc=0 |
| save 定向 | **13 passed / 0 failed**（14322 filtered，0.01s；夹具改名前） |
| 全量 `--lib` | **14294 passed / 0 failed / 41 ignored**（68.28s） |
| deny | **39 = 31 vuln + 8 unmaintained**；bincode 0 / lopdf 0.42 0；1 warning `no-license-field` |
| 夹具改名后定向复跑 | **13 passed / 0 failed**（`slot_0.sav` 真正覆盖 `list_saves` 坏档跳过；最终文件） |

**主树并行轨**（含他窗 WIP，记录用）：types rc=0 · neobot rc=0 · core/save/full **rc=101**（他窗 `nt_jailbreak_taxonomy.rs` WIP：`:646` `MAX_VARIANTS` 未定义、`:896` `ScanReport` 缺 `truncated`/`variants_dropped`，mtime 20:11/20:13）· deny **39**（结算面有效）。

### 22.4 并发实录

- 主树 core 编译被 `nt_jailbreak_taxonomy.rs` WIP 挡住 ⇒ 非本轮缺陷；洁净 worktree 同代码 rc=0 反证。
- 洁净树基线 `d71dfdc5e`；主树随后由他窗推进到 `e22fb129a`，`git diff --name-only d71dfdc5e..e22fb129a -- '*.rs'` = **0** ⇒ 权威数字仍等价（仅文档差异）。
- 共享树同时有 gateway / neocode / jailbreak 等他窗 WIP；本轮未触碰，提交按自报 7 文件 `--only`。
- ⚠️ **反向夹带实录**：晚 20:41:52 他窗提交 `94528d073` 把本窗对 `TODO.yml` 的六轮更新（title/priority/evidence）一并扫入（共享工作树 `--only` 取工作树内容的已知行为）。`git show HEAD:TODO.yml` 已核对内容正确（六轮标题 / `priority: medium` / 第六轮证据均在）；本轮**不再重复提交**，避免二次夹带。此条按 L9 记录归属，不据作者字段判归属。

### 22.5 收工自查

- `--only` zsh 数组 7 文件 + 文档；提交后 `git log -S` 归属自查。
- 未动他窗 WIP；`r6-verify` 用完 `prune-one --now`。
- `TODO.yml` 六轮更新已随他窗 `94528d073` 入库（内容经 HEAD 核对正确；归属见 §22.4 反向夹带记录）。
- `nt_lock_audit.py`：本轮改 `.rs` ⇒ 已重跑（结果 0 可疑，见提交前记录）。
- 提交 `85a9c6cef`（10 文件：7 代码/配置 + triage §13 + handoff §22 + attest）；远端 `origin/feat/multi-agent-absorb-2026-10-08` 已含（`git branch -r --contains 85a9c6cef` 实证；随他窗 `68edce7ad` 推上，未强推）。
- `r6-verify` 已先核验 6 文件与 `85a9c6cef` 逐文件 hash 一致，再 `reset --hard` + `prune-one --now`（释放 ~3.2G，rc=0）。
- stamp：本节落盘后 `stamp <file>` → `verify` OK → 随提交入库。

### 22.6 下一批

- **无本地可清项**。仅监控：agent-sandbox 31（wasmtime 41 链）· zip-anydoc 3 · zim 3 · tun-rs 1 · ttf-parser 1（`pdf-inspector←anydoc`）。
- 若 anydoc 上游升级脱 ttf-parser/zip，或 agent-sandbox 抬 wasmtime 41，再开轮次。

## 23. MCP 漂移门接线（T3 退场）+ 吸收余项批清 + P1/P2 双线（2026-10-19 夜，mcp-gate 窗）

### 23.1 T3 交付：MCP 发布面漂移门全链接线（`60b1c031c`，8 文件 +314/−14）

- 门壳 `plugins/scripts/check-mcp-schema.sh`（`--check/--dump/--selftest`）；**刻意不含元门 Q2 探测关键字** ⇒ 走 injectable/Q1b 探针——真判需已构建二进制，check job 无二进制会恒红（同 cas-store 族先例）。
- 取样器 `plugins/scripts/ops/nt_mcp_live_frames.sh`（initialize+tools/list 帧、HOME 隔离、`NEOTRIX_MCP_BIN` 覆盖）。
- 快照 `config/mcp-tools-snapshot.json`（**只经 `--dump` 从 live 生成，永不手写**；5 工具：consciousness_status/tick + web_act/fetch/search）。
- 元门登记 `gate-registry.tsv`（injectable · `bash {GATE} --selftest` · want_rc=0）；`config/plugin-manifest.toml` gate_count 61→63（含 `24cfaf382` fmt 门欠账 +1）。
- CI：test job 两步（selftest + real，排 T2 分片之后使二进制在位）；**该两步骤 + verdict 9/9 随他窗 `24cfaf382` 扫入入库**（见 23.5，HEAD 已核对完整）。
- 测试：bin 单测 `tools_list_matches_committed_snapshot`（归一化镜像 python 侧语义：三字段/名字排序/非空守卫）；e2e 快照比对（`nt_mcp_server_e2e.rs`，T2 必跑点位、3 OS）+ `E2E_HOME_SEQ` 并发临时 HOME 序号竞态修复。
- 验证：`--check` rc=0 · 变异红证 rc=1（/tmp 副本注入 `evil_probe`，仓内零污染）· 元门单行 `--only mcp-schema` rc=0（Q1b=0 PASS）· `check-plugin-manifest --strict` PASS(28 记录/63 门) · bin 10 passed · e2e 2 passed · `nt_lock_audit` 0 可疑。
- 勘误 `156869959`：core.rs 陈旧 TODO（skills 索引缓存已在——`skill_loader.rs` 进程级 `INDEX_CACHE`（(路径,mtime,len) 失效，2026-10-05 起）；TTL 方案 no-go）。

### 23.2 吸收余项批清（`ac66164a2`；TODO 18→16，molt OK）

- **T3** MCP 漂移门：✅ 退场（证据 23.1；xerj §6 行 6 待接线→已完成）。
- **motion-taste-merge**：退场——BATCH-10 §2.2 折叠 **15→9 全量映射表**（15/15 裁决：9 强化并入 / 2 对照 / 4 拒绝；9 条注入落点+死/活判据；15 条源 SKILL.md 全数 raw @2d228630 取回）。
- **decision-provenance-map**：退场——BATCH-10 §2.5 折叠 **7 行字段级对照** + `PRECEDENT_FOR`/`find_similar_decisions` 当前拒绝（5 条证据：无决策图 / 1 写 0 生产读 / 非 W3C PROV-O / 去重优先 / 收益为零）+ 可机检重评触发 T1–T3 + 落点草图；并更正前批「rg 零命中」口径（小写对应物 `CausedBy`/`Influenced`/`Causes` 实存）。
- **octomind**：§3 #4 路线图→强化（`52c426330` 装载期脚本快照，审查返修在途）· #6 路线图→**不采纳**（现缓存强于 TTL）· #15 维持（另收 `performance-bench-name-drift`：performance.yml 9 名中 6 名无对应 bench，`cargo bench --no-run` 即 ENOENT，实测）。
- **Ghidra T6**：维持条件门控（REA 需反编译级能力时重评）；**T1/T4/T5/T7** 前段/他窗已退场。

### 23.3 P1 hook 装载期快照：独立审查 = 2 阻塞 + 3 可延（`52c426330` 暂不可合入）

- **F1（阻塞）**：`is_ours_snapshot`（nt_hook_exec.rs ~:287/:396/:380）只查旁车 `.origin` 不校验 `starts_with(root)` ⇒ **仓内写一个 `<脚本>.origin` 即可永久关掉快照**（fire 回退原路径；`./x.sh`/绝对路径/`hooks/x.sh` 三形态均命中）。
- **F2（阻塞）**：`argv[1..]` 扩展名白名单把数据文件当脚本（`pytest test_x.py` / `prettier --write a.ts` / `git diff -- ./x.sh` / `chmod +x ./x.sh` 语义静默改变；该分支零测试）。
- **F3（P2）**：毒路径可预置（建议改内存哨兵）；裸相对缺失脚本（`hooks/x.sh` 无 `./`）漏保护。
- **F4（P2）**：目录创建 TOCTOU / `&0o7777` 保留 setuid / `fs::copy` 跟 symlink；两处生产接线零测试（R-P79「导出≠接入」再现）。
- **F5（P2）**：5 条新测 fixture 全 `hook.sh`+shebang ⇒ 摘掉 `has_script_ext` 或 `has_shebang` 任一仍全绿；:1799 恒真断言；:1828 懒建未断言目录不存在。
- 返修子代理在 `p1-hooksnap`（先 rebase 到 origin 含他窗 C4 `1f47256af`）：修 F1/F2 阻塞 + F3/F4/F5，死态先行；**回执未到**。

### 23.4 P2a/P2b：符号抽取精度修复在途 + tree-sitter no-go

- **P2a 侦察**（`cdc3ad895` 已在基线内——其 commit 自认「字符串内 `/*` 不保证」）：正则 73,852 vs AST 76,191（召回 0.969）；2,536 漏报中 **80%（2,018）= 剥离器自伤**（行注释/字符串内 `/*` 永不闭合；`skill_loader.rs:53` 2 vs 110、`nt_shield_comm.rs:94` 8 vs 50、`bin/nt_crystal_serve.rs:30` 0 vs 74）；489 非 ASCII 名；29 单行 impl；197 误报；4 条 Regex 每文件重编译。消费者：`extract_symbols` 调用点 2、`search_hybrid` 生产调用 0。
- **裁决**：tree-sitter **no-go**（零依赖可修 80%）；`p2a-symregex` worktree 实施中（剥壳器重写 / OnceLock 缓存 / 单行 impl / 非 ASCII + 死态夹具）。
- **P2b**：TTL no-go（缓存已强于 TTL；core.rs 勘误 `156869959`）；bench 事实=新票 `performance-bench-name-drift`（另有 4 个 bench 资产未引用、无回归门、critcmp 未装、gaia_mini 无 runner）。

### 23.5 并发/归属实录（本窗最有价值素材）

1. **正向夹带（我被扫入）**：ci.yml 两步骤 + verdict 9/9 被**他窗 `24cfaf382`**（fmt 门批，21:51）扫入；`git log -S check-mcp-schema.sh -- ci.yml` 实证引入点；HEAD 内容核对完整；本窗不重复提交，仅归属注（`60b1c031c` 提交讯息 + xerj §6）。
2. **反向夹带（我扫他窗）**：`ac66164a2` 的 TODO.yml 含他窗（browser 窗，22:42）`qtest-prefix-drift`/`ci-fmt-drift` 退场 hunk —— 同文件共享工作树，`--only` 不能拆同文件他人 hunk（AGENTS.md 已知）；已在该提交讯息**显式归属说明**，语义未改。
3. **同票并行竞态**：他窗 22:44:21 落 `docs/architecture/absorption/ABSORPTION-MOTION-TASTE-MAP-2026-10-19.md`（39 行，未追踪，BATCH-12 口径）；本窗 22:45 退票 + 22:46 提交（BATCH-10 §2.2 口径）⇒ **同票双做**。⛔ 未动他窗文件；若其后续提交，需注明两版关系（避免双源）。
4. **门复核**（提交后）：`check-ci-refs --strict` → **bad refs 0** ✓；`check-truth-surface --strict` 仍红 = 他窗 `neobot/nt_owner_auth` 未追踪（非本窗）；`check-untracked-assets --strict` 剩 3 件 = 他窗 MOTION-TASTE-MAP + neobot swift/rs（非本窗）。⛔ 不为「门绿」动他窗文件。
5. 变异探针纪律：`evil_probe` 只写 /tmp 副本，仓内零残留；提交前冒烟断言（关键符号必须在 diff 内）通过；`--only` 提交后 `git log -S` 归属自查（唯一引入点=本窗两提交）。

### 23.6 收工自查（待 P1/P2a 回执后定稿）

- [ ] P1 返修回执 → 复核 → cherry-pick `p1-hooksnap`
- [ ] P2a 回执 → 复核 → cherry-pick `p2a-symregex`
- [ ] `nt_worktree_gate.sh check` + 两棵自开树 `prune`
- [ ] 本节定稿后 `nt_handoff_attest.py stamp`（改后重 stamp）

### 23.7 下一批（核心建议）

1. **P1 合入前置**：F1/F2 修毕 + 死态测试（旁车绕过 / 数据文件 argv）留证；两处生产接线加接线级测试（删接线要变红）。
2. **P2a 合入**：剥壳器/缓存/impl/非 ASCII；验收=修前/后 count 对比 + 死/活夹具 + 无新依赖。
3. **performance-bench-name-drift**：bench 名对齐或删步（`memory_bench`≠`memory_c3`），加最小回归门（基线棘轮同 fmt 模式）。
4. **decision-provenance 重评触发器**：T1/T2/T3 任一命中再开（数据模型草图已备 BATCH-10 §2.5）。
5. **motion 后续**：BATCH-10 §2.2 建议注入 top-3（break-ui→design-audit D7、animation-performance→D10、emil-design-eng→design-core Step 4）——需另开票/窗口，本窗仅留表。
