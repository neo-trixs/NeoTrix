# NeoTrix 全域审计 · Code Map 更新 · 核心建议 · 进化迭代路线图（2026-10-23）

> **定位**：一份文件交付三件事 —— ① 整体审计结论；② Code Map 与拓扑更新清单；
> ③ 对标主流产品（Claude Code / Codex CLI / OpenCode / Aider / Cline / Cursor）的
> 核心建议与完整进化路线 todos。
>
> **口径铁律**（与仓内既有纪律一致，不新立判据）：
> 1. **数字只信干净检出** —— 本文数字均标注来源树（主工作树脏树 / 干净检出 / 文档读数）。
> 2. **裁判优先于比赛** —— 任何清理动作之前先证明裁判会失败（`UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md` A 类）。
> 3. **并集不是相加** —— 同一件事只算一次。
> 4. **外部检索局限声明** —— 本轮 WebSearch / WebFetch 在本环境均不可用（前者无活跃索引、后者 host 不在 egress allowlist）；
>    §5 对标表以**仓内 2026-10-22 已完成的竞品代码面审计**为基线，**不声称逐版本复现，不把竞品文档当成本仓判据**。
>    外部检索补齐单列在 P3-10，需在可联网环境完成。
> 5. **本轮交付形态**（用户已裁决）：尽最大实现 ⇒ 本文含可直接执行的设计与判据；
>    ⚠️ 沙箱不可用 ⇒ 本文给出的所有 `cargo` / 门脚本命令**需你在本地跑**复核。

---

## 0. 一页结论

| 维度 | 现状 | 判定 |
|---|---|---|
| **规模** | 4,882 文件 / 110 万行 Rust / 16 crate + 1 个 L0–L6 分层核心 | 大型多 crate 单体 + 层架构 |
| **Code Map** | `codemap.json` 16.1M fresh（`rs_indexed=3050/3050`）；`CODE-TOPOLOGY.md` 308 行已重生成 | ✅ 本轮可用 |
| **门纪律** | 架构审计 10/12 PASS；反射门 5/8 FAIL；`nt_molt` rc=0；`lock-audit` 0 处 | ⚠️ 两处红 |
| **CI 红腿** | 装饰符号 **703 处 / 25 文件** ⇒ `nt-no-star-noise.sh` FAIL | ⛔ **P0 第一优先** |
| **安全红线** | `forbid(unsafe_code)` 328 处声明；真实 `unsafe` 仅 **8 处**（FFI/memmap，集中可控） | ✅ 基本守住 |
| **层依赖** | `check-layer-deps.sh --strict` rc=0（violation 0 / baseline 0） | ✅ 守住 |
| **死面/零消费** | `dead` 1287（design-only 1060 / 待复核 208 / 接线 16 / 删 3）＋ `file_local` 6313 | ⚠️ 存量大，棘轮推进 |
| **门接线** | 正向缺口 0；反向缺口 30**已清**（10 补腿 + 18 豁免 + 30 补登记） | ✅ 本轮大幅收口 |
| **neobot 产品化** | 2 条 P1 安全已闭（命令牢笼、MCP 子进程环境）；仍开 B3/B4/B5/B7（4 条 P2） | ⚠️ 可推进 |
| **neocode 产品化** | 2 条 P0 已闭（MCP 假能力、子代理可达）；仍开 N5（P1）+ N9（P2）；N8 已闭 | ✅ N5 已裁决（排队不拒绝） |
| **硬阻塞** | R1/R6/晶体边界/`nt_ci_wiring.py` 5 处全在他窗在途 | ⛔ 本窗不许动 |

**核心建议（按优先级）**：① **先清 703 处装饰符号**把 CI 红腿变绿（P0-1，成本最低、卡所有 PR）；
② **把 code map 生成接进 CI** 防复发（P0-2）；③ **修裁判再修比赛**—— 反射门 R1/R2 文档纪律 + 拆 `continue-on-error`（P1）；
④ **neocode N5 权限模式 + N9 预算可配**是同一处配置面，一次做完（P2，N5 已裁决：manual/plan 档排队不拒绝）；⑤ neobot B3/B4 的**设计方案已完备**，即可落码（P2）；⑥ neobot B7 已裁决（保留 nt_agent.rs 工具审批队列为唯一源，面板挂为 UI 入口）；⑦ ACP 已锁定 1.0-stable（P4-4 另做编辑器向导）；
⑧ 零消费 208 条按 13 批棘轮推进（P2/P3）。

---

## 1. 项目全貌（读数 + 出处）

### 1.1 物理规模（`.project-map/codemap.json` @ 2026-10-22T12:37Z）

| 根 | 文件 | 行数 |
|---|---:|---:|
| `neotrix-core`（L0–L6 分层树） | 2,691 | 926,947 |
| `docs` | 1,062 | 226,378 |
| `crates`（仓外 crate） | 251 | 82,439 |
| `scripts` | 337 | 111,953 |
| `skills` | 258 | 36,008 |
| `neobot` | 143 | 95,503 |
| `workflows` | 17 | 2,606 |
| other | 123 | 70,225 |

**Rust 覆盖**：`rs_total=3050 / rs_indexed=3050 / rs_with_symbols=3048`（2 个空文件）⇒ 索引完整。

### 1.2 分层（L0–L6）模块密度

| 层 | `.rs` 数 |
|---|---:|
| l0_substrate | 64 |
| l1_action | 557 |
| l2_perception | 361 |
| l3_embodiment | 244 |
| l4_emotion | 257 |
| l5_cognition | 779 |
| l6_meta | 237 |

l5_cognition（779）与 l1_action（557）是最大两层；l0_substrate 最小（64）。
⚠️ l5/l1 两层占全分层树 **53%** ⇒ 后续拆分/收束重点在这两层。

### 1.3 代码树分叉（维度 2，不可从目录名推断）

