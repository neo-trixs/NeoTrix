# docs/sessions/ 交接文档索引

> 本文件是**导航层**，不存快照正文。2026-10-06 建（当日 72 份；2026-10-09 复核 99 份；
> **2026-10-17 熔炼后全量为 256 份**，附文末自动清单）。此前 70 份 handoff **无任何索引**，只能靠文件名猜。
> ⛔ 精选表的「状态」列只反映**建表当时**的判断；**全量对账以文末自动清单 + 门为准**。

## 怎么用这个目录

| 我要做的 | 读哪几份 |
|---|---|
| 开新窗口，先对齐现状 | `handoff-20260928-new-window-opening.md` → `handoff-20260928-consolidated.md`（⛔ 后者 §2 勘误表必读） |
| 提交纪律 / 覆盖事故 | `handoff-commit-only-2026-09-29.md` · `handoff-20261003-my-overwrite-incident.md` |
| 能力市场与涌现 | `handoff-2026-10-06-capability-invoke.md`（最新）→ `handoff-2026-10-06-agent-loop-wiring.md` → `handoff-2026-10-06-output-distill.md` |
| 找遗留缺陷 | `OPEN-DEFECTS.md`（本目录，**单一入口**） |
| 编译慢 / target 巨大 | `OPEN-DEFECTS.md` §编译与磁盘 + `Cargo.toml` 的 `[profile.dev]` 注释 |
| 抄方法论 | `../architecture/lessons/LESSONS-*.md` 按主题挑读，勿只读最新 |

## ⛔ 慎读 / 已被取代

- `handoff-20260928-consolidated.md` 的 **§2 勘误表**：4.1/2.1/2.2/5.2/4.4 的台账前提
  **已被实测证伪**，照原文做会重造已存在的东西。
- `handoff-2026-09-29-*` 系列中的计数与行号多已漂移（指针守恒：⛔ 不用行号锚点）。
- `handoff-loop-20250925.md` / `handoff-loop-20260927.md`：AgentLoop 已被拆解，
  有效部分迁入 neobot 真实执行环（见 10-06 三份），**这两份只作历史取证**。
- `HANDOFF-TEMPLATE.md` 是模板，不是交接记录。

## 主题导航（人工精选）

> 2026-10-17 改注：本节各表是**人工精选**（含状态/备注列），不是全量清单 ——
> 全量见文末「自动生成」节（256 份，逐份机械核对）。历史：2026-10-09 时本索引曾
> 落后 26 份 ⇒ 此后全量对账交给门（`nt-handoff-hygiene.sh` 判据 1），不再靠记性。

### 窗口协同与纪律（先读这组）（17 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `HANDOFF-TEMPLATE.md` | Handoff 交接模板（复制改名用） | ? | 3K |
| `UNIFIED-TASK-LIST.md` | 统一任务清单（全域交接文档 + 遗留缺陷 + 排期正典 + TODO.yml 台账） | 2026-10-21 | 41K |
| `ARCH-AUDIT.md` | 架构审计快照（按仓内既有判据逐门取证） | 2026-10-21 | 5K |
| `handoff-2026-10-06-cleanup-and-defect-triage.md` | handoff — 2026-10-06 磁盘清理 + 交接文档梳理 + P0 数据丢失修复  <br/>*★ 本轮：磁盘清理 + 交接索引 + P0 注册表数据丢失修复（我）* | 2026-10-06 | 7K |
| `handoff-20260927-final.md` | 交接 · 卡死/内存专项 + 长尾修复（2026-09-27 收口） | 20260927 | 7K |
| `handoff-20260928-consolidated.md` | Handoff — 剩余任务汇总（供单窗口统一修复，2026-09-28） | 20260928 | 10K |
| `handoff-20260928-new-window-opening.md` | …在这里跑真实命令，最后 git worktree remove --force "$W" | 20260928 | 7K |
| `handoff-20260928-ratchet-final.md` | Handoff — 2026-09-28 分层门棘轮收口（101 → 8） | 20260928 | 3K |
| `handoff-20260929-b2-noise-final.md` | 交接：B-2 Noise IKpsk2 重写收口（2026-09-29） | 20260929 | 20K |
| `handoff-20260930-second-tree-final.md` | Handoff — 第二棵树 B 方案收官（2026-09-30） | 20260930 | 8K |
| `handoff-20260930-silentfix-imstop.md` | Handoff — 静默失败契约收尾 + IM outbox 毒行修复（2026-09-30）  <br/>*静默修复 / IM 停止（质量纪律）* | 20260930 | 7K |
| `handoff-20261003-my-overwrite-incident.md` | 事故记录：批量机械改写 + `git checkout --` 覆盖他窗 WIP（2026-10-03） | 20261003 | 4K |
| `handoff-commit-only-2026-09-29.md` | 共享 index 下的提交纪律：`git commit --only`（2026-09-29 两次实测事故） | 2026-09-29 | 3K |
| `handoff-consolidate-all-windows-20260928.md` | Handoff · 单窗口汇总（2026-09-28 收口）— 请由**单一窗口**统一修复 | 20260928 | 10K |
| `handoff-crystal-consolidate-20260928.md` | Handoff — 晶体核心统一收口（2026-09-28 第 5 次会话） | 20260928 | 10K |
| `handoff-decision-20260927.md` | 需人工决策项 · 技术决策书 (2026-09-27) | 20260927 | 5K |
| `handoff-s-audit0927.md` | Handoff — 结构性审计线（cycle `audit0927` / `audit0927b`） | ? | 6K |
| `handoff-s000.md` | Handoff s000 — main.rs 战斗簇拆分进行中（3 个重复定义待删） | ? | 9K |
| `handoff-to-browser-window.md` | 喊话 browser 窗口：三处调用点缺参，请补齐（owner 明确不让我代修） | ? | 1K |

### 外部吸收 / SDLC（20 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-2026-10-05-game-source-absorption.md` | 交接 —— Rust 游戏源码吸收窗口（2026-10-05 15:5x ~ 18:52） | 2026-10-05 | 9K |
| `handoff-2026-10-05-miu2d-ra2.md` | handoff — 2026-10-05 — miu2d / rust-alert 吸收轮（确定性纪律 + 涌现指纹） | 2026-10-05 | 11K |
| `handoff-2026-10-06-ai-native-sdlc-absorption.md` | handoff — 吸收 Anthropic《AI-native SDLC playbook》(2026-10-06)  <br/>*吸收 Anthropic《AI-native SDLC playbook》（他窗）* | 2026-10-06 | 8K |
| `handoff-20260929-absorption-round2.md` | Handoff — 第二轮外部吸收 + 幻影门拆除（2026-09-29） | 20260929 | 8K |
| `handoff-EVO04-browse-20260926.md` | EVO-04 高速浏览器环 Spec（抄 browser-use / jev-ultrafast） | 20260926 | 4K |
| `handoff-S39-20260926.md` | §39 交接提示词（2026-09-26，补齐 handoff-generative-20260924 预告） | 20260926 | 2K |
| `handoff-absorption-round24-20260930.md` | handoff — ABSORPTION-ROUND24 / 调用图 G4 + G6 + 两个 P0（一修一待签）（2026-09-30） | 20260930 | 8K |
| `handoff-cleanup-puremac-absorb.md` | Handoff — cleanup-puremac-absorb | ? | 3K |
| `handoff-evo-20260926.md` | NeoTrix 统一进化迭代（2026-09-26，34 源吸收 → 路线 → 版本 → 归档 → 清单） | 20260926 | 16K |
| `handoff-evolution-20260929.md` | 收尾交接 —— 进化实验接线 + L1 备件清理（2026-09-29） | 20260929 | 5K |
| `handoff-generative-20260924.md` | Handoff — 生成式觉醒窗全量交接（2026-09-24 10:50，新对话从此接） | 20260924 | 66K |
| `handoff-generative-awaken-kev-ab.md` | Handoff — generative awaken / kev A/B / verify / arch3 | ? | 9K |
| `handoff-hf-batch-absorb-20260928.md` | Handoff — HF 12 候选数据集吸收（2026-09-28） | 20260928 | 5K |
| `handoff-medical-absorb-20260928.md` | Handoff — 医患对话疾病集吸收进晶体核心（2026-09-28） | 20260928 | 7K |
| `handoff-mimo-rlenv-absorb-20260928.md` | Handoff — MiMo-V2.6-RL-oss 训练环境吸收进晶体核心（2026-09-28） | 20260928 | 8K |
| `handoff-neobot-absorption-20260928.md` | Handoff · NeoBot 侧边栏/IM 吸收轮（单窗口汇总收口） | 20260928 | 12K |
| `handoff-ntbrowse-20260923.md` | Handoff：自研浏览器内核 + Lingee 收割（2026-09-23 早） | 20260923 | 2K |
| `handoff-ntcode-tauri-api.md` | ntcode 桌面 App 构建交接 | ? | 7K |
| `handoff-social-access-20261003.md` | handoff — social_access 缺陷修复与生产接线（2026-10-03） | 20261003 | 21K |
| `handoff-spire-restore-20260923.md` | 跨会话字条：neotrix-spire 恢复（2026-09-23 夜） | 20260923 | 1K |

