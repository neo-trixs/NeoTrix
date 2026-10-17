# Handoff 2026-10-15（AI 顺延：隔离验证绿链 + 两笔未合入修复的 patch 化）

## 本窗一句话

干净 worktree 隔离验证：**HEAD + 3 处验证性修复 = 13632 测试全绿**。
两处"HEAD 原生红"是我之前修好但因他窗 WIP 未合入的——本窗把它们
存成可直接 `git apply` 的 patch，owner 收敛后秒合。

## 绿链证据（干净 worktree，`git status --porcelain` = 0 起步）

| 步骤 | 动作 | 结果 |
|---|---|---|
| 1 | 干净检出 `cargo check` | 1 错：`nt_http_engine.rs:572` 读 `plugins_dispatchable`，但 `CapabilitiesInfo` 无该字段 |
| 2 | 应用验证性修复①（字段 + 解析 + serve 透出） | `cargo check` **0 错** |
| 3 | `cargo test` | 18 错：`nt_mind` 三文件 `format!` 漏 `{}`（`argument never used`） |
| 4 | 应用验证性修复②（18 处补 `{}`） | 测试目标可编译：13628 过 / 4 红 |
| 5 | 4 红定性 | 全是 taxonomy 锚点测试，需他窗未跟踪 `plugins/skills/external-absorption/SKILL.md` |
| 6 | 从主树复制该未跟踪目录（**只读**，不改主树） | **13632 passed / 0 failed** ✅ |

## 两笔 patch（存 `/tmp`，owner 照收）

- `/tmp/patch-plugins-dispatchable.diff`（56 行）：
  `CapabilitiesInfo.plugins_dispatchable: Vec<String>` + `Default` +
  `parse_capabilities` 解析 + `nt_crystal_serve` 透出 `plugins_dispatchable`。
  fail-closed：旧版晶体不发该字段 ⇒ 空。
- `/tmp/patch-format-placeholders.diff`（173 行）：
  18 处 `format!("…", std::process::id())` 补 `{}` 占位符。

⛔ 两笔**都没有提交**——目标文件在主树是他窗 M+HOT，
`git apply` 时机由 owner 定（其收敛后）。

## 门态

- 主树十一门：除 `drift-count`（7 条新增，他窗 HOT 文件）外全 PASS
- 干净 worktree + 验证修复：编译 0 错 + 测试 13632/13632
- worktree 已 `remove --force` + `prune`，只剩主树

## 遗留触发器（按序）

1. 他窗合入上面两笔 patch（或自修）⇒ 主树 `cargo test` 回绿
2. 他窗 `ABSORPTION-REA-FULL` 收敛 ⇒ 7 条死链按既有修复行处理（5 分钟）
3. naming 1533 冻结、L5/L1 后续冻结（642 脏）

## 收工自查

- [x] worktree 仅主树
- [x] 主树他窗文件零写入（worktree 内验证，未带回）
- [x] 本窗无新提交（只有验证动作，无生产改动）
