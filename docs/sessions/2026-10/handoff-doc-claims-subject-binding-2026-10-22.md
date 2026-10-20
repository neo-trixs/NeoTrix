# handoff — check-doc-claims 断言主语绑定（2026-10-22）

## 1. 会话标识

- 窗口：本次裁决窗（承接「文档断言 vs 门」的子任务）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-22

## 2. 目标（一句话）

> 裁决 `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md:32` 的「零生产消费者」断言与
> `plugins/scripts/check-doc-claims.sh` 的门**谁错了**，修错的那个；并给门补上活/死两态回归。

## 3. 已完成

**裁决结论：门错、文档对。文档一个字未改。**

- [x] 事实核验（文档断言为真）：
  - `neotrix-core/src/l4_emotion/nt_feel/salesperson_profiling.rs:165` = `pub fn generate_profile(` 的**定义**；
    调用点 965 / 982 / 1008 / 1009 / 1040 / 1054 / 1136 **全部**落在 `#[cfg(test)] mod tests`（`:835-836` 起）内
    ⇒ 生产区（1..834）内除定义外无任何调用 ⇒ **零生产消费者**。
  - `git grep -nw SalespersonProfiler -- '*.rs'`（排除本文件）⇒ **零命中**；
    `git ls-files "*salesperson_profiling*"` ⇒ 仅本文件一个。
  - `python3 plugins/scripts/ops/rg_reliable.py 'generate_profile' --glob '*.rs'` ⇒ `hits=22 trusted=True`，
    命中全部落在本文件 / 文档 / TODO.yml，无外部生产调用点。
- [x] 定位门的误判根因：旧抽取规则 = 「**整行所有**反引号 token 都当断言对象」，
  ⇒ 把 M5 行的断言绑到了同行的 `nt_agent`（`crates/neotrix-neobot/src/nt_agent.rs`，24 个消费者）⇒ **假红**。
- [x] 修门（`plugins/scripts/check-doc-claims.sh`）：
  - 主语改为**绑定到断言短语**：取短语所在段**最近的前置**反引号 token，无前置才取最近的后置 token；
    awk 实现在 `:196-250`（含两条 BSD awk 方言地雷注释：`split()` 是 1 基；第三参是 ERE 故短语表用空格分隔）。
  - 短语表收敛为**单一事实源** `CLAIM_PHRASES`（`:174`），行级判定与 awk 共用。
  - 新增 `--selftest`（`:44-160`）：临时 git 仓内跑**死态 / 活态 / 变异**三态。
- [x] 补回归（`plugins/scripts/probes/check-doc-claims.sh`）：
  - 新增**活态**断言（`:126-161`，窄口径：注入前后门的失败数与退出码都不变）。
  - 修 `restore` 静默失效（`:37-50`）：源缺失必须**响亮**失败。
- [x] 更新门登记（`plugins/scripts/gate-registry.tsv:35`）：追加 2026-10-22 勘误，原记录不删。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `plugins/scripts/check-doc-claims.sh` | 主语绑定 + `--selftest`；已跑通（见 §8.3） | 是（只碰门，不碰 crates） |
| `plugins/scripts/probes/check-doc-claims.sh` | 活态回归 + `restore` 响亮失败 | 是（与上一条同批） |
| `plugins/scripts/gate-registry.tsv` | 仅第 35 行 note 追加勘误 | 是（与上一条同批） |

> ⛔ **文档未改**（裁决为「门错、文档对」⇒ 按纪律不得改文档）。

## 5. 下一步（按优先级排序）

1. 提交上表三个文件（`bash plugins/scripts/ops/nt_commit_safe.sh --declared <清单> --message "..."`；
   ⛔ 共享 index 下禁 `git add -A`、禁裸 `git commit`）。
2. 若要扩大门的覆盖面（**未做，属另立一单**）：门的解析器只能判**文件/模块**级断言，
   函数级断言（如 `generate_profile`）当前**不可判** ⇒ 被跳过。可考虑「符号 → 定义文件」解析，
   但会显著扩大误报面，需另做活/死两态回归后再上。
3. `DOC_CLAIMS_SESSIONS=1` 口径下本门仍报 3 处红（`docs/sessions/**/handoff-*.md` 的时点记录），
   属**既有**行为（默认口径豁免 sessions），与本次改动无关。
   实测对照：同口径下旧门报 5 处、新门报 3 处 ⇒ 本轮消掉 2 处**误判**
   （`nt_agent` 与 `nt_text_transform`），余下 3 处是时点记录里的真实计数差异。

## 6. 阻塞点

- 无。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再 `git diff -- plugins/scripts/check-doc-claims.sh plugins/scripts/probes/check-doc-claims.sh plugins/scripts/gate-registry.tsv`。
- 禁止事项：**不要**改 `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md`（裁决：文档是对的）；
  **不要**把主树的 296 处未提交改动当成自己的（本窗只动了上表 3 个文件）。
- 风险提示：主树有其它窗口在途改动，`gate-registry.tsv` 与 `plugins/scripts/**` 可能被同窗再改 ⇒ 提交前重新 `git status --porcelain -- <路径>`。

