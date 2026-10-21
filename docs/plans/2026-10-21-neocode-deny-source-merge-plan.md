# neocode 两套 deny 源合并施工单（一处判定，三处消费）· 2026-10-21

status: plan
date: 2026-10-21
owner: neotrix 架构窗（只读取证窗产出）

> 目标：把「运行时 `PermissionSystem`」与「config `[rules]`」两套 deny 源收敛成**一处判定**，
> 让暴露面（工具表进模型）与执行期（工具真跑）**恒一致**。
> 依据：裁决 `docs/architecture/neocode/NEOCODE-ADJUDICATION-2026-10-21.md` **B3**（含 B3-1/B3-2/B3-3 三条前置）。
> 待办条目：`TODO.yml` 的 `neocode-deny-source-merge`（status=pending，priority=high）。
> 行号基准：**HEAD = `73a7569cd`**（2026-10-21 13:20 实测；同窗他人在 13:16 提交过 `a10209f41` ⇒ 行号会漂，执行窗须按符号名重新定位）。

---

## 问题

config `[rules]` 的 deny 规则**进不了暴露面**：被 config deny 的工具，其**名称与描述仍然进模型请求**，
模型照样照着描述去尝试调用，只是执行期会被拦。⇒ 用户「配了以为生效」，模型侧却是「看见了但用不了」。

两套源各管一半路径：

| 源 | 判据 | 消费面 | 生产实况 |
|---|---|---|---|
| 运行时 `PermissionSystem` | `check(tool)` 前缀匹配首胜（`permissions.rs:56-63`） | 暴露面（`nt_agent_exec.rs:908-917`）＋ 执行期（`nt_agent_exec.rs:533`/`:728`） | **deny 恒空**（见 §1 F1） |
| config `[rules]` | `evaluate_file`（`nt_neocode_config.rs:828-830`） | **仅** CLI 侧 exec/run（`nt_neocode.rs:1219`/`:1256`） | agent 路径**零消费者** |

⇒ 合并不是形式统一，是**行为修正**：config 是生产中唯一真能 deny 的源，而它恰好没接到暴露面。

---

## 目标

规则 crate 内**一处纯函数**给出工具档位，暴露面 / 执行期 / 权限报告**三处消费**：

1. 暴露面：config deny 的工具**名字与描述都不进模型请求**（含 `Tool(spec-glob)` 行的保守处理）。
2. 执行期：config deny 的工具**真被拦**（不靠运行时表）。
3. 报告面：`neocode permission` 打印的档位与前两处**同一口径**。

---

## 影响面

- 规则 crate：`crates/nt-neocode-rules/`（`nt_neocode_permission.rs` / `nt_neocode_config.rs` / `lib.rs`）。
- core 侧（仅 5 个文件，清单封闭，见 §3.2）：`nt_io_neocodex/permissions.rs`（降为门面）、
  `nt_io_neocodex/agent/nt_agent_types.rs`（注入规则配置）、`nt_io_neocodex/agent/nt_agent_exec.rs`（暴露面＋执行期）、
  `nt_io_neocodex/stream.rs`（`interactive_check` 调用点）、`bin/nt_neocode.rs`（CLI 侧共用合序核）。
- 用户可见面：`neocode.toml` 的 `[rules]` 工具名词汇（**新增** agent 侧工具名，见 §5 风险⑤）。
- 不在影响面：L0–L6 层归属（rules crate 非层内 crate，core 依赖它已存在：`nt_agent_exec.rs:17`）、
  另外 3 个同名字段集不同的 `PermissionLevel`（`nt_memory_types.rs:12` / `nt_agent_card.rs:90` / `pipeline/nt_types.rs:28`）。

---

## 约束

- `#![forbid(unsafe_code)]`；生产代码禁 `unwrap`/`expect`/`panic!`；错误用 `?` 传播。
- 纯规则面必须**无 I/O**（rules crate 定位）：合并判定不得读文件、不得读 stdin、不得读环境变量。
- 合序**不得依赖 config 的落盘序或书写序**（B3-3）。
- 不造第二套 SSOT：判定语义**只许一处**（`resolve_tool_level`）。
- 文件归属：core 侧改动**清单封闭**；`nt_agent_exec.rs` 正被他人改动 ⇒ 开工前先 `git status`＋`find -mmin -10` 复核。
- 新门必须先证明自己会失败（自研判据首版不得采信）。

---

## 未决问题

- **Q1（工具名词汇）**：agent 侧工具在 `[rules]` 里叫什么？推荐 `read→Read` / `search→Grep`+`Search` /
  `write→Write` / `edit→Edit` / `shell→Bash`+`Shell` / `code_context→CodeContext` /
  `mcp_call→McpCall` / `mcp_list→McpList`（§2.4）。⛔ 须用户点头，否则 config 写法与文档/报告三处要一起改。
- **Q2（`Exec`/`Run` 是否映射到 agent 的 `shell`）**：推荐**不映射**（§5 风险⑤）；若用户要求映射，
  须同时定「spec 口径」（CLI 的 `Exec` spec＝backend 名，agent 的 `shell` spec＝命令行 ⇒ 同一规则行语义不同）。
- **Q3（config 的 `allow` 表在 agent 路径上是否应当提权）**：本单按**地板语义**设计（config 只能收窄，
  §2.3）；若要 allow 可提权，则与 crate 既成原则「规则 Allow 永不抬高地基」（`nt_neocode_permission.rs:501`）冲突 ⇒ 须改原则，不是改本单。
- **Q4（默认配置加载器放哪）**：rules crate 无 `dirs` 依赖（`Cargo.toml` 实测无），`HOME` 口径与
  `dirs::home_dir()` 在 Windows 上不等价 ⇒ 见 §4 步 0 的两条选项。

---

## §0 现状事实（代码面实测，实施前请复核）

### 0.1 运行时源（core）

`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs`（全文 102 行）

