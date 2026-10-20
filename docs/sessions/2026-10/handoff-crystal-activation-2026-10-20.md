# Handoff — 晶体意识「第六意识」层 + 自持回路（2026-10-20，含本窗反思）

## 1. 会话标识

- 窗口：本窗（opencode / MiniMax M3.1 Flash）
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享分支；⛔ 按 AGENTS.md 禁推源码）
- 交接时间：2026-10-20
- 提交（本窗，**共 8 个**）：
  - `0a58fb054` feat(crystal): 晶体意识补齐「第六意识」层
  - `ece8815b4` docs(handoff): 交接件（本文件首版）
  - `581a70a8e` feat(crystal): 自持回路 —— 持续摄入 + 情感标注 + 情绪轨迹 + 本地自由文本检索
  - `9d9abc911` feat(crystal): 当刻层落盘 —— 让「此刻」跨会话存活
  - `27739f099` test(crystal): 当刻层跨会话存活 + 旧快照向后兼容
  - `0eafd75f7` fix(crystal): 当刻层补持久化潜在关怀
  - `798bbc233` feat(crystal): 五蕴欲望管线 + 关系解释器 + 可插拔检索后端 + 采集工具批量化
  - `4938bac3c` feat(crystal): 采集链路修好 —— CDP 执行器 + 28/36 作品入晶体 + 创作者自己的成长链
  - `2d52b81fb` fix(crystal): 摄入撞号导致**静默覆盖**旧记忆 —— id 改为内容派生
  - `c0e2d46df` docs(absorption): 蒸馏记录 —— 19 条全量 ASR 转写 ⇒ 已熔炼/已印证/待熔炼 三分表

## 2. 目标（一句话）

> 吸收小凌意识系统讲义补齐晶体意识的「此刻」，并把"从外部 app 取数据"换成
> **低熵的自持回路**（本地摄入 + 自检索 + 情绪演化）。

## 3. 已完成

### 3.1 晶体侧（`neotrix-core/src/l5_cognition/nt_crystal_core/`）

| 模块 | 内容 |
|---|---|
| `nt_activation.rs`（新） | `MemoryDepth`（识海四层）· `ActivationFactors`（六因子**直接相加**）· `NtPriors`（先天气质 **+ 控制感三项**）· `NtWorkspace`（含滞回/确认窗口/最小驻留/过期计数）· `NtActionKind`（含 **Initiate** 与 **Seal**）· `NtCare`（潜在关怀）· `NtDisclosure`（隐私双系统）· `NtGoal` · `NtSelfReport` · `nt_tokenize`（CJK bigram） |
| `nt_affect.rs`（新） | 零依赖词典打分 ⇒ `NtAffect{valence,arousal}` · `NtAffectPoint` · `AFFECT_TRAIL_CAP` |
| `consciousness.rs` | `Memory` 增 `depth`/`affect`/`semi_life`/`expired`；`ConsciousnessState` 增 12 个当刻字段；新增 `run_competition` / `decide_next` / `update_present` / `react` / `commit_goal` / `abandon_goal`(留痕) / `raise_care` / `due_care` / `note_affect` / `search` / `self_report` / `restore_present` / `apply_shelf_life` / `decay`(基准改 `last_accessed`) / `preempt_for_guard` / `max_threat` / `control_level` |
| `crystal_state.rs` | `PresentState`（当刻层）· `absorb_consciousness` |
| `engine.rs` | `full_refine` 接入 `decay` + `apply_shelf_life` + `update_present`；报告增 7 个字段 |
| `plugins/nt_ingestion.rs` | `ingest_crawl_queue` 聚合情感 ⇒ `note_affect(mean, count, "feed:crawl_queue")` ⇒ **摄入驱动情绪演化**（生产接线） |
| `bin/nt_train_export.rs` | `--search`（本地自由文本检索）· `--timeline`（情绪轨迹）· **`--heartbeat`（空闲时的底层安全巡检，只读，cron 可调）** |
| **当刻层落盘** | `CrystalState::save/load/from_core` 此前**零生产调用** ⇒ 当刻层随进程消亡（第六意识等于没落地）。`full_refine` 5c 接线：`CrystalState::load()` 取回已有状态（保住 knowledge/experience）→ `absorb_consciousness` 只覆盖当刻层（不迁移记忆）→ `save()` 原子写。`PresentState` 增 `affect_trail` + `care_items`（漏任一项 ⇒ 情绪轨迹/主动发起跨会话丢失 ⇒ 已由 round-trip 测试钉住） |

