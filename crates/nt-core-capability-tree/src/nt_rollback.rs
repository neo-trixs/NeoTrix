//! **版本化回滚栈** —— 热替换的「另一半」：保留上一版执行器，可原子换回。
//!
//! # 为什么需要它（ADR P0 硬验收）
//!
//! ADR「替换脚本：`/reload` 后新行为生效，**旧版本可回滚**」这条硬验收
//! 此前只落了前半句：`/reload` 能换上新执行器，但**换下来的那一版被丢掉**
//! ⇒ 一旦新版本行为变坏，现场**没有任何办法退回去**（只能改回清单再
//! `/reload`，而那要求「新清单是好的」——恰恰是坏掉时最不成立的前提）。
//!
//! # 契约
//!
//! - **存** [`push_version`]：热替换把旧执行器压栈（栈顶 = 最近一版）。
//! - **取** [`rollback`]：把栈顶那版**换回脊柱**（`Spine::replace` 事务化）。
//!   被换下的当前版本**压回栈顶** ⇒ 回滚是**可逆的**（再回滚一次即前滚）。
//! - **有界**：每个 id 最多留 [`MAX_VERSIONS_PER_ID`] 版，超出丢最旧的
//!   （防止长跑进程无限吃内存）。
//! - **不吞错**：锁中毒 / 换回失败一律 `Err`，调用方 fail-closed。
//!
//! # 与脊柱的关系
//!
//! 回滚栈**只存执行器**，不存描述 —— 描述由执行器自述（`descriptor()`），
//! 与脊柱的真相源口径一致（见 `spine` 模块头）。
//!
//! # 自动回滚（ADR §6.3「回归指标越线自动 `replace(old)`」）
//!
//! 本模块原先只提供**手动**回滚（`/v1/capabilities/rollback`）⇒ ADR §9
//! 「回滚是一等公民」只落了**一半**：换上去以后若新版本**自报不健康**，
//! 没有任何东西会把它换回去 ⇒ 一个坏版本会一直服役到人手工干预。
//!
//! ⇒ 新增 [`auto_rollback_unhealthy`]：**换上去之后体检 ⇒ 不健康就换回上一版**。
//! 判据口径与四条边界见该函数的文档。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::nt_hub::CapabilityHub;
use crate::spine::{CapabilityDescriptor, CapabilityExecutor, CapabilityHealth};

/// 每个 id 保留的历史版本上限（超出丢最旧的一版）。
///
/// 取 8 = 足够覆盖「改了 8 次才发现坏」；再深对内存不划算。
pub const MAX_VERSIONS_PER_ID: usize = 8;

/// 全局回滚栈：`id → 版本栈（栈顶最新）`。
fn store() -> &'static Mutex<HashMap<String, Vec<Arc<dyn CapabilityExecutor>>>> {
    static STORE: OnceLock<Mutex<HashMap<String, Vec<Arc<dyn CapabilityExecutor>>>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 压入一版（热替换时把**旧**执行器存进来）。
pub fn push_version(id: &str, exec: Arc<dyn CapabilityExecutor>) -> Result<(), String> {
    let mut guard = store().lock().map_err(|e| format!("回滚栈锁中毒: {e}"))?;
    let versions = guard.entry(id.to_owned()).or_default();
    versions.push(exec);
    while versions.len() > MAX_VERSIONS_PER_ID {
        versions.remove(0);
    }
    Ok(())
}

/// 某 id 存了几版（0 = 无可回滚版本）。
pub fn version_count(id: &str) -> usize {
    store()
        .lock()
        .map(|g| g.get(id).map(|v| v.len()).unwrap_or(0))
        .unwrap_or(0)
}

/// 全部可回滚的 id（字典序）。
pub fn rollbackable_ids() -> Vec<String> {
    let Ok(guard) = store().lock() else {
        return Vec::new();
    };
    let mut ids: Vec<String> = guard
        .iter()
        .filter(|(_, versions)| !versions.is_empty())
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids
}

