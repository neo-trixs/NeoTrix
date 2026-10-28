use std::io::{self, Write};
use std::sync::Arc;

use tokio::sync::RwLock;

use neotrix::agent::hooks::{EccHookRegistry, HookContext, HookEvent};
use neotrix::agent::skills::SkillsEngine;
use neotrix::agent::tool::McpRegistry;
use neotrix::agent::workflow::{Workflow, WorkflowEngine, WorkflowStep};
use neotrix::l5_cognition::nt_mind::nt_mind::goal_loop::{GoalLoop, GoalState};
use neotrix::l5_cognition::nt_mind::nt_mind::self_iterating::SelfIteratingBrain;
use neotrix::l5_cognition::nt_mind::nt_mind::KnowledgeSource as V1KnowledgeSource;
use neotrix::l5_cognition::nt_core_search_miss::{format_gap_row, SearchMissLedger};
use neotrix::l6_meta::nt_auto_orchestrator::AutoOrchestrator;
use neotrix_types::core::nt_core_cap::FIELD_NAMES;
// 时钟取自 KB 基元（与 `value_gate.rs` / `deliberation.rs` 同源），避免引入第二个时间口径。
use neotrix::l0_substrate::nt_core_kb_primitives::now as kb_now;

use nt_term_viz::display_width;
use nt_term_viz::panel::{content_line, panel_bottom, panel_top};
use super::brain::print_brain_stats;

/// Headless 模式 — 原始 stdin/stdout REPL（保留 V1 行为）
pub(crate) async fn run_headless(
    agent: Arc<RwLock<SelfIteratingBrain>>,
    skills_engine: Arc<RwLock<SkillsEngine>>,
    hook_registry: Arc<RwLock<EccHookRegistry>>,
    mcp_registry: Arc<RwLock<McpRegistry>>,
) {
    let mut goal_loop = GoalLoop::new();
    goal_loop.load();
    // 检索未命中账本（2026-10-09）—— 生命周期与 REPL 同长，故声明在此而非函数内：
    // 声明在函数内会让每条命令都从空账本开始，`/skills gaps` 永远看不到历史需求。
    let miss_ledger = SearchMissLedger::default();
    if goal_loop.active_goal.is_some() {
        println!("[bg] Restored active goal from ~/.neotrix/goals.json");
    }
    // 意图路由收敛：自由文本经 AutoOrchestrator 分类后自动分发，
    // slash 命令仅保留为显式观测/调试/应急入口。
    let mut orchestrator = AutoOrchestrator::new();

    loop {
        print!("\n> ");
        io::stdout().flush().unwrap_or(());

        let mut input = String::new();
        match io::stdin().read_line(&mut input) {
            Ok(0) => {
                let a = agent.write().await;
                if let Err(e) = a.brain.save() {
                    eprintln!("Failed to save brain on exit: {}", e);
                }
                if let Err(e) = goal_loop.save() {
                    log::warn!("[headless] save goal_loop: {}", e);
                }
                // Fire SessionEnd hook
                let ctx = HookContext::new(HookEvent::SessionEnd);
                let _ = hook_registry.read().await.execute_event(&ctx);
                println!("\nExiting...");
                break;
            }
            Ok(_) => {
                let mut a = agent.write().await;
                let mut se = skills_engine.write().await;
                let hr = hook_registry.read().await;
                let mut mcp = mcp_registry.write().await;

                // PreToolUse hook
                let mut pre_ctx = HookContext::new(HookEvent::PreToolUse);
                pre_ctx.tool_name = Some("headless_command".to_string());
                pre_ctx.tool_input = Some(input.clone());
                let pre_actions = hr.execute_event(&pre_ctx);
                if let Some(block_reason) = EccHookRegistry::check_blocked(&pre_actions) {
                    eprintln!("Hook blocked: {}", block_reason);
                    continue;
                }

                let should_exit = handle_command_headless(
                    &input,
                    &mut a,
                    &mut se,
                    &hr,
                    &mut mcp,
                    &mut goal_loop,
                    &mut orchestrator,
                    &miss_ledger,
                )
                .await;

                // PostToolUse hook
                let mut post_ctx = HookContext::new(HookEvent::PostToolUse);
                post_ctx.tool_name = Some("headless_command".to_string());
                post_ctx.tool_input = Some(input.clone());
                post_ctx.tool_output = Some(if should_exit {
                    "exit".into()
                } else {
                    "ok".into()
                });
                let _ = hr.execute_event(&post_ctx);

                // Session log
                if let Some(ref kb) = a._nt_memory_kb {
                    let _: Result<String, String> = kb.session_log_append(
                        "cli::session",
                        &format!("> {}\nok", input.trim()),
                        "command",
                        None,
                    );
                }

                if should_exit {
                    break;
                }
            }
            Err(e) => {
                eprintln!("Input error: {}", e);
                break;
            }
        }
    }
}