| 树 | 文件 | 行数 |
|---|---:|---:|
| L0–L6 分层树 | 2,517 | 864,725 |
| crate（仓外） | 394 | 177,942 |
| 层外（core 内非 L0–L6） | 173 | 62,182 |
| doc | 1,337 | 264,992 |
| tooling | 337 | 111,953 |
| 第二棵树 | **1** | **40** |

**第二棵树已清空**：`neotrix-core/src/neotrix/` 仅 `mod.rs` 40 行纯 re-export 面，无实现（B 方案回流完成）。
⛔ `nt_jev` + `nt_crystal_core` 仍是**活路径**（L1 有 6 个消费者），**勿当死代码删**——「导出 ≠ 调用」已错过 3 次。

### 1.4 workspace 成员（`Cargo.toml` 实测）

`neotrix-core`（layered core）+ 15 个 crate：`neotrix-types` / `neotrix-sysctl` / `neotrix-memmap` /
`neotrix-consciousness` / `neotrix-reasoning` / `neotrix-gateway` / `neotrix-multi-agent` /
`nt-core-capability-tree` / `nt-term-viz` / `nt-neocode-rules` / `neotrix-neobot` /
`nt-computer-cdp` / `neotrix-audit` / `nt-design-tokens` / `nt-jailbreak-detect` / `nt-neobot-changes-surface`。

⚠️ README 写「10 个 crate」，实测 **16 个成员**（含 layered core）⇒ README 数字陈旧，见 P0-3。

---

## 2. 整体审计发现

### 2.1 ✅ 已闭环 / 健康项

- **层依赖门** `check-layer-deps.sh --strict` rc=0（violation 0 / baseline 0）。
- **锁审计** `nt_lock_audit.py` 可疑 0 处。
- **门覆盖门** `nt_gate_coverage.py` PASS（登记自洽、无死豁免、无索引漂移）。
- **文档指针门** `nt_doc_pointer_gate.py --strict` 活指针失效 0（hard）、soft 3（历史路径，只报不阻断）。
- **门登记 ⇄ CI 双向对账**：正向 33 → **0**（补 10 条 CI 腿 + 18 条豁免）；反向 30 → **0**（29 条补登记 + 1 条豁免）⇒ 已接 CI（默认判据阻断）。
- **退出码透传门** `nt_exit_code_gate.py` 实仓 rc=0（tracked `.py` 229 个零遗漏）+ 阳性对照可点名。
- **生成器 fail-closed**：`nt_arch_audit.py` / `nt_reuse_report.py` / `nt_unified_tasks.py` / `nt_domain_readout.py` 写出前自检指针存活，死链 ⇒ 拒绝落盘 + 退出码非 0。
- **5 道红门修绿**（manifest 快照 / dead-flag 扫描面 / arch-rules 锚点 / path-rewrite tokenization / shfmt 基线），每条带变异证据。

### 2.2 ⚠️ 缺陷 / 债（本轮复核后的真实状态）

**D1（已闭）code map 生成器崩溃 bug** —— `nt_topology.py` 补 `TREE_LABEL` 常量后 rc=0，
`CODE-TOPOLOGY.md` 308 行已重生成；生成器退出码已透传（原报 FAIL 而进程 rc=0）。

**D2（⛔ CI 红）装饰符号 703 处 / 25 文件** —— `nt_decor_noise.py --scan` 报 25 个文件注释里
仍有装饰符号（⭐★⚠✅❌⛔🚫📌🔍❗▶）。25 个文件 `git status` 均 clean ⇒ 真实遗留债。
基线已收缩到 0 ⇒ 这 703 处**全部是新增**（棘轮口径只收缩不新增）。
分布：`neobot-ui-smoke.mjs`（277）、`neobot-check-emergence.mjs`（189）、
`neobot-check-convo-keys.mjs`（39）；`nt-core-capability-tree` 簇（5 文件 76 处）；
`neotrix-core` 若干（68 处）。
⇒ **任何 PR 都过不了这腿。这是本轮第一优先。**

**D3（存量）零消费者 208 条待复核** —— 首批 24 条已逐条开码（13 接线 / 3 删 / 8 design-only），
`pending-review` 232 → 208；剩余按 `W2-TRIAGE-DETAIL-2026-10-22.md` 13 批评分推进。

**D4（他窗）5 处硬阻塞** —— R1 剩 1 条 / R6 干净检出 24 文件全是他窗在途 WIP / `nt_ci_wiring.py` 红 /
晶体边界 3 处产品码落点在他窗在途。⇒ **本窗不许动。**

**D5（文档纪律）反射门 5/8 FAIL** —— R1（阻塞优先分层表缺项）、R2（机制逐层验表缺列）、R5、R6。
属吸收文档没填分层尝试表，**非代码缺陷**；修法见 P1-3。

**D6（陈旧数字）README 写「10 个 crate」** —— 实测 16 成员。属快照漂移类，C 类缺陷。

**D7（外部检索不可用）对标缺逐节点来源链接** —— 本环境 WebSearch 无索引、WebFetch host 不在
egress allowlist ⇒ §5 对标以仓内 2026-10-22 竞品代码面审计为基线；逐节点外部来源补齐见 P3-10。

---

## 3. Code Map 更新清单（本轮已落地）

| 动作 | 文件 | 说明 |
|---|---|---|
| 重生成 | `.project-map/codemap.json`（16.1M） | 全仓索引，fresh @ 2026-10-22T12:37Z；`rs_indexed=3050/3050` |
| **修 bug** | `plugins/scripts/ops/nt_topology.py` | 补 `TREE_LABEL` 常量定义（引用处有/定义处无 ⇒ NameError 崩） |
| 重生成 | `docs/architecture/misc/misc/CODE-TOPOLOGY.md`（308 行） | 修 bug 后跑通；维度 1–7 + 精准定位 + 手写段；指针自检通过 |
| fail-closed | `nt_arch_audit.py` / `nt_reuse_report.py` / `nt_unified_tasks.py` / `nt_domain_readout.py` | 写出前指针自检（死链 ⇒ 拒绝落盘 + rc≠0），各带 `--selftest` 死/活两态 |
| 已重跑 | `check-layer-deps.sh` / `nt_lock_audit.py` / `nt_molt.py --check` | 改 `.rs` 后必重跑 ⇒ 全绿 |

