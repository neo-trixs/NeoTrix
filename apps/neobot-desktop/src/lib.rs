//! NeoBot 桌面端 —— **薄壳**。
//!
//! 这里的哲学只有一句：**逻辑不搬进 app**。
//! 能力实现全在同仓 `crates/neotrix-neobot`，本 crate 只做
//! 「Tauri 命令注册」+「前端资源装配」两件接线活。
//!
//! 依据：d5413335 删除内嵌 app 的理由之一是「桌面端曾是两份同源物」。
//! 这次重建若把库的代码复制进 app，那个问题就原样回来了。

// ⛔⛔ 2026-10-09 删除 `pub const FRONTEND_DIST: &str = "../frontend/dist";`
//
// 删它的三条理由（逐条实测，不是推断）：
//
// ① **零消费方**：`rg FRONTEND_DIST` 全仓**只命中定义处一处**，没有任何读取方。
//    ⇒ 它是「声明了没人用」的常量 —— 而那正是本文件段头 `lib.rs` 反复自我批评的
//    那一类（「导出 ≠ 接入」）。
//
// ② **指向已不存在的路径**：`../frontend/dist` 属 `apps/neobot-desktop/frontend/`，
//    该树已于提交 `3f4b1d25` 整树删除（1149 文件 / 135,604 行）。
//    ⇒ 常量自那时起就是一个**指向虚空的指针**。
//
// ③ **它与真源说法矛盾**：壳真正加载哪棵树由 `tauri.conf.json` 的
//    `build.frontendDist` 决定（现为 `"neobot-ui/dist"`，自 `a56b82b0` 起）。
//    在 Rust 侧另存一份副本，只会在有人改 `tauri.conf.json` 时悄悄漂掉 ——
//    而**改错了界面上没有任何异常**（只是换了一棵树渲染）。
//
// ⇒ **真源只有一处**：`tauri.conf.json`。
//    `nt_api_contract.py` 的 D 项已按此改写（验交付链三跳），不再依赖本常量。

/// Tauri 命令层。`pub` 是为了**让集成测试够得着** ——
/// 命令函数留在 `main.rs` 里的话，`tests/` 访问不到，
/// 「命令名 → 函数 → 库」这段接线就只能在发布后才第一次被执行。
pub mod api;
pub mod commands;
pub mod core;
pub mod desktop;
pub mod menu;
pub mod pet;
pub mod platform;

