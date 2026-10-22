# 门红集 B 五道逐条裁决（2026-10-22）

## 一、本文档做什么

对象：对账门 `plugins/scripts/ops/nt_gate_ledger_gate.py` 报出的「登记了但没人跑」的 21 道门里，
主代理逐条跑完 `--strict` 后**实测仍红**的这 5 道：

| 门 | 复跑命令 | 开工时实测 |
|---|---|---|
| `plugins/scripts/check-skill-gate.sh` | `bash plugins/scripts/check-skill-gate.sh --strict` | rc=1 |
| `plugins/scripts/check-commit-deletions.sh` | `bash plugins/scripts/check-commit-deletions.sh` | rc=1 |
| `plugins/scripts/check-path-rewrite-safety.sh` | `bash plugins/scripts/check-path-rewrite-safety.sh --strict` | rc=1 |
| `plugins/scripts/check-shfmt.sh` | `bash plugins/scripts/check-shfmt.sh --strict` | rc=1 |
| `plugins/scripts/check-merge-ready.sh` | `bash plugins/scripts/check-merge-ready.sh` | rc=1（需 cargo） |

产出：每道门的**语义、红点真实原因、分类（A/B/C/D）、本窗处置、复跑命令与结果、剩余缺口**。

### 本窗边界（严守，未破）

- 未改产品代码（`neotrix-core/**`、`crates/**`）。
- 未改 `plugins/scripts/gate-registry.tsv`、`.github/workflows/ci.yml`、
  `plugins/scripts/ops/gate-ci-exemptions.tsv`、`TODO.yml`（主代理统一合并）。
- 未执行 `git add` / `commit` / `stash` / `checkout --`。
- **未跑 cargo 全量构建**：`check-merge-ready.sh` 的 tier2（`cargo check -p neotrix --lib --tests`）
  本窗**未实跑**，相关结论一律只读取证（读 HEAD 文件内容 + 读门脚本判据），文中已逐处标注。

### HEAD 漂移声明（取证基准）

开工时 HEAD = `57ba07497`；写作期间被另一窗推进到 `da852cd4e`（装饰符号清理提交）。
本文档里的「HEAD 内容」一律以写作时的 `da852cd4e` 为准，取证命令已写明，
主代理复核时请用同一命令，不要照抄本文档的行号。

## 二、分类口径

| 类 | 定义 | 本窗处置 |
|---|---|---|
| A | 判据没错，只是基线过期或口径不一致 | 就地修，改完 `--strict` 必须 rc=0 |
| B | 判据抓到了真实问题（常在产品代码） | 不动产品代码，写清 file:line 与为什么不能碰 |
| C | 判据口径有争议 | 写清争议点与选项，不动手 |
| D | 需要 cargo / 外部环境才能判 | 写清它在 CI 上会怎样，不跑全量构建 |

**红线**：不为了让门变绿而放宽判据（那是把裁判改绿）。凡属放宽，一律记 C 类并列出选项。

## 三、裁决总表

| 门 | 红点真实原因 | 分类 | 本窗处置 | 复跑结果 |
|---|---|---|---|---|
| `check-skill-gate.sh` | index 侧三段式：55/62 条缺 `exclusions`/`output_contract`（产品资产真实欠账，产品 loader 也据此判不准入） | B + C | 不动（补齐等于逐条撰写产品语义） | 仍 rc=1 |
| `check-commit-deletions.sh` | 共享 index 里留着他窗未提交的暂存删除，本窗 message 里没有声明 | D | 不动（属他窗在途状态） | 仍 rc=1 |
| `check-path-rewrite-safety.sh` | 判据 ④ 的扩展名 tokenization 把 `.tsv` 截成 `.ts`（假红）＋ 文档里一处省略写法路径 | A | 已修（判据语义不变 + 文档补全路径） | **rc=0** |
| `check-shfmt.sh` | 基线快照（2026-10-17）之后新增的 12 个 `.sh` 未格式化 | A | 已修（格式化这 12 件，不动判据与基线） | **rc=0** |
| `check-merge-ready.sh` | tier1-2 晶体边界门红（产品码两条违规）＋ tier2 需 cargo | B + D | 不动 | `--light` rc=1；full 未实跑 |

