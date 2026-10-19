# xerj 深熔炼 — 2026-10-19

> **输入**：`https://github.com/xerj-org/xerj`（用户提交）。**方法**：URL-only 熔炼（NTS-B10）——
> 零克隆、raw 取证（许可主路径 `raw.githubusercontent.com`）、化为已有优先。
> **证据快照**：`/tmp/xerj/`（README 27KB + LICENSE + API meta，2026-10-19 抓取）。
> **本仓 file:line 全部于 2026-10-19 本会话逐条实核**（写作前复核）。
> 同日另两源：`trim-1` → `ABSORPTION-TRIM1-2026-10-19.md`；mubeng/cinematic-shot/orca →
> `ABSORPTION-USER-BATCH-3-2026-10-19.md`。

---

## §1 源身份与许可

| 项 | 值（2026-10-19 抓取） |
|---|---|
| 仓 | `xerj-org/xerj` |
| 语言 / 许可 | Rust / **Apache-2.0**（raw `LICENSE` 直读 + API spdx 双证） |
| 星 / 创建 / 最近推送 | ★8460 / 2026-06-30 / 2026-10-19 |
| 认知定位 | **ES 线协议兼容的搜索引擎单二进制**（全文+向量+混合+记忆+图）+ 13 个 MCP 工具 + field-report 会员制 |
| 登记 | `repos.csv` L655 已在册（2026-10-18，tags `absorb-2026-10-18#Apache-2.0 #weekly#16`）；`LICENSES.md` L326 已在册；boards.csv 有 3 条榜记录（daily/weekly） |

---

## §2 机制清单（PROSE-ONLY≠CODE：证据级逐条标注）

**A. 引擎 / 兼容面（README 自述，PROSE-ONLY）**
- ES-YAML conformance **1366/1369**（徽标 L22；L394「每提交跑，剩余差距列在测试目录里而非隐藏」）。
- 同头对头 benchmark vs Elasticsearch 8.13.4：**55 胜 / 26 平 / 4 负**（1.72x ingest、1.61x 更小磁盘占用）。
- ES 兼容面：indices/documents/bulk/search/aggregations/mappings/kNN/scroll/reindex/`_cat`；Kibana 与官方客户端可直连。

**B. 三处诚实边界声明（引原文，PROSE-ONLY）**
- **scroll 上限拒绝而非静默截断**（L389-392）：「scroll is a bounded up-front snapshot, not a segment-walking cursor, so a query whose exact total exceeds the snapshot window is **refused with a `400` rather than silently truncated**. Use `search_after` for result sets of any size」。
- **信任边界**（L59-63）：「`--insecure` … is a trust boundary, not a formality … a fresh node binds `127.0.0.1` only, and **a cleartext bind on any other interface refuses to start** unless you explicitly allow it」。
- **counting 纪律**（L54）：`xerj gain`「what it did for you — **counted, not estimated**」。

**C. autoindex / 代码面（README 自述）**
- `xerj autoindex <folder>`：零配置，把 code、docs、logs、PDF、SQLite、CSV 编成 typed indices（L108-112）。
- tree-sitter AST：源码「arrives with its symbols and line numbers」（L124/237）；单线程 in-process 提取 **~1,500 files/s（13 MB/s）**（L415-417）。
- 参考编码实测表（L86-106）：memory-only 260,916 tok / $11.18 / 11/16 解；grep 26,477 / $3.27 / 16/16；XERJ 9,982 / $1.58 / 16/16 ⇒ **2.7x fewer than grep、26x vs memory、单任务最高 278x；用户报 ~5x**。诚实边界：「value is gated by memorisation … neutral to harmful on popular public libraries」。

**D. 记忆 / 图 / 工具面（README 明细）**
- `/_memory/{namespace}`：durable agent memory，按 text / meaning / vector 召回（L142/338；默认 embedder 是 **lexical feature-hashing 非神经**，除非 `--embed-mode neural`，L335）。
- `/_graph` second-brain：**links 带证据、8 个 detectors、两跳上限**、ego/overview/link/unlink（L339/463）。
- MCP **13 工具**（L330-344）：11 个 thin proxies + 2 个非平凡（`xerj_map` 按字节上限裁剪否则 verbatim；`xerj_code_search` = reference-coding 管线）。`xerj_plan` 是**确定性规则** DSL 过滤器（非 LLM）。
- **发布面防漂移**（L346-351）：「machine-readable tool schemas … **generated from a live `tools/list`, never hand-written, and gated in CI**（上游仓 `mcp-schema-check.sh`）plus a unit test, so the published list **cannot drift** from the served one」。