/// **命令注册表（唯一真源）** —— `main.rs` 与集成测试**共用**。
///
/// ## 为什么必须共用
///
/// ⛔ 2026-10-02 的 P0 复盘教了一件事：**「命令名 → 函数 → 库」这段接线，
///    在此之前从未被任何自动化测试执行过** —— 74 个命令的 IPC 往返覆盖率 = 0%，
///    已有 74 个测试全都落在私有 helper / store / state 层。
///    注册表若只留在 `main.rs`（bin 侧），`tests/` 根本够不着它，
///    于是「测试能跑」与「命令真被注册」之间永远隔着一条没人走过的路
///    —— 漏注册不会有任何信号。⇒ 注册表进 lib、两侧展开同一个宏
///    ⇒ **漏注册，测试立刻红**。
///
/// ⛔ 刻意**不**把 `build_app` 整个泛型化搬进 lib：那会把 4 个真实插件
///    （autostart / clipboard / opener / notification）带进测试，而它们会
///    **写真实 LaunchAgent plist、改用户真实剪贴板、真开浏览器、真弹通知**。
///    这里只共享**命令清单**；插件装配仍归 `main.rs`。
#[macro_export]
macro_rules! neobot_commands {
    () => {
        tauri::generate_handler![

            neobot_desktop::core::get_cores,
            neobot_desktop::core::set_active_core,
            neobot_desktop::core::remove_core,
            neobot_desktop::core::list_backups,
            neobot_desktop::core::delete_backup,
            neobot_desktop::core::update_app_config,
            neobot_desktop::core::get_app_config,
            neobot_desktop::platform::open_external_url,
            neobot_desktop::platform::write_clipboard_text,
            neobot_desktop::platform::read_clipboard_image,
            neobot_desktop::platform::show_native_notification,
            neobot_desktop::platform::get_launch_on_login,
            neobot_desktop::platform::set_launch_on_login,
            neobot_desktop::platform::create_app_window,
            neobot_desktop::platform::remote_open_window,
            neobot_desktop::pet::move_pet_window,
            neobot_desktop::pet::list_pets,
            neobot_desktop::pet::import_pet,
            neobot_desktop::pet::get_pet_asset,
            neobot_desktop::pet::list_preset_pets,
            neobot_desktop::platform::quit_app,
            neobot_desktop::platform::reveal_data_dir,
            neobot_desktop::platform::reveal_in_folder,
            neobot_desktop::platform::open_dir,
            neobot_desktop::pet::get_pet_status,
            neobot_desktop::pet::set_pet_enabled,
            neobot_desktop::pet::set_active_pet,
            neobot_desktop::pet::set_pet_size,
            neobot_desktop::pet::get_pet_overlay_supported,
            neobot_desktop::pet::get_force_xwayland,
            neobot_desktop::pet::set_force_xwayland,
            neobot_desktop::pet::set_pet_ignore_cursor_events,
            neobot_desktop::desktop::get_runtime_info,
            neobot_desktop::desktop::runtime_ready,
            neobot_desktop::desktop::install_dependencies,
            neobot_desktop::desktop::set_language,
            // ⛔ 2026-10-09 删除 `get_dsh_theme` 注册（DSH 概念泄漏）。
            //    理由与 `desktop.rs` 处的删除说明同源：前端已不消费、
            //    实现恒返回 `Theme::System`（零信息量）、
            //    且「DSH 的主题」是别人家的概念（`FRONTEND-REBUILD` §1.6 点名要清）。
            //    ⛔ 注册与 `api.rs` 的契约条目**必须同时删** ——
            //    只删一边会让 `nt_api_contract.py` 的 A 项或 B 项立刻变红
            //    （那两项正是为「注册 ↔ 契约表双向一致」设的）。
            neobot_desktop::desktop::is_dev_build,
            neobot_desktop::desktop::log_frontend,
            neobot_desktop::desktop::read_run_logs,
            neobot_desktop::desktop::get_desktop_about,
            neobot_desktop::commands::neobot_api_specs,
            neobot_desktop::commands::neobot_api_call,
            neobot_desktop::commands::neobot_panel_publish,
            neobot_desktop::commands::neobot_panel_clear,
            neobot_desktop::commands::neobot_panel_demo_publish,
            neobot_desktop::commands::neobot_agent_run,
            neobot_desktop::commands::neobot_stop_all,
            neobot_desktop::commands::neobot_computer_lease_status,
            neobot_desktop::commands::neobot_computer_lease_grant,
            neobot_desktop::commands::neobot_computer_receipts,
            neobot_desktop::commands::neobot_send,
            neobot_desktop::commands::neobot_usage_summary,
            neobot_desktop::commands::neobot_memory_list,
            neobot_desktop::commands::neobot_memory_add,
            neobot_desktop::commands::neobot_memory_undo,
            // 2026-10-04：**已删除** `neobot_convo_messages`（全量）注册。
            //
            // ⛔ 删前这里写着「⛔ 不改 neobot_convo_messages 的签名 ⇒ 旧路径仍可用」
            // —— **那正是分叉的根源**：两条读历史的路径并存
            // （「同一语义两个真源」），而本仓已**零调用方**用它
            // （自持树只在注释里提到）。⇒ **唯一真源 = `_page`**。
            // 详见 `commands.rs` 里同名的删除说明 + `api.rs` 的契约条目。
            neobot_desktop::commands::neobot_convo_messages_page,
            // 轨迹读口（2026-10-07）：跑过什么此前在库里、界面上看不见。
            // ⛔ 与 `neobot_convo_messages_page` 的差别**故意**：那条必须给会话，
            //    这条允许缺席（= 全部会话）—— 理由见 `api.rs` 同名条目。
            neobot_desktop::commands::neobot_run_list,
            neobot_desktop::commands::neobot_run_trace,
            neobot_desktop::commands::neobot_convo_list,
            neobot_desktop::commands::neobot_member_list,
            neobot_desktop::commands::neobot_member_add,
            neobot_desktop::commands::neobot_convo_group,
            neobot_desktop::commands::neobot_convo_dm,
            neobot_desktop::commands::neobot_convo_delete,
            neobot_desktop::commands::neobot_settings_window,
            neobot_desktop::commands::neobot_convo_rename,
            neobot_desktop::commands::neobot_convo_mute,
            neobot_desktop::commands::neobot_convo_add_member,
            neobot_desktop::commands::neobot_convo_rm_member,
            neobot_desktop::commands::neobot_member_remove,
            neobot_desktop::commands::neobot_providers,
            neobot_desktop::commands::neobot_provider_add,
            neobot_desktop::commands::neobot_provider_toggle,
            neobot_desktop::commands::neobot_provider_remove,
            neobot_desktop::commands::neobot_models,
            neobot_desktop::commands::neobot_tasks,
            neobot_desktop::commands::neobot_routine_list,
            neobot_desktop::commands::neobot_routine_register,
            neobot_desktop::commands::neobot_routine_remove,
            neobot_desktop::commands::neobot_cost_ledger_by_actor,
            neobot_desktop::commands::neobot_audit,
            neobot_desktop::commands::neobot_roster_heartbeat,
            neobot_desktop::commands::neobot_roster_list,
            neobot_desktop::commands::neobot_control_take,
            neobot_desktop::commands::neobot_control_release,
            neobot_desktop::commands::neobot_control_status,
            neobot_desktop::commands::neobot_run_cancel,
            neobot_desktop::commands::neobot_run,
            neobot_desktop::commands::neobot_core_status,
            neobot_desktop::commands::neobot_doctor,
            neobot_desktop::commands::neobot_channels,
            neobot_desktop::commands::neobot_channel_bots,
            neobot_desktop::commands::neobot_channel_bot_upsert,
            neobot_desktop::commands::neobot_channel_toggle,
            neobot_desktop::commands::neobot_channel_bot_alias,
            neobot_desktop::commands::neobot_channel_bot_remove,
            neobot_desktop::commands::neobot_attach_add,
            neobot_desktop::commands::neobot_attachments,
            neobot_desktop::commands::neobot_attach_remove,
            neobot_desktop::commands::neobot_core_pair_free,
            neobot_desktop::commands::neobot_core_reload,
            neobot_desktop::commands::neobot_convo_mark_read,
            neobot_desktop::commands::neobot_task_claim,
            neobot_desktop::commands::neobot_task_release,
            neobot_desktop::commands::neobot_task_cancel,
            neobot_desktop::commands::neobot_task_retry,
            // ⭐ 设置窗（只开窗，不碰 store，重构安全）。
            neobot_desktop::commands::neobot_core_capabilities,
            // 宿主装配清单（2026-10-09）：前端组件的唯一来源。
            // ⛔ 必须与 `api.rs` 的契约条目**逐字同名**——`nt_api_contract.py`
            //    的 A/B/C 三向一致性检查靠的就是这两个文件对齐。
            neobot_desktop::commands::neobot_surfaces,
            neobot_desktop::commands::neobot_evidence_summary,
            neobot_desktop::commands::neobot_panel_answer,
            neobot_desktop::core::neobot_skill_list,
            neobot_desktop::core::neobot_skill_install,
            // 「本仓不提供」的显式声明（理由见 desktop 模块段头注释）。
            neobot_desktop::desktop::get_dsh_plugins,
            neobot_desktop::desktop::get_cli_link_status,
            neobot_desktop::desktop::copy_service_url,
            neobot_desktop::desktop::get_plugin_backup,
            neobot_desktop::desktop::download_core,
            neobot_desktop::desktop::update_local_core,
            neobot_desktop::desktop::report_plugin_error,
            neobot_desktop::desktop::open_preinstall_repo,
            neobot_desktop::desktop::get_profiles,
            neobot_desktop::desktop::create_profile,
            neobot_desktop::desktop::set_active_profile,
        ]
    };
}