## 8. 收工自查（2026-09-28 起**必填**，空着视为交接未完成）

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（节选）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/neobot-e2e-build | 8d658f884 | HEAD | 1 | 9116M | 0M | no
[worktree-gate] ℹ️  **主树**：296 处未提交 | target 67113M（**只报告，不影响退出码**）
[worktree-gate] worktree=1 个 | 合计 9116M | target 占 0M
[worktree-gate] 带未提交改动: 1 个 | 近3h有改动: 0 个
```

- 本会话**未新建**任何 worktree ⇒ 无需 `prune`。
- 上面那 1 个 worktree（`neobot-e2e-build`）**不是本窗创建**（本窗全程只在主树改 3 个文件），
  按纪律**不代删**（`prune` 属其它窗口/环境的处置面）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向（勾一个） |
|---|---|---|
| `plugins/scripts/check-doc-claims.sh` | 断言主语绑定 + `--selftest` | ☐ `git add` 已提交　☑ **留给主 agent 提交**（本窗按指令不 commit） |
| `plugins/scripts/probes/check-doc-claims.sh` | 活态回归 + `restore` 响亮失败 | ☐ `git add` 已提交　☑ **留给主 agent 提交** |
| `plugins/scripts/gate-registry.tsv` | 第 35 行 note 追加勘误 | ☐ `git add` 已提交　☑ **留给主 agent 提交** |

> 本窗按上游指令**不执行** `git add` / `git commit` ⇒ 三者均留在工作树，由主 agent 提交。

### 8.3 门状态

- `nt_worktree_gate.sh check` 的 exit code：`4`（主树 296 处未提交 + 1 个带脏 worktree；**非本窗引入**）。
- 本窗**未改任何 `.rs`** ⇒ **不需要** `cargo xl` / `cargo check`（也未跑：无 Rust 改动）。
- 本窗涉及的门，逐条实测：

| 命令 | 结果 |
|---|---|
| `bash plugins/scripts/check-doc-claims.sh` | **rc=0**（修前 rc=1 假红） |
| `bash plugins/scripts/check-doc-claims.sh --selftest` | **rc=0**（死态/活态/变异 三态全 PASS） |
| `bash plugins/scripts/probes/check-doc-claims.sh` | **rc=0**（死态 + 活态 + 字节安全） |
| `bash plugins/scripts/check-gate-satisfiable.sh --allow-dirty --only plugins/scripts/check-doc-claims.sh` | **rc=0**，`Q2=0 Q1=0`、`⛔ 当前恒红: 0` |
| `bash plugins/scripts/check-shfmt.sh` | **rc=1**，但**非本窗引入**：报红的 12 个文件本窗**一个都没碰**，且 `git status` 对它们**为空** ⇒ 它们的分歧**存在于 HEAD** 而**不在 shfmt 基线里**（基线陈旧）。本窗两个文件（`check-doc-claims.sh` / `probes/check-doc-claims.sh`）**仍在基线内**（第 13/75 行）、仍与 HEAD 同档分叉 ⇒ **未引入新分叉** |
| `shellcheck -S warning`（两文件） | 与 HEAD 版**同档**（2 处既有 SC2207，无新增） |
| `bash -n`（两文件） | 通过 |

- **变异证据**（本仓纪律：新门/改判据必须先证明自己会失败）：
  - 旧门跑新夹具 ⇒ 活态**判红**（`声称「nt_probe_busy_mod」`）⇒ 活态夹具确实能判别新旧；
  - 旧门跑真实语料 ⇒ 假红（`声称「nt_agent」`，24 个消费者）；
  - 把新门的抽取段换回旧规则后 `--selftest` ⇒ **rc=1**（活态被判红）⇒ selftest 会失败，不是空证明。

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验**：门/探针/元门的 rc 均由当轮实跑取得（未引用过程输出）。
- ☑ **时间戳实测**：2026-10-22 取自会话上下文。
- ☑ **三载体对账**：本窗**未**在 TODO.yml / session 工单新增条目（纯门修复，无需落账）⇒ 无「已完成滞留」。
- ☐ **重章**：本件写完后 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>`；
  本件此后若被改动须重章（改后重 stamp + `verify` 得 rc=0）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| 待填（非本窗作者） | | §3 的 file:line 断言 ≥2 条，其中 ≥1 条否证式 | | |

> 本窗**自读不计**（R-GRAN-3：自研判据的首版输出不得直接采信）。接手方请抽 ≥2 条复核，
> 其中 ≥1 条为否证式（如「`generate_profile` 在生产区无调用点」⇒ 给 0 行证据）。

### 8.6 破损归属

- 本轮**未引入**任何编译/测试失败（未改 `.rs`）。
- `check-shfmt.sh` rc=1 属 **HEAD 既有**（基线陈旧）：报红的 12 个文件本窗未碰、`git status` 对其为空、
  且其分歧存在于 HEAD 却不在基线内 ⇒ 非本轮引入（§8.3 表内已注明）。
- `DOC_CLAIMS_SESSIONS=1` 口径下余下的 3 处红属**HEAD 既有**（时点性交接记录，默认口径豁免），
  非本轮引入；本轮把该口径的误判从 5 处降到 3 处（消掉 `nt_agent`、`nt_text_transform` 两处）。