| 符号 | 位置 | 实测语义 |
|---|---|---|
| `PermissionLevel{Allow,Deny,Ask}` | `:3-8` | `#[derive(Debug, Clone)]`（无 `PartialEq`） |
| `PermissionSystem` | `:10-13` | `pub permissions: Vec<(String, PermissionLevel)>` ＋ `pub default_level` |
| `new()` | `:22-34` | 默认表：`read`/`search`/`write`/`edit`⇒`Allow`，`shell`⇒`Ask`；`default_level = Ask` |
| `policy_gate(tool, mode)` | `:40-54` | `Allow`⇒true；`Deny`⇒false；`Ask`⇒`!matches!(mode, "manual"｜"accept_edits"｜"acceptEdits"｜"plan")` |
| `check(tool)` | `:56-63` | **前缀匹配首胜**（`tool.starts_with(pattern)`）；未命中 ⇒ `default_level` |
| `set(tool, level)` | `:65-71` | 已有则改，否则追加 |
| `interactive_check` | `:73-87` | **本文件唯一 I/O 段**（阻塞读 stdin） |

### 0.2 规则源（rules crate）

`crates/nt-neocode-rules/src/nt_neocode_permission.rs`（1064 行）

| 符号 | 位置 | 实测语义 |
|---|---|---|
| `Risk{Read,Write,Execute}` | `:136-143` | 风险三档（按动作，不按工具） |
| `can_act(risk, preset)` | `:156-161` | `Plan` 下 `Write`/`Execute` 一律 false |
| `ToolCall{tool, spec}` | `:261-264` | 规则层唯一输入形状 |
| `Decision{Allow, Ask(AskScope), Deny}` | `:278-282` | 规则裁决 |
| `Policy{deny,ask,allow}` | `:299-303` | 借用视图 |
| `rule_matches` | `:307-324` | `"Tool"` 精确名；`"Tool(glob)"` 工具名＋参数 glob；`"*"` 全中；畸形不中（fail-closed） |
| `last_hit` | `:331-333` | `rposition` ⇒ 表内末胜（**下标本身未被任何调用方使用**，见 §1 F2） |
| `evaluate_slices` | `:339-355` | L1 跨表 `deny > ask > allow`；L2 表内末胜 |
| `gate_exec` | `:504-518` | 地基（`can_act`）在前，规则覆盖在后；tool 名硬编码 `"Exec"`（`:512`），spec＝backend |
| `gate_exec_auto` | `:525-539` | 同序；`Ask` 转自动但须打 note |
| `gate_run` | `:558-572` | tool 名硬编码 `"Run"`（`:566`）；`:556-557` 明注「写给 `Exec` 的行**不**管 `run`」 |

`crates/nt-neocode-rules/src/nt_neocode_config.rs`（1506 行）

| 符号 | 位置 | 实测语义 |
|---|---|---|
| `NeocodeConfigFile` | `:84-97` | `rules_deny` / `rules_ask` / `rules_allow`：`Vec<String>` |
| `parse` 的 rules 段 | `:374-389` | 逐条 push，**保序**（文件序＝内存序） |
| `rules_section` | `:578-589` | 落盘时 `deny.sort()` / `ask.sort()` / `allow.sort()` ⇒ **落盘序 ≠ 书写序** |
| `evaluate_file` | `:828-830` | 直接转调 `evaluate_slices` |
| `config_schema` | `:720-769` | 对外文档形态：示例只写了 `"Exec(ntcode *)"` / `"Run(*)"`（`:747-752`） |

### 0.3 三处消费点

| 面 | 位置 | 现状 |
|---|---|---|
| 暴露面（工具表进模型） | `nt_agent_exec.rs:856-901`（`builtin_tool_table`，**8 个工具**）→ `:908-917`（`denied_tool_names`，**只**按 `permissions.check == Deny`）→ `:924-946`（`visible_request_tools`）→ `:1011`（写进请求） | 只读运行时表 ⇒ config deny 的工具**照旧暴露** |
| 执行期（agent 工具真跑） | `nt_agent_exec.rs:533`（react_loop）、`:728`（stream 路径）：`self.permissions.policy_gate(&name, &self.state.permission_mode)` | 只读运行时表 ⇒ config deny **不拦** |
| 执行期（CLI 流式） | `stream.rs:89`：`self.permissions.interactive_check(tool_name, input)` | 只读运行时表 |
| 执行期（CLI exec/run） | `bin/nt_neocode.rs:1219`（`gate_exec`）、`:1256`（`gate_run`）、`:1201`（`gate_exec_auto`） | 走 config ⇒ 已是唯一真能 deny 的面 |
| 报告面 | `bin/nt_neocode.rs:2904`（`cmd_permission`） | 只打 preset 矩阵，不打工具级档位 |

工具目录（`nt_agent_exec.rs:856-901`）**8 项**：`read` / `search` / `write` / `edit` / `shell` /
`code_context` / `mcp_call` / `mcp_list`；执行臂同名单（`execute_tool`，`:1079` 起）。
规则侧 tool 名词汇则是 `Exec` / `Run`（CLI）＋测试里惯用的 `Bash` ⇒ **两套命名空间**（B3-2 的根据）。

### 0.4 依赖方向

`neotrix-core/Cargo.toml:123` 已依赖 `nt-neocode-rules`；rules crate **不依赖** core ⇒ 下沉无环。
core 侧已有先例：`nt_agent_exec.rs:17` 直接 `use nt_neocode_rules::nt_neocode_agent::visible_tool_schemas;`。

---

## §1 事实核对（否定断言均用无截断枚举 ＋ 计数 ＋ 复跑命令）

### F1 运行时 deny 在生产里恒空

复跑命令（无截断，`.rs` 与文档分开计）：

```
rg -n 'permissions\.set\(' -g '!.backup/**' -g '!target/**' -g '!**/target/**' .
```

命中 **4** 处：