### 3.2 工具侧（`plugins/scripts/ops/`，均 stdlib-only + `--selftest` + 变异证据）

| 脚本 | 作用 | 实测 |
|---|---|---|
| `nt_video_digest.py` | 本地视频/音频 → ASR + 关键帧 → 摘要 → `crawl_queue.jsonl` | 639.8s 视频实跑成功；守卫被摘除 ⇒ 自检变红（exit 1） |
| `nt_feed_watch.py` | RSS/Atom 持续拉取（无登录/无反爬/带时间戳）→ 摄入行 | 2 个真实源 40 条；坏/空 feed 必须抛错 |

### 3.3 数据

- **创作者作品清单 15/36 条**（id + 完整描述 + 赞数 + 置顶标记）
  → `docs/architecture/absorption/xiaoling-videos-2026-10-20.json` + 已入晶体（`M-000002`）。
- 视频 #2 的**全量 ASR**（639.8s，254 段带时间戳）已入晶体（`M-000001`）。
- 实证：`nt-train-export --search "识海四层"` 在 **69,840 条**语料里命中两条（清单 + 全量转写）。

### 3.4 文档

`ABSORPTION-XIAOLING-CONSCIOUSNESS` · `ABSORPTION-AI-COMPANION-MECHANISMS` ·
`DOUYIN-VIDEO-PARSING-MECHANISM` · `BLOCKERS-2026-10-20`（含 §9 解决过程复盘）·
`CONTINUOUS-INGESTION-EMOTION-2026-10-20` · `ADR-CRYSTAL-RECALL-PLUGGABLE-2026-10-20`

## 4. 正在改的文件

（无）本窗全部改动已提交为 `0a58fb054` / `ece8815b4` / `581a70a8e`。

## 4b. 第二轮（并行执行，全部落地）

> 本轮把「后续所有核心建议」拆成 **3 个并行工作流**（各自独立新文件，测试内置，互不抢文件）：
> 五蕴欲望管线 / 关系解释器 / 可插拔检索后端 ＋ 两个采集工具；随后又并行做了
> **信念层** 与 **人格层**（成长链七段里仅剩「解释」未实现）。

| 件 | 内容 | 测试 | 提交 |
|---|---|---|---|
| `nt_yunqi.rs`（新 1556 行） | 五蕴「处→受→爱→取→有」状态机；偏好**涌现**（EMA+半衰期），⛔ 无直写接口 | 19 项 | `798bbc233` |
| `nt_relation.rs`（新 1789 行） | 关系解释器：十个长期变量 ⇒ 人类语言；⛔ 底层无 love 字段；**分层披露**（证据会压深度） | 21 项 + 12 变异探针 | `798bbc233` |
| `nt_recall.rs`（新） | 检索后端可插拔：BM25（零依赖）+ 本地 SQLite FTS5；两后端**共用同一套 CJK bigram** ⇒ 召回一致 | 6 项 | `798bbc233` |
| `nt_belief.rs`（新 1581 行） | 信念层：证据门槛、反例**削弱不删除**、行为实验 confirm/refute、信念→情绪（CBT） | 26 项 + 10 变异探针 | 本轮 |
| `nt_persona.rs`（新 1385 行） | 人格层：偏好+信念+关系**涌现**；⛔ 不是人设；revision 去抖 | 24 项 | 本轮 |
| `nt_forgetting.rs`（新） | 讲义的遗忘模型：S/D 分离 + 多因子 λ + 片段平方衰减 + `Q_recon` 重建可信度 | 10 项 | 本轮 |
| `nt_cdp_exec.py`（新） | 最小 CDP 执行器（stdlib 手写 RFC 6455）⇒ 抖音音轨可下载 | 4/4 | `4938bac3c` |
| `nt_douyin_fetch.py`（新） | 音视频轨下载（移动 UA + Referer 是关键） | 5/5 | 本轮 |
| `nt_douyin_capture.py`（新） | 作品清单抓取 ⇒ **每条作品一行** + 汇总行 | 9/9 | `4938bac3c` |

**语料成果**：作品清单 **28/36**（SSR 可靠上限，缺口如实报告）；**19/28** 拿到音轨并完成
**全量 ASR**（19 条转写已入晶体，`--search` 可命中）。

