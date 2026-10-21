# 非作者读 · 批次 23 熔炼复核（2026-10-21）

> **读件人**：独立审阅代理（非批次 23 作者、非作者同源子代理）
> **被读件**：`docs/architecture/absorption/ABSORPTION-BATCH-23-2026-10-21.md`（249 行）
> ＋ `docs/sessions/2026-10/handoff-batch23-smelt-2026-10-21.md`（166 行 @ `eded7491d`，现 190 行）
> **复核时点**：2026-10-21 17:29–17:33 ｜ **分支** `feat/multi-agent-absorb-2026-10-08`
> **复核基线**：起点 HEAD `5c6b2d4ce` → 复核结束时 HEAD 已被他窗推进到 `b3e711304`
> （复核期间另有窗口在并发提交与跑 `cargo test -p neotrix-neobot --lib`，见 §5.3 冲突说明）
> **约束**：全程只读；未改任何 `.rs`；未 `git add/commit/push`；未跑 `--all-targets` / 全量 `cargo test`。
> **取证纪律**：否定断言一律无截断枚举（`rg -n` 全量 + `rg -c` 计数），不用 `| head -N` 下结论；
> 数量断言一律附复跑命令 + 实测输出。

---

## 1. 结论摘要

| 裁决 | 条数 | 条目 |
|---|---|---|
| **成立** | 3 | A1、A3、A7 |
| **部分成立** | 4 | A2、A4、A5、A6 |
| **不成立** | 0（但 **A5 的「记录证据行」不成立**、**A2 在工作树已不成立**） | — |

**我证伪/推翻的**：

1. **A5 的证据行不成立** —— 交接件 §8.6 写「`git log -S 'nt_base_url_guard' --oneline --all -- neotrix-core/src crates plugins docs`
   → **只出现 `eded7491d`**」。**实跑返回 4 条**（`2110154a5` / `13e4d0bfd` / `ce6b243c1` / `eded7491d`）。
   结论方向仍对（**代码**只在 `eded7491d`），但**记录下来的输出复现不出来**。
2. **A2 在当前工作树已不成立** —— `nt_loop_step.rs:211` 已接上 `approve_if_unchanged`
   （并发窗口在途的 R3 接线，未提交）。按任务约定如实报告：**断言已被本轮改动推翻**。
3. **A4 的「95 条」已过期（现 97）**，且**报告自身 §5.2 与 §8 对同一事实给了两个数**
   （13/2/95 vs 11/1/94）—— 报告内部不自洽。
4. **A3 成立，但门本身有两个盲点**（G4 只认字面量 `INSERT INTO providers`，漏掉同表另一处
   `INSERT OR IGNORE INTO providers`；且该门**未被任何 CI / pre-commit 消费**）。

---

## 2. 逐条裁决表

