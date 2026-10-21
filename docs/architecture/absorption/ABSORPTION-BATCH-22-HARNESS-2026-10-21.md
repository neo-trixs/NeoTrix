# 吸收批次 22（2026-10-21）：Harness/工具/检索族 37 源批量熔炼 + 缺陷补齐

- **方法**：`plugins/skills/external-absorption/SKILL.md` 批量 URL 吸收方法论（extract → dedup → categorize → 能力映射 → 落账）
- **取证纪律**：许可一律 raw 全文实读；「未取到」≠「无许可」；子代理的每一处「我方缺 X」断言，主 agent **开码核实**后才进本账
- **本批同 session 落地**：① agent `code_context` 工具（接通零消费者的 `SymbolIndex::context_bundle`）② 两处**记录不实**修复（`nt_cas.rs` 哈希算法、`nt-locate/SKILL.md` 的 AST 层与路径）
- **底稿**（**已提升为可追踪路径**）：`docs/architecture/absorption/absorption-sources/batch22-2026-10-21/subagent-{A,B,C,D}.md`（四组各 9–10 源，机制 + 文件指针 + CODE-ENFORCED/PROSE-ONLY 分级，共 1388 行）+ 同目录 `urls.txt`（37 条原始输入）

---

## 0. 输入与去重

| 项 | 值 |
|---|---|
| 用户给出 | 38 行 ⇒ **37 唯一**（`JoasASantos/REA-Prompts` 重复 1 次） |
| 其中 GitHub 仓 | 36；非仓库文章 | 2（FB《Thin Orchestrator》、另一条重复项） |
| 去重后主表 | 36 仓 + 1 篇文章（FB） |
| 抓取方式 | 零克隆：`raw.githubusercontent.com` + 仓库 HTML/API；**未 `git clone`** |

## 1. 查重（命中已有 ≠ 可跳过；先判「映射对不对」）

| 类别 | 数量 | 仓 |
|---|---|---|
| **已深吸收（有吸收账/代码）** | 9 | `mksglu/context-mode`(BATCH-20)、`Aider-AI/aider`、`browser-use/browser-use`、`OpenHands/OpenHands`(MEGA-DELTA)、`thesysdev/openui`(OPEN-INTELLIGENT-UI)、`Ephemeral-AI-Lab/layerfs`(BATCH-19)、`Graphify-Labs/graphify`(`nt_memory_graphify.rs`)、`yc-software/qm`(`nt_absorb_mapper.rs`)、`JoasASantos/REA-Prompts`(BATCH-21) |
| **已在 census（未深吸收）** | 4 | `huggingface/smolagents`、`MaryCache/imozuru`、`CopilotKit/OpenDots`、`jiwoochris/artex-global`（另有 `rlaope/oh-my-hermes` 已在册） |
| **本批首次** | 21 | ai-jailbreaks、artex-ymh、continue、sourcegraph-snapshot、serena、gitingest、repomix、codeql、semgrep、tree-sitter、opengrok、mini-coding-agent、mini-swe-agent、12-factor-agents、awesome-harness-engineering、pandacode、impeccable、openinterpreter、ascii-magic-art、OpenBot、openmuse、Trail-Code、qm(已深) 等 |
| **BLOCKED（源不可达）** | 2 | `AndreSzymanski15/ai-jailbreaks`（owner+repo 404）、`enwjx/artex-ymh`（owner 存在但无此 repo/分支） |

## 2. 许可核实表（raw 实测，B10.4）

