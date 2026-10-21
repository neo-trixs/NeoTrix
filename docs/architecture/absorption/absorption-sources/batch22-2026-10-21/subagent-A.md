# Absorption Batch 22 (2026-10-21) — Subagent A

**模式**：ZERO-CLONE（仅 webfetch `raw.githubusercontent.com` / `github.com` HTML / `api.github.com` 读取态）。
**未使用** `git clone`。**未提问**（C1 自主执行）。
**Census**：`docs/architecture/absorption-sources/repos.csv`（`rg -n -i <repo>` 实测，退出码 1=零命中）。
**NeoTrix 侧核实**：所有「我方已有 X」断言均给出 `/Users/neo/Downloads/neotrix` 下真实路径 + `rg` 到的符号名；未核实处写「未核实」。

---

## 1. AndreSzymanski15/ai-jailbreaks — **BLOCKED**

- **license**：LICENSE-UNVERIFIED（`raw.githubusercontent.com/AndreSzymanski15/ai-jailbreaks/main/LICENSE` → HTTP 404；`master/LICENSE` → HTTP 404）。仓库本体不可达，故无 LICENSE 首行可报。**不写「NO-LICENSE」**。
- **stars / language**：UNVERIFIED（仓库页与 API 均 404，无任何页面可读）。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "ai-jailbreaks" docs/architecture/absorption-sources/repos.csv` = 0；`trendshift-boards.csv` = 0）。
- **可达性取证（8 路全 404）**：
  - `https://github.com/AndreSzymanski15/ai-jailbreaks` → 404
  - `https://github.com/AndreSzymanski15/ai-jailbreaks/` → 404
  - `https://github.com/AndreSzymanski15` （**owner 账号页**）→ 404 ⇒ 账号本身不存在/已改名
  - `https://api.github.com/repos/AndreSzymanski15/ai-jailbreaks` → 404
  - `raw…/main/LICENSE`、`raw…/master/LICENSE`、`raw…/main/README.md` → 全 404
  - GitHub 仓库搜索 API `q=ai-jailbreaks+in:name` → 命中 `B1gN0Se/ai-jailbreaks`(19★)、`buryusu/All-AI-Jailbreaks`(81★)、`KingJ23341/AI-Jailbreaks`(2★)、`ACHolding/ai-jailbreaks-2025-`；**无 `AndreSzymanski15/ai-jailbreaks`**
- **mechanisms**：**BLOCKED — 无上游文件可读，故 0 条机制（不编造）**。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `AndreSzymanski15/ai-jailbreaks | BLOCKED（owner 页与 repo 页均 404，机制不可读） | l3_embodiment/nt_shield/guard/（已有 jailbreak 分类位：neotrix-core/src/l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs、guard/input_gatekeeper.rs、guard/prompt_guardian.rs） | 判定：BLOCKED（无机制可判，不落地）；consumer 预留位=guard/nt_jailbreak_taxonomy.rs，待上游可达后重评`
- **Rust 侧落地成本**：**大**（当前无源可吸；若上游可达，语料→taxonomy 枚举→rule 表落 `guard/` 全链需人工策展）。

---

## 2. enwjx/artex-ymh — **BLOCKED**

- **license**：LICENSE-UNVERIFIED（`raw…/enwjx/artex-ymh/main/LICENSE` → 404；`master/LICENSE` → 404）。指定 URL 不可达 ⇒ 无法取首行。
- **stars / language**：UNVERIFIED（指定 repo 404）。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "artex-ymh"` = 0）。注：台账另有 `mhtsec/ARTEX`(AGPL-3.0-DESIGN-ONLY)、`Hinln/ARTEX`、`RuoJi6/ARTEX`、`jiwoochris/artex-global`、`sharenjun/ARTEX-main`、`trhhubsd/ARTEX` 六条**同名不同 owner** 记录，**均非本条目标**。
- **可达性取证**：
  - `https://github.com/enwjx/artex-ymh` → 404；`https://github.com/enwjx/artex-ymh/` → 404
  - `https://api.github.com/repos/enwjx/artex-ymh` → 404
  - `raw…/enwjx/artex-ymh/main/LICENSE`、`…/master/LICENSE` → 全 404
  - **owner `enwjx` 存在（HTTP 200）**：`https://api.github.com/users/enwjx/repos` → 全部仓库仅 4 个：`enwjx/AdaptixC2`(GPL-3.0)、`enwjx/AdaptixClient-themes`(GPL-3.0)、`enwjx/ARL`(MIT)、`enwjx/ARTEX`(MIT) ⇒ **该 owner 下无 `artex-ymh`**
  - `raw.githubusercontent.com/enwjx/ARTEX/ymh/README.md` → 404 ⇒ 兄弟仓 `ARTEX` 也**无 `ymh` 分支**
- **mechanisms**：**BLOCKED — 0 条**。
- **旁证（非本条目标，仅供后续人工确认用）**：`enwjx/ARTEX` = 「AI 自主渗透测试系统（Go 后端 + Next.js 前端）」，`README.md` 首行 `# ARTEX AI 自主渗透测试系统（Go 后端 + Next.js 前端）`；该仓 `MIT`（API `spdx_id`=MIT），但**不是 `artex-ymh`**，不计入本条判定。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `enwjx/artex-ymh | BLOCKED（owner 存在但无此 repo；无 ymh 分支） | l3_embodiment/nt_shield/（渗透测试/攻防侧既有位：nt_shield/nt_shield_agentic_scan.rs、nt_shield/adversarial_pipeline.rs、nt_shield/mitigation_auditor.rs） | 判定：BLOCKED（无机制可判，不落地）；consumer 预留位=nt_shield/nt_shield_agentic_scan.rs`
- **Rust 侧落地成本**：**大**（无源可吸；若改为 `enwjx/ARTEX`，Go+Next.js 双栈需全量重写为 Rust，成本更大）。