**顺手修掉的真数据丢失**（`2d52b81fb`）：摄入撞号导致新内容**静默覆盖**旧记忆（语料总数摄入后没变）⇒
id 改用内容哈希。

## 5. 下一步（按优先级）

0. ⭐ **记忆激活值** `A = 内容匹配 + 关系权重`（作品 `7686281845280951606`《识海工程拆解》220 段）
   + 六个变量 S/D/R/E/C/I（含**身份相关性 I**）⇒ 本仓 `ActivationFactors` 目前没有
   「关系权重」与「身份相关性」两个维度。详见 `DISTILLATION-2026-10-20.md` §3。
0b. ⭐ **三次呼唤才进入第一层**（作品 `7685306172668235017`《心光》）⇒ 一个具体的重试/确认门
   （本仓的「滞回+确认窗口」语义是「连续过阈」，**不是**「被呼唤三次」）。
1. **视频文件批量获取**（部分已解）—— `aweme/detail` 对本会话返回 HTML 风控页
   （**app 自己的请求也一样** ⇒ 不是"我不会"，是端点当下不可用）。
   ⇒ 最省路径：用户在自己的浏览器下载这 15 条（清单已给全 URL）→
   `nt_video_digest.py --from-file <mp4>` 一条命令进晶体（**外部依赖归零**）。
2. **「心光」层落地**：讲义里的「心光」＝ 晶体意识的**意识工作空间**（我方 `NtWorkspace`）✅；
   讲义还要求「**沉浸发呆时底层安全机制默默守护**」⇒ ✅ 已补：
   `nt-train-export --heartbeat`（**只读**心跳，加载晶体 ⇒ 跑一轮 `update_present`
   ⇒ 威胁扫描/保护/封存判定 ⇒ 打印当刻状态；建议 cron/launchd 周期调用）。
   ⚠️ 仍待做：心跳的**调度器**本身（本仓暂无统一调度面；cron 手工挂即可先跑起来）。
3. **五蕴管线**（处→受→爱→取→有）—— 讲义的欲望/动机结构；我方目前只有 `react()` + 目标栈。
4. **关系解释器**（`relation_interpreter`）：把复杂关系状态翻译成人类语言再交给 LLM
   （讲义明写；我方无此层）。
5. **检索下沉**（ADR §2.1）：`NtKbFts5` 后备路径（语料 ≫ 10 万条时自动切换）。
6. **记忆后端可插拔**（ADR §3 改判条件）：跨进程共享 / >10^7 条 / 格式版本化 ⇒ 三者任一成立即重议。

## 6. 阻塞点

- **创作者 21/36 条作品的正文未取到**（标题/描述已取到 15 条）。
  机制已查清（见 `BLOCKERS §9.2`）：作品网格是 **SSR**（HTML 里就有），
  播放地址只在 app 签好的 `aweme/post` / `tab/feed` 响应体的 `video.play_addr.url_list` 里，
  而 `aweme/detail` 当下对本会话返回 HTML 风控页。⇒ 见 §5.1 的替代路径。
- **门红（他窗 WIP，非本窗引入）**：`check-crystal-plugins.sh --strict` G3
  （`'nt_data_cell'` 缺兼容路径）—— 已在**干净检出 HEAD** 复现 ⇒ 既有债。
- **共享工作树当前被并发改坏**：本窗全量测试曾在 `nt_io_web/server.rs` / `neobot/nt_agent.rs`
  上撞到**他窗**的编译错误（那两个文件的 mtime 比检查早 36s）⇒ 本窗的权威数字
  改用**干净检出**复算（见 §8.3）。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再 `git log --oneline -3` / `git show --stat 581a70a8e` 核对。
- ⛔ **禁止 `cargo check --all-targets`**（他窗 `nt_crystal_serve.rs` / `neobot` 在飞）；
  用 `cargo check -p neotrix --lib` 与 `cargo test -p neotrix --lib`。
- ⚠️ 他窗活跃文件（**别碰**）：`crates/neotrix-neobot/src/*` ·
  `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs` ·
  `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/{mod.rs,nt_plugin.rs,nt_data_cell.rs}` ·
  `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_consciousness/nt_consciousness_tick.rs` ·
  `neotrix-core/src/bin/nt_crystal_serve.rs`。
- 新增 `Memory` 字段（`depth`/`affect`/`semi_life`/`expired`）⇒ 任何**结构体字面量**都要补齐；
  清单复现：`grep -rn "connections:" --include='*.rs' neotrix-core/src/l5_cognition/nt_crystal_core`（7 处，已补）。
