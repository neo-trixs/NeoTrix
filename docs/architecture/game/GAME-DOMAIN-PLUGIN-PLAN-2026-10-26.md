# 游戏域的能力插件化：从晶体核心视角的最优实施方案

- 日期：2026-10-26
- 状态：提案（待实施）
- 关联：`docs/architecture/adrs/ADR-TRADE-DOMAIN-AS-PLUGIN-2026-10-21.md` ·
  `docs/architecture/plugin/PLUGIN-ARCHITECTURE-2026-10-13.md` ·
  `docs/architecture/design/DESIGN-crystal-capability-plugin-hotplug-2026-10-10.md` ·
  `docs/architecture/game/GAME-ARCHITECTURE.md` ·
  `config/plugin-manifest.toml` · `config/market-manifest.json`
- 一句话：**不搬 25k 行代码。** 把游戏域按晶体核心的四要素登记为进程内域插件，
  把能力面收敛到 2 个确定性操作，用五关补齐「声明 → 登记 → 可见 → 派发 → 执行」，
  产物出口留在入口层。

> 测量台：主工作树 2026-10-26。本文的数字只作当次定位，**提交前须在干净检出复测**
> （`git worktree add --detach HEAD`）。行号会腐化，每条证据附可复跑检索式。

---

## 0. 结论

1. **物理抽离否决。** `#![forbid(unsafe_code)]` 挡住动态库装载；25k 行没有重外部依赖；
   5 处消费者跨 crate 迁移的代价换不到任何可验证收益。
2. **域插件登记采纳。** 与贸易域同一形态（`kind = rust-module`）：代码不搬，
   只加清单族、登记表行、装载点、门。
3. **能力面从 9 收到 2。** 实测 `GameToolRegistry` 的 9 个工具里，生产 MCP 面只暴露 2 个；
   另外 7 个是死面或桩。先清死面，再登记能力，否则会把桩登记成「可执行」。
4. **单一启动点。** 现在每个宿主各手写一串 `ensure_*` 调用（serve 3 处、dialog 1 处、
   capabilities 1 处）。加一个域要改 5 个地方。收敛成 `ensure_all()` 一处。
5. **不新增进化指标。** 自对弈循环已经在发 `GameTrainingUpdate` /
   `GameConsciousnessFeedback` 事件；`CapabilityScores` 加 `game` 没有生产写入方，
   是死数据。晶体只需通过 spine 的 `executability` 与计数看见它。

---

## 0.5 为什么这是进化，不是重构

晶体核心的进化律不是「目录更漂亮」，而是「能力必须可被发现、可被选择、可被淘汰」：

1. **发现**：一条能力必须先进入市场清单，才可能被 planner 检索到。
   游戏域现在有执行、有消费者，但清单里没有它 ⇒ 它对晶体的选择机制不存在。
2. **选择**：脊柱的 `executability` 由「登记了？健康？清单声称？」算出来，
   不是手写声明。游戏域登记后，它的健康第一次成为可计算量。
3. **淘汰**：五关门让「声明了但执行是桩」无法静默通过。
   7 个死工具如果先登记再清理，会把自己写进能力面，污染后续评分。
   所以顺序必须是「先清真面，再登记」。
4. **繁殖**：产物出口（自包含 HTML）让能力产出可被外部消费、可被对局验证的制品；
   没有制品的生成能力无法被评估，也就无法进化。
5. **第二实例**：贸易域是第一个域插件，游戏域是第二个。两个实例出现后，
   「域插件族」不再是为一家开的特例（NTS-B10 的过早抽象禁令解除），
   但仍不新造机制：沿用同一四要素，只补「单一启动点」和「五关门」两块缺失。

⇒ 本方案的每一步都在给晶体加「可选择性」，不是给目录搬家。

---

## 1. 判据：晶体核心怎么看「插件」

### 1.1 三层正交（`PLUGIN-ARCHITECTURE-2026-10-13.md` §1.1）

| 层 | 定义 | 游戏域当前形态 |
|---|---|---|
| 内核 | 消费方自己那层的 facade + 装载点 | `nt_game` 在 L5，有 5 处消费者 |
| 插件 | 被内核声明装载的扩展单元（有清单 + 有装载点） | **不是**：四处登记面全 0 命中 |
| 制品 | 已装配完成、只消费不装配 | 也不全是：它有背景自对弈循环 |

