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
//!
//! # 巡检（把「换上那一刻」扩到「换上之后」）
//!
//! [`auto_rollback_unhealthy`] 只在**换上那一刻**体检**一次** ⇒ 一个
//! **换上时健康、跑十分钟后才坏**的能力**不会**被自动换回
//! （ADR §7 实施记录 III 自己写下的已知缺口）。
//!
//! ⇒ 新增 [`sweep_unhealthy`]：**周期性**巡检「当前活跃 **且** 曾被热替换过
//! （栈里有上一版）」的能力 ⇒ 自报不健康 ⇒ 换回上一版。
//!
//! - **判据候选与「哪条不可用、为什么」**写在 [`sweep_unhealthy`] 的文档里
//!   （本轮**只**采用「自报健康的持续采样」这一条）；
//! - **阈值**（巡检间隔 / 确认窗口）都标了「**待实测校准**」并写明选它的理由；
//! - 两者**互补而非替代**：「换上时坏」由体检管，「之后才坏」由巡检管。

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
///
/// # 副作用：巡检**重新武装**
///
/// 压栈 = 「这个 id 换上了一版新的」⇒ 巡检对**这一代**重新武装：
/// 连续不健康计数归零 + 解除「本代已换回过」的锁
/// ⇒ 新版本若在换上之后才坏，巡检**仍能**把它换回上一版。
pub fn push_version(id: &str, exec: Arc<dyn CapabilityExecutor>) -> Result<(), String> {
    let mut guard = store().lock().map_err(|e| format!("回滚栈锁中毒: {e}"))?;
    let versions = guard.entry(id.to_owned()).or_default();
    versions.push(exec);
    while versions.len() > MAX_VERSIONS_PER_ID {
        versions.remove(0);
    }
    drop(guard);
    arm_sweep(id);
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
        if let Err(e) = push_version(id, current) {
            // 压栈失败也要记住「本代已换回过」（否则巡检会再动它）。
            mark_swapped(id);
            return Err(e);
        }
    }
    // ⛔ **手动回滚后锁住巡检**：栈顶此刻是**刚刚被换下的那一版**
    //   （可能正是刚被判坏的那一版）⇒ 巡检若再「换回上一版」= 把已知坏版本
    //   装回去 ⇒ 手动回滚后巡检不再动这个 id（直到下一次热替换重新武装）。
    mark_swapped(id);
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
///
/// 同时清掉该 id 的**巡检状态**（否则 id 表同样无上界 ⇒ 内存无界）。
pub fn forget(id: &str) {
    if let Ok(mut guard) = store().lock() {
        guard.remove(id);
    }
    if let Ok(mut guard) = sweep_states().lock() {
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
    //
    // ⛔ 记「本代已换回过」⇒ 巡检**不再**对这个 id 动手（**不递归**）：
    //    两个坏版本互相换 ⇒ 抖动，且没有第三版可退。
    //    （热替换装上新版本时由 [`push_version`] 解锁 ⇒ 新一代重新武装。）
    mark_swapped(id);
    Ok(SwapBack::Restored(previous.health()))
}

// ─── 巡检（把「换上那一刻」扩到「换上之后」）────────────────────────────────

/// 巡检的默认间隔（秒）。
///
/// **依据（诚实标注：待实测校准）**：仓内**没有**任何实测可引（能力从健康到
/// 不健康的时间分布无统计数据）⇒ **默认阈值 = 保守值，待实测校准**。
/// 取 60s 的理由：
/// ① 保守 ⇒ 坏版本最多存活约 2 分钟（1 个巡检周期 + 1 次确认窗口）；
/// ② 巡检代价 = 每个候选一次 `health()`（插件执行器 = 一次文件系统 `metadata`）
/// ⇒ 60s 一次可忽略；
/// ③ 与晶体侧 LLM 池的降级冷却（`COOLDOWN_SECS = 300s`）同量级但更短
/// （本地插件比远端模型更容易恢复 ⇒ 不必等那么久）。
pub const DEFAULT_SWEEP_INTERVAL_SECS: u64 = 60;

/// 巡检的默认**确认窗口**：连续多少次判不健康才换回上一版。
///
/// **依据（诚实标注：待实测校准）**：仓内无实测 ⇒ 取保守值 2，理由是**代价不对称**：
/// 一次**假阳性**（把瞬时抖动当成真坏）会把被换下的版本**从回滚栈里彻底丢掉**
/// （[`swap_back_previous`] 不把它压回栈顶）⇒ 误判一次 = **好版本永久丢失**，
/// 再也回不去。⇒ 至少要 2 次连续确认（N=1 等于没有窗口 ⇒ 一次瞬时抖动就足以误杀）。
pub const DEFAULT_CONFIRM_SWEEPS: u32 = 2;

/// 巡检策略（目前只有一项：确认窗口）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SweepPolicy {
    /// 连续多少次巡检都判不健康才换回上一版（`< 1` 视作 1）。
    pub confirm_sweeps: u32,
}

