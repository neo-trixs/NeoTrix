//! DataCell 运行时 —— 有限基 recipe 的执行器（2026-10-20 P1 试点；P2 补多 op / 配额 / 第二 recipe）。
//!
//! ADR：[`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`]
//! §6.1（CellManifest）/ §4.5.7（熵：`H_basis` 主棘轮，`H_cache = |recipes|` 有界）/
//! §7.2（`check-cell-manifest` / `check-entropy`）。
//!
//! ## 为什么需要它
//!
//! `config/cell-manifests/` 若只有 JSON 而没有执行器，schema 门就只是
//! 「文件长得像 recipe」—— 正是本仓反复踩的「绿色≠有效」。本模块把
//! **`term = p.pure.kernel` + 封闭 `pipeline` 动词** 真的接进脊柱：
//! 清单是数据，执行是代码，两者同源可对账。
//!
//! ## pipeline 的组合语义：合取（AND）
//!
//! - `pipeline` 是**有序的 op 列表**，每个 op 是**纯谓词**（无副作用、可重放）；
//! - 所有 op 作用在**同一个输入对象**上（不是流水线的上下传递 —— 没有中间态）；
//! - 结果**合取**：全部为真 ⇒ `{"match": true}`；**确定**任一为假 ⇒ `{"match": false}`；
//! - **任一 op 无法判定 ⇒ `Err`**（fail-closed）：把「判不了」说成「不匹配」
//!   就是冒充「已判过」；只有**确定**为假才允许返回 `match: false`。
//!   ⇒ 求值**不短路**：即使前面已有假 op，后面的 op 仍要跑完，
//!   否则「后面的 op 缺字段」会被前面的假掩盖成 `false`。
//!
//! ## 动词闭集（纯，闭集，不得随意扩）
//!
//! | 动词 | 语义 | 端口 |
//! |---|---|---|
//! | `flow_match` | 复用既有纯谓词：port/proto/host 三元组 | `flow.match.v1` |
//! | `field_match` | 输入对象**某字段**的谓词（`equals`/`exists`/`gte`/`in`/`len_gte`/`len_lte`/`lte`/`prefix`） | `field.match.v1` |
//! | `policy` | **策略求值**：清单里的规则表（**数据**）⇒ 同事件**首个命中** ⇒ 三值裁决（`allow`/`warn`/`block`） | `policy.match.v1` |
//!
//! 混用两种**布尔**动词 ⇒ 端口 `flow.field.match.v1`（端口由动词集合唯一决定，见
//! [`port_for_verbs`]）；`policy` **不与布尔动词混用**（理由见「`policy` 动词」）。
//!
//! ### 长度比较符 `len_lte` / `len_gte`（2026-10-21 裁决五新增）
//!
//! **为什么必须加**：长度准入（input length admission）是**纯布尔谓词**
//! （`max_length` 阈值），但既有比较符**只能比值、不能比长度**
//! （`gte`/`lte` 比的是数值本身）⇒ 没有长度比较符，第一条诚实的纯 recipe
//! （长度准入切片）就写不出来。
//!
//! **精确语义**（闭集只按真实需要增长 ⇒ 只加这两个，不顺手加别的）：
//! - 字段必须**存在**（缺 ⇒ `Err`，fail-closed）；
//! - 字段必须是**字符串**（非字符串 ⇒ `Err`，fail-closed —— 不做隐式转换，
//!   因为「长度」对数字/数组没有唯一定义）；
//! - 阈值必须是**非负整数**（装载期校验；负数/小数 ⇒ 清单被拒）；
//! - 长度口径 = **UTF-8 字节数**（`str::len()`）⇒ 与 legacy
//!   `LengthValidator` 的 `input.len()` **同口径**（差在哪见「诚实缺口」）。
//!
//! **闭集纪律**：Python 门 [`plugins/scripts/ops/nt_basis_audit.py`] 与本模块的
//! [`PURE_OPS`] / [`FIELD_CMP_OPS`] / [`POLICY_ACTIONS`] **必须逐字一致**（门会
//! **回读本文件的常量**做交叉核对，解析不出来即判红）：清单写新动词而运行时悄悄
//! 忽略 ⇒ 假 recipe；运行时多认一个动词而门不认 ⇒ 门形同虚设。
//!
//! ### `policy` 动词：策略即数据（2026-10-21 裁决后新增）
//!
//! **为什么需要它**：幻方 K-G（`cognition.policy.v1`）的 legacy 后端是
//! `nt_hook_rules::nt_hook_eval`，其语义是「**同事件规则中首个命中** +
//! **三值**（`Warn` / `Block` / 无命中=放行）」⇒ **纯合取谓词表达不了**：
//! 合取只能给出一个 bool（分不出档），也没有「首个命中」这个**次序**语义
//! ⇒ 这正是上一轮把 K-G 判否的根因之一。
//!
//! ⇒ 本轮的做法：**把策略的表达力做成运行期的一个闭集动词**（`policy`），
//! 规则**作为数据**写在清单里（不写 Rust）⇒ **策略即数据** ⇒ 规则集可变、
//! 行为可对账 ⇒ K-G 才有机会落 **hybrid / derived**。
//!
//! **精确语义**（规则字段 / 匹配方式 / 首命中 / 无命中 / 三值映射）：
//! - **输入**：对象 `{"event": String, "text": String}` —— 两个字段都**必填**、
//!   都**必须是字符串**；出现其它字段 ⇒ `Err`（fail-closed，与既有 recipe
//!   同一口径：输入字段集 = op 用到的字段集）。
//! - **规则**：清单里 `op: "policy"` 的 `rules` 数组，**数组顺序即优先级**；
//!   每条规则 = `{id, event, action, contains?}`：
//!   - `id`：非空字符串（**规则身份** ⇒ 输出的 `matched_rule` 可机器核）；
//!   - `event`：非空字符串，**精确相等**匹配（大小写敏感）；
//!   - `action`：**`warn` / `block`**（闭集 [`POLICY_ACTIONS`]）；
//!   - `contains`：可选字符串，**子串**匹配（大小写敏感）；**空串 = 无条件命中**
//!     （与 legacy 空 `pattern` 同义）。
//! - **求值**：按规则数组顺序扫描 ⇒ **第一个**「`event` 相等 **且**（`contains`
//!   为空 **或** `text` 含该子串）」的规则命中 ⇒ 取它的 `action`；
//! - **无命中 ⇒ `allow`**（`matched_rule` = `null`）。
//!
//! **与 legacy `nt_hook_eval` 的可观测行为差异（逐条）**：
//!
//! | 维度 | legacy `nt_hook_eval` | 本动词 | 判定 |
//! |---|---|---|---|
//! | 事件匹配 | `r.event == event`（精确、大小写敏感） | 同 | **一致** |
//! | 条件匹配 | `r.pattern.is_empty() \|\| text.contains(r.pattern)` | 同（`contains` 缺省/空串 = 无条件） | **一致** |
//! | 命中选取 | 过滤后取**第一个** | 同（按 `rules` 数组顺序） | **一致** |
//! | 无命中 | `None` ⇒ 调用方解释为放行 | `allow`（显式三值之一） | **一致**（观察到的行为相同） |
//! | 动作集合 | `NtHookAction = {Warn, Block}`（**没有 Allow 变体**） | 规则动作闭集 = `{warn, block}`；`allow` **只**由「无命中」产生 | **一致**（且更保守，见下） |
//! | 规则身份 | 无（`NtHookRule` 只有 event/action/pattern） | 规则必须带 `id` | **扩展**（`matched_rule` 需要可核身份；**不改变裁决**） |
//! | 输出形状 | `Option<NtHookAction>`（二值 + `None`） | `{action, matched_rule}`（三值 + 命中规则 id） | **扩展**（**不压成 bool**：压了就丢掉 legacy 的分档语义 = 谎报覆盖度） |
//! | 事件词汇表 | `nt_hook_eval` **不查** `NT_HOOK_EVENTS`（`nt_event_known` 只是给调用方的辅助函数） | 同（**不查**） | **一致**（含「事件名写错 ⇒ 静默放行」这个 legacy 缺口，见「诚实缺口」） |
//!
//! ⛔ **为什么规则动作闭集里没有 `allow`**：legacy 的「放行」= **没有规则命中**。
//! 若允许规则显式写 `allow`，则「首个命中 = allow」会**屏蔽**后面的 `block` 规则
//! ⇒ 制造**静默策略洞**（比 legacy 更宽松 = 更危险）⇒ 装载期直接拒。
//!
//! ### 输出形状随动词变化（混合 pipeline 的契约）
//!
//! **输出形状由 pipeline 的动词集合唯一决定**：
//! - 动词集合 ⊆ `{field_match, flow_match}` ⇒ `{"match": bool}`（**不变**）；
//! - 动词集合 = `{policy}` ⇒ `{"action": "allow"|"warn"|"block",
//!   "matched_rule": String|null}`。
//!
//! ⛔ **`policy` 与布尔谓词动词不得混用**（装载期拒）：`policy` 产出**三值**、
//! 布尔谓词产出 **bool** ⇒ 「合取」在这两者之间**没有定义**（门开 = 放行？
//! 门不开 = 拒绝？两说都不成立于 legacy）⇒ 允许混用就必须**发明**一条组合规则
//! （= 谎报语义）⇒ 宁可**拒装载**，也不发一条语义不明的 recipe。
//! ⇒ 所以**混合 pipeline 的输出契约 = 不存在**（不是「未定义」，是「装载期被拒」）。
//!
//! ## `H_cache` 配额（运行期强制，不是台账上的死数字）
//!
//! `cache.max_recipes` / `cache.max_ttl_s` 的**唯一来源**是
//! `config/capability-basis.json`（路径可用环境变量 `NT_CAPABILITY_BASIS` 覆盖）。
//! - 超配额 ⇒ **整批拒绝装载**（fail-closed），错误里带**具体数字**；
//! - `cache.ttl_s > max_ttl_s` ⇒ **拒绝该清单**（`Err` 带原因）；
//! - 基台账读不到 ⇒ **拒绝装载**（不拿硬编码默认值悄悄兜底 —— 那会让
//!   「配额闸门」在没人注意时变成永远绿灯）。
//!
//! ## fail-closed
//!
//! 清单缺字段 / 未知 `pipeline.op` / 未知 op 参数 / 非 `p.pure.kernel` /
//! 缺 cache / TTL 超限 / 输入类型不对 / 输入缺字段 ⇒ 一律 `Err`，
//! 绝不返回 `{"match": false}` 冒充「已判过」。
//!
//! ## 切片声明 `implements`（2026-10-21 裁决新增）
//!
//! **两套命名空间**（ADR §4.8 裁决一）：清单的 `provides` 是**实例端口**
//! （`field.match.v1` 等，由 pipeline 动词集合派生 ⇒ **多个实现可共享同一实例
//! 端口，身份靠 recipe id**）；**契约端口**（`perception.guard.v1` 等 16 族）
//! 由幻方台账唯一定义 ⇒ recipe 用 `implements` **引用**它：
//!
//! ```json
//! "implements": {"contract": "perception.guard.v1", "slice": "input_length_admission"}
//! ```
//!
//! - **可选字段** ⇒ 老 recipe（`nt.flow_filter.pure` / `nt.field_filter.pure`）
//!   没有它也**继续合法**（向后兼容：不声明切片 = 不声称落进任何格，诚实）。
//! - **运行期只校验形状**：两段都非空、不得有未知键（`deny_unknown_fields`）。
//!   ⛔ 运行期**不**校验 `contract` 是否属于 16 族之一 —— 那是**门**的事
//!   （运行期硬编码 16 族名单 = 把台账抄进代码，台账一变就得改代码）。
//! - **落进生产面**：`PluginRecord.summary` 里带 `[implements <contract>#<slice>]`
//!   ⇒ 登记后的插件名录**看得见**这条声明（为什么放 `summary` 而不是
//!   `capabilities`/`payload_contract`，见 [`DataCell::to_plugin_record`]）。
//!
//! ## 已知捷径
//!
//! `shortcut: 试点不做 memoization` —— 纯谓词是 O(1)，缓存只会增加锁与失效面；
//! 清单里的 `cache` 目前是**声明 + 配额闸门**（`ttl_s`/`max_recipes` 已被强制），
//! 等出现昂贵/非纯 recipe 时再把缓存接到执行路径。
//!
//! ## 诚实缺口（不要当成「已完成」）
//!
//! - **幻方仍无格子长出来**：recipe 的端口是**实例端口**（`flow.match.v1` /
//!   `field.match.v1`），与幻方 16 格的**契约端口**（`perception.*` /
//!   `cognition.*` / `action.*` / `evolution.*`）**逐字不同** ⇒ 幻方台账的
//!   `derived` 仍为 0（16 格全是 legacy）。投影靠 `implements` 声明
//!   （`nt.input_length_gate.pure` 声明 `perception.guard.v1#input_length_admission`），
//!   但**台账与门在另一条并行流** ⇒ 本流**不改台账**。
//! - **长度切片 ⇔ `LengthValidator` 不是完全等价**（不许含糊成「等价」）：
//!   legacy `LengthValidator` 校验**整段输入**长度并产出
//!   `InputViolation{severity}`；本 recipe 只校验**声明字段**长度并产出
//!   `{match: bool}` ⇒ 阈值也是**清单里烤死的常量**（4096），不是调用方传入的
//!   `max_length` ⇒ 切片只能声称覆盖「声明字段的长度准入」这一子集。
//! - **没有 term 类型检查器**：本模块只认 `term = p.pure.kernel` + 封闭动词，
//!   `seq`/`bind`/`guard` 等法则的项语言检查仍未做（ADR §7.2 的 P2 项）。
//! - **`requires` 不支持**：纯 recipe 不得声明外部依赖；跨 recipe 组合未实现。
//! - **`policy` 只覆盖 K-G 的一半**：幻方 K-G（`cognition.policy.v1`）的 legacy
//!   后端有**两个**：`nt_hook_rules`（首个命中 + 三值 ⇒ 本动词覆盖）与
//!   `nt_policy_sequence`（**相邻对扫描 + BFS 最短有害路径** ⇒ **不在**本动词的
//!   表达力内：那是**序列/图**语义，不是「事件 + 文本 + 规则表」语义）。
//!   ⇒ 本 recipe 只能声称覆盖「规则级策略求值」这**一个切片**；
//!   **K-G 不得因此被标成 `derived`**（序列切片仍由 legacy 承担 ⇒ 最多 `hybrid`）。
//! - **`policy` 不查事件词汇表**：与 legacy `nt_hook_eval` 一致（它也不查
//!   `NT_HOOK_EVENTS`）⇒ **事件名写错 ⇒ 静默放行**（无规则命中 = `allow`）。
//!   这是**继承自 legacy 的缺口**，本轮不发明新语义去「修」它（⇒ 行为漂移风险）。
//! - **`policy` 与布尔动词不可混用**：见「输出形状随动词变化」⇒ 混合 recipe 在
//!   装载期被拒（这不是缺陷，是**明确不发明语义**的取舍）。
//!
//! 注册面：脊柱 id 用 `data-cell::` 前缀（与 `plugin::` 分开，`/reload` 摘
//! `plugin::` 时不会误摘 DataCell）；插件名录用同一前缀整体替换。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use nt_core_capability_tree::dispatch::BoxFuture;
use nt_core_capability_tree::spine::{
    global_spine, with_spine, CapabilityDescriptor, CapabilityExecutor, CapabilityHealth,
};