## 四、逐条明细

### 4.1 `check-skill-gate.sh --strict`：B（真缺陷，落产品资产）+ C（修法需裁决）

**门语义**：Skill 入库门禁，双侧校验。

- index 侧（`plugins/skills/index.json`，门默认路径见 `check-skill-gate.sh:49`）：
  三段式（`description` / `triggers` / `exclusions` + `output_contract`），另查 `license`（只 advisory）。
- 文件侧：`SKILL.md` 存在、frontmatter 完整（`name` + `description`）、SKILL.md 内相对链接不腐烂。
- `--strict` 下 `fails` 非空即 rc=1；`--adopt` 只把「frontmatter 缺失」升为 error，**不改变 index 侧判定**
  （见 `check-skill-gate.sh:284-289`）。

**当前红点（实测）**：

```
skill-gate: 62 skills, 7 three-part complete, 55 gate findings, 55 missing license(advisory)
skill-gate: file-side — 0 index-path missing, 0/62 SKILL.md without frontmatter (advisory),
             0 frontmatter incomplete, 0 broken doc links
```

55 条 finding **形状完全一致**：全是 `GATE missing exclusions,output_contract`。
（55 条同时缺 `license`，但 license 只进 advisory 计数，不进 `fails`，不构成红点。）
文件侧零命中 ⇒ 红点 100% 在 index 侧三段式。

**红点真实原因**：判据与产品语义一致，不是门误报。

- `neotrix-core/src/skill_loader.rs:187-207` 的 `gate_skill()` 以「triggers + exclusions +
  output_contract 三者齐备」为准入条件，缺项即 `SkillAdmission::NeedsWork`。
- `neotrix-core/src/skill_loader.rs:786` 的 `require_admitted` 过滤、`:835` 的 +8 准入计分奖励，
  都挂在这个准入位上。

也就是说这 55 条在产品侧**确实不是「已准入」技能**，门报的是真账。

**分类**：**B**（真缺陷，落在产品资产 `plugins/skills/index.json`）+ **C**（三种修法都要属主拍板）。

**为什么本窗不代修**：

1. `exclusions` / `output_contract` **无机械来源**。逐条查过 SKILL.md：例如
   `plugins/skills/architecture-auditor/diagnose/SKILL.md` 只有 `## Process` 六步与 `## Trigger Words`，
   `plugins/skills/crates/nt-lang/SKILL.md` 只有 `## Purpose` / `## Content` / `## Commands`
   —— 都没有可提取的「何时不适用」与「产出形状」两段。补齐 = 逐条撰写 55×2 段产品语义。
2. 门登记表 `plugins/scripts/gate-registry.tsv:28` 本就写明「注入需改 `skills/index.json` 或
   SKILL.md frontmatter（改产品资产）……恒红门下做非空门证明无意义 ⇒ 先解恒红」。
3. 用通用套话批量填充 = 把真实准入位变成假内容，与本仓「报 PASS 比报东西更危险」同族。

**裁决选项（请属主选，选完本窗可代执行）**：

| 选项 | 做法 | 代价与副作用 |
|---|---|---|
| 1 | 逐条撰写 55 条的 `exclusions` + `output_contract` | 成本高；副作用：55 条在 loader 排序里拿到 +8 准入加分（真实行为变化） |
| 2 | 给门加一份「存量豁免基线」，新接入才强制三段式（与 `check-shfmt` 同一棘轮形态） | 属**放宽判据**，本窗不擅自做；新增基线文件 + 门要支持读它 |
| 3 | 把这些条目从 index 剔除（若判定它们本不该是 skill） | 改变 `SkillLoader::list_skills()` 可见集，属产品变更 |

