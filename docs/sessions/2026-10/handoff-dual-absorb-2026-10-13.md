# Handoff 双源熔炼双开（rtk + answer-me-with-html）

## 1. 会话标识

- 窗口：openhands 主会话（双开：A路rtk + B路html）
- 分支：`feat/multi-agent-absorb-2026-10-08`（提交 `24c393b95` 在此分支）
- 交接时间：2026-10-13

## 2. 目标（一句话）

并行熔炼 `rtk-ai/rtk` 与 `QingYunA/answer-me-with-html`，A路语义过滤进 `nt_output_distill`，B路解释器进 `nt_io_multimodal_transform`，同会话接线可用。

## 3. 已完成

- [x] 四源熔炼报告（agentusecases.ai / animate / duckdb-objfs / moli）→ 已报用户，裁决表：moli-P1政策 / animate-Tier2 / agentusecases-数据 / duckdb-design-only
- [x] B路落地并提交 `24c393b95`：新建 `neotrix-core/src/l1_action/nt_io/nt_io_multimodal_transform/nt_html_explainer.rs`（347行：草稿模型+Flow/Sequence/Table/Code/Callout+STE warn+单HTML组装）+ `mod.rs` 2行注册；6/6单测绿（`rustc --test`单编）
- [x] A路零写入避让：`nt_output_distill.rs` 他窗持续占用（532→687行，+364，他窗R4/R5已落），本轨R4–R7未写；`cargo test -p neotrix-neobot --lib nt_output_distill` 14/14绿已验证
- [x] 附带证伪：任务书称R2有 `|| true` 死门，实测无（干净 `if !tool.contains("diff")`），免修
- [x] P3语料：`/tmp/p3-usecase-corpus.md`（20条）+ `/tmp/p3-usecase-corpus.sql`（sqlite3验证3/3）
- [x] 报告：`/tmp/trackA-rtk.md`（99行）+ `/tmp/trackB-html.md`（63行）

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `neotrix-core/.../nt_io_multimodal_transform/nt_html_explainer.rs` | 新建347行，已提交 `24c393b95` | ✅ 已提交 |
| `neotrix-core/.../nt_io_multimodal_transform/mod.rs` | +2行注册，已提交 `24c393b95` | ✅ 已提交 |
| `crates/neotrix-neobot/src/nt_output_distill.rs` | 他窗WIP（+364），本会话零写入 | ⛔ 非本会话，勿碰 |

## 5. 下一步（按优先级排序）

1. A路R4–R7：待 `find nt_output_distill.rs -mmin -10` 空闲后，与他窗对齐R4/R5编号+语义（本轨R4 cargo-failures-only vs 他窗R5通用test-failures-only重叠），再实施pytest分组/git-log单行/docker压列（各1命中/未命中单测+1组合预算单测）
2. B路全树补验：他窗 `BackendKind::require/uses_real_layout` 7 errors修复后，跑 `cargo test -p neotrix --lib nt_html_explainer`
3. er/timeline/video组件、STE strict、always-on → 路线图（design-only，不强接）

## 6. 阻塞点

- A路：同文件他窗占用（11:53→12:04连续改写，亲见broken中间态已恢复）→ 等空闲+对齐
- B路全树验证：他窗P1 `nt_io_browser_engine` 中间态（调用方已加，方法未落）→ 7 errors记名不修，等他窗合入

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git show --stat HEAD` 核对（HEAD应为 `24c393b95`）
- 禁止事项：不要动 `nt_output_distill.rs`（他窗领地）；不要跑 `--all-targets` 全量构建（并行构建禁令+本机内存紧）；不要 `git clean -fd`（未跟踪文件有他窗产物）
- 风险提示：主树137处未提交全系他窗WIP；`git commit` 一律 `--only` 显式路径

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `nt_worktree_gate.sh check` exit code：`0`
- 主树137处未提交 = 他窗WIP（本会话改动已提交，无残留）；3 worktree（evo/merge-b/nt-v2）均非本会话新建，带未提交0个、近3h改动0个

| worktree | 用途 | 去向 |
|---|---|---|
| 无（本会话未新建） | — | 不适用，无需prune；禁止手删他人目录 |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向（勾一个） |
|---|---|---|
| `nt_html_explainer.rs`（新建）+ `mod.rs`（+2） | B路解释器 | ☑ `git add` 已提交（`24c393b95`，349 insertions，自查仅2文件） ☐ patch ☐ 弃用 |
| `nt_output_distill.rs`（他窗+364） | 他窗R4/R5 | ☐ 提交 ☐ patch ☑ 明确不动（非本会话归属） |
| 其余135处主树改动 | 他窗WIP | ☑ 明确不动（提交时 `--only` 限定本轨2路径，已用 `log -S` 自查无夹带） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：`0`
- 提交前是否跑过 `cargo xl` / `cargo check`：☑ 是（`cargo test -p neotrix-neobot --lib nt_output_distill` 14/14；B路 `rustc --test` 6/6；全树check他窗7 errors记名未修）
- 门红归因：全树7 errors（`BackendKind::require/uses_real_layout`）= 他窗WIP中间态，非本会话引入（`grep nt_html_explainer` 全树日志零命中）
