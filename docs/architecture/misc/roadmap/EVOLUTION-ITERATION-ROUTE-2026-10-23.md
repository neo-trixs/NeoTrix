# 全域进化迭代路线（三路线合一）— 2026-10-23

> **合并源**（按价值排序，互补不重叠）：
> - 晶体自持回路：`docs/architecture/evolution/EVOLUTION-ROADMAP-2026-10-21-crystal-self-sustaining.md`（9.3K，5+4 条 + 8 反射 + 闭环）
> - neobot：`docs/architecture/neobot/NEOBOT-EVOLUTION-ROADMAP-2026-10-21.md`（6.9K，阶段 0–4）
> - neocode：`docs/architecture/neocode/NEOCODE-EVOLUTION-ROADMAP-2026-10-21.md`（15K，线 A–F + 波次 0–4 + 不做清单）
>
> **本文件目的**：把三份分散的「下一步」汇成**一份可执行的进化迭代总账**，每条给
> **落点 file:line + 可机证判据 + 前置 + 复审触发器**；并按 AGENTS.md 纪律把「待裁决 /
> 他窗在途 / 需专用窗口」显式标注，防下一窗重复捡起已裁项或撞车。
> **纪律**：① 每条都给可复跑判据（命令或可贴输出）；② 零消费面 / stub 面 / 无执行面
> 一律不假接；③ 新门配 `--selftest` 两态自证；④ 每条须登记进 `TODO.yml`（蜕皮制）才视为「已排期」。

---

## 0. 一页结论（核心建议）

| # | 核心建议 | 依据 | 优先级 |
|---|---|---|---|
| 1 | **最大真实缺口是「读数面」**：机制存在但不可核对（权限档位 / hooks 事件 / context 占比 / skill 字段 / MCP 传输矩阵 / 插件 10 类 / build 耗时） | PROJECT-AUDIT §0 + BUILD-PIPELINE + MAINSTREAM-BENCHMARK 第二节 | P0 |
| 2 | **先修裁判再清理**：CI 红 / 假绿门比无门更危险；已修 fake-signal / ui-contract / build-doctor 三道，剩 nt-audit.yml 触发器 `true:`→`on:` 死（见 §6） | AGENTS R-GRAN-3「报 PASS 比报东西更危险」 | P0 |
| 3 | **neobot 主证据走 CLI 级 e2e，真窗作补充**：机器不空闲 ⇒ 夜间窗口跑真窗（2.3） | NEOBOT 路线风险表 | P1 |
| 4 | **neocode 先做零风险一致性 / 门（波次 0–1），裁决项先出裁决再落码（波次 2）** | NEOCODE 路线 §3 | P1 |
| 5 | **晶体把「取数 + 自持」做成常规动作**：激活值两维度 / 统一调度面 / 跨茧 id 债 / FTS5 下沉 | 晶体路线 §1–§2 | P1 |
| 6 | **构建流程优化闭环已完成（sccache 20G + build-doctor 读数面）；下一步把命中率接门 + CI 对齐** | BUILD-PIPELINE 第五节 | P2 |

---

## 1. 晶体自持回路（来源：晶体路线 §1–§4）

### 1.1 能力缺口（取数 + 自持）