判据口诀：**有清单 + 被装载 = 插件；只被消费 = 制品。**
游戏域现在是第三种：**有执行、有消费者，但没有声明，也没有装载点。**
这正是 `ADR-TRADE-DOMAIN-AS-PLUGIN-2026-10-21.md` 记录的最危险形态：
删掉整个目录，插件门仍然全绿。

### 1.2 域插件先例

贸易域已经裁决并落地：

```
PluginRecord = {id, kind, source_of_truth, loader, gate}
trade_domain = { rust-module, nt_act_trade/, ensure_trade_dispatchers, check-trade-plugin-wiring.sh }
```

关键点：**代码不搬**。插件化 = 把这四个要素变得机器可查，不是把目录搬走。

### 1.3 五关

一条能力要被模型真正用上，必须同时过：

```
上架（清单） → 登记（脊柱） → 可见（schema 面） → 派发（dispatcher） → 执行（真实结果）
```

游戏域当前是 **0 / 5**：清单没有、脊柱没有、模型面只有手写的 2 个工具、
派发没有、执行只有 MCP 直连。

---

## 2. 实测：先看清有什么，再决定动什么

### 2.1 规模与消费者

| 项 | 实测 | 检索式 |
|---|---|---|
| 规模 | 78 个 `.rs` / 25,059 行 | `find neotrix-core/src/l5_cognition/nt_mind/nt_game -name '*.rs' \| wc -l` |
| 层 | L5（`nt_mind/nt_game`） | 目录路径 |
| 外部消费者 | 5 处 | `rg -n 'nt_game' neotrix-core/src --glob '*.rs' \| rg -v 'nt_game/'` |
| 外部依赖 | `serde` / `serde_json` | `rg -n '^use (serde\|reqwest\|tokio)' ...` |
| 文件副作用 | 5 处 `std::fs`（save / hot_reload / persistence） | `rg -n 'std::fs' ...` |

### 2.2 登记面：四处全 0

| 登记面 | game 命中 |
|---|---|
| `config/plugin-manifest.toml` | 0 |
| `config/capability_systems.toml` | 0 |
| `plugins/scripts/plugin-registry.tsv` | 0 |
| `plugins/skills/index.json` | 0 |
| `.neotrix/layer-map.json` | 0 |

层门按目录覆盖 `l5_cognition`，所以方向律仍然管着它；但「显式层归属」台账里没有它。

### 2.3 关键实测：9 个工具，只有 2 个在生产面上活着

`GameToolRegistry::new()` 注册 9 个工具（`mcp.rs:558` 起）。生产 MCP 面
（`entry/nt_mcp_server.rs::tool_catalog`）只暴露 `game_generate` 与 `game_play`。

| 工具 | MCP 可见 | 实际行为 | 判定 |
|---|---|---|---|
| `game_generate` | 是 | 真执行：spec + plan + 纯度门 | 活 |
| `game_play` | 是 | 真执行：会话内无头推演 | 活 |
| `game_list` | 否 | 能返回列表，但没有消费者 | 死面 |
| `game_create` | 否 | 返回一次开局快照，无 session_id | 死面 |
| `game_step` | 否 | 只回「action prepared」，不落子 | 桩 |
| `game_observe` | 否 | 只回「use GameSessionManager」 | 桩 |
| `game_legal_actions` | 否 | 只回「use GameSessionManager」 | 桩 |
| `game_train` | 否 | 能跑，但背景循环直接用 `GameEvolutionLoop` | 死面 |
| `game_metrics` | 否 | 每次新建注册表 ⇒ 指标恒为 0 | 桩 |

证据：

- `rg -n '"game_(list\|create\|step\|observe\|legal_actions\|train\|metrics)"' nt_game/mcp.rs`
- `rg -n 'game_generate\|game_play' neotrix-core/src/entry/nt_mcp_server.rs`
- `rg -n 'tool_count\(\), 9' nt_game/mcp.rs`（测试冻结了 9，删桩时要同步改）
- `rg -n 'handle_game_training'`（背景循环真调用：`run.rs:1140`）

结论：**先清 7 个死面/桩，再登记 2 个活能力。** 顺序反了，五关门会立刻抓到
「声明为 executable 但执行是桩」。