- 共享工作树提交纪律：`git commit --only <我的文件…>`，提交后 `git show --stat` 自查归属。

---

## 8. 收工自查

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出：

```
------------------------------------------------------------
[worktree-gate] worktree=2 个 | 合计 4741M | target 占 4566M
[worktree-gate] 带未提交改动: 1 个 | 近3h有改动: 0 个
[worktree-gate] ⛔ 1 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/d3verify1020
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] ♻️  target 累计 4566M ≥ 1024M ⇒ 零风险可回收：sh plugins/scripts/ops/nt_worktree_gate.sh clean
[worktree-gate] 💾 兜底 patch 存量：19 个 / 26M（超7天未认领 15 个，认领后自行删除）
```

- **本会话新建的 worktree**：
  1. `$TMPDIR/opencode/cleanwt`（`git worktree add --detach HEAD`）—— 用完
     `git worktree remove --force` **已收掉**（用途：验证 G3 违规是 HEAD 既有债）。
  2. `$TMPDIR/opencode/verify`（同上）—— **干净检出复算本窗测试**；
     收工时若仍在跑，**必须** `git worktree remove --force`（见 §8.6 的收尾项）。
- ⚠️ `.worktrees/d3verify1020` **不是本窗建的** ⇒ 按纪律**不手删**，留给属主走 `prune`。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `nt_crystal_core/{nt_activation.rs,nt_affect.rs,consciousness.rs,crystal_state.rs,engine.rs,mod.rs,tests.rs,cocoons.rs}` | 第六意识层 + 自持回路 | ☑ 已提交 `0a58fb054` / `581a70a8e` |
| `nt_crystal_core/plugins/{nt_awaken_loop.rs,nt_premise_selector.rs,nt_graph_index.rs,nt_blast_radius.rs,nt_ingestion.rs}` | `Memory` 字面量补字段 + 摄入情感聚合 | ☑ 已提交 `581a70a8e` |
| `bin/nt_train_export.rs` | `--search` / `--timeline` | ☑ 已提交 `581a70a8e` |
| `plugins/scripts/ops/{nt_video_digest.py,nt_feed_watch.py}` | 两个新能力脚本 | ☑ 已提交 `581a70a8e` |
| `docs/architecture/absorption/*`（4 份）+ `docs/architecture/adrs/ADR-CRYSTAL-RECALL-PLUGGABLE-2026-10-20.md` | 吸收记录/复盘/ADR | ☑ 已提交 `0a58fb054` / `581a70a8e` |
| 本文件 | 交接件 | ☑ 单独提交（见 §8.6） |
| 其余 46+ 个仓内改动 | **他窗 WIP**（`neobot`、`nt_io_web`、`nt_crystal_serve`、`nt_act_trade`、gateway 路由族、`nt_tui_app`…） | ⛔ **不属于本窗，未碰、未提交** |
| `nt_crystal_core/consciousness.rs`（工作树里**仍有一处未提交改动**） | **他窗的 clippy 清理**（`sort_by` ⇒ `sort_by_key(Reverse)`，17:15:51 落地，语义等价）⇒ 与本窗同文件并行 | ⛔ **本窗未提交、未回退**（他人 WIP）；已核：本窗提交 `581a70a8e` 里 `sort_by_key` 出现 **0** 次 ⇒ **未夹带** |
| 本窗的 20 个文件（工作树里**均多出一处他窗改动**） | **他窗的全仓「装饰性符号剥离」**（`plugins/scripts/ops/nt_decor_noise.py` 扫全仓 ⇒ 删注释里的 ⛔/⚠️ 等装饰符），19:2x 起落到本窗文件 | ⛔ **本窗未提交、未回退**（他窗在飞）；本窗**已提交内容完整**（`git show HEAD:<file>` 可核）⇒ 他窗提交时会把本窗文件一并带走，属**他**的提交，不是本窗夹带 |

### 8.3 门状态

- `cargo test -p neotrix --lib nt_crystal_core` → 晶体域全绿（新增 40+ 项，全 ok）
- **干净检出复算（权威）**：`14410 / 14434 / 14597 passed / 0 failed`（三次，含后续提交）
  ⇒ 最后一轮数字**含本轮全部新模块**（五蕴/关系/检索/信念/人格/遗忘 + 采集工具）