| 命中 | 性质 |
|---|---|
| `nt_agent_exec.rs:1512`（`set("shell", Deny)`） | `#[cfg(test)]` 内 |
| `nt_agent_exec.rs:1569`（`set("mcp_call", Deny)`） | `#[cfg(test)]` 内 |
| `NEOCODE-ADJUDICATION-2026-10-21.md` 两处 | 文档正文（非代码） |

⇒ **生产调用点 = 0** ⇒ 运行时表在生产中永不出现 `Deny` ⇒ **config 是生产中唯一真能 deny 的源**。

### F2 `evaluate_slices` 的裁决**与表内顺序无关**（B3-3 前提修正）

`nt_neocode_permission.rs:345-354` 只用 `last_hit(...).is_some()`，**丢掉了下标**；
`last_hit` 自身返回的下标在全仓**无第二个消费者** ⇒ 同一张表内的规则书写顺序**不改变裁决结果**
⇒ `rules_section` 的 `deny.sort()`（`nt_neocode_config.rs:585`）**不会**改变裁决，只会让 `last_hit` 返回的下标变样。

⇒ 结论：**合序天然与落盘序无关**，不需要额外机制去「抵消排序」。
⛔ 但 `:326-333` 的文档注释宣称「表内末胜」语义 ⇒ 施工时**不得**引入「按序取优先级 / 取最后命中规则的内容」类机制
（那会让落盘排序变成语义）。本单只依赖 `.is_some()` 语义（跨表 `deny > ask > allow`）。

### F3 复制 `PermissionLevel` 会撞同构组口径

实测（`.project-map/codemap.json`，mtime `2026-10-21T08:18:54`，含 `crates/` 共 362 个 `.rs` 文件）：

| 口径 | 现状 | 加一份同变体副本后 |
|---|---|---|
| `audit_dup_types` 同构组数 | **145** | **146**（+1） |
| `iso_extra` | **166** | **167**（+1） |
| `PermissionLevel` 枚举定义处数 | **4**（core 内 4 个，字段集各不相同 ⇒ 当前不同构） | 5（其中 2 份同构） |
| `plugins/scripts/dup-types-baseline.txt`（372 行）里 `PermissionLevel` 命中 | **0** | 1（**新组不在台账里**） |

口径更正（裁决书称之为「dup-type 门」，实测需改判）：`nt_topology.py` 是**测量/生成器**
（写 `docs/architecture/misc/misc/CODE-TOPOLOGY.md`），**不在 CI 跑点**；`nt_dup_types.py` 只扫
`neotrix-core/src`（`SRC` 定义在 `:40`）⇒ **看不见 `crates/`**。
⇒ 准确表述是「撞同构组测量口径 ＋ 台账漂移」，**不是 CI 硬门**。

### F4 既有红灯（执行窗必须先认领，否则会误判成自己的回归）

`nt_agent_exec.rs:1553` 的 `缺省权限下工具表不变` 期望 7 个工具名（`:1559`：
`read, search, write, edit, shell, mcp_call, mcp_list`），而同文件 `builtin_tool_table()`（`:856-901`）
已含 `code_context` ⇒ **8 个** ⇒ 该断言**必红**。
成因：`code_context` 由 `5033d7ab9` 加入目录与执行臂，但该测试的期望未同步。
⇒ 执行窗**第一步**先把期望补成 8 项（顺序：`read, search, write, edit, shell, code_context, mcp_call, mcp_list`），
再谈本单的改动。⛔ 本单**未跑 cargo**（任务限制）⇒ 「必红」是代码推演，不是实测。

### F5 并发占用（文件归属）

`nt_agent_exec.rs` 在 2026-10-21 13:16 被另一窗提交 `a10209f41`（code_context 索引缓存按 root 分键）；
13:20 复核：工作树对该文件**干净**，HEAD=`73a7569cd`。
⇒ 该文件是**活靶**：同文件并行改会互相吞 WIP（AGENTS.md「同文件不要两个窗口并行改」）⇒ 执行窗开工前
`git status --porcelain -- <file>` ＋ `find <file> -mmin -10` 双查。

---

## §2 目标 API（草案，放在 rules crate 内）

### 2.1 签名

```rust
// crates/nt-neocode-rules/src/nt_neocode_permission.rs

/// 运行时工具名 → 候选规则 tool 名（B3-2 映射表；空切片＝未映射）。
pub fn rule_tool_names(runtime_tool: &str) -> &'static [&'static str];

/// 规则侧单独求值（CLI 的 `Exec` / `Run` 也走这里 ⇒ 与 agent 侧同一求值核）。
pub fn resolve_rule_level(
    cfg: &NeocodeConfigFile,
    rule_tool: &str,
    spec: &str,
) -> Option<Decision>;

/// 合序核：两源取最严（`deny > ask > allow`）；一侧 `None` ⇒ 取另一侧；两侧 `None` ⇒ `None`。
pub fn merge_levels(
    runtime: Option<PermissionLevel>,
    rule: Option<Decision>,
) -> Option<Decision>;

/// 执行期总入口（有 spec）：运行时表 ＋ config 规则表 ⇒ 最严档位。
pub fn resolve_tool_level(
    runtime: &PermissionSystem,
    cfg: &NeocodeConfigFile,
    runtime_tool: &str,
    spec: &str,
) -> Option<Decision>;

/// 暴露面保守谓词（无 spec）：该工具**是否可能被** deny（运行时 deny ＋ config 的 deny 表命中可能）。
pub fn tool_maybe_denied(
    runtime: &PermissionSystem,
    cfg: &NeocodeConfigFile,
    runtime_tool: &str,
) -> bool;
```

`None` 的含义与 `evaluate_slices` 一致（`nt_neocode_permission.rs:360-361`）：**两源都无意见**
⇒ 调用方自行回落（暴露面不隐藏；执行期按运行时默认档 `Ask` 走模式策略）。

### 2.2 为什么放 rules crate