### UI / 桌面 / 交互（10 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-20261001-msg-copy-and-theme-fix.md` | 交接 — neobot-ui 补缺陷窗口（2026-10-01 续） | 20261001 | 12K |
| `handoff-20261001-ui-layout-goal-correction.md` | 交接：NeoBot 交付路径 UI 重构（2026-10-01） | 20261001 | 8K |
| `handoff-dialog-spec-20260927.md` | 对话面修复＋格式 Spec（2026-09-27，D/Z/W 三 lane） | 20260927 | 2K |
| `handoff-fiveentity-20260923.md` | Handoff：五实体蓝图窗（fiveentity，2026-09-23） | 20260923 | 6K |
| `handoff-layout-spec-20260927.md` | 对话流＋多模态最优解排版格式（2026-09-27，调研收敛版） | 20260927 | 4K |
| `handoff-neobot-desktop-20260930.md` | handoff — neobot-desktop 重建会话（2026-09-30） | 20260930 | 6K |
| `handoff-neobot-selfhosted-ui-20261001.md` | Handoff — 商用自持前端（neobot-ui）重构收尾 | 20261001 | 8K |
| `handoff-nt-pet-unwrap-notice.md` | 知会：`nt_pet.rs` 2 处 `.unwrap()` 待修（属另一窗口在途特性，我未改） | ? | 3K |
| `handoff-qwen-mm-20260928.md` | Handoff — Qwen-MM-Plugins 吸收（A+B+C 全做）· 2026-09-28 | 20260928 | 29K |
| `handoff-ui-opt-20260927.md` | 通用 UI 优化建议全集（2026-09-27，调研＋对标＋落地状态） | 20260927 | 1K |

### 能力市场 / 涌现 / 金丝雀（8 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-2026-10-05-decor-noise-and-canary-rewiring.md` | handoff — 2026-10-05 星号噪声清理 + 金丝雀改接真实派发路径 | 2026-10-05 | 8K |
| `handoff-2026-10-05-tui-wiring-and-six-defects.md` | handoff — TUI 接线 + 六个真缺陷（2026-10-05） | 2026-10-05 | 40K |
| `handoff-2026-10-06-agent-loop-wiring.md` | handoff — 2026-10-06 把 AgentLoop 的独有能力接到真实执行环  <br/>*AgentLoop 有效部分迁入 neobot 真实执行环（我）* | 2026-10-06 | 8K |
| `handoff-2026-10-06-cleanup-p0-and-build-governance.md` | ★ 本窗口收尾：磁盘治理 + P0 注册表数据丢失 + 交接索引（73 份）<br/>*含「无限文件」真凶：`target/debug/incremental` 曾占 14G/22G* | 2026-10-06 | 12K |
| `handoff-2026-10-06-capability-invoke.md` | handoff — 2026-10-06 capability_invoke 接线 + 星号/编码清理  <br/>*★ capability_invoke 接线；§3 执行通路仍未完成（我）* | 2026-10-06 | 6K |
| `handoff-2026-10-06-output-distill.md` | handoff — 2026-10-06 工具输出 errors-first 蒸馏（AgentLoop 最后一项能力）  <br/>*工具输出 errors-first 蒸馏（我）* | 2026-10-06 | 7K |
| `handoff-2026-10-06-security-wiring-and-shell-guard.md` | 交接 —— 游戏源码吸收 · 第二批（修「尺子」+ 补安全洞）  <br/>*shell 护栏与凭据检测（我）* | 2026-10-06 | 13K |
| `handoff-loop-20250925.md` | Handoff — 采矿循环窗 + 抖音任务（2026-09-25 晚，新对话从此接）  <br/>*AgentLoop 早期轮次（已拆解，只作历史取证）* | 20250925 | 4K |
| `handoff-loop-20260927.md` | Handoff Loop 20260927 — 长循环执行证据（owner 直令循环到全绿）  <br/>*AgentLoop 主线（已被 10-06 agent-loop-wiring 取代）* | 20260927 | 25K |

### 目录 / 分层 / 孤儿治理（6 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-2026-10-05-orphan-governance-and-gate-repair.md` | 交接：孤儿治理收官 + 三道门修复（2026-10-05） | 2026-10-05 | 12K |
| `handoff-20260928-algo-extraction.md` | handoff — 算法萃取 + 目录归档（2026-09-28） | 20260928 | 35K |
| `handoff-20260928-merge-readiness.md` | MERGE-READINESS — `fix/bitemporal-and-layer-ratchet` → 主干 | 20260928 | 3K |
| `handoff-codemap-20260927.md` | NeoTrix 全域 Code Map（2026-09-27，只读侦察＋本窗裁决） | 20260927 | 8K |
| `handoff-dir-arch-20260927.md` | Handoff — 2026-09-27 目录架构统一轮 | 20260927 | 9K |
| `handoff-secondtree-reflow-20260930.md` | handoff — 第二棵树 B 方案 第 2/8、3/8 模块回流（2026-09-30） | 20260930 | 10K |

### 缺陷分诊 / 债务（6 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-20260929-salvage-archive.md` | 交接件 — 抢救性归档窗口（2026-09-29） | 20260929 | 11K |
| `handoff-cocoons-health-20260928.md` | Handoff — 晶体核心基础健康修复（2026-09-28 第 3 次会话）  <br/>*晶体核心健康：1645 个重号 M-id 是 id 碰撞吃掉不同记忆（非冗余）* | 20260928 | 12K |
| `handoff-disease-list-20260927.md` | 待修复清单 (2026-09-27) — 卡死/内存爆炸专项 | 20260927 | 36K |
| `handoff-global-todo-20260926.md` | NeoTrix 全域待解决任务清单（2026-09-26，只列清单不动） | 20260926 | 12K |
| `handoff-s001.md` | Handoff s001 最终版：吸收＋执行＋M1–M7（2026-09-22 关窗）  <br/>*S001 任务交接* | ? | 1K |
| `handoff-test-debt-20260928.md` | Handoff — 剩余三笔债（含精确诊断，2026-09-28） | 20260928 | 7K |

### 融合 / 一致性 / 分歧（4 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-20260930-tier1-struct-pilot.md` | handoff — tier1 struct 归并试点（15 个） | 20260930 | 9K |
| `handoff-20261001-unified-reconcile.md` | 统一归并：两份交接的冲突裁决与统一队列（2026-09-30） | 20261001 | 4K |
| `handoff-decompose-parity-20260930.md` | 交接：原子拆解 + 行为对位（建议 2 关闭）— 2026-09-30 | 20260930 | 21K |
| `handoff-type-fusion-20260929.md` | Handoff — 类型自动融合器 nt_fuse_types.py（2026-09-29） | 20260929 | 2K |

### 安全 / 授权 / 凭据 / 沙箱（1 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `handoff-2026-10-05-authorization-audit-and-inert-defenses.md` | Handoff — 授权栈审计与「声称存在但实际不生效」防线（本窗口） | 2026-10-05 | 22K |

### 未归类（0 份）

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|

## 全量清单（自动生成 · 256 份 · 2026-10-17）

