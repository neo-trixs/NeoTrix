# LESSONS 2026-10-28 — 默认模型钉住、下载通道、缓存归属

> 场景：用 `llama` 下载 `DavidAU/LFM2.5-2.6B-Qwen3.8-Turbo-Brilliance-Power-X12-NEO-MAX-GGUF:BF16`
> 并设为 NeoTrix 默认模型。过程中暴露一个能力缺口（配置默认不参与本地选型）、
> 两个工具行为（下载限速、缓存清理卡锁）、一条纪律（项目数据归属）。

## 1. 「配置写的默认」不等于「真正跑的默认」

**现象**：`~/.config/neotrix/config.toml` 已写 `default_model = "LFM2.5-...BF16"`，
`neotrix reason` 端到端也能出话，但 `pgrep -fl llama-server` 显示 `-m` 指向
`~/.cache/neotrix/models/qwen3.5-9b-fable/Qwen3.5-9B-...Q5_K_M.gguf`（7.1GB 旧模型）。

**根因**：`select_best_model()` 只做「体积降序 + 质量否决」，
`default_model` 当时只进请求参数、**不参与本地权重选型**。
所以机器上只要有更大的 GGUF，配置就被静默压过，且没有任何告警。

**修复**（同会话接线到生产）：

- `crates/neotrix-neobot/src/nt_llama.rs`：新增 `NEOTRIX_LLAMA_MODEL` 钉住。
  优先级：钉住 > `NEOTRIX_ALLOW_UNVETTED` > 体积序 + 否决。
  钉住支持模型名（大小写不敏感）与直接 `.gguf` 路径；未命中回退体积序并打 WARN；
  钉住命中 FAIL 模型时仍执行但打 WARN（显式覆盖要留痕）。
- `neotrix-core/src/entry/brain.rs`：`ensure_provider_env_from_config()` 在本地
  provider 下把 `config.default_model` 翻译成 `NEOTRIX_LLAMA_MODEL`；
  环境已显式设置时不覆盖。
- 审计：`models/selection_log.jsonl` 增加 `pin` 字段，可回查「按什么选的」。

**判据**（不只是"改完能跑"）：

- `pin_wins_over_size_order` 是活夹具：候选里 7.1GB 排第一，钉住 5.0GB 必须返回 5.0GB。
- `pin_resolves_path_form_and_misses` 锁住路径形态与"未命中也必须返回未命中"。
- `llama_pin_respects_boundaries` 锁住：远程 provider 不写、环境优先、空白不钉。

## 2. 下载通道：单连接限速，瓶颈在连接数

实测（本机，2026-10-28，HF CDN）：

| 通道 | 实测速度 | 5.4GB 预计 |
|---|---|---|
| `llama download -hf ...:BF16` | 约 120 KB/s | 约 12 小时 |
| 直连 curl 单连接 | 100–220 KB/s | 同上量级 |
| 7897 代理单连接 | 约 105 KB/s | 无改善 |
| hf-mirror 单连接/4 连接 | 与直连同量级 | 无优势 |
| aria2c `-x16 -s16` | 2.1–3.4 MiB/s | 约 30–50 分钟 |

两个操作性发现：

1. **瓶颈是按连接限速，不是总带宽**：16 条全新连接聚合 3.45MB/s；
   同一进程跑久后老化连接只有约 1.4MB/s，重启下载器（保留 `.aria2` 控制文件）
   能立刻回到 2.5MiB/s 以上。
2. **`aria2` 的 `.aria2` 控制文件就是断点**：`-c` 续传时只有控制文件与目标文件
   同时存在才有效；删除目标文件会重新开始。
3. **慢连接淘汰日志不是失败**：`--lowest-speed-limit=20K` 下 12 条
   `Download aborted` 属于主动淘汰，随后自动重试。

**完整性判据**：HF 的 LFS `oid` 就是文件 SHA-256。本次
`size = 5,403,191,712 B` 与 API 一致，`shasum -a 256` = `c86cd3c3...c341b9`
与 oid 逐字节一致。只看"文件存在"不算验证。

## 3. `uv cache clean` 会静默等锁

`uv cache clean` 连续两次超时（180s / 300s），无任何输出。原因：
本会话的 `fetch` MCP 进程（`uvx mcp-server-fetch`）正从 `~/.cache/uv/archive-v0`
运行，清理在等目录锁。

**判据**：判断一个缓存"是否可再生、能否删"之前，先看有没有活进程正在用它：
`pgrep -fl uv` / `lsof +D ~/.cache/<x>`。删不掉的缓存不一定是权限问题，
可能是它正在被当前会话自己使用。

## 4. 缓存归属：工具缓存不搬，项目数据搬进仓

当天先按"统一放到 `~/Downloads/Neo/`"把 `~/.cache/{neotrix,neotrix-provenance,huggingface}`
搬走并留软链；随后按"项目资料只进项目目录"纠正：

| 对象 | 最终落点 | 判据 |
|---|---|---|
| HF 缓存 5.9G | 回 `~/.cache/huggingface` | 第三方工具按标准路径解析，不是项目数据 |
| 归档 9B 权重 7.1G | `<repo>/.neotrix/archive/models/` | 项目资产、可逆保留、不参与选型 |
| 探针二进制 58M | `<repo>/.neotrix/neobot-probe-bin-20261020/` | 本机构建产物 |
| gitleaks 2.8M | `<repo>/.neotrix/provenance/` | 安全扫描器 |
| Ling 小模型 26M | `<repo>/models/` | 可被选型发现 |

详细路径与忽略规则见 `LOCAL-MODEL-STORAGE.md`。

## 5. 验证方法：先确认 target 集合，再谈"编译过了"

本次差点报错结论两次：

1. `cargo check -p neotrix --lib` 从未编译 `entry/brain.rs` ——
   `entry` 只在 `main.rs` 里 `mod entry;`，属于 **bin target**。
   所以"lib 没有我的文件诊断"不能证明 brain.rs 编译过。
   正确入口是 `cargo check -p neotrix --bin neotrix`。
2. 主树当时不可编译，原因是**别窗**的改动：`skill_loader.rs` 给 `ResolvedSkill`
   加了 `stack` 字段但初始器未补；`approval.rs` 从两个模块重复导入
   `ApprovalDecision`。这两种错误在 `git status` 里都表现为 `M`/`??`，
   与我的改动无关，但会让"主树绿"变成不可得。

隔离验证的做法（可复用）：`git archive HEAD` 解到临时目录，覆盖自己改的文件，
再把**验证所必需的外部文件**逐个说明地补进去（本次：`nt_generative.rs` 未跟踪、
`l3_embodiment/mod.rs` 与 `skill_loader.rs` 的他窗 WIP），最后在临时副本里
做最小修补（本次：给 `approval.rs` 的 l6 枚举起别名）。结论必须写清：
"这个绿是补了哪些外部文件之后得到的"，否则等于伪造。

## 6. 边界与未做

- 本模型文件名含 `Q3.8` 但无 `qwen` 前缀，`is_qwen_hybrid` 判否 ⇒ 走 dense 档
  `ctx=4096`。要更大上下文需改 `compute_optimal_config` 并补测试（未做）。
- `models/quality_gates.json` 里没有该模型 verdict，当前 fail-open 放行；
  要参与质量否决需先跑评测登记（未做）。
- `~/.neotrix/llm_egress.jsonl` 里请求的 model 字符串仍是 `codestral-latest`
  （既有路由行为，llama-server 忽略该字段），实际权重由本地选型决定。