use super::nt_flow_filter::{nt_flow_matches, NtFlowPredicate};
use super::nt_plugin::{replace_crystal_plugin_records_for, PluginRecord};

/// 清单 schema（与 `nt_basis_audit.py` / ADR §6.1 同一字符串）。
pub const CELL_SCHEMA: &str = "nt.cell/v1";
/// 试点只接受这一条基 primitive；新增基 primitive 必须走 ADR，不在这里偷偷加。
pub const PURE_TERM: &str = "p.pure.kernel";
/// `flow_match` 动词产出的契约端口。
pub const FLOW_MATCH_PORT: &str = "flow.match.v1";
/// `field_match` 动词产出的契约端口。
pub const FIELD_MATCH_PORT: &str = "field.match.v1";
/// 两种**布尔**动词混用时的契约端口。
pub const FLOW_FIELD_MATCH_PORT: &str = "flow.field.match.v1";
/// `policy` 动词产出的实例端口。
///
/// ⛔ 这是**实例端口**（实现属性），**不是**幻方的契约端口 `cognition.policy.v1`
/// （ADR §4.8 裁决一：两套命名空间分离）⇒ 契约端口由清单的 `implements` 引用。
pub const POLICY_MATCH_PORT: &str = "policy.match.v1";
/// 脊柱/名录的 DataCell 命名空间（与 `plugin::` 分开，reload 不互摘）。
pub const DATA_CELL_NAMESPACE: &str = "data-cell::";
/// 默认清单目录（相对仓库根；宿主可用 `NT_CELL_MANIFESTS` 覆盖）。
pub const DEFAULT_CELL_DIR: &str = "config/cell-manifests";
/// 基台账相对路径（相对仓库根）。
pub const DEFAULT_BASIS_REL: &str = "config/capability-basis.json";
/// 基台账路径覆盖环境变量（显式指定 ⇒ 不再回退其它候选，避免掩盖操作者的错）。
pub const BASIS_ENV: &str = "NT_CAPABILITY_BASIS";

/// 纯 pipeline **动词闭集**（与 `nt_basis_audit.py` 的 `PURE_OPS` 必须逐字一致）。
///
/// 任何一侧新增动词都必须**同时**改另一侧并写明理由；否则要么门放行假 recipe，
/// 要么运行期多认一个门看不见的动词（门形同虚设）。
///
/// **2026-10-21 新增 `policy`**（ADR §4.8 裁决后的「纯策略」能力面）：策略求值
/// 不是纯合取谓词（首命中 + 三值）⇒ 做成一个闭集动词，规则当**数据**写进清单。
pub const PURE_OPS: &[&str] = &["field_match", "flow_match", "policy"];

/// `policy` 的**规则动作**闭集（与 `nt_basis_audit.py` 的 `POLICY_ACTIONS` 逐字一致）。
///
/// ⛔ 闭集里**没有 `allow`**：legacy 的「放行」= **无规则命中**
/// （`nt_hook_eval` 返回 `None`，调用方解释为放行）；若允许规则显式写 `allow`，
/// 则「首个命中 = allow」会**屏蔽**后面的 `block` 规则 ⇒ 制造静默策略洞
/// （比 legacy 更宽松 = 更危险）⇒ 装载期直接拒。
pub const POLICY_ACTIONS: &[&str] = &["block", "warn"];

/// 纯 recipe 允许登记的**坐标**闭集（`row-col`）。
///
/// **为什么从 P-G 扩到 K-G**：P1 试点期把纯 recipe 限死在 P-G（输入安全）；
/// 2026-10-21 裁决后的「纯策略」能力面要落 **K-G**（认知策略）⇒ 坐标闭集
/// 显式写成 `{P-G, K-G}`（**闭集**，不是「任意坐标都能落」）。
const PURE_COORDS: [&str; 2] = ["K-G", "P-G"];

/// 坐标的**行** ⇒ 插件名录里的组（`P` ⇒ 感知、`K` ⇒ 认知）。
///
/// 为什么要有：名录里的 `group` 说的是「这条能力属于哪一层」⇒ 硬写
/// `perception` 会把 K-G 的策略 recipe 说成感知能力（**错位**）。
fn group_for_row(row: &str) -> &'static str {
    match row {
        "P" => "perception",
        "K" => "cognition",
        _ => "perception",
    }
}

/// `field_match` 的**比较符闭集**（与 `nt_basis_audit.py` 的 `FIELD_CMP_OPS` 必须逐字一致）。
///
/// `field_match` 只是**字段谓词**，不是「任意表达式求值」：没有算术、没有函数调用、
/// 没有正则 —— 有界的比较符集合才可能让门与运行时保持一致。
///
/// **2026-10-21 新增 `len_gte` / `len_lte`**（ADR §4.8 裁决五）：长度准入是纯谓词，
/// 而既有比较符**只能比值、不能比长度** ⇒ 没有它们，第一条诚实的纯 recipe
/// （长度准入切片）写不出来。闭集**只按真实需要增长** ⇒ 不顺手加别的比较符。
pub const FIELD_CMP_OPS: &[&str] = &[
    "equals", "exists", "gte", "in", "len_gte", "len_lte", "lte", "prefix",
];

/// `flow_match` op 允许的参数键（三个维度都必须显式写出来，空数组 = 该维不限）。
const FLOW_MATCH_KEYS: [&str; 3] = ["ports", "protos", "host_prefixes"];
/// `field_match` op 允许的参数键。
const FIELD_MATCH_KEYS: [&str; 3] = ["field", "cmp", "value"];
/// `policy` op 允许的参数键（规则表**作为数据**写在清单里）。
const POLICY_KEYS: [&str; 1] = ["rules"];
/// `policy` 的一条规则允许的键（多写一个键 ⇒ 装载期拒 ⇒ 不「悄悄忽略」）。
const POLICY_RULE_KEYS: [&str; 4] = ["action", "contains", "event", "id"];

#[derive(Debug, Clone, Deserialize)]
struct CellContract {
    input: String,
    output: String,
}

#[derive(Debug, Clone, Deserialize)]
struct CellCache {
    ttl_s: u64,
    evict: String,
}

#[derive(Debug, Clone, Deserialize)]
struct CellCost {
    latency_ms: f64,
    tokens: f64,
}

/// 切片声明（清单字段 `implements`）：本 recipe 声称实现「**契约端口的某个切片**」。
///
/// ## 为什么是**可选**字段
///
/// 2026-10-21 裁决（ADR §4.8）之前的老 recipe（`nt.flow_filter.pure` /
/// `nt.field_filter.pure`）**没有**切片声明 ⇒ 它们必须**继续合法**
/// （向后兼容）。而且「不声明」是**诚实**的：没落进任何幻方格，就不该声称切片。
///
/// ## 为什么 `deny_unknown_fields`
///
/// `implements` 的形状被**写死**为 `{contract, slice}` 两段 ⇒ 多写一个键
/// （例如把 `slice` 拼成 `slcie`）必须**判红**，不能「悄悄忽略」——
/// 忽略掉拼错的键 = 声明看起来合法、实际切片没被声明 ⇒ 谎报覆盖度。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SliceClaim {
    /// **契约端口**（如 `perception.guard.v1`）—— 由幻方台账唯一定义的 16 族。
    ///
    /// ⛔ 运行期**不**校验它属于 16 族之一（那是门的事）：运行期硬编码名单
    /// = 把台账抄进代码，台账一变就得改代码 ⇒ 两处必然漂移。
    pub contract: String,
    /// **切片 id**（如 `input_length_admission`）—— 契约端口内部的具名切片。
    pub slice: String,
}

/// 一个 pipeline op 的**原始**形状。
///
/// 参数不做 serde 强类型 ⇒ 因为**不同动词的参数集不同**；统一在这里收，
/// 由 [`build_step`] 按动词逐个校验 ⇒ **未知参数 ⇒ `Err`**（不被悄悄忽略）。
#[derive(Debug, Clone, Deserialize)]
struct PipelineOp {
    op: String,
    #[serde(flatten)]
    params: Map<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct CellManifest {
    schema: String,
    id: String,
    version: String,
    row: String,
    col: String,
    tier: String,
    kind: String,
    trust: String,
    provides: Vec<String>,
    requires: Vec<String>,
    /// 切片声明（**可选**）：本 recipe 实现「哪个契约端口的哪个切片」。
    ///
    /// 老 recipe 没有它 ⇒ **向后兼容**（`Option` + `default` ⇒ 缺省即 `None`）。
    #[serde(default)]
    implements: Option<SliceClaim>,
    contract: CellContract,
    selftest: String,
    #[serde(default)]
    term: Option<String>,
    #[serde(default)]
    basis_refs: Vec<String>,
    #[serde(default)]
    pipeline: Vec<PipelineOp>,
    fallback: String,
    cache: Option<CellCache>,
    cost: CellCost,
    source_refs: Vec<String>,
    license: String,
}

/// `field_match` 的比较符（闭集，见 [`FIELD_CMP_OPS`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldCmp {
    Equals,
    Exists,
    Gte,
    In,
    /// 字符串长度 ≥ 阈值（字节数）。
    LenGte,
    /// 字符串长度 ≤ 阈值（字节数）。
    LenLte,
    Lte,
    Prefix,
}

impl FieldCmp {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "equals" => Ok(Self::Equals),
            "exists" => Ok(Self::Exists),
            "gte" => Ok(Self::Gte),
            "in" => Ok(Self::In),
            "len_gte" => Ok(Self::LenGte),
            "len_lte" => Ok(Self::LenLte),
            "lte" => Ok(Self::Lte),
            "prefix" => Ok(Self::Prefix),
            other => Err(format!(
                "未知 field_match.cmp={other:?}（闭集只有 {FIELD_CMP_OPS:?}）"
            )),
        }
    }

    /// 闭集名的稳定写法（错误信息里用）。
    fn name(self) -> &'static str {
        match self {
            Self::Equals => "equals",
            Self::Exists => "exists",
            Self::Gte => "gte",
            Self::In => "in",
            Self::LenGte => "len_gte",
            Self::LenLte => "len_lte",
            Self::Lte => "lte",
            Self::Prefix => "prefix",
        }
    }
}

/// 一个字段谓词（`field_match` 的已校验形态）。
#[derive(Debug, Clone)]
struct FieldPredicate {
    field: String,
    cmp: FieldCmp,
    /// `exists` 没有比较值 ⇒ `None`。
    value: Option<Value>,
}

/// 策略动作（**三值**）：`allow` / `warn` / `block`。
///
/// **三值的来源**（与 legacy 观察到的行为一致）：legacy 的 `NtHookAction` 其实
/// **只有** `Warn` / `Block` 两个变体，「放行」是**没有规则命中**时的
/// `None`（`nt_hook_eval` 的返回值，由调用方解释）⇒ 观察到的行为是三值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyAction {
    /// 放行：**无规则命中**（legacy：`nt_hook_eval` 返回 `None`）。
    Allow,
    /// 警告：命中 `action = "warn"` 的规则。
    Warn,
    /// 阻断：命中 `action = "block"` 的规则。
    Block,
}

impl PolicyAction {
    /// 闭集名的稳定写法（输出 JSON / 错误信息用）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Warn => "warn",
            Self::Block => "block",
        }
    }

    /// 解析**规则里的**动作：闭集只有 `warn` / `block`。
    ///
    /// ⛔ `allow` **不是**规则动作（见 [`POLICY_ACTIONS`] 的理由）：若允许，
    /// 「首个命中 = allow」会屏蔽后面的 `block` 规则 ⇒ 静默策略洞。
    fn parse_rule_action(raw: &str) -> Result<Self, String> {
        match raw {
            "warn" => Ok(Self::Warn),
            "block" => Ok(Self::Block),
            other => Err(format!(
                "未知 policy 规则动作 {other:?}（规则动作闭集只有 {POLICY_ACTIONS:?}；\
                 `allow` 只能由「无规则命中」产生）"
            )),
        }
    }
}

