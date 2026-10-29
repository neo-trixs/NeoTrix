# Handoff — LFM2.5-2.6B BF16 落地为真实默认模型 + 存储归位 + 选型钉住（2026-10-28 起，2026-10-29 收尾）

## 1. 会话标识

- 窗口：opencode 会话（主树直做，未开 worktree）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 起点 HEAD `79667169b`；收尾时 HEAD 已被他窗推进到 `f84720930`（本会话未 rebase、未动他窗提交）
- 交接时间：2026-10-29 09:07（`date` 现取）

## 2. 目标（一句话）

用 llama CLI 下载 `DavidAU/LFM2.5-2.6B-Qwen3.8-Turbo-Brilliance-Power-X12-NEO-MAX-GGUF:BF16`，
让它成为 NeoTrix **真正会被拉起的**默认模型（不是只改配置字符串），并把项目资料收进仓内、
把暴露出的选型缺口补上。

## 3. 已完成

### 3.1 下载与完整性

- 通道实测：`llama download -hf <repo>:BF16`（unified CLI 0.3.0 build 10621）可用，
  但单连接约 120KB/s，5.4GB 需约 12 小时；瓶颈是**按连接限速**，不是总带宽。
- 改用 `aria2c -x16 -s16 -k1M -c --file-allocation=none`（16 条全新连接聚合 2.1-3.4MiB/s），
  约 30-50 分钟完成。`--lowest-speed-limit=20K` 下的 `Download aborted` 是主动淘汰慢连接，
  随后自动重试，不是失败；`.aria2` 控制文件即断点。
- 权重落点：`models/lfm25-2.6b-qwen38-tbrilliance/LFM2.5-2.6B-Q3.8-TBrilliance-BF16.gguf`
  （`.gitignore` 的 `models/*` 覆盖，不入库）。
- 完整性：`stat` 实测 `5,403,191,712` B 与 HF API 一致；SHA-256
  `c86cd3c3f4f9fd71699a40d8c09b3e84bd9215c5573cbe54aca037d3d2c341b9`
  与 HF LFS `oid` 逐字节一致。「文件存在」不算验证。

### 3.2 存储归位（项目资料只进项目目录）

原来项目数据被临时放到 `~/Downloads/Neo/` 并留软链。收尾时纠正为：

| 对象 | 最终落点 | 体量 |
|---|---|---|
| 在用权重 + Ling 小模型 | `<repo>/models/` | 5.1G |
| 归档 9B 权重（`qwen3.5-9b-fable`） | `<repo>/.neotrix/archive/models/` | 7.1G |
| gitleaks 扫描器 | `<repo>/.neotrix/provenance/` | 2.8M |
| 真窗探针二进制 | `<repo>/.neotrix/neobot-probe-bin-20261020/` | 58M |
| HF 下载缓存 | 回 `~/.cache/huggingface`（**工具缓存，不是项目数据**） | 5.9G |

- `~/Downloads/Neo` 已完全移除（实测 `ls -d` 不存在）。
- `~/.cache/neotrix`、`~/.cache/neotrix-provenance` 两个软链已删除（软链只是别名，
  不构成归属；且代码里 `~/.cache/neotrix/models` 仅是搜索候选目录之一，不是必须存在）。
- `.gitignore` 新增三条显式忽略（行 390-392）：`/.neotrix/archive/`、
  `/.neotrix/provenance/`、`/.neotrix/neobot-probe-bin-*/`；`git check-ignore -v` 三条全部命中。
- 正典：`docs/architecture/misc/misc/LOCAL-MODEL-STORAGE.md`（新建）。

### 3.3 补能力缺口：配置里的默认模型不参与本地选型

**现象**：`~/.config/neotrix/config.toml` 已写 `default_model = "LFM2.5-...BF16"`，
`neotrix reason` 也能出话，但 `pgrep -fl llama-server` 显示 `-m` 指向 7.1GB 旧 9B 模型；
`models/selection_log.jsonl` 里 `best` 也是旧模型 —— **配置写的默认 ≠ 真正跑的张量**。

**根因**：`select_best_model()` 只有「体积降序 + 质量否决」，`default_model` 只进请求参数。

**修复（同会话接到生产）**：

