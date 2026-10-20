# Handoff — MiniMax M3.1 Flash Free vs DeepSeek V4.1 Flash Free：对比实测 + 仓内目录漂移修复

> 窗口：opencode / `opencode/minimax-m3.1-flash-free`（variant=max）· 主树 = `/Users/neo/Downloads/neotrix`
> 日期：2026-10-20 · 起点：用户问「MiniMax M3.1 Flash Free(max) vs DeepSeek V4.1 Flash Free(max)」⇒ 第二句「执行发现修复」

## 1. 会话标识

| 项 | 值 |
|---|---|
| 窗口模型 | `opencode/minimax-m3.1-flash-free`（variant `max`） |
| 主树 | `/Users/neo/Downloads/neotrix`（**非**干净检出 ⇒ 见 §7「他窗 WIP」节） |
| 本窗改动 | 10 个文件（清单见 §4），全部为「免费档目录漂移」一类 |
| 交接文档 | 本文件（`docs/sessions/2026-10/handoff-minimax-vs-deepseek-2026-10-20.md`） |

## 2. 目标（一句话）

把「两个免费模型谁更好用」从**印象**变成**可复核的证据**，并把仓内仍指向**已下架**模型 id 的
目录/默认值/建议文案全部换成 2026-10-20 实测在列的现役档。

## 3. 已完成

### 3.1 对比结论（证据链）

**A. 硬规格**（来源：models.dev —— OpenCode 自己读的那份元数据，`GET https://models.dev/api.json`）