**E. 生态纪律（设计面）**
- field report 会员制：一次短报告 = 会员卡；「**A negative verdict is a good report**」；CLA-exempt（L68-84）。

---

## §3 四字段熔炼矩阵（Source pattern | 我方映射节点 (file:line) | 判定 | 消费者/证据）

| # | Source pattern | 我方映射节点（2026-10-19 实核） | 判定 | 证据 / 说明 |
|---|---|---|---|---|
| 1 | ES 线协议单二进制（客户端直连） | `neotrix-core/src/bin/nt_crystal_serve.rs`（OpenAI 兼容面，单进程多协议宿主） | **对照** | 不同生态兼容面；同型「兼容层」策略 |
| 2 | tree-sitter AST 符号索引 | `l2_perception/nt_core_code_search.rs:495` `extract_symbols` = **正则逐行**（非 AST）；仓根与 neotrix-core 两处 `Cargo.toml` 均**无 tree-sitter 依赖**（2026-10-19 检索） | **对照 + 路线图**（AST 索引升级候选；未排期、未取码） | 代码搜索面 |
| 3 | 混合检索 RRF 融合 | `nt_core_code_search.rs:62` `search_hybrid` + `:151` `pub use neotrix_types::core::nt_core_bank::RRF_K`（跨层单一事实源，注释引 Cormack 2009 标准值 60.0） | **强化**（同构已存在，且我方 RRF_K 有类型层单一源） | 重构/搜索 |
| 4 | /_memory 命名空间持久记忆（三路召回） | 体验 KB（`experience absorb/query/route` + nodes/FTS/vect）；默认 lexical feature-hashing 与我方内嵌非神经路线同型 | **强化**（同层能力在册，机制互证） | RSI/记忆面 |
| 5 | /_graph：证据边 + 8 detectors + 两跳上限 + link/unlink | `l0_substrate/nt_core_kb_primitives.rs:235-255` edges 表（`description` L241 / `valid_start_time` L245 / `transaction_time` L247 + 三类索引）；**无 detector 面 / link-assert CLI**（检索级结论，非穷举） | **对照**（边表地基在、断言/检测器面缺） | 路线图轻记 |
| 6 | 工具 schema 自 live `tools/list` 生成 + CI 漂移门 | `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol/protocol.rs:113` `handle_tools_list`（协议面在）；仓内 **未见** mcp-schema 类脚本（find 零命中，2026-10-19） | **路线图**（发布面漂移门模式，MCP 工具发布若做再借鉴） | MCP 面 |
| 7 | fresh node 仅绑 127.0.0.1；非本地明文 bind 拒绝启动 | `nt_crystal_serve.rs:2197` `SocketAddr::from(([127, 0, 0, 1], port))` 硬编码（**更硬：无 --insecure 开关**） | **强化** | 安全面 |
| 8 | scroll 拒绝静默截断（400） | 纪律层同构：`RUST-STANDARDS.md §17.11`「截断的 grep 只能支持『存在』，不能支持『不存在』」（R-GRAN）+ AGENTS.md 证据粒度章 | **强化**（同精神：可判全程性才下结论） | 取证纪律 |
| 9 | counted, not estimated（`xerj gain`） | `l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:152` 注释：不能依赖保守 char 估算做 token 记账 | **强化**（两方独立同判） | token 记账 |
| 10 | autoindex 增量索引（避免重解析） | `plugins/scripts/ops/nt_mapgen.py:345-346,384-387`：`(mtime_ns, size)` 指纹，注释文档化取舍「只一次 stat，不读文件」；xerj 精确增量机制 README **未落地**（不臆测） | **对照**（不同取舍：我方宁快勿准已文档化） | 索引面 |
| 11 | agent 可读文档（model-readable） | 仓根无 `llms.txt`（find 零命中，2026-10-19；与同日 nsh 源同缺） | **路线图**（两独立源同指 ⇒ 值得排期） | 仓库可读性 |
| 12 | field report 成员制（负评也是好报告） | 治理面：收工义务 / 记录真伪纪律（NT-GOVERNANCE 域；「推翻归因须在原处书面纠正」同类） | **对照**（设计参考） | — |