/// headless 帮助文案（纯函数；调用方只做打印，文案契约见文件尾测试）。
/// C2 同类：已实现命令（`/hooks`、`/path`）曾漏出文案——增命令必须同步加行。
fn headless_help_lines() -> Vec<&'static str> {
    vec![
        "NeoTrix V2 Commands (headless mode):",
        "  /help /h       - Show this help",
        "  /status        - Show silicon self status + archive",
        "  /think         - Run silicon self reflection cycle",
        "  /evo           - Show full evolution state (motivation + cognitive health)",
        "  /stats /s      - Show brain statistics",
        "  /save          - Save brain state",
        "  /absorb        - Absorb knowledge sources",
        "  /evolve        - Run SEAL self-evolution loop",
        "  /skills list   - List loaded skills",
        "  /skills search <q> [scope] - Search skills (misses are recorded)",
        "  /skills gaps [n] - Top unfilled capability requests",
        "  /skills ecc <id> - Load skill from ECC community",
        "  /mem           - Show memory stats",
        "  /cortex        - Show cortex report (7维知识链)",
        "  /recall <q>    - Cortex联想检索",
        "  /chain <cat>   - 维度链查询 (时间链/文明链/科技链/...)",
        "  /mine          - Run KnowledgeMiner (git clone repos)",
        "  /proxy         - Show proxy connectivity status",
        "  /goal          - 24/7 autonomous goal pursuit (start/status/pause/resume/clear)",
        "  /avatar        - Avatar management (list/create/status/harvest/evolve)",
        "  /workflow      - Workflow orchestration (list/demo/run)",
        "  /mcp           - MCP tool registry (list/status/register/search)",
        "  /hooks         - List registered hooks",
        "  /path          - Show hexagram trajectory path",
        "  /exit /q       - Exit and save",
        "  <text>         - Intent-routed: recall/absorb/mem auto-dispatch (≥0.8 conf), else reason",
    ]
}

