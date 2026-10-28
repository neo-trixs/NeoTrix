# Handoff — LFM2.5-2.6B BF16 下载并设为 NeoTrix 默认模型（2026-10-28）

## 1. 会话标识

- 窗口：opencode 会话（主树直做，未开 worktree）
- 分支：`feat/multi-agent-absorb-2026-10-08`（HEAD `79667169b`）
- 交接时间：2026-10-28 17:14

## 2. 目标（一句话）

用 llama CLI 下载 `DavidAU/LFM2.5-2.6B-Qwen3.8-Turbo-Brilliance-Power-X12-NEO-MAX-GGUF:BF16`，
并作为 NeoTrix 默认模型（生产路径可用）。

## 3. 已完成

- 下载通道实测：`llama download -hf <repo>:BF16`（unified CLI 0.3.0 build 10621）可用，
  但单连接仅约 120KB/s，5.4GB 需约 12 小时。暂停后重新验证：16 条全新连接聚合 3.45MB/s
  （单连接约 100-220KB/s，瓶颈是按连接限速）。
- 改用 `aria2c -x16 -s16 -k1M -c --file-allocation=none` 续传式下载，平均约 2.5MiB/s，
  约 50 分钟完成；期间用 `--lowest-speed-limit=20K` 自动淘汰慢连接（日志里 12 条
  `Too slow` 即该阈值的预期行为，非失败）。
- 权重落点：`models/lfm25-2.6b-qwen38-tbrilliance/LFM2.5-2.6B-Q3.8-TBrilliance-BF16.gguf`
  （`.gitignore:41 models/*` 覆盖，不入库）。
- 字节校验：大小 5,403,191,712 B 与 HF API 一致；SHA-256
  `c86cd3c3f4f9fd71699a40d8c09b3e84bd9215c5573cbe54aca037d3d2c341b9`
  与 HF LFS oid 逐字节一致。
- 配置：`~/.config/neotrix/config.toml` 的 `default_model` 由
  `Agents-A1-4B-kimi-Preview-heretic-IQ4_NL` 改为 `LFM2.5-2.6B-Q3.8-TBrilliance-BF16`
  （`provider = "llamacpp"`、`custom_endpoint = http://127.0.0.1:8080/v1` 不动）。
- 关键冲突与处置（用户批准）：`~/.cache/neotrix/models/qwen3.5-9b-fable/`（7.1GB）
  在 `select_best_model()` 体积降序规则下永远压过新模型；代码里没有本地模型显式钉住机制
  （`config.default_model` 不参与 llama 自动选型）。已把 9B 迁移到
  `~/Downloads/Neo/neotrix-archive/models/qwen3.5-9b-fable`（保留未删，可逆）。
  `~/.cache/neotrix/models/` 余下 `Ling-3.0-tiny...Q4_K_M.gguf`（26MB）小于新模型。

## 4. 正在改的文件（关键，逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `models/lfm25-2.6b-qwen38-tbrilliance/LFM2.5-2.6B-Q3.8-TBrilliance-BF16.gguf` | 已落盘、SHA-256 已核 | 不提交（gitignored 权重） |
| `~/.config/neotrix/config.toml`（仓外） | 已改 `default_model` 并重读验证 | 不适用（仓外） |

无 `.rs`/脚本改动。

## 5. 下一步（按优先级排序）

1. （可选）如需更大上下文：`is_qwen_hybrid` 只认文件名含 `qwen3.5/3.8` 等，
   LFM2.5 文件名含 `Q3.8` 但无 `qwen` 前缀，故走 dense 档 `ctx=4096`。扩展识别
   需改 `crates/neotrix-neobot/src/nt_llama.rs::compute_optimal_config` 并补测试（本会话未做）。
2. （可选）质量分档：`models/quality_gates.json` 无该模型 verdict，当前 fail-open 放行；
   若要参与质量否决，需跑 `nt_e4_longctx` 等评测后登记。
3. 观察项：`~/.neotrix/llm_egress.jsonl` 中请求 model 字符串仍是 `codestral-latest`
   （既有路由行为 `resolve_default_model_sync` 取候选链首个；llama-server 忽略模型名，
   实际权重仍是本地新模型）。这是既有行为，不是本次引入。

## 6. 阻塞点

无。

## 7. 给接手会话的话

- 9B 权重在 `~/Downloads/Neo/neotrix-archive/models/qwen3.5-9b-fable`（保留未删）。
  恢复 9B 为默认：`mv` 回 `~/.cache/neotrix/models/` 即可（会自动重新压过新模型）。
- 当前主树有他窗未提交 WIP（`git status` 可见 ci.yml / capability_registry.json /
  TODO.yml / neobot.rs / lib.rs 等），本会话未触碰这些文件。
- 当前 8080 上运行着本次 E2E 触发的 llama-server（`-m` 指向新模型，生产 flag 全套）。
  需要停：`pkill -f 'llama-server -m /Users/neo/Downloads/neotrix/models/lfm25'`。

## 8. 收工自查

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
[worktree-gate] 主树：148 处未提交 | target 10879M（只报告，不影响退出码）
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
exit=0
```

本会话未新建 worktree。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 无（本会话无仓库内代码/文档改动，除本交接件） | — | 本交接件随本次提交入库 |
| `models/...BF16.gguf` | 新权重 | gitignored，不入库（按 LOCAL-LLAMA 口径） |
| `~/.config/neotrix/config.toml` | default_model | 仓外配置，不入库 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：0
- 未跑 cargo：本会话无 `.rs` 改动，未引入编译面变化
- 门红：无本会话引入项；主树 148 处未提交属他窗 WIP

### 8.4 记录硬核验

- 权重：`ls -la` 实测 5403191712 B；`shasum -a 256` 实测等于 LFS oid（见 §3）
- 配置：编辑后重读 `~/.config/neotrix/config.toml` 确认 `default_model` 已落盘；
  `./target/debug/neotrix config list` 输出 `default_model  LFM2.5-2.6B-Q3.8-TBrilliance-BF16`
- 选型：`models/selection_log.jsonl` 末行
  `{"ts":1793178769,...,"best":{"name":"LFM2.5-2.6B-Q3.8-TBrilliance-BF16","size_gb":5.03},"vetoed":[]}`
- 生产进程：`pgrep -fl llama-server` 实测 `-m` 指向新权重、ctx 4096、`--jinja`、
  `--reasoning off`、`--no-prefill-assistant`、`-fa 1`、`-ctk/-ctv q4_0`、`--load-mode mlock`
- 接口：`curl /v1/models` 返回新权重路径；`/v1/chat/completions` 直测返回 `OK`
- 端到端：`./target/debug/neotrix reason --stage 1` 触发 auto_start 并出话；
  `~/.neotrix/llm_egress.jsonl` 记录 `provider=llama-cpp/default`
- 时间戳：`date` 现取 2026-10-28 17:14

### 8.5 非作者读

待接手窗口复核（本件无提交号类硬断言；§3 的 SHA/大小可按文内命令复跑）。

### 8.6 破损归属

本会话未改源码，不涉及编译破损归属。