| 断言 | 裁决 | 证据命令 | 关键输出摘录 |
|---|---|---|---|
| **A1** `VerificationRecord` 生产代码无构造方 | **成立**（取证口径有瑕疵，见 §3.4） | `rg -n "VerificationRecord" neotrix-core/src crates -g '*.rs'`（无截断）＋ `rg -c` | 18 行：17 行在 `evidence_ledger/mod.rs`（定义 397 / impl 412 / 字段 298 / 入参 521·787），1 行在 `experience_tree/mod.rs:621`（**纯文档注释**）。10 处结构体字面量全在 `1123…1516`，测试模块边界 `#[cfg(test)] mod tests` 在 **1029** ⇒ 生产零构造 |
| **A2** `approve_if_unchanged` 生产零消费 | **部分成立**：HEAD 成立（零生产消费）；**工作树已不成立** | `git grep -c "approve_if_unchanged" HEAD -- neotrix-core/src crates` ／ `rg -c "approve_if_unchanged" neotrix-core/src crates -g '*.rs'` | HEAD：7 处，**全在 `nt_approval.rs`**（575 定义 + 1731/1748/1773/1820/1831/1834，`#[cfg(test)]` 边界在 1703 ⇒ 6 处是测试）⇒ 零生产消费 ✔<br>工作树：**8 处**，多出 `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:211`（新函数 `approve_pending_by_fingerprint`，**未提交**，另一窗口在途）⇒ **断言被本轮改动推翻** |
| **A3** 守卫真接在写入口 | **成立**（门有盲点，见 §3.3） | `python3 plugins/scripts/ops/check-base-url-guard.py` ／ `--selftest` ／ `--strict`；`rg -n "INSERT INTO providers" --glob '!target/**' .`；读 `nt_provider.rs` / `nt_core.rs` | 门：`5/5 判据通过`（rc=0）／ selftest `2/2 通过` ／ `--strict` rc=0<br>`INSERT INTO providers` 生产侧唯一落点 `nt_store_providers.rs:14` ✔<br>`upsert_provider` **先** `provider.validate()?`（`nt_store_providers.rs:11`）**再** INSERT ✔<br>`pair_core`（`nt_core.rs:600`）→ 守卫 `610-614` → `probe(...)` `629` ⇒ **先守卫后探活** ✔ |
| **A4** 报告关键数量与仓库现状一致 | **部分成立**：13/7/7/退役 全部对得上；「95 条」过期；**报告内部两处数字互斥** | `sqlite3 ~/.neotrix/knowledge.db "SELECT COUNT(*) …source='user-batch-2026-10-21-b23'"`；`rg -c "batch23" docs/architecture/absorption-sources/repos.csv`；`git grep -c -- "- id: <id>" HEAD -- TODO.yml`；`rg -n "b22-blocked-sources-recheck" TODO.yml` | KB = **13** ✔（13 个 URL 已逐条列出）<br>census = **7** 行 ✔<br>7 个新 id 在 HEAD **全部命中**（各 1）✔<br>`b22-blocked-sources-recheck` → **零命中（exit 1）** ✔<br>但 molt 实测 **97 条**（非 95）✘；报告 §5.2「13 inserted/2 duplicated/95 条」 vs §8「11 inserted/1 duplicated/94 条」**同一文档两个数** ✘ |
| **A5** 交接件声称 14 单测 / 门 5/5 / molt 95 条 / 提交 `eded7491d` 存在且代码只在自己提交 | **部分成立**：提交与代码归属 ✔；**记录下来的 `git log -S` 输出不成立** | `git cat-file -t eded7491d`；`git show --stat eded7491d`；`git log -S 'nt_base_url_guard' --oneline --all -- neotrix-core/src crates plugins docs`；`git log --oneline --all -- crates/neotrix-neobot/src/nt_base_url_guard.rs` | `git cat-file -t eded7491d` → `commit` ✔<br>`--stat` → **7 files changed, 1290 insertions(+)** ✔（文件集与行数逐个复核：guard 513 / provider +22 / core +13 / lib +3 / gate 324 / report 249 / handoff 166，全部对上）<br>`git log -- <guard 文件>` → **仅 1 条 `eded7491d`** ⇒ **代码归属干净** ✔<br>⛔ 交接件记录的 `git log -S` 输出「只出现 `eded7491d`」**实跑为 4 条** ✘ |
| **A6** `TODO.yml` 当前是否通过 molt 门 | **部分成立**：门通过（0 违规），但条数是 **97** 不是 95 | `python3 plugins/scripts/ops/nt_molt.py --check` | `[molt] OK —— TODO.yml: 97 条在账，无违规（advisory 0 条）`，`MOLT_EXIT=0` |
| **A7** R1 的现状描述「拒绝后 `continue` ⇒ 同轮兄弟 tool 照跑」 | **成立**（对 HEAD 成立；工作树已被并发窗口改成屏障实现） | `git show HEAD:…/nt_loop_core.rs` 读 350-395 行；工作树同段对照 | HEAD：拒绝分支 `361-378`，**`continue;` 恰在 378 行**（与报告引用完全一致）；外层 `for call in &response_tool_calls`（354）⇒ `continue` **只跳过被拒的那一个**，兄弟 tool 继续迭代并执行（各自再过一次 `check_tool_approval`）⇒ 描述准确 ✔<br>工作树：并发窗口已实现回合级屏障（`approval_barrier` 在 `nt_loop_core.rs:365/374/398`，常量 `:19`，测试 `:608`）⇒ 报告的「现状」已被超越 |