**判定统计：强化 ×5 · 对照 ×4 · 路线图 ×3**（AST 索引 / MCP 发布面漂移门 / llms.txt）。
**零取码、零接线改动**（本轮）；无 `Cargo.toml`/源码变更。

---

## §4 边界声明（记录真伪）

1. **证据级**：§2 全部 = README 级（PROSE-ONLY），含 1366/1369、55W/26T/4L、~1500 files/s、
   2.7x/26x/278x/~5x 与 field-report 机制——**未复现、未下载其 benchmark 数据**。
   CODE 级证据仅：raw LICENSE 直读、API 元数据、tree 顶层列表（2026-10-19）。
2. **数字更正（R-GRAN 取证粒度）**：早前会话备忘中的「40x fewer tokens than grep」在本 README
   **无对应表述**；README 实测表述为 2.7x（vs grep）/ 26x（vs memory）/ 单任务 278x / 用户报 ~5x。
   以 README 为准，此处书面更正（不删旧判）。
3. **命中率声明均为自报**：conformance/benchmark/吞吐数字无第三方复核；引用须带「自报」。
4. **两跳上限 / 8 detectors** 等 /_graph 细节为 README 文字描述，未读实现（未克隆）。
5. **采样边界**：只读英文主 README；`SECURITY_MODEL.md`（上游仓 docs 目录）等链接目标未拉取（本轮范围外）。

## §5 落账

- **repos.csv**：L655 已在册（2026-10-18）；本次无改动。
- **LICENSES.md**：L326 已在册；本次无改动。
- **KB**：1 条 `repository` 节点经 `neotrix-experience absorb-node` 写入（收据见交接记录）。
- **本文档**：`docs/architecture/absorption/ABSORPTION-XERJ-2026-10-19.md`。

---

## §6 后续进展（2026-10-19 21:25 复核 · 状态更新，非原判更正）

> 本档写于 10:37（`222880afd`）；下列进展均在其后 ⇒ **原判在写档时点成立，保留**；本节只登记状态变化。

| # | 原判 | 进展（证据） | 现状态 |
|---|---|---|---|
| 6 | MCP 发布面漂移门 = 路线图 | ① `ba052fb84`（11:16）交付 `plugins/scripts/ops/nt_mcp_schema_gate.py`（`--dump/--check/--selftest`；头注明写「机制就绪·未接线」——当时确无 live 发布面）；② `ada36d5de`（14:32）**真 stdio MCP 宿主 + opencode 生产接线**（`neotrix mcp-server`）；③ `be46cb076`（21:00）工具面 2→5 ⇒「无 live 发布面」阻塞**已解除**；④ 本会话端到端实测：`--selftest` 活绿死红四类全过；`--dump/--check` 对真宿主 rc=0（快照 5 工具：consciousness_status/tick + web_act/fetch/search） | ✅ **已完成**（`60b1c031c`，2026-10-19 22:39）：快照 `config/mcp-tools-snapshot.json` 入仓（只经 `--dump` 从 live 生成）+ 门壳 `check-mcp-schema.sh`（`--check/--dump/--selftest`）+ 元门 `gate-registry.tsv` 登记（injectable · Q1b 探针）+ CI test job 双步（T2 后真判、3 OS）+ bin 单测 + e2e 快照比对；实测 `--check` rc=0 · 变异红证 rc=1 · bin 10 passed · e2e 2 passed。归属注：ci.yml 两步骤随他窗 `24cfaf382` 入库 |
| 11 | 仓根无 `llms.txt` = 路线图 | `464da8c69`（11:11）T7 立根 `llms.txt`（＋check-layout/DOCMAP 双侧同步） | ✅ **已完成** |

**复核后 xerj 侧真余项 = 1**：AST 符号索引（`nt_core_code_search.rs` `extract_symbols`）——2026-10-19 夜进展：`cdc3ad895`（13:38）已升正则（限定符组合/泛型 impl/macro_rules/def + 嵌套块注释 + 名字净化）；剩余精度缺口（字符串/行注释内 `/*` 致盲 ≈80% 漏报、CJK 首字符类、单行 impl、Regex 每文件重编译）修复在 `p2a-symregex` 分支在途（未合入）；tree-sitter 路线已裁 **no-go**（侦察实测：正则召回 0.969，漏报主因=剥离器自伤，零依赖可修）。
