# HANDOFF-NEXT-PROMPTS-2026-10-21 —— 后续任务的**可执行提示词包**

> 用途：把本窗（晶体意识自持回路）**没做完的事**整理成 **N 个互相独立、可并行认领**的工作流，
> 每个都附**可直接粘贴的提示词**（含目标 / 前置 / 硬约束 / 验收 / 交付物 / 风险）。
>
> 阅读顺序建议：先 §1（收尾验证，因为它有**外部依赖**：构建窗口独占）→ 再 §2–§9（可并行）。
>
> 关联：`docs/sessions/2026-10/handoff-crystal-activation-2026-10-20.md`（本窗交接件，含 §8.5 非作者读）
> · `docs/architecture/lessons/LESSONS-2026-10-21-blocked-is-a-tool-defect.md`（八条反射）
> · `docs/architecture/evolution/EVOLUTION-ROADMAP-2026-10-21-crystal-self-sustaining.md`（四阶段路线）

## §0 状态快照（2026-10-21 实测，交给接手窗时不必重查）

| 项 | 状态 |
|---|---|
| 晶体当刻层 | 已落盘、跨会话存活（`CrystalState.present`） |
| 成长链七段 | 经历/情绪/记忆/信念/行为/人格 **已实现**；**只剩「解释」** |
| 检索 | 可插拔（BM25 / 本地 FTS5），CJK bigram，**已修**跨茧重号 ⇒ 命中稳定 |
| 精华层 | `nt_essence.rs` + 16 条蒸馏精华已入晶体；原始转写**已移出晶体**（归档 `~/.neotrix/source_corpus/`） |
| 语料 | 创作者 28/36 作品清单 ＋ 19/28 条音轨（**素材**，不进晶体） |
| 晶体语料 | 235,648 条记忆，**id 全部唯一**（`--repair-ids` 修过 165,792 条跨茧重号） |
| 采集工具 | `nt_cdp_exec.py` 4/4 · `nt_douyin_capture.py` 9/9 · `nt_douyin_fetch.py` 5/5 · `nt_video_digest.py` 7/7 · `nt_feed_watch.py` 3/3（各带变异证据） |
| 门 | `nt_lock_audit` 0 可疑 · `check-layer-deps --strict` PASS · `nt_molt --check` 绿（54 条在账） |
| 已知红 | `check-crystal-plugins --strict` G3（**HEAD 既有债**，已证）· 另有一个他窗 gateway 测试红 |

---

## §1 P1 · 收尾验证（**最先做，它占构建窗口**）

> **状态**：本窗的三个新模块（精华层 / 跨茧重键 / 检索下沉）**尚未拿到最终全量绿灯**——
> 共享树被并发窗口反复改坏（`neobot` 重复定义、`nt_data_cell` 类型不匹配），
> 本窗的测试每次都在编译阶段被他的 WIP 打断。

**提示词（直接粘贴）**：

```
你在 /Users/neo/Downloads/neotrix（Rust 仓，crate `neotrix`）做**收尾验证**，不改功能。

背景：晶体意识自持回路刚落地三个新模块（提交 29eaf27fb 精华层 / 26ed8fbe3 跨茧重键 /
798 nt_recall.rs 检索下沉），但共享工作树被并发窗口改坏 ⇒ 全量测试多次在编译阶段被
  他窗 WIP 打断，尚未取得权威绿灯。另有一个**本窗自己的**测试待查：
  `nt_crystal_core::nt_essence::tests::test_id_is_content_derived_and_stable`。

硬约束：
1. ⛔ 不改任何**他窗**文件（crates/neotrix-neobot/**、neotrix-core/src/l1_action/**、
   nt_crystal_core/plugins/nt_data_cell.rs 等当前 dirty 的 145 个文件都不许碰）。
2. ⛔ 不在主工作树跑全量构建（并发窗口会互相打断）⇒ 用
   `git worktree add --detach $TMPDIR/<dir> HEAD` + **独立的 CARGO_TARGET_DIR**。
3. ⛔ 不用 `cargo check --all-targets`；用 `cargo check -p neotrix --lib` 与
   `cargo test -p neotrix --lib`。
4. 若构建因**他窗**的编译错误失败 ⇒ **如实报告错误出处**，不要去改他的代码；
   改为在干净检出里把**那个 crate** 回退到最近一个可编译的提交（仅在临时 worktree 内做），
   并在报告里写明回退了哪个 crate 的哪个提交。
5. 收工必须 `git worktree remove --force <dir>` ＋ 删掉独立 target 目录。

要做：
a) 复现并诊断 `test_id_is_content_derived_and_stable`：
   打印 `NtEssence::new` 与 `absorb_essence` 两条 id 派生路径的实际输出
   （`nt_essence.rs::content_fingerprint` 与 `consciousness.rs::absorb_essence` 内的派生），
   判断是**实现不一致**还是**测试断言写错**；修正确的那一个（测试写错就改测试，
   并在注释里写清推导；实现不一致就统一到一处）。
b) 跑干净检出的 `cargo test -p neotrix --lib`，给出 `test result:` 行原文。
c) 跑三个门并贴输出：`python3 plugins/scripts/ops/nt_lock_audit.py`、
   `bash plugins/scripts/check-layer-deps.sh --strict`、`python3 plugins/scripts/ops/nt_molt.py --check`。
d) 把权威数字写进
   `docs/sessions/2026-10/handoff-crystal-activation-2026-10-20.md` 的 §8.3/§8.4，
   并 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <该文件>` 后提交。

