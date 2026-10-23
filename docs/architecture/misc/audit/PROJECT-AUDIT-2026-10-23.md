# NeoTrix 整体审计 + Code Map 复核 + 核心建议（2026-10-23 续）

> 承接前窗 `docs/architecture/misc/audit/PROJECT-AUDIT-2026-10-22.md`（整体审计 + code map 重生成，
> 提交 `3d6d73b8d`）。本文件是**续审**：在「无活动构建」干净状态下复核读数面、补齐进化路线、
> 外部检索完善对标节点，并**点名本轮发现的真实缺陷**（含他窗/共享归属项，按纪律只点名不编辑）。
> 数字出处：本窗在**无 cargo/rustc 进程**时现场实测（`ps aux | grep -E '[c]argo|[r]ustc'` = 0）。
> 注：项目级联合审计 + 主流对标 + 后续进化核心建议另见他窗已落地的
> `docs/architecture/misc/roadmap/PROJECT-AUDIT-EVOLUTION-CORE-ADVICE-2026-10-23.md`（平台仓 + nt-trade 产品仓），
> 本份只覆盖本窗职责范围（续审读数面 + 点名缺陷 + 收工）。

## 0. 一页结论

| 维度 | 现状（2026-10-23 实测） | 判定 |
|---|---|---|
| 构建进程 | **0 个** cargo/rustc 在跑（前窗交接时称 28 个，已全退出） | ✅ 安全可起只读/文档任务 |
| 游离 worktree target | 已回收 3353M（neo-neobot-clean 840M + neo-ui-fix 2513M） | ✅ 本轮已 `clean` |
| Code Map | `make project-map` 重刷：neotrix-core 2691 文件 / 926,947 行；neobot 144 / 95,681 行 | ✅ 与基线一致 |
| 门纪律 | build-doctor `--selftest` 31/31 PASS；molt `--check` 报 1 处非法 status | ⚠️ 见 §6 D-2 |
| 进化路线 | 三份已合一 ⇒ `EVOLUTION-ITERATION-ROUTE-2026-10-23.md` | ✅ 本轮完成 |
| 对标节点 | MAINSTREAM-BENCHMARK 第二节四节点补齐外部 URL + 我方缺口 | ✅ 本轮完成 |
| CI 审计门 | `nt-audit.yml` 触发器键 `true:` ⇒ 工作流静默死 | ⛔ 真实缺陷，见 §6 D-1 |

## 1. 环境读数（干净态）

| 项 | 值 | 命令 |
|---|---|---|
| 主 `target/` | 5064 MB（deps 4778 / build 209 / incremental 0） | `du -sm target` |
| 游离 worktree target | 0 MB（已回收；本体保留，脏文件未动） | `nt_worktree_gate.sh check` |
| 磁盘可用 | 168058 MB | `df -m .` |
| sccache 缓存 | 10681 MB（上限 20 GiB 已修） | `du -sm` + `--show-stats` |
| sccache 计数 | 0/0（冷态；非塌陷，纯无编译） | `sccache --show-stats` |

> ⚠️ sccache 现报 0 计数系「无编译」而非「塌陷」—— 判定必须用 `--show-stats` 的
> hits/misses 实值，不能因 0 计数误判为命中率塌陷（AGENTS R-SCAN-3：快照数字会误导）。

## 2. Code Map 复核（只读重刷，未编译）

`make project-map` 走 `nt_mapgen.py`（仅 `git ls-files` + `cargo metadata`，不编译），
本轮重刷产物与 2026-10-22 基线一致，确认无结构性漂移：

| 根 | 文件 | 行数 |
|---|---:|---:|
| neotrix-core（L0–L6） | 2,691 | 926,947 |
| neobot | 144 | 95,681 |
| docs | 1,342 | 265,537（doc 树） |
| crates（仓外 crate） | 395 | 178,148 |
| scripts | 338 | 112,490 |
| skills | 258 | 36,008 |
| other | 122 | 69,249 |

**第二棵树**：仅剩 `neotrix-core/src/neotrix/mod.rs` 1 文件 / 40 行 re-export 面（已闭环）。
**分层密度**：l5_cognition 779 > l1_action 557 > l4_emotion 257 ≈ l3_embodiment 244 ≈ l2_perception 361。

## 3. 核心建议（对标主流 + 全域迭代）

按价值排序（完整条目见 `EVOLUTION-ITERATION-ROUTE-2026-10-23.md`）：

1. **把「读数面」缺口变成门（P0）**：权限档位 / hooks 事件密度 / context 占比 / skill
   frontmatter 字段 / MCP 传输矩阵 / 插件 10 类 / build 耗时——本仓机制大多「存在但不可核对」。
   本轮 `nt_build_doctor.py` 是同类范本（行为有、读数无 ⇒ 补读数面 + 接门）。
2. **先修裁判再清理（P0）**：CI 红 / 假绿门比无门更危险。已修 fake-signal / ui-contract /
   build-doctor 三道；剩 `nt-audit.yml` 触发器 `true:`→`on:` 死（§6 D-1）须修。
3. **neobot 主证据走 CLI 级 e2e，真窗作补充（P1）**：机器不空闲 ⇒ 夜间窗口跑真窗，
   避免「只在单测里就算做完」（NEOBOT 路线风险表）。convo rewind CLI 已落地，桌面面 + `/diff` 仍缺。
4. **neocode 零风险先做（波次 0–1），裁决项先裁决后落码（P1）**：一致性 / clippy 欠账 /
   deny 源合并可立即做；daemon / fork / 子会话域隔离须先出裁决（NEOCODE-ADJUDICATION 已出 17 条）。