1. **纯函数、可单测、无 I/O**：符合该 crate 定位（`lib.rs:3-4`「纯规则」）。
2. **两源的数据同处一 crate**：下沉后 `PermissionSystem` 与 `NeocodeConfigFile` 都在 rules crate ⇒ 合序核不必跨 crate 取数。
3. **不造第二套 SSOT**：core 侧只保留「调用 ＋ 模式策略（`permission_mode` 字符串）」，
   判定语义只有 `resolve_tool_level` 一处 ⇒ 三处消费不可能漂。
4. **依赖方向已通**：core → rules 单向（`neotrix-core/Cargo.toml:123`），rules 不依赖 core ⇒ 无环。
5. `permission_mode`（`"manual"`/`"accept_edits"`/`"plan"`）是 **UI 模式**，与 rules crate 的 `Preset`
   （`standard`/`plan`/`full-access`）**是两套词汇** ⇒ 模式策略留在 core，rules crate 只给「档位」。

### 2.3 合序规则（deny 最严胜，不依赖落盘序）

严格度：`Deny(2) > Ask(1) > Allow(0)`。合并＝取两源中严格度更高者；一侧无意见取另一侧。

| 运行时侧 | 规则侧 | 合并结果 | 说明 |
|---|---|---|---|
| `Deny` | 任意 | `Deny` | 运行时 deny 恒优先 |
| `Allow` | `Deny` | `Deny` | **config 能压过运行时 Allow**（本单的核心修正） |
| `Allow` | `Ask` | `Ask` | config 能把读操作收紧成问询 |
| `Ask` | `Allow` | `Ask` | **config 的 allow 不能提权**（地板语义） |
| 无意见 | `Deny` | `Deny` | 规则命中即判 |
| 无意见 | 无 | `None` | 回落调用方 |

⇒ **运行时表是地板，config 只能收窄**（与 crate 既成原则「规则 Allow 永不抬高地基」`nt_neocode_permission.rs:501` 一致）。
⛔ 由此产生一个必须写进文档的后果：**config 的 `allow` 表在 agent 路径上是无效档**（不能把 `Ask` 提回 `Allow`）；
它只在 CLI 侧（无运行时源）有意义。若产品要求 allow 可提权 ⇒ 改的是原则（Q3），不是本单。

### 2.4 工具名映射表（B3-2）

放在 `nt_neocode_permission.rs`（该 crate「权限纯判定」唯一主人，`lib.rs:54`），表达为**静态表 + 查表函数**：

```rust
/// 运行时工具名 → 候选规则 tool 名（一个运行时名可有多个别名；逐个求值取最严）。
const RULE_TOOL_ALIASES: &[(&str, &[&str])] = &[
    ("read",         &["Read"]),
    ("search",       &["Grep", "Search"]),
    ("write",        &["Write"]),
    ("edit",         &["Edit"]),
    ("shell",        &["Bash", "Shell"]),
    ("code_context", &["CodeContext"]),
    ("mcp_call",     &["McpCall"]),
    ("mcp_list",     &["McpList"]),
];
```

为什么用**字符串表**而不是枚举：运行时工具目录的真身在 core（`nt_agent_exec.rs:856-901`），
在 rules crate 里再立一个 `RuntimeTool` 枚举＝**工具目录的第二主人** ⇒ 违反「单主表」（`lib.rs:48-50`），
且会再造一次同名类型。⇒ 表用字符串键，**core 侧用一条覆盖钉把漏项变红**（§4 步 2）。

显式**不**映射：`Exec` / `Run`（CLI 的委派语义）↛ agent 的 `shell`（本地 shell），
理由与 `gate_exec`/`gate_run` 的既成口径一致（`nt_neocode_permission.rs:556-557`）：各管各的，不串味。

### 2.5 暴露面保守谓词 `tool_maybe_denied` 的语义与取向

暴露面**拿不到 spec**（工具表只有名字与描述）⇒ 对 deny 表里的 `Tool(spec-glob)` 行**不可判定**。

判定：某运行时工具名 ⇒ 候选规则名集合 ⇒ 扫 **deny 表**：
- 规则是 `"*"` ⇒ 命中（任何工具都可能被拒）；
- 规则无 `(` ⇒ 规则名 == 候选名 ⇒ **确定命中**；
- 规则含 `(` ⇒ 工具名部分 == 候选名 ⇒ **可能命中**（spec 未知）⇒ 保守计入。

**取向：宁可多藏，不可少藏（fail-closed）。** `Tool(spec-glob)` 行 ⇒ 整个工具从暴露面隐藏。

代价与不对称方向（必须写进报告面文案）：
- 代价：`deny = ["Bash(git push *)"]` ⇒ 整个 `shell` 对模型不可见 ⇒ 模型失去 shell 能力（比「只禁 git push」更严）。
- 不对称方向是**安全**的：暴露面只可能比执行期**更严**（多藏）⇒ 不会出现「模型看得见、执行期才拦」的错位；
  只会「模型看不见、执行期本可放行」⇒ **少给能力，不多给权限**。
- `Ask` **不藏**（与既有口径一致：`nt_agent_exec.rs:907`「Ask 只在执行时问，藏了模型就看不到可申请的工具」）。

---

## §3 改动文件（清单封闭）

### 3.1 rules crate

| 文件 | 改什么 |
|---|---|
| `crates/nt-neocode-rules/src/nt_neocode_permission.rs` | 承接下沉的 `PermissionLevel` ＋ `PermissionSystem`（`new`/`check`/`set`/`explicit_level`/`policy_gate` 保留，**`interactive_check` 不搬**）；新增 `RULE_TOOL_ALIASES` / `rule_tool_names` / `resolve_rule_level` / `merge_levels` / `resolve_tool_level` / `tool_maybe_denied` ＋ 各自单测 |
| `crates/nt-neocode-rules/src/lib.rs` | `:143` 的 `pub use nt_neocode_permission::{…}` 增补新符号；`PermissionLevel`/`PermissionSystem` 一并再导出 |
| `crates/nt-neocode-rules/src/nt_neocode_config.rs` | 可选：新增默认路径加载器（Q4）＋ `config_schema`（`:747-752`）补一句「agent 侧工具名」说明 |

