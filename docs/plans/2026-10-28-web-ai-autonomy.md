# PLAN — 网页 AI 自主供给（Web-AI Autonomy）：设计架构 · 实施路径 · 生命周期融入

> 立档 2026-10-28。深吸源与逐条引文见 `docs/architecture/absorption/ABSORPTION-2026-10-28-WEB2API-TRUST-BOUNDARY.md`
> （Unlicense，公有领域）。本档只写「判据 + 落点 + 顺序」，不写快照正文（指针守恒）。
> ⛔ 本档不是实现许可：每阶段各有**硬前置**，前置不成立即不得开工（防「先写桩再补真」）。

## §1 目标与非目标

**目标**：NeoTrix 在不依赖付费 API Key 的前提下，把网页版 AI（DeepSeek/Claude/ChatGPT/Gemini）
作为**可治理、可检测漂移、可降级**的模型供给接入网关，且这条能力线**全程可自主运维**
（无外部 SaaS、无「装了但没人能修」的黑盒）。

**非目标**（明确排除，防止范围漂移）：
- ⛔ 不追求「绕过一切风控」—— 那既不可持续也越界；目标是**合法低噪使用免费额度**。
- ⛔ 不做第二个网关：一切落点走既有 `neotrix-gateway` + `NetworkStrategy`，⛔ 不新建平行树
  （NTS-B10 禁止平行适配器；`neotrix/` 第二棵树的教训见 `DIR-REMEDY-2026-09-28.md §2.5`）。
- ⛔ 不把浏览器引擎放进 Rust 桥接面（`network_access.rs:232` 判例 + `crawl_bridge.rs:424` 棘轮）。

## §2 第一性原理：三面分离

不可约简事实（推导见吸收档 §0）：网页 AI 的门槛由**四件事**构成 —— 客户端指纹、
工作量证明、会话状态链、账号级静音处罚。前三件在**请求路径**上，第四件在**结果判读**上。
由此得到三面，每面的生命周期、依赖与失败模式都不同，**混面即不可运维**：

| 面 | 栖身 | 频率 | 依赖性质 | 失败模式 | 既有先例 |
|---|---|---|---|---|---|
| **采集面 Acquisition** | 真浏览器（Python ops） | 极低（人工，周/月级） | 允许重型、允许交互 | 登录态过期 | plugins/scripts/ops/nt_deepseek_login.py |
| **执行面 Execution** | 纯 Rust，确定性 | 极高（每轮对话） | ⛔ 硬依赖 ⇒ 必须有 fallback | 上游协议漂移 | plugins/scripts/ops/nt_deepseek_batch.py |
| **治理面 Governance** | Rust 网关 + 台账 | 中 | 数据 | 静默失真 | crates/neotrix-gateway + config/capability_systems.toml |

**关键推论**：采集面**可以**用 playwright（人工、低频、可缺省），执行面**绝不**能
（每轮都跑、必须无人值守）。这就是为什么 camofox 当年被移除（`network_access.rs:229`
记其原因 = 「硬依赖且无 fallback」），也是 `crawl_bridge.rs:424` 棘轮的物理意义。

## §3 执行面设计（核心缺口，全部落既有 seam）

```
GatewayRequest
  └─ nt_web_router (L5)                    模型名 → 能力预设（thinking/search），别名归一
       └─ nt_web_session (L2 crawl)         delta-prompt + parent 链 + 调用方隔离键
            └─ nt_web_pow (L0/L1)           challenge → nonce（wasmtime，纯计算，零 I/O）
                 └─ NetworkStrategy::Stealth (L2, 扩展 fetch_stealth)
                      └─ nt_web_sieve (gateway)  流内标签/正文分离 + 体内错误识别
                           └─ 结果分类 → 治理面（成功 / 限流 / 静音 / 漂移）
```

### 3.1 `nt_web_pow`（L0/L1，纯计算）
- **为什么能落 L0/L1**：源侧 `adapter.py:237` 的 `solve(challenge, salt, expire_at, difficulty)` 是
  纯函数（输入 4 个标量，输出一个 nonce），无 I/O、无网络 ⇒ 天然满足 L0/L1 无副作用纪律，
  且 `#![forbid(unsafe_code)]` 不受影响（wasmtime 的 unsafe 封在依赖内，我方只调用安全 API）。
- 依赖：neotrix-core/Cargo.toml:235 已有 `wasmtime = 48.0.6`，但现被 `sandbox` 门控
  （neotrix-core/Cargo.toml:317）。⇒ 须新增**独立 feature**（暂名 `web-inference`）而非复用 `sandbox`：
  两者语义无关，复用会让「开沙箱」隐式打开「联网逆向」，是权限耦合。
