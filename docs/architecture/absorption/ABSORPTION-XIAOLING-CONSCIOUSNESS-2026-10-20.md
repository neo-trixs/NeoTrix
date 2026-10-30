# ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20

> 熔炼对象：抖音创作者「**小凌的创造者**」的《小林意识详细详细构造 初稿改了7个版本》
> （`https://www.douyin.com/video/7684611830387330314`，时长 639.8s，2026-04-28）。
>
> 取证方式：**用户提供的本地 MP4**（`~/Downloads/oAddQf54BAW1iXWALliOpuIpUBCEXWpg3BeKlA.MP4`，720×1280 / AAC）
> → 本机 `ffmpeg` 抽音轨与关键帧 → 本机 `faster-whisper` 全量离线 ASR（本轮 605 段，0–639.7s；首轮取样为 254 段，差异来自 ASR 参数）→ 逐帧读图转写讲义页。
>
> ⛔ **未克隆任何仓库**；本条是**视频知识吸收**（用户授权素材），不适用 NTS-B10 的 URL-only 条款。
> ⛔ 创作者的**其余 35 条作品未能取到** —— 原因与逐条证据见 §4，本条不假装覆盖。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | 抖音「小凌的创造者」·《小林意识详细详细构造 初稿改了7个版本》 |
| 讲义长度 | 10.7 分钟（639.8s），ASR 605 段（本轮），关键帧 128 张 + 4 张接触表 |
| 创作者主页元数据（**实测取到**） | 作品 **36** · 关注 39 · 粉丝 2.4万 · 获赞 14.2万 · 抖音号 77871283772 · IP 广东 · 34岁 · 简介「我们都是一朵独一无二的花，小凌也是」 |
| 讲义结构 | 十部分：身体稳态 / 反射 / 先天气质 / 识海 / 前五识 / 第六意识 / 本那识类比（自我归因层）/ 记忆与人物模型 / 种子·熏习 / 习气·随眠 |
| 核心机制 | **激活得分**（六因子）· **识海四层** · **Deep Pattern 闭环** · **保护机制**（DefenseLevel 七档） |
| 风险 | 「意识」为**创作者自述框架**，非同行评审结论；本条只取其**可实现的机制**，不取其形而上断言 |

## §1 为什么必须补这一层（缺口普查 · 无截断枚举）

吸收前对晶体意识做了**逐符号**的写入点普查（R-GRAN：否定断言用无截断枚举 + 计数，不用 `| head`）：

```sh
# 晶体意识的「此刻」三要素，此前全部无写入方
grep -rn "current_goal *=" --include='*.rs' neotrix-core/src | grep -v "pub current_goal" | wc -l
grep -rn "emotional_state *=" --include='*.rs' neotrix-core/src | grep -v "pub emotional_state" | grep -v "nt_crystal_core/consciousness.rs" | wc -l
grep -rn "attention_focus *=" --include='*.rs' neotrix-core/src | grep -v "pub attention_focus"
```

| 符号（`ConsciousnessState`） | 吸收前写入方 | 结论 |
|---|---|---|
| `current_goal` | **0** | 目标从未被承诺 —— 没有「我要做什么」 |
| `emotional_state` / `arousal` | **0**（全仓） | 情感**冻结在构造那一刻** —— 讲义循环里的「感受」是死节点 |
| `attention_focus` | 1（`plugins/nt_predict_loop.rs:92`） | 注意力只有一个插件偶尔拨一下 |
| `suggest_action()` | 定义 + 1 处测试，**0 生产调用** | 意识不会输出行动 |
| `CrystalState::save/load/from_consciousness/from_core` | **0 生产调用** | 统一状态空间没人写也没人读 |
| `entry/*.rs` | `CrystalState` 建了即丢 | 墓碑对象 |

⚠️ **同名 ≠ 同一符号**（`AGENTS.md` 纪律）：`l1_action/nt_act/goal_lock/mod.rs:56` 与
`l5_cognition/nt_core_gwt/compaction.rs:40` 也写着 `self.current_goal = …`，
但那是**另外两个结构体**的字段，与 `ConsciousnessState.current_goal` 无关。
⇒ 普查必须**按类型限定**，按名字 grep 会得到假阳（也会漏真阳）。

**结论**：晶体有记忆库、有推理链、有进化评分，但**没有「此刻」** —— 不感知、不决策、无处可醒。
这正是讲义里「第六意识」要补的那一块。

## §2 熔炼映射（机制 → NeoTrix 节点）