**复跑**：`bash plugins/scripts/check-skill-gate.sh --strict` → `62 skills, 7 three-part complete,
55 gate findings` ⇒ **rc=1（未变）**。

**顺带纠正两处陈旧登记**（登记表本窗禁改，仅记录）：

- `gate-registry.tsv:28` 写「32/59 缺 frontmatter」，实测现在是**文件侧 0/62 缺 frontmatter**；
  恒红来自 index 侧三段式 55/62。该行数字已过期。
- 同一行写的路径少了 `plugins/` 前缀（实为 `plugins/skills/index.json`）。

### 4.2 `check-commit-deletions.sh`：D（环境依赖：共享 index 状态）

**门语义**：提交删除声明门。`git diff --cached --name-status --diff-filter=D` 非空时，
每个被删路径必须在 commit message 里有**逐字精确**的一行 `DELETION-INTENT: <path>`，
否则 rc=1（`check-commit-deletions.sh:134-181`）。只看 `--cached`，不扫历史。

**当前红点（实测）**：

```
[deletions] 本次提交删除 1 个文件：
    plugins/scripts/ops/nt_readiness_parity.py
```

**红点真实原因**：**不是仓库缺陷，是共享 index 的当前状态**。

- `git status --porcelain -- plugins/scripts/ops/nt_readiness_parity.py` → `D ` 加 `??`：
  index 里已无该条目（被 `git rm --cached` 一类操作摘掉），而工作树里文件仍在
  （27430 字节，mtime 2026-10-21 17:35）⇒ 属**另一窗尚未提交的进行中操作**。
- 该门无参调用时读的是 `COMMIT_EDITMSG`（装的是**上一次**提交的消息，见脚本 91-130 行的诊断），
  所以对着「上一次提交的消息」判本次删除，必然对不上。

**分类**：**D**。

**为什么不动**：共享 index 是他窗在途状态；本窗禁 `git add` / `commit` / `stash` / `checkout --`，
在不破坏他窗工作的前提下无法让这道门变绿（清掉那条暂存删除 = 替别人决定那个文件的去留）。

**门自身有效性（不是门坏了）**：`bash plugins/scripts/check-commit-deletions.sh --selftest`
→ `selftest: 4 通过 / 0 失败`（死态「无删除放行」＋ 活态「未声明必红且点名」「错路径声明应红」
＋ 死态「已声明放行」）。

**CI 行为预测**：CI 干净检出、无暂存改动 ⇒ `git diff --cached` 为空 ⇒ 走脚本 139-142 行
「本次提交无删除，无需声明」分支 ⇒ **rc=0 恒绿**。所以这道门在 CI 上不会常红，
它本来就不是「CI 阻断项」型门（登记表登记为 `injectable`，探针在一次性 worktree 内自造文件验证）。

**交给主代理的提醒**：下一个用共享 index 提交的人，若这次提交会带上该删除，message 必须含

```
DELETION-INTENT: plugins/scripts/ops/nt_readiness_parity.py
```

若用 `git commit --only`（取工作树内容、无视 index），该删除**不会**进这次提交，
但 index 里的删除条目仍留着 —— 后续任何人裸 `git commit` 都会把它带走。

**复跑**：`bash plugins/scripts/check-commit-deletions.sh` ⇒ **rc=1（未变）**。

### 4.3 `check-path-rewrite-safety.sh --strict`：A，已修 ⇒ rc=0

**门语义**：「批量改路径」类操作的事后校验门，四条判据（`check-path-rewrite-safety.sh:19-28`）：

1. 双前缀：`plugins/plugins/`、`docs/docs/` 等重复段。
2. 吞斜杠：目录名紧贴下一段（`dirscripts/`、`dirSKILL.md` 之类）。
3. 本仓正典指针：6 份根文档里的 `architecture/README.md` 引用必须带 `docs/` 前缀。
4. 新增路径存在性：本次**新增行**里的仓内路径 token 必须在盘上真实存在。

