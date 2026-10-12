//! 对话面（合二为一：neobot 即 neotrix 对外对话的一部分）。
//!
//! `neotrix dialog <run|agent|models|provider|core|convo|task>` 与
//! `neobot` 二进制同律（同 lib 入口 `load_config/open_store` + 同聚合 `pool_models`），
//! 薄封装，一字不差。桌面 App 与 CLI 走同一套。

use clap::Subcommand;

#[derive(Debug, Clone, Subcommand)]
pub enum DialogCmd {
    /// 跑一轮对话（配对在线先走晶体，选中模型透传；env 本地直连舱除外）。
    Say {
        /// 说的话.
        text: String,
        /// 走注册端点（覆盖默认路由；key 读其 key_env）。
        #[arg(long)]
        provider: Option<String>,
        /// 覆盖模型名（透传晶体池或端点）。
        #[arg(long)]
        model: Option<String>,
        /// 归属会话 id（缺省自动建）。
        #[arg(long)]
        convo: Option<String>,
    },
    /// 服务端 agent 跑一轮（任务拆解→能力网分发→聚合，需配对）。
    Agent {
        /// 目标.
        goal: String,
        /// 上下文（可选透传；显式 ops JSON 即确定性工具直调）。
        #[arg(long)]
        context: Option<String>,
        /// 步数上限 1-32（缺省 8）。
        #[arg(long)]
        steps: Option<i64>,
    },
    /// 模型池（聚合启用的端点；不可达给 fallback 行）。
    Models {
        /// 只看指定端点.
        #[arg(long)]
        provider: Option<String>,
    },
    /// 端点管理：list（脱敏）.
    Provider {
        /// 子命令：list（缺省）.
        #[arg(default_value = "list")]
        action: String,
    },
    /// 核心配对：status|pair|unpair.
    Core {
        /// 子命令：status（缺省）|pair|unpair.
        #[arg(default_value = "status")]
        action: String,
        /// pair 用：base_url（缺省 127.0.0.1:3000/v1）。
        #[arg(long)]
        base_url: Option<String>,
        /// pair 用：模型名.
        #[arg(long)]
        model: Option<String>,
        /// pair 用：token 环境变量名.
        #[arg(long)]
        key_env: Option<String>,
    },
    /// 会话列表.
    Convo {
        /// 子命令：list（缺省）.
        #[arg(default_value = "list")]
        action: String,
    },
    /// 任务列表.
    Task {
        /// 子命令：list（缺省）.
        #[arg(default_value = "list")]
        action: String,
    },
}

pub fn run_dialog(cmd: DialogCmd) -> Result<(), String> {
    // 派发接线：本入口是薄封装，**不构造** `ConsciousnessRuntime`
    // ⇒ 进程级派发表恒空 ⇒ `capability_invoke` 对**每个**清单 id 都只能
    // 诚实回 `CAPABILITY_BODY_NOT_EXECUTED`（`dispatch` 返 `None` ⇒ fail-closed）。
    //
    // ⛔ 必须在 neobot 轮次开跑**之前**：能力本体的执行边界就在
    //    `execute_capability_invoke` 里，**晚一步**注册＝本轮仍然 fail-closed。
    //
    // `Once` 幂等（重复调用零副作用），失败项的 `log::warn!` 已在
    // `ensure_trade_dispatchers` 内部 ⇒ 此处**不重复**告警。
    //
    // ⚠️ 诚实记账：`dialog agent` 是**跨进程**（POST 给已配对的 crystal 端），
    //    真正需要这条接线的是**进程内**跑 neobot 轮次的 `dialog say`
    //    （`run_local_turn_as` → 工具循环 → `execute_capability_invoke`）；
    //    但放在入口统一接线可覆盖全部子命令（含未来新增的在进程引擎），
    //    且代价是 3 条 `BTreeMap::insert`。
    // 2026-10-12 R-P79: 对话入口的 `say` 分支会跑 neobot 轮次
    // （`run_local_turn_as` → 工具循环 → `execute_tool`），装载点放在**入口**
    // 而非 `say` 里：与其余 5 个入口同层，且将来新增会跑轮的子命令自动受保护。
    // 失败只记日志不杀对话（与桌面同律）。⛔ 不逐轮装载，理由见
    // `neotrix_neobot::nt_agent::run_local_turn_cancellable` 的装载契约。
    match neotrix_neobot::load_config() {
        Ok(cfg) => match neotrix_neobot::nt_plugins::init_and_audit(&cfg.data_dir) {
            Ok(warnings) => {
                for w in warnings {
                    eprintln!("neotrix dialog: plugin contract gap: {w}");
                }
            }
            Err(err) => eprintln!("neotrix dialog: plugin dir not loaded: {err}"),
        },
        Err(err) => eprintln!("neotrix dialog: config not loaded: {err}"),
    }
    // P3 MCP Bridge 同理：`init_mcp_bridge` 把 `data_dir/mcp.json` 里的 server
    // 注册进同一张表（蓝图 P3 规格）。⛔ 不做 `tools/list` 握手（spawn 成本不进
    // 启动路径）⇒ `input_schema` 仍 None，审计会如实报 `no_input_schema`。
    match neotrix_neobot::load_config() {
        Ok(cfg) => match neotrix_neobot::nt_mcp_bridge::init_mcp_bridge(&cfg.data_dir) {
            Ok(n) if n > 0 => eprintln!("neotrix dialog: mcp servers registered: {n}"),
            Ok(_) => {}
            Err(err) => eprintln!("neotrix dialog: mcp bridge not loaded: {err}"),
        },
        Err(err) => eprintln!("neotrix dialog: config not loaded: {err}"),
    }
    // 启动闸门：与桌面 `neobot` 走**同一判据**（`NEOBOT_STRICT=1` + 仅 Blocking 级）。
    // ⛔ 默认不拦（错误隔离律）；这里返回 Err 而非 process::exit，因本函数
    //    已有 Result 返回路径，由 main 统一转成退出码。
    if neotrix_neobot::nt_assembly_audit::strict_enabled() {
        // ⚠️ 必须重新取 config：`cfg` 是上面 match **臂内**的绑定，此处已出作用域
        //    （且 `cfg` 恰是内建宏名，误用时报 "expected value, found macro cfg"，
        //    极具迷惑性 —— 本轮就踩了）。
        match neotrix_neobot::load_config() {
            Ok(cfg) => {
                let actions = neotrix_neobot::nt_assembly_audit::readiness(&cfg.data_dir);
                if let Some(summary) =
                    neotrix_neobot::nt_assembly_audit::blocking_summary(&actions)
                {
                    return Err(format!("STRICT 闸门拦停（规格违约）：{summary}"));
                }
            }
            Err(err) => return Err(format!("STRICT: config 读不了：{err}")),
        }
    }
    neotrix::l1_action::nt_act::nt_act_trade::tree_dispatch::ensure_trade_dispatchers();
    match cmd {
        DialogCmd::Say { text, provider, model, convo } => say(&text, provider.as_deref(), model.as_deref(), convo.as_deref()),
        DialogCmd::Agent { goal, context, steps } => agent(&goal, context.as_deref(), steps),
        DialogCmd::Models { provider } => models(provider.as_deref()),
        DialogCmd::Provider { action } => provider_cmd(&action),
        DialogCmd::Core { action, base_url, model, key_env } => {
            core(&action, base_url.as_deref(), model.as_deref(), key_env.as_deref())
        }
        DialogCmd::Convo { action } => convo(&action),
        DialogCmd::Task { action } => task(&action),
    }
}

