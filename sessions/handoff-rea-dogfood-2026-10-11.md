# Handoff — REA dogfood: DSH 生态逆向重构 neobot（2026-10-11）

## 1. 会话标识

- 窗口：主工作树（opencode）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 时间：2026-10-11（承接同日 `morluto/rea` 吸收会话）

## 2. 目标

> 用刚吸收进 NeoTrix 的 REA 判据（权威格 / fail-closed 账本 / canonical digest /
> 「缺覆盖 = unknown 而非 absence」）逆向分析 10 个 DSH 生态仓库，并据此重构 neobot 架构。

## 3. 已完成

- [x] **信号初筛**（10 仓，零克隆）：`notes/rea-dogfood-neobot-recon-2026-10-11.md` §0。
      关键发现：**7/10 是同一个 `deepseek-harness`/`dsh-plugin` 生态**（一个架构复制 7 份，
      不是 10 个独立设计）；许可三分裂（MIT×5 / 无许可×4 / CC0×1）。
- [x] **定位权威架构契约**：`dsh-tauri/deepseek-harness-desktop/docs/specs/plugin.host.md`
      + `plugin.host.service.md`（两文件首行「该文档已固定，禁止修改」⇒ 生态协议 SSOT）。
- [x] **neobot 现状 grounding**（读函数体）：插件面 222 行 / 4 字段；能力注册 L0 真源
      `nt_core_capability_types.rs:532`；已有「零读点」自检 `nt_capability_registry.rs:174`。
- [x] **重构落地**（R-P79 生产接线，见 §4 表）：`nt_plugins.rs` 加 `ProcessAuthority` /
      `ContractGap` / `PluginContract::audit` / `audit_registered`；`nt_surface.rs` 加
      `RejectReason::PluginContract` 并在 `assemble_with_plugins` 接线。
- [x] **三处契约申报**：`nt_mcp_bridge.rs`（ExternalService）、`nt_self_forge.rs`（ControlledReplay）。
- [x] **验证**：`cargo test -p neotrix-neobot --lib` **710 passed / 0 failed**；
      `nt_plugins` 13 passed；变异 A/B **均见红**（4 failed / 2 failed）后还原；
      `nt_lock_audit` 0 命中；主 crate `cargo check` RC=0。
- [x] **落账**：本文件 + `notes/rea-dogfood-neobot-recon-2026-10-11.md` §6。

## 4. 本会话改动文件

| 文件 | 改动 | 可独立提交 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_plugins.rs` | 契约层 + 审计 + 9 测试 | ✅ |
| `crates/neotrix-neobot/src/nt_surface.rs` | `RejectReason::PluginContract` + 启动期接线 | ✅ |
| `crates/neotrix-neobot/src/nt_mcp_bridge.rs` | MCP 权威申报 + 测试字面量 | ✅ |
| `crates/neotrix-neobot/src/nt_self_forge.rs` | forge 权威/schema 申报 | ✅ |
| `notes/rea-dogfood-neobot-recon-2026-10-11.md` | 取证 + 重构实录（notes/ gitignored，只在磁盘） | ➖ |
| `sessions/handoff-rea-dogfood-2026-10-11.md` | 本文件 | ✅ |

## 5. 下一步

1. **提交**本会话文件（`git commit --only` 同批），提交后 `git log -S` 自查归属。
2. 可选后续（**本会话有意未做**，理由见笔记 §6.5）：DSH 四层目录 / `defineService`
   动词白名单 / genapi / RESTful 路由 —— 均因 neobot 约束不同而**判为不适用**，
   非遗漏。若要推进，建议先做「插件入参 schema 的实际校验」（当前 schema 只审计不执行）。

## 6. 阻塞点

- 无（编译/测试/门全绿）。

## 7. 给接手会话的话

- 恢复命令：读本文件 → `git status --short` → 读笔记 §6.4 验证表。
- ⛔ 不要把 `is_complete()` 改成恒真（fail-closed 契约门）；变异测试已钉住。
- ⛔ 不要把 MCP server 的 `input_schema` 填成 `{}`「消掉缺口」—— 那是**诚实的
  unknown**（真实入参要等 MCP 握手 `tools/list`），填了就是撒谎。
- 风险提示：与 `morluto/rea` 吸收会话改的文件不同（那批在 `neotrix-core`，
  本批在 `crates/neotrix-neobot`），无同文件冲突。他窗曾在根目录 git clone（非我产物）。

## 8. 收工自查

### 8.1 worktree 去向

本会话**未新建任何 worktree**（全程主工作区）⇒ 无 prune 事项。

### 8.2 未提交改动去向

见 §4 表；提交后由 §5.1 执行，本文件与笔记随之记录。

### 8.3 门状态

- `cargo test -p neotrix-neobot --lib`：☑ **是**，710 passed / 0 failed
- `cargo check -p neotrix --lib`（主 crate 无连带）：☑ **是**，RC=0
- `nt_lock_audit.py`（改 `.rs` 后重跑）：☑ **是**，可疑 0 处
- 变异测试（门先证明能红）：☑ **是**，A/B 均见红后还原
- 门红归属：**无本会话引入的门红**。
