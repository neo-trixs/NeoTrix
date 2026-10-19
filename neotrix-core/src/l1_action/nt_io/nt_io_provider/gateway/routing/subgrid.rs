use crate::l0_substrate::nt_core_cache::text_to_embedding;
use crate::l1_action::nt_core_llm::{LlmRequest, LlmResponse, LlmError};

use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::lookup_provider;
use super::super::*;

impl GatewayV2 {
    // ═══════════════════════════════════════════════════════════════════
    // SubGrid Composition (子母阵动态组合)
    // 通过组合已有 provider 节点，构建满足指定通信安全级别的小循环子网格
    // ═══════════════════════════════════════════════════════════════════

    /// 动态组合一个子网格: 从已注册 providers 中选出满足安全画像的子集
    /// `security_profile` 指定目标安全级别; `include_free_only` 限制只组合免费 provider
    pub fn compose_sub_grid(
        &self,
        name: &str,
        security_profile: CommunicationProfile,
        include_free_only: bool,
    ) -> SubGrid {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        let mut provider_names: Vec<String> = states
            .iter()
            .filter(|(_, s)| {
                let profile_ok = s
                    .category
                    .default_security_profile()
                    .meets(security_profile);
                let free_ok = !include_free_only || s.is_free;
                profile_ok && free_ok
            })
            .map(|(name, _)| name.clone())
            .collect();
        provider_names.sort();
        let grid = SubGrid::new(name.to_string(), security_profile, provider_names);
        if let Ok(mut grids) = self.sub_grids.write() {
            grids.insert(name.to_string(), grid.clone());
        }
        grid
    }

    /// 列出所有已组合的子网格
    pub fn list_sub_grids(&self) -> Vec<SubGrid> {
        match self.sub_grids.read() {
            Ok(guard) => guard.values().cloned().collect(),
            Err(e) => {
                log::warn!("[gateway] sub_grids RwLock poisoned: {}", e);
                e.into_inner().values().cloned().collect()
            }
        }
    }

