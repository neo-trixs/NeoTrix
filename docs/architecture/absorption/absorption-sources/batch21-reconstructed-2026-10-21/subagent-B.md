# 重建版底稿（RECONSTRUCTED 2026-10-21）

> ⚠️ **本文件是重建版，不是原始底稿。**
> 原始文件 `notes/absorption-ts-2026-10-21/subagent-B.md`（317 行，含逐条文件指针与引文）
> 于 2026-10-21 11:2x 在**清理 `notes/` 目录时被误删**（本窗 `rm -rf notes/` 误伤；
> 该目录当时未被 `.gitignore` 覆盖，删除不可回滚；子代理会话未落本机 opencode DB，
> 全文级引文证据**已不可复原**）。
> 本文件保留子代理**最终报告里的四字段表**；**引文级证据需重跑深读**方可复原
> （见 TODO `b22-recover-batch21-deepread-artifacts`）。
> 机制结论与许可结论**未受影响**（已写入
> `docs/architecture/absorption/ABSORPTION-TRENDSHIFT-2026-10-21.md` §2-B/§3）。

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定 (强化/新增) + consumer |
|---|---|---|---|
| deepseek-ai/DeepInfer | 每请求 seed + 位置 → SplitMix64 → 与 batch 无关的采样（`deepinfer/model_executor/layers/tilelang_ops/random_sampling.py`） | `neotrix-core/src/l1_action/nt_io/nt_io_provider/`（per-request seed 字段**未核实**） | **新增** — consumer：各 provider 需 seed 透传 + 本地/远端一致语义 |
| deepseek-ai/DeepInfer | 结构化输出三类型统一 `CompiledGrammar` + 缓存字节上限（DoS 闸门，`deepinfer/structure_output/compiler.py`） | `nt_io_provider/openai/openai.rs:77-86`、`anthropic/anthropic.rs:280-291`、`gateway/execution.rs:1266` | **强化** — 现仅远端 provider 请求侧约束；缺口＝本地推理侧语法约束 + 缓存上限 |
| deepseek-ai/DeepInfer | 置信度调度 MTP 验证预算（`schedule_mtp_varlen.py` 累积置信度 × 稳定排序） | `gateway/resilience/nt_policy.rs`、`catalog/model_pool.rs` | **新增** — consumer：需按不确定性分配验证/重试预算 |
| deepseek-ai/DeepInfer | SWA 有界重放 prefill 截断，mask/compact 双模式（`deepinfer/model_executor/input_metadata/yoco.py`） | `crates/neotrix-neobot/src/nt_llama.rs`（本地 llama.cpp 进程与端点） | **新增** — consumer：本地推理路径需接受「截断+回溯预算」契约 |
| deepseek-ai/DeepInfer | EPLB 逻辑/物理 expert 分离 + 历史负载贪心装箱（`deepinfer/model_executor/eplb/policy.py`） | `catalog/model_pool.rs`、`pool/nt_provider_pool.rs` | **新增**（弱同构） — consumer：多端点/多账号池可借鉴两层容量模型 |
| deepseek-ai/DeepInfer | collect/release 两阶段延迟释放与 GPU overlap（`deepinfer/engine/llm_engine.py::DeferredRelease`） | `nt_io_provider/health/rate_limiter.rs`、`health/circuit_breaker.rs` | **强化** — consumer：`health` 模块状态对象改为「本步标记、下个同步点释放」 |
| feder-cr/invisible_selenium | 种子单一决策点 → 确定性指纹档案（`src/invisible_selenium/webdriver/firefox/webdriver.py`） | `l2_perception/nt_world/crawl/fingerprint.rs`、`crawl/stealth.rs` | **强化** — consumer：`crawl` 由「每次随机」改为「可复现 seed → 档案」 |
| feder-cr/invisible_selenium | 拟人化指针轨迹 + 毫秒整数运动预算 pref + 引擎二选一（`_humanize.py`、`webdriver/common/action_chains.py`） | `crawl/humanize.rs`、`plugins/skills/dev-tools/real-window-probe/` | **强化** — consumer：`_Humanizer` 现只有延迟无轨迹无 seed |
| feder-cr/invisible_selenium | 不起 geckodriver/Marionette，Juggler 管道 +「同名模块副本即失败」类级门（`tests/test_juggler_lives_in_the_core.py`） | `l1_action/nt_io/nt_io_browser_engine/engine/nt_cdp.rs` | **强化** — consumer：给 `nt_io_browser_engine` 加协议客户端单副本门 |
| feder-cr/invisible_selenium | 引擎密封 + 协议自证版本（`_engine.py::assert_wire_version`） | `l3_embodiment/nt_shield/nt_shield_stealth_net/stealth_browser.rs`（KEEP-DEAD，`Runtime.evaluate` 注入导航即失效） | **新增** — consumer：改为启动参数级指纹 + 启动后从浏览器自身读回做密封校验 |
| feder-cr/invisible_selenium | 出口一致性硬不变量 WebRTC↔Remote IP（`_session.py::ProxyEgressDrifted`） | `nt_shield_stealth_net/{ip_rotator,ip_privacy,proxy_pool,geo_proxy}.rs`、`nt_cdp.rs` WebRTC 参数 | **强化** — consumer：代理轮换须加「声明 IP↔实测出口↔WebRTC 宣告」同源断言 |
| feder-cr/invisible_selenium | 指纹 pinning + core-pin 故障三分类且不写死版本（`_pin.py`） | `nt_shield_traffic/fingerprint.rs`、`nt_shield_stealth_net/system_fingerprint.rs` | **强化** — consumer：TLS 层已有 JA3/JA4 静态表；需补浏览器层 pinning |
| JoasASantos/REA-Prompts | 提示八槽契约（scope/one-feature/evidence/buckets/gate/deliverable/fallback/auth） | `l6_meta/nt_meta/otel_bridge/prompt_manager/`（`prompt_registry.rs`/`prompt_version.rs`/`prompt_eval.rs`） | **新增** — consumer：`PromptRegistry` 需扩为带结构化契约字段的模板 |
| JoasASantos/REA-Prompts | 事实/推断/未知三桶 + 未确认标 UNKNOWN | `l3_embodiment/nt_shield/dual_evidence.rs`、`l5_cognition/nt_core_prm/verifier.rs` | **强化** — consumer：现有证据结构缺三桶显式分离 |
| JoasASantos/REA-Prompts | 交付物收尾（CLONE_SPEC.md / INVESTIGATION.md，含已弃假设） | `l5_cognition/nt_goal/behavioral_verifier.rs`、`nt_crystal_core/plugins/nt_figure_verify.rs` | **强化** — consumer：`behavioral_verifier` 补「产出交付物 + 保留被弃假设」 |
| JoasASantos/REA-Prompts | 工具可用性自适应（"if available"） | `l5_cognition/nt_core/capability/native_bus.rs`、`plugins/skills/research-absorption/AGENT.md` | **强化** — consumer：吸收流水线补「工具不可用即显式降级/跳过」契约 |
| JoasASantos/REA-Prompts | 静态优先阶段闸门（禁执行目标程序） | `l3_embodiment/nt_shield/nt_shield_sandbox_entry.rs`、`nt_shield_sandbox/`、`nt_shield_approval/` | **新增** — consumer：增设「分析期禁执行」模式 |
| JoasASantos/REA-Prompts | 范围声明外显 + 授权边界 | `nt_shield/guard/`、`nt_shield_oversight.rs`、`nt_shield_approval/` | **强化** — consumer：把「授权范围」提为提示侧一等字段 |

**许可**：DeepInfer = Apache-2.0 ｜ invisible_selenium = MIT（包装层）｜
REA-Prompts = **LICENSE-UNVERIFIED**（raw 404 ⇒ 只取设计，不取逐字代码）。