- `crates/neotrix-neobot/src/nt_llama.rs`：
  - `select_best_model()`（:306）优先级改为：钉住 `NEOTRIX_LLAMA_MODEL` >
    `NEOTRIX_ALLOW_UNVETTED` > 体积序 + 质量否决。
  - 钉住支持模型名（ASCII 大小写不敏感）与直接 `.gguf` 路径；命中 FAIL 模型仍执行但打 WARN；
    未命中回退体积序并打 WARN（显式覆盖要留痕，不静默）。
  - 纯函数可单测：`pinned_model_from`(:451)、`pick_pinned`(:457)、
    `PinResolution`/`resolve_pin`(:464/:472)，测试不碰进程 env。
  - 审计日志新增 `pin` 字段：`log_selection_pinned`(:374)；旧 `log_selection` 签名保留，
    旧格式完全兼容（`pin` 为 None 时不写该字段）。
- `neotrix-core/src/entry/brain.rs`：
  - `ensure_provider_env_from_config()` 内调用 `ensure_llama_pin_from_config(&cfg)`（:263）；
  - 实现（:308）与纯判定 `llama_pin_from_parts`（:323）：仅本地 provider
    （`llamacpp` / `local` / `lm-studio`）生效；环境已显式设置时以环境为准；
    空白值等于未设置。

### 3.4 验证（含活夹具与真实 E2E）

- `cargo test -p neotrix-neobot --lib nt_llama` → **27 passed**（含 3 个新增钉住测试；
  `pin_wins_over_size_order` 是活夹具：候选 7.1GB 排第一，钉住 5.0GB 必须返回 5.0GB，
  去掉钉住调用即变红）。
- `cargo test -p neotrix --bin neotrix llama_pin_` → **2 passed**（主树最终源码，rc=0）。
- `cargo check -p neotrix --bin neotrix` → **0 errors**。
- E2E（主树产物 `target/debug/neotrix`，最终源码重建）：
  - 反向探针：`models/_pin_probe/Fake-Bigger-9B.gguf` 表观 `5,767,168,000` B
    （`du` 实际 16K，稀疏文件），**比真模型大**；
  - `neotrix reason --stage 1 --quiet "Reply with exactly: FINAL-OK"` → rc=0，输出含 `FINAL-OK`；
  - `llama-server` 实际 `-m` = `models/lfm25-2.6b-qwen38-tbrilliance/...BF16.gguf`（PID 51970）；
  - 审计行（`NEOTRIX_SELECTION_LOG_DIR` 捕获）：
    `{"ts":1793235929,"bypass":false,"pin":"LFM2.5-2.6B-Q3.8-TBrilliance-BF16","best":{"name":"LFM2.5-2.6B-Q3.8-TBrilliance-BF16","size_gb":5.03},"vetoed":[]}`
  - 探针已删除（`ls models` 无 `_pin_probe`）。
  - 说明：生产日志 `models/selection_log.jsonl` 末行写入于钉住功能之前，故无 `pin` 字段；
    下一次真实运行会带该字段。E2E 三次跑（隔离树两次、主树一次）结论一致。

### 3.5 顺带修掉的两处编译阻塞

| 文件 | 现象 | 归属 | 处置 |
|---|---|---|---|
| `neotrix-core/src/entry/approval.rs:27` | 从 `l6_meta::nt_approval` 与 `nt_shield` 重复导入 `ApprovalDecision`（E0252），:215 处 `.make_decision(ApprovalDecision{..})` 类型不符（E0574） | **HEAD 既有缺陷**（文件干净，`79667169b` 已提交） | 本会话代修：l6 枚举别名 `EngineDecision`（:27、:303、:304），语义不变 |
| `neotrix-core/src/entry/attention.rs:361` | `assert_eq!(mode.as_str(), name, ...)` 里 `name` 是 `&&str`，E0277 | **他窗未提交新文件**（HEAD 无此文件，`mod.rs` 也是他窗未提交改动） | 本会话为让 bin target 可测，改了一行 `*name`；**不提交**，随他窗提交走，见 §8.6 |