### 2.4 已有的进化闭环

`handlers_game.rs::handle_game_training` 每 5 分钟跑一次自对弈，发两个事件：

- `CoreEvent::GameTrainingUpdate`（game_name / iteration / policy_loss / win_rate）
- `CoreEvent::GameConsciousnessFeedback`（phi_delta / emotion_label / attention_shift）

`GameTickReport` 已带 `win_rate` / `phi_avg` / `health_score` / `tick`。
这条线是**活的**，本方案不重造。

### 2.5 文档漂移（先纠正，再引用）

1. `DESIGN-crystal-capability-plugin-hotplug-2026-10-10.md` 写「neobot 拿不到 market
   的 input schema（依赖方向）」——实测 `crates/neotrix-neobot/Cargo.toml:65` 已依赖
   `nt_core_capability_tree`（2026-10-03 接线）⇒ 该前提已失效，M-2 生成器不再被依赖方向挡住。
2. `GAME-ARCHITECTURE.md` 描述的是 RON 数据驱动的世界（`govern.rs` / `worldmap.ron` /
   `cultivation.ron`，`main.rs` 3669 行）。主导出树 `find` 全部 0 命中，workspace 成员里也没有。
   ⇒ 那份文档**不是当前代码的事实描述**。本方案的范围是现存的 `nt_game`
   （生成器 + 帧环境 + 自对弈 + 世界子模块），不包含那套已不在树里的 RPG。

---

## 3. 目标架构

```
模型面（core MCP）                能力宿主（crystal serve）           薄客户端（neobot）
  game_generate  ─┐                     /capabilities/invoke  <────  invoke_capability
  game_play      ─┴──> spine  <──────  ensure_all()
                          │                    │
                    market-manifest.json       │
                    （唯一上架真源）            │
                          │                    │
                    nt_game（L5，纯逻辑） <─────┘
                          │
                    export_web() -> String
                          │
                    入口层落盘（L1/entry）
```

### 3.1 五个决策

#### D1 域插件，不是晶体插件

否决「把 `NtGameDomainPlugin` 放进 `nt_crystal_core/plugins/`」：

- 晶体插件族是**意识内核扩展**（71 个），不是业务域；贸易 ADR 已否决过同型做法。
- 会让晶体内核依赖业务域（`crystal_core -> nt_game`），方向不对。
- `CrystalPlugin` 目前没有 `dispatch`；要让它导电得改 trait + 71 个登记点，成本与收益不匹配。

#### D2 能力面 = 2 个确定性操作

只登记：

- `NT-MIND::game::generate`：brief（或 spec）+ seed → spec / plan / purity / web 元数据
- `NT-MIND::game::play`：spec（或 brief）+ seed + actions → 逐步观测 / 终局

理由：

- 两者都是**无状态、确定性**的，天然适合跨进程 `/capabilities/invoke`。
- 会话类工具（create/step/observe/legal_actions）需要进程内状态；MCP 面本来就没暴露，
  不放进能力市场，避免「声明了但只能在同一进程里用」的假能力。
- `game_train` 由背景循环负责；等出现「手动触发训练」的真实消费者再上架
  （NTS-B10：不为不存在的需求建结构）。

#### D3 唯一启动点

新增 `entry/domain_plugins.rs::ensure_all()`，按 `plugin-manifest.toml` 的域族顺序调用：

```
ensure_trade_dispatchers()
ensure_product_spec_dispatcher()
ensure_production_logistics_dispatcher()
ensure_finance_compliance_dispatcher()
ensure_game_dispatchers()
```

替换 5 处手写调用。加一个域只改这一处；门检查「每个域族的 loader 必须出现在这里」。

#### D4 上架真源 = `config/market-manifest.json`

- 不新增 `GAME_MANIFEST` 常量。B5（2026-10-20）已把清单外部化：新增能力只改 JSON、不重编 Rust。
- `domain` 用 `mind`（不是新造 `Game` 变体）。先例：贸易的 L5 条目同样用
  `NT-MIND::trade::...` + `domain: mind`；`Domain::Trade` 只用于架构轴，不用于市场清单。
- 两条 entry 的 `executability` 都是 `executable`；`input_schema` 必须能从 JSON 解析。

#### D5 产物出口留在入口层

