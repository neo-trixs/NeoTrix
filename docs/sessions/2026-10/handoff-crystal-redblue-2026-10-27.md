# handoff —— 晶体核心完善度与红蓝对抗核查（2026-10-27）

## 1. 会话标识

- 窗口：crystal-redblue-2026-10-27（共享主工作树）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-27 12:06 CST
- 本窗提交：`520e549a7`（7 文件，+90 / -10）

## 2. 目标（一句话）

回答「晶体核心是否完善、红蓝对抗的迭代机制是否存在」，并把不依赖方向裁决的真值修复落掉。

## 3. 已完成

### 3.1 核查结论（静态证据，2026-10-27）

晶体核心：

- 规模：117 个 `.rs`，57,618 行；1,179 条测试（内核 844 + 插件 335）。
- 生产接线：59 处跨模块引用，集中在 `nt_crystal_smelter`、`nt_train_export`、`nt_crystal_serve`、`ntcode`。
- 生产闭环真实存在：
  - `CrystalEngine::full_refine`（`engine.rs:256`）：摄入 → 觉醒 → 经验镜像 → 因果规则 → 熔炼/进化 → 巩固 → 遗忘 → 保鲜期；
  - `nt_crystal_smelter` 主循环（`nt_crystal_smelter.rs:944/1021`）：拉取 → 对话 → 熔炼 → 落盘 → 回流 → 漫游。
- 未接线的自迭代闭环：
  - `NtSelfIterate::run` 全仓仅 4 处命中，全在自身测试；
  - `NtAwakenLoop::cycle` 只被 `nt_orchestrator.rs:143` 调用；
  - `NtOrchestrator` 只出现在插件注册表与 `mod.rs` re-export；
  - `CrystalPlugin` trait（`nt_plugin.rs:28`）是纯元数据契约，没有 `run` 方法。
- 判分器自承认无判别力：`nt_awaken_loop.rs` 注释写明词法分结构性钉在 0.4 附近，`score_saturated` 用于暴露「门无判别力」。
- 残留：`engine.rs.bak`、`evolution.rs.bak` 在树内但被 `.gitignore` 的 `*.bak` 忽略；`nt_crystal_reasoning.rs` 有他窗 +13 行 WIP。

红蓝对抗：

- `deliberate`（`nt_panel_debate.rs:608`）：单轮。按均值分 Pro/Con/Neutral，`rounds` 数量等于意见数（测试断言 3 条意见 → 3 条记录），没有第二轮重新取证。文档旧写「3 轮辩论」已订正。
- 唯一生产消费者：`nt_arch_debt` bin，经 `nt_arch_rules.rs:469` 调 `deliberate`；红方分数是 `1.0 - 蓝方分数`，是镜像而非独立证据。
- `l6_meta/coordination/nt_governance/red_team`：8 类漏洞 + 7 种攻击，零消费者；旧文档写 50+/20+，已按实数订正并加计数测试。
- `l3_embodiment/nt_shield/scanners/red_team`：908 行，campaign 有 turn 循环，但 `simulate_response` 是规则模拟器；唯一消费者是 `neotrix-core/tests/nt_shield_integration.rs`。
- `nt_shield/adversarial_pipeline.rs`：7 阶段防御链，零消费者。
- 晶体本体没有红蓝；最接近的是 `adversarial_ok`（正/反向链互查，`nt_crystal_reasoning.rs:863`）与 `verify_robust`（子集稳健，`nt_awaken_loop.rs:294`），均为自检。

结论：单轮红蓝评分存在；「攻 → 改 → 再攻」的红蓝迭代机制不存在。

