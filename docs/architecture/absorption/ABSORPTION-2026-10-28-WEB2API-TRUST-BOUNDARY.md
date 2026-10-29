# ABSORPTION — 网页 AI → 标准 API：信任边界的第一性拆解（2026-10-28）

> 触发：用户要求「完全自主控制」，深度拆解 `snake-aabb-wtf/deepseek-web2api-free`，
> 并搜索同域 GitHub 资料，按第一性原理给出设计架构 + 实施路径 + 融入 NeoTrix 生命周期。
> 许可核实走主路径（raw LICENSE + license API 双证），⛔ 不用匿名 search API 判许可（NTS-B10）。

## §0 为什么这不是「协议转换」问题

把 DeepSeek / Claude / ChatGPT / Gemini 网页版转成 OpenAI 兼容接口，**表面差异是字段映射，
真实差异是信任边界 (trust boundary)**：

| 轴 | 标准 API | 网页 AI | 不可约简？ |
|---|---|---|---|
| 身份 | API Key | session token + cookie + CSRF | 否（可抽取复用） |
| 客户端指纹 | 不限 | TLS JA3/JA4 + HTTP/2 + header 序 + JS 环境 | **是** |
| 工作量证明 | 无 | PoW（`DeepSeekHashV1`，WASM 求解） | **是** |
| 会话状态 | 无状态 | `chat_session_id` + `parent_message_id` 链 | **是** |
| 处罚形态 | 429 配额 | **账号级静音**（HTTP 200 + `biz_code:5`） | **是** |
| 能力暴露 | 显式 model list | 隐式（UI toggle；上游已合并 quick/expert） | 否 |

**第一性结论**：右列四个「是」构成不可绕过面。任何实现只能二选一 —— **模拟**它
（纯 HTTP + PoW + 指纹伪装），或**栖身**于它（真浏览器执行环境）。混合是必然的：
采集栖身浏览器，执行模拟 HTTP。把两者混为一谈，正是本域仓「装上就跑不通」的根因。

## §2 参考架构对照：BrowserOS / BrowserOS neo（2026-10-29）

BrowserOS neo 是「第二浏览器，专供 AI agent」的自研 Chromium 分叉 + MCP 代理平台，直接对标本线的「执行面（栖身浏览器）」思路。

| 维度 | BrowserOS neo | 本线判定 |
|---|---|---|
| 形态 | Chromium 分叉（C++ + Python），neo 是 agent 专用的独立浏览器窗口，导入 Chrome 登录态，并行标签页 | 本线「栖身面」的**已落地参考**（用真浏览器保持登录态，与 PoW/http 执行面分离） |
| 许可 | **AGPL-3.0**（GitHub license API + LICENSE 原文双证，spdx=AGPL-3.0） | ⛔ **只读，不可并入本仓**（copyleft ⇒ R-P79 硬停） |
| 能力 | MCP 端点（claw-server Rust 后端）、CDP 绑定（browseros-cdp crate）、MCP 服务器注册表（agent-mcp-manager）、AI agent 循环（apps/server Bun 服务） | MCP/CDP 封装能力属「与本线执行面相邻但不同层」—— 本线走 HTTP 逆向，BrowserOS 走真浏览器 MCP，不冲突 |
| 运行模型 | 本机运行（`~/.browserclaw/`，不上传），每 agent 独立标签页，session 被录屏回放 | 与 `nt_ingest_loop.py` / `nt_feed_watch.py` 的「内容指纹 + 本地落盘」幂等口径一致 |
| 维护度 | pushed_at=2026-10-28，stars=14139，forks=1513，活跃 | 可作为 reference，但 AGPL-3.0 决定其不入我仓 |

**裁决**：BrowserOS neo 是「栖身浏览器」的**参考实现**而非吸收目标——AGPL-3.0 + Chromium 分叉的重量级依赖，与 NeoTrix「纯 Rust 核 + Python stdlib 能力脚本」的语言分工（ADR-RUST-PYTHON-SEAM）不兼容，且引入整个 Chromium 构建链（~100GB）违反构建体积纪律（Cargo.toml incremental=false 与 sccache 配对，R-DISK 门）。本线采集面可复用「人工登录态」的思路（BrowserOS neo 的一键导入 Chrome 登录），但执行面坚持纯 HTTP + PoW，不引入浏览器进程。

