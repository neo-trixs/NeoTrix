# NeoTrix — Agent Guide

> **指针守恒**：本文件只存「判据 + 去哪读」，不存快照正文。全量索引 `docs/architecture/misc/misc/README.md`；代码面 wiki `docs/architecture/misc/core/CODEBASE-WIKI-2026-09-21.md`（2026-10-19 勘误：旧指针 `docs/architecture/README.md` 与 `docs/architecture/CODEBASE-WIKI-2026-09-21.md` 实测不存在，缺 `misc/misc`、`misc/core` 前缀）；查文件用 `glob`/`grep` 现查。
> **引用规则**：按**章节名**引用，⛔ 不用行号（`TODO.md` 曾写 `AGENTS.md:53` 指 R-P199，实际漂到 65 行）。

## Skill Routing

**闭环**：点选/标注 → 定点 → 最小改动 → 单测验证。**无定点不改。**
**最小改动 = ponytail Ladder**：①需要存在吗 ②仓内已有吗 ③标准库有吗 ④平台原生有吗 ⑤已装依赖有吗 ⑥能一行吗 ⑦否则最小可用+附一小测试。Lazy about solution, never about reading（先读触达代码再选级）。
`python3 plugins/scripts/ops/nt_locate.py --component X --source-file Y`（选择器 → 文件:行）；索引可能陈旧（`--audit` 曾显示 3 天前、476 缺失）⇒ 改用 grep 定点。

| 我要做的事 | 走哪条 | 判据在哪 |
|---|---|---|
| 日常改码 | 定点→最小改→`cargo xl`（`= cargo test -p neotrix --lib`） | Always-On Core Rules · Build |
| 结构性改动 | `cargo clean && cargo build` **跑两遍** | Build |
| 跑重型构建前 | `nt_mem_gate.sh` 非 0 则**禁止起构建** | Test |
| 改完 `.rs` | `nt_lock_audit.py` 重跑，**禁止沿用旧值** | Test |
| 找「该跑哪个脚本」 | `make find QUERY="死锁"` / `nt_find.py <意图>`（102 条，每条带「何时别用」） | Key Locations |
| 删 worktree / 收工 | `nt_worktree_gate.sh prune`，**禁手删目录** | Always-On Core Rules |
| 接外部技术 | 同会话接到生产可用，否则不算做完 | Always-On Core Rules |
| 做 harness 自进化实验 | `recursive-harness` skill + `nt_harness.py`（冻结评测·棘轮·经验库；产物每 tick 由 `nt_core_recursive_harness` 审计并内化到 NT-META） | `plugins/skills/root/recursive-harness/SKILL.md` |
| 扫出告警 | **先读现场证实/证伪**，再决定动不动 | Always-On Core Rules |
| 关窗口前 | 收工义务 3 步 | Always-On Core Rules |

## Architecture

### §4.2 目录 / 命名 / facade（代码面引用此锚点）

- 分层 `l0_substrate`→`l6_meta`，模块名一律 `nt_` 前缀；层归属真源 `.neotrix/layer-map.json`，裁决表 `docs/architecture/misc/misc/OWNERSHIP.md`。
- **改跨层引用的唯一合法通道是「消费方自己那层」的 facade**；走目标层 facade 无效（`neotrix::{A,B}` 不匹配 `mod::Name` 搜索式，2026-09-30 据此删掉活代码）。
- ⛔ `neotrix-core/src/neotrix/` 曾是**不参与 L0–L6 的第二棵树**（2026-09-28 实测 129 文件，完全逃过 `check-layer-deps.sh`）；2026-09-30 B 方案回流后**仅剩 1 个 re-export 门面**（`mod.rs`，40 行，真身已迁至 L0–L6 各层）。`nt_jev` + `nt_crystal_core` 仍是**活路径**（L1 有 6 个消费者），**勿当死代码删** ——「导出 ≠ 调用」已错过 3 次。详见 `DIR-REMEDY-2026-09-28.md §2.5`。
- ⚠️ **同名 ≠ 同一符号**（换错了 `cargo check` 不报错）；门**分不清字符串字面量**；批量改道须自查有无改到注释行。详见 `RUST-STANDARDS.md §17`。
- 唯一图纸 `NEOTRIX-MASTER-BLUEPRINT.md`（D-00~D-16）· 架构现状 `ARCHITECTURE.md` §13 起 · 模块台账 `ARCHITECTURE-MAP-ROADMAP-V2.md` §11 起。

