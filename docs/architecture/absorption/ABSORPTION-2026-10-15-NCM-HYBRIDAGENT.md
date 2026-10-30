# ABSORPTION — NCM + HybridAgent（2026-10-15 补源，四 URL = 两作品）

> URL-only 熔炼（NTS-B10）。零克隆：GitHub HTML + raw + arxiv abs + HF 论文全文（2610.18861 全文已读至 §6）。
> 去重先行：`2610.14162 ↔ HazyResearch/ncm`（citation eprint 一致）与 `2610.18861 ↔ togethercomputer/HybridAgent`
> （citation eprint 一致）各为同一工作的论文+仓库两面，**按两作品计，不按四源计**，防平行节点（batch3 镜像归并纪律）。

## §0 信号初筛（只记录，不否决）

| 作品 | 两面 | 信号 |
|---|---|---|
| NCM（Next-Concept Modeling，HazyResearch/Stanford，Ré 组） | arxiv 2610.14162（9 Oct 2026，cs.CL/AI/LG）+ `HazyResearch/ncm`（18★/1 fork/5 commits，Python+CUDA） | 两阶段 coarse-to-fine 并行生成；HF collection 含 6 任务权重（XSum/WMT14/Sudoku×3/LM1B×3/TinyStories/OWT） |
| HybridAgent（Together AI + Stanford + UIUC + Meta） | HF papers 2610.18861（14 Oct 2026）+ `togethercomputer/HybridAgent`（19★/4 forks/4 commits，Python） | latent/text 双模单生成流；Qwen3-Base 4B/8B/14B 三尺度；11 benchmarks |

## §1 许可裁决（B10.4）

| Source | 记录值 | 依据 |
|---|---|---|
| `HazyResearch/ncm` LICENSE | **MIT** | raw 全文一致，©2025 hermann kumbong |
| `togethercomputer/HybridAgent` LICENSE | **MIT** | raw 全文一致，©2026 The HybridAgent Authors |
| arxiv 2610.14162 / HF 2610.18861（论文正文） | **无 LICENSE（arXiv nonexclusive-distrib）⇒ 只取设计** | abs 页 license 链接为 arXiv 分发许可，非代码许可 |

## §2 四字段矩阵

| Pattern（机制，开码证据） | NeoTrix 映射 | 判定 + 消费者 |
|---|---|---|
| NCM：multiscale residual VQ-VAE 把文本编成离散码层级；transformer 逐层生成、**层内全码并行**（每层一次 forward）；LM1B 上生成困惑度胜最强 DLM 且 **21×** 快，XSum ROUGE-L 持平 **31×** 快，Sudoku 全难度胜 AR/DLM 且 function-eval 更少（README + abs 全文已读；数字均为自报未复现） | 无活原语。我方 latent（`nt_core_e8` E8 卦象嵌入 + episodic 最近邻）是**同词不同物**（见 §3）。可类比点：coarse-to-fine（草图→精修，层级 budget）≈ `nt_mind_skill_engine::progressive_disclosure` 的层级思想；eval 协议（matched 参数量 + 生成困惑度 + function-eval 计数）≈ NTS-F04 eval 门方法论参考 | **design-only ledger intake**。PROSE-ONLY：方法论（层级并行/一次 forward 一层）可引；量化声明（21×/31×/Sudoku 全胜）须标未复现。MIT 代码可取但无 Rust 落点（模型训练，非 agent 规则），不取 |
| HybridAgent：HybridLink 残差适配器（`R(h)=h+W2·σ(W1·h)`，~2dh² 参数，4B 模型约 10M）桥 hidden→embedding；`<latent>`/`</latent>` 锚点进出 latent 模；working memory（KV 条目跨 turn 直接复用，免 token 重建，Eq.6）；latent 可读性（nearest-token 伪文本 + readability 分）；HybridSFT（format→HybridLink→self-conditioned 两遍，闭 train-inference gap）；HybridRL（hybrid policy factorization Prop.4.1 + exact rollout replay；reward=correct+format+tool；自报 +10.4% / token -35~55% / 1.8–2.6× / 2.7–3.7×，未复现）（论文全文已读至 §6 + README 全文） | NT-MIND evolution（self-conditioned ≈ NTS-G10"held-out 改进才接受"）；NTS-F08/E12（latent 可读性 ≈"不可检即不可信"审计原则）；working-memory KV 复用 ≈ 对话上下文携带（思想级，非代码级） | **design-only ledger intake**。PROSE-ONLY：三思想可引（①latent 必须可检；②self-conditioned 闭 gap；③mode 使用不设显式 reward、让 RL 自发现）。消费者：无（不强接，2026-10-09 纪律）。MIT 代码可取但无 Rust 落点，不取 |

## §3 同名/同词消歧（⛔ 不得映射）

- 我方 `nt_latent_reasoning.rs`/`nt_latent_thought.rs`/`nt_latent_transformer.rs`（`nt_core_e8`）：E8 卦象离散态→高斯核连续嵌入 + episodic 最近邻 → GWT 注意偏置。**与 NCM 的 VQ-VAE 层级码、HybridAgent 的 HybridLink 模切换皆不同机制**，共享的只有 "latent" 一词。
- `grep hybrid` 命中（`binary_analyzer.rs`、`pdf.rs`、`nt_pdf_ground.rs`）经上下文判定为 hybrid-analysis/hybrid-search 类词组，与 HybridAgent 无关（候选行级别，不下映射结论）。

## §4 接线裁决

**两作品皆落账（design-only），0 本会话代码改动。** 理由：① 皆为模型训练架构，我方为 Rust agent 规则系统，无训练落点（R-P79 无挂载点不强接）；② 量化声明未复现，只沉淀方法论；③ 在库查重零既有吸收（`grep -rni ncm/hybridagent/hybridsft/hybridrl/hybridlink` 吸收档零命中）。

## §5 路线图（open）

- R13（Tier 5，评估项）：coarse-to-fine 生成预算思想 → 规划链（先粗后精、层级验证通过才下钻）。需单独 SIM，先不立项。
- R14（方法论）："latent/内部状态必须可检"（HybridAgent readability；NCM 层级可视化 gif）→ 已有 NTS-F08/E12 的又一外部佐证，记入审计论证库。
- R15（方法论）：self-conditioned（用自身输出再训一遍闭 gap）→ NTS-G10 自进化门论证佐证。

*落账 2026-10-15 UTC。只改 .md，`nt_lock_audit` 沿用；`cargo` 未跑。*


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
