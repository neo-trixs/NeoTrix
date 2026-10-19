# octomind 深熔炼 — 2026-10-19

> **输入**：`https://github.com/muvon/octomind`（用户提交）。**方法**：URL-only 熔炼（NTS-B10）——
> 零克隆、raw 取证（许可主路径 `raw.githubusercontent.com`）、化为已有优先。
> **证据快照**：`README.md`（27KB）· `doc/usage/18-guardrails.md` · `doc/integration/04-tap-system.md` ·
> `LICENSE` · GitHub API 元数据（2026-10-19 抓取）。
> **本仓 file:line 全部于 2026-10-19 本会话逐条实核**。
> 同日已落：`ABSORPTION-XERJ-2026-10-19.md`（ES 兼容检索单二进制）。

---

## §1 源身份与许可

| 项 | 值（2026-10-19 抓取） |
|---|---|
| 仓 | `muvon/octomind`（API `full_name` = `Muvon/octomind`） |
| 语言 / 许可 | Rust / **Apache-2.0**（raw `LICENSE` 全文直读 + API `license.spdx_id` 双证；Copyright 2025 Muvon Un Limited） |
| 星 / 创建 / 最近推送 | **170** / 2025-06-01 / 2026-10-19T11:49:20Z |
| 默认分支 | `master`（⚠️ 猜 `main` 会 404——与同日 `dsh-purge` 同一坑） |
| 认知定位 | **CLI-first AI coding agent runtime**：单二进制、任意模型、MCP-native；同一 session engine 五种形态（交互 CLI / stdin 管道 / daemon / WebSocket / ACP 子代理） |
| 登记 | `repos.csv` / `LICENSES.md` 本轮新增（见 §5） |

> ⚠️ **星数校正**：170★ 不是趋势榜头部量级。本档按「机制密度」而非「星数」判定；星数只作源活跃度参考，
> 不据此抬高判定。

---

## §2 机制清单（PROSE-ONLY≠CODE：证据级逐条标注）

### A. Guardrails：策略即代码（四层，`.agents/guardrails.toml`）

**四层职责（上游 guardrails 指南 §Overview）**

| 层 | 阶段 | 能力 | 副作用 |
|---|---|---|---|
| `[[pipe]]` | pre-model | 改写/校验用户输入 | 非零退出 = 硬停；stdout 替换用户消息 |
| `[[guard]]` | pre-call | 阻止工具执行 | 合成错误结果回给模型 |
| `[[hook]]` | post-result | 对工具结果跑脚本 | 非零退出 = stdout 推入 session inbox |
| `[[validator]]` | end-of-turn | 对助手最终消息跑脚本 | 非零退出 = `<validation>` 包裹后推入 inbox |

- **只有 `pipe` 与 `guard` 能阻断**；`hook`/`validator` 只能「推一把」（feedback 不撤销工具结果）。
- `guard` 的匹配 DSL：`capability` / `capability(regex)` / `capability(arg_name=regex)`；**先声明先赢**；
  `has` 查 MCP **server** 名（不是 capability 名）；`when` 是带符号的会话调用历史（`+used` / `-unused`，全 AND）。
- **脚本快照防篡改**（上游 guardrails 指南 §File location）：规则装载时把脚本**内容**读进
  `<data>/guardrails/` 私有副本，每次执行跑副本；会话中改工作区脚本不影响本轮规则，
  `$0` 指向副本、原目录经 `OCTOMIND_SCRIPT_DIR` 暴露。**目的：agent 不能靠改写脚本来关掉自己的规则。**
- 解析错误 = 整文件按「无 authored rules」处理，**从不 crash 会话**；规则会话级，不热重载。
- 明确边界：**不是进程/文件系统沙箱**（上游原文）。

**B. Tap：可分享的 agent 包（agents/skills/capabilities/workflows/plugins）**
- `category:variant` 标签；多个 tap 提供同名标签时 **first-listed wins**；内置 `muvon/tap` 永远最后优先级且不可增删。
- manifest 缓存：默认 `cache_ttl_hours = 24`；**stale-but-present 立即返回 + 后台刷新**；缓存按 tag 键，不随 tap 优先级/移除失效。
- `[deps] require` 脚本：每次解析 tag 都跑，必须 **幂等**（已装即 exit 0）；在 MCP 初始化前执行。
- 占位符：`{{INPUT:KEY}}`（一次询问后持久化）、`{{ENV:KEY}}`（含空串；否则询问并写 `./.env`）、`{{CWD}}`。
- capability 元数据：`triggers`（非空，语义自动激活）+ `domains`（与 role domain 精确匹配）；
  provider 覆盖 `[capabilities] name = "local"`。
