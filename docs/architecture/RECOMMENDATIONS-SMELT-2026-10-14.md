# 熔炼建议（2026-10-14）：十二条跨源收敛判据

> 来源：grok-build 三阶段吸收账、opencode 双轨熔炼、neocode 改名、`⑦`Ask 落地、
> T9-sign 接线、本轮 3 红消解（`0bb245146`）实战。只收**两个以上独立来源印证**的条目；
> 单源经验仍留各吸收账，不进此表。每条 = 判据 + 出处 + 落点。

## P0：不修会再炸的

### R1. 线名即契约：具名注册必须三处闭合
- **判据**：凡“字符串名字决定行为”的注册（工具名、能力 id、路由键、feature 门），
  `发出名（as_str）⇔ 解析（parse）⇔ 执行表（ROUTES）` 三处必须同改，
  并配 `*_wires_every_layer` 往返测试（缺一行即红）。
- **出处**：本轮 `invoke_capability` vs `capability_invoke` 对不上致 `unknown tool`
  全量红（`0bb245146`）；M4 DSH `dsh_file_write` 同款最后一米（E2E 实测）。
- **落点**：neobot（`nt_types.rs` + `nt_agent.rs` 已闭合）；推广到能力 id 与插件名表。

### R2. 全局状态的测试串行锁必须同源
- **判据**：同一进程全局（`OnceLock<Mutex>` 脊柱/注册表）的测试串行锁，
  只许存在一把（crate 级共享，如 `nt_testutil::spine_serial`）。
  各模块自备锁 = 必然 interleaving（单跑绿、全量红即指纹）。
- **出处**：本轮 `guard()` vs `serial()` 两锁 guard 同一脊柱，`plugin::t_hub_e2e`
  瞬态漏进 S2 差分（`0bb245146` third hunk）。
- **落点**：neobot（本次仅差分限域止血；根治是统一锁，后续票）。

### R3. 行为翻转铁序：新状态先存在，再翻默认
- **判据**：任何 fail-open→fail-closed 翻转，顺序不可反——
  ①新状态可表达（变体/分支先合入）②无人值守决议先写死 ③最后翻默认。
  反之 CI/daemon 悬挂。
- **出处**：`⑦`Ask（`c55cd15f2`：Ask 变体 + headless 按拒先行，默认同批翻）；
  反例警示即串联依赖原文。
- **落点**：neobot 策略面通则；下一次翻转（若有）直接套用。

### R4. 镜像双写必然漂移：单源或差分门
- **判据**：同一结构的两处手写镜像（如 types/core 各一份 `BankSnapshot`），
  不配差分门 = 迟早分叉。选其一：单源（re-export/`include!`）或 CI 结构差分。
- **出处**：本轮 `persist.rs` struct 在 impl 内非法 + 存取重写混同一文件；
  MIRROR-FORK-2026-09-30 §5 已有“零漂移”要求但无强制门。
- **落点**：neotrix（types↔core bank 镜像；`cd6bcf77a` 已收敛一次，门仍缺）。

## P1：设计模式（已验证，值得立为通则）

### R5. 枚举收敛、区分度靠标识
- **判据**：裁决枚举不随新状态爆炸；新状态的区分度由标识字符串承载
  （rule 名透 `approval` 前缀），审计只记标识即保真。
- **出处**：Ask 未给 `AuditDecision` 加第三值（`c55cd15f2`），二值 + rule 名保真全通。
- **落点**：neobot 审计面；后续新裁决先问“能否用 rule 名表达”。

### R6. 输出文案是下游分类器的输入
- **判据**：凡进失败分类器（antibody 认领簿）的工具输出，措辞即接口：
  非失败路径禁失败词（denied/error/refused…），或改走结构化 code。
- **出处**：Ask 文案 `(awaiting approval…)` 刻意避 antibody 失败词（`c55cd15f2`，
  变异 M3 证伪：含 denied 即误收）。
- **落点**：neobot（输出文案清单；长线是结构化 code 替代文本匹配）。