## 4. 正在改的文件（关键，逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_llama.rs` | 钉住 + 审计字段 + 5 个测试；27 测试全过 | 是 |
| `neotrix-core/src/entry/brain.rs` | 配置→钉住接线 + 纯判定 + 2 测试（bin target 验证） | 是 |
| `neotrix-core/src/entry/approval.rs` | 4 行别名修复（HEAD 既有破损伤） | 是 |
| `.gitignore` | 3 条仓内大件忽略 | 是 |
| `docs/architecture/misc/misc/LOCAL-MODEL-STORAGE.md` | 新建存储正典 | 是 |
| `docs/architecture/misc/misc/LOCAL-LLAMA-2026-09-28.md` | 修正失效指针、归档路径、新增钉住段 | 是 |
| `docs/architecture/lessons/LESSONS-2026-10-28-model-default-pin-and-storage.md` | 新建经验档 | 是 |
| 本交接件 | 重写 | 是 |
| `neotrix-core/src/entry/attention.rs` / `entry/mod.rs` | **他窗未提交**，本会话只在他窗文件里落一行测试修复 | 否（不属于本会话） |

## 5. 下一步（按优先级排序）

1. `attention.rs` 所属窗口提交时，注意它已含本会话的一行修复（`:361` 用 `*name`）；
   若该窗已另行修改请以编译结果为准，不要重复改。
2. （可选）上下文档：本模型文件名含 `Q3.8` 但无 `qwen` 前缀 ⇒ `is_qwen_hybrid` 判否 ⇒
   dense 档 `ctx=4096`。要更大上下文需改 `compute_optimal_config` 并补测试。
3. （可选）质量分档：`models/quality_gates.json` 无该模型 verdict，当前 fail-open 放行；
   要参与质量否决需先跑评测登记。
4. （观察）`~/.neotrix/llm_egress.jsonl` 请求 model 字符串仍是 `codestral-latest`
   （既有路由行为；llama-server 忽略该字段，实际权重由本地选型决定）。

## 6. 阻塞点

无。注意：主树含多个他窗未提交改动（`skill_loader.rs`、`l3_embodiment/mod.rs`、
`entry/mod.rs`、`attention.rs`、ci.yml、TODO.yml、neobot 等），它们随时可能让
`cargo check --bin neotrix` 变红；判定归属见 §8.6，不要当成自己的破损。

## 7. 给接手会话的话

- 恢复顺序：先读本文件 → `git status --short` → `git log --oneline -3`（HEAD 会变）。
- 9B 权重现在 `<repo>/.neotrix/archive/models/qwen3.5-9b-fable`（保留未删，可逆）。
  若要让 9B 重新成为默认：`mv` 回 `models/` 并清掉 `NEOTRIX_LLAMA_MODEL`/配置 `default_model`，
  否则钉住仍会选 LFM。
- 8080 上跑着本次 E2E 触发的 llama-server（PID 51970，`-m` 指向新模型，生产 flag 全套）。
  停：`pkill -f 'llama-server -m /Users/neo/Downloads/neotrix/models/lfm25'`。
- 禁止事项：不要提交 `neotrix-core/src/entry/attention.rs` 与 `entry/mod.rs`（他窗）；
  不要 `git add -A`（共享 index）；不要 `git push`（本仓硬规：远端只留介绍内容）。
- 临时验证树 `/private/var/folders/.../opencode/nt-verify-pin` 已在收尾时删除。

## 8. 收工自查

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 实测输出（2026-10-29 09:07）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
[worktree-gate] 主树：163 处未提交 | target 13707M（只报告，不影响退出码）
[worktree-gate]   主树未提交改动不在任何提交里（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（共享 index 下禁 -A）
------------------------------------------------------------
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
gate_rc=0
```

本会话**未新建** worktree。临时验证树（仓外临时目录，非 `.worktrees/`）已删除。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_llama.rs` | 钉住 + 审计 + 测试 | 已提交（见 §8.4 提交号） |
| `neotrix-core/src/entry/brain.rs` | 配置→钉住接线 + 测试 | 已提交 |
| `neotrix-core/src/entry/approval.rs` | HEAD 既有破损代修 | 已提交 |
| `.gitignore` | 3 条忽略规则 | 已提交 |
| `LOCAL-MODEL-STORAGE.md` / `LESSONS-2026-10-28...md` / `LOCAL-LLAMA-2026-09-28.md` / 本件 | 文档 | 已提交 |
| `models/...BF16.gguf`、Ling | 权重 | gitignored，不入库 |
| `~/.config/neotrix/config.toml` | `default_model` | 仓外配置，不入库 |
| `neotrix-core/src/entry/attention.rs:361` | 一行 `*name` 测试修复 | **他窗文件，不提交**（随其提交走） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- `cargo check -p neotrix --bin neotrix`：**0 errors**（2 warnings 属 `nt_task_dag.rs`/`wiki.rs` 既有）
- `cargo test -p neotrix-neobot --lib nt_llama`：**27 passed**
- `cargo test -p neotrix --bin neotrix llama_pin_`：**2 passed**，rc=0
- `python3 plugins/scripts/ops/nt_lock_audit.py`：`可疑 0 处`，rc=0（改 `.rs` 后重跑）
- `bash plugins/scripts/ops/nt-no-star-noise.sh`：rc=0；只报其他文件里既有装饰噪声，本会话新增文档/代码无新增命中
- 门红归属：无本会话引入项