### §6 正典索引（架构台账裁决，代码面引用此锚点）

架构台账、唯一图纸、吸收规则、方法论教训的完整索引见 `Key Locations`。

## Always-On Core Rules

- **`#![forbid(unsafe_code)]`** —— 永不加 `unsafe`。生产代码禁 `unwrap`/`expect`/`panic!`，错误用 `?` 传播。
- **R-P16** 编辑后**必须重读文件**验证落盘；禁整文件覆写他人内容。**R-P79** 外部技术**必须同会话接到生产可用**（导出 ≠ 接入）。
- **捷径留痕**：故意走的捷径写 `shortcut: <事>+何时回访` 注释，防"以后"变"永不"。
- **提交用 `git commit --only <我的文件...>`** —— 共享 index 下「暂存区核对」与「提交」**不原子**。⛔ pre-commit 门防不了；`--only` 也挡不住别人把你扫进他的 commit ⇒ **提交后必须 `git log -S` 自查归属**。补救见 `docs/sessions/2026-09/handoff-commit-only-2026-09-29.md`。
  - **共享工作树：逐文件判「纯注释」才可提交**（2026-10-21 立规，治「同文件含他窗 hunk」）—— `--only` 取工作树内容 ⇒ 同文件里他窗的 hunk 会被一起带走。**可操作判据**：逐文件算「非注释新增行数」与「删除行数」，**两者皆 0** 的文件是本窗纯改动 ⇒ 可安全提交；含代码改动的文件**整区暂缓**并留存补丁与目录副本，待他窗提交其改动后再合入。实测：nt_shield 区 81 个改动文件 → 43 个纯注释可提交、38 个暂缓（其中含他窗在途重构）。⛔ 另：**`pub _Foo` 是公开 API**（下划线只是命名约定，不是可见性）⇒ 删它属破坏性变更，判「可删」前必须确认可见性。
  - **机械版自查**（2026-10-21 立门）：`bash plugins/scripts/check-commit-attribution.sh --commit HEAD --declared <声明清单>` —— 断言「commit 文件集 ⊆ 你声明的路径集」，多出来的逐个点名（rc=1）。无声明输入时本门返 **rc=2**（判据没生效），**不许当绿**。声明清单 = 你 `--only` 时用的那份路径列表，最省事的做法是先把它写进一个临时文件再提交。门自证 16 态：`--selftest`。边界：**同文件内**他窗的 hunk 混进你已声明的文件时，文件级判据看不见（要 `--patch` 逐行对账）。
  - **安全提交三步**（2026-10-21 立规，治共享 index 的**双向**污染）：① 用 `bash plugins/scripts/ops/nt_commit_safe.sh --declared <声明清单> --message "<信息>"` 提交 —— 它走**临时索引**（`GIT_INDEX_FILE` + `read-tree HEAD`）⇒ 提交只含你声明的路径，**共享 index 完全不动**（实测共享 index 里常躺着别窗的暂存文件，直接 commit 就是夹带）；② 提交后它把**你自己的文件**在共享 index 里的条目复位到 HEAD ⇒ 把别窗扫进来的「你的旧副本」踢出（只动你声明的文件，别窗的不动）；③ **台账生存检查** —— 若本次提交动了 `TODO.yml` 这类**整文件台账**，提交后必须验「你新增的条目仍在 HEAD」：`git show HEAD:TODO.yml | rg -c '<条目 id>'` 逐条验。实测两次被别窗**基于旧 HEAD 的整文件提交**静默回退（提交在史里、内容却不在 HEAD）⇒ 「提交成功」不等于「你的内容还在」。自证：`bash plugins/scripts/ops/nt_commit_safe.sh --selftest`。
  - ⚠️ **`--only` 取的是这些路径的「工作树」内容，无视 index**（2026-10-12 实测：用 `hash-object`+`update-index` 把 index 换成「HEAD + 仅我的 hunk」想排除同文件里他人的 WIP，被 `--only` 彻底绕过，他人 83 行随提交进入）⇒ **共享工作树里 `--only` 无法排除同文件的他人 hunk**；要真拆分必须先把他人的 WIP 移出工作树。`plugins/scripts/pre-commit-naming-check.sh` 会在「index 与工作树不一致」时告警。