### R7. 重命名三件套：新名主键 + 旧名兼容 + 审计记线名
- **判据**：任何重命名（bin、crate、工具名、模块路径）走三件套：
  读兼容不断链、执行表双键、审计记当前线名。
- **出处**：neocli→neocode（`d538588fe`：env/toml/BARE 三向兼容）；
  `capability_invoke`→`invoke_capability`（`0bb245146`：路由双键 + parse 双收）。
- **落点**：neocode/neobot 通则；hub `hub`→`nt_hub` 改名（他窗进行中）应补同款兼容检查。

### R8. headless 决议前置
- **判据**：任何需人参与的机制（审批、key 输入、端点配置），落地之日同时写死
  无人值守路径决议（拒/跳过/降级），不留“等人”悬空态。
- **出处**：Ask headless 按拒（`c55cd15f2`，1 跳停轮不断言 Done）；
  KeyVault 测试构建不碰 OS keychain；updater `endpoints: []` 空表待确认语义（见 R12）。
- **落点**：neobot/neotrix 通则。

## P2：门与成本

### R9. 新门必须配三计数器，零收益门定期摘
- **判据**：凡新增“门/准入/审批”，配允许/拒绝/问询三计数并定期 review；
  长期零拦截的门即纯成本，摘除（mu 教训：admission 占 54% token、drop 0 个）。
- **出处**：`LESSONS-20260929-checked-is-not-verified.md`（qybaihe/mu 回测）；
  本轮 allowlist 九个 argv0 即“小名单 + 可观测”形态。
- **落点**：neobot 策略面；neocode compact 准入（E2b）同理。

### R10. 归因错误必须书面纠正
- **判据**：“他窗 WIP/环境问题”类归因若被证伪，必须在原记录处书面纠正，
  不删原判（留痕）。错误归因不纠 = latent 缺陷永存（“已证伪非我方”差点埋掉真 bug）。
- **出处**：本轮 TODO 纠正注记（`40a175d30`）；R-GRAN-1（读函数体≠读调用点）。
- **落点**：流程纪律（AGENTS.md 收工自查候选条目）。

## 对三者的定位建议

### R11. neocode：命令面止膨，收敛终端前端
- **判据**：`neocode --help` 现有 10+ 命令（run/migrate/status/live/reassemble/rea/
  exec/compact/env）。新命令立项前先过 ponytail Ladder ①–⑤（仓内已有否），
  `exec`（委派 `neotrix exec --json`）即正确范式：薄委派不另起机制。
- **出处**：改名二进制定位（终端前端）+ U4 `env` 主名/`doctor` 别名过渡模式已验证。
- **落点**：neocode（`nt_neocode.rs`；`doctor` 别名过渡期满后摘）。

### R12. T9-sign 收尾：静默无操作已实证，`active` 死配置已摘（2026-10-14 闭环）
- **结论**（一手取证，`tauri-plugin-updater 2.13.3` 源码）：静默无操作**属实**——
  ① `lib.rs:268 build()` 只注册命令/状态，零校验；
  ② `config.rs` 内层 struct 无 `active` 字段、无 `deny_unknown_fields`，
  故 `"active": true` 被静默忽略（插件源码全仓零命中 `active`），
  且 `validate_endpoints` 对空数组 vacuous 通过；
  ③ `updater.rs:451 EmptyEndpoints` 只在 `check()` 路径触发，
  而本仓零调用方（Rust 侧 `UpdaterExt/updater_builder` 与前端 `plugin-updater`
  皆无命中，`rg` 无截断取证）。
  ⇒ 启动成功、永不检查、零报错：正是“有安全感、无安全”。
- **已执行**：摘除死 `"active"`（`tauri.conf.json`；注 `bundle.active` 是真字段，保留）。
  剩余诚实态 = “端点未到、更新器未启用”；endpoints 到位之日翻的不是 `active`
  （它不存在），而是填 endpoints（此时 `check()` 才首次走到真校验——R3 铁序）。
- **落点**：neotrix（src-tauri；一手 key/端点到后跑全链）。