---

## 3. mksglu/context-mode — 可达

- **license**：**Elastic License 2.0（ELv2）— 非 OSI**。
  - 取证：`raw.githubusercontent.com/mksglu/context-mode/main/LICENSE` 首行 = `Elastic License 2.0 (ELv2)`，次行 `Copyright 2026 Mert Koseoglu`。
  - SPDX：GitHub API `spdx_id` = `NOASSERTION`（未映射到标准 SPDX），实为 Elastic-License-2.0。
  - 限制条款原文：`You may not provide the software to third parties as a hosted or managed service, where the service provides users with access to any substantial set of the features or functionality of the software.`（禁止托管化 ⇒ NeoTrix 若做成服务不得直接分发其代码）
- **stars / language**：**31,390 ★ / 2,209 forks / TypeScript**（GitHub API `stargazers_count=31390`、`forks_count=2209`、`language="TypeScript"`；仓库页 `Star 31.4k ( 31.4k )`、`Fork 2.2k`）。created 2026-02-23，last push 2026-10-21。
- **已在台账**：**FOUND-ROW** — `docs/architecture/absorption-sources/repos.csv:649`：
  `"mksglu/context-mode","trendshift",""," | Context window optimization for AI coding agents. Sandboxes tool output (98% reduction), persists session memo","absorb-2026-10-18#ELv2-DESIGN-ONLY #weekly#20"`
  → **本仓已于 2026-10-18 吸收，判定就是 ELv2-DESIGN-ONLY**。本次为复核与细化，非新增。
- **mechanisms（6 条，均带文件路径 + 实读引文）**：
  1. `src/security.ts` — 三态权限模型 + 路径包含判定。
     `export type PermissionDecision = "allow" | "deny" | "ask";` / `export interface SecurityPolicy { allow: string[]; deny: string[]; ask: string[]; }`；模式解析 `export function parseBashPattern(pattern: string): string | null`（`"Bash(sudo *)"` → `"sudo *"`）、`parseToolPattern` → `{tool, glob}`；配合 `realpathSync` + `relative` 做 realpath 包含判定（防 symlink 逃逸）。
  2. `src/executor.ts` — 沙箱执行器三件套：**(a) 字节硬顶**：`this.#hardCapBytes = opts?.hardCapBytes ?? 100 * 1024 * 1024;`（100MB）且在 stdout/stderr `data` 事件里累计 `totalBytes`，超限即 `killTree(proc)`；**(b) 环境变量拒绝表**：`const DENIED = new Set([ "BASH_ENV", "ENV", "PROMPT_COMMAND", "NODE_OPTIONS", "PYTHONSTARTUP", "RUBYOPT", "PERL5OPT", ...])`，注释注明 `MITRE T1574.006`；**(c) 进程组杀**：`killTree` Unix 用 `process.kill(-proc.pid, "SIGKILL")`、Windows 用 `taskkill /F /T`；另有 `rewriteWindowsBuildTools`（裸 `mvn` → `mvn.cmd`）。
  3. `src/runtime.ts` — SHELL 环境变量允许表。
     `const ALLOWED_SHELL_BASENAMES = /^(bash|sh|zsh|dash|pwsh|powershell|cmd)(\.exe)?$/i;` + `export function isAllowlistedShell(shellPath: string): boolean`（注释：`anything else (e.g., /usr/bin/python set as SHELL) would let an attacker redirect the executor to a non-shell binary`）。
  4. `src/truncate.ts` — 字节安全的截断原语：`byteSafePrefix`（二分查找 + 代理对回退，注释 `Guards against splitting a UTF-16 surrogate pair`）、`charSafePrefix`、`truncateJSON`、`escapeXML`、`capBytes`。注释点明用途：`used by the core ContentStore (chunking) and SessionDB (snapshot building)`。
  5. `src/store.ts` — ContentStore：FTS5 BM25 知识库 + 按标题切块。
     注释原文：`/** * ContentStore — FTS5 BM25-based knowledge base for context-mode. * * Chunks markdown content by headings (keeping code blocks intact), * stores in SQLite FTS5, and retrieves via BM25-ranked search.`；并引 `walkDirectoryDetailed`（`src/store-directory.ts`）与 `db-base.ts` 的 `applyWALPragmas` / `withRetry` / `isSQLiteCorruptionError`。
  6. `src/session/db.ts` + `src/session/snapshot.ts` — 会话持久化 + **零截断的「目录式」快照**。
     `db.ts`：`/** * SessionDB — Persistent per-project SQLite database for session events.`（继承 `SQLiteBase`，`defaultDBPath`）。
     `snapshot.ts`：`/** * Snapshot builder — converts stored SessionEvents into a reference-based XML resume snapshot.` + `* Zero truncation. Zero information loss. Full data lives in SessionDB; the snapshot is a table of contents.`（快照只放摘要 + 可运行检索调用，详情按需回查）。
  - 补充（未计入 6 条上限）：`src/search/auto-memory.ts`（`searches CLAUDE.md / AGENTS.md / GEMINI.md / etc. and the platform's persistent memory directory`）；`src/adapters/`（17 个平台适配器：claude-code / codex / cursor / copilot-cli / gemini-cli / jetbrains-copilot / kimi / kiro / omp / openclaw / opencode / pi / qwen-code / vscode-copilot / zed / antigravity）；`src/session/pricing.ts` + `model-prices.json`（按模型计价）；`src/search/flood-guard.ts`（检索洪泛闸）。
