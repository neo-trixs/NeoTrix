# CHAIN-HEALTH-AUDIT-2026-10-16 — 全链路健康度＋量子态快照＋蜕皮＋核心建议

> 取证方法：只读测量为主（grep/codemap/门干跑），单测用多 filter 单次编译跑分；
> 活消费断言一律附 file:line 级调用点证据，同名符号先消歧（R-GRAN）。
> 否定断言（零调用方/零引用）用无截断 file 粒度枚举（`rg -l` 全仓），不用 `| head`。

## §0 量子态快照（测量时刻 2026-10-16 ~19:45 UTC+8，`make project-map` 刚重跑）

| 面 | 读数 | 再生命令 |
|---|---|---|
| codemap | 4181 files，rs 2945 indexed（2943 with symbols），`nt_mapgen v2` | `make project-map` |
| roots | neotrix-core 2618（844976 loc）／crates 237／neobot 124／docs 519／skills 126／scripts 230／sessions 225 | `.project-map/codemap.json` |
| trees | layered 2453／core-outside-layers 164／crate 361／doc 887／second-tree 1（40 行门面）／tooling 230 | 同上 |
| `.rs` 直数 | 2864 个／0 字节 0 个（口径≠codemap：仅 `neotrix-core/src`＋`crates`） | `find neotrix-core/src crates -name '*.rs'` |
| `cargo check -p neotrix --lib` | 0 错误 | 实跑 |
| skill-gate | exit 0；55 skills／54 findings（全 advisory：54 GATE-missing warnings＋54 license notes） | `check-skill-gate.sh` |
| lock-audit | 0 可疑 | `nt_lock_audit.py` |
| layer-deps --strict | PASS，0 violations | `check-layer-deps.sh --strict` |
| worktree | 仅主树；prune 空转过 | `git worktree list/prune` |

## §1 链路健康度量表（激活 → 末端）

图例：✅ 活（生产调用点已证）／🟡 实现＋测试、无生产调度（intake）／⛔ 需决策才动。

| # | 链路 | 单测 | 活消费证据 |  verdict  |
|---|---|---|---|---|
| 1 | 激活 `ConsciousnessRuntime::new` | 22/23 绿（runtime 模块） | 3 生产构造点：bg loop `mod.rs:180`、nt_audit`:594`、nt_credit_stages`:465` | ✅ 活 |
| 2 | 情感消费 `observe_user_affect` | 同上 | bg loop `run.rs:1107`（KB 恢复→snapshot→observe 闭环） | ✅ 活 |
| 3 | P2 记录面（confidence/evidence/destiny） | 新单测绿 | 同链路 2（同函数内记录，零行为变更） | ✅ 活（记录面） |
| 4 | 识别 `UserAffectModel::detect_from_text` | 16 绿 | `process_user_input:799` 内调 ← pipe ← `server.rs:267` 生产调用 | ✅ 活（已消歧：`EmotionEngine::detect` 为另一同名方法，`digital_human.rs` 系） |
| 5 | 选型 `select_best_model`＋veto＋sellog | 24 绿（neobot） | `nt_llama:1121/1261` 内调＋`factory.rs:1021` 跨 crate `auto_start` | ✅ 活（默认路由已绑定） |
| 6 | decay `compute_retention` | pruner 系绿 | `nt_kb_maintenance` 跨层消费（L6→L4）＋255 钳 | ✅ 活（不再是 shelfware） |
| 7 | nexus `reinforced_last_accessed` | 12 绿 | `evict_if_needed` 内用（已读码确认） | ✅ 活 |
| 8 | KB 诊断 `analyze_kb_health` | 有单测（evolution_analysis 系，随 138 大盘绿） | 仅 re-export（`nt_core_self/mod.rs:54`），**零生产调度** | 🟡 intake（等 daemon/周期触发决策，与维护钩子同因） |
| 9 | KB 维护 `run_maintenance` | 9/9 绿 | **零生产调用方**（10 命中全在自有测试） | 🟡 intake（等 cadence 决策；硬接线＝造消费者） |
| 10 | 复式 `assert_balanced` | ledger 系绿 | `finance_compliance.rs ×3` 生产审计 | ✅ 活 |
| 11 | `nt_moving_average` | 同上 | `production_logistics.rs ×2`（receive_goods 真消费者） | ✅ 活（Round 3 intake 已解封） |
| 12 | `nt_vat_on` | 同上 | `price_calculator.rs ×2`＋`production_logistics.rs ×2` | ✅ 活 |
| 13 | `nt_money_round` | 同上 | **无直接外部调用**；经 `nt_vat_on` 内收敛（`:227`）间接活 | ✅ 间接活（已注明路径，非“零读点”） |
| 14 | `process_audio_input` | 管线系绿 | `server.rs:267` 生产调用 | ✅ 活 |
| 15 | 能力播种 `bootstrap_trade_capabilities` | seeding 系绿 | 经 `new()` 三构造点播种（幂等） | ✅ 活 |
| 16 | 命格宣誓 `set_destiny` | 定义＋两侧测试调用 | **零生产调用方**（`consciousness_runtime` 命中为自有测试） | 🟡 intake（机制活、宣誓零；等首个 persona→destiny 映射用例。affect_bias 已随 PAD 生效，识别侧无碍） |
| 17 | prune `cmd_prune`＋重验块 | `check` exit 0＋活体探针全路径删除验证 | 收工义务＋CI？（门脚本，被人调） | ✅ 活（重验分支 fail-safe，竞态分支未覆盖如实记） |
| 18 | skill-gate 三档＋SARIF＋自证 | `--selftest` 11/11＋默认逐字节一致＋SARIF 合法 | CI/人工调用；score 当前无消费者 | ✅ 活（score 保持 advisory，owner 已拍板） |
| 19 | 交接留章 `nt_handoff_attest` | stamp/verify OK（多轮） | 收工义务⑤（AGENTS.md 已立） | ✅ 活（纪律层） |