/// 把某 id 的**上一版**换回脊柱。
///
/// 返回 `Ok(true)` = 已换回；`Ok(false)` = 该 id 没有可回滚的版本
/// （**不是错误**：调用方如实上报「无版本可退」即可）。
/// 被换下的当前版本会压回栈顶 ⇒ 回滚可逆（再调一次即前滚）。
pub fn rollback(id: &str) -> Result<bool, String> {
    // ⛔ **已不在脊柱里的 id 不得复活**（非作者读 2026-10-20 实证的缺陷）。
    //
    // `Spine::replace` 是**无条件 insert** ⇒ 若对「已被摘除的能力」回滚，
    // 等于把它**重新登记**进脊柱 ⇒ 一个**已经删掉**的插件能力会复活，
    // 且因 `/invoke` 的准入是「脊柱已登记即允许」⇒ **复活即可被调用**。
    //
    // ⇒ 回滚前先问脊柱：这个 id 现在还在吗？不在 ⇒ 清掉它的历史版本，
    // 如实返回 `Ok(false)`（「无有效版本可退」），**不复活**。
    match CapabilityHub::contains(id) {
        Ok(true) => {}
        Ok(false) => {
            forget(id);
            return Ok(false);
        }
        Err(e) => return Err(format!("脊柱不可用: {e}")),
    }
    let previous = {
        let mut guard = store().lock().map_err(|e| format!("回滚栈锁中毒: {e}"))?;
        match guard.get_mut(id) {
            Some(versions) => versions.pop(),
            None => None,
        }
    };
    let Some(previous) = previous else {
        return Ok(false);
    };
    let displaced = CapabilityHub::replace_executor(previous).map_err(|e| format!("换回失败: {e}"))?;
    if let Some(current) = displaced {
        // 当前版本压回栈顶 ⇒ 这次回滚本身也可被回滚（前滚）。
        push_version(id, current)?;
    }
    Ok(true)
}

/// 回滚**全部**可回滚 id（逐个换回）。返回实际回滚的 id 列表。
///
/// 单个 id 回滚失败**不中断**其余（一个坏插件不该让好插件退不回去），
/// 但失败会进 `errors` 里如实上报。
pub fn rollback_all() -> (Vec<String>, Vec<String>) {
    let mut done = Vec::new();
    let mut errors = Vec::new();
    for id in rollbackable_ids() {
        match rollback(&id) {
            Ok(true) => done.push(id),
            Ok(false) => {}
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }
    (done, errors)
}

/// 丢弃某 id 的全部历史版本（能力被彻底移除时调用 ⇒ 别留悬挂引用）。
///
/// ⛔ **生产路径必须调它**：能力被摘除后若不回滚栈清掉，
/// ① `rollbackable_ids()` 会把**已删能力**算进去（上报数失真），
/// ② 回滚栈里的 `Arc<dyn CapabilityExecutor>` 永远吊着（id 表无上界 ⇒ 内存无界）。
/// ③（历史缺陷，已修）`rollback` 走 `Spine::replace` 会**复活**已删能力。
pub fn forget(id: &str) {
    if let Ok(mut guard) = store().lock() {
        guard.remove(id);
    }
}

// ─── 自动回滚（ADR §6.3「回归指标越线自动 `replace(old)`」）────────────────

/// 一次**自动回滚**的记录（如实上报，不吞任何一条）。
///
/// # 为什么自动回滚必须自带证据
///
/// 「回滚是一等公民」若只落在**手动**端点上，就等于「坏版本要等人发现」——
/// 而 ADR §6.3 要求的是「回归指标越线**自动** `replace(old)`」。
/// ⇒ 自动回滚必须**自带证据**：换了谁、凭什么换的、换回来之后怎么样。
/// 缺任何一条，事后都无法判断「那次自动回滚是不是做对了」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoRollback {
    /// 被换回的能力 id。
    pub id: String,
    /// 判定依据（**新**执行器自述的健康原文 + 判据说明）。
    pub reason: String,
    /// 是否真的换回了上一版（`false` = 无上一版可退 / 换回失败 / 能力已消失）。
    pub rolled_back: bool,
    /// 补充说明（如「上一版自报也不健康 ⇒ 按不递归不再回滚」）。
    pub detail: String,
}

