//! 能力**派发端口** —— 与 `market` 清单同一套依赖倒置模式。
//!
//! ## 为什么端口在这里
//!
//! `capability_invoke` 的**执行入口**在 `neotrix-core`（`nt_act_trade`），
//! 而**调用方**在 `neotrix-neobot`。依赖方向固定 `core → neobot`
//! ⇒ neobot 无法直接触达 core 的实现，**且工作区里没有任何 crate 同时依赖两侧**
//! ⇒ 与 `market::TRADE_MANIFEST` 同一处境。
//!
//! 既然清单已经用「接口下沉共享 crate」解开，**派发也用同一手法**：
//!
//! ```text
//!   neotrix-core（实现）  ──register_dispatcher()──▶┐
//!                                                  ├─▶ nt-core-capability-tree
//!   neotrix-neobot（消费）───dispatch()────────────▶┘
//! ```
//!
//! ## 关键性质
//!
//! - **无实现时 `dispatch` 返回 `None`** ⛔ **不是**错误、**不是**空成功
//!   ⇒ 调用方据此保持 fail-closed（`CAPABILITY_BODY_NOT_EXECUTED`）。
//!   这条最重要：端口存在**绝不能**让「未执行」看起来像「执行了」。
//! - **注册与调用可在不同进程**：本进程内未注册就是 `None`，
//!   生产里 neobot 进程不会注册 ⇒ 由装配层在同进程内注册后才可用。
//! - 全局表用 `Mutex` ⇒ 线程安全，且**不含任何 `unsafe`**。
//!
//! ## 与 `signal()` 的关系
//!
//! 实现方在**真正的派发路径**里调
//! `nt_capability_canary::signal(会话键, 树 id)`
//! （core 的 `TradeCapabilityRegistry::get()` 已如此）⇒
//! 端口一旦被调用，金丝雀的 `fired_count` 才会动。
//!
//! **会话键随本端口一起传达**（2026-10-07，修 `OPEN-DEFECTS` P1-5）：
//! 金丝雀窗口已按会话分桶，若实现方拿不到会话键，打点就无处归属
//! ⇒ 端口签名必须携带它。

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// 派发函数签名：`输入 id` → `输入负载` → `会话键` → `结构化结果`。
///
/// # ⛔⛔ **本签名目前与实际执行形态不匹配 —— 不要据此注册实现**
///
/// 实测（2026-10-06）：trade 能力的执行入口是
/// `TradeCapability::execute_trade`，而它是 **`async fn`**
/// （`nt_act_trade/capability_registry.rs:32`）。
///
/// 本类型是**同步** `fn` 指针 ⇒ **承载不了 async 执行**。
///
/// 第二个障碍：`TradeCapabilityRegistry` 只有 `new() -> Self`（实例），
/// **没有全局单例**，而 `create_default_registry()` 的非测试引用为 0
/// ⇒ 无捕获的 `fn` 指针**无处取得注册表**。
///
/// ⇒ **在签名改为 async（装箱 future）且注册表有全局落点之前，
/// `register_dispatcher` 不应被真实实现调用。**
/// 现在唯一正确的用法就是测试（同步、可控），
/// 而生产里 `dispatch` 返回 `None` ⇒ 调用方 fail-closed ⇒ **与接线前行为一致**。
///
/// 详见 `docs/architecture/FOLLOWUP-TASKS-2026-10-06.md`。
/// 装箱 future 的别名 —— **刻意用 `std`，不给本 crate 加 `futures` 依赖**
/// （共享 crate 不该为端口引入运行时依赖）。
pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

