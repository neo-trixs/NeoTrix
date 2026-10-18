//! # ntcode — NeoTrix 对话终端（产品名）
//!
//! ```text
//! ntcode "接入支付功能" [--model provider/model] [--max-rounds 3] [--line]
//! ```
//!
//! goal → 晶体智能拆解 → 池免费模型智能调用 → JEV 融合 →
//! 内需摆上本终端 → 你回车回复 → 回灌重熔 → 收敛/挂起/超轮。
//! 模型选择回到池子：`--model` 定点，否则发现 opencode 免费档进池轮转调用。
//! 形态：TTY 下默认全屏 TUI（借鉴 Claude Code / opencode），管道/CI 或 `--line` 走行式。
//! 退出码：0 收敛 / 2 人沉默挂起 / 3 打满轮次 / 4 熔断 / 5 崩溃 / 1 参数错误。

use neotrix::l1_action::nt_dialogue_tui::NtTuiHuman;
use neotrix::l1_action::nt_free_pool::NtFreePoolAsk;
use neotrix::l1_action::nt_io::nt_io_provider::catalog::cli_free_source::CliFreeSource;
use neotrix::l1_action::nt_io::nt_io_provider::catalog::model_pool::{ModelSource, UnifiedModelPool};
use neotrix::l1_action::nt_act::nt_act_dev_tools::{
    load_external_cli_into, cli_descriptors_from_registry, find_cli_agent_by_name,
};
use neotrix::l1_action::nt_act::nt_act_dev_tools::external_cli_plugins::ensure_agent_args_need_agent;
use neotrix::l1_action::nt_io::nt_io_plugin::registry::global_registry;
use neotrix::l1_action::nt_io::nt_io_plugin::capability_plugins::{
    builtin_capability_plugins, model_sources_from_registry,
};
use neotrix::l1_action::nt_model_cli::NtModelCliAsk;
use neotrix::l1_action::nt_stdin_human::NtStdinHuman;
use neotrix::l5_cognition::nt_crystal_core::{
    CrystalCore, NtInnerLoop, NtLlmAsk, NtLoopStatus, NtTaskLoopConfig,
};
use neotrix::l5_cognition::nt_crystal_core::nt_crystal_dialogue::{NtRunUsage, ParkedLoop};
use neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::{
    MoltScan, NewbornGate, NewbornVerdict,
};
use std::path::PathBuf;
use std::time::Duration;

/// 最后兜底的免费模型（已验证显式 -m 可通；发现与定点全空时用）。
/// 注意：这是资源标识字符串，不是类型名；随时可被 --model 覆盖。
///
/// 2026-10-08 修正：原值 `opencode/mimo-v2.5-free` **已被后端下架** ——
/// 实测 `opencode models | grep -c 'mimo-v2.5-free$'` = **0**，
/// 活的是 `opencode/mimo-v2.6-flash-free`。继续指着旧名 = 「池空时的最后手段」
/// 必然打空。⚠️ 这类**资源标识漂移**是硬编码常量，⛔ 现有门
/// （layer-deps / feature-gates / claims-numbers）全都管不到；
/// 复核方式：`opencode models` 跑一遍，对比本常量。
const FALLBACK_FREE_MODEL: &str = "opencode/mimo-v2.6-flash-free";

struct Args {
    goal: String,
    model: Option<String>,
    max_rounds: usize,
    timeout_secs: u64,
    workdir: Option<PathBuf>,
    max_subtasks: usize,
    tui: bool,
    line: bool,
    /// Reasoning 调用预算（None=不限；0 也视为不限，与配置语义一致）。
    max_reasoning_calls: Option<usize>,
    agent: Option<String>,
    /// 透传给外部 CLI 插件的启动参数（F1）：按出现顺序累积、重复可给多次，
    /// 追加在 descriptor 的 `args` 之后。⛔ 只对 `--agent` 路径生效。
    agent_args: Vec<String>,
    /// C-2：挂起（Stalled）快照落盘路径（路径注入，不碰家目录 env）。
    park_file: Option<PathBuf>,
    /// C-2：从快照续跑（drive_parked；载入失败 fail-fast）。
    resume_park: Option<PathBuf>,
}

