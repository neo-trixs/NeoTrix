# Handoff — neocode C1C2 收官 ＋ dsh/blender/zcode 三源吸收（OSC 通知窗口）— 2026-10-19

> ✅ **本件已于收工时定稿**（2026-10-19）：§8 收工自查全填；`.attest` 章随本件同提交（改后须重 stamp）。

## 1. 会话标识

- 窗口：opencode / deepseek-v4.1-flash-free（主树 = `/Users/neo/Downloads/neotrix`）
- 分支：`feat/multi-agent-absorb-2026-10-08`（**never push**）
- 起始 HEAD：`3f370b1eec1cc22157bcd2b45b13279d2652361b`（会话中未变）
- 日期：2026-10-19

## 2. 目标（一句话）

claude-code 对账兼容臂 **C1（exit 2 → deny）＋ C2（决策双形状）** v2 收官提交；并熔炼吸收 **dsh-TUI ＋ dsh-blender-plugin ＋ zcode visualize** 三源 → neocode OSC 通知 v1.1 落地。

## 3. 已完成（截至预稿时刻）

### A. C1C2 对账兼容臂 v2（✅ 已提交 `aeaa8fa45` ＋ docs 批 `b4777987e`）

- `neotrix-core/src/l1_action/nt_hook_exec.rs`：C1 exit 2→deny ＋ C2 hookSpecificOutput 双形状（**+260/−37**，7 新测）
- 证据链（21:06 全绿）：b13b **B13_VERIFY_OK**（PS0/PS1 24/24 · N1–N6 恰目标红 · RESTORED_OK×6）＋ V 链四腿 0 败（rules 481 · lib 14300p/41i · bin 72 · check 0 error）
- 探针树 `.worktrees/ntprobe_b12` **已 prune-one 回收**（双闸 OK，21:11:28）

### B. OSC 通知 v1.1（dsh-TUI 熔炼，✅ 已提交 `07adf2ded`）

- `crates/nt-neocode-rules/src/nt_neocode_notify.rs`（`NotifyRoute::Osc`＋`OscNotifyKind{777,9,bel}`＋2048B 字节预算＋控制字符卫生＋char 边界截断）＋ `lib.rs` re-export ＋ `neotrix-core/src/bin/nt_neocode.rs`（Osc 臂＋`emit_osc_notice`，TTY 门；非 TTY 回退 stderr 单行）
- 证据全绿：osc_mut2 ps0/ps1 **488p/0f** ／ 四变异各恰 1 红（`EXPECT_OK`×4＋`RESTORED_OK`×4，sha 214311d34627d933）／ smoke 三路字节级实跑（非 TTY 回退 ✓、777/9 帧逐字节 ✓）
- v1 环备忘：ps0 487 全绿／M1 恰红有效／脚本自身计数 bug 误判退出（修入 osc_mut2 并双证据闭环）；v1 环证据由 v1.1 环整体承接

### C. 三源吸收记录（✅ 已提交 `37ffefa7c`，占位全填）

- `docs/architecture/absorption/ABSORPTION-DSH-TUI-BLENDER-ZCODE-2026-10-19.md`（§6 证据全实测填入；179 行新文件）
- 素材（原文＋许可）落盘 `$T/absorb/`；读者注：dsh-blender-plugin 为 job 层增量，zcode visualize 契约只取宿主兼容行

## 4. 正在改的文件（逐个列）