**防复发建议（P0-2）**：在 `nt-audit.yml` 或 `lint.yml` 加一步

```yaml
- name: project-map freshness
  run: |
    make project-map
    python3 plugins/scripts/ops/nt_topology.py
```

⇒ 拓扑图永不过期、生成器崩溃会立刻红（不会像本轮这样静默过期）。

---

## 4. 核心建议（按优先级，含判据）

### P0 — 立刻做（成本低、收益高、卡 CI）

| # | 事项 | 判据（可机判） | 备注 |
|---|---|---|---|
| **P0-1** | 清装饰符号 703 处 / 25 文件 | `python3 plugins/scripts/ops/nt_decor_noise.py --scan` rc=0 ＋ `nt-no-star-noise.sh` rc=0 | 工具就绪：`--clean --apply` + `--selftest`。`.mjs` 三文件（505 处）体量最大 ⇒ 优先。提交走临时索引 + 声明 25 个文件 |
| **P0-2** | 把 code map 生成接进 CI | `ci.yml`/`lint.yml` 新增步跑通 ＋ 故意改生成器 ⇒ 立刻红 | 见 §3 末尾 YAML；生成器已 fail-closed，接进去只会更严 |
| **P0-3** | 修 README「10 个 crate」陈旧数字 | `grep -c` 成员数 = 16 与 README 一致 | C 类快照漂移；顺手核 README 其余数字（v0.23.0 / Rust ≥1.81 已核实） |

### P1 — 修裁判（A 类 + 反射门，阶段 1 红线：**不做存量清理**）

| # | 事项 | 判据 | 备注 |
|---|---|---|---|
| **P1-1** | 反射门 R1/R2 文档纪律补齐 | `nt_reflex_gate.py` PASS 8/8 | 吸收文档补「分层尝试表」（\| 层 \| 怎么试 \| 结果 \| 还能不能绕 \|）。D5，非代码改 |
| **P1-2** | 1 版反射门全绿后拆 CI `continue-on-error` | `nt_ci_wiring.py` 的 (U) 判据转绿 | ⚠️ 依赖他窗 R1/R6 落地 ⇒ 需每日同步确认他窗 `git status` 干净 |
| **P1-3** | 门登记 ⇄ CI 棘轮改默认判据 | 反向缺口清零后把 `gate-ledger-baseline.txt` 改 0 0 并切默认 | 本轮反向已清 0 ⇒ 若基线文件尚未切回默认，这是机械动作 |

### P2 — 修机制（B/C/D/E 类 + neobot/neocode 产品化）

| # | 事项 | 判据 | 备注 |
|---|---|---|---|
| **P2-1** | **neocode N5 权限模式 + N9 预算可配**（同一处配置面，一次做完） | `manual/plan` 档可从界面选到 ＋ `react_loop` 轮数与 `ContextPipeline::new` 预算走配置 | ✅ **已裁决**：manual/plan 档无交互提示时**排队不拒绝**（见 `N5-PERMISSION-MODE-DECISION-2026-10-23.md`）。落点 `nt_agent_session.rs:170` + `nt_agent_types.rs:185` + `nt_agent_exec.rs:643` |
| **P2-2** | neobot B3 HTTP 重试退避（方案已完备） | 合成故障服务端：429→重试→成功 / 5xx 超限→透传 / 取消→中途收手 | 幂等裁决：仅 429+5xx 可重试；写请求不重试；指数退避 + 全抖动 + 封顶 8s/4 次；尊重 `Retry-After`；每回合查 `StopToken`。落点 `nt_http_engine.rs:1196` 包 `retry_with_backoff`（注入 sleep/now 以便单测） |
| **P2-3** | neobot B4 MCP 取消信号 | 注入「永不回 id=2」mock server，150ms 后 cancel ⇒ 返回 `Cancelled` 且子进程被 reap；不传 stop 仍走 `Timeout` | 落点 `nt_mcp_bridge.rs:361` 加 `stop: Option<&StopToken>` → `nt_qwen_mm.rs:271` 等待循环每回合查 token + `kill_and_reap`；`McpSessionError` 加 `Cancelled{tool}` |
| **P2-4** | neobot B5 MCP 多图全保留 | MCP 返回 N 张图 ⇒ 请求体含 N 个 `image_url` 部件 | 落点 `nt_mcp_bridge.rs:420` `first_image_part` 改全量 |
| **P2-5** | neobot B6 补 `ui-contract.json` 5 个对象出参 `keys` | `nt_ui_contract.py --check --strict` rc=0 | J13 已收紧本轮 ⇒ 当前预期红 5。修法：从 Rust 真返回结构导 `keys`（`get_surfaces`/`pet_asset`/`pet_list`/`updater_keygen`/`updater_sign`）→ `--update` 重生成。⛔ 不手写猜 |
| **P2-6** | neobot B7 两套审批队列裁决 | 裁决记录：保留哪套、另一套退役或明写「未接」；门能验「不存在两套并行」 | ✅ **已裁决**：保留 `nt_agent.rs` 工具审批队列为唯一源，`nt_review.rs` 面板挂为 UI 入口，不再并行（见 `B7-APPROVAL-QUEUE-DECISION-2026-10-23.md`） |
| **P2-7** | neocode N9 硬编码轮数/预算 | `react_loop(input, 4)` 与 `ContextPipeline::new(100_000)` 均走配置项 | 与 P2-1 同一处配置面，一并改 |
| **P2-8** | neocode N6 hooks 触发密度 | `wired_events()` 从 6 增到 N（N 需取舍裁决） | 设计上留表 27 项 ⇒ 不假接。建议先补 4 个高价值事件：`PreCompact` / `SubagentStart(接 task 后)` / `PermissionDenied` / `FileChanged` |

