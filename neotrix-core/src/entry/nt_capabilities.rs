//! capabilities — 能力统一视图（只读聚合，不执行）。
//!
//! operator 跑四个地方才看全（spine/market/crystal-plugins/skills）的问题：
//! 本命令一次列出**市场清单 × 实时可执行性 × 晶体插件**三栏。
//! - 清单（manifest）：静态声明（`market::manifest_ids`）。
//! - 实时（live）：脊柱派生的可执行性（`spine.executability`；锁中毒按未知处理）。
//! - 晶体插件：进程级注册表（`crystal_plugin_ids`）。
//! 两栏不一致（如清单有而实时无）**正是**要暴露的信息，不是 bug。
//! 执行面不动；要调用走 `capability-call`（serve）或 dialog。

use super::info;

/// `neotrix capabilities [--json]`
pub fn run_capabilities_list(json: bool) {
    use nt_core_capability_tree::{market, spine};
    // 先幂等注册，否则本进程刚起时 live 列恒为空（serve 同一教训）。
    neotrix::l1_action::nt_act::nt_act_trade::tree_dispatch::ensure_trade_dispatchers();
    // memory 层的贸易能力自己登记自己（L1 不得引 L4 ⇒ 不能在贸易层登记）。
    neotrix::l4_emotion::nt_memory::nt_trade_product_spec::ensure_product_spec_dispatcher();
    // 生产物流能力自己登记自己（清单与派发表对账门看的是 tree_dispatch.rs ⇒ 不在那里登记）。
    neotrix::l1_action::nt_act::nt_act_trade::production_logistics::ensure_production_logistics_dispatcher();
    // 金融合规能力同样在本层自注册（执行器在本层 ⇒ 登记点也在本层）。
    neotrix::l1_action::nt_act::nt_act_trade::finance_compliance::ensure_finance_compliance_dispatcher();
    // 晶体插件与 serve 同注册（两端上报同一集合；注册幂等，无执行副作用）。
    // 统一登记点（消灭逐站手写数组漂移：serve 曾登 2 个、本处登 3 个）。
    {
        use neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::register_all_crystal_plugins;
        let _ = register_all_crystal_plugins();
    }

    let ids = market::manifest_ids();
    let live: Vec<(String, String)> = match spine::global_spine().lock() {
        Err(_) => ids.iter().map(|id| (id.to_string(), "unknown(lock-poisoned)".to_string())).collect(),
        Ok(sp) => ids
            .iter()
            .map(|id| (id.to_string(), format!("{:?}", sp.executability(id))))
            .collect(),
    };
    // Phase 3b：经 bridge 收敛点取插件 id，不再穿透 nt_crystal_core::plugins:: 深路径。
    let plugins = neotrix::l5_cognition::nt_l5_core_bridge::plugin_registry::ids();

    if json {
        let caps: Vec<serde_json::Value> = ids
            .iter()
            .zip(live.iter())
            .map(|(id, (_, lv))| {
                serde_json::json!({ "id": id, "live": lv })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "capabilities": caps,
                "crystal_plugins": plugins,
            }))
            .unwrap_or_default()
        );
        return;
    }
    println!("{} neotrix capabilities (manifest × live):", info("🧩"));
    for (id, lv) in &live {
        println!("  {:<8} {}", format!("[{lv}]"), id);
    }
    if plugins.is_empty() {
        println!("  crystal plugins: (none registered in this process)");
    } else {
        println!("  crystal plugins: {}", plugins.join(", "));
    }
}