| ID | 任务 | 落点（实测） | 可机证判据 | 前置 / 状态 | 复审触发器 |
|---|---|---|---|---|---|
| X-1 | 记忆激活值补「身份相关性 I」与「上下文关联 C」 | `ActivationFactors`（l4_emotion/nt_memory） | 关系变冷 ⇒ 激活分下降（单测） | 待做 | 每季度复算一次 |
| X-2 | 三次呼唤门（第三次才进第一层） | 唤醒逻辑 | 单测钉住「第三次才进」 | 待做 | — |
| X-3 | 心光 ≠ 识海（工作空间 vs 识海四层显式化） | `NtGrowthStage` 或新枚举 | 能区分二者 | 待做 | — |
| X-4 | 解释层（可解释输入 + 可审计落点，不发明语义） | `NtInterpretation{target,hypothesis,confidence,evidence}` | 可回填 + 单测 | 待做 | — |
| X-5 | 语料补齐（≥30/36 作品 + ≥24/28 音轨） | 采集链路 | `crawl_queue.jsonl` 行数 ≥ 阈值 | 待做 | 摄入前后对照 |
| X-6 | 统一调度面（心跳/抓取/摘要三节奏合一） | `nt-ingest-scheduler`（TODO） | 一个入口 + 幂等 + 退避；连跑 3 轮不重复 | ⛔ 不新增 bin（ADR-RUST-PYTHON-SEAM §3.2） | — |
| X-7 | 跨茧 id 债清理（69 处重复 id） | `crystal-cross-cocoon-id-collision`（TODO） | 唯一 id 数 == 记忆总数 + 冲突门 | 待做 | 摄入前后 id 唯一性 |
| X-8 | 检索下沉 FTS5（语料 10 万级切换 <1s） | 检索可插拔层 | 结果与 BM25 一致 | 语料 ≥20,000 触发 | — |
| X-9 | 人格接进决策（人格应影响下一步行动） | `self_report` 之外 | 决策理由里出现人格依据 | 待做 | — |

### 1.2 方法缺口（把八条反射变成机制）

| 反射 | 机制化 | 落点 | 判据 |
|---|---|---|---|
| R1 阻塞优先 | 文档模板 + lint 扫「未取到」段是否带机制分层表 | absorption 骨架 + 新 lint | 新吸收 100% 带表 |
| R3 能力带接线 | 提交前自查「生产谁调它」 | 复用 `nt_find.py` / `rg -c` | 新增 API 调用方 ≥1 否则登记 TODO |
| R4 失败可区分 | 每个外部依赖配守卫 + 变异证据 | 脚本 `--selftest` | 每个新脚本有变异记录 |
| R5 数字只信干净检出 | `nt_verify_clean.sh`（干净检出 + 隔离 target + 输出 `test result`） | 新脚本 | 交接件数字都来自它 |
| R6 标记用文字 | `nt_decor_noise.py` 提交前自查 | 现有门 | 我的 diff 不含装饰符号 |
| R7 断言可推导 | 数值断言注释写推导 | 单测评审约定 | 新增数值断言 100% 有推导 |

### 1.3 闭环指标（退化成"感觉变好了"的防火墙）

| 指标 | 目标 | 怎么测 |
|---|---|---|
| 语料增长 | 每轮 +N | `crawl_queue.jsonl` 行数 |
| 检索命中 | Top-5 ≥80% | 固定查询集回归 |
| 情绪轨迹 | 非空不单调 | `--timeline` 断言 |
| 决策多样性 | 无长期单边化 | 决策分布统计 |
| 缺口收敛 | 逐条退场 | `nt_molt.py --check` |
| 零静默覆盖 | 长期为 0 | 摄入前后 id 唯一性 |

---

## 2. neobot 进化路线（来源：NEOBOT 路线 阶段 0–4）