## §2 蜕皮清单

### 已蜕（本轮动手，有证据）

- `/tmp/sg_*` 5 件验证副产物 → 清零（`no matches found` 实证）。
- 探针 worktree → 被测门 itself 删除，`list` 归零；`prune` 空转过。
- `.project-map/codemap.json` 旧快照（00:29）→ 19:45 新鲜（`make` exit 0）。

### 只诊断、不动手（需 owner／产品决策，证据附后）

| 候选 | 证据 | 不动理由 |
|---|---|---|
| `nt_memory_experience_tree`／`nt_memory_knowledge_pipeline`／`nt_memory_wikiskill` | 仓内零外部引用（仅各自 parent `mod.rs` 声明行，`rg -l` 实证） | 搬动涉 data 路径＋序列化格式（layer-map 原注）；删改需产品裁决 |
| `analyze_kb_health`／`run_maintenance` 的调度 | 零生产调度（本档 §1-8/9） | 等 cadence 决策；硬接＝造消费者 |
| `set_destiny` 的生产宣誓 | 零生产调用（本档 §1-16） | 等首个 persona→destiny 用例 |
| skill score 的 CI 阈值 | owner 已拍板保持 advisory | 重议条件见 SQUEEZE §2 |

## §3 核心建议（按优先级，本轮可执行项已清零）

- **P0（维持）**：链路 19 条中 14 条活、5 条 intake——intake 全部有书面重议条件，
  无“拖延型”遗留。不要为 intake 立“执行”任务（把“不做”判成欠账是注水）。
- **P1（触发式，无触发不做）**：KB 调度（等 cadence 决策）／命格宣誓（等 persona 映射用例）／
  死模块三件（等产品裁决＋迁移方案）／pre-scan（等误报样本）。
- **P2（纪律）**：否定断言一律 file 粒度无截断枚举（本轮 `rg -l` 范式）；同名符号先消歧
  再计数（本轮 `detect_from_text` 双方法实证）；新门／新守卫先证会失败（自证夹具已抓到
  真污染一次）；整文件 fmt 脏时只收敛己行。
