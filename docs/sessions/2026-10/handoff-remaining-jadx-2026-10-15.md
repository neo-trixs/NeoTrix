# Handoff 2026-10-15（遗留任务审计 + jadx adapter 落地）

## 本窗一句话

全域遗留审计 + 唯一可安全推进的真缺口（jadx adapter）落地：
**13654 测试全绿，十一门全 PASS**；7 条新增死链定性为他窗 HOT 文件，
按纪律不碰，修复行留档。

## 提交

```
5874a4114  feat(re-jadx): jadx输出目录解析适配器（9测试；fake树可单测）
```

RE 域测试 16 → **25**（+9），全绿；命名门 1533 不变；锁审计 0 处。

## jadx adapter 设计（复用 > 重造）

- `summarize_output_dir` 纯函数：读 jadx 输出树 ⇒ 类/包/行数事实
- `run_jadx` 复用同层 `run_with_timeout`（防假 timeout/管道死锁）
- fail-closed：缺目录/0 产出/非零退出一律 `Err`（不报"空 APK"假成功）
- 反向钉住：只剥一层 `sources/`（包真叫 `sources.sources.x` 时不多剥）；
  根下裸 `.java` 记空串包（不丢弃，数对得上）
- 真机 e2e 门控：本机无 jadx ⇒ 只测 `Spawn` 路径，不装不跳过

## 遗留清单（审计结论）

| 项 | 状态 | 处置 |
|---|---|---|
| 7 条新增死链 | 他窗 HOT 未跟踪文件，不碰 | 修复行见下 |
| naming 存量 1533 | 冻结（门 PASS ≠ 合规） | 不动 |
| layer 违规 | 0（已消） | — |
| DPO/smelter | 测试全绿 | — |
| L5/L1 后续分域 | 需干净树（现 642 脏） | 冻结 |
| neocli 30 文件 | 他窗已删完 | — |
| nt-dpo worktree | 他窗的 | 不碰 |

## 他窗 owner 修复行（`ABSORPTION-REA-FULL-2026-10-15.md`，7 处）

以下全是 **morluto/rea 仓内结构**（该文件 §0 已声明范围），去仓前缀即可：

```
L16:  `docs/architecture.mermaid` → rea 仓内 architecture.mermaid
L21:  `scripts/rea.mjs` → rea 仓内 scripts/rea.mjs
L42:  `docs/mcp-contracts.md` → rea 仓内 mcp-contracts.md
L74:  `docs/tool-design.md` → rea 仓内 tool-design.md
L308: `docs/testing.md` → rea 仓内 testing.md
L368-373（表格 6 处）: `docs/<name>.md` → rea 仓内 <name>.md
```

⛔ 不要改成 `plugins/skills/…` 或本仓路径——这些文件**在本仓从未存在**，
改指是伪造。去前缀后门不再抽取（`architecture.mermaid` 无仓库根前缀）。

## 收工自查

- [x] worktree 仅主树 + 他窗 nt-dpo（未碰）
- [x] 改过 `.rs` 已重跑 `nt_lock_audit.py`（0 处）
- [x] 提交 `--only` 点名，`git show --stat` 仅 2 个自有文件
- [x] 他窗 HOT 文件零触碰（`find -mmin` 确认后未读写）