/// 换回上一版的内部结果（私有：不进公开面，只是把三种结局分开记）。
enum SwapBack {
    /// 已换回；带换回那版的健康态（只用于**记录**，绝不据此再回滚一次）。
    Restored(CapabilityHealth),
    /// 无上一版可退（该能力本次是首次登记，栈里没有更老的版本）。
    NoPrevious,
    /// 该能力已不在脊柱里 ⇒ **不复活**（与 [`rollback`] 同口径的守卫）。
    NotInSpine,
}

/// **换上去之后体检 ⇒ 不健康就换回上一版**（ADR §6.3「回归指标越线自动 `replace(old)`」）。
///
/// # 判据：执行器**自述**的健康（`CapabilityExecutor::health()`）
///
/// ADR 说的「回归指标」在当前仓里**最接近的可执行判据**就是执行器自报健康：
///
/// - **可执行且新鲜**：插件引擎在**构造时**就探过二进制（缺二进制 ⇒ `Unhealthy`），
///   运行期还**复核**一次（脚本被删/被摘执行位 ⇒ 立即降级）⇒ 信号不靠外部轮询；
/// - **可测**：`health()` 是执行器自述 ⇒ 判据能用合成夹具精确驱动（不依赖外部依赖）；
/// - **不新造指标体系**：另起一套「回归指标」（失败率/延迟）要新增采集面与口径争议，
///   而仓内**已有一份**脊柱级健康真源（`spine::CapabilityHealth`）。
///
/// ⛔ **四条边界**（缺一不可）：
///
/// 1. **只针对「本次换上」的 id**：调用方传入 `applied_ids`。
///    历史遗留的、不健康但**本轮没换**的能力**不在**其中 ⇒ 不会被顺手换掉
///    （那不是本次回归；换它等于拿别人的旧账去换版本）；
/// 2. **换回的是上一版**（不是「不健康就不换」—— 调用它时新版本**已经换上去了**）；
/// 3. **不递归**：换回后**只读一次**上一版的健康态用于**记录**，
///    **绝不**据此再换第二次（两个坏版本互相换 ⇒ 抖动，且没有第三版可退）；
/// 4. **健康 ⇒ 不动**：旧版仍留在栈顶 ⇒ 仍可**手动**回滚（二者不冲突）。
///
/// # 换回之后栈里剩下什么（痕迹）
///
/// - 被换下的**坏版本**不再留在栈里：它已知是坏的 ⇒ 若留在栈顶，一次「回滚全部」
///   就会把它**再装回去**（把自动回滚的成果一笔勾销）；
/// - 换回的那版**也不**压回栈顶：回滚栈的不变量是「栈里的版本都比**当前活着的**
///   版本老」⇒ 把活着的版本再塞回栈顶，会让该 id 的**手动回滚变成幂等无操作**
///   （栈顶永远是活着的版本）⇒ 永远回不到更老的版本。
///
/// ⇒ 换回之后：该 id 的**版本数 -1**（可见的痕迹），栈里只剩**更老**的版本 ⇒
/// 手动回滚仍能继续往更老走；活着的版本由脊柱本身保存（它就是「上一版」）。
///
/// # 失败口径
///
/// 单个 id 的失败**不中断**其余（一个坏插件不该让好插件退不回去），
/// 但失败一定进返回的 [`AutoRollback`] 记录里（`rolled_back = false` + 原因）。
/// 只有**脊柱整体不可用**（锁投毒）才整体 `Err`。
pub fn auto_rollback_unhealthy(applied_ids: &[String]) -> Result<Vec<AutoRollback>, String> {
    let mut records = Vec::new();
    for id in applied_ids {
        // ① 读**当前活着的**执行器（= 本次刚换上来的那个）的自述健康。
        let live = match crate::spine::with_spine(|s| s.get(id)) {
            Ok(v) => v,
            Err(e) => return Err(format!("脊柱不可用: {e}")),
        };
        let Some(exec) = live else {
            // 不在脊柱里 ⇒ 无从体检（`applied` 的 id 必然已换上 ⇒ 理论不到；
            // 真到了也不猜 —— 如实跳过，绝不凭空判它健康）。
            continue;
        };
        let reason = match exec.health() {
            // 健康 ⇒ **不动**（旧版仍留在栈顶 ⇒ 仍可手动回滚）。
            CapabilityHealth::Healthy => continue,
            CapabilityHealth::Unhealthy(r) => format!("新执行器自报不健康: {r}"),
            CapabilityHealth::Disabled => "新执行器自报 Disabled（主动下线）".to_owned(),
        };
        // ② 不健康 ⇒ 换回上一版（**只换一次**，不递归）。
        let record = match swap_back_previous(id) {
            Ok(SwapBack::Restored(restored)) => {
                let mut detail = String::from("已换回上一版");
                match &restored {
                    CapabilityHealth::Healthy => {}
                    CapabilityHealth::Unhealthy(r) => detail.push_str(&format!(
                        "；但换回的上一版自报也不健康（{r}）⇒ 按「不递归」不再回滚"
                    )),
                    CapabilityHealth::Disabled => detail
                        .push_str("；但换回的上一版自报 Disabled ⇒ 按「不递归」不再回滚"),
                }
                AutoRollback {
                    id: id.clone(),
                    reason,
                    rolled_back: true,
                    detail,
                }
            }
            Ok(SwapBack::NoPrevious) => AutoRollback {
                id: id.clone(),
                reason,
                rolled_back: false,
                detail: "无上一版可退（该能力本次是首次登记，栈里没有更老的版本）".to_owned(),
            },
            Ok(SwapBack::NotInSpine) => AutoRollback {
                id: id.clone(),
                reason,
                rolled_back: false,
                detail: "该能力已不在脊柱里 ⇒ 不复活（不强行换回）".to_owned(),
            },
            Err(e) => AutoRollback {
                id: id.clone(),
                reason,
                rolled_back: false,
                detail: format!("换回失败: {e}"),
            },
        };
        records.push(record);
    }
    Ok(records)
}