落点：docs/architecture/absorption/ABSORPTION-2026-10-28-WEB2API-TRUST-BOUNDARY.md（本档）
证据：https://raw.githubusercontent.com/browseros-ai/BrowserOS/main/LICENSE（AGPL-3.0），https://api.github.com/repos/browseros-ai/BrowserOS/license（spdx=AGPL-3.0），GitHub API stars=14139，pushed_at=2026-10-28T06:49:23Z，README 架构图 packages/browseros-agent（TypeScript/Rust）、crates/browseros-cdp（CDP 绑定）

## §1 同域 GitHub 检索（2026-10-28，GitHub search API，按 star 降序）

`web2api` 全域 217 仓；`chat web to api` 45 仓；`deepseek web api free` 84 仓。实测三种架构分流：

| 架构 | 代表仓（★） | 覆盖 | 许可 | 取舍 |
|---|---|---|---|---|
| **A 纯 HTTP 逆向** | `snake-aabb-wtf/deepseek-web2api-free` 191 / `NIyueeE/ds-free-api` 846（Rust） / `Tsuev/opencode-deepseek` 79 | 深 | **Unlicense** / GPL-3.0 / MIT | 轻、确定、可嵌入核；脆（协议变更即断） |
| **B CDP 真浏览器** | `Sophomoresty/gemini-web2api` 3528 / `ntthanh2603/gemini-web-to-api` 619（Go） / `Octo-Lex/ChatGPT-Web2API` 87 | 广 | MIT / MIT / MIT | 抗协议变更；重、慢、不可嵌入核 |
| **C cookie 复用混合** | `ForgetMeAI/FreeDeepseekAPI` 432 / `aledipa/Free-GPT4-WEB-API` 726 / `Lutiancheng1/gemini-webapi-proxy` 10 | 中 | MIT / GPL-3.0 / GPL-3.0 | 采集走 B，执行走 A |

**许可警示（B10.4 硬停项）**：`caiwuu/web2api`(657★) 与 `one880808/gemini-web2api`(113★) **无 LICENSE**
⇒ 不可引码；`ds-free-api` / `Free-GPT4-WEB-API` / 多数 gemini-webapi 系为 **GPL/AGPL** ⇒ 只可读法，
不可并入本仓。**本档唯一深吸源 = Unlicense（公有领域，零归属负担）**，这是选它做深拆解对象的原因。

## §2 机制 → 我方落点（逐条；外部行号均在本窗克隆仓现场 grep 核过）

| 上游机制（源） | 我方落点（已验证存在） | 判定 |
|---|---|---|
| WASM PoW 求解器：源 `adapter.py:204` 类 `_WASMSolver`，`adapter.py:237` `solve(challenge,salt,expire_at,difficulty)`，签名串 `adapter.py:412` `DeepSeekHashV1` | 依赖已在树内：neotrix-core/Cargo.toml:235 `wasmtime = 48.0.6`，现由 neotrix-core/Cargo.toml:317 `sandbox` 门控 | **缺口** —— PoW 须从 sandbox 语义分出独立门控 |
| 指纹/UA 必须同代：源 `adapter.py:262` 论证「UA 降到与 TLS 画像同代，否则 UA=149 而 ClientHello=131 本身就是指纹矛盾」 | neotrix-core/src/l2_perception/nt_world/source/network_access.rs:233 `fetch_stealth`（当前只轮换 UA/语言） | **强化 + 缺口** —— 我方 UA 与 TLS 画像**解耦**，正是该文警告的形状 |
| 反爬总闸（本仓最高判例）：neotrix-core/src/l2_perception/nt_world/source/network_access.rs:232 明文「需要更激进的反爬绕过时，应扩展 `fetch_stealth`，而不是引入外部浏览器引擎」；棘轮断言 neotrix-core/src/l2_perception/nt_world/source/crawl_bridge.rs:424 禁 `camofox`/`browser_automation`/`playwright` 入桥接面 | 同上两处 | **裁决依据** —— 架构 B 不得进 Rust 桥接面；B 只许留在 Python ops 层 |
| 增量 prompt 防静音：源 `session_cache.py:57` `delta_prompt(prev,cur)`，字段 `session_cache.py:95` `sent_prompt`、`session_cache.py:100` `diverged_turns` | neotrix-core/src/l2_perception/nt_world/crawl/session.rs（crawl 会话层；`SessionPool` 有 6 个消费文件） | **缺口** —— 我方无 delta-prompt，无 parent 链 |
| 静音识别：源 `adapter.py:93` `UserMutedError`，`adapter.py:118` 按 `biz_code==5` 或 msg 含 mute 判定，`adapter.py:109` 记录「200 + 普通 JSON 而非 SSE」这一陷阱形态 | neotrix-core/src/l3_embodiment/nt_shield/defense/anti_distillation/account_clustering.rs（处罚语义落点） | **缺口** —— 我方会把 200-体内错误当成功 |
| 全局上游并发闸：源 `server.py:607` `threading.BoundedSemaphore`，`server.py:602` 默认 2；动因（编码 agent 并行子任务轰炸上游致静音）记于其 `AGENTS.md` §v3.2.4 | crates/neotrix-gateway/src/nt_routing_group.rs（配额路由侧） | **强化** —— 我方有配额路由，无「上游并发闸」这一层 |
| DSML 工具调用 + 流内字符级筛分：源 `tool_sieve.py:39` `class StreamSieve`，`tool_sieve.py:66` `feed(chunk)`；分隔符兼容 `[|｜]+` 记于其 `AGENTS.md` Responses 节 | crates/neotrix-gateway/src/nt_gateway_middleware.rs（钩子链，无协议内联筛分器） | **缺口** —— 无「流内标签/正文分离」原语 |
| 采集/执行分离的**我方既有先例**：plugins/scripts/ops/nt_deepseek_login.py:37 已用 playwright 持久 profile 扫码登录；plugins/scripts/ops/nt_deepseek_batch.py:26 `parse_sse` 已逆向 DeepSeek 网页 SSE 的 `o:APPEND` / `v.response.fragments` 双通道 | 同上两文件 | **已落地** —— 「B 采集 + A 执行」在我仓是既有做法，非新假设 |