5. **晶体把取数 + 自持做成常规动作（P1）**：激活值两维度 / 统一调度面 / 跨茧 id 债 /
   FTS5 下沉 / 人格接进决策（晶体路线 §1–§2）。
6. **构建流程闭环已完成，下一步命中率接门 + CI 对齐（P2）**：sccache 20G + build-doctor
   读数面已落地；剩「命中率门接 CI」+「target 分层保留」+「耗时基线化（≥5 次同配置）」。

## 4. 对标主流（外部检索完善节点）

`MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md` 第二节四节点本轮补齐**外部来源 URL**（已核实）+ 我方缺口：

| 节点 | 外部来源（已核实） | 我方缺口 |
|---|---|---|
| MCP servers | code.claude.com/docs/es/plugins-reference（传输 stdio/http,sse,ws + headersHelper；scope 经 plugin/claude.ai 合并） | scope 矩阵未落纸 + 传输只覆盖 stdio |
| Plugins | code.claude.com/docs/fr/plugins/manifest-reference（`plugin.json` 10 类字段） | manifest 类型表未对齐 10 类（channels/userConfig/outputStyles 缺） |
| Skills | code.claude.com/docs/en/skills（frontmatter 15+ 字段） | 字段集待逐字段核对（allowed-tools/model/context=fork/effort） |
| Hooks | docs.anthropic.com/zh-CN/docs/claude-code/hooks（27 事件 + command/prompt/http/agent） | 只接 6/33；缺「留表不得增长」棘轮 + 4 种命令类型只实现 command |

纪律：每条带 URL + file:line，缺一不记（AGENTS §五 维护纪律）。

## 5. 全域迭代（三路线合一）

`EVOLUTION-ITERATION-ROUTE-2026-10-23.md` 已把晶体（X-1~X-9 + 8 反射）/ neobot（B-0~B-4）/
neocode（C-A2~C-E2 + 波次 0–4 + 不做清单）汇成一份可执行总账，每条含：落点 file:line +
可机证判据 + 前置 + 复审触发器。原散在 3 处的路线文档不再需要三处对照。

## 6. 本轮点名的真实缺陷（按纪律只点名，不编辑他窗/共享归属文件）

| # | 缺陷 | 证据 | 归属 | 动作 |
|---|---|---|---|---|
| D-1 | **`nt-audit.yml` 触发器键 `true:` 而非 `on:`** ⇒ YAML 解析成布尔 ⇒ GitHub 永远不触发该审计工作流（静默死） | `.github/workflows/nt-audit.yml:2` | 他窗 WIP（21:16 整段重排 96+/94−） | ⛔ 不编辑；建议修 `true:`→`on:`；登记 TODO `nt-audit-trigger-key-bug` |
| D-2 | **`TODO.yml` 含非法 `status: complete`** ⇒ `nt_molt.py --check` 报 R2 违规（合法 blocked/in_progress/pending） | `TODO.yml:493` `trade-product-market-manifest-sync` | 共享台账（他窗登记） | ⛔ 不擅自改共享台账；建议改回 `pending` 或走 `--apply` 退场 |
| D-3 | **build-doctor 命中率门尚未接 CI** ⇒ sccache 塌陷仍事后发现 | `nt_build_doctor.py::evaluate`（rate<0.20 判红已就绪） | 本窗资产（未跟踪） | 建议接 `performance.yml`/`lint.yml`（不经管道读 rc） |
| D-4 | 游离 worktree target 泄漏 | `nt_worktree_gate.sh check` 2 个 worktree 各 840M/2513M | 生成物 | ✅ 本轮已 `clean` 回收 3353M（脏文件保留） |
| D-5 | sccache 修复 + build-doctor 仍**未跟踪**（未入版本控制） | `git status` 末段 | 本窗资产 | 建议本窗 `--only` 提交（见 §7） |

## 7. 本窗交付物与提交建议

### 7.1 新增/修改（本窗所有，可安全 `--only` 提交）

- `docs/architecture/misc/roadmap/EVOLUTION-ITERATION-ROUTE-2026-10-23.md`（新增，三路线合一总账）
- `docs/architecture/misc/audit/PROJECT-AUDIT-2026-10-23.md`（新增，本轮续审）
- `docs/architecture/misc/benchmark/MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md`（补外部 URL + 缺口，整目录未跟踪）
- `plugins/scripts/ops/nt_build_doctor.py`（构建读数面工具，未跟踪资产）
- `config/sccache/config`（sccache 20G 上限配置，未跟踪资产）

### 7.2 未做（按纪律留待归属窗口 / 产品裁决）

- ⛔ 不编辑 `nt-audit.yml`（D-1，他窗 WIP）
- ⛔ 不编辑 `TODO.yml`（D-2，共享台账含他窗 WIP）
- ⛔ 不碰 `crates/nt-core-capability-tree/src/market.rs`（他窗正在编辑的装饰符号红文件）
- ⛔ 不动任何 worktree 本体（近 3h 有 `.rs` 改动 ⇒ 可能他窗在用）

## 8. 参考（指针守恒）

- 审计基线：`docs/architecture/misc/audit/PROJECT-AUDIT-2026-10-22.md`
- 联合审计+核心建议（他窗）：`docs/architecture/misc/roadmap/PROJECT-AUDIT-EVOLUTION-CORE-ADVICE-2026-10-23.md`
- 合并路线：`docs/architecture/misc/roadmap/EVOLUTION-ITERATION-ROUTE-2026-10-23.md`
- 对标矩阵：`docs/architecture/misc/benchmark/MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md`
- 构建优化：`docs/architecture/misc/benchmark/BUILD-PIPELINE-2026-10-22.md`
- 读数面工具：`plugins/scripts/ops/nt_build_doctor.py`
