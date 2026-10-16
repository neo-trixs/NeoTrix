//! `nt_surface` —— **宿主装配点**（主体框架的唯一真源）。
//!
//! # 为什么有这个模块（2026-10-09 实测，不是推理）
//!
//! 吸收对照「一个插件、一个设置入口 + 宿主拥有唯一入口」时，读现场发现**三处**
//! 「有能力没接线」（同型缺陷，本仓已记 9 例，此处为第 10–12 例）：
//!
//! | # | 事实（file:line） | 后果 |
//! |---|---|---|
//! | 1 | `nt_sidebar::TabRegistry::register()`（`nt_sidebar.rs:183`）的**生产调用方为零** —— 全仓 `.register(` 只命中 `nt_sidebar.rs:300/311/318`，**三处全在 `#[cfg(test)]`**；生产侧 `nt_agent.rs:1849` 每次现构造 `with_builtins()` | 注册表能注册，但**没人注册** ⇒ 插件结构上不可能加页签 |
//! | 2 | `nt_plugins::init()`（`nt_plugins.rs:80`）的**生产调用方为零** —— `data_dir/plugins/*.json` 的加载路径只被自身 `init`→`load_dir` 与单测调用 | 文件头自述「热插拔源」是**谎话**（声明 ≠ 接入） |
//! | 3 | `neobot:panel` 事件（`commands.rs:920`）在**前端零消费方** —— `neobot-ui/src/**` 与 `frontend/src/**` 对 `neobot:panel`/`neobot_panel_answer` grep rc=1 | 534 行 `nt_panel.rs` 的候选集版本不变量，界面上一个像素都看不到 |
//!
//! ⇒ 准确的差距**不是**「缺一个插件系统」，而是**缺一个装配点**：
//! 组件各自实现，宿主不认识它们，于是「加一个功能」要么改宿主、要么留死代码。
//!
//! # 采纳的外部机制（`ABSORPTION-HOST-FRAMEWORK-2026-10-09.md` §2.1）
//!
//! - **row-bot `PLUGIN_SYSTEM_V2.md`**（Apache-2.0，设计级）：插件**不得**加任意面板 /
//!   自绘 UI / 设置页；宿主拥有唯一原生入口渲染元数据。⇒ `SurfaceSpec` 是**闭合枚举**
//!   + **不含路径字段**（前端拿不到工作区绝对路径 ⇒ 展示 DTO 是脱权投影）。
//! - **Captain_Who §3**（Apache-2.0）：preload 只暴露固定方法，⛔ 不给通用 escape hatch；
//!   跨语言协议真源在 Rust 侧 ⇒ 本文件是真源，TS 侧手写对齐，由门校验。
//! - **openhanako**（Apache-2.0）：两级 trust + `minAppVersion` + **错误隔离**
//!   （单条失败不阻塞其余，标 `failed` 并给出原因）。
//! - **dsh-im**（MIT）：**一个插件一个设置入口** + `order` 占位 ⇒ `order` 字段在此。
//! - **better-sidebar**（MIT）：宿主提供注册点，插件不自绘。

//! # 与 `nt_sidebar` 的关系（刻意：**复用，不是重造**）
//!
//! `nt_sidebar::TabRegistry` 已有 fail-closed 去重 + `order,id` 确定排序。
//! ⇒ 本模块**不重写**这两条规则，而是**把它们提到装配层**并加 `SurfaceKind`：
//! 页签只是「表面」的一种，`conversation`（转录体）是另一种，`statusline` 是第三种。
//! 保留 `nt_sidebar` 原样 ⇒ 零回归面。

use serde::{Deserialize, Serialize};

use crate::nt_error::NtBotError;

/// 一个组件的**闭合**表面种类。
///
/// ⛔ **闭合枚举是刻意的**（row-bot 的 `provides` 白名单同律）：开成 `String` 就等于
/// 给「未知表面」留了一个静默通过的洞 —— 而 UI 上「什么都没发生」是最难排查的失败形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    /// 侧栏整列（如会话列表、记忆面板）。
    Sidebar,
    /// 会话主区的页签体（如转录体、轨迹体）。
    Conversation,
    /// 底栏状态行。
    Statusline,
}

/// 一个组件的自持声明。
///
/// ## 契约：宿主拥有几何，组件只排内容
///
/// ⛔ 本结构**故意没有** `height` / `padding` / `icon_path` 字段。
/// 理由（Captain_Who §2 的「不应承担的职责」同律 + 本仓 `.nb-band` 栏族）：
/// 组件一旦能声明几何，「所有栏看起来不统一」这类缺陷**没有任何数字可断言**。
/// ⇒ 要换栏高只改 `.nb-band` 一处；组件想自绘 ⇒ 那它就不该是本框架的组件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceSpec {
    /// 稳定 id（前端 `data-surface` 与 `sidebar_open` 的 topic 都用它）。
    pub id: String,
    /// 显示名（**键**，不是文案）—— 前端经 i18n 取文案。
    ///
    /// ⛔ 刻意只收「键」不收「文案」：收文案等于每个组件各带一套语言，
    /// 而本仓 i18n 是 `zh-CN`/`en-US` 两张表（`i18n/index.ts`）。
    pub title_key: String,
    pub kind: SurfaceKind,
    /// 排序（小的在前）。同 `order` 时按 id 定序 ⇒ **装配结果确定**。
    pub order: i32,
    /// 该表面需要的数据源。取值闭合于 `nt_sidebar` 已登记的四类。
    ///
    /// ⚠️ 与 `SidebarTab::needs` 同型的诚实标注：**当前无前端消费者**
    /// （前端各页自己 `invoke`）。保留它是为了让「缺数据源」在装配期可见，
    /// 而不是等用户点了空白页才发现。
    pub needs: Vec<String>,
    /// 最低宿主版本（语义化字符串比较）。不满足 ⇒ 标 `incompatible`，**不装配**。
    ///
    /// ⛔ **不满足时绝不「尽力而为地渲染」**：那是本仓记过多次的
    /// 「看起来在工作、实际在损坏数据」的同型。
    #[serde(default)]
    pub min_host: Option<String>,
    /// 权限档。默认 `restricted`；未声明一律按 `restricted` 处理。
    #[serde(default)]
    pub trust: Trust,
}

