# ABSORPTION-AGENTLOG-2026-10-29 — agentlog（跨 agent 会话日志读取）机制熔炼

> 批次：2026-10-29（本窗）。入参形态 = **URL-only**（NTS-B10.1：零克隆，未把外部代码搬进仓）。
> 触发：用户 2026-10-29 给出 <https://github.com/Ryheff24/agentlog>。
> 熔炼去向：`nt-neocode-rules::nt_neocode_rollout`（新模块）＋ `neocode` CLI 的导入面（修两处实测缺陷）。

## 源锚定表

| 项 | 值 |
|---|---|
| 仓库 | `Ryheff24/agentlog` |
| 描述 | CLI that lets coding agents search and read other agents' session logs and transcripts (Claude Code, Codex, Copilot CLI). Read-only, no network, pure Go. |
| commit SHA（main HEAD，2026-10-29 `git ls-remote` 现查） | `1cd0e544f7208570de1206b8657befa3c9279abc`（HEAD 与 `refs/heads/main` 一致） |
| LICENSE | **Apache-2.0**（GitHub API `license.spdx_id`=Apache-2.0；以 raw 为准的同源核对见复核步） |
| 实读文件（raw.githubusercontent.com） | `README.md`（243 行）、`DESIGN.md`（195 行，逐节读）、`docs/reference.md`（片段） |
| 语言/依赖 | Go，零外部依赖（与本仓 Rust 实现无代码交集 ⇒ 只可能吸收机制） |

## 为什么值得吸收（先搜再造：本仓已有 = 半件）

本仓 2026-10-12 从 `dsh-TUI` 熔炼出 `nt_neocode_source`，**只认 Claude Code 行形状**。
`AgentKind::Codex` 有默认存储根但**没有 Codex 解析器** ⇒ 2026-10-29 本机实测两个真缺陷：

1. **绿色的空**：把真 rollout（本机 `~/.codex/sessions/2026/10/29/rollout-…jsonl`）喂旧解析器
   ⇒ `turns_from_jsonl` 得 **0 轮、全行静默 `Skipped`**（先以 characterization 测取证，再动代码）。
2. **发现面看不见**：`store_depth(Codex)=0` 只扫根目录，实测 `~/.codex/sessions` 根下
   **0 个文件**、7 份 rollout 全在第 4 层（`YYYY/MM/DD/`，244MB）⇒ `migrate --agent codex`
   在任何装有 Codex 的机器上都报「未发现可导入对话」。

agentlog 的设计正是冲着这两类失败去的（「The worst failure is the silent one」）。

## 证据/引文（逐机制：上游锚点 ⇒ 我方落点 file:line）

**引文纪律**：以下为章节名/原句要点（英文原文在 `/tmp/agentlog_design.md` 实读副本，本仓不留存）；⛔ 无代码复制。

1. **「格式漂移绝不静默」**（DESIGN.md §`Formats change every day`：
   “It has to degrade when that happens, never break and never go silent… The worst failure is the silent one”；
   “every view says when records couldn't be read”）
   - 落点（漂移账）：crates/nt-neocode-rules/src/nt_neocode_rollout.rs:88 —— `RolloutReport{unrecognized, malformed}`，未知形状**留键名+最早行号**（聚合不刷屏）。
   - 落点（空档旗标）：crates/nt-neocode-rules/src/nt_neocode_rollout.rs:320 —— `turns_from_rollout()` 产出 `is_empty_transcript()`（0 轮+有行 ⇒ 必须能被问出来）。
   - 落点（呈现层披露）：neotrix-core/src/bin/nt_neocode.rs:1564 —— `ReadDoc{transcript, rollout}` + `drift_note()`；neotrix-core/src/bin/nt_neocode.rs:1583 —— `read_transcript(kind, …)` 按 agent 分派解析器。
2. **「按形状读未知记录」**（DESIGN.md §`Formats change every day`：“A record this build can't place still becomes an event, read by its shape”）
   - 落点：crates/nt-neocode-rules/src/nt_neocode_rollout.rs:71 —— `RolloutOutcome` 四闭合态：`Turn / Batch / Bookkeeping / Unrecognized`（⛔ 无「其他」黑洞；已知簿记与读不懂**分家**）。
3. **「迁移要么结构完整要么明确报错」**（上游同文档的 doctor 思路 + 本仓既有 dsh-TUI 不变量合并）
   - 落点：crates/nt-neocode-rules/src/nt_neocode_rollout.rs:352 —— `guard_non_empty()`：0 轮必给原因（「读不懂」vs「纯簿记须人工确认」）。
   - 落点：neotrix-core/src/bin/nt_neocode.rs:1614 —— `validate_doc()`：**按 agent 分方向的配对判据**。
     Codex 侧「有 call 无 result」是上游真实事实（本机一份文件实测 10,186 call ↔ 10,184 result，
     同档 80 条 `turn_aborted`）⇒ 只披露；「有 result 无 call」才是缺陷（实测 0 例）⇒ 拦。
     Claude 侧沿用 `validate_turns` 双向闭合，**不改其语义**。
   - 落点：crates/nt-neocode-rules/src/nt_neocode_rollout.rs:384 —— `pairing_health()`（方向化配对计数，供上面消费）。
