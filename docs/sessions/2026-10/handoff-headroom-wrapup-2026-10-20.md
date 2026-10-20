# 交接：Headroom 上下文压缩收尾（2026-10-20）

> 本窗收尾交接。后续请在**新对话**统一处理 §2 的未完成任务。
> ⛔ **禁止 push 到 GitHub**（用户 2026-10-20 明确指示）；本交接只做本地提交。

## 0. 一句话状态

Headroom 压缩层已吸收、接到网关与对话主路径、提交并通过主树全量验证；
**仅 feature 门未跑完（本窗主动中止，非失败）**，另有 3 项已知未做。
当前 HEAD（收尾时）`8777ff7f2`，本窗提交 `492eea3c7` 是其祖先。

## 1. 已完成与可复跑证据

### 1.1 提交

- `492eea3c7 feat(egress): 吸收 headroom 上下文压缩 — 网关与对话主路径统一出口压缩`
- 11 files，+1849 / −37；`git show --name-only 492eea3c7` 全为本轮文件；
  `git log -S 'nt_context_shrink' --all` **唯一命中本提交**。
- 不含、也未触碰他窗 WIP：`.neotrix/capability_registry.json`、`TODO.yml`、
  `crates/neotrix-neobot/**`、`desktop-ui/**`、gateway routing 等。
- **未 push**。

### 1.2 接线

| 路径 | 落点 | 行为 |
|---|---|---|
| 网关非流式 | `gateway/execution.rs::call_provider_traced` | `egress_privacy_guard` → 插件 `pre_request` → `shrink_request_with_stats` → provider |
| 网关流式 | `gateway/execution.rs::call_provider_stream` | 隐私闸 → 压缩 → `stream_complete` |
| 对话主路径 | `nt_io_neocodex/provider.rs::to_llm_provider` | 返回 `ShrinkProvider`；`prepare` 先隐私闸再压缩 |
| 出口账 | `gateway/types.rs::CallEvent.shrink` + `observability.rs` | JSONL 五键：`shrink_kind/messages/original_chars/kept_chars/saved_chars` |
| 报表 | `plugins/scripts/ops/nt_egress_report.py` | `context shrink:` 聚合；旧行无键按「未上报」 |
| 能力图 | `.neotrix/capability_overrides.json` | 节点 `nt_io_provider::context_shrink`，`c1unittest` |
| 经验 | cycle 253 / `sess_headroom_20261020a` | 6 条（含源码守卫缺陷条目） |

### 1.3 实测（照抄即可复跑）

- 干净检出 `c49f961aa` + 本轮 6 个 Rust 文件，独立 target：
  - `cargo check -p neotrix --lib`：**Finished 6m 26s，rc=0**
  - `cargo test -p neotrix --lib nt_context_shrink -- --test-threads=1`：
    **15 passed / 0 failed**，rc=0（编译 13m 45s，运行 0.09s）
  - `cargo test -p neotrix --lib egress -- --test-threads=1`：
    **69 passed / 0 failed**，rc=0；含
    `test_egress_event_line_carries_shrink_stats`。
    ⚠️ 过滤词 `egress` 同时命中 `regression`，69 不是出口账专属条数。
- 主树（HEAD 含他窗 WIP，但已编译通过）：
  - `cargo check -p neotrix --lib`：**rc=0**（3m 58s）
  - `cargo test -p neotrix --lib`（cwd `neotrix-core/`，build lock）：
    **14369 passed / 0 failed / 41 ignored**，rc=0，65.89s
  - `cargo check --all-targets -p neotrix`：**rc=0**（2m 17s）
- overlay 真探针（临时副本，禁止指向主树）：
  `get nt_io_provider::context_shrink` **rc=0**；`provides` 两项；
  metadata 含 `source_code_skip` / `call_provider_traced`；327 nodes。
- 经验：`absorb` 6 条 → `query --session-id` **6 match** →
  `route-verify` **0 ghost / 177 routes**。
- 静态门：`nt_lock_audit.py` **0 处可疑**；`check-layer-deps.sh --strict`
  **PASS 0 违规**；`check-naming.sh` advisory **1526 < baseline 1530**；
  `nt_egress_report.py --selftest` **PASS**；`py_compile` rc=0；
  `check-capability-scripts.sh` **PASS**；`git diff --check` rc=0。

