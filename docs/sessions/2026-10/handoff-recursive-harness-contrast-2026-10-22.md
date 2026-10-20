# Handoff — 递归 harness 补齐「无 ground-truth 时的选择」（2026-10-22）

- 窗口：`handoff-recursive-harness-contrast-2026-10-22`
- 分支：主工作树（HEAD `296f0233b`）
- 交接时间：2026-10-22

## 1. 本次做了什么

把 `google-research/harness2`（commit `1cfe254e8d25b15f37048c3730134686abe60335`，Apache-2.0）的
「没有 ground truth 时怎么选」的方法论补齐进 NeoTrix 的递归 harness 框架。三个代码文件：

| 文件 | 改动量 |
|---|---|
| `plugins/scripts/ops/nt_harness.py` | +727/-20 |
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs` | +293/-32 |
| `neotrix-core/src/entry/consciousness.rs` | +15/-0 |

### 1.1 对比选择两段式

- `select --run DIR --candidates FILE --ballot` 固定匿名选票：候选标签按
  `sha1(task|k|mode)` 种子洗成 `A/B/C`（`nt_harness.py:823` `anon_map`，用
  `sha1(seed|label)` 排序而非 `random.shuffle`，同一输入恒得同一映射），交付物复制到
  `run/ballot/<A>/artifact*`（固定文件名而非原 basename，因为 basename 通常带候选标签），
  `run/ballot.json` 记 anon 映射。选票固定后不接受不同候选集
  （`nt_harness.py:938-944`：anon 不同即报错）。
- `select --run DIR --chosen B --why "..."` 落选择（`nt_harness.py:986` `commit_contrast`）：
  写 `select_mode: "contrast"`、`score: null`、`ratchet_ok: null`。`ratchet_ok` 写 None 而不是
  True，理由写在代码注释里：对比模式没有裁判，也就没有棘轮可过，写 True 等于把「没验」记成
  「验过」。
- 互斥与边界校验：`--chosen` 与 `--candidates/--ballot` 同给直接拒（`nt_harness.py:1043`）；
  缺 `--why` 直接拒（`nt_harness.py:1000`，理由是「没有陈述对比的选择是猜，而猜无法事后复核」）；
  `--chosen` 不在选票上直接拒并列出合法 id（`nt_harness.py:995`）。
- 候选池判据（`nt_harness.py:838` `_contrast_pool`）：有 label、没被标死、交付物文件真实存在。
  缺交付物进 dropped 并带原因，不当 0 分——上游 judge 的判据是「a judge failure is None,
  never a zero」，没测到的东西不能进分母。

### 1.2 证据打包

- `context --run DIR [--candidates FILE] [--obs-trunc N]` → `context/task.md` /
  `context/rollouts/<label>/trajectory.md` / `context/MISSION.md`（`nt_harness.py:639`
  `cmd_context`）。MISSION 只指向磁盘路径，不把证据复制进指令。
- `obs_trunc < 10000` 直接拒（`nt_harness.py:650`，`MIN_OBS_TRUNC = 10_000`，
  `DEFAULT_OBS_TRUNC = 50_000`）。上游理由原文：
  "in the range that fabricates defects"。

### 1.3 rollout 指纹

- `record --run DIR --harness DIR|base` 记 harness 树指纹（`nt_harness.py:185`
  `harness_fingerprint` = 排序后 (相对路径, sha256) 的哈希）。
- `verify --strict` 要求每个 rollout 都有指纹且重算匹配（`nt_harness.py:611-618`）。
  用意写在该函数 docstring 里：没有指纹时，「产物存在」会被当成「跑过」，而换了树的那次
  执行根本无法与旧的区分。

### 1.4 稀疏提案

- `adopt --sparse --base DIR`（`nt_harness.py:205` `_merge_sparse`）：上游 tree.py 的编辑
  契约是「omitted-is-inherited」，提案只写它改的那几个文件，没提到的文件从 baseline 继承。
  完整模式要求提案自带全部 always-on 文件，于是「漏带」和「想删掉」在结构上无法区分——
  提案者忘带一个文件，看起来就像想删它。稀疏模式把这类失败从构造上消掉。

### 1.5 审计扩展

- Python `_audit_run` 按 `select_mode` 分支（`nt_harness.py:588-589`）：`contrast` 走
  `_verify_contrast`（`nt_harness.py:885`），要求 ballot 存在、anon 映射与记录的
  `chosen_anon` 一致、候选数 >= 2。
- Rust `audit_run` 同口径（`nt_core_recursive_harness.rs:409`：`select_mode` 为 `contrast`
  时走对比分支；没写 `select_mode` 的老记录按棘轮语义处理）。
- 新增 `HarnessEvolution` / `HarnessModeEvolution`（`nt_core_recursive_harness.rs:73-88`）：
  ratchet 与 contrast 分开计 `adopted` / `kept_base` / `fell_back`。
- 新增 `surface_names`（`nt_core_recursive_harness.rs:108`）：超过一个值 = 多个可编辑面被聚到
  同一个 runs_dir，那批经验不属同一把尺子；warning 不失败。
- `consciousness_status` 的 `recursive_harness` 块暴露 `evolution` 与 `surface_names`
  （`entry/consciousness.rs:62-76`）。

## 2. 实测证据

- `python3 plugins/scripts/ops/nt_harness.py --selftest` → **64/64 passed**
  （改前同一命令在 HEAD 版上是 `36/36 passed`，本窗用 `git show HEAD:...` 取出 HEAD 版实测对照）
- `cargo test -p neotrix --lib -- nt_core_recursive_harness` → **17 passed**
  （含 4 个新夹具）
- `cargo check -p neotrix --lib` → 零错误
- 变异测试（证明门真能失败，四条各自打红对应判据）：
  - Python `pool < 2` → `pool < 1` ⇒ selftest 红
  - Python `--chosen` 越界不拒 ⇒ selftest 红
  - Rust `bucket.kept_base/adopted` 计数去掉 ⇒ `audit_counts_evolution_per_mode` FAILED
  - Rust `if surface_names.len() > 1` → `if false` ⇒ `audit_warns_on_mixed_surface_names` FAILED

## 3. 必须记录的坑

### 3.1 工作树被重置事故

- 现象：会话中途主工作树 HEAD 被 reset，`nt_harness.py` 与
  `nt_core_recursive_harness.rs` 的未提交改动两次丢失（一次是 stash 被 drop，一次是文件
  回退到 HEAD）。
- 根因：改动长时间只靠交互式 edit 累积，未及时以 patch 形式落盘；共享工作树下别的窗口的
  reset / checkout 会连带抹掉未提交状态。
- 以后怎么做：批量改动优先用 patch 脚本一次性落盘并立即验证，不要长时间只靠交互式 edit
  累积未落盘状态；跨窗口并行时尤其如此。落盘后立刻跑一次门（如 `--selftest`）确认内容真的
  在盘上。

### 3.2 他窗 WIP 导致全量编译失败（诚实记录，非本改动之过）

- 现象：`cargo test` 全量在这些 WIP 生效期间无法跑，报错集中在两处：
  - `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_embed.rs` /
    `kb_search.rs`：`nt_core_memory_budget` 未链接、`cosine_similarity_f32` 未定义
  - `neotrix-core/src/l6_meta/nt_auto_orchestrator.rs:961`：`use nt_agent_identity::AgentPreset`
    但 `lib.rs:45` 未声明该 mod
- 根因：别的窗口在途重构，与本窗改动无关。
- 本改动的有效证据来自：WIP 出现前的定向实测 17 passed ＋ `cargo check -p neotrix --lib`
  零错误 ＋ 本窗改的三个文件在 `--bins` 检查中也无错。

### 3.3 selftest 夹具曾一度是假门

- 现象：`ballot_need_two` 初版用的是「无 artifact」的候选，被别的分支（`_contrast_pool` 的
  artifact 存在性检查）先挡下，导致 `pool < 2` 这个变异存活——即把判据改成 `pool < 1`
  selftest 也不红。
- 根因：夹具的失败点不在被测判据上。这正是 AGENTS.md 反复记的「报 PASS 却结构上不可能失败」。
- 修法：改成「单候选 + 交付物真实存在」，并排到 ballot 固定之前
  （`nt_harness.py:2024-2025` 与 `:2058` 两处注释都写明了这个排序理由：否则会被
  「选票已固定」挡下，根本走不到「候选 >= 2」这条判据）。

### 3.4 always-on cap 违规是既有问题

- 现象：`nt_harness.py scan --tree . --surface .neotrix/harness/neotrix-surface.json --mode repo
  --strict` 报 `always-on content 15271 chars > cap 14000`，rc=1。
- 根因：cap 14000 是 `.neotrix/harness/neotrix-surface.json` 的既有设定，而 `AGENTS.md`
  本身已是 15271 字符。在干净 HEAD 检出里同样复现，与本次改动无关。
- 处置：已在 `TODO.yml` 登记 `harness-always-on-cap-exceeded`（2026-10-22 建条），
  本窗不改 AGENTS.md（那是共享真源，且超帽本身不是本次引入）。

## 4. 未完成 / 下一轮

1. **找一条无量化指标的真实任务跑完整 `ballot → chosen → adopt`**，让
   `evolution.contrast.adopted` 从 0 变 1。可选方向：`security-audit` 之外找一类
   「没有 pass rate 可依、只能靠人读交付物判断」的任务。
2. **没人真的跑过一次 contrast**，所以「对比选择在真实任务上有效」目前仍是推断而不是证据。
   机制已建、门已绿、变异已验，但机制有效性与任务上的实际判断质量是两件事。
3. `AGENTS.md` 15271 字符超 cap 14000 的既有问题待处置（收窄 always-on 段或裁决提帽），
   见 §3.4 与 `TODO.yml` 的 `harness-always-on-cap-exceeded`。

## 5. 相关文件指针

- `plugins/scripts/ops/nt_harness.py`（本窗改动）
- `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs`（本窗改动）
- `neotrix-core/src/entry/consciousness.rs`（本窗改动）
- `plugins/skills/root/recursive-harness/SKILL.md`
- `plugins/skills/root/recursive-harness/references/mechanisms.md`
- `plugins/skills/root/recursive-harness/PROVENANCE.md`
- 上游：`google-research/harness2` @ `1cfe254e8d25b15f37048c3730134686abe60335`（Apache-2.0）

## 8. 收工自查

### 8.1 worktree 去向

本窗临时建的 `/tmp/nt-verify2` 与 `/tmp/nt-harness-clean` 均已 remove，目录不存在
（`ls` 实测两者均 No such file or directory）。`git stash list` 未新增本窗 stash。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `plugins/scripts/ops/nt_harness.py` | +727/-20，对比选择/证据打包/指纹/稀疏提案/审计 | 未提交（本窗不提交，留给属主窗口决定） |
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs` | +293/-32，evolution/surface_names/审计分支 | 未提交 |
| `neotrix-core/src/entry/consciousness.rs` | +15/-0，暴露 evolution 与 surface_names | 未提交 |

