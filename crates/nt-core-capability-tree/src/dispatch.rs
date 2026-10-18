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
//! （core 侧 `tree_dispatch` 的派发函数已如此）⇒
//! 端口一旦被调用，金丝雀的 `fired_count` 才会动。
//!
//! **会话键随本端口一起传达**（2026-10-07，修 `OPEN-DEFECTS` P1-5）：
//! 金丝雀窗口已按会话分桶，若实现方拿不到会话键，打点就无处归属
//! ⇒ 端口签名必须携带它。

// ⛔ S4（2026-10-09）：`BTreeMap` 原为影子 `Table` 服务，表已删除 ⇒ import 去掉。
//    `Mutex` / `OnceLock` 仅 `test_guard` 所需，而 `test_guard` 带 `#[cfg(test)]`
//    ⇒ 本 import 必须**同门控**（否则非 test 构建下确为 unused import）。
//    （2026-10-18 勘正：原文写 clippy「误报」—— **不对**。CI 首跑实证：
//     RUSTFLAGS=-D warnings 下非 test 构建此 import 即 unused-imports 报错；
//     本地不带 -D warnings 只是警告，故一直未红。见 ci.yml run 39079150593。）
#[cfg(test)]
use std::sync::{Mutex, OnceLock};

/// 派发函数签名：`输入 id` → `输入负载` → `会话键` → `结构化结果`（async 装箱 future）。
///
/// 详见 `docs/architecture/FOLLOWUP-TASKS-2026-10-06.md`。
/// 装箱 future 的别名 —— **刻意用 `std`，不给本 crate 加 `futures` 依赖**
/// （共享 crate 不该为端口引入运行时依赖）。
pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

/// 派发函数签名（**async**）。
///
/// # ✅ 当前形态（2026-10-06修正签名，S系列落地，2026-10-10删旧注册表）
///
/// - 签名是装箱 future（`BoxFuture`），与 `async fn` 执行入口对齐；
///   端口只产出 future 不 drive（执行器归属调用方，防嵌套运行时死锁）。
/// - 生产注册经 `register_dispatcher` 直写脊柱单存储；
///   `tree_dispatch::ensure_trade_dispatchers` 注册 3 个真实 trade 实现。
/// - core 侧旧 `TradeCapabilityRegistry` apparatus 已删除（零生产消费者）；
///   本文件若残留"同步签名/无单例/仅测试可用"旧描述，一律以本段为准。
///
/// # 第三个参数 = 金丝雀**会话键**（2026-10-07）
///
/// 实现方执行成功后要调 `signal(会话键, 树 id)`；窗口按会话分桶
/// ⇒ 会话键必须从调用方一路传到这里，否则打点无法归属
///（修 `OPEN-DEFECTS` P1-5「金丝雀窗口进程全局，多会话互相 reset」）。
pub type DispatchFn =
    fn(&str, serde_json::Value, &str) -> BoxFuture<'static, Result<serde_json::Value, String>>;


/// 注册一个能力的派发实现（**覆盖同名**，便于测试重装）。
///
/// 生产应由**实现所在 crate**（core）在播种/装配时调用，**不要**由消费方注册
/// —— 否则消费方就能为别人的能力提供实现，端口就失去了隔离意义。
///
/// # ⛔ S4（2026-10-09）：**单存储**。影子 `Table` 已删除。
///
/// 此前是「派发表 + 脊柱」双写，且脊柱写失败被 `let _ =` 吞掉
/// （S2 暴露的静默饿死形态，由 `spine_sync_failure_count()` 兜底观测）。
/// 现在**只有脊柱一个存储** ⇒ 不存在「部分成功」⇒ **失败必须如实返 `Err`**：
/// 先前之所以返 `Ok`（P0 修复时的判断）是因为「派发表已就位，报 Err 是过度宣称」——
/// 那个前提随 Table 一起消失了，故此处**恢复诚实报错**。
///
/// ⚠️ 故 `spine_sync_failure_count()` 的语义随之收紧：它现在是
///    「历史上失败过的登记次数」，而**当次**失败已由 `Err` 表达。
pub fn register_dispatcher(id: &str, f: DispatchFn) -> Result<(), String> {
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
    // ── 单存储写入（S4，2026-10-09）────────────────────────────
    //
    // S2 时这里是「派发表 + 脊柱」双写，且脊柱失败被静默吞掉（P0 补了计数兜底）。
    // S4 删掉影子表 ⇒ 只有脊柱一个存储 ⇒ **失败即整体失败**，如实返 `Err`：
    // 三个调用点（`nt_act_trade::tree_dispatch`、`nt_http_engine`、
    // `nt_capability_registry`）全部 `.expect(...)` 或收集 `failed`，
    // 无一丢弃 Result ⇒ 诚实报错**一定**有人接住。
    let sync_result = crate::spine::with_spine(|sp| {
        let exec: std::sync::Arc<dyn crate::spine::CapabilityExecutor> =
            std::sync::Arc::new(SpineExecutor::new(desc.clone(), f));
        if sp.contains(id) {
            sp.replace(exec).map(|_| ())
        } else {
            sp.register(exec)
        }
    })
    .and_then(|inner| inner);

    if let Err(e) = sync_result {
        // 计数保留为**历史**指标（P0 建立的）；当次失败由下面的 `Err` 表达。
        record_spine_sync_failure(id, &e.to_string());
        return Err(format!("脊柱登记失败: {e}"));
    }
    Ok(())
}