### 3.2 core 侧（5 个文件，清单外一律不碰）

| 文件 | 改什么 | 必要性 |
|---|---|---|
| `nt_io_neocodex/permissions.rs` | 降为**门面**：`pub use nt_neocode_rules::nt_neocode_permission::{PermissionLevel, PermissionSystem};` ＋ core 侧自由函数 `interactive_check(perm, tool, desc)`（原 `:73-87` 实现搬到这里） | B3-1（枚举下沉）＋ `interactive_check` 是唯一 I/O 段，不搬进「纯规则」crate |
| `nt_io_neocodex/agent/nt_agent_types.rs` | `:113` 字段区加 `pub rules_cfg: NeocodeConfigFile`；`:146` 初始化；`:157` 旁加 `with_rules_config(...)` 构造器 | 暴露面/执行期要有 config 才能判（当前 agent **完全不持有** config） |
| `nt_io_neocodex/agent/nt_agent_exec.rs` | `:908-917` `denied_tool_names` 改走 `tool_maybe_denied`；`:533`/`:728` 的 `policy_gate` 改走 `resolve_tool_level`（spec＝工具实参） | 步 4、步 5 的接线点 |
| `nt_io_neocodex/stream.rs` | `:89` 改成 core 侧自由函数调用（`interactive_check(&self.permissions, tool_name, input)`） | `inherent impl` 不能跨 crate ⇒ 必改 |
| `bin/nt_neocode.rs` | `:1219`/`:1256`/`:1201` 改走 `resolve_rule_level` ＋ 共享合序核；`:952-973` 的 `load_rules_config` 委托给唯一加载器；`:2904` `cmd_permission` 增打工具级档位 | 步 6（CLI 与 agent 共用合序核）＋ 报告面 |

> **口径说明**：任务书原文写「⛔ 不在本单里改 `nt_agent_exec.rs` 之外的 core 侧文件」，
> 但步 1（枚举下沉 ⇒ `permissions.rs` 变门面）、步 4/5（agent 需持有 config ⇒ `nt_agent_types.rs`）、
> `interactive_check` 的 inherent-impl 限制 ⇒ `stream.rs` 三处**都是必改的最小例外**。
> 本单的处理：把 core 侧范围**显式封闭**为上表 5 个文件，清单外（`nt_tui_app.rs` / `acp.rs` / `subagent.rs` /
> `nt_tui_theme` / `evolution.rs` 等）**一律不碰**；若总控坚持严格单文件口径，则步 1/4/5 需重新划界
> （例如把 config 注入挪到别处），**不得**靠在本单外顺手改 core 文件来绕过。

---

## §4 施工顺序（六步，每步独立可验证）

### 步 0（前置）：认领既有红灯

- 改：`nt_agent_exec.rs:1559` 的期望补上 `code_context`（顺序：`read, search, write, edit, shell, code_context, mcp_call, mcp_list`）。
- 判据：`cargo test -p neotrix --lib 缺省权限下工具表不变` ⇒ 绿。
- 变异证据：把期望里 `code_context` 去掉 ⇒ 见红（证明这条断言真的在比对工具表）。

### 步 1：`PermissionLevel` ＋ `PermissionSystem` **下沉**（B3-1）

- 改：
  - `crates/nt-neocode-rules/src/nt_neocode_permission.rs`：新增 `PermissionLevel`（**原样搬运** `permissions.rs:3-8`）
    ＋ `PermissionSystem`（`new`/`check`/`set`/`policy_gate` ＋ 新增 `explicit_level(tool) -> Option<PermissionLevel>`：
    **只认表内前缀命中，不含默认档** ⇒ 「运行时源有没有意见」可判）；`interactive_check` **不搬**。
  - `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs`：整文件改为门面 ＋ `interactive_check` 自由函数。
  - `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/stream.rs:89`：改调用形态。
  - `crates/nt-neocode-rules/src/lib.rs:143`：再导出。
- **不需改**的 import（门面保路径）：`nt_agent_exec.rs:14`、`nt_agent_types.rs:12`、`stream.rs:12`。
- 判据：
  - `cargo build -p nt-neocode-rules` ＋ `cargo build -p neotrix --lib` ⇒ 绿；
  - `cargo test -p nt-neocode-rules --lib` ⇒ 绿（含随迁的 `test_permission_system`，原 `permissions.rs:94-102`）；
  - 同构组口径复算 ⇒ `PermissionLevel` 枚举定义**只剩 1 处**（在 rules crate），同构组数 **145 不增**。
- 变异证据：⛔ 在 rules crate 里**保留**一份枚举定义（不删 core 的）⇒ 复算输出「同构组 +1、iso_extra +1」⇒ 红；
  反向探针：把 core 门面的 `pub use` 改回本地 `pub enum` ⇒ 同上（复算见红）。

### 步 2：工具名映射表（B3-2）

- 改：`nt_neocode_permission.rs` 加 `RULE_TOOL_ALIASES` ＋ `rule_tool_names`；
  core 侧加**覆盖钉**（放 `nt_agent_exec.rs` 的测试区）：枚举 `builtin_tool_table()` 的**每个**名字，
  断言 `rule_tool_names(name)` 非空且非空串。
- 判据：`cargo test -p nt-neocode-rules --lib rule_tool_names` 绿；
  `cargo test -p neotrix --lib 规则名映射覆盖全部工具` 绿（枚举 8 个名字）。
- 变异证据：从映射表删掉 `code_context` 一行 ⇒ 覆盖钉见红；
  再把 `rule_tool_names` 的返回值改成常量 `&["Read"]` ⇒ 覆盖钉见红。

### 步 3：合序核 ＋ 两个入口（`merge_levels` / `resolve_tool_level` / `tool_maybe_denied`）