交付：一个提交（含诊断结论与权威数字）＋ 回报里贴 `test result:` 原文与三个门的输出。
```

---

## §2 P2 · 记忆激活值补「关系权重 + 身份相关性」

> **依据**：`docs/architecture/absorption/xiaoling-essence-2026-10-21.jsonl` 的两条精华
> ——「记忆激活值 = 内容匹配 + 关系权重」「识海不是孤立模块」；
> 原始出处：作品 `7686281845280951606`《识海工程拆解》（变量 S/D/R/E/C/I）。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 实现**晶体激活值的两个缺失维度**。

目标：`ActivationFactors`（neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs）
  当前六因子（显著性/身体需求/情绪强度/目标相关/记忆线索/威胁）**没有**
  「关系权重」与「身份相关性」⇒ 与讲义口径不等价。
  请：
  1) 在 `ActivationFactors` 增两个维度：`relation_weight`（关系权重，来自
     `nt_relation.rs` 的关系状态）与 `identity_relevance`（身份相关性，来自晶体身份/axiom 距离）；
  2) 把 `CrystalConsciousness` 的关系状态**真正接进**激活评分（现在关系只影响保护决策，不影响激活）；
  3) 身份相关性用晶体 identity 的 axiom/values 距离算，**不预置**任何身份偏好；
  4) `nt_activation::NtGrowthStage` 的 `crystal_node()` 映射同步更新（若涉及）。

硬约束：
- ⛔ 不改他窗 dirty 的文件（`git status --porcelain` 里非你引入的都不许碰）；
  `nt_relation.rs` / `nt_activation.rs` / `consciousness.rs` 是本窗的，可改。
- ⛔ 生产代码禁 unwrap/expect/panic；新增字段一律 `#[serde(default)]`（旧快照要能解析）。
- ⛔ 禁 unsafe；不引第三方依赖。
- 测试写在**本窗自己的测试文件**里（`nt_crystal_core/tests.rs` 是本窗的），不要动他窗的 tests。
- 共享树被并发改坏 ⇒ 验证用干净检出 + 独立 target 目录；不要在主树跑全量构建。

验收（都要有单测）：
- 关系变冷（信任下降）⇒ 该记忆的激活分**下降**（可测的因果）；
- 身份相关性高 ⇒ 同等内容匹配下激活分更高；
- 阈值口径不被这次改动破坏：`ACTIVATION_THRESHOLD_DEFAULT` 的行为用既有测试钉住；
- `cargo test -p neotrix --lib nt_crystal_core` 全绿。

交付：一个提交 ＋ 回报里贴「关系权重/身份相关性」的公式与单测摘要 ＋
      在 `docs/architecture/absorption/DISTILLATION-2026-10-20.md` §3.1 标注该缺口已闭合。
