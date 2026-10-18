//!  **运行期能力注册表** —— 让「能力树」从**被测量的对象**变成**被使用的对象**。
//!
//! ## 为什么有这个模块（2026-10-03 实测结论）
//!
//! 能力树（`crates/nt-core-capability-tree`）**该有的都有**：节点模型、registry
//! （`register()` 可新增节点）、依赖边、成熟度模型、反虚标审计（`maturity_audit()`）、
//! CLI、以及 CI 的 `audit-maturity --strict` 门。
//!
//! ⛔ 但**运行时不消费它** —— 实测 `neotrix-core/src` 与 `crates/neotrix-neobot/src`
//! 对 `nt-core-capability-tree` **零引用**；全仓只有它自己的 crate、`Cargo.toml`、
//! 两份文档与两个门脚本的基线提到它。
//!
//! ⇒ 准确的差距**不是**「缺一个涌现引擎」，而是「已建好的能力树是一套被测量、
//! 却不被使用与生长的对象」。本模块就是那个缺失的接线。
//!
//! ## 判据（见 `docs/architecture/EMERGENCE-ROADMAP-2026-10-03.md` §1）
//!
//! > **涌现 = 能力树在无人工干预下新增了节点，且该节点通过 `audit-maturity --strict`。**
//!
//!  可验证性**不靠新造度量**，而靠**已存在**的 `maturity_audit()` —— 它已经拒绝
//! 「声称成熟度超过证据支撑」的节点。
//!
//! ##  为什么放在 `crates/neotrix-neobot/`（层归属裁决）
//!
//! 候选 A：`neotrix-core/src/l1_action/` —— ⛔ 会被 L2–L6 依赖，
//! 且 `check-layer-deps.sh` 的 `SRC` **就是** `neotrix-core/src` ⇒ 选错会被门拦。
//!
//! 候选 B（**采纳**）：`crates/neotrix-neobot/` ——
//!  `check-layer-deps` 只扫 `neotrix-core/src` ⇒ 本 crate 不受它管；
//!  **且 `neotrix-core/Cargo.toml:104` 依赖 `neotrix-neobot`**
//! ⇒ 意识侧的生产者（`neotrix-core/src/l4_emotion/nt_feel_facade.rs`，
//! 实测已有生产消费者）**可以直接调用本模块**，**零层违规**。
//!
//! ⛔ 刻意**不重造** maturity 词汇表 / 节点判据 —— 一律用 `nt-core-capability-tree`
//! 的真类型。理由：重造会产生第二套判据，而那正是「反虚标」要防的东西。

use std::sync::{Mutex, OnceLock};

use nt_core_capability_tree::node::CapabilityNode;
use nt_core_capability_tree::registry::{CapabilityTreeRegistry, RegistryError};

use crate::nt_determinism::{sorted_keys, Digest};

/// 进程级注册表。
///
///  用 `OnceLock<Mutex<…>>` 而非 `static mut` / `lazy_static`：
/// - `OnceLock` 是 std（MSRV 1.70+），本仓已在 `nt_echo` 等处用同一形态；
/// -  **不引任何新依赖**（`once_cell` / `lazy_static` 在本 crate 里零使用）。
static REGISTRY: OnceLock<Mutex<CapabilityTreeRegistry>> = OnceLock::new();

fn slot() -> &'static Mutex<CapabilityTreeRegistry> {
    REGISTRY.get_or_init(|| Mutex::new(CapabilityTreeRegistry::default()))
}

// ══════════════════════════════════════════════════════════════════
//  **读侧 + 调用计数**（2026-10-04）
// ══════════════════════════════════════════════════════════════════
//
//  **为什么补这个**（ 本轮实测发现， 不是推理）：
// 改前本模块的公开面是  **只有写、没有读** ——
// `register_node`（写）+ `with_registry` / `node_count` / `maturity_findings`
// / `capability_digest`（全是「关于注册表的查询」）。
// ⇒  **没有任何生产路径能经这个进程级注册表「取到一个能力并调用它」。**
// ⇒  这是「有能力没接线」这一类缺陷的  **第 9 例**， 而且是
//  **结构性的**：注册表被当成**只写日志**， 而不是**可派发的能力面**。
//
//  **补上读侧后，还顺带解锁了一件三家对标仓库都做不到的事**：
//  **「注册了但没调用」的检测**。 对标结论（2026-10-04 深挖）：
//  `os-taxonomy` / `lcu` / `backburner`  **三家全部没有**
//  「注册了却零调用」的直接度量 ——  它们只能证明
//  「声明 == 现实」（计数、摘要、符号、差分对拍），
//  **但「注册了」与「被用了」是两个不同的事实**， 只有后者能靠计数证伪。
//
//  计数放**旁挂表**而非改 `CapabilityNode`：
//  ⛔ 不改另一个 crate 的节点类型（那会把 `nt-core-capability-tree`
//  ⛔ 变成「为了加一个计数器而承担语义」）。
/// 每个能力的调用次数（ **单调递增**， 只增不减）。
///
///  用 `OnceLock` + `Mutex<HashMap<String, u64>>` 而非 per-node `AtomicU64`：
///  节点本身在另一个 crate 里， 旁挂表让本 crate  **零侵入**。
static INVOKE_COUNTS: OnceLock<Mutex<std::collections::HashMap<String, u64>>> =
    OnceLock::new();

fn counts() -> &'static Mutex<std::collections::HashMap<String, u64>> {
    INVOKE_COUNTS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

