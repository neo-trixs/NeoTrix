# 实施方案 — 20 源精华压榨执行（2026-10-15）

> 输入：`docs/architecture/ABSORPTION-BATCH16-20-2026-10-15.md`（20 源落账，3 接线 + 17 intake）
> 约束：`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md`（P0 先修裁判；T1-1/T1-3 同名≠同构；D-2 跨域分组；D-5 只落活路径；D-16 最短描述）
> 纪律：NTS-B10 化为已有零新建平行模块 · `#![forbid(unsafe_code)]` · R-P16 回读 · 改 `.rs` 重跑 `nt_lock_audit.py`

status: plan
date: 2026-10-15
owner: 精华压榨执行（承 ABSORPTION-BATCH16-20-2026-10-15）

## 问题
BATCH16-20 落账 20 源（3 接线 + 17 intake），「可落地」与「不可动」混在台账里；
且仓内已有 P0 裁判缺陷（报 PASS 却不可能失败）未清 —— 先修裁判再清理。

## 目标
按「先修裁判」纪律，把 20 源中可执行的压榨成 4 个 Phase（门规 → Burp 归一化 →
脱敏契约 → 总分制裁决 → 落账闭环）；不可执行的给出实体依据。

## 影响面
- 门规（Phase 0）适用全仓新增落地物
- 代码：`l3_embodiment/nt_shield/shield_core/{nt_api_path.rs,mod.rs}`（P1）、
  `shield_core/redaction.rs`（P2，追加）
- 台账：`ABSORPTION-BATCH16-20-2026-10-15.md`、ledger、SIM/ADR（P3/P4）

## 约束
- NTS-B10 零新建平行模块；实现取设计不抄码（Burp/agentplay 均 MIT 源）；
- `#![forbid(unsafe_code)]`；改 `.rs` 重跑 `nt_lock_audit.py`；
- 结构性改动一律不碰（`cargo clean && build ×2` 门槛 + 他窗 WIP 并发）。

## 未决问题
- ⛔ P1 调用链：`http_proxy.rs` 日志分组是否按 path 聚合（否则 pub 工具 + 记 intake）。
- ⛔ P2 接线：`docker.rs:204` 上下文是否语义匹配（不匹配则 helpers + 记 intake）。
- ⛔ P3 总分制是否立（ADR 裁决，GO/NO-GO 都回写 ledger）。

## 改动文件
- P1：`nt_shield/shield_core/nt_api_path.rs`（新）+ `shield_core/mod.rs`
- P2：`nt_shield/shield_core/redaction.rs`（追加，零新文件）
- P4：批次台账 ledger + SIM/ADR 文档
- 逐 Phase 开工前以各「定点」段实测为准，补精确清单。

## 施工顺序
Phase 0（门规）→ P1 → P2 → P3（ADR）→ P4（落账）；每 Phase 出口过验证矩阵。

## 风险
- 接线点不存在时硬接 = 新零读点（兜底已定：诚实降级为 pub 工具 + intake）。
- 阈值类判据写方向性断言 = 6.5.1 `--calibrate` 教训重演（Phase 0 已明文禁）。

## 证据
- 验证矩阵（文末表）：`cargo check -p neotrix --lib` 0 error、目标模块单测全绿、
  `nt_lock_audit.py` 0 可疑、R-P16 回读。
- 本件合规：`bash plugins/scripts/check-agent-config.sh --strict` C4 判绿（2026-10-17 补节）。

## Phase 0 — 门规（P0，不碰结构代码）

新落地方必须自带"变红证据"，否则不合批：
1. 每个新增纯函数配正例 + 反例单测（反例即"门能红"的证据；iFixAi seeded-defect 同构）。
2. 判据变更（如分组键、阈值）配阈值说明，禁方向性断言（沿 6.5.1 `--calibrate` 教训）。
3. 验收：`cargo check -p neotrix --lib` 0 error + 目标模块单测全绿 + `nt_lock_audit.py` 0 可疑。

## Phase 1 — Burp 归一化（P1，约 +60 行，1 新文件）