- 改：`nt_neocode_permission.rs` 实现 §2.1 的三个函数 ＋ 单测矩阵（表驱动）：
  - 合并矩阵：runtime×rule 的 3×3（含 `None`）⇒ 每格一个断言（§2.3 的表）。
  - 序依赖测试：把 `cfg.rules_deny` 的两条规则**交换书写序** ⇒ 合并结果**必须不变**（B3-3 的钉）。
  - 保守谓词测试：`deny=["Bash(git push *)"]` ⇒ `tool_maybe_denied("shell") == true`；
    `deny=["Read"]` ⇒ `tool_maybe_denied("read") == true`、`tool_maybe_denied("write") == false`；
    `ask=["Bash"]` ⇒ `tool_maybe_denied("shell") == false`（Ask 不藏）。
- 判据：`cargo test -p nt-neocode-rules --lib resolve_tool_level` ＋ `--lib tool_maybe_denied` ＋ `--lib merge_levels` 全绿。
- 变异证据：
  - 把 `merge_levels` 改成「运行时优先」⇒ 合并矩阵见红（`runtime=Allow, rule=Deny` 必须 `Deny`）；
  - 把跨表序改成 `allow > ask > deny` ⇒ 见红；
  - 把 `tool_maybe_denied` 的含 `(` 分支改成「不计入」⇒ 保守谓词测试见红。

### 步 4：暴露面接上（config deny 的工具不进请求）

- 改：`nt_agent_exec.rs:908-917`（`denied_tool_names`）改为按 `tool_maybe_denied(&self.permissions, &self.rules_cfg, name)` 过滤；
  `nt_agent_types.rs` 加 `rules_cfg` 字段 ＋ `with_rules_config` 构造器 ＋ 在 `tui.rs:30` 的 agent 构造处注入。
- 判据（新单测，正反两例）：
  - 正例：`rules_deny = ["Bash(git push *)"]` ⇒ `visible_request_tools()` 里**没有** `shell`（名字与描述都不在）；
  - 反例：`rules_deny = ["Bash(git push *)"]` ⇒ `read` 仍在（未误删）；`rules_ask = ["Bash"]` ⇒ `shell` **仍在**（Ask 不藏）。
  - 命令：`cargo test -p neotrix --lib 可见工具表` 绿（含既有 `:1509`/`:1537`/`:1566` 三条）。
- 变异证据：把 `denied_tool_names` 的过滤摘掉（返回空表）⇒ 正例见红（与既有 `:1507` 注释里的探针同款）。

### 步 5：执行期门接上（`policy_gate` 走合序）

- 改：`nt_agent_exec.rs:533` 与 `:728` ⇒ 先 `resolve_tool_level(&self.permissions, &self.rules_cfg, &name, &args)`：
  - `Some(Deny)` ⇒ 拦（消息沿用既有 `[denied] tool ... blocked by permission mode ...` 形状，但要能看出是**规则**拒绝 ⇒ 文案带来源）；
  - `Some(Ask)` ⇒ 走既有模式策略（`manual`/`accept_edits`/`acceptEdits`/`plan` 拒，其余放行）——**语义不变**；
  - `Some(Allow)` / `None` ⇒ 按运行时默认档 `Ask` 走同一模式策略（**不回落到放行**）。
- 判据（新单测）：`rules_deny=["Bash(git push *)"]` ＋ 调 `shell` ⇒ 被拒（断言拒绝事件里的 `[denied]` 文案）；
  `rules_deny=["Read"]` ＋ 调 `read` ⇒ 被拒；无规则 ⇒ 行为与接线前逐条一致（回归钉）。
  命令：`cargo test -p neotrix --lib` 全绿 ＋ `cargo test -p neotrix --lib policy` 绿。
- 变异证据：把执行期改回只看 `self.permissions.policy_gate(...)`（摘掉合序）⇒ 新单测见红。

### 步 6：CLI 侧共用同一合序核（避免两套口径）

- 改：`bin/nt_neocode.rs:1219`/`:1256`/`:1201` ⇒ 改走 `resolve_rule_level(cfg, "Exec"|"Run", backend)` ＋ `merge_levels`；
  `:952-973` 的 `load_rules_config` 委托给唯一加载器（Q4 决策后落）；`:2904` `cmd_permission` 增打工具级档位（读同一合序核）。
- 判据：CLI 侧单测（既有 `nt_neocode.rs:3851` 的 `gate_cfg` 夹具可用）——
  `runtime=Allow` ＋ `cfg.rules_deny=["Exec(*)"]` ⇒ 合并结果必须 `Deny`（证明 CLI 与 agent 走同一核，
  而不是 CLI 另算一套）；命令 `cargo test -p neotrix --bin nt_neocode` 绿 ＋ `cargo test -p nt-neocode-rules --lib gate_exec` 绿。
- 变异证据：把 `gate_exec` 改回直接调 `evaluate_file`（绕过共享核）⇒ 「CLI 与 agent 同核」的单测见红。

---

## §5 风险表

