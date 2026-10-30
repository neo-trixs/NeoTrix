# ABSORPTION-BATCH-2026-10-09 — 8 源 · 2 强化 / 1 记录 / 5 记录待做

> **口径**：依据 `NEOTRIX-STD-1.0.md` NTS-B10（规则唯一源）。许可核实走
> `raw.githubusercontent.com` 主路径（B10.1），非 API。
> **本轮判定纪律**：R-SCAN-1b —— grep 命中只支持「某符号存在」，不支持
> 「机制缺失」；每条裁决都带构造点/消费点证据。

## 0. 一句话结论

8 个源里**真正值得改代码的只有 3 个**，另 5 个的最大价值是**否证**了
NeoTrix 几个「看起来像洞」的判断 —— 而否证本身比新增更有用，因为
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 已列 3 条 P0「报 PASS
却结构上不可能失败」，继续按直觉补洞会**加剧**那个问题。

---

## 1. 源清单与许可（raw 路径核实，B10.1）

| 源 | 许可 | 语言 | 本轮处置 |
|---|---|---|---|
| `storytold/cadcraft` | **MIT OR Apache-2.0**（README badge + LICENSE 首行一致） | Rust | 记录（§4.1） |
| `noahdunnagan/fsearch` | **MIT**（`LICENSE` 首行 + `Copyright (c) 2026 Noah Dunnagan`） | Rust | 记录（§4.2） |
| `WhiteTowerAI/ohmygame` | **Apache-2.0**（LICENSE 文本） | TS/Bun/Electron | 记录（§4.3） |
| `microsoft/litebox` | **MIT**（`Copyright (c) Microsoft Corporation`） | Rust | 记录（§4.4） |
| `google-research/envharness` | **Apache-2.0**（LICENSE 文本） | Python | 记录（§4.5） |
| `Joe-rq/ReJev` | **MIT**（`Copyright (c) 2026 Joe-rq`） | Python | **✅ 强化（§2）** |
| `SamsungLabs/LittleBit`（arXiv 2506.13771 的代码） | ⛔ **CC BY-NC 4.0** | Python | **❌ 硬停（B10.4）** |
| `facebookresearch/Hyperagents`（arXiv 2603.19461） | 论文 CC BY 4.0 | — | 记录（§4.6） |

### ⛔ LittleBit：**非商用 ⇒ 不吸收任何代码**

`LICENSE` 原文首行 `Attribution-NonCommercial 4.0 International`。
NTS-B10.4「记录真伪是唯一硬停」⇒ **本仓不复制其任何实现**，连算法描述
都只记论文摘要级结论。论文本身（NeurIPS 2025）的贡献是
**Dual-SVID（量化感知训练初始化）+ Residual Compensation + 多尺度重要性
（行/列/潜维三个轴的参数）**，达到 0.1 BPW / Llama2-13B < 0.9 GB。
⚠️ 该仓库体量与我方 `l2_perception` 的量化路径**无当前接缝** ——
本轮**只记不做**，不立 TODO（避免制造下一个假洞）。

---

## 2. ✅ 强化 1：配对显著性（McNemar 精确检验）

**源**：`Joe-rq/ReJev` `src/train/compare.py:23-33`
```python
p = min(1.0, sum(comb(n,i) for i in range(0, min(b,c)+1)) / 2**n * 2)
```
同仓 `src/train/jev_compare.py:130-148` 用 **cluster bootstrap**（按
`group_id` 整簇重采样，因为变体相关），我方本轮**未取**后者（见 §5）。

**接缝（本轮唯一的真实洞，源文件自述）**：
`neotrix-core/src/l6_meta/nt_meta/nt_evolution_eval.rs` 的 `estimate_required_repeats`
文档明写「跑了 2 次」与「跑了 200 次」在判决里**完全等价**，
而该函数**零消费者**。两臂跑的是同一批 case ⇒ 数据**天然配对**，
配对检验功效远高于两个独立样本的比较，但 `judge_ab` 只比两个聚合通过率，
**把配对结构丢掉了**。