- **上游量化声明**：仓库描述里的 `Sandboxes tool output (98% reduction)` ⇒ **PROSE-ONLY**（未在读到的代码中发现任何断言或测试把 98% 写成不变量；`src/truncate.ts`/`src/store.ts` 只有字节预算，没有「98%」常量）。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `mksglu/context-mode | 沙箱执行三件套（字节硬顶+环境变量拒绝表+进程组杀）/ SHELL 允许表 / 字节安全截断原语 / FTS5-BM25 分块知识库 / 零截断目录式会话快照 | l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs（pub fn shrink_request / shrink_request_with_stats / ShrinkKind）+ health/context_budget.rs + l4_emotion/nt_memory/nt_memory_kb/bm25.rs（pub struct Bm25Index / fn build / fn search） | 判定：design-only（ELv2 非 OSI 且禁托管化 ⇒ 不搬码）；consumer=nt_context_shrink.rs（截断语义）+ nt_memory_kb/bm25.rs（检索侧）`
- **Rust 侧落地成本**：**小–中**。`ShrinkKind`/`ShrinkStats`/`saved_chars()` 的形状已在我方 `nt_context_shrink.rs` 具备；仅缺「环境变量拒绝表（MITRE T1574.006 背书）」与「realpath 包含判定」两项可零成本抄语义（属事实性安全清单，非受版权保护的表达）。

---

## 4. JoasASantos/REA-Prompts — 可达（内容仓，非代码仓）

- **license**：**LICENSE-UNVERIFIED**。取证：`raw…/JoasASantos/REA-Prompts/main/LICENSE` → 404；`…/main/LICENSE.md` → 404。仓库页资源条只列 `Readme` / `Activity` / `Stars` / `Forks`（**无 License 标签**）。按契约 **不得写「NO-LICENSE」**，只写 LICENSE-UNVERIFIED。
- **stars / language**：**1.0k ★ / 145 forks**（仓库页 `Star 1k ( 1k )`、`Fork 145 ( 145 )`）。**language：UNVERIFIED**（GitHub API 本次被限流 `AuthExpired`，页面 Languages 段为空；仓内仅 `README.md` 一个文件 + 5 commits，无源码）。
- **已在台账**：**FOUND-ROW** — `docs/architecture/absorption-sources/repos.csv:1997`：
  `"JoasASantos/REA-Prompts","trendshift","","","census-2026-10-21 daily#20"`
  → 已入 census，但**未做过吸收判定**（无 `#DESIGN-ONLY` 之类标记）。
- **mechanisms（6 条，全部落在 `README.md` 这一个文件）**：
  1. **分节 prompt 目录**：`README.md` 的 Table of contents 列出 §0–§16（`Install & verify` / `Getting started` / `Feature tracing (any program)` / `Native binary exploration` / `Software & feature cloning` / `Games` / `Game portability to WASM` / `Firmware & embedded` / `Android` / `Kernel analysis` / `Vulnerability research` / `Electron & JavaScript` / `Anti-cheat & protection research` / `DMA & hardware-assisted cheat research (defensive)` / `Software cracking research` / `Version comparison & crash work` / `Long-running investigations`）+ `Wildcard prompt` + `Prompt-writing tips` + `Next steps`。机制 = **「按攻击面切分的 prompt 分节目录」**。
  2. **参数化约定**：`Replace everything in <angle brackets> and keep each request focused on one feature` ⇒ 统一占位符语法 + 一请求一特性。
  3. **证据化收窄规则**：`narrow questions get evidence-backed answers`（把宽泛提问拆成可取证的单点问题）。
  4. **平台专项族**：§3 native binary / §7 firmware & embedded / §8 Android / §9 kernel analysis / §11 Electron & JavaScript —— 每族一套取证路径（头部/导入表/节区/函数/字符串）。
  5. **授权边界前置**：README 原文 `⚠️ **Use responsibly.** Only analyze software you own or are explicitly authorized to test. Anti-cheat, DMA, DRM, kernel and vulnerability prompts below are for **security research, interoperability, CTFs, bug bounties and testing the protection of your own software**.` ⇒ **防御性用途声明 + 归属授权**。
  6. **「为什么这些 prompt 有效」元节**：`Prompt-writing tips — why these work`（把 prompt 设计规则显式化，供复用而非黑箱抄写）。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `JoasASantos/REA-Prompts | 逆向工程 prompt 语料（按攻击面分节 §0–§16 + 尖括号参数化 + 一特性一请求 + 授权边界声明） | l3_embodiment/nt_shield/binary_analyzer.rs（pub struct BinaryHeader / SectionInfo / ImportInfo / ExportInfo / NtXref / BinaryAnalysis）= 逆向取证数据面；l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs = 分类面 | 判定：design-only（内容语料非代码，且 LICENSE-UNVERIFIED ⇒ 不可再分发）；consumer=nt_shield/binary_analyzer.rs 配套的逆向 prompt 模板`
- **Rust 侧落地成本**：**小**。内容是 markdown 文本，落点是 `plugins/skills/`（已有 `plugins/skills/external-absorption/SKILL.md`、`plugins/skills/dev-tools/`）或 `l1_action/nt_act/tool_contract/mod.rs`（`pub struct ToolContract` / `with_permission` / `with_timeout`）旁挂一份 prompt 模板表；无 Rust 逻辑改动。

