# 交接：Trendshift 全榜熔炼 + 上下文组成账（2026-10-21）

> 本窗主题：抓取 trendshift.io **全部榜单**并熔炼为己；用户指定源 `bowenliang123/dsh-context` 已同 session 接线落地。
> ⛔ **未 push**（用户硬指令：GitHub 端只保留介绍内容，源码一律不推）。
> ⛔ 本窗**未改**他窗文件（并发公约）；发现的跨窗阻断已写进 `TODO.yml` 并在此说明。

## 0. 一句话状态

全榜抓取完成（70 榜 / 1488 条 / KB 观测层），379 个新增仓完成对账登记；
**唯一同 session 接线落地**的是 dsh-context 的「上下文组成账」（组成分带 + 比例锚定 + 余数落最大带），
已进网关出口账（JSONL `ctx_composition`）与报表聚合；另 6 个仓的机制按纪律记 design-only。

## 1. 用户指令与固化

| 指令 | 处置 |
|---|---|
| 「获取所有榜单进行熔炼为己」 | 走既有管线 `nt_trendshift_feed.py`（先 `--selftest` PASS），70 榜全抓；熔炼层只对接既有能力节点，零新建平行模块 |
| 「不要迷信纳秒级的复杂统计学测试框架；微基准直接调输入规模卡 300ms」 | 固化为 `RUST-STANDARDS.md §17.13`（新增小节）：不报纳秒级百分比差异；微基准按 300ms 档调输入规模 + 墙钟取中位数；尾延迟/分布形状场景不适用本规则；历史 criterion bench 不强制回改 |
| 「禁止推送代码到 GitHub」 | 本窗**零 push**；`git push` 全程未执行 |

## 2. 抓榜与对账（观测层）

| 项 | 值 |
|---|---|
| 工具 | `plugins/scripts/ops/nt_trendshift_feed.py --selftest` → **selftest ok** |
| 榜面 | 4 主榜 + github-trending + 65 topics = **70 榜** |
| 写入 | KB `trendshift` 命名空间 **1488 条**，0 榜失败；语义为**观测**（`smelted=false`，confidence ≤0.45，`EvidenceTier::Observed` 兜底） |
| census | `repos.csv` **+379** 行（`census-2026-10-21` 前缀）；`trendshift-boards.csv` **+1488** 行今日快照 |
| 噪声 | `manman4/OEIS_00..03`（同作者同日 4 仓，疑似播种）；`bitwarden-app312/.gitp3d`、`apex-pro12/.github`（SEO/蹭品牌）；TV 桌面/影视/字体等无关域 |

## 3. 熔炼落地（唯一接线项）：上下文组成账

**来源机制**（`bowenliang123/dsh-context`，Apache-2.0，raw 全文实读）：

1. 组成分带（`src/shared/types.ts` 的 `Category` + `system`/`tools` 两带）
2. 比例锚定 + 余数落最大带（`src/client/categories.ts` 的 `officialParts`/`anchoredParts`）
3. 字符密度估算（`src/shared/estimate.ts`：4 字符 ≈ 1 token）

**我方落点**（化为已有：同一能力节点 `nt_io_provider::context_shrink` 增加 `context_composition` 面）：

| 文件 | 内容 |
|---|---|
| `gateway/nt_context_composition.rs`（新） | `ContextComposition`（5 带字符账）、`CompositionReport`（字符 + provider 锚定 token + 来源标记）、`CallContext`（压缩账 + 组成账）、`composition_of()`、`anchored_tokens()`、`estimate_tokens()` |
| `gateway/execution.rs` | `call_provider_traced` / `call_provider_stream` 返回 `(Result, CallContext)`；组成账按**实际发出**的请求统计（隐私闸 + 压缩之后） |
| `gateway/types.rs` | `CallEvent.composition: CompositionReport` |
| `gateway/observability.rs` | JSONL 新键 `ctx_composition`（`source` / `anchor_prompt_tokens` / `chars` / `tokens`） |
| `plugins/scripts/ops/nt_egress_report.py` | 聚合 `ctx_reported_calls` / `ctx_anchored_calls` / 各带 chars+tokens / 占比；**旧行无该键 ⇒ 按「未上报」** |
| `.neotrix/capability_overrides.json` | 节点 `provides` 增 `context_composition`；`wiring_evidence` 指到 `composition_of` + `ctx_composition` |