| 源 | raw 结论 | 处置 |
|---|---|---|
| `AndreSzymanski15/ai-jailbreaks` | LICENSE-UNVERIFIED（且仓 404） | ⛔ 不可用 |
| `enwjx/artex-ymh` | LICENSE-UNVERIFIED（仓不可达） | ⛔ 不可用 |
| `mksglu/context-mode` | **Elastic License 2.0**（非 OSI） | 只取方法论 |
| `JoasASantos/REA-Prompts` | LICENSE-UNVERIFIED | 只取设计 |
| `continuedev/continue` | Apache-2.0（上游停更，只读） | 可取机制 |
| `Aider-AI/aider` | Apache-2.0（`LICENSE.txt`） | 可取机制 |
| `sourcegraph/sourcegraph-public-snapshot` | 根 = **Sourcegraph Enterprise License（专有，禁再分发）** | ⛔ 不拷码 |
| `oraios/serena` | SolidLSP=MIT；应用本体=**GPL-3.0-or-later** | 仅 MIT 部分可取 |
| `coderamp-labs/gitingest` | MIT | 可取机制 |
| `yamadashy/repomix` | MIT | 可取机制 |
| `github/codeql` | MIT | 可取机制 |
| `semgrep/semgrep` | **LGPL-2.1**（含链接例外） | 边界记录，禁抄码 |
| `tree-sitter/tree-sitter` | MIT | 可取机制 |
| `oracle/opengrok` | **CDDL-1.0** + 6 份逐语言例外许可 | 只取设计 |
| `rasbt/mini-coding-agent` | Apache-2.0 | 可取机制 |
| `SWE-agent/mini-swe-agent` | MIT（`LICENSE.md`） | 可取机制 |
| `humanlayer/12-factor-agents` | Apache-2.0（附录占位未填） | 只取设计 |
| `huggingface/smolagents` | Apache-2.0（文件头 "All rights reserved" 属 HF 模板，非专有） | 可取机制 |
| `ai-boost/awesome-harness-engineering` | **CC0-1.0** | 可引用/抄用 |
| `aicodeking/pandacode` | 自定义「MIT + 强制署名」⇒ **非 OSI（NOASSERTION）** | 只取设计 |
| `pbakaus/impeccable` | Apache-2.0 | 可取机制 |
| `MaryCache/imozuru` | MIT | 可取机制 |
| `openinterpreter/openinterpreter` | Apache-2.0 | 可取机制 |
| `browser-use/browser-use` | MIT | 可取机制 |
| `OpenHands/OpenHands` | MIT | 可取机制 |
| `kailashsr38/ascii-magic-art` | MIT | 只取设计（ASCII 艺术，无关能力面） |
| `CopilotKit/OpenBot` | MIT | 可取机制 |
| `CopilotKit/OpenDots` | MIT | 可取机制 |
| `CopilotKit/openmuse` | MIT | 可取机制 |
| `Graphify-Labs/graphify` | Apache-2.0 | 已吸收 |
| `thesysdev/openui` | MIT | 已吸收 |
| `trailhq/Trail-Code` | MIT | 可取机制 |
| `jiwoochris/artex-global` | **AGPL-3.0**（非宽松） | 只取机制 |
| `rlaope/oh-my-hermes` | MIT | 可取机制 |
| `yc-software/qm` | MIT | 已吸收 |
| `Ephemeral-AI-Lab/layerfs` | MIT | 已吸收 |
| Meta《Thin Orchestrator》 | 文章（可引论点，须署名） | 只引架构论点 |

> 量化声明一律标 **PROSE-ONLY**（例：impeccable README 的「61 条检测规则」实读 registry
> 得 64 行 / 63 个唯一 id ⇒ 数字不一致，不可当能力证据）。

## 3. 四字段矩阵（摘录；全量见底稿四件）

| Source | Pattern（机制） | NeoTrix 映射节点 | 判定 + consumer |
|---|---|---|---|
| `coderamp-labs/gitingest` + `yamadashy/repomix` + `oraios/serena` + `oracle/opengrok` | **检索/仓库 → 单一上下文工件**（符号级 `file:line [kind] signature`） | `l2_perception::nt_core_code_search::SymbolIndex::context_bundle` | **✅ 本批接线**：`nt_io_neocodex/agent` 新增 `code_context` 工具（此前该函数**零生产消费者**） |
| `github/codeql` | 状态机污点追踪（数据流污点） | `l3_embodiment/nt_shield`（现只有正则扫描器，无污点流） | **新增（大件，路线图）** |
| `semgrep/semgrep` | 结构化匹配（泛型/结构模式）+ 规则包 | `nt_shield/scanners` | **新增（泛型 IL）**；LGPL ⇒ 禁抄码，只取设计 |
| `tree-sitter/tree-sitter` | 增量解析 + 最内层作用域定位 | `plugins/skills/nt-locate`（`nt_locate.py` 现为**三层** grep/索引，无 AST） | **新增**：AST 定位层（本批已把文档里的假声明订正为待做项） |
| `SWE-agent/mini-swe-agent` | 全局限流器 + 哨兵双条件 + 杀进程组 | `l1_action/nt_io/nt_io_provider/gateway/resilience` | **强化**（现为 provider 维度限流，缺「跨 provider 全局预算」） |
| `rasbt/mini-coding-agent` | 只读子代理 + 双预算 | `l5_cognition/nt_core/multi_agent` | **强化**（`role.rs`/`crew.rs` 零消费者 ⇒ 先接线再谈） |
| `huggingface/smolagents` | 工具 AST 校验 + 四预算 + dunder 封锁 | `l1_action/nt_act/tool_contract` | **强化**（`ToolContract` 已有 input/permission 槽位，缺 dunder 封锁） |
| `humanlayer/12-factor-agents` | 12 因子（上下文即窗口等） | 架构论点 | **design-only** |
| `pbakaus/impeccable` | 规则包（registry）+ 文本规则 + 组件复核 | `plugins/skills/design/design-audit` | **强化**：规则包机制可复用到设计审计技能（当前仅 5/71 技能有 tests/，见 §4） |
| `CopilotKit/OpenBot` | 动作屏障 + 密钥掩码 + 出口治理 | `l3_embodiment/nt_shield/shield_core` | **强化**（`tool_inspection_stack` 三态已在位） |
| `rlaope/oh-my-hermes` | 打分信号命名 + 准入三态 + `unknown` 价态 | `gateway/routing/semantic_routing` + `admission_control/gate.rs` | **强化 + 缺口**：`unknown` 价态缺失（见 §4-D6） |
| `yc-software/qm` | 权限单调 + 命令 denylist + **scope 化隔离** | `shield_core/guard.rs` + `context_boundary.rs` | **强化 + 缺口**：scope 化隔离是最大缺口（见 §4-D5） |
| `trailhq/Trail-Code` | blast radius + learning 文件 + 陈旧检测 | `nt_core_code_search::analyze_impact` + KB | **强化**（`analyze_impact` 强匹配；KB 无反索引） |
| `Ephemeral-AI-Lab/layerfs` | 内容寻址 + blob 存储 | `l0_substrate/nt_cas.rs` | **强化 + 记录不实修复**（见 §4-D1） |
| `jiwoochris/artex-global` | 图变更零轮询唤醒 + 单 intent worker | `l6_meta/nt_core_scheduler/event_driven_claim.rs` + `task_state_dag.rs` | **强化**（AGPL ⇒ 只取机制） |
| `CopilotKit/OpenDots` / `openmuse` | HITL 审批卡 / 租约重试 / 证据先行 | `nt_shield_approval`、`event_driven_claim.rs`、`shield_core/receipt.rs` | **强化**（本仓对应面更硬：回执带签名） |
| Meta《Thin Orchestrator》 | 确定性编排 + 工作流模板 + 运行时知识加载 | `nt_act_workflow.rs` / `skill_loader.rs` | **强化 + 2 实缺口**（见 §4-D2/D3） |