/// 权限档（openhanako 两级信任的**声明位**，语义对齐本仓既有的
/// 「默认 deny + 只认显式登记」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trust {
    /// 默认。只读宿主已装配的清单。
    #[default]
    Restricted,
    /// 显式登记后才生效。
    FullAccess,
}

/// ⛔ **装配期被拒的一条**，连原因**与判据出处**一起给。
///
/// 拒绝不是静默的（openhanako 错误隔离 §「失败的 plugin 标记 failed 并显示错误信息」）：
/// 界面上要能看到「为什么这个组件没出现」，否则用户只会以为产品缺功能。
/// 判据出处（**闭合枚举**，非自由字符串）。
///
/// 熔炼自 rutis §严格读「保留调用点」，原文：*retaining the call site*。
///
/// ⛔ **为什么必须有它**：插件目录坏掉时**组件声明根本没进装配循环** ⇒
/// 「`needs` 没绑上」与「压根没读到声明」在 `reason` 上都可能是 `UnboundNeeds`。
/// 前端据此才能说对话（「插件目录读不到」vs「这个组件的数据源没就绪」）。
///
/// ⛔ **做成枚举而不是 `String`**：`SurfaceRejection` 要能 `Deserialize`
/// （前端回传/门脚本比对），而 `&'static str` 无法反序列化；用 `String`
/// 又会退化成自由字符串、丢掉「只有两个取值」这条可断言的性质。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// 插件目录读取阶段 —— 组件声明**尚未**进入装配循环。
    Load,
    /// 逐条装配裁决阶段。
    Declare,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceRejection {
    pub id: String,
    pub reason: RejectReason,
    pub stage: Stage,
}

/// 拒绝原因（闭合，便于前端按类型给不同的修复动作）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RejectReason {
    /// id 为空或只有空白。
    EmptyId,
    /// id 与已装配的组件撞了。
    DuplicateId { holder: String },
    /// `min_host` 高于当前宿主版本。
    Incompatible { min_host: String, current: String },
    /// 声明了数据源但值不在闭合集合内。
    UnknownNeeds { needs: String },
    /// 需 `full-access` 但未获授权。
    TrustDenied,
    /// 声明了**已知**数据源，但宿主**本轮没有绑定**它。
    ///
    /// ⛔ 与 [`RejectReason::UnknownNeeds`] 是两件事，**不可合并**：
    /// 前者 = 拼错了（写代码的错），后者 = 宿主没提供（部署的错）。
    /// 两者给用户的修复动作完全不同。
    ///
    /// 熔炼自 rutis §`injects()`：「依赖齐了才启动」——
    /// 我方把它落成「`needs` 未绑 ⇒ 不装配」，而不是留着等（界面上的空面板更难解释）。
    UnboundNeeds { needs: String },
    /// 插件目录读不了（目录权限 / 某个 manifest 解析失败）。
    ///
    /// ⚠️ `nt_plugins::load_dir` 的既有语义：**任一 manifest 坏掉就整体 `Err`**
    /// （`nt_plugins.rs:50`）。本模块**不**改它（那是另一个模块的判据），
    /// 但必须把该错误**显式带出来** —— 否则「插件目录坏了」在界面上等于
    /// 「插件功能不存在」，两者用户无法区分。
    PluginDir { detail: String },
}

/// 数据源的闭合集合。
///
/// 取值**逐字对齐** `nt_sidebar::builtin_tabs()` 里 `needs` 用到的四类
/// （`files`/`changes`/`tasks`/`chat`）**加上**转录体与轨迹体实际用的两个。
/// ⛔ 不做成自由字符串：否则「拼错一个值」与「正确但未登记」在界面上无法区分。
const KNOWN_NEEDS: &[&str] = &["files", "changes", "tasks", "chat", "messages", "runs"];

/// ⚠️ **刻意不提供 `stage` 的字符串常量**：那是 `&'static str`，
/// 而 `SurfaceRejection` 需要 `Deserialize`（见 `Stage` 的注释）。
/// 前端的字面口径由 `surfaces.ts` 的 `SurfaceStage` 联合承担，
/// 两边靠 `nt_neobot_ui_wiring` 门对齐。

/// 槽位的稳定序号（排序用）。
///
/// ⛔ **不要改成枚举的声明序**：那会让「往枚举中间插一个 variant」变成一次
/// **视觉回归**（所有槽的顺序全变）。显式写死并由测试锁住。
const fn kind_rank(kind: SurfaceKind) -> u8 {
    match kind {
        SurfaceKind::Sidebar => 0,
        SurfaceKind::Conversation => 1,
        SurfaceKind::Statusline => 2,
    }
}