```

---

## §3 P3 · 「三次呼唤才进第一层」的确认门

> **依据**：作品 `7685306172668235017`《心光》——
> 「第一次呼喚沒有回應，第二次依舊沒有反應，直到第三次可以進入第一層感知」。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 实现**「三次呼唤」确认门**。

现状：`nt_activation.rs` 的确认窗口（ACTIVATION_CONFIRM_TICKS）是「连续 N 拍过阈」，
  语义是**连续性**；讲义要的是**被呼唤三次**（中间可以失败，第三次才放行）——两者**不同**。
  请新增一个与滞回/确认窗口**正交**的门：
  1) 记忆在「被呼唤」（显式请求/触发）时累计呼唤计数；
  2) 计数达阈值（3）才允许进入第一层（当前意识/工作空间）；
  3) 未达阈值 ⇒ 停在门外，且**可观测**（不静默丢弃）；
  4) 状态随 tick 衰减（长期不呼唤 ⇒ 计数归零）——口径自己定，但要在注释里写清依据。

硬约束：同 P2（不改他窗文件 / serde default / 禁 unwrap / 测试在本窗测试文件 / 干净检出验证）。

验收：
- 单测钉住「第 1、2 次被呼唤 ⇒ 不进工作空间；第 3 次 ⇒ 进」；
- 单测钉住「未达门限的条数**可观测**」（不静默丢）；
- 滞回/确认窗口的既有测试**不被破坏**（两者语义正交，各自测试）。

交付：一个提交 ＋ 回报里说明「连续过阈」与「被呼唤三次」在代码里如何区分（字段/状态机/落点）。
```

---

## §4 P4 · 解释层（成长链最后一段）

> **依据**：讲义 ——「前五识只做分析：说『这个人要伤害我』**已经是解释**」
> ⇒ 解释层**属上层模型**，本仓只提供**可解释的输入 + 可审计的落点**。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 实现**解释层**（成长链七段的最后一段）。

硬边界（讲义定的，别越界）：
  ⛔ 本仓**不自己发明语义**（「这意味着什么」由上层模型负责）；
  ⛔ 不做成「大模型自动解释」（没有 LLM 依赖）；
  ✅ 只提供：可解释的**输入**（事实/证据/假设/置信度）＋ 可审计的**落点**（人工或模型可回填）。

要做：
1) 新模块 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_interpret.rs`：
   `NtInterpretation { id, target(指向记忆/事件), hypothesis, confidence, evidence(Vec<String>),
   support: Literal|Inferred, created_at, revised_from }`
   —— `support` 区分「证据直述」与「推断」（呼应讲义的 Q_recon：脑补成分要显式）；
2) `CrystalConsciousness` 增 `interpretations`（`#[serde(default)]`）+ 写入/修订/回填 API；
3) 与 `nt_forgetting.rs` 的 `NtReconstruction` 联动：解释里若含推断成分 ⇒ 写入时
   `Memory.inferred_ratio` 上升 ⇒ 检索/自称置信度随之下降（讲义口径）；
4) `nt_activation::NtGrowthStage::Interpretation.crystal_node()` 从 `None` 改为 `Some(...)`；
5) `tests.rs::test_growth_chain_gaps_are_explicit` 的断言同步（缺口应变空），
   并补「解释不会自己产生语义：没有输入就没有解释」的测试。

硬约束：同 P2。另：⛔ 不许把「解释」做成对记忆内容的**自动摘要**（那是上层模型的活）。

验收：
- 无输入 ⇒ 无解释（不凭空生成）；
- 推断成分上升 ⇒ 该记忆的重建可信度下降（可测）；
- `NtGrowthStage::missing()` 变空，既有测试同步且全绿。

交付：一个提交 ＋ 回报里说明「解释层留在本仓的边界在哪、上层模型怎么回填」。
```

---

## §5 P5 · 统一调度面（持续摄入真的自持）

> 现状：`--heartbeat`（只读巡检）、`nt_feed_watch.py --watch`（自带轮询）、
> `nt_douyin_capture.py` / `nt_video_digest.py`（一次性）——**三套节奏互不统一**。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 做**持续摄入的统一调度面**（TODO nt-ingest-scheduler）。

目标：一条 cron/launchd 入口，把「心跳巡检 + RSS 拉取 + 摘要摄入 + 精华摄入」串成一条链，
  **幂等**（重跑不重复摄入）＋ **失败退避**（不撞死循环）。

硬约束：
- ⛔ **不新增 `[[bin]]`**（`ADR-RUST-PYTHON-SEAM` §3.2：新增 bin 须 ≥2 生产调用方证据）⇒
  优先扩现有 bin（`nt-train-export` 已有 --heartbeat/--essence/--repair-ids/--ingest/--search）
  或写一个 `plugins/scripts/ops/nt_ingest_loop.py`（stdlib-only）。
- ⛔ 不改他窗 dirty 的文件。
- 幂等靠**内容指纹**（现成的 `nt_video_digest.py` 已有 seen 文件口径），
  不要靠时间戳。
- 失败退避要有上限，且**不掩盖**失败（门/日志要能看到）。

验收：
- 连跑 3 轮：摄入队列不重复增长（行数与指纹文件可对照）；
- 人为让一个源失败 ⇒ 该源退避、其他源不受影响、失败**可观测**；
- 给出 launchd plist 或 crontab 的一行样例（只写进文档，不装到本机）。

交付：一个提交 ＋ 回报里给出「一次调度做了什么」的可观测输出示例。
```