/// 派发函数签名（**async**）。
///
/// # ✅ 签名已与实际执行形态对齐（2026-10-06修正）
///
/// 实测：`TradeCapability::execute_trade` 是 `async fn`
/// （`nt_act_trade/capability_registry.rs:32`），而 `execute_trade` 的
/// 非测试调用者为 **0** ⇒ 没有既有 async 上下文约束本端口的形状，
/// 故**直接对齐 async**，而不是逼实现方用 `block_on` 包一层
///（后者在 async 上下文里会**嵌套运行时**，是真实的死锁风险）。
///
/// **执行器归属**：本端口**不选执行器** —— 谁调用谁提供
/// （neobot 与 core 都已有 `tokio`）⇒ 端口只产出 future，不drive 它。
///
/// # 第三个参数 = 金丝雀**会话键**（2026-10-07）
///
/// 实现方执行成功后要调 `signal(会话键, 树 id)`；窗口按会话分桶
/// ⇒ 会话键必须从调用方一路传到这里，否则打点无法归属
///（修 `OPEN-DEFECTS` P1-5「金丝雀窗口进程全局，多会话互相 reset」）。
///
/// # 仍存一个障碍（见 T4.5）
///
/// `TradeCapabilityRegistry` 只有 `new() -> Self`（实例），
/// **无全局单例** ⇒ 无捕获的 `fn` 指针**取不到注册表**。
/// core 侧需增设全局落点（或改用捕获式注册）。在此之前
/// `register_dispatcher` 不应被真实实现调用；生产 `dispatch` 返回 `None`
/// ⇒ 调用方 fail-closed ⇒ **与接线前行为一致**。
pub type DispatchFn =
    fn(&str, serde_json::Value, &str) -> BoxFuture<'static, Result<serde_json::Value, String>>;

type Table = BTreeMap<String, DispatchFn>;

fn table() -> &'static Mutex<Table> {
    static T: OnceLock<Mutex<Table>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(Table::new()))
}

/// 注册一个能力的派发实现（**覆盖同名**，便于测试重装）。
///
/// 生产应由**实现所在 crate**（core）在播种/装配时调用，**不要**由消费方注册
/// —— 否则消费方就能为别人的能力提供实现，端口就失去了隔离意义。
pub fn register_dispatcher(id: &str, f: DispatchFn) -> Result<(), String> {
    let mut t = table().lock().map_err(|e| format!("派发表锁投毒: {e}"))?;
    t.insert(id.to_owned(), f);
    drop(t);
    // ⇒ 自动登记到脊柱（存量通路不许在脊柱口径里"消失"）。
    //    登记失败**不**影响 `register_dispatcher` 的成功语义（派发表已就位），
    //    但脊柱里会缺项 ⇒ `dispatchable_ids()` 漏报，故用 `sync_one_into_spine`
    //    的返回值在测试里断言，生产不阻断（派发表才是权威执行面）。
    // ⇒ 自动登记到脊柱（存量通路不许在脊柱口径里"消失"）。
    //    登记失败**不**影响 `register_dispatcher` 的成功语义（派发表已就位）。
    //
    // ⛔ **不再传硬编码描述**（S1.3）。修复前恒传
    //    `("", "经 dispatch::register_dispatcher 登记的执行器")`，其危害有二：
    //    ① `category` 空 ⇒ `score_descriptor` 的分组权重（2.0）整档失效；
    //    ② 那句常量描述对**每个**能力都一样 ⇒ 相关性打分只能靠 id 区分，
    //       且它是纯噪音，不是真实描述。
    //    ⇒ 改为从市场清单取真元数据；不在清单里的**如实说未声明**，
    //       不编造描述（S1.4 会用 registry 的 license/version 再补一轮）。
    // ⛔ 不复用 `descriptor_from`：那条要求 license/version 非空（fail-closed 的门），
    //    而此处是**播种前**的登记，此刻 registry 可能尚未填上这两个字段。
    //    ⇒ 此处只取「清单能给」的字段，契约门留给 `sync_node_into_spine`（S1.4）。
    let desc = match crate::market::manifest_entry(id) {
        Some(m) => {
            let mut d = CapabilityDescriptor::new(id, m.description).with_category(m.category);
            if !m.tags.is_empty() {
                d = d.with_tags(&m.tags);
            }
            if let Some(sc) = m.input_schema() {
                d = d.with_input_schema(sc);
            }
            d
        }
        None => CapabilityDescriptor::new(id, "未在市场清单中声明（元数据缺失）"),
    };
    let _ = crate::spine::with_spine(|sp| {
        let exec: std::sync::Arc<dyn crate::spine::CapabilityExecutor> =
            std::sync::Arc::new(SpineExecutor::new(desc.clone(), f));
        if sp.contains(id) {
            sp.replace(exec).map(|_| ())
        } else {
            sp.register(exec)
        }
    })
    .and_then(|inner| inner);
    Ok(())
}