fn usage() -> &'static str {
    "用法: ntcode \"<目标>\" [--model provider/model] [--max-rounds N] [--timeout-secs N] [--workdir PATH] [--max-subtasks N] [--max-reasoning-calls N(0=不限)] [--tui|--line]\n\
     不指定 --model 则发现 opencode 免费档进池轮转调用；NEOTRIX_DIALOGUE_MODEL 可指定默认模型。\n\
     TTY 下默认全屏 TUI；--line 强制行式；管道/CI 自动回退行式。\n\
     交互式外部 agent 直接以 ntcode --agent <name> [--workdir PATH] 启动（不进模型池）。\n\
     可用 agent 即插件目录（`$NEOTRIX_PLUGINS_DIR` 或 `~/.config/neotrix/plugins/*.json`）\n\
     里 descriptor 声明的条目；目录为空时 --agent 无可用目标。\n\
     --agent-arg ARG 追加传给该插件的启动参数（可重复，按出现顺序累积），\
     例：--agent-arg --continue --agent-arg <会话id>。缺 --agent 时给 --agent-arg 会报错。\n\
     注意交互式 agent 只认继承来的工作目录：想续接哪个项目的会话，\
     就必须让 cwd 落在那个目录上。descriptor 里的 cwd 钉死默认项目，\
     而 --workdir 优先级更高、会顶掉它 —— 用 --workdir 覆盖等于换了一个项目历史。"
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut goal_parts = Vec::new();
    let mut model: Option<String> = std::env::var("NEOTRIX_DIALOGUE_MODEL").ok();
    let mut max_rounds = 3usize;
    let mut timeout_secs = 300u64;
    let mut workdir: Option<PathBuf> = None;
    let mut max_subtasks = 5usize;
    let mut max_reasoning_calls: Option<usize> = None;
    let mut tui = false;
    let mut line = false;
    let mut agent: Option<String> = None;
    let mut agent_args: Vec<String> = Vec::new();
    let mut park_file: Option<PathBuf> = None;
    let mut resume_park: Option<PathBuf> = None;

    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--help" | "-h" => return Err(usage().to_string()),
            "--tui" => {
                tui = true;
            }
            "--line" => {
                line = true;
            }
            "--park-file" => {
                i += 1;
                park_file = Some(PathBuf::from(
                    argv.get(i)
                        .ok_or_else(|| "--park-file 缺参数".to_string())?
                        .clone(),
                ));
            }
            "--resume-park" => {
                i += 1;
                resume_park = Some(PathBuf::from(
                    argv.get(i)
                        .ok_or_else(|| "--resume-park 缺参数".to_string())?
                        .clone(),
                ));
            }
            "--model" => {
                i += 1;
                model = Some(
                    argv.get(i)
                        .ok_or_else(|| "--model 缺参数".to_string())?
                        .clone(),
                );
            }
            "--max-rounds" => {
                i += 1;
                max_rounds = argv
                    .get(i)
                    .ok_or_else(|| "--max-rounds 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--max-rounds 不是数字".to_string())?
                    .max(1);
            }
            "--timeout-secs" => {
                i += 1;
                timeout_secs = argv
                    .get(i)
                    .ok_or_else(|| "--timeout-secs 缺参数".to_string())?
                    .parse::<u64>()
                    .map_err(|_| "--timeout-secs 不是数字".to_string())?
                    .max(10);
            }
            "--workdir" => {
                i += 1;
                workdir = Some(PathBuf::from(
                    argv.get(i)
                        .ok_or_else(|| "--workdir 缺参数".to_string())?,
                ));
            }
            "--max-subtasks" => {
                i += 1;
                max_subtasks = argv
                    .get(i)
                    .ok_or_else(|| "--max-subtasks 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--max-subtasks 不是数字".to_string())?
                    .max(1);
            }
            "--max-reasoning-calls" => {
                i += 1;
                let n = argv
                    .get(i)
                    .ok_or_else(|| "--max-reasoning-calls 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--max-reasoning-calls 不是数字".to_string())?;
                max_reasoning_calls = if n == 0 { None } else { Some(n) };
            }
            "--agent" => {
                i += 1;
                agent = Some(
                    argv.get(i)
                        .ok_or_else(|| "--agent 缺参数".to_string())?
                        .clone(),
                );
            }
            // F1：调用方透传参数（可重复，按出现顺序累积）。
            // ⚠️ 与 `--model` 等既有 flag 的隔离靠两点，缺一不可：
            //   ① 本 arm 在下面那个「`starts_with('-')` ⇒ 未知参数」的兜底 arm
            //      **之前**，所以 `--agent-arg` 自己不会落进兜底报错；
            //   ② 取值走 `i += 1` 直接吃掉下一个 argv 元素并**原样**存下，
            //      值里即便长得像既有 flag（如 `--model`）也**只当字符串**，
            //      不会再被 match 解析一次 ⇒ 绝不会被既有 flag 抢走。
            "--agent-arg" => {
                i += 1;
                agent_args.push(
                    argv.get(i)
                        .ok_or_else(|| "--agent-arg 缺参数".to_string())?
                        .clone(),
                );
            }
            other if other.starts_with('-') => {
                return Err(format!("未知参数 {other}\n{usage}", usage = usage()));
            }
            positional => goal_parts.push(positional.to_string()),
        }
        i += 1;
    }

    if goal_parts.is_empty() && agent.is_none() {
        return Err(usage().to_string());
    }
    // F1：透传参数只对 `--agent` 路径生效 ⇒ 缺 `--agent` 直接报错（⛔ 不静默忽略：
    // 模型池/chat 那条线根本不 spawn 插件，静默忽略会让用户以为参数传进去了）。
    ensure_agent_args_need_agent(agent.as_deref(), &agent_args)?;
    Ok(Args {
        goal: goal_parts.join(" "),
        model,
        max_rounds,
        timeout_secs,
        workdir,
        max_subtasks,
        tui,
        line,
        max_reasoning_calls,
        agent,
        agent_args,
        park_file,
        resume_park,
    })
}

/// 从共享 PluginRegistry 取回全部 `capability="model_source"` 的真实 source。
///
/// 这是统一接入口的取物口（registry 是唯一登记处）；取不到时返回 `None`
/// 交由调用方报错，而不是静默回退到「自己 new 一份」——后者会让 registry
/// 的登记失去意义（登记什么就跑什么）。
fn rt_sources() -> Option<Vec<std::sync::Arc<dyn ModelSource>>> {
    let rt = tokio::runtime::Runtime::new().ok()?;
    let sources = rt.block_on(model_sources_from_registry(&global_registry()));
    if sources.is_empty() {
        None
    } else {
        Some(sources)
    }
}

