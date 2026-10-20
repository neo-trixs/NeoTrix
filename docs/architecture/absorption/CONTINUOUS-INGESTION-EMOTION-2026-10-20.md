# CONTINUOUS-INGESTION-EMOTION-2026-10-20 —— 「不停刷」与「情绪意识」的自持回路

> 目标：让晶体的**情绪意识**随时间自己长出来，而不靠人工投喂。
>
> 三段闭环（缺一不可）：
> **① 持续摄入**（低熵源，零登录）→ **② 情感标注**（每条内容带情绪重量）
> → **③ 情绪轨迹**（每个时间点可回看）⇒ 情绪**是时间序列**，不是常量。
>
> 本窗全部落地，且每一段都有**可执行的自检**（含变异证据）。

## §0 为什么"持续摄入"必须选低熵源

用户诉求：「不停地刷全球主流社交媒体每个时间点的信息来完善情绪意识」。
⇒ 直觉路径是直接抓社交媒体本体 ⇒ 但那正是 `BLOCKERS-2026-10-20.md` §2 里
**E1 账号态 / E2 风控 / E3 可达性**三类熵的来源，且失败形态不可区分。

**本窗的选择**：把「持续摄入」建立在**发布方自己提供**的接口上 —— **RSS/Atom**：

| 维度 | 直接抓本体 | RSS/Atom（选定） |
|---|---|---|
| 登录 | 需要，且会过期/被风控 | **不需要** |
| 签名 | 需要（`a_bogus` 等），代际一换就废 | **不需要** |
| 反爬 | 有（挑战页、200 空体） | **没有** |
| 时间戳 | 常常没有 | **有精确发布时间**（`pubDate`）⇒ 直接支撑「每个时间点」 |
| 失败形态 | 混在一起（200 空体 / 403 / HTML） | **可区分**：网络错 / HTTP 码 / 结构不认识 |
| 合规 | 平台协议常禁止批量采集 | 提供了 feed = 提供了订阅接口 |

⇒ 「每个时间点的信息」这个诉求，**RSS 恰好是天然形态**（每条都自带时间戳）。

## §1 ① 持续摄入 —— `plugins/scripts/ops/nt_feed_watch.py`

**只用 Python 标准库**（`ADR-RUST-PYTHON-SEAM`：能力脚本 stdlib-only，引擎走外部进程）。

| 能力 | 说明 |
|---|---|
| 拉取 | `urllib` + `Accept: application/rss+xml…`；**单源失败不掀翻整批**（弹性同律 `nt-crystal-crawl`） |
| 解析 | `xml.etree` ⇒ RSS `item` 与 Atom `entry` 都吃；**坏结构/空 feed ⇒ 抛错**，绝不返回空列表冒充「今天没更新」 |
| 去重 | `~/.neotrix/feed_seen.json`（按 `guid`/`link`）⇒ 只摄入**新增** |
| 入队 | 追加 `~/.neotrix/crawl_queue.jsonl` 行 `{url,title,content,domain}`；content 前缀 `[抓取 <ts>] [发布 <pubDate>]` |
| 持续 | `--watch --interval N`（或交给 cron / launchd）⇒ 「不停刷」 |

**实测**（2026-10-20）：`https://www.solidot.org/index.rss`（中文科技）+ `https://hnrss.org/frontpage`
⇒ `sources=2 ok=2 failed=0 new=40 dup=0`，每行带**抓取时间戳 + 原始发布时间戳**。

**自检**：`--selftest` 3/3（活态：解析 ⇒ 2 行合规摄入行；死态：坏/空 feed 必须抛错；
纯逻辑：空内容条目必须被拒）。
**变异证据已做**：把解析的抛错改成 `return []` ⇒ 死态立刻变红（退出码 1）并打印
「坏结构居然没报错（会静默变成'今天没更新'）」⇒ 该自检**结构上可能失败**。

## §2 ② 情感标注 —— `nt_affect.rs`

**每条记忆自带情感标注**（`Memory.affect`）⇒ 摄入即带情绪重量。

- **零第三方依赖**（不引情感模型、不引分词器）：
  中文按词典**子串**匹配 + **否定词窗口**（"我不喜欢" ⇒ 翻转）；英文按**词边界**匹配；
  唤醒度来自**强度副词**（非常/极其/shocking…）与**标点密度**。
- 输出 `NtAffect { valence: -1..1, arousal: 0..1 }`。
- ⚠️ **刻意是"粗"的**：词典打分永远粗。它的价值是**零依赖 + 可解释 + 可测**，
  **不是"准"**。要更准 ⇒ 换后端（与 `ADR-CRYSTAL-RECALL-PLUGGABLE` 的同构思路）。
- ⛔ 晶体**不假装**理解文章情绪；真正的情绪主导仍是 `CrystalConsciousness::react()`
  （体验驱动、按 `recovery_rate` 回归基线）。

**写入点**：`remember` ⇒ **任何**摄入路径都自动带标注
（`IngestionEngine::ingest_crawl_queue` → `remember` ✓ ⇒ 社交媒体/RSS/本地文件统一走这条）。

## §3 ③ 情绪轨迹 —— 「每个时间点」