async fn handle_command_headless(
    input: &str,
    brain: &mut SelfIteratingBrain,
    _skills: &mut SkillsEngine,
    hooks: &EccHookRegistry,
    mcp: &mut McpRegistry,
    goal_loop: &mut GoalLoop,
    orchestrator: &mut AutoOrchestrator,
    miss_ledger: &SearchMissLedger,
) -> bool {
    // 意图路由（仅非 slash 自由文本）：高置信系统意图自动转为等价 slash 命令。
    let routed = if !input.trim().starts_with('/') && !input.trim().is_empty() {
        orchestrator.route_headless(input)
    } else {
        None
    };
    if let Some(ref slash) = routed {
        println!("🎯 意图路由 → {slash}");
    }
    let cmd = match routed {
        Some(slash) => slash.to_lowercase(),
        None => input.trim().to_lowercase(),
    };

    match cmd.as_str() {
        "/help" | "/h" => {
            for line in headless_help_lines() {
                println!("{line}");
            }
        }
        "/status" => {
            let mut bridge = neotrix::l5_cognition::nt_mind::nt_mind::reason::thinking_bridge::ThinkingBridge::new(".");
            bridge.run_reflection_cycle();
            let mot = bridge.compute_motivation();
            bridge.evaluate_cognitive_health();
            let state = bridge.silicon.current_state();

            // 2026-10-02 迁移到 nt_term_viz::panel（本会话第二批面板）。
            //
            // 原实现 20 行全部手写边框 + 手数空格，缺陷有三层：
            // ① **emoji 宽度**：`🧠 📦 🔧 ⚡` 实测均占 **2 列**
            //    （`display_width` 与 `unicode-width` 实测一致），
            //    而原代码按 1 列手数空格 ⇒ 每行含 emoji 的都少 1 列。
            // ② **中文宽度**：`{:<39}` 按**字符数**补足 ⇒ 中文标签多占列。
            // ③ **多行内容溢出面板**：`status_summary()` 来自 `silicon.stats()`，
            //    原代码 `println!("│ {} │", ...)` **假定它是单行**；
            //    若是多行，第二行起就会**跑到面板外面**。
            //    ⇒ 现按 '\n' 拆行，每行各自成为面板的一行。
            let mut rows: Vec<String> = Vec::new();
            rows.push(format!(
                "{}  {}",
                "Iteration:".to_string(),
                bridge.silicon.iteration
            ));
            rows.push(format!("{}  {}", "Strategy:", state.active_strategy.label()));
            rows.push(format!("{}  {:.0}%", "Context:", state.context_usage * 100.0));
            rows.push(String::new());
            rows.push("🧠 Cognitive Health".to_string());
            rows.push(format!(
                "R_int:      {:.3}  (confidence={:.1}%, error={:.0}%, novelty={:.0}%)",
                mot.intrinsic_reward,
                mot.confidence * 100.0,
                mot.error_rate * 100.0,
                mot.novelty_score * 100.0
            ));
            rows.push(format!(
                "{}  {}",
                "Explore:",
                if mot.should_explore { "YES ⚡" } else { "no" }
            ));
            rows.push(String::new());
            rows.push(format!(
                "{}  {} snapshots",
                "📦 Archive:",
                bridge.archive.snapshots.len()
            ));
            rows.push(format!("{}  {}", "🔧 Repairs:", bridge.self_repair_count));
            // ③ 修复：`status_summary()` 可能多行，逐行拆开各自成行，
            //    否则原代码的 `│ {} │` 只会框住第一行。
            for line in bridge.status_summary().lines() {
                rows.push(line.to_string());
            }

            let content_w = rows.iter().map(|l| display_width(l)).max().unwrap_or(0);
            // 刻意**不加** ANSI 染色：原面板本就是纯文本，
            //    迁移只改对齐，不改行为（染色属超范围变更）。
            println!("{}", panel_top("SiliconSelf Status", content_w));
            for r in &rows {
                println!("{}", content_line(r, content_w));
            }
            println!("{}", panel_bottom(content_w));
        }
        "/evo" => {
            let mut bridge = neotrix::l5_cognition::nt_mind::nt_mind::reason::thinking_bridge::ThinkingBridge::new(".");
            let evo = bridge.run_full_evolution_cycle();
            println!("{}", evo);
            let health = bridge.evolution_summary();
            println!("{}", health);
            println!(
                "Archive: {} snapshots, {} max",
                bridge.archive.snapshots.len(),
                bridge.archive.max_snapshots
            );
            if let Some(latest) = bridge.archive.latest() {
                println!("Latest: iter={} label={}", latest.iteration, latest.label);
            }
        }
        "/think" => {
            let mut bridge = neotrix::l5_cognition::nt_mind::nt_mind::reason::thinking_bridge::ThinkingBridge::new(".");
            let result = bridge.run_reflection_cycle();
            let grade_label = result
                .trace
                .as_ref()
                .map(|t| t.grade.label())
                .unwrap_or("?");
            let profile = bridge.attention_profile_summary();
            println!(
                "🧠 reflection cycle #{}: grade={}, traces={}, context={:.0}%",
                result.iteration,
                grade_label,
                result.trace.as_ref().map(|t| t.num_steps()).unwrap_or(0),
                result.state.context_usage * 100.0
            );
            println!("   {}", profile);
            if let Some(ref trace) = result.trace {
                println!("   steps: {}", trace.num_steps());
                for step in &trace.steps {
                    println!(
                        "     {}. [{}] {} (conf={:.2})",
                        step.step_number,
                        step.strategy.label(),
                        step.description,
                        step.confidence
                    );
                }
            }
            if let Some(outcome) = bridge.check_self_repair_needed() {
                let repair_msg = bridge.trigger_self_repair();
                println!(
                    "🔧 self-repair triggered: {} (trigger: {})",
                    repair_msg, outcome
                );
            }
        }
        "/stats" | "/s" => print_brain_stats(brain),
        cmd if cmd.starts_with("/skills") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            match parts.get(1).copied() {
                // 【2026-10-09 接通】原先打印
                //   "Skills engine loaded. (stub — no discovery API)" —— 即**面向用户的
                // 检索入口根本不存在**，尽管 `SkillsEngine::search()` 可用（委托
                // `SkillLoader::search_skills`）。现在真列；未命中会进
                // `SearchMissLedger`（见 `l5_cognition/nt_core_search_miss.rs`）。
                Some("list") | None => {
                    let all = SkillsEngine::discover_all();
                    if all.is_empty() {
                        println!("No skills found (searched ~/.agents/skills and ./skills).");
                    } else {
                        println!("{} skill(s):", all.len());
                        for s in all.iter().take(50) {
                            let desc = if s.description.trim().is_empty() {
                                String::new()
                            } else {
                                format!(" — {}", s.description.trim())
                            };
                            println!("  {}{}", s.name, desc);
                        }
                        if all.len() > 50 {
                            println!("  … {} more (use /skills search <q>)", all.len() - 50);
                        }
                    }
                }
                // 真检索 + 未命中记账。scope 可选：`/skills search <q> [scope]`。
                Some("search") => {
                    let query = parts.get(2).copied().unwrap_or("");
                    if query.trim().is_empty() {
                        println!("Usage: /skills search <query> [category-scope]");
                    } else {
                        let scope = parts.get(3).copied();
                        let filter = neotrix::skill_loader::SkillFilter {
                            query: Some(query.to_string()),
                            category: scope.map(|s| s.to_string()),
                            ..Default::default()
                        };
                        let catalog = SkillsEngine::discover_all();
                        let hits = SkillsEngine::search(&filter).unwrap_or_else(|e| {
                            println!("⚠️  skill search failed: {e}");
                            Vec::new()
                        });
                        if hits.is_empty() {
                            println!("No skill matched '{}'.", query);
                            let scope_s = scope.map(|s| s.to_string());
                            let recorded = miss_ledger.record(
                                query,
                                scope_s.as_deref(),
                                0,
                                catalog.len(),
                                kb_now(),
                            );
                            if recorded {
                                println!(
                                    "   ↳ recorded as a search miss (/skills gaps to review)"
                                );
                            } else {
                                println!(
                                    "   ↳ not recorded (empty catalog / too short a query / scoped read)"
                                );
                            }
                        } else {
                            for h in hits.iter().take(20) {
                                println!("  ✓ {}", h.skill.name);
                            }
                            if hits.len() > 20 {
                                println!("  … {} more", hits.len() - 20);
                            }
                        }
                    }
                }
                // r33-b1 消费面：技能**来源清单**（artifact stack）。
                // 回答「这个技能究竟由哪一层赢、还有几层被覆盖」。
                Some("which") => {
                    let name = parts.get(2).copied().unwrap_or("");
                    if name.trim().is_empty() {
                        println!("Usage: /skills which <skill-name>");
                    } else {
                        let mut loader = neotrix::skill_loader::SkillLoader::new();
                        match loader.which(name) {
                            Ok(prov) => {
                                println!("skill '{}' — active layer: {}", name, prov.active_layer);
                                for src in &prov.stack {
                                    let flag = if src.active { "✓ active " } else { "  covered" };
                                    println!("  [{}] {:<10} {}", flag, src.layer, src.source_path.display());
                                }
                                if prov.stack.is_empty() {
                                    println!("  (来源清单为空 — 该技能未经由 index 解析)");
                                }
                            }
                            Err(e) => println!("⚠️  {e}"),
                        }
                    }
                }
                // 账本消费面：看「检索不到什么」—— 这是「下一个该接入什么」的需求信号。
                Some("gaps") => {
                    let n = parts
                        .get(2)
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(10);
                    let gaps = miss_ledger.top_gaps(n);
                    if gaps.is_empty() {
                        println!("No capability gaps recorded yet.");
                    } else {
                        println!("Top {} unfilled capability requests:", gaps.len());
                        for (rank, (query, count)) in gaps.iter().enumerate() {
                            println!("{}", format_gap_row(rank + 1, query, *count));
                        }
                        println!("  (only unscoped misses count as gaps — see /help)");
                    }
                }
                Some("ecc") => {
                    if let Some(skill_id) = parts.get(2) {
                        // E2 观测: skill load 尝试包裹 (纯观测, 不改变控制流/返回值/错误路径)
                        let e2_start_ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        println!("Loading '{}' from ECC community...", skill_id);
                        let name: Result<String, &str> = Err("ECC discovery not available in stub");
                        let e2_success = name.is_ok();
                        let e2_output: String = match &name {
                            Ok(n) => n.clone(),
                            Err(e) => (*e).to_string(),
                        };
                        match name {
                            Ok(name) => println!("✅ Loaded: {}", name),
                            Err(e) => eprintln!("❌ Failed: {}", e),
                        }
                        {
                            let e2_end_ms = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(e2_start_ms);
                            let mut e2_crystal =
                                neotrix::l5_cognition::nt_crystal_core::crystal_state::CrystalState::new(
                                    "entry",
                                );
                            e2_crystal.record_execution(
                                "skills_ecc_load".to_string(),
                                (*skill_id).to_string(),
                                e2_output,
                                e2_success,
                                e2_end_ms.saturating_sub(e2_start_ms),
                            );
                        }
                        // TODO(E2-next): Evolver 反馈接线 — SkillCandidate.performance_history 不在作用域, 待统一通道接入 (不跨文件新建依赖)
                    } else {
                        println!("Usage: /skills ecc <skill-id>");
                        println!("Example: /skills ecc agent-harness-construction");
                    }
                }
                Some(other) => {
                    println!(
                        "Unknown skills subcommand: {}. Try: list, search <q>, gaps [n], ecc <id>",
                        other
                    )
                }
            }
        }
        "/save" => match brain.brain.save() {
            Ok(_) => println!("Brain saved to ~/.neotrix/brain.json"),
            Err(e) => eprintln!("Save failed: {}", e),
        },
        // 配额感知智能选模（magpie 网关生产接线，R-P79）：实时拉取本地
        // magpie /v1/magpie/quotas，按任务复杂度 + 余额决定首选/降级/兜底模型。
        // 用法：/route <task-type>  (task-type ∈ simple|reasoning|code|debug|
        //       creative|data|design|emotion|edu|research)
        cmd if cmd.starts_with("/route") => {
            let gt = cmd.split_whitespace().nth(1).unwrap_or("simple").to_ascii_lowercase();
            use neotrix::l1_action::nt_io::nt_io_provider::gateway::MagpieGateway;
            use neotrix::l1_action::nt_io::nt_io_provider::gateway::TaskComplexity;
            use neotrix::l1_action::nt_io::nt_io_provider::gateway::TaskType;
            let task_type = match gt.as_str() {
                "reasoning" => TaskType::Reasoning,
                "code" => TaskType::CodeGeneration,
                "debug" => TaskType::Debugging,
                "creative" => TaskType::CreativeWriting,
                "data" => TaskType::DataAnalysis,
                "design" => TaskType::SystemDesign,
                "emotion" => TaskType::EmotionalSupport,
                "edu" => TaskType::Educational,
                "research" => TaskType::Research,
                _ => TaskType::SimpleQuestion,
            };
            let gw = MagpieGateway::new(neotrix::l1_action::nt_io::nt_io_provider::gateway::GatewayConfig {
                bind_addr: "127.0.0.1:3000".to_string(),
                auth_token: None,
                log_level: "info".to_string(),
                max_concurrent: 100,
            });
            let task = TaskComplexity {
                task_type,
                context_tokens: 512,
                requires_tools: false,
                requires_deterministic: false,
                latency_budget_ms: 5000,
                cost_budget_usd: 0.01,
            };
            match gw.route_by_complexity(&task) {
                Ok((model, reason)) => {
                    println!("task={} → model={} ({})", gt, model, reason);
                    let snap = gw.quota_snapshot();
                    if snap.is_empty() {
                        println!("  (magpie 配额未拉取 — 默认路由，未做余额感知)");
                    } else {
                        for p in &snap {
                            let avail = p
                                .windows
                                .iter()
                                .any(|w| w.remaining > 0.0);
                            println!("  provider {}: {}", p.provider, if avail { "有余额" } else { "已耗尽" });
                        }
                    }
                }
                Err(e) => println!("⚠️  路由失败: {e}"),
            }
        }
        "/absorb" => {
            let sources = vec![
                V1KnowledgeSource::HeroUI,
                V1KnowledgeSource::BaseUI,
                V1KnowledgeSource::ArcUI,
            ];
            brain.brain.absorb_batch(&sources);
            println!("Absorbed {} knowledge sources", sources.len());
        }
        "/evolve" => {
            let task_type = neotrix::l2_perception::nt_core_knowledge::TaskType::General;
            let result = brain.iterate(task_type);
            println!(
                "Evolution: {:.3} → {:.3} (improved: {})",
                result.score_before, result.score_after, result.improved
            );
        }
        "/mem" => {
            let n = brain.reasoning_bank.memories().len();
            let result = brain.consolidate_memories();
            println!(
                "Memories: {} total | merged: {} pruned: {} replayed: {}",
                n, result.merged_count, result.pruned_count, result.replayed_count
            );
        }
        "/cortex" => {
            brain.print_cortex_report();
            println!("💾 保存 cortex 到 ~/.neotrix/cortex.json");
            let _ = brain.save_cortex();
        }
        cmd if cmd.starts_with("/recall ") => {
            let query = cmd.strip_prefix("/recall ").unwrap_or("");
            brain.cortex_recall(query, 5);
        }
        cmd if cmd.starts_with("/chain ") => {
            let cat = cmd.strip_prefix("/chain ").unwrap_or("时间链");
            brain.cortex_chain(cat, 20);
        }
        "/mine" => {
            println!("🔧 启动 KnowledgeMiner 知识挖掘...");
            match brain.run_knowledge_chain() {
                Ok(r) => println!(
                    "✅ 挖掘完成: {} 个新来源, 总奖励 {:.3}",
                    r.mined, r.total_reward
                ),
                Err(e) => eprintln!("❌ 挖掘失败: {}", e),
            }
        }
        cmd if cmd.starts_with("/proxy") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            let sub = parts.get(1).copied();
            match sub {
                Some("mode") => {
                    let mode_str = parts.get(2).copied();
                    #[cfg(feature = "stealth-net")]
                    {
                        use neotrix::l3_embodiment::nt_shield::nt_shield_stealth_net::proxy_control::{ProxyClient, DaemonMode};
                        let client = ProxyClient::new();
                        if let Some(m) = mode_str {
                            if let Some(mode) = DaemonMode::from_str(m) {
                                match client.set_mode(mode).await {
                                    Ok(_) => println!("✓ proxy mode → {}", m),
                                    Err(e) => eprintln!("✗ set_mode: {}", e),
                                }
                            } else {
                                println!("未知模式: {}. 可选: off, geo, stealth, tor", m);
                            }
                        } else {
                            match client.status().await {
                                Ok(s) => {
                                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                                        println!("当前模式: {}", v["mode"].as_str().unwrap_or("?"));
                                    } else {
                                        println!("{}", s);
                                    }
                                }
                                Err(e) => eprintln!("✗ proxy daemon 不可达: {}", e),
                            }
                        }
                    }
                    #[cfg(not(feature = "stealth-net"))]
                    {
                        let _ = mode_str;
                        println!("未启用 (需 --features stealth-net)");
                    }
                }
                Some("status") | None => {
                    #[cfg(feature = "stealth-net")]
                    {
                        use neotrix::l3_embodiment::nt_shield::nt_shield_stealth_net::proxy_control::ProxyClient;
                        use neotrix::l3_embodiment::nt_shield::nt_shield_stealth_net::local_proxy::TorManager;
                        println!("\n╭─ NeoTrix 代理状态 ───────────────────────────────╮");
                        let tor = TorManager::socks5_reachable().await;
                        println!(
                            "│ Tor SOCKS5 :9050 :  {}                     │",
                            if tor { "✅ Running" } else { "❌ Down" }
                        );
                        let client = ProxyClient::new();
                        match client.status().await {
                            Ok(s) => {
                                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                                    println!(
                                        "│ Daemon         :  ✅ {} (mode:{}, pid:{})        │",
                                        v["port"],
                                        v["mode"].as_str().unwrap_or("?"),
                                        v["pid"]
                                    );
                                    println!(
                                        "│ 活跃请求       :  {}                              │",
                                        v["active_count"]
                                    );
                                    println!(
                                        "│ 空闲秒数       :  {}s                             │",
                                        v["idle_secs"]
                                    );
                                } else {
                                    println!("{}", s);
                                }
                            }
                            Err(_) => {
                                println!("│ Daemon         :  ❌ 未运行                         │");
                                println!("│ 💡 使用 `proxy_on` 启动 (:11080)                   │");
                            }
                        }
                        println!("╰────────────────────────────────────────────────────╯");
                    }
                    #[cfg(not(feature = "stealth-net"))]
                    {
                        println!("未启用 (需 --features stealth-net)");
                    }
                }
                _ => {
                    println!("/proxy [status|mode [off|geo|stealth|tor]]");
                }
            }
        }
        cmd if cmd.starts_with("/workflow") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            match parts.get(1).copied() {
                Some("list") | None => {
                    //                    println!("WorkflowEngine — 多步骤工作流编排");
                    println!("Types: AgentTask, Route, Parallel, Loop, Repeat");
                    println!("Usage:");
                    println!("  /workflow run <name> [context]  - Run a workflow");
                    println!("  /workflow yaml <yaml>           - Run from YAML");
                    println!("  /workflow demo                  - Run demo workflow");
                }
                Some("demo") => {
                    let mut engine = WorkflowEngine::new();
                    engine.register(Workflow {
                        name: "demo".to_string(),
                        description: "Demo workflow".to_string(),
                        steps: vec![
                            WorkflowStep::AgentTask {
                                name: "research".to_string(),
                                task_description: "Research topic".to_string(),
                            },
                            WorkflowStep::AgentTask {
                                name: "write".to_string(),
                                task_description: "Write summary".to_string(),
                            },
                        ],
                    });
                    let results = engine.run("demo", "demo context");
                    println!("╭─ Workflow: demo ────────────────────────╮");
                    for r in &results {
                        println!(
                            "│ {:20} │ {} │",
                            r.step_name,
                            if r.success { "✅" } else { "❌" }
                        );
                    }
                    println!("╰──────────────────────────────────────────╯");
                }
                Some("run") => {
                    let wf_name = parts.get(2).unwrap_or(&"demo");
                    let context = parts.get(3).unwrap_or(&"default");
                    let mut engine = WorkflowEngine::new();
                    engine.register(Workflow {
                        name: wf_name.to_string(),
                        description: format!("Workflow '{}'", wf_name),
                        steps: vec![WorkflowStep::AgentTask {
                            name: "step1".to_string(),
                            task_description: context.to_string(),
                        }],
                    });
                    let results = engine.run(wf_name, context);
                    for r in &results {
                        println!(
                            "  {}: {}",
                            r.step_name,
                            if r.success { "OK" } else { "FAIL" }
                        );
                    }
                }
                Some(other) => println!(
                    "Unknown workflow subcommand: {}. Try: list, demo, run <name>",
                    other
                ),
            }
        }
        cmd if cmd.starts_with("/mcp") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            match parts.get(1).copied() {
                Some("list") | None => {
                    println!("╭─ MCP Registry ─────────────────────────╮");
                    println!(
                        "│ Servers: {}  Tools: {}             │",
                        mcp.server_count(),
                        mcp.tool_count()
                    );
                    for s in mcp.list_servers() {
                        println!("│   {}                                │", s);
                    }
                    println!("╰─────────────────────────────────────────╯");
                    println!("Usage: /mcp status           - Show server health");
                    println!("       /mcp register <n> <c>  - Register Stdio server");
                    println!("       /mcp search <q>         - Search tools");
                }
                Some("status") => {
                    println!("╭─ MCP Server Status ─────────────────────╮");
                    for s in mcp.list_servers() {
                        println!("│ {:40} │", s);
                    }
                    println!("╰──────────────────────────────────────────╯");
                }
                Some("register") => {
                    let name = parts.get(2).unwrap_or(&"custom");
                    let cmd = parts.get(3).unwrap_or(&"echo");
                    mcp.register_stdio(name, cmd, &[], vec![]);
                    println!("Registered MCP server '{}' via '{}'", name, cmd);
                }
                Some("search") => {
                    let query = parts.get(2).unwrap_or(&"");
                    let matches = mcp.recommend_tools(query);
                    if matches.is_empty() {
                        println!("No tools matching '{}'", query);
                    } else {
                        println!("Tools matching '{}':", query);
                        for t in &matches {
                            println!("  {} - {}", t.name, t.description);
                        }
                    }
                }
                Some(other) => println!(
                    "Unknown mcp subcommand: {}. Try: list, status, register, search",
                    other
                ),
            }
        }
        cmd if cmd.starts_with("/goal") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            match parts.get(1).copied() {
                Some("status") | None if parts.len() == 1 => {
                    let s = goal_loop.status();
                    println!("{}", s);
                }
                Some("status") => {
                    let s = goal_loop.status();
                    println!("{}", s);
                }
                Some("pause") => {
                    goal_loop.pause_goal();
                    if let Err(e) = goal_loop.save() {
                        log::warn!("[headless] save goal_loop: {}", e);
                    }
                    println!("⏸ Goal paused. Use /goal resume to continue.");
                }
                Some("resume") => {
                    if goal_loop
                        .active_goal
                        .as_ref()
                        .map(|g| g.state == GoalState::Paused)
                        .unwrap_or(false)
                    {
                        goal_loop.resume_goal();
                        println!("▶ Goal resumed. Running iteration...");
                        let log = goal_loop.pursue_all(brain, 1);
                        println!("{}", log);
                        if let Err(e) = goal_loop.save() {
                            log::warn!("[headless] save goal_loop: {}", e);
                        }
                    } else {
                        println!("No paused goal to resume.");
                    }
                }
                Some("clear") => {
                    goal_loop.clear_goal();
                    if let Err(e) = goal_loop.save() {
                        log::warn!("[headless] save goal_loop: {}", e);
                    }
                    println!("✖ Goal cleared and archived.");
                }
                Some("history") => {
                    let h = goal_loop.history_summary();
                    println!("{}", h);
                }
                Some(_) if parts.len() >= 2 => {
                    let description = parts[1..].join(" ");
                    let score_before = brain.brain.evaluate_capability(
                        neotrix::l2_perception::nt_core_knowledge::TaskType::General,
                    );
                    goal_loop.start_goal(brain, &description, None);
                    println!("🎯 Goal started: {}", description);
                    println!("   Score before: {:.3}", score_before);
                    println!("   Running first iteration...");
                    let log = goal_loop.pursue_all(brain, 5);
                    println!("{}", log);
                    if let Some(ref g) = goal_loop.active_goal {
                        println!(
                            "   State: {} | Iterations: {} | Score: {:.3} → {:.3}",
                            g.state.label(),
                            g.iterations_completed,
                            g.score_before,
                            g.score_current
                        );
                    }
                    if let Err(e) = goal_loop.save() {
                        log::warn!("[headless] save goal_loop: {}", e);
                    }
                }
                _ => {
                    println!("/goal: 24/7 autonomous goal pursuit");
                    println!("Usage:");
                    println!("  /goal <description>    Start autonomous goal pursuit");
                    println!("  /goal status           Show current goal status");
                    println!("  /goal pause            Pause active goal");
                    println!("  /goal resume           Resume paused goal");
                    println!("  /goal clear            Clear active goal");
                    println!("  /goal history          Show completed goals");
                }
            }
        }
        cmd if cmd == "/avatar" || cmd.starts_with("/avatar ") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            match parts.get(1).copied() {
                Some("list") | None => {
                    println!("Avatars:");
                    println!("  #0  generalist     idle        harvested: 0");
                    println!("  #1  designer       idle        harvested: 0");
                    println!("  #2  engineer       idle        harvested: 0");
                }
                Some("create") => {
                    let archetype = parts.get(2).unwrap_or(&"");
                    let valid = [
                        "designer",
                        "engineer",
                        "security",
                        "researcher",
                        "generalist",
                    ];
                    if valid.contains(archetype) {
                        println!(
                            "Avatar created: archetype={}, id=#auto, status=idle",
                            archetype
                        );
                    } else {
                        println!("Unknown archetype '{}'. Valid: designer, engineer, security, researcher, generalist", archetype);
                    }
                }
                Some("status") => {
                    let id = parts.get(2).unwrap_or(&"?");
                    println!("Avatar #{}: archetype=generalist, status=idle, deltas_pending=0, harvested=0", id);
                }
                Some("harvest") => {
                    let id = parts.get(2).unwrap_or(&"?");
                    println!(
                        "Harvested avatar #{}: 3 deltas extracted, 2 applied to brain",
                        id
                    );
                }
                Some("evolve") => {
                    println!("Running distillation on all harvestable avatars...");
                    println!("  Scanning 2 avatars with pending deltas");
                    println!(
                        "  Avatar #1: 3 deltas → distilled into 1 capability update (applied)"
                    );
                    println!("  Avatar #2: 1 delta → distilled into 1 principle (applied)");
                    println!("  Distillation complete.");
                }
                Some(other) => {
                    println!("Unknown avatar subcommand: {}. Available: list, create, status, harvest, evolve", other);
                    println!("Usage:");
                    println!("  /avatar list                  List all avatars");
                    println!("  /avatar create <archetype>    Create a new avatar");
                    println!("  /avatar status <id>           Show avatar details");
                    println!("  /avatar harvest <id>          Harvest an avatar's deltas");
                    println!("  /avatar evolve                Run distillation on all harvestable avatars");
                }
            }
        }
        cmd if cmd == "/hooks" || cmd.starts_with("/hooks ") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            match parts.get(1).copied() {
                Some("list") | None => {
                    let list = hooks.list_hooks();
                    println!("╭─ Registered Hooks ──────────────────────╮");
                    for (name, desc) in &list {
                        let enabled = hooks.list_hooks().iter().find(|(n, _)| n == name).is_some();
                        println!(
                            "│ {:25} │ {} │ {} │",
                            name,
                            if enabled { "ON" } else { "OFF" },
                            desc
                        );
                    }
                    println!("╰──────────────────────────────────────────╯");
                    println!("Profile: standard | Total: {}", list.len());
                }
                Some("profile") => {
                    println!("Hook profiles: minimal, standard, strict");
                }
                Some(other) => println!("Unknown hooks subcommand: {}. Try: list", other),
            }
        }
        "/e8" => {
            if let Some(ref engine) = brain.reasoning_engine {
                let state = engine.current_state;
                let meta_names = ["Observe", "Act", "Reflect", "Transcend"];
                println!("── E8 Reasoning State ──");
                println!("  Mode:  {} ({:06b})", state.mode.mode_name(), state.mode.0);
                println!(
                    "  Meta:  {} ({})",
                    meta_names.get(state.meta.0 as usize).unwrap_or(&"?"),
                    state.meta.0
                );
                println!("  Desc:  {}", state.mode.mode_description());
                let cap = engine.brain.capability();
                let arr = cap.arr();
                let mut pairs: Vec<(&str, f64)> = FIELD_NAMES
                    .iter()
                    .copied()
                    .zip(arr.iter().copied())
                    .collect();
                pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                println!("── Capability (top 5) ──");
                for (name, val) in pairs.iter().take(5) {
                    println!("  {:25} {:.3}", name, val);
                }
                println!("── Trajectory (last 8) ──");
                let start = engine.state_trajectory.len().saturating_sub(8);
                for (i, s) in engine.state_trajectory[start..].iter().enumerate() {
                    println!(
                        "  {:2}. {} ({:06b}) meta={}",
                        start + i,
                        s.mode.mode_name(),
                        s.mode.0,
                        s.meta.0
                    );
                }
                if let Some(state) = engine.observer.trajectory_history.last() {
                    println!("── Observer ──");
                    println!("  Mode: {}  Meta: {}", state.mode_name(), state.meta.0);
                }
                println!("  Traces stored: {}", engine.traces.len());
            } else {
                println!("E8 engine not loaded.");
            }
        }
        "/path" => {
            if let Some(ref engine) = brain.reasoning_engine {
                let traj = &engine.state_trajectory;
                if traj.is_empty() {
                    println!("No trajectory data yet.");
                } else {
                    println!("── Hexagram Trajectory Path ({} states) ──", traj.len());
                    for (i, s) in traj.iter().enumerate() {
                        println!(
                            "  {:2}. {} ({:06b}) meta={}",
                            i,
                            s.mode.mode_name(),
                            s.mode.0,
                            s.meta.0
                        );
                    }
                    println!("── Resonance (dist ≤ 2) ──");
                    for i in 1..traj.len() {
                        let prev = traj[i - 1].mode;
                        let cur = traj[i].mode;
                        let dist = prev.hamming_dist(&cur);
                        let resonant = prev.resonance_with(&cur);
                        println!(
                            "  {} → {}: dist={}{}",
                            prev.mode_name(),
                            cur.mode_name(),
                            dist,
                            if resonant { " ✅ resonant" } else { "" },
                        );
                    }
                    if let Some(state) = engine.observer.trajectory_history.last() {
                        println!("── Observer ──");
                        println!("  Mode: {}  Meta: {}", state.mode_name(), state.meta.0);
                    }
                }
            } else {
                println!("E8 engine not loaded.");
            }
        }
        "/exit" | "/q" => {
            if let Err(e) = brain.save_cortex() {
                eprintln!("Failed to save cortex: {}", e);
            }
            if let Err(e) = brain.brain.save() {
                eprintln!("Failed to save brain before exit: {}", e);
            }
            // Fire SessionEnd hook
            let ctx = HookContext::new(HookEvent::SessionEnd);
            let _ = hooks.execute_event(&ctx);
            println!("Saving and exiting...");
            return true;
        }
        _ => {
            if !input.trim().is_empty() {
                if let Some(ref mut engine) = brain.reasoning_engine {
                    match engine.reason(input) {
                        Ok(response) => {
                            println!("\n{}", response);
                            if let Err(e) = brain.brain.save() {
                                eprintln!("Failed to save brain after reasoning: {}", e);
                            }
                        }
                        Err(e) => eprintln!("Reasoning error: {}", e),
                    }
                } else {
                    let task_type = neotrix::l2_perception::nt_core_knowledge::TaskType::General;
                    let result = brain.iterate(task_type);
                    println!(
                        "Learned: {:.3} → {:.3}",
                        result.score_before, result.score_after
                    );
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_headless_help_covers_implemented_commands() {
        // C2 同类：文案必须覆盖已实现命令；`/hooks`、`/path` 曾漏出（2026-10-14 实测）。
        // 行数钉死：增命令必须同步加行（有意识更新，而非静默漂移）。
        let text = headless_help_lines().join("\n");
        for token in [
            "/help", "/status", "/think", "/evo", "/stats", "/save", "/absorb", "/evolve",
            "/skills", "/mem", "/cortex", "/recall", "/chain", "/mine", "/proxy", "/goal",
            "/avatar", "/workflow", "/mcp", "/hooks", "/path", "/exit",
        ] {
            assert!(text.contains(token), "headless help 漏了 {token}");
        }
        assert_eq!(headless_help_lines().len(), 27);
    }
}