/// T5：构 `/skills` 菜单与 `/名` 手势注入用的技能简报（bin 侧转换——
/// TUI 不引 `skill_loader` 类型，层界见 `DESIGN-NEOCODE-T5-SKILL-2026-10-17.md`
/// §T5-5）。
///
/// `menu_skills()` ＝索引用户面→legacy 回退（`user_invocable` 过滤）；
/// 取不到＝空清单（`/skills` 显示引导行，不报错、不挡启动）。
fn nt_t5_menu_skills() -> Vec<neotrix::l1_action::nt_tui_app::NtSkillBrief> {
    neotrix::skill_loader::menu_skills()
        .into_iter()
        .map(|s| {
            let scope = neotrix::skill_loader::skill_source_label(&s.path).map(|l| l.to_string());
            neotrix::l1_action::nt_tui_app::NtSkillBrief {
                name: s.name,
                description: s.description,
                path: s.path,
                scope,
            }
        })
        .collect()
}

/// B-4：装载默认配置文件的改键表（缺/坏文件即默认表——永不挡启动）。
///
/// 文件与 `neocode config` 同一份（`~/.config/neotrix/neocode.toml`）；
/// TUI 主路径与回退行式共用本次装载（单次读盘，两路同源）。
fn load_keymap_from_config() -> nt_neocode_rules::Keymap {
    dirs::home_dir()
        .map(|h| h.join(".config").join("neotrix").join("neocode.toml"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| nt_neocode_rules::parse_config(&t).ok())
        .map(|f| nt_neocode_rules::apply_keymap(&nt_neocode_rules::Keymap::defaults(), &f).0)
        .unwrap_or_else(nt_neocode_rules::Keymap::defaults)
}

/// P0-1 v2：装载 hooks 表（全事件 spec，发射点按事件过滤）＋托管令生效值
/// ——与 keymap 同 path、同 fail-soft 语义（缺/坏文件即空表，永不挡启动）。
///
/// 装载期注记（未接线事件／if 无工具上下文／async 降级）打 stderr——此刻
/// 终端尚未进 alt-screen（`run_tui_session` 前），见即明（DESIGN §D8.7）。
fn load_hooks_from_config() -> (Vec<nt_neocode_rules::HookHandlerSpec>, bool) {
    let f = dirs::home_dir()
        .map(|h| h.join(".config").join("neotrix").join("neocode.toml"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| nt_neocode_rules::parse_config(&t).ok());
    let managed_only = neotrix::l1_action::nt_hook_exec::managed_only_from_requirements();
    match f {
        Some(f) => {
            for n in nt_neocode_rules::hook_config_notes(&f) {
                eprintln!("ntcode hooks：{n}");
            }
            (f.hooks, managed_only)
        }
        None => (Vec::new(), managed_only),
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", usage());
        std::process::exit(0);
    }
    let args = match parse_args(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    // 外部 CLI descriptor 插件并入统一共享注册表（在 `--agent` 之前，
    // 否则 `find_cli_agent_by_name` 查的是一个空表 —— 「登记什么就跑什么」
    // 的语义要求 registry 先于一切消费方调用而被填充）。
    {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(_) => {
                std::process::exit(1);
            }
        };
        let _ = rt.block_on(load_external_cli_into(&global_registry()));
        let _ = rt
            .block_on(global_registry().load_batch(builtin_capability_plugins()));
    }

    // 交互式外部 agent 插件（descriptor 驱动，热插拔）：不进模型池，不伪装成 chat
    if let Some(name) = &args.agent {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(_) => {
                std::process::exit(1);
            }
        };
        match rt.block_on(find_cli_agent_by_name(&global_registry(), name)) {
            Some(mut p) => {
                // F0：`--workdir` 覆盖 descriptor 自带的 cwd —— CLI 给了以 CLI 为准，
                // 没给才沿用 descriptor 的。⛔ 注意它**只影响 spawn，不影响探活**：
                // `probe_available → run_capture → capture_model_command →
                // run_with_timeout`（`l2_perception/nt_world/social_access/probe.rs`）
                // 全程只有 `Command::new(cmd).args(..)`，**从不调 `current_dir`**。
                // ⇒ 探活跑在 ntcode 自己的 cwd 上。
                // 2026-10-08 更正：此处原注释写「放在 probe 之前，使探活与真正 spawn
                // 跑在同一工作目录」，那是**假的**（R46 文档声称已做而实现从未入库）。
                // 对 `--version` 无害（版本号与 cwd 无关），但别把它当保证。
                p.merge_cli_workdir(args.workdir.as_deref());
                if !p.probe_available() {
                    eprintln!("插件 `{name}` 探活失败（--version 不可用）。");
                    std::process::exit(1);
                }
                // F1：透传参数只走 `launch_with`，**不**参与上面那步探活 ——
                // 探活只跑 descriptor 的 `probe_args`（如 `--version`），
                // 而 `--continue <会话id>` 是一次性会话参数，混进探活会把
                // 「CLI 装不上」误判成「插件不可用」。
                let mut child = match p.launch_with(&args.agent_args) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("启动插件 `{name}` 失败：{e}");
                        std::process::exit(1);
                    }
                };
                let status = child.wait().ok();
                println!("\n(`{name}` 已退出：{:?})", status);
                std::process::exit(0);
            }
            None => {
                let names: Vec<String> = rt
                    .block_on(cli_descriptors_from_registry(&global_registry()))
                    .into_iter()
                    .map(|p| p.name)
                    .collect();
                if names.is_empty() {
                    eprintln!("未找到任何 CLI 插件（registry 未登记 cli 能力）。");
                } else {
                    eprintln!("未知插件 `{name}`。已安装：{}", names.join(", "));
                }
                std::process::exit(1);
            }
        }
    }

    // 磁盘有记忆就载入，没有就新建（两条路都不 panic）
    let mut core = match CrystalCore::load() {
        Ok(c) => {
            println!("已载入晶体记忆。");
            c
        }
        Err(_) => {
            println!("无晶体记忆文件，从空晶体启动。");
            CrystalCore::new("nt-dialogue")
        }
    };

    // 模型选择回到池子：定点 or 发现免费档进池轮转，兜底默认。
    // 返回（问答桥，池共享句柄，池展示行，选择器模型）：TUI 事件驱动与行式共用。
    let (ask, pool_arc, pool_lines, picker_models): (
        std::sync::Arc<dyn NtLlmAsk>,
        Option<std::sync::Arc<NtFreePoolAsk>>,
        Vec<String>,
        Vec<String>,
    ) = match &args.model {
        Some(m) => {
            // 若模型定点的主名是某个「交互 CLI 插件」的名字，说明它是
            // 会话型 agent，不能当 chat completion 路由——显式报错并指引到
            // `--agent`，不要维 fallback 装进 headless 执行器。
            let (probe,) = (m.split('/').next().unwrap_or(m),);
            // 守门查共享 registry（capability=cli_agent），不直读 plugins 目录：
            // 这条 CLI 能力也要服从「登记什么就拦什么」。
            let is_cli_agent = {
                let rt = tokio::runtime::Runtime::new().ok();
                match rt {
                    Some(rt) => rt
                        .block_on(cli_descriptors_from_registry(&global_registry()))
                        .iter()
                        .any(|p| p.name == probe && p.mode == "interactive"),
                    None => false,
                }
            };
            if is_cli_agent {
                eprintln!(
                    "「{m}」是交互 CLI agent 插件，不能用于 chat completion。\n\
                     请改用 `ntcode --agent {probe}` 启动它。"
                );
                std::process::exit(1);
            }
            let mut op = NtModelCliAsk::new()
                .with_model(m.clone())
                .with_timeout(Duration::from_secs(args.timeout_secs));
            if let Some(dir) = &args.workdir {
                op = op.with_workdir(dir.clone());
            }
            println!("问答模型（定点）：{m}");
            (
                std::sync::Arc::new(op),
                None,
                vec![format!("定点 {m}")],
                vec![m.clone()],
            )
        }
        None => {
            // 统一接入口：池的 source 全部来自 PluginRegistry（capability=
            // "model_source"）交回的共享实例，ntcode 不再自行 new —— 故此处
            // registry 登记了什么，池就跑什么（含 opencode 的 cli-free 源）。
            let pool = match rt_sources() {
                Some(sources) => UnifiedModelPool::from_registry_sources(sources),
                None => {
                    eprintln!("PluginRegistry 未提供任何 model_source，请检查注册步骤。");
                    std::process::exit(1);
                }
            };
            let entries = pool.refresh();
            println!("模型池统一清单（{} 个）：", entries.len());
            let mut order: Vec<&str> = Vec::new();
            let mut by_source: std::collections::HashMap<&str, Vec<&str>> =
                std::collections::HashMap::new();
            for e in &entries {
                by_source
                    .entry(e.source.as_str())
                    .or_default()
                    .push(e.id.as_str());
                if !order.contains(&e.source.as_str()) {
                    order.push(e.source.as_str());
                }
            }
            for s in order {
                if let Some(ids) = by_source.get(s) {
                    let show: Vec<&str> = ids.iter().take(8).copied().collect();
                    let more = if ids.len() > 8 {
                        format!(" 等{}个", ids.len() - 8)
                    } else {
                        String::new()
                    };
                    println!("  [{s}] {}个：{}{more}", ids.len(), show.join(", "));
                }
            }
            let cli_ids: Vec<String> = entries
                .iter()
                .filter(|e| e.is_free && e.source == "cli-free")
                .map(|e| e.id.clone())
                .collect();
            if cli_ids.is_empty() {
                // 诊断：发现源不可用还是真的无免费模型（第一单曾踩空，原因未定位）
                let available = CliFreeSource::new().is_available();
                println!("池中无可直接调用的免费模型（发现源可用：{available}）。");
                // 兜底定点：默认路由曾报服务端错，显式 -m 已验证可通；
                // 仅为最后手段，可被 --model / NEOTRIX_DIALOGUE_MODEL 覆盖。
                let mut op = NtModelCliAsk::new()
                    .with_model(FALLBACK_FREE_MODEL)
                    .with_timeout(Duration::from_secs(args.timeout_secs));
                if let Some(dir) = &args.workdir {
                    op = op.with_workdir(dir.clone());
                }
                println!("回退定点免费模型：{FALLBACK_FREE_MODEL}");
                (
                    std::sync::Arc::new(op),
                    None,
                    vec![format!("回退 {FALLBACK_FREE_MODEL}")],
                    vec![FALLBACK_FREE_MODEL.to_string()],
                )
            } else {
                println!("池免费模型 {} 个轮转调用：{}",
                    cli_ids.len(),
                    cli_ids.join(", "));
                let mut fp = NtFreePoolAsk::new(cli_ids.clone())
                    .with_timeout(Duration::from_secs(args.timeout_secs));
                if let Some(dir) = &args.workdir {
                    fp = fp.with_workdir(dir.clone());
                }
                let pool_line = format!("cli-free×{}", cli_ids.len());
                let msgs: Vec<String> = cli_ids
                    .iter()
                    .map(|id| format!("池 {id}"))
                    .collect();
                let arc = std::sync::Arc::new(fp);
                (
                    arc.clone() as std::sync::Arc<dyn NtLlmAsk>,
                    Some(arc),
                    std::iter::once(pool_line).chain(msgs).collect(),
                    cli_ids,
                )
            }
        }
    };

    let config = NtTaskLoopConfig {
        max_subtasks: args.max_subtasks,
        // R-P79 生产接线：晶体星图指引随任务闭环生效（按图索引执行，
        // 星辰候选 provenance `Star:<id>`，证据双锚可询）。
        star_guidance: true,
        // Loop Engineering 预算纪律：Reasoning 调用上限（None=不限）。
        max_reasoning_calls: args.max_reasoning_calls,
        ..NtTaskLoopConfig::default()
    };
    // advisory 呈现用（config 稍后被 move 进分支，此处先拷一份；Option<usize> 是 Copy）。
    let reasoning_cap = config.max_reasoning_calls;
    // 人：TTY 默认全屏 TUI（--line 强制行式）。
    // v2 事件驱动（工作线程 + 实时渲染 + Esc 取消）；终端建失败自动回退 v1 行式。
    use std::io::IsTerminal;
    let use_tui = if args.line {
        false
    } else if args.tui {
        true
    } else {
        std::io::stdout().is_terminal()
    };
    // B-4：改键表一次装载（TUI 主路径与回退行式共用；缺/坏文件即默认表）。
    let keymap = load_keymap_from_config();
    // P0-1 v2：hooks 一次装载（TUI 四会话事件用；行式无会话面不发——§D8.6）。
    let (hooks, hooks_managed_only) = load_hooks_from_config();
    let outcome = if use_tui {
        let history = Vec::new();
        match neotrix::l1_action::nt_tui_app::run_tui_session(
            args.goal.clone(),
            core,
            ask.clone(),
            pool_arc.unwrap_or_else(|| {
                std::sync::Arc::new(NtFreePoolAsk::new(picker_models.clone()))
            }),
            pool_lines.clone(),
            history,
            config,
            args.max_rounds,
            nt_t5_menu_skills(),
            keymap.clone(),
            hooks,
            hooks_managed_only,
        ) {
            Ok((outcome, core_back)) => {
                core = core_back;
                outcome
            }
            Err(boxed) => {
                let (e, core_back) = *boxed;
                core = core_back;
                eprintln!("TUI 启动失败（{e}），回退行式。");
                // B11：改键持久接线（配置文件→TUI；缺/坏文件即默认表，不挡回退）。
                // B-4：装载已上移至 `use_tui` 前（主/回退两路同源，不再二次读盘）。
                // P0-2b 余项：批准跨进程档案挂 `~/.config/neotrix` 同族目录
                // （无家目录即 None＝纯进程内，v1 行为不变）。
                let tui_human = NtTuiHuman::new(pool_lines.first().cloned().unwrap_or_default())
                    .with_keymap(keymap)
                    .with_approval_file(dirs::home_dir().map(|h| {
                        h.join(".config").join("neotrix").join(format!(
                            "neocode-tui{}",
                            neotrix::l1_action::nt_dialogue_tui::APPROVAL_FILE_SUFFIX
                        ))
                    }));
                NtInnerLoop::new(config, args.max_rounds).drive(
                    &args.goal,
                    &mut core,
                    ask.as_ref(),
                    &tui_human,
                )
            }
        }
    } else if let Some(park_path) = args.resume_park.as_deref() {
        // C-2：从 park 快照续跑（drive_parked）—— 载入失败即 fail-fast，不做“假装续上”的空轮。
        if use_tui {
            println!("park：续跑走行式（TUI×续跑合成未做，shortcut）。");
        }
        match ParkedLoop::load(park_path) {
            Ok(parked) => {
                println!(
                    "park：从快照续跑 {park_path:?}（rounds_done={} breaker_streak={}）",
                    parked.rounds_done, parked.breaker_streak
                );
                let human = NtStdinHuman::new();
                NtInnerLoop::new(config, args.max_rounds).drive_parked(
                    &args.goal,
                    &mut core,
                    ask.as_ref(),
                    &human,
                    None,
                    parked,
                )
            }
            Err(e) => {
                eprintln!("park：快照读取失败 {park_path:?}：{e}");
                std::process::exit(1);
            }
        }
    } else {
        let human = NtStdinHuman::new();
        NtInnerLoop::new(config, args.max_rounds).drive(&args.goal, &mut core, ask.as_ref(), &human)
    };

    // 记忆落盘：循环已写回内存，这里显式持久化（失败如实打印，不改退出码）
    match NtInnerLoop::persist(&core) {
        Ok(()) => println!("晶体记忆已落盘。"),
        Err(e) => eprintln!("晶体记忆落盘失败：{e}"),
    }
    // C-2：挂起快照落盘（显式路径注入；失败如实打印，不改退出码）。
    if let (Some(path), Some(parked)) = (&args.park_file, &outcome.parked) {
        match parked.persist(path) {
            Ok(()) => println!("park：挂起快照已落盘 {path:?}（--resume-park <path> 续跑）"),
            Err(e) => eprintln!("park：快照落盘失败 {path:?}：{e}"),
        }
    }

    // 晶体更新 advisory（dry-run 只报不删，不改退出码）：
    // 蜕皮候选 = quality/confidence < 0.30 的弱记忆，调用方自行裁决删留。
    {
        let molts = MoltScan::scan(&core.experience.episodes, &core.knowledge.theories, 0.3);
        if molts.is_empty() {
            println!("蜕皮扫描：无弱记忆（floor 0.30）。");
        } else if let Some(top) = molts.first() {
            println!(
                "蜕皮扫描：{} 个弱记忆候选（dry-run，未删），最弱 {}（{:.2}）。",
                molts.len(),
                top.id,
                top.score
            );
        }
    }

    // 新生标准路线 advisory（只报不建，不改退出码）：
    // 以目标为 pattern，以高质量情境（quality ≥ 0.6，即 suggest 实际采用集）
    // 为既有，以其计数为存活槽 —— 与推理侧同一口径，无第二套定义。
    {
        let live_ctx: Vec<String> = core
            .experience
            .episodes
            .iter()
            .filter(|e| e.quality >= 0.6)
            .map(|e| e.context.clone())
            .collect();
        let verdict =
            NewbornGate::default().admit(&args.goal, &live_ctx, live_ctx.len());
        match verdict {
            NewbornVerdict::Admit { novelty, level } => println!(
                "新生路线：目标新颖度 {:.2}（{}），建议开新槽并入后续任务。",
                novelty,
                level.label()
            ),
            NewbornVerdict::Similar { best, novelty } => println!(
                "新生路线：目标贴近既有情境（新颖度 {:.2}），建议并入「{}」不另开槽。",
                novelty,
                if best.is_empty() { "（空）" } else { best.as_str() }
            ),
            NewbornVerdict::Capped { live, cap } => println!("新生路线：存活槽已满（{live}/{cap}），建议先蜕皮再新生。"),
        }
    }

    println!("\n══ 对话实录 ══");
    for line in &outcome.transcript {
        println!("{line}");
    }
    // 预算计量呈现（Loop Engineering：每轮开销可见，不改退出码）。
    // 口径见 `estimate_run_tokens`（prompt 侧估计，输出未知故为下界）。
    {
        use neotrix::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::estimate_run_tokens;
        let est = estimate_run_tokens(&args.goal, &outcome.report.subtasks);
        let reasoning_done = outcome
            .report
            .answers
            .iter()
            .filter(|a| a.model != "crystal-memory")
            .count();
        let cap_note = match reasoning_cap {
            Some(m) => format!("{reasoning_done}/{m}"),
            None => format!("{reasoning_done}/∞"),
        };
        println!("预算：prompt 侧估计约 {est} tokens，Reasoning 调用 {cap_note}。");
    }
    println!("终态：{:?}（{} 轮）", outcome.status, outcome.rounds);
    // ★ P0-3 用量账本：终态后由本层上报实测用量行（`neocode run` 是跨进程父层，
    // 拿不到本轮真值 ⇒ 由拥有数据的本进程实喂；与晶体 Episode 审计行同字段同序）。
    println!("{}", usage_line(&outcome.usage, args.max_rounds));
    if !outcome.report.fused.text.is_empty() {
        println!(
            "融合结论（置信 {:.2}）：{}",
            outcome.report.fused.confidence, outcome.report.fused.text
        );
    }

    std::process::exit(match outcome.status {
        NtLoopStatus::Converged => 0,
        NtLoopStatus::Stalled => 2,
        NtLoopStatus::MaxRounds => 3,
        NtLoopStatus::BreakerTripped => 4,
        NtLoopStatus::Crashed => 5,
    });
}