impl Default for SweepPolicy {
    fn default() -> Self {
        Self {
            confirm_sweeps: DEFAULT_CONFIRM_SWEEPS,
        }
    }
}

/// 巡检对**单个**候选 id 的判定（如实：每个候选都有一条，不省略）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepVerdict {
    /// 候选 id。
    pub id: String,
    /// 本轮采样到的自述健康（原文：`Unhealthy` 带自述原因）。
    ///
    /// `None` = **无从采样**：该 id 此刻已不在脊柱里（已摘除 ⇒ 不复活）。
    /// （用 `Option` 而不是拿 `Disabled` 顶替 ⇒ 不把「已消失」说成「不健康」。）
    pub health: Option<CapabilityHealth>,
    /// 是否**换回了上一版**。
    pub swapped_back: bool,
    /// 判定依据（人读：判不健康时带自述原文）。
    pub reason: String,
    /// 补充说明（为什么没换 / 换回后旧版也不健康 ⇒ 按「不递归」不再回滚）。
    pub detail: String,
}

/// 一次巡检的报告（如实，不静默）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SweepReport {
    /// 候选数（= **曾被热替换过**（栈里有上一版）且此刻仍在脊柱里的 id 数）。
    ///
    /// ⛔ **只数「曾被热替换过」的**：从没有热替换过的能力**压根没有上一版**
    /// ⇒ 换不换都无意义（把它换成某个更老的版本 = 凭空造版本）⇒ 不进候选。
    pub inspected: usize,
    /// **换回了上一版**的 id。
    pub rolled_back: Vec<String>,
    /// 判不健康但**没换回**的 id（如实计数：**坏版本仍在服役** ⇒ 不能悄悄留着）。
    ///
    /// ⛔ 不含「已从脊柱摘除」的（那些进 [`SweepReport::not_in_spine`]）——
    /// 能力都没了 ⇒ 不存在「仍在服役」这回事 ⇒ 混进来会把读数说假。
    pub unhealthy_not_swapped: Vec<String>,
    /// 已从脊柱摘除、因而**未复活**的 id（回滚栈已随之清理）。
    pub not_in_spine: Vec<String>,
    /// 每个候选的判定明细。
    pub verdicts: Vec<SweepVerdict>,
}

/// 每个 id 的巡检状态（连续不健康计数 + 「本代已换回过」锁）。
///
/// # 为什么要有这个状态（它**不是**新指标面）
///
/// 它**只**由已有的自报健康信号派生（**不新增任何采集面**）：
/// - `unhealthy_streak`：连续判不健康的次数 ⇒ 实现「确认窗口」；
/// - `swapped`：本代是否已经换回过 ⇒ 实现「**不递归**」。
///
/// 生命周期：热替换装上新版本 ⇒ [`push_version`] **重新武装**（计数归零 + 解锁）；
/// 能力被摘除 ⇒ [`forget`] 清空（不留悬挂状态）。
#[derive(Debug, Default, Clone, Copy)]
struct SweepState {
    /// 连续判不健康的次数（判健康 ⇒ 归零）。
    unhealthy_streak: u32,
    /// 本代是否已经**换回过**（自动或手动）⇒ 巡检不再动它。
    swapped: bool,
}