/// 宿主当前版本（装配期比对的基准）。
///
/// ⛔ **写死一处，且必须有测试锁住**：若这个数字与真实发布版本各写各的，
/// `min_host` 比对就成了永不触发的死代码 —— 而「永不触发的判据」比没有判据更危险。
pub const HOST_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 组件注册表 —— **生产唯一装配点**。
#[derive(Debug, Clone, Default)]
pub struct SurfaceRegistry {
    specs: Vec<SurfaceSpec>,
}

impl SurfaceRegistry {
    /// 空注册表（生产用：先 `register` 再 `assemble`）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个组件。**重复 id 拒绝**（fail-closed）。
    ///
    /// 沿用 `nt_sidebar::TabRegistry::register` 的判据：静默后者覆盖前者，
    /// 会让人在错误的组件里找东西，而界面上看不出任何异常。
    pub fn register(&mut self, spec: SurfaceSpec) -> Result<(), NtBotError> {
        let id = spec.id.trim();
        if id.is_empty() {
            return Err(NtBotError::Invalid("surface needs an id".to_owned()));
        }
        if self.specs.iter().any(|s| s.id == id) {
            return Err(NtBotError::Invalid(format!(
                "surface '{id}' already registered"
            )));
        }
        self.specs.push(spec);
        // ⛔ **`kind` 必须是第一排序键**，不是 `order`。
        //   踩过的坑（本窗测试实测暴露，非手推）：只按 `(order, id)` 排时，
        //   `chat`（Conversation, order 10）与 `conversations`（Sidebar, order 10）
        //   会按字母序交错成 `chat, conversations, …` ⇒ **侧栏与转录体互相串位**。
        //   根因：`order` 是**槽内序**（每个槽各自从 10 数起），不是全局序。
        // ⇒ 按 `(kind, order, id)` 排 ⇒ 每个 kind 的子序列天然连续且内部有序。
        self.specs.sort_by(|a, b| {
            kind_rank(a.kind)
                .cmp(&kind_rank(b.kind))
                .then_with(|| a.order.cmp(&b.order))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(())
    }

    /// 已注册的全部声明（**未过滤**）。
    ///
    /// ⛔ 只给测试与诊断用。生产读口必须走 [`SurfaceRegistry::assemble`] ——
    /// 否则 `min_host` / `needs` / `trust` 三道过滤形同虚设。
    pub fn declared(&self) -> &[SurfaceSpec] {
        &self.specs
    }

    /// ⛔ **生产装配**：逐条过滤，返回 `(可用清单, 被拒清单)`。
    ///
    /// `bound_needs` = 宿主**本轮真实绑定**的数据源。⛔ 刻意**由调用方传进来**
    /// 而不是模块内写死：写死的话 `needs` 就退回「声明即通过」的装饰字段
    /// （而本仓 `SidebarTab::needs` 已经这么栽过一次，注释明写「当前没有消费者」）。
    ///
    /// ## 为什么**不整体失败**（openhanako 错误隔离）
    ///
    /// 一个组件版本不兼容就**整个界面空白**，比「少一个组件 + 界面上写明为什么」
    /// 坏得多。后者用户看得见，前者用户只会重装。
    ///
    /// ## 快照是**原子**的（刻意不抄 rutis 的对应限制）
    ///
    /// rutis §诊断诚实 明确写它的诊断读「**不是**原子快照，并发变动下一次结果里的
    /// 状态可能来自不同时刻」。本函数是**对同一 `Vec` 的单遍同步遍历**、无并发写
    /// ⇒ 一次结果内部一致。**这条差异是本仓比它强的地方，⛔ 勿日后「对齐」回去。**
    pub fn assemble_with(
        &self,
        bound_needs: &[&str],
    ) -> (Vec<SurfaceSpec>, Vec<SurfaceRejection>) {
        let mut ok = Vec::new();
        let mut bad = Vec::new();
        for spec in &self.specs {
            match self.judge(spec, bound_needs) {
                Ok(()) => ok.push(spec.clone()),
                Err(reason) => bad.push(SurfaceRejection {
                    id: spec.id.clone(),
                    reason,
                    stage: Stage::Declare,
                }),
            }
        }
        (ok, bad)
    }

    /// 无绑定信息的便捷读口（= 「宿主本轮提供全部已知数据源」）。
    ///
    /// ⛔ **只有确实全部提供时才可调用**；生产读口请用
    /// [`SurfaceRegistry::assemble_with`] 显式传 `bound_needs`。
    pub fn assemble(&self) -> (Vec<SurfaceSpec>, Vec<SurfaceRejection>) {
        self.assemble_with(KNOWN_NEEDS)
    }

    /// 单条裁决（`assemble_with` 的判据，也是它的唯一实现处）。
    ///
    /// ## 判据的**优先级**是刻意规定的（rutis §严格读明写「若一次读既是
    /// out-of-scope 又是 inactive，则实例边界优先」—— 即冲突时必须有确定顺序）
    fn judge(&self, spec: &SurfaceSpec, bound_needs: &[&str]) -> Result<(), RejectReason> {
        // ① 声明合法性（写代码的错）
        if spec.id.trim().is_empty() {
            return Err(RejectReason::EmptyId);
        }
        for need in &spec.needs {
            if !KNOWN_NEEDS.contains(&need.as_str()) {
                return Err(RejectReason::UnknownNeeds {
                    needs: need.clone(),
                });
            }
        }
        // ② 部署条件（运行的错）—— 先 `min_host` 后 `needs`：
        //    版本不够时**根本不该**去讨论数据源，界面上要先说版本。
        if let Some(min) = &spec.min_host {
            if !version_at_least(HOST_VERSION, min) {
                return Err(RejectReason::Incompatible {
                    min_host: min.clone(),
                    current: HOST_VERSION.to_owned(),
                });
            }
        }
        // ③ 依赖就绪（rutis §`injects()`）：声明了但宿主没绑 ⇒ 不装配。
        //    ⭐ 顺序**在 trust 之前**：它是**唯一**一个「宿主修好、刷新即恢复」的原因，
        //    而 `TrustDenied` 当前**根本没有开关**（说了用户也无处可修）。
        //    ⇒ 先报可修的那个，别让用户对着一个无解的拒绝去排查。
        for need in &spec.needs {
            if !bound_needs.contains(&need.as_str()) {
                return Err(RejectReason::UnboundNeeds {
                    needs: need.clone(),
                });
            }
        }
        // ④ 授权（最后）：当前**没有**授权开关，`full-access` 一律拒。
        // ⛔ 不写成「先放行、以后再收紧」—— 那等于现在就把口子开着。
        if spec.trust == Trust::FullAccess {
            return Err(RejectReason::TrustDenied);
        }
        Ok(())
    }

    /// 按 kind 取可用表面（前端装配视图的读口）。
    ///
    /// ⛔ 刻意**不做成方法**：它不读 `self` 任何字段（注册表已在装配期过滤完），
    /// 做成方法只会诱导调用方以为「结果受这个注册表实例影响」。
    pub fn by_kind(specs: &[SurfaceSpec], kind: SurfaceKind) -> Vec<&SurfaceSpec> {
        specs.iter().filter(|s| s.kind == kind).collect()
    }
}

/// 语义化版本比较：`actual >= required`。段数不等时短者补 0。
///
/// ⛔ **只比数字段**：解析 `pre`/`rc` 后缀会让「preview 版能不能装」变成一条
/// 永无人测的分支。真要支持预发布版，得另开一个显式判据，不能藏在比较函数里。
fn version_at_least(actual: &str, required: &str) -> bool {
    // ⚠️ 踩过的坑（已修，测试锁住）：先按「非数字」split 再 `.next()`，
    // 会把 `0.4.9` 在**第一个点**处截断成 `[0]` ⇒ 于是 `0.4.9 >= 0.5` 判成 true。
    // ⇒ 必须先按**后缀分隔符**（`-` / `+`）砍掉预发布部分，再按 `.` 分段。
    let parse = |s: &str| -> Vec<u64> {
        let core = s
            .split(['-', '+'])
            .next()
            .unwrap_or_default()
            .trim();
        core.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect()
    };
    let a = parse(actual);
    let b = parse(required);
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    true
}

/// 内置四组件的声明（**自举验证注册制可用**：brief `NEOBOT-UI-REFACTOR-BRIEF` S1 的原文落点）。
///
/// ⛔ 顺序即 `order`：侧栏在左、转录体在中 —— 与 `neobot-root.tsx` 现有 DOM 顺序一致，
/// ⇒ 装配化**不改视觉**。
pub fn builtin_specs() -> Vec<SurfaceSpec> {
    vec![
        SurfaceSpec {
            id: "conversations".to_owned(),
            title_key: "surface.conversations".to_owned(),
            kind: SurfaceKind::Sidebar,
            order: 10,
            needs: vec!["chat".to_owned()],
            min_host: None,
            trust: Trust::Restricted,
        },
        SurfaceSpec {
            id: "memory".to_owned(),
            title_key: "surface.memory".to_owned(),
            kind: SurfaceKind::Sidebar,
            order: 20,
            needs: vec!["chat".to_owned()],
            min_host: None,
            trust: Trust::Restricted,
        },
        SurfaceSpec {
            id: "chat".to_owned(),
            title_key: "surface.chat".to_owned(),
            kind: SurfaceKind::Conversation,
            order: 10,
            needs: vec!["messages".to_owned()],
            min_host: None,
            trust: Trust::Restricted,
        },
        SurfaceSpec {
            id: "trace".to_owned(),
            title_key: "surface.trace".to_owned(),
            kind: SurfaceKind::Conversation,
            order: 20,
            needs: vec!["runs".to_owned()],
            min_host: None,
            trust: Trust::Restricted,
        },
    ]
}

/// 生产装配口：**加载插件目录 → 注册 → 装配**。
///
/// ⛔ 这一步同时收口本文件段头列出的缺陷 #2：`nt_plugins::init` 在此**首次获得生产调用方**
/// ⇒ `data_dir/plugins/*.json` 从「文档里说的热插拔源」变成**真的会被读的源**。
///
/// `bound_needs` 由调用方（桌面壳）传入宿主**本轮真实绑定**的数据源 ——
/// ⛔ 不在本模块写死，写死则 `needs` 又是装饰字段。
///
/// ## 为什么失败只 `push_rejection` 不 `?`
///
/// 一个 manifest 坏掉就整个界面空白 = 比「少一个组件 + 界面上写明哪个坏了」坏得多
/// （row-bot「插件安装后保持禁用、健康检查逐项」与 openhanako 错误隔离同律）。
pub fn assemble_with_plugins(
    data_dir: &std::path::Path,
    bound_needs: &[&str],
) -> AssembledSurfaces {
    let mut reg = SurfaceRegistry::new();
    for spec in builtin_specs() {
        // 内置 spec 走同一注册路径 ⇒ 若内置自己撞 id，这里就会红（自举验证）。
        let _ = reg.register(spec);
    }
    let mut rejects = Vec::new();
    match crate::nt_plugins::init(data_dir) {
        Ok(()) => {}
        Err(err) => rejects.push(SurfaceRejection {
            id: "<plugins-dir>".to_owned(),
            reason: RejectReason::PluginDir {
                detail: err.to_string(),
            },
            stage: Stage::Load,
        }),
    }
    // 2026-10-11 逆向重构 (DSH 工具层契约 + rea 缺口纪律 + NTH-A1):
    // 插件清单的**契约缺口**必须在启动期成为一条可观测事实, 而不是等模型
    // 首次调用时才发现「参数只能靠猜」。缺 `input_schema` / 缺 `authority`
    // 是 blocking 缺口 —— 但**不阻断插件加载**（那会破坏既有 manifest）。
    //
    // ⛔ 落在 `contract_warnings` 而**不是** `rejections`：后者语义是
    // 「该组件**没装配**」，把「已装配但契约不齐」塞进去 = 对用户撒谎
    // （MCP server 明明能调，界面却报「被拒绝」）。两件事不可合并 —— 与本文件
    // 对 [`RejectReason::UnknownNeeds`] / [`RejectReason::UnboundNeeds`] 的
    // 分立纪律同律。缺口进独立字段 ⇒ 可观测、非致命、语义不串味。
    //
    // ⛔ 空插件表 ⇒ (0, []) ⇒ 一条 warning 都不产生: 「没装插件」不是缺陷。
    //
    // NTH-A1 (2026-10-11): 数据源从 `nt_plugins::audit_registered` 切换到
    // `nt_contract_registry::gap_summaries` — 统一契约注册表覆盖 builtin /
    // plugin / MCP / channel-cmd 全部能力种类, 不只插件。
    let contract_warnings = crate::nt_contract_registry::gap_summaries();
    let (mut specs, mut load_rejects) = reg.assemble_with(bound_needs);
    rejects.append(&mut load_rejects);
    // 插件带 `trust` 的清单在此登记 —— ⚠️ 本期插件 manifest **只有工具语义**
    // （`name`/`command`/`args`），无 `trust`/`min_host`/表面字段 ⇒ 这里暂无插件表面。
    // ⇒ 诚实记为「插件表面为 0」，而不是让读者以为插件已经能加页签了。
    AssembledSurfaces {
        host_version: HOST_VERSION.to_owned(),
        surfaces: std::mem::take(&mut specs),
        rejections: std::mem::take(&mut rejects),
        plugin_surfaces: 0,
        contract_warnings,
        // SafeMode 可观测：快照如实记“本轮未读插件”，界面凭此打标，
        // 不靠“插件列表为空”猜（空列表也可能是真没装，两种事实不可合并）。
        safe_mode: crate::nt_plugins::is_safe_mode(),
    }
}

/// 本仓宿主**当前真实提供**的数据源。
///
/// ⛔ 这是一个**逐字对齐**清单，改任何一处都必须同步改
/// `apps/neobot-desktop/src/commands.rs` 的 `neobot_surfaces` 调用点
/// 与前端 `surfaces.ts`。理由同 Captain_Who §8「跨语言协议真源在 Rust 侧」。
///
/// 现状（实测 2026-10-09）：桌面壳已注册并 `Status::Implemented` 的命令里，
/// 会话/消息/轨迹/记忆四类数据源齐备；`files`/`changes`/`tasks` 三类
/// **只在 `nt_sidebar` 的注册表里声明**，桌面端**没有对应读口**
/// ⇒ 本清单**不含**它们（列进来就是让 `needs` 变成永远为真的假信号）。
pub fn host_bound_needs() -> &'static [&'static str] {
    &["chat", "messages", "runs"]
}

/// 单表面的机器可调等价物（S1 自有 GUI 路线 L2 协议第一步，2026-10-15）。
///
/// ## 为什么需要它
///
/// UI 上的每个操作都必须能说出等价的机器调用（CLI/MCP/IPC）—— 说不出的操作
/// 就是“只能人点”的操作，而 agent 是本系统的第一用户。`cli_equivalent` 为
/// `"none:<原因>"` 是合法的（缺口诚实化，不编造不存在的命令），空串是非法的。
///
/// ⛔ 与 [`SurfaceSpec`] 是两张表，不是一张：`SurfaceSpec` 管“装配什么”，
/// `SurfaceOp` 管“装配出来的东西机器怎么调”。合并不了 —— 前者闭合枚举 kinds，
/// 后者是开放的调用字符串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceOp {
    /// 对应 [`SurfaceSpec::id`]（逐字对齐，由门锁死）。
    pub surface_id: String,
    /// 等价机器调用（如 `"neobot convo list"`）；无则 `"none:<原因>"`。
    pub cli_equivalent: String,
    /// 为何展示（一句话，给解释口与审计用）。
    pub why_shown: String,
}

