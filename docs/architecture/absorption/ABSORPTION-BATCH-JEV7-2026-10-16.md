# ABSORPTION-BATCH-JEV7-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。7 源 repo 页＋4 源码深读
> （router.py 全文／anatomy SKILL.md 全文／jev-ultrafast AGENTS.md／shadow-to-live.md）。
> 许可：manimgx MIT（自码；wheels 含 GPL 件，只取设计）/ rsdoctor MIT /
> jev-ultrafast MIT / hermes-nerve MIT / skill-router MIT /
> hermes-jev-skills MIT / hermes-jev-plugin MIT。以下皆为己方表述。

## §0 信号

| 源 | 关键信号 |
|---|---|
| manimgx 1.5k★ | Manim CE 兼容 API on Rust＋wgpu（90.6×）；agent-first（llms.txt＋`inspect` 故事板＋skill）；基准诚实（场景/设置/每次运行全公开） |
| rsdoctor 1.1k★ | 构建数据上自定义规则＋anti-degradation；编译可视化＋耗时分析 |
| jev-ultrafast 23k★ | 推测式 op＋target 单请求；小 LLM 只写 TYPE_TEXT；执行器重验新鲜度/遮挡；模型输出永不变选择器/坐标/JS（类型边界）；DONE≠证明（独立验证）；诚实局限（3 次重复≠通用基准） |
| hermes-nerve 42★ | 锁定 DoD＋证据三态（claim≠VERIFIED_PASS）；确定性完成门不可被语义覆盖；Jev 每 token 须自证（健康运行 ≤2% 开销）；后继 run 继承已验证事实；权威模型（永不拥有规范状态）；provider 中立 seam（jev/shadow/laya） |
| skill-router 14★ ＋router.py | 两阶段（wide Choice＋3 Noul gate→narrow Choice＋逐候选 fits）；阈值在码（gate .30/fits .40/margin .15，50 样本 tfl 实测调出）；分歧即沉默（错名贵过无名）；255 cap 分块＋`none_of_these`＋bit-stable 排序；逐 turn 单行日志＝记分卡一半；西语 fits −0.14 语言偏差 |
| hermes-jev-skills 1.1k★ | 12 决策全实测成本；shadow-first；处处 fail-open；与模型对错无关的护栏（风险词永不最低档／大上下文不中途降档／确信才丢／只返表内 action id）；handoff 实测：Jev 摘要召回＜纯 transcript；密钥走 OS store；shadow-to-live（PASS 才上线＋AUC/校准表/阈值 sweep＋UNKNOWN≠PASS） |
| hermes-jev-plugin 11★ | 4 工具（check/route/score/evaluate）＋编码配方（失败分诊 Noul／review 门／路由／分级）；容差带断言（±0.02 漂移） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 两阶段路由＋gate＋fits-override＋分歧沉默 | `skill_registry.rs:135-174` 三层路由（打分→触发→全文→DirectLlm） | 确认＋**intake**：我方无弱匹配弃权（恒有兜底）；沉默纪律＋fits 式复核＋阈值入码待 skill 路由面（激活＝路由校准实验先行） |
| 阈值 50 样本实测＋语言偏差 −0.14 | nt_jev 校准（Brier/ECE/coverage@precision，`eval.rs:105-153`） | 强确认 · 零动作（阈值须自带数据，印象流免谈——同构纪律） |
| 逐 turn 单行日志＝记分卡一半 | nt_jev `EvalReport`＋`nt_jev_live_eval.py` | 强确认 · 零动作 |
| shadow-first＋UNKNOWN≠PASS＋AUC/校准 | 新门 `--selftest` 活/死双夹具＋“先证失败” | 强确认 · 零动作 |
| 确定性完成门不可语义覆盖 | 变异分诊（survivor 永不是报告）＋E09 对抗对子 | 强确认 · 零动作 |
| 权威模型（不拥有规范态）＋后继继承已验证事实 | facade 纪律（消费方本层门面）＋CheckpointChain（`checkpoint.rs`）＋campaign 状态机 | 强确认 · 零动作 |
| Jev 每 token 自证（≤2%） | `cost_attribution.rs`（用量/价格归因） | 确认 · 零动作 |
| 推测式单请求＋类型边界＋DONE 独立验证 | NTS-C02 typed 错误＋sandbox 命令守卫＋PoC 定罪 | 强确认 · 零动作 |
| 与模型对错无关的护栏 | shield `policy.rs`（allowlist＋后果动词审批） | 强确认 · 零动作 |
| handoff：Jev 摘要召回＜纯 transcript | session 日志＋文档级 `[ref#N]`（代码化需宿主，已决不硬接） | 强确认 · 零动作（对方实测支撑我方“文档层已有”判定） |
| 失败分诊 Noul 配方＋容差带断言 | testing 变异三分诊＋校准容差 | 确认 · 零动作 |
| llms.txt＋inspect＋skill 三件套 | skills 包装惯例 | 确认 · 方法论（我方 skill 文档已具形态，不跟进） |
| 构建数据自定义规则＋anti-degradation | 自证门＋棘轮（layer-deps 棘轮） | 强确认 · 零动作 |

## §2 接线

- t01 落地（本窗）：`skill_registry.rs` D1 弃权门 `route_d1_admit`（40/60/20，
  外部三源 grounding 见函数文档）＋单测 8 断言；弃权只跳过本层绑定，下层继续。
- 其余 13 确认零动作。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
