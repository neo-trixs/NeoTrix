//! `nt_routing` — 路由组（Magpie-style `group/<name>`）：把同池多端点收成
//! 一个逻辑成员，`order`/`rotate`/`usage` 三档挑选 + 可重试失败自动 failover。
//!
//! 接线面：`neobot run --provider <name>` 先按**路由组名**解析，命中则走
//! [`RoutingEngine`]；否则按普通 provider 解析。组内成员是 `providers` 表里
//! 的 provider 名；不新增平行引擎，`HttpEngine` 原样透传各自的 key_env。
//!
//! 失败分类复用 `nt_error::classify_engine_failure`：仅 `Transport`/`RateLimit`
//! 触发 failover；`Authentication`/`ContextOverflow`/`ResumeNotFound`/`Unknown`
//! 立即上报（换账号/改模型才是正解，重试无意义）。

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::nt_engine::{EngineAdapter, EngineTurn};
use crate::nt_error::{NtBotError, classify_engine_failure};
use crate::nt_types::TranscriptItem;

/// 挑选模式（对齐 Magpie routing group 的 order/rotate/usage 三档）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteMode {
    /// 按成员顺序，第一个可服务者即用（廉价优先/主备）。
    Order,
    /// 每轮起点轮询（均摊账号压力）。
    Rotate,
    /// 已用次数最少者优先。
    Usage,
    /// 额度感知：按每日剩余额度排序 —— 已声明上限且剩余最多者优先，
    /// 未声明上限次之，已耗尽排最后。额度来自 `QuotaWindow`/`QuotaLimit`
    /// 快照（构造期装入，`set_quota_remaining`）。
    Quota,
}

impl RouteMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Order => "order",
            Self::Rotate => "rotate",
            Self::Usage => "usage",
            Self::Quota => "quota",
        }
    }
    pub fn parse(s: &str) -> Result<Self, NtBotError> {
        match s.trim().to_ascii_lowercase().as_str() {
            "order" => Ok(Self::Order),
            "rotate" => Ok(Self::Rotate),
            "usage" => Ok(Self::Usage),
            "quota" => Ok(Self::Quota),
            other => Err(NtBotError::Invalid(format!(
                "unknown route mode '{other}' (order|rotate|usage|quota)"
            ))),
        }
    }
}

/// 路由组行（`route_groups` 表 1:1）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RouteGroup {
    pub name: String,
    /// 成员 provider 名（顺序即 order 模式的尝试顺序）。
    pub members: Vec<String>,
    /// order | rotate | usage | quota。
    pub mode: String,
    pub enabled: bool,
}

/// 路由组成员：provider 名 + 已构建引擎。
pub struct RouteMember {
    pub provider: String,
    pub engine: Box<dyn EngineAdapter>,
    /// 该成员对应 key 的环境变量名（来自 providers.key_env）。
    /// 用于把 QuotaWindow/QuotaLimit（按 key_env 维度）映射到路由成员。
    pub key_env: String,
}

/// 组行为：按模式排引擎顺序，逐个尝试直到成功或遇到不可重试错误。
pub struct RoutingEngine {
    name: String,
    members: Vec<RouteMember>,
    mode: RouteMode,
    rotation: AtomicUsize,
    use_counts: Vec<AtomicUsize>,
    /// 成员上次失败的 unix 秒（0=从未失败）；失败只写这里，不攒计数。
    fail_last: Vec<AtomicUsize>,
    /// 各成员每日剩余额度（tokens_in 口径）：
    /// `Some(r)` = 已声明上限且可推算（`r` 可为负=已耗尽）；
    /// `None` = 未声明上限，视为「未知可用」。
    quota_remaining: Vec<Option<i64>>,
}

impl RoutingEngine {
    pub fn new(name: &str, mode: RouteMode, members: Vec<RouteMember>) -> Result<Self, NtBotError> {
        if members.is_empty() {
            return Err(NtBotError::Invalid(format!(
                "route group '{name}' has no enabled members"
            )));
        }
        Ok(Self {
            name: name.to_owned(),
            use_counts: members.iter().map(|_| AtomicUsize::new(0)).collect(),
            fail_last: members.iter().map(|_| AtomicUsize::new(0)).collect(),
            quota_remaining: members.iter().map(|_| None).collect(),
            members,
            mode,
            rotation: AtomicUsize::new(0),
        })
    }

