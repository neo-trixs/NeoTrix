# Handoff — neoCLI 差量吸收 + 核心/插件梳理（2026-10-12 续接窗口）

## 0. 触发

用户粘贴裸 URL `https://github.com/ccch1mneyyy/dsh-TUI`。
本会话前段已吸收该仓 3 条机制（见 `docs/sessions/2026-10/handoff-neocli-dsh-tui-2026-10-12.md`），
⇒ 按 NTS-B10.1 走 URL-only 熔炼模式，但动作是**差量对账**而非重吸。

## 1. 本次做完的

### 1.1 差量吸收：两条新纯规则

上游 `docs/interaction.en.md`（本会话新取，全量命令参考）里两条**纯规则**此前未吸：

| 模块 | 行 | 上游机制 |
|---|---|---|
| `nt_neocli/nt_neocli_replay.rs` | 234 | 回放合并（同 `subtask_id` 才合）+ 长行折叠（>1000 **字符**） |
| `nt_neocli/nt_neocli_gate.rs` | 399 | 消息投递门控 + rewind 边界 |

**本会话修正的一处建模缺陷**（如实记账）：
初版 `is_skill_gesture` 把 `/help` 也判成 skill 手势。开码复核后发现
**上游的区分依赖命令表**——`/help` 与 `/skill-name` 在纯文本层面同形，
只有命令表能分开。⇒ 改为 `is_skill_gesture(input, cmd_table)`，
`decide(..., cmd_table)` 同步加参数。测试 2 红 → 修正 → 全绿。

### 1.2 bin/nt_neocli.rs 恢复 + 增强

共享树事故（§2）导致我此前的 bin 改动丢失，本次全部恢复并增强：

- `run` 改为**委派** `ntcode`（不复制其 ~160 行引擎组装 = 不造平行模块）；
  后端不在 PATH 时给可操作错误，**不假装跑过**。
- `migrate` 接真实管线：只读定位 → 读档 → 归一化 → `validate_turns` → 幂等规划。
- `migrate-list` 顺手读出轮数。
- 修掉 `live` 的 `ctx  ctx` 双前缀。

### 1.3 核心/插件梳理

`docs/architecture/CORE-PLUGIN-REVIEW-2026-10-12.md`（202 行）。
子代理初稿 → **主代理逐条开码复核**（6 条关键断言全部 ✅）。

## 2. ⚠️ 共享树事故（本会话遇到，已处置）

| 事件 | 处置 |
|---|---|
| 他窗 `tree_dispatch.rs` 未提交 WIP 使主树 lib 编译失败 | 按并发公约**只报不碰**；用 `git worktree add --detach HEAD` 建干净检出验证 |
| 我的 `nt_neocli_source.rs` 被 `git clean -fd` 从工作树吃掉 | 因我**当场 `git add`**（SKILL.md 血泪教训），从 index `checkout-index` 恢复 |
| 我此前的 bin 改动被还原 | 凭对话记录逐条恢复（6 处），恢复后 13 处命中确认 |

**教训复核**：SKILL.md 说「新写/改动产出后立刻 `git add` 进 index」——
本次正是靠这一条救回了 source.rs。**已验证有效**。

## 3. 验证证据（全部实跑）

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **13390 passed / 0 failed**（含我的 91） |
| `cargo test -p neotrix --bin neocli` | **9 passed / 0 failed** |
| `cargo check --lib -p neotrix` | Finished，0 error |
| `cargo clippy --all-targets` + unwrap/expect/panic | 我的文件 **0 命中** |
| `neocli run --line` | 正确委派；后端缺失时给可操作错误 |
| `neocli reassemble --await DA1` | `claimed 回复类型=DA1` |

> 主树 lib 曾被他窗 WIP 弄坏（§2），故验证分两轮：先在干净 worktree，
> 待他窗修好后主树复跑。**两遍都绿。**

## 4. 核心/插件层的关键发现（已核实）

1. **`CrystalPlugin` 是纯描述符，不可执行** —— trait 只有
   `plugin_id/plugin_version/capabilities/summary`，**无 `invoke`**。
   文件头自述「导出 ≠ 可插拔」；设计文档自承「名录与电网之间的适配器不存在」。
   32 个插件文件只有 **3 个**实现 trait。
2. **注册点不一致** —— CLI 注册 3 个，serve 只注册 2 个（`NtLocalModel` 缺失）。
   serve 永远报 `hot_reload_capabilities: true` 却少报一个 ⇒ **门报绿而实际不完整**。
3. **8+ 插件零生产消费者、10 个仅测试**（无截断 rg 逐符号证实）。
4. **「觉醒簇」**（`nt_self_iterate`→`nt_orchestrator`→`nt_awaken_loop`→…）
   是连通子图但**零生产入口**。
5. **`check-crystal-plugins.sh` 无 `--selftest`** —— 违反本仓 2026-10-12
   「新门必须先证明自己会失败」自定规则。
6. **`MemoryOrchestrator` 同名冲突**（插件侧死 / `nt_mind` 侧活）。

## 5. 已知边界（⚠️ 下一个窗口必读）

- `neocli migrate` 的 `existing` 仍传空集（真来源是本地会话存储）；
  执行段**未接**，只到「规划 + 校验」。落账 §9 有记。
- `neocli run` 委派 `ntcode`；若后端行为变化需同步。
- Claude Code JSONL 解析**本机无样本**（`~/.claude/projects/` 不存在），
  判据全部由合成夹具取证；格式漂移风险已记在 `nt_neocli_source.rs` 头。
- 核心/插件建议（P0–P2）见 `CORE-PLUGIN-REVIEW-2026-10-12.md`，
  **未执行**，属独立任务。

## 6. 提交

| commit | 内容 |
|---|---|
| `427be964d` | feat(neocli)：7 文件 / +1539 −59 |

提交后 `git show --stat` 自查：**只含我的 7 文件，零他窗文件**。

## 7. 收工自查

- [x] `nt_worktree_gate.sh check` 已跑
- [x] 我开的 worktree `nt-neocli-verify` 已 `git worktree remove`（非手删目录）
- [x] 本 handoff 已写
- [x] 本会话我的文件 **0 未提交**
- [x] 全程未碰他窗活跃文件（`nt_file_ability/` 等）
