# 交接 — 审查发现 1→4 修复完成（2026-10-26）

## 任务
按用户指令「按 1 → 2 → 3 → 4 的顺序修掉」，修复上一轮 code review 的 4 条发现。继承窗：发现 1 代码已落但测试被他窗 cargo（/tmp/neotrix-verify-agentloop-20261026，l1_action::nt_act::agent_loop）占锁阻塞，未验证；发现 2/3/4 未落地。本窗完成 1→4 顺序验证 + 提交。

## 结果：4 条发现全部落地并验证（均已入 HEAD）

| 发现 | 内容 | 优先级 | 落点 commit | 验证 |
|------|------|--------|-------------|------|
| 1 | `absorb_causal_rules` 只按 `MemoryType::Causal` 过滤，误把 `consciousness.reason()` 的 reasoning 域推理结论也判成因果规则，`causal_malformed` 跨轮累积失去可审计意义 | P1 | `2d7de7401` | `test_knowledge_db_causal_rules_reach_patterns` 27 passed（含新窄化证据：rep3.causal_absorbed==0，reasoning 记忆仍在意识中） |
| 2 | `KC-/FP-/KB-/FUSED-` 四种前缀都用 `patterns.len()+1`，跨前缀撞 id，污染 `nt_crystal_reasoning.rs:127` 的 `provenance: Causal:<id>` 溯源；`add_pattern` 是唯一收口 | P2 | `2d7de7401` | `test_knowledge_add_pattern_dedups_id`（同 id 追加 -2/-3/-4；变异证据：去掉唯一化守卫 → 测试变红 ⇒ 已还原） |
| 3 | `crates/nt-neocode-rules/src/lib.rs` 称「四个子模块全部被 nt_neocode.rs 调用」，但 `nt_neocode_session_core` 零生产消费者（rg 0，trusted=True；那两处 SessionEvent 是 crawl 模块同名类型，无关） | P2 | `ce7ec6a46` | 纯文档修正，如实登记零消费者 + 指向 `ABSORPTION-OPENCODE-SESSION-CORE-2026-10-25.md` §5，不改代码 |
| 4 | `deliver_inbox` 用迭代器 `next()` 取两次取巧判唯一匹配，隐式依赖 `BTreeMap` 字典序 | P2 | `ce7ec6a46` | 改为 `let [session_id] = matches.as_slice() else { return None }`；`nt-neocode-rules` 514 passed（session_core 14 条全绿） |

## 提交与归属（安全提交三步，共享 index 未扰动）
- `2d7de7401` fix(crystal_core): 因果规则桥接按域窄化 + add_pattern id 唯一化（发现 1+2，5 文件）
- `ce7ec6a46` fix(nt-neocode-rules): session_core 零消费者如实登记 + deliver_inbox 显式唯一匹配（发现 3+4，2 文件）
- `git log -S` 自查：`CAUSAL_RULE_DOMAIN`、`let [session_id] = matches.as_slice`、`let base = pattern.id.clone`、`零生产消费者` 均只落在上述 commit，无夹带/反向污染。

## 门禁自查
- `cargo test -p neotrix --lib test_knowledge_` → 27 passed
- `cargo test -p nt-neocode-rules --lib` → 514 passed
- `nt_lock_audit.py` → 可疑 0 处
- 生产代码无 `unwrap`/`expect`/`panic!`；`#![forbid(unsafe_code)]` 保持
- 变异证据（发现 2）：守卫失效见红后已还原，探针未滞留工作树

## 他窗 WIP（未触碰，按共享工作树纪律）
- ` M neotrix-core/src/l1_action/nt_act/agent_loop/auditor.rs` —— 他窗 style 清理（HEAD 已有 `style(agent_loop): drop unused imports in auditor`），本窗未改
- 空文件 `0` —— 异常产物，非本窗，未删除
- 主树其余未提交改动均为他窗 WIP，未触碰

## 下一步（用户已指「先做 2」）
处置 pending-review 档真死：已按「纯独立 pub fn + 无字段耦合 + 无 trait/facade 依赖」批判据删除 5 条（`test_file_count`/`name_cn`/`parse_default`/`intention_from_string`/`global_agent_map` + 静态），commit `223c08afd`+`31bdb592b`+`07a334b60`；pending-review 208→203，deleted 3→8。余 203 条继续逐条开码。

## 收工自查（§8）
- [x] 4 条发现全部修复并验证入 HEAD
- [x] 代码+测试全绿，门禁 0 可疑
- [x] 共享 index 未被扰动（安全提交三步已执行）
- [x] 未触碰他窗 WIP（auditor.rs / 文件 0 / 主树其余未提交改动）