---

## 3. 不成立 / 部分成立项的详细说明

### 3.1 【A5】交接件 §8.6 记录的 `git log -S` 输出复现不出来 ⇒ **证据行不成立**

交接件（`docs/sessions/2026-10/handoff-batch23-smelt-2026-10-21.md` §8.6 第 183-184 行）写：

> **归属自查（`git log -S`）**：`git log -S 'nt_base_url_guard' --oneline --all -- neotrix-core/src crates plugins docs`
> → **只出现 `eded7491d`** ⇒ 本窗代码改动**只出现在本窗提交**（无他窗夹带）。

**复跑（用交接件里写的同一条命令、同一个路径集）**：

```
$ git log -S 'nt_base_url_guard' --oneline --all -- neotrix-core/src crates plugins docs | cat -n
     1  2110154a5 docs(absorption): shuttle / OpenIntelligentUI / replica-skill / sumus.im 参考 ＋ 交接件补记
     2  13e4d0bfd 磁盘清理补齐(disktree 熔炼) + 审批一次性持久认领(paperclip 熔炼)
     3  ce6b243c1 docs(handoff): 批次 23 熔炼交接件补记提交号 eded7491d + --only 夹带两轮活样本
     4  eded7491d feat(shield): 端点出网白名单守卫（SSRF 最小闭环）—— 吸收批次 23 落地 1 处
```

⇒ **4 条，不是 1 条**。

**根因**：这条命令按**字符串内容**搜索，`nt_base_url_guard` 这个名字出现在别窗的**文档/台账**里也会命中：

- `2110154a5` 的 handoff 正文：「⛔ 不碰、不提交：…`nt_base_url_guard.rs`」；
- `13e4d0bfd` 的 handoff 正文：「本窗只动了 `nt_store/`（冷）+ `nt_agent.rs`」（点名了它**没**动的文件）；
- `ce6b243c1` 的交接件补记（作者自己写的自证命令原文）。

**结论方向仍成立**，但要用对的命令 —— 按**文件路径**而不是字符串搜：

```
$ git log --oneline --all -- crates/neotrix-neobot/src/nt_base_url_guard.rs | cat -n
     1  eded7491d feat(shield): 端点出网白名单守卫（SSRF 最小闭环）—— 吸收批次 23 落地 1 处
```

⇒ **代码文件只出现在 `eded7491d`** ✔（`nt_provider.rs` / `nt_core.rs` / `lib.rs` 的本窗 hunk 同理，见下）。

**按本仓纪律（`RUST-STANDARDS.md §17.11`「取证粒度纪律」· L8「绿色≠有效」）**：
交接件里写下来的「证据输出」必须是**能复跑复现的**。这一行现在是一句**不可复现的断言**，
它比没有这句更危险 —— 下一窗若照抄这条命令，会得到 4 条输出而不知道哪条算「他窗夹带」，
从而误判或漏判。

**顺带记录的归属实况（与作者 §6 阻塞 3 的自述一致）**：

- 7 个新 TODO id 里 **6 个**落在 `bd34e32c0`（他窗提交，主题是 commit-attribution-gate / acp-server），
  **1 个**（`secret-vault-key-not-agent-visible`）落在 `b825ecac4`；
- `b22-blocked-sources-recheck` 已退场 ✔；census 7 行在 HEAD ✔；
- ⇒ 作者「内容无损、归属混合、书面说明」的处理方式**与仓库现状一致**，此处不构成指责，
  只是**交接件里那条命令的输出写错了**。

### 3.2 【A2】断言在当前工作树已被本轮并发改动推翻

```
$ rg -c "approve_if_unchanged" neotrix-core/src crates -g '*.rs'
neotrix-core/src/l6_meta/nt_approval.rs:7
neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:1      ← 新增
```

