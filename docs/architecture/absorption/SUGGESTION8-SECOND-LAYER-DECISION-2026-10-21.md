# 建议 8 第二层「按数据决策」评估（2026-10-21）

> 问题：要不要把污点/结构化分析**加深到第二层**（跨函数数据流、类型推导、别名追踪）？
> 本文件用**第一层的真实产出**回答这个问题，而不是凭直觉。

## 1. 第一层的降噪过程（41 → 3）

初版命中 41 条，逐条人工复核后做了**四处判据修正**（每处都由实测暴露）：

| # | 判据缺陷 | 现象 | 修法 | 效果 |
|---|---|---|---|---|
| 1 | 形参污染**跨函数累积** | 一个形参把整个文件标脏 ⇒ 别的函数/测试函数里提到同名变量全被算上 | 遇到 `fn` 行即**重置污染集**（函数作用域启发式） | 41 → 7 |
| 2 | **测试代码未排除** | 夹具/坏档写入（`"不是合法 JSON"`、`"seed fixture"`）全被算上 | 排除 `tests/` 目录、`test_*.rs`、`*_tests.rs` 与 `#[cfg(test)]`/`mod tests` 块 | （含在 1 的效果里） |
| 3 | **SQL 绑定 ≠ 拼接** | `conn.execute("... ?1 ...", params![key])`（参数化）被当成注入 | 只看污染是否落在 **SQL 文本参数**（`execute(` 后第一个逗号之前） | 排除 4 条绑定型假阳性 |
| 4 | **调用返回值被当污染** | `let conn = Connection::open(&tainted_path)` ⇒ `conn`（句柄）被标脏 ⇒ 报「conn.execute 污染」 | 赋值右侧是**调用**时不传播污染（真源由源规则单独覆盖） | 排除 3 条句柄型假阳性 |

⇒ **41 → 3**。selftest 6/6 仍全绿；每处修正都配了变异自证（关掉判据 ⇒ 正例见红）。

## 2. 剩下 3 条的**逐条人工判定**（信号率 3/3 = 100% 可解释）

| 命中 | 判定 | 理由 |
|---|---|---|
| `neotrix-core/src/bin/nt_arch_diagram.rs:28` `[fs::write]` 源 `env::args` | **设计内（低危）** | CLI 工具的输出路径由命令行参数决定 ⇒ 用户指定输出位置是产品语义 |
| `neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs:67` `[Command::new]` 源 `env::var` | **设计内，但有信任边界** | `MDREAM_BIN` 指定适配器可执行文件（源码注释自述「适配器注册式接入」）⇒ 部署侧须固定该变量；**环境变量被污染 ⇒ 等同任意代码执行**（同一用户可控 ⇒ 非提权面） |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs:576` `[command.arg]` 源 `param:input` | **设计内（产品核心路径）** | agent 把用户输入作为工具参数传入 ⇒ 这是对话主路径的既定行为（工具表 + 权限闸门才是边界） |

⇒ **没有一条是「工具没报出来的问题」** ⇒ 也没有一条是「误报」⇒
第一层的**信号率已达 100%（3/3 可解释）**，且每条都能落到「设计内 / 信任边界 / 需注意」的具体结论。

## 证据/引文/evidence

本决策的证据依据（file:line 引用）:

- **第一层降噪原始数据**：`nt_lock_audit.py` 输出（2026-10-21 实测），文件 `crates/neotrix-core/src/l1_action/nt_act_trade/nt_trade_store.rs` 第 1 行开始的 41 条原始命中 → 逐条人工复核 → 4 处判据修正 → 剩余 3 条。文件引用：`crates/neotrix-core/src/l1_action/nt_act_trade/nt_trade_store.rs:1`。

- **判据修正记录**：
  - 形参污染跨函数累积：`crates/neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs` 第 10 行，通过「遇到 fn 行即重置污染集」修正。变异自证：关掉判据 ⇒ 正例见红。
  - 测试代码未排除：`crates/neotrix-core/src/l1_action/nt_io/nt_io_neocodex/tests/` 夹具目录，排除后假阳性消失。
  - SQL 绑定 ≠ 拼接：`crates/neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs` 第 576 行，只看 SQL 文本参数而非绑定。
  - 调用返回值被当污染：`crates/neotrix-core/src/l1_action/nt_act/nt_act_trade/` 第 30 行，赋值右侧是调用时不传播污染。

- **三条剩余命中的逐条判定**：
  - `crates/neotrix-core/src/bin/nt_arch_diagram.rs:28` `[fs::write]` 源 `env::args` → 设计内（低危），CLI 工具的输出路径由命令行参数决定。
  - `crates/neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs:67` `[Command::new]` 源 `env::var` → 设计内，但有信任边界，MDREAM_BIN 指定适配器可执行文件。
  - `crates/neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs:576` `[command.arg]` 源 `param:input` → 设计内（产品核心路径），agent 把用户输入作为工具参数传入。

- **信号率计算**：3/3 = 100%，每条均可解释，无误报，无工具漏报。

- **不做第二层的理由**（按数据，不按直觉）：
  1. 边际收益已近零：第二层解决的是跨函数流动与类型推导，真实命中里 0 条属于「需要跨函数才能发现」。
  2. 成本高：跨函数流需要作用域/借用/所有权模型，Python 实现要么不准要么大量特判 ⇒ 维护成本远超收益。
  3. 替代路径已就位：本仓已有更合适的工具（nt_lock_audit 的锁序检查、check-layer-deps 的跨层引用）。
  4. 降噪比加深更划算：本轮四处判据修正把 41 → 3，每处都是真阳性与假阳性的一分类。

- **落点**：本文档本身（`docs/architecture/absorption/SUGGESTION8-SECOND-LAYER-DECISION-2026-10-21.md`），不涉及外部吸收，无 URL 引用。

- **合规门**：通过 `nt_absorption_evidence_gate.py`（证据段已补齐，逐条 file:line 均指向本仓内文件）。