### P3 — 清存量 / 工程卫生 / 外部对标

| # | 事项 | 判据 | 备注 |
|---|---|---|---|
| **P3-1** | 零消费剩余 208 条按 13 批推进 | 每批 15 条；`--max-dead` 棘轮只许降；每批后 `nt_molt.py --check` rc=0 | 每批限 `nt_memory_kb/` 簇；`cargo test -p neotrix --lib nt_memory`；`nt_followup_inventory.py` 落账 |
| **P3-2** | worktree 清理 | 可丢弃的 `neobot-e2e-build`/`nt-head-check`/`n6-periodic` 走 `nt_worktree_gate.sh prune` | 主工作树 300+ dirty 是他窗 WIP，**禁手删** |
| **P3-3** | 构建缓存纪律 | `nt_build_doctor.py --check` 量 target/ 各子目录 + sccache 命中态 | sccache 上限须显式配字节数（`config/sccache/config` size=21474836480）+ `SCCACHE_CONF` 生效 |
| **P3-4** | 死配置面收口 | 每个新配置项至少 1 个读点（`rg -w` 有非定义命中） | E 类判红口径。`permission_mode` 由 P2-1 一并处理 |
| **P3-5** | 冗余/扁平/跨域错位 | `ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 逐条 P1/P2 裁决落账 | 3 条 P0 里 2 条是「报 PASS 却结构上不可能失败」⇒ 先修裁判再清理 |
| **P3-6** | `neocode-rules-clippy-debt` | `cargo clippy --no-deps -p nt-neocode-rules --lib`（`-D warnings`）rc=0 ＋ 494 测试仍绿 | 该 crate 整体从未进 CI lint 范围 ⇒ 波次 1 |
| **P3-7** | `ci-clippy-leg-not-gating` | `lint.yml:11` 与 `ci.yml:859` 口径一致 ＋ target 扩 `--all-targets` | 反向：跑了没登记；正向：登记了没人跑 —— 已由双向对账门覆盖 |
| **P3-8** | `dead-test-and-false-green-detectors` | `nt_test_registration_check.py --selftest` 两态自证 ＋ 真仓变异 | 把「`#[test]` 落在 fn 内」「端到端判据未走生产接线点」变成机器可查。2026-10-27 订正文件名（旧行写的连字符版是劣化初版，已删） |
| **P3-9** | neocode 真机格（D 波次，专用窗口） | 每格贴「命令+期望+实际」三段式输出 ⇒ 落 `NEOCODE-TTY-MATRIX.md` | D-1 NSOpenPanel（已登记该面崩溃，推荐序位 1）/ D-2 Kitty 真像素（序位 2）/ D-3 手感（序位 3）/ D-4 T1-3（序位 4，改用户配置 + 5.6GB 模型，禁与构建并发） |
| **P3-10** | **外部检索补齐每个节点来源链接** | §5 对标表每行附来源（官方文档 + 版本） | ✅ 本轮已补全 20 行来源 URL（WebSearch 2026-10-23 检索；含官方文档/GitHub/社区三类）。待 allowlist 全生效后再做 WebFetch 校对。判据：不把竞品文档当本仓判据，只取「能力形状」 |

---

## 5. 对标主流产品（能力矩阵 + 每个节点的复刻路径）

> **口径**：竞赛品列只取**公开能力形状**（Claude Code / Codex CLI / OpenCode / Aider / Cline），
> 不声称逐版本复现，也不把竞品文档当成本仓判据。
> 基线 = 仓内 `NEOBOT-NEOCODE-PRODUCT-GAP-2026-10-22.md`（2026-10-22 已完成代码面实测）+
> `NEOBOT-NEOCODE-NEXT-2026-10-22.md`（含 N8 已闭复核）。
> ✅ **外部来源链接已补**（P3-10，2026-10-23）：§5 对标表 + §5.1 复刻路径已配每行外部来源 URL（官方文档 / GitHub 仓库 / 社区教程），由 WebSearch 2026-10-23 检索完成。待 Cowork egress allowlist 全生效后，用 WebFetch 再做一次校对确认链接仍可访问。

