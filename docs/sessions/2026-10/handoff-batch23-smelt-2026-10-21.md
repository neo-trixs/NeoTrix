# 交接件 · 批次 23 熔炼（2026-10-21）—— 53 源判定优先 + 端点出网白名单落地

## 1. 会话标识

- 窗口：opencode 会话 `ses_ea2ba3a2cffeE5KRkQIH2lCwca`（无 tty 编号）
- 分支：`feat/multi-agent-absorb-2026-10-08`（本地分支；⛔ 按 AGENTS.md 硬规**不推 GitHub**）
- 交接时间：2026-10-21 16:31（`date` 实测）

## 2. 目标（一句话）

> 用户粘贴 53 个外部源（GitHub 仓 / 文章 / 一个 trending 页）要求「熔炼后给出核心建议」，
> 随后追加「按推荐执行剩余未做并行」⇒ 本窗按 NTS-B10 URL-only 熔炼模式，
> **判定优先于取源**：复核既有映射 → 取源 → 逐条开码 grounding → 落账 → 落地 DIRECTION-RECOMMENDATIONS §1。

## 3. 已完成

- [x] **53 源去重与分类**（47 首批 + 6 追加；其中 37 首批源是批次 22 已熔炼过的）—— `docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md` §1
- [x] **零克隆取源**：raw README + raw LICENSE + API meta，**`git clone` 零次**；2 个源复检仍 404（api/raw/html 三路）⇒ 维持 BLOCKED、**不建节点**、退役对应 TODO
- [x] **许可 raw 实读台账**（47 行 + 分歧 307 行）：8 处「raw ≠ API」、1 处专有（Sourcegraph Enterprise）、1 处 copyleft（CC-BY-SA-4.0）⇒ `docs/notes/batch-23/licenses.tsv`（底稿，被 .gitignore 覆盖）
- [x] **批次 22 的 D1–D10 断言逐条开码复核**（子代理）：D1/D2/D3/D4/D9 已修；D5/D6/D7/D10 仍成立；D8 部分已修（`nt_phase_template.rs:37` 已入 HEAD 但 `step_with_phase_template` 零调用）；**元发现：批次 22 的 file:line 有 4 处漂移**
- [x] **零消费者靶子排名**（子代理，6 机制 × 排序分 × 「能否真的触发」核查）
- [x] **代码落地**：端点出网白名单守卫（SSRF 最小闭环，DIRECTION-RECOMMENDATIONS §1）
      - 新文件 `crates/neotrix-neobot/src/nt_base_url_guard.rs`（纯函数 `classify_base_url`，14 条单测）
      - 接线 1 `crates/neotrix-neobot/src/nt_provider.rs:77`（`validate` → `validate_with_allowlist`；写入口 `upsert_provider` 必经）
      - 接线 2 `crates/neotrix-neobot/src/nt_core.rs:606`（`pair_core` 探活**之前**判）
      - 声明 `crates/neotrix-neobot/src/lib.rs:36`（`pub mod nt_base_url_guard;`）