/// 用量账本行（P0-3）：与 `nt_crystal_dialogue::record_outcome` 的 Episode 审计行
/// **同字段同序**（单一格式，供账本按 `[usage:` grep 回看）。
/// `max_rounds` 是预算帽（真值）；其余字段全部由轮循环实喂，不设占位零。
fn usage_line(u: &NtRunUsage, max_rounds: usize) -> String {
    format!(
        "[usage: rounds={}/max={} prompts={} demands_shown={} replies={} approvals={} rejections={} tokens_in={} tokens_out={} duration_ms={}ms]",
        u.rounds, max_rounds, u.prompts, u.demands_shown, u.replies,
        u.approvals, u.rejections, u.tokens_in, u.tokens_out, u.duration_ms
    )
}

/// F1 的命令行层测试（`cargo test -p neotrix --bin ntcode`）。
///
/// 为什么需要单独一层：`external_cli_plugins.rs` 里那几条钉住的是**透传语义**
/// （顺序累积 / 不污染 probe / 只对 agent 生效），而**这一层**钉的是 argv 解析
/// 本身 —— 缺参数要报错、值不能被既有 flag 二次解析、按出现顺序累积。
/// `parse_args` 在 bin 里，`--lib` 测试**永远编译不到它** ⇒ 不补这一层，
/// 参数解析就是零覆盖。
#[cfg(test)]
mod tests {
    use super::*;