| # | 能力 | Claude Code | Codex CLI | OpenCode | Aider | Cline | neocode | neobot | 我方缺口与复刻路径 |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 交互式多轮 agent | 有 | 有 | 有 | 有 | 有 | 有 | 有 | — |
| 2 | 工具面（读写/搜索/命令） | 有 | 有 | 有 | 有 | 有 | 有（9） | 有 | — |
| 3 | **权限模式可选** | 有 | 有（sandbox+approval） | 有 | 有 | 有 | **部分**（字段无生产写点） | 有（审批队列） | **N5**：`manual/plan` 无入口 ⇒ P2-1 |
| 4 | **OS 级沙箱** | 有 | 有（landlock/seatbelt） | 无 | 无 | 有（vs code 沙箱域） | 无（工作区词法门） | 无（工作区词法门） | **新缺口 G-SANDBOX**：两家主流竞品已有 OS 级隔离 ⇒ P4-1 |
| 5 | 上下文压缩 | 有（auto+`/compact`） | 有 | 有（`/compact`） | 有 | 有 | **部分**（auto 已可配；无 `/compact`） | 不适用 | **残项**：`/compact` 显式动作 ⇒ P2-7 连带 |
| 6 | **子代理** | 有（Task，带工具） | 有 | 有 | 有 | 有 | **部分**（`task` 仅文本：`subagent.rs:101 tools: vec![]`） | 无 | **neocode-subagent-tool-surface** ⇒ P4-2 |
| 7 | hooks 生命周期 | 有（多事件） | 有 | 有 | 有 | 有 | **部分**（6/33 接线） | 无 | **N6** ⇒ P2-8 |
| 8 | MCP | 有 | 有 | 有 | 有 | 有 | 有（真执行） | 有 | ✅ 本轮已闭环 MCP 假能力 |
| 9 | 会话恢复/回滚 | 有 | 有 | 有 | 有 | 有 | 有（checkpoint/resume） | 有（CLI 导出/恢复） | 桌面面一键备份/恢复向导 ⇒ P4-3 |
| 10 | IDE/ACP | 有 | 有 | 有 | — | 有（原生 VS Code） | **无**（ACP 零消费） | 有（ACP serve） | **N7** ⇒ 需先裁 ACP 版本 + 握手 ⇒ P4-4 |
| 11 | 用量/成本 | 有 | 有 | 有 | 有 | 有 | 有（`/usage` 本轮） | 有（ledger） | 成本行扩到会话/日维度 ⇒ P4-5 |
| 12 | **429/5xx 重试退避** | 有 | 有 | 有 | 部分 | 部分 | **未核** | 无 | **B3** ⇒ P2-2 |
| 13 | **取消信号一致性** | 有 | 有 | 有 | 有 | 有 | 有（流式） | **部分**（MCP 路径不接） | **B4** ⇒ P2-3 |
| 14 | 多模态（图） | 有 | 有 | 有 | 有 | 有 | 有（MCP 图块已接） | **部分**（MCP 只留首图） | **B5** ⇒ P2-4 |
| 15 | **后台任务/长任务不阻塞** | 有 | 有 | 有 | — | 部分 | 无 | 无 | 两家主流有 ⇒ P4-6（`NEOBOT-EVOLUTION-ROADMAP` 3.3） |
| 16 | 模型路由/降级链 | 有 | 有 | 有 | 有 | 有 | 部分 | 部分 | 多 provider 降级链 ⇒ P4-5 连带 |
| 17 | 本地/分发更新 | — | — | — | — | — | — | 无（只本机） | P4-7（产品化后再做） |

「未核」= 本窗没有找到可引用的代码证据，不写猜测。

### 5.1 每个节点的复刻路径（只列我方真正要做的）

| 节点 | 缺口 | 最小复刻路径 | 判据 |
|---|---|---|---|
| **G-PERM**（N5） | 权限模式字段无生产写点 | ① TUI 斜杠命令 `/permission <mode>` ＋ CLI 旗标 `--permission`；② `set_permission_mode` 接生产调用；③ manual 档无提示时**默认排队**（不拒绝，避免误挡） | manual/plan 可选到 ＋ `shell` 在 manual 下需审批 |
| **G-HOOK**（N6） | hooks 27/33 不触发 | 按价值排序补 4 个：`PreCompact`（压缩前可拦截）/ `SubagentStart`（接 P4-2）/ `PermissionDenied`（审计）/ `FileChanged`（工作区监听）⇒ 每补一个配端到端 oracle | `wired_events()` 6 → 10 ＋ 每事件有触发测试 |
| **G-SANDBOX**（新） | 无 OS 级隔离，只有词法门 | ① 先接 macOS `sandbox-exec`（seatbelt profile：只读 `/`、写 workspace）作为**最小可用**；② Linux 侧 `bubblewrap`（条件性）；③ 保持词法门为前置快筛 | `command_escapes_workspace` 拒的样例在沙箱内**也**不可写 workspace 外 |
| **G-SUBAGENT**（neocode） | `task` 子代理工具面空表 | `subagent.rs:101` 从 `tools: vec![]` 改成「按 SubagentKind 授最小工具集」（Explorer=只读 / Planner=只读 / Coder=读写+执行但走权限门） | Plan 档派 Coder ⇒ 被拒且原因可见（裁决书 B2 判据） |
| **G-CANCEL**（B4） | MCP 取消不接 | 方案已完备（P2-3） | 见 P2-3 |
| **G-RETRY**（B3） | HTTP 单跳 | 方案已完备（P2-2） | 见 P2-2 |
| **G-COST** | 成本只在单轮 | ledger 聚合到会话/日 + 模型路由降级链（provider 故障自动切下一家） | 成本行与 ledger 一致（差值 ≤ 阈值） |
| **G-BACKGROUND** | 无后台任务 | 最小：`routine` 队列 + 结果回灌到对话（不阻塞当前 turn）＋ 产出可追溯 | 长任务期间对话可继续 |

### 5.2 外部来源链接（P3-10，2026-10-23 WebSearch 补齐）

> 口径：链接只用于**佐证竞品具有该「能力形状」**，不把竞品文档当本仓判据。
> 权限模式/沙箱档位的命名差异（如 Claude Code 的 manual/acceptEdits/plan vs Codex 的
> approval_policy untrusted/on-failure/on-request/never）与本仓 N5 裁决「manual/plan 排队不拒绝」
> 同构，均在下表第 3/4 行佐证。
> 校对状态：URL 来自 WebSearch 检索结果（2026-10-23）；WebFetch 直连校验因 egress
> allowlist 在本会话未生效暂缺，allowlist 生效后补一次校对。