**已落地**：
- `paired_discordance()` —— 只统计两臂**同名** case 的不一致对 `(b, c)`。
  ⛔ 未配对 case 不计入（否则造出不存在的配对）。
- `mcnemar_exact(b, c)` —— 精确二项双侧，`n = b+c`，`b+c==0` 返回 **1.0 而非 NaN**
  （NaN 会静默传播，最难查的一类 bug）。
- `Verdict.paired_p_value: Option<f64>`，带 `#[serde(default)]` ——
  账本是 append-only 历史，**加字段不得使其不可读**；无不一致对时报
  `None`（**不是** 1.0 的「有效」）。
- `Veto::PairedEvidenceContradicts` —— 仅在配对检验**统计上反对**该主张
  （`b > c` 且 `p < 0.05`）时触发。
- `paired_evidence_requirement()` —— 给 `estimate_required_repeats` 补上
  第一个调用方，让采样充分性可被**外部查询**而非静默通过。

**⛔ 为什么「未达显著」不否决（关键设计取舍）**：若把「配对未达显著」
做成否决，会与既有 `large_real_improvement_is_accepted`（n=1、b=0/c=1）
冲突 —— 那是一条**必须保留**的正向用例（只会否决的门和不会否决的门一样没用）。
采样充分性是**另一件事**，故独立成函数而不进 accept 路径。

**验证**：新增 5 测试，其中 `paired_evidence_contradicts_vetoes_aggregate_improvement`
**钉死的正是本洞**：baseline 20 条 10 过（0.50）→ candidate 复用同名 20 条
其中 6 条回退、0 条新增（配对 `b=6, c=0`，p=0.03125），**再加 20 条未配对的
新增通过**把聚合拉到 0.60（delta **+0.10**）。⇒ 聚合说「变好了」，
配对说「回退 6、新增 0」⇒ 必须被拒。
`small_real_improvement_is_not_vetoed_by_pairing` 钉死反向（正向不被误拒）。

> ⚠️ **本测试第一版我自己写错了**：初版 baseline 20/20=1.0，
> candidate 27/33=0.818 ⇒ delta 是**负**的，前提不成立。
> Python 复算才发现并改正。教训见 §6。

---

## 3. ✅ 强化 2：语义内容泄漏键

**源**：`Joe-rq/ReJev` `src/data/render.py:38-46`
```python
def normalized(t): return " ".join(re.findall(r"\w+",
        unicodedata.normalize("NFKC", t).casefold()))
def statehash(s):  return sha256(normalized(text)).hexdigest()
```
该仓在**三个粒度**上查泄漏（`statehash` / `(source, group_id)` / `id`），
且在 split 时与 eval 时**各查一次**；`split_holdout.py:107-126` 另写
`holdout-manifest.json` 封存 sha256。

**接缝**：`crates/neotrix-audit/src/nt_identity.rs` 已有 `finding_key`，
但它**带 `path` 与 `category`** ⇒ 同一段代码换个路径就是不同 key ⇒
**泄漏检测会漏报**（最危险的失败方向）。全仓 grep：
`NFKC` 0 命中、`casefold` 0 命中 ⇒ **无 NFKC/casefold/word-token/sha256
组合的语义泄漏键**。

**已落地**（零 LLM、纯函数，符合本 crate 定位）：
- `normalize_content()` —— NFKC → casefold → 词切分 → 空格连接
  （`normalize_snippet` 的语义版，抗字符集与标点差异而非仅空白）。
- `content_leak_key()` —— `sha256(normalize_content(..))`。
- `same_content()` —— ⛔ **刻意不带 path**（与 `finding_key` 的区别写在函数文档里）。
- `detect_content_leak()` —— 跨两集合的泄漏键，**排序去重**，且
  **只报键不报原文**（泄漏报告本身不该再复制一遍泄漏的内容）。