- `nt_game/nt_generator/nt_web.rs` 只提供纯函数 `export_web(&GameSpec, seed) -> String`。
- `game_generate` 回执只带 `web: {bytes, sha256}`，不把 20KB HTML 塞进 JSON。
- 落盘由入口层做（MCP server / crystal serve），固定 `artifacts/games/`，文件名由
  spec 名 + 哈希生成，不接受用户路径。
- 这样 L5 不碰 I/O，`TargetRuntime::Web` 从标签变成真能力。

### 3.2 备选对比

| 判据 | A 搬出核心 / 动态插件 | B 域插件登记（采纳） | C 晶体插件 + 适配器 |
|---|---|---|---|
| 结构可行 | 否（`forbid(unsafe_code)`） | 是 | 是（要改 trait + 71 登记点） |
| 消费者改动 | 5 处跨 crate | 0 处签名改动 | 0 处签名改动 |
| 与先例一致 | 否 | 是（trade_domain） | 否（ADR 已否决同型） |
| 新门能否失败 | 难 | 是（四要素 + 五关） | 是 |
| 进化闭环 | 无 | spine 计数 + CoreEvent | 名录可见，但执行仍要另接 |
| 成本 | 高 | 低 | 中 |

---

## 4. 实施阶段

### P0 冻结核对（0.5 天，无代码）

1. 把 §2.3 的 9 工具表写进交接/本文（已写）。
2. 确认 7 个死工具无消费者：
   `rg -n 'GameToolRegistry::new'` 只有 `nt_mcp_server.rs:53`（取描述）与 `:257`（执行
   generate/play），以及自身测试。
3. 跑基线：`cargo test -p neotrix --lib nt_game` 与
   `cargo test -p nt_core_capability_tree market`。
4. 记录当前 `config/mcp-tools-snapshot.json` 的 game 条目（只有 2 个）。

验收：基线绿；本文的实测表与命令输出一致。

### P1 清真面（0.5 天）

改动：

- 删除 `mcp.rs` 中 7 个死工具与 `McpTrainingMetrics`（若无其他消费者）。
- 保留 `GameToolRegistry`（2 个工具）与 `GameSessionManager`（`game_play` 在用）。
- `test_registry_tool_count` 从 9 改为 2。
- 更新 `mcp.rs` 顶部模块文档（现在写的是 9 个工具）。

验收：

- `cargo test -p neotrix --lib nt_game` 绿。
- `GameToolRegistry::new().tool_count() == 2`。
- `config/mcp-tools-snapshot.json` 不变（生产面本来就只有 2 个）。
- MCP e2e 名单不变。

风险：无 API 破坏（7 个从未出现在 `tools/list`）。回滚：单文件 revert。

### P2 域插件登记（1 天）

改动：

1. `config/market-manifest.json` 追加两条（示例字段，schema 以最终实现为准）：

```json
{
  "id": "NT-MIND::game::generate",
  "domain": "mind",
  "category": "game/generate",
  "description": "把一句自然语言 brief 变成可玩的确定性游戏规格（spec + 计划书 + 纯度门 + web 产物元数据）",
  "executability": "executable",
  "tags": ["game", "generator", "spec", "deterministic", "web"],
  "input_schema": {
    "type": "object",
    "properties": {
      "brief": {"type": "string"},
      "seed": {"type": "integer", "default": 42}
    },
    "required": ["brief"]
  }
}
```

```json
{
  "id": "NT-MIND::game::play",
  "domain": "mind",
  "category": "game/play",
  "description": "按动作序列无头推演一局（确定性；同 spec + seed + actions 必得同终局）",
  "executability": "executable",
  "tags": ["game", "play", "replay", "deterministic"],
  "input_schema": {
    "type": "object",
    "properties": {
      "brief": {"type": "string"},
      "spec": {"type": "object"},
      "seed": {"type": "integer", "default": 42},
      "actions": {"type": "array", "items": {"type": "object"}}
    },
    "anyOf": [{"required": ["brief"]}, {"required": ["spec"]}]
  }
}
```

2. 新增 `neotrix-core/src/l5_cognition/nt_mind/nt_game/domain_dispatch.rs`：