// ── 脊柱登记失败计数 ─────────────────────────────────────────────────

/// 脊柱登记失败累计次数（进程级，**历史**值）。
///
/// ⛔ **S4 后语义已变**：单存储下当次失败已由 `register_dispatcher` 的 `Err`
///    表达，本计数不再是「当次是否静默饿死」的判据（那类形态随 `Table` 删除
///    而整体消失），而是**累计发生过多少次登记失败**的健康指标。
/// 判活：持续增长 ⇒ 脊柱锁反复投毒或 id 非法，值得查。
static SPINE_SYNC_FAILURES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 失败 id 环形缓冲（上限 [`SPINE_SYNC_FAILURE_CAP`]）。
///
/// ⛔ **刻意不引 `log`**：本 crate 明令「共享 crate 的运行时依赖保持为零」
///    （见 `Cargo.toml`），加 `log` 会破这条纪律。
///    且门/健康面读的是**机器可读状态**，不是日志行 —— 失败必须能被
///    读出来并定位到**具体能力**，否则「计数 > 0」仍然答不出「谁饿死了」。
static SPINE_SYNC_FAILURE_IDS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// 失败 id 记录上限（防无界增长；被挤掉的是**最旧**的）。
const SPINE_SYNC_FAILURE_CAP: usize = 32;

fn record_spine_sync_failure(id: &str, _err: &str) {
    SPINE_SYNC_FAILURES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut ids) = SPINE_SYNC_FAILURE_IDS.lock() {
        if ids.len() >= SPINE_SYNC_FAILURE_CAP {
            ids.remove(0);
        }
        ids.push(id.to_owned());
    }
}

/// 脊柱同步失败累计次数（**只增不减**，进程生命周期内）。
///
/// 供健康面、诊断 CLI 与门读取。刻意不做自动清零：
/// 失败是**已发生的事实**，清零会让「曾经饿死过能力」不可追查。
pub fn spine_sync_failure_count() -> u64 {
    SPINE_SYNC_FAILURES.load(std::sync::atomic::Ordering::Relaxed)
}

/// 最近发生脊柱同步失败的能力 id（**新 → 旧**，已去重，上限 [`SPINE_SYNC_FAILURE_CAP`]）。
///
/// ⛔ 锁投毒时返回空 vec —— **「读不到」不等于「没有失败」**，
///    故调用方须结合 [`spine_sync_failure_count`] 判读，不可只看本函数。
pub fn spine_sync_failure_ids() -> Vec<String> {
    SPINE_SYNC_FAILURE_IDS
        .lock()
        .map(|ids| {
            let mut v: Vec<String> = Vec::new();
            for id in ids.iter().rev() {
                if !v.contains(id) {
                    v.push(id.clone());
                }
            }
            v
        })
        .unwrap_or_default()
}