///  **取一个能力节点 —— 注册表的「读侧」**（ 改前完全没有）。
///
///  这是  **唯一的生产调用路径**：能力被真正使用， **必须**经过这里。
/// ⇒  因此它同时是  **「有没有被用」这件事的唯一可信观测点**
///  （ 在别处打点都可以被绕过， 这里不行）。
///
/// # Errors
/// · 注册表锁投毒
/// · `id` 未登记 ⇒ `Ok(None)`（ **不是 Err**： 「没这个能力」是正常查询结果，
///   ⛔ 把它变成 Err 会让调用方分不清「不存在」与「系统坏了」）
pub fn lookup(id: &str) -> Result<Option<CapabilityNode>, String> {
    let found = {
        let reg = slot().lock().map_err(|e| format!("注册表锁投毒: {e}"))?;
        reg.nodes.get(id).cloned()
    };
    if found.is_some() {
        //  计数**只对真正取到的能力递增**： 未登记的 id  **不计数**
        //  （否则「查了 100 次不存在的 id」会被误读成「有 100 次真实调用」）。
        let mut c = counts().lock().map_err(|e| format!("计数锁投毒: {e}"))?;
        *c.entry(id.to_owned()).or_insert(0) += 1;
    }
    Ok(found)
}

///  **该 id 是否已登记进能力树**（ 供金丝雀做**反向核对**）。
///
///   **为什么必须有它**： 金丝雀的 `expect()` 是
///  **显式手写的主张清单**， 而能力树是**另一个真源**。
///  ⇒  若无此函数， 就会出现 **第三种状态**：
///  「金丝雀主张它接了线， 能力树里却根本没有它」
///  ⇒  **那比「有门没跑」更难查**（ 两个真源各说各话）。
pub fn has_node(id: &str) -> bool {
    slot()
        .lock()
        .map(|reg| reg.nodes.contains_key(id))
        .unwrap_or(false)
}

///  **按能力标签派发** ——  **两座 id 空间之间那座缺失的桥**。
///
///  能力树节点 id 形如 `NT-MEMORY::trade::trade_product_spec`，
///  而路由标签形如 `hybrid_retrieval` ⇒  **改前两者无法互达**，
///  于是「路由决策」永远变不成「一个可派发的能力」
///  ⇒ 这就是「注册了但没调用」的**结构性根因**。
///  `provides`  **本来就是连接键**， 而索引一直在维护它 ⇒ 只是没有 API。
///
///  **计数语义与 `dispatch_by_capability` 一致：**
///  **零副作用，纯解析**；标签无提供者 ⇒ 返回空 vec 且不计数。
///  计数只能经 `lookup` / `record_dispatch` 写入
/// （ 否则「路由到不存在的能力」或「只解析未执行」会被误读成「有真实调用」）。
pub fn resolve_by_capability(capability_tag: &str) -> Result<Vec<CapabilityNode>, String> {
    let ids = {
        let reg = slot().lock().map_err(|e| format!("注册表锁投毒: {e}"))?;
        reg.nodes_providing(capability_tag)
    };
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let node = {
            let reg = slot().lock().map_err(|e| format!("注册表锁投毒: {e}"))?;
            reg.nodes.get(&id).cloned()
        };
        if let Some(n) = node {
            out.push(n);
        }
    }
    Ok(out)
}

/// 同 [`resolve_by_capability`]，但**纯解析、不计数**。
///
/// ⚠️ 修复记录（OPEN-DEFECTS #4）：原实现在解析到节点后即 `counts += 1`，
/// ⇒ 「解析但未执行」被记成「已调用」，`registered_never_invoked()` 清单
/// 因此被污染（解析一次就永久消失）。现改为**无副作用的纯解析**。
///
/// 语义闭环：调用方执行成功后应自行调 [`record_dispatch`] 记一次真实派发；
/// 仅解析（路由命中、rationale 附注、探测）**绝不**影响计数。
pub fn dispatch_by_capability(capability_tag: &str) -> Result<Vec<CapabilityNode>, String> {
    resolve_by_capability(capability_tag)
}

///  **「注册了但一次都没被调用」的清单** ——  **三家参考仓库都没有的能力**。
///
///  返回 `(id, 已调用次数)`， **只含次数为 0 的**。
///  ⛔ 刻意**不做**覆盖率百分比： 分母（「本该被调用多少次」） 无从定义，
///  造一个假分母会得到一个 **看起来精确、实则无法证伪**的数字
///  （ 对标 `lcu/tested.py` 的原则：「Informational, never refuses」）。
pub fn registered_never_invoked() -> Result<Vec<String>, String> {
    let reg = slot().lock().map_err(|e| format!("注册表锁投毒: {e}"))?;
    let c = counts().lock().map_err(|e| format!("计数锁投毒: {e}"))?;
    let mut out: Vec<String> = reg
        .nodes
        .keys()
        .filter(|id| c.get(*id).copied().unwrap_or(0) == 0)
        .cloned()
        .collect();
    //  排序 ⇒ 输出确定（ 对标本 crate `nt_determinism::sorted_keys` 的纪律）
    out.sort();
    Ok(out)
}

///  **按 id 记一次真实派发**（2026-06 随 `capability_invoke` 新增）。
///
/// ## 为什么需要它
///
/// `dispatch_by_capability` 只按**标签**解析（`hybrid_retrieval` 这类路由标签），
/// 是纯解析、不计数；而「模型按 id 调用一个已上架能力」这条通路**还需要记账原语**。
///
/// ⛔ 刻意**不**在 executor 里直接操作 `counts()`：那是本模块的私有状态，
///   绕过它就等于把计数规则散到多处 ⇒ 将来改规则会漏改。
///
/// ## 与「查到的次数」的关系
///
/// `invoke_count` 只读，本函数是唯一的按 id 写入口（另一入口是 `lookup`
/// 的「取到即计数」）。二者的分工：**本函数记「派发发生了」，不记「能力被执行
/// 成功」** —— 执行结果由调用方的 `ok` 字段表达，混进计数会让「调用过」
/// 变成一个含混的数字。
///
/// # Errors
/// 计数锁投毒（结构性失败 ⇒ 调用方应决定是否上报）
pub fn record_dispatch(id: &str) -> Result<usize, String> {
    let mut c = counts().lock().map_err(|e| format!("计数锁投毒: {e}"))?;
    let slot = c.entry(id.to_owned()).or_insert(0);
    *slot += 1;
    Ok(*slot as usize)
}