/// 派发到某个能力。
///
/// - `Ok(Some(v))` ⇒ **真实执行过**，`v` 是实现返回的结果；
/// - `Ok(None)` ⇒ **本进程没有该能力的实现** ⇒ 调用方**必须** fail-closed；
/// - `Err(e)` ⇒ 实现已调用但**执行失败**（锁投毒等基础设施问题）。
///
/// `session` 原样传给实现 ⇒ 实现成功后的金丝雀打点归属该会话。
pub fn dispatch(
    id: &str,
    input: serde_json::Value,
    session: &str,
) -> Result<Option<BoxFuture<'static, Result<serde_json::Value, String>>>, String> {
    let f = {
        let t = table().lock().map_err(|e| format!("派发表锁投毒: {e}"))?;
        t.get(id).copied()
    };
    match f {
        // ⛔ 找不到实现 ⇒ None。**绝不能**退化成 `Ok(Some(json!({})))`
        //    ——那会让「没实现」看起来像「执行成功」。
        None => Ok(None),
        Some(f) => Ok(Some(f(id, input, session))),
    }
}

/// 已注册的实现数量（供门与诊断读取）。
pub fn registered_count() -> usize {
    table().lock().map(|t| t.len()).unwrap_or(0)
}

/// 某个 id 在**本进程**是否已注册派发实现（**id 级**探针，只读）。
///
/// # ⭐ 为什么需要它（两个已有的读数都答不了这道题）
///
/// - `market::ManifestEntry::executability` 是**仓级编译期常量**：
///   6 条清单在 `market.rs` 里写死 ⇒ 它答的是「这个能力**设计上**能不能干活」，
///   不是「**这个进程**里能不能跑」，且**没有任何运行期读者**拿它做派发判断。
/// - [`registered_count`] `> 0` 只答「**有没有**接上实现」，答不了
///   「**这个 id** 可不可跑」—— 派发表是**按 id** 的进程级全局表，
///   不同 id 落在不同装配层（trade / genoffice / 未来第三批），
///   完全可能「接了 3 个里的 1 个」而计数依然非 0。
///
/// ⇒ 上架面（清单、`capability_invoke` 回执、诊断/列表命令）需要一道
/// **id 级**探针：「它是否真的 runnable **in THIS process**」只能问表本身。
/// 这是「**写着健康、实际不能跑**」的反面：光看静态字段会**高估**可执行性。
///
/// # ⛔ 它**不执行**实现
///
/// 只 `contains_key`，⛔ 不取值、不构造 future、不碰 `session` ⇒ 探针
/// **零副作用**、零金丝雀打点（打点的语义是「真被执行过」，见本文件头）。
///
/// 锁投毒时返 `false`（fail-closed，与 [`registered_count`] 同款处置）；
/// 但本表**锁内从不跑用户代码**（`dispatch` 先把 fn 指针拷出来、再在锁外调用）
/// ⇒ 投毒实际不可达。
pub fn is_registered(id: &str) -> bool {
    table().lock().map(|t| t.contains_key(id)).unwrap_or(false)
}

/// 清空派发表（**仅测试用**：进程内注册是全局状态，测试之间需隔离）。
///
/// ⚠️ 必须与 [`test_guard`] 一起用：派发表是**进程级全局**，
/// 而测试**并行**执行 ⇒ 一个测试的 `clear_for_tests()` 会清掉另一个刚注册的
/// 实现（实测 `已注册则真实派发` 因此拿到 `None`）。
#[cfg(test)]
pub fn clear_for_tests() {
    if let Ok(mut t) = table().lock() {
        t.clear();
    }
}

