# 交接 — 审查发现 1→4 修复（2026-10-26）

## 任务
按用户指令「按 1 → 2 → 3 → 4 的顺序修掉」，修复上一轮 code review 的 4 条发现。
继承窗已完成发现 1 的代码改动但未验证；本窗验证 + 补齐 2/3/4 + 提交 + 收工。

## 改动清单（已提交）

### 发现 1 — [P1] `absorb_causal_rules` 误判推理产出（commit 2d7de7401）
- 根因：`MemoryType::Causal` 有第二个生产者 `consciousness.reason()`（域 `reasoning`，content 形如「演绎(xxx)：由A可得，B成立」）。原桥接只按 type 过滤 ⇒ `AwakenBudget::full()` 下每轮 ~200 条推理记忆全判 `causal_malformed` 且跨轮累积，`causal_malformed` 字段失去可审计意义。
- 修法：`nt_db_awakening.rs` 新增 `pub const CAUSAL_RULE_DOMAIN = "causal_rule"` 作为唯一真源，`ingest_causal` 两处字符串字面量换成它；`engine.rs` 的 `absorb_causal_rules` 在 type 过滤之后再按 `mem.domain != CAUSAL_RULE_DOMAIN` 窄化。
- 验证：`cargo test -p neotrix --lib test_knowledge_db_causal_rules_reach_patterns` → 1 passed（断言 `rep3.causal_absorbed == 0` 且 reasoning 记忆仍在意识中）。

### 发现 2 — [P2] 四种前缀 id 撞号（commit 2d7de7401）
- 根因：`KC-`/`FP-`/`KB-`/`FUSED-` 都用 `patterns.len()+1` 编号，各自从 1 起算 ⇒ 跨前缀撞 id，污染 `nt_crystal_reasoning.rs:127` 的 `provenance: format!("Causal:{}", p.id)` 溯源。目前 `MoltApply` 不动 patterns 故不炸，属潜在缺陷。
- 修法：`knowledge.rs::add_pattern` 内做 id 唯一化（同 id 已存在则追加 `-2`/`-3`/… 后缀），一条改动覆盖全部调用点。`add_pattern` 是 pub API，已配测试 `test_knowledge_add_pattern_dedups_id`。
- 变异证据：临时置 `if false && ...` 守卫 ⇒ 测试变红 ⇒ 还原。门判据成立。

### 发现 3 — [P2] `nt_neocode_session_core` 零消费者文档失真（commit ce7ec6a46）
- 根因：`crates/nt-neocode-rules/src/lib.rs` 称「四个子模块全部被 nt_neocode.rs 调用」，但 `nt_neocode_session_core` 当前零生产消费者（2026-10-26 用 `rg` 在 `bin/nt_neocode.rs` 与 `crates/neotrix-neobot/src/` 命中 0；那两处 `SessionEvent` 是 crawl 模块的同名类型，无关）。它只被本 crate 单测消费（14 条）。`ABSORPTION-OPENCODE-SESSION-CORE-2026-10-25.md` §5 与 `TODO.yml` 的 `absorb-opencode` 已诚实登记「执行面三项待接线」。
- 修法：纯文档修正，把「已接 CLI」改为「零生产消费者 + 执行面接线见吸收文档 §5」。不改代码。

### 发现 4 — [P2] `deliver_inbox` 隐式依赖容器字典序（commit ce7ec6a46）
- 根因：`deliver_inbox` 用迭代器 `next()` 取两次判「唯一匹配」，行为正确但隐式依赖 `BTreeMap` 字典序 + 「恰好取两个」这一容器语义。容器换 `HashMap` 或过滤条件扩充时会悄悄退化。
- 修法：显式 `let matches: Vec<String> = ...collect(); let [session_id] = matches.as_slice() else { return None };`。行为不变。
- 验证：`cargo test -p nt-neocode-rules --lib` → 514 passed（session_core 14 条全绿，含 `same_inbox_id_in_different_sessions_does_not_cross_talk` 歧义返 `None`）。

## 验证汇总
- `cargo test -p neotrix --lib test_knowledge_db_causal_rules_reach_patterns` → 1 passed（发现 1）
- `cargo test -p neotrix --lib test_knowledge_add_pattern` → 2 passed（发现 2 新测试 + 原有）
- `cargo test -p neotrix --lib nt_crystal` → 824 passed / 1 failed（失败是我测试断言写反，`retain` 是保留而非删除，已修后重跑 2 passed）
- `cargo test -p nt-neocode-rules --lib` → 514 passed（发现 3/4）
- `python3 plugins/scripts/ops/nt_lock_audit.py` → 可疑 0 处
- 变异证据（发现 2）：去掉 `add_pattern` 唯一化守卫 ⇒ 测试变红 ⇒ 已还原

## 提交（安全提交三步 · 临时索引 · 共享 index 已复位）
- `2d7de7401` fix(crystal_core): 因果规则桥接按域窄化 + add_pattern id 唯一化（发现 1+2，5 文件）
- `ce7ec6a46` fix(nt-neocode-rules): session_core 零消费者如实登记 + deliver_inbox 显式唯一匹配（发现 3+4，2 文件）
- `git log -S` 自查：两个特征串均只落在我方 commit，无夹带/反向污染。

## 收工自查（§8）
- [x] 改动全部提交（7 文件，2 commit），无代码遗留工作树
- [x] 共享 index 未被扰动（提交后已复位我方文件条目）
- [x] `nt_lock_audit.py` 0 可疑（本次无 .rs 锁问题）
- [x] 变异证据自证（发现 2 守卫失效见红）
- [x] 主树其余 60 处未提交均为他窗 WIP，非本窗改动，未触碰

## 遗留 / 后续
- 发现 3 的 `nt_neocode_session_core` 执行面接线仍待建（见 `ABSORPTION-OPENCODE-SESSION-CORE-2026-10-25.md` §5 + `TODO.yml:absorb-opencode`）——属既有登记项，非本批引入。
- 全局审计存量（`dead 1287` + `file_local 6313`）为长期棘轮，按用户最新指令已纳入目标范围，本次未展开（聚焦 4 条审查发现）。