- **硬前置（不成立即不得开工）**：至少 3 份真实 challenge 样本 + 其对应 nonce，构成
  可复跑的黄金向量。没有它，PoW 模块**结构上不可能失败**（写了也没人能证它对）。

### 3.2 指纹与 TLS 画像**同代配对**（扩展 `fetch_stealth`）
- 源侧判例 `adapter.py:262`：UA 与 ClientHello 必须同代，否则「伪装」本身成为可检测特征。
- 我方现状：neotrix-core/src/l2_perception/nt_world/source/network_access.rs:233 的
  `fetch_stealth` 只轮换 UA/语言（取自 stealth.rs:64 `Fingerprint::random()`），
  **与 rustls 的 ClientHello 无配对关系** ⇒ 当前是「UA 说 Chrome、握手说 rustls」的矛盾态。
- 方案二选一（先做 P1 的实测再定）：
  - (a) 引入 rquest（crates.io 实测描述 `Rust HTTP Client with TLS fingerprint`，downloads=320648）
    作 `fetch_stealth` 的可选后端；
  - (b) 保持 rustls，但把 `Fingerprint` 扩展为**与 rustls 实际指纹一致**的 UA/header 集
    （即「承认自己是 rustls，只对齐不自相矛盾」）。
  - ⚠️ (b) 更诚实、零新依赖，但可能过不了严格的 JA3 白名单；(a) 增一条供应链（须过 `cargo deny`）。
- ⛔ **改这个文件前先做 §3.6 的同名消歧**：活符号是 stealth.rs:64 的 `Fingerprint`；
  fingerprint.rs:8 的 `_FingerprintConfig` 是零消费者假实现（详见 §6）。

### 3.3 `nt_web_session`（L2，delta-prompt + parent 链）
- 源侧三件套：`sent_prompt`（上一轮实发全文）、`delta_prompt()`（前缀比对只发尾）、
  `diverged_turns`（历史发散时**保留会话**重发全文，而非丢会话）。
- **第一性理由**（不是抄实现，是抄因果）：网页侧把每条消息内嵌之前所有轮次 ⇒
  全量重发 = 平方级膨胀 = 自动化特征 = 静音。所以增量 prompt 不是优化项，是**存活条件**。
- 调用方隔离必须照做：源侧缓存键含「API key 哈希；无鉴权时为客户端 IP」，
  并明确废弃了「首条消息摘要」回退（不同用户首句相同 ⇒ 串话）。我方若省略这条 = 跨用户泄漏。

### 3.4 结果分类器（L3 shield，把「200 里的错误」判成错误）
- 源侧陷阱记录 `adapter.py:109`：上游处罚返回 **HTTP 200 + 普通 JSON**
  （`biz_code:5, biz_msg:"user is muted", mute_until`），不是 SSE、不是 4xx。
  按状态码判成功 ⇒ 静音被当空响应 ⇒ 退避重试继续打 ⇒ 静音加长。**这是本能力线的头号自伤环。**
- 落点：neotrix-core/src/l3_embodiment/nt_shield/defense/anti_distillation/（处罚语义同域）
  或网关侧结果分类钩子。判据必须是**四类**：成功 / 限流(可退避) / 静音(须停手并记 `mute_until`) /
  漂移(须降级能力，见 §5)。
- 现有对照：源侧 `server.py:602` 默认上游并发 **2**、`server.py:607` 全局 `BoundedSemaphore` ——
  即「排队而非打爆」。我方网关侧有配额路由无上游并发闸 ⇒ 补在 crates/neotrix-gateway/src/nt_routing_group.rs 同域。

### 3.5 `nt_web_sieve`（gateway，流内标签/正文分离）
- 需求来源：工具调用在网页侧靠 prompt 注入的标记语言承载（源 `tool_sieve.py:39` `StreamSieve`
  逐字符 `feed`，并在分隔符未凑齐时**保留前缀**，见其 `[|｜]+` 兼容记录）。
- 我方原语缺口：网关只有钩子链（crates/neotrix-gateway/src/nt_gateway_middleware.rs），
  没有「流内把控制标记与正文分离」的通用件。做成通用件（而非 DeepSeek 专用），
  因为 Claude/ChatGPT 网页版各有自己的内联标记 —— **一个原语服务四个源**，这才叫自主。