/// 测试间串行化派发表访问的守卫。
#[cfg(test)]
pub fn test_guard() -> std::sync::MutexGuard<'static, ()> {
    static G: OnceLock<Mutex<()>> = OnceLock::new();
    let m = G.get_or_init(|| Mutex::new(()));
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok_impl(
        _id: &str,
        _input: serde_json::Value,
        _session: &str,
    ) -> BoxFuture<'static, Result<serde_json::Value, String>> {
        Box::pin(async { Ok(serde_json::json!({"executed": true})) })
    }

    fn boom_impl(
        _id: &str,
        _input: serde_json::Value,
        _session: &str,
    ) -> BoxFuture<'static, Result<serde_json::Value, String>> {
        Box::pin(async { Err("实现内部失败".to_owned()) })
    }

    /// 测试用executor。**只在 `#[cfg(test)]` 里存在**，不污染运行时依赖。
    fn block_on<T>(fut: BoxFuture<'static, T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("建测试 runtime")
            .block_on(fut)
    }

    #[test]
    fn 未注册必须返回None而非空成功() {
        let _g = test_guard();
        clear_for_tests();
        let got = dispatch("NT-MIND::trade::nonexistent", serde_json::json!({}), "test:dispatch");
        assert!(
            matches!(got, Ok(None)),
            "无实现必须是 None（让调用方 fail-closed），实得 Ok/Err 已判但有实现={}",
            matches!(got, Ok(Some(_)))
        );
    }

    #[test]
    fn 已注册则真实派发() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::x", ok_impl).expect("注册");
        let fut = dispatch("NT-MIND::trade::x", serde_json::json!({"a":1}), "test:dispatch").expect("派发").expect("有实现");
        assert_eq!(block_on(fut), Ok(serde_json::json!({"executed": true})));
        assert_eq!(registered_count(), 1);
    }

    #[test]
    fn 实现失败必须冒泡为Err() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::boom", boom_impl).expect("注册");
        let fut = dispatch("NT-MIND::trade::boom", serde_json::json!({}), "test:dispatch").expect("派发").expect("有实现");
        assert!(matches!(block_on(fut), Err(ref e) if e.contains("实现内部失败")));
    }

    #[test]
    fn 注册覆盖同名() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::dup", ok_impl).expect("注册");
        register_dispatcher("NT-MIND::trade::dup", boom_impl).expect("覆盖注册");
        let fut = dispatch("NT-MIND::trade::dup", serde_json::json!({}), "test:dispatch").expect("派发").expect("有实现");
        assert!(block_on(fut).is_err(), "同名应被后者覆盖");
        clear_for_tests();
    }

    /// ⭐ 探针答的是「**这个 id** 可不可跑」，不是「有没有接上实现」。
    #[test]
    fn 探针按id判定而非按数量() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::probe", ok_impl).expect("注册");
        assert!(registered_count() >= 1, "计数非 0 却答不出 id ⇒ 探针没意义");
        assert!(is_registered("NT-MIND::trade::probe"), "刚注册的 id 必须为真");
        // ⛔ 计数非 0 **不能**推出别的 id 可跑 ⇒ 这正是探针存在的理由。
        assert!(
            !is_registered("some-other-id"),
            "未注册 id 必须为假（fail-closed 方向：不得高估可执行性）"
        );
        clear_for_tests();
    }

    /// 空表 ⇒ 任何 id 都不可跑（探针的基线）。
    #[test]
    fn 空表时探针必为假() {
        let _g = test_guard();
        clear_for_tests();
        assert!(!is_registered("NT-MIND::trade::probe"), "空表不得报任何 id 可跑");
        clear_for_tests();
    }
}

// ─── 与能力脊柱的桥（2026-10-08）──────────────────────────────────────
//
// ## 为什么需要桥
//
// 脊柱（`spine::Spine`）是「运行时能力唯一真源」，而本模块的 `Table` 是
// **已接线**的生产派发面。两者若不互通，就又造出「两套能力宇宙」——
// 正是脊柱要消灭的那个病（2026-10-08 审计的头号发现：磁盘 326 节点树与
// 6 个清单 id 互不相干，只在某个进程全局里偶然相遇）。
//
// ## 方向**刻意不对称**，勿对称化
//
// - **`register_dispatcher` ⇒ 自动登记到脊柱**：`Table` 是既有生产通路，
//   存量实现都走它 ⇒ 登记必须**自动**出现在脊柱里，否则
//   `spine::dispatchable_ids()` 会漏掉它们（那会让真实能力重新变不可见）。
// - **脊柱 ⇒ `Table` 反向**（[`sync_spine_into_dispatch`]）：**显式**调用。
//   因为 `Table` 只存**无捕获 `fn` 指针**，带状态的插件塞进去会**悄悄丢状态**
//   ⇒ 绝不能自动同步，只能由调用方在知情下选择。
//   ⛔ 契约由 trait 方法保证：`CapabilityExecutor::as_fn_ptr()` 默认 `None`，
//   **只有** `SpineExecutor`（无捕获适配器）才返回 `Some`。

use crate::spine::{CapabilityDescriptor, SpineExecutor};