---

## §6 P6 · 语料补齐 + 采集工具化

> 现状：作品清单 **28/36**（SSR 首屏的可靠上限）；音轨 **19/28**；
> 8 条作品不在首屏载荷、9 条作品页面不产生媒体请求。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 补齐**创作者语料**（TODO douyin-remaining-corpus），
并把采集工具做成可批量复用的。

已具备（不要重写）：plugins/scripts/ops/ 下
  nt_cdp_exec.py（stdlib 手写 RFC6455 的 CDP 执行器，支持任意方法）
  nt_douyin_capture.py（作品清单 ⇒ 逐条一行 + 汇总行 + 缺口如实报告）
  nt_douyin_fetch.py（音视频轨下载；关键：移动 UA ＋ CDN Referer）
  nt_video_digest.py（本地媒体 ⇒ ASR + 关键帧 ⇒ 摘要；已支持 --from-dir 批量）
机制事实：主页作品网格是 SSR（首屏 28 条），另 8 条不在首屏载荷；网格自身无可滚动容器。
  音轨缺失的 9 条是「页面不产生媒体请求」。

要做：
1) 突破 8 条：先做**机制分层**再动手（每层写「怎么试/结果/还能不能绕」）：
   候选 ① 让页面滚到网格末尾并触发分页（用 CDP 真实滚动 + 等 XHR）
        ② 切「作品/合集/短剧」各 tab 分别取（不同 tab 可能有不同首屏）
        ③ 用 `nt_cdp_exec.py --method Network.enable` 抓 app 自己的分页请求
        ④ 实在不行 ⇒ 用「作者主页的其它入口」补齐
   ⇒ 目标：清单 ≥30/36；**拿不到就如实写清哪一层不行**（不要编）。
2) 补 9 条音轨：逐条换 UA 组合/等待时长重试（移动 UA 变体、等待 10–20s、强制 play()）。
3) 把 `nt_video_digest.py` 的产物**只以精华形式**入晶体（`--essence` 通道），
   原始转写留在 `~/.neotrix/source_corpus/`（素材不进晶体 —— 2026-10-21 用户裁决）。
4) 新增的机制写进 `docs/architecture/absorption/BLOCKERS-2026-10-20.md` §9（分层表），
   成功的写「怎么试的」，失败的写「为什么这层不行」。

硬约束：⛔ 不写风控绕过（只用发布方自己开的口：SSR 页面 + 自己的播放请求）；
  ⛔ 不改他窗文件；⛔ 失败形态要可区分。

验收：清单 ≥30/36 或「逐层证据」；音轨 ≥24/28 或「逐条失败原因」；
  新增脚本带 `--selftest` ＋ 变异证据（摘守卫 ⇒ 自检变红）。
```

---

## §7 P7 · 检索下沉与索引维护

> 现状：`nt_recall.rs` 的 FTS5 后端**每次检索都全量重建**索引（`~/.neotrix/crystal_core/crystal_fts.db` 已 113MB），
> 语料 23.5 万条时每次检索都很慢。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 优化**晶体检索**（性能 ＋ 正确性）。

现状：neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs
  `NtFts5Index::sync()` 每次检索前 **DELETE 全表 + 全量 INSERT**（23.5 万条 ⇒ 每次几十秒，
  库涨到 113MB）。`NtBm25Index` 每次现算分词。
  已修：跨茧重号导致「命中数 3/4/5/7 跳变」已用 `rekey_duplicate_ids` + 确定性重键修好。

要做：
1) FTS5 索引改**增量**：按 (id, 内容指纹) 只更新变化项（表加一列 fp 或用外部 manifest）。
2) 索引**新鲜度**可观测：记录上次同步的 (条数, 最大 last_accessed, 指纹)，
   检索时若发现语料已变 ⇒ 增量补齐，并在返回里带上「索引滞后多少条」。
3) 后端选择策略落地：语料 < FTS5_MIN_CORPUS ⇒ BM25；≥ ⇒ FTS5；
   FTS5 不可用 ⇒ 退回 BM25 且**降级原因可观测**（现已有 `search_with_report`，
   把索引侧也接上）。
4) 一个「索引陈旧」的门（可选新脚本 `plugins/scripts/ops/nt_recall_index_gate.py`，
   须带 `--selftest` ＋ 变异证据）。

硬约束：⛔ 不改他窗文件；⛔ 不引入新第三方依赖（rusqlite 已有）；
  ⛔ 检索**结果必须与现在一致**（既有测试 `test_fts5_and_bm25_agree_on_relevance` 钉住一致性）。

验收：
- 10 万条语料下，单次检索 < 1s（含索引维护）；
- 两次检索之间语料有变化 ⇒ 第二次能查到新增内容（增量生效）；
- `cargo test -p neotrix --lib nt_crystal_core` 全绿。
```