/// 某个 id 在**本进程**是否可派发（**id 级**探针，只读）。
///
/// ⛔ **S4（2026-10-09）：实现改道脊柱。**
/// 原实现 `table().contains_key(id)` 问的是影子表；Table 已删除，
/// 故改为问**生产派发面本身** —— `spine::dispatch` 是否能给出实现。
/// 这比原语义**更准**：原表只答「登记过」，答不出「登记过但脊柱缺项」
/// （那正是 S2 暴露的静默饿死形态）。
///
/// # ⛔ 它**不执行**实现
///
/// 只解析执行器并丢弃 future，不 drive ⇒ 探针零副作用、零金丝雀打点
/// （打点语义是「真被执行过」，见本文件头）。
///
/// 锁投毒时返 `false`（fail-closed）。
pub fn is_registered(id: &str) -> bool {
    match crate::spine::with_spine(|sp| sp.get(id).is_some()) {
        Ok(v) => v,
        Err(_) => false,
    }
}

/// 清空**脊柱**（**仅测试用**：进程内注册是全局状态，测试之间需隔离）。
///
/// ⛔ **S4（2026-10-09）**：原先清的是影子 `Table`；Table 已删除 ⇒ 改清脊柱。
///
/// ⚠️ 必须与 [`test_guard`] 一起用：脊柱是**进程级全局**，
/// 而测试**并行**执行 ⇒ 一个测试的 `clear_for_tests()` 会清掉另一个刚注册的
/// 实现（这正是原注释记录的那次实测故障）。
#[cfg(test)]
pub fn clear_for_tests() {
    let ids: Vec<String> = match crate::spine::global_spine().lock() {
        Ok(sp) => sp.descriptors().into_iter().map(|d| d.id).collect(),
        Err(_) => return,
    };
    if let Ok(mut sp) = crate::spine::global_spine().lock() {
        for id in ids {
            let _ = sp.unregister(&id, 0);
        }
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
    #[allow(non_snake_case)] // 中文测试名（拉丁大写词触发 lint；可读性优先）
    fn 未注册必须返回None而非空成功() {
        let _g = test_guard();
        clear_for_tests();
        let got = crate::spine::dispatch("NT-MIND::trade::nonexistent", serde_json::json!({}), "test:dispatch");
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
        let fut = crate::spine::dispatch("NT-MIND::trade::x", serde_json::json!({"a":1}), "test:dispatch").expect("派发").expect("有实现");
        assert_eq!(block_on(fut), Ok(serde_json::json!({"executed": true})));
        assert_eq!(crate::spine::global_spine().lock().expect("锁").len(), 1);
    }

    #[test]
    #[allow(non_snake_case)] // 中文测试名（拉丁大写词触发 lint；可读性优先）
    fn 实现失败必须冒泡为Err() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::boom", boom_impl).expect("注册");
        let fut = crate::spine::dispatch("NT-MIND::trade::boom", serde_json::json!({}), "test:dispatch").expect("派发").expect("有实现");
        assert!(matches!(block_on(fut), Err(ref e) if e.contains("实现内部失败")));
    }

    #[test]
    fn 注册覆盖同名() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::dup", ok_impl).expect("注册");
        register_dispatcher("NT-MIND::trade::dup", boom_impl).expect("覆盖注册");
        let fut = crate::spine::dispatch("NT-MIND::trade::dup", serde_json::json!({}), "test:dispatch").expect("派发").expect("有实现");
        assert!(block_on(fut).is_err(), "同名应被后者覆盖");
        clear_for_tests();
    }

    /// ⭐ 探针答的是「**这个 id** 可不可跑」，不是「有没有接上实现」。
    #[test]
    fn 探针按id判定而非按数量() {
        let _g = test_guard();
        clear_for_tests();
        register_dispatcher("NT-MIND::trade::probe", ok_impl).expect("注册");
        assert!(crate::spine::global_spine().lock().expect("锁").len() >= 1, "脊柱非 0 却答不出 id ⇒ 探针没意义");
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
            let meta = |k: &str| {
                n.metadata
                    .get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned()
            };
            // ⛔ S4（2026-10-09）：原先此处用 `table().get(&n.id)?` 探测存在性，
            //    而 Table 已删除 ⇒ 改为**只探测脊柱里有没有**。
            //    这是 S4 的关键改法：登记表一旦删除，「fn 指针从哪来」就必须
            //    改由脊柱自己回答（`SpineExecutor::as_fn_ptr`），
            //    否则 S1.4 的 license/version 富化会**整体失去数据源**。
            crate::spine::global_spine()
                .lock()
                .ok()?
                .get(&n.id)?;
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
        // ⛔ S4：fn 指针改从**脊柱现有执行器**取（`as_fn_ptr`），
        //    不再经过影子表。带状态的执行器 `as_fn_ptr() == None`
        //    ⇒ 与原 `sync_spine_into_dispatch` 同一处置：**跳过并报出，绝不静默降级**。
        let Some(f) = crate::spine::global_spine()
            .lock()
            .ok()
            .and_then(|sp| sp.get(&id))
            .and_then(|exec| exec.as_fn_ptr())
        else {
            rejected.push(format!("{id}: 脊柱中已无 fn 指针（带状态执行器不参与本同步）"));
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

/// ⛔ **`sync_spine_into_dispatch` 已随 `Table` 一并删除（S4，2026-10-09）。**
///
/// 它是「脊柱 ⇒ 派发表」的**反向灌入**，存在的唯一理由是维护双存储。
/// 单存储下它**没有作用对象**，且它内置的
/// 「`as_fn_ptr() == None` ⇒ 跳过并报出」这道门已由
/// [`sync_node_into_spine`] 以同一处置接管。
pub const SYNC_SPINE_INTO_DISPATCH_REMOVED: &str =
    "S4 已删：脊柱→派发表的反向同步在单存储下无作用对象";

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
        })
        .expect("锁");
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
        crate::spine::with_spine(|sp| sp.register(std::sync::Arc::new(Stateful))).expect("锁").expect("登记应成功");

        // ⛔ **S4（2026-10-09）**：原断言是「带状态执行器**不得**被塞进
        //    无捕获 fn 指针表」（因为 `sync_spine_into_dispatch` 会**丢状态**）。
        //    该函数已随 Table 删除 ⇒ 那道门连同它的存在理由一起消失。
        //
        // ⇒ 现在的**更强**性质：带状态执行器**原生可派发** ——
        //    `spine::dispatch` 直接 drive `Arc<dyn CapabilityExecutor>`，
        //    不经过任何 fn 指针降级 ⇒ 状态**不会丢**。
        //    这正是单存储相比双存储的净收益，不是「新丢了保护」。
        let got = crate::spine::dispatch(id, serde_json::json!({}), "sess").expect("脊柱派发");
        assert!(
            got.is_some(),
            "带状态执行器必须能由脊柱原生派发（不经 fn 指针降级，状态不丢）"
        );
        assert!(
            crate::spine::with_spine(|sp| sp.get(id).and_then(|e| e.as_fn_ptr()))
                .expect("锁")
                .is_none(),
            "本用例的执行器确实无 fn 指针（确认上面走的是原生路径而非降级）"
        );
        crate::spine::with_spine(|sp| {
            sp.unregister(id, 0).ok();
        })
        .expect("锁");
    }
}