> 用途 = **机械对账**（非人工维护）：`nt-handoff-hygiene.sh` 判据 1 要求「本表 + 上方精选表
> 去重后的行 ↔ 磁盘 `find docs/sessions -name '*.md' ! -name README.md ! -name OPEN-DEFECTS.md` 逐份对齐」。
> 标题取各文件 H1（未润色）、体积为盘上 KB。⛔ 新增/删除交接文档后**必须刷新本表**（按下表格式补/删一行即可），
> 否则门判红并直接把差集列出来（`+` = 索引漏了 / `-` = 文件已不在）。

| 文件 | 标题 | 日期 | 体积 |
|---|---|---|---:|
| `HANDOFF-TEMPLATE.md` | Handoff 交接模板（复制改名用） | ? | 3K |
| `compact-context-budget-2026-10-07.md` | compact-context-budget 调研报告（2026-10-07） | 2026-10-07 | 8K |
| `edit-of-design-2026-10-07.md` | `edit_of` 真正生效的设计稿（2026-10-07） | 2026-10-07 | 10K |
| `handoff-2026-10-05-authorization-audit-and-inert-defenses.md` | Handoff — 授权栈审计与「声称存在但实际不生效」防线（本窗口） | 2026-10-05 | 37K |
| `handoff-2026-10-05-decor-noise-and-canary-rewiring.md` | handoff — 2026-10-05 星号噪声清理 + 金丝雀改接真实派发路径 | 2026-10-05 | 8K |
| `handoff-2026-10-05-game-source-absorption.md` | 交接 —— Rust 游戏源码吸收窗口（2026-10-05 15:5x ~ 18:52） | 2026-10-05 | 10K |
| `handoff-2026-10-05-miu2d-ra2.md` | handoff — 2026-10-05 — miu2d / rust-alert 吸收轮（确定性纪律 + 涌现指纹） | 2026-10-05 | 11K |
| `handoff-2026-10-05-orphan-governance-and-gate-repair.md` | 交接：孤儿治理收官 + 三道门修复（2026-10-05） | 2026-10-05 | 13K |
| `handoff-2026-10-05-tui-wiring-and-six-defects.md` | handoff — TUI 接线 + 六个真缺陷（2026-10-05） | 2026-10-05 | 41K |
| `handoff-2026-10-06-agent-loop-wiring.md` | handoff — 2026-10-06 把 AgentLoop 的独有能力接到真实执行环 | 2026-10-06 | 8K |
| `handoff-2026-10-06-ai-native-sdlc-absorption.md` | handoff — 吸收 Anthropic《AI-native SDLC playbook》(2026-10-06) | 2026-10-06 | 19K |
| `handoff-2026-10-06-capability-invoke.md` | handoff — 2026-10-06 capability_invoke 接线 + 星号/编码清理 | 2026-10-06 | 6K |
| `handoff-2026-10-06-cleanup-and-defect-triage.md` | handoff — 2026-10-06 磁盘清理 + 交接文档梳理 + P0 数据丢失修复 | 2026-10-06 | 7K |
| `handoff-2026-10-06-cleanup-p0-and-build-governance.md` | handoff — 2026-10-06 收尾：磁盘治理 + P0 注册表数据丢失 + 交接索引 | 2026-10-06 | 10K |
| `handoff-2026-10-06-ntgame-phase1-wiring.md` | 交接：NT-GAME 阶段 1 接线 + 合约补全（D1–D6） | 2026-10-06 | 12K |
| `handoff-2026-10-06-output-distill.md` | handoff — 2026-10-06 工具输出 errors-first 蒸馏（AgentLoop 最后一项能力） | 2026-10-06 | 8K |
| `handoff-2026-10-06-security-wiring-and-shell-guard.md` | 交接 —— 游戏源码吸收 · 第二批（修「尺子」+ 补安全洞） | 2026-10-06 | 13K |
| `handoff-2026-10-07-absorption-rules-and-d16.md` | Handoff — 吸收规则改造 + D-16 最短描述公理（2026-10-07） | 2026-10-07 | 3K |
| `handoff-2026-10-07-debt-ci-and-adjudication.md` | handoff — 债务清账 / CI 真跑 / 三道裁决（窗口收工件） | 2026-10-07 | 10K |
| `handoff-2026-10-07-debt-refresh-and-sync-fix.md` | handoff —— 2026-10-07「债务全量刷新 + 同步修复」窗口（接上午那轮） | 2026-10-07 | 8K |
| `handoff-2026-10-07-debt-round2-sync-fix.md` | handoff —— 2026-10-07「债务第二轮刷新 + 同步修复」窗口 | 2026-10-07 | 9K |
| `handoff-2026-10-07-fake-signal-and-external-absorption.md` | §用户指导：请先读 AGENTS.md（判据）+ §1 全局决策树 + §3 并行公约 | 2026-10-07 | 25K |
| `handoff-2026-10-07-trace-and-honest-increment.md` | handoff —— 2026-10-07「轨迹页 + 诚实增量 + 门复活」窗口 | 2026-10-07 | 8K |
| `handoff-2026-10-08-cli-neobot-scan.md` | 会话交接：CLI 扫描修复 + Captain_Who 吸收（2026-10-08 下午） | 2026-10-08 | 9K |
| `handoff-2026-10-08-ecosystem-audit.md` | Handoff 2026-10-08（ecosystem-audit 窗口） | 2026-10-08 | 5K |
| `handoff-2026-10-08-neobot-n1-n6.md` | handoff — neobot N1~N6 演进轮（2026-10-08） | 2026-10-08 | 7K |
| `handoff-2026-10-08.md` | Handoff 2026-10-08 | 2026-10-08 | 20K |
| `handoff-2026-10-09-capability-source-of-truth.md` | Handoff — 能力真源收敛（S1/S2）+ 外部吸收（openui/showcard） | 2026-10-09 | 8K |
| `handoff-2026-10-09-neobot-host-framework.md` | handoff：neobot 插件化主体框架（2026-10-09 窗口） | 2026-10-09 | 9K |
| `handoff-2026-10-09-neobot-ui-rewrite.md` | handoff — 2026-10-09 UI 重写收尾 | 2026-10-09 | 6K |
| `handoff-2026-10-09-neobot-ui-visual.md` | handoff — 2026-10-09 删树后遗症 + UI 视觉层架构 | 2026-10-09 | 6K |
| `handoff-2026-10-09-p6-absorb-wecom.md` | Handoff — 2026-10-09 上午：P6 迁移 / absorb-node --url / wecom 死码 + 任务2 移交 | 2026-10-09 | 13K |
| `handoff-2026-10-09-trade-kb.md` | 交接：外贸全流程标准数据格式 + 行业数据知识库（NT-TRADE-KB） | 2026-10-09 | 16K |
| `handoff-2026-10-10-capability-plugin-hotplug.md` | Handoff — 能力插件热插拔设计 + 线 A 代理落地（2026-10-10） | 2026-10-10 | 7K |
| `handoff-2026-10-10-unification.md` | Handoff：统一实施（第一性原理）+ 三批提交 + 他窗事件（2026-10-10） | 2026-10-10 | 9K |
| `handoff-2026-10-14-absorb-smoke.md` | Handoff — taste 熔炼＋F1/F2/F3 收口（2026-10-14 晚间） | 2026-10-14 | 3K |
| `handoff-2026-10-14-capability-smelt.md` | Handoff — E 组四能力任务提交＋推理 pilot（2026-10-14） | 2026-10-14 | 1K |
| `handoff-2026-10-14-code-verify-p1.md` | Handoff — E3 P1 代码校验闭环接线（2026-10-14 深夜） | 2026-10-14 | 2K |
| `handoff-2026-10-14-company-harness.md` | Handoff — Company Harness 熔炼（2026-10-14 晚间） | 2026-10-14 | 1K |
| `handoff-2026-10-14-crystal-smelter.md` | Handoff — 晶体连续熔炼回路（外部源×大模型对话→熔炼）2026-10-14 | 2026-10-14 | 4K |
| `handoff-2026-10-14-crystal-starmap-renew.md` | Handoff — 晶体星图＋仿生更新＋后续清单全执行（2026-10-14） | 2026-10-14 | 3K |
| `handoff-2026-10-14-e1-e4.md` | Handoff — E1 修复 + E2 台账 + E3 设计 + E4 定案（2026-10-14 晚间） | 2026-10-14 | 2K |
| `handoff-2026-10-14-resolve-all-2.md` | Handoff — 剩余任务硬解决（2026-10-14 晚间，第二轮） | 2026-10-14 | 2K |
| `handoff-2026-10-14-resolve-all.md` | Handoff — 剩余任务一次性解决（2026-10-14 晚间） | 2026-10-14 | 2K |
| `handoff-2026-10-15-autopilot.md` | Handoff — autopilot Phase 1 落地（2026-10-15 第七窗） | 2026-10-15 | 1K |
| `handoff-2026-10-15-deferred.md` | Handoff — 顺延执行（AI 方式）：注入测试＋molt 执行面＋hooks 旧径＋shield 包（2026-10-15 第六窗） | 2026-10-15 | 4K |
| `handoff-2026-10-15-dpo-wiring.md` | Handoff — P0-DPO 四环接通（2026-10-15 第五窗） | 2026-10-15 | 3K |
| `handoff-2026-10-15-full-plan.md` | 完整剩余任务执行方案 + 长久进化思路（2026-10-15 第四窗，全权负责） | 2026-10-15 | 7K |
| `handoff-2026-10-15-gate-closeout.md` | Handoff — 剩余问题集中调查 + 自我审计 + 实施方案（2026-10-15 第三窗） | 2026-10-15 | 6K |
| `handoff-2026-10-15-merge-gate.md` | Handoff — P0-1 透传证明 + P0-2 分支合并门（2026-10-15 第二窗） | 2026-10-15 | 7K |
| `handoff-2026-10-15-r1-closeout.md` | Handoff — 全量修复收官：R1 真机 DPO 对 1＋双改名＋7/7（2026-10-15 第八窗） | 2026-10-15 | 3K |
| `handoff-2026-10-15-taskgrain.md` | Handoff — 任务粒度 DPO＋空心计数＋verdict（2026-10-15 第九窗） | 2026-10-15 | 2K |
| `handoff-2026-10-15-trl-prompt.md` | Handoff — DPO prompt 键直达 TRL（2026-10-15 第十窗） | 2026-10-15 | 2K |
| `handoff-2026-10-15-verifier-p2p3.md` | Handoff — E3-P2/P3 代码校验执行面 + 生产接线（2026-10-15） | 2026-10-15 | 6K |
| `handoff-2026-10-16-allcap.md` | Handoff 交接 — 全能力审计轮（truth/layer/push-deletions＋元认知探针） (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-audit.md` | Handoff 交接 — 全链路审计＋蜕皮 (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-auditpush.md` | Handoff 交接 — 审计能力总攻轮（门自证覆盖率） (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-autoreply-emotion-destiny.md` | Handoff 交接 — auto-reply 熔炼+情感识别/命格 (2026-10-16) | 2026-10-16 | 4K |
| `handoff-2026-10-16-cleanmelt.md` | Handoff 交接 — 系统清理熔炼补脚本轮 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-direct.md` | Handoff — 直接做轮（2026-10-16，不等他窗） | 2026-10-16 | 2K |
| `handoff-2026-10-16-domain.md` | Handoff 交接 — 全域冗余与缺陷审计轮 (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-efficiency.md` | Handoff — 效率轮（2026-10-16，不等待只留痕） | 2026-10-16 | 2K |
| `handoff-2026-10-16-evo.md` | Handoff 交接 — 实时进化机制轮（handoff→LESSONS 蒸馏器） (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-evolve.md` | Handoff 交接 — 经验/刷新/蜕皮/意识进化 (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-evothree.md` | Handoff 交接 — 推理审计＋daemon环E2E轮 (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-evotwo.md` | Handoff 交接 — 进化机制熔炼轮（Letta/Graphiti→归属三判） (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-fullmandate.md` | Handoff 交接 — 全权执行轮：txt链＋死模块清除 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-fullsweep.md` | Handoff — 全任务推进轮（2026-10-16 09:12–09:25） | 2026-10-16 | 2K |
| `handoff-2026-10-16-iteration.md` | Handoff 交接 — ses_ec2ce44d7ffeJ5UvN5xiYHr9da (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-kb-destiny-closeout.md` | Handoff 交接 — KB维护钩子+命格共情收尾 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-macclean.md` | Handoff 交接 — Mac 清理能力迭代测试轮 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-mega-squeeze-exec.md` | Handoff 交接 — Mega批量熔炼＋榨干＋P1执行 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-molt.md` | Handoff 交接 — 蜕皮垃圾清理轮 (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-owner-delegated.md` | Handoff 交接 — Owner授权自选最优解执行轮 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-pluginmelt.md` | Handoff 交接 — 全插件外部对标熔炼轮 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-16-quality.md` | Handoff — DPO 质量计数器（2026-10-16） | 2026-10-16 | 1K |
| `handoff-2026-10-16-r1live.md` | Handoff — R1 真机闭环＋重复改名清理（2026-10-16） | 2026-10-16 | 2K |
| `handoff-2026-10-16-redundancy.md` | Handoff 交接 — 插件冗余与缺陷迭代轮 (2026-10-16) | 2026-10-16 | 2K |
| `handoff-2026-10-16-signoff-tiers.md` | Handoff — 签字分级制落地（2026-10-16） | 2026-10-16 | 2K |
| `handoff-2026-10-16-verify.md` | Handoff 交接 — 核心建议执行轮：KB核验＋绿板＋接线裁决 (2026-10-16) | 2026-10-16 | 3K |
| `handoff-2026-10-17-context-budget.md` | Handoff — 动态上下文预算 + 多模型域路由（2026-10-17） | 2026-10-17 | 2K |
| `handoff-2026-10-17-cross-node-evolution.md` | Handoff — 跨节点统一进化层实施（2026-10-17） | 2026-10-17 | 4K |
| `handoff-2026-10-17-crystal-first.md` | Handoff — 晶核先试，减少第三方 LLM 非必要调用（2026-10-17） | 2026-10-17 | 2K |
| `handoff-2026-10-17-docs-fusion-fallout.md` | Handoff — docs fusion fallout 收口（2026-10-17） | 2026-10-17 | 6K |
| `handoff-2026-10-17-memory-jev.md` | Handoff — 记忆检索升级 + jev 路由优化（2026-10-17） | 2026-10-17 | 2K |
| `handoff-2026-10-17-neocode-c1-c2-bin.md` | Handoff 交接 — neocode C-1/C-2/A-1b/B-3 bin 侧 + C-2 lib 协作 | 2026-10-17 | 8K |
| `handoff-2026-10-17-nt-icons.md` | Handoff — neotrix 统一图标集（nt-icons，13 枚） | 2026-10-17 | 8K |
| `handoff-2026-10-17-phase3-consumer-wiring.md` | Handoff — PLAN-CROSS-NODE-EVOLUTION Phase 3 生产消费者接线 + 门进 CI（2026-10-17 夜） | 2026-10-17 | 16K |
| `handoff-2026-10-17-plan-cross-node-phase0-3.md` | Handoff — PLAN-CROSS-NODE-EVOLUTION Phase 0–3 全量实施（2026-10-17） | 2026-10-17 | 12K |
| `handoff-2026-10-17-trade-procurement-complete.md` | NeoTrix 会话交接 — 贸易采购 MVP 全面收工（2026-10-17） | 2026-10-17 | 8K |
| `handoff-2026-10-17-trade-procurement-gateway.md` | NeoTrix 会话交接 — 贸易采购 MVP + 网关贸易代理（2026-10-17） | 2026-10-17 | 8K |
| `handoff-2026-10-17-trade-procurement-p1-complete.md` | NeoTrix 会话交接 — 贸易采购 P1 阶段全部落地（2026-10-17） | 2026-10-17 | 5K |
| `handoff-2026-10-17-trade-web-evolution-cli.md` | Handoff — 贸易侧收口 + 进化 CLI 接线提交（2026-10-17） | 2026-10-17 | 6K |
| `handoff-2026-10-17-unified-evolution.md` | Handoff — 跨节点统一进化建议系统（l6_meta/nt_core_self 单源整合） | 2026-10-17 | 6K |
| `handoff-2026-10-17-wave-a.md` | Handoff — Wave A 纯规则实施（2026-10-17） | 2026-10-17 | 4K |
| `handoff-2026-10-18-trade-procurement-p2.md` | NeoTrix 会话交接 — 贸易采购 P2 收口 + P3-3 审计日志；E2E 抓出关联反序 bug（2026-10-18） | 2026-10-18 | 8K |
| `handoff-2026-10-19-benchfix-absorbcleanup.md` | Handoff — 未决裁决 / 吸收清零复核 / bench 名实修复（2026-10-19 深夜） | 2026-10-19 | 38K |
| `handoff-20260927-final.md` | 交接 · 卡死/内存专项 + 长尾修复（2026-09-27 收口） | 2026-09-27 | 7K |
| `handoff-20260928-algo-extraction.md` | handoff — 算法萃取 + 目录归档（2026-09-28） | 2026-09-28 | 36K |
| `handoff-20260928-consolidated.md` | Handoff — 剩余任务汇总（供单窗口统一修复，2026-09-28） | 2026-09-28 | 11K |
| `handoff-20260928-merge-readiness.md` | MERGE-READINESS — `fix/bitemporal-and-layer-ratchet` → 主干 | 2026-09-28 | 3K |
| `handoff-20260928-new-window-opening.md` | …在这里跑真实命令，最后 git worktree remove --force "$W" | 2026-09-28 | 7K |
| `handoff-20260928-ratchet-final.md` | Handoff — 2026-09-28 分层门棘轮收口（101 → 8） | 2026-09-28 | 4K |
| `handoff-20260929-absorption-round2.md` | Handoff — 第二轮外部吸收 + 幻影门拆除（2026-09-29） | 2026-09-29 | 9K |
| `handoff-20260929-b2-noise-final.md` | 交接：B-2 Noise IKpsk2 重写收口（2026-09-29） | 2026-09-29 | 21K |
| `handoff-20260929-salvage-archive.md` | 交接件 — 抢救性归档窗口（2026-09-29） | 2026-09-29 | 12K |
| `handoff-20260930-second-tree-final.md` | Handoff — 第二棵树 B 方案收官（2026-09-30） | 2026-09-30 | 9K |
| `handoff-20260930-silentfix-imstop.md` | Handoff — 静默失败契约收尾 + IM outbox 毒行修复（2026-09-30） | 2026-09-30 | 7K |
| `handoff-20260930-tier1-struct-pilot.md` | handoff — tier1 struct 归并试点（15 个） | 2026-09-30 | 10K |
| `handoff-20261001-msg-copy-and-theme-fix.md` | 交接 — neobot-ui 补缺陷窗口（2026-10-01 续） | 2026-10-01 | 12K |
| `handoff-20261001-ui-layout-goal-correction.md` | 交接：NeoBot 交付路径 UI 重构（2026-10-01） | 2026-10-01 | 9K |
| `handoff-20261001-unified-reconcile.md` | 统一归并：两份交接的冲突裁决与统一队列（2026-09-30） | 2026-10-01 | 5K |
| `handoff-20261003-my-overwrite-incident.md` | 事故记录：批量机械改写 + `git checkout --` 覆盖他窗 WIP（2026-10-03） | 2026-10-03 | 4K |
| `handoff-20261012-pixel-dragons-dragon-anatomy.md` | Handoff 2026-10-12: 像素龙图集 + 教程提炼画龙能力 | 2026-10-12 | 2K |
| `handoff-20261012-pixel-dragons-plugin.md` | Handoff 2026-10-12: 像素龙能力插件化 | 2026-10-12 | 3K |
| `handoff-20261012-six-sources.md` | Handoff — 六源吸收 + EvolutionVerifier 接线（2026-10-12） | 2026-10-12 | 4K |
| `handoff-20261013-musespark-main.md` | Handoff — muse-spark 主窗全天（2026-10-13）：REA 取证 → 12+4 源吸收 → P0/P1/P2/加密/壳 | 2026-10-13 | 4K |
| `handoff-20261013-nine-sources-t1t10.md` | Handoff — 9源吸收 + T1–T10 并行落地（2026-10-13 夜） | 2026-10-13 | 3K |
| `handoff-20261014-t12-t13-b3b4-w1.md` | Handoff — 2026-10-14 T12/T13 + B3/B4/W1 批（feat/multi-agent-absorb-2026-10-14 批次窗） | 2026-10-14 | 12K |
| `handoff-4b-speedup-20261015.md` | Handoff：4B 提速定稿 + 9B 质量档 + EfficientThink intake（2026-10-15） | 2026-10-15 | 3K |
| `handoff-EVO04-browse-20260926.md` | EVO-04 高速浏览器环 Spec（抄 browser-use / jev-ultrafast） | 2026-09-26 | 5K |
| `handoff-S39-20260926.md` | §39 交接提示词（2026-09-26，补齐 handoff-generative-20260924 预告） | 2026-09-26 | 2K |
| `handoff-absorb-20261009-final.md` | 核心建议 TODO —— 2026-10-09 收工交接 | 2026-10-09 | 8K |
| `handoff-absorb-20261009.md` | Handoff — 2026-10-09 外部吸收批次（8 源 · 2 强化） | 2026-10-09 | 4K |
| `handoff-absorb-batch-2026-10-14.md` | Handoff 交接：吸收批 E1–E10＋蓝图（2026-10-14） | 2026-10-14 | 5K |
| `handoff-absorb-batch16-rea-2026-10-15.md` | 交接：REA 全仓库熔炼 + 16 源批次吸收 + 两处接线（2026-10-15） | 2026-10-15 | 3K |
| `handoff-absorption-b4-2026-10-12.md` | handoff — 外部吸收批次 B4（2026-10-12） | 2026-10-12 | 11K |
| `handoff-absorption-final-2026-10-09.md` | handoff · 2026-10-09（四批收尾）· 外部吸收 | 2026-10-09 | 7K |
| `handoff-absorption-neobot-2026-10-08.md` | Handoff 2026-10-08（absorption-batch-neobot 窗口） | 2026-10-08 | 4K |
| `handoff-absorption-round24-20260930.md` | handoff — ABSORPTION-ROUND24 / 调用图 G4 + G6 + 两个 P0（一修一待签）（2026-09-30） | 2026-09-30 | 9K |
| `handoff-ai-continue-2026-10-15.md` | Handoff 2026-10-15（AI 自主顺延：CLI 接线闭环 + 他窗破环记录） | 2026-10-15 | 2K |
| `handoff-b2b3-p04-2026-10-14.md` | Handoff：B2 全线 + B3 看门统一 + P0-4 单飞（2026-10-14 晚） | 2026-10-14 | 5K |
| `handoff-backend-gaps-2026-10-12.md` | Handoff — neobot 后端五缺口补齐 + DS Bot 取源（2026-10-12） | 2026-10-12 | 7K |
| `handoff-batch16-20-2026-10-15.md` | Handoff — 20 源熔炼批次（2026-10-15） | 2026-10-15 | 11K |
| `handoff-bin-breakage-2026-10-14.md` | 报告：`neobot` bin 在 HEAD 断裂（他窗提交，非本窗修，2026-10-14 晚） | 2026-10-14 | 3K |
| `handoff-build-cache-opt-2026-10-09.md` | Handoff — 构建缓存/体积优化（2026-10-09） | 2026-10-09 | 20K |
| `handoff-build-perf-dering-2026-10-09.md` | Handoff — 构建缓存/编译速度 + 跨层解环（2026-10-09） | 2026-10-09 | 7K |
| `handoff-capability-seam-2026-10-15.md` | Handoff：Rust核/Python脚本分工落地 + 全链路标准统一（2026-10-15） | 2026-10-15 | 2K |
| `handoff-cdp-wiring-2026-10-17.md` | 交接：CDP 真后端接线轮（2026-10-17） | 2026-10-17 | 10K |
| `handoff-cleanup-puremac-absorb.md` | Handoff — cleanup-puremac-absorb | ? | 4K |
| `handoff-closeout-2026-10-14.md` | Handoff 2026-10-14（窗口：全权执行前窗遗留 5 项） | 2026-10-14 | 4K |
| `handoff-cocoons-health-20260928.md` | Handoff — 晶体核心基础健康修复（2026-09-28 第 3 次会话） | 2026-09-28 | 12K |
| `handoff-codemap-20260927.md` | NeoTrix 全域 Code Map（2026-09-27，只读侦察＋本窗裁决） | 2026-09-27 | 8K |
| `handoff-commit-gate-2026-10-09.md` | handoff · 2026-10-09 · 外部四仓吸收（提交步） | 2026-10-09 | 5K |
| `handoff-commit-only-2026-09-29.md` | 共享 index 下的提交纪律：`git commit --only`（2026-09-29 两次实测事故） | 2026-09-29 | 3K |
| `handoff-consolidate-all-windows-20260928.md` | Handoff · 单窗口汇总（2026-09-28 收口）— 请由**单一窗口**统一修复 | 2026-09-28 | 11K |
| `handoff-core-exec-2026-10-15.md` | Handoff 2026-10-15（核心建议执行：D4/D6/D7 + mutants 全杀） | 2026-10-15 | 1K |
| `handoff-core-plugin-full-2026-10-12.md` | Handoff — Esc 阶梯吸收 + 全仓核心/插件梳理扩展（2026-10-12 第三窗口） | 2026-10-12 | 3K |
| `handoff-crystal-consolidate-20260928.md` | Handoff — 晶体核心统一收口（2026-09-28 第 5 次会话） | 2026-09-28 | 11K |
| `handoff-crystal-inference-20261014.md` | 交接 2026-10-14 — 晶体基础推演能力（吸收→实现→验证→提交→蓝图） | 2026-10-14 | 3K |
| `handoff-d2-wave3-and-map-reconcile-2026-10-09.md` | handoff — D2 Wave-3 + map-reconcile 修复（2026-10-09 收工） | 2026-10-09 | 18K |
| `handoff-decision-20260927.md` | 需人工决策项 · 技术决策书 (2026-09-27) | 2026-09-27 | 6K |
| `handoff-decompose-parity-20260930.md` | 交接：原子拆解 + 行为对位（建议 2 关闭）— 2026-09-30 | 2026-09-30 | 22K |
| `handoff-dedsh-plan-2026-10-14.md` | Handoff：对标重构 + bin parked 回绿（2026-10-14 深夜，主决断执行） | 2026-10-14 | 3K |
| `handoff-desktop-framework-2026-10-13.md` | Handoff — nt-desktop 快速构建框架 + 三仓熔炼（2026-10-13） | 2026-10-13 | 3K |
| `handoff-dialog-spec-20260927.md` | 对话面修复＋格式 Spec（2026-09-27，D/Z/W 三 lane） | 2026-09-27 | 2K |
| `handoff-dir-arch-20260927.md` | Handoff — 2026-09-27 目录架构统一轮 | 2026-09-27 | 10K |
| `handoff-disease-list-20260927.md` | 待修复清单 (2026-09-27) — 卡死/内存爆炸专项 | 2026-09-27 | 36K |
| `handoff-dual-absorb-2026-10-13.md` | Handoff 双源熔炼双开（rtk + answer-me-with-html） | 2026-10-13 | 5K |
| `handoff-eval-todo-revise-2026-10-13.md` | 评测：后续任务调整 + 交接合理性 + 修订todo（2026-10-13） | 2026-10-13 | 5K |
| `handoff-evo-20260926.md` | NeoTrix 统一进化迭代（2026-09-26，34 源吸收 → 路线 → 版本 → 归档 → 清单） | 2026-09-26 | 19K |
| `handoff-evo-t1-t2-2026-10-14.md` | Handoff: E7 B3 沙箱对照测试 + 架构蓝图（2026-10-14） | 2026-10-14 | 1K |
| `handoff-evolution-20260929.md` | 收尾交接 —— 进化实验接线 + L1 备件清理（2026-09-29） | 2026-09-29 | 5K |
| `handoff-evolution-loop-wiring-2026-10-17.md` | 交接：`evolution_loop` 接线诊断（2026-10-17 17:30 实测） | 2026-10-17 | 8K |
| `handoff-exec-chain-2026-10-16.md` | Handoff — 执行链收尾（2026-10-16 上午） | 2026-10-16 | 5K |
| `handoff-f1f2f3-dogfood-2026-10-16.md` | Handoff：F1/F2/F3 + dogfood（2026-10-16 上午） | 2026-10-16 | 3K |
| `handoff-fiveentity-20260923.md` | Handoff：五实体蓝图窗（fiveentity，2026-09-23） | 2026-09-23 | 7K |
| `handoff-followup-2026-10-15.md` | Handoff 2026-10-15（后续任务依次执行完毕） | 2026-10-15 | 1K |
| `handoff-followup-rsi-2026-10-14.md` | 后续任务清单：RSI 熔炼收尾之后（2026-10-14 立项） | 2026-10-14 | 4K |
| `handoff-freebuff-cli-plugin-2026-10-08.md` | Handoff · 外部 CLI agent 插件（freebuff）接入收口 — 2026-10-08 | 2026-10-08 | 21K |
| `handoff-gap1-r1-2026-10-14.md` | Handoff：R1 parity 分析→GAP-1 落地 + 完整 TODO consolidation（2026-10-14 午后） | 2026-10-14 | 4K |
| `handoff-gap2b1-m3a-2026-10-14.md` | Handoff：GAP-2B 决策 → B1 穿透落地 → GAP-3 落表 → M3-a 活线（2026-10-14 午后） | 2026-10-14 | 5K |
| `handoff-generative-20260924.md` | Handoff — 生成式觉醒窗全量交接（2026-09-24 10:50，新对话从此接） | 2026-09-24 | 66K |
| `handoff-generative-awaken-kev-ab.md` | Handoff — generative awaken / kev A/B / verify / arch3 | ? | 10K |
| `handoff-genoffice-plugin-2026-10-08.md` | Handoff — genoffice 插件能力接入（窗口 fledge-alpha-free） | 2026-10-08 | 19K |
| `handoff-global-todo-20260926.md` | NeoTrix 全域待解决任务清单（2026-09-26，只列清单不动） | 2026-09-26 | 13K |
| `handoff-greenchain-2026-10-15.md` | Handoff 2026-10-15（AI 顺延：隔离验证绿链 + 两笔未合入修复的 patch 化） | 2026-10-15 | 2K |
| `handoff-grokbot-rea-2026-10-13.md` | Handoff — Grok Bot 四源 REA 逆向 + 吸收（2026-10-13） | 2026-10-13 | 6K |
| `handoff-hf-batch-absorb-20260928.md` | Handoff — HF 12 候选数据集吸收（2026-09-28） | 2026-09-28 | 6K |
| `handoff-illusion-cleanup-2026-10-15.md` | Handoff 2026-10-15（全权处置：假象辨伪 + 剩余问题归零） | 2026-10-15 | 4K |
| `handoff-illusion-sweep-2026-10-15.md` | Handoff：假象清理 + R4b 前置全齐（2026-10-15，主令一次性解决） | 2026-10-15 | 3K |
| `handoff-jailbreak-taxonomy-2026-10-19.md` | Handoff：破甲家族分类学接入输入入口（4 族/8 类/18 叶 + 编码还原） | 2026-10-19 | 13K |
| `handoff-l5-merge-phase0-2026-10-13.md` | Handoff — L5 双核心合并 Phase 0（2026-10-13） | 2026-10-13 | 3K |
| `handoff-layout-consolidation-20261013.md` | Handoff: 目录架构梳理与整合（layout-consolidation-20261013） | 2026-10-13 | 24K |
| `handoff-layout-spec-20260927.md` | 对话流＋多模态最优解排版格式（2026-09-27，调研收敛版） | 2026-09-27 | 5K |
| `handoff-leftover-fix-2026-10-14.md` | Handoff：遗留统一修复（null 收敛 + hyper 实证 + R2 复核，2026-10-14 晚） | 2026-10-14 | 3K |
| `handoff-llm-usage-stream-2026-10-19.md` | Handoff：LLM 流式 usage 全链修复（usage-stream 窗口，2026-10-19） | 2026-10-19 | 11K |
| `handoff-loop-20250925.md` | Handoff — 采矿循环窗 + 抖音任务（2026-09-25 晚，新对话从此接） | 2025-09-25 | 4K |
| `handoff-loop-20260927.md` | Handoff Loop 20260927 — 长循环执行证据（owner 直令循环到全绿） | 2026-09-27 | 25K |
| `handoff-maturity-final-2026-10-16.md` | Handoff：neobot 运行时 + Tauri 壳成熟度清扫（2026-10-16 晚，本轮收尾） | 2026-10-16 | 8K |
| `handoff-maturity-sweep-2026-10-16.md` | Handoff：成熟度清扫轮（2026-10-16 午后–晚） | 2026-10-16 | 5K |
| `handoff-medical-absorb-20260928.md` | Handoff — 医患对话疾病集吸收进晶体核心（2026-09-28） | 2026-09-28 | 8K |
| `handoff-memory-dream-audit-2026-10-12.md` | Handoff — 记忆/梦境层审计 + canmi 落地面熔炼（2026-10-12） | 2026-10-12 | 28K |
| `handoff-mimo-rlenv-absorb-20260928.md` | Handoff — MiMo-V2.6-RL-oss 训练环境吸收进晶体核心（2026-09-28） | 2026-09-28 | 8K |
| `handoff-model-9b-q4km-2026-10-15.md` | Handoff — 9B-Q4_K_M 模型落地（2026-10-15） | 2026-10-15 | 4K |
| `handoff-neobot-absorption-20260928.md` | Handoff · NeoBot 侧边栏/IM 吸收轮（单窗口汇总收口） | 2026-09-28 | 13K |
| `handoff-neobot-desktop-20260930.md` | handoff — neobot-desktop 重建会话（2026-09-30） | 2026-09-30 | 7K |
| `handoff-neobot-selfhosted-ui-20261001.md` | Handoff — 商用自持前端（neobot-ui）重构收尾 | 2026-10-01 | 9K |
| `handoff-neocli-dsh-tui-2026-10-12.md` | Handoff — neoCLI 吸收 dsh-TUI（2026-10-12 窗口） | 2026-10-12 | 6K |
| `handoff-neocli-dsh-tui-continue-2026-10-12.md` | Handoff — neoCLI 差量吸收 + 核心/插件梳理（2026-10-12 续接窗口） | 2026-10-12 | 5K |
| `handoff-neocli-final-2026-10-13.md` | Handoff — neocli 进化全程（2026-10-13 定稿） | 2026-10-13 | 6K |
| `handoff-neobot-pet-openui-2026-10-19.md` | Handoff — neobot 桌宠 / 生成式面板 / 真窗复验（2026-10-19） | 2026-10-19 | 26K |
| `handoff-neocode-2026-10-16-w4-complete.md` | Session Log — neocode W3/W4 收官（2026-10-16） | 2026-10-16 | 5K |
| `handoff-neocode-2026-10-16.md` | Handoff — neocode 完整成熟收官（2026-10-16） | 2026-10-16 | 4K |
| `handoff-neocode-c1c2-osc-2026-10-19.md` | Handoff — neocode C1C2 收官 ＋ dsh/blender/zcode 三源吸收（OSC 通知窗口）— 2026-10-19 | 2026-10-19 | 12K |
| `handoff-neocode-release-2026-10-16.md` | handoff-neocode-release-2026-10-16 | 2026-10-16 | 2K |
| `handoff-neocode-release2-2026-10-16.md` | handoff-neocode-release2-2026-10-16 | 2026-10-16 | 1K |
| `handoff-neocode-release3-2026-10-17.md` | handoff-neocode-release3-2026-10-17 | 2026-10-17 | 1K |
| `handoff-neocode-release4-2026-10-17.md` | handoff-neocode-release4-2026-10-17 | 2026-10-17 | 2K |
| `handoff-neocode-scroll-gate-2026-10-16.md` | handoff-neocode-scroll-gate-2026-10-16 | 2026-10-16 | 2K |
| `handoff-neocode-spec-fix-2026-10-16.md` | handoff-neocode-spec-fix-2026-10-16 | 2026-10-16 | 2K |
| `handoff-neocode-waveA-complete-2026-10-17.md` | handoff-neocode-waveA-complete-2026-10-17 | 2026-10-17 | 4K |
| `handoff-nt-pet-unwrap-notice.md` | 知会：`nt_pet.rs` 2 处 `.unwrap()` 待修（属另一窗口在途特性，我未改） | ? | 3K |
| `handoff-ntbrowse-20260923.md` | Handoff：自研浏览器内核 + Lingee 收割（2026-09-23 早） | 2026-09-23 | 3K |
| `handoff-ntcode-tauri-api.md` | ntcode 桌面 App 构建交接 | ? | 8K |
| `handoff-nth-2026-10-12.md` | Handoff — NTH 架构四阶段落地（收尾窗口） | 2026-10-12 | 13K |
| `handoff-office-internal-2026-10-14.md` | Handoff — office 内部能力面自研补齐（窗口：主窗 2026-10-14） | 2026-10-14 | 9K |
| `handoff-office-plugin-wordcraft-2026-10-12.md` | Handoff — office 插件能力单能力面重构 + wordcraft 第二后端（窗口：opencode/space-bunny-free） | 2026-10-12 | 20K |
| `handoff-openui-f9-2026-10-19.md` | Handoff — OpenUI F9 接线（nsh/nanoui 熔炼，Generative UI）（opencode 窗口） | 2026-10-19 | 24K |
| `handoff-p04-desktop-alignment-2026-10-13.md` | P0-4 对齐包：桌面壳会师（2026-10-13，我方发起） | 2026-10-13 | 5K |
| `handoff-p04-singleflight-2026-10-14.md` | Handoff：P0-4 单飞关闭（2026-10-14，用户取消 Oct 16 时钟） | 2026-10-14 | 3K |
| `handoff-plan-p2p4-r2-gates-2026-10-16.md` | Handoff：Plan P2–P4 + R2 四扇门（2026-10-16 夜） | 2026-10-16 | 4K |
| `handoff-prompt-next-2026-10-15.md` | 交接提示词（下一窗口直接粘贴开工） | 2026-10-15 | 3K |
| `handoff-quantum-sharing-2026-10-09.md` | handoff · 2026-10-09（第二批）· 量子态共享 + CI 影响面映射器 | 2026-10-09 | 5K |
| `handoff-queue-sweep-2026-10-16-pm.md` | Handoff：全队列清扫（2026-10-16 午后，用户指令：依次执行直到完成） | 2026-10-16 | 4K |
| `handoff-quota-n61-closure-2026-10-11.md` | 交接：N6.1 额度链路闭环 · 2026-10-11 | 2026-10-11 | 8K |
| `handoff-qwen-mm-20260928.md` | Handoff — Qwen-MM-Plugins 吸收（A+B+C 全做）· 2026-09-28 | 2026-09-28 | 30K |
| `handoff-r1exit-dedsh-2026-10-14.md` | Handoff：销时间门 → R1 回放出口 → R2 静态队列 → 去 DSH 验收（2026-10-14 晚） | 2026-10-14 | 3K |
| `handoff-r2-3-r3-2026-10-15.md` | Handoff：T-R2-3 已实现未提交 + R3 票据（2026-10-15，主令一次性解决） | 2026-10-15 | 5K |
| `handoff-r2first-2026-10-14.md` | Handoff：R2 首扇落地（set_turn_status 契约，2026-10-14 晚） | 2026-10-14 | 2K |
| `handoff-r2second-r4bdesign-2026-10-15.md` | Handoff：R2 次扇 + R4b 设计前置 + 外部项到期建议（2026-10-15 凌晨） | 2026-10-15 | 3K |
| `handoff-r3-done-r4c1-2026-10-15.md` | Handoff：R3 全链落定 + R4c-1 待验（2026-10-15，主令顺延执行） | 2026-10-15 | 5K |
| `handoff-rea-absorb-2026-10-11.md` | Handoff — morluto/rea 吸收会话（2026-10-11） | 2026-10-11 | 9K |
| `handoff-rea-dogfood-2026-10-11.md` | Handoff — REA dogfood: DSH 生态逆向重构 neobot（2026-10-11） | 2026-10-11 | 39K |
| `handoff-release-round-2026-10-16.md` | Handoff：发布矩阵 + R4c/d 执行单 + CLI 审批面（2026-10-16 夜） | 2026-10-16 | 2K |
| `handoff-remaining-investigation-2026-10-15.md` | Handoff 2026-10-15（剩余问题集中调查 + 自审 + 门七处缺陷） | 2026-10-15 | 3K |
| `handoff-remaining-jadx-2026-10-15.md` | Handoff 2026-10-15（遗留任务审计 + jadx adapter 落地） | 2026-10-15 | 2K |
| `handoff-resume-2026-10-15.md` | Session 2026-10-15（重启恢复 + 竞态修复 + 门全绿） | 2026-10-15 | 1K |
| `handoff-rsi-absorb-2026-10-14.md` | Handoff: awesome-rsi 熔炼到 RSI 能力 (R2–R10) — 2026-10-14 | 2026-10-14 | 6K |
| `handoff-rsi-rea-cycle-2026-10-12.md` | Handoff — RSI↔REA 正循环进化会话（2026-10-12） | 2026-10-12 | 20K |
| `handoff-rsi-rea-xrefs-2026-10-13.md` | 收工交接：RSI↔REA 闭环 + REA 证据/xrefs + 治理门 (2026-10-13) | 2026-10-13 | 2K |
| `handoff-s-audit0927.md` | Handoff — 结构性审计线（cycle `audit0927` / `audit0927b`） | ? | 7K |
| `handoff-s000.md` | Handoff s000 — main.rs 战斗簇拆分进行中（3 个重复定义待删） | ? | 10K |
| `handoff-s001.md` | Handoff s001 最终版：吸收＋执行＋M1–M7（2026-09-22 关窗） | ? | 1K |
| `handoff-scripts-skills-unify-20261017.md` | Handoff 交接 — scripts/ 与 skills/ 统一融入 plugins/ | 2026-10-17 | 6K |
| `handoff-search-miss-2026-10-09.md` | handoff · 2026-10-09（第三批）· 检索面接通 + 未命中账本 | 2026-10-09 | 5K |
| `handoff-secondtree-reflow-20260930.md` | handoff — 第二棵树 B 方案 第 2/8、3/8 模块回流（2026-09-30） | 2026-09-30 | 11K |
| `handoff-seq-2026-10-16.md` | Handoff 2026-10-16（后续任务依次执行完毕） | 2026-10-16 | 1K |
| `handoff-ses-2026-10-16-p1-trade-read.md` | 会话交接 — P1 贸易读子集持久化（SIM-67/SIM-68） | 2026-10-16 | 4K |
| `handoff-smelt-iterate-2026-10-16.md` | Handoff — 熔炼/迭代窗口 2026-10-15~16（收工） | 2026-10-16 | 4K |
| `handoff-social-access-20261003.md` | handoff — social_access 缺陷修复与生产接线（2026-10-03） | 2026-10-03 | 21K |
| `handoff-spire-restore-20260923.md` | 跨会话字条：neotrix-spire 恢复（2026-09-23 夜） | 2026-09-23 | 1K |
| `handoff-supplement-2026-10-15.md` | Handoff 2026-10-15（补充：registry 登记 + find 时间谓词失效） | 2026-10-15 | 2K |
| `handoff-symbols-20261012.md` | 符号合集窗口交接（2026-10-12） | 2026-10-12 | 2K |
| `handoff-t-r4b2-bin-final-2026-10-15.md` | Handoff：T-R4b-2 wait 端点 + bin 终决摘除（2026-10-15，主令即刻解决） | 2026-10-15 | 3K |
| `handoff-t-r4b3-bin-final-2026-10-15.md` | Handoff：T-R4b-3 per-turn 跳旋钮 + bin 终决（2026-10-15，主令一次性修复） | 2026-10-15 | 3K |
| `handoff-t-r4b4-chat-2026-10-15.md` | Handoff：T-R4b-4 CLI 聊天伴侣 + clamp 下沉 + hub 闸立（2026-10-15，主授权） | 2026-10-15 | 3K |
| `handoff-test-debt-20260928.md` | Handoff — 剩余三笔债（含精确诊断，2026-09-28） | 2026-09-28 | 8K |
| `handoff-to-browser-window.md` | 喊话 browser 窗口：三处调用点缺参，请补齐（owner 明确不让我代修） | ? | 2K |
| `handoff-trade-cut-2026-10-20.md` | Handoff — 外贸电商切割为独立可部署产品（nt-trade 9 提交）+ 部署架构/基准/安全/Runbook + 4 ADR（2026-10-20） | 2026-10-20 | 11K |
| `handoff-trade-store-2026-10-16.md` | Handoff：trade+store 实施 + 吸收档落账（2026-10-16 晚） | 2026-10-16 | 3K |
| `handoff-trendshift-absorb-2026-10-09.md` | Handoff — trendshift 吸收 + 能力真源 S1–S4 收敛（2026-10-09） | 2026-10-09 | 10K |
| `handoff-trendshift-allboards-2026-10-19.md` | Handoff：trendshift 全榜 + 用户批次熔炼（opencode 窗口，2026-10-19） | 2026-10-19 | 57K |
| `handoff-2026-10-22-trendshift-momentum.md` | Handoff：trendshift 跨榜动量 / 主题脉冲派生层（2026-10-22） | 2026-10-22 | 12K |
| `handoff-2026-10-22-parallel-absorb.md` | Handoff：并行吸收轮（ECC 注入预算 / Graphify 边置信 / claude-mem 披露 / Trendshift 派生） | 2026-10-22 | 4K |
| `handoff-type-fusion-20260929.md` | Handoff — 类型自动融合器 nt_fuse_types.py（2026-09-29） | 2026-09-29 | 3K |
| `handoff-ui-opt-20260927.md` | 通用 UI 优化建议全集（2026-09-27，调研＋对标＋落地状态） | 2026-09-27 | 2K |
| `handoff-undo-and-gate-selftest-2026-10-12.md` | Handoff — 撤销栈吸收 + 执行 P0-2（门 selftest）（2026-10-12 第四窗口） | 2026-10-12 | 3K |
| `handoff-unified-hotplug-2026-10-13.md` | Handoff — 统一热插拔收尾（2026-10-13 本窗） | 2026-10-13 | 5K |
| `im-slash-commands-audit-2026-10-07.md` | 审计报告：IM/stop、`edit_of`、桌面斜杠指令、`nt_smoke.sh`（2026-10-07） | 2026-10-07 | 7K |
| `im-stop-design-2026-10-07.md` | IM `/stop` 兑现设计（2026-10-07） | 2026-10-07 | 9K |
| `neobot-usage-quota-design-2026-10-07.md` | neobot 用量/额度对齐点设计稿（2026-10-07） | 2026-10-07 | 12K |
| `nt-smoke-orchestration-2026-10-07.md` | nt_smoke.sh 编排验证 — 2026-10-07 | 2026-10-07 | 3K |
| `report-2026-10-16-autoreply-emotion-destiny.md` | 迭代总结报告 — auto-reply 熔炼 + 情感识别/命格 (2026-10-16) | 2026-10-16 | 5K |
| `report-2026-10-16-iteration.md` | 迭代总结报告 — 2026-10-16 会话（ses_ec2ce44d7ffeJ5UvN5xiYHr9da） | 2026-10-16 | 5K |

## 维护纪律

- **新增交接**：写入当月子目录 `docs/sessions/<YYYY-MM>/handoff-<窗口>.md`（2026-10-17 熔炼后约定），
  然后在本文件「全量清单」补一行（文件名/标题/日期/体积，按名排序即可）——不补门会红。
- **删除/改名**：同步删 / 改本表对应行（避免「仅在索引里」判红）。
- **主题表（人工精选）**：可选加分项，不是判据；值得被指路的交接才进。
- **缺陷**：一律落本目录 `OPEN-DEFECTS.md`（单一入口）。
- **收工**：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp` 留章（见 AGENTS.md 收工义务）。