| # | 风险 | 证据／影响面 | 处置（写进单，执行窗照做） |
|---|---|---|---|
| ① | **`PermissionLevel` 下沉动 core 侧 import 的面有多大？** | 实测：core 侧 3 个 import 行（`nt_agent_exec.rs:14`、`nt_agent_types.rs:12`、`stream.rs:12`）**不用改**（门面 `pub use` 保路径，`mod.rs:6`/`:15` 已有 `pub mod permissions;` ＋ `pub use permissions::*;`）⇒ 必改的只有 `stream.rs:89`（`inherent impl` 不能跨 crate ⇒ `interactive_check` 降为 core 侧自由函数）＋ `permissions.rs` 整文件变门面（~102 行 → ~15 行）＋ 随迁单测 | 面 = **1 文件重写 ＋ 1 调用点 ＋ 3 import 行不动**；另 3 个同名字段集不同的 `PermissionLevel`（`nt_memory_types.rs:12`/`nt_agent_card.rs:90`/`pipeline/nt_types.rs:28`）**不在本单** |
| ② | **映射表漏项 ⇒ 静默不拦？** | 漏项 ⇒ 规则侧对该工具**无意见**（`None`）⇒ 合并结果 = 运行时侧 ⇒ 运行时默认档是 `Ask`（`permissions.rs:32`）⇒ **不放行**（最坏也只是「问」，不是「准」） | 明写规则：**漏项 ⇒ 显式 Unknown ⇒ 结果不得判为 `Allow`**；另加 core 侧**覆盖钉**（步 2）把漏项变红；⛔ 不允许「映射缺失就当 Allow」的实现 |
| ③ | **`Ask` 工具在暴露面与执行期的一致性** | 暴露面：`Ask` **照旧暴露**（`nt_agent_exec.rs:907` 的既有口径）⇒ 模型看得见、可申请；执行期：合序得 `Ask` ⇒ 走模式策略（`permissions.rs:49-52`） | 两处用**同一个** `resolve_tool_level` ⇒ 暴露面的「不藏」与执行期的「问」是同一决策的两面；若合序得 `Deny` 则两处同时变（暴露面藏 ＋ 执行期拒）⇒ 恒一致 |
| ④ | **`tool_maybe_denied` 的保守性取向** | `Tool(spec-glob)` 行在暴露面**不可判定** ⇒ 两种取向：(a) 保守＝整工具藏（宁可多藏）；(b) 只在 deny 行**无** spec glob 时才藏（`Bash(git push *)` 不藏） | **选 (a) 宁可多藏不可少藏**：不对称方向安全（暴露面只会更严 ⇒ 少给能力，不多给权限）；代价＝`deny=["Bash(git push *)"]` 会让整个 `shell` 对模型不可见 ⇒ 必须在 `config_schema`（`nt_neocode_config.rs:747-752`）与 `cmd_permission` 报告里写明「暴露面按工具名保守隐藏」；(b) 与验收「config deny 的工具不出现」冲突 ⇒ 不选 |
| ⑤ | **`Exec`/`Run` 与 agent 工具**不**映射 ⇒ 口径分裂** | 用户写 `deny=["Exec(*)"]` 会以为也禁了 agent 的 shell（实际不禁） | 显式声明「两套 tool 名各管各的」（沿用 `nt_neocode_permission.rs:556-557` 的既成口径）＋ 写进 schema 与报告；⛔ 本单不擅自映射（Q2 待用户裁决） |
| ⑥ | **既有红灯被误判成自己的回归** | `nt_agent_exec.rs:1553` 期望 7 项、目录 8 项（§1 F4） | 步 0 先认领并修好，再动本单；⛔ 不要在同一次提交里混两件事（否则 diff 不可审） |
| ⑦ | **并发占用 `nt_agent_exec.rs`** | 13:16 他窗提交 `a10209f41`（§1 F5） | 开工前双查（`git status --porcelain -- <file>` ＋ `find <file> -mmin -10`）；⛔ 同文件不并行改；提交用 `git commit --only` ＋ 提交后 `git log -S` 自查归属 |
| ⑧ | **config 加载器口径（Q4）** | rules crate 无 `dirs` 依赖；`HOME` 口径与 `dirs::home_dir()` 在 Windows 不等价；CLI 现有加载器在 **binary** 里（`bin/nt_neocode.rs:952-973`）⇒ 库侧 agent 用不了 | 选「rules crate 加 `load_default()`（用 `std::env::var_os("HOME")` ＋ 两个候选路径，**照抄现有优先级**：`neocode.toml` → `neocli.toml`）」，CLI 的 `load_rules_config` 改为委托它（保留「解析失败 ⇒ 默认 ＋ stderr 警告」）；Windows 等价性记为遗留项（要等价须给 rules crate 加 `dirs` 依赖 ⇒ 属依赖裁决，不是本单） |
| ⑨ | **规则 crate 的「纯规则」定位被破** | 下沉后 `PermissionSystem` 进 rules crate；`interactive_check`（唯一 I/O）**留在 core** ⇒ rules crate 新增部分仍无 I/O | 步 1 明确：`interactive_check` 不搬；`PermissionSystem` 的其余方法全纯 ⇒ crate 定位不破；`lib.rs:46` 的「无 I/O」表述按需小修（该 crate 本就有 `nt_neocode_config::load/save` 的文件 I/O） |

---

## §6 证据（完工判据）

| 判据 | 命令 | 期望 |
|---|---|---|
| 规则 crate 全绿 | `cargo test -p nt-neocode-rules --lib` | 全绿（现有基线 494 条 + 本单新增） |
| core lib 全绿 | `cargo test -p neotrix --lib` | 全绿（含步 0 修好的 `缺省权限下工具表不变`） |
| CLI bin 全绿 | `cargo test -p neotrix --bin nt_neocode` | 全绿 |
| 暴露面验收（正反两例） | `cargo test -p neotrix --lib 可见工具表` | config deny 的工具**不出现**在请求 tools 里；Ask 仍在 |
| 执行期验收 | `cargo test -p neotrix --lib 规则拒绝` | config deny 的工具执行期被拒 |
| 合序不依赖落盘序 | `cargo test -p nt-neocode-rules --lib 序` | 交换书写序 ⇒ 裁决不变 |
| 枚举只余一处 | 见 §8 的同构组复算命令 | `PermissionLevel` 枚举定义 = 1；同构组数 = 145（不增） |
| 映射全覆盖 | `cargo test -p neotrix --lib 规则名映射覆盖全部工具` | 8 个工具名逐个有映射 |
| 不造第二套 SSOT | `rg -n 'fn resolve_tool_level\|fn merge_levels' -g '*.rs' .` | 每个符号**仅一处**定义（rules crate） |

---

## §7 不能做的事（防下一窗走偏）