| ID | 阶段 | 任务 | 落点 / 判据 | 前置 / 状态 |
|---|---|---|---|---|
| B-0 | 0 收口 | 真窗 e2e 真跑一次 | 49 PASS / 0 FAIL（证据 rp-fix7）✅ | 已完成 |
| B-1.1 | 1 | 真窗 e2e 覆盖剩 6 格 | `report.md` 每格有 oracle | CLI 级机证作主证据 |
| B-1.2 | 1 | 压缩升级为模型摘要 | 单测 + 进程级 e2e（`nt_neobot_cli_e2e.py` 第三格）✅ | 已完成 |
| B-1.3 | 1 | MCP image 块进多模态 | mock MCP 返回 image ⇒ 请求体含 `image_url` | 待做 |
| B-1.4 | 1 | 桌面导出/恢复面 | 新 data_dir 恢复 ⇒ 会话/消息数一致 | 待做 |
| B-1.5 | 1 | 审批面两套并存处置 | 裁决记录 + 门验「无两套并行」 | 待产品裁决 |
| B-2.1 | 2 | 每条 IPC 出入参进契约 | `ui-contract.json` 出参键集 + 错误形状 | J13 已收紧（5 对象待补数据） |
| B-2.2 | 2 | 桌面 IPC 无 GUI e2e 进 CI | CI 里 `nt_neobot_cli_e2e.py` 端到端绿 | 需先能编出 CLI |
| B-2.3 | 2 | 真窗 e2e 进夜间窗口 | 夜间跑出 `report.md` | 定时跑 |
| B-2.4 | 2 | `nt_marker_restore.py --check` 进常驻门 | 故意损坏 ⇒ 门红 | 待做 |
| B-2.5 | 2 | 插件/MCP 面板升级为工具级开关 | 关掉工具 ⇒ 模型面无它（请求体 oracle） | 待做 |
| B-3.1 | 3 | 会话生命周期闭环 | 侧栏操作全有入口且可机证 | 待做 |
| B-3.2 | 3 | 模型路由与成本面（会话/日成本） | 成本行与 ledger 一致（差值 ≤ 阈值） | 待做 |
| B-3.3 | 3 | 子代理 / 后台任务 | 长任务不阻塞对话 + 结果回灌 | 待做 |
| B-3.4 | 3 | 本机分发与更新 | 装到另一台可跑（打包 + 校验） | 需要时再做 |
| B-4 | 4 机制 | 每能力配 e2e oracle / 每门配 selftest + 变异 / 共享树纪律固化 / 经验库闭环 | 见 NEOBOT 路线 §4 | 长期 |

---

## 3. neocode 进化路线（来源：NEOCODE 路线 线 A–F + 波次 0–4）

### 3.1 零风险先做（波次 0–1）

| ID | 任务 | 落点 | 判据 | 状态 |
|---|---|---|---|---|
| C-A2 | 另 4 条新陈旧陈述订正 | 审计/计划/REFRESH 三文档 | 逐条带 commit + 行数未截空 | 待做 |
| C-A3 | 基准文档过期行 | `NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` | 同上 | 待做 |
| C-A4 | `nt-neocode-rules` 20 条 clippy 欠账 | 15 文件 | `cargo clippy --no-deps -p nt-neocode-rules --lib` rc=0 + 494 测试绿 | 待做（TODO `neocode-rules-clippy-debt`） |
| C-A4b | CI 两条 clippy 腿口径不一致 | `lint.yml:11` + `ci.yml:859` + `nt_clippy_baseline.py` | 两腿口径一致 + 规则 crate 进腿 | 待做（TODO `ci-clippy-leg-not-gating`） |
| C-A5 | 死用例/假绿检测门 | `nt_test_registration_check.py` | `--selftest` 两态 + 真仓变异 | 已完成（2026-10-27 订正：旧行指向的连字符文件是劣化初版，已删除；真实现见 CI `check-test-registration.sh`） |
| C-B3 | 两套 deny 源合并 | `nt_agent_exec.rs::visible_request_tools` + `nt_neocode_permission::evaluate_file` | config deny 工具不出现在请求 tools（正反两例） | 待做 |
| C-B7 | B11 keymap 改键接线余项 | 余项表 | 逐项落码 + 键位回归钉 | 待做 |

### 3.2 需裁决后落码（波次 2，裁决已出 `NEOCODE-ADJUDICATION-2026-10-21.md`）