// ── 脊柱同步失败可观测性 ─────────────────────────────────────────────

#[cfg(test)]
mod spine_sync_failure_tests {
    use super::{
        record_spine_sync_failure, spine_sync_failure_count, spine_sync_failure_ids,
        test_guard,
    };

    /// ⛔ **本模块的覆盖边界，先读再信**（对齐本仓「绿 ≠ 有效」纪律）：
    ///
    /// 真实失败路径只有 `SpineError::Poisoned`（`sp.register`/`sp.replace`
    /// 在 `contains()` 已判定后不会返回 `AlreadyExists`/`NotFound`）。
    /// 而制造投毒需要**污染进程级 `global_spine()`** —— `spine.rs` 12 个
    /// `#[test]` 里只有 4 处取 `test_guard()` 串行 ⇒ 投毒会**并发地**
    /// 打挂另外 8 个测试。
    ///
    /// ⇒ 本模块**不**尝试触发投毒，而是分别锁死两件可确定性验证的事：
    ///   ① 记录机制本身（计数 + 去重 + 上限）；
    ///   ② 成功路径**不**污染计数（否则这条计数毫无意义）。
    /// ⛔ 端到端「投毒 ⇒ register_dispatcher 仍返 Ok 且计数 +1」**未被测试覆盖**，
    ///    这是**已知缺口**，不是已验证。此处不得据此宣称「已验证不会饿死」。