    /// 构造 argv（补上 argv[0]，parse_args 从 i=1 开始）。
    fn argv_of(items: &[&str]) -> Vec<String> {
        std::iter::once("ntcode")
            .chain(items.iter().copied())
            .map(|s| s.to_string())
            .collect()
    }

    fn parse_ok(items: &[&str]) -> Args {
        match parse_args(&argv_of(items)) {
            Ok(a) => a,
            Err(e) => panic!("parse_args({items:?}) 应当成功，却报错：{e}"),
        }
    }

    fn parse_err(items: &[&str]) -> String {
        match parse_args(&argv_of(items)) {
            Ok(a) => panic!(
                "parse_args({items:?}) 应当报错，却成功（agent_args={:?} model={:?}）",
                a.agent_args, a.model
            ),
            Err(e) => e,
        }
    }

    /// F1 ③：多个 `--agent-arg` **按出现顺序**累积，重复的不去重、不排序。
    ///
    /// 为什么可能失败：任何一次「覆盖而非追加」「排序」「去重」「只保留最后一个」
    /// 都会让下面这条变红。
    #[test]
    fn agent_args_accumulate_in_occurrence_order() {
        let a = parse_ok(&[
            "--agent",
            "demoagent",
            "--agent-arg",
            "--continue",
            "--agent-arg",
            "conv-42",
            "--agent-arg",
            "--continue",
            "--agent-arg",
            "conv-7",
        ]);
        assert_eq!(
            a.agent_args,
            vec!["--continue", "conv-42", "--continue", "conv-7"],
            "透传参数必须按出现顺序累积、保留重复项"
        );
        assert_eq!(a.agent.as_deref(), Some("demoagent"), "--agent 不该被透传参数影响");
    }

