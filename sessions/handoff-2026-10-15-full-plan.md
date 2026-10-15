# 完整剩余任务执行方案 + 长久进化思路（2026-10-15 第四窗，全权负责）

> 本件是执行方案本身：每项带现状实测、判据、精确命令、归属。能落地的已落地；
> 被阻塞的给出阻塞点 + 解阻塞配方 + 属主；需共识的给出 diff 草案不强推。

## 一、执行总览（7 项 TODO 状态）

| # | 任务 | 状态 | 落点 |
|---|---|---|---|
| 1 | 摸底实际代码现状 | ✅ 完成 | 本节 §二 |
| 2 | FOLLOWUP E1–E4 终态回填 | ✅ 落地 | `docs/.../FOLLOWUP-...-capability-smelt.md` §终态回填（未提交，见 §五） |
| 3 | 门禁复验 tier1 全绿 | ✅ 全绿 | §二实测表 |
| 4 | 真机拦码语料 + 配方 | ✅ 语料就绪，运行待 cargo 绿 | `/tmp/nt-intercept-sample/crawl_queue.jsonl`（2 行四键，形状自验通过）+ §三配方 |
| 5 | E0609 + hub 解阻塞配方 | ✅ 配方完成，交属主（不碰他人 WIP） | §四 |
| 6 | 长久进化事项落账 | ✅ 本件 §六（5 项，每项带触发条件与验收） | — |
| 7 | 收口报告 | 本件即报告 | — |

## 二、现状实测（2026-10-15 10:0x，提交态）

| 门 | 结果 |
|---|---|
| `nt_find --audit` | 88 tasks 全部存在 ✅ |
| `nt_gate_coverage.py` | **PASS**（50 门：接 23 / 豁免 27） |
| `nt_scan_surface.py` | 22/22 ✅ |
| `check-crystal-plugins/layer/naming/lock/truth` | clean / PASS / 无回归 / 0 可疑 / DONE |
| `check-merge-ready.sh --light/--selftest` | PASS / PASS |
| `cargo`（tier2 / feature矩阵 / crystal单测） | 🔴 红，**他人 `.rs` 破损**（§四），本窗零 `.rs` 改动 |

他窗活跃（10 分钟内）：`nt_capability_hub.rs`（10:01，编辑中，勿碰）、
`nt_shield/.../http_proxy.rs`（勿碰）。`nt_core.rs` WIP 两日无主（10-13），
同属 neobot 属主域，仍不碰（见 §四配方）。

## 三、被阻塞项的精确配方（cargo 绿后按序执行）

### R1 · 真机拦码样本（P1 证据升级）

语料已就绪：`/tmp/nt-intercept-sample/crawl_queue.jsonl`
（code 域 1 行要求 ```rust 围栏 + math 域 1 行无代码，四键形状已自验）。

```sh
cargo build -p neotrix --bin nt-crystal-smelter   # 前置：§四解阻塞后
rm -rf /tmp/nt-r1-home && mkdir -p /tmp/nt-r1-home/.neotrix
cp /tmp/nt-intercept-sample/crawl_queue.jsonl /tmp/nt-r1-home/.neotrix/
HOME=/tmp/nt-r1-home ./target/debug/nt-crystal-smelter \
  --batch 2 --cycles 1 --max-rounds 2 --timeout-secs 90 \
  --verify --verify-timeout-secs 20 2>&1 | tail -n 4