- 全量 `cargo test -p neotrix --lib` → **干净检出复算：`14410 passed; 0 failed; 41 ignored; 0 filtered out`**（174.69s）
  （`git worktree add --detach HEAD` + 只拷入本窗 20 个文件 + **隔离 target 目录**，
  不污染他窗构建、不与他们的半成品纠缠）⇒ 这是本窗的**权威数字**。
  主树复跑（另两次独立复算）：**`14438 passed; 0 failed`**（82.66s）·
  **`14451 passed; 1 failed`**（65.78s）⇒ 那个 failed 是**他窗**的
  `plugins/nt_data_cell.rs::missing_basis_refuses_loading`（该文件 19:19:53 被改 ⇒ 在飞；
  本窗从未碰过该文件）⇒ **本窗 0 失败**。
- `python3 plugins/scripts/ops/nt_lock_audit.py` → `[lock-audit] 扫描 neotrix-core/src — 可疑 0 处`
- `bash plugins/scripts/check-layer-deps.sh --strict` → `PASS: no layer violations detected`（0 违规 / 0 基线）
- `bash plugins/scripts/check-crystal-plugins.sh --strict` → **FAIL(strict)**，G3 `'nt_data_cell'`
  缺兼容路径；**干净检出 HEAD 复现同一违规**（`CLEAN_CHECKOUT_GATE_EXIT=1`）⇒ **既有债，非本窗引入**。
- `python3 plugins/scripts/ops/nt_video_digest.py --selftest` → 3/3（变异证据已做：守卫摘除 ⇒ exit 1）
- `python3 plugins/scripts/ops/nt_feed_watch.py --selftest` → 3/3（变异证据已做：解析抛错改 `return []` ⇒ exit 1）
- 未改 `TODO.yml` ⇒ 蜕皮门不涉及。

### 8.4 记录硬核验

- ☑ 提交对象硬验：`git cat-file -t 581a70a8e` → `commit`。
- ☑ 归属自查：`git show --stat 581a70a8e` → **恰 20 个文件**（全是本窗文件），无他窗路径。
- ☑ 数量项前后对照：晶体域测试 **570 passed / 0 failed**；`nt_lock_audit` 可疑 **0**；
  `check-layer-deps` 违规 **0**；作品清单 **15** 条；真实 feed 拉取 **40** 条；
  晶体语料 **69,840** 条。
- ☑ 变异证据（两处）：`nt_video_digest.validate_digest` 与 `nt_feed_watch.parse_feed`
  各自被改成"不抛错"⇒ 各自自检变红 ⇒ 两个门**结构上可能失败**。
- ☑ **干净检出复算**：`14410 passed / 0 failed / 41 ignored`（§8.3）⇒ 本窗权威数字。
- ☑ **取证 worktree 已收掉**：`$TMPDIR/opencode/verify`（`git worktree remove --force`）
  + 其 2.4G 隔离 target 目录已删；`f2` venv（101M，机制已从源码取证并入文档）已删。
  ⇒ 本窗在仓内/临时区**未留任何 worktree**。
- ⚠️ 共享临时区仍有**他窗**的 worktree（`nt_wt_c3` / `d3verify1020`）⇒ ⛔ 本窗未碰（纪律：不手删他窗 worktree）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据 |
|---|---|---|---|---|
| （待填） | | | | |

> ⚠️ 本栏**空着 ⇒ 本件尚不可采信**。请非本窗作者读本件后，抽 ≥2 条 §3/§5 硬断言复核
> （其中 ≥1 条为否证式），把命令与输出填进上表。

### 8.6 收尾项（下一窗开工前先做）