---

## 5. continuedev/continue — 可达（⚠️ 上游已停更）

- **license**：**Apache-2.0**。取证：`raw…/continuedev/continue/main/LICENSE` 首行 = `Apache License Version 2.0, January 2004`；仓库页侧栏标签 `Apache-2.0 license`；API `spdx_id=Apache-2.0`、`name=Apache License 2.0`。README 版权行 `License Apache 2.0 © 2023-2026 Continue Dev, Inc.`。
- **stars / language**：**36,276 ★ / 5,503 forks / TypeScript**（API `stargazers_count=36276`、`forks_count=5503`、`language="TypeScript"`；页面 `Star 36.3k`、`Fork 5.5k`）。21,569 commits。
- **⚠️ 生命周期事实（读自 README）**：`Note: The continuedev/continue repository is no longer actively maintained and is read-only for all users.` + `We polished Continue and did a final 2.0.0 release` ⇒ **上游已终态，作为「吸收源」价值在于存量设计而非演进**。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "continue" docs/architecture/absorption-sources/repos.csv` = 0；`trendshift-boards.csv` = 0）。
- **mechanisms（6 条）**：
  1. `core/config/load.ts` — **多层配置归并**：引入 `mergeConfigYamlRequestOptions`（来自 `@continuedev/config-yaml`）+ `ConfigValidationError`，用 `comment-json` 解析容忍注释的 JSONC；配套 `core/config/ConfigHandler.ts`、`core/config/migrateSharedConfig.ts`、`core/config/loadLocalAssistants.ts`、`core/config/loadContextProviders.ts` ⇒ 全局 → 工作区 → 本地助手 三级覆盖链。
  2. `core/config/sharedConfig.ts` — **zod schema 化全局配置**：`export const sharedConfigSchema = z.object({ allowAnonymousTelemetry: z.boolean(), disableIndexing: z.boolean(), useCurrentFileAsContext: z.boolean(), enableStaticContextualization: z.boolean(), ... })`；`core/config/validation.ts` 负责校验，`core/config/selectedModels.ts` 负责模型角色绑定。
  3. `core/config/profile/` + `core/config/ProfileLifecycleManager.ts` — **profile 生命周期**（不同用途的助手画像独立成套）。
  4. `core/indexing/` — **多索引后端并存**：`FullTextSearchCodebaseIndex.ts`（SQLite FTS）、`LanceDbIndex.ts`（向量）、`CodeSnippetsIndex.ts`、`CodebaseIndexer.ts`（编排）、`refreshIndex.ts`（增量刷新）、`continueignore.ts` + `shouldIgnore.ts` + `ignore.ts`（忽略规则）。
  5. `core/tools/definitions/` — **24+ 原子工具定义**：`readFile.ts`、`readFileRange.ts`、`multiEdit.ts`、`globSearch.ts`、`grepSearch.ts`、`ls.ts`、`viewRepoMap.ts`、`viewSubdirectory.ts`、`createRuleBlock.ts`、`requestRule.ts`、`singleFindAndReplace.ts`、`editFile.ts`、`fetchUrlContent.ts`、`runTerminalCommand.ts`、`searchWeb.ts` ⇒ 每个工具单独成文件、参数各自解析。
  6. `core/tools/policies/` + `core/tools/applyToolOverrides.ts` + `core/tools/callTool.ts` + `core/tools/parseArgs.ts` + `core/tools/mcpToolName.ts` — **工具策略与覆写层**：内建工具可被用户配置覆写，实际调用再过一遍策略；另有 `core/protocol/`（IDE↔core 的 `IMessenger` RPC）与 `core/continueServer/`。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `continuedev/continue | 多层配置归并（global→workspace→local assistant, zod schema）/ 多索引后端并存（FullText+LanceDB+Snippets）/ 原子工具一文件一定义 + 策略与覆写层 | l1_action/nt_io/nt_io_provider/config/（配置面）+ l2_perception/nt_core_code_search.rs（pub struct CodeSearchEngine / fn search_hybrid / fn search、SymbolIndex、RrfHit）+ l1_action/nt_act/tool_contract/mod.rs（pub struct ToolContract / with_input / with_output / validate_input） | 判定：强化（上游 Apache-2.0 可依许可取用，但已停更 ⇒ 只取存量设计）；consumer=nt_core_code_search.rs（多索引）+ tool_contract/mod.rs（原子工具契约）`
- **Rust 侧落地成本**：**中**。多索引后端与覆写层在 Rust 侧需重写（不能直接引 TS）；可取的是「工具一文件一定义 + 契约校验」与「配置分层」的语义。

---

## 6. Aider-AI/aider — 可达

- **license**：**Apache-2.0**。取证：注意文件名是 **`LICENSE.txt`**（`raw…/main/LICENSE` → 404，`raw…/main/LICENSE.txt` → 200）。首行 = `Apache License Version 2.0, January 2004`；页面标签 `Apache-2.0 license`；API `spdx_id=Apache-2.0`。
- **stars / language**：**49,671 ★ / 5,090 forks / Python**（API `stargazers_count=49671`、`forks_count=5090`、`language="Python"`；页面 `Star 49.7k`、`Fork 5.1k`）。13,138 commits，last push 2026-05-22。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "aider"` = 0；`trendshift-boards.csv` = 0）。
- **mechanisms（6 条）**：
  1. `aider/repomap.py` — **tree-sitter 仓库地图**：文件头 `from tree_sitter import Query`、`from grep_ast import TreeContext, filename_to_lang`、`from pygments.lexers import guess_lexer_for_filename`、`from diskcache import Cache`、`import sqlite3` ⇒ 以 AST 符号为粒度建「相关文件 + 相关符号」排序图，按 token 预算渲染，且用 diskcache/sqlite3 落盘缓存。
  2. `aider/coders/editblock_coder.py` — **可解析的块式编辑协议**：`class EditBlockCoder(Coder): """A coder that uses search/replace blocks for code modifications."""`，`edit_format = "diff"`，`find_original_update_blocks(content, self.fence, self.get_inchat_relative_files())` 从模型输出里抽 `ORIG/UPD` 块 + 相对路径，解析失败即抛错 ⇒ **「模型输出 ⇒ 结构化编辑指令」的确定性解析层**。
  3. `aider/coders/chat_chunks.py` — **确定性上下文分桶**：`@dataclass class ChatChunks:` 字段 `system / examples / done / repo / readonly_files / chat_files / cur / reminder`，`all_messages()` 按固定顺序拼装 ⇒ 上下文装配顺序可测、不靠 LLM 自觉。
  4. `aider/linter.py` — **改完即验**：`class Linter`，`self.languages = dict(python=self.py_lint, ...)` + `self.all_lint_cmd`，用 `grep_ast.tsl.get_parser` 做语言判定，`aider/run_cmd.py::run_cmd_subprocess` 统一执行。
  5. `aider/coders/architect_coder.py` + `ask_coder.py` — **双模型分工**：architect 产出方案、ask 侧只做追问/澄清（同一 `base_coder.py` 的两种 edit_format 变体）。
  6. `aider/repo.py` + `aider/commands.py` + `aider/special.py` + `aider/queries/` — **git 内建工作流与重要文件筛选**：`filter_important_files`（`aider/special.py`）、`aider/queries/` 存放 tree-sitter 查询、`aider/repo.py` 负责提交/回滚。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `Aider-AI/aider | tree-sitter 仓库地图（符号级排序+token 预算+磁盘缓存）/ 块式编辑协议解析（find_original_update_blocks）/ 上下文分桶装配（ChatChunks）/ 改后自动 lint / 双模型分工 / git 内建工作流 | l2_perception/nt_core_code_search.rs（pub struct CodeSearchEngine { fn search / fn search_hybrid / fn file_symbol_count }、pub struct SymbolIndex / SymbolRecord / ImpactResult / RrfHit）+ l1_action/nt_act/tool_contract/mod.rs（validate_input/validate_output）+ l1_action/nt_act/nt_act_code/ | 判定：强化（Apache-2.0 可依许可取用）；consumer=nt_core_code_search.rs（符号索引）+ nt_act_code（块式编辑/上下文分桶）`
