# Absorption Batch 22 (2026-10-21) — Subagent B

**任务**：Batch 外部仓吸收调研（9 个仓），ZERO-CLONE。
**读取方式**：`raw.githubusercontent.com`（源码/License 正文，**许可核实主路径**）+ `github.com/<o>/<r>/tree/<ref>` HTML 内嵌 `react-app.embeddedData`（目录树）+ `api.github.com/repos/<o>/<r>`（stars/language/default_branch，匿名可用）。
**⛔ 未执行 `git clone`**（全程无 `git` 子命令作用于外部仓）。
**Census 口径**：`docs/architecture/absorption-sources/repos.csv` 与 `trendshift-boards.csv`，`grep -c -F "<owner>/<repo>"` 实测计数。
**NeoTrix 侧核实**：所有「我方已有 X」断言均给出 `/Users/neo/Downloads/neotrix` 下真实路径 + `rg` 实测命中；未核实处写「未核实」。
**证据标签**：`CODE-ENFORCED` = 上游代码实际执行该约束；`PROSE-ONLY` = 上游只在文档/注释里声称，代码不强制。

**目录**
1. yamadashy/repomix
2. github/codeql
3. semgrep/semgrep
4. tree-sitter/tree-sitter
5. oracle/opengrok
6. rasbt/mini-coding-agent
7. SWE-agent/mini-swe-agent
8. humanlayer/12-factor-agents
9. huggingface/smolagents
+ 汇总表

---

## 1. yamadashy/repomix

- **license**：**MIT**（SPDX `MIT`）。正文首行实测：`Copyright 2024 Kazuki Yamada`（`raw.githubusercontent.com/yamadashy/repomix/main/LICENSE`，HTTP 200，1053 字节）。第 3 行起为标准 MIT 授权句 `Permission is hereby granted, free of charge, ...`。**OSI 批准，无例外条款**（与 LICENSE.md 不并存，只有 LICENSE）。
- **stars / language**：**28940 / TypeScript**（`api.github.com/repos/yamadashy/repomix` 读到的 `stargazers_count` / `language` / `default_branch=main`）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "yamadashy/repomix" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条，路径 + 引文 + 证据等级）

1. **确定性打包管线 + 可审计的产出账目** — `src/core/packager.ts`：`PackResult` 结构体显式携带 `totalFiles / totalCharacters / totalTokens / fileCharCounts / fileTokenCounts / gitDiffTokenCount / gitLogTokenCount / suspiciousFilesResults / processedFiles / safeFilePaths / skippedFiles`；管线固定为 `collectFiles → resolveFileLevel → sortPaths → processFiles → applyFileProcessors → calculateMetrics → produceOutput`（同文件 import 段逐个列出）。**CODE-ENFORCED**。
2. **BPE 编码懒加载 + 进程内缓存** — `src/core/metrics/TokenCounter.ts`：`const encodingModules = new Map<string, CountTokensFn>();` + `const bpeRanks = await resolveEncodingAsync(encodingName); const encoder = GptEncoding.getEncodingApi(encodingName, () => bpeRanks);`，并注明「Treat all text as regular content by disallowing nothing, so special tokens like `<|endoftext|>` are tokenized as ordinary text.」。**CODE-ENFORCED**。
3. **全量文件密钥扫描（而非只扫 top-N）** — `src/core/security/securityCheck.ts`：注释写死 `Security check always processes all files (~1000 in a typical repo), so a batch size of 50 already produces ~20 batches`；`const BATCH_SIZE = 50;`；且 git 工作区 diff / 暂存区 diff / git log 内容**也作为待扫项**（`gitDiffItems` / `gitLogItems` 分别 push `type: 'gitDiff'`）。**CODE-ENFORCED**。
4. **终端渲染不可被载荷欺骗的远端配置信任提示** — `src/cli/prompts/remoteConfigTrustPrompt.ts`：`const MAX_DISPLAY_BYTES = 8 * 1024;` `const MAX_DISPLAY_LINES = 200;` `const CONFIG_LINE_PREFIX = '| ';`；注释：「Every echoed config line carries this prefix, so lines without it are ours. Without it the config could print its own separator and truncation notice and convince the reader that the dangerous part below was not config at all.」，且屏蔽 C0/C1 控制字符与 bidi 控制字符、URL 经 `redactUrl` 处理。**CODE-ENFORCED**。
5. **仓库 → SKILL.md 的自动生成（分片 reference 文件）** — `src/core/skill/packSkill.ts`：`generateFilesSection / generateStructureSection / generateSummarySection` + `detectTechStack` + `generateSkillMd`，产出 `SkillReferences { summary, structure, files, techStack? }` 四个独立 reference 文件。**CODE-ENFORCED**。
6. **可复现的文件变换顺序（写死在代码注释与实现里）** — `src/core/file/fileProcess.ts`：`Transform order: [removeComments → compress] (worker) → truncateBase64 → removeEmptyLines → trim → showLineNumbers`，且 `removeEmptyLines runs after removeComments so that empty lines created by comment removal are cleaned up.`。**CODE-ENFORCED**。
   （附带：`src/core/treeSitter/queries/queryRust.ts` 等 17 个语言查询文件 + `src/core/treeSitter/parseStrategies/*` ⇒ repomix 自己也用 tree-sitter 做符号抽取，见第 4 条。）

### 四字段行

`yamadashy/repomix | 仓库→AI 友好单文件打包 + 全量密钥扫描 + BPE token 计量 + 仓库→SKILL.md 生成 + 终信任意提示 | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/context.rs（count_tokens→nt_core_llm::count_tokens，tiktoken cl100k_base）+ neotrix-core/src/l2_perception/nt_world/nt_world_github_absorber.rs + crates/nt-neocode-rules/src/nt_neocode_skill.rs + crates/neotrix-neobot/src/nt_secret_scan.rs | 判定：强化（4/6 机制已有等价物；delta 标「新增」：git diff/log 分账 token 计量 + 终端渲染防欺骗的远端配置信任门）；consumer：nt_world_github_absorber.rs（仓库吸收）、nt_neocode_skill.rs（skill 生成）、nt_secret_scan.rs（全量密钥扫描）`