/// 换回某 id 的**上一版**（栈顶）。
///
/// 返回 `Ok(SwapBack::Restored(h))` = 已换回，`h` 是换回那版的健康态
/// （**只用于记录**：调用方据此说明「不递归」，绝不据此再换一次）。
fn swap_back_previous(id: &str) -> Result<SwapBack, String> {
    // ⛔ **已不在脊柱里的 id 不得复活**（与 [`rollback`] 同口径的守卫）。
    match CapabilityHub::contains(id) {
        Ok(true) => {}
        Ok(false) => {
            forget(id);
            return Ok(SwapBack::NotInSpine);
        }
        Err(e) => return Err(format!("脊柱不可用: {e}")),
    }
    // 取栈顶（= 上一版）。
    let previous = {
        let mut guard = store().lock().map_err(|e| format!("回滚栈锁中毒: {e}"))?;
        guard.get_mut(id).and_then(|versions| versions.pop())
    };
    let Some(previous) = previous else {
        return Ok(SwapBack::NoPrevious);
    };
    // 事务化换回（`Spine::replace` ⇒ 换回期间该能力**始终有执行器**）。
    // 被换下的那版是**已知坏的** ⇒ 不再留在栈里（否则「回滚全部」会把它装回去）。
    let _displaced = CapabilityHub::replace_executor(previous.clone())
        .map_err(|e| format!("换回失败: {e}"))?;
    // ⚠️ **不**把「换回的那版」压回栈顶。
    //
    // 回滚栈的不变量是「栈里的版本都比**当前活着的**版本老」。把刚换回（= 现在
    // 活着的）那版再塞回栈顶 ⇒ 该 id 的**手动回滚变成幂等无操作**（栈顶永远是
    // 活着的版本）⇒ 永远回不到更老的版本（死路）。
    // ⇒ 换回之后：栈里只剩**更老**的版本（数量 -1 ⇒ 痕迹可见），
    //    手动回滚仍能继续往更老走；被换下的坏版本**彻底离开**栈。
    Ok(SwapBack::Restored(previous.health()))
}

/// 栈顶那一版的描述（观测用：自动回滚之后「栈里还剩什么」必须看得见）。
pub fn peek_top(id: &str) -> Option<CapabilityDescriptor> {
    let guard = store().lock().ok()?;
    guard
        .get(id)
        .and_then(|versions| versions.last())
        .map(|exec| exec.descriptor())
}