**新增依赖**：`unicode-normalization = "0.1"`。
⚠️ 该 crate **已在 `Cargo.lock` 中**（作为传递依赖存在），故改为直接依赖
**不引入新的下载面** —— 这一点是选型时的硬判据（换机器/CI 仍需能拉到）。

**验证**：5 测试（含 2 条既有），含
`detect_content_leak_catches_a_masked_contamination` ——
污染品被**全角 + 表意空格 + 大小写**改写过，按字节比发现不了，语义键必须抓到，
且 `hits[0].len() == 64` 钉死「只报键」。
`content_key_is_sensitive_to_real_token_differences` 钉死反向：
**归一不能把不同的东西抹成同一个键**（那会制造假泄漏）。

---

## 4. 记录（未改代码，附「为何不做」）

### 4.1 cadcraft（MIT/Apache-2.0）
三个可直接抄的形状：
1. **`CommandSpec` 静态表 + `const fn` 构造器** ——
   同一份常量同时生成 dispatch 表 / 给 LLM 的 JSON schema / 菜单树 / 别名表，
   **零运行时开销、无 proc-macro**。⚠️ 其 `params: &'static str` 只是**文档字符串，
   从不校验**；我方若要可靠结构化输出须用 `#[derive(Deserialize)]` 参数结构体。
2. **`Arc::ptr_eq` 当「有没有变」的检测器** ——
   `let Arc::as_ptr` 比较替代 dirty flag，零成本。
   我方 `grep Arc::ptr_eq` **全仓 1 次且只在注释里**，`Arc::make_mut` **0 命中**
   ⇒ 我方 undo 是 O(n) 逆闭包重放，**无 O(1) 快照**。
3. **`after_command(s, before: &Arc<State>, ok: bool)` 钩子** ——
   三行集成，快照 `Arc` → 执行 → 调钩子。

⛔ **本轮不做**：cadcraft 的宿主是 egui 桌面 CAD，我方 `neotrix-gateway`
无渲染层；`Spine`（能力脊柱）目前**零消费者**，在其上补 schema 是给死模块加活。
且 `Layering` 门（`xtask/src/layers.rs`，读 `cargo metadata` 而非解析 `use`，
13 known 债务）我方已有 `check-layer-deps.sh`，**不是缺口**。

### 4.2 fsearch（MIT）
1. **DFS 连续布局 ⇒ 递归 scope 塌缩成两个整数**：
   `Some((idx.dir_start()[d], idx.dir_end()[d]))`，子树下标向上折叠。
2. **字符类 64-bit mask 预筛，且 mask 从算法反推** ——
   `fits()` 无分支且编码「或容一次拼写错误，但只有首字母可错」
   （`loose` / `start` 两个 bit 域）。**预筛的位布局是从匹配算法设计出来的**，
   不是事后贴的启发式。
3. **索引只选候选，磁盘提供真相** —— 内容 trigram 段里**一个字节正文都没有**，
   匹配每次从磁盘重读 ⇒ **陈旧在结构上不可能**。
4. **只持久化逻辑游标，不存变更日志** —— 56 字节 header 里的 `event_id` 同时
   兼任「owner→follower 交接信号」（`saved > ours`），多进程协调成本 = 一个
   `flock` + 一次 56 字节读，无 pidfile / 无 socket / 无心跳。

⛔ **本轮不做**：我方检索实测路径是 `l1_action/nt_core_bank/bank/rag_engine.rs`
的 `HybridRetriever`；`l4_emotion/nt_memory/hybrid_retrieval/`（BM25 + FusionEngine +
trigram VSA + bloom）**零生产消费者**，且 `EntityIndex` / `FusionEngine`
**与活路径同名不同物**（`l4_emotion/nt_memory/mod.rs:69-70` 自述）。
⇒ **在死栈上加预筛 = 制造第二个死栈**。
⚠️ 这是本轮最重要的**否证**：无脑按 fsearch 加预筛会加剧
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 的 P0「报 PASS 却不可能失败」。