- **定点**：全仓 `\{id\}|normalize_api|api_path|path_param` 在 shield 内零命中（`nt_shield_sandbox/device.rs:133` 唯一命中是无关 format 串）⇒ 真缺口。
- **落点**：`l3_embodiment/nt_shield/shield_core/nt_api_path.rs`（`nt_` 前缀）+ `shield_core/mod.rs` 注册。
- **语义**（Burp `smart normalization`，MIT，取设计不抄码）：
  `normalize_api_path("/users/123") == "/users/{id}"`；UUID→`{uuid}`；纯数字→`{id}`；静态/CDN/adtech 名单不过滤（只做归一化，不做 noise-filter，保持最小）。
- **活调用链确认**（T-P1-定点）：先读 `http_proxy.rs` 日志分组是否按 path 聚合——是则接调用，否则以 `pub` 工具 + 单测交付并记 intake（诚实降级，不硬接）。
- **防错位**：域=L3 shield 被动分析，层内调用，不跨层；id 拼法走既有 `nt_` 前缀。

## Phase 2 — agentplay 脱敏契约（P2，约 +80 行，零新文件）

- **定点**：`shield_core/redaction.rs`（Redactor，EventBus 落盘前净化 + `docker.rs:204` 日志遮蔽 + L1 `SecretScanner` 抽象）有 secret/PII **无** verb-only shell、无 path-modes（grep 零命中）⇒ 真缺口，强化方向。
- **落点**：同文件追加（零新模块，B10.2）：
  - `redact_shell_verb_only(cmd) -> String`：保留动词，剥参数（agentplay `docs/format.md` verb-only 契约）。
  - `PathMode::{Relative, DirsOnly, Hashed} + apply_path_mode(path, mode)`：relative/dirs_only/hashed 三档。
- **行为中性**：默认路径零改（新函数只增不改旧签名；T1-8"头撒谎"式回归不允许——头注写清 verb-only 是有损的、何时用）。
- **接线**：`docker.rs:204` 日志渲染为候选调用点——先读其上下文，语义匹配才接；不匹配则 helpers + 单测交付，调用点记 intake。

## Phase 3 — iFixAi 总分制裁决（P3，零代码，ADR）

- 前提未满足：我方无总分制（`EvalLoopReport` 只有门限 + 动作），硬套权重=造假值（layer-map 传 0 教训）。
- 动作：写 ADR（MADR + sim-id）：总分制是否立（5 支柱权重 .35/.20/.15×3 + 强制线封顶 60%）；W-1 `EvalJudge` 已为其铺好"评审来源"字段。
- 结论无论 GO/NO-GO 都回写 ledger。

## Phase 4 — 落账闭环（NTS-B10）

- SIM 登记（P1/P2 各一）+ ADR（P3）+ 蓝图回写（D-16 最短描述：新增抽象必须让调用点描述变短）。
- ledger 更新：`ABSORPTION-BATCH16-20` §1 三行改"已接线"+commit 指针；其余 14 intake 保持冻结（到期复 Yoshua，与 T1-7b"test-only"裁决同构）。

## 不做（实体依据）

- ralph completion-promise：`NtSelfIterate::run` 本文件外零生产调用，接上去就是新零读点。
- sniffnet 管线 / text-to-cad / PilotDeck 常驻后台：新能力面，需独立 ADR 立项。
- 批量归并 258 组候选：候选≠结论（§6）。
- 结构性改动：一律不碰（`cargo clean && build ×2` 门槛 + 他窗 WIP 并发）。

## 验证矩阵（每 Phase 出口）

| 门 | 命令 | 通过线 |
|---|---|---|
| 编译 | `cargo check -p neotrix --lib` | 0 error，本文件 0 warning |
| 单测 | `cargo test -p neotrix --lib <模块>` | 全绿，含新增正/反例 |
| 锁审计 | `python3 plugins/scripts/ops/nt_lock_audit.py` | 0 可疑 |
| 回读 | 重读编辑文件 | R-P16 落盘确认 |
| 入 index | `git add` 仅自有 4+N 路径 | 防 `git clean` 误抹 |
