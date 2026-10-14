# Handoff — E3 P1 代码校验闭环接线（2026-10-14 深夜）

## 1. 本窗完成

`NtCodeVerify` trait + `extract_code_block` 纯函数 + 串行/并行双路径 dispatch
接线。校验失败记 `failed`（`"{lang} 校验失败：{err}"`）→ 既有 `follow_ups`
产出「重试子任务」→ 本窗回流队列回炉，闭环成立。

**默认零行为变更**：`verifier=None` 时 `new()` 构造与从前逐字一致，
既有 28 个 task_fusion 测试一字未改全绿。

## 2. 验证证据

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib nt_crystal_task_fusion` | **28 passed / 0 failed**（含 6 条新增：围栏抽取/默认零行为/失败重试/无语言跳过/通过保留/并行失败重试） |
| `cargo test -p neotrix --lib nt_crystal_core` | **387 passed / 0 failed / 7 ignored** |
| `check-crystal-plugins.sh --strict` | G1-G3 全 clean |
| `nt_lock_audit.py` | 0 可疑 |

测量台：`/tmp/nt-verify3`（HEAD + 我 2 文件 + 他窗只读修补），
主树当时被 `nt_agent.rs:7069` 未闭合分隔符（他窗编辑中间态）挡住。

## 3. 关键设计取舍（写明防后人踩）

1. **Arc 而非 Rc**：并行 `thread::scope` 要求 `Send + Sync`，Rc 编译不过。
   首版写 Rc 已改（编译证据在案）。
2. **无语言标记不校验**：围栏 ``` 无 info ⇒ 跳过而非判失败（缺信息≠证伪，
   R-SCAN 纪律）。同理无围栏直接跳过。
3. **失败不入 answers**：不进共识池，`follow_ups` 走既有重试语义，
   不新增第二个重试机制。
4. **`extract_code_block` 返回 `(lang, String)` 而非借用切片**：返回
   `join()` 临时值会触发 E0515（首版编译红）。

## 4. 未做（下一步）

- **P2 执行面**：rust/python 沙箱实现（wasmtime `agent-sandbox` 或
  `run_with_timeout`），需 shield 评审——威胁模型见
  `docs/architecture/DESIGN-code-verify-loop-2026-10-14.md` §3。
- **P3 生产接线**：smelter 默认注入校验器。
- **E4 DPO 接线**：未动（与 P1 同窗可做，需 cargo 空闲窗口）。

## 5. 他窗现场（零触碰）

`nt_agent.rs` 编辑中间态（未闭合分隔符）、`nt_approval.rs` 编辑中间态、
`neobot.rs` OTel 反向依赖（已提交）。三者均只读同步入验证树，未改一字。