## 2. 未完成任务（新对话逐项收口）

> **TODO 状态（2026-10-20 收尾）**：以下 5 条已写入 `TODO.yml`（工作树），
> id 前缀 `headroom-`；`python3 plugins/scripts/ops/nt_molt.py --check` 实测
> **22 条在账、0 违规**。⚠️ 该文件同时含**他窗 3 条未提交 WIP**
> （trade-ecommerce / trade-web-launch / orphan-dir-gate），按共享工作树纪律
> **本窗未提交 `TODO.yml`**（`--only` 会连带他窗 hunk）。新对话接手时先
> `git diff TODO.yml` 确认归属；他窗提交后，这 5 条会一并入库。

### P0-1 feature 门（未跑完，**不是失败**）

- 本窗启动 `bash plugins/scripts/check-feature-gates.sh --quick` 后，
  卡在 `--features desktop` 编译约 20+ 分钟（机器有多窗口 cargo 并发），
  收尾时 **SIGKILL 主动中止**；日志：
  `/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_shrink_feature_gates.log`
- 该日志只有 `desktop` 一行，**没有 `FEATURE_GATES_RC`** ⇒ 不得写成通过。
- 复跑：

  ```sh
  cd /Users/neo/Downloads/neotrix
  export CARGO_INCREMENTAL=0 RUSTC_WRAPPER= CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true
  bash plugins/scripts/ops/nt_build_lock.sh --strict --timeout 2400 -- \
    bash plugins/scripts/check-feature-gates.sh --quick
  echo "rc=$?"
  ```

- 判据：脚本最终 rc=0。`--list` 实测 **7** 个非默认 feature：
  `desktop gateway-http ios-bridge onnx sandbox simd-vsa wecom-channel`
  （AGENTS 的「8 个」是旧快照，勿照抄）。
- stale 锁：SIGKILL 后 `/var/folders/.../T/nt-heavy-lock` 仍在，
  `--status` 会报占用；`try_acquire` 会 `reap_if_stale` 自动回收，
  **不要手删**。若确需确认：`cat .../nt-heavy-lock/pid` 后 `kill -0 <pid>`。
- 若失败：先在**干净检出**（HEAD + 本轮提交）复跑，区分他窗 WIP 与本轮改动；
  主树 20 个 `neotrix-core` WIP + desktop-ui/neobot 均非本轮。

### P0-2 对话主路径的出口账仍缺

- 现状：`ShrinkProvider` 不持有 `CallEvent` observer；JSONL 压缩字段目前
  **只覆盖 `GatewayV2` 路径**。agent 路径压缩生效但**不记账**。
- 设计约束：不能把每次 `react_loop` 误算成一次 provider 调用；
  需要把 agent 的 `WireEvent`/observer 传入装饰器，并确定归属口径。
- 落点：`gateway/nt_context_shrink.rs::ShrinkProvider` +
  `nt_io_neocodex/agent/*`（先 grep `WireEvent`/`observer` 现查，勿凭印象）。
- 判据：agent 路径至少产生一条带 `shrink_*` 的出口账，且旧行报表不误报。

### P0-3 真实流量验证

- 本环境没有 NeoTrix gateway 真实出口流量，**无法测真实节省率与 retrieve 需求**。
- 有流量时：默认开启（`NEOTRIX_CONTEXT_SHRINK` 不设即开），跑一轮后检查
  `~/.neotrix/llm_egress.jsonl` 的 `shrink_*` 五键，
  再跑 `python3 plugins/scripts/ops/nt_egress_report.py`。
- 关闭对照：`NEOTRIX_CONTEXT_SHRINK=0`；阈值：
  `NEOTRIX_CONTEXT_SHRINK_MIN_CHARS`（默认 4096，下限 512）。

### P1-4 `retrieve` / `stored_entries` 无生产调用方

- `shrink_content` 写入 `ShrinkStore`，但自动取回未接线；marker 只带 `id=`。
- 选择：A) 注入模型可调 `neotrix_retrieve` 工具；B) 明确保留为诊断能力。
- ⛔ 不要因为「无调用方」删 `ShrinkStore`/`retrieve`（测试覆盖 LRU/TTL，
  且这是压缩能力的一部分）。

### P1-5 持久化（可选）