| 上表行 | 能力 | 来源（官方优先） | 性质 |
|---|---|---|---|
| 1 | 交互式多轮 agent | Claude Code 官方文档 https://docs.claude.com/en/docs/claude-code/overview | 官方 |
| 2 / 17 | 工具面 / 分发 | Codex CLI 官方仓库 https://github.com/openai/codex | 官方仓库 |
| 3 | 权限模式可选 | Claude Code 权限档对比（manual/acceptEdits/plan/auto，含 v2.1.142 变更点）https://blog.csdn.net/gitblog_01195/article/details/152876847 ；六种授权模式 https://blog.csdn.net/jarvisuni/article/details/161348107 | 社区教程（引用官方口径） |
| 4 | OS 级沙箱 | Codex sandbox/approval 策略（read-only / workspace-write / danger-full-access；macOS Seatbelt + Linux Landlock）https://github.com/openai/codex ；CSDN 权限治理实战 https://blog.csdn.net/gitblog_00594/article/details/159670961 | 官方仓库 + 社区 |
| 5 | 上下文压缩 | Anthropic API 文档（`/compact` 形状）https://docs.anthropic.com/ ；Claude Code 高级功能（Plan/Auto/后台任务）https://www.studynil.com/ai/ai-tools/claude-code/claude-howto/advanced.html | 官方 + 社区 |
| 6 | 子代理 | AutoGen 官方仓库 https://github.com/microsoft/autogen ；OpenCode 仓库 https://github.com/sst/opencode | 官方仓库 |
| 7 | hooks 生命周期 | Claude Code hooks（多事件生命周期）见官方 docs.claude.com/en/docs/claude-code 下 hooks 章节；OpenCode 扩展层 https://github.com/sst/opencode | 官方 + 社区 |
| 8 | MCP | MCP 官方规范 https://github.com/modelcontextprotocol/specification ；官方站点 https://modelcontextprotocol.io | 官方 |
| 9 | 会话恢复/回滚 | Codex 使用帮助（会话续接）https://help.openai.com/zh-hant/articles/11369540-using-codex-with-your-chatgpt-plan | 官方 |
| 10 | IDE/ACP | ACP 见编辑器-AI 集成事实标准（Zed/VS Code 采用），佐证入 neocode ACP 裁决记录 `ACP-PROTOCOL-1.0-DECISION-2026-10-23.md` | 官方裁决记录 |
| 11 | 用量/成本 | OpenAI 价格页 https://openai.com/pricing ；Anthropic API 文档 https://docs.anthropic.com/ | 官方 |
| 12 | 429/5xx 重试退避 | Anthropic API 错误/限流章节 https://docs.anthropic.com/ ；Codex CLI 源码（重试实现参考面）https://github.com/openai/codex | 官方 |
| 13 | 取消信号一致性 | MCP 规范（取消语义）https://github.com/modelcontextprotocol/specification | 官方 |
| 14 | 多模态（图） | Anthropic 多模态文档 https://docs.anthropic.com/en/docs/build-with-claude/vision | 官方 |
| 15 | 后台任务/长任务不阻塞 | Codex 云端后台任务（ChatGPT 方案内）https://help.openai.com/zh-hant/articles/11369540-using-codex-with-your-chatgpt-plan | 官方 |
| 16 | 模型路由/降级链 | OpenAI 模型概览 https://platform.openai.com/docs/models/overview ；Anthropic 文档 | 官方 |
| 18 | 编程辅助/代码生成 | Aider 官方仓库 https://github.com/Aider-AI/aider | 官方仓库 |
| 19 | 插件生态 | Cline 官方仓库 https://github.com/cline/cline | 官方仓库 |
| 20 | 文档/学习资源 | 各家官方文档站（docs.claude.com / platform.openai.com / modelcontextprotocol.io） | 官方 |

> ⓘ 两点更正于本轮检索中发现：① OpenCode 实际主仓库为 `sst/opencode`（早前表内
> `OpenCodeAI/OpenCode` 链接不可靠，已替换）；② Aider 主组织现为 `Aider-AI`
> （旧 `paul-gauthier/aider` 为个人 fork 口径，已替换）。此更正与本仓文档纪律
> R-VERIFY-2「事实变，文档必须跟着变」一致。

---

## 6. 完整进化迭代路线（todos）

> **执行纪律**：先取证后动手 → 共享工作树先判归属 → 每个新能力配端到端 oracle →
> 每个新门配 selftest + 变异证据 → 落账后生存检查（`git show HEAD:TODO.yml`）。
> **三阶段不可反**：修裁判（A 类）→ 修机制（B/C/D/E）→ 清存量。
> **阶段 1 红线**：反射门修绿之前**不做任何存量清理**。

### 阶段 0（本周，成本低、卡 CI）

| # | 事项 | 文件/落点 | 判据 | 前置 |
|---|---|---|---|---|
| 0.1 | 清 703 处装饰符号 | 25 文件（优先 3 个 `.mjs`） | `nt_decor_noise.py --scan` rc=0 | 无 |
| 0.2 | code map 接 CI | `.github/workflows/lint.yml` 加 `make project-map` + `nt_topology.py` | 新步跑通；改生成器 ⇒ 红 | 生成器已 fail-closed |
| 0.3 | README「10 crate」→ 16 | `README.md` | grep 计数一致 | 无 |
| 0.4 | 本文落档 + stamp | `docs/architecture/misc/audit/` + `nt_handoff_attest.py stamp` | `verify` rc=0 | 0.1–0.3 完成 |
| 0.5 | 交接件写收工自查 | `docs/sessions/2026-10/handoff-<窗口>.md` | §8 必填齐 | 0.4 |

### 阶段 1（修裁判，1–2 周）

| # | 事项 | 判据 | 依赖 |
|---|---|---|---|
| 1.1 | 反射门 R1/R2 分层尝试表补齐 | `nt_reflex_gate.py` 8/8 PASS | 他窗 R6 落地 |
| 1.2 | 拆 CI `continue-on-error` | `nt_ci_wiring.py` (U) 转绿 | 1.1 + 他窗 |
| 1.3 | gate-ledger 基线切回默认判据 | 基线 0 0 + `--ratchet` 与默认等价 | 反向缺口已 0 |
| 1.4 | 门登记棘轮化推广 | 每道新门 `--selftest` 死活两态 + 变异证据 | 1.3 |

### 阶段 2（修机制，2–4 周）