**Rust 侧落地成本**：**中**（计账与扫描骨架已在；增量是 diff/log 双账本字段 + 远端配置信任提示，约 200–400 行 + 一组自测）。

---

## 2. github/codeql

- **license**：**MIT**（SPDX `MIT`）。正文首行实测：`MIT License`，第 3 行 `Copyright (c) 2006-2025 GitHub, Inc.`（`raw.githubusercontent.com/github/codeql/main/LICENSE`，HTTP 200，1074 字节）。**OSI 批准**。
- **stars / language**：**10222 / CodeQL**（`api.github.com/repos/github/codeql`；`default_branch=main`）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "github/codeql" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条）

1. **流状态（state machine）污点追踪** — `rust/ql/src/queries/security/CWE-022/TaintedPath.ql`：`newtype NormalizationState = NotNormalized() or NormalizedUnchecked()`；`module TaintedPathConfig implements DataFlow::StateConfigSig`；`module TaintedPathFlow = TaintTracking::GlobalWithState<TaintedPathConfig>;`；`isBarrier(node, state)` 区分两态、`isAdditionalFlowStep` 完成 `NotNormalized → NormalizedUnchecked` 迁移。注释：「Such checks are ineffective in the `NotNormalized` state.」**CODE-ENFORCED**（状态机写在查询里，由 QL 引擎执行）。
2. **查询包的元数据化打包** — `rust/ql/src/qlpack.yml`：`name: codeql/rust-queries`、`extractor: rust`、`defaultSuiteFile: codeql-suites/rust-code-scanning.qls`、`warnOnImplicitThis: true`、依赖 `codeql/rust-all: ${workspace}`。**CODE-ENFORCED**（包清单被 CLI 消费）。
3. **套件用「选择器」而非硬编码列表组装** — `rust/ql/src/codeql-suites/rust-code-scanning.qls` 全量只有 3 行：`- description: Standard Code Scanning queries for Rust` / `- queries: .` / `- apply: code-scanning-selectors.yml` + `from: codeql/suite-helpers`。**CODE-ENFORCED**。
4. **CWE 作为目录主键的查询组织法** — `rust/ql/src/queries/security/` 下 17 个 CWE 目录：`CWE-020, CWE-022, CWE-078, CWE-079, CWE-089, CWE-117, CWE-295, CWE-311, CWE-312, CWE-319, CWE-327, CWE-614, CWE-696, CWE-770, CWE-798, CWE-825, CWE-918`；每个 CWE 目录内含 `<Name>.ql` + `<Name>.qhelp` + `examples/`。**CODE-ENFORCED**（目录即索引）。
5. **每查询一份帮助文件（IDE/文档元数据与查询解耦）** — `rust/ql/src/queries/security/CWE-022/TaintedPath.qhelp` 与 `TaintedPath.ql` 同级并存（目录树实测）。**CODE-ENFORCED**（打包时被收集）。
6. **共享数据流库作为可扩展点** — 查询 import `codeql.rust.dataflow.DataFlow` / `codeql.rust.dataflow.TaintTracking` / `codeql.rust.dataflow.internal.DataFlowImpl` / `codeql.rust.security.TaintedPathExtensions` ⇒ 业务查询只写 `isSource/isSink/isBarrier/isAdditionalFlowStep` 四个谓词，引擎能力在库里。**CODE-ENFORCED**。

### 四字段行

`github/codeql | 状态机化污点追踪（NotNormalized/NormalizedUnchecked）+ 共享数据流库四谓词扩展点 + CWE 目录化查询组织 | neotrix-core/src/l3_embodiment/nt_shield/vulnerability_pipeline.rs + neotrix-core/src/l3_embodiment/nt_shield/sink_analyzer.rs + neotrix-core/src/l3_embodiment/nt_shield/guard/agent_guardrails/input_validator.rs | 判定：新增（NeoTrix 现有「taint」仅为单跳启发式——input_validator.rs:389 注释明说「**跨两跳 taint**（x=$(curl …); echo "$x" > f; sh f）—— 那需要真正的」即当前未实现；无多态流状态机、无 CWE 目录化规则库）；consumer：nt_shield/vulnerability_pipeline.rs + 新建 shield/taint/（状态机 + 四谓词 trait）`

**Rust 侧落地成本**：**大**（自研 Rust 数据流/污点引擎 = CFG + 状态传播，工程量以月计；若只做「单态 taint + 状态枚举」的最小版可降到「中」）。

---

## 3. semgrep/semgrep

- **license**：**LGPL-2.1**（SPDX `LGPL-2.1`）。正文首行实测：`GNU LESSER GENERAL PUBLIC LICENSE` / `Version 2.1, February 1999`（`raw.githubusercontent.com/semgrep/semgrep/develop/LICENSE`，HTTP 200，26526 字节）。**OSI 批准的弱 copyleft 库许可**。⚠️ 另附**链接例外**：`src/matching/Match_patterns.ml` 文件头写「with the special exception on linking described in file LICENSE」⇒ 链接使用不受 copyleft 传染。**非 AGPL、非专有**。
- **stars / language**：**17155 / C**（`api.github.com/repos/semgrep/semgrep`；`default_branch=develop`；注意仓内主体是 OCaml，API 的 `language` 字段只取最大文件占比故报 C）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "semgrep/semgrep" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条）

