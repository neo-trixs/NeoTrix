# handoff：neobot 插件化主体框架（2026-10-09 窗口）

## 1. 会话标识

- 窗口：neobot 插件化主体框架（2026-10-09）
- 触发语：「neobot app 插件化，架构设计一个主体框架，然后每个功能组件都可以自有组装，
  实现高度的自由度，吸收熔炼外表有价值的 app 能力设计」
- 追加 URL（裸 URL ⇒ 走 NTS-B10 URL-only 熔炼模式）：
  `OrgoAI/bops` · `liliMozi/openhanako` · `arcships/rutis`
- 追加语：「同时搜索你之前吸收的关于 bot app 构建的项目，充分熔炼」

## 2. 目标（一句话）

把 NeoBot 已有的「注册表」接成**唯一装配点**，让组件自报槽位、宿主装配；
并把 2026-10-08 那批 34 源按**架构维**（而非能力维）回炉重挖。

## 3. 已完成

| # | 内容 | 证据 |
|---|---|---|
| 1 | **审计**：读现场发现 3 处「有能力没接线」（同型缺陷第 10–12 例），逐条 file:line 定位 | `NEOBOT-HOST-FRAMEWORK-2026-10-09.md` §0.1 |
| 2 | **回炉重挖**：2026-10-08 那批 34 源当时**只建了能力维映射** ⇒ 6 条含 app 架构机制的源被降维 | 同上 + 熔炼账 §0 |
| 3 | **熔炼**：rutis(MIT) / row-bot(Apache) / Captain_Who(Apache) / open-design(Apache) / openhanako(Apache) / dsh-im(MIT) / better-sidebar(MIT) / **bops(FSL-1.1-ALv2 仅思想)** | 熔炼账 §1–§2 |
| 4 | **S1 实现**：`nt_surface.rs`（708 行）—— 槽位注册表 + 装配 + 6 类拒绝原因 + 判据优先级 | `cargo test --lib nt_surface` **14/14** |
| 5 | **S2 实现**：`neobot_surfaces()` IPC + `api.rs` 契约条目 + 前端 `surfaces.ts` + 页签改由清单驱动 | `tsc` 0 错 · `vite build` 通过 |
| 6 | **据 rutis 改码两处**：`needs` 由装饰字段升为装配期判据；`SurfaceRejection.stage` 保留调用点 | 熔炼账 §1B.4 |

## 4. 正在改的文件（逐个列）