**当前红点（修前实测两条）**：

1. **判据 ④ 的 tokenization 假红**：门报「`plugins/scripts/gate-registry.tsv` 的路径不存在」——
   而该文件**真实存在**（`plugins/scripts/gate-registry.tsv`）。
   根因：扩展名清单里 `ts` 排在 `tsx` 前、且没有 `tsv`，正则把 `.tsv` 截成 `.ts`
   （尾部 `v` 不在匹配内）⇒ **扩展名 tokenization 缺陷**。
   复现（实测，输出为门当时的判定串）：

   ```
   printf '%s\n' '`plugins/scripts/gate-registry.tsv`' | grep -oE '\b(...)/[A-Za-z0-9_./-]+\.(md|rs|py|sh|json|toml|ts|tsx|html)'
   -> 抽出的是尾部少一个 v 的截短形式（真名以 tsv 结尾的那个文件其实存在）
   ```

2. **文档真缺陷**：`docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md:412`
   写的是**带省略号**的路径（`neotrix-core/.../` 前缀 + `nt_recall.rs` 文件名），
   而这行是**可执行命令示例**（`git show HEAD:` 后面接那个省略路径，根本跑不通）。

**分类**：**A**（口径 tokenization 缺陷 + 文档真缺陷）。

**本窗改动（两处，判据语义未放宽）**：

| 文件 | 位置 | 改了什么 |
|---|---|---|
| `plugins/scripts/check-path-rewrite-safety.sh` | 88-99 行（注释 + 正则） | 扩展名清单 `md\|rs\|py\|sh\|json\|toml\|ts\|tsx\|html` → `md\|rs\|py\|sh\|json\|toml\|tsv\|tsx\|ts\|html`（补 `tsv`，同前缀长优先）。判据语义（仓内路径 token 须真实存在）原样保留，覆盖面反而多了一类 `.tsv` |
| `docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md` | 412 行 | 省略路径补成真实路径 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`（同一文档 3 / 174 / 176 行已是这个全路径） |

**变异证据**（证明这不是「改宽了判据」而是「修对了判据」）：旧正则下本门 rc=1 并点名
那个被截短的 `.ts` 形式；把正则还原成旧串即复现同一红点。
新正则下该 token 被正确切成 `.tsv` 全名并通过存在性检查
（**该文件仍被检查，只是判对**）。

**复跑**：

```
$ bash plugins/scripts/check-path-rewrite-safety.sh
PASS: 四条判据全过（双前缀/吞斜杠/正典指针/新增路径存在性）
  扫描范围：工作树 .md 改动 265 行新增