1. **模式 → 正则的预过滤（整文件跳过）** — `src/prefiltering/Analyze_pattern.ml`：「It is useless to run the semgrep engine with rules containing specific identifiers (e.g., 'eval') or strings (e.g., 'react.js') that are never mentioned in the target file.」「Right now the main optimization is to extract a regexp from a pattern that we can run first on the target file.」「This module is currently used by: Mini_rules and Semgrep_generic, to skip certain mini-rules (but not entire files); the Semgrep.ml engine to skip entire files!」**CODE-ENFORCED**。
2. **语言无关的泛型中间语言（IL）+ 控制流图** — `src/il/IL.ml` / `src/il/CFG.ml` / `src/il/Fun_CFG.ml` / `src/il/IL_helpers.ml`：把各语言 AST 归一到统一 IL，再在 IL 上做 CFG 推理。**CODE-ENFORCED**。
3. **generic-vs-generic 结构化匹配引擎** — `src/matching/Match_patterns.ml`：「Main matching engine behind semgrep. This module implements mainly the expr/stmt/... visitor, while generic_vs_generic does the matching.」+ 匹配环境 `type env = { m_env : MG.tin; path : Target.path; hook : PM.t -> unit; matches : PM.t Stack_.t; has_as_metavariable : bool; }`。**CODE-ENFORCED**。
4. **布尔公式化的预过滤表达式** — `src/prefiltering/Formula.ml` / `Predicate.ml` / `Regexp_prefilter.ml` / `Mini_rules.ml`：把规则拆成可布尔组合的预过滤子式。**CODE-ENFORCED**。
5. **多语言解析统一到 tree-sitter** — `libs/ocaml-tree-sitter-semgrep/`（+ `libs/lib_parsing_tree_sitter/`）：所有语言的 AST 经 tree-sitter 归一，再映射到泛型 AST。**CODE-ENFORCED**。
6. **污点分析作为独立子系统** — `src/tainting/`（+ `src/spacegrep/`、`src/metachecking/`、`src/naming/`、`src/fixing/`）。**CODE-ENFORCED**（目录与模块存在）。

### 四字段行

`semgrep/semgrep | 模式→正则预过滤（整文件跳过）+ 语言无关泛型 IL/CFG + generic-vs-generic 结构化匹配 + 布尔化预过滤公式 | neotrix-core/src/l6_meta/nt_laws.rs（`ProjectLaws::check_all(content, file_path) -> Vec<LawViolation>`，10 条法则级内容匹配）+ neotrix-core/src/l1_action/nt_act/semantic_routing/pattern.rs + neotrix-core/src/l3_embodiment/nt_shield/ | 判定：强化（规则引擎位已有：nt_laws.rs `check_all` 是内容级规则集；delta 标「新增」：①模式→正则预过滤（当前每次全文件跑 10 法则）②泛型 IL 层 ③结构化 AST 匹配——均无对应实现）；consumer：nt_laws.rs（预过滤优化）、nt_shield/（结构化匹配落地）`

**Rust 侧落地成本**：**大**（IL + AST 匹配需要 Rust 侧 AST 中间表示；仅做「预过滤」这一单点可降到 **小**）。

---

## 4. tree-sitter/tree-sitter

- **license**：**MIT**（SPDX `MIT`）。正文首行实测：`The MIT License (MIT)`，第 3 行 `Copyright (c) 2018 Max Brunsfeld`（`raw.githubusercontent.com/tree-sitter/tree-sitter/master/LICENSE`，HTTP 200，1080 字节）。**OSI 批准**。
- **stars / language**：**27240 / Rust**（`api.github.com/repos/tree-sitter/tree-sitter`；`default_branch=master`）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "tree-sitter/tree-sitter" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条）

1. **增量重解析 + 编辑 + 变更区间 API** — `lib/binding_rust/lib.rs`：`pub fn parse(&mut self, text: impl AsRef<[u8]>, old_tree: Option<&Tree>) -> Option<Tree>`（带旧树重解析）、`pub fn edit(&mut self, edit: &InputEdit)`、`pub fn changed_ranges(&self, other: &Self) -> impl ExactSizeIterator<Item = Range>`、`pub fn set_included_ranges(&mut self, ranges: &[Range]) -> Result<(), IncludedRangesError>`。**CODE-ENFORCED**。
2. **解析栈错误恢复（把错误子树重新挂回父节点）** — `lib/src/parser.c`（2316 行）`static bool ts_parser__recover_to_state(TSParser *self, StackVersion version, unsigned depth, TSStateId goal_state)`：逐个 pop stack slice，`if (ts_stack_state(self->stack, slice.version) != goal_state) { ts_stack_halt(...); ... }` 丢弃错状态 slice，并对 `error_tree` 的 child 逐个 `ts_subtree_retain` 后 push 进新节点。**CODE-ENFORCED**。
3. **子树复用标记（增量核心）** — `lib/src/subtree.c`：`ts_subtree_has_changes` / `ts_subtree_error_cost` / `ts_subtree_depends_on_column` / `ts_subtree_visible_descendant_count` / `ts_subtree_repeat_depth` / `ts_subtree_lookahead_bytes`；`if (ts_subtree_has_changes(*self)) fprintf(f, ", color=green, penwidth=2");` ⇒ 变更子树被标记后不再被复用。**CODE-ENFORCED**。
4. **查询引擎（对树做 S-表达式模式匹配）** — `lib/src/query.c` + `lib/binding_rust/lib.rs` 的 `pub struct QueryCursor { ptr: NonNull<ffi::TSQueryCursor> }` / `pub struct QueryCursorState` / `QueryCursorOptions` / `capture_names: Box<[&'static str]>` / `progress_callback`（`ControlFlow<()>` 可取消）。**CODE-ENFORCED**。
5. **WASM 语法动态加载（核心与语法解耦）** — `lib/src/wasm_store.c` + `lib/binding_rust/wasm_stdlib.rs` + `lib/binding_rust/js_loader.rs` + `lib/binding_rust/wasm_language.rs`；另有 `lib/src/unicode/` 独立目录（每语言 Unicode 表外置）。**CODE-ENFORCED**（结构性解耦）。
6. **ABI 版本单向兼容约束写进类型系统** — `lib/binding_rust/lib.rs`：`pub const LANGUAGE_VERSION: usize = ffi::TREE_SITTER_LANGUAGE_VERSION as usize;` 与 `pub const MIN_COMPATIBLE_LANGUAGE_VERSION: usize = ...`；注释：「The Tree-sitter library is generally backwards-compatible with languages generated using older CLI versions, but is not forwards-compatible.」**CODE-ENFORCED**（编译期常量 + 校验）。