| | MiniMax M3.1 Flash Free | DeepSeek V4.1 Flash Free |
|---|---|---|
| 发布 | 2026-10-19 | 2026-09-10 |
| 上下文 | **1,000,000** | **200,000** |
| 最大输出 | **512,000** | **32,000** |
| 输入模态 | 文本 / 图像 / **视频** | 文本 / 图像 |
| 工具调用·推理·温度·附件 | 全支持 | 全支持 |
| 变体 | low/medium/high/xhigh/**max** | low/high/**max** |
| 权重 | 闭源 | 开放权重（可自托管） |
| 价格 | $0 | $0 |

付费档对照（说明免费档被砍了多少）：`deepseek-v4.1-flash`（付费）= 1M/384K，$0.30/$1.20，
cache_read $0.006 ⇒ **DS 的 free 路线只剩付费版的 20% 上下文 / 8% 输出**；
`minimax-m3`（付费）= 512K/128K ⇒ M3.1 free 反而更大。

**B. 本机实测**（只读 `~/.local/share/opencode/opencode.db`；744 会话 / 114,259 调用；
`session_message` 表 type=assistant 聚合）

| | deepseek-v4.1-flash-free | minimax-m3.1-flash-free |
|---|---|---|
| 样本 | 20,594 assistant 消息（10-17→10-20） | 804 条消息（10-19 起；**含本会话自身**） |
| 错误率 | **1.54%**（317） | **0.12%**（1） |
| 错误构成 | 429 `FreeUsageLimitError` 149 · ECONNRESET 106 · aborted 24 · 403「aren't available from your current network」22 · finish_reason 缺失 5 · 其他 11 | provider.invalid-output 1 |
| 墙钟中位 / p90 | 6.2s / 37.1s | **2.4s** / 13.0s |
| 每次调用可见输出 / 推理 | 509 / **1,106**（推理 ≈ 2.2×） | 308 / 282（≈0.9×） |
| 每次调用 fresh 输入 / cache_read | 6,061 / 110,534 | 1,979 / 197,185 |

⚠️ **M3.1 的样本含本会话自己**（本窗就跑在 M3.1 上）⇒ 不是完全独立样本；DS 一侧则是 4 天
2 万次调用的稳定样本。取数时刻：**2026-10-20 收工前复跑**（复跑命令见 §8.3）。

**C. 上下文墙（最有决策价值的一条）** —— 按模型分组的 ctx 分布 + 压缩率

| 模型 | ctx p50 | ctx p99 | ctx max | **压缩/100 调用** |
|---|---|---|---|---|
| **deepseek-v4.1-flash-free** | 122,206 | 179,001 | **220,889** | **2.37** |
| space-bunny-free | 186,321 | 495,270 | 513,947 | 0.09 |
| muse-spark-1.3-contributor-free | 364,991 | 927,221 | 1,016,429 | 0.04 |
| nemotron-3.5-super-vl-free | 401,455 | 876,628 | 918,885 | 0.53 |
| minimax-m3.1-flash-free（样本 793，**含本会话**） | 200,317 | 340,820 | **348,547** | 0.00 |

⇒ DS free 在 2 万次调用里上下文**从未超过 ~221K**，而同批 free 模型跑到 500K–1M ⇒ 200K 窗口墙的直接证据；
代价是每 100 次调用触发 **2.37 次压缩**（对比 0.04–0.09，**25–60×**）。
⇒ M3.1 在本机已被压到 **348K**（仍远低于其 1M 上限）⇒ 与「1M 窗口」一致，未见墙。

**D. 结论**：默认取 **MiniMax M3.1 Flash Free (max)**（1M 窗口 + 视频输入 + 本机错误率低一个量级 + 延迟更低）；
DeepSeek V4.1 Flash Free 降为「推理密集、上下文 <150K 的短任务」或「M3.1 撞 429 时的备份」。

### 3.2 证据边界（**不可**当结论用的部分）

- M3.1 本机 804 条消息（10-19 才发布，**且含本会话**）⇒「错误率更低、更快」仍是
  **初步信号，不是结论**；它**尚未撞过免费额度**（0 次 429）⇒ 配额风险未暴露。
- **无第三方公开 benchmark** 对比这两个模型的代码/代理任务质量（已查 OpenCode 官方 models 页 +
  Wikipedia：DS V4.1-Flash 确认 2026-09-10 发布；M3.1 无独立评测数据）⇒ 质量维度无证据支撑。
- 实测来自本机 opencode.db，反映本机网络/配额窗口，不等于厂商 SLA。
- 两个模型同属 opencode 免费档基础设施 ⇒ 429 是共享风险（DS 的 149 次 429 即该通路实测形态）。

### 3.3 ⛔ 本会话的一处**自我勘误**（证伪记录）

首轮报告曾写「仓内 `provider_catalog.rs:631` 写 `https://opencode.ai/zen/v1`，官方文档现为
`https://opencode.ai/inference/openai/v1/chat/completions` ⇒ 端点口径疑似漂移」。
**该判断被本轮实测证伪**：

- `GET https://opencode.ai/zen/v1/models`（匿名 + `x-opencode-client` 头）= **HTTP 200**，返回 85 个模型
  ⇒ `/zen/v1` 是**匿名免费档的正确面**，不是漂移；
- `/inference/openai/v1/...` 是 OpenCode **Console 付费 API**（官方 models 页列的带 key 端点），
  匿名打 `/models` = 404 ⇒ 与本仓的匿名免费面**不是同一面**，不构成「漂移」。

⇒ **未改任何 base_url**（改了反而会打断在线发现路径）。

### 3.4 仓内修复（10 文件，全部为「免费档目录漂移」一类）

| # | 文件 | 改了什么 | 为什么 |
|---|---|---|---|
| 1 | `catalog/provider_catalog.rs` | opencode-zen 条目：默认模型 `deepseek-v4-flash-free` → `minimax-m3.1-flash-free`；模型清单换成现役 10 档；能力画像 `text_only(128_000)` → `with_vision(1_000_000, 0.0)` | 旧默认**已下架**；旧画像窗口与模态**双错**（默认模型支持图像/视频，窗口 1M） |
| 2 | `catalog/free_catalog.rs` | 静态回退清单 2026-08-28 快照 → 2026-10-20 实测 10 档 | 旧清单含 3 个已下架档、缺 5 个现役档 ⇒ 断网回退时池内容 ≠ 在线发现 |
| 3 | `catalog/free_catalog.rs` | `classify_tier` 增 `minimax-m3` → t3-powerful（**并修分隔符匹配**，见 §3.6） | 否则落默认 t1-standard ⇒ 路由低估能力 |
| 4 | `catalog/model_pool.rs` | 云端免费池 zen 条目：`mimo-v2.5-free`（已下架）+ `deepseek-v4-flash-free`（已下架）→ `minimax-m3.1-flash-free` / `deepseek-v4.1-flash-free` / `mimo-v2.6-flash-free` | 池里留已下架 id ⇒ 路由必然挑到死模型 |
| 5 | `catalog/discovery.rs` | 内置免费模型 id → `minimax-m3.1-flash-free`（tier t2-balanced → t3-powerful） | 同 #1 |
| 6 | `l5_cognition/nt_core_cot_generator.rs` | `CoTConfig::default().model` → `minimax-m3.1-flash-free` | 同 #1 |
| 7 | `nt_shield_stealth_net/network_diagnostics/classifier.rs` | 503 / TTFB 两条建议文案 → `opencode/minimax-m3.1-flash-free` | 旧文案指向已下架模型 ⇒ 用户照做仍失败 |
| 8 | `nt_shield/safety_tools/tor-warmup.sh` | 预热探针：`https://api.opencode.ai/v1/chat/completions` → `https://opencode.ai/zen/v1/models`，并显式判 body ≠ "Not Found" | **假绿**：旧端点实测 HTTP 200 + body "Not Found"（软 404）⇒ 永远打印 ✓ 成功，**结构上不可能失败**（违 LESSONS-2026-10-07 L8「绿色≠有效」） |
| 9 | `nt_io_provider/openai/openai.rs` + `common/factory.rs` | 三处「匿名可用/注入客户端头授权免费调用」注释 ⇒ 改为带日期的实测事实 | 旧注释是**已证伪的声明**（见 §3.5） |

**附带的 6 个单测**（每条都针对本窗改动，删掉守卫即见红）：

- `provider_catalog.rs::test_opencode_zen_default_model_is_current_free_model`
  （默认模型必须在 2026-10-20 实测免费档内 + 清单不得含已下架档 + 窗口/视觉画像）
- `free_catalog.rs::test_opencode_zen_fallback_matches_measured_free_tier`
  （现役档在列 + 已下架档不在列 + 命名同口径 `-free`/`big-pickle`）
- `free_catalog.rs::test_classify_tier_maps_minimax_m3_to_powerful`
- `model_pool.rs::test_cloud_free_source_lists_current_opencode_zen_models`
- `nt_core_cot_generator.rs::test_cot_config_default`（追加默认模型断言）
- `classifier.rs::test_recommendations_reference_live_free_model`

### 3.5 ⛔ 顺带查出的一条**活缺陷**（已记录，未改行为）
**opencode-zen 的匿名免费推理当前不可用**：

- 实测（2026-10-20，各 1 次）：`POST https://opencode.ai/zen/v1/chat/completions`，
  头 = `x-opencode-client: opencode` + `x-opencode-project: default` + `User-Agent: opencode/1.18.3`
  ⇒ **HTTP 403 `FreeTierError`**："OpenCode's free tier can only be used from within OpenCode.
  Download it at https://opencode.ai and keep building."
  （模型：`minimax-m3.1-flash-free` / `deepseek-v4.1-flash-free` / `big-pickle`）
- 这与仓内 `openai.rs` 注入的头**完全一致** ⇒ 仓内匿名 zen 路径对免费档同样会被 403。
- **匿名发现面正常**（`GET /zen/v1/models` = 200）⇒ 目录/入池不受影响，**只有推理**受阻。
- 行为**保持不变**（刻意）：403 落 `LlmError::Unknown` ⇒ `should_fallback() == true`
  ⇒ 网关会自动回退到别的 provider。⚠️ 若把 403 改判成 `LlmError::Authentication`，
  `should_fallback()` 为 false ⇒ **会关掉回退**（已核 `crates/neotrix-types/src/llm_types.rs`）。
- 本机 DB 里同一路径的 403 形态是另一个消息（"aren't available from your current network"，22 次）
  ⇒ OpenCode 的免费档门禁有两种形态（客户端内 / 网络来源），本轮只测到「客户端内」这一种。

⇒ **要真正跑通，需要带 key（`OPENCODE_API_KEY`，走 Console 面）或在 OpenCode 客户端内调用**；
仓内匿名面目前只能用于「发现/登记」。

### 3.6 本窗自己的单测抓到的**真 bug**（已修，留痕）

首版 `classify_tier` 只按**连字符**匹配（`c.contains("minimax-m3")`），而展示名是
**空格**分隔的 `"MiniMax M3.1 Flash Free"` ⇒ 匹配失效 ⇒ 实测落 `t1-standard`，
`test_classify_tier_maps_minimax_m3_to_powerful` **首次跑即红**（left `t1-standard` / right `t3-powerful`）。

修法：加归一化副本 `cn = c.replace(['-', ' ', '_'], "")`，同时匹配 `minimaxm2` / `minimaxm3`
（**连字符形态与展示名形态都覆盖**），并把单测扩到 4 个输入（展示名 / 展示名+后缀 / 模型 id / M2.5 回归）。

⇒ 顺带发现：**旧的 `c.contains("minimax-m2")` 分支对展示名一直是死分支**（展示名带空格）
⇒ 本窗把它一并激活。这正是仓库里「同名 ≠ 同一符号」的另一个变体：**分隔符不同即不同名**。

### 3.7 预热探针的**变异证据**（死/活两态都判对）

`tor-warmup.sh` 第 2 步的新判据实测（同一段逻辑，四种输入）：

| 输入 | 新判据输出 | 旧判据输出 |
|---|---|---|
| `https://opencode.ai/zen/v1/models`（活） | ✓ HTTP 200 (alive) | — |
| `https://api.opencode.ai/v1/chat/completions`（旧软 404 端点） | ✗ HTTP 200 (**unusable**) | **✓ 成功（假绿）** |
| `https://nonexistent.invalid.example.test/v1/models`（不可达） | ✗ HTTP 000 | — |
| `https://opencode.ai/zen/v1/definitely-not-a-real-path-xyz`（真 404） | ✗ HTTP 404 | — |

⇒ 新判据**结构上能失败**（3 种死态都判红），旧判据对软 404 永远打 ✓。

⚠️ 实测附注：本机走 fake-IP TUN（`dig opencode.ai` ⇒ `198.18.250.29`），
**首连常掉一次**（首次 curl 得 HTTP 000，紧接着重试即 200）⇒ 探针改为**重试 2 次**再判生死；
单次失败不等于端点不可用，但也不该一律报 ✓。

## 4. 正在改的文件（逐个列；本窗声明清单）

```
neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/provider_catalog.rs
neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/free_catalog.rs
neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/model_pool.rs
neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/discovery.rs
neotrix-core/src/l5_cognition/nt_core_cot_generator.rs
neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/network_diagnostics/classifier.rs
neotrix-core/src/l1_action/nt_io/nt_io_provider/openai/openai.rs
neotrix-core/src/l1_action/nt_io/nt_io_provider/common/factory.rs
neotrix-core/src/l3_embodiment/nt_shield/safety_tools/tor-warmup.sh
neotrix-core/src/l3_embodiment/nt_shield/safety_tools/network-diag.sh
```

**刻意未动**（附理由，避免下个会话重复劳动）：

| 文件 | 不动的理由 |
|---|---|
| `gateway/routing/pricing.rs` | 定价表用 `-free` 后缀通配（`pricing.rs:90`）⇒ **已覆盖** `minimax-m3.1-flash-free`，无需改；且该文件**他窗在改**（git status = M） |
| `l5_cognition/nt_mind/nt_mind/seal_core/model_router.rs` | fallback `deepseek-v4-flash:0731` 属 **llm7** provider；实测 `GET https://api.llm7.io/v1/models`（66 个模型）**仍在列** ⇒ 不是漂移，勿凭感觉换名 |
| `gateway/routing/*`、`gateway/resilience/*`、`bin/nt_crystal_serve.rs` | 他窗 WIP 中（git status = M）⇒ 避让 |
| `catalog/cli_free_source.rs` | 解析 `opencode models` 输出，**动态**取档 ⇒ 天然不漂移 |

## 5. 下一步（按优先级）

1. **P0（待用户决策）**：opencode-zen 匿名推理 403（§3.5）⇒ 要么给仓内免费面配
   `OPENCODE_API_KEY` 走 Console 面，要么在 free pool 层把「匿名 zen」标为「仅发现、不可推理」，
   避免网关反复撞 403（每次 403 都吃掉一次重试预算）。⚠️ 改这一层要动 `gateway/routing/free_providers.rs`
   —— **他窗正在改该文件**，须先确认他窗已收工。
2. **P1**：本窗改动尚未提交（见 §8.2）⇒ 提交后用 `git log -S` 自查归属（AGENTS.md L9）。
3. **P2**：把「免费档漂移」做成**定期体检**（复用 `plugins/scripts/ops/nt_llm_census.py` 的发现路径），
   免得每次靠人工发现 —— 本轮两次漂移（mimo-v2.5-free 2026-08→10、deepseek-v4-flash-free 至今）
   都是「默认模型指向已下架 id」这一类。
4. **P3**：`nt_core_cot_generator` 的默认模型改成 M3.1 后，**未做端到端推理验证**（匿名面 403）⇒
   若要真跑，需在客户端内验证一次。

## 6. 阻塞点

- **匿名 zen 推理 403**（§3.5）：不是本窗能单方面解的（需 key 或客户端内调用）⇒ 已记录 + 注释勘误，未改行为。
- **全量构建被其他窗口排队**：`cargo test -p neotrix --lib`（他窗，PID 77692）+ `desktop-ui` 的
  `cargo test --bin neobot` 同时在跑 ⇒ 本窗 `cargo check` 走 `nt_build_lock.sh` 串行等待。
  ⇒ 验证明细见 §8.3。

## 7. 给接手会话的话

- **主工作树不是可信地面真相**：本窗开工时 `git status` 有 50 处脏文件（`gateway/routing/*`、
  `gateway/resilience/*`、`pricing.rs`、`nt_crystal_serve.rs`、desktop-ui 若干）⇒ 全是**他窗在途**，
  勿把它们算进本窗成果，也勿顺手提交。
- **模型选型结论**已落成仓内目录：默认 `minimax-m3.1-flash-free`（1M ctx），
  `deepseek-v4.1-flash-free`（200K ctx）留作短任务/备份 ⇒ **换回 DS 前先看 §3.1-C 的压缩率**。
- 想复现本窗实测：`python3 plugins/scripts/ops/nt_llm_census.py --by-model`（token 分布）
  + 直接查 `~/.local/share/opencode/opencode.db` 的 `session_message` 表（延迟/错误类型/压缩）。
- ⚠️ **勿再写「端点漂移」**：§3.3 已证伪。匿名免费面 = `opencode.ai/zen/v1`（发现 200、推理 403）。

## 8. 收工自查

### 8.1 worktree 去向

- 本窗**只新建过 1 个** worktree：`.worktrees/probe-m3-20261020`（detached HEAD `44fede1f6`）——
  **仅用于变异探针**（探针必须在主工作树之外，否则会被他窗提交卷走）。
  收尾：`bash plugins/scripts/ops/nt_worktree_gate.sh prune-one .worktrees/probe-m3-20261020 --now`
  ⇒ `[prune-one] removed: /Users/neo/Downloads/neotrix/.worktrees/probe-m3-20261020`（rc=0）。
- 收工时仍在的 worktree **均非本窗所建**（勿动）：
  `/private/tmp/nt_fix75`（detached `767b96b55`）· `.worktrees/d3verify1020`（detached `542bc53de`）·
  `…/opencode/nt_bench_wt`（detached `44fede1f6`）—— 前两者 gate 报告「近 3h 有 .rs 改动 ⇒ 他窗在用」。

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/probe-m3-20261020` | 变异探针（3 条目录棘轮） | 已 `prune-one` 移除（门输出 `removed`） |
| `/private/tmp/nt_fix75` | 他窗 | 不动 |
| `.worktrees/d3verify1020` | 他窗（2 处脏） | 不动 |
| `…/opencode/nt_bench_wt` | 他窗 | 不动 |

- **禁止手删 worktree 目录**（`rm -rf .worktrees/*`）—— 2026-09-28 实测有 850 处
  未提交改动不在任何提交里，手删即永久丢失。必须走 `prune`（内建双闸 + patch 兜底）。
  ⇒ 本窗的探针 worktree 删除前先 `git checkout -- .` 还原为干净态（主树持有权威副本），
  门才放行；**未手删任何目录**。

### 8.2 未提交改动的去向

本窗**全部已提交**（代码提交 `8793d3b88`，含 10 个文件，+278/−31）：

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `catalog/provider_catalog.rs` | zen 条目默认模型/清单/能力画像 + 1 个棘轮单测 | ☑ 已提交 `8793d3b88` |
| `catalog/free_catalog.rs` | 静态回退清单刷新 + `classify_tier` 分隔符修复与 minimax-m3 覆盖 + 2 个单测 | ☑ 已提交 `8793d3b88` |
| `catalog/model_pool.rs` | 云端免费池 zen 条目换现役档 + 1 个单测 | ☑ 已提交 `8793d3b88` |
| `catalog/discovery.rs` | 内置免费模型 id + tier | ☑ 已提交 `8793d3b88` |
| `l5_cognition/nt_core_cot_generator.rs` | CoT 默认模型 + 断言 | ☑ 已提交 `8793d3b88` |
| `nt_shield_stealth_net/.../classifier.rs` | 两条建议文案 + 1 个单测 | ☑ 已提交 `8793d3b88` |
| `nt_io_provider/openai/openai.rs` | 3 处注释勘误（403 实测） | ☑ 已提交 `8793d3b88` |
| `nt_io_provider/common/factory.rs` | 2 处注释勘误（403 实测） | ☑ 已提交 `8793d3b88` |
| `nt_shield/safety_tools/tor-warmup.sh` | 预热探针换真端点 + 判软 404 + 重试 2 次 | ☑ 已提交 `8793d3b88` |
| `nt_shield/safety_tools/network-diag.sh` | 建议文案 | ☑ 已提交 `8793d3b88` |
| 本文件（交接文档）+ `.attest` | 交接记录与宣誓 | ☑ 第二个提交（见下） |

**归属自查**（AGENTS.md L9，`git log -S`）—— 4 个特征串各自**只命中** `8793d3b88`：
`minimax-m3.1-flash-free` · `test_opencode_zen_default_model_is_current_free_model` ·
`models endpoint unusable` · `classify_tier_maps_minimax_m3`
⇒ 无他窗文件被夹带、无他窗改动被卷入（`git show --stat` = 恰 10 个本窗文件）。
**提交对象硬核验**：`git cat-file -t 8793d3b88` ⇒ `commit`（对象真在库里，非幻影提交）。

### 8.3 门状态

- `bash plugins/scripts/ops/nt_mem_gate.sh` ⇒ `mem_gate_rc=0`（avail 272250）——允许起构建。
- `python3 plugins/scripts/ops/nt_lock_audit.py` ⇒ **可疑 0 处**（2026-10-20 实跑，rc=0）。
- `bash -n` 两个改过的 shell 脚本 ⇒ 均 OK。
- `bash plugins/scripts/check-layer-deps.sh --strict` ⇒ **PASS: no layer violations detected**
  （violation sites 0，rc=0）——本窗未改依赖方向。
- `cargo check -p neotrix --lib`（经 `nt_build_lock.sh` 串行）⇒ **Finished dev profile，0 error**。
- 定向单测（本窗 6 条）⇒ **6 passed / 0 failed**。
- 全量 `cargo test -p neotrix --lib`（= `cargo xl`）⇒ **14377 passed / 0 failed / 41 ignored**。
- 变异探针（见 §8.4）⇒ 3 条棘轮**全红**（期望值），探针 worktree 已 `prune-one` 收掉。
- ⚠️ **探针跑完后的那次全量复跑失败了 —— 失败原因是资源，不是代码**：
  2026-10-20 收工时复跑 `cargo test -p neotrix --lib`，与**他窗** `cargo bench --no-run`
  同抢 CPU/内存 ⇒ `sccache: Compile terminated by signal 9`（rustc 被 **OOM killer** 杀）
  ⇒ `error: could not compile 'neotrix' (lib test)`。
  这是 AGENTS.md「⛔ 禁多窗口同时跑 `--all-targets`/`--test` 全量构建」那条硬规的**实证**。
  ⇒ 本文档记录的 `14377 passed / 0 failed` 是**探针前、同一份源码**那次完整跑出的结果
  （源码此后未变：变动的只有 `tor-warmup.sh` 的重试次数与本文件）；
  接手者若要复核，请在**无他窗 cargo** 时复跑 `cargo xl`。
  ⛔ **不要**把这次 signal 9 读成「代码编译不过」—— 定向 6/6 与探针 3 红都证明编译与断言正常。
- 分层门数字**只信干净检出**——本次在主树跑（主树含他窗 39 处脏文件），
  本窗改的 6 个 `.rs` 不涉及跨层引用 ⇒ 该 PASS 只对本窗成立，不作全仓结论。

### 8.4 记录硬核验

- 关键动作当轮硬验，⛔ 不以过程输出为证：改后**重读**了 4 个目录文件的落盘内容（§3.4 逐条对得上）；
  提交后须 `git cat-file -t <hash>` 验对象入库 + `git log -S` 自查归属（AGENTS.md L9）。
- **变异证据**（AGENTS.md「新门必须先证明自己会失败」）：在 detached worktree
  `.worktrees/probe-m3-20261020`（HEAD `44fede1f6`）里把**被断言的值**回退到旧值（单测保留），
  3 条目录棘轮**如期见红**：

  | 探针回退 | 期望 | 实测 |
  |---|---|---|
  | `default_model` → `deepseek-v4-flash-free` | 红 | ✅ 红：「默认模型 `deepseek-v4-flash-free` 不在 2026-10-20 实测的现役免费档内」 |
  | 静态回退清单塞回 `mimo-v2.5-free` | 红 | ✅ 红：「mimo-v2.5-free 已下架，不得留在静态回退清单」 |
  | 云端免费池条目回旧 | 红 | ✅ 红：「云端免费池缺现役档 minimax-m3.1-flash-free」 |

  ⇒ `test result: FAILED. 0 passed; 3 failed`。
- 第 4 条红来自**真实 bug**（非人工探针）：`test_classify_tier_maps_minimax_m3_to_powerful` 首跑即红
  ⇒ 暴露了 §3.6 的分隔符匹配缺陷（已修）。
- **探针未在主工作树停留**（AGENTS.md 硬规）：探针全程在 detached worktree 内，
  收尾 `nt_worktree_gate.sh prune-one .worktrees/probe-m3-20261020 --now` ⇒
  `[prune-one] removed: ...`；主树 `git diff --stat` 始终是 10 文件 +278/−31（与探针前一致）。
- **无 push**：本窗**未执行任何 `git push`**（AGENTS.md 2026-10-20 新硬规：⛔ 禁止向 GitHub 推送源码；
  本窗改动全是 Rust 源码 ⇒ 连 docs 也不能随本次提交推上去）。改动只落**本地分支**
  `feat/multi-agent-absorb-2026-10-08`（该分支 upstream 已按 AGENTS.md 解除，**不可推**）。

### 8.5 非作者读

- 结论段（§3.1）每个数字都标了来源与取数命令；无来源的数字一律标「无证据支撑」（§3.2）。
- §3.3 是**对本窗前一轮报告的证伪**，按纪律**保留原判不删**（AGENTS.md 收工义务④）。