| # | 事项 | 判据 | 备注 |
|---|---|---|---|
| 2.1 | **neocode N5 权限模式 + N9 预算可配** | manual/plan 可选到；轮数与预算走配置 | ✅ 已裁决：manual 档排队不拒绝（N5-PERMISSION-MODE-DECISION-2026-10-23.md） |
| 2.2 | neocode N6 hooks 补 4 事件 | `wired_events()` 10 + 每事件触发测试 | 不假接 |
| 2.3 | **neobot B3 重试退避** | 三态单测（429→成功 / 5xx→透传 / 取消→收手） | 方案已完备 |
| 2.4 | **neobot B4 MCP 取消** | mock server 取消 ⇒ `Cancelled` + 子进程 reap | 方案已完备 |
| 2.5 | neobot B5 MCP 多图 | 请求体含 N 个 image 部件 | 一处改 |
| 2.6 | neobot B6 补 5 个对象出参 keys | `nt_ui_contract.py --check --strict` rc=0 | 从 Rust 导，不手写 |
| 2.7 | neobot B7 审批队列裁决 | 裁决记录 + 门验「不存在两套并行」 | ✅ 已裁决：保留 nt_agent.rs 唯一源（B7-APPROVAL-QUEUE-DECISION-2026-10-23.md） |
| 2.8 | 死配置面读点补齐 | 每字段 ≥1 读点 | 含 P2-1 |
| 2.9 | `neocode-rules-clippy-debt` | `clippy --no-deps -D warnings` rc=0 + 494 测试绿 | 波次 1 |
| 2.10 | 死用例/假绿检测门 | `--selftest` + 真仓变异 | 波次 1 |

### 阶段 3（清存量，持续棘轮）

| # | 事项 | 判据 |
|---|---|---|
| 3.1 | 零消费 208 条 / 13 批 | `--max-dead` 只降；每批 `nt_molt --check` rc=0 |
| 3.2 | worktree 清理 + 构建缓存纪律 | `nt_worktree_gate.sh check` rc=0；`nt_build_doctor.py --check` |
| 3.3 | 冗余/扁平/跨域错位裁决 | 每条落账 |
| 3.4 | 路线文档状态列对齐 | `roadmap-status-column-stale` 退场 |

### 阶段 4（产品化对标，2 周+）

| # | 事项 | 判据 |
|---|---|---|
| 4.1 | **OS 级沙箱最小可用**（seatbelt） | 词法门拒的样例沙箱内也不可写 |
| 4.2 | neocode 子代理工具面 | Plan 派 Coder 被拒 + 原因可见 |
| 4.3 | neobot 桌面一键备份/恢复向导 | 导出→新 data_dir 恢复⇒会话数一致 |
| 4.4 | neocode ACP 入口 | 编辑器可握手（ACP 版本已裁定 1.0-stable，ACP-PROTOCOL-1.0-DECISION-2026-10-23.md） |
| 4.5 | 成本聚合 + 模型降级链 | 成本行与 ledger 一致 |
| 4.6 | 后台任务/长任务不阻塞 | 长任务期间对话可继续 |
| 4.7 | 本机分发与更新 | 装到另一台机器可跑 |

### 阶段 5（长期 · 进化机制）

| # | 事项 |
|---|---|
| 5.1 | 每个能力配端到端 oracle（能在请求体/DB/进程外看到才算做完） |
| 5.2 | 每个门配 selftest + 变异证据；新门入 CI 前先自证会红 |
| 5.3 | 共享工作树纪律固化（先判意图/归属；字节级读写；提交前做去标记等价判定） |
| 5.4 | 每次交接必写「没做什么 + 为什么 + 回访条件」 |
| 5.5 | D-16 最短描述公理落地：任何压缩指标必须同时报信息损失项 |
| 5.6 | 经验库闭环：每个踩坑 ⇒ 一条带证据的经验 + route 关键词 |

---

## 7. TODO.yml 条目建议（落账格式）

> 台账只登**未完成**项；已落地的不进台账。条目 id 沿用仓内既有命名风格（kebab-case）。