/// 把 `Table` 里的实现登记进脊柱（保持调用方给定的元信息）。
///
/// 由 [`register_dispatcher`] 自动调用；也可用于补登记历史实现。
pub fn sync_one_into_spine(
    id: &str,
    f: DispatchFn,
    category: &str,
    description: &str,
) -> Result<(), crate::spine::SpineError> {
    let desc = CapabilityDescriptor::new(id, description).with_category(category);
    crate::spine::with_spine(|sp| sp.register(std::sync::Arc::new(SpineExecutor::new(desc, f))))
        .map_err(|e| e)?
}

/// **registry 元数据 → 脊柱描述符**（S1.2）。
///
/// # 为什么落在这里而不是 `spine.rs`
///
/// 读 `Spine::register` 的实现会发现：descriptor **藏在 executor 内部**
/// （`Entry{exec, inflight}`，`exec.descriptor()`），
/// 且 `Spine` **没有**「只更新 descriptor」的入口 ⇒ 要换掉契约字段
/// 只能连 executor 一起 [`Spine::replace`]。
/// 而 fn 指针只存在于本模块的 `Table` ⇒ 放 `spine.rs` 会造成
/// `spine → dispatch` 的反向依赖（`dispatch` 已依赖 `spine`）。
/// ⇒ 落点必须是同时持有 `table()` 与 `with_spine()` 的本模块。
///
/// # fail-closed
///
/// 缺 `license` / `version` ⇒ **拒绝登记**并给出原因，与
/// `market::is_listable` 同款纪律。理由：脊柱的 `dispatchable_ids()`
/// 以这两个字段为门 ⇒ 放它进来会让「能上架」与「能派发」再次分叉。
///
/// 返回 `(登记条数, 被拒清单)`；被拒项**带原因**，不静默吞。
pub fn sync_node_into_spine(
    reg: &crate::registry::CapabilityTreeRegistry,
) -> (usize, Vec<String>) {
    let mut ok = 0usize;
    let mut rejected: Vec<String> = Vec::new();

    let entries: Vec<(String, String, String)> = reg
        .nodes
        .values()
        .filter_map(|n| {
            // Table 里没有 fn 指针 ⇒ 无从构造 executor ⇒ 不归本函数管
            // （那是 `register_dispatcher` 的职责，见「方向刻意不对称」）。
            // 只**探测存在性**；fn 的值在登记时重新取，避免持锁跨越 with_spine。
            {
                let t = table().lock().ok()?;
                t.get(&n.id)?;
            }
            let meta = |k: &str| {
                n.metadata
                    .get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned()
            };
            Some((
                n.id.clone(),
                meta(crate::market::keys::LICENSE),
                meta(crate::market::keys::VERSION),
            ))
        })
        .collect();

    for (id, license, version) in entries {
        if license.trim().is_empty() {
            rejected.push(format!("{id}: 缺 license"));
            continue;
        }
        if version.trim().is_empty() {
            rejected.push(format!("{id}: 缺 version"));
            continue;
        }
        let desc = descriptor_from(reg, &id, &license, &version);
        let Some(f) = table().lock().ok().and_then(|t| t.get(&id).copied()) else {
            rejected.push(format!("{id}: Table 中已无 fn 指针"));
            continue;
        };
        let exec: std::sync::Arc<dyn crate::spine::CapabilityExecutor> =
            std::sync::Arc::new(SpineExecutor::new(desc, f));
        // ⚠️ `with_spine` 返回 `Result<R>`，而闭包本身也返回 `Result` ⇒
        //    须解两层（此处写成 `and_then` 避免 `?` 提前返回丢计数）。
        let r = crate::spine::with_spine(|sp| {
            if sp.contains(&id) {
                sp.replace(exec).map(|_| ())
            } else {
                sp.register(exec)
            }
        })
        .and_then(|inner| inner);
        match r {
            Ok(()) => ok += 1,
            Err(e) => rejected.push(format!("{id}: {e}")),
        }
    }
    (ok, rejected)
}

