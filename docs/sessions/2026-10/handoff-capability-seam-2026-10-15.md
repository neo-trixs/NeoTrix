# Handoff：Rust核/Python脚本分工落地 + 全链路标准统一（2026-10-15）

> 正典：`docs/architecture/ADR-RUST-PYTHON-SEAM-2026-10-15.md`（已接受，§7.5 为最新）。
> 本窗口只动 Python/文档/配置，零 `.rs` 改动。

## 做了什么（提交 fa0d1cc26，105 文件，+1732/-141）

1. **决议**：三层分工（Rust 核 / Python stdlib 能力脚本 / Shell 微门）+ 接缝 5 条 + Bun/Go/Zig/BAML 裁决与改判条件。
2. **新机制**：`nt_capability_new.py`（脚手架）· `check-capability-scripts.sh`（接缝门，自证 1 活 3 死）· `nt_model_download.py`（9B 权重双文件 SHA 过）；task-index 88→91。
3. **全量迁移**：C2 54→0、C3 82→0、C4/C5 归零（NOTEs 除外）；14 处 lost-return；6 采集脚本全军覆没 exit 1；108/108 自测绿。
4. **真缺陷**：deepseek_batch 复写删除；jev CJK 断言按现二进制重锁；manifest 快照刷新；9B 权重 `models/qwen35-9b-uncensored/` 落盘可跑（`llama-server -c 32768`，先过内存门）。

## 后人入口（按需读）

- 新能力：`nt_capability_new.py --name nt_x --kind batch|download|gate|probe` → 填 TODO → 双自测 → 门过。
- 新脚本必过：`bash plugins/scripts/check-capability-scripts.sh [--changed|文件]`。
- 找工具：`nt_find.py`（task-index 91 条）。

## 8. 收工自查

### 8.1 worktree 去向

- `nt_worktree_gate.sh check`：主树 631 处未提交（他人 WIP，本窗口已提交自己的 105 文件）；target ~38G（只报告）。
- 本会话新建 worktree：无（全程主树作业）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本窗口 105 文件（见 fa0d1cc26） | 上述 1–4 | ☑ 已提交（fa0d1cc26，归属已 `git log` 自查：零 `.rs`/他人文件卷入） |
| 主树其余 631 处 | 他窗 WIP | ☐ 非本窗口所有，不动 |

### 8.3 门状态

- worktree 门：check 通过（仅报告项）。
- cargo：未跑（本批零 `.rs` 改动；且后台有 cargo 在跑，单 watcher 规则不另起构建）。
- 接缝门 `--selftest`：绿（1 活过 + 3 死红 + 零残留）；`nt_find --audit`：91 条全路径存在绿。
- 他窗归因纠正：本轮初期把一次 `--only` 提交失败归于“新文件需先 add”——实为 zsh 不分词（`$FILES` 未展开），与 git 无关。已在 ADR §7.5 留痕。