### 4.3 ohmygame（Apache-2.0）
1. **开环批量 + 有界快照**：`act(actions[1..=20])` 顺序执行、**中间零观察**、
   末尾**恰好一次** `inspect`；快照硬上限（element 80 / log 30 / state 20000 字符
   带 `truncated` 标记）。
2. **schema 落盘 + 每次读校验 + 两级校验**（`draft` / `publish`，后者额外要求
   每个 signal 已连线、每个文件存在）。
3. ⛔ **秘密隔离靠「放置」而非「拒绝层」**：`rg redact|sanitize|scrub src/` **0 命中**。
   该仓内 runtime.md 自承「Pi 的 `cwd` **不是**操作系统安全边界，
   启用的 Pi 工具不需 OhMyGame 批准」⇒ 我方**不能**照抄这条，必须自己加
   真正的边界（scrubbed child env / 路径根 allowlist / 代理）。

### 4.4 litebox（MIT）
1. **marker 聚合 trait（零方法）+ 独立可选能力 subtrait + 关联类型** ——
   `trait Provider: ... {}` 空壳；实现方是 `impl Provider for LinuxUserland {}` 一行。
2. **「不支持」同时是默认方法体、错误变体、以及 syscall catch-all** ——
   加一个能力在**未实现的平台里成本为零**，能力**靠尝试**查询（无 `supports_x()`
   要同步）。
3. **安全边界靠类型参数化，模式开关留在 South** ——
   `trait ValidateAccess` 决定指针是否校验，**内核与用户态同一份二进制，
   无 cfg 无 feature**；再**用 CI 门（`x86_64-unknown-none` + 逐 crate 书面豁免）**
   强制「core 永不触碰 South」这条不变量。

我方现状（实测）：`trait Platform` **0 命中**；`PlatformError`
**无 `Unsupported` 变体**（不支持只能走**另一个**错误枚举的
`CapabilityError::UnsupportedInput`）；`#[non_exhaustive]` 全仓仅 2 个。
⛔ **本轮不做**：动 `nt_core_capability_types` 是**跨 L0/L1/L3 的接口面改动**，
须独立任务 + 序列化兼容验证，不该搭在一次外部吸收批次里。

### 4.5 envharness（Apache-2.0）
1. **env-stack 装饰器**：每层继承**同一个** ABC、只覆盖那一个轴、其余委托 `inner`；
   不变式是「**一层永远不知道自己上下有几层**」。
2. **`get_env_state` 必须只含数据**（原文：MUST NOT contain runtime handles）——
   因为它要跨进程边界。这是让「生成的代码」能跨界的硬约束。
3. **compile-before-boot + error-as-trace** ——
   畸形 mutation 的代价是一个 struct literal，不是拉一次容器。
4. ⛔ 我方 `RecipeStage{ inner, frequency_override, enabled }`（L5 self_iterating）
   已是**同一种形状**，但那是**认知 stage 轴**，不是 env 轴；
   `act(actions)` 批量入口与 data-only 状态投影**全仓 0 命中**。

### 4.6 Hyperagents（arXiv 2603.19461，CC BY 4.0）
核心：**元层修改过程本身可编辑**（metacognitive self-modification），
把 DGM 从「编码域内自改进」推到「任意可计算任务」，且**元层改进跨域迁移并累积**。
我方现状：L5 `EvolutionLoop` **活着**（`evolution_daemon` / `self_diagnose` /
`nt_core_self_test_integration` / `entry/consciousness` 消费），
`l6_meta/nt_core_self_constitution.rs:882 reload_constitution` 让规则**成为数据文件**。
⛔ 但 `l6_meta/evolution/evolution_loop/` 是**并行的死实现**
（`self_evolver.rs:71` 只比较 test_coverage/usage_count 并发出硬编码 C1→C2 晋升，
**只出计划从不执行**，模块外零消费者），且
`SelfEvolver` 在 `l6_meta/evolution/evolution_loop/self_evolver.rs:46` 与
`l5_cognition/nt_core/nt_consciousness_core/self_evolver.rs:16` **同名两份**。
⇒ 先裁决死活，再谈元层自改。

