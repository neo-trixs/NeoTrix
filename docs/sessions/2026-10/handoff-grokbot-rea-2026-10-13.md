# Handoff — Grok Bot 四源 REA 逆向 + 吸收（2026-10-13）

## 1. 会话标识

- 窗口：主工作树（muse-spark agent）
- 交接时间：2026-10-13 09:40 CST
- 用户要求：利用 NeoTrix 的 REA 逆向分析 mac 本机 Grok Bot 并吸收经验；后补三份本地源码
  （`grok-bot-0.18-reconstructed-main`、`lorca-cli-v0.1.11`、`OpenMausBot-0.1.100`）

## 2. 已完成（全部有据）

- [x] **安装体取证**：`Grok Bot.app` 0.70.2，Bundle `com.anysphere.sand`（Cursor 分支铁证：
  homepage `cursor.com` + `@anysphere/* workspace:*`）；Electron 42.1.0；asar 739 条目；
  Computer Use 独立服务（`co.anysphere.grok-bot-computer-use`，2 项最小 entitlements）；
  `sand-op-launcher` 先验签后 execve；`sand-webauthn-signer` HID 隔离；Squirrel 更新；
  crashpad URL 已脱敏（`f.a.k/e`）；仅记录用户数据**键名**，`sand-secrets.json` 未读。
- [x] **REA 静态解析**：`nt_reabin --json` 跑 6 二进制，6/6 `runtime_verified` conf 0.92
 （主启动器 4节/2导入、Helper 18节/3导入+sandbox、CU 服务 37节/37导入 Swift 符号、
  cursor_proclist.node 导出进程树三件套、双通用二进制 fat 切片正确）。
- [x] **KB 生产接线（R-P79，未改一行 repo 代码）**：`./target/debug/neotrix-reabin`（预编译，
  零编译）写 3 收据进 `~/.neotrix/knowledge.db#rea_smelt`，sqlite 复核：
  `bin_1791855608_Grok Bot_4` / `bin_1791855608_Grok Bot Helper_18` / `bin_1791855608_CUGrokBotService_37`。
- [x] **三源码逐条读码 grounding**：重构 0.18（README/PROVENANCE/NOTICE/SECURITY/package.json/ARCHITECTURE；
  evidence-only rule + hybrid 打包 + 推理路由 + 本地 Docker 沙盒）/
  Lorca（README/ARCHITECTURE/bots/runtime/Cargo.toml；GPL-3.0-only ⇒ 设计级 only；三进程/Runner 模型/
  run_room/routines+check/MEMORY 卫生/Ed25519 自更新+3 振回滚/watching+grace+解散提问）/
  OpenMausBot（README 全 480 行/decision-model；Apache-2.0 enterprise 除外未碰；双进程 harness/
  有界 driver SPI/审批卡/写-only 密钥/可移植 team 包/最小 webhook/有界 MCP/Wayland fail-closed/Jev fail-open+stateHash 日志）。
- [x] **吸收记录**：`docs/architecture/ABSORPTION-GROKBOT-2026-10-13.md`（新文件，untracked，
  仅本会话；许可表 B10.4 + 缺口 grounding + 熔炼方案 §5 + 并发备注 §7）。
- [x] `/tmp/grok-asar-list-tmp`（50M asar 全解包）已删。

## 3. 未完成（故意延后，理由充分）

- [ ] **`human_approval.rs` 熔炼实施**（吸收记录 §5 方案：`watching` + 3s `grace` + `dismiss_on_user_message`
  + `Cancelled` 终态 + 5 单测，先红后绿）：**零行已写**。原因：实施全程他窗双 cargo 并行
  （`cargo test … binary_analyzer` PID 38580 + `cargo test … nt_l5_core_bridge` PID 38814，
  rustc 100%），AGENTS.md 禁多窗同时构建；且编辑期编译会污染他窗测试（LESSONS L3 中间态）。
  文件本身干净（`git status` 无改动，mtime 10-08，远超 10min 窗），落点有效，接手即干。

## 4. 本会话碰过的文件（逐个列）