- ⛔ **禁止向 GitHub 推送源码**（2026-10-20 用户指令，硬规）—— GitHub 端仓库 `neo-trixs/NeoTrix` **只保留项目介绍内容**（`README.md` / `docs/` / `assets/` / `profile/` / `CONTRIBUTING.md` / `SECURITY.md` / `CHANGELOG.md`）；2026-10-20 已删除旧仓库并以新历史重建（`main=d06af4d` 单提交、`gh-pages=b3971ef` 单提交，旧 commit SHA 一律 422）。⇒ ⛔ 任何 `git push` 携带 `neotrix-core/`、`crates/`、`Cargo.toml`、`.github/`、`deploy/`、数据文件等源码/构建产物即**违规**；本地分支（含 `feat/multi-agent-absorb-2026-10-08`，其历史含完整源码）**只作本地开发**，⛔ 不推。推送前自查两步：`git show --stat <待推 commit>` 无源码路径 ＋ 远端 refs 仅 `main`/`gh-pages`（`git ls-remote --heads origin`）。已落地的本地防护：repo-local `push.default=nothing` ＋ 已删该分支 upstream（解除须用户明确指令）。现状、取证与后续防护任务见 `docs/sessions/2026-10/handoff-github-docs-only-2026-10-20.md` ＋ TODO.yml 条目 `github-docs-only-guard` / `github-push-ban-policy`。
- **新门必须先证明自己会失败**（2026-10-12 立规）—— 依据：同日一个新门自身失效**三次**，其中一次是「摘掉被拦的接线它仍 PASS」，即项目已记录的「**报 PASS 却结构上不可能失败**」。判据：① 新门配 `--selftest` 合成夹具（死/活两态都必须判对）；② 改判据的测试须有变异证据（去掉守卫 ⇒ 见红）。⛔ 报 PASS 比报东西更危险。
- **同文件不要两个窗口并行改**（2026-10-12 立规）—— 「提交夹带他人 WIP」这一类**无法可靠自动化**：实测 8 个近期提交作者**全是 `openhands`**，git 元数据分不出窗口 ⇒「这处改动是谁写的」不可判定，任何据此的钩子都会退化成「静默通过」的门。⇒ 靠约定：改前 `git diff <file>` 确认无他人 WIP；要提交的文件若含非本会话改动，**要么移出工作树要么说明**，⛔ 别在 index 上做拆分再指望 `--only` 生效（见上条）。
  - **文件归属约定（最省事的根治，2026-10-12 补充）**：开工前先声明要动的文件列表；⛔ 不碰不在自己列表里、且**近 10 分钟内有改动**的 `.rs`（判据 `find <file> -mmin -10`）。同日实测两次归属错乱：一次 `--only` 把他窗 83 行卷进我的提交，一次**反向他把我的改动卷进他的提交**（`--only` 取工作树内容 ⇒ 谁先提交谁带走全部）。
  - ⛔ **变异探针不得在工作树里停留**：他窗随时可能提交，探针会被提交进主干（2026-10-12 实测：`cmd_print` 的装载调用一度被探针注释取代）。还原后**立刻提交**。