### 四字段行

`tree-sitter/tree-sitter | 增量重解析（parse 带 old_tree）+ edit/changed_ranges + 子树 has_changes 复用标记 + 解析栈错误恢复 | ⚠️ NeoTrix 当前**无 tree-sitter 依赖**：`rg -n "tree-sitter|tree_sitter" --glob 'Cargo.toml'` = **0 命中**；仅 `plugins/skills/nt-locate/SKILL.md:29` 文档声称「L4（AST，+25/定义行 120 分）：tree-sitter 解析 .rs/.py，命中行标最内层作用域」，而实现脚本 `plugins/scripts/ops/nt_locate.py` 内 `rg -n "tree_sitter|tree-sitter"` = **0 命中**（L4 层未实现） | 判定：新增（补齐 L4 AST 层 + 增量解析底座；建议落点 neotrix-core/src/l2_perception/nt_world/nt_world_repomap/（现为手写符号表 nt_world_repomap/mod.rs 的 `CodeSymbol`/`SymbolKind`）与 plugins/scripts/ops/nt_locate.py；⚠️ 需同步修正 nt-locate SKILL.md 的「L4 已实现」表述）；consumer：nt_world_repomap/mod.rs、nt_locate.py、nt_core_code_search.rs`

**Rust 侧落地成本**：**中**（`cargo add tree-sitter` + 每语言 grammar crate；已用 rg 的检索可保留为 L1–L3、tree-sitter 升 L4）。

---

## 5. oracle/opengrok

- **license**：**CDDL-1.0**（SPDX `CDDL-1.0`）。正文首行实测（文件为 `LICENSE.txt`，`LICENSE` 不存在）：`Unless otherwise noted, all files in this distribution are released under the Common Development and Distribution License (CDDL), Version 1.0 only. Exceptions are noted within the associated source files.`（`raw.githubusercontent.com/oracle/opengrok/master/LICENSE.txt`，HTTP 200，19087 字节）。**OSI 批准的 file-copyleft 许可**（非 AGPL、非专有）。⚠️ 仓内另有**逐语言例外许可**：`LICENSE-adaic.org.txt` / `LICENSE-eclipse.txt` / `LICENSE-ecma.txt` / `LICENSE-mandoc.txt` / `LICENSE-ruby.txt` / `LICENSE-scala.txt` + `NOTICE.txt` ⇒ 吸收时必须逐文件核对例外段。
- **stars / language**：**5017 / Java**（`api.github.com/repos/oracle/opengrok`；`default_branch=master`；`license.spdx_id` = `NOASSERTION`，因混合许可 ⇒ 以 raw 正文为准）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "oracle/opengrok" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条）

