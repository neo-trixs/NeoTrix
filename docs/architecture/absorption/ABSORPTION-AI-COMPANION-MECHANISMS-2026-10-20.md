# ABSORPTION-AI-COMPANION-MECHANISMS-2026-10-20

> 主题：AI 伴侣 / 语音助手类项目（「电子女友」「小智」等）**背后的机制**，以及它们能教
> NeoTrix 晶体意识什么。
>
> 取证方式：**读源码**（raw.githubusercontent.com 取件，逐文件读）+ GitHub Search API（星数/许可/推送日期实测）。
> ⛔ 未克隆任何仓库；本文只做**机制解剖 + 落到本仓的具体改造点**。
>
> 许可红线：本文涉及的三个项目均为 **MIT**（可熔炼）；GPL-3.0 与无 LICENSE 的同类项目**不碰**
> （清单见 `DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md` §0）。

## §0 三个样本（2026-10-20 实测）

| 项目 | 星 | 许可 | 最后推送 | 一句话定位 |
|---|---:|---|---|---|
| `moeru-ai/airi` | 50.5k | MIT | 2026-10-20 | 自托管 AI 伴侣（Live2D + 记忆 + 语音），**monorepo 能力模块化** |
| `xinnan-tech/xiaozhi-esp32-server` | 10.9k | MIT | 2026-10-20 | 小智后端：**每个能力一个 provider**，五种记忆后端 |
| `morettt/my-neuro` | 1.4k | MIT | 2026-10-19 | 桌面伴侣：**ASR / BERT 情绪 / RAG / TTS 四 hub** + 批量下载器 |

## §1 机制解剖

### 1.1 小智后端 —— **能力即 provider，能力可插拔**

`main/xiaozhi-server/core/providers/` 实测目录：

```
asr/  llm/  tts/  vad/  intent/  memory/  tools/  vllm/
```

每个子目录都是「**基类（ABC）+ 多个实现**」：

```python
# core/providers/vad/base.py
class VADProviderBase(ABC):
    @abstractmethod
    def is_vad(self, conn, data) -> bool: ...

# core/providers/memory/base.py
class MemoryProviderBase(ABC):
    async def save_memory(self, msgs, session_id=None): ...   # 返回记忆 ID
    async def query_memory(self, query: str) -> str: ...      # 按相似度检索
    def init_memory(self, role_id, llm, **kwargs): ...        # 绑定角色 + LLM
```

**记忆后端有 5 种实现**（实测目录名）：
`mem0ai`（外部 Mem0 服务）· `mem_local_short`（本地短期）· `mem_report_only`（只报告不记忆）·
`nomem`（不记忆）· `powermem`。

> ⭐ **这是本条最值钱的一条**：把「记忆」做成**可插拔后端**，于是
> 「记忆是什么」变成**部署期选择**，不是**编译期决定**。
> NeoTrix 的晶体记忆目前是**写死的一套**（`CrystalConsciousness.memories` + `consolidate`），
> 要做「本地短期 / 外部向量库 / 只报告 / 不记忆」四档，就必须有这层抽象。

### 1.2 Silero VAD —— **双阈值滞回 + 三个防抖参数**（→ 已落进晶体意识）

`core/providers/vad/silero.py` 实测常量：

```python
threshold           = 0.5   # vad_threshold      —— 语音**起**
threshold_low       = 0.2   # vad_threshold_low  —— 语音**落**
min_silence_duration_ms = 1000   # 静音须持续够久，才判定"说完了"
frame_window_threshold   = 3     # 连续 3 帧都判为语音，才算语音活动
```

**为什么重要**：单一阈值在边界上会**抖**（这一帧过、下一帧不过）⇒ 语音被切碎 / 重复触发。
双阈值 = **滞回（hysteresis）**：用两个不同的阈值进和出，中间那段是**迟滞带**，状态不翻转。
外加两个时间参数：**连续帧确认**（抗单帧误判）+ **最小静默时长**（抗过早截断）。

