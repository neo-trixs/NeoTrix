# DSH 录制契约（R2 桥 parity 门的生产协议，2026-10-16）

> 定位：桥 parity 门“等料”的料是什么、长什么样、谁来产、放哪。
> 门框架正典：`nt_parity.rs`（尺子）+ `nt_parity_file.rs`（file 首扇真门，
> 夹具 `crates/neotrix-neobot/tests/fixtures/parity-file-door.json`，2026-10-13 真录制）。
> 本契约只定**格式与生产协议**，不断言任何未录制面的 parity（没料的门不开）。

## 1. 夹具位置与命名

- `crates/neotrix-neobot/tests/fixtures/parity-<surface>-door.json`（文本 JSON，
  禁二进制夹具 —— 二进制过期无声，文本可读；压缩往返在测试内现做，
  见 `nt_dsh_session` 真样本门先例）。
- 会话类回放：原始 `.zstd` 不进仓（大）；进仓的是**文本 JSONL 样本**
  （脱敏 cwd/secret 后）+ 期望报告（messages/orphans/model/policies 计数），
  测试内现压缩（`zstd::encode_all`，先例同上）。

## 2. file 类夹具 schema（首扇已定，后扇照抄）

```json
{
 "door": "<surface>-parity-v1",
 "recorded_at": "YYYY-MM-DD",
 "harness": "< standalone profile + capabilities commit，如 524b59e >",
 "seed_content": "<种子串>",
 "cases": [
   {"name": "<例名>", "op": "<操作>", "path": "<相对路径>",
    "recorded_body": {"ok": true, "content": "..."} }
 ]
}
```

- `recorded_body.ok=false` 时必须带 `error` 原串（错误形映射见各门 `dsh_shape`，
  `escap→refused` / 空→`malformed` / 其余→`error`；文案是契约一部分，漂移即红）。
- M4 反例最小集（每面必录，路线图 §5 禁令）：401/越界/超限/取消 + happy path。
  只录 happy path 的门按“感觉一致”论处，不开。

## 3. 会话类夹具 schema（R3 抽样用）

- 输入：文本 JSONL（`session.v4` 行格式，`nt_dsh_session` 文档 §格式 为准；
  未知 type 允许出现 —— 门断言 `unknown_counts` 原样透传，不吞）。
- 期望：`{messages, skipped_empty, skipped_roles, commands_paired,
  orphans{run,done}, policies, model, title_rule}`（`import_sessions` 的
  `SessionImport` 字段子集；标题规则只断来源不逐字钉全文）。
- 抽样律（路线图 §5）：最近 N + 最长 N + 随机 N；N 由 DSH lane 按料量定，门读 manifest。

## 4. 生产协议（DSH lane 侧）

1. 录制只 tap 现有审计/Harness 日志（nangate），**不侵入 DSH 源码**。
2. 每次录制带 `harness` pin（profile + capabilities commit）；DSH 侧升级 ⇒ 重录，
   旧夹具改名归档（`parity-<surface>-door.<date>.json`），不覆盖 —— 覆盖即销毁基线。
3. 录制 PR 只加 `tests/fixtures/` 文件 + 门期望行；**不动门逻辑**（改录制体等于改尺子，
   见 `nt_parity_file.rs` 形状纪律）。
4. 脱敏：cwd/secret/绝对路径进仓前替换（`nt_dsh_session` 测试 `SAMPLE_5` 的
   `/PLACEHOLDER` 即范例）；泄露嫌疑行（如 DSH 缺文件串带 jail 绝对路径）随料附注，
   不在本门改。

## 5. 本窗已交付 / 待料（诚实分区）

- ✅ 已交付：file 首扇真门（真录制 2026-10-13）；会话 import 往返门（合成夹具，
  格式与真样本一字对齐，`nt_dsh_import` 四门）。
- ✅ 2026-10-16 路线变更：DSH 文件桥（`dsh_file_read/write` 经 Harness 能力端点）
  **整条替换为本地直读**（`NEOBOT_DSH_HOME` + `nt_workspace::{read_text,write_text}`，
  jail/预算同律；`nt_dsh_capability` 模块删除）。此后桥 parity 门不再立项 ——
  对比对象（Harness 端点行为）已无生产消费者；等价性由重建门担保
  （未设根/越界/缺文件/超限/往返，见 `nt_agent.rs` DSH 门）。
  本契约第 2–4 节仍管 file 首扇与会话抽样的录制格式。