1. **AnalyzerGuru：按扩展名分派分析器的注册表（反射实例化）** — `opengrok-indexer/src/main/java/org/opengrok/indexer/analysis/AnalyzerGuru.java`：import 了 `java.lang.reflect.InvocationTargetException` + Lucene 的 `StringField` / `SortedDocValuesField` / `FieldType` ⇒ 「哪种文件用哪个 analyzer」是可扩展点而非硬编码 switch。**CODE-ENFORCED**。
2. **每语言一个分析器包 + JFlex 词法族** — `opengrok-indexer/src/main/java/org/opengrok/indexer/analysis/` 下 40+ 语言目录（含 `rust/` `python/` `javascript/` `typescript/` `go/` `terraform/` `yaml/` `sql/` `clojure/` `haskell/` `kotlin/` `ocaml/` `scala/` …），共用 `JFlexLexer.java` / `JFlexTokenizer.java` / `JFlexXref.java` / `JFlexStackingLexer.java` / `JFlexStateStacker.java` / `JFlexJointLexer.java`。**CODE-ENFORCED**。
3. **两级并行索引 + 有界对象池背压** — `opengrok-indexer/src/main/java/org/opengrok/indexer/index/IndexerParallelizer.java`：「A fixed-thread pool is used for parallelism across repositories, and a {@link #lzIndexWorkExecutor} is used for parallelism within any {@link IndexDatabase} instance -- with global limits for all execution.」依赖 `BoundedBlockingObjectPool` / `ObjectPool` / `ObjectFactory`。**CODE-ENFORCED**。
4. **VCS 历史抽象层 + 约 20 个实现 + 缓存** — `opengrok-indexer/src/main/java/org/opengrok/indexer/history/`：`Repository.java` / `HistoryReader.java` / `AnnotationParser.java` 三接口 + 实体实现（Git / Subversion / Mercurial / CVS / Perforce / Bazaar / BitKeeper / ClearCase / Monotone / SCCS / RCS / AccuRev / Razor / Repo / Pool）+ `HistoryGuru.java` / `FileAnnotationCache.java` / `HistoryCache.java` / `AbstractCache.java`。**CODE-ENFORCED**。
5. **仓库发现的工厂 + 缓存/非缓存双实现** — `history/RepositoryFactory.java` + `history/RepositoryLookupCached.java` + `history/RepositoryLookupUncached.java`。**CODE-ENFORCED**。
6. **外部 ctags 进程集成 + 校验器** — `analysis/Ctags.java` / `analysis/CtagsReader.java` / `analysis/CtagsValidator.java`（symbols/definitions 的来源之一）。**CODE-ENFORCED**。

### 四字段行

`oracle/opengrok | AnalyzerGuru 可插拔分析器注册表（按扩展名分派）+ 40+ 语言分析器包 + 两级并行索引与有界对象池背压 + VCS 历史抽象层（3 接口 / ~20 实现 / 缓存）+ 外部 ctags 校验集成 | neotrix-core/src/l2_perception/nt_core_code_search.rs（现为纯 `rg` 进程调用，`CodeSearchEngine::search`）+ neotrix-core/src/l2_perception/nt_world/nt_world_code_search.rs + neotrix-core/src/l2_perception/nt_world/nt_world_repomap/mod.rs（手写 `CodeSymbol`/`SymbolKind`） | 判定：强化（检索位已有：nt_core_code_search.rs 的 rg 检索 + nt_world_code_search.rs 兼容层 + repomap 符号表；delta 标「新增」：分析器注册表（按语言/扩展名分派）、符号索引持久化、跨引用（xref）、VCS blame 历史层）；consumer：nt_world_repomap/mod.rs、nt_core_code_search.rs、nt_world/nt_world_github_absorber.rs`

**Rust 侧落地成本**：**大**（Java/Lucene 栈不可直接搬；若只做「Rust 分析器注册表 + 符号索引」可降到 **中**）。

---

## 6. rasbt/mini-coding-agent

- **license**：**Apache-2.0**（SPDX `Apache-2.0`）。正文首行实测：`Apache License` / `Version 2.0, January 2004` / `http://www.apache.org/licenses/`（`raw.githubusercontent.com/rasbt/mini-coding-agent/main/LICENSE`，HTTP 200，11347 字节）。**OSI 批准**。
- **stars / language**：**1208 / Python**（`api.github.com/repos/rasbt/mini-coding-agent`；`default_branch=main`；`pushed_at=2026-04-07`，项目已停更约半年）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "rasbt/mini-coding-agent" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条，全部在单文件 `mini_coding_agent.py`，实测 39250 字节）

1. **活仓库上下文装配（git 事实 + 项目文档）** — `mini_coding_agent.py` `class WorkspaceContext.build(cwd)`：文档名集合 `DOC_NAMES = ("AGENTS.md", "README.md", "pyproject.toml", "package.json")`；git 子命令全部带 `timeout=5` 且异常吞掉返回 fallback（`except Exception: return fallback`）；采集 `rev-parse --show-toplevel` / `branch --show-current` / `symbolic-ref --short refs/remotes/origin/HEAD` / `status --short` / `log --oneline -5`；每份文档 `clip(..., 1200)`。**CODE-ENFORCED**。
2. **工具即 schema + 风险位（risky flag）** — `mini_coding_agent.py` `def build_tools(self)`：工具字典含 `schema` / `risky` / `description` / `run` 四字段；`run_shell`/`write_file`/`patch_file` 的 `risky: True`，`list_files`/`read_file`/`search` 为 `False`；`delegate` 仅在 `if self.depth < self.max_depth:` 时注册。**CODE-ENFORCED**。
3. **按临近度分级的历史压缩 + 重复读去重** — `mini_coding_agent.py` `def history_text(self)`：`recent_start = max(0, len(history) - 6)`；工具输出限额 `limit = 900 if recent else 180`、消息限额 `limit = 900 if recent else 220`；旧的 `read_file` 同一路径只保留一次（`seen_reads`）；`write_file`/`patch_file` 会把该路径从 `seen_reads` 移除（写后旧读作废）；末尾 `clip(..., MAX_HISTORY)`，`MAX_HISTORY = 12000`。**CODE-ENFORCED**。
4. **有界只读子代理委派** — `mini_coding_agent.py` `def tool_delegate(self, args)`：深度守卫 `if self.depth >= self.max_depth: raise ValueError("delegate depth exceeded")`；子代理 `approval_policy="never"` + `read_only=True` + `depth=self.depth + 1` + `max_steps=int(args.get("max_steps", 3))`；父历史以 `clip(self.history_text(), 300)` 注入子代理 notes。**CODE-ENFORCED**。
5. **会话持久化（每步落盘 + 按 mtime 取最近）** — `mini_coding_agent.py` `class SessionStore`：`path(root) = root/f"{session_id}.json"`、`save()` 写 `json.dumps(session, indent=2)`、`latest()` 按 `path.stat().st_mtime` 排序取最后；`MiniAgent.record()` 每条历史都 `self.session_store.save(self.session)`。**CODE-ENFORCED**。
6. **双预算步进（工具步 vs 畸形响应步）** — `mini_coding_agent.py` `def ask(self, user_message)`：`max_attempts = max(self.max_steps * 3, self.max_steps + 4)`；`kind == "retry"` 分支 `continue` **不消耗** tool_steps；`MAX_TOOL_OUTPUT = 4000`；`middle()` 做头尾双向截断（`text[:left] + "..." + text[-right:]`）。**CODE-ENFORCED**。

### 四字段行

`rasbt/mini-coding-agent | 活仓库上下文装配（git 事实 + AGENTS.md/README.md 文档，5s 超时）+ 工具 schema 内联 risky 位 + 按临近度分级历史压缩（900/180 限额 + 重复读去重）+ 深度有界的只读子代理 + 每步落盘会话存储 + 工具步/畸形步双预算 | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/（context.rs 5 层压缩、subagent.rs `SubagentKind{Coder,Explorer,Planner}`、session_store.rs、permissions.rs `PermissionLevel{Allow,Deny,Ask}`）+ neotrix-core/src/l1_action/nt_act/agent_loop/（executor.rs / manager.rs / config.rs） | 判定：强化（6 机制均有等价位：neocodex 已是 Claude-Code 式完整编码代理子系统；delta 标「新增」：①`read_only` 硬只读子代理（当前 subagent.rs 无只读位）②工具步与畸形响应步分离的双预算 ③子代理继承父历史 300 字符摘要）；consumer：nt_io_neocodex/subagent.rs、nt_io_neocodex/context.rs、nt_act/agent_loop/`

**Rust 侧落地成本**：**小**（三处增量均为字段/守卫级改动，量级 <100 行 + 单测）。

---

## 7. SWE-agent/mini-swe-agent

- **license**：**MIT**（SPDX `MIT`；文件名为 `LICENSE.md`，`LICENSE` 不存在）。正文首行实测：`MIT License`，第 3 行 `Copyright (c) 2025 Kilian A. Lieret and Carlos E. Jimenez`（`raw.githubusercontent.com/SWE-agent/mini-swe-agent/main/LICENSE.md`，HTTP 200，1094 字节）。**OSI 批准**。
- **stars / language**：**8691 / Python**（`api.github.com/repos/SWE-agent/mini-swe-agent`；`default_branch=main`）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "SWE-agent/mini-swe-agent" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（6 条）

1. **硬预算三元组（步数/成本/墙钟）+ 连续格式错误上限** — `src/minisweagent/agents/default.py` `class AgentConfig(BaseModel)`：`step_limit: int = 0`（"Maximum number of steps the agent can take."）、`cost_limit: float = 3.0`（"Stop agent after exceeding (!) this cost."）、`wall_time_limit_seconds: int = 0`、`max_consecutive_format_errors: int = 3`（"Exit after this many format errors in a row (0 = no limit)."）。**CODE-ENFORCED**。
2. **进程级全局成本/调用次数限流器（带锁）** — `src/minisweagent/models/__init__.py` `class GlobalModelStats`：`self._lock = threading.Lock()`；`cost_limit = float(os.getenv("MSWEA_GLOBAL_COST_LIMIT", "0"))`、`call_limit = int(os.getenv("MSWEA_GLOBAL_CALL_LIMIT", "0"))`；超限 `raise RuntimeError(f"Global cost/call limit exceeded: ${self._cost:.4f} / {self._n_calls}")`。**CODE-ENFORCED**。
3. **哨兵式完成协议（stdout 首行判定）** — `src/minisweagent/environments/local.py` `def _check_finished(self, output)`：`if lines and lines[0].strip() == "COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT" and output["returncode"] == 0: raise Submitted({...})` ⇒ 完成信号走 stdout 首行 + 退出码双条件，失败输出不会误判为完成。**CODE-ENFORCED**。
4. **超时杀整个进程组（不留孤儿进程）** — `src/minisweagent/environments/local.py` `def _run(...)`：`subprocess.Popen(..., start_new_session=...)`，函数 docstring：「Like subprocess.run, but kills the whole process group on timeout so no children are orphaned.」**CODE-ENFORCED**。
5. **容器化环境契约（可配置解释器/超时/拉取/转发环境变量白名单）** — `src/minisweagent/environments/docker.py` `class DockerEnvironmentConfig`：`image`、`run_args: list[str] = ["--rm"]`、`container_timeout: str = "2h"`、`pull_timeout: int = 120`、`interpreter: list[str] = ["bash", "-lc"]`、`forward_env: list[str] = []`（"Variables are only forwarded if they are set in the host environment. In case of conflict with `env`, the `env` variables take precedence."）。**CODE-ENFORCED**。
6. **模板严格模式（缺变量即炸，不静默渲染空）** — `src/minisweagent/agents/default.py` `def _render_template(self, template: str) -> str: return Template(template, undefined=StrictUndefined).render(**self.get_template_vars())`（`from jinja2 import StrictUndefined, Template`）；配置全在 `src/minisweagent/config/mini.yaml`（system_template / instance_template / 预算 / 退出命令 `echo COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT`）。**CODE-ENFORCED**。

### 四字段行

`SWE-agent/mini-swe-agent | 硬预算三元组（步数/成本/墙钟）+ 进程级全局成本与调用次数限流器（锁保护）+ 哨兵式完成协议（stdout 首行 + 退出码双条件）+ 超时杀进程组不留孤儿 + 容器环境契约（interpreter/forward_env 白名单）+ 模板 StrictUndefined | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/cost.rs + neotrix-core/src/l1_action/nt_io/nt_io_neocodex/session_store.rs + neotrix-core/src/l1_action/nt_act/actions/infra/cost_tracker.rs + neotrix-core/src/l1_action/nt_io/nt_io_provider/common/cost_attribution.rs + neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/docker.rs | 判定：强化（预算/成本/沙箱位已有；delta 标「新增」：①跨请求全局限流器（当前是单请求成本归集）②完成哨兵双条件（防失败输出被误判为完成）③超时杀进程组（不留孤儿）④环境变量转发白名单）；consumer：nt_io_neocodex/cost.rs、nt_act/actions/infra/cost_tracker.rs、nt_shield/nt_shield_sandbox/docker.rs`

**Rust 侧落地成本**：**小–中**（4 项增量中，哨兵双条件与进程组 kill 约 60–120 行；全局限流器需一个进程级单例 + 环境变量读取）。

---

## 8. humanlayer/12-factor-agents

- **license**：**Apache-2.0**（SPDX `Apache-2.0`）。正文首行实测：`Apache License` / `Version 2.0, January 2004` / `http://www.apache.org/licenses/`（`raw.githubusercontent.com/humanlayer/12-factor-agents/main/LICENSE`，HTTP 200，11309 字节；尾部含未填的 `Copyright [yyyy] [name of copyright owner]` 占位附录）。⚠️ `api.github.com` 报 `license.spdx_id = NOASSERTION`（因占位附录未填），**以 raw 正文为准 = Apache-2.0**。**OSI 批准，非专有**。
- **stars / language**：**26809 / TypeScript**（`api.github.com/repos/humanlayer/12-factor-agents`；`default_branch=main`；`pushed_at=2025-09-21`，已停更约 13 个月）。
- **已在台账**：**NOT-IN-CENSUS**（`grep -c -F "humanlayer/12-factor-agents" repos.csv` = 0；`trendshift-boards.csv` = 0）。

### 机制（5 条；本仓是**内容仓**，机制以文档 + 脚手架包形态存在）

1. **上下文工程的枚举式定义** — `content/factor-03-own-your-context-window.md`：「Everything is context engineering. **LLMs are stateless functions** that turn inputs into outputs.」，并把上下文拆为 5 类（prompt/指令、检索到的外部文档、过去状态与工具调用与结果、来自相关但独立历史的 Memory、结构化输出指令）。**PROSE-ONLY**（markdown，无执行体）。
2. **执行态与业务态合并** — `content/factor-05-unify-execution-state.md`：「**Execution state**: current step, next step, waiting status, retry counts, etc. **Business state**: What's happened in the agent workflow so far…」「If possible, SIMPLIFY - unify these as much as possible.」「you can engineer your application so that you can infer all execution state from the context window.」**PROSE-ONLY**。
3. **错误压进上下文窗口 + 连续错误计数器** — `content/factor-09-compact-errors.md`：给出可执行但**不被本仓执行**的 Python 片段（`except Exception as e: thread["events"].append({"type": 'error', "data": format_error(e)})` 后 loop），并明确「You may want to implement an errorCounter for a specific tool call, to limit to ~3 attempts of a single tool」。**PROSE-ONLY**（代码块是文档的一部分）。
4. **Agent = 无状态 reducer** — `content/factor-12-stateless-reducer.md`：「Make your agent a stateless reducer」，配 fold 图 `img/1c5-agent-foldl.png`。**PROSE-ONLY**。
5. **可运行的脚手架与文档生成工具链** — `packages/create-12-factor-agent/template/`（`src/`、`baml_src/`、`tsconfig.json`、`package.json`）+ `packages/walkthroughgen/`（`src/`、`test/`、`jest.config.js`、`prompt.md`）+ `hack/contributors_markdown/` + 根 `Makefile` ⇒ 内容可被程序化消费（走查生成器有测试目录）。**CODE-ENFORCED**（这些是可运行的 TS 包），但**机制本体（12 条原则）仍是 PROSE-ONLY**。

### 四字段行

`humanlayer/12-factor-agents | 12 条 agent 架构原则（上下文工程枚举 / 执行态-业务态合一 / 错误压窗 + 错误计数 / 无状态 reducer / 自有控制流） | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/context.rs（「Context Pipeline (from Claude Code: 5-layer compaction)」）+ neotrix-core/src/l6_meta/nt_meta/ + neotrix-core/src/l5_cognition/nt_mind/ + neotrix-core/src/l4_emotion/nt_memory/nt_memory_historian/ | 判定：design-only（12 条原则为 markdown 主张，无上游可执行实现，代码不强制；可作为 l6_meta/nt_meta 的架构评审清单，不落代码）；consumer：nt_meta/（架构评审清单）、nt_mind/（上下文工程条目）`

**Rust 侧落地成本**：**小**（仅文档/清单级，不写代码）。

---

## 9. huggingface/smolagents

- **license**：**Apache-2.0**（SPDX `Apache-2.0`）。正文首行实测：`Apache License` / `Version 2.0, January 2004` / `http://www.apache.org/licenses/`（`raw.githubusercontent.com/huggingface/smolagents/main/LICENSE`，HTTP 200，11357 字节）。⚠️ 源码文件头含 `Copyright 2024 The HuggingFace Inc. team. All rights reserved.`（如 `src/smolagents/tools.py` 第 3 行）——这是 HF 模板写法，**同一文件紧接着声明 Apache-2.0**，**不是专有许可**。**OSI 批准**。
- **stars / language**：**29953 / Python**（`api.github.com/repos/huggingface/smolagents`；`default_branch=main`；台账行内记载 29534 ⇒ 我方台账数字略旧于 API 当前值）。
- **已在台账**：**FOUND-ROW** — `docs/architecture/absorption-sources/repos.csv:263`：`"huggingface/smolagents","user-list","29534","Python | 🤗 smolagents: a barebones library for agents that think in code.",""`（`trendshift-boards.csv` = 0 命中）。

### 机制（6 条）

1. **受限 Python 执行器（四道硬预算 + dunder 封锁 + 内建白名单）** — `src/smolagents/local_python_executor.py`：`MAX_OPERATIONS = 10000000`、`MAX_WHILE_ITERATIONS = 1000000`、`MAX_EXECUTION_TIME_SECONDS = 30`、`DEFAULT_MAX_LEN_OUTPUT = 50000`、`ALLOWED_DUNDER_METHODS = ["__init__", "__str__", "__repr__"]`；`def nodunder_getattr(obj, name, default=None): if name.startswith("__") and name.endswith("__"): raise InterpreterError(f"Forbidden access to dunder attribute: {name}")`；`BASE_PYTHON_TOOLS` 白名单 + `custom_print` 哑火。**CODE-ENFORCED**。
2. **工具契约 = 类属性 + 构造后自动校验** — `src/smolagents/tools.py`：`class Tool(BaseTool)` 要求 `name` / `description` / `inputs` / `output_type`；`def validate_after_init(cls)` 装饰器包装 `__init__` 并在末尾 `self.validate_arguments()`；`AUTHORIZED_TYPES = ["string","boolean","integer","number","image","audio","array","object","any","null"]`；`CONVERSION_DICT = {"str": "string", "int": "integer", "float": "number"}`。**CODE-ENFORCED**。
3. **AST 级工具代码校验（拒本地 import、拒未定义名）** — `src/smolagents/tool_validation.py` `class MethodChecker(ast.NodeVisitor)`：「Checks that a method - only uses defined names - contains no local imports (e.g. numpy is ok but local_script is not)」；跟踪 `undefined_names` / `imports` / `assigned_names` / `arg_names` / `class_attributes` / `errors`。**CODE-ENFORCED**。
4. **步骤级记忆结构（可重放）** — `src/smolagents/memory.py`：`@dataclass class ActionStep(MemoryStep)` 字段 `step_number / timing / model_input_messages / tool_calls / error / model_output_message / model_output / code_action / observations / observations_images / action_output / token_usage / is_final_answer`，并实现 `to_messages(summary_mode: bool = False) -> list[ChatMessage]`（摘要模式与全量模式两套重放）。**CODE-ENFORCED**。
5. **令牌与时延计量的独立模块** — `src/smolagents/monitoring.py`：`@dataclass class TokenUsage`（`input_tokens` / `output_tokens` / `total_tokens: int = field(init=False)`，`__post_init__` 里 `self.total_tokens = self.input_tokens + self.output_tokens`）、`Timing`、`LogLevel`、`AgentLogger`、`Monitor`。**CODE-ENFORCED**。
6. **授权 import 集合 + 全授权告警 + 多后端执行器** — `src/smolagents/agents.py` `class CodeAgent.__init__`：`self.authorized_imports = sorted(set(BASE_BUILTIN_MODULES) | set(self.additional_authorized_imports))`；`if "*" in self.additional_authorized_imports: self.logger.log("Caution: you set an authorization for all imports, meaning your agent can decide to import any package it deems necessary…")`；`executor_type: Literal["local","blaxel","e2b","modal","docker"]`。**CODE-ENFORCED**。

### 四字段行

`huggingface/smolagents | 受限 Python 执行器（ops/while/时间/输出四预算 + dunder 封锁 + 内建白名单）+ 工具契约类属性化与构造后自动校验 + AST 级工具代码校验（拒本地 import / 拒未定义名）+ 步骤级可重放记忆（summary/full 两模式）+ 独立令牌/时延计量 + 授权 import 集合与全授权告警 | neotrix-core/src/l1_action/nt_act/tool_contract/mod.rs（`ToolContract { name, version, input_schema, output_schema, required_permissions, max_execution_ms, cost_per_call }`）+ neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs（`PermissionLevel{Allow,Deny,Ask}`）+ neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/（docker.rs / provider.rs / judge.rs）+ neotrix-core/src/l4_emotion/nt_memory/ + neotrix-core/src/l1_action/nt_act/actions/infra/observability_stack.rs | 判定：强化（工具契约/权限/沙箱/观测均有位；delta 标「新增」：①AST 级工具代码校验（拒本地 import、拒未定义名）②执行器 ops/while/时间/输出 四预算 ③dunder 封锁 ④授权 import 集合与「全授权」显式告警）；consumer：nt_act/tool_contract/mod.rs、nt_shield/nt_shield_sandbox/provider.rs、nt_act/actions/infra/observability_stack.rs`

**Rust 侧落地成本**：**小–中**（AST 校验需一个 Rust 侧轻量解析器——若接入第 4 条 tree-sitter 则成本骤降；四预算与 dunder 封锁为守卫级改动）。

---

## 汇总表

| # | Source | license（raw 实测首行 → SPDX） | stars / language | 已在台账 | 机制数 | 判定 | Rust 侧落地成本 |
|---|---|---|---|---|---|---|---|
| 1 | yamadashy/repomix | `Copyright 2024 Kazuki Yamada` → **MIT** | 28940 / TypeScript | NOT-IN-CENSUS | 6 | 强化 | 中 |
| 2 | github/codeql | `MIT License` → **MIT** | 10222 / CodeQL | NOT-IN-CENSUS | 6 | 新增 | 大 |
| 3 | semgrep/semgrep | `GNU LESSER GENERAL PUBLIC LICENSE` → **LGPL-2.1**（含链接例外） | 17155 / C | NOT-IN-CENSUS | 6 | 强化（结构化匹配为新增） | 大（仅预过滤=小） |
| 4 | tree-sitter/tree-sitter | `The MIT License (MIT)` → **MIT** | 27240 / Rust | NOT-IN-CENSUS | 6 | 新增 | 中 |
| 5 | oracle/opengrok | `Unless otherwise noted, all files ... CDDL, Version 1.0 only.` → **CDDL-1.0**（另有 6 份逐语言例外许可 + NOTICE.txt） | 5017 / Java | NOT-IN-CENSUS | 6 | 强化（分析器注册表/xref/历史层为新增） | 大（仅 Rust 分析器注册表=中） |
| 6 | rasbt/mini-coding-agent | `Apache License` → **Apache-2.0** | 1208 / Python | NOT-IN-CENSUS | 6 | 强化 | 小 |
| 7 | SWE-agent/mini-swe-agent | `MIT License` → **MIT**（文件为 LICENSE.md） | 8691 / Python | NOT-IN-CENSUS | 6 | 强化 | 小–中 |
| 8 | humanlayer/12-factor-agents | `Apache License` → **Apache-2.0**（附录占位未填，API 报 NOASSERTION） | 26809 / TypeScript | NOT-IN-CENSUS | 5 | **design-only** | 小 |
| 9 | huggingface/smolagents | `Apache License` → **Apache-2.0**（文件头 "All rights reserved" 属 HF 模板，非专有） | 29953 / Python | **FOUND-ROW**（`repos.csv:263`） | 6 | 强化 | 小–中 |

**读法提示**
- **9/9 可达，0 个 BLOCKED**（许可主路径 raw 全命中，无 LICENSE-UNVERIFIED、无 PROPRIETARY）。
- **许可画像**：4× MIT、3× Apache-2.0、1× LGPL-2.1（带链接例外）、1× CDDL-1.0（带逐文件例外）。**无 AGPL、无 Elastic/PolyForm 类非 OSI、无专有**。
- **最高杠杆单点**：第 4 条 tree-sitter（NeoTrix 当前 Cargo.toml 零依赖，但 `plugins/skills/nt-locate/SKILL.md:29` 已对外声称 L4 AST 层可用 ⇒ 存在**文档-实现不一致**，需同步修正）。
- **最高成本单点**：第 2 条 codeql 状态机污点追踪（NeoTrix 自己在 `nt_shield/guard/agent_guardrails/input_validator.rs:389` 承认缺真正的多跳 taint）。
- **零成本单点**：第 8 条 12-factor-agents 全是 markdown 主张 ⇒ design-only，可直接作 `l6_meta/nt_meta` 架构评审清单。
- **台账更新建议**：9 个源中 8 个 NOT-IN-CENSUS，1 个（smolagents）台账行存在但 stars 数字已旧（29534 → 29953）。