## 4. 缺陷补齐表（**我方**缺陷，主 agent 开码核实）

| # | 缺陷 | 证据（开码核实） | 处置 |
|---|---|---|---|
| **D1** | `nt_cas.rs` 文档称 **SHA-256**，实现是 **FNV-1a** | `nt_cas.rs:4`「由其内容的 SHA-256 唯一标识」、`:12`「SHA-256 的 hex 前 16 字符」 vs `:81`「用 FNV-1a 代替 SHA-256」 | **✅ 本批已修**：改真 SHA-256（`sha2` 本仓既有依赖，不新增），并加回归 `content_hash_is_real_sha256_prefix` 钉住 `2cf24dba5fb0a30e`；CAS 为内存态、唯一外部消费者 `nt_layer_stack.rs:44` 不依赖具体摘要 ⇒ 无兼容问题 |
| **D2** | `nt-locate/SKILL.md` 声称**四层定位**含 AST 层、且有 `--no-ast` 开关；**脚本里都没有** | `nt_locate.py`（306 行）`rg -ni ast` **零命中**；`--help` 无 `--no-ast`；实为三层（L1 basename / L2 token 覆盖度 / L3 原串兜底）+ 索引模式（`--index/--audit`） | **✅ 本批已修**：文档改为三层真实口径 + 补索引模式说明，删掉不存在的 L4 与 `--no-ast`；AST 定位转 TODO `nt-locate-ast-layer` |
| **D3** | 同上文档里的**路径错**：`scripts/ops/nt_locate.py` | 真实路径 `plugins/scripts/ops/nt_locate.py`（AGENTS.md 口径正确） | **✅ 本批已修** |
| **D4** | **技能契约执行率 7%**：`SKILL-SPEC.md:84` 明文「❌ No tests/ directory」，实测 **71 个技能只有 5 个有 tests/**、4 个有 `references/`、3 个有 `scripts/` | 本窗实测（递归 71 个 SKILL.md） | **待做**：门 + 补齐（TODO `skill-contract-compliance-gate`） |
| **D5** | **多 agent 子系统几乎零接线**：`multi_agent/{aggregation,crew,delegation,graph_orch,role}` 跨文件消费者 **0** | 本窗 rg 实测（只有 `coordinator` 有 2 处同文件命中） | **待做**：先接线再谈能力（TODO `multi-agent-zero-consumer-cleanup`） |
| **D6** | 路由**缺 `unknown` 价态** | `gateway/routing/semantic_routing` + `admission_control/gate.rs` | **待做**（TODO `hermes-unknown-price-state`） |
| **D7** | **scope 化隔离**缺口（qm 族） | `shield_core/guard.rs:255` 有命令 denylist，但无按作用域的隔离面 | **待做**（TODO `qm-scope-isolation`） |
| **D8** | 编排器**厚**：每步由 LLM 决策，无确定性阶段模板 | `nt_agent_exec.rs:431 react_loop`（while + LLM 决定下一步）；`nt_act_workflow.rs:94 TaskEdge/:126 TaskState` 有状态但**无阶段模板** | **待做**（TODO `thin-orchestrator-phase-template`） |
| **D9** | `SymbolIndex::context_bundle` **零生产消费者** | 本窗 rg：唯一调用在 `nt_core_code_search.rs:694`（`#[cfg(test)]` 之后） | **✅ 本批已接线**：agent `code_context` 工具（见 §5） |
| **D10** | 2 个源不可达 | `ai-jailbreaks`、`artex-ymh` | **待复检**（TODO `b22-blocked-sources-recheck`） |

## 5. 本批同 session 落地（R-P79 闭环）

### 5.1 agent `code_context` 工具（接通零读点）

- **动机**：gitingest / repomix / serena / opengrok 四个独立项目的共同机制就是
  「把一堆检索/仓库结果**压成单一上下文工件**」；我方 `SymbolIndex::context_bundle`
  早就会做这件事，但**只有单测调用** ⇒ 零读点。
- **落点**：
  - `l2_perception/nt_core_code_search.rs`：新增 `SymbolIndex::build_capped(root, max_files)`
    （给全仓索引一个**文件数上界**，大仓不至于把交互拖垮）+ 回归测试。
  - `l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs`：
    工具表新增 `code_context`（`query|max_entries`），索引走 **TTL 60s 缓存**
    （过期重建 ⇒ 源码变更能生效），跨层引用走**本层 facade**
    （`nt_action_facade::nt_core_code_search`，AGENTS §4.2）。
  - 测试 3 条：出现在可见工具表 / 命中返回工件 / 无命中返回空工件。
- **诚实边界**：工件是**符号级**（`file:line [kind] signature`），不含文件正文；
  源码正文仍需 `read` 工具；索引**有上界**（3000 文件）⇒ 超大仓可能漏命中（工件为空）。

### 5.2 两处记录不实修复

见 §4 的 D1 / D2 / D3（哈希算法、AST 层假声明、脚本路径）。

## 6. design-only 清单（无消费者 ⇒ 强接只会造新的零读点）

| 机制 | 源 | 触发条件 |
|---|---|---|
| 12 因子 agent 架构 | `12-factor-agents` | 出现「上下文即窗口」类需求时 |
| 浏览器/权限沙箱的产品面（takeover UI、容器内断网） | `openmuse` / `OpenDots` | 桌面端要人接管会话时 |
| ASCII 艺术渲染 | `ascii-magic-art` | 与本仓能力面无关，不吸收 |
| 状态机污点追踪 | `codeql` | 要做数据流级安全审计时（大件） |
| 泛型 IL 结构化匹配 | `semgrep` | 要写类型感知规则时（LGPL 边界，只取设计） |
| 分析器注册表 / 跨引用 / 历史层 | `opengrok` | 要做多语言代码索引时（CDDL 边界） |
| 知识图谱抽取（EXTRACTED/INFERRED 二分） | `graphify` | `nt_core_arch_fitness.rs:573` 现只记 EXTRACTED，须补 INFERRED 档 |

## 7. 复跑入口

```sh
# 1) 本批新增的 code_context 工具测试
cd neotrix-core && cargo test -p neotrix --lib code_context -- --test-threads=1
# 2) CAS 真 SHA-256 回归
cd neotrix-core && cargo test -p neotrix --lib nt_cas -- --test-threads=1
# 3) 索引上界回归
cd neotrix-core && cargo test -p neotrix --lib build_capped -- --test-threads=1
# 4) 技能契约执行率（本窗实测口径）
python3 - <<'PY'
import pathlib
root=pathlib.Path('plugins/skills')
sk=[p.parent for p in root.rglob('SKILL.md') if p.parent.name!='_archive']
def nonempty(d): return d.is_dir() and any(x.is_file() for x in d.rglob('*'))
print('skills',len(sk),'tests',sum(nonempty(p/'tests') for p in sk),
      'references',sum(nonempty(p/'references') for p in sk))
PY
```

## 8. 未做 / 触发条件

1. **全量 lib / feature 门**：本批只跑定向测试；全量与 `check-feature-gates.sh --quick` 待后续窗口补跑。
2. **KB 落账（已做）**：`absorb-node --apply-capability` **28 inserted / 6 duplicated / 5 mapped**
   （6 个重复是早已在库的源，URL 去重生效）；BLOCKED 的 2 源**未建节点**（源不可达，
   建节点等于给不存在的仓记条目）。
3. **census 补登记（已做）**：`repos.csv` 新增 **23 仓**（`source=user-batch-2026-10-21`，
   `boards=batch22-harness-stack`）；另 11 仓早已在册（9 深吸收 + 2 census）**不重复登记**。
4. **AST 层 / 污点追踪 / scope 隔离 / 技能契约门**：见 §4 的 TODO 条目。