## §3 本档顺带查出的**我方**三处缺陷（取证均异源复核）

1. ⭐ **`rg_reliable.py` 的假阴性（本会话已修）**：neotrix-core 无关，但它是全仓取证地基。
   plugins/scripts/ops/rg_reliable.py:31 `_rg_count` 原写 `"--glob", *globs`，而 `--glob` 一次只吃一个值
   ⇒ 第 2/3 个 glob 变成**位置路径** ⇒ `rg: !.git/**: No such file or directory` ⇒ 对照探针恒 0
   ⇒ **rg 主路径从不生效**，每次调用都悄悄退到异源兜底；而 plugins/scripts/ops/rg_reliable.py:47
   `_git_grep_count` 未带 `-E`，git grep 默认 BRE 下裸 `|` 是**字面量** ⇒ 任何 `A|B` 型否定断言
   **恒 0 且 trusted=True**。本档 §2 的「零消费者」结论首版正是被它污染的（交替式跑出 0）。
   变异证据（三态各自见红）：撤 `--glob` 修复 ⇒ T3 红；撤 `-E` ⇒ T7 红；撤 `find_hits` 同型修复 ⇒ T6 红。
   自证：`python3 plugins/scripts/ops/rg_reliable.py --selftest` ⇒ 9/9。
2. **死桩被当作存活证据**：neotrix-core/src/l2_perception/nt_world/crawl/humanize.rs:4 `_Humanizer`
   全仓仅 4 处提及 —— 定义文件本身 + config/capability_systems.toml:172（camofox 移除证据句）
   + 两份吸收文档散文，**无任何 `.rs` 调用它**。即 2026-10-12 用来证明「camofox 能力未丢」的三个部件里，
   `humanize.rs` 那件是死的。属本仓记过的「门记录声称已做而实现从未入库」同型。
3. ⚠️ **同名 ≠ 同一符号（现行实例）**：活指纹是 neotrix-core/src/l2_perception/nt_world/crawl/stealth.rs:64
   `struct Fingerprint`（UA/语言轮换，被 `SessionPool` 与 6 文件消费）；而
   neotrix-core/src/l2_perception/nt_world/crawl/fingerprint.rs:8 `_FingerprintConfig` 声称做 Canvas/WebGL
   噪声、注释自陈「模拟 BrowserForge」，实为手写常量的**假实现**，零消费者。二者名近实异 ——
   照 §2 第 2 行去「补指纹」若改错文件，`cargo check` 不会报错。

## §4 接线裁决

本轮**不改生产 Rust**，理由是缺定点而非缺意愿：PoW 求解器的正确性只能拿上游真实 challenge 样本验证，
而 token/cookie 必须由本人在浏览器抽取，本会话不可得。此判据不成立时硬写 PoW = 写一个
**结构上不可能失败**的桩（正是 §3.2 那一类）。本轮实际落地三件，均可复核：

