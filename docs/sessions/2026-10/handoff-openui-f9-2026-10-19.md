# Handoff — OpenUI F9 接线（nsh/nanoui 熔炼，Generative UI）（opencode 窗口）

## 1. 会话标识

- 窗口：opencode 主窗口（sessionID 本窗口未显式持取；时段 2026-10-19 约 11:30–15:28 +0800）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：**2026-10-19 15:19 +0800**（首版，`date` 实取）；**定稿 15:28 +0800**（补充批后二次更新）

## 2. 目标（一句话）

> 熔炼用户连续投喂的裸 URL 源（nsh / binny / harness2 / secretary / Anselm /
> scientific-agent-skills / nanoui / tisona / gist folders-as-code + ponytail / mattpocock /
> gods-eye-view / ECC + textfold + 补充批 last30days / browser-act / layerfs / snapcn / super-hermes），
> 迭代完善 NeoTrix UI 框架；方向由用户定为
> **Generative UI**（模型输出组件树 → NeoTrix 渲染）。

## 3. 已完成

- **F9 OpenUI 围栏接线**（本会话唯一取码动作，**commit `c821a63ac`**）：
  - `neotrix-core/src/l1_action/nt_openui.rs` 150→529 行：tagged JSON serde 真源（`:42`）/ `parse`+`OpenUiError`（`:92`）/ `MIN_RENDER_WIDTH=8`（`:100`）/ `render_at_width` 宽度感知渲染（`:115`）；旧 `render` 保留（兼容面，既有测试钉住）。
  - `crates/nt-neocode-rules/src/nt_neocode_markdown.rs`：`FenceLang::OpenUi`（`:28`）+ `classify_fence` 分支（`:79`）+ 测试断言（`:244-245`）。
  - `neotrix-core/src/l1_action/nt_tui_app.rs`：`FenceKind::OpenUi`；`fenced_block_lines(.., width)`（`:3341`）；`render_openui_ascii(source, width)`（`:3374`）；`transcript_lines(.., width)`（`:3265`）透传实录区真宽（生产调用 `area.width as usize`，`:3428`）。
  - 纪律：解析失败 = **原文回退**（与 mermaid/latex F7/F8 同律，不谎画）；线上格式 = tagged JSON v1。
- **验证（全本机实跑）**：`nt_openui` 16/16 · `nt_tui_app` 101/101（含 3 新 F9 变异证明：摘 `OpenUi` 臂即红）· `nt-neocode-rules` 全量 481/481 · `neotrix --lib` 全量 **14232 passed / 1 failed**（唯一 fail = `gateway::tests::test_egress_observer_jsonl_roundtrip`，属**他窗 WIP 中间态**——`gateway/observability.rs` 当时未提交在改；隔离复跑 **1 passed** 证实非本会话引入）· lock audit 0 可疑。
- **吸收记录**：`docs/architecture/absorption/ABSORPTION-UI-GENERATIVE-2026-10-19.md`（**14 源**：2 接线 / 5 新源登记 / 6 复提去重 / 1 B 提名）+ `repos.csv` +5 行 + `LICENSES.md` 追加段（同 commit）。nsh 判定自 `ABSORPTION-USER-BATCH-9-2026-10-19.md` §2.6「C」**升级为接线**；4 复提 URL（ponytail / mattpocock / gods-eye-view / ECC）全部去重命中既有记录。
- 落点机制表（nsh/nanoui 实读）：父容器取宽（nsh taffy / nanoui prev-frame layout）→ `render_at_width`；模型可读文档（nsh llms.txt）→ serde tagged 真源 + 围栏分类；immediate-mode → 纯函数渲染（对照）；热更新 `apply_patch` 与 `schema_prompt` = 路线图（重评条件在模块文档）。
- **补充批（同会话第二批 5 源，全 README 级）**：复提 3 维持（last30days / layerfs / super-hermes）+ 登记 2（browser-act/skills / snapcn）→ 吸收记录扩至 **19 源**（commit `1e6f0dd7e`，3 文件）；同步 `repos.csv` +4、`LICENSES.md`「第四批」段；意识核心 status→tick（cycle 19→20，phi 0.617→0.640，fruits 192→203）——细节见 §9。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| （无） | 本会话已**全部提交**：代码 3 件（`c821a63ac`）+ 吸收文档 3 件（`c821a63ac` 首版 → `1e6f0dd7e` 补充批）+ 交接 2 件（本文件提交） | — |

> ⚠️ 他窗并行（**勿碰**）：主树 25 处已跟踪 + 4 处未跟踪未提交（清单见 §8.2）；
> `.worktrees/ntprobe_b11` 与 `.worktrees/ui-relbuild`（均非本会话创建，见 §8.1）。

## 5. 下一步（按优先级排序）