rc=0
```

`bash -n plugins/scripts/check-path-rewrite-safety.sh` 通过。

**剩余缺口（未改，需裁决）**：

- **省略路径写法仍会红**：④ 不认「`neotrix-core/.../` 前缀 + 文件名」这类省略写法。
  本窗只修了触发红的那一处文档；下次别人写省略路径仍会红。两个选项：
  (a) 门里显式排除含省略号的 token（**放宽判据 ⇒ C 类，需裁决**，本窗不做）；
  (b) 立约定：文档里的仓内路径必须写全。
- **④ 用 `head -1`，同一行的第 2 个及以后的路径 token 不查**（结构性漏判）。
  实测：`docs/sessions/2026-10/handoff-pet-presence-2026-10-21.md` 里有一处把目录名与
  `mod.rs` 裸拼的写法（该拼法在仓根下不存在，真实文件是
  `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/mod.rs`），
  因该行首个 token `plugins/scripts/check-crystal-plugins.sh` 存在而被放过。
  改成「全查」会让门更严（会立刻红）⇒ 口径变更，需裁决。
- **本门判的是工作树 diff，不是仓库状态**：他窗任何在途 `.md` 改动都能让本门变红
  （本窗实测到：写作期间另一窗新增 `docs/architecture/misc/roadmap/UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md`
  就触发过一次红点，该文件 mtime 2026-10-22 10:11，属他窗在途，本窗**未碰**）。
  ⇒ 建议把本门定位成 **pre-commit / 本地门**（用 `--staged`），**不作 CI 阻断项**：
  CI 干净检出下 `git diff` 为空，脚本 45-49 行提前退出报「无 .md 改动，跳过」⇒ rc=0，
  属**真空通过**（结构上不可能失败），不能据此认为它在 CI 里有效。

### 4.4 `check-shfmt.sh --strict`：A，已修 ⇒ rc=0

**门语义**：shell 格式棘轮，口径 `shfmt -i 2 -ci`。

- 冻结清单 = `plugins/scripts/shfmt-baseline.txt`（已知分叉文件）。
- 清单**之外**的 `.sh` 必须 shfmt-clean；清单内的变干净了，提示可下调基线（债务单调不增）。
- 新增分叉 ⇒ rc=1（`check-shfmt.sh:125-129`）。

**当前红点（修前实测）**：

```
分叉文件: 96（基线 84）｜新增 12｜已收敛 0
新增 12 个格式分叉文件 ...
```

**红点真实原因**：纯**基线漂移**，不是判据问题、不是产品缺陷。

- 基线最后更新：`plugins/scripts/shfmt-baseline.txt` mtime 2026-10-17 22:36（提交 `1d5dffc41`），84 条。
- 这 12 件全是**基线快照之后才入库的新文件**（入库日期实测）：
  `nt_worktree_prune_one.sh` 2026-10-18；`check-action-contract.sh` /
  `check-fmt-baseline.sh` / `check-mcp-schema.sh` / `nt_mcp_live_frames.sh` /
  `probes/check-action-contract.sh` 2026-10-19；`nt_commit_safe.sh` / `nt_neobot_nightly.sh` /
  `nt_test_lib.sh` / `nt_domain_prefix.sh` / `nt_exempt_audit.sh` /
  `nt_gate_noeffect_audit.sh` 2026-10-21。
- 即：新文件进来时没格式化，棘轮按设计判红。**没有任何一件是「基线内的文件变脏了」**。

**本窗改动**：只格式化这 12 件（`shfmt -i 2 -ci`）。**未动**冻结清单里的 84 件、
**未动**基线文件本身、**未改**任何判据。基线仍是 84 条（格式化后这 12 件不再分叉，
分叉总数 96 → 84，与基线对齐 ⇒ 新增 0）。

**安全证据**：

1. 写入方式为「同目录临时文件 + `mv`（rename）替换」，**不原地覆写** ⇒ 正在执行该脚本的进程
   仍读旧 inode，不会读到写了一半的内容。
2. 12 件全部 `bash -n` 通过。
3. **语义等价核对**（归一化：去行尾续行反斜杠、把分号与换行同归一、再去全部空白，
   逐文件比对格式化前后）⇒ **12/12 OK，无语义差异**。
   （格式化器做的三类改写都是语义等价的：函数体/分支体拆行并去掉行尾分号、
   `cmd \` + 换行 + `| cmd2` 改写成 `cmd |` + 换行 + `cmd2`、重定向与 case 分支的空格归一。）
4. **行为抽样对照**（格式化前备份 vs 格式化后，输出逐字相同）：
   - `bash plugins/scripts/ops/nt_commit_safe.sh --selftest` → 两版同输出
     `selftest ok: nt_commit_safe（提交只含声明文件 / 他窗暂存原样保留 / --repair-index 复位暂存删除）`
   - `bash plugins/scripts/check-mcp-schema.sh --selftest` → 两版都
     `✓ selftest 通过（活绿 · 死红十类 · 归一化等价/别名/_meta 保留）`
   - `bash plugins/scripts/check-fmt-baseline.sh --selftest` → `SELFTEST: ALL PASS（死/活两态都判对）`
     （该自证里会跑一次 `cargo fmt` 于临时 crate —— 只做格式化、不编译，不是全量构建）
   - `bash plugins/scripts/check-action-contract.sh --selftest` → 两版同输出
     「action.yml 不存在: --selftest」（该脚本本就无 `--selftest` 模式，行为未变）

**复跑**：

```
$ bash plugins/scripts/check-shfmt.sh
=== shfmt 格式棘轮 ===
分叉文件: 84（基线 84）｜新增 0｜已收敛 0
PASS: 无新增格式分叉（存量冻结，不等于合规）
rc=0
```

**剩余缺口**：

- 84 件**存量**分叉仍冻结 —— 门自己就写着「存量冻结，不等于合规」。
  要清需批量重写（碰撞面大，本窗不做）。**接 CI 后本门对存量恒绿是棘轮设计使然，
  不要误读成「全库格式合规」。**
- 本窗格式化的 12 件仍是**未提交**状态（共享工作树），需主代理统一提交；
  提交前请按 AGENTS.md 的共享工作树纪律核对归属。

### 4.5 `check-merge-ready.sh`：B（产品码两条违规）+ D（tier2 需 cargo）

**门语义**：合并前快门聚合器（`check-merge-ready.sh:65-81`）：

- tier1（秒级、纯 bash/python）：`nt_find.py --audit` / `check-crystal-plugins.sh --strict` /
  `check-layer-deps.sh --strict` / `check-naming.sh` / `nt_lock_audit.py`。
- tier2（**需 cargo**）：`cargo check -p neotrix --lib --tests`。
- 任一门红 ⇒ 聚合器 rc=1 并列出失败门名（子门不经管道，避免退出码被 `tail` 吃掉）。

**当前红点（实测 tier1，未跑 tier2）**：

```
=== [tier1-1] python3 plugins/scripts/ops/nt_find.py --audit   -> ok（107 tasks, 全部工具路径存在）
!!! [tier1-2] bash plugins/scripts/check-crystal-plugins.sh --strict  RED (exit=1)
    [tier1-3] [tier1-4] [tier1-5] -> ok