/// 巡检状态表：`id → 巡检状态`。
fn sweep_states() -> &'static Mutex<HashMap<String, SweepState>> {
    static STATES: OnceLock<Mutex<HashMap<String, SweepState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 热替换装上了**新版本** ⇒ 巡检对这一代**重新武装**（计数归零 + 解锁）。
fn arm_sweep(id: &str) {
    if let Ok(mut states) = sweep_states().lock() {
        states.remove(id);
    }
}

/// 记「本代已换回过」⇒ 巡检不再动它（**不递归**）。
fn mark_swapped(id: &str) {
    if let Ok(mut states) = sweep_states().lock() {
        let entry = states.entry(id.to_owned()).or_default();
        entry.swapped = true;
        entry.unhealthy_streak = 0;
    }
}

/// 本代是否已经换回过（锁投毒 ⇒ 视作「已换回」⇒ fail-closed：不自动换）。
fn sweep_swapped(id: &str) -> bool {
    sweep_states()
        .lock()
        .map(|states| states.get(id).map(|s| s.swapped).unwrap_or(false))
        .unwrap_or(true)
}

/// 连续不健康计数 +1（返回新计数；锁投毒 ⇒ 返回 0 ⇒ 达不到确认窗口 ⇒ 不换）。
fn bump_unhealthy_streak(id: &str) -> u32 {
    sweep_states()
        .lock()
        .map(|mut states| {
            let entry = states.entry(id.to_owned()).or_default();
            entry.unhealthy_streak = entry.unhealthy_streak.saturating_add(1);
            entry.unhealthy_streak
        })
        .unwrap_or(0)
}

/// 判健康 ⇒ 连续计数归零（确认窗口重新开始）。
fn reset_unhealthy_streak(id: &str) {
    if let Ok(mut states) = sweep_states().lock() {
        if let Some(entry) = states.get_mut(id) {
            entry.unhealthy_streak = 0;
        }
    }
}

/// 不健康态的人读依据（`Healthy` ⇒ `None`）。
fn unhealthy_reason(health: &CapabilityHealth) -> Option<String> {
    match health {
        CapabilityHealth::Healthy => None,
        CapabilityHealth::Unhealthy(r) => Some(format!("自报不健康: {r}")),
        CapabilityHealth::Disabled => Some("自报 Disabled（主动下线）".to_owned()),
    }
}

