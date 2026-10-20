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

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::nt_hub::CapabilityHub;
use crate::spine::CapabilityExecutor;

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
}
