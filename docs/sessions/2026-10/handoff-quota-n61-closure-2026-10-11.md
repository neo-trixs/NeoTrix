# 交接：N6.1 额度链路闭环 · 2026-10-11

> 承接请先读 `docs/sessions/HANDOFF-TEMPLATE.md`；本窗口**已完成**项与**待拍板**项见 §3。
> ⚠️ 本窗口主树**同时有另一窗口在活跃写码**（见 §8.2），接手前务必先看那张表。

## 1. 本窗做了什么（全部已提交，67 笔）

### 1.1 N6.1 额度链路（本次主线，三段）

| 段 | 内容 | 提交 |
|---|---|---|
| **前置件** | `window_kind` 扩出 `minute`；`quota_used_vs_limit` 对 `minute` **按需从 ledger 现算**（`ledger_sum_since`），**不入** `quota_windows` 快照表 | `284df7b32` |
| **P1 探针修缺** | 连接端口 + Anthropic 头两个致命缺陷 | `1c71ec209` |
| **P2 转录** | 新表 `quota_observations`，provider 报告与人工预算**彻底分表** | `6c1ae9100` |

### 1.2 其余结项

- `quota_windows` `(window_kind,window_start)` 索引 + 出表查询**分两路走索引** —— `5309f0d56`
- `ChatMessage` 读行改**按列名**，消除「不报错的错位」失败形态 —— `79555d132`
- S-5 防误删注释订正：去掉已漂移行号，改按符号名引用 —— `b985d7611`
- axum 口径结项（**早已落地**，TODO 陈旧）—— `2543ea194`
- PWA P0 清单交付 —— `2543ea194`

## 2. ⭐ 本次最有价值的判断：**推翻了自己上一轮的方案**

原设想「`x-ratelimit-*` → `limit_in`/`limit_out`」**方向就是错的**。

`quota_limits` 三列是 `limit_in`(输入token) / `limit_out`(输出token) / `limit_cost_usd`，而 provider 报的是 **rpm** 与 **tpm（输入输出合计）**：

1. **请求数**在 schema 里**无处安放**
2. **合并 token** 填进 `limit_in` = 把「合计」说成「输入」—— 比填进 daily 更隐蔽，因为 **数字量级看起来是对的**，不会触发直觉警觉

⇒ 正解是**转录进独立表 `quota_observations`，不折算**。列名即头名，逐字对应；
`reset_raw` 保留 provider 原始写法（OpenAI 相对秒 / Anthropic RFC3339），**不归一**
—— 归一需判断「相对谁」，那是独立的口径决策。

出表两行并列，结构上就分得开：

```
── 速率限制（provider 报告 · 原样转录，未折算成预算）──
── 预算（人工声明 · quota set）──
```

## 3. 待拍板（本窗**不代劳**，需主人一句话）

| 事项 | 状态 | 卡在哪 |
|---|---|---|
| **PWA 排期** | P0 清单已交付 `docs/architecture/P0-PWA-READONLY-SNAPSHOT-2026-10-11.md` | 缺口是**鉴权**不是接口：`nt_io_web` 全无 auth，而 `/api/agent/start`、`/api/sessions` 写面同站暴露。接 PWA 前必须先上设备访问密钥 |
| **`nt_smoke.sh` 整体跑** | 已查清前提 | 它测的 `neobot-desktop` **已迁出本仓**（仓外 `~/Downloads/Neo/neobot` 才有）。跑它 = 跨仓重 Tauri 构建，撞「一个 cargo 构建者 + 内存门」纪律 |
| **`deliver_result` 零调用** | 正确处置 = **不动** | TODO:1163 自注「worker 池计划的未来基础，**不删**」。这是设计决策不是 bug |

## 4. 复核（接手者请勿照抄数字，自己重跑）

```bash
cargo test -p neotrix --lib              # 本窗末次实测 13258 passed / 0 failed
cargo test -p neotrix-neobot --lib       # 本窗末次实测  732 passed / 0 failed
bash scripts/check-layer-deps.sh --strict   # violation sites 0, baseline 0
./target/debug/neotrix guard --strict       # rc=0
python3 scripts/ops/nt_lock_audit.py neotrix-core/src crates/neotrix-neobot/src   # 可疑 0
```

### 关键测试（改动若破坏这些，说明改错了方向）

- `probe_transcribes_into_observations_but_never_touches_limits` —— **分表不变量的命门**。
  转录写观察后 `quota_limits` 必须仍为空。谁改谁炸。
- `fetch_head_connects_on_non_default_port_and_sees_quota_headers` —— 真开监听、真连、真读回执。
  退回坏 connect 会 FAILED（`http_status=0`），已实证。
- `minute_window_is_rate_limit_and_needs_no_snapshot` —— 不跑快照也必须报真实已用。
- `summary_explicitly_denies_the_no_limit_claim` —— 「没信号」≠「没上限」，出表必须显式否认。