/// `policy` 的一条规则（**清单里的数据**，不是 Rust 代码 ⇒ 改策略不改代码）。
#[derive(Debug, Clone)]
pub struct PolicyRule {
    /// 规则身份（**必填**）⇒ 输出的 `matched_rule` 可机器核。
    pub id: String,
    /// 事件名（**精确相等**匹配；与 legacy `NtHookRule.event` 同口径）。
    pub event: String,
    /// 动作（`warn` / `block`）。
    pub action: PolicyAction,
    /// 子串条件（**空 ⇒ 无条件命中**，与 legacy 空 `pattern` 同义）。
    pub contains: String,
}

/// `policy` 的求值结果（**三值 + 命中规则**）。
#[derive(Debug, Clone)]
pub struct PolicyVerdict {
    /// 裁决动作（`allow` / `warn` / `block`）。
    pub action: PolicyAction,
    /// 命中的规则 id（无命中 ⇒ `None` ⇒ 输出 `null`）。
    pub matched_rule: Option<String>,
}

/// `policy` 步骤的已编译形态（规则表，**数组顺序即优先级**）。
#[derive(Debug, Clone)]
struct PolicySpec {
    rules: Vec<PolicyRule>,
}

impl PolicySpec {
    /// 策略求值：**按规则顺序**扫描 ⇒ 首个命中者胜出；无命中 ⇒ `allow`。
    ///
    /// 与 legacy `nt_hook_eval` 的过滤顺序**逐条一致**：
    /// `event` 精确相等 **且**（`contains` 为空 **或** `text` 含该子串）。
    fn evaluate(&self, object: &Map<String, Value>) -> Result<PolicyVerdict, String> {
        let event_raw = object.get("event").ok_or_else(|| {
            "input 缺字段 \"event\"（policy 要求 event + text 两个字段；缺字段不是「不匹配」而是「判不了」）"
                .to_owned()
        })?;
        let event = event_raw
            .as_str()
            .ok_or_else(|| "input.event 必须是字符串".to_owned())?;
        let text_raw = object.get("text").ok_or_else(|| {
            "input 缺字段 \"text\"（policy 要求 event + text 两个字段；缺字段不是「不匹配」而是「判不了」）"
                .to_owned()
        })?;
        let text = text_raw
            .as_str()
            .ok_or_else(|| "input.text 必须是字符串".to_owned())?;
        for rule in &self.rules {
            // 事件域隔离：事件不相等的规则**直接跳过**（与 legacy 的 `filter` 同序）。
            if rule.event != event {
                continue;
            }
            // 空 `contains` ⇒ 无条件命中（legacy：空 `pattern` 短路为真）。
            if !rule.contains.is_empty() && !text.contains(rule.contains.as_str()) {
                continue;
            }
            return Ok(PolicyVerdict {
                action: rule.action,
                matched_rule: Some(rule.id.clone()),
            });
        }
        // 无命中 ⇒ 放行（legacy：`None`，调用方解释为 Allow）。
        Ok(PolicyVerdict {
            action: PolicyAction::Allow,
            matched_rule: None,
        })
    }
}

/// pipeline 的一个步骤（已校验、已编译的纯谓词 / 策略表）。
#[derive(Debug, Clone)]
enum PipelineStep {
    Flow(NtFlowPredicate),
    Field(FieldPredicate),
    Policy(PolicySpec),
}

/// `H_cache` 配额（**唯一来源** = `config/capability-basis.json` 的 `cache` 段）。
#[derive(Debug, Clone)]
pub struct CacheLimits {
    /// 最多可同时装载的 recipe 数（`H_cache` 上界）。
    pub max_recipes: usize,
    /// 单个 recipe 的 `cache.ttl_s` 上界。
    pub max_ttl_s: u64,
    /// 淘汰策略（运行期只实现 `lru`）。
    pub evict: String,
}

/// 清单发现结果（成功 + 被拒 + 原因）。
#[derive(Debug, Clone, Default)]
pub struct CellDiscovery {
    /// 通过全部校验的清单。
    pub cells: Vec<DataCell>,
    /// 被拒的清单数。
    pub rejected: usize,
    /// 每条失败原因（可读）。
    pub failures: Vec<String>,
}

/// 装载报告（`register_data_cells` 的如实上报）。
#[derive(Debug, Clone, Default)]
pub struct CellLoadReport {
    /// 真正进入脊柱的 DataCell 数。
    pub loaded: usize,
    /// 被拒的清单数（校验失败 / 配额整批拒绝）。
    pub rejected: usize,
    /// 脊柱登记失败的清单数。
    pub failed: usize,
    /// 每条失败原因（可读，含具体数字）。
    pub failures: Vec<String>,
}

/// 一个可执行的纯 recipe：清单 + 预编译 descriptor + 谓词步骤。
#[derive(Debug, Clone)]
pub struct DataCell {
    manifest: CellManifest,
    descriptor: CapabilityDescriptor,
    /// 全部 pipeline 步骤（合取）。
    steps: Vec<PipelineStep>,
    /// 输入允许的字段集合（= 步骤引用的字段并集）。
    allowed_input_keys: BTreeSet<String>,
}

/// 端口由**动词集合**唯一决定（清单不能自称别的端口）。
///
/// 为什么必须绑定：端口是契约，契约错配 = 调用方拿到错误形状的结果。
/// 让清单自由声明端口 ⇒ 「清单写 A、执行给 B」这种假 recipe 就能混进来。
///
/// ⛔ `policy` **不与布尔动词混用**：三值与 bool 之间没有定义好的「合取」
/// ⇒ 混用组合在装载期被拒（这里也一并拒，不给「混出来的 recipe」发端口）。
fn port_for_verbs(verbs: &BTreeSet<String>) -> Result<&'static str, String> {
    if verbs.contains("policy") {
        if verbs.len() != 1 {
            return Err(format!(
                "policy 动词不得与其它动词混用（policy 产出三值、布尔谓词产出 bool，\
                 合取语义无定义）⇒ 动词集合 {verbs:?} 非法"
            ));
        }
        return Ok(POLICY_MATCH_PORT);
    }
    let port = if verbs.contains("flow_match") && verbs.contains("field_match") {
        FLOW_FIELD_MATCH_PORT
    } else if verbs.contains("flow_match") {
        FLOW_MATCH_PORT
    } else if verbs.contains("field_match") {
        FIELD_MATCH_PORT
    } else {
        return Err("pipeline 未声明任何已知动词".to_owned());
    };
    Ok(port)
}

/// JSON 值的「类型名」（用于「类型不符」的 fail-closed 判定）。
fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// 标量 = 非数组非对象（`equals`/`in` 的比较值只能是标量）。
fn is_scalar(value: &Value) -> bool {
    !matches!(value, Value::Array(_) | Value::Object(_))
}

/// JSON 等价（数字按数值比较，`1` 与 `1.0` 等价；其余按类型严格比较）。
fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => x == y,
            _ => a == b,
        },
        _ => left == right,
    }
}

impl FieldPredicate {
    /// 对输入对象求值；**无法判定 ⇒ `Err`**（不返回 `false` 蒙混）。
    fn evaluate(&self, object: &Map<String, Value>) -> Result<bool, String> {
        let raw = object.get(&self.field).ok_or_else(|| {
            format!(
                "input 缺字段 {:?}（field_match 要求字段存在；缺字段不是「不匹配」而是「判不了」）",
                self.field
            )
        })?;
        match self.cmp {
            // `exists` = 「该字段必须存在」的存在性守卫；键不在 ⇒ 上面的 `ok_or_else`
            // 已经 fail-closed ⇒ 这里只可能为真。
            FieldCmp::Exists => Ok(true),
            FieldCmp::Equals => {
                let expected = self
                    .value
                    .as_ref()
                    .ok_or_else(|| "field_match cmp=equals 缺 value（清单损坏）".to_owned())?;
                if json_kind(raw) != json_kind(expected) {
                    return Err(format!(
                        "input.{} 类型不符（清单要求 {}，实得 {}）",
                        self.field,
                        json_kind(expected),
                        json_kind(raw)
                    ));
                }
                Ok(values_equal(raw, expected))
            }
            FieldCmp::In => {
                let expected = self
                    .value
                    .as_ref()
                    .and_then(Value::as_array)
                    .ok_or_else(|| "field_match cmp=in 缺 value（清单损坏）".to_owned())?;
                let kind = expected.first().map(json_kind).unwrap_or("null");
                if json_kind(raw) != kind {
                    return Err(format!(
                        "input.{} 类型不符（清单要求 {} 之一，实得 {}）",
                        self.field,
                        kind,
                        json_kind(raw)
                    ));
                }
                Ok(expected.iter().any(|item| values_equal(item, raw)))
            }
            FieldCmp::Gte | FieldCmp::Lte => {
                let expected = self
                    .value
                    .as_ref()
                    .and_then(Value::as_f64)
                    .ok_or_else(|| "field_match 缺数值 value（清单损坏）".to_owned())?;
                let actual = raw.as_f64().ok_or_else(|| {
                    format!(
                        "input.{} 必须是数字（比较符 {}）",
                        self.field,
                        self.cmp.name()
                    )
                })?;
                Ok(if self.cmp == FieldCmp::Gte {
                    actual >= expected
                } else {
                    actual <= expected
                })
            }
            FieldCmp::Prefix => {
                let expected = self.value.as_ref().and_then(Value::as_str).ok_or_else(|| {
                    "field_match cmp=prefix 缺字符串 value（清单损坏）".to_owned()
                })?;
                let actual = raw
                    .as_str()
                    .ok_or_else(|| format!("input.{} 必须是字符串（比较符 prefix）", self.field))?;
                // 大小写敏感：`prefix` 是精确的前缀谓词（与 `flow_match` 的
                // 主机前缀大小写不敏感语义不同 ⇒ 这里显式写死并写进文档）。
                Ok(actual.starts_with(expected))
            }
            // 长度比较符（2026-10-21 新增）：比的是**字符串长度**，不是值。
            FieldCmp::LenLte | FieldCmp::LenGte => {
                // 阈值必须是**非负整数**（装载期已校验 ⇒ 这里只兜底「清单损坏」）。
                let limit_raw = self.value.as_ref().and_then(Value::as_u64).ok_or_else(|| {
                    format!(
                        "field_match cmp={} 缺非负整数 value（清单损坏）",
                        self.cmp.name()
                    )
                })?;
                // 阈值换到 `usize` 空间再比（`u64 → usize` 在 32 位平台上可能截断
                // ⇒ 用 `try_from` 显式失败，不静默截）。
                let limit =
                    usize::try_from(limit_raw).map_err(|_| "长度阈值超出 usize 范围".to_owned())?;
                // 字段必须是**字符串** ⇒ 非字符串 fail-closed（不做隐式转换：
                // 「长度」对数字/数组没有唯一定义，转换即等于发明新语义）。
                let actual = raw.as_str().ok_or_else(|| {
                    format!(
                        "input.{} 必须是字符串（比较符 {}）",
                        self.field,
                        self.cmp.name()
                    )
                })?;
                // 长度口径 = **UTF-8 字节数**（`str::len()`）⇒ 与 legacy
                // `LengthValidator` 的 `input.len()` **同口径**（不是字符数：
                // 字符数会让「同一段文本在两种口径下判定不同」⇒ 迁移即行为漂移）。
                let len = actual.len();
                Ok(if self.cmp == FieldCmp::LenGte {
                    len >= limit
                } else {
                    len <= limit
                })
            }
        }
    }
}

impl PipelineStep {
    /// 布尔谓词求值（`flow_match` / `field_match`）。
    ///
    /// ⛔ `policy` **不在这里**：它产出**三值**，不是一个 bool ⇒ 走
    /// [`PolicySpec::evaluate`]（装载期已禁止两者混用 ⇒ 下述分支不可达）。
    fn evaluate(&self, object: &Map<String, Value>) -> Result<bool, String> {
        match self {
            Self::Flow(predicate) => {
                let port = object
                    .get("port")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| "input.port 必须是 0..65535 的整数".to_owned())?;
                let port = u16::try_from(port)
                    .map_err(|_| "input.port 超出 u16 范围（0..65535）".to_owned())?;
                let proto = object
                    .get("proto")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "input.proto 必须是字符串".to_owned())?;
                let host = object
                    .get("host")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "input.host 必须是字符串".to_owned())?;
                Ok(nt_flow_matches(port, proto, host, predicate))
            }
            Self::Field(field) => field.evaluate(object),
            Self::Policy(_) => Err(
                "policy 步骤没有布尔语义（内部错误：装载期已禁止 policy 与布尔动词混用）"
                    .to_owned(),
            ),
        }
    }
}

/// 拒绝 op 里的未知参数（清单多写一个键 ⇒ 拒绝，不「悄悄忽略」）。
fn reject_unknown_params(
    op: &PipelineOp,
    allowed: &[&str],
    cell_id: &str,
    index: usize,
) -> Result<(), String> {
    let extra: Vec<&str> = op
        .params
        .keys()
        .filter(|key| !allowed.contains(&key.as_str()))
        .map(String::as_str)
        .collect();
    if extra.is_empty() {
        return Ok(());
    }
    Err(format!(
        "DataCell {cell_id} pipeline[{index}]（op={}）含未知参数: {:?}（允许 {:?}）",
        op.op, extra, allowed
    ))
}