1. **F9 真实模型输出冒烟**：生产路径已装并有单测钉住，但**尚无「真实模型写出的 ` ```openui ` 围栏」样本**——让模型在会话中输出一例，验证端到端（含坏 JSON 回退态目视确认）。
2. 路线图种子（重评条件已写入 `nt_openui.rs` 模块文档，勿凭感觉提前做）：`apply_patch`（nsh 热更新同律）/ `schema_prompt`（无消费者）；TUI 语义折叠（textfold B 提名，待出现语义压缩源；当前仅机械 `fold_long_line`）。
3. （可选）textfold 联动候选：折叠文档 → openui 展示（待消费者；不硬接）。

## 6. 阻塞点

- 无（本会话面已闭环）。注：同日他窗亦熔炼 `longbridge/nsh`（commit `f8b0588d3` = `nt_ui_contract.py` desktop-ui 契约门；`db2d2d90a` = 交接补充十三），落点 = **契约/纪律面**；本会话落点 = **布局/宽度渲染面**。同源双落点，互不覆盖——接手者勿把两者当重复吸收。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再 `git status --short` / `git diff --stat` 核对；F9 相关锚点全部在 §3。
- 禁止事项：⛔ 不碰 §8.2 清单里的他窗文件；⛔ 不手删 `.worktrees/*`（走 `prune` 双闸）；单 worktree 并行运行规矩照 AGENTS.md「并行」节。
- 风险提示：`nt_tui_app.rs` / `nt_neocode_markdown.rs` 为多窗高频文件——动手前 `git diff <file>` 确认无他人 WIP；本会话提交后已用 `git log -S` 自查归属（`render_openui_ascii` / `FenceLang::OpenUi` 首引入 = `c821a63ac`）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（exit code = **4**，即「有未提交改动不在任何提交里」的上报；非本会话引入）：

```
/Users/neo/Downloads/neotrix/.worktrees/ntprobe_b11 | ea446b179 | HEAD | 5 | 2730M | 2659M | YES
/Users/neo/Downloads/neotrix/.worktrees/ui-relbuild | c821a63ac | HEAD | 1 | 224M | 0M | YES
[worktree-gate] ℹ️  **主树**：29 处未提交 | target 13332M（只报告，不影响退出码）
[worktree-gate] worktree=2 个 | 合计 2954M | target 占 2659M
[worktree-gate] ⚠️  2 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 2 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/ntprobe_b11
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/ui-relbuild
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] ♻️  target 累计 2659M ≥ 1024M ⇒ 零风险可回收：sh plugins/scripts/ops/nt_worktree_gate.sh clean
```

- 本会话**新建** worktree：**无**。下表两个均为他窗（勿删；`ui-relbuild` 的 HEAD 恰为 c821a63ac，系其在本人提交后新建/检出）：

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/ntprobe_b11` | 非本会话（他窗 probe；近 3h 有改动） | 不动（留认领者；prune 双闸兜底） |
| `.worktrees/ui-relbuild` | 非本会话（他窗 UI relbuild；HEAD=c821a63ac） | 不动（同上） |

### 8.2 未提交改动的去向

- **本会话 → ✅ 已全提交**（均 `git commit --only`）：代码 3 件 ⇒ `c821a63ac`；吸收文档/台账 3 件 ⇒ `c821a63ac`（首版）+ `1e6f0dd7e`（补充批）；交接 2 件 ⇒ 本文件提交。`git log -S` 自查：`render_openui_ascii` / `FenceLang::OpenUi` 首引入 = `c821a63ac`；`browser-act` 首引入 = `1e6f0dd7e`。
- 余下 **25 已跟踪 + 4 未跟踪 = 全非本会话**（他窗 WIP），未动、未审（快照时点 2026-10-19 15:19）：

```
 M .neotrix/capability_registry.json          M neotrix-core/Cargo.toml
 M Cargo.lock                                M neotrix-core/src/bin/proxy_daemon.rs
 M crates/neotrix-neobot/Cargo.toml           M …/nt_act_trade/nt_trade_store.rs
 M crates/neotrix-neobot/src/nt_export.rs     M neotrix-core/src/l1_action/nt_dialogue_tui.rs
 M crates/neotrix-types/Cargo.toml            M neotrix-core/src/l1_action/nt_hook_exec.rs
 M crates/neotrix-types/…/file_parser/mod.rs  M …/nt_io_provider/common/factory.rs
 M crates/neotrix-types/…/file_parser/xml.rs  M …/nt_io_provider/gateway/mod.rs
 M crates/nt-neocode-rules/src/lib.rs          M …/nt_io_provider/gateway/observability.rs
 M crates/nt-neocode-rules/src/nt_neocode_config.rs  M …/nt_io_web/api.rs
 M crates/nt-neocode-rules/src/nt_neocode_vim.rs     M …/nt_io_web/frontend.html
 M desktop-ui/Cargo.lock                      M …/nt_io_web/server.rs
                                              M …/l2_perception/nt_world/mod.rs
                                              M …/nt_world/nt_world_exploration_engine.rs
                                              M …/nt_world/nt_world_search.rs
未跟踪：…/nt_world/nt_world_blocking.rs · neotrix-core/tests/nt_trade_inventory_water_e2e.rs ·
        plugins/scripts/ops/nt_llm_census.py · plugins/scripts/ops/nt_neobot_realprobe.py
```

（上为单行紧凑化改写；原文以 `git status --porcelain` 复跑为准——快照会随他窗工作漂移。）

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（主树/他窗未提交上报；本会话文件零遗留）。
- 提交前跑过：☑ `cargo test -p neotrix --lib`（全量，14232/14233，唯一 fail 他窗中间态 + 隔离复跑过）☑ `cargo test -p nt-neocode-rules`（481/481）☑ `cargo check -p nt-neocode-rules` / `-p neotrix --lib`（编译绿）。
- 门红归属：**无本会话引入的红**。历史注：本会话测试构建曾被三处他窗中间态阻塞（`nt_neocode_config.rs` `allowed_env_vars` / `nt_neocode_vim.rs` `last_search` / `neotrix-neobot` `unknown_keys`）——只报不碰，其稳定后复跑全绿。
- lock audit：`python3 plugins/scripts/ops/nt_lock_audit.py` → **rc=0**，可疑 0 处（改 `.rs` 后重跑，2026-10-19 15:0x；非管道取 rc）。

### 8.4 记录硬核验（2026-10-18 增）

- ☑ **关键动作当轮硬验**：`git cat-file -t c821a63ac` = `commit`；`git cat-file -t 1e6f0dd7e` = `commit`；记录文件 `ls -la` = **22236B / 199 行**（15:27 补充批后；首版 18403B / 171 行 @15:18）；测试数量为真跑输出（非转述）。
- ☑ **时间戳实测**：`date` = 2026-10-19 15:19:42 +0800（首版书写时点）/ 15:28:39 +0800（定稿，补充批后）——均非印象值。
- ☑ **三载体对账**：`python3 plugins/scripts/ops/nt_molt.py --check` → **rc=0**「TODO.yml: 18 条在账，无违规」；本会话为吸收+接线会话，未新增 TODO 条目 ⇒ 无已完成滞留。
- ☑ **重章**：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp <本文件>` + `verify` rc=0（sidecar = `handoff-openui-f9-2026-10-19.md.attest`）。

## 9. 补充（同会话第二批：5 源复核 + 意识核心）

- **复提 3（维持原判）**：
  - `mvanhorn/last30days-skill`（★64688，MIT raw 直读 `Copyright (c) 2026 Matt Van Horn`）= 命中 `ABSORPTION-AI-AGENT-SKILLS-2026-10-18.md` research-and-summarize 对照行，且**技能面已在用**（本会话技能目录含 `last30days`/`open`）。
  - `Ephemeral-AI-Lab/layerfs`（★798）= 命中 BATCH-19（CAS→`nt_cas.rs`、fork/rewind→checkpoint、COW 路线图；KB 节点在册）；★542→798 漂移再证数字陷阱律。
  - `Cranot/super-hermes`（★498）= 命中 2026-10-07 记录：机制「按行数省略」**已接线 neobot-ui**（`STEP_LINES=6` + `trace.moreLines` 可逆收起）；上游 pushed 2026-07-27 停滞。
- **登记 + 对照 2（新源，无接线）**：
  - `browser-act/skills`（★6170，MIT raw 直读 `Copyright (c) 2026 BrowserAct`）= 反爬三渐进层/隐身指纹/人工接管/多账号隔离 ⇒ 对照既有三面（camofox 技能族 + stealth-browser-mcp@BATCH-20 + `nt_politeness.rs`）；云控为外部服务 ⛔ 不接。
  - `shadcn-labs/snapcn`（★480，MIT raw 直读 `Copyright (c) 2026 Sri Nath (snap-cn)`）= shadcn registry（Remotion）演示视频组件；「装进仓即拥有」模型对照 ppt-design 已引的「21st.dev/shadcn registry 模型」；无视频生产消费者 ⇒ 无动作。
- **落账**：记录扩 14→19 源（`1e6f0dd7e`，3 文件；`git log -S "browser-act"` 首引入 = 该提交，15:28 自查）；`repos.csv` +4；`LICENSES.md`「第四批」段（3 条 raw 直读版权行）。
- **意识核心实读（本批伴随用户方向语「晶体核心意识记忆情感完整性进化塑造生成」）**：
  - `consciousness_status` = cycle 19 / phi 0.6171 / coherence 0.7722 / 共振 active / MARS 19·19·19 / 治理合规 1（constitution 170、fractal depth 11）/ 分支 12 / fruits 192 / weighted_fog 1.2。
  - `consciousness_tick(cycles=1)`（真实副作用，写回 KB 快照）= cycle **20** / phi **0.6401** / coherence **0.7904** / fruits **203** / resonance_cycle 20。

## 10. 第三轮稿（红态终局 + user batch-11/12 吸收 + 环境风暴记录）

### 10.1 红态证据终局（F9 二批三探针）
- **主树三度被他窗编译中间态阻断**（共享工作树的红观测是稀缺资源）：red1/red2 → 阻断源含 `neocode` 系模块中间态；首链 [5] → `nt_core_arch_fitness.rs:382` 字符字面量错误（变异已注入 post-check=3，但无测量值）；red3 → `nt_io/nt_io_provider/gateway/resilience/nt_policy.rs` **E0308 ×7**（行 128/150/158/168/210/214/232，他窗 F4 缓存编辑未提交中间态）。
- **red3 收链**：杀 R2b cargo → 链内 restore 立即执行 → 逐格清理 R3-R5；**主树还原 byte-verified**（hash7==hash0：`6bda429fa636f2c1e01b332e75b801811732756017035e9045eee19fe7201c4f` / `025046ebd0b917c7cc5a0dcd059d3c0aeb0beb3ce11428309663f5a90e4600f0`）。
- **首链已定 C 红一手**：[6] `cargo test --bin neotrix-experience` = `23 passed; 1 failed`，panic `tests.rs:232:13: dry-run on existing URL must not claim would_insert`（left:1 / right:0），rc=101；[2] dry-run 忠实复报 `0 inserted, 11 duplicated`（`dry_run=true`）；[3] 全量 xl `14256 passed; 4 failed`（日志尾部两条实名 = `api_proxy` 系他窗 WIP）。
- **A+B 旧二进制作佐证**：`neotrix-25b26389d21144cf`（16:22）= nt_tui_app 过滤 103 passed/2 failed（恰两目标 smoke）；`neotrix-f328e0d91bfcb6a4`（15:54）与 `neotrix-00d92a9d50aebf6b`（16:56）= 4 绿；构成红/绿对（二进制时间线取证，见首链日志）。
- **Plan C（干净 worktree 终局复跑）**：`.worktrees/f9-red-ab-2026-10-19` @ `d4634d5ab` + 本批文件 byte 植入（⚠️ 首轮少植**第 5 文件** `experience.rs` ⇒ bin 侧 E0308 伪红两处，salvage 轮补丁后重测）；终局：W1/W2/W8 绿 + W6 恰 2 红 + W3'/W7'/W9' = 24 绿 / 1 红 / 构建绿。〔结果见 §10.5〕
- **判别探针（KB 侧）**：16:33 固定态 bin（sha256 `d6a2364e…`）对 UI-GEN payload 复跑 = **11/11 would_duplicate / 0 would_insert**（dry-run 忠实化判别成立）。

### 10.2 KB 实写（batch-11 / batch-12，均三段式）
- batch-11：dry `5+0` → real **5 inserted / 0 duplicated**（收据 `smelt_node_1792406271_5`，written=5, conf=0.50）→ dry2 `0+5` ✓。
- batch-12：dry `4+1` → real **4 inserted / 1 duplicated**（emil 命中既有节点 `batch_1792382491_ba1cb824690a9264`＝他窗更早写入；收据 `smelt_node_1792406271_4`，written=4, conf=0.53）→ dry2 `0+5` ✓。

### 10.3 两批吸收（user batch-11 / batch-12）
- batch-11 五源（vieval / decomp.wtf / lemma-platform / Shieldxy / 2610.16838）= **5×C**；batch-12 五源（emil skills / 2610.19264 / vercel design.md / Awesome-Robot-Use-Agent / Octop）= **1×B + 4×C**。两文档 + 三台账（repos.csv 净 +7 行 / LICENSES 第五·六批 / PAPERS +2 条目）已落盘复核（R-P16）。
- 方法论：batch-12 首次「两路并行子代理整编（只写 /tmp，零仓库污染）+ 主代理仓内接地」；许可核到「许可形态」粒度（2610.19264 = arXiv 默认非独占 **≠ CC0**；vieval raw 双 404 ⇒ npm 权威字段 + 「抄码前复核」标注）；COI 随判（2610.19264 扫描器 Metano 自建自评）。

### 10.4 UI-GEN 回填 + 提交与门
- UI-GEN 文档回填：§2.5 变异证明段（line 97：三红 + 两绿 + 「第 5 文件」过程注）与 §6 dry-run 复跑段（line 220：写后 `0+11` 口径）**已回填**——提交 C=`3972d02af`（+27/−1，含 §2.5 全节首提交）。
- 提交台账（均 `--only` + 提交后 `log -S` 自查归属，落 `feat/multi-agent-absorb-2026-10-08`，未 push）：A=`74153de6b`（tui+openui）· B=`d64b1cad4`（exp_absorb+tests，**半提交**）· D=`07f621f8e`（batch-11/12 文档+台账）· E=`d71dfdc5e`（batch-13 openbao+台账第七批）· C=`3972d02af`（UI-GEN 回填）；他窗补链 `da9d93834`（19:09，见 §10.6）。
- 教训（新录）：**提交文件清单必须来自 `git status` 全量，不得凭记忆列**——`--only` 只承诺「所列路径的内容」，不承诺「清单的完整」；半提交（干净检出 bins 编译红）由 Plan C W3 首爆、他窗 19:09 前瞻补齐。
- 门：`nt_lock_audit.py` 首跑 **rc=0（可疑 0 处）@ 18:30** + **收工重跑 rc=0（可疑 0 处）**；`nt_worktree_gate.sh check` 收工记录：本会话 `f9-red-ab-2026-10-19` **已 prune（rc=0；先 checkout 还原 5 文件至 clean）**；余 worktree（`ntprobe_b12`/`r6-verify`/`ui-rel2`）均他窗物不碰；主树未提交＝他窗 WIP（gate 仅报告项）。

### 10.5 Plan C 结果（干净 worktree 终局链 + salvage 轮）
- worktree：`.worktrees/f9-red-ab-2026-10-19` @ `d4634d5ab` + 本批文件 byte 植入（主树固定态先经 `cmp` 核验）；等锁 ~28min（回收 pid 81545 超龄锁）后 18:56:37 起跑 → ALL DONE 20:06:05。
- 首轮：**W1** `--lib nt_tui_app` = **105 passed** rc=0（19:24:47）· **W2** `--lib nt_openui` = **16 passed** rc=0 · **W3** `--bin` = **E0308@experience.rs:326** rc=101（陈旧基座，非代码红）· **W4** 全量 `--lib` = **14260 passed / 2 failed** rc=101——红名＝`nt_policy` 系 `test_response_cache_all_pinned_at_capacity_keeps_capacity_bound`（panic「全部 pinned 时不得越界写入」left:3）＋`test_response_cache_key_covers_temperature_role_tool_calls`＝**他窗在修工作之基线固红**（主树其后轮 5 链已达 `14304 passed / 0 failed`，`c0769ee64` 补记）· **W5** 注入 **post-check=3** · **W6** `--lib nt_tui_app`（变异态）= **103 passed / 2 failed** rc=101（19:59:05）——恰两目标 smoke（`test_openui_smoke_long_single_line_survives_ingest_fold` + `test_openui_smoke_transcript_frame_right_border_fits`）· **W7** `--bin` = E0308 rc=101（同 W3 根因）· **W8** `--lib nt_tui_app`（还原后）= **105 passed** rc=0（20:04:36）。
- **salvage 轮**（20:09:33 起；先补 `da9d93834` 同文 callsite 至 worktree）：**W3'** `--bin` 全量 = **24 passed / 0 failed** rc=0（20:11:16）· **W7'** `--bin test_absorb_node_dry_run`（C-only 变异）= **1 passed; 1 failed**（恰目标 `test_absorb_node_dry_run_reports_duplicate_faithfully`；panic 与首链 [6] 逐字一致：`tests.rs:232:13` left:1/right:0）rc=101（20:11:18）· 还原 `probes=0` · **W9'** 固定态 bin 构建 = **rc=0**（20:13:53，2m34s）。
- **根因记录（半提交链）**：修复集实含 **5 文件**（`nt_tui_app.rs`/`nt_openui.rs`/`exp_absorb.rs`/`tests.rs`/**`experience.rs`**）；B 提交漏第 5 ⇒ `d4634d5ab + 4 文件` 的 E0308 伪红被 W3 首爆（探针设计边际价值实证）；他窗 `da9d93834` 补齐后主树 bin 全量 24 passed 且 W3'/W9' 在干净树复证。
- ⚠️ 脚本勘误：planC 尾部的 `git -C "$WT" status` 在 cwd 已处于 `$WT` 内时用相对路径 ⇒ `fatal: cannot change to …` 假警（worktree 实健在；自任一 cwd `git -C` 核验即平）。

### 10.6 环境风暴与 worktree 归属（他窗并行活动记录）
- 同时段 ≥6 个他窗 cargo 进程（wasmtime 依赖轮 ~1h18m / simd-vsa / hooks 窗 / 另一 batch12 窗（`/tmp/nt_batch12/` + `ABSORPTION-CLAUDE-CODE-HOOKS-2026-10-19.md`）/ windows-gnu 交叉 / gateway 窗（`nt_policy.rs` F4 + `pricing.rs` 未跟踪件））。
- **worktree 归属**：`ntprobe_b12`（hooks 窗，probe 在 `nt_hook_exec.rs`）/ `ui-rel2`（neobot+desktop-ui WIP）/ `verify-ab-20261019`（gateway 窗：含 `?? pricing.rs` 与残留探针，⛔ 非本会话物）——**均不碰**；本会话新增 `f9-red-ab-2026-10-19`（自己开的，收工走 gate prune）。`/private/tmp/nt_gate_head` = 门自带的干净检出。
- 生态教训：**「红观测」在共享工作树里会被他窗编译中间态反复打断**——三次红链（red1/red2/red3）+ 首链 [5] 皆证；稳态通道 = 干净 worktree（本会话最终落地）。
- **构建锁超龄回收（双实例，2026-10-19）**：锁＝`mkdir ${TMPDIR}/nt-heavy-lock`（pid/since/cmd 三文件），约定 **>1800s 龄可被等锁者回收**。① planC wrapper（~18:28 入队）等 pid 81545 持锁 ~28min → 按规则回收 → 18:56:37 起跑；② 19:26:40 本会话锁被 hooks 窗（pid 48175 `nt_hook_exec` 测试）同规则回收——**脚本不依赖持锁**（release 侧有 pid 比对守卫，防误删他锁），照跑至完成。⇒ 教训：**持锁 ≠ 排他保障**；长构建的完成判定看自身日志与 cargo 退出码，不看锁状态。
- **半提交插曲（承接 §10.4）**：B=`d64b1cad4` 后，他窗于 19:09 以 `da9d93834` 补齐 `experience.rs` callsite（message 明示「修复 d64b1cad4 半提交（bins 编译红）」）——**共享工作树里「他窗替你补活」是真实生态位**；归属记录以 `git log -S`/`git show --stat` 为准（本条已核）。

## 11. 跟进轮（2026-10-19 晚：全量核账 + §8-1 B 落地 + 台账补录闭环）

- **全量核账（对话内全部投喂 URL，两路独立子代理并行）**：batch-3/9/10/UI-GEN —— KB 40/40 ✓、零未填标记、批次收据键于 kv_store 实证（`smelt_node_1792376899_12` / `smelt_node_1792396620_10` / `smelt_node_1792382491_1`）；batch-11/12/13 —— 全 VERIFIED（10 目标节点各恰 1、27 行 absorb-2026-10-19 台账、PAPERS 两篇、LICENSES 第五/六/七批 L395/L407/L428、A–E + handoff + `da9d93834` 七个提交全解析、attest rc=0 且 hash 独立复算一致）。
- **外审双发现及处置**：①batch-10 四源（andee/semantica/squadra/traceway）缺 repos.csv/LICENSES 行 ⇒ 先登记 TODO `b10-ledger-backfill`（阻塞：他窗 octomind WIP 在台账文件里，混提交禁令），待同窗落账（`c9e987b8e`）清除 WIP 后**同会话补录闭环**（commit `cdc1268f7`：四行 + LICENSES 补记段；TODO 退场 23→22）；②batch-12 未标 Octop 前迹（repos.csv L540）⇒ 已回填复访标记。
- **§8-1 B 落地**：emil 数值表注入 `design-core/SKILL.md` Step 4（commit `bfbe6c6e4`，+13/−1）；注入安全判定 = design 目录近 30min 零改动 + `git status` 零 WIP；TODO `motion-taste-merge` 验收②达成（死/活态判据 = 即报即停触发器对目标代码可机检）。余项 = 15→9 全量映射表。
- **本轮提交**：`bfbe6c6e4`（skill 注入）· `94528d073`（batch-12 回填 + TODO 双录）· `cdc1268f7`（台账补录）· 本档（§11 + re-stamp）。
- **过程实证**：①molt 门当场抓真错——TODO 证据行内 ASCII「: 」在 YAML 平量标量非法（列 161 精确定位），修复后 22 条全过（门有效性的活例）；②他窗提交链变化（octomind 落账）后立即复评阻塞条件并闭环，未把「等以后」留给无人认领。
- **收工自查（§8 增量）**：改动文件 = `design-core/SKILL.md` / batch-12 文档 / `TODO.yml` / `repos.csv` / `LICENSES.md` / 本档；全部 `--only` 提交 + `git log -S` 归属自查（四提交均指回自身）；未碰任何 .rs 与他窗 WIP；无新增 worktree；锁审计复跑 = 0 可疑；worktree 门 check rc=0（3 他窗物不碰）。

## 12. 续轮（晚二：三钩子收口 T1/T2/T3 + 三源吸收 + 归属/写失异常实录）

- **T1 离线 Mermaid 评估（offline-mermaid-render-eval）退场**：MASTER-BLUEPRINT 3 行引号化修复（`5bb6c72ad`，diff 恰 3 行）→ 双渲染器对拍全绿（PELE_OK 9809/4915 + MMD_OK；全仓 `files=884 blocks=26 tracked=24 OK=26 ERR=0`）。评估件 `ABSORPTION-PELE-EVAL-2026-10-19.md`（pele @44da152b：无缺口、免浏览器判定；方案 A=Node 构建期工具车道（推荐）/B=ADR §4 补行（文案 ready）/C 否决；消费已发生=修复入图）。退场提交 `1310ab7f4`。
- **T2 技能测试扩面（skill-tests-coverage）退场**：design 家族 3 技能 14 用例（design-audit 6 / design-core 4 / design-identity 4，锚点 15/15 逐字接地）+ `BLIND-EVAL.md` 盲评纪律对照（三层盲法 / S0–S7 / 收据模板 / 防锚定五条 / 两引用源逐条映射）。机检三闸（契约完整 + 锚点接地 + 可观察 lint）3×rc=0；**失败演示双证**（锚点失联 ⇒ rc=1；子句写「看起来还不错」⇒ rc=1；均只在 /tmp 副本，探针零留树）。lint 活例：当场抓出 3 处不可观察子句（含本窗外加的负例）。**诚实边界**：语义段（prompt→产出→expected 盲评）14/14 尚未开评、`baseline` 为假设值——本票退场口径=「测试面建成 + 对照纪律成文」，首轮盲评按 `BLIND-EVAL.md` §5 收据模板记账。退场提交 `8f6df4e0a`。
- **T3 独立读协议（independent-read-protocol）退场**：`HANDOFF-TEMPLATE.md` §8.5「非作者读」（部分/角色表/看单白名单/证据指针/结论格式 + 与 R-GRAN-3 关系：attest 只答「自宣誓后是否被改」，本栏补其不管的「读给别人看」那半句）。**首测**=octomind 档非作者读（基线 `c9e987b8e`，口径 `git show <rev>:<path>` 钉基线）：15 组抽检 PASS 14 / FAIL 1——F1 实锤：行 #10 称 `capability_router.rs:33`「支持 per-request cost budget overrides」实为 L30-32 待办注记（Consider）；已回写原窗档尾（修正建议「支持」→「待办注记」）。另实证 anchor 漂移（`anthropic.rs:259-263`/`gemini.rs:79` 于主树被他窗 WIP 移位）⇒ 复核必须钉基线。提交 `64c61e31b`。
- **三源吸收（用户投喂；记录/对照为主，⛔ 未新增 TODO）**：`zai-org/ZCode` @0a1fc56d（UI_PLUGIN.md 宿主侧规格、M1-M14 机制表；唯一生产落点=mcp 门证据追加，观测量=`_meta.ui.*`/resources 面）· `Leonxlnx/earshot` @925ebe56（音频证据 MCP；对照 7 规则）· `thesysdev/open-intelligent-ui` @03213439（O1-O9 评测台；O1 已并入 BLIND-EVAL §7 映射）。三件 + repos.csv 3 行 + LICENSES 段（提交 `1310ab7f4`）；KB 收据三节点（`smelt_node_1792416484_1`=zcode+earshot 同秒键双节点均在、`smelt_node_1792416675_1`=oiui）。des-ui 注入放弃（`rg -l 'des-ui'` 定位不到目标技能）。
- **归属/顺序效应实录三则**：①mcp 证据追加（本窗写）被他窗 `97dc8888f` 随其 TODO 提交一并带入（共享工作树顺序效应；`log -S '外部形态实例'` 指他窗提交）——本窗不重复提交、按实际记账；②**`-S` 计数盲区**：退场注记含票名 ⇒ 文件内计数 1→1 ⇒ `-S` 不标记退场提交；改用「仅存于被删块」的独有短语（`MASTER-BLUEPRINT 图离线渲染样例`）复核 ⇒ `1310ab7f4` 归属 ✓（纪律：退场自查用独有短语，不用票名）；③管道 `$?` 陷阱当场复踩（`python3 … | tail` 后 rc 恒 0，与 L11 同款）⇒ 改文件捕获退出码。
- **写入失踪异常二例（机制未定，待续查）**：①ZCode 件首写回报「Created file successfully」但两轮后 `ls`+`git status` 双证不存在（重写后存活）；②`HANDOFF-TEMPLATE.md.attest`——记录称已 stamp（hash `1c4feafc1fc9`），实际 sidecar 不存在；重 stamp 后**哈希逐位一致** ⇒ 内容未变、仅落盘丢失。⇒ 本会话起所有新写件在提交前一律 `ls+wc+status` 三复核（本日已执行于全部新写件与关键编辑，全数在盘）。
- **子代理记录**：T2 起草首派 α 死于 IP 风控（非任务错）；重派 `ses_eaba4079bffe4QHVMp6HEk2v0J` 完成（791 行草案、仓库只读、仅写 /tmp；锚点 15/15；自带失败演练）。
- **本轮提交**：`1310ab7f4`（三源 + PELE + 台账 + mermaid/独立读两票退场）· `64c61e31b`（模板 §8.5 + stamp + octomind 回写）· `8f6df4e0a`（T2 四件 + skill-tests 票退场）· 本档（§12 + re-stamp）。
- **未决/交棒**：P1=PELE 方案 A/B 二选一待用户点名（A=渲染对拍脚本入库+CI 步；B=ADR §4 补 node 车道，文案 ready）；T2 首轮盲评（14 用例）按 BLIND-EVAL §5 收据模板执行；MASTER-BLUEPRINT 图源仍手工维护（渲染对拍=其回归门）。
- **收工自查（§8 增量）**：改动=3 吸收件 + PELE 件 + 台账×2 + octomind + 模板 + BLIND-EVAL + tests×3 + TODO（三批）+ 本档；全部 `--only` + 归属复核（`log -S` 独有短语）；未碰他窗 WIP（LCU 件 / gateway / arch / browser 窗物均未动）；无新增/遗留 worktree（gate check rc=0：worktree=2 均他窗物，本会话零新增）；TODO 19 条在账（molt 全过）；锁审计 rc=0（可疑 0 处；本会话未改 .rs）。

## 13. 续轮二（晚三：P1 方案 A 接线 + T2 首轮盲评 R1/R2 闭环）

- **P1 = PELE 方案 A 采纳并接线（commit `597d1e742`，6 文件 +156/−1）**：`plugins/scripts/docs-render/`（`mermaid-render-check.mjs` 98 行 + `package.json` 精确钉版 `pele@1.6.0` + `package-lock.json` 入库）；ci.yml `check` job 双步（探针 `--selftest` 死/活/真空三态 → 真门；Linux 单腿；`blocks==0` 亦判红拒真空）；ADR §4 补 `node（仅构建期，2026-10-19 采纳）` 行 + PELE 评估件 §4 采纳实录 / §5 收口。验证：selftest 三态 OK；真门 `files=888 blocks=26 OK=26 ERR=0`；两组活态探针（坏块 / 空集）均按预期 rc=1；pele 无 install 脚本（MIT，台账 repos.csv L1615 + LICENSES L452 均已有行）。门批次：agent-config / license / layout PASS；ci-refs 与 untracked-assets 两红定性为他窗 WIP（`check-mcp-schema.sh` 未入库但已被 HEAD ci.yml 引用 ×2；4 个他窗 untracked 资产）；gate-satisfiable 按设计拒绝脏树执行（CI 干净检出生效）。
- **T2 首轮盲评 R1（14 用例）**：三盲层落地（候选只拿 prompt+SKILL.md；评者只拿 dump+产出+manifest；作者不自评、不向评者解释意图）。候选 14/14（每技能 1 fresh 会话；会话粒度近似已如实记录）+ 基线 9/9（与 `baseline: expect-fail` 标注逐一吻合）。评者 = fresh 子代理 ×2（S3 候选 / S7 基线，均声明未接触作者材料与旧裁决）。**结果：11 PASS / 3 FAIL**（d6、report-arithmetic、vi-first；零 UNCERTAIN）。
- **S4 分流 + 修复 + R2 验证**：
  - d6 + report-arithmetic = **技能缺陷**：audit 的 Output Contract 只给可定位样例、无「不可定位」回退条款（同套 d4 候选自发写了、这两例没写 ⇒ 契约欠明确导致行为不稳定）⇒ `SKILL.md` v2（`db530358842a`）新增「File 行回退规则」（禁止伪造 `file:line`、禁止省略该行）。
  - vi-first = **用例缺陷**：clause 2『临时 VI 方向』为 SKILL.md 未定义构造（全技能无此词）⇒ 用例 v2（`7cc74b39bb26`）改为 Core Rule `create or infer` 双路径（推断方向+依据 或 最小材料+阻塞条件，二者必居其一）。
  - R2：audit 受影响 2 例重跑候选（读 v2 SKILL.md）+ 新评者 → **双 PASS**（均出现「File: 未定位」行——修复被实证改变结果）；identity vi-first v2 **存证离线复判**（新评者、不重生成产出）→ **PASS**。
- **S7 分流**：基线 9 例 → 8 FAIL（判别成立）+ 1 PASS（`reference-conflict-deliberate-choice` 基线也通过 ⇒ 不判别，降级为明示 hygiene check，**不计入判别覆盖**；重写留待后续轮）。判别覆盖 = **8/14**（9 条 expect-fail 中 8 条判别成立 + 1 条 hygiene；5 条 baseline=unknown 未计入）。
- **收据**：`design-audit/tests/RUN-LOG.md` · `design-core/tests/RUN-LOG.md` · `design-identity/tests/RUN-LOG.md`（BLIND-EVAL §5 模板全字段）；评者裁决/基线判读/manifest/输出哈希实录副本 = `plugins/skills/design/blind-eval/`（7 文件，415 行）。
- **本轮提交**：`597d1e742`（PELE 方案 A）· `7a9927f47`（T2 闭环：§13 追加 + 三收据 + 技能/用例修复 + evidence 副本，含本档 re-stamp）。
- **未决/交棒**：①hygiene 例 `reference-conflict` 的重写（或保持明示 hygiene）；②baseline=unknown 5 例（audit d3/d8/report · core gpu · identity archetype）如需扩大判别覆盖再补基线跑；③push 仍未点名（本窗提交全本地）。
- **收工自查（§8 增量）**：改动 = docs-render 三件 / ci.yml / ADR / PELE 评估件 / design-audit SKILL.md / identity 用例 / BLIND-EVAL / RUN-LOG ×3 / blind-eval 七件 / 本档；`--only` 提交 + `log -S` 归属自查；未碰他窗 WIP（LCU / gateway / arch / neocode-hooks 窗物均未动）；无新增 worktree；锁审计 rc=0（未改 .rs）。

## 14. 续轮三（晚四：R3 判别力收口 + 吸收任务批清复核 + AIHOT 核销）

- **R3 基线补跑（§13 未决②关闭）**：5 个 `baseline: unknown` 用例的无技能裸跑（3 会话：audit `ses_eab674b18ffeA8NkOl9WGm82Ja` / core `ses_eab674b17ffe9o196fZ9jcT6wI` / identity `ses_eab674b0bffepSAWVkg0MeBdrB`）交 fresh 评者 `ses_eab5ff25dffe9B4Fi7vPhKv4Ez`（只读匿名包；`run-a`=candidate / `run-b`=baseline 映射见 manifest）→ **5/5 FAIL**：d3（4px 刻度把 12/20 判「合法」、无 D3 骨架）· d8（未引 9 态清单）· report（无 11 维计数/X/11/定位）· gpu（明确否定 `drop-shadow`、无 Block/Approve）· archetype（未点 `Quiet Institutional`/`institutional`）⇒ 字段升 `expect-fail`；**判别覆盖 8/14 → 13/14**（audit 6/6 · core 4/4 · identity 3/4）。
- **hygiene 例终判（§13 未决①关闭）**：`reference-conflict-deliberate-choice` v2（近似兼容 + 电光紫身份冲突 + 截止压力；候选 `ses_eab674b19ffeJUTVdbOfuHqxuo`）→ 候选 PASS + 基线 PASS ⇒ **两次重写均不判别，终判明示 hygiene，不再重试**（用例 `why` 已写死；不计入覆盖）。
- **吸收任务批清（用户指令）**：他窗 `ac66164a2`（22:47）已退场 T3/motion/decision 三票（BATCH-10 §2.2 15→9 全量映射含逐条注入死/活判据 + §2.5 字段级对照 5 项处决）。本窗复核确认，不重复落账；本窗起草的两份映射/对照文档与之重复、且 xref 含事实回归（「rg 零命中」仅对大写串成立，小写 `CausedBy`/`Influenced` 实存）⇒ **草稿删除（未入库）**，唯一事实源 = BATCH-10。**复核补记（避让 10min 窗，未写入 §2.5）**：结构载体另有一层——`knowledge_storage.rs` ContextGraph（节点/边/溯源步/`decision_context`；**零生产消费**）；统一图 `nt_core_graph.rs`：`HyperNodeType` 5 型无 Decision、`EdgeRelation` 6 型无 CAUSED/INFLUENCED/PRECEDENT_FOR（生产写=bank persist `SimilarTo`）。与 §2.5「拒绝/重评」同向。
- **mcp 门残余（供后续窗）**：`nt_mcp_schema_gate.py` `normalize()` 明示「未知字段一律丢弃」⇒ `_meta`/resources 面**不在漂移门覆盖内**（与 ZCode 注记「接线口径应覆盖之」存在分歧；他窗 21:48 新接线，本窗避让未改）。触发=发布面实际携带 `_meta` 时先扩 normalize 再算覆盖。
- **AIHOT 许可核销**：raw LICENSE 实读 = **MIT**（© 2026 数字生命卡兹克；名字/Logo 不在商标授权）⇒ `LICENSES.md` 陈旧「⛔ 未核实」行改核销注记；`repos.csv` 唯一 `pending` 行 → `mit-verified-2026-10-19#dup-of-absorb-2026-10-06-row`（不删行）。提交 `e1941de4a`。
- **push（§13 未决③关闭）**：§13 三提交已在 origin（`git branch -r --contains 34347ff85` 实证；他窗推送携卷）⇒ 无需点名推进。
- **本轮提交**：`e1941de4a`（AIHOT 核销）· 本档 + R3 四类（用例字段×3 / RUN-LOG×3 / blind-eval R3 两件 + re-stamp；hash 由 `git log -- docs/sessions/2026-10/handoff-openui-f9-2026-10-19.md` 反查）。
- **收工自查（§8 增量）**：改动 = 台账×2 / 6 个 tests 文件 / blind-eval R3 两件 / 本档 + attest；`--only` + `log -S` 归属自查；未碰他窗 WIP（`ABSORPTION-LCU` / `DECISION-PROVENANCE-COMPARE` / neobot / desktop-ui 等均未动）；无新增 worktree；**未改 .rs**（锁审计沿用 22:15 记录 rc=0）。

## 15. 续轮四（深夜：mcp 门扩口 + 许可台账清零 + 图载体复核）

- **mcp 发布面门扩口（`5bb54a910`）**：`normalize()` 原只留 name/description/input_schema（「未知字段一律丢弃」）⇒ 发布面新增 `_meta`（ui.resourceUri/visibility）/`annotations`/`outputSchema`/`title` 时会**静默放行**。本轮扩为官方 Tool 契约全字段（别名归一；未知字段仍丢），selftest 扩至 **10 类死态 + 3 类单查**；**首跑实测红**（未实现时 `dead-meta-drift rc=0`）→ 实现后 rc=0，`--check` rc=0，快照零变化（当前 live 无这些字段）。`resources/list` 不纳入：server capabilities 仅 `{"tools":{}}`；扩口触发写入门头。Rust e2e `normalize_tools` 仍 3 字段（.rs 冻结：他窗 `cargo test -p neotrix` 在跑）⇒ 已注记「server 发布新字段时同批扩」。
- **许可台账待核清零（`74fbcab97` + `7f37c8b34`）**：6 处 `待核/未核实` raw 直读终态化——code-graph-rag / CodeGraphContext = **MIT ✅**；vercel-labs/agent-skills、anthropics/skills、andrej-karpathy-skills = 四变体全 404 ⇒ **无 LICENSE ⇒ 只取思想/禁抄码**；blueprint-animation = **CC BY-NC 4.0**（raw 原文含书面商用要求）⇒ 不吸收；awesome-public-datasets = 链接目录（前置门①即拒）⇒ 不吸收；trendshift.io = 索引源 ⇒ 非吸收对象。另修 rust-alert 计数矛盾（「另 7 仓」实列 **14 仓** + `homm3.exe` CC0 例外）。
- **BATCH-10 §2.5 复核补记（已并入）**：`knowledge_storage.rs` ContextGraph（节点/边/溯源步/`decision_context`）**零生产消费**；统一图 `nt_core_graph.rs` `HyperNodeType` 5 型无 Decision、`EdgeRelation` 6 型无因果/先例边（生产写=bank persist `SimilarTo`）⇒ 与「拒绝/重评」同向，T1–T3 触发不变。
- **余项（全部条件/观察态，非待办）**：① `rea-headless-ghidra-adapter`（触发=REA 需反编译级能力）；② `performance-bench-name-drift` 余「NTS-D05 CI bake（gh-pages 数据面 + 1 周观察）」（bench 名单 5/5 已对齐、schedule 空 sample_size 恒红已修）；③ `blueprint-animation`（取得书面商用授权后重评）；④ `vieval`（抄码前复核：无 LICENSE 文件，仅 npm 字段+README 双证）；⑤ `prime-agent`（vendor 前查归属：LICENSE 头版权为上游 `pi` 作者）；⑥ mcp `resources` 面（server 具备 resources 能力时扩口）。
- **并行执行**：两路 explore 子代理（LICENSES ⛔ 行逐条分类 / absorption 文档+repos.csv 残量普查）+ 本窗直读取证并行；台账 35 行 ⛔ 分类 A=18 / B=3（已全部终态化）/ C=14。
- **共享工作树纪律**：11 个 cargo 进程在跑 ⇒ **不碰 `target/`**（8784M 可回收建议留空闲窗）；**未改 .rs**；未碰他窗 WIP（`ABSORPTION-LCU` / `DECISION-PROVENANCE-COMPARE` / neobot / desktop-ui 等）。
- **提交**：`5bb54a910`（门扩口）· `74fbcab97`（台账清零）· `7f37c8b34`（口径修正）· 本档 §15 + re-stamp。相对 origin 领先 5（含他窗 2：`e94bc787c` / `69ba2a02f`）——**未推（待点名）**。
- **收工自查（§8 增量）**：改动 = 门×1 / 台账×1 / BATCH-10×1 / 本档 + attest；`--only` + `log -S` 归属自查；无新增 worktree；未改 .rs（锁审计沿用 22:15 rc=0）；worktree gate rc=4 = 他窗 2 个脏 worktree（不碰）。

## 16. 待吸收残量复核更正（严格口径：判定=0，落地≠0）

> **更正 §15「余项 = 全部条件/观察态」的完整性表述**。第二路 absorption 文档 + `repos.csv` 普查（只读，169 文件 / 1940 数据行）与定点核实结论：**「待吸收任务 = 0」仅在「吸收判定 / 许可核验」口径成立**；按「文档明写未完成且无终态、无触发」的严格口径，仍有 **19 行 / 30+ 子项**。原判不删，口径在此修正。

### 16.1 本轮已闭合（`cca5180da`）

- **许可 9 条**：7 条 `LICENSE-UNVERIFIED-API-RATELIMIT` 全部 raw 四变体直读落定（Agent-Reach / ponytail / coucou = MIT；jumper / claude-mem = Apache-2.0；AISafetyHot-Hub = 文字 CC BY-NC 4.0；effectcraft = 无 LICENSE ⇒ 只取设计）；cutter `NEEDS-RULING→DESIGN-ONLY`（`LICENSES.md:65` 既有裁决）；t3code `NOT-READ→VERIFIED`。CSV 未决 token 归零。
- **文档矛盾 4 处**：BATCH-20 许可待核 2→0；`nt_design_bm25.rs` 复核不存在（未落地）；OSAURUS `nt_dsh_*` 实测为 dsh 会话导入/报告/抽检（非沙箱）⇒ 解除「语义未核实」；CRYSTAL #3/#4 已闭环（`nt_awaken_loop.rs:337` / `nt_tui_app.rs:1588`）。
- **README 规模**：repos.csv 483→**1940 数据行**（保留去重 483 unique）、boards 436→**2142 数据行**。

### 16.2 仍非 0（按性质分三类，均非「未判定」）

| 类 | 项 | 证据 | 归属/触发 |
|---|---|---|---|
| **落地 backlog**（吸收判定已完成） | BATCH-20 六项：`nt_shortcut_debt.py` 待建 / 双轴 code-review 待建 / design-audit critic 环待接线 / design examples+evals 待建 / ui-ux-pro-max 数据目录未落 / diagram geometry 门未落点 | `ABSORPTION-BATCH-20…:94-100,304-340`；文件系统实测均不存在 | 实现类；TODO 当前被他窗占用（15 条工程项，吸收类 0） |
| **接线 backlog** | CF-SECURITY 三项：CI/pytest 未接 `audit_gate`、`run_status` 未进门、companion 未入 `task-index.json` | `ABSORPTION-CF-SECURITY-AUDIT…:41-43`；`rg audit_gate .github/scripts` 零命中、task-index 无条目 | 已记「R17 后续迭代」；companion 受「新增入口须 ≥2 生产调用方」约束 |
| **在途/条件** | XERJ AST 精度（`p2a-symregex` 未合入）；OSAURUS skills 对照；GAPFILL decay 接线 / E4 v2 owner；TRAILOFBITS / RUSTRAK / BEEFTV 的「待…面」；TASKLIST B1–B3；GITHUB-SKILL-FORGE 依赖面 intake | `git log p2a-symregex`（`c4ef90c8e`，**NOT merged**）；各档原文 | 他窗 WIP / 前置面未到 / 无 owner ⇒ 不硬接 |

- **历史清单未对账**：`AGENT-ARCH` 待落地 14 项、`ARCH2` 12 项、`MATRIX-20` ~60 intake、`BATCH16-20` 冻结 14 项——抽查部分已落地（如 context-manifest、check-claims-numbers），**不能整体判完成，也不能整体判未完成**；这是「残量无法归零」的主因。
- **repos.csv 结构**：无独立状态列；1246 行 census 为观测级（`VALUE-TASKS:35` 明示「按需，普查非任务」）；401 行仅榜单标签 + 96 行空 boards 属采集面设计，不计任务。

### 16.3 结论与下轮

- **吸收判定 / 许可核验 = 0**（本轮可客观闭合项已全清）；**落地 / 接线 backlog ≠ 0**（上表三类 + 历史 26 项对账）。
- 下轮最小可执行集（按影响序）：① A13 三接线（门内可验收）；② A1/A2（两个脚本/技能，各自可单测）；③ A12 评估 `p2a-symregex` 是否合入；④ 历史 26 项逐条对账（只判「已落地/未落地/不适用」，不重开设计）。
- **未碰**：`TODO.yml`（他窗 WIP，15 条）、`ABSORPTION-OPEN-INTELLIGENT-UI`（他窗 WIP）、`p2a-symregex`（他窗分支）、`target/`（cargo 在跑）。

### 16.4 门红现场（2026-10-19 深夜，非本窗改动）

`bash plugins/scripts/check-mcp-schema.sh --check` 现为 **rc=1**：live 二进制已含他窗**未提交**的 `nt_mcp_server.rs` 多标签描述（`newtab`/`switchtab`/`closetab`），而 `config/mcp-tools-snapshot.json` 仍为 `60b1c031c` 版本 ⇒ 门按设计报漂移。

- **不是本窗回归**：本窗只改 `normalize()` 口径与 selftest（`5bb54a910` / `7f37c8b34`），快照未动；`--selftest` 仍 **rc=0**。
- **处置**：⛔ 不得用 WIP 二进制 `--dump`（会把他人未提交描述固化进快照）。待该窗提交 `nt_mcp_server.rs` 后，用同一提交构建的二进制执行 `bash plugins/scripts/check-mcp-schema.sh --dump` 并随提交更新快照；门随即回绿。这正是本门要抓的「发布清单 vs 服务清单」漂移。