```rust
//! 游戏域的能力派发面 —— 市场清单与脊柱之间唯一的一段接线。
//!
//! 只登记两个无状态、确定性的能力；会话类工具不进市场清单
//! （它们需要进程内状态，跨进程派发只会得到假成功）。

use nt_core_capability_tree::dispatch::register_dispatcher;

pub const GAME_CAPABILITIES: &[&str] = &[
    "NT-MIND::game::generate",
    "NT-MIND::game::play",
];

pub fn ensure_game_dispatchers() {
    // 沿用 tree_dispatch 的幂等模式：OnceLock 只做一次；register_dispatcher
    // 本身覆盖同名，重复调用不会报错。
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        for id in GAME_CAPABILITIES {
            let _ = register_dispatcher(id, dispatch_game);
        }
    });
}

fn dispatch_game(
    id: &str,
    input: serde_json::Value,
    _session: &str,
) -> nt_core_capability_tree::dispatch::BoxFuture<
    'static,
    Result<serde_json::Value, String>,
> {
    let id = id.to_string();
    Box::pin(async move {
        let tool = match id.as_str() {
            "NT-MIND::game::generate" => "game_generate",
            "NT-MIND::game::play" => "game_play",
            other => return Err(format!("游戏域未登记的能力: {other}")),
        };
        super::GameToolRegistry::new().execute(tool, input)
    })
}
```

注意：`DispatchFn` 是无捕获 `fn` 指针；`GameToolRegistry::new()` 每次新建，
正好不需要捕获状态。若将来要复用会话，必须改成 `CapabilityExecutor`（带 `Arc`），
不能在 `fn` 指针里偷偷塞全局。

3. `config/plugin-manifest.toml` 追加族 7：

```toml
[family.game_domain]
id = "game_domain"
kind = "rust-module"
description = "游戏域（L5 域插件）：能力面 = 市场清单的 game 条目，装载 = 脊柱派发面的游戏派发器"
registry = "neotrix-core/src/l5_cognition/nt_mind/nt_game/"
manifest_source = "config/market-manifest.json"
loader = "neotrix-core::l5_cognition::nt_mind::nt_game::domain_dispatch::ensure_game_dispatchers"
enumeration = "GameToolRegistry 的 2 个生产工具 + 市场清单的 game 条目"
gate = "plugins/scripts/check-game-plugin-wiring.sh"
gate_judgement = "T1 载体 / T2 装载点 / T3 族声明 / T4 登记表 / T5 清单与派发器同数 / T6 生产面可见 / T7 无虚标 / T8 无回潮"
adrs = ["docs/architecture/game/GAME-DOMAIN-PLUGIN-PLAN-2026-10-26.md"]
```

4. `plugins/scripts/plugin-registry.tsv` 追加一行（字段照 trade 行）：

```
game_domain	rust-module	neotrix-core/src/l5_cognition/nt_mind/nt_game/	neotrix-core::l5_cognition::nt_mind::nt_game::domain_dispatch::ensure_game_dispatchers	plugins/scripts/check-game-plugin-wiring.sh
```

5. 新增门：`plugins/scripts/check-game-plugin-wiring.sh`（壳）+
   `plugins/scripts/ops/nt_game_plugin_wiring.py`（逻辑 + `--selftest`）。
   判据见 §5。

6. `.neotrix/layer-map.json` 追加 `l5_cognition/nt_mind/nt_game` 条目：
   真源目录、文件数/行数、5 处消费者、测量日期。只做台账，不改代码。

验收：

- `python3 -c` 读 `config/market-manifest.json`：两条 game 条目可解析，
  `domain == "mind"`，`input_schema` 非空。
- `cargo test -p nt_core_capability_tree`：`json清单是编译期清单的超集` 绿。
- `neotrix capabilities --json`：两条 game id 出现，live 列不是 `Unknown`。
- `nt_crystal_serve` 的 `/capabilities/invoke` 对两条 id 返回 Ok（最小入参）。
- `bash plugins/scripts/check-game-plugin-wiring.sh --strict` 绿；`--selftest` 全判对。

风险：

- market JSON 是运行时真源；若只改 Rust const 不改 JSON，`manifest_ids()` 看不到。
  本方案只改 JSON，避免双写。
- `parse_manifest_json` 的 `domain` 只认已知枚举；用 `mind`，不新造 `Game`。
- `register_dispatcher` 会从 market 取描述与 schema；清单先于派发注册即可。

