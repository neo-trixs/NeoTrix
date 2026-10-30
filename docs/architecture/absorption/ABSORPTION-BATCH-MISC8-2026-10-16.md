# ABSORPTION-BATCH-MISC8-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。8 源 repo 页（endo 源码级另需再深读，
> 本批记信号）。
> 许可：endo MIT / keel MIT / REA-companion MIT / awwwards MIT / aster MIT /
> strata MIT / figcraft MIT-or-Apache-2.0 / gpt-guide MIT。以下皆为己方表述。

## §0 信号

| 源 | 关键信号 |
|---|---|
| endo 24★ | HOH 高阶编排（best-of-n/debate/hypothesis-race 工作流）；thread 内中途换 provider 携全历史；Dig In 侧线程；会话持久＋跨 agent 续接 |
| keel 26★ MIT | 每 change 一 repo＋lease；声明 premise→语义冲突→**起草 guard 测试守 trunk**；验证合并队列（无 cred 沙盒）；决策记忆＋`why`；TypeSpec 单源出 REST＋MCP＋OpenAPI；clean-room git；hexagon ports |
| REA-companion 43★ MIT | 证据→spec→架构→计划→验证链；复得指令当不可信证据；差分 fuzz＋变异测试按需选用；no-charge 规则附诚实局限（指令≠强制）；行为 eval kit（oracle＋human rubric）；checkpoint/resume 评测 |
| awwwards 364★ MIT | 概念三领地＋genericness test；DESIGN.md；QA 环（构建＋爬审＋真机截图＋fresh-critic＋rubric 8/10）；无伪造内容；standalone 脚本可单用；skill 安装安全声明 |
| aster 9★ MIT | 原生 mac 终端工作区（Ghostty 引擎）；recipe/会话恢复。早期微型源，记信号 |
| strata 25.6k★ MIT | 消费级跑 125B MoE（专家分片＋推测解码＋compat 端口）；RAM-fit 选型表（32G→Coder…）；bench 全表诚实；单请求默认＋并行可选；thinking 四档 |
| figcraft 1.5k★ | clean-room 重实现；**命令注册表**（UI/CLI/MCP 同引擎）；不可变文档模型（廉价 undo）；**shipped 代码零 unwrap/expect/panic（clippy 强制）**；**分层构建期检查**；沙盒 WASM 插件走同命令；alpha 诚实度（49%＋parity 清单） |
| gpt-guide 3.7k★ MIT | ELI5＋逐行注释教学法；类比→实例→代码→图四步；provenance 表 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| thread 内换 provider 携历史＋Dig In | `NtFreePoolAsk`（`nt_free_pool.rs`＋`ntcode.rs:425,474` 双生产调用） | 确认 · 零动作 |
| 每 change 一 repo＋lease | worktree 隔离（`nt_worktree_gate.sh`） | 确认 · 零动作 |
| 冲突→起草 guard 测试＋验证队列（无 cred 沙盒） | 变异分诊＋sandbox 命令守卫＋lock 0 | 确认 · 零动作 |
| 决策记忆＋`why` | provenance＋门记录时间戳 | 确认 · 零动作 |
| TypeSpec 单源三出 | codemap/真相面单源＋`nt_locate` | 确认 · 方法论 |
| 证据链＋复得指令不可信＋oracle/human rubric | R-GRAN＋review 证据优先＋E09 | 强确认 · 零动作 |
| no-charge 规则附局限（指令≠强制） | “纸面门”教训（signoff-tiers） | 强确认 · 零动作 |
| 概念三领地＋genericness test＋fresh-critic＋rubric | NTS-F09 盲测＋officer 维度 | 确认 · 方法论 |
| RAM-fit 选型表 | `default_max_model_gb_for_ram`（本窗 `e8970fc2f`） | 强确认 · 零动作（其表与我公式同源：按内存给上限） |
| compat 端口＋bench 全表＋单请求默认 | `llamacpp/ollama_base_url`＋E1–E3 bench＋`parallel==1` 锁 | 强确认 · 零动作 |
| 命令注册表（四端同引擎） | facade＋ skill 统一调用 | 确认 · 方法论 |
| 不可变模型＋零 unwrap（clippy 强制）＋构建期分层检查 | `#![forbid(unsafe_code)]`＋禁 unwrap＋`check-layer-deps.sh` 棘轮 | 强确认 · 零动作 |
| alpha 诚实度＋parity 清单 | 台账 R-P199＋BLOCKED 诚实记 | 强确认 · 零动作 |
| ELI5 四步教学 | ed-tutor skill | 确认 · 零动作（tutor 面已有） |

## §2 接线

无（14 确认；endo/aster 早期源记信号，待其成熟复访不立项）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