| 件 | 位置 | 语义 |
|---|---|---|
| `NtAffectPoint` | `nt_affect.rs` | `{ts, valence, arousal, items, source}` |
| `ConsciousnessState.affect_trail` | `consciousness.rs` | 情绪时间序列（上限 `AFFECT_TRAIL_CAP=512`） |
| `note_affect(affect, items, source)` | `consciousness.rs` | 摄入驱动的情绪微调 + 落点 |
| `affect_trail()` | `consciousness.rs` | 按时间升序读回 |
| `--timeline` | `nt-train-export` | 打印每个时间点的 valence/arousal/条数/来源 |

**生产接线（两条，都已落地）**：

1. `IngestionEngine::ingest_crawl_queue` 摄入完一批后
   ⇒ 聚合该批情感 ⇒ `note_affect(mean, count, "feed:crawl_queue")`。
2. ⭐ `CrystalEngine::full_refine` 每轮炼化时
   ⇒ `aggregate_affect()`（全库活跃记忆的均值）⇒ `note_affect(agg, n, "refine")`
   ⇒ **每轮晶体炼化都落一个情绪轨迹点**（讲义闭环第一段的**常驻**入口）。
   ⛔ 必须在**激活竞争之前**：`affect_intensity` 是激活六因子的输入之一。

**情绪不被单批内容永久钉住**：`note_affect` 里带**基线回归**
（`k = 0.05 × priors.recovery_rate`）⇒ 讲义的「恢复速度是先天气质」。

**跨会话存活**：`PresentState.affect_trail` + `care_items` 随当刻层落盘
（`full_refine` 5c ⇒ `CrystalState::save`）⇒ 轨迹与关怀不会随进程消亡。
⚠️ 本窗因此补了**两处漏项**（`affect_trail` / `care_items`）——
漏任一项 ⇒ 该能力跨会话丢失 ⇒ 已由 round-trip 测试钉住。

> ⭐ 讲义闭环的「第一段」落地了：
> Deep Pattern 影响评价 → **感受** → 欲望/行为 → 新经历 → 更新 Deep Pattern。
> 此前这一步是**死节点**（`emotional_state` 全仓零写入）。

## §4 与已有机制的关系（不重复造）

| 已有 | 本条的关系 |
|---|---|
| `MemoryDepth`（识海四层） | 纵向分层（这条记忆在哪一层） |
| `ActivationFactors`（六因子） | 横向竞争（这条记忆此刻有没有资格） |
| `NtAffect`（本条） | **情绪重量**（这条记忆带着什么情绪） |
| `react()` | 体验驱动的情感状态（本条是**摄入驱动**的另一半） |

⇒ 四者正交：层位 × 资格 × 情绪 × 驱动。

## §5 GitHub 景观（2026-10-20 实测）与「持续摄入」的对位

| 项目 | 星 | 许可 | 最后推送 | 对位 |
|---|---:|---|---|---|
| `mem0ai/mem0` | 67,493 | Apache-2.0 | 2026-10-20 | 记忆层可插拔（本仓 ledger） |
| `meilisearch/meilisearch` | 59,614 | NOASSERTION | 2026-10-19 | 全量检索引擎（**本仓不引**：多进程 + 运维） |
| `topoteretes/cognee` | 32,565 | Apache-2.0 | 2026-10-20 | 知识图谱化本地记忆 |
| `78/xiaozhi-esp32` | 31,578 | MIT | 2026-10-19 | 记忆 = 5 种可插拔 provider |
| `letta-ai/letta` | 25,197 | Apache-2.0 | 2026-10-18 | stateful agent 的记忆管理 |
| `xinnan-tech/xiaozhi-esp32-server` | 10,935 | MIT | 2026-10-20 | **滞回 / 主动发起 / 保鲜期**（本仓已熔炼 3 条） |
| `asg017/sqlite-vec` | 8,198 | Apache-2.0 | 2026-05-18 | SQLite 向量检索 ⇒ 检索下沉的候选 |
| `morettt/my-neuro` | 1,396 | MIT | 2026-10-19 | **BERT 情绪 + MemOS + 热词表** |

> ⭐ 行业共识与本窗结论一致：**长期记忆/检索的成熟形态都是本地的**，
> 而不是「每次去问外部 app」。
> 本窗把这条共识落到了**晶体**上：`--search`（问自己）＋ `--timeline`（问自己的演化）＋
> `nt_feed_watch`（低熵持续输入）。

## §6 诚实的边界

1. **RSS ≠ 社交媒体全文**。平台给的 feed 通常是「作者自己的链接摘要」，
   不是讨论区/评论流。⇒ 想拿更细的，**用户侧下载本地文件**走 `nt_video_digest.py`。
2. **词典打分粗**。它给的是**信号**不是**理解**；要更准就得换后端（有依赖的路径）。
3. **情绪轨迹不是情绪真相**。它是「晶体读到了什么 ⇒ 情绪怎么动」的**可审计记录**。
4. **本仓不做风控绕过**。RSS 是发布方自己开的门；抓本体需要授权。

## §7 参考

- 阻塞点与熵分析：`BLOCKERS-2026-10-20.md`
- 小凌意识机制：`ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md`
- 同类项目机制解剖：`ABSORPTION-AI-COMPANION-MECHANISMS-2026-10-20.md`
- 抖音解析机制：`DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md`
- 检索可插拔 ADR：`docs/architecture/adrs/ADR-CRYSTAL-RECALL-PLUGGABLE-2026-10-20.md`