/// 由 registry 节点 + 清单合成脊柱描述符。
///
/// 字段来源（**全部有出处，缺则不编造**）：
/// - `description` ← manifest（`manifest_entry`），回退 node.metadata
/// - `category`     ← manifest
/// - `tags`         ← node.provides（能力标签）
/// - `input_schema` ← manifest（`DeclaredOnly` 能力恒 `None`，见 market 的锁）
fn descriptor_from(
    reg: &crate::registry::CapabilityTreeRegistry,
    id: &str,
    license: &str,
    version: &str,
) -> crate::spine::CapabilityDescriptor {
    let m = crate::market::manifest_entry(id);
    let meta_str = |k: &str| {
        reg.nodes
            .get(id)
            .and_then(|n| n.metadata.get(k))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned()
    };
    let description = m
        .map(|e| e.description)
        .filter(|d| !d.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| meta_str(crate::market::keys::DESCRIPTION));

    let mut desc = crate::spine::CapabilityDescriptor::new(id, description)
        .with_license(license)
        .with_version(version);
    if let Some(m) = m {
        desc = desc.with_category(m.category);
        if !m.tags.is_empty() {
            desc = desc.with_tags(&m.tags);
        }
        if let Some(s) = m.input_schema() {
            desc = desc.with_input_schema(s);
        }
    }
    desc
}

/// 把脊柱里**元信息齐备且能降级为无捕获 fn**的执行器同步进派发表。
///
/// ⚠️ 会**覆盖**同名 `Table` 项（`insert` 语义）⇒ 调用前确认这是想要的。
/// ⚠️ 缺 `license`/`version` 的执行器**不上**派发表（fail-closed，
///    否则脊柱口径说「可派发」而派发表没有，两边又分叉）。
///
/// 返回 `(同步条数, 被跳过 id)`。带状态的执行器一定落在「跳过」里。
pub fn sync_spine_into_dispatch() -> (usize, Vec<String>) {
    let Ok(sp) = crate::spine::global_spine().lock() else {
        return (0, vec!["<锁投毒>".to_owned()]);
    };
    let mut n = 0usize;
    let mut skipped = Vec::new();
    for d in sp.descriptors() {
        if d.license.trim().is_empty() || d.version.trim().is_empty() {
            skipped.push(d.id.clone());
            continue;
        }
        let Some(exec) = sp.get(&d.id) else { continue };
        // ⛔ 带状态执行器（as_fn_ptr == None）**跳过并报出**，绝不静默降级
        let Some(f) = exec.as_fn_ptr() else {
            skipped.push(d.id.clone());
            continue;
        };
        if table()
            .lock()
            .map(|mut t| t.insert(d.id.clone(), f).is_none())
            .unwrap_or(false)
        {
            n += 1;
        }
    }
    (n, skipped)
}

#[cfg(test)]
mod sync_node_tests {
    use super::*;
    use crate::node::{CapabilityKind, CapabilityNode, Domain};
    use crate::registry::CapabilityTreeRegistry;