① 修 `rg_reliable.py` 两处假阴性 + 9 态自证（先修裁判，再清理 —— 对标
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 的「先修裁判再清理」）；
② 立本档 + `docs/plans/2026-10-28-web-ai-autonomy.md`（设计架构 / 实施路径 / 生命周期融入）；
③ TODO.yml 落账：P0 前置「把 §3.2 / §3.3 记进台账」，防下一窗口把死桩当活码继续引用。

## 证据 / Evidence

- 许可（主路径双证）：https://raw.githubusercontent.com/snake-aabb-wtf/deepseek-web2api-free/main/LICENSE
  实测首行 `This is free and unencumbered software released into the public domain.`；
  https://api.github.com/repos/snake-aabb-wtf/deepseek-web2api-free/license 报 `spdx=Unlicense`。
- 上游关键行号（本窗 `grep -n` 现场核，克隆于 /tmp/deepseek-web2api-free-clone，HEAD=82d7b96 v4.1.5）：
  https://github.com/snake-aabb-wtf/deepseek-web2api-free adapter.py:204 / adapter.py:237 / adapter.py:262 /
  adapter.py:412 / session_cache.py:57 / session_cache.py:95 / session_cache.py:100 / adapter.py:93 /
  adapter.py:118 / adapter.py:109 / server.py:602 / server.py:607 / tool_sieve.py:39 / tool_sieve.py:66
- 同域检索证据（GitHub search API，2026-10-28）：https://api.github.com/search/repositories?q=web2api
  实测 `total_count=217`；star 榜见 §1。
- Rust 侧可行性：https://crates.io/api/v1/crates/rquest 描述
  `A blazing-fast Rust HTTP Client with TLS fingerprint`，downloads=320648，updated=2025-07-11
  （curl_cffi 的 Rust 等价物候选）；https://crates.io/api/v1/crates/wasmtime max_stable=50.0.0，updated=2026-10-20。
- 我方落点（本窗 `rg -n` 逐条核实行号，非凭印象）：
  落点 neotrix-core/src/l2_perception/nt_world/source/network_access.rs:232（反爬总闸判例）
  落点 neotrix-core/src/l2_perception/nt_world/source/network_access.rs:233（`fetch_stealth` 定义）
  落点 neotrix-core/src/l2_perception/nt_world/source/crawl_bridge.rs:424（棘轮禁止名单断言）
  落点 neotrix-core/src/l2_perception/nt_world/crawl/stealth.rs:64（活 `Fingerprint`）
  落点 neotrix-core/src/l2_perception/nt_world/crawl/fingerprint.rs:8（假实现 `_FingerprintConfig`）
  落点 neotrix-core/src/l2_perception/nt_world/crawl/humanize.rs:4（死桩 `_Humanizer`）
  落点 neotrix-core/Cargo.toml:235（wasmtime 依赖）
  落点 neotrix-core/Cargo.toml:316（`stealth-net` 门控）
  落点 neotrix-core/Cargo.toml:317（`sandbox` 门控）
  落点 config/capability_systems.toml:172（camofox 移除证据句）
  落点 plugins/scripts/ops/nt_deepseek_login.py:37（B 采集先例）
  落点 plugins/scripts/ops/nt_deepseek_batch.py:26（A 执行先例：网页 SSE 已逆向）
  落点 plugins/scripts/ops/rg_reliable.py:31（本轮修的 rg argv 缺陷位）
  落点 plugins/scripts/ops/rg_reliable.py:47（本轮修的 git grep BRE 缺陷位）
- 零消费者复核命令（异源、无截断，⛔ 不用 `head` 截断支持否定断言）：
  `git grep -l -E -w "_Humanizer" -- '*.rs' '*.py' '*.md' '*.toml'` ⇒ 4 文件（定义 + toml + 2 文档，无 `.rs` 消费者）；
  `git grep -l -E -w "_FingerprintConfig" -- '*.rs'` ⇒ 仅 neotrix-core/src/l2_perception/nt_world/crawl/fingerprint.rs
- 棘轮现状复跑：`git grep -n -E "camofox|browser_automation|playwright" -- '*.rs'` ⇒ 2 命中
  （即 §2 第 3 行的禁止名单断言 + 移除记录注释），证明桥接面仍无浏览器引擎。