- 当前仅进程内存储：128 条 / 30 min 空闲 TTL / 8× 绝对上限 / 单条 4 MiB /
  总量 64 MiB；重启失效。需要跨重启再讨论 sqlite（注意 `#![forbid(unsafe_code)]`）。

### P1-6 naming baseline 可收紧（非本轮）

- `check-naming.sh` 实测 1526 < baseline 1530；脚本提示可在**干净检出**上
  下调 `scripts/naming-baseline.txt`。主树含他窗 WIP，本轮**未动**。

### 有意不吸收（勿当缺陷重开）

- CodeCompressor / Kompress 模型、CacheAligner。
- 意识路由 `CAPABILITY_ROUTES` 加压缩关键词（节点无执行器，会造幽灵任务）。
- 进程级 `register_node`（会把每次请求算一次调用）。

## 3. 禁止事项（新对话必须遵守）

1. ⛔ **不 push**（用户明确指示）。
2. ⛔ 不 `git add -A` / `git commit -a`：主树有他窗 WIP。
3. ⛔ 不碰：`.neotrix/capability_registry.json`、`TODO.yml`、
   `crates/neotrix-neobot/**`、`desktop-ui/**`、`gateway/{necessity,routing,resilience}/**`
   的他窗改动（以 `git status` 现查为准）。
4. ⛔ 不同时跑全量构建；先拿 `nt_build_lock.sh`。
5. ⛔ 不把 feature 门写成「通过」——本窗是**中止**。
6. 改 `.rs` 后重跑 `nt_lock_audit.py`；改交接后重跑
   `nt_handoff_attest.py stamp`。

## 4. 收尾环境

- HEAD：`8777ff7f2`（他窗 docs 提交）；`492eea3c7` 仍是祖先。
- 本窗验证 worktree `nt_shrink_verify` 与独立 target **已删除**；
  本窗未留下 worktree。
- 主树 WIP（只读，勿动）：`neotrix-core` 20 文件（trade/crystal/sandbox/
  routing/necessity/resilience 等）、`desktop-ui` 15、`crates` 7、`docs` 3、
  `config` 1、`TODO.yml`、`.neotrix` 1。
- 后台 feature 门进程已 SIGKILL；build lock 目录残留，下次 acquire 自动回收。
- `TODO.yml`：工作树 22 条（他窗 3 + 本窗 5），HEAD 仍 14 条；本窗**未提交**，
  原因见 §2 提示。`nt_molt --check` rc=0。
- 本交接与吸收账的文档尾巴由收尾提交入库；提交后用
  `git log -S 'handoff-headroom-wrapup'` 核对归属。

## 5. 关键文件

| 文件 | 角色 |
|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs` | 压缩核心 + 15 单测 + `ShrinkProvider` |
| `gateway/execution.rs` | `call_provider_traced` / `call_provider_stream` / `fire_event(shrink)` |
| `gateway/types.rs` | `CallEvent.shrink` |
| `gateway/observability.rs` | JSONL 五键 + 出口账单测 |
| `nt_io_neocodex/provider.rs` | 对话主路径装饰器 |
| `plugins/scripts/ops/nt_egress_report.py` | 报表聚合 + selftest |
| `.neotrix/capability_overrides.json` | 能力图 overlay 节点 |
| `docs/architecture/ABSORPTION-HEADROOM-2026-10-20.md` | 吸收账 + 复跑入口 |
| `docs/sessions/2026-10/handoff-llm-usage-stream-2026-10-19.md` | 本轮详细 §12 |

## 6. 交接自查

- [x] 本轮代码已提交，`git log -S` 归属唯一。
- [x] 主树全量 lib / `--all-targets` 实测 rc=0。
- [x] 定向 15/15、出口账单测、overlay 探针、经验 6 条均实测。
- [x] feature 门**未完成**已如实标注，未写通过。
- [x] 5 条后续任务已写入 `TODO.yml`（工作树），`nt_molt --check` 22 条 OK；
      因他窗 WIP 未提交，原因与接手方式见 §2。
- [x] 验证 worktree/target 已回收；未 push。
- [ ] 新对话：feature 门复跑（P0-1）。
- [ ] 新对话：agent 路径出口账（P0-2）。
- [ ] 新对话：真实流量验证（P0-3）。