/// 校验并编译 `field_match` 的比较值形状（装载期 ⇒ 清单坏在装载期暴露，不在运行期）。
fn validate_field_value(cmp: FieldCmp, value: Option<&Value>) -> Result<(), String> {
    match cmp {
        FieldCmp::Exists => {
            if value.is_some() {
                return Err("field_match cmp=exists 不得带 value 参数".to_owned());
            }
            Ok(())
        }
        FieldCmp::Equals => {
            let value =
                value.ok_or_else(|| "field_match cmp=equals 必须带 value 参数".to_owned())?;
            if !is_scalar(value) {
                return Err(
                    "field_match cmp=equals 的 value 必须是标量（字符串/数字/布尔/null）"
                        .to_owned(),
                );
            }
            Ok(())
        }
        FieldCmp::In => {
            let value = value.ok_or_else(|| "field_match cmp=in 必须带 value 参数".to_owned())?;
            let items = value
                .as_array()
                .ok_or_else(|| "field_match cmp=in 的 value 必须是数组".to_owned())?;
            if items.is_empty() {
                return Err("field_match cmp=in 的 value 数组不得为空".to_owned());
            }
            if !items.iter().all(is_scalar) {
                return Err("field_match cmp=in 的 value 数组元素必须是标量".to_owned());
            }
            let kinds: BTreeSet<&str> = items.iter().map(json_kind).collect();
            if kinds.len() > 1 {
                return Err("field_match cmp=in 的 value 数组元素类型必须一致".to_owned());
            }
            Ok(())
        }
        FieldCmp::Gte | FieldCmp::Lte => {
            let value =
                value.ok_or_else(|| format!("field_match cmp={} 必须带 value 参数", cmp.name()))?;
            if !value.is_number() {
                return Err(format!(
                    "field_match cmp={} 的 value 必须是数字",
                    cmp.name()
                ));
            }
            Ok(())
        }
        FieldCmp::Prefix => {
            let value =
                value.ok_or_else(|| "field_match cmp=prefix 必须带 value 参数".to_owned())?;
            if !value.is_string() {
                return Err("field_match cmp=prefix 的 value 必须是字符串".to_owned());
            }
            Ok(())
        }
        // 长度阈值：必须是**非负整数**（负数/小数 ⇒ 清单在**装载期**被拒，
        // 不留到运行期才发现；`as_u64` 对负数与小数都返回 `None`）。
        FieldCmp::LenGte | FieldCmp::LenLte => {
            let value =
                value.ok_or_else(|| format!("field_match cmp={} 必须带 value 参数", cmp.name()))?;
            if !value.is_number() {
                return Err(format!(
                    "field_match cmp={} 的 value 必须是数字",
                    cmp.name()
                ));
            }
            if value.as_u64().is_none() {
                return Err(format!(
                    "field_match cmp={} 的 value 必须是非负整数",
                    cmp.name()
                ));
            }
            Ok(())
        }
    }
}

/// 按动词编译一个 pipeline op；**未知动词 / 未知参数 ⇒ `Err`**。
fn build_step(op: &PipelineOp, cell_id: &str, index: usize) -> Result<PipelineStep, String> {
    match op.op.as_str() {
        "flow_match" => {
            reject_unknown_params(op, &FLOW_MATCH_KEYS, cell_id, index)?;
            let ports = op
                .params
                .get("ports")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）必须声明 ports（整数数组）"
                    )
                })?;
            let mut port_list = Vec::with_capacity(ports.len());
            for item in ports {
                let raw = item.as_u64().ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）ports 必须是 0..65535 的整数"
                    )
                })?;
                let port = u16::try_from(raw).map_err(|_| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）ports 必须是 0..65535 的整数"
                    )
                })?;
                port_list.push(port);
            }
            let protos = op
                .params
                .get("protos")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）必须声明 protos（字符串数组）"
                    )
                })?;
            let mut proto_list = Vec::with_capacity(protos.len());
            for item in protos {
                let text = item.as_str().ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）protos 必须是字符串数组"
                    )
                })?;
                proto_list.push(text.to_owned());
            }
            let host_prefixes = op
                .params
                .get("host_prefixes")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）必须声明 host_prefixes（字符串数组）"
                    )
                })?;
            let mut host_list = Vec::with_capacity(host_prefixes.len());
            for item in host_prefixes {
                let text = item.as_str().ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（flow_match）host_prefixes 必须是字符串数组"
                    )
                })?;
                host_list.push(text.to_owned());
            }
            Ok(PipelineStep::Flow(NtFlowPredicate {
                ports: port_list,
                protos: proto_list,
                host_prefixes: host_list,
            }))
        }
        "field_match" => {
            reject_unknown_params(op, &FIELD_MATCH_KEYS, cell_id, index)?;
            let field = op
                .params
                .get("field")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（field_match）必须声明非空 field"
                    )
                })?;
            let cmp_raw = op
                .params
                .get("cmp")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（field_match）必须声明 cmp（闭集 {FIELD_CMP_OPS:?}）"
                    )
                })?;
            let cmp = FieldCmp::parse(cmp_raw)
                .map_err(|e| format!("DataCell {cell_id} pipeline[{index}]（field_match）{e}"))?;
            let value = op.params.get("value");
            validate_field_value(cmp, value)
                .map_err(|e| format!("DataCell {cell_id} pipeline[{index}]（field_match）{e}"))?;
            Ok(PipelineStep::Field(FieldPredicate {
                field: field.to_owned(),
                cmp,
                value: value.cloned(),
            }))
        }
        "policy" => {
            reject_unknown_params(op, &POLICY_KEYS, cell_id, index)?;
            let rules_raw = op
                .params
                .get("rules")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    format!(
                        "DataCell {cell_id} pipeline[{index}]（policy）必须声明 rules（规则数组）"
                    )
                })?;
            // 空规则表 ⇒ 恒返回 allow ⇒ 没有判别力（清单看起来有策略、实则空壳）
            // ⇒ 装载期拒（fail-closed）。
            if rules_raw.is_empty() {
                return Err(format!(
                    "DataCell {cell_id} pipeline[{index}]（policy）的 rules 不得为空\
                     （空规则表恒返回 allow ⇒ 没有判别力）"
                ));
            }
            let mut rules = Vec::with_capacity(rules_raw.len());
            for (rule_index, rule_raw) in rules_raw.iter().enumerate() {
                let label = format!("DataCell {cell_id} pipeline[{index}].rules[{rule_index}]");
                let rule = rule_raw
                    .as_object()
                    .ok_or_else(|| format!("{label} 必须是 object"))?;
                // 未知键 ⇒ 拒（不「悄悄忽略」⇒ 拼错的键 = 规则形状其实不对）。
                let extra: Vec<&str> = rule
                    .keys()
                    .map(String::as_str)
                    .filter(|key| !POLICY_RULE_KEYS.contains(key))
                    .collect();
                if !extra.is_empty() {
                    return Err(format!(
                        "{label} 含未知键: {extra:?}（允许 {POLICY_RULE_KEYS:?}）"
                    ));
                }
                // `id` / `event`：必须**非空白**，但**不做 trim**（存原值）——
                // legacy 的 `NtHookRule.event` 是**原样比较**的，trim 会在规则侧
                // 悄悄改写匹配语义（" PreToolUse " 本来不匹配 "PreToolUse"）。
                let id = rule
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|text| !text.trim().is_empty())
                    .ok_or_else(|| {
                        format!("{label} 必须声明非空 id（规则身份 ⇒ matched_rule 可机器核）")
                    })?;
                let event = rule
                    .get("event")
                    .and_then(Value::as_str)
                    .filter(|text| !text.trim().is_empty())
                    .ok_or_else(|| format!("{label} 必须声明非空 event"))?;
                let action_raw = rule.get("action").and_then(Value::as_str).ok_or_else(|| {
                    format!("{label} 必须声明 action（闭集 {POLICY_ACTIONS:?}）")
                })?;
                let action = PolicyAction::parse_rule_action(action_raw)
                    .map_err(|e| format!("{label} {e}"))?;
                // `contains` 可选；缺省 = 空 = **无条件命中**（legacy 空 pattern 同义）。
                let contains = match rule.get("contains") {
                    None => String::new(),
                    Some(Value::String(text)) => text.clone(),
                    Some(other) => {
                        return Err(format!(
                            "{label} 的 contains 必须是字符串（实得 {}）",
                            json_kind(other)
                        ))
                    }
                };
                rules.push(PolicyRule {
                    id: id.to_owned(),
                    event: event.to_owned(),
                    action,
                    contains,
                });
            }
            Ok(PipelineStep::Policy(PolicySpec { rules }))
        }
        other => Err(format!(
            "DataCell {cell_id} pipeline[{index}] 未知 pipeline.op={other:?}（闭集只有 {PURE_OPS:?}）"
        )),
    }
}

/// 定位基台账文件。
///
/// 顺序：`NT_CAPABILITY_BASIS`（显式覆盖）→ cwd → 可执行文件旁 → 源码树。
/// 显式覆盖**不回退**：覆盖写错路径时必须报错，不能悄悄换个源继续跑。
fn find_capability_basis() -> Option<PathBuf> {
    if let Some(raw) = std::env::var_os(BASIS_ENV) {
        let trimmed = raw.to_string_lossy().trim().to_owned();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(DEFAULT_BASIS_REL));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join(DEFAULT_BASIS_REL));
            candidates.push(parent.join("../").join(DEFAULT_BASIS_REL));
            candidates.push(parent.join("../../").join(DEFAULT_BASIS_REL));
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest_dir.join("../").join(DEFAULT_BASIS_REL));
    candidates.push(manifest_dir.join("../../").join(DEFAULT_BASIS_REL));
    candidates.push(manifest_dir.join("../../../").join(DEFAULT_BASIS_REL));
    candidates.into_iter().find(|path| path.is_file())
}

/// 从指定路径读基台账的 `cache` 段 → 配额（**读不到 ⇒ `Err`**，不兜底默认值）。
pub fn load_cache_limits_from(path: &Path) -> Result<CacheLimits, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取基台账 {} 失败: {e}", path.display()))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| format!("解析基台账 {} 失败: {e}", path.display()))?;
    let cache = value
        .get("cache")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("基台账 {} 缺 cache 段", path.display()))?;
    let max_recipes = cache
        .get("max_recipes")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            format!(
                "基台账 {} 的 cache.max_recipes 必须是正整数",
                path.display()
            )
        })?;
    let max_ttl_s = cache
        .get("max_ttl_s")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("基台账 {} 的 cache.max_ttl_s 必须是正整数", path.display()))?;
    let evict = cache
        .get("evict")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("基台账 {} 的 cache.evict 必填且非空", path.display()))?;
    if max_recipes == 0 {
        return Err(format!(
            "基台账 {} 的 cache.max_recipes 必须大于 0",
            path.display()
        ));
    }
    if max_ttl_s == 0 {
        return Err(format!(
            "基台账 {} 的 cache.max_ttl_s 必须大于 0",
            path.display()
        ));
    }
    if evict != "lru" {
        return Err(format!(
            "基台账 {} 的 cache.evict={evict:?}，本运行期只实现 evict=lru",
            path.display()
        ));
    }
    Ok(CacheLimits {
        max_recipes: max_recipes as usize,
        max_ttl_s,
        evict: evict.to_owned(),
    })
}

/// 读基台账 → 配额（**唯一来源**；读不到 ⇒ `Err`）。
pub fn load_cache_limits() -> Result<CacheLimits, String> {
    let path = find_capability_basis()
        .ok_or_else(|| format!("找不到基台账（{DEFAULT_BASIS_REL}；可用 {BASIS_ENV} 指定路径）"))?;
    load_cache_limits_from(&path)
}

/// `H_cache` 配额判定：已装载 + 本次将装载 > 上界 ⇒ 拒绝（带具体数字）。
fn check_cache_quota(already: usize, incoming: usize, limits: &CacheLimits) -> Result<(), String> {
    let total = already + incoming;
    if total > limits.max_recipes {
        return Err(format!(
            "H_cache 配额超限：已装载 {already} + 本次将装载 {incoming} = {total} > max_recipes {}（来源 {DEFAULT_BASIS_REL}）",
            limits.max_recipes
        ));
    }
    Ok(())
}

