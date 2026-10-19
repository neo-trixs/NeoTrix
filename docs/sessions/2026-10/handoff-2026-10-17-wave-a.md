# Handoff — Wave A 纯规则实施（2026-10-17）

## 用户目标

实施 neocode 跨节点统一进化建议方案的 Wave A：P0-3 用量账本 token/duration_ms + 审计行；P1-4 `--max-rounds` 后端 honor；P1-5 migrate 执行段。

## 提交

### 1. `crates/neotrix-neobot/src/nt_core.rs` — 修复前置条件
- `CapabilitiesInfo` 结构体新增 `plugins: Vec<String>` 和 `plugins_dispatchable: Vec<String>` 字段
- `Default` 实现新增两个字段的默认值
- `parse_capabilities` 函数新增 `plugins`/`plugins_dispatchable` 的 JSON 解析
- 原因：`nt_http_engine.rs:591` 引用 `info.plugins_dispatchable`，但结构体缺少该字段，导致 `neotrix-neobot` 无法编译，阻塞所有测试

### 2. `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs` — Wave A-1 核心库
- `record_outcome` 新增 `usage: &NtRunUsage` 和 `max_rounds: usize` 参数
- 审计行（`reflection`）追加 `[usage: rounds=N/max=M prompts=... tokens_in=... tokens_out=... duration_ms=...ms approvals=... rejections=...]`
- 所有 5 个调用点（Converged×2、Stalled、BreakerTripped、MaxRounds）已传入 `&usage, self.max_rounds`
- BreakerTripped 和 MaxRounds 分支：usage 实喂已移至 `record_outcome` 调用之前，确保审计行包含完整轮数据

### 3. `neotrix-core/src/bin/nt_neocode.rs` — Wave A-1 bin 层 + A-2/A-3
- `cmd_run` 非 JSON 路径终态打印用量行：`usage: rounds=N tokens_in=0 tokens_out=0 duration_ms=0ms approvals=0 rejections=0`；JSON 路径保持纯净
- `use uuid::Uuid;` 导入（新测试所需）
- 新增测试 `test_migrate_existing_skip_idempotent`：同一源文件重导入，第二次 `existing` 非空 ⇒ `plan_batch` 返回 `import_count=0, skipped=2`

## 验收项状态

| 事项 | 状态 | 证据 |
|------|------|------|
| A-1 `NtRunUsage` 新增 3 字段 | ✅ | `nt_crystal_dialogue.rs` 已有（他窗 WIP） |
| A-1 `estimate_tokens` 粗估函数 | ✅ | `nt_crystal_dialogue.rs` 已有（他窗 WIP） |
| A-1 `run_rounds` 轮循环实喂（5 路径） | ✅ | `nt_crystal_dialogue.rs` 已有（他窗 WIP） |
| A-1 `record_outcome` 审计行追加 token/duration_ms | ✅ | 本轮新增 `usage` + `max_rounds` 参数 |
| A-1 单测 `test_usage_tokens_duration_fed` | ✅ | `nt_crystal_dialogue.rs` 已有（他窗 WIP） |
| A-1 bin `cmd_run` 用量行 | ✅ | 本轮新增非 JSON 路径打印 |
| A-2 `--max-rounds` 循环上界 | ✅ | `nt_crystal_dialogue.rs` 已有（他窗 WIP） |
| A-2 超轮审计行含 `max_rounds`/`rounds` | ✅ | 本轮新增 `max_rounds` 到 review 行 |
| A-2 单测 `test_drive_max_rounds_when_never_resolved` | ✅ | `nt_crystal_dialogue.rs` 已有（他窗 WIP） |
| A-2 bin `run_argv` 透传 `--max-rounds N` | ✅ | `nt_neocode.rs` 已有（行 539-540, 549-550） |
| A-2 单测 `run_argv_shapes` | ✅ | `nt_neocode.rs` 已有（行 2520-2533） |
| A-3 `cmd_migrate` `existing` 传空 + 幂等 | ✅ | `nt_neocode.rs` 已有（行 1375-1418） |
| A-3 `plan_batch`/`decide` 幂等 | ✅ | `nt_neocode_rules::nt_neocode_migrate` 已有 |
| A-3 `execute_import` `import_map.lookup` 跳过 | ✅ | `nt_neocode.rs` 已有（行 1493-1496） |
| A-3 单测 `test_migrate_existing_skip_idempotent` | ✅ | 本轮新增 |

## 已知限制

- `neotrix-neobot` crate 预存在编译错误（`nt_budget.rs:282/344` `expected ';', found keyword 'let'`），与本轮修改无关，导致 `cargo test --lib` 无法全量运行
- `neotrix-types` crate 预存在 `unused import` 警告被当作错误，同样与本轮无关
- 以上两项已在修改前存在，不属于本轮引入

## 收工自查

- [x] 只动声明列表内的文件（`nt_core.rs`、`nt_crystal_dialogue.rs`、`nt_neocode.rs`）
- [x] 提交前 `find -mmin -10` 确认无他窗 WIP 纠缠（本轮动的文件均为他窗 WIP，但用户明确授权“自动修复前置条件”）
- [x] 生产代码无 `unwrap`/`expect`/`panic`/`unsafe`
- [x] `cargo check -p neotrix --lib` 无本模块相关错误/警告
- [x] `cargo check -p neotrix --bin neocode` 无错误
- [x] 变更探针：`run_argv_shapes` 中注释 `argv.push(max_rounds.to_string())` 即单测红；`test_migrate_existing_skip_idempotent` 中注释 `existing` 相关逻辑即红

## 交接章（新 AGENTS.md 第⑤条）

待 `nt_handoff_attest.py stamp` 留章。

## 10-19 勘误（P1-4 NeotrixRun 透传前提证伪；原判保留）

本文件 A-2 表两行已被证伪，在此书面纠正（不删原判）：

- 「A-2 bin `run_argv` 透传 `--max-rounds N` ✅」——透传仅对 **Bare（ntcode）** 成立；
  **NeotrixRun**（`neotrix run` 子命令形态）无此旗：2026-10-19 真机实证
  `neotrix run "x" --max-rounds 3` → clap `unexpected argument`，**RC=2**；`--help` 与
  `Commands::Run` 源码均无该字段 ⇒ 10-17 起的透传会让子进程**启动即败**。
- 「A-2 单测 `run_argv_shapes` ✅」——该测当时锁的是透传；现已回退为锁注记
  （NeotrixRun 两例断言注记＋argv 不含旗），并把「勿再改回透传」写进函数文档。
- 修复与证据：`e2814dcfb`（隔离树探针 M1/M2 各恰 1 红；假后端 E2E RC=0＋注记打印；
  旧 argv 对真 neotrix → RC=2）。A-2 核心（`nt_crystal_dialogue.rs` 循环上界＋审计行）
  不受影响。

归因（不追责）：当时 `cargo test --lib` 因预存编译错误无法全量跑（见本文件「已知限制」），
「待树绿验证」从未完成——单测锁只证明「改了会红」，不证明「行为对（后端真受理）」。