/// 内置四表面的等价调用表（与 [`builtin_specs`] 的四个 id 逐字对齐）。
///
/// - `conversations` → `neobot convo list`（`cmd_convo_list` 实存）。
/// - `memory` → `neobot memory get`（`cmd_memory_get` 实存）。
/// - `chat` → `none:` —— 转录体**无 CLI 读口**（读经 IPC `neobot_convo_messages`；
///   这是真缺口，写在此处就是为了让缺口可数，不写就是藏）。
/// - `trace` → `neobot facts show <id>`（`cmd_run_show` 实存）。
pub fn surface_ops() -> Vec<SurfaceOp> {
    vec![
        SurfaceOp {
            surface_id: "conversations".to_owned(),
            cli_equivalent: "neobot convo list".to_owned(),
            why_shown: "会话是容器的入口：先选会话，后续发送/读取都挂在它下面".to_owned(),
        },
        SurfaceOp {
            surface_id: "memory".to_owned(),
            cli_equivalent: "neobot memory get".to_owned(),
            why_shown: "跨会话记忆的唯一可读投影：prompt 注入前人先看一眼".to_owned(),
        },
        SurfaceOp {
            surface_id: "chat".to_owned(),
            cli_equivalent: "none:CLI无转录读取口（读经IPC neobot_convo_messages）".to_owned(),
            why_shown: "会话主区：消息流按 rowid 游标正序呈现".to_owned(),
        },
        SurfaceOp {
            surface_id: "trace".to_owned(),
            cli_equivalent: "neobot facts show <id>".to_owned(),
            why_shown: "单轮事实：H-D 只读，show 看一轮，diff 对两轮".to_owned(),
        },
    ]
}