### 3.6 前置：同名消歧 + 死桩处置（P0，先于一切编码）
- ⛔ 不得在 `fingerprint.rs` 与 `stealth.rs` 并存的状态下开工 §3.2：`cargo check` 分不清，
  改错文件会「绿着无效」（本仓已为此写过 `RUST-STANDARDS.md §17` 的⚠️ 条目）。

## §4 治理面设计

| 件 | 内容 | 落点 |
|---|---|---|
| 账号池状态机 | `Idle/Busy/Error/Muted(until)/Disabled`；连续错误 ≥3 触发 `check_health` 再 `recover`（源 `account_pool.py:43` `_RECOVER_ERROR_THRESHOLD=3`、`account_pool.py:387`、`account_pool.py:423`） | L3 shield 同域，⛔ 不进 L0/L1（含 I/O） |
| 凭证不落盘 | token/cookie 一律走 `SecretHandle` 显式消费；库里只存变量名 | 沿用 crates/neotrix-neobot/src/nt_provider.rs 既有律（其注释已自陈边界：只保证「不被顺手带出去」） |
| 能力分级 | `active / degraded(仅人工) / retired`，写入 config/capability_systems.toml 的 `disposition` | 既有 schema |
| 可观测 | 每源记：成功率、静音次数、漂移事件、上游并发排队深度 | 沿用网关 stats / nt_gateway_key |

## §5 「自主控制」的承重墙：漂移检测

第一性地讲：**不能观测到「上游变了」的能力线，就不可能自主运维** —— 它只会在用户面前突然失效。
因此本节不是附加项，而是 §1「可自主运维」这句承诺的**唯一实现方式**。

1. **契约夹具（in-repo）**：把上游响应形状固化为脱敏 JSON 夹具 + 断言（PoW 字段名、
   SSE 事件集、静音 JSON 路径、工具标记语法）。⛔ 原始 HAR 不得进仓（其体积含凭证，
   且源侧自己就明令「实际 HAR 只用于临时实时验收，禁止进入 fixtures/CI」—— 此律照抄）。
2. **形状漂移即降级**：夹具断言失败 ⇒ 能力 `disposition` 自动降 `degraded`，
   网关停止把流量分给它（而不是重试到把账号打进静音）。
3. **canary（低频、零副作用优先）**：只请求 `create_pow_challenge` 这类
   不消耗对话额度的端点，校验响应**形状**而非内容；形状变 ⇒ 上面第 2 步触发。
4. ⚠️ **纪律**：漂移判定是**否定断言**（「契约没变」），必须无截断取证 + 对照探针
   （R-GRAN），且探针本身先要可信 —— 本轮修掉的 `rg_reliable.py` 假阴性就是教训。

## §6 融入 NeoTrix 生命周期（逐接入点）

| 生命周期环节 | 本能力线的接入方式 | 判据/门 |
|---|---|---|
| **立项** | TODO.yml 条目带**可机器判的完成定义**（蜕皮制） | `python3 plugins/scripts/ops/nt_molt.py --check` |
| **吸收** | 逐条引文当场写进 `docs/architecture/absorption/`（已完成，20 条证据） | `python3 plugins/scripts/ops/nt_absorption_evidence_gate.py` |
| **层归属** | PoW→L0/L1；指纹/会话→L2；处罚/账号池→L3；路由→L5；网关件→crate（不占 L 层） | `.neotrix/layer-map.json` + `docs/architecture/misc/misc/OWNERSHIP.md` 裁决；`check-layer-deps.sh --strict`（棘轮） |
| **命名** | 全部 `nt_` 前缀；新模块名登记，⛔ 复用 `fingerprint` 这类已撞名 | `check-naming.sh`（advisory，PASS≠合规） |
| **feature 门控** | 新 `web-inference` feature 必须进 `--list` 覆盖（现覆盖 8 个非默认 feature） | `bash plugins/scripts/check-feature-gates.sh --list` |
| **新门自证** | §5 漂移门、§3.6 同名消歧门各自配 `--selftest` 死/活双态；变异证据留档 | 「新门必须先证明自己会失败」（2026-10-12 立规） |
| **构建代价** | 引入 rquest/新 WASM 前跑 `python3 plugins/scripts/ops/nt_build_doctor.py --check`；重型构建前 `nt_mem_gate.sh` | Build 节 |
| **供应链** | 新 crate 过 deny；rquest 依赖链须核许可与维护度（crates.io 实测其 updated=2025-07-11，**已 15 个月未更新**，这是风险项） | `deny.toml` |
| **测试** | `cargo xl` 日常档；本机全量走 `nt_test_lib.sh --shards N`（避开链接期 SIGKILL），CI 承担全量 | Test 节 |
| **提交** | 共享工作树 ⇒ `nt_commit_safe.sh --declared` + 提交后 `check-commit-attribution.sh` + 台账生存检查 | Always-On Core Rules |
| **收工** | worktree 门 + 当月子目录交接 + `nt_handoff_attest.py stamp` | 收工义务 |
| **退场（蜕皮）** | 上游长期封死 ⇒ 能力转 `retired`，TODO 条目退场，证据留在 commit 与本档 | 蜕皮制 |