    /// F1 ①：缺参数必须报错，且错误信息指名 `--agent-arg`（不是笼统的「未知参数」）。
    ///
    /// 为什么可能失败：漏掉 `ok_or_else` 会让 `argv.get(i)` 变成 `None` 解引用
    /// ⇒ panic 而非返回 Err；或者错误信息退化成兜底 arm 的「未知参数 --agent-arg」
    /// ⇒ 下面 `contains("--agent-arg 缺参数")` 变红。
    #[test]
    fn agent_arg_missing_value_is_an_error() {
        let e = parse_err(&["--agent", "demoagent", "--agent-arg"]);
        assert!(
            e.contains("--agent-arg 缺参数"),
            "缺参数必须指名 --agent-arg，实际：{e}"
        );
    }

    /// F1 ②：透传参数的值**不会被既有 flag 二次解析**。
    ///
    /// 手法：把一个**长得像既有 flag 的串**当 `--agent-arg` 的值，再跟一个真正的
    /// 模型名。若 `--agent-arg` 正确吃掉下一个 argv 元素 ⇒ `--model` 落到
    /// `agent_args` 里、`model` 不变；若它没吃掉（或被兜底 arm 当未知参数）⇒
    /// `--model` 会被 match 再解析一次，把 `x/y` 收进 `model`。
    /// ⛔ 不断言 `model == None`：`parse_args` 会拿 `NEOTRIX_DIALOGUE_MODEL` 当默认值，
    /// 断言「等于 None」会依赖环境变量 ⇒ 变成一条**可能因环境而红的假断言**。
    ///
    /// ⚠️ 2026-10-08 更正：本测试原先断言 `agent_args == ["--model", "x/y"]`，
    /// 那是**测试自己的错**：`--agent-arg` 是**单值** flag（usage 里写的就是
    /// `--agent-arg ARG`，且示例 `--agent-arg --continue --agent-arg <会话id>`
    /// 是两次出现两次传参），它只吃**下一个** argv 元素。原断言要求它贪心吃两个
    /// ⇒ 与声明的契约矛盾。实现是对的，断言是错的 —— 现按真实契约改写，
    /// 并补上「剩下的裸词去了哪」，防止有人日后用「改成贪心」来迎合旧断言。
    #[test]
    fn agent_arg_value_is_not_reparsed_as_an_ntcode_flag() {
        let a = parse_ok(&["--agent", "demoagent", "--agent-arg", "--model", "x/y"]);
        // 单值语义：`--agent-arg` 只收下紧跟其后的那一个元素。
        assert_eq!(
            a.agent_args,
            vec!["--model"],
            "--agent-arg 是单值 flag，只应吃掉紧跟其后的一个 argv 元素"
        );
        assert_ne!(
            a.model.as_deref(),
            Some("--model"),
            "`--model` 被当成了 flag 触发（应只作为 --agent-arg 的值）"
        );
        assert_ne!(
            a.model.as_deref(),
            Some("x/y"),
            "x/y 是透传参数的值，绝不能被解析成定点模型"
        );
        // 剩下的裸词合法落回 goal —— 它不是「丢失」，是被单值语义明确界定的去处。
        assert_eq!(
            a.goal, "x/y",
            "未被 --agent-arg 收下的裸词应落回 goal，而不是被静默吞掉"
        );
    }