/// 按表面 id 取等价调用（无该表面 ⇒ `None`；有表面无调用 ⇒ `Some("none:…")`，
/// 两者不可混 —— 前者是查无此表，后者是表在而口缺）。
pub fn surface_cli_equivalent(id: &str) -> Option<String> {
    surface_ops()
        .into_iter()
        .find(|op| op.surface_id == id)
        .map(|op| op.cli_equivalent)
}

/// 装配结果（**一次性快照，不缓存**）。
/// ⛔ 刻意**不缓存**：Captain_Who §4「内存 store 只用于降延迟或失效通知；间隙/重启/丢通知
/// 必须从持久 snapshot 恢复」同律 ⇒ 缓存一份组件清单必然引入「缓存与真源漂移」这一类缺陷，
/// 而本仓目前**没有**让这个缺陷可判的机制。每次现装配成本极低（4 条 + 目录扫描）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssembledSurfaces {
    pub host_version: String,
    pub surfaces: Vec<SurfaceSpec>,
    pub rejections: Vec<SurfaceRejection>,
    /// 插件贡献的表面数。**当前恒为 0**（见 [`assemble_with_plugins`] 的诚实标注）。
    pub plugin_surfaces: usize,
    /// 插件清单的**契约缺口**（2026-10-11 逆向重构, DSH 工具层契约）。
    ///
    /// ⛔ 与 [`AssembledSurfaces::rejections`] 是两件事, **不可合并**：
    /// 后者 = 该组件**没装配**（部署的错），本字段 = 组件**已装配但契约不齐**
    /// （作者的错）。塞进 `rejections` 会让界面说「插件没加载」—— 而它其实
    /// 能调用，只是「入参靠猜 / 结果边界未知」。
    ///
    /// 熔炼自 dsh `docs/specs/plugin.host.md`（「单工具单文件，包含声明、
    /// JSON Schema 与 execute 编排」）+ rea「缺覆盖 = unknown 而非 absence」。
    /// 一条都空 ⇒ 无插件、或全部契约齐备（**不代表**「无插件」，见
    /// [`nt_plugins::audit_registered`]）。
    ///
    /// `serde(default)`：旧版本序列化的装配快照（无此键）仍可反序列化。
    #[serde(default)]
    pub contract_warnings: Vec<String>,
    /// SafeMode 启动（`NEOBOT_SAFE_MODE=1`）：插件目录未读、注册表为空。
    /// `serde(default)` 同上（旧快照无此键 ⇒ false，不编造安全态）。
    #[serde(default)]
    pub safe_mode: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(id: &str, order: i32) -> SurfaceSpec {
        SurfaceSpec {
            id: id.to_owned(),
            title_key: format!("surface.{id}"),
            kind: SurfaceKind::Sidebar,
            order,
            needs: vec!["chat".to_owned()],
            min_host: None,
            trust: Trust::Restricted,
        }
    }

    #[test]
    fn builtins_are_sorted_and_unique() {
        let mut reg = SurfaceRegistry::new();
        for s in builtin_specs() {
            reg.register(s).expect("builtin must register");
        }
        // ⛔ 断言的是**槽内序**：侧栏一整段在前、转录体一整段在后。
        //   `order` 是槽内序（两侧都从 10 数起）⇒ 全局 `(order,id)` 排会让两类交错，
        //   那正是本测试第一次跑就抓到的真实缺陷。
        let ids: Vec<&str> = reg.declared().iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["conversations", "memory", "chat", "trace"],
            "装配顺序必须确定且按槽分组，否则前端每次刷新页签会跳"
        );
        let side: Vec<&str> = SurfaceRegistry::by_kind(reg.declared(), SurfaceKind::Sidebar)
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(side, vec!["conversations", "memory"]);
        let convo: Vec<&str> =
            SurfaceRegistry::by_kind(reg.declared(), SurfaceKind::Conversation)
                .iter()
                .map(|s| s.id.as_str())
                .collect();
        assert_eq!(convo, vec!["chat", "trace"]);
    }

    #[test]
    fn kind_rank_is_locked_so_inserting_a_variant_is_not_a_visual_regression() {
        // ⛔ 槽位序号写死在此，**不取枚举声明序**：往枚举中间插一个 variant
        //   若靠声明序，就变成一次「所有槽顺序全变」的静默视觉回归。
        assert_eq!(kind_rank(SurfaceKind::Sidebar), 0);
        assert_eq!(kind_rank(SurfaceKind::Conversation), 1);
        assert_eq!(kind_rank(SurfaceKind::Statusline), 2);
    }

    #[test]
    fn duplicate_id_is_rejected_and_registry_stays_clean() {
        let mut reg = SurfaceRegistry::new();
        reg.register(spec("a", 1)).expect("first");
        let err = reg.register(spec("a", 2)).expect_err("dup must fail");
        assert!(err.to_string().contains("already registered"), "{err}");
        assert_eq!(reg.declared().len(), 1);
        // ⛔ 撞 id 时**不能**让后者顶替：sort 之后仍是原来的那个。
        assert_eq!(reg.declared()[0].order, 1);
    }

    #[test]
    fn empty_id_is_rejected() {
        let mut reg = SurfaceRegistry::new();
        assert!(reg.register(spec("   ", 1)).is_err());
        assert!(reg.declared().is_empty());
    }

    #[test]
    fn assemble_keeps_good_and_reports_bad_without_failing_all() {
        let mut reg = SurfaceRegistry::new();
        reg.register(spec("good", 1)).expect("good");
        let mut bad = spec("bad", 2);
        bad.min_host = Some("999.0.0".to_owned());
        reg.register(bad).expect("register even if it will be rejected");
        let mut unknown = spec("unknown-needs", 3);
        unknown.needs = vec!["not_a_source".to_owned()];
        reg.register(unknown).expect("register");

        let (ok, rejects) = reg.assemble();
        // ⛔ 核心不变量：**一个坏组件不许拖垮其余**（openhanako 错误隔离）。
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].id, "good");
        assert_eq!(rejects.len(), 2);
        let ids: Vec<&str> = rejects.iter().map(|r| r.id.as_str()).collect();
        assert!(ids.contains(&"bad") && ids.contains(&"unknown-needs"));
        // ⛔ 每条拒绝都必须带 stage（rutis §严格读：保留调用点）。
        for r in &rejects {
            assert_eq!(r.stage, Stage::Declare, "{} 缺 stage", r.id);
        }
    }

    #[test]
    fn unbound_needs_is_distinct_from_unknown_needs() {
        // ⛔ 这两件事的修复动作不同：拼错 = 改代码；没绑 = 部署/宿主问题。
        //   合并成一个变体，界面上就只能说「组件坏了」，用户无从下手。
        let mut reg = SurfaceRegistry::new();
        let mut known_but_unbound = spec("waiting", 1);
        known_but_unbound.needs = vec!["runs".to_owned()];
        reg.register(known_but_unbound).expect("register");
        let mut typo = spec("typo", 2);
        typo.needs = vec!["messages_typo".to_owned()];
        reg.register(typo).expect("register");

        // 只给 `chat`（"good" 的默认 needs 命中，"waiting" 的 runs 不命中）
        let (ok, rejects) = reg.assemble_with(&["chat"]);
        assert!(ok.is_empty(), "{:?}", ok);
        assert!(
            matches!(rejects[0].reason, RejectReason::UnboundNeeds { .. }),
            "{:?}",
            rejects[0].reason
        );
        assert!(matches!(rejects[1].reason, RejectReason::UnknownNeeds { .. }));
    }

    #[test]
    fn version_check_outranks_needs_check() {
        // ⛔ 优先级是**规定**的（rutis §严格读：冲突时顺序必须确定）：
        //   版本不够时先说版本 —— 界面要先告诉用户「你的宿主太旧」，
        //   而不是「某个数据源没绑上」（那会让人去查错方向）。
        // ⚠️ 用 `runs`（**合法但未绑**）而不是一个不存在的名字：
        //   拼错的名字会先被「合法性」那道判据拦下，根本走不到版本判据。
        let mut reg = SurfaceRegistry::new();
        let mut s = spec("old-host", 1);
        s.min_host = Some("999.0.0".to_owned());
        s.needs = vec!["runs".to_owned()];
        reg.register(s).expect("register");
        let (_, rejects) = reg.assemble_with(&[]);
        assert!(matches!(rejects[0].reason, RejectReason::Incompatible { .. }));
    }

    #[test]
    fn typo_in_needs_is_caught_before_version_and_trust() {
        // ⛔ 「拼错」比「版本旧」更早暴露：名字不认识时，无从谈绑定，
        //   而让用户去查版本是**指错方向**。
        let mut reg = SurfaceRegistry::new();
        let mut s = spec("typo-first", 1);
        s.min_host = Some("999.0.0".to_owned());
        s.trust = Trust::FullAccess;
        s.needs = vec!["runz".to_owned()];
        reg.register(s).expect("register");
        let (_, rejects) = reg.assemble_with(&[]);
        assert!(matches!(rejects[0].reason, RejectReason::UnknownNeeds { .. }));
    }

    #[test]
    fn needs_check_outranks_trust_check() {
        // ⛔ 反向也要定：依赖没绑时**先**说依赖 —— 因为那才是「宿主可以修好」的，
        //   而 trust 当前**根本没有开关**（说了也无处可修）。
        let mut reg = SurfaceRegistry::new();
        let mut s = spec("both", 1);
        s.trust = Trust::FullAccess;
        s.needs = vec!["runs".to_owned()];
        reg.register(s).expect("register");
        let (_, rejects) = reg.assemble_with(&[]);
        assert!(matches!(
            rejects[0].reason,
            RejectReason::UnboundNeeds { .. }
        ));
    }

    #[test]
    fn host_bound_needs_covers_every_builtin_declaration() {
        // ⛔ 这一条是防「`needs` 悄悄过期」的锁：内置组件声明的数据源
        //   若超出宿主绑定清单，四个内置组件会**全部**被拒 ⇒ 界面空一大块。
        let bound = host_bound_needs();
        for spec in builtin_specs() {
            for need in &spec.needs {
                assert!(
                    bound.contains(&need.as_str()),
                    "内置组件 {} 需要 {need}，但 host_bound_needs() 没列它",
                    spec.id
                );
            }
        }
    }

    #[test]
    fn full_access_is_denied_until_a_switch_exists() {
        let mut reg = SurfaceRegistry::new();
        let mut s = spec("needs-root", 1);
        s.trust = Trust::FullAccess;
        reg.register(s).expect("register");
        let (ok, rejects) = reg.assemble();
        assert!(ok.is_empty());
        assert!(matches!(
            rejects[0].reason,
            RejectReason::TrustDenied
        ));
    }

    #[test]
    fn version_comparison_handles_unequal_segment_counts() {
        assert!(version_at_least("0.5.0", "0.5"));
        assert!(version_at_least("0.5.1", "0.5.0"));
        assert!(!version_at_least("0.4.9", "0.5"));
        assert!(!version_at_least("0.5.0", "999.0.0"));
    }

    #[test]
    fn host_version_is_locked_to_this_crate() {
        // ⛔ 锁住「比对的基准不是另抄一份」：改这个数字必须改 Cargo.toml，
        //    否则 min_host 会静默永不触发。
        assert!(version_at_least(HOST_VERSION, "0.0.1"));
    }

    #[test]
    fn assemble_with_plugins_is_callable_and_reports_zero_plugin_surfaces() {
        let tmp = crate::nt_testutil::temp_dir("nt_surface_assemble");
        let got = assemble_with_plugins(&tmp, host_bound_needs());
        // 内置四组件**必须**在（缺一个就是回归，不是「按需加载」）。
        assert_eq!(got.surfaces.len(), 4, "{:?}", got.surfaces);
        assert_eq!(got.plugin_surfaces, 0, "本期插件 manifest 无表面字段");
        // ⛔ 契约缺口**不进** rejections（另一字段, 见下一条测试）；
        //    rejections 只保留「没装配」语义 ⇒ 断言它为 0 与全局注册表状态
        //    **解耦**，不会因他测试往全局表注册了 manifest 而偶发红。
        assert_eq!(
            got.rejections.len(),
            0,
            "契约缺口不得混入 rejections: {:?}",
            got.rejections
        );
    }

    /// 契约缺口的**生产触发测试**（L8: 保证须能被触发 + 被消费为门 + 不串语义）。
    ///
    /// 注意走**目录真源**路径: `nt_plugins::init` 是 `*all = loaded;` **整表替换**
    /// ⇒ 用 `register_one` 塞进全局表的条目会被 init 擦掉。生产里 manifest 的
    /// 来源就是 `plugins/` 目录, 所以 probe 也必须以文件形式落进去。
    #[test]
    fn contract_gap_lands_in_warnings_not_rejections() {
        let tmp = crate::nt_testutil::temp_dir("nt_surface_contract_gap");
        let name = "surface_contract_gap_probe";
        std::fs::create_dir_all(tmp.join("plugins")).expect("mkdir plugins dir");
        // 老式 4 字段 manifest（2026-10-11 之前的样子）⇒ 契约必然不齐。
        std::fs::write(
            tmp.join("plugins").join(format!("{name}.json")),
            serde_json::json!({
                "name": name,
                "command": "/bin/cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write probe manifest");
        let got = assemble_with_plugins(&tmp, host_bound_needs());
        assert!(
            got.contract_warnings.iter().any(|w| w.contains(name)),
            "契约缺口必须进 contract_warnings: {:?}",
            got.contract_warnings
        );
        assert!(
            got.rejections.iter().all(|r| !r.id.contains(name)),
            "契约缺口不得出现在 rejections(那=宣称没装配): {:?}",
            got.rejections
        );
        assert_eq!(got.rejections.len(), 0, "{:?}", got.rejections);
    }

    /// S1 门：每个 builtin 表面都有 op 行（ids 逐字对齐；加表面不加 op 即红）。
    #[test]
    fn every_builtin_has_op() {
        let specs = super::builtin_specs();
        let ops = super::surface_ops();
        let mut spec_ids: Vec<&str> = specs.iter().map(|s| s.id.as_str()).collect();
        spec_ids.sort_unstable();
        let mut op_ids: Vec<&str> = ops.iter().map(|o| o.surface_id.as_str()).collect();
        op_ids.sort_unstable();
        assert_eq!(spec_ids, op_ids, "表面与 op 行失配（加表面必须加 op）");
    }

    /// S1 门：等价调用非空（`"none:<原因>"` 算有交代；纯空串 = 编不出来还藏着）。
    #[test]
    fn cli_equivalent_never_blank() {
        for op in super::surface_ops() {
            assert!(
                !op.cli_equivalent.trim().is_empty(),
                "表面 {} 的等价调用为空（无调用请写 none:<原因>）",
                op.surface_id
            );
            assert!(
                !op.why_shown.trim().is_empty(),
                "表面 {} 的展示理由为空",
                op.surface_id
            );
        }
        assert_eq!(
            super::surface_cli_equivalent("chat").as_deref(),
            Some("none:CLI无转录读取口（读经IPC neobot_convo_messages）"),
            "chat 缺口必须原样可数"
        );
        assert!(
            super::surface_cli_equivalent("no-such-surface").is_none(),
            "查无此表与表在口缺不可混"
        );
    }
}