### P3 单一启动点（0.5 天）

改动：

- 新增 `neotrix-core/src/entry/domain_plugins.rs`（`ensure_all()`）。
- 替换：
  - `entry/nt_capabilities.rs` 的 4 处 `ensure_*`
  - `entry/dialog.rs` 的 1 处
  - `bin/nt_crystal_serve.rs` 的 3 处
- 门：`check_plugin_manifest.py` 增加 C7 —— 每个 `[family.*_domain]` 的 `loader`
  末段函数名必须出现在 `entry/domain_plugins.rs`。这样加域忘接线会被判红。

验收：

- `nt capabilities --json` 输出与改动前一致（加 game 两条）。
- `bash plugins/scripts/check-plugin-manifest.sh --strict` 绿。
- 删除 `ensure_game_dispatchers()` 一行 ⇒ C7 红（变异证据）。

### P4 产物出口（2 天，与 ohmygame 吸收同批）

改动：

- `nt_game/nt_generator/nt_web.rs`：`export_web(&GameSpec, seed) -> String`。
  自包含 HTML：内嵌 spec JSON、纯 JS 三内核镜像、`window.NT_GAME` 驱动 API。
- `GeneratedGame` 增加 `web_html()`（或 `export_web()`），`generate_from_route`
  不自动生成 HTML（避免每次生成都付字符串成本）。
- `game_generate` 回执增加 `web: {bytes, sha256}`；HTML 本体由入口层落盘。
- 入口层写 `artifacts/games/<slug>-<hash8>.html`；路径做 slug 化，不接受用户路径。
- 跨运行时一致性验证：node harness（会话级证据，不进 CI），
  同 spec + seed + actions 比 Rust 与 JS 的终局哈希。

验收：

- 同 spec + seed + 同动作序列，Rust 与 JS 终局哈希一致。
- 生成的 HTML 在浏览器打开可玩，`window.NT_GAME.legalActions()` / `step()` 可用。
- 纯度门报告不因 web 导出而变化。
- 变异探针：把 JS 内核的一个规则改错，harness 必须红。

风险：

- JS/Rust 规则漂移：以 spec JSON 为唯一输入，加固定 fixture；
  只在 harness 绿时改内核。
- HTML 体积：目标 < 40KB；超限则把内核压成共享模板字符串，不引外部依赖。
- 路径穿越：固定目录 + slug + 哈希，拒绝 `/` 与 `..`。

### P5 neobot 可见面（1 天，后置/可选）

改动：

- `crates/neotrix-neobot/src/nt_http_engine.rs::tool_schemas` 追加
  `market::all_manifest_entries()` 生成的显式工具（M-2），保留 generic 兜底。
- 只生成 `executability == executable` 且 schema 非空的条目；上限 N（建议 24），
  超出按 tags 相关性截断，并在日志里如实报被截断的 id。
- `nt_contract_registry` 的覆盖测试同步。

验收：

- `tool_schemas_covered_by_contract_registry` 绿。
- 每条 executable manifest id 都出现在 `tool_schemas`（测试断言）。
- 删掉一条 schema ⇒ 对应工具消失（变异证据）。

风险：上下文成本。若工具数超预算，先只对 game 开启（feature/env 门控），
量过收益再放全量；不要把「生成」做成隐式全量。

---

## 5. 门的设计

### 5.1 判据

| 关 | 判据 | 失败意味着 |
|---|---|---|
| T1 载体 | `nt_game/` 存在且有 `.rs` | 真源不在位 |
| T2 装载点 | `domain_dispatch.rs` 在位，含 `ensure_game_dispatchers` 与 `register_dispatcher` | 声明了但没有装载锚 |
| T3 族声明 | `[family.game_domain]` 存在，id/source/loader/gate 非空 | 不是插件 |
| T4 登记表 | `game_domain` 行存在，loader 非空，source 可解析 | 名录缺失 |
| T5 同数 | market JSON 的 game 条目数 == `domain_dispatch.rs` 里的 `register_dispatcher("NT-MIND::game::...` 数 | 虚标或漏接 |
| T6 可见 | `config/mcp-tools-snapshot.json` 含 `game_generate` / `game_play` 且带 schema | 模型看不见 |
| T7 无虚标 | 两条 game 条目都是 `executable`；若出现 `declared_only` / `scaffold` 必须列在显式豁免表并写理由 | 把桩当能力 |
| T8 无回潮 | `GameToolRegistry` 的工具数与 T5 的派发数一致（建议用 Rust 测试断言，门做 advisory 文本检查） | 死工具重新长回来 |