---

## 5. 已识别但**故意不做**（记 TODO 而非立洞）

| 项 | 源 | 理由 |
|---|---|---|
| cluster bootstrap（按 `group_id` 整簇重采样） | ReJev `jev_compare.py` | 我方 `case_id` 无 group 结构；先上 McNemar 已能覆盖「配对反向」。待有分组维度再取。 |
| 强约束解码（格式错误**不可能**发生） | ReJev `prefix_allowed_tokens_fn` | 我方 `constrained_decoding` / grammar-forced **0 命中**，但落地须依赖模型后端的 logits 约束能力，非纯 Rust 可完成。 |
| 三路合并（3-way merge） | ohmygame `mergeCanvasDocument` | 我方无可变共享文档写入路径（追加型账本冲突不存在）。 |
| LittleBit 全部量化技术 | CC BY-NC | ⛔ 非商用硬停（B10.4）。 |

---

## 6. 方法论教训（本轮新增）

1. **外部源的价值分布极度不均**。8 个源里改代码的只有 1 个（ReJev），
   但**否证**了 3 个「看起来像洞」的判断（fsearch 预筛落在死检索栈、
   cadcraft schema 落在零消费者的 `Spine`、ohmygame 秘密隔离其实没有拒绝层）。
   ⇒ 按 B10「化为已有」的判据，**先跑 `nt_topology` / `nt_locate` 取消费点证据，
   再决定要不要改** —— 顺序反了会制造第二个死栈。
2. **⛔ 我自己造的测试前提可以是错的**：`paired_evidence_contradicts` 初版
   baseline 20/20、candidate 27/33 ⇒ delta = **−0.18**，而测试断言 `delta > 0`。
   编译器不会告诉你「你的前提不成立」。**Python 复算 30 秒发现**，
   靠读代码读不出来。⇒ 构造「反常结论」的测试时，**先手算三行数字**。
3. **测试能被并发编译状态挡住**：本轮全程 5 次 `cargo check -p neotrix` 报
   `neotrix-neobot/src/nt_surface.rs` E0425/E0063/E0308，
   该文件 **untracked 且 mtime 一直在动**（10:55:17 → 10:57:25 → 11:01:01 → 11:04:57）
   ⇒ 他窗在写。**没碰它**（AGENTS.md §2：动手前先喊一声）。
   ⛔ **被挡时不要假装验证过了**：改为 (a) 用 `rustc` 独立跑我方算法
   （7 个手算值 + 对称性 + 单调性 + 值域，全 OK），(b) 改做**不依赖该 crate**
   的 `neotrix-audit`（独立通过 15 测试），(c) 轮询到他窗收敛后补跑
   `--lib` 全量（**13698 passed / 0 failed**）。⇒ 报「已验证」必须指明是哪一种。

---

## 7. 验证记录（2026-10-09）

| 门 | 值 |
|---|---|
| `cargo test -p neotrix --lib` | **13698 passed / 0 failed / 38 ignored** |
| `cargo test -p neotrix-audit` | **15 passed / 0 failed** |
| `python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src` | **rc=0，0 处**（改 `.rs` 后重跑，非沿用旧值） |
| `bash plugins/scripts/check-feature-gates.sh --quick` | **rc=0 PASS** |
| `cargo check -p neotrix-audit --all-targets` | 0 error |
| `nt_mem_gate.sh` | OPEN（起构建前） |


## 证据

- 落点：neotrix-core/src/l6_meta/nt_meta/nt_evolution_eval.rs:1
- 落点：crates/neotrix-audit/src/nt_identity.rs:1
- 落点：plugins/scripts/ops/nt_lock_audit.py:1
- 落点：plugins/scripts/check-feature-gates.sh:1
- 参考 https://github.com/neo-trixs/NeoTrix