fn say(
    text: &str,
    provider_name: Option<&str>,
    model_override: Option<&str>,
    convo_id: Option<&str>,
) -> Result<(), String> {
    use neotrix_neobot::{Actor, EngineAdapter, LocalEchoEngine};
let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    let memory = neotrix_neobot::nt_memory::memory_for_config(&cfg);
    // 路由律与桌面 `resolve_run_engine` 同构：env 直连舱除外，一律先晶体。
    let engine: Box<dyn EngineAdapter> = match provider_name {
        Some("env") => {
            let base = std::env::var("NEOBOT_BASE_URL").unwrap_or_else(|_| {
                neotrix_neobot::nt_http_engine::DEFAULT_BASE_URL.to_owned()
            });
            let key = std::env::var("NEOBOT_API_KEY").unwrap_or_default();
            let model = model_override.unwrap_or("").trim();
            if model.is_empty() {
                return Err("env provider needs --model".to_owned());
            }
            let http_config = neotrix_neobot::HttpEngineConfig {
                base_url: base.trim().trim_end_matches('/').to_owned(),
                model: model.to_owned(),
                timeout_secs: neotrix_neobot::nt_http_engine::DEFAULT_TIMEOUT_SECS,
            };
            let http = neotrix_neobot::HttpEngine::new(http_config, key).map_err(|e| e.to_string())?;
            Box::new(http.with_memory_context(memory))
        }
        _ => {
            let wanted = model_override.map(str::trim).filter(|m| !m.is_empty());
            if let Ok(Some(http)) = neotrix_neobot::core_engine_with_model(&store, wanted) {
                Box::new(http.with_memory_context(memory))
            } else if let Some(name) = provider_name {
                let provider = store
                    .get_provider(name)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("no such provider '{name}'"))?;
                Box::new(
                    provider
                        .http_engine(model_override)
                        .map_err(|e| e.to_string())?
                        .with_memory_context(memory),
                )
            } else {
                Box::new(LocalEchoEngine)
            }
        }
    };
    let title = text.chars().take(24).collect::<String>();
    let status = neotrix_neobot::run_local_turn_as(
        &store,
        &cfg,
        engine.as_ref(),
        Actor::Person,
        "owner",
        &title,
        text,
        convo_id,
    )
    .map_err(|e| e.to_string())?;
    println!("neotrix dialog: status={}", status.as_str());
    Ok(())
}