```

判据（注意 §假象⑤教训：**不看 `converged`**，看配对信号）：
- code 行若被校验拦截 ⇒ `successes` 不涨 + `reflux_queued` 涨（对照 P0-1 测试
  `test_smelter_verifier_failure_blocks_success_record` 的配对写法）；
- math 行（无围栏）必走 SKIP ⇒ 两者行为差即证明"校验器在生产路径上活着"。
- 若 LLM 没吐围栏 ⇒ 全 SKIP，这是**观测有效**（计数器 0 如实），不是失败；
  换 prompt 重跑即可，不改码。

### R2 · E0609 + hub 解阻塞（交 neobot 属主，本窗不碰）

1. `crates/neotrix-neobot/src/nt_http_engine.rs:572` 引 `info.plugins_dispatchable`，
   但 HEAD 的 `CapabilitiesInfo`（`nt_core.rs:80`）无此字段 ⇒ E0609（`ba1ba6327` 引入，
   干净 worktree 复现确认 HEAD 即红）。
   - 解法：落地 `nt_core.rs` 的 WIP（两日无主，+114 行：`plugins`/`plugins_dispatchable`
     字段＋`field_str_array` 嵌套优先解析＋回归测试），与消费侧注释意图一致。
   - 变体（若属主另有设计）：改消费侧不用该字段，但必须同步改 572 行注释
     （注释写死"必须 L 并进来"，删逻辑不改注释 = 造假）。
2. `crates/neotrix-neobot/src/nt_capability_hub.rs:796` 多余 `}`（属主 10:01 编辑中，
   收工后自愈或按其 WIP 落地）。
3. 恢复后跑：`cargo test -p neotrix --lib nt_crystal`（期望 399/0 回归）＋
   `bash plugins/scripts/check-feature-gates.sh --quick`（期望 PASS）＋
   `bash plugins/scripts/check-merge-ready.sh` full（含 tier2）＋ R1。

## 四、E2 改判关闭（已执行：FOLLOWUP 回填）

`ABSORPTION-LANGGRAPH-SUPERVISOR-2026-10-14.md` 八机制逐点接地、零缺口、
MIT 链完整、零码改。规则驱动 vs LLM 驱动是产品决策。结论：**结项非落地**，
第二源边际收益≈0；未来编排缺口出现时按缺口选源（缺口驱动，非凑 URL 驱动）。

## 五、本窗改动（待提交）

- `docs/architecture/FOLLOWUP-TASKS-2026-10-14-capability-smelt.md`：只增
  §终态回填（E1–E4 关闭 + 提交哈希 + 复跑命令），原文 63 行零改动（R-P16 已重读）。
- `/tmp/nt-intercept-sample/crawl_queue.jsonl`：scratch 语料，不进仓。

## 六、长久进化思路（5 项，每项带触发条件，不满足则不动）

### L1 · 解耦 crystal 测试与 neobot 构建（触发：再被 bot 破损挡住一次）

现状：`neotrix-core/Cargo.toml:115` 依赖 `neotrix-neobot` ⇒ `cargo test -p neotrix
--lib nt_crystal` 也要先编 bot。本窗 P0-1 回归因此跑不了。
进化：bot 依赖改为 optional（`--features` 门控）或把 `NtModelCliAsk` 集成测试
移到 `--features integration`。验收：删光 neobot 后 `cargo test -p neotrix --lib`
仍全绿。代价：结构性改动（`cargo clean && cargo build` 跑两遍）＋属主评审。
**本窗不动**：影响全窗构建，需共识。

### L2 · 仓库根发现改标记式（触发：再搬一次目录）

现状：6+ 门脚本硬编码 `dirname×4`（注释已留"再搬还会坏"）。进化：共用
`nt_repo_root.py`（向上找 `Cargo.toml` + `.neotrix/` 双标记）＋ selftest 断言
所有门都用它。验收：搬 `plugins/scripts/ops/` 到别处后全部门自检仍过。
**本窗不动**：守护已在（merge-ready 每次跑这些门），收益/风险比不够。

### L3 · KNOWN_ROOTS 退役顶层清理（触发：下一次"长得像面"误报）

现状：`apps/scripts/skills/src-tauri` 仍在列，顶层已无此四目录。进化：
从 `git ls-files` 推导顶层目录，或搬迁时同步剪。验收：`nt_mapgen` area 标签类
新增不再误报。**本窗不动**：PROSE 通道已覆盖已知 3 条。

### L4 · naming 口径收敛到 mod 声明（触发：有人要清 1533 债时）

现状：文件级计数 1533（含 `add_only_writes/` 等深层嵌套文件），与"模块名"
规则字面不完全同义。进化：以 `mod.rs` 声明的模块名为 scope（`truth-surface`
已走 `mod.rs`，可复用遍历）。验收：基线在干净检出重测后单调下降。
**本窗不动**：棘轮绿，无回归即合规。

### L5 · tier2 状态三分（触发：下一次"树红但不是我的红"）

现状：merge-ready tier2 只有 PASS/RED；树被他人改红时，开发者分不清
"我的改动坏了"还是"树本来就红"。进化：tier2 先 `git stash`-free 检测——
比较 `HEAD` 干净 worktree 与当前树的 tier2 结果，输出 PASS / RED-mine /
RED-tree 三态。验收：本窗 §二场景下输出 RED-tree 且指名文件。
**本窗不动**：需 worktree 编排 + cargo 双跑，成本高；先用 handoff 文字版顶着。

## 七、收工自查

- [x] 他窗活跃文件（hub 10:01 / http_proxy）零触碰；`nt_core.rs` 两日 WIP 不代提交
- [x] FOLLOWUP 只增 §终态回填，原文逐行重读无改动
- [x] 语料放 `/tmp` scratch，不进仓；生产 `~/.neotrix` 零污染
- [x] 提交哈希全部 `git log --oneline -1` 核实存在才写进文档
- [x] cargo 红的归属用干净 worktree + `git log -S` 双证，非推断