`nt_loop_step.rs:211` 落在新函数里（并发窗口的 R3「指纹执行点」接线，**未提交**）：

```rust
fn approve_pending_by_fingerprint(
    guard: &mut ApprovalEngine,
    pending_id: &str,
    presented: &ActionType,
) -> Result<(), String> {
    match guard.approve_if_unchanged(pending_id, presented) {   // ← :211
        Ok(_) => Ok(()),
        Err(e) => Err(approval_failure_message(&e)),
    }
}
```

**状态判定**：

| 基线 | 裁决 |
|---|---|
| `HEAD`（`git grep … HEAD`） | **成立** —— 7 处全在 `nt_approval.rs`，生产零消费者（与报告 §4「7 命中全在同文件」逐字吻合） |
| 工作树 | **不成立** —— 已被消费 |

⇒ 作者的 A2 断言本身**没有写错**（在 `eded7491d` 时点是真的）；只是**复核时点**上它已过期。
这也是本仓铁律「文档里的行号/状态是待验证的断言，不是事实」的一个新样本。

### 3.3 【A3】断言成立，但**门本身有两个盲点**（这是本轮最值得改的东西）

**盲点 ①：G4 用字面量字符串搜 `INSERT INTO providers`，看不见同表的另一种写法。**

门的自述（`plugins/scripts/ops/check-base-url-guard.py` 头注 L19-20）：

> G4 `providers` 表的 INSERT **只**出现在 `nt_store_providers.rs`
> （出现第二处 = 绕过写入口 = 守卫失效）。

实现（L187）：

```python
insert_sites = find_files_with(root, "crates/neotrix-neobot/src", "INSERT INTO providers")
g4 = insert_sites == [STORE_REL]
```

**实测同表还有第二处写**（无截断枚举）：

```
$ rg -n "INTO providers|UPDATE providers|REPLACE INTO providers" --glob '!target/**' --glob '!**/target/**' .
./crates/neotrix-neobot/src/nt_store/mod.rs:862:                "INSERT OR IGNORE INTO providers(name,base_url,key_env,model,enabled,created_at)
./crates/neotrix-neobot/src/nt_store/mod.rs:871:                "UPDATE providers SET model='neotrix-crystal' WHERE name='neotrix' AND model=''",
./crates/neotrix-neobot/src/nt_store/nt_store_providers.rs:14:            "INSERT INTO providers(name,base_url,key_env,model,enabled,created_at)
./crates/neotrix-neobot/src/nt_store/nt_store_providers.rs:106:            "UPDATE providers SET enabled=?1 WHERE name=?2",
```

⇒ `nt_store/mod.rs:862` 用的是 **`INSERT OR IGNORE INTO providers`**（内置端点自举，值是**硬编码常量**
`'http://127.0.0.1:3000/v1'` ⇒ **今天不构成 SSRF 绕过**，已核实）。

**但门的「唯一落点」不变式并没有被它自己强制**：把那条改成 `INSERT OR REPLACE INTO providers`，
或把绕过写在 `crates/neotrix-neobot/src` 之外（门的搜索域写死在 `crates/neotrix-neobot/src`），
**G4 仍会 5/5 PASS**。这正是本仓反复记过的「**报 PASS 却结构上不可能失败**」的近亲 ——
门在它声称要守的那条不变式上**有盲区**。

**盲点 ②：门没有被任何 CI / pre-commit 消费 ⇒ 是「可跑的门」不是「生效的门」。**

```
$ rg -n "check-base-url-guard" --glob '!target/**' --glob '!**/target/**' .
./TODO.yml:853:  evidence: … 门 plugins/scripts/ops/check-base-url-guard.py（5 判据 + --selftest 2/2 见红）…
./plugins/scripts/ops/check-base-url-guard.py:2:"""check-base-url-guard.py —— …
./plugins/scripts/ops/check-base-url-guard.py:28:    python3 plugins/scripts/ops/check-base-url-guard.py            # 只读判定
./plugins/scripts/ops/check-base-url-guard.py:29:    python3 plugins/scripts/ops/check-base-url-guard.py --selftest # 自证能红
./plugins/scripts/ops/check-base-url-guard.py:30:    python3 plugins/scripts/ops/check-base-url-guard.py --strict   # 有违规 exit 1
```