fn agent(goal: &str, context: Option<&str>, steps: Option<i64>) -> Result<(), String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    let result = neotrix_neobot::agent_run_with_steps(
        &store,
        goal,
        context,
        steps.unwrap_or(neotrix_neobot::AGENT_DEFAULT_STEPS),
    )
    .map_err(|e| e.to_string())?;
    println!("neotrix dialog agent: status={} model={}", result.status, result.model_used);
    println!("{}", result.output);
    for step in &result.trace {
        println!("- [{}] {}", step.kind, step.detail);
    }
    Ok(())
}

fn models(only: Option<&str>) -> Result<(), String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    // legacy env 端点（与 neobot models §1 同律）。
    if only.is_none() {
        if let Ok(engine) = neotrix_neobot::HttpEngine::for_listing() {
            if let Ok(list) = engine.list_models() {
                for (id, owner) in list {
                    println!("{id}  (owner={owner} provider=env)");
                }
            }
        }
    }
    let (mut pooled, unreachable) = neotrix_neobot::pool_models(&store);
    if let Some(name) = only {
        pooled.retain(|m| m.provider == name);
    }
    for name in &unreachable {
        if only.map(|n| n == name).unwrap_or(true) {
            eprintln!("neotrix dialog: 端点 '{name}' 不可达（已用 fallback 行）");
        }
    }
    if let Some(name) = only {
        if !pooled.iter().any(|m| m.provider == name)
            && store.get_provider(name).map_err(|e| e.to_string())?.is_none()
        {
            return Err(format!("no such provider '{name}'"));
        }
    }
    for m in pooled {
        println!("{}  (owner={} provider={})", m.id, m.owner, m.provider);
    }
    Ok(())
}

fn provider_cmd(action: &str) -> Result<(), String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    match action {
        "list" => {
            for p in store.list_providers().map_err(|e| e.to_string())? {
                // key_env 脱敏：只显变量名，泄露形态告警不打印值（与 neobot 同律）。
                let key_show = if p.key_env.is_empty() {
                    "-".to_owned()
                } else if neotrix_neobot::Provider::looks_like_secret(&p.key_env) {
                    "!!PLAINTEXT-LEAK!!(export 变量后重填)".to_owned()
                } else {
                    p.key_env.clone()
                };
                println!(
                    "{} {} model={} key_env={} {}",
                    if p.enabled { "[on]" } else { "[off]" },
                    p.name,
                    if p.model.is_empty() { "-" } else { &p.model },
                    key_show,
                    p.base_url,
                );
            }
            Ok(())
        }
        other => Err(format!("unknown provider action '{other}' (list)")),
    }
}

fn core(
    action: &str,
    base_url: Option<&str>,
    model: Option<&str>,
    key_env: Option<&str>,
) -> Result<(), String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    match action {
        "status" => match neotrix_neobot::core_status(&store).map_err(|e| e.to_string())? {
            neotrix_neobot::CoreStatus::Unpaired => {
                println!("neotrix dialog core: unpaired (local-only)");
                Ok(())
            }
            neotrix_neobot::CoreStatus::Offline { pair, reason } => {
                println!(
                    "neotrix dialog core: paired but offline (model={} at {}, reason={})",
                    pair.model, pair.base_url, reason
                );
                Ok(())
            }
            neotrix_neobot::CoreStatus::Online { pair, models, latency_ms, crystal_version, tool_count } => {
                println!(
                    "neotrix dialog core: soul online ({} models, model={} at {}, {}ms, crystal_version={} tools={})",
                    models, pair.model, pair.base_url, latency_ms, crystal_version, tool_count
                );
                Ok(())
            }
        },
        "pair" => {
            let base = base_url.unwrap_or("http://127.0.0.1:3000/v1");
            let (pair, count) = neotrix_neobot::pair_core(
                &store,
                base,
                model.unwrap_or("neotrix-crystal"),
                key_env.unwrap_or("CRYSTAL_TOKEN"),
            )
            .map_err(|e| e.to_string())?;
            println!(
                "neotrix dialog core paired: soul embedded ({} models at {}, model={})",
                count, pair.base_url, pair.model
            );
            Ok(())
        }
        "unpair" => {
            let removed = neotrix_neobot::unpair_core(&store).map_err(|e| e.to_string())?;
            println!(
                "neotrix dialog core unpaired: {}",
                if removed { "soul removed, back to local-only" } else { "already local-only" }
            );
            Ok(())
        }
        other => Err(format!("unknown core action '{other}' (status|pair|unpair)")),
    }
}

fn convo(action: &str) -> Result<(), String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    match action {
        "list" => {
            for c in store.list_conversations().map_err(|e| e.to_string())? {
                println!("{} [{}] {} members={}", c.id, c.kind, c.title, c.members.join(","));
            }
            Ok(())
        }
        other => Err(format!("unknown convo action '{other}' (list)")),
    }
}

fn task(action: &str) -> Result<(), String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    match action {
        "list" => {
            for t in store.list_tasks(50).map_err(|e| e.to_string())? {
                println!("{} [{}] {}", t.id, t.status.as_str(), t.title);
            }
            Ok(())
        }
        other => Err(format!("unknown task action '{other}' (list)")),
    }
}