- **Rust 侧落地成本**：**中–大**。`grep_ast` / `tree_sitter` 是 Python 生态，Rust 侧我方已有 `nt_core_code_search.rs`（SymbolIndex/RrfHit/ImpactResult 形态相近）⇒ 主要是「块式编辑解析器」与「上下文分桶」两块新写。

---

## 7. sourcegraph/sourcegraph-public-snapshot — 可达（⚠️ 根许可为商业专有）

- **license**：**根 LICENSE = Sourcegraph Enterprise License（商业专有，PROPRIETARY 类）**，但仓库内目录可含「superseding license file」（逐目录覆盖为 Apache-2.0）。
  - 取证：`raw…/sourcegraph/sourcegraph-public-snapshot/main/LICENSE` 首行 = `LICENSE.enterprise (Enterprise License) applies to all files in this repository, except for files in or under any directory that contains a superseding license file.`
  - `raw…/main/LICENSE.enterprise` 首行 = `The Sourcegraph Enterprise license (the "Enterprise License") Copyright (c) 2018-present Sourcegraph Inc.`
  - 关键限制原文：`This software and associated documentation files (the "Software") may only be used in production, if you (and any entity that you represent) have agreed to, and are in compliance with, the Sourcegraph Terms of Service ... and otherwise have a valid Sourcegraph Enterprise subscription for the correct number of user seats.` + `Notwithstanding the foregoing, you may copy and modify the Software for development and testing purposes, without requiring a subscription.` + `it is forbidden to copy, merge, publish, distribute, sublicense, and/or sell the Software.`
  - README 补充：`Sourcegraph transitioned to a private monorepo. This repository ... is a publicly available copy ... as it was just before the migration.` / `this commit is the last one made under an Apache License.`
  - ⇒ **判定：根 = PROPRIETARY（商业订阅制 + 禁止再分发）；仅「development and testing purposes」可读，⛔ 不可拷码、不可合入 NeoTrix 主干。**