⇒ `.github/workflows/**` 与 `.git/hooks/pre-commit` 里**零引用**（CI 的 `ci.yml` 是**逐个点名**跑门的，
**没有通用自动发现**，所以新门不接进去就等于不接）。
按 `LESSONS-2026-10-07-open-gate-record-truth.md` L8「绿色≠有效：一条保证须同时满足
『能被触发 + **被消费为门** + 抑制器不遮视野』」⇒ **第三条不满足**。
门自己写了 `--strict`（违规 exit 1），但没人调它。

### 3.4 【A1】断言成立，但交接件 §8.5 给的「抽审命令」口径是错的

交接件 §8.5 第 171 行建议下一窗这样验：

> ① 否证式 —— 「`VerificationRecord` 无生产构造方」⇒ `rg -n "VerificationRecord" -g '!target' . | grep -v evidence_ledger/mod.rs` 应**零命中**；

**实跑**：

```
$ rg -n "VerificationRecord" -g '!target' . | grep -v evidence_ledger/mod.rs | wc -l
4
./docs/sessions/2026-10/handoff-rea-absorb-2026-10-11.md:27:      `VerificationRecord` / `CompletionSummary` 六类型 + `Claim` 七字段 +
./docs/architecture/absorption/ABSORPTION-REA-2026-10-11.md:50:| rea 同文件 …
./docs/architecture/absorption/ABSORPTION-REA-2026-10-11.md:77:`Disposition` / `VerificationRecord` / `CompletionSummary` 六类型 + `Claim` 七字段 +
./neotrix-core/src/l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs:621:/// (`VerificationRecord` + enumerates 本声明 + 观察级 + 权威可比) 来完成。
```

⇒ **4 条命中，不是零命中**（3 条在 docs，1 条是 `experience_tree/mod.rs:621` 的**文档注释**）。

**断言本身仍然成立**（逐条归类如下）：

| 命中位置 | 性质 | 是否生产构造方 |
|---|---|---|
| `evidence_ledger/mod.rs:298` | 字段类型 `Vec<VerificationRecord>` | ❌ |
| `evidence_ledger/mod.rs:397` | **结构体定义** | ❌ |
| `evidence_ledger/mod.rs:412` | `impl` 块 | ❌ |
| `evidence_ledger/mod.rs:521` | `add_verification(record)` 入参 | ❌ |
| `evidence_ledger/mod.rs:787` | `verify_claim_with(…, record)` 入参 | ❌ |
| `evidence_ledger/mod.rs:936` | 返回 `&[VerificationRecord]` | ❌ |
| `evidence_ledger/mod.rs:1123…1516`（10 处） | **结构体字面量** | ❌ —— 全在 `#[cfg(test)] mod tests`（边界 `:1029`）**之后** |
| `experience_tree/mod.rs:621` | **纯文档注释**（`///`） | ❌ |

⇒ **生产代码零构造方** ✔。旁证：`plugins/scripts/security-wiring-baseline.txt:730` 早已把
`VerificationRecord` 登记为 `ZERO_CONSUMER`；仓库自带的 `SECURITY-WIRING-TRIAGE-2026-10-19.md:84`
也把它列在零消费清单里 ⇒ 与本仓既有账**一致**。

**要修的是取证口径**：正确判据不是「字符串零命中」，而是
「**除 `evidence_ledger/mod.rs` 的 `#[cfg(test)]` 段外，无结构体字面量构造**」。
按现在的写法，下一窗照抄会得到 4 条命中 ⇒ **又一次「假设不成立」的假警报**。

### 3.5 【A4】数量对得上，但「95 条」过期 + **报告自身两处数字互斥**

**对得上的**（全部实测）：