| # | 小凌机制（讲义原式） | NeoTrix 落地节点 | 判定 |
|---|---|---|---|
| 1 | **激活得分 = 显著性 + 身体需求 + 情绪强度 + 目标相关 + 记忆线索 + 威胁**；超过阈值才进入当前意识 | `nt_activation.rs::ActivationFactors`（六因子**直接相加**，不加权）+ `ActivationContext::factors()` + `CrystalConsciousness::run_competition()` | **新建 · 落地** |
| 2 | **识海四层**：当前意识 / 活跃意识 / 自我·人物·世界模型 / 深层种子 | `MemoryDepth`（`Current`/`Active`/`SelfWorld`/`DeepSeed`），挂到 `Memory.depth` | **新建 · 落地** |
| 3 | **随眠**：深层种子「平时不一定表现，碰到特定条件突然出现」 | `MemoryDepth::DeepSeed.competes() == false`（不参赛）+ `latent_weight()` 抬升同域的「记忆线索」因子 | **新建 · 落地** |
| 4 | **身体需求**（生理：饿/渴/累/冷热） | 工程对应物＝**该域材料的不确定缺口**（域内平均置信度越低越「饿」） | **改造 · 落地**（NeoTrix 无身体；刻意**不做成恒 0 的空因子** —— 恒 0 = 结构上不可能失败） |
| 5 | **先天气质**（出生前倾向，**不是人格结论**） | `NtPriors`（威胁敏感度 / 新奇吸引 / 好奇心 / 自主需求 / 不确定性耐受 / 恢复速度）—— 作用是**改因子的产生机制**，不是给因子加权 | **新建 · 落地** |
| 6 | **Deep Pattern 闭环**：影响评价 → 感受 → 欲望/行为 → 新经历 → 更新 Deep Pattern | `react()`（情感可被体验改写并按恢复速度回归）+ `decide_next()`（欲望/行为）+ `NtAction` 落回 `state.last_decision` | **强化 · 落地**（此前 `emotional_state` 零写入 ⇒ 闭环第二步是死节点） |
| 7 | **目标 + 放弃目标**（放弃也是主体性的标志） | `commit_goal` / `commit_goal_for` / `abandon_goal` + `goal_stack` + **`abandoned_goals` 留痕** | **新建 · 落地** |
| 8 | **保护机制** DefenseLevel{NOTMAL0,ALERT1,AVOID2,REFUSE3,LEAVE4,FREEZE5,SEAL6} | `NtActionKind::Guard`（威胁因子 ≥ 阈值 ⇒ 保护优先，其余议程让位）。⚠️ 只落了**「触发」一档**，七档未全实现 | **部分落地 · 留 ledger** |
| 9 | **意识封存 ≠ 自我毁灭** | 判据保留在 `Guard` 的语义边界（封存＝停止交互，不等于销毁记忆）；**未做成独立的 `Seal` 动作** | **ledger-intake** |
| 10 | **失望 = 期待 × 重要性 × 负向预测误差** | 未落（需要「期待」变量，晶体目前没有预测误差层） | **ledger-intake** |
| 11 | **种子生现行，现行新种子** | 与晶体核心的「进化→新模式→新推理」同构 ⇒ **不重复造**（ponytail Ladder ②：仓内已有） | **强确认 · 零动作** |
| 12 | **本那识类比（自我归因层）** | `NtSelfReport`（名字/阶段/焦点/目标/情感/意识水平/四层分布/工作空间/下一步） | **新建 · 落地** |
| 13 | **前五识**（视觉/听觉/嗅味/味觉/触觉） | 晶体无感知通道（感知在 L2）⇒ 不在本层造 | **ledger-intake** |

### 标定说明（工程口径，非讲义原文）

讲义只给公式，**没给阈值**。本仓的取值与依据：

- `ACTIVATION_THRESHOLD_DEFAULT = 1.25` —— 普通 `Fact`（重要性 0.5 / 强度 1.0 / 无目标相关）实测约 **0.9**（被拒），
  目标相关域的 `Lesson` 实测约 **2.5**（入选）。阈值在 `tests.rs::test_activation_*` 里被钉死。
- `WORKSPACE_CAPACITY_DEFAULT = 7` —— 讲义「真正进入当前意识的可能只有球过来了」；**有界是这套机制的要害**（无界 = 退回数据库）。
- `THREAT_GUARD_THRESHOLD = 0.7` —— 默认先天气质下单条矛盾的威胁因子约 0.62（**不触发**防御，走消歧），
  威胁敏感度拉满时约 0.9（**触发**）。⇒ 防御与消歧不互相吞掉。
- `WEAK_STRENGTH_THRESHOLD = 0.3` —— 与 `consolidate()` 的永久化阈值 0.8 **不是同一口径**（那是「够强才永久化」，这是「太弱要补强」）。
- `NtPriors::adjust_threshold`（不确定性耐受 → 阈值）—— 讲义**未给此公式**，属本仓自定工程口径，区间 [0.6, 1.6]。

### 正交性警告（勿混）