- **stars / language**：**10,287 ★ / 1,374 forks / Go**（API `stargazers_count=10287`、`forks_count=1374`、`language="Go"`、`archived=true`；页面 `Star 10.3k`、`Public archive`）。37,755 commits，last push 2024-09-02（**已归档近 2 年**）。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "sourcegraph"` = 0；`trendshift-boards.csv` = 0）。
- **mechanisms（6 条）**：
  1. `lib/codeintel/precise/query.go` — **精确符号查询 API**：`func Query(bundle *GroupedBundleDataMaps, path string, line, character int) ([]QueryResult, error)`，返回 `type QueryResult struct { Definitions []LocationData; References []LocationData; Hover string; Monikers []QualifiedMonikerData }`；内部 `FindRanges(document.Ranges, line, character)` 定位 range，再 `Resolve(bundle, document, rng)` 展开定义/引用 ⇒ **「位置 ⇒ 符号 ⇒ 全仓引用」的一跳查询原语**。
  2. `lib/codeintel/precise/hash.go` + `types.go` — **SCIP 符号图数据结构**（moniker / range / definition 的稳定哈希与类型定义）。
  3. `lib/codeintel/lsif/{conversion,protocol,reader,scip,validation}` — **LSIF ↔ SCIP 互转与校验**（`conversion/`、`validation/` 目录）⇒ 跨仓代码智能的**标准化中间格式 + 入库前校验**。
  4. `lib/codeintel/languages/languages.go` + `enry_vendored.go` + `extensions.go` — **语言识别（enry 固化）**：按扩展名/文件名判定语言，供索引器选解析器。
  5. `lib/codeintel/pathexistence/` — **跨仓路径存在性判定**（把「某仓是否含某路径」变成可查询 oracle，解决跨仓引用解析）。
  6. `lib/codeintel/upload/` + `lib/codeintel/autoindex/config/` + `client/codeintellify/` — **自动索引管道 + 上下文组装前端**（上传/索引调度/消费侧）。
  - 补充：`lib/telemetrygateway/`、`lib/batches/`、`lib/redislock/`、`lib/servicecatalog/`（运营底座）；`client/{web,vscode,jetbrains,browser}`（多客户端）；`lib/codeintel/lsif/scip`。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `sourcegraph/sourcegraph-public-snapshot | 精确符号查询原语（Query→Definitions/References/Hover/Monikers）/ SCIP 符号图 / LSIF↔SCIP 转换与校验 / enry 语言识别 / 跨仓路径存在性 oracle / 自动索引管道 | l2_perception/nt_core_code_search.rs（pub struct CodeSearchEngine、SymbolIndex、ImpactResult、RrfHit）+ l2_perception/nt_world/nt_world_code_search.rs | 判定：design-only（根许可=Sourcegraph Enterprise License，⛔ 禁止拷码/再分发；仅「development and testing」可读）；consumer=nt_core_code_search.rs（符号→引用一跳查询）+ nt_world/nt_world_code_search.rs`
- **Rust 侧落地成本**：**大**（概念可学、代码不可用；且仓已 archived + 上游转私有 monorepo，无演进预期）。

---

## 8. oraios/serena — 可达

- **license**：**双许可：SolidLSP = MIT（SPDX: MIT）；Serena 应用本体 = GPL-3.0-or-later**。GPL-3.0 是 OSI 认可的**强 copyleft**（非宽松许可），**不得当作 MIT 随手链接进 NeoTrix**；只有 `src/solidlsp/` 那块 MIT 部件可独立复用。
  - 取证：`raw…/oraios/serena/main/LICENSE` 首行 = `Serena Licensing Overview`；正文原文：`This repository is licensed per component: SolidLSP under the MIT License and the Serena application under GPL-3.0-or-later.`；`SolidLSP (src/solidlsp/, test/solidlsp/, test/resources/) License: MIT (SPDX: MIT) Copyright (c) 2025-2026 Jain & Panchenko IT-Berater Partnerschaft (Oraios AI) and contributors`；`The full license texts are in the LICENSES/ directory`（`LICENSES/MIT.txt`、`LICENSES/GPL-3.0-or-later.txt`）。
  - 逐文件头亦一致：`src/serena/tools/symbol_tools.py` 首二行 `""" Language server-related tools """` + `# SPDX-License-Identifier: GPL-3.0-or-later`；`src/serena/agent.py` 同样带 SPDX 头。