1. ⛔ **不复制 `PermissionLevel`**：只**搬**（下沉）；复制会撞同构组口径（实测 +1 组、+1 iso_extra）并让
   `dup-types-baseline.txt` 出现台账外新条目（该表当前 `PermissionLevel` 命中 0）。
2. ⛔ **不让合序依赖 config 的落盘序或书写序**：`rules_section` 落盘会 `deny.sort()`（`nt_neocode_config.rs:585`）；
   合序只许依赖跨表 `deny > ask > allow` 的语义（`evaluate_slices` 的 `.is_some()` 语义）；
   ⛔ 不得引入「按序取优先级 / 取最后命中规则的内容」类机制（会让落盘排序变成语义）。
3. ⛔ **不把 config 源与运行时源并成两个判定点**：判定只许 `resolve_tool_level` 一处（暴露面 / 执行期 / 报告面三处消费）。
4. ⛔ **不在本单改 core 侧清单外的文件**：core 侧只碰 §3.2 的 5 个文件（`nt_tui_app.rs` / `acp.rs` / `subagent.rs` / `evolution.rs` / `nt_tui_theme` 等一律不碰）。
5. ⛔ **不改 `evaluate_slices` 的既成语义**（跨表序 ＋ 表内 `.is_some()`），也不改 `gate_exec`/`gate_run` 的「先地基后规则」顺序（`:499-503`/`:556-557`）。
6. ⛔ **不引入第二套权限真源模块**：不新建 rules crate 的平行 policy 模块（`lib.rs:54` 的单主表：权限纯判定主人＝`nt_neocode_permission`）。
7. ⛔ **不动另外 3 个 `PermissionLevel`**（字段集不同，非本单范围）。
8. ⛔ **不把 `Exec`/`Run` 擅自映射到 agent 工具**（Q2 未裁决前不猜）。
9. ⛔ **不在 rules crate 里放 I/O**：`interactive_check` 不搬、合并判定不读文件/环境变量/stdin。
10. ⛔ **不把「暴露面更严」当成 bug 修回**：保守隐藏是**有意取向**（§5 风险④）。

---

## §8 复跑命令清单

```bash
# ① 运行时 deny 的生产调用点（期望：生产 0；命中仅测试 + 文档）
rg -n 'permissions\.set\(' -g '!.backup/**' -g '!target/**' -g '!**/target/**' .

# ② 两处判定面的消费点全集（期望：暴露面与执行期各自只读运行时表，CLI 侧读 config）
rg -n 'policy_gate|interactive_check|evaluate_file|resolve_tool_level|tool_maybe_denied' \
   -g '*.rs' neotrix-core/src crates

# ③ 工具目录真源（期望：8 个名字，含 code_context）
rg -n '^\s+"(read|search|write|edit|shell|code_context|mcp_call|mcp_list)",' \
   neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs

# ④ 枚举唯一性（同构组复算，**只读**，不重写生成物）
make project-map            # 重建 .project-map/codemap.json（gitignored 缓存）
python3 - <<'PY'
import importlib.util
spec = importlib.util.spec_from_file_location("nt_top", "plugins/scripts/ops/nt_topology.py")
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
rs = [f for f in m.load()["files"] if f.get("lang") == "rs"]
g, dup, _, iso = m.audit_dup_types(rs)
print("groups:", len(g), "iso_extra:", iso)
print("PermissionLevel 定义处:",
      [(f["path"], it["line"]) for f in rs for it in f["items"]
       if it["name"] == "PermissionLevel" and it["kind"] == "enum"])
PY
# 期望：groups 145、iso_extra 166、PermissionLevel 枚举定义 1 处（rules crate）

# ⑤ 落盘排序的证据（rules_section 会 sort）
rg -n 'deny\.sort\(\)|ask\.sort\(\)|allow\.sort\(\)' crates/nt-neocode-rules/src/nt_neocode_config.rs

# ⑥ 表内顺序对裁决无影响的证据（evaluate_slices 只用 is_some）
rg -n 'last_hit\(' crates/nt-neocode-rules/src/nt_neocode_permission.rs

# ⑦ 既有红灯的证据（期望 7 项 vs 目录 8 项）
rg -n 'vec!\["read", "search", "write", "edit", "shell", "mcp_call", "mcp_list"\]' \
   neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs

# ⑧ 并发占用复核（文件归属）
git status --porcelain -- neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs
find neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs -mmin -10
```

---

## §9 未能核实的点（如实说）

1. **未跑 cargo**：本单是只读取证产出 ⇒ 编译绿、测试绿、各门 rc 均**未实测**；
   §1 F4「既有红灯必红」是**代码推演**（目录 8 项 vs 期望 7 项），非实测。
2. **未跑 `nt_topology.py` 本体**：它会重写 `docs/architecture/misc/misc/CODE-TOPOLOGY.md`（`OUT` 定义在 `:47`），
   故只以**只读复算**（调 `audit_dup_types` + 现读 codemap）取数；codemap mtime `2026-10-21T08:18:54`，
   若他窗此后改过代码，组数会漂 ⇒ 执行窗须先 `make project-map` 再复算。
3. **工具名词汇（Q1）与 `Exec`/`Run` 映射（Q2）未裁决**：映射表内容是**建议稿**，不是结论。
4. **`code_context` 是否该有独立规则 tool 名**：本单给了 `CodeContext`，但它是 2026-10-21 新增的工具
   （`5033d7ab9`），是否进 `[rules]` 词汇表属产品面，未裁决。
5. **`Ask` 在执行期的模式策略归属**：本单按「`permission_mode` 留在 core」设计；若裁决要把模式策略也下沉到
   rules crate，则 `Preset` 与 `permission_mode` 两套词汇必须先统一 ⇒ 属另一张单。
6. **本单未写收工交接件**（`docs/sessions/2026-10/handoff-*.md` ＋ `nt_handoff_attest.py stamp`）：
   本件是子窗只读取证产出，收工 stamp 归派单窗口 ⇒ 请派单窗在收工时补齐。