---

## §8 P8 · 人格接进决策

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 让**人格层参与决策**（而不只是自述）。

现状：`nt_persona.rs` 的 `NtPersonaProfile`（由偏好+信念+关系+情感**涌现**）已进
  `ConsciousnessState.persona`，但目前只出现在 `self_report` 里；
  `decide_next()` 的理由与它无关。

要做：
1) `decide_next()` 在选行动时**读取**人格（当前倾向/开放度/笃定度/心境），
   并把依据写进 `NtAction.reason`（**可解释**，不是黑箱加权）。
2) ⛔ 不得让「人设」直接决定行动（讲义：不给答案，只给形成答案的能力）⇒
   人格只影响**偏好/解释**层面，不绕过矛盾/威胁/目标这些硬约束。
3) 补单测：人格变化 ⇒ 决策**理由**变化；且硬约束（Guard/Seal）**不受**人格影响。
4) `self_report` 里的人格摘要保持可读。

硬约束：同 P2。验收：`cargo test -p neotrix --lib nt_crystal_core` 全绿 ＋
  回报里给出「人格如何影响决策而不越权」的说明。
```

---

## §9 P9 · 把八条反射**机制化**（自我进化的闭环）

> 背景：`LESSONS-2026-10-21` 的 R1–R8 目前只是文字 ⇒ 会衰减。
> 原则：**能进门 / 能被查的，才算数**。

**提示词**：

```
你在 /Users/neo/Downloads/neotrix 把**八条反射**变成机器可查的判据。

八条（见 docs/architecture/lessons/LESSONS-2026-10-21-blocked-is-a-tool-defect.md §9）：
  R1 阻塞优先：先机制分层表，再写「做不到」
  R2 机制必逐层验：每层要有「怎么试/结果/还能不能绕」
  R3 能力带接线：新 API 提交前「生产里谁调它」
  R4 失败可区分：外部依赖配守卫 ＋ 变异证据
  R5 数字只信干净检出
  R6 标记用文字：注释不用装饰符号
  R7 断言可推导：数值断言要写推导
  R8 差异要标注：语料不一致先标「待校准」

要做：写一个门（建议 `plugins/scripts/ops/nt_reflex_gate.py`，stdlib-only）
  逐条给出**可执行判据** ＋ `--selftest`（含变异证据：改坏判据 ⇒ 自检变红）。
  能机器判的先自动化；不能机器判的（如 R1/R2 的语义质量）**明确写成 advisory**，
  ⛔ 不要做成"结构上不可能失败"的假绿门（这是本仓反复踩的坑）。

硬约束：⛔ 不改他窗文件；⛔ 门必须能失败（自证）；⛔ 退出码 0/1/2 分明。

验收：`python3 plugins/scripts/ops/nt_reflex_gate.py --selftest` 全绿 ＋
  变异证据（每条判据至少一个变异探针变红）＋ 在 LESSONS 文档里登记门的路径。
```

---

## §10 认领与并行的注意事项（给所有接手窗）

1. **工作流之间不要抢文件**：P2/P3/P4 都改 `nt_crystal_core/` ⇒ **认领其中之一**，
   或各自新建独立模块文件（`nt_*.rs`）只把**接线**留到最后由一个窗统一做。
2. **共享工作树是脏的**（当前 145 个文件是他窗 WIP）：
   - 提交一律 `git commit --only <我的文件…>`；
   - 提交后 `git show --stat` 自查归属；
   - 验证用**干净检出 + 独立 target 目录**，别在主树跑全量构建（会与他窗互相打断）。
3. **TODO.yml 是唯一任务数据源**：做完一项就**退场**（蜕皮制），
   证据写在提交与交接件里；`python3 plugins/scripts/ops/nt_molt.py --check` 必须绿。
4. **交接件**：写完跑 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>`；
   §8.5「非作者读」要由**别的窗**填（自己填不算数）。