    /// 记录失败 ⇒ 计数增加且能定位到具体能力 id。
    ///
    /// 断言的是「**能读出来并定位到谁**」，不只是「有计数」——
    /// 后者无法回答「哪个能力饿死了」。
    #[test]
    fn 失败被计数且可定位到能力id() {
        // ⛔ 本模块状态是**进程级全局** ⇒ 必须串行，否则并行测试互相污染
        //    「失败计数」的读数（本仓已多次踩过共享全局 + 并行测试的坑）。
        let _g = test_guard();
        let before = spine_sync_failure_count();
        let before_ids = spine_sync_failure_ids();

        record_spine_sync_failure("test::sync::starved", "脊柱锁投毒");

        assert_eq!(
            spine_sync_failure_count(),
            before + 1,
            "失败必须计数，否则「静默饿死」无从发现"
        );
        let ids = spine_sync_failure_ids();
        assert!(
            ids.contains(&"test::sync::starved".to_owned()),
            "必须能定位到饿死的能力 id，实际: {ids:?}"
        );
        assert!(ids.len() >= before_ids.len(), "id 列表只增不减");
    }

    /// 同一 id 多次失败：计数**照增**（次数有意义），但 id 列表**去重**。
    #[test]
    fn 重复失败计数累加但id去重() {
        // ⛔ 本模块状态是**进程级全局** ⇒ 必须串行，否则并行测试互相污染
        //    「失败计数」的读数（本仓已多次踩过共享全局 + 并行测试的坑）。
        let _g = test_guard();
        let before = spine_sync_failure_count();
        record_spine_sync_failure("test::sync::dup", "e1");
        record_spine_sync_failure("test::sync::dup", "e2");
        assert_eq!(spine_sync_failure_count(), before + 2, "次数必须累加，不能被去重吞掉");

        let ids = spine_sync_failure_ids();
        assert_eq!(
            ids.iter().filter(|x| *x == "test::sync::dup").count(),
            1,
            "id 列表必须去重"
        );
    }

    /// 缓冲区有上限 ⇒ 无界增长不可能（否则计数器本身变成内存泄漏）。
    #[test]
    fn 失败id缓冲有上限() {
        // ⛔ 本模块状态是**进程级全局** ⇒ 必须串行，否则并行测试互相污染
        //    「失败计数」的读数（本仓已多次踩过共享全局 + 并行测试的坑）。
        let _g = test_guard();
        for i in 0..(super::SPINE_SYNC_FAILURE_CAP + 10) {
            record_spine_sync_failure(&format!("test::cap::{i}"), "e");
        }
        assert!(
            spine_sync_failure_ids().len() <= super::SPINE_SYNC_FAILURE_CAP,
            "id 列表必须受 SPINE_SYNC_FAILURE_CAP 约束"
        );
        // 推入 cap::0 .. cap::{CAP+9} ⇒ 最旧的 cap::0 **应当**被挤出，
        // 最新的 cap::{CAP+9} 必须保留。（⛔ 早先误断言 cap::0 必须在 ——
        // 它是最旧的一条，被挤出才是正确行为。断言写错 ≠ 实现错。）
        let oldest = "test::cap::0".to_owned();
        let newest = format!("test::cap::{}", super::SPINE_SYNC_FAILURE_CAP + 9);
        assert!(
            spine_sync_failure_ids().contains(&newest),
            "最新的失败必须保留"
        );
        assert!(
            !spine_sync_failure_ids().contains(&oldest),
            "最旧的失败应被挤出上限（环形缓冲语义）"
        );
    }

    /// 成功登记**不得**污染失败计数 —— 否则这条计数是纯噪音，门读了反而被误导。
    #[test]
    fn 成功登记不污染失败计数() {
        // ⛔ 本模块状态是**进程级全局** ⇒ 必须串行，否则并行测试互相污染
        //    「失败计数」的读数（本仓已多次踩过共享全局 + 并行测试的坑）。
        let _g = test_guard();
        let id = "test::sync::clean";
        let before = spine_sync_failure_count();
        super::register_dispatcher(id, |_id: &str, i: serde_json::Value, _s: &str| {
            Box::pin(async move { Ok(i) })
        })
        .expect("登记应成功");
        assert_eq!(
            spine_sync_failure_count(),
            before,
            "⭐ 成功路径必须零污染 —— 否则失败计数无法作为门信号"
        );
        assert!(
            !spine_sync_failure_ids().contains(&id.to_owned()),
            "成功登记的能力不得出现在失败列表里"
        );
    }
}