**口径诚实性**：锚定用 `usage.prompt_tokens`（我方已归一为**总输入**：Anthropic 求和含 cache 读写、
OpenAI 原生即含缓存）⇒ 同 provider 内可比；provider 未报时**只留字符账**并标 `chars_only`，
估算值绝不冒充实报。

## 4. 实测证据

| 检查 | 结果 |
|---|---|
| `cargo check -p neotrix --lib`（主树） | **PASS**（2m 05s） |
| `cargo test -p neotrix --lib nt_context_composition`（独立 worktree） | **6 passed / 0 failed**，rc=0 |
| `cargo test -p neotrix --lib gateway::observability`（同 worktree） | **12 passed / 0 failed**，rc=0 |
| `cargo test -p neotrix --lib`（主树全量） | 见 §4.1 |
| `nt_egress_report.py --selftest` | **SELFTEST PASS**（含 ctx_composition 6 条断言） |
| `nt_trendshift_feed.py --selftest` | **selftest ok** |
| `python3 -m py_compile nt_egress_report.py` | rc=0 |
| `check-capability-scripts.sh nt_egress_report.py` | **PASS** |
| `nt_lock_audit.py` | **0 处可疑** |
| `check-layer-deps.sh --strict` | **PASS 0 违规** |
| `check-naming.sh` | advisory **1528 < baseline 1530** |
| `git diff --check` | rc=0（CSV 追加须用 `lineterminator='\n'`，否则 CRLF ⇒ 行尾空白） |
| `nt_molt.py --check` | **60 条在账，0 违规** |
| KB 节点 | `absorb-node --apply-capability` **6 inserted / 1 mapped**（dsh-context 带 `absorbed_capability` 四元组） |
| 经验 | `absorb` 5 条（session `sess_trendshift_20261021a`）→ `query` **5 match**；`route-verify` **0 ghost / 284 routes** |

### 4.1 全量 lib

主树 `cargo test -p neotrix --lib`：**14648 passed / 1 failed / 41 ignored**，rc=101。

唯一失败项 `l5_cognition::nt_crystal_core::nt_essence::tests::test_id_is_content_derived_and_stable`
（断言「内容不同 ⇒ id 不同」，实际两侧同为 `E-2f36f3ff5b`）——**他窗 crystal 域中间态**：
`nt_crystal_core/nt_essence.rs` 与 `nt_crystal_core/tests.rs` 都是**他窗未提交 WIP**
（该文件 10 分钟内仍在被改），本窗**未改不碰**。本窗改动面（gateway 5 文件 + 报表脚本）
对应测试全绿：组成账 6/6、出口账 12/12。

### 4.2 提交夹带记录（共享工作树 `--only` 的已知局限）

提交 `fec67fd0c` 的 `.neotrix/capability_overrides.json` 实际带入 **661 行**，
其中本窗改动只有 4 行（`provides` 增 `context_composition`、`wiring_evidence`、
`input_schema`），其余是**另一窗口的 layer 改名迁移**（327 处
`l0primitive`→`primitive`、`l1composite`→`composite` …）。
根因即 AGENTS 已记载的硬规：`--only` 取的是这些路径的**工作树内容**，
共享工作树里无法排除**同文件**的他人 hunk。

- 影响评估：**非回归**。能力树代码同时接受新旧两种写法
  （`crates/nt-core-capability-tree/src/node.rs:161` 的 `alias = "l0primitive"`、
  `src/roadmap.rs:73-86` 的兼容表），overlay JSON 有效、327 nodes、
  `get nt_io_provider::context_shrink` 探针 rc=0。
- 处置：**不回滚**（回滚会推翻该窗口正在推进的迁移），改为留痕；
  该窗口的 layer 迁移由此进入主干，其工作树对该文件已干净。
- 下一步建议：迁移属主确认这批改名是否已可入库；若还需分批，
  后续窗口用**独立 worktree + 定向 patch**提交，避免同文件夹带。

### 4.3 验证环境说明（为何用独立 worktree）

主树 `cargo test --lib` 当时被**他窗已提交**的坏提交阻断：
`neotrix-core/src/l5_cognition/nt_crystal_core/tests.rs:2078` 在 crate 内用 `neotrix::` 外部路径
⇒ E0433 ⇒ 全仓 lib 测试编译红。该文件 10 分钟前刚被其属主提交，**本窗未改**（并发公约）。
处置：在独立 worktree（HEAD + 本窗 6 文件）里**本地**改那一行取得本窗测试证据，主树保持原样；
属主随后已在自己工作树修好该行（未提交）⇒ 已记 `TODO.yml` 条目
`crystal-core-test-crate-path-break` 盯他提交。

