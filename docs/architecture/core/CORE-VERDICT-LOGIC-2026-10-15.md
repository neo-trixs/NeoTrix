# 核心裁决逻辑（常驻，2026-10-15 立）

> 主人指令：裁决按实际代码 + 长期进化路线出具体方案，不出"不做意见"。
> 每条裁决 = 落点文件 + 步骤 + 验证命令 + 顺序号。无调用点证据的裁决无效。

## 六条

1. **调用点为真**：先普查消费者（`grep -rn` 无截断；否定断言须全量），再定强化/新增/转节点。
2. **活节点优先**：零消费者节点上不加码；要改先接消费，或转有消费的同义节点（SIM-59 转 l5 实录）。
3. **纯加法优先**：不改旧签名；新行为默认关/展示层；`serde(default)` 保旧数据。
4. **方向合法**：跨层走总线/门面不直连（L3→L4 禁）；新模块先定归属（层归属显式化）。
5. **证据闭环**：新门先植入违规见红；单测命名点名机制；复跑命令写进账。
6. **输出任务**：以"下一步谁读哪行、改哪块、跑什么"结束，不以评价结束。

## 剩余项具体方案裁决（按顺序）

### P0-1 R7' 数据填充（42 条 provider 考证）

- 落点：`provider_catalog.rs` 43 种子行（读出 base_url）+ `PROVIDER_CERTIFICATIONS` sidecar。
- 步骤：① 写小脚本从种子行抽 `(name, base_url)` 清单，版本段从 URL 路径直读（如 `/v1`），
  输出待填表（api_version 预填、eval/expiry 留空待人工考证）；② 逐条考证后以 sidecar 行追加
  （禁批量猜）；③ 数据齐后 doctor 检查 warn→fail 升级（一行）。
- 验证：`cargo test cert_tests` + 抽查 3 条 base_url 对版本；`neotrix doctor`（待 T2 接通）看计数下降。
- 注：脚本走 Python（语言分工 ADR：能力脚本归 Python，Rust 只做核）。

### P0-2 doctor 调用方（普查结论：暂无宿主，不建 bin）

- 落点普查结果：`entry::run_doctor` 无 bin 调用方；`nt_re_doctor` 是 RE 专用；
  `nt_neocode Doctor` 是终端预检（语义不同，不可混挂）；`entry/` 是待宿主的装配面。
- 新建通用 `doctor` bin 需语言分工 ADR 的"≥2 生产调用方"证据——目前只有 1 个潜在调用
  （cert 检查），**不建**。维持：cert 审计经单测 + `run_doctor` 转出口待命。
- 触发重估条件：第二个需要宿主的 entry 健康检查出现时，两案并立 bin。

### P1-1 R8 删除网关 SIM 草案（三阶段，不直接写码）

- 现状证据：删除点 10+ 文件（L0/bins/entries），无网关。
- 阶段一：全删除点分类（缓存/日志/用户数据/KB 四类，列表落账）。
- 阶段二：网关 API（候选归属 L1 执行面，`guarded_remove(path, reason) -> Quarantine|Delete`），
  先 API + 单测，不迁调用方。
- 阶段三：逐个迁移调用方，每迁一处删一处直调（编译器当计数器）。
- 验证：迁移前后行为一致单测；最终 `grep remove_file` 只剩网关一处（OpenClean"两模块可删"同构）。

### P1-2 SIM-60 emit 侧解冻条件

- 步骤：① 读 R-P84 原文，确认 `CoreEvent` 加变体是否允许；② 普查 enforcer bus 句柄来源
  （GLOBAL_SHIELD？）；③ 若皆通，加 `ShieldDecision` 变体 + `check_all_traced` wrapper
  （不改原函数）+ 1 单测；L4 订阅仍待合议。
- 任一条件不通 → 回封存，不硬上。

### P2 侦察项（先读后判，各 ≤1h）

- R11：普查我方"实施计划"结构是否存在（plan schema？）；有 → 出静态自查清单方案，
  无 → 回 backlog（模型出题在零 I/O 下无落点）。
- R13：读 `plan_batch`（bin 已引用）→ 出粗细两阶段方案或回 backlog。
- R9：读 `shield_core/redaction.rs`（SIM-58 刚落地）→ 出与 scion 语义的差距表。

### 维持（有落点记录，不写胶水）

- `try_add_rule`/`route_with_reasons`/`open_count`：待首个生产调用方出现即接；
  当前分别经 summary 审计/装载路径/默认 Open 可见，无静默死码。