### 5.2 自证（新门必须先证明会失败）

`--selftest` 用 `tempfile.mkdtemp()` 造合成树，至少 6 个死态 + 1 个活态：

1. 缺 `nt_game/` 目录 ⇒ T1 红
2. 缺 `domain_dispatch.rs` ⇒ T2 红
3. 缺 `[family.game_domain]` ⇒ T3 红
4. 登记表 loader 空 ⇒ T4 红
5. market 2 条 / dispatcher 1 条 ⇒ T5 红
6. 一条 game 条目改成 `declared_only` ⇒ T7 红
7. 活态：四要素齐全 + 2==2 ⇒ 绿

真树变异（手工跑一次，记录在交接）：

- 删 `domain_dispatch.rs` ⇒ T2 红
- 删一条 market JSON 条目 ⇒ T5 红
- 把 `[family.game_domain]` 整段删掉 ⇒ T3 红
- 加回一个死工具 + 改 `tool_count` ⇒ T8 红

### 5.3 诚实边界

- 门**不跑 cargo**（共享工作树，避免与他窗构建冲突）。
- 「派发器真的能执行」由 Rust 测试覆盖：
  `ensure_game_dispatchers()` 后 `spine::dispatch("NT-MIND::game::generate", ...)` 返回 Ok。
  门只保证「声明与代码锚点一致」，不据此判「执行可用」。
- 门**不查** `ensure_all()` 是否真被调用；那是 `check_tool_entrypoints.py` 的反向调用链职责。

---

## 6. 验收命令

```sh
# 门
bash plugins/scripts/check-game-plugin-wiring.sh --strict
bash plugins/scripts/check-game-plugin-wiring.sh --selftest
bash plugins/scripts/check-plugin-manifest.sh --strict
python3 plugins/scripts/ops/nt_plugins.py audit

# Rust
cargo test -p nt_core_capability_tree
cargo test -p neotrix --lib nt_game
cargo check --all-targets -p neotrix

# 分层/命名/锁
bash plugins/scripts/check-layer-deps.sh --strict
bash plugins/scripts/check-naming.sh
python3 plugins/scripts/ops/nt_lock_audit.py

# 运行时视图
cargo run -p neotrix -- capabilities --json
```

全部绿 + 变异探针红过一轮，才算完成。只跑绿不算。

---

## 7. 不做什么

1. 不把 `nt_game` 搬出 L5、不建新 crate、不做动态库。
2. 不把游戏塞进 `nt_crystal_core/plugins/`（晶体插件族是意识内核扩展）。
3. 不实现 `CrystalPlugin::dispatch`（M-3）。那是 71 个晶体插件的独立债务，
   游戏域不需要它；要做得另立 ADR。
4. 不给 `CapabilityScores` 加 `game`（没有生产写入方 = 死数据）。
5. 不把 7 个死工具登记成 `declared_only` 来凑数（那是把缺口伪装成能力面）。
6. 不做「自动把所有 market 条目生成工具」的全量开关（先 2 条，量收益）。
7. 不在本轮实现 ohmygame 的 checkpoint/undo、preview 生命周期
   （无直接消费面，只作设计记录）。

---

## 8. 风险与回滚

| 风险 | 影响 | 缓解 |
|---|---|---|
| market JSON 与 const 双写漂移 | 回退时能力消失 | 只写 JSON；现有 `json清单是编译期清单的超集` 测试守着 |
| `register_dispatcher` 在清单加载前调用 | 描述/schema 丢失 | 启动顺序：先 market 解析（进程内 OnceLock），再 `ensure_all()`；测试断言 descriptor 带 schema |
| 5 处宿主替换引入回归 | `nt capabilities` 输出变化 | P3 单独提交，前后 diff 输出；门 C7 守遗漏 |
| web 产物 JS/Rust 漂移 | 同 spec 不同终局 | spec JSON 唯一输入 + 固定 fixture + node harness 变异探针 |
| 工具面膨胀（P5） | 模型上下文成本 | 上限 N + 按 tags 截断 + 日志如实报；先 game 后全量 |
| 共享工作树他窗 WIP | 提交夹带 | 新文件为主；提交用 `nt_commit_safe.sh --declared` + `git log -S` 自查 |