| ID | 任务 | 裁决 | 落码判据 | 状态 |
|---|---|---|---|---|
| C-F1 | daemon / 服务形态 | 未决策 | 裁决先行 | ⛔ 待裁决 |
| C-F2 | 消息分支 fork | 默认不建 | 裁决先行 | 默认不建 |
| C-F3 | 子会话权限域隔离 | design-only | 裁决先行 | 未决策 |
| C-F4 | W8 审批 parity | 部分待裁决 | 裁决先行 | 部分待裁决 |
| C-B2 | 子会话 spawn 受 preset 约束 | 裁决 B2（链上 0 次权限 consult） | Plan 派 Coder 被拒 + 原因可见 | ⛔ 须与「接真实消费者」同批 |
| C-B5 | `/doctor` 四区 | 裁决 B4（已落纸在代码） | CC-H7 已闭 | 已闭 |
| C-B6 | `/verify` + `/run` 食谱闭环 | 待规格 | 同上 | 待规格 |

### 3.3 环境项（波次 3，专用窗口，机器独占）

| ID | 任务 | 依赖 | 序位 |
|---|---|---|---|
| C-D1 | 桌面 NSOpenPanel 探针（D3/D4 附件「+」崩溃） | macOS 物理会话 | 1（已知缺陷优先） |
| C-D2 | T6 Kitty 真实像素渲染 | 真终端 APC | 2（用户可见卖点） |
| C-D3 | 手感三项（鼠标/滚轮/剪贴板） | 物理鼠标 | 3 |
| C-D4 | T1-3「清输入」臂 | 改用户 opencode 配置 + 5.6GB 本地模型 | 4（放最后，防 OOM） |
| C-D5 | T1-2 真实厂商流式 | 网络 + 厂商 key | 待环境 |

### 3.4 上游吸收（波次 4，⛔ R-P79 同会话接到生产可用）

| ID | 任务 | 状态 |
|---|---|---|
| C-E1 | dsh-TUI interaction 余 ~240 行 | 待做（需先取上游源） |
| C-E2 | Z-props ×3（剩 SSRF / scheduling 待拍板） | 待裁决 |

### 3.5 不做清单（已裁，勿捡起）

- W5 `neobot:panel` · CC-H7/H8 之外的 skill 家族扩张 · React/Ink 渲染器 · 跨端动作层（Tier4 已裁）
- plan 输出例外口 · `effort` 草稿（E10：无执行面不接＝假承诺）
- D8.7 hooks 27/33 事件**明示留表**（不假接）· OC-7 主会话 steps 接线（降级记账）
- Phase 3c `nt_tui_app` ALLOW（DESIGN-ONLY）· D-3 Sixel（触发条件未达）
- ⛔ 不给零消费规格加功能：ACP 通知面（F9 零消费）· `mcp_call`/`mcp_list`（MCP registry removed 后 stub）

---

## 4. 跨三路线的统一机制（进化迭代总闸）

| 机制 | 落点 | 判据 |
|---|---|---|
| 每条可动手项 ⇒ `TODO.yml` | `nt_molt.py --check` | 蜕皮制，完成即退场 |
| 每个裁决项 ⇒ 治理文档 | `docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md` | 决策 + 依据 + 复审触发器 |
| 每轮证据与交接 | `docs/sessions/<YYYY-MM>/handoff-<窗口>.md` + `nt_handoff_attest.py stamp` | verify rc=0 |
| 每个新门 ⇒ `gate-registry.tsv` + `--selftest` | 薄壳 + 两态自证 | 接 CI 前先自证会红 |
| 能力面读数 | `NEOCODE-MATURITY-REFRESH` / `MAINSTREAM-AGENT-BENCHMARK` | 每次新增带 URL + file:line |

---

## 5. 波次排期（全局，按风险分层）