- `tap` 编排工具：`discover`（title+description 余弦 > 0.2，top 5）/ `run` / `stop` / `resume`；后台执行，结果回下一轮。

**C. 五种运行形态（README §Five Ways to Run It）**
- 交互 CLI / stdin 管道（`--format plain|jsonl`）/ daemon + `send` / WebSocket server / ACP。
- `--schema schema.json` 约束最终响应为 JSON Schema（需模型支持结构化输出）。
- 会话命令：`/help` `/info` `/model` `/role` `/new` `/done` `/exit`。

**D. 上下文与成本**
- 自适应压缩：长任务持续推进，保留任务知识与 live exchange。
- cache-aware accounting + compaction；per-request / per-session 预算帽。
- `--sandbox`：把文件系统写限制在工作目录。

**E. Benchmark 与诚实边界（README §Benchmarks）**
- octobench：25 个从**已合并 PR** 采集的任务，pre-fix 仓库里跑，**held-out tests** 判 pass/fail。
- 自报 24/25、judge Σ 2264/2500、$63.43、3.6h；「published July 30, 2026 results, **not a measurement of this checkout**」。
- **harness matters**：opencode 同模型同端点 19/25、$129.54；octomind 24/25、$63.43。其配置含 staged tap +
  binary override + unfinished-handback pre-gate ⇒ 度量的是「完整 setup」，不是单特性。
- 复现材料：per-case table + artifacts + reproduction guide（BENCHMARK.md）。

**F. Telemetry**
- 只报匿名使用面（命令/工具/模型/时延/token/错误类型）；**不发送代码、prompt、文件路径、工具参数、环境值**。
- 退出顺序：`DO_NOT_TRACK=1` 优先 → `OCTOMIND_TELEMETRY=0` → `telemetry = false`。

**G. 本地工具与学习**
- `.agents/tools/` 中的可执行脚本**自动注册为工具**。
- Supervisor：外部规划与门控；学习记录 file-backed；`/done` 可触发后台学习抽取。

---

## §3 四字段熔炼矩阵（Source pattern | 我方映射节点 (file:line) | 判定 | 消费者/证据）