| 文件 | 性质 | 行数 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_surface.rs` | **新增**（本窗主体） | 708 |
| `apps/neobot-desktop/neobot-ui/src/surfaces.ts` | **新增**（前端消费端） | 184 |
| `apps/neobot-desktop/src/commands.rs` | 改：+`neobot_surfaces`（24 行） | — |
| `apps/neobot-desktop/src/lib.rs` | 改：命令注册 +4 行 | — |
| `apps/neobot-desktop/src/api.rs` | 改：契约条目 +4 行 | — |
| `apps/neobot-desktop/neobot-ui/src/neobot-root.tsx` | 改：页签由装配清单驱动（+58/−1） | — |
| `docs/architecture/NEOBOT-HOST-FRAMEWORK-2026-10-09.md` | **新增** | 151 |
| `docs/architecture/ABSORPTION-HOST-FRAMEWORK-2026-10-09.md` | **新增** | 178 |

⚠️ **`crates/neotrix-neobot/src/lib.rs` 已被他窗提交卷走**（见 §8.2）。

## 5. 下一步（按优先级）

| # | 事项 | 判据 |
|---|---|---|
| 1 | 补 4 条契约条目（`neobot_computer_lease_grant`/`_status`/`_receipts`/`neobot_stop_all`） | `nt_api_contract.py` 转绿。**他窗 `openhands` 在途**，先确认归属 |
| 2 | 修 `neobot-ui-smoke.mjs` 的 `nb-settings-open` 超时 | **前置已红**（回退到 HEAD 同样超时），与本窗无关 |
| 3 | **S3：内置四组件改注册挂载**（brief `NEOBOT-UI-REFACTOR-BRIEF-2026-10-08` S1 原文） | 截图无回归 |
| 4 | 给 `nt_surface` 建门：断言 `assemble_with_plugins` 必须被 `neobot_surfaces` 调用 | 否则重蹈 D1/D2「只有测试调用方」的覆辙。**已复核：`nt_unwired_check.py` 报单里 `nt_surface` 不出现 = 已接线** ✅ |
| 5 | **裁决 vendored `frontend/` 树去留**（1225 文件里 1149 = **93.7%**，no-commercial） | 商用分发的**唯一硬阻断**。台账见 `NEOBOT-GAP-TODO-2026-10-09.md` §2 |

## 6. 阻塞点

- **无硬阻塞。** 但 §5 的 1、2 两项**都需要先确认他窗归属**（共享 index，见 §8.2）。

## 7. 给接手会话的话

1. ⭐⭐ **本窗最贵的教训已写进熔炼账 §0**：批量吸收若**只按「能力维度」建列**，
   「同一语义的应用架构」会被整批降维。⇒ **吸收表必须是能力 × 架构两个维度**。
2. ⭐⭐ **本窗第一个 `cargo test` 就抓到两个真实 bug**（不是手推，是实测）：
   - 版本比较按「非数字」split 后 `.next()` ⇒ `0.4.9` 被截成 `[0]` ⇒ `0.4.9 >= 0.5` 判成 **true**。
   - 只按 `(order, id)` 排序 ⇒ `chat`(Conversation) 与 `conversations`(Sidebar) 交错 ⇒ **侧栏与转录体串位**。
   ⇒ **「测试第一跑就绿」是不可信的**；本仓这条坑已经踩到第四次。
3. ⭐ **bops 的 FSL-1.1-ALv2 按从严判**（理由见熔炼账 §1.1）：与 NeoBot 同属 AI agent 桌面应用，
   是否构成 competing 无第三方裁定 ⇒ 只取语义，零代码零视觉。**不要因为「README 提了 Apache 2.0」就当宽松许可。**
4. ⭐ **rutis 有一处「诊断快照非原子」的限制，本仓刻意没抄** —— 我方遍历同一 `Vec` 无并发写 ⇒ 快照原子。
   **不要日后「对齐」回去。**
5. ⛔ **`neobot_surfaces` 的载荷形状必须校验**（已加 `isAssembled()`）：IPC 桩对所有命令返 `null` 时，
   `got.data.surfaces` 会抛 `TypeError` **白屏整页**。这与 `FRONTEND-REBUILD-2026-10-01.md` §1.5 同源但方向相反。

## 8. 收工自查

### 8.1 worktree 去向

`sh scripts/ops/nt_worktree_gate.sh check` 的关键行：

```
[worktree-gate] worktree=5 个 | 合计 27138M | target 占 26767M
[worktree-gate] 带未提交改动: 2 个 | 近3h有改动: 1 个
[worktree-gate] ⚠️  1 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔  2 个 worktree 的未提交改动不在任何提交里：
[worktree-gate]      ⛔ .worktrees/merge-b
[worktree-gate]      ⛔ .worktrees/verify-0910
```

**本会话新建的 worktree：无。** 本窗所有临时文件都是普通文件
（`/var/folders/.../T/opencode/*`、`/tmp/probe_nb.mjs`），未执行 `git worktree add`。

⇒ 上表 5 个 worktree **全部是他窗的**，本窗**不做任何 prune/clean**（⛔ 禁手删目录；
`verify-0910` 近 3h 有 `.rs` 活动，删了会打断别人）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/lib.rs` | `pub mod nt_surface;` + `pub use nt_surface::{…}` | ⛔ **已被他窗卷走** —— `a60bfa2d`（author `openhands`）。已用 `git log -S "pub mod nt_surface"` 核实归属（LESSONS L9） |
| `crates/neotrix-neobot/src/nt_surface.rs` | 新增 708 行 | ☑ **`33130651`** |
| `apps/neobot-desktop/neobot-ui/src/surfaces.ts` | 新增 185 行 | ☑ **`33130651`** |
| `apps/neobot-desktop/src/{commands,lib,api}.rs` | +32 行 | ☑ **`33130651`** |
| `apps/neobot-desktop/neobot-ui/src/neobot-root.tsx` | +58/−1 | ☑ **`33130651`** |
| `docs/architecture/{NEOBOT-HOST-FRAMEWORK,ABSORPTION-HOST-FRAMEWORK}-2026-10-09.md` | 新增 330 行 | ☑ **`33130651`** |
| `docs/sessions/2026-10/handoff-2026-10-09-neobot-host-framework.md` | 本文件 | ☑ **`33130651`** |

⚠️ **提交时必须用 `git commit --only <显式路径>`** —— 共享 index 下 `-A` 会把他窗在途改动一起扫进去。
⇒ **本窗已实测发生一次**（我的 `lib.rs` 两行被 `a60bfa2d` 卷走）。
⇒ 本窗自己的提交也一律用 `--only` + 提交前 `--dry-run` 核对 + 提交后 `git show --stat` 复核。

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- `cargo test -p neotrix-neobot --lib`：**684 passed / 0 failed**（含新增 14）✅
- `cargo check -p neobot-desktop`：**0 error**，`nt_surface.rs` **零 warning** ✅
- `tsc --noEmit`（neobot-ui）：**0 错** ✅ · `vite build`：**通过** ✅
- `nt_neobot_ui_wiring.py`：**PASS**（4d i18n 113 键双语言全齐）✅
- `neobot-check-ipc-keys.mjs`：**26 键全对齐** ✅
- `nt_lock_audit.py neotrix-core/src`：**0 处** ✅

**两个门红 —— 均为「他窗 WIP / 前置已红」，非本窗引入**（均已隔离验证）：

| 门 | 现象 | 隔离证据 |
|---|---|---|
| `nt_api_contract.py` | FAIL: 4（B 类：4 个命令已注册但契约表无条目） | 回退 `apps/neobot-desktop/src/{lib,api}.rs` 到 HEAD 重跑**同样 4 条**；`git show HEAD:api.rs \| rg -c neobot_stop_all` **零命中**。归属 `openhands` |
| `neobot-ui-smoke.mjs` | `page.click('[data-testid="nb-settings-open"]')` 超时 | 把 `neobot-root.tsx` 回退到 HEAD 重跑**同样超时** ⇒ 前置已红 |

**未跑的门**：`check-feature-gates.sh --quick`（8 次 cargo check，>15min 超时）。
⚠️ 判定为**不需要**：本窗**未改**任何 feature 门控的 `mod` 或 `Cargo.toml` features
（新增 `nt_surface` 是非门控模块）⇒ 按 AGENTS.md §4.1 的触发条件不适用。