| 报告声称 | 实测 | 结论 |
|---|---|---|
| KB 新增 **13** 节点 | `sqlite3 … WHERE json_extract(metadata,'$.source')='user-batch-2026-10-21-b23'` → **13**（列出 13 个 URL：git-ai / leanrea / red-bean-qing-tuan / jev-ultrafast / MemCurrent / cloudflare-security-audit / nvx / kapitsa / BitKindle / How-To-Secure-A-Linux-Server / headroom / SkillNet / xiryn） | ✔ |
| census 新增 **7** 仓 | `rg -c "batch23" docs/architecture/absorption-sources/repos.csv` → **7**（行 2344-2350） | ✔ |
| TODO 新增 **7** 条 | 7 个 id 在 HEAD 全部命中（各 1） | ✔ |
| 退役 **1** 条 `b22-blocked-sources-recheck` | `rg -n "b22-blocked-sources-recheck" TODO.yml` → **零命中（exit 1）** | ✔ |

**对不上的**：

1. **「95 条」已过期** ⇒ 现 **97**（`nt_molt.py --check`：`97 条在账，无违规`）。
   同一文件在 HEAD 提交 `5c6b2d4ce` 时是 **98**（`git show 5c6b2d4ce:TODO.yml | sed -n 7p` → `total_items: 98`），
   工作树被并发窗口改回 **97**。⇒ 作者的数字在**其提交时点是对的**
   （`git show eded7491d:TODO.yml | sed -n 7p` → `total_items: 95`），**不是作者写错，是数字会过期**。
   ⇒ 报告里的「条数」应写成「**本窗提交时点**的条数」，否则下一窗照抄会当成现值。
2. **报告内部数字互斥**（真·作者问题，同一份文档里对同一事实给了两个数）：
   - §5.2（行 151-153）：`13 inserted / 2 duplicated` ＋ `13 mapped` ＋ `OK（95 条在账，0 违规）`
   - §8「本窗实测」（行 233-234）：`OK（94 条，0 违规）` ＋ `11 inserted / 1 duplicated / 11 mapped`
   ⇒ 根因：**两批吸收分两次跑**（第一批 11 inserted/1 duplicated，第二批 2 inserted/1 duplicated ⇒ 合计 13/2），
   但报告**只在交接件 §8.4 交代了这个拆分**，**报告正文没有** ⇒ 读者会以为其中一处是错的。
   ⇒ 修法：报告 §8 加一行「第一批 11/1，第二批 2/1，合计 13/2」，或把 §8 的数改成合计数。

### 3.6 【A7】描述准确 —— 补上「读到的是哪个版本」的交代

**HEAD 版**（`git show HEAD:neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs`，350-395 行）：

```rust
350:  // 回填 assistant tool_calls + 逐个执行工具（含审批门槛）。
354:  for call in &response_tool_calls {
361:      if let Err(approval_err) =
362:          Self::check_tool_approval(&name, &args, on_approval.as_deref())
363:      {
364:          let content = format!("TOOL_ERROR: {}", approval_err);
            … 记 tool_log / 回填 tool 消息 …
378:          continue;          ← 报告引用的就是这一行
379:      }
```

⇒ `continue` 只作用于**当前这一个**被拒的 tool call；外层 `for` 继续迭代**兄弟 tool**，
兄弟 tool 会再走一次自己的 `check_tool_approval`（若也需审批则再审一次，未被拒就照跑）。
⇒ 报告「拒绝后 `continue` ⇒ 同轮兄弟 tool 照跑」**准确**，行号 **378** **精确命中**。

**工作树版**（并发窗口的 R1 已落地）：`nt_loop_core.rs:365` `let mut approval_barrier = false;`、
`:374` `if approval_barrier {` 跳过分支、`:398` `approval_barrier = true;`、`:19` 跳过消息常量、
`:608` `test_approval_barrier_skips_sibling_tool_in_same_turn`。
⇒ **我读到的是：HEAD = 报告描述的样子；工作树 = 屏障已实现**。报告的「现状」对基线成立，对工作树已过期。