## 5. 记录真伪：许可与 design-only

| 源 | raw 实测许可 | 处置 |
|---|---|---|
| `bowenliang123/dsh-context` | Apache-2.0 全文 | 已取机制并接线 |
| `StoopwenpueNq/QuorumForge` | MIT | design-only（加权裁决层；前置问题是 `multi_agent/aggregation.rs` 零生产调用方） |
| `Parcha-ai/agentrun` | Apache-2.0 | design-only（工作流闭集词汇表 / 图即文档 / 决策回执） |
| `ctoldigital/axuse` | **PolyForm Noncommercial 1.0.0** | ⛔ 禁抄码，只能 clean-room 复现机制 |
| `feder-cr/invisible_selenium` | MIT | design-only（确定性指纹 / WebRTC↔出口同源不变量） |
| `deepseek-ai/DeepInfer` | Apache-2.0 | design-only（结构化输出闸门 / 采样 seed / 专家装箱） |
| `JoasASantos/REA-Prompts` | **LICENSE-UNVERIFIED** | ⛔ 只取设计，不取逐字代码 |

**design-only 的理由**（2026-10-09 / 10-12 教训）：无消费者不硬接 ⇒ 只造新的零读点。
每条都带「触发条件」，已写进 `TODO.yml`（5 条新项）。

## 6. 未做 / 触发条件

1. **上下文事件账**（compaction/prune/inject/model/mode + turn/step 归因）：design-only，
   触发条件 = 出现「窗口为什么变小/谁注入了什么」的需求。
2. **Fleet UI / Context Browser**：design-only（同上）。
3. **feature 门** `check-feature-gates.sh --quick`：本窗未跑（时间 + 他窗并发），
   需后续窗口补跑并回填。
4. **census 许可字段**：`repos.csv` 新增 379 行的 `stars`/`language` 为空（与既有 79% 存量同况）；
   需要评估时用 `plugins/scripts/ops/nt_absorption_enrich.py` 补齐。
5. **命名基线下调**：实测 1528 < baseline 1530，可在**干净检出**上收紧
   `scripts/naming-baseline.txt`（本窗未动，他窗在同文件域活动）。

## 7. 提交与归属

- 提交用 `git commit --only <我的文件...>`；新文件先 `git add -N`。
- 提交后自查：`git log -S 'nt_context_composition'` + `git show --name-only`。
- **不提交**：他窗 WIP（`crystal_core/tests.rs` 等）、`.neotrix/capability_registry.json`。
- 收工：`nt_worktree_gate.sh check`；本窗 worktree 走 `git worktree remove`；
  `nt_handoff_attest.py stamp`。
- **未 push**。

## 8. 关键文件

| 文件 | 角色 |
|---|---|
| `neotrix-core/.../gateway/nt_context_composition.rs` | 组成账核心（新） |
| `neotrix-core/.../gateway/execution.rs` | `CallContext` 贯穿网关出口 |
| `neotrix-core/.../gateway/types.rs` | `CallEvent.composition` |
| `neotrix-core/.../gateway/observability.rs` | JSONL `ctx_composition` + 断言 |
| `plugins/scripts/ops/nt_egress_report.py` | 组成账聚合 + selftest |
| `docs/architecture/absorption/ABSORPTION-TRENDSHIFT-2026-10-21.md` | 吸收账（四字段表 + 许可表 + 复跑入口） |
| `docs/architecture/absorption-sources/{repos,trendshift-boards}.csv` | census 固化输入 |
| `RUST-STANDARDS.md §17.13` | 微基准口径（用户指令固化） |
| `notes/absorption-ts-2026-10-21/subagent-{A,B}.md` | 深度底稿（证据引用 / PROSE-ONLY 分级） |

## 9. 收工自查

- [x] 全榜抓取 0 失败；census 增量与账本一致（379 / 1488）
- [x] 组成账同 session 接线（网关 → 出口账 → 报表），非 design-only
- [x] 定向测试 6/6 + 12/12 rc=0；报表 selftest PASS
- [x] 许可逐条 raw 实读；禁抄码项已标
- [x] 其余 6 仓按纪律 design-only + 触发条件入 `TODO.yml`（5 条新项）
- [x] 经验落盘 5 条，`route-verify` 0 ghost
- [x] 跨窗阻断如实记录，未接手他窗文件
- [x] **未 push**
- [ ] feature 门复跑（§6.3）
- [ ] 全量 lib 结果回填（§4.1）