> ⭐ 这是**可以直接搬到晶体意识竞争上的**通用机制：激活得分同样会在阈值附近浮动，
> 单阈值 ⇒ 工作空间每 tick 进出 ⇒ 注意力跟着抖。
> **已落地**（见 §3 改造点 1）。

### 1.3 `mem_local_short` 的「时空记忆编织者」—— **记忆的三维评分 + 淘汰 + 主动关怀**

`core/providers/memory/mem_local_short/mem_local_short.py` 内嵌的 prompt（源码实测原文节选）：

```
### 1. 三维度记忆评估（每次更新必执行）
| 时效性   | 信息新鲜度（按对话轮次） | 40% |
| 情感强度 | 含💖标记/重复提及次数     | 35% |
| 关联密度 | 与其他信息的连接数量      | 25% |

### 2. 动态更新机制
「我叫X」「称呼我Y」 ⇒ 旧名移入"曾用名"、记录命名时间轴、记忆立方追加「身份蜕变」

### 3. 空间优化策略
- 信息压缩术：用符号体系提升密度（"张三丰[北/软工/🐱]"）
- 淘汰预警：当总字数≥900时触发
  1. 删除权重分<60且3轮未提及的信息
  2. 合并相似条目（保留时间戳最近的）
```

记忆结构（要求模型输出可解析 JSON）：

```json
{ "时空档案": { "身份图谱": { "现用名": "", "特征标记": [] },
                "记忆立方": [ { "事件": "入职新公司", "时间戳": "2024-03-20",
                                "情感值": 0.9, "关联项": ["下午茶"], "保鲜期": 30 } ] },
  "关系网络": { "高频话题": {"职场": 12}, "暗线联系": [""] },
  "待响应":   { "紧急事项": ["需立即处理的任务"], "潜在关怀": ["可主动提供的帮助"] },
  "高光语录": ["最打动人心的瞬间，user的原话"] }
```

> ⭐ 四个可直接映射到晶体意识的概念：
> 1. **三维加权评分**（时效 40 / 情感 35 / 关联 25）—— 与小凌的**激活得分**同族，但**加权**而非直接相加；
> 2. **保鲜期**（`"保鲜期": 30`）—— 记忆的**半衰期**。本仓 `decay()` 在生产中**零调用** ⇒ 晶体不会遗忘；
> 3. **淘汰预警 + 合并压缩** —— 容量有界时的**两级**处置（我方当前只有"挤掉"，没有"压缩"）；
> 4. ⭐ **「待响应.潜在关怀：可主动提供的帮助」** —— 这就是**主动发起**的机制来源
>    （对应小智服务端的「主动音频下发」）。⇒ 晶体应当能**自己**产生一次行动，而不只是被动响应。

### 1.4 意图识别 —— **意图即离散动作**

`core/providers/intent/base.py` 实测签名与输出约定：

```python
async def detect_intent(self, conn, dialogue_history, text) -> str:
    """返回: "继续聊天" | "结束聊天" | "播放音乐 歌名" | "查询天气 [当前位置]" """
```

> ⭐「**结束聊天**」= 讲义 DefenseLevel 里的 **LEAVE（离开）**。
> ⇒ 意图层与防御层其实是**同一套离散动作空间**的两端。

### 1.5 打断 —— **显式抢占，不是降音量**

`core/handle/abortHandle.py` 全文（实测）：

```python
async def handleAbortMessage(conn):
    conn.close_after_chat = False
    conn.client_abort = True
    conn.clear_queues()                 # ① 清队列
    await conn.websocket.send(json.dumps({"type": "tts", "state": "stop", ...}))  # ② 停 TTS
    conn.clearSpeakStatus()             # ③ 清说话状态
```