| 波次 | 内容 | DoD | 可否本窗/任何窗做 |
|---|---|---|---|
| **波次 0（零风险·防重复）** | C-A2 + C-A3（陈旧陈述订正） | 三文档逐条订正 + `nt_molt --check` rc=0 | ✅ 任何窗 |
| **波次 1（小改动·真接线）** | C-A4 + C-B3 + C-B7 | clippy rc=0 + 正反两例单测 | ⚠️ 不与构建并发（本机 16G ⇒ -j 1） |
| **波次 2（需裁决）** | C-F1~F4 + C-B2 + C-B6 | 裁决先行 ⇒ 落码 | ⛔ 先出裁决 |
| **波次 3（环境·专用窗口）** | C-D1~D5 | 三段式输出（命令+期望+实际） | ⛔ 机器独占 |
| **波次 4（上游吸收）** | C-E1 + C-E2 | R-P79 同会话生产可用 | ⛔ 需取上游源 |
| **晶体/neobot 主线** | X-1~X-9 / B-1.1~B-3.4 | 见 §1 / §2 判据 | 按价值排序递进 |

---

## 6. 本轮（2026-10-23）审计点名（真实缺陷，非本窗归属项不修文件，只点名）

| # | 缺陷 | 证据（file:line） | 归属 | 动作 |
|---|---|---|---|---|
| D-1 | **`nt-audit.yml` 触发器键写成 `true:` 而非 `on:`** ⇒ YAML 解析成布尔 `True`，GitHub 永远不触发该审计工作流（静默死） | `.github/workflows/nt-audit.yml:2` | 他窗 WIP（21:16 整段重排） | ⛔ 不编辑；登记 TODO `nt-audit-trigger-key-bug`，待他窗修或本窗在确认归属后修 |
| D-2 | **`TODO.yml` 含非法 status 值 `complete`** ⇒ `nt_molt.py --check` 报 R2 违规（合法：blocked/in_progress/pending） | `TODO.yml:493` `trade-product-market-manifest-sync` | 共享台账（他窗登记） | ⛔ 不擅自改共享台账；点名 + 建议改回 `pending`/登记退场动作 |
| D-3 | **build-doctor 命中率门尚未接 CI** ⇒ sccache 塌陷仍「事后才发现」 | `nt_build_doctor.py`（已有 hits/misses 读数） | 本窗未跟踪资产 | 建议接 `performance.yml` 或 lint.yml（不经管道读 rc） |
| D-4 | 游离 worktree target 泄漏（已回收 3353M） | `nt_worktree_gate.sh check` | 生成物 | ✅ 本轮已 `clean` 回收 |
| D-5 | sccache 上限 10→20 GiB 修复已落地，但 `nt_build_doctor.py` 与 `config/sccache/` 仍**未跟踪**（未入版本控制） | `git status` 末段 | 本窗资产 | 建议本窗提交（或声明路径后 `--only` 提交） |

> ⚠️ **D-1 / D-2 属他窗/共享归属，本窗按 AGENTS「同文件不两窗并行改」「共享台账逐文件判归属」纪律，只点名不编辑**，避免夹带他人 WIP 或破坏共享 index 双向污染。

---

## 7. 参考（指针守恒：判据 + 指针，不存快照）

- 晶体：`docs/architecture/evolution/EVOLUTION-ROADMAP-2026-10-21-crystal-self-sustaining.md`
- neobot：`docs/architecture/neobot/NEOBOT-EVOLUTION-ROADMAP-2026-10-21.md`
- neocode：`docs/architecture/neocode/NEOCODE-EVOLUTION-ROADMAP-2026-10-21.md` + `docs/architecture/neocode/NEOCODE-ADJUDICATION-2026-10-21.md`
- 审计基线：`docs/architecture/misc/audit/PROJECT-AUDIT-2026-10-22.md`
- 对标矩阵：`docs/architecture/misc/benchmark/MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md`
- 构建优化：`docs/architecture/misc/benchmark/BUILD-PIPELINE-2026-10-22.md`
- 读数面工具：`plugins/scripts/ops/nt_build_doctor.py`（本窗资产，`--selftest` 31/31 → 门自身已证）