impl DataCell {
    /// 从已反序列化的清单构造；所有策略检查在此集中（执行路径不再猜）。
    ///
    /// `limits` 是 `H_cache` 配额（来自基台账）⇒ **TTL 超限在此拒绝**。
    fn from_manifest(manifest: CellManifest, limits: &CacheLimits) -> Result<Self, String> {
        if manifest.schema != CELL_SCHEMA {
            return Err(format!(
                "CellManifest.schema 必须是 {CELL_SCHEMA}，实得 {:?}",
                manifest.schema
            ));
        }
        if manifest.id.trim().is_empty() {
            return Err("CellManifest.id 不得为空".to_owned());
        }
        if manifest.version.trim().is_empty() {
            return Err(format!("CellManifest {} version 不得为空", manifest.id));
        }
        if manifest.kind != "recipe" {
            return Err(format!(
                "DataCell 只执行 kind=recipe，实得 {:?}",
                manifest.kind
            ));
        }
        if manifest.term.as_deref() != Some(PURE_TERM) {
            return Err(format!(
                "DataCell 只接受 term={PURE_TERM}，实得 {:?}",
                manifest.term
            ));
        }
        if manifest.basis_refs != [PURE_TERM.to_owned()] {
            return Err(format!(
                "DataCell {} 的 basis_refs 必须恰为 [{PURE_TERM}]，实得 {:?}",
                manifest.id, manifest.basis_refs
            ));
        }
        if !manifest.requires.is_empty() {
            return Err(format!(
                "纯 recipe {} 不得声明 requires（纯谓词无外部依赖，运行时未实现依赖解析）",
                manifest.id
            ));
        }
        // 坐标闭集：`P-G`（输入安全）+ `K-G`（认知策略，2026-10-21「纯策略」能力面）。
        let coord = format!("{}-{}", manifest.row, manifest.col);
        if !PURE_COORDS.contains(&coord.as_str()) {
            return Err(format!(
                "纯 recipe 只登记在 {:?}，实得 {}",
                PURE_COORDS, coord
            ));
        }
        if manifest.tier != "declarative" {
            return Err(format!(
                "纯 recipe 的 tier 必须是 declarative，实得 {:?}",
                manifest.tier
            ));
        }
        if manifest.trust != "first-party" {
            return Err(format!(
                "纯 recipe 的 trust 必须是 first-party，实得 {:?}",
                manifest.trust
            ));
        }
        if manifest.fallback != "deny" {
            return Err(format!(
                "纯 recipe 的 fallback 必须是 deny，实得 {:?}",
                manifest.fallback
            ));
        }
        if manifest.contract.input.trim().is_empty() || manifest.contract.output.trim().is_empty() {
            return Err(format!(
                "CellManifest {} contract 输入/输出不得为空",
                manifest.id
            ));
        }
        // 切片声明（`implements`）：**存在时**两段都非空 ⇒ 「不半截」。
        //
        // ⛔ 这里**不**校验 `contract` 是否属于幻方 16 族之一 —— 那是**门**的
        // 判据（`nt_basis_audit.py` / 幻方台账）。运行期硬编码 16 族名单 =
        // 把台账抄进代码 ⇒ 台账一改就得改代码，两处必然漂移。
        if let Some(claim) = &manifest.implements {
            if claim.contract.trim().is_empty() {
                return Err(format!(
                    "CellManifest {} 的 implements.contract 不得为空（切片声明不得半截）",
                    manifest.id
                ));
            }
            if claim.slice.trim().is_empty() {
                return Err(format!(
                    "CellManifest {} 的 implements.slice 不得为空（切片声明不得半截）",
                    manifest.id
                ));
            }
        }
        if manifest.selftest.trim().is_empty() {
            return Err(format!("CellManifest {} selftest 不得为空", manifest.id));
        }
        if manifest.source_refs.is_empty() || manifest.license.trim().is_empty() {
            return Err(format!(
                "CellManifest {} 必须声明 source_refs 与 license",
                manifest.id
            ));
        }
        if manifest.cost.latency_ms < 0.0 || manifest.cost.tokens < 0.0 {
            return Err(format!("CellManifest {} cost 不得为负", manifest.id));
        }
        let cache = manifest
            .cache
            .as_ref()
            .ok_or_else(|| format!("CellManifest {} kind=recipe 必须声明 cache", manifest.id))?;
        if cache.ttl_s == 0 || cache.evict != "lru" {
            return Err(format!(
                "CellManifest {} cache 必须是 ttl_s>0 + evict=lru，实得 ttl_s={} evict={:?}",
                manifest.id, cache.ttl_s, cache.evict
            ));
        }
        if cache.ttl_s > limits.max_ttl_s {
            return Err(format!(
                "CellManifest {} cache.ttl_s={} 超过基的 max_ttl_s={}（来源 {DEFAULT_BASIS_REL}）",
                manifest.id, cache.ttl_s, limits.max_ttl_s
            ));
        }
        if manifest.pipeline.is_empty() {
            return Err(format!(
                "DataCell {} 的 pipeline 至少要有 1 个 op（空 pipeline 没有可执行语义）",
                manifest.id
            ));
        }
        let mut steps = Vec::with_capacity(manifest.pipeline.len());
        let mut verbs: BTreeSet<String> = BTreeSet::new();
        for (index, op) in manifest.pipeline.iter().enumerate() {
            let step = build_step(op, &manifest.id, index)?;
            verbs.insert(op.op.clone());
            steps.push(step);
        }
        // **pipeline 同质性**：`policy` 产出三值、布尔谓词产出 bool ⇒ 两者的
        // 「合取」没有定义 ⇒ 混用（或多个 policy op）在**装载期**被拒。
        // ⇒ 输出形状因此**唯一**：布尔 pipeline ⇒ `{"match": bool}`；
        //    policy pipeline ⇒ `{"action", "matched_rule"}`。
        if verbs.contains("policy") && steps.len() != 1 {
            return Err(format!(
                "DataCell {} 的 policy pipeline 必须恰好 1 个 op（policy 产出三值、\
                 布尔谓词产出 bool，合取语义无定义 ⇒ 不得混用/不得多个 policy）；实得 {} 个 op",
                manifest.id,
                steps.len()
            ));
        }
        let expected_port = port_for_verbs(&verbs)?;
        if manifest.provides.len() != 1 || manifest.provides[0] != expected_port {
            return Err(format!(
                "DataCell {} 的 provides 必须恰为 [{expected_port}]（由 pipeline 动词集合 {verbs:?} 决定），实得 {:?}",
                manifest.id, manifest.provides
            ));
        }

        // 输入契约：步骤引用的字段并集（flow 三元组 + field_match 的字段 +
        // policy 的 event/text 两字段）。
        let mut properties = Map::new();
        let mut required: BTreeSet<String> = BTreeSet::new();
        let mut allowed_input_keys: BTreeSet<String> = BTreeSet::new();
        for step in &steps {
            match step {
                PipelineStep::Flow(_) => {
                    properties.insert(
                        "port".to_owned(),
                        json!({"type": "integer", "minimum": 0, "maximum": 65535}),
                    );
                    properties.insert("proto".to_owned(), json!({"type": "string"}));
                    properties.insert("host".to_owned(), json!({"type": "string"}));
                    for key in ["port", "proto", "host"] {
                        required.insert(key.to_owned());
                        allowed_input_keys.insert(key.to_owned());
                    }
                }
                PipelineStep::Field(field) => {
                    properties.insert(field.field.clone(), json!({}));
                    required.insert(field.field.clone());
                    allowed_input_keys.insert(field.field.clone());
                }
                PipelineStep::Policy(_) => {
                    properties.insert("event".to_owned(), json!({"type": "string"}));
                    properties.insert("text".to_owned(), json!({"type": "string"}));
                    for key in ["event", "text"] {
                        required.insert(key.to_owned());
                        allowed_input_keys.insert(key.to_owned());
                    }
                }
            }
        }
        let input_schema = json!({
            "type": "object",
            "required": required.iter().cloned().collect::<Vec<String>>(),
            "properties": Value::Object(properties),
            "additionalProperties": false
        });

        let mut tags: Vec<&str> = vec!["cell", "recipe", "pure"];
        tags.extend(verbs.iter().map(String::as_str));
        let verb_label = verbs.iter().cloned().collect::<Vec<String>>().join("+");
        let mut descriptor = CapabilityDescriptor::new(
            format!("{DATA_CELL_NAMESPACE}{}", manifest.id),
            format!(
                "DataCell recipe {} ({}-{}, pure pipeline: {verb_label})",
                manifest.id, manifest.row, manifest.col
            ),
        )
        .with_category("capability-cell")
        .with_version(manifest.version.clone())
        .with_license(manifest.license.clone())
        .with_tags(&tags)
        .with_input_schema(input_schema);
        // **输出形状随动词变化**（混合 pipeline 不存在 ⇒ 形状唯一）：
        // - 布尔谓词 pipeline ⇒ `{"match": bool}`；
        // - policy pipeline ⇒ `{"action": allow|warn|block, "matched_rule": String|null}`。
        descriptor.output_schema = Some(if verbs.contains("policy") {
            json!({
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": {"type": "string", "enum": ["allow", "warn", "block"]},
                    "matched_rule": {"type": ["string", "null"]}
                },
                "additionalProperties": false
            })
        } else {
            json!({
                "type": "object",
                "required": ["match"],
                "properties": {
                    "match": {"type": "boolean"}
                },
                "additionalProperties": false
            })
        });
        Ok(Self {
            manifest,
            descriptor,
            steps,
            allowed_input_keys,
        })
    }

    /// 从 JSON 文本构造（清单文件 / 测试夹具共用）。
    ///
    /// 配额来自基台账；基台账读不到 ⇒ `Err`（不兜底）。
    pub fn from_json_str(text: &str) -> Result<Self, String> {
        let limits = load_cache_limits()?;
        Self::from_json_str_with_limits(text, &limits)
    }

    /// 从 JSON 文本构造（显式给定配额；装载路径与测试用）。
    pub fn from_json_str_with_limits(text: &str, limits: &CacheLimits) -> Result<Self, String> {
        let manifest: CellManifest =
            serde_json::from_str(text).map_err(|e| format!("CellManifest 反序列化失败: {e}"))?;
        Self::from_manifest(manifest, limits)
    }

    /// 清单 id（不含 `data-cell::` 前缀）。
    pub fn manifest_id(&self) -> &str {
        &self.manifest.id
    }

    /// 脊柱 id（含 `data-cell::` 前缀）。
    pub fn id(&self) -> &str {
        &self.descriptor.id
    }

    /// 切片声明（`implements`）：本 recipe 声称实现「哪个契约端口的哪个切片」。
    ///
    /// `None` = 未声明（老 recipe；不声明 = 不声称落进任何格，**诚实**）。
    pub fn implements(&self) -> Option<&SliceClaim> {
        self.manifest.implements.as_ref()
    }

    /// 同步求值；`execute` 只是把它包成 `BoxFuture`。
    ///
    /// 输入字段集合由 pipeline 决定（flow 三元组 + field_match 的字段 +
    /// policy 的 `event`/`text`）；缺项/类型错 ⇒ `Err`（fail-closed，不把
    /// 「没判」冒充成 `match:false`）。
    ///
    /// **输出形状随动词变化**：
    /// - 布尔谓词 pipeline ⇒ `{"match": bool}`；
    /// - policy pipeline ⇒ `{"action": "allow"|"warn"|"block",
    ///   "matched_rule": String|null}`（**三值不压成 bool**：压了就丢掉 legacy
    ///   的分档语义 = 谎报覆盖度）。
    pub fn evaluate(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "input 必须是对象".to_owned())?;
        for key in object.keys() {
            if !self.allowed_input_keys.contains(key.as_str()) {
                return Err(format!(
                    "input 含未知字段 {key:?}（只允许 {:?}）",
                    self.allowed_input_keys
                ));
            }
        }
        // **policy pipeline**：输出是三值裁决（不是 `match: bool`）。
        // 装载期已保证 pipeline 同质 ⇒ 这里只可能有一个 policy 步骤。
        if let Some(policy) = self.policy_step() {
            let verdict = policy
                .evaluate(object)
                .map_err(|e| format!("pipeline[0] {e}"))?;
            return Ok(json!({
                "action": verdict.action.as_str(),
                "matched_rule": verdict.matched_rule,
            }));
        }
        // 合取求值：**不短路**（短路会让后面 op 的「判不了」被前面的假掩盖）。
        let mut matched = true;
        let mut errors: Vec<String> = Vec::new();
        for (index, step) in self.steps.iter().enumerate() {
            match step.evaluate(object) {
                Ok(true) => {}
                Ok(false) => matched = false,
                Err(e) => errors.push(format!("pipeline[{index}] {e}")),
            }
        }
        if !errors.is_empty() {
            return Err(format!(
                "pipeline 无法判定（fail-closed）: {}",
                errors.join("; ")
            ));
        }
        Ok(json!({ "match": matched }))
    }

    /// policy 步骤（装载期保证 pipeline 同质 ⇒ 要么全是布尔谓词、要么**只有**
    /// 一个 policy 步骤）。
    fn policy_step(&self) -> Option<&PolicySpec> {
        match self.steps.first() {
            Some(PipelineStep::Policy(spec)) => Some(spec),
            _ => None,
        }
    }

    fn to_plugin_record(&self) -> PluginRecord {
        let verbs: BTreeSet<&str> = self
            .steps
            .iter()
            .map(|step| match step {
                PipelineStep::Flow(_) => "flow_match",
                PipelineStep::Field(_) => "field_match",
                PipelineStep::Policy(_) => "policy",
            })
            .collect();
        // `payload_contract` = **输出载荷形状 id**（与实例端口 `provides` 分开）。
        let payload_contract = if verbs.contains("policy") {
            "policy.verdict.v1".to_owned()
        } else if verbs.contains("flow_match") && verbs.contains("field_match") {
            "flow.field.verdict.v1".to_owned()
        } else if verbs.contains("flow_match") {
            "flow.verdict.v1".to_owned()
        } else {
            "field.verdict.v1".to_owned()
        };
        // 切片声明落点：**`summary`**。
        //
        // 为什么不是 `capabilities`：那个字段是「本插件**提供**哪些端口」
        // （= 实例端口，来自 `provides`）⇒ 把契约端口/切片塞进去 = **谎报**
        // 「我提供 perception.guard.v1」（本插件提供的是 `field.match.v1`）。
        // 为什么不是 `payload_contract`：那个字段是「输出载荷的形状 id」
        // ⇒ 把切片声明塞进去 = **谎报输出契约**。
        // `summary` 是 `PluginRecord` 里唯一语义为「自由文本描述」的字段 ⇒
        // 声明放这里既不污染机器可读字段，又能在**生产面**（插件名录）被看见。
        // 格式固定为 `[implements <contract>#<slice>]` ⇒ 可 grep、可机器解析。
        let mut summary = format!(
            "DataCell {}: {} -> {}",
            self.manifest.id, self.manifest.contract.input, self.manifest.contract.output
        );
        if let Some(claim) = &self.manifest.implements {
            summary.push_str(&format!(" [implements {}#{}]", claim.contract, claim.slice));
        }
        PluginRecord {
            id: self.descriptor.id.clone(),
            version: self.manifest.version.clone(),
            // 组/大类型由**坐标**派生（P ⇒ 感知、K ⇒ 认知）⇒ 名录里一眼能看出
            // 这条 recipe 落在幻方的哪一格（硬写 "perception" 会把 K-G 的策略
            // recipe 说成感知能力 = 错位）。
            group: group_for_row(&self.manifest.row).to_owned(),
            apex: group_for_row(&self.manifest.row).to_owned(),
            composes_from: Vec::new(),
            source_refs: self.manifest.source_refs.clone(),
            speculation_safe: true,
            tool_scope: Vec::new(),
            payload_contract,
            fan_out_safe: true,
            tool_quota: 20,
            capabilities: self.manifest.provides.clone(),
            summary,
        }
    }
}

impl CapabilityExecutor for DataCell {
    fn descriptor(&self) -> CapabilityDescriptor {
        self.descriptor.clone()
    }