### 8.4 记录硬核验

- 提交号（代码 + 文档，7 文件）：`63339fcdd`。
  硬核验：`git cat-file -t 63339fcdd` → `commit`；
  归属：`git log -S 'NEOTRIX_LLAMA_MODEL' --oneline -1` 与
  `git log -S 'llama_pin_from_parts' --oneline -1` 均指向该提交；
  `git show --name-only` 无 `skill_loader` / `l3_embodiment/mod` / `entry/mod.rs` /
  `entry/attention` / `TODO.yml` / `ci.yml`（他窗文件零夹带）。
- 本件随第二次提交入库（含 `.attest` 旁车）。
- 权重：`stat` 实测 5403191712 B；SHA-256 等于 HF LFS oid（§3.1）。
- 配置：`~/.config/neotrix/config.toml` 重读确认
  `default_model = "LFM2.5-2.6B-Q3.8-TBrilliance-BF16"`；`neotrix config list` 输出一致。
- 代码落盘：`grep -n` 实测 `nt_llama.rs` :306/:374/:451/:457/:464/:472，
  `brain.rs` :263/:308/:323/:119/:137，`approval.rs` :27。
- 文件哈希（本件写作时）：`nt_llama.rs 12b41c9295b0`、`brain.rs bd6bd7b5f508`、
  `approval.rs 4b61609a5dad`。
- 存储：`du -sh models`=5.1G、`.neotrix/archive`=7.1G、`.neotrix/provenance`=2.8M、
  `.neotrix/neobot-probe-bin-20261020`=58M；`ls -d ~/Downloads/Neo` 不存在；
  `ls ~/.cache | grep -i neotrix` 为空。
- E2E：审计行与 `llama-server -m` 见 §3.4（命令可复跑，探针需自建）。
- 时间戳：`date` 现取 2026-10-29 09:07。

### 8.5 非作者读

待接手窗口复核。建议最少抽两条：
① 否证式：`grep -c 'fn resolve_pin' crates/neotrix-neobot/src/nt_llama.rs` 应非 0，
且 `git show <本件提交>:crates/neotrix-neobot/src/nt_llama.rs | grep -c resolve_pin` 同上；
② `git show <本件提交>:.gitignore | grep -c '^/\.neotrix/archive/'` 应为 1。

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据 |
|---|---|---|---|---|
| （待填） | | | | |

### 8.6 破损归属

- **HEAD 既有**：`entry/approval.rs` 重复导入 `ApprovalDecision`（E0252/E0574）。
  判据：`git archive HEAD` 干净检出里复现；文件 `git status` 为空、改动时间早于本会话 2 小时。
  ⇒ 本会话代修，已在 §3.5 标注；台账层面「为什么这种破损能进 HEAD」属机制缺口，
  与本条分开记。
- **他窗未提交**：`entry/mod.rs` + `entry/attention.rs`（HEAD 无这两个文件的 attention 部分），
  `skill_loader.rs` 的 `ResolvedSkill.stack`、`l3_embodiment/mod.rs` 的 `nt_agent_pool`、
  未跟踪的 `nt_generator/nt_generative.rs`。主树一度因此完全编不过。
  ⇒ 验证方法：`git archive HEAD` 到临时树，覆盖自己改的文件，再**逐个说明**补入验证必需的外部文件
  （本次补了上述 4 个），在临时副本里做最小修补（`approval.rs` 别名）后编译；
  结论明确限定为「补了这些外部文件之后得到的绿」，不冒充主树绿。
- 本会话最终在主树复跑：`cargo check --bin neotrix` 0 error、
  `cargo test --bin neotrix llama_pin_` 2 passed（此时他窗已补齐其 WIP）。