    /// 设定各成员的每日剩余额度（构造期快照，与 quota 快照法口径一致）。
    pub fn set_quota_remaining(&mut self, remaining: Vec<Option<i64>>) {
        if remaining.len() == self.members.len() {
            self.quota_remaining = remaining;
        }
    }

    pub fn group_name(&self) -> &str {
        &self.name
    }

    /// 当前模式下的尝试顺序（rotate 每轮递增起点；usage 按成功次数升序）。
    fn attempt_order(&self) -> Vec<usize> {
        let n = self.members.len();
        match self.mode {
            RouteMode::Order => (0..n).collect(),
            RouteMode::Rotate => {
                let start = self.rotation.fetch_add(1, Ordering::Relaxed) % n;
                (0..n).map(|i| (start + i) % n).collect()
            }
            RouteMode::Usage => {
                let mut idx: Vec<usize> = (0..n).collect();
                idx.sort_by_key(|&i| self.use_counts[i].load(Ordering::Relaxed));
                idx
            }
            RouteMode::Quota => {
                // 额度优先级三桶：已声明且剩余>0（多→少）→ 未声明上限 → 已耗尽。
                let n = self.members.len();
                let mut available: Vec<(usize, i64)> = Vec::new();
                let mut unknown: Vec<usize> = Vec::new();
                let mut exhausted: Vec<usize> = Vec::new();
                for i in 0..n {
                    match self.quota_remaining[i] {
                        Some(r) if r > 0 => available.push((i, r)),
                        Some(_) => exhausted.push(i),
                        None => unknown.push(i),
                    }
                }
                available.sort_by_key(|&(_, r)| std::cmp::Reverse(r));
                available
                    .into_iter()
                    .map(|(i, _)| i)
                    .chain(unknown)
                    .chain(exhausted)
                    // 未设定任何快照时（全默认 None）保持成员原顺序。
                    .collect()
            }
        }
    }

    fn record_fail(&self, idx: usize) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as usize)
            .unwrap_or(0);
        self.fail_last[idx].store(now, Ordering::Relaxed);
    }

    fn record_success(&self, idx: usize) {
        self.use_counts[idx].fetch_add(1, Ordering::Relaxed);
    }

    /// 塑形请求沿用与 `run_turn_with_history` **完全相同**的 failover/计量顺序 ——
    /// 两套顺序若分叉，同一次故障会记到不同成员身上，账本就不可信了。
    ///
    /// ⛔ 这条路径是**真机验证逼出来的**：路由组把引擎包进 `RoutingEngine`，
    ///   trait 新方法默认落到「不支持」，于是带 `tools` 的请求一律 400
    ///   `caller_tools_unsupported`，而组里明明是支持 tools 的 `HttpEngine`。
    ///   单测直接构造 `HttpEngine` 时看不见这层包装。
    fn run_turn_with_history_shaped_inner(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
    ) -> Result<EngineTurn, NtBotError> {
        let mut last = None;
        for idx in self.attempt_order() {
            match self.members[idx].engine.run_turn_shaped(prompt, history, shape) {
                Ok(turn) => {
                    self.record_success(idx);
                    return Ok(turn);
                }
                Err(err) if is_failoverable(&err) => {
                    self.record_fail(idx);
                    last = Some(err)
                }
                Err(err) => return Err(err),
            }
        }
        Err(last.unwrap_or_else(|| NtBotError::Engine {
            engine: "route".to_owned(),
            reason: "no members".to_owned(),
        }))
    }
}

fn is_failoverable(err: &NtBotError) -> bool {
    classify_engine_failure(&err.to_string()).is_retryable()
}

impl EngineAdapter for RoutingEngine {
    fn engine_id(&self) -> &str {
        "route"
    }

    fn model_name(&self) -> &str {
        self.members
            .first()
            .map(|m| m.engine.model_name())
            .unwrap_or("")
    }

    fn vision_capable(&self) -> bool {
        // 诚实披露：仅当首选成员支持视觉时才宣称（换成员后可能不支持）。
        self.members
            .first()
            .map(|m| m.engine.vision_capable())
            .unwrap_or(false)
    }