    /// 根据安全画像选择最佳 provider:
    /// 优先从满足安全级别的子网格中选取可用 provider
    pub async fn select_best_for_profile(&self, required: CommunicationProfile) -> Option<String> {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        // ⚠️ 2026-10-05 修正：两级的 `max_by` 原先**只**比 `composite_score()`，
        // 无任何兜底。`states` 是 `RwLock<HashMap<String, ProviderState>>`
        // （`gateway/mod.rs`: `states: RwLock<HashMap<...>>`），默认 hasher
        // `RandomState` **每次实例化换种子** ⇒ 遍历序跨进程不同。
        // 而新建 provider 的 `ProviderState::new` 五项默认值全同
        // （success_ema 0.8 / 空 latency_window / cost 0 / breaker Closed）
        // ⇒ `composite_score()` **完全相等** ⇒ 同分时胜者由哈希序决定。
        // 危害到顶：本函数是 `complete_for_profile_detailed` 的 provider 选点，
        // 也被 `CapabilityCoordinator::coordinate` 直接调用 ⇒ 同一请求在不同进程
        // 可能路由到不同 provider（同分 provider 的可用性/配额往往不同）。
        // ⇒ 补名字兜底，与同目录 `selection.rs::select_best` 的 `.then(na.cmp(nb))`
        //   同一范式（那里已注明「D13 确定性」）；`nt_core_cache.rs::evict_semantic`
        //   的 LFU 分支是同一 bug 类的完整注释范例。
        // 注意方向: `max_by` 在并列时返回**最后一个**最大值 ⇒ 名字升序 ⇒ 胜者是
        //   字典序**最大**的那个名字 (与 `select_best` 行为一致)。
        //
        // Tier 1: 满足安全级别的免费 provider
        let best_free = states
            .iter()
            .filter(|(_, s)| {
                s.is_available()
                    && s.is_free
                    && s.category.default_security_profile().meets(required)
            })
            .max_by(|(na, a), (nb, b)| {
                a.composite_score()
                    .partial_cmp(&b.composite_score())
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| na.cmp(nb))
            })
            .map(|(name, _)| name.clone());
        if best_free.is_some() {
            return best_free;
        }
        // Tier 2: 满足安全级别的任意 provider
        states
            .iter()
            .filter(|(_, s)| {
                s.is_available() && s.category.default_security_profile().meets(required)
            })
            .max_by(|(na, a), (nb, b)| {
                a.composite_score()
                    .partial_cmp(&b.composite_score())
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| na.cmp(nb))
            })
            .map(|(name, _)| name.clone())
    }

    /// 解析默认模型名（用于交互模式初始化）。
    /// 优先返回真正匿名可用的免费模型 (llm7/codestral-latest — 实测唯一匿名可用流式端点,
    /// 见本文件 2123 行注释; api-airforce 需真 key 401, pollinations 429/402),
    /// 其次走 select_best_for_profile (免费 provider 优先)。
    pub async fn resolve_default_model(&self) -> String {
        let llm7_ok = self
            .states
            .read()
            .map(|s| s.get("llm7").map(|st| st.is_available()).unwrap_or(false))
            .unwrap_or(false);
        if llm7_ok {
            return "llm7/codestral-latest".to_string();
        }
        self.select_best_for_profile(CommunicationProfile::Open)
            .await
            .unwrap_or_else(|| "default".to_string())
    }

    /// 完整请求路由入口 — 通过满足安全画像的子网格完成一次 LLM 调用。
    /// 子母阵动态增幅的公共消费点 (R-P79 接线): 调用方声明所需安全级别，
    /// 网关自动从匹配子网格中选择 provider 并执行 complete()。
    /// 无匹配 provider 时回退到默认 select_best()，保证通信始终畅通。
    /// 记录子网格健康 (Gap 3) 并在失败时按画像降级重试 (Gap 4)。
    pub async fn complete_for_profile(
        &self,
        required: CommunicationProfile,
        request: &LlmRequest,
    ) -> Result<LlmResponse, LlmError> {
        self.complete_for_profile_detailed(required, request)
            .await
            .map(|(r, _, _)| r)
    }

    /// 与 complete_for_profile 相同, 但返回 (响应, 实际使用的画像, 实际 provider 名)。
    /// 供 CapabilityCoordinator 报告真实的降级状态 (修复 degraded 恒 false 失真)。
    pub(crate) async fn complete_for_profile_detailed(
        &self,
        required: CommunicationProfile,
        request: &LlmRequest,
    ) -> Result<(LlmResponse, CommunicationProfile, String), LlmError> {
        let start = std::time::Instant::now();
        // 缓存接入 (与 complete_with_selection 同口径): 命中直接返回, 免去
        // 子网格选择 + provider 调用整条链路 — 重复的画像内请求 (如能力协调器
        // 对同一结构化抽取的周期调用) 不再重复计费。
        let cache_key = self.prompt_cache_key(request);
        if let Ok(cache) = self.cache.lock() {
            if let Some(cached) = cache.get_exact(&request.model, &cache_key) {
                if let Ok(response) = serde_json::from_str::<LlmResponse>(&cached) {
                    return Ok((response, required, request.model.clone()));
                }
            }
        }
        // 语义回退 (与 complete_with_selection 同口径): exact miss 后按 embedding 余弦兜底。
        // F1 闸门（2026-10-19）：本路径曾**无条件**走 semantic，绕过
        // `semantic_cache_enabled` 默认关 —— 64 维字符直方图在共享系统提示下
        // 跨问题误命中；必须与 execution.rs 同口径受闸门约束。
        if self.semantic_cache_enabled {
            let embedding = text_to_embedding(&self.prompt_text(request));
            if let Ok(mut cache) = self.cache.lock() {
                if let Some(cached) = cache.get_semantic(&embedding) {
                    if let Ok(response) = serde_json::from_str::<LlmResponse>(cached) {
                        return Ok((response, required, request.model.clone()));
                    }
                }
            }
        }
        // 前缀锁定: request.model 形如 `{provider}/{model_id}` 时优先该 provider
        // (与 complete_with_selection 前缀路由一致), 避免 llm7/codestral-latest
        // 被 select_best_for_profile 路由到 composite_score 更高的 pollinations (402/404)。
        let prefix_provider: Option<String> = request
            .model
            .split('/')
            .next()
            .filter(|p| !p.is_empty())
            .filter(|p| {
                self.providers
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains_key(*p)
            })
            .map(|p| p.to_string());
        // 前缀 provider 的安全画像满足要求才锁定 (如 Open 画像可用所有 provider)
        let prefix_meets = |p: &str| {
            lookup_provider(p)
                .map(|info| info.security_profile.meets(required))
                .unwrap_or(true)
        };
        let selected = match &prefix_provider {
            Some(p) if prefix_meets(p) => Some(p.clone()),
            _ => self.select_best_for_profile(required).await,
        };
        match selected {
            Some(name) => {
                log::debug!("[gateway] complete_for_profile({:?}) → {}", required, name);
                let result: Result<LlmResponse, LlmError> = self.call_provider(&name, request).await;
                let latency = start.elapsed().as_millis() as u64;
                let success = result.is_ok();
                self.record_sub_grid_call(required, success, latency);
                if success {
                    let resp = result;
                    // 回写 exact cache (仅成功路径)
                    if let Ok(response) = &resp {
                        if let Ok(mut cache) = self.cache.lock() {
                            if let Ok(serialized) = serde_json::to_string(response) {
                                // F1 闸门：默认关时只写 exact 层；开才写 embedding 层。
                                if self.semantic_cache_enabled {
                                    cache.set_with_embedding(
                                        &request.model,
                                        &cache_key,
                                        serialized,
                                        text_to_embedding(&self.prompt_text(request)),
                                    );
                                } else {
                                    cache.set_exact(&request.model, &cache_key, serialized);
                                }
                            }
                        }
                    }
                    resp.map(|r| (r, required, name))
                } else {
                    // Gap 4: 首选 provider 失败 → 降级到更宽松画像重试
                    let err = result
                        .err()
                        .unwrap_or_else(|| LlmError::Unknown("profile call failed".into()));
                    self.degraded_retry(required, request, &err).await
                }
            }
            None => {
                log::warn!(
                    "[gateway] no provider meets {:?} — falling back to default selection",
                    required
                );
                match self.select_best().await {
                    Some(name) => {
                        let result: Result<LlmResponse, LlmError> = self.call_provider(&name, request).await;
                        result.map(|r| (r, CommunicationProfile::Open, name))
                    }
                    None => Err(LlmError::Unknown("no provider available".into())),
                }
            }
        }
    }

    /// 记录一次子网格调用 (成功/失败/延迟) 到健康状态 + nt_core_telemetry
    fn record_sub_grid_call(&self, profile: CommunicationProfile, success: bool, latency_ms: u64) {
        if let Ok(mut grids) = self.sub_grids.write() {
            // ⚠️ 2026-10-05 修正：原先是 `grids.values_mut().find(|g| g.security_profile == profile)`。
            //
            // `sub_grids` 是按**名字**键入的 `HashMap`，而筛选条件是 `security_profile`
            // ⇒ **两个不同名的子网格可以共享同一 profile**。此时 `find` 返回「哈希序里
            // 第一个」⇒ **哪张网格收到这次调用记录会跨进程漂移**。
            //
            // ⛔ 后果不是日志抖动：`record_call` 改的是**健康计数**，而
            // `_has_healthy_sub_grid` 用健康状况做**路由前置条件**
            // ⇒ 归属不同 ⇒ 健康不同 ⇒ 路由决策可能翻转。
            //
            // ⇒ 改为：在匹配项中取**名字字典序最小**者，与哈希序完全无关。
            let target = grids
                .iter()
                .filter(|(_, g)| g.security_profile == profile)
                .map(|(name, _)| name.clone())
                .min();
            if let Some(name) = target {
                if let Some(grid) = grids.get_mut(&name) {
                    grid.health.record_call(success, latency_ms);
                }
            }
        }
        // 反馈到全局遥测 (D21 外部观察): 子网格健康可见于 nt_core_telemetry
        crate::l0_substrate::nt_core_telemetry::global_telemetry().record(
            crate::l0_substrate::nt_core_telemetry::TelemetryEvent::Custom {
                name: format!("sub_grid_{:?}", profile),
                value: format!(
                    "{}:{}:{}ms",
                    if success { "ok" } else { "err" },
                    success as u8,
                    latency_ms
                ),
            },
        );
    }

    /// Gap 4: 画像动态降级 — 首选安全级别失败后, 逐步放宽到更宽松画像重试
    /// 顺序: Anonymous → Tor → Proxied → Open (保持通信畅通优先)
    /// 返回 (响应, 实际使用的画像, 实际 provider 名) — 供调用方感知真实降级。
    async fn degraded_retry(
        &self,
        required: CommunicationProfile,
        request: &LlmRequest,
        first_err: &LlmError,
    ) -> Result<(LlmResponse, CommunicationProfile, String), LlmError> {
        let degradation_chain = [
            CommunicationProfile::Anonymous,
            CommunicationProfile::Tor,
            CommunicationProfile::Proxied,
            CommunicationProfile::Open,
        ];
        for target in degradation_chain {
            // 只向更宽松的画像降级: required.meets(target) 且不同
            if target == required || !required.meets(target) {
                continue;
            }
            log::warn!(
                "[gateway] profile {:?} degraded → {:?}: {}",
                required,
                target,
                first_err
            );
            let start = std::time::Instant::now();
            match self.select_best_for_profile(target).await {
                Some(name) => {
                    let result: Result<LlmResponse, LlmError> = self.call_provider(&name, request).await;
                    let latency = start.elapsed().as_millis() as u64;
                    let success = result.is_ok();
                    self.record_sub_grid_call(target, success, latency);
                    crate::l1_action::nt_io::nt_io_provider::record_failover(
                        &format!("{:?}", required),
                        &format!("{:?}", target),
                        success,
                        &format!("{}", first_err),
                        if success { &name } else { "" },
                    );
                    if success {
                        return result.map(|r| (r, target, name));
                    }
                }
                None => continue,
            }
        }
        Err(first_err.clone())
    }

    /// 查询所有子网格的健康状态 (反馈回路可见性)
    pub fn sub_grid_health_report(&self) -> Vec<(String, SubGridHealth)> {
        self.list_sub_grids()
            .into_iter()
            .map(|g| (g.name, g.health))
            .collect()
    }

    /// 检查满足指定画像的子网格中是否有健康可用的 (Gap 4 前置判断)
    pub(crate) fn _has_healthy_sub_grid(&self, required: CommunicationProfile) -> bool {
        self.sub_grids_meeting(required).iter().any(|grid_name| {
            self.sub_grid_health_report()
                .iter()
                .any(|(name, health)| name == grid_name && health.is_healthy())
        })
    }

    /// 返回当前已组成的子网格中满足给定安全级别的网格名称
    pub fn sub_grids_meeting(&self, required: CommunicationProfile) -> Vec<String> {
        self.list_sub_grids()
            .into_iter()
            .filter(|sg| sg.security_profile.meets(required))
            .map(|sg| sg.name)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最小 mock provider — 只为把名字塞进 `states`, 本测试不发生任何 LLM 调用。
    struct TieMock;

    #[async_trait::async_trait]
    impl crate::l1_action::nt_core_llm::LlmProvider for TieMock {
        fn set_proxy(&mut self, _proxy_url: &str) {}
        fn data_trust(&self) -> crate::l1_action::nt_core_llm::DataTrust {
            crate::l1_action::nt_core_llm::DataTrust::Trusted
        }
        async fn complete_raw(
            &self,
            _request: &LlmRequest,
        ) -> Result<LlmResponse, LlmError> {
            Err(LlmError::Unknown("tie-mock never called".into()))
        }
        async fn stream_complete_raw(
            &self,
            _request: &LlmRequest,
        ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
            Err(LlmError::Unknown("tie-mock never called".into()))
        }
    }

    /// `select_best_for_profile` 同分兜底确定性 (D13 确定性)。
    ///
    /// 构造**全并列**场景: N 个 provider 全部 `ProviderState::new(true, Cloud)`
    /// ⇒ `composite_score()` 五项输入逐位相同 (success_ema 0.8 / 空延迟窗口 /
    /// cost 0 / breaker Closed / Cloud boost 0) ⇒ 分数**完全相等**。
    /// 每个 `GatewayV2::new()` 新建一个 `HashMap` ⇒ `RandomState` 换种子 ⇒
    /// 遍历序逐轮不同 ⇒ 无名字兜底时胜者会漂移。
    /// 期望: 每一轮都选字典序最大的名字 (max_by 并列取最后一个最大值)。
    #[tokio::test]
    async fn select_best_for_profile_tie_is_name_deterministic() {
        const N: usize = 8;
        const ROUNDS: usize = 16;
        for round in 0..ROUNDS {
            let gw = GatewayV2::new();
            for i in 0..N {
                gw.register_provider_with_category(
                    &format!("tie-{:02}", i),
                    std::sync::Arc::new(TieMock),
                    true,
                    ProviderCategory::Cloud,
                );
            }
            // 前提: 全并列 — 断言分数确实逐位相等, 否则本测试就测不到兜底。
            let scores: Vec<f64> = gw
                .states
                .read()
                .map(|s| s.values().map(|st| st.composite_score()).collect())
                .unwrap_or_default();
            assert_eq!(scores.len(), N, "round {}: provider 未全部注册", round);
            let mut tied = true;
            let mut prev: Option<f64> = None;
            for s in &scores {
                if let Some(p) = prev {
                    if p.to_bits() != s.to_bits() {
                        tied = false;
                    }
                }
                prev = Some(*s);
            }
            assert!(tied, "round {}: 分数本应全并列, 实得 {:?}", round, scores);
            let picked = gw.select_best_for_profile(CommunicationProfile::Open).await;
            assert_eq!(
                picked,
                Some(format!("tie-{:02}", N - 1)),
                "round {}: 同分兜底选出的 provider 不确定 (遍历序泄漏)",
                round
            );
        }
    }
}