> ⭐ 打断 = **四步显式动作**（置标志 + 清队列 + 停输出 + 清状态），
> 不是"把音量调小"。⇒ 晶体侧对应物是：**威胁压倒一切时，工作空间要收缩到只剩威胁源**。
> **已落地**（见 §3 改造点 3）。

### 1.6 airi —— **monorepo 能力模块化 + 模块事件协议**

`packages/` 实测 20+ 个能力包（`agents` / `audio` / `ccc` / `core-agent` / `core-character` /
`memory-pgvector` / `model-driver-magic-live2d` / …）。模块之间用统一事件协议通信：

```ts
const client = new Client<{ connectionString: string }>({ name: 'memory-pgvector' })
client.onEvent('module:configure', (_event) => { })
```

`packages/ccc/README.md` 实测：它是 **Character Card v3 协议编解码器**（`parseCharacterCardV3`），
README 明确写了 **「本包故意运行时无关」**（不拥有模块设置、本地持久化、对话组装、编辑器行为）。

> ⭐ 两条可抄的纪律：
> 1. **协议层与运行时层分离**（`ccc` 只管信封，不管策略）；
> 2. **能力包可独立运行**（`memory-pgvector` 是个独立进程 + 事件协议，不是库函数）。

### 1.7 my-neuro —— **四 hub 分工 + 热词表 + 下载器的失败纪律**

`full-hub/` 实测：`asr-hub/` `bert-hub/` `rag-hub/` `tts-hub/` + `Batch_Download.py` + `hotwords.txt`。
`omni_bert_api.py` 用 `transformers` 的 `AutoModelForSequenceClassification` 做**情绪分类**。

`Batch_Download.py` 里的一行注释值得单独抄下来：

```python
# 镜像返回 404/5xx 时必须抛错，否则错误页会被当成压缩包保存，多源切换也不会触发
response.raise_for_status()
```

> ⭐ 两条通用纪律：
> 1. **热词表**是让 ASR 认准专有名词的**低成本**手段（`hotwords.txt`）—— 晶体侧对应「领域词表」；
> 2. **下载器必须对 404/5xx 抛错**，否则会把错误页当内容存下来 ⇒ **失败静默变成假数据**。
>    这条与本仓「200 但空体」的抖音失败形态是**同一个病**（见 `DOUYIN-…MECHANISM` §4.2）。

## §2 对 NeoTrix 晶体意识的 6 条改造点

| # | 机制 | 来源 | NeoTrix 现状 | 判定 |
|---|---|---|---|---|
| 1 | **双阈值滞回 + 确认窗口 + 最小驻留** | Silero VAD | 激活竞争原为**单阈值** ⇒ 边界抖动 | ⭐ **已落地**（本窗） |
| 2 | **显式抢占**（威胁触发 ⇒ 工作空间收缩） | `abortHandle.py` | `Guard` 只是"一个决策"，不抢占 | ⭐ **已落地**（本窗） |
| 3 | **记忆三维度评分**（时效/情感/关联） | `mem_local_short` | 激活得分是**六因子直接相加**（小凌原式） | **ledger-intake**（刻意不改：小凌原式是「直接相加」；加权版属另一套口径） |
| 4 | **记忆保鲜期 / 遗忘** | `mem_local_short` 的 `保鲜期` | 本仓 `decay()` **生产零调用** ⇒ 晶体不会遗忘 | **ledger-intake · 高优先**（下一窗） |
| 5 | **主动发起**（「潜在关怀：可主动提供的帮助」） | `mem_local_short` + 小智「主动音频下发」 | 晶体只**被动**产出行动（由输入驱动） | **ledger-intake · 高优先**（下一窗） |
| 6 | **记忆后端可插拔**（5 种实现） | 小智 `memory/` 5 个 provider | 记忆实现**写死** | **ledger-intake**（架构级改动，需 ADR） |

## §3 本窗已落地的两条（代码位置）

### 改造点 1 · 滞回 + 确认窗口 + 最小驻留

`neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs`：