    /// 测试隔离：派发表与脊柱都是进程级全局状态。
    fn guard() -> std::sync::MutexGuard<'static, ()> {
        super::test_guard()
    }

    fn node(id: &str, license: Option<&str>, version: Option<&str>) -> CapabilityNode {
        let mut n = CapabilityNode::new_primitive(id.to_owned(), Domain::Mind, vec!["t".to_owned()]);
        n.kind = CapabilityKind::Skill;
        if let Some(l) = license {
            n.metadata.insert(
                crate::market::keys::LICENSE.to_owned(),
                serde_json::Value::String(l.to_owned()),
            );
        }
        if let Some(v) = version {
            n.metadata.insert(
                crate::market::keys::VERSION.to_owned(),
                serde_json::Value::String(v.to_owned()),
            );
        }
        n
    }

    fn reg_of(nodes: Vec<CapabilityNode>) -> CapabilityTreeRegistry {
        let mut r = CapabilityTreeRegistry::default();
        for n in nodes {
            r.register(n).expect("register");
        }
        r
    }

    /// **正向**：license+version 齐备 ⇒ 登记进脊柱，且**契约字段真的带过去了**。
    ///
    /// ⛔ 这条是 S1.2 的全部意义：修复前 `sync_one_into_spine` 传的
    ///    description 是硬编码常量、license/version 恒空 ⇒ 脊柱里没有契约。
    #[test]
    fn 契约齐备者被登记且字段进脊柱() {
        let _g = guard();
        super::clear_for_tests();
        let id = "NT-TEST::sync::full";
        register_dispatcher(id, |_i, _in, _s| Box::pin(async { Ok(serde_json::json!({"ok":true})) }))
            .expect("注册派发器");
        let reg = reg_of(vec![node(id, Some("MIT"), Some("1.0.0"))]);

        let (ok, rejected) = sync_node_into_spine(&reg);
        assert_eq!(rejected, Vec::<String>::new(), "不该有被拒项：{rejected:?}");
        assert_eq!(ok, 1, "应登记 1 条");

        let sp = crate::spine::global_spine();
        let d = sp.lock().expect("锁").descriptor(id).expect("脊柱里应有该 id");
        assert_eq!(d.license, "MIT", "⭐ license 必须真的进脊柱");
        assert_eq!(d.version, "1.0.0", "⭐ version 必须真的进脊柱");
        // 清单里登记的 tags 也应带过来（genoffice 那条有 tags）
        assert!(!d.tags.is_empty() || !crate::market::manifest_entry(id).is_some(),
            "有清单条目时 tags 不应为空（score_descriptor 权重 3.0 那一档）");
    }

    /// **负向（fail-closed）**：缺 license ⇒ **拒绝登记并带原因**。
    ///
    /// 这条锁的是 ADR §2.3 的风险：若放它进脊柱，
    /// `dispatchable_ids()` 会因 license 空而把它跳过 ⇒ 能力静默消失。
    #[test]
    fn 缺license者被拒且带原因() {
        let _g = guard();
        super::clear_for_tests();
        let id = "NT-TEST::sync::nolicense";
        register_dispatcher(id, |_i, _in, _s| Box::pin(async { Ok(serde_json::Value::Null) }))
            .expect("注册派发器");
        let reg = reg_of(vec![node(id, None, Some("1.0.0"))]);

        let (ok, rejected) = sync_node_into_spine(&reg);
        assert_eq!(ok, 0, "缺 license 不得登记");
        assert!(
            rejected.iter().any(|r| r.contains(id) && r.contains("license")),
            "⭐⭐ 被拒必须带原因，不静默：{rejected:?}"
        );
    }

    #[test]
    fn 缺version者被拒() {
        let _g = guard();
        super::clear_for_tests();
        let id = "NT-TEST::sync::noversion";
        register_dispatcher(id, |_i, _in, _s| Box::pin(async { Ok(serde_json::Value::Null) }))
            .expect("注册派发器");
        let reg = reg_of(vec![node(id, Some("MIT"), None)]);
        let (ok, rejected) = sync_node_into_spine(&reg);
        assert_eq!(ok, 0);
        assert!(rejected.iter().any(|r| r.contains("version")), "{rejected:?}");
    }

    /// **无派发器者不归本函数管**：Table 里没有 fn ⇒ 无从构造 executor。
    #[test]
    fn 无派发器者不进脊柱() {
        let _g = guard();
        super::clear_for_tests();
        let reg = reg_of(vec![node("NT-TEST::sync::nodispatch", Some("MIT"), Some("1.0"))]);
        let (ok, _rejected) = sync_node_into_spine(&reg);
        assert_eq!(ok, 0, "没有 fn 指针就不该登记（那是 register_dispatcher 的职责）");
    }

    /// **S1.3 正向**：登记即进脊柱，且带的是**清单里的真元数据**。
    ///
    /// ⛔ 这条是 S1.3 的全部意义：修复前脊柱里每个能力的 description 都是
    ///    同一句 `"经 dispatch::register_dispatcher 登记的执行器"`、`category` 为空
    ///    ⇒ `score_descriptor` 的描述权重(1.0)喂的是常量噪音、分组权重(2.0)整档失效。
    #[test]
    fn 登记时带的是清单真元数据而非硬编码常量() {
        let _g = guard();
        super::clear_for_tests();
        // 用清单里真实存在的 id（genoffice），才能验证「取自清单」而非自造
        let id = crate::market::manifest_ids()
            .into_iter()
            .find(|i| crate::market::manifest_entry(i).is_some_and(|m| !m.tags.is_empty()))
            .expect("清单里应有带 tags 的条目");
        register_dispatcher(id, |_i, _in, _s| Box::pin(async { Ok(serde_json::Value::Null) }))
            .expect("注册派发器");

        let sp = crate::spine::global_spine();
        let d = sp.lock().expect("锁").descriptor(id).expect("脊柱里应有");
        let m = crate::market::manifest_entry(id).expect("清单条目");

        assert_eq!(d.description, m.description, "⭐ description 必须取自清单");
        assert_ne!(
            d.description, "经 dispatch::register_dispatcher 登记的执行器",
            "⭐⭐ 硬编码常量描述必须消失"
        );
        assert_eq!(d.category, m.category, "⭐⭐ category 不得为空（分组权重 2.0 整档）");
        assert_eq!(&d.tags[..], &m.tags[..], "⭐⭐ tags 必须来自清单");
        if m.input_schema().is_some() {
            assert!(d.input_schema.is_some(), "⭐⭐ input_schema 必须带过来");
        }
    }

    /// **幂等**：重复同步不报错（replace 语义，非 register 的 AlreadyExists）。
    #[test]
    fn 重复同步幂等() {
        let _g = guard();
        super::clear_for_tests();
        let id = "NT-TEST::sync::idem";
        register_dispatcher(id, |_i, _in, _s| Box::pin(async { Ok(serde_json::Value::Null) }))
            .expect("注册派发器");
        let reg = reg_of(vec![node(id, Some("MIT"), Some("1.0.0"))]);
        assert_eq!(sync_node_into_spine(&reg).0, 1);
        assert_eq!(sync_node_into_spine(&reg).0, 1, "⭐ 第二次必须仍成功（走 replace）");
    }
}