回滚单位：

- P1：单文件 revert。
- P2：删 4 处登记（JSON 两条 / manifest 族 / registry 行 / dispatch 文件）+ revert 门。
- P3：恢复 5 处调用点。
- P4：HTML 导出是新增纯函数，回滚只需去掉回执字段。

---

## 9. 工作量与最小可交付

| 阶段 | 内容 | 估计 | 可独立交付 |
|---|---|---|---|
| P0 | 冻结核对 | 0.5 天 | 是（文档） |
| P1 | 清真面 | 0.5 天 | 是（行为中性） |
| P2 | 域插件登记 + 门 | 1 天 | 是（五关闭环） |
| P3 | 单一启动点 | 0.5 天 | 是 |
| P4 | web 产物 + 跨运行时 | 2 天 | 是 |
| P5 | neobot 可见面 | 1 天 | 可后置 |

**最小可交付 = P1 + P2。** 它把「删掉 25k 行插件门仍绿」变成「删掉就红」，
成本 1.5 天，不动任何业务逻辑。

---

## 10. 待用户裁定

1. 能力面是否就定 2 个（generate / play）？还是要把 `game_train` 也做成可调用能力
   （需要与背景循环共享 `GAME_LOOP` 锁）？
2. 产物落盘目录用 `artifacts/games/`，还是由调用方指定（会引入路径校验成本）？
3. P5（neobot 全量生成工具面）现在做，还是等 P2/P4 落地后再评估上下文成本？

---

## 11. 实施记录（2026-10-26 本轮）

本轮**先做 P4 的能力面**（web 产物 + 跨运行时 + 进化实验台），P1/P2 未动。理由：
P1/P2 是交付外壳（把 25k 行接上五关），P4 缺的是「产物本身」。外壳接上而产物仍是
标签时，插件化只会把一个不完整的生成器登记成 `executable`——顺序风险更大。

### 已落地

| 项 | 文件 | 证据 |
|---|---|---|
| 自包含网页产物 | `nt_generator/nt_web.rs` + `nt_web_engine.js` + `nt_web_template.html` | 7 条单测（含 `</script>` 逃逸、占位符不被二次替换） |
| 冻结评测集 + 进化实验台 | `nt_generator/nt_lab.rs` | 8 条单测（版本只增 / 严格更高 / 确定性） |
| 跨运行时对账门 | `fixtures/web_parity.json` + `plugins/scripts/ops/nt_game_web_parity.mjs` | 33 状态逐字节一致；3 变异全判红 |
| 生产接线 | `mcp.rs` 的 `game_generate` 增 `evolve` / `export`；`nt_mcp_server.rs` schema | 4 条工具级单测 + 快照门绿 |

### 仍然未做（P1/P2/P3/P5）

- **7 个死工具仍在注册表里**（`game_list` / `game_create` / `game_step` / `game_observe` /
  `game_legal_actions` / `game_train` / `game_metrics`），`tool_count() == 9` 仍成立。
  它们不出现在 `tools/list`（生产面只取 2 个），但会在 P1 清掉——**不要在 P2 之前
  把它们登记成能力**。
- **市场清单 / 域登记 / 单一启动点**（P2/P3）未动：`config/market-manifest.json` 仍无
  game 条目，`entry/domain_plugins.rs` 未加装载。
- **P5（neobot 工具面）** 未动。

### 对 §10 裁定的影响

1. 能力面仍建议 2 个：`game_generate`（含 `evolve` / `export`）与 `game_play`。
   `evolve` 走进程内评测，不需要会话态。
2. 产物落盘：本轮 `export=web` 直接把 HTML 放回执，**没有写盘**。若要落盘，建议由
   调用方指定目录（L5 保持无 I/O），入口层只做「写文件 + 回 sha256」。
3. `game_train` 仍不建议做成跨进程能力：`Lab` 是纯函数，长任务语义与 MCP 的无状态
   回执不匹配；要做就做成 `evolve` 这种「一次调用跑完 N 轮」的形态。