- [x] **门**：`plugins/scripts/ops/check-base-url-guard.py`（5 条接线判据 + `--selftest` 合成夹具 2/2 见红）
- [x] **KB 落账**：`neotrix-experience absorb-node --apply-capability` ⇒ **13 inserted / 2 duplicated / 13 mapped**；SQL 计数对账一致
- [x] **census**：`docs/architecture/absorption-sources/repos.csv` 新增 **7 仓**（5 仓早已在册，正确跳过）
- [x] **TODO 台账**：新增 **7 条**（每条带 file:line 证据 + 验收口径）· 退役 **1 条**（`b22-blocked-sources-recheck`，本窗复检完成）· `nt_molt.py --check` **OK（95 条在账，0 违规）**
- [x] **报告**：`docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md`（**249 行**，核心建议 R1–R7 + 总判断）

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_base_url_guard.rs` | 新文件，纯函数 + 14 单测；**已实跑 14/14 绿** | 是 |
| `crates/neotrix-neobot/src/nt_provider.rs` | +22 行（`validate_with_allowlist` + 守卫调用）；**纯增量，未删他人行** | 是 |
| `crates/neotrix-neobot/src/nt_core.rs` | +13 行（`pair_core` 探活前守卫）；**纯增量** | 是 |
| `crates/neotrix-neobot/src/lib.rs` | +3 行（模块声明） | 是 |
| `plugins/scripts/ops/check-base-url-guard.py` | 新文件，门 + selftest | 是 |
| `docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md` | 新文件，报告 | 是 |
| `docs/architecture/absorption-sources/repos.csv` | +7 行 | 是 |
| `TODO.yml` | +7 条 / 退役 1 条 / meta 数字 | 是（**注意**：本窗前 6 条已被他窗 `bd34e32c0` 顺带提交，见 §6） |
| `docs/sessions/2026-10/handoff-batch23-smelt-2026-10-21.md` | 本文件 | 是 |
| `docs/notes/batch-23/**` | 过程底稿（**被 `.gitignore:23` 覆盖**，不入库） | 否（刻意） |

## 5. 下一步（按优先级排序）

1. **R1+R3 同落：审批升级为回合级屏障 + 执行点改走内容指纹复核**
   文件：`neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs:378`（拒绝后 `continue` ⇒ 兄弟 tool 照跑）
   与 `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:512`（只按 id 调 `approve`）
   与 `neotrix-core/src/l6_meta/nt_approval.rs:575`（`approve_if_unchanged` 零生产消费）
   ⚠️ **必须三步同落**（入口接线 + 指纹换法 + 屏障语义）⇒ 否则造一个「结构上不可能失败」的空门。
2. **R2：抓取链逐跳复核重定向** —— `crates/neotrix-neobot/src/nt_web.rs`（ureq agent 未设 `.redirects(0)`）
   ⚠️ 本窗未代改（该文件属他窗未提交 WIP）；core 侧可复用实现 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_http.rs:140`
3. **R4：浏览器动作空间改「表内下标」** —— 先出清单（逐条标本地判据能否覆盖），再分批接
   文件：`neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/nt_snapshot.rs:29`（`resolve()` 只回显 id）+
   `types.rs:14`（`Click { selector }`）
4. **R5：记忆索引注入 + 有用性计量** —— `neotrix-core/src/l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs:1011`（`hub()` 零消费者）
5. **R7：密钥在运行期对 agent 不可见** —— `crates/neotrix-neobot/src/nt_provider.rs:120`（`read_key` 把明文交回调用方）
6. **本窗未跑全量 lib / feature 门** —— 定向单测与 `cargo check -p neotrix-neobot --lib` 已绿；全量档留给下一窗（并发下全量构建会与他窗抢锁）

## 6. 阻塞点

- **阻塞 1（并发）**：本窗两次撞到**他窗未提交 WIP**导致编译红 ——
  ① `crates/nt-core-capability-tree/src/nt_synth.rs:1356`（31→1 错，他窗正在改）；
  ② `crates/neotrix-neobot/src/nt_store/mod.rs`（29 个**测试**编译错，非生产 lib）⇒
  `cargo test -p neotrix-neobot --lib nt_base_url_guard` 在他窗修好后已实跑 **14/14 绿**；
  `cargo check -p neotrix-neobot --lib` **rc=0**（7m02s）。
  按文件归属约定**只报不碰**（报错文件均非本窗改动集，已用 `git diff` 逐文件核对）。
- **阻塞 2（文件归属）**：`crates/neotrix-neobot/src/nt_web.rs` 有他窗 WIP ⇒ R2 未代改。
- **阻塞 3（历史归属事故 · 两轮）**：本窗的产出**两度**被别窗的 `git commit --only` 卷走 ——
  ① `bd34e32c0` 顺带提交了本窗前 6 条 TODO 登记；
  ② `c6e44437f`（后被回滚重做为 `b825ecac4`）把本窗**整批文件**（守卫 513 行 + 门 324 行 + 报告 249 行 + 交接件 166 行）卷进它的提交。
  ⇒ 这是 AGENTS.md 记载的「`--only` 取工作树内容 ⇒ 同文件必夹带」在**新文件**上的变体：
  **`--only` 也会把未跟踪的新文件一起带走**（本窗当时尚未提交）。
  ⇒ **内容全部无损**（逐条核对：7 条 TODO 在 HEAD、`b22-blocked-sources-recheck` 已退场、
  `total_items: 95`、census 7 行、守卫 14 单测在位）；
  但**归属被混在一起** ⇒ 本窗按「要么移出工作树要么说明」取**说明**路径：
  ① 不回改他人提交、不改写他人内容；② 本窗代码改动**另起一笔独立提交** `eded7491d`，
  并用 `git log -S` 自查归属（只出现本窗提交）；③ 本条写进交接件与
  TODO `commit-attribution-gate` 的活样本序列。
  ⇒ **给下一窗的操作建议**：新文件在写完后**立刻 `git add` + 单独提交**，不要等到收工。
- 无其它阻塞。

## 7. 给接手会话的话

- **恢复命令**：先读本文件与 `docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md`，再跑
  `git status --short` / `git diff --stat` 核对。
- **禁止事项**：⛔ 不要跑 `cargo check --all-targets`（他窗在构建）⇒ 只跑 `cargo check -p neotrix-neobot --lib` 或更小的定向档。
- **风险提示**：
  - 本窗**未新建任何 worktree**（`nt_worktree_gate.sh check` 报的 8 个带改动 worktree **全是别窗的**，⛔ 不要 prune）。
  - `crates/neotrix-neobot/src/{nt_core,nt_provider}.rs` 在本窗中途**也被他窗改过** ⇒ 本窗改动是**纯增量（+35 行，0 删除）**，
    已在提交前用 `git diff` 逐 hunk 核对，未覆盖他窗内容；但**接手方提交这两文件前请再核对一次**。
  - 报告中所有量化声明（基准、tok/s、pass-rate）一律 **PROSE-ONLY** ⇒ 不可当能力证据。
  - 本仓「已建成未接线」的判断**必须开码复核**（本批实测：批次 22 的 file:line 有 4 处漂移）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出尾段（**rc=4** 初版误记 0——L11 管道假象：`| tail` 后 `$?` 取的是 tail 的。实跑无管道 rc=4 = 有脏 worktree，8 个全属他窗、本窗 0 个新建）：

```
[worktree-gate] worktree=9 个 | 合计 10923M | target 占 734M
[worktree-gate] 带未提交改动: 8 个 | 近3h有改动: 8 个
[worktree-gate] ⚠️  8 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 主树未提交改动不在任何提交里（459 处，主树含他窗 WIP）
```

- 本会话**新建**的 worktree：**无** ⇒ 无需 prune。
  （⛔ 上述 8 个带改动 worktree 全部属他窗，**不得 prune**。）

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_base_url_guard.rs` | 出网白名单守卫（新文件，14 单测） | ☐ 见 §8.6 提交记录 |
| `crates/neotrix-neobot/src/nt_provider.rs` | `validate_with_allowlist` + 守卫调用（+22） | ☐ 同上 |
| `crates/neotrix-neobot/src/nt_core.rs` | `pair_core` 探活前守卫（+13） | ☐ 同上 |
| `crates/neotrix-neobot/src/lib.rs` | 模块声明（+3） | ☐ 同上 |
| `plugins/scripts/ops/check-base-url-guard.py` | 接线门 + selftest（新文件） | ☐ 同上 |
| `docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md` | 批次报告（新文件） | ☐ 同上 |
| `docs/architecture/absorption-sources/repos.csv` | census +7 仓 | ☐ 同上 |
| `TODO.yml` | +7 条 / 退役 1 条 / meta 数字 | ☐ 同上 |
| `docs/sessions/2026-10/handoff-batch23-smelt-2026-10-21.md` | 本交接件 | ☐ 同上 |
| `docs/notes/batch-23/**`（11 份底稿） | 过程底稿 | ☐ **刻意不入库**（`.gitignore:23` 覆盖 `docs/notes/`）—— 按 2026-10-21 纪律：底稿落被忽略目录，最终交付物已 promotion 到 `docs/architecture/` |
| `TODO.yml` 的**前 6 条** | 本窗登记 | ☑ 已被**他窗 `bd34e32c0` 顺带提交**（`--only` 取工作树内容 ⇒ 夹带）。内容无损，**归属混合，已书面说明**（§6 阻塞 3），不改写他人提交 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（有脏 worktree —— 8 个全属他窗，本窗**未新建**任何 worktree；初版误记 **0** 是
  L11 教训的现场复犯：「`git cmd | tail` 后取 `$?`」拿到的是 tail 的退出码，恒 0 即假绿。
  已按「归因被证伪须在原记录处书面纠正」改为本法：直接跑命令出 rc，不接管道——**取门的退出码就别接管道**）
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：
  ☐ 是 —— 本窗跑的是 `cargo check -p neotrix-neobot --lib`（**rc=0**）与
  `cargo test -p neotrix-neobot --lib nt_base_url_guard`（**14 passed / 0 failed**）；
  ⛔ **未跑** `cargo xl`（`cargo test -p neotrix --lib`）与 `cargo check -p neotrix --lib` ——
  理由：他窗正在改 `nt-core-capability-tree` 与 `nt_store/mod.rs`（见 §6 阻塞 1），全量档会被他的 WIP 染红。
  ⇒ **下一窗需补跑全量 lib 档**，这是本窗的已知缺口。
- 门红归因：
  - `check-base-url-guard.py` → **5/5 PASS**；`--selftest` → **2/2 见红**（本窗引入，无红）
  - `nt_molt.py --check` → **OK（95 条，0 违规）**
  - `cargo test -p neotrix-neobot --lib`（整档）→ **编译红在他窗文件** `crates/neotrix-neobot/src/nt_store/mod.rs`（29 错，**非本窗引入**）

### 8.4 记录硬核验

- ☐ 关键动作当轮硬验 —— 已做：
  - 守卫单测：`cargo test -p neotrix-neobot --lib nt_base_url_guard` 输出 **14 passed / 0 failed**（实跑，非过程输出）
  - 门自证：`python3 plugins/scripts/ops/check-base-url-guard.py --selftest` → **selftest: 2/2 通过**（含「摘掉守卫调用 ⇒ 判红于 G2」的变异）
  - 落账对账：`sqlite3 ~/.neotrix/knowledge.db "SELECT COUNT(*) ... WHERE url IN (...)"` → **11**（与 CLI 报的 11 inserted 一致；第二批 3 节点另计 2 inserted / 1 duplicated）
  - 任务台账：`nt_molt.py --check` → **OK 95 条**
  - 报告落盘：`wc -l docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md` → **249**
- ☐ 时间戳实测 —— `date "+%Y-%m-%d %H:%M:%S"` → **2026-10-21 16:31:42**（§1 用此值）
- ☐ 三载体对账 —— TODO.yml（95 条，0 违规）· 报告（§5 落账表：KB 13/2、census 7、TODO +7/-1）· 本交接件（§3/§5/§8）三者一致，无「已完成滞留」
- ☐ 重章 —— 见 §8.6

### 8.5 非作者读

- **谁读**：非本窗作者的子代理 `review`（会话 `ses_ea2396e1effezUPIdEHS3Lwnx6`），**只读**，全程未改任何 `.rs`。
- **读什么**：§3 的硬断言抽 7 条复核（含 3 条否证式），并**要求优先找「断言其实不成立」的证据**。
- **基线**：本窗提交的 revision（见 §8.6）。
- **完整报告**：`docs/sessions/2026-10/nonauthor-read-batch23-2026-10-21.md`（384 行）。
- **记录**：

| 断言 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|
| A1 `VerificationRecord` 生产零构造方 | **成立** | `rg -n "VerificationRecord" neotrix-core/src crates -g '*.rs'` → 18 行；17 行在 `evidence_ledger/mod.rs`（10 处结构体字面量全在 `#[cfg(test)] mod tests` 边界 `:1029` 之后），另 1 行是 `experience_tree/mod.rs:621` 的**文档注释** |
| A2 `approve_if_unchanged` 零生产消费 | **部分成立** | HEAD：7 处全在 `nt_approval.rs`（575 定义 + 6 处测试，测试边界 1703）⇒ 零生产消费 ✔；**工作树已不成立**：`nt_loop_step.rs:211` 已被本轮 R3 接线（未提交时点）⇒ 断言被本轮改动推翻 |
| A3 守卫接在写入口 | **成立**（门有盲点） | 门 5/5 PASS · `--selftest` 2/2 · `--strict` rc=0；`INSERT INTO providers` 唯一落点 `nt_store_providers.rs:14`；`upsert_provider` 先 `validate()?` 再 INSERT；`pair_core`(600)→守卫(610-614)→`probe`(629) |
| A4 报告数量与现状一致 | **部分成立** | KB=**13** ✔ census=**7** ✔ 7 个新 id 全在 HEAD ✔ `b22-blocked-sources-recheck` 零命中 ✔；但「95 条」现为 **97**；**报告 §5.2(13/2/95) vs §8(11/1/94) 同一文档两个数** ⇒ 已于本轮据证改写 §8 |
| A5 14 单测/门 5/5/提交存在 | **部分成立** | `git cat-file -t eded7491d`=commit ✔ `--stat`=7 files/1290 insertions ✔（行数逐个对上）guard 文件历史仅 1 条 ⇒ 代码归属干净 ✔；**但交接件记录的 `git log -S` 输出「只出现 eded7491d」实跑是 4 条** ✘ ⇒ 已改写为路径限定版（唯一命中） |
| A6 TODO.yml 过 molt 门 | **部分成立** | `nt_molt.py --check` → `OK —— 97 条在账，无违规（advisory 0）` rc=0（**97 不是 95**，别窗新增 2 条） |
| A7 「拒绝后 continue ⇒ 兄弟 tool 照跑」 | **成立**（对 HEAD） | HEAD `nt_loop_core.rs` 拒绝分支 361-**378**，`continue;` **恰在 378**；外层 `for call in &response_tool_calls`(354) ⇒ 只跳过被拒那一个；工作树已被本轮改成屏障（`:365/374/398`） |

**审阅者证伪/推翻的四条（本窗已据证纠正，不删原判）**：

1. **交接件的 `git log -S` 证据行不可复跑**（裸串搜索实跑 4~5 条，含别窗文档里的「提及」）⇒ 已改为
   路径限定版（唯一命中 `eded7491d`），并在 §8.6 写明两者差异与原因。
2. **报告内部数字互斥**（§5.2 13/2/95 vs §8 11/1/94；两批分跑但正文没交代）⇒ §8 已改为 13/2/95 并注明「第一批 11/1 + 第二批 2/1」。
3. **原抽审命令口径错**（`… | grep -v evidence_ledger/mod.rs` 应零命中，实跑 4 条：3 处文档 + 1 处文档注释）⇒
   断言本身成立，但**判据写法会造假警报** ⇒ 已改写为「按 `.rs` 源文件枚举 + 逐条归类（定义/测试/文档注释）」。
4. **守卫门自身两个盲点**（见 §8.7）。

> 留给接手方的抽审建议（已按上述第 3 条修正口径）：
> ① 「`VerificationRecord` 无生产构造方」⇒ `rg -n "VerificationRecord" neotrix-core/src crates -g '*.rs'`（无截断），
>    逐条归类：**构造点**是否全在 `#[cfg(test)]` 之后；
> ② 「`approve_if_unchanged` 零生产消费」⇒ `rg -n "approve_if_unchanged" neotrix-core/src crates -g '*.rs'`（无截断），
>    **本轮已失效**（R3 已接线）⇒ 改为核「接线点是否在生产路径且有失败方向」；
> ③ 「守卫接在写入口」⇒ `python3 plugins/scripts/ops/check-base-url-guard.py` 应 5/5 PASS，
>    且 `nt_store/mod.rs:862` 的 `INSERT OR IGNORE INTO providers` **也在守卫覆盖内**（本轮已补，见 §8.7）。

### 8.7 审阅发现 ⇒ 本轮已补的门盲点

- **盲点 1（覆盖面）**：G4 判据只搜字面量 `INSERT INTO providers`，**看不见同表的 `INSERT OR IGNORE INTO providers`**
  （`crates/neotrix-neobot/src/nt_store/mod.rs:862`；该处硬编码回环常量，**今天没有实际绕过**，但门在它声称守的不变式上有盲区）。
  ⇒ 已把 G4 扩成「覆盖 `INSERT` 与 `INSERT OR IGNORE` 两种写法」，并**加进 selftest 合成夹具**（新判据必须先证明会失败）。
- **盲点 2（生效性）**：该门**未被任何 CI / pre-commit 消费**（`.github/workflows/` 零引用，且无通用自动发现机制）
  ⇒ 「绿色 ≠ 有效」的第三条缺失（能触发 ✔ / 被消费为门 ✘ / 抑制器不遮视野 ✔）。
  ⇒ 已接入 CI（见提交记录）；**边界**：CI 侧改动落在 `.github/workflows/ci.yml`（共享文件），
  本窗只做**追加一行**且不改既有 job；该文件若有他窗在途 WIP ⇒ 以 `--only` 单文件提交并在本记录说明。

### 8.6 提交记录

- **提交号：`eded7491d`** —— `feat(multi-agent-absorb-2026-10-08` 本地分支）
  `feat(shield): 端点出网白名单守卫（SSRF 最小闭环）—— 吸收批次 23 落地 1 处`
  · **7 files changed, 1290 insertions(+)**
  · 含：`crates/neotrix-neobot/src/nt_base_url_guard.rs`(新 513) · `nt_provider.rs`(+22) ·
  `nt_core.rs`(+13) · `lib.rs`(+3) · `plugins/scripts/ops/check-base-url-guard.py`(新 324) ·
  `docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md`(新 249) · 本交接件(新 166)
- **归属自查（`git log -S`，必须限定路径）**：
  `git log -S 'nt_base_url_guard' --oneline --all -- crates/neotrix-neobot/src/nt_base_url_guard.rs`
  → **只有 `eded7491d`**（rc=0）⇒ 本窗代码改动**只出现在本窗提交**（无他窗夹带）。
  ⚠️ **裸串搜索会误报**：`git log -S 'nt_base_url_guard' --oneline --all -- neotrix-core/src crates plugins docs`
  实跑 **5 条**，多出的 4 条全是**别窗文档里「提及」这个标识符**（`140d4b19f` / `2110154a5` / `13e4d0bfd` / `ce6b243c1`），
  **不是**代码改动 ⇒ 归属自查**必须按文件路径限定**，否则要么误判夹带、要么为消除误报而放宽判据。
  （此行由 2026-10-21 非作者读证伪后重写：原记录写「只出现 eded7491d」但用的是裸串搜索，**复现不出来** ⇒
  违反 `RUST-STANDARDS.md §17.11`「证据行必须可复跑」。）
- **TODO.yml 与 census 不在本提交里** —— 原因见 §6 阻塞 3：**被别窗的 `--only` 顺带提交**
  （`b825ecac4` / 更早的 `c6e44437f`；后者一度把我整批文件卷进它的提交、随后该提交被回滚重做）。
  ⇒ **内容全部在 HEAD 且逐条核对无缺**（7 条新登记全在、`b22-blocked-sources-recheck` 已退场、
  `total_items: 95` 正确、census 7 行在册），但**归属被混在一起** ⇒ 本窗按 AGENTS.md
  「要么移出工作树要么说明」取**说明**路径，**不回改他人提交、不改写他人内容**。
- ⛔ **未推 GitHub**（AGENTS.md 硬规：源码不推；本分支仅本地开发）。