### 3.2 本窗落码（提交 `520e549a7`）

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l6_meta/coordination/nt_governance/red_team/mod.rs` | 文档按实数订正（8/7）；新增 3 条测试：条数、名字唯一、难度在 0..=1 |
| `.../red_team/vulnerability.rs` | 头注 50+ → 8 |
| `.../red_team/attack.rs` | 头注 20+ → 7 |
| `.../nt_governance/mod.rs` | red_team 描述改为「分类目录（无执行器/无生产消费者）」 |
| `neotrix-core/src/l3_embodiment/nt_shield/scanners/red_team/mod.rs` | 补边界注：模拟器 + 仅集成测试消费者 |
| `neotrix-core/src/l5_cognition/nt_core_gate/nt_panel_debate.rs` | `deliberate` 文档改为「单轮」，明确 `rounds` = 意见数 |
| `neotrix-core/src/l5_cognition/nt_core_gate/tests.rs` | 新增 `deliberate_rounds_track_opinion_count_not_iterations`（2 条意见 = 2 条记录） |

### 3.3 验证状态

- `cargo check -p neotrix --lib --tests`：0 errors，23 warnings（均为既有命名告警）。
- 定向 lib 测试：两次被 SIGKILL。第一次与 `tauri build` / `clippy --workspace` 并发；第二次在仅剩 tauri 构建时仍被中断。未取得 pass 证据，不能声称测试全绿。
- 提交归属门：`check-commit-attribution.sh --commit 520e549a7 --declared <7 文件>` → `rc=0 undeclared=0`。
- `git cat-file -t 520e549a7` → `commit`。

## 4. 正在改的文件

无。本窗 7 个文件已提交且 `git status` 干净。

工作树其余 96 处未提交改动均为他窗 WIP，本窗未触碰、未提交。

## 5. 下一步（按优先级）

1. **先定红蓝迭代的攻防对象**（未定则不要写通用引擎，容易变成剧场）：
   - 方案 A：`nt_shield` 红队。落点 `l3_embodiment/nt_shield/scanners/red_team/ratchet.rs`；红方产新载荷，蓝方跑现有 28 条 audit 规则，失败用例冻结成回归集，棘轮只允许通过率上升。外层可复用 `plugins/scripts/ops/nt_harness.py` 的冻结输入 + baseline。需要先接真实被测目标（当前 `simulate_response` 是模拟器）。
   - 方案 B：晶体自迭代。把 `NtSelfIterate::run` 接进 `nt_train_export` 的 refine 路径或 `nt_crystal_smelter`，但**必须先有 held-out eval provider**；不要用语料内词法分（已证无判别力）。同时建议给 `NtSelfIterate` 加「准确率下跌即停」的 opt-in 棘轮。
   - 方案 C：架构债。把 `rank_layer_debts` 的单轮镜像红方改成多轮证据累积（结构 → 基线 → 文件存在性 → 近期改动），每轮红蓝各加一条独立证据，收敛后出排序。落点 `l6_meta/coordination/nt_arch_rules.rs`，消费者 `nt_arch_debt` bin。
2. **重跑定向测试**：等并发构建结束，用
   `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 RUSTC_WRAPPER="" cargo test -p neotrix --lib '<filter>' -- --test-threads=1`，
   或 `bash plugins/scripts/ops/nt_test_lib.sh --quick`。链接期 SIGKILL 是本机主要失败点，不是断言失败。
3. **清残留（低风险）**：
   - `TODO.yml` 的 `fix-agent-loop-duplicate-mod-decl` 已过期（HEAD 实测 `pub mod agent_loop` 只有 1 处），按蜕皮制可退场；注意 TODO.yml 是共享台账，动前先看 `git status --porcelain TODO.yml` 并走 `nt_molt.py --check`。
   - `engine.rs.bak` / `evolution.rs.bak` 被 gitignore 忽略，确认无人认领后可删或移入 `.backup/`。
4. **文档滞后（可选）**：`docs/architecture/misc/roadmap/EVOLUTION-ITERATION-ROUTE-2026-10-23.md` 仍把 X-1/X-2/X-6/X-7 标「待做」，代码里激活值、三次呼唤门、`nt_ingest_loop.py`、跨茧修复都已在。

## 6. 阻塞点

- 本机有他窗 `cargo-tauri tauri build` 等并发构建，lib 测试链接期被 SIGKILL。CI 承担全量；本机应按 `nt_test_lib.sh` 的定向档跑。
- 红蓝迭代的攻防对象未裁决（晶体 / 盾 / 架构债），未定前不写通用框架。

## 7. 给接手会话的话

- 先读本文件，再跑 `git status --short` 与 `git diff --stat` 核对；主工作树含 96 处他窗 WIP，不要据工作树现状判 file:line 失效。
- 提交只用 `bash plugins/scripts/ops/nt_commit_safe.sh --declared <清单> --message "<信息>"`；禁止 `git add -A`。
- 不要动未声明且近 10 分钟有改动的 `.rs`；本窗没有 worktree。
- 复现核查结论的入口：
  - `rg -n "deliberate\\(" neotrix-core/src`
  - `rg -n "NtSelfIterate::run|awaken\\.cycle" neotrix-core crates`
  - `rg -n "red_team" neotrix-core/src/l6_meta/coordination/nt_governance`
  - `sed -n '600,660p' neotrix-core/src/l5_cognition/nt_core_gate/nt_panel_debate.rs`

## 8. 收工自查

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（2026-10-27 12:07 CST，提交后）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
[worktree-gate]  **主树**：96 处未提交 | target 8359M（只报告，不影响退出码）
[worktree-gate]    主树未提交改动不在任何提交里（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（共享 index 下禁 -A）
------------------------------------------------------------
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 兜底 patch 存量：31 个 / 26M（超7天未认领 18 个，认领后自行删除）
```