RED: 1 个门失败：tier1-2
```

tier1-2 的两条违规：

1. **G1（内核不得引用 `plugins::`）**：
   `neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs:8`
   `use super::plugins::nt_ingestion::IngestionEngine;`
2. **G3（每个 `plugins/` 模块须在顶层 `mod.rs` 留兼容路径）**：
   `nt_data_cell` 无兼容路径 —— `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_data_cell.rs`
   存在（同目录的 `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/mod.rs` 第 84 行有
   `pub mod nt_data_cell;`），但顶层
   `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs` 里**没有任何一行**提到 `nt_data_cell`。
   实测统计：该目录下共 76 个 `.rs` 文件，除 `mod.rs` 与 `nt_plugin.rs` 外 74 个模块，
   **73 个**在顶层有兼容路径，缺的只有 `nt_data_cell` 一个。

**红点真实原因（只读取证，非推断）**：

- G1 那行**在 HEAD 里**，不是他窗在途：

  ```
  $ git show HEAD:neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs | sed -n '8p'
  use super::plugins::nt_ingestion::IngestionEngine;
  $ git log -S 'use super::plugins::nt_ingestion::IngestionEngine;' -- .../engine.rs
  fe22e1119 2026-10-21 feat(crystal): R3 能力带接线 —— 7 个零调用符号接进生产路径（含一处假接线修复）
  $ git merge-base --is-ancestor fe22e1119 HEAD   -> 是
  $ git diff --stat HEAD -- .../engine.rs           -> 空（工作树与 HEAD 一致）
  ```

- **顺带证伪一条他窗归因**：`docs/sessions/2026-10/handoff-pet-presence-2026-10-21.md` 写
  「G1 干净 HEAD 上 clean ⇒ 共享树里 `engine.rs:8` 是他窗 WIP（HEAD 无此行）」。
  实测 HEAD（含 `fe22e1119`，且 `fe22e1119` 也是开工时 HEAD `57ba07497` 的祖先）**就有该行**
  ⇒ 该归因不成立。两窗结论差异的最可能落点：该文档 mtime 2026-10-21 20:05，
  而 `fe22e1119` 是 19:33 落的 —— 若当时「干净检出」检出的是更早的提交，就会看到 clean。
  按 AGENTS.md「他窗归因被证伪须在原记录处书面纠正」的纪律，**这条纠正应由该窗自己落笔**；
  本窗不改他窗文档。
- G3 那条：`nt_data_cell.rs` 由提交 `ded14f212`（2026-10-20）**直接建在 `plugins/` 下**，
  `git log --all --diff-filter=A -- .../nt_data_cell.rs` 无记录 ⇒ 它从未在顶层存在过。
  ⇒ 就「旧路径要继续可用」这条语义而言，对它不适用；但其余 73 个插件都在顶层留了
  `pub use plugins::<mod>;` ⇒ 兼容层是**全插件统一形态**，`nt_data_cell` 属**漏补**。

**分类**：**B**（产品码真缺陷，两处）+ **D**（tier2 需 cargo）。

**为什么不动**：两处都在 `neotrix-core/**`（本窗禁改产品代码），且
`neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs`、
`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/mod.rs`、
`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/modules/mod.rs`、
`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_pet_presence.rs`、
`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin.rs`
**当前是他窗在途的脏文件**（`git status` 实测），另有窗正在改晶体核这一块 ⇒ 不能碰。

**给属主的两种修法**：

- (a) 顶层 `mod.rs` 补一行 `pub use plugins::nt_data_cell;`（与其余 73 个插件一致，产品码 1 行改动）；
- (b) 改 `check-crystal-plugins.sh` 的 G3：只对「真从顶层搬过来的模块」要求兼容路径
  （需要一份搬移清单；且 `check-crystal-plugins.sh` 不在本窗五道门内）。

G1 的最小修法（供参考，本窗未做）：顶层 `mod.rs:112` 已有
`pub use plugins::nt_ingestion::{IngestionEngine, IngestionReport};` ⇒
`engine.rs:8` 改成 `use super::IngestionEngine;` 即回到方向律内，行为等价。

**tier2（本窗未实跑）**：`cargo check -p neotrix --lib --tests` 需 cargo 且分钟级
（本机此前实测 94s），本窗按令不跑。CI 行为预测：

- **tier1 在 CI 上同样红**：tier1-2 的两条违规都已在 HEAD 里（上面用 `git show` 逐条取证），
  ⇒ 干净检出上照样红，**与 cargo 无关**。⇒ 本门现在接 CI 会常红。
- tier2 需要完整编译（`--lib --tests`），放进 CI 的 check job 有窗口风险；
  且本门**不接受 `--strict`**：`bash plugins/scripts/check-merge-ready.sh --strict`
  → `unknown arg: --strict (use --light | --list | --selftest)` ⇒ **rc=2**（实测）。
  元门若用 `--strict` 探测必判「恒红」⇒ 登记表把它记为 `opaque` 的结构性理由成立。

**复跑**：

```
$ bash plugins/scripts/check-merge-ready.sh --light
RED: 1 个门失败：tier1-2
rc=1（未变）
$ bash plugins/scripts/check-merge-ready.sh --list     # 两档清单（未跑门）
$ bash plugins/scripts/check-merge-ready.sh --strict  # unknown arg，rc=2（未实跑 cargo）
```

## 五、接 CI 建议（给主代理）

| 门 | 现在能接 CI 吗 | 前提 |
|---|---|---|
| `check-shfmt.sh` | **能**（修后 rc=0，且是纯只读 + 零依赖） | 先把本窗的 12 件格式化改动提交；接腿后它只拦「新增分叉」，存量恒绿属设计 |
| `check-path-rewrite-safety.sh` | **不建議作 CI 阻断项** | 干净检出下 `git diff` 为空 ⇒ 提前退出 rc=0（真空通过）；定位应是 pre-commit / 本地门（`--staged`） |
| `check-commit-deletions.sh` | 能，但**无意义** | CI 上恒绿（无暂存删除）；它防的是共享 index 事故，属本地纪律门。登记表已按 `injectable` 记探针 |
| `check-skill-gate.sh` | **不能** | 恒红源于 index 侧三段式 55/62 欠账（属产品资产）；须先按 4.1 的三个选项之一处置 |
| `check-merge-ready.sh` | **不能** | tier1-2 在 HEAD 上就红（产品码两处）；tier2 还需 cargo + 完整编译；且本门无 `--strict` 形态 |

## 六、剩余缺口清单

1. **B 类（产品码，本窗不能碰）**
   - `neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs:8` —— 内核引用 `plugins::`（G1 违规，已在 HEAD）。
   - `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs` —— 缺 `pub use plugins::nt_data_cell;`（G3 违规，已在 HEAD）。
   - `plugins/skills/index.json` —— 55 条缺 `exclusions` / `output_contract`（准入位非真）。
2. **C 类（需裁决，本窗未动手）**
   - `check-path-rewrite-safety.sh` 判据 ④ 是否显式排除含 `...` 的省略路径。
   - `check-path-rewrite-safety.sh` 判据 ④ 的 `head -1` 是否改为全查（改则立刻红）。
   - `check-skill-gate.sh` 是否引入「存量豁免基线」（属放宽判据）。
3. **D 类（CI 行为预测）**
   - `check-merge-ready.sh` 接 CI 会因 tier1-2 常红（与 cargo 无关）；tier2 的分钟级编译窗口风险未实测。
   - `check-merge-ready.sh --strict` ⇒ rc=2，元门不可用 `--strict` 形态探测它。
4. **他窗归因待纠正**
   - `docs/sessions/2026-10/handoff-pet-presence-2026-10-21.md` 中「G1 在干净 HEAD 上 clean」的归因被证伪（见 4.5）。
5. **本窗改动待主代理统一提交**（共享工作树，勿由本窗提交）：
   12 件 `.sh` 格式化 + `check-path-rewrite-safety.sh` 正则 + 一处文档路径补全。

## 七、本窗没做到的部分与原因

1. **`check-skill-gate.sh` 仍红**：唯一变绿的办法是给 55 条补 110 个产品语义字段，
   而这些字段无机械来源（已逐条查过 SKILL.md）⇒ 属主决策项，本窗不代写、不用套话凑绿。
2. **`check-commit-deletions.sh` 仍红**：红点来自共享 index 里他窗未提交的暂存删除；
   清掉它等于替别人决定那个文件的去留，且违反本窗禁 `git add`/`commit`/`stash`/`checkout --` 的边界。
3. **`check-merge-ready.sh` 仍红**：tier1-2 的两条违规都在产品码里（本窗禁改），
   tier2 需 cargo 全量编译（本窗禁跑）⇒ 只给了只读取证与两种修法建议。
4. **未跑 `check-merge-ready.sh` 的 full 形态**：需 `cargo check -p neotrix --lib --tests`（分钟级、需过 mem gate），
   本机另有窗在构建 ⇒ 按令未跑，结论全部标注「未实跑」。
5. **未改登记表 / 豁免表 / ci.yml / TODO.yml**：本窗禁改 ⇒ 5 道门的接腿与豁免表增删留给主代理。
6. **`check-path-rewrite-safety.sh` 判据 ④ 的两处口径问题（省略路径、`head -1` 漏判）未动**：
   都属放宽或改严判据 ⇒ C 类，写清选项交裁决。
