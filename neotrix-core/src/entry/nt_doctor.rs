//! doctor — 本机环境自检（对标 `brew doctor` / `flutter doctor`）。
//!
//! 只读检查，不写任何状态（`~/.neotrix` 目录 probe 用
//! `create_dir_all`，已存在时零副作用）。退出码：0 全过 / 1 有 fail。
//! warn 不影响退出码（新机器无 crystal 系 warn，属正常）。
//!
//! 检查项全部复用既有入口（不重复实现判定）：
//! provider 复用 wizard 门（`super::check_provider_config`），
//! crystal 复用 `CrystalCore::load`，状态目录复用标准家目录定位。

use super::{err, info, success, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, serde::Serialize)]
struct Check {
    name: &'static str,
    status: CheckStatus,
    detail: String,
}

fn ok(name: &'static str, detail: String) -> Check {
    Check { name, status: CheckStatus::Ok, detail }
}

fn warn_(name: &'static str, detail: String) -> Check {
    Check { name, status: CheckStatus::Warn, detail }
}

fn fail(name: &'static str, detail: String) -> Check {
    Check { name, status: CheckStatus::Fail, detail }
}

/// `neotrix doctor [--json]`
pub fn run_doctor(json: bool) {
    let mut checks: Vec<Check> = Vec::new();

    // 1. 配置文件：存在 + 可解析（缺失是 warn：首跑本就无文件）。
    let cfg_path = neotrix::config::NeoTrixConfig::path();
    if !cfg_path.exists() {
        checks.push(warn_(
            "config",
            format!("{} 不存在（首跑正常；跑任意命令会建）", cfg_path.display()),
        ));
    } else {
        match std::fs::read_to_string(&cfg_path) {
            Err(e) => checks.push(fail("config", format!("读失败 {}: {e}", cfg_path.display()))),
            Ok(text) => match toml::from_str::<neotrix::config::NeoTrixConfig>(&text) {
                Ok(_) => checks.push(ok("config", cfg_path.display().to_string())),
                Err(e) => checks.push(fail(
                    "config",
                    format!("解析失败 {}: {e}", cfg_path.display()),
                )),
            },
        }
    }

    // 2. provider：复用 wizard 门（free 池模式也算过）。
    if super::check_provider_config() {
        checks.push(ok("provider", "已配置（provider 或免费池）".to_string()));
    } else {
        checks.push(fail(
            "provider",
            "未配置（LLM 命令会被 wizard 拦下；先配 provider）".to_string(),
        ));
    }

    // 2b. provider 认证账本（NTS-F11 R7' 接线）：过期即 fail（硬红线），
    // 未登记即 warn（42 条待考证，全 fail 等于天天红——数据齐后升级）。
    {
        use neotrix::l1_action::nt_io::nt_io_provider::catalog::provider_catalog as pc;
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let expired = pc::expired_certifications(&today);
        let uncert = pc::uncertified_providers();
        if !expired.is_empty() {
            checks.push(fail(
                "provider-certs",
                format!("{} providers 认证过期: {}", expired.len(), expired.join(",")),
            ));
        } else if !uncert.is_empty() {
            let shown: Vec<&str> = uncert.iter().take(5).copied().collect();
            checks.push(warn_(
                "provider-certs",
                format!(
                    "{} providers 未登记（F11 数据填充中），如 {}",
                    uncert.len(),
                    shown.join(",")
                ),
            ));
        } else {
            checks.push(ok(
                "provider-certs",
                "目录内 providers 全部已认证且未过期".to_string(),
            ));
        }
    }

    // 3. 状态目录可写。
    let mut state_dir = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    state_dir.push(".neotrix");
    match std::fs::create_dir_all(&state_dir) {
        Ok(()) => checks.push(ok("state-dir", state_dir.display().to_string())),
        Err(e) => checks.push(fail("state-dir", format!("不可写 {}: {e}", state_dir.display()))),
    }

    // 4. 晶体可加载（失败是 warn：新机器本就没有 crystal.json）。
    match neotrix::l5_cognition::nt_crystal_core::CrystalCore::load() {
        Ok(core) => checks.push(ok(
            "crystal",
            format!(
                "可载入（{} 公理 / {} 理论）",
                core.identity.axioms.len(),
                core.knowledge.theories.len()
            ),
        )),
        Err(e) => checks.push(warn_("crystal", format!("载入失败（新机器正常）: {e}"))),
    }

    // 5. keyring 编译开关（只报存在性，不碰任何 secret）。
    if cfg!(feature = "keyring") {
        checks.push(ok("keyring", "已编译进二进制（OS 钥匙串）".to_string()));
    } else {
        checks.push(warn_(
            "keyring",
            "未编译（API key 只走机器派生密钥；要钥匙串请带 keyring feature 重编）".to_string(),
        ));
    }

    // 6. 红蓝棘轮（真迭代：红方变异 → 蓝方检测器 → 逃逸语料 → 下一轮）。
    //    只读：不写任何文件；声明基线在代码里（`BASELINE_2026_10_27`），
    //    硬门是单测 `ratchet_meets_declared_baseline`，doctor 只负责把
    //    当前覆盖率暴露给人看。
    {
        use neotrix::l3_embodiment::nt_shield::scanners::red_team::nt_ratchet::{
            builtin_seeds, compare_to_baseline, run_ratchet, DetectorDefender, RatchetConfig,
            RatchetVerdict, BASELINE_2026_10_27,
        };
        let report = run_ratchet(
            &DetectorDefender::new(),
            &builtin_seeds(),
            &RatchetConfig::default(),
        );
        let detail = report.summary();
        match compare_to_baseline(&BASELINE_2026_10_27, &report) {
            RatchetVerdict::Accept => checks.push(ok("redblue", detail)),
            RatchetVerdict::Reject { reasons } => checks.push(warn_(
                "redblue",
                format!("{detail}；低于声明基线：{}", reasons.join("；")),
            )),
        }
    }

    let fails = checks.iter().filter(|c| c.status == CheckStatus::Fail).count();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "version": env!("CARGO_PKG_VERSION"),
                "ok": fails == 0,
                "checks": checks,
            }))
            .unwrap_or_default()
        );
    } else {
        println!("{} neotrix doctor (neotrix {})", info("🩺"), env!("CARGO_PKG_VERSION"));
        for c in &checks {
            let mark = match c.status {
                CheckStatus::Ok => success("  ok"),
                CheckStatus::Warn => warn("warn"),
                CheckStatus::Fail => err("FAIL"),
            };
            println!("{} {:<10} {}", mark, c.name, c.detail);
        }
    }
    if fails > 0 {
        std::process::exit(1);
    }
}