/// 回滚栈里**有多少个 id**（用于上报；已清理 ⇒ 不含已删能力）。
pub fn tracked_ids() -> usize {
    store()
        .lock()
        .map(|g| g.len())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::test_guard;
    use crate::nt_hub::PluginCapabilityEntry;
    use crate::spine::CapabilityDescriptor;
    use serde_json::Value;

    fn guard() -> std::sync::MutexGuard<'static, ()> {
        test_guard()
    }

    /// 回显执行器：把入参原样返回（`execute` 是 async ⇒ 用现成的 future）。
    struct EchoExec {
        desc: CapabilityDescriptor,
    }

    impl CapabilityExecutor for EchoExec {
        fn descriptor(&self) -> CapabilityDescriptor {
            self.desc.clone()
        }
        fn execute(
            &self,
            input: Value,
            _session: &str,
        ) -> crate::dispatch::BoxFuture<'static, Result<Value, String>> {
            Box::pin(async move { Ok(input) })
        }
    }

    fn entry(id: &str, marker: &str) -> PluginCapabilityEntry {
        let desc = CapabilityDescriptor::new(id.to_owned(), marker.to_owned());
        PluginCapabilityEntry::new(desc.clone(), Arc::new(EchoExec { desc }))
    }

    /// **可自述健康**的执行器 —— 判据是「自述健康」⇒ 测试必须能自述不健康。
    struct HealthExec {
        desc: CapabilityDescriptor,
        health: CapabilityHealth,
    }

    impl CapabilityExecutor for HealthExec {
        fn descriptor(&self) -> CapabilityDescriptor {
            self.desc.clone()
        }
        fn execute(
            &self,
            input: Value,
            _session: &str,
        ) -> crate::dispatch::BoxFuture<'static, Result<Value, String>> {
            Box::pin(async move { Ok(input) })
        }
        fn health(&self) -> CapabilityHealth {
            self.health.clone()
        }
    }

    /// 带健康态的条目（描述即版本标记 ⇒ 「活着的哪一版」可观测）。
    fn health_entry(id: &str, marker: &str, health: CapabilityHealth) -> PluginCapabilityEntry {
        let desc = CapabilityDescriptor::new(id.to_owned(), marker.to_owned());
        PluginCapabilityEntry::new(
            desc.clone(),
            Arc::new(HealthExec { desc, health }),
        )
    }

    /// 当前活着的版本标记（读脊柱描述 —— 真源口径）。
    fn live_marker(id: &str) -> Option<String> {
        crate::spine::global_spine()
            .lock()
            .ok()
            .and_then(|g| g.descriptor(id))
            .map(|d| d.description)
    }

    /// 栈顶那一版的版本标记（回滚栈口径）。
    fn top_marker(id: &str) -> Option<String> {
        peek_top(id).map(|d| d.description)
    }

    #[test]
    fn 压栈后可数版本() {
        let _g = guard();
        let id = "plugin::nt_rb_count";
        forget(id);
        assert_eq!(version_count(id), 0);
        let e = entry(id, "v1");
        push_version(id, e.executor.clone()).expect("压栈");
        assert_eq!(version_count(id), 1);
        push_version(id, e.executor).expect("压栈");
        assert_eq!(version_count(id), 2);
        forget(id);
        assert_eq!(version_count(id), 0);
    }

    #[test]
    fn 版本上限有界() {
        let _g = guard();
        let id = "plugin::nt_rb_bound";
        forget(id);
        let e = entry(id, "v");
        for _ in 0..(MAX_VERSIONS_PER_ID + 3) {
            push_version(id, e.executor.clone()).expect("压栈");
        }
        assert_eq!(
            version_count(id),
            MAX_VERSIONS_PER_ID,
            "超出上限必须丢最旧的（长跑进程不能无限吃内存）"
        );
        forget(id);
    }

    #[test]
    fn 回滚换回上一版且可逆() {
        let _g = guard();
        let id = "plugin::nt_rb_swap";
        forget(id);

        // 登记 v1（描述 marker=v1）
        let _ = CapabilityHub::replace(entry(id, "v1")).expect("登记 v1");
        // 模拟热替换：旧执行器压栈，新执行器换上
        let old = CapabilityHub::replace_executor(entry(id, "v2").executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old).expect("压栈");
        assert_eq!(
            CapabilityHub::contains(id).unwrap_or(false),
            true,
            "换过之后能力仍在脊柱"
        );

        // 回滚 ⇒ 描述应回到 v1（描述由执行器自述 ⇒ 可观测）
        assert!(rollback(id).expect("回滚"), "应回滚成功");
        let desc = crate::spine::global_spine()
            .lock()
            .ok()
            .and_then(|g| g.descriptor(id));
        assert_eq!(
            desc.map(|d| d.description).as_deref(),
            Some("v1"),
            "回滚后应换回 v1 的执行器"
        );

        // 再回滚一次 ⇒ 前滚回 v2（回滚可逆）
        assert!(rollback(id).expect("前滚"), "应能再回滚一次");
        let desc = crate::spine::global_spine()
            .lock()
            .ok()
            .and_then(|g| g.descriptor(id));
        assert_eq!(desc.map(|d| d.description).as_deref(), Some("v2"));

        // 清理
        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    #[test]
    fn 无版本可退时如实返回() {
        let _g = guard();
        let id = "plugin::nt_rb_none";
        forget(id);
        // 无版本 ⇒ Ok(false)（**不是**错误：如实说「无版本可退」）
        assert_eq!(rollback(id).expect("不应报错"), false);
        // 锁中毒/换回失败才是 Err。
    }

    /// ⛔ **已从脊柱摘掉的能力不得被回滚「复活」**（非作者读 2026-10-20 实证的缺陷）。
    ///
    /// 缺陷链：`Spine::replace` 是**无条件 insert** ⇒ 对不存在的 id 回滚
    /// 会把它**重新登记** ⇒ 已删除的插件能力复活，且 `/invoke` 准入是
    /// 「脊柱已登记即允许」⇒ **复活即可被调用**。
    #[test]
    fn 已摘除的能力不被回滚复活() {
        let _g = guard();
        let id = "plugin::nt_rb_resurrect";
        forget(id);

        // 登记 v1 → 压栈 → 摘除（模拟「清单里删了」）。
        let _ = CapabilityHub::replace(entry(id, "v1"));
        let old = CapabilityHub::replace_executor(entry(id, "v2").executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old).expect("压栈");
        assert!(CapabilityHub::unregister(id, 0).is_ok(), "摘除应成功");
        assert!(
            !CapabilityHub::contains(id).unwrap_or(false),
            "前置：能力已不在脊柱"
        );

        // 回滚 ⇒ 必须**不复活**，并如实返回「无有效版本可退」。
        assert_eq!(
            rollback(id).expect("不应报错"),
            false,
            "⛔ 已摘除的能力不得被回滚复活"
        );
        assert!(
            !CapabilityHub::contains(id).unwrap_or(false),
            "⛔ 回滚后能力绝不能回到脊柱（复活 ⇒ 可被 /invoke 调用）"
        );
        assert_eq!(
            version_count(id),
            0,
            "⛔ 已摘除能力的回滚栈必须被清掉（否则 id 表无上界 ⇒ 内存无界）"
        );
    }

    // ── 自动回滚（ADR §6.3）────────────────────────────────────────────

    /// **主证据**：新执行器自报不健康 ⇒ 自动换回上一版（脊柱里活着的必须是旧版）。
    ///
    /// 变异证据：把 `auto_rollback_unhealthy` 里的「换回」删掉 ⇒ 本用例**必须变红**
    /// （`live_marker` 会停在 "v2"）。
    #[test]
    fn 自动回滚_新执行器不健康时换回旧版() {
        let _g = guard();
        let id = "plugin::nt_rb_auto";
        forget(id);

        // 旧版 v1（健康）登记 → 换上不健康的 v2（旧版入栈 = 热替换的既有流程）。
        let _ = CapabilityHub::replace(health_entry(id, "v1", CapabilityHealth::Healthy))
            .expect("登记 v1");
        let old = CapabilityHub::replace_executor(
            health_entry(id, "v2", CapabilityHealth::Unhealthy("探不到二进制".to_owned()))
                .executor
                .clone(),
        )
        .expect("换 v2")
        .expect("应换下 v1");
        push_version(id, old).expect("压栈");

        let records = auto_rollback_unhealthy(&[id.to_owned()]).expect("自动回滚");
        assert_eq!(records.len(), 1, "只应有一条自动回滚记录: {records:?}");
        assert_eq!(records[0].id, id);
        assert!(
            records[0].rolled_back,
            "应真的换回上一版: {records:?}"
        );
        assert!(
            records[0].reason.contains("探不到二进制"),
            "判定依据必须带上自述原文（事后才判得清对错）: {records:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v1"),
            "⛔ 自动回滚后活着的必须是**旧版**"
        );
        // 痕迹：换回的那版**离开**了栈（它现在是活着的版本 ⇒ 不该再当候选），
        // 栈里只剩更老的版本 ⇒ 该 id 的版本数 -1（可见的变化）。
        assert_eq!(
            version_count(id),
            0,
            "换回后栈里不该再有候选（活着的版本不是候选）"
        );
        assert_eq!(
            top_marker(id),
            None,
            "换回的那版不该留在栈里（否则手动回滚会变成幂等无操作）"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// **健康 ⇒ 不自动回滚**，且旧版**仍可手动回滚**（二者不冲突）。
    #[test]
    fn 自动回滚_新执行器健康时不回滚且旧版仍可手动回滚() {
        let _g = guard();
        let id = "plugin::nt_rb_auto_ok";
        forget(id);

        let _ = CapabilityHub::replace(health_entry(id, "v1", CapabilityHealth::Healthy))
            .expect("登记 v1");
        let old = CapabilityHub::replace_executor(
            health_entry(id, "v2", CapabilityHealth::Healthy).executor.clone(),
        )
        .expect("换 v2")
        .expect("应换下 v1");
        push_version(id, old).expect("压栈");

        let records = auto_rollback_unhealthy(&[id.to_owned()]).expect("自动回滚");
        assert!(
            records.is_empty(),
            "⛔ 健康的新版本绝不能被自动回滚: {records:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v2"),
            "健康 ⇒ 不动（仍是新版本）"
        );
        assert_eq!(
            top_marker(id).as_deref(),
            Some("v1"),
            "旧版仍留在栈顶 ⇒ 仍可**手动**回滚"
        );
        assert!(
            rollback(id).expect("手动回滚"),
            "手动回滚必须仍可用"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v1"),
            "手动回滚 ⇒ 回到旧版"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// **不递归**：上一版也不健康时**只回滚一次**（不得连锁换到更老的版本）。
    ///
    /// 变异证据：把「读一次健康态」改成「递归再判一次」⇒ 本用例**必须变红**
    /// （活着的会变成 "v0" 而不是 "v1"）。
    #[test]
    fn 自动回滚_不递归_旧版也不健康时只回滚一次() {
        let _g = guard();
        let id = "plugin::nt_rb_auto_norec";
        forget(id);

        // 三版全不健康：栈 = [v0, v1]（栈顶 v1）。
        let _ = CapabilityHub::replace(health_entry(
            id,
            "v0",
            CapabilityHealth::Unhealthy("v0 坏了".to_owned()),
        ))
        .expect("登记 v0");
        let old0 = CapabilityHub::replace_executor(
            health_entry(id, "v1", CapabilityHealth::Unhealthy("v1 坏了".to_owned()))
                .executor
                .clone(),
        )
        .expect("换 v1")
        .expect("应换下 v0");
        push_version(id, old0).expect("压栈");
        let old1 = CapabilityHub::replace_executor(
            health_entry(id, "v2", CapabilityHealth::Unhealthy("v2 坏了".to_owned()))
                .executor
                .clone(),
        )
        .expect("换 v2")
        .expect("应换下 v1");
        push_version(id, old1).expect("压栈");

        let records = auto_rollback_unhealthy(&[id.to_owned()]).expect("自动回滚");
        assert_eq!(records.len(), 1, "⛔ 只回滚一次: {records:?}");
        assert!(records[0].rolled_back, "{records:?}");
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v1"),
            "⛔ 只能换回**上一版**（v1）；递归会一路换到 v0"
        );
        assert!(
            records[0].detail.contains("不递归"),
            "报告要说明「不再递归」: {records:?}"
        );
        // 痕迹：只弹掉了 v1（数量 2 → 1）⇒ **更老的 v0 还在** ⇒ 手动回滚仍能再往老走。
        assert_eq!(
            version_count(id),
            1,
            "⛔ 递归会连 v0 一起弹掉（栈空了）"
        );
        assert_eq!(
            top_marker(id).as_deref(),
            Some("v0"),
            "更老的版本必须还在栈里（手动回滚仍可用）"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// **只针对「本次换上」的 id**：本轮没换上的不健康能力**不被顺手换掉**。
    ///
    /// 变异证据：把调用方的 id 列表换成「脊柱上全部 plugin:: id」⇒ 本用例**必须变红**
    /// （b 会被换回 "b0"）。
    #[test]
    fn 自动回滚_只针对本次换上的id() {
        let _g = guard();
        let a = "plugin::nt_rb_auto_a";
        let b = "plugin::nt_rb_auto_b";
        forget(a);
        forget(b);

        // b：上一轮换上的不健康版本（栈里留着更老的 b0）—— 本轮**没换上**。
        let _ = CapabilityHub::replace(health_entry(b, "b0", CapabilityHealth::Healthy))
            .expect("登记 b0");
        let old_b = CapabilityHub::replace_executor(
            health_entry(b, "b1", CapabilityHealth::Unhealthy("b 坏了".to_owned()))
                .executor
                .clone(),
        )
        .expect("换 b1")
        .expect("应换下 b0");
        push_version(b, old_b).expect("压栈");

        // a：本轮换上，且自报不健康。
        let _ = CapabilityHub::replace(health_entry(a, "a1", CapabilityHealth::Healthy))
            .expect("登记 a1");
        let old_a = CapabilityHub::replace_executor(
            health_entry(a, "a2", CapabilityHealth::Unhealthy("a 坏了".to_owned()))
                .executor
                .clone(),
        )
        .expect("换 a2")
        .expect("应换下 a1");
        push_version(a, old_a).expect("压栈");

        let records = auto_rollback_unhealthy(&[a.to_owned()]).expect("自动回滚");
        assert_eq!(records.len(), 1, "{records:?}");
        assert_eq!(records[0].id, a, "{records:?}");
        assert_eq!(
            live_marker(a).as_deref(),
            Some("a1"),
            "本轮换上的不健康能力 ⇒ 换回旧版"
        );
        assert_eq!(
            live_marker(b).as_deref(),
            Some("b1"),
            "⛔ 本轮没换上的 id 绝不能被顺手换掉（栈里明明有 b0 可换）"
        );

        let _ = CapabilityHub::unregister(a, 0);
        let _ = CapabilityHub::unregister(b, 0);
        forget(a);
        forget(b);
    }

    /// **首次登记**（栈里没有更老的版本）且自报不健康 ⇒ 如实说「无上一版可退」。
    ///
    /// 绝不能**假装**回滚成功（那会让上报的 `auto_rolled_back` 说谎）。
    #[test]
    fn 自动回滚_无上一版可退时如实上报() {
        let _g = guard();
        let id = "plugin::nt_rb_auto_first";
        forget(id);

        let _ = CapabilityHub::replace(health_entry(
            id,
            "v1",
            CapabilityHealth::Unhealthy("一上来就坏".to_owned()),
        ))
        .expect("登记 v1");

        let records = auto_rollback_unhealthy(&[id.to_owned()]).expect("自动回滚");
        assert_eq!(records.len(), 1, "{records:?}");
        assert!(
            !records[0].rolled_back,
            "⛔ 没有可退的版本时不得谎报回滚成功: {records:?}"
        );
        assert!(
            records[0].detail.contains("无上一版可退"),
            "{records:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v1"),
            "换不回去时保持原样（不得凭空造一个版本）"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }
}