/// **周期性巡检**：扫「当前活跃 **且** 曾被热替换过」的能力 ⇒ 自报不健康 ⇒ 换回上一版。
///
/// # 与 [`auto_rollback_unhealthy`] 的区别（两者**互补**，不是替代）
///
/// | | [`auto_rollback_unhealthy`] | 本函数（巡检） |
/// |---|---|---|
/// | 触发 | **换上那一刻**（热替换流程内，一次） | **周期性**（宿主后台任务） |
/// | 范围 | **本次换上**的 id（调用方传入） | **曾被热替换过**（栈里有上一版）的 id |
/// | 判据 | 自报健康（**单次**采样） | 自报健康（**连续 N 次**确认） |
/// | 覆盖 | 「换上时就不健康」 | 「**换上时健康、之后才坏**」 |
///
/// # 候选范围（⛔ 只管「曾被热替换过」的）
///
/// 候选 = [`rollbackable_ids`]（= **栈里有上一版**的 id）∩ **此刻仍在脊柱里**。
///
/// ⛔ **从没有热替换过的能力不在候选里**：它压根没有上一版 ⇒ 换不换都无意义
/// （把它换成某个更老的版本 = 凭空造版本；ADR §6.3 的「回归」也只针对
/// **换上去过**的版本）⇒ 巡检**不会**去动它，**也不会**把它写进报告。
///
/// # 四条守卫
///
/// 1. **不复活**：已从脊柱摘除的能力 ⇒ 绝不换回（与 [`rollback`] 同口径），
///    并清掉它的回滚栈（不留悬挂引用）；
/// 2. **不递归**：本代已经换回过一次 ⇒ 巡检不再换（两个坏版本互相换 ⇒ 抖动，
///    且没有第三版可退）；
/// 3. **确认窗口**：连续 [`SweepPolicy::confirm_sweeps`] 次都判不健康才动手
///    （假阳性会把好版本从栈里丢掉 ⇒ 代价不对称 ⇒ 必须确认）；
/// 4. **单条失败不中断整批**：一个坏插件不该让好插件退不回去；失败必进报告。
///
/// # 判据候选：哪条可用、哪条不可用（本轮**只**采用 ①）
///
/// | 候选 | 可用性 | 理由（取证） |
/// |---|---|---|
/// | ① 执行器**自述健康**的持续采样 | ✅ **可用（本轮采用）** | `CapabilityExecutor::health()` 是**活探针**而非构造时的静态快照：插件执行器每次调用都重新探测二进制（`crates/neotrix-neobot/src/nt_capability_hub.rs` 的 `EngineExecutor::health`）⇒ 「之后才坏」能被采样到；且它**已有**二值阈值口径 ⇒ **不新造指标体系**。 |
/// | ② **调用失败率**（派发失败 / 派发总数，窗口 N） | ❌ **不可用（本轮不实现）** | 脊柱**只记在途计数**（`Spine::inflight`），**不记成功/失败**；派发路径（`spine::dispatch`）取到执行器就 `execute`，**不分类结果、不计数** ⇒ 要用它必须**新造一个采集面**（谁记、记在哪、窗口多大、阈值多少都要 ADR 级决定）⇒ 按纪律**否决**。 |
/// | ③ **延迟**（p95 超阈值） | ❌ **不可用（本轮不实现）** | 仓内的 `latency_ms` 只出现在**合成成本台账**（`nt_synth` 的 `CostBreakdown`）与**清单声明**（`CapabilityDescriptor::timeout_ms`），**没有任何运行期实测** ⇒ 同 ②：新采集面 ⇒ **否决**。 |
///
/// ⇒ ①②③ 之外没有可复用的「回归指标」；本轮**如实**只实现 ①，
/// 并把 ②③ 列为**已知缺口**（「延迟后才坏」仍覆盖不到，缺的是**采集面**）。
pub fn sweep_unhealthy(policy: SweepPolicy) -> Result<SweepReport, String> {
    let confirm = policy.confirm_sweeps.max(1);
    let mut report = SweepReport::default();
    for id in rollbackable_ids() {
        // ① 守卫：已不在脊柱 ⇒ **不复活**（并清掉它的历史 ⇒ 不留悬挂引用）。
        match CapabilityHub::contains(&id) {
            Ok(true) => {}
            Ok(false) => {
                forget(&id);
                report.verdicts.push(SweepVerdict {
                    id: id.clone(),
                    // 无从采样（不是「不健康」，是「已经不在了」）。
                    health: None,
                    swapped_back: false,
                    reason: "该能力已不在脊柱里".to_owned(),
                    detail: "已从脊柱摘除 ⇒ 不复活（不强行换回）；回滚栈已清理".to_owned(),
                });
                report.not_in_spine.push(id);
                continue;
            }
            Err(e) => return Err(format!("脊柱不可用: {e}")),
        }
        // ② 脊柱侧读数：**当前活着**的那一版的自述健康。
        let health = match CapabilityHub::health_of(&id) {
            Ok(Some(h)) => h,
            // 竞态：刚被别的线程摘掉 ⇒ 无从体检（不猜、不复活）。
            Ok(None) => continue,
            Err(e) => return Err(format!("脊柱不可用: {e}")),
        };
        report.inspected += 1;
        let Some(reason) = unhealthy_reason(&health) else {
            // 健康 ⇒ 不动（旧版仍留栈顶 ⇒ 仍可手动回滚）。
            reset_unhealthy_streak(&id);
            report.verdicts.push(SweepVerdict {
                id: id.clone(),
                health: Some(health),
                swapped_back: false,
                reason: "自报健康".to_owned(),
                detail: "健康 ⇒ 不动（旧版仍留栈顶 ⇒ 仍可手动回滚）".to_owned(),
            });
            continue;
        };
        // ③ 守卫：本代已换回过 ⇒ **不递归**（坏版本仍在服役 ⇒ 如实计数）。
        if sweep_swapped(&id) {
            report.verdicts.push(SweepVerdict {
                id: id.clone(),
                health: Some(health.clone()),
                swapped_back: false,
                reason: reason.clone(),
                detail: "本代已经换回过上一版 ⇒ 按「不递归」不再回滚".to_owned(),
            });
            report.unhealthy_not_swapped.push(id);
            continue;
        }
        // ④ 确认窗口：连续 N 次都判不健康才动手（假阳性 = 好版本被永久丢掉）。
        let streak = bump_unhealthy_streak(&id);
        if streak < confirm {
            report.verdicts.push(SweepVerdict {
                id: id.clone(),
                health: Some(health.clone()),
                swapped_back: false,
                reason: reason.clone(),
                detail: format!(
                    "连续第 {streak}/{confirm} 次判不健康 ⇒ 未达确认窗口，本轮不换回"
                ),
            });
            report.unhealthy_not_swapped.push(id);
            continue;
        }
        // ⑤ 换回上一版（**只换一次**；不递归由 ③ 保证）。
        let (swapped_back, detail) = match swap_back_previous(&id) {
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
                (true, detail)
            }
            Ok(SwapBack::NoPrevious) => (
                false,
                "无上一版可退（此刻栈里没有更老的版本）".to_owned(),
            ),
            Ok(SwapBack::NotInSpine) => (
                false,
                "该能力已不在脊柱里 ⇒ 不复活（不强行换回）".to_owned(),
            ),
            Err(e) => (false, format!("换回失败: {e}")),
        };
        report.verdicts.push(SweepVerdict {
            id: id.clone(),
            health: Some(health.clone()),
            swapped_back,
            reason: reason.clone(),
            detail,
        });
        if swapped_back {
            report.rolled_back.push(id);
        } else {
            report.unhealthy_not_swapped.push(id);
        }
    }
    Ok(report)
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

    // ── 巡检（换上**之后**才坏 ⇒ 换回上一版）────────────────────────────

    /// **可翻面的执行器** —— 判据是「**持续**采样」⇒ 测试必须能让执行器
    /// 在**换上之后**才变坏（「一次性快照」的执行器根本测不出这个缺口）。
    struct FlippableExec {
        desc: CapabilityDescriptor,
        health: Arc<Mutex<CapabilityHealth>>,
    }

    impl CapabilityExecutor for FlippableExec {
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
            self.health
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|e| e.into_inner().clone())
        }
    }

    /// 造一条可翻面的能力条目（返回：条目 + 健康开关）。
    fn flippable_entry(
        id: &str,
        marker: &str,
        health: CapabilityHealth,
    ) -> (PluginCapabilityEntry, Arc<Mutex<CapabilityHealth>>) {
        let desc = CapabilityDescriptor::new(id.to_owned(), marker.to_owned());
        let cell = Arc::new(Mutex::new(health));
        let entry = PluginCapabilityEntry::new(
            desc.clone(),
            Arc::new(FlippableExec {
                desc,
                health: Arc::clone(&cell),
            }),
        );
        (entry, cell)
    }

    /// 把某条能力的健康翻成不健康（模拟「跑十分钟后才坏」）。
    fn break_it(cell: &Arc<Mutex<CapabilityHealth>>) {
        let mut guard = cell.lock().expect("健康开关锁");
        *guard = CapabilityHealth::Unhealthy("二进制已消失或不可执行".to_owned());
    }

    /// **主证据**：换上时健康、**之后**才坏 ⇒ 巡检把它换回上一版。
    ///
    /// 这正是「换上那一刻体检」覆盖不到的缺口（那一刻它是健康的）。
    ///
    /// 变异证据：把 [`sweep_unhealthy`] 里的「换回」那一步去掉
    /// ⇒ 本用例**必须变红**（活着的会停在 "v2"）。
    #[test]
    fn 巡检_换上之后变坏则换回旧版() {
        let _g = guard();
        let id = "plugin::nt_rb_sweep_bad";
        forget(id);

        // 旧版 v1（健康）登记。
        let (v1, _v1_cell) = flippable_entry(id, "v1", CapabilityHealth::Healthy);
        let _ = CapabilityHub::replace(v1).expect("登记 v1");
        // 换上 v2（**此刻健康** ⇒ 「换上那一刻体检」发现不了任何问题）。
        let (v2, v2_cell) = flippable_entry(id, "v2", CapabilityHealth::Healthy);
        let old = CapabilityHub::replace_executor(v2.executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old).expect("压栈");
        assert_eq!(live_marker(id).as_deref(), Some("v2"), "v2 应是活着的");

        // v2 **之后**坏掉（二进制被删/被摘执行位 ⇒ 引擎自报不健康）。
        break_it(&v2_cell);

        // 第 1 轮：未达确认窗口 ⇒ 不换回。
        let first = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            first.rolled_back.is_empty(),
            "⛔ 未达确认窗口不得换回: {first:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v2"),
            "第 1 轮不该动它（确认窗口）"
        );
        assert!(
            first
                .verdicts
                .iter()
                .any(|v| v.id == id && v.detail.contains("确认窗口")),
            "报告要说清「为什么这轮没换」: {first:?}"
        );

        // 第 2 轮：连续两次判不健康 ⇒ 换回上一版。
        let second = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            second.rolled_back.contains(&id.to_owned()),
            "⛔ 换上之后才坏的版本必须被巡检换回: {second:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v1"),
            "⛔ 换回后活着的必须是**旧版**"
        );
        assert!(
            second
                .verdicts
                .iter()
                .any(|v| v.id == id && v.detail.contains("已换回上一版")),
            "{second:?}"
        );
        assert!(
            second
                .verdicts
                .iter()
                .any(|v| v.id == id && v.reason.contains("二进制已消失")),
            "判据必须带上自述原文: {second:?}"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// **一直健康 ⇒ 巡检不动它**，且旧版**仍可手动回滚**（二者不冲突）。
    #[test]
    fn 巡检_一直健康则不动它且旧版仍可手动回滚() {
        let _g = guard();
        let id = "plugin::nt_rb_sweep_ok";
        forget(id);

        let (v1, _v1_cell) = flippable_entry(id, "v1", CapabilityHealth::Healthy);
        let _ = CapabilityHub::replace(v1).expect("登记 v1");
        let (v2, _v2_cell) = flippable_entry(id, "v2", CapabilityHealth::Healthy);
        let old = CapabilityHub::replace_executor(v2.executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old).expect("压栈");

        for round in 1..=3 {
            let report = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
            assert!(
                !report.rolled_back.contains(&id.to_owned()),
                "⛔ 健康的能力绝不能被巡检换回（第 {round} 轮）: {report:?}"
            );
            assert_eq!(
                live_marker(id).as_deref(),
                Some("v2"),
                "健康 ⇒ 不动（仍是新版本）"
            );
        }
        assert_eq!(
            top_marker(id).as_deref(),
            Some("v1"),
            "旧版仍留栈顶 ⇒ 仍可**手动**回滚"
        );
        assert!(rollback(id).expect("手动回滚"), "手动回滚必须仍可用");
        assert_eq!(live_marker(id).as_deref(), Some("v1"), "手动回滚 ⇒ 回到旧版");

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// **不递归**：换回的上一版**也不健康**时 ⇒ **只换一次**（不得连锁换到更老的）。
    ///
    /// 变异证据：把 `swap_back_previous` 里的「记已换回过」去掉（⇒ 巡检会再换一次）
    /// ⇒ 本用例**必须变红**（活着的会变成 "v0" 而不是 "v1"）。
    #[test]
    fn 巡检_旧版也不健康时只换一次不递归() {
        let _g = guard();
        let id = "plugin::nt_rb_sweep_norec";
        forget(id);

        // 三版全不健康：栈 = [v0, v1]（栈顶 v1），活着的 v2。
        let (v0, _c0) = flippable_entry(id, "v0", CapabilityHealth::Unhealthy("v0 坏了".to_owned()));
        let _ = CapabilityHub::replace(v0).expect("登记 v0");
        let (v1, _c1) = flippable_entry(id, "v1", CapabilityHealth::Unhealthy("v1 坏了".to_owned()));
        let old0 = CapabilityHub::replace_executor(v1.executor.clone())
            .expect("换 v1")
            .expect("应换下 v0");
        push_version(id, old0).expect("压栈");
        let (v2, _c2) = flippable_entry(id, "v2", CapabilityHealth::Unhealthy("v2 坏了".to_owned()));
        let old1 = CapabilityHub::replace_executor(v2.executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old1).expect("压栈");
        assert_eq!(live_marker(id).as_deref(), Some("v2"));

        // 第 1 轮：未达确认窗口 ⇒ 不换。
        let first = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            !first.rolled_back.contains(&id.to_owned()),
            "⛔ 未达确认窗口不得换回: {first:?}"
        );
        assert_eq!(live_marker(id).as_deref(), Some("v2"));

        // 第 2 轮：连续两次判不健康 ⇒ 换回**上一版**（v1，**不是** v0）。
        let second = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            second.rolled_back.contains(&id.to_owned()),
            "⛔ 旧版也不健康也要换回一次: {second:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("v1"),
            "⛔ 只能换回**上一版**（v1）；递归会一路换到 v0"
        );
        assert!(
            second
                .verdicts
                .iter()
                .any(|v| v.id == id && v.detail.contains("不递归")),
            "报告要写清「不再递归」: {second:?}"
        );

        // 后续多轮：**不得再换**（不递归）。
        for _ in 0..3 {
            let report = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
            assert!(
                !report.rolled_back.contains(&id.to_owned()),
                "⛔ 不得再换（不递归）: {report:?}"
            );
            assert_eq!(
                live_marker(id).as_deref(),
                Some("v1"),
                "⛔ 递归会一路换到 v0"
            );
        }
        assert_eq!(
            version_count(id),
            1,
            "⛔ 递归会连 v0 一起弹掉（栈空了）"
        );
        assert_eq!(top_marker(id).as_deref(), Some("v0"), "更老的版本必须还在栈里");

        // 坏版本仍在服役 ⇒ 如实计数（不许悄悄留着）。
        let report = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            report.unhealthy_not_swapped.contains(&id.to_owned()),
            "⛔ 坏版本仍在服役却没被计数 ⇒ 静默丢失: {report:?}"
        );
        assert!(
            report
                .verdicts
                .iter()
                .any(|v| v.id == id && v.detail.contains("不递归")),
            "报告要写清「不递归」: {report:?}"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// ⛔ **从没热替换过的 id 不被换**（栈里压根没有上一版 ⇒ 换不换都无意义）。
    ///
    /// 变异证据：把巡检的候选集从「栈里有上一版的 id」改成「脊柱上的全部 id」
    /// ⇒ 本用例**必须变红**（这个 id 会进 `verdicts`）。
    #[test]
    fn 巡检_从没热替换过的id不被换也不进报告() {
        let _g = guard();
        let id = "plugin::nt_rb_sweep_never";
        forget(id);

        // 直接登记（**没有**任何热替换 ⇒ 栈里没有上一版），而且它是不健康的。
        let (never, _cell) = flippable_entry(id, "only", CapabilityHealth::Unhealthy("一上来就坏".to_owned()));
        let _ = CapabilityHub::replace(never).expect("登记");
        assert_eq!(version_count(id), 0, "前置：栈里没有上一版");

        let report = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            !report.verdicts.iter().any(|v| v.id == id),
            "⛔ 从没热替换过的能力不进巡检候选（它压根没有上一版）: {report:?}"
        );
        assert!(
            !report.rolled_back.contains(&id.to_owned()),
            "⛔ 绝不能把一个历史上就坏的能力换成某个更老的版本: {report:?}"
        );
        assert_eq!(
            live_marker(id).as_deref(),
            Some("only"),
            "⛔ 不许动它（无上一版可退 ⇒ 保持原样并如实计数）"
        );

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }

    /// ⛔ **已从脊柱摘除的能力 ⇒ 巡检不得复活它**（与既有守卫同口径）。
    ///
    /// `Spine::replace` 是无条件 insert ⇒ 若巡检对「已删能力」换回，等于把它
    /// **重新登记** ⇒ 复活 ⇒ 复活即可被 `/invoke` 调用。
    #[test]
    fn 巡检_已从脊柱摘除的能力不被复活() {
        let _g = guard();
        let id = "plugin::nt_rb_sweep_gone";
        forget(id);

        let (v1, _c1) = flippable_entry(id, "v1", CapabilityHealth::Unhealthy("坏了".to_owned()));
        let _ = CapabilityHub::replace(v1).expect("登记 v1");
        let (v2, _c2) = flippable_entry(id, "v2", CapabilityHealth::Unhealthy("也坏了".to_owned()));
        let old = CapabilityHub::replace_executor(v2.executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old).expect("压栈");
        // 摘除（**刻意不** forget ⇒ 模拟「漏清回滚栈」的现场）。
        assert!(CapabilityHub::unregister(id, 0).is_ok(), "摘除应成功");
        assert!(!CapabilityHub::contains(id).unwrap_or(false), "前置：已不在脊柱");

        let report = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            !report.rolled_back.contains(&id.to_owned()),
            "⛔ 已摘除的能力不得被巡检复活: {report:?}"
        );
        assert!(
            !CapabilityHub::contains(id).unwrap_or(false),
            "⛔ 巡检后能力绝不能回到脊柱（复活即可被 /invoke 调用）"
        );
        assert_eq!(
            version_count(id),
            0,
            "⛔ 已摘除能力的回滚栈必须被清掉（否则 id 表无上界 ⇒ 内存无界）"
        );
        assert!(
            report
                .verdicts
                .iter()
                .any(|v| v.id == id && v.detail.contains("不复活")),
            "报告要写清「不复活」: {report:?}"
        );
        assert!(
            report.not_in_spine.contains(&id.to_owned()),
            "⛔ 已消失的能力要单独记账（不能混进「仍在服役」的计数）: {report:?}"
        );
        assert!(
            !report.unhealthy_not_swapped.contains(&id.to_owned()),
            "⛔ 能力都没了 ⇒ 不该算「坏版本仍在服役」: {report:?}"
        );
    }

    /// **确认窗口**：一次不健康**不**够（假阳性会把好版本永久丢掉），
    /// 且判健康后**计数归零**（窗口重新开始）。
    #[test]
    fn 巡检_确认窗口内不换回且判健康后计数归零() {
        let _g = guard();
        let id = "plugin::nt_rb_sweep_window";
        forget(id);

        let (v1, _c1) = flippable_entry(id, "v1", CapabilityHealth::Healthy);
        let _ = CapabilityHub::replace(v1).expect("登记 v1");
        let (v2, v2_cell) = flippable_entry(id, "v2", CapabilityHealth::Healthy);
        let old = CapabilityHub::replace_executor(v2.executor.clone())
            .expect("换 v2")
            .expect("应换下 v1");
        push_version(id, old).expect("压栈");

        // 第 1 轮：坏 ⇒ 计数 1（不够）。
        break_it(&v2_cell);
        let first = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(!first.rolled_back.contains(&id.to_owned()), "{first:?}");
        assert_eq!(live_marker(id).as_deref(), Some("v2"));

        // 第 2 轮：又好了 ⇒ 计数归零（不能把上一轮的坏算进来）。
        {
            let mut guard = v2_cell.lock().expect("健康开关锁");
            *guard = CapabilityHealth::Healthy;
        }
        let second = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(!second.rolled_back.contains(&id.to_owned()), "{second:?}");
        assert_eq!(live_marker(id).as_deref(), Some("v2"));

        // 第 3 轮：又坏 ⇒ 计数又从 1 开始（仍不够）。
        break_it(&v2_cell);
        let third = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            !third.rolled_back.contains(&id.to_owned()),
            "⛔ 归零后的一次坏不足以换回: {third:?}"
        );
        assert_eq!(live_marker(id).as_deref(), Some("v2"));

        // 第 4 轮：连续第二次坏 ⇒ 换回。
        let fourth = sweep_unhealthy(SweepPolicy::default()).expect("巡检");
        assert!(
            fourth.rolled_back.contains(&id.to_owned()),
            "⛔ 连续两次坏必须换回: {fourth:?}"
        );
        assert_eq!(live_marker(id).as_deref(), Some("v1"));

        let _ = CapabilityHub::unregister(id, 0);
        forget(id);
    }
}
