use super::super::super::memory::ReasoningMemory;
use super::super::super::self_iterating::{BrainSnapshot, SelfIteratingBrain};
use super::super::nt_commit_gate::EvidenceToken;
use super::super::tracker::GoalTracker;
use super::super::types::{GoalIterationRecord, GoalState};
// use crate::l5_cognition::nt_mind::KnowledgeSource;
use super::core::truncate;
use super::core::GoalLoop;
use crate::l2_perception::nt_core_knowledge::{KnowledgeProvider, TaskType};
use crate::l2_perception::nt_world::nt_world_model::TaskType as WorldTaskType;

/// 单次迭代的估算成本 (USD)。模拟环境无真实 LLM token 计量,
/// 故以固定估算值 + 实际吸收工作量加权, 避免纯魔法数字。
const COST_PER_ITERATION_USD: f64 = 0.002;
const TOKENS_PER_ITERATION: u64 = 5000;
/// 每次吸收额外计入的 token 估算 (反映实际工作量)。
const TOKENS_PER_ABSORB: u64 = 800;

impl GoalLoop {
    pub fn auto_goal_candidates(brain: &SelfIteratingBrain, count: usize) -> Vec<String> {
        let mut candidates = Vec::new();
        let base = Self::auto_goal_generate(brain);
        candidates.push(base);

        if count > 1 {
            let cap_sum: f64 = brain.brain.capability.arr().iter().sum();
            let mem_count = brain.reasoning_bank.memories().len();

            candidates.push(format!(
                "explore new knowledge domains to expand capability beyond {:.2}",
                cap_sum
            ));

            if mem_count > 20 {
                candidates.push(format!(
                    "consolidate {} memories into reusable principles",
                    mem_count
                ));
            } else {
                candidates
                    .push("gather new experiences and store as reasoning memories".to_string());
            }

            if count > 3 && brain.iteration > 100 {
                candidates.push(format!(
                    "optimize self-iteration loop at iteration #{}",
                    brain.iteration
                ));
            }
        }
        candidates
    }