## 5. ⛔ 本窗踩过的坑（接手者请直接读结论）

| 坑 | 教训 |
|---|---|
| **`edit` 工具报告成功但未落盘** | schema 首次写入丢失，3 个测试红。**R-P16 编辑后必须重读验证落盘** |
| **SQL 注释里放 `"41s"`** | 内层双引号**提前截断 Rust 字符串字面量**，4 个编译错。字符串字面量内禁裸引号 |
| **`rg` 报文件不存在但文件存在** | 本会话**第二次**踩。文件存在性判断不得只用 `rg`（L7），用 `grep -rln` |
| **只建索引 ≠ 索引被用** | `WHERE (?1 IS NULL OR window_kind=?1)` 让 SQLite 用不上索引。靠 `EXPLAIN QUERY PLAN` 才发现。**绿色 ≠ 有效** |
| **测试全绿但功能不可用** | 探针此前只测了字符串切分，**从未走到 connect** ⇒ 连接 bug 测不出来 |

## 8. 收工自查

### 8.1 worktree 去向

```
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
.neotrix/.worktrees/evo      | d524e2786 | HEAD | 0 | 83M | 0M | no
.neotrix/.worktrees/merge-b  | a15fe15cf | HEAD | 0 | 66M | 0M | no
.neotrix/.worktrees/nt-v2    | 6b57fe08b | HEAD | 0 | 81M | 0M | no
[worktree-gate] ℹ️  **主树**：14 处未提交 | target 5172M（**只报告，不影响退出码**）
[worktree-gate] worktree=3 个 | 合计 230M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
```

- 本会话**新建**的 worktree：**无**。本窗全程只在主树工作，故无 `prune` 动作。
- 上表 3 个为**先前窗口遗留**，虽干净且近 3h 无活动（形式上可 prune），
  但非本窗所建，且**主树当前有他窗活跃写码** ⇒ ⛔ **未动，留给归属窗口处置**。
- 未手删任何目录（R-DISK + AGENTS.md §1：手删即永久丢失）。

### 8.2 未提交改动的去向

**本窗结束时主树有 14 处未提交，全部不是我的**（我改动的文件已全部提交）：

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/lib.rs` | 他窗 WIP | ☑ **非本窗**，留给归属窗口 |
| `crates/neotrix-neobot/src/nt_agent.rs` | 他窗 WIP (+45) | ☑ **非本窗**，留给归属窗口 |
| `crates/neotrix-neobot/src/nt_mcp_bridge.rs` | 他窗 WIP (+16) | ☑ **非本窗**，留给归属窗口 |
| `crates/neotrix-neobot/src/nt_plugins.rs` | 他窗 WIP (**+329**) | ☑ **非本窗**，留给归属窗口 |
| `crates/neotrix-neobot/src/nt_surface.rs` | 他窗 WIP (+8) | ☑ **非本窗**，留给归属窗口 |
| `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs` | 他窗 WIP (**+391**) | ☑ **非本窗**，留给归属窗口 |
| `crates/neotrix-neobot/src/nt_contract_registry.rs` | 他窗新建 | ☑ **非本窗** |
| `crates/neotrix-neobot/src/nt_dispatch_spine.rs` | 他窗新建 | ☑ **非本窗** |
| `docs/architecture/NTH-ARCHITECTURE-2026-10-11.md` | 他窗新建 | ☑ **非本窗** |
| `LaurentMazare-ocaml-torch/`、`huggingface-transformers/`、`langchain-ai-langchain/`、`sonos-tract/` | 他窗 clone 的源码 | ☑ **非本窗**，⚠️ 见下 |
| `main.go` | 来源不明的 5 行 Go hello-world | ☑ 全程未动（**不擅自删**，无归属前不得处理） |

> ⚠️ **四个 clone 目录值得注意**：本仓方法论要求**零克隆取源**（吸收规则），
> 而这四个是**真实 clone**。是否违规由归属窗口判定，本窗未介入、未删除。

**验证我的文件确无残留**：`git status --porcelain` 过滤
`nt_store/mod.rs|nt_store_quota|nt_quota_probe|bin/neobot.rs|TODO.md` ⇒ **零命中**。

### 8.3 门状态

- `nt_worktree_gate.sh check` 的 exit code：**0**（无本窗责任项；主树 14 处脏为他窗）
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：☑ **是**（每次提交前均跑）
- 门红情况：**无**。layer `violation sites 0 / baseline 0`、`guard rc=0`、
  `lock-audit 可疑 0`、`crystal plugins rc=0`。
- 本窗曾出现一次 `neotrix`/`neotrix-neobot` **各挂 1 且不可复现**
  （随后 `neotrix ×2`、`neotrix-neobot ×3` 全绿）⇒ 按 `LESSONS-2026-10-08` L3
  记为**并发中间态**，未据此改码。若接手者复现，须先查是否并发。