    /// ⭐ 与 `vision_capable` 同一判据：仅当**首选成员**支持调用方 tools 时才宣称。
    ///
    /// ⛔ 不下沉的后果是真机可见的：带 `tools` 的请求被网关 400 掉，
    ///    而组里装的就是支持 tools 的 `HttpEngine` —— 用户只会看到「nth 不支持工具」。
    fn honors_caller_tools(&self) -> bool {
        self.members
            .first()
            .map(|m| m.engine.honors_caller_tools())
            .unwrap_or(false)
    }

    /// 塑形必须**下沉到真正跑的那个成员**，否则 system/tools 只停在包装器上。
    fn run_turn_shaped(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
    ) -> Result<EngineTurn, NtBotError> {
        self.run_turn_with_history_shaped_inner(prompt, history, shape)
    }

    /// ⛔ 路由组**不**支持塑形流式：failover 判定依赖「一次调用整体成败」，而流式
    ///    一旦开始就已对调用方吐出增量，中途换成员会产出拼接错乱的输出。
    ///    与其半支持（下游以为在流式、实则拿不到），不如显式报不支持。
    fn run_turn_stream_shaped(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<EngineTurn, NtBotError> {
        // ⭐ 与 `run_turn_stream` **逐字同构**：只有「还没吐出任何增量」时才可换成员，
        //   一旦吐过就锁定该成员（换过去会把两段内容拼在一起，输出错乱且无法回退）。
        //
        // ⚠️ 我先前把本方法写成「一律拒绝」，理由是「failover 依赖整次成败」——
        //    ⛔ 那个理由是错的：`run_turn_stream` 早就有 `produced` 标志解决了这个问题。
        //    而「一律拒绝」是**真会打断使用**的：DSH/pi-ai 默认就发 `stream: true`，
        //    模型挂在路由组上时对话会直接报错。
        let mut last = None;
        for idx in self.attempt_order() {
            let mut produced = false;
            let mut forward = |delta: &str| {
                produced = true;
                on_delta(delta);
            };
            match self.members[idx]
                .engine
                .run_turn_stream_shaped(prompt, history, shape, &mut forward)
            {
                Ok(turn) => {
                    self.record_success(idx);
                    return Ok(turn);
                }
                Err(err) if !produced && is_failoverable(&err) => {
                    self.record_fail(idx);
                    last = Some(err)
                }
                Err(err) => return Err(err),
            }
        }
        Err(last.unwrap_or_else(|| NtBotError::Engine {
            engine: "route".to_owned(),
            reason: "no members".to_owned(),
        }))
    }

    fn probe(&self) -> Result<String, NtBotError> {
        let mut last = None;
        for idx in self.attempt_order() {
            match self.members[idx].engine.probe() {
                Ok(msg) => return Ok(format!("{} -> {}", self.members[idx].provider, msg)),
                Err(err) => last = Some(err),
            }
        }
        Err(last.unwrap_or_else(|| {
            NtBotError::Engine {
                engine: "route".to_owned(),
                reason: "no members".to_owned(),
            }
        }))
    }

    fn run_turn(&self, prompt: &str, inbox: &[String]) -> Result<EngineTurn, NtBotError> {
        let mut last = None;
        for idx in self.attempt_order() {
            match self.members[idx].engine.run_turn(prompt, inbox) {
                Ok(turn) => {
                    self.record_success(idx);
                    return Ok(turn);
                }
                Err(err) if is_failoverable(&err) => {
                    self.record_fail(idx);
                    last = Some(err)
                }
                Err(err) => return Err(err),
            }
        }
        Err(last.unwrap_or_else(|| NtBotError::Engine {
            engine: "route".to_owned(),
            reason: "no members".to_owned(),
        }))
    }

    fn run_turn_with_history(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
    ) -> Result<EngineTurn, NtBotError> {
        let mut last = None;
        for idx in self.attempt_order() {
            match self.members[idx]
                .engine
                .run_turn_with_history(prompt, history)
            {
                Ok(turn) => {
                    self.record_success(idx);
                    return Ok(turn);
                }
                Err(err) if is_failoverable(&err) => {
                    self.record_fail(idx);
                    last = Some(err)
                }
                Err(err) => return Err(err),
            }
        }
        Err(last.unwrap_or_else(|| NtBotError::Engine {
            engine: "route".to_owned(),
            reason: "no members".to_owned(),
        }))
    }

    fn run_turn_stream(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<EngineTurn, NtBotError> {
        let mut last = None;
        for idx in self.attempt_order() {
            let mut produced = false;
            let mut forward = |delta: &str| {
                produced = true;
                on_delta(delta);
            };
            match self.members[idx]
                .engine
                .run_turn_stream(prompt, history, &mut forward)
            {
                Ok(turn) => {
                    self.record_success(idx);
                    return Ok(turn);
                }
                // 已吐过增量就不能再 failover（会重复内容）；无增量才可换成员。
                Err(err) if !produced && is_failoverable(&err) => {
                    self.record_fail(idx);
                    last = Some(err)
                }
                Err(err) => return Err(err),
            }
        }
        Err(last.unwrap_or_else(|| NtBotError::Engine {
            engine: "route".to_owned(),
            reason: "no members".to_owned(),
        }))
    }
}

/// `--provider <name>` 的统一解析：先路由组，再 provider；都不在返回 `None`。
pub fn build_engine_by_name(
    store: &crate::NeobotStore,
    name: &str,
    model_override: Option<&str>,
    memory: Option<String>,
) -> Result<Option<Box<dyn EngineAdapter>>, NtBotError> {
    if let Some(group) = store.get_route_group(name)? {
        if !group.enabled {
            return Err(NtBotError::Store(format!("route group '{name}' is off")));
        }
        let mode = RouteMode::parse(&group.mode)?;
        let mut members = Vec::new();
        for member_name in &group.members {
            let provider = store.get_provider(member_name)?.ok_or_else(|| {
                NtBotError::Store(format!(
                    "route group '{name}' member '{member_name}' has no such provider"
                ))
            })?;
            if !provider.enabled {
                continue; // 跳过禁用成员（主成员在最后一个也能继续）
            }
            let engine = provider.http_engine(model_override)?.with_memory_context(memory.clone());
            members.push(RouteMember {
                provider: member_name.clone(),
                engine: Box::new(engine),
                key_env: provider.key_env.clone(),
            });
        }
        if members.is_empty() {
            return Err(NtBotError::Store(format!(
                "route group '{name}' has no enabled members"
            )));
        }
        let mut engine_builder = RoutingEngine::new(name, mode, members)?;
        if matches!(mode, RouteMode::Quota) {
            let windows = store.list_quota_windows(Some("daily")).unwrap_or_default();
            let limits = store.list_quota_limits().unwrap_or_default();
            let remaining: Vec<Option<i64>> = engine_builder
                .members
                .iter()
                .map(|m| {
                    let used: i64 = windows
                        .iter()
                        .filter(|w| w.key_env == m.key_env)
                        .map(|w| w.tokens_in)
                        .sum();
                    limits
                        .iter()
                        .find(|l| l.key_env == m.key_env && l.window_kind == "daily")
                        .and_then(|l| l.limit_in)
                        .map(|limit| limit - used)
                })
                .collect();
            engine_builder.set_quota_remaining(remaining);
        }
        return Ok(Some(Box::new(engine_builder)));
    }
    match store.get_provider(name)? {
        Some(provider) => {
            if !provider.enabled {
                return Err(NtBotError::Store(format!("provider '{name}' is off")));
            }
            let engine = provider.http_engine(model_override)?.with_memory_context(memory);
            Ok(Some(Box::new(engine)))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubEngine {
        model: &'static str,
        fail_with: Option<String>,
        calls: AtomicUsize,
    }

    /// 可控流式行为的桩：正常滴若干增量 / 滴一下就炸 / 一个增量都没滴就炸。
    struct StreamStub {
        mode: &'static str,
        chunks: Vec<&'static str>,
    }
    impl StreamStub {
        fn chunks(chunks: Vec<&'static str>) -> Self { Self { mode: "ok", chunks } }
        fn drip_then_fail(text: &'static str) -> Self { Self { mode: "drip", chunks: vec![text] } }
        fn fail_before_any_delta() -> Self { Self { mode: "fail", chunks: Vec::new() } }
    }
    impl StreamStub {
        fn shaped_turn(&self, prompt: &str, shape: &crate::nt_engine::CallerShape) -> EngineTurn {
            EngineTurn {
                assistant_text: format!(
                    "shaped:{prompt}|tools={}|system={}",
                    shape.tools.as_ref().map(|t| t.len()).unwrap_or(0),
                    shape.system.as_deref().unwrap_or("")
                ),
                status: crate::nt_types::TurnStatus::Done,
                tool_calls: Vec::new(),
                usage: None,
                side_effects: Vec::new(),
            }
        }
    }
    impl EngineAdapter for StreamStub {
        fn engine_id(&self) -> &str { "stream-stub" }
        fn probe(&self) -> Result<String, NtBotError> { Ok("stream-stub ready".to_owned()) }
        fn honors_caller_tools(&self) -> bool { true }
        fn run_turn(&self, prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
            Ok(self.shaped_turn(prompt, &crate::nt_engine::CallerShape::default()))
        }
        fn run_turn_shaped(
            &self,
            prompt: &str,
            _history: &[TranscriptItem],
            shape: &crate::nt_engine::CallerShape,
        ) -> Result<EngineTurn, NtBotError> {
            Ok(self.shaped_turn(prompt, shape))
        }
        fn run_turn_stream_shaped(
            &self,
            prompt: &str,
            _history: &[TranscriptItem],
            shape: &crate::nt_engine::CallerShape,
            on_delta: &mut dyn FnMut(&str),
        ) -> Result<EngineTurn, NtBotError> {
            match self.mode {
                // 一个增量都没吐就炸 ⇒ 允许调用方换成员重试。
                "fail" => Err(NtBotError::Engine {
                    engine: "stream-stub".to_owned(),
                    reason: "transport error: connection refused".to_owned(),
                }),
                // 先滴后炸 ⇒ 已经吐过，调用方**不得**换成员。
                "drip" => {
                    for c in &self.chunks { on_delta(c); }
                    Err(NtBotError::Engine {
                        engine: "stream-stub".to_owned(),
                        reason: "transport error: connection reset mid-stream".to_owned(),
                    })
                }
                _ => {
                    for c in &self.chunks { on_delta(c); }
                    Ok(self.shaped_turn(prompt, shape))
                }
            }
        }
    }

    impl StubEngine {
        fn ok(model: &'static str) -> Self {
            Self {
                model,
                fail_with: None,
                calls: AtomicUsize::new(0),
            }
        }
        fn failing(model: &'static str, diagnostic: &str) -> Self {
            Self {
                model,
                fail_with: Some(diagnostic.to_owned()),
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl EngineAdapter for StubEngine {
        fn engine_id(&self) -> &str {
            "stub"
        }
        fn model_name(&self) -> &str {
            self.model
        }
        fn probe(&self) -> Result<String, NtBotError> {
            Ok("stub ready".to_owned())
        }
        /// 记录是否真的收到了塑形（system/tools），供下沉断言用。
        fn run_turn(&self, _prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            match &self.fail_with {
                Some(reason) => Err(NtBotError::Engine {
                    engine: "stub".to_owned(),
                    reason: reason.clone(),
                }),
                None => Ok(EngineTurn {
                    assistant_text: format!("from {}", self.model),
                    status: crate::nt_types::TurnStatus::Done,
                    tool_calls: Vec::new(),
                    usage: None,
                    side_effects: Vec::new(),
                }),
            }
        }

        fn honors_caller_tools(&self) -> bool {
            true
        }

        /// 把收到的塑形原样回显，便于断言「包装器确实把塑形透传下去了」。
        fn run_turn_shaped(
            &self,
            prompt: &str,
            _history: &[TranscriptItem],
            shape: &crate::nt_engine::CallerShape,
        ) -> Result<EngineTurn, NtBotError> {
            Ok(EngineTurn {
                assistant_text: format!(
                    "shaped:{}|tools={}|system={}",
                    prompt,
                    shape.tools.as_ref().map(|t| t.len()).unwrap_or(0),
                    shape.system.as_deref().unwrap_or("")
                ),
                status: crate::nt_types::TurnStatus::Done,
                tool_calls: Vec::new(),
                usage: None,
                side_effects: Vec::new(),
            })
        }
    }

    fn member(name: &str, engine: StubEngine) -> RouteMember {
        RouteMember {
            provider: name.to_owned(),
            engine: Box::new(engine),
            key_env: String::new(),
        }
    }

    fn stream_member(name: &str, engine: StreamStub) -> RouteMember {
        RouteMember {
            provider: name.to_owned(),
            engine: Box::new(engine),
            key_env: String::new(),
        }
    }

    /// ⭐ 真机回归（2026-10-12）：路由组**必须**把塑形下沉给成员。
    ///
    /// 这条断言是**真机跑出来的**：网关上带 `tools` 的请求被 400 掉，
    /// 而组里装的就是支持 tools 的引擎 —— 因为 `RoutingEngine` 没实现
    /// `honors_caller_tools`，落到 trait 默认的 `false`。
    /// 单测直接构造 `HttpEngine` 时看不见这层包装。
    #[test]
    fn 路由组把honors_caller_tools下沉给成员() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![member("a", StubEngine::ok("stub"))],
        )
        .expect("engine");
        assert!(
            e.honors_caller_tools(),
            "成员支持调用方 tools 时，路由组必须如实上报，否则网关一律 400"
        );
    }

    /// 塑形必须真下沉：system/tools 只停在包装器上等于又一次静默失效。
    #[test]
    fn 路由组把塑形下沉给成员() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![member("a", StubEngine::ok("stub"))],
        )
        .expect("engine");
        let shape = crate::nt_engine::CallerShape {
            system: Some("DSH_SYS".to_owned()),
            tools: Some(vec![serde_json::json!({"type": "function"})]),
        };
        let turn = e
            .run_turn_shaped("Q", &[], &shape)
            .expect("塑形请求应被成员处理");
        assert_eq!(turn.assistant_text, "shaped:Q|tools=1|system=DSH_SYS");
    }

    /// ⭐ 塑形流式必须**能用**——DSH/pi-ai 默认就发 `stream: true`，
    /// 若这里一律拒绝，模型挂在路由组上时 DSH 的对话会直接报错。
    /// （我先前正是这么写的，理由还是错的；真机接线时才暴露出来。）
    #[test]
    fn 路由组支持塑形流式并把塑形下沉() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![stream_member("a", StreamStub::chunks(vec!["delta-1", "delta-2"]))],
        )
        .expect("engine");
        let shape = crate::nt_engine::CallerShape {
            system: Some("DSH_SYS".to_owned()),
            tools: Some(vec![serde_json::json!({"type": "function"})]),
        };
        let mut seen: Vec<String> = Vec::new();
        let turn = {
            let mut sink = |d: &str| seen.push(d.to_owned());
            e.run_turn_stream_shaped("Q", &[], &shape, &mut sink)
                .expect("塑形流式应被成员处理")
        };
        assert_eq!(seen, vec!["delta-1", "delta-2"], "增量必须逐个透传");
        assert_eq!(
            turn.assistant_text,
            "shaped:Q|tools=1|system=DSH_SYS",
            "塑形必须真的下沉到成员"
        );
    }

    /// ⛔ 已吐过增量就**不得** failover —— 否则两段内容会被拼在一起，输出错乱。
    #[test]
    fn 路由组在吐过增量后不failover() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![
                stream_member("a", StreamStub::drip_then_fail("partial")),
                stream_member("b", StreamStub::chunks(vec!["from-b"])),
            ],
        )
        .expect("engine");
        let mut seen: Vec<String> = Vec::new();
        let err = {
            let mut sink = |d: &str| seen.push(d.to_owned());
            e.run_turn_stream_shaped("Q", &[], &crate::nt_engine::CallerShape::default(), &mut sink)
        }
        .expect_err("吐过增量后失败必须如实报错，不能换成员重来");
        assert_eq!(seen, vec!["partial"], "只应看到 a 的那段增量");
        assert!(!seen.iter().any(|d| d == "from-b"), "⛔ 绝不能混入 b 的内容");
        assert!(!err.to_string().is_empty(), "必须带错误说明");
    }

    /// ⛔ 反过来：**还没吐过**增量时仍可 failover（与 `run_turn_stream` 同规则）。
    #[test]
    fn 路由组在未吐增量时可failover() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![
                stream_member("a", StreamStub::fail_before_any_delta()),
                stream_member("b", StreamStub::chunks(vec!["from-b"])),
            ],
        )
        .expect("engine");
        let mut seen: Vec<String> = Vec::new();
        let turn = {
            let mut sink = |d: &str| seen.push(d.to_owned());
            e.run_turn_stream_shaped("Q", &[], &crate::nt_engine::CallerShape::default(), &mut sink)
                .expect("a 尚未吐增量即可换到 b")
        };
        assert_eq!(seen, vec!["from-b"], "增量必须来自 b");
        // b 也是塑形桩：断言拿到的是 **b 处理的结果**（而非 a 的报错）。
        assert_eq!(
            turn.assistant_text, "shaped:Q|tools=0|system=",
            "必须是 b 的塑形结果"
        );
    }

    #[test]
    fn quota_prefers_remaining_most_then_unknown_then_exhausted() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Quota,
            vec![
                member("a", StubEngine::ok("stub")),
                member("b", StubEngine::ok("stub")),
                member("c", StubEngine::ok("stub")),
            ],
        )
        .expect("new");
        let mut e = e;
        e.set_quota_remaining(vec![Some(0), None, Some(1000)]);
        let order = e.attempt_order();
        // a=已耗尽, b=未声明, c=剩1000 → 期望顺序 [c, b, a]
        assert_eq!(order, vec![2, 1, 0]);
    }

    #[test]
    fn quota_without_snapshot_keeps_member_order() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Quota,
            vec![
                member("a", StubEngine::ok("stub")),
                member("b", StubEngine::ok("stub")),
            ],
        )
        .expect("new");
        assert_eq!(e.attempt_order(), vec![0, 1]);
    }

    #[test]
    fn quota_exhausted_members_sorts_last_within_bucket() {
        let e = RoutingEngine::new(
            "g",
            RouteMode::Quota,
            vec![
                member("a", StubEngine::ok("stub")),
                member("b", StubEngine::ok("stub")),
            ],
        )
        .expect("new");
        let mut e = e;
        e.set_quota_remaining(vec![Some(-5), Some(500)]);
        assert_eq!(e.attempt_order(), vec![1, 0]);
    }

    #[test]
    fn order_fails_over_on_transport_error() {
        let engine = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![
                member(
                    "a",
                    StubEngine::failing("m1", "transport error: connection refused"),
                ),
                member("b", StubEngine::ok("m2")),
            ],
        )
        .expect("build");
        let turn = engine.run_turn("hi", &[]).expect("failover succeeded");
        assert_eq!(turn.assistant_text, "from m2");
    }

    #[test]
    fn authentication_error_does_not_failover() {
        let engine = RoutingEngine::new(
            "g",
            RouteMode::Order,
            vec![
                member("a", StubEngine::failing("m1", "authentication failed")),
                member("b", StubEngine::ok("m2")),
            ],
        )
        .expect("build");
        assert!(engine.run_turn("hi", &[]).is_err());
    }

    #[test]
    fn rotate_spreads_across_members() {
        let engine = RoutingEngine::new(
            "g",
            RouteMode::Rotate,
            vec![member("a", StubEngine::ok("m1")), member("b", StubEngine::ok("m2"))],
        )
        .expect("build");
        let first = engine.run_turn("hi", &[]).expect("ok").assistant_text;
        let second = engine.run_turn("hi", &[]).expect("ok").assistant_text;
        assert_ne!(first, second);
    }

    #[test]
    fn usage_prefers_least_used_member() {
        let engine = RoutingEngine::new(
            "g",
            RouteMode::Usage,
            vec![member("a", StubEngine::ok("m1")), member("b", StubEngine::ok("m2"))],
        )
        .expect("build");
        let first = engine.run_turn("hi", &[]).expect("ok").assistant_text;
        let second = engine.run_turn("hi", &[]).expect("ok").assistant_text;
        assert_ne!(first, second);
    }

    #[test]
    fn empty_group_rejected() {
        assert!(RoutingEngine::new("g", RouteMode::Order, vec![]).is_err());
    }

    #[test]
    fn mode_parse_roundtrip() {
        assert_eq!(RouteMode::parse("order").expect("ok"), RouteMode::Order);
        assert_eq!(RouteMode::parse("ROTATE").expect("ok"), RouteMode::Rotate);
        assert!(RouteMode::parse("smart").is_err());
    }
}