本会话新建 worktree：无。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本窗 7 个文件（见 §3.2） | 真值修复 + 3 条计数测试 + 1 条边界测试 | 已提交 `520e549a7` |
| 其余 96 处未提交改动 | 他窗 WIP（desktop-ui / game / design-tokens / crystal reasoning 等） | 未触碰，留给对应窗口 |

### 8.3 门状态

- `nt_worktree_gate.sh check`：exit 0（主树有他窗未提交，脚本只报告）。
- `cargo check -p neotrix --lib --tests`：0 errors / 23 warnings（既有命名告警）。
- 定向 lib 测试：未取得 pass 证据（SIGKILL，环境原因）。下一次接手必须重跑，不得沿用本件的「check 通过」当作测试通过。
- 分层/命名门：未跑；本窗只改文档与测试，未动跨层依赖。

### 8.4 记录硬核验

- `git cat-file -t 520e549a7` → `commit`。
- 提交文件集与声明集：7 / 7，`undeclared=0`，`check-commit-attribution.sh` rc=0。
- 时间戳：`date` 实测 `2026-10-27 12:06:26 CST`。
- TODO.yml：本窗未改（`git status --porcelain TODO.yml` 空）。
- `.bak` 文件：`git check-ignore -v` 确认命中 `.gitignore:213:*.bak`，未纳入提交。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| 待接手窗 | 2026-10-27 | `520e549a7` 是否只含声明 7 文件；`deliberate` 是否仍为单轮；red_team 实数是否 8/7 | 未核 | 待非作者读；建议 `git show --stat 520e549a7` + `sed -n '600,660p' .../nt_panel_debate.rs` + `cargo test -p neotrix --lib catalogue_counts_match_documented_numbers` |

未核不等于通过；接手方需在开工前补这一栏。

### 8.6 破损归属

- 本窗未引入编译破损：`cargo check -p neotrix --lib --tests` 0 errors。
- 测试 SIGKILL 属环境（并发构建 + 链接峰值），不是断言失败；依据 `nt_test_lib.sh` 文件头已记录的同类失败模式。
- 23 条命名告警为既有债（`nt_trade_money.rs` 等），非本窗引入；pre-commit 亦按既有无新增放行。