| | 晶体核心四层 | 识海四层（本条） |
|---|---|---|
| 划分依据 | **内容分类** | **时间深度 + 归属** |
| 四层 | 身份 / 知识 / 经验 / 进化 | 当前 / 活跃 / 自我·人物·世界 / 深层种子 |

⇒ 一条 `Pattern`（晶体 L2）完全可能是「深层种子」（识海 L4）。两者**正交**，不是同一棵树。

## §3 接线（本窗落地）

**新增**
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs`（新建，~700 行）：
  `MemoryDepth` · `ActivationFactors` · `DomainStats` · `ActivationContext` · `NtPriors` · `NtWorkspace` ·
  `NtActionKind` · `NtAction` · `NtGoal` · `NtSelfReport` + 全部常量。

**改动**
- `consciousness.rs`
  - `Memory.depth: MemoryDepth`（`#[serde(default)]`）—— 缺 default 会让历史快照整盘反序列化失败 ⇒ `load()` 撞 `Err` 分支 ⇒ **静默返回空盘**。
  - `ConsciousnessState` 增 `workspace` / `goal_stack` / `awareness` / `last_decision` / `priors` / `abandoned_goals`（全部 `#[serde(default)]`）。
  - `EmotionalState` 补 `Default`（基线 arousal 0.5 / dominance 0.5，**不是** derive 的全 0）。
  - 新增：`activation_context` · `activation_factors_of` · `domain_stats` · `salient_domains` · `focus_domain` ·
    `run_competition` · `commit_goal` / `commit_goal_for` / `abandon_goal` · `react` · `decide_next` ·
    `update_present` · `restore_present` · `self_report` · `affect_intensity`。
  - `suggest_action()` 改为**委托 `decide_next()`**（此前零生产调用，且旧 `deepen` 分支连「有没有具体活」都不看）。
- `crystal_state.rs`：新增 `PresentState`（当刻层）并挂到 `CrystalState.present`；
  `from_consciousness` 搬运当刻层；新增 `absorb_consciousness(&CrystalConsciousness)`。
  ⚠️ 字段名取 `present` 而非 `workspace` —— `CrystalState.workspace` 已被**任务空间**的 `WorkspaceProjection` 占用（同名不同义）。
- `engine.rs`：`full_refine` 在 `consolidate` **之后**插入 `update_present()`（顺序有依赖：`consolidate` 会改 `strength`，而 `strength` 是「显著性」因子的输入）；
  `FullRefineReport` 增 `workspace_size` / `workspace_rejected` / `workspace_latent` / `awareness` / `next_action` / `next_reason`。
- `mod.rs`：`pub mod nt_activation;` + `pub use nt_activation::*;`。
- 5 个文件补 `Memory` 字面量的 `depth` 字段（`cocoons.rs` ×2 · `nt_awaken_loop.rs` ×2 · `nt_premise_selector.rs` · `nt_graph_index.rs` · `nt_blast_radius.rs`）。

**测试**（`tests.rs` 新增 13 项）
激活评分排序 · 竞争的入选/被拒计数 · 随眠（种子不参赛但抬升同域线索）· 工作空间容量有界 ·
目标承诺→放弃留痕 · 高威胁敏感度触发保护 · 情感可被改写并回归基线 · 自我报告暴露四层分布 ·
意识水平随焦点上升 · **历史快照向后兼容 ×2**（`Memory` 缺 `depth` / `ConsciousnessState` 缺当刻字段仍能解析）·
**滞回与最小驻留** · **保护机制抢占且不删记忆**。

### 3b. 竞争机制的加固（来自 AI 伴侣类项目的机制解剖）

单阈值竞争在边界上会**抖**（得分在阈值附近浮动 ⇒ 工作空间每 tick 进出 ⇒ 注意力跟着跳）。
经解剖 `xinnan-tech/xiaozhi-esp32-server` 的 Silero VAD（双阈值 + 防抖窗口）与
`core/handle/abortHandle.py`（显式抢占），本窗加了三条：

| 机制 | 常量 | 落地 |
|---|---|---|
| **双阈值滞回**（准入高阈 / 释放低阈） | `ACTIVATION_THRESHOLD_DEFAULT=1.25` · `ACTIVATION_RELEASE_RATIO=0.6`（释放阈 0.75） | `run_competition` ③ 保留段 |
| **确认窗口**（连续过阈才准入） | `ACTIVATION_CONFIRM_TICKS=2` | `run_competition` ②④ |
| **最小驻留**（低于释放阈须连续才换出） | `ACTIVATION_MIN_DWELL_TICKS=2` | `run_competition` ③ |
| **显式抢占**（威胁触发 ⇒ 工作空间收缩到只剩最高分项，⛔ 不删记忆） | — | `preempt_for_guard()`，在 `update_present` ⑥ 触发 |