---

## 4. 建议（作者/下一窗应补什么）

1. **改交接件 §8.6 的归属自查命令与输出**（P0，证据行必须可复现）：
   把 `git log -S 'nt_base_url_guard' …` 换成**按文件路径**的
   `git log --oneline --all -- crates/neotrix-neobot/src/nt_base_url_guard.rs`（实跑 = 1 条），
   并把交接件里「只出现 `eded7491d`」这句**改成实测到的 4 条**（附归类：3 条是文档/台账提及）。
   参照本仓 `LESSONS-2026-10-08` L9「提交后必须 `git log -S` 自查归属」的**正确形态**：
   自查要按**文件**或**代码块**归因，不按**裸字符串**。
2. **给 G4 换判据：按「写 `providers` 表的所有 SQL 动词」枚举，不按字面量**（P1）。
   最小改法：`find_files_with(root, "crates/neotrix-neobot/src", "INTO providers")`（去空格/大小写归一，
   可同时覆盖 `INSERT INTO` / `INSERT OR IGNORE INTO` / `INSERT OR REPLACE INTO`），
   并把 `nt_store/mod.rs:862` 显式列入**白名单**（它是硬编码回环自举，不是用户输入路径），
   同时在门输出里**点名这个白名单**，让「第二处」有名字而不是靠字面量侥幸不命中。
   补夹具：加一条「把 `INSERT INTO` 改成 `INSERT OR IGNORE INTO` ⇒ 必须判红」的 selftest 变体
   （现状下该变体**不会红** ⇒ 门在它声称守的不变式上确有盲区）。
3. **把门接进 CI**（P1，`ci.yml` 逐个点名跑门的写法）：

   ```yaml
   - run: python3 plugins/scripts/ops/check-base-url-guard.py --selftest
   - run: python3 plugins/scripts/ops/check-base-url-guard.py --strict
   ```

   否则它只是「能跑的门」，不是「生效的门」（`LESSONS-2026-10-07` L8 第三条件缺失）。
4. **报告 §8 的「本窗实测」数字与 §5.2 对齐**（P1）：要么两处都用合计数（13/2/95），
   要么在 §8 注明「第一批 11/1 + 第二批 2/1 = 合计 13/2」；`94 条` 与 `95 条` 只能留一个。
   另：所有「条数」补一句「**本窗提交时点**」，避免下一窗当成现值（现已 97）。
5. **交接件 §8.5 的抽审命令口径修正**（P2）：A1 的判据应写成
   「除 `evidence_ledger/mod.rs` 的 `#[cfg(test)]` 段（边界 `:1029`）外**无结构体字面量构造**」，
   而不是「字符串零命中」（后者实测 4 条命中，会造成假警报）。
6. **A2 在交接件里补一句时间戳**（P2）：「此断言在 `eded7491d` 时点为真；
   工作树已由并发窗口在 `nt_loop_step.rs:211` 消费」——
   这正是「文档里的状态是待验证的断言」的下一次生效机会。

---

## 5. 复核方法说明与冲突

### 5.1 复跑入口（本报告全部数字的来源）