| 文件 | 性质 | 状态 |
|---|---|---|
| `docs/architecture/ABSORPTION-GROKBOT-2026-10-13.md` | 新吸收记录 | untracked，仅本会话 |
| `docs/sessions/2026-10/handoff-grokbot-rea-2026-10-13.md` | 本交接 | untracked，仅本会话 |
| `~/.neotrix/knowledge.db`（repo 外） | 3 rea_smelt 收据 | 已写，已 sqlite 复核 |
| `package.json`（repo 根，untracked，他窗） | Grok Bot 0.70.2 内容，不在 HEAD | **未碰**（09:38 他窗产物，`git log` 无归属） |
| 他窗 30+ 项 M/D（`nt_reabin.rs`/`binary_analyzer.rs` 等 4 个 30min 内 `.rs`） | 他窗 WIP | **未碰未提交** |

## 5. 下一步（按序）

1. 确认他窗构建退出（`ps aux | grep -E "cargo test" | grep -v grep` 为空）且
   `find neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval -mmin -10` 为空。
2. 按吸收记录 §5 在 `human_approval.rs` 实施（约 +80 行含单测；禁 `unwrap`/`expect`，`?` 传播；
   `nt_` 前缀已有，无新模块）。
3. `cargo test -p neotrix --lib nt_shield_approval`（输出落文件，不接管道，LESSONS L11），
   变异自证（去掉守卫见红，R-GRAN-3），`python3 scripts/ops/nt_lock_audit.py neotrix-core/src` 重跑。
4. **不提交**（共享 index `--only` 无法排除同文件他人 hunk；他窗 WIP 未清前任何提交都夹带）。

## 6. 阻塞点

- 并发：他窗双构建并行中（实测 09:40）。非缺陷，是纪律约束。
- 无技术阻塞：落点文件干净、方案有单测、判据有命令。

## 7. 给接手会话的话

- 恢复：读本文件 → 读吸收记录 §5 → `git status --porcelain` 确认仅 2 个 untracked 属本会话。
- 禁止：⛔ 未确认他窗构建退出前不碰任何 `.rs`、不跑任何 `cargo`；⛔ 不读 `sand-secrets.json`
  内容；⛔ 不把三源码任何代码拷入本仓（GPL/研究许可）；⛔ 不提交（含 `--only`）。
- 风险：repo 根 `package.json` 为他窗 untracked 产物，任何 `git add -A` 会把它入库 ⇒ 只用显式路径。

## 8. 收工自查（必填）

### 8.1 worktree 去向

未新建任何 worktree（全程主工作区）⇒ 无需 prune。`nt_worktree_gate.sh check` **未跑**
（跑它只读，但本会话收工态为"故意留 WIP 供接手"，gate 的"未提交不在提交里"告警属预期内；
接手实施完成后再跑）。

### 8.2 未提交改动的去向

| 文件 | 内容 | 去向 |
|---|---|---|
| `docs/architecture/ABSORPTION-GROKBOT-2026-10-13.md` | 吸收记录 | ☑ 留工作树（接手实施后随代码同批处理） |
| `docs/sessions/2026-10/handoff-grokbot-rea-2026-10-13.md` | 本交接 | ☑ 留工作树 |
| KB 3 收据 | rea_smelt | ☑ 已落库（repo 外，不占工作树） |
| 他窗 30+ 项 | 非本会话 | 他窗负责，未碰 |

### 8.3 门状态

- `cargo` 系：☑ **故意未跑**（他窗双构建并行，禁并行构建；命令已备好见 §5.3）。
- `nt_lock_audit.py`：☑ 未跑（未改 `.rs`，沿用旧值合法；改后必重跑）。
- `nt_mem_gate.sh`：☑ 跑过，OPEN（avail 352093 ≥ 100000）。
- 他窗构建状态：09:40 实测双进程活跃（38580/38814），退出时间未知。
- 自记纪律：R-GRAN-3（新门先证伪）→ 单测设计已含"去掉守卫见红"要求，实施时执行；
  R-GRAN-2（否定断言无截断）→ 本记录"他窗未碰 approval 文件"经 `git status` 全量（非 head 截断）核实。