### 8.3 并发窗口与文件归属

`nt_harness.py` 与 `nt_core_recursive_harness.rs` 在会话期间被外部重置过两次（见 §3.1），
改动已恢复并经 selftest 64/64 与 cargo test 17 passed 复核。当前主工作树 `git status --porcelain`
仍有他窗多处 WIP（`crates/neotrix-neobot/src/bin/neobot.rs` 为 `UU`，另有
`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/*`、`neotrix-core/src/l6_meta/nt_auto_orchestrator.rs`
等他窗在途文件），本窗只碰上面三个文件。

### 8.4 门状态

- `python3 plugins/scripts/ops/nt_harness.py --selftest` → 64/64 passed
- `cargo test -p neotrix --lib -- nt_core_recursive_harness` → 17 passed
- `cargo check -p neotrix --lib` → 零错误
- `nt_harness.py scan --mode repo --strict` → rc=1，红点为 §3.4 的既有 always-on cap 问题，
  干净 HEAD 检出同样复现，非本窗引入

### 8.5 记录硬核验

- 三个改动文件的改动量用 `git diff --numstat` 现取（727/20、293/32、15/0），未凭印象写。
- selftest 计数跑了两次：工作树版 `64/64 passed`，`git show HEAD:` 取出的 HEAD 版
  `36/36 passed` ⇒ 「从 36 涨到 64」是对照实测，不是推算。
- Rust 17 passed 是本窗收尾时重跑的结果（`cargo test -p neotrix --lib --
  nt_core_recursive_harness` → 17 passed, 14953 filtered out）。
