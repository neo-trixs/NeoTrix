# 吸收批次 2026-10-18：harness2 / layerfs(dsh) / numa 三源 URL-only 熔炼

- **方法**：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（零克隆：raw.githubusercontent.com + 匿名 API 元数据/目录）
- **许可核实**：3 源走 `raw.githubusercontent.com` LICENSE 首 200B 实测（B10 主路径），见 §2 —— Apache-2.0 / MIT / MIT
- **纪律**：所有上游**量化声明**标 PROSE-ONLY（未独立验证），本批只取机制/方法论，不引用数字
- **KB 落账**：`neotrix-experience absorb-node`（3 节点 + absorbed_capability 四元组，FTS 双写）

---

## 1. 四字段矩阵

| # | Source | Pattern（机制） | NeoTrix 映射节点 | 判定+消费者 |
|---|---|---|---|---|
| 1 | [google-research/harness2](https://github.com/google-research/harness2)（2411★，Apache-2.0，Python） | 递归代理 harness 化：① Propose–Probe–Compose 对照式精炼（无 ground-truth 反馈的多候选行为对照合成）② improvement harness 持久化（采纳件+证据教训）③ 8 组件可编辑面（system prompt/guardrails/memory/skills/tool guidance/subagents/scripts/plugins） | `l6_meta/memory/evolution_harness.rs:28`（EvolutionHarness）· `nt_core_self/evolution_loop/nt_verifier.rs:94`（EvolutionVerifier 可解释分解）· `memory/transcendent_loop.rs:7,43`（自我观测→EvolutionSuggestion）· `wiki_skill.rs:90`（CoEvolutionRecord）；消费者 `crates/nt-core-capability-tree/src/cli.rs:916–918`（experience_target_plans 消费 distill 写入的 experience_targets） | **强化**（3 机制全命中既有节点，零新建；方法论注入进化面） |
| 2 | [Ephemeral-AI-Lab/layerfs](https://github.com/Ephemeral-AI-Lab/layerfs)（542★，MIT，Rust） | CAS 内容寻址不可变提交史（对象=SHA-256） | `l0_substrate/nt_cas.rs:4,19`（「每个对象由其内容的 SHA-256 唯一标识（content-addressed）」+ ContentHash） | **强化** |
| 3 | 同上 | 工作区 fork/branch/rewind/promote（每工具调用=一个 commit；零拷贝分支） | `l4_emotion/nt_memory/nt_memory_kb/nt_memory_snapshot.rs` · `l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/checkpoint.rs`（不可变单元+时间戳+checksum 帧）· `plugins/scripts/ops/nt_worktree_gate.sh`（进程级隔离，本日实测） | **强化**（差异入账：其=文件系统级 COW；我方=worktree+KB 快照） |
| 4 | 同上 | CDC 分块 / COW 存储引擎（README 称 16 次确定性编辑增量 0.2250MiB；32MiB 前置 10B 增 0.0256MiB——PROSE-ONLY） | 无工作区级消费者（我方持久面=KB/经验，非工作区） | **路线图**（重评条件：引入工作区快照需求） |
| 5 | 同上（[dsh 子树](https://github.com/Ephemeral-AI-Lab/layerfs/tree/main/dsh)） | 插件束零侵入宿主（「changes no dsh code」）+ per-agent trace/session records + UI 观测面（LayerFS tab 画每 agent 动作） | 插件文化（`plugins/skills/`、`.neotrix/task-index.json`）+ 观测面（nt_tui_app/desktop-ui）+ 可逆蒸馏 `[ref#N]` 协议 | **强化**（集成模式对照：零侵入插件束） |
| 6 | [razvandimescu/numa](https://github.com/razvandimescu/numa)（1689★，MIT，Rust） | 便携 resolver（forward/recursive/auto 三模式；DoH/DoT 监听；单二进制） | `l2_perception/nt_world/osint/dns.rs`（317 行：std::net A/AAAA 解析 + ToSocketAddrs）· `osint/automation/dns_module.rs`（「DNS record lookup via std::net + DoH fallback」· R-P48 零外部二进制；Cloudflare/Google DoH） | **强化（对照）**（DoH 回退形态既有；对照其三模式设计） |
| 7 | 同上 | DNSSEC 链验证（自底重放）/ODoH（RFC 9230）/DoT 监听（RFC 7858） | 缺口：我方无签名验证链路（osint 为查询面非解析器） | **路线图**（重评条件：osint 出现真实性/反投毒需求） |
| 8 | 同上 | 域名清单匹配引擎（Hagezi Pro 表，README 称日刷新——PROSE-ONLY） | `l1_action/nt_io/nt_io_browser_engine/engine/nt_politeness.rs:1,20`（限速+robots 缓存+429 冷却+SSRF 常闭/allowlist 默认拒绝，single choke point） | **强化（对照）**（静态策略 vs 订阅清单的差异入账；无订阅需求不接线） |
| 9 | 同上 | 本地服务命名+自动证书（`frontend.numa` → 本地 CA + WebSocket HMR passthrough） | `nt_io_web`（单进程固定端口） | **路线图**（重评条件：多本地服务出现） |
| 10 | 同上 | 手写 wire parser（零 DNS 库依赖） | 我方解析自研纪律（对照） | **强化（方法论）** |

**汇总：10 行对账（强化 7 / 路线图 3 / 新增 0 / 拒 0）**。强化=注入既有节点（absorb-node 落账，零新建平行模块）；3 条路线图均带重评条件；无强接（2026-10-09 教训：零消费者强接=制造新零读点）。

> **初判自证伪实录（本批方法价值）**：numa 的 DNS 本体初拟「❌ 拒（无对应物）」，`find neotrix-core/src crates -iname '*dns*'` 实证 `l2_perception/nt_world/osint/dns.rs`（317 行、DoH 回退既有）⇒ 改判「强化（对照）」。**「不存在」类负判据禁凭知识直觉，须同族命名 find + 无截断 rg 计数双证。**

---

## 2. 许可核实表（raw 实测，B10.4）

| # | 源 | raw 结果 | 处置 |
|---|---|---|---|
| 1 | harness2 | Apache-2.0 标准全文（Google Research） | 取方法论+机制 |
| 2 | layerfs | MIT（Ephemeral AI Lab） | 取机制 |
| 3 | numa | MIT（Razvan Dimescu） | 取机制 |

**零 UNVERIFIED**：3/3 有明确许可结论（API spdx 元数据与 raw LICENSE 双证一致）。

---

## 3. KB 落账（absorb-node）

3 节点（`node_type=external_repo`；apply 实测：2 新插 + 1 URL 去重命中既有 layerfs 节点；`--apply-capability` 3/3 四元组已写；FTS 双写）：

| 节点 | branch | capability | evidence |
|---|---|---|---|
| harness2 | NT-META | `evolution_harness::contrastive_refinement` | `neotrix-core/src/l6_meta/memory/evolution_harness.rs:28` + `crates/nt-core-capability-tree/src/cli.rs:916–918` |
| layerfs | NT-MEMORY | `nt_cas::content_address_store` | `neotrix-core/src/l0_substrate/nt_cas.rs:4,19` + `nt_memory_snapshot.rs` |
| numa | NT-WORLD | `osint::dns_doh_lookup` | `neotrix-core/src/l2_perception/nt_world/osint/dns.rs` + `osint/automation/dns_module.rs` |

## 4. 本批启发式回写

`plugins/skills/external-absorption/SKILL.md` +2 行：
1. 多仓单批熔炼取源四件套（raw README + raw LICENSE + API meta + API contents，零克隆）
2. 大词撞面 ⇒ 开码读既有模块再定「强化」；「不存在」类负判据 ⇒ 同族命名 find + 无截断 rg 双证

## 5. 未接线项与重评条件（汇总）

| 项 | 来源 | 重评条件 |
|---|---|---|
| CDC/COW 工作区存储引擎 | layerfs | 引入工作区级快照需求 |
| DNSSEC 链验证 / ODoH / DoT | numa | osint 出现真实性/反投毒需求 |
| 本地服务命名+自动证书 | numa | io_web 出现多本地服务 |


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：crates/nt-core-capability-tree/src/cli.rs:1
- 落点：plugins/scripts/ops/nt_worktree_gate.sh:1
- 落点：.neotrix/task-index.json:1
- 落点：neotrix-core/src/l6_meta/memory/evolution_harness.rs:1
- 落点：neotrix-core/src/l0_substrate/nt_cas.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