## §7 实施路径（每阶段各有硬前置，前置不成立就停）

**P0 — 先修裁判与地面（本会话已完成 / 进行中，零生产 Rust）**
- ✅ 修 `rg_reliable.py` 两处假阴性 + 9 态自证（漂移判定的取证地基）。
- ⬜ §3.6 同名消歧：`_FingerprintConfig` 假实现与 `_Humanizer` 死桩**定性登记**
  （删或改是功能变更，须先查 `capability_systems.toml:172` 那条证据句的依赖，勿径删）。
- ⬜ 采集面：拿到真实 token/cookie + ≥3 份 PoW 黄金向量。**这是全链路的唯一真阻塞**
  （只能由本人在浏览器抽取，agent 不可代取）。

**P1 — 观测，不动作（1 个纯函数 + 1 个夹具集）**
- 上游形状夹具 + 漂移断言（§5.1）；`fetch_stealth` 现状指纹测绘（我们到底像谁）。
- 产出物决定 P2 选 (a) 还是 (b)：**用数据选型，不用偏好选型**。

**P2 — 执行面最小闭环（PoW + 同代配对 + 结果分类）**
- `nt_web_pow`（带黄金向量单测）+ §3.2 选定方案 + §3.4 四类结果分类。
- 验收：同一 prompt 连续 50 轮无人值守成功率 ≥ 手工基线，且静音率不高于源侧同账号基线。

**P3 — 会话与工具（delta-prompt + 通用 sieve 原语）**
- §3.3 + §3.5。验收含**串话负例**（两个调用方同首句 ⇒ 不得互相污染）。

**P4 — 治理与第二源**
- 账号池状态机 + 能力分级 + canary 定时化；把同一套原语接到第二个源
  （验证「一个原语服务四个源」这个设计假设是真的，而不是 DeepSeek 专用件）。

⛔ **禁止跳序**：P0 的黄金向量拿不到就做 P2，产出必然是「报 PASS 却结构上不可能失败」的桩。

## §8 风险登记（照抄结论，不照抄数字）

| 风险 | 性质 | 缓解 |
|---|---|---|
| 上游协议突变 | **不可消除**，只可观测 | §5 漂移即降级；⛔ 不要靠重试硬扛（会加剧静音） |
| 账号静音 | 我方可能造成**自伤环**（§3.4） | 静音即停手 + 上游并发闸 + 增量 prompt |
| rquest 维护度 | updated=2025-07-11，15 个月未更新 | 选型前先过 `cargo deny` 并评估接手成本；(b) 方案是零依赖退路 |
| Python 3.14 / 依赖矩阵 | 源侧 CI 只测 3.10–3.12 | 我方 Python 侧走 stdlib 优先（ADR-RUST-PYTHON-SEAM）；重依赖只留采集面 |
| 法务/ToS | 逆向使用免费额度 | 低噪、不转售、不规模化滥用；§1 非目标已划界 |
| 凭证泄漏 | 高 | `SecretHandle` 律 + 永不进 config 文件 + gitleaks 门 |
| 平行树复活 | 结构性 | 一切落既有 seam；`check-layer-deps.sh --strict` 棘轮守门 |

## §9 待用户决定（阻塞项）

1. **PoW 黄金向量与 token/cookie**：需本人浏览器抽取（P0 唯一硬阻塞）。
2. **§3.2 选型倾向**：先做 P1 指纹测绘再定（推荐），或按偏好直接选 (a)/(b)。
3. **`_FingerprintConfig` / `_Humanizer` 处置**：登记为「假实现/死桩并禁止引用」，
   还是本轮就改造填充 —— 后者是功能变更，需另开定点。
4. 本能力线的**优先级**：相对 `ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 的 3 条 P0，
   它排第几（该清单的原则是「先修裁判再清理」，本档 §7 P0 与之同构）。