    /// F1 ②-补：**两次** `--agent-arg` 各自带一个形似 flag 的值，且不留裸词。
    ///
    /// 为什么要有这条（2026-10-08 补）：上一条测试喂的是
    /// `[--agent-arg --model x/y]` —— `--model` 被正确收作值后，**`x/y` 变成裸词**，
    /// 于是「`x/y` 到底该落进 `agent_args` 还是落回 `goal`」变成一个
    /// **与本测试目的无关的歧义**（一度导致同一测试里出现两条互相矛盾的断言：
    /// 一条要 `goal == "x/y"`，一条要 `goal` 为空）。
    ///
    /// 正确解法不是二选一，而是**让输入不含歧义**：两个值都用 `--agent-arg` 显式传，
    /// 一个裸词都不留。这样 `goal` 必须为空、`agent_args` 必须按序收齐两个值 ——
    /// 两条断言同时成立，且各自都能在实现被改坏时真的红。
    ///
    /// 另：这条同时钉住 usage 里承诺的**多次出现按序累积**形态
    /// （`--agent-arg --continue --agent-arg <会话id>`）。
    #[test]
    fn agent_arg_takes_one_value_each_and_leaves_no_bare_word() {
        let a = parse_ok(&[
            "--agent",
            "demoagent",
            "--agent-arg",
            "--continue",
            "--agent-arg",
            "2026-10-07T11-53-48.313Z",
        ]);
        assert_eq!(
            a.agent_args,
            vec!["--continue", "2026-10-07T11-53-48.313Z"],
            "两次 --agent-arg 必须各收一个值并按出现顺序累积"
        );
        assert!(
            a.goal.is_empty(),
            "每个值都被 --agent-arg 显式收下了，不该有裸词落进 goal（实测 goal={:?}）",
            a.goal
        );
    }