| 文件 | 状态 | 去向 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_hook_exec.rs` | ✅ 已提交 | `aeaa8fa45`（C1C2 v2，260+/37−） |
| `crates/nt-neocode-rules/src/nt_neocode_notify.rs` | ✅ 已提交 | `07adf2ded`（OSC v1.1 三文件批） |
| `crates/nt-neocode-rules/src/lib.rs` | ✅ 已提交 | 同上 |
| `neotrix-core/src/bin/nt_neocode.rs` | ✅ 已提交 | 同上 |
| `docs/architecture/absorption/ABSORPTION-DSH-TUI-BLENDER-ZCODE-2026-10-19.md` | ✅ 已提交 | `37ffefa7c`（记录单文件） |
| 本件 ＋ `.attest` | 定稿中 | 随收工提交（`--only` 两文件） |

## 5. 下一步（按优先级）

1. 【跑中】主树最终 `cargo xl`（21:19 发车，日志 `$T/final_xl.log`；主树当前态＝exec v2＋rules v1.1 组合的首次全量 lib 测试）→ 结果入 §8.3
2. xl 绿后：本件 §8 定稿 → `nt_handoff_attest.py stamp`＋verify rc=0 → `--only` 提交本件＋attest
3. 三载体对账收尾：`nt_molt --check` ✅（收工时实测：21 条 0 违规）／session 任务账勾净／§3 表 ✅
4. 汇报：claude-code 收官＋三源吸收判定＋C3/C4 待裁项（BLOCK_F 锚）

## 6. 阻塞点

- **无硬阻塞**（历史注：两后台链曾受他窗全量构建 CPU 争用、相位时长约安静机 2-3 倍；均已全绿终结——b13b 21:06、osc_mut2 21:13、smoke 21:16、收工 xl 21:19 发车）
- Wave D 真机五格：环境触发（未动）
- **C3（asyncRewake）/ C4（`${tool_input.*}` 变量展开）**：claude-code 对账面既定悬挂项，待用户裁定（证据锚：BLOCK_F 清单——C3=`nt_neocode_hook_run.rs:46`＋`nt_hook_exec.rs:560-568`＋`nt_neocode_config.rs:619-621`；C4=payload 无入参 `nt_neocode.rs:1077/:1096-1101`）

## 7. 给接手会话的话

- 主树 HEAD：本窗 4 提交 —— `aeaa8fa45`（C1C2 代码）→ `b4777987e`（C1C2 docs）→ `07adf2ded`（OSC 代码）→ `37ffefa7c`（三源记录）；剩余未提交＝本件（定稿后随收工提交）；`$T` 树外资产照旧
- 全部脚本/日志在 `$T` = `/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode`：`b13b_combined.sh` / `b13_verify.py` / `osc_mut.sh` / `osc_mut2.sh` / `osc_smoke.sh` / `osc_commit.sh` / `osc_commit_msg.txt` / `osc_notify_v1.rs`（v1 BASE 快照，sha 校验用）/ `c1c2_vchain.sh` / `c1c2_vchain_parse.py` / `c1c2_commit.sh` / `c1c2_prune.sh` / `c1c2_docs_batch.sh` / `apply_docs_batch.py` / 各 `*.log`
- ✅ v1.1 已施（notify.rs sha `214311d34627d933…`）；v1 快照 `$T/osc_notify_v1.rs` 仅存查档。osc_mut v1 环于 M1 后脚本自身计数 bug 误判退出（`^test .* FAILED` 同时匹配汇总行，已修 osc_mut2 为 `^test .* \.\.\. FAILED$` 并双证据闭环：合成夹具 1/0＋真实日志新 1 旧 2），trap 已还原、无残留
- ⛔ `osc_mut2.sh` M3/M4 锚点要求 v1.1 文本逐字节一致（12 空格缩进＋全角「：」＋多行 if-else 形状）；应用后若 `--check` 有异，先看是否 rustfmt 想把 else-if 收单行（`single_line_if_else_max_width=50` 下不会）——**只修我方行、勿碰 :282 既有漂移（v1 时为 :270，随插入下沉）**
- 提交一律 `--only` 逐文件＋提交后 `git log -S` 归属自查；index 里他窗暂存 `neotrix-core/tests/nt_trade_pg_e2e.rs` **勿动**
- `run2` 日志头部含 run1 旧行（`20:04:08`＋`B13_VERIFY_FAIL`）——甄别勿混，run2 行＝`20:11:40`＋`incremental=0(sccache)`

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `nt_worktree_gate.sh check`（21:19 实测）：worktree=1（他窗 `ui-rel2`：19 脏｜近 3h 有 .rs 改动 ⇒ **勿删**）；**主树 42 处未提交**（本窗仅剩本件；其余为他窗在途）；GATE_EXIT=4（因主树未提交告警；本窗件已逐批提交）
- 本会话链运行处 `.worktrees/ntprobe_b12`：**已 prune-one 回收**（21:11:28；双闸 OK：`probe_dirty_after_checkout=0`＋`GATE2_BRANCH_OK`；前置 `PRE_OK` 主树已含 hookSpecificOutput 提交）
- 本会话未新建其他 worktree ✓

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `nt_hook_exec.rs` | C1C2 v2 | ✅ 已提交 `aeaa8fa45`（＋docs 批 `b4777987e`） |
| `nt_neocode_notify.rs` / `lib.rs` / `nt_neocode.rs` | OSC 通知 v1.1 | ✅ 已提交 `07adf2ded` |
| `ABSORPTION-DSH-TUI-BLENDER-ZCODE-2026-10-19.md` | 三源吸收记录 | ✅ 已提交 `37ffefa7c` |
| 本件 ＋ `.attest` | 交接 | 随收工提交（`--only` 两文件） |

### 8.3 门状态

- **`cargo xl`（主树最终，21:19 发车）**：`FINAL_XL_RC=0` —— `test result: ok. 14336 passed; 0 failed; 41 ignored`（70.44s；主树当前态＝exec v2＋rules v1.1 组合首次全量；日志 `$T/final_xl.log`）
- **`nt_lock_audit.py` 重跑**（.rs 全改后）：`[lock-audit] 扫描 neotrix-core/src — 可疑 0 处`，`AUDIT_RC=0`
- **fmt check**（钉版 rustfmt）：唯一 diff＝`:282` 既有漂移（render_line 测试，非本窗引入；随插入从 :270 下沉）⇒ 本窗行全 clean
- **门红归因**：无本窗引入红。历史门红一处＝osc_mut v1 `EXPECT_FAIL`（脚本计数 pattern bug；已修复＋双证据闭环，非代码缺陷）
- **gate**：worktree-gate `GATE_EXIT=4`（主树未提交告警含他窗；见 §8.1）／`nt_molt --check` rc=0

### 8.4 记录硬核验（2026-10-18 增）

- ☑ 关键动作当轮硬验（提交后 `git show`/`git log -S` 归属自查；sha 逐字节核（`RESTORED_OK`×4）；`ls -la` BIN；计数对照 487→488）
- ☑ 时间戳实测（本件全部时间点为当轮实取，⛔ 无凭印象项）
- ☑ 三载体对账（`nt_molt.py --check` rc=0 零违规 ✓ ／ session 任务账收工勾净 ✓ ／ 本件 §3 状态表全 ✅）
- ☑ 重章（`stamp`＋`verify` rc=0，见同目录 `.attest`；本件提交前已执行）

## 9. 追加：C3／C4 裁决执行（2026-10-19 同夜，本窗第二阶段）

### 9.1 裁决（用户令「执行核心建议」）

- **C4 全量落地**：C4a＝Pre/Post payload 增 `tool_input` 对象（Run→`goal`／Exec→`prompt`／兜底→`args`；64KiB 同律截断＋`…[truncated]` 尾标）；C4b＝mcp_tool `input_json` 内 `${tool_input.<单级键>}` 代换（fail-closed，§D8.11 同律）。
- **C3 维持挂起**：①②锚点为同一缺失物（宿主轮次通道）——无消费不建；回访判据＝会话型宿主 hook 送达面立项。裁定全文＝吸收记录 `ABSORPTION-CLAUDE-CODE-HOOKS-2026-10-19.md` §5。

### 9.2 实现与提交

- 代码批 `1f47256af`（`--only` 4 文件，329+/6−）：rules `nt_neocode_hook_run.rs`（`interpolate_tool_input`＋`is_tool_input_key`）／rules `lib.rs`（re-export）／core `nt_hook_exec.rs`（`substitute_tool_input_args` 树遍历＋`run_hook_mcp` 接线：解 args→代换→注 `hook_event`）／bin `nt_neocode.rs`（`tool_input_value`／`cap_hook_input`＋两 payload）。
- 测试 4 枚：rules `interpolate_tool_input_substitutes_and_fails_closed`／core `mcp_tool_input_substitution_reaches_args_and_fails_closed`（含嵌套＋fail-closed 四态＋无新帧断言）／bin `hook_payload_carries_tool_input`／`hook_payload_caps_tool_input_at_64kib`（char 边界回退）。
- 形状/子集裁定见设计 §D8.13＋记录 §5.1/§5.2（含「不做解析期预检」的反向护栏理由）。

### 9.3 探针与计数（隔离树 `ntprobe_c4` @ `1f47256af`）

- **PS0/PS1**（三靶测 rules `interpolate_tool_input`／core `mcp_tool_input`／bin `hook_payload`）：首尾全绿；干净检出全量＝**rules 489/0 · lib 14305p/0f/41i · bin neocode 74/0**。
- **M1**（fail-closed 摘除：lookup 无值→空串）：rules 1 红＋core 1 红（**同判据跨层**）`RESTORED_OK` rules sha=`48c5a4b51bd2b50f`。
- **M2**（删对象递归）：core 1 红（:1224 顶层串断言）；`RESTORED_OK` core sha=`848493c2422b4b80`。
- **M3**（尾标摘除）：bin caps 1 红（carries 仍绿）；`RESTORED_OK` bin sha=`7992a2c48a6b1b06`。
- **M4**（Exec 键名 prompt→input）：bin carries 1 红（caps 仍绿）；`RESTORED_OK` bin sha=`7992a2c48a6b1b06`。
- PS1 后 `git status --porcelain` 空；探针树按 §9.5 回收。

- 主树实测（含他窗 WIP，提交前）：rules 489/0 · bin neocode 74/0 · lib 14307p/0f/41i（比干净检出 +2＝他窗 WIP 测试）· `check --all-targets` 0 error · lock-audit 可疑 0。
- **计数漂移归因（同夜 §8.3 基线 14336 → 当前）**：他窗 `bc410277e` 抽 `nt-jailbreak-detect` 叶子 crate，taxonomy **36 枚 `#[test]`** 移出 neotrix-core（新 crate 38 测）——本窗 lib 增量仅 +1（新测）；净差 −29 与他窗提交一致，**非本窗缩水**。

### 9.4 门红归因（非本窗）

- `check-fmt-baseline.sh --strict`：新增漂移 2＝`crates/neotrix-neobot/src/nt_owner_auth.rs`（他窗未跟踪）＋`crates/nt-jailbreak-detect/src/lib.rs`（他窗 `bc410277e`）；本窗 4 个 .rs 全在豁免基线内（`fmt-drift-baseline.txt` :260/:267/:357/:641）。
- naming gate：advisory「存量 1533→1530」＝他窗抽取所致，非本窗动作。

### 9.5 交接补充

- 探针树 `.worktrees/ntprobe_c4` 收工即 `prune-one` 回收（见 §9.3 末）。
- 本阶段提交链：`1f47256af`（代码）→ 记录/设计 docs 批 → 本件追加＋re-stamp。