| # | Source pattern | 我方映射节点（2026-10-19 实核） | 判定 | 证据 / 说明 |
|---|---|---|---|---|
| 1 | 四层 guardrail 分类（pipe/guard/hook/validator） | `l3_embodiment/nt_shield/guard/agent_guardrails/` 的 `PolicyEngine` + `l1_action/nt_hook_exec.rs` 事件 hook | **强化** | `policy_engine.rs:148` `validate_input` / `:191` `validate_output` / `:229` `validate_pipeline`；`nt_hook_exec.rs:45` `HookRun` / `:72` `HookDeny`；事件面 `crates/nt-neocode-rules/src/nt_neocode_hooks.rs:45` |
| 2 | 阻断 vs 提示分离（只有 pipe/guard 能停） | `nt_hook_exec` 的 deny 短断**仅 PreToolUse / UserPromptSubmit**；其余事件只记账/注记 | **强化** | `nt_hook_exec.rs` 模块头「deny 短断（仅 PreToolUse／UserPromptSubmit 具阻断语义）」+ `HookDeny:72` |
| 3 | `[[pipe]]` 输入改写（stdout 替换用户消息） | `UserPromptSubmit` 可拦截，但 `HookHandlerSpec` 只有投递面，无「stdout 替换 user message」字段 | **对照** | `crates/nt-neocode-rules/src/nt_neocode_config.rs:219` `HookHandlerSpec`（event/matcher/if_rule/delivery/timeout/async） |
| 4 | 脚本快照防篡改（load 时复制到私有目录） | `l1_action/nt_hook_exec.rs` `snapshot_hook_scripts`：装载期把显式脚本复制到会话私有目录（0700），fire 只跑副本；显式脚本缺失 ⇒ fail-closed（毒路径，不再触达原路径） | **强化（实现于 `52c426330`，独立审查后合入）** | 测试：源脚本装载后改写 ⇒ fire 仍跑旧内容（`snapshot_fires_copy_after_source_rewrite`）；非脚本 argv（`cargo fmt src/lib.rs` 类）行为逐字节不变；已在 TUI 装载路径接线（ntcode.rs 经 run_tui_session 覆盖）。边界：快照目录无 GC（shortcut 留痕） |
| 5 | tap 注册表 first-wins + 重复 id 拒绝 | `l5_cognition/nt_crystal_core/plugins/nt_plugin.rs:166` `PluginRegistry`：重复 id ⇒ `Err`，**先登记者保留**，后登记不覆盖 | **强化** | 同型「先到先得」语义已存在；配额压力 `QuotaPressure` 同文件 |
| 6 | manifest 缓存 TTL + stale-while-refresh | `skill_loader.rs` 进程级 `INDEX_CACHE`（键=(路径,mtime,len)，2026-10-05 起）⇒ 变更即失效 | **不采纳（no-go）** | 现机制强于 TTL：TTL 把「变更即失效」退化为「到期才失效」；「每 tick 重解析」旧述已证伪（`core.rs` 勘误 `156869959`）；无 stale-while-refresh 消费需求 |
| 7 | 五种运行形态（CLI/pipe/daemon/WS/ACP） | `bin/nt_neocode.rs`（CLI）· `bin/proxy_daemon.rs`（daemon/控制面）· `nt_io_web/server.rs:637`（WebSocket）· `crates/neotrix-neobot/src/nt_acp.rs:91` `AcpAgent` / `:413` `serve_stdio`（ACP） | **强化** | 四面已有生产入口；ACP 文档 `docs/architecture/misc/misc/ACP-MAPPING-2026-10-13.md` 同源 |
| 8 | 5 层上下文压缩 | `l1_action/nt_io/nt_io_neocodex/context.rs:1` 明标「5-layer compaction」；`:101` `compact_if_needed`；L3 `:141` / L5 `:196`；规则层 `crates/nt-neocode-rules/src/nt_neocode_compact.rs:111` `should_compact` / `:127` `plan_compact` | **强化** | 同构已在生产；差异：octomind 可配 `[compression.model]`，我方是确定性规则压缩 |
| 9 | cache-aware token 记账 | `l3_embodiment/nt_shield/nt_shield_traffic/api_proxy.rs:151-155` 原生 `cache_read_input_tokens` / `cache_creation_input_tokens`；`:271` 新鲜输入公式；`l1_action/nt_core_llm/mod.rs:97-119` counted vs estimated 双口径 | **强化** | 与同日 xerj「counted, not estimated」独立同判 |
| 10 | per-request / per-session 预算帽 | `nt_io_provider/gateway/routing/capability_router.rs:33` 支持 per-request cost budget overrides；`nt_io_provider/pool/nt_free_pool.rs:1` FreePool token budget tracker / `:23` budgets | **对照** | 原语在，但未见统一「会话级 spend cap」；不臆测缺口，仅记差异 |
| 11 | JSON Schema 约束输出（`--schema`） | `crates/neotrix-types/src/llm_types.rs:83` `StructuredOutputConfig`；`openai.rs:73-78`（json_object + json_schema）· `anthropic.rs:259-263` · `gemini.rs:79` | **强化** | 三 provider 均已接线；octomind 的 CLI flag 是表面差异 |
| 12 | `--sandbox` 文件系统写限制 | `nt_shield_sandbox/docker.rs:66-68` 只读根文件系统 + 唯一可写面 size-capped；`:117-120` 绑定挂载必须只读；`:172` `validate_mount_spec`；`:457` 拒绝 rw/bare mount 测试 | **强化** | 我方 Docker 沙箱在挂载面更硬（强制 `:ro`）；octomind 是工作目录写限制 |
| 13 | telemetry opt-out（DO_NOT_TRACK 优先） | 无默认外发遥测；`l0_substrate/nt_core_telemetry.rs:303` 仅在显式 `OTEL_EXPORTER_OTLP_ENDPOINT` 时启用；`:320-321` 非 http(s) 直接拒绝（fail-closed） | **对照** | 我方本地优先，不需 DO_NOT_TRACK；若未来加外发，再补该开关 |
| 14 | `.agents/tools/` 可执行脚本自动注册 | `l5_cognition/nt_core_gate/nt_tool_registry.rs:37` `ToolRegistry`，注释明写「**构建期事实, 非运行期猜测**」 | **不采纳** | 运行期脚本自动注册与「同一注册表同时发 tool spec 与 gate config」冲突；不是能力缺口，是安全取舍 |
| 15 | octobench 任务级 benchmark（真实 PR + held-out tests + per-case artifacts） | `neotrix-core/benches/` 7 个 criterion micro bench（`Cargo.toml:259`）+ `bin/nt_pack_bench.rs:1` 手写吞吐基准 | **路线图** | 我方是组件级基准，缺「任务级 + 隐藏测试 + 可复现 artifacts」；方法论可借鉴，未排期。2026-10-19 复核：`performance.yml` 引 6 个已不存在 bench 名（core_bench/vector_ops/seal_loop/real_tasks/capability_c3/memory_c3，触发即恒红）· critcmp 未装 · 无性能回归门 · gaia_mini 无 runner ⇒ 已收 TODO `performance-bench-name-drift` |
| 16 | specialist / roles 打包（`category:variant` + tap） | `l1_action/nt_infra/nt_agent_card.rs:100` `AgentRole`（level/org_unit/reports_to/role_chain）+ `ExecutionPolicy`；技能面 `skill_loader.rs:605` | **对照** | 组织岗位模型 vs 领域专家包，两种组织法；不互斥，但不建议为对齐而改现有 AgentCard |