    pub fn pursue_iteration(&mut self, brain: &mut SelfIteratingBrain) -> bool {
        let (desc, is_complex, exhausted, is_terminal) = match self.active_goal.as_ref() {
            Some(t) => {
                let desc = t.description.clone();
                let complex = self._is_complex_goal(&desc);
                let exhausted = t.budget_exhausted();
                let terminal = t.state.is_terminal() || t.state == GoalState::Paused;
                (desc, complex, exhausted, terminal)
            }
            None => return false,
        };

        if is_terminal {
            return false;
        }

        if let Some(state) = exhausted {
            if let Some(tracker) = self.active_goal.as_mut() {
                tracker.state = state;
            }
            return false;
        }

        if !self.rate_limiter.allow_call() {
            println!("[goal-loop] rate limit reached, skipping iteration");
            return true;
        }

        // E1.2: ValueGate 价值裁决 — 目标迭代前检查（非阻断式，log-and-pass）
        {
            let bridge = crate::l5_cognition::nt_core::capability::consciousness_bridge::bridge();
            if let crate::l5_cognition::nt_core::capability::consciousness_bridge::QuickVerdict::Warn(msg) = bridge.pre_tick_check(0) {
                log::warn!("[goal-loop] value warning during pursue: {}", msg);
                // 不阻断执行，但记录告警供审计
            }
        }

        // ── 提交门 · 前置：快照 + 证据水位 ──────────────────────────────
        // 机制来源 reef（Serve→Observe→Grow→**Commit**）。此前本函数**从不回滚**：
        // `brain.iterate(..)` 就地改写大脑，评分倒退时只把 `stalled_count` 加一，
        // 倒退的状态照样留在系统里。SEAL 路径已有 champion/challenger + `delivery_promise`
        // 反「表面提升」门，目标循环这条路此前没有对应物。
        // 快照取 `BrainSnapshot`（capability + learning_rate）—— `evaluate_capability`
        // 只读这两个字段，因此回滚后评分可复现（见 brain_absorb.rs:269-277）。
        let snapshot = BrainSnapshot::new(&brain.brain, &WorldTaskType::General);
        let capability_before: f64 = brain.brain.capability.arr().iter().sum();
        let absorption_mark = brain.brain.absorption_history.len();

        let score_before = brain.brain.evaluate_capability(WorldTaskType::General);

        let result = if is_complex {
            self._execute_complex_iteration(brain, &desc)
        } else {
            brain.iterate(WorldTaskType::General)
        };

        let capability_after: f64 = brain.brain.capability.arr().iter().sum();
        let score_after = brain.brain.evaluate_capability(WorldTaskType::General);
        let improved = result.improved;
        let reward = score_after - score_before;

        // 本轮产出的证据 = 吸收历史的新增尾巴（内容寻址 ⇒ 同一份吸收只能被计入一轮）。
        let evidence: Vec<EvidenceToken> = brain
            .brain
            .absorption_history
            .get(absorption_mark..)
            .map(|tail| {
                tail.iter()
                    .map(|rec| EvidenceToken::Absorb {
                        source: KnowledgeProvider::name(&rec.source).to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let tracker = match self.active_goal.as_mut() {
            Some(t) => t,
            None => return true,
        };

        tracker.iterations_completed += 1;

        // ── 提交门 · 判定 ───────────────────────────────────────────────
        // 指纹 = 本轮读到的起点（评分+能力）+ 轮次：同 id 不同指纹即调用方 bug，响亮拒绝。
        let receipt_id = format!("{}#{}", tracker.id, tracker.iterations_completed);
        let fingerprint = score_before.to_bits() ^ capability_before.to_bits() ^ tracker.iterations_completed;
        let outcome = tracker.commit.commit(
            &receipt_id,
            &tracker.id,
            tracker.iterations_completed,
            score_before,
            score_after,
            capability_before,
            capability_after,
            &evidence,
            tracker.stalled_count,
            fingerprint,
            chrono::Utc::now().to_rfc3339(),
        );

        let committed = match &outcome {
            Ok(o) => o.commits(),
            Err(e) => {
                // 提交门自身出错（CAS 头被并发推进 / 指纹不符）：不吞掉，记账并保守回滚。
                log::warn!("[goal-loop] commit gate refused iteration: {}", e.message());
                false
            }
        };

        if !committed {
            // 判退/存疑/门出错 ⇒ 状态回滚：未经验证的改动不得留在系统里（D-16）。
            snapshot.restore(&mut brain.brain);
        }

        // 成本估算: 固定迭代成本 + 实际吸收工作量加权 (模拟环境无真实 token 计量)
        tracker.total_cost_estimate += COST_PER_ITERATION_USD;
        tracker.tokens_consumed += TOKENS_PER_ITERATION + result.absorbed_count * TOKENS_PER_ABSORB;
        // 回滚后当前评分回到迭代前 —— 写回实测值而非 `score_after`，否则头与状态会说两套话。
        tracker.score_current = if committed { score_after } else { score_before };
        tracker.last_reward = reward;
        tracker.updated_at = chrono::Utc::now().to_rfc3339();

        if improved {
            tracker.stalled_count = 0;
            self.circuit_breaker.record_success();
        } else {
            tracker.stalled_count += 1;
            self.circuit_breaker.record_stall();
        }

        tracker.history.push(GoalIterationRecord {
            iteration: tracker.iterations_completed,
            score_before,
            score_after,
            reward,
            // ⛔ `improved` 保持「大脑自己认为的进步」，与「提交门是否承认」是两件事：
            //   一次被门判退的迭代 `improved` 可以是 true（SEAL 内部口径），
            //   但它没进系统。把两者混成一个字段正是本门之前缺的那层区分。
            improved,
            cost_estimate: tracker.total_cost_estimate,
            tokens_used: tracker.tokens_consumed,
            timestamp: chrono::Utc::now().to_rfc3339(),
        });

        if tracker.iterations_completed > 0 && tracker.history.len() <= 10 {
            let last = tracker
                .history
                .last()
                .expect("history has entries after pushing");
            let memory = ReasoningMemory::new(
                &format!(
                    "goal_iter: {} (#{})",
                    tracker.description.chars().take(50).collect::<String>(),
                    last.iteration
                ),
                TaskType::General,
                &[],
                last.reward,
            );
            brain.reasoning_bank.store(memory);
        }

        if improved
            && reward >= tracker.config.improvement_threshold
            && tracker.stalled_count == 0
            && tracker.iterations_completed >= 2
        {
            tracker.state = GoalState::Achieved;
            return false;
        }

        if tracker.stalled_count >= tracker.config.stall_threshold {
            tracker.state = GoalState::Unmet;
            return false;
        }

        if let Some(state) = tracker.budget_exhausted() {
            tracker.state = state;
            return false;
        }

        true
    }

    pub fn pursue_all(&mut self, brain: &mut SelfIteratingBrain, max_loops: u64) -> String {
        let description = match &self.active_goal {
            Some(g) => g.description.clone(),
            None => return "No active goal to pursue.".to_string(),
        };

        let mut logs = Vec::new();
        for i in 0..max_loops {
            let desc = description.clone();
            let result = brain.run_seal_loop(&desc, None, None);
            match result {
                Ok(reward) => {
                    let continue_loop = self.pursue_iteration(brain);
                    logs.push(format!("  [{}/{}] reward={:.4}", i + 1, max_loops, reward));
                    if !continue_loop {
                        let final_state = self
                            .active_goal
                            .as_ref()
                            .map(|g| g.state.label())
                            .unwrap_or("unknown");
                        logs.push(format!("  → Goal state: {}", final_state));
                        break;
                    }
                }
                Err(e) => {
                    logs.push(format!("  [{}/{}] error: {}", i + 1, max_loops, e));
                    break;
                }
            }
        }

        if let Some(ref goal) = self.active_goal {
            if goal.config.e8_priority_enabled {
                if let Some(ref engine) = brain.reasoning_engine {
                    self.apply_e8_priority(engine.current_state.mode);
                    logs.push(format!(
                        "  🜁 E8 priority adjusted (state={})",
                        engine.current_state.mode.mode_name()
                    ));
                }
            }
        }

        logs.join("\n")
    }

    pub fn auto_goal_generate(brain: &SelfIteratingBrain) -> String {
        let cap_sum: f64 = brain.brain.capability.arr().iter().sum();
        let mem_count = brain.reasoning_bank.memories().len();
        let iter = brain.iteration;
        let lr = brain.brain.learning_rate;

        if cap_sum < 10.0 {
            format!("improve general capability from {:.2} to 12.0+", cap_sum)
        } else if mem_count > 50 {
            format!(
                "consolidate and distill {} memories into principles",
                mem_count
            )
        } else if lr < 0.01 {
            "optimize learning parameters for faster adaptation".to_string()
        } else if iter % 50 < 25 {
            format!("explore new knowledge to raise capability {:.2}+", cap_sum)
        } else if iter > 0 && iter % 100 < 25 {
            "distill past session patterns to improve process efficiency".to_string()
        } else {
            format!("autonomous self-improvement iteration #{}+", iter)
        }
    }

    pub fn pursue_auto_iteration(&mut self, brain: &mut SelfIteratingBrain) -> bool {
        if self.circuit_breaker.is_open() {
            let elapsed = self
                .circuit_breaker
                .last_failure
                .map(|t| std::time::Instant::now().duration_since(t).as_secs())
                .unwrap_or(0);
            if self.circuit_breaker.last_stall_reason.is_none() {
                self.circuit_breaker.last_stall_reason = Some(self._analyze_stall(brain));
            }
            let reason = self
                .circuit_breaker
                .last_stall_reason
                .as_deref()
                .unwrap_or("unknown");
            if reason != "unknown" {
                println!("[bg-goal] ⚠ stall analysis: {}", reason);
            }
            println!(
                "[bg-goal] ⚠ circuit breaker open ({}/{} cooldown secs), skipping",
                elapsed, self.circuit_breaker.cooldown_secs
            );
            return false;
        }

        self.auto_plan(brain);
        if let Some(ref plan) = self.active_plan.clone() {
            if self.check_skip_condition(brain) {
                println!("[bg-plan] ⏭ skipping plan '{}' (condition met)", plan.name);
                return true;
            }
            if self.check_reflection_trigger(brain.iteration as usize) {
                println!("[bg-plan] 🔍 meta-reflection on plan '{}'", plan.name);
            }
        }

        if self
            .active_goal
            .as_ref()
            .is_some_and(|g| g.state.is_terminal())
        {
            let _ = brain.brain.save();
            let finished = self.active_goal.take().expect("confirmed terminal above");
            let reward = match finished.state {
                GoalState::Achieved => 0.9,
                GoalState::Unmet => 0.2,
                GoalState::BudgetLimited => 0.5,
                _ => 0.5,
            };
            let memory = ReasoningMemory::new(
                &format!(
                    "goal {}: score={:.3} ({})",
                    finished.description.chars().take(30).collect::<String>(),
                    finished.score_current,
                    finished.state.label()
                ),
                TaskType::General,
                &[],
                reward,
            );
            brain.reasoning_bank.store(memory);
            println!(
                "[bg-goal] goal '{}' → {}",
                truncate(&finished.description, 40),
                finished.state.label()
            );
            self.completed_goals.push(finished);
            self.completed_goals.truncate(100);

            if !self.goal_queue.is_empty() {
                if let Some(next) = self.dequeue_next() {
                    let desc = next.description.clone();
                    self.active_goal = Some(next);
                    println!("[bg-goal] dequeued next goal: {}", truncate(&desc, 40));
                }
            }
        }

        if self.active_goal.is_none() {
            let base_desc = Self::auto_goal_generate(brain);
            let desc = if let Some(ref mot) = self.motivation_hint {
                if mot.should_explore && !base_desc.contains("explore") {
                    format!(
                        "explore new cognitive strategies and knowledge sources (R_int={:.3})",
                        mot.intrinsic_reward
                    )
                } else if mot.error_rate > 0.3 {
                    format!(
                        "investigate and debug recent poor reflection traces (error={:.0}%)",
                        mot.error_rate * 100.0
                    )
                } else if mot.confidence < 0.4 {
                    format!(
                        "run validation and reinforce weak capabilities (conf={:.0}%)",
                        mot.confidence * 100.0
                    )
                } else {
                    base_desc
                }
            } else {
                base_desc
            };
            let cap = brain
                .brain
                .evaluate_capability(crate::l2_perception::nt_world::nt_world_model::TaskType::General);
            self.start_goal(brain, &desc, Some(Self::auto_goal_config()));
            self.prioritize_from_motivation();
            if let Some(ref g) = self.active_goal {
                println!(
                    "[bg-goal] 🎯 auto: {} (cap={:.3}, priority={})",
                    truncate(&g.description, 50),
                    cap,
                    g.priority.label()
                );
            }

            if self.goal_queue.len() < self.max_queue {
                let candidates = Self::auto_goal_candidates(brain, 3);
                for desc in candidates {
                    if self.goal_queue.iter().any(|g| g.description == desc) {
                        continue;
                    }
                    if self
                        .active_goal
                        .as_ref()
                        .map(|g| g.description == desc)
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    let tracker = GoalTracker::new(
                        uuid::Uuid::new_v4().to_string(),
                        desc.clone(),
                        Self::auto_goal_config(),
                    );
                    self.goal_queue.push(tracker);
                }
                self.goal_queue
                    .sort_by_key(|b| std::cmp::Reverse(b.priority));
            }

            if desc.contains("distill session") || desc.contains("distill past") {
                let suggestions = self.run_distillation();
                if !suggestions.is_empty() {
                    let _suggestion_text = suggestions.join("\n");
                    let memory = ReasoningMemory::new(
                        &format!(
                            "session_distillation: {}",
                            desc.chars().take(40).collect::<String>()
                        ),
                        TaskType::General,
                        &[],
                        0.85,
                    );
                    brain.reasoning_bank.store(memory);
                    println!(
                        "[bg-goal] 📝 distilled {} suggestions into ReasoningBank",
                        suggestions.len()
                    );
                }
            }
        }

        self.pursue_iteration(brain)
    }
}