```sh
# A1
rg -n "VerificationRecord" neotrix-core/src crates -g '*.rs'      # 18 行，无截断
rg -c "VerificationRecord" neotrix-core/src crates -g '*.rs'
rg -n "VerificationRecord" -g '!target' . | grep -v evidence_ledger/mod.rs   # 4 条（作者口径 ≠ 零）

# A2
git grep -c "approve_if_unchanged" HEAD -- neotrix-core/src crates  # 7（nt_approval.rs）
rg -c "approve_if_unchanged" neotrix-core/src crates -g '*.rs'      # 8（+ nt_loop_step.rs）

# A3
python3 plugins/scripts/ops/check-base-url-guard.py            # 5/5 PASS, rc=0
python3 plugins/scripts/ops/check-base-url-guard.py --selftest  # 2/2 通过
python3 plugins/scripts/ops/check-base-url-guard.py --strict    # rc=0
rg -n "INTO providers|UPDATE providers|REPLACE INTO providers" --glob '!target/**' --glob '!**/target/**' .

# A4
sqlite3 ~/.neotrix/knowledge.db "SELECT COUNT(*) FROM nodes WHERE json_extract(metadata,'$.source')='user-batch-2026-10-21-b23';"
rg -c "batch23" docs/architecture/absorption-sources/repos.csv
git grep -c -- "- id: approval-not-a-barrier" HEAD -- TODO.yml     # 7 个 id 各 1
rg -n "b22-blocked-sources-recheck" TODO.yml                        # exit 1（零命中）

# A5
git cat-file -t eded7491d
git show --stat eded7491d
git log -S 'nt_base_url_guard' --oneline --all -- neotrix-core/src crates plugins docs   # 4 条
git log --oneline --all -- crates/neotrix-neobot/src/nt_base_url_guard.rs                 # 1 条
git show eded7491d:crates/neotrix-neobot/src/nt_base_url_guard.rs | rg -c "^\s*#\[test\]"  # 14

# A6
python3 plugins/scripts/ops/nt_molt.py --check    # OK 97 条 0 违规

# A7
git show HEAD:neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs | sed -n '350,395p'
rg -n "approval_barrier" neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs
```

### 5.2 未做的事（诚实边界）

- **未重跑 `cargo test -p neotrix-neobot --lib nt_base_url_guard`** ⇒ 「14 passed / 0 failed」我只做了
  **静态佐证**：`git show eded7491d:…/nt_base_url_guard.rs | rg -c "^\s*#\[test\]"` = **14**，
  与声称的条数一致；**绿/红本身未由我复现**（见 §5.3）。
- **未跑 `cargo check --all-targets` / 全量 `cargo test`**（遵守只读约束 + 他窗在构建）。
- **未跑任何带 `--clean/--fix/--apply` 的门**；`nt_worktree_gate.sh check` 为只读体检（已跑）。

### 5.3 与并发窗口的冲突（影响可复现性，取证时必须知道）

复核窗口（17:29–17:33）内：

- **HEAD 被别窗推进**：`5c6b2d4ce` → `940be1a31` → `b3e711304`（10+ 条新提交）。
  ⇒ 复核结论对**起点 HEAD**（`5c6b2d4ce`）与**终点 HEAD**（`b3e711304`）**分别复跑过**，
  A1/A2/A4/A5/A7 的结论**在两个 HEAD 上都一致**（唯一变化：`total_items` 95→98→97）。
- **另一窗口正在跑 cargo**：`ps aux` 实测 17:29 有
  `cargo test -p neotrix-neobot --lib nt_redirect` 与 `cargo test -p neotrix-neobot --lib approval`
  ⇒ 我**主动放弃**重跑 14 条单测（避免抢构建锁）。
- **R1/R3 接线在工作树里进行中**：`nt_loop_core.rs` / `nt_loop_step.rs` 仍是 ` M`（未提交）
  ⇒ A2 的工作树态、A7 的工作树态随时可能再变；**本报告对工作树态的结论只对 17:33 这一秒成立**。

---

## 6. 一句话总结

> 批次 23 的**代码落地是真的**（守卫真的接在写入口、门 5/5 且自证能红、提交 `eded7491d` 的文件集与行数逐个对得上、
> 代码只在作者自己提交里）；**账目也是真的**（KB 13 / census 7 / TODO 7 新 + 1 退役）。
> 我**证伪的是三处「记录下来的证据」而非「事实」**：
> ① 交接件的 `git log -S` 输出写的是 1 条、实跑 4 条；
> ② 报告同一份文档里对「吸收条数」给了 11/1 与 13/2 两个数；
> ③ 交接件给下一窗的 A1 抽审命令（"应零命中"）实跑 4 条命中。
> 另发现**门自身两个盲点**（G4 看不见 `INSERT OR IGNORE INTO providers`；门未被 CI 消费）
> —— 这三条是本轮最值得作者/下一窗动手改的。