- **R-GRAN 否定断言须无截断取证**（2026-10-12 立规）—— 依据：用 `rg … | head -N` 枚举调用点，前 N 行被同文件测试占满，生产调用点被截掉，却据此写下「无生产调用方 ⇒ 不可达」并写进报告与交接文档，后被证伪。**截断的 grep 只能支持「存在某调用点」，不能支持「不存在」这类关于整体的断言**；否定断言用无截断枚举或 `rg -c` 计数，并优先用门（如 `check_tool_entrypoints.py`）判定。 **2026-10-21 升级**：否定断言还须带**对照探针** —— 本机 `rg` 在**重 I/O 竞争**（同机 54 个并发 cargo/rustc）下会**静默返回 0**（rc=1、无 stderr、无输出），同命令稍后又正常 ⇒ 只跑一次 rg 的「全仓 0 引用」结论**不可信**。做法用 `plugins/scripts/ops/rg_reliable.py`（对照探针 + `git grep` 异源兜底 + 词边界 `-w`）；探针不健康 ⇒ 结论判「不可信」而非「0 命中」。实测两次翻案：40 个「已删符号零引用」一度全不可信；某批「映射节点未接线」判成 39/39 未接线（**假**），可靠计数后为 39/39 已接线。
- **收工义务**（违反即阻塞）—— ① `nt_worktree_gate.sh check`；② 自己开的 worktree 走 `prune` 收掉；③ 写 `docs/sessions/<YYYY-MM>/handoff-<窗口>.md`（2026-10-17 熔炼后：交接写入当月子目录），模板 §8「收工自查」**必填**；④ 「他窗/环境问题」类归因若被证伪，须在原记录处书面纠正、不删原判（2026-10-14 实测：错误归因差点埋掉真 bug）。依据 2026-09-28 实测 22 worktree 占 28G、**850 处未提交改动不在任何提交里**。⑤ 交接 stamp：`docs/sessions/<YYYY-MM>/handoff-<窗口>.md` 写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp` 留章（改后重 stamp；防无声篡改）。
- **并行**：同一工作区只留 **1 个 watcher**；⛔ 禁多窗口同时跑 `--all-targets`/`--test` 全量构建。`stash pop`/`checkout --` 前**先喊一声**。
- **R-SCAN 扫描器告警 ≠ 缺陷**：扫描告警**先读现场证实/证伪再动代码**（`nt_lock_audit` 12 条里 2/3 是误报）；**裸 grep 命中不构成证据**，本仓把禁词**当数据持有**（`nt_meta/scanner.rs` 扫禁词、`nt_laws.rs` 夹具），注释/字符串里的命中全是误报 ⇒ 判据走 `nt_topology.py` 或 `nt_locate --component`，**grep 只找候选行，不下结论**；**手推 ≠ 实证**，须喂真实代码形态跑；**门记录必须带核实时间戳**，改 `.rs` 必须重跑。
- ⛔ **新门先审有无写操作再干跑**：判别标准是除 `du`/`df`/`ps`/`git status` 等只读命令外不得有写操作——反引号在 bash 里不是排版，2026-09-29 实测因此删掉 115.2 GiB 且当时有 4 个他窗 cargo 在构建（详见 `LESSONS-2026-09-24.md` §五 R36–R46）。
- **门记录纪律**：改 `.rs` 必须重跑 `nt_lock_audit.py`；只改非 `.rs` 可沿用。历史：22:52 之前本文长期写「0 命中」而实际 12 条 —— **陈旧门记录会让下一个 agent 去「修」正确代码，比没有门更危险**。唯一一次非 0：2026-09-27 22:52 实测 3 条（1 真死锁 + 2 误报），修真死锁后归 0。
- ⚠️ 本机 `rg -E` 静默返回 0（`unknown encoding`）⇒ 一律用 `rg -n`，且**不得用 `2>/dev/null` 吞 stderr**，零命中先确认退出码 1 而非 2。
- 细则：锁/构建/卡死判别/Git/修 bug/字节安全/取证粒度 → `RUST-STANDARDS.md §17`（§17.11 取证粒度纪律是收工必翻）。

## Shared Language

指针守恒 = 判据 + 指针，不存快照。命名空间：`R-P*`（硬规则）· `R-SCAN-*`（扫描器）· `R-GRAN-*`（取证粒度）· `R-DISK-*`（磁盘）。门记录里带日期的实测值是**快照**，只信干净检出。

## Build

- ⭐ **构建体积配置是一对，不能只动一边**：`Cargo.toml [profile.dev] incremental = false` 与 `.cargo/config.toml [build] rustc-wrapper = "sccache"` **必须成对存在**——sccache 拒绝缓存增量编译，只开增量则一次不命中；只关增量不开 sccache 则增量目录曾膨胀到 **133G / 1118 个 session** 且只增不减。
- **判活命令**：`sccache --show-stats | grep -E 'Cache hits|Cache misses'`；出现 `Non-cacheable reasons: incremental` ⇒ 有一处开了增量。临时取回紧循环速度用 `CARGO_INCREMENTAL=1 cargo xl`（只影响当次）。换机器/CI 未装 sccache 会报 `no such file` ⇒ `brew install sccache`。
- ⛔ **只删生成物，不删带脏文件的 worktree**。`.worktrees/*/target` 常占 90%+ 体积；删 worktree 本体须过双闸：`status --porcelain` 为空 **且** `branch -a --contains HEAD` 非空。**有 cargo 在跑时不碰主 `target/`**。细则 R-DISK-1~7 → `RUST-STANDARDS.md §17.7`；门 → `plugins/scripts/ops/WORKTREE-GATE.md`。

## Test

- `cargo xl`（`cargo test -p neotrix --lib`）= 日常档；全量档 `cargo check --all-targets -p neotrix` · `cargo build -p neotrix`。 **本机全量测试**（2026-10-21）用 `bash plugins/scripts/ops/nt_test_lib.sh`：默认 `--quick` 定向档；`--shards N` 全量**分片**（只链接一次 ⇒ 避开链接期 SIGKILL 这个本机主要失败点，每片可独立取证）；`--full` 单跑（链接峰值高，慎用）。⛔ **CI 承担全量**（ci.yml 的 test job 已跑 `cargo test --lib -p neotrix`）⇒ 本机不必硬扛全量。
- **feature 门控** `bash plugins/scripts/check-feature-gates.sh [--list|--quick]`：改了 feature 门控的 `mod`/`Cargo.toml` features/提交前跑，覆盖 **8** 个非默认 feature（2026-10-09 `--list` 实测）。`--quick` = `--lib --tests`。
- 目录/命名门（纯 bash）：`check-layer-deps.sh --strict` 是**棘轮**（`PASS 0 new`，剩余 known 全是已记录不可改道项）；`check-naming.sh` advisory **PASS ≠ 合规**；`check-truth-surface.sh` ⛔**本地红 ≠ CI 红**（他窗 WIP）。⛔ 数字**只信干净检出**（`git worktree add --detach HEAD`）——主工作树含他窗未提交 `.rs`，照抄会让 CI 以 `FAIL: N new` 红。
- **模块台账** `ARCHITECTURE-MAP-ROADMAP-V2.md` —— **2026-09-29 已拆分，只留 §11 起的事实对账层**（可再生实测值）。更新规则 **R-P199**，口径限 `neotrix-core` L1–L6；`neobot` 独立 crate 不占 L 层故不进 ⇒ 见 `ABSORPTION-DSH-SIDEBAR-IM.md`。

**三条血泪教训（照抄结论，不照抄数字）**：
- `DIR-REMEDY-2026-09-28.md` §2.5：`neotrix-core/src/neotrix/` 曾是**不参与 L0–L6 的第二棵树**（129 文件，逃过 `check-layer-deps.sh`）；解法是**层归属显式化**（`layer-map.json`）而非搬目录。2026-09-30 回流后仅剩 re-export 门面（`mod.rs` 40 行）。`nt_jev` + `nt_crystal_core` 仍是**活路径**（L1 有 6 个消费者），**勿当死代码删** ——「导出 ≠ 调用」已错过 3 次。
- `LESSONS-20260929-checked-is-not-verified.md`：`nt_judge.rs` 标注「EVO-02 mu 式」，但 `qybaihe/mu` 自己的回测显示 **admission/chunk 准入是它成本最高（54% token）、收益为零（2412 块 drop 0 个）**。⇒ `handoff-evo-20260926.md:68` 把 admission 列 P0 的表述需改判。**我们是无 I/O 的纯规则实现，故那些数字不适用，但方法论要抄。**
- 8 档 `LESSONS-*` 的元教训统一是：**任何「X 是好的/坏的」断言都要问「我是在哪个环境里验证的」；答「我的工作树」就等于还没有证据。**
- ⭐ 2026-10-07 第 9 档的元教训补一条：**证据的粒度决定结论的粒度** —— 一条 grep 命中只能支持「存在某符号」，**不能**支持「机制缺失」「槽位为空」「模块重名」这类**关于整体的**断言。

## Key Locations

裸文件名默认指**根目录**；其余全部位于 `docs/architecture/`。**先读 `docs/architecture/misc/misc/README.md`（架构阅读索引）。**

| 主题 | 正典 |
|---|---|
| **唯一排期真源** | `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` · 特性级 `docs/architecture/misc/roadmap/FEATURE-MAP-TASKS-2026-09-29.md` · 待办 `TODO.yml` |
| **吸收引文纪律** | 2026-10-21 立规：深吸收**当场**把逐条引文（外部文件:行 + 许可 + 我方落点 file:line）写进 `docs/architecture/absorption/` 的**仓内**文档，⛔ 不留在 `docs/notes/`（实测：ts 批次 221 行引文底稿在清理 `notes/` 时被误删且**不可复原** ⇒ 映射复核只能验到「文件层」，符号级 EXTRACTED/INFERRED 永远对不上账）。吸收文档须含「证据/引文」段，门：`plugins/scripts/ops/nt_absorption_evidence_gate.py`（有引文段 + 逐条 file:line/URL + 落点文件存在） |
| **外部吸收** | 规则唯一源 `docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（含 B10.1 URL-only 入参 / B10.2 熔炼化为已有 / B10.3 前置门降级为分流 / B10.4 记录真伪是唯一硬停）· 操作面 `plugins/skills/external-absorption/SKILL.md`「URL-only 熔炼模式」（2026-10-13 勘误：旧指针 `skills/external-absorption/` 缺 `plugins/` 前缀，实测不存在）。⛔ 许可核实主路径 = `raw.githubusercontent.com`，不是 API（匿名 API 403 会把 4/18 误判为不可用）。⛔ **「化为已有」的判定脚本 `kb_batch_absorb.py`/`absorb_to_capability.py` 实测已不存在** ⇒ 逐条读代码 grounding，禁止凭关键词猜（无名小仓误映射率 68%）。批次记录：`ABSORPTION-BATCH-18-MEMORY-2026-10-07.md`（**72 强化 : 14 新增**，含 2 条 AGPL / 1 非商用 / 1 无 LICENSE）· `ABSORPTION-GITHUB-SKILL-FORGE-2026-10-07.md`（5 条全强化）。更早：`ABSORPTION-AGENT-ARCH-2026-09-28.md`（8 源）+ `…ARCH2-2026-09-29.md`（30 源）+ `BATCH-FIX-2026-09-29.md` · `ABSORPTION-AI-NATIVE-SDLC-2026-10-06.md` |
| **方法论教训** | `LESSONS-*.md` **12 档，按主题挑读，勿只读最新**。⭐⭐⭐ **别只读档：`RUST-STANDARDS.md §17.11`「取证粒度纪律」才是收工必翻的那一份**（R-GRAN-1 读函数体≠读调用点 / -2 数量必须附复跑命令+甄别说明 / ⭐-3 自研判据首版不得采信，**报 PASS 比报东西更危险** / -4 凭印象写的路径·签名·行号须同批核实 / -5 判据变更后数量变化不得用方向判好坏）。⭐⭐ 纪律散在 12 档里**拦不住人**——L1（看签名翻车）与 L9（绿≠有效）在 `LESSONS-20260929-checked-is-not-verified.md` 里已写过，仍各踩一次，故清单已搬进 `RUST-STANDARDS.md §17.11`。取证实录见 `LESSONS-2026-10-09-assertion-granularity.md`。⭐⭐ **外部 CLI 接入 / 共享工作树并发类见 `LESSONS-2026-10-08-cli-plugin-and-shared-index.md`（L1 ⭐**显示层加装饰而解析层不剥 ⇒「照抄屏幕」永远不成立** / L2 硬编码**资源标识**会漂移而结构门全都管不到 / L3 并发下**编译告警可能是中间态**（mtime < 60s ⇒ 不是缺陷）/ L4 编译器说 FAILED 先分清断言错还是实现错 / L5 断言互相矛盾时**消除输入歧义**而非二选一 / L6 `--lib` 绿 ≠ bin 绿 / L7 设置里的开关可能被**构建期常量短路**成死开关 / L8「他窗 WIP」的归因本身需要取证 / L9 ⭐`--only` 挡不住别人把你扫进他的 commit，**提交后必须 `git log -S` 自查归属** / L10 并行任务里立论会被同批修法改写 / ⭐L11 **管道的 `$?` 是最后一个命令的**，要门的退出码就⛔别接管道（`tail` 恒 0 ⇒ 门永远看起来是绿的））**。**吸收/开门/审计类见 `LESSONS-2026-10-07-open-gate-record-truth.md`（L1 门可宽门框必须实 / L2 许可核实主路径是 raw 非 API / L3「新增」占比畸高先怀疑检索不全 / L4 卡位不可从单行括注推断 / L5 门只扫 root-doc 故 skills/ 内脚本失效零敏感 / L6 零读点≠能力已建成 / L7 本机 rg 会吞标识符 / ⭐⭐L8 **绿色≠有效**：一条保证须同时满足「能被触发 + 被消费为门 + 抑制器不遮视野」）**。纪律类见 `LESSONS-2026-09-24.md` §五（R36–R46：反引号当命令执行 / 门干跑有副作用 / `--only` 按路径取 diff / 全角标点吃字节 / 门记录声称已做而实现从未入库） |
| **真窗操控/取证** | `plugins/skills/dev-tools/real-window-probe/SKILL.md`（2026-10-18 立）— 判据（动作自证/焦点原子/截图与 z-order 无关/三面对账）+ 配方（winlist/内容截图 `-l`/raise-click/cliclick 真鼠标/原子键盘/原生对话框/ledger 对账）；案例实录见 `docs/sessions/2026-10/handoff-cdp-wiring-2026-10-17.md`「补充四」 |
| **已废止索引** | `docs/architecture/retired/DEPRECATED-DOC-INDEX-2026-10-09.md` — 30+ 份已被取代文档的可检索清单。**读到看着旧的文档先查这里** |
| 模块拓扑 | `DIR-AUDIT-2026-09-27.md`（16 包依赖图 + 8 类重复类型）· **目录解法** `DIR-REMEDY-2026-09-28.md` · 文档规范 `DOCUMENTATION-MAP.md` · 代码面 `CODE-TOPOLOGY.md` · 缺口诊断 `CAPABILITY-GAP-2026-09-30.md` |
| 本地模型 | `LOCAL-LLAMA-2026-09-28.md`（权重 gitignored，删了只能重下；启动必须带 `--jinja --reasoning off --ctx-size <N>`，否则 Qwen3.5 系「装完开不了话」） |
| 语言分工 | `ADR-RUST-PYTHON-SEAM-2026-10-15.md`（**已接受**：Rust 做核 / Python stdlib 做能力脚本 / Shell 只做 30 行内门；新增 bin 须 ≥2 生产调用方证据；Bun/Go/Zig/BAML 均已裁决并附改判条件，不重议） |
| 待办 | `TODO.yml`（唯一任务数据源；蜕皮制维护，`nt_molt.py --check` 校验） · 事故分诊 `docs/sessions/2026-09/handoff-disease-list-20260927.md` · ⭐ **冗余/扁平缺陷/跨域错位迭代任务清单 `ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md`**（架构门全绿，但 3 条 P0 里 **2 条是「报 PASS 却结构上不可能失败」** ⇒ **先修裁判再清理**） |
| 任务→工具索引 | `.neotrix/task-index.json`（102 条，`nt_find.py --audit` 校验路径存在） |
| 代码地图 | `.project-map/codemap.json`（gitignored 缓存，`make project-map` 重建；per-file `decor-noise:<n>` tag = 该文件注释里还有 n 处装饰符号）· 多维拓扑 `docs/architecture/misc/misc/CODE-TOPOLOGY.md`（**生成物**，改判据改生成器 `nt_topology.py`） |

**承接前必读（省数小时）**——模板 `docs/sessions/HANDOFF-TEMPLATE.md`：
- `docs/sessions/2026-09/handoff-20260928-new-window-opening.md` —— 必读顺序 + 三条硬约束 + **「主工作树不是可信地面真相」**。
- `docs/sessions/2026-09/handoff-20260928-consolidated.md` —— ⛔ **动手前必读其 §2 勘误表**：4.1/2.1/2.2/5.2/4.4 的台账前提均已被实测证伪，照原文做会重造已存在的东西或「修」已正确工作的机制。
- `docs/sessions/2026-09/handoff-20260928-algo-extraction.md` —— 目录/算法改造交接（含「反查消费者须一并 grep `.github/workflows/`」的方法论教训）。

⛔ **勿读勿实现**：`ARCHITECTURE.md` §1–§12（被 §13 推翻）· 已废止的 `EVOLUTION-ROADMAP-*` · 根 `dev-rules.md`（已删；正典 `docs/standards/NEOTRIX-STD-1.0.md`，**删除等价性已实证**，勿重跑）· `ARCHITECTURE-MAP-ROADMAP-V2.md` §1–§7 的 308 行死数据（已移入 `_superseded/ARCHITECTURE-MAP-ROADMAP-V2-deathsnap-2026-09-19.md`，更新规则 R-P199）。