#[cfg(test)]
mod spine_bridge_tests {
    use super::*;
    use crate::spine::{CapabilityExecutor, CapabilityHealth};

    /// 派发表登记 ⇒ 脊柱**自动**可见（否则真实能力会在脊柱口径里消失）。
    #[test]
    fn 派发表登记自动进入脊柱() {
        let id = "test::bridge::fn";
        register_dispatcher(id, |_id: &str, i: serde_json::Value, _s: &str| {
            Box::pin(async move { Ok(i) })
        })
        .expect("登记应成功");
        assert!(
            crate::spine::with_spine(|sp| sp.contains(id)).expect("锁"),
            "派发表里有的执行器，脊柱里必须也有"
        );
        crate::spine::with_spine(|sp| {
            sp.unregister(id, 0).ok();
        });
    }

    /// 反向同步必须**跳过**带状态的执行器（无捕获 fn 指针带不了状态）。
    #[test]
    fn 反向同步跳过带状态执行器() {
        struct Stateful;
        impl CapabilityExecutor for Stateful {
            fn descriptor(&self) -> CapabilityDescriptor {
                CapabilityDescriptor::new("test::bridge::stateful", "带状态")
                    .with_version("1.0.0")
                    .with_license("LicenseRef-Test")
            }
            fn execute(
                &self,
                _i: serde_json::Value,
                _s: &str,
            ) -> BoxFuture<'static, Result<serde_json::Value, String>> {
                Box::pin(async { Ok(serde_json::Value::Null) })
            }
            fn health(&self) -> CapabilityHealth {
                CapabilityHealth::Healthy
            }
            // 不覆写 as_fn_ptr ⇒ 默认 None ⇒ 必须被跳过
        }
        let id = "test::bridge::stateful";
        crate::spine::with_spine(|sp| sp.register(std::sync::Arc::new(Stateful))).expect("登记");
        let (_n, skipped) = sync_spine_into_dispatch();
        assert!(
            skipped.iter().any(|s| s == id),
            "带状态执行器必须被跳过并报出（实得 {skipped:?}）"
        );
        assert!(
            !table().lock().map(|t| t.contains_key(id)).unwrap_or(true),
            "带状态执行器不得被塞进无捕获 fn 指针表"
        );
        crate::spine::with_spine(|sp| {
            sp.unregister(id, 0).ok();
        });
    }

    /// 缺 license/version 的执行器不上派发表（fail-closed，不得两边分叉）。
    #[test]
    fn 缺元信息者不上派发表() {
        let id = "test::bridge::nometa";
        crate::spine::with_spine(|sp| {
            sp.register(std::sync::Arc::new(SpineExecutor::new(
                CapabilityDescriptor::new(id, "缺元信息"),
                |_id: &str, i: serde_json::Value, _s: &str| Box::pin(async move { Ok(i) }),
            )))
        })
        .expect("登记");
        let (_n, skipped) = sync_spine_into_dispatch();
        assert!(skipped.iter().any(|s| s == id), "缺元信息者必须被跳过");
        crate::spine::with_spine(|sp| {
            sp.unregister(id, 0).ok();
        });
    }
}