///  某能力的调用次数（ 未登记或从未调用 ⇒ 0）。
pub fn invoke_count(id: &str) -> usize {
    counts()
        .lock()
        .map(|c| c.get(id).copied().unwrap_or(0) as usize)
        .unwrap_or(0)
}

///  把一个能力节点登记进运行期能力树。
///
/// ## 语义
/// -  **同 id 重复登记 = 幂等成功**（底层 `register()` 返回 `AlreadyExists`），
///    且 `node_count()` **不变** ⇒ 「同一能力被多处发现」天然收敛。
/// - 结构性失败 ⇒ 返回 `Err`（如锁投毒），由调用方决定是否上报。
///   ⛔ 刻意**不**在这里 `log::warn!` 后返回 `Ok` —— 那会让「登记失败」
///   与「登记成功」不可区分，正是 `check-silent-failure` 要抓的形态。
///
/// # Errors
/// `CapabilityTreeRegistry::register` 的错误（重复以外的结构性冲突）。
pub fn register_node(node: CapabilityNode) -> Result<(), String> {
    let mut reg = slot().lock().map_err(|e| format!("能力注册表锁投毒: {e}"))?;
    //  `register()` 对同 id **直接返回 `AlreadyExists`**（实测 `registry.rs:169-171`）。
    //    ⓰ 我一度以为它是 upsert —— 那是 **`merge_overlay`** 的行为（`:552-556` 就地更新），
    //    两者职责不同。⇒ 「同一能力被多处发现」必须在此**显式**收敛成幂等成功。
    //  按**错误变体**匹配（`RegistryError::AlreadyExists`），⛔ 不用字符串 ——
    //   字符串匹配会在文案改动时静默失效（我第一版就踩了：写的是英文
    //   `already exists`，而真实文案是中文，且我连变体名都没核实）。
    match reg.register(node) {
        Ok(()) => Ok(()),
        Err(RegistryError::AlreadyExists(_)) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

///  把运行期注册表**借给**一个需要 `&mut CapabilityTreeRegistry` 的生产者。
///
/// ## 为什么要这个入口（2026-10-03 实测）
/// 仓里现成的节点生产者签名统一是：
/// ```ignore
/// pub fn register_xxx_capability(registry: &mut CapabilityTreeRegistry) -> CapabilityNode
/// ```
/// ⇒ 它们**只认 `&mut`**，⛔ 无法通过 `register_node(node)` 那个「传成品」的入口。
///  若为此给每个生产者改签名，就是**为接线改 8 处生产代码**；
/// 而本函数让它们**原样调用**，接线成本降为一个 `with_registry`。
///
///  **为什么这个入口必须诚实地暴露 `&mut`**：调用方能拿到完整注册表，
/// 也就**能绕过本模块的 `AlreadyExists` 幂等语义**（`register_node` 会把
/// `AlreadyExists` 吞成 `Ok`，而这里不会）。
/// ⇒  因此 `bootstrap` 类调用方**必须自己断言结果**，
/// ⛔ 否则拓扑序写错会**静默失败**（详见 `bootstrap_trade_capabilities`）。
///
/// # Errors
/// 注册表锁投毒。
pub fn with_registry<R>(f: impl FnOnce(&mut CapabilityTreeRegistry) -> R) -> Result<R, String> {
    let mut reg = slot().lock().map_err(|e| format!("能力注册表锁投毒: {e}"))?;
    Ok(f(&mut reg))
}

/// **可上架 ∧ 本进程有派发器** —— 真正调得动的子集。
///
/// # 为什么要有这个「交集」（2026-10-08）
///
/// `nt_capability_market::listable()` 只判 `kind/license/version`
/// （`nt_capability_market.rs`），**完全不看本进程有没有派发器**。
/// 而派发器住在 `neotrix-core`，`neotrix-neobot` **不得反向依赖它**
/// （core → neobot 固定方向）⇒ 在 `neobot` CLI 与部分其它进程里，
/// 派发表恒空 ⇒ `dispatch()` 返 `None` ⇒ 每个 id 都得到
/// `CAPABILITY_BODY_NOT_EXECUTED`。
///
/// 症状：模型/用户被展示了一批**调不动**的能力，每次尝试都白跑一轮。
/// ⇒ 上架面必须按 `dispatch::is_registered(id)` 求交集。
///
/// # ⛔ 为什么**不**直接把不可调动的从市场里删掉
///
/// 那会让「能力缺口」重新变成**不可见**——正是 `nt_capability_market.rs`
/// 自己文档反对的（「若市场只显示可上架…不可见又回来了」）。
/// ⇒ 保留 `listed_but_not_dispatchable()` 做**诚实暴露**，
/// 本函数只用于**要真调**的上架面（tool 清单）。
pub fn dispatchable_ids() -> Result<Vec<String>, String> {
    let _ = seed_from_market_manifest();
    // ── S1.4：播种后把 registry 的契约字段同步进脊柱 ──────────────────
    //
    // ## 为什么同步点选在这里（而不是 seed 末尾）
    //
    // 播种与注册**先后顺序不确定**：
    // - `register_dispatcher` 在 Table 有 fn 时才能构造 executor；
    // - `seed_from_market_manifest` 只写 registry，不碰 Table。
    // 若只在 seed 末尾同步，而 register 更晚发生 ⇒ Table 当时为空 ⇒
    // 同步全部跳过 ⇒ 脊柱永远缺 license/version。
    //
    // ⇒ 放在**每次都会问**的 `dispatchable_ids` 里，两个顺序都能自愈：
    // register 先于 seed → 本次同步成功；
    // seed 先于 register → 下次调用时 Table 已就位，同样成功。
    //
    // ## 为什么代价可接受
    //
    // 每次多一次 registry 遍历 + 至多 6 次 `Spine::replace`（Arc 替换），
    // 与本函数原有的 `listable()` + `is_registered()` 同量级。
    // `replace` 不等待在途调用（drain=0），且在途者各自持有 Arc 不受影响。
    //
    // ⛔ 被拒项**不静默吞**：由 `spine_sync_rejections()` 显式暴露
    //（S1.4 的「不静默」纪律）。
    let _ = with_registry(|reg| {
        let (_ok, rejected) = nt_core_capability_tree::dispatch::sync_node_into_spine(reg);
        record_spine_sync_rejections(rejected);
    });
    // ── S2 迁移：`dispatch::is_registered`（问 Table）→ `spine.executability` ──
    //
    // ## 为什么换口径（不只是换调用点）
    //
    // `is_registered` 只问「Table 里有没有 fn 指针」⇒ **不问健康**。
    // `spine.executability` 是**派生**的：未登记 / `health()` 异常 / 清单
    // 声称 Scaffold 都会降级 ⇒ 一个**已挂掉**的能力不再被算作「调得动」。
    // 这正是 spine 文档头第 4 条承诺的「executability 派生，不再是手写声明」。
    //
    // ## 判据：S2.0 差分测试实测两套口径**完全同集**
    // ⇒ 本次迁移在当前状态下**行为等价**，落地的是"口径统一"而非"行为变更"。
    // 差异会在能力**不健康**时显现（那时新口径更保守，这是想要的）。
    let spine = nt_core_capability_tree::spine::global_spine();
    let guard = spine.lock().map_err(|_| "脊柱锁投毒".to_owned())?;
    with_registry(|reg| {
        crate::nt_capability_market::listable(reg)
            .into_iter()
            .map(|e| e.id)
            .filter(|id| {
                guard.executability(id) == nt_core_capability_tree::market::Executability::Executable
            })
            .collect()
    })
}

/// **S1.4：最近一次 `sync_node_into_spine` 的被拒清单**（`id: 原因`）。
///
/// ## 为什么要暴露它
///
/// `sync_node_into_spine` 是 fail-closed 的：缺 `license`/`version` 一律拒登。
/// 若这份被拒清单无处可查，就等于「能力静默消失」——
/// 正是 `nt_capability_market.rs` 文档反对的那件事
/// （「若市场只显示可上架，不可见又回来了」）。
/// ⇒ 与 `listed_but_not_dispatchable()` 同款纪律：**成对暴露**。
pub fn spine_sync_rejections() -> Vec<String> {
    SPINE_SYNC_REJECTIONS
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// 被拒清单的进程级存储（与派发表同为进程级全局，故用 Mutex）。
static SPINE_SYNC_REJECTIONS: std::sync::Mutex<Vec<String>> =
    std::sync::Mutex::new(Vec::new());

/// 记录最近一次同步的被拒项（由 `dispatchable_ids` 调用）。
fn record_spine_sync_rejections(rejected: Vec<String>) {
    if let Ok(mut g) = SPINE_SYNC_REJECTIONS.lock() {
        *g = rejected;
    }
}

/// **可上架 ∧ 本进程无派发器** —— 「登记了但此处调不动」的诚实清单。
///
/// 上架面用它**显式报出缺口**，而不是把能力藏起来。
pub fn listed_but_not_dispatchable() -> Result<Vec<String>, String> {
    let _ = seed_from_market_manifest();
    // S2 迁移：与 `dispatchable_ids()` **必须用同一套判据**，否则两者会
    // 互为补集却口径不同（一个问 Table 有没有 fn，一个问脊柱派生的
    // executability）⇒ 「调不动」的清单里会混进「其实调得动」的项。
    // ⛔ 故这里判 `!= Executable`（而非 `== DeclaredOnly`）：
    //    不健康 / 清单声称 Scaffold 的项**也**属于「此处调不动」。
    let spine = nt_core_capability_tree::spine::global_spine();
    let guard = spine.lock().map_err(|_| "脊柱锁投毒".to_owned())?;
    with_registry(|reg| {
        crate::nt_capability_market::listable(reg)
            .into_iter()
            .map(|e| e.id)
            .filter(|id| {
                guard.executability(id) != nt_core_capability_tree::market::Executability::Executable
            })
            .collect()
    })
}

/// 当前已登记的节点数 ——  **涌现门要盯的就是这个数**（见路线 §5 第 2 步）。
///
///  「节点数不增长即判红」是**反向护栏**：钉住涌现必须是**行为**，
/// 否则「接线完成」会退化成「一次性注册固定几个节点」。
pub fn node_count() -> usize {
    slot().lock().map(|r| r.nodes.len()).unwrap_or(0)
}

///  跑一次成熟度审计 —— 返回**虚标节点**列表（空 = 无虚标）。
///
///  这是判据的另一半：新增节点必须**过这一关**，否则「涌现」退化为刷节点。
pub fn maturity_findings() -> Vec<String> {
    match slot().lock() {
        Ok(reg) => reg.maturity_audit().into_iter().map(|f| f.id).collect(),
        Err(_) => vec!["<lock poisoned>".to_owned()],
    }
}

///  **涌现指纹** —— 运行期能力树状态的**可复现单值摘要**。
///
/// ## 为什么需要它（2026-10-05）
///
/// 涌现探针原先只能报 `node_count()` 与若干计数。⛔ **计数不足以判定涌现**：
/// 「5 个能力节点」既可能是 5 次真实生长，也可能是同一次 bootstrap 的重复登记；
/// 更糟的是**节点换了一对而数量不变**时，计数完全看不见 —— 而那正是
/// 「能力被悄悄换掉」最需要被发现的形态。
///
///  指纹把「能力树当前是什么」压成一个 `u64`：同一状态 ⇒ 同一值；
/// 任一节点 id 或虚标结论变化 ⇒ 值变。⇒ 涌现从「数得出来」变成「比得了」。
///
/// ##  键序：⓰ 我第一版的理由是**错的**，实测修正
///
/// ⓰ 我原写「本函数必须先排序，否则指纹会漂移」—— 那是**想当然**。
/// 编译实测发现 `CapabilityTreeRegistry::nodes` 是 **`indexmap::IndexMap`**
/// 而非 `HashMap`，而 `IndexMap` **保持插入序** ⇒ 直接遍历**本来就是确定的**。
/// ⇒ 所以此处排序**不是**在修一个现存 bug。
///
///  那为什么仍然排序？（这才是它现在的正当理由）
/// 1. **防未来换容器**：本函数的价值就是「可复现」这个契约，而契约不该
///    依赖「某个字段恰好是插入序映射」这一实现细节。哪天有人为了性能把它
///    换成 `HashMap`，指纹会**静默**开始漂移，而**没有任何测试会红**。
///    排序把这个隐患变成不可能，代价 2 行。
/// 2. 与 [`crate::nt_determinism::sorted_keys`] 同款纪律，跨调用方可读。
/// 3. ⚠️ 附带收益：排序对**顺序敏感型容器**同样正确，不依赖「有序映射」假设。
///
/// ## ⛔ 锁投毒返回 `Err` 而非 `0`
///
/// 「无法测量」绝不能长得像「空树」—— 那会让探针把测量失败读成「涌现尚未发生」。
///
/// # Errors
/// 注册表锁投毒。
pub fn capability_digest() -> Result<u64, String> {
    let reg = slot().lock().map_err(|e| format!("能力注册表锁投毒: {e}"))?;
    let ids = sorted_keys(reg.nodes.keys().cloned());
    let mut d = Digest::new()
        .section("consciousness-capability-tree")
        .variant(1)
        .field_u64(ids.len() as u64)
        .field_sorted_keys(&ids);
    let mut findings: Vec<String> = reg.maturity_audit().into_iter().map(|f| f.id).collect();
    findings.sort();
    d = d.field_u64(findings.len() as u64);
    for f in &findings {
        d = d.field_str(f);
    }
    Ok(d.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nt_core_capability_tree::node::Domain;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);
    ///  注册表是**进程全局**的（`OnceLock<Mutex<…>>`），而 `cargo test` **并行跑**
    /// ⇒ 断言 `before + 1` 会被别的测试同时 `register` 打破。
    /// ⓰ 我第一版就是这么写的，实测报 `left: 2, right: 1`
    /// ⇒ 本模块内所有测试**必须**持这把锁才能对节点数下断言。
    static SERIAL: Mutex<()> = Mutex::new(());

    fn serial<T>(f: impl FnOnce() -> T) -> T {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        f()
    }

    fn probe_node(tag: &str) -> CapabilityNode {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        CapabilityNode::new_primitive(
            format!("probe::{tag}::{n}"),
            Domain::Core,
            vec![format!("probe.capability.{tag}")],
        )
    }

    ///  接线本身能被执行 —— 这正是「运行时不消费它」那个缺陷的**回归**。
    #[test]
    fn 节点可被运行期登记且计数增长() {
        serial(|| {
            let before = node_count();
            register_node(probe_node("wire")).expect("register");
            assert_eq!(node_count(), before + 1, "登记后节点数必须 +1");
        });
    }

    ///  **幂等语义**：同 id 重复登记**不报错、也不使节点数增长**。
    ///
    ///  这条测试的由来：我第一版按「错误串含 `already exists` ⇒ 幂等成功」
    /// 写特判，而**真实错误变体是 `RegistryError::AlreadyExists`**、
    /// 错误文案是中文 ⇒ 字符串匹配永不命中 = 死代码，被测试当场抓到。
    #[test]
    fn 同id重复登记幂等成功且计数不变() {
        serial(|| {
            let node = probe_node("idem2");
            register_node(node.clone()).expect("first");
            let after = node_count();
            register_node(node).expect("重复登记应幂等成功");
            assert_eq!(node_count(), after, "重复登记不应使节点数增长");
        });
    }

    ///  新增节点不得引入成熟度虚标 —— 判据的后半段。
    #[test]
    fn 新增节点不引入成熟度虚标() {
        serial(|| {
            register_node(probe_node("maturity")).expect("register");
            assert!(
                maturity_findings().is_empty(),
                "新增节点引入了虚标：{:?}",
                maturity_findings()
            );
        });
    }

    ///  涌现指纹必须**可复现** —— 同一状态两次取值必须相等。
    ///
    ///  这是 `capability_digest` 存在的全部理由：若它不可复现，
    /// 「比指纹判涌现」就退化成「比噪声」，比没有指纹更坏。
    ///
    /// ⛔ 注册表是**进程全局**且 `cargo test` **并行跑** ⇒ 必须持 `SERIAL`
    /// 才能对「两次取值相等」下断言（否则别的测试中途 register 会打破它）。
    #[test]
    fn 涌现指纹可复现() {
        serial(|| {
            let a = capability_digest().expect("digest");
            let b = capability_digest().expect("digest");
            assert_eq!(a, b, "同一状态下涌现指纹必须可复现");
        });
    }

    ///  指纹必须对**节点集变化**敏感 —— 否则它测不出涌现。
    ///
    /// ⚠️ 这里断言的是**敏感**（指纹变了），不是「等于某个常量」：
    /// 注册表是进程全局的，具体数值依赖其它测试是否已 register ⇒ 钉常量必假失败。
    /// golden 常量对「全局可变状态」本就不适用（`ra2.exe` 全仓也没有）。
    #[test]
    fn 涌现指纹对新增节点敏感() {
        serial(|| {
            let before = capability_digest().expect("digest");
            register_node(probe_node("digest-sensitive")).expect("register");
            let after = capability_digest().expect("digest");
            assert_ne!(
                before, after,
                "新增能力节点后指纹必须变化，否则测不出涌现"
            );
        });
    }
}

#[cfg(test)]
mod read_side_tests {
    use super::*;

    ///  **「注册了但没调用」必须可测** ——  这是本轮补读侧的核心目的。
    ///
    ///  三家对标仓库（`os-taxonomy` / `lcu` / `backburner`）
    /// **全部没有**这个度量：它们只能证明「声明 == 现实」，
    ///  **但「注册了」与「被用了」是两个不同的事实。**
    #[test]
    fn 注册后未被lookup的能力会出现在never_invoked清单里() {
        let id = "test::read_side::never_invoked_probe";
        let node = CapabilityNode::new_primitive(
            id.to_owned(),
            nt_core_capability_tree::node::Domain::Mind,
            vec!["test.read_side".to_owned()],
        );
        //  幂等登记（ 重复跑不会因 AlreadyExists 而红）
        let _ = register_node(node.clone());

        //  此刻它**已注册、零调用** ⇒  必须在清单里
        let never = registered_never_invoked().expect("锁");
        assert!(never.contains(&id.to_owned()), " 已注册未调用的能力应被列出");

        //  **读侧一次** ⇒  立刻从清单里消失（ 这是「可被调用」的证明）
        let got = lookup(id).expect("锁").expect("应能取到");
        assert_eq!(got.id, id, " lookup 必须返回该节点");
        assert_eq!(invoke_count(id), 1, " 取到即计数");
        let never2 = registered_never_invoked().expect("锁");
        assert!(
            !never2.contains(&id.to_owned()),
            " 被取到过 ⇒  **不再是**「注册了但没调用」"
        );
    }

    ///  **未登记的 id  不许被计数** ——  否则「查了 100 次
    /// 不存在的 id」会被误读成「有 100 次真实调用」。
    #[test]
    #[allow(non_snake_case)]
    fn 未登记的id_lookup返回None且不计数() {
        let ghost = "test::read_side::ghost";
        assert!(lookup(ghost).expect("锁").is_none(), " 未登记 ⇒ None（⛔ 不是 Err）");
        assert_eq!(invoke_count(ghost), 0, " 未登记  **不得**计数");
    }

    ///  计数必须**单调**：重复 lookup ⇒ 计数累加（ 不是置位）。
    #[test]
    fn 计数单调累加() {
        let id = "test::read_side::monotonic";
        let node = CapabilityNode::new_primitive(
            id.to_owned(),
            nt_core_capability_tree::node::Domain::Mind,
            vec!["test.read_side".to_owned()],
        );
        let _ = register_node(node);
        for expect in 1..=3 {
            let _ = lookup(id).expect("锁").expect("已登记");
            assert_eq!(invoke_count(id), expect, " 计数应单调累加到 {expect}");
        }
    }

    /// **dispatch 是纯解析、不计数；record_dispatch 才是派发记账** ——
    /// OPEN-DEFECTS #4 回归：解析即计数会让「parsed but never executed」
    /// 污染 `registered_never_invoked()`。
    #[test]
    fn dispatch只解析不计数_record_dispatch才计数() {
        let id = "test::read_side::dispatch_no_count";
        let node = CapabilityNode::new_primitive(
            id.to_owned(),
            nt_core_capability_tree::node::Domain::Mind,
            vec!["test.read_side.dispatch".to_owned()],
        );
        let _ = register_node(node);
        let tag = "test.read_side.dispatch";

        let before = invoke_count(id);
        let resolved = dispatch_by_capability(tag).expect("锁");
        assert!(
            resolved.iter().any(|n| n.id == id),
            "dispatch 必须解析出该节点"
        );
        assert_eq!(
            invoke_count(id),
            before,
            "dispatch 是纯解析 ⇒ 计数不得变"
        );

        let after = record_dispatch(id).expect("锁");
        assert_eq!(after, before + 1, "record_dispatch 必须计数 +1");
        assert_eq!(invoke_count(id), before + 1);
    }
}

/// **从共享清单惰性播种**（2026-10-06，方案 A）。
///
/// ## 为什么需要它
///
/// 播种的真身在 `neotrix-core`（`bootstrap_trade_capabilities`，且
/// `apply_market_meta` 会写 `market.*` 键），而 `tool_schemas` 在本 crate。
/// 依赖方向固定 `core → neobot` ⇒ **工作区里没有任何 crate 同时依赖两侧**
/// ⇒ 服务进程里注册表恒空 ⇒ `capability_invoke` **永不上桌**。
///
/// ## 它做什么 / 不做什么
///
/// - ✅ 把**「这个能力是什么」**（`id` / `category` / `description`）播种进注册表 ——
///   这些是 `nt_core_capability_tree::market::TRADE_MANIFEST` 里的**纯数据**；
/// - ✅ 补 `version`（本 crate 的 `env!("CARGO_PKG_VERSION")`）与
///   `license`（共享串）—— `is_listable()` 要求二者齐备；
/// - ⛔ **不**在这里注册可执行实现（那在 core）⇒ 本函数**只让能力「可见」**，
///   调用仍会 fail-closed（`CAPABILITY_BODY_NOT_EXECUTED`）。
///
/// ## 为什么 version 可以取本 crate 的
///
/// 两个 crate 都是 `version.workspace = true` ⇒ 当前同为 `0.23.0`，
/// 由 `scripts/ops/check_version_sync.py` 守护；一旦分叉门会红。
/// ⚠️ 这**不是**「谁离实现近谁报」——而是两侧共享同一个 workspace 版本号，
/// 故本 crate 的 `env!` 与 core 的 `env!` **解析结果相同**。
///
/// **幂等**：已存在的 id 直接跳过，可反复调用。
pub fn seed_from_market_manifest() -> Result<usize, String> {
    use nt_core_capability_tree::market::{keys, OFFICE_MANIFEST, TRADE_LICENSE, TRADE_MANIFEST};
    use nt_core_capability_tree::node::{CapabilityKind, CapabilityNode};
    let ver = env!("CARGO_PKG_VERSION").to_owned();
    let mut added = 0usize;
    // 两个清单**同级播种**，各带自己的 LICENSE 串（本仓适配器皆为 NeoTrix Internal）
    for (manifest, license) in [
        (TRADE_MANIFEST, TRADE_LICENSE),
        (OFFICE_MANIFEST, TRADE_LICENSE),
    ] {
        for e in manifest {
            with_registry(|reg| {
                if reg.nodes.contains_key(e.id) {
                    return;
                }
            let mut meta = std::collections::HashMap::new();
            meta.insert(
                keys::VERSION.to_owned(),
                serde_json::Value::String(ver.clone()),
            );
            meta.insert(
                keys::LICENSE.to_owned(),
                serde_json::Value::String(license.to_owned()),
            );
            meta.insert(
                keys::CATEGORY.to_owned(),
                serde_json::Value::String(e.category.to_owned()),
            );
            meta.insert(
                keys::DESCRIPTION.to_owned(),
                serde_json::Value::String(e.description.to_owned()),
            );
            let mut node =
                CapabilityNode::new_primitive(e.id.to_owned(), e.domain, Vec::new());
            node.kind = CapabilityKind::Skill;
            node.metadata = meta;
            reg.nodes.insert(e.id.to_owned(), node);
            added += 1;
            })?;
        }
    }
    Ok(added)
}

#[cfg(test)]
mod market_seed_tests {
    use super::*;

    /// 且带齐 `market.version` / `market.license` / `market.category`
    /// —— 缺任一项都会被 `is_listable()` 判为不可上架。
    ///
    /// ⛔ 本文件另有一个 `mod tests`，此处**必须单开 mod**，
    /// 否则 `serial()` 锁不同步、且会与那边共享全局注册表状态。
    #[test]
    fn trade能力被自动播种进市场注册表() {
        use nt_core_capability_tree::market::keys;
        // 幂等：重复播种安全（已存在的 id 直接跳过）
        let _ = seed_from_market_manifest().expect("播种");

        let (found, ver, lic, cat) = with_registry(|reg| {
            let n = reg
                .nodes
                .get("NT-MIND::trade::foreign_trade_full_cycle")
                .expect("trade 能力必须被播种进注册表");
            let g = |k: &str| {
                n.metadata
                    .get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned()
            };
            (
                n.id.clone(),
                g(keys::VERSION),
                g(keys::LICENSE),
                g(keys::CATEGORY),
            )
        })
        .expect("registry");

        assert_eq!(found, "NT-MIND::trade::foreign_trade_full_cycle");
        assert!(!ver.is_empty(), "market.version 缺失 ⇒ 不可上架");
        assert!(!lic.is_empty(), "market.license 缺失 ⇒ 不可上架");
        assert_eq!(cat, "trade/full-cycle");
    }

    /// Office 能力随双清单播种，且三键齐备（version/license/category）。
    ///
    /// ⛔ 不断言节点总数：注册表是进程全局，并行测试随时会加节点，
    /// 钉总数必假失败（本文件 `mod tests` 已有实测 `left: 2, right: 1`）。
    #[test]
    fn office能力被播种且三键齐备() {
        use nt_core_capability_tree::market::keys;
        // 幂等：重复播种安全（已存在的 id 直接跳过）
        let _ = seed_from_market_manifest().expect("播种");

        let (found, ver, lic, cat) = with_registry(|reg| {
            let n = reg
                .nodes
                .get("NT-ACT::nt_file_ability::office")
                .expect("office 能力必须被播种进注册表");
            let g = |k: &str| {
                n.metadata
                    .get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned()
            };
            (
                n.id.clone(),
                g(keys::VERSION),
                g(keys::LICENSE),
                g(keys::CATEGORY),
            )
        })
        .expect("registry");

        assert_eq!(found, "NT-ACT::nt_file_ability::office");
        assert!(!ver.is_empty(), "market.version 缺失 ⇒ 不可上架");
        assert!(!lic.is_empty(), "market.license 缺失 ⇒ 不可上架");
        assert_eq!(cat, "file/office");
    }
}

#[cfg(test)]
mod spine_sync_tests {
    use super::*;

    /// 与 `mod tests` 的 `SERIAL` **不同的锁**，但保护**同一个**进程级注册表。
    ///
    /// ⚠️ 两把锁互不排斥 ⇒ 两个 mod 的测试仍可能并发。
    /// 本仓既有事实：`tests` mod 的注释已记录过「测试并行打破节点数断言」
    /// （实测 `left: 2, right: 1`）。为不扩大问题面，本 mod 的断言
    /// **只针对单 id 的脊柱描述符**，不做节点数比较 ⇒ 无需与他 mod 串行。
    fn serial<T>(f: impl FnOnce() -> T) -> T {
        static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        f()
    }

    /// **S1.4 端到端**：播种 + 登记 ⇒ 脊柱里该 id 的**契约字段非空**。
    ///
    /// ## 这条测试锁的是整条链，而不是某一环
    ///
    /// S1.1（清单扩字段）/ S1.2（sync 函数）/ S1.3（登记带真元数据）
    /// 各自的单测都在 `nt-core-capability-tree` 内。**跨 crate 的接线只有
    /// 这一条能验** —— 它证明「播种 → 同步 → 脊柱拿到 license/version」
    /// 真的串起来了。
    ///
    /// ## 为什么这是 S1 的兑现点
    ///
    /// ADR §2.3 的风险是：`license`/`version` 空 ⇒ `spine::dispatchable_ids()`
    /// 把每条都跳过 ⇒ **能力市场整体消失**。本测试正面证伪该风险。
    #[test]
    fn 播种登记后脊柱拿到契约字段() {
        serial(|| {
            // 取清单里真实存在且可执行的 id（trade 能力）
            let id = "NT-MIND::trade::trade_quote_negotiation";
            // 登记派发器（写 Table；S1.3 已让它带清单元数据）
            nt_core_capability_tree::dispatch::register_dispatcher(
                id,
                |_i, _in, _s| Box::pin(async { Ok(serde_json::json!({"stdout": ""})) }),
            )
            .expect("注册派发器");

            // 走真实入口（内含 seed + sync）
            let ids = dispatchable_ids().expect("取可调度 id");
            assert!(ids.iter().any(|x| x == id), "⭐ trade 能力应在可调度清单里：{ids:?}");

            // ⭐⭐ 核心断言：脊柱描述符拿到了契约字段
            let sp = nt_core_capability_tree::spine::global_spine();
            let g = sp.lock().expect("脊柱锁");
            let d = g.descriptor(id).expect("脊柱里应有 trade 能力");
            assert!(
                !d.license.trim().is_empty(),
                "⭐⭐⭐ license 为空 ⇒ spine::dispatchable_ids 会跳过它 ⇒ 能力市场消失"
            );
            assert!(
                !d.version.trim().is_empty(),
                "⭐⭐⭐ version 为空 ⇒ 同上"
            );
        });
    }

    /// **S2.0 差分测试**：两套口径在当前实现下是否同集。
    ///
    /// ## 这条测试的真实作用（比 TODO 写的弱）
    ///
    /// TODO 写「该测试在 S1 完成前**必然失败**」—— 实测**不必然**：
    /// `spine::executability()` 的派生条件是「未登记 / health 异常 / 清单
    /// 声称 Scaffold」，⛔ **并不检查 license/version**
    /// ⇒ 即便 S1 未做（描述符里没有契约字段），两边也可能已经同集。
    ///
    /// ⇒ 本测试的定位应是**迁移期的回归锁**（保证替换口径后行为不变），
    /// 而不是「证明 S1 修了某个 bug」。ADR §2.3 对该风险的描述有误，
    /// 已在 ADR 中纠正。
    #[test]
    fn 两套口径差分() {
        serial(|| {
            // ⛔ fixture **自己造**（LESSONS L6：别依赖环境里恰好存在的东西）。
            //    首版没造 ⇒ 单跑时 Table/spine 双空 ⇒ 两边都是空集 ⇒ 差分无意义
            //    （实测 `旧口径 {} / 新口径 {}`，断言「新口径不应为空」直接红）。
            for id in [
                "NT-MIND::trade::foreign_trade_full_cycle",
                "NT-MIND::trade::trade_quote_negotiation",
            ] {
                nt_core_capability_tree::dispatch::register_dispatcher(
                    id,
                    |_i, _in, _s| Box::pin(async { Ok(serde_json::json!({})) }),
                )
                .expect("注册派发器");
            }
            let old: std::collections::BTreeSet<String> =
                dispatchable_ids().expect("旧口径").into_iter().collect();
            let sp = nt_core_capability_tree::spine::global_spine();
            let new_raw: std::collections::BTreeSet<String> =
                sp.lock().expect("脊柱锁").dispatchable_ids().into_iter().collect();
            // S2 差分范围：只比市场派生域。`plugin::` 是 hub 清单发现、直登脊柱的
            // （旧口径 `dispatchable_ids()` 按构造只看市场 `listable`，永不含它们），
            // 且 hub e2e 测试与本测试各持不同的进程内串行锁（`guard()` vs `serial()`），
            // 并行跑时 `plugin::t_hub_e2e` 的瞬态登记会漏进 `new` —— 那是测试隔离问题，
            // 不是迁移分叉（实测 2026-10-14：单跑绿、全量红，差集恒为该瞬态 id）。
            // 故差分前剔除 `plugin::`，hub 插件的覆盖由 hub e2e 测试负责。
            let new: std::collections::BTreeSet<String> =
                new_raw.into_iter().filter(|id| !id.starts_with("plugin::")).collect();
            let old_scoped: std::collections::BTreeSet<String> =
                old.into_iter().filter(|id| !id.starts_with("plugin::")).collect();
            // 实测（2026-10-09）：两套口径**完全同集**，迁移在当前状态下行为等价。
            // ⛔ 故下面是**真断言**而非"先记录现状"：若将来某次改动让两者分叉，
            //    这条会立刻指出差异，而那正是迁移期的回归信号。
            let only_old: Vec<_> = old_scoped.difference(&new).collect();
            let only_new: Vec<_> = new.difference(&old_scoped).collect();
            assert!(
                only_old.is_empty() && only_new.is_empty(),
                "⭐⭐ 两套口径分叉了 ⇒ S2 迁移不是行为等价的：\n\
                 仅旧口径有（脊柱漏报）: {only_old:?}\n\
                 仅新口径有（脊柱多报）: {only_new:?}"
            );
            assert!(!new.is_empty(), "新口径不应为空集（fixture 未生效？）");
        });
    }

    /// **S1.4「不静默」纪律**：被拒清单必须**可查**。
    ///
    /// ⛔ 若 fail-closed 的被拒项无处可查，就等于「能力静默消失」。
    #[test]
    fn 被拒清单可查而非静默() {
        serial(|| {
            let _ = dispatchable_ids();
            // 本函数可调用且返回 Vec（不 panic、不锁死）——
            // 有具体被拒项时内容非空，无被拒项时为空数组，二者都是合法状态。
            let r = spine_sync_rejections();
            for item in &r {
                assert!(
                    item.contains(':'),
                    "⭐ 被拒项必须带原因（`id: 原因`），否则无法行动：{item}"
                );
            }
        });
    }
}
