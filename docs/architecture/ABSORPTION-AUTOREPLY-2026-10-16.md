# ABSORPTION-AUTOREPLY-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo README 全文（30★/7 fork，Apache-2.0，`DreDabe/auto-reply`）。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 本体 | 基于 VLM 的桌面端智能自动回复系统（灵感来自 SightFlow，Apache-2.0） |
| 核心能力 | 视觉驱动对话检测；多模式管理（独立 Prompt、情感分析开关、统一开头）；特定对象路由（称呼+关系注入 Prompt）；半自动/全自动回复；工作记忆引擎 L1/L2/L3；情感分析（BERT、Python 子进程、本地执行，文本不离开本机） |
| 工作记忆引擎 | L1 结构化轨迹（时间戳/界面状态/判断依据/动作/结果）；L2 轨迹回放（时间轴卡片+截图高亮）；L3 经验沉淀（轨迹归纳为经验卡片，运行时注入 Prompt，效果可量化统计） |
| 情感分析 | 可选启用 BERT 情感分类器；训练用 Kaggle 数据集；模型保存为 `sentpredict/models/best.pt`；模式详情开关控制 |
| 输出 | JSON 结构化发现 + Markdown 报告 |
| 约束 | Electron + TS/Node + Python；本地存储，不上传服务器；API Key 本地加密；Skill HTTP Server 仅监听 127.0.0.1 |
| 许可 | Apache-2.0（可取设计，非 copyleft，不触发 NTS-B10 限制） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| BERT 情感分类（本地子进程，置信度输出，文本不离开本机） | `l4_emotion/nt_feel/affective_interface.rs` 人类情感识别（现有词典+LLM 双层检测） | 确认 · 接线：增强置信度/证据等级（见 §2） |
| 工作记忆引擎 L3（轨迹→经验卡片→运行时注入 Prompt→效果量化） | `l4_emotion/nt_memory/` 记忆系统（现有）；affective_interface 可接入近期经验作为情绪判断上下文 | 确认 · 接线：记忆经验注入接口（见 §2） |
| 多模式管理（每个模式独立 Prompt、情感开关、统一开头） | `l4_emotion` 关系阶段 + `neotrix-types/self_model` persona（现有） | 确认 · 零动作（命格/模板见 §3） |
| 特定对象路由（称呼、关系描述注入 Prompt，个性化回复） | `affective_interface.rs` RelationshipStage（现有 Stranger→Bond） | 确认 · 零动作 |
| 本地执行、文本不离开本机、可选开关 | NeoTrix fail-open + 零新第三方依赖（R-P48） | 确认 · 印证，不引入 Python/BERT 依赖 |

## §2 接线（生产代码，本会话完成）

1. `neotrix-core/src/l4_emotion/nt_feel/affective_interface.rs`：
   - `UserAffectObservation` / `UserAffectSnapshot` 新增 `confidence: f64`（参考 BERT 分类置信度输出）；
   - 新增 `AffectEvidence` 证据等级（Lexicon / Llm / MemoryExperience / Hybrid）；
   - 新增 `inject_memory_experience(&mut self, experience: &str)`：将近期工作记忆经验卡片作为情绪判断上下文（参考 auto-reply L3 经验沉淀运行时注入）；
   - `detect_from_text` 按证据等级输出置信度，词典命中多→高，LLM→中高，中性→低。
2. `crates/neotrix-types/src/core/self_model.rs`：
   - 新增 `Destiny`（命格）枚举 + `FateTemplate`（命格模板：核心公理/价值取向/情感基调 PAD 偏移/行为约束），基于 `CONSCIOUSNESS-CHARTER` D1-D4/G1-G4；
   - `SystemSnapshot` 新增 `destiny: Option<Destiny>`，命格影响情感识别的共情偏好（不同命格对同一用户情绪不同共情权重）。
3. 零新建平行模块：全部在上述两个现有文件内增强；不引入 Python/BERT/新第三方依赖。

## §3 接线不做（明确边界）

- 不克隆 auto-reply（Electron/TS/Node，非 NeoTrix Rust 生产栈）；
- 不引入 Python/BERT 运行时（零新第三方依赖，R-P48）；
- 不新建并行的「情绪识别模块」或「命格模块」；命格挂在 `self_model`，情感增强挂在 `affective_interface`。

## 附

auto-reply 的「工作记忆引擎 L3（经验卡片运行时注入，效果量化）」与 NeoTrix L3 经验（LESSONS 体＋门自证）同构，可作为记忆系统经验注入的设计参考；BERT 情感分类的「本地、可选、置信度输出」与 NeoTrix「双层检测＋fail-open」设计原则一致。