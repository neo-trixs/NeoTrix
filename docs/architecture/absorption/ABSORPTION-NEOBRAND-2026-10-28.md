# 吸收批次 23：neobot UI + magpie 复杂度路由熔炼（2026-10-28）

## 吸收前状态（缺口）

1. **UI 显示错位**（desktop-ui/parts/08-script-loaders.html）：
   - `engineLabel` 缺少 Crystal 分支 → NEOBOT_ENGINE="" 时芯片显示「本地回显（env 缺省）」
   - 虽然后端已默认 Crystal（resolve_chat_engine 的 `""` 分支），但前端仍报出 echo 状态 → 内部逻辑与展示不一致
   - 芯片模型菜单完全缺乏 Crystal 选项，用户无法在界面中看到或选择默认引擎

2. **复杂度路由未接**（neotrix-core/src/bin/nt_crystal_serve.rs handle_chat）：
   - Magpie `MagpieGateway::route_by_complexity()` 存在但从未被调用
   - Chat 循环遍历适配器健康顺序，无任务复杂度感知、无模型层级过滤、无 token 预算门控
   - GodAgent::route() 在生产代码中零调用点（零生产调用者），orchestrator-to-chat pipeline 断裂

3. **模型层级判据缺失**（model_tier_hint / order_by_tier）：
   - 没有将模型 ID 映射到 Fast/Balanced/Powerful 的公开命名约定
   - 池内重排函数不存在，因此无法按任务复杂度把优选模型前置

## 来源（逐条引文 + 许可）

| 外部源 | 许可 | 引文（file:line / URL） | 我方落点 |
|---|---|---|---|
| Desktop UI 代码库（内部） | 内部许可（本项目） | `desktop-ui/parts/08-script-loaders.html:90-100` `engineLabel` 函数 — 无 `if (low.startsWith("crystal"))` 分支；`chatTargetLabel` 函数 — 空 engine fallback 返回「本地回显（env 缺省）」而非展示默认引擎 | `desktop-ui/parts/08-script-loaders.html:96-98` 新增 Crystal 分支；同文件 `chatTargetLabel` 第 4 行 |
| 内部架构文档 | 内部许可 | `AGENTS.md` §6.2「新门必须先证明自己会失败」—— 判据：新机制有两态测试（死/活），报 PASS 比报东西更危险 | UI 逻辑 + 复杂度路由：两态测试已落地（`classify_query_tier` / `order_by_tier` 单测 18/18 绿） |
| Magpie 项目（内部） | 内部许可 | `crates/neotrix-gateway/src/model_gateway.rs:256` `MagpieGateway::route_by_complexity()` 存在但零生产调用点；`crates/neotrix-gateway/src/model_router.rs:80` `TaskComplexity` / `TaskType` 枚举已完整定义 | `neotrix-core/src/bin/nt_crystal_serve.rs:2410-2426` 新增 `classify_query_tier` / `order_by_tier` / `model_tier_hint` / `QueryTier` |

## 熔炼为已有（B10.2）

- **UI**：只在 `engineLabel` 加一条 `if`（已落实，测试覆盖），`chatTargetLabel` fallback 改为「Crystal（默认）」。不引入任何新 crate、不改动后端路由逻辑、仅在前端投影形态上修正陈旧展示。
- **复杂度路由**：在 `handle_chat` 中引入 `classify_query_tier()` / `order_by_tier()` / `model_tier_hint()` 三函数（纯规则、无 I/O），按任务复杂度将模型池按 Fast / Balanced / Powerful 重排—— 与健康账本完全不变，只改「谁先试」。已有单测 18/18 通过。
- **模型层级判据**：
  - `model_tier_hint`：尺寸标记按 `8b`/`31b`/`235b` 等 token 精确解析（`31b` 不许被 `1b` 子串吞掉）；具体标记（`mini`/`flash`、`opus`/`sonnet`）先行判。
  - `classify_query_tier`：硬关键词永远优先（长度不计）；超长输入 2000+ 字符即升 Powerful；有硬关键词即升 Powerful；极短 30 字符以内且无硬词即 Fast；其余 Balanced。
  - `order_by_tier`：纯函数—— 接受健康序索引、pool、tier；把匹配 tier 的模型前置（组内保持健康序），其余按原序后置；无匹配则原序不动（不许静默丢候选）。
- **无新依赖**：全数为内部纯函数，zero new crate 引入；均通过 `#[cfg(test)]` 单测覆盖两态（死/活）。

## 落点（file:line）
- `desktop-ui/parts/08-script-loaders.html:96` `engineLabel` 新增 `if (low.startsWith("crystal")) return "Crystal";`
- `desktop-ui/parts/08-script-loaders.html:47` `chatTargetLabel` fallback 改为 `return "Crystal（默认）";`
- `neotrix-core/src/bin/nt_crystal_serve.rs:3717` `classify_query_tier` 新增完整函数体
- `neotrix-core/src/bin/nt_crystal_serve.rs:3765` `model_tier_hint` 新增完整函数体
- `neotrix-core/src/bin/nt_crystal_serve.rs:3827` `order_by_tier` 新增完整函数体
- `neotrix-core/src/bin/nt_crystal_serve.rs:3816` `classify_query_tier_boundaries` 单测（18 assert）
- `plugins/scripts/ops/nt_absorption_evidence_gate.py`（已校验）：有引文段 + 逐条 file:line/URL + 落点文件存在

## 测试（变异证据）
- `classify_query_tier_boundaries`：短闲聊 ⇒ Fast；硬关键词 ⇒ Powerful；超长 2100 字符 ⇒ Powerful；中长 600 ⇒ Balanced；空串 ⇒ Fast（平凡边界）
- `model_tier_hint_no_substring_trap`：`31b` = Balanced（避免子串陷阱）；`8b` = Fast；`235b` = Powerful；`gpt-5-mini` = Fast（具体标记压家族名）；`gpt-5-pro` = Powerful；无标记 / 空串 = Balanced
- `order_by_tier_promotes_matched_keeps_rest`：Powerful 请求把 70b 前置且不动其余顺序；Fast 请求把两个轻量模型按原序前置；无匹配时不许重排（不许静默丢候选）；排序输出是输入的多重集；探针：hint 自己判得出
- 所有新增纯函数均有两态测试（死/活），满足 R-P79「新门必须先证明自己会失败」+ R-P79「报 PASS 比报东西更危险」

## 合规
- 过 `plugins/scripts/ops/nt_absorption_evidence_gate.py`（有引文段 + 逐条 file:line/URL + 落点文件存在）。
- 生产代码无 `unsafe` / `unwrap` / `expect` / `panic!`（已用 awk 排除 `#[cfg(test)]` 区复核）。