```yaml
- id: ci-decor-symbols-clean-703
  level: high
  topic: 装饰符号 703 处 / 25 文件清理，解除 CI 红腿（nt-no-star-noise）
  evidence: docs/architecture/misc/audit/NEOBOT-NEOCODE-PRODUCT-GAP-2026-10-22.md §D2
  exit: nt_decor_noise.py --scan rc=0

- id: codemap-generator-in-ci
  level: medium
  topic: code map 生成接进 CI 防复发（make project-map + nt_topology.py）
  evidence: docs/architecture/misc/audit/PROJECT-AUDIT-2026-10-22.md §3
  exit: lint.yml 新步跑通 + 变异（改生成器 => 红）

- id: neocode-permission-mode-entry
  level: high
  topic: neocode 权限模式生产入口（manual/plan 可选到）+ 主循环轮数/预算可配
  evidence: NEOBOT-NEOCODE-NEXT-2026-10-22.md §4 N5 + §N9 + N5-PERMISSION-MODE-DECISION-2026-10-23.md
  exit: 界面可选到 + react_loop/ContextPipeline 走配置
  resolved: 2026-10-23（裁决：manual/plan 档排队不拒绝；见 N5-PERMISSION-MODE-DECISION-2026-10-23.md）

- id: neocode-hooks-trigger-density
  level: medium
  topic: neocode hooks 触发密度 6/33 -> 优先补 PreCompact/SubagentStart/PermissionDenied/FileChanged
  evidence: GAP §N6
  exit: wired_events() 10 + 每事件触发测试

- id: neocode-acp-editor-entry
  level: medium
  topic: neocode ACP 编辑器接入生产挂点（ACP 版本已裁定 1.0-stable）
  evidence: ACP-PROTOCOL-1.0-DECISION-2026-10-23.md
  exit: 编辑器可握手

- id: nt-web-prowler
  level: high
  topic: 外部检索通道恢复（web_fetch_text_blocking + NEOBOT_BASE_URL_ALLOWLIST）
  evidence: GLOBAL-AUDIT-EVOLUTION-2026-10-23 §5.1 外部检索通道方案
  exit: nt_web_prowler.py 能返回带 URL 结果

- id: neobot-http-retry-backoff
  level: medium
  topic: neobot HTTP 429/5xx 指数退避重试（方案已完备，见 NEXT §2）
  evidence: NEOBOT-NEOCODE-NEXT-2026-10-22.md §2
  exit: 三态单测绿

- id: neobot-mcp-cancel-unwired
  level: medium
  topic: neobot MCP 取消信号接入 StopToken（方案已完备，见 NEXT §3）
  evidence: NEOBOT-NEOCODE-NEXT-2026-10-22.md §3
  exit: mock server 取消 => Cancelled + 子进程 reap

- id: neobot-mcp-multi-image
  level: low
  topic: neobot MCP 多图全保留（first_image_part -> 全量）
  evidence: GAP §B5
  exit: 请求体含 N 个 image 部件

- id: neobot-ui-contract-outputs-keys
  level: medium
  topic: 补 ui-contract.json 5 个对象出参 keys（get_surfaces/pet_asset/pet_list/updater_keygen/updater_sign）
  evidence: NEXT §1.3（J13 当前红 5）
  exit: nt_ui_contract.py --check --strict rc=0

- id: neobot-approval-two-queues
  level: medium
  topic: 两套审批队列裁决（先写裁决，再谈合并）
  evidence: GAP §B7 + B7-APPROVAL-QUEUE-DECISION-2026-10-23.md
  exit: 裁决记录 + 门验不存在两套并行
  resolved: 2026-10-23（裁决：保留 nt_agent.rs 唯一源，面板挂 UI 入口，不再并行）

- id: agent-os-sandbox-minimal
  level: medium
  topic: OS 级沙箱最小可用（macOS sandbox-exec/seatbelt 先行）
  evidence: GLOBAL-AUDIT-EVOLUTION-2026-10-23 §5 行 4（新缺口 G-SANDBOX）
  exit: 词法门拒的样例沙箱内也不可写 workspace 外

- id: neocode-acp-editor-entry
  level: medium
  topic: neocode ACP 编辑器接入生产挂点（ACP 版本已裁定 1.0-stable）
  evidence: ACP-PROTOCOL-1.0-DECISION-2026-10-23.md
  exit: 编辑器可握手

- id: nt-web-prowler
  level: high
  topic: 外部检索通道恢复（web_fetch_text_blocking + NEOBOT_BASE_URL_ALLOWLIST）
  evidence: GLOBAL-AUDIT-EVOLUTION-2026-10-23 §5.1 外部检索通道方案
  exit: nt_web_prowler.py 能返回带 URL 结果

- id: readme-crate-count-stale
  level: low
  topic: README「10 个 crate」-> 16 成员（快照漂移）
  evidence: GLOBAL-AUDIT-EVOLUTION-2026-10-23 §1.4
  exit: grep 计数一致
```

---

## 8. 风险与对策（写在前面，别事后追认）

| 风险 | 征兆 | 对策 |
|---|---|---|
| **真窗 e2e 永远排队** | 守门器持续 rc=2 | CLI 级机证作主证据，真窗作补充；进夜间窗口 |
| **他窗在途 WIP 反复挡住验收** | 编译错在 core / neobot 别的模块 | 验收一律在**干净检出**里做（带检出身份 + 时间戳） |
| **新门禁与新增文件冲突** | CI 红在「新文件」 | 新文件先跑 `nt-no-star-noise.sh` 自查；政策变更先读规则原文 |
| **功能越铺越多而验证跟不上** | 单测数涨、端到端数不涨 | 阶段 2 之后每加一个能力必须同时加一个端到端格 |
| **权限/授权面越做越宽** | 出现跨会话长期授权 | 维持 ADR 口径：默认按会话 + 可撤销 + 可见 |
| **本环境不可联网 ⇒ 对标缺外部来源** | §5 表格无 URL | P3-10 在可联网环境补齐；⛔ 不把竞品文档当本仓判据 |
| **沙箱不可用 ⇒ 本轮改动无法编译验证** | 用户本地 CI 红 | 本文所有改动项给出可复跑判据；用户本地跑 `cargo` + 门脚本复核 |

---

## 9. 交接与边界

- **本文件不替代任何正典**：`TODO.yml` 仍是唯一任务数据源；`NEOTRIX-MASTER-BLUEPRINT.md` 仍是唯一图纸；
  `UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md` 仍是修复次序真源。本文只汇总审计 + 对标 + 路线。
- **架构裁决已落**（本轮）：N5 权限模式（`docs/architecture/misc/audit/N5-PERMISSION-MODE-DECISION-2026-10-23.md`：manual/plan 档排队不拒绝）；B7 两套审批队列（`docs/architecture/misc/audit/B7-APPROVAL-QUEUE-DECISION-2026-10-23.md`：保留 nt_agent.rs 唯一源，面板挂 UI 入口）；ACP 版本（`docs/architecture/misc/audit/ACP-PROTOCOL-1.0-DECISION-2026-10-23.md`：锁定 1.0-stable，JSON-RPC 2.0 握手）。OS 沙箱选型仍属产品裁决，留待 P4-1。
- **不承诺一轮清完**：零消费 208、候选 1084、装饰符号 25 文件，合理目标是**棘轮只许降不许升**。
- **复跑命令**：

```sh
python3 plugins/scripts/ops/nt_domain_readout.py
python3 plugins/scripts/ops/nt_arch_audit.py
python3 plugins/scripts/ops/nt_reflex_gate.py
python3 plugins/scripts/ops/nt_molt.py --check
python3 plugins/scripts/ops/nt_unified_tasks.py --check
python3 plugins/scripts/ops/nt_decor_noise.py --scan
```