| 常量 | 值 | 对应 Silero 参数 |
|---|---|---|
| `ACTIVATION_THRESHOLD_DEFAULT` | 1.25 | `vad_threshold`（起） |
| `ACTIVATION_RELEASE_RATIO` | 0.6 | `vad_threshold_low`（落）⇒ 释放阈 = 0.75 |
| `ACTIVATION_CONFIRM_TICKS` | 2 | `frame_window_threshold` |
| `ACTIVATION_MIN_DWELL_TICKS` | 2 | `min_silence_duration_ms` |

`consciousness.rs::run_competition` 实现了三段逻辑：
**准入**（连续过阈达窗口）· **保留**（低于释放阈且未满最小驻留）· **腾位**（`evicted` 计数）。
`NtWorkspace` 增 `release_threshold` / `streak` / `release_streak` / `evicted` 四个可观测字段。

### 改造点 2 · 保护机制 ⇒ 显式抢占

`consciousness.rs::preempt_for_guard`：威胁因子 ≥ 阈值时，**工作空间收缩到只剩最高分项**
（`admitted.truncate(1)` + `evicted` 计数）。
⛔ **只收缩工作空间，不删记忆** —— 讲义「意识封存 ≠ 自我毁灭」。

## §4 落地后的自检（证据）

```
cargo test -p neotrix --lib
  → test result: ok. 14399 passed; 0 failed; 41 ignored; 0 measured; 0 filtered out

新增测试（11 项，全部 ok）：
  test_activation_score_prefers_goal_relevant_lesson
  test_competition_admits_above_threshold_and_counts_rejected   ← 钉住确认窗口
  test_deep_seed_is_latent_not_competing
  test_workspace_capacity_is_bounded
  test_update_present_commits_then_abandons_goal_with_trace
  test_high_threat_sensitivity_triggers_guard
  test_react_moves_emotion_and_recovers_toward_baseline
  test_self_report_exposes_depth_distribution
  test_awareness_rises_when_present_has_focus
  test_memory_depth_defaults_for_legacy_snapshots
  test_consciousness_state_legacy_json_parses
  test_activation_hysteresis_prevents_boundary_thrash           ← 钉住滞回与最小驻留
  test_guard_preempts_workspace_but_keeps_memories               ← 钉住抢占且不删记忆

python3 plugins/scripts/ops/nt_lock_audit.py
  → [lock-audit] 扫描 neotrix-core/src — 可疑 0 处
```

## §5 未完成（下一窗的最小可交付）

按「ledger-intake」优先级：

1. **主动发起**（改造点 5）—— 给 `NtActionKind` 加 `Initiate`，
   触发条件取自「待响应.潜在关怀」式结构：**存在未处理的潜在关怀条目** ⇒ 晶体自己开口。
   ⛔ 必须带**冷却**（否则会变成话痨）—— 参照小智的 `主动音频下发` 需要显式开关 + 节流。
2. **保鲜期 / 遗忘**（改造点 4）—— 兑现 `decay()`（当前生产零调用），
   并在 `NtWorkspace` 侧体现「因过期而被挤出」与「被挤出 ≠ 被删」的区别。
3. **记忆后端可插拔**（改造点 6）—— 需先出 ADR（影响 `CrystalState` 的持久化格式）。

## §6 参考

- 小凌意识机制（上游）：`ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md`
- 抖音解析机制：`DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md`
- 取证文件（raw 取件路径）：
  - `xinnan-tech/xiaozhi-esp32-server` → `main/main/xiaozhi-server/core/{providers/{vad,memory,intent}/base.py, providers/vad/silero.py, providers/memory/mem_local_short/mem_local_short.py, handle/abortHandle.py}`
  - `moeru-ai/airi` → `main/packages/ccc/README.md`, `main/packages/memory-pgvector/src/index.ts`
  - `morettt/my-neuro` → `main/full-hub/{Batch_Download.py, omni_bert_api.py}`