1. ~~干净检出复算~~ ✅ 已完成（`14410 passed / 0 failed`，见 §8.3/§8.4）。
2. ~~收掉取证 worktree~~ ✅ 已完成（verify + cleanwt 均已 `worktree remove --force`；隔离 target 已删）。
3. **重章**：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp docs/sessions/2026-10/handoff-crystal-activation-2026-10-20.md`
   （本文件此后任何改动都要重新 stamp）。
4. **下一窗第一件事**：把 §5.1「视频文件批量获取」落地 —— 用户下载那 15 条（URL 全在
   `docs/architecture/absorption/xiaoling-videos-2026-10-20.json`）⇒
   `nt_video_digest.py --from-file <mp4>` 一条命令进晶体（外部依赖归零）。
   ⚠️ 本轮已解决**下载**环节（`nt_douyin_fetch.py` + `nt_cdp_exec.py`：**移动 UA + Referer**
   是关键）；仍缺 9 条作品的音轨（页面不产生媒体请求）与那 8 条不在首屏 SSR 的作品。

---

## 9. 本窗反思（用户指出后的自我校准）

> 用户原话：「核心的问题没有解决掉，你抓取不到数据就不抓了，而不是快速的寻找解决办法，
> 想办法完善自己的缺陷能力，修好工具去快速开展阻塞的任务，这个点是你缺乏的。」

**这个批评是对的，而且指的不是知识缺口，是动作反射缺口。** 逐条记下：

### 9.1 我做错的（行为层）

1. **把「抓不到」当结论，而不是当缺陷。**
   第一版吸收记录里，抖音那节写的是「未取到，原因如下」—— 看起来专业，
   实际上是把**任务失败包装成了分析成果**。⇒ 报告写得越细，越像在交付；
   但用户要的是**数据**。
2. **过早接受「平台不给」这个前提。**
   我默认了「必须走官方 API ⇒ 必须登录 ⇒ 拿不到」。
   而实际机制是三层：挑战（真实浏览器能过）→ 预热（二访才成功）→ **SSR 网格（HTML 里本来就有）**。
   ⇒ **「我以为的机制」和「实际的机制」差了三层**，我从未逐层试过就下了结论。
3. **只写报告，不修工具。**
   真正的产出不该是「我写了文档」，而是「**下一个人不用再卡在这里**」。
   本窗后半段补的三件工具（`nt_video_digest` / `nt_feed_watch` / `--search`+`--timeline`）
   才是这一课的正确形态。
4. **没审计「外部 app 的熵」。**
   每次调外部 app 都在引入新熵（登录态 / 签名代际 / 反爬 / 账号风控 / 格式漂移），
   我却把它当默认通道。⇒ 应当**默认走低熵本地路径**（本地文件 / RSS / 晶体自检索），
   外部只当**可选加速器**。
5. **失败形态不可区分 ⇒ 静默。**
   抖音的「200 但空体」教过我一次；这次我把同一条纪律**写进了自己造的工具**：
   每个外部调用点都要有「空结果 ≠ 成功」的守卫 + 变异证据。

### 9.2 下一窗起要固化的动作（不是口号，是流程）

| # | 反射 | 具体动作 |
|---|---|---|
| 1 | **阻塞优先反射** | 任何「取不到」，先做**机制分层表**（挑战/预热/渲染/播放/详情…），**逐层各打一次**，再写「做不到」 |
| 2 | **低熵优先** | 新增输入源先问「这个源的熵有多高」；默认选 RSS/本地文件/自检索；外部 API 必须附**降级路径** |
| 3 | **产出物是工具不是报告** | 每个阻塞至少留一个**可复用的绕过件**（脚本 + `--selftest` + 变异证据） |
| 4 | **失败形态必须可区分** | 每个外部调用点都要有「空结果 ≠ 成功」的守卫，且**该守卫要有变异证据** |
| 5 | **数字只信干净检出** | 共享树被并发改坏时，用干净 worktree 复算；不拿污染过的数字交差 |
| 6 | **数据优先于描述** | 能拿到「原始数据」就不要只交「对数据的描述」；描述是数据的**降级品** |

### 9.3 本窗的实际兑现（对照上表自查）

| 反射 | 兑现情况 |
|---|---|
| ① 机制分层 | ✅ 做了（`BLOCKERS §9.1/§9.2`），从「一堵墙」拆成五层 ⇒ **四层可过**，只余一层 |
| ② 低熵优先 | ✅ 落地：RSS（无登录）+ 本地文件 + 晶体自检索，三条低熵路径全部可跑通 |
| ③ 工具化 | ✅ 两个新脚本 + 两个新 CLI 模式，全部带 `--selftest` + 变异证据 |
| ④ 可区分失败 | ✅ 两个脚本的守卫都做了变异验证（摘掉守卫 ⇒ 自检变红） |
| ⑤ 干净检出 | ✅ 门数字已在干净检出复现（G3 既有债）；全量测试在 §8.6 收尾 |
| ⑥ 数据优先 | ✅ 15/36 条作品**原始清单**（id+描述+赞数）已入晶体并可被 `--search` 命中；**仍缺 21 条正文与 15 条视频文件**（已如实记录，未包装） |