4. **没有照搬的部分（如实记账，防「吸收了其实没用的东西」）**
   - `One share of the machine`（限半核、封顶 4）：agentlog 的读者是**人手敲的 CLI**，扫描 2GB 需要并行纪律；
     本落点是 `&str -> Vec<Turn>` 纯函数（由已在资源门内的调用方驱动）⇒ **不落地**，避免造无人消费的配置面。
   - `~/.config/agentlog/types.json` 免重编译类型登记：属呈现/运营层扩展，本仓暂无消费者 ⇒ 不落地（留待真有需求）。
   - `--images` / CPU claims / runs.jsonl 观测：与本落点（导入面）无关，不吸收。

**我方独有、超出上游的修正**（上游文档没有这条判据，本仓实测得出）：
- 幂等键必须用**文件名**而非「文件里首个 thread UUID」：本机实测存在
  `rollout-<日期>-<uuidA>_<uuidB>.jsonl`（母档续接子档 ⇒ 一文件两 thread id）。取首个 UUID 当键
  会让续接档与母档撞同一幂等键 ⇒ import-map 判「已导入」而**静默少一档会话**。
  落点：neotrix-core/src/bin/nt_neocode.rs:1440（`collect_rollouts` 用 `strip_known_ext(&name)`）。
- `cwd` 必须取 `session_meta.payload.cwd`，⛔ 不能填文件所在目录：Codex 的目录是**日期树**
  （`…/2026-10-29/`），沿用通用收集器的 `cwd=dir` 会把日期目录当真工作目录导进去。
  落点：neotrix-core/src/bin/nt_neocode.rs:1484（`rollout_cwd`，只读文件头 8 行，取不到 ⇒ `None`）。

## 接线证据（R-P79：导出≠接入 ⇒ 给消费点）

- `lib.rs:105` `pub mod nt_neocode_rollout;` + `lib.rs:195-198` re-export ⇒ **生产消费者**：
  neotrix-core/src/bin/nt_neocode.rs:1583 `read_transcript()`（被 `cmd_migrate_list` :1677 与 `cmd_migrate` :1707 调用）。
- 单测：`cargo test -p nt-neocode-rules --lib` = **526 passed**，其中 `nt_neocode_rollout::tests` 8 条
  （真机形状夹具 5 + 漂移/坏行/guard 3 + `real_machine_rollout_parses_cleanly` 真机回归：
  本机 `HOME` 下取前三份 rollout 必须①非空对话轨②0 坏行③配对缺口 ≤1% 且方向正确）。
- 变异证据（新判据能失败）：`single_group_structures_are_not_envelopes`（同日另一吸收）同批做过；
  本模块的对应钉子是 `unknown_shape_is_counted_not_silently_skipped` —— 把 `Unrecognized`
  退化成 `Bookkeeping` 即红（静默漂移的复发路径被封）。

## NOT-CODE / 边界

- 上游 598KB Go 代码：**零行复制**（连伪码都没搬；本模块全部由本机真数据形状自写）。
- 上游许可 Apache-2.0 ⇒ 机制吸收合规；署名以本档 + 模块头承担（`nt_neocode_rollout.rs` 文件头写明源与章节锚点）。
- `.jsonl.zst` 压缩档（上游 reference：Codex 约一周后压缩 rollout）：本机实测 **0 份 zst** ⇒
  本次只接 `.jsonl`，**未实现** zst 读取；缺口如实挂这里，⛔ 不假装支持。信号：`~/.codex/sessions` 出现 `*.zst`。
- `is_index_like` 的跳过表沿用（rollout 命名已强过滤：`rollout-*.jsonl`）。

## 复核步骤（任何人可重放）

```bash
curl -s https://api.github.com/repos/Ryheff24/agentlog | jq '.license.spdx_id, .default_branch'
curl -sI https://raw.githubusercontent.com/Ryheff24/agentlog/main/LICENSE | head -1   # 200
rg -n "unrecognized|is_empty_transcript" crates/nt-neocode-rules/src/nt_neocode_rollout.rs
rg -n "collect_rollouts|rollout_cwd|validate_doc" neotrix-core/src/bin/nt_neocode.rs
cargo test -p nt-neocode-rules --lib          # 526 passed（含真机回归；CI 无 ~/.codex 时该条自动跳过并如实打印）
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py
```