    /// F1 ③-负例：给了 `--agent-arg` 却没给 `--agent` ⇒ **必须报错**。
    ///
    /// 为什么可能失败：一旦这条被放行（静默忽略），模型池/chat 那条线上
    /// `--agent-arg` 会被丢掉，而用户以为 `--continue` 传进去了。
    #[test]
    fn agent_args_without_agent_is_an_error() {
        let e = parse_err(&["做点事", "--agent-arg", "--continue"]);
        assert!(
            e.contains("--agent"),
            "错误信息要指回 --agent（让用户知道怎么改），实际：{e}"
        );
    }

    /// 反向回归：普通 goal 路径（既没 agent 也没透传）必须照旧解析成功。
    ///
    /// 为什么可能失败：把「无 agent 且无透传」也判错，会让**所有**普通
    /// `ntcode "目标"` 调用直接报错 —— 这是最容易被 F1 顺手打破的一条。
    #[test]
    fn plain_goal_path_is_unaffected() {
        let a = parse_ok(&["做点事", "--max-rounds", "2"]);
        assert_eq!(a.goal, "做点事", "goal 解析不能被 F1 影响");
        assert_eq!(a.max_rounds, 2, "既有 flag 的解析不能被 F1 影响");
        assert!(a.agent.is_none() && a.agent_args.is_empty(), "普通路径不该有 agent/透传参数");
    }

    /// `--max-reasoning-calls` 解析：正数进预算，0/缺省 = 不限（None）。
    #[test]
    fn max_reasoning_calls_parses_and_zero_means_unlimited() {
        let a = parse_ok(&["做点事", "--max-reasoning-calls", "2"]);
        assert_eq!(a.max_reasoning_calls, Some(2));
        let b = parse_ok(&["做点事", "--max-reasoning-calls", "0"]);
        assert_eq!(b.max_reasoning_calls, None, "0 必须回落到不限");
        let c = parse_ok(&["做点事"]);
        assert_eq!(c.max_reasoning_calls, None, "缺省不限，行为零变更");
    }

    /// A-1b：用量行实喂 —— 字段全部来自 NtRunUsage（非占位零），格式与晶体审计行同序。
    /// 变异探针：把 `usage_line` 任一实参换成常量（如 tokens_in: 0）⇒ 本测试红。
    #[test]
    fn usage_line_carries_real_counts() {
        let u = NtRunUsage {
            rounds: 2, prompts: 5, demands_shown: 3, replies: 2,
            approvals: 1, rejections: 1, tokens_in: 123, tokens_out: 45, duration_ms: 678,
        };
        let line = usage_line(&u, 4);
        assert!(line.contains("rounds=2/max=4"), "{line}");
        assert!(line.contains("tokens_in=123"), "{line}");
        assert!(line.contains("tokens_out=45"), "{line}");
        assert!(line.contains("duration_ms=678ms"), "{line}");
        assert!(line.contains("approvals=1"), "{line}");
        assert!(line.contains("rejections=1"), "{line}");
    }

    /// C-2：park 旗解析。
    #[test]
    fn park_flags_parse() {
        let a = parse_ok(&["做点事", "--park-file", "/tmp/park.json", "--resume-park", "/tmp/resume.json"]);
        assert_eq!(a.park_file, Some(PathBuf::from("/tmp/park.json")));
        assert_eq!(a.resume_park, Some(PathBuf::from("/tmp/resume.json")));
        let b = parse_ok(&["做点事", "--line"]);
        assert!(b.park_file.is_none() && b.resume_park.is_none());
    }
}