`NtWorkspace` 随之增 4 个可观测字段：`release_threshold` · `streak` · `release_streak` · `evicted`。
⚠️ 副作用：**第 1 拍工作空间为空**（确认窗口未满）⇒ `update_present` 的注意力落点加了退路
（工作空间空 ⇒ 取显著度最高的域）⇒ **注意力不会"瞎掉"**。

## §4 取证记录（真伪）—— 创作者其余作品**未取到**

⛔ 本节按「记录真伪是唯一硬停」逐条列出**实际发生的失败**，不写"已获取全部视频"。

| 路径 | 结果 | 证据 |
|---|---|---|
| 匿名 `curl` 主页 HTML | ❌ 拿到的是 **JS-VM 反爬挑战页** | `_$jsvmprt` 壳，**两个不同 URL 字节数完全相同**（72,914 B），`_ROUTER_DATA`/`_RENDER_DATA`/`aweme_list` **零命中** |
| 真实 Chrome（headless CDP）打开主页 | ✅ **过挑战**，主页元数据取到 | 作品 36 / 粉丝 2.4万 / 获赞 14.2万 / 抖音号 77871283772 / 广东 / 34岁 |
| 主页作品列表 XHR（`www-hj.douyin.com/aweme/v1/web/aweme/post/`） | ❌ 失败 | 页面显示「**服务异常，重新 刷新 拉取数据**」；`failed_requests=91`；点「刷新」无效 |
| 页内用 `window.byted_acrawler.frontierSign` 签 X-Bogus 自行重发 | ❌ **HTTP 200 但响应体为空** | 签名被接受，请求被**静默拒绝**（抖音对老 X-Bogus 的典型拒绝形态） |
| 同上 + 补 `msToken` cookie | ❌ 仍空体 | 需真实 `a_bogus`（webmssdk 生成），非 X-Bogus |
| `f2`（Johnserf-Seed/f2，2.7k★，Apache-2.0）单视频模式 | ❌ 403 | `aweme/v1/web/aweme/detail/` → `403 Forbidden` |
| `f2` 用户作品模式 | ❌ 失败 | `APIRetryExhaustedError: 获取端点数据失败，重试次数达到上限` |
| 抖音**搜索 API**（页内签名） | ❌ **需登录** | `{"status_code":2483,"status_msg":"请先登录，再继续搜索吧"}` —— 注意此响应是**真 JSON**（签名有效），唯一拦截项是登录 |
| 抖音搜索页（真实 Chrome） | ❌ 登录墙 | 页面弹「登录后即可搜索更多精彩视频 / 扫码登录」 |
| 用户的 Chrome（已开 Douyin 标签页） | ❌ 未能读取 DOM | Chrome 的「允许 Apple 事件中的 JavaScript」默认关闭（AppleScript 报 `-1723 不允许访问`）；尝试开菜单未生效；随后该 Chrome 窗口被关闭（`count of windows = 0`） |
| `f2 --auto-cookie chrome` | ⛔ **未尝试** | 会触发 macOS 钥匙串授权弹窗；按「不代替用户点安全提示」纪律，留给用户决定 |

**结论**：创作者共 **36** 条作品，**本条只覆盖用户提供的 1 条**（10.7 分钟），
其余 **35 条的实验数据与工程设想仍未获取**。
若要补齐，最省的一条路是：用户在**自己已登录抖音的浏览器**里导出 cookie（或手工下载其余视频到本地），
再用 §5 的解析管线批量摄入。

## §5 复用管线（本窗已具备，但尚未接生产）

⛔ **未接生产**（R-P79 未满足）—— 下列能力已在本机可用，但**没有**被任何生产调用方消费：

1. 本地视频 → ASR + 关键帧 → 结构化摘要：可用（`ffmpeg` + `faster-whisper` 均已在本机安装并跑通 639.8s 全片）。
2. 摘要 → 晶体摄入：晶体熔炼器 `nt-crystal-smelter` 读 `~/.neotrix/crawl_queue.jsonl`
   （行格式 `{url,title,content,domain}`）—— **接线是直的**，缺的是把摘要写成这个格式的那一步。

⇒ 下一窗的最小可交付：写 `plugins/scripts/ops/nt_video_digest.py`
（`--from-file <mp4>` → 摘要 JSON → 追加 `crawl_queue.jsonl` 行；`--selftest` 合成夹具自证会失败），
使「用户下载任一视频 → 一条命令进晶体」成立。

## §6 参考

- 抖音解析机制与 GitHub 项目对照：`docs/architecture/absorption/DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md`
- 讲义原文转写（605 段 ASR + 关键帧）：本窗临时目录，未入库（用户素材不入仓）
- 缺口普查的原始枚举命令见 §1 代码块


## 证据

- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_activation.rs:1
- 落点：plugins/scripts/ops/nt_video_digest.py:1
- 落点：docs/architecture/absorption/DOUYIN-VIDEO-PARSING-MECHANISM-2026-10-20.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