    fn execute(&self, input: Value, _session: &str) -> BoxFuture<'static, Result<Value, String>> {
        let result = self.evaluate(&input);
        Box::pin(async move { result })
    }

    fn health(&self) -> CapabilityHealth {
        CapabilityHealth::Healthy
    }
}

/// 读取并校验单个清单文件（配额来自基台账）。
pub fn load_cell_manifest(path: &Path) -> Result<DataCell, String> {
    let limits = load_cache_limits()?;
    load_cell_manifest_with_limits(path, &limits)
}

/// 读取并校验单个清单文件（显式给定配额）。
pub fn load_cell_manifest_with_limits(
    path: &Path,
    limits: &CacheLimits,
) -> Result<DataCell, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取 CellManifest {} 失败: {e}", path.display()))?;
    DataCell::from_json_str_with_limits(&text, limits)
        .map_err(|e| format!("CellManifest {} 无效: {e}", path.display()))
}

/// 扫描目录内 `*.json` 清单；失败项逐条返回，不因一个坏文件丢掉其余。
///
/// 跳过 `*.selftest.json`（测试夹具不是清单）；本仓把夹具放在
/// `config/cell-selftests/`，此过滤是第二道保险。
pub fn discover_cell_manifests(dir: &Path) -> (Vec<DataCell>, Vec<String>) {
    let discovery = match load_cache_limits() {
        Ok(limits) => discover_cell_manifests_with_limits(dir, &limits),
        Err(e) => CellDiscovery {
            cells: Vec::new(),
            rejected: count_manifest_files(dir),
            failures: vec![format!("基台账不可用 ⇒ 拒绝装载任何 recipe: {e}")],
        },
    };
    (discovery.cells, discovery.failures)
}

/// 扫描目录内清单（显式给定配额）。
pub fn discover_cell_manifests_with_limits(dir: &Path, limits: &CacheLimits) -> CellDiscovery {
    let mut discovery = CellDiscovery::default();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            discovery.failures.push(format!(
                "读取 CellManifest 目录 {} 失败: {e}",
                dir.display()
            ));
            return discovery;
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry.path()),
            Err(e) => {
                discovery.failures.push(format!("读取目录项失败: {e}"));
                None
            }
        })
        .filter(|path| path.is_file())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("json"))
        .filter(|path| {
            !path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| name.ends_with(".selftest.json"))
        })
        .collect();
    paths.sort();
    for path in paths {
        match load_cell_manifest_with_limits(&path, limits) {
            Ok(cell) => discovery.cells.push(cell),
            Err(e) => {
                discovery.rejected += 1;
                discovery.failures.push(e);
            }
        }
    }
    discovery
}

/// 目录内的清单文件数（用于「基台账不可用 ⇒ 全部拒绝」时如实上报）。
fn count_manifest_files(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("json"))
        .filter(|path| {
            !path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| name.ends_with(".selftest.json"))
        })
        .count()
}

/// 脊柱里已装载、且**不会**被本次装载替换掉的 DataCell 数。
///
/// 为什么不算「将被替换的」：reload 会把同一批 recipe 再装一遍，若把被替换的
/// 也算进「已装载」，则 `max_recipes` 等于清单数时**每次 reload 都会自我否决**。
fn count_live_data_cells_excluding(incoming: &[DataCell]) -> usize {
    let incoming_ids: BTreeSet<&str> = incoming.iter().map(|cell| cell.manifest_id()).collect();
    let Ok(spine) = global_spine().lock() else {
        return 0;
    };
    spine
        .ids()
        .into_iter()
        .filter(|id| id.starts_with(DATA_CELL_NAMESPACE))
        .filter(|id| !incoming_ids.contains(id.trim_start_matches(DATA_CELL_NAMESPACE)))
        .count()
}

/// 把目录内全部 DataCell 接进脊柱 + 插件名录（如实上报）。
///
/// 配额闸门在这里**真的强制**：`已装载 + 本次将装载 > max_recipes` ⇒
/// **整批拒绝**（fail-closed，不装一半）。
pub fn register_data_cells_report(dir: &Path) -> CellLoadReport {
    let limits = match load_cache_limits() {
        Ok(limits) => limits,
        Err(e) => {
            return CellLoadReport {
                loaded: 0,
                rejected: count_manifest_files(dir),
                failed: 0,
                failures: vec![format!("基台账不可用 ⇒ 拒绝装载任何 recipe: {e}")],
            };
        }
    };
    register_data_cells_with_limits(dir, &limits)
}

/// 把目录内全部 DataCell 接进脊柱 + 插件名录（显式给定配额）。
pub fn register_data_cells_with_limits(dir: &Path, limits: &CacheLimits) -> CellLoadReport {
    let mut report = CellLoadReport::default();
    let discovery = discover_cell_manifests_with_limits(dir, limits);
    report.rejected += discovery.rejected;
    report.failures.extend(discovery.failures);

    let incoming = discovery.cells.len();
    let already = count_live_data_cells_excluding(&discovery.cells);
    if let Err(e) = check_cache_quota(already, incoming, limits) {
        // 整批拒绝：fail-closed（不装一半 ⇒ 不会出现「半个真相」的缓存）。
        report.rejected += incoming;
        report.failures.push(e);
        return report;
    }

    if let Ok(mut spine) = global_spine().lock() {
        let stale: Vec<String> = spine
            .ids()
            .into_iter()
            .filter(|id| id.starts_with(DATA_CELL_NAMESPACE))
            .collect();
        for id in stale {
            if let Err(e) = spine.unregister(&id, 0) {
                report
                    .failures
                    .push(format!("摘除旧 DataCell {id} 失败: {e}"));
            }
        }
    } else {
        report
            .failures
            .push("脊柱锁中毒，无法摘除旧 DataCell".to_owned());
    }

    let mut records = Vec::new();
    for cell in &discovery.cells {
        let id = cell.id().to_owned();
        let exec: Arc<dyn CapabilityExecutor> = Arc::new(cell.clone());
        match with_spine(|spine| spine.replace(exec)) {
            // 只有真正进了脊柱才写名录：否则名录会声称一个执行面没有的能力，
            //    正是 ADR 里 `unregistered`/`drift` 要消灭的反向形态。
            Ok(Ok(_old)) => {
                report.loaded += 1;
                records.push(cell.to_plugin_record());
            }
            Ok(Err(e)) => {
                report.failed += 1;
                report
                    .failures
                    .push(format!("DataCell {id} 脊柱登记失败: {e}"));
            }
            Err(e) => {
                report.failed += 1;
                report
                    .failures
                    .push(format!("DataCell {id} 脊柱不可用: {e}"));
            }
        }
    }
    report.failures.extend(replace_crystal_plugin_records_for(
        DATA_CELL_NAMESPACE,
        records,
    ));
    report
}

/// 把目录内全部 DataCell 接进脊柱 + 插件名录。
///
/// 返回 `(spine 登记数, 失败表)`。先摘 `data-cell::` 旧项再登记 ⇒
/// 删除清单后不会留下幽灵能力；摘除与重登之间是 fail-closed 窗口。
///
/// 本函数**保留二元组签名**（`nt_crystal_serve.rs` 在用，且有并行任务在改那个
/// 文件）；需要「已装载 / 拒绝 / 失败」三态明细的调用方请用
/// [`register_data_cells_report`]。
pub fn register_data_cells(dir: &Path) -> (usize, Vec<String>) {
    let report = register_data_cells_report(dir);
    (report.loaded, report.failures)
}