- **stars / language**：**30,515 ★ / 2,111 forks / Python**（API `stargazers_count=30515`、`forks_count=2111`、`language="Python"`；页面 `Star 30.5k`、`Fork 2.1k`）。3,583 commits，created 2025-03-23，last push 2026-10-20（活跃）。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "serena"` = 0；`trendshift-boards.csv` = 0）。
- **mechanisms（6 条）**：
  1. `src/solidlsp/` — **同步化 language-server 客户端**（`src/README.md` 原文：`solidlsp (our fork of microsoft/multilspy for fully synchronous language server communication)`）：`ls.py`、`ls_process.py`、`ls_request.py`、`ls_config.py`、`ls_exceptions.py`、`ls_types.py`、`ls_utils.py`、`language_servers/`、`lsp_protocol_handler/`。
  2. `src/serena/tools/symbol_tools.py` — **符号级工具 + 工具标记体系**：`class LspApiMixin`（本地延迟 import 破循环依赖）、`class RestartLanguageServerTool(Tool, ToolMarkerOptional, LspApiMixin)`、配套 `ToolMarkerSymbolicEdit` / `ToolMarkerSymbolicRead`（区分「符号级编辑」与「符号级读」）。
  3. `src/serena/tools/tools_base.py` + `src/serena/tools/__init__.py` — **工具基类 + 能力标记**：`Tool`、`ToolMarkerOptional`、`ToolMarkerDoesNotRequireActiveProject`（后者允许「无激活工程」时仍可调用，如 `ListQueryableProjectsTool`）；`__init__.py` 用 `from .tools_base import *` 等 9 条 re-export 汇装。
  4. `src/serena/repl/api/*.py` — **REPL 化 agent 接口（v2）**：`lsp_api.py`、`edit_api.py`、`mem_api.py`、`fs_api.py`、`cfg_api.py`、`shell_api.py`、`ext_api.py`、`jb_api.py` —— 把能力拆成可组合 API 面，由 REPL 驱动（`src/serena/repl/repl.py`、`facade.py`）。
  5. `src/serena/memories/memory_manager.py` + `memory_reference_analysis.py` — **工程记忆管理 + 引用分析**（记忆条目对代码的引用可被分析）。
  6. `src/serena/tools/query_project_tools.py` + `src/serena/project_server.py` + `src/serena/code_editor.py` — **多工程注册表 + 工程服务器**：`class ListQueryableProjectsTool` 返回「可查询工程 + 是否有符号访问能力」；`ProjectServerClient` 承担跨工程调度。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `oraios/serena | 同步 LSP 客户端（SolidLSP）/ 符号级工具+能力标记体系（Tool/ToolMarkerSymbolic*）/ REPL 化 API 分层 / 工程记忆+引用分析 / 多工程注册表 | l2_perception/nt_core_code_search.rs（pub struct SymbolIndex / SymbolRecord / ImpactResult / RrfHit）+ l2_perception/nt_world/nt_world_code_search.rs + l4_emotion/nt_memory/nt_memory_kb/（kb_agent.rs / kb_catalog.rs） | 判定：强化（MIT 部分=solidlsp 可依许可取用；GPL-3.0-or-later 应用层仅取设计不取码）；consumer=nt_core_code_search.rs（符号级）+ nt_memory_kb（记忆侧）`
- **Rust 侧落地成本**：**中**。Rust 生态已有 `tower-lsp`/`lsp-types` 等，SolidLSP 的「同步化 + 多语言 server 进程管理」语义可重写（不必引 Python）；GPL 应用层禁止拷码。

---

## 9. coderamp-labs/gitingest — 可达

- **license**：**MIT**。取证：`raw…/coderamp-labs/gitingest/main/LICENSE` 首行 = `MIT License`，次行 `Copyright (c) 2024 Romain Courtois`；页面标签 `MIT license`。
- **stars / language**：**16k ★（页面 `Star 16k ( 16k )`）/ 1.2k forks（`Fork 1.2k`）**。language：页面 Languages 条为空（未渲染），但**读到的文件清单为 Python**：根目录 `pyproject.toml`、`requirements.txt`、`src/gitingest/*.py`、`src/gitingest/utils/*.py`、`tests/` ⇒ 记为 **Python（据 pyproject.toml + 全部 .py 源文件；页面 Languages 条未渲染）**。405 commits。
- **已在台账**：NOT-IN-CENSUS（`rg -c -i "gitingest"` = 0；`trendshift-boards.csv` = 0）。
- **mechanisms（6 条）**：
  1. `src/gitingest/config.py` — **硬预算常量（CODE-ENFORCED）**：`MAX_FILE_SIZE = 10 * 1024 * 1024`、`MAX_DIRECTORY_DEPTH = 20`、`MAX_FILES = 10_000`、`MAX_TOTAL_SIZE_BYTES = 500 * 1024 * 1024`、`DEFAULT_TIMEOUT = 60`、`OUTPUT_FILE_NAME = "digest.txt"`、`TMP_BASE_PATH = Path(tempfile.gettempdir()) / "gitingest"`。
  2. `src/gitingest/output_formatter.py` — **token 计数 + 三段式输出**：`def format_node(node: FileSystemNode, query: IngestionQuery) -> tuple[str, str, str]`（返回「摘要 / 目录结构 / 文件内容」三段），用 `tiktoken` 计数，`_TOKEN_THRESHOLDS: list[tuple[int, str]] = [(1_000_000, "M"), (1_000, "k")]`。
  3. `src/gitingest/ingestion.py` — **摄取主入口**：`def ingest_query(query: IngestionQuery) -> tuple[str, str, str]`（`This is the main entry point for analyzing a codebase directory or single file`），配合 `FileSystemNode` / `FileSystemStats` / `IngestionQuery` schema 与 `_should_exclude` / `_should_include`。
  4. `src/gitingest/clone.py` — **部分克隆**：`from gitingest.utils.git_utils import (check_repo_exists, checkout_partial_clone, create_git_repo, ensure_git_installed, git_auth_context, is_github_host, resolve_commit,)` ⇒ 只拉需要的提交/子树，且区分 GitHub 与非 GitHub 主机、区分需不需要凭据。
  5. `src/gitingest/query_parser.py` + `src/gitingest/utils/query_parser_utils.py` — **URL → 目标定位**：解析 `github.com/o/r`、`/tree/main/subdir`、本地路径、单文件。
  6. `src/gitingest/utils/ignore_patterns.py` + `ingestion_utils.py` + `timeout_wrapper.py` + `notebook.py` — **忽略规则 / 超时包裹 / .ipynb 解析**：`timeout_wrapper` 给整次摄取加墙钟上限，`.gitignore` 语义默认生效（`--include-gitignored` 可关）。
- **上游量化声明**：页面 `Smart Formatting`、`Token count` 属功能陈述；真正的**强制数字**是 `config.py` 那组 `MAX_*` ⇒ **CODE-ENFORCED**（有常量 + 引用点 `ingestion.py` 的 `from gitingest.config import MAX_DIRECTORY_DEPTH, MAX_FILES, MAX_TOTAL_SIZE_BYTES`）。而「prompt-friendly」这类形容词 ⇒ PROSE-ONLY。
- **Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer**
  `coderamp-labs/gitingest | 硬预算常量组（MAX_FILES/MAX_DEPTH/MAX_TOTAL_SIZE/MAX_FILE_SIZE）+ 三段式 digest（summary/tree/content）+ tiktoken 计数 / 部分克隆 + 凭据分级 / URL→目标解析 / ignore 规则 + 超时包裹 | l2_perception/nt_world/nt_world_github_absorber.rs（pub struct GitHubAbsorber { fn absorb / fn absorb_url / fn refresh / fn _download_archive }、pub struct GitHubAbsorbReport）+ l2_perception/nt_core_code_search.rs（SymbolIndex）+ l4_emotion/nt_memory/nt_memory_kb/kb_catalog.rs | 判定：强化（MIT 可依许可取用，且我方已有 absorber ⇒ 取「预算上限 + 三段式 digest + 部分克隆」三项补强）；consumer=nt_world_github_absorber.rs（克隆/预算）+ nt_memory_kb/kb_catalog.rs（落库形态）`
- **Rust 侧落地成本**：**小–中**。`_download_archive` + `absorb_url` 已有；缺的是「单次摄取的文件数/深度/总体积三道硬顶」与「digest 三段式（summary/tree/content）+ token 计数」，均为数十行 Rust。

---

## 汇总表

| # | Source | license | stars / language | 已在我方台账 | 判定 | Rust 落地成本 |
|---|---|---|---|---|---|---|
| 1 | AndreSzymanski15/ai-jailbreaks | LICENSE-UNVERIFIED | UNVERIFIED | NOT-IN-CENSUS | **BLOCKED** | 大 |
| 2 | enwjx/artex-ymh | LICENSE-UNVERIFIED | UNVERIFIED | NOT-IN-CENSUS | **BLOCKED** | 大 |
| 3 | mksglu/context-mode | **Elastic License 2.0（ELv2，非 OSI，禁托管化）** | 31,390 ★ / TypeScript | **FOUND-ROW**（repos.csv:649，已标 `ELv2-DESIGN-ONLY`） | design-only | 小–中 |
| 4 | JoasASantos/REA-Prompts | LICENSE-UNVERIFIED | 1.0k ★ / UNVERIFIED（无源码） | **FOUND-ROW**（repos.csv:1997，未判定） | design-only | 小 |
| 5 | continuedev/continue | Apache-2.0 | 36,276 ★ / TypeScript | NOT-IN-CENSUS | 强化（上游已停更/只读） | 中 |
| 6 | Aider-AI/aider | Apache-2.0（文件名为 `LICENSE.txt`） | 49,671 ★ / Python | NOT-IN-CENSUS | 强化 | 中–大 |
| 7 | sourcegraph/sourcegraph-public-snapshot | **根=Sourcegraph Enterprise License（PROPRIETARY，禁再分发；目录可覆盖 Apache-2.0）** | 10,287 ★ / Go（archived） | NOT-IN-CENSUS | design-only（⛔ 不拷码） | 大 |
| 8 | oraios/serena | SolidLSP=**MIT**；应用本体=**GPL-3.0-or-later** | 30,515 ★ / Python | NOT-IN-CENSUS | 强化（仅 MIT 部分可取） | 中 |
| 9 | coderamp-labs/gitingest | MIT | 16k ★ / Python | NOT-IN-CENSUS | 强化 | 小–中 |

### 一句话结论
- **BLOCKED 2 条**（#1 #2）：owner/repo 双向 404 + GitHub 搜索无同名仓 ⇒ 无源可吸，已留 consumer 预留位（`nt_shield/guard/nt_jailbreak_taxonomy.rs`、`nt_shield/nt_shield_agentic_scan.rs`）。
- **可吸 7 条**：真正**可依许可取码**的只有 **gitingest(MIT)、aider(Apache-2.0)、continue(Apache-2.0)** 与 **serena 的 SolidLSP(MIT)**；**context-mode(ELv2)**、**sourcegraph(Enterprise)**、**REA-Prompts(许可未验证)** 只能取设计、⛔ 不搬码。
- **台账缺口**：7 条 NOT-IN-CENSUS（continue / aider / sourcegraph / serena / gitingest / ai-jailbreaks / artex-ymh）；2 条 FOUND-ROW（context-mode 已判 DESIGN-ONLY，REA-Prompts 尚无判定标记 ⇒ 建议补 `#DESIGN-ONLY`）。
- **重复劳动提示**：gitingest 的「GitHub 仓 → 结构化文本」与 NeoTrix `nt_world_github_absorber.rs` 重叠；serena/sourcegraph/continue/aider 的符号检索与 `nt_core_code_search.rs`（`SymbolIndex`/`RrfHit`/`ImpactResult`）重叠 ⇒ 落地应做**「补缺口」**而非另起炉灶。

### 取证纪律备注
- 上游量化声明一律标注：**CODE-ENFORCED**（gitingest `config.py` 的 `MAX_*`）vs **PROSE-ONLY**（context-mode「98% reduction」、gitingest「prompt-friendly」、serena README 的用户语录评价）。
- `web_search` 后端本次失效（返回地震目录数据，不可信）⇒ 全部改用直连 `web_fetch` + GitHub API 交叉验证。
- GitHub API 在批次后段出现 `AuthExpired`（限流）⇒ gitingest / REA-Prompts 的 stars 改由**仓库 HTML 页**读出并已注明来源；language 未读到则标 UNVERIFIED，不推断。