**判定统计（2026-10-19 夜复核后）：强化 ×9 · 对照 ×4 · 路线图 ×1 · 不采纳 ×2（共 16 条）。**
> 状态变更（夜复核）：#4 路线图→强化（`52c426330` 装载期脚本快照，审查后合入）· #6 路线图→不采纳（进程级 `INDEX_CACHE` 变更即失效，强于 TTL；`core.rs` 勘误 `156869959`）· #15 维持路线图（另收 TODO `performance-bench-name-drift`：performance.yml 6 个 bench 名不存在，实证见票）。
**零取码、零接线改动**（本轮）；无 `Cargo.toml`/源码变更。

---

## §4 边界声明（记录真伪）

1. **证据级**：§2 全部 = README / 上游文档级（**PROSE-ONLY**）。未克隆、未构建、未运行其测试；
   1366/1369 类一致性、24/25、$63.43、3.6h、170★ 等均为**抓取时点自报/API 快照**，未复现。
2. **未读实现**：guardrails 指南末尾列出的 `src/config/guardrails.rs` / `src/session/guardrails.rs` /
   `src/session/hooks.rs` 等**未拉取**（URL-only 范围外）；「脚本快照」「call log」语义以文档为准。
3. **星数校正**：API 返回 `stargazers_count = 170`（2026-10-19）。若与趋势榜/用户印象不一致，以本快照为准；
   星数会漂移，引用须带日期。
4. **分支坑**：默认分支是 `master`；`main` 的 raw README 实测 404。许可核实仍走 raw `LICENSE` 全文 + API 双证。
5. **不臆测缺口**：「未见 TTL 缓存」「未见脚本快照」均为**检索级**结论（`rg` 零命中），不是「结构上不可能」的证明；
   按 R-GRAN，否定断言需无截断枚举或门判定，本轮未做到，故只标「路线图候选」。
6. **无抄码**：本档未复制上游代码/散文；Apache-2.0 仅登记，未触发署名义务（无 Derivative Works）。
7. **未验证**：`--schema` 未对活模型执行；`--sandbox` 未实跑；tap 依赖脚本未执行。

---

## §5 落账

- **repos.csv**：新增 `muvon/octomind` 行（`user-submitted` / 170★ / Apache-2.0 / `absorb-2026-10-19#analyzed`）。
- **LICENSES.md**：新增 Apache-2.0 行（raw LICENSE 全文直读 + API 双证；判定「可抄码面，本轮零抄码」）。
- **KB**：本轮未写 KB 节点——`target/{debug,release}/experience` 均不存在，主树构建被他窗 WIP 挡住；
  不伪造收据（记录真伪是唯一硬停）。
- **本文档**：`docs/architecture/absorption/ABSORPTION-OCTOMIND-2026-10-19.md`。

---

## 非作者读（2026-10-19 · 窗 openui-f9，子代理执行抽检；基线 `c9e987b8e`）

> 依据：`docs/sessions/HANDOFF-TEMPLATE.md` §8.5「非作者读」（R-GRAN-3 跨窗载体）。基线 = 作者提交 `c9e987b8e`（`git show <rev>:<path>` 口径）；⛔ 不以主树现状判失效（主树含他窗 WIP）。

| 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|
| 抽检 15 组（提交号 / file:line / 计数 / 落账行级） | PASS 14 · FAIL 1 | 其余 14 组为提交号与落账行级复核，均对基线成立 |
| 行 #10 `capability_router.rs:33`「支持 per-request cost budget overrides」 | **FAIL** | 基线 revision 实读该行区为**待办注记**：`Note: … Consider: adding a cost threshold instead of boolean free preference, and supporting per-request cost budget overrides.`（`capability_router.rs` L30-32）⇒ 「支持」应读作「未实现、注记将来项」；请原窗修正该格表述为「待办注记（Consider）」 |
| 锚点漂移复核：`anthropic.rs:259-263` / `gemini.rs:79`（作者提交点） | PASS | 主树已被他窗 WIP 移位（现 `:278` / `:85`）——基线以提交点为准，主树现状不构成失效证据 |

**结论**：抽检 14 PASS / 1 FAIL（F1 = 行 #10 误读 Consider 注记）；未核项按 §8.5 口径单独标注（未核 ≠ 通过）。原窗修正后可在本表下方补记。