/// 解析清单目录：`NT_CELL_MANIFESTS` → cwd → 可执行文件旁 → 源码树。
///
/// 返回第一个**存在**的目录；都不存在 ⇒ `None`（调用方报 warning，不假装装载）。
pub fn cell_manifest_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("NT_CELL_MANIFESTS") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(DEFAULT_CELL_DIR));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join(DEFAULT_CELL_DIR));
            candidates.push(parent.join("../").join(DEFAULT_CELL_DIR));
            candidates.push(parent.join("../../").join(DEFAULT_CELL_DIR));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../")
            .join(DEFAULT_CELL_DIR),
    );
    candidates.into_iter().find(|path| path.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nt_core_capability_tree::spine::Spine;

    const MANIFEST: &str =
        include_str!("../../../../../config/cell-manifests/nt.flow_filter.pure.json");
    const SELFTEST: &str =
        include_str!("../../../../../config/cell-selftests/nt.flow_filter.pure.json");
    const FIELD_MANIFEST: &str =
        include_str!("../../../../../config/cell-manifests/nt.field_filter.pure.json");
    const FIELD_SELFTEST: &str =
        include_str!("../../../../../config/cell-selftests/nt.field_filter.pure.json");
    /// 长度准入 recipe（2026-10-21 新增：带 `implements` 切片声明）。
    const LENGTH_MANIFEST: &str =
        include_str!("../../../../../config/cell-manifests/nt.input_length_gate.pure.json");
    const LENGTH_SELFTEST: &str =
        include_str!("../../../../../config/cell-selftests/nt.input_length_gate.pure.json");
    /// **纯策略** recipe（2026-10-21 新增：`policy` 动词，规则当**数据**）。
    const POLICY_MANIFEST: &str =
        include_str!("../../../../../config/cell-manifests/nt.policy_rules.pure.json");
    const POLICY_SELFTEST: &str =
        include_str!("../../../../../config/cell-selftests/nt.policy_rules.pure.json");

    /// 测试用的宽松配额（真实配额由基台账决定，这里显式给）。
    fn test_limits() -> CacheLimits {
        CacheLimits {
            max_recipes: 128,
            max_ttl_s: 86_400,
            evict: "lru".to_owned(),
        }
    }

    /// 在 **JSON 层**改清单（不用字符串替换 ⇒ 不会被排版漂移骗过）。
    fn mutate_manifest(text: &str, edit: impl FnOnce(&mut Value)) -> String {
        let mut value: Value = match serde_json::from_str(text) {
            Ok(value) => value,
            Err(e) => panic!("清单应是合法 JSON: {e}"),
        };
        edit(&mut value);
        match serde_json::to_string(&value) {
            Ok(text) => text,
            Err(e) => panic!("清单应可序列化: {e}"),
        }
    }

    fn cell() -> DataCell {
        match DataCell::from_json_str_with_limits(MANIFEST, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("仓库内 CellManifest 应可构造: {e}"),
        }
    }

    fn field_cell() -> DataCell {
        match DataCell::from_json_str_with_limits(FIELD_MANIFEST, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("仓库内 field CellManifest 应可构造: {e}"),
        }
    }

    /// 长度准入 recipe（带切片声明）。
    fn length_cell() -> DataCell {
        match DataCell::from_json_str_with_limits(LENGTH_MANIFEST, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("仓库内长度准入 CellManifest 应可构造: {e}"),
        }
    }

    /// **纯策略** recipe（`policy` 动词）。
    fn policy_cell() -> DataCell {
        match DataCell::from_json_str_with_limits(POLICY_MANIFEST, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("仓库内纯策略 CellManifest 应可构造: {e}"),
        }
    }

    /// 造一条只含**单个长度比较符**的清单（用于测 `len_lte` / `len_gte` 语义）。
    fn len_cmp_manifest(cmp: &str, value: Option<Value>) -> String {
        let mut op = Map::new();
        op.insert("op".to_owned(), json!("field_match"));
        op.insert("field".to_owned(), json!("text"));
        op.insert("cmp".to_owned(), json!(cmp));
        if let Some(value) = value {
            op.insert("value".to_owned(), value);
        }
        mutate_manifest(FIELD_MANIFEST, |manifest| {
            manifest["pipeline"] = json!([Value::Object(op)]);
        })
    }

    /// 夹具与运行期对账：夹具里的每个 case 都必须在运行期得到同样的结果。
    fn assert_fixture_matches_runtime(manifest: &str, selftest: &str, label: &str) {
        let cell = match DataCell::from_json_str_with_limits(manifest, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("{label} CellManifest 应可构造: {e}"),
        };
        let fixture: Value = match serde_json::from_str(selftest) {
            Ok(value) => value,
            Err(e) => panic!("{label} selftest 夹具必须是合法 JSON: {e}"),
        };
        let cases = match fixture.get("cases").and_then(Value::as_array) {
            Some(cases) => cases,
            None => panic!("{label} selftest 夹具缺少 cases 数组"),
        };
        assert!(!cases.is_empty(), "{label} selftest 不能为空");
        for case in cases {
            let name = case
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("<unnamed>");
            let input = case.get("input").cloned().unwrap_or(Value::Null);
            let result = cell.evaluate(&input);
            if case.get("expect_error").and_then(Value::as_bool) == Some(true) {
                assert!(result.is_err(), "case {name} 应 fail-closed");
                continue;
            }
            let expected = case.get("expect").cloned().unwrap_or(Value::Null);
            match result {
                Ok(actual) => assert_eq!(actual, expected, "case {name} 输出不符"),
                Err(e) => panic!("case {name} 不应失败: {e}"),
            }
        }
    }

    #[test]
    fn manifest_parses_and_uses_data_cell_namespace() {
        let cell = cell();
        assert_eq!(cell.manifest_id(), "nt.flow_filter.pure");
        assert_eq!(cell.id(), "data-cell::nt.flow_filter.pure");
        assert_eq!(cell.descriptor().category, "capability-cell");
        assert_eq!(cell.health(), CapabilityHealth::Healthy);
    }

    #[test]
    fn selftest_fixture_cases_match_runtime() {
        assert_fixture_matches_runtime(MANIFEST, SELFTEST, "flow_filter");
    }

    /// 第二个 recipe 的夹具走**同一套**对账（不许新 recipe 走另一条路）。
    #[test]
    fn 第二配方夹具与运行期一致() {
        assert_fixture_matches_runtime(FIELD_MANIFEST, FIELD_SELFTEST, "field_filter");
    }

    #[test]
    fn spine_register_and_execute() {
        let mut spine = Spine::new();
        if let Err(e) = spine.register(Arc::new(cell())) {
            panic!("DataCell 应可登记: {e}");
        }
        assert!(spine.contains("data-cell::nt.flow_filter.pure"));
        let exec = match spine.get("data-cell::nt.flow_filter.pure") {
            Some(exec) => exec,
            None => panic!("登记后应能取回执行器"),
        };
        let input = json!({"port": 443, "proto": "https", "host": "a.example.com"});
        let result = futures::executor::block_on(exec.execute(input, "selftest"));
        assert_eq!(result, Ok(json!({"match": true})));
    }

    #[test]
    fn unknown_pipeline_op_is_rejected() {
        let bad = mutate_manifest(MANIFEST, |value| {
            value["pipeline"][0]["op"] = json!("shell_exec");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// 未知参数必须被拒（不被「悄悄忽略」⇒ 否则清单写什么都不影响执行）。
    #[test]
    fn 未知op参数被拒() {
        let bad = mutate_manifest(MANIFEST, |value| {
            value["pipeline"][0]["exec"] = json!("rm -rf /");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// 多 op 合取：全部为真 ⇒ match=true。
    #[test]
    fn 多op合取_全部为真() {
        let cell = field_cell();
        let result = cell.evaluate(&json!({
            "env": "prod",
            "region": "cn-east",
            "replicas": 4
        }));
        assert_eq!(result, Ok(json!({"match": true})));
    }

    /// 多 op 合取：任一为假 ⇒ match=false（**确定**为假才返回 false）。
    #[test]
    fn 多op合取_任一为假() {
        let cell = field_cell();
        let result = cell.evaluate(&json!({
            "env": "dev",
            "region": "cn-east",
            "replicas": 4
        }));
        assert_eq!(result, Ok(json!({"match": false})));
        let result = cell.evaluate(&json!({
            "env": "prod",
            "region": "us-west",
            "replicas": 4
        }));
        assert_eq!(result, Ok(json!({"match": false})));
    }

    /// 缺字段 ⇒ fail-closed（不是 match=false）。
    #[test]
    fn 缺字段_fail_closed() {
        let cell = field_cell();
        assert!(cell
            .evaluate(&json!({"env": "prod", "replicas": 4}))
            .is_err());
    }

    /// 类型不符 ⇒ fail-closed。
    #[test]
    fn 字段类型不符_fail_closed() {
        let cell = field_cell();
        assert!(cell
            .evaluate(&json!({"env": "prod", "region": "cn-east", "replicas": "4"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"env": 7, "region": "cn-east", "replicas": 4}))
            .is_err());
    }

    /// `equals` 的类型不符（清单要字符串、输入给数字）⇒ fail-closed。
    #[test]
    fn equals类型不符_fail_closed() {
        let manifest = r#"{
            "schema": "nt.cell/v1",
            "id": "nt.test.equals",
            "version": "1.0.0",
            "row": "P",
            "col": "G",
            "tier": "declarative",
            "kind": "recipe",
            "trust": "first-party",
            "provides": ["field.match.v1"],
            "requires": [],
            "contract": {"input": "Any", "output": "Any"},
            "selftest": "x.json",
            "term": "p.pure.kernel",
            "basis_refs": ["p.pure.kernel"],
            "pipeline": [
                {"op": "field_match", "field": "env", "cmp": "equals", "value": "prod"}
            ],
            "fallback": "deny",
            "cache": {"ttl_s": 60, "evict": "lru"},
            "cost": {"latency_ms": 0, "tokens": 0},
            "source_refs": ["test"],
            "license": "MIT"
        }"#;
        let cell = match DataCell::from_json_str_with_limits(manifest, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("测试清单应可构造: {e}"),
        };
        assert_eq!(
            cell.evaluate(&json!({"env": "prod"})),
            Ok(json!({"match": true}))
        );
        assert!(cell.evaluate(&json!({"env": 7})).is_err());
    }

    /// 未知比较符 ⇒ 拒绝（比较符也是闭集）。
    #[test]
    fn 未知比较符被拒() {
        let bad = mutate_manifest(FIELD_MANIFEST, |value| {
            value["pipeline"][0]["cmp"] = json!("regex");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// `field_match` 不得带未知参数；`exists` 不得带 value。
    #[test]
    fn field_match参数形状被拒() {
        let bad = mutate_manifest(FIELD_MANIFEST, |value| {
            value["pipeline"][0]["mode"] = json!("lenient");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        let bad = mutate_manifest(FIELD_MANIFEST, |value| {
            value["pipeline"][0]["cmp"] = json!("exists");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// 端口必须与动词集合一致（清单不能自称别的端口）。
    #[test]
    fn 端口必须与动词集合一致() {
        let bad = mutate_manifest(FIELD_MANIFEST, |value| {
            value["provides"] = json!(["flow.match.v1"]);
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    #[test]
    fn non_pure_term_is_rejected() {
        let bad = mutate_manifest(MANIFEST, |value| {
            value["term"] = json!("p.read.kernel");
            value["basis_refs"] = json!(["p.read.kernel"]);
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    #[test]
    fn invalid_inputs_fail_closed() {
        let cell = cell();
        assert!(cell
            .evaluate(&json!({"proto": "tcp", "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": 70000, "proto": "tcp", "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": -1, "proto": "tcp", "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": 80, "proto": 80, "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": 80, "proto": "tcp", "host": "example.com", "extra": true}))
            .is_err());
        assert!(cell.evaluate(&json!(["not", "an", "object"])).is_err());
    }

    /// TTL 超基上限 ⇒ 拒绝该清单（带具体数字）。
    #[test]
    fn ttl超基上限被拒() {
        let limits = CacheLimits {
            max_recipes: 128,
            max_ttl_s: 30,
            evict: "lru".to_owned(),
        };
        let err = match DataCell::from_json_str_with_limits(MANIFEST, &limits) {
            Ok(_) => panic!("ttl_s=60 超过 max_ttl_s=30 应被拒"),
            Err(e) => e,
        };
        assert!(err.contains("max_ttl_s"), "错误信息应带具体数字: {err}");
    }

    /// `H_cache` 配额：已装载 + 本次将装载 > max_recipes ⇒ 拒绝装载。
    #[test]
    fn recipe数量超配额被拒() {
        let dir = std::env::temp_dir().join(format!(
            "nt_data_cell_quota_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).expect("应能建临时目录");
        for index in 0..2 {
            let text = MANIFEST.replace("nt.flow_filter.pure", &format!("nt.quota.{index}"));
            std::fs::write(dir.join(format!("quota_{index}.json")), text).expect("应能写临时清单");
        }
        let limits = CacheLimits {
            max_recipes: 1,
            max_ttl_s: 86_400,
            evict: "lru".to_owned(),
        };
        let report = register_data_cells_with_limits(&dir, &limits);
        assert_eq!(report.loaded, 0, "超配额时不得装载任何一个");
        assert_eq!(report.rejected, 2, "两份清单都应被拒");
        assert!(
            report.failures.iter().any(|f| f.contains("max_recipes")),
            "失败原因应带配额数字: {:?}",
            report.failures
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 基台账读不到 ⇒ 拒绝装载（不拿硬编码默认值兜底）。
    #[test]
    fn 基台账缺失拒绝装载() {
        let missing = std::env::temp_dir()
            .join("nt_data_cell_missing_dir_2026")
            .join("capability-basis.json");
        assert!(load_cache_limits_from(&missing).is_err());
        let err = match load_cache_limits_from(&missing) {
            Ok(_) => panic!("基台账缺失时应报错"),
            Err(e) => e,
        };
        assert!(
            err.contains("capability-basis.json"),
            "错误应指向基台账: {err}"
        );
    }

    /// 基台账可读 ⇒ 拿到真实配额（`H_cache` 上界来自台账，不是硬编码）。
    #[test]
    fn 基台账配额可读() {
        let limits = match load_cache_limits() {
            Ok(limits) => limits,
            Err(e) => panic!("仓库内基台账应可读: {e}"),
        };
        assert!(limits.max_recipes > 0);
        assert!(limits.max_ttl_s > 0);
        assert_eq!(limits.evict, "lru");
    }

    // ── 切片声明（`implements`）· 2026-10-21 ──────────────────────────────

    /// 切片声明必须**落进生产面**：插件记录里看得见（且不污染机器字段）。
    #[test]
    fn 切片声明落进插件记录() {
        let cell = length_cell();
        let claim = match cell.implements() {
            Some(claim) => claim,
            None => panic!("长度准入 recipe 应带 implements 切片声明"),
        };
        assert_eq!(claim.contract, "perception.guard.v1");
        assert_eq!(claim.slice, "input_length_admission");
        let record = cell.to_plugin_record();
        assert!(
            record
                .summary
                .contains("[implements perception.guard.v1#input_length_admission]"),
            "插件记录应带切片声明: {}",
            record.summary
        );
        // `capabilities` 只放**实例端口**：放契约端口 = 谎报「我提供那个端口」。
        assert_eq!(record.capabilities, vec!["field.match.v1".to_owned()]);
        // `payload_contract` 是**输出载荷形状** ⇒ 不得被切片声明占用。
        assert_eq!(record.payload_contract, "field.verdict.v1");
    }

    /// 切片声明**形状非法** ⇒ 清单被拒（不得半截、不得有未知键）。
    #[test]
    fn 切片声明形状非法被拒() {
        // contract 为空白
        let bad = mutate_manifest(LENGTH_MANIFEST, |value| {
            value["implements"]["contract"] = json!("   ");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // slice 为空白
        let bad = mutate_manifest(LENGTH_MANIFEST, |value| {
            value["implements"]["slice"] = json!(" ");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 缺 slice（半截声明）
        let bad = mutate_manifest(LENGTH_MANIFEST, |value| {
            if let Some(map) = value["implements"].as_object_mut() {
                map.remove("slice");
            }
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 未知键（把 slice 拼错 ⇒ 声明看起来合法、实际没声明切片）
        let bad = mutate_manifest(LENGTH_MANIFEST, |value| {
            value["implements"]["slcie"] = json!("input_length_admission");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 不是 object
        let bad = mutate_manifest(LENGTH_MANIFEST, |value| {
            value["implements"] = json!("perception.guard.v1");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// 老 recipe（没有 `implements`）必须**继续合法**（可选字段 ⇒ 向后兼容）。
    #[test]
    fn 老配方无切片声明仍合法() {
        assert!(cell().implements().is_none());
        assert!(field_cell().implements().is_none());
    }

    /// 长度准入 recipe 的夹具走**同一套**对账（不许新 recipe 走另一条路）。
    #[test]
    fn 长度准入夹具与运行期一致() {
        assert_fixture_matches_runtime(LENGTH_MANIFEST, LENGTH_SELFTEST, "input_length_gate");
    }

    // ── 长度比较符（`len_lte` / `len_gte`）· 2026-10-21 ────────────────────

    /// `len_lte`：字段**字符串长度** ≤ 阈值（边界含等号）。
    #[test]
    fn 长度上界比较符合语义() {
        let manifest = len_cmp_manifest("len_lte", Some(json!(4)));
        let cell = match DataCell::from_json_str_with_limits(&manifest, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("长度清单应可构造: {e}"),
        };
        assert_eq!(
            cell.evaluate(&json!({"text": "abcd"})),
            Ok(json!({"match": true})),
            "长度恰好等于阈值 ⇒ 真"
        );
        assert_eq!(
            cell.evaluate(&json!({"text": "abc"})),
            Ok(json!({"match": true})),
            "长度小于阈值 ⇒ 真"
        );
        assert_eq!(
            cell.evaluate(&json!({"text": "abcde"})),
            Ok(json!({"match": false})),
            "长度超过阈值 ⇒ 假"
        );
        assert_eq!(
            cell.evaluate(&json!({"text": ""})),
            Ok(json!({"match": true})),
            "空串长度 0 ⇒ 真"
        );
        // fail-closed：缺字段 / 非字符串 / 未知字段
        assert!(cell.evaluate(&json!({})).is_err(), "缺字段应 fail-closed");
        assert!(
            cell.evaluate(&json!({"text": 4})).is_err(),
            "非字符串应 fail-closed"
        );
        assert!(
            cell.evaluate(&json!({"text": ["a"]})).is_err(),
            "数组应 fail-closed"
        );
        assert!(
            cell.evaluate(&json!({"text": "ab", "extra": 1})).is_err(),
            "未知字段应 fail-closed"
        );
    }

    /// `len_gte`：字段**字符串长度** ≥ 阈值（边界含等号）。
    #[test]
    fn 长度下界比较符合语义() {
        let manifest = len_cmp_manifest("len_gte", Some(json!(4)));
        let cell = match DataCell::from_json_str_with_limits(&manifest, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("长度清单应可构造: {e}"),
        };
        assert_eq!(
            cell.evaluate(&json!({"text": "abcd"})),
            Ok(json!({"match": true}))
        );
        assert_eq!(
            cell.evaluate(&json!({"text": "abcde"})),
            Ok(json!({"match": true}))
        );
        assert_eq!(
            cell.evaluate(&json!({"text": "abc"})),
            Ok(json!({"match": false}))
        );
        assert_eq!(
            cell.evaluate(&json!({"text": ""})),
            Ok(json!({"match": false}))
        );
        assert!(cell.evaluate(&json!({})).is_err(), "缺字段应 fail-closed");
        assert!(
            cell.evaluate(&json!({"text": 4})).is_err(),
            "非字符串应 fail-closed"
        );
    }

    /// 长度口径 = **UTF-8 字节数**（与 legacy `LengthValidator` 的 `input.len()` 同口径）。
    ///
    /// 这条判据**判别口径**：字符数口径下「中中」（2 字符 / 6 字节）会判真，
    /// 字节数口径下判假 ⇒ 两套口径**行为不同** ⇒ 迁移即漂移，必须钉死。
    #[test]
    fn 长度口径是字节数() {
        let manifest = len_cmp_manifest("len_lte", Some(json!(4)));
        let cell = match DataCell::from_json_str_with_limits(&manifest, &test_limits()) {
            Ok(cell) => cell,
            Err(e) => panic!("长度清单应可构造: {e}"),
        };
        // 「中中」= 2 字符 = 6 字节 ⇒ 字节口径下超阈值。
        assert_eq!(
            cell.evaluate(&json!({"text": "中中"})),
            Ok(json!({"match": false})),
            "多字节字符按字节数计长"
        );
        // 「中」= 1 字符 = 3 字节 ⇒ 未超阈值。
        assert_eq!(
            cell.evaluate(&json!({"text": "中"})),
            Ok(json!({"match": true})),
            "多字节字符按字节数计长"
        );
    }

    /// 长度阈值必须是**非负整数**（负数 / 小数 / 缺 value ⇒ 装载期拒）。
    #[test]
    fn 长度阈值形状被拒() {
        let negative = len_cmp_manifest("len_lte", Some(json!(-1)));
        assert!(
            DataCell::from_json_str_with_limits(&negative, &test_limits()).is_err(),
            "负阈值应被拒"
        );
        let fractional = len_cmp_manifest("len_lte", Some(json!(4096.5)));
        assert!(
            DataCell::from_json_str_with_limits(&fractional, &test_limits()).is_err(),
            "小阈值应被拒"
        );
        let missing = len_cmp_manifest("len_gte", None);
        assert!(
            DataCell::from_json_str_with_limits(&missing, &test_limits()).is_err(),
            "缺阈值应被拒"
        );
    }

    // ── 纯策略（`policy` 动词）· 2026-10-21 ───────────────────────────────

    /// 纯策略 recipe 的夹具走**同一套**对账（不许新 recipe 走另一条路）。
    #[test]
    fn 纯策略夹具与运行期一致() {
        assert_fixture_matches_runtime(POLICY_MANIFEST, POLICY_SELFTEST, "policy_rules");
    }

    /// **与真实 legacy 实现逐例对账**：同一组规则、同一 (event, text) ⇒ 裁决必须一致。
    ///
    /// ## 为什么必须这样验
    ///
    /// 手抄 legacy 语义 = 用自己的理解验自己 ⇒ 只能证「自洽」，证不了「一致」
    /// ⇒ 这里**直接调用** `nt_hook_rules::nt_hook_eval`（真实实现），把
    /// 「首命中 + 三值 + 无命中=放行」逐例对账 ⇒ 一致性是**跑出来的**，
    /// 不是「读出来的」。
    #[test]
    fn 纯策略与legacy求值逐例一致() {
        use super::super::nt_hook_rules::{nt_hook_eval, NtHookAction, NtHookRule};

        let cell = policy_cell();
        // 与清单 `rules` **逐条对应**的 legacy 规则表（顺序 ⇒ 优先级）。
        let legacy_rules = vec![
            NtHookRule {
                event: "PreToolUse".to_owned(),
                action: NtHookAction::Warn,
                pattern: "curl".to_owned(),
            },
            NtHookRule {
                event: "PreToolUse".to_owned(),
                action: NtHookAction::Block,
                pattern: "rm -rf".to_owned(),
            },
            NtHookRule {
                event: "UserPromptSubmit".to_owned(),
                action: NtHookAction::Warn,
                pattern: "AKIA".to_owned(),
            },
            NtHookRule {
                event: "PostToolUse".to_owned(),
                action: NtHookAction::Block,
                pattern: "curl".to_owned(),
            },
            NtHookRule {
                event: "Stop".to_owned(),
                action: NtHookAction::Warn,
                // 空 pattern ⇒ 该事件下无条件命中（legacy 语义）。
                pattern: String::new(),
            },
        ];
        let cases = [
            ("PreToolUse", "curl http://x && rm -rf /tmp"),
            ("PreToolUse", "rm -rf /tmp"),
            ("PreToolUse", "ls -la"),
            ("PreToolUse", "CURL http://x"),
            ("UserPromptSubmit", "my key AKIA0123"),
            ("UserPromptSubmit", "hello"),
            ("PostToolUse", "curl http://evil"),
            ("PostToolUse", "hello world"),
            ("Stop", "anything at all"),
            ("Stop", "curl http://x"),
            ("UnknownEvent", "curl http://x"),
            ("", ""),
        ];
        for (event, text) in cases {
            let legacy = nt_hook_eval(&legacy_rules, event, text);
            let expected = match legacy {
                None => "allow",
                Some(NtHookAction::Warn) => "warn",
                Some(NtHookAction::Block) => "block",
            };
            let verdict = match cell.evaluate(&json!({"event": event, "text": text})) {
                Ok(value) => value,
                Err(e) => panic!("event={event:?} text={text:?} 不应 fail-closed: {e}"),
            };
            assert_eq!(
                verdict["action"], expected,
                "event={event:?} text={text:?} 与 legacy 裁决不一致（legacy={legacy:?}）"
            );
        }
    }

    /// **首个命中**胜出：同事件多规则都命中时，只看**数组里第一条**。
    #[test]
    fn 纯策略首个命中胜出() {
        let cell = policy_cell();
        // 「curl」与「rm -rf」都命中 ⇒ 第一条规则（warn-curl）胜出。
        assert_eq!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "curl x && rm -rf /"})),
            Ok(json!({"action": "warn", "matched_rule": "warn-curl"})),
            "首个命中胜出"
        );
        // 第一条不命中 ⇒ 看第二条（不是「第一条命中就停」而是「第一个命中者」）。
        assert_eq!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "rm -rf /"})),
            Ok(json!({"action": "block", "matched_rule": "block-rm-rf"})),
            "跳过不匹配的规则"
        );
    }

    /// 三值各自一例 + **无命中 ⇒ allow**（`matched_rule` 为 `null`）。
    #[test]
    fn 纯策略三值语义() {
        let cell = policy_cell();
        assert_eq!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "curl x"})),
            Ok(json!({"action": "warn", "matched_rule": "warn-curl"})),
            "warn"
        );
        assert_eq!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "rm -rf /"})),
            Ok(json!({"action": "block", "matched_rule": "block-rm-rf"})),
            "block"
        );
        assert_eq!(
            cell.evaluate(&json!({"event": "PostToolUse", "text": "hello"})),
            Ok(json!({"action": "allow", "matched_rule": null})),
            "无命中 ⇒ allow（matched_rule 为 null）"
        );
    }

    /// **事件域隔离** + **空 `contains` ⇒ 无条件命中**（legacy 空 pattern 语义）。
    #[test]
    fn 纯策略事件域隔离与空条件() {
        let cell = policy_cell();
        // 事件不同 ⇒ 其它事件的规则**一律不看**（含 curl 规则）。
        assert_eq!(
            cell.evaluate(&json!({"event": "Stop", "text": "curl http://x"})),
            Ok(json!({"action": "warn", "matched_rule": "warn-stop"})),
            "事件域隔离：命中 Stop 的无条件规则"
        );
        // 空条件（缺省 `contains`）⇒ 该事件下任何文本都命中。
        assert_eq!(
            cell.evaluate(&json!({"event": "Stop", "text": ""})),
            Ok(json!({"action": "warn", "matched_rule": "warn-stop"})),
            "空条件 ⇒ 无条件命中"
        );
        // 事件完全不在规则表里 ⇒ 无命中 ⇒ allow。
        assert_eq!(
            cell.evaluate(&json!({"event": "NeverSeen", "text": "curl"})),
            Ok(json!({"action": "allow", "matched_rule": null})),
            "未知事件 ⇒ 无命中 ⇒ allow"
        );
    }

    /// 子串匹配：**不是前缀匹配**，且**大小写敏感**。
    #[test]
    fn 纯策略子串匹配口径() {
        let cell = policy_cell();
        assert_eq!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "echo curl"})),
            Ok(json!({"action": "warn", "matched_rule": "warn-curl"})),
            "子串（中间出现）也算命中"
        );
        assert_eq!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "CURL x"})),
            Ok(json!({"action": "allow", "matched_rule": null})),
            "大小写敏感"
        );
    }

    /// 输入 fail-closed：缺字段 / 类型不符 / 未知字段 / 非对象。
    #[test]
    fn 纯策略输入fail_closed() {
        let cell = policy_cell();
        assert!(
            cell.evaluate(&json!({"event": "PreToolUse"})).is_err(),
            "缺 text"
        );
        assert!(cell.evaluate(&json!({"text": "curl"})).is_err(), "缺 event");
        assert!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": 42}))
                .is_err(),
            "text 非字符串"
        );
        assert!(
            cell.evaluate(&json!({"event": 7, "text": "curl"})).is_err(),
            "event 非字符串"
        );
        assert!(
            cell.evaluate(&json!({"event": "PreToolUse", "text": "curl", "extra": 1}))
                .is_err(),
            "未知字段"
        );
        assert!(cell.evaluate(&json!(["x"])).is_err(), "输入非对象");
    }

    /// 规则形状坏在**装载期**（不在运行期才发现）。
    #[test]
    fn 纯策略规则形状被拒() {
        // 未知键（拼错的键 ⇒ 规则形状其实不对）
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            value["pipeline"][0]["rules"][0]["pattern"] = json!("curl");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 缺 id
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            if let Some(map) = value["pipeline"][0]["rules"][0].as_object_mut() {
                map.remove("id");
            }
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 缺 event
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            if let Some(map) = value["pipeline"][0]["rules"][0].as_object_mut() {
                map.remove("event");
            }
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 动作非法（`allow` **不是**规则动作）
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            value["pipeline"][0]["rules"][0]["action"] = json!("allow");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // contains 非字符串
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            value["pipeline"][0]["rules"][0]["contains"] = json!(3);
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 空规则表（恒 allow ⇒ 没有判别力）
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            value["pipeline"][0]["rules"] = json!([]);
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 未知 op 参数
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            value["pipeline"][0]["mode"] = json!("lenient");
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// `policy` 与布尔谓词动词**不得混用**（三值与 bool 没有定义的合取）。
    #[test]
    fn 纯策略与布尔动词混用被拒() {
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            value["pipeline"].as_array_mut().map(|ops| {
                ops.push(
                    json!({"op": "field_match", "field": "env", "cmp": "equals", "value": "prod"}),
                );
            });
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
        // 两个 policy op 也不行（输出形状会不唯一）。
        let bad = mutate_manifest(POLICY_MANIFEST, |value| {
            let op = value["pipeline"][0].clone();
            value["pipeline"].as_array_mut().map(|ops| ops.push(op));
        });
        assert!(DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err());
    }

    /// **输出形状随动词变化**：policy ⇒ 三值对象；布尔 recipe ⇒ 仍是 `{"match": bool}`。
    #[test]
    fn 纯策略输出形状是三值() {
        let cell = policy_cell();
        let schema = cell
            .descriptor()
            .output_schema
            .clone()
            .expect("policy recipe 必须声明输出 schema");
        let action_schema = schema
            .get("properties")
            .and_then(|p| p.get("action"))
            .cloned()
            .expect("输出 schema 必须声明 action");
        assert_eq!(
            action_schema.get("enum"),
            Some(&json!(["allow", "warn", "block"])),
            "输出必须是三值（不许压成 bool）"
        );
        // 布尔 recipe 的输出形状**不变**。
        let bool_schema = field_cell()
            .descriptor()
            .output_schema
            .clone()
            .expect("布尔 recipe 必须声明输出 schema");
        assert_eq!(
            bool_schema.get("properties").and_then(|p| p.get("match")),
            Some(&json!({"type": "boolean"})),
            "布尔 recipe 仍是 match:bool"
        );
        assert_eq!(
            field_cell().evaluate(&json!({"env": "prod", "region": "cn-east", "replicas": 4})),
            Ok(json!({"match": true})),
            "布尔 recipe 的输出形状不变"
        );
    }

    /// 纯策略 recipe 的**实例端口**与**契约切片**分离（ADR §4.8 裁决一）。
    #[test]
    fn 纯策略切片声明落进插件记录() {
        let cell = policy_cell();
        assert_eq!(cell.manifest_id(), "nt.policy_rules.pure");
        let claim = match cell.implements() {
            Some(claim) => claim,
            None => panic!("纯策略 recipe 应带 implements 切片声明"),
        };
        assert_eq!(claim.contract, "cognition.policy.v1");
        assert_eq!(claim.slice, "rule_policy_eval");
        let record = cell.to_plugin_record();
        // `capabilities` 只放**实例端口**（契约端口由 `implements` 引用）。
        assert_eq!(record.capabilities, vec!["policy.match.v1".to_owned()]);
        assert_eq!(record.payload_contract, "policy.verdict.v1");
        assert!(
            record
                .summary
                .contains("[implements cognition.policy.v1#rule_policy_eval]"),
            "插件记录应带切片声明: {}",
            record.summary
        );
        // K-G 的 recipe 不该被说成「感知」能力。
        assert_eq!(record.group, "cognition");
    }

    /// 纯 recipe 的**坐标闭集** = {P-G, K-G}。
    #[test]
    fn 纯配方坐标闭集() {
        // K-G（认知策略）现在**合法**。
        assert!(policy_cell().manifest_id() == "nt.policy_rules.pure");
        // 其它坐标仍然被拒（闭集，不是「任意坐标都能落」）。
        for coord in [("P", "Q"), ("K", "T"), ("A", "G")] {
            let bad = mutate_manifest(POLICY_MANIFEST, |value| {
                value["row"] = json!(coord.0);
                value["col"] = json!(coord.1);
            });
            assert!(
                DataCell::from_json_str_with_limits(&bad, &test_limits()).is_err(),
                "坐标 {}-{} 应被拒",
                coord.0,
                coord.1
            );
        }
    }
}
